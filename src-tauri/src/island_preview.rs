//! Quick Look native Win32 (tham chiếu thiết kế PixelPerch, MIT):
//! Bấm Space trên tệp đang chọn trong File Explorer hoặc Desktop để xem nhanh
//! ảnh, văn bản, thumbnail/biểu tượng mà Explorer vẫn giữ nguyên tiêu điểm bàn phím
//! (hỗ trợ bấm mũi tên chuyển tệp liên tục, Esc để đóng).

use std::ffi::c_void;
use std::fs::File;
use std::io::Read;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, Once};

use windows::Win32::Foundation::{
    COLORREF, GENERIC_READ, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Dwm::{DWMWINDOWATTRIBUTE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC,
    CreateCompatibleBitmap, CreateFontW, CreateSolidBrush, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, DrawTextW, FONT_CHARSET, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION,
    FONT_QUALITY, FillRect, GetDC, GetDIBits, GetMonitorInfoW, GetObjectW, HALFTONE, HBRUSH,
    HGDIOBJ, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ReleaseDC,
    SelectObject, SetBkMode, SetBrushOrgEx, SetStretchBltMode, SetTextColor, StretchDIBits,
    TRANSPARENT, DT_CALCRECT, DT_EDITCONTROL, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICBitmapFrameDecode,
    IWICBitmapSource, IWICImagingFactory, WICBitmapCacheOnLoad, WICBitmapDitherTypeNone,
    WICBitmapInterpolationModeFant, WICBitmapPaletteTypeMedianCut,
    WICBitmapTransformFlipHorizontal, WICBitmapTransformFlipVertical, WICBitmapTransformOptions,
    WICBitmapTransformRotate0, WICBitmapTransformRotate90, WICBitmapTransformRotate180,
    WICBitmapTransformRotate270, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantToUInt16};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance,
    CoInitializeEx, CoTaskMemFree, CoUninitialize, IDispatch, IServiceProvider,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    VK_SPACE,
};
use windows::Win32::UI::Shell::{
    CSIDL_DESKTOP, IFolderView, IShellBrowser, IShellItemArray, IShellItemImageFactory,
    IShellWindows, IWebBrowserApp, SHCreateItemFromParsingName, SID_STopLevelBrowser,
    SIGDN_FILESYSPATH, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
    SVGIO_SELECTION, SWC_DESKTOP, SWFO_NEEDDISPATCH, ShellExecuteW, ShellWindows,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    FindWindowExW, GUITHREADINFO, GetClassNameW, GetClientRect, GetForegroundWindow,
    GetGUIThreadInfo, GetMessageW, GetWindowThreadProcessId, HC_ACTION, HHOOK, HWND_TOPMOST,
    IDC_ARROW, IDC_HAND, KBDLLHOOKSTRUCT, KillTimer, LLKHF_UP, LoadCursorW, MSG, PostMessageW,
    PostQuitMessage, PostThreadMessageW, RegisterClassExW, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SW_SHOWNORMAL, SetCursor, SetTimer, SetWindowPos, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_APP, WM_DESTROY, WM_ERASEBKGND, WM_LBUTTONDOWN,
    WM_MOUSEWHEEL, WM_PAINT, WM_QUIT, WM_SETCURSOR, WM_TIMER, WNDCLASSEXW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, w};

const NAME_TYPING_MS: u64 = 1200;
const FOLLOW_POLL_MS: u32 = 150;
const PICTURE_MAX_PX: u32 = 1600;
const TEXT_MAX_BYTES: u64 = 256 * 1024;
const HEADER_H: i32 = 46;
const PAD_PX: i32 = 16;

const WM_APP_PREVIEW_SIGNAL: u32 = WM_APP + 41;
const WM_APP_PREVIEW_LOADED: u32 = WM_APP + 42;
const WM_APP_PREVIEW_OPEN_PATH: u32 = WM_APP + 43;
const WM_APP_PREVIEW_CLOSE_ALL: u32 = WM_APP + 44;

const TIMER_FOLLOW: usize = 1;

const PICTURE_EXTS: [&str; 14] = [
    "png", "jpg", "jpeg", "jfif", "bmp", "gif", "ico", "tif", "tiff", "webp", "heic", "heif",
    "avif", "jxr",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewSignal {
    Toggle = 1,
    Close = 2,
}

impl PreviewSignal {
    fn from_usize(v: usize) -> Option<Self> {
        match v {
            1 => Some(Self::Toggle),
            2 => Some(Self::Close),
            _ => None,
        }
    }
}

pub fn is_file_window_class(class: &str) -> bool {
    matches!(class, "CabinetWClass" | "Progman" | "WorkerW")
}

pub fn is_file_list_class(class: &str) -> bool {
    matches!(class, "DirectUIHWND" | "SysListView32" | "SHELLDLL_DefView")
}

pub fn is_cloud_only_attrs(attrs: u32) -> bool {
    let mask = FILE_ATTRIBUTE_OFFLINE.0
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0
        | FILE_ATTRIBUTE_RECALL_ON_OPEN.0;
    (attrs & mask) != 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickLookHookKeyKind {
    Ignore,
    ExplorerAlnum,
    ToggleOrClose,
}

fn classify_quick_look_hook_key(vk: u32, preview_open: bool, quick_look_enabled: bool) -> QuickLookHookKeyKind {
    if !quick_look_enabled {
        return QuickLookHookKeyKind::Ignore;
    }
    if (0x30..=0x5A).contains(&vk) {
        return QuickLookHookKeyKind::ExplorerAlnum;
    }
    if vk == u32::from(VK_SPACE.0) || (vk == u32::from(VK_ESCAPE.0) && preview_open) {
        return QuickLookHookKeyKind::ToggleOrClose;
    }
    QuickLookHookKeyKind::Ignore
}

pub fn interpret_preview_key(
    vk: u32,
    modified: bool,
    open: bool,
    since_letter_ms: u64,
) -> Option<PreviewSignal> {
    if modified {
        return None;
    }
    match VIRTUAL_KEY(vk as u16) {
        VK_SPACE if open || since_letter_ms >= NAME_TYPING_MS => Some(PreviewSignal::Toggle),
        VK_ESCAPE if open => Some(PreviewSignal::Close),
        _ => None,
    }
}

pub fn decode_text_preview(bytes: &[u8], truncated: bool) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .collect();
        let text = String::from_utf16_lossy(&units);
        if text.contains('\0') {
            return None;
        }
        return Some(text);
    }
    let clean = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if clean.contains(&0) {
        return None;
    }
    match std::str::from_utf8(clean) {
        Ok(s) => Some(s.to_string()),
        Err(e) if truncated && e.error_len().is_none() => {
            std::str::from_utf8(&clean[..e.valid_up_to()])
                .ok()
                .map(String::from)
        }
        Err(_) => None,
    }
}

pub fn format_size_vi(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut v = bytes as f64 / 1024.0;
    let mut idx = 0usize;
    while v >= 1000.0 && idx + 1 < UNITS.len() {
        v /= 1024.0;
        idx += 1;
    }
    if v < 10.0 {
        format!("{v:.1} {}", UNITS[idx])
    } else {
        format!("{v:.0} {}", UNITS[idx])
    }
}

#[derive(Clone, Debug)]
struct ImageBuffer {
    w: u32,
    h: u32,
    bgra: Vec<u8>,
}

#[derive(Clone, Debug)]
enum PreviewBody {
    Image(ImageBuffer),
    Text(String),
    Icon {
        bmp: Option<ImageBuffer>,
        note: String,
    },
}

#[derive(Clone, Debug)]
struct LoadedPreview {
    path: String,
    name: String,
    facts: String,
    body: PreviewBody,
}

struct LoadAsk {
    session: u64,
    explorer: Option<isize>,
    direct_path: Option<String>,
    already_shown: Option<String>,
}

struct LoadNews {
    session: u64,
    loaded: Option<Box<LoadedPreview>>,
}

static QUICK_LOOK_ENABLED: AtomicBool = AtomicBool::new(false);
static UI_HWND: AtomicIsize = AtomicIsize::new(0);
static UI_TID: AtomicU32 = AtomicU32::new(0);
static HOOK_TID: AtomicU32 = AtomicU32::new(0);
static PREVIEW_OPEN: AtomicBool = AtomicBool::new(false);
static PREVIEW_INDEPENDENT: AtomicBool = AtomicBool::new(false);
static TYPED_AT_MS: AtomicU64 = AtomicU64::new(0);
static HELD_VK: AtomicU32 = AtomicU32::new(0);
static LAST_FG_HWND: AtomicIsize = AtomicIsize::new(0);
static LAST_FG_IS_FILES: AtomicBool = AtomicBool::new(false);

fn is_files_foreground_cached() -> bool {
    let front = unsafe { GetForegroundWindow() };
    let raw = front.0 as isize;
    if raw == 0 {
        return false;
    }
    if raw == LAST_FG_HWND.load(Ordering::Acquire) {
        return LAST_FG_IS_FILES.load(Ordering::Relaxed);
    }
    let is_files = is_files_window(front);
    LAST_FG_IS_FILES.store(is_files, Ordering::Relaxed);
    LAST_FG_HWND.store(raw, Ordering::Release);
    is_files
}

static MANAGER_LOCK: Mutex<()> = Mutex::new(());
static HOOK_THREAD: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);
static DIRECT_PATH_SLOT: Mutex<Option<String>> = Mutex::new(None);
static LOADED_NEWS_QUEUE: Mutex<Vec<LoadNews>> = Mutex::new(Vec::new());

fn window_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn is_files_window(hwnd: HWND) -> bool {
    !hwnd.0.is_null() && is_file_window_class(&window_class_name(hwnd))
}

fn in_explorer_file_list() -> bool {
    unsafe {
        let front = GetForegroundWindow();
        if !is_files_window(front) {
            return false;
        }
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let tid = GetWindowThreadProcessId(front, None);
        GetGUIThreadInfo(tid, &mut info).is_ok()
            && is_file_list_class(&window_class_name(info.hwndFocus))
    }
}

fn has_modifier_keys() -> bool {
    [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
        .iter()
        .any(|k| unsafe { GetAsyncKeyState(i32::from(k.0)) } < 0)
}

unsafe extern "system" fn keyboard_hook_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32
        && (QUICK_LOOK_ENABLED.load(Ordering::Relaxed) || PREVIEW_OPEN.load(Ordering::Relaxed))
    {
        let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
        if k.flags.0 & LLKHF_UP.0 != 0 {
            HELD_VK.store(0, Ordering::Relaxed);
        } else if HELD_VK.swap(k.vkCode, Ordering::Relaxed) != k.vkCode
            && handle_hook_keydown(k.vkCode)
        {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, wp, lp) }
}

fn handle_hook_keydown(vk: u32) -> bool {
    let now = unsafe { GetTickCount64() };
    let open = PREVIEW_OPEN.load(Ordering::Relaxed);
    if open && vk == u32::from(VK_ESCAPE.0) && !has_modifier_keys() {
        let target = UI_HWND.load(Ordering::Relaxed);
        if target != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(target as *mut _)),
                    WM_APP_PREVIEW_SIGNAL,
                    WPARAM(PreviewSignal::Close as usize),
                    LPARAM(0),
                );
            }
        }
        return true;
    }
    let kind = classify_quick_look_hook_key(vk, open, QUICK_LOOK_ENABLED.load(Ordering::Relaxed));
    if kind == QuickLookHookKeyKind::Ignore || !is_files_foreground_cached() {
        return false;
    }
    if kind == QuickLookHookKeyKind::ExplorerAlnum {
        TYPED_AT_MS.store(now, Ordering::Relaxed);
        return false;
    }
    if !in_explorer_file_list() {
        return false;
    }
    let since = now.saturating_sub(TYPED_AT_MS.load(Ordering::Relaxed));
    let Some(sig) = interpret_preview_key(vk, has_modifier_keys(), open, since) else {
        return false;
    };
    let target = UI_HWND.load(Ordering::Relaxed);
    if target != 0 {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(target as *mut _)),
                WM_APP_PREVIEW_SIGNAL,
                WPARAM(sig as usize),
                LPARAM(0),
            );
        }
    }
    open
}

fn ensure_key_hook_thread() {
    let mut slot = HOOK_THREAD.lock().unwrap_or_else(|e| e.into_inner());
    if slot.as_ref().is_some_and(|h| !h.is_finished()) && HOOK_TID.load(Ordering::Acquire) != 0 {
        return;
    }
    if let Some(old) = slot.take()
        && old.is_finished()
    {
        let _ = old.join();
    }
    let (ready_tx, ready_rx) = channel::<u32>();
    if let Ok(handle) = std::thread::Builder::new()
        .name("island-quicklook-keys".into())
        .spawn(move || {
            unsafe {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
            }
            let tid = unsafe { GetCurrentThreadId() };
            HOOK_TID.store(tid, Ordering::Release);
            let mut msg = MSG::default();
            unsafe {
                // Force message queue creation before signaling ready so PostThreadMessageW succeeds.
                let _ = windows::Win32::UI::WindowsAndMessaging::PeekMessageW(
                    &mut msg,
                    None,
                    0,
                    0,
                    windows::Win32::UI::WindowsAndMessaging::PM_NOREMOVE,
                );
            }
            let hook: Option<HHOOK> = unsafe {
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook_proc), None, 0).ok()
            };
            let _ = ready_tx.send(tid);
            unsafe {
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if let Some(h) = hook {
                    let _ = UnhookWindowsHookEx(h);
                }
            }
            HOOK_TID.store(0, Ordering::Release);
            HELD_VK.store(0, Ordering::Relaxed);
        })
    {
        let _ = ready_rx.recv_timeout(std::time::Duration::from_millis(500));
        *slot = Some(handle);
    }
}

fn stop_key_hook_thread() {
    let handle = HOOK_THREAD
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    let tid = HOOK_TID.load(Ordering::Acquire);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
    let cur_tid = unsafe { GetCurrentThreadId() };
    if let Some(h) = handle
        && tid != cur_tid
    {
        let _ = h.join();
    }
    if tid != cur_tid {
        HOOK_TID.store(0, Ordering::Release);
        HELD_VK.store(0, Ordering::Relaxed);
    }
}

fn top_shell_browser(win: &IDispatch) -> windows::core::Result<IShellBrowser> {
    unsafe {
        win.cast::<IServiceProvider>()?
            .QueryService(&SID_STopLevelBrowser)
    }
}

fn browser_for_explorer(explorer: HWND) -> windows::core::Result<IShellBrowser> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let tab = FindWindowExW(Some(explorer), None, w!("ShellTabWindowClass"), None).ok();
        let count = all.Count()?;
        for i in 0..count {
            let Ok(win) = all.Item(&VARIANT::from(i)) else {
                continue;
            };
            let same = win
                .cast::<IWebBrowserApp>()
                .and_then(|b| b.HWND())
                .is_ok_and(|h| h.0 == explorer.0 as isize);
            if !same {
                continue;
            }
            let browser = top_shell_browser(&win)?;
            if tab.is_none() || browser.GetWindow().ok() == tab {
                return Ok(browser);
            }
        }
        let mut desktop_hwnd = 0;
        let desktop = all.FindWindowSW(
            &VARIANT::from(CSIDL_DESKTOP as i32),
            &VARIANT::default(),
            SWC_DESKTOP,
            &mut desktop_hwnd,
            SWFO_NEEDDISPATCH,
        )?;
        top_shell_browser(&desktop)
    }
}

fn selected_explorer_path(explorer: HWND) -> Option<String> {
    let browser = browser_for_explorer(explorer).ok()?;
    unsafe {
        let view: IFolderView = browser.QueryActiveShellView().ok()?.cast().ok()?;
        let items: IShellItemArray = view.Items(SVGIO_SELECTION).ok()?;
        let path_pw: PWSTR = items.GetItemAt(0).ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = path_pw.to_string().ok();
        CoTaskMemFree(Some(path_pw.0 as *const _));
        path.filter(|s| !s.trim().is_empty())
    }
}

fn wic_factory() -> windows::core::Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

fn exif_transform(orientation: u16) -> WICBitmapTransformOptions {
    let both = |a: WICBitmapTransformOptions, b: WICBitmapTransformOptions| {
        WICBitmapTransformOptions(a.0 | b.0)
    };
    match orientation {
        2 => WICBitmapTransformFlipHorizontal,
        3 => WICBitmapTransformRotate180,
        4 => WICBitmapTransformFlipVertical,
        5 => both(WICBitmapTransformRotate270, WICBitmapTransformFlipHorizontal),
        6 => WICBitmapTransformRotate90,
        7 => both(WICBitmapTransformRotate90, WICBitmapTransformFlipHorizontal),
        8 => WICBitmapTransformRotate270,
        _ => WICBitmapTransformRotate0,
    }
}

fn read_exif_orientation(frame: &IWICBitmapFrameDecode) -> u16 {
    let read = || -> windows::core::Result<u16> {
        unsafe {
            let meta = frame.GetMetadataQueryReader()?;
            let mut v = PROPVARIANT::default();
            meta.GetMetadataByName(w!("System.Photo.Orientation"), &mut v)?;
            PropVariantToUInt16(&v)
        }
    };
    read().unwrap_or(1)
}

fn load_wic_image(path: &str) -> Option<(ImageBuffer, (u32, u32))> {
    let wic = wic_factory().ok()?;
    unsafe {
        let dec = wic
            .CreateDecoderFromFilename(
                &HSTRING::from(path),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        let frame = dec.GetFrame(0).ok()?;
        let turn = exif_transform(read_exif_orientation(&frame));
        let source: IWICBitmapSource = if turn == WICBitmapTransformRotate0 {
            frame.cast().ok()?
        } else {
            let cached = wic.CreateBitmapFromSource(&frame, WICBitmapCacheOnLoad).ok()?;
            let rot = wic.CreateBitmapFlipRotator().ok()?;
            rot.Initialize(&cached, turn).ok()?;
            rot.cast().ok()?
        };
        let (mut full_w, mut full_h) = (0u32, 0u32);
        source.GetSize(&mut full_w, &mut full_h).ok()?;
        let scale = (PICTURE_MAX_PX as f32 / full_w.max(full_h).max(1) as f32).min(1.0);
        let tw = ((full_w as f32 * scale).round() as u32).max(1);
        let th = ((full_h as f32 * scale).round() as u32).max(1);
        let scaler = wic.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&source, tw, th, WICBitmapInterpolationModeFant)
            .ok()?;
        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeMedianCut,
        )
        .ok()?;
        let mut bgra = vec![0u8; tw as usize * th as usize * 4];
        conv.CopyPixels(std::ptr::null(), tw * 4, &mut bgra).ok()?;
        Some((ImageBuffer { w: tw, h: th, bgra }, (full_w, full_h)))
    }
}

fn read_shell_thumb_or_icon(path: &str, max_px: i32, thumb_first: bool) -> Option<ImageBuffer> {
    unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let hbmp = if thumb_first {
            factory
                .GetImage(SIZE { cx: max_px, cy: max_px }, SIIGBF_RESIZETOFIT | SIIGBF_BIGGERSIZEOK)
                .or_else(|_| {
                    factory.GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
                })
                .ok()?
        } else {
            factory
                .GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
                .ok()?
        };
        let mut bm = BITMAP::default();
        let got = GetObjectW(
            HGDIOBJ(hbmp.0),
            size_of::<BITMAP>() as i32,
            Some(&mut bm as *mut _ as *mut c_void),
        );
        if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            return None;
        }
        let (w, h) = (bm.bmWidth as u32, bm.bmHeight as u32);
        let len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bgra = vec![0u8; len];
        let dc = GetDC(None);
        let lines = if !dc.is_invalid() {
            let n = GetDIBits(
                dc,
                hbmp,
                0,
                h,
                Some(bgra.as_mut_ptr() as *mut c_void),
                &mut info,
                DIB_RGB_COLORS,
            );
            ReleaseDC(None, dc);
            n
        } else {
            0
        };
        let _ = DeleteObject(HGDIOBJ(hbmp.0));
        if lines <= 0 {
            return None;
        }
        Some(ImageBuffer { w, h, bgra })
    }
}

fn load_preview_content(path: &str) -> LoadedPreview {
    let p = Path::new(path);
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| path.to_string());
    let ext = p
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    let Ok(meta) = std::fs::metadata(p) else {
        return LoadedPreview {
            path: path.to_string(),
            name,
            facts: "Không thể đọc thông tin tệp".into(),
            body: PreviewBody::Icon {
                bmp: None,
                note: "Tệp không tồn tại hoặc không có quyền truy cập.".into(),
            },
        };
    };

    if meta.is_dir() {
        let icon = read_shell_thumb_or_icon(path, 256, false);
        return LoadedPreview {
            path: path.to_string(),
            name,
            facts: "Thư mục".into(),
            body: PreviewBody::Icon {
                bmp: icon,
                note: "Thư mục — bấm Mở để truy cập trong Explorer.".into(),
            },
        };
    }

    let size_txt = format_size_vi(meta.len());
    if is_cloud_only_attrs(meta.file_attributes()) {
        let icon = read_shell_thumb_or_icon(path, 256, false);
        return LoadedPreview {
            path: path.to_string(),
            name,
            facts: format!("{size_txt}  ·  Đang lưu trực tuyến"),
            body: PreviewBody::Icon {
                bmp: icon,
                note: "Tệp chỉ nằm trên đám mây (chưa tải về máy).".into(),
            },
        };
    }

    if PICTURE_EXTS.contains(&ext.as_str())
        && let Some((buf, (fw, fh))) = load_wic_image(path)
    {
        return LoadedPreview {
            path: path.to_string(),
            name,
            facts: format!("{fw} x {fh} px  ·  {size_txt}"),
            body: PreviewBody::Image(buf),
        };
    }

    if meta.len() > 0 {
        let mut raw = Vec::new();
        if let Ok(f) = File::open(p)
            && f.take(TEXT_MAX_BYTES).read_to_end(&mut raw).is_ok()
            && let Some(text) = decode_text_preview(&raw, meta.len() > TEXT_MAX_BYTES)
        {
            let truncated_note = if meta.len() > TEXT_MAX_BYTES {
                " (hiển thị 256 KB đầu)"
            } else {
                ""
            };
            return LoadedPreview {
                path: path.to_string(),
                name,
                facts: format!("{size_txt}{truncated_note}"),
                body: PreviewBody::Text(text),
            };
        }
    }

    if let Some(thumb) = read_shell_thumb_or_icon(path, 1024, true) {
        if thumb.w >= 300 || thumb.h >= 300 {
            return LoadedPreview {
                path: path.to_string(),
                name,
                facts: size_txt,
                body: PreviewBody::Image(thumb),
            };
        }
        return LoadedPreview {
            path: path.to_string(),
            name,
            facts: size_txt,
            body: PreviewBody::Icon {
                bmp: Some(thumb),
                note: "Không có xem trước chi tiết cho định dạng này.".into(),
            },
        };
    }

    LoadedPreview {
        path: path.to_string(),
        name,
        facts: size_txt,
        body: PreviewBody::Icon {
            bmp: None,
            note: "Định dạng nhị phân — bấm Mở để chạy bằng ứng dụng mặc định.".into(),
        },
    }
}

struct QuickLookWindowState {
    host_hwnd: HWND,
    ask_tx: Sender<LoadAsk>,
    explorer: Option<HWND>,
    independent: bool,
    session: u64,
    waiting: bool,
    loaded: Option<LoadedPreview>,
    scroll_y: i32,
    text_total_h: i32,
    open_btn_rect: RECT,
    close_btn_rect: RECT,
    hwnd: HWND,
}

impl QuickLookWindowState {
    fn close_window(&mut self) {
        PREVIEW_OPEN.store(false, Ordering::Relaxed);
        PREVIEW_INDEPENDENT.store(false, Ordering::Relaxed);
        self.session += 1;
        self.waiting = false;
        self.explorer = None;
        self.independent = false;
        self.loaded = None;
        self.scroll_y = 0;
        unsafe {
            let _ = KillTimer(Some(self.host_hwnd), TIMER_FOLLOW);
            if !self.hwnd.0.is_null() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
        if !QUICK_LOOK_ENABLED.load(Ordering::Acquire) {
            let tid = HOOK_TID.load(Ordering::Acquire);
            if tid != 0 {
                unsafe {
                    let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
                }
            }
        }
    }

    fn request_load(&mut self, explorer: Option<HWND>, direct_path: Option<String>) {
        self.waiting = true;
        let shown = self.loaded.as_ref().map(|l| l.path.clone());
        let _ = self.ask_tx.send(LoadAsk {
            session: self.session,
            explorer: explorer.map(|h| h.0 as isize),
            direct_path,
            already_shown: shown,
        });
    }
}

static STATE_PTR: AtomicIsize = AtomicIsize::new(0);

fn with_state<R>(f: impl FnOnce(&mut QuickLookWindowState) -> R) -> Option<R> {
    let ptr = STATE_PTR.load(Ordering::Relaxed) as *mut QuickLookWindowState;
    if ptr.is_null() {
        return None;
    }
    Some(f(unsafe { &mut *ptr }))
}

fn ensure_preview_window(state: &mut QuickLookWindowState, anchor: HWND) -> bool {
    if !state.hwnd.0.is_null() {
        return true;
    }
    static CLASS_ONCE: Once = Once::new();
    const CLASS_NAME: PCWSTR = w!("NimovayQuickLookWindow");
    CLASS_ONCE.call_once(|| unsafe {
        if let Ok(hi) = GetModuleHandleW(None) {
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(preview_wnd_proc),
                hInstance: hi.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: CLASS_NAME,
                ..Default::default()
            };
            RegisterClassExW(&wc);
        }
    });

    let mon = unsafe { MonitorFromWindow(anchor, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let work = if unsafe { GetMonitorInfoW(mon, &mut mi) }.as_bool() {
        mi.rcWork
    } else {
        RECT {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 720,
        }
    };
    let mw = (work.right - work.left).max(600);
    let mh = (work.bottom - work.top).max(460);
    let win_w = ((mw as f32 * 0.62) as i32).clamp(520, 1080);
    let win_h = ((mh as f32 * 0.72) as i32).clamp(380, 820);
    let x = work.left + (mw - win_w) / 2;
    let y = work.top + (mh - win_h) / 2;

    let Ok(hi) = (unsafe { GetModuleHandleW(None) }) else {
        return false;
    };
    let Ok(hwnd) = (unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            CLASS_NAME,
            w!("Nimovay Quick Look"),
            WS_POPUP,
            x,
            y,
            win_w,
            win_h,
            None,
            None,
            Some(hi.into()),
            None,
        )
    }) else {
        return false;
    };

    unsafe {
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWINDOWATTRIBUTE(20),
            &dark as *const _ as *const c_void,
            4,
        );
        let round: i32 = 2; // DWMWCP_ROUND
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWINDOWATTRIBUTE(33),
            &round as *const _ as *const c_void,
            4,
        );
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            win_w,
            win_h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
    state.hwnd = hwnd;
    true
}

fn draw_bgra_centered(
    hdc: windows::Win32::Graphics::Gdi::HDC,
    img: &ImageBuffer,
    area: RECT,
) {
    let aw = (area.right - area.left).max(1) as f32;
    let ah = (area.bottom - area.top).max(1) as f32;
    let scale = (aw / img.w.max(1) as f32).min(ah / img.h.max(1) as f32).min(1.5);
    let dw = ((img.w as f32 * scale).round() as i32).max(1);
    let dh = ((img.h as f32 * scale).round() as i32).max(1);
    let dx = area.left + (area.right - area.left - dw) / 2;
    let dy = area.top + (area.bottom - area.top - dh) / 2;

    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: img.w as i32,
            biHeight: -(img.h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        SetStretchBltMode(hdc, HALFTONE);
        let _ = SetBrushOrgEx(hdc, 0, 0, None);
        StretchDIBits(
            hdc,
            dx,
            dy,
            dw,
            dh,
            0,
            0,
            img.w as i32,
            img.h as i32,
            Some(img.bgra.as_ptr() as *const c_void),
            &info,
            DIB_RGB_COLORS,
            windows::Win32::Graphics::Gdi::SRCCOPY,
        );
    }
}

fn to_wide_vec(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn paint_preview(hwnd: HWND) {
    unsafe {
        let mut ps = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
        let hdc = windows::Win32::Graphics::Gdi::BeginPaint(hwnd, &mut ps);
        if hdc.is_invalid() {
            return;
        }
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);

        let mem = CreateCompatibleDC(Some(hdc));
        let bmp = CreateCompatibleBitmap(hdc, w, h);
        let old_bmp = SelectObject(mem, HGDIOBJ(bmp.0));

        let bg_brush: HBRUSH = CreateSolidBrush(COLORREF(0x001E1714)); // #14171E
        let hdr_brush: HBRUSH = CreateSolidBrush(COLORREF(0x002B221D)); // #1D222B
        let btn_brush: HBRUSH = CreateSolidBrush(COLORREF(0x0042352D));
        let sep_brush: HBRUSH = CreateSolidBrush(COLORREF(0x003D312B));

        FillRect(mem, &rc, bg_brush);
        let dpi = GetDpiForWindow(hwnd).max(96) as i32;
        let scaled = |v: i32| v * dpi / 96;
        let hdr_h = scaled(HEADER_H);
        let pad = scaled(PAD_PX);

        let hdr_rc = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: hdr_h,
        };
        FillRect(mem, &hdr_rc, hdr_brush);
        let sep_rc = RECT {
            left: 0,
            top: hdr_h - 1,
            right: w,
            bottom: hdr_h,
        };
        FillRect(mem, &sep_rc, sep_brush);

        let close_w = scaled(30);
        let open_w = scaled(54);
        let btn_h = scaled(26);
        let btn_y = (hdr_h - btn_h) / 2;
        let close_rc = RECT {
            left: w - pad - close_w,
            top: btn_y,
            right: w - pad,
            bottom: btn_y + btn_h,
        };
        let open_rc = RECT {
            left: close_rc.left - scaled(8) - open_w,
            top: btn_y,
            right: close_rc.left - scaled(8),
            bottom: btn_y + btn_h,
        };
        FillRect(mem, &open_rc, btn_brush);
        FillRect(mem, &close_rc, btn_brush);

        SetBkMode(mem, TRANSPARENT);
        let font_title = CreateFontW(
            -scaled(14),
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            FONT_CHARSET(1),
            FONT_OUTPUT_PRECISION(0),
            FONT_CLIP_PRECISION(0),
            FONT_QUALITY(5),
            0,
            w!("Segoe UI"),
        );
        let font_sub = CreateFontW(
            -scaled(11),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            FONT_CHARSET(1),
            FONT_OUTPUT_PRECISION(0),
            FONT_CLIP_PRECISION(0),
            FONT_QUALITY(5),
            0,
            w!("Segoe UI"),
        );
        let font_code = CreateFontW(
            -scaled(13),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            FONT_CHARSET(1),
            FONT_OUTPUT_PRECISION(0),
            FONT_CLIP_PRECISION(0),
            FONT_QUALITY(5),
            0,
            w!("Consolas"),
        );

        let mut text_total_h = 0i32;
        with_state(|st| {
            st.open_btn_rect = open_rc;
            st.close_btn_rect = close_rc;

            let old_font = SelectObject(mem, HGDIOBJ(font_title.0));
            SetTextColor(mem, COLORREF(0x00F5F2EE));
            let title_text = st
                .loaded
                .as_ref()
                .map(|l| l.name.as_str())
                .unwrap_or("Đang tải...");
            let mut t_rc = RECT {
                left: pad,
                top: scaled(5),
                right: open_rc.left - scaled(12),
                bottom: scaled(25),
            };
            let mut tw = to_wide_vec(title_text);
            DrawTextW(
                mem,
                &mut tw,
                &mut t_rc,
                DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );

            SelectObject(mem, HGDIOBJ(font_sub.0));
            SetTextColor(mem, COLORREF(0x00B8AEA4));
            let sub_text = st
                .loaded
                .as_ref()
                .map(|l| l.facts.as_str())
                .unwrap_or("Space: đóng  ·  Mũi tên: chuyển tệp");
            let mut s_rc = RECT {
                left: pad,
                top: scaled(24),
                right: open_rc.left - scaled(12),
                bottom: hdr_h - scaled(4),
            };
            let mut sw = to_wide_vec(sub_text);
            DrawTextW(
                mem,
                &mut sw,
                &mut s_rc,
                DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );

            SetTextColor(mem, COLORREF(0x00F5F2EE));
            let mut open_w_txt = to_wide_vec("Mở");
            let mut o_rc = open_rc;
            DrawTextW(
                mem,
                &mut open_w_txt,
                &mut o_rc,
                DT_SINGLELINE | DT_VCENTER | windows::Win32::Graphics::Gdi::DT_CENTER,
            );
            let mut close_w_txt = to_wide_vec("×");
            let mut c_rc = close_rc;
            DrawTextW(
                mem,
                &mut close_w_txt,
                &mut c_rc,
                DT_SINGLELINE | DT_VCENTER | windows::Win32::Graphics::Gdi::DT_CENTER,
            );

            let body_rc = RECT {
                left: pad,
                top: hdr_h + pad,
                right: w - pad,
                bottom: h - pad,
            };
            if let Some(loaded) = &st.loaded {
                match &loaded.body {
                    PreviewBody::Image(img) => draw_bgra_centered(mem, img, body_rc),
                    PreviewBody::Text(txt) => {
                        SelectObject(mem, HGDIOBJ(font_code.0));
                        SetTextColor(mem, COLORREF(0x00EAE6E0));
                        let sample: String = txt.chars().take(24_000).collect();
                        let mut wide = to_wide_vec(&sample);
                        let mut calc_rc = RECT {
                            left: body_rc.left,
                            top: 0,
                            right: body_rc.right,
                            bottom: 0,
                        };
                        DrawTextW(
                            mem,
                            &mut wide,
                            &mut calc_rc,
                            DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_NOPREFIX | DT_CALCRECT,
                        );
                        text_total_h = calc_rc.bottom;
                        let max_scroll = (text_total_h - (body_rc.bottom - body_rc.top)).max(0);
                        st.scroll_y = st.scroll_y.clamp(0, max_scroll);
                        let mut draw_rc = RECT {
                            left: body_rc.left,
                            top: body_rc.top - st.scroll_y,
                            right: body_rc.right,
                            bottom: body_rc.bottom,
                        };
                        let clip = windows::Win32::Graphics::Gdi::IntersectClipRect(
                            mem,
                            body_rc.left,
                            body_rc.top,
                            body_rc.right,
                            body_rc.bottom,
                        );
                        let _ = clip;
                        DrawTextW(
                            mem,
                            &mut wide,
                            &mut draw_rc,
                            DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_NOPREFIX,
                        );
                    }
                    PreviewBody::Icon { bmp, note } => {
                        if let Some(icon) = bmp {
                            let icon_rc = RECT {
                                left: body_rc.left,
                                top: body_rc.top,
                                right: body_rc.right,
                                bottom: (body_rc.bottom - scaled(44)).max(body_rc.top + 64),
                            };
                            draw_bgra_centered(mem, icon, icon_rc);
                        }
                        SelectObject(mem, HGDIOBJ(font_sub.0));
                        SetTextColor(mem, COLORREF(0x00C6BEB4));
                        let mut note_rc = RECT {
                            left: body_rc.left,
                            top: body_rc.bottom - scaled(34),
                            right: body_rc.right,
                            bottom: body_rc.bottom,
                        };
                        let mut nw = to_wide_vec(note);
                        DrawTextW(
                            mem,
                            &mut nw,
                            &mut note_rc,
                            DT_SINGLELINE
                                | DT_VCENTER
                                | DT_END_ELLIPSIS
                                | DT_NOPREFIX
                                | windows::Win32::Graphics::Gdi::DT_CENTER,
                        );
                    }
                }
            }
            st.text_total_h = text_total_h;
            SelectObject(mem, old_font);
        });

        let _ = BitBlt(hdc, 0, 0, w, h, Some(mem), 0, 0, windows::Win32::Graphics::Gdi::SRCCOPY);
        SelectObject(mem, old_bmp);
        let _ = DeleteObject(HGDIOBJ(font_title.0));
        let _ = DeleteObject(HGDIOBJ(font_sub.0));
        let _ = DeleteObject(HGDIOBJ(font_code.0));
        let _ = DeleteObject(HGDIOBJ(bg_brush.0));
        let _ = DeleteObject(HGDIOBJ(hdr_brush.0));
        let _ = DeleteObject(HGDIOBJ(btn_brush.0));
        let _ = DeleteObject(HGDIOBJ(sep_brush.0));
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(mem);
        let _ = windows::Win32::Graphics::Gdi::EndPaint(hwnd, &ps);
    }
}

fn pt_in_rect(r: RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

unsafe extern "system" fn preview_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint_preview(hwnd);
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let mut pt = POINT::default();
            let over_btn = unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt).is_ok() && {
                    let _ = windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut pt);
                    with_state(|st| {
                        pt_in_rect(st.open_btn_rect, pt.x, pt.y)
                            || pt_in_rect(st.close_btn_rect, pt.x, pt.y)
                    })
                    .unwrap_or(false)
                }
            };
            if over_btn {
                if let Ok(c) = unsafe { LoadCursorW(None, IDC_HAND) } {
                    unsafe {
                        SetCursor(Some(c));
                    }
                    return LRESULT(1);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
        WM_LBUTTONDOWN => {
            let x = (lp.0 & 0xFFFF) as i16 as i32;
            let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
            with_state(|st| {
                if pt_in_rect(st.close_btn_rect, x, y) {
                    st.close_window();
                } else if pt_in_rect(st.open_btn_rect, x, y) {
                    let path = st.loaded.as_ref().map(|l| l.path.clone());
                    st.close_window();
                    if let Some(p) = path {
                        unsafe {
                            let _ = ShellExecuteW(
                                None,
                                w!("open"),
                                &HSTRING::from(p.as_str()),
                                None,
                                None,
                                SW_SHOWNORMAL,
                            );
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp.0 >> 16) & 0xFFFF) as i16 as i32;
            with_state(|st| {
                if matches!(
                    st.loaded.as_ref().map(|l| &l.body),
                    Some(PreviewBody::Text(_))
                ) {
                    st.scroll_y = (st.scroll_y - delta / 3).max(0);
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
            });
            LRESULT(0)
        }
        WM_DESTROY => {
            with_state(|st| {
                st.hwnd = HWND(std::ptr::null_mut());
            });
            PREVIEW_OPEN.store(false, Ordering::Relaxed);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

unsafe extern "system" fn host_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER if wp.0 == TIMER_FOLLOW => {
            with_state(|st| {
                if st.independent {
                    return;
                }
                let front = unsafe { GetForegroundWindow() };
                if Some(front) != st.explorer {
                    st.close_window();
                } else if !st.waiting {
                    st.request_load(st.explorer, None);
                }
            });
            LRESULT(0)
        }
        WM_APP_PREVIEW_SIGNAL => {
            if let Some(sig) = PreviewSignal::from_usize(wp.0) {
                with_state(|st| match sig {
                    PreviewSignal::Close => st.close_window(),
                    PreviewSignal::Toggle if st.explorer.is_some() || !st.hwnd.0.is_null() => {
                        st.close_window();
                    }
                    PreviewSignal::Toggle => {
                        let front = unsafe { GetForegroundWindow() };
                        if !is_files_window(front) {
                            return;
                        }
                        st.independent = false;
                        st.explorer = Some(front);
                        st.session += 1;
                        st.request_load(Some(front), None);
                        unsafe {
                            let _ = SetTimer(Some(hwnd), TIMER_FOLLOW, FOLLOW_POLL_MS, None);
                        }
                    }
                });
            }
            LRESULT(0)
        }
        WM_APP_PREVIEW_OPEN_PATH => {
            let path = DIRECT_PATH_SLOT
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            if let Some(p) = path {
                with_state(|st| {
                    st.close_window();
                    st.independent = true;
                    PREVIEW_INDEPENDENT.store(true, Ordering::Relaxed);
                    st.explorer = None;
                    st.session += 1;
                    st.request_load(None, Some(p));
                });
            }
            LRESULT(0)
        }
        WM_APP_PREVIEW_LOADED => {
            let items: Vec<LoadNews> = {
                let mut q = LOADED_NEWS_QUEUE.lock().unwrap_or_else(|e| e.into_inner());
                std::mem::take(&mut *q)
            };
            with_state(|st| {
                for n in items {
                    if n.session != st.session {
                        continue;
                    }
                    if !st.independent && st.explorer.is_none() {
                        continue;
                    }
                    st.waiting = false;
                    let Some(loaded) = n.loaded else {
                        if st.hwnd.0.is_null() {
                            st.close_window();
                        }
                        continue;
                    };
                    let anchor = st
                        .explorer
                        .unwrap_or_else(|| unsafe { GetForegroundWindow() });
                    if ensure_preview_window(st, anchor) {
                        st.loaded = Some(*loaded);
                        st.scroll_y = 0;
                        PREVIEW_OPEN.store(true, Ordering::Relaxed);
                        unsafe {
                            let _ = InvalidateRect(Some(st.hwnd), None, false);
                        }
                    } else {
                        st.close_window();
                    }
                }
            });
            LRESULT(0)
        }
        WM_APP_PREVIEW_CLOSE_ALL => {
            with_state(|st| st.close_window());
            LRESULT(0)
        }
        WM_DESTROY => {
            with_state(|st| st.close_window());
            unsafe {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

fn ensure_ui_host_thread() {
    if UI_TID.load(Ordering::Acquire) != 0 {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("island-quicklook-ui".into())
        .spawn(|| {
            let tid = unsafe { GetCurrentThreadId() };
            let (ask_tx, ask_rx) = channel::<LoadAsk>();
            let (ready_tx, ready_rx) = channel::<isize>();

            let Ok(hi) = (unsafe { GetModuleHandleW(None) }) else {
                return;
            };
            const HOST_CLASS: PCWSTR = w!("NimovayQuickLookHost");
            static HOST_ONCE: Once = Once::new();
            HOST_ONCE.call_once(|| unsafe {
                let wc = WNDCLASSEXW {
                    cbSize: size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(host_wnd_proc),
                    hInstance: hi.into(),
                    lpszClassName: HOST_CLASS,
                    ..Default::default()
                };
                RegisterClassExW(&wc);
            });
            let Ok(host_hwnd) = (unsafe {
                CreateWindowExW(
                    Default::default(),
                    HOST_CLASS,
                    w!("NimovayQuickLookHost"),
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
            }) else {
                return;
            };
            let host_hwnd_raw = host_hwnd.0 as isize;
            let _ = ready_tx.send(host_hwnd_raw);
            drop(ready_rx);

            let _worker = std::thread::Builder::new()
                .name("island-quicklook-load".into())
                .spawn(move || {
                    let host_hwnd = HWND(host_hwnd_raw as *mut _);
                    unsafe {
                        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                    }
                    while let Ok(mut ask) = ask_rx.recv() {
                        while let Ok(newer) = ask_rx.try_recv() {
                            ask = newer;
                        }
                        let path = if let Some(dp) = ask.direct_path {
                            Some(dp)
                        } else if let Some(eh) = ask.explorer {
                            selected_explorer_path(HWND(eh as *mut _))
                        } else {
                            None
                        };
                        let loaded = path
                            .filter(|p| ask.already_shown.as_ref() != Some(p))
                            .map(|p| Box::new(load_preview_content(&p)));
                        {
                            let mut q =
                                LOADED_NEWS_QUEUE.lock().unwrap_or_else(|e| e.into_inner());
                            q.push(LoadNews {
                                session: ask.session,
                                loaded,
                            });
                        }
                        unsafe {
                            let _ = PostMessageW(
                                Some(host_hwnd),
                                WM_APP_PREVIEW_LOADED,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                    unsafe {
                        CoUninitialize();
                    }
                });

            let state = Box::new(QuickLookWindowState {
                host_hwnd,
                ask_tx,
                explorer: None,
                independent: false,
                session: 0,
                waiting: false,
                loaded: None,
                scroll_y: 0,
                text_total_h: 0,
                open_btn_rect: RECT::default(),
                close_btn_rect: RECT::default(),
                hwnd: HWND(std::ptr::null_mut()),
            });
            let state_raw = Box::into_raw(state);
            STATE_PTR.store(state_raw as isize, Ordering::Release);
            UI_HWND.store(host_hwnd.0 as isize, Ordering::Release);
            UI_TID.store(tid, Ordering::Release);

            let mut msg = MSG::default();
            unsafe {
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let _ = DestroyWindow(host_hwnd);
            }

            UI_HWND.store(0, Ordering::Release);
            UI_TID.store(0, Ordering::Release);
            STATE_PTR.store(0, Ordering::Release);
            unsafe {
                drop(Box::from_raw(state_raw));
            }
        });
}

pub fn set_quick_look_enabled(enable: bool) -> bool {
    let _guard = MANAGER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    QUICK_LOOK_ENABLED.store(enable, Ordering::Release);
    if enable {
        ensure_ui_host_thread();
        ensure_key_hook_thread();
    } else {
        stop_key_hook_thread();
        let hwnd = UI_HWND.load(Ordering::Acquire);
        if hwnd != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(hwnd as *mut _)),
                    WM_APP_PREVIEW_CLOSE_ALL,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }
    enable
}

pub fn is_quick_look_enabled() -> bool {
    QUICK_LOOK_ENABLED.load(Ordering::Acquire)
}

pub fn preview_path_now(path: String) -> Result<(), String> {
    if path.trim().is_empty() || !Path::new(&path).exists() {
        return Err("Không tìm thấy tệp để xem nhanh.".into());
    }
    let _guard = MANAGER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ensure_ui_host_thread();
    ensure_key_hook_thread();
    // Chờ tối đa 400ms để host thread sẵn sàng ở lần đầu tiên.
    for _ in 0..40 {
        if UI_HWND.load(Ordering::Acquire) != 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let hwnd = UI_HWND.load(Ordering::Acquire);
    if hwnd == 0 {
        return Err("Không thể khởi tạo cửa sổ xem nhanh.".into());
    }
    *DIRECT_PATH_SLOT.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
    unsafe {
        let _ = PostMessageW(
            Some(HWND(hwnd as *mut _)),
            WM_APP_PREVIEW_OPEN_PATH,
            WPARAM(0),
            LPARAM(0),
        );
    }
    Ok(())
}

pub fn shutdown_quick_look() {
    let _guard = MANAGER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    QUICK_LOOK_ENABLED.store(false, Ordering::Release);
    stop_key_hook_thread();
    let hwnd = UI_HWND.load(Ordering::Acquire);
    if hwnd != 0 {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(hwnd as *mut _)),
                WM_APP_PREVIEW_CLOSE_ALL,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
    let tid = UI_TID.load(Ordering::Acquire);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_look_key_interpretation_respects_typing_and_modifiers() {
        let space = u32::from(VK_SPACE.0);
        let esc = u32::from(VK_ESCAPE.0);
        assert_eq!(
            interpret_preview_key(space, false, false, 5_000),
            Some(PreviewSignal::Toggle)
        );
        assert_eq!(interpret_preview_key(space, false, false, 300), None);
        assert_eq!(
            interpret_preview_key(space, false, true, 300),
            Some(PreviewSignal::Toggle)
        );
        assert_eq!(interpret_preview_key(space, true, false, 5_000), None);
        assert_eq!(
            interpret_preview_key(esc, false, true, 0),
            Some(PreviewSignal::Close)
        );
        assert_eq!(interpret_preview_key(esc, false, false, 5_000), None);
        assert_eq!(interpret_preview_key(esc, true, true, 0), None);
    }

    #[test]
    fn explorer_class_matchers_exclude_address_and_rename_boxes() {
        assert!(is_file_window_class("CabinetWClass"));
        assert!(is_file_window_class("Progman"));
        assert!(!is_file_window_class("Chrome_WidgetWin_1"));
        assert!(is_file_list_class("DirectUIHWND"));
        assert!(is_file_list_class("SysListView32"));
        assert!(!is_file_list_class("Edit"));
        assert!(!is_file_list_class("SysTreeView32"));
    }

    #[test]
    fn text_decoder_handles_utf8_utf16le_and_rejects_binary() {
        assert_eq!(
            decode_text_preview(b"\xEF\xBB\xBFXin chao", false).as_deref(),
            Some("Xin chao")
        );
        assert_eq!(
            decode_text_preview(&[0xFF, 0xFE, b'A', 0, b'B', 0], false).as_deref(),
            Some("AB")
        );
        assert_eq!(decode_text_preview(b"abc\x00def", false), None);
        // Cắt giữa ký tự UTF-8 3-byte khi truncated = true vẫn đọc được phần hợp lệ
        let s = "A\u{1EC7}".as_bytes();
        assert_eq!(
            decode_text_preview(&s[..s.len() - 1], true).as_deref(),
            Some("A")
        );
    }

    #[test]
    fn cloud_attr_and_size_formatting_work() {
        assert!(!is_cloud_only_attrs(0));
        assert!(is_cloud_only_attrs(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0));
        assert_eq!(format_size_vi(512), "512 B");
        assert_eq!(format_size_vi(2048), "2.0 KB");
    }

    #[test]
    fn quick_look_hook_key_classifier_skips_non_target_keys_fast() {
        let space = u32::from(VK_SPACE.0);
        let esc = u32::from(VK_ESCAPE.0);
        assert_eq!(
            classify_quick_look_hook_key(b'A' as u32, false, true),
            QuickLookHookKeyKind::ExplorerAlnum
        );
        assert_eq!(
            classify_quick_look_hook_key(space, false, true),
            QuickLookHookKeyKind::ToggleOrClose
        );
        assert_eq!(
            classify_quick_look_hook_key(esc, false, true),
            QuickLookHookKeyKind::Ignore
        );
        assert_eq!(
            classify_quick_look_hook_key(esc, true, true),
            QuickLookHookKeyKind::ToggleOrClose
        );
        assert_eq!(
            classify_quick_look_hook_key(0x0D, false, true),
            QuickLookHookKeyKind::Ignore
        );
        assert_eq!(
            classify_quick_look_hook_key(space, true, false),
            QuickLookHookKeyKind::Ignore
        );
    }
}
