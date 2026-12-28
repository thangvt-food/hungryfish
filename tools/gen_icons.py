import math
import struct
import zlib
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "src-tauri" / "icons"
OUT.mkdir(parents=True, exist_ok=True)


def chunk(tag, data):
    return (
        struct.pack(">I", len(data))
        + tag
        + data
        + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    )


def write_png(path, size, pixels):
    raw = bytearray()
    for y in range(size):
        raw.append(0)
        raw.extend(pixels[y])
    data = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )
    path.write_bytes(data)


def render(size):
    s = size
    px = [bytearray(4 * s) for _ in range(s)]
    c = (s - 1) / 2.0
    rad = s * 0.47
    for y in range(s):
        row = px[y]
        for x in range(s):
            dx, dy = x - c, y - c
            d = math.hypot(dx, dy)
            if d > rad:
                continue
            # dark arena floor, vignetted
            vig = max(0.0, 1.0 - (d / rad) * 0.55)
            r, g, b = 20 * vig, 26 * vig, 40 * vig
            # grid lines
            if (x % max(1, s // 16) == 0) or (y % max(1, s // 16) == 0):
                r, g, b = r + 10, g + 13, b + 20
            # green slime body, lower-centred
            sx, sy, sr = c, c + s * 0.13, s * 0.27
            ds = math.hypot(x - sx, (y - sy) * 1.08)
            if ds < sr:
                shade = 1.0 - 0.45 * (ds / sr)
                r, g, b = 70 * shade, 215 * shade, 128 * shade
                # white eyes
                for ex in (-0.10, 0.10):
                    if math.hypot(x - (c + ex * s), y - (c + s * 0.07)) < s * 0.045:
                        r, g, b = 235, 245, 240
            # cyan player blade across the top-left
            t = (dx * 0.7071 + dy * 0.7071)
            u = (dx * -0.7071 + dy * 0.7071)
            if abs(u) < s * 0.028 and -s * 0.36 < t < s * 0.10:
                k = 1.0 - abs(u) / (s * 0.028)
                r, g, b = r + 70 * k, g + 180 * k, b + 240 * k
            # gold rim
            if d > rad - max(1.5, s * 0.012):
                f = (d - (rad - max(1.5, s * 0.012))) / max(1.5, s * 0.012)
                r, g, b = r + (240 - r) * f, g + (190 - g) * f, b + (90 - b) * f
            a = 255 if d < rad - 1 else int(255 * max(0.0, (rad - d)))
            row[4 * x : 4 * x + 4] = bytes(
                (int(r) & 255, int(g) & 255, int(b) & 255, a)
            )
    return px


for name, size in (
    ("32x32.png", 32),
    ("128x128.png", 128),
    ("128x128@2x.png", 256),
    ("icon.png", 512),
):
    write_png(OUT / name, size, render(size))
    print("wrote", name, size)
