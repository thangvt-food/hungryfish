/* Canvas renderer, procedural VFX/audio and input. All game state lives in
   Rust; this file pushes input, paints the snapshot and makes the noise. */

const Tauri = window.__TAURI__;
const invoke = Tauri && Tauri.core && Tauri.core.invoke;

/* Mirrors EAT_RATIO in src/game.rs - the whole game hangs off this number. */
const EAT_RATIO = 1.14;

const DASH_KEYS = { Space: true, KeyJ: true };
const MOVE_KEYS = {
  KeyW: [0, -1],
  ArrowUp: [0, -1],
  KeyS: [0, 1],
  ArrowDown: [0, 1],
  KeyA: [-1, 0],
  ArrowLeft: [-1, 0],
  KeyD: [1, 0],
  ArrowRight: [1, 0],
};

const TIER_TINT = ["#7fe7ff", "#c9f06a", "#9fd8ff", "#b9c6d6", "#d8a8ff"];
const TIER_NAMES = ["Cá Bột", "Cá Nhỏ", "Cá Vược", "Cá Mập", "Cá Đèn Sâu"];

const stage = document.getElementById("stage");
const ctx = stage.getContext("2d");
const mini = document.getElementById("minimap");
const mctx = mini.getContext("2d");
const el = (id) => document.getElementById(id);

const statusEl = el("status");
const pauseEl = el("pause");
const deathEl = el("death");
const deathSub = el("death-sub");
const soundBtn = el("btn-sound");
const updateBtn = el("btn-update");
let appVersion = "";
const dashCool = el("dash-cool");
const dashSecs = el("dash-secs");
const dashSlot = el("slot-dash");

let vw = 0;
let vh = 0;

function resize() {
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  vw = window.innerWidth;
  vh = window.innerHeight;
  stage.width = Math.round(vw * dpr);
  stage.height = Math.round(vh * dpr);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
}
window.addEventListener("resize", resize);
resize();

/* ------------------------------ assets ------------------------------ */

const SPR = [];
let bg = null;
let ready = 0;

function loadImg(src) {
  const im = new Image();
  im.src = src;
  im.onload = () => ready++;
  im.onerror = () => {
    fail("Không tải được " + src);
  };
  return im;
}
for (let i = 0; i < 5; i++) SPR.push(loadImg("art/tier" + (i + 1) + ".png"));
bg = loadImg("art/bg.png");

/* ------------------------------ input ------------------------------ */

const held = new Set();
let aimX = 0;
let aimY = 0;
let mouseSeen = false;
let dashBit = 0;
let paused = false;

function moveVector() {
  let x = 0;
  let y = 0;
  for (const code of held) {
    const v = MOVE_KEYS[code];
    if (v) {
      x += v[0];
      y += v[1];
    }
  }
  return [x, y];
}

window.addEventListener("keydown", (e) => {
  audioKick();
  if (e.code === "Escape") {
    togglePause();
    e.preventDefault();
    return;
  }
  if (e.code in DASH_KEYS || e.code in MOVE_KEYS) e.preventDefault();
  if (e.code in DASH_KEYS && !e.repeat) {
    dashBit = 1;
    dashSlot.classList.add("fire");
    setTimeout(() => dashSlot.classList.remove("fire"), 110);
  }
  held.add(e.code);
});
window.addEventListener("keyup", (e) => held.delete(e.code));
window.addEventListener("blur", () => held.clear());

stage.addEventListener("pointermove", (e) => {
  aimX = e.clientX - vw / 2;
  aimY = e.clientY - vh / 2;
  mouseSeen = true;
});
stage.addEventListener("pointerdown", (e) => {
  audioKick();
  if (e.button === 0 || e.button === 2) dashBit = 1;
});
window.addEventListener("contextmenu", (e) => e.preventDefault());

function togglePause() {
  paused = !paused;
  if (invoke) invoke("set_paused", { paused }).catch(() => {});
  pauseEl.classList.toggle("hidden", !paused);
}

el("btn-pause").addEventListener("click", () => {
  audioKick();
  togglePause();
});
el("btn-reset").addEventListener("click", () => {
  audioKick();
  if (invoke) invoke("reset_game").catch(() => {});
});

/* ------------------------------ audio ------------------------------ */
/* Everything here is synthesised at runtime: no audio files exist yet. */

const A = { ac: null, master: null, amb: null, on: true, last: {}, beat: 0 };

function audioKick() {
  if (!A.ac) buildAudio();
  if (A.ac && A.ac.state === "suspended") A.ac.resume().catch(() => {});
}

function buildAudio() {
  const AC = window.AudioContext || window.webkitAudioContext;
  if (!AC) return;
  try {
    A.ac = new AC();
  } catch (err) {
    return;
  }
  A.master = A.ac.createGain();
  A.master.gain.value = A.on ? 0.5 : 0;
  A.master.connect(A.ac.destination);

  // Brown-ish noise bed through a lowpass: the reef hum.
  const len = Math.floor(A.ac.sampleRate * 3);
  const buf = A.ac.createBuffer(1, len, A.ac.sampleRate);
  const d = buf.getChannelData(0);
  let last = 0;
  for (let i = 0; i < len; i++) {
    const w = Math.random() * 2 - 1;
    last = (last + 0.02 * w) / 1.02;
    d[i] = last * 3.2;
  }
  const src = A.ac.createBufferSource();
  src.buffer = buf;
  src.loop = true;
  const lp = A.ac.createBiquadFilter();
  lp.type = "lowpass";
  lp.frequency.value = 320;
  const g = A.ac.createGain();
  g.gain.value = 0.16;
  const lfo = A.ac.createOscillator();
  lfo.frequency.value = 0.07;
  const lfoGain = A.ac.createGain();
  lfoGain.gain.value = 0.05;
  lfo.connect(lfoGain).connect(g.gain);
  src.connect(lp).connect(g).connect(A.master);
  src.start();
  lfo.start();

  // Two detuned sines for depth.
  const drone = A.ac.createGain();
  drone.gain.value = 0.035;
  drone.connect(A.master);
  [55, 82.5].forEach((f, i) => {
    const o = A.ac.createOscillator();
    o.type = "sine";
    o.frequency.value = f + i * 0.6;
    o.connect(drone);
    o.start();
  });
  A.amb = { src: src, lp: lp, g: g };
}

function throttle(key, ms) {
  const now = performance.now();
  if (A.last[key] && now - A.last[key] < ms) return false;
  A.last[key] = now;
  return true;
}

function tone(freq, dur, type, peak, slideTo) {
  if (!A.ac || !A.on) return;
  const t = A.ac.currentTime;
  const o = A.ac.createOscillator();
  const g = A.ac.createGain();
  o.type = type || "sine";
  o.frequency.setValueAtTime(Math.max(20, freq), t);
  if (slideTo) o.frequency.exponentialRampToValueAtTime(Math.max(20, slideTo), t + dur);
  g.gain.setValueAtTime(0.0001, t);
  g.gain.exponentialRampToValueAtTime(peak || 0.12, t + 0.012);
  g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
  o.connect(g).connect(A.master);
  o.start(t);
  o.stop(t + dur + 0.02);
}

function hiss(dur, cutoff, peak) {
  if (!A.ac || !A.on) return;
  const t = A.ac.currentTime;
  const n = Math.floor(A.ac.sampleRate * dur);
  const buf = A.ac.createBuffer(1, n, A.ac.sampleRate);
  const d = buf.getChannelData(0);
  for (let i = 0; i < n; i++) d[i] = (Math.random() * 2 - 1) * (1 - i / n);
  const s = A.ac.createBufferSource();
  s.buffer = buf;
  const bp = A.ac.createBiquadFilter();
  bp.type = "bandpass";
  bp.frequency.value = cutoff;
  const g = A.ac.createGain();
  g.gain.value = peak;
  s.connect(bp).connect(g).connect(A.master);
  s.start();
}

function sfxEat(preyTier, big) {
  if (!throttle("eat", 45)) return;
  const base = 320 - preyTier * 42;
  tone(base, 0.14 + preyTier * 0.03, "triangle", 0.1 + preyTier * 0.02, base * 0.45);
  hiss(0.1 + preyTier * 0.02, 700 + preyTier * 260, 0.05 + (big ? 0.05 : 0));
}
function sfxDash() {
  hiss(0.22, 1500, 0.07);
  tone(220, 0.18, "sine", 0.07, 520);
}
function sfxTier(t) {
  [0, 1, 2].forEach((i) => setTimeout(() => tone(330 * Math.pow(1.26, i + t), 0.22, "triangle", 0.1), i * 90));
  hiss(0.4, 400, 0.06);
}
function sfxDeath() {
  tone(200, 0.7, "sawtooth", 0.12, 48);
  hiss(0.5, 260, 0.1);
}
function sfxBeat(danger) {
  tone(58 + danger * 20, 0.16, "sine", 0.05 + danger * 0.09, 40);
}
function sfxPop() {
  if (!throttle("pop", 120)) return;
  tone(900 + Math.random() * 500, 0.06, "sine", 0.03, 1500);
}

soundBtn.addEventListener("click", () => {
  audioKick();
  A.on = !A.on;
  if (A.master) A.master.gain.value = A.on ? 0.5 : 0;
  soundBtn.textContent = "Âm thanh: " + (A.on ? "bật" : "tắt");
});

/* --------------------------- food chain HUD --------------------------- */

let specs = [];
const rows = [];

function buildChain(list) {
  specs = list;
  const wrap = el("chain");
  wrap.textContent = "";
  const h = document.createElement("div");
  h.className = "chain-h";
  h.textContent = "Chuỗi thức ăn";
  wrap.appendChild(h);
  list.forEach((s, i) => {
    const d = document.createElement("div");
    d.className = "row";
    const t = document.createElement("div");
    t.className = "thumb";
    t.style.backgroundImage = "url(art/tier" + (i + 1) + ".png)";
    const txt = document.createElement("div");
    txt.className = "txt";
    const nm = document.createElement("div");
    nm.className = "nm";
    nm.textContent = s.name;
    const sub = document.createElement("div");
    sub.className = "sub";
    sub.textContent = s.note;
    txt.append(nm, sub);
    const tag = document.createElement("div");
    tag.className = "tag";
    d.append(t, txt, tag);
    wrap.appendChild(d);
    rows.push({ root: d, tag: tag, def: s });
  });
}

function clockText(t) {
  const m = Math.floor(t / 60);
  const s = Math.floor(t % 60);
  return m + ":" + String(s).padStart(2, "0");
}

const hud = {
  tier: el("s-tier"),
  mass: el("s-mass"),
  score: el("s-score"),
  eaten: el("s-eaten"),
  time: el("s-time"),
  combo: el("s-combo"),
  comboWrap: el("s-combo-wrap"),
  growFill: el("grow-fill"),
  growText: el("grow-text"),
  stamFill: el("stam-fill"),
  stamText: el("stam-text"),
};

function updateHud(p) {
  hud.tier.textContent = p[4];
  hud.mass.textContent = Math.round(p[2]);
  hud.score.textContent = p[6];
  hud.eaten.textContent = p[5];
  hud.time.textContent = clockText(S.t);
  if (p[14] >= 3) {
    hud.comboWrap.classList.add("on");
    hud.combo.textContent = "x" + p[14];
  } else {
    hud.comboWrap.classList.remove("on");
  }

  const floor = S.goal[0];
  const next = S.goal[1];
  const ratio = p[4] >= 5 ? 1 : Math.max(0, Math.min(1, (p[2] - floor) / Math.max(1, next - floor)));
  hud.growFill.style.width = ratio * 100 + "%";
  hud.growText.textContent =
    p[4] >= 5 ? "ĐỈNH CHUỖI THỨC ĂN" : "Lên bậc " + (p[4] + 1) + " · " + Math.round(p[2]) + "/" + Math.round(next);
  hud.stamFill.style.width = Math.max(0, p[8]) * 100 + "%";
  hud.stamText.textContent = "Sức bơi " + Math.round(p[8] * 100) + "%";

  const remain = p[9];
  dashCool.style.transform = "scaleY(" + Math.min(1, remain / 1.5) + ")";
  dashSecs.style.opacity = remain > 0.05 ? 1 : 0;
  dashSecs.textContent = remain > 0.05 ? remain.toFixed(1) : "";
  dashSlot.classList.toggle("ready", remain <= 0.05 && p[8] > 0.3);

  const pr = p[2];
  for (const r of rows) {
    const fr = r.def.r;
    const me = r.def.tier === p[4];
    let cls = "row";
    let tag = "ngang cỡ";
    if (pr > fr * EAT_RATIO) {
      cls += " prey";
      tag = "ăn được";
    } else if (fr > pr * EAT_RATIO) {
      cls += " risk";
      tag = "nuốt bạn";
    }
    if (me) cls += " me";
    r.root.className = cls;
    r.tag.textContent = me ? "BẠN" : tag;
  }
}

/* ---------------------------- paint helpers ---------------------------- */

function cellHash(x, y) {
  let h = (Math.imul(x, 374761393) + Math.imul(y, 668265263)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967295;
}

function drawWater(cx, cy) {
  ctx.fillStyle = "#04121c";
  ctx.fillRect(0, 0, vw, vh);

  if (bg && bg.width) {
    const w = vw * 1.4;
    const h = w * (bg.height / bg.width);
    const hh = Math.max(h, vh * 1.25);
    ctx.save();
    ctx.globalAlpha = 0.72;
    ctx.drawImage(bg, vw * 0.5 - w * 0.5 - cx * 0.06, vh * 0.5 - hh * 0.5 - cy * 0.06, w, hh);
    ctx.restore();
  }

  const depth = ctx.createLinearGradient(0, 0, 0, vh);
  depth.addColorStop(0, "rgba(28,110,150,0.30)");
  depth.addColorStop(0.55, "rgba(4,26,44,0.16)");
  depth.addColorStop(1, "rgba(1,8,16,0.72)");
  ctx.fillStyle = depth;
  ctx.fillRect(0, 0, vw, vh);

  const t = S.t;
  ctx.save();
  ctx.globalCompositeOperation = "lighter";
  // God rays sweeping from the surface.
  for (let i = 0; i < 5; i++) {
    const bx = ((i * 0.19 + 0.06) * vw + Math.sin(t * 0.09 + i) * vw * 0.09) - cx * 0.03;
    const spread = 46 + i * 11;
    const g = ctx.createLinearGradient(bx, -40, bx + 190, vh);
    g.addColorStop(0, "rgba(150,225,255,0.10)");
    g.addColorStop(1, "rgba(150,225,255,0)");
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.moveTo(bx - spread * 0.4, -40);
    ctx.lineTo(bx + spread * 0.6, -40);
    ctx.lineTo(bx + 190 + spread, vh);
    ctx.lineTo(bx + 190 - spread, vh);
    ctx.closePath();
    ctx.fill();
  }
  // Caustic shimmer near the top.
  for (let i = 0; i < 14; i++) {
    const u = cellHash(i * 97, 13);
    const x = (u * 1.4 * vw - cx * 0.05 + Math.sin(t * 0.5 + i) * 40 + vw) % vw;
    const y = ((cellHash(i, 71) * 0.7) ** 1.6) * vh + Math.cos(t * 0.4 + i * 1.7) * 16;
    const r = 26 + cellHash(i, 991) * 70;
    const g = ctx.createRadialGradient(x, y, 0, x, y, r);
    g.addColorStop(0, "rgba(170,240,255,0.055)");
    g.addColorStop(1, "rgba(170,240,255,0)");
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(x, y, r, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.restore();
}

function drawMotes(cx, cy) {
  const step = 90;
  const x0 = Math.floor((cx - vw / 2) / step) * step;
  const y0 = Math.floor((cy - vh / 2) / step) * step;
  const ox = vw / 2 - cx;
  const oy = vh / 2 - cy;
  ctx.save();
  ctx.fillStyle = "rgba(190,235,255,0.16)";
  for (let gx = x0; gx <= x0 + vw + step; gx += step) {
    for (let gy = y0; gy <= y0 + vh + step; gy += step) {
      const h = cellHash(gx, gy);
      if (h > 0.62) continue;
      const drift = (S.t * (6 + h * 20)) % 400;
      const px = gx + (h * 911) % step + Math.sin((gy + drift) * 0.01) * 12;
      const py = gy + ((h * 577) % step) - drift * 0.25;
      ctx.globalAlpha = 0.1 + h * 0.22;
      ctx.beginPath();
      ctx.arc(px + ox, py + oy, 0.7 + h * 1.7, 0, Math.PI * 2);
      ctx.fill();
    }
  }
  ctx.restore();
}

function drawSeaweed(cx, cy) {
  const [ww, wh] = S.world;
  const step = 260;
  const ox = vw / 2 - cx;
  const oy = vh / 2 - cy;
  const x0 = Math.floor((cx - vw / 2) / step) * step;
  const y0 = Math.floor((cy - vh / 2) / step) * step;
  ctx.save();
  ctx.translate(ox, oy);
  ctx.lineCap = "round";
  for (let gx = x0; gx <= x0 + vw + step; gx += step) {
    for (let gy = y0; gy <= y0 + vh + step; gy += step) {
      const h = cellHash(gx * 7, gy * 3);
      if (h > 0.55) continue;
      const px = gx + (h * 911) % step;
      const py = gy + ((h * 577) % step) * 0.4;
      if (px < 20 || py < 20 || px > ww - 20 || py > wh - 10) continue;
      const n = 3 + ((h * 1000) % 3);
      const hgt = 34 + h * 74;
      ctx.strokeStyle = h > 0.4 ? "rgba(46,150,120,0.30)" : "rgba(30,110,140,0.30)";
      ctx.lineWidth = 3 + h * 3;
      ctx.beginPath();
      for (let i = 0; i < n; i++) {
        const sway = Math.sin(S.t * 1.1 + gx * 0.01 + i) * (hgt * 0.22);
        const bx = px + (i - n / 2) * 9;
        ctx.moveTo(bx, py);
        ctx.quadraticCurveTo(bx + sway * 0.5, py - hgt * 0.6, bx + sway, py - hgt);
      }
      ctx.stroke();
    }
  }
  ctx.restore();
}

/* One fish: sprite oriented along its heading, upright whichever way it swims. */
function drawFish(f, ox, oy, mine) {
  const sp = f[1];
  const r = f[4];
  const x = f[2] + ox;
  const y = f[3] + oy;
  const pad = r * 3;
  if (x < -pad || y < -pad || x > vw + pad || y > vh + pad) return;
  const head = f[5];
  const img = SPR[sp];
  const canEatMe = r > mine * EAT_RATIO;
  const edible = mine > r * EAT_RATIO;

  ctx.save();
  ctx.translate(x, y);

  // Contact shadow on the sand far below.
  ctx.globalAlpha = 0.16;
  ctx.fillStyle = "#000";
  ctx.beginPath();
  ctx.ellipse(0, r * 0.72, r * 1.05, r * 0.42, 0, 0, Math.PI * 2);
  ctx.fill();
  ctx.globalAlpha = 1;

  const flip = Math.cos(head) < 0;
  ctx.save();
  ctx.rotate(flip ? head + Math.PI : head);
  if (flip) ctx.scale(1, -1);
  const wig = Math.sin(f[6]) * 0.06;
  ctx.rotate(wig);
  if (img && img.width) {
    const w = r * 2.85;
    const h = w * (img.height / img.width);
    if (f[8] > 0.4) ctx.globalAlpha = 0.62; // perch lying in ambush
    ctx.drawImage(img, -w * 0.55, -h / 2, w, h);
    ctx.globalAlpha = 1;
  } else {
    ctx.fillStyle = TIER_TINT[sp];
    ctx.beginPath();
    ctx.ellipse(0, 0, r * 1.3, r * 0.72, 0, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.restore();

  if (f[9] > 0) {
    ctx.globalAlpha = Math.min(0.85, f[9] / 0.18);
    ctx.fillStyle = "#fff";
    ctx.beginPath();
    ctx.arc(0, 0, r * 0.95, 0, Math.PI * 2);
    ctx.fill();
    ctx.globalAlpha = 1;
  }

  // Readability layer: this reef is a size puzzle, so mark the answer.
  if (canEatMe) {
    ctx.strokeStyle = "rgba(255,90,110," + (0.5 + 0.35 * Math.sin(S.t * 6 + f[0])) + ")";
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.arc(0, 0, r * 1.42, 0, Math.PI * 2);
    ctx.stroke();
  } else if (edible) {
    ctx.strokeStyle = "rgba(95,224,168,0.5)";
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.arc(0, 0, r * 1.3, 0, Math.PI * 2);
    ctx.stroke();
  }
  if (f[7] > 0) {
    ctx.globalAlpha = Math.min(0.5, f[7] * 0.4);
    ctx.fillStyle = "#ff5a6e";
    ctx.beginPath();
    ctx.arc(0, 0, r * 1.15, 0, Math.PI * 2);
    ctx.fill();
    ctx.globalAlpha = 1;
  }
  ctx.restore();
}

function drawPlayer(cx, cy) {
  const p = S.player;
  const r = p[2];
  const x = vw / 2;
  const y = vh / 2;
  if (p[11]) {
    // Being digested: only bubbles and a fading ring.
    ctx.save();
    ctx.globalAlpha = 0.35;
    ctx.strokeStyle = "#ff5a6e";
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.arc(x, y, r * (1.6 - p[12] * 0.3), 0, Math.PI * 2);
    ctx.stroke();
    ctx.restore();
    return;
  }
  const head = p[3];
  const sp = Math.min(4, p[4] - 1);
  const img = SPR[sp] || SPR[0];

  ctx.save();
  ctx.translate(x, y);

  if (p[10] > 0) {
    ctx.globalAlpha = 0.18 + 0.12 * Math.sin(S.t * 9);
    ctx.strokeStyle = "#79e6ff";
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.arc(0, 0, r * 1.7, 0, Math.PI * 2);
    ctx.stroke();
    ctx.globalAlpha = 1;
  }

  ctx.globalAlpha = 0.18;
  ctx.fillStyle = "#000";
  ctx.beginPath();
  ctx.ellipse(0, r * 0.72, r * 1.05, r * 0.42, 0, 0, Math.PI * 2);
  ctx.fill();
  ctx.globalAlpha = 1;

  const blink = p[10] > 0 && Math.floor(S.t * 12) % 2 === 0;
  ctx.globalAlpha = blink ? 0.45 : 1;
  const flip = Math.cos(head) < 0;
  ctx.save();
  ctx.rotate(flip ? head + Math.PI : head);
  if (flip) ctx.scale(1, -1);
  ctx.rotate(Math.sin(p[16]) * 0.07);
  if (img && img.width) {
    const w = r * 2.9;
    const h = w * (img.height / img.width);
    ctx.drawImage(img, -w * 0.55, -h / 2, w, h);
  } else {
    ctx.fillStyle = "#79e6ff";
    ctx.beginPath();
    ctx.ellipse(0, 0, r * 1.3, r * 0.75, 0, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.restore();
  ctx.globalAlpha = 1;

  if (p[15] > 0) {
    ctx.globalAlpha = p[15];
    ctx.strokeStyle = "#b8f4ff";
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.arc(0, 0, r * (1.4 + (1 - p[15]) * 2.4), 0, Math.PI * 2);
    ctx.stroke();
    ctx.globalAlpha = 1;
  }
  ctx.restore();
}

function drawFx(cx, cy) {
  const ox = vw / 2 - cx;
  const oy = vh / 2 - cy;
  ctx.save();
  for (const e of S.fx) {
    const k = e[0];
    const t = e[5];
    const x = e[1] + ox;
    const y = e[2] + oy;
    const r = e[3];
    if (x < -160 || y < -160 || x > vw + 160 || y > vh + 160) continue;
    if (k === 0) {
      ctx.globalAlpha = Math.min(0.7, t * 0.9);
      ctx.strokeStyle = "rgba(200,245,255,0.75)";
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.stroke();
      ctx.fillStyle = "rgba(200,245,255,0.12)";
      ctx.fill();
    } else if (k === 1) {
      if (e[7] === 9) {
        // tier-up: a wide bright wave plus the new tier number
        ctx.globalAlpha = t * 0.8;
        const g = ctx.createRadialGradient(x, y, 0, x, y, r * (1.3 - t * 0.3));
        g.addColorStop(0, "rgba(200,250,255,0.45)");
        g.addColorStop(1, "rgba(120,230,255,0)");
        ctx.fillStyle = g;
        ctx.beginPath();
        ctx.arc(x, y, r * (1.3 - t * 0.3), 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = "rgba(184,244,255,0.9)";
        ctx.lineWidth = 3 * t + 1;
        ctx.beginPath();
        ctx.arc(x, y, r * (1.25 - t * 0.85), 0, Math.PI * 2);
        ctx.stroke();
        if (e[6] > 0) {
          ctx.globalAlpha = Math.min(1, t * 1.5);
          ctx.font = "800 26px system-ui, sans-serif";
          ctx.textAlign = "center";
          ctx.fillStyle = "#b8f4ff";
          ctx.fillText("BẬC " + e[6], x, y - r * 0.55);
        }
      } else {
        ctx.globalAlpha = t;
        ctx.strokeStyle = "rgba(255,255,255,0.7)";
        ctx.lineWidth = 2.4 * t + 0.6;
        ctx.beginPath();
        ctx.arc(x, y, r * (1.25 - t * 0.9), 0, Math.PI * 2);
        ctx.stroke();
        if (e[6] > 0) {
          ctx.globalAlpha = Math.min(1, t * 1.4);
          ctx.font = "800 15px system-ui, sans-serif";
          ctx.textAlign = "center";
          ctx.lineWidth = 3;
          ctx.strokeStyle = "rgba(2,10,18,0.8)";
          ctx.strokeText("+" + e[6], x, y - r * 0.7 - (1 - t) * 22);
          ctx.fillStyle = TIER_TINT[e[7]] || "#fff";
          ctx.fillText("+" + e[6], x, y - r * 0.7 - (1 - t) * 22);
        }
      }
    } else if (k === 2) {
      ctx.globalAlpha = t * 0.85;
      ctx.fillStyle = TIER_TINT[e[7]] || "#cfe";
      ctx.beginPath();
      ctx.arc(x, y, r * t, 0, Math.PI * 2);
      ctx.fill();
    } else if (k === 3) {
      // ink cloud
      ctx.globalAlpha = t * 0.55;
      const g = ctx.createRadialGradient(x, y, 0, x, y, r * (1.5 - t * 0.5));
      g.addColorStop(0, "rgba(6,14,26,0.95)");
      g.addColorStop(1, "rgba(6,14,26,0)");
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(x, y, r * (1.5 - t * 0.5), 0, Math.PI * 2);
      ctx.fill();
    } else if (k === 4) {
      // anglerfish lure
      const rr = r * (2.6 + Math.sin(S.t * 5 + e[1]) * 0.5);
      ctx.globalCompositeOperation = "lighter";
      const g = ctx.createRadialGradient(x, y, 0, x, y, rr);
      g.addColorStop(0, "rgba(214,178,255,0.85)");
      g.addColorStop(0.4, "rgba(150,110,255,0.25)");
      g.addColorStop(1, "rgba(150,110,255,0)");
      ctx.fillStyle = g;
      ctx.globalAlpha = t;
      ctx.beginPath();
      ctx.arc(x, y, rr, 0, Math.PI * 2);
      ctx.fill();
      ctx.globalCompositeOperation = "source-over";
    }
  }
  ctx.restore();
}

/* Red chevrons on the screen edge for predators we cannot see. */
function drawThreatEdges(cx, cy, pr) {
  const ox = vw / 2 - cx;
  const oy = vh / 2 - cy;
  const seen = [];
  for (const f of S.fish) {
    if (!(f[4] > pr * EAT_RATIO)) continue;
    const x = f[2] + ox;
    const y = f[3] + oy;
    if (x > -60 && y > -60 && x < vw + 60 && y < vh + 60) continue;
    const d = Math.hypot(x - vw / 2, y - vh / 2);
    if (d > 1100) continue;
    seen.push([Math.atan2(y - vh / 2, x - vw / 2), f[4] / 60, d]);
  }
  if (!seen.length) return;
  seen.sort((a, b) => a[2] - b[2]);
  ctx.save();
  for (let i = 0; i < Math.min(4, seen.length); i++) {
    const ang = seen[i][0];
    const rad = Math.min(vw, vh) / 2 - 34;
    const x = vw / 2 + Math.cos(ang) * rad;
    const y = vh / 2 + Math.sin(ang) * rad;
    const pulse = 0.45 + 0.35 * Math.sin(S.t * 5 + i);
    ctx.translate(x, y);
    ctx.rotate(ang);
    ctx.globalAlpha = pulse;
    ctx.fillStyle = "#ff5a6e";
    ctx.beginPath();
    ctx.moveTo(14, 0);
    ctx.lineTo(-8, -10);
    ctx.lineTo(-4, 0);
    ctx.lineTo(-8, 10);
    ctx.closePath();
    ctx.fill();
    ctx.rotate(-ang);
    ctx.translate(-x, -y);
  }
  ctx.restore();
}

function drawDanger(pr) {
  if (pr <= 0.02) return;
  const pulse = 0.5 + 0.5 * Math.sin(S.t * (4 + pr * 7));
  const a = pr * pr * (0.28 + pulse * 0.2);
  const g = ctx.createRadialGradient(vw / 2, vh / 2, Math.min(vw, vh) * 0.22, vw / 2, vh / 2, Math.max(vw, vh) * 0.7);
  g.addColorStop(0, "rgba(255,20,50,0)");
  g.addColorStop(1, "rgba(255,20,50," + a.toFixed(3) + ")");
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, vw, vh);
}

function drawCursor() {
  const x = aimX + vw / 2;
  const y = aimY + vh / 2;
  ctx.save();
  ctx.strokeStyle = "rgba(220,250,255,0.7)";
  ctx.lineWidth = 1.5;
  ctx.beginPath();
  ctx.arc(x, y, 8, 0, Math.PI * 2);
  ctx.moveTo(x - 13, y);
  ctx.lineTo(x - 4, y);
  ctx.moveTo(x + 4, y);
  ctx.lineTo(x + 13, y);
  ctx.moveTo(x, y - 13);
  ctx.lineTo(x, y - 4);
  ctx.moveTo(x, y + 4);
  ctx.lineTo(x, y + 13);
  ctx.stroke();
  ctx.restore();
}

function drawMini() {
  const [ww, wh] = S.world;
  const s = Math.min(mini.width / ww, mini.height / wh);
  const offx = (mini.width - ww * s) / 2;
  const offy = (mini.height - wh * s) / 2;
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  if (mini.width !== Math.round(196 * dpr)) {
    mini.width = Math.round(196 * dpr);
    mini.height = Math.round(140 * dpr);
  }
  mctx.clearRect(0, 0, mini.width, mini.height);
  mctx.fillStyle = "rgba(4,20,32,0.9)";
  mctx.fillRect(offx, offy, ww * s, wh * s);
  mctx.strokeStyle = "rgba(121,230,255,0.3)";
  mctx.lineWidth = 1;
  mctx.strokeRect(offx, offy, ww * s, wh * s);
  const pr = S.player[2];
  for (const f of S.fish) {
    const threat = f[4] > pr * EAT_RATIO;
    mctx.fillStyle = threat ? "#ff5a6e" : pr > f[4] * EAT_RATIO ? "rgba(95,224,168,0.85)" : TIER_TINT[f[1]];
    const r = threat ? 2.6 : 1.6;
    mctx.beginPath();
    mctx.arc(offx + f[2] * s, offy + f[3] * s, r, 0, Math.PI * 2);
    mctx.fill();
  }
  mctx.strokeStyle = "rgba(255,255,255,0.25)";
  mctx.strokeRect(
    offx + (S.player[0] - vw / 2) * s,
    offy + (S.player[1] - vh / 2) * s,
    vw * s,
    vh * s
  );
  mctx.fillStyle = "#eaf9ff";
  mctx.beginPath();
  mctx.arc(offx + S.player[0] * s, offy + S.player[1] * s, 3, 0, Math.PI * 2);
  mctx.fill();
}

/* ------------------------------ cues ------------------------------ */

function readCues(cue) {
  if (!cue) return;
  if (cue & 0x01) sfxEat(((cue >> 8) & 0xff) || 1, S.player[2] > 60);
  if (cue & 0x08) sfxDash();
  if (cue & 0x10) sfxTier((cue >> 16) & 0xff);
  if (cue & 0x40) sfxDeath();
}

/* ----------------------------- render ----------------------------- */

let S = null;
let lastHud = 0;
let lastBeat = 0;
const decoder = new TextDecoder();

// A raw ipc::Response arrives as an ArrayBuffer; the JSON text variants need parsing.
function decode(raw) {
  if (raw instanceof ArrayBuffer) return JSON.parse(decoder.decode(raw));
  if (ArrayBuffer.isView(raw)) return JSON.parse(decoder.decode(raw));
  if (typeof raw === "string") return JSON.parse(raw);
  return raw;
}

function render(now) {
  requestAnimationFrame(render);
  if (!S || !S.player || !S.goal) return;

  if (window.innerWidth !== vw || window.innerHeight !== vh) resize();

  const p = S.player;
  let cx = p[0];
  let cy = p[1];
  if (S.shake > 0.1) {
    cx += (Math.random() - 0.5) * S.shake * 2.4;
    cy += (Math.random() - 0.5) * S.shake * 2.4;
  }
  const ox = vw / 2 - cx;
  const oy = vh / 2 - cy;

  drawWater(cx, cy);
  drawMotes(cx, cy);
  drawSeaweed(cx, cy);
  drawFx(cx, cy);

  for (const f of S.fish) drawFish(f, ox, oy, p[2]);
  drawPlayer(cx, cy);
  drawThreatEdges(cx, cy, p[2]);
  drawDanger(p[13]);
  if (mouseSeen) drawCursor();
  drawMini();

  pauseEl.classList.toggle("hidden", !S.paused || p[11] === 1);
  if (p[11]) {
    deathEl.classList.remove("hidden");
    deathSub.textContent =
      "Bị nuốt sau " + clockText(S.t) + " · hồi sinh sau " + Math.max(0, p[12]).toFixed(1) + "s · nhỏ đi 38%";
  } else {
    deathEl.classList.add("hidden");
  }

  if (p[13] > 0.35) {
    lastBeat += 1;
    const gap = Math.max(9, Math.round(58 - p[13] * 44));
    if (lastBeat > gap) {
      lastBeat = 0;
      sfxBeat(p[13]);
    }
  } else {
    lastBeat = 0;
  }
  if (!p[11] && Math.hypot(p[0] - (S.px || p[0]), p[1] - (S.py || p[1])) > 3 && Math.random() < 0.03) {
    sfxPop();
  }
  S.px = p[0];
  S.py = p[1];

  if (now - lastHud > 40) {
    lastHud = now;
    updateHud(p);
  }
}
requestAnimationFrame(render);

/* ------------------------------ driver ------------------------------ */

function fail(msg, ok) {
  statusEl.classList.remove("hidden");
  statusEl.classList.toggle("bad", !ok);
  statusEl.classList.toggle("ok", !!ok);
  statusEl.textContent = msg;
}

async function pump() {
  let ok = false;
  while (true) {
    if (!invoke) {
      fail("Mở app bằng Tauri để có cầu IPC (window.__TAURI__ không tồn tại).");
      await sleep(1000);
      continue;
    }
    const [mx, my] = moveVector();
    const dash = dashBit;
    dashBit = 0;
    try {
      S = decode(await invoke("tick", { ax: aimX, ay: aimY, mx, my, dash }));
      readCues(S.cue);
      if (!ok) {
        ok = true;
        statusEl.classList.add("hidden");
      }
    } catch (err) {
      fail("Lỗi IPC: " + err);
      await sleep(250);
    }
  }
}

function sleep(ms) {
  return new Promise((r) => setTimeout(r, 1000 * ms));
}

window.addEventListener("error", (e) => fail("JS: " + (e.message || e.error)));

/* ---------------------------- auto update ---------------------------- */

async function checkForUpdate(manual) {
  if (!invoke) return;
  updateBtn.disabled = true;
  if (manual) fail("Đang kiểm tra bản mới trên GitHub…");
  try {
    const u = await invoke("check_update");
    updateBtn.disabled = false;
    if (!u) {
      if (manual) fail("Bạn đang ở bản " + (appVersion || "?") + ", mới nhất.", true);
      else statusEl.classList.add("hidden");
      return;
    }
    updateBtn.textContent = "Nâng cấp lên " + u.version;
    updateBtn.classList.add("hot");
    updateBtn.onclick = installUpdate;
    fail("Bản mới " + u.version + " sẵn sàng — bấm 'Nâng cấp'.", true);
  } catch (err) {
    updateBtn.disabled = false;
    if (manual) fail("Cập nhật: " + err);
  }
}

async function installUpdate() {
  updateBtn.disabled = true;
  updateBtn.classList.remove("hot");
  updateBtn.textContent = "Đang tải…";
  if (Tauri && Tauri.event) {
    Tauri.event
      .listen("update-progress", (e) => {
        const total = e.payload && e.payload.total;
        const got = (e.payload && e.payload.chunk) || 0;
        updateBtn.textContent = total ? "Đang tải " + Math.round((got / total) * 100) + "%" : "Đang tải…";
      })
      .catch(() => {});
  }
  try {
    const v = await invoke("apply_update");
    updateBtn.textContent = "Đã cài " + v;
    fail("Đã cài " + v + " — app đang tự khởi động lại.", true);
    await invoke("relaunch");
  } catch (err) {
    updateBtn.disabled = false;
    updateBtn.textContent = "Kiểm tra bản mới";
    fail("Cài thất bại: " + err);
  }
}

updateBtn.addEventListener("click", () => {
  audioKick();
  checkForUpdate(true);
});

/* ------------------------------- boot ------------------------------- */

(async function boot() {
  if (invoke) {
    try {
      specs = await invoke("meta");
    } catch (err) {
      specs = [];
    }
  }
  if (!specs.length) {
    specs = [
      { tier: 1, name: "Cá Bột", en: "Fry", r: 11, note: "Boi thanh dan" },
      { tier: 2, name: "Cá Nhỏ", en: "Minnow", r: 19, note: "Dan dong dac" },
      { tier: 3, name: "Cá Vược", en: "Perch", r: 33, note: "An mon roi phong nhanh" },
      { tier: 4, name: "Cá Mập", en: "Shark", r: 58, note: "Di dan, bao vay" },
      { tier: 5, name: "Cá Đèn Sâu", en: "Angler", r: 96, note: "Ke thu dinh bang" },
    ];
  }
  buildChain(specs);
  pump();
  try {
    const info = await invoke("app_info");
    appVersion = info.version || "";
    el("ver").textContent = "v" + appVersion;
    if (!info.bundled) {
      updateBtn.textContent = "Bản dựng (dev)";
    } else {
      setTimeout(() => checkForUpdate(false), 4000);
    }
  } catch (err) {
    updateBtn.textContent = "Không rõ phiên bản";
  }
})();
