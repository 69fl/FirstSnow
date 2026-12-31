use crate::gpu_types::{sprite, SpriteGPU, StarGPU, SK};
use crate::rng::{clampf, mixf, smoothf, Rng, V2, V3, V4};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellKind {
    Botan,
    Kiku,
    Yanagi,
    Kamuro,
    Henka,
    Ring,
    Palm,
    Crossette,
    Senrin,
    Strobe,
}

impl ShellKind {
    pub const ALL: [ShellKind; 10] = [
        ShellKind::Botan,
        ShellKind::Kiku,
        ShellKind::Yanagi,
        ShellKind::Kamuro,
        ShellKind::Henka,
        ShellKind::Ring,
        ShellKind::Palm,
        ShellKind::Crossette,
        ShellKind::Senrin,
        ShellKind::Strobe,
    ];
}

pub struct FireworkLight {
    pub p: V2,
    pub col: V3,
    pub t0: f64,
    pub peak: f32,
    pub radius: f32,
}

pub struct RisingShell {
    pub from: V2,
    pub to: V2,
    pub t0: f64,
    pub dur: f64,
    pub kind: ShellKind,
    pub size: f32,
    pub col: usize,
    pub col2: usize,
    pub shaku: bool,
    pub spark_debt: f32,
}

struct SmokePuff {
    p: V2,
    v: V2,
    r: f32,
    t0: f64,
    life: f32,
    a: f32,
}

struct DelayedBurst {
    at: f64,
    pos: V2,
    size: f32,
    col: V3,
    kind: u8, // 0=crossette split, 1=senrin sub-burst
}

pub struct SenkoState {
    pub drop: V2,
    pub life: f32,
    pub spark_debt: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum AudioEvent {
    Launch { pan: f32, size: f32 },
    Boom { pan: f32, delay: f32, size: f32, crackle: bool },
    Cracker { pan: f32 },
}

pub struct Fireworks {
    pub clock: f64,
    pub stars: Vec<StarGPU>,
    rising: Vec<RisingShell>,
    delayed: Vec<DelayedBurst>,
    pub lights: Vec<FireworkLight>,
    smoke: Vec<SmokePuff>,
    pub active: bool,
    pub showing: bool,
    pub auto_show: bool,
    pub dusk: f32,
    next_launch: f64,
    act_step: usize,
    charge_start: Option<f64>,
    charge_pos: V2,
    pub senko: Option<SenkoState>,
    pub audio_queue: Vec<AudioEvent>,
}

impl Fireworks {
    pub const PALETTE: [V3; 9] = [
        V3::new(1.0, 0.16, 0.07),
        V3::new(1.0, 0.42, 0.10),
        V3::new(1.0, 0.64, 0.26),
        V3::new(1.0, 0.84, 0.36),
        V3::new(0.32, 0.95, 0.36),
        V3::new(0.26, 0.46, 1.0),
        V3::new(0.72, 0.32, 1.0),
        V3::new(0.86, 0.90, 1.0),
        V3::new(1.0, 0.50, 0.62),
    ];

    pub const GOLD: V3 = V3::new(1.0, 0.62, 0.24);

    pub fn new() -> Self {
        Self {
            clock: 0.0,
            stars: Vec::with_capacity(8000),
            rising: Vec::new(),
            delayed: Vec::new(),
            lights: Vec::new(),
            smoke: Vec::new(),
            active: false,
            showing: false,
            auto_show: true,
            dusk: 0.0,
            next_launch: 0.9,
            act_step: 0,
            charge_start: None,
            charge_pos: V2::zero(),
            senko: None,
            audio_queue: Vec::new(),
        }
    }

    pub fn reset(&mut self) {
        self.stars.clear();
        self.rising.clear();
        self.delayed.clear();
        self.lights.clear();
        self.smoke.clear();
        self.audio_queue.clear();
        self.clock = 0.0;
        self.next_launch = 0.9;
        self.act_step = 0;
        self.charge_start = None;
        self.senko = None;
        self.dusk = 0.0;
    }

    pub fn take_audio(&mut self) -> Vec<AudioEvent> {
        std::mem::take(&mut self.audio_queue)
    }

    pub fn add_smoke(&mut self, p: V2, r: f32) {
        if self.smoke.len() > 80 {
            return;
        }
        self.smoke.push(SmokePuff {
            p,
            v: V2::new(0.0, -7.0),
            r,
            t0: self.clock,
            life: 4.5,
            a: 0.20,
        });
    }

    fn pan_of(x: f32, bounds: (f32, f32, f32, f32)) -> f32 {
        let w = (bounds.1 - bounds.0).max(1.0);
        (((x - bounds.0) / w) * 2.0 - 1.0).clamp(-0.9, 0.9)
    }

    pub fn update(&mut self, dt: f32, bounds: (f32, f32, f32, f32), wind: f32, rng: &mut Rng) {
        let want_dusk = if self.active || self.showing { 1.0 } else { 0.0 };
        self.dusk += (want_dusk - self.dusk) * (dt * 0.85).min(1.0);

        if !(self.active
            || self.showing
            || !self.stars.is_empty()
            || !self.rising.is_empty()
            || !self.delayed.is_empty()
            || !self.smoke.is_empty()
            || self.senko.is_some())
        {
            return;
        }
        self.clock += dt as f64;

        let (min_x, max_x, min_y, max_y) = bounds;
        let w = max_x - min_x;
        let h = max_y - min_y;

        // Festival programme in acts (single → pair → starmine → breath → shaku-dama)
        if self.active && self.auto_show && self.dusk > 0.4 && self.clock >= self.next_launch {
            let step = self.act_step;
            self.act_step = (self.act_step + 1) % 10;
            match step {
                0..=2 => {
                    let x = min_x + rng.r(0.18, 0.82) * w;
                    let y = min_y + rng.r(0.18, 0.42) * h;
                    let kind = ShellKind::ALL[rng.i(ShellKind::ALL.len())];
                    self.launch_shell(
                        V2::new(x + rng.r(-50.0, 50.0), max_y - 16.0),
                        V2::new(x, y),
                        kind,
                        rng.r(0.75, 1.02),
                        false,
                        bounds,
                        rng,
                    );
                    self.next_launch = self.clock + rng.r(1.5, 2.3) as f64;
                }
                3 | 4 => {
                    for s in [-1.0f32, 1.0] {
                        let x = min_x + (0.5 + s * rng.r(0.18, 0.30)) * w;
                        let y = min_y + rng.r(0.18, 0.38) * h;
                        let kind = ShellKind::ALL[rng.i(ShellKind::ALL.len())];
                        self.launch_shell(
                            V2::new(x, max_y - 16.0),
                            V2::new(x, y),
                            kind,
                            rng.r(0.72, 0.96),
                            false,
                            bounds,
                            rng,
                        );
                    }
                    self.next_launch = self.clock + rng.r(2.0, 2.8) as f64;
                }
                5..=7 => {
                    // Rapid starmine
                    let x = min_x + rng.r(0.15, 0.85) * w;
                    let y = min_y + rng.r(0.22, 0.46) * h;
                    let kinds = [ShellKind::Kiku, ShellKind::Botan, ShellKind::Strobe, ShellKind::Senrin];
                    self.launch_shell(
                        V2::new(x + rng.r(-35.0, 35.0), max_y - 16.0),
                        V2::new(x, y),
                        kinds[rng.i(kinds.len())],
                        rng.r(0.62, 0.88),
                        false,
                        bounds,
                        rng,
                    );
                    self.next_launch = self.clock + rng.r(0.55, 0.9) as f64;
                }
                8 => {
                    // A breath before the grand shaku-dama
                    self.next_launch = self.clock + 2.4;
                }
                _ => {
                    let x = min_x + rng.r(0.32, 0.68) * w;
                    let y = min_y + rng.r(0.20, 0.34) * h;
                    self.launch_shell(
                        V2::new(x, max_y - 18.0),
                        V2::new(x, y),
                        ShellKind::Kamuro,
                        1.35,
                        true,
                        bounds,
                        rng,
                    );
                    self.next_launch = self.clock + rng.r(4.0, 5.4) as f64;
                }
            }
        }

        // Update rising shells
        let mut i = 0;
        while i < self.rising.len() {
            let r_t0 = self.rising[i].t0;
            let r_dur = self.rising[i].dur;
            if self.clock - r_t0 >= r_dur {
                let sh = self.rising.swap_remove(i);
                if sh.shaku {
                    self.shaku_burst(sh.to, sh.col, sh.col2, bounds, rng);
                } else {
                    self.burst(sh.kind, sh.to, sh.size, sh.col, sh.col2, bounds, rng);
                }
            } else {
                let sh = &mut self.rising[i];
                let u = ((self.clock - sh.t0) / sh.dur) as f32;
                let head = Self::rise_pos(sh.from, sh.to, u);
                sh.spark_debt += (if sh.shaku { 75.0 } else { 32.0 }) * dt;
                let mut to_spawn = 0;
                while sh.spark_debt >= 1.0 {
                    sh.spark_debt -= 1.0;
                    to_spawn += 1;
                }
                for _ in 0..to_spawn {
                    self.add_star(
                        head,
                        V2::new(rng.r(-18.0, 18.0), rng.r(10.0, 48.0)),
                        rng.r(0.45, 0.85),
                        2.3,
                        50.0,
                        Self::GOLD,
                        Self::GOLD,
                        1.0,
                        0.72,
                        0.05,
                        0.7,
                        0.0,
                        2.0, // flags: bit 1 (cool, no white flash)
                        rng.f(),
                    );
                }
                i += 1;
            }
        }

        // Delayed secondary splits (Crossette / Senrin)
        let mut j = 0;
        while j < self.delayed.len() {
            if self.clock >= self.delayed[j].at {
                let d = self.delayed.swap_remove(j);
                if d.kind == 0 {
                    // Crossette splits into 4 bright comets
                    let base = rng.r(0.0, PI * 0.5);
                    for k in 0..4 {
                        let a = base + k as f32 * PI * 0.5;
                        let v = V2::new(a.cos(), a.sin()) * 90.0 * d.size;
                        self.add_star(
                            d.pos,
                            v,
                            rng.r(0.7, 1.0),
                            1.8,
                            70.0,
                            d.col,
                            V3::new(1.0, 0.6, 0.25),
                            0.7,
                            1.05,
                            0.18,
                            0.6,
                            0.0,
                            4.0,
                            rng.f(),
                        );
                    }
                } else {
                    for _ in 0..24 {
                        let a = rng.r(0.0, PI * 2.0);
                        let sv = V2::new(a.cos(), a.sin()) * rng.r(50.0, 105.0) * d.size;
                        self.add_star(
                            d.pos,
                            sv,
                            rng.r(0.9, 1.45),
                            2.1,
                            62.0,
                            d.col,
                            d.col,
                            1.0,
                            1.0,
                            0.16,
                            0.35,
                            0.0,
                            0.0,
                            rng.f(),
                        );
                    }
                }
            } else {
                j += 1;
            }
        }

        let now = self.clock as f32;
        self.stars.retain(|s| now - s.s1.x <= s.s1.y);
        self.lights.retain(|l| self.clock - l.t0 <= 3.6);
        for sm in &mut self.smoke {
            sm.p += (sm.v + V2::new(wind * 0.25, 0.0)) * dt;
            sm.r += dt * 3.8;
        }
        self.smoke.retain(|sm| (self.clock - sm.t0) as f32 <= sm.life);
    }

    pub fn senko_tick(&mut self, dt: f32, pointer: V2, held: bool, rng: &mut Rng) {
        if !held {
            self.senko = None;
            return;
        }
        let target = pointer + V2::new(0.0, 44.0);
        if self.senko.is_none() {
            self.senko = Some(SenkoState {
                drop: target,
                life: 0.0,
                spark_debt: 0.0,
            });
        }
        if let Some(ref mut s) = self.senko {
            s.life += dt;
            s.drop += (target - s.drop) * (dt * 12.0).min(1.0);
            s.spark_debt += 32.0 * dt;
            let mut n = 0;
            while s.spark_debt >= 1.0 {
                s.spark_debt -= 1.0;
                n += 1;
            }
            let p = s.drop;
            for _ in 0..n {
                let ang = rng.r(0.0, PI * 2.0);
                let spd = rng.r(28.0, 118.0);
                self.add_star(
                    p,
                    V2::new(ang.cos() * spd, ang.sin() * spd),
                    rng.r(0.22, 0.46),
                    3.2,
                    120.0,
                    V3::new(1.0, 0.78, 0.34),
                    V3::new(1.0, 0.36, 0.12),
                    0.35,
                    0.95,
                    0.07,
                    0.9,
                    0.0,
                    32.0 + 16.0, // hand flag (always in front of windows)
                    rng.f(),
                );
            }
        }
    }

    pub fn hand_tick(
        &mut self,
        pointer: V2,
        active: bool,
        down: bool,
        bounds: (f32, f32, f32, f32),
        rng: &mut Rng,
    ) {
        if !active {
            self.charge_start = None;
            return;
        }
        if down {
            if self.charge_start.is_none() {
                self.charge_start = Some(self.clock);
                self.charge_pos = pointer;
            } else {
                self.charge_pos = pointer;
            }
        } else if let Some(t0) = self.charge_start.take() {
            let held_s = (self.clock - t0) as f32;
            let size = clampf(0.68 + held_s * 0.55, 0.68, 1.5);
            let is_shaku = held_s > 0.75;
            let kind = ShellKind::ALL[rng.i(ShellKind::ALL.len())];
            self.launch_shell(
                V2::new(self.charge_pos.x, bounds.3 - 10.0),
                self.charge_pos,
                kind,
                size,
                is_shaku,
                bounds,
                rng,
            );
        }
    }

    pub fn launch_shell(
        &mut self,
        from: V2,
        to: V2,
        kind: ShellKind,
        size: f32,
        shaku: bool,
        bounds: (f32, f32, f32, f32),
        rng: &mut Rng,
    ) {
        let col = rng.i(Self::PALETTE.len());
        let mut col2 = rng.i(Self::PALETTE.len());
        if col2 == col {
            col2 = (col + 3) % Self::PALETTE.len();
        }
        let dist = (from - to).len();
        let dur = clampf(dist / (if shaku { 420.0 } else { 520.0 }), 0.55, 1.45) as f64;
        self.rising.push(RisingShell {
            from,
            to,
            t0: self.clock,
            dur,
            kind,
            size,
            col,
            col2,
            shaku,
            spark_debt: 0.0,
        });
        self.audio_queue.push(AudioEvent::Launch {
            pan: Self::pan_of(from.x, bounds),
            size,
        });
    }

    pub fn burst(
        &mut self,
        kind: ShellKind,
        at: V2,
        size: f32,
        c1: usize,
        c2: usize,
        bounds: (f32, f32, f32, f32),
        rng: &mut Rng,
    ) {
        let col1 = Self::PALETTE[c1 % Self::PALETTE.len()];
        let col2 = Self::PALETTE[c2 % Self::PALETTE.len()];
        let base_spd = 175.0 * size;

        match kind {
            ShellKind::Botan => {
                let n = (90.0 * size) as usize;
                for _ in 0..n {
                    let a = rng.r(0.0, PI * 2.0);
                    let r = rng.f().sqrt();
                    let v = V2::new(a.cos(), a.sin()) * base_spd * (0.42 + 0.58 * r);
                    self.add_star(at, v, rng.r(1.15, 1.7), 1.9, 62.0, col1, col1, 1.0, 1.05, 0.04, 0.1, 0.0, 0.0, rng.f());
                }
            }
            ShellKind::Kiku => {
                let n = (100.0 * size) as usize;
                for _ in 0..n {
                    let a = rng.r(0.0, PI * 2.0);
                    let r = 0.72 + 0.28 * rng.f();
                    let v = V2::new(a.cos(), a.sin()) * base_spd * r;
                    self.add_star(at, v, rng.r(1.35, 2.0), 1.7, 72.0, col1, col2, 0.65, 1.1, 0.28, 0.25, 0.0, 0.0, rng.f());
                }
            }
            ShellKind::Yanagi => {
                let n = (75.0 * size) as usize;
                for _ in 0..n {
                    let a = rng.r(0.0, PI * 2.0);
                    let r = rng.r(0.45, 1.0);
                    let v = V2::new(a.cos(), a.sin()) * base_spd * 0.85 * r;
                    self.add_star(at, v, rng.r(2.2, 3.2), 1.45, 110.0, Self::GOLD, V3::new(1.0, 0.38, 0.14), 0.75, 0.95, 0.42, 0.45, 0.0, 8.0, rng.f());
                }
            }
            ShellKind::Kamuro => {
                let n = (115.0 * size) as usize;
                for _ in 0..n {
                    let a = rng.r(0.0, PI * 2.0);
                    let r = rng.f().sqrt();
                    let v = V2::new(a.cos(), a.sin()) * base_spd * 0.95 * r;
                    self.add_star(at, v, rng.r(2.4, 3.5), 1.85, 88.0, V3::new(1.0, 0.74, 0.32), V3::new(0.95, 0.52, 0.2), 0.7, 1.1, 0.38, 0.95, 0.0, 8.0, rng.f());
                }
            }
            ShellKind::Henka => {
                let n = (98.0 * size) as usize;
                for _ in 0..n {
                    let a = rng.r(0.0, PI * 2.0);
                    let v = V2::new(a.cos(), a.sin()) * base_spd * rng.r(0.85, 1.02);
                    self.add_star(at, v, rng.r(1.5, 2.05), 1.7, 68.0, col1, col2, 0.48, 1.12, 0.26, 0.2, 0.0, 0.0, rng.f());
                }
                for _ in 0..(n / 3) {
                    let a = rng.r(0.0, PI * 2.0);
                    let v = V2::new(a.cos(), a.sin()) * base_spd * rng.r(0.28, 0.48);
                    self.add_star(at, v, rng.r(1.15, 1.55), 1.9, 60.0, col2, col1, 0.6, 1.05, 0.16, 0.4, 0.0, 0.0, rng.f());
                }
            }
            ShellKind::Ring => {
                let tilt = rng.r(0.35, 0.72);
                let rot = rng.r(-0.5, 0.5);
                let n = 60usize;
                for i in 0..n {
                    let a = (i as f32 / n as f32) * PI * 2.0;
                    let rx = a.cos();
                    let ry = a.sin() * tilt;
                    let v = V2::new(rx * rot.cos() - ry * rot.sin(), rx * rot.sin() + ry * rot.cos()) * base_spd * 0.95;
                    self.add_star(at, v, rng.r(1.35, 1.8), 1.65, 58.0, col1, col2, 0.6, 1.15, 0.2, 0.15, 0.0, 0.0, rng.f());
                }
            }
            ShellKind::Palm => {
                let arms = 10usize;
                for i in 0..arms {
                    let a = (i as f32 / arms as f32) * PI * 2.0 + rng.r(-0.12, 0.12);
                    let dir = V2::new(a.cos(), a.sin());
                    for k in 0..5 {
                        let v = dir * base_spd * (0.45 + 0.16 * k as f32);
                        self.add_star(at, v, rng.r(1.5, 2.2), 1.5, 92.0, Self::GOLD, col1, 0.8, 1.25, 0.36, 0.65, 0.0, 4.0, rng.f());
                    }
                }
            }
            ShellKind::Crossette => {
                let n = 14usize;
                for i in 0..n {
                    let a = (i as f32 / n as f32) * PI * 2.0 + rng.r(-0.1, 0.1);
                    let v = V2::new(a.cos(), a.sin()) * base_spd * 0.82;
                    let life = rng.r(0.65, 0.85);
                    self.add_star(at, v, life, 1.5, 64.0, col1, col1, 1.0, 1.2, 0.22, 0.35, 0.0, 4.0, rng.f());
                    let k = 1.5f32;
                    let e = (-k * life).exp();
                    let end_p = at + v * ((1.0 - e) / k) + V2::new(0.0, (64.0 / k) * (life - (1.0 - e) / k));
                    self.delayed.push(DelayedBurst {
                        at: self.clock + life as f64,
                        pos: end_p,
                        size: size * 0.85,
                        col: col2,
                        kind: 0,
                    });
                }
            }
            ShellKind::Senrin => {
                for _ in 0..7 {
                    let a = rng.r(0.0, PI * 2.0);
                    let d = rng.r(32.0, 100.0) * size;
                    let p = at + V2::new(a.cos(), a.sin()) * d;
                    let col = Self::PALETTE[rng.i(Self::PALETTE.len())];
                    self.delayed.push(DelayedBurst {
                        at: self.clock + rng.r(0.05, 0.35) as f64,
                        pos: p,
                        size,
                        col,
                        kind: 1,
                    });
                }
            }
            ShellKind::Strobe => {
                let n = (86.0 * size) as usize;
                for _ in 0..n {
                    let a = rng.r(0.0, PI * 2.0);
                    let r = rng.f().sqrt();
                    let v = V2::new(a.cos(), a.sin()) * base_spd * r;
                    self.add_star(at, v, rng.r(1.8, 2.6), 1.8, 56.0, V3::new(0.92, 0.96, 1.0), col1, 0.8, 1.15, 0.1, 0.25, rng.r(8.0, 15.0), 0.0, rng.f());
                }
            }
        }

        self.lights.push(FireworkLight {
            p: at,
            col: col1,
            t0: self.clock,
            peak: clampf(0.45 * size, 0.25, 0.9),
            radius: 260.0 * size,
        });
        for _ in 0..4 {
            let a = rng.r(0.0, PI * 2.0);
            self.add_smoke(at + V2::new(a.cos(), a.sin()) * rng.r(0.0, 35.0) * size, rng.r(45.0, 82.0) * size);
        }
        self.audio_queue.push(AudioEvent::Boom {
            pan: Self::pan_of(at.x, bounds),
            delay: rng.r(0.08, 0.28),
            size,
            crackle: matches!(
                kind,
                ShellKind::Kamuro | ShellKind::Yanagi | ShellKind::Strobe | ShellKind::Senrin
            ),
        });
    }

    pub fn shaku_burst(
        &mut self,
        at: V2,
        c1: usize,
        c2: usize,
        bounds: (f32, f32, f32, f32),
        rng: &mut Rng,
    ) {
        self.burst(ShellKind::Kamuro, at, 1.38, c1, c2, bounds, rng);
        self.burst(ShellKind::Ring, at, 1.12, c2, c1, bounds, rng);
        self.burst(ShellKind::Henka, at, 0.95, c1, c2, bounds, rng);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_star(
        &mut self,
        p: V2,
        v: V2,
        life: f32,
        k: f32,
        g: f32,
        col: V3,
        col2: V3,
        change_at: f32,
        brightness: f32,
        tail: f32,
        glitter: f32,
        strobe: f32,
        flags: f32,
        seed: f32,
    ) {
        if self.stars.len() > 14_000 {
            return;
        }
        let fs = flags + seed.clamp(0.0, 0.999);
        self.stars.push(StarGPU {
            s0: V4::new(p.x, p.y, v.x, v.y),
            s1: V4::new(self.clock as f32, life, k, g),
            s2: V4::new(col.x, col.y, col.z, brightness),
            s3: V4::new(col2.x, col2.y, col2.z, change_at),
            s4: V4::new(tail, glitter, strobe, fs),
        });
    }

    pub fn rise_pos(from: V2, to: V2, u: f32) -> V2 {
        let e = 1.0 - (1.0 - u) * (1.0 - u);
        V2::new(mixf(from.x, to.x, u), mixf(from.y, to.y, e))
    }

    pub fn draw(&self, sky: &mut Vec<SpriteGPU>, front: &mut Vec<SpriteGPU>) {
        for sm in &self.smoke {
            let age = (self.clock - sm.t0) as f32 / sm.life.max(0.1);
            let a = sm.a * (1.0 - smoothf(age)) * smoothf(age * 4.0);
            if a > 0.005 {
                let mut col = V3::new(0.24, 0.25, 0.30);
                for l in &self.lights {
                    let la = (1.0 - (self.clock - l.t0) as f32 / 1.4).max(0.0);
                    if la > 0.0 {
                        let d = (sm.p - l.p).len() / l.radius.max(1.0);
                        let w = (-d * d * 2.0).exp() * la * l.peak;
                        col = col.lerp(l.col, clampf(w, 0.0, 0.85));
                    }
                }
                sky.push(sprite(
                    SK::Smoke,
                    sm.p,
                    sm.r,
                    a,
                    0.0,
                    (sm.t0 as f32) * 3.1,
                    0.0,
                    V4::new(col.x, col.y, col.z, 0.0),
                ));
            }
        }

        for r in &self.rising {
            let u = ((self.clock - r.t0) / r.dur) as f32;
            let p = Self::rise_pos(r.from, r.to, u);
            let p0 = Self::rise_pos(r.from, r.to, (u - 0.06).max(0.0));
            sky.push(SpriteGPU {
                a: V4::new(p0.x, p0.y, if r.shaku { 2.8 } else { 1.8 }, 0.9),
                b: V4::new(SK::Beam as u32 as f32, 1.0, 0.78, 0.42),
                c: V4::new(p.x, p.y, 0.9, 0.0),
            });
            sky.push(sprite(
                SK::Glow,
                p,
                if r.shaku { 24.0 } else { 14.0 },
                0.7,
                0.0,
                0.0,
                1.0,
                V4::new(1.0, 0.82, 0.48, 0.0),
            ));
        }

        if let Some(t0) = self.charge_start {
            let held = (self.clock - t0) as f32;
            let r = clampf(12.0 + held * 36.0, 12.0, 52.0);
            let col = if held > 0.75 {
                V4::new(1.0, 0.76, 0.28, 0.0)
            } else {
                V4::new(1.0, 0.94, 0.82, 0.0)
            };
            front.push(sprite(SK::Glow, self.charge_pos, r, 0.55, 0.0, 0.0, 1.0, col));
            front.push(sprite(
                SK::Star,
                self.charge_pos,
                6.0 + held * 6.0,
                0.85,
                0.0,
                0.0,
                0.0,
                V4::new(1.0, 0.94, 0.82, 0.0),
            ));
        }

        if let Some(ref s) = self.senko {
            front.push(sprite(
                SK::Glow,
                s.drop,
                22.0,
                0.65,
                0.0,
                0.0,
                1.0,
                V4::new(1.0, 0.72, 0.30, 0.0),
            ));
            front.push(sprite(
                SK::Wire,
                s.drop - V2::new(0.0, 44.0),
                1.0,
                0.9,
                0.0,
                0.0,
                0.0,
                V4::new(s.drop.x, s.drop.y, 0.0, 0.0),
            ));
        }
    }
}
