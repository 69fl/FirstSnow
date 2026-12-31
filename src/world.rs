use crate::config::AppConfig;
use crate::countdown::Countdown;
use crate::desk::{Desk, RectF};
use crate::fireworks::{AudioEvent, Fireworks, ShellKind};
use crate::gpu_types::{
    sprite, FigureGPU, FlakeGPU, LabelDraw, LabelSpec, PileGPU, SpriteGPU, SK,
};
use crate::rng::{mixf, noise1, smoothf, Rng, Spring, V2, V3, V4};
use crate::scenes::{Fall, SceneID, Species};
use std::collections::HashMap;
use std::f32::consts::PI;

// Sasa bamboo hook coordinates (identical to sasaHooks in sprites.hlsl & Qixi.swift)
const SASA_HOOKS: [(f32, f32); 12] = [
    (-34.0, -98.0), (30.0, -112.0), (-14.0, -150.0), (52.0, -86.0),
    (-58.0, -82.0), (14.0, -158.0), (-44.0, -142.0), (40.0, -148.0),
    (8.0, -122.0), (-24.0, -120.0), (62.0, -124.0), (-64.0, -118.0),
];
const QIXI_WISHES: [&str; 12] = [
    "心想事成", "平安喜乐", "岁岁平安", "万事胜意", "得偿所愿", "花好月圆",
    "早日相见", "前程似锦", "喜乐常安", "天天开心", "金榜题名", "身体健康",
];
const SCROLL_BLESSINGS: [&str; 4] = ["大吉大利", "步步高升", "万事如意", "恭喜发财"];

pub struct Surface {
    pub id: u32,
    pub kind: u8, // 0=window, 1=taskbar, 2=ground
    pub rect: RectF,
    pub x0: f32,
    pub y: f32,
    pub n: usize,
    pub radius: f32,
    pub cap: f32,
    pub rank: i32,
    pub h: Vec<f32>,
    pub base: Vec<f32>,
    pub vis: Vec<u8>,
    pub alpha: f32,
    pub seed: f32,
    pub alive: bool,
}

impl Surface {
    pub fn new(kind: u8, id: u32, rect: RectF, radius: f32, cap: f32, seed: f32) -> Self {
        let mut s = Self {
            id,
            kind,
            rect,
            x0: rect.x.round(),
            y: rect.y,
            n: (rect.w.round() as usize).max(2),
            radius,
            cap,
            rank: 0,
            h: Vec::new(),
            base: Vec::new(),
            vis: Vec::new(),
            alpha: 1.0,
            seed,
            alive: true,
        };
        s.reset(rect);
        s
    }

    pub fn x1(&self) -> f32 {
        self.x0 + (self.n.saturating_sub(1)) as f32
    }

    pub fn reset(&mut self, r: RectF) {
        self.rect = r;
        self.x0 = r.x.round();
        self.y = r.y;
        self.n = (r.w.round() as usize).max(2);
        self.h = vec![0.0; self.n];
        self.base = vec![0.0; self.n];
        self.vis = vec![1; self.n];
        if self.radius > 0.0 {
            for i in 0..self.n {
                let d = i.min(self.n - 1 - i) as f32;
                if d < self.radius {
                    let k = self.radius - d;
                    self.base[i] = self.radius - (self.radius * self.radius - k * k).max(0.0).sqrt();
                }
            }
        }
    }

    pub fn prefill(&mut self, mean: f32, is_snow: bool, seed: f32) {
        let m = if is_snow { mean } else { mean * 0.55 };
        for i in 0..self.n {
            let x = i as f32;
            let v = m * (1.0 + 0.28 * noise1(x * 0.021 + seed) + 0.12 * noise1(x * 0.09 + seed * 2.0));
            self.h[i] = (v - self.base[i] * 0.9).clamp(0.0, self.cap);
        }
    }

    pub fn carry_to(&mut self, r: RectF) {
        if (r.w.round() as usize).max(2) != self.n {
            self.reset(r);
            return;
        }
        self.rect = r;
        self.x0 = r.x.round();
        self.y = r.y;
    }

    pub fn top_at(&self, x: f32) -> f32 {
        let fx = (x - self.x0).clamp(0.0, (self.n - 1) as f32);
        let i = fx as usize;
        let f = fx - i as f32;
        let j = (i + 1).min(self.n - 1);
        self.y + mixf(self.base[i] - self.h[i], self.base[j] - self.h[j], f)
    }

    pub fn deposit(&mut self, x: f32, area: f32, width: f32) {
        let c = x - self.x0;
        let hw = (width * 0.5).max(1.0);
        let lo = (c - hw).floor().max(0.0) as usize;
        let hi = ((c + hw).ceil() as usize + 1).min(self.n - 1);
        if lo > hi {
            return;
        }
        let mut wsum = 0.0f32;
        for i in lo..=hi {
            let u = ((i as f32 - c).abs() / (hw + 1.0)).min(1.0);
            wsum += (0.5 + 0.5 * (u * PI).cos()).max(0.04);
        }
        let k = area / wsum.max(0.001);
        for i in lo..=hi {
            if self.vis[i] == 0 {
                continue;
            }
            let u = ((i as f32 - c).abs() / (hw + 1.0)).min(1.0);
            let w = (0.5 + 0.5 * (u * PI).cos()).max(0.04) * k;
            let room = (1.0 - self.h[i] / self.cap).max(0.0);
            self.h[i] += w * room.powf(0.6);
        }
    }

    pub fn dig(&mut self, x: f32, width: f32, depth: f32) -> f32 {
        let c = x - self.x0;
        let hw = (width * 0.5).max(1.0);
        let lo = (c - hw).floor().max(0.0) as usize;
        let hi = (c + hw).ceil().min((self.n - 1) as f32).max(0.0) as usize;
        if lo > hi {
            return 0.0;
        }
        let mut removed = 0.0f32;
        for i in lo..=hi {
            let w = (1.0 - (i as f32 - c).abs() / (hw + 1.0)).max(0.0);
            let d = self.h[i].min(depth * w);
            self.h[i] -= d;
            removed += d;
        }
        removed
    }

    pub fn relax(&mut self, dt: f32, flip: bool) {
        if self.n <= 3 {
            return;
        }
        let repose = 0.85f32;
        let last = self.n - 2;
        for k in 0..=last {
            let i = if flip { last - k } else { k };
            let ei = self.base[i] - self.h[i];
            let ej = self.base[i + 1] - self.h[i + 1];
            let diff = ej - ei;
            if diff > repose {
                let m = self.h[i].min((diff - repose) * 0.45);
                self.h[i] -= m;
                self.h[i + 1] += m;
            } else if diff < -repose {
                let m = self.h[i + 1].min((-diff - repose) * 0.45);
                self.h[i + 1] -= m;
                self.h[i] += m;
            }
        }
        let k = (2.4 * dt).min(0.2);
        let mut prev = self.h[0];
        for i in 1..(self.n - 1) {
            let cur = self.h[i];
            let lap = prev + self.h[i + 1] - 2.0 * cur;
            self.h[i] = cur + k * lap * 0.5;
            prev = cur;
        }
        let hold = if self.radius > 0.0 { 0.6 } else { 2.0 };
        if self.h[0] > hold {
            self.h[0] *= 0.85;
        }
        if self.h[self.n - 1] > hold {
            self.h[self.n - 1] *= 0.85;
        }
    }
}

struct Flake {
    p: V2,
    v: V2,
    fall: f32,
    size: f32,
    alpha: f32,
    layer: u8,
    kind: u8,
    phase: f32,
    sway: f32,
    sway_f: f32,
    rot: f32,
    spin: f32,
    seed: f32,
}

struct Clump {
    p: V2,
    v: V2,
    r: f32,
    rot: f32,
    vr: f32,
    seed: f32,
    age: f32,
}

struct Puff {
    p: V2,
    v: V2,
    r: f32,
    life: f32,
    max_life: f32,
    a: f32,
}

struct HatItem {
    p: V2,
    v: V2,
    rot: f32,
    vr: f32,
    kind: i32,
    head_r: f32,
    age: f32,
    resting: bool,
}

struct Shot {
    to_glass: bool,
    p: V2,
    start: V2,
    end: V2,
    r: f32,
    t: f32,
    dur: f32,
    rot: f32,
    from_viewer: bool,
    thrower_idx: Option<usize>,
}

struct Splat {
    p: V2,
    r: f32,
    life: f32,
    max_life: f32,
    seed: f32,
    age: f32,
}

struct Firefly {
    p: V2,
    v: V2,
    phase: f32,
    age: f32,
    life: f32,
    seed: f32,
}

struct GlassDrop {
    p: V2,
    r: f32,
    vy: f32,
    moving: bool,
    stall: f32,
    age: f32,
    life: f32,
    trail: f32,
    wob: f32,
    dead: bool,
}

struct HangingLantern {
    x: f32,
    top: f32,
    len: f32,
    style: i32,
    ang: f32,
    av: f32,
    seed: f32,
    r: f32,
}

struct SkyLantern {
    p: V2,
    t: f32,
    life: f32,
    r: f32,
    seed: f32,
    rise: f32,
}

struct CrackerString {
    top: V2,
    n: usize,
    t: f32,
    popped: usize,
    dur: f32,
}

struct CrackerFlash {
    p: V2,
    t: f32,
}

struct LionScroll {
    x: f32,
    top_y: f32,
    unroll: f32,
    age: f32,
    text: String,
}

struct TeruItem {
    x: f32,
    top: f32,
    len: f32,
    r: f32,
    ang: f32,
    av: f32,
    seed: f32,
}

struct BatItem {
    p: V2,
    v: V2,
    phase: f32,
    r: f32,
}

struct TanzakuStrip {
    hook: usize,
    len: f32,
    ang: f32,
    av: f32,
    color: f32,
    wish: String,
}

struct PropItem {
    kind: SK,
    p: V2,
    v: V2,
    r: f32,
    life: f32,
    rot: f32,
    vr: f32,
    bites: i32,
    on_ground: bool,
}

struct BridgeBird {
    p: V2,
    slot: usize,
    flap: f32,
    side: f32,
    body_r: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Act {
    Idle,
    Walk,
    Wave,
    Pound,
    Rear,
    Chew,
    Tongue,
    Fly,
    Perch,
    Dive,
}

struct Resident {
    species: Species,
    x: f32,
    y: f32,
    v: V2,
    body_r: f32,
    head_r: f32,
    hat: i32,
    hat_on: bool,
    scarf: i32, // palette or wool color index
    style: i32, // kid hair / lion color / animal palette
    seed: f32,
    scale: f32,
    side: f32,
    facing: Spring,
    squash: Spring,
    head_dx: Spring,
    head_dy: Spring,
    arm_r: Spring,
    arm_l: Spring,
    blink: f32,
    blink_timer: f32,
    mouth: f32,
    target_x: f32,
    target_y: f32,
    wait_timer: f32,
    carried: bool,
    air: bool,
    surf_id: Option<u32>,
    act: Act,
    act_t: f32,
    gait: f32,
    rear: f32,
    prop: f32,
    prop_ang: f32,
    tongue: f32,
    tongue_tgt: V2,
    croak: f32,
    flap: f32,
    fly: f32,
    up: f32,
    throw_cd: f32,
}

impl Resident {
    fn new(species: Species, x: f32, y: f32, surf_id: Option<u32>, idx: usize, rng: &mut Rng) -> Self {
        let (body_r, head_r, scale) = match species {
            Species::Snowman => (rng.r(10.5, 13.5), rng.r(7.2, 9.0), 1.3),
            Species::Yukata => (rng.r(9.5, 11.2), rng.r(7.4, 8.6), 1.3),
            Species::Lion => (12.0, 11.5, 1.35),
            Species::Rabbit => (rng.r(8.5, 10.0), rng.r(6.8, 7.8), 1.3),
            Species::Mejiro => (6.6, 4.8, 1.35),
            Species::Frog => (7.8, 5.2, 1.35),
            Species::Squirrel => (8.2, 6.2, 1.3),
            Species::Magpie => (7.0, 5.0, 1.3),
        };
        let hat = match species {
            Species::Snowman => (idx % 4 + 1) as i32,
            Species::Yukata => (idx % 5) as i32,
            Species::Lion => (idx % 2) as i32,
            Species::Rabbit => (idx % 3) as i32,
            _ => (idx % 2) as i32,
        };
        let scarf = (idx % 6) as i32;
        Self {
            species,
            x,
            y,
            v: V2::zero(),
            body_r,
            head_r,
            hat,
            hat_on: true,
            scarf,
            style: hat,
            seed: rng.r(0.0, 100.0),
            scale,
            side: if idx % 2 == 0 { 1.0 } else { -1.0 },
            facing: Spring::new(if idx % 2 == 0 { 0.4 } else { -0.4 }, 70.0, 13.0),
            squash: Spring::new(1.0, 340.0, 12.0),
            head_dx: Spring::new(0.0, 210.0, 10.0),
            head_dy: Spring::new(0.0, 230.0, 11.0),
            arm_r: Spring::new(-0.45, 170.0, 13.0),
            arm_l: Spring::new(-0.45, 170.0, 13.0),
            blink: 0.0,
            blink_timer: rng.r(1.5, 4.5),
            mouth: 0.6,
            target_x: x,
            target_y: y,
            wait_timer: rng.r(1.0, 3.2),
            carried: false,
            air: false,
            surf_id,
            act: Act::Idle,
            act_t: 0.0,
            gait: rng.r(0.0, 6.28),
            rear: 0.0,
            prop: 0.0,
            prop_ang: 0.0,
            tongue: 0.0,
            tongue_tgt: V2::new(18.0, 10.0),
            croak: 0.0,
            flap: rng.r(0.0, 6.28),
            fly: 0.0,
            up: 0.0,
            throw_cd: rng.r(3.5, 8.0),
        }
    }

    fn hit_test(&self, p: V2) -> bool {
        let h = (self.body_r * 2.0 + self.head_r * 2.6) * self.scale;
        let w = (self.body_r * 1.55) * self.scale;
        p.x >= self.x - w && p.x <= self.x + w && p.y <= self.y + 8.0 && p.y >= self.y - h
    }

    fn to_gpu(&self, light: V3, look_target: V2, time: f32, halloween: bool) -> FigureGPU {
        let dx = ((look_target.x - self.x) / 260.0).clamp(-1.0, 1.0);
        let dy = ((self.y - look_target.y) / 260.0).clamp(-1.0, 1.0);

        let f1 = V4::new(
            self.facing.x,
            self.squash.x,
            (self.v.x * 0.0009).clamp(-0.32, 0.32),
            self.head_dx.x,
        );
        let (f2, f3, f4, f5, f6) = match self.species {
            Species::Snowman => (
                V4::new(self.head_dy.x, self.arm_r.x, self.arm_l.x, self.blink),
                V4::new(dx, dy, 0.0, self.side),
                V4::new(if self.hat_on { self.hat as f32 } else { 0.0 }, 0.0, self.scarf as f32, 0.0),
                V4::new(self.seed, (time * 2.4 + self.seed).sin() * 0.14 - self.v.x * 0.004, 0.0, 1.0),
                V4::new(self.body_r, self.head_r, 0.0, self.mouth),
            ),
            Species::Yukata => (
                V4::new(self.head_dy.x, self.arm_r.x, self.arm_l.x, self.blink),
                V4::new(dx, dy, 0.0, self.side),
                V4::new(self.style as f32, 1.0, self.scarf as f32, 0.0),
                V4::new(self.seed, (time * 3.0 + self.seed).sin() * 0.25 + 0.3, 0.0, 1.0),
                V4::new(self.body_r, self.head_r, 0.0, self.mouth),
            ),
            Species::Lion => (
                V4::new(self.head_dy.x, self.gait, self.rear, self.blink),
                V4::new(dx, dy, 0.0, self.side),
                V4::new(self.style as f32, 2.0, self.scarf as f32, 0.0),
                V4::new(self.seed, (time * 3.6 + self.seed).sin() * 0.4, 0.0, 1.0),
                V4::new(self.body_r, self.head_r, 0.0, self.mouth),
            ),
            Species::Rabbit => (
                V4::new(
                    self.head_dy.x,
                    0.2 + (time * 2.1 + self.seed).sin() * 0.12,
                    -0.2 + (time * 2.1 + self.seed + 0.6).sin() * 0.12,
                    self.blink,
                ),
                V4::new(dx, dy, self.prop, self.side),
                V4::new(self.style as f32, 3.0, 0.0, 0.0),
                V4::new(self.seed, self.prop_ang, 0.0, 1.0),
                V4::new(self.body_r, self.head_r, 0.0, (time * 5.0 + self.seed).sin() * 0.4),
            ),
            Species::Mejiro => (
                V4::new(self.head_dy.x, self.flap, self.fly, self.blink),
                V4::new(dx, dy, if self.act == Act::Idle && (time * 2.5 + self.seed).sin() > 0.85 { 0.8 } else { 0.0 }, self.side),
                V4::new(self.style as f32, 4.0, 0.0, 0.0),
                V4::new(self.seed, (time * 5.0 + self.seed).sin() * 0.3, 0.0, 1.0),
                V4::new(self.body_r, self.head_r, 0.0, ((time * 3.2 + self.seed).sin()).max(0.0) * 0.5),
            ),
            Species::Frog => (
                V4::new(self.head_dy.x, self.croak, self.tongue, self.blink),
                V4::new(dx, dy, 0.0, self.side),
                V4::new(self.style as f32, 5.0, 0.0, 0.0),
                V4::new(self.seed, if self.air { 1.0 } else { 0.0 }, 0.0, 1.0),
                V4::new(self.body_r, self.head_r, self.tongue_tgt.x, self.tongue_tgt.y),
            ),
            Species::Squirrel => (
                V4::new(self.head_dy.x, (time * 2.8 + self.seed).sin() * 0.35, self.up, self.blink),
                V4::new(dx, dy, if self.air { 0.8 } else { 0.0 }, self.side),
                V4::new(self.style as f32, 6.0, if halloween { 1.0 } else { 0.0 }, 0.0),
                V4::new(self.seed, if self.act == Act::Chew { 0.8 } else { 0.1 }, 0.0, 1.0),
                V4::new(self.body_r, self.head_r, self.prop, (time * 3.0).frac_bits_safe()),
            ),
            Species::Magpie => (
                V4::new(self.head_dy.x, self.flap, self.fly, self.blink),
                V4::new(dx, dy, 0.0, self.side),
                V4::new(self.style as f32, 7.0, 0.0, 0.0),
                V4::new(self.seed, (time * 3.4 + self.seed).sin() * 0.25, 0.0, 1.0),
                V4::new(self.body_r, self.head_r, 0.0, 0.0),
            ),
        };
        FigureGPU {
            f: [
                V4::new(self.x, self.y, self.scale, 1.0),
                f1,
                f2,
                f3,
                f4,
                f5,
                f6,
                V4::new(light.x, light.y, light.z, 0.0),
            ],
        }
    }
}

trait FracSafe {
    fn frac_bits_safe(self) -> f32;
}
impl FracSafe for f32 {
    fn frac_bits_safe(self) -> f32 {
        self - self.floor()
    }
}

pub struct World {
    pub desk: Desk,
    pub rng: Rng,
    pub scene: SceneID,
    switching: bool,
    pub time: f64,
    pub fade: f32,
    pub wind: f32,
    pub gust: f32,
    gust_timer: f32,
    pub cursor: V2,
    pub cursor_v: V2,
    pub alt_held: bool,
    pub pointer_down: bool,

    pub taskbar_surf: Option<Surface>,
    pub win_surfs: HashMap<u32, Surface>,
    pub ground_surfs: Vec<Surface>,
    pub occ: Vec<V4>,
    pub win_occ: Vec<V4>,
    flip: bool,
    last_win_poll: f64,
    layout_key: String,

    flakes: Vec<Flake>,
    clumps: Vec<Clump>,
    puffs: Vec<Puff>,
    hats: Vec<HatItem>,
    shots: Vec<Shot>,
    splats: Vec<Splat>,

    // Rain
    drops: Vec<GlassDrop>,
    terus: Vec<TeruItem>,
    fireflies: Vec<Firefly>,
    rain_spawn_acc: f32,
    shower: f32,
    shower_timer: f32,

    // New Year
    hangs: Vec<HangingLantern>,
    sky_lanterns: Vec<SkyLantern>,
    crackers: Vec<CrackerString>,
    flashes: Vec<CrackerFlash>,
    scroll: Option<LionScroll>,
    qing_pos: V2,
    qing_v: V2,
    qing_eaten: bool,
    next_cracker_at: f32,

    // Mid-Autumn
    moon_rise: f32,
    mortar_squash: f32,
    rabbit_lantern_pos: V2,
    rabbit_lantern_v: V2,

    // Autumn
    props: Vec<PropItem>,
    bats: Vec<BatItem>,
    next_bats_at: f32,
    autumn_dusk: f32,

    // Qixi
    qixi_night: f32,
    qixi_held: f32,
    bridge_on: bool,
    bridge_birds: Vec<BridgeBird>,
    tanzaku_items: Vec<TanzakuStrip>,
    qixi_auto_at: f32,
    qixi_auto_until: f32,

    // Residents
    residents: Vec<Resident>,
    carried_idx: Option<usize>,
    drag_offset: V2,

    // Fireworks & Countdown
    pub fireworks: Fireworks,
    pub countdown: Countdown,
    pub pending_audio: Vec<AudioEvent>,

    // Frame outputs (reused buffers to avoid per-frame allocations)
    pub g_flakes: Vec<FlakeGPU>,
    tmp_far: Vec<FlakeGPU>,
    tmp_mid: Vec<FlakeGPU>,
    tmp_near: Vec<FlakeGPU>,
    pub far_range: std::ops::Range<usize>,
    pub mid_range: std::ops::Range<usize>,
    pub near_range: std::ops::Range<usize>,
    pub g_piles: Vec<PileGPU>,
    pub g_heights: Vec<f32>,
    pub g_sky: Vec<SpriteGPU>,
    pub g_back: Vec<SpriteGPU>,
    pub g_figs: Vec<FigureGPU>,
    pub g_front: Vec<SpriteGPU>,
    pub g_glass: Vec<SpriteGPU>,
    pub g_labels: Vec<LabelDraw>,
}

impl World {
    pub fn new(initial_scene: SceneID) -> Self {
        let desk = Desk::new();
        let mut w = Self {
            desk,
            rng: Rng::from_time(),
            scene: initial_scene,
            switching: false,
            time: 0.0,
            fade: 0.0,
            wind: 0.0,
            gust: 0.0,
            gust_timer: 6.0,
            cursor: V2::zero(),
            cursor_v: V2::zero(),
            alt_held: false,
            pointer_down: false,
            taskbar_surf: None,
            win_surfs: HashMap::new(),
            ground_surfs: Vec::new(),
            occ: Vec::new(),
            win_occ: Vec::new(),
            flip: false,
            last_win_poll: -10.0,
            layout_key: String::new(),
            flakes: Vec::with_capacity(2400),
            clumps: Vec::new(),
            puffs: Vec::new(),
            hats: Vec::new(),
            shots: Vec::new(),
            splats: Vec::new(),
            drops: Vec::new(),
            terus: Vec::new(),
            fireflies: Vec::new(),
            rain_spawn_acc: 0.0,
            shower: 0.0,
            shower_timer: 20.0,
            hangs: Vec::new(),
            sky_lanterns: Vec::new(),
            crackers: Vec::new(),
            flashes: Vec::new(),
            scroll: None,
            qing_pos: V2::zero(),
            qing_v: V2::zero(),
            qing_eaten: false,
            next_cracker_at: 18.0,
            moon_rise: 0.0,
            mortar_squash: 0.0,
            rabbit_lantern_pos: V2::zero(),
            rabbit_lantern_v: V2::zero(),
            props: Vec::new(),
            bats: Vec::new(),
            next_bats_at: 4.0,
            autumn_dusk: 0.0,
            qixi_night: 0.0,
            qixi_held: 0.0,
            bridge_on: false,
            bridge_birds: Vec::new(),
            tanzaku_items: Vec::new(),
            qixi_auto_at: 18.0,
            qixi_auto_until: -1.0,
            residents: Vec::new(),
            carried_idx: None,
            drag_offset: V2::zero(),
            fireworks: Fireworks::new(),
            countdown: Countdown::new(),
            pending_audio: Vec::new(),
            g_flakes: Vec::new(),
            tmp_far: Vec::new(),
            tmp_mid: Vec::new(),
            tmp_near: Vec::new(),
            far_range: 0..0,
            mid_range: 0..0,
            near_range: 0..0,
            g_piles: Vec::new(),
            g_heights: Vec::new(),
            g_sky: Vec::new(),
            g_back: Vec::new(),
            g_figs: Vec::new(),
            g_front: Vec::new(),
            g_glass: Vec::new(),
            g_labels: Vec::new(),
        };
        w.sync_surfaces(0.016);
        w.enter_scene(initial_scene);
        w
    }

    pub fn stage_bounds(&self) -> (f32, f32, f32) {
        if let Some(ref tb) = self.taskbar_surf {
            (tb.x0, tb.x1(), tb.y)
        } else if let Some(g) = self.ground_surfs.first() {
            (g.x0, g.x1(), g.y)
        } else {
            let b = self.desk.virtual_bounds();
            (b.min_x(), b.max_x(), b.max_y() - 3.0)
        }
    }

    pub fn stage_top_at(&self, x: f32) -> f32 {
        if let Some(ref tb) = self.taskbar_surf {
            tb.top_at(x) + 1.5
        } else if let Some(g) = self.ground_surfs.first() {
            g.top_at(x) + 1.5
        } else {
            self.desk.virtual_bounds().max_y() - 3.0
        }
    }

    pub fn wants_mouse_capture(&self) -> bool {
        if self.alt_held || self.carried_idx.is_some() {
            return true;
        }
        self.residents.iter().any(|r| r.hit_test(self.cursor))
    }

    pub fn set_cursor(&mut self, p: V2, dt: f32) {
        if dt > 0.001 {
            let nv = (p - self.cursor) / dt;
            self.cursor_v = self.cursor_v * 0.5 + nv * 0.5;
        }
        self.cursor = p;
    }

    pub fn on_mouse_down(&mut self) {
        self.pointer_down = true;
        if self.alt_held {
            self.alt_click(self.cursor);
            return;
        }
        for (i, r) in self.residents.iter_mut().enumerate().rev() {
            if r.hit_test(self.cursor) {
                r.carried = true;
                r.air = false;
                r.surf_id = None;
                self.carried_idx = Some(i);
                self.drag_offset = V2::new(r.x, r.y) - self.cursor;
                r.squash.v -= 2.5;
                break;
            }
        }
    }

    pub fn on_mouse_up(&mut self) {
        self.pointer_down = false;
        if let Some(i) = self.carried_idx.take() {
            if let Some(r) = self.residents.get_mut(i) {
                r.carried = false;
                r.air = true;
                r.v = V2::new(
                    self.cursor_v.x.clamp(-950.0, 950.0),
                    self.cursor_v.y.clamp(-950.0, 500.0),
                );
            }
        }
    }

    pub fn alt_click(&mut self, p: V2) {
        let bounds = self.desk.virtual_bounds();
        let btuple = (bounds.min_x(), bounds.max_x(), bounds.min_y(), bounds.max_y());
        match self.scene {
            SceneID::Snow => {
                let start = V2::new(bounds.mid_x(), bounds.max_y() - 32.0);
                self.shots.push(Shot {
                    to_glass: false,
                    p: start,
                    start,
                    end: p,
                    r: 7.5,
                    t: 0.0,
                    dur: 0.38,
                    rot: self.rng.r(0.0, 6.28),
                    from_viewer: true,
                    thrower_idx: None,
                });
            }
            SceneID::Countdown => {
                self.fireworks.launch_shell(
                    V2::new(p.x, bounds.max_y() - 16.0),
                    p,
                    ShellKind::Henka,
                    1.0,
                    false,
                    btuple,
                    &mut self.rng,
                );
            }
            SceneID::LunarNewYear => {
                let n = self.rng.r(14.0, 22.0) as usize;
                self.crackers.push(CrackerString {
                    top: p,
                    n,
                    t: 0.0,
                    popped: 0,
                    dur: n as f32 * 0.075,
                });
                let pan = (((p.x - bounds.min_x()) / bounds.w.max(1.0)) * 2.0 - 1.0).clamp(-0.9, 0.9);
                self.pending_audio.push(AudioEvent::Cracker { pan });
            }
            SceneID::Sakura => {
                let sz = self.rng.r(5.0, 8.2);
                for _ in 0..34 {
                    let a = self.rng.r(-PI, 0.0);
                    let sp = self.rng.r(60.0, 240.0);
                    self.scatter(p, V2::new(a.cos() * sp, a.sin() * sp * 0.8 - 40.0), 4, sz);
                }
            }
            SceneID::Rain => {
                for _ in 0..6 {
                    if self.fireflies.len() < 26 {
                        let a = self.rng.r(0.0, 6.28);
                        self.fireflies.push(Firefly {
                            p: p + V2::new(a.cos() * 6.0, a.sin() * 6.0),
                            v: V2::new(a.cos() * 20.0, a.sin() * 20.0),
                            phase: self.rng.r(0.0, 6.28),
                            age: 0.0,
                            life: self.rng.r(24.0, 40.0),
                            seed: self.rng.r(0.0, 50.0),
                        });
                    }
                }
            }
            SceneID::Autumn => {
                if self.props.len() < 12 {
                    for k in -1..=1 {
                        self.props.push(PropItem {
                            kind: SK::Acorn,
                            p: p + V2::new(k as f32 * 5.0, -4.0),
                            v: V2::new(self.rng.r(-70.0, 70.0), self.rng.r(-130.0, -40.0)),
                            r: 6.5,
                            life: 16.0,
                            rot: self.rng.r(-0.5, 0.5),
                            vr: self.rng.r(-7.0, 7.0),
                            bites: 0,
                            on_ground: false,
                        });
                    }
                }
            }
            SceneID::MidAutumn => {
                if self.props.len() < 8 {
                    self.props.push(PropItem {
                        kind: SK::Mooncake,
                        p,
                        v: V2::new(self.rng.r(-30.0, 30.0), -60.0),
                        r: 8.5,
                        life: 20.0,
                        rot: self.rng.r(-0.3, 0.3),
                        vr: self.rng.r(-4.0, 4.0),
                        bites: 0,
                        on_ground: false,
                    });
                }
            }
            SceneID::Qixi => {
                if self.tanzaku_items.len() < 12 {
                    let hook = self.tanzaku_items.len();
                    let wish = QIXI_WISHES[self.rng.i(QIXI_WISHES.len())].to_string();
                    self.tanzaku_items.push(TanzakuStrip {
                        hook,
                        len: self.rng.r(28.0, 36.0),
                        ang: self.rng.r(-0.18, 0.18),
                        av: self.rng.r(-0.6, 0.6),
                        color: (hook % 5) as f32,
                        wish,
                    });
                }
            }
            SceneID::Fireworks => {}
        }
    }

    pub fn scatter(&mut self, p: V2, v: V2, kind: u8, size: f32) {
        if self.flakes.len() > 6000 {
            return;
        }
        self.flakes.push(Flake {
            p,
            v,
            fall: match kind {
                8 => 580.0,
                4 => self.rng.r(24.0, 42.0),
                5 => self.rng.r(30.0, 52.0),
                6 => self.rng.r(22.0, 36.0),
                _ => self.rng.r(42.0, 78.0),
            },
            size,
            alpha: if kind == 8 { self.rng.r(0.45, 0.72) } else { 1.0 },
            layer: 1,
            kind,
            phase: self.rng.r(0.0, 6.28),
            sway: self.rng.r(8.0, 20.0),
            sway_f: self.rng.r(0.7, 1.4),
            rot: self.rng.r(0.0, 6.28),
            spin: self.rng.r(-8.0, 8.0),
            seed: self.rng.f(),
        });
    }

    pub fn enter_scene(&mut self, id: SceneID) {
        self.scene = id;
        self.switching = false;
        self.layout_key.clear();
        self.flakes.clear();
        self.clumps.clear();
        self.puffs.clear();
        self.hats.clear();
        self.shots.clear();
        self.splats.clear();
        self.drops.clear();
        self.terus.clear();
        self.fireflies.clear();
        self.hangs.clear();
        self.sky_lanterns.clear();
        self.crackers.clear();
        self.flashes.clear();
        self.scroll = None;
        self.qing_eaten = false;
        self.moon_rise = 0.0;
        self.mortar_squash = 0.0;
        self.props.clear();
        self.bats.clear();
        self.autumn_dusk = 0.0;
        self.qixi_night = 0.0;
        self.qixi_held = 0.0;
        self.bridge_on = false;
        self.bridge_birds.clear();
        self.tanzaku_items.clear();
        self.qixi_auto_at = self.time as f32 + 12.0;
        self.residents.clear();
        self.carried_idx = None;
        self.fireworks.reset();
        self.countdown.reset();
        self.pending_audio.clear();
        self.shower = 0.0;
        self.shower_timer = 18.0;
        self.next_cracker_at = self.time as f32 + 14.0;

        if let Some(ref mut tb) = self.taskbar_surf {
            tb.h.fill(0.0);
        }
        for s in self.win_surfs.values_mut() {
            s.h.fill(0.0);
        }
        for g in &mut self.ground_surfs {
            g.h.fill(0.0);
        }

        let bounds = self.desk.virtual_bounds();
        // Pre-seed rich piles & flakes on entry matching original visual richness.
        if id.fall().piles() {
            let is_snow = id.fall() == Fall::Snow;
            if let Some(ref mut tb) = self.taskbar_surf {
                let sd = self.rng.r(0.0, 50.0);
                tb.prefill(9.5, is_snow, sd);
            }
            let has_tb = self.taskbar_surf.is_some();
            for g in &mut self.ground_surfs {
                let sd = self.rng.r(0.0, 50.0);
                g.prefill(if has_tb { 3.5 } else { 11.0 }, is_snow, sd);
            }
            for s in self.win_surfs.values_mut() {
                let sd = self.rng.r(0.0, 50.0);
                s.prefill(7.5, is_snow, sd);
            }
        }

        if id.fall() != Fall::None {
            let (tf, tm, tn) = self.flake_targets(&bounds, id.fall(), 0.45);
            for (layer, count) in [(0u8, tf), (1u8, tm), (2u8, tn)] {
                for _ in 0..count {
                    let mut f = self.spawn_flake(&bounds, id.fall(), Some(layer));
                    f.p.y = self.rng.r(bounds.min_y() - 20.0, bounds.max_y());
                    self.flakes.push(f);
                }
            }
        }

        self.layout_scene_props();

        if id == SceneID::Qixi {
            // Seed 4 hanging tanzaku wishes on the bamboo right away
            for k in 0..4 {
                self.tanzaku_items.push(TanzakuStrip {
                    hook: k,
                    len: self.rng.r(28.0, 35.0),
                    ang: self.rng.r(-0.08, 0.08),
                    av: 0.0,
                    color: k as f32,
                    wish: QIXI_WISHES[k].to_string(),
                });
            }
        }

        if id == SceneID::LunarNewYear {
            for _ in 0..9 {
                let r = self.rng.r(6.0, 14.0);
                self.sky_lanterns.push(SkyLantern {
                    p: V2::new(
                        self.rng.r(bounds.min_x() + 60.0, bounds.max_x() - 60.0),
                        self.rng.r(bounds.min_y() + 80.0, bounds.max_y() - 60.0),
                    ),
                    t: self.rng.r(1.0, 10.0),
                    life: self.rng.r(26.0, 40.0),
                    r,
                    seed: self.rng.f(),
                    rise: 6.0 + r * 1.3,
                });
            }
        }

        if id == SceneID::Rain {
            for _ in 0..32 {
                self.drops.push(GlassDrop {
                    p: V2::new(
                        self.rng.r(bounds.min_x() + 16.0, bounds.max_x() - 16.0),
                        self.rng.r(bounds.min_y() + 16.0, bounds.max_y() - 32.0),
                    ),
                    r: self.rng.r(1.8, 5.4),
                    vy: 0.0,
                    moving: false,
                    stall: 0.0,
                    age: 0.0,
                    life: self.rng.r(18.0, 38.0),
                    trail: 0.0,
                    wob: self.rng.r(0.0, 6.28),
                    dead: false,
                });
            }
        }

        // Spawn residents on taskbar / ground stage
        if let Some(sp) = id.species() {
            let (sx0, sx1, sy) = self.stage_bounds();
            let sid = self.taskbar_surf.as_ref().map(|t| t.id);
            let count = match sp {
                Species::Snowman => 3,
                Species::Yukata => 4,
                Species::Lion => 2,
                Species::Rabbit => 2,
                Species::Mejiro => 3,
                Species::Frog => 3,
                Species::Squirrel => 2,
                Species::Magpie => 4,
            };
            for k in 0..count {
                let frac = (k as f32 + 1.0) / (count as f32 + 1.0);
                let rx = mixf(sx0 + 110.0, (sx1 - 110.0).max(sx0 + 120.0), frac)
                    + self.rng.r(-35.0, 35.0);
                self.residents
                    .push(Resident::new(sp, rx, sy, sid, k, &mut self.rng));
            }
        }
    }

    fn layout_scene_props(&mut self) {
        let key = format!("{:?}:{:?}", self.desk.screens.len(), self.desk.virtual_bounds());
        if key == self.layout_key {
            return;
        }
        self.layout_key = key;
        self.hangs.clear();
        self.terus.clear();
        for s in &self.desk.screens {
            let top = s.rect.min_y() + 26.0;
            // NewYear hanging lanterns
            let mut x = s.rect.min_x() + 72.0;
            let mut k = 0;
            while x < s.rect.max_x() - 60.0 {
                let style = if k % 5 == 2 { 1 } else { 0 };
                let r = if style == 1 { 12.0 } else { 18.0 };
                let len = if k % 2 == 0 { 26.0 } else { 62.0 };
                self.hangs.push(HangingLantern {
                    x,
                    top,
                    len,
                    style,
                    ang: self.rng.r(-0.05, 0.05),
                    av: 0.0,
                    seed: self.rng.f(),
                    r,
                });
                x += 175.0;
                k += 1;
            }
            // Rain teru teru bozu
            for fx in [0.10f32, 0.86] {
                self.terus.push(TeruItem {
                    x: s.rect.min_x() + s.rect.w * fx,
                    top,
                    len: 34.0,
                    r: 9.8,
                    ang: 0.04,
                    av: 0.0,
                    seed: self.rng.f(),
                });
            }
        }
    }

    pub fn trigger_countdown_preview(&mut self) {
        if self.scene != SceneID::Countdown {
            self.enter_scene(SceneID::Countdown);
        }
        self.countdown.active = true;
        self.countdown.rehearse();
    }

    pub fn trigger_shake_all(&mut self) {
        let mut to_spawn = Vec::new();
        for s in self.win_surfs.values_mut() {
            let mut i = 0;
            while i < s.n {
                if s.h[i] > 1.0 {
                    to_spawn.push((V2::new(s.x0 + i as f32, s.y - s.h[i]), s.h[i]));
                }
                i += 26;
            }
            for h in &mut s.h {
                *h *= 0.15;
            }
        }
        for (p, h) in to_spawn {
            self.clumps.push(Clump {
                p,
                v: V2::new(self.rng.r(-45.0, 45.0), self.rng.r(-55.0, -10.0)),
                r: (2.5 + h * 0.35).min(8.0),
                rot: self.rng.r(0.0, 6.28),
                vr: self.rng.r(-6.0, 6.0),
                seed: self.rng.f(),
                age: 0.0,
            });
            self.puffs.push(Puff {
                p,
                v: V2::new(self.rng.r(-24.0, 24.0), self.rng.r(-24.0, 6.0)),
                r: self.rng.r(6.0, 14.0),
                life: 0.0,
                max_life: 0.65,
                a: 0.45,
            });
        }
    }

    pub fn tick(&mut self, dt: f32, cfg: &AppConfig) -> (bool, Vec<AudioEvent>) {
        let dt = dt.clamp(0.001, 1.0 / 20.0);
        self.time += dt as f64;

        let target_scene = cfg.target_scene();
        if target_scene != self.scene && !self.switching {
            self.switching = true;
        }
        let target_fade = if cfg.enabled && !self.switching { 1.0 } else { 0.0 };
        self.fade += (target_fade - self.fade) * (dt * 2.5).min(1.0);
        if (self.fade - target_fade).abs() < 0.005 {
            self.fade = target_fade;
        }
        if self.switching && self.fade <= 0.001 {
            self.enter_scene(target_scene);
        }

        let mut overlay_changed = false;
        let poll_interval = if self.pointer_down { 0.016 } else { 0.15 };
        if self.time - self.last_win_poll > poll_interval {
            self.last_win_poll = self.time;
            overlay_changed = self.sync_surfaces(dt);
        }

        // Wind & Sakura/Autumn gusts
        let base_wind = cfg.wind * 110.0;
        let drift = noise1(self.time as f32 * 0.17) * 32.0;
        if matches!(self.scene, SceneID::Sakura | SceneID::Autumn) {
            self.gust_timer -= dt;
            if self.gust_timer <= 0.0 {
                self.gust = self.rng.r(110.0, 230.0) * self.rng.sign();
                self.gust_timer = self.rng.r(6.0, 13.0);
                // Gust tears petals/leaves off ledges into the air
                let kind = if self.scene == SceneID::Sakura { 4u8 } else { 5u8 };
                let bounds = self.desk.virtual_bounds();
                let sz = if kind == 4 { self.rng.r(6.0, 9.5) } else { self.rng.r(12.0, 18.0) };
                for _ in 0..22 {
                    let px = self.rng.r(bounds.min_x(), bounds.max_x());
                    let py = self.rng.r(bounds.min_y(), bounds.max_y() * 0.85);
                    let vx = self.gust * self.rng.r(0.6, 1.2);
                    let vy = self.rng.r(-40.0, 20.0);
                    self.scatter(V2::new(px, py), V2::new(vx, vy), kind, sz);
                }
            }
            self.gust *= (-dt * 1.1).exp();
        } else {
            self.gust *= (-dt * 2.0).exp();
        }
        self.wind = base_wind + drift + self.gust;

        let bounds = self.desk.virtual_bounds();
        let btuple = (bounds.min_x(), bounds.max_x(), bounds.min_y(), bounds.max_y());
        let stage = self.stage_bounds();
        let fall = self.scene.fall();

        // Countdown update
        self.countdown.active = self.scene == SceneID::Countdown && cfg.enabled;
        let manual_cd = cfg.scene_mode == SceneID::Countdown.key();
        self.countdown.update(dt, &bounds, stage, manual_cd, &mut self.rng);
        if self.countdown.fire_salvo {
            for fx in [0.22f32, 0.50, 0.78] {
                let x = bounds.min_x() + bounds.w * fx;
                let y = bounds.min_y() + bounds.h * self.rng.r(0.18, 0.34);
                self.fireworks.launch_shell(
                    V2::new(x, bounds.max_y() - 16.0),
                    V2::new(x, y),
                    if fx == 0.5 { ShellKind::Kamuro } else { ShellKind::Henka },
                    if fx == 0.5 { 1.3 } else { 1.05 },
                    fx == 0.5,
                    btuple,
                    &mut self.rng,
                );
            }
        }

        // Fireworks update
        self.fireworks.active = self.scene == SceneID::Fireworks && cfg.enabled;
        self.fireworks.showing = self.scene == SceneID::Countdown && self.countdown.running;
        self.fireworks.senko_tick(
            dt,
            self.cursor,
            self.alt_held && self.scene == SceneID::Fireworks,
            &mut self.rng,
        );
        self.fireworks.hand_tick(
            self.cursor,
            self.alt_held && self.scene == SceneID::Fireworks,
            self.pointer_down,
            btuple,
            &mut self.rng,
        );
        self.fireworks.update(dt, btuple, self.wind, &mut self.rng);

        // Ambient particles matched to original 3-layer density ratios
        if cfg.enabled && fall != Fall::None {
            let (tf, tm, tn) = self.flake_targets(&bounds, fall, cfg.amount);
            let mut counts = [0usize; 3];
            for f in &self.flakes {
                counts[(f.layer as usize).min(2)] += 1;
            }
            let tgts = [tf, tm, tn];
            for l in 0..3 {
                if counts[l] < tgts[l] {
                    let add = (tgts[l] - counts[l]).min((tgts[l] / 45).max(3));
                    for _ in 0..add {
                        let fl = self.spawn_flake(&bounds, fall, Some(l as u8));
                        self.flakes.push(fl);
                    }
                }
            }
        }

        self.update_flakes(dt, &bounds, cfg);
        self.flip = !self.flip;
        if let Some(ref mut tb) = self.taskbar_surf {
            tb.relax(dt, self.flip);
        }
        for s in self.win_surfs.values_mut() {
            s.relax(dt, self.flip);
        }
        for g in &mut self.ground_surfs {
            g.relax(dt, self.flip);
        }

        self.update_clumps_puffs_hats(dt, stage.2);
        self.update_shots_and_splats(dt);
        self.update_scene_fx(dt, &bounds, stage, cfg);
        self.update_residents(dt, &bounds, stage, cfg);

        self.build_frame(cfg);
        let mut aud = self.fireworks.take_audio();
        aud.append(&mut self.pending_audio);
        (overlay_changed, aud)
    }

    fn flake_targets(&self, b: &RectF, fall: Fall, amount: f32) -> (usize, usize, usize) {
        let area = (b.w * b.h / (1920.0 * 1080.0)).clamp(0.4, 2.5);
        let d = fall.density();
        let rain_mul = if fall == Fall::Rain { 1.0 + 1.8 * self.shower } else { 1.0 };
        let tf = ((260.0 + 1000.0 * amount) * area * d.0 * rain_mul) as usize;
        let tm = ((90.0 + 500.0 * amount) * area * d.1 * rain_mul) as usize;
        let tn = ((5.0 + 26.0 * amount) * area * d.2 * rain_mul) as usize;
        let sum = tf + tm + tn;
        if sum > 1400 {
            let scale = 1400.0 / sum as f32;
            (
                (tf as f32 * scale) as usize,
                (tm as f32 * scale) as usize,
                (tn as f32 * scale) as usize,
            )
        } else {
            (tf, tm, tn)
        }
    }

    fn spawn_flake(&mut self, b: &RectF, fall: Fall, force_layer: Option<u8>) -> Flake {
        let layer = force_layer.unwrap_or_else(|| {
            let r = self.rng.f();
            if r < 0.58 { 0 } else if r < 0.96 { 1 } else { 2 }
        });
        let (kind, size, fall_spd, alpha, sway, sway_f, spin) = match fall {
            Fall::Snow => match layer {
                0 => (0, self.rng.r(1.1, 2.3), self.rng.r(20.0, 38.0), self.rng.r(0.36, 0.72), self.rng.r(3.0, 9.0), self.rng.r(0.4, 0.9), self.rng.r(-1.2, 1.2)),
                1 => {
                    if self.rng.chance(0.18) {
                        (1, self.rng.r(6.8, 12.0), self.rng.r(30.0, 46.0), self.rng.r(0.88, 1.0), self.rng.r(8.0, 16.0), self.rng.r(0.3, 0.7), self.rng.r(-1.4, 1.4))
                    } else {
                        (0, self.rng.r(2.5, 5.2), self.rng.r(40.0, 74.0), self.rng.r(0.82, 1.0), self.rng.r(6.0, 15.0), self.rng.r(0.5, 1.1), self.rng.r(-1.2, 1.2))
                    }
                }
                _ => (2, self.rng.r(12.0, 24.0), self.rng.r(85.0, 145.0), self.rng.r(0.22, 0.42), self.rng.r(10.0, 24.0), self.rng.r(0.3, 0.7), self.rng.r(-1.0, 1.0)),
            },
            Fall::Petals => {
                let sp = self.rng.r(1.2, 3.2) * self.rng.sign();
                match layer {
                    0 => (4, self.rng.r(2.6, 3.8), self.rng.r(16.0, 26.0), self.rng.r(0.48, 0.72), self.rng.r(6.0, 14.0), self.rng.r(0.3, 0.7), sp),
                    1 => (4, self.rng.r(6.5, 10.0), self.rng.r(26.0, 44.0), self.rng.r(0.92, 1.0), self.rng.r(14.0, 30.0), self.rng.r(0.3, 0.7), sp),
                    _ => (4, self.rng.r(13.0, 20.0), self.rng.r(60.0, 90.0), self.rng.r(0.45, 0.65), self.rng.r(20.0, 40.0), self.rng.r(0.3, 0.7), sp),
                }
            }
            Fall::Leaves => {
                let sp = self.rng.r(1.2, 3.0) * self.rng.sign();
                match layer {
                    0 => (5, self.rng.r(5.5, 8.0), self.rng.r(20.0, 32.0), self.rng.r(0.55, 0.78), self.rng.r(6.0, 14.0), self.rng.r(0.3, 0.7), sp),
                    1 => (5, self.rng.r(13.0, 19.0), self.rng.r(34.0, 58.0), 1.0, self.rng.r(16.0, 34.0), self.rng.r(0.3, 0.7), sp),
                    _ => (5, self.rng.r(26.0, 36.0), self.rng.r(70.0, 110.0), self.rng.r(0.5, 0.72), self.rng.r(24.0, 44.0), self.rng.r(0.3, 0.7), sp),
                }
            }
            Fall::Rain => {
                let heavy = self.shower;
                let (s, sp, al) = match layer {
                    0 => (self.rng.r(9.0, 15.0), self.rng.r(420.0, 560.0), self.rng.r(0.22, 0.36)),
                    1 => (self.rng.r(16.0, 26.0), self.rng.r(640.0, 880.0), self.rng.r(0.42, 0.65)),
                    _ => (self.rng.r(46.0, 70.0), self.rng.r(1100.0, 1400.0), self.rng.r(0.10, 0.17)),
                };
                (8, s * (1.0 + 0.3 * heavy), sp, (al * (1.0 + 0.5 * heavy)).min(0.85), 0.0, 0.0, 0.0)
            }
            Fall::None => (0, 4.0, 30.0, 0.0, 0.0, 0.5, 0.0),
        };
        let span_l = b.min_x() - 100.0 - self.wind.max(0.0) * 2.0;
        let span_r = b.max_x() + 100.0 - self.wind.min(0.0) * 2.0;
        Flake {
            p: V2::new(self.rng.r(span_l, span_r), b.min_y() - self.rng.r(8.0, 75.0)),
            v: V2::new(self.wind * 0.6, fall_spd),
            fall: fall_spd,
            size,
            alpha,
            layer,
            kind,
            phase: self.rng.r(0.0, 6.28),
            sway,
            sway_f,
            rot: self.rng.r(0.0, 6.28),
            spin,
            seed: self.rng.f(),
        }
    }

    fn update_flakes(&mut self, dt: f32, bounds: &RectF, cfg: &AppConfig) {
        let pile_ok = self.scene.fall().piles();
        let is_snow = self.scene.fall() == Fall::Snow;
        let wind = self.wind;
        let t = self.time as f32;
        let cur = self.cursor;
        let cv = self.cursor_v;
        let cv_len = cv.len();
        let umb = if self.scene == SceneID::Rain && self.alt_held {
            Some(self.cursor)
        } else {
            None
        };
        let mut splashes = Vec::new();
        let mut i = 0;
        while i < self.flakes.len() {
            let f = &mut self.flakes[i];
            let lmul = match f.layer { 0 => 0.55, 1 => 1.0, _ => 1.35 } * if f.kind == 8 { 1.4 } else { 1.0 };
            let target_vx = if f.kind == 8 {
                wind * lmul
            } else {
                wind * lmul + (f.phase + t * f.sway_f * 2.2).cos() * f.sway
            };
            f.v.x += (target_vx - f.v.x) * (dt * 1.8).min(1.0);
            f.v.y += (f.fall - f.v.y) * (dt * 1.8).min(1.0);

            // Cursor air wake pushes mid/near flakes smoothly
            if f.layer > 0 && cv_len > 20.0 {
                let d = f.p - cur;
                let dist = d.len();
                if dist < 120.0 {
                    let w = (1.0 - dist / 120.0).powi(2);
                    let away = if dist > 0.01 { d * (cv_len * 0.35 / dist) } else { V2::new(cv_len * 0.35, 0.0) };
                    let gain = w * (dt * 7.0).min(1.0) * if f.layer == 2 { 0.6 } else { 1.0 };
                    f.v += (cv * 0.85 + away) * gain;
                }
            }
            f.v.x = f.v.x.clamp(-700.0, 700.0);
            f.v.y = f.v.y.clamp(-500.0, 700.0);

            let prev_y = f.p.y;
            f.p += f.v * dt;
            f.rot += f.spin * dt;

            let mut landed = false;
            if let Some(up) = umb {
                if f.kind == 8 && (f.p.x - up.x).abs() < 42.0 && f.p.y >= up.y - 54.0 && f.p.y <= up.y - 34.0 {
                    splashes.push(V2::new(f.p.x, up.y - 46.0));
                    landed = true;
                }
            }
            if !landed && f.kind == 8 && f.p.y >= bounds.max_y() - 6.0 {
                if self.rng.chance(0.28) {
                    splashes.push(V2::new(f.p.x, bounds.max_y() - 6.0));
                }
                landed = true;
            }
            if !landed && pile_ok && f.layer == 1 && f.v.y > 0.0 && f.kind < 7 {
                let sz = if f.kind == 1 { f.size * 0.42 } else { f.size };
                let k = match f.kind {
                    0 | 1 | 2 => if is_snow { 0.27 } else { 0.0 },
                    3 => 0.27,
                    4 => 0.12,
                    5 => 0.08,
                    _ => 0.0,
                };
                if k > 0.0 {
                    let area = sz * sz * k;
                    let width = (sz * 1.3).max(2.0);
                    let mut best: Option<(u8, u32, f32)> = None;
                    let mut check = |s: &Surface, kind: u8, id: u32| {
                        let ix = (f.p.x - s.x0).round() as isize;
                        if ix >= 0 && (ix as usize) < s.n && s.vis[ix as usize] != 0 {
                            let top = s.top_at(f.p.x);
                            if prev_y <= top + 2.0 && f.p.y >= top {
                                if best.map(|b| top < b.2).unwrap_or(true) {
                                    best = Some((kind, id, top));
                                }
                            }
                        }
                    };
                    if let Some(ref tb) = self.taskbar_surf {
                        check(tb, 1, 0);
                    }
                    if cfg.window_pile {
                        for s in self.win_surfs.values() {
                            check(s, 0, s.id);
                        }
                    }
                    for (gi, g) in self.ground_surfs.iter().enumerate() {
                        check(g, 2, gi as u32);
                    }
                    if let Some((kind, id, _)) = best {
                        match kind {
                            1 => {
                                if let Some(ref mut tb) = self.taskbar_surf {
                                    tb.deposit(f.p.x, area, width);
                                }
                            }
                            0 => {
                                if let Some(s) = self.win_surfs.get_mut(&id) {
                                    s.deposit(f.p.x, area, width);
                                }
                            }
                            _ => {
                                if let Some(g) = self.ground_surfs.get_mut(id as usize) {
                                    g.deposit(f.p.x, area, width);
                                }
                            }
                        }
                        landed = true;
                    }
                }
            }

            if landed || f.p.y > bounds.max_y() + 40.0 || f.p.x < bounds.min_x() - 260.0 || f.p.x > bounds.max_x() + 260.0 {
                self.flakes.swap_remove(i);
            } else {
                i += 1;
            }
        }
        for sp in splashes.into_iter().take(12) {
            let vx = self.rng.r(-48.0, 48.0);
            let vy = self.rng.r(-110.0, -60.0);
            let sz = self.rng.r(2.2, 3.6);
            self.scatter(sp, V2::new(vx, vy), 8, sz);
        }
    }

    fn update_clumps_puffs_hats(&mut self, dt: f32, floor_y: f32) {
        let max_y = self.desk.virtual_bounds().max_y() + 60.0;
        for c in &mut self.clumps {
            c.v.y += 680.0 * dt;
            c.p += c.v * dt;
            c.rot += c.vr * dt;
            c.age += dt;
        }
        self.clumps.retain(|c| c.p.y < max_y && c.age < 4.0);
        for pf in &mut self.puffs {
            pf.p += pf.v * dt;
            pf.r += 18.0 * dt;
            pf.life += dt;
        }
        self.puffs.retain(|pf| pf.life < pf.max_life);
        for h in &mut self.hats {
            h.age += dt;
            if !h.resting {
                h.v.y += 720.0 * dt;
                h.p += h.v * dt;
                h.rot += h.vr * dt;
                if h.p.y >= floor_y - 4.0 {
                    h.p.y = floor_y - 4.0;
                    h.v.y *= -0.3;
                    h.v.x *= 0.65;
                    h.vr *= 0.6;
                    if h.v.len() < 18.0 {
                        h.resting = true;
                    }
                }
            }
        }
        if self.hats.len() > 6 {
            self.hats.remove(0);
        }
    }

    fn update_shots_and_splats(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.shots.len() {
            self.shots[i].t += dt;
            let u = (self.shots[i].t / self.shots[i].dur).clamp(0.0, 1.0);
            let arc = if self.shots[i].to_glass { 28.0 } else { 78.0 } * (4.0 * u * (1.0 - u));
            let s = &mut self.shots[i];
            s.p = V2::new(mixf(s.start.x, s.end.x, u), mixf(s.start.y, s.end.y, u) - arc);
            s.rot += dt * 7.0;
            if u >= 1.0 {
                let sh = self.shots.swap_remove(i);
                if sh.to_glass {
                    self.splats.push(Splat {
                        p: sh.end,
                        r: 36.0,
                        life: 0.0,
                        max_life: 5.5,
                        seed: self.rng.f() * 100.0,
                        age: 0.0,
                    });
                } else {
                    for _ in 0..8 {
                        self.puffs.push(Puff {
                            p: sh.end,
                            v: V2::new(self.rng.r(-65.0, 65.0), self.rng.r(-75.0, 20.0)),
                            r: self.rng.r(5.0, 11.0),
                            life: 0.0,
                            max_life: 0.55,
                            a: 0.72,
                        });
                    }
                    // Hit snowman: knock hat off & throw back at glass!
                    let hit_idx = self.residents.iter().position(|r| {
                        r.species == Species::Snowman
                            && Some(self.residents.iter().position(|x| x.x == r.x).unwrap_or(99)) != sh.thrower_idx
                            && r.hit_test(sh.end)
                    });
                    if let Some(ri) = hit_idx {
                        let r = &mut self.residents[ri];
                        r.squash.v -= 4.5;
                        if r.hat_on && r.hat > 0 && self.rng.chance(0.6) {
                            r.hat_on = false;
                            self.hats.push(HatItem {
                                p: V2::new(r.x, r.y - (r.body_r * 2.0 + r.head_r * 1.5) * r.scale),
                                v: V2::new(self.rng.r(-90.0, 90.0), -220.0),
                                rot: 0.0,
                                vr: self.rng.r(-6.0, 6.0),
                                kind: r.hat,
                                head_r: r.head_r,
                                age: 0.0,
                                resting: false,
                            });
                        }
                        if sh.from_viewer {
                            let target = V2::new(
                                self.cursor.x + self.rng.r(-80.0, 80.0),
                                self.cursor.y + self.rng.r(-60.0, 60.0),
                            );
                            let origin = V2::new(r.x, r.y - 28.0);
                            self.shots.push(Shot {
                                to_glass: true,
                                p: origin,
                                start: origin,
                                end: target,
                                r: 8.5,
                                t: 0.0,
                                dur: 0.52,
                                rot: 0.0,
                                from_viewer: false,
                                thrower_idx: Some(ri),
                            });
                        }
                    }
                }
            } else {
                i += 1;
            }
        }
        for sp in &mut self.splats {
            sp.life += dt;
            sp.age = (sp.life / sp.max_life).clamp(0.0, 1.0);
        }
        self.splats.retain(|sp| sp.life < sp.max_life);
    }

    fn update_scene_fx(&mut self, dt: f32, bounds: &RectF, stage: (f32, f32, f32), cfg: &AppConfig) {
        let t = self.time as f32;
        self.layout_scene_props();

        // New Year lanterns, sky lanterns, crackers, qing, scroll
        if self.scene == SceneID::LunarNewYear {
            for h in &mut self.hangs {
                let l = (h.len + h.r).max(20.0);
                let push = (self.wind * 0.004 + noise1(t * 0.35 + h.seed * 9.0) * 0.06) * (30.0 / l);
                h.av += (-9.8 * 60.0 / l * h.ang.sin() + push * 40.0 - h.av * 1.1) * dt;
                h.ang += h.av * dt;
            }
            for sl in &mut self.sky_lanterns {
                sl.t += dt;
                sl.p += V2::new(self.wind * 0.12 + (sl.t * 0.4 + sl.seed * 20.0).sin() * 3.0, -sl.rise) * dt;
                if sl.t > sl.life || sl.p.y < bounds.min_y() - 40.0 {
                    sl.p = V2::new(self.rng.r(bounds.min_x() + 40.0, bounds.max_x() - 40.0), bounds.max_y() + 24.0);
                    sl.t = 0.0;
                }
            }
            // Periodic firecracker
            if t > self.next_cracker_at {
                self.next_cracker_at = t + self.rng.r(28.0, 52.0);
                let cx = self.rng.r(bounds.min_x() + 120.0, bounds.max_x() - 120.0);
                let n = 16usize;
                self.crackers.push(CrackerString {
                    top: V2::new(cx, bounds.min_y() + 110.0),
                    n,
                    t: 0.0,
                    popped: 0,
                    dur: n as f32 * 0.075,
                });
                let pan = (((cx - bounds.min_x()) / bounds.w.max(1.0)) * 2.0 - 1.0).clamp(-0.9, 0.9);
                self.pending_audio.push(AudioEvent::Cracker { pan });
            }
            let mut pops = Vec::new();
            for c in &mut self.crackers {
                c.t += dt;
                let due = ((c.t / c.dur).min(1.0) * c.n as f32) as usize;
                if due > c.popped {
                    for k in c.popped..due {
                        let py = c.top.y + 8.0 + (c.n - 1 - k) as f32 * 3.4;
                        let px = c.top.x + if k % 2 == 0 { -2.4 } else { 2.4 };
                        pops.push(V2::new(px, py));
                    }
                    c.popped = due;
                }
            }
            self.crackers.retain(|c| c.popped < c.n || c.t <= c.dur + 0.3);
            for p in pops {
                self.flashes.push(CrackerFlash { p, t: 0.0 });
                let sz = self.rng.r(2.8, 4.4);
                for _ in 0..5 {
                    let a = self.rng.r(0.0, 6.28);
                    let sp = self.rng.r(40.0, 150.0);
                    self.scatter(p, V2::new(a.cos() * sp, a.sin() * sp * 0.7 - 70.0), 3, sz);
                }
            }
            for f in &mut self.flashes {
                f.t += dt;
            }
            self.flashes.retain(|f| f.t < 0.35);

            // Qing pendulum
            if self.alt_held {
                if self.qing_eaten {
                    self.qing_pos = self.cursor + V2::new(0.0, 38.0);
                    self.qing_v = V2::zero();
                    self.qing_eaten = false;
                }
                let anchor = self.cursor + V2::new(0.0, 4.0);
                self.qing_v.y += 300.0 * dt;
                self.qing_v *= (1.0 - dt * 1.6).max(0.0);
                self.qing_pos += self.qing_v * dt;
                let d = self.qing_pos - anchor;
                let l = d.len();
                if l > 38.0 {
                    let n = d / l;
                    self.qing_pos = anchor + n * 38.0;
                }
            } else {
                self.qing_eaten = false;
                self.qing_pos = self.cursor + V2::new(0.0, 38.0);
            }
            if let Some(ref mut sc) = self.scroll {
                sc.age += dt;
                sc.unroll = (sc.unroll + dt * 1.5).min(1.0);
                if sc.age > 8.0 {
                    self.scroll = None;
                }
            }
        }

        // Mid-Autumn moon rise & rabbit lantern
        if self.scene == SceneID::MidAutumn {
            self.moon_rise = (self.moon_rise + dt / 10.0).min(1.0);
            self.mortar_squash = (self.mortar_squash - dt * 6.0).max(0.0);
            if self.alt_held {
                let anchor = self.cursor + V2::new(0.0, 2.0);
                self.rabbit_lantern_v.y += 280.0 * dt;
                self.rabbit_lantern_v *= (1.0 - dt * 2.0).max(0.0);
                self.rabbit_lantern_pos += self.rabbit_lantern_v * dt;
                let d = self.rabbit_lantern_pos - anchor;
                let l = d.len();
                if l > 32.0 {
                    self.rabbit_lantern_pos = anchor + d / l * 32.0;
                }
            } else {
                self.rabbit_lantern_pos = self.cursor + V2::new(0.0, 32.0);
            }
            if self.flakes.len() < 42 && self.rng.chance(dt * 4.0) {
                let ox = self.rng.r(bounds.min_x(), bounds.max_x());
                let os = self.rng.r(5.0, 7.8);
                let w = self.wind;
                self.scatter(V2::new(ox, bounds.min_y() - 10.0), V2::new(w * 0.4, 28.0), 6, os);
            }
        }

        // Rain: shower cycle, teru sway, glass drops with trails & merging, fireflies
        if self.scene == SceneID::Rain {
            self.shower_timer -= dt;
            if self.shower_timer < -12.0 {
                self.shower_timer = self.rng.r(35.0, 65.0);
            }
            self.shower = if self.shower_timer < 0.0 {
                ((-self.shower_timer / 12.0) * PI).sin().max(0.0)
            } else {
                0.0
            };
            for te in &mut self.terus {
                let l = te.len + te.r * 2.0;
                let push = (self.wind * 0.004 + noise1(t * 0.4 + te.seed * 9.0) * 0.07) * (30.0 / l);
                te.av += (-9.8 * 60.0 / l * te.ang.sin() + push * 40.0 - te.av * 1.2) * dt;
                te.ang += te.av * dt;
            }
            self.rain_spawn_acc += dt * (2.5 + 8.0 * cfg.amount) * (1.0 + 2.0 * self.shower);
            while self.rain_spawn_acc > 1.0 && self.drops.len() < 260 {
                self.rain_spawn_acc -= 1.0;
                let u = self.rng.f();
                let r = if u < 0.7 {
                    self.rng.r(1.3, 2.7)
                } else if u < 0.94 {
                    self.rng.r(2.9, 4.3)
                } else {
                    self.rng.r(4.6, 6.8)
                };
                self.drops.push(GlassDrop {
                    p: V2::new(self.rng.r(bounds.min_x(), bounds.max_x()), self.rng.r(bounds.min_y(), bounds.max_y() - 20.0)),
                    r,
                    vy: 0.0,
                    moving: false,
                    stall: 0.0,
                    age: 0.0,
                    life: self.rng.r(18.0, 38.0),
                    trail: 0.0,
                    wob: self.rng.r(0.0, 6.28),
                    dead: false,
                });
            }
            let mut trails = Vec::new();
            for d in &mut self.drops {
                d.age += dt;
                if !d.moving && d.r > 3.6 && self.rng.chance(dt * 0.35 * (d.r - 3.2)) {
                    d.moving = true;
                }
                if d.moving {
                    if d.stall > 0.0 {
                        d.stall -= dt;
                        d.vy = 0.0;
                    } else {
                        d.vy += (30.0 + 26.0 * d.r - d.vy) * (dt * 3.0).min(1.0);
                        let dy = d.vy * dt;
                        d.p.y += dy;
                        d.p.x += noise1(d.age * 1.6 + d.wob * 10.0) * dt * 24.0;
                        d.trail -= dy;
                        if d.trail < 0.0 {
                            d.trail = self.rng.r(7.0, 20.0);
                            trails.push(GlassDrop {
                                p: d.p - V2::new(self.rng.r(-0.9, 0.9), d.r * 1.1),
                                r: (d.r * 0.22).max(0.6),
                                vy: 0.0,
                                moving: false,
                                stall: 0.0,
                                age: 0.0,
                                life: self.rng.r(2.5, 6.5),
                                trail: 0.0,
                                wob: 0.0,
                                dead: false,
                            });
                            d.r *= 0.985;
                        }
                        if d.r < 3.0 {
                            d.moving = false;
                        }
                    }
                }
                if d.p.y - d.r > bounds.max_y() || d.age > d.life {
                    d.dead = true;
                }
            }
            self.drops.retain(|d| !d.dead);
            let room = 300usize.saturating_sub(self.drops.len());
            self.drops.extend(trails.into_iter().take(room));

            for ff in &mut self.fireflies {
                ff.age += dt;
                let steer = V2::new(noise1(t * 0.5 + ff.seed), noise1(t * 0.5 + ff.seed + 17.0)) * 40.0;
                ff.v += (steer - ff.v * 0.6) * dt;
                ff.p += ff.v * dt;
            }
            self.fireflies.retain(|ff| ff.age < ff.life);
        }

        // Autumn rake & Halloween bats
        if self.scene == SceneID::Autumn {
            self.autumn_dusk = (self.autumn_dusk + dt / 10.0).min(1.0);
            if self.alt_held && self.cursor_v.x.abs() > 20.0 {
                let dir = if self.cursor_v.x > 0.0 { 1.0 } else { -1.0 };
                let cx = self.cursor.x;
                if let Some(ref mut tb) = self.taskbar_surf {
                    if (self.cursor.y - tb.y).abs() < 48.0 {
                        let rem = tb.dig(cx, 26.0, 2.2 * dt * 8.0);
                        if rem > 0.01 {
                            tb.deposit(cx + dir * 16.0, rem, 10.0);
                        }
                    }
                }
            }
            if SceneID::is_halloween_today() {
                if t > self.next_bats_at {
                    self.next_bats_at = t + self.rng.r(10.0, 18.0);
                    let left = self.rng.chance(0.5);
                    let y = bounds.min_y() + bounds.h * self.rng.r(0.15, 0.42);
                    for _ in 0..3 {
                        self.bats.push(BatItem {
                            p: V2::new(if left { bounds.min_x() - 40.0 } else { bounds.max_x() + 40.0 }, y + self.rng.r(-30.0, 30.0)),
                            v: V2::new((if left { 1.0 } else { -1.0 }) * self.rng.r(140.0, 200.0), self.rng.r(-10.0, 10.0)),
                            phase: self.rng.r(0.0, 6.28),
                            r: self.rng.r(4.5, 6.2),
                        });
                    }
                }
                for b in &mut self.bats {
                    b.phase += dt * 11.0;
                    b.p += (b.v + V2::new(0.0, b.phase.sin() * 22.0)) * dt;
                }
                self.bats.retain(|b| b.p.x > bounds.min_x() - 160.0 && b.p.x < bounds.max_x() + 160.0);
            }
        }

        // Qixi Milky Way, magpie bridge, swaying bamboo wishes
        if self.scene == SceneID::Qixi {
            self.qixi_night = (self.qixi_night + dt / 6.0).min(1.0);
            for st in &mut self.tanzaku_items {
                let push = self.wind * 0.002 + noise1(t * 0.7 + st.hook as f32) * 0.05;
                st.av += (-12.0 * st.ang.sin() + push - st.av * 1.6) * dt;
                st.ang += st.av * dt;
            }
            self.qixi_held = if self.alt_held { self.qixi_held + dt } else { 0.0 };
            if t > self.qixi_auto_at && !self.bridge_on {
                self.qixi_auto_until = t + 24.0;
                self.qixi_auto_at = t + 120.0;
            }
            let want_bridge = self.qixi_held > 0.35 || t < self.qixi_auto_until;
            if want_bridge && !self.bridge_on {
                self.bridge_on = true;
                self.bridge_birds = (0..13)
                    .map(|slot| BridgeBird {
                        p: V2::new(self.rng.r(bounds.min_x() - 80.0, bounds.max_x() + 80.0), bounds.max_y() - 30.0),
                        slot,
                        flap: self.rng.r(0.0, 6.28),
                        side: if slot < 6 { 1.0 } else { -1.0 },
                        body_r: self.rng.r(5.6, 6.6),
                    })
                    .collect();
            } else if !want_bridge && self.bridge_on {
                self.bridge_on = false;
                self.bridge_birds.clear();
            }
            if self.bridge_on {
                let a = V2::new(bounds.min_x() + bounds.w * 0.25, bounds.min_y() + bounds.h * 0.28);
                let v = V2::new(bounds.min_x() + bounds.w * 0.65, bounds.min_y() + bounds.h * 0.28);
                let ctrl = V2::new((a.x + v.x) * 0.5, a.y - 82.0);
                for b in &mut self.bridge_birds {
                    let u = 0.05 + 0.9 * (b.slot as f32 / 12.0);
                    let tgt = a * ((1.0 - u) * (1.0 - u)) + ctrl * (2.0 * (1.0 - u) * u) + v * (u * u)
                        + V2::new(0.0, (t * 1.8 + b.slot as f32 * 0.7).sin() * 2.0);
                    b.p += (tgt - b.p) * (dt * 2.6).min(1.0);
                    b.flap += dt * 10.0;
                }
            }
        }

        // Props (acorns & mooncakes)
        for pr in &mut self.props {
            pr.life -= dt;
            if !pr.on_ground {
                pr.v.y += 820.0 * dt;
                pr.p += pr.v * dt;
                pr.rot += pr.vr * dt;
                if pr.p.y >= stage.2 - pr.r * 0.5 {
                    pr.p.y = stage.2 - pr.r * 0.5;
                    if pr.v.y > 160.0 {
                        pr.v.y *= -0.35;
                        pr.v.x *= 0.6;
                    } else {
                        pr.v = V2::zero();
                        pr.rot *= 0.2;
                        pr.on_ground = true;
                    }
                }
            }
        }
        self.props.retain(|pr| pr.life > 0.0 && pr.bites < 4);
    }

    fn update_residents(&mut self, dt: f32, bounds: &RectF, stage: (f32, f32, f32), cfg: &AppConfig) {
        if !cfg.residents {
            return;
        }
        let t = self.time as f32;
        let (stage_x0, stage_x1, stage_y) = stage;

        for (i, r) in self.residents.iter_mut().enumerate() {
            r.facing.step(dt);
            r.squash.step(dt);
            r.head_dx.step(dt);
            r.head_dy.step(dt);
            r.arm_r.step(dt);
            r.arm_l.step(dt);
            r.gait += dt * if r.v.x.abs() > 4.0 { 7.5 } else { 1.2 };
            r.flap += dt * 11.0;

            r.blink_timer -= dt;
            if r.blink_timer <= 0.0 {
                r.blink = 1.0;
                r.blink_timer = self.rng.r(2.0, 5.2);
            }
            r.blink = (r.blink - dt * 7.5).max(0.0);

            if r.carried {
                r.x = self.cursor.x + self.drag_offset.x;
                r.y = self.cursor.y + self.drag_offset.y;
                r.arm_r.target = 0.8;
                r.arm_l.target = 0.8;
                continue;
            }

            if r.air {
                r.v.y += 920.0 * dt;
                r.x += r.v.x * dt;
                r.y += r.v.y * dt;
                r.arm_r.target = 0.9;
                r.arm_l.target = 0.9;

                let mut landed = false;
                if r.v.y > 0.0 {
                    for s in self.win_surfs.values() {
                        if r.x >= s.x0 + 18.0 && r.x <= s.x1() - 18.0 {
                            let top = s.top_at(r.x) + 1.5;
                            if r.y >= top && r.y - r.v.y * dt <= top + 18.0 {
                                r.y = top;
                                r.v = V2::zero();
                                r.air = false;
                                r.surf_id = Some(s.id);
                                r.squash.v -= 4.2;
                                landed = true;
                                break;
                            }
                        }
                    }
                }
                if !landed {
                    let s_top = if let Some(ref tb) = self.taskbar_surf {
                        tb.top_at(r.x) + 1.5
                    } else if let Some(g) = self.ground_surfs.first() {
                        g.top_at(r.x) + 1.5
                    } else {
                        stage_y
                    };
                    if r.y >= s_top {
                        r.y = s_top;
                        r.v = V2::zero();
                        r.air = false;
                        r.surf_id = self.taskbar_surf.as_ref().map(|tb| tb.id);
                        r.squash.v -= 4.5;
                    }
                }
                if r.x < bounds.min_x() + 20.0 {
                    r.x = bounds.min_x() + 20.0;
                    r.v.x = r.v.x.abs() * 0.6;
                }
                if r.x > bounds.max_x() - 20.0 {
                    r.x = bounds.max_x() - 20.0;
                    r.v.x = -r.v.x.abs() * 0.6;
                }
                continue;
            }

            let (mut lo_x, mut hi_x) = (stage_x0 + 60.0, (stage_x1 - 60.0).max(stage_x0 + 80.0));
            let base_top = if let Some(ref tb) = self.taskbar_surf {
                tb.top_at(r.x) + 1.5
            } else if let Some(g) = self.ground_surfs.first() {
                g.top_at(r.x) + 1.5
            } else {
                stage_y
            };
            if let Some(sid) = r.surf_id {
                if let Some(ws) = self.win_surfs.get(&sid) {
                    r.y = ws.top_at(r.x) + 1.5;
                    lo_x = ws.x0 + 28.0;
                    hi_x = (ws.x1() - 28.0).max(lo_x + 10.0);
                    if r.x < ws.x0 || r.x > ws.x1() {
                        r.air = true;
                        r.surf_id = None;
                    }
                } else {
                    r.y = base_top;
                }
            } else {
                r.y = base_top;
            }

            // Species-specific special behaviors!
            match r.species {
                Species::Snowman => {
                    if self.countdown.cheer > 0.1 {
                        r.arm_r.target = 1.0 + (t * 8.0 + i as f32).sin() * 0.25;
                        r.arm_l.target = 1.0 - (t * 8.0 + i as f32).sin() * 0.25;
                        r.mouth = 0.95;
                        continue;
                    }
                    r.mouth = 0.6;
                    r.throw_cd -= dt;
                    if r.throw_cd <= 0.0 && (self.cursor - V2::new(r.x, r.y - 24.0)).len() < 150.0 {
                        r.throw_cd = self.rng.r(6.0, 11.0);
                        let origin = V2::new(r.x, r.y - 24.0);
                        let end = self.cursor + V2::new(self.rng.r(-24.0, 24.0), self.rng.r(-24.0, 24.0));
                        self.shots.push(Shot {
                            to_glass: true,
                            p: origin,
                            start: origin,
                            end,
                            r: 8.0,
                            t: 0.0,
                            dur: 0.48,
                            rot: 0.0,
                            from_viewer: false,
                            thrower_idx: Some(i),
                        });
                    }
                }
                Species::Lion => {
                    // Chase hanging qing (lettuce) & rear up to snatch it + unroll blessing scroll!
                    if self.alt_held && !self.qing_eaten {
                        let d = (self.qing_pos.x - r.x).abs();
                        r.target_x = self.qing_pos.x.clamp(lo_x, hi_x);
                        if d < 42.0 && (self.qing_pos.y - r.y).abs() < 95.0 {
                            r.rear = (r.rear + dt * 3.8).min(1.0);
                            r.mouth = 0.95;
                            if r.rear > 0.72 {
                                self.qing_eaten = true;
                                self.scroll = Some(LionScroll {
                                    x: r.x + r.side * 12.0,
                                    top_y: r.y - 68.0,
                                    unroll: 0.0,
                                    age: 0.0,
                                    text: SCROLL_BLESSINGS[self.rng.i(SCROLL_BLESSINGS.len())].to_string(),
                                });
                            }
                        } else {
                            r.rear = (r.rear - dt * 2.5).max(0.0);
                            r.mouth = 0.25 + (t * 2.0 + r.seed).sin().abs() * 0.35;
                        }
                    } else {
                        r.rear = (r.rear - dt * 2.5).max(0.0);
                        r.mouth = 0.15 + (t * 1.8 + r.seed).sin().abs() * 0.25;
                    }
                }
                Species::Rabbit => {
                    // First rabbit pounds mochi at mortar unless following lantern/mooncake
                    if i == 0 && !self.alt_held && self.props.is_empty() {
                        r.act = Act::Pound;
                        r.prop = 2.0;
                        let cyc = (t * 1.35).sin();
                        r.prop_ang = (cyc * 0.5 + 0.5).clamp(0.0, 1.0);
                        if cyc < -0.95 {
                            self.mortar_squash = 0.85;
                        }
                        r.target_x = r.x;
                        continue;
                    } else if self.alt_held {
                        r.target_x = self.rabbit_lantern_pos.x.clamp(lo_x, hi_x);
                        r.prop = 0.0;
                    } else if let Some(pr) = self.props.first() {
                        r.target_x = pr.p.x.clamp(lo_x, hi_x);
                        if (pr.p.x - r.x).abs() < 26.0 {
                            r.prop = 1.3;
                        }
                    } else {
                        r.prop = 0.0;
                    }
                }
                Species::Frog => {
                    // Croak in showers; flick pink tongue when cursor lingers nearby!
                    r.croak = if self.shower > 0.2 {
                        ((t * 4.5 + r.seed).sin().max(0.0)) * 0.9
                    } else {
                        ((t * 1.6 + r.seed).sin().max(0.0)).powf(4.0) * 0.55
                    };
                    let dc = (self.cursor - V2::new(r.x, r.y - 10.0)).len();
                    if dc < 130.0 && !self.alt_held {
                        let lx = (self.cursor.x - r.x) / r.scale;
                        let ly = (r.y - self.cursor.y) / r.scale;
                        r.tongue_tgt = V2::new(lx.clamp(-55.0, 55.0), ly.clamp(-6.0, 48.0));
                        r.tongue = (r.tongue + dt * 5.0).min(1.0);
                        if r.tongue >= 0.95 {
                            r.tongue = 0.0;
                        }
                    } else {
                        r.tongue = (r.tongue - dt * 6.0).max(0.0);
                    }
                    if self.alt_held {
                        r.target_x = self.cursor.x.clamp(lo_x, hi_x);
                    }
                }
                Species::Mejiro => {
                    if self.alt_held {
                        let perch = self.cursor + V2::new(22.0 * 1.25, 4.6 * 1.25);
                        if i == 0 {
                            let d = perch - V2::new(r.x, r.y);
                            if d.len() > 8.0 {
                                r.fly = 1.0;
                                r.x += d.x * (dt * 4.0).min(1.0);
                                r.y += d.y * (dt * 4.0).min(1.0);
                                r.side = if d.x >= 0.0 { 1.0 } else { -1.0 };
                                continue;
                            } else {
                                r.fly = 0.0;
                                r.x = perch.x;
                                r.y = perch.y;
                                continue;
                            }
                        }
                    }
                    r.fly = 0.0;
                }
                Species::Squirrel => {
                    if let Some(pr) = self.props.first() {
                        r.target_x = pr.p.x.clamp(lo_x, hi_x);
                        if (pr.p.x - r.x).abs() < 24.0 {
                            r.up = 1.0;
                            r.prop = 1.0;
                        } else {
                            r.up = 0.2;
                            r.prop = 0.0;
                        }
                    } else {
                        r.up = if (r.v.x).abs() < 5.0 { 0.85 } else { 0.0 };
                        r.prop = 0.0;
                    }
                }
                Species::Yukata | Species::Magpie => {
                    r.fly = 0.0;
                }
            }

            // General walking AI
            let dx = r.target_x - r.x;
            if dx.abs() > 6.0 {
                let spd = match r.species {
                    Species::Rabbit | Species::Frog | Species::Squirrel => 76.0,
                    Species::Lion => 68.0,
                    _ => 42.0,
                };
                let step = dx.signum() * spd;
                r.v.x = step;
                r.x += step * dt;
                r.side = dx.signum();
                r.facing.target = r.side * 0.65;
                r.arm_r.target = (t * 5.0 + i as f32).sin() * 0.35;
                r.arm_l.target = -r.arm_r.target;
            } else {
                r.v.x = 0.0;
                r.facing.target = ((self.cursor.x - r.x) / 280.0).clamp(-0.6, 0.6);
                r.arm_r.target = -0.38;
                r.arm_l.target = -0.38;
                r.wait_timer -= dt;
                if r.wait_timer <= 0.0 {
                    r.target_x = self.rng.r(lo_x, hi_x.max(lo_x + 10.0));
                    r.wait_timer = self.rng.r(2.0, 5.5);
                }
            }
        }
    }

    fn compute_visibility(s: &mut Surface, screens: &[crate::desk::ScreenInfo], occ: &[V4]) {
        let y_line = s.y - 0.5;
        for v in &mut s.vis {
            *v = 0;
        }
        for sc in screens {
            if sc.rect.min_y() <= y_line && sc.rect.max_y() > y_line {
                let lo = (sc.rect.min_x() - s.x0).floor().max(0.0) as usize;
                let hi = (sc.rect.max_x() - s.x0).ceil().min(s.n as f32).max(0.0) as usize;
                if lo < hi {
                    for v in &mut s.vis[lo..hi] {
                        *v = 1;
                    }
                }
            }
        }
        let count = (s.rank.max(0) as usize).min(occ.len());
        for o in &occ[..count] {
            if o.y <= y_line && o.y + o.w >= y_line {
                let lo = (o.x - s.x0 - 1.0).floor().max(0.0) as usize;
                let hi = (o.x + o.z - s.x0 + 1.0).ceil().min(s.n as f32).max(0.0) as usize;
                if lo < hi {
                    for v in &mut s.vis[lo..hi] {
                        *v = 0;
                    }
                }
            }
        }
    }

    fn emit_lights(s: &Surface, time: f32, fade: f32, out: &mut Vec<SpriteGPU>) {
        const BULB_COLS: [V4; 5] = [
            V4::new(1.0, 0.24, 0.16, 1.0),
            V4::new(1.0, 0.72, 0.28, 1.0),
            V4::new(0.22, 0.86, 0.45, 1.0),
            V4::new(0.32, 0.55, 1.0, 1.0),
            V4::new(1.0, 0.86, 0.62, 1.0),
        ];
        let spacing = 34.0f32;
        let start = s.x0 + 26.0;
        let end = s.x1() - 26.0;
        if end <= start {
            return;
        }
        let count = ((end - start) / spacing) as usize;
        let step = (end - start) / (count.max(1) as f32);

        // Continuous wire resting along the snow crest between bulbs.
        let mut prev: Option<V2> = None;
        let mut wx = start - step * 0.5;
        while wx <= end + step * 0.5 {
            let q = V2::new(wx, s.top_at(wx) + 0.9 + 0.35 * (wx * 0.21 + s.seed).sin());
            if let Some(a) = prev {
                out.push(SpriteGPU {
                    a: V4::new(a.x, a.y, 0.55, 0.92 * fade),
                    b: V4::new(SK::Wire as u32 as f32, 0.0, 0.0, 0.0),
                    c: V4::new(q.x, q.y, 0.0, 0.0),
                });
            }
            prev = Some(q);
            wx += 5.0;
        }

        for k in 0..=count {
            let x = start + k as f32 * step;
            let top_y = s.top_at(x);
            let p = V2::new(x, top_y + 0.6);
            let col = BULB_COLS[k % BULB_COLS.len()];
            let hk = ((k as f32 * 1.37).sin() * 43758.5453).fract().abs();
            let breathe = 0.8 + 0.2 * (time * (0.7 + hk * 0.6) + hk * 20.0).sin();
            let flick_h = ((k as f32 + (time * 3.0).floor()).sin() * 12731.3).fract().abs();
            let flick = if flick_h > 0.988 { 0.45 } else { 1.0 };
            let inten = breathe * flick * fade;
            let tilt = (hk - 0.5) * 0.8 + (time * 1.1 + hk * 9.0).sin() * 0.03;
            let tip = p + V2::new(tilt.sin() * 2.8, -2.8 * tilt.cos());
            // Base warm snow glow + bulb + bright tip glow (matching original World.swift)
            out.push(sprite(SK::Glow, p + V2::new(0.0, 0.5), 28.0, 0.42 * inten, 0.0, 0.0, 0.35, col));
            out.push(sprite(SK::Bulb, tip, 2.75, fade, tilt, inten, 0.0, col));
            out.push(sprite(SK::Glow, tip + V2::new(tilt.sin() * 1.4, -1.4), 15.0, 0.62 * inten, 0.0, 0.0, 1.0, col));
        }
    }

    fn sync_surfaces(&mut self, dt: f32) -> bool {
        let had_tb = self.taskbar_surf.is_some();
        let overlay_changed = self.desk.poll_taskbar(self.time);
        self.desk.poll_windows();
        let pile_on = self.scene.fall().piles();
        let is_snow = self.scene.fall() == Fall::Snow;

        if let Some(tb) = self.desk.taskbar {
            match self.taskbar_surf {
                Some(ref mut s) if (s.rect.y - tb.y).abs() < 2.0 && (s.rect.x - tb.x).abs() < 2.0 => {
                    s.carry_to(tb);
                }
                _ => {
                    let seed = self.rng.r(0.0, 100.0);
                    let mut ns = Surface::new(1, 0xFFFF_0001, tb, 12.0, 18.0, seed);
                    if pile_on {
                        let pseed = self.rng.r(0.0, 50.0);
                        ns.prefill(9.5, is_snow, pseed);
                    }
                    self.taskbar_surf = Some(ns);
                }
            }
        } else {
            self.taskbar_surf = None;
        }

        let has_tb = self.taskbar_surf.is_some();
        if self.ground_surfs.len() != self.desk.screens.len() || had_tb != has_tb {
            self.ground_surfs.clear();
            for (idx, sc) in self.desk.screens.iter().enumerate() {
                let (y, cap, mean) = if !has_tb {
                    (sc.rect.max_y() - 4.0, 18.0, 12.0)
                } else {
                    (sc.rect.max_y() - 2.0, 8.0, 3.5)
                };
                let r = RectF::new(sc.rect.x, y, sc.rect.w, 4.0);
                let seed = self.rng.r(0.0, 100.0);
                let mut g = Surface::new(2, 0xFFFE_0000 + idx as u32, r, 0.0, cap, seed);
                if pile_on {
                    let pseed = self.rng.r(0.0, 50.0);
                    g.prefill(mean, is_snow, pseed);
                }
                self.ground_surfs.push(g);
            }
        }

        self.occ.clear();
        self.win_occ.clear();
        let mut rank = 0i32;
        if let Some(ref mut tb) = self.taskbar_surf {
            tb.rank = 0;
            let v = V4::new(tb.rect.x, tb.rect.y, tb.rect.w, tb.rect.h);
            self.occ.push(v);
            self.win_occ.push(v);
            rank = 1;
        }

        for s in self.win_surfs.values_mut() {
            s.alive = false;
        }
        for w in &self.desk.windows {
            if w.rect.w < 120.0 || w.rect.h < 60.0 {
                continue;
            }
            let wv = V4::new(w.rect.x, w.rect.y, w.rect.w, w.rect.h);
            self.win_occ.push(wv);
            // Determine screen containing window top-center.
            let mid_x = w.rect.mid_x();
            let top_y = w.rect.min_y();
            let owning_sc = self
                .desk
                .screens
                .iter()
                .find(|sc| mid_x >= sc.rect.min_x() && mid_x <= sc.rect.max_x() && top_y >= sc.rect.min_y() - 4.0 && top_y <= sc.rect.max_y());
            let covers_screen = owning_sc
                .map(|sc| w.rect.w >= sc.rect.w * 0.96 && w.rect.h >= sc.rect.h * 0.92)
                .unwrap_or(false);
            if !covers_screen {
                self.occ.push(wv);
            }
            let screen_top = owning_sc.map(|sc| sc.rect.min_y());
            let has_sky = screen_top.map(|sy| top_y > sy + 6.0).unwrap_or(false);

            if !has_sky {
                rank += 1;
                continue;
            }

            if let Some(s) = self.win_surfs.get_mut(&w.id) {
                let vx = (w.rect.x - s.rect.x) / dt.max(0.016);
                let vy = (w.rect.y - s.rect.y) / dt.max(0.016);
                let speed = (vx * vx + vy * vy).sqrt();
                s.carry_to(w.rect);
                s.cap = 15.0f32.min((top_y - screen_top.unwrap_or(0.0) - 2.0).max(4.0));
                s.rank = rank;
                s.alive = true;

                if speed > 360.0 && pile_on {
                    let shed = ((speed - 360.0) / 1400.0).clamp(0.05, 0.48);
                    for i in (0..s.n).step_by(22) {
                        if s.h[i] > 1.2 && s.vis[i] != 0 && self.rng.chance(shed) {
                            let p = V2::new(s.x0 + i as f32, s.y - s.h[i]);
                            self.clumps.push(Clump {
                                p,
                                v: V2::new(-vx * 0.25 + self.rng.r(-40.0, 40.0), self.rng.r(-45.0, 10.0)),
                                r: (2.0 + s.h[i] * 0.35).min(6.5),
                                rot: self.rng.r(0.0, 6.28),
                                vr: self.rng.r(-6.0, 6.0),
                                seed: self.rng.f(),
                                age: 0.0,
                            });
                        }
                    }
                    for h in &mut s.h {
                        *h *= 1.0 - shed * 0.35;
                    }
                    for r in &mut self.residents {
                        if r.surf_id == Some(w.id) && speed > 900.0 && !r.carried {
                            r.air = true;
                            r.surf_id = None;
                            r.v = V2::new(vx * 0.42, (vy * 0.35 - 180.0).clamp(-450.0, -80.0));
                        }
                    }
                }
            } else {
                let cap = 15.0f32.min((top_y - screen_top.unwrap_or(0.0) - 2.0).max(4.0));
                let seed = self.rng.r(0.0, 100.0);
                let mut ns = Surface::new(0, w.id, w.rect, 10.0, cap, seed);
                if pile_on {
                    let pseed = self.rng.r(0.0, 50.0);
                    ns.prefill(7.5, is_snow, pseed);
                }
                ns.rank = rank;
                self.win_surfs.insert(w.id, ns);
            }
            rank += 1;
        }
        self.win_surfs.retain(|_, s| s.alive);
        for s in self.win_surfs.values_mut() {
            Self::compute_visibility(s, &self.desk.screens, &self.win_occ);
        }
        overlay_changed
    }

    fn build_frame(&mut self, cfg: &AppConfig) {
        self.g_flakes.clear();
        self.g_piles.clear();
        self.g_heights.clear();
        self.g_sky.clear();
        self.g_back.clear();
        self.g_figs.clear();
        self.g_front.clear();
        self.g_glass.clear();
        self.g_labels.clear();

        let bounds = self.desk.virtual_bounds();
        let t = self.time as f32;
        let fade = self.fade;
        let halloween = self.scene == SceneID::Autumn && SceneID::is_halloween_today();

        // Pack flakes grouped by layer (far, mid, near) reusing preallocated buffers
        self.tmp_far.clear();
        self.tmp_mid.clear();
        self.tmp_near.clear();
        for f in &self.flakes {
            let g = FlakeGPU {
                a: V4::new(f.p.x, f.p.y, f.size, f.alpha * fade),
                b: V4::new(f.rot, f.kind as f32, f.seed, 0.0),
                c: V4::new(f.v.x, f.v.y, if f.layer == 0 { 1.0 } else { 0.0 }, 0.0),
            };
            match f.layer {
                0 => self.tmp_far.push(g),
                1 => self.tmp_mid.push(g),
                _ => self.tmp_near.push(g),
            }
        }
        let far_end = self.tmp_far.len();
        let mid_end = far_end + self.tmp_mid.len();
        self.g_flakes.extend_from_slice(&self.tmp_far);
        self.g_flakes.extend_from_slice(&self.tmp_mid);
        self.g_flakes.extend_from_slice(&self.tmp_near);
        self.far_range = 0..far_end;
        self.mid_range = far_end..mid_end;
        self.near_range = mid_end..self.g_flakes.len();

        // Sky pass (occluded by windows)
        if self.fireworks.dusk > 0.01 {
            let a = self.fireworks.dusk * 0.62 * fade;
            self.g_sky.push(SpriteGPU {
                a: V4::new(bounds.x, bounds.y, 0.0, a),
                b: V4::new(SK::Veil as u32 as f32, 0.025, 0.036, 0.085),
                c: V4::new(bounds.w, bounds.h, 0.35, 0.0),
            });
        }
        if self.scene == SceneID::LunarNewYear {
            let lantern_night = SceneID::is_lantern_festival_today();
            self.g_sky.push(SpriteGPU {
                a: V4::new(bounds.x, bounds.y, 0.0, (if lantern_night { 0.82 } else { 0.62 }) * fade),
                b: V4::new(SK::Veil as u32 as f32, 0.03, 0.014, 0.02),
                c: V4::new(bounds.w, bounds.h, 1.0, 0.0),
            });
            for h in &self.hangs {
                let flick = 0.92 + 0.08 * noise1(t * 3.0 + h.seed * 30.0);
                self.g_sky.push(SpriteGPU {
                    a: V4::new(h.x, h.top, h.r, fade),
                    b: V4::new(SK::Lantern as u32 as f32, h.ang, h.seed, h.len),
                    c: V4::new(h.style as f32, flick, if lantern_night { 1.0 } else { 0.0 }, 0.0),
                });
                let rad_y = if h.style == 1 { h.r * 1.3 } else { h.r * 0.84 };
                let down = h.len + h.r * 0.2 + rad_y;
                let lc = V2::new(h.x + h.ang.sin() * down, h.top + h.ang.cos() * down);
                self.g_labels.push(LabelDraw {
                    spec: LabelSpec {
                        text: "福".to_string(),
                        size_px: 32,
                        vertical: false,
                        bold: true,
                    },
                    center: lc,
                    height: h.r * 1.15,
                    rot: -h.ang,
                    tint: V4::new(0.2, 0.02, 0.02, 0.8 * fade),
                    reveal: 1.0,
                    sky: true,
                });
            }
            for sl in &self.sky_lanterns {
                let a = (sl.t / 2.0).min(1.0) * ((sl.life - sl.t) / 4.0).clamp(0.0, 1.0) * fade;
                let depth = (sl.r - 5.0) / 10.0;
                self.g_sky.push(SpriteGPU {
                    a: V4::new(sl.p.x, sl.p.y, sl.r, a * (0.55 + 0.45 * depth)),
                    b: V4::new(SK::SkyLantern as u32 as f32, (sl.t * 0.7 + sl.seed * 9.0).sin() * 0.08, sl.seed, 0.0),
                    c: V4::new(0.92 + 0.08 * noise1(t * 6.0 + sl.seed * 40.0), 0.0, 0.0, 0.0),
                });
            }
        }
        if self.scene == SceneID::MidAutumn {
            let e = smoothf(self.moon_rise);
            let r = bounds.w.min(bounds.h) * 0.088;
            let moon_p = V2::new(bounds.min_x() + bounds.w * 0.76, bounds.min_y() + bounds.h * mixf(0.48, 0.24, e));
            self.g_sky.push(SpriteGPU {
                a: V4::new(bounds.x, bounds.y, 0.0, smoothf(self.moon_rise * 3.0) * 0.76 * fade),
                b: V4::new(SK::Veil as u32 as f32, 0.016, 0.024, 0.06),
                c: V4::new(bounds.w, bounds.h, 0.35, 0.0),
            });
            self.g_sky.push(SpriteGPU {
                a: V4::new(moon_p.x, moon_p.y, r, fade * smoothf(self.moon_rise * 4.0)),
                b: V4::new(SK::Moon as u32 as f32, 0.0, 0.0, 1.0 - e),
                c: V4::zero(),
            });
        }
        if self.scene == SceneID::Qixi {
            self.g_sky.push(SpriteGPU {
                a: V4::new(bounds.x, bounds.y, 0.0, 0.78 * self.qixi_night * fade),
                b: V4::new(SK::Veil as u32 as f32, 0.016, 0.024, 0.065),
                c: V4::new(bounds.w, bounds.h, 0.12, 0.0),
            });
            let mw_w = bounds.w * 1.15;
            let mw_h = mw_w / 2.167;
            self.g_sky.push(SpriteGPU {
                a: V4::new(bounds.mid_x(), bounds.min_y() + bounds.h * 0.28, 0.0, 0.85 * self.qixi_night * fade),
                b: V4::new(SK::Milkyway as u32 as f32, 0.45, 0.0, 0.0),
                c: V4::new(mw_w, mw_h, bounds.min_y() + bounds.h * 0.55, bounds.min_y() + bounds.h * 0.88),
            });
            // Bright Vega & Altair stars
            let vega = V2::new(bounds.min_x() + bounds.w * 0.65, bounds.min_y() + bounds.h * 0.28);
            let altair = V2::new(bounds.min_x() + bounds.w * 0.25, bounds.min_y() + bounds.h * 0.28);
            for (sp, col) in [(vega, V4::new(0.84, 0.92, 1.0, 1.0)), (altair, V4::new(1.0, 0.94, 0.82, 1.0))] {
                self.g_sky.push(sprite(SK::Glow, sp, 32.0, 0.55 * fade, 0.0, 0.0, 1.0, col));
                self.g_sky.push(sprite(SK::Star, sp, 9.0, 0.95 * fade, 0.0, 0.0, 0.0, col));
            }
        }
        if halloween {
            self.g_sky.push(SpriteGPU {
                a: V4::new(bounds.x, bounds.y, 0.0, 0.55 * self.autumn_dusk * fade),
                b: V4::new(SK::Veil as u32 as f32, 0.03, 0.02, 0.06),
                c: V4::new(bounds.w, bounds.h, 0.25, 0.0),
            });
            let r = bounds.w.min(bounds.h) * 0.07;
            self.g_sky.push(SpriteGPU {
                a: V4::new(bounds.min_x() + bounds.w * 0.80, bounds.min_y() + bounds.h * 0.20, r, fade),
                b: V4::new(SK::Moon as u32 as f32, 0.0, 0.0, 0.85),
                c: V4::zero(),
            });
        }

        // Piles sorted front-to-back by rank (taskbar -> windows -> ground)
        let mat = self.scene.pile_material();
        let push_pile = |s: &Surface, g_piles: &mut Vec<PileGPU>, g_heights: &mut Vec<f32>| {
            if s.h.iter().all(|&v| v < 0.15) {
                return;
            }
            let off = g_heights.len() as f32;
            g_heights.extend_from_slice(&s.h);
            g_piles.push(PileGPU {
                p0: V4::new(s.x0, s.y, s.n as f32, off),
                p1: V4::new(s.radius, s.cap, if s.kind == 0 { s.rank as f32 } else { 0.0 }, s.kind as f32),
                p2: V4::new(s.alpha * (fade * 1.5).min(1.0), 0.0, s.seed, mat),
            });
        };
        if let Some(ref tb) = self.taskbar_surf {
            push_pile(tb, &mut self.g_piles, &mut self.g_heights);
        }
        if cfg.window_pile {
            let mut ws: Vec<&Surface> = self.win_surfs.values().collect();
            ws.sort_by_key(|s| s.rank);
            for s in ws {
                push_pile(s, &mut self.g_piles, &mut self.g_heights);
            }
        }
        for g in &self.ground_surfs {
            push_pile(g, &mut self.g_piles, &mut self.g_heights);
        }

        // Winter C7 string lights resting along the bottom snow crest (matching original World.swift)
        if self.scene.has_lights() && cfg.lights {
            let light_surf = self.taskbar_surf.as_ref().or_else(|| self.ground_surfs.first());
            if let Some(s) = light_surf {
                Self::emit_lights(s, t, fade, &mut self.g_back);
            }
        }

        // Scene front props
        let (sx0, sx1, sy) = self.stage_bounds();
        if self.scene == SceneID::LunarNewYear {
            for c in &self.crackers {
                let left = c.n.saturating_sub(c.popped);
                if left > 0 {
                    self.g_front.push(SpriteGPU {
                        a: V4::new(c.top.x, c.top.y, 0.0, fade),
                        b: V4::new(SK::Cracker as u32 as f32, 0.0, c.n as f32, left as f32),
                        c: V4::zero(),
                    });
                }
            }
            for f in &self.flashes {
                let k = 1.0 - f.t / 0.35;
                self.g_front.push(sprite(SK::Glow, f.p, 22.0 * (0.6 + 0.4 * k), k * k * fade, 0.0, 0.0, 1.0, V4::new(1.0, 0.8, 0.5, 1.0)));
                self.g_front.push(sprite(SK::Glow, f.p, 6.0, k * fade, 0.0, 0.0, 1.0, V4::new(1.0, 0.97, 0.9, 1.0)));
            }
            if let Some(ref sc) = self.scroll {
                let w = 22.0;
                let total_len = 86.0;
                self.g_front.push(SpriteGPU {
                    a: V4::new(sc.x, sc.top_y, w, fade),
                    b: V4::new(SK::Scroll as u32 as f32, 0.0, sc.unroll, total_len),
                    c: V4::zero(),
                });
                self.g_labels.push(LabelDraw {
                    spec: LabelSpec {
                        text: sc.text.clone(),
                        size_px: 26,
                        vertical: true,
                        bold: true,
                    },
                    center: V2::new(sc.x, sc.top_y + total_len * 0.5 + 1.0),
                    height: total_len * 0.82,
                    rot: 0.0,
                    tint: V4::new(0.98, 0.82, 0.32, fade),
                    reveal: sc.unroll,
                    sky: false,
                });
            }
        }
        if self.scene == SceneID::MidAutumn {
            // Mochi mortar beside the first rabbit
            let mx = mixf(sx0 + 110.0, (sx1 - 110.0).max(sx0 + 120.0), 0.333) + 18.0;
            let in_use = self.residents.iter().any(|r| r.prop > 1.5);
            self.g_front.push(SpriteGPU {
                a: V4::new(mx, sy, 9.5, fade),
                b: V4::new(SK::Mortar as u32 as f32, 0.0, self.mortar_squash, if in_use { 0.0 } else { 1.0 }),
                c: V4::zero(),
            });
        }
        if self.scene == SceneID::Rain {
            for te in &self.terus {
                self.g_front.push(SpriteGPU {
                    a: V4::new(te.x, te.top, te.r, fade),
                    b: V4::new(SK::Teru as u32 as f32, te.ang, te.seed, te.len),
                    c: V4::zero(),
                });
            }
            for ff in &self.fireflies {
                let a = (ff.age / 1.5).min(1.0) * ((ff.life - ff.age) / 3.0).clamp(0.0, 1.0)
                    * (0.35 + 0.65 * (t * 4.2 + ff.phase).sin().max(0.0)) * fade;
                self.g_front.push(sprite(SK::Glow, ff.p, 16.0, a, 0.0, 0.0, 1.0, V4::new(0.82, 1.0, 0.42, 1.0)));
                self.g_front.push(sprite(SK::Star, ff.p, 4.0, a, 0.0, 0.0, 0.0, V4::new(0.95, 1.0, 0.68, 1.0)));
            }
            for d in &self.drops {
                self.g_glass.push(SpriteGPU {
                    a: V4::new(d.p.x, d.p.y, d.r, 0.85 * fade),
                    b: V4::new(SK::Drop as u32 as f32, 0.0, if d.moving { 0.45 } else { 0.0 }, 0.0),
                    c: V4::zero(),
                });
            }
        }
        if halloween {
            for (fx, r, face) in [(0.12f32, 15.0, 0.0), (0.165, 10.5, 1.0), (0.87, 13.0, 2.0)] {
                let px = mixf(sx0, sx1, fx);
                let flick = 0.72 + 0.28 * noise1(t * 7.5 + fx * 40.0);
                self.g_front.push(SpriteGPU {
                    a: V4::new(px, sy + 0.6, r, fade),
                    b: V4::new(SK::Pumpkin as u32 as f32, 0.0, face, flick),
                    c: V4::zero(),
                });
            }
            for b in &self.bats {
                self.g_front.push(SpriteGPU {
                    a: V4::new(b.p.x, b.p.y, b.r, fade),
                    b: V4::new(SK::Bat as u32 as f32, 0.0, b.phase.sin(), if b.v.x >= 0.0 { 1.0 } else { -1.0 }),
                    c: V4::zero(),
                });
            }
        }
        if self.scene == SceneID::Qixi {
            let foot = V2::new(sx1 - 92.0, sy + 2.0);
            let sway = (t * 0.8).sin() * 0.02 + self.wind * 0.0005;
            self.g_front.push(SpriteGPU {
                a: V4::new(foot.x, foot.y, 0.0, fade),
                b: V4::new(SK::Sasa as u32 as f32, sway, 0.0, 0.0),
                c: V4::zero(),
            });
            for st in &self.tanzaku_items {
                let (hx, hy) = SASA_HOOKS[st.hook % SASA_HOOKS.len()];
                let hp = foot + V2::new(hx * sway.cos() + hy * sway.sin(), -hx * sway.sin() + hy * sway.cos());
                self.g_front.push(SpriteGPU {
                    a: V4::new(hp.x, hp.y, st.len, fade),
                    b: V4::new(SK::Tanzaku as u32 as f32, st.ang, st.color, 0.0),
                    c: V4::zero(),
                });
                let tc = hp + V2::new(-st.ang.sin() * (st.len * 0.5 + 4.0), st.ang.cos() * (st.len * 0.5 + 4.0));
                self.g_labels.push(LabelDraw {
                    spec: LabelSpec {
                        text: st.wish.clone(),
                        size_px: 14,
                        vertical: true,
                        bold: false,
                    },
                    center: tc,
                    height: st.len * 0.82,
                    rot: st.ang,
                    tint: V4::new(0.16, 0.14, 0.18, fade),
                    reveal: 1.0,
                    sky: false,
                });
            }
            for b in &self.bridge_birds {
                self.g_figs.push(FigureGPU {
                    f: [
                        V4::new(b.p.x, b.p.y, 1.25, fade),
                        V4::new(0.0, 1.0, 0.0, 0.0),
                        V4::new(0.0, b.flap, 1.0, 0.0),
                        V4::new(0.0, 0.0, 0.0, b.side),
                        V4::new(0.0, 7.0, 0.0, 0.0),
                        V4::new(b.slot as f32, 0.0, 0.0, 1.0),
                        V4::new(b.body_r, 4.6, 0.0, 0.0),
                        V4::zero(),
                    ],
                });
            }
        }

        // Clumps, puffs, knocked-off hats
        for c in &self.clumps {
            self.g_front.push(sprite(SK::Ball, c.p, c.r, fade, c.rot, c.seed, 0.25, V4::zero()));
        }
        for pf in &self.puffs {
            let a = pf.a * (1.0 - pf.life / pf.max_life) * fade;
            self.g_front.push(sprite(SK::Powder, pf.p, pf.r, a, 0.0, 0.0, 0.0, V4::new(1.0, 1.0, 1.0, 0.0)));
        }
        for h in &self.hats {
            self.g_figs.push(FigureGPU {
                f: [
                    V4::new(h.p.x, h.p.y, 1.3, fade),
                    V4::new(0.0, 1.0, h.rot, 0.0),
                    V4::zero(),
                    V4::zero(),
                    V4::new(h.kind as f32, 0.0, 0.0, 1.0), // hatOnly = 1
                    V4::zero(),
                    V4::new(11.0, h.head_r, 0.0, 0.0),
                    V4::zero(),
                ],
            });
        }

        // Residents
        let ambient_light = if self.scene == SceneID::Fireworks || self.scene == SceneID::Countdown {
            let mut sum = V3::new(0.0, 0.0, 0.0);
            for l in &self.fireworks.lights {
                let la = (1.0 - (self.fireworks.clock - l.t0) as f32 / 1.5).max(0.0);
                sum = V3::new(sum.x + l.col.x * la * 0.4, sum.y + l.col.y * la * 0.4, sum.z + l.col.z * la * 0.4);
            }
            sum
        } else {
            V3::new(0.0, 0.0, 0.0)
        };
        let look_target = self.countdown.focus.unwrap_or(self.cursor);
        if cfg.residents {
            for r in &self.residents {
                self.g_back.push(sprite(
                    SK::Shadow,
                    V2::new(r.x, r.y + 1.0),
                    r.body_r * r.scale * 1.1,
                    0.22 * fade,
                    0.0,
                    0.0,
                    0.22,
                    V4::new(0.08, 0.1, 0.18, 0.0),
                ));
                self.g_figs.push(r.to_gpu(ambient_light, look_target, t, halloween));
            }
        }

        // Props (acorns & mooncakes)
        for pr in &self.props {
            self.g_front.push(sprite(pr.kind, pr.p, pr.r, fade, pr.rot, pr.bites as f32, 0.0, V4::zero()));
        }

        // Alt-held interactive hand tool
        if self.alt_held {
            match self.scene {
                SceneID::LunarNewYear if !self.qing_eaten => {
                    let sway = (self.qing_pos.x - self.cursor.x).atan2((self.qing_pos.y - self.cursor.y).max(1.0));
                    self.g_glass.push(SpriteGPU {
                        a: V4::new(self.cursor.x, self.cursor.y + 4.0, 0.5, fade),
                        b: V4::new(SK::Wire as u32 as f32, 0.5, 0.1, 0.1),
                        c: V4::new(self.qing_pos.x, self.qing_pos.y - 12.0, 0.0, 0.0),
                    });
                    self.g_glass.push(SpriteGPU {
                        a: V4::new(self.qing_pos.x, self.qing_pos.y, 12.0, fade),
                        b: V4::new(SK::Qing as u32 as f32, -sway, 0.0, 0.0),
                        c: V4::zero(),
                    });
                }
                SceneID::Sakura => {
                    self.g_glass.push(SpriteGPU {
                        a: V4::new(self.cursor.x, self.cursor.y, 1.25, fade),
                        b: V4::new(SK::Sprig as u32 as f32, 0.1, 0.0, 0.0),
                        c: V4::zero(),
                    });
                }
                SceneID::Rain => {
                    self.g_glass.push(SpriteGPU {
                        a: V4::new(self.cursor.x, self.cursor.y, 0.0, fade),
                        b: V4::new(SK::Umbrella as u32 as f32, 0.0, 0.0, 0.0),
                        c: V4::zero(),
                    });
                }
                SceneID::MidAutumn => {
                    let sway = (self.rabbit_lantern_pos.x - self.cursor.x).atan2((self.rabbit_lantern_pos.y - self.cursor.y).max(1.0));
                    self.g_glass.push(SpriteGPU {
                        a: V4::new(self.cursor.x, self.cursor.y + 2.0, 0.6, fade),
                        b: V4::new(SK::Wire as u32 as f32, 0.45, 0.33, 0.2),
                        c: V4::new(self.rabbit_lantern_pos.x, self.rabbit_lantern_pos.y - 8.0, 0.0, 0.0),
                    });
                    self.g_glass.push(SpriteGPU {
                        a: V4::new(self.rabbit_lantern_pos.x, self.rabbit_lantern_pos.y, 11.0, fade),
                        b: V4::new(SK::RabbitLantern as u32 as f32, -sway * 0.6, 0.0, 0.0),
                        c: V4::new(if self.cursor_v.x >= 0.0 { 1.0 } else { -1.0 }, 0.0, 0.0, 0.0),
                    });
                    self.g_glass.push(sprite(SK::Glow, self.rabbit_lantern_pos, 46.0, 0.35 * fade, 0.0, 0.0, 1.0, V4::new(1.0, 0.62, 0.3, 1.0)));
                }
                SceneID::Autumn => {
                    self.g_glass.push(SpriteGPU {
                        a: V4::new(self.cursor.x, self.cursor.y, 0.0, fade),
                        b: V4::new(SK::Rake as u32 as f32, (-self.cursor_v.x * 0.0007).clamp(-0.45, 0.45), 0.0, 0.0),
                        c: V4::zero(),
                    });
                }
                _ => {}
            }
        }

        // Countdown drones & fireworks sprites
        self.countdown.emit(&mut self.g_front, fade);
        self.fireworks.draw(&mut self.g_sky, &mut self.g_front);

        // Snowballs in flight & splats on glass
        for sh in &self.shots {
            self.g_front.push(sprite(SK::Ball, sh.p, sh.r, fade, sh.rot, 0.5, 0.12, V4::zero()));
        }
        for sp in &self.splats {
            let a = (1.0 - smoothf((sp.age - 0.5) / 0.5)) * fade;
            self.g_glass.push(sprite(SK::Splat, sp.p, sp.r, a, 0.0, sp.seed, sp.age, V4::zero()));
        }
    }
}
