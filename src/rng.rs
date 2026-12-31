use std::f32::consts::PI;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}

impl V2 {
    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    #[inline]
    pub fn zero() -> Self {
        Self { x: 0.0, y: 0.0 }
    }
    #[inline]
    pub fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    #[inline]
    pub fn len_sq(self) -> f32 {
        self.x * self.x + self.y * self.y
    }
    #[inline]
    pub fn norm(self) -> Self {
        let l = self.len();
        if l > 1e-6 {
            Self::new(self.x / l, self.y / l)
        } else {
            Self::zero()
        }
    }
    #[inline]
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y
    }
    #[inline]
    pub fn dist(self, o: Self) -> f32 {
        (self - o).len()
    }
}

impl std::ops::Add for V2 {
    type Output = Self;
    #[inline]
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y)
    }
}
impl std::ops::AddAssign for V2 {
    #[inline]
    fn add_assign(&mut self, o: Self) {
        self.x += o.x;
        self.y += o.y;
    }
}
impl std::ops::Sub for V2 {
    type Output = Self;
    #[inline]
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }
}
impl std::ops::SubAssign for V2 {
    #[inline]
    fn sub_assign(&mut self, o: Self) {
        self.x -= o.x;
        self.y -= o.y;
    }
}
impl std::ops::Mul<f32> for V2 {
    type Output = Self;
    #[inline]
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s)
    }
}
impl std::ops::MulAssign<f32> for V2 {
    #[inline]
    fn mul_assign(&mut self, s: f32) {
        self.x *= s;
        self.y *= s;
    }
}
impl std::ops::Div<f32> for V2 {
    type Output = Self;
    #[inline]
    fn div(self, s: f32) -> Self {
        Self::new(self.x / s, self.y / s)
    }
}
impl std::ops::Neg for V2 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl V3 {
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    #[inline]
    pub fn lerp(self, o: Self, t: f32) -> Self {
        Self::new(
            mixf(self.x, o.x, t),
            mixf(self.y, o.y, t),
            mixf(self.z, o.z, t),
        )
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl V4 {
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }
    #[inline]
    pub const fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 0.0,
        }
    }
}

pub struct Rng {
    s: u64,
}

impl Rng {
    pub fn from_time() -> Self {
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self { s: ms | 1 }
    }

    pub fn with_seed(seed: u64) -> Self {
        Self { s: seed | 1 }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.s ^= self.s << 13;
        self.s ^= self.s >> 7;
        self.s ^= self.s << 17;
        self.s
    }

    #[inline]
    pub fn f(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    #[inline]
    pub fn r(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }

    #[inline]
    pub fn i(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() as usize) % n
        }
    }

    #[inline]
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }

    #[inline]
    pub fn sign(&mut self) -> f32 {
        if self.f() < 0.5 {
            -1.0
        } else {
            1.0
        }
    }
}

#[inline]
pub fn clampf(x: f32, a: f32, b: f32) -> f32 {
    x.clamp(a, b)
}

#[inline]
pub fn mixf(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn smoothf(t: f32) -> f32 {
    let x = clampf(t, 0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[inline]
pub fn hashf(n: f32) -> f32 {
    let s = (n * 127.1 + 311.7).sin() * 43758.5453;
    s - s.floor()
}

pub fn noise1(x: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    mixf(hashf(i), hashf(i + 1.0), u) * 2.0 - 1.0
}

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
    pub target: f32,
    pub k: f32,
    pub d: f32,
}

impl Spring {
    pub fn new(x: f32, k: f32, d: f32) -> Self {
        Self {
            x,
            v: 0.0,
            target: x,
            k,
            d,
        }
    }
    pub fn step(&mut self, dt: f32) {
        let n = if dt > 1.0 / 90.0 { 2 } else { 1 };
        let h = dt / n as f32;
        for _ in 0..n {
            self.v += ((self.target - self.x) * self.k - self.v * self.d) * h;
            self.x += self.v * h;
        }
    }
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> V3 {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor() as i32;
    let f = h - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    match i % 6 {
        0 => V3::new(v, t, p),
        1 => V3::new(q, v, p),
        2 => V3::new(p, v, t),
        3 => V3::new(p, q, v),
        4 => V3::new(t, p, v),
        _ => V3::new(v, p, q),
    }
}

pub fn deg(d: f32) -> f32 {
    d * PI / 180.0
}

// -----------------------------------------------------------------------------
// Precise Chinese Lunar Calendar table (1900 - 2100)
// Encoding per year:
//   bits 0..=3  : leap month (0 if none)
//   bits 4..=15 : 12 months, bit (15 - m) set if month m (1..=12) has 30 days
//   bit 16      : set if leap month has 30 days
// -----------------------------------------------------------------------------
const LUNAR_INFO: [u32; 201] = [
    0x04bd8, 0x04ae0, 0x0a570, 0x054d5, 0x0d260, 0x0d950, 0x16554, 0x056a0, 0x09ad0, 0x055d2,
    0x04ae0, 0x0a5b6, 0x0a4d0, 0x0d250, 0x1d255, 0x0b540, 0x0d6a0, 0x0ada2, 0x095b0, 0x14977,
    0x04970, 0x0a4b0, 0x0b4b5, 0x06a50, 0x06d40, 0x1ab54, 0x02b60, 0x09570, 0x052f2, 0x04970,
    0x06566, 0x0d4a0, 0x0ea50, 0x06e95, 0x05ad0, 0x02b60, 0x186e3, 0x092e0, 0x1c8d7, 0x0c950,
    0x0d4a0, 0x1d8a6, 0x0b550, 0x056a0, 0x1a5b4, 0x025d0, 0x092d0, 0x0d2b2, 0x0a950, 0x0b557,
    0x06ca0, 0x0b550, 0x15355, 0x04da0, 0x0a5b0, 0x14573, 0x052b0, 0x0a9a8, 0x0e950, 0x06aa0,
    0x0aea6, 0x0ab50, 0x04b60, 0x0aae4, 0x0a570, 0x05260, 0x0f263, 0x0d950, 0x05b57, 0x056a0,
    0x096d0, 0x04dd5, 0x04ad0, 0x0a4d0, 0x0d4d4, 0x0d250, 0x0d558, 0x0b540, 0x0b6a0, 0x195a6,
    0x095b0, 0x049b0, 0x0a974, 0x0a4b0, 0x0b27a, 0x06a50, 0x06d40, 0x0af46, 0x0ab60, 0x09570,
    0x04af5, 0x04970, 0x064b0, 0x074a3, 0x0ea50, 0x06b58, 0x055c0, 0x0ab60, 0x096d5, 0x092e0,
    0x0c960, 0x0d954, 0x0d4a0, 0x0da50, 0x07552, 0x056a0, 0x0abb7, 0x025d0, 0x092d0, 0x0cab5,
    0x0a950, 0x0b4a0, 0x0baa4, 0x0ad50, 0x055d9, 0x04ba0, 0x0a5b0, 0x15176, 0x052b0, 0x0a930,
    0x07954, 0x06aa0, 0x0ad50, 0x05b52, 0x04b60, 0x0a6e6, 0x0a4e0, 0x0d260, 0x0ea65, 0x0d530,
    0x05aa0, 0x076a3, 0x096d0, 0x04afb, 0x04ad0, 0x0a4d0, 0x1d0b6, 0x0d250, 0x0d520, 0x0dd45,
    0x0b5a0, 0x056d0, 0x055b2, 0x049b0, 0x0a577, 0x0a4b0, 0x0aa50, 0x1b255, 0x06d20, 0x0ada0,
    0x14b63, 0x09370, 0x049f8, 0x04970, 0x064b0, 0x168a6, 0x0ea50, 0x06b20, 0x1a6c4, 0x0aae0,
    0x0a2e0, 0x0d2e3, 0x0c960, 0x0d557, 0x0d4a0, 0x0da50, 0x05d55, 0x056a0, 0x0a6d0, 0x055d4,
    0x052d0, 0x0a9b8, 0x0a950, 0x0b4a0, 0x0b6a6, 0x0ad50, 0x055a0, 0x0aba4, 0x0a5b0, 0x052b0,
    0x0b273, 0x06930, 0x07337, 0x06aa0, 0x0ad50, 0x14b55, 0x04b60, 0x0a570, 0x054e4, 0x0d160,
    0x0e968, 0x0d520, 0x0daa0, 0x16aa6, 0x056d0, 0x04ae0, 0x0a9d4, 0x0a2d0, 0x0d150, 0x0f252,
    0x0d520,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LunarDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub is_leap: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalDateTime {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub millis: u16,
}

pub fn local_now() -> LocalDateTime {
    let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    LocalDateTime {
        year: st.wYear as i32,
        month: st.wMonth as u8,
        day: st.wDay as u8,
        hour: st.wHour as u8,
        minute: st.wMinute as u8,
        second: st.wSecond as u8,
        millis: st.wMilliseconds,
    }
}

fn is_leap_gregorian(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_from_1900_01_31(year: i32, month: u8, day: u8) -> i64 {
    let mut days: i64 = 0;
    for y in 1900..year {
        days += if is_leap_gregorian(y) { 366 } else { 365 };
    }
    const MDAYS: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    for m in 1..month {
        days += MDAYS[(m - 1) as usize];
        if m == 2 && is_leap_gregorian(year) {
            days += 1;
        }
    }
    days + (day as i64 - 1) - 30
}

fn leap_month(y: i32) -> u8 {
    (LUNAR_INFO[(y - 1900) as usize] & 0xF) as u8
}

fn leap_days(y: i32) -> i64 {
    if leap_month(y) == 0 {
        0
    } else if (LUNAR_INFO[(y - 1900) as usize] & 0x10000) != 0 {
        30
    } else {
        29
    }
}

fn month_days(y: i32, m: u8) -> i64 {
    if (LUNAR_INFO[(y - 1900) as usize] & (0x10000 >> m)) != 0 {
        30
    } else {
        29
    }
}

fn lunar_year_days(y: i32) -> i64 {
    let mut sum = 348i64;
    let info = LUNAR_INFO[(y - 1900) as usize];
    let mut mask = 0x8000u32;
    while mask > 0x8 {
        if (info & mask) != 0 {
            sum += 1;
        }
        mask >>= 1;
    }
    sum + leap_days(y)
}

pub fn gregorian_to_lunar(year: i32, month: u8, day: u8) -> LunarDate {
    if !(1900..=2100).contains(&year) {
        return LunarDate {
            year,
            month,
            day,
            is_leap: false,
        };
    }
    let mut offset = days_from_1900_01_31(year, month, day);
    if offset < 0 {
        return LunarDate {
            year: 1899,
            month: 12,
            day: (31 + offset) as u8,
            is_leap: false,
        };
    }
    let mut ly = 1900i32;
    while ly < 2100 {
        let yd = lunar_year_days(ly);
        if offset < yd {
            break;
        }
        offset -= yd;
        ly += 1;
    }
    let leap = leap_month(ly);
    let mut is_leap = false;
    let mut lm = 1u8;
    while lm <= 12 {
        let md = if is_leap {
            leap_days(ly)
        } else {
            month_days(ly, lm)
        };
        if offset < md {
            break;
        }
        offset -= md;
        if leap > 0 && lm == leap && !is_leap {
            is_leap = true;
        } else {
            if is_leap {
                is_leap = false;
            }
            lm += 1;
        }
    }
    LunarDate {
        year: ly,
        month: lm,
        day: (offset + 1) as u8,
        is_leap,
    }
}

pub fn next_gregorian_day(year: i32, month: u8, day: u8) -> (i32, u8, u8) {
    const MDAYS: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let max_d = if month == 2 && is_leap_gregorian(year) {
        29
    } else {
        MDAYS[(month - 1) as usize]
    };
    if day < max_d {
        (year, month, day + 1)
    } else if month < 12 {
        (year, month + 1, 1)
    } else {
        (year + 1, 1, 1)
    }
}
