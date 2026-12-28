#!/usr/bin/env python3
"""sprite_key.py -- turn chroma-keyed fish sprite sources into clean RGBA PNGs.

Pure Python standard library only (no PIL, no numpy):
  * PNG decoder: zlib + struct, bit depth 8, colour types 0/2/3/4/6,
    all five scanline filters (None/Sub/Up/Average/Paeth).
  * chroma-key on the green screen:  gdom = g - max(r,b),
    alpha = clamp((80 - gdom) / 45, 0, 1)  -> smooth ramp, no jagged edges.
  * speck rejection (only the largest opaque blob survives) and
    small interior hole repair.
  * green despill:  g = min(g, max(r,b) + 12)
  * crop to the alpha bounding box + 6px padding
  * premultiplied area-average downscale, longest side <= 512
  * RGBA PNG writer (filter type 0 per scanline)

Usage:
    python3 -I tools/sprite_key.py [--src-dir DIR] [--out-dir DIR]
                                   [--max-side N] [--dry-run] [tierN ...]
"""

from __future__ import annotations

import glob
import math
import os
import struct
import sys
import zlib
from array import array

# ---------------------------------------------------------------- parameters
T_LO = 35.0          # gdom at or below  -> fully opaque
T_HI = 80.0          # gdom at or above  -> fully transparent
SOLID_A = 128        # "definitely fish" threshold for blob analysis
PAD = 6              # crop padding, px
MAX_SIDE = 512       # longest side after downscale
HOLE_MAX_FRAC = 0.015  # fill enclosed transparent holes smaller than this
SPECK_DILATE = 3     # kill fringe around rejected specks
MIN_SPECK_AREA = 12  # components smaller than this are always dropped

# ------------------------------------------------------------------ PNG read


def _unfilter(buf, height, stride, bpp):
    """Reverse the 5 PNG scanline filters. Returns list of row bytearrays."""
    rows = []
    prev = bytearray(stride)
    pos = 0
    for _ in range(height):
        f = buf[pos]
        cur = bytearray(buf[pos + 1: pos + 1 + stride])
        pos += 1 + stride
        if f == 0:
            pass
        elif f == 1:                                  # Sub
            for i in range(bpp, stride):
                cur[i] = (cur[i] + cur[i - bpp]) & 255
        elif f == 2:                                  # Up
            for i in range(stride):
                cur[i] = (cur[i] + prev[i]) & 255
        elif f == 3:                                  # Average
            for i in range(stride):
                a = cur[i - bpp] if i >= bpp else 0
                cur[i] = (cur[i] + ((a + prev[i]) >> 1)) & 255
        elif f == 4:                                  # Paeth
            for i in range(stride):
                a = cur[i - bpp] if i >= bpp else 0
                b = prev[i]
                c = prev[i - bpp] if i >= bpp else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                if pa <= pb and pa <= pc:
                    pr = a
                elif pb <= pc:
                    pr = b
                else:
                    pr = c
                cur[i] = (cur[i] + pr) & 255
        else:
            raise ValueError("bad filter type %d" % f)
        rows.append(cur)
        prev = cur
    return rows


def png_read_rgb(path):
    """Decode a PNG into (width, height, rgb_flat bytearray, alpha_flat bytearray)."""
    blob = open(path, "rb").read()
    if blob[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("%s: not a PNG" % path)

    pos, idat, ihdr, plte, trns = 8, bytearray(), None, None, None
    while pos + 12 <= len(blob):
        ln = struct.unpack(">I", blob[pos:pos + 4])[0]
        typ = blob[pos + 4:pos + 8]
        body = blob[pos + 8:pos + 8 + ln]
        if typ == b"IHDR":
            ihdr = struct.unpack(">IIBBBBB", body)
        elif typ == b"IDAT":
            idat += body
        elif typ == b"PLTE":
            plte = body
        elif typ == b"tRNS":
            trns = body
        elif typ == b"IEND":
            break
        pos += 12 + ln
    if ihdr is None:
        raise ValueError("%s: missing IHDR" % path)

    w, h, depth, ctype, _cm, _fm, inter = ihdr
    if inter:
        raise ValueError("%s: interlaced PNG unsupported" % path)
    if depth != 8:
        raise ValueError("%s: bit depth %d unsupported (need 8)" % (path, depth))
    chan = {0: 1, 2: 3, 3: 3, 4: 2, 6: 4}.get(ctype)
    if chan is None:
        raise ValueError("%s: colour type %d unsupported" % (path, ctype))

    raw = zlib.decompress(bytes(idat))
    stride = w * chan
    if len(raw) != (stride + 1) * h:
        raise ValueError("%s: IDAT length mismatch" % path)
    rows = _unfilter(raw, h, stride, chan)

    rgb = bytearray(w * h * 3)
    alpha = bytearray([255]) * (w * h)
    o = 0
    p = 0
    for row in rows:
        if ctype == 0:                                  # gray
            for x in range(w):
                v = row[x]
                rgb[o] = rgb[o + 1] = rgb[o + 2] = v
                o += 3
        elif ctype == 2:                                # RGB
            rgb[o:o + w * 3] = bytes(row)
            o += w * 3
        elif ctype == 4:                                # gray+alpha
            for x in range(w):
                v = row[x * 2]
                rgb[o] = rgb[o + 1] = rgb[o + 2] = v
                alpha[p + x] = row[x * 2 + 1]
                o += 3
        elif ctype == 3:                                # palette
            for x in range(w):
                idx = row[x]
                rgb[o] = plte[idx * 3]
                rgb[o + 1] = plte[idx * 3 + 1]
                rgb[o + 2] = plte[idx * 3 + 2]
                if trns is not None and idx < len(trns):
                    alpha[p + x] = trns[idx]
                o += 3
        else:                                           # 6 = RGBA
            for x in range(w):
                rgb[o] = row[x * 4]
                rgb[o + 1] = row[x * 4 + 1]
                rgb[o + 2] = row[x * 4 + 2]
                alpha[p + x] = row[x * 4 + 3]
                o += 3
        p += w
    return w, h, rgb, alpha


# ----------------------------------------------------------------- PNG write


def _chunk(typ, data):
    return (struct.pack(">I", len(data)) + typ + data
            + struct.pack(">I", zlib.crc32(typ + data) & 0xFFFFFFFF))


def png_write_rgba(path, w, h, rgba):
    raw = bytearray()
    rs = w * 4
    for y in range(h):
        raw.append(0)                       # filter type 0 (None)
        raw += rgba[y * rs:(y + 1) * rs]
    out = (b"\x89PNG\r\n\x1a\n"
           + _chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
           + _chunk(b"IDAT", zlib.compress(bytes(raw), 9))
           + _chunk(b"IEND", b""))
    with open(path, "wb") as fh:
        fh.write(out)


# ------------------------------------------------------------------ keying


def key_alpha(rgb, n):
    """alpha ramp from green-dominance, plus source-alpha multiplication."""
    alpha = bytearray(n)
    span = T_HI - T_LO
    for p in range(n):
        i = p * 3
        r = rgb[i]
        g = rgb[i + 1]
        b = rgb[i + 2]
        gdom = g - (r if r > b else b)
        if gdom >= T_HI:
            alpha[p] = 0
        elif gdom <= T_LO:
            alpha[p] = 255
        else:
            alpha[p] = int((T_HI - gdom) * 255.0 / span + 0.5)
    return alpha


def largest_blob(solid, w, h):
    """8-connected labelling; return (keep bytearray, blob_area, dropped)."""
    n = w * h
    comp = array("I", [0]) * n
    lab = 0
    sizes = array("I", [0])            # sizes[label]
    stack = []
    for start in range(n):
        if solid[start] and comp[start] == 0:
            lab += 1
            sizes.append(0)
            comp[start] = lab
            stack.append(start)
            cnt = 0
            while stack:
                p = stack.pop()
                cnt += 1
                y = p // w
                x = p - y * w
                y0 = y - 1 if y else y
                y1 = y + 2 if y < h - 1 else y + 1
                x0 = x - 1 if x else x
                x1 = x + 2 if x < w - 1 else x + 1
                for yy in range(y0, y1):
                    q = yy * w + x0
                    for xx in range(x0, x1):
                        if solid[q] and comp[q] == 0:
                            comp[q] = lab
                            stack.append(q)
                        q += 1
            sizes[lab] = cnt

    if lab == 0:
        return bytearray(n), 0, 0
    best = 1
    for i in range(2, lab + 1):
        if sizes[i] > sizes[best]:
            best = i

    keep = bytearray(n)
    dropped = 0
    for p in range(n):
        c = comp[p]
        if c == best:
            keep[p] = 1
        elif c and sizes[c] < MIN_SPECK_AREA:
            pass                        # tiny speck -> dropped below
        elif c:
            dropped += 1
    return keep, sizes[best], dropped


def drop_specks(alpha, keep, w, h):
    """Zero every opaque pixel not in the main blob, plus its green fringe."""
    n = w * h
    removed = 0
    for p in range(n):
        if alpha[p] and not keep[p]:
            alpha[p] = 0
            removed += 1
    if not removed:
        return 0
    # fringe: transparent-ish pixels within SPECK_DILATE of a removed speck
    # that are not near the main blob get cleared too.
    ysel = []
    for p in range(n):
        if alpha[p] == 0 and not keep[p]:
            ysel.append(p)
    for p in ysel:
        alpha[p] = 0
    # clear low-alpha halo left around isolated specks
    for y in range(h):
        base = y * w
        for x in range(w):
            p = base + x
            a = alpha[p]
            if 0 < a < SOLID_A and not keep[p]:
                near = False
                y0 = y - SPECK_DILATE if y >= SPECK_DILATE else 0
                y1 = min(h, y + SPECK_DILATE + 1)
                x0 = x - SPECK_DILATE if x >= SPECK_DILATE else 0
                x1 = min(w, x + SPECK_DILATE + 1)
                for yy in range(y0, y1):
                    if any(keep[yy * w + xx] for xx in range(x0, x1)):
                        near = True
                        break
                if not near:
                    alpha[p] = 0
    return removed


def fill_holes(alpha, rgb, keep, w, h, blob_area):
    """Enclosed transparent pockets that are tiny = keying artefacts -> repair."""
    n = w * h
    outside = bytearray(n)
    stack = []
    for x in range(w):
        for p in (x, (h - 1) * w + x):
            if alpha[p] == 0 and not outside[p]:
                outside[p] = 1
                stack.append(p)
    for y in range(h):
        for p in (y * w, y * w + w - 1):
            if alpha[p] == 0 and not outside[p]:
                outside[p] = 1
                stack.append(p)
    while stack:                        # 4-connected flood of the background
        p = stack.pop()
        y = p // w
        x = p - y * w
        if x and alpha[p - 1] == 0 and not outside[p - 1]:
            outside[p - 1] = 1
            stack.append(p - 1)
        if x < w - 1 and alpha[p + 1] == 0 and not outside[p + 1]:
            outside[p + 1] = 1
            stack.append(p + 1)
        if y and alpha[p - w] == 0 and not outside[p - w]:
            outside[p - w] = 1
            stack.append(p - w)
        if y < h - 1 and alpha[p + w] == 0 and not outside[p + w]:
            outside[p + w] = 1
            stack.append(p + w)

    seen = bytearray(n)
    filled = 0
    for start in range(n):
        if alpha[start] != 0 or outside[start] or seen[start] or not keep[start]:
            continue
        # a hole is a transparent pocket sitting inside the blob's extent
        if not _touches_blob(start, keep, w, h):
            continue
        comp = []
        stack = [start]
        seen[start] = 1
        while stack:
            p = stack.pop()
            comp.append(p)
            y = p // w
            x = p - y * w
            for q in ((p - 1 if x else -1), (p + 1 if x < w - 1 else -1),
                      (p - w if y else -1), (p + w if y < h - 1 else -1)):
                if q >= 0 and alpha[q] == 0 and not outside[q] and not seen[q]:
                    seen[q] = 1
                    stack.append(q)
        if len(comp) > HOLE_MAX_FRAC * blob_area:
            continue
        rs = gs = bs = cnt = 0
        for p in comp:
            y = p // w
            x = p - y * w
            for q in ((p - 1 if x else -1), (p + 1 if x < w - 1 else -1),
                      (p - w if y else -1), (p + w if y < h - 1 else -1)):
                if q >= 0 and keep[q] and alpha[q] >= SOLID_A:
                    i3 = q * 3
                    rs += rgb[i3]
                    gs += rgb[i3 + 1]
                    bs += rgb[i3 + 2]
                    cnt += 1
        if cnt == 0:
            continue
        cr, cg, cb = rs // cnt, gs // cnt, bs // cnt
        for p in comp:
            i3 = p * 3
            rgb[i3] = cr
            rgb[i3 + 1] = cg
            rgb[i3 + 2] = cb
            alpha[p] = 255
            filled += 1
    return filled


def _touches_blob(p, keep, w, h):
    y = p // w
    x = p - y * w
    for q in ((p - 1 if x else -1), (p + 1 if x < w - 1 else -1),
              (p - w if y else -1), (p + w if y < h - 1 else -1)):
        if q >= 0 and keep[q]:
            return True
    return False


def despill(rgb, alpha, n):
    for p in range(n):
        if alpha[p] == 0:
            continue
        i = p * 3
        r = rgb[i]
        b = rgb[i + 2]
        cap = (r if r > b else b) + 12
        if rgb[i + 1] > cap:
            rgb[i + 1] = cap


def bbox(alpha, w, h, thresh=8):
    x0, y0, x1, y1 = w, h, -1, -1
    for y in range(h):
        base = y * w
        row = alpha[base:base + w]
        hit = False
        for x in range(w):
            if row[x] > thresh:
                hit = True
                if x < x0:
                    x0 = x
                if x > x1:
                    x1 = x
        if hit:
            if y < y0:
                y0 = y
            if y > y1:
                y1 = y
    if x1 < 0:
        return None
    return x0, y0, x1, y1


# --------------------------------------------------------------- resampling


def _taps(n_in, n_out):
    s = n_in / n_out
    lo_i = -0.5
    taps = []
    for i in range(n_out):
        lo = i * s + lo_i
        hi = lo + s
        j0 = max(0, int(math.floor(lo + 0.5)))
        j1 = min(n_in - 1, int(math.ceil(hi - 0.5)))
        ws = []
        for j in range(j0, j1 + 1):
            ov = min(hi, j + 0.5) - max(lo, j - 0.5)
            if ov > 0:
                ws.append((j, ov))
        tot = sum(v for _, v in ws)
        if tot <= 0:
            ws = [(min(max(int(round(lo + 0.5)), 0), n_in - 1), 1.0)]
            tot = 1.0
        taps.append([(j, v / tot) for j, v in ws])
    return taps


def resample_rgba(w, h, rgb, alpha, ow, oh):
    """Separable weighted area resample in premultiplied space."""
    tx = _taps(w, ow)
    ty = _taps(h, oh)
    mid = [array("f", [0.0]) * (h * ow) for _ in range(4)]
    for y in range(h):
        sb = y * w
        db = y * ow
        for x in range(ow):
            ra = ga = ba = aa = 0.0
            for j, wt in tx[x]:
                p = sb + j
                a = alpha[p]
                if a == 0:
                    continue
                i3 = p * 3
                f = a * wt * 0.00392156862745098
                aa += a * wt
                ra += rgb[i3] * f
                ga += rgb[i3 + 1] * f
                ba += rgb[i3 + 2] * f
            k = db + x
            mid[0][k] = ra
            mid[1][k] = ga
            mid[2][k] = ba
            mid[3][k] = aa

    out = bytearray(ow * oh * 4)
    m0, m1, m2, m3 = mid
    for x in range(ow):
        for y in range(oh):
            ra = ga = ba = aa = 0.0
            for j, wt in ty[y]:
                k = j * ow + x
                ra += m0[k] * wt
                ga += m1[k] * wt
                ba += m2[k] * wt
                aa += m3[k] * wt
            if aa <= 0.4:
                continue
            ia = 255 if aa >= 254.5 else int(aa + 0.5)
            inv = 255.0 / aa
            o = (y * ow + x) * 4
            v = ra * inv
            out[o] = 255 if v >= 255 else (0 if v < 0 else int(v + 0.5))
            v = ga * inv
            out[o + 1] = 255 if v >= 255 else (0 if v < 0 else int(v + 0.5))
            v = ba * inv
            out[o + 2] = 255 if v >= 255 else (0 if v < 0 else int(v + 0.5))
            out[o + 3] = ia
    return out


# -------------------------------------------------------------------- driver


def crop(w, h, rgb, alpha, box):
    x0, y0, x1, y1 = box
    x0 = max(0, x0 - PAD)
    y0 = max(0, y0 - PAD)
    x1 = min(w - 1, x1 + PAD)
    y1 = min(h - 1, y1 + PAD)
    cw = x1 - x0 + 1
    ch = y1 - y0 + 1
    nrgb = bytearray(cw * ch * 3)
    nalpha = bytearray(cw * ch)
    for y in range(ch):
        s = (y0 + y) * w + x0
        d = y * cw
        for x in range(cw):
            i3 = (d + x) * 3
            sp = (s + x) * 3
            nrgb[i3] = rgb[sp]
            nrgb[i3 + 1] = rgb[sp + 1]
            nrgb[i3 + 2] = rgb[sp + 2]
            nalpha[d + x] = alpha[s + x]
    return cw, ch, nrgb, nalpha


def process(src, dst, max_side=MAX_SIDE, dry=False):
    w, h, rgb, src_a = png_read_rgb(src)
    n = w * h
    corners = [tuple(rgb[c * 3:c * 3 + 3]) for c in (0, w - 1, (h - 1) * w, (h - 1) * w + w - 1)]
    alpha = key_alpha(rgb, n)
    if any(v != 255 for v in src_a):
        for p in range(n):
            if src_a[p] != 255:
                alpha[p] = alpha[p] * src_a[p] // 255

    solid = bytearray(1 if a >= SOLID_A else 0 for a in alpha)
    keep, blob_area, _ = largest_blob(solid, w, h)
    removed = drop_specks(alpha, keep, w, h)
    holes = fill_holes(alpha, rgb, keep, w, h, blob_area)
    despill(rgb, alpha, n)

    box = bbox(alpha, w, h)
    if box is None:
        raise SystemExit("%s: keying produced an empty sprite" % src)
    full = (box[2] - box[0] + 1) >= 0.98 * w and (box[3] - box[1] + 1) >= 0.98 * h

    cw, ch, rgb_c, a_c = crop(w, h, rgb, alpha, box)
    scale = min(1.0, max_side / float(max(cw, ch)))
    ow = max(1, int(round(cw * scale)))
    oh = max(1, int(round(ch * scale)))
    if (ow, oh) != (cw, ch):
        rgba = resample_rgba(cw, ch, rgb_c, a_c, ow, oh)
    else:
        rgba = bytearray(ow * oh * 4)
        for p in range(ow * oh):
            i3 = p * 3
            rgba[p * 4] = rgb_c[i3]
            rgba[p * 4 + 1] = rgb_c[i3 + 1]
            rgba[p * 4 + 2] = rgb_c[i3 + 2]
            rgba[p * 4 + 3] = a_c[p]

    stats = {}
    for i in range(3, len(rgba), 4):
        a = rgba[i]
        if a == 0:
            stats["t"] = stats.get("t", 0) + 1
        elif a == 255:
            stats["o"] = stats.get("o", 0) + 1
        else:
            stats["p"] = stats.get("p", 0) + 1
    tot = ow * oh
    tr = stats.get("t", 0) / tot
    if not dry:
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        png_write_rgba(dst, ow, oh, rgba)

    return {
        "src": os.path.basename(src), "dst": dst, "src_size": (w, h),
        "corners": corners, "bbox": (box[2] - box[0] + 1, box[3] - box[1] + 1),
        "blob": blob_area, "specks": removed, "holes": holes,
        "out": (ow, oh), "transp": tr, "opaque": stats.get("o", 0) / tot,
        "partial": stats.get("p", 0) / tot, "whole_canvas": full,
    }


def main(argv):
    src_dir = "/mnt/data/Projects/game/vibe_images"
    out_dir = "/mnt/data/Projects/game/ui/art"
    max_side = MAX_SIDE
    dry = False
    tiers = []
    i = 0
    while i < len(argv):
        a = argv[i]
        if a == "--src-dir":
            i += 1
            src_dir = argv[i]
        elif a == "--out-dir":
            i += 1
            out_dir = argv[i]
        elif a == "--max-side":
            i += 1
            max_side = int(argv[i])
        elif a == "--dry-run":
            dry = True
        else:
            tiers.append(a)
        i += 1
    if not tiers:
        tiers = ["tier%d" % k for k in range(1, 6)]

    rc = 0
    for tier in tiers:
        cands = sorted(glob.glob(os.path.join(src_dir, "*%s_*.png" % tier)),
                       key=os.path.getmtime)
        if not cands:
            print("%-7s MISSING source in %s" % (tier, src_dir))
            rc = 1
            continue
        src = cands[-1]
        dst = os.path.join(out_dir, "%s.png" % tier)
        s = process(src, dst, max_side, dry)
        flag = "  <-- WARNING keying looks failed" if s["whole_canvas"] else ""
        print("%-7s %s  %dx%d -> %dx%d  bbox %dx%d of %dx%d  corners %s" % (
            tier, s["src"], s["src_size"][0], s["src_size"][1],
            s["out"][0], s["out"][1], s["bbox"][0], s["bbox"][1],
            s["src_size"][0], s["src_size"][1], s["corners"][0]))
        print("        transparent %.1f%%  opaque %.1f%%  edge-blend %.1f%%"
              "  specks_removed %d  holes_repaired %d%s" % (
                  100 * s["transp"], 100 * s["opaque"], 100 * s["partial"],
                  s["specks"], s["holes"], flag))
        if s["whole_canvas"]:
            rc = 1
    return rc


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
