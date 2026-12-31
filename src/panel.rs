use crate::audio::TRACK_NAMES;
use crate::config::{AppConfig, ThemeMode};
use crate::scenes::SceneID;
use std::collections::HashMap;
use windows::core::{PCWSTR, Result as WinResult};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1SolidColorBrush,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM;
use windows::Win32::Graphics::Gdi::{InvalidateRect, ValidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, GetCursorPos, LoadCursorW, LoadImageW,
    RegisterClassW, SendMessageW, SetWindowPos, ShowWindow, HWND_TOPMOST, ICON_BIG, ICON_SMALL,
    IDC_ARROW, IMAGE_ICON, LR_DEFAULTSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOW, WM_CLOSE,
    WM_DESTROY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_SETICON, WM_SETTINGCHANGE,
    WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

fn scene_thumb_bytes(id: SceneID) -> &'static [u8] {
    match id {
        SceneID::Snow => include_bytes!("../assets/scenes/snow.jpg"),
        SceneID::Countdown => include_bytes!("../assets/scenes/countdown.jpg"),
        SceneID::LunarNewYear => include_bytes!("../assets/scenes/lunarNewYear.jpg"),
        SceneID::Sakura => include_bytes!("../assets/scenes/sakura.jpg"),
        SceneID::Rain => include_bytes!("../assets/scenes/rain.jpg"),
        SceneID::Qixi => include_bytes!("../assets/scenes/qixi.jpg"),
        SceneID::Fireworks => include_bytes!("../assets/scenes/fireworks.jpg"),
        SceneID::MidAutumn => include_bytes!("../assets/scenes/midAutumn.jpg"),
        SceneID::Autumn => include_bytes!("../assets/scenes/autumn.jpg"),
    }
}

#[derive(Clone, Debug)]
pub enum PanelAction {
    None,
    Changed,
    ShakeAll,
    PreviewCountdown,
    Quit,
}

#[derive(Clone, Copy)]
struct Palette {
    bg: D2D1_COLOR_F,
    card: D2D1_COLOR_F,
    card_hover: D2D1_COLOR_F,
    border: D2D1_COLOR_F,
    text: D2D1_COLOR_F,
    sub: D2D1_COLOR_F,
    accent: D2D1_COLOR_F,
    accent_soft: D2D1_COLOR_F,
    track: D2D1_COLOR_F,
    knob: D2D1_COLOR_F,
    badge_bg: D2D1_COLOR_F,
}

fn c(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

impl Palette {
    fn for_theme(dark: bool) -> Self {
        if dark {
            Self {
                bg: c(0.10, 0.11, 0.14, 1.0),
                card: c(0.15, 0.17, 0.21, 1.0),
                card_hover: c(0.20, 0.22, 0.28, 1.0),
                border: c(1.0, 1.0, 1.0, 0.10),
                text: c(0.95, 0.96, 0.98, 1.0),
                sub: c(0.60, 0.65, 0.73, 1.0),
                accent: c(0.32, 0.62, 0.98, 1.0),
                accent_soft: c(0.32, 0.62, 0.98, 0.22),
                track: c(0.26, 0.29, 0.36, 1.0),
                knob: c(0.98, 0.98, 1.0, 1.0),
                badge_bg: c(0.0, 0.0, 0.0, 0.58),
            }
        } else {
            Self {
                bg: c(0.96, 0.97, 0.99, 1.0),
                card: c(1.0, 1.0, 1.0, 1.0),
                card_hover: c(0.92, 0.94, 0.98, 1.0),
                border: c(0.0, 0.0, 0.0, 0.09),
                text: c(0.11, 0.13, 0.18, 1.0),
                sub: c(0.42, 0.46, 0.54, 1.0),
                accent: c(0.16, 0.48, 0.92, 1.0),
                accent_soft: c(0.16, 0.48, 0.92, 0.14),
                track: c(0.84, 0.86, 0.90, 1.0),
                knob: c(1.0, 1.0, 1.0, 1.0),
                badge_bg: c(0.0, 0.0, 0.0, 0.55),
            }
        }
    }
}

#[derive(Clone, Copy)]
struct HitRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    id: HitId,
}

impl HitRect {
    fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HitId {
    Close,
    ToggleEnabled,
    Theme(ThemeMode),
    AutoCalendar,
    Scene(SceneID),
    SliderAmount,
    SliderWind,
    SliderVolume,
    ToggleWindowPile,
    ToggleResidents,
    ToggleLights,
    ToggleMusic,
    ToggleSound,
    PrevTrack,
    NextTrack,
    ShakeAll,
    PreviewCountdown,
    ToggleStartup,
    Quit,
}

pub const PANEL_W: i32 = 380;
pub const PANEL_H: i32 = 736;

fn decode_pma_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let mut raw = img.into_raw();
    for px in raw.chunks_exact_mut(4) {
        let a = px[3] as u32;
        px[0] = ((px[0] as u32 * a) / 255) as u8;
        px[1] = ((px[1] as u32 * a) / 255) as u8;
        px[2] = ((px[2] as u32 * a) / 255) as u8;
    }
    Some((w, h, raw))
}

fn create_d2d_bitmap(rt: &ID2D1HwndRenderTarget, bytes: &[u8]) -> Option<ID2D1Bitmap> {
    let (w, h, raw) = decode_pma_rgba(bytes)?;
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_R8G8B8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    unsafe {
        rt.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(raw.as_ptr() as *const _), w * 4, &props)
            .ok()
    }
}

pub struct SettingsPanel {
    pub hwnd: HWND,
    d2d: ID2D1Factory,
    #[allow(dead_code)]
    dwrite: IDWriteFactory,
    rt: Option<ID2D1HwndRenderTarget>,
    icon_bmp: Option<ID2D1Bitmap>,
    thumb_bmps: HashMap<SceneID, ID2D1Bitmap>,
    fmt_title: IDWriteTextFormat,
    fmt_body: IDWriteTextFormat,
    fmt_small: IDWriteTextFormat,
    fmt_tiny: IDWriteTextFormat,
    fmt_center: IDWriteTextFormat,
    fmt_right: IDWriteTextFormat,
    hits: Vec<HitRect>,
    hover: Option<(f32, f32)>,
    dragging_slider: Option<HitId>,
    dpi: f32,
    pub visible: bool,
}

static mut PANEL_PTR: *mut SettingsPanel = std::ptr::null_mut();

impl SettingsPanel {
    pub fn new() -> WinResult<Self> {
        let d2d: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };

        let make_fmt = |size: f32, weight, align| -> WinResult<IDWriteTextFormat> {
            let font: Vec<u16> = "Microsoft YaHei UI\0".encode_utf16().collect();
            let locale: Vec<u16> = "zh-CN\0".encode_utf16().collect();
            let fmt = unsafe {
                dwrite.CreateTextFormat(
                    PCWSTR(font.as_ptr()),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    PCWSTR(locale.as_ptr()),
                )?
            };
            unsafe {
                let _ = fmt.SetTextAlignment(align);
                let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            }
            Ok(fmt)
        };

        let fmt_title = make_fmt(16.0, DWRITE_FONT_WEIGHT_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)?;
        let fmt_body = make_fmt(12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)?;
        let fmt_small = make_fmt(11.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)?;
        let fmt_tiny = make_fmt(9.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)?;
        let fmt_center = make_fmt(11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER)?;
        let fmt_right = make_fmt(11.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_TRAILING)?;

        let class_name: Vec<u16> = "FirstSnowPanelClass\0".encode_utf16().collect();
        let hinst = unsafe { GetModuleHandleW(None)? };
        let hicon = unsafe {
            LoadImageW(Some(hinst.into()), PCWSTR(1 as *const u16), IMAGE_ICON, 0, 0, LR_DEFAULTSIZE)
                .ok()
                .map(|h| windows::Win32::UI::WindowsAndMessaging::HICON(h.0))
                .unwrap_or_default()
        };

        let wc = WNDCLASSW {
            lpfnWndProc: Some(panel_wndproc),
            hInstance: hinst.into(),
            hIcon: hicon,
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        unsafe { RegisterClassW(&wc); }

        let title: Vec<u16> = "初雪 FirstSnow\0".encode_utf16().collect();
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                PCWSTR(class_name.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_POPUP,
                120,
                120,
                PANEL_W,
                PANEL_H,
                None,
                None,
                Some(hinst.into()),
                None,
            )?
        };

        unsafe {
            if !hicon.0.is_null() {
                let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(hicon.0 as isize)));
                let _ = SendMessageW(hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(hicon.0 as isize)));
            }
            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                std::mem::size_of_val(&corner) as u32,
            );
        }

        let dpi = unsafe {
            let d = GetDpiForWindow(hwnd);
            if d == 0 { 96.0 } else { d as f32 }
        };

        Ok(Self {
            hwnd,
            d2d,
            dwrite,
            rt: None,
            icon_bmp: None,
            thumb_bmps: HashMap::new(),
            fmt_title,
            fmt_body,
            fmt_small,
            fmt_tiny,
            fmt_center,
            fmt_right,
            hits: Vec::new(),
            hover: None,
            dragging_slider: None,
            dpi,
            visible: false,
        })
    }

    pub fn dpi_scale(&self) -> f32 {
        (self.dpi / 96.0).max(1.0)
    }

    fn refresh_dpi(&mut self) {
        let new_dpi = unsafe {
            let d = GetDpiForWindow(self.hwnd);
            if d == 0 { 96.0 } else { d as f32 }
        };
        if (new_dpi - self.dpi).abs() > 0.5 {
            self.dpi = new_dpi;
            self.rt = None;
            self.icon_bmp = None;
            self.thumb_bmps.clear();
        }
    }

    pub fn toggle_near_cursor(&mut self, cfg: &AppConfig) {
        if self.visible {
            self.hide();
        } else {
            self.show_near_cursor(cfg);
        }
    }

    pub fn show_near_cursor(&mut self, cfg: &AppConfig) {
        unsafe {
            self.refresh_dpi();
            let scale = self.dpi_scale();
            let phys_w = (PANEL_W as f32 * scale).round() as i32;
            let phys_h = (PANEL_H as f32 * scale).round() as i32;

            let mut pt = windows::Win32::Foundation::POINT::default();
            let _ = GetCursorPos(&mut pt);
            let sw = windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
                windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN,
            );
            let sh = windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
                windows::Win32::UI::WindowsAndMessaging::SM_CYSCREEN,
            );
            let x = (pt.x - phys_w / 2).clamp(10, (sw - phys_w - 10).max(10));
            let y = (pt.y - phys_h - (16.0 * scale) as i32)
                .clamp(10, (sh - phys_h - (50.0 * scale) as i32).max(10));

            let dark: i32 = if cfg.is_dark() { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const _ as *const _,
                std::mem::size_of::<i32>() as u32,
            );
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, phys_w, phys_h, SWP_SHOWWINDOW);
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            self.rt = None;
            self.icon_bmp = None;
            self.thumb_bmps.clear();
            self.visible = true;
            self.paint(cfg);
        }
    }

    pub fn hide(&mut self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
        self.visible = false;
        self.dragging_slider = None;
    }

    pub fn apply_theme_chrome(&self, cfg: &AppConfig) {
        unsafe {
            let dark: i32 = if cfg.is_dark() { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark as *const _ as *const _,
                std::mem::size_of::<i32>() as u32,
            );
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn on_pointer(&mut self, x: f32, y: f32, msg: u32, cfg: &mut AppConfig) -> PanelAction {
        let scale = self.dpi_scale();
        let x = x / scale;
        let y = y / scale;
        self.hover = Some((x, y));
        if msg == WM_MOUSEMOVE {
            if let Some(sid) = self.dragging_slider {
                self.apply_slider(sid, x, cfg);
                self.paint(cfg);
                return PanelAction::Changed;
            }
            self.paint(cfg);
            return PanelAction::None;
        }
        if msg == WM_LBUTTONUP {
            self.dragging_slider = None;
            return PanelAction::None;
        }
        if msg == WM_LBUTTONDOWN {
            for h in self.hits.clone() {
                if h.contains(x, y) {
                    match h.id {
                        HitId::Close => {
                            self.hide();
                            return PanelAction::None;
                        }
                        HitId::ToggleEnabled => {
                            cfg.enabled = !cfg.enabled;
                            cfg.save();
                            self.paint(cfg);
                            return PanelAction::Changed;
                        }
                        HitId::Theme(m) => {
                            cfg.theme = m;
                            cfg.save();
                            self.apply_theme_chrome(cfg);
                            self.paint(cfg);
                            return PanelAction::Changed;
                        }
                        HitId::AutoCalendar => {
                            cfg.scene_mode = "auto".to_string();
                            cfg.enabled = true;
                            cfg.save();
                            self.paint(cfg);
                            return PanelAction::Changed;
                        }
                        HitId::Scene(id) => {
                            cfg.scene_mode = if id == SceneID::for_today() {
                                "auto".to_string()
                            } else {
                                id.key().to_string()
                            };
                            cfg.enabled = true;
                            cfg.save();
                            self.paint(cfg);
                            return PanelAction::Changed;
                        }
                        HitId::SliderAmount | HitId::SliderWind | HitId::SliderVolume => {
                            self.dragging_slider = Some(h.id);
                            self.apply_slider(h.id, x, cfg);
                            self.paint(cfg);
                            return PanelAction::Changed;
                        }
                        HitId::ToggleWindowPile => {
                            cfg.window_pile = !cfg.window_pile;
                            cfg.save();
                            self.paint(cfg);
                            return PanelAction::Changed;
                        }
                        HitId::ToggleResidents => {
                            cfg.residents = !cfg.residents;
                            cfg.save();
                            self.paint(cfg);
                            return PanelAction::Changed;
                        }
                        HitId::ToggleLights => {
                            cfg.lights = !cfg.lights;
                            cfg.save();
                            self.paint(cfg);
                            return PanelAction::Changed;
                        }
                        HitId::ToggleMusic => {
                            cfg.music = !cfg.music;
                            cfg.save();
                            self.paint(cfg);
                            return PanelAction::Changed;
                        }
                        HitId::ToggleSound => {
                            cfg.sound = !cfg.sound;
                            cfg.save();
                            self.paint(cfg);
                            return PanelAction::Changed;
                        }
                        HitId::PrevTrack => {
                            cfg.track = (cfg.track + 3) % 4;
                            cfg.save();
                            self.paint(cfg);
                            return PanelAction::Changed;
                        }
                        HitId::NextTrack => {
                            cfg.track = (cfg.track + 1) % 4;
                            cfg.save();
                            self.paint(cfg);
                            return PanelAction::Changed;
                        }
                        HitId::ShakeAll => return PanelAction::ShakeAll,
                        HitId::PreviewCountdown => return PanelAction::PreviewCountdown,
                        HitId::ToggleStartup => {
                            cfg.launch_at_login = !cfg.launch_at_login;
                            crate::config::set_launch_at_login(cfg.launch_at_login);
                            cfg.save();
                            self.paint(cfg);
                            return PanelAction::Changed;
                        }
                        HitId::Quit => return PanelAction::Quit,
                    }
                }
            }
        }
        PanelAction::None
    }

    fn apply_slider(&self, id: HitId, px: f32, cfg: &mut AppConfig) {
        let track_x = 84.0;
        let track_w = (PANEL_W as f32 - 16.0 - 66.0) - track_x;
        let t = ((px - track_x) / track_w).clamp(0.0, 1.0);
        match id {
            HitId::SliderAmount => cfg.amount = t,
            HitId::SliderWind => cfg.wind = t * 2.0 - 1.0,
            HitId::SliderVolume => cfg.volume = t,
            _ => {}
        }
        cfg.save();
    }

    fn ensure_rt(&mut self) -> Option<ID2D1HwndRenderTarget> {
        self.refresh_dpi();
        if self.rt.is_none() {
            let mut rc = RECT::default();
            unsafe {
                let _ = GetClientRect(self.hwnd, &mut rc);
            }
            let size = D2D_SIZE_U {
                width: (rc.right - rc.left).max(1) as u32,
                height: (rc.bottom - rc.top).max(1) as u32,
            };
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                dpiX: self.dpi,
                dpiY: self.dpi,
                ..Default::default()
            };
            let hprops = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: self.hwnd,
                pixelSize: size,
                presentOptions: Default::default(),
            };
            if let Ok(rt) = unsafe { self.d2d.CreateHwndRenderTarget(&props, &hprops) } {
                unsafe { rt.SetDpi(self.dpi, self.dpi); }
                self.icon_bmp = create_d2d_bitmap(&rt, ICON_PNG);
                self.thumb_bmps.clear();
                for sid in SceneID::ALL {
                    if let Some(bmp) = create_d2d_bitmap(&rt, scene_thumb_bytes(sid)) {
                        self.thumb_bmps.insert(sid, bmp);
                    }
                }
                self.rt = Some(rt);
            }
        }
        self.rt.clone()
    }

    pub fn paint(&mut self, cfg: &AppConfig) {
        let Some(rt) = self.ensure_rt() else { return; };
        let pal = Palette::for_theme(cfg.is_dark());
        self.hits.clear();

        let brush = |col: D2D1_COLOR_F| -> Option<ID2D1SolidColorBrush> {
            unsafe { rt.CreateSolidColorBrush(&col, None).ok() }
        };
        let draw_text = |text: &str, x: f32, y: f32, w: f32, h: f32, fmt: &IDWriteTextFormat, col: D2D1_COLOR_F| {
            let u16s: Vec<u16> = text.encode_utf16().collect();
            if let Some(b) = brush(col) {
                unsafe {
                    rt.DrawText(
                        &u16s,
                        fmt,
                        &D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h },
                        &b,
                        Default::default(),
                        Default::default(),
                    );
                }
            }
        };
        let fill_round = |x: f32, y: f32, w: f32, h: f32, r: f32, col: D2D1_COLOR_F| {
            if let Some(b) = brush(col) {
                unsafe {
                    rt.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h },
                            radiusX: r,
                            radiusY: r,
                        },
                        &b,
                    );
                }
            }
        };
        let stroke_round = |x: f32, y: f32, w: f32, h: f32, r: f32, stroke: f32, col: D2D1_COLOR_F| {
            if let Some(b) = brush(col) {
                unsafe {
                    rt.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h },
                            radiusX: r,
                            radiusY: r,
                        },
                        &b,
                        stroke,
                        None,
                    );
                }
            }
        };
        let draw_toggle = |x: f32, y: f32, on: bool| {
            fill_round(x, y, 38.0, 20.0, 10.0, if on { pal.accent } else { pal.track });
            let kx = if on { x + 21.0 } else { x + 3.0 };
            fill_round(kx, y + 3.0, 14.0, 14.0, 7.0, pal.knob);
        };
        let is_hover = |x: f32, y: f32, w: f32, h: f32| -> bool {
            self.hover.map(|(hx, hy)| hx >= x && hx <= x + w && hy >= y && hy <= y + h).unwrap_or(false)
        };

        unsafe {
            rt.BeginDraw();
            rt.Clear(Some(&pal.bg));
        }

        let pad = 16.0;
        let cw = PANEL_W as f32 - pad * 2.0;
        let active_scene = cfg.target_scene();
        let today = SceneID::for_today();

        // Header with original icon.png
        if let Some(ref icon) = self.icon_bmp {
            unsafe {
                rt.DrawBitmap(
                    icon,
                    Some(&D2D_RECT_F { left: pad, top: 11.0, right: pad + 26.0, bottom: 37.0 }),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
        }
        draw_text("初雪 FirstSnow", pad + 34.0, 10.0, 155.0, 28.0, &self.fmt_title, pal.text);
        draw_text(
            if cfg.enabled { "运行中" } else { "已暂停" },
            pad + 170.0,
            11.0,
            56.0,
            26.0,
            &self.fmt_small,
            if cfg.enabled { pal.accent } else { pal.sub },
        );
        draw_toggle(PANEL_W as f32 - pad - 70.0, 14.0, cfg.enabled);
        self.hits.push(HitRect { x: PANEL_W as f32 - pad - 74.0, y: 10.0, w: 44.0, h: 28.0, id: HitId::ToggleEnabled });

        let close_x = PANEL_W as f32 - pad - 24.0;
        fill_round(close_x, 12.0, 24.0, 24.0, 12.0, if is_hover(close_x, 12.0, 24.0, 24.0) { pal.card_hover } else { pal.card });
        draw_text("×", close_x, 11.0, 24.0, 24.0, &self.fmt_center, pal.sub);
        self.hits.push(HitRect { x: close_x, y: 10.0, w: 26.0, h: 26.0, id: HitId::Close });

        // Theme selector
        let mut y = 44.0;
        draw_text("外观", pad, y, 42.0, 24.0, &self.fmt_body, pal.sub);
        let seg_x = pad + 44.0;
        let seg_w = cw - 44.0;
        fill_round(seg_x, y, seg_w, 24.0, 8.0, pal.card);
        stroke_round(seg_x, y, seg_w, 24.0, 8.0, 1.0, pal.border);
        let modes = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];
        let bw = seg_w / 3.0;
        for (i, m) in modes.iter().enumerate() {
            let bx = seg_x + i as f32 * bw;
            if cfg.theme == *m {
                fill_round(bx + 2.0, y + 2.0, bw - 4.0, 20.0, 6.0, pal.accent_soft);
            }
            draw_text(m.label(), bx, y, bw, 24.0, &self.fmt_center, if cfg.theme == *m { pal.accent } else { pal.text });
            self.hits.push(HitRect { x: bx, y, w: bw, h: 24.0, id: HitId::Theme(*m) });
        }

        // Scene header + follow calendar
        y += 30.0;
        draw_text("九大场景", pad, y, 100.0, 20.0, &self.fmt_body, pal.text);
        let auto_on = cfg.scene_mode == "auto";
        let ax = PANEL_W as f32 - pad - 82.0;
        fill_round(ax, y, 82.0, 20.0, 10.0, if auto_on { pal.accent_soft } else { pal.card });
        stroke_round(ax, y, 82.0, 20.0, 10.0, 1.0, if auto_on { pal.accent } else { pal.border });
        draw_text("跟随日历", ax, y, 82.0, 20.0, &self.fmt_center, if auto_on { pal.accent } else { pal.sub });
        self.hits.push(HitRect { x: ax, y, w: 82.0, h: 20.0, id: HitId::AutoCalendar });

        // 3x3 Real Thumbnail Scene Cards (16:10 aspect ratio matching original!)
        y += 24.0;
        let gap = 8.0;
        let card_w = (cw - gap * 2.0) / 3.0;
        let thumb_h = 65.0; // Clean compact 16:10-style preview card
        let cell_h = thumb_h + 18.0;
        for (i, sid) in SceneID::ALL.iter().enumerate() {
            let col = (i % 3) as f32;
            let row = (i / 3) as f32;
            let cx = pad + col * (card_w + gap);
            let cy = y + row * (cell_h + 5.0);
            let selected = active_scene == *sid;
            let hovered = is_hover(cx, cy, card_w, cell_h);

            // Outer ring for selected/hover
            if selected {
                fill_round(cx - 2.0, cy - 2.0, card_w + 4.0, thumb_h + 4.0, 8.0, pal.accent_soft);
                stroke_round(cx - 2.0, cy - 2.0, card_w + 4.0, thumb_h + 4.0, 8.0, 1.8, pal.accent);
            } else if hovered {
                stroke_round(cx - 1.5, cy - 1.5, card_w + 3.0, thumb_h + 3.0, 7.5, 1.2, pal.border);
            }

            if let Some(bmp) = self.thumb_bmps.get(sid) {
                unsafe {
                    rt.DrawBitmap(
                        bmp,
                        Some(&D2D_RECT_F { left: cx, top: cy, right: cx + card_w, bottom: cy + thumb_h }),
                        1.0,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    );
                }
            } else {
                fill_round(cx, cy, card_w, thumb_h, 6.0, pal.card);
            }
            if *sid == today {
                fill_round(cx + 4.0, cy + 4.0, 30.0, 15.0, 4.0, pal.badge_bg);
                draw_text("今日", cx + 4.0, cy + 4.0, 30.0, 15.0, &self.fmt_tiny, c(1.0, 1.0, 1.0, 0.96));
            }
            draw_text(
                sid.name(),
                cx,
                cy + thumb_h + 1.0,
                card_w,
                17.0,
                &self.fmt_center,
                if selected { pal.accent } else { pal.text },
            );
            self.hits.push(HitRect { x: cx, y: cy, w: card_w, h: cell_h, id: HitId::Scene(*sid) });
        }

        // Current scene info & Alt guide card
        y += cell_h * 3.0 + 10.0 + 6.0;
        fill_round(pad, y, cw, 52.0, 10.0, pal.card);
        stroke_round(pad, y, cw, 52.0, 10.0, 1.0, pal.border);
        draw_text(active_scene.name(), pad + 12.0, y + 5.0, 90.0, 19.0, &self.fmt_body, pal.text);
        draw_text(active_scene.season_hint(), pad + 88.0, y + 5.0, cw - 100.0, 19.0, &self.fmt_small, pal.sub);
        draw_text(active_scene.coach_hint(), pad + 12.0, y + 25.0, cw - 24.0, 23.0, &self.fmt_small, pal.text);

        // Sliders card
        y += 59.0;
        fill_round(pad, y, cw, 82.0, 10.0, pal.card);
        stroke_round(pad, y, cw, 82.0, 10.0, 1.0, pal.border);

        let track_x = 84.0;
        let track_w = (PANEL_W as f32 - pad - 66.0) - track_x;
        let draw_slider = |ry: f32, label: &str, val_label: &str, norm: f32, center_mark: bool, id: HitId, hits: &mut Vec<HitRect>| {
            draw_text(label, pad + 12.0, ry, 54.0, 24.0, &self.fmt_body, pal.text);
            fill_round(track_x, ry + 9.5, track_w, 5.0, 2.5, pal.track);
            if center_mark {
                let cx = track_x + track_w * 0.5;
                fill_round(cx - 0.75, ry + 6.0, 1.5, 12.0, 0.75, pal.sub);
            }
            fill_round(track_x, ry + 9.5, (track_w * norm).max(5.0), 5.0, 2.5, pal.accent);
            let kx = track_x + track_w * norm - 7.0;
            fill_round(kx, ry + 5.0, 14.0, 14.0, 7.0, pal.accent);
            fill_round(kx + 2.5, ry + 7.5, 9.0, 9.0, 4.5, pal.knob);
            draw_text(val_label, PANEL_W as f32 - pad - 62.0, ry, 52.0, 24.0, &self.fmt_right, pal.sub);
            hits.push(HitRect { x: track_x - 8.0, y: ry, w: track_w + 16.0, h: 24.0, id });
        };
        draw_slider(y + 5.0, active_scene.fall().amount_name().unwrap_or("密度"), cfg.amount_label(), cfg.amount, false, HitId::SliderAmount, &mut self.hits);
        draw_slider(y + 29.0, "风力", &cfg.wind_label(), (cfg.wind + 1.0) * 0.5, true, HitId::SliderWind, &mut self.hits);
        draw_slider(y + 53.0, "音量", &format!("{}%", (cfg.volume * 100.0).round() as i32), cfg.volume, false, HitId::SliderVolume, &mut self.hits);

        // Switches card
        y += 89.0;
        fill_round(pad, y, cw, 124.0, 10.0, pal.card);
        stroke_round(pad, y, cw, 124.0, 10.0, 1.0, pal.border);

        let mut row_y = y + 4.0;
        let rows: [(&str, bool, HitId); 5] = [
            (active_scene.fall().pile_name(), cfg.window_pile, HitId::ToggleWindowPile),
            (active_scene.residents_name(), cfg.residents, HitId::ToggleResidents),
            ("冬季彩灯串", cfg.lights, HitId::ToggleLights),
            ("八音盒圣诞曲", cfg.music, HitId::ToggleMusic),
            ("烟花与鞭炮音效", cfg.sound, HitId::ToggleSound),
        ];
        for (label, on, id) in rows {
            draw_text(label, pad + 12.0, row_y, 200.0, 23.0, &self.fmt_body, pal.text);
            draw_toggle(PANEL_W as f32 - pad - 50.0, row_y + 1.5, on);
            self.hits.push(HitRect { x: pad + 12.0, y: row_y, w: cw - 24.0, h: 23.0, id });
            row_y += 23.0;
        }

        // Music track selector bar
        y += 131.0;
        fill_round(pad, y, cw, 26.0, 8.0, pal.card);
        stroke_round(pad, y, cw, 26.0, 8.0, 1.0, pal.border);
        draw_text("‹", pad + 6.0, y, 26.0, 26.0, &self.fmt_center, pal.sub);
        self.hits.push(HitRect { x: pad + 4.0, y, w: 30.0, h: 26.0, id: HitId::PrevTrack });
        draw_text(
            &format!("曲目：{}", TRACK_NAMES[cfg.track % 4]),
            pad + 34.0,
            y,
            cw - 68.0,
            26.0,
            &self.fmt_center,
            pal.text,
        );
        draw_text("›", PANEL_W as f32 - pad - 32.0, y, 26.0, 26.0, &self.fmt_center, pal.sub);
        self.hits.push(HitRect { x: PANEL_W as f32 - pad - 34.0, y, w: 30.0, h: 26.0, id: HitId::NextTrack });

        // Action buttons
        y += 33.0;
        let btn_w = (cw - gap * 2.0) / 3.0;
        let btns = [
            ("抖落积雪", HitId::ShakeAll),
            ("再倒数一次", HitId::PreviewCountdown),
            (if cfg.launch_at_login { "自启：开" } else { "自启：关" }, HitId::ToggleStartup),
        ];
        for (i, (label, id)) in btns.iter().enumerate() {
            let bx = pad + i as f32 * (btn_w + gap);
            fill_round(bx, y, btn_w, 27.0, 8.0, if is_hover(bx, y, btn_w, 27.0) { pal.card_hover } else { pal.card });
            stroke_round(bx, y, btn_w, 27.0, 8.0, 1.0, pal.border);
            draw_text(label, bx, y, btn_w, 27.0, &self.fmt_center, pal.text);
            self.hits.push(HitRect { x: bx, y, w: btn_w, h: 27.0, id: *id });
        }

        // Footer
        y += 33.0;
        draw_text("按住 Alt 互动 · Ctrl+Alt+Shift+S 暂停/继续", pad, y, cw - 52.0, 20.0, &self.fmt_small, pal.sub);
        let qx = PANEL_W as f32 - pad - 44.0;
        draw_text("退出", qx, y, 44.0, 20.0, &self.fmt_right, c(0.92, 0.34, 0.34, 1.0));
        self.hits.push(HitRect { x: qx, y, w: 44.0, h: 20.0, id: HitId::Quit });

        unsafe {
            let _ = rt.EndDraw(None, None);
        }
    }
}

pub fn register_panel_ptr(ptr: *mut SettingsPanel) {
    unsafe {
        PANEL_PTR = ptr;
    }
}

unsafe extern "system" fn panel_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            if !PANEL_PTR.is_null() {
                crate::request_panel_paint();
            }
            let _ = ValidateRect(Some(hwnd), None);
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            crate::handle_panel_mouse(x, y, msg);
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            crate::handle_system_theme_change();
            LRESULT(0)
        }
        WM_CLOSE => {
            if !PANEL_PTR.is_null() {
                (*PANEL_PTR).hide();
            }
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
