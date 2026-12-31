use crate::scenes::SceneID;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_DWORD,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl Default for ThemeMode {
    fn default() -> Self {
        Self::System
    }
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "跟随系统",
            ThemeMode::Light => "浅色",
            ThemeMode::Dark => "深色",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub enabled: bool,
    pub amount: f32,
    pub wind: f32,
    pub window_pile: bool,
    pub residents: bool,
    pub lights: bool,
    pub music: bool,
    pub volume: f32,
    pub track: usize,
    pub scene_mode: String, // "auto" or SceneID key
    pub sound: bool,
    pub theme: ThemeMode,
    pub launch_at_login: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            amount: 0.45,
            wind: 0.12,
            window_pile: true,
            residents: true,
            lights: true,
            music: false,
            volume: 0.55,
            track: 0,
            scene_mode: "auto".to_string(),
            sound: false,
            theme: ThemeMode::System,
            launch_at_login: false,
        }
    }
}

impl AppConfig {
    pub fn config_dir() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("FirstSnow")
    }

    pub fn legacy_config_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("com.chuxue.windows").join("config.json")
    }

    pub fn config_path() -> PathBuf {
        Self::config_dir().join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        let text = fs::read_to_string(&path)
            .or_else(|_| fs::read_to_string(Self::legacy_config_path()));
        if let Ok(text) = text {
            if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&text) {
                cfg.amount = cfg.amount.clamp(0.0, 1.0);
                cfg.wind = cfg.wind.clamp(-1.0, 1.0);
                cfg.volume = cfg.volume.clamp(0.0, 1.0);
                cfg.track %= 4;
                cfg.launch_at_login = get_launch_at_login();
                if !path.exists() {
                    cfg.save();
                }
                return cfg;
            }
        }
        let mut cfg = Self::default();
        cfg.launch_at_login = get_launch_at_login();
        cfg
    }

    pub fn save(&self) {
        let dir = Self::config_dir();
        let _ = fs::create_dir_all(&dir);
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(Self::config_path(), json);
        }
    }

    pub fn target_scene(&self) -> SceneID {
        if self.scene_mode == "auto" {
            SceneID::for_today()
        } else {
            SceneID::from_key(&self.scene_mode).unwrap_or(SceneID::Snow)
        }
    }

    pub fn is_dark(&self) -> bool {
        match self.theme {
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
            ThemeMode::System => system_prefers_dark(),
        }
    }

    pub fn amount_label(&self) -> &'static str {
        let fall = self.target_scene().fall();
        match fall {
            crate::scenes::Fall::Rain => {
                if self.amount < 0.2 {
                    "小雨"
                } else if self.amount < 0.5 {
                    "中雨"
                } else if self.amount < 0.8 {
                    "大雨"
                } else {
                    "骤雨"
                }
            }
            crate::scenes::Fall::Petals => {
                if self.amount < 0.2 {
                    "疏花"
                } else if self.amount < 0.5 {
                    "落花"
                } else if self.amount < 0.8 {
                    "花吹雪"
                } else {
                    "漫天花雨"
                }
            }
            crate::scenes::Fall::Leaves => {
                if self.amount < 0.2 {
                    "零落"
                } else if self.amount < 0.5 {
                    "秋叶"
                } else if self.amount < 0.8 {
                    "纷纷"
                } else {
                    "层林"
                }
            }
            _ => {
                if self.amount < 0.2 {
                    "小雪"
                } else if self.amount < 0.5 {
                    "中雪"
                } else if self.amount < 0.8 {
                    "大雪"
                } else {
                    "暴雪"
                }
            }
        }
    }

    pub fn wind_label(&self) -> String {
        let w = self.wind.abs();
        if w < 0.06 {
            return "无风".to_string();
        }
        let arrow = if self.wind < 0.0 { "←" } else { "→" };
        let name = if w < 0.35 {
            "微风"
        } else if w < 0.7 {
            "轻风"
        } else {
            "大风"
        };
        format!("{name} {arrow}")
    }
}

pub fn system_prefers_dark() -> bool {
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
        .encode_utf16()
        .collect();
    let value: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();
    let mut data: u32 = 1;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    if status.is_ok() {
        data == 0
    } else {
        true
    }
}

fn run_key_path() -> Vec<u16> {
    "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0"
        .encode_utf16()
        .collect()
}

fn run_value_name() -> Vec<u16> {
    "FirstSnow\0".encode_utf16().collect()
}

pub fn get_launch_at_login() -> bool {
    let subkey = run_key_path();
    let value = run_value_name();
    let mut size: u32 = 0;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            windows::Win32::System::Registry::RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    status.is_ok() && size > 2
}

pub fn set_launch_at_login(enable: bool) {
    let subkey = run_key_path();
    let value = run_value_name();
    let mut hkey = HKEY::default();
    let res = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
    };
    if res.is_err() {
        return;
    }
    unsafe {
        if enable {
            if let Ok(exe) = std::env::current_exe() {
                let mut cmd = format!("\"{}\"\0", exe.to_string_lossy())
                    .encode_utf16()
                    .collect::<Vec<u16>>();
                let bytes = std::slice::from_raw_parts(cmd.as_mut_ptr() as *const u8, cmd.len() * 2);
                let _ = RegSetValueExW(hkey, PWSTR(value.as_ptr() as *mut _), Some(0), REG_SZ, Some(bytes));
            }
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(value.as_ptr()));
        }
        let _ = RegCloseKey(hkey);
    }
}
