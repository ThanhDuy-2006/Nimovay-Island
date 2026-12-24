use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{GlobalFree, HGLOBAL, SIZE, S_FALSE, S_OK};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
    IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapEncoderNoCache,
    WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED,
    STATFLAG_NONAME, STATSTG, STGM_READ, STREAM_SEEK_SET,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItemImageFactory,
    IShellLinkW, SHCreateItemFromParsingName, SHCreateMemStream, SHGetKnownFolderItem,
    SHGetNameFromIDList, ShellExecuteExW, ShellExecuteW, ShellLink, KF_FLAG_DEFAULT,
    SEE_MASK_INVOKEIDLIST, SHELLEXECUTEINFOW, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_NORMALDISPLAY,
    SIGDN_PARENTRELATIVEPARSING, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

// ============================================================
// 1. FUZZY SEARCH SCORING & MATH EVALUATOR
// ============================================================
#[cfg(test)]
pub fn fuzzy_score(query: &str, name: &str) -> Option<u32> {
    let q: Vec<char> = query.trim().to_lowercase().chars().collect();
    if q.is_empty() {
        return None;
    }
    let n_low = name.to_lowercase();
    let n: Vec<char> = n_low.chars().collect();
    let qs: String = q.iter().collect();
    if n_low == qs {
        return Some(1000);
    }
    if n_low.starts_with(&qs) {
        return Some(900u32.saturating_sub((n.len() as u32).min(100)));
    }
    let words: Vec<&str> = n_low
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if let Some(i) = words.iter().position(|w| w.starts_with(&qs)) {
        return Some(800u32.saturating_sub((i as u32 * 20).min(100)));
    }
    let initials: String = words.iter().filter_map(|w| w.chars().next()).collect();
    if initials.starts_with(&qs) {
        return Some(700);
    }
    if let Some(pos) = n_low.find(&qs) {
        return Some(600u32.saturating_sub((pos as u32).min(100)));
    }
    let mut qi = 0;
    let mut gaps = 0u32;
    let mut last: Option<usize> = None;
    for (i, c) in n.iter().enumerate() {
        if qi < q.len() && *c == q[qi] {
            if let Some(l) = last {
                gaps += (i - l - 1) as u32;
            }
            last = Some(i);
            qi += 1;
        }
    }
    (qi == q.len()).then(|| 400u32.saturating_sub(gaps.min(300)))
}

#[cfg(test)]
pub fn eval_math(expr: &str) -> Option<f64> {
    let s: Vec<char> = expr
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            ',' => '.',
            '\u{00D7}' | 'x' | 'X' => '*',
            '\u{00F7}' => '/',
            c => c,
        })
        .collect();
    if s.is_empty() || !s.iter().any(|c| "+-*/^".contains(*c)) || !s.iter().any(|c| c.is_ascii_digit()) {
        return None;
    }
    if !s.iter().all(|c| c.is_ascii_digit() || "+-*/^().".contains(*c)) {
        return None;
    }
    let mut p = Parser { s: &s, i: 0 };
    let v = p.expr()?;
    (p.i == s.len() && v.is_finite()).then_some(v)
}

#[cfg(test)]
struct Parser<'a> {
    s: &'a [char],
    i: usize,
}

#[cfg(test)]
impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }
    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?;
        while let Some(c) = self.peek() {
            if c == '+' || c == '-' {
                self.i += 1;
                let r = self.term()?;
                v = if c == '+' { v + r } else { v - r };
            } else {
                break;
            }
        }
        Some(v)
    }
    fn term(&mut self) -> Option<f64> {
        let mut v = self.power()?;
        while let Some(c) = self.peek() {
            if c == '*' || c == '/' {
                self.i += 1;
                let r = self.power()?;
                v = if c == '*' { v * r } else { v / r };
            } else {
                break;
            }
        }
        Some(v)
    }
    fn power(&mut self) -> Option<f64> {
        let b = self.unary()?;
        if self.peek() == Some('^') {
            self.i += 1;
            let e = self.power()?;
            return Some(b.powf(e));
        }
        Some(b)
    }
    fn unary(&mut self) -> Option<f64> {
        match self.peek()? {
            '-' => {
                self.i += 1;
                Some(-self.unary()?)
            }
            '+' => {
                self.i += 1;
                self.unary()
            }
            _ => self.atom(),
        }
    }
    fn atom(&mut self) -> Option<f64> {
        if self.peek()? == '(' {
            self.i += 1;
            let v = self.expr()?;
            if self.peek()? != ')' {
                return None;
            }
            self.i += 1;
            return Some(v);
        }
        let start = self.i;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == '.') {
            self.i += 1;
        }
        if start == self.i {
            return None;
        }
        self.s[start..self.i].iter().collect::<String>().parse().ok()
    }
}

#[cfg(test)]
pub fn format_number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        return format!("{}", v as i64);
    }
    let s = format!("{:.10}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

// ============================================================
// 2. WIC PNG ENCODER + SHELL ICON EXTRACTION CACHE
// ============================================================
struct ComInitGuard(bool);

impl ComInitGuard {
    unsafe fn enter_mta() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self(hr == S_OK || hr == S_FALSE)
    }
}

impl Drop for ComInitGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

pub fn bgra_to_png_data_url(w: u32, h: u32, bgra: &[u8]) -> Option<String> {
    if w == 0 || h == 0 || bgra.len() < (w * h * 4) as usize {
        return None;
    }
    unsafe {
        let _com = ComInitGuard::enter_mta();
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let bmp = factory
            .CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppBGRA, w * 4, bgra)
            .ok()?;
        let stream = SHCreateMemStream(None)?;
        let enc = factory
            .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())
            .ok()?;
        enc.Initialize(&stream, WICBitmapEncoderNoCache).ok()?;
        let mut frame = None;
        enc.CreateNewFrame(&mut frame, std::ptr::null_mut()).ok()?;
        let frame = frame?;
        frame.Initialize(None).ok()?;
        frame.WriteSource(&bmp, std::ptr::null()).ok()?;
        frame.Commit().ok()?;
        enc.Commit().ok()?;
        let mut stat = STATSTG::default();
        stream.Stat(&mut stat, STATFLAG_NONAME).ok()?;
        let len = (stat.cbSize as usize).min(4 * 1024 * 1024);
        if len == 0 {
            return None;
        }
        stream.Seek(0, STREAM_SEEK_SET, None).ok()?;
        let mut bytes = vec![0u8; len];
        let mut read = 0u32;
        let hr = stream.Read(bytes.as_mut_ptr() as *mut _, len as u32, Some(&mut read));
        if hr != S_OK && hr != S_FALSE {
            return None;
        }
        bytes.truncate(read as usize);
        Some(format!("data:image/png;base64,{}", crate::base64_encode(&bytes)))
    }
}

pub fn resize_encoded_image_to_png_data_url(bytes: &[u8], max_side: u32) -> Option<String> {
    if bytes.is_empty() || max_side == 0 {
        return None;
    }
    let (w, h, buf) = unsafe {
        let _com = ComInitGuard::enter_mta();
        let stream = SHCreateMemStream(Some(bytes))?;
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let decoder = factory
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let conv = factory.CreateFormatConverter().ok()?;
        conv.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeMedianCut,
        )
        .ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        conv.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 || w > 8192 || h > 8192 {
            return None;
        }
        let stride = w.checked_mul(4)?;
        let total = (stride as usize).checked_mul(h as usize)?;
        let mut buf = vec![0u8; total];
        conv.CopyPixels(std::ptr::null(), stride, &mut buf).ok()?;
        (w, h, buf)
    };
    let (fw, fh, fbgra) = if w.max(h) > max_side {
        fit_bgra(w, h, buf, max_side)
    } else {
        (w, h, buf)
    };
    bgra_to_png_data_url(fw, fh, &fbgra)
}

const ICON_CACHE_MAX_BYTES: usize = 4 * 1024 * 1024;
const ICON_CACHE_MAX_ENTRIES: usize = 240;

struct IconCacheEntry {
    value: String,
    last_seq: u64,
    bytes: usize,
}

struct IconLruCache {
    map: HashMap<String, IconCacheEntry>,
    total_bytes: usize,
    total_key_bytes: usize,
    seq: u64,
    max_bytes: usize,
    max_key_bytes: usize,
    max_entries: usize,
}

const ICON_CACHE_MAX_KEY_LEN: usize = 4096;
const ICON_CACHE_MAX_KEY_BYTES: usize = 512 * 1024;
const MAX_CLIP_DIB_READ_BYTES: u64 = 48 * 1024 * 1024;

impl IconLruCache {
    fn new(max_bytes: usize, max_entries: usize) -> Self {
        Self {
            map: HashMap::new(),
            total_bytes: 0,
            total_key_bytes: 0,
            seq: 0,
            max_bytes,
            max_key_bytes: ICON_CACHE_MAX_KEY_BYTES,
            max_entries,
        }
    }

    fn get(&mut self, key: &str) -> Option<&str> {
        let next_seq = self.seq.wrapping_add(1);
        let entry = self.map.get_mut(key)?;
        self.seq = next_seq;
        entry.last_seq = next_seq;
        Some(&entry.value)
    }

    fn insert(&mut self, key: String, value: String) {
        if key.len() > ICON_CACHE_MAX_KEY_LEN {
            return;
        }
        if let Some(old) = self.map.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
            self.total_key_bytes = self.total_key_bytes.saturating_sub(key.len());
        }
        let bytes = value.len();
        let key_bytes = key.len();
        if bytes > self.max_bytes || key_bytes > self.max_key_bytes {
            return;
        }
        self.seq = self.seq.wrapping_add(1);
        self.total_bytes = self.total_bytes.saturating_add(bytes);
        self.total_key_bytes = self.total_key_bytes.saturating_add(key_bytes);
        self.map.insert(
            key,
            IconCacheEntry {
                value,
                last_seq: self.seq,
                bytes,
            },
        );
        while self.total_bytes > self.max_bytes
            || self.total_key_bytes > self.max_key_bytes
            || self.map.len() > self.max_entries
        {
            let Some(victim_key) = self
                .map
                .iter()
                .min_by_key(|(_, e)| e.last_seq)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            if let Some(removed) = self.map.remove(&victim_key) {
                self.total_bytes = self.total_bytes.saturating_sub(removed.bytes);
                self.total_key_bytes = self.total_key_bytes.saturating_sub(victim_key.len());
            }
        }
    }
}

static ICON_CACHE: Mutex<Option<IconLruCache>> = Mutex::new(None);

fn fit_bgra(w: u32, h: u32, bgra: Vec<u8>, px: u32) -> (u32, u32, Vec<u8>) {
    if w <= px && h <= px {
        return (w, h, bgra);
    }
    let k = (px as f32 / w.max(h) as f32).min(1.0);
    let (ow, oh) = (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1));
    let (sx, sy) = (w as f32 / ow as f32, h as f32 / oh as f32);
    let mut out = vec![0u8; (ow * oh * 4) as usize];
    for y in 0..oh {
        let (y0, y1) = (y as f32 * sy, (y + 1) as f32 * sy);
        for x in 0..ow {
            let (x0, x1) = (x as f32 * sx, (x + 1) as f32 * sx);
            let mut acc = [0f32; 4];
            let mut wsum = 0f32;
            let mut yy = y0.floor() as u32;
            while (yy as f32) < y1 && yy < h {
                let wy = ((yy + 1) as f32).min(y1) - (yy as f32).max(y0);
                let mut xx = x0.floor() as u32;
                while (xx as f32) < x1 && xx < w {
                    let wx = ((xx + 1) as f32).min(x1) - (xx as f32).max(x0);
                    let weight = wx * wy;
                    let i = ((yy * w + xx) * 4) as usize;
                    for c in 0..4 {
                        acc[c] += bgra[i + c] as f32 * weight;
                    }
                    wsum += weight;
                    xx += 1;
                }
                yy += 1;
            }
            let o = ((y * ow + x) * 4) as usize;
            for c in 0..4 {
                out[o + c] = (acc[c] / wsum.max(1e-6)).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    (ow, oh, out)
}

fn read_dib_bounded(path: &Path) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_CLIP_DIB_READ_BYTES {
        return None;
    }
    std::fs::read(path).ok()
}

pub(crate) fn is_unc_or_device_path(raw: &str) -> bool {
    let t = raw.trim();
    let lower = t.to_ascii_lowercase();
    t.starts_with(r"\\")
        || t.starts_with("//")
        || lower.starts_with(r"\\?\unc\")
        || lower.starts_with(r"\\.\")
        || lower.starts_with("unc\\")
        || lower.starts_with("file:////")
}

pub fn get_shell_icon_data_url(path: &str, px: i32, thumb: bool) -> Option<String> {
    let clean = path.split('?').next().unwrap_or(path).trim();
    if clean.is_empty()
        || clean.len() > ICON_CACHE_MAX_KEY_LEN
        || clean.chars().any(|c| c.is_control())
        || is_unc_or_device_path(clean)
    {
        return None;
    }
    let key = format!("{}|{}|{}", clean.to_lowercase(), px, thumb);
    if let Ok(mut g) = ICON_CACHE.lock() {
        let cache = g.get_or_insert_with(|| IconLruCache::new(ICON_CACHE_MAX_BYTES, ICON_CACHE_MAX_ENTRIES));
        if let Some(hit) = cache.get(&key) {
            return (!hit.is_empty()).then(|| hit.to_string());
        }
    }

    let url = unsafe {
        let _com = ComInitGuard::enter_mta();
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(clean), None).ok()?;
        let req = px.saturating_mul(2).clamp(48, 256);
        let flags = if thumb {
            SIIGBF_RESIZETOFIT | SIIGBF_BIGGERSIZEOK
        } else {
            SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK
        };
        let hbmp = factory
            .GetImage(SIZE { cx: req, cy: req }, flags)
            .or_else(|_| factory.GetImage(SIZE { cx: req, cy: req }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK))
            .ok()?;
        let mut bm = BITMAP::default();
        let got = GetObjectW(
            HGDIOBJ(hbmp.0),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bm as *mut _ as *mut _),
        );
        if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            return None;
        }
        let (w, h) = (bm.bmWidth as u32, bm.bmHeight as u32);
        if w == 0 || h == 0 || w > 2048 || h > 2048 {
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            return None;
        }
        let Some(buf_len) = (w as usize).checked_mul(h as usize).and_then(|pxs| pxs.checked_mul(4)) else {
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            return None;
        };
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; buf_len];
        let dc = GetDC(None);
        if dc.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            return None;
        }
        let lines = GetDIBits(
            dc,
            hbmp,
            0,
            h,
            Some(buf.as_mut_ptr() as *mut _),
            &mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        let _ = DeleteObject(HGDIOBJ(hbmp.0));
        if lines == 0 {
            return None;
        }
        if buf.chunks_exact(4).all(|p| p[3] == 0) {
            for p in buf.chunks_exact_mut(4) {
                p[3] = 255;
            }
        }
        let (fw, fh, fbgra) = fit_bgra(w, h, buf, px.clamp(16, 128) as u32);
        bgra_to_png_data_url(fw, fh, &fbgra)
    };

    if let Ok(mut g) = ICON_CACHE.lock() {
        let cache = g.get_or_insert_with(|| IconLruCache::new(ICON_CACHE_MAX_BYTES, ICON_CACHE_MAX_ENTRIES));
        cache.insert(key, url.clone().unwrap_or_default());
    }
    url
}

// ============================================================
// 3. INSTALLED WINDOWS APPS INDEXER (FOLDERID_AppsFolder)
// ============================================================
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct InstalledApp {
    pub name: String,
    pub path: String,
    pub category: String,
}

static APPS_CACHE: Mutex<Option<Vec<InstalledApp>>> = Mutex::new(None);

fn app_category(name: &str, path: &str) -> &'static str {
    let l = format!("{} {}", name.to_lowercase(), path.to_lowercase());
    if ["chrome", "edge", "firefox", "brave", "opera", "arc", "vivaldi", "cốc cốc", "browser"]
        .iter()
        .any(|k| l.contains(k))
    {
        "browser"
    } else if [
        "code", "studio", "terminal", "powershell", "cmd", "git", "rust", "python", "cursor",
        "windsurf", "intellij", "docker", "notepad++",
    ]
    .iter()
    .any(|k| l.contains(k))
    {
        "dev"
    } else if ["word", "excel", "powerpoint", "onenote", "outlook", "notion", "obsidian", "pdf", "office"]
        .iter()
        .any(|k| l.contains(k))
    {
        "office"
    } else if ["spotify", "music", "vlc", "video", "photo", "paint", "clipchamp", "obs", "steam", "xbox"]
        .iter()
        .any(|k| l.contains(k))
    {
        "media"
    } else if ["settings", "control", "explorer", "task manager", "calculator", "store", "defender", "microsoft.windows"]
        .iter()
        .any(|k| l.contains(k))
    {
        "system"
    } else {
        "other"
    }
}

pub fn list_installed_apps(force_refresh: bool) -> Vec<InstalledApp> {
    if !force_refresh {
        if let Ok(g) = APPS_CACHE.lock() {
            if let Some(list) = g.as_ref() {
                return list.clone();
            }
        }
    }
    let mut out = Vec::new();
    unsafe {
        let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        if let Ok(folder) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) {
            if let Ok(en) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) {
                loop {
                    let mut batch: [Option<IShellItem>; 16] = Default::default();
                    let mut got = 0u32;
                    if en.Next(&mut batch, Some(&mut got)).is_err() || got == 0 {
                        break;
                    }
                    for item in batch.iter().take(got as usize).flatten() {
                        let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok().and_then(|p| {
                            let s = p.to_string().ok();
                            CoTaskMemFree(Some(p.0 as *const _));
                            s
                        });
                        let rel = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).ok().and_then(|p| {
                            let s = p.to_string().ok();
                            CoTaskMemFree(Some(p.0 as *const _));
                            s
                        });
                        if let (Some(name), Some(rel)) = (name, rel) {
                            let clean = name.trim().to_string();
                            if !clean.is_empty() {
                                let path = format!("shell:AppsFolder\\{rel}");
                                let category = app_category(&clean, &path).to_string();
                                out.push(InstalledApp {
                                    name: clean,
                                    path,
                                    category,
                                });
                            }
                        }
                    }
                }
            }
        }
        if com {
            CoUninitialize();
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out.dedup_by(|a, b| a.path == b.path);
    if let Ok(mut g) = APPS_CACHE.lock() {
        *g = Some(out.clone());
    }
    out
}

// ============================================================
// 4. LOCAL FILE SEARCH, RECENT FILES & DOWNLOADS STACK
// ============================================================
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct FileHit {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub ext: String,
    pub dir_label: String,
}

fn search_roots() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        for d in ["Desktop", "Documents", "Downloads", "Pictures", "Videos", "Music"] {
            let p = home.join(d);
            if p.is_dir() {
                v.push(p);
            }
        }
    }
    if let Some(od) = std::env::var_os("OneDrive").map(PathBuf::from) {
        if od.is_dir() && !v.iter().any(|p| p.starts_with(&od)) {
            v.push(od);
        }
    }
    v
}

fn skip_dir_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with('.')
        || matches!(
            lower.as_str(),
            "node_modules" | "target" | "appdata" | "$recycle.bin" | "system volume information"
        )
}

fn matches_file_filter(filter: &str, is_dir: bool, ext: &str) -> bool {
    match filter {
        "folder" => is_dir,
        "image" => !is_dir && matches!(ext, "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg" | "ico"),
        "doc" => !is_dir && matches!(ext, "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "csv"),
        "code" => !is_dir && matches!(ext, "rs" | "js" | "ts" | "tsx" | "jsx" | "py" | "html" | "css" | "json" | "toml" | "yaml" | "c" | "cpp" | "java" | "go"),
        _ => true,
    }
}

pub fn search_in_roots(
    roots: &[PathBuf],
    query: &str,
    filter: &str,
    budget: Duration,
    limit: usize,
    max_depth: usize,
) -> Vec<FileHit> {
    let words: Vec<String> = query.split_whitespace().map(|w| w.to_lowercase()).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let start = Instant::now();
    let mut found = Vec::new();
    let mut visited = 0usize;
    let mut queue: VecDeque<(PathBuf, usize)> = roots.iter().map(|r| (r.clone(), 0)).collect();
    while let Some((dir, depth)) = queue.pop_front() {
        if start.elapsed() > budget || visited > 55_000 || found.len() >= limit * 6 {
            break;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            visited += 1;
            let name = e.file_name().to_string_lossy().to_string();
            let Ok(ft) = e.file_type() else { continue };
            let is_dir = ft.is_dir();
            let ext = Path::new(&name)
                .extension()
                .map(|x| x.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            let lower = name.to_lowercase();
            if words.iter().all(|w| lower.contains(w.as_str()))
                && matches_file_filter(filter, is_dir, &ext)
            {
                let p = e.path();
                let dir_label = p
                    .parent()
                    .and_then(|pr| pr.file_name())
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                found.push(FileHit {
                    name: name.clone(),
                    path: p.to_string_lossy().to_string(),
                    is_dir,
                    ext,
                    dir_label,
                });
            }
            if is_dir && depth < max_depth && !skip_dir_name(&name) {
                queue.push_back((e.path(), depth + 1));
            }
        }
    }
    let q0 = words[0].clone();
    found.sort_by_key(|h| {
        let n = h.name.to_lowercase();
        (!n.starts_with(&q0), !h.is_dir, n.len())
    });
    found.truncate(limit);
    found
}

pub fn search_local_files(query: &str, filter: Option<String>, limit: usize) -> Vec<FileHit> {
    search_in_roots(
        &search_roots(),
        query,
        filter.as_deref().unwrap_or("all"),
        Duration::from_millis(450),
        limit.clamp(1, 50),
        5,
    )
}

pub(crate) unsafe fn resolve_shortcut_target_and_args(path: &str) -> Option<(String, String)> {
    if !path.to_ascii_lowercase().ends_with(".lnk") {
        return Some((path.to_string(), String::new()));
    }
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = windows::core::Interface::cast(&link).ok()?;
        file.Load(&HSTRING::from(path), STGM_READ).ok()?;

        let mut arg_buf = [0u16; 1024];
        let args = if link.GetArguments(&mut arg_buf).is_ok() {
            let n = arg_buf.iter().position(|c| *c == 0).unwrap_or(arg_buf.len());
            String::from_utf16_lossy(&arg_buf[..n])
        } else {
            String::new()
        };

        let mut buf = [0u16; 520];
        if link.GetPath(&mut buf, std::ptr::null_mut(), 0).is_ok() {
            let n = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
            let target = String::from_utf16_lossy(&buf[..n]);
            if !target.is_empty() {
                return Some((target, args));
            }
        }
        let pidl = link.GetIDList().ok()?;
        struct PidlGuard(*mut windows::Win32::UI::Shell::Common::ITEMIDLIST);
        impl Drop for PidlGuard {
            fn drop(&mut self) {
                if !self.0.is_null() {
                    unsafe { CoTaskMemFree(Some(self.0 as *const _)) };
                }
            }
        }
        let _pidl_guard = PidlGuard(pidl);
        let name = SHGetNameFromIDList(pidl, SIGDN_DESKTOPABSOLUTEPARSING).ok()?;
        let parsed = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const _));
        parsed.map(|t| (t, args))
    }
}

pub(crate) unsafe fn resolve_shortcut_target(path: &str) -> Option<String> {
    unsafe { resolve_shortcut_target_and_args(path).map(|(target, _)| target) }
}

pub(crate) fn has_suspicious_shortcut_args(args: &str) -> bool {
    let trimmed = args.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("http://")
        || lower.contains("https://")
        || lower.contains("javascript:")
        || lower.contains("file://")
        || lower.contains(r"\\")
        || lower.contains("//")
    {
        return true;
    }
    const DANGEROUS_TOKENS: &[&str] = &[
        "-enc",
        "-encodedcommand",
        "-executionpolicy",
        "bypass",
        "cmd /c",
        "cmd.exe",
        "powershell",
        "pwsh",
        "mshta",
        "rundll32",
        "regsvr32",
        "wscript",
        "cscript",
        "certutil",
        "bitsadmin",
    ];
    DANGEROUS_TOKENS.iter().any(|tok| lower.contains(tok))
}

pub fn get_recent_files(limit: usize) -> Vec<FileHit> {
    let Some(appdata) = std::env::var_os("APPDATA") else { return Vec::new() };
    let dir = PathBuf::from(appdata).join("Microsoft").join("Windows").join("Recent");
    let Ok(rd) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut links: Vec<(SystemTime, PathBuf)> = rd
        .flatten()
        .take(1500)
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    links.sort_by(|a, b| b.0.cmp(&a.0));

    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
    let mut out = Vec::new();
    for (_, l) in links {
        if out.len() >= limit.clamp(1, 30) {
            break;
        }
        let Some(target) = (unsafe { resolve_shortcut_target(&l.to_string_lossy()) }) else { continue };
        let p = PathBuf::from(&target);
        if !p.is_file() || out.iter().any(|h: &FileHit| h.path.eq_ignore_ascii_case(&target)) {
            continue;
        }
        let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let ext = p.extension().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let dir_label = p.parent().and_then(|pr| pr.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        out.push(FileHit { name, path: target, is_dir: false, ext, dir_label });
    }
    if com {
        unsafe { CoUninitialize() };
    }
    out
}

pub fn get_downloads_latest(limit: usize) -> Vec<FileHit> {
    let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) else { return Vec::new() };
    let dir = home.join("Downloads");
    let Ok(rd) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut v: Vec<(SystemTime, FileHit)> = Vec::new();
    for e in rd.flatten().take(2000) {
        let name = e.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        if name.starts_with('.')
            || lower == "desktop.ini"
            || [".crdownload", ".part", ".tmp", ".download", ".partial"]
                .iter()
                .any(|ext| lower.ends_with(ext))
        {
            continue;
        }
        let Ok(md) = e.metadata() else { continue };
        let t = md.modified().unwrap_or(UNIX_EPOCH);
        let p = e.path();
        let ext = p.extension().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        v.push((
            t,
            FileHit {
                name,
                path: p.to_string_lossy().to_string(),
                is_dir: md.is_dir(),
                ext,
                dir_label: "Downloads".into(),
            },
        ));
    }
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().take(limit.clamp(1, 30)).map(|(_, h)| h).collect()
}

// ============================================================
// 5. CLIPBOARD IMAGES & PRIVACY-SAFE CLIPBOARD READER
// ============================================================
#[derive(Clone, Debug, Serialize)]
pub struct ClipboardImageItem {
    pub id: String,
    pub w: u32,
    pub h: u32,
    pub pinned: bool,
    pub thumb_b64: String,
    pub at: u64,
}

#[derive(Clone, Debug)]
pub enum ClipboardCapture {
    Text(String),
    Image(ClipboardImageItem),
}

const CF_UNICODETEXT_ID: u32 = 13;
const CF_DIB_ID: u32 = 8;
const MAX_CLIP_IMAGES: usize = 12;
const MAX_PINNED_IMAGES: usize = 20;
const CLIP_THUMB_CACHE_BUDGET_BYTES: usize = 12 * 1024 * 1024;
const CLIP_DISK_UNPINNED_BUDGET_BYTES: usize = 128 * 1024 * 1024;

#[derive(Clone, Debug)]
struct ClipImageRecord {
    id: u64,
    w: u32,
    h: u32,
    pinned: bool,
    at: u64,
    dib_bytes: usize,
    thumb_b64: Option<String>,
    thumb_bytes: usize,
}

static CLIP_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static CLIP_IMAGES: Mutex<Vec<ClipImageRecord>> = Mutex::new(Vec::new());
static PINNED_IDS: Mutex<Vec<u64>> = Mutex::new(Vec::new());
pub static CLIPBOARD_KEEP_ENABLED: AtomicBool = AtomicBool::new(true);

pub fn set_clipboard_keep_enabled(keep: bool) {
    CLIPBOARD_KEEP_ENABLED.store(keep, Ordering::Relaxed);
}

fn parse_clip_id(id_str: &str) -> Result<u64, String> {
    let clean = id_str.trim();
    if clean.is_empty() || !clean.bytes().all(|b| b.is_ascii_digit()) {
        return Err("ID ảnh không hợp lệ".to_string());
    }
    clean.parse::<u64>().map_err(|_| "ID ảnh không hợp lệ".to_string())
}

fn clip_pinned_path(dir: &Path, id: u64) -> PathBuf {
    dir.join("clip").join(format!("{id}.dib"))
}

fn clip_cache_path(dir: &Path, id: u64) -> PathBuf {
    dir.join("clip_cache").join(format!("{id}.dib"))
}

fn write_dib_atomic(path: &Path, dib: &[u8]) -> Result<(), String> {
    let Some(parent) = path.parent() else {
        return Err("Đường dẫn lưu ảnh không hợp lệ".into());
    };
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("dib.tmp");
    if let Err(e) = std::fs::write(&tmp, dib) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(())
}

fn remove_dib_files(dir: &Path, id: u64) {
    for p in [
        clip_pinned_path(dir, id),
        clip_pinned_path(dir, id).with_extension("dib.tmp"),
        clip_cache_path(dir, id),
        clip_cache_path(dir, id).with_extension("dib.tmp"),
    ] {
        let _ = std::fs::remove_file(p);
    }
}

fn decode_dib_to_thumb_data_url(dib: &[u8]) -> Option<(u32, u32, String)> {
    let (dw, dh, bgra) = dib_to_bgra(dib)?;
    let (tw, th, thumb) = thumbnail_bgra(&bgra, dw, dh, 180);
    drop(bgra);
    let thumb_b64 = bgra_to_png_data_url(tw, th, &thumb)?;
    Some((dw, dh, thumb_b64))
}

fn enforce_thumb_ram_budget(records: &mut [ClipImageRecord], budget_bytes: usize) {
    let mut total: usize = records.iter().map(|r| r.thumb_bytes).sum();
    while total > budget_bytes {
        let victim_idx = records
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.pinned && (r.thumb_b64.is_some() || r.thumb_bytes > 0))
            .min_by_key(|(idx, r)| (r.at, std::cmp::Reverse(*idx)))
            .map(|(idx, _)| idx)
            .or_else(|| {
                records
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.pinned && (r.thumb_b64.is_some() || r.thumb_bytes > 0))
                    .min_by_key(|(idx, r)| (r.at, std::cmp::Reverse(*idx)))
                    .map(|(idx, _)| idx)
            });
        let Some(idx) = victim_idx else { break };
        total = total.saturating_sub(records[idx].thumb_bytes);
        records[idx].thumb_b64 = None;
        records[idx].thumb_bytes = 0;
    }
}

fn enforce_unpinned_limits(records: &mut Vec<ClipImageRecord>, pins: &[u64]) -> Vec<u64> {
    let mut unpinned_count = 0usize;
    let mut unpinned_disk_bytes = 0usize;
    let mut evicted = Vec::new();
    records.retain(|rec| {
        if pins.contains(&rec.id) || rec.pinned {
            return true;
        }
        unpinned_count += 1;
        unpinned_disk_bytes = unpinned_disk_bytes.saturating_add(rec.dib_bytes);
        if unpinned_count <= MAX_CLIP_IMAGES && unpinned_disk_bytes <= CLIP_DISK_UNPINNED_BUDGET_BYTES
        {
            true
        } else {
            evicted.push(rec.id);
            false
        }
    });
    evicted
}

fn sweep_clip_cache_dir(data_dir: &Path) {
    let cache_dir = data_dir.join("clip_cache");
    let Ok(entries) = std::fs::read_dir(&cache_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            let _ = std::fs::remove_file(p);
        }
    }
}

pub fn init_clip_store(data_dir: PathBuf) {
    if let Ok(mut d) = CLIP_DIR.lock() {
        *d = Some(data_dir.clone());
    }
    {
        let mut pins = PINNED_IDS.lock().unwrap_or_else(|e| e.into_inner());
        let mut imgs = CLIP_IMAGES.lock().unwrap_or_else(|e| e.into_inner());
        pins.clear();
        imgs.clear();
    }
    sweep_clip_cache_dir(&data_dir);

    let pins_path = data_dir.join("clip_pins.txt");
    let mut dirty_pins = false;
    if let Ok(text) = std::fs::read_to_string(&pins_path) {
        let mut loaded_pins = Vec::new();
        let mut loaded_imgs = Vec::new();
        for line in text.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() == 4 && parts[0] == "I" {
                if let (Ok(id), Ok(w), Ok(h)) = (
                    parts[1].parse::<u64>(),
                    parts[2].parse::<u32>(),
                    parts[3].parse::<u32>(),
                ) {
                    if loaded_pins.contains(&id) || loaded_pins.len() >= MAX_PINNED_IMAGES {
                        dirty_pins = true;
                        continue;
                    }
                    let dib_path = clip_pinned_path(&data_dir, id);
                    let Some(dib) = read_dib_bounded(&dib_path) else {
                        dirty_pins = true;
                        continue;
                    };
                    let dib_bytes = dib.len();
                    let decoded = decode_dib_to_thumb_data_url(&dib);
                    drop(dib);
                    let Some((dw, dh, thumb_b64)) = decoded else {
                        dirty_pins = true;
                        continue;
                    };
                    let thumb_bytes = thumb_b64.len();
                    loaded_pins.push(id);
                    loaded_imgs.push(ClipImageRecord {
                        id,
                        w: if w > 0 { w } else { dw },
                        h: if h > 0 { h } else { dh },
                        pinned: true,
                        at: now_secs(),
                        dib_bytes,
                        thumb_b64: Some(thumb_b64),
                        thumb_bytes,
                    });
                }
            }
        }
        enforce_thumb_ram_budget(&mut loaded_imgs, CLIP_THUMB_CACHE_BUDGET_BYTES);
        let mut pins = PINNED_IDS.lock().unwrap_or_else(|e| e.into_inner());
        let mut imgs = CLIP_IMAGES.lock().unwrap_or_else(|e| e.into_inner());
        *pins = loaded_pins;
        *imgs = loaded_imgs;
    }
    if dirty_pins {
        save_clip_pins_file();
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn fingerprint_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let step = (bytes.len() / 4096).max(1);
    for b in bytes.iter().step_by(step) {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^ bytes.len() as u64
}

pub fn dib_to_bgra(dib: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let u32_at = |i: usize| -> Option<u32> { Some(u32::from_le_bytes(dib.get(i..i + 4)?.try_into().ok()?)) };
    let i32_at = |i: usize| -> Option<i32> { Some(i32::from_le_bytes(dib.get(i..i + 4)?.try_into().ok()?)) };
    let u16_at = |i: usize| -> Option<u16> { Some(u16::from_le_bytes(dib.get(i..i + 2)?.try_into().ok()?)) };

    let header = u32_at(0)? as usize;
    let w = i32_at(4)?;
    let h = i32_at(8)?;
    let bits = u16_at(14)?;
    let compression = u32_at(16)?;
    if header < 40 || w <= 0 || h == 0 || !(bits == 24 || bits == 32) || !(compression == 0 || compression == 3) {
        return None;
    }
    let (w, top_down, h) = (w as u32, h < 0, h.unsigned_abs());
    if w > 8192 || h > 8192 {
        return None;
    }
    let colors = u32_at(32).unwrap_or(0) as usize;
    let masks = if compression == 3 && header == 40 { 12 } else { 0 };
    let offset = header + masks + colors * 4;
    let bpp = bits as usize / 8;
    let stride = (w as usize * bpp).div_ceil(4) * 4;
    let need = offset.checked_add(stride.checked_mul(h as usize)?)?;
    if dib.len() < need {
        return None;
    }
    let mut out = vec![0u8; w as usize * h as usize * 4];
    let mut any_alpha = false;
    for y in 0..h as usize {
        let src_row = if top_down { y } else { h as usize - 1 - y };
        let src = &dib[offset + src_row * stride..];
        for x in 0..w as usize {
            let s = &src[x * bpp..x * bpp + bpp];
            let o = (y * w as usize + x) * 4;
            out[o] = s[0];
            out[o + 1] = s[1];
            out[o + 2] = s[2];
            out[o + 3] = if bpp == 4 { s[3] } else { 255 };
            any_alpha |= bpp == 4 && s[3] != 0;
        }
    }
    if !any_alpha {
        for px in out.chunks_exact_mut(4) {
            px[3] = 255;
        }
    }
    Some((w, h, out))
}

pub fn thumbnail_bgra(bgra: &[u8], w: u32, h: u32, max_side: u32) -> (u32, u32, Vec<u8>) {
    let k = (max_side as f32 / w.max(h) as f32).min(1.0);
    let (tw, th) = (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1));
    let mut out = vec![0u8; (tw * th * 4) as usize];
    for ty in 0..th {
        let (y0, y1) = (ty * h / th, ((ty + 1) * h / th).max(ty * h / th + 1).min(h));
        for tx in 0..tw {
            let (x0, x1) = (tx * w / tw, ((tx + 1) * w / tw).max(tx * w / tw + 1).min(w));
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = ((y * w + x) * 4) as usize;
                    for c in 0..4 {
                        acc[c] += bgra[i + c] as u32;
                    }
                    n += 1;
                }
            }
            let o = ((ty * tw + tx) * 4) as usize;
            for c in 0..4 {
                out[o + c] = (acc[c] / n.max(1)) as u8;
            }
        }
    }
    (tw, th, out)
}

fn save_clip_pins_file() {
    let dir = CLIP_DIR.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(dir) = dir else { return };
    let pins = PINNED_IDS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let imgs = CLIP_IMAGES.lock().unwrap_or_else(|e| e.into_inner());
    let mut txt = String::new();
    for id in pins.iter().take(MAX_PINNED_IMAGES) {
        if let Some(rec) = imgs.iter().find(|r| r.id == *id) {
            txt.push_str(&format!("I\t{id}\t{}\t{}\n", rec.w, rec.h));
        }
    }
    drop(imgs);
    let pins_path = dir.join("clip_pins.txt");
    let tmp_path = dir.join("clip_pins.txt.tmp");
    if std::fs::write(&tmp_path, txt.as_bytes()).is_ok() {
        if std::fs::rename(&tmp_path, &pins_path).is_err() {
            let _ = std::fs::remove_file(&tmp_path);
        }
    }
}

pub(crate) fn decode_utf16_bounded(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn insert_clip_dib_bytes(dib: Vec<u8>, thumb_budget_bytes: usize) -> Option<ClipboardImageItem> {
    if !CLIPBOARD_KEEP_ENABLED.load(Ordering::Relaxed) {
        return None;
    }
    let id = fingerprint_bytes(&dib);
    let dib_bytes = dib.len();
    let is_pinned = PINNED_IDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains(&id);
    let dir = CLIP_DIR.lock().unwrap_or_else(|e| e.into_inner()).clone();

    if let Some(ref d) = dir {
        let target = if is_pinned {
            clip_pinned_path(d, id)
        } else {
            clip_cache_path(d, id)
        };
        if write_dib_atomic(&target, &dib).is_err() {
            return None;
        }
    }

    let decoded = decode_dib_to_thumb_data_url(&dib);
    drop(dib);
    let (dw, dh, thumb_b64) = decoded?;
    let at = now_secs();
    let thumb_bytes = thumb_b64.len();
    let item = ClipboardImageItem {
        id: id.to_string(),
        w: dw,
        h: dh,
        pinned: is_pinned,
        thumb_b64: thumb_b64.clone(),
        at,
    };

    let evicted_ids = {
        let pins = PINNED_IDS.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut imgs = CLIP_IMAGES.lock().unwrap_or_else(|e| e.into_inner());
        let actual_pinned = pins.contains(&id);
        imgs.retain(|r| r.id != id);
        imgs.insert(
            0,
            ClipImageRecord {
                id,
                w: dw,
                h: dh,
                pinned: actual_pinned,
                at,
                dib_bytes,
                thumb_b64: Some(thumb_b64),
                thumb_bytes,
            },
        );
        let evicted = enforce_unpinned_limits(&mut imgs, &pins);
        enforce_thumb_ram_budget(&mut imgs, thumb_budget_bytes);
        evicted
    };

    if let Some(ref d) = dir {
        for eid in evicted_ids {
            let _ = std::fs::remove_file(clip_cache_path(d, eid));
            let _ = std::fs::remove_file(clip_cache_path(d, eid).with_extension("dib.tmp"));
        }
    }

    Some(item)
}

pub fn read_clipboard_item() -> Option<ClipboardCapture> {
    enum RawClip {
        Text(String),
        Dib(Vec<u8>),
    }

    let raw_item: Option<RawClip> = unsafe {
        let mut cap: Option<RawClip> = None;
        for _ in 0..3 {
            if OpenClipboard(None).is_ok() {
                cap = (|| {
                    let fmt_excl = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
                    if fmt_excl != 0 && IsClipboardFormatAvailable(fmt_excl).is_ok() {
                        return None;
                    }
                    let fmt_can = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
                    if fmt_can != 0 && IsClipboardFormatAvailable(fmt_can).is_ok() {
                        if let Ok(h) = GetClipboardData(fmt_can) {
                            let g = windows::Win32::Foundation::HGLOBAL(h.0);
                            let p = GlobalLock(g) as *const u8;
                            if !p.is_null() {
                                let sz = GlobalSize(g);
                                let blocked = sz < 4 || std::slice::from_raw_parts(p, 4) == [0, 0, 0, 0];
                                let _ = GlobalUnlock(g);
                                if blocked {
                                    return None;
                                }
                            }
                        }
                    }

                    if IsClipboardFormatAvailable(CF_UNICODETEXT_ID).is_ok() {
                        let h = GetClipboardData(CF_UNICODETEXT_ID).ok()?;
                        let g = windows::Win32::Foundation::HGLOBAL(h.0);
                        let byte_len = GlobalSize(g);
                        let p = GlobalLock(g) as *const u16;
                        if !p.is_null() {
                            let max_u16 = (byte_len / 2).min(200_000);
                            let s = if max_u16 > 0 {
                                let slice = std::slice::from_raw_parts(p, max_u16);
                                decode_utf16_bounded(slice)
                            } else {
                                String::new()
                            };
                            let _ = GlobalUnlock(g);
                            let clean = s.trim_end_matches(['\r', '\n', '\0']).to_string();
                            if !clean.trim().is_empty() {
                                return Some(RawClip::Text(clean.chars().take(4000).collect()));
                            }
                        }
                    }

                    if IsClipboardFormatAvailable(CF_DIB_ID).is_ok() {
                        let h = GetClipboardData(CF_DIB_ID).ok()?;
                        let g = windows::Win32::Foundation::HGLOBAL(h.0);
                        let n = GlobalSize(g);
                        if n > 40 && n <= 48 * 1024 * 1024 {
                            let p = GlobalLock(g) as *const u8;
                            if !p.is_null() {
                                let dib = std::slice::from_raw_parts(p, n).to_vec();
                                let _ = GlobalUnlock(g);
                                return Some(RawClip::Dib(dib));
                            }
                        }
                    }
                    None
                })();
                let _ = CloseClipboard();
                break;
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        cap
    };

    match raw_item? {
        RawClip::Text(t) => Some(ClipboardCapture::Text(t)),
        RawClip::Dib(dib) => {
            insert_clip_dib_bytes(dib, CLIP_THUMB_CACHE_BUDGET_BYTES).map(ClipboardCapture::Image)
        }
    }
}

pub fn list_clipboard_images() -> Vec<ClipboardImageItem> {
    let dir = CLIP_DIR.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let missing: Vec<(u64, bool)> = {
        let pins = PINNED_IDS.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let imgs = CLIP_IMAGES.lock().unwrap_or_else(|e| e.into_inner());
        imgs.iter()
            .filter(|r| r.thumb_b64.is_none())
            .map(|r| (r.id, pins.contains(&r.id)))
            .collect()
    };

    let mut restored: HashMap<u64, String> = HashMap::new();
    if let Some(ref d) = dir {
        for (id, pinned) in missing {
            let primary = if pinned {
                clip_pinned_path(d, id)
            } else {
                clip_cache_path(d, id)
            };
            let fallback = if pinned {
                clip_cache_path(d, id)
            } else {
                clip_pinned_path(d, id)
            };
            let dib_opt = read_dib_bounded(&primary)
                .or_else(|| read_dib_bounded(&fallback));
            if let Some(dib) = dib_opt {
                let decoded = decode_dib_to_thumb_data_url(&dib);
                drop(dib);
                if let Some((_, _, thumb_b64)) = decoded {
                    restored.insert(id, thumb_b64);
                }
            }
        }
    }

    let pins = PINNED_IDS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut imgs = CLIP_IMAGES.lock().unwrap_or_else(|e| e.into_inner());
    for rec in imgs.iter_mut() {
        rec.pinned = pins.contains(&rec.id);
        if rec.thumb_b64.is_none() {
            if let Some(b64) = restored.get(&rec.id) {
                rec.thumb_bytes = b64.len();
                rec.thumb_b64 = Some(b64.clone());
            }
        }
    }
    enforce_thumb_ram_budget(&mut imgs, CLIP_THUMB_CACHE_BUDGET_BYTES);

    let mut out: Vec<ClipboardImageItem> = imgs
        .iter()
        .map(|rec| ClipboardImageItem {
            id: rec.id.to_string(),
            w: rec.w,
            h: rec.h,
            pinned: rec.pinned,
            thumb_b64: rec
                .thumb_b64
                .clone()
                .or_else(|| restored.get(&rec.id).cloned())
                .unwrap_or_default(),
            at: rec.at,
        })
        .collect();
    out.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.at.cmp(&a.at)));
    out
}

fn load_clip_dib_for_copy(id: u64) -> Result<Vec<u8>, String> {
    let is_pinned = {
        let pins = PINNED_IDS.lock().unwrap_or_else(|e| e.into_inner());
        let imgs = CLIP_IMAGES.lock().unwrap_or_else(|e| e.into_inner());
        pins.contains(&id) || imgs.iter().any(|r| r.id == id && r.pinned)
    };
    let dir = CLIP_DIR.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let dib = if let Some(ref d) = dir {
        let primary = if is_pinned {
            clip_pinned_path(d, id)
        } else {
            clip_cache_path(d, id)
        };
        let fallback = if is_pinned {
            clip_cache_path(d, id)
        } else {
            clip_pinned_path(d, id)
        };
        read_dib_bounded(&primary).or_else(|| read_dib_bounded(&fallback))
    } else {
        None
    };

    match dib {
        Some(bytes) => Ok(bytes),
        None => {
            {
                let mut pins = PINNED_IDS.lock().unwrap_or_else(|e| e.into_inner());
                let mut imgs = CLIP_IMAGES.lock().unwrap_or_else(|e| e.into_inner());
                pins.retain(|x| *x != id);
                imgs.retain(|r| r.id != id);
            }
            save_clip_pins_file();
            Err("Không tìm thấy tệp ảnh gốc trên đĩa".into())
        }
    }
}

pub(crate) fn export_clip_image_dib(id_str: &str) -> Result<Vec<u8>, String> {
    let id = parse_clip_id(id_str)?;
    load_clip_dib_for_copy(id)
}

pub(crate) fn dib_from_topdown_bgra(w: u32, h: u32, bgra: &[u8]) -> Vec<u8> {
    let stride = w as usize * 4;
    let mut d = Vec::with_capacity(40 + stride * h as usize);
    d.extend_from_slice(&40u32.to_le_bytes());
    d.extend_from_slice(&(w as i32).to_le_bytes());
    d.extend_from_slice(&(h as i32).to_le_bytes());
    d.extend_from_slice(&1u16.to_le_bytes());
    d.extend_from_slice(&32u16.to_le_bytes());
    d.extend_from_slice(&0u32.to_le_bytes());
    d.extend_from_slice(&((stride * h as usize) as u32).to_le_bytes());
    d.extend_from_slice(&[0u8; 16]);
    for row in bgra.chunks_exact(stride).rev() {
        d.extend_from_slice(row);
    }
    d
}

pub(crate) fn bmp_bytes_from_dib(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }
    let u32_at = |at: usize| u32::from_le_bytes(dib[at..at + 4].try_into().unwrap_or_default());
    let header = u32_at(0) as usize;
    let bits = u16::from_le_bytes([dib[14], dib[15]]) as u32;
    let compression = u32_at(16);
    let used = u32_at(32);
    let palette = if used > 0 {
        used as usize * 4
    } else if bits <= 8 {
        (1usize << bits) * 4
    } else {
        0
    };
    let masks = if compression == 3 && header == 40 { 12 } else { 0 };
    let offset = 14usize + header + palette + masks;
    let total = 14usize + dib.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&(offset as u32).to_le_bytes());
    out.extend_from_slice(dib);
    Some(out)
}

pub(crate) fn write_dib_to_clipboard(dib: &[u8]) -> Result<(), String> {
    unsafe {
        let mut out: Result<(), String> = Err("Clipboard đang bận".into());
        for _ in 0..6 {
            if OpenClipboard(None).is_ok() {
                let ok = (|| {
                    let _ = EmptyClipboard();
                    let h = GlobalAlloc(GMEM_MOVEABLE, dib.len()).ok()?;
                    struct GlobalMemGuard(Option<HGLOBAL>);
                    impl Drop for GlobalMemGuard {
                        fn drop(&mut self) {
                            if let Some(handle) = self.0.take() {
                                unsafe {
                                    let _ = GlobalFree(Some(handle));
                                }
                            }
                        }
                    }
                    let mut guard = GlobalMemGuard(Some(h));
                    let p = GlobalLock(h) as *mut u8;
                    if p.is_null() {
                        return None;
                    }
                    std::ptr::copy_nonoverlapping(dib.as_ptr(), p, dib.len());
                    let _ = GlobalUnlock(h);
                    SetClipboardData(CF_DIB_ID, Some(windows::Win32::Foundation::HANDLE(h.0))).ok()?;
                    guard.0 = None;
                    Some(())
                })()
                .is_some();
                let _ = CloseClipboard();
                out = if ok {
                    Ok(())
                } else {
                    Err("Không thể ghi ảnh vào Clipboard".into())
                };
                break;
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        out
    }
}

pub fn copy_clipboard_image(id_str: &str) -> Result<(), String> {
    let dib = export_clip_image_dib(id_str)?;
    let res = write_dib_to_clipboard(&dib);
    drop(dib);
    res
}

pub fn toggle_clipboard_image_pin(id_str: &str) -> Result<bool, String> {
    let id = parse_clip_id(id_str)?;
    let dir = CLIP_DIR.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let now_pinned = {
        let mut pins = PINNED_IDS.lock().unwrap_or_else(|e| e.into_inner());
        if pins.contains(&id) {
            if let Some(ref d) = dir {
                let src = clip_pinned_path(d, id);
                let dst = clip_cache_path(d, id);
                if src.is_file() {
                    let _ = std::fs::create_dir_all(d.join("clip_cache"));
                    if std::fs::rename(&src, &dst).is_err() {
                        let _ = std::fs::remove_file(&src);
                    }
                }
            }
            pins.retain(|x| *x != id);
            false
        } else {
            if !CLIPBOARD_KEEP_ENABLED.load(Ordering::Relaxed) {
                return Err("Đã tắt lưu ảnh Clipboard trên đĩa".into());
            }
            if let Some(ref d) = dir {
                let cache_src = clip_cache_path(d, id);
                let clip_dir = d.join("clip");
                let clip_dst = clip_pinned_path(d, id);
                std::fs::create_dir_all(&clip_dir).map_err(|e| e.to_string())?;
                if clip_dst.is_dir() {
                    return Err("Không thể ghi ảnh ghim vào đích bị chặn".into());
                }
                if cache_src.is_file() {
                    std::fs::rename(&cache_src, &clip_dst).map_err(|e| e.to_string())?;
                } else if !clip_dst.is_file() {
                    return Err("Không tìm thấy tệp ảnh gốc để ghim".into());
                }
            } else {
                let imgs = CLIP_IMAGES.lock().unwrap_or_else(|e| e.into_inner());
                if !imgs.iter().any(|r| r.id == id) {
                    return Err("Không tìm thấy ảnh để ghim".into());
                }
            }
            pins.insert(0, id);
            pins.truncate(MAX_PINNED_IMAGES);
            true
        }
    };

    {
        let pins = PINNED_IDS.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut imgs = CLIP_IMAGES.lock().unwrap_or_else(|e| e.into_inner());
        for rec in imgs.iter_mut() {
            if rec.id == id {
                rec.pinned = now_pinned;
            } else {
                rec.pinned = pins.contains(&rec.id);
            }
        }
    }
    save_clip_pins_file();
    Ok(now_pinned)
}

pub fn delete_clipboard_image(id_str: &str) {
    let Ok(id) = parse_clip_id(id_str) else { return };
    {
        let mut pins = PINNED_IDS.lock().unwrap_or_else(|e| e.into_inner());
        let mut imgs = CLIP_IMAGES.lock().unwrap_or_else(|e| e.into_inner());
        pins.retain(|x| *x != id);
        imgs.retain(|r| r.id != id);
    }
    if let Some(d) = CLIP_DIR.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        remove_dib_files(&d, id);
    }
    save_clip_pins_file();
}

pub fn clear_clipboard_images(include_pinned: bool) -> usize {
    let dir = CLIP_DIR.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let (removed_ids, removed_count) = {
        let mut pins = PINNED_IDS.lock().unwrap_or_else(|e| e.into_inner());
        let mut imgs = CLIP_IMAGES.lock().unwrap_or_else(|e| e.into_inner());
        if include_pinned {
            let mut ids: Vec<u64> = imgs.iter().map(|r| r.id).collect();
            for &pid in pins.iter() {
                if !ids.contains(&pid) {
                    ids.push(pid);
                }
            }
            let count = ids.len();
            pins.clear();
            imgs.clear();
            (ids, count)
        } else {
            let mut removed = Vec::new();
            imgs.retain(|rec| {
                let keep = rec.pinned || pins.contains(&rec.id);
                if !keep {
                    removed.push(rec.id);
                }
                keep
            });
            let count = removed.len();
            (removed, count)
        }
    };

    let mut disk_removed = 0usize;
    if let Some(ref d) = dir {
        for id in &removed_ids {
            if include_pinned {
                remove_dib_files(d, *id);
            } else {
                let _ = std::fs::remove_file(clip_cache_path(d, *id));
                let _ = std::fs::remove_file(clip_cache_path(d, *id).with_extension("dib.tmp"));
            }
        }
        let sweep_dir = |sub: &str| -> usize {
            let mut n = 0usize;
            if let Ok(entries) = std::fs::read_dir(d.join(sub)) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file() && std::fs::remove_file(&p).is_ok() {
                        n += 1;
                    }
                }
            }
            n
        };
        disk_removed += sweep_dir("clip_cache");
        if include_pinned {
            disk_removed += sweep_dir("clip");
            let _ = std::fs::remove_file(d.join("clip_pins.txt"));
            let _ = std::fs::remove_file(d.join("clip_pins.txt.tmp"));
        }
    }
    if include_pinned {
        // clip_pins.txt was already removed above
    } else {
        save_clip_pins_file();
    }
    removed_count.max(disk_removed)
}

// ============================================================
// 6. LAUNCH & SHELL PROPERTIES
// ============================================================
fn has_blocked_script_extension(path_lower: &str) -> bool {
    const BLOCKED_SCRIPT_EXTS: &[&str] = &[
        ".bat", ".cmd", ".ps1", ".psm1", ".psd1", ".vbs", ".vbe", ".js", ".jse", ".wsf", ".wsh",
        ".hta", ".scr", ".pif", ".com", ".reg", ".msc", ".inf", ".cpl", ".msi", ".msp",
    ];
    BLOCKED_SCRIPT_EXTS.iter().any(|ext| path_lower.ends_with(ext))
}

fn validate_url_shortcut_file(canon: &Path) -> Result<(), String> {
    let Some(snippets_dir) = crate::app_file_path("shelf.txt")
        .parent()
        .map(|d| d.join("snippets"))
    else {
        return Err("Không cho phép mở tệp .url ngoài khay snippet của Nimovay".into());
    };
    let Ok(canon_snippets) = std::fs::canonicalize(&snippets_dir) else {
        return Err("Không cho phép mở tệp .url ngoài khay snippet của Nimovay".into());
    };
    if !canon.starts_with(&canon_snippets) {
        return Err("Chỉ cho phép mở tệp .url do Nimovay tạo trong thư mục snippets".into());
    }
    let meta = std::fs::metadata(canon).map_err(|e| e.to_string())?;
    if meta.len() > 16 * 1024 {
        return Err("Tệp .url vượt quá kích thước cho phép".into());
    }
    let raw = std::fs::read_to_string(canon)
        .map_err(|_| "Tệp .url không hợp lệ".to_string())?;
    let mut url_count = 0usize;
    for line in raw.lines() {
        let t = line.trim();
        let tl = t.to_ascii_lowercase();
        if let Some(val) = t.strip_prefix("URL=").or_else(|| t.strip_prefix("url=")) {
            crate::sanitize_shelf_url(val)?;
            url_count += 1;
        } else if tl.starts_with("iconfile=")
            || tl.starts_with("workingdirectory=")
            || tl.starts_with("showcommand=")
        {
            return Err("Tệp .url chứa thuộc tính thực thi không được phép".into());
        }
    }
    if url_count != 1 {
        return Err("Tệp .url không chứa liên kết hợp lệ".into());
    }
    Ok(())
}

pub(crate) fn validate_shell_target(path: &str) -> Result<String, String> {
    let raw_head = path.split('?').next().unwrap_or(path);
    let clean = raw_head.trim();
    if clean.is_empty() {
        return Err("Đường dẫn trống".into());
    }
    if clean.len() > 2048 || clean.chars().any(|c| c.is_control()) {
        return Err("Đường dẫn chứa ký tự không hợp lệ".into());
    }
    if is_unc_or_device_path(clean) || clean.starts_with('-') || clean.starts_with('/') {
        return Err("Không cho phép đường dẫn mạng UNC hoặc đường dẫn thiết bị".into());
    }

    let lower = clean.to_ascii_lowercase();
    const SAFE_SHELL_FOLDERS: &[&str] = &[
        "shell:Downloads",
        "shell:MyComputerFolder",
        "shell:Desktop",
        "shell:Personal",
        "shell:My Pictures",
        "shell:My Music",
        "shell:RecycleBinFolder",
    ];
    if SAFE_SHELL_FOLDERS.iter().any(|s| s.eq_ignore_ascii_case(clean)) {
        return Ok(clean.to_string());
    }
    if lower.starts_with("shell:appsfolder\\") {
        let app_id = &clean["shell:appsfolder\\".len()..];
        if app_id.is_empty()
            || app_id.contains("..")
            || app_id.contains(['/', '\\', '"', '\'', '&', '|', ';', '<', '>'])
        {
            return Err("Mã ứng dụng AppsFolder không hợp lệ".into());
        }
        return Ok(clean.to_string());
    }
    if lower.starts_with("ms-settings:") {
        if crate::island_system::is_allowed_ms_settings_uri(clean) {
            return Ok(clean.to_string());
        }
        return Err("Trang cài đặt hệ thống không nằm trong danh sách cho phép".into());
    }
    if lower.starts_with("shell:") {
        return Err("Thư mục Shell không nằm trong danh sách cho phép".into());
    }

    // Reject arbitrary URI schemes (keep C:\... drive letters valid)
    if let Some(colon_idx) = clean.find(':') {
        let is_drive_letter = colon_idx == 1
            && clean.as_bytes()[0].is_ascii_alphabetic()
            && clean
                .get(2..3)
                .is_some_and(|ch| ch == "\\" || ch == "/");
        if !is_drive_letter {
            return Err("Không cho phép giao thức URI ngoài danh sách tin cậy".into());
        }
    }

    let p = Path::new(clean);
    let canon = std::fs::canonicalize(p)
        .map_err(|_| "Không tìm thấy tệp hoặc thư mục hợp lệ trên ổ đĩa cục bộ".to_string())?;
    let canon_str = canon.to_string_lossy().to_string();
    let canon_clean = canon_str.strip_prefix(r"\\?\").unwrap_or(&canon_str).to_string();
    if is_unc_or_device_path(&canon_clean) {
        return Err("Không cho phép đường dẫn UNC".into());
    }

    if canon.is_file() {
        let c_lower = canon_clean.to_ascii_lowercase();
        if has_blocked_script_extension(&c_lower) || crate::is_blocked_lolbin_exe(&canon) {
            return Err("Không cho phép thực thi tệp kịch bản hoặc công cụ hệ thống nguy hiểm".into());
        }
        if c_lower.ends_with(".url") {
            validate_url_shortcut_file(&canon)?;
        }
        if c_lower.ends_with(".lnk") {
            let (target, args) = unsafe {
                let _com = ComInitGuard::enter_mta();
                resolve_shortcut_target_and_args(&canon_clean)
            }
            .ok_or_else(|| "Không thể xác minh mục tiêu của lối tắt .lnk".to_string())?;
            let t_trim = target.trim();
            let t_lower = t_trim.to_ascii_lowercase();
            if is_unc_or_device_path(t_trim)
                || has_blocked_script_extension(&t_lower)
                || crate::is_blocked_lolbin_exe(Path::new(t_trim))
                || has_suspicious_shortcut_args(&args)
            {
                return Err("Lối tắt trỏ tới mục tiêu hoặc tham số không được phép".into());
            }
        }
    }

    Ok(canon_clean)
}

pub fn launch_shell_target(path: &str) -> Result<(), String> {
    let clean = validate_shell_target(path)?;
    let _ = std::thread::Builder::new()
        .name("island-open".into())
        .spawn(move || unsafe {
            let com = CoInitializeEx(
                None,
                COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
            )
            .is_ok();
            let _ = ShellExecuteW(None, w!("open"), &HSTRING::from(clean.as_str()), None, None, SW_SHOWNORMAL);
            if com {
                CoUninitialize();
            }
        });
    Ok(())
}

pub fn open_item_properties(path: &str) -> Result<(), String> {
    let clean = path.split('?').next().unwrap_or(path).trim().to_string();
    if clean.is_empty()
        || clean.chars().any(|c| c.is_control())
        || is_unc_or_device_path(&clean)
    {
        return Err("Đường dẫn trống hoặc không hợp lệ".into());
    }
    let canon = std::fs::canonicalize(Path::new(&clean))
        .map_err(|_| "Chỉ hỗ trợ xem thuộc tính tệp/thư mục cục bộ".to_string())?;
    let canon_str = canon.to_string_lossy().to_string();
    let safe_path = canon_str.strip_prefix(r"\\?\").unwrap_or(&canon_str).to_string();
    if is_unc_or_device_path(&safe_path) {
        return Err("Không cho phép đường dẫn UNC".into());
    }
    let _ = std::thread::Builder::new()
        .name("island-props".into())
        .spawn(move || unsafe {
            let com = CoInitializeEx(
                None,
                COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
            )
            .is_ok();
            let file = HSTRING::from(safe_path.as_str());
            let mut info = SHELLEXECUTEINFOW {
                cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_INVOKEIDLIST,
                lpVerb: w!("properties"),
                lpFile: PCWSTR(file.as_ptr()),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            let _ = ShellExecuteExW(&mut info);
            if com {
                CoUninitialize();
            }
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    static CLIP_TEST_MUTEX: Mutex<()> = Mutex::new(());

    fn make_test_dib(w: u32, h: u32, seed: u8) -> Vec<u8> {
        let mut b = Vec::with_capacity(40 + (w * h * 4) as usize);
        b.extend_from_slice(&40u32.to_le_bytes());
        b.extend_from_slice(&(w as i32).to_le_bytes());
        b.extend_from_slice(&(-(h as i32)).to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&32u16.to_le_bytes());
        b.extend_from_slice(&[0u8; 24]);
        for y in 0..h {
            for x in 0..w {
                let v = seed.wrapping_add((x.wrapping_mul(17) ^ y.wrapping_mul(31)) as u8);
                b.push(v);
                b.push(v.wrapping_mul(3));
                b.push(v.wrapping_mul(7));
                b.push(255);
            }
        }
        b
    }

    fn make_test_bmp(w: u32, h: u32, seed: u8) -> Vec<u8> {
        let dib = make_test_dib(w, h, seed);
        let total = 14 + dib.len() as u32;
        let mut bmp = Vec::with_capacity(total as usize);
        bmp.extend_from_slice(b"BM");
        bmp.extend_from_slice(&total.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&(14u32 + 40u32).to_le_bytes());
        bmp.extend_from_slice(&dib);
        bmp
    }

    fn decode_base64_str(s: &str) -> Vec<u8> {
        let val = |c: u8| -> Option<u32> {
            match c {
                b'A'..=b'Z' => Some((c - b'A') as u32),
                b'a'..=b'z' => Some((c - b'a' + 26) as u32),
                b'0'..=b'9' => Some((c - b'0' + 52) as u32),
                b'+' => Some(62),
                b'/' => Some(63),
                _ => None,
            }
        };
        let bytes = s.as_bytes();
        let mut out = Vec::new();
        for chunk in bytes.chunks(4) {
            if chunk.len() < 4 {
                break;
            }
            let a = val(chunk[0]).unwrap();
            let b = val(chunk[1]).unwrap();
            let c = if chunk[2] == b'=' { 0 } else { val(chunk[2]).unwrap() };
            let d = if chunk[3] == b'=' { 0 } else { val(chunk[3]).unwrap() };
            let n = (a << 18) | (b << 12) | (c << 6) | d;
            out.push(((n >> 16) & 0xff) as u8);
            if chunk[2] != b'=' {
                out.push(((n >> 8) & 0xff) as u8);
            }
            if chunk[3] != b'=' {
                out.push((n & 0xff) as u8);
            }
        }
        out
    }

    fn reset_clip_globals() {
        *CLIP_DIR.lock().unwrap_or_else(|e| e.into_inner()) = None;
        PINNED_IDS.lock().unwrap_or_else(|e| e.into_inner()).clear();
        CLIP_IMAGES.lock().unwrap_or_else(|e| e.into_inner()).clear();
        CLIPBOARD_KEEP_ENABLED.store(true, Ordering::Relaxed);
    }

    #[test]
    fn fuzzy_and_math_eval() {
        assert!(fuzzy_score("chrome", "Google Chrome").is_some());
        assert_eq!(fuzzy_score("vsc", "Visual Studio Code"), Some(700));
        assert_eq!(eval_math("2+3*4"), Some(14.0));
        assert_eq!(eval_math("(2+3)*4"), Some(20.0));
        assert_eq!(eval_math("1,5x4"), Some(6.0));
        assert_eq!(eval_math("hello"), None);
        assert_eq!(format_number(2.5), "2.5");
        assert_eq!(format_number(14.0), "14");
    }

    #[test]
    fn dib_decode_and_thumb() {
        let mut b = Vec::new();
        b.extend_from_slice(&40u32.to_le_bytes());
        b.extend_from_slice(&2i32.to_le_bytes());
        b.extend_from_slice(&(-1i32).to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&32u16.to_le_bytes());
        b.extend_from_slice(&[0u8; 24]);
        b.extend_from_slice(&[10, 20, 30, 0, 40, 50, 60, 0]);
        let (w, h, px) = dib_to_bgra(&b).unwrap();
        assert_eq!((w, h), (2, 1));
        assert_eq!(px, vec![10, 20, 30, 255, 40, 50, 60, 255]);
        let (tw, th, out) = thumbnail_bgra(&px, 2, 1, 1);
        assert_eq!((tw, th), (1, 1));
        assert_eq!(out.len(), 4);
    }

    #[test]
    fn file_search_filtering() {
        let base = std::env::temp_dir().join(format!("island-fs-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("docs")).unwrap();
        std::fs::create_dir_all(base.join("node_modules")).unwrap();
        std::fs::write(base.join("docs/report_final.pdf"), b"pdf").unwrap();
        std::fs::write(base.join("docs/photo_final.png"), b"png").unwrap();
        std::fs::write(base.join("node_modules/report_final.js"), b"js").unwrap();
        let pdfs = search_in_roots(&[base.clone()], "final", "doc", Duration::from_secs(2), 10, 4);
        assert_eq!(pdfs.len(), 1);
        assert_eq!(pdfs[0].name, "report_final.pdf");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn clipboard_utf16_bounded_handles_missing_nul() {
        let no_nul: Vec<u16> = "Hello Island".encode_utf16().collect();
        assert_eq!(decode_utf16_bounded(&no_nul), "Hello Island");

        let with_nul: Vec<u16> = vec!['A' as u16, 'B' as u16, 0, 'C' as u16, 'D' as u16];
        assert_eq!(decode_utf16_bounded(&with_nul), "AB");

        assert_eq!(decode_utf16_bounded(&[]), "");
        assert_eq!(decode_utf16_bounded(&[0, 'X' as u16]), "");
    }

    #[test]
    fn disk_clip_store_insert_copy_pin_unpin_restart_and_delete() {
        let _g = CLIP_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let base = std::env::temp_dir().join(format!("island-clip-cycle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        init_clip_store(base.clone());

        let dib1 = make_test_dib(32, 24, 11);
        let dib2 = make_test_dib(20, 20, 77);
        let expected_dib1 = dib1.clone();
        let item1 = insert_clip_dib_bytes(dib1, CLIP_THUMB_CACHE_BUDGET_BYTES).unwrap();
        let item2 = insert_clip_dib_bytes(dib2, CLIP_THUMB_CACHE_BUDGET_BYTES).unwrap();
        let id1: u64 = item1.id.parse().unwrap();
        let id2: u64 = item2.id.parse().unwrap();

        // Raw DIB is stored in clip_cache/ and metadata in RAM holds dib_bytes without raw Vec<u8>
        assert!(clip_cache_path(&base, id1).is_file());
        assert!(clip_cache_path(&base, id2).is_file());
        assert!(!clip_pinned_path(&base, id1).exists());
        {
            let imgs = CLIP_IMAGES.lock().unwrap();
            let rec1 = imgs.iter().find(|r| r.id == id1).unwrap();
            assert_eq!(rec1.dib_bytes, expected_dib1.len());
            assert_eq!((rec1.w, rec1.h), (32, 24));
        }

        // Copy loads exact raw DIB from disk
        assert_eq!(load_clip_dib_for_copy(id1).unwrap(), expected_dib1);
        assert!(copy_clipboard_image(&item1.id).is_ok());

        // Pin moves clip_cache/<id>.dib -> clip/<id>.dib
        assert_eq!(toggle_clipboard_image_pin(&item1.id).unwrap(), true);
        assert!(clip_pinned_path(&base, id1).is_file());
        assert!(!clip_cache_path(&base, id1).exists());

        // Unpin moves clip/<id>.dib -> clip_cache/<id>.dib
        assert_eq!(toggle_clipboard_image_pin(&item1.id).unwrap(), false);
        assert!(clip_cache_path(&base, id1).is_file());
        assert!(!clip_pinned_path(&base, id1).exists());

        // Re-pin item1, leave item2 unpinned in clip_cache/, simulate restart via init_clip_store
        assert_eq!(toggle_clipboard_image_pin(&item1.id).unwrap(), true);
        init_clip_store(base.clone());
        assert!(!clip_cache_path(&base, id2).exists(), "unpinned cache must be swept on init");
        assert!(clip_pinned_path(&base, id1).is_file(), "pinned original must survive restart");
        let after_restart = list_clipboard_images();
        assert_eq!(after_restart.len(), 1);
        assert_eq!(after_restart[0].id, item1.id);
        assert!(after_restart[0].pinned);
        assert!(!after_restart[0].thumb_b64.is_empty());

        // Delete removes files and pins entry
        delete_clipboard_image(&item1.id);
        assert!(!clip_pinned_path(&base, id1).exists());
        assert!(!clip_cache_path(&base, id1).exists());
        assert!(list_clipboard_images().is_empty());
        let pins_txt = std::fs::read_to_string(base.join("clip_pins.txt")).unwrap_or_default();
        assert!(!pins_txt.contains(&item1.id));

        reset_clip_globals();
        let _ = std::fs::remove_dir_all(&base);
    }

    fn make_compressible_dib(w: u32, h: u32, seed: u8) -> Vec<u8> {
        let mut b = Vec::with_capacity(40 + (w * h * 4) as usize);
        b.extend_from_slice(&40u32.to_le_bytes());
        b.extend_from_slice(&(w as i32).to_le_bytes());
        b.extend_from_slice(&(-(h as i32)).to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&32u16.to_le_bytes());
        b.extend_from_slice(&[0u8; 24]);
        for y in 0..h {
            let row_v = seed.wrapping_add(((y * 7) ^ (y >> 1)) as u8);
            for x in 0..w {
                let v = row_v.wrapping_add(((x / 4) * 19) as u8);
                b.push(v);
                b.push(v.wrapping_mul(3));
                b.push(v.wrapping_mul(5));
                b.push(255);
            }
        }
        b
    }

    #[test]
    fn clip_thumb_ram_budget_evicts_oldest_and_restores_on_list() {
        let _g = CLIP_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let base = std::env::temp_dir().join(format!("island-clip-budget-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        init_clip_store(base.clone());

        let mut ids = Vec::new();
        for seed in [10u8, 50, 90, 130] {
            let dib = make_compressible_dib(32, 32, seed);
            let item = insert_clip_dib_bytes(dib, 1500).unwrap();
            assert!(item.thumb_b64.len() < 1500, "test thumb {} should fit budget alone", item.thumb_b64.len());
            ids.push(item.id.parse::<u64>().unwrap());
        }

        {
            let imgs = CLIP_IMAGES.lock().unwrap();
            let total_thumb_ram: usize = imgs.iter().map(|r| r.thumb_bytes).sum();
            assert!(total_thumb_ram <= 1500, "thumb RAM {} exceeded 1500", total_thumb_ram);
            // Oldest unpinned thumbnails should have been evicted while metadata & disk .dib remain
            let oldest = imgs.iter().find(|r| r.id == ids[0]).unwrap();
            assert!(oldest.thumb_b64.is_none());
            assert_eq!(oldest.thumb_bytes, 0);
            assert!(oldest.dib_bytes > 0);
            assert!(clip_cache_path(&base, ids[0]).is_file());

            let newest = imgs.iter().find(|r| r.id == ids[3]).unwrap();
            assert!(newest.thumb_b64.is_some());
        }

        // Unpinned records are evicted before pinned records when enforcing budget
        {
            let mut synthetic = vec![
                ClipImageRecord {
                    id: 1,
                    w: 10,
                    h: 10,
                    pinned: true,
                    at: 10,
                    dib_bytes: 400,
                    thumb_b64: Some("p".repeat(800)),
                    thumb_bytes: 800,
                },
                ClipImageRecord {
                    id: 2,
                    w: 10,
                    h: 10,
                    pinned: false,
                    at: 20,
                    dib_bytes: 400,
                    thumb_b64: Some("u".repeat(800)),
                    thumb_bytes: 800,
                },
            ];
            enforce_thumb_ram_budget(&mut synthetic, 900);
            assert!(synthetic[0].thumb_b64.is_some(), "pinned thumb should be preserved over unpinned");
            assert!(synthetic[1].thumb_b64.is_none(), "unpinned thumb should be evicted first");
        }

        // list_clipboard_images lazily restores evicted thumbnails from disk
        let listed = list_clipboard_images();
        assert_eq!(listed.len(), 4);
        assert!(listed.iter().all(|it| it.thumb_b64.starts_with("data:image/png;base64,")));

        reset_clip_globals();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn missing_dib_on_copy_and_init_cleans_stale_entries() {
        let _g = CLIP_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let base = std::env::temp_dir().join(format!("island-clip-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        init_clip_store(base.clone());

        let item = insert_clip_dib_bytes(make_test_dib(16, 16, 42), CLIP_THUMB_CACHE_BUDGET_BYTES).unwrap();
        let id: u64 = item.id.parse().unwrap();
        std::fs::remove_file(clip_cache_path(&base, id)).unwrap();

        let err = copy_clipboard_image(&item.id).unwrap_err();
        assert!(err.contains("Không tìm thấy"));
        assert!(list_clipboard_images().is_empty());

        // Path traversal / non-numeric ID is rejected
        assert!(copy_clipboard_image("../123").is_err());

        // init_clip_store skips missing pinned .dib and cleans clip_pins.txt
        let valid_item = insert_clip_dib_bytes(make_test_dib(16, 16, 99), CLIP_THUMB_CACHE_BUDGET_BYTES).unwrap();
        assert_eq!(toggle_clipboard_image_pin(&valid_item.id).unwrap(), true);
        let pins_file = base.join("clip_pins.txt");
        let existing_pins = std::fs::read_to_string(&pins_file).unwrap();
        std::fs::write(&pins_file, format!("{existing_pins}I\t999999999\t16\t16\n")).unwrap();

        init_clip_store(base.clone());
        let items = list_clipboard_images();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, valid_item.id);
        let cleaned_pins = std::fs::read_to_string(&pins_file).unwrap();
        assert!(!cleaned_pins.contains("999999999"));

        reset_clip_globals();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn pin_disk_write_failure_leaves_pin_state_intact() {
        let _g = CLIP_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let base = std::env::temp_dir().join(format!("island-clip-pinfail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        init_clip_store(base.clone());

        let item = insert_clip_dib_bytes(make_test_dib(24, 24, 55), CLIP_THUMB_CACHE_BUDGET_BYTES).unwrap();
        let id: u64 = item.id.parse().unwrap();
        let blocker = clip_pinned_path(&base, id);
        std::fs::create_dir_all(&blocker).unwrap();
        std::fs::write(blocker.join("lock.txt"), b"x").unwrap();

        let res = toggle_clipboard_image_pin(&item.id);
        assert!(res.is_err());
        assert!(!PINNED_IDS.lock().unwrap().contains(&id));
        assert!(clip_cache_path(&base, id).is_file());
        let listed = list_clipboard_images();
        assert_eq!(listed.len(), 1);
        assert!(!listed[0].pinned);

        reset_clip_globals();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn wic_resize_downscales_320x240_to_max_160() {
        let bmp = make_test_bmp(320, 240, 21);
        let url = resize_encoded_image_to_png_data_url(&bmp, 160).expect("WIC should decode and resize BMP");
        let b64 = url.strip_prefix("data:image/png;base64,").expect("PNG data URL expected");
        let png = decode_base64_str(b64);
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(&png[12..16], b"IHDR");
        let w = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let h = u32::from_be_bytes(png[20..24].try_into().unwrap());
        assert!(w <= 160 && h <= 160);
        assert_eq!((w, h), (160, 120));
    }

    #[test]
    fn icon_lru_cache_evicts_least_recently_used_by_bytes_and_entries() {
        let mut cache = IconLruCache::new(260, 4);
        cache.insert("a".into(), "x".repeat(120));
        cache.insert("b".into(), "y".repeat(120));
        assert_eq!(cache.total_bytes, 240);

        // Touch "a" so "b" becomes LRU
        assert!(cache.get("a").is_some());
        cache.insert("c".into(), "z".repeat(120));
        assert!(cache.total_bytes <= 260);
        assert!(cache.get("a").is_some());
        assert!(cache.get("b").is_none(), "LRU entry 'b' must be evicted");
        assert!(cache.get("c").is_some());

        // Entry count cap also evicts LRU
        let mut count_cache = IconLruCache::new(10_000, 2);
        count_cache.insert("k1".into(), "1".into());
        count_cache.insert("k2".into(), "2".into());
        assert!(count_cache.get("k1").is_some());
        count_cache.insert("k3".into(), "3".into());
        assert_eq!(count_cache.map.len(), 2);
        assert!(count_cache.get("k1").is_some());
        assert!(count_cache.get("k2").is_none());
        assert!(count_cache.get("k3").is_some());
    }

    #[test]
    fn clear_clipboard_images_and_keep_toggle_respect_pinned_and_disk_state() {
        let _g = CLIP_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
        let base = std::env::temp_dir().join(format!("island-clip-clear-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        reset_clip_globals();
        init_clip_store(base.clone());

        let item1 = insert_clip_dib_bytes(make_test_dib(12, 12, 11), CLIP_THUMB_CACHE_BUDGET_BYTES).unwrap();
        let item2 = insert_clip_dib_bytes(make_test_dib(12, 12, 77), CLIP_THUMB_CACHE_BUDGET_BYTES).unwrap();
        let id1 = parse_clip_id(&item1.id).unwrap();
        let id2 = parse_clip_id(&item2.id).unwrap();
        assert_eq!(toggle_clipboard_image_pin(&item1.id).unwrap(), true);
        assert!(clip_pinned_path(&base, id1).is_file());
        assert!(clip_cache_path(&base, id2).is_file());

        // Clear unpinned only: keeps pinned item1 on disk and in memory
        clear_clipboard_images(false);
        assert!(clip_pinned_path(&base, id1).is_file());
        assert!(!clip_cache_path(&base, id2).exists());
        assert_eq!(list_clipboard_images().len(), 1);

        // Disabling keep prevents writing new .dib files without wiping existing pinned files
        set_clipboard_keep_enabled(false);
        assert!(insert_clip_dib_bytes(make_test_dib(12, 12, 99), CLIP_THUMB_CACHE_BUDGET_BYTES).is_none());
        assert!(clip_pinned_path(&base, id1).is_file());

        // Clear including pinned wipes clip/, clip_cache/, and clip_pins.txt
        clear_clipboard_images(true);
        assert!(!clip_pinned_path(&base, id1).exists());
        assert!(!base.join("clip_pins.txt").exists());
        assert!(list_clipboard_images().is_empty());

        reset_clip_globals();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn shell_target_validator_blocks_unc_uris_scripts_and_lolbins() {
        assert!(validate_shell_target(r"\\evil-server\share\payload.exe").is_err());
        assert!(validate_shell_target(r"\\?\UNC\evil\share\x").is_err());
        assert!(validate_shell_target("search-ms:displayname=Foo").is_err());
        assert!(validate_shell_target("file:///C:/Windows/System32/cmd.exe").is_err());
        assert!(validate_shell_target("ms-settings:windowsupdate").is_err());
        assert!(validate_shell_target("https://evil.example.com").is_err());
        assert!(validate_shell_target("cmd.exe").is_err());
        assert!(validate_shell_target(r"C:\Windows\System32\cmd.exe").is_err());
        assert!(validate_shell_target(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe").is_err());
        assert!(validate_shell_target("shell:Downloads").is_ok());
        assert!(validate_shell_target("shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App").is_ok());
        assert!(validate_shell_target("ms-settings:display").is_ok());
    }

    #[test]
    fn icon_cache_ignores_oversized_keys_and_skip_dir_is_case_insensitive() {
        let mut cache = IconLruCache::new(1024, 8);
        cache.insert("k".repeat(5000), "".into());
        assert!(cache.map.is_empty());
        assert!(skip_dir_name("$Recycle.Bin"));
        assert!(skip_dir_name("APPDATA"));
    }

    #[test]
    fn shell_target_validator_blocks_url_files_and_unresolvable_lnk_and_bad_args() {
        let tmp_dir = std::env::temp_dir().join(format!("nimovay_lnk_url_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let bogus_lnk = tmp_dir.join("broken.lnk");
        std::fs::write(&bogus_lnk, b"not-a-valid-lnk").unwrap();
        assert!(validate_shell_target(&bogus_lnk.to_string_lossy()).is_err());

        let outside_url = tmp_dir.join("evil.url");
        std::fs::write(&outside_url, "[InternetShortcut]\r\nURL=https://example.com\r\n").unwrap();
        assert!(validate_shell_target(&outside_url.to_string_lossy()).is_err());

        assert!(has_suspicious_shortcut_args("-NoProfile -EncodedCommand ZQBjAGgAbwA="));
        assert!(has_suspicious_shortcut_args("https://evil.test/payload.ps1"));
        assert!(has_suspicious_shortcut_args(r"\\evil\share\run.dll"));
        assert!(!has_suspicious_shortcut_args("--profile-directory=Default"));

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
