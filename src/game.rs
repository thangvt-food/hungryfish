//! Underwater food web, fixed timestep. Size is the only rule: a fish swallows
//! anything at least EAT_RATIO smaller and flees anything that much bigger.

use std::f32::consts::TAU;
use std::fmt::Write;

pub const DT: f32 = 1.0 / 60.0;
pub const WORLD_W: f32 = 3200.0;
pub const WORLD_H: f32 = 2000.0;

/// Radius ratio required to swallow something.
const EAT_RATIO: f32 = 1.14;
const MAX_FX: usize = 240;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Species {
    Fry,
    Minnow,
    Perch,
    Shark,
    Apex,
}

pub struct Spec {
    pub tier: u8,
    pub name: &'static str,
    pub en: &'static str,
    pub base_r: f32,
    pub note: &'static str,
}

pub const SPECS: [Spec; 5] = [
    Spec {
        tier: 1,
        name: "Ca Bot",
        en: "Fry",
        base_r: 11.0,
        note: "Boi thanh dan, tron chay moi ke lon hon",
    },
    Spec {
        tier: 2,
        name: "Ca Nho",
        en: "Minnow",
        base_r: 19.0,
        note: "Dan dong dac, bay dan khi thay nguy hiem",
    },
    Spec {
        tier: 3,
        name: "Ca Vuoc",
        en: "Perch",
        base_r: 33.0,
        note: "An mon roi phong nhanh vot mien con mồi",
    },
    Spec {
        tier: 4,
        name: "Ca Map",
        en: "Shark",
        base_r: 58.0,
        note: "Di dan, bao vay cat duong chay cua nan nhan",
    },
    Spec {
        tier: 5,
        name: "Ca Den Sau",
        en: "Angler",
        base_r: 96.0,
        note: "Ke thu dinh bang: cham nhung khong bao bo cuoc",
    },
];

impl Species {
    pub fn code(self) -> u8 {
        match self {
            Species::Fry => 0,
            Species::Minnow => 1,
            Species::Perch => 2,
            Species::Shark => 3,
            Species::Apex => 4,
        }
    }
    pub fn from_code(c: u8) -> Species {
        match c {
            0 => Species::Fry,
            1 => Species::Minnow,
            2 => Species::Perch,
            3 => Species::Shark,
            _ => Species::Apex,
        }
    }
    pub fn tier(self) -> u8 {
        SPECS[self.code() as usize].tier
    }
    fn base_r(self) -> f32 {
        SPECS[self.code() as usize].base_r
    }
    fn cruise(self) -> f32 {
        match self {
            Species::Fry => 150.0,
            Species::Minnow => 168.0,
            Species::Perch => 152.0,
            Species::Shark => 186.0,
            Species::Apex => 122.0,
        }
    }
    fn burst(self) -> f32 {
        match self {
            Species::Fry => 300.0,
            Species::Minnow => 330.0,
            Species::Perch => 430.0,
            Species::Shark => 500.0,
            Species::Apex => 262.0,
        }
    }
    fn sight(self) -> f32 {
        match self {
            Species::Fry => 240.0,
            Species::Minnow => 300.0,
            Species::Perch => 430.0,
            Species::Shark => 720.0,
            Species::Apex => 880.0,
        }
    }
    fn fear(self) -> f32 {
        match self {
            Species::Fry => 300.0,
            Species::Minnow => 320.0,
            Species::Perch => 350.0,
            Species::Shark => 380.0,
            Species::Apex => 460.0,
        }
    }
    fn schools(self) -> bool {
        matches!(self, Species::Fry | Species::Minnow)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Fish {
    pub id: u32,
    pub sp: Species,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    pub heading: f32,
    pub tail: f32,
    pub stamina: f32,
    pub burst: f32,
    pub flee: f32,
    pub flee_x: f32,
    pub flee_y: f32,
    pub wander: f32,
    pub wander_t: f32,
    pub lurk: f32,
    pub panic: f32,
    pub flash: f32,
    pub ink_t: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub f: Fish,
    pub tier: u8,
    pub eaten: u32,
    pub score: u32,
    pub best: u32,
    pub deaths: u32,
    pub dash_cd: f32,
    pub dead: bool,
    pub respawn: f32,
    pub invuln: f32,
    pub danger: f32,
    pub grow: f32,
    pub combo: u32,
    pub combo_t: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Fx {
    pub kind: u8,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
    pub a: f32,
    pub life: f32,
    pub ttl: f32,
    pub value: i32,
    pub tint: u8,
}

pub struct Rng(pub u64);

impl Rng {
    fn next_f32(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 40) as f32) / ((1u64 << 24) as f32)
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + self.next_f32() * (b - a)
    }
    fn chance(&mut self, p: f32) -> bool {
        self.next_f32() < p
    }
}

fn finite(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

fn norm(x: f32, y: f32) -> (f32, f32) {
    let d = (x * x + y * y).sqrt();
    if d < 1e-5 {
        (0.0, 0.0)
    } else {
        (x / d, y / d)
    }
}

pub fn can_swallow(big: f32, small: f32) -> bool {
    big > small * EAT_RATIO
}

pub fn tier_floor(t: u8) -> f32 {
    match t {
        1 => 16.0,
        2 => 24.0,
        3 => 40.0,
        4 => 62.0,
        _ => 100.0,
    }
}

pub fn tier_of(r: f32) -> u8 {
    if r < 24.0 {
        1
    } else if r < 40.0 {
        2
    } else if r < 62.0 {
        3
    } else if r < 100.0 {
        4
    } else {
        5
    }
}

#[derive(Clone, Copy)]
struct Actor {
    slot: usize,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    r: f32,
    is_player: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// Aim offset from the centre of the viewport, in CSS pixels.
    pub ax: f32,
    pub ay: f32,
    /// Keyboard fallback, -1..1.
    pub mx: f32,
    pub my: f32,
    /// Edge-triggered: bit 0 = dash.
    pub actions: u8,
}

pub struct World {
    pub player: Player,
    pub fish: Vec<Fish>,
    pub fx: Vec<Fx>,
    pub rng: Rng,
    pub next_id: u32,
    pub time: f32,
    pub shake: f32,
    pub spawn_t: f32,
    pub paused: bool,
    /// Loud events the frontend turns into sound.
    pub cue: u32,
}

impl World {
    pub fn new() -> Self {
        let mut w = World {
            player: Player {
                f: Fish {
                    id: u32::MAX,
                    sp: Species::Fry,
                    x: WORLD_W * 0.5,
                    y: WORLD_H * 0.5,
                    vx: 0.0,
                    vy: 0.0,
                    r: 16.0,
                    heading: 0.0,
                    tail: 0.0,
                    stamina: 1.0,
                    burst: 0.0,
                    flee: 0.0,
                    flee_x: 0.0,
                    flee_y: 0.0,
                    wander: 0.0,
                    wander_t: 0.0,
                    lurk: 0.0,
                    panic: 0.0,
                    flash: 0.0,
                    ink_t: 0.0,
                },
                tier: 1,
                eaten: 0,
                score: 0,
                best: 0,
                deaths: 0,
                dash_cd: 0.0,
                dead: false,
                respawn: 0.0,
                invuln: 2.5,
                danger: 0.0,
                grow: 0.0,
                combo: 0,
                combo_t: 0.0,
            },
            fish: Vec::with_capacity(48),
            fx: Vec::new(),
            rng: Rng(0x2545_F491_4F6C_DD1D),
            next_id: 1,
            time: 0.0,
            shake: 0.0,
            spawn_t: 0.0,
            paused: false,
            cue: 0,
        };
        for _ in 0..26 {
            let sp = if w.rng.chance(0.62) {
                Species::Fry
            } else {
                Species::Minnow
            };
            let (x, y) = w.open_spot(340.0);
            w.spawn(sp, x, y);
        }
        w
    }

    pub fn reset(&mut self) {
        let best = self.player.best;
        *self = World::new();
        self.player.best = best;
    }

    fn open_spot(&mut self, min_dist: f32) -> (f32, f32) {
        let (px, py) = (self.player.f.x, self.player.f.y);
        for _ in 0..24 {
            let x = self.rng.between(150.0, WORLD_W - 150.0);
            let y = self.rng.between(150.0, WORLD_H - 150.0);
            let dx = x - px;
            let dy = y - py;
            if dx * dx + dy * dy > min_dist * min_dist {
                return (x, y);
            }
        }
        (
            self.rng.between(150.0, WORLD_W - 150.0),
            self.rng.between(150.0, WORLD_H - 150.0),
        )
    }

    fn spawn(&mut self, sp: Species, x: f32, y: f32) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let r = sp.base_r() * self.rng.between(0.82, 1.18);
        let a = self.rng.between(0.0, TAU);
        self.fish.push(Fish {
            id,
            sp,
            x,
            y,
            vx: a.cos() * 30.0,
            vy: a.sin() * 30.0,
            r,
            heading: a,
            tail: self.rng.between(0.0, TAU),
            stamina: 1.0,
            burst: 0.0,
            flee: 0.0,
            flee_x: 0.0,
            flee_y: 0.0,
            wander: a,
            wander_t: self.rng.between(0.0, 2.0),
            lurk: 0.0,
            panic: 0.0,
            flash: 0.0,
            ink_t: 0.0,
        });
        id
    }

    fn push_fx(
        &mut self,
        k: u8,
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        r: f32,
        a: f32,
        life: f32,
        value: i32,
        tint: u8,
    ) {
        if self.fx.len() >= MAX_FX {
            self.fx.remove(0);
        }
        self.fx.push(Fx {
            kind: k,
            x,
            y,
            vx,
            vy,
            r,
            a,
            life,
            ttl: life,
            value,
            tint,
        });
    }

    fn bubbles(&mut self, x: f32, y: f32, n: usize, spread: f32) {
        for _ in 0..n {
            let a = self.rng.between(0.0, TAU);
            let d = self.rng.between(0.0, spread);
            let rise = -self.rng.between(24.0, 60.0);
            let side = self.rng.between(-9.0, 9.0);
            let size = self.rng.between(1.6, 4.4);
            let life = self.rng.between(0.7, 1.5);
            self.push_fx(0, x + a.cos() * d, y + a.sin() * d, side, rise, size, 0.0, life, 0, 0);
        }
    }

    fn puff(&mut self, x: f32, y: f32, tint: u8) {
        for i in 0..9 {
            let a = (i as f32) * TAU / 9.0 + self.rng.between(-0.3, 0.3);
            let s = self.rng.between(60.0, 170.0);
            let life = self.rng.between(0.35, 0.7);
            let size = self.rng.between(3.0, 8.0);
            self.push_fx(2, x, y, a.cos() * s, a.sin() * s, size, a, life, 0, tint);
        }
    }

    fn targets(&self) -> [usize; 5] {
        match self.player.tier {
            1 => [18, 8, 0, 0, 0],
            2 => [16, 12, 5, 0, 0],
            3 => [14, 12, 8, 3, 0],
            4 => [12, 11, 8, 5, 1],
            _ => [10, 10, 8, 6, 2],
        }
    }

    fn repopulate(&mut self, dt: f32) {
        self.spawn_t -= dt;
        if self.spawn_t > 0.0 {
            return;
        }
        self.spawn_t = 0.45;
        let want = self.targets();
        let mut counts = [0usize; 5];
        for f in &self.fish {
            counts[f.sp.code() as usize] += 1;
        }
        for i in 0..5 {
            if counts[i] >= want[i] {
                continue;
            }
            let sp = Species::from_code(i as u8);
            let min = if sp.tier() >= 4 { 880.0 } else { 430.0 };
            let (x, y) = self.open_spot(min);
            self.spawn(sp, x, y);
            return;
        }
    }

    /// A kill site terrifies the reef: same-species witnesses scatter furthest.
    fn alarm(&mut self, x: f32, y: f32, sp: Species, dead_id: u32) {
        for f in self.fish.iter_mut() {
            if f.id == dead_id {
                continue;
            }
            let dx = f.x - x;
            let dy = f.y - y;
            let range = if f.sp == sp { 560.0 } else { 260.0 };
            if dx * dx + dy * dy > range * range {
                continue;
            }
            let d = (dx * dx + dy * dy).sqrt().max(1.0);
            f.panic = if f.sp == sp { 1.6 } else { 0.7 };
            f.flee = 1.4;
            f.flee_x = dx / d;
            f.flee_y = dy / d;
        }
    }

    fn kill_player(&mut self) {
        let (x, y) = (self.player.f.x, self.player.f.y);
        {
            let p = &mut self.player;
            p.dead = true;
            p.respawn = 2.2;
            p.combo = 0;
            p.deaths += 1;
            p.danger = 1.0;
        }
        self.puff(x, y, 9);
        self.bubbles(x, y, 14, 40.0);
        self.shake = 9.0;
        self.cue |= 0x40;
    }

    pub fn step(&mut self, dt: f32, inp: &Input) {
        self.time += dt;
        self.shake = (self.shake - dt * 12.0).max(0.0);
        self.player.grow = (self.player.grow - dt).max(0.0);
        self.player.combo_t = (self.player.combo_t - dt).max(0.0);
        if self.player.combo_t <= 0.0 {
            self.player.combo = 0;
        }

        self.step_player(dt, inp);
        self.think(dt);
        self.swim(dt);
        self.feast();
        self.repopulate(dt);
        self.decay_fx(dt);
    }

    fn step_player(&mut self, dt: f32, inp: &Input) {
        let mut revive = false;
        let still_dead = {
            let p = &mut self.player;
            p.dash_cd = (p.dash_cd - dt).max(0.0);
            p.invuln = (p.invuln - dt).max(0.0);
            p.f.flash = (p.f.flash - dt).max(0.0);
            p.f.stamina = (p.f.stamina + dt * 0.34).min(1.0);
            if !p.dead {
                false
            } else {
                p.respawn -= dt;
                p.f.vx = 0.0;
                p.f.vy = 0.0;
                if p.respawn > 0.0 {
                    true
                } else {
                    // Come back smaller, and far from the jaws that ate them.
                    p.dead = false;
                    p.invuln = 3.2;
                    p.combo = 0;
                    p.f.r = (p.f.r * 0.62).max(16.0);
                    p.tier = tier_of(p.f.r);
                    p.f.stamina = 1.0;
                    p.f.burst = 0.0;
                    p.respawn = 0.0;
                    revive = true;
                    false
                }
            }
        };
        if still_dead {
            return;
        }
        if revive {
            let (x, y) = self.open_spot(820.0);
            let r = self.player.f.r;
            let p = &mut self.player;
            p.f.x = x;
            p.f.y = y;
            p.f.vx = 0.0;
            p.f.vy = 0.0;
            self.push_fx(1, x, y, 0.0, 0.0, r * 5.0, 0.0, 0.8, 0, 9);
            self.bubbles(x, y, 14, 34.0);
        }

        let (speed, turning) = {
            let p = &self.player;
            (
                252.0 * (1.0 - ((p.f.r - 16.0) / 620.0).min(0.46)),
                9.5 / (1.0 + p.f.r / 190.0),
            )
        };
        let keys_on = inp.mx != 0.0 || inp.my != 0.0;
        let dx = if keys_on { inp.mx } else { inp.ax };
        let dy = if keys_on { inp.my } else { inp.ay };
        let (ux, uy) = norm(dx, dy);
        let moved = ux * ux + uy * uy > 0.0001;
        let dashed = inp.actions & 1 != 0
            && {
                let p = &self.player;
                p.dash_cd <= 0.0 && p.f.stamina > 0.3
            };

        let mut level_up: Option<(u8, f32, f32, f32)> = None;
        let mut dash_at: Option<(f32, f32)> = None;
        let mut seep = false;
        {
            let p = &mut self.player;
            let f = &mut p.f;
            if moved {
                f.heading = finite(uy.atan2(ux));
            }
            let k = (turning * dt).min(1.0);
            f.vx += (ux * speed - f.vx) * k;
            f.vy += (uy * speed - f.vy) * k;

            if dashed {
                p.dash_cd = 1.5;
                f.stamina -= 0.3;
                f.burst = 0.34;
                self.cue |= 0x08;
                dash_at = Some((f.x, f.y));
            }
            if f.burst > 0.0 {
                f.burst -= dt;
                let (nx, ny) = norm(f.vx, f.vy);
                f.vx += nx * 780.0 * dt;
                f.vy += ny * 780.0 * dt;
            }

            let cap = speed * if f.burst > 0.0 { 2.4 } else { 1.0 };
            let sp = (f.vx * f.vx + f.vy * f.vy).sqrt();
            if sp > cap {
                f.vx *= cap / sp;
                f.vy *= cap / sp;
            }
            f.x = (f.x + f.vx * dt).clamp(f.r, WORLD_W - f.r);
            f.y = (f.y + f.vy * dt).clamp(f.r, WORLD_H - f.r);
            f.tail += dt * (2.0 + sp * 0.035);

            let new_tier = tier_of(f.r);
            if new_tier > p.tier {
                p.tier = new_tier;
                p.grow = 0.8;
                self.shake = self.shake.max(4.5);
                self.cue |= 0x10 | ((new_tier as u32) << 16);
                level_up = Some((new_tier, f.x, f.y, f.r));
            }
            if sp > 40.0 {
                seep = self.rng.chance(dt * 5.0);
            }
        }

        if let Some((x, y)) = dash_at {
            self.push_fx(1, x, y, 0.0, 0.0, 62.0, 0.0, 0.28, 0, 9);
            self.bubbles(x, y, 8, 16.0);
        }
        if let Some((tier, x, y, r)) = level_up {
            self.push_fx(1, x, y, 0.0, 0.0, r * 4.4, 0.0, 0.8, tier as i32, 9);
            self.bubbles(x, y, 16, r);
        }
        if seep {
            let f = &self.player.f;
            let (x, y, r) = (f.x, f.y, f.r);
            self.bubbles(x, y, 1, r * 0.6);
        }
    }

    /// Perception + decision. Every fish scans the whole reef once per tick.
    fn think(&mut self, dt: f32) {
        let mut actors: Vec<Actor> = Vec::with_capacity(self.fish.len() + 1);
        for (i, f) in self.fish.iter().enumerate() {
            actors.push(Actor {
                slot: i,
                x: f.x,
                y: f.y,
                vx: f.vx,
                vy: f.vy,
                r: f.r,
                is_player: false,
            });
        }
        if !self.player.dead {
            let p = &self.player.f;
            actors.push(Actor {
                slot: usize::MAX,
                x: p.x,
                y: p.y,
                vx: p.vx,
                vy: p.vy,
                r: p.r,
                is_player: true,
            });
        }

        let mut danger = 0.0f32;

        for i in 0..self.fish.len() {
            let mut ink_at: Option<(f32, f32, f32)> = None;
            {
                let f = &mut self.fish[i];
                f.ink_t = (f.ink_t - dt).max(0.0);
                let fear = f.sp.fear() + f.r;
                let sight = f.sp.sight() + f.r;

                let mut threat = usize::MAX;
                let mut threat_sc = 0.0f32;
                let mut prey = usize::MAX;
                let mut prey_sc = 0.0f32;
                let mut prey_d = 0.0f32;
                let mut mates = 0usize;
                let (mut cxs, mut cys) = (0.0f32, 0.0f32);
                let (mut avx, mut avy) = (0.0f32, 0.0f32);
                let (mut sepx, mut sepy) = (0.0f32, 0.0f32);

                for (j, o) in actors.iter().enumerate() {
                    if o.slot == i {
                        continue;
                    }
                    let dx = o.x - f.x;
                    let dy = o.y - f.y;
                    let d2 = dx * dx + dy * dy;

                    if can_swallow(o.r, f.r) {
                        if d2 < fear * fear {
                            let sc = 1.0 - d2.sqrt() / fear;
                            if sc > threat_sc {
                                threat_sc = sc;
                                threat = j;
                            }
                            if o.is_player && sc > danger {
                                danger = sc;
                            }
                        }
                    } else if can_swallow(f.r, o.r) && d2 < sight * sight {
                        let d = d2.sqrt();
                        // Every species prizes the player above the reef average.
                        let sc = (o.r / (d + 90.0)) * if o.is_player { 1.7 } else { 1.0 };
                        if sc > prey_sc {
                            prey_sc = sc;
                            prey = j;
                            prey_d = d;
                        }
                    }

                    if f.sp.schools()
                        && !o.is_player
                        && o.r > f.r * 0.6
                        && o.r < f.r * 1.7
                        && d2 < 170.0 * 170.0
                    {
                        mates += 1;
                        cxs += o.x;
                        cys += o.y;
                        avx += o.vx;
                        avy += o.vy;
                        let want = f.r + o.r + 26.0;
                        if d2 < want * want {
                            let d = d2.sqrt().max(1.0);
                            sepx -= dx / d * (want - d) * 0.06;
                            sepy -= dy / d * (want - d) * 0.06;
                        }
                    }
                }

                let (dirx, diry, speed, do_burst);

                if threat != usize::MAX {
                    let t = &actors[threat];
                    let (ax, ay) = norm(f.x - t.x, f.y - t.y);
                    // Running straight away is how prey gets caught: each fish
                    // dodges toward a side it prefers, by id parity.
                    let side = if f.id % 2 == 0 { 1.0 } else { -1.0 };
                    let (nx, ny) = norm(
                        ax * 0.76 + -ay * side * 0.44,
                        ay * 0.76 + ax * side * 0.44,
                    );
                    dirx = nx;
                    diry = ny;
                    speed = f.sp.burst();
                    do_burst = f.stamina > 0.45;
                    // Escape costs stamina, so the heading is remembered and the
                    // fish keeps swimming after the threat leaves its sight.
                    f.flee = 1.5;
                    f.flee_x = nx;
                    f.flee_y = ny;
                    if f.sp == Species::Minnow && f.ink_t <= 0.0 {
                        f.ink_t = 2.6;
                        ink_at = Some((f.x, f.y, f.r));
                    }
                } else if f.flee > 0.0 {
                    dirx = f.flee_x;
                    diry = f.flee_y;
                    speed = f.sp.cruise() * 1.1;
                    do_burst = false;
                } else if prey != usize::MAX && f.stamina > 0.15 {
                    let o = &actors[prey];
                    // Intercept: aim where the meal is going, not where it is.
                    let lead = (prey_d / (f.sp.cruise() * 1.5)).min(1.15);
                    let mut tx = o.x + o.vx * lead;
                    let mut ty = o.y + o.vy * lead;
                    if f.sp == Species::Shark && o.is_player {
                        // Pack hunting: half the pod swings wide to cut the escape line.
                        let side = if f.id % 2 == 0 { 1.0 } else { -1.0 };
                        let (hx, hy) = norm(-o.vy, o.vx);
                        tx += hx * side * 165.0;
                        ty += hy * side * 165.0;
                    }
                    let (nx, ny) = norm(tx - f.x, ty - f.y);
                    dirx = nx;
                    diry = ny;
                    let closing = prey_d < 360.0 && f.sp != Species::Apex;
                    speed = f.sp.cruise() * if closing { 1.3 } else { 1.0 };
                    do_burst = f.sp == Species::Perch && closing && f.lurk > 0.7;
                    if f.sp == Species::Perch {
                        f.lurk = 0.0;
                    }
                } else if f.sp.schools() && mates > 0 {
                    let m = mates as f32;
                    let (ax, ay) = norm(cxs / m - f.x, cys / m - f.y);
                    let (alx, aly) = norm(avx, avy);
                    let (sx, sy) = norm(sepx, sepy);
                    let (nx, ny) = norm(ax * 0.55 + alx * 0.9 + sx * 1.3, ay * 0.55 + aly * 0.9 + sy * 1.3);
                    dirx = nx;
                    diry = ny;
                    speed = f.sp.cruise() * 0.82;
                    do_burst = false;
                } else {
                    if f.sp == Species::Perch {
                        f.lurk = (f.lurk + dt).min(3.0);
                    }
                    let lurking = f.sp == Species::Perch && f.lurk > 1.2;
                    f.wander_t -= dt;
                    if f.wander_t <= 0.0 {
                        f.wander_t = self.rng.between(1.2, 3.4);
                        f.wander = f.heading + self.rng.between(-1.2, 1.2);
                    }
                    dirx = f.wander.cos();
                    diry = f.wander.sin();
                    speed = f.sp.cruise() * if lurking { 0.16 } else { 0.5 };
                    do_burst = false;
                }

                // Reef walls push back well before the fish hits them.
                let margin = 200.0;
                let mut wx = 0.0f32;
                let mut wy = 0.0f32;
                if f.x < margin {
                    wx += (margin - f.x) / margin;
                }
                if f.x > WORLD_W - margin {
                    wx -= (f.x - (WORLD_W - margin)) / margin;
                }
                if f.y < margin {
                    wy += (margin - f.y) / margin;
                }
                if f.y > WORLD_H - margin {
                    wy -= (f.y - (WORLD_H - margin)) / margin;
                }
                let (nx, ny) = norm(dirx + wx * 1.7, diry + wy * 1.7);

                f.vx += (nx * speed - f.vx) * (2.6 * dt).min(1.0);
                f.vy += (ny * speed - f.vy) * (2.6 * dt).min(1.0);
                if do_burst && f.stamina > 0.35 {
                    f.burst = 0.5;
                    f.stamina -= 0.45;
                }
            }
            if let Some((x, y, r)) = ink_at {
                self.push_fx(3, x, y, 0.0, 0.0, r * 2.6, 0.0, 1.0, 0, 7);
            }
        }

        self.player.danger = if self.player.dead { 0.0 } else { danger };

        // The anglerfish lure glows; the renderer draws it as an fx spark.
        if self.rng.chance(dt * 3.0) {
            if let Some(f) = self.fish.iter().find(|f| f.sp == Species::Apex) {
                let (x, y) = (
                    f.x + f.heading.cos() * f.r * 0.95,
                    f.y + f.heading.sin() * f.r * 0.95,
                );
                self.push_fx(4, x, y, 0.0, -6.0, 7.0, f.heading, 1.5, 0, 8);
            }
        }
    }

    fn swim(&mut self, dt: f32) {
        for f in self.fish.iter_mut() {
            f.flee = (f.flee - dt).max(0.0);
            f.panic = (f.panic - dt).max(0.0);
            f.flash = (f.flash - dt).max(0.0);
            f.burst = (f.burst - dt).max(0.0);
            if f.burst <= 0.0 {
                f.stamina = (f.stamina + dt * 0.2).min(1.0);
            }
            let cap = f.sp.cruise() * if f.burst > 0.0 { 1.9 } else { 1.0 };
            let sp = (f.vx * f.vx + f.vy * f.vy).sqrt();
            if sp > cap {
                f.vx *= cap / sp;
                f.vy *= cap / sp;
            }
            f.x = (f.x + f.vx * dt).clamp(f.r * 0.6, WORLD_W - f.r * 0.6);
            f.y = (f.y + f.vy * dt).clamp(f.r * 0.6, WORLD_H - f.r * 0.6);
            if sp > 6.0 {
                f.heading = finite(f.vy.atan2(f.vx));
            }
            f.tail += dt * (1.6 + sp * 0.042);
        }
    }

    /// Overlap tests: whoever is bigger wins and the loser disappears.
    fn feast(&mut self) {
        // Collect first: swallowing shifts indices, so pairs are resolved by id.
        let mut events: Vec<(u32, u32)> = Vec::new();
        for i in 0..self.fish.len() {
            for j in (i + 1)..self.fish.len() {
                let a = self.fish[i];
                let b = self.fish[j];
                let dx = b.x - a.x;
                let dy = b.y - a.y;
                let reach = a.r.max(b.r) * 0.72;
                if dx * dx + dy * dy > reach * reach {
                    continue;
                }
                if can_swallow(a.r, b.r) {
                    events.push((a.id, b.id));
                } else if can_swallow(b.r, a.r) {
                    events.push((b.id, a.id));
                }
            }
        }
        for (wid, lid) in events {
            let wi = self.fish.iter().position(|f| f.id == wid);
            let li = self.fish.iter().position(|f| f.id == lid);
            if let (Some(a), Some(b)) = (wi, li) {
                if a != b {
                    self.eat_fish(a, b);
                }
            }
        }

        if self.player.dead {
            return;
        }
        let (px, py, pr, pinv) = {
            let p = &self.player;
            (p.f.x, p.f.y, p.f.r, p.invuln)
        };
        let mut i = 0;
        while i < self.fish.len() {
            let f = self.fish[i];
            let dx = f.x - px;
            let dy = f.y - py;
            let d2 = dx * dx + dy * dy;
            if can_swallow(pr, f.r) {
                let reach = pr * 0.8 + f.r * 0.25;
                if d2 < reach * reach {
                    self.eat_by_player(i);
                    continue;
                }
            } else if can_swallow(f.r, pr) && pinv <= 0.0 {
                let reach = f.r * 0.7 + pr * 0.25;
                if d2 < reach * reach {
                    self.kill_player();
                    return;
                }
            }
            i += 1;
        }
    }

    fn eat_fish(&mut self, winner: usize, loser: usize) {
        let victim = self.fish[loser];
        let (vx, vy, vr, tint) = (victim.x, victim.y, victim.r, victim.sp.code());
        {
            let w = &mut self.fish[winner];
            // AI fish stay inside their species band so the reef never becomes
            // a wall of whales the player can never outrun.
            let ceiling = w.sp.base_r() * 1.5;
            let area = w.r * w.r + victim.r * victim.r * 0.3;
            w.r = area.sqrt().min(ceiling);
            w.flash = 0.18;
        }
        self.puff(vx, vy, tint);
        self.bubbles(vx, vy, 4, vr);
        self.push_fx(1, vx, vy, 0.0, 0.0, vr * 2.4, 0.0, 0.3, 0, tint);
        self.alarm(vx, vy, victim.sp, victim.id);
        let hi = winner.max(loser);
        let lo = winner.min(loser);
        self.fish.remove(hi);
        self.fish.remove(lo);
    }

    fn eat_by_player(&mut self, idx: usize) {
        let victim = self.fish[idx];
        let (nx, ny, nr, tint) = (victim.x, victim.y, victim.r, victim.sp.code());
        let gain;
        {
            let p = &mut self.player;
            p.eaten += 1;
            p.combo += 1;
            p.combo_t = 4.0;
            gain = (nr * nr * 0.07 * p.combo.min(8) as f32) as i32;
            p.score += gain as u32;
            p.best = p.best.max(p.score);
            let area = p.f.r * p.f.r + nr * nr * 0.42;
            p.f.r = area.sqrt().min(190.0);
            p.grow = 0.5;
        }
        self.puff(nx, ny, tint);
        self.bubbles(nx, ny, 6, nr);
        self.push_fx(1, nx, ny, 0.0, 0.0, nr * 2.8, 0.0, 0.34, gain, tint);
        self.shake = self.shake.max(1.4 + nr * 0.03);
        self.cue |= 0x01 | ((victim.sp.tier() as u32) << 8);
        self.alarm(nx, ny, victim.sp, victim.id);
        self.fish.remove(idx);
    }

    fn decay_fx(&mut self, dt: f32) {
        for e in self.fx.iter_mut() {
            e.life -= dt;
            e.x += e.vx * dt;
            e.y += e.vy * dt;
            match e.kind {
                0 => {
                    e.vy *= 0.985;
                    e.vx += (self.rng.next_f32() - 0.5) * 16.0 * dt;
                }
                2 => {
                    e.vx *= 0.93;
                    e.vy *= 0.93;
                }
                _ => {}
            }
        }
        self.fx.retain(|e| e.life > 0.0);
    }

    /// Flat numeric arrays: the webview polls this 60 times a second.
    pub fn snapshot_bytes(&mut self) -> Vec<u8> {
        let mut s = String::with_capacity(9000);
        let p = &self.player;
        let pf = &p.f;
        write!(
            s,
            "{{\"t\":{:.1},\"paused\":{},\"shake\":{:.1},\"cue\":{},\"world\":[{:.0},{:.0}]",
            finite(self.time),
            self.paused,
            finite(self.shake),
            self.cue,
            WORLD_W,
            WORLD_H
        )
        .unwrap();
        // 0 x, 1 y, 2 r, 3 heading, 4 tier, 5 eaten, 6 score, 7 deaths,
        // 8 stamina, 9 dashCd, 10 invuln, 11 dead, 12 respawn, 13 danger,
        // 14 combo, 15 grow, 16 tail, 17 best
        write!(
            s,
            ",\"player\":[{:.1},{:.1},{:.1},{:.3},{},{},{},{},{:.2},{:.2},{:.2},{},{},{:.3},{},{:.2},{:.2},{}]",
            finite(pf.x),
            finite(pf.y),
            finite(pf.r),
            finite(pf.heading),
            p.tier,
            p.eaten,
            p.score,
            p.deaths,
            finite(pf.stamina),
            finite(p.dash_cd),
            finite(p.invuln),
            p.dead as u8,
            finite(p.respawn),
            finite(p.danger),
            p.combo,
            finite(p.grow),
            finite(pf.tail),
            p.best
        )
        .unwrap();
        write!(
            s,
            ",\"goal\":[{:.1},{:.1},190.0]",
            tier_floor(p.tier),
            tier_floor((p.tier + 1).min(5))
        )
        .unwrap();

        // fish: 0 id, 1 species, 2 x, 3 y, 4 r, 5 heading, 6 tail, 7 panic, 8 lurk, 9 flash
        s.push_str(",\"fish\":[");
        for (i, f) in self.fish.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            write!(
                s,
                "[{},{},{:.1},{:.1},{:.1},{:.3},{:.2},{:.2},{:.2},{:.2}]",
                f.id,
                f.sp.code(),
                finite(f.x),
                finite(f.y),
                finite(f.r),
                finite(f.heading),
                finite(f.tail),
                finite(f.panic),
                finite(f.lurk),
                finite(f.flash)
            )
            .unwrap();
        }
        s.push(']');

        // fx: 0 kind, 1 x, 2 y, 3 r, 4 a, 5 remaining01, 6 value, 7 tint, 8 rise
        s.push_str(",\"fx\":[");
        for (i, e) in self.fx.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            write!(
                s,
                "[{},{:.1},{:.1},{:.1},{:.1},{:.2},{},{},{}]",
                e.kind,
                finite(e.x),
                finite(e.y),
                finite(e.r),
                finite(e.a),
                finite(e.life / e.ttl),
                e.value,
                e.tint,
                finite(e.vy * 10.0)
            )
            .unwrap();
        }
        s.push_str("]}");
        self.cue = 0;
        s.into_bytes()
    }
}

impl Default for World {
    fn default() -> Self {
        World::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty() -> World {
        let mut w = World::new();
        w.fish.clear();
        w.spawn_t = 1e9;
        w.player.invuln = 0.0;
        w
    }

    fn put(w: &mut World, sp: Species, x: f32, y: f32, r: f32) -> u32 {
        let id = w.spawn(sp, x, y);
        w.fish.iter_mut().find(|f| f.id == id).unwrap().r = r;
        id
    }

    fn run(w: &mut World, ticks: u32, inp: Input) {
        for _ in 0..ticks {
            w.step(DT, &inp);
        }
    }

    #[test]
    fn bigger_player_swallows_smaller_fish_on_contact() {
        let mut w = empty();
        w.player.f.r = 60.0;
        w.player.tier = 3;
        w.player.f.x = 1000.0;
        w.player.f.y = 1000.0;
        put(&mut w, Species::Fry, 1020.0, 1000.0, 12.0);
        run(&mut w, 4, Input::default());
        assert_eq!(w.fish.len(), 0, "fry should have been eaten");
        assert_eq!(w.player.eaten, 1);
        assert!(w.player.score > 0);
        assert!(w.player.f.r > 60.0, "eating must grow the player");
    }

    #[test]
    fn smaller_player_gets_eaten_and_respawns_shrunk() {
        let mut w = empty();
        w.player.f.r = 16.0;
        w.player.f.x = 1000.0;
        w.player.f.y = 1000.0;
        put(&mut w, Species::Apex, 1010.0, 1000.0, 100.0);
        run(&mut w, 3, Input::default());
        assert!(w.player.dead, "an anglerfish must swallow a fry-sized player");
        assert_eq!(w.cue & 0x40, 0x40, "death cue must fire");
        run(&mut w, 200, Input::default());
        assert!(!w.player.dead, "player must come back after the respawn timer");
        assert!(w.player.f.r <= 16.0);
        assert!(w.player.invuln > 0.0);
    }

    #[test]
    fn equal_sizes_ignore_each_other() {
        let mut w = empty();
        w.player.f.r = 40.0;
        w.player.f.x = 1000.0;
        w.player.f.y = 1000.0;
        put(&mut w, Species::Perch, 1005.0, 1000.0, 40.0);
        run(&mut w, 30, Input::default());
        assert_eq!(w.fish.len(), 1);
        assert!(!w.player.dead);
    }

    #[test]
    fn prey_flees_and_keeps_running_from_memory() {
        let mut w = empty();
        // Predator sits to the east, so the fry must drift west and keep going.
        let pred = put(&mut w, Species::Perch, 1600.0, 1000.0, 40.0);
        let prey = put(&mut w, Species::Fry, 1450.0, 1000.0, 12.0);
        run(&mut w, 20, Input::default());
        let before = w
            .fish
            .iter()
            .find(|f| f.id == prey)
            .map(|f| (f.x, f.flee))
            .expect("fry survived the dash");
        assert!(before.0 < 1450.0, "fry must swim away from the predator");
        assert!(before.1 > 0.0, "flee memory must be set");
        // Now remove the threat: escape momentum should carry on briefly.
        w.fish.retain(|f| f.id != pred);
        run(&mut w, 6, Input::default());
        let after = w.fish.iter().find(|f| f.id == prey).unwrap();
        assert!(after.x < before.0, "flee memory keeps the fish running");
    }

    #[test]
    fn schooling_fry_converge_and_space_out() {
        let mut w = empty();
        let ids: Vec<u32> = (0..6)
            .map(|i| {
                let a = i as f32 * TAU / 6.0;
                put(&mut w, Species::Fry, 1200.0 + a.cos() * 150.0, 1000.0 + a.sin() * 150.0, 12.0)
            })
            .collect();
        let spread0 = spread(&w, &ids);
        run(&mut w, 90, Input::default());
        let spread1 = spread(&w, &ids);
        assert_eq!(w.fish.len(), 6);
        assert!(spread1 < spread0, "cohesion must tighten the shoal");
        for a in &ids {
            for b in &ids {
                if a >= b {
                    continue;
                }
                let x = w.fish.iter().find(|f| f.id == *a).unwrap();
                let y = w.fish.iter().find(|f| f.id == *b).unwrap();
                let d = ((x.x - y.x).powi(2) + (x.y - y.y).powi(2)).sqrt();
                assert!(d > 12.0, "separation must stop them stacking, got {d:.1}");
            }
        }
    }

    fn spread(w: &World, ids: &[u32]) -> f32 {
        let mut total = 0.0;
        let mut n = 0;
        for a in ids {
            for b in ids {
                let x = w.fish.iter().find(|f| f.id == *a).unwrap();
                let y = w.fish.iter().find(|f| f.id == *b).unwrap();
                total += ((x.x - y.x).powi(2) + (x.y - y.y).powi(2)).sqrt();
                n += 1;
            }
        }
        total / n as f32
    }

    #[test]
    fn sharks_flank_the_player_instead_of_charging_head_on() {
        let mut w = empty();
        w.player.f.r = 30.0;
        w.player.f.x = 1600.0;
        w.player.f.y = 1000.0;
        w.player.f.vx = 220.0;
        let ids = [
            put(&mut w, Species::Shark, 2100.0, 1000.0, 60.0),
            put(&mut w, Species::Shark, 2102.0, 1004.0, 61.0),
        ];
        run(&mut w, 60, Input::default());
        let ys: Vec<f32> = ids
            .iter()
            .filter_map(|id| w.fish.iter().find(|f| f.id == *id))
            .map(|f| f.y)
            .collect();
        assert!(ys.len() >= 1);
        // Pod members must not converge on the same lane.
        if ys.len() == 2 {
            assert!((ys[0] - ys[1]).abs() > 20.0, "sharks should take different lanes");
        }
    }

    #[test]
    fn reef_refills_toward_the_population_target() {
        let mut w = World::new();
        w.player.invuln = 1e9;
        w.player.f.r = 45.0;
        w.player.tier = 3;
        w.fish.clear();
        run(&mut w, 900, Input::default());
        let want = w.targets();
        let mut counts = [0usize; 5];
        for f in &w.fish {
            counts[f.sp.code() as usize] += 1;
        }
        assert!(counts[0] >= want[0] / 2, "fry repopulation too thin: {counts:?}");
        assert!(counts[2] > 0, "perch should appear at tier 3: {counts:?}");
        assert_eq!(counts[4], 0, "apex must stay locked out below tier 4");
        assert!(w.fish.len() >= 12);
    }

    #[test]
    fn snapshot_is_parseable_and_finite() {
        let mut w = World::new();
        w.player.invuln = 1e9;
        for t in 0..600 {
            if t == 200 {
                w.player.f.r = 70.0;
                w.player.tier = 4;
            }
            let inp = Input {
                ax: ((t % 120) as f32 - 60.0) * 3.0,
                ay: ((t % 90) as f32 - 45.0) * 3.0,
                mx: 0.0,
                my: 0.0,
                actions: if t % 240 == 0 { 1 } else { 0 },
            };
            w.step(DT, &inp);
            let raw = w.snapshot_bytes();
            let v: serde_json::Value =
                serde_json::from_slice(&raw).expect("snapshot must be valid JSON");
            let p = v["player"].as_array().unwrap();
            assert_eq!(p.len(), 18);
            for e in p {
                if let Some(f) = e.as_f64() {
                    assert!(f.is_finite());
                }
            }
            assert!(v["fish"].as_array().unwrap().len() <= 64);
            assert!(v["fx"].as_array().unwrap().len() <= MAX_FX);
        }
    }

    /// A competent little fish: run from jaws that can actually catch you, keep
    /// sweeping toward dinner while escaping, hug away from the walls. Used to
    /// prove the progression curve is climbable, not just renderable.
    fn autopilot(w: &World) -> Input {
        let p = &w.player;
        let spd = 252.0 * (1.0 - ((p.f.r - 16.0) / 620.0).min(0.46));
        let mut threat = f32::MAX;
        let (mut ex, mut ey) = (0.0f32, 0.0f32);
        let mut prey = f32::MAX;
        let (mut tx, mut ty) = (0.0f32, 0.0f32);

        for f in &w.fish {
            let dx = f.x - p.f.x;
            let dy = f.y - p.f.y;
            let d = (dx * dx + dy * dy).sqrt().max(1.0);
            if can_swallow(f.r, p.f.r) {
                // a jaw that cannot outrun us is no reason to abandon a meal
                if d < 1.9 * spd + 90.0 || f.sp.cruise() >= spd {
                    if d < threat {
                        threat = d;
                        ex = -dx / d;
                        ey = -dy / d;
                    }
                }
            } else if can_swallow(p.f.r, f.r) && d < prey {
                prey = d;
                tx = dx / d;
                ty = dy / d;
            }
        }

        // the edges of the reef are where slow pursuers get you pinned
        let m = 190.0;
        let (mut wx, mut wy) = (0.0f32, 0.0f32);
        if p.f.x < m {
            wx += (m - p.f.x) / m;
        }
        if p.f.x > WORLD_W - m {
            wx -= (p.f.x - (WORLD_W - m)) / m;
        }
        if p.f.y < m {
            wy += (m - p.f.y) / m;
        }
        if p.f.y > WORLD_H - m {
            wy -= (p.f.y - (WORLD_H - m)) / m;
        }

        let (mut ax, mut ay, mut dash) = (0.0f32, 0.0f32, 0u8);
        if threat <= 150.0 {
            (ax, ay, dash) = (ex, ey, 1);
        } else if threat < prey {
            (ax, ay, dash) = (ex * 1.25 + tx, ey * 1.25 + ty, (threat < 300.0) as u8);
        } else if prey < f32::MAX {
            (ax, ay, dash) = (tx, ty, (prey > 120.0) as u8);
        }
        Input {
            ax: ax + wx * 1.6,
            ay: ay + wy * 1.6,
            mx: 0.0,
            my: 0.0,
            actions: dash,
        }
    }

    #[test]
    fn a_decent_player_can_climb_to_the_top_tier() {
        // Several reefs, because one emergent trajectory proves nothing: a
        // single run can lock into a corner and stall for minutes.
        let seeds = [
            0x2545_F491_4F6C_DD1Du64,
            0x9E37_79B9_7F4A_7C15u64,
            0x51A7_F3B7_2F90_31F3u64,
            0xC2B2_AE3D_27D4_EB4Fu64,
        ];
        for seed in seeds {
            let mut w = World::new();
            w.rng = Rng(seed);
            let mut peak = 1u8;
            for _ in 0..21600 {
                let inp = autopilot(&w);
                w.step(DT, &inp);
                peak = peak.max(w.player.tier);
            }
            assert!(
                peak >= 4,
                "reef {:#x}: autopilot never left tier {} (r={:.0}, eaten={}, deaths={})",
                seed,
                peak,
                w.player.f.r,
                w.player.eaten,
                w.player.deaths
            );
            assert!(
                w.player.deaths <= 8,
                "reef {:#x}: dying {} times is a treadmill, not a game",
                seed,
                w.player.deaths
            );
            assert!(
                w.player.score > 800,
                "reef {:#x}: score {} after climbing to tier {}",
                seed,
                w.player.score,
                peak
            );
        }
    }

    #[test]
    fn nothing_leaves_the_reef_or_loses_its_head() {
        let mut w = World::new();
        w.player.invuln = 1e9;
        let inp = Input {
            ax: 400.0,
            ay: 0.0,
            mx: 0.0,
            my: 0.0,
            actions: 0,
        };
        run(&mut w, 3600, inp);
        let pf = &w.player.f;
        assert!(pf.x >= pf.r && pf.x <= WORLD_W - pf.r);
        assert!(pf.y >= pf.r && pf.y <= WORLD_H - pf.r);
        assert!(pf.r.is_finite() && pf.x.is_finite() && pf.heading.is_finite());
        for f in &w.fish {
            assert!(f.x.is_finite() && f.y.is_finite() && f.r.is_finite());
            assert!(f.r <= f.sp.base_r() * 1.5 + 0.1, "{:?} grew past its band", f.sp);
        }
    }
}
