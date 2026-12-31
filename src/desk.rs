use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{
    SHAppBarMessage, SHQueryUserNotificationState, ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP,
    ABM_GETSTATE, ABM_GETTASKBARPOS, ABS_AUTOHIDE, APPBARDATA, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetClassNameW, GetWindowLongW, GetWindowRect, GetWindowTextLengthW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, GWL_EXSTYLE, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn min_x(&self) -> f32 {
        self.x
    }
    pub fn min_y(&self) -> f32 {
        self.y
    }
    pub fn max_x(&self) -> f32 {
        self.x + self.w
    }
    pub fn max_y(&self) -> f32 {
        self.y + self.h
    }
    pub fn mid_x(&self) -> f32 {
        self.x + self.w * 0.5
    }
    #[allow(dead_code)]
    pub fn mid_y(&self) -> f32 {
        self.y + self.h * 0.5
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
    pub fn from_rect(r: RECT) -> Self {
        Self {
            x: r.left as f32,
            y: r.top as f32,
            w: (r.right - r.left) as f32,
            h: (r.bottom - r.top) as f32,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ScreenInfo {
    /// Physical pixels rect
    pub phys_rect: RectF,
    /// Logical DIPs rect (scaled by primary DPI)
    pub rect: RectF,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct WinInfo {
    pub id: u32,
    /// Logical DIPs rect
    pub rect: RectF,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskbarEdge {
    Left,
    Top,
    Right,
    Bottom,
}

pub struct Desk {
    pub screens: Vec<ScreenInfo>,
    /// Fixed (non-autohide) taskbar in logical DIPs; None when auto-hidden or side taskbar
    pub taskbar: Option<RectF>,
    /// Auto-hidden taskbar edge (used to inset overlay by 2px so mouse wakes the taskbar)
    pub autohide_edge: Option<TaskbarEdge>,
    /// Visible top-level windows in logical DIPs (front to back)
    pub windows: Vec<WinInfo>,
    pub own_pid: u32,
    pub scale: f32,
    last_taskbar_poll: f64,
}

impl Desk {
    pub fn new() -> Self {
        let mut d = Self {
            screens: Vec::new(),
            taskbar: None,
            autohide_edge: None,
            windows: Vec::new(),
            own_pid: std::process::id(),
            scale: 1.0,
            last_taskbar_poll: -10.0,
        };
        d.refresh_screens();
        d.poll_taskbar(0.0);
        d
    }

    pub fn refresh_screens(&mut self) {
        let mut raw: Vec<(RectF, f32)> = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(
                None,
                None,
                Some(enum_monitor_proc),
                LPARAM(&mut raw as *mut Vec<(RectF, f32)> as isize),
            );
        }
        if raw.is_empty() {
            raw.push((RectF::new(0.0, 0.0, 1920.0, 1080.0), 1.0));
        }
        // Choose primary monitor (containing 0,0) scale as the unified world DIP scale
        let primary_scale = raw
            .iter()
            .find(|(r, _)| r.x.abs() < 1.0 && r.y.abs() < 1.0)
            .or_else(|| raw.first())
            .map(|(_, s)| *s)
            .unwrap_or(1.0)
            .max(1.0);
        self.scale = primary_scale;
        let inv = 1.0 / primary_scale;
        self.screens = raw
            .into_iter()
            .map(|(pr, s)| ScreenInfo {
                phys_rect: pr,
                rect: RectF::new(pr.x * inv, pr.y * inv, pr.w * inv, pr.h * inv),
                scale: s,
            })
            .collect();
    }

    pub fn primary_scale(&self) -> f32 {
        self.scale
    }

    /// Physical virtual desktop bounds (all monitors).
    pub fn phys_virtual_bounds(&self) -> (i32, i32, i32, i32) {
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for s in &self.screens {
            min_x = min_x.min(s.phys_rect.min_x());
            min_y = min_y.min(s.phys_rect.min_y());
            max_x = max_x.max(s.phys_rect.max_x());
            max_y = max_y.max(s.phys_rect.max_y());
        }
        (
            min_x.round() as i32,
            min_y.round() as i32,
            (max_x - min_x).round().max(100.0) as i32,
            (max_y - min_y).round().max(100.0) as i32,
        )
    }

    /// Overlay physical window rectangle: leaves a 2px strip uncovered along the auto-hidden taskbar edge
    /// so Windows Shell_TrayWnd wakes immediately when the user moves the mouse to the edge.
    pub fn overlay_phys_rect(&self) -> (i32, i32, i32, i32) {
        let (mut x, mut y, mut w, mut h) = self.phys_virtual_bounds();
        const STRIP: i32 = 2;
        if let Some(edge) = self.autohide_edge {
            match edge {
                TaskbarEdge::Bottom => h = (h - STRIP).max(100),
                TaskbarEdge::Top => {
                    y += STRIP;
                    h = (h - STRIP).max(100);
                }
                TaskbarEdge::Left => {
                    x += STRIP;
                    w = (w - STRIP).max(100);
                }
                TaskbarEdge::Right => w = (w - STRIP).max(100),
            }
        }
        (x, y, w, h)
    }

    /// Logical DIPs bounds matching the overlay window rect.
    pub fn overlay_logical_bounds(&self) -> RectF {
        let (x, y, w, h) = self.overlay_phys_rect();
        let inv = 1.0 / self.scale;
        RectF::new(x as f32 * inv, y as f32 * inv, w as f32 * inv, h as f32 * inv)
    }

    /// Logical DIPs virtual bounds across all screens.
    pub fn virtual_bounds(&self) -> RectF {
        let (x, y, w, h) = self.phys_virtual_bounds();
        let inv = 1.0 / self.scale;
        RectF::new(x as f32 * inv, y as f32 * inv, w as f32 * inv, h as f32 * inv)
    }

    /// Returns true if taskbar visibility/rect or auto-hide edge changed.
    pub fn poll_taskbar(&mut self, now: f64) -> bool {
        if now - self.last_taskbar_poll < 0.8 {
            return false;
        }
        self.last_taskbar_poll = now;
        let old_tb = self.taskbar;
        let old_edge = self.autohide_edge;
        let (tb_phys, edge) = query_taskbar();
        let inv = 1.0 / self.scale;
        self.autohide_edge = edge;
        self.taskbar = tb_phys.map(|r| RectF::new(r.x * inv, r.y * inv, r.w * inv, r.h * inv));
        old_tb != self.taskbar || old_edge != self.autohide_edge
    }

    pub fn poll_windows(&mut self) {
        let mut ctx = EnumWinCtx {
            own_pid: self.own_pid,
            inv_scale: 1.0 / self.scale,
            out: Vec::with_capacity(64),
        };
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::EnumWindows(
                Some(enum_window_proc),
                LPARAM(&mut ctx as *mut EnumWinCtx as isize),
            );
        }
        self.windows = ctx.out;
    }

    pub fn is_foreground_fullscreen(&self) -> bool {
        // Only pause for exclusive D3D fullscreen apps/games.
        // Comparing window rect to monitor rect false-positives on maximized windows when taskbar is auto-hidden.
        unsafe {
            matches!(SHQueryUserNotificationState(), Ok(QUNS_RUNNING_D3D_FULL_SCREEN))
        }
    }
}

fn query_taskbar() -> (Option<RectF>, Option<TaskbarEdge>) {
    unsafe {
        let mut abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            ..Default::default()
        };
        let state = SHAppBarMessage(ABM_GETSTATE, &mut abd);
        let is_autohide = (state & ABS_AUTOHIDE as usize) != 0;

        let class_name: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
        let tray = FindWindowW(windows::core::PCWSTR(class_name.as_ptr()), None).ok();
        if let Some(t) = tray {
            abd.hWnd = t;
        }
        let has_pos = SHAppBarMessage(ABM_GETTASKBARPOS, &mut abd) != 0;
        let edge = if has_pos {
            match abd.uEdge {
                ABE_LEFT => Some(TaskbarEdge::Left),
                ABE_TOP => Some(TaskbarEdge::Top),
                ABE_RIGHT => Some(TaskbarEdge::Right),
                ABE_BOTTOM => Some(TaskbarEdge::Bottom),
                _ => Some(TaskbarEdge::Bottom),
            }
        } else {
            Some(TaskbarEdge::Bottom)
        };

        if is_autohide {
            return (None, edge);
        }

        let Some(t) = tray else {
            return (None, None);
        };
        if !IsWindowVisible(t).as_bool() {
            return (None, None);
        }
        if has_pos {
            let r = RectF::from_rect(abd.rc);
            if r.w > r.h && r.w > 100.0 && r.h > 10.0 {
                return (Some(r), None);
            }
        }
        let mut rect = RECT::default();
        if GetWindowRect(t, &mut rect).is_ok() {
            let r = RectF::from_rect(rect);
            if r.w > r.h && r.w > 100.0 && r.h > 10.0 {
                return (Some(r), None);
            }
        }
    }
    (None, None)
}

unsafe extern "system" fn enum_monitor_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rc: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<(RectF, f32)>);
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(hmon, &mut mi).as_bool() {
        let mut dx = 96u32;
        let mut dy = 96u32;
        let _ = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let scale = (dx as f32 / 96.0).max(1.0);
        out.push((RectF::from_rect(mi.rcMonitor), scale));
    }
    BOOL(1)
}

struct EnumWinCtx {
    own_pid: u32,
    inv_scale: f32,
    out: Vec<WinInfo>,
}

unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumWinCtx);
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == ctx.own_pid {
        return BOOL(1);
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if (ex & WS_EX_TOOLWINDOW.0) != 0 {
        return BOOL(1);
    }
    // Skip third-party click-through transparent overlays so they do not occlude snow or sky.
    if (ex & WS_EX_LAYERED.0) != 0 && (ex & WS_EX_TRANSPARENT.0) != 0 {
        return BOOL(1);
    }
    let mut cloaked = 0u32;
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut _,
        std::mem::size_of::<u32>() as u32,
    )
    .is_ok()
        && cloaked != 0
    {
        return BOOL(1);
    }
    let mut cls = [0u16; 64];
    let len = GetClassNameW(hwnd, &mut cls);
    let cls_name = if len > 0 {
        String::from_utf16_lossy(&cls[..len as usize])
    } else {
        String::new()
    };
    if matches!(
        cls_name.as_str(),
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Windows.UI.Core.CoreWindow"
            | "Windows.UI.Input.InputSite.WindowClass"
            | "Shell_InputSwitchTopLevelWindow"
            | "ForegroundStaging"
            | "PopupHost"
            | "ApplicationManager_ImmersiveShellWindow"
            | "IME"
            | "MSCTFIME UI"
    ) {
        return BOOL(1);
    }
    let mut r = RECT::default();
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        &mut r as *mut RECT as *mut _,
        std::mem::size_of::<RECT>() as u32,
    )
    .is_err()
    {
        if GetWindowRect(hwnd, &mut r).is_err() {
            return BOOL(1);
        }
    }
    let inv = ctx.inv_scale;
    let rf = RectF::new(
        r.left as f32 * inv,
        r.top as f32 * inv,
        (r.right - r.left) as f32 * inv,
        (r.bottom - r.top) as f32 * inv,
    );
    if rf.w < 120.0 || rf.h < 60.0 {
        return BOOL(1);
    }
    if cls_name == "ApplicationFrameWindow" && GetWindowTextLengthW(hwnd) == 0 {
        let phys_w = (r.right - r.left) as f32;
        let phys_h = (r.bottom - r.top) as f32;
        let sm_w = windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
            windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN,
        ) as f32;
        let sm_h = windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(
            windows::Win32::UI::WindowsAndMessaging::SM_CYSCREEN,
        ) as f32;
        if (phys_w - sm_w).abs() <= 4.0 && (phys_h - sm_h).abs() <= 4.0 {
            return BOOL(1);
        }
    }
    ctx.out.push(WinInfo {
        id: hwnd.0 as usize as u32,
        rect: rf,
    });
    BOOL(1)
}
