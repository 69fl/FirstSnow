#![windows_subsystem = "windows"]

mod audio;
mod coach;
mod config;
mod countdown;
mod desk;
mod fireworks;
mod gpu_types;
mod panel;
mod renderer;
mod rng;
mod scenes;
mod world;

use audio::AudioEngine;
use coach::Coach;
use config::AppConfig;
use panel::{PanelAction, SettingsPanel};
use renderer::{FrameData, Renderer};
use rng::V2;
use scenes::SceneID;
use std::time::Instant;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_SHIFT, VK_MENU,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    FindWindowW, GetCursorPos, GetWindowLongW, LoadImageW, PeekMessageW, PostMessageW,
    PostQuitMessage, RegisterClassW, SetForegroundWindow, SetWindowLongW, SetWindowPos, ShowWindow,
    TrackPopupMenu, TranslateMessage, GWL_EXSTYLE, HICON, HTTRANSPARENT, IMAGE_ICON,
    LR_DEFAULTSIZE, MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, PM_REMOVE,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_SHOW,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, WM_APP, WM_DISPLAYCHANGE, WM_HOTKEY,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_NCHITTEST, WM_QUIT, WM_RBUTTONUP, WM_SETTINGCHANGE, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

const WM_TRAY: u32 = WM_APP + 1;
const WM_SHOW_PANEL: u32 = WM_APP + 2;
const HOTKEY_TOGGLE: i32 = 1;

struct AppState {
    cfg: AppConfig,
    world: world::World,
    coach: Coach,
    renderer: Renderer,
    panel: SettingsPanel,
    audio: AudioEngine,
    overlay_hwnd: HWND,
    mouse_captured: bool,
    last_overlay_rect: (i32, i32, i32, i32),
    quit: bool,
}

static mut APP: *mut AppState = std::ptr::null_mut();

pub fn request_panel_paint() {
    unsafe {
        if !APP.is_null() {
            let app = &mut *APP;
            app.panel.paint(&app.cfg);
        }
    }
}

pub fn handle_panel_mouse(x: f32, y: f32, msg: u32) {
    unsafe {
        if !APP.is_null() {
            let app = &mut *APP;
            let action = app.panel.on_pointer(x, y, msg, &mut app.cfg);
            match action {
                PanelAction::Changed => sync_audio(app),
                PanelAction::ShakeAll => app.world.trigger_shake_all(),
                PanelAction::PreviewCountdown => {
                    app.cfg.scene_mode = SceneID::Countdown.key().to_string();
                    app.cfg.enabled = true;
                    app.cfg.save();
                    app.world.trigger_countdown_preview();
                    app.panel.paint(&app.cfg);
                    sync_audio(app);
                }
                PanelAction::Quit => app.quit = true,
                PanelAction::None => {}
            }
        }
    }
}

pub fn handle_system_theme_change() {
    unsafe {
        if !APP.is_null() {
            let app = &mut *APP;
            app.panel.apply_theme_chrome(&app.cfg);
            if app.panel.visible {
                app.panel.paint(&app.cfg);
            }
        }
    }
}

fn sync_audio(app: &AppState) {
    let scene = app.cfg.target_scene();
    app.audio.set_music(
        app.cfg.enabled && app.cfg.music && scene.has_carols(),
        app.cfg.track,
        app.cfg.volume,
    );
    app.audio.set_sfx(
        app.cfg.enabled && app.cfg.sound && scene.has_firework_sfx(),
        app.cfg.volume,
    );
}

fn sync_overlay_rect(app: &mut AppState) {
    let rect = app.world.desk.overlay_phys_rect();
    if rect != app.last_overlay_rect {
        app.last_overlay_rect = rect;
        unsafe {
            let _ = SetWindowPos(
                app.overlay_hwnd,
                None,
                rect.0,
                rect.1,
                rect.2,
                rect.3,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
        app.renderer.resize(rect.2.max(16) as u32, rect.3.max(16) as u32);
    }
}

fn is_on_battery() -> bool {
    let mut sps = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut sps) }.is_ok() {
        return sps.ACLineStatus == 0;
    }
    false
}

fn show_tray_menu(app: &mut AppState) {
    unsafe {
        let menu = match CreatePopupMenu() {
            Ok(m) => m,
            Err(_) => return,
        };
        let add_item = |id: usize, text: &str, checked: bool| {
            let u16s: Vec<u16> = format!("{text}\0").encode_utf16().collect();
            let flags = MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(menu, flags, id, PCWSTR(u16s.as_ptr()));
        };

        add_item(1, "打开控制面板...", app.panel.visible);
        add_item(2, if app.cfg.enabled { "暂停初雪" } else { "恢复初雪" }, false);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

        add_item(10, "跟随日历自动换季", app.cfg.scene_mode == "auto");
        for (i, sid) in SceneID::ALL.iter().enumerate() {
            add_item(100 + i, sid.name(), app.cfg.target_scene() == *sid);
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        add_item(3, "抖落窗口积雪", false);
        add_item(4, "再倒数一次", false);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        add_item(99, "退出 FirstSnow", false);

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(app.overlay_hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            Some(0),
            app.overlay_hwnd,
            None,
        );
        let _ = DestroyMenu(menu);

        match cmd.0 {
            1 => app.panel.toggle_near_cursor(&app.cfg),
            2 => {
                app.cfg.enabled = !app.cfg.enabled;
                app.cfg.save();
                sync_audio(app);
            }
            3 => app.world.trigger_shake_all(),
            4 => {
                app.cfg.scene_mode = SceneID::Countdown.key().to_string();
                app.cfg.enabled = true;
                app.cfg.save();
                app.world.trigger_countdown_preview();
                sync_audio(app);
            }
            10 => {
                app.cfg.scene_mode = "auto".to_string();
                app.cfg.enabled = true;
                app.cfg.save();
                sync_audio(app);
            }
            99 => app.quit = true,
            id if (100..109).contains(&id) => {
                let sid = SceneID::ALL[(id - 100) as usize];
                app.cfg.scene_mode = if sid == SceneID::for_today() {
                    "auto".to_string()
                } else {
                    sid.key().to_string()
                };
                app.cfg.enabled = true;
                app.cfg.save();
                sync_audio(app);
            }
            _ => {}
        }
        if app.panel.visible {
            app.panel.paint(&app.cfg);
        }
    }
}

unsafe extern "system" fn overlay_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY => {
            if !APP.is_null() {
                let app = &mut *APP;
                let ev = (lparam.0 & 0xFFFF) as u32;
                if ev == WM_LBUTTONUP {
                    app.panel.toggle_near_cursor(&app.cfg);
                } else if ev == WM_RBUTTONUP {
                    show_tray_menu(app);
                }
            }
            LRESULT(0)
        }
        WM_SHOW_PANEL => {
            if !APP.is_null() {
                let app = &mut *APP;
                app.panel.show_near_cursor(&app.cfg);
                let _ = SetForegroundWindow(app.panel.hwnd);
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            if wparam.0 as i32 == HOTKEY_TOGGLE && !APP.is_null() {
                let app = &mut *APP;
                app.cfg.enabled = !app.cfg.enabled;
                app.cfg.save();
                sync_audio(app);
                if app.panel.visible {
                    app.panel.paint(&app.cfg);
                }
            }
            LRESULT(0)
        }
        WM_NCHITTEST => {
            if !APP.is_null() {
                let app = &*APP;
                if !app.mouse_captured {
                    return LRESULT(HTTRANSPARENT as isize);
                }
            } else {
                return LRESULT(HTTRANSPARENT as isize);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            if !APP.is_null() {
                (*APP).world.on_mouse_down();
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if !APP.is_null() {
                (*APP).world.on_mouse_up();
            }
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            if !APP.is_null() {
                let app = &mut *APP;
                app.world.desk.refresh_screens();
                sync_overlay_rect(app);
            }
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            handle_system_theme_change();
            if !APP.is_null() {
                let app = &mut *APP;
                app.world.desk.poll_taskbar(app.world.time + 10.0);
                sync_overlay_rect(app);
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    unsafe {
        // Single instance guard (native Win32 named mutex)
        #[link(name = "kernel32")]
        extern "system" {
            fn CreateMutexW(
                lp_mutex_attributes: *const std::ffi::c_void,
                b_initial_owner: i32,
                lp_name: *const u16,
            ) -> *mut std::ffi::c_void;
        }
        let mutex_name: Vec<u16> = "Global\\FirstSnowWindowsSingleton\0".encode_utf16().collect();
        let _mutex = CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr());
        let class_name: Vec<u16> = "FirstSnowOverlayClass\0".encode_utf16().collect();
        if windows::Win32::Foundation::GetLastError()
            == windows::Win32::Foundation::ERROR_ALREADY_EXISTS
        {
            if let Ok(existing) = FindWindowW(PCWSTR(class_name.as_ptr()), None) {
                if !existing.0.is_null() {
                    let _ = PostMessageW(Some(existing), WM_SHOW_PANEL, WPARAM(0), LPARAM(0));
                }
            }
            return;
        }

        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let hinst = GetModuleHandleW(None).unwrap();
        let tray_icon = LoadImageW(
            Some(hinst.into()),
            PCWSTR(1 as *const u16),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE,
        )
        .ok()
        .map(|h| HICON(h.0))
        .unwrap_or_default();

        let wc = WNDCLASSW {
            lpfnWndProc: Some(overlay_wndproc),
            hInstance: hinst.into(),
            hIcon: tray_icon,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let cfg = AppConfig::load();
        let world = world::World::new(cfg.target_scene());
        let ov_rect = world.desk.overlay_phys_rect();

        let title: Vec<u16> = "FirstSnow\0".encode_utf16().collect();
        // DirectComposition + WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP:
        // Hardware premultiplied alpha + 100% OS-level click-through without SetLayeredWindowAttributes!
        let overlay_hwnd = CreateWindowExW(
            WS_EX_TOPMOST
                | WS_EX_TOOLWINDOW
                | WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_NOACTIVATE
                | WS_EX_NOREDIRECTIONBITMAP,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            ov_rect.0,
            ov_rect.1,
            ov_rect.2,
            ov_rect.3,
            None,
            None,
            Some(hinst.into()),
            None,
        )
        .expect("Failed to create overlay window");
        let _ = ShowWindow(overlay_hwnd, SW_SHOW);

        // Register tray icon immediately after overlay window creation so it appears instantly.
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: overlay_hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: tray_icon,
            ..Default::default()
        };
        let tip: Vec<u16> = "初雪 FirstSnow - 点击打开控制面板\0".encode_utf16().collect();
        let copy_len = tip.len().min(nid.szTip.len());
        nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);

        let renderer = Renderer::new(overlay_hwnd, ov_rect.2 as u32, ov_rect.3 as u32)
            .expect("Failed to initialize Direct3D 11 / DirectComposition renderer");
        let mut panel = SettingsPanel::new().expect("Failed to create settings panel");
        panel::register_panel_ptr(&mut panel as *mut SettingsPanel);
        let audio = AudioEngine::start();

        let _ = RegisterHotKey(
            Some(overlay_hwnd),
            HOTKEY_TOGGLE,
            MOD_CONTROL | MOD_ALT | MOD_SHIFT,
            b'S' as u32,
        );

        let mut app = Box::new(AppState {
            cfg,
            world,
            coach: Coach::new(),
            renderer,
            panel,
            audio,
            overlay_hwnd,
            mouse_captured: false,
            last_overlay_rect: ov_rect,
            quit: false,
        });
        APP = &mut *app as *mut AppState;
        sync_audio(&app);

        // Initialize sync interval cleanly (AC: 1x hardware VSync, Battery: 2x VSync).
        let mut last = Instant::now();
        let mut last_battery_check = Instant::now();
        let mut sync_interval: u32 = if is_on_battery() { 2 } else { 1 };
        let mut msg = MSG::default();

        while !app.quit {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    app.quit = true;
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if app.quit {
                break;
            }

            if last_battery_check.elapsed().as_secs() >= 10 {
                last_battery_check = Instant::now();
                sync_interval = if is_on_battery() { 2 } else { 1 };
            }

            if app.world.desk.is_foreground_fullscreen()
                || (!app.cfg.enabled && app.world.fade <= 0.001)
            {
                std::thread::sleep(std::time::Duration::from_millis(60));
                last = Instant::now();
                continue;
            }

            let now = Instant::now();
            let dt = (now - last).as_secs_f32().clamp(0.001, 0.05);
            last = now;

            // Convert cursor physical pixels -> unified logical DIPs
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let inv = 1.0 / app.world.desk.primary_scale();
            app.world.set_cursor(V2::new(pt.x as f32 * inv, pt.y as f32 * inv), dt);
            app.world.alt_held = (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;

            let want_capture = app.cfg.enabled && app.world.wants_mouse_capture();
            if want_capture != app.mouse_captured {
                app.mouse_captured = want_capture;
                let ex = GetWindowLongW(app.overlay_hwnd, GWL_EXSTYLE) as u32;
                let new_ex = if want_capture {
                    ex & !WS_EX_TRANSPARENT.0
                } else {
                    ex | WS_EX_TRANSPARENT.0
                };
                SetWindowLongW(app.overlay_hwnd, GWL_EXSTYLE, new_ex as i32);
                let _ = SetWindowPos(
                    app.overlay_hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
            }

            let (overlay_changed, events) = app.world.tick(dt, &app.cfg);
            if overlay_changed {
                sync_overlay_rect(&mut app);
            }
            app.coach.tick(
                app.world.time,
                dt,
                app.world.scene,
                app.cfg.enabled,
                app.world.fade,
                app.world.alt_held,
            );
            for ev in events {
                app.audio.push_event(ev);
            }

            let b = app.world.desk.overlay_logical_bounds();
            let fd = FrameData {
                origin: [b.x, b.y],
                size: [b.w, b.h],
                time: app.world.time as f32,
                scale: app.world.desk.primary_scale(),
                fw_clock: app.world.fireworks.clock as f32,
                fw_wind: app.world.wind * 0.15,
                occ: &app.world.occ,
                win_occ: &app.world.win_occ,
                flakes: &app.world.g_flakes,
                far_range: app.world.far_range.clone(),
                mid_range: app.world.mid_range.clone(),
                near_range: app.world.near_range.clone(),
                sky: &app.world.g_sky,
                stars: &app.world.fireworks.stars,
                piles: &app.world.g_piles,
                heights: &app.world.g_heights,
                back: &app.world.g_back,
                figures: &app.world.g_figs,
                front: &app.world.g_front,
                labels: &app.world.g_labels,
                glass: &app.world.g_glass,
            };
            app.renderer.render(&fd, sync_interval);
        }

        let _ = UnregisterHotKey(Some(app.overlay_hwnd), HOTKEY_TOGGLE);
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        app.audio.shutdown();
        APP = std::ptr::null_mut();
    }
}
