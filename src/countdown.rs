use crate::desk::RectF;
use crate::gpu_types::{sprite, SpriteGPU, SK};
use crate::rng::{local_now, Rng, V2, V4};
use std::collections::HashMap;
use std::ffi::c_void;
use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, SelectObject,
    SetBkMode, SetTextColor, TextOutW, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DEFAULT_CHARSET,
    DIB_RGB_COLORS, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION, FONT_QUALITY, FW_BLACK,
    GetTextExtentPoint32W, TRANSPARENT,
};

struct Drone {
    p: V2,
    v: V2,
    target: V2,
    on: f32,
    want: f32,
    tw: f32,
}

/// 跨年: swarm of 480 glowing drones that rise from the taskbar/ground, count down 10..1,
/// morph into the new year (e.g. 2027) in golden light, then rain down as the fireworks blaze.
pub struct Countdown {
    pub active: bool,
    pub running: bool,
    clock: f64,
    zero_at: f64,
    end_at: f64,
    drones: Vec<Drone>,
    shown: String,
    shapes: HashMap<String, Vec<V2>>,
    pub year: i32,
    pub focus: Option<V2>,
    pub cheer: f32,
    pub fire_salvo: bool,
    rehearse_at: f64,
    armed: bool,
}

const DRONE_COUNT: usize = 420;

impl Countdown {
    pub fn new() -> Self {
        let now = local_now();
        let yr = if now.month == 1 && now.day <= 15 {
            now.year
        } else {
            now.year + 1
        };
        Self {
            active: false,
            running: false,
            clock: 0.0,
            zero_at: 0.0,
            end_at: 0.0,
            drones: Vec::new(),
            shown: String::new(),
            shapes: HashMap::new(),
            year: yr,
            focus: None,
            cheer: 0.0,
            fire_salvo: false,
            rehearse_at: -1.0,
            armed: false,
        }
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.drones.clear();
        self.shown.clear();
        self.focus = None;
        self.cheer = 0.0;
        self.fire_salvo = false;
        self.rehearse_at = -1.0;
        self.armed = false;
    }

    pub fn rehearse(&mut self) {
        self.rehearse_at = self.clock + 0.35;
    }

    pub fn start(&mut self, lead: f64, year: i32, stage_x0: f32, stage_x1: f32, stage_y: f32, rng: &mut Rng) {
        self.year = year;
        self.running = true;
        self.zero_at = self.clock + lead;
        self.end_at = self.zero_at + 28.0;
        self.shown.clear();
        self.fire_salvo = false;
        self.drones = (0..DRONE_COUNT)
            .map(|_| {
                let x = rng.r(stage_x0 + 30.0, stage_x1 - 30.0);
                let p = V2::new(x, stage_y - 4.0);
                Drone {
                    p,
                    v: V2::new(rng.r(-25.0, 25.0), -rng.r(80.0, 180.0)),
                    target: p,
                    on: 0.0,
                    want: 0.0,
                    tw: rng.r(0.0, 6.28),
                }
            })
            .collect();
    }

    fn rasterize_dots(text: &str) -> Vec<V2> {
        unsafe {
            let hdc = CreateCompatibleDC(None);
            let font_name: Vec<u16> = "Microsoft YaHei UI\0".encode_utf16().collect();
            let hfont = CreateFontW(
                -120,
                0,
                0,
                0,
                FW_BLACK.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                FONT_OUTPUT_PRECISION(0),
                FONT_CLIP_PRECISION(0),
                FONT_QUALITY(4),
                0,
                PCWSTR(font_name.as_ptr()),
            );
            let old_font = SelectObject(hdc, hfont.into());
            let u16s: Vec<u16> = text.encode_utf16().collect();
            let mut sz = windows::Win32::Foundation::SIZE::default();
            let _ = GetTextExtentPoint32W(hdc, &u16s, &mut sz);
            let w = (sz.cx + 16).max(32);
            let h = (sz.cy + 16).max(32);

            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let mut pts = Vec::new();
            if let Ok(hbmp) = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                let old_bmp = SelectObject(hdc, hbmp.into());
                std::ptr::write_bytes(bits as *mut u8, 0, (w * h * 4) as usize);
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, windows::Win32::Foundation::COLORREF(0x00FF_FFFF));
                let _ = TextOutW(hdc, 8, 8, &u16s);
                let raw = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);

                // Find spacing that gives roughly DRONE_COUNT points
                let mut sp = 6.0f32;
                let sample = |step: f32| -> Vec<V2> {
                    let mut out = Vec::new();
                    let mut y = step * 0.5;
                    let mut row = 0;
                    while y < h as f32 {
                        let mut x = step * 0.5 + if row % 2 == 0 { 0.0 } else { step * 0.5 };
                        while x < w as f32 {
                            let ix = x as usize;
                            let iy = y as usize;
                            if ix < w as usize && iy < h as usize {
                                let idx = (iy * w as usize + ix) * 4;
                                if raw[idx] > 140 || raw[idx + 1] > 140 || raw[idx + 2] > 140 {
                                    out.push(V2::new(x, y));
                                }
                            }
                            x += step;
                        }
                        y += step * 0.866;
                        row += 1;
                    }
                    out
                };
                let mut lo = 2.0f32;
                let mut hi = 36.0f32;
                for _ in 0..16 {
                    sp = (lo + hi) * 0.5;
                    if sample(sp).len() > DRONE_COUNT {
                        lo = sp;
                    } else {
                        hi = sp;
                    }
                }
                let raw_pts = sample(hi.max(sp));
                let cx = w as f32 * 0.5;
                let cy = h as f32 * 0.5;
                let unit = 90.0f32;
                for p in raw_pts.into_iter().take(DRONE_COUNT) {
                    pts.push(V2::new((p.x - cx) / unit, (p.y - cy) / unit));
                }
                SelectObject(hdc, old_bmp);
                let _ = DeleteObject(hbmp.into());
            }
            SelectObject(hdc, old_font);
            let _ = DeleteObject(hfont.into());
            let _ = DeleteDC(hdc);
            pts
        }
    }

    fn assign_shape(&mut self, text: &str, center: V2, height: f32) {
        if self.shown == text {
            return;
        }
        self.shown = text.to_string();
        let pts = self
            .shapes
            .entry(text.to_string())
            .or_insert_with(|| Self::rasterize_dots(text))
            .clone();
        if pts.is_empty() {
            return;
        }
        let mut targets: Vec<V2> = pts.into_iter().map(|q| center + q * height).collect();
        targets.sort_by(|a, b| (a.x + a.y * 0.2).partial_cmp(&(b.x + b.y * 0.2)).unwrap_or(std::cmp::Ordering::Equal));
        let mut order: Vec<usize> = (0..self.drones.len()).collect();
        order.sort_by(|&ia, &ib| {
            let a = self.drones[ia].p;
            let b = self.drones[ib].p;
            (a.x + a.y * 0.2).partial_cmp(&(b.x + b.y * 0.2)).unwrap_or(std::cmp::Ordering::Equal)
        });
        for d in &mut self.drones {
            d.want = 0.0;
        }
        let m = targets.len();
        let n = order.len();
        for (k, t) in targets.into_iter().enumerate() {
            let i = order[(k * n / m.max(1)).min(n - 1)];
            self.drones[i].target = t;
            self.drones[i].want = 1.0;
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        bounds: &RectF,
        stage: (f32, f32, f32),
        manual_mode: bool,
        rng: &mut Rng,
    ) {
        self.clock += dt as f64;
        self.fire_salvo = false;
        if !self.active {
            if self.running || self.armed {
                self.reset();
            }
            return;
        }
        if !self.armed {
            self.armed = true;
            if manual_mode {
                self.rehearse_at = self.clock + 2.5;
            }
        }
        if !self.running && self.rehearse_at > 0.0 && self.clock >= self.rehearse_at {
            self.rehearse_at = -1.0;
            let now = local_now();
            let y = if now.month == 1 && now.day <= 15 {
                now.year
            } else {
                now.year + 1
            };
            self.start(12.0, y, stage.0, stage.1, stage.2, rng);
        }
        // Real midnight trigger on Dec 31 23:59:48
        if !self.running {
            let now = local_now();
            if now.month == 12 && now.day == 31 && now.hour == 23 && now.minute == 59 && now.second >= 48 {
                let lead = (60 - now.second) as f64;
                self.start(lead, now.year + 1, stage.0, stage.1, stage.2, rng);
            }
        }

        if !self.running {
            self.focus = None;
            self.cheer = 0.0;
            return;
        }

        let center = V2::new(bounds.mid_x(), bounds.min_y() + bounds.h * 0.30);
        let height = bounds.h * 0.22;
        let rem = self.zero_at - self.clock;
        self.focus = if self.clock < self.zero_at + 7.0 {
            Some(center)
        } else {
            None
        };

        if rem > 0.0 && rem <= 10.5 {
            let n = rem.ceil().clamp(1.0, 10.0) as i32;
            self.assign_shape(&n.to_string(), center, height);
            self.cheer = 0.0;
        } else if rem <= 0.0 && self.clock < self.zero_at + 10.0 {
            if self.shown != self.year.to_string() {
                self.assign_shape(&self.year.to_string(), center, height * 1.05);
                self.fire_salvo = true;
            }
            self.cheer = 1.0;
        } else if self.clock >= self.zero_at + 10.0 {
            let z = (self.clock - self.zero_at - 10.0) as f32;
            self.cheer = (1.0 - z / 3.0).max(0.0);
            for d in &mut self.drones {
                d.want = 0.0;
                d.target = V2::new(d.p.x, bounds.max_y() + 20.0);
            }
        }

        // Spring-like drone steering
        let t = self.clock as f32;
        for d in &mut self.drones {
            d.on += (d.want - d.on) * (dt * 6.0).min(1.0);
            let k = if d.want > 0.5 { 24.0 } else { 2.0 };
            let damp = if d.want > 0.5 { 6.2 } else { 1.4 };
            let wobble = V2::new((t * 3.1 + d.tw).sin() * 2.0, (t * 2.7 + d.tw * 1.3).cos() * 2.0);
            let force = (d.target + wobble - d.p) * k - d.v * damp;
            d.v += force * dt;
            d.p += d.v * dt;
        }

        if self.clock >= self.end_at {
            self.running = false;
            self.drones.clear();
            self.cheer = 0.0;
            self.focus = None;
        }
    }

    pub fn emit(&self, front: &mut Vec<SpriteGPU>, fade: f32) {
        if !self.running {
            return;
        }
        let struck = self.clock >= self.zero_at;
        let t = self.clock as f32;
        let col = if struck {
            V4::new(1.0, 0.80, 0.28, 1.0)
        } else {
            V4::new(1.0, 0.94, 0.78, 1.0)
        };
        for d in &self.drones {
            let a = d.on * (0.72 + 0.28 * (t * 6.0 + d.tw).sin()) * fade;
            if a < 0.03 {
                continue;
            }
            front.push(sprite(SK::Glow, d.p, 11.0, a * 0.48, 0.0, 0.0, 1.0, col));
            front.push(sprite(SK::Star, d.p, 3.6, a, 0.0, 0.0, 0.0, col));
        }
    }
}
