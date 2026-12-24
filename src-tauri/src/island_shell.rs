use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::core::{w, s, BOOL, GUID, HSTRING};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, PROPERTYKEY, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmGetWindowAttribute, DwmIsCompositionEnabled,
    DwmSetWindowAttribute, DWMWINDOWATTRIBUTE, DWMWA_CLOAKED,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    IShellItem, SHAppBarMessage, SHCreateItemFromParsingName, SHGetNameFromIDList,
    ABM_GETAUTOHIDEBAREX, ABM_GETSTATE, ABM_GETTASKBARPOS, ABM_SETSTATE,
    APPBARDATA, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumChildWindows, EnumWindows, FindWindowW, FlashWindow, GetAncestor,
    GetClassNameW, GetForegroundWindow, GetSystemMetrics, GetWindow, GetWindowLongW,
    GetWindowPlacement, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow,
    IsIconic, IsWindow, IsWindowVisible, IsZoomed, PostMessageW, SetForegroundWindow, SetWindowPos,
    ShowWindowAsync, EVENT_OBJECT_SHOW, GA_ROOTOWNER, GWL_EXSTYLE, GW_OWNER, HWND_TOP,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_MAXIMIZE,
    SW_MINIMIZE, SW_RESTORE, SW_SHOW, WINDOWPLACEMENT, WINEVENT_OUTOFCONTEXT, WM_CLOSE,
    WM_COMMAND, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};
use winreg::enums::*;
use winreg::RegKey;

const HIDDEN_EXES: &[&str] = &[
    "conhost.exe",
    "shellexperiencehost.exe",
    "searchhost.exe",
    "textinputhost.exe",
    "startmenuexperiencehost.exe",
    "systemsettingsbroker.exe",
];

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ============================================================
// 1. WINDOW ENUMERATION & FRIENDLY NAMES
// ============================================================
#[derive(Clone, Debug, Serialize)]
pub struct OpenWindow {
    pub hwnd: isize,
    pub pid: u32,
    pub title: String,
    pub app_name: String,
    pub path: String,
    pub is_minimized: bool,
    pub is_foreground: bool,
    pub is_parked: bool,
    pub width: i32,
    pub height: i32,
}

static NAME_CACHE: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
static LAST_ACTIVE_FG: Mutex<Option<(isize, String, String)>> = Mutex::new(None);
static LAST_FG_MENU_CACHE: Mutex<Option<(isize, u32, String, ForegroundAppMenu)>> = Mutex::new(None);

pub(crate) fn fg_menu_cache_matches(
    cached_hwnd: isize,
    cached_pid: u32,
    cached_title: &str,
    hwnd: isize,
    pid: u32,
    is_uwp_host: bool,
    cur_title: &str,
) -> bool {
    cached_hwnd == hwnd
        && cached_pid == pid
        && pid != 0
        && (!is_uwp_host || cached_title == cur_title)
}

fn text_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn class_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub fn exe_path_of_pid(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(h);
        ok.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

fn aumid_of_hwnd(hwnd: HWND) -> Option<String> {
    const PKEY_AUMID: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3),
        pid: 5,
    };
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
        let mut pv = store.GetValue(&PKEY_AUMID).ok()?;
        let s = PropVariantToStringAlloc(&pv).ok().and_then(|p| {
            let txt = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            txt
        });
        let _ = PropVariantClear(&mut pv);
        s.filter(|t| !t.is_empty())
    }
}

fn read_unaligned_u16_vec(ptr: *const c_void, buf: &[u8], units: usize) -> Option<Vec<u16>> {
    if ptr.is_null() || units == 0 {
        return None;
    }
    let byte_len = units.checked_mul(2)?;
    let start_addr = buf.as_ptr() as usize;
    let end_addr = start_addr.checked_add(buf.len())?;
    let ptr_addr = ptr as usize;
    let ptr_end = ptr_addr.checked_add(byte_len)?;
    if ptr_addr < start_addr || ptr_end > end_addr {
        return None;
    }
    let mut out = Vec::with_capacity(units);
    for idx in 0..units {
        // SAFETY: verified ptr..ptr+units*2 lies inside buf.
        let val = unsafe { std::ptr::read_unaligned((ptr as *const u16).add(idx)) };
        out.push(val);
    }
    Some(out)
}

fn read_exe_file_description(path: &str) -> String {
    unsafe {
        let wide = HSTRING::from(path);
        let size = GetFileVersionInfoSizeW(&wide, None);
        if size == 0 || size > 4 * 1024 * 1024 {
            return String::new();
        }
        let mut buf = vec![0u8; size as usize];
        if GetFileVersionInfoW(&wide, None, size, buf.as_mut_ptr() as *mut _).is_err() {
            return String::new();
        }
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let lang = if VerQueryValueW(
            buf.as_ptr() as *const _,
            &HSTRING::from("\\VarFileInfo\\Translation"),
            &mut ptr,
            &mut len,
        )
        .as_bool()
            && len >= 4
        {
            if let Some(t) = read_unaligned_u16_vec(ptr, &buf, 2) {
                format!("{:04x}{:04x}", t[0], t[1])
            } else {
                "040904b0".to_string()
            }
        } else {
            "040904b0".to_string()
        };
        let key = HSTRING::from(format!("\\StringFileInfo\\{lang}\\FileDescription"));
        ptr = std::ptr::null_mut();
        len = 0;
        if VerQueryValueW(buf.as_ptr() as *const _, &key, &mut ptr, &mut len).as_bool() && len > 1 {
            if let Some(units) = read_unaligned_u16_vec(ptr, &buf, len as usize) {
                let nul_pos = units.iter().position(|&c| c == 0).unwrap_or(units.len());
                return String::from_utf16_lossy(&units[..nul_pos]).trim().to_string();
            }
        }
        String::new()
    }
}

pub fn friendly_app_name(path: &str) -> String {
    if let Some((_, title)) = path.split_once('?') {
        return title.trim().to_string();
    }
    if let Some(hit) = lock(&NAME_CACHE).get_or_insert_with(HashMap::new).get(path) {
        return hit.clone();
    }
    let val = if path.to_lowercase().starts_with("shell:appsfolder") {
        unsafe {
            let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let s = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(path), None)
                .ok()
                .and_then(|item| item.GetDisplayName(SIGDN_NORMALDISPLAY).ok())
                .and_then(|p| {
                    let t = p.to_string().ok();
                    CoTaskMemFree(Some(p.0 as *const _));
                    t
                })
                .unwrap_or_default()
                .trim()
                .to_string();
            if com {
                CoUninitialize();
            }
            s
        }
    } else if !path.to_lowercase().starts_with("shell:") {
        let desc = read_exe_file_description(path);
        if desc.is_empty() {
            Path::new(path)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        } else {
            desc
        }
    } else {
        String::new()
    };
    let clean = if val.is_empty() {
        Path::new(path.split('?').next().unwrap_or(path))
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Ứng dụng".into())
    } else {
        val
    };
    let mut cache = lock(&NAME_CACHE);
    let map = cache.get_or_insert_with(HashMap::new);
    if map.len() > 256 {
        map.clear();
    }
    map.insert(path.to_string(), clean.clone());
    clean
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut c_void, 4).is_ok()
            && cloaked != 0
    }
}

pub fn list_open_windows(own_pid: u32) -> Vec<OpenWindow> {
    struct Ctx {
        own_pid: u32,
        fg: isize,
        out: Vec<OpenWindow>,
    }
    unsafe extern "system" fn each(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut Ctx) };
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() || is_cloaked(hwnd) {
            return BOOL(1);
        }
        let title = text_of(hwnd);
        if title.is_empty() || title == "Program Manager" {
            return BOOL(1);
        }
        let ex = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
        let app_window = ex & WS_EX_APPWINDOW.0 != 0;
        if ex & WS_EX_TOOLWINDOW.0 != 0 && !app_window {
            return BOOL(1);
        }
        if !app_window {
            if let Ok(owner) = unsafe { GetWindow(hwnd, GW_OWNER) } {
                if !owner.0.is_null() && unsafe { IsWindowVisible(owner) }.as_bool() {
                    return BOOL(1);
                }
            }
        }
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if pid == 0 || pid == ctx.own_pid {
            return BOOL(1);
        }
        let Some(mut path) = exe_path_of_pid(pid) else { return BOOL(1) };
        let lower = path.to_lowercase();
        let file = lower.rsplit('\\').next().unwrap_or("");
        if HIDDEN_EXES.contains(&file) {
            return BOOL(1);
        }
        let class = class_of(hwnd);
        if file == "explorer.exe" && class != "CabinetWClass" && class != "ExploreWClass" {
            return BOOL(1);
        }
        if file == "applicationframehost.exe" {
            if class != "ApplicationFrameWindow" {
                return BOOL(1);
            }
            path = match aumid_of_hwnd(hwnd) {
                Some(id) => format!("shell:AppsFolder\\{id}"),
                None => format!("{path}?{title}"),
            };
        }
        let mut rect = RECT::default();
        let _ = unsafe { GetWindowRect(hwnd, &mut rect) };
        let parked = rect_is_parked(&rect);
        let app_name = friendly_app_name(&path);
        ctx.out.push(OpenWindow {
            hwnd: hwnd.0 as isize,
            pid,
            title,
            app_name,
            path,
            is_minimized: unsafe { IsIconic(hwnd) }.as_bool(),
            is_foreground: hwnd.0 as isize == ctx.fg,
            is_parked: parked,
            width: (rect.right - rect.left).max(0),
            height: (rect.bottom - rect.top).max(0),
        });
        BOOL(1)
    }

    let fg = unsafe { GetForegroundWindow() }.0 as isize;
    let mut ctx = Ctx {
        own_pid,
        fg,
        out: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    if let Some(active) = ctx.out.iter().find(|w| w.hwnd == fg) {
        *lock(&LAST_ACTIVE_FG) = Some((active.hwnd, active.app_name.clone(), active.path.clone()));
    }
    ctx.out
}

// ============================================================
// 2. LIVE WINDOW THUMBNAIL SNAPSHOT + WINDOW CONTROL
// ============================================================
fn should_attach_thread_input(me: u32, other: u32, fg_hung: bool, target_hung: bool) -> bool {
    other != 0 && other != me && !fg_hung && !target_hung
}

pub fn capture_window_thumb_b64(hwnd_val: isize, max_w: u32) -> Option<String> {
    let h = HWND(hwnd_val as *mut _);
    unsafe {
        if !IsWindow(Some(h)).as_bool()
            || !IsWindowVisible(h).as_bool()
            || IsIconic(h).as_bool()
            || IsHungAppWindow(h).as_bool()
        {
            return None;
        }
        let mut wr = RECT::default();
        GetWindowRect(h, &mut wr).ok()?;
        let (ww, wh) = (wr.right.saturating_sub(wr.left), wr.bottom.saturating_sub(wr.top));
        if ww < 60 || wh < 60 || ww > 3840 || wh > 2160 {
            return None;
        }
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let dc = CreateCompatibleDC(Some(screen));
        if dc.is_invalid() {
            ReleaseDC(None, screen);
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: ww,
                biHeight: -wh,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0);
        ReleaseDC(None, screen);
        let Ok(dib) = dib else {
            let _ = DeleteDC(dc);
            return None;
        };
        if bits.is_null() {
            let _ = DeleteObject(HGDIOBJ(dib.0));
            let _ = DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, HGDIOBJ(dib.0));
        let ok = PrintWindow(h, dc, PRINT_WINDOW_FLAGS(2)).as_bool();
        let out_img = if ok {
            let src = std::slice::from_raw_parts(bits as *const u8, (ww * wh * 4) as usize);
            let target_w = max_w.clamp(120, 480) as i32;
            let step = (ww / target_w).max(1);
            let (ow, oh) = ((ww / step).max(1), (wh / step).max(1));
            let mut down = vec![0u8; (ow * oh * 4) as usize];
            for y in 0..oh {
                let sy = y * step;
                for x in 0..ow {
                    let sx = x * step;
                    let si = ((sy * ww + sx) * 4) as usize;
                    let di = ((y * ow + x) * 4) as usize;
                    down[di] = src[si];
                    down[di + 1] = src[si + 1];
                    down[di + 2] = src[si + 2];
                    down[di + 3] = 255;
                }
            }
            let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let b64 = crate::island_search::bgra_to_png_data_url(ow as u32, oh as u32, &down);
            if com {
                CoUninitialize();
            }
            b64
        } else {
            None
        };
        SelectObject(dc, old);
        let _ = DeleteObject(HGDIOBJ(dib.0));
        let _ = DeleteDC(dc);
        out_img
    }
}

pub fn activate_window(hwnd_val: isize, toggle_minimize: bool) -> bool {
    let hwnd = HWND(hwnd_val as *mut _);
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return false;
        }
        if is_parked(hwnd_val) {
            unpark_hwnd(hwnd_val);
        }
        let fg = GetForegroundWindow();
        let is_front = fg == hwnd || GetAncestor(fg, GA_ROOTOWNER) == hwnd;
        if toggle_minimize && is_front && IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
            let _ = ShowWindowAsync(hwnd, SW_MINIMIZE);
            return true;
        }
        if !IsWindowVisible(hwnd).as_bool() {
            let _ = ShowWindowAsync(hwnd, SW_SHOW);
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindowAsync(hwnd, SW_RESTORE);
        }
        let target_hung = IsHungAppWindow(hwnd).as_bool();
        let fg_hung = !fg.0.is_null() && IsHungAppWindow(fg).as_bool();
        let me = GetCurrentThreadId();
        let other = GetWindowThreadProcessId(fg, None);
        let attached = should_attach_thread_input(me, other, fg_hung, target_hung)
            && AttachThreadInput(me, other, true).as_bool();
        if !target_hung {
            let _ = BringWindowToTop(hwnd);
        }
        let ok = SetForegroundWindow(hwnd).as_bool();
        if attached {
            let _ = AttachThreadInput(me, other, false);
        }
        if !ok {
            let _ = FlashWindow(hwnd, true);
        }
        ok
    }
}

fn is_blocked_shell_class(cls: &str) -> bool {
    matches!(
        cls,
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW"
    )
}

pub(crate) fn is_valid_non_broadcast_hwnd(hwnd_val: isize) -> bool {
    hwnd_val > 0 && hwnd_val != 0xFFFF
}

fn validate_external_window_target(hwnd_val: isize) -> Option<HWND> {
    if !is_valid_non_broadcast_hwnd(hwnd_val) {
        return None;
    }
    let hwnd = HWND(hwnd_val as *mut _);
    if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
        return None;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 || pid == std::process::id() {
        return None;
    }
    let cls = class_of(hwnd);
    if is_blocked_shell_class(&cls) {
        return None;
    }
    Some(hwnd)
}

pub fn close_window(hwnd_val: isize) {
    if let Some(hwnd) = validate_external_window_target(hwnd_val) {
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn minimize_window(hwnd_val: isize) {
    if let Some(hwnd) = validate_external_window_target(hwnd_val) {
        unsafe {
            let _ = ShowWindowAsync(hwnd, SW_MINIMIZE);
        }
    }
}

// ============================================================
// 3. FOREGROUND APP CONTEXTUAL MENUS (FOR RAIL TOP BAR)
// ============================================================
#[derive(Clone, Debug, Serialize)]
pub struct AppMenuItem {
    pub sep: bool,
    pub label: String,
    pub accel: String,
    pub vks: Vec<u16>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AppMenuGroup {
    pub title: String,
    pub items: Vec<AppMenuItem>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ForegroundAppMenu {
    pub hwnd: isize,
    pub app_name: String,
    pub path: String,
    pub groups: Vec<AppMenuGroup>,
}

const VK_C: u16 = 0x11;
const VK_S: u16 = 0x10;
const VK_A: u16 = 0x12;
const VK_W: u16 = 0x5B;
const VK_TAB: u16 = 0x09;
const VK_LEFT: u16 = 0x25;
const VK_UP: u16 = 0x26;
const VK_RIGHT: u16 = 0x27;
const VK_DOWN: u16 = 0x28;
const VK_DEL: u16 = 0x2E;
const VK_ENTER: u16 = 0x0D;
const VK_PLUS: u16 = 0xBB;
const VK_MINUS: u16 = 0xBD;
const VK_SLASH: u16 = 0xBF;
const VK_TICK: u16 = 0xC0;
const VK_SPACE: u16 = 0x20;
const VK_F2: u16 = 0x71;
const VK_F4: u16 = 0x73;
const VK_F5: u16 = 0x74;
const VK_F11: u16 = 0x7A;
const VK_F12: u16 = 0x7B;

fn m_item(label: &str, accel: &str, vks: &[u16]) -> AppMenuItem {
    AppMenuItem {
        sep: false,
        label: label.into(),
        accel: accel.into(),
        vks: vks.to_vec(),
    }
}

fn m_sep() -> AppMenuItem {
    AppMenuItem {
        sep: true,
        label: String::new(),
        accel: String::new(),
        vks: Vec::new(),
    }
}

fn m_group(title: &str, items: Vec<AppMenuItem>) -> AppMenuGroup {
    AppMenuGroup {
        title: title.into(),
        items,
    }
}

fn window_menu_group() -> AppMenuGroup {
    m_group(
        "Cửa sổ",
        vec![
            m_item("Thu nhỏ", "Win+↓", &[VK_W, VK_DOWN]),
            m_item("Phóng to", "Win+↑", &[VK_W, VK_UP]),
            m_sep(),
            m_item("Gắn nửa trái", "Win+←", &[VK_W, VK_LEFT]),
            m_item("Gắn nửa phải", "Win+→", &[VK_W, VK_RIGHT]),
            m_sep(),
            m_item("Đóng cửa sổ", "Alt+F4", &[VK_A, VK_F4]),
        ],
    )
}

pub fn app_menu_profile_for_path(path: &str) -> Vec<AppMenuGroup> {
    let exe = path
        .to_lowercase()
        .split('?')
        .next()
        .unwrap_or("")
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .to_string();

    let edit_std = m_group(
        "Chỉnh sửa",
        vec![
            m_item("Hoàn tác", "Ctrl+Z", &[VK_C, 0x5A]),
            m_item("Làm lại", "Ctrl+Y", &[VK_C, 0x59]),
            m_sep(),
            m_item("Cắt", "Ctrl+X", &[VK_C, 0x58]),
            m_item("Sao chép", "Ctrl+C", &[VK_C, 0x43]),
            m_item("Dán", "Ctrl+V", &[VK_C, 0x56]),
            m_item("Chọn tất cả", "Ctrl+A", &[VK_C, 0x41]),
            m_sep(),
            m_item("Tìm kiếm…", "Ctrl+F", &[VK_C, 0x46]),
        ],
    );

    match exe.as_str() {
        "chrome.exe" | "msedge.exe" | "brave.exe" | "firefox.exe" | "opera.exe" | "vivaldi.exe"
        | "arc.exe" | "zen.exe" | "librewolf.exe" | "thorium.exe" | "browser.exe" => vec![
            m_group(
                "Tệp",
                vec![
                    m_item("Tab mới", "Ctrl+T", &[VK_C, 0x54]),
                    m_item("Cửa sổ mới", "Ctrl+N", &[VK_C, 0x4E]),
                    m_item("Cửa sổ ẩn danh", "Ctrl+Shift+N", &[VK_C, VK_S, 0x4E]),
                    m_item("Mở lại tab đã đóng", "Ctrl+Shift+T", &[VK_C, VK_S, 0x54]),
                    m_sep(),
                    m_item("Lưu trang…", "Ctrl+S", &[VK_C, 0x53]),
                    m_item("In…", "Ctrl+P", &[VK_C, 0x50]),
                    m_sep(),
                    m_item("Đóng tab", "Ctrl+W", &[VK_C, 0x57]),
                ],
            ),
            edit_std,
            m_group(
                "Xem",
                vec![
                    m_item("Tải lại", "Ctrl+R", &[VK_C, 0x52]),
                    m_item("Toàn màn hình", "F11", &[VK_F11]),
                    m_item("Phóng to", "Ctrl++", &[VK_C, VK_PLUS]),
                    m_item("Thu nhỏ", "Ctrl+-", &[VK_C, VK_MINUS]),
                    m_item("Cỡ gốc", "Ctrl+0", &[VK_C, 0x30]),
                    m_sep(),
                    m_item("Công cụ lập trình", "Ctrl+Shift+I", &[VK_C, VK_S, 0x49]),
                ],
            ),
            m_group(
                "Lịch sử",
                vec![
                    m_item("Quay lại", "Alt+←", &[VK_A, VK_LEFT]),
                    m_item("Đi tiếp", "Alt+→", &[VK_A, VK_RIGHT]),
                    m_sep(),
                    m_item("Lịch sử duyệt web", "Ctrl+H", &[VK_C, 0x48]),
                    m_item("Tệp đã tải", "Ctrl+J", &[VK_C, 0x4A]),
                ],
            ),
            m_group(
                "Tab",
                vec![
                    m_item("Tab tiếp theo", "Ctrl+Tab", &[VK_C, VK_TAB]),
                    m_item("Tab trước đó", "Ctrl+Shift+Tab", &[VK_C, VK_S, VK_TAB]),
                    m_sep(),
                    m_item("Đánh dấu trang này", "Ctrl+D", &[VK_C, 0x44]),
                    m_item("Trình quản lý Dấu trang", "Ctrl+Shift+O", &[VK_C, VK_S, 0x4F]),
                ],
            ),
            window_menu_group(),
        ],
        "explorer.exe" => vec![
            m_group(
                "Tệp",
                vec![
                    m_item("Cửa sổ mới", "Ctrl+N", &[VK_C, 0x4E]),
                    m_item("Tab mới", "Ctrl+T", &[VK_C, 0x54]),
                    m_item("Thư mục mới", "Ctrl+Shift+N", &[VK_C, VK_S, 0x4E]),
                    m_sep(),
                    m_item("Thuộc tính", "Alt+Enter", &[VK_A, VK_ENTER]),
                    m_item("Đóng tab", "Ctrl+W", &[VK_C, 0x57]),
                ],
            ),
            m_group(
                "Chỉnh sửa",
                vec![
                    m_item("Hoàn tác", "Ctrl+Z", &[VK_C, 0x5A]),
                    m_sep(),
                    m_item("Cắt", "Ctrl+X", &[VK_C, 0x58]),
                    m_item("Sao chép", "Ctrl+C", &[VK_C, 0x43]),
                    m_item("Dán", "Ctrl+V", &[VK_C, 0x56]),
                    m_item("Chép đường dẫn", "Ctrl+Shift+C", &[VK_C, VK_S, 0x43]),
                    m_sep(),
                    m_item("Đổi tên", "F2", &[VK_F2]),
                    m_item("Xóa", "Del", &[VK_DEL]),
                ],
            ),
            m_group(
                "Xem",
                vec![
                    m_item("Làm mới", "F5", &[VK_F5]),
                    m_sep(),
                    m_item("Biểu tượng lớn", "Ctrl+Shift+2", &[VK_C, VK_S, 0x32]),
                    m_item("Danh sách", "Ctrl+Shift+5", &[VK_C, VK_S, 0x35]),
                    m_item("Chi tiết", "Ctrl+Shift+6", &[VK_C, VK_S, 0x36]),
                ],
            ),
            m_group(
                "Đi tới",
                vec![
                    m_item("Quay lại", "Alt+←", &[VK_A, VK_LEFT]),
                    m_item("Thư mục cha", "Alt+↑", &[VK_A, VK_UP]),
                    m_item("Thanh địa chỉ", "Alt+D", &[VK_A, 0x44]),
                ],
            ),
            window_menu_group(),
        ],
        "code.exe" | "cursor.exe" | "windsurf.exe" | "code - insiders.exe" | "vscodium.exe"
        | "zed.exe" => vec![
            m_group(
                "Tệp",
                vec![
                    m_item("Tệp mới", "Ctrl+N", &[VK_C, 0x4E]),
                    m_item("Cửa sổ mới", "Ctrl+Shift+N", &[VK_C, VK_S, 0x4E]),
                    m_item("Mở tệp…", "Ctrl+O", &[VK_C, 0x4F]),
                    m_sep(),
                    m_item("Lưu", "Ctrl+S", &[VK_C, 0x53]),
                    m_item("Lưu thành…", "Ctrl+Shift+S", &[VK_C, VK_S, 0x53]),
                    m_item("Đóng trình sửa", "Ctrl+W", &[VK_C, 0x57]),
                ],
            ),
            m_group(
                "Chỉnh sửa",
                vec![
                    m_item("Hoàn tác", "Ctrl+Z", &[VK_C, 0x5A]),
                    m_item("Làm lại", "Ctrl+Y", &[VK_C, 0x59]),
                    m_sep(),
                    m_item("Tìm kiếm", "Ctrl+F", &[VK_C, 0x46]),
                    m_item("Tìm trong dự án", "Ctrl+Shift+F", &[VK_C, VK_S, 0x46]),
                    m_item("Bật/Tắt ghi chú", "Ctrl+/", &[VK_C, VK_SLASH]),
                ],
            ),
            m_group(
                "Xem",
                vec![
                    m_item("Bảng lệnh…", "Ctrl+Shift+P", &[VK_C, VK_S, 0x50]),
                    m_item("Mở nhanh…", "Ctrl+P", &[VK_C, 0x50]),
                    m_sep(),
                    m_item("Trình duyệt tệp", "Ctrl+Shift+E", &[VK_C, VK_S, 0x45]),
                    m_item("Thanh bên", "Ctrl+B", &[VK_C, 0x42]),
                    m_item("Terminal", "Ctrl+`", &[VK_C, VK_TICK]),
                ],
            ),
            m_group(
                "Chạy",
                vec![
                    m_item("Bắt đầu Debug", "F5", &[VK_F5]),
                    m_item("Chạy không Debug", "Ctrl+F5", &[VK_C, VK_F5]),
                ],
            ),
            window_menu_group(),
        ],
        "winword.exe" | "excel.exe" | "powerpnt.exe" | "onenote.exe" => vec![
            m_group(
                "Tệp",
                vec![
                    m_item("Tạo mới", "Ctrl+N", &[VK_C, 0x4E]),
                    m_item("Mở…", "Ctrl+O", &[VK_C, 0x4F]),
                    m_item("Lưu", "Ctrl+S", &[VK_C, 0x53]),
                    m_item("Lưu thành…", "F12", &[VK_F12]),
                    m_item("In…", "Ctrl+P", &[VK_C, 0x50]),
                ],
            ),
            edit_std,
            m_group(
                "Định dạng",
                vec![
                    m_item("In đậm", "Ctrl+B", &[VK_C, 0x42]),
                    m_item("In nghiêng", "Ctrl+I", &[VK_C, 0x49]),
                    m_item("Gạch chân", "Ctrl+U", &[VK_C, 0x55]),
                    m_sep(),
                    m_item("Căn trái", "Ctrl+L", &[VK_C, 0x4C]),
                    m_item("Căn giữa", "Ctrl+E", &[VK_C, 0x45]),
                    m_item("Căn phải", "Ctrl+R", &[VK_C, 0x52]),
                ],
            ),
            window_menu_group(),
        ],
        "spotify.exe" => vec![
            m_group(
                "Phát lại",
                vec![
                    m_item("Phát / Tạm dừng", "Space", &[VK_SPACE]),
                    m_item("Bài tiếp theo", "Ctrl+→", &[VK_C, VK_RIGHT]),
                    m_item("Bài trước đó", "Ctrl+←", &[VK_C, VK_LEFT]),
                    m_sep(),
                    m_item("Tăng âm lượng", "Ctrl+↑", &[VK_C, VK_UP]),
                    m_item("Giảm âm lượng", "Ctrl+↓", &[VK_C, VK_DOWN]),
                ],
            ),
            edit_std,
            window_menu_group(),
        ],
        _ => vec![
            m_group(
                "Tệp",
                vec![
                    m_item("Mới", "Ctrl+N", &[VK_C, 0x4E]),
                    m_item("Mở…", "Ctrl+O", &[VK_C, 0x4F]),
                    m_item("Lưu", "Ctrl+S", &[VK_C, 0x53]),
                    m_item("In…", "Ctrl+P", &[VK_C, 0x50]),
                    m_sep(),
                    m_item("Đóng", "Ctrl+W", &[VK_C, 0x57]),
                ],
            ),
            edit_std,
            m_group(
                "Xem",
                vec![
                    m_item("Toàn màn hình", "F11", &[VK_F11]),
                    m_item("Phóng to", "Ctrl++", &[VK_C, VK_PLUS]),
                    m_item("Thu nhỏ", "Ctrl+-", &[VK_C, VK_MINUS]),
                ],
            ),
            window_menu_group(),
        ],
    }
}

pub fn get_foreground_app_menu(own_pid: u32) -> ForegroundAppMenu {
    let fg = unsafe { GetForegroundWindow() };
    let mut pid = 0u32;
    if !fg.0.is_null() {
        unsafe { GetWindowThreadProcessId(fg, Some(&mut pid)) };
    }
    let fg_hwnd = fg.0 as isize;
    if fg_hwnd != 0 && pid != 0 && pid != own_pid {
        if let Some((c_hwnd, c_pid, c_title, c_menu)) = lock(&LAST_FG_MENU_CACHE).clone() {
            let is_uwp = c_menu.path.starts_with("shell:AppsFolder\\")
                || c_menu
                    .path
                    .to_ascii_lowercase()
                    .contains("applicationframehost.exe");
            let cur_title = if is_uwp && c_hwnd == fg_hwnd && c_pid == pid {
                text_of(fg)
            } else {
                String::new()
            };
            if fg_menu_cache_matches(c_hwnd, c_pid, &c_title, fg_hwnd, pid, is_uwp, &cur_title) {
                return c_menu;
            }
        }
    }
    if pid != 0 && pid != own_pid {
        if let Some(mut path) = exe_path_of_pid(pid) {
            let file = path.rsplit('\\').next().unwrap_or("").to_lowercase();
            let title = text_of(fg);
            if file == "applicationframehost.exe" {
                if let Some(id) = aumid_of_hwnd(fg) {
                    path = format!("shell:AppsFolder\\{id}");
                } else if !title.is_empty() {
                    path = format!("{path}?{title}");
                }
            }
            if !HIDDEN_EXES.contains(&file.as_str()) {
                let app_name = friendly_app_name(&path);
                let hwnd = fg.0 as isize;
                *lock(&LAST_ACTIVE_FG) = Some((hwnd, app_name.clone(), path.clone()));
                let menu = ForegroundAppMenu {
                    hwnd,
                    app_name,
                    path: path.clone(),
                    groups: app_menu_profile_for_path(&path),
                };
                *lock(&LAST_FG_MENU_CACHE) = Some((hwnd, pid, title, menu.clone()));
                return menu;
            }
        }
    }
    if let Some((hwnd, app_name, path)) = lock(&LAST_ACTIVE_FG).clone() {
        return ForegroundAppMenu {
            hwnd,
            app_name,
            groups: app_menu_profile_for_path(&path),
            path,
        };
    }
    ForegroundAppMenu {
        hwnd: 0,
        app_name: "Finder Desktop".into(),
        path: String::new(),
        groups: app_menu_profile_for_path(""),
    }
}

pub(crate) fn is_allowed_menu_chord_for_path(path: &str, vks: &[u16]) -> bool {
    if vks.is_empty() || vks.len() > 4 {
        return false;
    }
    let check_groups = |groups: &[AppMenuGroup]| -> bool {
        groups
            .iter()
            .flat_map(|g| g.items.iter())
            .any(|item| !item.sep && item.vks == vks)
    };
    if check_groups(&app_menu_profile_for_path(path)) {
        return true;
    }
    !path.is_empty() && check_groups(&app_menu_profile_for_path(""))
}

pub(crate) fn validate_app_menu_shortcut_request(target_hwnd: isize, vks: &[u16]) -> bool {
    if vks.is_empty() || vks.len() > 4 {
        return false;
    }
    let path = if target_hwnd != 0 {
        let Some(hwnd) = validate_external_window_target(target_hwnd) else {
            return false;
        };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        exe_path_of_pid(pid).unwrap_or_default()
    } else {
        String::new()
    };
    is_allowed_menu_chord_for_path(&path, vks)
}

pub fn exec_app_menu_shortcut(target_hwnd: isize, vks: Vec<u16>) {
    if !validate_app_menu_shortcut_request(target_hwnd, &vks) {
        return;
    }
    if target_hwnd != 0 && unsafe { IsWindow(Some(HWND(target_hwnd as *mut _))) }.as_bool() {
        let _ = activate_window(target_hwnd, false);
        std::thread::sleep(Duration::from_millis(60));
    }
    crate::island_system::send_key_chord(&vks);
}

// ============================================================
// 4. VIRTUAL DESKTOPS (OVERVIEW)
// ============================================================
#[derive(Clone, Debug, Serialize)]
pub struct VirtualDesktopsInfo {
    pub names: Vec<String>,
    pub current: usize,
}

pub fn guid_text_le(b: &[u8]) -> String {
    format!(
        "{{{:02X}{:02X}{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        b[3], b[2], b[1], b[0], b[5], b[4], b[7], b[6], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

pub fn list_virtual_desktops() -> VirtualDesktopsInfo {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let base_path = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";
    let Ok(base) = hkcu.open_subkey(base_path) else {
        return VirtualDesktopsInfo {
            names: vec!["Desktop 1".into()],
            current: 0,
        };
    };
    let ids = base
        .get_raw_value("VirtualDesktopIDs")
        .map(|v| v.bytes)
        .unwrap_or_default();
    let cur = base
        .get_raw_value("CurrentVirtualDesktop")
        .map(|v| v.bytes)
        .unwrap_or_default();
    let mut names = Vec::new();
    let mut current = 0usize;
    for (i, chunk) in ids.chunks_exact(16).enumerate() {
        let g = guid_text_le(chunk);
        if cur.len() >= 16 && &cur[..16] == chunk {
            current = i;
        }
        let custom: Option<String> = hkcu
            .open_subkey(format!("{base_path}\\Desktops\\{g}"))
            .and_then(|k| k.get_value::<String, _>("Name"))
            .ok()
            .filter(|s| !s.trim().is_empty());
        names.push(custom.unwrap_or_else(|| format!("Desktop {}", i + 1)));
    }
    if names.is_empty() {
        names.push("Desktop 1".into());
    }
    VirtualDesktopsInfo { names, current }
}

pub fn virtual_desktop_action(action: &str) {
    match action {
        "prev" => crate::island_system::send_key_chord(&[0x5B, 0x11, 0x25]), // Win+Ctrl+Left
        "next" => crate::island_system::send_key_chord(&[0x5B, 0x11, 0x27]), // Win+Ctrl+Right
        "new" => crate::island_system::send_key_chord(&[0x5B, 0x11, 0x44]),  // Win+Ctrl+D
        "close" => crate::island_system::send_key_chord(&[0x5B, 0x11, 0x73]), // Win+Ctrl+F4
        s if s.starts_with("switch:") => {
            if let Ok(target) = s["switch:".len()..].parse::<usize>() {
                let info = list_virtual_desktops();
                let cur = info.current;
                if target < cur {
                    for _ in 0..(cur - target).min(8) {
                        crate::island_system::send_key_chord(&[0x5B, 0x11, 0x25]);
                        std::thread::sleep(Duration::from_millis(45));
                    }
                } else if target > cur {
                    for _ in 0..(target - cur).min(8) {
                        crate::island_system::send_key_chord(&[0x5B, 0x11, 0x27]);
                        std::thread::sleep(Duration::from_millis(45));
                    }
                }
            }
        }
        _ => {}
    }
}

// ============================================================
// 5. MAC-STYLE WINDOW SHORTCUTS
// ============================================================
pub fn cycle_same_app_windows(own_pid: u32, back: bool) {
    let fg = unsafe { GetForegroundWindow() }.0 as isize;
    let wins = list_open_windows(own_pid);
    let Some(cur_path) = wins.iter().find(|w| w.hwnd == fg).map(|w| w.path.to_lowercase()) else {
        return;
    };
    let group: Vec<isize> = wins
        .iter()
        .filter(|w| w.path.to_lowercase() == cur_path)
        .map(|w| w.hwnd)
        .collect();
    if group.len() < 2 {
        return;
    }
    let idx = group.iter().position(|h| *h == fg).unwrap_or(0);
    let next_idx = if back {
        (idx + group.len() - 1) % group.len()
    } else {
        (idx + 1) % group.len()
    };
    let _ = activate_window(group[next_idx], false);
}

pub fn hide_foreground_app(own_pid: u32) {
    let fg = unsafe { GetForegroundWindow() }.0 as isize;
    let wins = list_open_windows(own_pid);
    let Some(cur_path) = wins.iter().find(|w| w.hwnd == fg).map(|w| w.path.to_lowercase()) else {
        return;
    };
    for w in wins.iter().filter(|w| w.path.to_lowercase() == cur_path && !w.is_minimized) {
        minimize_window(w.hwnd);
    }
}

pub fn minimize_foreground_window(own_pid: u32) {
    let fg = unsafe { GetForegroundWindow() };
    if fg.0.is_null() {
        return;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(fg, Some(&mut pid)) };
    if pid != 0 && pid != own_pid {
        minimize_window(fg.0 as isize);
    }
}

pub fn quit_foreground_app(own_pid: u32) {
    let fg = unsafe { GetForegroundWindow() }.0 as isize;
    let wins = list_open_windows(own_pid);
    let Some(cur_path) = wins.iter().find(|w| w.hwnd == fg).map(|w| w.path.to_lowercase()) else {
        return;
    };
    let file = cur_path.rsplit(['\\', '/']).next().unwrap_or("");
    if matches!(
        file,
        "explorer.exe" | "dwm.exe" | "winlogon.exe" | "csrss.exe" | "searchhost.exe" | "shellexperiencehost.exe"
    ) {
        close_window(fg);
        return;
    }
    for w in wins.iter().filter(|w| w.path.to_lowercase() == cur_path) {
        close_window(w.hwnd);
    }
}

// ============================================================
// 6. SCENE (STAGE MANAGER) PARKING & CRASH RECOVERY
// ============================================================
const PARK_SLIVER: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParkedWin {
    pub hwnd: isize,
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub maximized: bool,
}

static PARKED_LIST: Mutex<Vec<ParkedWin>> = Mutex::new(Vec::new());
static SCENE_FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

fn rect_is_parked(r: &RECT) -> bool {
    r.right > 0 && r.right <= PARK_SLIVER + 2 && r.bottom > 0 && r.bottom <= PARK_SLIVER + 2 && r.left < -100 && r.top < -50
}

pub fn is_parked(hwnd_val: isize) -> bool {
    let mut r = RECT::default();
    unsafe { GetWindowRect(HWND(hwnd_val as *mut _), &mut r).is_ok() && rect_is_parked(&r) }
}

pub fn parse_parked_list(s: &str) -> Vec<ParkedWin> {
    s.lines()
        .filter_map(|l| {
            let v: Vec<i64> = l.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            (v.len() == 6).then(|| ParkedWin {
                hwnd: v[0] as isize,
                left: v[1] as i32,
                top: v[2] as i32,
                right: v[3] as i32,
                bottom: v[4] as i32,
                maximized: v[5] != 0,
            })
        })
        .collect()
}

pub fn serialize_parked_list(list: &[ParkedWin]) -> String {
    let mut s = String::new();
    for p in list {
        s.push_str(&format!(
            "{} {} {} {} {} {}\n",
            p.hwnd, p.left, p.top, p.right, p.bottom, p.maximized as u8
        ));
    }
    s
}

fn save_parked_file() {
    let path = lock(&SCENE_FILE).clone();
    let Some(path) = path else { return };
    let list = lock(&PARKED_LIST);
    if list.is_empty() {
        let _ = std::fs::remove_file(path);
    } else {
        let _ = std::fs::write(path, serialize_parked_list(&list));
    }
}

pub fn recover_leftover_scene(data_dir: &Path) {
    let f = data_dir.join("parked_windows.txt");
    *lock(&SCENE_FILE) = Some(f.clone());
    if let Ok(text) = std::fs::read_to_string(&f) {
        for p in parse_parked_list(&text) {
            if is_parked(p.hwnd) {
                unpark_entry(&p);
            }
        }
        let _ = std::fs::remove_file(f);
    }
}

fn park_hwnd(hwnd_val: isize) -> Option<ParkedWin> {
    let w = HWND(hwnd_val as *mut _);
    unsafe {
        if !IsWindow(Some(w)).as_bool() || IsIconic(w).as_bool() || IsHungAppWindow(w).as_bool() {
            return None;
        }
        let mut wp = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        GetWindowPlacement(w, &mut wp).ok()?;
        let maximized = IsZoomed(w).as_bool();
        let nr = wp.rcNormalPosition;
        let mut cur = RECT::default();
        GetWindowRect(w, &mut cur).ok()?;
        if rect_is_parked(&cur) {
            return None;
        }
        let (left, top, right, bottom) = if maximized {
            (nr.left, nr.top, nr.right, nr.bottom)
        } else {
            (cur.left, cur.top, cur.right, cur.bottom)
        };
        let pw = (cur.right - cur.left).max(200);
        let ph = (cur.bottom - cur.top).max(120);
        if maximized {
            let _ = ShowWindowAsync(w, SW_RESTORE);
        }
        let _ = SetWindowPos(
            w,
            None,
            PARK_SLIVER - pw,
            PARK_SLIVER - ph,
            pw,
            ph,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
        );
        Some(ParkedWin {
            hwnd: hwnd_val,
            left,
            top,
            right,
            bottom,
            maximized,
        })
    }
}

fn unpark_entry(p: &ParkedWin) {
    let w = HWND(p.hwnd as *mut _);
    unsafe {
        if !IsWindow(Some(w)).as_bool() {
            return;
        }
        let _ = SetWindowPos(
            w,
            None,
            p.left,
            p.top,
            (p.right - p.left).max(200),
            (p.bottom - p.top).max(120),
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
        );
        if p.maximized {
            let _ = ShowWindowAsync(w, SW_MAXIMIZE);
        }
    }
}

pub fn unpark_hwnd(hwnd_val: isize) {
    let entry = {
        let mut list = lock(&PARKED_LIST);
        if let Some(idx) = list.iter().position(|p| p.hwnd == hwnd_val) {
            Some(list.remove(idx))
        } else {
            None
        }
    };
    if let Some(p) = entry {
        unpark_entry(&p);
        save_parked_file();
    }
}

pub fn scene_focus_window(own_pid: u32, target_hwnd: isize, group_with_current: bool) {
    unpark_hwnd(target_hwnd);
    if !group_with_current {
        let wins = list_open_windows(own_pid);
        let mut list = lock(&PARKED_LIST);
        for w in wins {
            if w.hwnd != target_hwnd && !w.is_minimized && !w.is_parked {
                if let Some(p) = park_hwnd(w.hwnd) {
                    list.retain(|x| x.hwnd != p.hwnd);
                    list.push(p);
                }
            }
        }
        drop(list);
        save_parked_file();
    }
    let _ = activate_window(target_hwnd, false);
}

pub fn scene_tuck_all(own_pid: u32) {
    let wins = list_open_windows(own_pid);
    let mut list = lock(&PARKED_LIST);
    for w in wins {
        if !w.is_minimized && !w.is_parked {
            if let Some(p) = park_hwnd(w.hwnd) {
                list.retain(|x| x.hwnd != p.hwnd);
                list.push(p);
            }
        }
    }
    drop(list);
    save_parked_file();
}

pub fn scene_unpark_all() -> usize {
    let entries: Vec<ParkedWin> = {
        let mut list = lock(&PARKED_LIST);
        list.drain(..).collect()
    };
    let count = entries.len();
    for p in entries {
        unpark_entry(&p);
    }
    save_parked_file();
    count
}

// ============================================================
// 7. SAFE WINDOWS TASKBAR HIDE, CONFLICT GUARD & GUARANTEED RESTORE
// ============================================================
const PRIMARY_TB_CLASS: &str = "Shell_TrayWnd";
const SECONDARY_TB_CLASS: &str = "Shell_SecondaryTrayWnd";
const ABS_AUTOHIDE_FLAG: i32 = 1;
const ABS_ALWAYSONTOP_FLAG: i32 = 2;
const TB_MARKER_FILE: &str = "taskbar_marker.txt";

static TASKBAR_HIDDEN: AtomicBool = AtomicBool::new(false);
static TB_ENFORCER_WANTED_PID: AtomicU32 = AtomicU32::new(0);
static TB_HOOKS: Mutex<Vec<isize>> = Mutex::new(Vec::new());
static TB_HOOKED_PID: AtomicU32 = AtomicU32::new(0);
static LAST_DISPLAY_WAKE_MS: AtomicU64 = AtomicU64::new(0);
const DISPLAY_WAKE_SETTLE_MS: u64 = 2500;

fn shell_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn is_within_display_wake_settle(now_ms: u64, last_wake_ms: u64) -> bool {
    last_wake_ms != 0 && now_ms >= last_wake_ms && now_ms.saturating_sub(last_wake_ms) < DISPLAY_WAKE_SETTLE_MS
}

pub fn mark_display_wake_event() {
    LAST_DISPLAY_WAKE_MS.store(shell_epoch_ms(), Ordering::Release);
}

#[cfg(test)]
pub fn reset_display_wake_event_for_test() {
    LAST_DISPLAY_WAKE_MS.store(0, Ordering::Release);
}

pub fn is_display_wake_settling() -> bool {
    is_within_display_wake_settle(shell_epoch_ms(), LAST_DISPLAY_WAKE_MS.load(Ordering::Acquire))
}

pub fn is_explorer_autohide_conflict_dialog(
    exe_name: &str,
    class_name: &str,
    title: &str,
    body_text: &str,
) -> bool {
    if !exe_name.trim().eq_ignore_ascii_case("explorer.exe") {
        return false;
    }
    if class_name.trim() != "#32770" {
        return false;
    }
    let title_l = title.trim().to_ascii_lowercase();
    if !(title_l == "taskbar" || title_l.contains("taskbar") || title_l.contains("thanh tác vụ")) {
        return false;
    }
    let body_l = body_text.to_ascii_lowercase();
    body_l.contains("auto-hide toolbar")
        && (body_l.contains("already hidden on this side")
            || body_l.contains("only one auto-hide toolbar per side"))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskbarConflictInfo {
    pub edge: u32,
    pub edge_name: String,
    pub hwnd: isize,
    pub class_name: String,
    pub process_name: String,
    pub pid: u32,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarHideMode {
    #[default]
    Autohide,
    Complete,
    CompleteNoAutohide,
}

impl TaskbarHideMode {
    pub fn from_opt(raw: Option<&str>) -> Self {
        match raw.map(str::trim).unwrap_or("") {
            "complete_no_autohide" | "window_only" | "safe_complete" => Self::CompleteNoAutohide,
            "complete" | "full" | "force" => Self::Complete,
            _ => Self::Autohide,
        }
    }

    pub fn hides_windows(self) -> bool {
        matches!(self, Self::Complete | Self::CompleteNoAutohide)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskbarHideStatus {
    pub active: bool,
    pub desired_hidden: bool,
    pub status: String,
    #[serde(default)]
    pub mode: TaskbarHideMode,
    pub changed_autohide: bool,
    pub original_ab: Option<i32>,
    pub primary_hwnd: isize,
    pub explorer_pid: u32,
    pub secondary_count: usize,
    pub conflict: Option<TaskbarConflictInfo>,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskbarMarkerV2 {
    pub version: u32,
    pub original_ab: i32,
    pub changed_autohide: bool,
    #[serde(default)]
    pub mode: TaskbarHideMode,
    pub primary_hwnd: isize,
    pub explorer_pid: u32,
    pub edge: u32,
    pub legacy_pos: Option<(i32, i32)>,
}

fn edge_label_vi(edge: u32) -> &'static str {
    match edge {
        0 => "Cạnh trái",
        1 => "Cạnh trên",
        2 => "Cạnh phải",
        _ => "Cạnh dưới",
    }
}

pub fn parse_tb_marker(text: &str) -> Option<(i32, Option<(i32, i32)>)> {
    let mut parts = text.split_whitespace();
    let ab = parts.next()?.parse::<i32>().ok()?;
    let pos = match (parts.next(), parts.next()) {
        (Some(x), Some(y)) => match (x.parse::<i32>(), y.parse::<i32>()) {
            (Ok(x), Ok(y)) => Some((x, y)),
            _ => None,
        },
        _ => None,
    };
    Some((ab, pos))
}

pub fn parse_tb_marker_v2(text: &str) -> Option<TaskbarMarkerV2> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('{') {
        if let Ok(m) = serde_json::from_str::<TaskbarMarkerV2>(trimmed) {
            return Some(m);
        }
    }
    let (ab, pos) = parse_tb_marker(trimmed)?;
    Some(TaskbarMarkerV2 {
        version: 1,
        original_ab: ab,
        changed_autohide: (ab & ABS_AUTOHIDE_FLAG) == 0,
        mode: TaskbarHideMode::Complete,
        primary_hwnd: 0,
        explorer_pid: 0,
        edge: 3,
        legacy_pos: pos,
    })
}

pub(crate) trait TaskbarShellOps {
    fn find_primary_taskbar(&self) -> Option<isize>;
    fn list_secondary_taskbars(&self) -> Vec<isize>;
    fn window_pid(&self, hwnd: isize) -> u32;
    fn is_window_valid(&self, hwnd: isize) -> bool;
    fn is_window_visible(&self, hwnd: isize) -> bool;
    fn window_class(&self, hwnd: isize) -> String;
    fn window_rect(&self, hwnd: isize) -> Option<(i32, i32, i32, i32)>;
    fn monitor_rect(&self, hwnd: isize) -> Option<(i32, i32, i32, i32)>;
    fn virtual_screen_rect(&self) -> (i32, i32, i32, i32);
    fn get_appbar_state(&self, primary_hwnd: isize) -> i32;
    fn set_appbar_state(&self, primary_hwnd: isize, state: i32);
    fn get_taskbar_pos(&self, primary_hwnd: isize) -> Option<(u32, (i32, i32, i32, i32))>;
    fn get_autohide_bar_ex(&self, edge: u32, monitor_rect: (i32, i32, i32, i32)) -> isize;
    fn query_process_name(&self, pid: u32) -> String;
    fn show_window_async(&self, hwnd: isize, show: bool);
    fn rescue_offscreen_window(&self, hwnd: isize, x: i32, y: i32);
}

struct RealTaskbarShellOps;

impl TaskbarShellOps for RealTaskbarShellOps {
    fn monitor_rect(&self, hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            let monitor = MonitorFromWindow(HWND(hwnd as *mut _), MONITOR_DEFAULTTONEAREST);
            if GetMonitorInfoW(monitor, &mut info).as_bool() {
                let r = info.rcMonitor;
                Some((r.left, r.top, r.right, r.bottom))
            } else {
                None
            }
        }
    }
    fn find_primary_taskbar(&self) -> Option<isize> {
        unsafe { FindWindowW(w!("Shell_TrayWnd"), None).ok() }
            .filter(|h| !h.0.is_null())
            .map(|h| h.0 as isize)
    }

    fn list_secondary_taskbars(&self) -> Vec<isize> {
        unsafe extern "system" fn each(hwnd: HWND, lp: LPARAM) -> BOOL {
            let out = unsafe { &mut *(lp.0 as *mut Vec<isize>) };
            if class_of(hwnd) == SECONDARY_TB_CLASS {
                out.push(hwnd.0 as isize);
            }
            BOOL(1)
        }
        let mut out = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&mut out as *mut Vec<isize> as isize));
        }
        out
    }

    fn window_pid(&self, hwnd: isize) -> u32 {
        let mut pid = 0u32;
        if hwnd != 0 {
            unsafe { GetWindowThreadProcessId(HWND(hwnd as *mut _), Some(&mut pid)) };
        }
        pid
    }

    fn is_window_valid(&self, hwnd: isize) -> bool {
        hwnd != 0 && unsafe { IsWindow(Some(HWND(hwnd as *mut _))).as_bool() }
    }

    fn is_window_visible(&self, hwnd: isize) -> bool {
        hwnd != 0 && unsafe { IsWindowVisible(HWND(hwnd as *mut _)).as_bool() }
    }

    fn window_class(&self, hwnd: isize) -> String {
        if hwnd == 0 {
            return String::new();
        }
        class_of(HWND(hwnd as *mut _))
    }

    fn window_rect(&self, hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        if hwnd == 0 {
            return None;
        }
        let mut r = RECT::default();
        if unsafe { GetWindowRect(HWND(hwnd as *mut _), &mut r) }.is_ok() {
            Some((r.left, r.top, r.right, r.bottom))
        } else {
            None
        }
    }

    fn virtual_screen_rect(&self) -> (i32, i32, i32, i32) {
        unsafe {
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let w = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(640);
            let h = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(480);
            (x, y, x + w, y + h)
        }
    }

    fn get_appbar_state(&self, primary_hwnd: isize) -> i32 {
        let mut ab_data = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: HWND(primary_hwnd as *mut _),
            ..Default::default()
        };
        unsafe { SHAppBarMessage(ABM_GETSTATE, &mut ab_data) as i32 }
    }

    fn set_appbar_state(&self, primary_hwnd: isize, state: i32) {
        let mut d = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: HWND(primary_hwnd as *mut _),
            lParam: LPARAM(state.max(0) as isize),
            ..Default::default()
        };
        unsafe {
            SHAppBarMessage(ABM_SETSTATE, &mut d);
        }
    }

    fn get_taskbar_pos(&self, primary_hwnd: isize) -> Option<(u32, (i32, i32, i32, i32))> {
        let mut d = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: HWND(primary_hwnd as *mut _),
            ..Default::default()
        };
        if unsafe { SHAppBarMessage(ABM_GETTASKBARPOS, &mut d) } != 0 {
            Some((d.uEdge, (d.rc.left, d.rc.top, d.rc.right, d.rc.bottom)))
        } else {
            None
        }
    }

    fn get_autohide_bar_ex(&self, edge: u32, monitor_rect: (i32, i32, i32, i32)) -> isize {
        let mut d_ex = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            uEdge: edge,
            rc: RECT {
                left: monitor_rect.0,
                top: monitor_rect.1,
                right: monitor_rect.2,
                bottom: monitor_rect.3,
            },
            ..Default::default()
        };
        // The legacy query has no monitor identity and can return the wrong owner.
        unsafe { SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut d_ex) as isize }
    }

    fn query_process_name(&self, pid: u32) -> String {
        if pid == 0 {
            return String::new();
        }
        unsafe {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return String::new();
            };
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                h,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(h);
            if !ok || len == 0 {
                return String::new();
            }
            let full = String::from_utf16_lossy(&buf[..len as usize]);
            Path::new(&full)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&full)
                .to_string()
        }
    }

    fn show_window_async(&self, hwnd: isize, show: bool) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let _ = ShowWindowAsync(HWND(hwnd as *mut _), if show { SW_SHOW } else { SW_HIDE });
        }
    }

    fn rescue_offscreen_window(&self, hwnd: isize, x: i32, y: i32) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let _ = SetWindowPos(
                HWND(hwnd as *mut _),
                Some(HWND_TOP),
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }
    }
}

#[derive(Default)]
pub(crate) struct TaskbarHideController {
    active: bool,
    desired_hidden: bool,
    status: String,
    mode: TaskbarHideMode,
    original_ab: Option<i32>,
    changed_autohide: bool,
    primary_hwnd: isize,
    explorer_pid: u32,
    secondary_count: usize,
    edge: u32,
    marker_path: Option<PathBuf>,
    conflict: Option<TaskbarConflictInfo>,
    message: String,
}

static TB_CONTROLLER: Mutex<TaskbarHideController> = Mutex::new(TaskbarHideController {
    active: false,
    desired_hidden: false,
    status: String::new(),
    mode: TaskbarHideMode::Autohide,
    original_ab: None,
    changed_autohide: false,
    primary_hwnd: 0,
    explorer_pid: 0,
    secondary_count: 0,
    edge: 3,
    marker_path: None,
    conflict: None,
    message: String::new(),
});

fn is_taskbar_class(cls: &str) -> bool {
    cls == PRIMARY_TB_CLASS || cls == SECONDARY_TB_CLASS
}

fn is_rect_stuck_offscreen(rc: (i32, i32, i32, i32), vscreen: (i32, i32, i32, i32)) -> bool {
    rc.0 <= vscreen.0 - 2000 || rc.1 <= vscreen.1 - 2000
}

impl TaskbarHideController {
    fn snapshot(&self) -> TaskbarHideStatus {
        let st = if self.status.is_empty() {
            if self.conflict.is_some() {
                "conflict".to_string()
            } else if self.active {
                "hidden".to_string()
            } else {
                "inactive".to_string()
            }
        } else {
            self.status.clone()
        };
        TaskbarHideStatus {
            active: self.active,
            desired_hidden: self.desired_hidden,
            status: st,
            mode: self.mode,
            changed_autohide: self.changed_autohide,
            original_ab: self.original_ab,
            primary_hwnd: self.primary_hwnd,
            explorer_pid: self.explorer_pid,
            secondary_count: self.secondary_count,
            conflict: self.conflict.clone(),
            message: self.message.clone(),
        }
    }

    fn detect_conflict<O: TaskbarShellOps>(
        ops: &O,
        primary: isize,
        secondaries: &[isize],
    ) -> (u32, Option<TaskbarConflictInfo>) {
        let (primary_edge, primary_rc) = ops
            .get_taskbar_pos(primary)
            .unwrap_or_else(|| (3, ops.window_rect(primary).unwrap_or((0, 1032, 1920, 1080))));

        let _ = primary_rc;
        // ABM_GETAUTOHIDEBAREX requires the full monitor rectangle, not the
        // narrow taskbar rectangle. Probe all edges, including negative-DPI layouts.
        let mut probes = Vec::new();
        for hwnd in std::iter::once(primary).chain(secondaries.iter().copied()) {
            if let Some(rc) = ops.monitor_rect(hwnd) {
                for edge in 0..4 {
                    if !probes.contains(&(edge, rc)) {
                        probes.push((edge, rc));
                    }
                }
            }
        }

        for (edge, rc) in probes {
            let owner = ops.get_autohide_bar_ex(edge, rc);
            if owner != 0 && ops.is_window_valid(owner) {
                let cls = ops.window_class(owner);
                if !is_taskbar_class(&cls) || ops.window_pid(owner) != ops.window_pid(primary) {
                    let pid = ops.window_pid(owner);
                    let proc_name = ops.query_process_name(pid);
                    return (
                        primary_edge,
                        Some(TaskbarConflictInfo {
                            edge,
                            edge_name: edge_label_vi(edge).to_string(),
                            hwnd: owner,
                            class_name: cls,
                            process_name: proc_name,
                            pid,
                        }),
                    );
                }
            }
        }
        (primary_edge, None)
    }

    fn write_marker(path: &Path, marker: &TaskbarMarkerV2) {
        if let Ok(json) = serde_json::to_string_pretty(marker) {
            let _ = std::fs::write(path, json);
        }
    }

    fn hide_all_visible<O: TaskbarShellOps>(ops: &O, primary: isize, secondaries: &[isize]) {
        if ops.is_window_visible(primary) {
            ops.show_window_async(primary, false);
        }
        for &s in secondaries {
            if ops.is_window_visible(s) {
                ops.show_window_async(s, false);
            }
        }
    }

    fn show_and_rescue<O: TaskbarShellOps>(
        ops: &O,
        primary: Option<isize>,
        secondaries: &[isize],
        fallback_pos: Option<(i32, i32)>,
    ) {
        let vscreen = ops.virtual_screen_rect();
        if let Some(p) = primary {
            let mut rescued = false;
            if let Some(rc) = ops.window_rect(p) {
                if is_rect_stuck_offscreen(rc, vscreen) {
                    let (rx, ry) = fallback_pos
                        .filter(|&(x, y)| x > vscreen.0 - 2000 && y > vscreen.1 - 2000)
                        .unwrap_or((vscreen.0, (vscreen.3 - 48).max(vscreen.1)));
                    ops.rescue_offscreen_window(p, rx, ry);
                    rescued = true;
                }
            }
            if rescued || !ops.is_window_visible(p) {
                ops.show_window_async(p, true);
            }
        }
        for &s in secondaries {
            let mut rescued = false;
            if let Some(rc) = ops.window_rect(s) {
                if is_rect_stuck_offscreen(rc, vscreen) {
                    ops.rescue_offscreen_window(s, vscreen.0, vscreen.1);
                    rescued = true;
                }
            }
            if rescued || !ops.is_window_visible(s) {
                ops.show_window_async(s, true);
            }
        }
    }

    #[allow(dead_code)]
    pub fn set_hidden<O: TaskbarShellOps>(
        &mut self,
        ops: &O,
        hide: bool,
        data_dir: &Path,
    ) -> Result<bool, String> {
        self.set_hidden_with_mode(ops, hide, TaskbarHideMode::Complete, data_dir)
    }

    pub fn set_hidden_with_mode<O: TaskbarShellOps>(
        &mut self,
        ops: &O,
        hide: bool,
        mode: TaskbarHideMode,
        data_dir: &Path,
    ) -> Result<bool, String> {
        if !hide {
            self.restore(ops);
            return Ok(false);
        }

        self.desired_hidden = true;
        let Some(p) = ops.find_primary_taskbar() else {
            self.status = "error".into();
            self.active = false;
            self.mode = mode;
            self.message = "Không tìm thấy thanh Taskbar Windows".into();
            TASKBAR_HIDDEN.store(false, Ordering::Relaxed);
            TB_ENFORCER_WANTED_PID.store(0, Ordering::Release);
            return Err(self.message.clone());
        };

        let secondaries = ops.list_secondary_taskbars();
        let pid = ops.window_pid(p);

        // Idempotent fast path when already active in the exact mode on the same Explorer taskbar
        let autohide_still_set = mode == TaskbarHideMode::CompleteNoAutohide
            || (ops.get_appbar_state(p) & ABS_AUTOHIDE_FLAG) != 0;
        if self.active
            && self.mode == mode
            && self.primary_hwnd == p
            && self.explorer_pid == pid
            && pid != 0
            && autohide_still_set
        {
            if mode.hides_windows() {
                Self::hide_all_visible(ops, p, &secondaries);
                TASKBAR_HIDDEN.store(true, Ordering::Relaxed);
                TB_ENFORCER_WANTED_PID.store(pid, Ordering::Release);
            } else {
                TASKBAR_HIDDEN.store(false, Ordering::Relaxed);
                TB_ENFORCER_WANTED_PID.store(0, Ordering::Release);
            }
            self.secondary_count = secondaries.len();
            self.status = "hidden".into();
            return Ok(true);
        }

        let (edge, original_ab, changed_autohide) = if mode == TaskbarHideMode::CompleteNoAutohide {
            let edge = ops.get_taskbar_pos(p).map(|(e, _)| e).unwrap_or(3);
            let cur_ab = ops.get_appbar_state(p);
            let original_ab = self.original_ab.unwrap_or(cur_ab);
            if self.changed_autohide && (original_ab & ABS_AUTOHIDE_FLAG) == 0 && cur_ab != original_ab {
                ops.set_appbar_state(p, original_ab);
            }
            (edge, original_ab, false)
        } else {
            let (edge, conflict_opt) = Self::detect_conflict(ops, p, &secondaries);
            if let Some(conflict) = conflict_opt {
                self.active = false;
                self.desired_hidden = false;
                self.status = "conflict".into();
                self.mode = mode;
                self.conflict = Some(conflict.clone());
                self.primary_hwnd = p;
                self.explorer_pid = pid;
                self.secondary_count = secondaries.len();
                self.message = format_conflict_message(&conflict);
                TASKBAR_HIDDEN.store(false, Ordering::Relaxed);
                TB_ENFORCER_WANTED_PID.store(0, Ordering::Release);
                return Ok(false);
            }

            let cur_ab = ops.get_appbar_state(p);
            let original_ab = self.original_ab.unwrap_or(cur_ab);
            let already_autohide = (cur_ab & ABS_AUTOHIDE_FLAG) != 0;
            let mut changed_autohide = self.changed_autohide;

            if !already_autohide {
                let taskbars: Vec<_> = std::iter::once(p).chain(secondaries.iter().copied()).collect();
                let stale_explorer_owner = taskbars.iter().any(|h| {
                    let Some(rc) = ops.monitor_rect(*h) else { return true; };
                    (0..4).any(|edge| {
                        let owner = ops.get_autohide_bar_ex(edge, rc);
                        owner != 0 && ops.is_window_valid(owner) && !taskbars.contains(&owner)
                    })
                });
                if stale_explorer_owner || is_display_wake_settling() {
                    if mode == TaskbarHideMode::Autohide {
                        self.active = false;
                        self.mode = mode;
                        self.status = "waiting".into();
                        self.message = "Windows đang khôi phục Taskbar; Nimovay không đăng ký Tự ẩn lần nữa để tránh xung đột.".into();
                        TASKBAR_HIDDEN.store(false, Ordering::Relaxed);
                        TB_ENFORCER_WANTED_PID.store(0, Ordering::Release);
                        return Ok(false);
                    }
                    // In Complete hide mode, skip ABM_SETSTATE when Explorer edge registration is stale
                    // or still settling after display wake, and still hide taskbar windows cleanly.
                    changed_autohide = false;
                } else {
                    let target_ab = (cur_ab & ABS_ALWAYSONTOP_FLAG) | ABS_AUTOHIDE_FLAG;
                    ops.set_appbar_state(p, target_ab);
                    changed_autohide = true;
                }
            } else if self.original_ab.is_none() {
                changed_autohide = false;
            }
            (edge, original_ab, changed_autohide)
        };

        let marker_path = data_dir.join(TB_MARKER_FILE);
        let marker = TaskbarMarkerV2 {
            version: 2,
            original_ab,
            changed_autohide,
            mode,
            primary_hwnd: p,
            explorer_pid: pid,
            edge,
            legacy_pos: None,
        };
        Self::write_marker(&marker_path, &marker);

        let was_complete = self.active && self.mode.hides_windows();

        if mode.hides_windows() {
            Self::hide_all_visible(ops, p, &secondaries);
            TASKBAR_HIDDEN.store(true, Ordering::Relaxed);
            TB_ENFORCER_WANTED_PID.store(pid, Ordering::Release);
        } else {
            // Reset enforcer first so Windows Explorer auto-hide reveals on mouse hover.
            TASKBAR_HIDDEN.store(false, Ordering::Relaxed);
            TB_ENFORCER_WANTED_PID.store(0, Ordering::Release);
            if was_complete
                || !ops.is_window_visible(p)
                || secondaries.iter().any(|&s| !ops.is_window_visible(s))
            {
                Self::show_and_rescue(ops, Some(p), &secondaries, None);
            }
        }

        self.active = true;
        self.status = "hidden".into();
        self.mode = mode;
        self.original_ab = Some(original_ab);
        self.changed_autohide = changed_autohide;
        self.primary_hwnd = p;
        self.explorer_pid = pid;
        self.secondary_count = secondaries.len();
        self.edge = edge;
        self.marker_path = Some(marker_path);
        self.conflict = None;
        self.message = match mode {
            TaskbarHideMode::Autohide => {
                if changed_autohide {
                    "Đang bật Tự ẩn Taskbar Windows (lia chuột xuống cạnh màn hình để mở lên; tương thích Kính Taskbar).".into()
                } else {
                    "Đang giữ chế độ Tự ẩn Taskbar sẵn có của Windows (lia chuột xuống cạnh màn hình để mở lên; tương thích Kính Taskbar).".into()
                }
            }
            TaskbarHideMode::Complete => {
                if changed_autohide {
                    "Đang ẩn hoàn toàn thanh Taskbar Windows gốc (không hiện khi lia chuột).".into()
                } else {
                    "Đang ẩn hoàn toàn Taskbar Windows (giữ nguyên cờ tự ẩn gốc; không hiện khi lia chuột).".into()
                }
            }
            TaskbarHideMode::CompleteNoAutohide => {
                "Đang ẩn hoàn toàn Taskbar (an toàn đa màn · không bật Tự ẩn Windows để tránh lỗi tắt màn hình).".into()
            }
        };

        Ok(true)
    }

    pub fn restore<O: TaskbarShellOps>(&mut self, ops: &O) {
        TASKBAR_HIDDEN.store(false, Ordering::Relaxed);
        TB_ENFORCER_WANTED_PID.store(0, Ordering::Release);

        let was_active_or_had_state = self.active || self.original_ab.is_some() || self.marker_path.is_some();
        let was_complete = self.active && self.mode.hides_windows();
        let orig_ab = self.original_ab;
        let changed = self.changed_autohide;
        let marker = self.marker_path.take();

        self.active = false;
        self.desired_hidden = false;
        self.status = "inactive".into();
        self.mode = TaskbarHideMode::Autohide;
        self.original_ab = None;
        self.changed_autohide = false;
        self.conflict = None;
        self.message.clear();

        if was_active_or_had_state {
            let primary = ops.find_primary_taskbar();
            let secondaries = ops.list_secondary_taskbars();
            if let (Some(p), Some(saved_ab)) = (primary, orig_ab) {
                if changed {
                    let cur_ab = ops.get_appbar_state(p);
                    if cur_ab != saved_ab && saved_ab & ABS_AUTOHIDE_FLAG == 0 {
                        ops.set_appbar_state(p, saved_ab);
                    }
                }
            }
            if was_complete
                || primary.is_some_and(|p| !ops.is_window_visible(p))
                || secondaries.iter().any(|&s| !ops.is_window_visible(s))
            {
                Self::show_and_rescue(ops, primary, &secondaries, None);
            }
        }
        if let Some(m) = marker {
            let _ = std::fs::remove_file(m);
        }
    }

    pub fn recover_leftover<O: TaskbarShellOps>(&mut self, ops: &O, data_dir: &Path) {
        let marker_path = data_dir.join(TB_MARKER_FILE);
        let Ok(txt) = std::fs::read_to_string(&marker_path) else {
            return;
        };
        let marker = parse_tb_marker_v2(&txt).unwrap_or(TaskbarMarkerV2 {
            version: 1,
            original_ab: ABS_ALWAYSONTOP_FLAG,
            changed_autohide: true,
            mode: TaskbarHideMode::Complete,
            primary_hwnd: 0,
            explorer_pid: 0,
            edge: 3,
            legacy_pos: None,
        });

        let primary = ops.find_primary_taskbar();
        let secondaries = ops.list_secondary_taskbars();
        if let Some(p) = primary {
            if marker.changed_autohide {
                let cur_ab = ops.get_appbar_state(p);
                if cur_ab != marker.original_ab && marker.original_ab & ABS_AUTOHIDE_FLAG == 0 {
                    ops.set_appbar_state(p, marker.original_ab);
                }
            }
        }
        Self::show_and_rescue(ops, primary, &secondaries, marker.legacy_pos);
        let _ = std::fs::remove_file(marker_path);

        self.active = false;
        self.desired_hidden = false;
        self.status = "inactive".into();
        self.mode = TaskbarHideMode::Autohide;
        self.original_ab = None;
        self.changed_autohide = false;
        self.conflict = None;
        TASKBAR_HIDDEN.store(false, Ordering::Relaxed);
        TB_ENFORCER_WANTED_PID.store(0, Ordering::Release);
    }

    pub fn reconcile<O: TaskbarShellOps>(
        &mut self,
        ops: &O,
        _data_dir: &Path,
        reason: &str,
    ) -> TaskbarHideStatus {
        if !self.desired_hidden && !self.active {
            return self.snapshot();
        }
        let Some(p) = ops.find_primary_taskbar() else {
            // Explorer may be mid-restart; preserve saved original state until it returns.
            return self.snapshot();
        };
        let secondaries = ops.list_secondary_taskbars();
        let pid = ops.window_pid(p);

        if self.mode == TaskbarHideMode::CompleteNoAutohide {
            let edge = ops.get_taskbar_pos(p).map(|(e, _)| e).unwrap_or(self.edge);
            let explorer_changed = p != self.primary_hwnd || (pid != 0 && pid != self.explorer_pid);
            if explorer_changed {
                if let Some(mp) = &self.marker_path {
                    Self::write_marker(
                        mp,
                        &TaskbarMarkerV2 {
                            version: 2,
                            original_ab: self.original_ab.unwrap_or_else(|| ops.get_appbar_state(p)),
                            changed_autohide: false,
                            mode: self.mode,
                            primary_hwnd: p,
                            explorer_pid: pid,
                            edge,
                            legacy_pos: None,
                        },
                    );
                }
            }
            Self::hide_all_visible(ops, p, &secondaries);
            TASKBAR_HIDDEN.store(true, Ordering::Relaxed);
            TB_ENFORCER_WANTED_PID.store(pid, Ordering::Release);
            self.active = true;
            self.status = "hidden".into();
            self.primary_hwnd = p;
            self.explorer_pid = pid;
            self.secondary_count = secondaries.len();
            self.edge = edge;
            self.conflict = None;
            self.message = format!(
                "Đang ẩn hoàn toàn Taskbar (an toàn đa màn; {reason})."
            );
            return self.snapshot();
        }

        let (edge, conflict_opt) = Self::detect_conflict(ops, p, &secondaries);
        if let Some(conflict) = conflict_opt {
            TASKBAR_HIDDEN.store(false, Ordering::Relaxed);
            TB_ENFORCER_WANTED_PID.store(0, Ordering::Release);
            self.active = false;
            self.desired_hidden = false;
            self.status = "conflict".into();
            self.conflict = Some(conflict.clone());
            self.primary_hwnd = p;
            self.explorer_pid = pid;
            self.secondary_count = secondaries.len();
            self.message = format_conflict_message(&conflict);
            // Reveal taskbar without calling ABM_SETSTATE so Explorer shows no dialog.
            Self::show_and_rescue(ops, Some(p), &secondaries, None);
            if let Some(m) = self.marker_path.take() {
                let _ = std::fs::remove_file(m);
            }
            return self.snapshot();
        }

        let cur_ab = ops.get_appbar_state(p);
        let explorer_changed = p != self.primary_hwnd || (pid != 0 && pid != self.explorer_pid);
        if (cur_ab & ABS_AUTOHIDE_FLAG) == 0 {
            // Wake/topology notifications are observations, never authorization to
            // re-register an auto-hide AppBar. Explorer can briefly report flags
            // cleared while its existing edge owner is still registered.
            TASKBAR_HIDDEN.store(false, Ordering::Relaxed);
            TB_ENFORCER_WANTED_PID.store(0, Ordering::Release);
            self.active = false;
            self.status = "waiting".into();
            self.primary_hwnd = p;
            self.explorer_pid = pid;
            self.secondary_count = secondaries.len();
            self.message = "Windows chưa khôi phục Tự ẩn Taskbar. Nimovay giữ hiệu ứng kính và không ép bật lại để tránh xung đột; có thể bật Tự ẩn trong Cài đặt Windows.".into();
            if !ops.is_window_visible(p) || secondaries.iter().any(|h| !ops.is_window_visible(*h)) {
                Self::show_and_rescue(ops, Some(p), &secondaries, None);
            }
            return self.snapshot();
        } else if explorer_changed {
            if let Some(mp) = &self.marker_path {
                Self::write_marker(
                    mp,
                    &TaskbarMarkerV2 {
                        version: 2,
                        original_ab: self.original_ab.unwrap_or(cur_ab),
                        changed_autohide: self.changed_autohide,
                        mode: self.mode,
                        primary_hwnd: p,
                        explorer_pid: pid,
                        edge,
                        legacy_pos: None,
                    },
                );
            }
        }

        if self.mode == TaskbarHideMode::Complete {
            Self::hide_all_visible(ops, p, &secondaries);
            TASKBAR_HIDDEN.store(true, Ordering::Relaxed);
            TB_ENFORCER_WANTED_PID.store(pid, Ordering::Release);
        } else {
            TASKBAR_HIDDEN.store(false, Ordering::Relaxed);
            TB_ENFORCER_WANTED_PID.store(0, Ordering::Release);
            if !ops.is_window_visible(p) || secondaries.iter().any(|&s| !ops.is_window_visible(s)) {
                Self::show_and_rescue(ops, Some(p), &secondaries, None);
            }
        }
        self.active = true;
        self.status = "hidden".into();
        self.primary_hwnd = p;
        self.explorer_pid = pid;
        self.secondary_count = secondaries.len();
        self.edge = edge;
        self.conflict = None;
        self.message = match self.mode {
            TaskbarHideMode::Autohide => {
                if self.changed_autohide {
                    format!("Đang bật Tự ẩn Taskbar Windows ({reason}; lia chuột xuống cạnh màn hình để mở lên).")
                } else {
                    "Đang giữ chế độ Tự ẩn Taskbar sẵn có của Windows (lia chuột xuống cạnh màn hình để mở lên).".into()
                }
            }
            TaskbarHideMode::Complete => {
                if self.changed_autohide {
                    format!("Đang ẩn hoàn toàn thanh Taskbar Windows ({reason}).")
                } else {
                    "Đang ẩn hoàn toàn Taskbar Windows (giữ nguyên cờ tự ẩn gốc).".into()
                }
            }
            TaskbarHideMode::CompleteNoAutohide => {
                format!("Đang ẩn hoàn toàn Taskbar (an toàn đa màn; {reason}).")
            }
        };

        self.snapshot()
    }
}

fn format_conflict_message(c: &TaskbarConflictInfo) -> String {
    let who = if !c.process_name.trim().is_empty() {
        c.process_name.trim()
    } else if !c.class_name.trim().is_empty() {
        c.class_name.trim()
    } else {
        "một thanh công cụ khác"
    };
    format!(
        "Phát hiện xung đột AppBar ở {}: \"{}\" đang giữ quyền tự ẩn màn hình. Nimovay đã dừng ẩn Taskbar để tránh hộp thoại cảnh báo của Windows.",
        c.edge_name, who
    )
}

unsafe extern "system" fn tb_enforcer(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if !TASKBAR_HIDDEN.load(Ordering::Relaxed) || id_object != 0 || hwnd.0.is_null() {
        return;
    }
    let c = class_of(hwnd);
    if is_taskbar_class(&c) && unsafe { IsWindowVisible(hwnd) }.as_bool() {
        unsafe {
            let _ = ShowWindowAsync(hwnd, SW_HIDE);
        }
    }
}

pub fn remove_tb_enforcer_on_win_events_thread() {
    for h in lock(&TB_HOOKS).drain(..) {
        unsafe {
            let _ = UnhookWinEvent(HWINEVENTHOOK(h as *mut _));
        }
    }
    TB_HOOKED_PID.store(0, Ordering::Release);
}

pub fn sync_tb_enforcer_on_win_events_thread(target_pid: u32) {
    if target_pid == 0 {
        if !lock(&TB_HOOKS).is_empty() || TB_HOOKED_PID.load(Ordering::Acquire) != 0 {
            remove_tb_enforcer_on_win_events_thread();
        }
        return;
    }
    let cur_pid = TB_HOOKED_PID.load(Ordering::Acquire);
    if cur_pid == target_pid && !lock(&TB_HOOKS).is_empty() {
        return;
    }
    remove_tb_enforcer_on_win_events_thread();
    let h = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_SHOW,
            EVENT_OBJECT_SHOW,
            None,
            Some(tb_enforcer),
            target_pid,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    if !h.is_invalid() {
        lock(&TB_HOOKS).push(h.0 as isize);
        TB_HOOKED_PID.store(target_pid, Ordering::Release);
    }
}

pub fn desired_tb_enforcer_pid() -> u32 {
    TB_ENFORCER_WANTED_PID.load(Ordering::Acquire)
}

pub fn get_taskbar_hide_status() -> TaskbarHideStatus {
    lock(&TB_CONTROLLER).snapshot()
}

pub fn recover_leftover_taskbar(data_dir: &Path) {
    lock(&TB_CONTROLLER).recover_leftover(&RealTaskbarShellOps, data_dir);
}

pub fn restore_taskbar() {
    lock(&TB_CONTROLLER).restore(&RealTaskbarShellOps);
}

#[allow(dead_code)]
pub fn set_taskbar_hidden(hide: bool, data_dir: &Path) -> Result<bool, String> {
    lock(&TB_CONTROLLER).set_hidden(&RealTaskbarShellOps, hide, data_dir)
}

pub fn set_taskbar_hidden_with_mode(
    hide: bool,
    mode: TaskbarHideMode,
    data_dir: &Path,
) -> Result<bool, String> {
    lock(&TB_CONTROLLER).set_hidden_with_mode(&RealTaskbarShellOps, hide, mode, data_dir)
}

pub fn reconcile_taskbar_hidden(data_dir: &Path, reason: &str) -> TaskbarHideStatus {
    lock(&TB_CONTROLLER).reconcile(&RealTaskbarShellOps, data_dir, reason)
}

pub fn dismiss_explorer_autohide_wake_dialog_if_present() -> bool {
    let should_guard = {
        let ctrl = lock(&TB_CONTROLLER);
        ctrl.desired_hidden && ctrl.mode != TaskbarHideMode::CompleteNoAutohide
    };
    if !should_guard {
        return false;
    }

    unsafe extern "system" fn collect_child_text(hwnd: HWND, lp: LPARAM) -> BOOL {
        let out = unsafe { &mut *(lp.0 as *mut String) };
        let t = text_of(hwnd);
        if !t.trim().is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(t.trim());
        }
        BOOL(1)
    }

    unsafe extern "system" fn check_dialog(hwnd: HWND, lp: LPARAM) -> BOOL {
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            return BOOL(1);
        }
        if class_of(hwnd) != "#32770" {
            return BOOL(1);
        }
        let title = text_of(hwnd);
        let title_l = title.trim().to_ascii_lowercase();
        if !(title_l == "taskbar" || title_l.contains("taskbar") || title_l.contains("thanh tác vụ")) {
            return BOOL(1);
        }
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        let exe_name = RealTaskbarShellOps.query_process_name(pid);
        let mut body = String::new();
        unsafe {
            let _ = EnumChildWindows(Some(hwnd), Some(collect_child_text), LPARAM(&mut body as *mut String as isize));
        }
        if is_explorer_autohide_conflict_dialog(&exe_name, "#32770", &title, &body) {
            let dismissed = unsafe { &mut *(lp.0 as *mut bool) };
            // IDOK == 1 dismisses the Explorer info dialog cleanly; fall back to WM_CLOSE if rejected.
            if unsafe { PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(1), LPARAM(0)) }.is_err() {
                let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
            *dismissed = true;
        }
        BOOL(1)
    }

    let mut dismissed = false;
    unsafe {
        let _ = EnumWindows(Some(check_dialog), LPARAM(&mut dismissed as *mut bool as isize));
    }
    dismissed
}

// ============================================================
// 8. WINDOWS TASKBAR PINNED APPS READER
// ============================================================
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct TaskbarPin {
    pub name: String,
    pub path: String,
    pub target_path: String,
}

pub fn parse_taskband_favorites_chunks(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let kind = bytes[i];
        if kind == 0xFF {
            break;
        }
        if i + 5 > bytes.len() {
            break;
        }
        let sz = u32::from_le_bytes([bytes[i + 1], bytes[i + 2], bytes[i + 3], bytes[i + 4]]) as usize;
        if sz == 0 || i + 5 + sz > bytes.len() {
            break;
        }
        out.push(bytes[i + 5..i + 5 + sz].to_vec());
        i += 5 + sz;
    }
    out
}

pub fn normalize_appsfolder_path(raw: &str) -> String {
    let trimmed = raw.trim();
    const APPS_CLSID: &str = "::{4234d49b-0245-4df3-b780-3893943456e1}\\";
    let lower = trimmed.to_ascii_lowercase();
    if let Some(pos) = lower.find(APPS_CLSID) {
        let rest = &trimmed[pos + APPS_CLSID.len()..];
        if !rest.is_empty() {
            return format!("shell:AppsFolder\\{rest}");
        }
    }
    if lower.starts_with("shell:appsfolder\\") {
        return format!("shell:AppsFolder\\{}", &trimmed["shell:appsfolder\\".len()..]);
    }
    if trimmed.contains('!') && !trimmed.contains(":\\") && !lower.starts_with("shell:") {
        return format!("shell:AppsFolder\\{trimmed}");
    }
    trimmed.to_string()
}

fn extract_utf16_tokens_at(chunk: &[u8], offset: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = Vec::new();
    let mut i = offset;
    while i + 1 < chunk.len() {
        let u = u16::from_le_bytes([chunk[i], chunk[i + 1]]);
        if (0x20..=0x7E).contains(&u) || (0xA0..=0x024F).contains(&u) {
            cur.push(u);
        } else {
            if cur.len() >= 4 {
                if let Ok(s) = String::from_utf16(&cur) {
                    let t = s.trim().to_string();
                    if t.len() >= 4 {
                        out.push(t);
                    }
                }
            }
            cur.clear();
        }
        i += 2;
    }
    if cur.len() >= 4 {
        if let Ok(s) = String::from_utf16(&cur) {
            let t = s.trim().to_string();
            if t.len() >= 4 {
                out.push(t);
            }
        }
    }
    out
}

fn extract_utf16_ascii_tokens(chunk: &[u8]) -> Vec<String> {
    let mut out = extract_utf16_tokens_at(chunk, 0);
    out.extend(extract_utf16_tokens_at(chunk, 1));
    out
}

fn collect_taskbar_lnks() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let Some(appdata) = std::env::var_os("APPDATA") else { return out };
    let dir = PathBuf::from(appdata)
        .join("Microsoft")
        .join("Internet Explorer")
        .join("Quick Launch")
        .join("User Pinned")
        .join("TaskBar");
    let Ok(rd) = std::fs::read_dir(&dir) else { return out };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
            if let Some(fname) = p.file_name().map(|s| s.to_string_lossy().to_ascii_lowercase()) {
                out.push((fname, p));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn build_pin_from_lnk(lnk_path: &Path) -> Option<TaskbarPin> {
    if !lnk_path.is_file() {
        return None;
    }
    let name = lnk_path
        .file_stem()
        .map(|s| s.to_string_lossy().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Ứng dụng".into());
    let path = lnk_path.to_string_lossy().to_string();
    let resolved = unsafe { crate::island_search::resolve_shortcut_target(&path) }.unwrap_or_default();
    let res_low = resolved.to_ascii_lowercase();
    let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let explorer_exe = format!("{win_dir}\\explorer.exe");
    let target_path = if name.eq_ignore_ascii_case("file explorer")
        || res_low.ends_with("\\explorer.exe")
        || res_low.contains("{52205fd8-5dfb-447d-801a-d0b52f2e83e1}")
    {
        explorer_exe
    } else if !resolved.is_empty() {
        normalize_appsfolder_path(&resolved)
    } else {
        path.clone()
    };
    Some(TaskbarPin {
        name,
        path,
        target_path,
    })
}

unsafe fn pidl_display_name(
    pidl: *const ITEMIDLIST,
    sigdn: windows::Win32::UI::Shell::SIGDN,
) -> Option<String> {
    unsafe {
        let p = SHGetNameFromIDList(pidl, sigdn).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
    }
}

fn is_valid_pidl(buf: &[u8]) -> bool {
    let mut off = 0usize;
    while off + 2 <= buf.len() {
        let cb = u16::from_le_bytes([buf[off], buf[off + 1]]) as usize;
        if cb == 0 {
            return true;
        }
        if cb < 2 || off.checked_add(cb).is_none_or(|end| end > buf.len()) {
            return false;
        }
        off += cb;
    }
    false
}

fn pin_from_taskband_chunk(chunk: &[u8], taskbar_lnks: &[(String, PathBuf)]) -> Option<TaskbarPin> {
    if chunk.len() >= 2 {
        let mut pidl_buf = chunk.to_vec();
        pidl_buf.extend_from_slice(&[0u8, 0u8]);
        if !is_valid_pidl(&pidl_buf) {
            return None;
        }
        let pidl_ptr = pidl_buf.as_ptr() as *const ITEMIDLIST;
        let parse_opt = unsafe {
            pidl_display_name(pidl_ptr, SIGDN_DESKTOPABSOLUTEPARSING)
                .or_else(|| pidl_display_name(pidl_ptr, SIGDN_FILESYSPATH))
        };
        let disp_opt = unsafe { pidl_display_name(pidl_ptr, SIGDN_NORMALDISPLAY) };

        if let Some(raw_parse) = parse_opt {
            let p = Path::new(&raw_parse);
            if p.is_file() && raw_parse.to_ascii_lowercase().ends_with(".lnk") {
                if let Some(pin) = build_pin_from_lnk(p) {
                    return Some(pin);
                }
            }
            let norm = normalize_appsfolder_path(&raw_parse);
            if norm.to_ascii_lowercase().starts_with("shell:appsfolder\\") {
                let name = disp_opt
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| friendly_app_name(&norm));
                return Some(TaskbarPin {
                    name,
                    path: norm.clone(),
                    target_path: norm,
                });
            }
            if p.is_file() {
                let name = disp_opt
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| friendly_app_name(&raw_parse));
                return Some(TaskbarPin {
                    name,
                    path: raw_parse.clone(),
                    target_path: raw_parse,
                });
            }
        }
    }

    let tokens = extract_utf16_ascii_tokens(chunk);
    for tok in &tokens {
        let low = tok.to_ascii_lowercase();
        if low.ends_with(".lnk") {
            if let Some((_, p)) = taskbar_lnks.iter().find(|(fname, _)| *fname == low) {
                if let Some(pin) = build_pin_from_lnk(p) {
                    return Some(pin);
                }
            }
            if let Some((_, p)) = taskbar_lnks.iter().find(|(fname, _)| low.ends_with(fname)) {
                if let Some(pin) = build_pin_from_lnk(p) {
                    return Some(pin);
                }
            }
        }
    }
    for tok in &tokens {
        if tok.contains('!')
            && tok.contains('_')
            && !tok.contains('\\')
            && !tok.contains('/')
            && !tok.contains(' ')
        {
            let norm = normalize_appsfolder_path(tok);
            let name = friendly_app_name(&norm);
            return Some(TaskbarPin {
                name,
                path: norm.clone(),
                target_path: norm,
            });
        }
    }
    None
}

pub fn list_windows_taskbar_pins() -> Vec<TaskbarPin> {
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
    let taskbar_lnks = collect_taskbar_lnks();
    let mut pins = Vec::new();

    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Taskband",
        KEY_READ,
    ) {
        if let Ok(val) = key.get_raw_value("Favorites") {
            for chunk in parse_taskband_favorites_chunks(&val.bytes) {
                if let Some(pin) = pin_from_taskband_chunk(&chunk, &taskbar_lnks) {
                    pins.push(pin);
                }
            }
        }
    }

    if pins.is_empty() {
        for (_, p) in &taskbar_lnks {
            if let Some(pin) = build_pin_from_lnk(p) {
                pins.push(pin);
            }
        }
    }

    let mut deduped = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for pin in pins {
        let key = format!(
            "{}|{}",
            pin.target_path.to_ascii_lowercase(),
            pin.path.to_ascii_lowercase()
        );
        if seen.insert(key) {
            deduped.push(pin);
        }
    }

    if deduped.is_empty() {
        let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let explorer = format!("{win_dir}\\explorer.exe");
        deduped.push(TaskbarPin {
            name: "File Explorer".into(),
            path: explorer.clone(),
            target_path: explorer,
        });
    }

    if com {
        unsafe { CoUninitialize() };
    }
    deduped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appmenu_profiles() {
        let chrome = app_menu_profile_for_path(r"C:\Program Files\Google\Chrome\chrome.exe");
        assert!(chrome.len() >= 5);
        assert_eq!(chrome[0].title, "Tệp");
        let explorer = app_menu_profile_for_path(r"C:\Windows\explorer.exe");
        assert_eq!(explorer[3].title, "Đi tới");
        let code = app_menu_profile_for_path(r"C:\Users\x\AppData\Local\Programs\Microsoft VS Code\Code.exe");
        assert_eq!(code[3].title, "Chạy");
    }

    #[test]
    fn marker_roundtrip() {
        assert_eq!(parse_tb_marker("2 0 1032"), Some((2, Some((0, 1032)))));
        assert_eq!(parse_tb_marker("0"), Some((0, None)));
        assert_eq!(parse_tb_marker("invalid"), None);
    }

    #[test]
    fn attach_thread_input_skips_hung_or_same_thread() {
        assert!(should_attach_thread_input(100, 200, false, false));
        assert!(!should_attach_thread_input(100, 100, false, false));
        assert!(!should_attach_thread_input(100, 0, false, false));
        assert!(!should_attach_thread_input(100, 200, true, false));
        assert!(!should_attach_thread_input(100, 200, false, true));
    }

    #[test]
    fn parked_roundtrip() {
        let list = vec![
            ParkedWin {
                hwnd: 12345,
                left: 100,
                top: 80,
                right: 900,
                bottom: 700,
                maximized: false,
            },
            ParkedWin {
                hwnd: 67890,
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
                maximized: true,
            },
        ];
        let s = serialize_parked_list(&list);
        assert_eq!(parse_parked_list(&s), list);
    }

    #[test]
    fn vdesk_guid_format() {
        let bytes: [u8; 16] = [
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E,
            0x0F, 0x10,
        ];
        assert_eq!(guid_text_le(&bytes), "{04030201-0605-0807-090A-0B0C0D0E0F10}");
    }

    #[test]
    fn taskband_favorites_chunk_parser() {
        let mut blob = Vec::new();
        blob.push(0);
        blob.extend_from_slice(&4u32.to_le_bytes());
        blob.extend_from_slice(&[1, 2, 3, 4]);
        blob.push(0);
        blob.extend_from_slice(&2u32.to_le_bytes());
        blob.extend_from_slice(&[9, 8]);
        blob.push(0xFF);
        blob.extend_from_slice(&[99, 99, 99]);

        let chunks = parse_taskband_favorites_chunks(&blob);
        assert_eq!(chunks, vec![vec![1, 2, 3, 4], vec![9, 8]]);

        let truncated = vec![0, 10, 0, 0, 0, 1, 2];
        assert!(parse_taskband_favorites_chunks(&truncated).is_empty());
    }

    #[test]
    fn normalize_appsfolder_paths() {
        assert_eq!(
            normalize_appsfolder_path("::{4234D49B-0245-4DF3-B780-3893943456E1}\\Microsoft.WindowsStore_8wekyb3d8bbwe!App"),
            "shell:AppsFolder\\Microsoft.WindowsStore_8wekyb3d8bbwe!App"
        );
        assert_eq!(
            normalize_appsfolder_path("Microsoft.WindowsStore_8wekyb3d8bbwe!App"),
            "shell:AppsFolder\\Microsoft.WindowsStore_8wekyb3d8bbwe!App"
        );
        assert_eq!(
            normalize_appsfolder_path("C:\\Program Files\\Brave\\brave.exe"),
            "C:\\Program Files\\Brave\\brave.exe"
        );
    }

    #[test]
    fn windows_taskbar_pins_runs_without_panic() {
        let pins = list_windows_taskbar_pins();
        eprintln!("TASKBAR_PINS ({}): {:?}", pins.len(), pins);
        assert!(!pins.is_empty());
        for p in &pins {
            assert!(!p.name.trim().is_empty());
            assert!(!p.path.trim().is_empty());
        }
    }

    #[derive(Default)]
    struct MockWinState {
        primary: Option<isize>,
        secondaries: Vec<isize>,
        pids: HashMap<isize, u32>,
        classes: HashMap<isize, String>,
        proc_names: HashMap<u32, String>,
        visible: HashMap<isize, bool>,
        rects: HashMap<isize, (i32, i32, i32, i32)>,
        valid: HashMap<isize, bool>,
        ab_state: i32,
        tb_pos: Option<(u32, (i32, i32, i32, i32))>,
        autohide_owners: HashMap<u32, isize>,
        monitor_bounds: HashMap<isize, (i32, i32, i32, i32)>,
        monitor_owners: HashMap<(u32, (i32, i32, i32, i32)), isize>,
        set_state_calls: Vec<i32>,
        show_calls: Vec<(isize, bool)>,
        rescue_calls: Vec<(isize, i32, i32)>,
    }

    struct MockTaskbarShellOps {
        inner: Mutex<MockWinState>,
    }

    impl MockTaskbarShellOps {
        fn new_two_monitor(ab_state: i32) -> Self {
            let mut s = MockWinState {
                primary: Some(101),
                secondaries: vec![201],
                ab_state,
                tb_pos: Some((3, (0, 1032, 1920, 1080))),
                ..Default::default()
            };
            s.pids.insert(101, 1000);
            s.pids.insert(201, 1000);
            s.classes.insert(101, PRIMARY_TB_CLASS.into());
            s.classes.insert(201, SECONDARY_TB_CLASS.into());
            s.proc_names.insert(1000, "explorer.exe".into());
            s.visible.insert(101, true);
            s.visible.insert(201, true);
            s.rects.insert(101, (0, 1032, 1920, 1080));
            s.rects.insert(201, (1920, 1032, 3840, 1080));
            s.monitor_bounds.insert(101, (0, 0, 1920, 1080));
            s.monitor_bounds.insert(201, (1920, 0, 3840, 1080));
            s.valid.insert(101, true);
            s.valid.insert(201, true);
            if (ab_state & ABS_AUTOHIDE_FLAG) != 0 {
                s.autohide_owners.insert(3, 101);
            }
            Self {
                inner: Mutex::new(s),
            }
        }
    }

    impl TaskbarShellOps for MockTaskbarShellOps {
        fn monitor_rect(&self, hwnd: isize) -> Option<(i32, i32, i32, i32)> {
            self.inner.lock().unwrap().monitor_bounds.get(&hwnd).copied()
        }
        fn find_primary_taskbar(&self) -> Option<isize> {
            self.inner.lock().unwrap().primary
        }
        fn list_secondary_taskbars(&self) -> Vec<isize> {
            self.inner.lock().unwrap().secondaries.clone()
        }
        fn window_pid(&self, hwnd: isize) -> u32 {
            *self.inner.lock().unwrap().pids.get(&hwnd).unwrap_or(&0)
        }
        fn is_window_valid(&self, hwnd: isize) -> bool {
            *self.inner.lock().unwrap().valid.get(&hwnd).unwrap_or(&false)
        }
        fn is_window_visible(&self, hwnd: isize) -> bool {
            *self.inner.lock().unwrap().visible.get(&hwnd).unwrap_or(&false)
        }
        fn window_class(&self, hwnd: isize) -> String {
            self.inner
                .lock()
                .unwrap()
                .classes
                .get(&hwnd)
                .cloned()
                .unwrap_or_default()
        }
        fn window_rect(&self, hwnd: isize) -> Option<(i32, i32, i32, i32)> {
            self.inner.lock().unwrap().rects.get(&hwnd).copied()
        }
        fn virtual_screen_rect(&self) -> (i32, i32, i32, i32) {
            (0, 0, 3840, 1080)
        }
        fn get_appbar_state(&self, _primary_hwnd: isize) -> i32 {
            self.inner.lock().unwrap().ab_state
        }
        fn set_appbar_state(&self, _primary_hwnd: isize, state: i32) {
            let mut g = self.inner.lock().unwrap();
            g.set_state_calls.push(state);
            g.ab_state = state;
        }
        fn get_taskbar_pos(&self, _primary_hwnd: isize) -> Option<(u32, (i32, i32, i32, i32))> {
            self.inner.lock().unwrap().tb_pos
        }
        fn get_autohide_bar_ex(&self, edge: u32, monitor_rect: (i32, i32, i32, i32)) -> isize {
            let g = self.inner.lock().unwrap();
            if !g.monitor_owners.is_empty() {
                return *g.monitor_owners.get(&(edge, monitor_rect)).unwrap_or(&0);
            }
            drop(g);
            *self
                .inner
                .lock()
                .unwrap()
                .autohide_owners
                .get(&edge)
                .unwrap_or(&0)
        }
        fn query_process_name(&self, pid: u32) -> String {
            self.inner
                .lock()
                .unwrap()
                .proc_names
                .get(&pid)
                .cloned()
                .unwrap_or_default()
        }
        fn show_window_async(&self, hwnd: isize, show: bool) {
            let mut g = self.inner.lock().unwrap();
            g.show_calls.push((hwnd, show));
            g.visible.insert(hwnd, show);
        }
        fn rescue_offscreen_window(&self, hwnd: isize, x: i32, y: i32) {
            let mut g = self.inner.lock().unwrap();
            g.rescue_calls.push((hwnd, x, y));
            g.rects.insert(hwnd, (x, y, x + 1920, y + 48));
        }
    }

    fn temp_tb_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "nimovay_tb_test_{}_{}",
            name,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn taskbar_stale_flags_with_registered_explorer_never_reenable() {
        let dir = temp_tb_dir("stale_registration");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        {
            let mut g = ops.inner.lock().unwrap();
            // Stale Explorer Shell_TrayWnd HWND (999 != live 101) with same Explorer PID 1000
            g.pids.insert(999, 1000);
            g.classes.insert(999, PRIMARY_TB_CLASS.into());
            g.valid.insert(999, true);
            g.autohide_owners.insert(3, 999);
        }
        let mut ctrl = TaskbarHideController::default();
        assert_eq!(ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Autohide, &dir), Ok(false));
        for _ in 0..20 {
            assert_eq!(ctrl.reconcile(&ops, &dir, "display_on").status, "waiting");
        }
        assert!(ops.inner.lock().unwrap().set_state_calls.is_empty());
        // Once Explorer restores its flags, observation is enough to resume.
        ops.inner.lock().unwrap().ab_state |= ABS_AUTOHIDE_FLAG;
        assert!(ctrl.reconcile(&ops, &dir, "shell_ready").active);
        assert!(ops.inner.lock().unwrap().set_state_calls.is_empty());
        ctrl.restore(&ops);
        assert!(ops.inner.lock().unwrap().set_state_calls.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_hide_explicit_toggle_works_when_live_taskbar_is_edge_owner() {
        let dir = temp_tb_dir("live_taskbar_edge_owner");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        ops.inner.lock().unwrap().autohide_owners.insert(3, 101);

        let mut ctrl = TaskbarHideController::default();
        assert_eq!(
            ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Autohide, &dir),
            Ok(true)
        );
        assert_eq!(ctrl.status, "hidden");
        assert!(ctrl.active);
        assert_eq!(
            ops.inner.lock().unwrap().ab_state & ABS_AUTOHIDE_FLAG,
            ABS_AUTOHIDE_FLAG
        );

        assert_eq!(
            ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Complete, &dir),
            Ok(true)
        );
        assert_eq!(ctrl.status, "hidden");
        assert!(ctrl.active);
        assert!(!ops.inner.lock().unwrap().visible.get(&101).copied().unwrap_or(true));

        ctrl.restore(&ops);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_conflict_query_uses_full_negative_monitor_bounds() {
        let dir = temp_tb_dir("negative_monitor_owner");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        {
            let mut g = ops.inner.lock().unwrap();
            let monitor = (-1920, -1080, 0, 0);
            g.monitor_bounds.insert(201, monitor);
            g.monitor_owners.insert((1, monitor), 999);
            g.valid.insert(999, true);
            g.classes.insert(999, "OtherToolbar".into());
            g.pids.insert(999, 5000);
        }
        let mut ctrl = TaskbarHideController::default();
        assert_eq!(ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Autohide, &dir), Ok(false));
        assert_eq!(ctrl.snapshot().conflict.unwrap().hwnd, 999);
        assert!(ops.inner.lock().unwrap().set_state_calls.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_hide_display_off_on_repeated_no_duplicate_abm_setstate() {
        let dir = temp_tb_dir("wake_repeat");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        let mut ctrl = TaskbarHideController::default();

        assert_eq!(ctrl.set_hidden(&ops, true, &dir), Ok(true));
        assert_eq!(ops.inner.lock().unwrap().set_state_calls, vec![3]);
        assert_eq!(ops.inner.lock().unwrap().rescue_calls.len(), 0);

        for i in 0..8 {
            // Even if Windows reveals the bar briefly on monitor wake, reconcile must NOT resend ABM_SETSTATE
            ops.inner.lock().unwrap().visible.insert(101, i % 2 == 0);
            let st = ctrl.reconcile(&ops, &dir, "display_on");
            assert!(st.active);
            assert_eq!(st.status, "hidden");
        }
        assert_eq!(ops.inner.lock().unwrap().set_state_calls.len(), 1);

        ctrl.restore(&ops);
        assert_eq!(ops.inner.lock().unwrap().set_state_calls, vec![3, 2]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_hide_sleep_resume_and_dual_monitor_recreate_no_offscreen_park() {
        let dir = temp_tb_dir("dual_resume");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        let mut ctrl = TaskbarHideController::default();

        assert_eq!(ctrl.set_hidden(&ops, true, &dir), Ok(true));
        // Secondary monitor disconnects then reconnects with brand-new HWND 202
        {
            let mut g = ops.inner.lock().unwrap();
            g.secondaries = vec![202];
            g.pids.insert(202, 1000);
            g.classes.insert(202, SECONDARY_TB_CLASS.into());
            g.visible.insert(202, true);
            g.rects.insert(202, (1920, 1032, 3840, 1080));
            g.valid.insert(202, true);
        }

        let st = ctrl.reconcile(&ops, &dir, "system_resume");
        assert_eq!(st.secondary_count, 1);
        assert_eq!(ops.inner.lock().unwrap().set_state_calls.len(), 1);
        assert_eq!(ops.inner.lock().unwrap().visible.get(&202), Some(&false));
        assert_eq!(ops.inner.lock().unwrap().rescue_calls.len(), 0);

        ctrl.restore(&ops);
        assert_eq!(ops.inner.lock().unwrap().visible.get(&101), Some(&true));
        assert_eq!(ops.inner.lock().unwrap().visible.get(&202), Some(&true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_hide_explorer_restart_waits_for_windows_without_reenabling() {
        let dir = temp_tb_dir("explorer_restart");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        let mut ctrl = TaskbarHideController::default();
        assert_eq!(ctrl.set_hidden(&ops, true, &dir), Ok(true));

        // Explorer restarts: new PID 2000, new Shell_TrayWnd 301, lost autohide
        {
            let mut g = ops.inner.lock().unwrap();
            g.primary = Some(301);
            g.secondaries = vec![302];
            g.pids.insert(301, 2000);
            g.pids.insert(302, 2000);
            g.classes.insert(301, PRIMARY_TB_CLASS.into());
            g.classes.insert(302, SECONDARY_TB_CLASS.into());
            g.visible.insert(301, true);
            g.visible.insert(302, true);
            g.valid.insert(301, true);
            g.valid.insert(302, true);
            g.rects.insert(301, (0, 1032, 1920, 1080));
            g.rects.insert(302, (1920, 1032, 3840, 1080));
            g.monitor_bounds.insert(301, (0, 0, 1920, 1080));
            g.monitor_bounds.insert(302, (1920, 0, 3840, 1080));
            g.ab_state = ABS_ALWAYSONTOP_FLAG;
        }

        let st = ctrl.reconcile(&ops, &dir, "taskbar_created");
        assert!(!st.active);
        assert_eq!(st.status, "waiting");
        assert_eq!(st.primary_hwnd, 301);
        assert_eq!(st.explorer_pid, 2000);
        assert_eq!(ops.inner.lock().unwrap().set_state_calls, vec![3]);
        assert_eq!(ops.inner.lock().unwrap().visible.get(&301), Some(&true));
        {
            let mut g = ops.inner.lock().unwrap();
            g.ab_state |= ABS_AUTOHIDE_FLAG;
            g.autohide_owners.insert(3, 301);
        }
        assert!(ctrl.reconcile(&ops, &dir, "shell_ready").active);
        assert_eq!(ops.inner.lock().unwrap().set_state_calls, vec![3]);
        assert_eq!(ops.inner.lock().unwrap().visible.get(&301), Some(&false));
        assert_eq!(ops.inner.lock().unwrap().visible.get(&302), Some(&false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_hide_preserves_preexisting_windows_autohide() {
        let dir = temp_tb_dir("preexisting_autohide");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_AUTOHIDE_FLAG | ABS_ALWAYSONTOP_FLAG);
        let mut ctrl = TaskbarHideController::default();

        assert_eq!(ctrl.set_hidden(&ops, true, &dir), Ok(true));
        let st = ctrl.snapshot();
        assert!(!st.changed_autohide);
        assert_eq!(ops.inner.lock().unwrap().set_state_calls.len(), 0);

        ctrl.restore(&ops);
        assert_eq!(ops.inner.lock().unwrap().set_state_calls.len(), 0);
        assert_eq!(ops.inner.lock().unwrap().ab_state, ABS_AUTOHIDE_FLAG | ABS_ALWAYSONTOP_FLAG);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_hide_conflict_with_other_dock_aborts_cleanly() {
        let dir = temp_tb_dir("dock_conflict");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        {
            let mut g = ops.inner.lock().unwrap();
            g.autohide_owners.insert(3, 999);
            g.valid.insert(999, true);
            g.classes.insert(999, "MyDockAppBarWnd".into());
            g.pids.insert(999, 5555);
            g.proc_names.insert(5555, "MyDock.exe".into());
        }
        let mut ctrl = TaskbarHideController::default();

        assert_eq!(ctrl.set_hidden(&ops, true, &dir), Ok(false));
        let st = ctrl.snapshot();
        assert!(!st.active);
        assert_eq!(st.status, "conflict");
        assert_eq!(ops.inner.lock().unwrap().set_state_calls.len(), 0);
        let c = st.conflict.unwrap();
        assert_eq!(c.process_name, "MyDock.exe");
        assert!(st.message.contains("MyDock.exe"));

        // Also ensure post-resume conflict stops cleanly without ABM_SETSTATE
        let ops2 = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        let mut ctrl2 = TaskbarHideController::default();
        assert_eq!(ctrl2.set_hidden(&ops2, true, &dir), Ok(true));
        {
            let mut g = ops2.inner.lock().unwrap();
            g.autohide_owners.insert(3, 888);
            g.valid.insert(888, true);
            g.classes.insert(888, "OtherBarWnd".into());
            g.pids.insert(888, 6666);
            g.proc_names.insert(6666, "OtherBar.exe".into());
        }
        let st2 = ctrl2.reconcile(&ops2, &dir, "resume");
        assert_eq!(st2.status, "conflict");
        assert!(!st2.active);
        assert_eq!(ops2.inner.lock().unwrap().set_state_calls.len(), 1); // only initial hide, 0 on conflict
        assert_eq!(ops2.inner.lock().unwrap().visible.get(&101), Some(&true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_hide_legacy_offscreen_marker_rescues_stuck_window() {
        let dir = temp_tb_dir("legacy_rescue");
        std::fs::write(dir.join(TB_MARKER_FILE), "2 0 1032\n").unwrap();
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_AUTOHIDE_FLAG);
        {
            let mut g = ops.inner.lock().unwrap();
            g.rects.insert(101, (-10000, -10000, -8080, -9952));
            g.rects.insert(201, (-10000, -10000, -8080, -9952));
            g.visible.insert(101, false);
            g.visible.insert(201, false);
        }
        let mut ctrl = TaskbarHideController::default();
        ctrl.recover_leftover(&ops, &dir);

        let g = ops.inner.lock().unwrap();
        assert_eq!(g.set_state_calls, vec![2]);
        assert_eq!(g.rescue_calls.len(), 2);
        assert_eq!(g.visible.get(&101), Some(&true));
        assert_eq!(g.visible.get(&201), Some(&true));
        assert!(!dir.join(TB_MARKER_FILE).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_hide_autohide_mode_sets_abm_without_sw_hide_or_enforcer() {
        let dir = temp_tb_dir("autohide_mode");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        let mut ctrl = TaskbarHideController::default();

        assert_eq!(
            ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Autohide, &dir),
            Ok(true)
        );
        let st = ctrl.snapshot();
        assert!(st.active);
        assert_eq!(st.mode, TaskbarHideMode::Autohide);
        assert_eq!(st.status, "hidden");
        assert!(st.changed_autohide);
        assert!(st.message.contains("lia chuột"));

        let g = ops.inner.lock().unwrap();
        assert_eq!(g.set_state_calls, vec![ABS_ALWAYSONTOP_FLAG | ABS_AUTOHIDE_FLAG]);
        assert!(!g.show_calls.iter().any(|&(_, show)| !show));
        assert_eq!(g.visible.get(&101), Some(&true));
        assert_eq!(g.visible.get(&201), Some(&true));
        drop(g);

        assert!(!TASKBAR_HIDDEN.load(Ordering::Relaxed));
        assert_eq!(desired_tb_enforcer_pid(), 0);

        ctrl.restore(&ops);
        assert_eq!(ops.inner.lock().unwrap().ab_state, ABS_ALWAYSONTOP_FLAG);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_hide_switch_complete_to_autohide_reveals_windows_and_keeps_autohide() {
        let dir = temp_tb_dir("switch_complete_to_autohide");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        let mut ctrl = TaskbarHideController::default();

        assert_eq!(
            ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Complete, &dir),
            Ok(true)
        );
        assert_eq!(ops.inner.lock().unwrap().visible.get(&101), Some(&false));
        assert_eq!(ops.inner.lock().unwrap().visible.get(&201), Some(&false));

        assert_eq!(
            ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Autohide, &dir),
            Ok(true)
        );
        let st = ctrl.snapshot();
        assert_eq!(st.mode, TaskbarHideMode::Autohide);
        let g = ops.inner.lock().unwrap();
        assert_eq!(g.ab_state, ABS_ALWAYSONTOP_FLAG | ABS_AUTOHIDE_FLAG);
        assert_eq!(g.visible.get(&101), Some(&true));
        assert_eq!(g.visible.get(&201), Some(&true));
        drop(g);

        ctrl.restore(&ops);
        assert_eq!(ops.inner.lock().unwrap().ab_state, ABS_ALWAYSONTOP_FLAG);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_hide_autohide_conflict_with_other_dock_aborts_cleanly() {
        let dir = temp_tb_dir("autohide_conflict");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        {
            let mut g = ops.inner.lock().unwrap();
            g.autohide_owners.insert(3, 999);
            g.valid.insert(999, true);
            g.classes.insert(999, "OtherDockBar".into());
            g.pids.insert(999, 7777);
            g.proc_names.insert(7777, "OtherDock.exe".into());
        }
        let mut ctrl = TaskbarHideController::default();
        assert_eq!(
            ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Autohide, &dir),
            Ok(false)
        );
        let st = ctrl.snapshot();
        assert!(!st.active);
        assert_eq!(st.status, "conflict");
        assert_eq!(st.mode, TaskbarHideMode::Autohide);
        assert_eq!(ops.inner.lock().unwrap().set_state_calls.len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_hide_autohide_reconcile_wake_does_not_sw_hide() {
        let dir = temp_tb_dir("autohide_reconcile");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        let mut ctrl = TaskbarHideController::default();
        assert_eq!(
            ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Autohide, &dir),
            Ok(true)
        );
        {
            let mut g = ops.inner.lock().unwrap();
            g.pids.insert(101, 2000);
            g.pids.insert(201, 2000);
            g.ab_state = ABS_ALWAYSONTOP_FLAG;
            g.show_calls.clear();
        }
        let st = ctrl.reconcile(&ops, &dir, "shell_wake");
        assert!(!st.active);
        assert!(st.desired_hidden);
        assert_eq!(st.status, "waiting");
        assert_eq!(st.mode, TaskbarHideMode::Autohide);
        let g = ops.inner.lock().unwrap();
        assert_eq!(g.ab_state, ABS_ALWAYSONTOP_FLAG);
        assert_eq!(g.set_state_calls.len(), 1, "wake must not re-enable auto-hide");
        assert!(!g.show_calls.iter().any(|&(_, show)| !show));
        assert_eq!(g.visible.get(&101), Some(&true));
        assert_eq!(g.visible.get(&201), Some(&true));
        drop(g);

        ctrl.restore(&ops);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_hide_explicit_re_enable_recovers_after_external_autohide_clear() {
        let dir = temp_tb_dir("autohide_explicit_recover");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        let mut ctrl = TaskbarHideController::default();

        assert_eq!(
            ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Autohide, &dir),
            Ok(true)
        );
        {
            let mut g = ops.inner.lock().unwrap();
            assert_ne!(g.ab_state & ABS_AUTOHIDE_FLAG, 0);
            // Simulate Windows clearing Auto-Hide externally while Explorer keeps same PID.
            g.ab_state = ABS_ALWAYSONTOP_FLAG;
        }

        let res = ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Autohide, &dir);
        assert_eq!(res, Ok(true));
        let st = ctrl.snapshot();
        assert!(st.active);
        assert_eq!(st.status, "hidden");
        {
            let g = ops.inner.lock().unwrap();
            assert_ne!(g.ab_state & ABS_AUTOHIDE_FLAG, 0);
            assert_eq!(g.set_state_calls.len(), 2);
        }

        ctrl.restore(&ops);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_hide_autohide_with_preexisting_win_autohide_never_calls_sw_show() {
        let dir = temp_tb_dir("autohide_preexisting_no_sw_show");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_AUTOHIDE_FLAG | ABS_ALWAYSONTOP_FLAG);
        let mut ctrl = TaskbarHideController::default();

        assert_eq!(
            ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Autohide, &dir),
            Ok(true)
        );
        {
            let g = ops.inner.lock().unwrap();
            assert!(g.set_state_calls.is_empty());
            assert!(g.show_calls.is_empty());
        }

        {
            let mut g = ops.inner.lock().unwrap();
            g.pids.insert(101, 2000);
            g.pids.insert(201, 2000);
        }
        let st = ctrl.reconcile(&ops, &dir, "explorer_pid_changed");
        assert!(st.active);
        assert_eq!(st.mode, TaskbarHideMode::Autohide);
        {
            let g = ops.inner.lock().unwrap();
            assert!(g.set_state_calls.is_empty());
            assert!(g.show_calls.is_empty());
        }

        ctrl.restore(&ops);
        {
            let g = ops.inner.lock().unwrap();
            assert!(g.set_state_calls.is_empty());
            assert!(g.show_calls.is_empty());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fg_menu_cache_revalidates_uwp_title_and_window_switch() {
        assert!(fg_menu_cache_matches(101, 42, "Code", 101, 42, false, "Code - edited"));
        assert!(!fg_menu_cache_matches(101, 42, "Code", 102, 42, false, "Code"));
        assert!(!fg_menu_cache_matches(101, 42, "Code", 101, 43, false, "Code"));
        assert!(!fg_menu_cache_matches(101, 0, "Code", 101, 0, false, "Code"));
        assert!(fg_menu_cache_matches(202, 55, "Calculator", 202, 55, true, "Calculator"));
        assert!(!fg_menu_cache_matches(202, 55, "Calculator", 202, 55, true, "Settings"));
    }

    #[test]
    fn evaluate_native_acrylic_support_enforces_dwm_and_win11_22h2_build() {
        let (ok_off, msg_off) = evaluate_native_acrylic_support(10, 22621, false);
        assert!(!ok_off && msg_off.contains("DWM composition"));

        let (ok_w10, msg_w10) = evaluate_native_acrylic_support(10, 19045, true);
        assert!(!ok_w10 && msg_w10.contains("19045"));

        let (ok_w11_21h2, msg_w11_21h2) = evaluate_native_acrylic_support(10, 22000, true);
        assert!(!ok_w11_21h2 && msg_w11_21h2.contains("22000"));

        let (ok_w11_22h2, msg_w11_22h2) = evaluate_native_acrylic_support(10, 22621, true);
        assert!(ok_w11_22h2 && msg_w11_22h2.contains("22621"));
    }

    #[test]
    fn taskbar_hide_complete_no_autohide_never_calls_abm_setstate_across_wake_and_restore() {
        let dir = temp_tb_dir("complete_no_autohide");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        let mut ctrl = TaskbarHideController::default();

        assert_eq!(
            ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::CompleteNoAutohide, &dir),
            Ok(true)
        );
        let st = ctrl.snapshot();
        assert!(st.active);
        assert_eq!(st.mode, TaskbarHideMode::CompleteNoAutohide);
        assert_eq!(st.status, "hidden");
        assert!(!st.changed_autohide);
        assert!(TASKBAR_HIDDEN.load(Ordering::Relaxed));
        assert_eq!(desired_tb_enforcer_pid(), 1000);
        {
            let g = ops.inner.lock().unwrap();
            assert!(g.set_state_calls.is_empty());
            assert_eq!(g.visible.get(&101), Some(&false));
            assert_eq!(g.visible.get(&201), Some(&false));
        }

        // Simulate display wake + Explorer restart without ABS_AUTOHIDE
        {
            let mut g = ops.inner.lock().unwrap();
            g.primary = Some(301);
            g.secondaries = vec![302];
            g.pids.insert(301, 2000);
            g.pids.insert(302, 2000);
            g.classes.insert(301, PRIMARY_TB_CLASS.into());
            g.classes.insert(302, SECONDARY_TB_CLASS.into());
            g.visible.insert(301, true);
            g.visible.insert(302, true);
            g.valid.insert(301, true);
            g.valid.insert(302, true);
            g.ab_state = ABS_ALWAYSONTOP_FLAG;
        }
        let rec = ctrl.reconcile(&ops, &dir, "display_on");
        assert!(rec.active);
        assert_eq!(rec.status, "hidden");
        assert_eq!(rec.primary_hwnd, 301);
        assert_eq!(desired_tb_enforcer_pid(), 2000);
        {
            let g = ops.inner.lock().unwrap();
            assert!(g.set_state_calls.is_empty());
            assert_eq!(g.visible.get(&301), Some(&false));
            assert_eq!(g.visible.get(&302), Some(&false));
        }

        ctrl.restore(&ops);
        assert!(!TASKBAR_HIDDEN.load(Ordering::Relaxed));
        assert_eq!(desired_tb_enforcer_pid(), 0);
        {
            let g = ops.inner.lock().unwrap();
            assert!(g.set_state_calls.is_empty());
            assert_eq!(g.visible.get(&301), Some(&true));
            assert_eq!(g.visible.get(&302), Some(&true));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn taskbar_hide_switch_complete_to_complete_no_autohide_restores_autohide_and_keeps_hidden() {
        let dir = temp_tb_dir("switch_complete_to_no_autohide");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        let mut ctrl = TaskbarHideController::default();

        assert_eq!(
            ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Complete, &dir),
            Ok(true)
        );
        assert_eq!(
            ops.inner.lock().unwrap().ab_state,
            ABS_ALWAYSONTOP_FLAG | ABS_AUTOHIDE_FLAG
        );

        assert_eq!(
            ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::CompleteNoAutohide, &dir),
            Ok(true)
        );
        let st = ctrl.snapshot();
        assert_eq!(st.mode, TaskbarHideMode::CompleteNoAutohide);
        assert!(!st.changed_autohide);
        {
            let g = ops.inner.lock().unwrap();
            assert_eq!(g.ab_state, ABS_ALWAYSONTOP_FLAG);
            assert_eq!(g.visible.get(&101), Some(&false));
            assert_eq!(g.visible.get(&201), Some(&false));
        }

        assert_eq!(
            ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Autohide, &dir),
            Ok(true)
        );
        {
            let g = ops.inner.lock().unwrap();
            assert_eq!(g.ab_state, ABS_ALWAYSONTOP_FLAG | ABS_AUTOHIDE_FLAG);
            assert_eq!(g.visible.get(&101), Some(&true));
            assert_eq!(g.visible.get(&201), Some(&true));
        }

        ctrl.restore(&ops);
        assert_eq!(ops.inner.lock().unwrap().ab_state, ABS_ALWAYSONTOP_FLAG);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pidl_validator_rejects_malformed_or_oob_shitemid_lengths() {
        assert!(!is_valid_pidl(&[]));
        assert!(is_valid_pidl(&[0x00, 0x00]));
        assert!(is_valid_pidl(&[0x04, 0x00, 0xAA, 0xBB, 0x00, 0x00]));
        // cb == 1 (< 2) invalid
        assert!(!is_valid_pidl(&[0x01, 0x00, 0x00, 0x00]));
        // cb == 10 exceeds buffer len 6
        assert!(!is_valid_pidl(&[0x0A, 0x00, 0x11, 0x22, 0x00, 0x00]));
    }

    #[test]
    fn app_menu_chord_and_hwnd_validation_block_win_r_and_broadcast() {
        // Reject Win+R (0x5B, 0x52) and oversized chords
        assert!(!is_allowed_menu_chord_for_path("", &[0x5B, 0x52]));
        assert!(!is_allowed_menu_chord_for_path(r"C:\Windows\explorer.exe", &[0x5B, 0x52]));
        assert!(!is_allowed_menu_chord_for_path("", &[]));
        assert!(!is_allowed_menu_chord_for_path("", &[0x11, 0x43, 0x44, 0x45, 0x46]));
        // Allow genuine menu chord Ctrl+C (0x11, 0x43)
        assert!(is_allowed_menu_chord_for_path("", &[0x11, 0x43]));
        // Reject HWND_BROADCAST (0xFFFF) and 0
        assert!(!is_valid_non_broadcast_hwnd(0xFFFF));
        assert!(!is_valid_non_broadcast_hwnd(0));
        assert!(!is_valid_non_broadcast_hwnd(-1));
        assert!(is_valid_non_broadcast_hwnd(0x1234));
    }

    #[test]
    fn display_wake_settle_cooldown_blocks_abm_setstate_during_wake_window() {
        struct ResetWake(u64);
        impl Drop for ResetWake {
            fn drop(&mut self) {
                LAST_DISPLAY_WAKE_MS.store(self.0, Ordering::Release);
            }
        }
        let orig = LAST_DISPLAY_WAKE_MS.load(Ordering::Acquire);
        let _reset = ResetWake(orig);

        assert!(!is_within_display_wake_settle(10_000, 0));
        assert!(is_within_display_wake_settle(10_500, 10_000));
        assert!(is_within_display_wake_settle(10_000 + DISPLAY_WAKE_SETTLE_MS - 1, 10_000));
        assert!(!is_within_display_wake_settle(10_000 + DISPLAY_WAKE_SETTLE_MS, 10_000));

        let dir = temp_tb_dir("wake_settle_cooldown");
        let ops = MockTaskbarShellOps::new_two_monitor(ABS_ALWAYSONTOP_FLAG);
        let mut ctrl = TaskbarHideController::default();

        mark_display_wake_event();
        let res = ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Autohide, &dir);
        assert_eq!(res, Ok(false));
        assert_eq!(ctrl.snapshot().status, "waiting");
        assert!(ops.inner.lock().unwrap().set_state_calls.is_empty());

        LAST_DISPLAY_WAKE_MS.store(0, Ordering::Release);
        assert_eq!(
            ctrl.set_hidden_with_mode(&ops, true, TaskbarHideMode::Autohide, &dir),
            Ok(true)
        );
        ctrl.restore(&ops);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn explorer_autohide_conflict_dialog_matcher_is_strictly_scoped() {
        assert!(is_explorer_autohide_conflict_dialog(
            "explorer.exe",
            "#32770",
            "Taskbar",
            "A toolbar is already hidden on this side of your screen.\nYou can have only one auto-hide toolbar per side.",
        ));
        assert!(is_explorer_autohide_conflict_dialog(
            "Explorer.EXE",
            "#32770",
            "Thanh tác vụ",
            "A toolbar is already hidden on this side of your screen. You can have only one auto-hide toolbar per side.",
        ));
        assert!(!is_explorer_autohide_conflict_dialog(
            "notepad.exe",
            "#32770",
            "Taskbar",
            "A toolbar is already hidden on this side of your screen. You can have only one auto-hide toolbar per side.",
        ));
        assert!(!is_explorer_autohide_conflict_dialog(
            "explorer.exe",
            "Shell_TrayWnd",
            "Taskbar",
            "A toolbar is already hidden on this side of your screen.",
        ));
        assert!(!is_explorer_autohide_conflict_dialog(
            "explorer.exe",
            "#32770",
            "Confirm File Replace",
            "A toolbar is already hidden on this side of your screen.",
        ));
        assert!(!is_explorer_autohide_conflict_dialog(
            "explorer.exe",
            "#32770",
            "Taskbar",
            "Some unrelated explorer dialog text.",
        ));
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct QuickPanelAcrylicStatus {
    pub enabled: bool,
    pub active: bool,
    pub supported: bool,
    pub os_build: u32,
    pub reason: String,
}

#[repr(C)]
struct RtlOsVersionInfoW {
    os_version_info_size: u32,
    major_version: u32,
    minor_version: u32,
    build_number: u32,
    platform_id: u32,
    csd_version: [u16; 128],
}

pub fn evaluate_native_acrylic_support(
    major: u32,
    build: u32,
    composition_enabled: bool,
) -> (bool, String) {
    if !composition_enabled {
        return (
            false,
            "DWM composition đang tắt — tự chuyển về Liquid Glass CSS".to_string(),
        );
    }
    if major < 10 || build < 22621 {
        return (
            false,
            format!(
                "Cần Windows 11 22H2 (build 22621+, hiện tại build {build}) để dùng Acrylic thật — tự chuyển về Liquid Glass CSS"
            ),
        );
    }
    (
        true,
        format!("Hỗ trợ Windows 11 Acrylic (build {build})"),
    )
}

pub fn query_windows_version_and_dwm() -> (u32, u32, bool) {
    let comp = unsafe { DwmIsCompositionEnabled().map(|b| b.as_bool()).unwrap_or(false) };
    let mut major = 10u32;
    let mut build = 0u32;
    unsafe {
        if let Ok(ntdll) = GetModuleHandleW(w!("ntdll.dll")) {
            if let Some(proc_addr) = GetProcAddress(ntdll, s!("RtlGetVersion")) {
                type RtlGetVersionFn = unsafe extern "system" fn(*mut RtlOsVersionInfoW) -> i32;
                let func: RtlGetVersionFn = std::mem::transmute(proc_addr);
                let mut info = RtlOsVersionInfoW {
                    os_version_info_size: std::mem::size_of::<RtlOsVersionInfoW>() as u32,
                    major_version: 0,
                    minor_version: 0,
                    build_number: 0,
                    platform_id: 0,
                    csd_version: [0u16; 128],
                };
                if func(&mut info) == 0 {
                    major = info.major_version;
                    build = info.build_number;
                }
            }
        }
    }
    (major, build, comp)
}

pub fn probe_quick_panel_acrylic_support(enabled: bool) -> QuickPanelAcrylicStatus {
    let (major, build, comp) = query_windows_version_and_dwm();
    let (supported, reason) = evaluate_native_acrylic_support(major, build, comp);
    QuickPanelAcrylicStatus {
        enabled,
        active: false,
        supported,
        os_build: build,
        reason,
    }
}

pub fn apply_quick_panel_acrylic(
    hwnd_raw: isize,
    enabled: bool,
    dark_mode: bool,
) -> QuickPanelAcrylicStatus {
    let mut st = probe_quick_panel_acrylic_support(enabled);
    if hwnd_raw == 0 {
        return st;
    }
    let hwnd = HWND(hwnd_raw as *mut c_void);
    const ATTR_DARK: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(20);
    const ATTR_CORNER: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(33);
    const ATTR_BACKDROP: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(38);
    const DWMWCP_ROUND_VAL: i32 = 2;
    const DWMSBT_NONE_VAL: i32 = 1;
    const DWMSBT_TRANSIENT_VAL: i32 = 3;

    if !enabled || !st.supported {
        unsafe {
            if st.supported {
                let none_v = DWMSBT_NONE_VAL;
                let _ = DwmSetWindowAttribute(hwnd, ATTR_BACKDROP, &none_v as *const _ as *const c_void, 4);
            }
            let z = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 0, cyBottomHeight: 0 };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &z);
        }
        if !enabled && st.supported {
            st.reason = "Đang dùng Liquid Glass CSS (Acrylic thật đang tắt)".to_string();
        }
        return st;
    }

    unsafe {
        let dark_v: i32 = if dark_mode { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(hwnd, ATTR_DARK, &dark_v as *const _ as *const c_void, 4);
        let round_v = DWMWCP_ROUND_VAL;
        let _ = DwmSetWindowAttribute(hwnd, ATTR_CORNER, &round_v as *const _ as *const c_void, 4);
        let full = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        let m_res = DwmExtendFrameIntoClientArea(hwnd, &full);
        let acrylic_v = DWMSBT_TRANSIENT_VAL;
        let b_res = DwmSetWindowAttribute(hwnd, ATTR_BACKDROP, &acrylic_v as *const _ as *const c_void, 4);
        if m_res.is_ok() && b_res.is_ok() {
            st.active = true;
            st.reason = format!("Đang bật Acrylic Windows thật trên build {}", st.os_build);
        } else {
            let none_v = DWMSBT_NONE_VAL;
            let _ = DwmSetWindowAttribute(hwnd, ATTR_BACKDROP, &none_v as *const _ as *const c_void, 4);
            let z = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 0, cyBottomHeight: 0 };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &z);
            st.active = false;
            st.reason = "DWM từ chối Acrylic — tự chuyển về Liquid Glass CSS".to_string();
        }
    }
    st
}
