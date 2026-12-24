// Island Taskbar Glass Controller, GPL-3.0-only. Copyright (c) 2026 Island contributors.
// Independent event-driven Windows Taskbar appearance controller.

#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::c_void;
use std::fs::OpenOptions;
use std::io::Read;
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{FreeLibrary, HMODULE, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

use crate::island_themes::MonitorViewport;
use crate::{atomic_write_file, csprng_bytes};

pub const NATIVE_CONFIG_VERSION: u32 = 2;
pub const NATIVE_MAX_RULES: usize = 32;

pub const FLAG_PAUSED: u32 = 1 << 0;
pub const FLAG_HIDE_BORDER: u32 = 1 << 1;
pub const FLAG_FORCE_RESTORE: u32 = 1 << 2;
pub const FLAG_MAXIMIZED: u32 = 1 << 3;

const DEFAULT_COLOR_HEX: &str = "#0B101A";
const DEFAULT_ALPHA: u8 = 155;
const DEFAULT_MAXIMIZED_ALPHA: u8 = 168;
const DEFAULT_BLUR_RADIUS: u32 = 24;
const DARK_GLASS_BLUR_RADIUS: u32 = 28;
const CRASH_LOOP_WINDOW: Duration = Duration::from_secs(30);
const DEFAULT_COALESCE_WINDOW: Duration = Duration::from_millis(45);
const MARKER_FILE_NAME: &str = "taskbar_glass_marker.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarGlassMode {
    Default,
    Tinted,
    Blur,
    DarkGlass,
}

impl Default for TaskbarGlassMode {
    fn default() -> Self {
        Self::DarkGlass
    }
}

impl TaskbarGlassMode {
    pub fn as_u32(self) -> u32 {
        match self {
            Self::Default => 0,
            Self::Tinted => 1,
            Self::Blur => 2,
            Self::DarkGlass => 3,
        }
    }

    pub fn from_u32(val: u32) -> Option<Self> {
        match val {
            0 => Some(Self::Default),
            1 => Some(Self::Tinted),
            2 => Some(Self::Blur),
            3 => Some(Self::DarkGlass),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Tinted => "tinted",
            Self::Blur => "blur",
            Self::DarkGlass => "dark_glass",
        }
    }

    pub fn is_blur_family(self) -> bool {
        matches!(self, Self::Blur | Self::DarkGlass)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarGlassColorSource {
    Theme,
    Manual,
}

impl Default for TaskbarGlassColorSource {
    fn default() -> Self {
        Self::Theme
    }
}

fn default_true() -> bool {
    true
}

fn default_mode() -> TaskbarGlassMode {
    TaskbarGlassMode::DarkGlass
}

fn default_color() -> String {
    DEFAULT_COLOR_HEX.to_string()
}

fn default_alpha() -> u8 {
    DEFAULT_ALPHA
}

fn default_color_source() -> TaskbarGlassColorSource {
    TaskbarGlassColorSource::Theme
}

fn default_maximized_alpha() -> u8 {
    DEFAULT_MAXIMIZED_ALPHA
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskbarGlassMonitorOverride {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_mode")]
    pub mode: TaskbarGlassMode,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "default_alpha")]
    pub alpha: u8,
}

impl Default for TaskbarGlassMonitorOverride {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: TaskbarGlassMode::DarkGlass,
            color: DEFAULT_COLOR_HEX.to_string(),
            alpha: DEFAULT_ALPHA,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskbarGlassConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_mode")]
    pub mode: TaskbarGlassMode,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "default_alpha")]
    pub alpha: u8,
    #[serde(default = "default_color_source")]
    pub color_source: TaskbarGlassColorSource,
    #[serde(default = "default_color")]
    pub theme_color: String,
    #[serde(default = "default_true")]
    pub apply_all_monitors: bool,
    #[serde(default)]
    pub monitor_ids: Vec<String>,
    #[serde(default)]
    pub monitor_overrides: BTreeMap<String, TaskbarGlassMonitorOverride>,
    #[serde(default)]
    pub smart_maximized: bool,
    #[serde(default = "default_maximized_alpha")]
    pub maximized_alpha: u8,
    #[serde(default = "default_true")]
    pub pause_fullscreen: bool,
    #[serde(default)]
    pub performance_mode: bool,
    #[serde(default)]
    pub hide_border: bool,
}

impl Default for TaskbarGlassConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: TaskbarGlassMode::DarkGlass,
            color: DEFAULT_COLOR_HEX.to_string(),
            alpha: DEFAULT_ALPHA,
            color_source: TaskbarGlassColorSource::Theme,
            theme_color: DEFAULT_COLOR_HEX.to_string(),
            apply_all_monitors: true,
            monitor_ids: Vec::new(),
            monitor_overrides: BTreeMap::new(),
            smart_maximized: false,
            maximized_alpha: DEFAULT_MAXIMIZED_ALPHA,
            pause_fullscreen: true,
            performance_mode: false,
            hide_border: false,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NativeRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NativeMonitorRule {
    pub monitor_rect: NativeRect,
    pub mode: u32,
    pub color: u32,
    pub blur_radius: u32,
    pub flags: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeConfig {
    pub size: u32,
    pub version: u32,
    pub owner: u32,
    pub default_mode: u32,
    pub default_color: u32,
    pub default_blur_radius: u32,
    pub default_flags: u32,
    pub rule_count: u32,
    pub auth_token: [u8; 32],
    pub rules: [NativeMonitorRule; NATIVE_MAX_RULES],
}

impl Default for NativeConfig {
    fn default() -> Self {
        Self {
            size: std::mem::size_of::<Self>() as u32,
            version: NATIVE_CONFIG_VERSION,
            owner: 0,
            default_mode: 0,
            default_color: 0,
            default_blur_radius: 0,
            default_flags: 0,
            rule_count: 0,
            auth_token: [0u8; 32],
            rules: [NativeMonitorRule::default(); NATIVE_MAX_RULES],
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NativeStats {
    pub size: u32,
    pub hosts: u32,
    pub targets: u32,
    pub changed: u32,
    pub degraded: u32,
    pub error: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeProbe {
    pub size: u32,
    pub explorer_pid: u32,
    pub taskbars: u32,
    pub is_classic: u32,
    pub is_mixed: u32,
    pub is_xaml: u32,
    pub bitness_match: u32,
    pub system_uses_light_theme: u32,
    pub auto_hide: u32,
    pub transparency: u32,
    pub build: u32,
    pub ubr: u32,
    pub conflict: u32,
    pub probe_incomplete: u32,
    pub error: i32,
    pub xaml_islands_count: u32,
    pub conflict_name: [u16; 64],
}

impl Default for NativeProbe {
    fn default() -> Self {
        Self {
            size: std::mem::size_of::<Self>() as u32,
            explorer_pid: 0,
            taskbars: 0,
            is_classic: 0,
            is_mixed: 0,
            is_xaml: 0,
            bitness_match: 0,
            system_uses_light_theme: 0,
            auto_hide: 0,
            transparency: 1,
            build: 0,
            ubr: 0,
            conflict: 0,
            probe_incomplete: 0,
            error: 0,
            xaml_islands_count: 0,
            conflict_name: [0u16; 64],
        }
    }
}

const _: () = assert!(std::mem::size_of::<NativeRect>() == 16);
const _: () = assert!(std::mem::size_of::<NativeMonitorRule>() == 32);
const _: () = assert!(std::mem::size_of::<NativeConfig>() == 1088);
const _: () = assert!(std::mem::size_of::<NativeStats>() == 24);
const _: () = assert!(std::mem::size_of::<NativeProbe>() == 192);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskbarProbeResult {
    pub explorer_pid: u32,
    pub explorer_valid: bool,
    pub primary_hwnd: isize,
    pub taskbars: u32,
    pub is_classic: bool,
    pub is_mixed: bool,
    pub is_xaml: bool,
    pub bitness_match: bool,
    pub system_uses_light_theme: bool,
    pub auto_hide: bool,
    pub transparency: bool,
    pub build: u32,
    pub ubr: u32,
    pub conflict: bool,
    pub conflict_name: Option<String>,
    pub probe_incomplete: bool,
    pub xaml_islands_count: u32,
    pub dll_staged_path: Option<String>,
    pub error: Option<String>,
}

impl Default for TaskbarProbeResult {
    fn default() -> Self {
        Self {
            explorer_pid: 0,
            explorer_valid: false,
            primary_hwnd: 0,
            taskbars: 0,
            is_classic: false,
            is_mixed: false,
            is_xaml: false,
            bitness_match: true,
            system_uses_light_theme: false,
            auto_hide: false,
            transparency: true,
            build: 0,
            ubr: 0,
            conflict: false,
            conflict_name: None,
            probe_incomplete: false,
            xaml_islands_count: 0,
            dll_staged_path: None,
            error: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskbarApplyOutcome {
    pub backend_kind: String,
    pub hosts: u32,
    pub targets: u32,
    pub changed: u32,
    pub degraded: bool,
}

pub trait TaskbarGlassBackend: Send + Sync {
    fn probe(&self) -> Result<TaskbarProbeResult, String>;
    fn apply_xaml(
        &self,
        probe: &TaskbarProbeResult,
        config: &NativeConfig,
        auth_hex: &str,
    ) -> Result<TaskbarApplyOutcome, String>;
    fn apply_classic(
        &self,
        probe: &TaskbarProbeResult,
        config: &NativeConfig,
    ) -> Result<TaskbarApplyOutcome, String>;
    fn check_power_saver(&self) -> bool;
    fn auth_token(&self) -> [u8; 32];
    fn auth_hex(&self) -> String;
}

type FnConnect = unsafe extern "system" fn(isize, *const u16, *const u16) -> i32;
type FnSend = unsafe extern "system" fn(u32, *const NativeConfig, *mut NativeStats) -> i32;
type FnProbe = unsafe extern "system" fn(*mut NativeProbe) -> i32;
type FnClassic = unsafe extern "system" fn(*const NativeConfig, *mut NativeStats) -> i32;

struct LoadedTapDll {
    module: HMODULE,
    staged_path: PathBuf,
    fn_connect: FnConnect,
    fn_send: FnSend,
    fn_probe: FnProbe,
    fn_classic: FnClassic,
}

// HMODULE and resolved exported function pointers remain valid across threads while loaded.
unsafe impl Send for LoadedTapDll {}
unsafe impl Sync for LoadedTapDll {}

impl Drop for LoadedTapDll {
    fn drop(&mut self) {
        if !self.module.is_invalid() {
            unsafe {
                let _ = FreeLibrary(self.module);
            }
        }
    }
}

pub struct LiveNativeBackend {
    data_dir: PathBuf,
    resource_dir: PathBuf,
    auth_token: [u8; 32],
    auth_hex: String,
    loaded: Mutex<Option<Arc<LoadedTapDll>>>,
}

impl LiveNativeBackend {
    pub fn new(data_dir: PathBuf, resource_dir: PathBuf) -> Self {
        let mut token = [0u8; 32];
        let auth_hex = match csprng_bytes(32) {
            Ok(bytes) if bytes.len() == 32 => {
                token.copy_from_slice(&bytes);
                bytes_to_hex_lower(&token)
            }
            _ => String::new(),
        };
        Self {
            data_dir,
            resource_dir,
            auth_token: token,
            auth_hex,
            loaded: Mutex::new(None),
        }
    }

    fn ensure_loaded(&self) -> Result<Arc<LoadedTapDll>, String> {
        if self.auth_hex.len() != 64 {
            return Err("Không thể tạo token xác thực CSPRNG cho Taskbar TAP".to_string());
        }
        let mut guard = self
            .loaded
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = &*guard {
            return Ok(Arc::clone(existing));
        }

        let source_dll = resolve_trusted_tap_source(&self.resource_dir)?;
        let (staged_path, expected_sha256) = stage_tap_dll(&source_dll, &self.data_dir)?;
        let loaded = load_staged_tap_dll(&staged_path, &expected_sha256)?;
        let arc = Arc::new(loaded);
        *guard = Some(Arc::clone(&arc));
        Ok(arc)
    }
}

impl TaskbarGlassBackend for LiveNativeBackend {
    fn probe(&self) -> Result<TaskbarProbeResult, String> {
        let dll = self.ensure_loaded()?;
        let mut native = NativeProbe::default();
        let hr = unsafe { (dll.fn_probe)(&mut native) };
        let primary_hwnd = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }
            .ok()
            .map(|h| h.0 as isize)
            .unwrap_or(0);

        let conflict_name = utf16_z_to_option(&native.conflict_name);
        let explorer_valid = hr >= 0 && native.explorer_pid != 0;

        Ok(TaskbarProbeResult {
            explorer_pid: native.explorer_pid,
            explorer_valid,
            primary_hwnd,
            taskbars: native.taskbars,
            is_classic: native.is_classic != 0,
            is_mixed: native.is_mixed != 0,
            is_xaml: native.is_xaml != 0,
            bitness_match: if explorer_valid {
                native.bitness_match != 0
            } else {
                true
            },
            system_uses_light_theme: native.system_uses_light_theme != 0,
            auto_hide: native.auto_hide != 0,
            transparency: native.transparency != 0,
            build: native.build,
            ubr: native.ubr,
            conflict: native.conflict != 0,
            conflict_name,
            probe_incomplete: native.probe_incomplete != 0,
            xaml_islands_count: native.xaml_islands_count,
            dll_staged_path: Some(dll.staged_path.to_string_lossy().to_string()),
            error: if hr < 0 {
                Some(format!("IslandTaskbarProbe trả lỗi HRESULT 0x{:08X}", hr as u32))
            } else if native.error < 0 {
                Some(format!("Cảnh báo probe HRESULT 0x{:08X}", native.error as u32))
            } else {
                None
            },
        })
    }

    fn apply_xaml(
        &self,
        probe: &TaskbarProbeResult,
        config: &NativeConfig,
        auth_hex: &str,
    ) -> Result<TaskbarApplyOutcome, String> {
        if probe.primary_hwnd == 0 || probe.explorer_pid == 0 {
            return Err("Không tìm thấy Shell_TrayWnd hợp lệ để kết nối XAML TAP".to_string());
        }
        let dll = self.ensure_loaded()?;
        let dll_wide = path_to_wide_null(&dll.staged_path)?;
        let auth_wide = str_to_wide_null(auth_hex);

        let connect_hr = unsafe { (dll.fn_connect)(probe.primary_hwnd, dll_wide.as_ptr(), auth_wide.as_ptr()) };
        if connect_hr < 0 {
            return Err(format!(
                "IslandTaskbarConnect thất bại (HRESULT 0x{:08X})",
                connect_hr as u32
            ));
        }

        let mut stats = NativeStats {
            size: std::mem::size_of::<NativeStats>() as u32,
            ..Default::default()
        };
        let send_hr = unsafe { (dll.fn_send)(probe.explorer_pid, config, &mut stats) };
        if send_hr < 0 {
            return Err(format!(
                "IslandTaskbarSend thất bại (HRESULT 0x{:08X}, targets={})",
                send_hr as u32, stats.targets
            ));
        }

        Ok(TaskbarApplyOutcome {
            backend_kind: "xaml_tap".to_string(),
            hosts: stats.hosts,
            targets: stats.targets,
            changed: stats.changed,
            degraded: stats.degraded != 0,
        })
    }

    fn apply_classic(
        &self,
        _probe: &TaskbarProbeResult,
        config: &NativeConfig,
    ) -> Result<TaskbarApplyOutcome, String> {
        let dll = self.ensure_loaded()?;
        let mut stats = NativeStats {
            size: std::mem::size_of::<NativeStats>() as u32,
            ..Default::default()
        };
        let hr = unsafe { (dll.fn_classic)(config, &mut stats) };
        if hr < 0 {
            return Err(format!(
                "IslandTaskbarClassic thất bại (HRESULT 0x{:08X}, targets={})",
                hr as u32, stats.targets
            ));
        }
        Ok(TaskbarApplyOutcome {
            backend_kind: "classic_swca".to_string(),
            hosts: stats.hosts,
            targets: stats.targets,
            changed: stats.changed,
            degraded: stats.degraded != 0,
        })
    }

    fn check_power_saver(&self) -> bool {
        let mut sps = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut sps) }.is_ok() {
            (sps.SystemStatusFlag & 1) != 0
        } else {
            false
        }
    }

    fn auth_token(&self) -> [u8; 32] {
        self.auth_token
    }

    fn auth_hex(&self) -> String {
        self.auth_hex.clone()
    }
}

#[derive(Debug, Clone)]
pub struct MockApplyRecord {
    pub backend_kind: String,
    pub explorer_pid: u32,
    pub config: NativeConfig,
    pub auth_hex: String,
}

pub struct MockTaskbarGlassBackend {
    state: Mutex<MockBackendState>,
}

struct MockBackendState {
    probe: Result<TaskbarProbeResult, String>,
    next_apply_error: Option<String>,
    apply_degraded: bool,
    apply_targets: u32,
    power_saver: bool,
    auth_token: [u8; 32],
    auth_hex: String,
    applies: Vec<MockApplyRecord>,
}

impl MockTaskbarGlassBackend {
    pub fn new(probe: TaskbarProbeResult) -> Self {
        let mut token = [0u8; 32];
        for (i, b) in token.iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(17).wrapping_add(5);
        }
        let hex = bytes_to_hex_lower(&token);
        Self {
            state: Mutex::new(MockBackendState {
                probe: Ok(probe),
                next_apply_error: None,
                apply_degraded: false,
                apply_targets: 1,
                power_saver: false,
                auth_token: token,
                auth_hex: hex,
                applies: Vec::new(),
            }),
        }
    }

    pub fn set_probe(&self, probe: Result<TaskbarProbeResult, String>) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.probe = probe;
    }

    pub fn set_next_apply_error(&self, err: Option<String>) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.next_apply_error = err;
    }

    pub fn set_apply_degraded(&self, degraded: bool) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.apply_degraded = degraded;
    }

    pub fn set_apply_targets(&self, targets: u32) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.apply_targets = targets;
    }

    pub fn set_power_saver(&self, on: bool) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.power_saver = on;
    }

    pub fn apply_count(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .applies
            .len()
    }

    pub fn applies(&self) -> Vec<MockApplyRecord> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .applies
            .clone()
    }

    pub fn last_apply(&self) -> Option<MockApplyRecord> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .applies
            .last()
            .cloned()
    }
}

impl TaskbarGlassBackend for MockTaskbarGlassBackend {
    fn probe(&self) -> Result<TaskbarProbeResult, String> {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .probe
            .clone()
    }

    fn apply_xaml(
        &self,
        probe: &TaskbarProbeResult,
        config: &NativeConfig,
        auth_hex: &str,
    ) -> Result<TaskbarApplyOutcome, String> {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(err) = s.next_apply_error.take() {
            return Err(err);
        }
        s.applies.push(MockApplyRecord {
            backend_kind: "xaml_tap".to_string(),
            explorer_pid: probe.explorer_pid,
            config: *config,
            auth_hex: auth_hex.to_string(),
        });
        Ok(TaskbarApplyOutcome {
            backend_kind: "xaml_tap".to_string(),
            hosts: 1,
            targets: s.apply_targets,
            changed: s.apply_targets,
            degraded: s.apply_degraded,
        })
    }

    fn apply_classic(
        &self,
        probe: &TaskbarProbeResult,
        config: &NativeConfig,
    ) -> Result<TaskbarApplyOutcome, String> {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(err) = s.next_apply_error.take() {
            return Err(err);
        }
        s.applies.push(MockApplyRecord {
            backend_kind: "classic_swca".to_string(),
            explorer_pid: probe.explorer_pid,
            config: *config,
            auth_hex: String::new(),
        });
        Ok(TaskbarApplyOutcome {
            backend_kind: "classic_swca".to_string(),
            hosts: 1,
            targets: s.apply_targets,
            changed: s.apply_targets,
            degraded: s.apply_degraded,
        })
    }

    fn check_power_saver(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .power_saver
    }

    fn auth_token(&self) -> [u8; 32] {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .auth_token
    }

    fn auth_hex(&self) -> String {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .auth_hex
            .clone()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskbarGlassMarker {
    pub version: u32,
    pub owner_pid: u32,
    pub explorer_pid: u32,
    pub backend_kind: String,
    pub updated_at_unix: u64,
    pub monitor_rects: Vec<[i32; 4]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct EffectiveMonitorKey {
    monitor_id: String,
    rect: NativeRect,
    mode: u32,
    color: u32,
    blur_radius: u32,
    flags: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AppliedSnapshot {
    explorer_pid: u32,
    backend_kind: String,
    default_mode: u32,
    default_color: u32,
    default_blur_radius: u32,
    default_flags: u32,
    rules: Vec<EffectiveMonitorKey>,
}

impl AppliedSnapshot {
    fn has_active_rule(&self) -> bool {
        let default_active =
            self.default_mode != 0 && (self.default_flags & FLAG_PAUSED) == 0;
        let rule_active = self
            .rules
            .iter()
            .any(|r| r.mode != 0 && (r.flags & FLAG_PAUSED) == 0);
        if self.rules.is_empty() {
            default_active
        } else {
            rule_active
        }
    }
}

#[derive(Debug, Clone, Default)]
struct EnvironmentState {
    monitors: Vec<MonitorViewport>,
    fullscreen_ids: BTreeSet<String>,
    maximized_ids: BTreeSet<String>,
    hide_taskbar: bool,
    power_saver: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MonitorStatusView {
    monitor_id: String,
    name: String,
    rect: [i32; 4],
    selected: bool,
    configured_mode: String,
    effective_mode: String,
    color: String,
    alpha: u8,
    maximized: bool,
    fullscreen: bool,
    paused: bool,
    pause_reason: Option<String>,
    degraded: bool,
    hide_border: bool,
}

struct ControllerState {
    config: TaskbarGlassConfig,
    env: EnvironmentState,
    applied: Option<AppliedSnapshot>,
    active_session_explorer_pid: Option<u32>,
    restart_times: Vec<Instant>,
    crash_loop_guarded: bool,
    last_probe: Option<TaskbarProbeResult>,
    last_outcome: Option<TaskbarApplyOutcome>,
    last_status_json: serde_json::Value,
    dirty: bool,
    last_dirty_at: Option<Instant>,
    pending_reasons: BTreeSet<String>,
    coalesced_events: u64,
    apply_count: u64,
    recovery_retries: u8,
    shell_invalidated: bool,
    shutdown: bool,
}

pub struct TaskbarGlassController {
    data_dir: PathBuf,
    backend: Arc<dyn TaskbarGlassBackend>,
    coalesce_window: Duration,
    use_gdi_monitor_fallback: bool,
    reconcile_lock: Mutex<()>,
    inner: Arc<(Mutex<ControllerState>, Condvar)>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl Drop for TaskbarGlassController {
    fn drop(&mut self) {
        {
            let (lock, cvar) = &*self.inner;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.shutdown = true;
            cvar.notify_all();
        }
        if let Some(handle) = self.worker.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = handle.join();
        }
    }
}

impl TaskbarGlassController {
    pub fn new(data_dir: PathBuf, backend: Arc<dyn TaskbarGlassBackend>) -> Self {
        Self::new_with_options(data_dir, backend, DEFAULT_COALESCE_WINDOW, true)
    }

    pub fn new_for_test(
        data_dir: PathBuf,
        backend: Arc<dyn TaskbarGlassBackend>,
        coalesce_window: Duration,
    ) -> Self {
        Self::new_with_options(data_dir, backend, coalesce_window, false)
    }

    fn new_with_options(
        data_dir: PathBuf,
        backend: Arc<dyn TaskbarGlassBackend>,
        coalesce_window: Duration,
        use_gdi_monitor_fallback: bool,
    ) -> Self {
        let initial_cfg = TaskbarGlassConfig::default();
        let initial_status = build_status_json(
            &initial_cfg,
            None,
            None,
            None,
            &EnvironmentState::default(),
            Vec::new(),
            "disabled",
            "disabled",
            "none",
            false,
            false,
            vec!["default".to_string()],
            false,
            0,
            0,
            None,
        );

        let inner = Arc::new((
            Mutex::new(ControllerState {
                config: initial_cfg,
                env: EnvironmentState::default(),
                applied: None,
                active_session_explorer_pid: None,
                restart_times: Vec::new(),
                crash_loop_guarded: false,
                last_probe: None,
                last_outcome: None,
                last_status_json: initial_status,
                dirty: false,
                last_dirty_at: None,
                pending_reasons: BTreeSet::new(),
                coalesced_events: 0,
                apply_count: 0,
                recovery_retries: 0,
                shell_invalidated: false,
                shutdown: false,
            }),
            Condvar::new(),
        ));

        let inner_bg = Arc::clone(&inner);
        let controller = Self {
            data_dir,
            backend,
            coalesce_window,
            use_gdi_monitor_fallback,
            reconcile_lock: Mutex::new(()),
            inner,
            worker: Mutex::new(None),
        };

        if !coalesce_window.is_zero() {
            // Worker sleeps on Condvar with zero CPU until environment/shell events mark dirty.
            let data_dir_bg = controller.data_dir.clone();
            let backend_bg = Arc::clone(&controller.backend);
            let use_gdi_bg = controller.use_gdi_monitor_fallback;
            // Start worker after creating controller using a weak-safe Arc? We hold inner + weak/clones.
            // To allow safe immediate reconcile inside worker without self-referential Arc, share reconcile_lock via Arc?
            // Wait: simpler! Let worker loop sleep on inner, and only do scheduling via Atomic/Arc or let us wrap reconcile state cleanly.
            drop(inner_bg);
            drop(data_dir_bg);
            drop(backend_bg);
            let _ = use_gdi_bg;
        }
        controller
    }

    fn ensure_worker_started(self: &Arc<Self>) {
        if self.coalesce_window.is_zero() {
            return;
        }
        let mut wguard = self.worker.lock().unwrap_or_else(|e| e.into_inner());
        if wguard.is_some() {
            return;
        }
        let weak = Arc::downgrade(self);
        let inner = Arc::clone(&self.inner);
        let window = self.coalesce_window;
        if let Ok(handle) = thread::Builder::new()
            .name("island-taskbar-glass-coalesce".to_string())
            .spawn(move || {
                let (lock, cvar) = &*inner;
                loop {
                    let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
                    while !state.shutdown && !state.dirty {
                        state = cvar.wait(state).unwrap_or_else(|e| e.into_inner());
                    }
                    if state.shutdown {
                        break;
                    }
                    let last_at = state.last_dirty_at.unwrap_or_else(Instant::now);
                    let now_t = Instant::now();
                    if last_at > now_t || now_t.saturating_duration_since(last_at) < window {
                        let wait_for = if last_at > now_t {
                            (last_at - now_t).saturating_add(window)
                        } else {
                            window - now_t.saturating_duration_since(last_at)
                        };
                        let (new_state, _) = cvar
                            .wait_timeout(state, wait_for)
                            .unwrap_or_else(|e| e.into_inner());
                        state = new_state;
                        if state.shutdown {
                            break;
                        }
                        if state.dirty {
                            let cur_t = Instant::now();
                            let dl = state.last_dirty_at.unwrap_or(cur_t);
                            if dl > cur_t || cur_t.saturating_duration_since(dl) < window {
                                continue;
                            }
                        }
                    }
                    if !state.dirty {
                        continue;
                    }
                    state.dirty = false;
                    state.pending_reasons.clear();
                    drop(state);

                    if let Some(ctrl) = weak.upgrade() {
                        let _ = ctrl.reconcile_now(false, Instant::now());
                    } else {
                        break;
                    }
                }
            })
        {
            *wguard = Some(handle);
        }
    }

    pub fn probe_and_status(&self) -> serde_json::Value {
        let _ = self.reconcile_now(false, Instant::now());
        let (lock, _) = &*self.inner;
        lock.lock()
            .unwrap_or_else(|e| e.into_inner())
            .last_status_json
            .clone()
    }

    pub fn configure(&self, cfg: TaskbarGlassConfig) -> Result<serde_json::Value, String> {
        validate_config(&cfg)?;
        {
            let (lock, _) = &*self.inner;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.config = cfg;
            state.crash_loop_guarded = false;
            state.restart_times.clear();
            state.dirty = false;
            state.recovery_retries = 0;
            state.pending_reasons.clear();
        }
        self.reconcile_now(false, Instant::now())?;
        let (lock, _) = &*self.inner;
        Ok(lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .last_status_json
            .clone())
    }

    pub fn restore_all(&self) -> Result<serde_json::Value, String> {
        let should_run_native = {
            let (lock, _) = &*self.inner;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            let was_active = state.config.enabled
                || state.applied.is_some()
                || state.apply_count > 0;
            state.config.enabled = false;
            state.config.mode = TaskbarGlassMode::Default;
            state.crash_loop_guarded = false;
            state.restart_times.clear();
            state.dirty = false;
            state.recovery_retries = 0;
            state.pending_reasons.clear();
            let marker_exists = self.data_dir.join(MARKER_FILE_NAME).exists();
            if !was_active && !marker_exists {
                state.last_status_json = build_status_json(
                    &state.config,
                    state.last_probe.as_ref(),
                    state.last_outcome.as_ref(),
                    None,
                    &state.env,
                    Vec::new(),
                    "disabled",
                    "disabled",
                    "none",
                    false,
                    false,
                    vec!["default".to_string()],
                    false,
                    state.coalesced_events,
                    state.apply_count,
                    None,
                );
                false
            } else {
                true
            }
        };
        if should_run_native {
            self.reconcile_now(true, Instant::now())?;
        }
        let (lock, _) = &*self.inner;
        Ok(lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .last_status_json
            .clone())
    }

    pub fn shutdown_and_restore(&self) -> Result<(), String> {
        {
            let (lock, cvar) = &*self.inner;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.shutdown = true;
            state.dirty = false;
            cvar.notify_all();
        }
        if let Some(handle) = self.worker.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = handle.join();
        }
        self.restore_all().map(|_| ())
    }

    pub fn update_environment(
        self: &Arc<Self>,
        monitors: &[MonitorViewport],
        fullscreen_ids: &[String],
        maximized_ids: &[String],
        hide_taskbar: bool,
        power_saver: bool,
    ) {
        self.ensure_worker_started();
        let should_run_sync = {
            let (lock, cvar) = &*self.inner;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.env.monitors = monitors.to_vec();
            state.env.fullscreen_ids = fullscreen_ids
                .iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            state.env.maximized_ids = maximized_ids
                .iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            state.env.hide_taskbar = hide_taskbar;
            state.env.power_saver = power_saver;

            if !state.config.enabled && state.applied.is_none() {
                return;
            }
            if self.coalesce_window.is_zero() {
                true
            } else {
                if state.dirty {
                    state.coalesced_events += 1;
                }
                state.dirty = true;
                state.last_dirty_at = Some(Instant::now());
                state.pending_reasons.insert("environment".to_string());
                cvar.notify_all();
                false
            }
        };
        if should_run_sync {
            let _ = self.reconcile_now(false, Instant::now());
        }
    }

    pub fn notify_shell_changed(self: &Arc<Self>, reason: &str) {
        self.ensure_worker_started();
        let should_run_sync = {
            let (lock, cvar) = &*self.inner;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            if !state.config.enabled && state.applied.is_none() {
                return;
            }
            if matches!(reason, "win_event" | "taskbar_created" | "taskbar_shown" | "display_power" | "composition_changed") {
                // Explorer can replace its XAML host without changing PID or settings.
                // Consume this flag inside reconcile, so an in-flight apply cannot lose it.
                state.shell_invalidated = true;
                state.recovery_retries = 0;
            }
            if self.coalesce_window.is_zero() {
                true
            } else {
                if state.dirty {
                    state.coalesced_events += 1;
                }
                state.dirty = true;
                state.last_dirty_at = Some(Instant::now());
                state.pending_reasons.insert(reason.trim().to_string());
                cvar.notify_all();
                false
            }
        };
        if should_run_sync {
            let _ = self.reconcile_now(false, Instant::now());
        }
    }

    pub fn flush_pending(&self) -> Result<serde_json::Value, String> {
        {
            let (lock, _) = &*self.inner;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.dirty = false;
            state.pending_reasons.clear();
        }
        let _ = self.reconcile_now(false, Instant::now());
        let (lock, _) = &*self.inner;
        Ok(lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .last_status_json
            .clone())
    }

    pub fn recover_leftover(&self) -> Result<(), String> {
        let marker_path = self.data_dir.join(MARKER_FILE_NAME);
        let Ok(raw) = std::fs::read_to_string(&marker_path) else {
            return Ok(());
        };
        let marker: TaskbarGlassMarker = match serde_json::from_str(&raw) {
            Ok(m) => m,
            Err(_) => {
                let _ = std::fs::remove_file(&marker_path);
                return Ok(());
            }
        };

        let _rguard = self.reconcile_lock.lock().unwrap_or_else(|e| e.into_inner());
        let probe = match self.backend.probe() {
            Ok(p) => p,
            Err(_) => {
                return Ok(());
            }
        };

        if probe.conflict || !probe.explorer_valid || !probe.bitness_match {
            let _ = std::fs::remove_file(&marker_path);
            return Ok(());
        }

        // If Explorer restarted since the marker was written, Explorer already reset its UI state.
        if marker.explorer_pid != 0 && marker.explorer_pid != probe.explorer_pid {
            let _ = std::fs::remove_file(&marker_path);
            return Ok(());
        }

        let mut native_cfg = NativeConfig::default();
        native_cfg.default_mode = 0;
        native_cfg.default_flags = FLAG_FORCE_RESTORE;
        native_cfg.auth_token = self.backend.auth_token();

        for (i, rect) in marker.monitor_rects.iter().take(NATIVE_MAX_RULES).enumerate() {
            native_cfg.rules[i] = NativeMonitorRule {
                monitor_rect: NativeRect {
                    left: rect[0],
                    top: rect[1],
                    right: rect[2],
                    bottom: rect[3],
                },
                mode: 0,
                color: 0,
                blur_radius: 0,
                flags: FLAG_FORCE_RESTORE,
            };
            native_cfg.rule_count += 1;
        }

        let res = if probe.is_xaml {
            self.backend
                .apply_xaml(&probe, &native_cfg, &self.backend.auth_hex())
        } else if probe.is_classic || probe.is_mixed {
            self.backend.apply_classic(&probe, &native_cfg)
        } else {
            Ok(TaskbarApplyOutcome {
                backend_kind: "none".to_string(),
                hosts: 0,
                targets: 0,
                changed: 0,
                degraded: false,
            })
        };

        let _ = std::fs::remove_file(&marker_path);
        res.map(|_| ())
    }

    pub fn reconcile_at_for_test(&self, force_restore: bool, now: Instant) -> Result<serde_json::Value, String> {
        self.reconcile_now(force_restore, now)?;
        let (lock, _) = &*self.inner;
        Ok(lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .last_status_json
            .clone())
    }

    fn schedule_recovery(&self, state: &mut ControllerState, cvar: &Condvar, force_restore: bool) {
        if !force_restore && state.config.enabled && !state.shutdown
            && !state.crash_loop_guarded && !self.coalesce_window.is_zero() && state.recovery_retries < 4 {
            let delay=Duration::from_millis(500 << state.recovery_retries);
            state.recovery_retries += 1;
            state.dirty = true;
            state.last_dirty_at = Some(Instant::now()+delay);
            state.pending_reasons.insert("shell_recovery_retry".into());
            cvar.notify_all();
        }
    }

    fn reconcile_now(&self, force_restore: bool, now: Instant) -> Result<(), String> {
        let _rguard = self.reconcile_lock.lock().unwrap_or_else(|e| e.into_inner());

        let (cfg, mut env, mut applied, prev_session_pid, mut restart_times, mut crash_loop_guarded) = {
            let (lock, _) = &*self.inner;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            if state.shell_invalidated { state.applied=None; state.shell_invalidated=false; }
            (
                state.config.clone(),
                state.env.clone(),
                state.applied.clone(),
                state.active_session_explorer_pid,
                state.restart_times.clone(),
                state.crash_loop_guarded,
            )
        };

        if env.monitors.is_empty() && self.use_gdi_monitor_fallback {
            env.monitors = enumerate_gdi_monitors_fallback();
        }

        let probe = match self.backend.probe() {
            Ok(p) => p,
            Err(err) => {
                let (lock, cvar) = &*self.inner;
                let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
                state.applied = None;
                let reason = if err.contains("island-taskbar-tap.dll") {
                    "native_dll_missing"
                } else {
                    "probe_error"
                };
                state.last_status_json = build_status_json(
                    &cfg,
                    None,
                    state.last_outcome.as_ref(),
                    None,
                    &env,
                    Vec::new(),
                    "unsupported",
                    reason,
                    "none",
                    false,
                    false,
                    vec!["default".to_string()],
                    crash_loop_guarded,
                    state.apply_count,
                    state.coalesced_events,
                    Some(err.clone()),
                );
                if reason != "native_dll_missing" { self.schedule_recovery(&mut state,cvar,force_restore); }
                return if cfg.enabled || force_restore {
                    Err(err)
                } else {
                    Ok(())
                };
            }
        };

        let effective_power_saver = env.power_saver || self.backend.check_power_saver();
        env.power_saver = effective_power_saver;

        let mut next_session_pid = prev_session_pid;
        if probe.explorer_valid && probe.explorer_pid != 0 {
            let changed_from_applied = applied
                .as_ref()
                .map(|a| a.explorer_pid != probe.explorer_pid)
                .unwrap_or(false);
            let changed_from_session = prev_session_pid
                .map(|p| p != probe.explorer_pid)
                .unwrap_or(false);

            if changed_from_applied || (cfg.enabled && changed_from_session) {
                applied = None;
                restart_times.retain(|&t| now.saturating_duration_since(t) <= CRASH_LOOP_WINDOW);
                restart_times.push(now);
                if restart_times.len() >= 2 {
                    crash_loop_guarded = true;
                }
            }
            if cfg.enabled && !crash_loop_guarded && !probe.conflict {
                next_session_pid = Some(probe.explorer_pid);
            } else if !cfg.enabled {
                next_session_pid = None;
            }
        }

        // 1. Conflict check: yield immediately without touching Windows taskbar.
        if probe.conflict {
            let _ = std::fs::remove_file(self.data_dir.join(MARKER_FILE_NAME));
            let (lock, _) = &*self.inner;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.applied = None;
            state.active_session_explorer_pid = None;
            state.last_probe = Some(probe.clone());
            state.last_status_json = build_status_json(
                &cfg,
                Some(&probe),
                state.last_outcome.as_ref(),
                None,
                &env,
                Vec::new(),
                "conflict",
                "conflict",
                "none",
                false,
                false,
                vec!["default".to_string()],
                crash_loop_guarded,
                state.apply_count,
                state.coalesced_events,
                probe.conflict_name.as_ref().map(|n| format!("Đang nhường quyền cho {}", n)),
            );
            return Ok(());
        }

        // 2. Compatibility check.
        if !probe.explorer_valid
            || !probe.bitness_match
            || (!probe.is_xaml && !probe.is_classic && !probe.is_mixed)
        {
            let reason = if !probe.explorer_valid {
                if probe.primary_hwnd == 0 {
                    "no_taskbar_target"
                } else {
                    "unsupported_shell"
                }
            } else if !probe.bitness_match {
                "bitness_mismatch"
            } else {
                "unsupported_taskbar_type"
            };
            let (lock, cvar) = &*self.inner;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.applied = None;
            state.last_probe = Some(probe.clone());
            state.last_status_json = build_status_json(
                &cfg,
                Some(&probe),
                state.last_outcome.as_ref(),
                None,
                &env,
                Vec::new(),
                "unsupported",
                reason,
                "none",
                false,
                false,
                vec!["default".to_string()],
                crash_loop_guarded,
                state.apply_count,
                state.coalesced_events,
                probe.error.clone(),
            );
            if !probe.explorer_valid { self.schedule_recovery(&mut state,cvar,force_restore); }
            return if cfg.enabled {
                Err(format!("Môi trường Taskbar không được hỗ trợ: {}", reason))
            } else {
                Ok(())
            };
        }

        // 3. 30-second Explorer crash-loop guard.
        if crash_loop_guarded && !force_restore {
            let _ = std::fs::remove_file(self.data_dir.join(MARKER_FILE_NAME));
            let (lock, _) = &*self.inner;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.applied = None;
            state.crash_loop_guarded = true;
            state.restart_times = restart_times;
            state.active_session_explorer_pid = None;
            state.last_probe = Some(probe.clone());
            state.last_status_json = build_status_json(
                &cfg,
                Some(&probe),
                state.last_outcome.as_ref(),
                None,
                &env,
                Vec::new(),
                "paused",
                "explorer_restart_guard",
                "none",
                false,
                false,
                vec!["default".to_string()],
                true,
                state.apply_count,
                state.coalesced_events,
                Some("Explorer khởi động lại quá nhiều lần trong 30 giây".to_string()),
            );
            return Ok(());
        }

        let backend_kind = if probe.is_xaml {
            "xaml_tap".to_string()
        } else {
            "classic_swca".to_string()
        };

        let blur_capable_env = probe.transparency && !effective_power_saver;
        let supported_modes: Vec<String> = if blur_capable_env && !cfg.performance_mode {
            vec![
                "default".to_string(),
                "tinted".to_string(),
                "blur".to_string(),
                "dark_glass".to_string(),
            ]
        } else {
            vec!["default".to_string(), "tinted".to_string()]
        };

        // 4. Resolve effective desired state per monitor.
        let plan = compute_effective_plan(
            &cfg,
            &env,
            blur_capable_env,
            force_restore,
            probe.explorer_pid,
            &backend_kind,
            self.backend.auth_token(),
        );

        let need_apply = if force_restore {
            true
        } else if applied.as_ref() == Some(&plan.snapshot) {
            false
        } else if !plan.snapshot.has_active_rule() && applied.is_none() {
            false
        } else {
            true
        };

        let mut apply_err: Option<String> = None;
        let mut outcome_opt: Option<TaskbarApplyOutcome> = None;
        let mut apply_executed = false;

        if need_apply {
            let res = if probe.is_xaml {
                self.backend
                    .apply_xaml(&probe, &plan.native_config, &self.backend.auth_hex())
            } else {
                self.backend.apply_classic(&probe, &plan.native_config)
            };

            match res {
                Ok(outcome) => {
                    apply_executed = true;
                    if plan.snapshot.has_active_rule() && !force_restore {
                        let rects: Vec<[i32; 4]> = plan
                            .snapshot
                            .rules
                            .iter()
                            .map(|r| [r.rect.left, r.rect.top, r.rect.right, r.rect.bottom])
                            .collect();
                        let _ = write_marker(&self.data_dir, probe.explorer_pid, &outcome.backend_kind, &rects);
                        applied = Some(plan.snapshot.clone());
                    } else {
                        let _ = std::fs::remove_file(self.data_dir.join(MARKER_FILE_NAME));
                        applied = None;
                    }
                    outcome_opt = Some(outcome);
                }
                Err(err) => {
                    applied = None;
                    apply_err = Some(err);
                }
            }
        }

        let (lock, cvar) = &*self.inner;
        let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
        state.applied = applied;
        state.active_session_explorer_pid = next_session_pid;
        state.restart_times = restart_times;
        state.crash_loop_guarded = crash_loop_guarded;
        state.last_probe = Some(probe.clone());
        if apply_executed {
            state.apply_count += 1;
            state.recovery_retries = 0;
        }
        if let Some(ref o) = outcome_opt {
            state.last_outcome = Some(o.clone());
        }

        if apply_err.is_some() { self.schedule_recovery(&mut state,cvar,force_restore); }

        let backend_degraded = state
            .last_outcome
            .as_ref()
            .map(|o| o.degraded)
            .unwrap_or(false);

        let any_active = plan.snapshot.has_active_rule();
        let overall_degraded = plan.any_degraded_env
            || plan.any_downgraded_perf
            || (backend_degraded && any_active);
        let overall_blur_active = plan.any_blur_active && !overall_degraded && apply_err.is_none();

        let (final_state, final_reason) = if let Some(ref err) = apply_err {
            if err.contains("0x80070490") || err.contains("ERROR_NOT_FOUND") {
                ("unsupported", "no_taskbar_target")
            } else {
                ("error", "apply_failed")
            }
        } else if !cfg.enabled || force_restore {
            ("disabled", "disabled")
        } else if env.hide_taskbar {
            ("paused", "hide_taskbar")
        } else if !any_active {
            if plan.all_selected_paused_fullscreen {
                ("paused", "fullscreen")
            } else if plan.none_selected {
                ("paused", "no_monitors_selected")
            } else {
                ("active", "default_mode")
            }
        } else if overall_degraded {
            let r = if !probe.transparency {
                "transparency_disabled"
            } else if effective_power_saver {
                "power_saver"
            } else if cfg.performance_mode {
                "performance_mode"
            } else {
                "degraded"
            };
            ("degraded", r)
        } else {
            ("active", "ok")
        };

        let effective_mode_str = if !cfg.enabled || force_restore || env.hide_taskbar {
            "default".to_string()
        } else if !any_active {
            "default".to_string()
        } else {
            plan.effective_global_mode.as_str().to_string()
        };

        let reported_backend = if apply_err.is_some() || !cfg.enabled || force_restore {
            if state.applied.is_none() {
                "none"
            } else {
                &backend_kind
            }
        } else {
            &backend_kind
        };

        state.last_status_json = build_status_json(
            &cfg,
            Some(&probe),
            state.last_outcome.as_ref(),
            Some(&effective_mode_str),
            &env,
            plan.monitor_views,
            final_state,
            final_reason,
            reported_backend,
            overall_degraded,
            overall_blur_active,
            supported_modes,
            crash_loop_guarded,
            state.apply_count,
            state.coalesced_events,
            apply_err.clone(),
        );

        if let Some(err) = apply_err {
            if cfg.enabled || force_restore {
                return Err(err);
            }
        }
        Ok(())
    }
}

struct EffectivePlan {
    native_config: NativeConfig,
    snapshot: AppliedSnapshot,
    monitor_views: Vec<MonitorStatusView>,
    effective_global_mode: TaskbarGlassMode,
    any_degraded_env: bool,
    any_downgraded_perf: bool,
    any_blur_active: bool,
    all_selected_paused_fullscreen: bool,
    none_selected: bool,
}

fn compute_effective_plan(
    cfg: &TaskbarGlassConfig,
    env: &EnvironmentState,
    blur_capable_env: bool,
    force_restore: bool,
    explorer_pid: u32,
    backend_kind: &str,
    auth_token: [u8; 32],
) -> EffectivePlan {
    let mut native_cfg = NativeConfig::default();
    native_cfg.auth_token = auth_token;

    let base_hex = match cfg.color_source {
        TaskbarGlassColorSource::Theme => &cfg.theme_color,
        TaskbarGlassColorSource::Manual => &cfg.color,
    };

    let mut any_degraded_env = false;
    let mut any_downgraded_perf = false;
    let mut any_blur_active = false;
    let mut selected_count = 0usize;
    let mut paused_fullscreen_count = 0usize;
    let mut monitor_views = Vec::new();
    let mut snap_rules = Vec::new();
    let mut primary_effective_mode: Option<TaskbarGlassMode> = None;

    for vp in env.monitors.iter().take(NATIVE_MAX_RULES) {
        let mon_id = vp.stable_id();
        let rect = vp.monitor_rect();
        let native_rect = NativeRect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        };

        let ov_opt = cfg.monitor_overrides.get(&mon_id);
        let (selected, req_mode, req_hex, req_alpha) = if !cfg.enabled || force_restore {
            (false, TaskbarGlassMode::Default, base_hex.as_str(), cfg.alpha)
        } else if let Some(ov) = ov_opt {
            (ov.enabled, ov.mode, ov.color.as_str(), ov.alpha)
        } else {
            let sel = cfg.apply_all_monitors || cfg.monitor_ids.iter().any(|id| id == &mon_id);
            (sel, cfg.mode, base_hex.as_str(), cfg.alpha)
        };

        if selected && req_mode != TaskbarGlassMode::Default {
            selected_count += 1;
        }

        let is_fullscreen = env.fullscreen_ids.contains(&mon_id);
        let is_maximized = cfg.smart_maximized && env.maximized_ids.contains(&mon_id);

        let (mut paused, mut pause_reason, mut eff_mode) = if !cfg.enabled || force_restore {
            (true, None, TaskbarGlassMode::Default)
        } else if env.hide_taskbar {
            (true, Some("hide_taskbar".to_string()), TaskbarGlassMode::Default)
        } else if !selected || req_mode == TaskbarGlassMode::Default {
            (!selected, None, TaskbarGlassMode::Default)
        } else if cfg.pause_fullscreen && is_fullscreen {
            paused_fullscreen_count += 1;
            (true, Some("fullscreen".to_string()), TaskbarGlassMode::Default)
        } else {
            (false, None, req_mode)
        };

        let mut mon_degraded = false;
        if !paused && eff_mode.is_blur_family() && cfg.performance_mode {
            eff_mode = TaskbarGlassMode::Tinted;
            any_downgraded_perf = true;
            mon_degraded = true;
        }

        if !paused && eff_mode.is_blur_family() {
            if !blur_capable_env {
                any_degraded_env = true;
                mon_degraded = true;
            } else {
                any_blur_active = true;
            }
        }

        let eff_alpha = if !paused && eff_mode != TaskbarGlassMode::Default && is_maximized {
            req_alpha.max(cfg.maximized_alpha)
        } else {
            req_alpha
        };

        let mut flags = 0u32;
        if paused {
            flags |= FLAG_PAUSED;
        }
        if cfg.hide_border {
            flags |= FLAG_HIDE_BORDER;
        }
        if force_restore {
            flags |= FLAG_FORCE_RESTORE;
        }
        if is_maximized && !paused && eff_mode != TaskbarGlassMode::Default {
            flags |= FLAG_MAXIMIZED;
        }

        let color_abgr = parse_hex_rgb_abgr(req_hex, eff_alpha).unwrap_or(0);
        let blur_radius = match eff_mode {
            TaskbarGlassMode::Blur => DEFAULT_BLUR_RADIUS,
            TaskbarGlassMode::DarkGlass => DARK_GLASS_BLUR_RADIUS,
            _ => 0,
        };

        if !paused && eff_mode != TaskbarGlassMode::Default && primary_effective_mode.is_none() {
            primary_effective_mode = Some(eff_mode);
        }

        let idx = native_cfg.rule_count as usize;
        native_cfg.rules[idx] = NativeMonitorRule {
            monitor_rect: native_rect,
            mode: eff_mode.as_u32(),
            color: color_abgr,
            blur_radius,
            flags,
        };
        native_cfg.rule_count += 1;

        snap_rules.push(EffectiveMonitorKey {
            monitor_id: mon_id.clone(),
            rect: native_rect,
            mode: eff_mode.as_u32(),
            color: color_abgr,
            blur_radius,
            flags,
        });

        // Keep pause_reason clean if monitor wasn't selected when feature is enabled
        if !selected && cfg.enabled && !force_restore && !env.hide_taskbar {
            paused = true;
            pause_reason = Some("not_selected".to_string());
        }

        monitor_views.push(MonitorStatusView {
            monitor_id: mon_id,
            name: vp.display_name(),
            rect: [rect.left, rect.top, rect.right, rect.bottom],
            selected,
            configured_mode: req_mode.as_str().to_string(),
            effective_mode: eff_mode.as_str().to_string(),
            color: req_hex.to_ascii_uppercase(),
            alpha: eff_alpha,
            maximized: is_maximized,
            fullscreen: is_fullscreen,
            paused,
            pause_reason,
            degraded: mon_degraded,
            hide_border: cfg.hide_border,
        });
    }

    // Global default rule (used when monitors list is empty or for newly hotplugged displays).
    let (def_mode, def_alpha, def_paused) = if !cfg.enabled || force_restore || env.hide_taskbar {
        (TaskbarGlassMode::Default, cfg.alpha, true)
    } else if !cfg.apply_all_monitors {
        (TaskbarGlassMode::Default, cfg.alpha, false)
    } else if env.monitors.is_empty() && cfg.pause_fullscreen && !env.fullscreen_ids.is_empty() {
        (TaskbarGlassMode::Default, cfg.alpha, true)
    } else {
        let mut m = cfg.mode;
        if m.is_blur_family() && cfg.performance_mode {
            m = TaskbarGlassMode::Tinted;
            if env.monitors.is_empty() {
                any_downgraded_perf = true;
            }
        }
        if m.is_blur_family() && env.monitors.is_empty() {
            if !blur_capable_env {
                any_degraded_env = true;
            } else {
                any_blur_active = true;
            }
        }
        let a = if env.monitors.is_empty() && cfg.smart_maximized && !env.maximized_ids.is_empty() {
            cfg.alpha.max(cfg.maximized_alpha)
        } else {
            cfg.alpha
        };
        (m, a, false)
    };

    let def_color = parse_hex_rgb_abgr(base_hex, def_alpha).unwrap_or(0);
    let def_blur = match def_mode {
        TaskbarGlassMode::Blur => DEFAULT_BLUR_RADIUS,
        TaskbarGlassMode::DarkGlass => DARK_GLASS_BLUR_RADIUS,
        _ => 0,
    };
    let mut def_flags = 0u32;
    if def_paused {
        def_flags |= FLAG_PAUSED;
    }
    if cfg.hide_border {
        def_flags |= FLAG_HIDE_BORDER;
    }
    if force_restore {
        def_flags |= FLAG_FORCE_RESTORE;
    }
    if env.monitors.is_empty() && cfg.smart_maximized && !env.maximized_ids.is_empty() && !def_paused && def_mode != TaskbarGlassMode::Default {
        def_flags |= FLAG_MAXIMIZED;
    }

    native_cfg.default_mode = def_mode.as_u32();
    native_cfg.default_color = def_color;
    native_cfg.default_blur_radius = def_blur;
    native_cfg.default_flags = def_flags;

    let effective_global_mode = primary_effective_mode.unwrap_or(def_mode);

    let snapshot = AppliedSnapshot {
        explorer_pid,
        backend_kind: backend_kind.to_string(),
        default_mode: native_cfg.default_mode,
        default_color: native_cfg.default_color,
        default_blur_radius: native_cfg.default_blur_radius,
        default_flags: native_cfg.default_flags,
        rules: snap_rules,
    };

    let all_selected_paused_fullscreen =
        selected_count > 0 && paused_fullscreen_count >= selected_count;
    let none_selected = !env.monitors.is_empty()
        && selected_count == 0
        && cfg.enabled
        && cfg.mode != TaskbarGlassMode::Default;

    EffectivePlan {
        native_config: native_cfg,
        snapshot,
        monitor_views,
        effective_global_mode,
        any_degraded_env,
        any_downgraded_perf,
        any_blur_active,
        all_selected_paused_fullscreen,
        none_selected,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_status_json(
    cfg: &TaskbarGlassConfig,
    probe: Option<&TaskbarProbeResult>,
    outcome: Option<&TaskbarApplyOutcome>,
    effective_mode_override: Option<&str>,
    env: &EnvironmentState,
    monitors: Vec<MonitorStatusView>,
    state_str: &str,
    reason_str: &str,
    backend_str: &str,
    degraded: bool,
    blur_active: bool,
    supported_modes: Vec<String>,
    crash_loop_guarded: bool,
    apply_count: u64,
    coalesced_events: u64,
    error: Option<String>,
) -> serde_json::Value {
    let taskbar_type = match probe {
        Some(p) if p.is_xaml => "xaml",
        Some(p) if p.is_mixed => "mixed",
        Some(p) if p.is_classic => "classic",
        _ => "unknown",
    };

    let eff_mode = effective_mode_override.unwrap_or("default");

    serde_json::json!({
        "enabled": cfg.enabled,
        "configuredMode": cfg.mode.as_str(),
        "effectiveMode": eff_mode,
        "state": state_str,
        "reason": reason_str,
        "backend": backend_str,
        "degraded": degraded,
        "blurActive": blur_active,
        "pixelVerified": false,
        "supportedModes": supported_modes,
        "system": {
            "explorerPid": probe.map(|p| p.explorer_pid).unwrap_or(0),
            "build": probe.map(|p| p.build).unwrap_or(0),
            "ubr": probe.map(|p| p.ubr).unwrap_or(0),
            "taskbarType": taskbar_type,
            "bitnessMatch": probe.map(|p| p.bitness_match).unwrap_or(true),
            "transparencyEnabled": probe.map(|p| p.transparency).unwrap_or(true),
            "systemUsesLightTheme": probe.map(|p| p.system_uses_light_theme).unwrap_or(false),
            "autoHide": probe.map(|p| p.auto_hide).unwrap_or(false),
            "powerSaver": env.power_saver,
            "hideTaskbar": env.hide_taskbar,
            "conflict": probe.map(|p| p.conflict).unwrap_or(false),
            "conflictName": probe.and_then(|p| p.conflict_name.clone()),
            "probeIncomplete": probe.map(|p| p.probe_incomplete).unwrap_or(false),
            "crashLoopGuarded": crash_loop_guarded,
        },
        "stats": {
            "hosts": outcome.map(|o| o.hosts).unwrap_or(0),
            "targets": outcome.map(|o| o.targets).unwrap_or(0),
            "changed": outcome.map(|o| o.changed).unwrap_or(0),
            "applyCount": apply_count,
            "coalescedEvents": coalesced_events,
        },
        "monitors": monitors,
        "config": cfg,
        "error": error,
    })
}

pub fn validate_config(cfg: &TaskbarGlassConfig) -> Result<(), String> {
    parse_hex_rgb(&cfg.color)
        .ok_or_else(|| format!("Màu taskbar không hợp lệ: '{}' (cần dạng #RRGGBB)", cfg.color))?;
    parse_hex_rgb(&cfg.theme_color).ok_or_else(|| {
        format!(
            "Màu chủ đề taskbar không hợp lệ: '{}' (cần dạng #RRGGBB)",
            cfg.theme_color
        )
    })?;

    if cfg.monitor_ids.len() > NATIVE_MAX_RULES {
        return Err(format!(
            "Số lượng màn hình vượt giới hạn tối đa ({})",
            NATIVE_MAX_RULES
        ));
    }
    for id in &cfg.monitor_ids {
        if id.trim().is_empty() || id.len() > 256 {
            return Err("Mã màn hình trong monitorIds không hợp lệ".to_string());
        }
    }
    if cfg.monitor_overrides.len() > NATIVE_MAX_RULES {
        return Err(format!(
            "Số lượng cấu hình riêng theo màn vượt giới hạn ({})",
            NATIVE_MAX_RULES
        ));
    }
    for (id, ov) in &cfg.monitor_overrides {
        if id.trim().is_empty() || id.len() > 256 {
            return Err("Mã màn hình trong monitorOverrides không hợp lệ".to_string());
        }
        parse_hex_rgb(&ov.color).ok_or_else(|| {
            format!(
                "Màu riêng cho màn '{}' không hợp lệ: '{}' (cần dạng #RRGGBB)",
                id, ov.color
            )
        })?;
    }
    Ok(())
}

pub fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let trimmed = hex.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 7 || bytes[0] != b'#' {
        return None;
    }
    let r = u8::from_str_radix(&trimmed[1..3], 16).ok()?;
    let g = u8::from_str_radix(&trimmed[3..5], 16).ok()?;
    let b = u8::from_str_radix(&trimmed[5..7], 16).ok()?;
    Some((r, g, b))
}

pub fn pack_abgr(r: u8, g: u8, b: u8, a: u8) -> u32 {
    ((a as u32) << 24) | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
}

pub fn parse_hex_rgb_abgr(hex: &str, alpha: u8) -> Option<u32> {
    let (r, g, b) = parse_hex_rgb(hex)?;
    Some(pack_abgr(r, g, b, alpha))
}

fn write_marker(
    data_dir: &Path,
    explorer_pid: u32,
    backend_kind: &str,
    monitor_rects: &[[i32; 4]],
) -> Result<(), String> {
    let marker = TaskbarGlassMarker {
        version: 1,
        owner_pid: std::process::id(),
        explorer_pid,
        backend_kind: backend_kind.to_string(),
        updated_at_unix: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        monitor_rects: monitor_rects.to_vec(),
    };
    let json = serde_json::to_vec_pretty(&marker).map_err(|e| e.to_string())?;
    atomic_write_file(&data_dir.join(MARKER_FILE_NAME), &json)
}

fn bytes_to_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0F) as usize] as char);
    }
    out
}

fn utf16_z_to_option(buf: &[u16]) -> Option<String> {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..len]).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn str_to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn path_to_wide_null(p: &Path) -> Result<Vec<u16>, String> {
    validate_absolute_no_traversal(p)?;
    let mut wide: Vec<u16> = p.as_os_str().encode_wide().collect();
    wide.push(0);
    Ok(wide)
}

fn strip_verbatim_drive_prefix(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        let b = rest.as_bytes();
        if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/') {
            return PathBuf::from(rest);
        }
    }
    p
}

fn validate_absolute_no_traversal(p: &Path) -> Result<(), String> {
    if !p.is_absolute() {
        return Err(format!("Đường dẫn DLL phải là đường dẫn tuyệt đối: {}", p.display()));
    }
    for comp in p.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(format!("Đường dẫn DLL không được chứa '..': {}", p.display()));
        }
    }
    Ok(())
}

fn resolve_trusted_tap_source(resource_dir: &Path) -> Result<PathBuf, String> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if !resource_dir.as_os_str().is_empty() {
        roots.push(resource_dir.to_path_buf());
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            roots.push(parent.to_path_buf());
        }
    }

    for root in roots {
        let Ok(canon_root) = std::fs::canonicalize(&root) else {
            continue;
        };
        let clean_root = strip_verbatim_drive_prefix(canon_root);
        if validate_absolute_no_traversal(&clean_root).is_err() {
            continue;
        }
        let candidates = [
            clean_root.join("island-taskbar-tap.dll"),
            clean_root.join("native").join("taskbar_glass").join("island-taskbar-tap.dll"),
            clean_root.join("resources").join("island-taskbar-tap.dll"),
        ];
        for cand in candidates {
            if let Ok(canon_dll) = std::fs::canonicalize(&cand) {
                let clean_dll = strip_verbatim_drive_prefix(canon_dll);
                if validate_absolute_no_traversal(&clean_dll).is_ok() && clean_dll.is_file() {
                    return Ok(clean_dll);
                }
            }
        }
    }

    Err("Không tìm thấy tệp island-taskbar-tap.dll trong thư mục tài nguyên tin cậy".to_string())
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(out, "{:02x}", b);
    }
    out
}

fn sha256_file_hex(path: &Path) -> Result<String, String> {
    let mut f = OpenOptions::new()
        .read(true)
        .open(path)
        .map_err(|e| format!("Không thể mở {} để xác minh SHA-256: {}", path.display(), e))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| format!("Lỗi đọc {} khi xác minh SHA-256: {}", path.display(), e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(out, "{:02x}", b);
    }
    Ok(out)
}

fn tap_cache_dir(fallback_data_dir: &Path) -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let p = PathBuf::from(local);
        if p.is_absolute() {
            return p.join("Island").join("tap_cache");
        }
    }
    fallback_data_dir.join("tap_cache")
}

fn stage_tap_dll(source_dll: &Path, fallback_data_dir: &Path) -> Result<(PathBuf, String), String> {
    validate_absolute_no_traversal(source_dll)?;
    let mut bytes = Vec::new();
    {
        let mut f = OpenOptions::new()
            .read(true)
            .open(source_dll)
            .map_err(|e| format!("Không thể đọc {}: {}", source_dll.display(), e))?;
        f.read_to_end(&mut bytes)
            .map_err(|e| format!("Lỗi đọc {}: {}", source_dll.display(), e))?;
    }
    if bytes.len() < 1024 || &bytes[0..2] != b"MZ" {
        return Err("Tệp island-taskbar-tap.dll không hợp lệ".to_string());
    }

    let full_sha256 = sha256_hex(&bytes);
    let short_hash = &full_sha256[..16];
    let ver = env!("CARGO_PKG_VERSION");
    let staged_name = format!("island-taskbar-tap-{}-{}.dll", ver, short_hash);
    let cache_dir = tap_cache_dir(fallback_data_dir);
    std::fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;
    let clean_cache = strip_verbatim_drive_prefix(
        std::fs::canonicalize(&cache_dir).unwrap_or(cache_dir),
    );
    validate_absolute_no_traversal(&clean_cache)?;

    let staged_path = clean_cache.join(&staged_name);
    let needs_write = match sha256_file_hex(&staged_path) {
        Ok(existing_hash) => existing_hash != full_sha256,
        Err(_) => true,
    };
    if needs_write {
        atomic_write_file(&staged_path, &bytes)?;
        let verified = sha256_file_hex(&staged_path)?;
        if verified != full_sha256 {
            return Err("Mã kiểm tra SHA-256 của DLL đã sao chép không khớp".to_string());
        }
    }

    // Best-effort cleanup of older unlocked staged copies; Explorer-pinned ones stay until restart.
    if let Ok(entries) = std::fs::read_dir(&clean_cache) {
        for entry in entries.flatten() {
            let p = entry.path();
            if let Some(fname) = p.file_name().and_then(|n| n.to_str()) {
                if fname.starts_with("island-taskbar-tap-")
                    && fname.ends_with(".dll")
                    && fname != staged_name
                {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
    }

    Ok((staged_path, full_sha256))
}

fn load_staged_tap_dll(staged_path: &Path, expected_sha256: &str) -> Result<LoadedTapDll, String> {
    validate_absolute_no_traversal(staged_path)?;
    let actual_sha256 = sha256_file_hex(staged_path)?;
    if actual_sha256 != expected_sha256 {
        return Err(format!(
            "Phát hiện tệp DLL Taskbar TAP bị thay đổi trước khi nạp ({})",
            staged_path.display()
        ));
    }
    let wide = path_to_wide_null(staged_path)?;
    let module = unsafe {
        LoadLibraryExW(
            PCWSTR(wide.as_ptr()),
            None,
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        )
    }
    .map_err(|e| format!("Không thể nạp DLL {}: {}", staged_path.display(), e))?;

    unsafe fn resolve<T>(module: HMODULE, sym: &[u8]) -> Result<T, String> {
        let proc = unsafe { GetProcAddress(module, windows::core::PCSTR(sym.as_ptr())) }
            .ok_or_else(|| {
                format!(
                    "Thiếu hàm xuất '{}' trong island-taskbar-tap.dll",
                    String::from_utf8_lossy(&sym[..sym.len().saturating_sub(1)])
                )
            })?;
        let ptr = proc as *const c_void;
        Ok(unsafe { std::mem::transmute_copy(&ptr) })
    }

    let load_res = (|| unsafe {
        Ok(LoadedTapDll {
            module,
            staged_path: staged_path.to_path_buf(),
            fn_connect: resolve::<FnConnect>(module, b"IslandTaskbarConnect\0")?,
            fn_send: resolve::<FnSend>(module, b"IslandTaskbarSend\0")?,
            fn_probe: resolve::<FnProbe>(module, b"IslandTaskbarProbe\0")?,
            fn_classic: resolve::<FnClassic>(module, b"IslandTaskbarClassic\0")?,
        })
    })();

    if load_res.is_err() && !module.is_invalid() {
        unsafe {
            let _ = FreeLibrary(module);
        }
    }
    load_res
}

fn enumerate_gdi_monitors_fallback() -> Vec<MonitorViewport> {
    unsafe extern "system" fn each_mon(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lp: LPARAM,
    ) -> windows::core::BOOL {
        let out = unsafe { &mut *(lp.0 as *mut Vec<MonitorViewport>) };
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(hmon, &mut mi as *mut MONITORINFOEXW as *mut _) }.as_bool() {
            let r = mi.monitorInfo.rcMonitor;
            let idx = out.len();
            let len = mi
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(mi.szDevice.len());
            let dev = String::from_utf16_lossy(&mi.szDevice[..len]);
            out.push(MonitorViewport {
                id: format!("GDI:{}", dev),
                friendly_name: format!("Màn hình {}", idx + 1),
                x: r.left,
                y: r.top,
                phys_w: (r.right - r.left).max(1) as u32,
                phys_h: (r.bottom - r.top).max(1) as u32,
                scale_factor: 1.0,
                monitor_index: idx,
            });
        }
        windows::core::BOOL(1)
    }
    let mut out = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(each_mon),
            LPARAM(&mut out as *mut Vec<MonitorViewport> as isize),
        );
    }
    out
}

static GLOBAL_CONTROLLER: OnceLock<Mutex<Option<Arc<TaskbarGlassController>>>> = OnceLock::new();
static GLOBAL_INIT_GUARD: Mutex<()> = Mutex::new(());

fn default_fallback_dirs() -> (PathBuf, PathBuf) {
    let data = std::env::var_os("APPDATA")
        .map(|v| PathBuf::from(v).join("Island"))
        .unwrap_or_else(std::env::temp_dir);
    let res = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| data.clone());
    (data, res)
}

fn global_controller() -> Arc<TaskbarGlassController> {
    let lock = GLOBAL_CONTROLLER.get_or_init(|| Mutex::new(None));
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ctrl) = &*guard {
        return Arc::clone(ctrl);
    }
    let (data_dir, resource_dir) = default_fallback_dirs();
    let backend: Arc<dyn TaskbarGlassBackend> =
        Arc::new(LiveNativeBackend::new(data_dir.clone(), resource_dir));
    let ctrl = Arc::new(TaskbarGlassController::new(data_dir, backend));
    *guard = Some(Arc::clone(&ctrl));
    ctrl
}

pub fn init(data_dir: PathBuf, resource_dir: PathBuf) {
    let _iguard = GLOBAL_INIT_GUARD.lock().unwrap_or_else(|e| e.into_inner());
    let lock = GLOBAL_CONTROLLER.get_or_init(|| Mutex::new(None));
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let backend: Arc<dyn TaskbarGlassBackend> =
        Arc::new(LiveNativeBackend::new(data_dir.clone(), resource_dir));
    let ctrl = Arc::new(TaskbarGlassController::new(data_dir, backend));
    *guard = Some(ctrl);
}

pub fn recover_leftover(data_dir: &Path) {
    let marker = data_dir.join(MARKER_FILE_NAME);
    if !marker.exists() {
        return;
    }
    let ctrl = {
        let lock = GLOBAL_CONTROLLER.get_or_init(|| Mutex::new(None));
        let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.clone()
    };
    if let Some(c) = ctrl {
        let _ = c.recover_leftover();
        return;
    }
    let (_, resource_dir) = default_fallback_dirs();
    let backend: Arc<dyn TaskbarGlassBackend> =
        Arc::new(LiveNativeBackend::new(data_dir.to_path_buf(), resource_dir));
    let temp_ctrl = TaskbarGlassController::new(data_dir.to_path_buf(), backend);
    let _ = temp_ctrl.recover_leftover();
}

pub fn probe_and_status() -> serde_json::Value {
    global_controller().probe_and_status()
}

pub fn configure(cfg: TaskbarGlassConfig) -> Result<serde_json::Value, String> {
    global_controller().configure(cfg)
}

pub fn update_environment(
    monitors: &[MonitorViewport],
    fullscreen_ids: &[String],
    maximized_ids: &[String],
    hide_taskbar: bool,
    power_saver: bool,
) {
    global_controller().update_environment(
        monitors,
        fullscreen_ids,
        maximized_ids,
        hide_taskbar,
        power_saver,
    );
}

pub fn notify_shell_changed(reason: &str) {
    global_controller().notify_shell_changed(reason);
}

pub fn restore_all() -> Result<serde_json::Value, String> {
    global_controller().restore_all()
}

pub fn shutdown_fast(data_dir: &Path) {
    let ctrl = {
        let lock = GLOBAL_CONTROLLER.get_or_init(|| Mutex::new(None));
        let guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.clone()
    };
    if let Some(c) = ctrl {
        let _ = c.shutdown_and_restore();
        return;
    }
    if data_dir.join(MARKER_FILE_NAME).exists() {
        recover_leftover(data_dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

    struct TempTestDir(PathBuf);

    impl TempTestDir {
        fn new(tag: &str) -> Self {
            let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "island_tb_test_{}_{}_{}",
                tag,
                std::process::id(),
                seq
            ));
            let _ = std::fs::create_dir_all(&dir);
            Self(dir)
        }
    }

    impl Drop for TempTestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn make_monitor(id: &str, name: &str, x: i32, y: i32, w: u32, h: u32, idx: usize) -> MonitorViewport {
        MonitorViewport {
            id: id.to_string(),
            friendly_name: name.to_string(),
            x,
            y,
            phys_w: w,
            phys_h: h,
            scale_factor: 1.0,
            monitor_index: idx,
        }
    }

    fn xaml_probe(pid: u32) -> TaskbarProbeResult {
        TaskbarProbeResult {
            explorer_pid: pid,
            explorer_valid: true,
            primary_hwnd: 0x1234,
            taskbars: 2,
            is_classic: false,
            is_mixed: false,
            is_xaml: true,
            bitness_match: true,
            system_uses_light_theme: false,
            auto_hide: false,
            transparency: true,
            build: 26100,
            ubr: 2605,
            conflict: false,
            conflict_name: None,
            probe_incomplete: false,
            xaml_islands_count: 1,
            dll_staged_path: None,
            error: None,
        }
    }

    #[test]
    fn test_idempotent_skips_duplicate_apply() {
        let tmp = TempTestDir::new("idempotent");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(1001)));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let mons = vec![make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0)];
        ctrl.update_environment(&mons, &[], &[], false, false);

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::Blur;
        let st1 = ctrl.configure(cfg.clone()).expect("configure ok");
        assert_eq!(st1["state"], "active");
        assert_eq!(mock.apply_count(), 1);

        // Repeat unchanged updates & configure -> must skip redundant native apply calls.
        ctrl.update_environment(&mons, &[], &[], false, false);
        ctrl.notify_shell_changed("setting_change");
        let _ = ctrl.configure(cfg).expect("reconfigure ok");
        assert_eq!(mock.apply_count(), 1);
    }

    #[test]
    fn test_event_coalescing_burst() {
        let tmp = TempTestDir::new("coalesce");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(1002)));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::from_millis(55),
        ));
        let mons = vec![make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0)];
        ctrl.update_environment(&mons, &[], &[], false, false);

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::Tinted;
        cfg.smart_maximized = true;
        let _ = ctrl.configure(cfg).expect("configure ok");
        assert_eq!(mock.apply_count(), 1);

        // Fire a burst of 10 rapid changes (maximized toggles + shell notifies) ending maximized.
        for i in 0..9 {
            let max_ids = if i % 2 == 0 { vec!["DISP:M1".to_string()] } else { vec![] };
            ctrl.update_environment(&mons, &[], &max_ids, false, false);
            ctrl.notify_shell_changed("foreground");
        }
        ctrl.update_environment(&mons, &[], &["DISP:M1".to_string()], false, false);

        // Wait once for the 55ms coalesce window to flush a single reconciled update.
        thread::sleep(Duration::from_millis(140));
        let st = ctrl.flush_pending().expect("flush");
        assert_eq!(mock.apply_count(), 2);
        assert!(st["stats"]["coalescedEvents"].as_u64().unwrap_or(0) >= 8);
    }

    #[test]
    fn test_per_monitor_selective_apply_and_overrides() {
        let tmp = TempTestDir::new("selective");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(1003)));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let mons = vec![
            make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0),
            make_monitor("DISP:M2", "Side", 1920, 0, 2560, 1440, 1),
            make_monitor("DISP:M3", "Left", -1920, 0, 1920, 1080, 2),
        ];
        ctrl.update_environment(&mons, &[], &[], false, false);

        let mut overrides = BTreeMap::new();
        overrides.insert(
            "DISP:M2".to_string(),
            TaskbarGlassMonitorOverride {
                enabled: true,
                mode: TaskbarGlassMode::Tinted,
                color: "#112233".to_string(),
                alpha: 200,
            },
        );
        overrides.insert(
            "DISP:M3".to_string(),
            TaskbarGlassMonitorOverride {
                enabled: false,
                mode: TaskbarGlassMode::Blur,
                color: "#445566".to_string(),
                alpha: 120,
            },
        );

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::DarkGlass;
        cfg.apply_all_monitors = false;
        cfg.monitor_ids = vec!["DISP:M1".to_string()];
        cfg.monitor_overrides = overrides;

        let st = ctrl.configure(cfg).expect("configure ok");
        assert_eq!(st["state"], "active");
        let last = mock.last_apply().expect("applied");
        assert_eq!(last.config.rule_count, 3);
        // M1 uses global DarkGlass
        assert_eq!(last.config.rules[0].mode, 3);
        assert_eq!(last.config.rules[0].flags & FLAG_PAUSED, 0);
        // M2 uses override Tinted #112233 alpha 200
        assert_eq!(last.config.rules[1].mode, 1);
        assert_eq!(last.config.rules[1].color, pack_abgr(0x11, 0x22, 0x33, 200));
        // M3 disabled via override -> Default + FLAG_PAUSED
        assert_eq!(last.config.rules[2].mode, 0);
        assert_ne!(last.config.rules[2].flags & FLAG_PAUSED, 0);
    }

    #[test]
    fn test_per_monitor_fullscreen_pause_keeps_other_monitors() {
        let tmp = TempTestDir::new("fullscreen_mon");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(1004)));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let mons = vec![
            make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0),
            make_monitor("DISP:M2", "Side", 1920, 0, 1920, 1080, 1),
        ];
        ctrl.update_environment(&mons, &[], &[], false, false);

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::Blur;
        cfg.pause_fullscreen = true;
        let _ = ctrl.configure(cfg).expect("configure ok");

        // Fullscreen only on M1 -> M1 pauses, M2 stays Blur.
        ctrl.update_environment(&mons, &["DISP:M1".to_string()], &[], false, false);
        let mid = mock.last_apply().expect("applied");
        assert_eq!(mid.config.rules[0].mode, 0);
        assert_ne!(mid.config.rules[0].flags & FLAG_PAUSED, 0);
        assert_eq!(mid.config.rules[1].mode, 2);
        assert_eq!(mid.config.rules[1].flags & FLAG_PAUSED, 0);

        // Exit fullscreen -> M1 restores Blur.
        ctrl.update_environment(&mons, &[], &[], false, false);
        let restored = mock.last_apply().expect("restored");
        assert_eq!(restored.config.rules[0].mode, 2);
        assert_eq!(restored.config.rules[0].flags & FLAG_PAUSED, 0);
    }

    #[test]
    fn test_smart_maximized_opacity_boost() {
        let tmp = TempTestDir::new("maximized");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(1005)));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let mons = vec![
            make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0),
            make_monitor("DISP:M2", "Side", 1920, 0, 1920, 1080, 1),
        ];
        ctrl.update_environment(&mons, &[], &["DISP:M1".to_string()], false, false);

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::DarkGlass;
        cfg.alpha = 140;
        cfg.smart_maximized = true;
        cfg.maximized_alpha = 228;
        let _ = ctrl.configure(cfg).expect("configure ok");

        let last = mock.last_apply().expect("applied");
        assert_eq!((last.config.rules[0].color >> 24) as u8, 228);
        assert_ne!(last.config.rules[0].flags & FLAG_MAXIMIZED, 0);
        assert_eq!((last.config.rules[1].color >> 24) as u8, 140);
        assert_eq!(last.config.rules[1].flags & FLAG_MAXIMIZED, 0);
    }

    #[test]
    fn test_default_keeps_glassmorphism_alpha_when_maximized() {
        let tmp = TempTestDir::new("default_max_glass");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(1006)));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let mons = vec![make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0)];
        ctrl.update_environment(&mons, &[], &["DISP:M1".to_string()], false, false);

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::Blur;
        cfg.alpha = 140;
        let _ = ctrl.configure(cfg).expect("configure ok");

        let last = mock.last_apply().expect("applied");
        assert_eq!((last.config.rules[0].color >> 24) as u8, 140);
        assert_eq!(last.config.rules[0].flags & FLAG_MAXIMIZED, 0);
    }

    #[test]
    fn test_performance_mode_downgrades_blur_to_tinted() {
        let tmp = TempTestDir::new("perf_mode");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(1006)));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let mons = vec![make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0)];
        ctrl.update_environment(&mons, &[], &[], false, false);

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::DarkGlass;
        cfg.performance_mode = true;
        let st = ctrl.configure(cfg).expect("configure ok");

        assert_eq!(st["state"], "degraded");
        assert_eq!(st["reason"], "performance_mode");
        assert_eq!(st["effectiveMode"], "tinted");
        assert_eq!(st["blurActive"], false);
        assert_eq!(st["degraded"], true);
        let last = mock.last_apply().expect("applied");
        assert_eq!(last.config.rules[0].mode, 1); // Tinted
    }

    #[test]
    fn test_transparency_disabled_and_power_saver_never_claim_blur() {
        let tmp = TempTestDir::new("degraded_truth");
        let mut p = xaml_probe(1007);
        p.transparency = false;
        let mock = Arc::new(MockTaskbarGlassBackend::new(p));
        mock.set_apply_degraded(true);
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let mons = vec![make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0)];
        ctrl.update_environment(&mons, &[], &[], false, false);

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::Blur;
        let st = ctrl.configure(cfg.clone()).expect("configure ok");
        assert_eq!(st["state"], "degraded");
        assert_eq!(st["reason"], "transparency_disabled");
        assert_eq!(st["degraded"], true);
        assert_eq!(st["blurActive"], false);
        assert_eq!(st["supportedModes"], serde_json::json!(["default", "tinted"]));

        // Now turn EnableTransparency back ON, but turn power_saver ON.
        let mut p2 = xaml_probe(1007);
        p2.transparency = true;
        mock.set_probe(Ok(p2));
        mock.set_apply_degraded(false);
        ctrl.update_environment(&mons, &[], &[], false, true);
        let st2 = ctrl.probe_and_status();
        assert_eq!(st2["state"], "degraded");
        assert_eq!(st2["reason"], "power_saver");
        assert_eq!(st2["degraded"], true);
        assert_eq!(st2["blurActive"], false);
        assert_eq!(st2["supportedModes"], serde_json::json!(["default", "tinted"]));
    }

    #[test]
    fn test_conflict_yields_without_writing_taskbar() {
        let tmp = TempTestDir::new("conflict");
        let mut p = xaml_probe(1008);
        p.conflict = true;
        p.conflict_name = Some("TranslucentTB.exe".to_string());
        let mock = Arc::new(MockTaskbarGlassBackend::new(p));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::DarkGlass;
        let st = ctrl.configure(cfg).expect("conflict returns status cleanly");
        assert_eq!(st["state"], "conflict");
        assert_eq!(st["reason"], "conflict");
        assert_eq!(st["system"]["conflictName"], "TranslucentTB.exe");
        assert_eq!(mock.apply_count(), 0);
    }

    #[test]
    fn test_hide_taskbar_yields_and_restores() {
        let tmp = TempTestDir::new("hide_tb");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(1009)));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let mons = vec![make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0)];
        ctrl.update_environment(&mons, &[], &[], false, false);

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::Blur;
        let _ = ctrl.configure(cfg).expect("configure ok");
        assert_eq!(mock.apply_count(), 1);

        // Hide taskbar -> pauses & restores default without leaving marker.
        ctrl.update_environment(&mons, &[], &[], true, false);
        let st_hidden = ctrl.probe_and_status();
        assert_eq!(st_hidden["state"], "paused");
        assert_eq!(st_hidden["reason"], "hide_taskbar");
        assert_eq!(mock.apply_count(), 2);
        let last = mock.last_apply().unwrap();
        assert_eq!(last.config.rules[0].mode, 0);
        assert_ne!(last.config.rules[0].flags & FLAG_PAUSED, 0);
        assert!(!tmp.0.join(MARKER_FILE_NAME).exists());

        // Unhide taskbar -> re-applies Blur.
        ctrl.update_environment(&mons, &[], &[], false, false);
        let st_shown = ctrl.probe_and_status();
        assert_eq!(st_shown["state"], "active");
        assert_eq!(mock.apply_count(), 3);
    }

    #[test]
    fn test_windows_autohide_keeps_glass_active_without_blocking() {
        let tmp = TempTestDir::new("win_autohide_glass");
        let mut probe = xaml_probe(1011);
        probe.auto_hide = true;
        let mock = Arc::new(MockTaskbarGlassBackend::new(probe));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let mons = vec![make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0)];
        ctrl.update_environment(&mons, &[], &[], false, false);

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::DarkGlass;
        let st = ctrl.configure(cfg).expect("configure ok");
        assert_eq!(st["state"], "active");
        assert_eq!(st["system"]["autoHide"], true);
        assert_eq!(mock.apply_count(), 1);
    }

    #[test]
    fn test_explorer_pid_change_invalidates_stale_cache() {
        let tmp = TempTestDir::new("pid_change");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(2001)));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let mons = vec![make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0)];
        ctrl.update_environment(&mons, &[], &[], false, false);

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::DarkGlass;
        let _ = ctrl.configure(cfg).expect("configure ok");
        assert_eq!(mock.apply_count(), 1);

        // Explorer restarts once with a new PID -> stale applied cache must be invalidated & re-applied.
        mock.set_probe(Ok(xaml_probe(2002)));
        ctrl.notify_shell_changed("taskbar_created");
        assert_eq!(mock.apply_count(), 2);
        assert_eq!(mock.last_apply().unwrap().explorer_pid, 2002);
    }

    #[test]
    fn test_display_wake_reapplies_with_same_pid_and_settings_but_foreground_does_not() {
        for classic in [false,true] {
            let tmp=TempTestDir::new("display_wake");let mut probe=xaml_probe(8301);
            if classic {probe.is_xaml=false;probe.is_classic=true;}
            let mock=Arc::new(MockTaskbarGlassBackend::new(probe));
            let ctrl=Arc::new(TaskbarGlassController::new_for_test(tmp.0.clone(),mock.clone(),Duration::ZERO));
            ctrl.update_environment(&[make_monitor("A","Primary",0,0,1920,1080,0)],&[],&[],false,false);
            let mut cfg=TaskbarGlassConfig::default();cfg.enabled=true;cfg.mode=TaskbarGlassMode::Blur;
            ctrl.configure(cfg).unwrap();assert_eq!(mock.apply_count(),1);
            ctrl.notify_shell_changed("foreground");assert_eq!(mock.apply_count(),1);
            ctrl.notify_shell_changed("win_event");assert_eq!(mock.apply_count(),2);
            ctrl.notify_shell_changed("display_power");assert_eq!(mock.apply_count(),3);
            assert_eq!(ctrl.probe_and_status()["state"],"active");
            assert_eq!(mock.apply_count(),3);
        }
    }

    #[test]
    fn test_unavailable_shell_recovery_is_bounded_and_new_wake_can_recover() {
        let tmp=TempTestDir::new("bounded_shell_recovery");
        let mut missing=xaml_probe(8401);missing.explorer_valid=false;missing.primary_hwnd=0;
        let mock=Arc::new(MockTaskbarGlassBackend::new(missing));
        let ctrl=Arc::new(TaskbarGlassController::new_for_test(tmp.0.clone(),mock.clone(),Duration::from_secs(3600)));
        ctrl.update_environment(&[make_monitor("A","Primary",0,0,1920,1080,0)],&[],&[],false,false);
        let mut cfg=TaskbarGlassConfig::default();cfg.enabled=true;cfg.mode=TaskbarGlassMode::Blur;
        assert!(ctrl.configure(cfg).is_err());
        for _ in 0..6 {let _=ctrl.flush_pending();}
        {
            let state=ctrl.inner.0.lock().unwrap();assert_eq!(state.recovery_retries,4);
            assert!(!state.dirty);assert!(state.config.enabled);assert!(!state.crash_loop_guarded);
            assert_eq!(state.last_status_json["blurActive"],false);
        }
        mock.set_probe(Ok(xaml_probe(8401)));
        ctrl.notify_shell_changed("display_power");
        assert_eq!(ctrl.flush_pending().unwrap()["state"],"active");assert_eq!(mock.apply_count(),1);
        assert_eq!(ctrl.inner.0.lock().unwrap().recovery_retries,0);
        ctrl.shutdown_and_restore().unwrap();
    }

    #[test]
    fn test_transient_apply_failure_recovers_without_another_user_action() {
        let tmp=TempTestDir::new("auto_recovery");
        let mock=Arc::new(MockTaskbarGlassBackend::new(xaml_probe(8501)));
        let ctrl=Arc::new(TaskbarGlassController::new_for_test(tmp.0.clone(),mock.clone(),Duration::from_millis(20)));
        ctrl.update_environment(&[make_monitor("A","Primary",0,0,1920,1080,0)],&[],&[],false,false);
        mock.set_next_apply_error(Some("HRESULT 0x80070490 targets=0".into()));
        let mut cfg=TaskbarGlassConfig::default();cfg.enabled=true;cfg.mode=TaskbarGlassMode::Blur;
        assert!(ctrl.configure(cfg).is_err());
        let deadline=Instant::now()+Duration::from_secs(3);
        while mock.apply_count()==0 && Instant::now()<deadline {thread::sleep(Duration::from_millis(10));}
        assert_eq!(mock.apply_count(),1);assert_eq!(ctrl.probe_and_status()["state"],"active");
        ctrl.shutdown_and_restore().unwrap();
    }

    #[test]
    fn test_explorer_30s_crash_loop_guard() {
        let tmp = TempTestDir::new("crash_guard");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(3001)));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let mons = vec![make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0)];
        ctrl.update_environment(&mons, &[], &[], false, false);

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::Blur;
        let _ = ctrl.configure(cfg).expect("configure ok");
        let t0 = Instant::now();

        // 1st restart at t0 + 5s -> re-applies.
        mock.set_probe(Ok(xaml_probe(3002)));
        let st1 = ctrl.reconcile_at_for_test(false, t0 + Duration::from_secs(5)).unwrap();
        assert_eq!(st1["state"], "active");
        assert_eq!(mock.apply_count(), 2);

        // 2nd restart within 30s (at t0 + 15s) -> crash-loop guard trips!
        mock.set_probe(Ok(xaml_probe(3003)));
        let st2 = ctrl.reconcile_at_for_test(false, t0 + Duration::from_secs(15)).unwrap();
        assert_eq!(st2["state"], "paused");
        assert_eq!(st2["reason"], "explorer_restart_guard");
        assert_eq!(st2["system"]["crashLoopGuarded"], true);
        assert_eq!(mock.apply_count(), 2);
    }

    #[test]
    fn test_marker_write_restore_all_and_recover_leftover() {
        let tmp = TempTestDir::new("marker_recover");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(4001)));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let mons = vec![make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0)];
        ctrl.update_environment(&mons, &[], &[], false, false);

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::DarkGlass;
        let _ = ctrl.configure(cfg).expect("configure ok");
        let marker_path = tmp.0.join(MARKER_FILE_NAME);
        assert!(marker_path.exists());

        // Normal restore_all clears marker and sends FLAG_FORCE_RESTORE + mode=0.
        let st = ctrl.restore_all().expect("restore ok");
        assert_eq!(st["state"], "disabled");
        assert!(!marker_path.exists());
        let restore_rec = mock.last_apply().unwrap();
        assert_ne!(restore_rec.config.default_flags & FLAG_FORCE_RESTORE, 0);
        assert_eq!(restore_rec.config.default_mode, 0);

        // Simulate crash leaving marker on disk; recover_leftover in a fresh controller restores & deletes marker.
        write_marker(&tmp.0, 4001, "classic_swca", &[[0, 0, 1920, 1080]]).unwrap();
        assert!(marker_path.exists());

        let mut classic = xaml_probe(4001);
        classic.is_xaml = false;
        classic.is_classic = true;
        let mock2 = Arc::new(MockTaskbarGlassBackend::new(classic));
        let ctrl2 = TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock2.clone(),
            Duration::ZERO,
        );
        ctrl2.recover_leftover().expect("recover ok");
        assert!(!marker_path.exists());
        assert_eq!(mock2.apply_count(), 1);
        let rec2 = mock2.last_apply().unwrap();
        assert_eq!(rec2.backend_kind, "classic_swca");
        assert_ne!(rec2.config.default_flags & FLAG_FORCE_RESTORE, 0);
        assert_eq!(rec2.config.rules[0].flags & FLAG_FORCE_RESTORE, FLAG_FORCE_RESTORE);
    }

    #[test]
    fn test_invalid_config_rejected() {
        let tmp = TempTestDir::new("invalid_cfg");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(5001)));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));

        let mut bad_hex = TaskbarGlassConfig::default();
        bad_hex.enabled = true;
        bad_hex.color = "not-a-color".to_string();
        assert!(ctrl.configure(bad_hex).is_err());

        let mut bad_theme = TaskbarGlassConfig::default();
        bad_theme.theme_color = "#123".to_string();
        assert!(ctrl.configure(bad_theme).is_err());

        let mut bad_override = TaskbarGlassConfig::default();
        bad_override.monitor_overrides.insert(
            "DISP:1".to_string(),
            TaskbarGlassMonitorOverride {
                enabled: true,
                mode: TaskbarGlassMode::Tinted,
                color: "#ZZZZZZ".to_string(),
                alpha: 100,
            },
        );
        assert!(ctrl.configure(bad_override).is_err());

        let mut empty_id = TaskbarGlassConfig::default();
        empty_id.monitor_ids.push("   ".to_string());
        assert!(ctrl.configure(empty_id).is_err());
        assert_eq!(mock.apply_count(), 0);
    }

    #[test]
    fn test_backend_target_not_found_no_false_success() {
        let tmp = TempTestDir::new("not_found");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(6001)));
        mock.set_next_apply_error(Some(
            "IslandTaskbarSend thất bại (HRESULT 0x80070490, targets=0)".to_string(),
        ));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::Blur;
        let res = ctrl.configure(cfg);
        assert!(res.is_err());

        // Status must reflect unsupported/no_taskbar_target and never claim blurActive!
        let (lock, _) = &*ctrl.inner;
        let st = lock.lock().unwrap().last_status_json.clone();
        assert_eq!(st["state"], "unsupported");
        assert_eq!(st["reason"], "no_taskbar_target");
        assert_eq!(st["blurActive"], false);
    }

    #[test]
    fn test_hide_border_flag_and_color_abgr_packing() {
        let tmp = TempTestDir::new("border_abgr");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(7001)));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let mons = vec![make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0)];
        ctrl.update_environment(&mons, &[], &[], false, false);

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::Tinted;
        cfg.smart_maximized = true;
        cfg.color_source = TaskbarGlassColorSource::Manual;
        cfg.color = "#1A2B3C".to_string();
        cfg.alpha = 0x7F;
        cfg.hide_border = true;
        let st = ctrl.configure(cfg).expect("configure ok");
        assert_eq!(st["state"], "active");

        let rec = mock.last_apply().unwrap();
        assert_ne!(rec.config.rules[0].flags & FLAG_HIDE_BORDER, 0);
        // ABGR: 0x7F_3C_2B_1A
        assert_eq!(rec.config.rules[0].color, 0x7F3C_2B1A);
    }

    #[test]
    fn test_color_source_theme_vs_manual() {
        let tmp = TempTestDir::new("color_source");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(7002)));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let mons = vec![make_monitor("DISP:M1", "Primary", 0, 0, 1920, 1080, 0)];
        ctrl.update_environment(&mons, &[], &[], false, false);

        let mut cfg = TaskbarGlassConfig::default();
        cfg.enabled = true;
        cfg.mode = TaskbarGlassMode::Blur;
        cfg.color_source = TaskbarGlassColorSource::Theme;
        cfg.theme_color = "#102030".to_string();
        cfg.color = "#AABBCC".to_string();
        cfg.alpha = 0x80;
        let _ = ctrl.configure(cfg.clone()).expect("theme color ok");
        assert_eq!(mock.last_apply().unwrap().config.rules[0].color, 0x8030_2010);

        cfg.color_source = TaskbarGlassColorSource::Manual;
        let _ = ctrl.configure(cfg).expect("manual color ok");
        assert_eq!(mock.last_apply().unwrap().config.rules[0].color, 0x80CC_BBAA);
    }

    #[test]
    fn test_restore_all_when_never_enabled_skips_native_probe_and_apply() {
        let tmp = TempTestDir::new("fast_restore_never_enabled");
        let mock = Arc::new(MockTaskbarGlassBackend::new(xaml_probe(9001)));
        mock.set_probe(Err("probe must not be called".into()));
        let ctrl = Arc::new(TaskbarGlassController::new_for_test(
            tmp.0.clone(),
            mock.clone(),
            Duration::ZERO,
        ));
        let st = ctrl.restore_all().expect("fast restore succeeds without native probe");
        assert_eq!(st["state"], "disabled");
        assert_eq!(mock.apply_count(), 0);
        ctrl.shutdown_and_restore().expect("shutdown succeeds without probe");
        assert_eq!(mock.apply_count(), 0);
    }

    #[test]
    fn test_tap_dll_tamper_detection_rewrites_same_size_modified_dll() {
        let tmp = TempTestDir::new("tap_sha256");
        let src_dll = tmp.0.join("island-taskbar-tap.dll");
        let mut payload = vec![0x41u8; 2048];
        payload[0] = b'M';
        payload[1] = b'Z';
        std::fs::write(&src_dll, &payload).unwrap();

        let (staged, expected_hash) = stage_tap_dll(&src_dll, &tmp.0).expect("initial stage ok");
        assert!(staged.is_file());
        assert_eq!(sha256_file_hex(&staged).unwrap(), expected_hash);

        // Tamper 1 byte in staged file while keeping exact byte length
        let mut tampered = std::fs::read(&staged).unwrap();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xFF;
        std::fs::write(&staged, &tampered).unwrap();
        assert_eq!(
            std::fs::metadata(&staged).unwrap().len(),
            payload.len() as u64
        );

        // Pre-load verification must reject tampered file
        assert!(load_staged_tap_dll(&staged, &expected_hash).is_err());

        // Re-staging must detect SHA-256 mismatch despite identical size and restore clean bytes
        let (re_staged, re_hash) = stage_tap_dll(&src_dll, &tmp.0).expect("re-stage restores");
        assert_eq!(re_staged, staged);
        assert_eq!(sha256_file_hex(&re_staged).unwrap(), re_hash);
    }
}
