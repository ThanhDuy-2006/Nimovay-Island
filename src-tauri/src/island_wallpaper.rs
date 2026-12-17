use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::ffi::c_void;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
#[cfg(test)]
use std::sync::atomic::AtomicU64;
use std::sync::{mpsc, Arc, Condvar, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, UNIX_EPOCH};

use windows::core::{w, Interface, BOOL, BSTR, HRESULT, HSTRING, PCWSTR, PWSTR};
#[cfg(test)]
use windows::Win32::Foundation::{FILETIME, HANDLE};
use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, LRESULT, RECT, RPC_E_CHANGED_MODE, WPARAM};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_10_1,
    D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Resource,
    ID3D11Texture2D, ID3D11VideoContext, ID3D11VideoDevice, ID3D11VideoProcessor,
    ID3D11VideoProcessorEnumerator, ID3D11VideoProcessorInputView,
    ID3D11VideoProcessorOutputView, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION,
    D3D11_TEX2D_VPIV, D3D11_TEX2D_VPOV, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_VIDEO_COLOR, D3D11_VIDEO_COLOR_0, D3D11_VIDEO_COLOR_RGBA,
    D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, D3D11_VIDEO_PROCESSOR_CONTENT_DESC,
    D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT, D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT,
    D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC, D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0,
    D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC, D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0,
    D3D11_VIDEO_PROCESSOR_STREAM, D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
    D3D11_VPIV_DIMENSION_TEXTURE2D, D3D11_VPOV_DIMENSION_TEXTURE2D,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_RATIONAL, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIAdapter, IDXGIDevice, IDXGIFactory2, IDXGISwapChain1, DXGI_PRESENT, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_DISCARD,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Media::MediaFoundation::{
    CLSID_MFMediaEngineClassFactory, IMFAttributes, IMFByteStream, IMFDXGIDeviceManager,
    IMFMediaEngine, IMFMediaEngineClassFactory, IMFMediaEngineNotify, IMFMediaEngineNotify_Impl,
    MFARGB, MFCreateAttributes, MFCreateDXGIDeviceManager, MFShutdown, MFStartup,
    MFVideoNormalizedRect, MFSTARTUP_NOSOCKET, MF_MEDIA_ENGINE_CALLBACK,
    MF_MEDIA_ENGINE_DXGI_MANAGER, MF_MEDIA_ENGINE_EVENT_CANPLAY, MF_MEDIA_ENGINE_EVENT_ENDED,
    MF_MEDIA_ENGINE_EVENT_ERROR, MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA,
    MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, MF_VERSION,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
#[cfg(test)]
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    DesktopWallpaper, FileOpenDialog, IDesktopWallpaper, IFileOpenDialog, IShellItem,
    DESKTOP_WALLPAPER_POSITION, DWPOS_CENTER, DWPOS_FILL, DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH,
    DWPOS_TILE, FOS_FILEMUSTEXIST, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, FindWindowExW,
    FindWindowW, GetShellWindow, GetWindowLongPtrW, GetWindowRect, PeekMessageW, PostMessageW,
    RegisterClassExW, RegisterWindowMessageW, SendMessageTimeoutW, SetParent, SetWindowLongPtrW,
    SetWindowPos, SystemParametersInfoW, TranslateMessage, GWLP_USERDATA, GWL_STYLE, HTTRANSPARENT,
    MSG, PBT_APMPOWERSTATUSCHANGE, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, PM_REMOVE, SMTO_NORMAL,
    SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_GETDESKWALLPAPER, SPI_SETDESKWALLPAPER,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_SHOWWINDOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    WM_CLOSE, WM_DISPLAYCHANGE, WM_ERASEBKGND, WM_NCHITTEST, WM_NULL, WM_POWERBROADCAST, WM_USER,
    WM_WTSSESSION_CHANGE, WNDCLASSEXW, WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TRANSPARENT, WS_POPUP,
};

#[link(name = "winmm")]
unsafe extern "system" {
    fn timeBeginPeriod(uperiod: u32) -> u32;
    fn timeEndPeriod(uperiod: u32) -> u32;
}

const WTS_SESSION_LOCK_CODE: usize = 0x7;
const WTS_SESSION_UNLOCK_CODE: usize = 0x8;
const HRESULT_ERROR_CANCELLED: HRESULT = HRESULT(0x800704C7u32 as i32);
const WM_ISLAND_RECT_UPDATE: u32 = WM_USER + 10;

const MF_STATE_PENDING: u32 = 0;
const MF_STATE_LOADED_META: u32 = 1;
const MF_STATE_CANPLAY: u32 = 2;
const MF_STATE_ERROR: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperFitMode {
    Fill,
    Fit,
}

impl Default for WallpaperFitMode {
    fn default() -> Self {
        Self::Fill
    }
}

impl WallpaperFitMode {
    pub fn parse_str(raw: Option<&str>) -> Self {
        match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
            Some("fit") => Self::Fit,
            _ => Self::Fill,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Fill => "fill",
            Self::Fit => "fit",
        }
    }

    pub fn to_dwpos(self) -> DESKTOP_WALLPAPER_POSITION {
        match self {
            Self::Fill => DWPOS_FILL,
            Self::Fit => DWPOS_FIT,
        }
    }
}

static HIGHRES_TIMER_REFCOUNT: Mutex<usize> = Mutex::new(0);
static HIGH_SYSTEM_LOAD: AtomicBool = AtomicBool::new(false);

pub fn set_high_system_load(high: bool) {
    HIGH_SYSTEM_LOAD.store(high, Ordering::Relaxed);
}

fn compute_video_poll_sleep_ms(avg_interval_ms: f64, since_last_frame_ms: f64, high_load: bool) -> u64 {
    if avg_interval_ms >= 12.0 {
        let rem = (avg_interval_ms - since_last_frame_ms).max(0.0);
        if rem > 10.0 {
            let max_sleep = if high_load { 16 } else { 12 };
            return ((rem * 0.6) as u64).clamp(4, max_sleep);
        }
    }
    if high_load { 8 } else { 4 }
}

fn highres_timer_acquire() {
    if let Ok(mut cnt) = HIGHRES_TIMER_REFCOUNT.lock() {
        if *cnt == 0 {
            unsafe {
                timeBeginPeriod(1);
            }
        }
        *cnt = cnt.saturating_add(1);
    }
}

fn highres_timer_release() {
    if let Ok(mut cnt) = HIGHRES_TIMER_REFCOUNT.lock() {
        if *cnt > 0 {
            *cnt -= 1;
            if *cnt == 0 {
                unsafe {
                    timeEndPeriod(1);
                }
            }
        }
    }
}

struct HighResTimerGuard {
    active: bool,
}

impl HighResTimerGuard {
    fn new(enabled: bool) -> Self {
        if enabled {
            highres_timer_acquire();
        }
        Self { active: enabled }
    }

    fn set_active(&mut self, want: bool) {
        if self.active == want {
            return;
        }
        if want {
            highres_timer_acquire();
        } else {
            highres_timer_release();
        }
        self.active = want;
    }
}

impl Drop for HighResTimerGuard {
    fn drop(&mut self) {
        if self.active {
            highres_timer_release();
            self.active = false;
        }
    }
}

pub const MAX_CONCURRENT_VIDEO_PLAYERS: usize = 6;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VideoWallpaperStatus {
    pub active: bool,
    pub playing: bool,
    pub paused_reason: String,
    pub decoder_info: String,
    pub source_path: String,
    #[serde(default)]
    pub monitor_id: String,
    pub monitor_index: usize,
    pub fallback_error: Option<String>,
    #[serde(default)]
    pub frames_presented: u64,
    #[serde(default)]
    pub frames_skipped: u64,
    #[serde(default)]
    pub loop_count: u64,
    #[serde(default)]
    pub avg_frame_interval_ms: f64,
    #[serde(default)]
    pub max_frame_interval_ms: f64,
    #[serde(default)]
    pub motion_kind: String,
}

#[cfg(test)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoDecodeBenchmark {
    pub decoder_info: String,
    pub native_width: u32,
    pub native_height: u32,
    pub elapsed_ms: f64,
    pub frames_presented: u64,
    pub effective_fps: f64,
    pub avg_frame_interval_ms: f64,
    pub p95_frame_interval_ms: f64,
    pub max_frame_interval_ms: f64,
    pub loop_count: u64,
    pub loop_seam_max_ms: f64,
    pub late_frames_gt_50ms: u64,
}

struct WallpaperEngineHandle {
    stop_flag: Arc<AtomicBool>,
    hwnd_raw: Arc<AtomicIsize>,
    fullscreen_paused: Arc<AtomicBool>,
    wake_cv: Arc<(Mutex<u64>, Condvar)>,
    target_rect: Arc<Mutex<Option<(i32, i32, u32, u32)>>>,
    done_signal: Arc<(Mutex<bool>, Condvar)>,
    join_handle: Option<JoinHandle<()>>,
}

static WALLPAPER_APP_EXITING: AtomicBool = AtomicBool::new(false);
static DISPLAY_POWER_OFF: AtomicBool = AtomicBool::new(false);
static WALLPAPER_LIFECYCLE_LOCK: Mutex<()> = Mutex::new(());
static WALLPAPER_ENGINES: Mutex<Option<HashMap<String, WallpaperEngineHandle>>> = Mutex::new(None);
static WALLPAPER_STATUSES: Mutex<Option<HashMap<String, VideoWallpaperStatus>>> = Mutex::new(None);
static FULLSCREEN_MONITOR_IDS: Mutex<Option<BTreeSet<String>>> = Mutex::new(None);
static FULLSCREEN_PAUSE_ALL: AtomicBool = AtomicBool::new(false);
static VIDEO_METADATA_CACHE: Mutex<Option<HashMap<String, (u64, u64)>>> = Mutex::new(None);

const MAX_CONSECUTIVE_TRANSFER_ERRORS: u32 = 8;
const DXGI_STATUS_OCCLUDED_HR: HRESULT = HRESULT(0x087A0001u32 as i32);

pub fn should_abort_transfer_loop(device_removed: bool, consecutive_errors: u32) -> bool {
    device_removed || consecutive_errors >= MAX_CONSECUTIVE_TRANSFER_ERRORS
}

pub fn set_app_exiting(exiting: bool) {
    WALLPAPER_APP_EXITING.store(exiting, Ordering::SeqCst);
    if exiting {
        if let Ok(guard) = WALLPAPER_ENGINES.lock() {
            if let Some(ref map) = *guard {
                for handle in map.values() {
                    handle.stop_flag.store(true, Ordering::SeqCst);
                    notify_engine_wake(&handle.wake_cv);
                }
            }
        }
    }
}

pub fn set_display_power_off(off: bool) {
    let prev = DISPLAY_POWER_OFF.swap(off, Ordering::Release);
    if prev != off {
        let wake_list: Vec<Arc<(Mutex<u64>, Condvar)>> = if let Ok(guard) = WALLPAPER_ENGINES.lock() {
            guard
                .as_ref()
                .map(|map| map.values().map(|h| Arc::clone(&h.wake_cv)).collect())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        for cv in wake_list {
            notify_engine_wake(&cv);
        }
    }

    if let Ok(mut st_guard) = WALLPAPER_STATUSES.lock() {
        if let Some(ref mut map) = *st_guard {
            for st in map.values_mut() {
                if st.active {
                    if off {
                        st.playing = false;
                        if st.paused_reason.is_empty() {
                            st.paused_reason = "display_off".to_string();
                        }
                    } else if st.paused_reason == "display_off" {
                        st.playing = true;
                        st.paused_reason.clear();
                    }
                }
            }
        }
    }
}

pub fn recover_after_display_wake() {
    let targets: Vec<(isize, Arc<(Mutex<u64>, Condvar)>)> = if let Ok(guard) = WALLPAPER_ENGINES.lock() {
        guard
            .as_ref()
            .map(|map| {
                map.values()
                    .map(|h| (h.hwnd_raw.load(Ordering::Acquire), Arc::clone(&h.wake_cv)))
                    .collect()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    for (raw, cv) in targets {
        notify_engine_wake(&cv);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(raw as *mut c_void)),
                    WM_ISLAND_RECT_UPDATE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }
}

pub fn monitor_ids_needing_recovery() -> Vec<String> {
    if let Ok(guard) = WALLPAPER_STATUSES.lock() {
        if let Some(ref map) = *guard {
            return map
                .iter()
                .filter(|(_, st)| !st.active || st.fallback_error.is_some())
                .map(|(id, _)| id.clone())
                .collect();
        }
    }
    Vec::new()
}

fn notify_engine_wake(pair: &(Mutex<u64>, Condvar)) {
    if let Ok(mut seq) = pair.0.lock() {
        *seq = seq.wrapping_add(1);
        pair.1.notify_all();
    }
}

fn normalize_monitor_key(monitor_id: &str, monitor_index: usize) -> String {
    let trimmed = monitor_id.trim();
    if trimmed.is_empty() {
        format!("IDX:{}", monitor_index)
    } else {
        trimmed.to_string()
    }
}

fn is_monitor_fullscreen(monitor_id: &str) -> bool {
    if FULLSCREEN_PAUSE_ALL.load(Ordering::Acquire) {
        return true;
    }
    if let Ok(guard) = FULLSCREEN_MONITOR_IDS.lock() {
        if let Some(ref set) = *guard {
            return set.contains(monitor_id);
        }
    }
    false
}

fn cache_validated_video_metadata(path_str: &str, path: &Path) {
    if let Ok(meta) = std::fs::metadata(path) {
        let mtime_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        if let Ok(mut guard) = VIDEO_METADATA_CACHE.lock() {
            let map = guard.get_or_insert_with(HashMap::new);
            if map.len() >= 32 {
                map.clear();
            }
            map.insert(path_str.to_string(), (meta.len(), mtime_ms));
        }
    }
}

struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn init_apartment() -> Result<Self, String> {
        Self::init_with_flags(COINIT_APARTMENTTHREADED)
    }

    fn init_multithreaded() -> Result<Self, String> {
        Self::init_with_flags(COINIT_MULTITHREADED)
    }

    fn init_with_flags(flags: windows::Win32::System::Com::COINIT) -> Result<Self, String> {
        let hr = unsafe { CoInitializeEx(None, flags) };
        if hr.is_ok() {
            Ok(Self {
                should_uninit: true,
            })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self {
                should_uninit: false,
            })
        } else {
            Err(format!("CoInitializeEx failed: {:?}", hr))
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe { CoUninitialize() };
        }
    }
}

pub fn clean_windows_path_string(path: &Path) -> String {
    let raw = path.to_string_lossy().to_string();
    if raw.starts_with(r"\\?\UNC\") || raw.starts_with(r"\\?\unc\") {
        return String::new();
    }
    let clean = if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw
    };
    if crate::island_search::is_unc_or_device_path(&clean) {
        String::new()
    } else {
        clean
    }
}

unsafe fn pwstr_to_string_and_free(pw: PWSTR) -> String {
    if pw.0.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    unsafe {
        while *pw.0.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(pw.0, len);
        let out = String::from_utf16_lossy(slice);
        CoTaskMemFree(Some(pw.0 as *const c_void));
        out
    }
}

pub fn validate_static_image_file(path: &Path) -> Result<(), String> {
    if clean_windows_path_string(path).is_empty() {
        return Err("Không hỗ trợ đường dẫn mạng UNC hoặc thiết bị cho ảnh tĩnh".to_string());
    }
    if !path.is_file() {
        return Err(format!("Không tìm thấy tệp ảnh tĩnh: {}", path.display()));
    }
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("Không thể đọc thông tin ảnh tĩnh {}: {}", path.display(), e))?;
    let len = meta.len();
    if len < 12 || len > 64 * 1024 * 1024 {
        return Err(format!("Kích thước tệp ảnh không hợp lệ ({} bytes)", len));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .ok_or_else(|| "Tệp ảnh tĩnh thiếu phần mở rộng".to_string())?;
    if !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "bmp" | "webp") {
        return Err(format!("Định dạng ảnh '.{}' không được hỗ trợ", ext));
    }

    let mut f = File::open(path)
        .map_err(|e| format!("Không thể mở tệp ảnh tĩnh {}: {}", path.display(), e))?;
    let mut head = [0u8; 12];
    f.read_exact(&mut head)
        .map_err(|e| format!("Không thể đọc header ảnh tĩnh: {}", e))?;

    let is_jpeg = head[0] == 0xFF && head[1] == 0xD8 && head[2] == 0xFF;
    let is_png = head[..8] == [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    let is_bmp = head[0] == 0x42 && head[1] == 0x4D;
    let is_webp = &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP";

    let valid_sig = match ext.as_str() {
        "jpg" | "jpeg" => is_jpeg,
        "png" => is_png,
        "bmp" => is_bmp,
        "webp" => is_webp,
        _ => false,
    };
    if !valid_sig && !(is_jpeg || is_png || is_bmp || is_webp) {
        return Err(format!(
            "Tệp '{}' không phải dữ liệu ảnh hợp lệ (JPEG/PNG/BMP/WEBP)",
            path.display()
        ));
    }
    Ok(())
}

pub fn validate_video_file(path: &Path) -> Result<(), String> {
    if clean_windows_path_string(path).is_empty() {
        return Err("Không hỗ trợ đường dẫn mạng UNC hoặc thiết bị cho tệp video".to_string());
    }
    if !path.is_file() {
        return Err(format!(
            "Không tìm thấy tệp video (có thể đã bị di chuyển hoặc xóa): {}",
            path.display()
        ));
    }
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("Không thể đọc thông tin tệp video {}: {}", path.display(), e))?;
    let len = meta.len();
    if len < 64 {
        return Err(format!(
            "Tệp video quá nhỏ hoặc bị hỏng ({} bytes): {}",
            len,
            path.display()
        ));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .ok_or_else(|| "Tệp video thiếu phần mở rộng".to_string())?;
    if !matches!(
        ext.as_str(),
        "mp4" | "m4v" | "mov" | "mkv" | "webm" | "wmv" | "avi"
    ) {
        return Err(format!(
            "Định dạng video '.{}' không được hỗ trợ (hỗ trợ MP4, M4V, MOV, MKV, WEBM, WMV, AVI)",
            ext
        ));
    }

    let mut f = File::open(path)
        .map_err(|e| format!("Không thể mở tệp video {}: {}", path.display(), e))?;
    let mut head = [0u8; 16];
    f.read_exact(&mut head)
        .map_err(|e| format!("Không thể đọc header tệp video: {}", e))?;

    let is_isobmff = matches!(
        &head[4..8],
        b"ftyp" | b"moov" | b"mdat" | b"wide" | b"free" | b"skip" | b"pnot"
    );
    let is_ebml = head[0..4] == [0x1A, 0x45, 0xDF, 0xA3];
    let is_avi = &head[0..4] == b"RIFF" && &head[8..12] == b"AVI ";
    const WMV_GUID: [u8; 16] = [
        0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE,
        0x6C,
    ];
    let is_wmv = head == WMV_GUID;

    let valid_sig = match ext.as_str() {
        "mp4" | "m4v" | "mov" => is_isobmff,
        "mkv" | "webm" => is_ebml,
        "avi" => is_avi,
        "wmv" => is_wmv,
        _ => false,
    };
    if !valid_sig && !(is_isobmff || is_ebml || is_avi || is_wmv) {
        return Err(format!(
            "Tệp '{}' không có chữ ký container video hợp lệ",
            path.display()
        ));
    }
    Ok(())
}

pub fn path_to_mf_source_url(clean_path: &str) -> String {
    if !clean_path.contains('#') && !clean_path.contains('?') && !clean_path.contains('%') {
        return clean_path.to_string();
    }
    let mut out = String::from("file:///");
    for ch in clean_path.chars() {
        match ch {
            '\\' => out.push('/'),
            '%' => out.push_str("%25"),
            '#' => out.push_str("%23"),
            '?' => out.push_str("%3F"),
            ' ' => out.push_str("%20"),
            _ => out.push(ch),
        }
    }
    out
}

fn dwpos_to_reg_style_tile(pos: i32) -> (&'static str, &'static str) {
    if pos == DWPOS_FIT.0 {
        ("6", "0")
    } else if pos == DWPOS_STRETCH.0 {
        ("2", "0")
    } else if pos == DWPOS_TILE.0 {
        ("0", "1")
    } else if pos == DWPOS_CENTER.0 {
        ("0", "0")
    } else if pos == DWPOS_SPAN.0 {
        ("22", "0")
    } else {
        ("10", "0")
    }
}

fn reg_style_tile_to_dwpos(style: &str, tile: &str) -> i32 {
    if tile.trim() == "1" {
        return DWPOS_TILE.0;
    }
    match style.trim() {
        "6" => DWPOS_FIT.0,
        "2" => DWPOS_STRETCH.0,
        "0" => DWPOS_CENTER.0,
        "22" => DWPOS_SPAN.0,
        _ => DWPOS_FILL.0,
    }
}

fn write_desktop_wallpaper_registry_style(pos: i32) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (desktop_key, _) = hkcu
        .create_subkey(r"Control Panel\Desktop")
        .map_err(|e| format!("Không thể mở Registry Control Panel\\Desktop: {}", e))?;
    let (style, tile) = dwpos_to_reg_style_tile(pos);
    desktop_key
        .set_value("WallpaperStyle", &style)
        .map_err(|e| format!("Không thể ghi WallpaperStyle: {}", e))?;
    desktop_key
        .set_value("TileWallpaper", &tile)
        .map_err(|e| format!("Không thể ghi TileWallpaper: {}", e))?;
    Ok(())
}

pub fn get_current_wallpaper_position() -> Option<i32> {
    if let Ok(_com) = ComGuard::init_apartment() {
        unsafe {
            if let Ok(dw) =
                CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL)
            {
                if let Ok(pos) = dw.GetPosition() {
                    return Some(pos.0);
                }
            }
        }
    }
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(desktop_key) = hkcu.open_subkey_with_flags(r"Control Panel\Desktop", KEY_READ) {
        let style: String = desktop_key.get_value("WallpaperStyle").unwrap_or_default();
        let tile: String = desktop_key.get_value("TileWallpaper").unwrap_or_default();
        if !style.is_empty() || !tile.is_empty() {
            return Some(reg_style_tile_to_dwpos(&style, &tile));
        }
    }
    None
}

pub fn set_wallpaper_position_raw(pos: i32) -> Result<(), String> {
    let _ = write_desktop_wallpaper_registry_style(pos);
    if let Ok(_com) = ComGuard::init_apartment() {
        unsafe {
            if let Ok(dw) =
                CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL)
            {
                if dw.SetPosition(DESKTOP_WALLPAPER_POSITION(pos)).is_ok() {
                    return Ok(());
                }
            }
        }
    }
    let current = get_current_static_wallpaper(None, 0).unwrap_or_default();
    if !current.trim().is_empty() {
        let mut wide: Vec<u16> = current.encode_utf16().collect();
        wide.push(0);
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                Some(wide.as_ptr() as *mut c_void),
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            );
        }
    }
    Ok(())
}

unsafe fn find_desktop_wallpaper_monitor_id(
    dw: &IDesktopWallpaper,
    target_rect: Option<MonitorRect>,
    fallback_idx: Option<usize>,
) -> Option<PWSTR> {
    let count = unsafe { dw.GetMonitorDevicePathCount() }.unwrap_or(0);
    if count == 0 {
        return None;
    }

    if let Some(tr) = target_rect {
        let mut best_overlap_pw: Option<PWSTR> = None;
        let mut best_overlap_area: i64 = 0;

        for i in 0..count {
            let Ok(pw) = (unsafe { dw.GetMonitorDevicePathAt(i) }) else {
                continue;
            };
            if pw.0.is_null() {
                continue;
            }
            if let Ok(rc) = unsafe { dw.GetMonitorRECT(PCWSTR(pw.0)) } {
                if rc.left == tr.left
                    && rc.top == tr.top
                    && rc.right == tr.right
                    && rc.bottom == tr.bottom
                {
                    if let Some(old) = best_overlap_pw {
                        unsafe { CoTaskMemFree(Some(old.0 as *const c_void)) };
                    }
                    return Some(pw);
                }
                let ix = (rc.right.min(tr.right) - rc.left.max(tr.left)).max(0) as i64;
                let iy = (rc.bottom.min(tr.bottom) - rc.top.max(tr.top)).max(0) as i64;
                let area = ix * iy;
                if area > best_overlap_area {
                    best_overlap_area = area;
                    if let Some(old) = best_overlap_pw {
                        unsafe { CoTaskMemFree(Some(old.0 as *const c_void)) };
                    }
                    best_overlap_pw = Some(pw);
                } else {
                    unsafe { CoTaskMemFree(Some(pw.0 as *const c_void)) };
                }
            } else {
                unsafe { CoTaskMemFree(Some(pw.0 as *const c_void)) };
            }
        }
        if best_overlap_pw.is_some() {
            return best_overlap_pw;
        }
    }

    if let Some(idx) = fallback_idx {
        if (idx as u32) < count {
            if let Ok(pw) = unsafe { dw.GetMonitorDevicePathAt(idx as u32) } {
                if !pw.0.is_null() {
                    return Some(pw);
                }
            }
        }
    }
    None
}

pub fn get_current_static_wallpaper(
    monitor_rect: Option<MonitorRect>,
    monitor_index: usize,
) -> Result<String, String> {
    let _com = ComGuard::init_apartment()?;
    unsafe {
        if let Ok(dw) = CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL)
        {
            if let Some(mon_pw) =
                find_desktop_wallpaper_monitor_id(&dw, monitor_rect, Some(monitor_index))
            {
                let wall_res = dw.GetWallpaper(PCWSTR(mon_pw.0));
                CoTaskMemFree(Some(mon_pw.0 as *const c_void));
                if let Ok(wall_pw) = wall_res {
                    let s = pwstr_to_string_and_free(wall_pw);
                    if !s.trim().is_empty() {
                        return Ok(s);
                    }
                }
            }
            if let Ok(wall_pw) = dw.GetWallpaper(PCWSTR::null()) {
                let s = pwstr_to_string_and_free(wall_pw);
                if !s.trim().is_empty() {
                    return Ok(s);
                }
            }
        }
    }

    let mut buf = [0u16; 520];
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if ok.is_ok() {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        return Ok(String::from_utf16_lossy(&buf[..len]));
    }
    Err("Không thể đọc hình nền tĩnh hiện tại của Windows".to_string())
}

pub fn set_static_wallpaper(
    path: &Path,
    monitor_rect: Option<MonitorRect>,
    monitor_index: Option<usize>,
    fit_mode: WallpaperFitMode,
) -> Result<(), String> {
    validate_static_image_file(path)?;
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let path_str = clean_windows_path_string(&abs);
    let _com = ComGuard::init_apartment()?;
    let h_path = HSTRING::from(path_str.as_str());
    let target_pos = fit_mode.to_dwpos();

    unsafe {
        if let Ok(dw) = CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL)
        {
            let _ = dw.SetPosition(target_pos);
            let res = if let Some(mon_pw) =
                find_desktop_wallpaper_monitor_id(&dw, monitor_rect, monitor_index)
            {
                let r = dw.SetWallpaper(PCWSTR(mon_pw.0), &h_path);
                CoTaskMemFree(Some(mon_pw.0 as *const c_void));
                r
            } else {
                dw.SetWallpaper(PCWSTR::null(), &h_path)
            };
            if res.is_ok() {
                let _ = dw.SetPosition(target_pos);
                let _ = write_desktop_wallpaper_registry_style(target_pos.0);
                return Ok(());
            }
        }
    }

    write_desktop_wallpaper_registry_style(target_pos.0)?;
    let mut wide: Vec<u16> = path_str.encode_utf16().collect();
    wide.push(0);
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_ptr() as *mut c_void),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
        .map_err(|e| format!("SystemParametersInfoW(SPI_SETDESKWALLPAPER) failed: {}", e))?;
    }
    Ok(())
}

pub fn pick_theme_background_file_dialog(kind: Option<&str>, owner_hwnd: isize) -> Result<Option<String>, String> {
    let _com = ComGuard::init_apartment()?;
    let norm_kind = kind.map(|s| s.trim().to_ascii_lowercase());
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("Không thể mở hộp thoại chọn tệp: {}", e))?;

        let opts = dialog
            .GetOptions()
            .map_err(|e| format!("IFileOpenDialog::GetOptions failed: {}", e))?;
        dialog
            .SetOptions(opts | FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR)
            .map_err(|e| format!("IFileOpenDialog::SetOptions failed: {}", e))?;

        match norm_kind.as_deref() {
            Some("video") => {
                let _ = dialog.SetTitle(w!("Chọn video nền cho chủ đề"));
                let filters = [
                    COMDLG_FILTERSPEC {
                        pszName: w!("Video nền (MP4, M4V, MOV, MKV, WEBM, WMV, AVI)"),
                        pszSpec: w!("*.mp4;*.m4v;*.mov;*.mkv;*.webm;*.wmv;*.avi"),
                    },
                    COMDLG_FILTERSPEC {
                        pszName: w!("Tất cả tệp"),
                        pszSpec: w!("*.*"),
                    },
                ];
                let _ = dialog.SetFileTypes(&filters);
                let _ = dialog.SetFileTypeIndex(1);
            }
            Some("static") | Some("image") => {
                let _ = dialog.SetTitle(w!("Chọn ảnh tĩnh nền cho chủ đề"));
                let filters = [
                    COMDLG_FILTERSPEC {
                        pszName: w!("Ảnh tĩnh (JPEG, PNG, BMP, WEBP)"),
                        pszSpec: w!("*.jpg;*.jpeg;*.png;*.bmp;*.webp"),
                    },
                    COMDLG_FILTERSPEC {
                        pszName: w!("Tất cả tệp"),
                        pszSpec: w!("*.*"),
                    },
                ];
                let _ = dialog.SetFileTypes(&filters);
                let _ = dialog.SetFileTypeIndex(1);
            }
            _ => {
                let _ = dialog.SetTitle(w!("Chọn ảnh hoặc video nền cho Desktop"));
                let filters = [
                    COMDLG_FILTERSPEC {
                        pszName: w!("Ảnh & Video nền"),
                        pszSpec: w!("*.jpg;*.jpeg;*.png;*.bmp;*.webp;*.mp4;*.m4v;*.mov;*.mkv;*.webm;*.wmv;*.avi"),
                    },
                    COMDLG_FILTERSPEC {
                        pszName: w!("Ảnh tĩnh (JPEG, PNG, BMP, WEBP)"),
                        pszSpec: w!("*.jpg;*.jpeg;*.png;*.bmp;*.webp"),
                    },
                    COMDLG_FILTERSPEC {
                        pszName: w!("Video nền (MP4, MKV, WEBM, MOV)"),
                        pszSpec: w!("*.mp4;*.m4v;*.mov;*.mkv;*.webm;*.wmv;*.avi"),
                    },
                ];
                let _ = dialog.SetFileTypes(&filters);
                let _ = dialog.SetFileTypeIndex(1);
            }
        }

        match dialog.Show(if owner_hwnd == 0 { None } else { Some(HWND(owner_hwnd as *mut c_void)) }) {
            Ok(()) => {
                let item: IShellItem = dialog
                    .GetResult()
                    .map_err(|e| format!("IFileOpenDialog::GetResult failed: {}", e))?;
                let pw: PWSTR = item
                    .GetDisplayName(SIGDN_FILESYSPATH)
                    .map_err(|e| format!("IShellItem::GetDisplayName failed: {}", e))?;
                let selected = pwstr_to_string_and_free(pw);
                let trimmed = selected.trim().to_string();
                if trimmed.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(trimmed))
                }
            }
            Err(e) if e.code() == HRESULT_ERROR_CANCELLED => Ok(None),
            Err(e) => Err(format!("Hộp thoại chọn tệp thất bại: {}", e)),
        }
    }
}

struct DesktopLayerTarget {
    worker_w: HWND,
    progman: HWND,
    defview_hwnd: HWND,
}

fn find_desktop_layer_target() -> Result<DesktopLayerTarget, String> {
    // Some Explorer versions expose the desktop via GetShellWindow instead.
    // Still enumerate WorkerW even when the Progman class is unavailable.
    let progman = unsafe { FindWindowW(w!("Progman"), None) }
        .unwrap_or_else(|_| unsafe { GetShellWindow() });

    let mut msg_result: usize = 0;
    if !progman.0.is_null() { unsafe {
        let _ = SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0xD),
            LPARAM(0x1),
            SMTO_NORMAL,
            1000,
            Some(&mut msg_result),
        );
    } }

    struct EnumCtx {
        defview_hwnd: HWND,
        defview_parent: HWND,
        worker_w: HWND,
    }
    let mut ctx = EnumCtx {
        defview_hwnd: HWND::default(),
        defview_parent: HWND::default(),
        worker_w: HWND::default(),
    };

    unsafe extern "system" fn enum_top_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            let ctx = &mut *(lparam.0 as *mut EnumCtx);
            if let Ok(defview) = FindWindowExW(Some(hwnd), None, w!("SHELLDLL_DefView"), None) {
                if !defview.0.is_null() {
                    ctx.defview_hwnd = defview;
                    ctx.defview_parent = hwnd;
                    if let Ok(sibling_ww) = FindWindowExW(None, Some(hwnd), w!("WorkerW"), None) {
                        if !sibling_ww.0.is_null() {
                            ctx.worker_w = sibling_ww;
                        }
                    }
                    return BOOL(0);
                }
            }
        }
        BOOL(1)
    }

    unsafe {
        let _ = EnumWindows(Some(enum_top_proc), LPARAM(&mut ctx as *mut EnumCtx as isize));
    }

    if ctx.defview_hwnd.0.is_null() && !progman.0.is_null() {
        if let Ok(defview) = unsafe { FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None) }
        {
            if !defview.0.is_null() {
                ctx.defview_hwnd = defview;
                ctx.defview_parent = progman;
            }
        }
    }

    if ctx.worker_w.0.is_null() && !progman.0.is_null() {
        if let Ok(child_ww) = unsafe { FindWindowExW(Some(progman), None, w!("WorkerW"), None) } {
            if !child_ww.0.is_null() {
                ctx.worker_w = child_ww;
            }
        }
    }

    if ctx.defview_hwnd.0.is_null() && ctx.worker_w.0.is_null() {
        return Err("Không tìm thấy lớp SHELLDLL_DefView/WorkerW trên desktop".to_string());
    }

    Ok(DesktopLayerTarget {
        worker_w: ctx.worker_w,
        progman: if !ctx.defview_parent.0.is_null() { ctx.defview_parent } else { progman },
        defview_hwnd: ctx.defview_hwnd,
    })
}

// Use Explorer's actual folder flags, including changes made in Windows' View menu.
// Hiding SysListView32 alone does not reflect FWF_NOICONS and is reset on refresh.
fn with_desktop_folder_view<T>(
    action: impl FnOnce(&windows::Win32::UI::Shell::IFolderView2) -> windows::core::Result<T>,
) -> Result<T, String> {
    use windows::Win32::System::Com::IServiceProvider;
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Shell::{
        IFolderView2, IShellBrowser, IShellWindows, SID_STopLevelBrowser, SWC_DESKTOP,
        SWFO_NEEDDISPATCH, ShellWindows,
    };
    let _com = ComGuard::init_apartment()?;
    unsafe {
        let shell: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)
            .map_err(|e| format!("Không kết nối được Windows Explorer: {}", e))?;
        let empty = VARIANT::default();
        let mut hwnd = 0;
        let dispatch = shell
            .FindWindowSW(&empty, &empty, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)
            .map_err(|e| format!("Desktop Explorer chưa sẵn sàng: {}", e))?;
        let provider: IServiceProvider = dispatch.cast().map_err(|e| e.to_string())?;
        let browser: IShellBrowser = provider
            .QueryService(&SID_STopLevelBrowser)
            .map_err(|e| e.to_string())?;
        let view: IFolderView2 = browser
            .QueryActiveShellView()
            .and_then(|v| v.cast())
            .map_err(|e| e.to_string())?;
        action(&view).map_err(|e| format!("Không thay đổi được biểu tượng desktop: {}", e))
    }
}

pub fn desktop_icons_visible() -> Result<bool, String> {
    use windows::Win32::UI::Shell::FWF_NOICONS;
    with_desktop_folder_view(|view| unsafe {
        view.GetCurrentFolderFlags()
            .map(|flags| flags & FWF_NOICONS.0 as u32 == 0)
    })
}

pub fn set_desktop_icons_visible(visible: bool) -> Result<bool, String> {
    use windows::Win32::UI::Shell::FWF_NOICONS;
    with_desktop_folder_view(|view| unsafe {
        let mask = FWF_NOICONS.0 as u32;
        view.SetCurrentFolderFlags(mask, if visible { 0 } else { mask })?;
        view.GetCurrentFolderFlags().map(|flags| flags & mask == 0)
    })
    .and_then(|actual| {
        if actual == visible {
            Ok(actual)
        } else {
            Err("Windows Explorer chưa đổi trạng thái biểu tượng desktop".into())
        }
    })
}

pub fn compute_relative_desktop_origin(
    mon_x: i32,
    mon_y: i32,
    parent_left: i32,
    parent_top: i32,
) -> (i32, i32) {
    (mon_x.saturating_sub(parent_left), mon_y.saturating_sub(parent_top))
}

fn desktop_child_style(style: u32) -> u32 {
    (style & !WS_POPUP.0) | WS_CHILD.0
}

pub fn attach_behind_desktop_icons(
    hwnd: HWND,
    mon_x: i32,
    mon_y: i32,
    mon_w: u32,
    mon_h: u32,
) -> Result<(), String> {
    let target = find_desktop_layer_target()?;
    unsafe {
        // SetParent does not change WS_POPUP to WS_CHILD automatically.
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        SetWindowLongPtrW(hwnd, GWL_STYLE, desktop_child_style(style) as isize);
        if !target.worker_w.0.is_null() {
            SetParent(hwnd, Some(target.worker_w))
                .map_err(|e| format!("SetParent(WorkerW) failed: {}", e))?;
            let mut parent_rect = RECT::default();
            let _ = GetWindowRect(target.worker_w, &mut parent_rect);
            let (rel_x, rel_y) =
                compute_relative_desktop_origin(mon_x, mon_y, parent_rect.left, parent_rect.top);
            SetWindowPos(
                hwnd,
                None,
                rel_x,
                rel_y,
                mon_w as i32,
                mon_h as i32,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
            )
            .map_err(|e| format!("SetWindowPos(WorkerW) failed: {}", e))?;
        } else {
            SetParent(hwnd, Some(target.progman))
                .map_err(|e| format!("SetParent(Progman) failed: {}", e))?;
            let mut parent_rect = RECT::default();
            let _ = GetWindowRect(target.progman, &mut parent_rect);
            let (rel_x, rel_y) =
                compute_relative_desktop_origin(mon_x, mon_y, parent_rect.left, parent_rect.top);
            let insert_after = if !target.defview_hwnd.0.is_null() {
                Some(target.defview_hwnd)
            } else {
                None
            };
            SetWindowPos(
                hwnd,
                insert_after,
                rel_x,
                rel_y,
                mon_w as i32,
                mon_h as i32,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
            )
            .map_err(|e| format!("SetWindowPos(Progman) failed: {}", e))?;
        }
    }
    Ok(())
}

#[windows::core::implement(IMFMediaEngineNotify)]
struct WallpaperMfNotify {
    state: Arc<AtomicU32>,
    error_code: Arc<AtomicU32>,
    ended_count: Arc<AtomicU32>,
}

impl IMFMediaEngineNotify_Impl for WallpaperMfNotify_Impl {
    fn EventNotify(&self, event: u32, param1: usize, _param2: u32) -> windows::core::Result<()> {
        if event == MF_MEDIA_ENGINE_EVENT_CANPLAY.0 as u32 {
            self.state.store(MF_STATE_CANPLAY, Ordering::Release);
        } else if event == MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA.0 as u32 {
            let _ = self.state.compare_exchange(
                MF_STATE_PENDING,
                MF_STATE_LOADED_META,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
        } else if event == MF_MEDIA_ENGINE_EVENT_ENDED.0 as u32 {
            self.ended_count.fetch_add(1, Ordering::AcqRel);
        } else if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            self.error_code.store(param1 as u32, Ordering::Release);
            self.state.store(MF_STATE_ERROR, Ordering::Release);
        }
        Ok(())
    }
}

fn compute_video_fit_rects(
    vid_w: u32,
    vid_h: u32,
    mon_w: u32,
    mon_h: u32,
    fit_mode: WallpaperFitMode,
) -> (Option<MFVideoNormalizedRect>, RECT) {
    let full_dst = RECT {
        left: 0,
        top: 0,
        right: mon_w.max(1) as i32,
        bottom: mon_h.max(1) as i32,
    };
    if vid_w == 0 || vid_h == 0 || mon_w == 0 || mon_h == 0 {
        return (None, full_dst);
    }
    let vid_aspect = (vid_w as f64) / (vid_h as f64);
    let mon_aspect = (mon_w as f64) / (mon_h as f64);
    if (vid_aspect - mon_aspect).abs() < 0.002 {
        return (None, full_dst);
    }

    match fit_mode {
        WallpaperFitMode::Fill => {
            if mon_aspect > vid_aspect {
                let h_norm = (vid_aspect / mon_aspect).clamp(0.05, 1.0) as f32;
                let top = ((1.0 - h_norm) * 0.5).clamp(0.0, 0.45);
                (
                    Some(MFVideoNormalizedRect {
                        left: 0.0,
                        top,
                        right: 1.0,
                        bottom: 1.0 - top,
                    }),
                    full_dst,
                )
            } else {
                let w_norm = (mon_aspect / vid_aspect).clamp(0.05, 1.0) as f32;
                let left = ((1.0 - w_norm) * 0.5).clamp(0.0, 0.45);
                (
                    Some(MFVideoNormalizedRect {
                        left,
                        top: 0.0,
                        right: 1.0 - left,
                        bottom: 1.0,
                    }),
                    full_dst,
                )
            }
        }
        WallpaperFitMode::Fit => {
            if mon_aspect > vid_aspect {
                let dst_h = mon_h as f64;
                let dst_w = (dst_h * vid_aspect).round().max(1.0).min(mon_w as f64);
                let left = (((mon_w as f64) - dst_w) * 0.5).round() as i32;
                (
                    None,
                    RECT {
                        left,
                        top: 0,
                        right: left + dst_w as i32,
                        bottom: mon_h as i32,
                    },
                )
            } else {
                let dst_w = mon_w as f64;
                let dst_h = (dst_w / vid_aspect).round().max(1.0).min(mon_h as f64);
                let top = (((mon_h as f64) - dst_h) * 0.5).round() as i32;
                (
                    None,
                    RECT {
                        left: 0,
                        top,
                        right: mon_w as i32,
                        bottom: top + dst_h as i32,
                    },
                )
            }
        }
    }
}

struct SharedVideoDevice {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    level: D3D_FEATURE_LEVEL,
    mt: Option<ID3D11Multithread>,
    ctx_lock: Mutex<()>,
}

impl SharedVideoDevice {
    fn with_context<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&ID3D11Device, &ID3D11DeviceContext) -> R,
    {
        let _ctx_guard = self.ctx_lock.lock().unwrap_or_else(|e| e.into_inner());
        struct MtLeaveGuard<'a>(Option<&'a ID3D11Multithread>);
        impl<'a> Drop for MtLeaveGuard<'a> {
            fn drop(&mut self) {
                if let Some(mt) = self.0 {
                    unsafe {
                        mt.Leave();
                    }
                }
            }
        }
        if let Some(ref mt) = self.mt {
            unsafe {
                mt.Enter();
            }
        }
        let _mt_guard = MtLeaveGuard(self.mt.as_ref());
        f(&self.device, &self.context)
    }
}

// One multithread-protected GPU device for concurrent native wallpaper players.
// Weak ownership releases driver resources when the last player or shared decoder
// closes.
fn shared_video_device() -> Result<Arc<SharedVideoDevice>, String> {
    static DEVICE: Mutex<std::sync::Weak<SharedVideoDevice>> =
        Mutex::new(std::sync::Weak::new());
    let mut cached = DEVICE.lock().map_err(|_| "GPU device cache poisoned".to_string())?;
    if let Some(device) = cached.upgrade() {
        if unsafe { device.device.GetDeviceRemovedReason() }.is_ok() {
            return Ok(device);
        }
    }
    let (device, context, level) = create_d3d11_video_device()?;
    let mt: Option<ID3D11Multithread> = device.cast().ok().or_else(|| context.cast().ok());
    if let Some(ref m) = mt {
        unsafe {
            let _ = m.SetMultithreadProtected(true);
        }
    }
    let shared = Arc::new(SharedVideoDevice {
        device,
        context,
        level,
        mt,
        ctx_lock: Mutex::new(()),
    });
    *cached = Arc::downgrade(&shared);
    Ok(shared)
}

struct MfMediaEngineSetup {
    _shared_device: Option<Arc<SharedVideoDevice>>,
    d3d_dev: ID3D11Device,
    #[cfg_attr(not(test), allow(dead_code))]
    d3d_ctx: ID3D11DeviceContext,
    feat_lvl: D3D_FEATURE_LEVEL,
    _dxgi_mgr: IMFDXGIDeviceManager,
    engine: IMFMediaEngine,
    byte_stream: Option<IMFByteStream>,
    notify_state: Arc<AtomicU32>,
    notify_err: Arc<AtomicU32>,
    #[cfg_attr(not(test), allow(dead_code))]
    ended_count: Arc<AtomicU32>,
    _notify_iface: IMFMediaEngineNotify,
}

impl Drop for MfMediaEngineSetup {
    fn drop(&mut self) {
        unsafe {
            let _ = self.engine.Pause();
            let _ = self.engine.Shutdown();
            if let Some(ref bs) = self.byte_stream {
                let _ = bs.Close();
            }
        }
    }
}

#[allow(dead_code)]
fn setup_mf_media_engine(
    path_str: &str,
    stop_flag: Option<&AtomicBool>,
) -> Result<MfMediaEngineSetup, String> {
    let shared_device = shared_video_device()?;
    setup_mf_media_engine_with_device(shared_device, true, path_str, stop_flag)
}

fn setup_mf_media_engine_with_device(
    shared_device: Arc<SharedVideoDevice>,
    retain_device_arc: bool,
    path_str: &str,
    stop_flag: Option<&AtomicBool>,
) -> Result<MfMediaEngineSetup, String> {
    let d3d_dev = shared_device.device.clone();
    let d3d_ctx = shared_device.context.clone();
    let feat_lvl = shared_device.level;

    let mut reset_token: u32 = 0;
    let mut dxgi_mgr_opt: Option<IMFDXGIDeviceManager> = None;
    unsafe { MFCreateDXGIDeviceManager(&mut reset_token, &mut dxgi_mgr_opt) }
        .map_err(|e| format!("MFCreateDXGIDeviceManager failed: {}", e))?;
    let dxgi_mgr = dxgi_mgr_opt.ok_or_else(|| "IMFDXGIDeviceManager is null".to_string())?;
    unsafe { dxgi_mgr.ResetDevice(&d3d_dev, reset_token) }
        .map_err(|e| format!("IMFDXGIDeviceManager::ResetDevice failed: {}", e))?;

    let mut attrs_opt: Option<IMFAttributes> = None;
    unsafe { MFCreateAttributes(&mut attrs_opt, 4) }
        .map_err(|e| format!("MFCreateAttributes failed: {}", e))?;
    let attrs = attrs_opt.ok_or_else(|| "IMFAttributes is null".to_string())?;

    let notify_state = Arc::new(AtomicU32::new(MF_STATE_PENDING));
    let notify_err = Arc::new(AtomicU32::new(0));
    let ended_count = Arc::new(AtomicU32::new(0));
    let notify_impl = WallpaperMfNotify {
        state: Arc::clone(&notify_state),
        error_code: Arc::clone(&notify_err),
        ended_count: Arc::clone(&ended_count),
    };
    let notify_iface: IMFMediaEngineNotify = notify_impl.into();

    unsafe {
        attrs
            .SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &dxgi_mgr)
            .map_err(|e| format!("SetUnknown(DXGI_MANAGER) failed: {}", e))?;
        attrs
            .SetUINT32(
                &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
            )
            .map_err(|e| format!("SetUINT32(VIDEO_OUTPUT_FORMAT) failed: {}", e))?;
        attrs
            .SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify_iface)
            .map_err(|e| format!("SetUnknown(CALLBACK) failed: {}", e))?;
    }

    let engine_factory: IMFMediaEngineClassFactory =
        unsafe { CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER) }
            .map_err(|e| format!("CoCreateInstance(MFMediaEngineClassFactory) failed: {}", e))?;
    let engine: IMFMediaEngine = unsafe { engine_factory.CreateInstance(0, &attrs) }
        .map_err(|e| format!("IMFMediaEngineClassFactory::CreateInstance failed: {}", e))?;

    let byte_stream: Option<IMFByteStream> = None;
    let mf_source = path_to_mf_source_url(path_str);
    unsafe {
        engine
            .SetMuted(true)
            .map_err(|e| format!("SetMuted failed: {}", e))?;
        engine
            .SetLoop(true)
            .map_err(|e| format!("SetLoop failed: {}", e))?;
        let _ = engine.SetDefaultPlaybackRate(1.0);
        let _ = engine.SetPlaybackRate(1.0);
        let b_src = BSTR::from(mf_source.as_str());
        engine
            .SetSource(&b_src)
            .map_err(|e| format!("SetSource failed: {}", e))?;
        engine
            .Load()
            .map_err(|e| format!("IMFMediaEngine::Load failed: {}", e))?;
    }

    let load_deadline = Instant::now() + Duration::from_millis(4500);
    loop {
        if stop_flag.is_some_and(|f| f.load(Ordering::Acquire)) {
            unsafe {
                let _ = engine.Shutdown();
                if let Some(ref bs) = byte_stream {
                    let _ = bs.Close();
                }
            }
            return Err("Đã dừng phát video nền".to_string());
        }
        pump_win32_messages();
        let st = notify_state.load(Ordering::Acquire);
        if st == MF_STATE_CANPLAY {
            break;
        }
        if st == MF_STATE_ERROR {
            let code = notify_err.load(Ordering::Acquire);
            unsafe {
                let _ = engine.Shutdown();
                if let Some(ref bs) = byte_stream {
                    let _ = bs.Close();
                }
            }
            return Err(format!("Media Foundation decoder error (code {})", code));
        }
        if Instant::now() >= load_deadline {
            unsafe {
                let _ = engine.Shutdown();
                if let Some(ref bs) = byte_stream {
                    let _ = bs.Close();
                }
            }
            return Err("Media Foundation load timeout (4.5s)".to_string());
        }
        std::thread::sleep(Duration::from_millis(6));
    }

    if !unsafe { engine.HasVideo().as_bool() } {
        unsafe {
            let _ = engine.Shutdown();
            if let Some(ref bs) = byte_stream {
                let _ = bs.Close();
            }
        }
        return Err("Tệp đã chọn không chứa luồng hình ảnh video hợp lệ".to_string());
    }

    Ok(MfMediaEngineSetup {
        _shared_device: if retain_device_arc {
            Some(shared_device)
        } else {
            None
        },
        d3d_dev,
        d3d_ctx,
        feat_lvl,
        _dxgi_mgr: dxgi_mgr,
        engine,
        byte_stream,
        notify_state,
        notify_err,
        ended_count,
        _notify_iface: notify_iface,
    })
}

static SHARED_DECODERS: Mutex<Option<HashMap<String, std::sync::Weak<SharedVideoDecoder>>>> =
    Mutex::new(None);
static SHARED_DECODER_INIT_LOCK: Mutex<()> = Mutex::new(());

#[allow(dead_code)]
pub fn active_shared_decoder_count() -> usize {
    if let Ok(guard) = SHARED_DECODERS.lock() {
        guard
            .as_ref()
            .map(|map| map.values().filter(|w| w.strong_count() > 0).count())
            .unwrap_or(0)
    } else {
        0
    }
}

fn shared_decoder_key(path_str: &str) -> Result<String, String> {
    let p = Path::new(path_str);
    let meta = std::fs::metadata(p)
        .map_err(|e| format!("Không thể đọc thông tin tệp video {}: {}", path_str, e))?;
    let file_len = meta.len();
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let clean_lower = clean_windows_path_string(p).to_lowercase();
    Ok(format!("{}|{}|{}", clean_lower, file_len, mtime_ms))
}

struct SharedDecoderState {
    published_idx: usize,
    frame_seq: u64,
    #[allow(dead_code)]
    last_pts: Option<i64>,
    loop_count: u64,
    active_consumers: usize,
    first_frame_ready: bool,
    duration_secs: f64,
    fatal_error: Option<String>,
    stop: bool,
    #[cfg_attr(not(test), allow(dead_code))]
    frames_decoded: u64,
    #[allow(dead_code)]
    avg_decode_interval_ms: f64,
    #[allow(dead_code)]
    max_decode_interval_ms: f64,
}

struct SharedDecoderCore {
    #[allow(dead_code)]
    key: String,
    shared_device: Arc<SharedVideoDevice>,
    native_size: (u32, u32),
    textures: [ID3D11Texture2D; 2],
    slot_locks: [RwLock<()>; 2],
    state: Mutex<SharedDecoderState>,
    cv: Condvar,
}

struct SharedVideoDecoder {
    core: Arc<SharedDecoderCore>,
    decoder_thread: Mutex<Option<JoinHandle<()>>>,
}

impl std::ops::Deref for SharedVideoDecoder {
    type Target = SharedDecoderCore;

    fn deref(&self) -> &Self::Target {
        &self.core
    }
}

impl Drop for SharedVideoDecoder {
    fn drop(&mut self) {
        {
            let mut st = self.core.state.lock().unwrap_or_else(|e| e.into_inner());
            st.stop = true;
        }
        self.core.cv.notify_all();
        if let Ok(mut reg) = SHARED_DECODERS.lock() {
            if let Some(ref mut map) = *reg {
                map.retain(|_, weak| weak.strong_count() > 0);
            }
        }
        if let Ok(mut jh_guard) = self.decoder_thread.lock() {
            if let Some(jh) = jh_guard.take() {
                let _ = jh.join();
            }
        }
    }
}

impl SharedVideoDecoder {
    fn shared_device(&self) -> &Arc<SharedVideoDevice> {
        &self.core.shared_device
    }

    fn acquire(
        path_str: &str,
        stop_flag: Option<&AtomicBool>,
    ) -> Result<Arc<SharedVideoDecoder>, String> {
        let key = shared_decoder_key(path_str)?;
        let _init_guard = SHARED_DECODER_INIT_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        // Upgrade under the registry lock, but inspect and drop the strong
        // reference after releasing it. The last Arc's Drop re-locks this registry.
        let existing = {
            let mut reg = SHARED_DECODERS.lock().unwrap_or_else(|e| e.into_inner());
            reg.as_mut().and_then(|map| {
                map.retain(|_, weak| weak.strong_count() > 0);
                map.get(&key).and_then(|weak| weak.upgrade())
            })
        };
        if let Some(existing) = existing {
            let dev_ok =
                unsafe { existing.core.shared_device.device.GetDeviceRemovedReason() }.is_ok();
            let dec_ok = existing.core.state.lock()
                .map(|s| s.fatal_error.is_none() && !s.stop)
                .unwrap_or(false);
            if dev_ok && dec_ok {
                return Ok(existing);
            }
            if let Ok(mut reg) = SHARED_DECODERS.lock() {
                if let Some(map) = reg.as_mut() {
                    map.remove(&key);
                }
            }
        }

        if stop_flag.is_some_and(|f| f.load(Ordering::Acquire)) {
            return Err("Đã dừng phát video nền".to_string());
        }

        let decoder = Self::spawn_new(key.clone(), path_str, stop_flag)?;
        if let Ok(mut reg) = SHARED_DECODERS.lock() {
            let map = reg.get_or_insert_with(HashMap::new);
            map.retain(|_, weak| weak.strong_count() > 0);
            map.insert(key, Arc::downgrade(&decoder));
        }
        Ok(decoder)
    }

    fn spawn_new(
        key: String,
        path_str: &str,
        stop_flag: Option<&AtomicBool>,
    ) -> Result<Arc<SharedVideoDecoder>, String> {
        let shared_device = shared_video_device()?;
        let dev_for_thread = Arc::clone(&shared_device);
        let path_for_thread = path_str.to_string();
        let init_abort = Arc::new(AtomicBool::new(false));
        let abort_for_thread = Arc::clone(&init_abort);

        let (init_tx, init_rx) =
            mpsc::sync_channel::<Result<(u32, u32, [ID3D11Texture2D; 2]), String>>(1);
        let (core_tx, core_rx) = mpsc::sync_channel::<Arc<SharedDecoderCore>>(1);

        let join = std::thread::Builder::new()
            .name("island-video-decoder".to_string())
            .spawn(move || {
                let init_res: Result<(u32, u32, [ID3D11Texture2D; 2], ComGuard, MfGuard, MfMediaEngineSetup), String> = (|| {
                    let com = ComGuard::init_multithreaded()?;
                    unsafe { MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET) }
                        .map_err(|e| format!("MFStartup failed: {}", e))?;
                    let mf = MfGuard { active: true };

                    let setup = setup_mf_media_engine_with_device(
                        Arc::clone(&dev_for_thread),
                        false,
                        &path_for_thread,
                        Some(&abort_for_thread),
                    )?;

                    let mut vid_w = 0u32;
                    let mut vid_h = 0u32;
                    let _ = unsafe { setup.engine.GetNativeVideoSize(Some(&mut vid_w), Some(&mut vid_h)) };
                    if vid_w == 0 || vid_h == 0 {
                        unsafe {
                            let _ = setup.engine.Play();
                        }
                        let size_deadline = Instant::now() + Duration::from_millis(400);
                        while (vid_w == 0 || vid_h == 0) && Instant::now() < size_deadline {
                            if abort_for_thread.load(Ordering::Acquire) {
                                return Err("Đã dừng phát video nền".to_string());
                            }
                            let _ = unsafe {
                                setup.engine.GetNativeVideoSize(Some(&mut vid_w), Some(&mut vid_h))
                            };
                            if vid_w > 0 && vid_h > 0 {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        unsafe {
                            let _ = setup.engine.Pause();
                        }
                    }
                    let tex_w = if vid_w > 0 { vid_w } else { 1920 };
                    let tex_h = if vid_h > 0 { vid_h } else { 1080 };

                    let tex_desc = D3D11_TEXTURE2D_DESC {
                        Width: tex_w,
                        Height: tex_h,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0)
                            as u32,
                        CPUAccessFlags: 0,
                        MiscFlags: 0,
                    };
                    let make_slot = || -> Result<ID3D11Texture2D, String> {
                        let mut tex_opt: Option<ID3D11Texture2D> = None;
                        unsafe {
                            dev_for_thread
                                .device
                                .CreateTexture2D(&tex_desc, None, Some(&mut tex_opt))
                        }
                        .map_err(|e| format!("CreateTexture2D(shared slot) failed: {}", e))?;
                        tex_opt.ok_or_else(|| "Shared slot ID3D11Texture2D is null".to_string())
                    };
                    let tex0 = make_slot()?;
                    let tex1 = make_slot()?;
                    Ok((tex_w, tex_h, [tex0, tex1], com, mf, setup))
                })();

                match init_res {
                    Ok((tex_w, tex_h, textures, _com, _mf, setup)) => {
                        if init_tx.send(Ok((tex_w, tex_h, textures))).is_err() {
                            drop(setup);
                            return;
                        }
                        let Ok(core) = core_rx.recv() else {
                            drop(setup);
                            return;
                        };
                        run_shared_decoder_loop(&core, setup);
                    }
                    Err(err) => {
                        let _ = init_tx.send(Err(err));
                    }
                }
            })
            .map_err(|e| format!("Không thể khởi tạo luồng giải mã video dùng chung: {}", e))?;

        let (tex_w, tex_h, textures) = loop {
            match init_rx.recv_timeout(Duration::from_millis(25)) {
                Ok(Ok(vals)) => break vals,
                Ok(Err(err)) => {
                    let _ = join.join();
                    return Err(err);
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    let _ = join.join();
                    return Err("Luồng giải mã video dừng bất ngờ khi khởi tạo".to_string());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if stop_flag.is_some_and(|f| f.load(Ordering::Acquire)) {
                        init_abort.store(true, Ordering::Release);
                        let _ = join.join();
                        return Err("Đã dừng phát video nền".to_string());
                    }
                }
            }
        };

        let core = Arc::new(SharedDecoderCore {
            key,
            shared_device,
            native_size: (tex_w, tex_h),
            textures,
            slot_locks: [RwLock::new(()), RwLock::new(())],
            state: Mutex::new(SharedDecoderState {
                published_idx: 0,
                frame_seq: 0,
                last_pts: None,
                loop_count: 0,
                active_consumers: 0,
                first_frame_ready: false,
                duration_secs: 0.0,
                fatal_error: None,
                stop: false,
                frames_decoded: 0,
                avg_decode_interval_ms: 0.0,
                max_decode_interval_ms: 0.0,
            }),
            cv: Condvar::new(),
        });

        if core_tx.send(Arc::clone(&core)).is_err() {
            {
                let mut st = core.state.lock().unwrap_or_else(|e| e.into_inner());
                st.stop = true;
            }
            core.cv.notify_all();
            let _ = join.join();
            return Err("Không thể kết nối luồng giải mã video dùng chung".to_string());
        }

        Ok(Arc::new(SharedVideoDecoder {
            core,
            decoder_thread: Mutex::new(Some(join)),
        }))
    }
}

fn run_shared_decoder_loop(core: &Arc<SharedDecoderCore>, setup: MfMediaEngineSetup) {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
    core.state.lock().unwrap_or_else(|e| e.into_inner()).duration_secs = unsafe { setup.engine.GetDuration() };
    let mut timer_guard = HighResTimerGuard::new(false);
    let mut is_playing = false;
    let mut last_pts: Option<i64> = None;
    let mut last_decode_at: Option<Instant> = None;
    let mut interval_sum_ms: f64 = 0.0;
    let mut interval_count: u64 = 0;
    let mut max_interval_ms: f64 = 0.0;
    let mut published_idx: usize = 0;
    let mut loop_count: u64 = 0;
    let mut frames_decoded: u64 = 0;
    let mut consecutive_transfer_errors: u32 = 0;
    let (tex_w, tex_h) = core.native_size;
    let native_dst = RECT {
        left: 0,
        top: 0,
        right: tex_w as i32,
        bottom: tex_h as i32,
    };

    loop {
        {
            let st = core.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.stop {
                break;
            }
            if st.active_consumers == 0 && st.first_frame_ready {
                drop(st);
                if is_playing {
                    unsafe {
                        let _ = setup.engine.Pause();
                    }
                    is_playing = false;
                    last_decode_at = None;
                }
                timer_guard.set_active(false);

                let st = core.state.lock().unwrap_or_else(|e| e.into_inner());
                let waited = core
                    .cv
                    .wait_while(st, |s| s.active_consumers == 0 && s.first_frame_ready && !s.stop)
                    .unwrap_or_else(|e| e.into_inner());
                if waited.stop {
                    break;
                }
                continue;
            }
        }

        timer_guard.set_active(true);
        if !is_playing {
            if let Err(e) = unsafe { setup.engine.Play() } {
                let mut st = core.state.lock().unwrap_or_else(|e| e.into_inner());
                st.fatal_error = Some(format!("Không thể phát video: {}", e));
                core.cv.notify_all();
                break;
            }
            is_playing = true;
            last_decode_at = None;
        }

        if setup.notify_state.load(Ordering::Acquire) == MF_STATE_ERROR {
            let code = setup.notify_err.load(Ordering::Acquire);
            let mut st = core.state.lock().unwrap_or_else(|e| e.into_inner());
            st.fatal_error = Some(format!("Media Foundation playback error (code {})", code));
            core.cv.notify_all();
            break;
        }

        let mut decoded_frame = false;
        let has_video = unsafe { setup.engine.HasVideo().as_bool() };
        if has_video {
            if let Ok(pts) = unsafe { setup.engine.OnVideoStreamTick() } {
                if pts >= 0 && last_pts != Some(pts) {
                    let wrapped = last_pts
                        .map(|prev| prev > 1_000_000 && pts + 1_000_000 < prev)
                        .unwrap_or(false);
                    last_pts = Some(pts);
                    if wrapped {
                        loop_count = loop_count.saturating_add(1);
                    }
                    let write_idx = 1 - published_idx;
                    let transfer_res: Result<(), String> = {
                        let _slot_w = core.slot_locks[write_idx]
                            .write()
                            .unwrap_or_else(|e| e.into_inner());
                        core.shared_device.with_context(|_, ctx| {
                            unsafe {
                                setup
                                    .engine
                                    .TransferVideoFrame(
                                        &core.textures[write_idx],
                                        None,
                                        &native_dst,
                                        None,
                                    )
                                    .map_err(|e| format!("TransferVideoFrame failed: {}", e))?;
                                ctx.Flush();
                            }
                            Ok(())
                        })
                    };
                    if let Err(err) = transfer_res {
                        consecutive_transfer_errors = consecutive_transfer_errors.saturating_add(1);
                        let device_removed =
                            unsafe { core.shared_device.device.GetDeviceRemovedReason() }.is_err();
                        if should_abort_transfer_loop(device_removed, consecutive_transfer_errors) {
                            {
                                let mut st = core.state.lock().unwrap_or_else(|e| e.into_inner());
                                st.fatal_error = Some(err);
                            }
                            core.cv.notify_all();
                            if let Ok(mut reg) = SHARED_DECODERS.lock() {
                                if let Some(map) = reg.as_mut() {
                                    map.remove(&core.key);
                                }
                            }
                            break;
                        }
                    } else {
                        consecutive_transfer_errors = 0;
                        let now = Instant::now();
                        if let Some(prev_t) = last_decode_at {
                            let dt = (now - prev_t).as_secs_f64() * 1000.0;
                            interval_sum_ms += dt;
                            interval_count = interval_count.saturating_add(1);
                            if dt > max_interval_ms {
                                max_interval_ms = dt;
                            }
                        }
                        last_decode_at = Some(now);
                        frames_decoded = frames_decoded.saturating_add(1);
                        published_idx = write_idx;
                        let mut st = core.state.lock().unwrap_or_else(|e| e.into_inner());
                        st.published_idx = published_idx;
                        st.frame_seq = st.frame_seq.saturating_add(1);
                        st.last_pts = Some(pts);
                        st.loop_count = loop_count;
                        st.first_frame_ready = true;
                        st.frames_decoded = frames_decoded;
                        st.avg_decode_interval_ms = if interval_count > 0 {
                            interval_sum_ms / (interval_count as f64)
                        } else {
                            0.0
                        };
                        st.max_decode_interval_ms = max_interval_ms;
                        core.cv.notify_all();
                        decoded_frame = true;
                    }
                }
            }
        }

        if !decoded_frame {
            let avg_ms = if interval_count > 0 {
                interval_sum_ms / (interval_count as f64)
            } else {
                0.0
            };
            let since_ms = last_decode_at
                .map(|t| t.elapsed().as_secs_f64() * 1000.0)
                .unwrap_or(0.0);
            let sleep_ms = compute_video_poll_sleep_ms(
                avg_ms,
                since_ms,
                HIGH_SYSTEM_LOAD.load(Ordering::Relaxed),
            );
            std::thread::sleep(Duration::from_millis(sleep_ms));
        }
    }

    if is_playing {
        unsafe {
            let _ = setup.engine.Pause();
        }
    }
    drop(setup);
}

struct ConsumerLease<'a> {
    decoder: &'a SharedVideoDecoder,
    active_registered: bool,
}

impl<'a> ConsumerLease<'a> {
    fn new(decoder: &'a SharedVideoDecoder) -> Self {
        Self {
            decoder,
            active_registered: false,
        }
    }

    fn set_active(&mut self, want: bool) {
        if self.active_registered == want {
            return;
        }
        let mut st = self
            .decoder
            .core
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if want {
            st.active_consumers = st.active_consumers.saturating_add(1);
        } else {
            st.active_consumers = st.active_consumers.saturating_sub(1);
        }
        self.decoder.core.cv.notify_all();
        self.active_registered = want;
    }
}

impl<'a> Drop for ConsumerLease<'a> {
    fn drop(&mut self) {
        self.set_active(false);
    }
}

struct VideoProcessorBlitState {
    video_device: ID3D11VideoDevice,
    video_context: ID3D11VideoContext,
    vp_enum: ID3D11VideoProcessorEnumerator,
    vp: ID3D11VideoProcessor,
    input_views: [ID3D11VideoProcessorInputView; 2],
    output_views: Vec<(ID3D11Texture2D, ID3D11VideoProcessorOutputView)>,
}

struct MonitorBlitter {
    native_size: (u32, u32),
    fit_mode: WallpaperFitMode,
    vp_state: Option<VideoProcessorBlitState>,
    seam_vp: Option<VideoProcessorBlitState>,
    seam_cache: Option<(ID3D11Texture2D, ID3D11VideoProcessorInputView)>,
    seam_cache_ready: bool,
    seam_started: Option<Instant>,
    last_loop_count: u64,
}

fn loop_seam_alpha(elapsed: Duration) -> f32 {
    (0.25 + 0.75 * elapsed.as_secs_f32() / 0.160).min(1.0)
}

fn capture_loop_tail(pts: Option<i64>, duration_secs: f64) -> bool {
    duration_secs.is_finite() && duration_secs > 0.400
        && pts.is_some_and(|p| p >= 0 && (p as f64 / 10_000_000.0) >= duration_secs - 0.400)
}

impl MonitorBlitter {
    fn reset_after_pause(&mut self, loop_count: u64) {
        self.seam_cache_ready = false;
        self.seam_started = None;
        self.last_loop_count = loop_count;
    }
    fn is_fast_copy(
        native_size: (u32, u32),
        out_size: (u32, u32),
        fit_mode: WallpaperFitMode,
    ) -> bool {
        if native_size != out_size || native_size.0 == 0 || native_size.1 == 0 {
            return false;
        }
        let (src_opt, dst_rect) = compute_video_fit_rects(
            native_size.0,
            native_size.1,
            out_size.0,
            out_size.1,
            fit_mode,
        );
        let full_dst = RECT {
            left: 0,
            top: 0,
            right: out_size.0 as i32,
            bottom: out_size.1 as i32,
        };
        src_opt.is_none() && dst_rect == full_dst
    }

    fn build_vp_state(
        shared_device: &SharedVideoDevice,
        textures: &[ID3D11Texture2D; 2],
        native_size: (u32, u32),
        out_size: (u32, u32),
        fit_mode: WallpaperFitMode,
    ) -> Result<VideoProcessorBlitState, String> {
        let (native_w, native_h) = (native_size.0.max(1), native_size.1.max(1));
        let (out_w, out_h) = (out_size.0.max(1), out_size.1.max(1));

        let video_device: ID3D11VideoDevice = shared_device
            .device
            .cast()
            .map_err(|e| format!("ID3D11VideoDevice QI failed: {}", e))?;
        let video_context: ID3D11VideoContext = shared_device
            .context
            .cast()
            .map_err(|e| format!("ID3D11VideoContext QI failed: {}", e))?;

        let content_desc = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputFrameRate: DXGI_RATIONAL {
                Numerator: 30,
                Denominator: 1,
            },
            InputWidth: native_w,
            InputHeight: native_h,
            OutputFrameRate: DXGI_RATIONAL {
                Numerator: 60,
                Denominator: 1,
            },
            OutputWidth: out_w,
            OutputHeight: out_h,
            Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
        };

        let vp_enum = unsafe { video_device.CreateVideoProcessorEnumerator(&content_desc) }
            .map_err(|e| format!("CreateVideoProcessorEnumerator failed: {}", e))?;

        let fmt_flags = unsafe { vp_enum.CheckVideoProcessorFormat(DXGI_FORMAT_B8G8R8A8_UNORM) }
            .map_err(|e| format!("CheckVideoProcessorFormat failed: {}", e))?;
        let required_flags = (D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_INPUT.0
            | D3D11_VIDEO_PROCESSOR_FORMAT_SUPPORT_OUTPUT.0) as u32;
        if (fmt_flags & required_flags) != required_flags {
            return Err(format!(
                "DXGI_FORMAT_B8G8R8A8_UNORM VideoProcessor support missing (flags=0x{:X})",
                fmt_flags
            ));
        }

        let vp = unsafe { video_device.CreateVideoProcessor(&vp_enum, 0) }
            .map_err(|e| format!("CreateVideoProcessor failed: {}", e))?;

        let piv_desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
            FourCC: 0,
            ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 {
                Texture2D: D3D11_TEX2D_VPIV {
                    MipSlice: 0,
                    ArraySlice: 0,
                },
            },
        };
        let make_iv = |tex: &ID3D11Texture2D| -> Result<ID3D11VideoProcessorInputView, String> {
            let mut iv: Option<ID3D11VideoProcessorInputView> = None;
            let res: &ID3D11Resource = tex;
            unsafe {
                video_device.CreateVideoProcessorInputView(res, &vp_enum, &piv_desc, Some(&mut iv))
            }
            .map_err(|e| format!("CreateVideoProcessorInputView failed: {}", e))?;
            iv.ok_or_else(|| "ID3D11VideoProcessorInputView is null".to_string())
        };
        let iv0 = make_iv(&textures[0])?;
        let iv1 = make_iv(&textures[1])?;

        let (src_opt, dst_rect) =
            compute_video_fit_rects(native_w, native_h, out_w, out_h, fit_mode);
        let src_pixel_rect = src_opt.map(|norm| {
            let left = ((norm.left as f64) * (native_w as f64))
                .round()
                .clamp(0.0, (native_w.saturating_sub(1)) as f64) as i32;
            let top = ((norm.top as f64) * (native_h as f64))
                .round()
                .clamp(0.0, (native_h.saturating_sub(1)) as f64) as i32;
            let right = ((norm.right as f64) * (native_w as f64))
                .round()
                .clamp((left + 1) as f64, native_w as f64) as i32;
            let bottom = ((norm.bottom as f64) * (native_h as f64))
                .round()
                .clamp((top + 1) as f64, native_h as f64) as i32;
            RECT {
                left,
                top,
                right,
                bottom,
            }
        });

        shared_device.with_context(|_, _| unsafe {
            if let Some(ref src_r) = src_pixel_rect {
                video_context.VideoProcessorSetStreamSourceRect(
                    &vp,
                    0,
                    true,
                    Some(src_r as *const RECT),
                );
            } else {
                video_context.VideoProcessorSetStreamSourceRect(&vp, 0, false, None);
            }
            video_context.VideoProcessorSetStreamDestRect(
                &vp,
                0,
                true,
                Some(&dst_rect as *const RECT),
            );
            let bg_black = D3D11_VIDEO_COLOR {
                Anonymous: D3D11_VIDEO_COLOR_0 {
                    RGBA: D3D11_VIDEO_COLOR_RGBA {
                        R: 0.0,
                        G: 0.0,
                        B: 0.0,
                        A: 1.0,
                    },
                },
            };
            video_context.VideoProcessorSetOutputBackgroundColor(&vp, false, &bg_black);
        });

        Ok(VideoProcessorBlitState {
            video_device,
            video_context,
            vp_enum,
            vp,
            input_views: [iv0, iv1],
            output_views: Vec::with_capacity(2),
        })
    }

    fn new(
        shared_device: &SharedVideoDevice,
        native_size: (u32, u32),
        out_size: (u32, u32),
        fit_mode: WallpaperFitMode,
        textures: &[ID3D11Texture2D; 2],
    ) -> Result<Self, String> {
        let vp_state = if Self::is_fast_copy(native_size, out_size, fit_mode) {
            None
        } else {
            Some(Self::build_vp_state(
                shared_device,
                textures,
                native_size,
                out_size,
                fit_mode,
            )?)
        };
        // Optional: unsupported drivers retain the native copy/scaling path.
        let seam_vp = Self::build_vp_state(shared_device, textures, native_size, out_size, fit_mode).ok();
        let seam_cache = seam_vp.as_ref().and_then(|vp| unsafe {
            let mut caps = windows::Win32::Graphics::Direct3D11::D3D11_VIDEO_PROCESSOR_CAPS::default();
            vp.vp_enum.GetVideoProcessorCaps(&mut caps).ok()?;
            if caps.MaxInputStreams < 2 || caps.MaxStreamStates < 2
                || caps.FeatureCaps & windows::Win32::Graphics::Direct3D11::D3D11_VIDEO_PROCESSOR_FEATURE_CAPS_ALPHA_STREAM.0 as u32 == 0 {
                return None;
            }
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            textures[0].GetDesc(&mut desc);
            let mut tex = None;
            shared_device.device.CreateTexture2D(&desc, None, Some(&mut tex)).ok()?;
            let tex = tex?;
            let desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                FourCC: 0, ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: 0 },
                },
            };
            let mut view = None;
            vp.video_device.CreateVideoProcessorInputView(&tex, &vp.vp_enum, &desc, Some(&mut view)).ok()?;
            Some((tex, view?))
        });
        Ok(Self {
            native_size, fit_mode, vp_state,
            seam_vp: if seam_cache.is_some() { seam_vp } else { None },
            seam_cache, seam_cache_ready: false, seam_started: None, last_loop_count: 0,
        })
    }

    fn mode_label(&self) -> &'static str {
        if self.vp_state.is_some() {
            "vp"
        } else {
            "copy"
        }
    }

    fn clear_output_views(&mut self) {
        if let Some(ref mut vp_state) = self.vp_state { vp_state.output_views.clear(); }
        if let Some(ref mut vp_state) = self.seam_vp { vp_state.output_views.clear(); }
    }

    fn reconfigure(
        &mut self,
        shared_device: &SharedVideoDevice,
        textures: &[ID3D11Texture2D; 2],
        out_size: (u32, u32),
    ) -> Result<(), String> {
        *self = Self::new(shared_device, self.native_size, out_size, self.fit_mode, textures)?;
        Ok(())
    }

    fn blit_locked(
        &mut self,
        ctx: &ID3D11DeviceContext,
        src_tex: &ID3D11Texture2D,
        read_idx: usize,
        dst_tex: &ID3D11Texture2D,
        loop_count: u64,
        capture_tail: bool,
    ) -> Result<(), String> {
        if loop_count > self.last_loop_count && self.seam_cache_ready {
            self.seam_started = Some(Instant::now());
        }
        self.last_loop_count = loop_count;
        let alpha = self.seam_started.map(|t| loop_seam_alpha(t.elapsed())).unwrap_or(1.0);
        if alpha >= 1.0 { self.seam_started = None; }
        let blending = alpha < 1.0 && self.seam_vp.is_some();
        let vp_state = if blending { &mut self.seam_vp } else { &mut self.vp_state };
        if let Some(vp_state) = vp_state {
            let output_view = if let Some((_, ov)) = vp_state
                .output_views
                .iter()
                .find(|(t, _)| t.as_raw() == dst_tex.as_raw())
            {
                ov.clone()
            } else {
                let pov_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                    ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                    Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 {
                        Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 },
                    },
                };
                let mut ov_opt: Option<ID3D11VideoProcessorOutputView> = None;
                let dst_res: &ID3D11Resource = dst_tex;
                let creation = unsafe {
                    vp_state.video_device.CreateVideoProcessorOutputView(
                        dst_res,
                        &vp_state.vp_enum,
                        &pov_desc,
                        Some(&mut ov_opt),
                    )
                };
                if creation.is_err() && blending {
                    self.seam_vp = None;
                    self.seam_cache = None;
                    self.seam_started = None;
                    return self.blit_locked(ctx, src_tex, read_idx, dst_tex, loop_count, false);
                }
                creation.map_err(|e| format!("CreateVideoProcessorOutputView failed: {}", e))?;
                let ov =
                    ov_opt.ok_or_else(|| "ID3D11VideoProcessorOutputView is null".to_string())?;
                if vp_state.output_views.len() >= 4 {
                    vp_state.output_views.clear();
                }
                vp_state.output_views.push((dst_tex.clone(), ov.clone()));
                ov
            };

            let mut streams = [D3D11_VIDEO_PROCESSOR_STREAM {
                Enable: BOOL(1),
                OutputIndex: 0,
                InputFrameOrField: 0,
                PastFrames: 0,
                FutureFrames: 0,
                ppPastSurfaces: std::ptr::null_mut(),
                pInputSurface: std::mem::ManuallyDrop::new(Some(
                    vp_state.input_views[read_idx].clone(),
                )),
                ppFutureSurfaces: std::ptr::null_mut(),
                ppPastSurfacesRight: std::ptr::null_mut(),
                pInputSurfaceRight: std::mem::ManuallyDrop::new(None),
                ppFutureSurfacesRight: std::ptr::null_mut(),
            }, D3D11_VIDEO_PROCESSOR_STREAM::default()];
            if blending {
                // Stream 0 is the frozen tail; stream 1 fades in live video.
                streams.swap(0, 1);
                let cached = self.seam_cache.as_ref().unwrap().1.clone();
                streams[0].Enable = BOOL(1);
                streams[0].pInputSurface = std::mem::ManuallyDrop::new(Some(cached));
                unsafe {
                    let mut enabled = BOOL(0);
                    let mut rect = RECT::default();
                    vp_state.video_context.VideoProcessorGetStreamSourceRect(&vp_state.vp, 0, &mut enabled, &mut rect);
                    vp_state.video_context.VideoProcessorSetStreamSourceRect(&vp_state.vp, 1, enabled.as_bool(), Some(&rect));
                    vp_state.video_context.VideoProcessorGetStreamDestRect(&vp_state.vp, 0, &mut enabled, &mut rect);
                    vp_state.video_context.VideoProcessorSetStreamDestRect(&vp_state.vp, 1, enabled.as_bool(), Some(&rect));
                    vp_state.video_context.VideoProcessorSetStreamAlpha(&vp_state.vp, 0, false, 1.0);
                    vp_state.video_context.VideoProcessorSetStreamAlpha(&vp_state.vp, 1, true, alpha);
                }
            }
            let blit_res = unsafe {
                vp_state
                    .video_context
                    .VideoProcessorBlt(&vp_state.vp, &output_view, 0, &streams[..if blending { 2 } else { 1 }])
            };
            unsafe {
                for stream in &mut streams { std::mem::ManuallyDrop::drop(&mut stream.pInputSurface); }
            }
            if let Err(err) = blit_res {
                if blending {
                    // Disable only the optional effect; retry the original native path.
                    self.seam_vp = None;
                    self.seam_cache = None;
                    self.seam_started = None;
                    return self.blit_locked(ctx, src_tex, read_idx, dst_tex, loop_count, false);
                }
                return Err(format!("VideoProcessorBlt failed: {}", err));
            }
        } else {
            let dst_res: &ID3D11Resource = dst_tex;
            let src_res: &ID3D11Resource = src_tex;
            unsafe {
                ctx.CopyResource(dst_res, src_res);
            }
        }
        // A few GPU copies at the tail, rather than throughout every clip.
        if !blending && capture_tail {
            if let Some((ref cache, _)) = self.seam_cache {
                unsafe { ctx.CopyResource(cache, src_tex); }
                self.seam_cache_ready = true;
            }
        }
        Ok(())
    }
}

struct HostWndState {
    session_locked: AtomicBool,
    power_suspended: AtomicBool,
    power_dirty: AtomicBool,
    needs_resize: AtomicBool,
    needs_reattach: AtomicBool,
    taskbar_created_msg: u32,
}

unsafe extern "system" fn wallpaper_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const HostWndState;
    if !ptr.is_null() {
        let st = unsafe { &*ptr };
        if st.taskbar_created_msg != 0 && msg == st.taskbar_created_msg {
            st.needs_reattach.store(true, Ordering::Release);
            return LRESULT(0);
        }
        match msg {
            WM_WTSSESSION_CHANGE => {
                if wparam.0 == WTS_SESSION_LOCK_CODE {
                    st.session_locked.store(true, Ordering::Release);
                } else if wparam.0 == WTS_SESSION_UNLOCK_CODE {
                    st.session_locked.store(false, Ordering::Release);
                }
                return LRESULT(0);
            }
            WM_POWERBROADCAST => {
                if wparam.0 == PBT_APMSUSPEND as usize {
                    st.power_suspended.store(true, Ordering::Release);
                } else if wparam.0 == PBT_APMRESUMEAUTOMATIC as usize {
                    st.power_suspended.store(false, Ordering::Release);
                    st.power_dirty.store(true, Ordering::Release);
                } else if wparam.0 == PBT_APMPOWERSTATUSCHANGE as usize {
                    st.power_dirty.store(true, Ordering::Release);
                }
                return LRESULT(1);
            }
            WM_DISPLAYCHANGE | WM_ISLAND_RECT_UPDATE => {
                st.needs_reattach.store(true, Ordering::Release);
                st.needs_resize.store(true, Ordering::Release);
                return LRESULT(0);
            }
            WM_CLOSE => {
                // Keep HWND teardown owned by HostWindowGuard after SwapChain/Blitter drop.
                return LRESULT(0);
            }
            WM_NCHITTEST => {
                return LRESULT(HTTRANSPARENT as isize);
            }
            WM_ERASEBKGND => {
                return LRESULT(1);
            }
            _ => {}
        }
    } else if msg == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    } else if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn check_battery_or_saver() -> bool {
    let mut sps = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut sps) }.is_ok() {
        let on_dc = sps.ACLineStatus == 0;
        let saver = (sps.SystemStatusFlag & 1) != 0;
        return on_dc || saver;
    }
    false
}

fn pump_win32_messages() {
    let mut msg = MSG::default();
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn create_d3d11_video_device() -> Result<(ID3D11Device, ID3D11DeviceContext, D3D_FEATURE_LEVEL), String> {
    let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
    let levels_full = [
        D3D_FEATURE_LEVEL_11_1,
        D3D_FEATURE_LEVEL_11_0,
        D3D_FEATURE_LEVEL_10_1,
        D3D_FEATURE_LEVEL_10_0,
    ];
    let levels_compat = [
        D3D_FEATURE_LEVEL_11_0,
        D3D_FEATURE_LEVEL_10_1,
        D3D_FEATURE_LEVEL_10_0,
    ];

    let mut dev: Option<ID3D11Device> = None;
    let mut ctx: Option<ID3D11DeviceContext> = None;
    let mut lvl = D3D_FEATURE_LEVEL_11_0;

    let res = unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            flags,
            Some(&levels_full),
            D3D11_SDK_VERSION,
            Some(&mut dev),
            Some(&mut lvl),
            Some(&mut ctx),
        )
    };

    if res.is_err() {
        dev = None;
        ctx = None;
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                flags,
                Some(&levels_compat),
                D3D11_SDK_VERSION,
                Some(&mut dev),
                Some(&mut lvl),
                Some(&mut ctx),
            )
            .map_err(|e| format!("D3D11CreateDevice failed: {}", e))?;
        }
    }

    let d3d_dev = dev.ok_or_else(|| "D3D11 device is null".to_string())?;
    let d3d_ctx = ctx.ok_or_else(|| "D3D11 immediate context is null".to_string())?;
    Ok((d3d_dev, d3d_ctx, lvl))
}

struct MfGuard {
    active: bool,
}

impl Drop for MfGuard {
    fn drop(&mut self) {
        if self.active {
            unsafe {
                let _ = MFShutdown();
            }
        }
    }
}

struct HostWindowGuard {
    hwnd: HWND,
    wts_registered: bool,
}

impl Drop for HostWindowGuard {
    fn drop(&mut self) {
        if !self.hwnd.0.is_null() {
            unsafe {
                if self.wts_registered {
                    let _ = WTSUnRegisterSessionNotification(self.hwnd);
                }
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                // Detach from Explorer's WorkerW/Progman before DestroyWindow to avoid cross-process teardown stalls.
                let _ = SetParent(self.hwnd, None);
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

fn update_monitor_status(monitor_id: &str, next: VideoWallpaperStatus) {
    if let Ok(mut g) = WALLPAPER_STATUSES.lock() {
        let map = g.get_or_insert_with(HashMap::new);
        map.insert(monitor_id.to_string(), next);
    }
}

fn remove_monitor_status(monitor_id: &str) {
    if let Ok(mut g) = WALLPAPER_STATUSES.lock() {
        if let Some(ref mut map) = *g {
            map.remove(monitor_id);
        }
    }
}

fn create_swap_chain_for_hwnd(
    d3d_dev: &ID3D11Device,
    hwnd: HWND,
    width: u32,
    height: u32,
) -> Result<IDXGISwapChain1, String> {
    let dxgi_dev: IDXGIDevice = d3d_dev
        .cast()
        .map_err(|e| format!("IDXGIDevice QI failed: {}", e))?;
    let adapter: IDXGIAdapter = unsafe { dxgi_dev.GetAdapter() }
        .map_err(|e| format!("IDXGIDevice::GetAdapter failed: {}", e))?;
    let factory: IDXGIFactory2 = unsafe { adapter.GetParent() }
        .map_err(|e| format!("IDXGIAdapter::GetParent<IDXGIFactory2> failed: {}", e))?;

    let swap_desc = DXGI_SWAP_CHAIN_DESC1 {
        Width: width,
        Height: height,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        Stereo: BOOL(0),
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 2,
        Scaling: DXGI_SCALING_STRETCH,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
        AlphaMode: DXGI_ALPHA_MODE_IGNORE,
        Flags: 0,
    };
    unsafe { factory.CreateSwapChainForHwnd(d3d_dev, hwnd, &swap_desc, None, None) }
        .map_err(|e| format!("CreateSwapChainForHwnd failed: {}", e))
}

fn format_shared_decoder_info(
    feat_lvl: D3D_FEATURE_LEVEL,
    vid_w: u32,
    vid_h: u32,
    cur_w: u32,
    cur_h: u32,
    fit_mode: WallpaperFitMode,
    blit_mode: &str,
) -> String {
    format!(
        "MediaFoundation+D3D11 [shared-decoder, {}] (FL 0x{:X}, {}x{} -> {}x{}, {})",
        blit_mode, feat_lvl.0, vid_w, vid_h, cur_w, cur_h, fit_mode.as_str()
    )
}

fn compute_pause_reason(
    fullscreen_paused: &AtomicBool,
    wnd_state: &HostWndState,
    pause_on_battery: bool,
    on_battery: bool,
) -> &'static str {
    if fullscreen_paused.load(Ordering::Acquire) {
        "fullscreen"
    } else if wnd_state.session_locked.load(Ordering::Acquire) {
        "session_locked"
    } else if wnd_state.power_suspended.load(Ordering::Acquire) {
        "power_suspended"
    } else if DISPLAY_POWER_OFF.load(Ordering::Acquire) {
        "display_off"
    } else if pause_on_battery && on_battery {
        "battery_saver"
    } else {
        ""
    }
}

struct PresentTracker<'a> {
    monitor_id: &'a str,
    monitor_index: usize,
    path_str: &'a str,
    motion_kind: &'a str,
    startup_tx: &'a mpsc::SyncSender<Result<String, String>>,
    startup_confirmed: bool,
    last_reported_playing: Option<bool>,
    last_reported_reason: String,
    last_present_at: Option<Instant>,
    frames_presented: u64,
    frames_skipped: u64,
    loop_count: u64,
    interval_sum_ms: f64,
    interval_count: u64,
    max_interval_ms: f64,
}

impl<'a> PresentTracker<'a> {
    fn new(
        monitor_id: &'a str,
        monitor_index: usize,
        path_str: &'a str,
        motion_kind: &'a str,
        startup_tx: &'a mpsc::SyncSender<Result<String, String>>,
    ) -> Self {
        Self {
            monitor_id,
            monitor_index,
            path_str,
            motion_kind,
            startup_tx,
            startup_confirmed: false,
            last_reported_playing: None,
            last_reported_reason: String::new(),
            last_present_at: None,
            frames_presented: 0,
            frames_skipped: 0,
            loop_count: 0,
            interval_sum_ms: 0.0,
            interval_count: 0,
            max_interval_ms: 0.0,
        }
    }

    fn avg_ms(&self) -> f64 {
        if self.interval_count > 0 {
            self.interval_sum_ms / (self.interval_count as f64)
        } else {
            0.0
        }
    }

    fn publish_state_if_changed(&mut self, should_pause: bool, pause_reason: &str, decoder_info: &str) {
        if self.startup_confirmed
            && (self.last_reported_playing != Some(!should_pause)
                || self.last_reported_reason != pause_reason)
        {
            self.last_reported_playing = Some(!should_pause);
            self.last_reported_reason = pause_reason.to_string();
            update_monitor_status(
                self.monitor_id,
                VideoWallpaperStatus {
                    active: true,
                    playing: !should_pause,
                    paused_reason: pause_reason.to_string(),
                    decoder_info: decoder_info.to_string(),
                    source_path: self.path_str.to_string(),
                    monitor_id: self.monitor_id.to_string(),
                    monitor_index: self.monitor_index,
                    fallback_error: None,
                    frames_presented: self.frames_presented,
                    frames_skipped: self.frames_skipped,
                    loop_count: self.loop_count,
                    avg_frame_interval_ms: self.avg_ms(),
                    max_frame_interval_ms: self.max_interval_ms,
                    motion_kind: self.motion_kind.to_string(),
                },
            );
        }
    }

    fn record_present(&mut self, decoder_info: &str) {
        let now = Instant::now();
        if let Some(prev_t) = self.last_present_at {
            let dt = (now - prev_t).as_secs_f64() * 1000.0;
            self.interval_sum_ms += dt;
            self.interval_count = self.interval_count.saturating_add(1);
            if dt > self.max_interval_ms {
                self.max_interval_ms = dt;
            }
            if dt > 55.0 {
                self.frames_skipped = self.frames_skipped.saturating_add(1);
            }
        }
        self.last_present_at = Some(now);
        self.frames_presented = self.frames_presented.saturating_add(1);
        if !self.startup_confirmed {
            self.startup_confirmed = true;
            let _ = self.startup_tx.send(Ok(decoder_info.to_string()));
        }

        if self.frames_presented % 60 == 0 {
            update_monitor_status(
                self.monitor_id,
                VideoWallpaperStatus {
                    active: true,
                    playing: true,
                    paused_reason: String::new(),
                    decoder_info: decoder_info.to_string(),
                    source_path: self.path_str.to_string(),
                    monitor_id: self.monitor_id.to_string(),
                    monitor_index: self.monitor_index,
                    fallback_error: None,
                    frames_presented: self.frames_presented,
                    frames_skipped: self.frames_skipped,
                    loop_count: self.loop_count,
                    avg_frame_interval_ms: self.avg_ms(),
                    max_frame_interval_ms: self.max_interval_ms,
                    motion_kind: self.motion_kind.to_string(),
                },
            );
        }
    }
}

fn wait_pause_interruptible(
    wake_cv: &(Mutex<u64>, Condvar),
    stop_flag: &AtomicBool,
    dur: Duration,
) {
    if stop_flag.load(Ordering::Acquire) {
        return;
    }
    if let Ok(guard) = wake_cv.0.lock() {
        let _ = wake_cv
            .1
            .wait_timeout_while(guard, dur, |_| !stop_flag.load(Ordering::Acquire));
    }
}

#[allow(clippy::too_many_arguments)]
fn run_standalone_video_loop(
    path_str: &str,
    monitor_id: &str,
    monitor_index: usize,
    fit_mode: WallpaperFitMode,
    motion_kind: &str,
    pause_on_battery: bool,
    stop_flag: &AtomicBool,
    fullscreen_paused: &AtomicBool,
    wake_cv: &(Mutex<u64>, Condvar),
    hwnd: HWND,
    wnd_state: &HostWndState,
    cur_x: &mut i32,
    cur_y: &mut i32,
    cur_w: &mut u32,
    cur_h: &mut u32,
    startup_tx: &mpsc::SyncSender<Result<String, String>>,
) -> Result<(), String> {
    let shared_dev = shared_video_device()?;
    let setup = setup_mf_media_engine_with_device(
        Arc::clone(&shared_dev),
        true,
        path_str,
        Some(stop_flag),
    )?;
    let swap_chain = create_swap_chain_for_hwnd(&setup.d3d_dev, hwnd, *cur_w, *cur_h)?;

    let mut vid_w = 0u32;
    let mut vid_h = 0u32;
    let _ = unsafe { setup.engine.GetNativeVideoSize(Some(&mut vid_w), Some(&mut vid_h)) };
    let mut decoder_info = format!(
        "MediaFoundation+D3D11 [standalone] (FL 0x{:X}, {}x{} -> {}x{}, {})",
        setup.feat_lvl.0,
        vid_w,
        vid_h,
        *cur_w,
        *cur_h,
        fit_mode.as_str()
    );
    let first_frame_deadline = Instant::now() + Duration::from_secs(3);
    let mut tracker = PresentTracker::new(monitor_id, monitor_index, path_str, motion_kind, startup_tx);
    let mut timer_guard = HighResTimerGuard::new(false);
    let mut is_playing = false;
    let mut on_battery = check_battery_or_saver();
    let mut last_power_check = Instant::now();
    let mut last_pts: Option<i64> = None;
    let mut consecutive_transfer_errors: u32 = 0;
    let mut force_reblit = false;

    while !stop_flag.load(Ordering::Acquire) {
        pump_win32_messages();

        if wnd_state.needs_reattach.swap(false, Ordering::AcqRel) {
            let _ = attach_behind_desktop_icons(hwnd, *cur_x, *cur_y, *cur_w, *cur_h);
        }

        if wnd_state.needs_resize.swap(false, Ordering::AcqRel) {
            if unsafe { setup.d3d_dev.GetDeviceRemovedReason() }.is_err() {
                return Err("D3D11 device removed after display wake".to_string());
            }
            let hmon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if unsafe { GetMonitorInfoW(hmon, &mut mi) }.as_bool() {
                *cur_x = mi.rcMonitor.left;
                *cur_y = mi.rcMonitor.top;
                *cur_w = (mi.rcMonitor.right - mi.rcMonitor.left).max(1) as u32;
                *cur_h = (mi.rcMonitor.bottom - mi.rcMonitor.top).max(1) as u32;
                let _ = attach_behind_desktop_icons(hwnd, *cur_x, *cur_y, *cur_w, *cur_h);
                unsafe {
                    swap_chain
                        .ResizeBuffers(
                            2,
                            *cur_w,
                            *cur_h,
                            DXGI_FORMAT_B8G8R8A8_UNORM,
                            DXGI_SWAP_CHAIN_FLAG(0),
                        )
                        .map_err(|e| format!("IDXGISwapChain1::ResizeBuffers failed: {}", e))?;
                }
                decoder_info = format!(
                    "MediaFoundation+D3D11 [standalone] (FL 0x{:X}, {}x{} -> {}x{}, {})",
                    setup.feat_lvl.0,
                    vid_w,
                    vid_h,
                    *cur_w,
                    *cur_h,
                    fit_mode.as_str()
                );
                force_reblit = true;
            }
        }

        if wnd_state.power_dirty.swap(false, Ordering::AcqRel)
            || last_power_check.elapsed() >= Duration::from_secs(2)
        {
            on_battery = check_battery_or_saver();
            last_power_check = Instant::now();
        }

        let pause_reason =
            compute_pause_reason(fullscreen_paused, wnd_state, pause_on_battery, on_battery);
        let should_pause = !pause_reason.is_empty();
        tracker.publish_state_if_changed(should_pause, pause_reason, &decoder_info);

        if should_pause && tracker.startup_confirmed {
            if is_playing {
                unsafe {
                    let _ = setup.engine.Pause();
                }
                is_playing = false;
                timer_guard.set_active(false);
            }
            wait_pause_interruptible(wake_cv, stop_flag, Duration::from_millis(150));
            continue;
        }

        if !is_playing {
            timer_guard.set_active(true);
            unsafe {
                setup
                    .engine
                    .Play()
                    .map_err(|e| format!("Không thể phát video: {}", e))?;
            }
            is_playing = true;
            tracker.last_present_at = None;
        }

        if setup.notify_state.load(Ordering::Acquire) == MF_STATE_ERROR {
            let code = setup.notify_err.load(Ordering::Acquire);
            return Err(format!("Media Foundation playback error (code {})", code));
        }

        let mut presented_frame = false;
        let has_video = unsafe { setup.engine.HasVideo().as_bool() };
        if has_video {
            if let Ok(pts) = unsafe { setup.engine.OnVideoStreamTick() } {
                if (pts >= 0 && last_pts != Some(pts)) || (force_reblit && last_pts.is_some()) {
                    if let Some(prev_pts) = last_pts {
                        if pts >= 0 && prev_pts > 1_000_000 && pts + 1_000_000 < prev_pts {
                            tracker.loop_count = tracker.loop_count.saturating_add(1);
                        }
                    }
                    if pts >= 0 {
                        last_pts = Some(pts);
                    }
                    if vid_w == 0 || vid_h == 0 {
                        let _ = unsafe {
                            setup.engine.GetNativeVideoSize(Some(&mut vid_w), Some(&mut vid_h))
                        };
                    }
                    if let Ok(tex) = unsafe { swap_chain.GetBuffer::<ID3D11Texture2D>(0) } {
                        let (src_opt, dst) =
                            compute_video_fit_rects(vid_w, vid_h, *cur_w, *cur_h, fit_mode);
                        let src_ptr = src_opt.as_ref().map(|r| r as *const _);
                        let border_black = MFARGB {
                            rgbBlue: 0,
                            rgbGreen: 0,
                            rgbRed: 0,
                            rgbAlpha: 255,
                        };
                        let xfer_res = shared_dev.with_context(|_, _| unsafe {
                            setup
                                .engine
                                .TransferVideoFrame(&tex, src_ptr, &dst, Some(&border_black))
                                .map_err(|e| format!("TransferVideoFrame failed: {}", e))
                        });
                        drop(tex);
                        match xfer_res {
                            Ok(()) => {
                                consecutive_transfer_errors = 0;
                                let present_hr = unsafe { swap_chain.Present(1, DXGI_PRESENT(0)) };
                                if present_hr == DXGI_STATUS_OCCLUDED_HR {
                                    force_reblit = true;
                                } else {
                                    present_hr
                                        .ok()
                                        .map_err(|e| format!("Không thể hiển thị khung hình nền: {}", e))?;
                                    force_reblit = false;
                                    tracker.record_present(&decoder_info);
                                    presented_frame = true;
                                }
                            }
                            Err(err) => {
                                consecutive_transfer_errors =
                                    consecutive_transfer_errors.saturating_add(1);
                                let device_removed =
                                    unsafe { setup.d3d_dev.GetDeviceRemovedReason() }.is_err();
                                if should_abort_transfer_loop(
                                    device_removed,
                                    consecutive_transfer_errors,
                                ) {
                                    return Err(err);
                                }
                            }
                        }
                    }
                }
            }
        }

        if !tracker.startup_confirmed && Instant::now() >= first_frame_deadline {
            return Err("Video đã mở nhưng không hiển thị được khung hình đầu tiên trên desktop".into());
        }
        if !presented_frame {
            let avg_ms = tracker.avg_ms();
            let since_ms = tracker
                .last_present_at
                .map(|t| t.elapsed().as_secs_f64() * 1000.0)
                .unwrap_or(0.0);
            let sleep_ms = compute_video_poll_sleep_ms(
                avg_ms,
                since_ms,
                HIGH_SYSTEM_LOAD.load(Ordering::Relaxed),
            );
            std::thread::sleep(Duration::from_millis(sleep_ms));
        }
    }

    unsafe {
        let _ = setup.engine.Pause();
    }
    drop(swap_chain);
    drop(setup);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn run_video_wallpaper_worker(
    path_str: String,
    monitor_id: String,
    monitor_x: i32,
    monitor_y: i32,
    monitor_w: u32,
    monitor_h: u32,
    monitor_index: usize,
    fit_mode: WallpaperFitMode,
    motion_kind: String,
    pause_on_battery: bool,
    stop_flag: Arc<AtomicBool>,
    hwnd_raw: Arc<AtomicIsize>,
    fullscreen_paused: Arc<AtomicBool>,
    wake_cv: Arc<(Mutex<u64>, Condvar)>,
    target_rect: Arc<Mutex<Option<(i32, i32, u32, u32)>>>,
    done_signal: Arc<(Mutex<bool>, Condvar)>,
    startup_tx: mpsc::SyncSender<Result<String, String>>,
) {
    struct WorkerDoneGuard(Arc<(Mutex<bool>, Condvar)>);
    impl Drop for WorkerDoneGuard {
        fn drop(&mut self) {
            if let Ok(mut done) = self.0.0.lock() {
                *done = true;
                self.0.1.notify_all();
            }
        }
    }
    let _done_guard = WorkerDoneGuard(done_signal);
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }

    let mut cur_x = monitor_x;
    let mut cur_y = monitor_y;
    let mut cur_w = monitor_w.max(1);
    let mut cur_h = monitor_h.max(1);

    let result: Result<(), String> = (|| {
        let _com = ComGuard::init_apartment()?;
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET) }
            .map_err(|e| format!("MFStartup failed: {}", e))?;
        let _mf = MfGuard { active: true };

        let hinstance = unsafe { GetModuleHandleW(None) }
            .map_err(|e| format!("GetModuleHandleW failed: {}", e))?;
        let class_name = w!("IslandWallpaperHost");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wallpaper_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        unsafe {
            RegisterClassExW(&wc);
        }

        let taskbar_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        let wnd_state = Box::new(HostWndState {
            session_locked: AtomicBool::new(false),
            power_suspended: AtomicBool::new(false),
            power_dirty: AtomicBool::new(true),
            needs_resize: AtomicBool::new(false),
            needs_reattach: AtomicBool::new(false),
            taskbar_created_msg,
        });

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
                class_name,
                w!("IslandWallpaperSurface"),
                WS_POPUP,
                cur_x,
                cur_y,
                cur_w as i32,
                cur_h as i32,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
        }
        .map_err(|e| format!("CreateWindowExW failed: {}", e))?;

        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&*wnd_state as *const HostWndState) as isize);
        }
        hwnd_raw.store(hwnd.0 as isize, Ordering::Release);

        // Declare decoder_slot BEFORE wnd_guard so wnd_guard (SetParent(None) + DestroyWindow)
        // always drops BEFORE SharedVideoDecoder::drop (jh.join), even on early errors.
        #[allow(unused_assignments)]
        let mut decoder_slot: Option<Arc<SharedVideoDecoder>> = None;
        let wts_ok = unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) }.is_ok();
        let mut wnd_guard = Some(HostWindowGuard {
            hwnd,
            wts_registered: wts_ok,
        });

        attach_behind_desktop_icons(hwnd, cur_x, cur_y, cur_w, cur_h)?;

        decoder_slot = Some(SharedVideoDecoder::acquire(&path_str, Some(&stop_flag))?);
        let swap_chain = create_swap_chain_for_hwnd(
            &decoder_slot.as_ref().unwrap().shared_device().device,
            hwnd,
            cur_w,
            cur_h,
        )?;

        let mut blitter = {
            let decoder_ref = decoder_slot.as_ref().unwrap();
            match MonitorBlitter::new(
                decoder_ref.shared_device(),
                decoder_ref.native_size,
                (cur_w, cur_h),
                fit_mode,
                &decoder_ref.textures,
            ) {
                Ok(b) => b,
                Err(_) => {
                    drop(swap_chain);
                    drop(decoder_slot.take());
                    return run_standalone_video_loop(
                        &path_str,
                        &monitor_id,
                        monitor_index,
                        fit_mode,
                        &motion_kind,
                        pause_on_battery,
                        &stop_flag,
                        &fullscreen_paused,
                        &wake_cv,
                        hwnd,
                        &wnd_state,
                        &mut cur_x,
                        &mut cur_y,
                        &mut cur_w,
                        &mut cur_h,
                        &startup_tx,
                    );
                }
            }
        };
        let decoder = decoder_slot.as_ref().unwrap();

        let (vid_w, vid_h) = decoder.native_size;
        let feat_lvl = decoder.shared_device().level;
        let mut decoder_info = format_shared_decoder_info(
            feat_lvl,
            vid_w,
            vid_h,
            cur_w,
            cur_h,
            fit_mode,
            blitter.mode_label(),
        );
        let first_frame_deadline = Instant::now() + Duration::from_secs(3);
        let mut tracker = PresentTracker::new(
            &monitor_id,
            monitor_index,
            &path_str,
            &motion_kind,
            &startup_tx,
        );
        let mut lease = ConsumerLease::new(&decoder);
        let mut on_battery = check_battery_or_saver();
        let mut last_power_check = Instant::now();
        let mut last_seq: u64 = 0;
        let mut was_paused = false;
        let mut force_reblit = false;

        while !stop_flag.load(Ordering::Acquire) {
            pump_win32_messages();

            if wnd_state.needs_reattach.swap(false, Ordering::AcqRel) {
                let _ = attach_behind_desktop_icons(hwnd, cur_x, cur_y, cur_w, cur_h);
            }

            let pending_rect = target_rect.lock().ok().and_then(|mut g| g.take());
            if wnd_state.needs_resize.swap(false, Ordering::AcqRel) || pending_rect.is_some() {
                if unsafe { decoder.shared_device().device.GetDeviceRemovedReason() }.is_err() {
                    return Err("D3D11 device removed after display wake".to_string());
                }
                let next_rect = if let Some((nx, ny, nw, nh)) = pending_rect {
                    Some((nx, ny, nw.max(1), nh.max(1)))
                } else {
                    let hmon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
                    let mut mi = MONITORINFO {
                        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if unsafe { GetMonitorInfoW(hmon, &mut mi) }.as_bool() {
                        Some((
                            mi.rcMonitor.left,
                            mi.rcMonitor.top,
                            (mi.rcMonitor.right - mi.rcMonitor.left).max(1) as u32,
                            (mi.rcMonitor.bottom - mi.rcMonitor.top).max(1) as u32,
                        ))
                    } else {
                        None
                    }
                };
                if let Some((nx, ny, nw, nh)) = next_rect {
                    cur_x = nx;
                    cur_y = ny;
                    cur_w = nw;
                    cur_h = nh;
                    let _ = attach_behind_desktop_icons(hwnd, cur_x, cur_y, cur_w, cur_h);
                    blitter.clear_output_views();
                    unsafe {
                        swap_chain
                            .ResizeBuffers(
                                2,
                                cur_w,
                                cur_h,
                                DXGI_FORMAT_B8G8R8A8_UNORM,
                                DXGI_SWAP_CHAIN_FLAG(0),
                            )
                            .map_err(|e| format!("IDXGISwapChain1::ResizeBuffers failed: {}", e))?;
                    }
                    blitter.reconfigure(
                        decoder.shared_device(),
                        &decoder.textures,
                        (cur_w, cur_h),
                    )?;
                    decoder_info = format_shared_decoder_info(
                        feat_lvl,
                        vid_w,
                        vid_h,
                        cur_w,
                        cur_h,
                        fit_mode,
                        blitter.mode_label(),
                    );
                    force_reblit = true;
                    tracker.last_reported_playing = None;
                }
            }

            if wnd_state.power_dirty.swap(false, Ordering::AcqRel)
                || last_power_check.elapsed() >= Duration::from_secs(2)
            {
                on_battery = check_battery_or_saver();
                last_power_check = Instant::now();
            }

            let pause_reason = compute_pause_reason(
                &fullscreen_paused,
                &wnd_state,
                pause_on_battery,
                on_battery,
            );
            let should_pause = !pause_reason.is_empty();
            tracker.publish_state_if_changed(should_pause, pause_reason, &decoder_info);

            if should_pause && tracker.startup_confirmed {
                lease.set_active(false);
                was_paused = true;
                wait_pause_interruptible(&wake_cv, &stop_flag, Duration::from_millis(150));
                pump_win32_messages();
                continue;
            }
            lease.set_active(true);

            let (cur_seq, read_idx, cur_loop_count, capture_tail, first_ready, fatal_opt) = {
                let st = decoder.state.lock().unwrap_or_else(|e| e.into_inner());
                let guard = if st.frame_seq == last_seq
                    && !force_reblit
                    && st.fatal_error.is_none()
                    && !st.stop
                    && !stop_flag.load(Ordering::Acquire)
                {
                    let (g, _) = decoder
                        .cv
                        .wait_timeout_while(st, Duration::from_millis(16), |s| {
                            s.frame_seq == last_seq
                                && s.fatal_error.is_none()
                                && !s.stop
                                && !stop_flag.load(Ordering::Acquire)
                        })
                        .unwrap_or_else(|e| e.into_inner());
                    g
                } else {
                    st
                };
                (
                    guard.frame_seq,
                    guard.published_idx,
                    guard.loop_count,
                    capture_loop_tail(guard.last_pts, guard.duration_secs),
                    guard.first_frame_ready,
                    guard.fatal_error.clone(),
                )
            };

            if let Some(err) = fatal_opt {
                return Err(err);
            }

            if first_ready && (cur_seq != last_seq || force_reblit) {
                if was_paused {
                    blitter.reset_after_pause(cur_loop_count);
                    was_paused = false;
                    tracker.last_present_at = None;
                } else if last_seq > 0 && cur_seq > last_seq.saturating_add(1) {
                    tracker.frames_skipped = tracker
                        .frames_skipped
                        .saturating_add(cur_seq - last_seq - 1);
                }

                let backbuffer: ID3D11Texture2D = unsafe { swap_chain.GetBuffer(0) }
                    .map_err(|e| format!("IDXGISwapChain1::GetBuffer(0) failed: {}", e))?;
                {
                    let _slot_r = decoder.slot_locks[read_idx]
                        .read()
                        .unwrap_or_else(|e| e.into_inner());
                    decoder.shared_device().with_context(|_, ctx| {
                        blitter.blit_locked(
                            ctx,
                            &decoder.textures[read_idx],
                            read_idx,
                            &backbuffer,
                            cur_loop_count,
                            capture_tail,
                        )
                    })?;
                }

                let present_hr = unsafe { swap_chain.Present(1, DXGI_PRESENT(0)) };
                if present_hr == DXGI_STATUS_OCCLUDED_HR {
                    force_reblit = true;
                } else {
                    present_hr
                        .ok()
                        .map_err(|e| format!("Không thể hiển thị khung hình nền: {}", e))?;
                    last_seq = cur_seq;
                    force_reblit = false;
                    tracker.loop_count = cur_loop_count;
                    tracker.record_present(&decoder_info);
                }
            }

            if !tracker.startup_confirmed && Instant::now() >= first_frame_deadline {
                return Err("Video đã mở nhưng không hiển thị được khung hình đầu tiên trên desktop".into());
            }
        }

        drop(lease);
        drop(blitter);
        drop(swap_chain);
        drop(wnd_guard.take());
        drop(decoder_slot.take());
        Ok(())
    })();

    hwnd_raw.store(0, Ordering::Release);

    if let Err(err) = result {
        let _ = startup_tx.send(Err(err.clone()));
        update_monitor_status(
            &monitor_id,
            VideoWallpaperStatus {
                active: false,
                playing: false,
                paused_reason: String::new(),
                decoder_info: String::new(),
                source_path: path_str,
                monitor_id: monitor_id.clone(),
                monitor_index,
                fallback_error: Some(err),
                ..Default::default()
            },
        );
    } else {
        remove_monitor_status(&monitor_id);
    }
}

#[cfg(test)]
pub fn benchmark_video_decode_offscreen(
    path: &Path,
    duration_secs: f64,
) -> Result<VideoDecodeBenchmark, String> {
    if !path.is_file() {
        return Err(format!("Không tìm thấy tệp video: {}", path.display()));
    }
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let path_str = clean_windows_path_string(&abs);

    let _com = ComGuard::init_apartment()?;
    unsafe { MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET) }
        .map_err(|e| format!("MFStartup failed: {}", e))?;
    let _mf = MfGuard { active: true };

    let setup = setup_mf_media_engine(&path_str, None)?;
    let mut vid_w = 0u32;
    let mut vid_h = 0u32;
    let _ = unsafe { setup.engine.GetNativeVideoSize(Some(&mut vid_w), Some(&mut vid_h)) };
    let tex_w = if vid_w > 0 { vid_w } else { 1920 };
    let tex_h = if vid_h > 0 { vid_h } else { 1080 };

    let tex_desc = D3D11_TEXTURE2D_DESC {
        Width: tex_w,
        Height: tex_h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let mut tex_opt: Option<ID3D11Texture2D> = None;
    unsafe {
        setup
            .d3d_dev
            .CreateTexture2D(&tex_desc, None, Some(&mut tex_opt))
    }
    .map_err(|e| format!("CreateTexture2D(offscreen) failed: {}", e))?;
    let tex = tex_opt.ok_or_else(|| "Offscreen ID3D11Texture2D is null".to_string())?;

    let dst = RECT {
        left: 0,
        top: 0,
        right: tex_w as i32,
        bottom: tex_h as i32,
    };

    let _timer_guard = HighResTimerGuard::new(true);
    unsafe {
        setup
            .engine
            .Play()
            .map_err(|e| format!("IMFMediaEngine::Play failed: {}", e))?;
    }

    let start = Instant::now();
    let deadline = Duration::from_secs_f64(duration_secs.clamp(0.5, 60.0));
    let mut last_pts: Option<i64> = None;
    let mut last_present_at: Option<Instant> = None;
    let mut intervals_ms: Vec<f64> = Vec::with_capacity(512);
    let mut frames_presented: u64 = 0;
    let mut loop_count: u64 = 0;
    let mut loop_seam_max_ms: f64 = 0.0;
    let mut late_frames_gt_50ms: u64 = 0;

    while start.elapsed() < deadline {
        pump_win32_messages();
        if setup.notify_state.load(Ordering::Acquire) == MF_STATE_ERROR {
            let code = setup.notify_err.load(Ordering::Acquire);
            return Err(format!("Media Foundation offscreen decode error (code {})", code));
        }

        let mut drew = false;
        unsafe {
            if setup.engine.HasVideo().as_bool() {
                if let Ok(pts) = setup.engine.OnVideoStreamTick() {
                    if pts >= 0 && last_pts != Some(pts) {
                        let wrapped = last_pts
                            .map(|prev| prev > 1_000_000 && pts + 1_000_000 < prev)
                            .unwrap_or(false);
                        last_pts = Some(pts);
                        if setup
                            .engine
                            .TransferVideoFrame(&tex, None, &dst, None)
                            .is_ok()
                        {
                            let _ = setup.d3d_ctx.Flush();
                            let now = Instant::now();
                            if let Some(prev_t) = last_present_at {
                                let dt = (now - prev_t).as_secs_f64() * 1000.0;
                                intervals_ms.push(dt);
                                if dt > 50.0 {
                                    late_frames_gt_50ms = late_frames_gt_50ms.saturating_add(1);
                                }
                                if wrapped {
                                    loop_count = loop_count.saturating_add(1);
                                    if dt > loop_seam_max_ms {
                                        loop_seam_max_ms = dt;
                                    }
                                }
                            }
                            last_present_at = Some(now);
                            frames_presented = frames_presented.saturating_add(1);
                            drew = true;
                        }
                    }
                }
            }
        }

        if !drew {
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    let feat_lvl_u32 = setup.feat_lvl.0 as u32;
    let ended_cnt = setup.ended_count.load(Ordering::Acquire) as u64;
    unsafe {
        let _ = setup.engine.Pause();
    }
    drop(tex);
    drop(setup);

    let effective_fps = if elapsed_ms > 0.0 {
        (frames_presented as f64) * 1000.0 / elapsed_ms
    } else {
        0.0
    };
    let avg_frame_interval_ms = if !intervals_ms.is_empty() {
        intervals_ms.iter().sum::<f64>() / (intervals_ms.len() as f64)
    } else {
        0.0
    };
    let max_frame_interval_ms = intervals_ms.iter().copied().fold(0.0f64, f64::max);
    let p95_frame_interval_ms = if !intervals_ms.is_empty() {
        let mut sorted = intervals_ms.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let idx = ((sorted.len() as f64) * 0.95).floor() as usize;
        sorted[idx.min(sorted.len() - 1)]
    } else {
        0.0
    };

    Ok(VideoDecodeBenchmark {
        decoder_info: format!(
            "Offscreen MF+D3D11 (FL 0x{:X}, {}x{})",
            feat_lvl_u32, tex_w, tex_h
        ),
        native_width: tex_w,
        native_height: tex_h,
        elapsed_ms,
        frames_presented,
        effective_fps,
        avg_frame_interval_ms,
        p95_frame_interval_ms,
        max_frame_interval_ms,
        loop_count: loop_count.max(ended_cnt),
        loop_seam_max_ms,
        late_frames_gt_50ms,
    })
}

fn signal_engine_stop(handle: &WallpaperEngineHandle) {
    handle.stop_flag.store(true, Ordering::SeqCst);
    notify_engine_wake(&handle.wake_cv);
    let raw = handle.hwnd_raw.load(Ordering::Acquire);
    if raw != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(raw as *mut c_void)), WM_NULL, WPARAM(0), LPARAM(0));
        }
    }
}

fn join_engine_handle(mut handle: WallpaperEngineHandle) {
    signal_engine_stop(&handle);
    if let Some(join) = handle.join_handle.take() {
        let _ = join.join();
    }
}

#[allow(clippy::too_many_arguments)]
pub fn start_video_wallpaper_for_monitor(
    monitor_id: &str,
    path: &Path,
    monitor_x: i32,
    monitor_y: i32,
    monitor_w: u32,
    monitor_h: u32,
    monitor_index: usize,
    fit_mode: WallpaperFitMode,
    motion_kind: &str,
    pause_on_battery: bool,
) -> Result<VideoWallpaperStatus, String> {
    if WALLPAPER_APP_EXITING.load(Ordering::Acquire) {
        return Err("Ứng dụng đang thoát".to_string());
    }
    validate_video_file(path)?;
    if monitor_w == 0 || monitor_h == 0 {
        return Err("Kích thước màn hình không hợp lệ".to_string());
    }

    let _lifecycle_guard = WALLPAPER_LIFECYCLE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mon_key = normalize_monitor_key(monitor_id, monitor_index);
    stop_video_wallpaper_for_monitor(&mon_key);

    if WALLPAPER_APP_EXITING.load(Ordering::Acquire) {
        return Err("Ứng dụng đang thoát".to_string());
    }
    if let Ok(guard) = WALLPAPER_ENGINES.lock() {
        let active_cnt = guard.as_ref().map(|m| m.len()).unwrap_or(0);
        if active_cnt >= MAX_CONCURRENT_VIDEO_PLAYERS {
            return Err(format!(
                "Đã đạt giới hạn tối đa {} bộ phát video nền đồng thời để bảo vệ RAM/GPU",
                MAX_CONCURRENT_VIDEO_PLAYERS
            ));
        }
    }

    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let path_str = clean_windows_path_string(&abs);
    if path_str.is_empty() {
        return Err("Đường dẫn tệp video không hợp lệ".to_string());
    }
    cache_validated_video_metadata(&path_str, &abs);
    let motion_owned = motion_kind.to_string();

    let stop_flag = Arc::new(AtomicBool::new(false));
    let hwnd_raw = Arc::new(AtomicIsize::new(0));
    let fullscreen_paused = Arc::new(AtomicBool::new(is_monitor_fullscreen(&mon_key)));
    let wake_cv = Arc::new((Mutex::new(0u64), Condvar::new()));
    let target_rect = Arc::new(Mutex::new(None));
    let done_signal = Arc::new((Mutex::new(false), Condvar::new()));
    let (startup_tx, startup_rx) = mpsc::sync_channel::<Result<String, String>>(1);

    let stop_clone = Arc::clone(&stop_flag);
    let hwnd_clone = Arc::clone(&hwnd_raw);
    let fs_clone = Arc::clone(&fullscreen_paused);
    let wake_clone = Arc::clone(&wake_cv);
    let rect_clone = Arc::clone(&target_rect);
    let done_clone = Arc::clone(&done_signal);
    let path_clone = path_str.clone();
    let motion_worker = motion_owned.clone();
    let mon_worker = mon_key.clone();

    let join = std::thread::Builder::new()
        .name(format!("island-video-wallpaper-{}", monitor_index))
        .spawn(move || {
            run_video_wallpaper_worker(
                path_clone,
                mon_worker,
                monitor_x,
                monitor_y,
                monitor_w,
                monitor_h,
                monitor_index,
                fit_mode,
                motion_worker,
                pause_on_battery,
                stop_clone,
                hwnd_clone,
                fs_clone,
                wake_clone,
                rect_clone,
                done_clone,
                startup_tx,
            );
        })
        .map_err(|e| format!("Không thể khởi tạo luồng video wallpaper: {}", e))?;

    match startup_rx.recv_timeout(Duration::from_secs(6)) {
        Ok(Ok(decoder_info)) => {
            if WALLPAPER_APP_EXITING.load(Ordering::Acquire) {
                stop_flag.store(true, Ordering::SeqCst);
                notify_engine_wake(&wake_cv);
                let _ = join.join();
                return Err("Ứng dụng đang thoát".to_string());
            }
            let fs_now = fullscreen_paused.load(Ordering::Acquire);
            let battery_paused = pause_on_battery && check_battery_or_saver();
            let fallback_status = VideoWallpaperStatus {
                active: true,
                playing: !fs_now && !battery_paused,
                paused_reason: if fs_now {
                    "fullscreen".to_string()
                } else if battery_paused {
                    "battery_saver".to_string()
                } else {
                    String::new()
                },
                decoder_info,
                source_path: path_str,
                monitor_id: mon_key.clone(),
                monitor_index,
                fallback_error: None,
                motion_kind: motion_owned,
                ..Default::default()
            };
            let existing_confirmed = get_wallpaper_status_for_monitor(&mon_key);
            let status = if existing_confirmed.active && existing_confirmed.frames_presented > 0 {
                existing_confirmed
            } else {
                update_monitor_status(&mon_key, fallback_status.clone());
                fallback_status
            };
            let fs_handle = Arc::clone(&fullscreen_paused);
            let wake_handle = Arc::clone(&wake_cv);
            let mon_status_key = mon_key.clone();
            let replaced = if let Ok(mut guard) = WALLPAPER_ENGINES.lock() {
                let map = guard.get_or_insert_with(HashMap::new);
                map.insert(
                    mon_key,
                    WallpaperEngineHandle {
                        stop_flag,
                        hwnd_raw,
                        fullscreen_paused,
                        wake_cv,
                        target_rect,
                        done_signal,
                        join_handle: Some(join),
                    },
                )
            } else {
                stop_flag.store(true, Ordering::SeqCst);
                notify_engine_wake(&wake_cv);
                let _ = join.join();
                return Err("Không thể khóa trạng thái bộ phát video nền".to_string());
            };
            let fs_latest = is_monitor_fullscreen(&mon_status_key);
            if fs_latest != fs_now {
                fs_handle.store(fs_latest, Ordering::Release);
                notify_engine_wake(&wake_handle);
                let mut synced = status.clone();
                synced.playing = !fs_latest && !battery_paused;
                synced.paused_reason = if fs_latest {
                    "fullscreen".to_string()
                } else if battery_paused {
                    "battery_saver".to_string()
                } else {
                    String::new()
                };
                update_monitor_status(&mon_status_key, synced.clone());
                if let Some(old) = replaced {
                    join_engine_handle(old);
                }
                return Ok(synced);
            }
            if let Some(old) = replaced {
                join_engine_handle(old);
            }
            Ok(status)
        }
        Ok(Err(err)) => {
            stop_flag.store(true, Ordering::SeqCst);
            notify_engine_wake(&wake_cv);
            let _ = join.join();
            Err(err)
        }
        Err(_) => {
            stop_flag.store(true, Ordering::SeqCst);
            notify_engine_wake(&wake_cv);
            let raw = hwnd_raw.load(Ordering::Acquire);
            if raw != 0 {
                unsafe {
                    let _ = PostMessageW(Some(HWND(raw as *mut c_void)), WM_NULL, WPARAM(0), LPARAM(0));
                }
            }
            let _ = join.join();
            Err("Quá thời gian khởi động bộ giải mã video wallpaper".to_string())
        }
    }
}

pub fn stop_video_wallpaper_for_monitor(monitor_id: &str) {
    let trimmed = monitor_id.trim();
    let handle_opt = if let Ok(mut guard) = WALLPAPER_ENGINES.lock() {
        guard.as_mut().and_then(|map| map.remove(trimmed))
    } else {
        None
    };

    if let Some(handle) = handle_opt {
        join_engine_handle(handle);
    }
    remove_monitor_status(trimmed);
}

pub fn stop_video_wallpaper() {
    let handles: Vec<(String, WallpaperEngineHandle)> = if let Ok(mut guard) = WALLPAPER_ENGINES.lock() {
        guard
            .as_mut()
            .map(|map| map.drain().collect())
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    for (_, handle) in &handles {
        signal_engine_stop(handle);
    }
    for (id, handle) in handles {
        join_engine_handle(handle);
        remove_monitor_status(&id);
    }
}

pub fn stop_video_wallpaper_bounded(max_wait: Duration) {
    let handles: Vec<(String, WallpaperEngineHandle)> = if let Ok(mut guard) = WALLPAPER_ENGINES.lock() {
        guard
            .as_mut()
            .map(|map| map.drain().collect())
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    if handles.is_empty() {
        return;
    }

    for (_, handle) in &handles {
        signal_engine_stop(handle);
    }

    let deadline = Instant::now() + max_wait;
    for (id, mut handle) in handles {
        let rem = deadline.saturating_duration_since(Instant::now());
        if !rem.is_zero() {
            let (done_lock, done_cv) = &*handle.done_signal;
            if let Ok(g) = done_lock.lock() {
                if !*g {
                    let _ = done_cv.wait_timeout_while(g, rem, |done| !*done);
                }
            }
        }
        let is_done = handle
            .done_signal
            .0
            .lock()
            .map(|g| *g)
            .unwrap_or(false);
        if is_done {
            if let Some(join) = handle.join_handle.take() {
                let _ = join.join();
            }
        }
        remove_monitor_status(&id);
    }
}

pub fn update_monitor_rects(rects: &[(String, i32, i32, u32, u32)]) {
    if let Ok(guard) = WALLPAPER_ENGINES.lock() {
        if let Some(ref map) = *guard {
            for (mon_id, x, y, w, h) in rects {
                if let Some(handle) = map.get(mon_id.trim()) {
                    if let Ok(mut r) = handle.target_rect.lock() {
                        *r = Some((*x, *y, *w, *h));
                    }
                    notify_engine_wake(&handle.wake_cv);
                    let raw = handle.hwnd_raw.load(Ordering::Acquire);
                    if raw != 0 {
                        unsafe {
                            let _ = PostMessageW(
                                Some(HWND(raw as *mut c_void)),
                                WM_ISLAND_RECT_UPDATE,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                }
            }
        }
    }
}

pub fn set_fullscreen_pause_state(pause_all: bool, paused_ids: &[String]) {
    let next_set: BTreeSet<String> = paused_ids
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    FULLSCREEN_PAUSE_ALL.store(pause_all, Ordering::Release);
    if let Ok(mut fs_guard) = FULLSCREEN_MONITOR_IDS.lock() {
        *fs_guard = Some(next_set.clone());
    }

    if let Ok(guard) = WALLPAPER_ENGINES.lock() {
        if let Some(ref map) = *guard {
            for (mon_id, handle) in map {
                let is_fs = pause_all || next_set.contains(mon_id);
                let prev = handle.fullscreen_paused.swap(is_fs, Ordering::Release);
                if prev != is_fs {
                    notify_engine_wake(&handle.wake_cv);
                }
            }
        }
    }
    if let Ok(mut st_guard) = WALLPAPER_STATUSES.lock() {
        if let Some(ref mut map) = *st_guard {
            for (mon_id, st) in map.iter_mut() {
                if st.active {
                    let is_fs = pause_all || next_set.contains(mon_id);
                    if is_fs {
                        st.playing = false;
                        if st.paused_reason.is_empty() {
                            st.paused_reason = "fullscreen".to_string();
                        }
                    } else if st.paused_reason == "fullscreen" {
                        st.playing = true;
                        st.paused_reason.clear();
                    }
                }
            }
        }
    }
}

#[allow(dead_code)]
pub fn set_fullscreen_monitor_ids(paused_ids: &[String]) {
    set_fullscreen_pause_state(false, paused_ids);
}

#[allow(dead_code)]
pub fn set_paused_for_fullscreen(paused: bool) {
    set_fullscreen_pause_state(paused, &[]);
}

pub fn reconcile_connected_monitors(connected_ids: &[String]) -> Vec<String> {
    let connected: BTreeSet<&str> = connected_ids
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    let to_stop: Vec<(String, WallpaperEngineHandle)> = if let Ok(mut guard) = WALLPAPER_ENGINES.lock() {
        if let Some(ref mut map) = *guard {
            let stale: Vec<String> = map
                .keys()
                .filter(|k| !connected.contains(k.as_str()))
                .cloned()
                .collect();
            let mut removed = Vec::new();
            for k in stale {
                if let Some(h) = map.remove(&k) {
                    removed.push((k, h));
                }
            }
            removed
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    let mut stopped_ids = Vec::with_capacity(to_stop.len());
    for (id, h) in to_stop {
        join_engine_handle(h);
        remove_monitor_status(&id);
        stopped_ids.push(id);
    }
    stopped_ids
}

#[allow(dead_code)]
pub fn get_wallpaper_status_for_monitor(monitor_id: &str) -> VideoWallpaperStatus {
    let trimmed = monitor_id.trim();
    if let Ok(guard) = WALLPAPER_STATUSES.lock() {
        if let Some(ref map) = *guard {
            if let Some(st) = map.get(trimmed) {
                return st.clone();
            }
        }
    }
    VideoWallpaperStatus {
        monitor_id: trimmed.to_string(),
        ..Default::default()
    }
}

pub fn get_all_wallpaper_statuses() -> Vec<VideoWallpaperStatus> {
    if let Ok(guard) = WALLPAPER_STATUSES.lock() {
        if let Some(ref map) = *guard {
            let mut items: Vec<VideoWallpaperStatus> = map.values().cloned().collect();
            items.sort_by_key(|s| (s.monitor_index, s.monitor_id.clone()));
            return items;
        }
    }
    Vec::new()
}

pub fn get_wallpaper_status() -> VideoWallpaperStatus {
    let all = get_all_wallpaper_statuses();
    if let Some(active_playing) = all.iter().find(|s| s.active && s.playing) {
        return active_playing.clone();
    }
    if let Some(active_any) = all.iter().find(|s| s.active) {
        return active_any.clone();
    }
    all.into_iter().next().unwrap_or_default()
}

#[cfg(test)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoPauseResumeReport {
    pub phase1_frames: u64,
    pub paused_frames_during_sleep: u64,
    pub phase2_frames: u64,
}

#[cfg(test)]
pub fn verify_pause_resume_offscreen(path: &Path) -> Result<VideoPauseResumeReport, String> {
    validate_video_file(path)?;
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let path_str = clean_windows_path_string(&abs);

    let _com = ComGuard::init_apartment()?;
    unsafe { MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET) }
        .map_err(|e| format!("MFStartup failed: {}", e))?;
    let _mf = MfGuard { active: true };

    let setup = setup_mf_media_engine(&path_str, None)?;
    let mut vid_w = 0u32;
    let mut vid_h = 0u32;
    let _ = unsafe { setup.engine.GetNativeVideoSize(Some(&mut vid_w), Some(&mut vid_h)) };
    let tex_w = if vid_w > 0 { vid_w } else { 1920 };
    let tex_h = if vid_h > 0 { vid_h } else { 1080 };

    let tex_desc = D3D11_TEXTURE2D_DESC {
        Width: tex_w,
        Height: tex_h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let mut tex_opt: Option<ID3D11Texture2D> = None;
    unsafe {
        setup
            .d3d_dev
            .CreateTexture2D(&tex_desc, None, Some(&mut tex_opt))
    }
    .map_err(|e| format!("CreateTexture2D(offscreen) failed: {}", e))?;
    let tex = tex_opt.ok_or_else(|| "Offscreen ID3D11Texture2D is null".to_string())?;
    let dst = RECT {
        left: 0,
        top: 0,
        right: tex_w as i32,
        bottom: tex_h as i32,
    };

    let _timer_guard = HighResTimerGuard::new(true);
    let mut last_pts: Option<i64> = None;
    let mut pump_for = |dur: Duration| -> u64 {
        let t0 = Instant::now();
        let mut count = 0u64;
        while t0.elapsed() < dur {
            pump_win32_messages();
            let mut drew = false;
            unsafe {
                if setup.engine.HasVideo().as_bool() {
                    if let Ok(pts) = setup.engine.OnVideoStreamTick() {
                        if pts >= 0 && last_pts != Some(pts) {
                            last_pts = Some(pts);
                            if setup.engine.TransferVideoFrame(&tex, None, &dst, None).is_ok() {
                                let _ = setup.d3d_ctx.Flush();
                                count += 1;
                                drew = true;
                            }
                        }
                    }
                }
            }
            if !drew {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        count
    };

    unsafe {
        setup
            .engine
            .Play()
            .map_err(|e| format!("Play 1 failed: {}", e))?;
    }
    let phase1_frames = pump_for(Duration::from_millis(1200));

    unsafe {
        setup
            .engine
            .Pause()
            .map_err(|e| format!("Pause failed: {}", e))?;
    }
    std::thread::sleep(Duration::from_millis(80));
    let paused_frames_during_sleep = pump_for(Duration::from_millis(600));

    unsafe {
        setup
            .engine
            .Play()
            .map_err(|e| format!("Play 2 failed: {}", e))?;
    }
    let phase2_frames = pump_for(Duration::from_millis(1200));

    drop(tex);
    drop(setup);

    Ok(VideoPauseResumeReport {
        phase1_frames,
        paused_frames_during_sleep,
        phase2_frames,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    static TEST_DECODER_LOCK: Mutex<()> = Mutex::new(());

    #[repr(C)]
    #[derive(Default)]
    struct ProcessMemoryCountersEx {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_usage: usize,
    }

    #[link(name = "psapi")]
    unsafe extern "system" {
        fn GetProcessMemoryInfo(
            process: HANDLE,
            ppsmemcounters: *mut ProcessMemoryCountersEx,
            cb: u32,
        ) -> BOOL;
    }

    fn filetime_to_100ns(ft: FILETIME) -> u64 {
        ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
    }

    fn sample_process_cpu_ms_and_private_bytes() -> (f64, u64) {
        unsafe {
            let hproc = GetCurrentProcess();
            let mut creation = FILETIME::default();
            let mut exit = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            let cpu_ms = if GetProcessTimes(
                hproc,
                &mut creation,
                &mut exit,
                &mut kernel,
                &mut user,
            )
            .is_ok()
            {
                let total_100ns = filetime_to_100ns(kernel).saturating_add(filetime_to_100ns(user));
                (total_100ns as f64) / 10_000.0
            } else {
                0.0
            };

            let mut pmc = ProcessMemoryCountersEx {
                cb: std::mem::size_of::<ProcessMemoryCountersEx>() as u32,
                ..Default::default()
            };
            let priv_bytes = if GetProcessMemoryInfo(
                hproc,
                &mut pmc,
                std::mem::size_of::<ProcessMemoryCountersEx>() as u32,
            )
            .as_bool()
            {
                pmc.private_usage as u64
            } else {
                0
            };
            (cpu_ms, priv_bytes)
        }
    }

    #[derive(Debug, Clone)]
    struct IntervalStats {
        #[allow(dead_code)]
        frames: u64,
        fps: f64,
        avg_ms: f64,
        p95_ms: f64,
        max_ms: f64,
    }

    fn summarize_intervals(intervals_ms: &[f64], frames: u64, elapsed_ms: f64) -> IntervalStats {
        let fps = if elapsed_ms > 0.0 {
            (frames as f64) * 1000.0 / elapsed_ms
        } else {
            0.0
        };
        let avg_ms = if !intervals_ms.is_empty() {
            intervals_ms.iter().sum::<f64>() / (intervals_ms.len() as f64)
        } else {
            0.0
        };
        let max_ms = intervals_ms.iter().copied().fold(0.0f64, f64::max);
        let p95_ms = if !intervals_ms.is_empty() {
            let mut sorted = intervals_ms.to_vec();
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let idx = ((sorted.len() as f64) * 0.95).floor() as usize;
            sorted[idx.min(sorted.len() - 1)]
        } else {
            0.0
        };
        IntervalStats {
            frames,
            fps,
            avg_ms,
            p95_ms,
            max_ms,
        }
    }

    struct OffscreenSharedConsumer {
        paused: Arc<AtomicBool>,
        stop: Arc<AtomicBool>,
        frames_presented: Arc<AtomicU64>,
        intervals_ms: Arc<Mutex<Vec<f64>>>,
        core: Arc<SharedDecoderCore>,
        join: Option<JoinHandle<()>>,
    }

    impl OffscreenSharedConsumer {
        fn start(
            path: &Path,
            out_w: u32,
            out_h: u32,
            fit_mode: WallpaperFitMode,
        ) -> Result<Self, String> {
            let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
            let path_str = clean_windows_path_string(&abs);
            let paused = Arc::new(AtomicBool::new(false));
            let stop = Arc::new(AtomicBool::new(false));
            let frames_presented = Arc::new(AtomicU64::new(0));
            let intervals_ms = Arc::new(Mutex::new(Vec::with_capacity(512)));
            let (ready_tx, ready_rx) =
                mpsc::sync_channel::<Result<Arc<SharedDecoderCore>, String>>(1);

            let paused_t = Arc::clone(&paused);
            let stop_t = Arc::clone(&stop);
            let frames_t = Arc::clone(&frames_presented);
            let intervals_t = Arc::clone(&intervals_ms);

            let join = std::thread::Builder::new()
                .name("island-offscreen-shared-consumer".to_string())
                .spawn(move || {
                    let res: Result<(), String> = (|| {
                        let _com = ComGuard::init_multithreaded()?;
                        let decoder = SharedVideoDecoder::acquire(&path_str, Some(&stop_t))?;
                        let dev = decoder.shared_device();
                        let tex_desc = D3D11_TEXTURE2D_DESC {
                            Width: out_w,
                            Height: out_h,
                            MipLevels: 1,
                            ArraySize: 1,
                            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            SampleDesc: DXGI_SAMPLE_DESC {
                                Count: 1,
                                Quality: 0,
                            },
                            Usage: D3D11_USAGE_DEFAULT,
                            BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                            CPUAccessFlags: 0,
                            MiscFlags: 0,
                        };
                        let mut target_opt: Option<ID3D11Texture2D> = None;
                        unsafe { dev.device.CreateTexture2D(&tex_desc, None, Some(&mut target_opt)) }
                            .map_err(|e| format!("CreateTexture2D(offscreen target) failed: {}", e))?;
                        let target_tex = target_opt
                            .ok_or_else(|| "Offscreen target texture is null".to_string())?;
                        let mut blitter = MonitorBlitter::new(
                            dev,
                            decoder.native_size,
                            (out_w, out_h),
                            fit_mode,
                            &decoder.textures,
                        )?;

                        let mut lease = ConsumerLease::new(&decoder);
                        let mut startup_confirmed = false;
                        let mut last_seq: u64 = 0;
                        let mut last_present_at: Option<Instant> = None;
                        let mut was_paused = false;
                        let first_deadline = Instant::now() + Duration::from_secs(4);

                        while !stop_t.load(Ordering::Acquire) {
                            let is_paused = paused_t.load(Ordering::Acquire);
                            if is_paused && startup_confirmed {
                                lease.set_active(false);
                                was_paused = true;
                                std::thread::sleep(Duration::from_millis(40));
                                continue;
                            }
                            lease.set_active(true);

                            let (cur_seq, read_idx, cur_loop_count, capture_tail, first_ready, fatal_opt) = {
                                let st = decoder.state.lock().unwrap_or_else(|e| e.into_inner());
                                let guard = if st.frame_seq == last_seq
                                    && st.fatal_error.is_none()
                                    && !st.stop
                                    && !stop_t.load(Ordering::Acquire)
                                {
                                    let (g, _) = decoder
                                        .cv
                                        .wait_timeout_while(st, Duration::from_millis(16), |s| {
                                            s.frame_seq == last_seq
                                                && s.fatal_error.is_none()
                                                && !s.stop
                                                && !stop_t.load(Ordering::Acquire)
                                        })
                                        .unwrap_or_else(|e| e.into_inner());
                                    g
                                } else {
                                    st
                                };
                                (
                                    guard.frame_seq,
                                    guard.published_idx,
                                    guard.loop_count,
                                    capture_loop_tail(guard.last_pts, guard.duration_secs),
                                    guard.first_frame_ready,
                                    guard.fatal_error.clone(),
                                )
                            };

                            if let Some(err) = fatal_opt {
                                return Err(err);
                            }

                            if first_ready && cur_seq != last_seq {
                                if was_paused {
                                    blitter.reset_after_pause(cur_loop_count);
                                }
                                {
                                    let _slot_r = decoder.slot_locks[read_idx]
                                        .read()
                                        .unwrap_or_else(|e| e.into_inner());
                                    decoder.shared_device().with_context(|_, ctx| {
                                        blitter.blit_locked(
                                            ctx,
                                            &decoder.textures[read_idx],
                                            read_idx,
                                            &target_tex,
                                            cur_loop_count,
                                            capture_tail,
                                        )?;
                                        unsafe { ctx.Flush(); }
                                        Ok::<(), String>(())
                                    })?;
                                }
                                let now = Instant::now();
                                if was_paused {
                                    was_paused = false;
                                } else if let Some(prev_t) = last_present_at {
                                    let dt = (now - prev_t).as_secs_f64() * 1000.0;
                                    if let Ok(mut ivs) = intervals_t.lock() {
                                        ivs.push(dt);
                                    }
                                }
                                last_present_at = Some(now);
                                last_seq = cur_seq;
                                frames_t.fetch_add(1, Ordering::AcqRel);
                                if !startup_confirmed {
                                    startup_confirmed = true;
                                    let _ = ready_tx.send(Ok(Arc::clone(&decoder.core)));
                                }
                            }

                            if !startup_confirmed && Instant::now() >= first_deadline {
                                return Err("Offscreen shared consumer first-frame timeout".into());
                            }
                        }
                        Ok(())
                    })();
                    if let Err(err) = res {
                        let _ = ready_tx.send(Err(err));
                    }
                })
                .map_err(|e| format!("Failed to spawn offscreen shared consumer: {}", e))?;

            let core = match ready_rx.recv_timeout(Duration::from_secs(6)) {
                Ok(Ok(c)) => c,
                Ok(Err(err)) => {
                    stop.store(true, Ordering::Release);
                    let _ = join.join();
                    return Err(err);
                }
                Err(_) => {
                    stop.store(true, Ordering::Release);
                    let _ = join.join();
                    return Err("Timeout waiting for offscreen shared consumer startup".into());
                }
            };

            Ok(Self {
                paused,
                stop,
                frames_presented,
                intervals_ms,
                core,
                join: Some(join),
            })
        }

        fn set_paused(&self, want: bool) {
            self.paused.store(want, Ordering::Release);
        }

        fn frames(&self) -> u64 {
            self.frames_presented.load(Ordering::Acquire)
        }

        fn clear_metrics(&self) {
            self.frames_presented.store(0, Ordering::Release);
            if let Ok(mut ivs) = self.intervals_ms.lock() {
                ivs.clear();
            }
        }

        fn snapshot_intervals(&self) -> Vec<f64> {
            self.intervals_ms
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default()
        }
    }

    impl Drop for OffscreenSharedConsumer {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            if let Some(j) = self.join.take() {
                let _ = j.join();
            }
        }
    }

    fn resolve_sample_user_video(filename: &str) -> Option<PathBuf> {
        if let Ok(env_p) = std::env::var("ISLAND_TEST_VIDEO_PATH") {
            let p = PathBuf::from(env_p);
            if p.is_file() {
                return Some(p);
            }
        }
        let repo_parent_vid = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("video")
            .join(filename);
        if repo_parent_vid.is_file() {
            return Some(repo_parent_vid);
        }
        None
    }

    #[test]
    #[ignore = "Briefly toggles the real Explorer icon list and restores its original state"]
    fn live_desktop_icons_visibility_roundtrip() {
        let original = desktop_icons_visible().expect("Explorer desktop must exist");
        println!("EXPLORER_ICONS original_visible={}", original);
        struct Restore(bool);
        impl Drop for Restore { fn drop(&mut self) { let _ = set_desktop_icons_visible(self.0); } }
        let _restore = Restore(original);
        assert_eq!(set_desktop_icons_visible(!original).unwrap(), !original);
        assert_eq!(desktop_icons_visible().unwrap(), !original);
        assert_eq!(set_desktop_icons_visible(original).unwrap(), original);
    }

    #[test]
    fn wallpaper_reparent_style_is_child_without_popup() {
        let style = desktop_child_style(WS_POPUP.0 | 0x10000000);
        assert_eq!(style & WS_POPUP.0, 0);
        assert_ne!(style & WS_CHILD.0, 0);
        assert_ne!(style & 0x10000000, 0);
    }

    #[test]
    fn wallpaper_display_off_pauses_and_resumes_cleanly() {
        struct ResetDisplayOff(bool);
        impl Drop for ResetDisplayOff {
            fn drop(&mut self) {
                set_display_power_off(self.0);
            }
        }
        let orig = DISPLAY_POWER_OFF.load(Ordering::Acquire);
        let _reset = ResetDisplayOff(orig);

        let fs = AtomicBool::new(false);
        let wnd = HostWndState {
            session_locked: AtomicBool::new(false),
            power_suspended: AtomicBool::new(false),
            power_dirty: AtomicBool::new(false),
            needs_resize: AtomicBool::new(false),
            needs_reattach: AtomicBool::new(false),
            taskbar_created_msg: 0,
        };

        set_display_power_off(false);
        assert_eq!(compute_pause_reason(&fs, &wnd, false, false), "");

        set_display_power_off(true);
        assert_eq!(compute_pause_reason(&fs, &wnd, false, false), "display_off");

        set_display_power_off(false);
        assert_eq!(compute_pause_reason(&fs, &wnd, false, false), "");
    }

    #[test]
    fn transfer_loop_aborts_on_device_removed_or_error_threshold() {
        assert!(!should_abort_transfer_loop(false, 0));
        assert!(!should_abort_transfer_loop(false, MAX_CONSECUTIVE_TRANSFER_ERRORS - 1));
        assert!(should_abort_transfer_loop(false, MAX_CONSECUTIVE_TRANSFER_ERRORS));
        assert!(should_abort_transfer_loop(true, 1));
        assert!(should_abort_transfer_loop(true, 0));
    }

    #[test]
    #[ignore = "Temporarily displays an owned 640x360 video surface behind desktop icons"]
    fn live_desktop_video_first_frame_and_child_host() {
        let _test_guard = TEST_DECODER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        struct StopOwned;
        impl Drop for StopOwned {
            fn drop(&mut self) { set_fullscreen_monitor_ids(&[]); stop_video_wallpaper_for_monitor("TEST:T040"); }
        }
        let _stop = StopOwned;
        let sample = resolve_sample_user_video("rữnganh.mp4").expect("Missing test video");
        let status = start_video_wallpaper_for_monitor("TEST:T040", &sample,
            0, 0, 640, 360, 0, WallpaperFitMode::Fit, "source_video", false)
            .expect("Desktop player must present its first frame before returning success");
        assert!(status.active);
        let hwnd = WALLPAPER_ENGINES.lock().unwrap().as_ref().unwrap()["TEST:T040"]
            .hwnd_raw.load(Ordering::Acquire);
        assert_ne!(hwnd, 0);
        let style = unsafe { GetWindowLongPtrW(HWND(hwnd as *mut c_void), GWL_STYLE) } as u32;
        assert_ne!(style & WS_CHILD.0, 0);
        assert_eq!(style & WS_POPUP.0, 0);
        let parent = unsafe { windows::Win32::UI::WindowsAndMessaging::GetParent(HWND(hwnd as *mut c_void)) }.unwrap();
        assert!(!parent.0.is_null());
        std::thread::sleep(Duration::from_millis(2400));
        let status = get_wallpaper_status_for_monitor("TEST:T040");
        assert!(status.active, "{:?}", status);
        assert!(status.frames_presented >= 60, "{:?}", status);
        set_fullscreen_monitor_ids(&["TEST:T040".to_string()]);
        std::thread::sleep(Duration::from_millis(350));
        let paused = get_wallpaper_status_for_monitor("TEST:T040");
        assert!(!paused.playing);
        assert_eq!(paused.paused_reason, "fullscreen");
        std::thread::sleep(Duration::from_millis(400));
        let still = get_wallpaper_status_for_monitor("TEST:T040");
        assert_eq!(paused.frames_presented, still.frames_presented, "No frames should be decoded/presented while covered");
        set_fullscreen_monitor_ids(&[]);
        // Public frame statistics publish every 60 frames, not on every frame.
        let deadline = Instant::now() + Duration::from_secs(4);
        let resumed = loop {
            let current = get_wallpaper_status_for_monitor("TEST:T040");
            if current.frames_presented > still.frames_presented + 5 || Instant::now() >= deadline { break current; }
            std::thread::sleep(Duration::from_millis(100));
        };
        assert!(resumed.playing, "{:?}", resumed);
        assert!(resumed.frames_presented > still.frames_presented + 5, "{:?}", resumed);
        println!("LIVE_PAUSE_RESUME paused_frames={} resumed_frames={}", still.frames_presented, resumed.frames_presented);
        println!("LIVE_DESKTOP_VIDEO frames={} parent={} style=0x{:X}", status.frames_presented, parent.0 as isize, style);
    }

    #[test]
    fn fit_mode_parse_and_dwpos_mapping() {
        assert_eq!(WallpaperFitMode::parse_str(None), WallpaperFitMode::Fill);
        assert_eq!(WallpaperFitMode::parse_str(Some("fit")), WallpaperFitMode::Fit);
        assert_eq!(WallpaperFitMode::parse_str(Some(" FIT ")), WallpaperFitMode::Fit);
        assert_eq!(WallpaperFitMode::parse_str(Some("invalid")), WallpaperFitMode::Fill);
        assert_eq!(WallpaperFitMode::Fill.to_dwpos(), DWPOS_FILL);
        assert_eq!(WallpaperFitMode::Fit.to_dwpos(), DWPOS_FIT);
    }

    #[test]
    #[ignore = "Displays two owned test surfaces briefly; verifies shared GPU, shared decoder and independent pause"]
    fn live_two_players_shared_gpu_independent_pause_and_release() {
        let _test_guard = TEST_DECODER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        struct StopOwned;
        impl Drop for StopOwned {
            fn drop(&mut self) {
                set_fullscreen_monitor_ids(&[]);
                stop_video_wallpaper_for_monitor("TEST:T044:A");
                stop_video_wallpaper_for_monitor("TEST:T044:B");
            }
        }
        let _stop = StopOwned;
        stop_video_wallpaper();
        let _com = ComGuard::init_apartment().unwrap();
        let device = shared_video_device().unwrap();
        let sample = resolve_sample_user_video("rữnganh.mp4")
            .or_else(|| resolve_sample_user_video("giranime.mp4"))
            .expect("Missing test video");
        for (id, x) in [("TEST:T044:A", 0), ("TEST:T044:B", 640)] {
            start_video_wallpaper_for_monitor(id, &sample, x, 0, 640, 360, 0,
                WallpaperFitMode::Fit, "source_video", false).unwrap();
        }
        assert_eq!(active_shared_decoder_count(), 1, "Both monitors must share one SharedVideoDecoder");
        // MonitorBlitter accesses SharedVideoDevice through decoder.shared_device(), so
        // strong_count(&device) == 2 (test + single SharedVideoDecoder) while both share it.
        assert_eq!(Arc::strong_count(&device), 2, "Test + single SharedVideoDecoder must share the device");
        std::thread::sleep(Duration::from_millis(2600));
        let a = get_wallpaper_status_for_monitor("TEST:T044:A");
        let b = get_wallpaper_status_for_monitor("TEST:T044:B");
        assert!(a.frames_presented >= 60 && b.frames_presented >= 60, "{a:?} {b:?}");
        assert!(a.decoder_info.contains("[shared-decoder"), "{a:?}");
        assert!(b.decoder_info.contains("[shared-decoder"), "{b:?}");
        set_fullscreen_monitor_ids(&["TEST:T044:A".to_string()]);
        std::thread::sleep(Duration::from_millis(350));
        let paused = get_wallpaper_status_for_monitor("TEST:T044:A");
        assert_eq!(paused.paused_reason, "fullscreen");
        std::thread::sleep(Duration::from_millis(2600));
        assert_eq!(get_wallpaper_status_for_monitor("TEST:T044:A").frames_presented, paused.frames_presented);
        let continuing = get_wallpaper_status_for_monitor("TEST:T044:B");
        assert!(continuing.playing && continuing.frames_presented > b.frames_presented);
        stop_video_wallpaper_for_monitor("TEST:T044:A");
        assert_eq!(active_shared_decoder_count(), 1);
        assert_eq!(Arc::strong_count(&device), 2);
        std::thread::sleep(Duration::from_millis(2400));
        let final_b = get_wallpaper_status_for_monitor("TEST:T044:B");
        assert!(final_b.frames_presented > continuing.frames_presented);
        stop_video_wallpaper_for_monitor("TEST:T044:B");
        assert_eq!(active_shared_decoder_count(), 0);
        assert_eq!(Arc::strong_count(&device), 1, "Last player must release its shared device");
        println!("SHARED_GPU_LIVE a_frames={} b_frames={} b_final={} a_avg_ms={:.2} b_avg_ms={:.2}",
            a.frames_presented, b.frames_presented, final_b.frames_presented,
            a.avg_frame_interval_ms, b.avg_frame_interval_ms);
    }

    #[test]
    fn validate_static_image_accepts_real_jpeg_and_rejects_corrupt_files() {
        let real_jpg = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("src")
            .join("themes")
            .join("rung_xanh")
            .join("bg.jpg");
        assert!(validate_static_image_file(&real_jpg).is_ok());

        let tmp = std::env::temp_dir().join(format!("island_fake_wall_{}.jpg", std::process::id()));
        std::fs::write(&tmp, b"NOT_A_REAL_JPEG_HEADER_123456").unwrap();
        assert!(validate_static_image_file(&tmp).is_err());
        let _ = std::fs::remove_file(&tmp);

        let missing = std::env::temp_dir().join("island_nonexistent_wallpaper_99999.jpg");
        assert!(validate_static_image_file(&missing).is_err());
    }

    #[test]
    fn validate_video_file_checks_existence_extension_and_magic_header() {
        let missing = std::env::temp_dir().join("island_nonexistent_video_99999.mp4");
        assert!(validate_video_file(&missing).is_err());

        let fake_mp4 = std::env::temp_dir().join(format!("island_fake_vid_{}.mp4", std::process::id()));
        std::fs::write(&fake_mp4, [0u8; 128]).unwrap();
        assert!(validate_video_file(&fake_mp4).is_err());
        let _ = std::fs::remove_file(&fake_mp4);

        let tiny_mp4 = std::env::temp_dir().join(format!("island_tiny_vid_{}.mp4", std::process::id()));
        std::fs::write(&tiny_mp4, b"1234ftypisom").unwrap();
        assert!(validate_video_file(&tiny_mp4).is_err());
        let _ = std::fs::remove_file(&tiny_mp4);

        let bad_ext = std::env::temp_dir().join(format!("island_bad_ext_{}.txt", std::process::id()));
        std::fs::write(&bad_ext, [0xAAu8; 128]).unwrap();
        assert!(validate_video_file(&bad_ext).is_err());
        let _ = std::fs::remove_file(&bad_ext);

        if let Some(real_vid) = resolve_sample_user_video("rữnganh.mp4") {
            assert!(validate_video_file(&real_vid).is_ok());
        }
    }

    #[test]
    fn video_fit_rect_computation_fill_and_fit() {
        let (src_fill, dst_fill) = compute_video_fit_rects(1920, 1080, 2560, 1080, WallpaperFitMode::Fill);
        assert!(src_fill.is_some());
        assert_eq!(dst_fill.right, 2560);
        assert_eq!(dst_fill.bottom, 1080);

        let (src_fit, dst_fit) = compute_video_fit_rects(1920, 1080, 2560, 1080, WallpaperFitMode::Fit);
        assert!(src_fit.is_none());
        assert!(dst_fit.left > 0);
        assert_eq!(dst_fit.right - dst_fit.left, 1920);
    }

    #[test]
    fn loop_seam_blend_advances_immediately_and_finishes_without_holding_video() {
        assert_eq!(loop_seam_alpha(Duration::ZERO), 0.25);
        assert_eq!(loop_seam_alpha(Duration::from_millis(80)), 0.625);
        assert_eq!(loop_seam_alpha(Duration::from_millis(160)), 1.0);
        assert_eq!(loop_seam_alpha(Duration::from_secs(1)), 1.0);
        assert!(!capture_loop_tail(Some(10_000_000), 8.0));
        assert!(capture_loop_tail(Some(76_000_000), 8.0));
        assert!(!capture_loop_tail(None, 8.0));
        assert!(!capture_loop_tail(Some(79_000_000), f64::NAN));
        assert!(!capture_loop_tail(Some(79_000_000), 0.0));
        assert!(!capture_loop_tail(Some(1_000_000), 0.1));
    }

    #[test]
    fn paused_consumer_discards_old_loop_snapshot_before_resuming_midclip() {
        let mut blitter = MonitorBlitter {
            native_size: (1920, 1080), fit_mode: WallpaperFitMode::Fill,
            vp_state: None, seam_vp: None, seam_cache: None,
            seam_cache_ready: true, seam_started: Some(Instant::now()), last_loop_count: 1,
        };
        blitter.reset_after_pause(4);
        assert!(!blitter.seam_cache_ready);
        assert!(blitter.seam_started.is_none());
        assert_eq!(blitter.last_loop_count, 4);
    }

    #[test]
    #[ignore = "Offscreen real video, GPU readback and loop seam blend (no desktop window)"]
    fn offscreen_real_video_loop_blend_reduces_source_jump() {
        use windows::Win32::Graphics::Direct3D11::{D3D11_CPU_ACCESS_READ, D3D11_MAP_READ,
            D3D11_MAPPED_SUBRESOURCE, D3D11_USAGE_STAGING};
        fn pixels(ctx: &ID3D11DeviceContext, tex: &ID3D11Texture2D,
            staging: &ID3D11Texture2D, size: (u32, u32)) -> Vec<u8> {
            unsafe {
                ctx.CopyResource(staging, tex);
                let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                ctx.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).unwrap();
                let mut result = Vec::new();
                // Sparse readback measures real RGB without copying full-size images to CPU.
                for y in (0..size.1 as usize).step_by(12) {
                    for x in (0..size.0 as usize).step_by(12) {
                        let ptr = (mapped.pData as *const u8).add(y * mapped.RowPitch as usize + x * 4);
                        result.extend_from_slice(std::slice::from_raw_parts(ptr, 3));
                    }
                }
                ctx.Unmap(staging, 0);
                result
            }
        }
        fn difference(a: &[u8], b: &[u8]) -> f64 {
            a.iter().zip(b).map(|(a,b)| (*a as f64 - *b as f64).abs()).sum::<f64>() / a.len() as f64
        }
        let path = resolve_sample_user_video("135.mp4").unwrap();
        let _com = ComGuard::init_apartment().unwrap();
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET) }.unwrap();
        let _mf = MfGuard { active: true };
        let setup = setup_mf_media_engine(&clean_windows_path_string(&path), None).unwrap();
        let device = shared_video_device().unwrap();
        let (mut w, mut h) = (0, 0);
        unsafe { setup.engine.GetNativeVideoSize(Some(&mut w), Some(&mut h)) }.unwrap();
        let mut desc = D3D11_TEXTURE2D_DESC {
            Width: w, Height: h, MipLevels: 1, ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            ..Default::default()
        };
        let make = |desc: &D3D11_TEXTURE2D_DESC| {
            let mut tex = None;
            unsafe { device.device.CreateTexture2D(desc, None, Some(&mut tex)) }.unwrap();
            tex.unwrap()
        };
        let textures = [make(&desc), make(&desc)];
        let output = make(&desc);
        desc.Usage = D3D11_USAGE_STAGING;
        desc.BindFlags = 0;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let staging = make(&desc);
        let mut blitter = MonitorBlitter::new(&device, (w,h), (w,h), WallpaperFitMode::Fill, &textures).unwrap();
        assert!(blitter.seam_cache.is_some(), "This hardware must expose stream alpha for this opt-in test");
        let duration = unsafe { setup.engine.GetDuration() };
        assert!(duration.is_finite() && duration > 0.0);
        let _timer = HighResTimerGuard::new(true);
        unsafe { setup.engine.Play() }.unwrap();
        let start = Instant::now();
        let mut last_pts = None;
        let mut loops = 0;
        let mut frames = 0;
        let mut measured = false;
        let dst = RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 };
        while start.elapsed().as_secs_f64() < duration + 0.8 {
            pump_win32_messages();
            if let Ok(pts) = unsafe { setup.engine.OnVideoStreamTick() } {
                if pts >= 0 && last_pts != Some(pts) {
                    let wrapped = last_pts.is_some_and(|p| pts + 1_000_000 < p);
                    if wrapped { loops += 1; }
                    last_pts = Some(pts);
                    device.with_context(|_, ctx| {
                        unsafe { setup.engine.TransferVideoFrame(&textures[0], None, &dst, None) }.unwrap();
                        blitter.blit_locked(ctx, &textures[0], 0, &output, loops,
                            capture_loop_tail(Some(pts), duration)).unwrap();
                        if wrapped {
                            assert!(blitter.seam_vp.is_some(), "GPU blend must succeed, not silently fall back");
                            let tail = pixels(ctx, &blitter.seam_cache.as_ref().unwrap().0, &staging, (w,h));
                            let raw = pixels(ctx, &textures[0], &staging, (w,h));
                            let blended = pixels(ctx, &output, &staging, (w,h));
                            let raw_jump = difference(&tail, &raw);
                            let blended_jump = difference(&tail, &blended);
                            println!("REAL_LOOP_BLEND raw_jump={raw_jump:.3} blended_jump={blended_jump:.3} ratio={:.3} duration={duration:.3}", blended_jump/raw_jump);
                            assert!(raw_jump > 1.0, "Fixture must contain a visible source discontinuity");
                            assert!(blended_jump > raw_jump * 0.10 && blended_jump < raw_jump * 0.45);
                            measured = true;
                        }
                    });
                    frames += 1;
                }
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        println!("REAL_LOOP_BLEND frames={frames} loops={loops} elapsed={:.3}", start.elapsed().as_secs_f64());
        assert!(measured && loops >= 1);
        assert!(blitter.seam_started.is_none(), "Blend must finish while decoding continues");
        // Simulate a driver without optional stream-alpha support: native copy stays exact.
        blitter.seam_vp = None;
        blitter.seam_cache = None;
        device.with_context(|_, ctx| {
            blitter.blit_locked(ctx, &textures[0], 0, &output, loops + 1, true).unwrap();
            let raw = pixels(ctx, &textures[0], &staging, (w,h));
            let native = pixels(ctx, &output, &staging, (w,h));
            assert_eq!(raw, native, "Unsupported blend must preserve native frame output");
        });
    }

    #[test]
    #[ignore = "Offscreen D3D11 video processor capability probe"]
    fn probe_offscreen_loop_blend_capabilities() {
        let _com = ComGuard::init_multithreaded().unwrap();
        let path = resolve_sample_user_video("135.mp4").unwrap();
        let decoder = SharedVideoDecoder::acquire(&clean_windows_path_string(&path), None).unwrap();
        let vp = MonitorBlitter::build_vp_state(decoder.shared_device(), &decoder.textures,
            decoder.native_size, decoder.native_size, WallpaperFitMode::Fill).unwrap();
        let mut caps = windows::Win32::Graphics::Direct3D11::D3D11_VIDEO_PROCESSOR_CAPS::default();
        unsafe { vp.vp_enum.GetVideoProcessorCaps(&mut caps) }.unwrap();
        println!("LOOP_BLEND_CAPS={caps:?}");
    }

    #[test]
    fn offscreen_mf_d3d11_video_decode_loop_pause_switch_and_unicode_path() {
        let Some(sample) = resolve_sample_user_video("rữnganh.mp4") else {
            println!("SKIP_OFFSCREEN_MF_TEST: no user test video available");
            return;
        };

        // 1. Decode 9.2s across 8.0s loop seam at native 30fps
        let bench = benchmark_video_decode_offscreen(&sample, 9.2)
            .expect("Offscreen Media Foundation + D3D11 decode should succeed");
        println!(
            "OFFSCREEN_MF_BENCH={}",
            serde_json::to_string(&bench).unwrap_or_default()
        );
        assert!(bench.frames_presented >= 210, "frames={}", bench.frames_presented);
        assert!(bench.loop_count >= 1, "loop_count={}", bench.loop_count);
        assert!(
            bench.avg_frame_interval_ms >= 22.0 && bench.avg_frame_interval_ms <= 45.0,
            "avg_ms={:.2}",
            bench.avg_frame_interval_ms
        );

        // 2. Pause / Resume verification
        let pr = verify_pause_resume_offscreen(&sample).expect("pause/resume test must succeed");
        println!("PAUSE_RESUME_REPORT={:?}", pr);
        assert!(pr.phase1_frames >= 20, "phase1={}", pr.phase1_frames);
        assert_eq!(pr.paused_frames_during_sleep, 0, "paused must freeze new frames");
        assert!(pr.phase2_frames >= 20, "phase2={}", pr.phase2_frames);

        // 3. Switch to goku.mp4 and robot.mp4 cleanly
        for other in ["goku.mp4", "robot.mp4"] {
            if let Some(op) = resolve_sample_user_video(other) {
                let sw = benchmark_video_decode_offscreen(&op, 1.5)
                    .unwrap_or_else(|e| panic!("Switch to {} failed: {}", other, e));
                assert!(sw.frames_presented >= 25, "{} frames={}", other, sw.frames_presented);
            }
        }

        // 4. Unicode accented + spaces path AND Unicode + spaces + '#' path, verifying handle release
        let uni_plain_dir = std::env::temp_dir().join(format!(
            "Thư mục video Island ({})",
            std::process::id()
        ));
        std::fs::create_dir_all(&uni_plain_dir).unwrap();
        let uni_plain_file = uni_plain_dir.join("Rừng xanh 1080p (thử nghiệm).mp4");
        std::fs::copy(&sample, &uni_plain_file).unwrap();
        let uni_plain_bench = benchmark_video_decode_offscreen(&uni_plain_file, 1.2)
            .expect("Unicode/space path decode must succeed");
        assert!(uni_plain_bench.frames_presented >= 20);
        std::fs::remove_file(&uni_plain_file)
            .expect("Plain unicode video file handle must be released after drop");
        let _ = std::fs::remove_dir_all(&uni_plain_dir);

        let uni_dir = std::env::temp_dir().join(format!(
            "Thư mục video Island #1 ({})",
            std::process::id()
        ));
        std::fs::create_dir_all(&uni_dir).unwrap();
        let uni_file = uni_dir.join("Rừng xanh 1080p (thử nghiệm).mp4");
        std::fs::copy(&sample, &uni_file).unwrap();
        let uni_bench = benchmark_video_decode_offscreen(&uni_file, 1.2)
            .expect("Unicode/space/# path decode must succeed");
        assert!(uni_bench.frames_presented >= 20);
        // Verify handle was released cleanly by deleting right after drop
        std::fs::remove_file(&uni_file).expect("Video file handle must be released after drop");
        let _ = std::fs::remove_dir_all(&uni_dir);
    }

    #[test]
    #[ignore]
    fn measure_real_video_playback_resources() {
        let sample = resolve_sample_user_video("rữnganh.mp4")
            .expect("Missing sample video for resource measurement");
        let secs = std::env::var("ISLAND_BENCH_SECS")
            .ok()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .unwrap_or(14.0)
            .clamp(5.0, 60.0);
        let bench = benchmark_video_decode_offscreen(&sample, secs)
            .expect("Real video hardware decode measurement must succeed");
        println!(
            "REAL_VIDEO_RESOURCE_BENCH={}",
            serde_json::to_string(&bench).unwrap_or_default()
        );
        let min_frames = (secs * 25.0).round() as u64;
        assert!(bench.frames_presented >= min_frames, "frames={}", bench.frames_presented);
    }

    #[test]
    fn negative_coordinate_desktop_origin_calculation() {
        assert_eq!(compute_relative_desktop_origin(-1920, 0, -1920, 0), (0, 0));
        assert_eq!(compute_relative_desktop_origin(0, 0, -1920, -240), (1920, 240));
        assert_eq!(compute_relative_desktop_origin(1920, -1080, -1920, -1080), (3840, 0));
    }

    #[test]
    fn portrait_monitor_fill_and_fit_rects() {
        let (src_fill, dst_fill) = compute_video_fit_rects(1920, 1080, 1080, 1920, WallpaperFitMode::Fill);
        assert!(src_fill.is_some());
        assert_eq!((dst_fill.left, dst_fill.top, dst_fill.right, dst_fill.bottom), (0, 0, 1080, 1920));

        let (src_fit, dst_fit) = compute_video_fit_rects(1920, 1080, 1080, 1920, WallpaperFitMode::Fit);
        assert!(src_fit.is_none());
        assert_eq!(dst_fit.left, 0);
        assert_eq!(dst_fit.right, 1080);
        assert!(dst_fit.top > 0 && dst_fit.bottom < 1920);
        assert_eq!(dst_fit.bottom - dst_fit.top, 608);
    }

    #[test]
    fn per_monitor_fullscreen_pause_and_disconnect_reconcile_state() {
        let _test_guard = TEST_DECODER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        stop_video_wallpaper();
        let make_dummy = |id: &str, idx: usize| {
            let fs = Arc::new(AtomicBool::new(false));
            if let Ok(mut g) = WALLPAPER_ENGINES.lock() {
                g.get_or_insert_with(HashMap::new).insert(
                    id.to_string(),
                    WallpaperEngineHandle {
                        stop_flag: Arc::new(AtomicBool::new(false)),
                        hwnd_raw: Arc::new(AtomicIsize::new(0)),
                        fullscreen_paused: Arc::clone(&fs),
                        wake_cv: Arc::new((Mutex::new(0), Condvar::new())),
                        target_rect: Arc::new(Mutex::new(None)),
                        done_signal: Arc::new((Mutex::new(true), Condvar::new())),
                        join_handle: None,
                    },
                );
            }
            update_monitor_status(
                id,
                VideoWallpaperStatus {
                    active: true,
                    playing: true,
                    monitor_id: id.to_string(),
                    monitor_index: idx,
                    ..Default::default()
                },
            );
            fs
        };

        let fs1 = make_dummy("MON:A", 0);
        let fs2 = make_dummy("MON:B", 1);
        let fs3 = make_dummy("MON:C", 2);

        set_fullscreen_monitor_ids(&["MON:B".to_string()]);
        assert!(!fs1.load(Ordering::Acquire));
        assert!(fs2.load(Ordering::Acquire));
        assert!(!fs3.load(Ordering::Acquire));
        assert!(get_wallpaper_status_for_monitor("MON:A").playing);
        assert!(!get_wallpaper_status_for_monitor("MON:B").playing);
        assert_eq!(get_wallpaper_status_for_monitor("MON:B").paused_reason, "fullscreen");
        assert!(get_wallpaper_status_for_monitor("MON:C").playing);

        let stopped = reconcile_connected_monitors(&["MON:A".to_string(), "MON:C".to_string()]);
        assert_eq!(stopped, vec!["MON:B".to_string()]);
        assert_eq!(get_all_wallpaper_statuses().len(), 2);

        stop_video_wallpaper();
        set_fullscreen_monitor_ids(&[]);
        assert_eq!(get_all_wallpaper_statuses().len(), 0);
    }

    #[test]
    fn fullscreen_pause_all_pauses_every_monitor_and_resumes_cleanly() {
        let _test_guard = TEST_DECODER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        struct CleanupGuard;
        impl Drop for CleanupGuard {
            fn drop(&mut self) {
                set_fullscreen_pause_state(false, &[]);
                stop_video_wallpaper();
            }
        }
        let _cleanup = CleanupGuard;
        stop_video_wallpaper();
        set_fullscreen_pause_state(false, &[]);

        let make_dummy = |id: &str, idx: usize| -> Arc<AtomicBool> {
            let fs = Arc::new(AtomicBool::new(false));
            if let Ok(mut guard) = WALLPAPER_ENGINES.lock() {
                let map = guard.get_or_insert_with(HashMap::new);
                map.insert(
                    id.to_string(),
                    WallpaperEngineHandle {
                        stop_flag: Arc::new(AtomicBool::new(false)),
                        hwnd_raw: Arc::new(AtomicIsize::new(0)),
                        fullscreen_paused: Arc::clone(&fs),
                        wake_cv: Arc::new((Mutex::new(0), Condvar::new())),
                        target_rect: Arc::new(Mutex::new(None)),
                        done_signal: Arc::new((Mutex::new(true), Condvar::new())),
                        join_handle: None,
                    },
                );
            }
            update_monitor_status(
                id,
                VideoWallpaperStatus {
                    active: true,
                    playing: true,
                    monitor_id: id.to_string(),
                    monitor_index: idx,
                    ..Default::default()
                },
            );
            fs
        };

        let fs1 = make_dummy("MON:A", 0);
        let fs2 = make_dummy("MON:B", 1);
        let fs3 = make_dummy("MON:C", 2);

        set_fullscreen_pause_state(true, &["MON:A".to_string()]);
        assert!(fs1.load(Ordering::Acquire));
        assert!(fs2.load(Ordering::Acquire));
        assert!(fs3.load(Ordering::Acquire));
        assert!(is_monitor_fullscreen("MON:NEW"));
        for id in ["MON:A", "MON:B", "MON:C"] {
            let st = get_wallpaper_status_for_monitor(id);
            assert!(!st.playing, "{}", id);
            assert_eq!(st.paused_reason, "fullscreen", "{}", id);
        }

        set_fullscreen_pause_state(false, &["MON:B".to_string()]);
        assert!(!fs1.load(Ordering::Acquire));
        assert!(fs2.load(Ordering::Acquire));
        assert!(!fs3.load(Ordering::Acquire));
        assert!(!is_monitor_fullscreen("MON:NEW"));
        assert!(get_wallpaper_status_for_monitor("MON:A").playing);
        assert!(!get_wallpaper_status_for_monitor("MON:B").playing);
        assert_eq!(get_wallpaper_status_for_monitor("MON:B").paused_reason, "fullscreen");
        assert!(get_wallpaper_status_for_monitor("MON:C").playing);

        set_fullscreen_pause_state(false, &[]);
        assert!(!fs1.load(Ordering::Acquire));
        assert!(!fs2.load(Ordering::Acquire));
        assert!(!fs3.load(Ordering::Acquire));
        assert!(!is_monitor_fullscreen("MON:NEW"));
        for id in ["MON:A", "MON:B", "MON:C"] {
            let st = get_wallpaper_status_for_monitor(id);
            assert!(st.playing, "{}", id);
            assert_eq!(st.paused_reason, "", "{}", id);
        }
    }

    #[test]
    fn exiting_flag_rejects_new_video_wallpaper_starts() {
        let _test_guard = TEST_DECODER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        struct ResetExit;
        impl Drop for ResetExit {
            fn drop(&mut self) {
                set_app_exiting(false);
            }
        }
        let _reset = ResetExit;
        set_app_exiting(true);
        let res = start_video_wallpaper_for_monitor(
            "DISP:TEST",
            Path::new("nonexistent_while_exiting.mp4"),
            0,
            0,
            1920,
            1080,
            0,
            WallpaperFitMode::Fill,
            "loop",
            false,
        );
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("thoát"));
    }

    #[test]
    fn offscreen_dual_1080p_shared_vs_independent_decoder_verify() {
        let _test_guard = TEST_DECODER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        stop_video_wallpaper();
        assert_eq!(active_shared_decoder_count(), 0);

        let Some(src_a) = resolve_sample_user_video("giranime.mp4") else {
            println!("SKIP_OFFSCREEN_SHARED_VERIFY: giranime.mp4 not found");
            return;
        };

        struct TempDirGuard(PathBuf);
        impl Drop for TempDirGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let temp_dir = std::env::temp_dir().join(format!(
            "island_shared_verify_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let _temp_guard = TempDirGuard(temp_dir.clone());
        let tmp_a = temp_dir.join("shared_primary.mp4");
        std::fs::copy(&src_a, &tmp_a).unwrap();

        let consumer_a =
            OffscreenSharedConsumer::start(&tmp_a, 1920, 1080, WallpaperFitMode::Fill)
                .expect("Consumer A must start");
        let consumer_b =
            OffscreenSharedConsumer::start(&tmp_a, 1920, 1080, WallpaperFitMode::Fill)
                .expect("Consumer B must start");
        let core_a = Arc::clone(&consumer_a.core);
        assert_eq!(
            active_shared_decoder_count(),
            1,
            "2x 1080p consumers on the same video must share 1 SharedVideoDecoder"
        );

        std::thread::sleep(Duration::from_millis(1900));
        let fa1 = consumer_a.frames();
        let fb1 = consumer_b.frames();
        let st_a = summarize_intervals(&consumer_a.snapshot_intervals(), fa1, 1900.0);
        let st_b = summarize_intervals(&consumer_b.snapshot_intervals(), fb1, 1900.0);
        assert!(fa1 >= 45 && fb1 >= 45, "a={fa1} b={fb1}");
        assert!(
            st_a.avg_ms >= 20.0 && st_a.avg_ms <= 50.0,
            "st_a={st_a:?}"
        );
        assert!(
            st_b.avg_ms >= 20.0 && st_b.avg_ms <= 50.0,
            "st_b={st_b:?}"
        );

        // Pause consumer A while B keeps advancing.
        consumer_a.set_paused(true);
        std::thread::sleep(Duration::from_millis(120));
        let fa_paused = consumer_a.frames();
        let fb_before = consumer_b.frames();
        std::thread::sleep(Duration::from_millis(900));
        assert_eq!(
            consumer_a.frames(),
            fa_paused,
            "Paused consumer A must present 0 new frames"
        );
        assert!(
            consumer_b.frames() >= fb_before + 20,
            "Consumer B must keep advancing while A is paused: {} -> {}",
            fb_before,
            consumer_b.frames()
        );
        assert_eq!(active_shared_decoder_count(), 1);

        // Pause both consumers: shared decoder must pause with 0 decoded frames.
        consumer_b.set_paused(true);
        std::thread::sleep(Duration::from_millis(150));
        let dec_paused = core_a.state.lock().unwrap().frames_decoded;
        let fa_both = consumer_a.frames();
        let fb_both = consumer_b.frames();
        std::thread::sleep(Duration::from_millis(650));
        let dec_after = core_a.state.lock().unwrap().frames_decoded;
        assert_eq!(
            dec_after, dec_paused,
            "Decoder must park with 0 decoded frames when all consumers are paused"
        );
        assert_eq!(consumer_a.frames(), fa_both);
        assert_eq!(consumer_b.frames(), fb_both);

        // Resume A and verify clean catch-up, then resume B.
        consumer_a.set_paused(false);
        std::thread::sleep(Duration::from_millis(950));
        assert!(
            consumer_a.frames() >= fa_both + 20,
            "Resuming consumer A must catch up cleanly: {} -> {}",
            fa_both,
            consumer_a.frames()
        );
        consumer_b.set_paused(false);
        std::thread::sleep(Duration::from_millis(150));

        // Switch A to second video while B stays uninterrupted on tmp_a.
        let src_b = resolve_sample_user_video("goku.mp4")
            .or_else(|| resolve_sample_user_video("kiem.mp4"))
            .or_else(|| resolve_sample_user_video("nhangia.mp4"));
        let mut tmp_b_opt: Option<PathBuf> = None;
        if let Some(sb) = src_b {
            let tmp_b = temp_dir.join("shared_switch.mp4");
            std::fs::copy(&sb, &tmp_b).unwrap();
            let fb_before_sw = consumer_b.frames();
            drop(consumer_a);
            assert_eq!(active_shared_decoder_count(), 1);
            let consumer_a2 =
                OffscreenSharedConsumer::start(&tmp_b, 1280, 720, WallpaperFitMode::Fit)
                    .expect("Switched consumer A2 must start");
            assert_eq!(active_shared_decoder_count(), 2);
            std::thread::sleep(Duration::from_millis(1100));
            assert!(
                consumer_a2.frames() >= 25,
                "Switched consumer frames={}",
                consumer_a2.frames()
            );
            assert!(
                consumer_b.frames() >= fb_before_sw + 25,
                "Consumer B must remain uninterrupted during switch: {} -> {}",
                fb_before_sw,
                consumer_b.frames()
            );
            drop(consumer_a2);
            tmp_b_opt = Some(tmp_b);
        } else {
            drop(consumer_a);
        }

        drop(consumer_b);
        drop(core_a);
        assert_eq!(
            active_shared_decoder_count(),
            0,
            "Stopping all consumers must drop shared decoder count to 0"
        );
        std::fs::remove_file(&tmp_a)
            .expect("Shared decoder temp video A handle must be released immediately");
        if let Some(ref tmp_b) = tmp_b_opt {
            std::fs::remove_file(tmp_b)
                .expect("Shared decoder temp video B handle must be released immediately");
        }
        println!(
            "OFFSCREEN_SHARED_VERIFY a_frames={} a_avg={:.2}ms b_frames={} b_avg={:.2}ms",
            fa1, st_a.avg_ms, fb1, st_b.avg_ms
        );
    }

    #[test]
    #[ignore = "Hardware comparison benchmark: 10s of 2x independent 1080p decoders vs 1x shared decoder + 2x blits"]
    fn bench_dual_1080p_independent_vs_shared_decoder() {
        let _test_guard = TEST_DECODER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        stop_video_wallpaper();
        let sample = resolve_sample_user_video("giranime.mp4")
            .expect("Missing giranime.mp4 for dual 1080p benchmark");
        let abs = std::fs::canonicalize(&sample).unwrap_or(sample);
        let path_str = clean_windows_path_string(&abs);
        let bench_dur = Duration::from_secs(10);

        // Phase A: 2x independent 1080p Media Foundation decoders
        let barrier = Arc::new(std::sync::Barrier::new(3));
        let stop_indep = Arc::new(AtomicBool::new(false));
        let mut indep_joins = Vec::with_capacity(2);
        for idx in 0..2 {
            let p = path_str.clone();
            let b = Arc::clone(&barrier);
            let s = Arc::clone(&stop_indep);
            indep_joins.push(
                std::thread::Builder::new()
                    .name(format!("island-bench-indep-{}", idx))
                    .spawn(move || -> Result<IntervalStats, String> {
                        let _com = ComGuard::init_multithreaded()?;
                        unsafe { MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET) }
                            .map_err(|e| format!("MFStartup failed: {}", e))?;
                        let _mf = MfGuard { active: true };
                        let dev = shared_video_device()?;
                        let setup = setup_mf_media_engine_with_device(
                            Arc::clone(&dev),
                            true,
                            &p,
                            Some(&s),
                        )?;
                        let tex_desc = D3D11_TEXTURE2D_DESC {
                            Width: 1920,
                            Height: 1080,
                            MipLevels: 1,
                            ArraySize: 1,
                            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                            SampleDesc: DXGI_SAMPLE_DESC {
                                Count: 1,
                                Quality: 0,
                            },
                            Usage: D3D11_USAGE_DEFAULT,
                            BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                            CPUAccessFlags: 0,
                            MiscFlags: 0,
                        };
                        let mut tex_opt: Option<ID3D11Texture2D> = None;
                        unsafe { dev.device.CreateTexture2D(&tex_desc, None, Some(&mut tex_opt)) }
                            .map_err(|e| format!("CreateTexture2D failed: {}", e))?;
                        let tex = tex_opt.ok_or_else(|| "Texture is null".to_string())?;
                        let dst = RECT {
                            left: 0,
                            top: 0,
                            right: 1920,
                            bottom: 1080,
                        };
                        let _timer = HighResTimerGuard::new(true);
                        unsafe {
                            setup
                                .engine
                                .Play()
                                .map_err(|e| format!("Play failed: {}", e))?;
                        }
                        b.wait();
                        let t0 = Instant::now();
                        let mut last_pts: Option<i64> = None;
                        let mut last_present_at: Option<Instant> = None;
                        let mut intervals: Vec<f64> = Vec::with_capacity(512);
                        let mut frames: u64 = 0;

                        while !s.load(Ordering::Acquire) {
                            let mut drew = false;
                            if unsafe { setup.engine.HasVideo().as_bool() } {
                                if let Ok(pts) = unsafe { setup.engine.OnVideoStreamTick() } {
                                    if pts >= 0 && last_pts != Some(pts) {
                                        last_pts = Some(pts);
                                        let ok = dev.with_context(|_, ctx| unsafe {
                                            if setup
                                                .engine
                                                .TransferVideoFrame(&tex, None, &dst, None)
                                                .is_ok()
                                            {
                                                ctx.Flush();
                                                true
                                            } else {
                                                false
                                            }
                                        });
                                        if ok {
                                            let now = Instant::now();
                                            if let Some(prev) = last_present_at {
                                                intervals.push((now - prev).as_secs_f64() * 1000.0);
                                            }
                                            last_present_at = Some(now);
                                            frames = frames.saturating_add(1);
                                            drew = true;
                                        }
                                    }
                                }
                            }
                            if !drew {
                                std::thread::sleep(Duration::from_millis(4));
                            }
                        }
                        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
                        unsafe {
                            let _ = setup.engine.Pause();
                        }
                        Ok(summarize_intervals(&intervals, frames, elapsed_ms))
                    })
                    .unwrap(),
            );
        }

        barrier.wait();
        let (cpu_indep_0, priv_indep_0) = sample_process_cpu_ms_and_private_bytes();
        let mut priv_indep_peak = priv_indep_0;
        let t_indep = Instant::now();
        while t_indep.elapsed() < bench_dur {
            std::thread::sleep(Duration::from_millis(250));
            let (_, pb) = sample_process_cpu_ms_and_private_bytes();
            if pb > priv_indep_peak {
                priv_indep_peak = pb;
            }
        }
        stop_indep.store(true, Ordering::Release);
        let indep_stats: Vec<IntervalStats> = indep_joins
            .into_iter()
            .map(|j| j.join().unwrap().expect("Independent worker failed"))
            .collect();
        let (cpu_indep_1, priv_indep_end) = sample_process_cpu_ms_and_private_bytes();
        let cpu_indep_ms = (cpu_indep_1 - cpu_indep_0).max(0.0);
        std::thread::sleep(Duration::from_millis(250));

        // Phase B: 1x shared decoder + 2x 1080p D3D11 blits
        let c1 = OffscreenSharedConsumer::start(&abs, 1920, 1080, WallpaperFitMode::Fill)
            .expect("Shared consumer 1 failed");
        let c2 = OffscreenSharedConsumer::start(&abs, 1920, 1080, WallpaperFitMode::Fill)
            .expect("Shared consumer 2 failed");
        assert_eq!(active_shared_decoder_count(), 1);
        c1.clear_metrics();
        c2.clear_metrics();

        let (cpu_shared_0, priv_shared_0) = sample_process_cpu_ms_and_private_bytes();
        let mut priv_shared_peak = priv_shared_0;
        let t_shared = Instant::now();
        while t_shared.elapsed() < bench_dur {
            std::thread::sleep(Duration::from_millis(250));
            let (_, pb) = sample_process_cpu_ms_and_private_bytes();
            if pb > priv_shared_peak {
                priv_shared_peak = pb;
            }
        }
        let elapsed_shared_ms = t_shared.elapsed().as_secs_f64() * 1000.0;
        let shared_st1 =
            summarize_intervals(&c1.snapshot_intervals(), c1.frames(), elapsed_shared_ms);
        let shared_st2 =
            summarize_intervals(&c2.snapshot_intervals(), c2.frames(), elapsed_shared_ms);
        let (cpu_shared_1, priv_shared_end) = sample_process_cpu_ms_and_private_bytes();
        let cpu_shared_ms = (cpu_shared_1 - cpu_shared_0).max(0.0);
        drop(c1);
        drop(c2);
        assert_eq!(active_shared_decoder_count(), 0);

        println!(
            "BENCH_DUAL_1080P_INDEPENDENT cpu_ms={:.1} priv_peak_mib={:.2} priv_end_mib={:.2} s0_fps={:.2} s0_avg={:.2} s0_p95={:.2} s0_max={:.2} s1_fps={:.2} s1_avg={:.2} s1_p95={:.2} s1_max={:.2}",
            cpu_indep_ms,
            (priv_indep_peak as f64) / (1024.0 * 1024.0),
            (priv_indep_end as f64) / (1024.0 * 1024.0),
            indep_stats[0].fps,
            indep_stats[0].avg_ms,
            indep_stats[0].p95_ms,
            indep_stats[0].max_ms,
            indep_stats[1].fps,
            indep_stats[1].avg_ms,
            indep_stats[1].p95_ms,
            indep_stats[1].max_ms,
        );
        println!(
            "BENCH_DUAL_1080P_SHARED cpu_ms={:.1} priv_peak_mib={:.2} priv_end_mib={:.2} s0_fps={:.2} s0_avg={:.2} s0_p95={:.2} s0_max={:.2} s1_fps={:.2} s1_avg={:.2} s1_p95={:.2} s1_max={:.2}",
            cpu_shared_ms,
            (priv_shared_peak as f64) / (1024.0 * 1024.0),
            (priv_shared_end as f64) / (1024.0 * 1024.0),
            shared_st1.fps,
            shared_st1.avg_ms,
            shared_st1.p95_ms,
            shared_st1.max_ms,
            shared_st2.fps,
            shared_st2.avg_ms,
            shared_st2.p95_ms,
            shared_st2.max_ms,
        );
        println!(
            "BENCH_DUAL_1080P_DELTA cpu_ms_delta={:.1} priv_peak_mib_delta={:.2}",
            cpu_shared_ms - cpu_indep_ms,
            ((priv_shared_peak as f64) - (priv_indep_peak as f64)) / (1024.0 * 1024.0),
        );
    }

    #[test]
    fn adaptive_video_poll_sleep_scales_with_frame_interval_and_load() {
        assert_eq!(compute_video_poll_sleep_ms(0.0, 0.0, false), 4);
        assert_eq!(compute_video_poll_sleep_ms(0.0, 0.0, true), 8);
        // ~24fps (41.6ms interval), 5ms since last frame -> sleeps ~12ms normal / ~16ms high load
        assert_eq!(compute_video_poll_sleep_ms(41.6, 5.0, false), 12);
        assert_eq!(compute_video_poll_sleep_ms(41.6, 5.0, true), 16);
        // Near next frame deadline -> drops back to tight poll (4ms normal / 8ms high load)
        assert_eq!(compute_video_poll_sleep_ms(41.6, 36.0, false), 4);
        assert_eq!(compute_video_poll_sleep_ms(41.6, 36.0, true), 8);
    }
}
