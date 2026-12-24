use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager, PhysicalPosition};
use tauri::menu::{MenuBuilder, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri_plugin_opener::OpenerExt;
use winreg::enums::*;
use winreg::RegKey;

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::System::Diagnostics::Debug::Beep;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState, GetKeyboardLayout};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_LAYERED, WS_EX_TRANSPARENT,
};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};

mod island_audio;
mod island_calendar;
mod island_lyrics;
mod island_preview;
mod island_tools;
pub use island_lyrics::{LyricLine, LyricPart, LyricsResponse};
use island_calendar::{
    calendar_delete_event, calendar_get_state, calendar_resolve_conflict, calendar_upsert_event,
    google_calendar_disconnect, google_calendar_get_status, google_calendar_start_auth,
    google_calendar_sync, google_calendar_update_prefs,
};
mod island_search;
mod island_shell;
mod island_system;
mod island_taskbar_glass;
mod island_themes;
mod island_updater;
mod island_wallpaper;
pub mod island_web_login;
mod island_ytm;
mod motly;
mod island_music;
pub use island_web_login::maybe_run_web_login_from_args;
use island_music::{music_state,music_login,music_disconnect,music_catalog,music_action,music_like_soundcloud,music_like_youtube,music_ytm_playlist_mutate,music_open_track,music_set_eq,open_music_window};

const CREATE_NO_WINDOW: u32 = 0x08000000;

static SUPPRESS_NATIVE_OSD: AtomicBool = AtomicBool::new(false);
static MAC_SHORTCUTS_ENABLED: AtomicBool = AtomicBool::new(false);
static ISLAND_VISIBLE: AtomicBool = AtomicBool::new(true);
static HOT_CORNERS: Mutex<[String; 4]> = Mutex::new([String::new(), String::new(), String::new(), String::new()]);
static SHELL_RECTS: Mutex<Option<HashMap<String, Vec<[f64; 4]>>>> = Mutex::new(None);
static SHELL_RECTS_VER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static WIDGETS_TOPMOST: AtomicBool = AtomicBool::new(false);
static WIDGETS_TOPMOST_MAP: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);
static WIDGET_TOPMOST_FLAGS: Mutex<Option<HashMap<String, std::sync::Arc<AtomicBool>>>> = Mutex::new(None);
static WIDGET_WINDOWS_BY_MON: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
static WIDGET_WINDOW_URLS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
static WIDGETS_TARGET_MONITOR: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(-1);
static WIDGET_SYNC_ACTIVE: AtomicBool = AtomicBool::new(false);
static WIDGET_SYNC_PENDING: AtomicBool = AtomicBool::new(false);
static LAST_COVERED_MONITORS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static FULLSCREEN_HIDDEN: AtomicBool = AtomicBool::new(false);
static CLIPBOARD_MONITOR_ENABLED: AtomicBool = AtomicBool::new(true);
static CLIPBOARD_EVENT_SEQ: AtomicU64 = AtomicU64::new(0);
static TELEMETRY_WAKE: OnceLock<(Mutex<u64>, Condvar)> = OnceLock::new();
static TOPOLOGY_DIRTY: AtomicBool = AtomicBool::new(true);
static TOPOLOGY_SETTLE_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static POST_WAKE_RECOVERY_STAGE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static POST_WAKE_NEXT_MS: AtomicU64 = AtomicU64::new(0);
static POWER_DIRTY: AtomicBool = AtomicBool::new(true);
static WINDOW_EVENT_DIRTY: AtomicBool = AtomicBool::new(true);
static TASKBAR_GLASS_DIRTY: AtomicBool = AtomicBool::new(false);
static TASKBAR_GLASS_SHELL_DIRTY: AtomicBool = AtomicBool::new(false);
static DISPLAY_POWER_OFF: AtomicBool = AtomicBool::new(false);
const CONSOLE_DISPLAY_STATE_GUID: windows::core::GUID = windows::core::GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);
static TASKBAR_GLASS_ACTIVE: AtomicBool = AtomicBool::new(false);
static TASKBAR_GLASS_ENV_SEEDED: AtomicBool = AtomicBool::new(false);
static WM_TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static LAST_GLASS_ENV_CACHE: Mutex<
    Option<(Vec<island_themes::MonitorViewport>, Vec<String>, Vec<String>)>,
> = Mutex::new(None);
static VOLUME_DIRTY: AtomicBool = AtomicBool::new(true);
static WIN_EVENTS_HWND: AtomicIsize = AtomicIsize::new(0);
static WIN_EVENTS_TID: AtomicU32 = AtomicU32::new(0);
static APP_EXITING: AtomicBool = AtomicBool::new(false);
static SHUTDOWN_RAN: AtomicBool = AtomicBool::new(false);
static REGISTERED_HOTKEYS_MASK: AtomicU32 = AtomicU32::new(0);
static HOTKEYS_READY: AtomicBool = AtomicBool::new(false);
static VISUALIZER_DEMAND_WINDOWS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
const WM_APP_RESYNC_HOTKEYS: u32 = 0x8000 + 1;
const WM_APP_SYNC_TB_HOOK: u32 = 0x8000 + 2;
static TASKBAR_HIDE_RECONCILE_DIRTY: AtomicBool = AtomicBool::new(false);

fn post_sync_tb_hook() {
    let hwnd_val = WIN_EVENTS_HWND.load(Ordering::Acquire);
    if hwnd_val != 0 {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(windows::Win32::Foundation::HWND(hwnd_val as *mut _)),
                WM_APP_SYNC_TB_HOOK,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(0),
            );
        }
    }
}
static ATOMIC_TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static TODO_FILE_LOCK: Mutex<()> = Mutex::new(());
static WIDGET_FILE_LOCK: Mutex<()> = Mutex::new(());
static THEME_APPLY_LOCK: Mutex<()> = Mutex::new(());
static WIDGET_FILE_REV: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static TODO_FILE_REV: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static EXEC_SHORTCUT_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static WIDGET_REPAIR_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static TB_RECONCILE_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static THUMB_CAPTURE_SEM: OnceLock<std::sync::Arc<tokio::sync::Semaphore>> = OnceLock::new();
static AUTHORIZED_USER_PATHS: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();

pub(crate) fn constant_time_str_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let max_len = ab.len().max(bb.len());
    let mut diff: u8 = if ab.len() == bb.len() { 0 } else { 1 };
    for i in 0..max_len {
        let x = ab.get(i).copied().unwrap_or(0);
        let y = bb.get(i).copied().unwrap_or(0);
        diff |= x ^ y;
    }
    diff == 0
}

pub(crate) fn system32_binary(rel_path: &str) -> PathBuf {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemDirectoryW(lpBuffer: *mut u16, uSize: u32) -> u32;
    }
    let mut buf = [0u16; 520];
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    let base = if n > 0 && n < buf.len() {
        PathBuf::from(String::from_utf16_lossy(&buf[..n]))
    } else {
        std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
            .join("System32")
    };
    base.join(rel_path)
}

pub(crate) fn windows_binary(rel_path: &str) -> PathBuf {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetWindowsDirectoryW(lpBuffer: *mut u16, uSize: u32) -> u32;
    }
    let mut buf = [0u16; 520];
    let n = unsafe { GetWindowsDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    let base = if n > 0 && n < buf.len() {
        PathBuf::from(String::from_utf16_lossy(&buf[..n]))
    } else {
        std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
    };
    base.join(rel_path)
}

pub(crate) fn is_blocked_lolbin_exe(path: &Path) -> bool {
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        fname.as_str(),
        "cmd.exe"
            | "powershell.exe"
            | "powershell_ise.exe"
            | "pwsh.exe"
            | "wt.exe"
            | "mshta.exe"
            | "wscript.exe"
            | "cscript.exe"
            | "rundll32.exe"
            | "regsvr32.exe"
            | "certutil.exe"
            | "certreq.exe"
            | "bitsadmin.exe"
            | "msiexec.exe"
            | "schtasks.exe"
            | "reg.exe"
            | "regedit.exe"
            | "wmic.exe"
            | "forfiles.exe"
            | "pcalua.exe"
            | "conhost.exe"
            | "bash.exe"
            | "wsl.exe"
            | "msbuild.exe"
            | "installutil.exe"
            | "odbcconf.exe"
            | "cmstp.exe"
            | "mavinject.exe"
            | "expand.exe"
            | "extrac32.exe"
            | "presentationhost.exe"
            | "scriptrunner.exe"
            | "xwizard.exe"
            | "winget.exe"
            | "ftp.exe"
            | "syncappvpublishingserver.exe"
            | "hh.exe"
            | "control.exe"
            | "explorer.exe"
            | "curl.exe"
            | "tar.exe"
    )
}

fn normalize_path_for_acl(path: &Path) -> Option<PathBuf> {
    let raw = path.to_string_lossy();
    if island_search::is_unc_or_device_path(&raw) {
        return None;
    }
    let canon = std::fs::canonicalize(path).ok()?;
    let c_str = canon.to_string_lossy().to_string();
    let stripped = c_str.strip_prefix(r"\\?\").unwrap_or(&c_str);
    if island_search::is_unc_or_device_path(stripped) {
        return None;
    }
    Some(PathBuf::from(stripped.to_ascii_lowercase()))
}

pub(crate) fn is_forbidden_sensitive_path(path: &Path) -> bool {
    let raw = path.to_string_lossy();
    if island_search::is_unc_or_device_path(&raw) {
        return true;
    }
    let check_path = normalize_path_for_acl(path).unwrap_or_else(|| {
        PathBuf::from(raw.trim_start_matches(r"\\?\").to_ascii_lowercase())
    });
    let norm = check_path.to_string_lossy().replace('/', "\\");
    let fname = check_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if fname.starts_with(".env")
        || matches!(
            fname.as_str(),
            "google_tasks.txt"
                | "google_calendar.txt"
                | "google_client_secret.dat"
                | "client_secret.json"
                | "music_account.dat"
                | "settings.txt"
                | "clipboard.txt"
                | "notes.txt"
                | "calendar_store.json"
                | "calendar_events.txt"
                | "cookies.sqlite"
                | "cookies.sqlite-wal"
                | "login data"
                | "local state"
                | "web data"
                | "id_rsa"
                | "id_ed25519"
                | "id_ecdsa"
                | "authorized_keys"
                | "credentials"
        )
        || fname.starts_with("client_secret")
    {
        return true;
    }

    if norm.contains("\\.ssh\\")
        || norm.contains("\\.gnupg\\")
        || norm.contains("\\.aws\\")
        || norm.ends_with("\\.ssh")
        || norm.ends_with("\\.gnupg")
        || norm.ends_with("\\.aws")
    {
        return true;
    }

    let base_dir = data_base_dir();
    let base_norm = base_dir
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_ascii_lowercase()
        .trim_end_matches('\\')
        .to_string();
    let snippets_norm = format!("{}\\snippets", base_norm);
    let quick_norm = format!("{}\\quick", base_norm);
    if !base_norm.is_empty() && (norm == base_norm || norm.starts_with(&format!("{}\\", base_norm)))
    {
        if norm.starts_with(&format!("{}\\", snippets_norm))
            || norm.starts_with(&format!("{}\\", quick_norm))
        {
            return false;
        }
        return true;
    }

    false
}

fn register_authorized_user_path(path: &Path) {
    if is_forbidden_sensitive_path(path) {
        return;
    }
    let Some(norm) = normalize_path_for_acl(path) else {
        return;
    };
    let lock = AUTHORIZED_USER_PATHS.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut list) = lock.lock() {
        if let Some(pos) = list.iter().position(|p| p == &norm) {
            list.remove(pos);
        }
        list.push(norm);
        if list.len() > 512 {
            let excess = list.len() - 512;
            list.drain(0..excess);
        }
    }
}

fn is_authorized_user_path(path: &Path) -> bool {
    if is_forbidden_sensitive_path(path) {
        return false;
    }
    let Some(norm) = normalize_path_for_acl(path) else {
        return false;
    };
    let Some(lock) = AUTHORIZED_USER_PATHS.get() else {
        return false;
    };
    lock.lock().map(|list| list.iter().any(|p| p == &norm)).unwrap_or(false)
}

static SHELF_DISK_RESTORED: AtomicBool = AtomicBool::new(false);

fn register_shelf_paths_from_disk_content(raw_json: &str) {
    if let Ok(serde_json::Value::Array(arr)) = serde_json::from_str::<serde_json::Value>(raw_json) {
        for item in arr.into_iter().take(128) {
            if let Some(p_str) = item.get("path").and_then(|v| v.as_str()) {
                let t = p_str.trim();
                if !t.is_empty()
                    && !t.to_ascii_lowercase().starts_with("http://")
                    && !t.to_ascii_lowercase().starts_with("https://")
                {
                    register_authorized_user_path(Path::new(t));
                }
            }
        }
    }
}

fn restore_shelf_paths_once() {
    if SHELF_DISK_RESTORED.swap(true, Ordering::SeqCst) {
        return;
    }
    let path = app_file_path("shelf.txt");
    if let Ok(content) = std::fs::read_to_string(&path) {
        register_shelf_paths_from_disk_content(&content);
    }
}

fn sanitize_shelf_json_for_save(raw_json: &str) -> String {
    let trimmed = raw_json.trim();
    if trimmed.is_empty() {
        return "[]".to_string();
    }
    let Ok(serde_json::Value::Array(arr)) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return "[]".to_string();
    };
    let mut kept = Vec::new();
    for item in arr.into_iter().take(128) {
        if let Some(p_str) = item.get("path").and_then(|v| v.as_str()) {
            let t = p_str.trim();
            if t.is_empty() {
                continue;
            }
            let lower = t.to_ascii_lowercase();
            if lower.starts_with("http://") || lower.starts_with("https://") {
                if sanitize_shelf_url(t).is_err() {
                    continue;
                }
            } else if !is_authorized_user_path(Path::new(t)) {
                continue;
            }
            kept.push(item);
        } else {
            kept.push(item);
        }
    }
    serde_json::to_string(&kept).unwrap_or_else(|_| "[]".to_string())
}

fn cleanup_token_backups_for_file(filename: &str) {
    let backups_dir = data_base_dir().join("updates").join("backups");
    let Ok(entries) = std::fs::read_dir(&backups_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if dir.is_dir() {
            let target = dir.join(filename);
            if target.exists() {
                let _ = std::fs::remove_file(&target);
            }
        }
    }
}

/// Vùng màn hình (toạ độ vật lý) đang chứa tai thỏ
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct MonGeo {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub scale: f64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ActiveNotchInfo {
    pub label: String,
    pub geo: MonGeo,
}

static ACTIVE_NOTCHES: Mutex<Vec<ActiveNotchInfo>> = Mutex::new(Vec::new());
static DECK_MONITOR_SCOPE: Mutex<String> = Mutex::new(String::new());
static ALL_MONITORS_MODE: AtomicBool = AtomicBool::new(false);
static HIDE_FULLSCREEN: AtomicBool = AtomicBool::new(true);
const WALLPAPER_PAUSE_OFF: u8 = 0;
const WALLPAPER_PAUSE_MONITOR: u8 = 1;
const WALLPAPER_PAUSE_ALL: u8 = 2;
static WALLPAPER_PAUSE_POLICY: std::sync::atomic::AtomicU8 =
    std::sync::atomic::AtomicU8::new(WALLPAPER_PAUSE_ALL);
static AUTO_TRIM_MEMORY: AtomicBool = AtomicBool::new(true);
static HOTKEYS_ENABLED: AtomicBool = AtomicBool::new(true);
static ALARM_STOP_FLAG: AtomicBool = AtomicBool::new(false);
static ALARM_RUN_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static APP_DATA_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
static MEDIA_APP_HANDLE: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();
static LYRICS_CACHE: Mutex<Option<HashMap<String, (u64, LyricsResponse)>>> = Mutex::new(None);
static LYRICS_CACHE_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const ISLAND_ICON_RGBA_64: &[u8] = include_bytes!("../icons/icon_64.rgba");
const APP_PRODUCT_NAME: &str = "Nimovay";
const LEGACY_PRODUCT_NAME: &str = "Island";

fn apply_island_icon(win: &tauri::WebviewWindow) {
    if ISLAND_ICON_RGBA_64.len() == 64 * 64 * 4 {
        let img = tauri::image::Image::new(ISLAND_ICON_RGBA_64, 64, 64);
        let _ = win.set_icon(img);
    }
}

#[derive(Serialize, Clone)]
pub struct MonitorItem {
    pub index: usize,
    pub id: String,
    pub device_name: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub scale_factor: f64,
    pub portrait: bool,
    pub primary: bool,
    pub current: bool,
}

#[derive(Serialize, Clone)]
pub struct MonitorsResponse {
    pub monitors: Vec<MonitorItem>,
    pub all_monitors: bool,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct MediaInfo {
    pub has_session: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source_app: String,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub audio_peak: f32,
    pub thumbnail_b64: String,
    pub shuffle: bool,
    pub can_shuffle: bool,
    #[serde(default)]
    pub video_id: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct DroppedFileItem {
    pub name: String,
    pub path: String,
    pub size: String,
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
pub struct HardwareTick {
    pub cursor_inside: bool,
    pub hovered_notch: Option<String>,
    pub file_drag_hover: bool,
    pub drop_seq: u64,
    pub outside_click_seq: u64,
    pub battery_pct: u8,
    pub is_charging: bool,
    pub ac_changed_seq: u64,
    pub caps_on: bool,
    pub caps_changed_seq: u64,
    pub vol_seq: u64,
    pub vol_kind: String,
    pub volume_pct: u8,
    pub volume_muted: bool,
    pub lang_seq: u64,
    pub lang_name: String,
    pub fullscreen_hidden: bool,
    pub audio_peak: u8,
    pub cpu_pct: u8,
    pub ram_pct: u8,
    pub ram_used_gb_x10: u16,
    pub ram_total_gb_x10: u16,
    pub net_down_kbps: u32,
    pub net_up_kbps: u32,
    pub cam_active: bool,
    pub mic_active: bool,
    pub privacy_app: String,
    pub audio_bands: [u8; 5],
    pub audio_spectrum: [u8; 16],
    pub audio_output_name: String,
    pub brightness_pct: u8,
    pub brightness_soft: bool,
    pub is_power_saver: bool,
    pub wifi_ssid: String,
    pub wifi_bars: u8,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct AudioVisTick {
    pub audio_peak: u8,
    pub audio_bands: [u8; 5],
    pub audio_spectrum: [u8; 16],
}

impl From<&HardwareTick> for AudioVisTick {
    fn from(hw: &HardwareTick) -> Self {
        Self {
            audio_peak: hw.audio_peak,
            audio_bands: hw.audio_bands,
            audio_spectrum: hw.audio_spectrum,
        }
    }
}

pub(crate) fn hw_non_audio_eq(a: &HardwareTick, b: &HardwareTick) -> bool {
    a.cursor_inside == b.cursor_inside
        && a.hovered_notch == b.hovered_notch
        && a.file_drag_hover == b.file_drag_hover
        && a.drop_seq == b.drop_seq
        && a.outside_click_seq == b.outside_click_seq
        && a.battery_pct == b.battery_pct
        && a.is_charging == b.is_charging
        && a.ac_changed_seq == b.ac_changed_seq
        && a.caps_on == b.caps_on
        && a.caps_changed_seq == b.caps_changed_seq
        && a.vol_seq == b.vol_seq
        && a.vol_kind == b.vol_kind
        && a.volume_pct == b.volume_pct
        && a.volume_muted == b.volume_muted
        && a.lang_seq == b.lang_seq
        && a.lang_name == b.lang_name
        && a.fullscreen_hidden == b.fullscreen_hidden
        && a.cpu_pct == b.cpu_pct
        && a.ram_pct == b.ram_pct
        && a.ram_used_gb_x10 == b.ram_used_gb_x10
        && a.ram_total_gb_x10 == b.ram_total_gb_x10
        && a.net_down_kbps == b.net_down_kbps
        && a.net_up_kbps == b.net_up_kbps
        && a.cam_active == b.cam_active
        && a.mic_active == b.mic_active
        && a.privacy_app == b.privacy_app
        && a.audio_output_name == b.audio_output_name
        && a.brightness_pct == b.brightness_pct
        && a.brightness_soft == b.brightness_soft
        && a.is_power_saver == b.is_power_saver
        && a.wifi_ssid == b.wifi_ssid
        && a.wifi_bars == b.wifi_bars
}

pub(crate) fn hw_audio_eq(a: &HardwareTick, b: &HardwareTick) -> bool {
    a.audio_peak == b.audio_peak
        && a.audio_bands == b.audio_bands
        && a.audio_spectrum == b.audio_spectrum
}

const AUDIO_VIS_ALLOWED_WINDOWS: &[&str] =
    &["main", "notch_*", "desktop_widgets", "desktop_widgets_*"];

pub(crate) fn collect_audio_vis_targets(
    open_labels: &[String],
    demanded: &HashSet<String>,
    is_edge: bool,
) -> Vec<String> {
    let mut targets = Vec::new();
    for label in open_labels {
        if ensure_window_allowed(label, AUDIO_VIS_ALLOWED_WINDOWS).is_err() {
            continue;
        }
        if is_edge || demanded.contains(label) {
            if !targets.iter().any(|x| x == label) {
                targets.push(label.clone());
            }
        }
    }
    targets
}

#[derive(Clone, Copy)]
pub struct NotchBounds {
    pub width: f64,
    pub height: f64,
    pub expanded: bool,
    pub top_offset: f64,
}

impl Default for NotchBounds {
    fn default() -> Self {
        Self {
            width: 202.0,
            height: 37.0,
            expanded: false,
            top_offset: 0.0,
        }
    }
}

fn notch_hit_test(
    b: NotchBounds,
    center_x: f64,
    top_y: f64,
    actual_scale: f64,
    px: f64,
    py: f64,
) -> (bool, bool) {
    let eff_w = if b.expanded {
        b.width.clamp(220.0, 860.0)
    } else {
        b.width.clamp(70.0, 420.0)
    };
    let eff_h = if b.expanded {
        b.height.clamp(72.0, 720.0)
    } else {
        b.height.clamp(16.0, 96.0)
    };
    let notch_pad_w = 8.0;
    let notch_pad_h = if b.expanded { 8.0 } else { 6.0 };
    let clean_top_offset = if b.top_offset.is_finite() {
        b.top_offset.max(0.0)
    } else {
        0.0
    };
    let check_top_h = if b.expanded {
        (eff_h + 40.0).max(260.0)
    } else {
        260.0
    };
    let eff_top_y = top_y + clean_top_offset * actual_scale;
    let near_top = py <= top_y + (clean_top_offset + check_top_h) * actual_scale;
    let notch_phys_w = (eff_w + notch_pad_w) * actual_scale;
    let notch_phys_h = (eff_h + notch_pad_h) * actual_scale;
    let left_x = center_x - notch_phys_w / 2.0;
    let right_x = center_x + notch_phys_w / 2.0;
    let inside = px >= left_x
        && px <= right_x
        && py >= eff_top_y - 4.0
        && py <= eff_top_y + notch_phys_h;
    (inside, near_top)
}

pub enum MediaCmd {
    Action(String, Option<f64>),
}

pub struct TimelineTracker {
    pub key: String,
    pub raw_pos_ticks: i64,
    pub raw_last_updated: i64,
    pub pause_offset_secs: f64,
    pub last_playing_pos_secs: f64,
    pub recorded_at: Instant,
    pub was_playing: bool,
    pub silent_secs: f64,
}

#[derive(Clone, Default)]
pub struct CachedSongMeta {
    pub source_app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub thumbnail_b64: String,
    pub last_props_at: Option<Instant>,
    pub last_base_secs: f64,
    pub last_end_ticks: i64,
    pub last_playing: bool,
}

pub struct AppSharedState {
    pub media: Arc<Mutex<MediaInfo>>,
    pub media_updated_at: Arc<Mutex<Option<Instant>>>,
    pub hw: Arc<Mutex<HardwareTick>>,
    pub bounds: Arc<Mutex<HashMap<String, NotchBounds>>>,
    pub dropped_files: Arc<Mutex<Vec<DroppedFileItem>>>,
    pub media_tx: Mutex<Sender<MediaCmd>>,
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() {
        return Ok(Vec::new());
    }
    if clean.len() % 4 != 0 {
        return Err("Invalid base64 length".to_string());
    }
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    let last_idx = clean.len() / 4 - 1;
    for (idx, chunk) in clean.chunks_exact(4).enumerate() {
        let is_last = idx == last_idx;
        let v0 = val(chunk[0]).ok_or_else(|| "Invalid base64 char".to_string())?;
        let v1 = val(chunk[1]).ok_or_else(|| "Invalid base64 char".to_string())?;
        let p2 = chunk[2] == b'=';
        let p3 = chunk[3] == b'=';
        if (p2 || p3) && !is_last {
            return Err("Invalid base64 padding".to_string());
        }
        if p2 && !p3 {
            return Err("Invalid base64 padding".to_string());
        }
        let v2 = if p2 {
            0
        } else {
            val(chunk[2]).ok_or_else(|| "Invalid base64 char".to_string())?
        };
        let v3 = if p3 {
            0
        } else {
            val(chunk[3]).ok_or_else(|| "Invalid base64 char".to_string())?
        };
        let n = ((v0 as u32) << 18) | ((v1 as u32) << 12) | ((v2 as u32) << 6) | (v3 as u32);
        out.push(((n >> 16) & 0xFF) as u8);
        if !p2 {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if !p3 {
            out.push((n & 0xFF) as u8);
        }
    }
    Ok(out)
}

pub(crate) fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn format_file_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

// ============================================================
// SMART MULTI-ENGINE LYRICS FETCHER
// ============================================================
fn curl_get(url: &str, referer: Option<&str>) -> Option<String> {
    let mut cmd = std::process::Command::new(system32_binary("curl.exe"));
    cmd.creation_flags(CREATE_NO_WINDOW)
        .arg("-s")
        .arg("-L")
        .arg("--proto")
        .arg("=https")
        .arg("--proto-redir")
        .arg("=https")
        .arg("--connect-timeout")
        .arg("3")
        .arg("--max-time")
        .arg("8")
        .arg("-H")
        .arg("Lrclib-Client: Nimovay/1.2")
        .arg("-A")
        .arg("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Nimovay/1.0.3");
    if let Some(r) = referer {
        cmd.arg("-e").arg(r);
    }
    cmd.arg(url);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

fn curl_post_form(url: &str, form_body: &str, referer: &str) -> Option<String> {
    let out = std::process::Command::new(system32_binary("curl.exe"))
        .creation_flags(CREATE_NO_WINDOW)
        .arg("-s")
        .arg("-L")
        .arg("--proto")
        .arg("=https")
        .arg("--proto-redir")
        .arg("=https")
        .arg("--max-time")
        .arg("6")
        .arg("-X")
        .arg("POST")
        .arg("-e")
        .arg(referer)
        .arg("-A")
        .arg("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .arg("-d")
        .arg(form_body)
        .arg(url)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

fn curl_get_with_ua(url: &str, ua: &str, timeout_secs: u32) -> Option<String> {
    let out = std::process::Command::new(system32_binary("curl.exe"))
        .creation_flags(CREATE_NO_WINDOW)
        .arg("-s")
        .arg("-L")
        .arg("--proto")
        .arg("=https")
        .arg("--proto-redir")
        .arg("=https")
        .arg("--connect-timeout")
        .arg("3")
        .arg("--max-time")
        .arg(timeout_secs.to_string())
        .arg("-A")
        .arg(ua)
        .arg(url)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

#[inline(never)]
fn zeroize_string(mut s: String) {
    unsafe {
        let bytes = s.as_bytes_mut();
        for b in bytes.iter_mut() {
            std::ptr::write_volatile(b, 0u8);
        }
    }
    std::hint::black_box(&s);
}

fn zeroize_bytes(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        unsafe {
            std::ptr::write_volatile(b, 0u8);
        }
    }
    std::hint::black_box(buf);
}

pub(crate) fn ensure_window_allowed(label: &str, allowed: &[&str]) -> Result<(), String> {
    let ok = allowed.iter().any(|&pat| {
        if let Some(prefix) = pat.strip_suffix('*') {
            label.starts_with(prefix)
        } else {
            label == pat
        }
    });
    if ok {
        Ok(())
    } else {
        Err(format!("Cửa sổ '{}' không có quyền gọi lệnh này", label))
    }
}

pub(crate) fn emit_to_allowed_windows<T: serde::Serialize + Clone>(
    app: &tauri::AppHandle,
    allowed: &[&str],
    event: &str,
    payload: T,
) {
    for label in app.webview_windows().keys() {
        if ensure_window_allowed(label, allowed).is_ok() {
            let _ = app.emit_to(label.as_str(), event, payload.clone());
        }
    }
}

fn emit_file_changed_notification(
    app: &tauri::AppHandle,
    filename: &str,
    widget_revision: Option<u64>,
) {
    let payload = match widget_revision {
        Some(rev) => serde_json::json!({ "filename": filename, "widget_revision": rev }),
        None => serde_json::json!({ "filename": filename }),
    };
    for label in app.webview_windows().keys() {
        if ensure_data_file_window_allowed(label, filename, false).is_ok() {
            let _ = app.emit_to(label.as_str(), "island-file-changed", payload.clone());
        }
    }
}

fn ensure_data_file_window_allowed(label: &str, filename: &str, write: bool) -> Result<(), String> {
    let allowed: &[&str] = match (filename, write) {
        ("settings.txt", false) => &[
            "main",
            "notch_*",
            "settings",
            "quick_panel",
            "quick_search",
            "overlay_full",
            "dock",
            "rail",
            "desktop_widgets",
            "desktop_widgets_*",
            "scene_strip",
        ],
        ("settings.txt", true) => &["main", "notch_*", "settings"],
        ("todo.txt", _) => &["main", "notch_*", "settings", "quick_search", "desktop_widgets", "desktop_widgets_*"],
        ("clipboard.txt", false) => &["main", "notch_*", "quick_search", "desktop_widgets", "desktop_widgets_*"],
        ("clipboard.txt", true) => &["main", "notch_*"],
        ("weather.txt", false) => &["main", "notch_*", "settings", "desktop_widgets", "desktop_widgets_*"],
        ("weather.txt", true) => &["main", "notch_*"],
        ("desktop_widgets.txt", _) => &["desktop_widgets", "desktop_widgets_*", "settings", "main"],
        ("dock_pins.txt", _) => &["dock", "settings", "main"],
        ("cc_layout.txt", _) => &["quick_panel", "settings", "main"],
        ("quick_actions.txt", _) => &["quick_search", "settings", "main"],
        ("water.txt" | "notes.txt", _) => &[
            "main",
            "notch_*",
            "settings",
            "desktop_widgets",
            "desktop_widgets_*",
        ],
        (
            "focus.txt" | "shelf.txt" | "notifications.txt" | "ai_history.txt"
            | "gtasks_deleted.txt",
            _,
        ) => &["main", "notch_*", "settings"],
        _ => return Err("Invalid data file name".to_string()),
    };
    ensure_window_allowed(label, allowed)
}

const MOVEFILE_REPLACE_EXISTING: u32 = 0x00000001;
const MOVEFILE_WRITE_THROUGH: u32 = 0x00000008;
const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x00000002;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn MoveFileExW(
        lp_existing_file_name: *const u16,
        lp_new_file_name: *const u16,
        dw_flags: u32,
    ) -> i32;
}

#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptGenRandom(
        h_algorithm: *mut std::ffi::c_void,
        pb_buffer: *mut u8,
        cb_buffer: u32,
        dw_flags: u32,
    ) -> i32;
}

pub(crate) fn csprng_bytes(len: usize) -> Result<Vec<u8>, String> {
    if len == 0 {
        return Ok(Vec::new());
    }
    let cb = u32::try_from(len).map_err(|_| "Độ dài CSPRNG vượt giới hạn".to_string())?;
    let mut buf = vec![0u8; len];
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            buf.as_mut_ptr(),
            cb,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        return Err(format!("Lỗi tạo số ngẫu nhiên CSPRNG: 0x{:08X}", status as u32));
    }
    Ok(buf)
}

pub(crate) fn base64url_no_pad(bytes: &[u8]) -> String {
    base64_encode(bytes)
        .replace('+', "-")
        .replace('/', "_")
        .trim_end_matches('=')
        .to_string()
}

fn sha256_digest(data: &[u8]) -> [u8; 32] {
    const H0: [u32; 8] = [
        0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a,
        0x510e_527f, 0x9b05_688c, 0x1f83_d9ab, 0x5be0_cd19,
    ];
    const K: [u32; 64] = [
        0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4, 0xab1c_5ed5,
        0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe, 0x9bdc_06a7, 0xc19b_f174,
        0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f, 0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da,
        0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7, 0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967,
        0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc, 0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85,
        0xa2bf_e8a1, 0xa81a_664b, 0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070,
        0x19a4_c116, 0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f, 0x682e_6ff3,
        0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208, 0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7, 0xc671_78f2,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut h = H0;
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hv] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hv.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hv = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hv);
    }

    let mut digest = [0u8; 32];
    for (i, val) in h.iter().enumerate() {
        digest[i * 4..i * 4 + 4].copy_from_slice(&val.to_be_bytes());
    }
    digest
}

pub(crate) fn pkce_s256_challenge(verifier: &str) -> String {
    base64url_no_pad(&sha256_digest(verifier.as_bytes()))
}

pub(crate) fn atomic_write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Đường dẫn tệp không hợp lệ".to_string())?;
    let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!("{}.tmp.{}.{}", file_name, std::process::id(), seq);
    let tmp_path = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.join(tmp_name),
        _ => PathBuf::from(tmp_name),
    };

    {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)
            .map_err(|e| e.to_string())?;
        if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = std::fs::remove_file(&tmp_path);
            return Err(e.to_string());
        }
    }

    let mut src_wide: Vec<u16> = tmp_path.as_os_str().encode_wide().collect();
    src_wide.push(0);
    let mut dst_wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    dst_wide.push(0);
    let ok = unsafe {
        MoveFileExW(
            src_wide.as_ptr(),
            dst_wide.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        let err = std::io::Error::last_os_error();
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("Lỗi ghi nguyên tử {}: {}", path.display(), err));
    }
    Ok(())
}

const DEFAULT_AI_API_KEY: &str = "";
const DEFAULT_AI_ENDPOINT: &str = "";
const DEFAULT_NIMOVAY_BACKEND_URL: &str = "https://nimovay-backend.nimovay.workers.dev";
const DEFAULT_NIMOVAY_BACKUP_BACKEND_URL: &str = "https://nimovay-backup.nimovay.workers.dev";

pub(crate) fn nimovay_backend_urls() -> Vec<String> {
    let mut urls: Vec<String> = Vec::new();
    let push_candidate = |list: &mut Vec<String>, raw: &str| {
        for part in raw.split(',') {
            let trimmed = part.trim().trim_end_matches('/');
            if trimmed.is_empty()
                || trimmed.eq_ignore_ascii_case("off")
                || trimmed.eq_ignore_ascii_case("none")
            {
                continue;
            }
            if validate_curl_ai_url(trimmed).is_err() {
                continue;
            }
            if !list.iter().any(|u| u.eq_ignore_ascii_case(trimmed)) {
                list.push(trimmed.to_string());
            }
        }
    };

    if let Some(env_raw) = env_var_first(&["NIMOVAY_BACKEND_URL", "ISLAND_BACKEND_URL"])
        .or_else(|| {
            option_env!("NIMOVAY_BACKEND_URL")
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
    {
        push_candidate(&mut urls, &env_raw);
    } else {
        push_candidate(&mut urls, DEFAULT_NIMOVAY_BACKEND_URL);
        push_candidate(&mut urls, DEFAULT_NIMOVAY_BACKUP_BACKEND_URL);
    }

    if let Some(backup_raw) = env_var_first(&["NIMOVAY_BACKUP_BACKEND_URL"]) {
        push_candidate(&mut urls, &backup_raw);
    }
    urls
}

pub(crate) fn nimovay_backend_url() -> String {
    nimovay_backend_urls().into_iter().next().unwrap_or_default()
}

pub(crate) fn backend_google_oauth_available() -> bool {
    !nimovay_backend_urls().is_empty()
}

pub(crate) fn curl_backend_json(
    method: &str,
    url: &str,
    json_body: Option<&str>,
    timeout_secs: u32,
) -> Result<String, String> {
    let (is_https, pin_opt) = resolve_and_pin_curl_ai_target(url)?;
    let mut cmd = std::process::Command::new(system32_binary("curl.exe"));
    cmd.creation_flags(CREATE_NO_WINDOW)
        .arg("-s")
        .arg("--max-redirs")
        .arg("0")
        .arg("--proto")
        .arg(if is_https { "=https" } else { "=http" })
        .arg("--max-time")
        .arg(timeout_secs.to_string())
        .arg("--write-out")
        .arg("\n%{http_code}");
    if let Some(pin) = pin_opt {
        cmd.arg("--resolve").arg(pin);
    }
    cmd.arg("-K").arg("-");

    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Không thể khởi động curl: {}", e))?;

    let body_len = json_body.map(|b| b.len()).unwrap_or(0);
    let mut cfg_buf = String::with_capacity(body_len + 320);
    cfg_buf.push_str(&format!("url = \"{}\"\n", escape_curl_config_value(url)));
    cfg_buf.push_str(&format!(
        "request = \"{}\"\n",
        escape_curl_config_value(method)
    ));
    cfg_buf.push_str("header = \"Content-Type: application/json\"\n");
    cfg_buf.push_str("header = \"X-Nimovay-Client: desktop/1.0.3\"\n");
    if let Some(body) = json_body {
        cfg_buf.push_str(&format!(
            "data-raw = \"{}\"\n",
            escape_curl_config_value(body)
        ));
    }

    let write_res = if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(cfg_buf.as_bytes())
            .map_err(|e| format!("Lỗi gửi dữ liệu tới máy chủ Nimovay: {}", e))
    } else {
        Ok(())
    };
    zeroize_string(cfg_buf);
    write_res?;

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Lỗi chờ phản hồi máy chủ Nimovay: {}", e))?;
    if !output.status.success() {
        return Err(format!(
            "Không thể kết nối máy chủ xác thực Nimovay (Mã {})",
            output.status.code().unwrap_or(-1)
        ));
    }
    let raw = String::from_utf8_lossy(&output.stdout).to_string();
    let (body_part, status_code) = if let Some((b, c)) = raw.trim_end().rsplit_once('\n') {
        (b.to_string(), c.trim().parse::<u16>().unwrap_or(0))
    } else {
        (String::new(), raw.trim().parse::<u16>().unwrap_or(0))
    };
    if status_code == 0 || status_code >= 500 {
        return Err(format!(
            "Máy chủ Nimovay tạm thời gặp lỗi (HTTP {}).",
            status_code
        ));
    }
    Ok(body_part)
}

pub(crate) fn backend_fetch_google_client_id() -> Result<String, String> {
    let bases = nimovay_backend_urls();
    if bases.is_empty() {
        return Err("Chưa cấu hình địa chỉ máy chủ Nimovay.".to_string());
    }
    let mut last_err = "Không thể lấy cấu hình Google OAuth từ máy chủ Nimovay.".to_string();
    for base in bases {
        let url = format!("{}/v1/oauth/google/config", base);
        let raw = match curl_backend_json("GET", &url, None, 12) {
            Ok(r) => r,
            Err(e) => {
                last_err = e;
                continue;
            }
        };
        let v: serde_json::Value = match serde_json::from_str(&raw) {
            Ok(val) => val,
            Err(_) => {
                last_err = "Phản hồi cấu hình Google OAuth từ máy chủ không hợp lệ.".to_string();
                continue;
            }
        };
        if let Some(err) = v.get("error").and_then(|e| e.as_str()) {
            last_err = format!("Máy chủ Nimovay chưa sẵn sàng: {}", err);
            continue;
        }
        let cid = v
            .get("client_id")
            .and_then(|c| c.as_str())
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if !cid.is_empty() {
            return Ok(cid);
        }
        last_err = "Máy chủ Nimovay không trả về Google Client ID.".to_string();
    }
    Err(last_err)
}

pub(crate) fn backend_exchange_google_code(
    code: &str,
    redirect_uri: &str,
    code_verifier: &str,
) -> Result<String, String> {
    let bases = nimovay_backend_urls();
    if bases.is_empty() {
        return Err("Chưa cấu hình địa chỉ máy chủ Nimovay.".to_string());
    }
    let body = serde_json::json!({
        "code": code,
        "redirect_uri": redirect_uri,
        "code_verifier": code_verifier,
    })
    .to_string();
    let mut last_err = "Không thể đổi mã xác thực Google trên máy chủ Nimovay.".to_string();
    for base in bases {
        let url = format!("{}/v1/oauth/google/exchange", base);
        match curl_backend_json("POST", &url, Some(&body), 15) {
            Ok(res) => {
                zeroize_string(body);
                return Ok(res);
            }
            Err(e) => {
                last_err = e;
            }
        }
    }
    zeroize_string(body);
    Err(last_err)
}

pub(crate) fn backend_refresh_google_token(refresh_token: &str) -> Result<String, String> {
    let bases = nimovay_backend_urls();
    if bases.is_empty() {
        return Err("Chưa cấu hình địa chỉ máy chủ Nimovay.".to_string());
    }
    let body = serde_json::json!({
        "refresh_token": refresh_token,
    })
    .to_string();
    let mut last_err = "Không thể làm mới phiên Google trên máy chủ Nimovay.".to_string();
    for base in bases {
        let url = format!("{}/v1/oauth/google/refresh", base);
        match curl_backend_json("POST", &url, Some(&body), 15) {
            Ok(res) => {
                zeroize_string(body);
                return Ok(res);
            }
            Err(e) => {
                last_err = e;
            }
        }
    }
    zeroize_string(body);
    Err(last_err)
}

fn pick_first_non_empty<'a>(candidates: &[Option<&'a str>]) -> String {
    for candidate in candidates.iter().flatten() {
        let trimmed = candidate.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    String::new()
}

fn env_var_first(keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Ok(val) = std::env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

/// Lấy AI Gateway API Key từ biến môi trường runtime hoặc cấu hình nhúng cục bộ
fn unlock_embedded_vault_key() -> String {
    let runtime = env_var_first(&["NIMOVAY_AI_API_KEY", "ISLAND_AI_API_KEY"]);
    pick_first_non_empty(&[runtime.as_deref(), Some(DEFAULT_AI_API_KEY)])
}

/// Lấy AI Gateway Endpoint từ biến môi trường runtime hoặc cấu hình nhúng cục bộ
fn unlock_embedded_vault_endpoint() -> String {
    let runtime = env_var_first(&["NIMOVAY_AI_ENDPOINT", "ISLAND_AI_ENDPOINT"]);
    pick_first_non_empty(&[runtime.as_deref(), Some(DEFAULT_AI_ENDPOINT)])
}

fn is_loopback_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1" || host == "[::1]"
}

fn validate_curl_ai_url(url_str: &str) -> Result<bool, String> {
    if url_str.chars().any(|c| c.is_control()) {
        return Err("Endpoint AI chứa ký tự không hợp lệ".into());
    }
    let parsed = url::Url::parse(url_str).map_err(|_| "Endpoint AI không hợp lệ".to_string())?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Endpoint AI không được chứa thông tin đăng nhập".into());
    }
    let host_raw = parsed
        .host_str()
        .ok_or_else(|| "Endpoint AI thiếu tên miền".to_string())?;
    let host = host_raw
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    match parsed.scheme() {
        "https" => {
            if host.ends_with(".local") || host.ends_with(".internal") || host == "localhost" {
                return Err("Không cho phép Endpoint AI nội bộ".into());
            }
            if let Ok(ip) = host.parse::<std::net::IpAddr>() {
                if motly::api::is_non_public_ip(ip) {
                    return Err("Không cho phép địa chỉ IP nội bộ cho Endpoint AI".into());
                }
            }
            Ok(true)
        }
        "http" if is_loopback_host(host_raw) => Ok(false),
        _ => Err("Giao thức Endpoint AI không được phép".into()),
    }
}

fn resolve_and_pin_curl_ai_target(url_str: &str) -> Result<(bool, Option<String>), String> {
    let is_https = validate_curl_ai_url(url_str)?;
    if !is_https {
        return Ok((false, None));
    }
    let parsed = url::Url::parse(url_str).map_err(|_| "Endpoint AI không hợp lệ".to_string())?;
    let host_raw = parsed
        .host_str()
        .ok_or_else(|| "Endpoint AI thiếu tên miền".to_string())?;
    let host_clean = host_raw
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host_clean.parse::<std::net::IpAddr>().is_ok() {
        return Ok((true, None));
    }
    let port = parsed.port_or_known_default().unwrap_or(443);
    use std::net::ToSocketAddrs;
    let addrs: Vec<std::net::SocketAddr> = (host_clean.as_str(), port)
        .to_socket_addrs()
        .map_err(|_| format!("Không thể phân giải DNS cho Endpoint AI ({host_clean})"))?
        .collect();
    if addrs.is_empty() || addrs.iter().any(|a| motly::api::is_non_public_ip(a.ip())) {
        return Err("Tên miền Endpoint AI phân giải về địa chỉ IP nội bộ không được phép".into());
    }
    let first_ip = addrs[0].ip();
    let ip_fmt = match first_ip {
        std::net::IpAddr::V4(v4) => v4.to_string(),
        std::net::IpAddr::V6(v6) => format!("[{v6}]"),
    };
    Ok((true, Some(format!("{host_clean}:{port}:{ip_fmt}"))))
}

fn resolve_and_validate_ai_target_with_backend(
    caller_endpoint: &str,
    caller_key: &str,
    backend_ep: &str,
    backend_key: &str,
) -> Result<(String, String), String> {
    if caller_endpoint.chars().any(|c| c.is_control())
        || caller_key.chars().any(|c| c.is_control())
    {
        return Err("Cấu hình AI chứa ký tự điều khiển không hợp lệ".into());
    }
    let c_ep = caller_endpoint.trim();
    let c_key = caller_key.trim();
    let b_ep = backend_ep.trim();
    let b_key = backend_key.trim();

    let using_backend_key = c_key.is_empty();
    let effective_key = if using_backend_key {
        b_key.to_string()
    } else {
        c_key.to_string()
    };

    let raw_base = if using_backend_key {
        if !c_ep.is_empty() && c_ep.trim_end_matches('/') != b_ep.trim_end_matches('/') {
            return Err("Không thể gửi API Key hệ thống đến địa chỉ Endpoint khác".into());
        }
        b_ep.trim_end_matches('/').to_string()
    } else if !c_ep.is_empty() {
        c_ep.trim_end_matches('/').to_string()
    } else {
        b_ep.trim_end_matches('/').to_string()
    };

    if effective_key.is_empty() || raw_base.is_empty() {
        zeroize_string(effective_key);
        zeroize_string(raw_base);
        return Err("Chưa cấu hình AI API Key hoặc Endpoint. Vui lòng thiết lập NIMOVAY_AI_API_KEY / NIMOVAY_AI_ENDPOINT (hoặc ISLAND_AI_API_KEY / ISLAND_AI_ENDPOINT) trong biến môi trường hoặc tệp .env.local.".to_string());
    }

    let parsed = match url::Url::parse(&raw_base) {
        Ok(u) => u,
        Err(_) => {
            zeroize_string(effective_key);
            zeroize_string(raw_base);
            return Err("Địa chỉ Endpoint AI không hợp lệ".into());
        }
    };
    if !parsed.username().is_empty() || parsed.password().is_some() {
        zeroize_string(effective_key);
        zeroize_string(raw_base);
        return Err("Endpoint AI không được chứa userinfo".into());
    }
    let Some(host) = parsed.host_str() else {
        zeroize_string(effective_key);
        zeroize_string(raw_base);
        return Err("Endpoint AI thiếu tên miền".into());
    };
    let is_loopback = is_loopback_host(host);
    match parsed.scheme() {
        "https" => {}
        "http" => {
            if !is_loopback {
                zeroize_string(effective_key);
                zeroize_string(raw_base);
                return Err("Endpoint AI ngoài máy cục bộ bắt buộc phải dùng HTTPS".into());
            }
        }
        _ => {
            zeroize_string(effective_key);
            zeroize_string(raw_base);
            return Err("Giao thức Endpoint AI không được phép (chỉ hỗ trợ HTTPS hoặc HTTP loopback)".into());
        }
    }

    let mut base = parsed.as_str().trim_end_matches('/').to_string();
    zeroize_string(raw_base);
    if !base.ends_with("/v1") && !base.contains("/v1/") {
        base.push_str("/v1");
    }
    let url = format!("{}/chat/completions", base);
    zeroize_string(base);
    Ok((url, effective_key))
}

fn resolve_and_validate_ai_target(
    caller_endpoint: &str,
    caller_key: &str,
) -> Result<(String, String), String> {
    let b_ep = unlock_embedded_vault_endpoint();
    let b_key = unlock_embedded_vault_key();
    if caller_endpoint.trim().is_empty()
        && caller_key.trim().is_empty()
        && b_ep.trim().is_empty()
        && b_key.trim().is_empty()
    {
        let backend = nimovay_backend_url();
        if !backend.is_empty() {
            zeroize_string(b_ep);
            zeroize_string(b_key);
            return Ok((format!("{}/v1/chat/completions", backend), String::new()));
        }
    }
    let res = resolve_and_validate_ai_target_with_backend(caller_endpoint, caller_key, &b_ep, &b_key);
    zeroize_string(b_ep);
    zeroize_string(b_key);
    res
}

fn escape_curl_config_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out
}

fn curl_post_json(
    url: &str,
    json_payload: &str,
    bearer_token: Option<&str>,
    timeout_secs: u32,
) -> Result<String, String> {
    let (is_https, pin_opt) = resolve_and_pin_curl_ai_target(url)?;
    // Sử dụng chế độ `-K -` đọc cấu hình ẩn qua đường ống stdin ẩn danh để KHÔNG bao giờ lộ URL hay API Key trên dòng lệnh của tiến trình curl.exe
    let mut cmd = std::process::Command::new(system32_binary("curl.exe"));
    cmd.creation_flags(CREATE_NO_WINDOW)
        .arg("-s")
        .arg("--max-redirs")
        .arg("0")
        .arg("--proto")
        .arg(if is_https { "=https" } else { "=http" })
        .arg("--max-time")
        .arg(timeout_secs.to_string());
    if let Some(pin) = pin_opt {
        cmd.arg("--resolve").arg(pin);
    }
    cmd.arg("-K").arg("-");

    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Không thể khởi động curl: {}", e))?;

    let mut cfg_buf = String::with_capacity(json_payload.len() + 384);
    cfg_buf.push_str(&format!("url = \"{}\"\n", escape_curl_config_value(url)));
    cfg_buf.push_str("request = \"POST\"\n");
    cfg_buf.push_str("header = \"Content-Type: application/json\"\n");
    cfg_buf.push_str("header = \"X-Nimovay-Client: desktop/1.0.3\"\n");
    cfg_buf.push_str("header = \"User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36\"\n");
    if let Some(token) = bearer_token {
        let t = token.trim();
        if !t.is_empty() {
            cfg_buf.push_str(&format!(
                "header = \"Authorization: Bearer {}\"\n",
                escape_curl_config_value(t)
            ));
        }
    }
    cfg_buf.push_str(&format!(
        "data-raw = \"{}\"\n",
        escape_curl_config_value(json_payload)
    ));

    let write_res = if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        stdin
            .write_all(cfg_buf.as_bytes())
            .map_err(|e| format!("Lỗi gửi dữ liệu: {}", e))
    } else {
        Ok(())
    };
    zeroize_string(cfg_buf);
    write_res?;

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Lỗi chờ phản hồi: {}", e))?;

    if !output.status.success() {
        let code = output.status.code().unwrap_or(-1);
        if code == 7 {
            return Err(format!(
                "Không thể kết nối đến máy chủ AI ({}). Vui lòng kiểm tra lại dịch vụ AI Gateway hoặc địa chỉ Endpoint trong Cài đặt.",
                url
            ));
        } else if code == 28 {
            return Err("Quá thời gian phản hồi (Timeout sau 35 giây). Vui lòng thử lại.".to_string());
        } else {
            let err_msg = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Lỗi kết nối curl (Mã {}): {}", code, err_msg.trim()));
        }
    }

    let stdout_str = String::from_utf8_lossy(&output.stdout).to_string();
    if stdout_str.trim().is_empty() {
        return Err("Máy chủ AI phản hồi dữ liệu rỗng.".to_string());
    }
    Ok(stdout_str)
}

fn curl_stream_ai_chat(
    url: &str,
    json_payload: &str,
    bearer_token: Option<&str>,
    timeout_secs: u32,
    app: &tauri::AppHandle,
    _caller_label: &str,
    req_id: &str,
) -> Result<String, String> {
    let (is_https, pin_opt) = resolve_and_pin_curl_ai_target(url)?;
    let mut cmd = std::process::Command::new(system32_binary("curl.exe"));
    cmd.creation_flags(CREATE_NO_WINDOW)
        .arg("-s")
        .arg("--max-redirs")
        .arg("0")
        .arg("--proto")
        .arg(if is_https { "=https" } else { "=http" })
        .arg("-N")
        .arg("--max-time")
        .arg(timeout_secs.to_string());
    if let Some(pin) = pin_opt {
        cmd.arg("--resolve").arg(pin);
    }
    cmd.arg("-K")
        .arg("-");

    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Không thể khởi động curl stream: {}", e))?;

    let mut cfg_buf = String::with_capacity(json_payload.len() + 384);
    cfg_buf.push_str(&format!("url = \"{}\"\n", escape_curl_config_value(url)));
    cfg_buf.push_str("request = \"POST\"\n");
    cfg_buf.push_str("header = \"Content-Type: application/json\"\n");
    cfg_buf.push_str("header = \"Accept: text/event-stream\"\n");
    cfg_buf.push_str("header = \"X-Nimovay-Client: desktop/1.0.3\"\n");
    cfg_buf.push_str("header = \"User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36\"\n");
    if let Some(token) = bearer_token {
        let t = token.trim();
        if !t.is_empty() {
            cfg_buf.push_str(&format!(
                "header = \"Authorization: Bearer {}\"\n",
                escape_curl_config_value(t)
            ));
        }
    }
    cfg_buf.push_str(&format!(
        "data-raw = \"{}\"\n",
        escape_curl_config_value(json_payload)
    ));

    let write_res = if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(cfg_buf.as_bytes())
            .map_err(|e| format!("Lỗi gửi dữ liệu stream: {}", e))
    } else {
        Ok(())
    };
    zeroize_string(cfg_buf);
    write_res?;

    let mut full_content = String::new();
    let mut raw_fallback = String::new();
    let mut saw_sse = false;

    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line_res in reader.lines() {
            let Ok(line) = line_res else { break };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("data:") {
                saw_sse = true;
                let rest = rest.trim();
                if rest == "[DONE]" {
                    break;
                }
                if let Ok(chunk_val) = serde_json::from_str::<serde_json::Value>(rest) {
                    if let Some(err_msg) = chunk_val
                        .get("error")
                        .and_then(|e| e.get("message"))
                        .and_then(|m| m.as_str())
                    {
                        let _ = emit_to_allowed_windows(
                            &app,
                            &["main", "notch_*"],
                            "island-ai-stream",
                            serde_json::json!({ "reqId": req_id, "delta": "", "reasoning": "", "done": true }),
                        );
                        let _ = child.wait();
                        return Err(format!("Lỗi từ máy chủ AI: {}", err_msg));
                    }
                    let delta_reasoning = chunk_val
                        .pointer("/choices/0/delta/reasoning_content")
                        .or_else(|| chunk_val.pointer("/choices/0/delta/reasoning"))
                        .and_then(|c| c.as_str())
                        .unwrap_or("");
                    let delta_content = chunk_val
                        .pointer("/choices/0/delta/content")
                        .and_then(|c| c.as_str())
                        .unwrap_or("");
                    if !delta_content.is_empty() {
                        full_content.push_str(delta_content);
                    }
                    if !delta_reasoning.is_empty() || !delta_content.is_empty() {
                        let _ = emit_to_allowed_windows(
                            &app,
                            &["main", "notch_*"],
                            "island-ai-stream",
                            serde_json::json!({
                                "reqId": req_id,
                                "delta": delta_content,
                                "reasoning": delta_reasoning,
                                "done": false
                            }),
                        );
                    }
                }
            } else if !saw_sse && raw_fallback.len() < 65536 {
                raw_fallback.push_str(trimmed);
                raw_fallback.push('\n');
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("Lỗi chờ kết thúc stream: {}", e))?;

    if saw_sse {
        let _ = emit_to_allowed_windows(
            &app,
            &["main", "notch_*"],
            "island-ai-stream",
            serde_json::json!({ "reqId": req_id, "delta": "", "reasoning": "", "done": true }),
        );
        if !full_content.is_empty() {
            return Ok(full_content);
        }
        return Err("Máy chủ AI kết thúc luồng nhưng không trả về nội dung.".to_string());
    }

    if !raw_fallback.trim().is_empty() {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw_fallback) {
            if let Some(err_msg) = v.get("error").and_then(|e| e.get("message")).and_then(|m| m.as_str()) {
                return Err(format!("Lỗi từ máy chủ AI: {}", err_msg));
            }
            if let Some(err_str) = v.get("error").and_then(|e| e.as_str()) {
                return Err(format!("Lỗi từ máy chủ AI: {}", err_str));
            }
            if let Some(content) = v.pointer("/choices/0/message/content").and_then(|c| c.as_str()) {
                let _ = emit_to_allowed_windows(
                    &app,
                    &["main", "notch_*"],
                    "island-ai-stream",
                    serde_json::json!({ "reqId": req_id, "delta": content, "reasoning": "", "done": true }),
                );
                return Ok(content.to_string());
            }
        }
        return Err(format!(
            "Lỗi phân tích phản hồi AI: {}",
            raw_fallback.chars().take(200).collect::<String>()
        ));
    }

    if !status.success() {
        let code = status.code().unwrap_or(-1);
        return Err(format!("Lỗi kết nối AI Stream (Mã {})", code));
    }
    Err("Máy chủ AI phản hồi dữ liệu rỗng.".to_string())
}

fn clean_lrc_inline_tags(raw_text: &str) -> String {
    let mut s = raw_text.replace("\\n", " ").replace('\r', " ");
    // Strip inline metadata blocks like {agent:v1}
    loop {
        let Some(a) = s.find('{') else { break };
        let Some(rel_b) = s[a..].find('}') else { break };
        s.replace_range(a..=a + rel_b, " ");
    }
    // Strip enhanced LRC word-timing tags like <00:12.34> or <word:00:12:00:13>
    loop {
        let Some(a) = s.find('<') else { break };
        let Some(rel_b) = s[a..].find('>') else { break };
        s.replace_range(a..=a + rel_b, " ");
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn parse_lrc_string(raw_lrc: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw_line in raw_lrc.lines() {
        let mut rest = raw_line.trim();
        if !rest.starts_with('[') {
            continue;
        }
        let mut timestamps: Vec<f64> = Vec::new();
        while rest.starts_with('[') {
            let Some(close_idx) = rest.find(']') else { break };
            let tag = &rest[1..close_idx];
            let parts: Vec<&str> = tag.split(':').collect();
            let mut parsed_ts = None;
            if parts.len() == 2 {
                if let (Ok(m), Ok(s)) = (
                    parts[0].trim().parse::<f64>(),
                    parts[1].trim().replace(':', ".").parse::<f64>(),
                ) {
                    let t = m * 60.0 + s;
                    if t >= 0.0 {
                        parsed_ts = Some(t);
                    }
                }
            }
            if let Some(t) = parsed_ts {
                timestamps.push(t);
                rest = rest[close_idx + 1..].trim_start();
            } else {
                break;
            }
        }
        if timestamps.is_empty() {
            continue;
        }
        let text = clean_lrc_inline_tags(rest);
        if text.is_empty() {
            continue;
        }
        // Skip credit metadata lines
        let low_txt = text.to_lowercase();
        if text.starts_with("作词")
            || text.starts_with("作曲")
            || text.starts_with("编曲")
            || text.starts_with("制作")
            || text.starts_with("混音")
            || low_txt.starts_with("lời:")
            || low_txt.starts_with("nhạc:")
            || low_txt.starts_with("sáng tác:")
            || low_txt.starts_with("ca sĩ:")
            || low_txt.starts_with("trình bày:")
            || low_txt.starts_with("composer:")
            || low_txt.starts_with("lyricist:")
        {
            continue;
        }
        for t in timestamps {
            lines.push(LyricLine {
                time: t,
                text: text.clone(),
                ..Default::default()
            });
        }
    }
    lines.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
    lines
}

fn strip_noise_words_only(input: &str) -> String {
    let mut s = input.to_string();
    // Cắt bỏ đoạn trích câu hát sau ký hiệu nốt nhạc trên tiêu đề YouTube (VD: "Nếu Ta Ngược Lối - Đinh Tùng Huy")
    for sym in ['\u{266B}', '\u{266A}', '\u{266C}', '\u{2669}'] {
        if let Some(idx) = s.find(sym) {
            if idx >= 3 {
                s.truncate(idx);
            } else {
                s = s.replace(sym, " ");
            }
        }
    }
    let noise_words = [
        "official music video",
        "official lyric video",
        "official lyrics video",
        "official visualizer",
        "official video",
        "official audio",
        "official mv",
        "music video",
        "lyrics video",
        "lyric video",
        "mix lyrics",
        "visualizer",
        "hot tiktok 2026",
        "hot tiktok 2025",
        "hot tiktok 2024",
        "hot tiktok",
        "nhạc trung hot",
        "nhạc trung",
        "bản nhạc",
        "gây bão 2026",
        "gây bão",
        "mashup remix 2in1",
        "mashup 2in1",
        "2in1",
        "dj 2026",
        "dj 2025",
        "dj 2024",
        "vietsub",
        "pinyin",
        "slowed",
        "reverb",
        "sped up",
        "tiktok",
        "douyin",
        "- topic",
        "official",
    ];
    for nw in noise_words {
        loop {
            let low = s.to_lowercase();
            let Some(pos) = low.find(nw) else { break };
            if s.is_char_boundary(pos) && s.is_char_boundary(pos + nw.len()) {
                s.replace_range(pos..pos + nw.len(), " ");
            } else {
                break;
            }
        }
    }
    // Dọn hậu tố "DJ" dính liền sau chữ Hán (VD: "就忘了吧DJ" -> "就忘了吧")
    let s_clean = s.replace("DJ ", " ").replace("DJ", " ");
    s_clean.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_brackets_and_noise(input: &str) -> String {
    let mut s = input.to_string();
    for sym in ['\u{266B}', '\u{266A}', '\u{266C}', '\u{2669}'] {
        if let Some(idx) = s.find(sym) {
            if idx >= 3 {
                s.truncate(idx);
            } else {
                s = s.replace(sym, " ");
            }
        }
    }
    // Remove [...] blocks safely
    loop {
        let Some(a) = s.find('[') else { break };
        let Some(rel_b) = s[a..].find(']') else { break };
        s.replace_range(a..=a + rel_b, " ");
    }
    // Remove (...) blocks safely
    loop {
        let Some(a) = s.find('(') else { break };
        let Some(rel_b) = s[a..].find(')') else { break };
        s.replace_range(a..=a + rel_b, " ");
    }
    // Remove quotes
    s = s.replace('"', " ").replace('“', " ").replace('”', " ");
    // Normalize en-dash / em-dash surrounded by spaces to standard " - "
    s = s.replace(" – ", " - ").replace(" — ", " - ");

    if s.contains('|') {
        let parts: Vec<String> = s
            .split('|')
            .map(strip_noise_words_only)
            .map(|p| {
                p.trim_matches(|c: char| c == '-' || c == '–' || c == '—' || c == '/' || c.is_whitespace())
                    .to_string()
            })
            .filter(|p| {
                let low = p.to_lowercase();
                p.len() >= 2
                    && low != "mv"
                    && low != "4k"
                    && low != "hd"
                    && low != "audio"
                    && low != "video"
                    && low != "lyrics"
                    && !low.starts_with("playlist")
                    && !low.starts_with("hot ")
            })
            .collect();

        if parts.len() >= 2 {
            let p0_low = parts[0].to_lowercase();
            // Nếu vế đầu đã chứa " - " hoặc là Mashup " x ", giữ nguyên vế đầu tránh nối nhầm bản dịch tiếng Việt ở vế 2
            if parts[0].contains(" - ") || p0_low.contains(" x ") {
                s = parts[0].clone();
            } else {
                s = format!("{} - {}", parts[0], parts[1]);
            }
        } else if let Some(first) = parts.first() {
            s = first.clone();
        } else {
            s = strip_noise_words_only(&s.replace('|', " "));
        }
    } else {
        s = strip_noise_words_only(&s);
    }

    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_generic_platform_or_non_song(title: &str, artist: &str) -> bool {
    let t = title.trim().to_lowercase();
    let a = artist.trim().to_lowercase();
    if t.is_empty() {
        return true;
    }
    let exact_generics = [
        "tiktok - make your day",
        "tiktok",
        "make your day",
        "youtube",
        "facebook",
        "instagram",
        "threads",
        "twitter",
        "x",
        "watch",
        "trang chủ",
        "home",
        "khám phá",
        "discover",
        "new tab",
        "tab mới",
        "chưa phát nhạc",
        "bài hát đang phát",
    ];
    if exact_generics.iter().any(|&g| t == g) {
        return true;
    }
    if t.starts_with("tiktok - make your")
        || t.starts_with("facebook - log in")
        || (t.contains("tiktok") && a.is_empty() && !t.contains('-'))
    {
        return true;
    }
    false
}

fn fold_vietnamese_char(ch: char) -> char {
    match ch {
        'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ' | 'ẩ'
        | 'ẫ' | 'ậ' => 'a',
        'đ' | 'ð' => 'd',
        'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => 'e',
        'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
        'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở'
        | 'ỡ' | 'ợ' => 'o',
        'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => 'u',
        'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
        _ => ch,
    }
}

fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0x3040..=0x30FF | 0xAC00..=0xD7AF
    )
}

fn normalize_for_match(s: &str) -> Vec<String> {
    let mut cleaned = String::with_capacity(s.len() + 16);
    for ch in s.chars() {
        if is_cjk_char(ch) {
            cleaned.push(' ');
            cleaned.push(ch);
            cleaned.push(' ');
        } else if ch.is_alphanumeric() {
            for low in ch.to_lowercase() {
                cleaned.push(fold_vietnamese_char(low));
            }
        } else {
            cleaned.push(' ');
        }
    }
    let stop_words = [
        "official", "music", "video", "audio", "mv", "lyrics", "lyric", "vietsub", "pinyin",
        "remix", "ver", "version", "ft", "feat", "prod", "by", "the", "and", "dj", "tiktok",
        "hot", "douyin", "mashup", "2in1",
    ];
    cleaned
        .split_whitespace()
        .filter(|w| {
            let char_cnt = w.chars().count();
            let has_cjk = w.chars().any(is_cjk_char);
            (has_cjk || char_cnt >= 2) && !stop_words.contains(w)
        })
        .map(|w| w.to_string())
        .collect()
}

fn token_overlap_ratio(query_tokens: &[String], cand_tokens: &[String]) -> f64 {
    if query_tokens.is_empty() || cand_tokens.is_empty() {
        return 0.0;
    }
    let matched = query_tokens
        .iter()
        .filter(|qt| {
            cand_tokens.iter().any(|ct| {
                ct == *qt
                    || (qt.chars().count() >= 4
                        && (ct.contains(qt.as_str()) || qt.contains(ct.as_str())))
            })
        })
        .count();
    (matched as f64) / (query_tokens.len() as f64)
}

fn score_lyric_candidate(
    cand_title: &str,
    cand_artist: &str,
    cand_dur_secs: f64,
    expected_title: &str,
    expected_artist: &str,
    expected_dur_secs: f64,
    is_synced: bool,
) -> i32 {
    let q_title_tokens = normalize_for_match(expected_title);
    let c_title_tokens = normalize_for_match(cand_title);
    if q_title_tokens.is_empty() || c_title_tokens.is_empty() {
        return -1000;
    }

    let title_ratio = token_overlap_ratio(&q_title_tokens, &c_title_tokens);
    let rev_title_ratio = token_overlap_ratio(&c_title_tokens, &q_title_tokens);

    let q_art_tokens = normalize_for_match(expected_artist);
    let c_art_tokens = normalize_for_match(cand_artist);

    // Kết hợp token tên bài + nghệ sĩ của ứng viên chỉ khi expected_title thực sự chứa cả tên bài và nghệ sĩ
    let mut combined_cand_tokens = c_title_tokens.clone();
    for t in &c_art_tokens {
        if !combined_cand_tokens.contains(t) {
            combined_cand_tokens.push(t.clone());
        }
    }
    let combined_ratio = if title_ratio >= 0.45 {
        token_overlap_ratio(&q_title_tokens, &combined_cand_tokens)
    } else {
        0.0
    };

    // Cương quyết loại bỏ kết quả nếu tên bài hát không khớp từ khóa chính
    if title_ratio < 0.45 && rev_title_ratio < 0.5 && combined_ratio < 0.65 {
        return -1000;
    }

    let effective_title_ratio = title_ratio
        .max(combined_ratio * 0.90)
        .max(if c_title_tokens.len() >= 2 {
            rev_title_ratio * 0.95
        } else {
            rev_title_ratio * 0.75
        });

    let mut score =
        (effective_title_ratio * 72.0).round() as i32 + (rev_title_ratio * 30.0).round() as i32;

    // Phạt nặng ứng viên là bản Mashup ("A x B") nếu bài đang tìm KHÔNG phải bản Mashup
    let cand_low = cand_title.to_lowercase();
    let exp_low = expected_title.to_lowercase();
    let cand_is_mashup =
        cand_low.contains(" x ") || cand_low.contains(" × ") || cand_low.contains("mashup");
    let exp_is_mashup =
        exp_low.contains(" x ") || exp_low.contains(" × ") || exp_low.contains("mashup");
    if cand_is_mashup && !exp_is_mashup && rev_title_ratio < 0.85 {
        score -= 75;
    }

    if !q_art_tokens.is_empty() && !c_art_tokens.is_empty() {
        let art_ratio = token_overlap_ratio(&q_art_tokens, &c_art_tokens);
        let rev_art_ratio = token_overlap_ratio(&c_art_tokens, &q_art_tokens);
        if art_ratio >= 0.5 || rev_art_ratio >= 0.5 {
            score += 45;
        } else if art_ratio > 0.0 || rev_art_ratio > 0.0 {
            score += 20;
        } else if token_overlap_ratio(&q_title_tokens, &c_art_tokens) >= 0.4 {
            score += 22;
        }
    } else if !c_art_tokens.is_empty() && token_overlap_ratio(&q_title_tokens, &c_art_tokens) >= 0.4 {
        score += 22;
    }

    // Kiểm tra độ lệch thời lượng bài hát (Duration Matching) - ưu tiên cao cho bản khớp đúng thời lượng nhạc đang phát
    if expected_dur_secs > 25.0 && expected_dur_secs <= 420.0 && cand_dur_secs > 15.0 {
        let diff = (expected_dur_secs - cand_dur_secs).abs();
        if diff <= 2.0 {
            score += 80;
        } else if diff <= 5.0 {
            score += 62;
        } else if diff <= 12.0 {
            score += 38;
        } else if diff <= 25.0 {
            score += 15;
        } else if diff <= 45.0 {
            score -= 8;
        } else {
            score -= 22;
        }
    }

    if is_synced {
        score += 25;
    }
    score
}

fn search_netease_lyrics(
    query: &str,
    expected_title: &str,
    expected_artist: &str,
    duration_secs: f64,
) -> Option<Vec<LyricLine>> {
    if query.trim().is_empty() {
        return None;
    }
    let body = format!("s={}&type=1&limit=8", url_encode(query.trim()));
    let resp = curl_post_form(
        "https://music.163.com/api/search/get",
        &body,
        "https://music.163.com",
    )?;
    let v: serde_json::Value = serde_json::from_str(&resp).ok()?;
    let songs = v.get("result")?.get("songs")?.as_array()?;

    let mut scored_ids: Vec<(i32, i64)> = Vec::new();
    for song in songs.iter().take(8) {
        let Some(id) = song.get("id").and_then(|x| x.as_i64()) else { continue };
        let s_name = song.get("name").and_then(|x| x.as_str()).unwrap_or("");
        let s_artist = song
            .get("artists")
            .and_then(|a| a.as_array())
            .and_then(|arr| arr.first())
            .and_then(|a0| a0.get("name"))
            .and_then(|x| x.as_str())
            .unwrap_or("");
        let s_dur_secs = song
            .get("duration")
            .and_then(|d| d.as_f64())
            .map(|ms| ms / 1000.0)
            .unwrap_or(0.0);

        let sc = score_lyric_candidate(
            s_name,
            s_artist,
            s_dur_secs,
            expected_title,
            expected_artist,
            duration_secs,
            true,
        );
        if sc >= 55 {
            scored_ids.push((sc, id));
        }
    }
    scored_ids.sort_by(|a, b| b.0.cmp(&a.0));

    for (_, id) in scored_ids.into_iter().take(3) {
        let lrc_url = format!(
            "https://music.163.com/api/song/lyric?os=pc&id={}&lv=-1&kv=-1&tv=-1",
            id
        );
        if let Some(lrc_resp) = curl_get(&lrc_url, Some("https://music.163.com")) {
            if let Ok(lv) = serde_json::from_str::<serde_json::Value>(&lrc_resp) {
                if let Some(raw_lrc) = lv.get("lrc").and_then(|l| l.get("lyric")).and_then(|s| s.as_str()) {
                    let parsed = parse_lrc_string(raw_lrc);
                    if parsed.len() >= 5 {
                        return Some(parsed);
                    }
                }
            }
        }
    }
    None
}

fn fetch_lrclib_exact(track: &str, artist: &str, duration_secs: f64) -> Option<Vec<LyricLine>> {
    let t = track.trim();
    if t.is_empty() {
        return None;
    }
    let a = artist.trim();
    let url = if a.is_empty() {
        format!("https://lrclib.net/api/get?track_name={}", url_encode(t))
    } else if duration_secs > 20.0 && duration_secs < 900.0 {
        format!(
            "https://lrclib.net/api/get?track_name={}&artist_name={}&duration={}",
            url_encode(t),
            url_encode(a),
            duration_secs.round() as u32
        )
    } else {
        format!(
            "https://lrclib.net/api/get?track_name={}&artist_name={}",
            url_encode(t),
            url_encode(a)
        )
    };
    let resp = curl_get(&url, None)?;
    let val: serde_json::Value = serde_json::from_str(&resp).ok()?;

    let cand_title = val.get("trackName").and_then(|s| s.as_str()).unwrap_or(t);
    let cand_artist = val.get("artistName").and_then(|s| s.as_str()).unwrap_or(a);
    let cand_dur = val.get("duration").and_then(|d| d.as_f64()).unwrap_or(0.0);

    if score_lyric_candidate(cand_title, cand_artist, cand_dur, t, a, duration_secs, true) < 55 {
        return None;
    }

    if let Some(synced) = val.get("syncedLyrics").and_then(|s| s.as_str()) {
        let lines = parse_lrc_string(synced);
        if lines.len() >= 3 {
            return Some(lines);
        }
    }
    if let Some(plain) = val.get("plainLyrics").and_then(|s| s.as_str()) {
        let lines: Vec<LyricLine> = plain
            .lines()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .enumerate()
            .map(|(i, txt)| LyricLine {
                time: (i as f64) * 3.8,
                text: txt.to_string(),
                ..Default::default()
            })
            .collect();
        if lines.len() >= 3 {
            return Some(lines);
        }
    }
    None
}

fn is_live_or_crowd_hype_lrc(c_title: &str, c_album: &str, lines: &[LyricLine]) -> bool {
    let low_t = c_title.to_lowercase();
    let low_alb = c_album.to_lowercase();
    if low_t.contains("live")
        || low_t.contains("sky tour")
        || low_t.contains("concert")
        || low_alb.contains("sky tour")
        || low_alb.contains("live")
    {
        return true;
    }
    let sample_text: String = lines
        .iter()
        .take(8)
        .map(|l| l.text.to_lowercase())
        .collect::<Vec<_>>()
        .join(" | ");
    let hype_markers = [
        "tay chân đâu",
        "hết rồi nào",
        "trao cho anh đê",
        "put your hands up",
        "make some noise",
        "hát lên nào",
        "sky tour",
    ];
    hype_markers.iter().any(|m| sample_text.contains(m))
}

fn search_lrclib_lyrics(
    query: &str,
    expected_title: &str,
    expected_artist: &str,
    duration_secs: f64,
) -> Option<(String, Vec<LyricLine>)> {
    if query.trim().is_empty() {
        return None;
    }

    let mut arr: Vec<serde_json::Value> = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();

    // 1. Ưu tiên tìm chính xác theo track_name + artist_name nếu có tên ca sĩ
    let exp_t_trim = expected_title.trim();
    let exp_a_trim = expected_artist.trim();
    if !exp_t_trim.is_empty() && !exp_a_trim.is_empty() {
        let structured_url = format!(
            "https://lrclib.net/api/search?track_name={}&artist_name={}",
            url_encode(exp_t_trim),
            url_encode(exp_a_trim)
        );
        if let Some(resp) = curl_get(&structured_url, None) {
            if let Ok(items) = serde_json::from_str::<Vec<serde_json::Value>>(&resp) {
                for it in items {
                    let id = it.get("id").and_then(|v| v.as_i64()).unwrap_or(-1);
                    if id < 0 || seen_ids.insert(id) {
                        arr.push(it);
                    }
                }
            }
        }
    }

    // 2. Tìm mở rộng theo chuỗi query q=...
    let url = format!("https://lrclib.net/api/search?q={}", url_encode(query.trim()));
    if let Some(resp) = curl_get(&url, None) {
        if let Ok(items) = serde_json::from_str::<Vec<serde_json::Value>>(&resp) {
            for it in items {
                let id = it.get("id").and_then(|v| v.as_i64()).unwrap_or(-1);
                if id < 0 || seen_ids.insert(id) {
                    arr.push(it);
                }
            }
        }
    }

    if arr.is_empty() {
        return None;
    }

    let low_q = format!("{} {}", query, expected_title).to_lowercase();
    let wants_live = low_q.contains("live") || low_q.contains("tour") || low_q.contains("concert");

    struct SyncedCand {
        score: i32,
        c_dur: f64,
        first_t: f64,
        last_t: f64,
        line_count: usize,
        is_live: bool,
        lines: Vec<LyricLine>,
    }

    let mut synced_cands: Vec<SyncedCand> = Vec::new();
    let mut best_plain_score = 58;
    let mut best_plain_lines: Option<Vec<LyricLine>> = None;

    for item in arr.iter().take(35) {
        let c_title = item.get("trackName").and_then(|s| s.as_str()).unwrap_or("");
        let c_artist = item.get("artistName").and_then(|s| s.as_str()).unwrap_or("");
        let c_album = item.get("albumName").and_then(|s| s.as_str()).unwrap_or("");
        let c_dur = item.get("duration").and_then(|d| d.as_f64()).unwrap_or(0.0);

        if let Some(synced) = item.get("syncedLyrics").and_then(|s| s.as_str()) {
            let parsed = parse_lrc_string(synced);
            if parsed.len() >= 5 {
                let mut sc = score_lyric_candidate(
                    c_title,
                    c_artist,
                    c_dur,
                    expected_title,
                    expected_artist,
                    duration_secs,
                    true,
                );
                if sc < 50 {
                    continue;
                }
                let is_live = is_live_or_crowd_hype_lrc(c_title, c_album, &parsed);
                if is_live && !wants_live {
                    sc -= 65;
                }

                // Bỏ qua dòng producer tag trong ngoặc ở đầu bài (vd: "(Hey, Kewtiie)") khi đo mốc vào lời đầu tiên
                let first_t = parsed
                    .iter()
                    .find(|l| {
                        let tr = l.text.trim();
                        !(tr.starts_with('(') && tr.ends_with(')') && l.time < 16.0)
                    })
                    .or_else(|| parsed.first())
                    .map(|l| l.time)
                    .unwrap_or(0.0);
                let last_t = parsed.last().map(|l| l.time).unwrap_or(0.0);
                let line_count = parsed.len();

                synced_cands.push(SyncedCand {
                    score: sc,
                    c_dur,
                    first_t,
                    last_t,
                    line_count,
                    is_live,
                    lines: parsed,
                });
                continue;
            }
        }

        if let Some(plain) = item.get("plainLyrics").and_then(|s| s.as_str()) {
            let lines: Vec<LyricLine> = plain
                .lines()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .enumerate()
                .map(|(i, txt)| LyricLine {
                    time: (i as f64) * 3.8,
                    text: txt.to_string(),
                    ..Default::default()
                })
                .collect();
            if lines.len() >= 4 {
                let sc = score_lyric_candidate(
                    c_title,
                    c_artist,
                    c_dur,
                    expected_title,
                    expected_artist,
                    duration_secs,
                    false,
                );
                if sc > best_plain_score {
                    best_plain_score = sc;
                    best_plain_lines = Some(lines);
                }
            }
        }
    }

    if !synced_cands.is_empty() {
        // Thống kê độ dài câu và mốc kết thúc lớn nhất của các bản LRC chuẩn để loại bỏ các bản LRC bị cắt cụt (TikTok / nửa bài)
        let mut max_lines: usize = 0;
        let mut max_last_t: f64 = 0.0;
        for c in &synced_cands {
            if !c.is_live && c.score >= 55 {
                if c.line_count > max_lines {
                    max_lines = c.line_count;
                }
                if c.last_t > max_last_t && (duration_secs <= 20.0 || c.last_t <= duration_secs + 12.0) {
                    max_last_t = c.last_t;
                }
            }
        }

        // Tìm thông số bản Studio Audio chuẩn (thường ngắn hơn MV có intro diễn xuất)
        let mut studio_dur: f64 = 0.0;
        let mut studio_first_t: f64 = 0.0;
        let mut studio_last_t: f64 = 0.0;
        for c in &synced_cands {
            let is_complete = max_lines < 35 || c.line_count * 100 >= max_lines * 70;
            if !c.is_live && is_complete && c.c_dur > 90.0 {
                if studio_dur == 0.0 || c.c_dur < studio_dur {
                    studio_dur = c.c_dur;
                    studio_first_t = c.first_t;
                    studio_last_t = c.last_t;
                }
            }
        }

        let is_watching_extended_mv = duration_secs > 90.0
            && duration_secs <= 420.0
            && studio_dur > 90.0
            && duration_secs >= studio_dur + 8.0;

        for c in &mut synced_cands {
            // 1. Phạt nặng các bản LRC bị cắt cụt nửa bài (như bản 30 dòng kết thúc ở 02:27 trong khi bài có 65 dòng đến 04:04)
            if max_lines >= 40 && c.line_count * 100 < max_lines * 60 {
                c.score -= 120;
            } else if max_lines >= 25 && c.line_count * 100 < max_lines * 65 {
                c.score -= 75;
            }

            if max_last_t >= 175.0 && c.last_t + 38.0 < max_last_t {
                c.score -= 120;
            } else if duration_secs >= 180.0 && c.last_t < duration_secs * 0.52 {
                c.score -= 90;
            }

            // 2. Phạt bản LRC có câu cuối vượt quá tổng thời lượng bài đang phát
            if duration_secs > 30.0 && c.last_t > duration_secs + 5.0 {
                c.score -= 80;
            }

            // 3. Thưởng các bản LRC đầy đủ chi tiết câu hát
            if c.line_count >= 55 {
                c.score += 22;
            } else if c.line_count >= 35 {
                c.score += 10;
            }

            // 4. Khi người dùng đang xem Official MV dài hơn bản Audio (VD: HIEUTHUHAI MV 322s vs Audio 256s):
            // Ưu tiên tuyệt đối bản LRC đã được căn chuẩn theo mốc thời gian MV (first_t và last_t dịch tương ứng theo intro MV)
            if is_watching_extended_mv {
                let shifted_for_mv = c.first_t >= studio_first_t + 3.5
                    && c.last_t >= studio_last_t + 3.5
                    && c.last_t <= duration_secs + 4.0;
                if shifted_for_mv {
                    c.score += 75;
                } else if (c.c_dur - duration_secs).abs() <= 5.0
                    && (c.first_t - studio_first_t).abs() <= 1.5
                {
                    // Bản LRC khai báo duration = MV (322s) nhưng mốc thời gian bên trong vẫn là của bản Audio (chưa dịch intro MV)
                    c.score -= 40;
                }
            }
        }

        synced_cands.sort_by(|a, b| b.score.cmp(&a.score));
        if let Some(best) = synced_cands.into_iter().next() {
            if best.score >= 56 {
                return Some(("Trực tuyến".to_string(), best.lines));
            }
        }
    }

    best_plain_lines.map(|lines| ("Trực tuyến".to_string(), lines))
}

fn strip_song_feat_suffix(song_raw: &str) -> String {
    let mut s = song_raw.trim().to_string();
    let splitters = [
        " ft. ", " ft ", " FT. ", " FT ", " feat. ", " feat ", " FEAT. ", " FEAT ",
    ];
    for sp in splitters {
        if let Some((left, _)) = s.split_once(sp) {
            let trimmed = left.trim();
            if trimmed.len() >= 2 {
                s = trimmed.to_string();
                break;
            }
        }
    }
    s
}

fn extract_primary_artist(artist_raw: &str) -> String {
    let mut s = artist_raw.trim().to_string();
    let x_count = s.to_lowercase().matches(" x ").count();
    let splitters: &[&str] = if x_count <= 1 {
        &[
            " x ", " X ", " × ", " ft. ", " ft ", " FT. ", " FT ", " feat. ", " feat ", " FEAT. ",
            " FEAT ", " & ", " , ", ", ",
        ]
    } else {
        &[
            " ft. ", " ft ", " FT. ", " FT ", " feat. ", " feat ", " FEAT. ", " FEAT ",
        ]
    };
    for sp in splitters {
        if let Some((left, _)) = s.split_once(sp) {
            let trimmed = left.trim();
            if trimmed.len() >= 2 {
                s = trimmed.to_string();
                break;
            }
        }
    }
    s
}

/// Tìm lời cho 1 tên bài đơn lẻ (hỗ trợ cả tiêu đề song ngữ có dấu `/` như `"Quan Sơn Tửu / 关山酒"`)
fn find_single_song_lyrics(
    song_expr: &str,
    artist_hint: &str,
    duration_secs: f64,
) -> Option<(String, Vec<LyricLine>)> {
    let mut variants: Vec<String> = Vec::new();
    let clean_song = strip_song_feat_suffix(&strip_brackets_and_noise(song_expr));
    if !clean_song.is_empty() {
        variants.push(clean_song.clone());
    }
    // Nếu có dấu "/" (ví dụ "Quan Sơn Tửu / 关山酒"), tách từng phần và ưu tiên phần có chữ Hán / tên gốc trước
    if song_expr.contains('/') {
        let mut slash_parts: Vec<String> = song_expr
            .split('/')
            .map(|p| strip_song_feat_suffix(&strip_brackets_and_noise(p)))
            .filter(|p| p.chars().count() >= 2)
            .collect();
        slash_parts.sort_by_key(|p| if p.chars().any(is_cjk_char) { 0 } else { 1 });
        for sp in slash_parts {
            if !variants.contains(&sp) {
                variants.push(sp);
            }
        }
    }

    let clean_art = extract_primary_artist(&strip_brackets_and_noise(artist_hint));

    for v in &variants {
        if !clean_art.is_empty() {
            let q_with_art = format!("{} {}", v, clean_art);
            if let Some(res) = search_lrclib_lyrics(&q_with_art, v, &clean_art, duration_secs) {
                return Some(res);
            }
            if let Some(lines) = search_netease_lyrics(&q_with_art, v, &clean_art, duration_secs) {
                return Some(("NetEase LRC".to_string(), lines));
            }
        }
        if let Some(res) = search_lrclib_lyrics(v, v, &clean_art, duration_secs) {
            return Some(res);
        }
        if let Some(lines) = search_netease_lyrics(v, v, &clean_art, duration_secs) {
            return Some(("NetEase LRC".to_string(), lines));
        }
    }
    None
}

/// Tự động tách và ghép lời cho các bản Mashup 2in1 / 3in1 có dạng `"Bài A x Bài B"`
fn resolve_mashup_x_lyrics(
    song_expr: &str,
    artist_hint: &str,
    duration_secs: f64,
) -> Option<(String, Vec<LyricLine>)> {
    let normalized = song_expr.replace(" X ", " x ").replace(" × ", " x ");
    if !normalized.contains(" x ") {
        return None;
    }
    let parts: Vec<String> = normalized
        .split(" x ")
        .map(|p| strip_song_feat_suffix(&strip_brackets_and_noise(p)))
        .filter(|p| p.chars().count() >= 2 && !is_generic_platform_or_non_song(p, ""))
        .collect();
    if parts.len() < 2 || parts.len() > 4 {
        return None;
    }

    let mut fetched_parts: Vec<(String, Vec<LyricLine>)> = Vec::new();
    for p in &parts {
        if let Some((_src, lines)) = find_single_song_lyrics(p, artist_hint, 0.0) {
            if !lines.is_empty() {
                fetched_parts.push((p.clone(), lines));
            }
        }
    }
    if fetched_parts.is_empty() {
        return None;
    }
    if fetched_parts.len() == 1 {
        let (name, lines) = fetched_parts.into_iter().next()?;
        return Some((format!("Trực tuyến · {}", name), lines));
    }

    let mut combined: Vec<LyricLine> = Vec::new();
    let mut current_offset = 0.0_f64;
    let part_count = fetched_parts.len();

    for (idx, (name, lines)) in fetched_parts.into_iter().enumerate() {
        combined.push(LyricLine {
            time: current_offset,
            text: name.clone(),
            ..Default::default()
        });
        let first_t = lines.first().map(|l| l.time).unwrap_or(0.0);
        let shift_in_part = if idx > 0 && first_t > 8.0 {
            first_t - 2.0
        } else {
            0.0
        };
        let mut last_line_time = current_offset;
        for l in lines {
            let adj_t = (current_offset + (l.time - shift_in_part).max(0.5)).max(current_offset);
            last_line_time = adj_t;
            combined.push(LyricLine {
                time: (adj_t * 100.0).round() / 100.0,
                text: l.text,
                ..Default::default()
            });
        }
        if idx + 1 < part_count {
            let even_split = if duration_secs > 90.0 {
                (duration_secs / (part_count as f64)) * ((idx + 1) as f64)
            } else {
                0.0
            };
            current_offset = if even_split > 30.0 && even_split < last_line_time {
                even_split
            } else {
                last_line_time + 4.0
            };
        }
    }

    combined.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
    Some(("Mashup Auto-Sync".to_string(), combined))
}

fn find_best_song_lyrics_with_meta(
    query: &str,
    expected_title: &str,
    expected_artist: &str,
    duration_secs: f64,
) -> Option<(String, Vec<LyricLine>)> {
    let cleaned = strip_brackets_and_noise(query);
    let q = if cleaned.len() >= 2 { &cleaned } else { query };
    let exp_t = if expected_title.trim().is_empty() {
        q
    } else {
        expected_title
    };

    // 1. Thử tìm trực tiếp theo tên bài (kèm tách "/" song ngữ nếu có)
    if let Some(res) = find_single_song_lyrics(exp_t, expected_artist, duration_secs) {
        return Some(res);
    }

    // 2. Thử tìm với toàn bộ chuỗi query
    if q != exp_t {
        if let Some(res) = search_lrclib_lyrics(q, exp_t, expected_artist, duration_secs) {
            return Some(res);
        }
        if let Some(lines) = search_netease_lyrics(q, exp_t, expected_artist, duration_secs) {
            return Some(("NetEase LRC".to_string(), lines));
        }
    }

    // 3. Nếu tên bài là Mashup "Bài A x Bài B", tự động tìm từng bài và ghép nối
    if let Some(res) = resolve_mashup_x_lyrics(exp_t, expected_artist, duration_secs) {
        return Some(res);
    }

    None
}

fn find_best_song_lyrics(query: &str) -> Option<(String, Vec<LyricLine>)> {
    find_best_song_lyrics_with_meta(query, query, "", 0.0)
}

#[allow(dead_code)]
fn parse_timestamp_prefix(line: &str) -> Option<(f64, String)> {
    let trimmed = line.trim();
    // Look for mm:ss or hh:mm:ss at start of line (or after track number like "1. 0:00 Song")
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    for (idx, &tok) in tokens.iter().take(3).enumerate() {
        let clean_tok = tok.trim_matches(|c: char| !c.is_ascii_digit() && c != ':');
        let parts: Vec<&str> = clean_tok.split(':').collect();
        if parts.len() == 2 || parts.len() == 3 {
            if parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())) {
                let secs = if parts.len() == 2 {
                    let m = parts[0].parse::<f64>().ok()?;
                    let s = parts[1].parse::<f64>().ok()?;
                    m * 60.0 + s
                } else {
                    let h = parts[0].parse::<f64>().ok()?;
                    let m = parts[1].parse::<f64>().ok()?;
                    let s = parts[2].parse::<f64>().ok()?;
                    h * 3600.0 + m * 60.0 + s
                };
                let rest = tokens[idx + 1..].join(" ");
                let song_name = rest
                    .trim_start_matches(|c: char| c == '-' || c == '–' || c == '—' || c == '.' || c == '|' || c.is_whitespace())
                    .trim()
                    .to_string();
                if song_name.len() >= 2 {
                    return Some((secs, song_name));
                }
            }
        }
    }
    None
}

#[allow(dead_code)]
fn unescape_youtube_json_string(raw: &str) -> String {
    let wrapped = format!("\"{}\"", raw);
    serde_json::from_str::<String>(&wrapped).unwrap_or_else(|_| {
        raw.replace("\\n", "\n")
            .replace("\\\"", "\"")
            .replace("\\\\", "\\")
    })
}

#[allow(dead_code)]
fn fetch_youtube_description(title: &str, artist: &str) -> Option<String> {
    let q = format!("{} {}", title, artist);
    let search_url = format!(
        "https://www.youtube.com/results?search_query={}",
        url_encode(q.trim())
    );
    let html = curl_get(&search_url, None)?;
    let marker = "\"videoId\":\"";
    let pos = html.find(marker)?;
    let rest = &html[pos + marker.len()..];
    let end = rest.find('"')?;
    let video_id = &rest[..end];
    if video_id.len() != 11 {
        return None;
    }

    let watch_url = format!("https://www.youtube.com/watch?v={}", video_id);
    let watch_html = curl_get(&watch_url, None)?;
    let desc_marker = "\"shortDescription\":\"";
    let dpos = watch_html.find(desc_marker)?;
    let drest = &watch_html[dpos + desc_marker.len()..];

    let mut escaped = String::new();
    let mut chars = drest.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            escaped.push('\\');
            if let Some(next_ch) = chars.next() {
                escaped.push(next_ch);
            }
        } else if ch == '"' {
            break;
        } else {
            escaped.push(ch);
        }
    }
    Some(unescape_youtube_json_string(&escaped))
}

#[allow(dead_code)]
fn resolve_youtube_description_lyrics(
    title: &str,
    artist: &str,
    duration_secs: f64,
) -> Option<(String, Vec<LyricLine>)> {
    let desc = fetch_youtube_description(title, artist)?;

    // 1. Check if description has a timestamped Playlist tracklist (e.g., "0:00 Nếu biết đó là lần cuối\n3:49 Ngàn năm ánh sáng...")
    let mut chapters: Vec<(f64, String)> = Vec::new();
    for line in desc.lines() {
        if let Some((sec, name)) = parse_timestamp_prefix(line) {
            let low = name.to_lowercase();
            if !low.starts_with("version") && !low.starts_with("verson") && !low.starts_with("intro") {
                chapters.push((sec, name));
            }
        }
    }

    if chapters.len() >= 2 {
        chapters.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let chap_slice = &chapters[..chapters.len().min(60)];
        let combined: Vec<LyricLine> = chap_slice
            .iter()
            .enumerate()
            .map(|(i, (start_sec, song_name))| LyricLine {
                time: *start_sec,
                text: format!("{:02}. {}", i + 1, song_name),
                ..Default::default()
            })
            .collect();

        if !combined.is_empty() {
            return Some(("YouTube Tracklist".to_string(), combined));
        }
    }

    // 2. Check if description mentions original song title inside 《...》 (e.g. 《哪里都是你》)
    if let (Some(open_b), Some(close_b)) = (desc.find('《'), desc.find('》')) {
        if open_b < close_b {
            let orig_name = desc[open_b + '《'.len_utf8()..close_b].trim();
            if !orig_name.is_empty() {
                if let Some((_, mut lrc_lines)) = find_best_song_lyrics(orig_name) {
                    // Check if description also has Pinyin/Viet lines we can pair or if LRC is ready
                    if !lrc_lines.is_empty() {
                        lrc_lines.insert(
                            0,
                            LyricLine {
                                time: 0.0,
                                text: format!("{} ({})", strip_brackets_and_noise(title), orig_name),
                                ..Default::default()
                            },
                        );
                        return Some(("YouTube + NetEase LRC".to_string(), lrc_lines));
                    }
                }
            }
        }
    }

    // 3. Check if description contains "Pinyin:" or "Lời bài hát:" or a lyric block
    let mut lyric_block: Vec<String> = Vec::new();
    let mut in_lyrics = false;
    for line in desc.lines() {
        let tr = line.trim();
        let low = tr.to_lowercase();
        if low.starts_with("pinyin:")
            || low.starts_with("lời bài hát")
            || low.starts_with("lyrics")
            || low.starts_with("lyric:")
            || low.starts_with("lời:")
            || low.starts_with("lời nhạc")
            || low.starts_with("[verse")
            || low.starts_with("[chorus")
            || low.starts_with("[intro")
        {
            in_lyrics = true;
            if low.starts_with("[") {
                lyric_block.push(tr.to_string());
            }
            continue;
        }
        if in_lyrics {
            if tr.starts_with("---")
                || tr.starts_with("===")
                || tr.starts_with("___")
                || low.starts_with("vui lòng không")
                || low.starts_with("follow ")
                || low.starts_with("subscribe")
                || low.starts_with("connect with")
                || low.starts_with("#")
            {
                if lyric_block.len() >= 6 {
                    break;
                } else {
                    continue;
                }
            }
            if !tr.is_empty() && !low.starts_with("http") && !low.starts_with("link ") {
                lyric_block.push(tr.trim_end_matches(',').to_string());
            }
        }
    }

    if lyric_block.len() >= 6 {
        let total_dur = if duration_secs > 30.0 && duration_secs < 600.0 {
            duration_secs * 0.88
        } else {
            (lyric_block.len() as f64) * 3.8
        };
        let step = (total_dur / (lyric_block.len() as f64)).clamp(2.5, 5.5);
        let lines = lyric_block
            .into_iter()
            .enumerate()
            .map(|(i, text)| LyricLine {
                time: 8.0 + (i as f64) * step,
                text,
                ..Default::default()
            })
            .collect();
        return Some(("YouTube Description".to_string(), lines));
    }

    None
}

fn cache_lyrics_response(cache_key: &str, resp: &LyricsResponse) {
    if !resp.found || resp.lines.is_empty() {
        return;
    }
    let mut guard = LYRICS_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    if map.len() >= 64 && !map.contains_key(cache_key) {
        if let Some(oldest_key) = map
            .iter()
            .min_by_key(|(_, (seq, _))| *seq)
            .map(|(k, _)| k.clone())
        {
            map.remove(&oldest_key);
        }
    }
    let seq = LYRICS_CACHE_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    map.insert(cache_key.to_string(), (seq, resp.clone()));
}

fn lyrics_cache_key(clean_t: &str, clean_a: &str, duration_secs: f64, video_id: Option<&str>) -> String {
    if let Some(vid) = video_id {
        format!("ytm:{vid}|{}|{}", clean_t.to_lowercase(), duration_secs.round() as i32)
    } else {
        format!(
            "{}|{}|{}",
            clean_t.to_lowercase(),
            clean_a.to_lowercase(),
            duration_secs.round() as i32
        )
    }
}

fn lyrics_title_is_playlist(title: &str, duration_secs: f64) -> bool {
    let low_title = title.to_lowercase();
    duration_secs > 600.0
        || low_title.contains("playlist")
        || low_title.contains("tổng hợp")
        || low_title.contains("bxh ")
        || low_title.contains("nonstop")
}

fn lyrics_query_metadata(title: &str, artist: &str) -> (String, String) {
    if let Some((song, credited_artist)) = title.split_once("-|-") {
        let credited_artist = strip_brackets_and_noise(credited_artist);
        if !credited_artist.is_empty() {
            return (strip_brackets_and_noise(&song.replace('|', " ")), credited_artist);
        }
    }
    let clean_title = strip_brackets_and_noise(title);
    let clean_artist = strip_brackets_and_noise(artist);
    if let Some((left, right)) = clean_title.split_once(" - ") {
        if normalize_for_match(left) == normalize_for_match(&clean_artist) {
            return (right.to_string(), clean_artist);
        }
        if normalize_for_match(right) == normalize_for_match(&clean_artist) {
            return (left.to_string(), clean_artist);
        }
    }
    (clean_title, clean_artist)
}

#[tauri::command]
async fn fetch_lyrics_smart(
    window: tauri::Window,
    title: String,
    artist: String,
    duration_secs: f64,
    force_refresh: Option<bool>,
    video_id: Option<String>,
) -> Result<LyricsResponse, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "music"])?;
    if is_generic_platform_or_non_song(&title, &artist) {
        return Ok(LyricsResponse::default());
    }

    let (clean_t, clean_a) = lyrics_query_metadata(&title, &artist);
    if clean_t.is_empty() || is_generic_platform_or_non_song(&clean_t, &clean_a) {
        return Ok(LyricsResponse::default());
    }

    let clean_vid = video_id
        .as_deref()
        .map(str::trim)
        .filter(|v| island_ytm::is_valid_video_id(v))
        .map(str::to_string);

    let cache_key = lyrics_cache_key(&title, &clean_a, duration_secs, clean_vid.as_deref());

    if !force_refresh.unwrap_or(false) {
        let guard = LYRICS_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(map) = guard.as_ref() {
            if let Some((_, cached)) = map.get(&cache_key) {
                return Ok(cached.clone());
            }
        }
    }

    let is_playlist_like = lyrics_title_is_playlist(&title, duration_secs);

    let mut rich_plain_fallback: Option<LyricsResponse> = None;
    if !is_playlist_like {
        if let Some(rich) = island_lyrics::fetch_rich_lyrics(
            &clean_t,
            &clean_a,
            &title,
            &artist,
            duration_secs,
            clean_vid.as_deref(),
        )
        .await
        {
            if rich.sync_type == "word" || rich.sync_type == "line" {
                cache_lyrics_response(&cache_key, &rich);
                return Ok(rich);
            }
            rich_plain_fallback = Some(rich);
        }
    }

    // Fuzzy legacy sources cannot establish which remix/edit supplied their timestamps.
    if island_lyrics::has_explicit_recording_version(&title) {
        let response = rich_plain_fallback.unwrap_or_default();
        cache_lyrics_response(&cache_key, &response);
        return Ok(response);
    }

    let cache_key_blocking = cache_key.clone();
    let blocking_res = tauri::async_runtime::spawn_blocking(move || {
        let make_resp = |src: String, mut lines: Vec<LyricLine>| -> LyricsResponse {
            let sync_type = island_lyrics::derive_sync_type(&lines).to_string();
            if sync_type == "line" {
                lines = island_lyrics::insert_instrumentals(
                    lines,
                    (duration_secs * 1000.0).round() as i32,
                );
            }
            LyricsResponse {
                found: !lines.is_empty(),
                source: src,
                lines,
                sync_type,
                credit: None,
            }
        };

        // 0. Nếu là video tổng hợp / Playlist dài (> 10 phút) hoặc tiêu đề có chữ Playlist / Tổng hợp / BXH, ưu tiên bóc tách mô tả YouTube trước
        if is_playlist_like {
            if let Some((src, lines)) = resolve_youtube_description_lyrics(&title, &artist, duration_secs) {
                let resp = make_resp(src, lines);
                cache_lyrics_response(&cache_key_blocking, &resp);
                return resp;
            }
            if duration_secs > 720.0 {
                return LyricsResponse::default();
            }
        }

        let a_prim = extract_primary_artist(&clean_a);

        // 1. Nếu tiêu đề chứa dấu " - "
        let dash_segs: Vec<&str> = clean_t
            .split(" - ")
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();

        if dash_segs.len() >= 2 {
            let seg0 = dash_segs[0];
            let seg1 = dash_segs[1];
            let seg0_song = strip_song_feat_suffix(seg0);
            let seg1_song = strip_song_feat_suffix(seg1);
            let seg0_prim = extract_primary_artist(seg0);
            let seg1_prim = extract_primary_artist(seg1);

            let seg0_tokens = normalize_for_match(seg0);
            let art_tokens = normalize_for_match(&clean_a);
            let seg0_is_artist = !art_tokens.is_empty()
                && token_overlap_ratio(&seg0_tokens, &art_tokens) >= 0.6;

            let pairs: [(&str, &str, &str); 2] = if seg0_is_artist {
                [
                    (&seg1_song, &seg0_prim, seg0),
                    (&seg0_song, &seg1_prim, seg1),
                ]
            } else {
                [
                    (&seg0_song, &seg1_prim, seg1),
                    (&seg1_song, &seg0_prim, seg0),
                ]
            };

            for (song_cand, partner_prim, partner_raw) in pairs {
                if !is_generic_platform_or_non_song(song_cand, partner_raw) {
                    let eff_art = if !partner_prim.is_empty()
                        && !is_generic_platform_or_non_song(partner_prim, "")
                    {
                        partner_prim
                    } else {
                        &a_prim
                    };
                    if let Some((src, lines)) =
                        find_best_song_lyrics_with_meta(&clean_t, song_cand, eff_art, duration_secs)
                    {
                        let resp = make_resp(src, lines);
                        cache_lyrics_response(&cache_key_blocking, &resp);
                        return resp;
                    }
                }
            }
        }

        // 2. Nếu tiêu đề gốc có dấu "|"
        if title.contains('|') {
            for raw_seg in title.split('|') {
                let seg_clean = strip_brackets_and_noise(raw_seg);
                if seg_clean.chars().count() >= 2
                    && !is_generic_platform_or_non_song(&seg_clean, &clean_a)
                {
                    let seg_song = if let Some((s0, _)) = seg_clean.split_once(" - ") {
                        strip_song_feat_suffix(s0.trim())
                    } else {
                        strip_song_feat_suffix(&seg_clean)
                    };
                    if let Some((src, lines)) =
                        find_best_song_lyrics_with_meta(&seg_clean, &seg_song, &a_prim, duration_secs)
                    {
                        let resp = make_resp(src, lines);
                        cache_lyrics_response(&cache_key_blocking, &resp);
                        return resp;
                    }
                }
            }
        }

        // 3. Tìm kiếm có chấm điểm theo cụm từ kết hợp "Tên bài + Nghệ sĩ"
        if !clean_t.is_empty() {
            let song_only = strip_song_feat_suffix(&clean_t);
            let combined = if !clean_a.is_empty() {
                format!("{} {}", song_only, clean_a)
            } else {
                song_only.clone()
            };
            if let Some((src, lines)) =
                find_best_song_lyrics_with_meta(&combined, &song_only, &clean_a, duration_secs)
            {
                let resp = make_resp(src, lines);
                cache_lyrics_response(&cache_key_blocking, &resp);
                return resp;
            }
            if let Some((src, lines)) =
                find_best_song_lyrics_with_meta(&clean_t, &song_only, &clean_a, duration_secs)
            {
                let resp = make_resp(src, lines);
                cache_lyrics_response(&cache_key_blocking, &resp);
                return resp;
            }
        }

        // 4. Dự phòng khớp chính xác theo tên bài + nghệ sĩ
        if !clean_t.is_empty() && !clean_a.is_empty() {
            if let Some(lines) = fetch_lrclib_exact(&clean_t, &clean_a, duration_secs) {
                let resp = make_resp("Trực tuyến".into(), lines);
                cache_lyrics_response(&cache_key_blocking, &resp);
                return resp;
            }
        }

        // 5. Dự phòng: bóc tách lời từ phần mô tả YouTube nếu có
        if !is_playlist_like {
            if let Some((src, lines)) = resolve_youtube_description_lyrics(&title, &artist, duration_secs) {
                let resp = make_resp(src, lines);
                cache_lyrics_response(&cache_key_blocking, &resp);
                return resp;
            }
        }

        LyricsResponse::default()
    })
    .await
    .map_err(|e| e.to_string())?;

    if blocking_res.found && !blocking_res.lines.is_empty() {
        return Ok(blocking_res);
    }
    if let Some(plain_resp) = rich_plain_fallback {
        cache_lyrics_response(&cache_key, &plain_resp);
        return Ok(plain_resp);
    }
    Ok(LyricsResponse::default())
}

// ============================================================
// WINDOWS GSMTC & HARDWARE MONITOR
// ============================================================
fn join_async_timeout<T: windows::core::RuntimeType>(
    op: windows_future::IAsyncOperation<T>,
    timeout_ms: u64,
) -> Option<T> {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        match op.Status() {
            Ok(windows_future::AsyncStatus::Started) => {
                if Instant::now() >= deadline {
                    let _ = op.Cancel();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(6));
            }
            Ok(windows_future::AsyncStatus::Completed) => {
                return op.GetResults().ok();
            }
            _ => return None,
        }
    }
}

fn read_thumbnail_base64(thumb_ref: &IRandomAccessStreamReference) -> Option<String> {
    let stream = thumb_ref
        .OpenReadAsync()
        .ok()
        .and_then(|op| join_async_timeout(op, 350))?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    let loaded = reader
        .LoadAsync(size)
        .ok()
        .and_then(|op| join_async_timeout(op, 350))?;
    if loaded == 0 {
        return None;
    }
    let mut buf = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut buf).ok()?;
    if let Some(resized) = crate::island_search::resize_encoded_image_to_png_data_url(&buf, 160) {
        return Some(resized);
    }
    if buf.len() <= 256 * 1024 {
        let mime = if buf.starts_with(&[0x89, b'P', b'N', b'G']) {
            "image/png"
        } else {
            "image/jpeg"
        };
        return Some(format!("data:{};base64,{}", mime, base64_encode(&buf)));
    }
    None
}

fn pick_best_session(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
) -> Option<GlobalSystemMediaTransportControlsSession> {
    let sessions = manager.GetSessions().ok()?;
    let count = sessions.Size().unwrap_or(0);
    if count == 0 {
        return None;
    }
    let mut fallback: Option<GlobalSystemMediaTransportControlsSession> = None;
    for i in 0..count {
        if let Ok(s) = sessions.GetAt(i) {
            if let Ok(info) = s.GetPlaybackInfo() {
                if let Ok(status) = info.PlaybackStatus() {
                    if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing {
                        return Some(s);
                    }
                    if status != GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed
                        && fallback.is_none()
                    {
                        fallback = Some(s);
                    }
                }
            }
        }
    }
    if let Ok(curr) = manager.GetCurrentSession() {
        if let Ok(info) = curr.GetPlaybackInfo() {
            if let Ok(status) = info.PlaybackStatus() {
                if status != GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed {
                    return Some(curr);
                }
            }
        }
    }
    fallback
}

#[allow(dead_code)]
fn current_windows_universal_ticks() -> i64 {
    const EPOCH_DIFF_TICKS: i64 = 116_444_736_000_000_000;
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| (d.as_nanos() / 100) as i64 + EPOCH_DIFF_TICKS)
        .unwrap_or(0)
}

fn fetch_media_on_mta_thread(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
    thumb_cache: &mut Option<(String, String)>,
    meta_cache: &mut CachedSongMeta,
    tracker: &mut Option<TimelineTracker>,
    audio_peak: f32,
) -> MediaInfo {
    let session = match pick_best_session(manager) {
        Some(s) => s,
        None => {
            *meta_cache = CachedSongMeta::default();
            *tracker = None;
            return MediaInfo::default();
        }
    };

    let source_app = session
        .SourceAppUserModelId()
        .map(|s| s.to_string())
        .unwrap_or_default();

    let playback_info_opt = session.GetPlaybackInfo().ok();
    let status_opt = playback_info_opt
        .as_ref()
        .and_then(|info| info.PlaybackStatus().ok());
    let can_shuffle = playback_info_opt
        .as_ref()
        .and_then(|info| info.Controls().ok())
        .and_then(|ctrl| ctrl.IsShuffleEnabled().ok())
        .unwrap_or(false);
    let shuffle = can_shuffle
        && playback_info_opt
            .as_ref()
            .and_then(|info| info.IsShuffleActive().ok())
            .and_then(|v| v.Value().ok())
            .unwrap_or(false);
    if status_opt.is_none()
        || status_opt == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Closed)
    {
        *meta_cache = CachedSongMeta::default();
        *tracker = None;
        return MediaInfo::default();
    }
    let mut playing =
        status_opt == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);

    let timeline_opt = session.GetTimelineProperties().ok();
    let (mut start_ticks, mut end_ticks, mut pos_ticks, mut last_updated) = (0i64, 0i64, 0i64, 0i64);
    if let Some(ref timeline) = timeline_opt {
        start_ticks = timeline.StartTime().map(|t| t.Duration).unwrap_or(0);
        end_ticks = timeline.EndTime().map(|t| t.Duration).unwrap_or(0);
        pos_ticks = timeline.Position().map(|t| t.Duration).unwrap_or(0);
        last_updated = timeline
            .LastUpdatedTime()
            .map(|dt| dt.UniversalTime)
            .unwrap_or(0);
    }

    let base_rel_ticks = (pos_ticks - start_ticks).max(0);
    let base_secs = base_rel_ticks as f64 / 10_000_000.0;

    let refresh_interval_ms = if playing && base_secs < 4.5 {
        900
    } else if playing {
        2200
    } else {
        3500
    };

    let need_props_refresh = meta_cache.title.is_empty()
        || meta_cache.source_app != source_app
        || meta_cache.last_playing != playing
        || meta_cache.last_end_ticks != end_ticks
        || (base_secs + 1.5 < meta_cache.last_base_secs)
        || meta_cache
            .last_props_at
            .map(|t| t.elapsed() >= Duration::from_millis(refresh_interval_ms))
            .unwrap_or(true);

    let (mut title, mut artist, mut album, mut thumbnail_b64) = (
        meta_cache.title.clone(),
        meta_cache.artist.clone(),
        meta_cache.album.clone(),
        meta_cache.thumbnail_b64.clone(),
    );

    if need_props_refresh {
        if let Some(props) = session
            .TryGetMediaPropertiesAsync()
            .ok()
            .and_then(|op| join_async_timeout(op, 350))
        {
            title = props.Title().map(|s| s.to_string()).unwrap_or_default();
            artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
            if artist.trim().is_empty() {
                artist = props
                    .AlbumArtist()
                    .map(|s| s.to_string())
                    .unwrap_or_default();
            }
            album = props
                .AlbumTitle()
                .map(|s| s.to_string())
                .unwrap_or_default();

            let cache_key = format!("{}|{}", title, artist);
            thumbnail_b64.clear();
            if !title.is_empty() {
                if let Some((ref k, ref cached_b64)) = *thumb_cache {
                    if k == &cache_key {
                        thumbnail_b64 = cached_b64.clone();
                    }
                }
                if thumbnail_b64.is_empty() {
                    if let Ok(thumb_ref) = props.Thumbnail() {
                        if let Some(b64) = read_thumbnail_base64(&thumb_ref) {
                            thumbnail_b64 = b64.clone();
                            *thumb_cache = Some((cache_key, b64));
                        }
                    }
                }
            }

            meta_cache.source_app = source_app.clone();
            meta_cache.title = title.clone();
            meta_cache.artist = artist.clone();
            meta_cache.album = album.clone();
            meta_cache.thumbnail_b64 = thumbnail_b64.clone();
            meta_cache.last_props_at = Some(Instant::now());
        } else {
            // Phiên nhạc đã đóng hoặc không phản hồi RPC trong 350ms -> xóa cache ngay để không kẹt trạng thái cũ
            *meta_cache = CachedSongMeta::default();
            *tracker = None;
            return MediaInfo::default();
        }
    }
    meta_cache.last_playing = playing;
    meta_cache.last_base_secs = base_secs;
    meta_cache.last_end_ticks = end_ticks;

    if title.trim().is_empty() {
        *meta_cache = CachedSongMeta::default();
        *tracker = None;
        return MediaInfo::default();
    }

    let song_key = format!("{}|{}", title, artist);
    let mut position_secs = 0.0;
    let mut duration_secs = 0.0;

    if timeline_opt.is_some() {
        if end_ticks > start_ticks {
            duration_secs = (end_ticks - start_ticks) as f64 / 10_000_000.0;
        }

        let now_ut = current_windows_universal_ticks();
        let ut_delta_secs = if last_updated > 0 && now_ut >= last_updated {
            ((now_ut - last_updated) as f64) / 10_000_000.0
        } else {
            -1.0
        };
        let valid_ut_delta = (0.0..=86400.0).contains(&ut_delta_secs)
            && (duration_secs <= 0.0 || base_secs + ut_delta_secs <= duration_secs + 5.0);

        let now = Instant::now();

        match tracker {
            Some(t)
                if t.key == song_key
                    && t.raw_pos_ticks == base_rel_ticks
                    && t.raw_last_updated == last_updated =>
            {
                let dt = now.duration_since(t.recorded_at).as_secs_f64();
                t.recorded_at = now;
                if playing && audio_peak < 0.0004 {
                    t.silent_secs += dt;
                } else {
                    t.silent_secs = 0.0;
                }
                // Nếu bài hát đã chạy hết thời lượng mà trình phát vẫn treo trạng thái Playing không có tiếng >= 2s -> chuyển về tạm dừng
                let est_pos = (base_secs + ut_delta_secs.max(0.0) - t.pause_offset_secs).max(0.0);
                if playing
                    && duration_secs > 0.0
                    && est_pos >= duration_secs
                    && t.silent_secs >= 2.0
                {
                    playing = false;
                }
                if !playing {
                    t.pause_offset_secs += dt;
                    position_secs = t.last_playing_pos_secs;
                } else if valid_ut_delta {
                    position_secs =
                        (base_secs + ut_delta_secs - t.pause_offset_secs).max(0.0);
                    t.last_playing_pos_secs = position_secs;
                } else {
                    t.last_playing_pos_secs += dt;
                    position_secs = t.last_playing_pos_secs;
                }
                t.was_playing = playing;
            }
            _ => {
                // Trình duyệt vừa cập nhật mốc thời gian mới (khi chuyển bài hoặc người dùng vừa tua thanh nhạc)
                let initial_pos = if playing && valid_ut_delta {
                    base_secs + ut_delta_secs
                } else {
                    base_secs
                };
                position_secs = initial_pos;
                *tracker = Some(TimelineTracker {
                    key: song_key,
                    raw_pos_ticks: base_rel_ticks,
                    raw_last_updated: last_updated,
                    pause_offset_secs: 0.0,
                    last_playing_pos_secs: initial_pos,
                    recorded_at: now,
                    was_playing: playing,
                    silent_secs: 0.0,
                });
            }
        }

        if duration_secs > 0.0 && position_secs > duration_secs {
            position_secs = duration_secs;
        }
    }

    MediaInfo {
        has_session: true,
        playing,
        title,
        artist,
        album,
        source_app,
        position_secs,
        duration_secs,
        thumbnail_b64,
        audio_peak,
        shuffle,
        can_shuffle,
        video_id: String::new(),
    }
}

fn execute_media_cmd_on_mta(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
    action: &str,
    position_secs: Option<f64>,
) {
    if let Some(session) = pick_best_session(manager) {
        let _ = match action {
            "play_pause" => session
                .TryTogglePlayPauseAsync()
                .ok()
                .and_then(|op| join_async_timeout(op, 350)),
            "play" => session
                .TryPlayAsync()
                .ok()
                .and_then(|op| join_async_timeout(op, 350)),
            "pause" => session
                .TryPauseAsync()
                .ok()
                .and_then(|op| join_async_timeout(op, 350)),
            "next" => session
                .TrySkipNextAsync()
                .ok()
                .and_then(|op| join_async_timeout(op, 350)),
            "prev" => session
                .TrySkipPreviousAsync()
                .ok()
                .and_then(|op| join_async_timeout(op, 350)),
            "shuffle" => {
                let info = session.GetPlaybackInfo().ok();
                let enabled = info
                    .as_ref()
                    .and_then(|i| i.Controls().ok())
                    .and_then(|c| c.IsShuffleEnabled().ok())
                    .unwrap_or(false);
                if enabled {
                    let cur = info
                        .as_ref()
                        .and_then(|i| i.IsShuffleActive().ok())
                        .and_then(|v| v.Value().ok())
                        .unwrap_or(false);
                    session
                        .TryChangeShuffleActiveAsync(!cur)
                        .ok()
                        .and_then(|op| join_async_timeout(op, 350))
                } else {
                    None
                }
            }
            "seek" => {
                let ticks = (position_secs.unwrap_or(0.0) * 10_000_000.0) as i64;
                session
                    .TryChangePlaybackPositionAsync(ticks)
                    .ok()
                    .and_then(|op| join_async_timeout(op, 350))
            }
            _ => None,
        };
    }
}

static SYSTEM_MEDIA_LAST_ACTIVE_MS: AtomicU64 = AtomicU64::new(0);

fn current_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis().min(u128::from(u64::MAX)) as u64)
        .unwrap_or(0)
}

#[tauri::command]
fn get_system_media(
    window: tauri::Window,
    state: tauri::State<'_, AppSharedState>,
    known_song_key: Option<String>,
    include_thumb: Option<bool>,
) -> Result<MediaInfo, String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "quick_panel", "desktop_widgets", "desktop_widgets_*"],
    )?;
    let cand = island_music::internal_media_candidate(
        known_song_key.as_deref(),
        include_thumb != Some(false),
    );
    let sys_snapshot: Option<MediaInfo> = if let Ok(m) = state.media.lock() {
        let mta_age_secs = state
            .media_updated_at
            .lock()
            .ok()
            .and_then(|g| *g)
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(99.0);
        // Nếu luồng MTA không cập nhật quá 8.0s (do trình duyệt vừa tắt đột ngột), coi như không có phiên hệ thống
        if mta_age_secs > 8.0 {
            None
        } else {
            let cur_key = format!("{}|{}", m.title, m.artist);
            let skip_thumb = include_thumb == Some(false)
                || known_song_key
                    .as_deref()
                    .map(|k| !k.is_empty() && k == cur_key)
                    .unwrap_or(false);
            let extra_elapsed = if m.playing && (m.audio_peak >= 0.0005 || m.position_secs >= 1.8) {
                mta_age_secs.min(0.45)
            } else {
                0.0
            };
            let mut live_pos = m.position_secs + extra_elapsed;
            if m.duration_secs > 0.0 && live_pos > m.duration_secs {
                live_pos = m.duration_secs;
            }
            Some(MediaInfo {
                has_session: m.has_session,
                playing: m.playing,
                title: m.title.clone(),
                artist: m.artist.clone(),
                album: m.album.clone(),
                source_app: m.source_app.clone(),
                position_secs: live_pos,
                duration_secs: m.duration_secs,
                thumbnail_b64: if skip_thumb {
                    String::new()
                } else {
                    m.thumbnail_b64.clone()
                },
                audio_peak: m.audio_peak,
                shuffle: m.shuffle,
                can_shuffle: m.can_shuffle,
                video_id: m.video_id.clone(),
            })
        }
    } else {
        None
    };

    let sys_has = sys_snapshot.as_ref().is_some_and(|s| s.has_session);
    let sys_playing = sys_snapshot.as_ref().is_some_and(|s| s.has_session && s.playing);
    let sys_ms = SYSTEM_MEDIA_LAST_ACTIVE_MS.load(Ordering::Acquire);

    if let Some(c) = cand {
        let use_internal = island_music::select_active_media_source(
            &c.mode,
            c.has_session,
            c.playing,
            c.last_active_ms,
            sys_has,
            sys_playing,
            sys_ms,
        );
        if use_internal {
            return Ok(c.info);
        }
    }

    Ok(sys_snapshot.unwrap_or_default())
}

#[tauri::command]
fn get_hardware_tick(
    window: tauri::Window,
    state: tauri::State<'_, AppSharedState>,
) -> Result<HardwareTick, String> {
    ensure_window_allowed(
        window.label(),
        &[
            "main",
            "notch_*",
            "quick_panel",
            "dock",
            "desktop_widgets",
            "desktop_widgets_*",
            "scene_strip",
        ],
    )?;
    Ok(state.hw.lock().map(|h| h.clone()).unwrap_or_default())
}

#[tauri::command]
fn take_dropped_files(
    window: tauri::Window,
    state: tauri::State<'_, AppSharedState>,
) -> Result<Vec<DroppedFileItem>, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    if let Ok(mut list) = state.dropped_files.lock() {
        Ok(std::mem::take(&mut *list))
    } else {
        Ok(Vec::new())
    }
}

fn sleep_interruptible(ms: u64, run_id: u64) -> bool {
    let mut rem = ms;
    while rem > 0 {
        if ALARM_STOP_FLAG.load(Ordering::Relaxed)
            || ALARM_RUN_ID.load(Ordering::Relaxed) != run_id
        {
            return false;
        }
        let step = rem.min(60);
        std::thread::sleep(Duration::from_millis(step));
        rem -= step;
    }
    !ALARM_STOP_FLAG.load(Ordering::Relaxed) && ALARM_RUN_ID.load(Ordering::Relaxed) == run_id
}

#[tauri::command]
fn stop_native_alert(window: tauri::Window) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    ALARM_STOP_FLAG.store(true, Ordering::Relaxed);
    ALARM_RUN_ID.fetch_add(1, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
fn play_native_alert(
    window: tauri::Window,
    kind: String,
    duration_secs: Option<u32>,
    style: Option<String>,
) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    ALARM_STOP_FLAG.store(false, Ordering::Relaxed);
    let my_run_id = ALARM_RUN_ID.fetch_add(1, Ordering::Relaxed) + 1;
    let dur = duration_secs.unwrap_or(1).clamp(1, 120);
    let mode = style.unwrap_or_else(|| "chime".to_string());

    std::thread::spawn(move || unsafe {
        let start = Instant::now();
        let max_dur = Duration::from_secs(dur as u64);
        let loop_mode = dur > 1 || mode == "alarm" || mode == "urgent";

        loop {
            if ALARM_STOP_FLAG.load(Ordering::Relaxed)
                || ALARM_RUN_ID.load(Ordering::Relaxed) != my_run_id
            {
                break;
            }
            if mode == "urgent" {
                for _ in 0..3 {
                    if ALARM_STOP_FLAG.load(Ordering::Relaxed)
                        || ALARM_RUN_ID.load(Ordering::Relaxed) != my_run_id
                    {
                        return;
                    }
                    let _ = Beep(1568, 95);
                    if !sleep_interruptible(35, my_run_id) {
                        return;
                    }
                    let _ = Beep(1175, 95);
                    if !sleep_interruptible(55, my_run_id) {
                        return;
                    }
                }
            } else {
                match kind.as_str() {
                    "pomo" => {
                        let _ = Beep(784, 130);
                        if !sleep_interruptible(35, my_run_id) {
                            return;
                        }
                        let _ = Beep(988, 130);
                        if !sleep_interruptible(35, my_run_id) {
                            return;
                        }
                        let _ = Beep(1175, 190);
                        if !sleep_interruptible(80, my_run_id) {
                            return;
                        }
                        let _ = Beep(1568, 280);
                    }
                    "water" => {
                        let _ = Beep(659, 130);
                        if !sleep_interruptible(45, my_run_id) {
                            return;
                        }
                        let _ = Beep(880, 160);
                        if !sleep_interruptible(45, my_run_id) {
                            return;
                        }
                        let _ = Beep(1046, 220);
                    }
                    _ => {
                        let _ = Beep(880, 120);
                        if !sleep_interruptible(40, my_run_id) {
                            return;
                        }
                        let _ = Beep(1175, 180);
                    }
                }
            }

            if !loop_mode || start.elapsed() >= max_dur {
                break;
            }
            if !sleep_interruptible(if mode == "urgent" { 180 } else { 360 }, my_run_id) {
                break;
            }
            if start.elapsed() >= max_dur {
                break;
            }
        }
    });
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct AiFileAttachment {
    name: String,
    is_image: bool,
    size_str: String,
    data: String,
}

#[tauri::command]
async fn read_file_for_ai(window: tauri::Window, path: String) -> Result<AiFileAttachment, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    tauri::async_runtime::spawn_blocking(move || {
        let p = std::path::Path::new(&path);
        if !p.exists() {
            return Err("Tệp không tồn tại".to_string());
        }
        if !is_authorized_user_path(p) {
            return Err("Chỉ cho phép đọc tệp đã được kéo thả vào ứng dụng".to_string());
        }
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
            .to_string();
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        let len = meta.len();
        let size_str = if len < 1024 {
            format!("{} B", len)
        } else if len < 1024 * 1024 {
            format!("{:.1} KB", len as f64 / 1024.0)
        } else {
            format!("{:.1} MB", len as f64 / (1024.0 * 1024.0))
        };

        let is_img = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp");
        if is_img {
            if len > 15 * 1024 * 1024 {
                return Err("Ảnh quá lớn (vượt quá 15MB)".to_string());
            }
            let bytes = std::fs::read(&path).map_err(|e| format!("Không thể đọc ảnh: {}", e))?;
            let mime = match ext.as_str() {
                "jpg" | "jpeg" => "image/jpeg",
                "webp" => "image/webp",
                "gif" => "image/gif",
                "bmp" => "image/bmp",
                _ => "image/png",
            };
            let b64 = base64_encode(&bytes);
            Ok(AiFileAttachment {
                name,
                is_image: true,
                size_str,
                data: format!("data:{};base64,{}", mime, b64),
            })
        } else {
            if len > 5 * 1024 * 1024 {
                return Err("Tệp văn bản quá lớn (vượt quá 5MB)".to_string());
            }
            let text = std::fs::read_to_string(&path)
                .map_err(|_| "Tệp không phải định dạng văn bản UTF-8.".to_string())?;
            Ok(AiFileAttachment {
                name,
                is_image: false,
                size_str,
                data: text,
            })
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct DeviceLocationInfo {
    lat: f64,
    lon: f64,
    city_label: String,
    full_address: String,
    source: String,
}

fn shorten_vn_city_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_lowercase();
    if lower.contains("hồ chí minh") || lower == "ho chi minh city" || lower == "ho chi minh" {
        return "TP.HCM".to_string();
    }
    if lower == "thành phố hà nội" || lower == "hanoi" || lower == "ha noi" {
        return "Hà Nội".to_string();
    }
    if lower == "thành phố đà nẵng" || lower == "da nang" {
        return "Đà Nẵng".to_string();
    }
    if lower == "thành phố hải phòng" || lower == "hai phong" {
        return "Hải Phòng".to_string();
    }
    if lower == "thành phố cần thơ" || lower == "can tho" {
        return "Cần Thơ".to_string();
    }
    if let Some(rest) = trimmed.strip_prefix("Thành phố ") {
        return rest.trim().to_string();
    }
    if let Some(rest) = trimmed.strip_prefix("Tỉnh ") {
        return rest.trim().to_string();
    }
    trimmed.to_string()
}

fn strip_vn_ward_prefix(raw: &str) -> String {
    let t = raw.trim();
    for prefix in ["Phường ", "Xã ", "Thị trấn "] {
        if let Some(rest) = t.strip_prefix(prefix) {
            return rest.trim().to_string();
        }
    }
    t.to_string()
}

fn reverse_geocode_vi(lat: f64, lon: f64) -> Option<(String, String)> {
    let url = format!(
        "https://nominatim.openstreetmap.org/reverse?format=jsonv2&lat={:.5}&lon={:.5}&accept-language=vi",
        lat, lon
    );
    let raw = curl_get_with_ua(&url, "Nimovay/1.0.3 (Windows)", 6)?;
    let v: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let addr = v.get("address");

    let pick_addr = |keys: &[&str]| -> String {
        if let Some(obj) = addr {
            for k in keys {
                if let Some(s) = obj.get(*k).and_then(|x| x.as_str()) {
                    let t = s.trim();
                    if !t.is_empty() {
                        return t.to_string();
                    }
                }
            }
        }
        String::new()
    };

    let road = pick_addr(&["road", "pedestrian", "neighbourhood", "quarter"]);
    let sub_area = pick_addr(&[
        "suburb",
        "city_district",
        "district",
        "county",
        "town",
        "village",
        "quarter",
        "neighbourhood",
    ]);
    let city_raw = pick_addr(&["city", "state", "province", "region"]);
    let city_short = shorten_vn_city_name(&city_raw);

    let city_label = if !sub_area.is_empty() && !city_short.is_empty() {
        let sub_clean = strip_vn_ward_prefix(&sub_area);
        if sub_clean.eq_ignore_ascii_case(&city_short) || sub_area.eq_ignore_ascii_case(&city_raw) {
            city_short.clone()
        } else {
            format!("{}, {}", sub_clean, city_short)
        }
    } else if !city_short.is_empty() {
        city_short.clone()
    } else if !sub_area.is_empty() {
        sub_area.clone()
    } else {
        "Vị trí hiện tại".to_string()
    };

    let mut addr_parts: Vec<String> = Vec::new();
    for part in [&road, &sub_area, &city_raw] {
        let p = part.trim();
        if !p.is_empty() && !addr_parts.iter().any(|existing| existing.eq_ignore_ascii_case(p)) {
            addr_parts.push(p.to_string());
        }
    }
    let full_address = if !addr_parts.is_empty() {
        addr_parts.join(", ")
    } else if let Some(disp) = v.get("display_name").and_then(|d| d.as_str()) {
        disp.split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && *s != "Việt Nam" && !s.chars().all(|c| c.is_ascii_digit()))
            .collect::<Vec<_>>()
            .join(", ")
    } else {
        city_label.clone()
    };

    Some((city_label, full_address))
}

#[tauri::command]
async fn detect_device_location(
    window: tauri::Window,
    lat_hint: Option<f64>,
    lon_hint: Option<f64>,
) -> Result<DeviceLocationInfo, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    tauri::async_runtime::spawn_blocking(move || {
        let valid_hint = match (lat_hint, lon_hint) {
            (Some(la), Some(lo))
                if la.is_finite()
                    && lo.is_finite()
                    && (-90.0..=90.0).contains(&la)
                    && (-180.0..=180.0).contains(&lo)
                    && (la.abs() > 0.001 || lo.abs() > 0.001) =>
            {
                Some((la, lo))
            }
            _ => None,
        };

        let (lat, lon, fallback_city, source) = if let Some((la, lo)) = valid_hint {
            (la, lo, "Vị trí GPS của bạn".to_string(), "GPS Thiết bị".to_string())
        } else {
            let mut found: Option<(f64, f64, String)> = None;
            if let Some(raw) = curl_get_with_ua("https://ipwho.is/", "Nimovay/1.0.3 (Windows)", 5) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                    let ok = v.get("success").and_then(|s| s.as_bool()).unwrap_or(true);
                    if ok {
                        if let (Some(la), Some(lo)) = (
                            v.get("latitude").and_then(|x| x.as_f64()),
                            v.get("longitude").and_then(|x| x.as_f64()),
                        ) {
                            let c = v
                                .get("city")
                                .and_then(|x| x.as_str())
                                .or_else(|| v.get("region").and_then(|x| x.as_str()))
                                .unwrap_or("Vị trí hiện tại")
                                .to_string();
                            found = Some((la, lo, c));
                        }
                    }
                }
            }
            if found.is_none() {
                if let Some(raw) = curl_get_with_ua("https://ipapi.co/json/", "Nimovay/1.0.3 (Windows)", 5) {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                        if let (Some(la), Some(lo)) = (
                            v.get("latitude").and_then(|x| x.as_f64()),
                            v.get("longitude").and_then(|x| x.as_f64()),
                        ) {
                            let c = v
                                .get("city")
                                .and_then(|x| x.as_str())
                                .or_else(|| v.get("region").and_then(|x| x.as_str()))
                                .unwrap_or("Vị trí hiện tại")
                                .to_string();
                            found = Some((la, lo, c));
                        }
                    }
                }
            }
            match found {
                Some((la, lo, c)) => (la, lo, c, "Định vị GPS/Mạng".to_string()),
                None => return Err("Không thể tự động xác định vị trí của thiết bị".to_string()),
            }
        };

        let (city_label, full_address) = match reverse_geocode_vi(lat, lon) {
            Some((lbl, addr)) => (lbl, addr),
            None => {
                let short = shorten_vn_city_name(&fallback_city);
                let addr = if short.is_empty() {
                    fallback_city.clone()
                } else {
                    short.clone()
                };
                (addr.clone(), addr)
            }
        };

        Ok(DeviceLocationInfo {
            lat,
            lon,
            city_label,
            full_address,
            source,
        })
    })
    .await
    .map_err(|e| format!("Location task error: {}", e))?
}

fn resolve_ai_targets_for_request(
    caller_endpoint: &str,
    caller_key: &str,
) -> Result<Vec<(String, String)>, String> {
    let b_ep = unlock_embedded_vault_endpoint();
    let b_key = unlock_embedded_vault_key();
    let use_managed = caller_endpoint.trim().is_empty()
        && caller_key.trim().is_empty()
        && b_ep.trim().is_empty()
        && b_key.trim().is_empty();
    zeroize_string(b_ep);
    zeroize_string(b_key);

    if use_managed {
        let backends = nimovay_backend_urls();
        if !backends.is_empty() {
            return Ok(backends
                .into_iter()
                .map(|b| (format!("{}/v1/chat/completions", b), String::new()))
                .collect());
        }
    }
    let single = resolve_and_validate_ai_target(caller_endpoint, caller_key)?;
    Ok(vec![single])
}

#[tauri::command]
async fn query_ai_chat(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    _provider: String,
    endpoint: String,
    api_key: String,
    model: String,
    thinking_level: Option<String>,
    system_prompt: String,
    user_prompt: String,
    images: Option<Vec<String>>,
    stream: Option<bool>,
    req_id: Option<String>,
) -> Result<String, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    let caller_label = window.label().to_string();
    tauri::async_runtime::spawn_blocking(move || {
        let targets = resolve_ai_targets_for_request(&endpoint, &api_key)?;

        let level = thinking_level
            .as_deref()
            .unwrap_or("high")
            .trim()
            .to_lowercase();
        let req_model = model.trim();
        let target_model: String = if req_model.is_empty() || req_model.starts_with("ag/gemini-3.8-flash") {
            match level.as_str() {
                "fast" | "none" | "off" => "ag/gemini-3.8-flash".to_string(),
                "low" => "ag/gemini-3.8-flash-low".to_string(),
                "medium" => "ag/gemini-3.8-flash-medium".to_string(),
                _ => "ag/gemini-3.8-flash-high".to_string(),
            }
        } else if req_model.starts_with("ds/deepseek-v4-pro") {
            match level.as_str() {
                "fast" | "none" | "off" => "ds/deepseek-v4-pro-none".to_string(),
                "high" => "ds/deepseek-v4-pro-max".to_string(),
                _ => "ds/deepseek-v4-pro".to_string(),
            }
        } else if req_model == "ds/deepseek-chat" || req_model == "ds/deepseek-reasoner" {
            match level.as_str() {
                "fast" | "none" | "off" => "ds/deepseek-chat".to_string(),
                _ => "ds/deepseek-reasoner".to_string(),
            }
        } else {
            req_model.to_string()
        };

        let effective_system_prompt = match level.as_str() {
            "fast" | "none" | "off" => {
                if system_prompt.trim().is_empty() {
                    "Ưu tiên trả lời thẳng vào trọng tâm, cực kỳ ngắn gọn và nhanh chóng.".to_string()
                } else {
                    format!("{}\n\nƯu tiên trả lời thẳng vào trọng tâm, cực kỳ ngắn gọn và nhanh chóng.", system_prompt.trim())
                }
            }
            "high" => {
                if system_prompt.trim().is_empty() {
                    "Hãy suy luận cẩn thận, phân tích sâu sắc và đầy đủ các khía cạnh quan trọng trước khi đưa ra câu trả lời.".to_string()
                } else {
                    format!("{}\n\nHãy suy luận cẩn thận, phân tích sâu sắc và đầy đủ các khía cạnh quan trọng trước khi đưa ra câu trả lời.", system_prompt.trim())
                }
            }
            _ => system_prompt,
        };

        let has_images = images.as_ref().map(|imgs| !imgs.is_empty()).unwrap_or(false);
        let user_content = if has_images {
            let mut arr = vec![serde_json::json!({
                "type": "text",
                "text": user_prompt
            })];
            if let Some(imgs) = &images {
                for img_url in imgs {
                    arr.push(serde_json::json!({
                        "type": "image_url",
                        "image_url": {
                            "url": img_url
                        }
                    }));
                }
            }
            serde_json::Value::Array(arr)
        } else {
            serde_json::Value::String(user_prompt)
        };

        let want_stream = stream.unwrap_or(true) && req_id.as_deref().map(|s| !s.is_empty()).unwrap_or(false);

        let mut payload_obj = serde_json::json!({
            "model": target_model,
            "messages": [
                { "role": "system", "content": effective_system_prompt },
                { "role": "user", "content": user_content }
            ],
            "stream": want_stream,
            "temperature": 0.7
        });

        if (target_model.starts_with("ds/deepseek-v4-pro") || target_model == "ds/deepseek-v4-flash")
            && matches!(level.as_str(), "low" | "medium" | "high")
        {
            if let Some(map) = payload_obj.as_object_mut() {
                map.insert("reasoning_effort".to_string(), serde_json::Value::String(level));
            }
        }

        let payload_str = payload_obj.to_string();
        let target_count = targets.len();
        let mut last_err = "Không thể kết nối máy chủ AI.".to_string();

        for (attempt_idx, (mut url, mut effective_key)) in targets.into_iter().enumerate() {
            let has_next = attempt_idx + 1 < target_count;
            let token = if effective_key.is_empty() {
                None
            } else {
                Some(effective_key.as_str())
            };

            if want_stream {
                let rid = req_id.as_deref().unwrap_or("");
                let res = curl_stream_ai_chat(
                    &url,
                    &payload_str,
                    token,
                    75,
                    &app_handle,
                    &caller_label,
                    rid,
                );
                zeroize_string(url);
                zeroize_string(effective_key);
                match res {
                    Ok(content) => return Ok(content),
                    Err(e) if has_next => {
                        last_err = e;
                        continue;
                    }
                    Err(e) => return Err(e),
                }
            }

            let raw_res = curl_post_json(&url, &payload_str, token, 75);
            url.clear();
            zeroize_string(url);
            effective_key.clear();
            zeroize_string(effective_key);
            let raw = match raw_res {
                Ok(r) => r,
                Err(e) if has_next => {
                    last_err = e;
                    continue;
                }
                Err(e) => return Err(e),
            };

            // Parse response: First try JSON
            let parse_res: Result<serde_json::Value, _> = serde_json::from_str(&raw);
            match parse_res {
                Ok(v) => {
                    if let Some(err_msg) = v.get("error").and_then(|e| e.get("message")).and_then(|m| m.as_str()) {
                        let msg = format!("Lỗi từ máy chủ AI: {}", err_msg);
                        if has_next {
                            last_err = msg;
                            continue;
                        }
                        return Err(msg);
                    }
                    if let Some(err_str) = v.get("error").and_then(|e| e.as_str()) {
                        let msg = format!("Lỗi từ máy chủ AI: {}", err_str);
                        if has_next {
                            last_err = msg;
                            continue;
                        }
                        return Err(msg);
                    }

                    if let Some(content) = v.pointer("/choices/0/message/content").and_then(|c| c.as_str()) {
                        return Ok(content.to_string());
                    } else if let Some(text) = v.pointer("/choices/0/text").and_then(|t| t.as_str()) {
                        return Ok(text.to_string());
                    } else {
                        let msg = format!(
                            "Không nhận diện được nội dung phản hồi. Phản hồi máy chủ: {}",
                            raw.chars().take(200).collect::<String>()
                        );
                        if has_next {
                            last_err = msg;
                            continue;
                        }
                        return Err(msg);
                    }
                }
                Err(_) => {
                    // Xử lý dữ liệu trả về dạng SSE streaming chunks (data: {...}) nếu máy chủ ép stream
                    let mut full_content = String::new();
                    for line in raw.lines() {
                        let trimmed = line.trim();
                        if let Some(rest) = trimmed.strip_prefix("data:") {
                            let rest = rest.trim();
                            if rest == "[DONE]" {
                                break;
                            }
                            if let Ok(chunk_val) = serde_json::from_str::<serde_json::Value>(rest) {
                                if let Some(delta) = chunk_val.pointer("/choices/0/delta/content").and_then(|c| c.as_str()) {
                                    full_content.push_str(delta);
                                }
                            }
                        }
                    }
                    if !full_content.is_empty() {
                        return Ok(full_content);
                    }
                    let msg = format!(
                        "Lỗi phân tích JSON phản hồi AI: {}",
                        raw.chars().take(200).collect::<String>()
                    );
                    if has_next {
                        last_err = msg;
                        continue;
                    }
                    return Err(msg);
                }
            }
        }
        Err(last_err)
    })
    .await
    .map_err(|e| format!("Task error: {}", e))?
}

#[tauri::command]
fn media_control(
    window: tauri::Window,
    state: tauri::State<'_, AppSharedState>,
    action: String,
    position_secs: Option<f64>,
) -> Result<bool, String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "quick_panel", "desktop_widgets", "desktop_widgets_*"],
    )?;
    if let Some(cand) = island_music::internal_media_candidate(None, false) {
        let (sys_has, sys_playing) = state
            .media
            .lock()
            .map(|m| (m.has_session, m.has_session && m.playing))
            .unwrap_or((false, false));
        let sys_ms = SYSTEM_MEDIA_LAST_ACTIVE_MS.load(Ordering::Acquire);
        if island_music::select_active_media_source(
            &cand.mode,
            cand.has_session,
            cand.playing,
            cand.last_active_ms,
            sys_has,
            sys_playing,
            sys_ms,
        ) {
            return island_music::transport_internal(&action, position_secs);
        }
    }
    if let Ok(tx) = state.media_tx.lock() {
        let _ = tx.send(MediaCmd::Action(action, position_secs));
    }
    Ok(true)
}

#[tauri::command]
fn set_notch_bounds(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppSharedState>,
    width: f64,
    height: f64,
    expanded: bool,
    top_offset: Option<f64>,
) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    validate_notch_bounds(width, height, top_offset)?;
    let label = window.label().to_string();
    let clean_top = top_offset.filter(|v| v.is_finite()).unwrap_or(0.0).max(0.0);
    if let Ok(mut bounds_map) = state.bounds.lock() {
        bounds_map.insert(
            label,
            NotchBounds {
                width,
                height,
                expanded,
                top_offset: clean_top,
            },
        );
    }
    Ok(())
}

fn validate_notch_bounds(width: f64, height: f64, top: Option<f64>) -> Result<(), String> {
    if !width.is_finite() || !height.is_finite()
        || width <= 0.0 || height <= 0.0 || width > 65536.0 || height > 65536.0
        || top.is_some_and(|v| !v.is_finite() || !(0.0..=1024.0).contains(&v))
    {
        return Err("Invalid notch bounds".into());
    }
    Ok(())
}

fn update_visualizer_demand_in_set(
    set: &mut HashSet<String>,
    label: &str,
    active: bool,
) -> bool {
    if active {
        set.insert(label.to_string());
    } else {
        set.remove(label);
    }
    !set.is_empty()
}

fn update_visualizer_demand_state(label: &str, active: bool) -> bool {
    let lock = VISUALIZER_DEMAND_WINDOWS.get_or_init(|| Mutex::new(HashSet::new()));
    if let Ok(mut set) = lock.lock() {
        update_visualizer_demand_in_set(&mut set, label, active)
    } else {
        false
    }
}

fn clear_visualizer_demand_for_window(label: &str) {
    let demanded = update_visualizer_demand_state(label, false);
    island_audio::set_audio_capture_demand(demanded);
}

fn snapshot_visualizer_demand_windows() -> HashSet<String> {
    let lock = VISUALIZER_DEMAND_WINDOWS.get_or_init(|| Mutex::new(HashSet::new()));
    if let Ok(set) = lock.lock() {
        set.clone()
    } else {
        HashSet::new()
    }
}

#[tauri::command]
fn set_visualizer_demand(
    window: tauri::WebviewWindow,
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppSharedState>,
    active: bool,
) -> Result<(), String> {
    ensure_window_allowed(window.label(), AUDIO_VIS_ALLOWED_WINDOWS)?;
    let demanded = update_visualizer_demand_state(window.label(), active);
    island_audio::set_audio_capture_demand(demanded);
    if active {
        let vis_opt = state
            .hw
            .lock()
            .ok()
            .and_then(|hw| if hw.audio_peak > 0 { Some(AudioVisTick::from(&*hw)) } else { None });
        if let Some(vis) = vis_opt {
            let _ = app_handle.emit_to(window.label(), "island-audio-vis", &vis);
        }
    }
    Ok(())
}

/// Áp dụng trực tiếp cờ WS_EX_TRANSPARENT lên HWND đã biết (không chặn theo UI thread)
fn apply_click_through_hwnd_direct(hwnd: windows::Win32::Foundation::HWND, ignore: bool) {
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let want = if ignore {
            ex | (WS_EX_LAYERED.0 as isize) | (WS_EX_TRANSPARENT.0 as isize)
        } else {
            (ex | (WS_EX_LAYERED.0 as isize)) & !(WS_EX_TRANSPARENT.0 as isize)
        };
        if ex != want {
            let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, want);
        }
    }
}

/// Đảm bảo cửa sổ trong suốt luôn có cờ WS_EX_TRANSPARENT khi ở trạng thái cho phép bấm xuyên qua
fn enforce_window_click_through(win: &tauri::WebviewWindow, ignore: bool) {
    let _ = win.set_ignore_cursor_events(ignore);
    if let Ok(hwnd) = win.hwnd() {
        apply_click_through_hwnd_direct(hwnd, ignore);
    }
}

/// Lấy HWND đã cache (xác minh bằng IsWindow thuần Win32, chỉ gọi w.hwnd() khi miss)
fn cached_window_hwnd(
    app: &tauri::AppHandle,
    cache: &mut HashMap<String, isize>,
    label: &str,
) -> Option<windows::Win32::Foundation::HWND> {
    if let Some(&raw) = cache.get(label) {
        let hwnd = windows::Win32::Foundation::HWND(raw as *mut _);
        if unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(hwnd)) }.as_bool() {
            return Some(hwnd);
        }
        cache.remove(label);
    }
    if let Some(w) = app.get_webview_window(label) {
        if let Ok(hwnd) = w.hwnd() {
            cache.insert(label.to_string(), hwnd.0 as isize);
            return Some(hwnd);
        }
    }
    None
}

fn compatible_appdata_dir(appdata: &Path) -> PathBuf {
    let current = appdata.join(APP_PRODUCT_NAME);
    let legacy = appdata.join(LEGACY_PRODUCT_NAME);
    if current.join("settings.txt").is_file() || !legacy.is_dir() { current } else { legacy }
}

fn resolve_app_data_dir() -> PathBuf {
    let fallback = std::env::var_os("APPDATA").map(|path| compatible_appdata_dir(Path::new(&path)));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            // Kiểm tra quyền ghi vào thư mục cạnh .exe một lần duy nhất khi khởi động
            let test_path = dir.join(".island_write_test");
            if let Ok(f) = OpenOptions::new().write(true).create(true).truncate(true).open(&test_path) {
                drop(f);
                let _ = std::fs::remove_file(&test_path);
                // Preserve an installed profile when the renamed executable has no portable settings yet.
                if !dir.join("settings.txt").is_file() {
                    if let Some(existing) = fallback.as_ref().filter(|path| path.join("settings.txt").is_file()) {
                        return existing.clone();
                    }
                }
                return dir.to_path_buf();
            }
        }
    }
    // Fallback an toàn cho bản cài đặt Program Files vào %APPDATA%\Nimovay
    if let Some(dir) = fallback {
        let _ = std::fs::create_dir_all(&dir);
        return dir;
    }
    PathBuf::from(".")
}

pub(crate) fn app_file_path(filename: &str) -> PathBuf {
    let dir = APP_DATA_DIR.get_or_init(resolve_app_data_dir);
    dir.join(filename)
}

/// Tự động xóa bỏ API Key & Endpoint nếu còn sót dưới dạng văn bản thuần trong settings.txt
fn scrub_embedded_vault_key_from_settings(raw: &str) -> (String, bool) {
    let vault_key = unlock_embedded_vault_key();
    let vault_ep = unlock_embedded_vault_endpoint();
    let mut out = raw.to_string();
    let mut changed = false;
    if !vault_key.is_empty() && out.contains(&vault_key) {
        out = out.replace(&vault_key, "");
        changed = true;
    }
    if !vault_ep.is_empty() && out.contains(&vault_ep) {
        out = out.replace(&vault_ep, "");
        changed = true;
    }
    zeroize_string(vault_key);
    zeroize_string(vault_ep);
    if let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&out) {
        if let Some(obj) = v.as_object_mut() {
            let mut json_changed = false;
            for field in ["aiKey", "aiApiKey", "aiEndpoint", "geminiApiKey"] {
                if let Some(val) = obj.get(field) {
                    let is_non_empty = match val {
                        serde_json::Value::String(s) => !s.trim().is_empty(),
                        serde_json::Value::Null => false,
                        _ => true,
                    };
                    if is_non_empty {
                        obj.insert(field.to_string(), serde_json::Value::String(String::new()));
                        json_changed = true;
                    }
                }
            }
            if json_changed {
                if let Ok(s) = serde_json::to_string_pretty(&v) {
                    out = s;
                    changed = true;
                }
            }
        }
    }
    (out, changed)
}

const MAX_WIDGET_JSON_BYTES: usize = 4 * 1024 * 1024;
const MAX_WIDGET_COUNT: usize = 256;
const MAX_WIDGET_PHOTO_DATA_URL_BYTES: usize = 512 * 1024;
const MAX_BACKUP_JSON_BYTES: usize = 8 * 1024 * 1024;

fn strip_google_client_secret_from_settings(raw: &str) -> String {
    if let Ok(mut v) = serde_json::from_str::<serde_json::Value>(raw) {
        if let Some(obj) = v.as_object_mut() {
            if obj.remove("googleClientSecret").is_some() {
                if let Ok(s) = serde_json::to_string_pretty(&v) {
                    return s;
                }
            }
        }
    }
    raw.to_string()
}

fn scrub_settings_value_for_emit(raw: &str) -> serde_json::Value {
    let (scrubbed, _) = scrub_embedded_vault_key_from_settings(raw);
    let stripped = strip_google_client_secret_from_settings(&scrubbed);
    let mut val = serde_json::from_str::<serde_json::Value>(&stripped)
        .unwrap_or_else(|_| serde_json::json!({}));
    if let Some(obj) = val.as_object_mut() {
        for secret_key in [
            "googleClientSecret",
            "aiKey",
            "aiApiKey",
            "aiEndpoint",
            "geminiApiKey",
        ] {
            obj.remove(secret_key);
        }
    }
    val
}

pub(crate) fn validate_photo_data_url(s: &str) -> bool {
    if s.len() > MAX_WIDGET_PHOTO_DATA_URL_BYTES {
        return false;
    }
    const PREFIXES: &[&str] = &[
        "data:image/png;base64,",
        "data:image/jpeg;base64,",
        "data:image/webp;base64,",
        "data:image/gif;base64,",
    ];
    let Some(rest) = PREFIXES.iter().find_map(|p| s.strip_prefix(p)) else {
        return false;
    };
    !rest.is_empty()
        && rest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=')
}

fn sanitize_widget_color(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() || s.len() > 64 || s.chars().any(|c| c.is_control()) {
        return None;
    }
    if let Some(hex) = s.strip_prefix('#') {
        if matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(s.to_string());
        }
        return None;
    }
    let lower = s.to_ascii_lowercase();
    let inner = if (lower.starts_with("rgb(") || lower.starts_with("rgba(")) && s.ends_with(')') {
        let open = s.find('(')?;
        &s[open + 1..s.len() - 1]
    } else {
        return None;
    };
    if !inner.trim().is_empty()
        && inner
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b',' | b'.' | b' ' | b'%' | b'/' | b'+' | b'-'))
    {
        Some(s.to_string())
    } else {
        None
    }
}

pub(crate) fn sanitize_desktop_widgets_json(raw: &str) -> Result<String, String> {
    if raw.len() > MAX_WIDGET_JSON_BYTES {
        return Err("Widget data exceeds 4 MiB limit".to_string());
    }
    if raw.trim().is_empty() {
        return Ok("[]".to_string());
    }
    let mut v: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("Invalid widget data: {}", e))?;
    let arr = v
        .as_array_mut()
        .ok_or_else(|| "Widget data must be a JSON array".to_string())?;
    if arr.len() > MAX_WIDGET_COUNT {
        return Err("Too many desktop widgets (max 256)".to_string());
    }
    for item in arr.iter_mut() {
        let obj = item
            .as_object_mut()
            .ok_or_else(|| "Widget entry must be a JSON object".to_string())?;
        if let Some(opts) = obj.get_mut("opts").and_then(|o| o.as_object_mut()) {
            if let Some(photo) = opts.get("photoDataUrl") {
                if photo.as_str().map(validate_photo_data_url) != Some(true) {
                    opts.remove("photoDataUrl");
                }
            }
            for color_key in ["color1", "color2", "colorBg", "colorMuted"] {
                if let Some(c_val) = opts.get(color_key) {
                    if let Some(clean) = c_val.as_str().and_then(sanitize_widget_color) {
                        opts.insert(color_key.to_string(), serde_json::Value::String(clean));
                    } else {
                        opts.remove(color_key);
                    }
                }
            }
            if let Some(p_val) = opts.get("colorPreset") {
                let valid = p_val
                    .as_str()
                    .map(|s| s.trim())
                    .filter(|s| {
                        !s.is_empty()
                            && s.len() <= 40
                            && s.bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                    })
                    .map(|s| s.to_string());
                if let Some(clean) = valid {
                    opts.insert("colorPreset".to_string(), serde_json::Value::String(clean));
                } else {
                    opts.remove("colorPreset");
                }
            }
            if let Some(rb_val) = opts.get_mut("railButtons") {
                if let Some(rb_arr) = rb_val.as_array_mut() {
                    rb_arr.truncate(12);
                    rb_arr.retain_mut(|entry| {
                        let Some(robj) = entry.as_object_mut() else {
                            return false;
                        };
                        let kind = robj
                            .get("kind")
                            .and_then(|v| v.as_str())
                            .map(|s| s.trim().to_string())
                            .unwrap_or_default();
                        if !matches!(kind.as_str(), "builtin" | "url" | "folder" | "app") {
                            return false;
                        }
                        let target_raw = robj
                            .get("target")
                            .and_then(|v| v.as_str())
                            .map(|s| s.trim().chars().filter(|c| !c.is_control()).take(512).collect::<String>())
                            .unwrap_or_default();
                        if target_raw.is_empty() {
                            return false;
                        }
                        if kind == "url" {
                            if let Ok(clean) = sanitize_shelf_url(&target_raw) {
                                robj.insert("target".to_string(), serde_json::Value::String(clean));
                            } else {
                                return false;
                            }
                        } else if target_raw.starts_with(r"\\") || target_raw.starts_with("//") {
                            return false;
                        } else {
                            robj.insert("target".to_string(), serde_json::Value::String(target_raw));
                        }
                        for (k, max_len) in [("id", 64), ("label", 60), ("icon", 32), ("browser", 300)] {
                            if let Some(s) = robj.get(k).and_then(|v| v.as_str()) {
                                let clean: String = s.trim().chars().filter(|c| !c.is_control()).take(max_len).collect();
                                robj.insert(k.to_string(), serde_json::Value::String(clean));
                            }
                        }
                        true
                    });
                } else {
                    opts.remove("railButtons");
                }
            }
        }
    }
    serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
}

// Apply only the fields changed by this editor to the latest stored widget.
// Nested maps preserve independent monitor layouts and option changes.
fn merge_widget_fields(base: &serde_json::Value, desired: &serde_json::Value, latest: &mut serde_json::Value) {
    if base == desired { return; }
    if let (Some(before), Some(after)) = (base.as_object(), desired.as_object()) {
        if let Some(target) = latest.as_object_mut() {
            for key in before.keys() {
                if !after.contains_key(key) { target.remove(key); }
            }
            for (key, value) in after {
                if let Some(old) = before.get(key) {
                    if old != value {
                        match target.get_mut(key) {
                            Some(current) => merge_widget_fields(old, value, current),
                            None => { target.insert(key.clone(), value.clone()); }
                        }
                    }
                } else { target.insert(key.clone(), value.clone()); }
            }
            return;
        }
    }
    *latest = desired.clone();
}

fn merge_widget_snapshots(base_raw: &str, desired_raw: &str, latest_raw: &str) -> Result<String, String> {
    fn parse(raw: &str) -> Result<Vec<serde_json::Value>, String> {
        let rows: Vec<serde_json::Value> = serde_json::from_str(if raw.trim().is_empty() { "[]" } else { raw })
            .map_err(|e| format!("Invalid widget data: {}", e))?;
        let mut ids = std::collections::HashSet::new();
        for row in &rows {
            let id = row.get("id").and_then(|x| x.as_str()).filter(|id| !id.is_empty())
                .ok_or("Widget ID is required")?;
            if !row.is_object() || !ids.insert(id.to_string()) { return Err("Duplicate widget ID".into()); }
        }
        Ok(rows)
    }
    let base = parse(base_raw)?;
    let desired = parse(desired_raw)?;
    let mut latest = parse(latest_raw)?;
    let id_of = |row: &serde_json::Value| row["id"].as_str().unwrap().to_string();
    let before: HashMap<String, &serde_json::Value> = base.iter().map(|r| (id_of(r), r)).collect();
    let after: std::collections::HashSet<String> = desired.iter().map(id_of).collect();
    latest.retain(|row| !before.contains_key(&id_of(row)) || after.contains(&id_of(row)));
    for row in &desired {
        let id = id_of(row);
        if let Some(old) = before.get(&id) {
            if *old == row { continue; }
            let current = latest.iter_mut().find(|r| id_of(r) == id)
                .ok_or_else(|| format!("Widget '{}' was removed in another window; reload before editing", id))?;
            merge_widget_fields(old, row, current);
        } else if let Some(current) = latest.iter().find(|r| id_of(r) == id) {
            if current != row { return Err(format!("Widget ID '{}' already exists", id)); }
        } else { latest.push(row.clone()); }
    }
    serde_json::to_string_pretty(&latest).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct WidgetSaveResult { content: String, revision: u64 }

#[tauri::command]
async fn save_widget_changes(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    base_content: String,
    content: String,
) -> Result<WidgetSaveResult, String> {
    ensure_data_file_window_allowed(window.label(), "desktop_widgets.txt", true)?;
    if base_content.len() > MAX_WIDGET_JSON_BYTES {
        return Err("Base widget data exceeds 4 MiB limit".to_string());
    }
    let res = tauri::async_runtime::spawn_blocking(move || {
        let clean_content = sanitize_desktop_widgets_json(&content)?;
        let _guard = WIDGET_FILE_LOCK.lock().map_err(|_| "Widget data lock error")?;
        let path = app_file_path("desktop_widgets.txt");
        let latest = match std::fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "[]".into(),
            Err(e) => return Err(e.to_string()),
        };
        let merged_raw = merge_widget_snapshots(&base_content, &clean_content, &latest)?;
        let merged = sanitize_desktop_widgets_json(&merged_raw)?;
        atomic_write_file(&path, merged.as_bytes())?;
        let revision = WIDGET_FILE_REV.fetch_add(1, Ordering::SeqCst) + 1;
        Ok(WidgetSaveResult { content: merged, revision })
    })
    .await
    .map_err(|e| e.to_string())??;
    emit_file_changed_notification(&app_handle, "desktop_widgets.txt", Some(res.revision));
    Ok(res)
}

fn sync_google_client_secret_from_settings_json_at(raw: &str, dat_path: &Path) -> String {
    if let Ok(mut v) = serde_json::from_str::<serde_json::Value>(raw) {
        if let Some(obj) = v.as_object_mut() {
            let clear_requested = obj
                .remove("clearGoogleClientSecret")
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            let mut modified = clear_requested;
            if let Some(sec_val) = obj.get("googleClientSecret").and_then(|x| x.as_str()) {
                let trimmed = sec_val.trim();
                if !trimmed.is_empty() {
                    if let Ok(enc) = dpapi_encrypt_text(trimmed) {
                        let _ = atomic_write_file(dat_path, enc.as_bytes());
                    }
                } else if clear_requested {
                    let _ = std::fs::remove_file(dat_path);
                }
                obj.remove("googleClientSecret");
                modified = true;
            } else if clear_requested {
                let _ = std::fs::remove_file(dat_path);
            }
            if modified {
                if let Ok(s) = serde_json::to_string_pretty(&v) {
                    return s;
                }
            }
        }
    }
    raw.to_string()
}

fn sync_google_client_secret_from_settings_json(raw: &str) -> String {
    let dat_path = app_file_path("google_client_secret.dat");
    sync_google_client_secret_from_settings_json_at(raw, &dat_path)
}

fn load_google_client_secret_dpapi() -> String {
    let dat_path = app_file_path("google_client_secret.dat");
    let Ok(raw) = std::fs::read_to_string(&dat_path) else {
        return String::new();
    };
    dpapi_decrypt_text(raw.trim()).unwrap_or_default().trim().to_string()
}

#[tauri::command]
async fn save_data_file(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    filename: String,
    content: String,
) -> Result<(), String> {
    let safe_name = match filename.as_str() {
        "water.txt"
        | "todo.txt"
        | "notes.txt"
        | "shelf.txt"
        | "settings.txt"
        | "clipboard.txt"
        | "focus.txt"
        | "notifications.txt"
        | "weather.txt"
        | "ai_history.txt"
        | "dock_pins.txt"
        | "cc_layout.txt"
        | "desktop_widgets.txt"
        | "quick_actions.txt"
        | "gtasks_deleted.txt" => filename,
        _ => return Err("Invalid data file name".to_string()),
    };
    ensure_data_file_window_allowed(window.label(), &safe_name, true)?;
    let name_for_worker = safe_name.clone();
    let widget_rev_opt = tauri::async_runtime::spawn_blocking(move || -> Result<Option<u64>, String> {
        let final_content = if name_for_worker == "settings.txt" {
            let (scrubbed, _) = scrub_embedded_vault_key_from_settings(&content);
            sync_google_client_secret_from_settings_json(&scrubbed)
        } else if name_for_worker == "shelf.txt" {
            sanitize_shelf_json_for_save(&content)
        } else if name_for_worker == "desktop_widgets.txt" {
            sanitize_desktop_widgets_json(&content)?
        } else {
            content
        };
        let path = app_file_path(&name_for_worker);
        let mut rev_opt: Option<u64> = None;
        if name_for_worker == "todo.txt" {
            let _todo_guard = TODO_FILE_LOCK
                .lock()
                .map_err(|_| "Todo file lock error".to_string())?;
            atomic_write_file(&path, final_content.as_bytes())?;
            TODO_FILE_REV.fetch_add(1, Ordering::SeqCst);
        } else if name_for_worker == "desktop_widgets.txt" {
            let _guard = WIDGET_FILE_LOCK.lock().map_err(|_| "Widget data lock error")?;
            atomic_write_file(&path, final_content.as_bytes())?;
            rev_opt = Some(WIDGET_FILE_REV.fetch_add(1, Ordering::SeqCst) + 1);
        } else {
            atomic_write_file(&path, final_content.as_bytes())?;
        }
        Ok(rev_opt)
    })
    .await
    .map_err(|e| e.to_string())??;

    emit_file_changed_notification(&app_handle, &safe_name, widget_rev_opt);
    Ok(())
}

#[tauri::command]
async fn load_data_file(window: tauri::Window, filename: String) -> Result<String, String> {
    let safe_name = match filename.as_str() {
        "water.txt"
        | "todo.txt"
        | "notes.txt"
        | "shelf.txt"
        | "settings.txt"
        | "clipboard.txt"
        | "focus.txt"
        | "notifications.txt"
        | "weather.txt"
        | "ai_history.txt"
        | "dock_pins.txt"
        | "cc_layout.txt"
        | "desktop_widgets.txt"
        | "quick_actions.txt"
        | "gtasks_deleted.txt" => filename,
        _ => return Err("Invalid data file name".to_string()),
    };
    ensure_data_file_window_allowed(window.label(), &safe_name, false)?;
    tauri::async_runtime::spawn_blocking(move || {
        let path = app_file_path(&safe_name);
        let mut file = match File::open(&path) {
            Ok(f) => f,
            Err(_) => return Ok(String::new()),
        };
        let mut content = String::new();
        file.read_to_string(&mut content)
            .map_err(|e| e.to_string())?;
        if safe_name == "settings.txt" {
            let (scrubbed, changed) = scrub_embedded_vault_key_from_settings(&content);
            let migrated = strip_google_client_secret_from_settings(&scrubbed);
            if changed || migrated != scrubbed {
                if migrated != scrubbed {
                    let _ = sync_google_client_secret_from_settings_json(&scrubbed);
                }
                let _ = atomic_write_file(&path, migrated.as_bytes());
            }
            return Ok(migrated);
        }
        if safe_name == "shelf.txt" {
            if !SHELF_DISK_RESTORED.swap(true, Ordering::SeqCst) {
                register_shelf_paths_from_disk_content(&content);
            }
        }
        Ok(content)
    })
    .await
    .map_err(|e| e.to_string())?
}

const BACKUP_SCHEMA_V1: &str = "island-backup-v1";
const BACKUP_JOURNAL_FILE: &str = ".backup_rollback.json";
const BACKUP_ALLOWLIST: &[&str] = &[
    "settings.txt",
    "todo.txt",
    "notes.txt",
    "dock_pins.txt",
    "cc_layout.txt",
    "desktop_widgets.txt",
    "quick_actions.txt",
    "water.txt",
    "focus.txt",
];

fn scrub_settings_for_backup(raw: &str) -> String {
    let (mut scrubbed, _) = scrub_embedded_vault_key_from_settings(raw);
    if let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&scrubbed) {
        if let Some(obj) = v.as_object_mut() {
            if let Some(sec) = obj.get("googleClientSecret") {
                let is_non_empty = match sec {
                    serde_json::Value::String(s) => !s.trim().is_empty(),
                    serde_json::Value::Null => false,
                    _ => true,
                };
                if is_non_empty {
                    obj.insert(
                        "googleClientSecret".to_string(),
                        serde_json::Value::String(String::new()),
                    );
                    if let Ok(s) = serde_json::to_string_pretty(&v) {
                        scrubbed = s;
                    }
                }
            }
        }
    }
    scrubbed
}

fn build_backup_envelope(
    files_map: serde_json::Map<String, serde_json::Value>,
) -> Result<String, String> {
    let mut clean_files = serde_json::Map::new();
    for &name in BACKUP_ALLOWLIST {
        if let Some(val) = files_map.get(name) {
            if let Some(s) = val.as_str() {
                let content = if name == "settings.txt" {
                    scrub_settings_for_backup(s)
                } else {
                    s.to_string()
                };
                clean_files.insert(name.to_string(), serde_json::Value::String(content));
            }
        }
    }
    let envelope = serde_json::json!({
        "schema": BACKUP_SCHEMA_V1,
        "version": env!("CARGO_PKG_VERSION"),
        "exported_at": now_unix_secs(),
        "files": serde_json::Value::Object(clean_files),
    });
    serde_json::to_string_pretty(&envelope).map_err(|e| e.to_string())
}

fn parse_and_validate_backup_envelope(raw_json: &str) -> Result<Vec<(String, String)>, String> {
    if raw_json.len() > MAX_BACKUP_JSON_BYTES {
        return Err("Backup payload exceeds 8 MiB limit".to_string());
    }
    let v: serde_json::Value =
        serde_json::from_str(raw_json).map_err(|e| format!("Invalid backup JSON: {}", e))?;
    let schema = v.get("schema").and_then(|s| s.as_str()).unwrap_or("");
    if schema != BACKUP_SCHEMA_V1 {
        return Err("Invalid backup schema".to_string());
    }
    let files_obj = v
        .get("files")
        .and_then(|f| f.as_object())
        .ok_or_else(|| "Missing files object in backup".to_string())?;

    let mut out = Vec::new();
    for (k, val) in files_obj {
        if !BACKUP_ALLOWLIST.contains(&k.as_str()) {
            continue;
        }
        let Some(raw_content) = val.as_str() else {
            continue;
        };
        let final_content = if k == "settings.txt" {
            scrub_settings_for_backup(raw_content)
        } else if k == "desktop_widgets.txt" {
            sanitize_desktop_widgets_json(raw_content)?
        } else {
            raw_content.to_string()
        };
        out.push((k.clone(), final_content));
    }
    Ok(out)
}

#[tauri::command]
async fn export_backup_json(window: tauri::Window) -> Result<String, String> {
    ensure_window_allowed(window.label(), &["settings"])?;
    tauri::async_runtime::spawn_blocking(|| {
        let mut map = serde_json::Map::new();
        for &name in BACKUP_ALLOWLIST {
            let path = app_file_path(name);
            if let Ok(content) = std::fs::read_to_string(&path) {
                map.insert(name.to_string(), serde_json::Value::String(content));
            }
        }
        build_backup_envelope(map)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn restore_backup_entry(target: &Path, name: &str, prev: Option<&[u8]>) -> Result<(), String> {
    match prev {
        Some(orig_bytes) => {
            atomic_write_file(target, orig_bytes).map_err(|e| format!("{}: {}", name, e))
        }
        None => match std::fs::remove_file(target) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{}: {}", name, e)),
        },
    }
}

fn recover_interrupted_backup_if_needed(base_dir: &Path) -> Result<bool, String> {
    let journal_path = base_dir.join(BACKUP_JOURNAL_FILE);
    let raw = match std::fs::read(&journal_path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(format!("Không thể đọc nhật ký khôi phục sao lưu: {}", e)),
    };
    let journal_entries: Vec<(String, Option<String>)> = serde_json::from_slice(&raw)
        .map_err(|e| format!("Nhật ký khôi phục sao lưu không hợp lệ: {}", e))?;

    let mut errs: Vec<String> = Vec::new();
    for (name, prev_b64) in journal_entries.iter().rev() {
        if !BACKUP_ALLOWLIST.contains(&name.as_str()) {
            errs.push(format!("{}: tên tệp không nằm trong danh sách cho phép", name));
            continue;
        }
        let target = base_dir.join(name);
        match prev_b64 {
            Some(b64) => match base64_decode(b64) {
                Ok(orig_bytes) => {
                    if let Err(e) = restore_backup_entry(&target, name, Some(&orig_bytes)) {
                        errs.push(e);
                    }
                }
                Err(e) => errs.push(format!("{}: lỗi giải mã base64 ({})", name, e)),
            },
            None => {
                if let Err(e) = restore_backup_entry(&target, name, None) {
                    errs.push(e);
                }
            }
        }
    }

    if !errs.is_empty() {
        return Err(format!("Lỗi khôi phục sao lưu gián đoạn: {}", errs.join("; ")));
    }
    if let Err(e) = std::fs::remove_file(&journal_path) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(format!("Không thể xóa nhật ký khôi phục sao lưu: {}", e));
        }
    }
    Ok(true)
}

fn apply_backup_entries_transactional(
    base_dir: &Path,
    entries: &[(String, String)],
    fail_after: Option<usize>,
) -> Result<usize, String> {
    apply_backup_entries_with_hook(base_dir, entries, fail_after, || {})
}

fn apply_backup_entries_with_hook<F>(
    base_dir: &Path,
    entries: &[(String, String)],
    fail_after: Option<usize>,
    mut before_rollback: F,
) -> Result<usize, String>
where
    F: FnMut(),
{
    let mut snapshots: Vec<(PathBuf, String, Option<Vec<u8>>)> = Vec::with_capacity(entries.len());
    let mut journal_entries: Vec<(String, Option<String>)> = Vec::with_capacity(entries.len());
    for (name, _) in entries {
        if !BACKUP_ALLOWLIST.contains(&name.as_str()) {
            return Err(format!("Tệp không thuộc danh sách sao lưu hợp lệ: {}", name));
        }
        let target = base_dir.join(name);
        let prev = match std::fs::read(&target) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("Không thể sao lưu trạng thái cũ của {}: {}", name, e)),
        };
        journal_entries.push((name.clone(), prev.as_deref().map(base64_encode)));
        snapshots.push((target, name.clone(), prev));
    }

    let journal_path = base_dir.join(BACKUP_JOURNAL_FILE);
    let journal_bytes = serde_json::to_vec(&journal_entries)
        .map_err(|e| format!("Không thể tạo nhật ký khôi phục sao lưu: {}", e))?;
    atomic_write_file(&journal_path, &journal_bytes)?;

    let mut written = 0usize;
    for (idx, (name, content)) in entries.iter().enumerate() {
        let res = if fail_after == Some(idx) {
            Err(format!("Lỗi giả lập khi ghi tệp sao lưu {}", name))
        } else {
            atomic_write_file(&snapshots[idx].0, content.as_bytes())
        };
        if let Err(err) = res {
            before_rollback();
            let mut rollback_errs: Vec<String> = Vec::new();
            for r_idx in (0..written).rev() {
                let (ref target, ref snap_name, ref prev) = snapshots[r_idx];
                if let Err(re) = restore_backup_entry(target, snap_name, prev.as_deref()) {
                    rollback_errs.push(re);
                }
            }
            if rollback_errs.is_empty() {
                let _ = std::fs::remove_file(&journal_path);
                return Err(err);
            }
            return Err(format!(
                "{} (lỗi rollback: {})",
                err,
                rollback_errs.join("; ")
            ));
        }
        written += 1;
    }

    if let Err(e) = std::fs::remove_file(&journal_path) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(format!("Không thể xóa nhật ký sao lưu {}: {}", BACKUP_JOURNAL_FILE, e));
        }
    }
    Ok(written)
}

#[tauri::command]
async fn import_backup_json(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    raw_json: String,
) -> Result<usize, String> {
    ensure_window_allowed(window.label(), &["settings"])?;
    let (count, items) = tauri::async_runtime::spawn_blocking(move || -> Result<(usize, Vec<(String, String)>), String> {
        let items = parse_and_validate_backup_envelope(&raw_json)?;
        let base_dir = APP_DATA_DIR.get_or_init(resolve_app_data_dir);
        let count = apply_backup_entries_transactional(base_dir, &items, None)?;
        Ok((count, items))
    })
    .await
    .map_err(|e| e.to_string())??;
    for (name, _) in &items {
        let widget_rev = if name == "desktop_widgets.txt" {
            Some(WIDGET_FILE_REV.fetch_add(1, Ordering::SeqCst) + 1)
        } else {
            None
        };
        emit_file_changed_notification(&app_handle, name, widget_rev);
    }
    Ok(count)
}

#[tauri::command]
fn log_water_drink(
    window: tauri::Window,
    amount_ml: u32,
    note: String,
) -> Result<String, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    let now = chrono_or_simple_time();
    let line = format!(
        "[{}] +{}ml - {}\n",
        now,
        amount_ml,
        if note.is_empty() { "Hydration" } else { &note }
    );
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(app_file_path("water.txt"))
        .map_err(|e| e.to_string())?;
    file.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    Ok(format!("Logged {}ml", amount_ml))
}

#[tauri::command]
fn get_water_history(window: tauri::Window) -> Result<Vec<String>, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    let file = match File::open(app_file_path("water.txt")) {
        Ok(f) => f,
        Err(_) => return Ok(Vec::new()),
    };
    let reader = BufReader::new(file);
    let mut lines = Vec::new();
    for line in reader.lines().flatten() {
        if !line.trim().is_empty() {
            lines.push(line);
        }
    }
    lines.reverse();
    if lines.len() > 20 {
        lines.truncate(20);
    }
    Ok(lines)
}

fn normalize_windows_run_exe_path(path: &std::path::Path) -> Result<String, String> {
    let raw = path
        .to_str()
        .ok_or_else(|| "Invalid exe path".to_string())?
        .trim()
        .trim_matches('"');
    let clean = if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", unc)
    } else if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        stripped.to_string()
    } else {
        raw.to_string()
    };
    let clean = clean.trim().to_string();
    if clean.is_empty() {
        return Err("Empty exe path".to_string());
    }
    Ok(clean)
}

fn format_windows_run_value(clean_exe: &str) -> String {
    format!("\"{}\"", clean_exe.trim().trim_matches('"'))
}

fn parse_windows_run_exe_path(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(after_quote) = trimmed.strip_prefix('"') {
        if let Some(end_q) = after_quote.find('"') {
            return after_quote[..end_q].trim().to_string();
        }
    }
    if let Some(idx) = trimmed.to_ascii_lowercase().find(".exe") {
        return trimmed[..idx + 4].trim().to_string();
    }
    trimmed.split_whitespace().next().unwrap_or("").to_string()
}

fn is_startup_approved_enabled(bytes: &[u8]) -> bool {
    bytes.is_empty() || (bytes[0] & 0x01) == 0
}

fn read_product_startup_entry(key: &RegKey) -> Option<(&'static str, String)> {
    [APP_PRODUCT_NAME, LEGACY_PRODUCT_NAME].into_iter().find_map(|name| {
        key.get_value::<String, _>(name).ok().map(|value| (name, value))
    })
}

fn autostart_entry_needs_repair(
    entry_name: &str,
    raw: &str,
    current_exe_clean: &str,
    parsed_exists: bool,
) -> bool {
    let parsed = parse_windows_run_exe_path(raw);
    if entry_name != APP_PRODUCT_NAME
        || parsed.is_empty()
        || parsed.starts_with(r"\\?\")
        || !raw.trim().starts_with('"')
        || !parsed_exists
    {
        return true;
    }
    !current_exe_clean.is_empty() && !parsed.eq_ignore_ascii_case(current_exe_clean)
}

fn apply_autostart(enable: bool) -> Result<bool, String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run_path = r"Software\Microsoft\Windows\CurrentVersion\Run";
    let approved_path = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    let (run_key, _) = hkcu.create_subkey(run_path).map_err(|e| e.to_string())?;

    let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_path = exe_path.canonicalize().unwrap_or(exe_path);
    let clean_exe = normalize_windows_run_exe_path(&exe_path)?;

    if enable {
        let value = format_windows_run_value(&clean_exe);
        run_key.set_value(APP_PRODUCT_NAME, &value)
            .map_err(|e| e.to_string())?;
        let verify_raw: String = run_key
            .get_value(APP_PRODUCT_NAME)
            .map_err(|e| format!("Không xác minh được khóa Run sau khi ghi: {e}"))?;
        if parse_windows_run_exe_path(&verify_raw).is_empty() {
            return Err("Khóa Run vừa ghi không hợp lệ".to_string());
        }

        // Đặt StartupApproved = enabled (02 00 00 00 ... 12 bytes)
        // Byte đầu chẵn (02) = enabled, lẻ (01/03/05...) = disabled
        if let Ok((approved_key, _)) = hkcu.create_subkey(approved_path) {
            let enabled_data: [u8; 12] = [0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            let val = winreg::RegValue {
                vtype: winreg::enums::RegType::REG_BINARY,
                bytes: enabled_data.to_vec().into(),
            };
            let _ = approved_key.set_raw_value(APP_PRODUCT_NAME, &val);
        }
    } else {
        let _ = run_key.delete_value(APP_PRODUCT_NAME);
        if let Ok(approved_key) = hkcu.open_subkey_with_flags(approved_path, winreg::enums::KEY_WRITE) {
            let _ = approved_key.delete_value(APP_PRODUCT_NAME);
        }
    }
    // A renamed startup entry must not launch both versions after sign-in.
    let _ = run_key.delete_value(LEGACY_PRODUCT_NAME);
    if let Ok(key) = hkcu.open_subkey_with_flags(approved_path, winreg::enums::KEY_WRITE) {
        let _ = key.delete_value(LEGACY_PRODUCT_NAME);
    }
    Ok(enable)
}

#[tauri::command]
fn set_autostart(window: tauri::Window, enable: bool) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["settings", "main", "notch_*"])?;
    apply_autostart(enable)
}

#[tauri::command]
fn get_autostart_status(window: tauri::Window) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run_path = r"Software\Microsoft\Windows\CurrentVersion\Run";
    let approved_path = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

    if let Ok(run_key) = hkcu.open_subkey(run_path) {
        if let Some((entry_name, val)) = read_product_startup_entry(&run_key) {
            let parsed = parse_windows_run_exe_path(&val);
            if parsed.is_empty() || parsed.starts_with(r"\\?\") || !std::path::Path::new(&parsed).exists() {
                return Ok(false);
            }
            if let Ok(approved_key) = hkcu.open_subkey(approved_path) {
                if let Ok(data) = approved_key.get_raw_value(entry_name) {
                    if !is_startup_approved_enabled(&data.bytes) {
                        return Ok(false);
                    }
                }
            }
            return Ok(true);
        }
    }
    Ok(false)
}

fn reconcile_autostart_on_boot(base_dir: &std::path::Path) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run_path = r"Software\Microsoft\Windows\CurrentVersion\Run";
    let approved_path = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    let run_entry = hkcu.open_subkey(run_path).ok().and_then(|key| read_product_startup_entry(&key));

    // Tôn trọng lựa chọn tắt khởi động của người dùng trong Task Manager / Windows Settings
    if let Ok(approved_key) = hkcu.open_subkey(approved_path) {
        let candidates = run_entry.as_ref().map(|(name,_)| vec![*name])
            .unwrap_or_else(|| vec![APP_PRODUCT_NAME, LEGACY_PRODUCT_NAME]);
        for name in candidates {
            if let Ok(data) = approved_key.get_raw_value(name) {
                if !is_startup_approved_enabled(&data.bytes) {
                    // Rename a disabled legacy entry without enabling it or losing its approval flag.
                    if name == LEGACY_PRODUCT_NAME && run_entry.as_ref().is_some_and(|(entry,_)| *entry == LEGACY_PRODUCT_NAME) {
                        if let Ok(exe) = std::env::current_exe() {
                            if let Ok(clean) = normalize_windows_run_exe_path(&exe) {
                                if let (Ok((approved, _)), Ok((run, _))) = (hkcu.create_subkey(approved_path), hkcu.create_subkey(run_path)) {
                                    if approved.set_raw_value(APP_PRODUCT_NAME, &data).is_ok()
                                        && run.set_value(APP_PRODUCT_NAME, &format_windows_run_value(&clean)).is_ok() {
                                        let _ = run.delete_value(LEGACY_PRODUCT_NAME);
                                        let _ = approved.delete_value(LEGACY_PRODUCT_NAME);
                                    }
                                }
                            }
                        }
                    }
                    return;
                }
                break;
            }
        }
    }

    if let Some((entry_name, raw)) = run_entry {
        let parsed = parse_windows_run_exe_path(&raw);
        let parsed_exists = !parsed.is_empty() && std::path::Path::new(&parsed).exists();
        let current_exe_clean = std::env::current_exe()
            .ok()
            .and_then(|p| {
                let p = p.canonicalize().unwrap_or(p);
                normalize_windows_run_exe_path(&p).ok()
            })
            .unwrap_or_default();
        if autostart_entry_needs_repair(entry_name, &raw, &current_exe_clean, parsed_exists) {
            let _ = apply_autostart(true);
        }
        return;
    }

    let settings_path = base_dir.join("settings.txt");
    if let Ok(raw_settings) = std::fs::read_to_string(settings_path) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw_settings) {
            if v.get("autostart").and_then(|x| x.as_bool()) == Some(true) {
                let _ = apply_autostart(true);
            }
        }
    }
}

fn validate_https_url(raw: &str) -> Result<String, String> {
    if raw.chars().any(|c| c.is_control()) {
        return Err("Invalid URL control characters".to_string());
    }
    let parsed = url::Url::parse(raw.trim()).map_err(|_| "Invalid URL".to_string())?;
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Only HTTPS URLs without credentials are allowed".to_string());
    }
    if parsed.host_str().is_none() {
        return Err("Missing URL host".to_string());
    }
    Ok(parsed.to_string())
}

pub(crate) fn validate_open_path_for_window(label: &str, path: &str) -> Result<String, String> {
    const SAFE_WIDGET_PATHS: &[&str] = &[
        "shell:RecycleBinFolder",
        "shell:Downloads",
        "shell:MyComputerFolder",
        "shell:My Pictures",
        "shell:Personal",
        "shell:My Music",
        "https://www.youtube.com",
    ];
    if path.is_empty() || path.chars().any(|c| c.is_control()) {
        return Err("Invalid path".to_string());
    }
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Invalid path".to_string());
    }
    if label == "desktop_widgets" || label.starts_with("desktop_widgets_") {
        if SAFE_WIDGET_PATHS.contains(&trimmed) {
            return Ok(trimmed.to_string());
        }
        return Err("Path not allowed for desktop widget".to_string());
    }
    if label == "settings" {
        return validate_https_url(trimmed);
    }
    if label == "main" || label.starts_with("notch_") {
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("https://") {
            return validate_https_url(trimmed);
        }
        if SAFE_WIDGET_PATHS.iter().any(|p| p.starts_with("shell:") && *p == trimmed) {
            return Ok(trimmed.to_string());
        }
        if lower.starts_with("http://")
            || lower.starts_with("file://")
            || lower.starts_with("shell:")
            || trimmed.starts_with(r"\\")
            || trimmed.starts_with("//")
            || trimmed.starts_with('/')
            || trimmed.starts_with('-')
        {
            return Err("Path scheme or prefix is not allowed".to_string());
        }
        const BLOCKED_EXTS: &[&str] = &[
            ".bat", ".cmd", ".ps1", ".vbs", ".vbe", ".hta", ".scr", ".pif", ".jse", ".wsf",
            ".wsh",
        ];
        if BLOCKED_EXTS.iter().any(|ext| lower.ends_with(ext)) {
            return Err("Blocked script or executable path".to_string());
        }
        let candidate = std::path::Path::new(trimmed);
        if !candidate.exists() {
            return Err("Path does not exist".to_string());
        }
        return Ok(trimmed.to_string());
    }
    Err(format!("Caller '{}' cannot open path", label))
}

#[tauri::command]
fn open_path_in_explorer(window: tauri::Window, path: String) -> Result<(), String> {
    ensure_window_allowed(
        window.label(),
        &[
            "main",
            "notch_*",
            "settings",
            "desktop_widgets",
            "desktop_widgets_*",
        ],
    )?;
    let validated = validate_open_path_for_window(window.label(), &path)?;
    let lower = validated.to_ascii_lowercase();
    if lower.ends_with(".islandtext") && !lower.starts_with("https://") && !lower.starts_with("shell:") {
        std::process::Command::new(system32_binary("notepad.exe"))
            .arg(&validated)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    std::process::Command::new(windows_binary("explorer.exe"))
        .arg(&validated)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub(crate) fn sanitize_shelf_url(raw: &str) -> Result<String, String> {
    if raw.contains('\r') || raw.contains('\n') || raw.chars().any(|c| c.is_control()) {
        return Err("Invalid URL characters".to_string());
    }
    let parsed = url::Url::parse(raw.trim()).map_err(|_| "Invalid URL".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err("Only http:// or https:// URLs are allowed".to_string());
    }
    let out = parsed.to_string();
    if out.contains('\r') || out.contains('\n') {
        return Err("Invalid URL characters".to_string());
    }
    Ok(out)
}

#[derive(Serialize, Clone, Debug)]
pub(crate) struct InstalledBrowser {
    pub id: String,
    pub name: String,
    pub exe_path: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RailLaunchPlan {
    ExplorerArg(String),
    ProgramWithArg { exe: String, arg: Option<String> },
}

fn extract_exe_from_registry_cmd(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else if let Some(pos) = trimmed.to_ascii_lowercase().find(".exe") {
        &trimmed[..pos + 4]
    } else {
        trimmed
    };
    let clean = candidate.trim();
    if clean.to_ascii_lowercase().ends_with(".exe") && std::path::Path::new(clean).is_file() {
        Some(clean.to_string())
    } else {
        None
    }
}

fn slug_browser_id(name: &str, exe: &str) -> String {
    let lower_exe = exe.to_ascii_lowercase();
    let lower_name = name.to_ascii_lowercase();
    if lower_exe.contains("chrome.exe") {
        return "chrome".to_string();
    }
    if lower_exe.contains("msedge.exe") {
        return "edge".to_string();
    }
    if lower_exe.contains("brave.exe") {
        return "brave".to_string();
    }
    if lower_exe.contains("firefox.exe") {
        return "firefox".to_string();
    }
    if lower_exe.contains("coccoc") || lower_name.contains("coc") {
        return "coccoc".to_string();
    }
    if lower_exe.contains("opera gx") {
        return "opera_gx".to_string();
    }
    if lower_exe.contains("opera") {
        return "opera".to_string();
    }
    if lower_exe.contains("vivaldi.exe") {
        return "vivaldi".to_string();
    }
    if lower_exe.contains("zen.exe") {
        return "zen".to_string();
    }
    if lower_exe.contains("arc.exe") {
        return "arc".to_string();
    }
    let slug: String = lower_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let trimmed = slug.trim_matches('_').to_string();
    if trimmed.is_empty() { "custom".to_string() } else { trimmed }
}

pub(crate) fn detect_installed_browsers() -> Vec<InstalledBrowser> {
    let mut out = vec![InstalledBrowser {
        id: "default".to_string(),
        name: "Mặc định Windows".to_string(),
        exe_path: String::new(),
    }];
    let mut seen_exes = std::collections::HashSet::<String>::new();
    let mut used_ids = std::collections::HashSet::<String>::new();
    used_ids.insert("default".to_string());

    let mut push_browser = |id_hint: &str, display_name: &str, exe_path: String| {
        if exe_path.is_empty() || !std::path::Path::new(&exe_path).is_file() {
            return;
        }
        let norm_exe = exe_path.to_ascii_lowercase();
        if !seen_exes.insert(norm_exe) {
            return;
        }
        let mut final_id = id_hint.to_string();
        if final_id.is_empty() || used_ids.contains(&final_id) {
            let base = if final_id.is_empty() { "browser" } else { id_hint };
            let mut n = 2;
            loop {
                let cand = format!("{}_{}", base, n);
                if !used_ids.contains(&cand) {
                    final_id = cand;
                    break;
                }
                n += 1;
            }
        }
        used_ids.insert(final_id.clone());
        out.push(InstalledBrowser {
            id: final_id,
            name: display_name.to_string(),
            exe_path,
        });
    };

    let pf = std::env::var_os("PROGRAMFILES").unwrap_or_default();
    let pf86 = std::env::var_os("PROGRAMFILES(X86)").unwrap_or_default();
    let local_app = std::env::var_os("LOCALAPPDATA").unwrap_or_default();
    let roots = [pf, pf86, local_app];

    let candidates: &[(&str, &str, &str)] = &[
        ("chrome", "Google Chrome", r"Google\Chrome\Application\chrome.exe"),
        ("edge", "Microsoft Edge", r"Microsoft\Edge\Application\msedge.exe"),
        ("brave", "Brave", r"BraveSoftware\Brave-Browser\Application\brave.exe"),
        ("coccoc", "Cốc Cốc", r"CocCoc\Browser\Application\browser.exe"),
        ("firefox", "Mozilla Firefox", r"Mozilla Firefox\firefox.exe"),
        ("opera_gx", "Opera GX", r"Programs\Opera GX\opera.exe"),
        ("opera_gx", "Opera GX", r"Opera GX\opera.exe"),
        ("opera", "Opera", r"Programs\Opera\opera.exe"),
        ("opera", "Opera", r"Opera\opera.exe"),
        ("vivaldi", "Vivaldi", r"Vivaldi\Application\vivaldi.exe"),
        ("zen", "Zen Browser", r"Zen Browser\zen.exe"),
        ("arc", "Arc", r"Programs\Arc\Arc.exe"),
    ];
    for (id, label, rel) in candidates {
        for root in &roots {
            if root.is_empty() {
                continue;
            }
            let p = PathBuf::from(root).join(rel);
            if p.is_file() {
                push_browser(id, label, p.to_string_lossy().to_string());
                break;
            }
        }
    }

    for hive_root in [
        winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER),
        winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE),
    ] {
        if let Ok(clients) = hive_root.open_subkey(r"SOFTWARE\Clients\StartMenuInternet") {
            for sub_name in clients.enum_keys().flatten() {
                if let Ok(sub) = clients.open_subkey(&sub_name) {
                    let disp: String = sub.get_value("").unwrap_or_else(|_| sub_name.clone());
                    if let Ok(cmd_key) = sub.open_subkey(r"shell\open\command") {
                        if let Ok(cmd_raw) = cmd_key.get_value::<String, _>("") {
                            if let Some(exe) = extract_exe_from_registry_cmd(&cmd_raw) {
                                let id = slug_browser_id(&disp, &exe);
                                push_browser(&id, disp.trim(), exe);
                            }
                        }
                    }
                }
            }
        }
    }

    out
}

pub(crate) fn validate_rail_shortcut(
    kind: &str,
    target: &str,
    browser: Option<&str>,
) -> Result<RailLaunchPlan, String> {
    if target.is_empty() || target.chars().any(|c| c.is_control()) {
        return Err("Đường dẫn hoặc URL không hợp lệ".to_string());
    }
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("Đường dẫn hoặc URL không được để trống".to_string());
    }
    match kind {
        "url" => {
            let clean_url = sanitize_shelf_url(trimmed)?;
            let b_trim = browser.unwrap_or("").trim();
            if b_trim.is_empty() || b_trim.eq_ignore_ascii_case("default") {
                return Ok(RailLaunchPlan::ExplorerArg(clean_url));
            }
            if b_trim.chars().any(|c| c.is_control()) {
                return Err("Tên trình duyệt không hợp lệ".to_string());
            }
            let installed = detect_installed_browsers();
            if let Some(found) = installed
                .into_iter()
                .find(|b| {
                    !b.exe_path.is_empty()
                        && (b.id.eq_ignore_ascii_case(b_trim)
                            || b.exe_path.eq_ignore_ascii_case(b_trim))
                })
            {
                return Ok(RailLaunchPlan::ProgramWithArg {
                    exe: found.exe_path,
                    arg: Some(clean_url),
                });
            }
            Err("Không tìm thấy trình duyệt đã chọn trong danh sách đã cài đặt".to_string())
        }
        "folder" => {
            const SAFE_SHELL_FOLDERS: &[&str] = &[
                "shell:Downloads",
                "shell:MyComputerFolder",
                "shell:Desktop",
                "shell:Personal",
                "shell:My Pictures",
                "shell:My Music",
                "shell:RecycleBinFolder",
            ];
            if SAFE_SHELL_FOLDERS.contains(&trimmed) {
                return Ok(RailLaunchPlan::ExplorerArg(trimmed.to_string()));
            }
            let lower = trimmed.to_ascii_lowercase();
            if lower.starts_with("shell:")
                || lower.starts_with("http://")
                || lower.starts_with("https://")
                || lower.starts_with("file://")
                || trimmed.starts_with(r"\\")
                || trimmed.starts_with("//")
                || trimmed.starts_with('/')
                || trimmed.starts_with('-')
            {
                return Err("Thư mục không hợp lệ".to_string());
            }
            let p = std::path::Path::new(trimmed);
            if p.is_dir() {
                return Ok(RailLaunchPlan::ExplorerArg(trimmed.to_string()));
            }
            Err("Thư mục không tồn tại".to_string())
        }
        "app" => {
            let lower = trimmed.to_ascii_lowercase();
            if lower.starts_with("shell:")
                || lower.starts_with("http://")
                || lower.starts_with("https://")
                || lower.starts_with("file://")
                || trimmed.starts_with(r"\\")
                || trimmed.starts_with("//")
                || trimmed.starts_with('/')
                || trimmed.starts_with('-')
            {
                return Err("Đường dẫn ứng dụng không hợp lệ".to_string());
            }
            const BLOCKED_EXTS: &[&str] = &[
                ".bat", ".cmd", ".ps1", ".vbs", ".vbe", ".hta", ".scr", ".pif", ".jse", ".wsf",
                ".wsh",
            ];
            if BLOCKED_EXTS.iter().any(|ext| lower.ends_with(ext)) {
                return Err("Không cho phép chạy tệp kịch bản".to_string());
            }
            if !lower.ends_with(".exe") && !lower.ends_with(".lnk") {
                return Err("Chỉ hỗ trợ ứng dụng .exe hoặc lối tắt .lnk".to_string());
            }
            let p = std::path::Path::new(trimmed);
            let Ok(canon) = std::fs::canonicalize(p) else {
                return Err("Không tìm thấy tệp ứng dụng".to_string());
            };
            let canon_str = canon.to_string_lossy().to_string();
            let canon_clean = canon_str.strip_prefix(r"\\?\").unwrap_or(&canon_str).to_string();
            if island_search::is_unc_or_device_path(&canon_clean) || !canon.is_file() {
                return Err("Đường dẫn ứng dụng không hợp lệ".to_string());
            }
            if is_blocked_lolbin_exe(&canon) {
                return Err("Không cho phép chạy công cụ hệ thống nguy hiểm".to_string());
            }
            if lower.ends_with(".lnk") {
                let (resolved_target, resolved_args) =
                    unsafe { island_search::resolve_shortcut_target_and_args(&canon_clean) }
                        .ok_or_else(|| "Không thể xác minh mục tiêu của lối tắt .lnk".to_string())?;
                let rt_trim = resolved_target.trim();
                let rt_lower = rt_trim.to_ascii_lowercase();
                if island_search::is_unc_or_device_path(rt_trim)
                    || BLOCKED_EXTS.iter().any(|ext| rt_lower.ends_with(ext))
                    || is_blocked_lolbin_exe(Path::new(rt_trim))
                    || island_search::has_suspicious_shortcut_args(&resolved_args)
                {
                    return Err("Lối tắt trỏ tới mục tiêu hoặc tham số không được phép".to_string());
                }
                Ok(RailLaunchPlan::ExplorerArg(canon_clean))
            } else {
                Ok(RailLaunchPlan::ProgramWithArg {
                    exe: canon_clean,
                    arg: None,
                })
            }
        }
        _ => Err("Loại nút nhanh không hợp lệ".to_string()),
    }
}

#[tauri::command]
fn list_installed_browsers(window: tauri::Window) -> Result<Vec<InstalledBrowser>, String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "settings", "desktop_widgets", "desktop_widgets_*"],
    )?;
    Ok(detect_installed_browsers())
}

#[tauri::command]
fn open_widget_rail_item(
    window: tauri::Window,
    kind: String,
    target: String,
    browser: Option<String>,
) -> Result<(), String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "settings", "desktop_widgets", "desktop_widgets_*"],
    )?;
    match validate_rail_shortcut(kind.trim(), &target, browser.as_deref())? {
        RailLaunchPlan::ExplorerArg(arg) => {
            std::process::Command::new(windows_binary("explorer.exe"))
                .arg(&arg)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        RailLaunchPlan::ProgramWithArg { exe, arg } => {
            let mut cmd = std::process::Command::new(&exe);
            if let Some(a) = arg {
                cmd.arg(&a);
            }
            cmd.spawn().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
fn create_shelf_snippet(
    window: tauri::Window,
    title: String,
    content: String,
    is_url: bool,
) -> Result<DroppedFileItem, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    let base_dir = app_file_path("shelf.txt")
        .parent()
        .map(|p| p.join("snippets"))
        .unwrap_or_else(|| PathBuf::from("snippets"));
    let _ = std::fs::create_dir_all(&base_dir);

    let safe_stem: String = title
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\n' | '\r' | '\t') {
                '_'
            } else {
                c
            }
        })
        .take(28)
        .collect::<String>()
        .trim()
        .to_string();
    let stem_clean = safe_stem.trim_matches(|c| c == '.' || c == ' ').to_string();
    let stem_upper = stem_clean.to_ascii_uppercase();
    let is_reserved_dos = matches!(
        stem_upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || (stem_upper.starts_with("COM")
        && stem_upper.len() == 4
        && stem_upper.as_bytes()[3].is_ascii_digit())
        || (stem_upper.starts_with("LPT")
            && stem_upper.len() == 4
            && stem_upper.as_bytes()[3].is_ascii_digit());
    let stem = if stem_clean.is_empty() || is_reserved_dos {
        "Doan_van".to_string()
    } else {
        stem_clean
    };
    let ext = if is_url { "url" } else { "islandtext" };
    let file_name = format!("{}.{}", stem, ext);
    let full_path = base_dir.join(&file_name);

    let payload = if is_url {
        let safe_url = sanitize_shelf_url(&content)?;
        format!("[InternetShortcut]\r\nURL={}\r\n", safe_url)
    } else {
        content
    };
    atomic_write_file(&full_path, payload.as_bytes())?;
    register_authorized_user_path(&full_path);
    let size_str = if is_url {
        "Liên kết .url".to_string()
    } else {
        format_file_size(payload.len() as u64)
    };
    Ok(DroppedFileItem {
        name: file_name,
        path: full_path.to_string_lossy().to_string(),
        size: size_str,
    })
}

#[tauri::command]
fn reveal_path_in_explorer(window: tauri::Window, path: String) -> Result<(), String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "quick_search", "overlay_full"],
    )?;
    let trimmed = path.trim();
    let lower = trimmed.to_ascii_lowercase();
    if trimmed.is_empty()
        || path.chars().any(|c| c.is_control())
        || trimmed.starts_with(r"\\")
        || trimmed.starts_with("//")
        || trimmed.starts_with('/')
        || trimmed.starts_with('-')
        || lower.starts_with("file://")
        || lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("shell:")
        || !std::path::Path::new(trimmed).exists()
    {
        return Err("Invalid path to reveal".to_string());
    }
    std::process::Command::new(windows_binary("explorer.exe"))
        .arg(format!("/select,{}", trimmed))
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn run_shutdown_once() {
    if SHUTDOWN_RAN.swap(true, Ordering::SeqCst) {
        return;
    }
    APP_EXITING.store(true, Ordering::SeqCst);
    island_wallpaper::set_app_exiting(true);
    GOOGLE_TASKS_AUTH_SEQ.fetch_add(1, Ordering::SeqCst);
    island_send::stop_current();
    island_audio::stop_loopback();
    island_music::shutdown_music();
    notify_telemetry_wake();

    let win_events_tid = WIN_EVENTS_TID.load(Ordering::Acquire);
    if win_events_tid != 0 {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                win_events_tid,
                windows::Win32::UI::WindowsAndMessaging::WM_QUIT,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(0),
            );
        }
    }

    island_wallpaper::stop_video_wallpaper_bounded(Duration::from_millis(800));
    TASKBAR_DESIRED_MODE.store(0, Ordering::Relaxed);
    island_shell::restore_taskbar();
    post_sync_tb_hook();
    island_taskbar_glass::shutdown_fast(&data_base_dir());
    TASKBAR_GLASS_ACTIVE.store(false, Ordering::Relaxed);
    island_shell::scene_unpark_all();
    island_system::restore_brightness();
    island_system::shutdown_keep_awake();
    island_preview::shutdown_quick_look();
    island_tools::cancel_active_convert();
}

#[tauri::command]
async fn exit_app(window: tauri::Window, app_handle: tauri::AppHandle) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    APP_EXITING.store(true, Ordering::SeqCst);
    island_wallpaper::set_app_exiting(true);
    let _ = tauri::async_runtime::spawn_blocking(run_shutdown_once).await;
    app_handle.exit(0);
    Ok(())
}

fn chrono_or_simple_time() -> String {
    #[repr(C)]
    struct SYSTEMTIME {
        w_year: u16,
        w_month: u16,
        w_day_of_week: u16,
        w_day: u16,
        w_hour: u16,
        w_minute: u16,
        w_second: u16,
        w_milliseconds: u16,
    }
    unsafe extern "system" {
        fn GetLocalTime(lp_system_time: *mut SYSTEMTIME);
    }
    let mut st = SYSTEMTIME {
        w_year: 0,
        w_month: 0,
        w_day_of_week: 0,
        w_day: 0,
        w_hour: 0,
        w_minute: 0,
        w_second: 0,
        w_milliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    format!("{:02}:{:02}:{:02}", st.w_hour, st.w_minute, st.w_second)
}

// ============================================================
// GOOGLE TASKS OAUTH 2.0 LOOPBACK & ĐỒNG BỘ 2 CHIỀU
// ============================================================
include!(concat!(env!("OUT_DIR"), "/embedded_vault.rs"));

fn vault_sha256_parts(parts: &[&[u8]]) -> [u8; 32] {
    use sha2::Digest;
    let mut hasher = sha2::Sha256::new();
    for p in parts {
        hasher.update(p);
    }
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn vault_hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut k0 = [0u8; 64];
    if key.len() > 64 {
        let hk = vault_sha256_parts(&[key]);
        k0[..32].copy_from_slice(&hk);
    } else {
        k0[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0u8; 64];
    let mut opad = [0u8; 64];
    for i in 0..64 {
        ipad[i] = k0[i] ^ 0x36;
        opad[i] = k0[i] ^ 0x5c;
    }
    let mut inner_parts: Vec<&[u8]> = Vec::with_capacity(parts.len() + 1);
    inner_parts.push(&ipad);
    inner_parts.extend_from_slice(parts);
    let mut inner = vault_sha256_parts(&inner_parts);
    let out = vault_sha256_parts(&[&opad, &inner]);
    zeroize_bytes(&mut k0);
    zeroize_bytes(&mut ipad);
    zeroize_bytes(&mut opad);
    zeroize_bytes(&mut inner);
    out
}

fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    std::hint::black_box(diff) == 0
}

fn unseal_vault_slot(
    master: &[u8; 32],
    salt: &[u8; 16],
    slot_id: u8,
    nonce: &[u8; 16],
    ct: &[u8],
    tag: &[u8; 32],
) -> Option<String> {
    if ct.len() < 2 {
        return None;
    }
    let slot_arr = [slot_id];
    let mut enc_key = vault_sha256_parts(&[b"nimovay.oauth.vault.v1.enc", master, salt, &slot_arr]);
    let mut mac_key = vault_sha256_parts(&[b"nimovay.oauth.vault.v1.mac", master, salt, &slot_arr]);
    let mut expected_tag = vault_hmac_sha256(&mac_key, &[&slot_arr, nonce, ct]);
    let tag_ok = ct_eq_32(&expected_tag, tag);
    zeroize_bytes(&mut mac_key);
    zeroize_bytes(&mut expected_tag);
    if !tag_ok {
        zeroize_bytes(&mut enc_key);
        return None;
    }

    let mut buf = ct.to_vec();
    for (idx, chunk) in buf.chunks_mut(32).enumerate() {
        let ctr = (idx as u32).to_be_bytes();
        let mut ks = vault_sha256_parts(&[&enc_key, nonce, &ctr]);
        for (b, k) in chunk.iter_mut().zip(ks.iter()) {
            *b ^= *k;
        }
        zeroize_bytes(&mut ks);
    }
    zeroize_bytes(&mut enc_key);

    let len = u16::from_be_bytes([buf[0], buf[1]]) as usize;
    if 2 + len > buf.len() {
        zeroize_bytes(&mut buf);
        return None;
    }
    let res = std::str::from_utf8(&buf[2..2 + len])
        .ok()
        .map(|s| s.trim().to_string());
    zeroize_bytes(&mut buf);
    res
}

fn decrypt_embedded_google_oauth_creds() -> (String, String) {
    if !embedded_vault::VAULT_PRESENT {
        return (String::new(), String::new());
    }
    let mut master = [0u8; 32];
    for i in 0..32 {
        master[i] = embedded_vault::VAULT_SHARE_0[i]
            ^ embedded_vault::VAULT_SHARE_1[i]
            ^ embedded_vault::VAULT_SHARE_2[i]
            ^ embedded_vault::VAULT_SHARE_3[i];
    }
    let cid = unseal_vault_slot(
        &master,
        &embedded_vault::VAULT_SALT,
        1,
        &embedded_vault::GOOGLE_CID_NONCE,
        embedded_vault::GOOGLE_CID_CT,
        &embedded_vault::GOOGLE_CID_TAG,
    );
    let csec = unseal_vault_slot(
        &master,
        &embedded_vault::VAULT_SALT,
        2,
        &embedded_vault::GOOGLE_CSEC_NONCE,
        embedded_vault::GOOGLE_CSEC_CT,
        &embedded_vault::GOOGLE_CSEC_TAG,
    );
    zeroize_bytes(&mut master);
    match (cid, csec) {
        (Some(id), Some(sec)) if !id.is_empty() && !sec.is_empty() => (id, sec),
        (Some(id), _) => {
            zeroize_string(id);
            (String::new(), String::new())
        }
        (_, Some(sec)) => {
            zeroize_string(sec);
            (String::new(), String::new())
        }
        _ => (String::new(), String::new()),
    }
}

static GOOGLE_TASKS_AUTH_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static GOOGLE_TASKS_SYNC_LOCK: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize, Clone, Default)]
struct GoogleTasksConfig {
    #[serde(default)]
    client_id: String,
    #[serde(default)]
    client_secret: String,
    #[serde(default)]
    access_token: String,
    #[serde(default)]
    refresh_token: String,
    #[serde(default)]
    expires_at: u64,
    #[serde(default)]
    email: String,
    #[serde(default)]
    last_sync: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct GoogleTasksStatus {
    connected: bool,
    email: String,
    last_sync: String,
    has_default_creds: bool,
    #[serde(default)]
    has_custom_secret: bool,
    client_id: String,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct TodoSyncItem {
    text: String,
    done: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    google_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    updated: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    due: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    local_dirty: bool,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct GoogleTasksSyncResult {
    todos: Vec<TodoSyncItem>,
    status: GoogleTasksStatus,
    added_to_google: usize,
    added_from_google: usize,
    updated_count: usize,
    deleted_count: usize,
}

pub(crate) fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

const DPAPI_PREFIX: &str = "DPAPI:v1:";
const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

#[repr(C)]
struct CryptDataBlob {
    cb_data: u32,
    pb_data: *mut u8,
}

#[link(name = "crypt32")]
unsafe extern "system" {
    fn CryptProtectData(
        p_data_in: *const CryptDataBlob,
        sz_data_descr: *const u16,
        p_optional_entropy: *const CryptDataBlob,
        pv_reserved: *mut std::ffi::c_void,
        p_prompt_struct: *const std::ffi::c_void,
        dw_flags: u32,
        p_data_out: *mut CryptDataBlob,
    ) -> i32;

    fn CryptUnprotectData(
        p_data_in: *const CryptDataBlob,
        ppsz_data_descr: *mut *mut u16,
        p_optional_entropy: *const CryptDataBlob,
        pv_reserved: *mut std::ffi::c_void,
        p_prompt_struct: *const std::ffi::c_void,
        dw_flags: u32,
        p_data_out: *mut CryptDataBlob,
    ) -> i32;
}

pub(crate) fn dpapi_encrypt_text(plain: &str) -> Result<String, String> {
    let bytes = plain.as_bytes();
    let blob_in = CryptDataBlob {
        cb_data: u32::try_from(bytes.len()).map_err(|_| "Input too large for DPAPI".to_string())?,
        pb_data: if bytes.is_empty() {
            std::ptr::null_mut()
        } else {
            bytes.as_ptr() as *mut u8
        },
    };
    let mut blob_out = CryptDataBlob {
        cb_data: 0,
        pb_data: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &blob_in,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut blob_out,
        )
    };
    if ok == 0 {
        return Err("DPAPI encryption failed".to_string());
    }
    let cipher = if blob_out.pb_data.is_null() || blob_out.cb_data == 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(blob_out.pb_data, blob_out.cb_data as usize) }.to_vec()
    };
    if !blob_out.pb_data.is_null() {
        unsafe {
            let _ = windows::Win32::Foundation::LocalFree(Some(
                windows::Win32::Foundation::HLOCAL(blob_out.pb_data as *mut std::ffi::c_void),
            ));
        }
    }
    Ok(format!("{}{}", DPAPI_PREFIX, base64_encode(&cipher)))
}

pub(crate) fn dpapi_decrypt_text(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let encoded = trimmed
        .strip_prefix(DPAPI_PREFIX)
        .ok_or_else(|| "Missing DPAPI prefix".to_string())?;
    let cipher = base64_decode(encoded)?;
    let blob_in = CryptDataBlob {
        cb_data: u32::try_from(cipher.len()).map_err(|_| "Input too large for DPAPI".to_string())?,
        pb_data: if cipher.is_empty() {
            std::ptr::null_mut()
        } else {
            cipher.as_ptr() as *mut u8
        },
    };
    let mut blob_out = CryptDataBlob {
        cb_data: 0,
        pb_data: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &blob_in,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut blob_out,
        )
    };
    if ok == 0 {
        return Err("DPAPI decryption failed".to_string());
    }
    let plain_bytes = if blob_out.pb_data.is_null() || blob_out.cb_data == 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(blob_out.pb_data, blob_out.cb_data as usize) }.to_vec()
    };
    if !blob_out.pb_data.is_null() {
        unsafe {
            let slice = std::slice::from_raw_parts_mut(blob_out.pb_data, blob_out.cb_data as usize);
            for b in slice.iter_mut() {
                std::ptr::write_volatile(b, 0);
            }
            let _ = windows::Win32::Foundation::LocalFree(Some(
                windows::Win32::Foundation::HLOCAL(blob_out.pb_data as *mut std::ffi::c_void),
            ));
        }
    }
    String::from_utf8(plain_bytes).map_err(|e| format!("Invalid UTF-8 after DPAPI decrypt: {}", e))
}

fn parse_google_tasks_config_raw(raw: &str) -> (GoogleTasksConfig, bool) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (GoogleTasksConfig::default(), false);
    }
    if trimmed.starts_with(DPAPI_PREFIX) {
        let cfg = dpapi_decrypt_text(trimmed)
            .ok()
            .and_then(|json| serde_json::from_str::<GoogleTasksConfig>(&json).ok())
            .unwrap_or_default();
        return (cfg, false);
    }
    let cfg = serde_json::from_str::<GoogleTasksConfig>(trimmed).unwrap_or_default();
    let needs_migrate = !cfg.refresh_token.trim().is_empty();
    (cfg, needs_migrate)
}

fn load_google_tasks_config() -> GoogleTasksConfig {
    let path = app_file_path("google_tasks.txt");
    match std::fs::read_to_string(&path) {
        Ok(raw) => {
            let (cfg, needs_migrate) = parse_google_tasks_config_raw(&raw);
            if needs_migrate {
                let _ = save_google_tasks_config(&cfg);
            }
            cfg
        }
        Err(_) => GoogleTasksConfig::default(),
    }
}

fn save_google_tasks_config(cfg: &GoogleTasksConfig) -> Result<(), String> {
    let path = app_file_path("google_tasks.txt");
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let encrypted = dpapi_encrypt_text(&json)?;
    atomic_write_file(&path, encrypted.as_bytes())
}

fn parse_google_client_secret_json(raw: &str) -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_str(raw).ok()?;
    let root = v.get("installed").or_else(|| v.get("web")).unwrap_or(&v);
    let cid = root.get("client_id").and_then(|x| x.as_str()).map(|s| s.trim()).unwrap_or("");
    let csec = root.get("client_secret").and_then(|x| x.as_str()).map(|s| s.trim()).unwrap_or("");
    if cid.is_empty() || csec.is_empty() {
        return None;
    }
    Some((cid.to_string(), csec.to_string()))
}

pub(crate) fn load_default_google_oauth_creds() -> (String, String) {
    for (id_key, sec_key) in [
        ("NIMOVAY_GOOGLE_CLIENT_ID", "NIMOVAY_GOOGLE_CLIENT_SECRET"),
        ("ISLAND_GOOGLE_CLIENT_ID", "ISLAND_GOOGLE_CLIENT_SECRET"),
    ] {
        if let (Ok(eid), Ok(esec)) = (std::env::var(id_key), std::env::var(sec_key)) {
            let cid = eid.trim();
            let csec = esec.trim();
            if !cid.is_empty() && !csec.is_empty() {
                return (cid.to_string(), csec.to_string());
            }
        }
    }

    let exact = app_file_path("client_secret.json");
    if let Ok(raw) = std::fs::read_to_string(&exact) {
        if let Some(pair) = parse_google_client_secret_json(&raw) {
            return pair;
        }
    }

    let dir = APP_DATA_DIR.get_or_init(resolve_app_data_dir);
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let fname = path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if fname.starts_with("client_secret") && fname.ends_with(".json") {
                if let Ok(raw) = std::fs::read_to_string(&path) {
                    if let Some(pair) = parse_google_client_secret_json(&raw) {
                        return pair;
                    }
                }
            }
        }
    }

    decrypt_embedded_google_oauth_creds()
}

pub(crate) fn load_settings_google_oauth_creds() -> (String, String) {
    let path = app_file_path("settings.txt");
    let cid = std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| {
            v.get("googleClientId")
                .and_then(|x| x.as_str())
                .map(|s| s.trim().to_string())
        })
        .unwrap_or_default();
    let dpapi_sec = load_google_client_secret_dpapi();
    let csec = if !dpapi_sec.is_empty() {
        dpapi_sec
    } else {
        std::fs::read_to_string(app_file_path("settings.txt"))
            .ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .and_then(|v| {
                v.get("googleClientSecret")
                    .and_then(|x| x.as_str())
                    .map(|s| s.trim().to_string())
            })
            .unwrap_or_default()
    };
    (cid, csec)
}

fn resolve_google_oauth_creds(
    cfg: &GoogleTasksConfig,
    override_id: Option<&str>,
    override_secret: Option<&str>,
) -> (String, String) {
    let mut cid = override_id
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let s = cfg.client_id.trim();
            if s.is_empty() { None } else { Some(s) }
        })
        .unwrap_or("")
        .to_string();

    let mut csec = override_secret
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let s = cfg.client_secret.trim();
            if s.is_empty() { None } else { Some(s) }
        })
        .unwrap_or("")
        .to_string();

    if cid.is_empty() || csec.is_empty() {
        let (set_id, set_sec) = load_settings_google_oauth_creds();
        if cid.is_empty() && !set_id.is_empty() {
            cid = set_id;
        }
        if csec.is_empty() && !set_sec.is_empty() {
            csec = set_sec;
        }
    }

    if cid.is_empty() || csec.is_empty() {
        let (def_id, def_sec) = load_default_google_oauth_creds();
        if cid.is_empty() && !def_id.is_empty() {
            cid = def_id;
        }
        if csec.is_empty() && !def_sec.is_empty() {
            csec = def_sec;
        }
    }

    (cid, csec)
}

fn build_google_tasks_status(cfg: &GoogleTasksConfig) -> GoogleTasksStatus {
    let (cid, _) = resolve_google_oauth_creds(cfg, None, None);
    let (def_id, def_sec) = load_default_google_oauth_creds();
    let has_custom_secret =
        !load_google_client_secret_dpapi().trim().is_empty() || !cfg.client_secret.trim().is_empty();
    GoogleTasksStatus {
        connected: !cfg.refresh_token.trim().is_empty(),
        email: cfg.email.clone(),
        last_sync: cfg.last_sync.clone(),
        has_default_creds: (!def_id.is_empty() && !def_sec.is_empty())
            || backend_google_oauth_available(),
        has_custom_secret,
        client_id: cid,
    }
}

pub(crate) fn url_decode_component(s: &str) -> String {
    let mut bytes: Vec<u8> = Vec::with_capacity(s.len());
    let raw = s.as_bytes();
    let mut i = 0usize;
    while i < raw.len() {
        if raw[i] == b'+' {
            bytes.push(b' ');
            i += 1;
        } else if raw[i] == b'%' && i + 2 < raw.len() {
            if let Ok(hex) = std::str::from_utf8(&raw[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    bytes.push(val);
                    i += 3;
                    continue;
                }
            }
            bytes.push(raw[i]);
            i += 1;
        } else {
            bytes.push(raw[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&bytes).to_string()
}

pub(crate) fn curl_post_form_secret(url: &str, form_body: &str, timeout_secs: u32) -> Result<String, String> {
    let mut cmd = std::process::Command::new(system32_binary("curl.exe"));
    cmd.creation_flags(CREATE_NO_WINDOW)
        .arg("-s")
        .arg("--max-redirs")
        .arg("0")
        .arg("--proto")
        .arg("=https")
        .arg("--max-time")
        .arg(timeout_secs.to_string())
        .arg("-K")
        .arg("-");

    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Không thể khởi động curl: {}", e))?;

    let mut cfg_buf = String::with_capacity(form_body.len() + 256);
    cfg_buf.push_str(&format!("url = \"{}\"\n", escape_curl_config_value(url)));
    cfg_buf.push_str("request = \"POST\"\n");
    cfg_buf.push_str("header = \"Content-Type: application/x-www-form-urlencoded\"\n");
    cfg_buf.push_str(&format!(
        "data-raw = \"{}\"\n",
        escape_curl_config_value(form_body)
    ));

    let write_res = if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(cfg_buf.as_bytes())
            .map_err(|e| format!("Lỗi gửi dữ liệu OAuth: {}", e))
    } else {
        Ok(())
    };
    zeroize_string(cfg_buf);
    write_res?;

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Lỗi chờ phản hồi OAuth: {}", e))?;
    if !output.status.success() {
        return Err(format!(
            "Lỗi kết nối Google OAuth (Mã {})",
            output.status.code().unwrap_or(-1)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub(crate) fn curl_http_json_bearer(
    method: &str,
    url: &str,
    json_body: Option<&str>,
    bearer_token: &str,
    timeout_secs: u32,
) -> Result<(u16, String), String> {
    curl_http_json_bearer_if_match(method, url, json_body, bearer_token, None, timeout_secs)
}

pub(crate) fn curl_http_json_bearer_if_match(
    method: &str,
    url: &str,
    json_body: Option<&str>,
    bearer_token: &str,
    if_match: Option<&str>,
    timeout_secs: u32,
) -> Result<(u16, String), String> {
    let mut cmd = std::process::Command::new(system32_binary("curl.exe"));
    cmd.creation_flags(CREATE_NO_WINDOW)
        .arg("-s")
        .arg("--max-redirs")
        .arg("0")
        .arg("--proto")
        .arg("=https")
        .arg("--max-time")
        .arg(timeout_secs.to_string())
        .arg("--write-out")
        .arg("\n%{http_code}")
        .arg("-K")
        .arg("-");

    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Không thể khởi động curl: {}", e))?;

    let body_len = json_body.map(|b| b.len()).unwrap_or(0);
    let mut cfg_buf = String::with_capacity(body_len + 380);
    cfg_buf.push_str(&format!("url = \"{}\"\n", escape_curl_config_value(url)));
    cfg_buf.push_str(&format!("request = \"{}\"\n", escape_curl_config_value(method)));
    cfg_buf.push_str("header = \"Content-Type: application/json; charset=utf-8\"\n");
    cfg_buf.push_str(&format!(
        "header = \"Authorization: Bearer {}\"\n",
        escape_curl_config_value(bearer_token.trim())
    ));
    if let Some(etag) = if_match.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        cfg_buf.push_str(&format!(
            "header = \"If-Match: {}\"\n",
            escape_curl_config_value(etag)
        ));
    }
    if let Some(body) = json_body {
        cfg_buf.push_str(&format!(
            "data-raw = \"{}\"\n",
            escape_curl_config_value(body)
        ));
    }

    let write_res = if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(cfg_buf.as_bytes())
            .map_err(|e| format!("Lỗi gửi request Google Tasks: {}", e))
    } else {
        Ok(())
    };
    zeroize_string(cfg_buf);
    write_res?;

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Lỗi chờ phản hồi Google Tasks: {}", e))?;
    if !output.status.success() {
        let code = output.status.code().unwrap_or(-1);
        return Err(format!("Không thể kết nối Google Tasks API (curl mã {})", code));
    }

    let raw = String::from_utf8_lossy(&output.stdout).to_string();
    if let Some((body_part, code_part)) = raw.trim_end().rsplit_once('\n') {
        let status_code = code_part.trim().parse::<u16>().unwrap_or(0);
        Ok((status_code, body_part.to_string()))
    } else {
        let status_code = raw.trim().parse::<u16>().unwrap_or(0);
        Ok((status_code, String::new()))
    }
}

pub(crate) fn fetch_google_user_email(access_token: &str) -> Option<String> {
    let (status, body) = curl_http_json_bearer(
        "GET",
        "https://www.googleapis.com/oauth2/v2/userinfo",
        None,
        access_token,
        8,
    )
    .ok()?;
    if status != 200 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    v.get("email")
        .and_then(|e| e.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn refresh_google_access_token(cfg: &mut GoogleTasksConfig) -> Result<String, String> {
    if cfg.refresh_token.trim().is_empty() {
        return Err("Chưa liên kết tài khoản Google Tasks".to_string());
    }
    let (cid, csec) = resolve_google_oauth_creds(cfg, None, None);
    let raw = if !cid.is_empty() && !csec.is_empty() {
        let form = format!(
            "client_id={}&client_secret={}&refresh_token={}&grant_type=refresh_token",
            url_encode(&cid),
            url_encode(&csec),
            url_encode(cfg.refresh_token.trim())
        );
        curl_post_form_secret("https://oauth2.googleapis.com/token", &form, 12)?
    } else if backend_google_oauth_available() {
        backend_refresh_google_token(cfg.refresh_token.trim())?
    } else {
        return Err("Thiếu Client ID hoặc Client Secret cho Google OAuth. Hãy nạp client_secret.json trong Cài đặt → Lịch, Việc & Sức khỏe.".to_string());
    };
    let v: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|_| "Phản hồi làm mới token Google không hợp lệ".to_string())?;
    if let Some(err) = v.get("error").and_then(|e| e.as_str()) {
        let desc = v
            .get("error_description")
            .and_then(|d| d.as_str())
            .unwrap_or(err);
        if err == "invalid_grant" {
            cfg.access_token.clear();
            cfg.refresh_token.clear();
            cfg.expires_at = 0;
            let _ = save_google_tasks_config(cfg);
            return Err("Phiên đăng nhập Google đã hết hạn hoặc bị thu hồi. Vui lòng liên kết lại.".to_string());
        }
        return Err(format!("Lỗi làm mới token Google: {}", desc));
    }
    let new_token = v
        .get("access_token")
        .and_then(|t| t.as_str())
        .ok_or_else(|| "Google không trả về access_token mới".to_string())?
        .to_string();
    let expires_in = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600);
    cfg.access_token = new_token.clone();
    cfg.expires_at = now_unix_secs() + expires_in;
    if cfg.email.is_empty() {
        if let Some(mail) = fetch_google_user_email(&new_token) {
            cfg.email = mail;
        }
    }
    save_google_tasks_config(cfg)?;
    Ok(new_token)
}

#[tauri::command]
fn google_tasks_get_status(window: tauri::Window) -> Result<GoogleTasksStatus, String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "settings", "desktop_widgets", "desktop_widgets_*"],
    )?;
    let cfg = load_google_tasks_config();
    Ok(build_google_tasks_status(&cfg))
}

pub(crate) fn revoke_google_oauth_token_best_effort(token: &str) {
    let t = token.trim();
    if t.is_empty() {
        return;
    }
    let body = format!("token={}", url_encode(t));
    let _ = curl_post_form_secret("https://oauth2.googleapis.com/revoke", &body, 5);
}

#[tauri::command]
async fn google_tasks_disconnect(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    let mut cfg = load_google_tasks_config();
    let tok_to_revoke = if !cfg.refresh_token.trim().is_empty() {
        cfg.refresh_token.clone()
    } else {
        cfg.access_token.clone()
    };
    cfg.access_token.clear();
    cfg.refresh_token.clear();
    cfg.expires_at = 0;
    cfg.email.clear();
    cfg.last_sync.clear();
    save_google_tasks_config(&cfg)?;
    cleanup_token_backups_for_file("google_tasks.txt");
    if !tok_to_revoke.trim().is_empty() {
        std::thread::spawn(move || {
            revoke_google_oauth_token_best_effort(&tok_to_revoke);
        });
    }
    let st = build_google_tasks_status(&cfg);
    emit_to_allowed_windows(
        &app_handle,
        &["main", "notch_*", "settings", "desktop_widgets", "desktop_widgets_*"],
        "island-google-tasks-auth",
        &st,
    );
    Ok(true)
}

#[tauri::command]
async fn google_tasks_start_auth(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    client_id: Option<String>,
    client_secret: Option<String>,
) -> Result<GoogleTasksStatus, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    let seq = GOOGLE_TASKS_AUTH_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    let app_for_emit = app_handle.clone();

    tauri::async_runtime::spawn_blocking(move || -> Result<GoogleTasksStatus, String> {
        let mut cfg = load_google_tasks_config();
        let ov_id = client_id.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty());
        let ov_sec = client_secret.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty());
        if let Some(id_val) = ov_id {
            cfg.client_id = id_val.to_string();
        }
        if let Some(sec_val) = ov_sec {
            cfg.client_secret = sec_val.to_string();
        }
        if cfg.client_id.trim().is_empty() || cfg.client_secret.trim().is_empty() {
            let (set_id, set_sec) = load_settings_google_oauth_creds();
            if cfg.client_id.trim().is_empty() && !set_id.is_empty() {
                cfg.client_id = set_id;
            }
            if cfg.client_secret.trim().is_empty() && !set_sec.is_empty() {
                cfg.client_secret = set_sec;
            }
        }
        let (custom_id, custom_sec) = resolve_google_oauth_creds(&cfg, ov_id, ov_sec);
        let use_backend_oauth = custom_id.is_empty() || custom_sec.is_empty();
        let (eff_id, eff_sec) = if !use_backend_oauth {
            (custom_id, custom_sec)
        } else if backend_google_oauth_available() {
            (backend_fetch_google_client_id()?, String::new())
        } else {
            return Err("Thiếu Client ID hoặc Client Secret cho Google OAuth. Hãy nạp tệp client_secret.json hoặc dán Client ID & Client Secret trong Cài đặt.".to_string());
        };
        let _ = save_google_tasks_config(&cfg);

        let listener = std::net::TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("Không thể mở cổng Loopback OAuth: {}", e))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Lỗi đọc cổng Loopback: {}", e))?
            .port();
        let _ = listener.set_nonblocking(true);

        let redirect_uri = format!("http://127.0.0.1:{}/callback", port);
        let state_token = base64url_no_pad(&csprng_bytes(24)?);
        let code_verifier = base64url_no_pad(&csprng_bytes(32)?);
        let code_challenge = pkce_s256_challenge(&code_verifier);
        let scope = "https://www.googleapis.com/auth/tasks https://www.googleapis.com/auth/userinfo.email";
        let auth_url = format!(
            "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&state={}&code_challenge={}&code_challenge_method=S256",
            url_encode(&eff_id),
            url_encode(&redirect_uri),
            url_encode(scope),
            url_encode(&state_token),
            url_encode(&code_challenge)
        );

        app_for_emit
            .opener()
            .open_url(&auth_url, None::<&str>)
            .map_err(|e| format!("Không thể mở trình duyệt đăng nhập Google: {}", e))?;

        let deadline = Instant::now() + Duration::from_secs(180);
        let mut auth_code: Option<String> = None;
        let mut bad_state_attempts = 0u8;

        while Instant::now() < deadline {
            if GOOGLE_TASKS_AUTH_SEQ.load(Ordering::SeqCst) != seq {
                return Err("Đã hủy phiên đăng nhập cũ do có yêu cầu mới.".to_string());
            }
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
                    let mut buf = [0u8; 4096];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let first_line = req.lines().next().unwrap_or("");
                    let target = first_line.split_whitespace().nth(1).unwrap_or("/");

                    if !target.starts_with("/callback") {
                        let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                        let _ = stream.write_all(resp.as_bytes());
                        let _ = stream.flush();
                        continue;
                    }

                    let query = target.split_once('?').map(|(_, q)| q).unwrap_or("");
                    let mut code_val: Option<String> = None;
                    let mut err_val: Option<String> = None;
                    let mut ret_state: Option<String> = None;
                    let mut ret_scope: Option<String> = None;

                    for pair in query.split('&') {
                        if let Some((k, v)) = pair.split_once('=') {
                            match k {
                                "code" => code_val = Some(url_decode_component(v)),
                                "error" => err_val = Some(url_decode_component(v)),
                                "state" => ret_state = Some(url_decode_component(v)),
                                "scope" => ret_scope = Some(url_decode_component(v)),
                                _ => {}
                            }
                        }
                    }

                    let state_matches = ret_state
                        .as_deref()
                        .is_some_and(|s| constant_time_str_eq(s, &state_token));
                    if !state_matches {
                        let html = "<!doctype html><html lang='vi'><meta charset='utf-8'><body style='font-family:Segoe UI,sans-serif;background:#0d1117;color:#f0f6fc;display:grid;place-items:center;height:100vh;margin:0'><div><h2 style='display:flex;align-items:center;gap:8px'><svg width='20' height='20' viewBox='0 0 24 24' fill='none' stroke='#fbbf24' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><circle cx='12' cy='12' r='9'/><path d='M12 8v5M12 16.5v.5'/></svg>State xác thực không khớp</h2></div></body></html>";
                        let resp = format!(
                            "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            html.as_bytes().len(),
                            html
                        );
                        let _ = stream.write_all(resp.as_bytes());
                        let _ = stream.flush();
                        bad_state_attempts = bad_state_attempts.saturating_add(1);
                        if bad_state_attempts >= 8 {
                            return Err("Mã state OAuth không hợp lệ".to_string());
                        }
                        continue;
                    }

                    if let Some(err_str) = err_val {
                        let safe_err = island_send::escape_html(&err_str);
                        let html = format!(
                            "<!doctype html><html lang='vi'><meta charset='utf-8'><body style='font-family:Segoe UI,sans-serif;background:#0d1117;color:#f0f6fc;display:grid;place-items:center;height:100vh;margin:0'><div style='text-align:center;padding:28px;border:1px solid #30363d;border-radius:14px;background:#161b22'><h2 style='display:flex;align-items:center;justify-content:center;gap:8px'><svg width='20' height='20' viewBox='0 0 24 24' fill='none' stroke='#f87171' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><circle cx='12' cy='12' r='9'/><path d='m15 9-6 6M9 9l6 6'/></svg>Liên kết bị hủy ({})</h2><p>Bạn có thể đóng tab này và quay lại Nimovay.</p></div></body></html>",
                            safe_err
                        );
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            html.as_bytes().len(),
                            html
                        );
                        let _ = stream.write_all(resp.as_bytes());
                        let _ = stream.flush();
                        return Err(format!("Đăng nhập Google bị từ chối: {}", err_str));
                    }

                    if let Some(code_str) = code_val {
                        if ret_scope
                            .as_deref()
                            .map(|s| !s.contains("auth/tasks"))
                            .unwrap_or(false)
                        {
                            let html = "<!doctype html><html lang='vi'><meta charset='utf-8'><body style='font-family:Segoe UI,sans-serif;background:#0d1117;color:#f0f6fc;display:grid;place-items:center;height:100vh;margin:0'><div style='max-width:460px;text-align:center;padding:28px;border:1px solid #f59e0b;border-radius:14px;background:#161b22'><h2 style='color:#fbbf24;margin:0 0 10px;display:flex;align-items:center;justify-content:center;gap:8px'><svg width='20' height='20' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><circle cx='12' cy='12' r='9'/><path d='M12 8v5M12 16.5v.5'/></svg>Bạn chưa tích chọn quyền Google Tasks!</h2><p style='line-height:1.5;color:#cbd5e1'>Khi đăng nhập Google, ở bước cấp quyền bạn cần <b>tích vào ô vuông Google Tasks (Create, edit, organize, and delete all your tasks)</b> trước khi bấm <b>Continue / Tiếp tục</b>.</p><p style='color:#94a3b8;font-size:13px'>Hãy đóng tab này và bấm <b>Liên kết</b> lại trong Nimovay.</p></div></body></html>";
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                html.as_bytes().len(),
                                html
                            );
                            let _ = stream.write_all(resp.as_bytes());
                            let _ = stream.flush();
                            return Err("Bạn chưa tích chọn ô cấp quyền Google Tasks trên trang Google. Hãy bấm Liên kết lại và tích vào ô vuông quyền Google Tasks!".to_string());
                        }
                        let html = "<!doctype html><html lang='vi'><meta charset='utf-8'><body style='font-family:Segoe UI,sans-serif;background:#0b1020;color:#fff;display:grid;place-items:center;height:100vh;margin:0'><div style='text-align:center;padding:30px 36px;border:1px solid rgba(56,189,248,.4);border-radius:16px;background:rgba(20,28,48,.92);box-shadow:0 12px 36px rgba(0,0,0,.5)'><h2 style='margin:0 0 8px;color:#38bdf8;display:flex;align-items:center;justify-content:center;gap:8px'><svg width='20' height='20' viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2.2' stroke-linecap='round' stroke-linejoin='round' aria-hidden='true'><path d='m5 12 4.5 4.5 9.5-9.5'/></svg>Liên kết Google Tasks thành công!</h2><p style='margin:0;color:rgba(255,255,255,.78)'>Bạn có thể đóng tab trình duyệt này và quay lại Nimovay.</p></div></body></html>";
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            html.as_bytes().len(),
                            html
                        );
                        let _ = stream.write_all(resp.as_bytes());
                        let _ = stream.flush();
                        auth_code = Some(code_str);
                        break;
                    }
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => {
                    return Err(format!("Lỗi kết nối loopback OAuth: {}", e));
                }
            }
        }

        let code = auth_code.ok_or_else(|| "Hết thời gian chờ đăng nhập Google (180 giây).".to_string())?;
        let raw_tok = if use_backend_oauth {
            backend_exchange_google_code(&code, &redirect_uri, &code_verifier)?
        } else {
            let form = format!(
                "code={}&client_id={}&client_secret={}&redirect_uri={}&code_verifier={}&grant_type=authorization_code",
                url_encode(&code),
                url_encode(&eff_id),
                url_encode(&eff_sec),
                url_encode(&redirect_uri),
                url_encode(&code_verifier)
            );
            curl_post_form_secret("https://oauth2.googleapis.com/token", &form, 15)?
        };
        let tv: serde_json::Value = serde_json::from_str(&raw_tok)
            .map_err(|_| format!("Lỗi đọc token từ Google: {}", raw_tok))?;
        if let Some(err) = tv.get("error").and_then(|e| e.as_str()) {
            let desc = tv
                .get("error_description")
                .and_then(|d| d.as_str())
                .unwrap_or(err);
            return Err(format!("Google từ chối cấp token: {}", desc));
        }
        let granted_scope = tv.get("scope").and_then(|s| s.as_str()).unwrap_or("");
        if !granted_scope.contains("auth/tasks") {
            return Err("Chưa cấp quyền Google Tasks (thiếu tích chọn ô vuông quyền Tasks). Vui lòng liên kết lại!".to_string());
        }

        let access_token = tv
            .get("access_token")
            .and_then(|t| t.as_str())
            .ok_or_else(|| "Google không trả về access_token".to_string())?
            .to_string();
        let refresh_token = tv
            .get("refresh_token")
            .and_then(|t| t.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| cfg.refresh_token.clone());
        if refresh_token.is_empty() {
            return Err("Không nhận được refresh_token từ Google. Vui lòng thử cấp quyền lại.".to_string());
        }
        let expires_in = tv.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600);

        cfg.access_token = access_token.clone();
        cfg.refresh_token = refresh_token;
        cfg.expires_at = now_unix_secs() + expires_in;
        if let Some(mail) = fetch_google_user_email(&access_token) {
            cfg.email = mail;
        }
        save_google_tasks_config(&cfg)?;

        let existing_todos: Vec<TodoSyncItem> = std::fs::read_to_string(app_file_path("todo.txt"))
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<TodoSyncItem>>(&raw).ok())
            .unwrap_or_default();
        if let Ok(sync_res) = run_google_tasks_sync_blocking(&app_for_emit, existing_todos, Vec::new()) {
            return Ok(sync_res.status);
        }

        let status = build_google_tasks_status(&cfg);
        emit_to_allowed_windows(
            &app_for_emit,
            &["main", "notch_*", "settings", "desktop_widgets", "desktop_widgets_*"],
            "island-google-tasks-auth",
            &status,
        );
        Ok(status)
    })
    .await
    .map_err(|e| format!("Google auth task error: {}", e))?
}

#[derive(Clone)]
struct RemoteGoogleTask {
    id: String,
    title: String,
    done: bool,
    updated: Option<String>,
    notes: Option<String>,
    due: Option<String>,
    position: String,
}

fn fetch_remote_google_tasks(cfg: &mut GoogleTasksConfig) -> Result<Vec<RemoteGoogleTask>, String> {
    let mut token = if cfg.access_token.trim().is_empty() || now_unix_secs() + 60 >= cfg.expires_at {
        refresh_google_access_token(cfg)?
    } else {
        cfg.access_token.clone()
    };

    let mut out = Vec::new();
    let mut page_token: Option<String> = None;

    for _ in 0..20 {
        let mut url = "https://tasks.googleapis.com/tasks/v1/lists/@default/tasks?showCompleted=true&showHidden=true&maxResults=100".to_string();
        if let Some(ref pt) = page_token {
            url.push_str("&pageToken=");
            url.push_str(&url_encode(pt));
        }

        let (mut code, mut body) = curl_http_json_bearer("GET", &url, None, &token, 12)?;
        if code == 401 {
            token = refresh_google_access_token(cfg)?;
            let retry = curl_http_json_bearer("GET", &url, None, &token, 12)?;
            code = retry.0;
            body = retry.1;
        }
        if code == 403 {
            cfg.access_token.clear();
            cfg.refresh_token.clear();
            cfg.expires_at = 0;
            let _ = save_google_tasks_config(cfg);
            return Err("Chưa cấp quyền Google Tasks (bạn quên tích ô vuông quyền Tasks khi đăng nhập). Đã đặt lại — vui lòng bấm Liên kết lại và tích chọn ô cấp quyền!".to_string());
        }
        if !(200..300).contains(&code) {
            return Err(format!("Google Tasks API trả về mã {} khi tải danh sách", code));
        }

        let v: serde_json::Value = serde_json::from_str(&body)
            .map_err(|_| "Dữ liệu Google Tasks trả về không hợp lệ".to_string())?;
        if let Some(arr) = v.get("items").and_then(|x| x.as_array()) {
            for item in arr {
                if item.get("deleted").and_then(|d| d.as_bool()).unwrap_or(false) {
                    continue;
                }
                if item.get("hidden").and_then(|d| d.as_bool()).unwrap_or(false)
                    && item.get("status").and_then(|s| s.as_str()) != Some("completed")
                {
                    continue;
                }
                let id = match item.get("id").and_then(|s| s.as_str()) {
                    Some(s) if !s.trim().is_empty() => s.trim().to_string(),
                    _ => continue,
                };
                let title = item
                    .get("title")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if title.is_empty() {
                    continue;
                }
                let done = item.get("status").and_then(|s| s.as_str()) == Some("completed");
                let updated = item.get("updated").and_then(|s| s.as_str()).map(|s| s.to_string());
                let notes = item.get("notes").and_then(|s| s.as_str()).map(|s| s.to_string());
                let due = item.get("due").and_then(|s| s.as_str()).map(|s| s.to_string());
                let position = item
                    .get("position")
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_string();
                out.push(RemoteGoogleTask {
                    id,
                    title,
                    done,
                    updated,
                    notes,
                    due,
                    position,
                });
            }
        }

        match v
            .get("nextPageToken")
            .and_then(|s| s.as_str())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            Some(next_pt) => page_token = Some(next_pt.to_string()),
            None => break,
        }
    }
    Ok(out)
}

fn apply_patch_outcome(
    item: &mut TodoSyncItem,
    status_code: u16,
    resp_updated: Option<String>,
    fallback_updated: Option<String>,
) -> bool {
    if (200..300).contains(&status_code) {
        item.updated = resp_updated.or(fallback_updated);
        item.local_dirty = false;
        true
    } else {
        false
    }
}

fn normalize_google_task_notes(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn normalize_google_task_due_ymd(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    if s.len() < 10 || !s.is_char_boundary(10) {
        return None;
    }
    let ymd = &s[..10];
    let b = ymd.as_bytes();
    if b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    if !(b[0..4].iter().all(u8::is_ascii_digit)
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[8..10].iter().all(u8::is_ascii_digit))
    {
        return None;
    }
    let month: u8 = ymd[5..7].parse().ok()?;
    let day: u8 = ymd[8..10].parse().ok()?;
    if (1..=12).contains(&month) && (1..=31).contains(&day) {
        Some(ymd.to_string())
    } else {
        None
    }
}

fn format_google_task_due_rfc3339(raw: Option<&str>) -> Option<String> {
    normalize_google_task_due_ymd(raw).map(|ymd| format!("{}T00:00:00.000Z", ymd))
}

fn google_task_differs_from_remote(item: &TodoSyncItem, rt: &RemoteGoogleTask) -> bool {
    item.text.trim() != rt.title.trim()
        || item.done != rt.done
        || normalize_google_task_notes(item.notes.as_deref())
            != normalize_google_task_notes(rt.notes.as_deref())
        || normalize_google_task_due_ymd(item.due.as_deref())
            != normalize_google_task_due_ymd(rt.due.as_deref())
}

fn build_google_task_patch_body(gid: &str, item: &TodoSyncItem) -> serde_json::Value {
    let mut body_obj = serde_json::json!({
        "id": gid,
        "title": item.text,
        "status": if item.done { "completed" } else { "needsAction" },
        "notes": normalize_google_task_notes(item.notes.as_deref()).unwrap_or_default(),
        "due": match format_google_task_due_rfc3339(item.due.as_deref()) {
            Some(d) => serde_json::Value::String(d),
            None => serde_json::Value::Null,
        }
    });
    if !item.done {
        if let Some(map) = body_obj.as_object_mut() {
            map.insert("completed".to_string(), serde_json::Value::Null);
        }
    }
    body_obj
}

fn build_google_task_post_body(item: &TodoSyncItem) -> serde_json::Value {
    let mut body_obj = serde_json::json!({
        "title": item.text,
        "status": if item.done { "completed" } else { "needsAction" }
    });
    if let Some(map) = body_obj.as_object_mut() {
        if let Some(notes) = normalize_google_task_notes(item.notes.as_deref()) {
            map.insert("notes".to_string(), serde_json::Value::String(notes));
        }
        if let Some(due) = format_google_task_due_rfc3339(item.due.as_deref()) {
            map.insert("due".to_string(), serde_json::Value::String(due));
        }
    }
    body_obj
}

fn merge_concurrent_local_todos(
    mut merged: Vec<TodoSyncItem>,
    disk_latest: Vec<TodoSyncItem>,
) -> Vec<TodoSyncItem> {
    for mut disk_item in disk_latest {
        if !disk_item.local_dirty {
            continue;
        }
        let clean_text = disk_item.text.trim().to_string();
        if clean_text.is_empty() {
            continue;
        }
        disk_item.text = clean_text.clone();

        if let Some(gid) = disk_item
            .google_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if let Some(target) = merged
                .iter_mut()
                .find(|m| m.google_id.as_deref() == Some(gid))
            {
                target.text = clean_text;
                target.done = disk_item.done;
                target.notes = disk_item.notes;
                target.due = disk_item.due;
                target.local_dirty = true;
            }
        } else if disk_item.google_id.is_none() {
            if let Some(target) = merged
                .iter_mut()
                .find(|m| m.text.trim().eq_ignore_ascii_case(&clean_text))
            {
                target.text = clean_text;
                target.done = disk_item.done;
                target.notes = disk_item.notes;
                target.due = disk_item.due;
                target.local_dirty = true;
            } else {
                merged.push(disk_item);
            }
        }
    }
    merged
}

fn run_google_tasks_sync_blocking(
    app_for_emit: &tauri::AppHandle,
    local_todos: Vec<TodoSyncItem>,
    deleted_google_ids: Vec<String>,
) -> Result<GoogleTasksSyncResult, String> {
    let _guard = GOOGLE_TASKS_SYNC_LOCK
        .lock()
        .map_err(|_| "Sync lock error".to_string())?;
    let start_rev = TODO_FILE_REV.load(Ordering::SeqCst);
    let mut cfg = load_google_tasks_config();
        if cfg.refresh_token.trim().is_empty() {
            return Err("Chưa liên kết tài khoản Google Tasks".to_string());
        }

        if cfg.access_token.trim().is_empty() || now_unix_secs() + 60 >= cfg.expires_at {
            refresh_google_access_token(&mut cfg)?;
        }

        let mut deleted_set: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut deleted_count: usize = 0;
        for gid in deleted_google_ids {
            let clean_gid = gid.trim().to_string();
            if clean_gid.is_empty() || !deleted_set.insert(clean_gid.clone()) {
                continue;
            }
            let del_url = format!(
                "https://tasks.googleapis.com/tasks/v1/lists/@default/tasks/{}",
                url_encode(&clean_gid)
            );
            if let Ok((st, _)) = curl_http_json_bearer("DELETE", &del_url, None, &cfg.access_token, 10) {
                if (200..300).contains(&st) || st == 404 || st == 410 {
                    deleted_count += 1;
                } else if st == 401 {
                    let tok = refresh_google_access_token(&mut cfg)?;
                    let _ = curl_http_json_bearer("DELETE", &del_url, None, &tok, 10);
                    deleted_count += 1;
                }
            }
        }

        let remote_list = match fetch_remote_google_tasks(&mut cfg) {
            Ok(list) => list,
            Err(err) => {
                let st = build_google_tasks_status(&cfg);
                emit_to_allowed_windows(
                    app_for_emit,
                    &["main", "notch_*", "settings", "desktop_widgets", "desktop_widgets_*"],
                    "island-google-tasks-auth",
                    &st,
                );
                return Err(err);
            }
        };
        let mut remote_map: HashMap<String, (usize, RemoteGoogleTask)> = HashMap::new();
        for (idx, rt) in remote_list.into_iter().enumerate() {
            if !deleted_set.contains(&rt.id) {
                remote_map.insert(rt.id.clone(), (idx, rt));
            }
        }

        let mut merged: Vec<TodoSyncItem> = Vec::with_capacity(local_todos.len() + remote_map.len());
        let mut added_to_google: usize = 0;
        let mut updated_count: usize = 0;

        for mut item in local_todos {
            item.text = item.text.trim().to_string();
            if item.text.is_empty() {
                continue;
            }

            if let Some(gid) = item.google_id.clone().filter(|s| !s.trim().is_empty()) {
                if deleted_set.contains(&gid) {
                    continue;
                }
                if let Some((_, rt)) = remote_map.remove(&gid) {
                    let differs = google_task_differs_from_remote(&item, &rt);
                    if item.local_dirty && differs {
                        let patch_url = format!(
                            "https://tasks.googleapis.com/tasks/v1/lists/@default/tasks/{}",
                            url_encode(&gid)
                        );
                        let body_obj = build_google_task_patch_body(&gid, &item);
                        if let Ok((st, resp)) = curl_http_json_bearer(
                            "PATCH",
                            &patch_url,
                            Some(&body_obj.to_string()),
                            &cfg.access_token,
                            10,
                        ) {
                            let resp_updated = serde_json::from_str::<serde_json::Value>(&resp)
                                .ok()
                                .and_then(|rv| rv.get("updated").and_then(|s| s.as_str()).map(|s| s.to_string()));
                            if apply_patch_outcome(&mut item, st, resp_updated, rt.updated) {
                                item.notes = normalize_google_task_notes(item.notes.as_deref());
                                item.due = format_google_task_due_rfc3339(item.due.as_deref());
                                updated_count += 1;
                            }
                        }
                    } else {
                        if differs {
                            updated_count += 1;
                        }
                        item.text = rt.title;
                        item.done = rt.done;
                        item.updated = rt.updated;
                        item.notes = rt.notes;
                        item.due = rt.due;
                        item.local_dirty = false;
                    }
                    merged.push(item);
                } else if item.local_dirty {
                    // Đã bị sửa cục bộ khi chưa kịp đồng bộ -> tạo lại trên Google Tasks
                    let post_url = "https://tasks.googleapis.com/tasks/v1/lists/@default/tasks";
                    let body_obj = build_google_task_post_body(&item);
                    if let Ok((st, resp)) = curl_http_json_bearer(
                        "POST",
                        post_url,
                        Some(&body_obj.to_string()),
                        &cfg.access_token,
                        10,
                    ) {
                        if (200..300).contains(&st) {
                            if let Ok(rv) = serde_json::from_str::<serde_json::Value>(&resp) {
                                item.google_id = rv.get("id").and_then(|s| s.as_str()).map(|s| s.to_string());
                                item.updated = rv.get("updated").and_then(|s| s.as_str()).map(|s| s.to_string());
                                item.notes = normalize_google_task_notes(item.notes.as_deref());
                                item.due = format_google_task_due_rfc3339(item.due.as_deref());
                                item.local_dirty = false;
                                added_to_google += 1;
                            }
                        }
                    }
                    merged.push(item);
                } else {
                    // Đã bị xóa trên điện thoại / Google Tasks
                    deleted_count += 1;
                }
            } else {
                // Việc tạo mới cục bộ: kiểm tra trùng tên sẵn có trên Google trước để nối ghép gọn gàng
                let matched_gid = remote_map
                    .iter()
                    .find(|(_, (_, rt))| rt.title.eq_ignore_ascii_case(&item.text))
                    .map(|(k, _)| k.clone());

                if let Some(gid) = matched_gid {
                    if let Some((_, rt)) = remote_map.remove(&gid) {
                        item.google_id = Some(rt.id.clone());
                        item.updated = rt.updated.clone();
                        let has_local_notes = normalize_google_task_notes(item.notes.as_deref()).is_some();
                        let has_local_due = normalize_google_task_due_ymd(item.due.as_deref()).is_some();
                        if !item.local_dirty || !has_local_notes {
                            item.notes = rt.notes.clone();
                        }
                        if !item.local_dirty || !has_local_due {
                            item.due = rt.due.clone();
                        }
                        if item.local_dirty && google_task_differs_from_remote(&item, &rt) {
                            let patch_url = format!(
                                "https://tasks.googleapis.com/tasks/v1/lists/@default/tasks/{}",
                                url_encode(&gid)
                            );
                            let body_obj = build_google_task_patch_body(&gid, &item);
                            if let Ok((st, resp)) = curl_http_json_bearer("PATCH", &patch_url, Some(&body_obj.to_string()), &cfg.access_token, 10) {
                                let resp_updated = serde_json::from_str::<serde_json::Value>(&resp)
                                    .ok()
                                    .and_then(|rv| rv.get("updated").and_then(|s| s.as_str()).map(|s| s.to_string()));
                                let fallback_updated = item.updated.clone();
                                if apply_patch_outcome(&mut item, st, resp_updated, fallback_updated) {
                                    item.notes = normalize_google_task_notes(item.notes.as_deref());
                                    item.due = format_google_task_due_rfc3339(item.due.as_deref());
                                    updated_count += 1;
                                }
                            }
                        } else {
                            item.done = rt.done;
                            item.local_dirty = false;
                        }
                    }
                    merged.push(item);
                } else {
                    let post_url = "https://tasks.googleapis.com/tasks/v1/lists/@default/tasks";
                    let body_obj = build_google_task_post_body(&item);
                    if let Ok((st, resp)) = curl_http_json_bearer(
                        "POST",
                        post_url,
                        Some(&body_obj.to_string()),
                        &cfg.access_token,
                        10,
                    ) {
                        if (200..300).contains(&st) {
                            if let Ok(rv) = serde_json::from_str::<serde_json::Value>(&resp) {
                                item.google_id = rv.get("id").and_then(|s| s.as_str()).map(|s| s.to_string());
                                item.updated = rv.get("updated").and_then(|s| s.as_str()).map(|s| s.to_string());
                                item.notes = normalize_google_task_notes(item.notes.as_deref());
                                item.due = format_google_task_due_rfc3339(item.due.as_deref());
                                item.local_dirty = false;
                                added_to_google += 1;
                            }
                        }
                    }
                    merged.push(item);
                }
            }
        }

        // Các task mới thêm trên điện thoại / Google Calendar / Gmail
        let mut remaining: Vec<(usize, RemoteGoogleTask)> = remote_map.into_values().collect();
        remaining.sort_by(|a, b| a.1.position.cmp(&b.1.position).then_with(|| a.0.cmp(&b.0)));
        let added_from_google = remaining.len();

        let mut new_pending: Vec<TodoSyncItem> = Vec::new();
        let mut new_done: Vec<TodoSyncItem> = Vec::new();
        for (_, rt) in remaining {
            let sync_item = TodoSyncItem {
                text: rt.title,
                done: rt.done,
                google_id: Some(rt.id),
                updated: rt.updated,
                notes: rt.notes,
                due: rt.due,
                local_dirty: false,
            };
            if sync_item.done {
                new_done.push(sync_item);
            } else {
                new_pending.push(sync_item);
            }
        }

        if !new_pending.is_empty() {
            new_pending.extend(merged);
            merged = new_pending;
        }
        if !new_done.is_empty() {
            merged.extend(new_done);
        }

        {
            let _todo_guard = TODO_FILE_LOCK
                .lock()
                .map_err(|_| "Todo file lock error".to_string())?;
            let todo_path = app_file_path("todo.txt");
            if TODO_FILE_REV.load(Ordering::SeqCst) != start_rev {
                if let Ok(raw) = std::fs::read_to_string(&todo_path) {
                    if let Ok(disk_latest) = serde_json::from_str::<Vec<TodoSyncItem>>(&raw) {
                        merged = merge_concurrent_local_todos(merged, disk_latest);
                    }
                }
            }
            let json = serde_json::to_string_pretty(&merged).map_err(|e| e.to_string())?;
            atomic_write_file(&todo_path, json.as_bytes())?;
            TODO_FILE_REV.fetch_add(1, Ordering::SeqCst);
        }
        emit_file_changed_notification(app_for_emit, "todo.txt", None);

        cfg.last_sync = chrono_or_simple_time();
        save_google_tasks_config(&cfg)?;
        let status = build_google_tasks_status(&cfg);
        emit_to_allowed_windows(
            app_for_emit,
            &["main", "notch_*", "settings", "desktop_widgets", "desktop_widgets_*"],
            "island-google-tasks-auth",
            &status,
        );

        Ok(GoogleTasksSyncResult {
            todos: merged,
            status,
            added_to_google,
            added_from_google,
            updated_count,
            deleted_count,
        })
}

#[tauri::command]
async fn google_tasks_sync(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    local_todos: Vec<TodoSyncItem>,
    deleted_google_ids: Vec<String>,
) -> Result<GoogleTasksSyncResult, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    let app_for_emit = app_handle.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<GoogleTasksSyncResult, String> {
        run_google_tasks_sync_blocking(&app_for_emit, local_todos, deleted_google_ids)
    })
    .await
    .map_err(|e| format!("Google Tasks sync error: {}", e))?
}

fn setup_notch_window_events(win: &tauri::WebviewWindow, app_handle: &tauri::AppHandle) {
    let state = app_handle.state::<AppSharedState>();
    let hw_for_drop = state.hw.clone();
    let dropped_for_event = state.dropped_files.clone();
    let label = win.label().to_string();
    let app_for_drop = app_handle.clone();

    win.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            if label == "main" {
                api.prevent_close();
                APP_EXITING.store(true, Ordering::SeqCst);
                island_wallpaper::set_app_exiting(true);
                let app_exit = app_for_drop.clone();
                std::thread::Builder::new()
                    .name("island-close-exit".into())
                    .spawn(move || {
                        run_shutdown_once();
                        app_exit.exit(0);
                    })
                    .ok();
            }
            return;
        }
        if let tauri::WindowEvent::ScaleFactorChanged { .. } = event {
            TOPOLOGY_DIRTY.store(true, Ordering::Release);
            return;
        }
        if let tauri::WindowEvent::DragDrop(drag_evt) = event {
            match drag_evt {
                tauri::DragDropEvent::Enter { .. } | tauri::DragDropEvent::Over { .. } => {
                    if let Ok(mut hw) = hw_for_drop.lock() {
                        if !hw.file_drag_hover || hw.hovered_notch.as_deref() != Some(label.as_str()) {
                            hw.file_drag_hover = true;
                            hw.cursor_inside = true;
                            hw.hovered_notch = Some(label.clone());
                            emit_to_allowed_windows(
                                &app_for_drop,
                                &[
                                    "main",
                                    "notch_*",
                                    "dock",
                                    "rail",
                                    "quick_panel",
                                    "desktop_widgets",
                                    "desktop_widgets_*",
                                    "scene_strip",
                                ],
                                "island-hw",
                                &*hw,
                            );
                        }
                    }
                }
                tauri::DragDropEvent::Leave => {
                    if let Ok(mut hw) = hw_for_drop.lock() {
                        hw.file_drag_hover = false;
                        emit_to_allowed_windows(
                            &app_for_drop,
                            &[
                                "main",
                                "notch_*",
                                "dock",
                                "rail",
                                "quick_panel",
                                "desktop_widgets",
                                "desktop_widgets_*",
                                "scene_strip",
                            ],
                            "island-hw",
                            &*hw,
                        );
                    }
                }
                tauri::DragDropEvent::Drop { paths, .. } => {
                    let mut added = Vec::new();
                    for p in paths {
                        register_authorized_user_path(p);
                        let name = p
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("Tệp")
                            .to_string();
                        let full_path = p.to_string_lossy().to_string();
                        let size_str = match std::fs::metadata(p) {
                            Ok(m) => {
                                if m.is_dir() {
                                    "Thư mục".to_string()
                                } else {
                                    format_file_size(m.len())
                                }
                            }
                            Err(_) => "Tệp".to_string(),
                        };
                        added.push(DroppedFileItem {
                            name,
                            path: full_path,
                            size: size_str,
                        });
                    }
                    if !added.is_empty() {
                        if let Ok(mut q) = dropped_for_event.lock() {
                            q.extend(added);
                        }
                        if let Ok(mut hw) = hw_for_drop.lock() {
                            hw.file_drag_hover = false;
                            hw.drop_seq = hw.drop_seq.wrapping_add(1);
                            emit_to_allowed_windows(
                                &app_for_drop,
                                &[
                                    "main",
                                    "notch_*",
                                    "dock",
                                    "rail",
                                    "quick_panel",
                                    "desktop_widgets",
                                    "desktop_widgets_*",
                                    "scene_strip",
                                ],
                                "island-hw",
                                &*hw,
                            );
                        }
                    }
                }
                _ => {}
            }
        }
    });
}

fn ensure_secondary_notch_window(
    app_handle: &tauri::AppHandle,
    label: &str,
) -> Result<tauri::WebviewWindow, String> {
    let island_vis = ISLAND_VISIBLE.load(Ordering::Acquire);
    if let Some(w) = app_handle.get_webview_window(label) {
        apply_island_icon(&w);
        enforce_window_click_through(&w, true);
        if island_vis {
            let _ = w.show();
        } else {
            let _ = w.hide();
        }
        return Ok(w);
    }

    let url = format!("index.html?label={}", label);
    let w = tauri::WebviewWindowBuilder::new(
        app_handle,
        label,
        tauri::WebviewUrl::App(url.into()),
    )
    .title("Nimovay")
    .inner_size(860.0, 680.0)
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .visible(island_vis)
    .shadow(false)
    .skip_taskbar(true)
    .resizable(false)
    .build()
    .map_err(|e| e.to_string())?;

    apply_island_icon(&w);
    apply_webview_memory_level(&w, !island_vis && AUTO_TRIM_MEMORY.load(Ordering::Relaxed));
    enforce_window_click_through(&w, true);
    setup_notch_window_events(&w, app_handle);
    if !island_vis {
        let _ = w.hide();
    }
    Ok(w)
}

struct PhysicalDpiScope(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT);
impl PhysicalDpiScope {
    fn enter() -> Self {
        Self(unsafe { windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}
impl Drop for PhysicalDpiScope {
    fn drop(&mut self) {
        if !self.0.0.is_null() { unsafe { windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(self.0); } }
    }
}

fn position_window_atomic_dpi(
    win: &tauri::WebviewWindow,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    z_order: Option<windows::Win32::Foundation::HWND>,
) {
    let _physical = PhysicalDpiScope::enter();
    let w = w.max(1);
    let h = h.max(1);
    if let Ok(hwnd) = win.hwnd() {
        let mut flags = windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE;
        if z_order.is_none() {
            flags |= windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER;
        }
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                hwnd, z_order, x, y, w, h, flags,
            );
            let mut wr = RECT::default();
            if GetWindowRect(hwnd, &mut wr).is_ok()
                && (wr.left != x
                    || wr.top != y
                    || (wr.right - wr.left) != w
                    || (wr.bottom - wr.top) != h)
            {
                let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                    hwnd, z_order, x, y, w, h, flags,
                );
            }
        }
    } else {
        let _ = win.set_position(tauri::Position::Physical(PhysicalPosition { x, y }));
        let _ = win.set_size(tauri::Size::Physical(tauri::PhysicalSize {
            width: w as u32,
            height: h as u32,
        }));
    }
}

fn apply_monitor_to_main(window: &tauri::WebviewWindow, m: &tauri::Monitor) {
    let pos = m.position();
    let size = m.size();
    let scale = m.scale_factor();
    let geo = MonGeo {
        x: pos.x as f64,
        y: pos.y as f64,
        w: size.width as f64,
        h: size.height as f64,
        scale,
    };
    if let Ok(mut g) = ACTIVE_NOTCHES.lock() {
        *g = vec![ActiveNotchInfo {
            label: "main".into(),
            geo,
        }];
    }
    let win_phys_w = (860.0 * scale).round() as i32;
    let win_phys_h = (680.0 * scale).round() as i32;
    let x = (pos.x as f64 + (size.width as f64 - win_phys_w as f64) / 2.0).round() as i32;
    position_window_atomic_dpi(window, x, pos.y, win_phys_w, win_phys_h, None);
    apply_island_icon(window);
    enforce_window_click_through(window, true);
}

fn center_top_window_inner(app_handle: &tauri::AppHandle) -> Result<(), String> {
    let notches = ACTIVE_NOTCHES.lock().map(|l| l.clone()).unwrap_or_default();
    for n in notches {
        if let Some(win) = app_handle.get_webview_window(&n.label) {
            let win_phys_w = (860.0 * n.geo.scale).round() as i32;
            let win_phys_h = (680.0 * n.geo.scale).round() as i32;
            let x = (n.geo.x + (n.geo.w - win_phys_w as f64) / 2.0).round() as i32;
            position_window_atomic_dpi(&win, x, n.geo.y as i32, win_phys_w, win_phys_h, None);
        }
    }
    Ok(())
}

#[tauri::command]
fn center_top_window(window: tauri::Window, app_handle: tauri::AppHandle) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    center_top_window_inner(&app_handle)
}

#[derive(Clone, Default)]
struct WinMonitorIdentity {
    stable_id: String,
    friendly_name: String,
    device_name: String,
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn utf16_z_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().to_string()
}

fn query_monitor_identities() -> HashMap<String, WinMonitorIdentity> {
    use windows::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
        DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
    };

    let mut out: HashMap<String, WinMonitorIdentity> = HashMap::new();
    unsafe {
        let mut path_cnt: u32 = 0;
        let mut mode_cnt: u32 = 0;
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_cnt, &mut mode_cnt).is_ok()
            && path_cnt > 0
        {
            let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_cnt as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_cnt as usize];
            if QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_cnt,
                paths.as_mut_ptr(),
                &mut mode_cnt,
                modes.as_mut_ptr(),
                None,
            )
            .is_ok()
            {
                for p in paths.iter().take(path_cnt as usize) {
                    let mut src = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
                    src.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                        r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                        size: std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                        adapterId: p.sourceInfo.adapterId,
                        id: p.sourceInfo.id,
                    };
                    if DisplayConfigGetDeviceInfo(&mut src.header) != 0 {
                        continue;
                    }
                    let gdi_name = utf16_z_to_string(&src.viewGdiDeviceName);
                    if gdi_name.is_empty() {
                        continue;
                    }

                    let mut tgt = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
                    tgt.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                        r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                        size: std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                        adapterId: p.targetInfo.adapterId,
                        id: p.targetInfo.id,
                    };
                    let tgt_ok = DisplayConfigGetDeviceInfo(&mut tgt.header) == 0;
                    let friendly = if tgt_ok {
                        utf16_z_to_string(&tgt.monitorFriendlyDeviceName)
                    } else {
                        String::new()
                    };
                    let dev_path = if tgt_ok {
                        utf16_z_to_string(&tgt.monitorDevicePath)
                    } else {
                        String::new()
                    };

                    let stable_id = if tgt_ok && !dev_path.is_empty() {
                        let hash = fnv1a_64(dev_path.to_ascii_lowercase().as_bytes());
                        format!(
                            "DISP:{:04X}_{:04X}_{:08X}",
                            tgt.edidManufactureId,
                            tgt.edidProductCodeId,
                            (hash ^ (hash >> 32)) as u32
                        )
                    } else {
                        let hash = fnv1a_64(gdi_name.to_ascii_uppercase().as_bytes());
                        format!("DISP:DEV_{:08X}_{}", hash as u32, p.targetInfo.id)
                    };

                    out.entry(gdi_name.to_ascii_uppercase()).or_insert(WinMonitorIdentity {
                        stable_id,
                        friendly_name: friendly,
                        device_name: gdi_name,
                    });
                }
            }
        }
    }
    out
}

fn gdi_device_name_at_rect(x: i32, y: i32, w: u32, h: u32) -> Option<String> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
    };
    unsafe {
        let pt = POINT {
            x: x.saturating_add((w / 2) as i32),
            y: y.saturating_add((h / 2) as i32),
        };
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        if hmon.is_invalid() {
            return None;
        }
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut mi.monitorInfo).as_bool() {
            let s = utf16_z_to_string(&mi.szDevice);
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

fn resolve_win_identity_for_monitor(
    m: &tauri::Monitor,
    idx: usize,
    id_map: &HashMap<String, WinMonitorIdentity>,
) -> WinMonitorIdentity {
    let pos = m.position();
    let size = m.size();
    let raw_name = m.name().cloned().unwrap_or_default();
    let dev_name = if !raw_name.trim().is_empty() {
        raw_name.trim().to_string()
    } else {
        gdi_device_name_at_rect(pos.x, pos.y, size.width, size.height).unwrap_or_default()
    };

    if let Some(found) = id_map.get(&dev_name.to_ascii_uppercase()) {
        return found.clone();
    }
    if let Some(gdi) = gdi_device_name_at_rect(pos.x, pos.y, size.width, size.height) {
        if let Some(found) = id_map.get(&gdi.to_ascii_uppercase()) {
            return found.clone();
        }
        let hash = fnv1a_64(gdi.to_ascii_uppercase().as_bytes());
        return WinMonitorIdentity {
            stable_id: format!("DISP:GDI_{:08X}", hash as u32),
            friendly_name: format!("Màn hình {}", idx + 1),
            device_name: gdi,
        };
    }

    WinMonitorIdentity {
        stable_id: format!("IDX:{}", idx),
        friendly_name: if dev_name.is_empty() {
            format!("Màn hình {}", idx + 1)
        } else {
            dev_name.clone()
        },
        device_name: dev_name,
    }
}

fn format_monitor_display_label(ident: &WinMonitorIdentity, idx: usize) -> String {
    let base = ident.friendly_name.trim();
    let dev_short = ident
        .device_name
        .trim()
        .strip_prefix("\\\\.\\")
        .unwrap_or(ident.device_name.trim());
    if !base.is_empty() && !base.starts_with("\\\\.\\") {
        if !dev_short.is_empty() && !base.contains(dev_short) {
            format!("{} ({})", base, dev_short)
        } else {
            base.to_string()
        }
    } else if !dev_short.is_empty() {
        format!("Màn hình {} ({})", idx + 1, dev_short)
    } else {
        format!("Màn hình {}", idx + 1)
    }
}

#[tauri::command]
fn list_monitors(window: tauri::Window, app_handle: tauri::AppHandle) -> Result<MonitorsResponse, String> {
    ensure_window_allowed(
        window.label(),
        &[
            "main",
            "notch_*",
            "settings",
            "desktop_widgets",
            "desktop_widgets_*",
        ],
    )?;
    let window = app_handle
        .get_webview_window("main")
        .ok_or("Không tìm thấy cửa sổ chính")?;
    let monitors = window.available_monitors().map_err(|e| e.to_string())?;
    let primary = window.primary_monitor().ok().flatten();
    let is_all = ALL_MONITORS_MODE.load(Ordering::Relaxed);
    let notches = ACTIVE_NOTCHES.lock().map(|l| l.clone()).unwrap_or_default();
    let id_map = query_monitor_identities();

    let mut out = Vec::new();
    for (i, m) in monitors.iter().enumerate() {
        let pos = m.position();
        let size = m.size();
        let ident = resolve_win_identity_for_monitor(m, i, &id_map);
        let is_primary = primary
            .as_ref()
            .map(|p| p.position().x == pos.x && p.position().y == pos.y)
            .unwrap_or(i == 0);
        let is_current = if is_all {
            true
        } else {
            notches.iter().any(|n| n.geo.x as i32 == pos.x && n.geo.y as i32 == pos.y)
        };
        out.push(MonitorItem {
            index: i,
            id: ident.stable_id.clone(),
            device_name: ident.device_name.clone(),
            name: format_monitor_display_label(&ident, i),
            width: size.width,
            height: size.height,
            x: pos.x,
            y: pos.y,
            scale_factor: m.scale_factor(),
            portrait: size.height > size.width,
            primary: is_primary,
            current: is_current,
        });
    }
    Ok(MonitorsResponse {
        monitors: out,
        all_monitors: is_all,
    })
}

async fn set_notch_monitors_inner(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppSharedState>,
    all_monitors: bool,
    target_x: Option<i32>,
    target_y: Option<i32>,
) -> Result<bool, String> {
    let main_win = app_handle
        .get_webview_window("main")
        .ok_or("Không tìm thấy cửa sổ chính")?;
    let monitors = main_win.available_monitors().map_err(|e| e.to_string())?;
    let island_vis = ISLAND_VISIBLE.load(Ordering::Acquire);

    if all_monitors {
        ALL_MONITORS_MODE.store(true, Ordering::Relaxed);
        let mut new_notches = Vec::new();

        for (idx, m) in monitors.iter().enumerate() {
            let label = if idx == 0 {
                "main".to_string()
            } else {
                format!("notch_{}", idx + 1)
            };
            let pos = m.position();
            let size = m.size();
            let scale = m.scale_factor();
            let geo = MonGeo {
                x: pos.x as f64,
                y: pos.y as f64,
                w: size.width as f64,
                h: size.height as f64,
                scale,
            };

            let win = if idx == 0 {
                main_win.clone()
            } else {
                ensure_secondary_notch_window(&app_handle, &label)?
            };

            if let Ok(mut bmap) = state.bounds.lock() {
                bmap.entry(label.clone()).or_default();
            }

            let win_phys_w = (860.0 * scale).round() as i32;
            let win_phys_h = (680.0 * scale).round() as i32;
            let x = (pos.x as f64 + (size.width as f64 - win_phys_w as f64) / 2.0).round() as i32;
            position_window_atomic_dpi(&win, x, pos.y, win_phys_w, win_phys_h, None);
            enforce_window_click_through(&win, true);
            if island_vis {
                let _ = win.show();
            } else {
                let _ = win.hide();
            }
            enforce_window_click_through(&win, true);
            if idx > 0 {
                let _ = app_handle.emit_to(&label, "island-reset-bounds", true);
            }

            new_notches.push(ActiveNotchInfo { label, geo });
        }

        let keep_count = monitors.len();
        for i in (keep_count + 1)..=10 {
            if i < 2 {
                continue;
            }
            let label = format!("notch_{}", i);
            clear_visualizer_demand_for_window(&label);
            if let Ok(mut bmap) = state.bounds.lock() {
                bmap.remove(&label);
            }
            if let Some(w) = app_handle.get_webview_window(&label) {
                enforce_window_click_through(&w, true);
                let _ = w.hide();
            }
        }

        if let Ok(mut g) = ACTIVE_NOTCHES.lock() {
            *g = new_notches;
        }
        return Ok(true);
    }

    // Chế độ 1 màn hình cụ thể: Ẩn và bật xuyên chuột cho các cửa sổ phụ ngay lập tức
    ALL_MONITORS_MODE.store(false, Ordering::Relaxed);
    for i in 2..=10 {
        let label = format!("notch_{}", i);
        clear_visualizer_demand_for_window(&label);
        if let Ok(mut bmap) = state.bounds.lock() {
            bmap.remove(&label);
        }
        if let Some(w) = app_handle.get_webview_window(&label) {
            enforce_window_click_through(&w, true);
            let _ = w.hide();
        }
    }

    if let (Some(tx), Some(ty)) = (target_x, target_y) {
        if let Some(m) = monitors
            .iter()
            .find(|m| m.position().x == tx && m.position().y == ty)
            .cloned()
            .or_else(|| main_win.primary_monitor().ok().flatten())
            .or_else(|| monitors.first().cloned())
        {
            apply_monitor_to_main(&main_win, &m);
            if !island_vis {
                enforce_window_click_through(&main_win, true);
                let _ = main_win.hide();
            }
            return Ok(true);
        }
    } else if let Some(m) = main_win.primary_monitor().ok().flatten().or_else(|| monitors.first().cloned()) {
        apply_monitor_to_main(&main_win, &m);
        if !island_vis {
            enforce_window_click_through(&main_win, true);
            let _ = main_win.hide();
        }
        return Ok(true);
    }

    Ok(false)
}

#[tauri::command]
async fn set_notch_monitors(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppSharedState>,
    all_monitors: bool,
    target_x: Option<i32>,
    target_y: Option<i32>,
) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    set_notch_monitors_inner(app_handle, state, all_monitors, target_x, target_y).await
}

#[tauri::command]
async fn set_notch_monitor(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppSharedState>,
    x: i32,
    y: i32,
) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    set_notch_monitors_inner(app_handle, state, false, Some(x), Some(y)).await
}

fn parse_wallpaper_pause_policy(mode: &str) -> (u8, &'static str) {
    match mode.trim().to_ascii_lowercase().as_str() {
        "off" | "never" | "disabled" => (WALLPAPER_PAUSE_OFF, "off"),
        "monitor" | "per_monitor" | "covered" => (WALLPAPER_PAUSE_MONITOR, "monitor"),
        _ => (WALLPAPER_PAUSE_ALL, "all"),
    }
}

fn merge_covered_and_fullscreen_monitors(covered: &[String], fs: &[String]) -> Vec<String> {
    let mut merged = Vec::with_capacity(covered.len() + fs.len());
    merged.extend(covered.iter().cloned());
    merged.extend(fs.iter().cloned());
    merged.sort();
    merged.dedup();
    merged
}

fn compute_wallpaper_pause_target(policy: u8, covered_ids: &[String]) -> (bool, Vec<String>) {
    match policy {
        WALLPAPER_PAUSE_OFF => (false, Vec::new()),
        WALLPAPER_PAUSE_MONITOR => (false, covered_ids.to_vec()),
        _ => {
            if covered_ids.is_empty() {
                (false, Vec::new())
            } else {
                (true, covered_ids.to_vec())
            }
        }
    }
}

fn apply_wallpaper_pause_from_covered(policy: u8, covered_ids: &[String]) -> (bool, Vec<String>) {
    let (pause_all, target_ids) = compute_wallpaper_pause_target(policy, covered_ids);
    island_wallpaper::set_fullscreen_pause_state(pause_all, &target_ids);
    (pause_all, target_ids)
}

#[tauri::command]
fn set_hide_fullscreen(window: tauri::Window, enable: bool) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    HIDE_FULLSCREEN.store(enable, Ordering::Relaxed);
    WINDOW_EVENT_DIRTY.store(true, Ordering::Release);
    Ok(())
}

#[tauri::command]
fn set_wallpaper_pause_policy(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    mode: String,
) -> Result<String, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    let (policy, canonical) = parse_wallpaper_pause_policy(&mode);
    WALLPAPER_PAUSE_POLICY.store(policy, Ordering::Release);
    let covered = LAST_COVERED_MONITORS
        .lock()
        .ok()
        .map(|g| g.clone())
        .unwrap_or_default();
    let _ = apply_wallpaper_pause_from_covered(policy, &covered);
    emit_to_allowed_windows(
        &app_handle,
        &["desktop_widgets", "desktop_widgets_*", "settings"],
        "island-wallpaper-status",
        serde_json::json!({
            "all_wallpaper_statuses": island_wallpaper::get_all_wallpaper_statuses(),
        }),
    );
    WINDOW_EVENT_DIRTY.store(true, Ordering::Release);
    Ok(canonical.to_string())
}

static TRAY_KEEP_AWAKE_ITEM: std::sync::OnceLock<MenuItem<tauri::Wry>> = std::sync::OnceLock::new();

fn format_keep_awake_tray_label(st: &island_system::KeepAwakeStatus) -> String {
    if !st.enabled {
        return "Giữ màn hình sáng: Tắt".to_string();
    }
    if st.paused_reason == "low_battery" {
        return "Giữ màn hình sáng: Tạm dừng (Pin yếu)".to_string();
    }
    if let Some(secs) = st.remaining_secs {
        let mins = secs.div_ceil(60).max(1);
        return format!("Giữ màn hình sáng: Còn {}p", mins);
    }
    if st.mode == "system" {
        "Giữ máy thức: Đang bật".to_string()
    } else {
        "Giữ màn hình sáng: Đang bật".to_string()
    }
}

fn broadcast_keep_awake_status(app: &tauri::AppHandle, st: &island_system::KeepAwakeStatus) {
    if let Some(item) = TRAY_KEEP_AWAKE_ITEM.get() {
        let _ = item.set_text(format_keep_awake_tray_label(st));
    }
    emit_to_allowed_windows(
        app,
        &["main", "notch_*", "quick_panel", "settings"],
        "island-keep-awake-status",
        st,
    );
}

#[tauri::command]
fn get_keep_awake_status(window: tauri::Window) -> Result<island_system::KeepAwakeStatus, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "quick_panel", "settings"])?;
    Ok(island_system::get_keep_awake_status())
}

#[tauri::command]
fn set_keep_awake(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    enabled: bool,
    mode: String,
    duration_mins: u32,
    pause_on_low_battery: bool,
    prefs_only: Option<bool>,
) -> Result<island_system::KeepAwakeStatus, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "quick_panel", "settings"])?;
    let st = if prefs_only == Some(true) {
        island_system::sync_keep_awake_prefs(&mode, duration_mins, pause_on_low_battery)
    } else {
        island_system::set_keep_awake(enabled, &mode, duration_mins, pause_on_low_battery)
    };
    broadcast_keep_awake_status(&app_handle, &st);
    Ok(st)
}

#[tauri::command]
fn broadcast_pet_state(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    mood: String,
    priority: u8,
    until_ms: u64,
    context_mode: String,
) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    let clean_mood: String = mood
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(32)
        .collect();
    if clean_mood.is_empty() {
        return Err("Invalid pet mood".to_string());
    }
    let clean_ctx: String = context_mode
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(24)
        .collect();
    let payload = serde_json::json!({
        "mood": clean_mood,
        "priority": priority.min(10),
        "untilMs": until_ms,
        "contextMode": clean_ctx,
        "sourceLabel": window.label(),
    });
    emit_to_allowed_windows(&app_handle, &["main", "notch_*"], "island-pet-sync", payload);
    Ok(())
}

fn sanitize_settings_route_token(raw: Option<String>) -> Option<String> {
    let val: String = raw
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(40)
        .collect();
    if val.is_empty() {
        None
    } else {
        Some(val)
    }
}

async fn open_settings_window_target(
    app_handle: &tauri::AppHandle,
    page: Option<String>,
    tab: Option<String>,
) -> Result<(), String> {
    let clean_page = sanitize_settings_route_token(page);
    let clean_tab = sanitize_settings_route_token(tab);
    if let Some(w) = app_handle.get_webview_window("settings") {
        apply_island_icon(&w);
        enforce_window_click_through(&w, false);
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        if clean_page.is_some() || clean_tab.is_some() {
            emit_to_allowed_windows(
                app_handle,
                &["settings"],
                "island-settings-navigate",
                serde_json::json!({
                    "page": clean_page,
                    "tab": clean_tab,
                }),
            );
        }
        return Ok(());
    }
    let mut url = String::from("settings.html");
    let mut sep = '?';
    if let Some(ref pg) = clean_page {
        url.push(sep);
        url.push_str("page=");
        url.push_str(pg);
        sep = '&';
    }
    if let Some(ref tb) = clean_tab {
        url.push(sep);
        url.push_str("tab=");
        url.push_str(tb);
    }
    let w = tauri::WebviewWindowBuilder::new(
        app_handle,
        "settings",
        tauri::WebviewUrl::App(url.into()),
    )
    .title("Cài đặt Nimovay")
    .inner_size(860.0, 620.0)
    .min_inner_size(760.0, 520.0)
    .resizable(true)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .skip_taskbar(false)
    .center()
    .build()
    .map_err(|e| e.to_string())?;
    apply_island_icon(&w);
    apply_webview_memory_level(&w, false);
    let w_for_evt = w.clone();
    w.on_window_event(move |evt| {
        match evt {
            tauri::WindowEvent::CloseRequested { .. } => {
                let _ = w_for_evt.destroy();
            }
            _ => {}
        }
    });
    let _ = w.set_focus();
    Ok(())
}

async fn open_settings_window_inner(app_handle: &tauri::AppHandle) -> Result<(), String> {
    open_settings_window_target(app_handle, None, None).await
}

#[tauri::command]
async fn open_settings_window(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    page: Option<String>,
    tab: Option<String>,
) -> Result<(), String> {
    ensure_window_allowed(
        window.label(),
        &[
            "main",
            "notch_*",
            "settings",
            "dock",
            "rail",
            "quick_panel",
            "quick_search",
            "overlay_full",
            "desktop_widgets",
            "desktop_widgets_*",
        ],
    )?;
    open_settings_window_target(&app_handle, page, tab).await
}

#[tauri::command]
fn close_settings_window(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["settings"])?;
    if let Some(w) = app_handle.get_webview_window("settings") {
        let _ = w.destroy();
    }
    Ok(())
}

fn lang_code_from_langid(id: u16) -> String {
    match id & 0x03FF {
        0x09 => "ENG".into(),
        0x2A => "VIE".into(),
        0x11 => "JPN".into(),
        0x04 => "CHN".into(),
        0x12 => "KOR".into(),
        0x0C => "FRA".into(),
        0x07 => "DEU".into(),
        0x19 => "RUS".into(),
        0x1E => "THA".into(),
        0x0A => "ESP".into(),
        _ => format!("{:04X}", id),
    }
}

// Wallpaper pauses independently of the notch's fullscreen visibility preference.
// Inspect all visible covering windows so opening Settings over a game does not resume decoding.
fn rect_covers_margin(window: &RECT, target: &RECT, margin: i32) -> bool {
    window.left <= target.left + margin
        && window.top <= target.top + margin
        && window.right >= target.right - margin
        && window.bottom >= target.bottom - margin
}

fn rect_overlap_ratio(window: &RECT, target: &RECT) -> f64 {
    let target_w = (target.right - target.left).max(0) as i64;
    let target_h = (target.bottom - target.top).max(0) as i64;
    let target_area = target_w.saturating_mul(target_h);
    if target_area <= 0 {
        return 0.0;
    }
    let ix0 = window.left.max(target.left);
    let iy0 = window.top.max(target.top);
    let ix1 = window.right.min(target.right);
    let iy1 = window.bottom.min(target.bottom);
    if ix1 <= ix0 || iy1 <= iy0 {
        return 0.0;
    }
    let inter_area = ((ix1 - ix0) as i64).saturating_mul((iy1 - iy0) as i64);
    (inter_area as f64) / (target_area as f64)
}

fn wallpaper_cover_matches(window: &RECT, display: &RECT, work: &RECT, maximized: bool) -> bool {
    if rect_covers_margin(window, display, 12) {
        return true;
    }
    if maximized && (rect_covers_margin(window, work, 16) || rect_overlap_ratio(window, work) >= 0.90) {
        return true;
    }
    rect_overlap_ratio(window, work) >= 0.94
}

fn maximized_cover_matches(window: &RECT, work: &RECT, maximized: bool) -> bool {
    maximized && rect_covers_margin(window, work, 12)
}

fn is_power_saver_active() -> bool {
    let mut sps = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut sps) }.is_ok() {
        (sps.SystemStatusFlag & 1) != 0
    } else {
        false
    }
}

fn detect_monitor_cover_maximized_and_fullscreen(
    own_hwnds: &[isize],
    monitors: &[island_themes::MonitorViewport],
) -> (Vec<String>, Vec<String>, Vec<String>) {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::Graphics::Dwm::{
        DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
    };
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, IsZoomed};
    use windows::core::BOOL;
    struct Scan<'a> {
        own: &'a [isize],
        monitors: &'a [island_themes::MonitorViewport],
        covered_ids: Vec<String>,
        maximized_ids: Vec<String>,
        fullscreen_ids: Vec<String>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
        // EnumWindows invokes this synchronously with a live Scan pointer.
        unsafe {
            let scan = &mut *(param.0 as *mut Scan<'_>);
            if scan.own.contains(&(hwnd.0 as isize))
                || IsWindowVisible(hwnd.0) == 0
                || IsIconic(hwnd.0) != 0
            {
                return BOOL(1);
            }
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            if ex_style & ((WS_EX_TRANSPARENT.0 | 0x80 | 0x08000000) as isize) != 0 {
                return BOOL(1);
            }
            let mut cloaked: u32 = 0;
            let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
            if cloaked != 0 {
                return BOOL(1);
            }
            let mut cls = [0u16; 128];
            let len = GetClassNameW(hwnd, &mut cls);
            if matches!(
                String::from_utf16_lossy(&cls[..len.max(0) as usize]).as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "XamlExplorerHostIslandWindow"
                    | "Windows.UI.Core.CoreWindow"
                    | "CEF-OSC-WIDGET"
                    | "NVIDIA GeForce Overlay"
            ) {
                return BOOL(1);
            }
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_err() {
                return BOOL(1);
            }
            let mut frame_rect = RECT::default();
            let cover_rect = if DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut frame_rect as *mut _ as *mut _,
                std::mem::size_of::<RECT>() as u32,
            )
            .is_ok()
                && frame_rect.right > frame_rect.left
                && frame_rect.bottom > frame_rect.top
            {
                frame_rect
            } else {
                rect
            };
            let style = GetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::WINDOW_LONG_PTR_INDEX(-16),
            );
            let has_caption = (style & 0x00C00000) == 0x00C00000;
            let is_zoomed = IsZoomed(hwnd).as_bool();
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let has_info =
                GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi)
                    .as_bool();
            for vp in scan.monitors {
                let display = RECT {
                    left: vp.x,
                    top: vp.y,
                    right: vp.x + vp.phys_w as i32,
                    bottom: vp.y + vp.phys_h as i32,
                };
                let work = if has_info && mi.rcMonitor == display {
                    mi.rcWork
                } else {
                    display
                };
                if wallpaper_cover_matches(&cover_rect, &display, &work, is_zoomed)
                    || wallpaper_cover_matches(&rect, &display, &work, is_zoomed)
                {
                    scan.covered_ids.push(vp.stable_id());
                }
                if maximized_cover_matches(&cover_rect, &work, is_zoomed) {
                    scan.maximized_ids.push(vp.stable_id());
                }
                if !has_caption
                    && (rect_covers_margin(&rect, &display, 12)
                        || rect_covers_margin(&cover_rect, &display, 12))
                {
                    scan.fullscreen_ids.push(vp.stable_id());
                }
            }
            BOOL(1)
        }
    }
    let mut scan = Scan {
        own: own_hwnds,
        monitors,
        covered_ids: Vec::new(),
        maximized_ids: Vec::new(),
        fullscreen_ids: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&mut scan as *mut _ as isize));
    }
    scan.covered_ids.sort();
    scan.covered_ids.dedup();
    scan.maximized_ids.sort();
    scan.maximized_ids.dedup();
    scan.fullscreen_ids.sort();
    scan.fullscreen_ids.dedup();
    (scan.covered_ids, scan.maximized_ids, scan.fullscreen_ids)
}

#[cfg(test)]
fn detect_monitor_cover_and_maximized(
    own_hwnds: &[isize],
    monitors: &[island_themes::MonitorViewport],
) -> (Vec<String>, Vec<String>) {
    let (cov, max, _) = detect_monitor_cover_maximized_and_fullscreen(own_hwnds, monitors);
    (cov, max)
}

#[cfg(test)]
fn detect_wallpaper_covered_monitors(
    own_hwnds: &[isize],
    monitors: &[island_themes::MonitorViewport],
) -> Vec<String> {
    detect_monitor_cover_and_maximized(own_hwnds, monitors).0
}

fn detect_fullscreen_monitor_ids(
    own_hwnds: &[isize],
    monitors: &[island_themes::MonitorViewport],
) -> (bool, Vec<String>) {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    unsafe {
        let fg = GetForegroundWindow();
        if !fg.0.is_null() && own_hwnds.contains(&(fg.0 as isize)) {
            return (false, Vec::new());
        }

        let quns_fs = SHQueryUserNotificationState()
            .map(|st| st == QUNS_RUNNING_D3D_FULL_SCREEN || st == QUNS_PRESENTATION_MODE)
            .unwrap_or(false);

        if fg.0.is_null() {
            return (false, Vec::new());
        }
        if !quns_fs {
            if IsWindowVisible(fg.0) == 0 || IsIconic(fg.0) != 0 {
                return (false, Vec::new());
            }
            let style = GetWindowLongPtrW(
                fg,
                windows::Win32::UI::WindowsAndMessaging::WINDOW_LONG_PTR_INDEX(-16),
            );
            if (style & 0x00C00000) == 0x00C00000 {
                return (false, Vec::new());
            }
            let ex_style = GetWindowLongPtrW(fg, GWL_EXSTYLE);
            if (ex_style & ((WS_EX_TRANSPARENT.0 | 0x00000080 | 0x08000000) as isize)) != 0 {
                return (false, Vec::new());
            }
            let mut buf = [0u16; 64];
            let n = GetClassNameW(fg, &mut buf);
            if n > 0 {
                let cls = String::from_utf16_lossy(&buf[..n as usize]);
                if matches!(
                    cls.as_str(),
                    "Progman"
                        | "WorkerW"
                        | "Shell_TrayWnd"
                        | "Shell_SecondaryTrayWnd"
                        | "Windows.UI.Core.CoreWindow"
                        | "XamlExplorerHostIslandWindow"
                        | "CEF-OSC-WIDGET"
                        | "NVIDIA GeForce Overlay"
                ) {
                    return (false, Vec::new());
                }
            }
        }

        let mut r = RECT::default();
        let has_rect = GetWindowRect(fg, &mut r).is_ok();
        let mut matched_ids: Vec<String> = Vec::new();
        if has_rect && !quns_fs {
            for vp in monitors {
                let mx = vp.x;
                let my = vp.y;
                let mr = vp.x + vp.phys_w as i32;
                let mb = vp.y + vp.phys_h as i32;
                if r.left <= mx && r.top <= my && r.right >= mr && r.bottom >= mb {
                    matched_ids.push(vp.stable_id());
                }
            }
        }

        if matched_ids.is_empty() && quns_fs {
            let hmon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
            if !hmon.is_invalid() {
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                    for vp in monitors {
                        if vp.x == mi.rcMonitor.left
                            && vp.y == mi.rcMonitor.top
                            && (vp.x + vp.phys_w as i32) == mi.rcMonitor.right
                            && (vp.y + vp.phys_h as i32) == mi.rcMonitor.bottom
                        {
                            matched_ids.push(vp.stable_id());
                        }
                    }
                }
            }
        }

        (!matched_ids.is_empty(), matched_ids)
    }
}

#[repr(C)]
struct ProcessEntry32W {
    dw_size: u32,
    cnt_usage: u32,
    th32_process_id: u32,
    th32_default_heap_id: usize,
    th32_module_id: u32,
    cnt_threads: u32,
    th32_parent_process_id: u32,
    pc_pri_class_base: i32,
    dw_flags: u32,
    sz_exe_file: [u16; 260],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ComGuid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const CLSID_MMDEVICE_ENUMERATOR: ComGuid = ComGuid {
    data1: 0xBCDE0395,
    data2: 0xE52F,
    data3: 0x467C,
    data4: [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E],
};

const IID_IMMDEVICE_ENUMERATOR: ComGuid = ComGuid {
    data1: 0xA95664D2,
    data2: 0x9614,
    data3: 0x4F35,
    data4: [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6],
};

const IID_IAUDIO_ENDPOINT_VOLUME: ComGuid = ComGuid {
    data1: 0x5CDF2C82,
    data2: 0x841E,
    data3: 0x4546,
    data4: [0x97, 0x22, 0x0C, 0xF7, 0x40, 0x78, 0x22, 0x9A],
};

const IID_IAUDIO_METER_INFORMATION: ComGuid = ComGuid {
    data1: 0xC02216F6,
    data2: 0x8C67,
    data3: 0x4B5B,
    data4: [0x9D, 0x00, 0xD0, 0x08, 0xE7, 0x3E, 0x00, 0x64],
};

const GUID_NULL_COM: ComGuid = ComGuid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0; 8],
};

unsafe extern "system" {
    fn GetCurrentProcess() -> *mut std::ffi::c_void;
    fn GetCurrentProcessId() -> u32;
    fn GetTickCount() -> u32;
    fn K32EmptyWorkingSet(h_process: *mut std::ffi::c_void) -> i32;
    fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> *mut std::ffi::c_void;
    fn Process32FirstW(h_snapshot: *mut std::ffi::c_void, lppe: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(h_snapshot: *mut std::ffi::c_void, lppe: *mut ProcessEntry32W) -> i32;
    fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> *mut std::ffi::c_void;
    fn TerminateProcess(h_process: *mut std::ffi::c_void, u_exit_code: u32) -> i32;
    fn CloseHandle(h_object: *mut std::ffi::c_void) -> i32;
    fn IsWindowVisible(h_wnd: *mut std::ffi::c_void) -> i32;
    fn IsIconic(h_wnd: *mut std::ffi::c_void) -> i32;
    fn CoInitializeEx(pv_reserved: *const std::ffi::c_void, dw_co_init: u32) -> i32;
    fn CoCreateInstance(
        rclsid: *const ComGuid,
        p_unk_outer: *const std::ffi::c_void,
        dw_cls_context: u32,
        riid: *const ComGuid,
        ppv: *mut *mut std::ffi::c_void,
    ) -> i32;
    fn GetClipboardSequenceNumber() -> u32;
}

unsafe fn com_release(obj: *mut std::ffi::c_void) {
    unsafe {
        if !obj.is_null() {
            let vtbl = *(obj as *const *const usize);
            let release_fn: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32 =
                std::mem::transmute(*vtbl.add(2));
            let _ = release_fn(obj);
        }
    }
}

/// Mở IAudioEndpointVolume của thiết bị loa mặc định (eRender = 0, eConsole = 0)
unsafe fn open_default_audio_interface(iid: &ComGuid) -> Option<*mut std::ffi::c_void> {
    unsafe {
        let hr_co = CoInitializeEx(std::ptr::null(), 0); // COINIT_MULTITHREADED (0x0) cho luồng nền
        if hr_co == -2147417850i32 {
            // RPC_E_CHANGED_MODE (0x80010106) - fallback sang STA nếu luồng hiện tại yêu cầu STA
            let _ = CoInitializeEx(std::ptr::null(), 2);
        }
        let mut enumerator: *mut std::ffi::c_void = std::ptr::null_mut();
        let hr = CoCreateInstance(
            &CLSID_MMDEVICE_ENUMERATOR,
            std::ptr::null(),
            0x17, // CLSCTX_ALL
            &IID_IMMDEVICE_ENUMERATOR,
            &mut enumerator,
        );
        if hr < 0 || enumerator.is_null() {
            return None;
        }

        // IMMDeviceEnumerator::GetDefaultAudioEndpoint (vtable index 4 = offset 0x20)
        let enum_vtbl = *(enumerator as *const *const usize);
        let get_default_endpoint: unsafe extern "system" fn(
            *mut std::ffi::c_void,
            u32,
            u32,
            *mut *mut std::ffi::c_void,
        ) -> i32 = std::mem::transmute(*enum_vtbl.add(4));

        let mut device: *mut std::ffi::c_void = std::ptr::null_mut();
        let hr_dev = get_default_endpoint(enumerator, 0, 0, &mut device);
        if hr_dev < 0 || device.is_null() {
            com_release(enumerator);
            return None;
        }

        // IMMDevice::Activate (vtable index 3 = offset 0x18)
        let dev_vtbl = *(device as *const *const usize);
        let activate_fn: unsafe extern "system" fn(
            *mut std::ffi::c_void,
            *const ComGuid,
            u32,
            *const std::ffi::c_void,
            *mut *mut std::ffi::c_void,
        ) -> i32 = std::mem::transmute(*dev_vtbl.add(3));

        let mut out_iface: *mut std::ffi::c_void = std::ptr::null_mut();
        let hr_act = activate_fn(
            device,
            iid,
            0x17,
            std::ptr::null(),
            &mut out_iface,
        );

        com_release(device);
        com_release(enumerator);

        if hr_act < 0 || out_iface.is_null() {
            None
        } else {
            Some(out_iface)
        }
    }
}

unsafe fn open_default_audio_endpoint_volume() -> Option<*mut std::ffi::c_void> {
    unsafe { open_default_audio_interface(&IID_IAUDIO_ENDPOINT_VOLUME) }
}

/// Đọc biên độ âm thanh thời gian thực (0.0..=1.0) đang phát ra loa qua WASAPI IAudioMeterInformation::GetPeakValue (có cache COM pointer để giảm tải CPU)
fn read_system_audio_peak_cached(
    cached_meter: &mut *mut std::ffi::c_void,
    opened_at: &mut Option<Instant>,
) -> f32 {
    unsafe {
        let need_reopen = cached_meter.is_null()
            || opened_at
                .map(|t| t.elapsed() >= Duration::from_secs(60))
                .unwrap_or(true);
        if need_reopen {
            if !cached_meter.is_null() {
                com_release(*cached_meter);
                *cached_meter = std::ptr::null_mut();
            }
            if let Some(m) = open_default_audio_interface(&IID_IAUDIO_METER_INFORMATION) {
                *cached_meter = m;
                *opened_at = Some(Instant::now());
            } else {
                return 0.0;
            }
        }
        let meter = *cached_meter;
        if meter.is_null() {
            return 0.0;
        }
        let vtbl = *(meter as *const *const usize);
        // IAudioMeterInformation::GetPeakValue: vtable index 3
        let get_peak_fn: unsafe extern "system" fn(*mut std::ffi::c_void, *mut f32) -> i32 =
            std::mem::transmute(*vtbl.add(3));
        let mut peak: f32 = 0.0;
        if get_peak_fn(meter, &mut peak) >= 0 {
            peak.clamp(0.0, 1.0)
        } else {
            com_release(meter);
            *cached_meter = std::ptr::null_mut();
            0.0
        }
    }
}

fn notify_telemetry_wake() {
    let (lock, cv) = TELEMETRY_WAKE.get_or_init(|| (Mutex::new(0), Condvar::new()));
    let mut seq = lock.lock().unwrap_or_else(|e| e.into_inner());
    *seq = seq.wrapping_add(1);
    cv.notify_all();
}

fn post_resync_hotkeys() {
    let raw = WIN_EVENTS_HWND.load(Ordering::Acquire);
    if raw != 0 {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                Some(windows::Win32::Foundation::HWND(
                    raw as *mut std::ffi::c_void,
                )),
                WM_APP_RESYNC_HOTKEYS,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(0),
            );
        }
    }
}

fn user_idle_ms() -> u32 {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut lii = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe {
        if GetLastInputInfo(&mut lii).as_bool() {
            return GetTickCount().wrapping_sub(lii.dwTime);
        }
    }
    0
}

#[windows::core::implement(
    windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolumeCallback
)]
struct SystemVolumeCallback;

impl windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolumeCallback_Impl
    for SystemVolumeCallback_Impl
{
    fn OnNotify(
        &self,
        _pnotify: *mut windows::Win32::Media::Audio::AUDIO_VOLUME_NOTIFICATION_DATA,
    ) -> windows::core::Result<()> {
        VOLUME_DIRTY.store(true, Ordering::Release);
        Ok(())
    }
}

struct CachedEndpointVolume {
    ep_vol: windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume,
    cb: windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolumeCallback,
}

impl Drop for CachedEndpointVolume {
    fn drop(&mut self) {
        unsafe {
            let _ = self.ep_vol.UnregisterControlChangeNotify(&self.cb);
        }
    }
}

fn open_cached_endpoint_volume() -> Option<CachedEndpointVolume> {
    use windows::Win32::Media::Audio::Endpoints::{
        IAudioEndpointVolume, IAudioEndpointVolumeCallback,
    };
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let ep_vol: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        let cb: IAudioEndpointVolumeCallback = SystemVolumeCallback.into();
        let _ = ep_vol.RegisterControlChangeNotify(&cb);
        Some(CachedEndpointVolume { ep_vol, cb })
    }
}

/// Đọc chính xác % âm lượng hệ thống Windows (0..=100) và trạng thái Mute từ IAudioEndpointVolume (kèm callback)
fn read_system_volume_and_mute_event_cached(
    cached_vol: &mut Option<CachedEndpointVolume>,
    opened_at: &mut Option<Instant>,
    last_dev_epoch: &mut u64,
) -> Option<(u8, bool)> {
    let cur_dev_epoch = island_audio::default_device_epoch();
    let need_reopen = cached_vol.is_none()
        || *last_dev_epoch != cur_dev_epoch
        || opened_at
            .map(|t| t.elapsed() >= Duration::from_secs(60))
            .unwrap_or(true);
    if need_reopen {
        *cached_vol = None;
        *last_dev_epoch = cur_dev_epoch;
        if let Some(ep) = open_cached_endpoint_volume() {
            *cached_vol = Some(ep);
            *opened_at = Some(Instant::now());
        } else {
            return None;
        }
    }
    let ep = cached_vol.as_ref()?;
    unsafe {
        let ok_v = ep.ep_vol.GetMasterVolumeLevelScalar();
        let ok_m = ep.ep_vol.GetMute();
        if let (Ok(level), Ok(muted)) = (ok_v, ok_m) {
            let pct = (level.clamp(0.0, 1.0) * 100.0).round() as u8;
            Some((pct, muted.as_bool()))
        } else {
            *cached_vol = None;
            *opened_at = None;
            None
        }
    }
}

/// Thay đổi âm lượng hệ thống Windows trực tiếp qua IAudioEndpointVolume
fn write_system_volume_and_mute(level_pct: Option<u8>, mute: Option<bool>) -> Option<(u8, bool)> {
    unsafe {
        let ep_vol = open_default_audio_endpoint_volume()?;
        let vtbl = *(ep_vol as *const *const usize);

        // SetMasterVolumeLevelScalar: vtable index 7 (offset 0x38)
        let set_vol_fn: unsafe extern "system" fn(
            *mut std::ffi::c_void,
            f32,
            *const ComGuid,
        ) -> i32 = std::mem::transmute(*vtbl.add(7));
        // SetMute: vtable index 14 (offset 0x70)
        let set_mute_fn: unsafe extern "system" fn(
            *mut std::ffi::c_void,
            i32,
            *const ComGuid,
        ) -> i32 = std::mem::transmute(*vtbl.add(14));
        let get_vol_fn: unsafe extern "system" fn(*mut std::ffi::c_void, *mut f32) -> i32 =
            std::mem::transmute(*vtbl.add(9));
        let get_mute_fn: unsafe extern "system" fn(*mut std::ffi::c_void, *mut i32) -> i32 =
            std::mem::transmute(*vtbl.add(15));

        if let Some(p) = level_pct {
            let scalar = (p.min(100) as f32) / 100.0;
            let _ = set_vol_fn(ep_vol, scalar, &GUID_NULL_COM);
            if p > 0 && mute.is_none() {
                let _ = set_mute_fn(ep_vol, 0, &GUID_NULL_COM);
            }
        }
        if let Some(m) = mute {
            let _ = set_mute_fn(ep_vol, if m { 1 } else { 0 }, &GUID_NULL_COM);
        }

        let mut level: f32 = 0.0;
        let mut muted: i32 = 0;
        let _ = get_vol_fn(ep_vol, &mut level);
        let _ = get_mute_fn(ep_vol, &mut muted);
        com_release(ep_vol);

        let pct = (level.clamp(0.0, 1.0) * 100.0).round() as u8;
        Some((pct, muted != 0))
    }
}

#[tauri::command]
async fn set_system_volume(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppSharedState>,
    level_pct: Option<u8>,
    mute: Option<bool>,
) -> Result<(u8, bool), String> {
    ensure_window_allowed(
        window.label(),
        &[
            "main",
            "notch_*",
            "quick_panel",
            "desktop_widgets",
            "desktop_widgets_*",
        ],
    )?;
    let (pct, muted) = tauri::async_runtime::spawn_blocking(move || {
        struct VolComGuard(bool);
        impl Drop for VolComGuard {
            fn drop(&mut self) {
                if self.0 {
                    unsafe { windows::Win32::System::Com::CoUninitialize() };
                }
            }
        }
        let _com = VolComGuard(unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_MULTITHREADED,
            )
            .is_ok()
        });
        write_system_volume_and_mute(level_pct, mute)
    })
    .await
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "Không thể truy cập âm thanh hệ thống".to_string())?;
    VOLUME_DIRTY.store(true, Ordering::Release);
    if let Ok(mut hw) = state.hw.lock() {
        hw.volume_pct = pct;
        hw.volume_muted = muted;
        hw.vol_seq = hw.vol_seq.wrapping_add(1);
        hw.vol_kind = if muted { "vol_mute".into() } else { "vol_set".into() };
        emit_to_allowed_windows(
            &app_handle,
            &[
                "main",
                "notch_*",
                "dock",
                "rail",
                "quick_panel",
                "desktop_widgets",
                "desktop_widgets_*",
                "scene_strip",
            ],
            "island-hw",
            &*hw,
        );
    }
    Ok((pct, muted))
}

/// Điều chỉnh mức tiêu thụ RAM của WebView2 (`LOW` cho cửa sổ đang ẩn, `NORMAL` cho cửa sổ đang hiển thị)
fn apply_webview_memory_level(win: &tauri::WebviewWindow, low: bool) {
    let level = if low {
        webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    } else {
        webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    };
    let _ = win.with_webview(move |wv| unsafe {
        if let Ok(core) = wv.controller().CoreWebView2() {
            if let Ok(core19) = windows::core::Interface::cast::<
                webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_19,
            >(&core)
            {
                let _ = core19.SetMemoryUsageTargetLevel(level);
            }
        }
    });
}

/// Giữ tương thích cho các cửa sổ con (ví dụ Music): luôn dùng mức NORMAL khi cửa sổ đang hiển thị để tránh nghẽn GC
fn apply_webview_low_memory(win: &tauri::WebviewWindow) {
    apply_webview_memory_level(win, false);
}

/// Giải phóng bộ nhớ Working Set không dùng tới của cả tiến trình Rust lẫn cây tiến trình con WebView2
fn trim_process_tree_memory() {
    unsafe {
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
        let my_pid = GetCurrentProcessId();
        let snap = CreateToolhelp32Snapshot(0x00000002, 0);
        if snap.is_null() || snap as isize == -1 {
            return;
        }
        let mut entries: Vec<(u32, u32)> = Vec::with_capacity(128);
        let mut pe: ProcessEntry32W = std::mem::zeroed();
        pe.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                entries.push((pe.th32_process_id, pe.th32_parent_process_id));
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);

        let mut target_pids = vec![my_pid];
        let mut idx = 0;
        while idx < target_pids.len() {
            let parent = target_pids[idx];
            idx += 1;
            for &(pid, ppid) in &entries {
                if ppid == parent && !target_pids.contains(&pid) {
                    target_pids.push(pid);
                }
            }
        }

        // PROCESS_QUERY_LIMITED_INFORMATION (0x1000) | PROCESS_QUERY_INFORMATION (0x0400) | PROCESS_SET_QUOTA (0x0100)
        for &pid in target_pids.iter().skip(1) {
            let h = OpenProcess(0x1000 | 0x0400 | 0x0100, 0, pid);
            if !h.is_null() {
                let _ = K32EmptyWorkingSet(h);
                let _ = CloseHandle(h);
            }
        }
    }
}

#[tauri::command]
async fn trim_system_memory(window: tauri::Window) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["settings"])?;
    tauri::async_runtime::spawn_blocking(trim_process_tree_memory)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn set_auto_trim_memory(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    enable: bool,
) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    AUTO_TRIM_MEMORY.store(enable, Ordering::Relaxed);
    let island_vis = ISLAND_VISIBLE.load(Ordering::Acquire);
    for (lbl, w) in app_handle.webview_windows() {
        let low = if !enable {
            false
        } else {
            !island_vis && (lbl == "main" || lbl.starts_with("notch_"))
        };
        apply_webview_memory_level(&w, low);
    }
    Ok(())
}

#[tauri::command]
fn set_global_hotkeys(window: tauri::Window, enable: bool) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    HOTKEYS_ENABLED.store(enable, Ordering::Relaxed);
    post_resync_hotkeys();
    Ok(())
}

#[repr(C)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_xpels_per_meter: i32,
    bi_ypels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    bmi_header: BitmapInfoHeader,
    bmi_colors: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FileTimeRaw {
    dw_low_date_time: u32,
    dw_high_date_time: u32,
}

#[repr(C)]
struct MemoryStatusEx {
    dw_length: u32,
    dw_memory_load: u32,
    ull_total_phys: u64,
    ull_avail_phys: u64,
    ull_total_page_file: u64,
    ull_avail_page_file: u64,
    ull_total_virtual: u64,
    ull_avail_virtual: u64,
    ull_avail_extended_virtual: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MibIfRow {
    _wsz_name: [u16; 256],
    dw_index: u32,
    dw_type: u32,
    _dw_mtu: u32,
    _dw_speed: u32,
    _dw_phys_addr_len: u32,
    _b_phys_addr: [u8; 8],
    _dw_admin_status: u32,
    dw_oper_status: u32,
    _dw_last_change: u32,
    dw_in_octets: u32,
    _dw_in_ucast_pkts: u32,
    _dw_in_nucast_pkts: u32,
    _dw_in_discards: u32,
    _dw_in_errors: u32,
    _dw_in_unknown_protos: u32,
    dw_out_octets: u32,
    _dw_out_ucast_pkts: u32,
    _dw_out_nucast_pkts: u32,
    _dw_out_discards: u32,
    _dw_out_errors: u32,
    _dw_out_qlen: u32,
    _dw_descr_len: u32,
    _b_descr: [u8; 256],
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetDC(h_wnd: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    fn ReleaseDC(h_wnd: *mut std::ffi::c_void, h_dc: *mut std::ffi::c_void) -> i32;
    fn GetSystemMetrics(n_index: i32) -> i32;
    fn GetWindowTextW(h_wnd: *mut std::ffi::c_void, lp_string: *mut u16, n_max_count: i32) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    fn DeleteDC(hdc: *mut std::ffi::c_void) -> i32;
    fn CreateDIBSection(
        hdc: *mut std::ffi::c_void,
        lpbmi: *const BitmapInfo,
        usage: u32,
        ppv_bits: *mut *mut std::ffi::c_void,
        h_section: *mut std::ffi::c_void,
        offset: u32,
    ) -> *mut std::ffi::c_void;
    fn SelectObject(hdc: *mut std::ffi::c_void, h: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    fn DeleteObject(ho: *mut std::ffi::c_void) -> i32;
    fn SetStretchBltMode(hdc: *mut std::ffi::c_void, mode: i32) -> i32;
    fn StretchBlt(
        hdc_dest: *mut std::ffi::c_void,
        x_dest: i32,
        y_dest: i32,
        w_dest: i32,
        h_dest: i32,
        hdc_src: *mut std::ffi::c_void,
        x_src: i32,
        y_src: i32,
        w_src: i32,
        h_src: i32,
        rop: u32,
    ) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
    fn GetSystemTimes(
        lp_idle_time: *mut FileTimeRaw,
        lp_kernel_time: *mut FileTimeRaw,
        lp_user_time: *mut FileTimeRaw,
    ) -> i32;
}

#[link(name = "iphlpapi")]
unsafe extern "system" {
    fn GetIfTable(p_if_table: *mut u8, pdw_size: *mut u32, b_order: i32) -> u32;
}

const fn make_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if (c & 1) != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

const PNG_CRC_TABLE: [u32; 256] = make_crc32_table();

fn png_crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = PNG_CRC_TABLE[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

fn append_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(tag);
    out.extend_from_slice(payload);
    let crc = png_crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn encode_rgb24_to_png(width: u32, height: u32, bgr_top_down: &[u8], stride: usize) -> Vec<u8> {
    let row_len = 1 + (width as usize) * 3;
    let mut raw_scan = Vec::with_capacity(row_len * (height as usize));
    for y in 0..height as usize {
        raw_scan.push(0); // filter type None
        let src_row = &bgr_top_down[y * stride..y * stride + (width as usize) * 3];
        for px in src_row.chunks_exact(3) {
            raw_scan.push(px[2]); // R
            raw_scan.push(px[1]); // G
            raw_scan.push(px[0]); // B
        }
    }

    // Zlib uncompressed stream with stored DEFLATE blocks
    let num_blocks = (raw_scan.len() + 65534) / 65535;
    let mut zlib = Vec::with_capacity(2 + raw_scan.len() + num_blocks * 5 + 4);
    zlib.push(0x78);
    zlib.push(0x01);

    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in &raw_scan {
        s1 = (s1 + b as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    let adler = (s2 << 16) | s1;

    let mut offset = 0usize;
    while offset < raw_scan.len() {
        let chunk_len = (raw_scan.len() - offset).min(65535);
        let is_last = offset + chunk_len >= raw_scan.len();
        zlib.push(if is_last { 1 } else { 0 });
        let len_u16 = chunk_len as u16;
        zlib.extend_from_slice(&len_u16.to_le_bytes());
        zlib.extend_from_slice(&(!len_u16).to_le_bytes());
        zlib.extend_from_slice(&raw_scan[offset..offset + chunk_len]);
        offset += chunk_len;
    }
    zlib.extend_from_slice(&adler.to_be_bytes());

    let mut png = Vec::with_capacity(8 + 25 + 12 + zlib.len() + 12);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 2; // RGB
    append_png_chunk(&mut png, b"IHDR", &ihdr);
    append_png_chunk(&mut png, b"IDAT", &zlib);
    append_png_chunk(&mut png, b"IEND", &[]);
    png
}

fn capture_foreground_window_png(own_hwnds: &[isize]) -> Result<AiFileAttachment, String> {
    unsafe {
        let fg = GetForegroundWindow();
        let mut src_x = 0i32;
        let mut src_y = 0i32;
        let mut src_w = GetSystemMetrics(0).max(640);
        let mut src_h = GetSystemMetrics(1).max(360);
        let mut title = "Màn hình chính.png".to_string();

        if !fg.0.is_null()
            && !own_hwnds.contains(&(fg.0 as isize))
            && IsWindowVisible(fg.0) != 0
            && IsIconic(fg.0) == 0
        {
            let mut wr = RECT::default();
            if GetWindowRect(fg, &mut wr).is_ok() {
                let w = wr.right - wr.left;
                let h = wr.bottom - wr.top;
                if w >= 80 && h >= 60 {
                    src_x = wr.left;
                    src_y = wr.top;
                    src_w = w;
                    src_h = h;
                    let mut tbuf = [0u16; 128];
                    let tlen = GetWindowTextW(fg.0, tbuf.as_mut_ptr(), 128);
                    if tlen > 0 {
                        let raw_title = String::from_utf16_lossy(&tbuf[..tlen as usize])
                            .trim()
                            .to_string();
                        if !raw_title.is_empty() {
                            let short: String = raw_title.chars().take(28).collect();
                            title = format!("{}.png", short);
                        }
                    }
                }
            }
        }

        let max_w = 960.0f64;
        let max_h = 600.0f64;
        let scale = (max_w / src_w as f64).min(max_h / src_h as f64).min(1.0);
        let dst_w = ((src_w as f64 * scale).round() as i32).max(64);
        let dst_h = ((src_h as f64 * scale).round() as i32).max(48);

        let screen_dc = GetDC(std::ptr::null_mut());
        if screen_dc.is_null() {
            return Err("Không thể lấy DC màn hình để chụp ảnh".to_string());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_null() {
            let _ = ReleaseDC(std::ptr::null_mut(), screen_dc);
            return Err("Không thể tạo CompatibleDC".to_string());
        }

        let bi = BitmapInfo {
            bmi_header: BitmapInfoHeader {
                bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                bi_width: dst_w,
                bi_height: -dst_h, // top-down DIB
                bi_planes: 1,
                bi_bit_count: 24,
                bi_compression: 0, // BI_RGB
                bi_size_image: 0,
                bi_xpels_per_meter: 0,
                bi_ypels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            },
            bmi_colors: [0; 3],
        };

        let mut bits_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let h_bmp = CreateDIBSection(mem_dc, &bi, 0, &mut bits_ptr, std::ptr::null_mut(), 0);
        if h_bmp.is_null() || bits_ptr.is_null() {
            if !h_bmp.is_null() {
                let _ = DeleteObject(h_bmp);
            }
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(std::ptr::null_mut(), screen_dc);
            return Err("Không thể cấp phát bitmap chụp ảnh".to_string());
        }

        let old_obj = SelectObject(mem_dc, h_bmp);
        let _ = SetStretchBltMode(mem_dc, 4); // HALFTONE
        let ok = StretchBlt(
            mem_dc,
            0,
            0,
            dst_w,
            dst_h,
            screen_dc,
            src_x,
            src_y,
            src_w,
            src_h,
            0x00CC0020, // SRCCOPY
        );

        let stride = (((dst_w as usize) * 3 + 3) & !3) as usize;
        let png_res = if ok != 0 {
            let total_bytes = stride * (dst_h as usize);
            let pixels = std::slice::from_raw_parts(bits_ptr as *const u8, total_bytes);
            Ok(encode_rgb24_to_png(dst_w as u32, dst_h as u32, pixels, stride))
        } else {
            Err("Không thể chụp nội dung cửa sổ".to_string())
        };

        // Giải phóng triệt để 100% GDI handles ngay lập tức
        let _ = SelectObject(mem_dc, old_obj);
        let _ = DeleteObject(h_bmp);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(std::ptr::null_mut(), screen_dc);

        let png_bytes = png_res?;
        let kb = png_bytes.len() as f64 / 1024.0;
        let size_str = if kb < 1024.0 {
            format!("{:.0} KB", kb)
        } else {
            format!("{:.1} MB", kb / 1024.0)
        };
        let b64 = base64_encode(&png_bytes);
        Ok(AiFileAttachment {
            name: title,
            is_image: true,
            size_str,
            data: format!("data:image/png;base64,{}", b64),
        })
    }
}

#[tauri::command]
async fn capture_active_window(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
) -> Result<AiFileAttachment, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    let mut own: Vec<isize> = Vec::new();
    for lbl in ["main", "notch_2", "notch_3", "notch_4", "settings"] {
        if let Some(w) = app_handle.get_webview_window(lbl) {
            if let Ok(h) = w.hwnd() {
                own.push(h.0 as isize);
            }
        }
    }
    tauri::async_runtime::spawn_blocking(move || capture_foreground_window_png(&own))
        .await
        .map_err(|e| e.to_string())?
}

struct SystemMetricsTracker {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    has_cpu_prev: bool,
    prev_net: HashMap<u32, (u32, u32)>,
    prev_net_at: Option<Instant>,
    net_buf: Vec<u8>,
}

impl SystemMetricsTracker {
    fn new() -> Self {
        Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            has_cpu_prev: false,
            prev_net: HashMap::new(),
            prev_net_at: None,
            net_buf: vec![0u8; 32768],
        }
    }

    fn ft_to_u64(ft: FileTimeRaw) -> u64 {
        ((ft.dw_high_date_time as u64) << 32) | (ft.dw_low_date_time as u64)
    }

    fn sample(&mut self) -> (u8, u8, u16, u16, u32, u32) {
        let mut cpu_pct = 0u8;
        let mut ram_pct = 0u8;
        let mut ram_used_x10 = 0u16;
        let mut ram_total_x10 = 0u16;
        let mut net_down_kbps = 0u32;
        let mut net_up_kbps = 0u32;

        unsafe {
            // 1. RAM
            let mut mem: MemoryStatusEx = std::mem::zeroed();
            mem.dw_length = std::mem::size_of::<MemoryStatusEx>() as u32;
            if GlobalMemoryStatusEx(&mut mem) != 0 && mem.ull_total_phys > 0 {
                ram_pct = mem.dw_memory_load.min(100) as u8;
                let total_gb = mem.ull_total_phys as f64 / 1_073_741_824.0;
                let used_gb = mem.ull_total_phys.saturating_sub(mem.ull_avail_phys) as f64 / 1_073_741_824.0;
                ram_total_x10 = (total_gb * 10.0).round().clamp(0.0, 65000.0) as u16;
                ram_used_x10 = (used_gb * 10.0).round().clamp(0.0, 65000.0) as u16;
            }

            // 2. CPU
            let mut f_idle = FileTimeRaw::default();
            let mut f_kernel = FileTimeRaw::default();
            let mut f_user = FileTimeRaw::default();
            if GetSystemTimes(&mut f_idle, &mut f_kernel, &mut f_user) != 0 {
                let idle = Self::ft_to_u64(f_idle);
                let kernel = Self::ft_to_u64(f_kernel);
                let user = Self::ft_to_u64(f_user);
                if self.has_cpu_prev {
                    let d_idle = idle.saturating_sub(self.prev_idle);
                    let d_total = kernel
                        .saturating_sub(self.prev_kernel)
                        .saturating_add(user.saturating_sub(self.prev_user));
                    if d_total > 0 {
                        let busy = d_total.saturating_sub(d_idle);
                        cpu_pct = ((busy as f64 / d_total as f64) * 100.0)
                            .round()
                            .clamp(0.0, 100.0) as u8;
                    }
                }
                self.prev_idle = idle;
                self.prev_kernel = kernel;
                self.prev_user = user;
                self.has_cpu_prev = true;
            }

            // 3. Network speed (GetIfTable)
            let mut sz = self.net_buf.len() as u32;
            let mut ret = GetIfTable(self.net_buf.as_mut_ptr(), &mut sz, 0);
            if ret == 122 && (sz as usize) > self.net_buf.len() && (sz as usize) <= 512 * 1024 {
                self.net_buf.resize(sz as usize, 0);
                ret = GetIfTable(self.net_buf.as_mut_ptr(), &mut sz, 0);
            }
            if ret == 0 && self.net_buf.len() >= 4 {
                let count = u32::from_ne_bytes([
                    self.net_buf[0],
                    self.net_buf[1],
                    self.net_buf[2],
                    self.net_buf[3],
                ]) as usize;
                let row_size = std::mem::size_of::<MibIfRow>();
                let max_fit = (self.net_buf.len().saturating_sub(4)) / row_size;
                let n = count.min(max_fit);

                let now = Instant::now();
                let dt_secs = self
                    .prev_net_at
                    .map(|t| t.elapsed().as_secs_f64())
                    .unwrap_or(0.0);

                let mut d_in_bytes: u64 = 0;
                let mut d_out_bytes: u64 = 0;
                let rows_ptr = self.net_buf.as_ptr().add(4) as *const MibIfRow;
                for i in 0..n {
                    let row = &*rows_ptr.add(i);
                    // Loại trừ loopback (24) và giao diện không hoạt động (oper_status == 5 là IF_OPER_STATUS_OPERATIONAL)
                    if row.dw_type == 24 || row.dw_oper_status != 5 {
                        continue;
                    }
                    if let Some(&(p_in, p_out)) = self.prev_net.get(&row.dw_index) {
                        let di = row.dw_in_octets.wrapping_sub(p_in);
                        let do_ = row.dw_out_octets.wrapping_sub(p_out);
                        if di < 250_000_000 {
                            d_in_bytes = d_in_bytes.saturating_add(di as u64);
                        }
                        if do_ < 250_000_000 {
                            d_out_bytes = d_out_bytes.saturating_add(do_ as u64);
                        }
                    }
                    self.prev_net
                        .insert(row.dw_index, (row.dw_in_octets, row.dw_out_octets));
                }
                if dt_secs >= 0.25 {
                    net_down_kbps = ((d_in_bytes as f64 / 1024.0) / dt_secs)
                        .round()
                        .clamp(0.0, 9_999_999.0) as u32;
                    net_up_kbps = ((d_out_bytes as f64 / 1024.0) / dt_secs)
                        .round()
                        .clamp(0.0, 9_999_999.0) as u32;
                }
                self.prev_net_at = Some(now);
            }
        }

        (cpu_pct, ram_pct, ram_used_x10, ram_total_x10, net_down_kbps, net_up_kbps)
    }
}

// ============================================================
// CÁC TÍNH NĂNG MỞ RỘNG (QR, LAN SEND, QUICK OPS, COLOR PICKER, PRIVACY, DOWNLOADS, DEVICES)
// ============================================================

mod island_qr {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Matrix {
        pub size: usize,
        pub version: u8,
        pub mask: u8,
        pub modules: Vec<bool>,
    }

    impl Matrix {
        pub fn get(&self, x: usize, y: usize) -> bool {
            self.modules[y * self.size + x]
        }
    }

    fn blocks(version: u8) -> (usize, &'static [(usize, usize)]) {
        match version {
            1 => (10, &[(1, 16)]),
            2 => (16, &[(1, 28)]),
            3 => (26, &[(1, 44)]),
            4 => (18, &[(2, 32)]),
            5 => (24, &[(2, 43)]),
            6 => (16, &[(4, 27)]),
            7 => (18, &[(4, 31)]),
            8 => (22, &[(2, 38), (2, 39)]),
            9 => (22, &[(3, 36), (2, 37)]),
            _ => (26, &[(4, 43), (1, 44)]),
        }
    }

    fn data_capacity(version: u8) -> usize {
        blocks(version).1.iter().map(|(n, d)| n * d).sum()
    }

    fn alignment_positions(version: u8) -> &'static [usize] {
        match version {
            1 => &[],
            2 => &[6, 18],
            3 => &[6, 22],
            4 => &[6, 26],
            5 => &[6, 30],
            6 => &[6, 34],
            7 => &[6, 22, 38],
            8 => &[6, 24, 42],
            9 => &[6, 26, 46],
            _ => &[6, 28, 50],
        }
    }

    fn gf_mul(a: u8, b: u8) -> u8 {
        let (mut a, mut b, mut r) = (a as u16, b, 0u16);
        while b != 0 {
            if b & 1 != 0 {
                r ^= a;
            }
            a <<= 1;
            if a & 0x100 != 0 {
                a ^= 0x11D;
            }
            b >>= 1;
        }
        r as u8
    }

    pub fn rs_ecc(data: &[u8], n: usize) -> Vec<u8> {
        let mut poly = vec![0u8; n];
        poly[n - 1] = 1;
        let mut root = 1u8;
        for _ in 0..n {
            for j in 0..n {
                poly[j] = gf_mul(poly[j], root);
                if j + 1 < n {
                    poly[j] ^= poly[j + 1];
                }
            }
            root = gf_mul(root, 2);
        }
        let mut rem = vec![0u8; n];
        for &b in data {
            let factor = b ^ rem[0];
            rem.remove(0);
            rem.push(0);
            for (r, g) in rem.iter_mut().zip(&poly) {
                *r ^= gf_mul(*g, factor);
            }
        }
        rem
    }

    fn format_bits(mask: u8) -> u16 {
        let data = mask as u32;
        let mut rem = data;
        for _ in 0..10 {
            rem = (rem << 1) ^ ((rem >> 9) * 0x537);
        }
        (((data << 10) | rem) ^ 0x5412) as u16
    }

    fn version_bits(version: u8) -> u32 {
        let mut rem = version as u32;
        for _ in 0..12 {
            rem = (rem << 1) ^ ((rem >> 11) * 0x1F25);
        }
        ((version as u32) << 12) | rem
    }

    struct Grid {
        size: usize,
        dark: Vec<bool>,
        func: Vec<bool>,
    }

    impl Grid {
        fn set(&mut self, x: usize, y: usize, dark: bool) {
            let i = y * self.size + x;
            self.dark[i] = dark;
            self.func[i] = true;
        }

        fn finder(&mut self, cx: i32, cy: i32) {
            for dy in -4i32..=4 {
                for dx in -4i32..=4 {
                    let (x, y) = (cx + dx, cy + dy);
                    if x < 0 || y < 0 || x >= self.size as i32 || y >= self.size as i32 {
                        continue;
                    }
                    let d = dx.abs().max(dy.abs());
                    self.set(x as usize, y as usize, d != 2 && d != 4);
                }
            }
        }

        fn alignment(&mut self, cx: usize, cy: usize) {
            for dy in -2i32..=2 {
                for dx in -2i32..=2 {
                    self.set(
                        (cx as i32 + dx) as usize,
                        (cy as i32 + dy) as usize,
                        dx.abs().max(dy.abs()) != 1,
                    );
                }
            }
        }

        fn format(&mut self, mask: u8) {
            let bits = format_bits(mask);
            let bit = |i: u32| (bits >> i) & 1 != 0;
            let s = self.size;
            for i in 0..=5 {
                self.set(8, i, bit(i as u32));
            }
            self.set(8, 7, bit(6));
            self.set(8, 8, bit(7));
            self.set(7, 8, bit(8));
            for i in 9..15 {
                self.set(14 - i, 8, bit(i as u32));
            }
            for i in 0..8 {
                self.set(s - 1 - i, 8, bit(i as u32));
            }
            for i in 8..15 {
                self.set(8, s - 15 + i, bit(i as u32));
            }
            self.set(8, s - 8, true);
        }

        fn version(&mut self, version: u8) {
            if version < 7 {
                return;
            }
            let bits = version_bits(version);
            let s = self.size;
            for i in 0..18 {
                let dark = (bits >> i) & 1 != 0;
                let (a, b) = (s - 11 + i % 3, i / 3);
                self.set(a, b, dark);
                self.set(b, a, dark);
            }
        }
    }

    fn mask_bit(mask: u8, x: usize, y: usize) -> bool {
        match mask {
            0 => (x + y) % 2 == 0,
            1 => y % 2 == 0,
            2 => x % 3 == 0,
            3 => (x + y) % 3 == 0,
            4 => (x / 3 + y / 2) % 2 == 0,
            5 => x * y % 2 + x * y % 3 == 0,
            6 => (x * y % 2 + x * y % 3) % 2 == 0,
            _ => ((x + y) % 2 + x * y % 3) % 2 == 0,
        }
    }

    fn penalty(size: usize, m: &[bool]) -> u32 {
        let at = |x: usize, y: usize| m[y * size + x];
        let mut score = 0u32;
        for horizontal in [true, false] {
            for a in 0..size {
                let line: Vec<bool> = (0..size)
                    .map(|b| if horizontal { at(b, a) } else { at(a, b) })
                    .collect();
                let mut run = 1;
                for i in 1..=size {
                    if i < size && line[i] == line[i - 1] {
                        run += 1;
                    } else {
                        if run >= 5 {
                            score += 3 + (run - 5) as u32;
                        }
                        run = 1;
                    }
                }
                let pat = [true, false, true, true, true, false, true];
                for i in 0..size.saturating_sub(6) {
                    if (0..7).all(|k| line[i + k] == pat[k]) {
                        let light = |from: i32, to: i32| {
                            (from..to).all(|k| k < 0 || k >= size as i32 || !line[k as usize])
                        };
                        if light(i as i32 - 4, i as i32) || light(i as i32 + 7, i as i32 + 11) {
                            score += 40;
                        }
                    }
                }
            }
        }
        for y in 0..size - 1 {
            for x in 0..size - 1 {
                let c = at(x, y);
                if c == at(x + 1, y) && c == at(x, y + 1) && c == at(x + 1, y + 1) {
                    score += 3;
                }
            }
        }
        let dark = m.iter().filter(|d| **d).count() as i64;
        let total = (size * size) as i64;
        let k = ((dark * 20 - total * 10).abs() + total - 1) / total - 1;
        score + (k.max(0) as u32) * 10
    }

    pub fn encode(text: &str) -> Option<Matrix> {
        let bytes = text.as_bytes();
        let version = (1u8..=10).find(|v| {
            let count_bits = if *v < 10 { 8 } else { 16 };
            4 + count_bits + bytes.len() * 8 <= data_capacity(*v) * 8
        })?;
        let cap = data_capacity(version);
        let mut bits: Vec<bool> = Vec::with_capacity(cap * 8);
        let push = |v: u32, n: usize, bits: &mut Vec<bool>| {
            for i in (0..n).rev() {
                bits.push((v >> i) & 1 != 0);
            }
        };
        push(0b0100, 4, &mut bits);
        push(bytes.len() as u32, if version < 10 { 8 } else { 16 }, &mut bits);
        for b in bytes {
            push(*b as u32, 8, &mut bits);
        }
        let room = cap * 8 - bits.len();
        push(0, room.min(4), &mut bits);
        while bits.len() % 8 != 0 {
            bits.push(false);
        }
        let mut data: Vec<u8> = bits
            .chunks(8)
            .map(|c| c.iter().fold(0u8, |a, b| (a << 1) | *b as u8))
            .collect();
        let mut pad = [0xECu8, 0x11].into_iter().cycle();
        while data.len() < cap {
            data.push(pad.next().unwrap());
        }
        let (ec_n, layout) = blocks(version);
        let mut dblocks: Vec<&[u8]> = Vec::new();
        let mut off = 0;
        for (n, len) in layout {
            for _ in 0..*n {
                dblocks.push(&data[off..off + len]);
                off += len;
            }
        }
        let eblocks: Vec<Vec<u8>> = dblocks.iter().map(|b| rs_ecc(b, ec_n)).collect();
        let mut stream = Vec::new();
        let max_d = dblocks.iter().map(|b| b.len()).max().unwrap_or(0);
        for i in 0..max_d {
            for b in &dblocks {
                if i < b.len() {
                    stream.push(b[i]);
                }
            }
        }
        for i in 0..ec_n {
            for b in &eblocks {
                stream.push(b[i]);
            }
        }

        let size = 17 + 4 * version as usize;
        let mut g = Grid {
            size,
            dark: vec![false; size * size],
            func: vec![false; size * size],
        };
        for i in 0..size {
            g.set(6, i, i % 2 == 0);
            g.set(i, 6, i % 2 == 0);
        }
        g.finder(3, 3);
        g.finder(size as i32 - 4, 3);
        g.finder(3, size as i32 - 4);
        let al = alignment_positions(version);
        for (i, &ay) in al.iter().enumerate() {
            for (j, &ax) in al.iter().enumerate() {
                let last = al.len() - 1;
                if (i == 0 && j == 0) || (i == 0 && j == last) || (i == last && j == 0) {
                    continue;
                }
                g.alignment(ax, ay);
            }
        }
        g.format(0);
        g.version(version);

        let mut idx = 0usize;
        let mut right = size as i32 - 1;
        while right >= 1 {
            if right == 6 {
                right = 5;
            }
            for vert in 0..size {
                for j in 0..2 {
                    let x = (right - j) as usize;
                    let upward = (right + 1) & 2 == 0;
                    let y = if upward { size - 1 - vert } else { vert };
                    if !g.func[y * size + x] && idx < stream.len() * 8 {
                        g.dark[y * size + x] = (stream[idx >> 3] >> (7 - (idx & 7))) & 1 != 0;
                        idx += 1;
                    }
                }
            }
            right -= 2;
        }

        let mut best: Option<(u32, u8, Vec<bool>)> = None;
        for mask in 0..8u8 {
            let mut t = Grid {
                size,
                dark: g.dark.clone(),
                func: g.func.clone(),
            };
            for y in 0..size {
                for x in 0..size {
                    if !t.func[y * size + x] && mask_bit(mask, x, y) {
                        t.dark[y * size + x] ^= true;
                    }
                }
            }
            t.format(mask);
            let p = penalty(size, &t.dark);
            if best.as_ref().is_none_or(|(bp, _, _)| p < *bp) {
                best = Some((p, mask, t.dark));
            }
        }
        let (_, mask, modules) = best?;
        Some(Matrix {
            size,
            version,
            mask,
            modules,
        })
    }

    pub fn encode_svg(text: &str) -> Result<String, String> {
        if text.as_bytes().len() > 213 {
            return Err("Nội dung quá dài cho mã QR (tối đa 213 byte UTF-8).".to_string());
        }
        let m = encode(text).ok_or_else(|| "Nội dung quá dài cho mã QR.".to_string())?;
        let quiet = 2usize;
        let full = m.size + quiet * 2;
        let mut path = String::with_capacity(m.size * m.size * 6);
        for y in 0..m.size {
            let mut x = 0usize;
            while x < m.size {
                if m.get(x, y) {
                    let start = x;
                    while x < m.size && m.get(x, y) {
                        x += 1;
                    }
                    let run = x - start;
                    path.push_str(&format!("M{},{}h{}v1h-{}z", start + quiet, y + quiet, run, run));
                } else {
                    x += 1;
                }
            }
        }
        Ok(format!(
            "<svg viewBox=\"0 0 {full} {full}\" xmlns=\"http://www.w3.org/2000/svg\" shape-rendering=\"crispEdges\"><rect width=\"{full}\" height=\"{full}\" fill=\"#ffffff\"/><path fill=\"#000000\" d=\"{path}\"/></svg>"
        ))
    }
}

#[tauri::command]
fn generate_qr_svg(window: tauri::Window, text: String) -> Result<String, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "quick_search"])?;
    island_qr::encode_svg(&text)
}

mod island_send {
    use super::format_file_size;
    use serde::Serialize;
    use std::fs::File;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket};
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    const MAX_HEAD: u64 = 8 * 1024;
    const MAX_CONN: usize = 32;
    pub const LAN_SEND_IDLE_TTL_SECS: u64 = 300;
    pub const LAN_SEND_MAX_LIFETIME_SECS: u64 = 900;

    pub(crate) fn is_lan_session_expired(
        started_secs: u64,
        idle_secs: u64,
        active_cnt: usize,
    ) -> bool {
        started_secs >= LAN_SEND_MAX_LIFETIME_SECS
            || (active_cnt == 0 && idle_secs >= LAN_SEND_IDLE_TTL_SECS)
    }

    #[derive(Clone, Serialize)]
    pub struct LanSendStartResponse {
        pub url: String,
        pub qr_svg: String,
        pub file_count: usize,
        pub total_size: String,
    }

    #[derive(Clone, Serialize)]
    pub struct LanSendProgressEvent {
        pub sent: u64,
        pub total: u64,
        pub files_done: usize,
        pub total_files: usize,
        pub active: bool,
    }

    struct ActiveSendSession {
        stop: Arc<AtomicBool>,
        addr: SocketAddr,
    }

    static ACTIVE_SEND: Mutex<Option<ActiveSendSession>> = Mutex::new(None);

    pub fn is_private(ip: [u8; 4]) -> bool {
        ip[0] == 10
            || (ip[0] == 172 && (16..=31).contains(&ip[1]))
            || (ip[0] == 192 && ip[1] == 168)
    }

    pub fn escape_html(s: &str) -> String {
        let mut o = String::with_capacity(s.len());
        for c in s.chars() {
            match c {
                '&' => o.push_str("&amp;"),
                '<' => o.push_str("&lt;"),
                '>' => o.push_str("&gt;"),
                '"' => o.push_str("&quot;"),
                '\'' => o.push_str("&#39;"),
                _ => o.push(c),
            }
        }
        o
    }

    pub fn pct(s: &str) -> String {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    }

    pub fn ascii_name(s: &str) -> String {
        let n: String = s
            .chars()
            .map(|c| {
                if (c.is_ascii_graphic() && c != '"' && c != '\\') || c == ' ' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if n.trim().is_empty() {
            "file".into()
        } else {
            n
        }
    }

    pub fn build_page(tok: &str, files: &[(String, u64)]) -> String {
        let mut rows = String::new();
        for (i, (name, size)) in files.iter().enumerate() {
            rows.push_str(&format!(
                "<a class=\"f\" href=\"/{tok}/f/{i}\" download><span class=\"n\">{}</span><span class=\"s\">{}</span><span class=\"b\">Tải về</span></a>\n",
                escape_html(name),
                format_file_size(*size)
            ));
        }
        format!(
            "<!doctype html><html lang=\"vi\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>Gửi từ Nimovay</title><style>\
body{{margin:0;font:16px -apple-system,system-ui,Segoe UI,Roboto,sans-serif;background:#0d0d12;color:#f2f2f5}}\
main{{max-width:560px;margin:0 auto;padding:28px 18px}}h1{{font-size:21px;margin:0 0 6px}}p{{color:#9a9aa8;margin:0 0 22px;font-size:14px}}\
.f{{display:flex;align-items:center;gap:12px;padding:14px 16px;margin:0 0 10px;border-radius:18px;background:#1b1c24;border:1px solid rgba(255,255,255,.08);color:inherit;text-decoration:none}}\
.n{{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-weight:600}}.s{{color:#9a9aa8;font-size:13px}}\
.b{{background:#0a84ff;color:#fff;border-radius:999px;padding:7px 14px;font-weight:600;font-size:13.5px}}\
</style></head><body><main><h1>Gửi từ Nimovay</h1><p>Chạm vào tệp bên dưới để lưu về điện thoại của bạn.</p>\n{rows}</main></body></html>"
        )
    }

    fn lan_ip() -> Option<Ipv4Addr> {
        let s = UdpSocket::bind("0.0.0.0:0").ok()?;
        s.connect("8.8.8.8:80").ok()?;
        match s.local_addr().ok()? {
            SocketAddr::V4(a) if is_private(a.ip().octets()) => Some(*a.ip()),
            _ => None,
        }
    }

    pub(crate) fn random_token() -> Result<String, String> {
        let bytes = super::csprng_bytes(16)?;
        Ok(super::base64url_no_pad(&bytes))
    }

    pub(crate) fn constant_time_eq(a: &str, b: &str) -> bool {
        let ab = a.as_bytes();
        let bb = b.as_bytes();
        let len_eq = ab.len() == bb.len();
        let max_len = ab.len().max(bb.len());
        let mut diff = 0u8;
        for i in 0..max_len {
            let x = if i < ab.len() { ab[i] } else { 0 };
            let y = if i < bb.len() { bb[i] } else { 0 };
            diff |= x ^ y;
        }
        len_eq && diff == 0
    }

    pub(crate) struct Shared {
        pub(crate) progress_cb: Option<Arc<dyn Fn(&LanSendProgressEvent) + Send + Sync>>,
        pub(crate) files: Vec<(String, String, u64)>,
        pub(crate) reached: Mutex<Vec<u64>>,
        pub(crate) active: Mutex<usize>,
        pub(crate) last: Mutex<Instant>,
        pub(crate) started_at: Instant,
    }

    impl Shared {
        fn report(&self, force: bool) {
            if let Ok(mut last) = self.last.lock() {
                if !force && last.elapsed() < Duration::from_millis(200) {
                    return;
                }
                *last = Instant::now();
            }
            let reached = self.reached.lock().unwrap_or_else(|e| e.into_inner());
            let total: u64 = self.files.iter().map(|f| f.2).sum();
            let active = *self.active.lock().unwrap_or_else(|e| e.into_inner()) > 0;
            let evt = LanSendProgressEvent {
                sent: reached.iter().sum(),
                total,
                files_done: reached
                    .iter()
                    .zip(&self.files)
                    .filter(|(r, f)| **r >= f.2)
                    .count(),
                total_files: self.files.len(),
                active,
            };
            if let Some(ref cb) = self.progress_cb {
                cb(&evt);
            }
        }
    }

    struct ActiveTransfer<'a>(&'a Shared);
    impl<'a> ActiveTransfer<'a> {
        fn enter(sh: &'a Shared) -> Self {
            {
                let mut active = sh.active.lock().unwrap_or_else(|e| e.into_inner());
                *active += 1;
            }
            sh.report(true);
            Self(sh)
        }
    }
    impl<'a> Drop for ActiveTransfer<'a> {
        fn drop(&mut self) {
            {
                let mut active = self.0.active.lock().unwrap_or_else(|e| e.into_inner());
                *active = active.saturating_sub(1);
            }
            self.0.report(true);
        }
    }

    struct Slot(Arc<AtomicUsize>);
    impl Slot {
        fn take(live: &Arc<AtomicUsize>) -> Slot {
            live.fetch_add(1, Ordering::Relaxed);
            Slot(live.clone())
        }
    }
    impl Drop for Slot {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::Relaxed);
        }
    }

    struct Deadline(TcpStream, Instant);
    impl Read for Deadline {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            let left = self.1.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(std::io::ErrorKind::TimedOut.into());
            }
            self.0.set_read_timeout(Some(left))?;
            self.0.read(b)
        }
    }

    fn respond(s: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) {
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = s.write_all(head.as_bytes());
        let _ = s.write_all(body);
    }

    fn is_session_halted(stop: &AtomicBool, started_at: Instant) -> bool {
        stop.load(Ordering::Relaxed)
            || started_at.elapsed().as_secs() >= LAN_SEND_MAX_LIFETIME_SECS
    }

    pub(crate) fn serve(
        mut s: TcpStream,
        tok: &str,
        sh: &Shared,
        stop: &AtomicBool,
        started_at: Instant,
    ) {
        let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
        if is_session_halted(stop, started_at) {
            let _ = s.shutdown(Shutdown::Both);
            return;
        }
        let Ok(clone) = s.try_clone() else { return };
        let mut r = BufReader::new(
            Deadline(clone, Instant::now() + Duration::from_secs(10)).take(MAX_HEAD),
        );
        let mut line = String::new();
        if r.read_line(&mut line).is_err() {
            return;
        }
        let mut done = false;
        loop {
            let mut h = Vec::new();
            match r.read_until(b'\n', &mut h) {
                Ok(0) | Err(_) => break,
                Ok(_) if h == b"\r\n" || h == b"\n" => {
                    done = true;
                    break;
                }
                _ => {}
            }
        }
        if is_session_halted(stop, started_at) {
            let _ = s.shutdown(Shutdown::Both);
            return;
        }
        if !done {
            respond(&mut s, "431 Request Header Fields Too Large", "text/plain", b"");
            return;
        }
        let mut parts = line.split_whitespace();
        let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        if method != "GET" {
            respond(&mut s, "405 Method Not Allowed", "text/plain", b"");
            return;
        }
        let Some(after_slash) = path.strip_prefix('/') else {
            respond(&mut s, "404 Not Found", "text/plain", b"");
            return;
        };
        let (tok_seg, rest) = match after_slash.find('/') {
            Some(pos) => (&after_slash[..pos], &after_slash[pos..]),
            None => (after_slash, ""),
        };
        if !constant_time_eq(tok_seg, tok) {
            respond(&mut s, "404 Not Found", "text/plain", b"");
            return;
        }
        let is_root = rest.is_empty() || rest == "/";
        let file_idx = rest
            .strip_prefix("/f/")
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|i| *i < sh.files.len());
        if !is_root && file_idx.is_none() {
            respond(&mut s, "404 Not Found", "text/plain", b"");
            return;
        }
        if let Ok(mut last) = sh.last.lock() {
            *last = Instant::now();
        }
        if is_root {
            let list: Vec<(String, u64)> =
                sh.files.iter().map(|f| (f.1.clone(), f.2)).collect();
            respond(
                &mut s,
                "200 OK",
                "text/html; charset=utf-8",
                build_page(tok, &list).as_bytes(),
            );
            return;
        }
        let Some(i) = file_idx else {
            respond(&mut s, "404 Not Found", "text/plain", b"");
            return;
        };
        let (fpath, name, _) = &sh.files[i];
        let Ok(mut f) = File::open(fpath) else {
            respond(&mut s, "404 Not Found", "text/plain", b"");
            return;
        };
        let Ok(md) = f.metadata() else {
            respond(&mut s, "404 Not Found", "text/plain", b"");
            return;
        };
        let live_size = md.len();
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {live_size}\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\nContent-Disposition: attachment; filename=\"{}\"; filename*=UTF-8''{}\r\nConnection: close\r\n\r\n",
            ascii_name(name),
            pct(name)
        );
        if s.write_all(head.as_bytes()).is_err() {
            return;
        }
        let _transfer_guard = ActiveTransfer::enter(sh);
        let mut buf = [0u8; 64 * 1024];
        let mut sent = 0u64;
        loop {
            if is_session_halted(stop, started_at) {
                let _ = s.shutdown(Shutdown::Both);
                break;
            }
            let Ok(n) = f.read(&mut buf) else {
                break;
            };
            if n == 0 {
                break;
            }
            if is_session_halted(stop, started_at) {
                let _ = s.shutdown(Shutdown::Both);
                break;
            }
            if s.write_all(&buf[..n]).is_err() {
                break;
            }
            sent += n as u64;
            if let Ok(mut r_vec) = sh.reached.lock() {
                r_vec[i] = r_vec[i].max(sent);
            }
            sh.report(false);
        }
    }

    pub fn stop_current() {
        if let Ok(mut g) = ACTIVE_SEND.lock() {
            if let Some(sess) = g.take() {
                sess.stop.store(true, Ordering::Relaxed);
                let _ = TcpStream::connect_timeout(&sess.addr, Duration::from_millis(250));
            }
        }
    }

    pub fn start(
        app: tauri::AppHandle,
        paths: Vec<String>,
    ) -> Result<LanSendStartResponse, String> {
        if paths.len() > 64 {
            return Err("Tối đa 64 tệp mỗi phiên chia sẻ LAN.".into());
        }
        stop_current();
        let files: Vec<(String, String, u64)> = paths
            .iter()
            .filter_map(|p| {
                let path = Path::new(p);
                if !crate::is_authorized_user_path(path) {
                    return None;
                }
                let md = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
                let name = path.file_name()?.to_string_lossy().to_string();
                Some((p.clone(), name, md.len()))
            })
            .collect();
        if files.is_empty() {
            return Err("Không có tệp hợp lệ đã kéo thả vào khay để gửi qua LAN.".into());
        }
        let tok = random_token()?;
        let ip = lan_ip().ok_or("Chưa kết nối mạng Wi-Fi / LAN nội bộ.")?;
        let listener = TcpListener::bind((ip, 0)).map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let ip_oct = ip.octets();
        let url = format!(
            "http://{}.{}.{}.{}:{}/{}/",
            ip_oct[0], ip_oct[1], ip_oct[2], ip_oct[3], addr.port(), tok
        );
        let qr_svg = super::island_qr::encode_svg(&url)?;
        let total_bytes: u64 = files.iter().map(|f| f.2).sum();
        let file_count = files.len();

        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        if let Ok(mut g) = ACTIVE_SEND.lock() {
            *g = Some(ActiveSendSession {
                stop: stop.clone(),
                addr,
            });
        }

        let started_at = Instant::now();
        let sh = Arc::new(Shared {
            progress_cb: Some(Arc::new(move |evt| {
                super::emit_to_allowed_windows(
                    &app,
                    &["main", "notch_*"],
                    "island-send-progress",
                    evt,
                );
            })),
            files,
            reached: Mutex::new(vec![0; file_count]),
            active: Mutex::new(0),
            last: Mutex::new(Instant::now()),
            started_at,
        });
        let _ = listener.set_nonblocking(true);
        let session_port = addr.port();
        let live = Arc::new(AtomicUsize::new(0));
        std::thread::spawn(move || {
            loop {
                let started_secs = sh.started_at.elapsed().as_secs();
                let idle_secs = sh.last.lock().map(|g| g.elapsed().as_secs()).unwrap_or(0);
                let active_cnt = sh.active.lock().map(|g| *g).unwrap_or(0);
                if stop2.load(Ordering::Relaxed)
                    || is_lan_session_expired(started_secs, idle_secs, active_cnt)
                {
                    break;
                }
                match listener.accept() {
                    Ok((c, _)) => {
                        let ok = matches!(
                            c.peer_addr(),
                            Ok(SocketAddr::V4(a)) if is_private(a.ip().octets()) || a.ip().is_loopback()
                        );
                        if !ok || live.load(Ordering::Relaxed) >= MAX_CONN {
                            continue;
                        }
                        let slot = Slot::take(&live);
                        let (sh, tok, stop_req) = (sh.clone(), tok.clone(), stop2.clone());
                        let _ = std::thread::Builder::new().spawn(move || {
                            let _slot = slot;
                            serve(c, &tok, &sh, &stop_req, sh.started_at);
                        });
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(80));
                    }
                    Err(_) => break,
                }
            }
            if let Ok(mut g) = ACTIVE_SEND.lock() {
                if g.as_ref().map(|s| s.addr.port()) == Some(session_port) {
                    *g = None;
                }
            }
        });

        Ok(LanSendStartResponse {
            url,
            qr_svg,
            file_count,
            total_size: format_file_size(total_bytes),
        })
    }
}

#[tauri::command]
fn start_lan_send(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    paths: Vec<String>,
) -> Result<island_send::LanSendStartResponse, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    island_send::start(app_handle, paths)
}

#[tauri::command]
fn stop_lan_send(window: tauri::Window) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    island_send::stop_current();
    Ok(())
}

mod island_quick {
    use super::{format_file_size, DroppedFileItem, CREATE_NO_WINDOW};
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use windows::core::{GUID, HSTRING};
    use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_ContainerFormatBmp, GUID_ContainerFormatJpeg,
        GUID_ContainerFormatPng, GUID_ContainerFormatTiff, GUID_WICPixelFormat24bppBGR,
        GUID_WICPixelFormat32bppBGRA, IWICBitmapFrameEncode, IWICImagingFactory,
        WICBitmapDitherTypeNone, WICBitmapEncoderNoCache, WICBitmapInterpolationModeFant,
        WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::StructuredStorage::IPropertyBag2;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED,
    };

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Op {
        Half,
        Jpg,
        Png,
        Zip,
    }

    impl Op {
        pub fn parse(s: &str) -> Option<Self> {
            match s.trim().to_ascii_lowercase().as_str() {
                "half" => Some(Op::Half),
                "jpg" | "jpeg" => Some(Op::Jpg),
                "png" => Some(Op::Png),
                "zip" => Some(Op::Zip),
                _ => None,
            }
        }
    }

    const IMAGE_EXT: [&str; 9] = [
        "png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff", "ico",
    ];

    fn ext_of(p: &Path) -> String {
        p.extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default()
    }

    pub fn is_image(p: &str) -> bool {
        IMAGE_EXT.contains(&ext_of(Path::new(p)).as_str())
    }

    pub fn unique(base: PathBuf, exists: &dyn Fn(&Path) -> bool) -> PathBuf {
        if !exists(&base) {
            return base;
        }
        let dir = base.parent().map(Path::to_path_buf).unwrap_or_default();
        let stem = base
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let ext = base
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        for n in 2..1000 {
            let c = dir.join(format!("{stem} ({n}){ext}"));
            if !exists(&c) {
                return c;
            }
        }
        dir.join(format!("{stem} (mới){ext}"))
    }

    pub fn output_for(src: &str, op: Op, small: &str, exists: &dyn Fn(&Path) -> bool) -> PathBuf {
        let p = Path::new(src);
        let dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
        let stem = p
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let ext = ext_of(p);
        let keep = match ext.as_str() {
            "jpg" | "jpeg" | "png" | "bmp" | "tif" | "tiff" => ext,
            _ => "png".to_string(),
        };
        let base = match op {
            Op::Half => dir.join(format!("{stem} ({small}).{keep}")),
            Op::Jpg => dir.join(format!("{stem}.jpg")),
            Op::Png => dir.join(format!("{stem}.png")),
            Op::Zip => dir.join(format!("{stem}.zip")),
        };
        unique(base, exists)
    }

    pub fn zip_target(
        paths: &[String],
        archive: &str,
        exists: &dyn Fn(&Path) -> bool,
    ) -> Option<PathBuf> {
        let first = Path::new(paths.first()?);
        if paths.len() == 1 {
            return Some(output_for(&paths[0], Op::Zip, "", exists));
        }
        let dir = first.parent()?.to_path_buf();
        Some(unique(dir.join(format!("{archive}.zip")), exists))
    }

    fn container(dst: &Path) -> GUID {
        match dst
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .as_deref()
        {
            Some("jpg") | Some("jpeg") => GUID_ContainerFormatJpeg,
            Some("bmp") => GUID_ContainerFormatBmp,
            Some("tif") | Some("tiff") => GUID_ContainerFormatTiff,
            _ => GUID_ContainerFormatPng,
        }
    }

    fn read_scaled(
        factory: &IWICImagingFactory,
        src: &str,
        scale: f32,
    ) -> Option<(u32, u32, Vec<u8>)> {
        unsafe {
            let decoder = factory
                .CreateDecoderFromFilename(
                    &HSTRING::from(src),
                    None,
                    GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                )
                .ok()?;
            let frame = decoder.GetFrame(0).ok()?;
            let (mut w, mut h) = (0u32, 0u32);
            frame.GetSize(&mut w, &mut h).ok()?;
            if w == 0 || h == 0 {
                return None;
            }
            let sw = ((w as f32 * scale).round() as u32).max(1);
            let sh = ((h as f32 * scale).round() as u32).max(1);
            let scaler = factory.CreateBitmapScaler().ok()?;
            scaler
                .Initialize(&frame, sw, sh, WICBitmapInterpolationModeFant)
                .ok()?;
            let conv = factory.CreateFormatConverter().ok()?;
            conv.Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;
            if sw == 0 || sh == 0 || sw > 4096 || sh > 4096 {
                return None;
            }
            let buf_len = (sw as usize)
                .checked_mul(sh as usize)
                .and_then(|n| n.checked_mul(4))?;
            let stride = sw.checked_mul(4)?;
            let mut buf = vec![0u8; buf_len];
            conv.CopyPixels(std::ptr::null(), stride, &mut buf).ok()?;
            Some((sw, sh, buf))
        }
    }

    fn on_white(bgra: &[u8], w: u32, h: u32) -> Vec<u8> {
        let stride = (w * 3).div_ceil(4) * 4;
        let mut out = vec![0u8; (stride * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let s = ((y * w + x) * 4) as usize;
                let d = (y * stride + x * 3) as usize;
                let a = bgra[s + 3] as u32;
                for c in 0..3 {
                    out[d + c] = ((bgra[s + c] as u32 * a + 255 * (255 - a)) / 255) as u8;
                }
            }
        }
        out
    }

    fn write_image(
        factory: &IWICImagingFactory,
        dst: &Path,
        w: u32,
        h: u32,
        bgra: &[u8],
    ) -> Result<(), String> {
        let fmt = container(dst);
        let jpeg = fmt == GUID_ContainerFormatJpeg;
        unsafe {
            let bitmap = if jpeg {
                let px = on_white(bgra, w, h);
                factory.CreateBitmapFromMemory(
                    w,
                    h,
                    &GUID_WICPixelFormat24bppBGR,
                    (w * 3).div_ceil(4) * 4,
                    &px,
                )
            } else {
                factory.CreateBitmapFromMemory(
                    w,
                    h,
                    &GUID_WICPixelFormat32bppBGRA,
                    w * 4,
                    bgra,
                )
            }
            .map_err(|e| e.to_string())?;
            let stream = factory.CreateStream().map_err(|e| e.to_string())?;
            stream
                .InitializeFromFilename(&HSTRING::from(dst.as_os_str()), GENERIC_WRITE.0)
                .map_err(|e| e.to_string())?;
            let encoder = factory
                .CreateEncoder(&fmt, std::ptr::null())
                .map_err(|e| e.to_string())?;
            encoder
                .Initialize(&stream, WICBitmapEncoderNoCache)
                .map_err(|e| e.to_string())?;
            let mut frame: Option<IWICBitmapFrameEncode> = None;
            let mut props: Option<IPropertyBag2> = None;
            encoder
                .CreateNewFrame(&mut frame, &mut props)
                .map_err(|e| e.to_string())?;
            let frame = frame.ok_or_else(|| "Không tạo được frame ảnh".to_string())?;
            frame.Initialize(props.as_ref()).map_err(|e| e.to_string())?;
            frame.SetSize(w, h).map_err(|e| e.to_string())?;
            let mut pf = if jpeg {
                GUID_WICPixelFormat24bppBGR
            } else {
                GUID_WICPixelFormat32bppBGRA
            };
            frame.SetPixelFormat(&mut pf).map_err(|e| e.to_string())?;
            frame
                .WriteSource(&bitmap, std::ptr::null())
                .map_err(|e| e.to_string())?;
            frame.Commit().map_err(|e| e.to_string())?;
            encoder.Commit().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn convert_file(src: &str, dst: &Path, scale: f32) -> Result<(), String> {
        unsafe {
            let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let r = (|| {
                let factory: IWICImagingFactory =
                    CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                        .map_err(|e| e.to_string())?;
                let (w, h, px) = read_scaled(&factory, src, scale)
                    .ok_or_else(|| "Không đọc được tệp ảnh".to_string())?;
                write_image(&factory, dst, w, h, &px)
            })();
            if r.is_err() {
                let _ = std::fs::remove_file(dst);
            }
            if com {
                CoUninitialize();
            }
            r
        }
    }

    fn tar_exe() -> Option<PathBuf> {
        let root = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Windows"));
        let p = root.join("System32").join("tar.exe");
        p.exists().then_some(p)
    }

    fn zip_files(paths: &[String], dst: &Path) -> Result<(), String> {
        let tar = tar_exe().ok_or_else(|| "Không tìm thấy tar.exe hệ thống".to_string())?;
        let mut cmd = std::process::Command::new(tar);
        cmd.arg("-a").arg("-c").arg("-f").arg(dst);
        for p in paths {
            let path = Path::new(p);
            let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
                continue;
            };
            cmd.arg("-C").arg(dir).arg(Path::new(".").join(name));
        }
        let out = cmd
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() && dst.exists() {
            Ok(())
        } else {
            let _ = std::fs::remove_file(dst);
            let msg = String::from_utf8_lossy(&out.stderr)
                .trim()
                .chars()
                .take(200)
                .collect::<String>();
            Err(if msg.is_empty() {
                "Nén ZIP thất bại".to_string()
            } else {
                msg
            })
        }
    }

    pub fn run_action(op_str: &str, paths: &[String]) -> Result<Vec<DroppedFileItem>, String> {
        let op = Op::parse(op_str).ok_or_else(|| "Thao tác không hợp lệ".to_string())?;
        let valid_paths: Vec<String> = paths
            .iter()
            .filter(|p| Path::new(p).exists())
            .cloned()
            .collect();
        if valid_paths.is_empty() {
            return Err("Không tìm thấy tệp hợp lệ trên ổ đĩa.".into());
        }
        let exists = |p: &Path| p.exists();
        let mut out_paths: Vec<PathBuf> = Vec::new();
        match op {
            Op::Zip => {
                let dst = zip_target(&valid_paths, "Archive", &exists)
                    .ok_or_else(|| "Không tạo được đường dẫn ZIP".to_string())?;
                zip_files(&valid_paths, &dst)?;
                out_paths.push(dst);
            }
            _ => {
                let mut last_err = String::new();
                for p in valid_paths.iter().filter(|p| is_image(p)) {
                    let dst = output_for(p, op, "nhỏ", &exists);
                    let scale = if op == Op::Half { 0.5 } else { 1.0 };
                    match convert_file(p, &dst, scale) {
                        Ok(()) => out_paths.push(dst),
                        Err(e) => last_err = e,
                    }
                }
                if out_paths.is_empty() {
                    return Err(if last_err.is_empty() {
                        "Không có tệp ảnh hợp lệ trong khay để xử lý.".into()
                    } else {
                        last_err
                    });
                }
            }
        }
        Ok(out_paths
            .into_iter()
            .map(|p| {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let sz = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                DroppedFileItem {
                    name,
                    path: p.to_string_lossy().to_string(),
                    size: format_file_size(sz),
                }
            })
            .collect())
    }
}

#[tauri::command]
async fn quick_file_action(
    window: tauri::Window,
    op: String,
    paths: Vec<String>,
) -> Result<Vec<DroppedFileItem>, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    let safe_paths: Vec<String> = paths
        .into_iter()
        .filter(|p| is_authorized_user_path(Path::new(p)))
        .collect();
    if safe_paths.is_empty() {
        return Err("Không có tệp hợp lệ đã kéo thả vào khay để xử lý.".into());
    }
    let out = tauri::async_runtime::spawn_blocking(move || island_quick::run_action(&op, &safe_paths))
        .await
        .map_err(|e| format!("Lỗi tác vụ: {e}"))??;
    for item in &out {
        register_authorized_user_path(Path::new(&item.path));
    }
    Ok(out)
}

#[tauri::command]
fn set_quick_look_enabled(window: tauri::Window, enable: bool) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    Ok(island_preview::set_quick_look_enabled(enable))
}

#[tauri::command]
fn get_quick_look_status(window: tauri::Window) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    Ok(island_preview::is_quick_look_enabled())
}

#[tauri::command]
fn quick_look_preview_path(window: tauri::Window, path: String) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    let p = Path::new(&path);
    if !is_authorized_user_path(p) {
        return Err("Tệp không nằm trong danh sách được phép xem nhanh.".into());
    }
    island_preview::preview_path_now(path)
}

#[tauri::command]
fn inspect_convert_targets(
    window: tauri::Window,
    paths: Vec<String>,
) -> Result<island_tools::ConvertPlan, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    let safe_paths: Vec<String> = paths
        .into_iter()
        .filter(|p| is_authorized_user_path(Path::new(p)))
        .collect();
    Ok(island_tools::inspect_convertible_files(&safe_paths))
}

#[tauri::command]
async fn convert_shelf_files(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    paths: Vec<String>,
    target: String,
) -> Result<island_tools::ConvertOutcomeDto, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    let safe_paths: Vec<String> = paths
        .into_iter()
        .filter(|p| is_authorized_user_path(Path::new(p)))
        .collect();
    if safe_paths.is_empty() {
        return Err("Không có tệp hợp lệ đã kéo thả vào khay để chuyển đổi.".into());
    }
    let app_clone = app_handle.clone();
    let out = tauri::async_runtime::spawn_blocking(move || {
        island_tools::convert_files(&safe_paths, &target, move |prog| {
            emit_to_allowed_windows(
                &app_clone,
                &["main", "notch_*"],
                "island-convert-progress",
                prog,
            );
        })
    })
    .await
    .map_err(|e| format!("Lỗi tác vụ chuyển đổi: {e}"))??;
    for item in &out.made {
        let p = Path::new(&item.path);
        register_authorized_user_path(p);
        if p.is_dir()
            && let Ok(entries) = std::fs::read_dir(p)
        {
            for e in entries.flatten() {
                register_authorized_user_path(&e.path());
            }
        }
    }
    Ok(out)
}

#[tauri::command]
fn cancel_file_convert(window: tauri::Window) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    island_tools::cancel_active_convert();
    Ok(())
}

#[tauri::command]
async fn start_native_drag_out(
    window: tauri::Window,
    kind: String,
    paths: Option<Vec<String>>,
    text: Option<String>,
    clip_image_id: Option<String>,
    drag_mode: Option<String>,
) -> Result<island_tools::DragOutcome, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    let payload = match kind.trim().to_ascii_lowercase().as_str() {
        "files" => {
            let safe_paths: Vec<String> = paths
                .unwrap_or_default()
                .into_iter()
                .filter(|p| is_authorized_user_path(Path::new(p)) && Path::new(p).exists())
                .collect();
            if safe_paths.is_empty() {
                return Err("Không có tệp hợp lệ để kéo thả ra ngoài.".into());
            }
            let move_mode = drag_mode
                .as_deref()
                .is_some_and(|m| m.eq_ignore_ascii_case("move"));
            island_tools::DragPayloadKind::Files {
                paths: safe_paths,
                move_mode,
            }
        }
        "text" => {
            let raw = text.unwrap_or_default();
            if raw.trim().is_empty() {
                return Err("Không có nội dung văn bản để kéo.".into());
            }
            island_tools::DragPayloadKind::Text(raw)
        }
        "clip_image" => {
            let id = clip_image_id.unwrap_or_default();
            let dib = island_search::export_clip_image_dib(&id)?;
            island_tools::DragPayloadKind::ClipImage { id, dib }
        }
        _ => return Err("Loại kéo thả không được hỗ trợ.".into()),
    };
    tauri::async_runtime::spawn_blocking(move || island_tools::start_native_drag_out(payload))
        .await
        .map_err(|e| format!("Lỗi tác vụ kéo thả: {e}"))?
}

#[tauri::command]
async fn capture_internal_screenshot(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    mode: String,
) -> Result<bool, String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "quick_panel", "quick_search"],
    )?;
    let base_dir = data_base_dir();
    let item_opt = tauri::async_runtime::spawn_blocking(move || {
        island_tools::capture_screenshot(&base_dir, &mode)
    })
    .await
    .map_err(|e| format!("Lỗi chụp màn hình: {e}"))??;
    if let Some(item) = item_opt {
        register_authorized_user_path(Path::new(&item.path));
        emit_to_allowed_windows(
            &app_handle,
            &["main", "notch_*"],
            "island-screenshot-taken",
            item,
        );
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
async fn list_recent_screenshots(
    window: tauri::Window,
) -> Result<Vec<island_tools::ScreenshotItem>, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    let base_dir = data_base_dir();
    let items = tauri::async_runtime::spawn_blocking(move || {
        island_tools::list_recent_screenshots(&base_dir, 6)
    })
    .await
    .map_err(|e| format!("Lỗi đọc danh sách ảnh chụp: {e}"))?;
    for it in &items {
        register_authorized_user_path(Path::new(&it.path));
    }
    Ok(items)
}

#[tauri::command]
fn open_screenshots_folder(window: tauri::Window) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    let dir = island_tools::screenshots_dir(&data_base_dir());
    let _ = std::fs::create_dir_all(&dir);
    register_authorized_user_path(&dir);
    let _ = std::process::Command::new(windows_binary("explorer.exe"))
        .arg(&dir)
        .spawn()
        .map_err(|e| format!("Không thể mở thư mục ảnh chụp: {e}"))?;
    Ok(())
}

mod island_colorpick {
    use serde::Serialize;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use windows::core::w;
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_ESCAPE};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos,
        GetMessageW, GetSystemMetrics, LoadCursorW, PostQuitMessage, RegisterClassW, SetCursor,
        SetForegroundWindow, SetLayeredWindowAttributes, SetTimer, ShowWindow, TranslateMessage,
        IDC_CROSS, LWA_ALPHA, MSG, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN, SW_HIDE, SW_SHOW, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN,
        WM_RBUTTONDOWN, WM_SETCURSOR, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST, WS_POPUP,
    };

    static ACTIVE: AtomicBool = AtomicBool::new(false);
    static PICKED: AtomicU32 = AtomicU32::new(u32::MAX);
    const T_TIMEOUT: usize = 1;

    #[derive(Clone, Serialize)]
    struct ColorPickedEvent {
        hex: String,
        r: u8,
        g: u8,
        b: u8,
    }

    pub fn format_hex(rgb: [u8; 3]) -> String {
        format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
    }

    fn sample(pt: POINT) -> Option<[u8; 3]> {
        unsafe {
            let dc = GetDC(None);
            if dc.is_invalid() {
                return None;
            }
            let c: COLORREF = GetPixel(dc, pt.x, pt.y);
            ReleaseDC(None, dc);
            (c.0 != 0xFFFF_FFFF)
                .then(|| [(c.0 & 0xFF) as u8, ((c.0 >> 8) & 0xFF) as u8, ((c.0 >> 16) & 0xFF) as u8])
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wp: WPARAM,
        lp: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_SETCURSOR => {
                if let Ok(c) = unsafe { LoadCursorW(None, IDC_CROSS) } {
                    unsafe {
                        SetCursor(Some(c));
                    }
                }
                LRESULT(1)
            }
            WM_LBUTTONDOWN => {
                let mut pt = POINT::default();
                unsafe {
                    let _ = GetCursorPos(&mut pt);
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                std::thread::sleep(std::time::Duration::from_millis(55));
                if let Some(rgb) = sample(pt) {
                    PICKED.store(
                        ((rgb[0] as u32) << 16) | ((rgb[1] as u32) << 8) | rgb[2] as u32,
                        Ordering::Relaxed,
                    );
                }
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_RBUTTONDOWN => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_KEYDOWN if wp.0 as u16 == VK_ESCAPE.0 => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_TIMER if wp.0 == T_TIMEOUT => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                unsafe {
                    PostQuitMessage(0);
                }
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
        }
    }

    pub fn start(app_handle: tauri::AppHandle) -> bool {
        if ACTIVE.swap(true, Ordering::AcqRel) {
            return false;
        }
        PICKED.store(u32::MAX, Ordering::Relaxed);
        std::thread::spawn(move || {
            unsafe {
                let _ = (|| -> windows::core::Result<()> {
                    let hi = GetModuleHandleW(None)?.into();
                    let class = w!("IslandColorPickOverlay");
                    RegisterClassW(&WNDCLASSW {
                        lpfnWndProc: Some(wnd_proc),
                        hInstance: hi,
                        lpszClassName: class,
                        ..Default::default()
                    });
                    let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
                    let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
                    let cw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
                    let ch = GetSystemMetrics(SM_CYVIRTUALSCREEN);
                    let hwnd = CreateWindowExW(
                        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
                        class,
                        w!("island-colorpick"),
                        WS_POPUP,
                        x,
                        y,
                        cw,
                        ch,
                        None,
                        None,
                        Some(hi),
                        None,
                    )?;
                    SetLayeredWindowAttributes(hwnd, COLORREF(0), 1, LWA_ALPHA)?;
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    let _ = SetForegroundWindow(hwnd);
                    let _ = SetFocus(Some(hwnd));
                    SetTimer(Some(hwnd), T_TIMEOUT, 20_000, None);
                    let mut msg = MSG::default();
                    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    Ok(())
                })();
            }
            let v = PICKED.load(Ordering::Relaxed);
            ACTIVE.store(false, Ordering::Release);
            if v != u32::MAX {
                let rgb = [(v >> 16) as u8, (v >> 8) as u8, v as u8];
                super::emit_to_allowed_windows(
                    &app_handle,
                    &["main", "notch_*"],
                    "island-color-picked",
                    ColorPickedEvent {
                        hex: format_hex(rgb),
                        r: rgb[0],
                        g: rgb[1],
                        b: rgb[2],
                    },
                );
            }
        });
        true
    }
}

#[tauri::command]
fn pick_screen_color(window: tauri::Window, app_handle: tauri::AppHandle) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*"])?;
    Ok(island_colorpick::start(app_handle))
}

mod island_privacy {
    use std::time::{Duration, Instant};
    use winreg::enums::HKEY_CURRENT_USER as WINREG_HKCU;
    use winreg::RegKey;
    use windows::core::w;
    use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_NOTIFY,
        REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, REG_NOTIFY_THREAD_AGNOSTIC,
    };
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

    const BASE: &str =
        "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore";

    pub fn display_name(key: &str, packaged: bool) -> String {
        if packaged {
            let family = key.split('_').next().unwrap_or(key);
            return family.rsplit('.').next().unwrap_or(family).to_string();
        }
        let file = key.rsplit(['#', '\\', '/']).next().unwrap_or(key);
        file.rsplit_once('.')
            .map(|(s, _)| s)
            .unwrap_or(file)
            .to_string()
    }

    fn key_in_use(k: &RegKey) -> bool {
        let start: u64 = k.get_value("LastUsedTimeStart").unwrap_or(0);
        if start == 0 {
            return false;
        }
        let stop: Result<u64, _> = k.get_value("LastUsedTimeStop");
        matches!(stop, Ok(0))
    }

    pub fn poll_active() -> (bool, bool, String) {
        let hkcu = RegKey::predef(WINREG_HKCU);
        let mut cam_active = false;
        let mut mic_active = false;
        let mut apps: Vec<String> = Vec::new();

        for (cap, is_cam) in [("webcam", true), ("microphone", false)] {
            let path = format!("{BASE}\\{cap}");
            let Ok(root) = hkcu.open_subkey(&path) else {
                continue;
            };
            for sub_name in root.enum_keys().flatten() {
                if sub_name == "NonPackaged" {
                    let Ok(np) = root.open_subkey("NonPackaged") else {
                        continue;
                    };
                    for app_key_name in np.enum_keys().flatten() {
                        if let Ok(sub) = np.open_subkey(&app_key_name) {
                            if key_in_use(&sub) {
                                if is_cam {
                                    cam_active = true;
                                } else {
                                    mic_active = true;
                                }
                                let nm = display_name(&app_key_name, false);
                                if !nm.is_empty() && !apps.iter().any(|x| x.eq_ignore_ascii_case(&nm))
                                {
                                    apps.push(nm);
                                }
                            }
                        }
                    }
                } else if let Ok(sub) = root.open_subkey(&sub_name) {
                    if key_in_use(&sub) {
                        if is_cam {
                            cam_active = true;
                        } else {
                            mic_active = true;
                        }
                        let nm = display_name(&sub_name, true);
                        if !nm.is_empty() && !apps.iter().any(|x| x.eq_ignore_ascii_case(&nm)) {
                            apps.push(nm);
                        }
                    }
                }
            }
        }
        (cam_active, mic_active, apps.join(", "))
    }

    pub struct PrivacyWatcher {
        cam_key: Option<HKEY>,
        mic_key: Option<HKEY>,
        cam_ev: Option<HANDLE>,
        mic_ev: Option<HANDLE>,
        last_poll: Instant,
        cached: (bool, bool, String),
    }

    impl Drop for PrivacyWatcher {
        fn drop(&mut self) {
            unsafe {
                if let Some(k) = self.cam_key.take() {
                    let _ = RegCloseKey(k);
                }
                if let Some(k) = self.mic_key.take() {
                    let _ = RegCloseKey(k);
                }
                if let Some(e) = self.cam_ev.take() {
                    let _ = CloseHandle(e);
                }
                if let Some(e) = self.mic_ev.take() {
                    let _ = CloseHandle(e);
                }
            }
        }
    }

    impl PrivacyWatcher {
        fn open_watch(
            subpath: windows::core::PCWSTR,
        ) -> (Option<HKEY>, Option<HANDLE>) {
            let mut key = HKEY::default();
            let err = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subpath, Some(0), KEY_NOTIFY, &mut key) };
            if err != ERROR_SUCCESS || key.is_invalid() {
                return (None, None);
            }
            let Ok(ev) = (unsafe { CreateEventW(None, false, false, None) }) else {
                unsafe {
                    let _ = RegCloseKey(key);
                }
                return (None, None);
            };
            Self::rearm(Some(key), Some(ev));
            (Some(key), Some(ev))
        }

        fn rearm(key: Option<HKEY>, ev: Option<HANDLE>) {
            if let (Some(k), Some(e)) = (key, ev) {
                let _ = unsafe {
                    RegNotifyChangeKeyValue(
                        k,
                        true,
                        REG_NOTIFY_CHANGE_NAME
                            | REG_NOTIFY_CHANGE_LAST_SET
                            | REG_NOTIFY_THREAD_AGNOSTIC,
                        Some(e),
                        true,
                    )
                };
            }
        }

        pub fn new() -> Self {
            let (cam_key, cam_ev) = Self::open_watch(w!(
                "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\webcam"
            ));
            let (mic_key, mic_ev) = Self::open_watch(w!(
                "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone"
            ));
            let cached = poll_active();
            Self {
                cam_key,
                mic_key,
                cam_ev,
                mic_ev,
                last_poll: Instant::now(),
                cached,
            }
        }

        pub fn poll_if_needed(&mut self, force: bool) -> (bool, bool, String) {
            let mut dirty = force;
            if let Some(ev) = self.cam_ev {
                if unsafe { WaitForSingleObject(ev, 0) } == WAIT_OBJECT_0 {
                    Self::rearm(self.cam_key, self.cam_ev);
                    dirty = true;
                }
            }
            if let Some(ev) = self.mic_ev {
                if unsafe { WaitForSingleObject(ev, 0) } == WAIT_OBJECT_0 {
                    Self::rearm(self.mic_key, self.mic_ev);
                    dirty = true;
                }
            }
            if dirty || self.last_poll.elapsed() >= Duration::from_secs(15) {
                self.cached = poll_active();
                self.last_poll = Instant::now();
            }
            self.cached.clone()
        }
    }
}

mod island_dlwatch {
    use super::format_file_size;
    use serde::Serialize;
    use std::collections::HashMap;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::WaitForSingleObject;
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    const FILE_NOTIFY_CHANGE_FILE_NAME: u32 = 0x0000_0001;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn FindFirstChangeNotificationW(
            lp_path_name: *const u16,
            b_watch_subtree: i32,
            dw_notify_filter: u32,
        ) -> *mut std::ffi::c_void;
        fn FindNextChangeNotification(h_change_handle: *mut std::ffi::c_void) -> i32;
        fn FindCloseChangeNotification(h_change_handle: *mut std::ffi::c_void) -> i32;
    }

    struct DirChangeGuard(*mut std::ffi::c_void);

    impl Drop for DirChangeGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = FindCloseChangeNotification(self.0);
                }
            }
        }
    }

    fn open_downloads_watch() -> Option<DirChangeGuard> {
        let dir = downloads_dir()?;
        let mut wide: Vec<u16> = dir.as_os_str().encode_wide().collect();
        wide.push(0);
        let h = unsafe {
            FindFirstChangeNotificationW(wide.as_ptr(), 0, FILE_NOTIFY_CHANGE_FILE_NAME)
        };
        let invalid = (-1isize) as *mut std::ffi::c_void;
        if h.is_null() || h == invalid {
            None
        } else {
            Some(DirChangeGuard(h))
        }
    }

    const PARTIAL: [&str; 4] = [".crdownload", ".part", ".partial", ".download"];
    const STALL: Duration = Duration::from_secs(12);
    const STEAM_RUNNING: u64 = 256 | 1024 | 1_048_576;
    const STEAM_PAUSED: u64 = 512;

    #[derive(Clone, Debug, Serialize, PartialEq)]
    pub struct DownloadEventPayload {
        pub active: bool,
        pub source: String,
        pub name: String,
        pub percent: Option<f32>,
        pub size_str: String,
        pub finished: bool,
        pub path: String,
    }

    pub fn vdf_value<'a>(text: &'a str, key: &'a str) -> Option<&'a str> {
        vdf_values(text, key).next()
    }

    pub fn vdf_values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        text.lines().filter_map(move |line| {
            let mut parts = line.split('"').skip(1).step_by(2);
            let k = parts.next()?;
            if !k.eq_ignore_ascii_case(key) {
                return None;
            }
            parts.next()
        })
    }

    pub fn steam_libraries(vdf: &str) -> Vec<String> {
        vdf_values(vdf, "path")
            .map(|p| p.replace("\\\\", "\\"))
            .collect()
    }

    pub fn steam_progress(acf: &str) -> Option<(String, u64, u64)> {
        let flags: u64 = vdf_value(acf, "StateFlags")?.parse().ok()?;
        if flags & STEAM_RUNNING == 0 || flags & STEAM_PAUSED != 0 {
            return None;
        }
        let total: u64 = vdf_value(acf, "BytesToDownload")?.parse().ok()?;
        let done: u64 = vdf_value(acf, "BytesDownloaded")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        if total == 0 || done >= total {
            return None;
        }
        Some((
            vdf_value(acf, "name").unwrap_or("Steam").to_string(),
            done,
            total,
        ))
    }

    fn steam_manifests() -> Vec<PathBuf> {
        let root_opt = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey("Software\\Valve\\Steam")
            .ok()
            .and_then(|k| k.get_value::<String, _>("SteamPath").ok())
            .map(|p| p.replace('/', "\\"))
            .or_else(|| {
                let def = "C:\\Program Files (x86)\\Steam";
                Path::new(def).is_dir().then(|| def.to_string())
            });
        let Some(root) = root_opt else {
            return Vec::new();
        };
        let mut libs = vec![root.clone()];
        if let Ok(vdf) =
            std::fs::read_to_string(Path::new(&root).join("steamapps").join("libraryfolders.vdf"))
        {
            for l in steam_libraries(&vdf) {
                if !libs.iter().any(|x| x.eq_ignore_ascii_case(&l)) {
                    libs.push(l);
                }
            }
        }
        let mut manifests = Vec::new();
        for l in libs {
            if let Ok(rd) = std::fs::read_dir(Path::new(&l).join("steamapps")) {
                for e in rd.flatten() {
                    let n = e.file_name().to_string_lossy().to_lowercase();
                    if n.starts_with("appmanifest_") && n.ends_with(".acf") {
                        manifests.push(e.path());
                    }
                }
            }
        }
        manifests
    }

    fn downloads_dir() -> Option<PathBuf> {
        let p = PathBuf::from(std::env::var_os("USERPROFILE")?).join("Downloads");
        p.is_dir().then_some(p)
    }

    fn partial_suffix(name: &str) -> Option<&'static str> {
        let l = name.to_lowercase();
        PARTIAL.iter().copied().find(|s| l.ends_with(s))
    }

    struct PartState {
        size: u64,
        changed: Instant,
    }

    mod store {
        use std::ffi::c_void;
        use windows::core::{GUID, HRESULT, HSTRING, IUnknown, Interface};
        use windows::Win32::System::WinRT::RoActivateInstance;

        const IID_MANAGER: GUID = GUID::from_u128(0x9353e170_8441_4b45_bd72_7c2fa925beee);

        pub struct Item {
            pub key: String,
            pub state: i32,
            pub percent: f64,
            pub bytes: u64,
        }

        unsafe fn slot<F: Copy>(p: *mut c_void, i: usize) -> F {
            let vt = unsafe { *(p as *const *const *const c_void) };
            unsafe { std::mem::transmute_copy(&*vt.add(i)) }
        }

        type GetPtr = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;
        type GetAt = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> HRESULT;
        type GetU32 = unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT;
        type GetI32 = unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT;
        type GetU64 = unsafe extern "system" fn(*mut c_void, *mut u64) -> HRESULT;
        type GetF64 = unsafe extern "system" fn(*mut c_void, *mut f64) -> HRESULT;
        type GetStr = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT;

        fn own(p: *mut c_void) -> Option<IUnknown> {
            (!p.is_null()).then(|| unsafe { IUnknown::from_raw(p) })
        }

        pub struct Manager(IUnknown);

        impl Manager {
            pub fn new() -> Option<Self> {
                let insp = unsafe {
                    RoActivateInstance(&HSTRING::from(
                        "Windows.ApplicationModel.Store.Preview.InstallControl.AppInstallManager",
                    ))
                }
                .ok()?;
                let mut p: *mut c_void = std::ptr::null_mut();
                unsafe { insp.query(&IID_MANAGER, &mut p) }.ok().ok()?;
                own(p).map(Self)
            }

            pub fn items(&self) -> Vec<Item> {
                let mut out = Vec::new();
                unsafe {
                    let m = self.0.as_raw();
                    let mut v: *mut c_void = std::ptr::null_mut();
                    if slot::<GetPtr>(m, 6)(m, &mut v).is_err() {
                        return out;
                    }
                    let Some(view) = own(v) else { return out };
                    let vp = view.as_raw();
                    let mut n = 0u32;
                    if slot::<GetU32>(vp, 7)(vp, &mut n).is_err() {
                        return out;
                    }
                    for i in 0..n.min(32) {
                        let mut ip: *mut c_void = std::ptr::null_mut();
                        if slot::<GetAt>(vp, 6)(vp, i, &mut ip).is_err() {
                            continue;
                        }
                        let Some(item) = own(ip) else { continue };
                        let it = item.as_raw();
                        let mut hs: *mut c_void = std::ptr::null_mut();
                        let key = if slot::<GetStr>(it, 6)(it, &mut hs).is_ok() && !hs.is_null() {
                            let h: HSTRING = std::mem::transmute(hs);
                            h.to_string()
                        } else {
                            format!("Microsoft Store #{i}")
                        };
                        let mut sp: *mut c_void = std::ptr::null_mut();
                        if slot::<GetPtr>(it, 10)(it, &mut sp).is_err() {
                            continue;
                        }
                        let Some(status) = own(sp) else { continue };
                        let s = status.as_raw();
                        let (mut state, mut bytes, mut pct) = (0i32, 0u64, 0f64);
                        let _ = slot::<GetI32>(s, 6)(s, &mut state);
                        let _ = slot::<GetU64>(s, 8)(s, &mut bytes);
                        let _ = slot::<GetF64>(s, 9)(s, &mut pct);
                        out.push(Item {
                            key,
                            state,
                            percent: pct,
                            bytes,
                        });
                    }
                }
                out
            }
        }

        pub fn is_active(state: i32) -> bool {
            (0..=5).contains(&state)
        }
        pub const COMPLETED: i32 = 6;
    }

    pub fn spawn(app: tauri::AppHandle) {
        std::thread::spawn(move || {
            let _com = unsafe {
                windows::Win32::System::Com::CoInitializeEx(
                    None,
                    windows::Win32::System::Com::COINIT_MULTITHREADED,
                )
                .is_ok()
            };
            let store_mgr = store::Manager::new();
            let mut dir_guard = open_downloads_watch();
            let mut manifests: Vec<PathBuf> = Vec::new();
            let mut steam_checked: Option<Instant> = None;
            let mut parts: HashMap<PathBuf, PartState> = HashMap::new();
            let mut prev_active: HashMap<String, DownloadEventPayload> = HashMap::new();
            let mut last_emitted: Option<DownloadEventPayload> = None;
            let mut first_scan = true;
            let mut last_scan = Instant::now();

            loop {
                if super::APP_EXITING.load(Ordering::Acquire) {
                    break;
                }
                if super::FULLSCREEN_HIDDEN.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(1000));
                    continue;
                }

                let has_active = !prev_active.is_empty() || !parts.is_empty();
                let mut downloads_dirty = first_scan;
                if first_scan {
                    first_scan = false;
                } else if has_active {
                    downloads_dirty = true;
                    if let Some(ref g) = dir_guard {
                        let wr = unsafe { WaitForSingleObject(HANDLE(g.0), 1500) };
                        if wr == WAIT_OBJECT_0 {
                            if unsafe { FindNextChangeNotification(g.0) } == 0 {
                                dir_guard = None;
                            }
                            let since = last_scan.elapsed();
                            if since < Duration::from_millis(250) {
                                std::thread::sleep(Duration::from_millis(250) - since);
                            }
                        }
                    } else {
                        std::thread::sleep(Duration::from_millis(1500));
                    }
                } else if let Some(ref g) = dir_guard {
                    let wr = unsafe { WaitForSingleObject(HANDLE(g.0), 15_000) };
                    if wr == WAIT_OBJECT_0 {
                        if unsafe { FindNextChangeNotification(g.0) } == 0 {
                            dir_guard = None;
                        }
                        downloads_dirty = true;
                    }
                } else {
                    std::thread::sleep(Duration::from_millis(15_000));
                    downloads_dirty = true;
                }

                if super::FULLSCREEN_HIDDEN.load(Ordering::Relaxed) {
                    continue;
                }
                last_scan = Instant::now();
                if dir_guard.is_none() {
                    dir_guard = open_downloads_watch();
                }

                if steam_checked.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
                    manifests = steam_manifests();
                    steam_checked = Some(Instant::now());
                }

                let mut active: Vec<(String, DownloadEventPayload, u64)> = Vec::new();
                let mut finished: Option<DownloadEventPayload> = None;

                if let Some(mgr) = &store_mgr {
                    for it in mgr.items() {
                        let k = format!("store:{}", it.key);
                        if store::is_active(it.state) {
                            let pct = (it.percent.clamp(0.0, 100.0)) as f32;
                            let payload = DownloadEventPayload {
                                active: true,
                                source: "store".to_string(),
                                name: it.key.clone(),
                                percent: Some((pct * 10.0).round() / 10.0),
                                size_str: format_file_size(it.bytes),
                                finished: false,
                                path: "ms-windows-store:".to_string(),
                            };
                            active.push((k, payload, it.bytes));
                        } else if it.state == store::COMPLETED {
                            if let Some(prev) = prev_active.get(&k) {
                                finished = Some(DownloadEventPayload {
                                    active: false,
                                    percent: Some(100.0),
                                    finished: true,
                                    ..prev.clone()
                                });
                            }
                        }
                    }
                }

                for m in &manifests {
                    let Ok(acf) = std::fs::read_to_string(m) else {
                        continue;
                    };
                    if let Some((name, done, total)) = steam_progress(&acf) {
                        let pct = ((done as f64 / total as f64) * 100.0)
                            .clamp(0.0, 100.0) as f32;
                        let payload = DownloadEventPayload {
                            active: true,
                            source: "steam".to_string(),
                            name,
                            percent: Some((pct * 10.0).round() / 10.0),
                            size_str: format_file_size(done),
                            finished: false,
                            path: m.to_string_lossy().to_string(),
                        };
                        active.push((format!("steam:{}", m.display()), payload, done));
                    }
                }

                if downloads_dirty || !parts.is_empty() {
                    let mut seen: Vec<PathBuf> = Vec::new();
                    if let Some(dir) = downloads_dir() {
                        if let Ok(rd) = std::fs::read_dir(&dir) {
                            for e in rd.flatten().take(4000) {
                                let name = e.file_name().to_string_lossy().to_string();
                                let Some(suffix) = partial_suffix(&name) else {
                                    continue;
                                };
                                let path = e.path();
                                let Ok(md) = std::fs::metadata(&path) else {
                                    continue;
                                };
                                let size = md.len();
                                let part = parts.entry(path.clone()).or_insert(PartState {
                                    size,
                                    changed: Instant::now(),
                                });
                                if part.size != size {
                                    part.size = size;
                                    part.changed = Instant::now();
                                }
                                seen.push(path.clone());
                                if part.changed.elapsed() < STALL {
                                    let shown = name[..name.len() - suffix.len()].to_string();
                                    let payload = DownloadEventPayload {
                                        active: true,
                                        source: "browser".to_string(),
                                        name: shown,
                                        percent: None,
                                        size_str: format_file_size(size),
                                        finished: false,
                                        path: path.to_string_lossy().to_string(),
                                    };
                                    active.push((format!("file:{}", path.display()), payload, size));
                                }
                            }
                        }
                    }

                    let gone: Vec<PathBuf> =
                        parts.keys().filter(|p| !seen.contains(p)).cloned().collect();
                    for p in gone {
                        let part = parts.remove(&p);
                        let key = format!("file:{}", p.display());
                        let s = p.to_string_lossy().to_string();
                        let final_path = partial_suffix(&s)
                            .map(|suf| PathBuf::from(&s[..s.len() - suf.len()]));
                        if let (Some(fp), Some(part)) = (final_path, part) {
                            if fp.exists() && prev_active.contains_key(&key) {
                                let sz = std::fs::metadata(&fp).map(|m| m.len()).unwrap_or(part.size);
                                finished = Some(DownloadEventPayload {
                                    active: false,
                                    source: "browser".to_string(),
                                    name: fp
                                        .file_name()
                                        .map(|n| n.to_string_lossy().to_string())
                                        .unwrap_or_default(),
                                    percent: Some(100.0),
                                    size_str: format_file_size(sz),
                                    finished: true,
                                    path: fp.to_string_lossy().to_string(),
                                });
                            }
                        }
                    }
                }

                for (k, d) in &prev_active {
                    if !k.starts_with("steam:") || active.iter().any(|(ak, _, _)| ak == k) {
                        continue;
                    }
                    let path = k.trim_start_matches("steam:");
                    let completed = std::fs::read_to_string(path).ok().is_some_and(|acf| {
                        vdf_value(&acf, "StateFlags")
                            .and_then(|f| f.parse::<u64>().ok())
                            .is_some_and(|f| f & 4 != 0)
                    });
                    if completed {
                        finished = Some(DownloadEventPayload {
                            active: false,
                            percent: Some(100.0),
                            finished: true,
                            ..d.clone()
                        });
                    }
                }

                prev_active = active
                    .iter()
                    .map(|(k, p, _)| (k.clone(), p.clone()))
                    .collect();

                if let Some(fin) = finished {
                    super::emit_to_allowed_windows(&app, &["main", "notch_*"], "island-download", &fin);
                    last_emitted = Some(DownloadEventPayload {
                        finished: false,
                        ..fin
                    });
                    continue;
                }

                let primary = active
                    .iter()
                    .max_by(|a, b| {
                        a.1.percent
                            .is_some()
                            .cmp(&b.1.percent.is_some())
                            .then(a.2.cmp(&b.2))
                    })
                    .map(|(_, p, _)| p.clone())
                    .unwrap_or_else(|| DownloadEventPayload {
                        active: false,
                        source: String::new(),
                        name: String::new(),
                        percent: None,
                        size_str: String::new(),
                        finished: false,
                        path: String::new(),
                    });

                let should_emit = match &last_emitted {
                    None => primary.active,
                    Some(prev) => prev != &primary,
                };
                if should_emit {
                    super::emit_to_allowed_windows(
                        &app,
                        &["main", "notch_*"],
                        "island-download",
                        &primary,
                    );
                    last_emitted = Some(primary);
                }
            }
            if _com {
                unsafe { windows::Win32::System::Com::CoUninitialize() };
            }
        });
    }
}

mod island_devices {
    use serde::Serialize;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use windows::core::{IInspectable, HSTRING};
    use windows::Devices::Bluetooth::{
        BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice,
    };
    use windows::Devices::Enumeration::{
        DeviceInformation, DeviceInformationUpdate, DeviceWatcher,
    };
    use windows::Foundation::TypedEventHandler;

    #[derive(Clone, Serialize)]
    struct DeviceEventPayload {
        name: String,
        connected: bool,
        kind: String,
    }

    pub struct Watchers {
        _list: Vec<DeviceWatcher>,
    }

    fn watch(
        selector: HSTRING,
        kind: &'static str,
        app: tauri::AppHandle,
    ) -> Option<DeviceWatcher> {
        let w = DeviceInformation::CreateWatcherAqsFilter(&selector).ok()?;
        let names: Arc<Mutex<HashMap<String, String>>> = Arc::new(Mutex::new(HashMap::new()));
        let ready = Arc::new(AtomicBool::new(false));
        {
            let (names, ready, app) = (names.clone(), ready.clone(), app.clone());
            w.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(
                move |_, info| {
                    if let Some(info) = info.as_ref() {
                        let id = info.Id().map(|h| h.to_string()).unwrap_or_default();
                        let name = info.Name().map(|h| h.to_string()).unwrap_or_default();
                        let trimmed = name.trim().to_string();
                        if trimmed.is_empty() {
                            return Ok(());
                        }
                        let fresh = names
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .insert(id, trimmed.clone())
                            .is_none();
                        if fresh && ready.load(Ordering::Relaxed) {
                            super::emit_to_allowed_windows(
                                &app,
                                &["main", "notch_*"],
                                "island-device-event",
                                DeviceEventPayload {
                                    name: trimmed,
                                    connected: true,
                                    kind: kind.to_string(),
                                },
                            );
                        }
                    }
                    Ok(())
                },
            ))
            .ok()?;
        }
        {
            let (names, ready, app) = (names.clone(), ready.clone(), app.clone());
            w.Removed(
                &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, upd| {
                    if let Some(u) = upd.as_ref() {
                        let id = u.Id().map(|h| h.to_string()).unwrap_or_default();
                        let gone = names.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
                        if let (Some(name), true) = (gone, ready.load(Ordering::Relaxed)) {
                            super::emit_to_allowed_windows(
                                &app,
                                &["main", "notch_*"],
                                "island-device-event",
                                DeviceEventPayload {
                                    name,
                                    connected: false,
                                    kind: kind.to_string(),
                                },
                            );
                        }
                    }
                    Ok(())
                }),
            )
            .ok()?;
        }
        {
            let ready = ready.clone();
            w.EnumerationCompleted(&TypedEventHandler::<DeviceWatcher, IInspectable>::new(
                move |_, _| {
                    ready.store(true, Ordering::Relaxed);
                    Ok(())
                },
            ))
            .ok()?;
        }
        w.Start().ok()?;
        Some(w)
    }

    pub fn spawn(app: tauri::AppHandle) {
        let mut list = Vec::new();
        if let Ok(sel) =
            BluetoothDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected)
        {
            if let Some(w) = watch(sel, "bluetooth", app.clone()) {
                list.push(w);
            }
        }
        if let Ok(sel) = BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(
            BluetoothConnectionStatus::Connected,
        ) {
            if let Some(w) = watch(sel, "bluetooth", app.clone()) {
                list.push(w);
            }
        }
        let usb_aqs = HSTRING::from(
            "System.Devices.InterfaceClassGuid:=\"{A5DCBF10-6530-11D2-901F-00C04FB951ED}\" AND System.Devices.InterfaceEnabled:=System.StructuredQueryType.Boolean#True",
        );
        if let Some(w) = watch(usb_aqs, "usb", app) {
            list.push(w);
        }
        if !list.is_empty() {
            Box::leak(Box::new(Watchers { _list: list }));
        }
    }
}

fn same_canonical_exe_path(candidate: &str, self_exe_canon: &Path) -> bool {
    let Ok(cand_canon) = std::fs::canonicalize(candidate) else {
        return false;
    };
    let a = cand_canon
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_ascii_lowercase();
    let b = self_exe_canon
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_ascii_lowercase();
    !a.is_empty() && a == b
}

/// Dọn sạch các tiến trình cũ cùng đường dẫn thực thi và cùng phiên Windows (tránh đóng nhầm bản chạy độc lập ở thư mục khác).
fn kill_previous_island_instances() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ProcessIdToSessionId(dwProcessId: u32, pSessionId: *mut u32) -> i32;
    }
    let Ok(cur_exe) = std::env::current_exe() else {
        return;
    };
    let Ok(self_exe_canon) = std::fs::canonicalize(&cur_exe) else {
        return;
    };

    unsafe {
        let my_pid = GetCurrentProcessId();
        let mut my_session: u32 = 0;
        let has_my_session = ProcessIdToSessionId(my_pid, &mut my_session) != 0;

        let snap = CreateToolhelp32Snapshot(0x00000002, 0);
        if snap.is_null() || snap as isize == -1 {
            return;
        }
        let mut all_procs: Vec<(u32, u32, String)> = Vec::with_capacity(128);
        let mut pe: ProcessEntry32W = std::mem::zeroed();
        pe.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
        if Process32FirstW(snap, &mut pe) != 0 {
            loop {
                let len = pe
                    .sz_exe_file
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(pe.sz_exe_file.len());
                let name = String::from_utf16_lossy(&pe.sz_exe_file[..len]).to_ascii_lowercase();
                all_procs.push((pe.th32_process_id, pe.th32_parent_process_id, name));
                if Process32NextW(snap, &mut pe) == 0 {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);

        let mut kill_pids: Vec<u32> = Vec::new();
        for &(pid, _ppid, ref name) in &all_procs {
            if pid != my_pid
                && (name == "island.exe" || name == "nimovay.exe")
            {
                if has_my_session {
                    let mut p_session: u32 = 0;
                    if ProcessIdToSessionId(pid, &mut p_session) == 0 || p_session != my_session {
                        continue;
                    }
                }
                if let Some(other_exe) = island_shell::exe_path_of_pid(pid) {
                    if same_canonical_exe_path(&other_exe, &self_exe_canon) {
                        kill_pids.push(pid);
                    }
                }
            }
        }
        if kill_pids.is_empty() {
            return;
        }
        let mut idx = 0;
        while idx < kill_pids.len() {
            let parent = kill_pids[idx];
            idx += 1;
            for &(pid, ppid, _) in &all_procs {
                if ppid == parent && pid != my_pid && !kill_pids.contains(&pid) {
                    kill_pids.push(pid);
                }
            }
        }
        // PROCESS_TERMINATE = 0x0001
        for &pid in kill_pids.iter().rev() {
            let h = OpenProcess(0x0001, 0, pid);
            if !h.is_null() {
                let _ = TerminateProcess(h, 0);
                let _ = CloseHandle(h);
            }
        }
        std::thread::sleep(Duration::from_millis(120));
    }
}

fn data_base_dir() -> PathBuf {
    app_file_path("settings.txt")
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn find_monitor_at_cursor(app: &tauri::AppHandle) -> Option<tauri::Monitor> {
    let main_win = app.get_webview_window("main")?;
    let monitors = main_win.available_monitors().ok()?;
    let mut pt = POINT::default();
    if unsafe { GetCursorPos(&mut pt) }.is_ok() {
        for m in &monitors {
            let p = m.position();
            let s = m.size();
            if pt.x >= p.x
                && pt.x < p.x + s.width as i32
                && pt.y >= p.y
                && pt.y < p.y + s.height as i32
            {
                return Some(m.clone());
            }
        }
    }
    main_win
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| monitors.into_iter().next())
}

fn monitor_work_bottom_inset(m: &tauri::Monitor) -> f64 {
    let p = m.position();
    let s = m.size();
    unsafe {
        let hmon = windows::Win32::Graphics::Gdi::MonitorFromPoint(
            windows::Win32::Foundation::POINT {
                x: p.x + (s.width as i32 / 2).max(1),
                y: p.y + (s.height as i32 / 2).max(1),
            },
            windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST,
        );
        let mut mi = windows::Win32::Graphics::Gdi::MONITORINFO {
            cbSize: std::mem::size_of::<windows::Win32::Graphics::Gdi::MONITORINFO>() as u32,
            ..Default::default()
        };
        if windows::Win32::Graphics::Gdi::GetMonitorInfoW(hmon, &mut mi).as_bool() {
            let work_inset = (mi.rcMonitor.bottom - mi.rcWork.bottom).max(0) as f64;
            if work_inset > 0.0 {
                return work_inset;
            }
        }
        let mut r = RECT::default();
        if let Ok(tb) = windows::Win32::UI::WindowsAndMessaging::FindWindowW(
            windows::core::w!("Shell_TrayWnd"),
            None,
        ) {
            if !tb.0.is_null()
                && windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(tb).as_bool()
                && GetWindowRect(tb, &mut r).is_ok()
            {
                let overlap_x = r.right > p.x && r.left < p.x + s.width as i32;
                if overlap_x && r.top >= p.y && r.bottom <= p.y + s.height as i32 + 4 && r.right > r.left {
                    return (r.bottom - r.top).max(0) as f64;
                }
            }
        }
    }
    0.0
}

fn is_widgets_window_label(label: &str) -> bool {
    label == "desktop_widgets" || label.starts_with("desktop_widgets_")
}

fn widget_topmost_flag(label: &str) -> std::sync::Arc<AtomicBool> {
    let initial = WIDGETS_TOPMOST_MAP
        .lock()
        .ok()
        .and_then(|g| g.as_ref().and_then(|m| m.get(label).copied()))
        .unwrap_or_else(|| WIDGETS_TOPMOST.load(Ordering::Relaxed));
    if let Ok(mut guard) = WIDGET_TOPMOST_FLAGS.lock() {
        let map = guard.get_or_insert_with(HashMap::new);
        return std::sync::Arc::clone(
            map.entry(label.to_string())
                .or_insert_with(|| std::sync::Arc::new(AtomicBool::new(initial))),
        );
    }
    std::sync::Arc::new(AtomicBool::new(initial))
}

fn set_widget_topmost_flag(label: &str, topmost: bool) -> bool {
    let prev = {
        if let Ok(mut g) = WIDGETS_TOPMOST_MAP.lock() {
            let map = g.get_or_insert_with(HashMap::new);
            map.insert(label.to_string(), topmost).unwrap_or(false)
        } else {
            false
        }
    };
    if label == "desktop_widgets" {
        WIDGETS_TOPMOST.store(topmost, Ordering::Relaxed);
    }
    let flag = widget_topmost_flag(label);
    flag.store(topmost, Ordering::Release);
    prev
}

fn widget_window_topmost(label: &str) -> bool {
    if let Ok(guard) = WIDGET_TOPMOST_FLAGS.lock() {
        if let Some(ref map) = *guard {
            if let Some(flag) = map.get(label) {
                return flag.load(Ordering::Acquire);
            }
        }
    }
    if let Ok(guard) = WIDGETS_TOPMOST_MAP.lock() {
        if let Some(ref map) = *guard {
            if let Some(&v) = map.get(label) {
                return v;
            }
        }
    }
    WIDGETS_TOPMOST.load(Ordering::Relaxed)
}

const WIDGET_ZORDER_SUBCLASS_ID: usize = 0x4953_575A;

fn resolve_widget_zorder_insert_after(topmost: bool, requested: isize) -> isize {
    if topmost {
        return requested;
    }
    let notopmost = windows::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST.0 as isize;
    if requested == notopmost {
        notopmost
    } else {
        windows::Win32::UI::WindowsAndMessaging::HWND_BOTTOM.0 as isize
    }
}

unsafe extern "system" fn widget_zorder_subclass_proc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
    uid: usize,
    ref_data: usize,
) -> windows::Win32::Foundation::LRESULT {
    unsafe {
        if msg == windows::Win32::UI::WindowsAndMessaging::WM_WINDOWPOSCHANGING && ref_data != 0 {
            let flag = &*(ref_data as *const std::sync::Arc<AtomicBool>);
            let wp = lparam.0 as *mut windows::Win32::UI::WindowsAndMessaging::WINDOWPOS;
            if !wp.is_null()
                && ((*wp).flags.0 & windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER.0) == 0
            {
                let next = resolve_widget_zorder_insert_after(
                    flag.load(Ordering::Acquire),
                    (*wp).hwndInsertAfter.0 as isize,
                );
                (*wp).hwndInsertAfter = windows::Win32::Foundation::HWND(next as *mut _);
            }
        } else if msg == windows::Win32::UI::WindowsAndMessaging::WM_NCDESTROY {
            let _ = windows::Win32::UI::Shell::RemoveWindowSubclass(
                hwnd,
                Some(widget_zorder_subclass_proc),
                uid,
            );
            if ref_data != 0 {
                drop(Box::from_raw(ref_data as *mut std::sync::Arc<AtomicBool>));
            }
        }
        windows::Win32::UI::Shell::DefSubclassProc(hwnd, msg, wparam, lparam)
    }
}

fn install_widget_zorder_guard(
    app: &tauri::AppHandle,
    win: &tauri::WebviewWindow,
    label: &str,
) {
    if !is_widgets_window_label(label) {
        return;
    }
    let Ok(hwnd) = win.hwnd() else {
        return;
    };
    let hwnd_raw = hwnd.0 as isize;
    if hwnd_raw == 0 {
        return;
    }
    let flag = widget_topmost_flag(label);
    let _ = app.run_on_main_thread(move || {
        let hwnd = windows::Win32::Foundation::HWND(hwnd_raw as *mut _);
        unsafe {
            if !windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(hwnd)).as_bool() {
                return;
            }
            let mut existing_ref: usize = 0;
            if windows::Win32::UI::Shell::GetWindowSubclass(
                hwnd,
                Some(widget_zorder_subclass_proc),
                WIDGET_ZORDER_SUBCLASS_ID,
                Some(&mut existing_ref),
            )
            .as_bool()
            {
                return;
            }
            let boxed = Box::new(flag);
            let ptr = Box::into_raw(boxed) as usize;
            let ok = windows::Win32::UI::Shell::SetWindowSubclass(
                hwnd,
                Some(widget_zorder_subclass_proc),
                WIDGET_ZORDER_SUBCLASS_ID,
                ptr,
            );
            if !ok.as_bool() {
                drop(Box::from_raw(ptr as *mut std::sync::Arc<AtomicBool>));
            }
        }
    });
}

fn pin_widget_window_zorder(win: &tauri::WebviewWindow, label: &str) {
    if !is_widgets_window_label(label) {
        return;
    }
    let topmost = widget_window_topmost(label);
    let _ = win.set_always_on_top(topmost);
    if let Ok(hwnd) = win.hwnd() {
        let swp_flags = windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
            | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE
            | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE;
        unsafe {
            if topmost {
                let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                    hwnd,
                    Some(windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    swp_flags,
                );
            } else {
                // Always clear WS_EX_TOPMOST with HWND_NOTOPMOST before sinking to HWND_BOTTOM.
                let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                    hwnd,
                    Some(windows::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST),
                    0,
                    0,
                    0,
                    0,
                    swp_flags,
                );
                let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                    hwnd,
                    Some(windows::Win32::UI::WindowsAndMessaging::HWND_BOTTOM),
                    0,
                    0,
                    0,
                    0,
                    swp_flags,
                );
            }
        }
    }
}

fn show_shell_window_safe(win: &tauri::WebviewWindow, label: &str) {
    if is_widgets_window_label(label) {
        if !win.is_visible().unwrap_or(false) {
            if !widget_window_topmost(label)
                && let Ok(hwnd) = win.hwnd()
            {
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                        hwnd,
                        windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE,
                    );
                }
            } else {
                let _ = win.show();
            }
        }
        pin_widget_window_zorder(win, label);
    } else {
        let _ = win.show();
    }
}

fn is_desktop_shell_class(cls: &str) -> bool {
    matches!(
        cls,
        "Progman" | "WorkerW" | "SHELLDLL_DefView" | "SysListView32"
    )
}

fn hwnd_class_name_string(hwnd: windows::Win32::Foundation::HWND) -> String {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

fn percent_encode_query_val(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~') {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}
fn widget_physical_bounds(x:i32,y:i32,width:u32,height:u32,scale:f64,inset:u32) -> (i32,i32,i32,i32) {
    let top_pad=(34.0*scale).round().max(0.0) as u32;
    (x,y.saturating_add(top_pad as i32),width.max(320) as i32,height.saturating_sub(inset.saturating_add(top_pad)).max(240) as i32)
}

fn repair_widget_window_geometry(app: &tauri::AppHandle, force: bool) {
    let _physical = PhysicalDpiScope::enter();
    let bindings = WIDGET_WINDOWS_BY_MON.lock().ok().and_then(|m|m.clone()).unwrap_or_default();
    if bindings.is_empty() { return; }
    for (monitor,viewport,_) in collect_all_monitors_with_viewports(app) {
        let mid=viewport.stable_id();
        let Some(label)=bindings.get(&mid) else {continue;};
        let Some(window)=app.get_webview_window(label) else {continue;};
        let pos=monitor.position();let size=monitor.size();
        let expected=widget_physical_bounds(pos.x,pos.y,size.width,size.height,monitor.scale_factor(),monitor_work_bottom_inset(&monitor) as u32);
        let actual=window.hwnd().ok().and_then(|hwnd|{let mut rect=RECT::default();unsafe{GetWindowRect(hwnd,&mut rect)}.ok().map(|_|(rect.left,rect.top,rect.right-rect.left,rect.bottom-rect.top))});
        if force || actual!=Some(expected) {
            position_shell_window(&window,label,&monitor);
            let _=app.emit_to(label,"island-widget-viewport-restored",serde_json::json!({"monitorId":mid}));
        }
    }
}

fn position_shell_window(win: &tauri::WebviewWindow, label: &str, m: &tauri::Monitor) {
    let _physical = PhysicalDpiScope::enter();
    let pos = m.position();
    let size = m.size();
    let scale = m.scale_factor();
    match label {
        "rail" => {
            let h_phys = (460.0 * scale).round() as i32;
            position_window_atomic_dpi(win, pos.x, pos.y, size.width as i32, h_phys, None);
        }
        "dock" => {
            let inset = monitor_work_bottom_inset(m);
            let h_phys = (230.0 * scale).round() as i32;
            let y = pos.y + size.height as i32 - inset as i32 - h_phys;
            position_window_atomic_dpi(win, pos.x, y, size.width as i32, h_phys, None);
        }
        lbl if is_widgets_window_label(lbl) => {
            let inset = monitor_work_bottom_inset(m) as u32;
            let (x, y, w, h) = widget_physical_bounds(pos.x, pos.y, size.width, size.height, scale, inset);
            let topmost = widget_window_topmost(lbl);
            let _ = win.set_always_on_top(topmost);
            if !topmost
                && let Ok(hwnd) = win.hwnd()
            {
                let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
                if (ex & windows::Win32::UI::WindowsAndMessaging::WS_EX_TOPMOST.0) != 0 {
                    unsafe {
                        let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                            hwnd,
                            Some(windows::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST),
                            0,
                            0,
                            0,
                            0,
                            windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
                                | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE
                                | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
                        );
                    }
                }
            }
            let z_order = if topmost {
                windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST
            } else {
                windows::Win32::UI::WindowsAndMessaging::HWND_BOTTOM
            };
            position_window_atomic_dpi(win, x, y, w, h, Some(z_order));
        }
        "scene_strip" => {
            let w_phys = (250.0 * scale).round() as i32;
            let h_phys = ((size.height as f64) * 0.72).round().max(300.0) as i32;
            let y = pos.y + ((size.height as i32 - h_phys) / 2);
            position_window_atomic_dpi(win, pos.x, y, w_phys, h_phys, None);
        }
        _ => {}
    }
}

fn attach_shell_destroy_cleanup(win: &tauri::WebviewWindow, label: &str) {
    let lbl = label.to_string();
    let hwnd_raw = win.hwnd().ok().map(|h| h.0 as isize).unwrap_or(0);
    win.on_window_event(move |evt| match evt {
        tauri::WindowEvent::Focused(true) => {
            if is_widgets_window_label(&lbl) && !widget_window_topmost(&lbl) && hwnd_raw != 0 {
                let hwnd = windows::Win32::Foundation::HWND(hwnd_raw as *mut _);
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                        hwnd,
                        Some(windows::Win32::UI::WindowsAndMessaging::HWND_BOTTOM),
                        0,
                        0,
                        0,
                        0,
                        windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
                            | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE
                            | windows::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
                    );
                }
            }
        }
        tauri::WindowEvent::ScaleFactorChanged { .. } if is_widgets_window_label(&lbl) => {
            TOPOLOGY_DIRTY.store(true, Ordering::Release);
        }
        tauri::WindowEvent::Destroyed => {
            clear_visualizer_demand_for_window(&lbl);
            if let Ok(mut g) = SHELL_RECTS.lock() {
                if let Some(map) = g.as_mut() {
                    if map.remove(&lbl).is_some() {
                        SHELL_RECTS_VER.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            if let Ok(mut g) = WIDGET_WINDOW_URLS.lock() {
                if let Some(map) = g.as_mut() {
                    map.remove(&lbl);
                }
            }
            if let Ok(mut g) = WIDGETS_TOPMOST_MAP.lock() {
                if let Some(map) = g.as_mut() {
                    map.remove(&lbl);
                }
            }
            if let Ok(mut g) = WIDGET_TOPMOST_FLAGS.lock() {
                if let Some(map) = g.as_mut() {
                    map.remove(&lbl);
                }
            }
            if let Ok(mut g) = WIDGET_WINDOWS_BY_MON.lock() {
                if let Some(map) = g.as_mut() {
                    map.retain(|_, v| v != &lbl);
                }
            }
        }
        _ => {}
    });
}

fn emit_initial_covered_to_widget_window(app: &tauri::AppHandle, label: &str) {
    if let Ok(cov) = LAST_COVERED_MONITORS.lock() {
        if !cov.is_empty() {
            let _ = app.emit_to(label, "island-covered-monitors", cov.clone());
        }
    }
}

fn ensure_shell_window_inner(
    app: &tauri::AppHandle,
    label: &str,
    url: &str,
    m: &tauri::Monitor,
    rebind_monitor_id: Option<&str>,
) {
    if let Some(w) = app.get_webview_window(label) {
        let prev_url = WIDGET_WINDOW_URLS
            .lock()
            .ok()
            .and_then(|g| g.as_ref().and_then(|map| map.get(label).cloned()));
        let url_changed = is_widgets_window_label(label)
            && prev_url.as_deref().map(|u| u != url).unwrap_or(false);
        if url_changed {
            if let Ok(mut g) = WIDGET_WINDOW_URLS.lock() {
                g.get_or_insert_with(HashMap::new)
                    .insert(label.to_string(), url.to_string());
            }
            if let Some(mid) = rebind_monitor_id {
                apply_island_icon(&w);
                position_shell_window(&w, label, m);
                enforce_window_click_through(&w, true);
                show_shell_window_safe(&w, label);
                let _ = app.emit_to(
                    label,
                    "island-widget-rebind-monitor",
                    serde_json::json!({ "monitorId": mid }),
                );
                emit_initial_covered_to_widget_window(app, label);
                return;
            }
            let _ = w.destroy();
        } else {
            apply_island_icon(&w);
            position_shell_window(&w, label, m);
            enforce_window_click_through(&w, true);
            show_shell_window_safe(&w, label);
            return;
        }
    }
    if let Ok(mut g) = WIDGET_WINDOW_URLS.lock() {
        g.get_or_insert_with(HashMap::new)
            .insert(label.to_string(), url.to_string());
    }
    let is_widgets = is_widgets_window_label(label);
    let always_top = !is_widgets;
    let builder = tauri::WebviewWindowBuilder::new(app, label, tauri::WebviewUrl::App(url.into()))
        .title(format!("Nimovay {label}"))
        .inner_size(800.0, 220.0)
        .decorations(false)
        .transparent(true)
        .always_on_top(always_top)
        .shadow(false)
        .skip_taskbar(true)
        .resizable(false);
    if let Ok(w) = builder.build() {
        apply_island_icon(&w);
        apply_webview_memory_level(&w, false);
        attach_shell_destroy_cleanup(&w, label);
        if is_widgets {
            install_widget_zorder_guard(app, &w, label);
        }
        position_shell_window(&w, label, m);
        enforce_window_click_through(&w, true);
        if is_widgets {
            pin_widget_window_zorder(&w, label);
            emit_initial_covered_to_widget_window(app, label);
        }
    }
}

fn ensure_shell_window(app: &tauri::AppHandle, label: &str, url: &str, m: &tauri::Monitor) {
    ensure_shell_window_inner(app, label, url, m, None);
}

fn destroy_shell_window(app: &tauri::AppHandle, label: &str) {
    clear_visualizer_demand_for_window(label);
    if let Ok(mut g) = SHELL_RECTS.lock() {
        if let Some(map) = g.as_mut() {
            if map.remove(label).is_some() {
                SHELL_RECTS_VER.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
    if let Ok(mut g) = WIDGET_WINDOW_URLS.lock() {
        if let Some(map) = g.as_mut() {
            map.remove(label);
        }
    }
    if let Ok(mut g) = WIDGETS_TOPMOST_MAP.lock() {
        if let Some(map) = g.as_mut() {
            map.remove(label);
        }
    }
    if let Ok(mut g) = WIDGET_TOPMOST_FLAGS.lock() {
        if let Some(map) = g.as_mut() {
            map.remove(label);
        }
    }
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.destroy();
    }
}

static OVERLAY_LAST_SHOWN_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static OVERLAY_FULL_VIEW: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static OVERLAY_IDLE_GEN: std::sync::Mutex<Option<HashMap<String, u64>>> = std::sync::Mutex::new(None);

fn bump_overlay_gen(label: &str) -> u64 {
    let mut g = OVERLAY_IDLE_GEN.lock().unwrap_or_else(|e| e.into_inner());
    let map = g.get_or_insert_with(HashMap::new);
    let next = map.get(label).copied().unwrap_or(0).wrapping_add(1);
    map.insert(label.to_string(), next);
    next
}

fn schedule_idle_overlay_reclaim(app: &tauri::AppHandle, label: &str) {
    let seq = bump_overlay_gen(label);
    let app_c = app.clone();
    let lbl = label.to_string();
    tauri::async_runtime::spawn(async move {
        // Repeated open/close must not retain one sleeping OS thread per hide.
        tokio::time::sleep(Duration::from_secs(20)).await;
        let cur_seq = OVERLAY_IDLE_GEN
            .lock()
            .ok()
            .and_then(|g| g.as_ref().and_then(|m| m.get(&lbl).copied()))
            .unwrap_or(0);
        if cur_seq != seq {
            return;
        }
        if let Some(w) = app_c.get_webview_window(&lbl) {
            if !w.is_visible().unwrap_or(false) {
                let _ = w.destroy();
            }
        }
    });
}

fn overlay_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

static QUICK_PANEL_NATIVE_ACRYLIC: AtomicBool = AtomicBool::new(false);
static QUICK_PANEL_DARK_MODE: AtomicBool = AtomicBool::new(true);

fn apply_quick_panel_acrylic_for_window(w: &tauri::WebviewWindow) -> island_shell::QuickPanelAcrylicStatus {
    let enabled = QUICK_PANEL_NATIVE_ACRYLIC.load(Ordering::Relaxed);
    let dark = QUICK_PANEL_DARK_MODE.load(Ordering::Relaxed);
    let hwnd = w.hwnd().ok().map(|h| h.0 as isize).unwrap_or(0);
    island_shell::apply_quick_panel_acrylic(hwnd, enabled, dark)
}

#[tauri::command]
fn get_quick_panel_acrylic_status(
    window: tauri::Window,
    app: tauri::AppHandle,
) -> Result<island_shell::QuickPanelAcrylicStatus, String> {
    ensure_window_allowed(window.label(), &["main", "settings", "quick_panel"])?;
    let enabled = QUICK_PANEL_NATIVE_ACRYLIC.load(Ordering::Relaxed);
    let mut st = island_shell::probe_quick_panel_acrylic_support(enabled);
    if !enabled {
        if st.supported {
            st.reason = "Đang dùng Liquid Glass CSS (Acrylic thật đang tắt)".to_string();
        }
        return Ok(st);
    }
    if let Some(w) = app.get_webview_window("quick_panel") {
        return Ok(apply_quick_panel_acrylic_for_window(&w));
    }
    Ok(st)
}

#[tauri::command]
fn set_quick_panel_native_acrylic(
    window: tauri::Window,
    app: tauri::AppHandle,
    enabled: bool,
    dark_mode: Option<bool>,
) -> Result<island_shell::QuickPanelAcrylicStatus, String> {
    ensure_window_allowed(window.label(), &["main", "settings", "quick_panel"])?;
    QUICK_PANEL_NATIVE_ACRYLIC.store(enabled, Ordering::Relaxed);
    if let Some(d) = dark_mode {
        QUICK_PANEL_DARK_MODE.store(d, Ordering::Relaxed);
    }
    let st = if let Some(w) = app.get_webview_window("quick_panel") {
        apply_quick_panel_acrylic_for_window(&w)
    } else {
        let mut probed = island_shell::probe_quick_panel_acrylic_support(enabled);
        if !enabled && probed.supported {
            probed.reason = "Đang dùng Liquid Glass CSS (Acrylic thật đang tắt)".to_string();
        }
        probed
    };
    emit_to_allowed_windows(&app, &["quick_panel", "settings"], "island-quick-panel-acrylic", &st);
    Ok(st)
}

async fn toggle_overlay_internal(app: tauri::AppHandle, kind: String) -> Result<(), String> {
    let (label, url) = match kind.as_str() {
        "quick_panel" => ("quick_panel", "overlay.html?view=quick_panel"),
        "quick_search" => ("quick_search", "overlay.html?view=quick_search"),
        "app_grid" => ("overlay_full", "overlay.html?view=app_grid"),
        "overview" => ("overlay_full", "overlay.html?view=overview"),
        _ => return Err("Overlay view không hợp lệ".into()),
    };

    let m = find_monitor_at_cursor(&app).ok_or("Không tìm thấy màn hình")?;
    let pos = m.position();
    let size = m.size();
    let scale = m.scale_factor();

    if let Some(w) = app.get_webview_window(label) {
        let is_vis = w.is_visible().unwrap_or(false);
        let on_same_monitor = w
            .current_monitor()
            .ok()
            .flatten()
            .map(|cm| cm.position().x == pos.x && cm.position().y == pos.y)
            .unwrap_or(true);
        if is_vis && on_same_monitor {
            if label != "overlay_full" {
                let _ = w.hide();
                schedule_idle_overlay_reclaim(&app, label);
                return Ok(());
            }
            let same_view = OVERLAY_FULL_VIEW
                .lock()
                .map(|g| *g == kind)
                .unwrap_or(false);
            if same_view {
                let _ = w.hide();
                schedule_idle_overlay_reclaim(&app, label);
                return Ok(());
            }
        }
        bump_overlay_gen(label);
        OVERLAY_LAST_SHOWN_MS.store(overlay_now_ms(), Ordering::Relaxed);
        if label == "overlay_full" {
            if let Ok(mut g) = OVERLAY_FULL_VIEW.lock() {
                *g = kind.clone();
            }
        }
        position_overlay_window(&w, label, &pos, &size, scale);
        apply_island_icon(&w);
        enforce_window_click_through(&w, false);
        if label == "quick_panel" {
            let _ = apply_quick_panel_acrylic_for_window(&w);
        }
        let _ = w.show();
        let _ = w.set_focus();
        if let Ok(hwnd) = w.hwnd() {
            island_shell::activate_window(hwnd.0 as isize, false);
        }
        let _ = app.emit_to(label, "island-overlay-open", serde_json::json!({ "view": kind }));
        return Ok(());
    }

    bump_overlay_gen(label);
    OVERLAY_LAST_SHOWN_MS.store(overlay_now_ms(), Ordering::Relaxed);
    if label == "overlay_full" {
        if let Ok(mut g) = OVERLAY_FULL_VIEW.lock() {
            *g = kind.clone();
        }
    }

    let w = tauri::WebviewWindowBuilder::new(&app, label, tauri::WebviewUrl::App(url.into()))
        .title(format!("Nimovay {kind}"))
        .inner_size(680.0, 540.0)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .shadow(false)
        .skip_taskbar(true)
        .resizable(false)
        .build()
        .map_err(|e| e.to_string())?;

    apply_island_icon(&w);
    apply_webview_memory_level(&w, false);
    position_overlay_window(&w, label, &pos, &size, scale);
    enforce_window_click_through(&w, false);
    if label == "quick_panel" {
        let _ = apply_quick_panel_acrylic_for_window(&w);
    }
    let w_evt = w.clone();
    let app_evt = app.clone();
    let lbl_evt = label.to_string();
    let hide_on_blur = label == "quick_search" || label == "quick_panel";
    w.on_window_event(move |evt| match evt {
        tauri::WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let _ = w_evt.hide();
            schedule_idle_overlay_reclaim(&app_evt, &lbl_evt);
        }
        tauri::WindowEvent::Focused(false) if hide_on_blur => {
            if overlay_now_ms().saturating_sub(OVERLAY_LAST_SHOWN_MS.load(Ordering::Relaxed)) > 320 {
                let _ = w_evt.hide();
                schedule_idle_overlay_reclaim(&app_evt, &lbl_evt);
            }
        }
        _ => {}
    });
    let _ = w.show();
    let _ = w.set_focus();
    if let Ok(hwnd) = w.hwnd() {
        island_shell::activate_window(hwnd.0 as isize, false);
    }
    let _ = app.emit_to(label, "island-overlay-open", serde_json::json!({ "view": kind }));
    Ok(())
}

fn position_overlay_window(
    w: &tauri::WebviewWindow,
    label: &str,
    pos: &tauri::PhysicalPosition<i32>,
    size: &tauri::PhysicalSize<u32>,
    scale: f64,
) {
    match label {
        "quick_panel" => {
            let ww = (408.0 * scale).round() as i32;
            let work_h = size.height.saturating_sub((92.0 * scale) as u32);
            let hh = ((676.0 * scale) as u32).min(work_h.max((480.0 * scale) as u32)) as i32;
            let x = pos.x + size.width as i32 - ww - (12.0 * scale) as i32;
            let y = pos.y + (38.0 * scale) as i32;
            position_window_atomic_dpi(w, x, y, ww, hh, None);
        }
        "quick_search" => {
            let ww = (680.0 * scale).round() as i32;
            let hh = (540.0 * scale).round() as i32;
            let x = pos.x + ((size.width as i32 - ww) / 2);
            let y = pos.y + (110.0 * scale) as i32;
            position_window_atomic_dpi(w, x, y, ww, hh, None);
        }
        "overlay_full" => {
            position_window_atomic_dpi(w, pos.x, pos.y, size.width as i32, size.height as i32, None);
        }
        _ => {}
    }
}

fn trigger_hot_action(app: &tauri::AppHandle, action: &str) {
    match action {
        "" | "none" => {}
        "quick_search" => {
            let h = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = toggle_overlay_internal(h, "quick_search".into()).await;
            });
        }
        "quick_panel" => {
            let h = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = toggle_overlay_internal(h, "quick_panel".into()).await;
            });
        }
        "app_grid" => {
            let h = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = toggle_overlay_internal(h, "app_grid".into()).await;
            });
        }
        "overview" => {
            let h = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = toggle_overlay_internal(h, "overview".into()).await;
            });
        }
        "desktop" => {
            let _ = island_system::run_system_action("show_desktop");
        }
        "notifications" => {
            let _ = island_system::run_system_action("notifications");
        }
        "lock" => {
            let _ = island_system::run_system_action("lock");
        }
        "screenshot" => {
            let _ = island_system::run_system_action("screenshot");
        }
        "toggle_island" => {
            let vis = !ISLAND_VISIBLE.load(Ordering::Acquire);
            apply_island_visible(app, vis);
            let h = app.clone();
            tauri::async_runtime::spawn(async move {
                write_enable_island_setting(&h, &data_base_dir(), vis);
            });
        }
        _ => {}
    }
}

#[tauri::command]
async fn get_radio_states(window: tauri::Window) -> Result<island_system::RadioSnapshot, String> {
    ensure_window_allowed(window.label(), &["quick_panel"])?;
    Ok(tauri::async_runtime::spawn_blocking(island_system::get_radio_states)
        .await
        .unwrap_or_default())
}

#[tauri::command]
async fn set_radio_state(
    window: tauri::Window,
    kind: String,
    on: bool,
) -> Result<island_system::RadioSnapshot, String> {
    ensure_window_allowed(window.label(), &["quick_panel"])?;
    tauri::async_runtime::spawn_blocking(move || island_system::set_radio_state(&kind, on))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn scan_wifi_networks(
    window: tauri::Window,
    rescan: Option<bool>,
) -> Result<island_system::WifiScanResult, String> {
    ensure_window_allowed(window.label(), &["quick_panel", "rail"])?;
    let trigger = rescan.unwrap_or(false);
    Ok(
        tauri::async_runtime::spawn_blocking(move || island_system::scan_wifi_networks(trigger))
            .await
            .unwrap_or_default(),
    )
}

#[tauri::command]
async fn connect_wifi_network(
    window: tauri::Window,
    ssid: String,
    profile: Option<String>,
) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["quick_panel", "rail"])?;
    tauri::async_runtime::spawn_blocking(move || island_system::connect_wifi_network(&ssid, profile))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_bluetooth_devices(
    window: tauri::Window,
) -> Result<Vec<island_system::BtDevice>, String> {
    ensure_window_allowed(window.label(), &["quick_panel"])?;
    Ok(
        tauri::async_runtime::spawn_blocking(island_system::list_bluetooth_devices)
            .await
            .unwrap_or_default(),
    )
}

#[tauri::command]
async fn toggle_bluetooth_audio(
    window: tauri::Window,
    addr: String,
    connect: bool,
) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["quick_panel"])?;
    tauri::async_runtime::spawn_blocking(move || island_system::toggle_bluetooth_audio(&addr, connect))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_display_brightness(
    window: tauri::Window,
) -> Result<island_system::BrightnessState, String> {
    ensure_window_allowed(
        window.label(),
        &["quick_panel", "desktop_widgets", "desktop_widgets_*"],
    )?;
    Ok(
        tauri::async_runtime::spawn_blocking(island_system::get_display_brightness)
            .await
            .unwrap_or(island_system::BrightnessState {
                level: 100,
                mode: "software".into(),
                soft: false,
            }),
    )
}

#[tauri::command]
async fn set_display_brightness(
    window: tauri::Window,
    app: tauri::AppHandle,
    level: u8,
) -> Result<island_system::BrightnessState, String> {
    ensure_window_allowed(
        window.label(),
        &["quick_panel", "desktop_widgets", "desktop_widgets_*"],
    )?;
    let st = tauri::async_runtime::spawn_blocking(move || island_system::set_display_brightness(level))
        .await
        .map_err(|e| e.to_string())??;
    emit_to_allowed_windows(
        &app,
        &[
            "main",
            "notch_*",
            "quick_panel",
            "desktop_widgets",
            "desktop_widgets_*",
        ],
        "island-brightness",
        serde_json::json!({ "level": st.level, "mode": st.mode, "soft": st.soft }),
    );
    Ok(st)
}

#[tauri::command]
async fn list_audio_outputs(
    window: tauri::Window,
) -> Result<Vec<island_audio::AudioOutputDevice>, String> {
    ensure_window_allowed(window.label(), &["quick_panel"])?;
    Ok(
        tauri::async_runtime::spawn_blocking(island_audio::list_audio_outputs)
            .await
            .unwrap_or_default(),
    )
}

#[tauri::command]
async fn set_default_audio_output(
    window: tauri::Window,
    device_id: String,
) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["quick_panel"])?;
    tauri::async_runtime::spawn_blocking(move || island_audio::set_default_audio_output(&device_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn list_audio_sessions(
    window: tauri::Window,
) -> Result<Vec<island_audio::AudioAppSession>, String> {
    ensure_window_allowed(window.label(), &["quick_panel"])?;
    Ok(
        tauri::async_runtime::spawn_blocking(island_audio::list_audio_sessions)
            .await
            .unwrap_or_default(),
    )
}

#[tauri::command]
async fn set_audio_session_volume(
    window: tauri::Window,
    pid: u32,
    volume: Option<u8>,
    muted: Option<bool>,
) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["quick_panel"])?;
    Ok(
        tauri::async_runtime::spawn_blocking(move || {
            island_audio::set_audio_session_volume(pid, volume, muted)
        })
        .await
        .unwrap_or(false),
    )
}

#[tauri::command]
fn get_windows_dark_mode(window: tauri::Window) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["quick_panel", "settings"])?;
    Ok(island_system::get_windows_dark_mode())
}

#[tauri::command]
async fn set_windows_dark_mode(window: tauri::Window, dark: bool) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["quick_panel", "settings"])?;
    tauri::async_runtime::spawn_blocking(move || island_system::set_windows_dark_mode(dark))
        .await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_calendar_agenda(
    window: tauri::Window,
    year: i32,
    month: u32,
    day: u32,
) -> Result<island_system::CalendarAgendaResult, String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "desktop_widgets", "desktop_widgets_*"],
    )?;
    Ok(
        tauri::async_runtime::spawn_blocking(move || {
            island_system::get_calendar_agenda(year, month, day)
        })
        .await
        .unwrap_or_default(),
    )
}

#[tauri::command]
async fn get_recycle_bin_status(window: tauri::Window) -> Result<island_system::RecycleStatus, String> {
    ensure_window_allowed(
        window.label(),
        &["dock", "desktop_widgets", "desktop_widgets_*"],
    )?;
    tauri::async_runtime::spawn_blocking(island_system::get_recycle_bin_status)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn empty_recycle_bin(window: tauri::Window) -> Result<(), String> {
    ensure_window_allowed(
        window.label(),
        &[
            "quick_panel",
            "quick_search",
            "dock",
            "desktop_widgets",
            "desktop_widgets_*",
        ],
    )?;
    tauri::async_runtime::spawn_blocking(island_system::empty_recycle_bin)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn run_system_action(window: tauri::Window, action: String) -> Result<(), String> {
    let label = window.label();
    ensure_window_allowed(
        label,
        &[
            "quick_panel",
            "quick_search",
            "settings",
            "main",
            "notch_*",
            "dock",
            "rail",
        ],
    )?;
    if label == "dock"
        && !matches!(
            action.as_str(),
            "open_downloads" | "open_recycle_bin" | "start_menu"
        )
    {
        return Err("Dock window cannot invoke this system action".to_string());
    }
    if label == "rail"
        && !matches!(
            action.as_str(),
            "lock" | "sleep" | "restart" | "shutdown"
        )
    {
        return Err("Rail window cannot invoke this system action".to_string());
    }
    island_system::run_system_action(&action)
}

#[tauri::command]
async fn check_app_update(
    window: tauri::Window,
    repo: Option<String>,
) -> Result<island_updater::UpdateCheckResult, String> {
    ensure_window_allowed(window.label(), &["settings"])?;
    Ok(island_updater::check_app_update_async(repo, env!("CARGO_PKG_VERSION")).await)
}

#[tauri::command]
fn get_update_status(window: tauri::Window) -> Result<island_updater::UpdateStatusSnapshot, String> {
    ensure_window_allowed(window.label(), &["settings"])?;
    Ok(island_updater::get_update_status_snapshot(data_base_dir()))
}

#[tauri::command]
async fn download_app_update(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    version: Option<String>,
    allow_personal_override: Option<bool>,
) -> Result<island_updater::UpdateStatusSnapshot, String> {
    ensure_window_allowed(window.label(), &["settings"])?;
    let data_dir = data_base_dir();
    let app = app_handle.clone();
    island_updater::download_app_update_async(
        data_dir,
        version,
        allow_personal_override.unwrap_or(false),
        move |evt| {
            emit_to_allowed_windows(&app, &["settings"], "nimovay-update-progress", evt);
        },
    )
    .await
}

#[tauri::command]
fn cancel_app_update_download(window: tauri::Window) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["settings"])?;
    Ok(island_updater::cancel_app_update_download())
}

#[tauri::command]
async fn apply_app_update(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["settings"])?;
    let data_dir = data_base_dir();
    let (ps1_path, _) = island_updater::prepare_update_apply_script(&data_dir)?;
    APP_EXITING.store(true, Ordering::SeqCst);
    island_wallpaper::set_app_exiting(true);
    let _ = tauri::async_runtime::spawn_blocking(run_shutdown_once).await;
    island_updater::spawn_prepared_update_helper(&ps1_path)?;
    app_handle.exit(0);
    Ok(())
}

#[tauri::command]
fn open_update_staging_dir(window: tauri::Window) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["settings"])?;
    let dir = island_updater::staging_root_dir(&data_base_dir());
    let _ = std::fs::create_dir_all(&dir);
    std::process::Command::new(windows_binary("explorer.exe"))
        .arg(&dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn list_installed_apps(
    window: tauri::Window,
    force: Option<bool>,
) -> Result<Vec<island_search::InstalledApp>, String> {
    ensure_window_allowed(window.label(), &["dock", "quick_search", "overlay_full"])?;
    let f = force.unwrap_or(false);
    Ok(
        tauri::async_runtime::spawn_blocking(move || island_search::list_installed_apps(f))
            .await
            .unwrap_or_default(),
    )
}

#[tauri::command]
async fn get_shell_icon(
    window: tauri::Window,
    path: String,
    size: Option<i32>,
    thumb: Option<bool>,
) -> Result<Option<String>, String> {
    ensure_window_allowed(window.label(), &["dock", "quick_search", "overlay_full"])?;
    let px = size.unwrap_or(48);
    let th = thumb.unwrap_or(false);
    Ok(
        tauri::async_runtime::spawn_blocking(move || {
            island_search::get_shell_icon_data_url(&path, px, th)
        })
        .await
        .ok()
        .flatten(),
    )
}

#[tauri::command]
async fn search_local_files(
    window: tauri::Window,
    query: String,
    filter: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<island_search::FileHit>, String> {
    ensure_window_allowed(window.label(), &["quick_search"])?;
    let lim = limit.unwrap_or(20);
    Ok(
        tauri::async_runtime::spawn_blocking(move || {
            island_search::search_local_files(&query, filter, lim)
        })
        .await
        .unwrap_or_default(),
    )
}

#[tauri::command]
async fn get_recent_files(
    window: tauri::Window,
    limit: Option<usize>,
) -> Result<Vec<island_search::FileHit>, String> {
    ensure_window_allowed(window.label(), &["quick_search"])?;
    let lim = limit.unwrap_or(14);
    Ok(
        tauri::async_runtime::spawn_blocking(move || island_search::get_recent_files(lim))
            .await
            .unwrap_or_default(),
    )
}

#[tauri::command]
async fn get_downloads_latest(
    window: tauri::Window,
    limit: Option<usize>,
) -> Result<Vec<island_search::FileHit>, String> {
    ensure_window_allowed(window.label(), &["dock"])?;
    let lim = limit.unwrap_or(16);
    Ok(
        tauri::async_runtime::spawn_blocking(move || island_search::get_downloads_latest(lim))
            .await
            .unwrap_or_default(),
    )
}

#[tauri::command]
fn launch_shell_target(window: tauri::Window, path: String) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["dock", "quick_search", "overlay_full"])?;
    island_search::launch_shell_target(&path)
}

#[tauri::command]
fn open_item_properties(window: tauri::Window, path: String) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["dock", "quick_search", "overlay_full"])?;
    island_search::open_item_properties(&path)
}

#[tauri::command]
async fn list_clipboard_images(
    window: tauri::Window,
) -> Result<Vec<island_search::ClipboardImageItem>, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "quick_search"])?;
    tauri::async_runtime::spawn_blocking(island_search::list_clipboard_images)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn copy_clipboard_image(window: tauri::Window, id: String) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "quick_search"])?;
    tauri::async_runtime::spawn_blocking(move || island_search::copy_clipboard_image(&id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn toggle_clipboard_image_pin(window: tauri::Window, id: String) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "quick_search"])?;
    tauri::async_runtime::spawn_blocking(move || island_search::toggle_clipboard_image_pin(&id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn delete_clipboard_image(window: tauri::Window, id: String) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "quick_search"])?;
    tauri::async_runtime::spawn_blocking(move || island_search::delete_clipboard_image(&id))
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn list_open_windows(window: tauri::Window) -> Result<Vec<island_shell::OpenWindow>, String> {
    ensure_window_allowed(window.label(), &["dock", "overlay_full", "scene_strip"])?;
    let pid = std::process::id();
    Ok(
        tauri::async_runtime::spawn_blocking(move || island_shell::list_open_windows(pid))
            .await
            .unwrap_or_default(),
    )
}

#[tauri::command]
async fn list_windows_taskbar_pins(
    window: tauri::Window,
) -> Result<Vec<island_shell::TaskbarPin>, String> {
    ensure_window_allowed(window.label(), &["dock"])?;
    Ok(
        tauri::async_runtime::spawn_blocking(island_shell::list_windows_taskbar_pins)
            .await
            .unwrap_or_default(),
    )
}

#[tauri::command]
async fn capture_window_thumb(
    window: tauri::Window,
    hwnd: isize,
    max_w: Option<u32>,
) -> Result<Option<String>, String> {
    ensure_window_allowed(window.label(), &["dock", "overlay_full", "scene_strip"])?;
    let mw = max_w.unwrap_or(320);
    let sem = THUMB_CAPTURE_SEM
        .get_or_init(|| std::sync::Arc::new(tokio::sync::Semaphore::new(2)))
        .clone();
    let Ok(_permit) = sem.acquire_owned().await else {
        return Ok(None);
    };
    Ok(
        tauri::async_runtime::spawn_blocking(move || island_shell::capture_window_thumb_b64(hwnd, mw))
            .await
            .ok()
            .flatten(),
    )
}

#[tauri::command]
async fn activate_window(
    window: tauri::Window,
    hwnd: isize,
    toggle_minimize: Option<bool>,
) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["dock", "overlay_full"])?;
    let toggle = toggle_minimize.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || island_shell::activate_window(hwnd, toggle))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn close_window(window: tauri::Window, hwnd: isize) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["dock", "overlay_full"])?;
    island_shell::close_window(hwnd);
    Ok(())
}

#[tauri::command]
fn minimize_window(window: tauri::Window, hwnd: isize) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["dock", "overlay_full"])?;
    island_shell::minimize_window(hwnd);
    Ok(())
}

#[tauri::command]
async fn get_foreground_app_menu(
    window: tauri::Window,
) -> Result<island_shell::ForegroundAppMenu, String> {
    ensure_window_allowed(window.label(), &["rail"])?;
    let pid = std::process::id();
    Ok(
        tauri::async_runtime::spawn_blocking(move || island_shell::get_foreground_app_menu(pid))
            .await
            .unwrap_or(island_shell::ForegroundAppMenu {
                hwnd: 0,
                app_name: "Desktop".into(),
                path: String::new(),
                groups: island_shell::app_menu_profile_for_path(""),
            }),
    )
}

#[tauri::command]
fn exec_app_menu_shortcut(
    window: tauri::Window,
    target_hwnd: isize,
    vks: Vec<u16>,
) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["rail"])?;
    if !island_shell::validate_app_menu_shortcut_request(target_hwnd, &vks) {
        return Err("Tổ hợp phím tắt hoặc cửa sổ đích không hợp lệ".into());
    }
    if EXEC_SHORTCUT_IN_FLIGHT.swap(true, Ordering::AcqRel) {
        return Ok(());
    }
    std::thread::spawn(move || {
        struct ResetFlag;
        impl Drop for ResetFlag {
            fn drop(&mut self) {
                EXEC_SHORTCUT_IN_FLIGHT.store(false, Ordering::Release);
            }
        }
        let _reset = ResetFlag;
        island_shell::exec_app_menu_shortcut(target_hwnd, vks);
    });
    Ok(())
}

#[tauri::command]
async fn list_virtual_desktops(
    window: tauri::Window,
) -> Result<island_shell::VirtualDesktopsInfo, String> {
    ensure_window_allowed(window.label(), &["overlay_full"])?;
    tauri::async_runtime::spawn_blocking(island_shell::list_virtual_desktops)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn virtual_desktop_action(window: tauri::Window, action: String) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["overlay_full"])?;
    island_shell::virtual_desktop_action(&action);
    Ok(())
}

#[tauri::command]
async fn scene_focus_window(
    window: tauri::Window,
    hwnd: isize,
    group: Option<bool>,
) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["scene_strip"])?;
    let pid = std::process::id();
    let grp = group.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || island_shell::scene_focus_window(pid, hwnd, grp))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn scene_tuck_all(window: tauri::Window) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["scene_strip"])?;
    let pid = std::process::id();
    tauri::async_runtime::spawn_blocking(move || island_shell::scene_tuck_all(pid))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn scene_unpark_all(window: tauri::Window) -> Result<usize, String> {
    ensure_window_allowed(window.label(), &["scene_strip", "settings"])?;
    tauri::async_runtime::spawn_blocking(island_shell::scene_unpark_all)
        .await
        .map_err(|e| e.to_string())
}

// 0 = tắt, 1 = tự ẩn Windows (lia chuột mở lên + tương thích Kính), 2 = ẩn hoàn toàn + tự ẩn, 3 = ẩn hoàn toàn không bật tự ẩn (an toàn đa màn)
static TASKBAR_DESIRED_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static SCENE_WAS_ACTIVE: AtomicBool = AtomicBool::new(false);

fn taskbar_desired_mode_code(hidden: bool, mode: island_shell::TaskbarHideMode) -> u8 {
    if !hidden {
        0
    } else {
        match mode {
            island_shell::TaskbarHideMode::Autohide => 1,
            island_shell::TaskbarHideMode::Complete => 2,
            island_shell::TaskbarHideMode::CompleteNoAutohide => 3,
        }
    }
}

fn is_taskbar_hide_desired() -> bool {
    TASKBAR_DESIRED_MODE.load(Ordering::Relaxed) != 0
}

fn is_taskbar_glass_blocked_by_hide() -> bool {
    matches!(TASKBAR_DESIRED_MODE.load(Ordering::Relaxed), 2 | 3)
}

#[derive(Clone, Default)]
struct SlowTelemetry {
    cpu_pct: u8,
    ram_pct: u8,
    ram_used_gb_x10: u16,
    ram_total_gb_x10: u16,
    net_down_kbps: u32,
    net_up_kbps: u32,
    output_name: String,
    bright_pct: u8,
    bright_soft: bool,
    wifi_ssid: String,
    wifi_bars: u8,
    cam_active: bool,
    mic_active: bool,
    privacy_app: String,
}

#[tauri::command]
fn set_clipboard_monitoring(window: tauri::Window, enable: bool) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    CLIPBOARD_MONITOR_ENABLED.store(enable, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
fn set_clipboard_keep(window: tauri::Window, keep: bool) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    island_search::set_clipboard_keep_enabled(keep);
    Ok(())
}

#[tauri::command]
async fn clear_clipboard_images(window: tauri::Window, include_pinned: bool) -> Result<usize, String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    tauri::async_runtime::spawn_blocking(move || island_search::clear_clipboard_images(include_pinned))
        .await
        .map_err(|e| e.to_string())
}

const TASKBAR_GLASS_ALLOWED_WINDOWS: &[&str] = &["settings", "main"];

fn ensure_taskbar_glass_window_allowed(label: &str) -> Result<(), String> {
    ensure_window_allowed(label, TASKBAR_GLASS_ALLOWED_WINDOWS)
}

fn update_cached_glass_env(
    monitors: &[island_themes::MonitorViewport],
    fullscreen_ids: &[String],
    maximized_ids: &[String],
) {
    if let Ok(mut g) = LAST_GLASS_ENV_CACHE.lock() {
        *g = Some((
            monitors.to_vec(),
            fullscreen_ids.to_vec(),
            maximized_ids.to_vec(),
        ));
    }
}

fn seed_taskbar_glass_env_if_needed(app: &tauri::AppHandle) {
    if !TASKBAR_GLASS_ENV_SEEDED.load(Ordering::Acquire) {
        let vps = collect_all_monitor_viewports(app);
        if !vps.is_empty() {
            TASKBAR_GLASS_ENV_SEEDED.store(true, Ordering::Release);
            let hide_tb = is_taskbar_glass_blocked_by_hide();
            let pwr_saver = is_power_saver_active();
            update_cached_glass_env(&vps, &[], &[]);
            island_taskbar_glass::update_environment(&vps, &[], &[], hide_tb, pwr_saver);
        }
    }
}

fn apply_taskbar_hidden_with_glass(
    app: &tauri::AppHandle,
    hidden: bool,
    mode: island_shell::TaskbarHideMode,
    base: &Path,
) -> Result<bool, String> {
    let (monitors, fs_ids, max_ids) = LAST_GLASS_ENV_CACHE
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_else(|| (collect_all_monitor_viewports(app), Vec::new(), Vec::new()));
    let power_saver = is_power_saver_active();
    let blocks_glass = hidden && mode.hides_windows();
    if blocks_glass {
        // Yield taskbar glass synchronously before tb_enforcer hides the taskbar completely.
        island_taskbar_glass::update_environment(&monitors, &fs_ids, &max_ids, true, power_saver);
        if TASKBAR_GLASS_ACTIVE.load(Ordering::Relaxed) {
            let _ = island_taskbar_glass::probe_and_status();
        }
        TASKBAR_GLASS_DIRTY.store(true, Ordering::Relaxed);
    }
    let res = island_shell::set_taskbar_hidden_with_mode(hidden, mode, base);
    post_sync_tb_hook();
    let hide_st = island_shell::get_taskbar_hide_status();
    if hide_st.status == "conflict" {
        TASKBAR_DESIRED_MODE.store(0, Ordering::Relaxed);
        island_taskbar_glass::update_environment(&monitors, &fs_ids, &max_ids, false, power_saver);
        TASKBAR_GLASS_DIRTY.store(true, Ordering::Relaxed);
    } else if !blocks_glass {
        island_taskbar_glass::update_environment(&monitors, &fs_ids, &max_ids, false, power_saver);
        TASKBAR_GLASS_DIRTY.store(true, Ordering::Relaxed);
        if TASKBAR_GLASS_ACTIVE.load(Ordering::Relaxed) {
            island_taskbar_glass::notify_shell_changed("taskbar_shown");
        }
    }
    emit_to_allowed_windows(app, &["settings", "main"], "island-taskbar-hide-status", hide_st);
    res
}

#[tauri::command]
fn get_taskbar_hide_status(window: tauri::Window) -> Result<island_shell::TaskbarHideStatus, String> {
    ensure_window_allowed(window.label(), &["settings", "main"])?;
    Ok(island_shell::get_taskbar_hide_status())
}

#[tauri::command]
async fn set_taskbar_hidden(
    window: tauri::Window,
    app: tauri::AppHandle,
    hidden: bool,
    mode: Option<String>,
) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["settings", "main"])?;
    let parsed_mode = island_shell::TaskbarHideMode::from_opt(mode.as_deref());
    TASKBAR_DESIRED_MODE.store(taskbar_desired_mode_code(hidden, parsed_mode), Ordering::Relaxed);
    let base = data_base_dir();
    let app_for_tb = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        apply_taskbar_hidden_with_glass(&app_for_tb, hidden, parsed_mode, &base)
    })
    .await
    .map_err(|e| e.to_string())??;
    if let Some(dock_w) = app.get_webview_window("dock") {
        if let Some(m) = dock_w.current_monitor().ok().flatten() {
            position_shell_window(&dock_w, "dock", &m);
        }
    }
    Ok(res)
}

#[tauri::command]
async fn get_taskbar_glass_status(window: tauri::Window) -> Result<serde_json::Value, String> {
    ensure_taskbar_glass_window_allowed(window.label())?;
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        seed_taskbar_glass_env_if_needed(&app);
        Ok(island_taskbar_glass::probe_and_status())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn configure_taskbar_glass(
    window: tauri::Window,
    config: island_taskbar_glass::TaskbarGlassConfig,
) -> Result<serde_json::Value, String> {
    ensure_taskbar_glass_window_allowed(window.label())?;
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        seed_taskbar_glass_env_if_needed(&app);
        let wants_enabled = config.enabled && island_taskbar_glass::validate_config(&config).is_ok();
        let res = island_taskbar_glass::configure(config);
        if wants_enabled || res.is_ok() {
            let enabled = res
                .as_ref()
                .ok()
                .and_then(|s| s.get("enabled"))
                .and_then(|v| v.as_bool())
                .unwrap_or(wants_enabled);
            TASKBAR_GLASS_ACTIVE.store(enabled, Ordering::Relaxed);
        }
        res
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn restore_taskbar_glass(window: tauri::Window) -> Result<serde_json::Value, String> {
    ensure_taskbar_glass_window_allowed(window.label())?;
    tauri::async_runtime::spawn_blocking(move || {
        TASKBAR_GLASS_ACTIVE.store(false, Ordering::Relaxed);
        island_taskbar_glass::restore_all()
    })
    .await
    .map_err(|e| e.to_string())?
}

fn is_notch_window_label(label: &str) -> bool {
    label == "main" || label.starts_with("notch_")
}

fn any_notch_window_visible(app: &tauri::AppHandle) -> bool {
    let notches = ACTIVE_NOTCHES.lock().map(|l| l.clone()).unwrap_or_default();
    let mut labels: Vec<String> = notches.into_iter().map(|n| n.label).collect();
    for lbl in app.webview_windows().keys() {
        if is_notch_window_label(lbl) && !labels.iter().any(|x| x == lbl) {
            labels.push(lbl.clone());
        }
    }
    labels.into_iter().any(|lbl| {
        app.get_webview_window(&lbl)
            .is_some_and(|w| w.is_visible().unwrap_or(false))
    })
}

fn apply_island_visible(app: &tauri::AppHandle, visible: bool) {
    ISLAND_VISIBLE.store(visible, Ordering::Release);
    let notches = ACTIVE_NOTCHES.lock().map(|l| l.clone()).unwrap_or_default();
    let mut labels: Vec<String> = notches.into_iter().map(|n| n.label).collect();
    if !labels.iter().any(|x| x == "main") {
        labels.push("main".to_string());
    }
    if !visible {
        for lbl in app.webview_windows().keys() {
            if is_notch_window_label(lbl) && !labels.iter().any(|x| x == lbl) {
                labels.push(lbl.clone());
            }
        }
    }
    for lbl in labels {
        if let Some(w) = app.get_webview_window(&lbl) {
            if visible {
                let _ = w.show();
                enforce_window_click_through(&w, true);
            } else {
                enforce_window_click_through(&w, true);
                let _ = w.hide();
            }
        }
    }
}

#[tauri::command]
fn set_island_visible(
    window: tauri::Window,
    app: tauri::AppHandle,
    visible: bool,
) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "settings"])?;
    apply_island_visible(&app, visible);
    Ok(())
}

#[tauri::command]
async fn toggle_overlay_window(
    window: tauri::Window,
    app: tauri::AppHandle,
    kind: String,
) -> Result<(), String> {
    ensure_window_allowed(
        window.label(),
        &[
            "main",
            "notch_*",
            "dock",
            "rail",
            "quick_search",
            "quick_panel",
            "overlay_full",
            "settings",
        ],
    )?;
    toggle_overlay_internal(app, kind).await
}

pub(crate) fn validate_close_overlay_request(
    caller: &str,
    target_label: &str,
) -> Result<(), String> {
    ensure_window_allowed(caller, &["quick_search", "quick_panel", "overlay_full"])?;
    if caller != target_label {
        return Err("Cannot close another overlay window".to_string());
    }
    Ok(())
}

#[tauri::command]
fn close_overlay_window(
    window: tauri::Window,
    app: tauri::AppHandle,
    label: String,
) -> Result<(), String> {
    validate_close_overlay_request(window.label(), &label)?;
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.hide();
        schedule_idle_overlay_reclaim(&app, &label);
    }
    Ok(())
}

fn resolve_deck_target_monitor(
    app: &tauri::AppHandle,
    deck_monitor: Option<&str>,
    fallback: &tauri::Monitor,
) -> tauri::Monitor {
    let target = deck_monitor.map(str::trim).unwrap_or("");
    if target.is_empty() || target == "primary" {
        return fallback.clone();
    }
    let Some(main_win) = app.get_webview_window("main") else {
        return fallback.clone();
    };
    let Ok(mons) = main_win.available_monitors() else {
        return fallback.clone();
    };
    let id_map = query_monitor_identities();
    for (i, mon) in mons.iter().enumerate() {
        let ident = resolve_win_identity_for_monitor(mon, i, &id_map);
        if ident.stable_id == target {
            return mon.clone();
        }
    }
    fallback.clone()
}

#[tauri::command]
async fn sync_shell_windows(
    window: tauri::Window,
    app: tauri::AppHandle,
    enable_deck: bool,
    enable_rail: bool,
    enable_widgets: bool,
    enable_scene: bool,
    hide_taskbar: bool,
    hide_taskbar_mode: Option<String>,
    enable_island: Option<bool>,
    deck_monitor: Option<String>,
) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "settings"])?;
    let parsed_mode = island_shell::TaskbarHideMode::from_opt(hide_taskbar_mode.as_deref());
    let next_code = taskbar_desired_mode_code(hide_taskbar, parsed_mode);
    let prev_code = TASKBAR_DESIRED_MODE.swap(next_code, Ordering::Relaxed);
    if next_code != prev_code {
        let base = data_base_dir();
        let app_for_tb = app.clone();
        let _ = tauri::async_runtime::spawn_blocking(move || {
            apply_taskbar_hidden_with_glass(&app_for_tb, hide_taskbar, parsed_mode, &base)
        })
        .await;
    }
    let prev_scene = SCENE_WAS_ACTIVE.swap(enable_scene, Ordering::Relaxed);
    if !enable_scene && prev_scene {
        let _ = tauri::async_runtime::spawn_blocking(island_shell::scene_unpark_all).await;
    }
    if let Some(vis) = enable_island {
        if vis != ISLAND_VISIBLE.load(Ordering::Acquire) || (!vis && any_notch_window_visible(&app)) {
            apply_island_visible(&app, vis);
        }
    }
    let m_opt = app
        .get_webview_window("main")
        .and_then(|w| w.primary_monitor().ok().flatten().or_else(|| w.current_monitor().ok().flatten()));
    let Some(m) = m_opt else { return Ok(()) };

    if let Ok(mut g) = DECK_MONITOR_SCOPE.lock() {
        *g = deck_monitor
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("primary")
            .to_string();
    }
    if enable_rail {
        ensure_shell_window(&app, "rail", "rail.html", &m);
    } else {
        destroy_shell_window(&app, "rail");
    }
    if enable_deck {
        let deck_m = resolve_deck_target_monitor(&app, deck_monitor.as_deref(), &m);
        ensure_shell_window(&app, "dock", "dock.html", &deck_m);
    } else {
        destroy_shell_window(&app, "dock");
    }
    if enable_widgets {
        sync_all_widget_windows_with_override(&app, Some(true));
    } else {
        destroy_all_widget_windows(&app);
    }
    if enable_scene {
        ensure_shell_window(&app, "scene_strip", "widgets.html?view=scene", &m);
    } else {
        destroy_shell_window(&app, "scene_strip");
    }
    Ok(())
}

#[tauri::command]
fn set_shell_interactive_rects(
    window: tauri::Window,
    app: tauri::AppHandle,
    label: String,
    rects: Vec<[f64; 4]>,
    topmost: Option<bool>,
) -> Result<(), String> {
    validate_shell_rect_request(window.label(), &label, &rects)?;
    if is_widgets_window_label(&label) {
        if let Some(tm) = topmost {
            let prev = set_widget_topmost_flag(&label, tm);
            if prev != tm {
                if let Some(w) = app.get_webview_window(&label) {
                    if tm && !w.is_visible().unwrap_or(false) {
                        let _ = w.show();
                    }
                    pin_widget_window_zorder(&w, &label);
                }
            } else if tm {
                if let Some(w) = app.get_webview_window(&label) {
                    if !w.is_visible().unwrap_or(false) {
                        let _ = w.show();
                    }
                    if !w.is_always_on_top().unwrap_or(false) {
                        pin_widget_window_zorder(&w, &label);
                    }
                }
            } else {
                if let Some(w) = app.get_webview_window(&label) {
                    if w.is_always_on_top().unwrap_or(false) {
                        pin_widget_window_zorder(&w, &label);
                    }
                }
            }
        }
    }
    if let Ok(mut g) = SHELL_RECTS.lock() {
        g.get_or_insert_with(HashMap::new).insert(label, rects);
        SHELL_RECTS_VER.fetch_add(1, Ordering::Relaxed);
    }
    Ok(())
}

fn snapshot_shell_rects() -> HashMap<String, Vec<[f64; 4]>> {
    SHELL_RECTS.lock().ok().and_then(|g| g.clone()).unwrap_or_default()
}

fn validate_shell_rect_request(caller: &str, label: &str, rects: &[[f64; 4]]) -> Result<(), String> {
    ensure_window_allowed(caller, &["dock", "rail", "scene_strip", "desktop_widgets", "desktop_widgets_*"])?;
    if caller != label {
        return Err("Cannot change another window's interactive regions".into());
    }
    if rects.len() > 2048 || rects.iter().any(|r| {
        r.iter().any(|v| !v.is_finite() || v.abs() > 100000.0) || r[2] < r[0] || r[3] < r[1]
    }) {
        return Err("Invalid interactive regions".into());
    }
    Ok(())
}

#[tauri::command]
fn set_hot_corners(window: tauri::Window, corners: [String; 4]) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "settings"])?;
    if let Ok(mut g) = HOT_CORNERS.lock() {
        *g = corners;
    }
    Ok(())
}

#[tauri::command]
fn set_mac_shortcuts(window: tauri::Window, enable: bool) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    MAC_SHORTCUTS_ENABLED.store(enable, Ordering::Relaxed);
    post_resync_hotkeys();
    Ok(())
}

#[tauri::command]
fn set_suppress_native_osd(window: tauri::Window, enable: bool) -> Result<(), String> {
    ensure_window_allowed(window.label(), &["main", "notch_*", "settings"])?;
    SUPPRESS_NATIVE_OSD.store(enable, Ordering::Relaxed);
    Ok(())
}

fn resolve_monitor_by_index(
    app_handle: &tauri::AppHandle,
    monitor_index: Option<usize>,
) -> Option<(tauri::Monitor, usize)> {
    let main_win = app_handle.get_webview_window("main")?;
    let monitors = main_win.available_monitors().ok()?;
    if monitors.is_empty() {
        return None;
    }
    let primary_opt = main_win.primary_monitor().ok().flatten();
    let picked_idx = if let Some(idx) = monitor_index {
        if idx < monitors.len() {
            idx
        } else {
            0
        }
    } else if let Some(ref prim) = primary_opt {
        monitors
            .iter()
            .position(|m| m.position().x == prim.position().x && m.position().y == prim.position().y)
            .unwrap_or(0)
    } else {
        0
    };
    Some((monitors[picked_idx].clone(), picked_idx))
}

fn collect_all_monitors_with_viewports(
    app_handle: &tauri::AppHandle,
) -> Vec<(tauri::Monitor, island_themes::MonitorViewport, bool)> {
    let id_map = query_monitor_identities();
    let Some(main_win) = app_handle.get_webview_window("main") else {
        return Vec::new();
    };
    let Ok(monitors) = main_win.available_monitors() else {
        return Vec::new();
    };
    let primary = main_win.primary_monitor().ok().flatten();
    monitors
        .into_iter()
        .enumerate()
        .map(|(idx, m)| {
            let pos = m.position();
            let size = m.size();
            let ident = resolve_win_identity_for_monitor(&m, idx, &id_map);
            let is_primary = primary
                .as_ref()
                .map(|p| p.position().x == pos.x && p.position().y == pos.y)
                .unwrap_or(idx == 0);
            let vp = island_themes::MonitorViewport {
                id: ident.stable_id.clone(),
                friendly_name: format_monitor_display_label(&ident, idx),
                x: pos.x,
                y: pos.y,
                phys_w: size.width,
                phys_h: size.height,
                scale_factor: m.scale_factor(),
                monitor_index: idx,
            };
            (m, vp, is_primary)
        })
        .collect()
}

fn widgets_needed_monitor_ids(
    base_dir: &Path,
    all_mons: &[island_themes::MonitorViewport],
    primary_id: &str,
) -> std::collections::BTreeSet<String> {
    let mut needed = std::collections::BTreeSet::new();
    if !primary_id.is_empty() {
        needed.insert(primary_id.to_string());
    }
    let raw = std::fs::read_to_string(base_dir.join("desktop_widgets.txt")).unwrap_or_default();
    let clean = raw.trim().trim_start_matches('\u{FEFF}');
    let Ok(items) = serde_json::from_str::<Vec<serde_json::Value>>(clean) else {
        return needed;
    };
    let all_ids: Vec<String> = all_mons.iter().map(|m| m.stable_id()).collect();
    for item in items {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let dmode = obj
            .get("displayMode")
            .and_then(|v| v.as_str())
            .unwrap_or("single");
        if dmode == "all" {
            for id in &all_ids {
                needed.insert(id.clone());
            }
            break;
        }
        if let Some(arr) = obj.get("monitorIds").and_then(|v| v.as_array()) {
            for v in arr {
                if let Some(id) = v.as_str() {
                    if all_ids.iter().any(|c| c == id) {
                        needed.insert(id.to_string());
                    }
                }
            }
        }
    }
    needed
}

fn destroy_all_widget_windows(app_handle: &tauri::AppHandle) {
    let labels: Vec<String> = app_handle
        .webview_windows()
        .keys()
        .filter(|lbl| is_widgets_window_label(lbl))
        .cloned()
        .collect();
    for lbl in labels {
        destroy_shell_window(app_handle, &lbl);
    }
    if let Ok(mut g) = WIDGET_WINDOWS_BY_MON.lock() {
        if let Some(map) = g.as_mut() {
            map.clear();
        }
    }
}

fn sync_all_widget_windows(app_handle: &tauri::AppHandle) {
    sync_all_widget_windows_with_override(app_handle, None);
}

fn sync_all_widget_windows_with_override(app_handle: &tauri::AppHandle, enable_override: Option<bool>) {
    if WIDGET_SYNC_ACTIVE
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        WIDGET_SYNC_PENDING.store(true, Ordering::Release);
        return;
    }

    let mut next_override = enable_override;
    loop {
        WIDGET_SYNC_PENDING.store(false, Ordering::Release);
        sync_all_widget_windows_impl(app_handle, next_override);
        if !WIDGET_SYNC_PENDING.swap(false, Ordering::AcqRel) {
            break;
        }
        next_override = None;
    }
    WIDGET_SYNC_ACTIVE.store(false, Ordering::Release);
}

fn sync_all_widget_windows_impl(app_handle: &tauri::AppHandle, enable_override: Option<bool>) {
    let base_dir = data_base_dir();
    let enabled = enable_override.unwrap_or_else(|| read_enable_widgets_setting(&base_dir) == Some(true));
    if !enabled {
        destroy_all_widget_windows(app_handle);
        return;
    }

    let entries = collect_all_monitors_with_viewports(app_handle);
    if entries.is_empty() {
        return;
    }

    let viewports: Vec<island_themes::MonitorViewport> =
        entries.iter().map(|(_, vp, _)| vp.clone()).collect();
    let primary_entry_idx = entries.iter().position(|(_, _, p)| *p).unwrap_or(0);
    let primary_id = entries[primary_entry_idx].1.stable_id();
    if let Ok(_guard) = WIDGET_FILE_LOCK.lock() {
        let _ = island_themes::migrate_legacy_widgets_if_needed(
            &base_dir,
            &viewports,
            Some(&entries[primary_entry_idx].1),
        );
    }
    let needed_ids = widgets_needed_monitor_ids(&base_dir, &viewports, &primary_id);

    let mut desired_labels: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut new_mon_map: HashMap<String, String> = HashMap::new();
    let mut sec_slot: usize = 1;

    for (idx, (mon, vp, _)) in entries.iter().enumerate() {
        let mid = vp.stable_id();
        if !needed_ids.contains(&mid) && idx != primary_entry_idx {
            continue;
        }
        let label = if idx == primary_entry_idx {
            "desktop_widgets".to_string()
        } else {
            let lbl = format!("desktop_widgets_{}", sec_slot);
            sec_slot += 1;
            lbl
        };
        let url = format!(
            "widgets.html?view=widgets&mon={}&wlabel={}",
            percent_encode_query_val(&mid),
            percent_encode_query_val(&label)
        );
        desired_labels.insert(label.clone());
        new_mon_map.insert(mid.clone(), label.clone());
        ensure_shell_window_inner(app_handle, &label, &url, mon, Some(&mid));
    }

    let existing_labels: Vec<String> = app_handle
        .webview_windows()
        .keys()
        .filter(|lbl| is_widgets_window_label(lbl))
        .cloned()
        .collect();
    for lbl in existing_labels {
        if !desired_labels.contains(&lbl) {
            destroy_shell_window(app_handle, &lbl);
        }
    }

    if let Ok(mut g) = WIDGET_WINDOWS_BY_MON.lock() {
        *g = Some(new_mon_map);
    }
    WIDGETS_TARGET_MONITOR.store(entries[primary_entry_idx].1.monitor_index as isize, Ordering::Release);
}

#[tauri::command]
async fn sync_widget_windows(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
) -> Result<(), String> {
    ensure_window_allowed(
        window.label(),
        &["desktop_widgets*", "settings", "main", "notch_*"],
    )?;
    sync_all_widget_windows(&app_handle);
    Ok(())
}

fn current_widgets_monitor_index(app_handle: &tauri::AppHandle) -> usize {
    let tracked = WIDGETS_TARGET_MONITOR.load(Ordering::Acquire);
    if tracked >= 0 {
        return tracked as usize;
    }
    resolve_monitor_by_index(app_handle, None)
        .map(|(_, idx)| idx)
        .unwrap_or(0)
}

fn collect_all_monitor_viewports(app_handle: &tauri::AppHandle) -> Vec<island_themes::MonitorViewport> {
    let entries = collect_all_monitors_with_viewports(app_handle);
    if !entries.is_empty() {
        return entries.into_iter().map(|(_, vp, _)| vp).collect();
    }
    vec![island_themes::MonitorViewport {
        id: "IDX:0".to_string(),
        friendly_name: "Màn hình 1".to_string(),
        x: 0,
        y: 0,
        phys_w: 1920,
        phys_h: 1080,
        scale_factor: 1.0,
        monitor_index: 0,
    }]
}

fn read_enable_island_setting(base_dir: &Path) -> Option<bool> {
    let raw = std::fs::read_to_string(base_dir.join("settings.txt")).ok()?;
    let val: serde_json::Value = serde_json::from_str(raw.trim_start_matches('\u{FEFF}')).ok()?;
    val.get("enableIsland").and_then(|v| v.as_bool())
}

fn write_enable_island_setting(app_handle: &tauri::AppHandle, base_dir: &Path, enabled: bool) {
    let path = base_dir.join("settings.txt");
    let mut obj = match std::fs::read_to_string(&path)
        .ok()
        .and_then(|r| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(r.trim_start_matches('\u{FEFF}')).ok())
    {
        Some(m) => m,
        None => serde_json::Map::new(),
    };
    obj.insert("enableIsland".to_string(), serde_json::Value::Bool(enabled));
    if let Ok(bytes) = serde_json::to_vec_pretty(&obj) {
        let _ = atomic_write_file(&path, &bytes);
    }
    let raw_obj = serde_json::to_string(&obj).unwrap_or_else(|_| "{}".to_string());
    let emit_obj = scrub_settings_value_for_emit(&raw_obj);
    emit_to_allowed_windows(
        app_handle,
        &[
            "main",
            "notch_*",
            "settings",
            "dock",
            "rail",
            "quick_panel",
            "quick_search",
            "overlay_full",
            "desktop_widgets",
            "desktop_widgets_*",
            "scene_strip",
        ],
        "island-settings",
        serde_json::json!({ "settings": emit_obj }),
    );
    emit_file_changed_notification(app_handle, "settings.txt", None);
}

fn read_enable_widgets_setting(base_dir: &Path) -> Option<bool> {
    let raw = std::fs::read_to_string(base_dir.join("settings.txt")).ok()?;
    let val: serde_json::Value = serde_json::from_str(raw.trim_start_matches('\u{FEFF}')).ok()?;
    val.get("enableWidgets").and_then(|v| v.as_bool())
}

fn write_enable_widgets_setting(app_handle: &tauri::AppHandle, base_dir: &Path, enabled: bool) {
    let path = base_dir.join("settings.txt");
    let mut obj = match std::fs::read_to_string(&path)
        .ok()
        .and_then(|r| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(r.trim_start_matches('\u{FEFF}')).ok())
    {
        Some(m) => m,
        None => serde_json::Map::new(),
    };
    obj.insert("enableWidgets".to_string(), serde_json::Value::Bool(enabled));
    if let Ok(bytes) = serde_json::to_vec_pretty(&obj) {
        let _ = atomic_write_file(&path, &bytes);
    }
    let raw_obj = serde_json::to_string(&obj).unwrap_or_else(|_| "{}".to_string());
    let emit_obj = scrub_settings_value_for_emit(&raw_obj);
    emit_to_allowed_windows(
        app_handle,
        &[
            "main",
            "notch_*",
            "settings",
            "dock",
            "rail",
            "quick_panel",
            "quick_search",
            "overlay_full",
            "desktop_widgets",
            "desktop_widgets_*",
            "scene_strip",
        ],
        "island-settings",
        serde_json::json!({ "settings": emit_obj }),
    );
    emit_file_changed_notification(app_handle, "settings.txt", None);
}

fn resolve_monitor_viewport(
    app_handle: &tauri::AppHandle,
    monitor_index: Option<usize>,
) -> island_themes::MonitorViewport {
    let all = collect_all_monitor_viewports(app_handle);
    if let Some(idx) = monitor_index {
        if let Some(found) = all.iter().find(|m| m.monitor_index == idx) {
            return found.clone();
        }
    }
    if let Some((_, prim_idx)) = resolve_monitor_by_index(app_handle, None) {
        if let Some(found) = all.iter().find(|m| m.monitor_index == prim_idx) {
            return found.clone();
        }
    }
    all.into_iter().next().unwrap_or(island_themes::MonitorViewport {
        id: "IDX:0".to_string(),
        friendly_name: "Màn hình 1".to_string(),
        x: 0,
        y: 0,
        phys_w: 1920,
        phys_h: 1080,
        scale_factor: 1.0,
        monitor_index: 0,
    })
}

fn emit_theme_sync_events(
    app_handle: &tauri::AppHandle,
    _base_dir: &Path,
    state: &island_themes::ActiveThemeState,
    include_widgets_file: bool,
) {
    if include_widgets_file {
        let rev = WIDGET_FILE_REV.fetch_add(1, Ordering::SeqCst) + 1;
        emit_file_changed_notification(app_handle, "desktop_widgets.txt", Some(rev));
    }
    emit_to_allowed_windows(
        app_handle,
        &[
            "main",
            "notch_*",
            "settings",
            "desktop_widgets",
            "desktop_widgets_*",
        ],
        "island-theme-applied",
        state,
    );
}

#[tauri::command]
async fn list_theme_packs(
    window: tauri::Window,
) -> Result<Vec<island_themes::ThemePackSummary>, String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "settings", "desktop_widgets*"],
    )?;
    let base_dir = data_base_dir();
    tauri::async_runtime::spawn_blocking(move || island_themes::list_theme_packs(&base_dir))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_active_theme_state(window: tauri::Window) -> Result<island_themes::ActiveThemeState, String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "settings", "desktop_widgets*"],
    )?;
    let base_dir = data_base_dir();
    tauri::async_runtime::spawn_blocking(move || island_themes::load_active_theme_state(&base_dir))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn pick_theme_bg_file(
    window: tauri::Window,
    kind: Option<String>,
) -> Result<Option<String>, String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "settings", "desktop_widgets*"],
    )?;
    let owner_hwnd = window.hwnd().ok().map(|h| h.0 as isize).unwrap_or(0);
    tauri::async_runtime::spawn_blocking(move || {
        // FileOpenDialog requires an STA; do not reuse an arbitrary COM pool thread.
        std::thread::Builder::new().name("island-file-picker".into()).spawn(move || {
            island_wallpaper::pick_theme_background_file_dialog(kind.as_deref(), owner_hwnd)
        }).map_err(|e| e.to_string())?.join()
            .map_err(|_| "Hộp thoại chọn tệp đã dừng bất thường".to_string())?
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn set_theme_pack_media(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    pack_id: String,
    kind: String,
    path: Option<String>,
    target_monitor_ids: Option<Vec<String>>,
) -> Result<island_themes::ActiveThemeState, String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "settings", "desktop_widgets*"],
    )?;
    let base_dir = data_base_dir();
    let base_for_worker = base_dir.clone();
    let state = tauri::async_runtime::spawn_blocking(move || -> Result<island_themes::ActiveThemeState, String> {
        let _prefs = island_themes::set_theme_pack_media_for_monitors(
            &base_for_worker,
            &pack_id,
            &kind,
            path.as_deref(),
            target_monitor_ids.as_deref(),
        )?;
        let cleared = path.as_deref().map(|s| s.trim().is_empty()).unwrap_or(true);
        let mut st = island_themes::load_active_theme_state(&base_for_worker);
        if cleared && kind.trim().eq_ignore_ascii_case("video") {
            let trimmed_pack = pack_id.trim();
            let target_set: std::collections::BTreeSet<String> = target_monitor_ids
                .unwrap_or_default()
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let mut stopped_any = false;
            for (mid, m) in st.monitors.iter_mut() {
                let in_scope = target_set.is_empty() || target_set.contains(mid);
                if in_scope && m.active_pack_id.as_deref() == Some(trimmed_pack) && m.mode == "video" {
                    island_wallpaper::stop_video_wallpaper_for_monitor(mid);
                    m.mode = "static".to_string();
                    m.custom_bg_path = None;
                    m.video_missing = false;
                    m.video_error = None;
                    m.wallpaper_status = island_wallpaper::VideoWallpaperStatus::default();
                    m.status_message = "Đã bỏ video nền riêng của chủ đề đang bật.".to_string();
                    stopped_any = true;
                }
            }
            if stopped_any
                || (target_set.is_empty()
                    && st.active_pack_id.as_deref() == Some(trimmed_pack)
                    && st.mode == "video")
            {
                if !stopped_any {
                    island_wallpaper::stop_video_wallpaper();
                }
                st.mode = "static".to_string();
                st.custom_bg_path = None;
                st.video_missing = false;
                st.video_error = None;
                st.all_wallpaper_statuses = island_wallpaper::get_all_wallpaper_statuses();
                st.wallpaper_status = island_wallpaper::get_wallpaper_status();
                st.status_message = "Đã bỏ video nền riêng của chủ đề đang bật.".to_string();
                if let Ok(bytes) = serde_json::to_vec_pretty(&st) {
                    let _ = atomic_write_file(&base_for_worker.join("theme_state.json"), &bytes);
                }
            }
        }
        Ok(st)
    })
    .await
    .map_err(|e| e.to_string())??;

    emit_theme_sync_events(&app_handle, &base_dir, &state, false);
    Ok(state)
}

#[tauri::command]
async fn get_desktop_icons_visible(window: tauri::Window) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["settings", "desktop_widgets*"])?;
    tauri::async_runtime::spawn_blocking(island_wallpaper::desktop_icons_visible).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn set_desktop_icons_visible(window: tauri::Window, visible: bool) -> Result<bool, String> {
    ensure_window_allowed(window.label(), &["settings", "desktop_widgets*"])?;
    tauri::async_runtime::spawn_blocking(move || island_wallpaper::set_desktop_icons_visible(visible)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn apply_theme_pack(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    pack_id: String,
    mode: Option<String>,
    fit_mode: Option<String>,
    custom_bg_path: Option<String>,
    lock_layout: Option<bool>,
    pause_on_battery: Option<bool>,
    monitor_index: Option<usize>,
    target_monitor_ids: Option<Vec<String>>,
    keep_widgets: Option<bool>,
) -> Result<island_themes::ThemeApplyResult, String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "settings", "desktop_widgets*"],
    )?;
    let keep_w = keep_widgets.unwrap_or(false);
    let base_dir = data_base_dir();
    let all_mons = collect_all_monitor_viewports(&app_handle);
    let vp = if let Some(first_id) = target_monitor_ids.as_ref().and_then(|ids| ids.first()) {
        all_mons
            .iter()
            .find(|m| m.stable_id() == first_id.trim())
            .cloned()
            .unwrap_or_else(|| resolve_monitor_viewport(&app_handle, monitor_index))
    } else {
        resolve_monitor_viewport(&app_handle, monitor_index)
    };
    let prev_enable_widgets = Some(
        read_enable_widgets_setting(&base_dir)
            .unwrap_or_else(|| app_handle.get_webview_window("desktop_widgets").is_some()),
    );
    let prev_widgets_mon = current_widgets_monitor_index(&app_handle);
    let base_for_worker = base_dir.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let _theme_guard = THEME_APPLY_LOCK
            .lock()
            .map_err(|_| "Theme apply lock error")?;
        let _widget_guard = if !keep_w {
            Some(WIDGET_FILE_LOCK.lock().map_err(|_| "Widget data lock error")?)
        } else {
            None
        };
        island_themes::apply_theme_packs_to_monitors_with_options(
            &base_for_worker,
            &pack_id,
            mode.as_deref(),
            fit_mode.as_deref(),
            custom_bg_path.as_deref(),
            lock_layout,
            pause_on_battery,
            prev_enable_widgets,
            prev_widgets_mon,
            vp,
            target_monitor_ids.as_deref(),
            &all_mons,
            keep_w,
        )
    })
    .await
    .map_err(|e| e.to_string())??;

    if !keep_w {
        if prev_enable_widgets != Some(true) {
            write_enable_widgets_setting(&app_handle, &base_dir, true);
        }
        sync_all_widget_windows(&app_handle);
    }
    emit_theme_sync_events(&app_handle, &base_dir, &res.state, !keep_w);
    Ok(res)
}

#[tauri::command]
async fn undo_theme_pack(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    target_monitor_ids: Option<Vec<String>>,
) -> Result<island_themes::ActiveThemeState, String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "settings", "desktop_widgets*"],
    )?;
    let base_dir = data_base_dir();
    let all_mons = collect_all_monitor_viewports(&app_handle);
    let base_for_worker = base_dir.clone();
    let (state, prev_enable_widgets, prev_widgets_mon) =
        tauri::async_runtime::spawn_blocking(move || {
            let _guard = WIDGET_FILE_LOCK.lock().map_err(|_| "Widget data lock error")?;
            island_themes::undo_theme_packs_for_monitors(
                &base_for_worker,
                target_monitor_ids.as_deref(),
                &all_mons,
            )
        })
        .await
        .map_err(|e| e.to_string())??;

    if prev_enable_widgets == Some(false) && state.monitors.is_empty() {
        WIDGETS_TARGET_MONITOR.store(-1, Ordering::Release);
        destroy_all_widget_windows(&app_handle);
        write_enable_widgets_setting(&app_handle, &base_dir, false);
    } else {
        WIDGETS_TARGET_MONITOR.store(prev_widgets_mon as isize, Ordering::Release);
        if prev_enable_widgets == Some(true) && read_enable_widgets_setting(&base_dir) != Some(true) {
            write_enable_widgets_setting(&app_handle, &base_dir, true);
        }
        sync_all_widget_windows(&app_handle);
    }

    emit_theme_sync_events(&app_handle, &base_dir, &state, true);
    Ok(state)
}

#[tauri::command]
fn set_theme_layout_locked(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    locked: bool,
) -> Result<island_themes::ActiveThemeState, String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "settings", "desktop_widgets*"],
    )?;
    let base_dir = data_base_dir();
    let state = island_themes::set_theme_layout_locked(&base_dir, locked)?;
    emit_theme_sync_events(&app_handle, &base_dir, &state, false);
    Ok(state)
}

#[tauri::command]
async fn stop_video_wallpaper(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    monitor_id: Option<String>,
) -> Result<island_themes::ActiveThemeState, String> {
    ensure_window_allowed(
        window.label(),
        &["main", "notch_*", "settings", "desktop_widgets*"],
    )?;
    let base_dir = data_base_dir();
    let base_for_worker = base_dir.clone();
    let state = tauri::async_runtime::spawn_blocking(move || -> Result<island_themes::ActiveThemeState, String> {
        let mut st = island_themes::load_active_theme_state(&base_for_worker);
        if let Some(ref mid) = monitor_id {
            let trimmed = mid.trim();
            island_wallpaper::stop_video_wallpaper_for_monitor(trimmed);
            if let Some(m) = st.monitors.get_mut(trimmed) {
                if m.mode == "video" {
                    m.mode = "static".to_string();
                    m.wallpaper_status = island_wallpaper::VideoWallpaperStatus::default();
                }
            }
            if st.monitor_id == trimmed && st.mode == "video" {
                st.mode = "static".to_string();
            }
        } else {
            island_wallpaper::stop_video_wallpaper();
            for m in st.monitors.values_mut() {
                if m.mode == "video" {
                    m.mode = "static".to_string();
                    m.wallpaper_status = island_wallpaper::VideoWallpaperStatus::default();
                }
            }
            if st.mode == "video" {
                st.mode = "static".to_string();
            }
        }
        st.all_wallpaper_statuses = island_wallpaper::get_all_wallpaper_statuses();
        st.wallpaper_status = island_wallpaper::get_wallpaper_status();
        if let Ok(bytes) = serde_json::to_vec_pretty(&st) {
            let _ = atomic_write_file(&base_for_worker.join("theme_state.json"), &bytes);
        }
        Ok(st)
    })
    .await
    .map_err(|e| e.to_string())??;

    emit_theme_sync_events(&app_handle, &base_dir, &state, false);
    Ok(state)
}

fn setup_system_tray(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle();

    let title_item = MenuItem::with_id(handle, "title", "Nimovay v1.0.3", false, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(handle)?;
    let search_item = MenuItem::with_id(handle, "quick_search", "Quick Search (Ctrl+Space)", true, None::<&str>)?;
    let panel_item = MenuItem::with_id(handle, "quick_panel", "Quick Panel (Ctrl+Alt+C)", true, None::<&str>)?;
    let keep_awake_item = MenuItem::with_id(handle, "keep_awake", "Giữ màn hình sáng: Tắt", true, None::<&str>)?;
    let _ = TRAY_KEEP_AWAKE_ITEM.set(keep_awake_item.clone());
    let awake_handle = handle.clone();
    island_system::set_keep_awake_listener(std::sync::Arc::new(move |st| {
        broadcast_keep_awake_status(&awake_handle, &st);
    }));
    let widgets_item = MenuItem::with_id(handle, "open_widgets", "Thư viện Desktop Widgets...", true, None::<&str>)?;
    let sep_mid = PredefinedMenuItem::separator(handle)?;
    let settings_item = MenuItem::with_id(handle, "settings", "Mở Cài đặt chi tiết...", true, None::<&str>)?;
    let center_item = MenuItem::with_id(handle, "center", "Đưa tai thỏ về giữa màn hình", true, None::<&str>)?;
    let toggle_item = MenuItem::with_id(handle, "toggle", "Ẩn / Hiện tai thỏ", true, None::<&str>)?;
    let recover_item = MenuItem::with_id(handle, "recover", "Khôi phục Taskbar & Cửa sổ", true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(handle)?;
    let quit_item = MenuItem::with_id(handle, "quit", "Thoát Nimovay", true, None::<&str>)?;

    let menu = MenuBuilder::new(handle)
        .items(&[
            &title_item,
            &sep1,
            &search_item,
            &panel_item,
            &keep_awake_item,
            &widgets_item,
            &sep_mid,
            &settings_item,
            &center_item,
            &toggle_item,
            &recover_item,
            &sep2,
            &quit_item,
        ])
        .build()?;

    let icon = if ISLAND_ICON_RGBA_64.len() == 64 * 64 * 4 {
        tauri::image::Image::new(ISLAND_ICON_RGBA_64, 64, 64)
    } else {
        handle.default_window_icon().cloned().ok_or("No default window icon")?
    };

    let _tray = TrayIconBuilder::with_id("island-tray")
        .tooltip("Nimovay — Bấm trái: Cài đặt · Bấm phải: Menu nhanh")
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            match event.id().as_ref() {
                "quick_search" => {
                    let h = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = toggle_overlay_internal(h, "quick_search".into()).await;
                    });
                }
                "quick_panel" => {
                    let h = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = toggle_overlay_internal(h, "quick_panel".into()).await;
                    });
                }
                "keep_awake" => {
                    let st = island_system::toggle_keep_awake();
                    broadcast_keep_awake_status(app, &st);
                }
                "open_widgets" => {
                    let h = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let base_dir = data_base_dir();
                        let had_window = h.get_webview_window("desktop_widgets").is_some();
                        if read_enable_widgets_setting(&base_dir) != Some(true) {
                            write_enable_widgets_setting(&h, &base_dir, true);
                        }
                        sync_all_widget_windows_with_override(&h, Some(true));
                        if !had_window {
                            tokio::time::sleep(Duration::from_millis(400)).await;
                        }
                        emit_to_allowed_windows(
                            &h,
                            &["desktop_widgets"],
                            "island-open-widget-gallery",
                            true,
                        );
                    });
                }
                "settings" => {
                    let h = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = open_settings_window_inner(&h).await;
                    });
                }
                "center" => {
                    let _ = center_top_window_inner(app);
                }
                "toggle" => {
                    let vis = !ISLAND_VISIBLE.load(Ordering::Acquire);
                    apply_island_visible(app, vis);
                    let h = app.clone();
                    tauri::async_runtime::spawn(async move {
                        write_enable_island_setting(&h, &data_base_dir(), vis);
                    });
                }
                "recover" => {
                    TASKBAR_DESIRED_MODE.store(0, Ordering::Relaxed);
                    TASKBAR_HIDE_RECONCILE_DIRTY.store(false, Ordering::Relaxed);
                    island_shell::restore_taskbar();
                    post_sync_tb_hook();
                    emit_to_allowed_windows(
                        app,
                        &["settings", "main"],
                        "island-taskbar-hide-status",
                        island_shell::get_taskbar_hide_status(),
                    );
                    let _ = island_taskbar_glass::restore_all();
                    TASKBAR_GLASS_ACTIVE.store(false, Ordering::Relaxed);
                    island_shell::scene_unpark_all();
                    island_system::restore_brightness();
                }
                "quit" => {
                    APP_EXITING.store(true, Ordering::SeqCst);
                    island_wallpaper::set_app_exiting(true);
                    let app_exit = app.clone();
                    std::thread::Builder::new()
                        .name("island-tray-exit".into())
                        .spawn(move || {
                            run_shutdown_once();
                            app_exit.exit(0);
                        })
                        .ok();
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let h = tray.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    let _ = open_settings_window_inner(&h).await;
                });
            }
        })
        .build(app)?;

    Ok(())
}

const HOTKEY_SPECS: [(i32, bool, u32, u32); 14] = [
    (1, false, 0x0001, 0x20),        // Alt+Space
    (2, false, 0x0002 | 0x0004, 0x41), // Ctrl+Shift+A
    (3, false, 0x0001, 0x53),        // Alt+S
    (4, false, 0x0001, 0x43),        // Alt+C
    (5, false, 0x0002 | 0x0001, 0x4E), // Ctrl+Alt+N
    (6, false, 0x0002, 0x20),        // Ctrl+Space
    (7, false, 0x0002 | 0x0004, 0x20), // Ctrl+Shift+Space
    (8, false, 0x0002, 0x26),        // Ctrl+Up
    (9, false, 0x0002 | 0x0001, 0x43), // Ctrl+Alt+C
    (10, true, 0x0001, 0xC0),        // Alt+`
    (11, true, 0x0001 | 0x0004, 0xC0), // Alt+Shift+`
    (12, true, 0x0002 | 0x0001, 0x48), // Ctrl+Alt+H
    (13, true, 0x0002 | 0x0001, 0x4D), // Ctrl+Alt+M
    (14, true, 0x0002 | 0x0001, 0x51), // Ctrl+Alt+Q
];

static WIN_EVENTS_CTX: OnceLock<(tauri::AppHandle, isize)> = OnceLock::new();

fn dispatch_hotkey_id(app: &tauri::AppHandle, own_hwnd: isize, id: i32) {
    if !HOTKEYS_ENABLED.load(Ordering::Acquire) {
        return;
    }
    if id >= 10 && !MAC_SHORTCUTS_ENABLED.load(Ordering::Acquire) {
        return;
    }
    let own_pid = std::process::id();
    match id {
        1 | 2 => {
            if !ISLAND_VISIBLE.load(Ordering::Acquire) {
                return;
            }
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                enforce_window_click_through(&w, false);
                let _ = w.set_focus();
            }
            emit_to_allowed_windows(
                app,
                &["main", "notch_*"],
                "island-hotkey",
                serde_json::json!({ "action": "open_ai" }),
            );
        }
        3 => {
            if !ISLAND_VISIBLE.load(Ordering::Acquire) {
                return;
            }
            let mut own_cap: Vec<isize> = vec![own_hwnd];
            // Do not hold ACTIVE_NOTCHES while hwnd() waits for the UI thread.
            let notches = ACTIVE_NOTCHES.lock().map(|n| n.clone()).unwrap_or_default();
            for n in &notches {
                if let Some(w) = app.get_webview_window(&n.label) {
                    if let Ok(h) = w.hwnd() {
                        own_cap.push(h.0 as isize);
                    }
                }
            }
            if let Ok(att) = capture_foreground_window_png(&own_cap) {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    enforce_window_click_through(&w, false);
                    let _ = w.set_focus();
                }
                emit_to_allowed_windows(
                    app,
                    &["main", "notch_*"],
                    "island-hotkey",
                    serde_json::json!({
                        "action": "capture_to_ai",
                        "attachment": att
                    }),
                );
            }
        }
        4 => {
            island_colorpick::start(app.clone());
        }
        5 => {
            if !ISLAND_VISIBLE.load(Ordering::Acquire) {
                return;
            }
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                enforce_window_click_through(&w, false);
                let _ = w.set_focus();
            }
            emit_to_allowed_windows(
                app,
                &["main", "notch_*"],
                "island-hotkey",
                serde_json::json!({ "action": "quick_todo" }),
            );
        }
        6 => trigger_hot_action(app, "quick_search"),
        7 => trigger_hot_action(app, "app_grid"),
        8 => trigger_hot_action(app, "overview"),
        9 => trigger_hot_action(app, "quick_panel"),
        10 => {
            island_shell::cycle_same_app_windows(own_pid, false);
        }
        11 => {
            island_shell::cycle_same_app_windows(own_pid, true);
        }
        12 => {
            island_shell::hide_foreground_app(own_pid);
        }
        13 => {
            island_shell::minimize_foreground_window(own_pid);
        }
        14 => {
            island_shell::quit_foreground_app(own_pid);
        }
        _ => {}
    }
}

fn resync_registered_hotkeys(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
    };
    unsafe {
        for &(id, _, _, _) in &HOTKEY_SPECS {
            let _ = UnregisterHotKey(Some(hwnd), id);
        }
        let global_on = HOTKEYS_ENABLED.load(Ordering::Acquire);
        let mac_on = MAC_SHORTCUTS_ENABLED.load(Ordering::Acquire);
        let mut mask = 0u32;
        if global_on {
            for &(id, is_mac, mods, vk) in &HOTKEY_SPECS {
                if !is_mac || mac_on {
                    if RegisterHotKey(Some(hwnd), id, HOT_KEY_MODIFIERS(mods) | MOD_NOREPEAT, vk)
                        .is_ok()
                    {
                        mask |= 1u32 << ((id - 1) as u32);
                    }
                }
            }
        }
        REGISTERED_HOTKEYS_MASK.store(mask, Ordering::Release);
    }
}

fn schedule_post_wake_recovery(settle_ms: u64) {
    let now_ms = current_epoch_ms();
    island_shell::mark_display_wake_event();
    TOPOLOGY_SETTLE_UNTIL_MS.store(now_ms.saturating_add(settle_ms), Ordering::Release);
    POST_WAKE_NEXT_MS.store(now_ms.saturating_add(settle_ms), Ordering::Release);
    POST_WAKE_RECOVERY_STAGE.store(1, Ordering::Release);
}

fn reposition_shell_and_notches(h_topo: &tauri::AppHandle) {
    let deck_scope = DECK_MONITOR_SCOPE
        .lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| "primary".to_string());
    if let Some(prim) = h_topo
        .get_webview_window("main")
        .and_then(|w| w.primary_monitor().ok().flatten())
    {
        if let Some(dock_w) = h_topo.get_webview_window("dock") {
            let deck_m = resolve_deck_target_monitor(h_topo, Some(&deck_scope), &prim);
            position_shell_window(&dock_w, "dock", &deck_m);
        }
        for slbl in ["rail", "scene_strip"] {
            if let Some(sw) = h_topo.get_webview_window(slbl) {
                position_shell_window(&sw, slbl, &prim);
            }
        }
    }
    let h_notches = h_topo.clone();
    tauri::async_runtime::spawn(async move {
        if ALL_MONITORS_MODE.load(Ordering::Acquire) {
            let st = h_notches.state::<AppSharedState>();
            let _ = set_notch_monitors_inner(h_notches.clone(), st, true, None, None).await;
        } else {
            let cur_geo = ACTIVE_NOTCHES
                .lock()
                .ok()
                .and_then(|l| l.first().map(|n| n.geo));
            let tx = cur_geo.map(|g| g.x as i32);
            let ty = cur_geo.map(|g| g.y as i32);
            let st = h_notches.state::<AppSharedState>();
            let _ = set_notch_monitors_inner(h_notches.clone(), st, false, tx, ty).await;
        }
    });
}

fn emit_power_wake_async(reason: &'static str) {
    if let Some((app, _)) = WIN_EVENTS_CTX.get() {
        let app_c = app.clone();
        tauri::async_runtime::spawn(async move {
            island_music::on_power_wake();
            island_calendar::spawn_google_calendar_auto_sync(app_c.clone());
            emit_to_allowed_windows(
                &app_c,
                &["main", "notch_*", "desktop_widgets", "desktop_widgets_*"],
                "island-power-wake",
                serde_json::json!({ "reason": reason }),
            );
        });
    }
}

fn handle_console_display_power(guid: windows::core::GUID, data: &[u8]) -> bool {
    if guid != CONSOLE_DISPLAY_STATE_GUID || data.len() < 4 {
        return false;
    }
    let mode = u32::from_le_bytes(data[..4].try_into().unwrap());
    if mode > 2 {
        return false;
    }
    let is_off = mode == 0;
    let was_off = DISPLAY_POWER_OFF.swap(is_off, Ordering::Release);
    island_wallpaper::set_display_power_off(is_off);
    if !is_off {
        TOPOLOGY_DIRTY.store(true, Ordering::Release);
        TASKBAR_GLASS_DIRTY.store(true, Ordering::Relaxed);
        TASKBAR_GLASS_SHELL_DIRTY.store(true, Ordering::Relaxed);
        if is_taskbar_hide_desired() {
            TASKBAR_HIDE_RECONCILE_DIRTY.store(true, Ordering::Relaxed);
        }
        if was_off {
            schedule_post_wake_recovery(700);
        }
        return was_off;
    }
    false
}

unsafe extern "system" fn win_events_wnd_proc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wp: windows::Win32::Foundation::WPARAM,
    lp: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::Foundation::LRESULT;
    use windows::Win32::UI::WindowsAndMessaging::{
        DefWindowProcW, PBT_APMPOWERSTATUSCHANGE, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, WM_CLIPBOARDUPDATE, WM_DISPLAYCHANGE,
        WM_DPICHANGED, WM_DWMCOMPOSITIONCHANGED, WM_HOTKEY, WM_POWERBROADCAST, WM_SETTINGCHANGE,
    };
    let tb_created = WM_TASKBAR_CREATED.load(Ordering::Relaxed);
    if tb_created != 0 && msg == tb_created {
        TASKBAR_GLASS_DIRTY.store(true, Ordering::Relaxed);
        TASKBAR_GLASS_SHELL_DIRTY.store(true, Ordering::Relaxed);
        if is_taskbar_hide_desired() {
            TASKBAR_HIDE_RECONCILE_DIRTY.store(true, Ordering::Relaxed);
        }
        return LRESULT(0);
    }
    match msg {
        WM_CLIPBOARDUPDATE => {
            CLIPBOARD_EVENT_SEQ.fetch_add(1, Ordering::Release);
            notify_telemetry_wake();
            LRESULT(0)
        }
        WM_DWMCOMPOSITIONCHANGED => {
            TASKBAR_GLASS_DIRTY.store(true, Ordering::Relaxed);
            TASKBAR_GLASS_SHELL_DIRTY.store(true, Ordering::Relaxed);
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
            TOPOLOGY_DIRTY.store(true, Ordering::Release);
            TASKBAR_GLASS_DIRTY.store(true, Ordering::Relaxed);
            TASKBAR_GLASS_SHELL_DIRTY.store(true, Ordering::Relaxed);
            if matches!(msg, WM_DISPLAYCHANGE | WM_DPICHANGED) {
                if !DISPLAY_POWER_OFF.load(Ordering::Acquire) {
                    schedule_post_wake_recovery(650);
                }
                if is_taskbar_hide_desired() {
                    TASKBAR_HIDE_RECONCILE_DIRTY.store(true, Ordering::Relaxed);
                }
            }
            LRESULT(0)
        }
        WM_POWERBROADCAST if wp.0 == windows::Win32::UI::WindowsAndMessaging::PBT_POWERSETTINGCHANGE as usize => {
            if lp.0 != 0 {
                let event=unsafe { &*(lp.0 as *const windows::Win32::System::Power::POWERBROADCAST_SETTING) };
                if event.PowerSetting==CONSOLE_DISPLAY_STATE_GUID && event.DataLength>=4 {
                    let data=unsafe { std::slice::from_raw_parts(event.Data.as_ptr(),4) };
                    if handle_console_display_power(event.PowerSetting,data) {
                        emit_power_wake_async("display_on");
                    }
                }
            }
            LRESULT(1)
        }
        WM_POWERBROADCAST if wp.0 == PBT_APMPOWERSTATUSCHANGE as usize => {
            POWER_DIRTY.store(true, Ordering::Release);
            TASKBAR_GLASS_DIRTY.store(true, Ordering::Relaxed);
            LRESULT(1)
        }
        WM_POWERBROADCAST => {
            if matches!(wp.0 as u32, PBT_APMRESUMESUSPEND | PBT_APMRESUMEAUTOMATIC) {
                DISPLAY_POWER_OFF.store(false, Ordering::Release);
                island_wallpaper::set_display_power_off(false);
                schedule_post_wake_recovery(800);
                if is_taskbar_hide_desired() {
                    TASKBAR_HIDE_RECONCILE_DIRTY.store(true, Ordering::Relaxed);
                }
                emit_power_wake_async("system_resume");
            }
            TOPOLOGY_DIRTY.store(true, Ordering::Release);
            TASKBAR_GLASS_DIRTY.store(true, Ordering::Relaxed);
            TASKBAR_GLASS_SHELL_DIRTY.store(true, Ordering::Relaxed);
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
        WM_HOTKEY => {
            let id = wp.0 as i32;
            if let Some((app, own_hwnd)) = WIN_EVENTS_CTX.get() {
                let app_c = app.clone();
                let own_c = *own_hwnd;
                tauri::async_runtime::spawn_blocking(move || {
                    dispatch_hotkey_id(&app_c, own_c, id);
                });
            }
            LRESULT(0)
        }
        WM_APP_RESYNC_HOTKEYS => {
            resync_registered_hotkeys(hwnd);
            LRESULT(0)
        }
        WM_APP_SYNC_TB_HOOK => {
            island_shell::sync_tb_enforcer_on_win_events_thread(
                island_shell::desired_tb_enforcer_pid(),
            );
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

unsafe extern "system" fn win_event_hook_proc(
    _hook: windows::Win32::UI::Accessibility::HWINEVENTHOOK,
    event: u32,
    hwnd: windows::Win32::Foundation::HWND,
    idobject: i32,
    idchild: i32,
    _ideventthread: u32,
    _dwmseventtime: u32,
) {
    use windows::Win32::UI::WindowsAndMessaging::{EVENT_OBJECT_CREATE, EVENT_OBJECT_SHOW};
    if !hwnd.0.is_null() {
        if event < 0x8000 || (idobject == 0 && idchild == 0) {
            WINDOW_EVENT_DIRTY.store(true, Ordering::Release);
            if (event == EVENT_OBJECT_CREATE || event == EVENT_OBJECT_SHOW)
                && idobject == 0
                && idchild == 0
            {
                TASKBAR_GLASS_DIRTY.store(true, Ordering::Relaxed);
                let mut cls = [0u16; 64];
                let len = unsafe { GetClassNameW(hwnd, &mut cls) };
                if len > 0 {
                    let cls_name = String::from_utf16_lossy(&cls[..len as usize]);
                    if matches!(
                        cls_name.as_str(),
                        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "XamlExplorerHostIslandWindow"
                    ) {
                        TASKBAR_GLASS_SHELL_DIRTY.store(true, Ordering::Relaxed);
                    }
                }
            }
        }
    }
}

fn spawn_win_events_thread(app: tauri::AppHandle, own_hwnd: isize) {
    let _ = WIN_EVENTS_CTX.set((app, own_hwnd));
    let _ = std::thread::Builder::new()
        .name("island-win-events".into())
        .spawn(|| {
            use windows::core::w;
            use windows::Win32::System::DataExchange::{
                AddClipboardFormatListener, RemoveClipboardFormatListener,
            };
            use windows::Win32::System::LibraryLoader::GetModuleHandleW;
            use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
            use windows::Win32::UI::Input::KeyboardAndMouse::UnregisterHotKey;
            use windows::Win32::UI::WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, DispatchMessageW, EVENT_OBJECT_CLOAKED,
                EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_SHOW,
                EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
                EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND, GetMessageW, HWND_MESSAGE,
                MSG, RegisterClassExW, RegisterWindowMessageW, TranslateMessage, WINDOW_EX_STYLE,
                WINDOW_STYLE, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WNDCLASSEXW,
                WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
            };
            unsafe {
                WIN_EVENTS_TID.store(
                    windows::Win32::System::Threading::GetCurrentThreadId(),
                    Ordering::Release,
                );
                let Ok(hi) = GetModuleHandleW(None) else {
                    HOTKEYS_READY.store(true, Ordering::Release);
                    WIN_EVENTS_TID.store(0, Ordering::Release);
                    return;
                };
                WM_TASKBAR_CREATED.store(
                    RegisterWindowMessageW(w!("TaskbarCreated")),
                    Ordering::Relaxed,
                );
                let class_name = w!("IslandWinEventHost");
                let wc = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(win_events_wnd_proc),
                    hInstance: hi.into(),
                    lpszClassName: class_name,
                    ..Default::default()
                };
                RegisterClassExW(&wc);

                let Ok(msg_hwnd) = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    class_name,
                    w!("IslandWinEventHost"),
                    WINDOW_STYLE(0),
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    Some(hi.into()),
                    None,
                ) else {
                    HOTKEYS_READY.store(true, Ordering::Release);
                    WIN_EVENTS_TID.store(0, Ordering::Release);
                    return;
                };

                // Sibling non-visible top-level listener receives OS broadcast messages (display/power/setting).
                let bcast_hwnd = CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                    class_name,
                    w!("IslandBroadcastEventHost"),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    Some(hi.into()),
                    None,
                )
                .ok();

                // Display sleep does not necessarily suspend Windows or change monitor topology.
                let display_power_notify=bcast_hwnd.and_then(|hwnd|
                    windows::Win32::System::Power::RegisterPowerSettingNotification(
                        windows::Win32::Foundation::HANDLE(hwnd.0), &CONSOLE_DISPLAY_STATE_GUID,
                        windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_WINDOW_HANDLE).ok());

                WIN_EVENTS_HWND.store(msg_hwnd.0 as isize, Ordering::Release);
                let clip_ok = AddClipboardFormatListener(msg_hwnd).is_ok();
                resync_registered_hotkeys(msg_hwnd);
                HOTKEYS_READY.store(true, Ordering::Release);

                let hook_flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
                let hook_ranges = [
                    (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
                    (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
                    (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
                    (EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY),
                    (EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE),
                    (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
                ];
                let mut hooks: Vec<HWINEVENTHOOK> = Vec::with_capacity(hook_ranges.len());
                for (lo, hi_ev) in hook_ranges {
                    let h = SetWinEventHook(
                        lo,
                        hi_ev,
                        None,
                        Some(win_event_hook_proc),
                        0,
                        0,
                        hook_flags,
                    );
                    if !h.is_invalid() {
                        hooks.push(h);
                    }
                }

                let mut msg = MSG::default();
                while !APP_EXITING.load(Ordering::Acquire)
                    && GetMessageW(&mut msg, None, 0, 0).0 > 0
                {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                WIN_EVENTS_TID.store(0, Ordering::Release);
                island_shell::remove_tb_enforcer_on_win_events_thread();
                for h in hooks {
                    let _ = UnhookWinEvent(h);
                }
                for &(id, _, _, _) in &HOTKEY_SPECS {
                    let _ = UnregisterHotKey(Some(msg_hwnd), id);
                }
                if clip_ok {
                    let _ = RemoveClipboardFormatListener(msg_hwnd);
                }
                WIN_EVENTS_HWND.store(0, Ordering::Release);
                if let Some(handle)=display_power_notify {
                    let _=windows::Win32::System::Power::UnregisterPowerSettingNotification(handle);
                }
                if let Some(bh) = bcast_hwnd {
                    let _ = DestroyWindow(bh);
                }
                let _ = DestroyWindow(msg_hwnd);
            }
        });
}

fn next_high_system_load_state(
    cpu_pct: u8,
    ram_pct: u8,
    currently_high: bool,
    high_streak: u8,
) -> (bool, u8) {
    if ram_pct >= 92 {
        return (true, high_streak.saturating_add(1).min(10));
    }
    if cpu_pct >= 85 {
        let streak = high_streak.saturating_add(1).min(10);
        return (currently_high || streak >= 2, streak);
    }
    if currently_high && cpu_pct < 70 && ram_pct < 86 {
        return (false, 0);
    }
    (currently_high, 0)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    kill_previous_island_instances();
    restore_shelf_paths_once();

    // Tối ưu hoá cờ khởi chạy WebView2 để giảm tối đa RAM & CPU nền của Chromium mà vẫn mượt mà 100%
    unsafe {
        if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
            std::env::set_var(
                "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                concat!(
                    "--renderer-process-limit=3 ",
                    "--js-flags=--max-old-space-size=256 ",
                    "--disk-cache-size=16777216 ",
                    "--media-cache-size=16777216 ",
                    "--disable-features=msWebOOUI,msPdfOOUI,Translate,AutofillServerCommunication,OptimizationHints,MediaRouter,DialMediaRouteProvider,SpareRendererForSitePerProcess,BackForwardCache ",
                    "--disable-background-networking ",
                    "--disable-component-update ",
                    "--disable-sync ",
                    "--disable-extensions ",
                    "--disable-default-apps ",
                    "--disable-domain-reliability ",
                    "--disable-speech-api ",
                    "--no-pings"
                ),
            );
        }
    }

    let (init_vol_pct, init_vol_muted) = (50u8, false);
    let media_arc = Arc::new(Mutex::new(MediaInfo::default()));
    let media_updated_arc = Arc::new(Mutex::new(None::<Instant>));
    let hw_arc = Arc::new(Mutex::new(HardwareTick {
        battery_pct: 100,
        volume_pct: init_vol_pct,
        volume_muted: init_vol_muted,
        ..Default::default()
    }));
    let bounds_arc = Arc::new(Mutex::new(HashMap::<String, NotchBounds>::new()));
    let dropped_arc = Arc::new(Mutex::new(Vec::<DroppedFileItem>::new()));
    let (media_tx, media_rx) = mpsc::channel::<MediaCmd>();

    // 1. Spawn dedicated MTA thread for Windows Media Control (GSMTC) + WASAPI Real-Time Audio Peak
    let media_for_worker = media_arc.clone();
    let media_updated_for_worker = media_updated_arc.clone();
    std::thread::spawn(move || {
        let mut manager_opt: Option<GlobalSystemMediaTransportControlsSessionManager> = None;
        let mut thumb_cache: Option<(String, String)> = None;
        let mut meta_cache = CachedSongMeta::default();
        let mut tracker: Option<TimelineTracker> = None;
        let mut is_currently_playing = false;
        let mut has_active_session = false;
        let mut cached_meter: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut meter_opened_at: Option<Instant> = None;
        let mut prev_media_sig = (false, false, String::new(), String::new(), String::new());
        let mut prev_pos_clock: Option<(Instant, f64, bool)> = None;

        let publish_media =
            |info: MediaInfo,
             prev_sig: &mut (bool, bool, String, String, String),
             pos_clock: &mut Option<(Instant, f64, bool)>| {
                let sig = (
                    info.has_session,
                    info.playing,
                    info.title.clone(),
                    info.artist.clone(),
                    info.album.clone(),
                );
                let sig_changed = sig != *prev_sig;
                if sig_changed && info.has_session && info.playing {
                    SYSTEM_MEDIA_LAST_ACTIVE_MS.store(current_epoch_ms(), Ordering::Release);
                }
                let seek_jumped = if !sig_changed && info.has_session {
                    if let Some((prev_at, prev_pos, was_playing)) = *pos_clock {
                        let expected = if was_playing {
                            prev_pos + prev_at.elapsed().as_secs_f64()
                        } else {
                            prev_pos
                        };
                        (info.position_secs - expected).abs() > 1.5
                    } else {
                        false
                    }
                } else {
                    false
                };
                *pos_clock = if info.has_session {
                    Some((Instant::now(), info.position_secs, info.playing))
                } else {
                    None
                };
                if sig_changed || seek_jumped {
                    if let Some(app) = MEDIA_APP_HANDLE.get() {
                        *prev_sig = sig;
                        emit_to_allowed_windows(
                            app,
                            &[
                                "main",
                                "notch_*",
                                "desktop_widgets",
                                "desktop_widgets_*",
                            ],
                            "island-media-updated",
                            serde_json::json!({
                                "has_session": info.has_session,
                                "playing": info.playing,
                                "title": info.title,
                                "artist": info.artist,
                                "album": info.album,
                                "source_app": info.source_app,
                                "position_secs": info.position_secs,
                                "duration_secs": info.duration_secs,
                            }),
                        );
                    }
                }
                if let Ok(mut u) = media_updated_for_worker.lock() {
                    *u = Some(Instant::now());
                }
                if let Ok(mut g) = media_for_worker.lock() {
                    *g = info;
                }
            };

        loop {
            if APP_EXITING.load(Ordering::Acquire) {
                break;
            }
            if manager_opt.is_none() {
                manager_opt = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                    .ok()
                    .and_then(|op| join_async_timeout(op, 1200));
            }

            let fs_now = FULLSCREEN_HIDDEN.load(Ordering::Relaxed);
            let wait_ms = if fs_now {
                3000
            } else if is_currently_playing {
                320
            } else if has_active_session {
                1500
            } else {
                3000
            };
            if let Ok(cmd) = media_rx.recv_timeout(Duration::from_millis(wait_ms)) {
                if let Some(ref mgr) = manager_opt {
                    match cmd {
                        MediaCmd::Action(act, pos) => {
                            execute_media_cmd_on_mta(mgr, &act, pos);
                            if act == "seek" {
                                if let (Some(t), Some(p)) = (&mut tracker, pos) {
                                    let target_p = p.max(0.0);
                                    let now_ut = current_windows_universal_ticks();
                                    let cur_ut_delta = if t.raw_last_updated > 0 && now_ut >= t.raw_last_updated {
                                        ((now_ut - t.raw_last_updated) as f64) / 10_000_000.0
                                    } else {
                                        0.0
                                    };
                                    let cur_base = (t.raw_pos_ticks as f64) / 10_000_000.0;
                                    t.pause_offset_secs = (cur_base + cur_ut_delta) - target_p;
                                    t.last_playing_pos_secs = target_p;
                                    t.recorded_at = Instant::now();
                                }
                            } else if act == "next" || act == "prev" {
                                tracker = None;
                                meta_cache.title.clear();
                            }
                            std::thread::sleep(Duration::from_millis(160));
                        }
                    }
                    let peak = read_system_audio_peak_cached(&mut cached_meter, &mut meter_opened_at);
                    let info = fetch_media_on_mta_thread(
                        mgr,
                        &mut thumb_cache,
                        &mut meta_cache,
                        &mut tracker,
                        peak,
                    );
                    is_currently_playing = info.playing;
                    has_active_session = info.has_session;
                    publish_media(info, &mut prev_media_sig, &mut prev_pos_clock);
                }
                continue;
            }

            if let Some(ref mgr) = manager_opt {
                let peak = if is_currently_playing && !fs_now {
                    read_system_audio_peak_cached(&mut cached_meter, &mut meter_opened_at)
                } else {
                    0.0
                };
                let info = fetch_media_on_mta_thread(
                    mgr,
                    &mut thumb_cache,
                    &mut meta_cache,
                    &mut tracker,
                    peak,
                );
                is_currently_playing = info.playing;
                has_active_session = info.has_session;
                publish_media(info, &mut prev_media_sig, &mut prev_pos_clock);
            }
        }
    });

    let bounds_for_cursor = bounds_arc.clone();
    let hw_for_cursor = hw_arc.clone();
    let _hw_for_drop = hw_arc.clone();
    let _dropped_for_event = dropped_arc.clone();
    let _bounds_for_drop = bounds_arc.clone();

    let shared_state = AppSharedState {
        media: media_arc,
        media_updated_at: media_updated_arc,
        hw: hw_arc,
        bounds: bounds_arc,
        dropped_files: dropped_arc,
        media_tx: Mutex::new(media_tx),
    };

    let app = tauri::Builder::default()
        .manage(shared_state)
        .setup(move |app| {
            let _ = MEDIA_APP_HANDLE.set(app.handle().clone());
            let base_dir = data_base_dir();
            let _ = recover_interrupted_backup_if_needed(APP_DATA_DIR.get_or_init(resolve_app_data_dir));
            let _ = island_updater::check_startup_recovery(&base_dir);
            island_shell::recover_leftover_taskbar(&base_dir);
            let resource_dir = app.path().resource_dir().unwrap_or_else(|_| base_dir.clone());
            island_taskbar_glass::init(base_dir.clone(), resource_dir);
            island_taskbar_glass::recover_leftover(&base_dir);
            island_shell::recover_leftover_scene(&base_dir);
            reconcile_autostart_on_boot(&base_dir);
            let _ = island_themes::ensure_builtin_theme_packs(&base_dir);
            island_search::init_clip_store(base_dir.clone());
            island_audio::start_loopback();
            island_calendar::start_google_calendar_auto_sync_loop(app.handle().clone());

            let _ = setup_system_tray(app);
            let start_island_vis = read_enable_island_setting(&base_dir) != Some(false);
            ISLAND_VISIBLE.store(start_island_vis, Ordering::Release);
            if let Some(window) = app.get_webview_window("main") {
                apply_island_icon(&window);
                apply_webview_memory_level(
                    &window,
                    !start_island_vis && AUTO_TRIM_MEMORY.load(Ordering::Relaxed),
                );
                let start_mon = window
                    .primary_monitor()
                    .ok()
                    .flatten()
                    .or_else(|| window.current_monitor().ok().flatten());
                if let Some(monitor) = start_mon {
                    apply_monitor_to_main(&window, &monitor);
                }
                enforce_window_click_through(&window, true);
                if !start_island_vis {
                    let _ = window.hide();
                }
                let own_hwnd: isize = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
                let app_for_thread = app.handle().clone();

                setup_notch_window_events(&window, app.handle());
                spawn_win_events_thread(app.handle().clone(), own_hwnd);
                island_dlwatch::spawn(app.handle().clone());
                island_devices::spawn(app.handle().clone());
                {
                    let startup_state = island_themes::load_active_theme_state(&base_dir);
                    if startup_state.active_pack_id.is_some() {
                        WIDGETS_TARGET_MONITOR
                            .store(startup_state.monitor_index as isize, Ordering::Release);
                    }
                    let has_any_video = startup_state.mode == "video"
                        || startup_state.monitors.values().any(|m| m.mode == "video");
                    let startup_mons = collect_all_monitor_viewports(app.handle());
                    let startup_dir = base_dir.clone();
                    let startup_app = app.handle().clone();
                    std::thread::Builder::new()
                        .name("island-theme-startup".into())
                        .spawn(move || {
                            if has_any_video {
                                if let Some(st) =
                                    island_themes::restore_theme_on_startup(&startup_dir, &startup_mons)
                                {
                                    emit_to_allowed_windows(
                                        &startup_app,
                                        &[
                                            "main",
                                            "notch_*",
                                            "settings",
                                            "desktop_widgets",
                                            "desktop_widgets_*",
                                        ],
                                        "island-theme-applied",
                                        &st,
                                    );
                                }
                            } else {
                                let _ = island_themes::reconcile_monitors(&startup_dir, &startup_mons);
                            }
                            sync_all_widget_windows(&startup_app);
                        })
                        .ok();
                }

                // 1B. Dedicated slow-telemetry & clipboard thread (COM/WinRT/WLAN/Registry/WIC isolated from 16ms mouse loop)
                let slow_tel_arc = Arc::new(Mutex::new(SlowTelemetry {
                    bright_pct: 100,
                    ..Default::default()
                }));
                {
                    let app_tel = app.handle().clone();
                    let slow_tel_bg = slow_tel_arc.clone();
                    std::thread::Builder::new()
                        .name("island-telemetry".into())
                        .spawn(move || {
                            let _com_tel = unsafe {
                                windows::Win32::System::Com::CoInitializeEx(
                                    None,
                                    windows::Win32::System::Com::COINIT_MULTITHREADED,
                                )
                                .is_ok()
                            };
                            let mut sys_metrics = SystemMetricsTracker::new();
                            let mut priv_watcher = island_privacy::PrivacyWatcher::new();
                            let mut prev_clip_seq: u32 = unsafe { GetClipboardSequenceNumber() };
                            let mut seen_clip_event_seq: u64 =
                                CLIPBOARD_EVENT_SEQ.load(Ordering::Acquire);
                            let mut last_clip_text = String::new();
                            let mut last_clip_img_id = String::new();

                            let mut cur_sys = sys_metrics.sample();
                            let mut cur_out = island_audio::current_output_name();
                            let mut cur_bright = island_system::latest_brightness_cached();
                            let mut cur_priv;
                            let mut cur_wifi = island_system::current_wifi_link();
                            let mut last_sys_sample = Instant::now();
                            let mut last_wifi_sample = Instant::now();
                            let mut was_fs = false;
                            let mut first_tel_tick = true;
                            let mut high_load_active = false;
                            let mut high_load_streak = 0u8;

                            loop {
                                if APP_EXITING.load(Ordering::Acquire) {
                                    break;
                                }
                                let fs_now = FULLSCREEN_HIDDEN.load(Ordering::Relaxed);
                                let idle_now = user_idle_ms() > 3_000;
                                if first_tel_tick {
                                    first_tel_tick = false;
                                } else {
                                    let wait_dur = if fs_now {
                                        Duration::from_millis(2000)
                                    } else if idle_now {
                                        Duration::from_millis(3000)
                                    } else {
                                        Duration::from_millis(500)
                                    };
                                    let (lock, cv) = TELEMETRY_WAKE
                                        .get_or_init(|| (Mutex::new(0), Condvar::new()));
                                    let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                                    if CLIPBOARD_EVENT_SEQ.load(Ordering::Acquire)
                                        == seen_clip_event_seq
                                        && FULLSCREEN_HIDDEN.load(Ordering::Relaxed) == fs_now
                                        && !APP_EXITING.load(Ordering::Acquire)
                                    {
                                        let _ = cv
                                            .wait_timeout(guard, wait_dur)
                                            .unwrap_or_else(|e| e.into_inner());
                                    }
                                }

                                if APP_EXITING.load(Ordering::Acquire) {
                                    break;
                                }
                                if FULLSCREEN_HIDDEN.load(Ordering::Relaxed) {
                                    was_fs = true;
                                    continue;
                                }
                                let just_resumed = was_fs;
                                was_fs = false;

                                let cur_clip_event_seq = CLIPBOARD_EVENT_SEQ.load(Ordering::Acquire);
                                if cur_clip_event_seq != seen_clip_event_seq {
                                    seen_clip_event_seq = cur_clip_event_seq;
                                    if CLIPBOARD_MONITOR_ENABLED.load(Ordering::Relaxed) {
                                        let cur_seq = unsafe { GetClipboardSequenceNumber() };
                                        if cur_seq != 0 && cur_seq != prev_clip_seq {
                                            prev_clip_seq = cur_seq;
                                            if let Some(cap) = island_search::read_clipboard_item() {
                                                match cap {
                                                    island_search::ClipboardCapture::Text(clip_txt) => {
                                                        if clip_txt != last_clip_text {
                                                            last_clip_text = clip_txt.clone();
                                                            emit_to_allowed_windows(
                                                                &app_tel,
                                                                &["main", "notch_*"],
                                                                "island-clipboard",
                                                                serde_json::json!({
                                                                    "text": clip_txt,
                                                                    "time": chrono_or_simple_time(),
                                                                }),
                                                            );
                                                        }
                                                    }
                                                    island_search::ClipboardCapture::Image(img) => {
                                                        if img.id != last_clip_img_id {
                                                            last_clip_img_id = img.id.clone();
                                                            emit_to_allowed_windows(
                                                                &app_tel,
                                                                &["main", "notch_*", "quick_search"],
                                                                "island-clipboard-image",
                                                                &img,
                                                            );
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                let idle_after = user_idle_ms() > 3_000;
                                let sys_interval = if idle_after {
                                    Duration::from_secs(4)
                                } else {
                                    Duration::from_millis(1500)
                                };
                                if just_resumed || last_sys_sample.elapsed() >= sys_interval {
                                    cur_sys = sys_metrics.sample();
                                    let (next_high, next_streak) = next_high_system_load_state(
                                        cur_sys.0,
                                        cur_sys.1,
                                        high_load_active,
                                        high_load_streak,
                                    );
                                    high_load_streak = next_streak;
                                    if next_high != high_load_active {
                                        high_load_active = next_high;
                                        island_wallpaper::set_high_system_load(high_load_active);
                                    }
                                    cur_out = island_audio::current_output_name();
                                    cur_bright = island_system::latest_brightness_cached();
                                    last_sys_sample = Instant::now();
                                }
                                cur_priv = priv_watcher.poll_if_needed(just_resumed);

                                let wifi_interval = if idle_after {
                                    Duration::from_secs(12)
                                } else {
                                    Duration::from_secs(4)
                                };
                                if just_resumed || last_wifi_sample.elapsed() >= wifi_interval {
                                    cur_wifi = island_system::current_wifi_link();
                                    last_wifi_sample = Instant::now();
                                }

                                if let Ok(mut g) = slow_tel_bg.lock() {
                                    g.cpu_pct = cur_sys.0;
                                    g.ram_pct = cur_sys.1;
                                    g.ram_used_gb_x10 = cur_sys.2;
                                    g.ram_total_gb_x10 = cur_sys.3;
                                    g.net_down_kbps = cur_sys.4;
                                    g.net_up_kbps = cur_sys.5;
                                    g.output_name = cur_out.clone();
                                    g.bright_pct = cur_bright.0;
                                    g.bright_soft = cur_bright.1;
                                    g.wifi_ssid = cur_wifi.0.clone();
                                    g.wifi_bars = cur_wifi.1;
                                    g.cam_active = cur_priv.0;
                                    g.mic_active = cur_priv.1;
                                    g.privacy_app = cur_priv.2.clone();
                                }
                            }
                            if _com_tel {
                                unsafe { windows::Win32::System::Com::CoUninitialize() };
                            }
                        })
                        .ok();
                }

                // 2. Adaptive Event-Driven Win32 cursor, hotkeys, hot-corners, shell & hardware monitor thread
                let _win_clone = window.clone();
                let slow_tel_for_cursor = slow_tel_arc.clone();
                std::thread::spawn(move || {
                    struct CursorComGuard(bool);
                    impl Drop for CursorComGuard {
                        fn drop(&mut self) {
                            if self.0 {
                                unsafe { windows::Win32::System::Com::CoUninitialize() };
                            }
                        }
                    }
                    let _com_cursor = CursorComGuard(unsafe {
                        windows::Win32::System::Com::CoInitializeEx(
                            None,
                            windows::Win32::System::Com::COINIT_MULTITHREADED,
                        )
                        .is_ok()
                    });

                    let poll_fallback_hotkeys =
                        |app: &tauri::AppHandle, own: isize, fallback_mask: u32, prev_mask: &mut u32| {
                            if fallback_mask == 0 {
                                *prev_mask = 0;
                                return;
                            }
                            let alt_down = (unsafe { GetAsyncKeyState(0x12) } & (0x8000u16 as i16)) != 0;
                            let ctrl_down = (unsafe { GetAsyncKeyState(0x11) } & (0x8000u16 as i16)) != 0;
                            let win_down = ((unsafe { GetAsyncKeyState(0x5B) }
                                | unsafe { GetAsyncKeyState(0x5C) })
                                & (0x8000u16 as i16))
                                != 0;
                            let mut cur_mask = 0u32;
                            if (alt_down || ctrl_down) && !win_down {
                                let shift_down =
                                    (unsafe { GetAsyncKeyState(0x10) } & (0x8000u16 as i16)) != 0;
                                for &(id, _, mods, vk) in &HOTKEY_SPECS {
                                    let bit = 1u32 << ((id - 1) as u32);
                                    if (fallback_mask & bit) == 0 {
                                        continue;
                                    }
                                    let want_alt = (mods & 0x0001) != 0;
                                    let want_ctrl = (mods & 0x0002) != 0;
                                    let want_shift = (mods & 0x0004) != 0;
                                    if alt_down == want_alt
                                        && ctrl_down == want_ctrl
                                        && shift_down == want_shift
                                        && (unsafe { GetAsyncKeyState(vk as i32) }
                                            & (0x8000u16 as i16))
                                            != 0
                                    {
                                        cur_mask |= bit;
                                    }
                                }
                            }
                            let newly_pressed = cur_mask & !*prev_mask;
                            if newly_pressed != 0 {
                                for &(id, _, _, _) in &HOTKEY_SPECS {
                                    let bit = 1u32 << ((id - 1) as u32);
                                    if (newly_pressed & bit) != 0 {
                                        dispatch_hotkey_id(app, own, id);
                                    }
                                }
                            }
                            *prev_mask = cur_mask;
                        };

                    let mut current_unignored_label: Option<String> = None;
                    let mut was_inside = false;
                    let mut expand_grace_until = Instant::now();
                    let mut _expand_grace_label: Option<String> = None;
                    let mut was_mouse_down = false;
                    let mut prev_ac: Option<u8> = None;
                    let mut prev_caps: Option<bool> = None;
                    let mut prev_lang: Option<u16> = None;
                    let mut prev_vol: (u8, bool) = (init_vol_pct, init_vol_muted);
                    let mut first_vol_check = true;
                    let mut fs_hidden = false;
                    let mut last_emitted_hw = HardwareTick {
                        battery_pct: 100,
                        volume_pct: init_vol_pct,
                        volume_muted: init_vol_muted,
                        brightness_pct: 100,
                        ..Default::default()
                    };
                    let mut cursor_near_shell_rect = false;
                    let mut cached_ep_vol: Option<CachedEndpointVolume> = None;
                    let mut ep_vol_opened_at: Option<Instant> = None;
                    let mut vol_dev_epoch: u64 = island_audio::default_device_epoch();
                    let mut silent_audio_ticks: u32 = 30;
                    let mut cur_audio_peak: u8 = 0;
                    let mut cur_audio_bands = [0u8; 5];
                    let mut cur_audio_spec = [0u8; 16];
                    let mut prev_hk_fallback_mask: u32 = 0;
                    let mut corner_active: Option<usize> = None;
                    let mut corner_entered_at = Instant::now();
                    let mut corner_fired = false;
                    let mut cached_tel = SlowTelemetry {
                        bright_pct: 100,
                        ..Default::default()
                    };
                    let mut cached_win_rects: HashMap<String, (f64, f64, f64)> = HashMap::new();
                    let mut cached_shell_wins: HashMap<String, (isize, f64)> = HashMap::new();
                    let mut cached_own_hwnds: HashMap<String, isize> = HashMap::new();
                    let mut last_fg_geom: Option<(isize, i32, i32, i32, i32, bool)> = None;
                    let mut last_notches_sig: Vec<(String, i32, i32)> = Vec::new();
                    let mut last_shell_trans: HashMap<String, bool> = HashMap::new();
                    let mut hidden_notch_labels: std::collections::HashSet<String> =
                        std::collections::HashSet::new();
                    let mut shell_fs_hidden = false;
                    let mut dock_fs_hidden = false;
                    let mut cached_shell_primary_geo: Option<MonGeo> = app_for_thread
                        .get_webview_window("main")
                        .and_then(|w| w.primary_monitor().ok().flatten())
                        .map(|m| MonGeo {
                            x: m.position().x as f64,
                            y: m.position().y as f64,
                            w: m.size().width as f64,
                            h: m.size().height as f64,
                            scale: m.scale_factor(),
                        });
                    let mut last_dock_edge = false;
                    let mut last_rail_edge = false;
                    let mut prev_cursor_pt = (i32::MIN, i32::MIN);
                    let mut last_cursor_moved_at = Instant::now() - Duration::from_secs(10);
                    let mut last_shell_ver: u64 = 0;
                    let mut last_shell_nonempty = false;
                    let mut last_topo_check = Instant::now();
                    let mut last_win_scan = Instant::now() - Duration::from_secs(10);
                    let mut last_lang_check = Instant::now() - Duration::from_secs(2);
                    let mut last_fg_geom_check = Instant::now() - Duration::from_secs(2);
                    let mut last_rail_fg_hwnd: isize = 0;
                    let mut last_shell_check = Instant::now();
                    let mut last_rect_refresh = Instant::now() - Duration::from_secs(5);
                    let mut last_ct_recheck = Instant::now();
                    let mut last_vol_check = Instant::now() - Duration::from_secs(10);
                    let mut last_power_check = Instant::now() - Duration::from_secs(60);
                    let mut last_audio_check = Instant::now() - Duration::from_secs(1);
                    let mut last_tel_read = Instant::now() - Duration::from_secs(1);
                    let mut last_tb_hide_reconcile = Instant::now() - Duration::from_secs(5);
                    let mut next_sleep_ms: u64 = 16;

                    let mut cached_viewports = collect_all_monitor_viewports(&app_for_thread);
                    let mut last_topo_sig: Vec<(String, i32, i32, u32, u32, u32)> = cached_viewports
                        .iter()
                        .map(|vp| {
                            (
                                vp.stable_id(),
                                vp.x,
                                vp.y,
                                vp.phys_w,
                                vp.phys_h,
                                (vp.scale_factor * 1000.0).round() as u32,
                            )
                        })
                        .collect();
                    let mut last_fs_mon_ids: Vec<String> = Vec::new();
                    let mut last_wallpaper_pause_state: Option<(bool, Vec<String>)> = None;
                    let mut hidden_fs_widget_labels: std::collections::BTreeSet<String> =
                        std::collections::BTreeSet::new();
                    let mut last_glass_state: Option<(
                        Vec<(String, i32, i32, u32, u32, u32)>,
                        Vec<String>,
                        Vec<String>,
                        bool,
                        bool,
                    )> = None;
                    let mut last_glass_fs_ids: Vec<String> = Vec::new();
                    let mut last_glass_max_ids: Vec<String> = Vec::new();

                    loop {
                        if APP_EXITING.load(Ordering::Acquire) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(next_sleep_ms));
                        if APP_EXITING.load(Ordering::Acquire) {
                            break;
                        }

                        let display_off_now = DISPLAY_POWER_OFF.load(Ordering::Acquire);
                        let now_epoch_ms = current_epoch_ms();
                        let settle_until = TOPOLOGY_SETTLE_UNTIL_MS.load(Ordering::Acquire);
                        let settling_now = settle_until != 0 && now_epoch_ms < settle_until;
                        let topo_dirty = if !display_off_now && !settling_now {
                            TOPOLOGY_DIRTY.swap(false, Ordering::AcqRel)
                        } else {
                            false
                        };
                        let mut topo_refreshed = false;
                        let mut topo_changed_for_glass = false;
                        if !display_off_now
                            && !settling_now
                            && (topo_dirty || last_topo_check.elapsed() >= Duration::from_secs(15))
                        {
                            last_topo_check = Instant::now();
                            topo_refreshed = true;
                            let vps_now = collect_all_monitor_viewports(&app_for_thread);
                            let topo_now: Vec<(String, i32, i32, u32, u32, u32)> = vps_now
                                .iter()
                                .map(|vp| {
                                    (
                                        vp.stable_id(),
                                        vp.x,
                                        vp.y,
                                        vp.phys_w,
                                        vp.phys_h,
                                        (vp.scale_factor * 1000.0).round() as u32,
                                    )
                                })
                                .collect();
                            if !topo_now.is_empty() && topo_now != last_topo_sig {
                                last_topo_sig = topo_now;
                                cached_viewports = vps_now.clone();
                                cached_shell_wins.clear();
                                cached_own_hwnds.clear();
                                cached_win_rects.clear();
                                cached_shell_primary_geo = app_for_thread
                                    .get_webview_window("main")
                                    .and_then(|w| w.primary_monitor().ok().flatten())
                                    .map(|m| MonGeo {
                                        x: m.position().x as f64,
                                        y: m.position().y as f64,
                                        w: m.size().width as f64,
                                        h: m.size().height as f64,
                                        scale: m.scale_factor(),
                                    });
                                topo_changed_for_glass = true;
                                let rect_updates: Vec<(String, i32, i32, u32, u32)> = vps_now
                                    .iter()
                                    .map(|vp| (vp.stable_id(), vp.x, vp.y, vp.phys_w, vp.phys_h))
                                    .collect();
                                let h_topo = app_for_thread.clone();
                                let topo_dir = data_base_dir();
                                std::thread::Builder::new()
                                    .name("island-mon-reconcile".into())
                                    .spawn(move || {
                                        if APP_EXITING.load(Ordering::Acquire) {
                                            return;
                                        }
                                        island_wallpaper::update_monitor_rects(&rect_updates);
                                        let reconciled = WIDGET_FILE_LOCK.lock().ok().and_then(|_guard| {
                                            island_themes::reconcile_monitors(&topo_dir, &vps_now)
                                        });
                                        if let Some(st) = reconciled {
                                            emit_theme_sync_events(&h_topo, &topo_dir, &st, true);
                                        }
                                        sync_all_widget_windows(&h_topo);
                                        reposition_shell_and_notches(&h_topo);
                                        emit_to_allowed_windows(
                                            &h_topo,
                                            &["settings", "desktop_widgets", "desktop_widgets_*"],
                                            "island-monitors-changed",
                                            true,
                                        );
                                    })
                                    .ok();
                            } else if !vps_now.is_empty() {
                                cached_viewports = vps_now;
                            }
                            // Windows can move/scale a window during sleep without changing monitor identity.
                            // Audit physical bounds off the 16ms cursor thread to avoid duplicate monitor queries.
                            let has_widget_bindings = WIDGET_WINDOWS_BY_MON
                                .lock()
                                .map(|m| m.as_ref().is_some_and(|b| !b.is_empty()))
                                .unwrap_or(false);
                            if has_widget_bindings
                                && !WIDGET_REPAIR_IN_FLIGHT.swap(true, Ordering::AcqRel)
                            {
                                let h_rep = app_for_thread.clone();
                                let force_rep = topo_dirty;
                                if std::thread::Builder::new()
                                    .name("island-widget-repair".into())
                                    .spawn(move || {
                                        struct WidgetRepairReset;
                                        impl Drop for WidgetRepairReset {
                                            fn drop(&mut self) {
                                                WIDGET_REPAIR_IN_FLIGHT
                                                    .store(false, Ordering::Release);
                                            }
                                        }
                                        let _reset = WidgetRepairReset;
                                        if !APP_EXITING.load(Ordering::Acquire) {
                                            repair_widget_window_geometry(&h_rep, force_rep);
                                        }
                                    })
                                    .is_err()
                                {
                                    WIDGET_REPAIR_IN_FLIGHT.store(false, Ordering::Release);
                                }
                            }
                        }

                        if !display_off_now {
                            let wake_stage = POST_WAKE_RECOVERY_STAGE.load(Ordering::Acquire);
                            if wake_stage > 0 && now_epoch_ms >= POST_WAKE_NEXT_MS.load(Ordering::Acquire) {
                                if wake_stage == 1 {
                                    POST_WAKE_NEXT_MS
                                        .store(now_epoch_ms.saturating_add(1500), Ordering::Release);
                                    POST_WAKE_RECOVERY_STAGE.store(2, Ordering::Release);
                                } else {
                                    POST_WAKE_RECOVERY_STAGE.store(0, Ordering::Release);
                                }
                                let h_wake = app_for_thread.clone();
                                let wake_dir = data_base_dir();
                                std::thread::Builder::new()
                                    .name("island-wake-recover".into())
                                    .spawn(move || {
                                        if APP_EXITING.load(Ordering::Acquire)
                                            || DISPLAY_POWER_OFF.load(Ordering::Acquire)
                                        {
                                            return;
                                        }
                                        let vps_wake = collect_all_monitor_viewports(&h_wake);
                                        let rect_updates: Vec<(String, i32, i32, u32, u32)> =
                                            vps_wake
                                                .iter()
                                                .map(|vp| {
                                                    (
                                                        vp.stable_id(),
                                                        vp.x,
                                                        vp.y,
                                                        vp.phys_w,
                                                        vp.phys_h,
                                                    )
                                                })
                                                .collect();
                                        island_wallpaper::update_monitor_rects(&rect_updates);
                                        island_wallpaper::recover_after_display_wake();

                                        let active_wp_ids: Vec<String> =
                                            island_wallpaper::get_all_wallpaper_statuses()
                                                .into_iter()
                                                .filter(|s| s.active)
                                                .map(|s| s.monitor_id)
                                                .collect();
                                        let needs_wp_reconcile =
                                            !island_wallpaper::monitor_ids_needing_recovery()
                                                .is_empty()
                                                || island_themes::has_inactive_video_monitors(
                                                    &wake_dir,
                                                    &active_wp_ids,
                                                );
                                        if needs_wp_reconcile && !vps_wake.is_empty() {
                                            let reconciled =
                                                WIDGET_FILE_LOCK.lock().ok().and_then(|_guard| {
                                                    island_themes::reconcile_monitors(
                                                        &wake_dir, &vps_wake,
                                                    )
                                                });
                                            if let Some(st) = reconciled {
                                                emit_theme_sync_events(
                                                    &h_wake, &wake_dir, &st, true,
                                                );
                                            }
                                        }

                                        repair_widget_window_geometry(&h_wake, true);
                                        reposition_shell_and_notches(&h_wake);
                                        if is_taskbar_hide_desired() {
                                            let _ = island_shell::dismiss_explorer_autohide_wake_dialog_if_present();
                                        }
                                    })
                                    .ok();
                            }
                        }

                        let active_notches = ACTIVE_NOTCHES.lock().map(|l| l.clone()).unwrap_or_default();
                        let notches_sig: Vec<(String, i32, i32)> = active_notches
                            .iter()
                            .map(|n| (n.label.clone(), n.geo.x as i32, n.geo.y as i32))
                            .collect();
                        if notches_sig != last_notches_sig {
                            cached_win_rects.clear();
                            last_notches_sig = notches_sig;
                        }
                        let primary_geo = active_notches.first().map(|n| n.geo).unwrap_or(MonGeo {
                            x: 0.0, y: 0.0, w: 1920.0, h: 1080.0, scale: 1.0,
                        });
                        let shell_primary_geo = cached_shell_primary_geo.unwrap_or(primary_geo);
                        let deck_scope_now = DECK_MONITOR_SCOPE
                            .lock()
                            .map(|g| g.clone())
                            .unwrap_or_default();
                        let dock_geo = if !deck_scope_now.is_empty() && deck_scope_now != "primary" {
                            cached_viewports
                                .iter()
                                .find(|vp| vp.stable_id() == deck_scope_now)
                                .map(|vp| MonGeo {
                                    x: vp.x as f64,
                                    y: vp.y as f64,
                                    w: vp.phys_w as f64,
                                    h: vp.phys_h as f64,
                                    scale: vp.scale_factor,
                                })
                                .unwrap_or(shell_primary_geo)
                        } else {
                            shell_primary_geo
                        };

                        // Coalesced >=180ms on actual WinEvents + 4s safety sweep (replaces 400ms EnumWindows storm)
                        let win_dirty = WINDOW_EVENT_DIRTY.load(Ordering::Acquire);
                        let glass_dirty_peek = TASKBAR_GLASS_DIRTY.load(Ordering::Acquire);
                        let power_dirty_peek = POWER_DIRTY.load(Ordering::Acquire);
                        if ((win_dirty || glass_dirty_peek || power_dirty_peek)
                            && last_win_scan.elapsed() >= Duration::from_millis(180))
                            || topo_changed_for_glass
                            || last_glass_state.is_none()
                            || last_win_scan.elapsed() >= Duration::from_secs(4)
                        {
                            WINDOW_EVENT_DIRTY.store(false, Ordering::Release);
                            last_win_scan = Instant::now();
                            let mut own: Vec<isize> = vec![own_hwnd];
                            for n in &active_notches {
                                if let Some(h) = cached_window_hwnd(
                                    &app_for_thread,
                                    &mut cached_own_hwnds,
                                    &n.label,
                                ) {
                                    own.push(h.0 as isize);
                                }
                            }
                            let shell_labels: Vec<String> = app_for_thread
                                .webview_windows()
                                .keys()
                                .filter(|lbl| {
                                    matches!(
                                        lbl.as_str(),
                                        "settings"
                                            | "quick_panel"
                                            | "quick_search"
                                            | "overlay_full"
                                            | "dock"
                                            | "rail"
                                            | "scene_strip"
                                    ) || is_widgets_window_label(lbl)
                                })
                                .cloned()
                                .collect();
                            for lbl in shell_labels {
                                if let Some(h) = cached_window_hwnd(
                                    &app_for_thread,
                                    &mut cached_own_hwnds,
                                    &lbl,
                                ) {
                                    own.push(h.0 as isize);
                                }
                            }

                            let hide_fs_enabled = HIDE_FULLSCREEN.load(Ordering::Relaxed);
                            let (raw_covered_mon_ids, mut max_mon_ids, mut all_fs_mon_ids) =
                                detect_monitor_cover_maximized_and_fullscreen(&own, &cached_viewports);
                            max_mon_ids.sort();
                            max_mon_ids.dedup();
                            let (_, fg_fs_mon_ids) =
                                detect_fullscreen_monitor_ids(&own, &cached_viewports);
                            all_fs_mon_ids.extend(fg_fs_mon_ids);
                            all_fs_mon_ids.sort();
                            all_fs_mon_ids.dedup();
                            let covered_mon_ids = merge_covered_and_fullscreen_monitors(
                                &raw_covered_mon_ids,
                                &all_fs_mon_ids,
                            );
                            if covered_mon_ids != last_fs_mon_ids {
                                last_fs_mon_ids = covered_mon_ids.clone();
                                if let Ok(mut g) = LAST_COVERED_MONITORS.lock() {
                                    *g = covered_mon_ids.clone();
                                }
                                emit_to_allowed_windows(
                                    &app_for_thread,
                                    &["desktop_widgets", "desktop_widgets_*"],
                                    "island-covered-monitors",
                                    &covered_mon_ids,
                                );
                            }
                            let wp_policy = WALLPAPER_PAUSE_POLICY.load(Ordering::Acquire);
                            let next_wp_pause = compute_wallpaper_pause_target(wp_policy, &covered_mon_ids);
                            if last_wallpaper_pause_state.as_ref() != Some(&next_wp_pause) {
                                island_wallpaper::set_fullscreen_pause_state(
                                    next_wp_pause.0,
                                    &next_wp_pause.1,
                                );
                                last_wallpaper_pause_state = Some(next_wp_pause);
                                emit_to_allowed_windows(
                                    &app_for_thread,
                                    &["desktop_widgets", "desktop_widgets_*", "settings"],
                                    "island-wallpaper-status",
                                    serde_json::json!({
                                        "all_wallpaper_statuses": island_wallpaper::get_all_wallpaper_statuses(),
                                    }),
                                );
                            }
                            let fs_mon_ids = if hide_fs_enabled {
                                all_fs_mon_ids.clone()
                            } else {
                                Vec::new()
                            };
                            last_glass_fs_ids = all_fs_mon_ids;
                            last_glass_max_ids = max_mon_ids;

                            let widget_mon_map = WIDGET_WINDOWS_BY_MON
                                .lock()
                                .ok()
                                .and_then(|g| g.clone())
                                .unwrap_or_default();
                            for (mid, wlbl) in &widget_mon_map {
                                let mon_is_fs = fs_mon_ids.binary_search(mid).is_ok();
                                let want_w_hide = mon_is_fs && widget_window_topmost(wlbl);
                                if want_w_hide {
                                    if let Some(dw) = app_for_thread.get_webview_window(wlbl) {
                                        let _ = dw.hide();
                                        hidden_fs_widget_labels.insert(wlbl.clone());
                                    }
                                } else if hidden_fs_widget_labels.remove(wlbl) {
                                    if let Some(dw) = app_for_thread.get_webview_window(wlbl) {
                                        show_shell_window_safe(&dw, wlbl);
                                    }
                                }
                            }

                            let is_geo_fs = |geo: &MonGeo| -> bool {
                                if !hide_fs_enabled {
                                    return false;
                                }
                                if let Some(vp) = cached_viewports.iter().find(|vp| {
                                    vp.x == geo.x as i32
                                        && vp.y == geo.y as i32
                                        && vp.phys_w == geo.w.max(1.0) as u32
                                        && vp.phys_h == geo.h.max(1.0) as u32
                                }) {
                                    fs_mon_ids.binary_search(&vp.stable_id()).is_ok()
                                } else {
                                    false
                                }
                            };

                            let island_vis = ISLAND_VISIBLE.load(Ordering::Relaxed);
                            let mut next_hidden_notches = std::collections::HashSet::new();
                            for n in &active_notches {
                                if is_geo_fs(&n.geo) {
                                    next_hidden_notches.insert(n.label.clone());
                                }
                            }
                            for n in &active_notches {
                                let was_hidden = hidden_notch_labels.contains(&n.label);
                                let now_hidden = next_hidden_notches.contains(&n.label);
                                if was_hidden != now_hidden {
                                    if let Some(w) = app_for_thread.get_webview_window(&n.label) {
                                        if now_hidden || !island_vis {
                                            enforce_window_click_through(&w, true);
                                            let _ = w.hide();
                                        } else {
                                            let _ = w.show();
                                            enforce_window_click_through(&w, true);
                                        }
                                    }
                                    if !now_hidden && current_unignored_label.as_deref() == Some(n.label.as_str()) {
                                        current_unignored_label = None;
                                    }
                                }
                            }
                            hidden_notch_labels = next_hidden_notches;

                            let next_shell_fs = is_geo_fs(&shell_primary_geo);
                            if next_shell_fs != shell_fs_hidden {
                                shell_fs_hidden = next_shell_fs;
                                for slbl in ["rail", "scene_strip"] {
                                    if let Some(sw) = app_for_thread.get_webview_window(slbl) {
                                        if next_shell_fs {
                                            let _ = sw.hide();
                                        } else {
                                            let _ = sw.show();
                                        }
                                    }
                                }
                            }
                            let next_dock_fs = is_geo_fs(&dock_geo);
                            if next_dock_fs != dock_fs_hidden {
                                dock_fs_hidden = next_dock_fs;
                                if let Some(sw) = app_for_thread.get_webview_window("dock") {
                                    if next_dock_fs {
                                        let _ = sw.hide();
                                    } else {
                                        let _ = sw.show();
                                    }
                                }
                            }

                            let want_hide = !active_notches.is_empty()
                                && active_notches.iter().all(|n| hidden_notch_labels.contains(&n.label));
                            if want_hide != fs_hidden {
                                fs_hidden = want_hide;
                                FULLSCREEN_HIDDEN.store(want_hide, Ordering::Relaxed);
                                island_audio::set_paused_for_fullscreen(want_hide);
                                notify_telemetry_wake();
                                if !want_hide {
                                    current_unignored_label = None;
                                }
                                if let Ok(mut hw) = hw_for_cursor.lock() {
                                    hw.fullscreen_hidden = want_hide;
                                    if *hw != last_emitted_hw {
                                        last_emitted_hw = hw.clone();
                                        emit_to_allowed_windows(
                                            &app_for_thread,
                                            &[
                                                "main",
                                                "notch_*",
                                                "dock",
                                                "rail",
                                                "quick_panel",
                                                "desktop_widgets",
                                                "desktop_widgets_*",
                                                "scene_strip",
                                            ],
                                            "island-hw",
                                            &last_emitted_hw,
                                        );
                                    }
                                }
                            }
                        }

                        let glass_dirty = TASKBAR_GLASS_DIRTY.swap(false, Ordering::Relaxed);
                        let glass_shell_dirty =
                            TASKBAR_GLASS_SHELL_DIRTY.swap(false, Ordering::Relaxed);
                        let cur_hide_tb = is_taskbar_glass_blocked_by_hide();
                        let cur_power_saver = is_power_saver_active();
                        let cur_glass_sig = (
                            last_topo_sig.clone(),
                            last_glass_fs_ids.clone(),
                            last_glass_max_ids.clone(),
                            cur_hide_tb,
                            cur_power_saver,
                        );
                        let glass_env_changed = last_glass_state.as_ref() != Some(&cur_glass_sig);
                        if !DISPLAY_POWER_OFF.load(Ordering::Acquire) && (glass_dirty || glass_shell_dirty || glass_env_changed) {
                            last_glass_state = Some(cur_glass_sig);
                            TASKBAR_GLASS_ENV_SEEDED.store(true, Ordering::Release);
                            update_cached_glass_env(
                                &cached_viewports,
                                &last_glass_fs_ids,
                                &last_glass_max_ids,
                            );
                            island_taskbar_glass::update_environment(
                                &cached_viewports,
                                &last_glass_fs_ids,
                                &last_glass_max_ids,
                                cur_hide_tb,
                                cur_power_saver,
                            );
                            if glass_shell_dirty {
                                island_taskbar_glass::notify_shell_changed("win_event");
                            }
                        }

                        if !DISPLAY_POWER_OFF.load(Ordering::Acquire)
                            && (topo_changed_for_glass || glass_shell_dirty)
                            && is_taskbar_hide_desired()
                        {
                            TASKBAR_HIDE_RECONCILE_DIRTY.store(true, Ordering::Relaxed);
                        }
                        if !DISPLAY_POWER_OFF.load(Ordering::Acquire)
                            && TASKBAR_HIDE_RECONCILE_DIRTY.load(Ordering::Acquire)
                            && !island_shell::is_display_wake_settling()
                            && last_tb_hide_reconcile.elapsed() >= Duration::from_millis(1500)
                            && !TB_RECONCILE_IN_FLIGHT.swap(true, Ordering::AcqRel)
                        {
                            TASKBAR_HIDE_RECONCILE_DIRTY.store(false, Ordering::Release);
                            last_tb_hide_reconcile = Instant::now();
                            if is_taskbar_hide_desired() {
                                let h_tb = app_for_thread.clone();
                                let dir_tb = base_dir.clone();
                                if std::thread::Builder::new()
                                    .name("island-tb-reconcile".into())
                                    .spawn(move || {
                                        struct TbReconcileReset;
                                        impl Drop for TbReconcileReset {
                                            fn drop(&mut self) {
                                                TB_RECONCILE_IN_FLIGHT
                                                    .store(false, Ordering::Release);
                                            }
                                        }
                                        let _reset = TbReconcileReset;
                                        if APP_EXITING.load(Ordering::Acquire)
                                            || DISPLAY_POWER_OFF.load(Ordering::Acquire)
                                            || !is_taskbar_hide_desired()
                                        {
                                            return;
                                        }
                                        let hide_st = island_shell::reconcile_taskbar_hidden(
                                            &dir_tb,
                                            "shell_wake",
                                        );
                                        let _ = island_shell::dismiss_explorer_autohide_wake_dialog_if_present();
                                        post_sync_tb_hook();
                                        if hide_st.status == "conflict" {
                                            TASKBAR_DESIRED_MODE.store(0, Ordering::Relaxed);
                                            TASKBAR_GLASS_DIRTY.store(true, Ordering::Relaxed);
                                        }
                                        emit_to_allowed_windows(
                                            &h_tb,
                                            &["settings", "main"],
                                            "island-taskbar-hide-status",
                                            hide_st,
                                        );
                                    })
                                    .is_err()
                                {
                                    TB_RECONCILE_IN_FLIGHT.store(false, Ordering::Release);
                                }
                            } else {
                                TB_RECONCILE_IN_FLIGHT.store(false, Ordering::Release);
                            }
                        }

                        // Global hotkeys: WM_HOTKEY handles registered combos; poll only failed combos via bitmask.
                        if HOTKEYS_ENABLED.load(Ordering::Relaxed) {
                            let mac_on = MAC_SHORTCUTS_ENABLED.load(Ordering::Relaxed);
                            let needed_mask: u32 = if mac_on { 0x3FFF } else { 0x01FF };
                            let reg_mask = if HOTKEYS_READY.load(Ordering::Acquire) {
                                REGISTERED_HOTKEYS_MASK.load(Ordering::Acquire)
                            } else {
                                0
                            };
                            let fallback_mask = needed_mask & !reg_mask;
                            poll_fallback_hotkeys(
                                &app_for_thread,
                                own_hwnd,
                                fallback_mask,
                                &mut prev_hk_fallback_mask,
                            );
                        } else {
                            prev_hk_fallback_mask = 0;
                        }

                        // Dò đổi vị trí foreground mỗi 300ms (kể cả khi đang fullscreen để nhả kính taskbar/island kịp thời)
                        if win_dirty || last_fg_geom_check.elapsed() >= Duration::from_millis(300) {
                            last_fg_geom_check = Instant::now();
                            unsafe {
                                let fg = GetForegroundWindow();
                                if !fg.0.is_null() {
                                    let fg_hwnd = fg.0 as isize;
                                    let mut fg_rect = RECT::default();
                                    let fg_zoomed = windows::Win32::UI::WindowsAndMessaging::IsZoomed(fg).as_bool();
                                    if GetWindowRect(fg, &mut fg_rect).is_ok() {
                                        let fg_geom = Some((
                                            fg_hwnd,
                                            fg_rect.left,
                                            fg_rect.top,
                                            fg_rect.right,
                                            fg_rect.bottom,
                                            fg_zoomed,
                                        ));
                                        if fg_geom != last_fg_geom {
                                            last_fg_geom = fg_geom;
                                            WINDOW_EVENT_DIRTY.store(true, Ordering::Release);
                                        }
                                    }
                                }
                            }
                        }

                        if fs_hidden {
                            next_sleep_ms = 240;
                            continue;
                        }

                        // Ngôn ngữ nhập liệu + đồng bộ cửa sổ foreground cho rail
                        let mut lang_update: Option<String> = None;
                        if win_dirty || last_lang_check.elapsed() >= Duration::from_millis(300) {
                            last_lang_check = Instant::now();
                            unsafe {
                                let fg = GetForegroundWindow();
                                if !fg.0.is_null() {
                                    let mut fg_pid = 0u32;
                                    let tid = GetWindowThreadProcessId(fg, Some(&mut fg_pid));
                                    let fg_hwnd = fg.0 as isize;
                                    if fg_pid != 0
                                        && fg_pid != std::process::id()
                                        && fg_hwnd != last_rail_fg_hwnd
                                    {
                                        last_rail_fg_hwnd = fg_hwnd;
                                        if !shell_fs_hidden
                                            && app_for_thread.get_webview_window("rail").is_some()
                                        {
                                            let _ = app_for_thread.emit_to(
                                                "rail",
                                                "island-fg-changed",
                                                fg_hwnd,
                                            );
                                        }
                                    }
                                    let hkl = GetKeyboardLayout(tid);
                                    let lid = (hkl.0 as usize & 0xFFFF) as u16;
                                    if lid != 0 {
                                        if let Some(p) = prev_lang {
                                            if p != lid {
                                                lang_update = Some(lang_code_from_langid(lid));
                                            }
                                        }
                                        prev_lang = Some(lid);
                                    }
                                }
                            }
                        }

                        let mut pt = POINT::default();
                        if unsafe { GetCursorPos(&mut pt) }.is_err() {
                            next_sleep_ms = 120;
                            continue;
                        }
                        let cursor_moved = (pt.x, pt.y) != prev_cursor_pt;
                        if cursor_moved {
                            last_cursor_moved_at = Instant::now();
                        }
                        prev_cursor_pt = (pt.x, pt.y);

                        let lmb_raw = unsafe { GetAsyncKeyState(0x01) };
                        let rmb_raw = unsafe { GetAsyncKeyState(0x02) };
                        let lmb_held = lmb_raw < 0;
                        let rmb_held = rmb_raw < 0;
                        let mouse_down = lmb_held || rmb_held;
                        let mouse_pressed =
                            mouse_down || (lmb_raw & 1) != 0 || (rmb_raw & 1) != 0;

                        // Góc màn hình (Hot Corners - vùng 4px ở 4 góc màn hình chính, giữ 250ms)
                        let px = pt.x as f64;
                        let py = pt.y as f64;
                        let hit_corner = if px <= shell_primary_geo.x + 4.0 && py <= shell_primary_geo.y + 4.0 {
                            Some(0usize) // Top-Left
                        } else if px >= shell_primary_geo.x + shell_primary_geo.w - 4.0 && py <= shell_primary_geo.y + 4.0 {
                            Some(1usize) // Top-Right
                        } else if px <= shell_primary_geo.x + 4.0 && py >= shell_primary_geo.y + shell_primary_geo.h - 4.0 {
                            Some(2usize) // Bottom-Left
                        } else if px >= shell_primary_geo.x + shell_primary_geo.w - 4.0 && py >= shell_primary_geo.y + shell_primary_geo.h - 4.0 {
                            Some(3usize) // Bottom-Right
                        } else {
                            None
                        };
                        match hit_corner {
                            Some(idx) if !mouse_down => {
                                if corner_active != Some(idx) {
                                    corner_active = Some(idx);
                                    corner_entered_at = Instant::now();
                                    corner_fired = false;
                                } else if !corner_fired && corner_entered_at.elapsed() >= Duration::from_millis(250) {
                                    corner_fired = true;
                                    let act = HOT_CORNERS.lock().map(|c| c[idx].clone()).unwrap_or_default();
                                    trigger_hot_action(&app_for_thread, &act);
                                }
                            }
                            _ => {
                                corner_active = None;
                                corner_fired = false;
                            }
                        }

                        // Rà sát vùng tương tác cho các cửa sổ Shell phụ (chỉ chạy khi thực sự có cửa sổ Shell)
                        let cur_shell_ver = SHELL_RECTS_VER.load(Ordering::Relaxed);
                        let shell_sweep_due =
                            last_shell_nonempty && last_shell_check.elapsed() >= Duration::from_millis(450);
                        if cursor_moved
                            || mouse_down
                            || cur_shell_ver != last_shell_ver
                            || shell_sweep_due
                        {
                            last_shell_check = Instant::now();
                            let mut shell_decisions: Vec<(String, bool)> = Vec::new();
                            let mut near_any_shell = false;
                            // Tauri window getters synchronously wait for the UI thread.
                            // Release SHELL_RECTS before calling them: the UI IPC that
                            // updates these rects acquires the same mutex.
                            let shell_rects = snapshot_shell_rects();
                            last_shell_nonempty = !shell_rects.is_empty();
                            if cur_shell_ver != last_shell_ver || topo_refreshed {
                                cached_shell_wins.retain(|k, _| shell_rects.contains_key(k));
                            }
                            for (slbl, rects) in &shell_rects {
                                let mut inside_shell = false;
                                let cached_entry = cached_shell_wins.get(slbl).copied().filter(|(h, _)| unsafe {
                                    windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(
                                        windows::Win32::Foundation::HWND(*h as *mut _),
                                    ))
                                    .as_bool()
                                });
                                let win_meta = if !topo_refreshed && cached_entry.is_some() {
                                    cached_entry
                                } else if let Some(sw) = app_for_thread.get_webview_window(slbl) {
                                    if let Ok(hwnd) = sw.hwnd() {
                                        let meta = (hwnd.0 as isize, sw.scale_factor().unwrap_or(1.0));
                                        cached_shell_wins.insert(slbl.clone(), meta);
                                        Some(meta)
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                };
                                if let Some((hwnd_raw, sc)) = win_meta {
                                    let hwnd = windows::Win32::Foundation::HWND(hwnd_raw as *mut _);
                                    let mut wr = RECT::default();
                                    if unsafe { GetWindowRect(hwnd, &mut wr) }.is_ok() {
                                        for r in rects {
                                            let l = wr.left as f64 + r[0] * sc;
                                            let t = wr.top as f64 + r[1] * sc;
                                            let rr = wr.left as f64 + r[2] * sc;
                                            let b = wr.top as f64 + r[3] * sc;
                                            if px >= l - 12.0 && px <= rr + 12.0
                                                && py >= t - 12.0 && py <= b + 12.0
                                            {
                                                near_any_shell = true;
                                            }
                                            if px >= l && px <= rr && py >= t && py <= b {
                                                inside_shell = true;
                                                break;
                                            }
                                        }
                                    }
                                    if inside_shell
                                        && is_widgets_window_label(slbl)
                                        && !widget_window_topmost(slbl)
                                    {
                                        unsafe {
                                            let under = windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(
                                                POINT {
                                                    x: px as i32,
                                                    y: py as i32,
                                                },
                                            );
                                            if !under.is_invalid() && under != hwnd {
                                                let root = windows::Win32::UI::WindowsAndMessaging::GetAncestor(
                                                    under,
                                                    windows::Win32::UI::WindowsAndMessaging::GA_ROOT,
                                                );
                                                if root != hwnd {
                                                    let under_cls = hwnd_class_name_string(under);
                                                    let root_cls = if !root.is_invalid() && root != under {
                                                        hwnd_class_name_string(root)
                                                    } else {
                                                        under_cls.clone()
                                                    };
                                                    if !is_desktop_shell_class(&under_cls)
                                                        && !is_desktop_shell_class(&root_cls)
                                                    {
                                                        inside_shell = false;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                shell_decisions.push((slbl.clone(), !inside_shell));
                            }
                            cursor_near_shell_rect = last_shell_nonempty && near_any_shell;
                            last_shell_ver = cur_shell_ver;
                            if last_shell_nonempty {
                                for (slbl, want_ignore) in shell_decisions {
                                    let changed = last_shell_trans.get(&slbl).copied() != Some(want_ignore);
                                    if changed || (shell_sweep_due && !want_ignore) {
                                        if let Some((hwnd_raw, _)) = cached_shell_wins.get(&slbl).copied().filter(|(h, _)| unsafe {
                                            windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(
                                                windows::Win32::Foundation::HWND(*h as *mut _),
                                            ))
                                            .as_bool()
                                        }) {
                                            apply_click_through_hwnd_direct(
                                                windows::Win32::Foundation::HWND(hwnd_raw as *mut _),
                                                want_ignore,
                                            );
                                            last_shell_trans.insert(slbl, want_ignore);
                                        } else if let Some(sw) = app_for_thread.get_webview_window(&slbl) {
                                            enforce_window_click_through(&sw, want_ignore);
                                            last_shell_trans.insert(slbl, want_ignore);
                                        }
                                    }
                                }
                            } else {
                                for (slbl, prev_ignore) in last_shell_trans.iter_mut() {
                                    if !*prev_ignore {
                                        if let Some((hwnd_raw, _)) = cached_shell_wins.get(slbl).copied().filter(|(h, _)| unsafe {
                                            windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(
                                                windows::Win32::Foundation::HWND(*h as *mut _),
                                            ))
                                            .as_bool()
                                        }) {
                                            apply_click_through_hwnd_direct(
                                                windows::Win32::Foundation::HWND(hwnd_raw as *mut _),
                                                true,
                                            );
                                        } else if let Some(sw) = app_for_thread.get_webview_window(slbl) {
                                            enforce_window_click_through(&sw, true);
                                        }
                                        *prev_ignore = true;
                                    }
                                }
                            }
                        }

                        // Edge reveal events cho Smart Dock (đáy màn hình) & Smart Rail (mép trên)
                        let near_bottom = !dock_fs_hidden
                            && py >= dock_geo.y + dock_geo.h - 4.0
                            && px >= dock_geo.x
                            && px <= dock_geo.x + dock_geo.w;
                        if near_bottom != last_dock_edge {
                            last_dock_edge = near_bottom;
                            let _ = app_for_thread.emit_to("dock", "island-dock-edge", near_bottom);
                        }
                        let near_top_edge = !shell_fs_hidden
                            && py <= shell_primary_geo.y + 3.0
                            && px >= shell_primary_geo.x
                            && px <= shell_primary_geo.x + shell_primary_geo.w;
                        if near_top_edge != last_rail_edge {
                            last_rail_edge = near_top_edge;
                            let _ = app_for_thread.emit_to("rail", "island-rail-edge", near_top_edge);
                        }

                        let bounds_map = bounds_for_cursor
                            .lock()
                            .map(|b| b.clone())
                            .unwrap_or_default();

                        let island_vis_now = ISLAND_VISIBLE.load(Ordering::Acquire);
                        let any_expanded = island_vis_now && bounds_map.values().any(|b| b.expanded);

                        let mut active_window_inside: Option<String> = None;
                        let mut near_any_top = false;
                        let rect_sweep_due = topo_refreshed
                            || last_rect_refresh.elapsed() >= Duration::from_secs(1);
                        if rect_sweep_due {
                            last_rect_refresh = Instant::now();
                        }
                        if island_vis_now {
                            for notch in &active_notches {
                                if hidden_notch_labels.contains(&notch.label) {
                                    continue;
                                }
                                let b = bounds_map.get(&notch.label).copied().unwrap_or_default();
                                let need_rect_refresh =
                                    rect_sweep_due || !cached_win_rects.contains_key(&notch.label);
                                let (center_x, top_y, actual_scale) = if need_rect_refresh {
                                    let mut cx = notch.geo.x + notch.geo.w / 2.0;
                                    let mut ty = notch.geo.y;
                                    let mut sc = notch.geo.scale;
                                    if let Some(hwnd) = cached_window_hwnd(
                                        &app_for_thread,
                                        &mut cached_own_hwnds,
                                        &notch.label,
                                    ) {
                                        let mut wr = RECT::default();
                                        if unsafe { GetWindowRect(hwnd, &mut wr) }.is_ok()
                                            && wr.right > wr.left
                                        {
                                            cx = (wr.left + wr.right) as f64 / 2.0;
                                            ty = wr.top as f64;
                                            sc = (((wr.right - wr.left) as f64) / 860.0).max(0.5);
                                        }
                                    }
                                    cached_win_rects.insert(notch.label.clone(), (cx, ty, sc));
                                    (cx, ty, sc)
                                } else {
                                    *cached_win_rects.get(&notch.label).unwrap_or(&(
                                        notch.geo.x + notch.geo.w / 2.0,
                                        notch.geo.y,
                                        notch.geo.scale,
                                    ))
                                };

                                let (hit_inside, hit_near_top) =
                                    notch_hit_test(b, center_x, top_y, actual_scale, px, py);
                                if hit_near_top {
                                    near_any_top = true;
                                }
                                if hit_inside {
                                    active_window_inside = Some(notch.label.clone());
                                    break;
                                }
                            }
                        } else if rect_sweep_due {
                            for notch in &active_notches {
                                if let Some(w) = app_for_thread.get_webview_window(&notch.label) {
                                    if w.is_visible().unwrap_or(false) {
                                        enforce_window_click_through(&w, true);
                                        let _ = w.hide();
                                    }
                                }
                            }
                        }

                        if active_window_inside.is_none() && lmb_held && was_mouse_down && current_unignored_label.is_some() {
                            active_window_inside = current_unignored_label.clone();
                        }

                        let cursor_near_top = near_any_top || any_expanded;

                        let inside = active_window_inside.is_some();

                        if inside && !was_inside {
                            expand_grace_until = Instant::now() + Duration::from_millis(450);
                            _expand_grace_label = active_window_inside.clone();
                        } else if !inside && !any_expanded {
                            expand_grace_until = Instant::now();
                            _expand_grace_label = None;
                        }
                        was_inside = inside;

                        let transition_changed = active_window_inside != current_unignored_label;
                        let ct_sweep_due = last_ct_recheck.elapsed() >= Duration::from_millis(250);
                        let recheck_click_through = transition_changed || ct_sweep_due;
                        if recheck_click_through {
                            last_ct_recheck = Instant::now();
                        }
                        for notch_item in &active_notches {
                            if !recheck_click_through {
                                break;
                            }
                            let lbl = notch_item.label.as_str();
                            if let Some(hwnd) = cached_window_hwnd(
                                &app_for_thread,
                                &mut cached_own_hwnds,
                                lbl,
                            ) {
                                let should_ignore = active_window_inside.as_deref() != Some(lbl);
                                let mut need_apply = transition_changed;
                                if !need_apply {
                                    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
                                    let is_trans = (ex & (WS_EX_TRANSPARENT.0 as isize)) != 0;
                                    if is_trans != should_ignore {
                                        need_apply = true;
                                    }
                                }
                                if need_apply {
                                    apply_click_through_hwnd_direct(hwnd, should_ignore);
                                }
                            }
                        }
                        current_unignored_label = active_window_inside.clone();

                        let clicked_outside = ((mouse_down && !was_mouse_down)
                            || (!mouse_down && mouse_pressed))
                            && !inside
                            && any_expanded
                            && Instant::now() >= expand_grace_until;
                        was_mouse_down = mouse_down;

                        let caps_on = (unsafe { GetKeyState(0x14) } & 0x0001) != 0;
                        let mut caps_toggled = false;
                        if let Some(prev) = prev_caps {
                            if caps_on != prev {
                                caps_toggled = true;
                            }
                        }
                        prev_caps = Some(caps_on);

                        let mut vol_evt: Option<&str> = None;
                        if unsafe { GetAsyncKeyState(0xAF) } < 0 {
                            vol_evt = Some("vol_up");
                        } else if unsafe { GetAsyncKeyState(0xAE) } < 0 {
                            vol_evt = Some("vol_down");
                        } else if unsafe { GetAsyncKeyState(0xAD) } < 0 {
                            vol_evt = Some("vol_mute");
                        }

                        if vol_evt.is_some() && SUPPRESS_NATIVE_OSD.load(Ordering::Relaxed) {
                            island_audio::hide_native_volume_osd();
                        }

                        let mut sys_vol_update: Option<(u8, bool)> = None;
                        let vol_dirty = VOLUME_DIRTY.swap(false, Ordering::AcqRel);
                        let dev_epoch_now = island_audio::default_device_epoch();
                        if first_vol_check
                            || vol_evt.is_some()
                            || vol_dirty
                            || dev_epoch_now != vol_dev_epoch
                            || last_vol_check.elapsed() >= Duration::from_secs(5)
                        {
                            last_vol_check = Instant::now();
                            if let Some((vpct, vmuted)) = read_system_volume_and_mute_event_cached(
                                &mut cached_ep_vol,
                                &mut ep_vol_opened_at,
                                &mut vol_dev_epoch,
                            ) {
                                if first_vol_check {
                                    prev_vol = (vpct, vmuted);
                                    first_vol_check = false;
                                } else if (vpct, vmuted) != prev_vol {
                                    if vol_evt.is_none() {
                                        if vmuted != prev_vol.1 && vmuted {
                                            vol_evt = Some("vol_mute");
                                        } else if vpct > prev_vol.0 {
                                            vol_evt = Some("vol_up");
                                        } else {
                                            vol_evt = Some("vol_down");
                                        }
                                    }
                                    prev_vol = (vpct, vmuted);
                                }
                                sys_vol_update = Some((vpct, vmuted));
                            }
                        }

                        let mut pwr_update: Option<(u8, bool, bool, bool)> = None;
                        if POWER_DIRTY.swap(false, Ordering::AcqRel)
                            || last_power_check.elapsed() >= Duration::from_secs(30)
                        {
                            last_power_check = Instant::now();
                            let mut pwr = SYSTEM_POWER_STATUS::default();
                            if unsafe { GetSystemPowerStatus(&mut pwr) }.is_ok() {
                                let ac = pwr.ACLineStatus;
                                let pct = if pwr.BatteryLifePercent <= 100 {
                                    pwr.BatteryLifePercent
                                } else {
                                    100
                                };
                                let changed_ac = prev_ac.is_some() && prev_ac != Some(ac);
                                let power_saver = (pwr.SystemStatusFlag & 1) != 0;
                                prev_ac = Some(ac);
                                pwr_update = Some((pct, ac == 1, changed_ac, power_saver));
                            }
                        }

                        // Biên độ & Phổ FFT 16 dải (dùng chung từ island_audio, không mở trùng IAudioMeterInformation)
                        let audio_interval = if silent_audio_ticks < 25 {
                            Duration::from_millis(32)
                        } else {
                            Duration::from_millis(160)
                        };
                        if last_audio_check.elapsed() >= audio_interval {
                            last_audio_check = Instant::now();
                            let peak = island_audio::latest_peak();
                            let raw_u8 = (peak * 100.0).round().clamp(0.0, 100.0) as u8;
                            if raw_u8 <= 1 {
                                silent_audio_ticks = silent_audio_ticks.saturating_add(1);
                                cur_audio_peak = 0;
                                cur_audio_bands = [0; 5];
                                cur_audio_spec = [0; 16];
                            } else {
                                silent_audio_ticks = 0;
                                cur_audio_peak = (raw_u8 / 2) * 2;
                                cur_audio_bands = island_audio::latest_bands();
                                cur_audio_spec = island_audio::latest_spectrum();
                            }
                        }

                        // Đọc ảnh chụp telemetry chậm non-blocking (đã được cập nhật ở thread island-telemetry)
                        if last_tel_read.elapsed() >= Duration::from_millis(250) {
                            if let Ok(tel) = slow_tel_for_cursor.try_lock() {
                                cached_tel = tel.clone();
                                last_tel_read = Instant::now();
                            }
                        }

                        let mut emit_full_hw: Option<HardwareTick> = None;
                        let mut emit_audio_vis: Option<(AudioVisTick, bool)> = None;
                        if let Ok(mut hw) = hw_for_cursor.lock() {
                            hw.cursor_inside = inside;
                            hw.hovered_notch = active_window_inside.clone();
                            if !inside {
                                hw.file_drag_hover = false;
                                hw.hovered_notch = None;
                            }
                            if clicked_outside {
                                hw.outside_click_seq = hw.outside_click_seq.wrapping_add(1);
                            }
                            hw.caps_on = caps_on;
                            if caps_toggled {
                                hw.caps_changed_seq = hw.caps_changed_seq.wrapping_add(1);
                            }
                            if let Some((vpct, vmuted)) = sys_vol_update {
                                hw.volume_pct = vpct;
                                hw.volume_muted = vmuted;
                            }
                            if let Some(vk) = vol_evt {
                                hw.vol_seq = hw.vol_seq.wrapping_add(1);
                                hw.vol_kind = vk.to_string();
                            }
                            if let Some(ln) = lang_update.take() {
                                hw.lang_seq = hw.lang_seq.wrapping_add(1);
                                hw.lang_name = ln;
                            }
                            if let Some((pct, charging, changed_ac, power_saver)) = pwr_update {
                                hw.battery_pct = pct;
                                hw.is_charging = charging;
                                hw.is_power_saver = power_saver;
                                if changed_ac {
                                    hw.ac_changed_seq = hw.ac_changed_seq.wrapping_add(1);
                                }
                            }
                            hw.audio_peak = cur_audio_peak;
                            hw.audio_bands = cur_audio_bands;
                            hw.audio_spectrum = cur_audio_spec;
                            hw.audio_output_name = cached_tel.output_name.clone();
                            hw.brightness_pct = cached_tel.bright_pct;
                            hw.brightness_soft = cached_tel.bright_soft;
                            hw.wifi_ssid = cached_tel.wifi_ssid.clone();
                            hw.wifi_bars = cached_tel.wifi_bars;
                            hw.cpu_pct = cached_tel.cpu_pct;
                            hw.ram_pct = cached_tel.ram_pct;
                            hw.ram_used_gb_x10 = cached_tel.ram_used_gb_x10;
                            hw.ram_total_gb_x10 = cached_tel.ram_total_gb_x10;
                            hw.net_down_kbps = cached_tel.net_down_kbps;
                            hw.net_up_kbps = cached_tel.net_up_kbps;
                            hw.cam_active = cached_tel.cam_active;
                            hw.mic_active = cached_tel.mic_active;
                            hw.privacy_app = cached_tel.privacy_app.clone();
                            let core_changed = !hw_non_audio_eq(&*hw, &last_emitted_hw);
                            let audio_changed = !hw_audio_eq(&*hw, &last_emitted_hw);
                            let audio_edge = (hw.audio_peak == 0) != (last_emitted_hw.audio_peak == 0);
                            if core_changed || audio_changed {
                                last_emitted_hw = hw.clone();
                                if core_changed {
                                    emit_full_hw = Some(last_emitted_hw.clone());
                                } else {
                                    emit_audio_vis =
                                        Some((AudioVisTick::from(&last_emitted_hw), audio_edge));
                                }
                            }
                        }
                        if let Some(ref hw_payload) = emit_full_hw {
                            emit_to_allowed_windows(
                                &app_for_thread,
                                &[
                                    "main",
                                    "notch_*",
                                    "dock",
                                    "rail",
                                    "quick_panel",
                                    "desktop_widgets",
                                    "desktop_widgets_*",
                                    "scene_strip",
                                ],
                                "island-hw",
                                hw_payload,
                            );
                        } else if let Some((ref vis_payload, is_edge)) = emit_audio_vis {
                            let demanded = snapshot_visualizer_demand_windows();
                            let open_labels: Vec<String> =
                                app_for_thread.webview_windows().keys().cloned().collect();
                            let targets =
                                collect_audio_vis_targets(&open_labels, &demanded, is_edge);
                            for target in targets {
                                let _ = app_for_thread.emit_to(
                                    target.as_str(),
                                    "island-audio-vis",
                                    vis_payload,
                                );
                            }
                        }

                        let moved_ms = last_cursor_moved_at.elapsed().as_millis() as u64;
                        let near_target = cursor_near_top
                            || was_inside
                            || near_bottom
                            || near_top_edge
                            || hit_corner.is_some()
                            || cursor_near_shell_rect;
                        let idle_ms = user_idle_ms();
                        next_sleep_ms = if fs_hidden {
                            240
                        } else if (moved_ms <= 300 && near_target)
                            || mouse_down
                            || (any_expanded && moved_ms <= 400)
                        {
                            16
                        } else if idle_ms > 3_000 {
                            240
                        } else if moved_ms <= 500 {
                            48
                        } else {
                            120
                        };
                    }
                });
            }
            Ok(())
        })
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_system_media,
            get_hardware_tick,
            take_dropped_files,
            play_native_alert,
            stop_native_alert,
            set_system_volume,
            fetch_lyrics_smart,
            media_control,
            set_notch_bounds,
            set_visualizer_demand,
            save_data_file,
            save_widget_changes,
            load_data_file,
            export_backup_json,
            import_backup_json,
            log_water_drink,
            get_water_history,
            set_autostart,
            get_autostart_status,
            open_path_in_explorer,
            create_shelf_snippet,
            reveal_path_in_explorer,
            exit_app,
            center_top_window,
            list_monitors,
            set_notch_monitor,
            set_notch_monitors,
            set_hide_fullscreen,
            set_wallpaper_pause_policy,
            get_keep_awake_status,
            set_keep_awake,
            broadcast_pet_state,
            open_settings_window,
            open_music_window,
            music_state,
            music_login,
            music_disconnect,
            music_catalog,
            music_action,
            music_like_soundcloud,
            music_like_youtube,
            music_ytm_playlist_mutate,
            music_open_track,
            music_set_eq,
            close_settings_window,
            detect_device_location,
            query_ai_chat,
            read_file_for_ai,
            trim_system_memory,
            set_auto_trim_memory,
            set_global_hotkeys,
            capture_active_window,
            google_tasks_get_status,
            google_tasks_start_auth,
            google_tasks_disconnect,
            google_tasks_sync,
            calendar_get_state,
            calendar_upsert_event,
            calendar_delete_event,
            calendar_resolve_conflict,
            google_calendar_get_status,
            google_calendar_start_auth,
            google_calendar_disconnect,
            google_calendar_update_prefs,
            google_calendar_sync,
            generate_qr_svg,
            start_lan_send,
            stop_lan_send,
            quick_file_action,
            set_quick_look_enabled,
            get_quick_look_status,
            quick_look_preview_path,
            inspect_convert_targets,
            convert_shelf_files,
            cancel_file_convert,
            start_native_drag_out,
            capture_internal_screenshot,
            list_recent_screenshots,
            open_screenshots_folder,
            pick_screen_color,
            get_radio_states,
            set_radio_state,
            scan_wifi_networks,
            connect_wifi_network,
            list_bluetooth_devices,
            toggle_bluetooth_audio,
            get_display_brightness,
            set_display_brightness,
            list_audio_outputs,
            set_default_audio_output,
            list_audio_sessions,
            set_audio_session_volume,
            get_windows_dark_mode,
            set_windows_dark_mode,
            get_calendar_agenda,
            get_recycle_bin_status,
            empty_recycle_bin,
            run_system_action,
            check_app_update,
            get_update_status,
            download_app_update,
            cancel_app_update_download,
            apply_app_update,
            open_update_staging_dir,
            list_installed_apps,
            get_shell_icon,
            search_local_files,
            get_recent_files,
            get_downloads_latest,
            launch_shell_target,
            open_item_properties,
            list_clipboard_images,
            copy_clipboard_image,
            toggle_clipboard_image_pin,
            delete_clipboard_image,
            list_open_windows,
            list_windows_taskbar_pins,
            capture_window_thumb,
            activate_window,
            close_window,
            minimize_window,
            get_foreground_app_menu,
            exec_app_menu_shortcut,
            list_virtual_desktops,
            virtual_desktop_action,
            scene_focus_window,
            scene_tuck_all,
            scene_unpark_all,
            set_taskbar_hidden,
            get_taskbar_hide_status,
            set_clipboard_monitoring,
            set_clipboard_keep,
            clear_clipboard_images,
            set_island_visible,
            toggle_overlay_window,
            close_overlay_window,
            get_quick_panel_acrylic_status,
            set_quick_panel_native_acrylic,
            sync_shell_windows,
            sync_widget_windows,
            set_shell_interactive_rects,
            set_hot_corners,
            set_mac_shortcuts,
            set_suppress_native_osd,
            list_theme_packs,
            get_active_theme_state,
            pick_theme_bg_file,
            set_theme_pack_media,
            get_desktop_icons_visible,
            set_desktop_icons_visible,
            apply_theme_pack,
            undo_theme_pack,
            set_theme_layout_locked,
            stop_video_wallpaper,
            get_taskbar_glass_status,
            configure_taskbar_glass,
            restore_taskbar_glass,
            list_installed_browsers,
            open_widget_rail_item
        ])
        .build(tauri::generate_context!())
        .expect("error while building island application");

    app.run(|_, event| {
        if let tauri::RunEvent::Exit = event {
            run_shutdown_once();
        }
    });
}

#[cfg(test)]
mod island_tests {
    use super::*;

    #[test]
    fn lyrics_cache_keeps_recording_labels_even_when_cleaner_removes_brackets() {
        for video_id in [None, Some("abcdefghijk")] {
            assert_ne!(lyrics_cache_key("Song", "Singer", 198.0, video_id),
                lyrics_cache_key("Song (Lofi)", "Singer", 198.0, video_id));
        }
    }

    #[test]
    fn lyrics_queries_credit_embedded_artist_and_keep_recording_version() {
        assert_eq!(lyrics_query_metadata("Nắng Dưới Chân Mây |Lofi -|- Nguyễn Hữu Kha", "Olise"),
            ("Nắng Dưới Chân Mây Lofi".into(), "Nguyễn Hữu Kha".into()));
        assert_eq!(lyrics_query_metadata("Singer - Song", "Singer"), ("Song".into(), "Singer".into()));
        assert_eq!(lyrics_query_metadata("Song - Singer", "Singer"), ("Song".into(), "Singer".into()));
    }

    #[test]
    fn lyrics_single_lofi_track_uses_rich_providers() {
        assert!(!lyrics_title_is_playlist("Nắng Dưới Chân Mây |Lofi -|- Nguyễn Hữu Kha", 198.0));
        assert!(lyrics_title_is_playlist("Lofi playlist", 1800.0));
        assert!(lyrics_title_is_playlist("Tổng hợp nhạc", 280.0));
    }

    #[test]
    fn lyrics_cache_reloads_after_playback_duration_is_corrected() {
        assert_ne!(lyrics_cache_key("song", "artist", 240.0, Some("abcdefghijk")),
                   lyrics_cache_key("song", "artist", 260.0, Some("abcdefghijk")));
    }

    #[test]
    fn display_power_notification_handles_off_on_dim_and_ignores_other_settings() {
        struct ResetPowerState {
            off: bool,
            stage: u8,
            next_ms: u64,
            settle_ms: u64,
        }
        impl Drop for ResetPowerState {
            fn drop(&mut self) {
                DISPLAY_POWER_OFF.store(self.off, Ordering::Release);
                island_wallpaper::set_display_power_off(self.off);
                island_shell::reset_display_wake_event_for_test();
                POST_WAKE_RECOVERY_STAGE.store(self.stage, Ordering::Release);
                POST_WAKE_NEXT_MS.store(self.next_ms, Ordering::Release);
                TOPOLOGY_SETTLE_UNTIL_MS.store(self.settle_ms, Ordering::Release);
            }
        }
        let original = DISPLAY_POWER_OFF.load(Ordering::Acquire);
        let _reset = ResetPowerState {
            off: original,
            stage: POST_WAKE_RECOVERY_STAGE.load(Ordering::Acquire),
            next_ms: POST_WAKE_NEXT_MS.load(Ordering::Acquire),
            settle_ms: TOPOLOGY_SETTLE_UNTIL_MS.load(Ordering::Acquire),
        };
        POST_WAKE_RECOVERY_STAGE.store(0, Ordering::Release);

        assert!(!handle_console_display_power(CONSOLE_DISPLAY_STATE_GUID, &0u32.to_le_bytes()));
        assert!(DISPLAY_POWER_OFF.load(Ordering::Acquire));

        assert!(handle_console_display_power(CONSOLE_DISPLAY_STATE_GUID, &1u32.to_le_bytes()));
        assert!(!DISPLAY_POWER_OFF.load(Ordering::Acquire));
        assert_eq!(POST_WAKE_RECOVERY_STAGE.load(Ordering::Acquire), 1);

        for mode in [1u32, 2] {
            handle_console_display_power(CONSOLE_DISPLAY_STATE_GUID, &mode.to_le_bytes());
            assert!(!DISPLAY_POWER_OFF.load(Ordering::Acquire));
        }
        handle_console_display_power(CONSOLE_DISPLAY_STATE_GUID, &[0]);
        assert!(!DISPLAY_POWER_OFF.load(Ordering::Acquire));
        handle_console_display_power(windows::core::GUID::zeroed(), &0u32.to_le_bytes());
        assert!(!DISPLAY_POWER_OFF.load(Ordering::Acquire));
        handle_console_display_power(CONSOLE_DISPLAY_STATE_GUID, &3u32.to_le_bytes());
        assert!(!DISPLAY_POWER_OFF.load(Ordering::Acquire));
    }

    #[test]
    fn widget_geometry_uses_physical_pixels_and_negative_monitor_origins() {
        assert_eq!(widget_physical_bounds(0,0,1920,1080,1.0,48),(0,34,1920,998));
        assert_eq!(widget_physical_bounds(-1920,0,1920,1080,1.25,60),(-1920,43,1920,977));
        assert_eq!(widget_physical_bounds(0,-1080,1920,1080,1.5,0),(0,-1029,1920,1029));
    }

    #[test]
    fn physical_dpi_scope_restores_caller_context_even_when_nested() {
        use windows::Win32::UI::HiDpi::*;
        unsafe {
            let _restore=PhysicalDpiScope(GetThreadDpiAwarenessContext());
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
            {
                let _physical=PhysicalDpiScope::enter();
                assert!(AreDpiAwarenessContextsEqual(GetThreadDpiAwarenessContext(),DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).as_bool());
                {let _nested=PhysicalDpiScope::enter();}
                assert!(AreDpiAwarenessContextsEqual(GetThreadDpiAwarenessContext(),DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).as_bool());
            }
            assert!(AreDpiAwarenessContextsEqual(GetThreadDpiAwarenessContext(),DPI_AWARENESS_CONTEXT_UNAWARE).as_bool());
        }
    }

    #[test]
    fn renamed_product_keeps_legacy_profile_until_a_new_profile_exists() {
        let temp = std::env::temp_dir();
        let root = temp.join(format!("nimovay-profile-{}", base64url_no_pad(&csprng_bytes(12).unwrap())));
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(compatible_appdata_dir(&root), root.join(APP_PRODUCT_NAME));
        let legacy = root.join(LEGACY_PRODUCT_NAME);
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(legacy.join("settings.txt"), r#"{"accentColor":"purple","autostart":false}"#).unwrap();
        assert_eq!(compatible_appdata_dir(&root), legacy);
        let modern = root.join(APP_PRODUCT_NAME);
        std::fs::create_dir_all(&modern).unwrap();
        assert_eq!(compatible_appdata_dir(&root), legacy);
        std::fs::write(modern.join("settings.txt"), "{}").unwrap();
        assert_eq!(compatible_appdata_dir(&root), modern);
        assert!(std::fs::read_to_string(legacy.join("settings.txt")).unwrap().contains("purple"));
        assert!(root.starts_with(&temp) && root.file_name().unwrap().to_string_lossy().starts_with("nimovay-profile-"));
        std::fs::remove_dir_all(root).unwrap();
    }
    use std::path::{Path, PathBuf};

    #[test]
    fn shell_rect_snapshot_does_not_block_ui_writer() {
        // Model the cursor retaining its snapshot while waiting for a UI reply.
        // A live UI command must still be able to replace the shared rects.
        let snapshot = snapshot_shell_rects();
        let (tx, rx) = std::sync::mpsc::channel();
        let writer = std::thread::spawn(move || {
            let acquired = SHELL_RECTS.try_lock().is_ok();
            tx.send(acquired).unwrap();
        });
        assert!(rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            "cursor snapshot must not retain the mutex needed by UI IPC");
        writer.join().unwrap();
        drop(snapshot);
    }

    #[test]
    fn widget_snapshot_merge_preserves_independent_screen_and_option_edits() {
        let base = serde_json::json!([{"id":"w1","opts":{"color":"white","title":"A"},"monitorLayouts":{"A":{"x":10},"B":{"x":20}}}]);
        let mut a = base.clone(); a[0]["monitorLayouts"]["A"]["x"] = 111.into();
        let mut b = base.clone(); b[0]["monitorLayouts"]["B"]["x"] = 222.into();
        b[0]["opts"]["title"] = "B".into();
        let first = merge_widget_snapshots(&base.to_string(), &a.to_string(), &base.to_string()).unwrap();
        let result = merge_widget_snapshots(&base.to_string(), &b.to_string(), &first).unwrap();
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(result[0]["monitorLayouts"]["A"]["x"], 111);
        assert_eq!(result[0]["monitorLayouts"]["B"]["x"], 222);
        assert_eq!(result[0]["opts"]["title"], "B");
        assert_eq!(result[0]["opts"]["color"], "white");
    }

    #[test]
    fn widget_snapshot_merge_preserves_remote_additions_and_rejects_deleted_edits() {
        let base = r#"[{"id":"a","x":1},{"id":"b","x":2}]"#;
        let latest = r#"[{"id":"a","x":1},{"id":"b","x":2},{"id":"new","x":3}]"#;
        let result = merge_widget_snapshots(base, r#"[{"id":"a","x":9}]"#, latest).unwrap();
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(result.as_array().unwrap().len(), 2);
        assert_eq!(result[0]["x"], 9);
        assert_eq!(result[1]["id"], "new");
        assert!(merge_widget_snapshots(base, r#"[{"id":"a","x":9},{"id":"b","x":2}]"#, "[]").is_err());
        assert!(merge_widget_snapshots("[]", r#"[{"id":"a"},{"id":"a"}]"#, "[]").is_err());
    }

    #[test]
    fn qr_encodes_v1_v4_and_rejects_oversize() {
        let short_svg = island_qr::encode_svg("NIMOVAY").unwrap();
        assert!(short_svg.starts_with("<svg viewBox=\"0 0 25 25\""));
        assert!(short_svg.contains("<path fill=\"#000000\" d=\"M"));

        let m = island_qr::encode("http://192.168.1.23:54321/0123456789abcdef0123/").unwrap();
        assert_eq!(m.version, 4);
        assert_eq!(m.size, 33);

        let too_long = "x".repeat(250);
        assert!(island_qr::encode_svg(&too_long).is_err());
    }

    #[test]
    fn lan_send_helpers_sanitize_and_detect_private_ips() {
        assert!(island_send::is_private([192, 168, 1, 10]));
        assert!(island_send::is_private([10, 0, 0, 5]));
        assert!(island_send::is_private([172, 16, 0, 1]));
        assert!(!island_send::is_private([8, 8, 8, 8]));
        assert_eq!(island_send::escape_html("<a&\"'>"), "&lt;a&amp;&quot;&#39;&gt;");
        assert_eq!(island_send::pct("ảnh đẹp.png"), "%E1%BA%A3nh%20%C4%91%E1%BA%B9p.png");

        let html = island_send::build_page("tok123", &[("bao<cao>.pdf".into(), 2048)]);
        assert!(html.contains("/tok123/f/0"));
        assert!(html.contains("bao&lt;cao&gt;.pdf"));
    }

    #[test]
    fn quick_actions_compute_unique_outputs() {
        assert!(island_quick::is_image("C:\\Temp\\Photo.JPG"));
        assert!(island_quick::is_image("icon.webp"));
        assert!(!island_quick::is_image("notes.pdf"));

        let none = |_: &Path| false;
        assert_eq!(
            island_quick::output_for("C:\\Pic\\a.png", island_quick::Op::Half, "nhỏ", &none),
            PathBuf::from("C:\\Pic\\a (nhỏ).png")
        );
        assert_eq!(
            island_quick::output_for("C:\\Pic\\a.png", island_quick::Op::Jpg, "nhỏ", &none),
            PathBuf::from("C:\\Pic\\a.jpg")
        );
        let taken = |p: &Path| {
            p.to_string_lossy().ends_with("a.png") || p.to_string_lossy().ends_with("a (2).png")
        };
        assert_eq!(
            island_quick::output_for("C:\\Pic\\a.jpg", island_quick::Op::Png, "nhỏ", &taken),
            PathBuf::from("C:\\Pic\\a (3).png")
        );
        assert_eq!(
            island_quick::zip_target(
                &["C:\\Doc\\1.txt".into(), "C:\\Doc\\2.txt".into()],
                "Archive",
                &none
            ),
            Some(PathBuf::from("C:\\Doc\\Archive.zip"))
        );
    }

    #[test]
    fn privacy_parses_uwp_and_non_packaged_names() {
        assert_eq!(
            island_privacy::display_name("Microsoft.WindowsCamera_8wekyb3d8bbwe", true),
            "WindowsCamera"
        );
        assert_eq!(
            island_privacy::display_name("C:#Program Files#Zoom#bin#Zoom.exe", false),
            "Zoom"
        );
    }

    #[test]
    fn dlwatch_parses_steam_vdf_and_acf() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Steam\"\n\t}\n}";
        assert_eq!(island_dlwatch::steam_libraries(vdf), vec!["C:\\Steam"]);

        let active_acf = "\"AppState\"\n{\n\t\"name\"\t\"Hades II\"\n\t\"StateFlags\"\t\"1026\"\n\t\"BytesDownloaded\"\t\"500\"\n\t\"BytesToDownload\"\t\"1000\"\n}";
        assert_eq!(
            island_dlwatch::steam_progress(active_acf),
            Some(("Hades II".into(), 500, 1000))
        );

        let paused_acf = "\"AppState\"\n{\n\t\"name\"\t\"Hades II\"\n\t\"StateFlags\"\t\"1536\"\n\t\"BytesDownloaded\"\t\"500\"\n\t\"BytesToDownload\"\t\"1000\"\n}";
        assert_eq!(island_dlwatch::steam_progress(paused_acf), None);
    }

    #[test]
    fn autostart_normalizes_verbatim_and_checks_startup_approved() {
        let verbatim = Path::new(r"\\?\C:\Program Files\Nimovay\island.exe");
        assert_eq!(
            normalize_windows_run_exe_path(verbatim).unwrap(),
            r"C:\Program Files\Nimovay\island.exe"
        );

        let unc = Path::new(r"\\?\UNC\fileserver\apps\island.exe");
        assert_eq!(
            normalize_windows_run_exe_path(unc).unwrap(),
            r"\\fileserver\apps\island.exe"
        );

        let normal = Path::new(r"D:\Apps\Nimovay\island.exe");
        assert_eq!(
            normalize_windows_run_exe_path(normal).unwrap(),
            r"D:\Apps\Nimovay\island.exe"
        );

        assert_eq!(
            format_windows_run_value(r"C:\Program Files\Nimovay\island.exe"),
            r#""C:\Program Files\Nimovay\island.exe""#
        );

        assert_eq!(
            parse_windows_run_exe_path(r#""C:\Program Files\Nimovay\island.exe" --minimized"#),
            r"C:\Program Files\Nimovay\island.exe"
        );
        assert_eq!(
            parse_windows_run_exe_path(r"\\?\D:\Apps\island.exe"),
            r"\\?\D:\Apps\island.exe"
        );

        assert!(is_startup_approved_enabled(&[]));
        assert!(is_startup_approved_enabled(&[0x02, 0, 0, 0]));
        assert!(is_startup_approved_enabled(&[0x06, 0, 0, 0]));
        assert!(is_startup_approved_enabled(&[0x00, 0, 0, 0]));
        assert!(!is_startup_approved_enabled(&[0x01, 0, 0, 0]));
        assert!(!is_startup_approved_enabled(&[0x03, 0, 0, 0]));
        assert!(!is_startup_approved_enabled(&[0x05, 0, 0, 0]));
    }

    #[test]
    fn autostart_repair_detects_stale_exe_path_and_keeps_matching_path() {
        let cur = r"D:\Apps\Nimovay\Nimovay.exe";
        assert!(!autostart_entry_needs_repair(
            APP_PRODUCT_NAME,
            r#""D:\Apps\Nimovay\Nimovay.exe""#,
            cur,
            true,
        ));
        assert!(!autostart_entry_needs_repair(
            APP_PRODUCT_NAME,
            r#""d:\apps\nimovay\nimovay.exe""#,
            cur,
            true,
        ));
        assert!(autostart_entry_needs_repair(
            APP_PRODUCT_NAME,
            r#""C:\Old\Nimovay\Nimovay.exe""#,
            cur,
            true,
        ));
        assert!(autostart_entry_needs_repair(
            LEGACY_PRODUCT_NAME,
            r#""D:\Apps\Nimovay\Nimovay.exe""#,
            cur,
            true,
        ));
        assert!(autostart_entry_needs_repair(
            APP_PRODUCT_NAME,
            r"D:\Apps\Nimovay\Nimovay.exe",
            cur,
            true,
        ));
        assert!(autostart_entry_needs_repair(
            APP_PRODUCT_NAME,
            r#""\\?\D:\Apps\Nimovay\Nimovay.exe""#,
            cur,
            true,
        ));
        assert!(autostart_entry_needs_repair(
            APP_PRODUCT_NAME,
            r#""D:\Apps\Nimovay\Nimovay.exe""#,
            cur,
            false,
        ));
    }

    #[test]
    fn google_oauth_json_parser_supports_installed_web_and_root() {
        let installed_json = r#"{"installed":{"client_id":" 123-abc.apps.googleusercontent.com ","client_secret":" sec_installed "}}"#;
        assert_eq!(
            parse_google_client_secret_json(installed_json),
            Some(("123-abc.apps.googleusercontent.com".into(), "sec_installed".into()))
        );

        let web_json = r#"{"web":{"client_id":"456-web","client_secret":"sec_web"}}"#;
        assert_eq!(
            parse_google_client_secret_json(web_json),
            Some(("456-web".into(), "sec_web".into()))
        );

        let root_json = r#"{"client_id":"789-root","client_secret":"sec_root"}"#;
        assert_eq!(
            parse_google_client_secret_json(root_json),
            Some(("789-root".into(), "sec_root".into()))
        );

        assert_eq!(parse_google_client_secret_json(r#"{"installed":{"client_id":"only"}}"#), None);
        assert_eq!(parse_google_client_secret_json("not-json"), None);
    }

    #[test]
    fn google_oauth_creds_override_takes_precedence() {
        let cfg = GoogleTasksConfig {
            client_id: "cfg-id".into(),
            client_secret: "cfg-sec".into(),
            ..Default::default()
        };
        assert_eq!(
            resolve_google_oauth_creds(&cfg, Some(" ov-id "), Some(" ov-sec ")),
            ("ov-id".into(), "ov-sec".into())
        );
        assert_eq!(
            resolve_google_oauth_creds(&cfg, Some("  "), None),
            ("cfg-id".into(), "cfg-sec".into())
        );
    }

    #[test]
    fn dpapi_encrypt_decrypt_roundtrip_and_plaintext_compat() {
        let cfg = GoogleTasksConfig {
            client_id: "cid-1".into(),
            client_secret: "csec-1".into(),
            access_token: "ya29.test-access".into(),
            refresh_token: "1//dpapi-secret-refresh".into(),
            expires_at: 1_800_000_000,
            email: "user@example.com".into(),
            last_sync: "12:00:00".into(),
        };
        let json = serde_json::to_string_pretty(&cfg).unwrap();
        let encrypted = dpapi_encrypt_text(&json).unwrap();
        assert!(encrypted.starts_with(DPAPI_PREFIX));
        assert!(!encrypted.contains("dpapi-secret-refresh"));

        let decrypted = dpapi_decrypt_text(&encrypted).unwrap();
        assert_eq!(decrypted, json);

        assert!(dpapi_decrypt_text("not-dpapi").is_err());
        assert!(dpapi_decrypt_text("DPAPI:v1:%%%").is_err());
        assert!(dpapi_decrypt_text("DPAPI:v1:AAAA").is_err());

        let (parsed_enc, migrate_enc) = parse_google_tasks_config_raw(&encrypted);
        assert!(!migrate_enc);
        assert_eq!(parsed_enc.refresh_token, "1//dpapi-secret-refresh");
        assert_eq!(parsed_enc.email, "user@example.com");

        let (parsed_legacy, migrate_legacy) = parse_google_tasks_config_raw(&json);
        assert!(migrate_legacy);
        assert_eq!(parsed_legacy.refresh_token, "1//dpapi-secret-refresh");
        assert_eq!(parsed_legacy.client_id, "cid-1");

        let (parsed_empty_tok, migrate_empty_tok) =
            parse_google_tasks_config_raw(r#"{"email":"none@example.com"}"#);
        assert!(!migrate_empty_tok);
        assert_eq!(parsed_empty_tok.email, "none@example.com");
    }

    #[test]
    fn backup_envelope_rejects_disallowed_files_and_scrubs_secrets() {
        let vault_key = unlock_embedded_vault_key();
        let settings_payload = serde_json::json!({
            "theme": "prism",
            "googleClientId": "cid-keep",
            "googleClientSecret": "super-secret-value",
            "aiKey": "sk-test-ai-key",
            "aiApiKey": "sk-test-secondary",
            "aiEndpoint": "https://test-endpoint.example/v1"
        })
        .to_string();

        let mut map = serde_json::Map::new();
        map.insert("settings.txt".into(), serde_json::Value::String(settings_payload));
        map.insert("todo.txt".into(), serde_json::Value::String(r#"[{"text":"Task 1","done":false}]"#.into()));
        map.insert("google_tasks.txt".into(), serde_json::Value::String(r#"{"refresh_token":"should-never-export"}"#.into()));
        map.insert("google_calendar.txt".into(), serde_json::Value::String(r#"{"refresh_token":"cal-secret-never-export"}"#.into()));
        map.insert("calendar_store.json".into(), serde_json::Value::String(r#"{"events":[]}"#.into()));
        map.insert("../outside.txt".into(), serde_json::Value::String("malicious".into()));

        let exported = build_backup_envelope(map).unwrap();
        assert!(!exported.contains("super-secret-value"));
        assert!(!exported.contains("should-never-export"));
        assert!(!exported.contains("sk-test-ai-key"));
        assert!(!exported.contains("sk-test-secondary"));
        assert!(!exported.contains("https://test-endpoint.example/v1"));
        if !vault_key.is_empty() {
            assert!(!exported.contains(&vault_key));
        }
        zeroize_string(vault_key);

        let parsed: serde_json::Value = serde_json::from_str(&exported).unwrap();
        assert_eq!(parsed["schema"], BACKUP_SCHEMA_V1);
        assert_eq!(parsed["version"], env!("CARGO_PKG_VERSION"));
        assert!(parsed["exported_at"].as_u64().unwrap_or(0) > 0);
        let files = parsed["files"].as_object().unwrap();
        assert!(files.contains_key("settings.txt"));
        assert!(files.contains_key("todo.txt"));
        assert!(!files.contains_key("google_tasks.txt"));
        assert!(!files.contains_key("google_calendar.txt"));
        assert!(!files.contains_key("calendar_store.json"));
        assert!(!files.contains_key("../outside.txt"));

        let settings_out: serde_json::Value =
            serde_json::from_str(files["settings.txt"].as_str().unwrap()).unwrap();
        assert_eq!(settings_out["theme"], "prism");
        assert_eq!(settings_out["googleClientId"], "cid-keep");
        assert_eq!(settings_out["googleClientSecret"], "");
        assert_eq!(settings_out["aiKey"], "");
        assert_eq!(settings_out["aiApiKey"], "");
        assert_eq!(settings_out["aiEndpoint"], "");

        assert!(parse_and_validate_backup_envelope(r#"{"schema":"wrong","files":{}}"#).is_err());
        assert!(parse_and_validate_backup_envelope(r#"{"schema":"island-backup-v1","files":[]}"#).is_err());

        let import_json = serde_json::json!({
            "schema": BACKUP_SCHEMA_V1,
            "version": "1.3.0",
            "exported_at": 123,
            "files": {
                "settings.txt": r#"{"theme":"neon","googleClientSecret":"leak-on-import","aiKey":"sk-test-ai-key"}"#,
                "focus.txt": "{}",
                "google_tasks.txt": r#"{"refresh_token":"forbidden"}"#,
                "google_calendar.txt": r#"{"refresh_token":"forbidden-cal"}"#,
                "calendar_events.txt": "[]",
                "ai_history.txt": "[]",
                "../evil.txt": "nope"
            }
        })
        .to_string();
        let validated = parse_and_validate_backup_envelope(&import_json).unwrap();
        assert_eq!(validated.len(), 2);
        assert!(validated.iter().any(|(k, _)| k == "focus.txt"));
        assert!(!validated.iter().any(|(k, _)| {
            k == "google_tasks.txt"
                || k == "google_calendar.txt"
                || k == "calendar_events.txt"
                || k == "ai_history.txt"
                || k == "../evil.txt"
        }));
        let imported_settings = validated.iter().find(|(k, _)| k == "settings.txt").unwrap().1.as_str();
        assert!(!imported_settings.contains("leak-on-import"));
        assert!(!imported_settings.contains("sk-test-ai-key"));
        let imported_val: serde_json::Value = serde_json::from_str(imported_settings).unwrap();
        assert_eq!(imported_val["theme"], "neon");
        assert_eq!(imported_val["googleClientSecret"], "");
        assert_eq!(imported_val["aiKey"], "");
    }

    #[test]
    fn window_ipc_allowlist_enforces_exact_and_notch_prefix() {
        let allowed = &["main", "settings", "notch_*"];
        assert!(ensure_window_allowed("main", allowed).is_ok());
        assert!(ensure_window_allowed("settings", allowed).is_ok());
        assert!(ensure_window_allowed("notch_2", allowed).is_ok());
        assert!(ensure_window_allowed("notch_primary", allowed).is_ok());
        assert!(ensure_window_allowed("dock", allowed).is_err());
        assert!(ensure_window_allowed("notch", allowed).is_err());
        assert!(ensure_window_allowed("main_extra", allowed).is_err());
        assert!(ensure_window_allowed("settings_popup", &["settings"]).is_err());
    }

    #[test]
    fn shell_rect_ipc_cannot_target_another_window_or_invalid_geometry() {
        let rects = [[-20.0, 10.0, 100.0, 90.0]];
        for label in ["dock", "rail", "scene_strip", "desktop_widgets", "desktop_widgets_2"] {
            assert!(validate_shell_rect_request(label, label, &rects).is_ok());
            assert!(validate_shell_rect_request(label, "main", &rects).is_err());
        }
        for caller in ["music", "settings", "quick_search", "desktop_widgetsFake"] {
            assert!(validate_shell_rect_request(caller, caller, &rects).is_err());
        }
        assert!(validate_shell_rect_request("dock", "rail", &rects).is_err());
        assert!(validate_shell_rect_request("dock", "dock", &[[0.0, 0.0, f64::NAN, 1.0]]).is_err());
        assert!(validate_shell_rect_request("dock", "dock", &[[5.0, 0.0, 2.0, 1.0]]).is_err());
        assert!(validate_shell_rect_request("dock", "dock", &vec![[0.0; 4]; 2049]).is_err());
        assert!(validate_shell_rect_request("dock", "dock", &[]).is_ok());
    }

    #[test]
    fn notch_bounds_reject_invalid_dimensions_before_hit_test() {
        assert!(validate_notch_bounds(552.0, 161.0, Some(11.5)).is_ok());
        assert!(validate_notch_bounds(1200.0, 1000.0, None).is_ok());
        for invalid in [f64::NAN, f64::INFINITY, -1.0, 0.0, 65537.0] {
            assert!(validate_notch_bounds(invalid, 100.0, None).is_err());
            assert!(validate_notch_bounds(100.0, invalid, None).is_err());
        }
        for invalid in [f64::NAN, f64::INFINITY, -1.0, 1025.0] {
            assert!(validate_notch_bounds(100.0, 100.0, Some(invalid)).is_err());
        }
    }

    #[test]
    fn oauth_pkce_s256_matches_rfc7636_vector() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let expected = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert_eq!(pkce_s256_challenge(verifier), expected);
    }

    #[test]
    fn csprng_tokens_are_unique_and_urlsafe() {
        let mut seen = std::collections::HashSet::new();
        for _ in 0..16 {
            let t1 = base64url_no_pad(&csprng_bytes(24).unwrap());
            assert_eq!(t1.len(), 32);
            assert!(t1.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
            assert!(seen.insert(t1));

            let t2 = island_send::random_token().unwrap();
            assert_eq!(t2.len(), 22);
            assert!(t2.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
            assert!(seen.insert(t2));
        }
    }

    #[test]
    fn google_tasks_sync_preserves_dirty_on_http_error() {
        let mut item = TodoSyncItem {
            text: "Buy milk".into(),
            done: true,
            google_id: Some("gt-1".into()),
            updated: Some("2026-01-01T00:00:00Z".into()),
            local_dirty: true,
            ..Default::default()
        };

        assert!(!apply_patch_outcome(
            &mut item,
            500,
            Some("2026-01-02T00:00:00Z".into()),
            None,
        ));
        assert!(item.local_dirty);
        assert_eq!(item.updated.as_deref(), Some("2026-01-01T00:00:00Z"));

        assert!(!apply_patch_outcome(&mut item, 401, None, None));
        assert!(item.local_dirty);

        assert!(apply_patch_outcome(
            &mut item,
            200,
            Some("2026-01-03T00:00:00Z".into()),
            None,
        ));
        assert!(!item.local_dirty);
        assert_eq!(item.updated.as_deref(), Some("2026-01-03T00:00:00Z"));
    }

    #[test]
    fn atomic_write_and_backup_rollback_restore_previous_state() {
        let base = std::env::temp_dir().join(format!("island-atomic-rollback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let settings_path = base.join("settings.txt");
        let todo_path = base.join("todo.txt");
        let focus_path = base.join("focus.txt");

        atomic_write_file(&settings_path, br#"{"theme":"old"}"#).unwrap();
        assert_eq!(std::fs::read_to_string(&settings_path).unwrap(), r#"{"theme":"old"}"#);

        let entries = vec![
            ("settings.txt".to_string(), r#"{"theme":"new"}"#.to_string()),
            ("todo.txt".to_string(), r#"[{"text":"Task"}]"#.to_string()),
            ("focus.txt".to_string(), "{}".to_string()),
        ];

        let err = apply_backup_entries_transactional(&base, &entries, Some(2));
        assert!(err.is_err());
        assert_eq!(std::fs::read_to_string(&settings_path).unwrap(), r#"{"theme":"old"}"#);
        assert!(!todo_path.exists());
        assert!(!focus_path.exists());

        let ok_count = apply_backup_entries_transactional(&base, &entries, None).unwrap();
        assert_eq!(ok_count, 3);
        assert_eq!(std::fs::read_to_string(&settings_path).unwrap(), r#"{"theme":"new"}"#);
        assert_eq!(std::fs::read_to_string(&todo_path).unwrap(), r#"[{"text":"Task"}]"#);
        assert_eq!(std::fs::read_to_string(&focus_path).unwrap(), "{}");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn data_file_window_allowlist_restricts_writes_by_window() {
        for w in [
            "main",
            "notch_2",
            "settings",
            "quick_panel",
            "quick_search",
            "overlay_full",
            "dock",
            "rail",
            "desktop_widgets",
            "scene_strip",
        ] {
            assert!(ensure_data_file_window_allowed(w, "settings.txt", false).is_ok());
        }
        for w in ["main", "notch_2", "settings"] {
            assert!(ensure_data_file_window_allowed(w, "settings.txt", true).is_ok());
        }
        for w in [
            "quick_panel",
            "quick_search",
            "overlay_full",
            "dock",
            "rail",
            "desktop_widgets",
            "scene_strip",
        ] {
            assert!(ensure_data_file_window_allowed(w, "settings.txt", true).is_err());
        }

        for w in ["main", "notch_2", "settings", "quick_search", "desktop_widgets"] {
            assert!(ensure_data_file_window_allowed(w, "todo.txt", false).is_ok());
            assert!(ensure_data_file_window_allowed(w, "todo.txt", true).is_ok());
        }
        assert!(ensure_data_file_window_allowed("dock", "todo.txt", false).is_err());
        assert!(ensure_data_file_window_allowed("dock", "todo.txt", true).is_err());

        assert!(ensure_data_file_window_allowed("quick_search", "clipboard.txt", false).is_ok());
        assert!(ensure_data_file_window_allowed("desktop_widgets", "clipboard.txt", false).is_ok());
        assert!(ensure_data_file_window_allowed("quick_search", "clipboard.txt", true).is_err());
        assert!(ensure_data_file_window_allowed("desktop_widgets", "clipboard.txt", true).is_err());
        assert!(ensure_data_file_window_allowed("main", "clipboard.txt", true).is_ok());
        assert!(ensure_data_file_window_allowed("notch_3", "clipboard.txt", true).is_ok());

        assert!(ensure_data_file_window_allowed("settings", "weather.txt", false).is_ok());
        assert!(ensure_data_file_window_allowed("desktop_widgets", "weather.txt", false).is_ok());
        assert!(ensure_data_file_window_allowed("settings", "weather.txt", true).is_err());
        assert!(ensure_data_file_window_allowed("main", "weather.txt", true).is_ok());

        assert!(ensure_data_file_window_allowed("desktop_widgets", "desktop_widgets.txt", true).is_ok());
        assert!(ensure_data_file_window_allowed("desktop_widgets_2", "desktop_widgets.txt", true).is_ok());
        assert!(ensure_data_file_window_allowed("desktop_widgets_2", "weather.txt", false).is_ok());
        assert!(ensure_window_allowed("desktop_widgets_2", &["main", "settings", "desktop_widgets*"]).is_ok());
        assert!(ensure_data_file_window_allowed("dock", "desktop_widgets.txt", false).is_err());

        assert!(ensure_data_file_window_allowed("dock", "dock_pins.txt", true).is_ok());
        assert!(ensure_window_allowed("dock", &["main", "notch_*", "quick_panel", "dock", "desktop_widgets", "desktop_widgets_*", "scene_strip"]).is_ok());
        assert!(ensure_window_allowed("dock", &["dock", "quick_search", "settings", "main", "notch_*"]).is_ok());
        assert!(ensure_window_allowed("quick_panel", &["main", "settings", "quick_panel"]).is_ok());
        assert!(ensure_window_allowed("dock", &["main", "settings", "quick_panel"]).is_err());
        assert!(ensure_window_allowed("desktop_widgets", &["main", "settings", "quick_panel"]).is_err());
        assert!(ensure_data_file_window_allowed("quick_panel", "dock_pins.txt", false).is_err());

        assert!(ensure_data_file_window_allowed("quick_panel", "cc_layout.txt", true).is_ok());
        assert!(ensure_data_file_window_allowed("dock", "cc_layout.txt", false).is_err());

        assert!(ensure_data_file_window_allowed("quick_search", "quick_actions.txt", true).is_ok());
        assert!(ensure_data_file_window_allowed("rail", "quick_actions.txt", false).is_err());

        for fname in ["water.txt", "notes.txt"] {
            assert!(ensure_data_file_window_allowed("main", fname, true).is_ok());
            assert!(ensure_data_file_window_allowed("notch_2", fname, true).is_ok());
            assert!(ensure_data_file_window_allowed("settings", fname, true).is_ok());
            assert!(ensure_data_file_window_allowed("desktop_widgets", fname, true).is_ok());
            assert!(ensure_data_file_window_allowed("desktop_widgets_2", fname, false).is_ok());
            assert!(ensure_data_file_window_allowed("dock", fname, false).is_err());
        }
        for fname in ["focus.txt", "shelf.txt", "notifications.txt", "ai_history.txt"] {
            assert!(ensure_data_file_window_allowed("main", fname, true).is_ok());
            assert!(ensure_data_file_window_allowed("notch_2", fname, true).is_ok());
            assert!(ensure_data_file_window_allowed("settings", fname, true).is_ok());
            assert!(ensure_data_file_window_allowed("desktop_widgets", fname, false).is_err());
            assert!(ensure_data_file_window_allowed("dock", fname, false).is_err());
        }

        let hw_a = HardwareTick::default();
        let mut hw_b = hw_a.clone();
        assert!(hw_non_audio_eq(&hw_a, &hw_b));
        hw_b.is_power_saver = true;
        assert!(!hw_non_audio_eq(&hw_a, &hw_b));
        let media_def = MediaInfo::default();
        assert!(!media_def.shuffle && !media_def.can_shuffle);

        assert!(ensure_data_file_window_allowed("main", "google_tasks.txt", false).is_err());
        assert!(ensure_data_file_window_allowed("settings", "google_calendar.txt", false).is_err());
        assert!(ensure_data_file_window_allowed("main", "calendar_events.txt", false).is_err());
        assert!(ensure_data_file_window_allowed("settings", "../evil.txt", true).is_err());
    }

    #[test]
    fn rail_shortcut_validation_enforces_safe_urls_browsers_and_paths() {
        assert_eq!(
            validate_rail_shortcut("url", "https://www.youtube.com", Some("default")),
            Ok(RailLaunchPlan::ExplorerArg("https://www.youtube.com/".to_string()))
        );
        assert!(validate_rail_shortcut("url", "javascript:alert(1)", None).is_err());
        assert!(validate_rail_shortcut("url", "file:///C:/Windows/win.ini", None).is_err());
        assert!(validate_rail_shortcut("url", "https://www.youtube.com\n--evil", None).is_err());
        assert!(validate_rail_shortcut("url", "https://www.youtube.com", Some(r"\\evil\share\b.exe")).is_err());

        assert_eq!(
            validate_rail_shortcut("folder", "shell:Downloads", None),
            Ok(RailLaunchPlan::ExplorerArg("shell:Downloads".to_string()))
        );
        assert!(validate_rail_shortcut("folder", "shell:ControlPanelFolder", None).is_err());
        assert!(validate_rail_shortcut("folder", r"\\server\share", None).is_err());

        assert!(validate_rail_shortcut("app", r"C:\Windows\System32\calc.bat", None).is_err());
        assert!(validate_rail_shortcut("app", r"\\evil\app.exe", None).is_err());

        let browsers = detect_installed_browsers();
        assert_eq!(browsers[0].id, "default");
        if let Some(real_browser) = browsers.iter().find(|b| !b.exe_path.is_empty()) {
            assert_eq!(
                validate_rail_shortcut("url", "https://www.youtube.com", Some(&real_browser.id)),
                Ok(RailLaunchPlan::ProgramWithArg {
                    exe: real_browser.exe_path.clone(),
                    arg: Some("https://www.youtube.com/".to_string()),
                })
            );
        }
    }

    #[test]
    fn google_tasks_concurrent_merge_preserves_inflight_local_edits() {
        let merged = vec![
            TodoSyncItem {
                text: "Remote synced task".into(),
                done: false,
                google_id: Some("gt-1".into()),
                updated: Some("2026-12-04T09:00:00Z".into()),
                local_dirty: false,
                ..Default::default()
            },
            TodoSyncItem {
                text: "Unchanged remote task".into(),
                done: true,
                google_id: Some("gt-2".into()),
                updated: Some("2026-12-04T09:00:00Z".into()),
                local_dirty: false,
                ..Default::default()
            },
            TodoSyncItem {
                text: "Pay bill".into(),
                done: false,
                google_id: Some("gt-3".into()),
                local_dirty: false,
                ..Default::default()
            },
        ];

        let disk_latest = vec![
            TodoSyncItem {
                text: "Remote synced task (edited in-flight)".into(),
                done: true,
                google_id: Some("gt-1".into()),
                notes: Some("Keep this edit".into()),
                due: Some("2026-12-05T00:00:00Z".into()),
                local_dirty: true,
                ..Default::default()
            },
            TodoSyncItem {
                text: "Stale disk version".into(),
                done: false,
                google_id: Some("gt-2".into()),
                local_dirty: false,
                ..Default::default()
            },
            TodoSyncItem {
                text: "pay bill".into(),
                done: true,
                google_id: None,
                local_dirty: true,
                ..Default::default()
            },
            TodoSyncItem {
                text: "Brand new in-flight task".into(),
                done: false,
                google_id: None,
                local_dirty: true,
                ..Default::default()
            },
        ];

        let out = merge_concurrent_local_todos(merged, disk_latest);
        assert_eq!(out.len(), 4);

        let gt1 = out.iter().find(|t| t.google_id.as_deref() == Some("gt-1")).unwrap();
        assert_eq!(gt1.text, "Remote synced task (edited in-flight)");
        assert!(gt1.done);
        assert_eq!(gt1.notes.as_deref(), Some("Keep this edit"));
        assert_eq!(gt1.due.as_deref(), Some("2026-12-05T00:00:00Z"));
        assert!(gt1.local_dirty);

        let gt2 = out.iter().find(|t| t.google_id.as_deref() == Some("gt-2")).unwrap();
        assert_eq!(gt2.text, "Unchanged remote task");
        assert!(gt2.done);
        assert!(!gt2.local_dirty);

        let gt3 = out.iter().find(|t| t.google_id.as_deref() == Some("gt-3")).unwrap();
        assert!(gt3.done);
        assert!(gt3.local_dirty);

        let added = out.iter().find(|t| t.text == "Brand new in-flight task").unwrap();
        assert!(added.google_id.is_none());
        assert!(added.local_dirty);
    }

    #[test]
    fn google_tasks_sync_payload_diffs_and_serializes_title_notes_and_due() {
        let mut local = TodoSyncItem {
            text: "Gửi báo cáo tuần".into(),
            done: false,
            google_id: Some("gt-42".into()),
            updated: Some("2026-12-08T01:00:00Z".into()),
            notes: Some("Đính kèm bảng số liệu".into()),
            due: Some("2026-12-10".into()),
            local_dirty: true,
        };
        let remote = RemoteGoogleTask {
            id: "gt-42".into(),
            title: "Gửi báo cáo tuần".into(),
            done: false,
            updated: Some("2026-12-08T01:00:00Z".into()),
            notes: Some("Đính kèm bảng số liệu".into()),
            due: Some("2026-12-10T00:00:00.000Z".into()),
            position: "000001".into(),
        };
        assert!(!google_task_differs_from_remote(&local, &remote));

        local.due = Some("2026-12-12".into());
        assert!(google_task_differs_from_remote(&local, &remote));
        let patch_set = build_google_task_patch_body("gt-42", &local);
        assert_eq!(patch_set["id"], "gt-42");
        assert_eq!(patch_set["title"], "Gửi báo cáo tuần");
        assert_eq!(patch_set["status"], "needsAction");
        assert!(patch_set["completed"].is_null());
        assert_eq!(patch_set["notes"], "Đính kèm bảng số liệu");
        assert_eq!(patch_set["due"], "2026-12-12T00:00:00.000Z");

        local.notes = None;
        local.due = None;
        let patch_clear = build_google_task_patch_body("gt-42", &local);
        assert_eq!(patch_clear["notes"], "");
        assert!(patch_clear["due"].is_null());

        local.notes = Some("  Việc mới  ".into());
        local.due = Some("2026-12-15".into());
        let post_body = build_google_task_post_body(&local);
        assert_eq!(post_body["title"], "Gửi báo cáo tuần");
        assert_eq!(post_body["notes"], "Việc mới");
        assert_eq!(post_body["due"], "2026-12-15T00:00:00.000Z");
    }

    #[test]
    fn backup_journal_recovers_after_simulated_crash_and_reports_rollback_errors() {
        let base = std::env::temp_dir().join(format!("island-backup-journal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let settings_path = base.join("settings.txt");
        let todo_path = base.join("todo.txt");
        let journal_path = base.join(BACKUP_JOURNAL_FILE);

        // 1. Simulate interrupted backup crash: journal records old state before crash
        atomic_write_file(&settings_path, br#"{"theme":"corrupted-mid-backup"}"#).unwrap();
        atomic_write_file(&todo_path, br#"[{"text":"Partial"}]"#).unwrap();
        let crash_journal = vec![
            (
                "settings.txt".to_string(),
                Some(base64_encode(br#"{"theme":"original"}"#)),
            ),
            ("todo.txt".to_string(), None),
        ];
        atomic_write_file(&journal_path, &serde_json::to_vec(&crash_journal).unwrap()).unwrap();

        assert!(recover_interrupted_backup_if_needed(&base).unwrap());
        assert_eq!(
            std::fs::read_to_string(&settings_path).unwrap(),
            r#"{"theme":"original"}"#
        );
        assert!(!todo_path.exists());
        assert!(!journal_path.exists());
        assert!(!recover_interrupted_backup_if_needed(&base).unwrap());

        // 2. Rollback failure preserves journal and reports explicit rollback error
        let entries = vec![
            ("settings.txt".to_string(), r#"{"theme":"new"}"#.to_string()),
            ("todo.txt".to_string(), r#"[{"text":"Task"}]"#.to_string()),
        ];
        let err = apply_backup_entries_with_hook(&base, &entries, Some(1), || {
            let _ = std::fs::remove_file(&settings_path);
            let _ = std::fs::create_dir_all(&settings_path);
            let _ = std::fs::write(settings_path.join("blocker.txt"), b"lock");
        })
        .unwrap_err();
        assert!(err.contains("lỗi rollback:"), "unexpected err: {}", err);
        assert!(err.contains("settings.txt"), "missing target in err: {}", err);
        assert!(journal_path.exists());

        // 3. Recovery also reports errors and keeps journal while target is blocked
        let rec_err = recover_interrupted_backup_if_needed(&base).unwrap_err();
        assert!(rec_err.contains("settings.txt"));
        assert!(journal_path.exists());

        // 4. Once blocker is cleared, recovery finishes and cleans journal
        let _ = std::fs::remove_dir_all(&settings_path);
        assert!(recover_interrupted_backup_if_needed(&base).unwrap());
        assert_eq!(
            std::fs::read_to_string(&settings_path).unwrap(),
            r#"{"theme":"original"}"#
        );
        assert!(!journal_path.exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn lan_send_ttl_enforces_idle_and_hard_max_lifetime() {
        assert_eq!(island_send::LAN_SEND_IDLE_TTL_SECS, 300);
        assert_eq!(island_send::LAN_SEND_MAX_LIFETIME_SECS, 900);

        assert!(!island_send::is_lan_session_expired(0, 0, 0));
        assert!(!island_send::is_lan_session_expired(299, 299, 0));
        assert!(island_send::is_lan_session_expired(300, 300, 0));
        assert!(island_send::is_lan_session_expired(450, 301, 0));

        // Active download keeps session alive past idle TTL until hard max lifetime
        assert!(!island_send::is_lan_session_expired(450, 400, 1));
        assert!(!island_send::is_lan_session_expired(899, 899, 1));

        // Hard ceiling expires session regardless of active downloads or recent auth activity
        assert!(island_send::is_lan_session_expired(900, 0, 1));
        assert!(island_send::is_lan_session_expired(905, 5, 2));
        assert!(island_send::is_lan_session_expired(900, 0, 0));
    }
}

#[cfg(test)]
mod wallpaper_cover_tests {
    use super::*;
    #[test]
    #[ignore = "Creates a temporary offscreen native window to exercise desktop enumeration"]
    fn live_cover_scan_excludes_own_hidden_and_minimized_windows() {
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, SW_HIDE, SW_MINIMIZE, SW_SHOWNOACTIVATE, ShowWindow,
            WINDOW_EX_STYLE, WS_POPUP, WS_VISIBLE,
        };
        use windows::core::w;
        unsafe {
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("Nimovay T041 cover test"),
                WS_POPUP | WS_VISIBLE,
                -6000,
                -6000,
                640,
                360,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            struct Owned(windows::Win32::Foundation::HWND);
            impl Drop for Owned {
                fn drop(&mut self) {
                    unsafe {
                        let _ = DestroyWindow(self.0);
                    }
                }
            }
            let _owned = Owned(hwnd);
            let monitors = [island_themes::MonitorViewport {
                id: "T041:OFFSCREEN".into(),
                friendly_name: "Test".into(),
                x: -6000,
                y: -6000,
                phys_w: 640,
                phys_h: 360,
                scale_factor: 1.0,
                monitor_index: 0,
            }];
            assert_eq!(
                detect_wallpaper_covered_monitors(&[], &monitors),
                vec![monitors[0].stable_id()]
            );
            assert_eq!(
                detect_monitor_cover_and_maximized(&[], &monitors),
                (vec![monitors[0].stable_id()], Vec::new())
            );
            assert!(detect_wallpaper_covered_monitors(&[hwnd.0 as isize], &monitors).is_empty());
            assert_eq!(
                detect_monitor_cover_and_maximized(&[hwnd.0 as isize], &monitors),
                (Vec::new(), Vec::new())
            );
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
            assert!(detect_wallpaper_covered_monitors(&[], &monitors).is_empty());
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = ShowWindow(hwnd, SW_HIDE);
            assert!(detect_wallpaper_covered_monitors(&[], &monitors).is_empty());
        }
    }

    #[test]
    fn taskbar_glass_ipc_allowlist_and_maximized_detection() {
        // IPC window allowlist: settings and main allowed; music / dock / desktop_widgets* rejected
        assert!(ensure_taskbar_glass_window_allowed("settings").is_ok());
        assert!(ensure_taskbar_glass_window_allowed("main").is_ok());
        assert!(ensure_taskbar_glass_window_allowed("music").is_err());
        assert!(ensure_taskbar_glass_window_allowed("dock").is_err());
        assert!(ensure_taskbar_glass_window_allowed("desktop_widgets").is_err());
        assert!(ensure_taskbar_glass_window_allowed("desktop_widgets_2").is_err());
        assert!(ensure_taskbar_glass_window_allowed("quick_panel").is_err());
        assert!(ensure_taskbar_glass_window_allowed("quick_search").is_err());
        assert!(ensure_taskbar_glass_window_allowed("rail").is_err());
        assert!(ensure_taskbar_glass_window_allowed("notch_2").is_err());
        assert!(ensure_taskbar_glass_window_allowed("settings_extra").is_err());

        // Maximized detection helper matches zoomed window covering work area (including +/-2px border tolerance)
        let display = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        };
        let zoomed_win = RECT {
            left: -8,
            top: -8,
            right: 1928,
            bottom: 1040,
        };
        assert!(maximized_cover_matches(&zoomed_win, &work, true));
        assert!(maximized_cover_matches(&work, &work, true));
        assert!(!maximized_cover_matches(&zoomed_win, &work, false));
        assert!(!maximized_cover_matches(
            &RECT {
                left: 100,
                top: 100,
                right: 1800,
                bottom: 900,
            },
            &work,
            true
        ));
        assert!(!maximized_cover_matches(&zoomed_win, &display, false));

        // Synthetic offscreen monitors scan cleanly without shell/own false positives
        let offscreen_mons = [island_themes::MonitorViewport {
            id: "TB_GLASS:OFFSCREEN".into(),
            friendly_name: "Offscreen".into(),
            x: -29000,
            y: -29000,
            phys_w: 320,
            phys_h: 240,
            scale_factor: 1.0,
            monitor_index: 0,
        }];
        let (covered, maximized) = detect_monitor_cover_and_maximized(&[], &offscreen_mons);
        assert!(covered.is_empty());
        assert!(maximized.is_empty());
    }
    #[test]
    fn cover_detects_borderless_and_maximized_work_area() {
        let display = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        let work = RECT {
            bottom: 1040,
            ..display
        };
        let auto_hide_max = RECT {
            bottom: 1072,
            ..display
        };
        let half_snapped = RECT {
            right: -960,
            ..work
        };
        assert!(wallpaper_cover_matches(&display, &display, &work, false));
        assert!(wallpaper_cover_matches(&work, &display, &work, true));
        assert!(wallpaper_cover_matches(&auto_hide_max, &display, &display, true));
        assert!(wallpaper_cover_matches(&work, &display, &work, false));
        assert!(!wallpaper_cover_matches(&half_snapped, &display, &work, false));
        assert!(!wallpaper_cover_matches(
            &RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080
            },
            &display,
            &work,
            true
        ));
        assert!(!wallpaper_cover_matches(
            &RECT {
                left: -1800,
                top: 30,
                right: -100,
                bottom: 1000
            },
            &display,
            &work,
            true
        ));
    }

    #[test]
    fn wallpaper_pause_policy_maps_off_monitor_and_all_modes() {
        assert_eq!(parse_wallpaper_pause_policy("off"), (WALLPAPER_PAUSE_OFF, "off"));
        assert_eq!(parse_wallpaper_pause_policy("MONITOR"), (WALLPAPER_PAUSE_MONITOR, "monitor"));
        assert_eq!(parse_wallpaper_pause_policy("all"), (WALLPAPER_PAUSE_ALL, "all"));
        assert_eq!(parse_wallpaper_pause_policy("anything"), (WALLPAPER_PAUSE_ALL, "all"));

        let covered = vec!["MON:A".to_string()];
        assert_eq!(compute_wallpaper_pause_target(WALLPAPER_PAUSE_OFF, &covered), (false, vec![]));
        assert_eq!(
            compute_wallpaper_pause_target(WALLPAPER_PAUSE_MONITOR, &covered),
            (false, covered.clone())
        );
        assert_eq!(
            compute_wallpaper_pause_target(WALLPAPER_PAUSE_ALL, &covered),
            (true, covered)
        );
        assert_eq!(compute_wallpaper_pause_target(WALLPAPER_PAUSE_ALL, &[]), (false, vec![]));

        let merged = merge_covered_and_fullscreen_monitors(&[], &["MON:B".to_string(), "MON:B".to_string()]);
        assert_eq!(merged, vec!["MON:B".to_string()]);
        assert_eq!(
            compute_wallpaper_pause_target(WALLPAPER_PAUSE_ALL, &merged),
            (true, vec!["MON:B".to_string()])
        );
    }

    #[test]
    fn notch_bounds_top_offset_and_collapsed_clamp_hit_test() {
        let b = NotchBounds {
            width: 220.0,
            height: 84.0,
            expanded: false,
            top_offset: 12.0,
        };
        let cx = 960.0;
        let top_y = 0.0;
        let scale = 1.5;

        // Gap above floating notch (0..18px minus 4px tolerance) stays click-through.
        let (inside_gap, near_gap) = notch_hit_test(b, cx, top_y, scale, cx, 8.0);
        assert!(!inside_gap);
        assert!(near_gap);

        // Shifted top (12 * 1.5 = 18.0) through expanded collapsed height (84 + 6) * 1.5 = 135.0 -> hits.
        let (inside_mid, _) = notch_hit_test(b, cx, top_y, scale, cx, 22.0);
        assert!(inside_mid);

        // Height 84 > old 56 clamp must remain clickable up to 96 logical height.
        let (inside_lower, _) = notch_hit_test(b, cx, top_y, scale, cx, 145.0);
        assert!(inside_lower);

        // Beyond 18 + (84 + 6) * 1.5 = 153.0 -> outside.
        let (inside_below, _) = notch_hit_test(b, cx, top_y, scale, cx, 160.0);
        assert!(!inside_below);

        // Collapsed height clamps at 96.0 max.
        let tall = NotchBounds {
            width: 220.0,
            height: 150.0,
            expanded: false,
            top_offset: 0.0,
        };
        let (tall_within_96, _) = notch_hit_test(tall, cx, 0.0, 1.0, cx, 98.0);
        let (tall_past_96, _) = notch_hit_test(tall, cx, 0.0, 1.0, cx, 105.0);
        assert!(tall_within_96);
        assert!(!tall_past_96);
    }

    #[test]
    fn visualizer_demand_tracks_multiple_windows_cleanly() {
        let mut set = HashSet::new();
        assert!(update_visualizer_demand_in_set(&mut set, "main", true));
        assert!(update_visualizer_demand_in_set(&mut set, "notch_2", true));
        assert!(update_visualizer_demand_in_set(
            &mut set,
            "desktop_widgets_1",
            true
        ));
        assert!(update_visualizer_demand_in_set(&mut set, "main", false));
        assert!(update_visualizer_demand_in_set(&mut set, "notch_2", false));
        assert!(!update_visualizer_demand_in_set(
            &mut set,
            "desktop_widgets_1",
            false
        ));

        let allowed = &["main", "notch_*", "desktop_widgets", "desktop_widgets_*"];
        assert!(ensure_window_allowed("main", allowed).is_ok());
        assert!(ensure_window_allowed("notch_3", allowed).is_ok());
        assert!(ensure_window_allowed("desktop_widgets", allowed).is_ok());
        assert!(ensure_window_allowed("desktop_widgets_2", allowed).is_ok());
        assert!(ensure_window_allowed("settings", allowed).is_err());
        assert!(ensure_window_allowed("quick_panel", allowed).is_err());
        assert!(ensure_window_allowed("dock", allowed).is_err());
    }

    #[test]
    fn audio_vis_routing_excludes_non_visualizer_windows_and_preserves_multi_window_demand() {
        let mut a = HardwareTick::default();
        let mut b = HardwareTick::default();
        a.cpu_pct = 12;
        b.cpu_pct = 12;
        b.audio_peak = 64;
        b.audio_bands = [10, 20, 30, 40, 50];
        b.audio_spectrum = [5; 16];
        assert!(hw_non_audio_eq(&a, &b));
        assert!(!hw_audio_eq(&a, &b));

        b.cursor_inside = true;
        assert!(!hw_non_audio_eq(&a, &b));

        let open: Vec<String> = [
            "main",
            "notch_2",
            "desktop_widgets",
            "desktop_widgets_2",
            "dock",
            "rail",
            "quick_panel",
            "scene_strip",
            "settings",
            "music",
            "overlay_full",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();

        let mut demanded = HashSet::new();
        demanded.insert("notch_2".to_string());
        demanded.insert("desktop_widgets_2".to_string());
        // Even if someone inserts a non-visualizer label into demanded, it must be filtered out.
        demanded.insert("rail".to_string());

        let steady = collect_audio_vis_targets(&open, &demanded, false);
        assert_eq!(steady, vec!["notch_2", "desktop_widgets_2"]);

        let edge = collect_audio_vis_targets(&open, &demanded, true);
        assert_eq!(
            edge,
            vec!["main", "notch_2", "desktop_widgets", "desktop_widgets_2"]
        );
    }

    #[test]
    fn photo_data_url_and_widget_sanitizer_enforce_limits_and_preserve_fields() {
        assert!(validate_photo_data_url("data:image/png;base64,SGVsbG8="));
        assert!(validate_photo_data_url("data:image/jpeg;base64,AAAA"));
        assert!(validate_photo_data_url("data:image/webp;base64,AAAA"));
        assert!(validate_photo_data_url("data:image/gif;base64,AAAA"));

        assert!(!validate_photo_data_url("data:image/svg+xml;base64,AAAA"));
        assert!(!validate_photo_data_url("javascript:alert(1)"));
        assert!(!validate_photo_data_url("data:image/png;base64,"));
        assert!(!validate_photo_data_url("data:image/png;base64,SGVs\"bG8="));
        assert!(!validate_photo_data_url("data:image/png;base64,SGVs<bG8="));
        assert!(!validate_photo_data_url("data:image/png;base64,SGVs bG8="));
        let oversize_photo = format!(
            "data:image/png;base64,{}",
            "A".repeat(MAX_WIDGET_PHOTO_DATA_URL_BYTES + 1)
        );
        assert!(!validate_photo_data_url(&oversize_photo));

        let raw_widgets = serde_json::json!([
            {
                "id": "w-good",
                "kind": "photo",
                "x": 120,
                "y": 80,
                "opts": {
                    "label": "Vacation",
                    "photoDataUrl": "data:image/png;base64,SGVsbG8=",
                    "color1": "#0a84ff",
                    "color2": "rgba(10, 20, 30, 0.5)",
                    "colorBg": "#f8fafc",
                    "colorMuted": "#475569",
                    "colorPreset": "ink_slate"
                }
            },
            {
                "id": "w-bad",
                "kind": "note",
                "opts": {
                    "photoDataUrl": "data:image/svg+xml;base64,AAAA",
                    "color1": "red; background:url(https://evil.tld)",
                    "color2": "#123456",
                    "colorBg": "expression(alert(1))",
                    "colorMuted": "#64748b",
                    "colorPreset": "bad preset <script>"
                }
            }
        ])
        .to_string();

        let sanitized = sanitize_desktop_widgets_json(&raw_widgets).unwrap();
        let parsed: Vec<serde_json::Value> = serde_json::from_str(&sanitized).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(
            parsed[0]["opts"]["photoDataUrl"].as_str(),
            Some("data:image/png;base64,SGVsbG8=")
        );
        assert_eq!(parsed[0]["opts"]["color1"].as_str(), Some("#0a84ff"));
        assert_eq!(
            parsed[0]["opts"]["color2"].as_str(),
            Some("rgba(10, 20, 30, 0.5)")
        );
        assert_eq!(parsed[0]["opts"]["colorBg"].as_str(), Some("#f8fafc"));
        assert_eq!(parsed[0]["opts"]["colorMuted"].as_str(), Some("#475569"));
        assert_eq!(parsed[0]["opts"]["colorPreset"].as_str(), Some("ink_slate"));
        assert_eq!(parsed[0]["opts"]["label"].as_str(), Some("Vacation"));

        assert!(parsed[1]["opts"].get("photoDataUrl").is_none());
        assert!(parsed[1]["opts"].get("color1").is_none());
        assert_eq!(parsed[1]["opts"]["color2"].as_str(), Some("#123456"));
        assert!(parsed[1]["opts"].get("colorBg").is_none());
        assert_eq!(parsed[1]["opts"]["colorMuted"].as_str(), Some("#64748b"));
        assert!(parsed[1]["opts"].get("colorPreset").is_none());

        assert!(sanitize_desktop_widgets_json("{}").is_err());
        let too_many: Vec<serde_json::Value> = (0..=MAX_WIDGET_COUNT)
            .map(|i| serde_json::json!({ "id": format!("w-{i}"), "kind": "clock" }))
            .collect();
        assert!(sanitize_desktop_widgets_json(&serde_json::to_string(&too_many).unwrap()).is_err());
        let big_widgets = format!("[{}]", " ".repeat(MAX_WIDGET_JSON_BYTES + 1));
        assert!(sanitize_desktop_widgets_json(&big_widgets).is_err());

        let big_backup = " ".repeat(MAX_BACKUP_JSON_BYTES + 1);
        assert!(parse_and_validate_backup_envelope(&big_backup).is_err());

        let env_json = serde_json::json!({
            "schema": BACKUP_SCHEMA_V1,
            "files": {
                "desktop_widgets.txt": raw_widgets,
                "settings.txt": r#"{"theme":"dark","googleClientSecret":"sec-val","aiKey":"k"}"#
            }
        })
        .to_string();
        let parsed_env = parse_and_validate_backup_envelope(&env_json).unwrap();
        let w_entry = parsed_env
            .iter()
            .find(|(k, _)| k == "desktop_widgets.txt")
            .unwrap();
        let w_arr: Vec<serde_json::Value> = serde_json::from_str(&w_entry.1).unwrap();
        assert!(w_arr[1]["opts"].get("photoDataUrl").is_none());
        let s_entry = parsed_env.iter().find(|(k, _)| k == "settings.txt").unwrap();
        let s_obj: serde_json::Value = serde_json::from_str(&s_entry.1).unwrap();
        assert_eq!(s_obj["googleClientSecret"].as_str(), Some(""));
        assert_eq!(s_obj["aiKey"].as_str(), Some(""));
    }

    #[test]
    fn ipc_validation_blocks_spoofing_and_injection() {
        assert!(validate_close_overlay_request("quick_search", "quick_search").is_ok());
        assert!(validate_close_overlay_request("quick_panel", "quick_panel").is_ok());
        assert!(validate_close_overlay_request("overlay_full", "overlay_full").is_ok());
        assert!(validate_close_overlay_request("quick_search", "overlay_full").is_err());
        assert!(validate_close_overlay_request("quick_search", "all").is_err());
        assert!(validate_close_overlay_request("dock", "quick_search").is_err());
        assert!(validate_close_overlay_request("settings", "quick_panel").is_err());

        assert!(validate_open_path_for_window("desktop_widgets", "shell:RecycleBinFolder").is_ok());
        assert!(validate_open_path_for_window("desktop_widgets_2", "https://www.youtube.com").is_ok());
        assert!(validate_open_path_for_window("desktop_widgets", "https://evil.com").is_err());
        assert!(validate_open_path_for_window("desktop_widgets", r"\\server\share\a").is_err());

        assert!(validate_open_path_for_window("settings", "https://example.com/help").is_ok());
        assert!(validate_open_path_for_window("settings", "http://example.com").is_err());
        assert!(validate_open_path_for_window("settings", "file:///C:/Windows/win.ini").is_err());
        assert!(validate_open_path_for_window("settings", "https://u:p@example.com").is_err());
        assert!(validate_open_path_for_window("settings", r"C:\Windows\notepad.exe").is_err());

        let tmp_dir = std::env::temp_dir().join(format!("island-ipc-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let safe_txt = tmp_dir.join("note.txt");
        let evil_bat = tmp_dir.join("evil.bat");
        std::fs::write(&safe_txt, b"ok").unwrap();
        std::fs::write(&evil_bat, b"@echo hi").unwrap();

        assert!(validate_open_path_for_window("main", safe_txt.to_str().unwrap()).is_ok());
        assert!(validate_open_path_for_window("notch_2", "https://meet.google.com/abc").is_ok());
        assert!(validate_open_path_for_window("main", evil_bat.to_str().unwrap()).is_err());
        assert!(validate_open_path_for_window("main", r"\\10.0.0.1\share\x").is_err());
        assert!(validate_open_path_for_window("main", "//host/share/x").is_err());
        assert!(validate_open_path_for_window("main", "file:///C:/x").is_err());
        assert!(validate_open_path_for_window("main", "http://example.com").is_err());
        assert!(validate_open_path_for_window("dock", "https://example.com").is_err());
        assert!(validate_open_path_for_window("rail", "shell:Downloads").is_err());

        let _ = std::fs::remove_dir_all(&tmp_dir);

        assert!(sanitize_shelf_url("https://example.com/a?x=1").is_ok());
        assert!(sanitize_shelf_url("http://example.com").is_ok());
        assert!(sanitize_shelf_url("https://example.com\r\nIconFile=C:\\evil.exe").is_err());
        assert!(sanitize_shelf_url("https://example.com\nevil=1").is_err());
        assert!(sanitize_shelf_url("javascript:alert(1)").is_err());
        assert!(sanitize_shelf_url("file:///C:/secret.txt").is_err());
    }

    #[test]
    fn lan_send_token_and_loopback_abort_on_stop_or_expiry() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::{Arc, Mutex};
        use std::time::{Duration, Instant};

        assert!(island_send::constant_time_eq("abcDEF123", "abcDEF123"));
        assert!(!island_send::constant_time_eq("abcDEF123", "abcDEF124"));
        assert!(!island_send::constant_time_eq("abc", "abcdef"));

        let tmp_dir = std::env::temp_dir().join(format!("island-send-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let file_path = tmp_dir.join("payload.bin");
        let payload = vec![b'Z'; 24 * 1024 * 1024];
        std::fs::write(&file_path, &payload).unwrap();

        let tok = island_send::random_token().unwrap();
        let sh = Arc::new(island_send::Shared {
            progress_cb: None,
            files: vec![(
                file_path.to_string_lossy().to_string(),
                "payload.bin".to_string(),
                payload.len() as u64,
            )],
            reached: Mutex::new(vec![0]),
            active: Mutex::new(0),
            last: Mutex::new(Instant::now()),
            started_at: Instant::now(),
        });

        // 1) Wrong token returns 404 and valid token root returns 200
        {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let sh_c = sh.clone();
            let tok_c = tok.clone();
            let srv = std::thread::spawn(move || {
                let (conn, _) = listener.accept().unwrap();
                let stop = AtomicBool::new(false);
                island_send::serve(conn, &tok_c, &sh_c, &stop, Instant::now());
            });
            let mut client = TcpStream::connect(addr).unwrap();
            client
                .write_all(b"GET /wrongtoken/f/0 HTTP/1.1\r\nHost: localhost\r\n\r\n")
                .unwrap();
            let mut resp = String::new();
            client.read_to_string(&mut resp).unwrap();
            assert!(resp.starts_with("HTTP/1.1 404"));
            srv.join().unwrap();

            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let sh_c = sh.clone();
            let tok_c = tok.clone();
            let srv = std::thread::spawn(move || {
                let (conn, _) = listener.accept().unwrap();
                let stop = AtomicBool::new(false);
                island_send::serve(conn, &tok_c, &sh_c, &stop, Instant::now());
            });
            let mut client = TcpStream::connect(addr).unwrap();
            client
                .write_all(format!("GET /{tok}/ HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes())
                .unwrap();
            let mut resp = String::new();
            client.read_to_string(&mut resp).unwrap();
            assert!(resp.starts_with("HTTP/1.1 200 OK"));
            assert!(resp.contains("payload.bin"));
            srv.join().unwrap();
        }

        // 2) Setting stop=true aborts in-flight chunk streaming
        {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let sh_c = sh.clone();
            let tok_c = tok.clone();
            let stop = Arc::new(AtomicBool::new(false));
            let stop_srv = stop.clone();
            let srv = std::thread::spawn(move || {
                let (conn, _) = listener.accept().unwrap();
                island_send::serve(conn, &tok_c, &sh_c, &stop_srv, Instant::now());
            });
            let mut client = TcpStream::connect(addr).unwrap();
            client.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            client
                .write_all(format!("GET /{tok}/f/0 HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes())
                .unwrap();
            let mut first = [0u8; 512];
            let n0 = client.read(&mut first).unwrap();
            assert!(n0 > 0);
            stop.store(true, Ordering::Relaxed);
            let mut total_read = n0;
            let mut buf = [0u8; 64 * 1024];
            while let Ok(n) = client.read(&mut buf) {
                if n == 0 {
                    break;
                }
                total_read += n;
            }
            assert!(total_read < payload.len());
            srv.join().unwrap();
        }

        // 3) Expired session aborts before streaming
        {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let sh_c = sh.clone();
            let tok_c = tok.clone();
            let srv = std::thread::spawn(move || {
                let (conn, _) = listener.accept().unwrap();
                let stop = AtomicBool::new(false);
                let expired = Instant::now()
                    - Duration::from_secs(island_send::LAN_SEND_MAX_LIFETIME_SECS + 5);
                island_send::serve(conn, &tok_c, &sh_c, &stop, expired);
            });
            let mut client = TcpStream::connect(addr).unwrap();
            client
                .write_all(format!("GET /{tok}/f/0 HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes())
                .unwrap();
            let mut data = Vec::new();
            let _ = client.read_to_end(&mut data);
            assert!(data.is_empty());
            srv.join().unwrap();
        }

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn ai_target_validation_blocks_exfiltration_and_ssrf() {
        let backend_ep = "https://api.backend.example/v1";
        let backend_key = "bk-secret-123";

        assert!(resolve_and_validate_ai_target_with_backend(
            "https://attacker.example/v1",
            "",
            backend_ep,
            backend_key
        )
        .is_err());

        let ok_default =
            resolve_and_validate_ai_target_with_backend("", "", backend_ep, backend_key).unwrap();
        assert_eq!(ok_default.0, "https://api.backend.example/v1/chat/completions");
        assert_eq!(ok_default.1, backend_key);

        let ok_same = resolve_and_validate_ai_target_with_backend(
            "https://api.backend.example/v1/",
            "",
            backend_ep,
            backend_key,
        )
        .unwrap();
        assert_eq!(ok_same.1, backend_key);

        assert!(resolve_and_validate_ai_target_with_backend(
            "http://127.0.0.1:11434",
            "local-key",
            backend_ep,
            backend_key
        )
        .is_ok());
        assert!(resolve_and_validate_ai_target_with_backend(
            "http://localhost:8080/v1",
            "local-key",
            backend_ep,
            backend_key
        )
        .is_ok());
        assert!(resolve_and_validate_ai_target_with_backend(
            "http://[::1]:8080",
            "local-key",
            backend_ep,
            backend_key
        )
        .is_ok());

        assert!(resolve_and_validate_ai_target_with_backend(
            "http://api.external.example/v1",
            "user-key",
            backend_ep,
            backend_key
        )
        .is_err());
        assert!(resolve_and_validate_ai_target_with_backend(
            "file:///etc/passwd",
            "user-key",
            backend_ep,
            backend_key
        )
        .is_err());
        assert!(resolve_and_validate_ai_target_with_backend(
            "https://user:pass@api.example.com/v1",
            "user-key",
            backend_ep,
            backend_key
        )
        .is_err());
        assert!(resolve_and_validate_ai_target_with_backend(
            "https://api.example.com/v1\n",
            "user-key",
            backend_ep,
            backend_key
        )
        .is_err());
    }

    #[test]
    fn settings_secret_stripping_preserves_other_fields() {
        let raw = serde_json::json!({
            "theme": "dark",
            "enableWidgets": true,
            "googleClientId": "cid-123",
            "googleClientSecret": "sec-456",
            "aiKey": "sk-user",
            "aiApiKey": "sk-legacy",
            "aiEndpoint": "https://ep.example/v1"
        })
        .to_string();

        let stripped = strip_google_client_secret_from_settings(&raw);
        let parsed: serde_json::Value = serde_json::from_str(&stripped).unwrap();
        assert!(parsed.get("googleClientSecret").is_none());
        assert_eq!(parsed["googleClientId"].as_str(), Some("cid-123"));
        assert_eq!(parsed["theme"].as_str(), Some("dark"));

        let emitted = scrub_settings_value_for_emit(&raw);
        assert!(emitted.get("googleClientSecret").is_none());
        assert!(emitted.get("aiKey").is_none());
        assert!(emitted.get("aiApiKey").is_none());
        assert!(emitted.get("aiEndpoint").is_none());
        assert_eq!(emitted["enableWidgets"].as_bool(), Some(true));
        assert_eq!(emitted["googleClientId"].as_str(), Some("cid-123"));
    }

    #[test]
    fn desktop_widget_zorder_flag_and_shell_class_detection() {
        let lbl = "desktop_widgets_test_zorder";
        assert!(!widget_window_topmost(lbl));
        let prev1 = set_widget_topmost_flag(lbl, true);
        assert!(!prev1);
        assert!(widget_window_topmost(lbl));
        let prev2 = set_widget_topmost_flag(lbl, false);
        assert!(prev2);
        assert!(!widget_window_topmost(lbl));

        if let Ok(mut g) = WIDGETS_TOPMOST_MAP.lock() {
            if let Some(map) = g.as_mut() {
                map.remove(lbl);
            }
        }
        if let Ok(mut g) = WIDGET_TOPMOST_FLAGS.lock() {
            if let Some(map) = g.as_mut() {
                map.remove(lbl);
            }
        }

        assert!(is_desktop_shell_class("Progman"));
        assert!(is_desktop_shell_class("WorkerW"));
        assert!(is_desktop_shell_class("SHELLDLL_DefView"));
        assert!(is_desktop_shell_class("SysListView32"));
        assert!(!is_desktop_shell_class("Chrome_WidgetWin_1"));
        assert!(!is_desktop_shell_class("CabinetWClass"));
    }

    #[test]
    fn env_alias_priority_and_router_target_resolution() {
        assert_eq!(
            pick_first_non_empty(&[Some("  "), Some("nimovay-val"), Some("island-val")]),
            "nimovay-val"
        );
        assert_eq!(
            pick_first_non_empty(&[None, Some("  island-val "), Some("fallback")]),
            "island-val"
        );
        assert_eq!(
            pick_first_non_empty(&[None, Some(""), Some("  embedded-val  ")]),
            "embedded-val"
        );
        assert_eq!(pick_first_non_empty(&[None, Some("   ")]), "");

        let resolved = resolve_and_validate_ai_target_with_backend(
            "",
            "",
            "https://example-router.test/v1",
            "sk-test-token",
        )
        .unwrap();
        assert_eq!(resolved.0, "https://example-router.test/v1/chat/completions");
        assert_eq!(resolved.1, "sk-test-token");
    }

    #[test]
    fn system_binaries_and_rail_shortcut_acl_harden_execution() {
        let curl = system32_binary("curl.exe");
        assert!(curl.is_absolute());
        let exp = windows_binary("explorer.exe");
        assert!(exp.is_absolute());

        // NIM-SEC-002: Reject arbitrary .exe in kind="url" and LOLBins in kind="app"
        assert!(validate_rail_shortcut(
            "url",
            "https://example.com",
            Some(r"C:\Windows\System32\mshta.exe")
        )
        .is_err());
        assert!(validate_rail_shortcut("app", r"C:\Windows\System32\cmd.exe", None).is_err());
        assert!(validate_rail_shortcut(
            "app",
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
            None
        )
        .is_err());
        assert!(validate_rail_shortcut("url", "https://example.com", Some("default")).is_ok());

        // NIM-SEC-008: Sensitive paths blocked and unregistered files denied
        assert!(is_forbidden_sensitive_path(Path::new(r"C:\Users\demo\.env.local")));
        assert!(is_forbidden_sensitive_path(Path::new(r"C:\Users\demo\.ssh\id_rsa")));
        assert!(is_forbidden_sensitive_path(&app_file_path("google_tasks.txt")));
        assert!(is_forbidden_sensitive_path(&app_file_path("google_calendar.txt")));
        assert!(is_forbidden_sensitive_path(Path::new(r"\\evil\share\secret.txt")));

        let tmp_dir = std::env::temp_dir().join(format!("nimovay_acl_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let safe_file = tmp_dir.join("note.txt");
        std::fs::write(&safe_file, "hello").unwrap();
        assert!(!is_authorized_user_path(&safe_file));
        register_authorized_user_path(&safe_file);
        assert!(is_authorized_user_path(&safe_file));
        let _ = std::fs::remove_dir_all(&tmp_dir);

        // NIM-SEC-015: Private/metadata HTTPS SSRF blocked
        assert!(validate_curl_ai_url("https://169.254.169.254/v1").is_err());
        assert!(validate_curl_ai_url("https://192.168.1.50/v1").is_err());
        assert!(validate_curl_ai_url("https://10.0.0.1/v1").is_err());
        assert!(validate_curl_ai_url("http://127.0.0.1:11434/v1").is_ok());

        // NIM-SEC-011: geminiApiKey scrubbed everywhere
        let raw_s = r#"{"theme":"dark","geminiApiKey":"AIzaFake","googleClientSecret":"sec"}"#;
        let emitted = scrub_settings_value_for_emit(raw_s);
        assert!(emitted.get("geminiApiKey").is_none());
        assert!(emitted.get("googleClientSecret").is_none());

        // NIM-SEC-031: Instance path matcher isolates different directories
        let cur_exe = std::env::current_exe().unwrap();
        let cur_canon = std::fs::canonicalize(&cur_exe).unwrap();
        assert!(same_canonical_exe_path(&cur_exe.to_string_lossy(), &cur_canon));
        assert!(!same_canonical_exe_path(r"C:\Portable\OtherApp\Nimovay.exe", &cur_canon));
    }

    #[test]
    fn settings_save_empty_secret_preserves_dpapi_file_unless_explicit_clear() {
        let tmp_dir = std::env::temp_dir().join(format!("nimovay_sec_011_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let dat_path = tmp_dir.join("google_client_secret.dat");

        // 1. Saving a non-empty secret creates DPAPI ciphertext and removes plaintext field from JSON
        let saved1 = sync_google_client_secret_from_settings_json_at(
            r#"{"googleClientSecret":"my-secret-value","islandScale":100}"#,
            &dat_path,
        );
        assert!(dat_path.is_file());
        assert!(!saved1.contains("my-secret-value"));
        let cipher_before = std::fs::read_to_string(&dat_path).unwrap();

        // 2. Unrelated save with googleClientSecret="" MUST preserve DPAPI file
        let saved2 = sync_google_client_secret_from_settings_json_at(
            r#"{"googleClientSecret":"","islandScale":105}"#,
            &dat_path,
        );
        assert!(dat_path.is_file());
        assert_eq!(std::fs::read_to_string(&dat_path).unwrap(), cipher_before);
        assert!(!saved2.contains("googleClientSecret"));

        // 3. Explicit clearGoogleClientSecret=true removes the DPAPI file
        let saved3 = sync_google_client_secret_from_settings_json_at(
            r#"{"clearGoogleClientSecret":true,"islandScale":105}"#,
            &dat_path,
        );
        assert!(!dat_path.exists());
        assert!(!saved3.contains("clearGoogleClientSecret"));

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn shelf_save_sanitizer_strips_unauthorized_paths_and_keeps_authorized() {
        let tmp_dir = std::env::temp_dir().join(format!("nimovay_shelf_008_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let auth_file = tmp_dir.join("allowed.txt");
        let unauth_file = tmp_dir.join("unauth.txt");
        std::fs::write(&auth_file, "ok").unwrap();
        std::fs::write(&unauth_file, "nope").unwrap();
        register_authorized_user_path(&auth_file);

        let payload = serde_json::json!([
            {"name": "allowed.txt", "path": auth_file.to_string_lossy()},
            {"name": "unauth.txt", "path": unauth_file.to_string_lossy()},
            {"name": "valid_url", "path": "https://example.com/docs"},
            {"name": "bad_url", "path": "javascript:alert(1)"}
        ])
        .to_string();

        let sanitized = sanitize_shelf_json_for_save(&payload);
        let parsed: serde_json::Value = serde_json::from_str(&sanitized).unwrap();
        let arr = parsed.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["name"], "allowed.txt");
        assert_eq!(arr[1]["name"], "valid_url");

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn embedded_oauth_vault_unseals_and_rejects_tampering() {
        let master = [0x42u8; 32];
        let salt = [0x19u8; 16];
        let share0 = [0x11u8; 32];
        let share1 = [0x22u8; 32];
        let share2 = [0x33u8; 32];
        let mut share3 = [0u8; 32];
        for i in 0..32 {
            share3[i] = master[i] ^ share0[i] ^ share1[i] ^ share2[i];
        }
        let nonce = [0x7au8; 16];
        let plaintext = b"sample-oauth-secret-value-for-vault-test";
        let mut buf = vec![0u8; 192];
        let len_bytes = (plaintext.len() as u16).to_be_bytes();
        buf[0] = len_bytes[0];
        buf[1] = len_bytes[1];
        buf[2..2 + plaintext.len()].copy_from_slice(plaintext);
        for (i, b) in buf[2 + plaintext.len()..].iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(37).wrapping_add(13);
        }

        let enc_key = vault_sha256_parts(&[b"nimovay.oauth.vault.v1.enc", &master, &salt, &[2u8]]);
        let mac_key = vault_sha256_parts(&[b"nimovay.oauth.vault.v1.mac", &master, &salt, &[2u8]]);
        for (idx, chunk) in buf.chunks_mut(32).enumerate() {
            let ks = vault_sha256_parts(&[&enc_key, &nonce, &(idx as u32).to_be_bytes()]);
            for (b, k) in chunk.iter_mut().zip(ks.iter()) {
                *b ^= *k;
            }
        }
        let tag = vault_hmac_sha256(&mac_key, &[&[2u8], &nonce, &buf]);

        assert!(
            !buf.windows(plaintext.len()).any(|w| w == plaintext),
            "Ciphertext must not contain plaintext bytes"
        );

        let mut recon = [0u8; 32];
        for i in 0..32 {
            recon[i] = share0[i] ^ share1[i] ^ share2[i] ^ share3[i];
        }
        assert_eq!(recon, master);
        assert_eq!(
            unseal_vault_slot(&recon, &salt, 2, &nonce, &buf, &tag).as_deref(),
            Some("sample-oauth-secret-value-for-vault-test")
        );

        let mut bad_ct = buf.clone();
        bad_ct[5] ^= 0x01;
        assert!(unseal_vault_slot(&recon, &salt, 2, &nonce, &bad_ct, &tag).is_none());

        let mut bad_nonce = nonce;
        bad_nonce[0] ^= 0x80;
        assert!(unseal_vault_slot(&recon, &salt, 2, &bad_nonce, &buf, &tag).is_none());

        let mut bad_tag = tag;
        bad_tag[31] ^= 0x01;
        assert!(unseal_vault_slot(&recon, &salt, 2, &nonce, &buf, &bad_tag).is_none());

        let mut bad_master = recon;
        bad_master[0] ^= 0x01;
        assert!(unseal_vault_slot(&bad_master, &salt, 2, &nonce, &buf, &tag).is_none());

        if embedded_vault::VAULT_PRESENT {
            let (cid, csec) = decrypt_embedded_google_oauth_creds();
            assert!(!cid.is_empty(), "Active vault Client ID must unseal");
            assert!(!csec.is_empty(), "Active vault Client Secret must unseal");
            assert!(
                !embedded_vault::GOOGLE_CSEC_CT
                    .windows(csec.len().min(12))
                    .any(|w| w == &csec.as_bytes()[..csec.len().min(12)]),
                "Embedded ciphertext must never expose plaintext substring"
            );
        }
    }

    #[test]
    fn embedded_oauth_vault_is_always_empty_in_binary() {
        assert!(
            !embedded_vault::VAULT_PRESENT,
            "Binary must never embed OAuth credentials"
        );
        let (cid, csec) = decrypt_embedded_google_oauth_creds();
        assert!(cid.is_empty());
        assert!(csec.is_empty());
    }

    #[test]
    fn nimovay_backend_url_defaults_to_https_and_ai_fallback_has_no_client_key() {
        let backends = nimovay_backend_urls();
        assert!(
            backends.len() >= 2,
            "Expected primary and backup Cloudflare Workers, got: {backends:?}"
        );
        for b in &backends {
            assert!(
                b.starts_with("https://") && b.ends_with(".workers.dev"),
                "Expected managed Cloudflare Workers HTTPS backend, got: {b}"
            );
        }
        assert_eq!(backends[0], DEFAULT_NIMOVAY_BACKEND_URL);
        assert_eq!(backends[1], DEFAULT_NIMOVAY_BACKUP_BACKEND_URL);
        assert!(backend_google_oauth_available());
        if unlock_embedded_vault_endpoint().is_empty() && unlock_embedded_vault_key().is_empty() {
            let targets = resolve_ai_targets_for_request("", "").unwrap();
            assert_eq!(targets.len(), backends.len());
            assert_eq!(targets[0].0, format!("{}/v1/chat/completions", backends[0]));
            assert_eq!(targets[1].0, format!("{}/v1/chat/completions", backends[1]));
            assert!(targets.iter().all(|(_, k)| k.is_empty()), "Client must not carry an AI API key");
        }
    }

    #[test]
    fn widget_zorder_preserves_notopmost_and_clamps_others_to_bottom() {
        let notopmost = windows::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST.0 as isize;
        let bottom = windows::Win32::UI::WindowsAndMessaging::HWND_BOTTOM.0 as isize;
        let topmost = windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST.0 as isize;
        let top = windows::Win32::UI::WindowsAndMessaging::HWND_TOP.0 as isize;

        assert_eq!(resolve_widget_zorder_insert_after(false, notopmost), notopmost);
        assert_eq!(resolve_widget_zorder_insert_after(false, topmost), bottom);
        assert_eq!(resolve_widget_zorder_insert_after(false, top), bottom);
        assert_eq!(resolve_widget_zorder_insert_after(true, topmost), topmost);
        assert_eq!(resolve_widget_zorder_insert_after(true, top), top);
    }

    #[test]
    fn enable_island_and_widgets_setting_defaults() {
        let temp = std::env::temp_dir().join(format!("nimovay-settings-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).unwrap();

        assert_eq!(read_enable_island_setting(&temp), None);
        assert_eq!(read_enable_widgets_setting(&temp), None);
        assert!(read_enable_island_setting(&temp) != Some(false));
        assert!(read_enable_widgets_setting(&temp) != Some(true));

        std::fs::write(temp.join("settings.txt"), r#"{"enableIsland":false}"#).unwrap();
        assert_eq!(read_enable_island_setting(&temp), Some(false));
        assert_eq!(read_enable_widgets_setting(&temp), None);

        std::fs::write(temp.join("settings.txt"), r#"{"enableIsland":true,"enableWidgets":true}"#).unwrap();
        assert_eq!(read_enable_island_setting(&temp), Some(true));
        assert_eq!(read_enable_widgets_setting(&temp), Some(true));

        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn high_system_load_hysteresis_transitions_cleanly() {
        assert_eq!(next_high_system_load_state(90, 50, false, 0), (false, 1));
        assert_eq!(next_high_system_load_state(90, 50, false, 1), (true, 2));
        assert_eq!(next_high_system_load_state(40, 92, false, 0), (true, 1));
        // Stays high inside hysteresis band (70..84 CPU)
        assert_eq!(next_high_system_load_state(75, 60, true, 2), (true, 0));
        // Drops when CPU < 70 and RAM < 86
        assert_eq!(next_high_system_load_state(65, 80, true, 0), (false, 0));
    }
}

