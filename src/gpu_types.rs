use crate::rng::{V2, V4};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Uniforms {
    pub origin: [f32; 2],
    pub size: [f32; 2],
    pub time: f32,
    pub scale: f32,
    pub occ_n: i32,
    pub pad: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct FireworkUniforms {
    pub clock: f32,
    pub wind: f32,
    pub pad0: f32,
    pub pad1: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct FlakeGPU {
    pub a: V4, // x, y, size, alpha
    pub b: V4, // rot, kind, seed, pad
    pub c: V4, // vx, vy, occ, pad
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SpriteGPU {
    pub a: V4,
    pub b: V4,
    pub c: V4,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PileGPU {
    pub p0: V4, // x0, y, n, offset
    pub p1: V4, // radius, cap, rank, material
    pub p2: V4, // alpha, pad, seed, pad
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct FigureGPU {
    pub f: [V4; 8],
}

impl FigureGPU {
    pub fn zero() -> Self {
        Self { f: [V4::zero(); 8] }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct StarGPU {
    pub s0: V4, // p0.xy, v0.xy
    pub s1: V4, // t0, life, k, g
    pub s2: V4, // rgb, brightness
    pub s3: V4, // rgb after change, change at
    pub s4: V4, // tail sec, glitter, strobe Hz, seed
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LabelGPU {
    pub a: V4, // cx, cy, w, h
    pub b: V4, // u0, v0, u1, v1
    pub c: V4, // r, g, b, a
    pub d: V4, // rot, sky, 0, 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum SK {
    Ball = 0,
    Powder = 1,
    Shadow = 2,
    Bulb = 3,
    Glow = 4,
    Splat = 5,
    Star = 6,
    Wire = 7,
    Smoke = 8,
    Beam = 9,
    Veil = 10,
    Lantern = 11,
    SkyLantern = 12,
    Cracker = 13,
    Qing = 14,
    Scroll = 15,
    Moon = 16,
    RabbitLantern = 17,
    Mortar = 18,
    Mooncake = 19,
    Sprig = 20,
    Drop = 21,
    Teru = 22,
    Umbrella = 23,
    Acorn = 24,
    Rake = 25,
    Pumpkin = 26,
    Bat = 27,
    Milkyway = 28,
    Sasa = 29,
    Tanzaku = 30,
}

#[inline]
pub fn sprite(k: SK, p: V2, r: f32, a: f32, rot: f32, seed: f32, w: f32, c: V4) -> SpriteGPU {
    SpriteGPU {
        a: V4::new(p.x, p.y, r, a),
        b: V4::new(k as u32 as f32, rot, seed, w),
        c,
    }
}

#[inline]
pub fn sprite_simple(k: SK, p: V2, r: f32, a: f32) -> SpriteGPU {
    sprite(k, p, r, a, 0.0, 0.0, 0.0, V4::new(1.0, 1.0, 1.0, 0.0))
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LabelSpec {
    pub text: String,
    pub size_px: i32,
    pub vertical: bool,
    pub bold: bool,
}

#[derive(Clone, Debug)]
pub struct LabelDraw {
    pub spec: LabelSpec,
    pub center: V2,
    pub height: f32,
    pub rot: f32,
    pub tint: V4,
    pub reveal: f32,
    pub sky: bool,
}
