//! Bộ công cụ Desktop tích hợp (tham chiếu thiết kế PixelPerch, MIT):
//! 1. Chuyển đổi tệp offline (Ảnh WIC, Âm thanh/Video WinRT MediaTranscoder, PDF Windows.Data.Pdf & ghi PDF 1.4).
//! 2. Kéo thả OLE DoDragDrop (tệp CF_HDROP Copy/Move, văn bản CF_UNICODETEXT, ảnh Clipboard CF_HDROP+CF_DIB).
//! 3. Chụp ảnh màn hình chọn vùng / cửa sổ / toàn màn hình với cửa sổ Win32 GDI topmost.

use std::ffi::c_void;
use std::fs::OpenOptions;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, Once};
use std::time::Duration;

use base64::Engine as _;
use serde::Serialize;
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows_future::{
    AsyncActionProgressHandler, AsyncActionWithProgressCompletedHandler, AsyncStatus,
};
use windows::Media::MediaProperties::{
    AudioEncodingQuality, MediaEncodingProfile, VideoEncodingQuality,
};
use windows::Media::Transcoding::{MediaTranscoder, TranscodeFailureReason};
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
use windows::Win32::Foundation::{
    COLORREF, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS,
    ERROR_WRONG_PASSWORD, GENERIC_READ, HGLOBAL, HWND, LPARAM, LRESULT, POINT, RECT, S_OK, WPARAM,
};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap,
    CreateCompatibleDC, CreateFontW, CreatePen, CreateSolidBrush, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, DrawTextW, FONT_CHARSET, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION,
    FONT_QUALITY, FillRect, FrameRect, GetDC, GetDIBits, GetStockObject, HBRUSH, HGDIOBJ,
    InvalidateRect, NULL_BRUSH, PS_SOLID, ReleaseDC, SRCCOPY, SelectObject, SetBkMode,
    SetTextColor, StretchDIBits, TRANSPARENT, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, CLSID_WICJpegEncoder, CLSID_WICPngEncoder, GUID_ContainerFormatBmp,
    GUID_ContainerFormatJpeg, GUID_ContainerFormatPng, GUID_ContainerFormatTiff,
    GUID_WICPixelFormat24bppBGR, GUID_WICPixelFormat32bppBGRA, GUID_WICPixelFormat32bppPBGRA,
    IWICBitmapFrameDecode, IWICBitmapSource, IWICImagingFactory, WICBitmapCacheOnLoad,
    WICBitmapDitherTypeNone, WICBitmapEncoderNoCache, WICBitmapInterpolationModeFant,
    WICBitmapPaletteTypeMedianCut, WICBitmapTransformFlipHorizontal,
    WICBitmapTransformFlipVertical, WICBitmapTransformOptions, WICBitmapTransformRotate0,
    WICBitmapTransformRotate90, WICBitmapTransformRotate180, WICBitmapTransformRotate270,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW};
use windows::Win32::System::Com::StructuredStorage::{
    CreateStreamOnHGlobal, PROPBAG2, PROPVARIANT, PropVariantToUInt16,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    DVASPECT_CONTENT, FORMATETC, IDataObject, IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET,
    STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{
    CF_DIB, CF_HDROP, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_MOVE, DoDragDrop,
    IDropSource, IDropSource_Impl, OleInitialize, OleUninitialize,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_RETURN};
use windows::Win32::UI::Shell::{CFSTR_PREFERREDDROPEFFECT, SHCreateDataObject};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, GWL_EXSTYLE,
    GetClassNameW, GetClientRect, GetCursorPos, GetForegroundWindow, GetMessageW,
    GetSystemMetrics, GetWindowLongPtrW, HWND_TOPMOST, IDC_CROSS, IsIconic, IsWindowVisible,
    LoadCursorW, MSG, PostQuitMessage, RegisterClassExW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPos,
    TranslateMessage, WA_INACTIVE, WM_ACTIVATE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WNDCLASSEXW,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{BOOL, GUID, HSTRING, HRESULT, Interface, PCWSTR, PWSTR, Result, implement, w};

// ============================================================
// PHẦN A: CHUYỂN ĐỔI TỆP OFFLINE (WIC + WINRT TRANSCODING + PDF)
// ============================================================

pub const PICTURE_EXTS: [&str; 14] = [
    "png", "jpg", "jpeg", "jfif", "bmp", "gif", "ico", "tif", "tiff", "webp", "heic", "heif",
    "avif", "jxr",
];
pub const SOUND_EXTS: [&str; 9] = ["mp3", "m4a", "wav", "flac", "wma", "aac", "ogg", "opus", "amr"];
pub const VIDEO_EXTS: [&str; 10] = [
    "mp4", "mov", "mkv", "avi", "wmv", "webm", "m4v", "3gp", "mts", "mpg",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileKind {
    Picture,
    Sound,
    Video,
    Pdf,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConvertTarget {
    Half,
    Jpg,
    Png,
    Pdf,
    Tiff,
    Bmp,
    Mp3,
    M4a,
    Wav,
    Flac,
    Mp4,
    Mp4Small,
}

impl ConvertTarget {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "half" => Some(Self::Half),
            "jpg" | "jpeg" => Some(Self::Jpg),
            "png" => Some(Self::Png),
            "pdf" => Some(Self::Pdf),
            "tiff" | "tif" => Some(Self::Tiff),
            "bmp" => Some(Self::Bmp),
            "mp3" => Some(Self::Mp3),
            "m4a" => Some(Self::M4a),
            "wav" => Some(Self::Wav),
            "flac" => Some(Self::Flac),
            "mp4" => Some(Self::Mp4),
            "mp4_720p" | "mp4small" | "720p" => Some(Self::Mp4Small),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Half => "half",
            Self::Jpg => "jpg",
            Self::Png => "png",
            Self::Pdf => "pdf",
            Self::Tiff => "tiff",
            Self::Bmp => "bmp",
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Mp4 => "mp4",
            Self::Mp4Small => "mp4_720p",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Half => "50%",
            Self::Jpg => "JPG",
            Self::Png => "PNG",
            Self::Pdf => "PDF",
            Self::Tiff => "TIFF",
            Self::Bmp => "BMP",
            Self::Mp3 => "MP3",
            Self::M4a => "M4A",
            Self::Wav => "WAV",
            Self::Flac => "FLAC",
            Self::Mp4 => "MP4",
            Self::Mp4Small => "MP4 720p",
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Self::Half => "png",
            Self::Jpg => "jpg",
            Self::Png => "png",
            Self::Pdf => "pdf",
            Self::Tiff => "tiff",
            Self::Bmp => "bmp",
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Mp4 | Self::Mp4Small => "mp4",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ConvertTargetOption {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConvertPlan {
    pub kind: String,
    pub matched_count: usize,
    pub targets: Vec<ConvertTargetOption>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CreatedShelfFile {
    pub name: String,
    pub path: String,
    pub size: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConvertOutcomeDto {
    pub made: Vec<CreatedShelfFile>,
    pub failed: Vec<String>,
    pub why: String,
    pub stopped: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConvertProgressPayload {
    pub active: bool,
    pub target: String,
    pub percent: u32,
    pub done: usize,
    pub total: usize,
}

fn ext_lower(path: &str) -> String {
    Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn kind_of_path(path: &str) -> Option<FileKind> {
    let e = ext_lower(path);
    let e = e.as_str();
    if PICTURE_EXTS.contains(&e) {
        Some(FileKind::Picture)
    } else if SOUND_EXTS.contains(&e) {
        Some(FileKind::Sound)
    } else if VIDEO_EXTS.contains(&e) {
        Some(FileKind::Video)
    } else if e == "pdf" {
        Some(FileKind::Pdf)
    } else {
        None
    }
}

pub fn group_convertible_files(paths: &[String]) -> Option<(FileKind, Vec<String>)> {
    let first_kind = paths.iter().find_map(|p| kind_of_path(p))?;
    let matched: Vec<String> = paths
        .iter()
        .filter(|p| kind_of_path(p) == Some(first_kind) && Path::new(p).is_file())
        .cloned()
        .collect();
    (!matched.is_empty()).then_some((first_kind, matched))
}

pub fn offered_targets(kind: FileKind, files: &[String]) -> Vec<ConvertTarget> {
    let all: &[ConvertTarget] = match kind {
        FileKind::Picture => &[
            ConvertTarget::Half,
            ConvertTarget::Jpg,
            ConvertTarget::Png,
            ConvertTarget::Pdf,
            ConvertTarget::Tiff,
            ConvertTarget::Bmp,
        ],
        FileKind::Sound => &[
            ConvertTarget::Mp3,
            ConvertTarget::M4a,
            ConvertTarget::Wav,
            ConvertTarget::Flac,
        ],
        FileKind::Video => &[
            ConvertTarget::Mp4,
            ConvertTarget::Mp4Small,
            ConvertTarget::Mp3,
            ConvertTarget::Wav,
        ],
        FileKind::Pdf => &[ConvertTarget::Png, ConvertTarget::Jpg],
    };
    let same = |t: ConvertTarget, file: &str| match ext_lower(file).as_str() {
        "jpeg" | "jfif" => t == ConvertTarget::Jpg,
        "tif" => t == ConvertTarget::Tiff,
        _ if matches!(t, ConvertTarget::Half | ConvertTarget::Mp4Small) => false,
        e => e == t.ext(),
    };
    all.iter()
        .copied()
        .filter(|t| !files.iter().all(|f| same(*t, f)))
        .collect()
}

pub fn inspect_convertible_files(paths: &[String]) -> ConvertPlan {
    let Some((kind, matched)) = group_convertible_files(paths) else {
        return ConvertPlan {
            kind: String::new(),
            matched_count: 0,
            targets: Vec::new(),
        };
    };
    let kind_str = match kind {
        FileKind::Picture => "picture",
        FileKind::Sound => "sound",
        FileKind::Video => "video",
        FileKind::Pdf => "pdf",
    };
    let targets = offered_targets(kind, &matched)
        .into_iter()
        .map(|t| ConvertTargetOption {
            id: t.id().to_string(),
            label: t.label().to_string(),
        })
        .collect();
    ConvertPlan {
        kind: kind_str.to_string(),
        matched_count: matched.len(),
        targets,
    }
}

pub fn free_file_name(
    dir: &Path,
    stem: &str,
    ext: &str,
    taken: impl Fn(&Path) -> bool,
) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !taken(&first) {
        return first;
    }
    (2..1000)
        .map(|n| dir.join(format!("{stem} ({n}).{ext}")))
        .find(|p| !taken(p))
        .unwrap_or_else(|| dir.join(format!("{stem} (mới).{ext}")))
}

fn free_folder_name(dir: &Path, stem: &str, make: impl Fn(&Path) -> io::Result<()>) -> io::Result<PathBuf> {
    let names = std::iter::once(stem.to_string()).chain((2..1000).map(|n| format!("{stem} ({n})")));
    for path in names.map(|n| dir.join(n)) {
        match make(&path) {
            Err(_) if path.exists() => {}
            done => return done.map(|()| path),
        }
    }
    Err(io::Error::from(ErrorKind::AlreadyExists))
}

fn until_free_file<T>(
    dir: &Path,
    stem: &str,
    ext: &str,
    make: impl Fn(&Path) -> io::Result<T>,
) -> io::Result<(PathBuf, T)> {
    let mut last = io::Error::from(ErrorKind::AlreadyExists);
    for _ in 0..50 {
        let p = free_file_name(dir, stem, ext, Path::exists);
        match make(&p) {
            Ok(v) => return Ok((p, v)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

struct UnfinishedPart(PathBuf);

impl UnfinishedPart {
    fn begin(dir: &Path, base_name: &str) -> io::Result<Self> {
        let (path, _) = until_free_file(dir, base_name, "part", |p| {
            OpenOptions::new().write(true).create_new(true).open(p)
        })?;
        Ok(Self(path))
    }

    fn finish(self, dir: &Path, stem: &str, ext: &str) -> io::Result<PathBuf> {
        let from = HSTRING::from(self.0.as_path());
        let (final_path, ()) = until_free_file(dir, stem, ext, |to| {
            unsafe { MoveFileExW(&from, &HSTRING::from(to), MOVE_FILE_FLAGS(0)) }
                .map_err(io::Error::from)
        })?;
        Ok(final_path)
    }
}

impl Drop for UnfinishedPart {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

// --- Bộ ghi PDF 1.4 từ danh sách ảnh JPEG (tham chiếu PixelPerch src/tools/pdf.rs) ---

pub struct PdfImagePage {
    pub jpeg: Vec<u8>,
    pub size: (u32, u32),
}

fn pdf_page_size((w, h): (u32, u32)) -> (f32, f32) {
    const LONG_SIDE_PT: f32 = 842.0;
    let k = LONG_SIDE_PT / w.max(h).max(1) as f32;
    (w.max(1) as f32 * k, h.max(1) as f32 * k)
}

pub fn write_images_pdf(pages: &[PdfImagePage]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    let mut push_obj = |out: &mut Vec<u8>, parts: &[&[u8]]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
        for p in parts {
            out.extend_from_slice(p);
        }
        out.extend_from_slice(b"\nendobj\n");
    };
    push_obj(&mut out, &[b"<< /Type /Catalog /Pages 2 0 R >>"]);
    let kids: Vec<String> = (0..pages.len())
        .map(|i| format!("{} 0 R", 3 + i * 3))
        .collect();
    push_obj(
        &mut out,
        &[format!("<< /Type /Pages /Count {} /Kids [{}] >>", pages.len(), kids.join(" ")).as_bytes()],
    );
    for (i, p) in pages.iter().enumerate() {
        let (w, h) = pdf_page_size(p.size);
        let (drawn_id, img_id) = (4 + i * 3, 5 + i * 3);
        let page_dict = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {h:.2}] /Contents {drawn_id} 0 R /Resources << /XObject << /P {img_id} 0 R >> >> >>"
        );
        push_obj(&mut out, &[page_dict.as_bytes()]);
        let draw_cmd = format!("q {w:.2} 0 0 {h:.2} 0 0 cm /P Do Q");
        push_obj(
            &mut out,
            &[format!("<< /Length {} >>\nstream\n{draw_cmd}\nendstream", draw_cmd.len()).as_bytes()],
        );
        let img_head = format!(
            "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            p.size.0,
            p.size.1,
            p.jpeg.len()
        );
        push_obj(&mut out, &[img_head.as_bytes(), &p.jpeg, b"\nendstream"]);
    }
    let xref_pos = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
    for off in &offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n", offsets.len() + 1)
            .as_bytes(),
    );
    out
}

// --- WIC Picture helper ---

#[derive(Clone, Copy, PartialEq, Eq)]
enum PicEncFmt {
    Png,
    Jpeg,
    Bmp,
    Tiff,
}

impl PicEncFmt {
    fn container(self) -> GUID {
        match self {
            Self::Png => GUID_ContainerFormatPng,
            Self::Jpeg => GUID_ContainerFormatJpeg,
            Self::Bmp => GUID_ContainerFormatBmp,
            Self::Tiff => GUID_ContainerFormatTiff,
        }
    }

    fn allows_alpha(self) -> bool {
        matches!(self, Self::Png | Self::Tiff)
    }
}

fn wic_factory() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

fn exif_turn(orientation: u16) -> WICBitmapTransformOptions {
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
    let read = || -> Result<u16> {
        unsafe {
            let meta = frame.GetMetadataQueryReader()?;
            let mut v = PROPVARIANT::default();
            meta.GetMetadataByName(w!("System.Photo.Orientation"), &mut v)?;
            PropVariantToUInt16(&v)
        }
    };
    read().unwrap_or(1)
}

fn read_picture_pbgra(wic: &IWICImagingFactory, path: &str, scale: f32) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let dec = wic.CreateDecoderFromFilename(
            &HSTRING::from(path),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = dec.GetFrame(0)?;
        let turn = exif_turn(read_exif_orientation(&frame));
        let source: IWICBitmapSource = if turn == WICBitmapTransformRotate0 {
            frame.cast()?
        } else {
            let cached = wic.CreateBitmapFromSource(&frame, WICBitmapCacheOnLoad)?;
            let rot = wic.CreateBitmapFlipRotator()?;
            rot.Initialize(&cached, turn)?;
            rot.cast()?
        };
        let (mut w, mut h) = (0u32, 0u32);
        source.GetSize(&mut w, &mut h)?;
        let tw = ((w as f32 * scale).round() as u32).max(1);
        let th = ((h as f32 * scale).round() as u32).max(1);
        let scaled: IWICBitmapSource = if tw != w || th != h {
            let scaler = wic.CreateBitmapScaler()?;
            scaler.Initialize(&source, tw, th, WICBitmapInterpolationModeFant)?;
            scaler.cast()?
        } else {
            source
        };
        let conv = wic.CreateFormatConverter()?;
        conv.Initialize(
            &scaled,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeMedianCut,
        )?;
        let mut px = vec![0u8; tw as usize * th as usize * 4];
        conv.CopyPixels(std::ptr::null(), tw * 4, &mut px)?;
        Ok((tw, th, px))
    }
}

fn composite_pbgra_on_white_bgr(px: &[u8]) -> Vec<u8> {
    px.chunks_exact(4)
        .flat_map(|p| [0, 1, 2].map(|i| p[i].saturating_add(255 - p[3])))
        .collect()
}

fn encode_pbgra_with_wic(
    wic: &IWICImagingFactory,
    w: u32,
    h: u32,
    px: &[u8],
    fmt: PicEncFmt,
) -> Result<Vec<u8>> {
    unsafe {
        let solid = !fmt.allows_alpha() || px.chunks_exact(4).all(|p| p[3] == 0xFF);
        let source: IWICBitmapSource = if solid {
            wic.CreateBitmapFromMemory(
                w,
                h,
                &GUID_WICPixelFormat24bppBGR,
                w * 3,
                &composite_pbgra_on_white_bgr(px),
            )?
            .cast()?
        } else {
            let all = wic.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppPBGRA, w * 4, px)?;
            let conv = wic.CreateFormatConverter()?;
            conv.Initialize(
                &all,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeMedianCut,
            )?;
            conv.cast()?
        };
        let stream = CreateStreamOnHGlobal(HGLOBAL(std::ptr::null_mut()), true)?;
        let encoder = wic.CreateEncoder(&fmt.container(), std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let (mut frame, mut options) = (None, None);
        encoder.CreateNewFrame(&mut frame, &mut options)?;
        let frame = frame.ok_or_else(windows::core::Error::empty)?;
        if let (PicEncFmt::Jpeg, Some(opt)) = (fmt, &options) {
            let mut prop_name: Vec<u16> = w!("ImageQuality").as_wide().iter().copied().chain([0]).collect();
            let prop = PROPBAG2 {
                pstrName: PWSTR(prop_name.as_mut_ptr()),
                ..Default::default()
            };
            let _ = opt.Write(1, &prop, &VARIANT::from(0.92f32));
        }
        frame.Initialize(options.as_ref())?;
        frame.SetSize(w, h)?;
        frame.WriteSource(&source, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()?;
        read_istream_bytes(&stream)
    }
}

unsafe fn read_istream_bytes(stream: &IStream) -> Result<Vec<u8>> {
    unsafe {
        let mut st = STATSTG::default();
        stream.Stat(&mut st, STATFLAG_NONAME)?;
        let len = usize::try_from(st.cbSize).unwrap_or(0);
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut out = vec![0u8; len];
        let mut got = 0u32;
        if len > 0 {
            stream
                .Read(out.as_mut_ptr() as *mut c_void, len as u32, Some(&mut got))
                .ok()?;
            out.truncate(got as usize);
        }
        Ok(out)
    }
}

fn convert_pictures(
    files: &[String],
    target: ConvertTarget,
    stop: &AtomicBool,
    progress: &dyn Fn(f32),
) -> std::result::Result<Vec<PathBuf>, String> {
    let wic = wic_factory().map_err(|_| "Thiếu bộ giải mã ảnh Windows WIC.".to_string())?;
    let mut made = Vec::new();

    if target == ConvertTarget::Pdf {
        let first = Path::new(&files[0]);
        let dir = first.parent().ok_or("Đường dẫn ảnh không hợp lệ.")?;
        let stem = first
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Images".into());
        let mut pages = Vec::with_capacity(files.len());
        for (i, f) in files.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Err(String::new());
            }
            let (w, h, px) = read_picture_pbgra(&wic, f, 1.0)
                .map_err(|_| format!("Không thể đọc ảnh: {}", Path::new(f).file_name().unwrap_or_default().to_string_lossy()))?;
            let jpeg = encode_pbgra_with_wic(&wic, w, h, &px, PicEncFmt::Jpeg)
                .map_err(|_| "Không thể nén trang JPEG vào PDF.".to_string())?;
            pages.push(PdfImagePage { jpeg, size: (w, h) });
            progress((i + 1) as f32 / files.len() as f32);
        }
        let pdf_bytes = write_images_pdf(&pages);
        let part = UnfinishedPart::begin(dir, &format!("{stem}.pdf"))
            .map_err(|_| "Không có quyền ghi vào thư mục đích.".to_string())?;
        std::fs::write(&part.0, &pdf_bytes)
            .map_err(|_| "Không thể ghi tệp PDF xuống đĩa.".to_string())?;
        let final_path = part
            .finish(dir, &stem, "pdf")
            .map_err(|_| "Không thể hoàn tất tên tệp PDF.".to_string())?;
        made.push(final_path);
        return Ok(made);
    }

    for (i, f) in files.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return Err(String::new());
        }
        let src_p = Path::new(f);
        let dir = src_p.parent().ok_or("Đường dẫn ảnh không hợp lệ.")?;
        let stem = src_p
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Image".into());
        let (scale, fmt, out_stem, out_ext) = match target {
            ConvertTarget::Half => {
                let keep_ext = match ext_lower(f).as_str() {
                    "jpg" | "jpeg" => "jpg",
                    "bmp" => "bmp",
                    "tif" | "tiff" => "tiff",
                    _ => "png",
                };
                let f_fmt = match keep_ext {
                    "jpg" => PicEncFmt::Jpeg,
                    "bmp" => PicEncFmt::Bmp,
                    "tiff" => PicEncFmt::Tiff,
                    _ => PicEncFmt::Png,
                };
                (0.5, f_fmt, format!("{stem} (50%)"), keep_ext)
            }
            ConvertTarget::Jpg => (1.0, PicEncFmt::Jpeg, stem, "jpg"),
            ConvertTarget::Bmp => (1.0, PicEncFmt::Bmp, stem, "bmp"),
            ConvertTarget::Tiff => (1.0, PicEncFmt::Tiff, stem, "tiff"),
            _ => (1.0, PicEncFmt::Png, stem, "png"),
        };
        let (w, h, px) = read_picture_pbgra(&wic, f, scale)
            .map_err(|_| format!("Không đọc được ảnh {}", src_p.file_name().unwrap_or_default().to_string_lossy()))?;
        let bytes = encode_pbgra_with_wic(&wic, w, h, &px, fmt)
            .map_err(|_| "Không thể mã hóa ảnh sang định dạng mới.".to_string())?;
        let part = UnfinishedPart::begin(dir, &format!("{out_stem}.{out_ext}"))
            .map_err(|_| "Không có quyền ghi vào thư mục chứa ảnh.".to_string())?;
        std::fs::write(&part.0, &bytes)
            .map_err(|_| "Ghi tệp ảnh thất bại.".to_string())?;
        let final_path = part
            .finish(dir, &out_stem, out_ext)
            .map_err(|_| "Không thể lưu tệp ảnh mới.".to_string())?;
        made.push(final_path);
        progress((i + 1) as f32 / files.len() as f32);
    }
    Ok(made)
}

// --- WinRT MediaTranscoder (Âm thanh & Video) ---

pub fn small_video_size(w: u32, h: u32) -> (u32, u32) {
    let k = (720.0 / f64::from(w.min(h).max(1))).min(1.0);
    let even = |v: u32| ((f64::from(v) * k / 2.0).round() as u32 * 2).max(2);
    (even(w), even(h))
}

pub fn small_video_bitrate(rate: u32, own: (u32, u32), new: (u32, u32)) -> u32 {
    let pts = |s: (u32, u32)| f64::from(s.0.max(1)) * f64::from(s.1.max(1));
    (f64::from(rate) * (pts(new) / pts(own)).min(1.0)) as u32
}

fn fit_small_video(profile: &MediaEncodingProfile, source: &StorageFile) -> Result<()> {
    let own = MediaEncodingProfile::CreateFromFileAsync(source)?.join()?.Video()?;
    let dst = profile.Video()?;
    let (w, h) = (own.Width()?, own.Height()?);
    if w == 0 || h == 0 {
        return Ok(());
    }
    let new = small_video_size(w, h);
    dst.SetWidth(new.0)?;
    dst.SetHeight(new.1)?;
    let rate = small_video_bitrate(own.Bitrate()?, (w, h), new);
    if rate > 0 {
        dst.SetBitrate(rate.min(dst.Bitrate()?))?;
    }
    Ok(())
}

fn transcode_single_media(
    from: &Path,
    to_file: &Path,
    target: ConvertTarget,
    stop: &AtomicBool,
    progress: &dyn Fn(f32),
) -> std::result::Result<(), String> {
    let run = || -> Result<std::result::Result<(), String>> {
        let source = StorageFile::GetFileFromPathAsync(&HSTRING::from(from))?.join()?;
        let made = StorageFile::GetFileFromPathAsync(&HSTRING::from(to_file))?.join()?;
        let profile = match target {
            ConvertTarget::Mp3 => MediaEncodingProfile::CreateMp3(AudioEncodingQuality::High)?,
            ConvertTarget::M4a => MediaEncodingProfile::CreateM4a(AudioEncodingQuality::High)?,
            ConvertTarget::Flac => MediaEncodingProfile::CreateFlac(AudioEncodingQuality::High)?,
            ConvertTarget::Mp4 => MediaEncodingProfile::CreateMp4(VideoEncodingQuality::Auto)?,
            ConvertTarget::Mp4Small => {
                let p = MediaEncodingProfile::CreateMp4(VideoEncodingQuality::HD720p)?;
                let _ = fit_small_video(&p, &source);
                p
            }
            _ => MediaEncodingProfile::CreateWav(AudioEncodingQuality::High)?,
        };
        let coder = MediaTranscoder::new()?;
        let prep = coder.PrepareFileTranscodeAsync(&source, &made, &profile)?.join()?;
        if !prep.CanTranscode()? {
            let reason = match prep.FailureReason()? {
                TranscodeFailureReason::CodecNotFound => {
                    "Windows chưa có codec hỗ trợ định dạng nguồn này."
                }
                TranscodeFailureReason::InvalidProfile => {
                    "Tệp nguồn không phù hợp để xuất sang định dạng đã chọn."
                }
                _ => "Không thể chuyển đổi tệp media này.",
            };
            return Ok(Err(reason.to_string()));
        }
        let job = prep.TranscodeAsync()?;
        enum Msg {
            Part(f64),
            Done(AsyncStatus),
        }
        let (tx, rx) = channel();
        let tx_done = tx.clone();
        job.SetProgress(&AsyncActionProgressHandler::<f64>::new(move |_, p| {
            let _ = tx.send(Msg::Part(*p));
            Ok(())
        }))?;
        job.SetCompleted(&AsyncActionWithProgressCompletedHandler::new(move |_, st| {
            let _ = tx_done.send(Msg::Done(st));
            Ok(())
        }))?;
        let mut cancelling = false;
        loop {
            match rx.recv_timeout(Duration::from_millis(90)) {
                Ok(Msg::Part(p)) => progress((p / 100.0).clamp(0.0, 1.0) as f32),
                Ok(Msg::Done(AsyncStatus::Completed)) => return Ok(Ok(())),
                Ok(Msg::Done(_)) if cancelling => return Ok(Err(String::new())),
                Ok(Msg::Done(_)) | Err(RecvTimeoutError::Disconnected) => {
                    return Ok(Err("Quá trình chuyển đổi media gặp lỗi.".into()));
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            if !cancelling && stop.load(Ordering::Relaxed) {
                cancelling = true;
                let _ = job.Cancel();
            }
        }
    };
    run().unwrap_or_else(|e| Err(format!("Không thể chuyển đổi media: {e}")))
}

// --- Windows.Data.Pdf -> PNG / JPG ---

fn render_pdf_pages_to_files(
    pdf_path: &Path,
    target: ConvertTarget,
    stop: &AtomicBool,
    progress: &dyn Fn(f32),
) -> std::result::Result<Vec<PathBuf>, String> {
    let dir = pdf_path.parent().ok_or("Đường dẫn PDF không hợp lệ.")?;
    let stem = pdf_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Document".into());
    let doc = (|| -> Result<PdfDocument> {
        let sf = StorageFile::GetFileFromPathAsync(&HSTRING::from(pdf_path))?.join()?;
        PdfDocument::LoadFromFileAsync(&sf)?.join()
    })()
    .map_err(|e| {
        if e.code() == ERROR_WRONG_PASSWORD.to_hresult() {
            "Tệp PDF có mật khẩu bảo vệ.".to_string()
        } else {
            "Không thể mở tệp PDF này.".to_string()
        }
    })?;

    let count = doc.PageCount().map_err(|_| "Không đọc được số trang PDF.".to_string())?;
    if count == 0 {
        return Err("Tệp PDF không có trang nào.".into());
    }

    let ext = if target == ConvertTarget::Jpg { "jpg" } else { "png" };
    let enc_id = if target == ConvertTarget::Jpg {
        CLSID_WICJpegEncoder
    } else {
        CLSID_WICPngEncoder
    };

    let render_page = |idx: u32| -> Result<Vec<u8>> {
        let page = doc.GetPage(idx)?;
        let sz = page.Size()?;
        let scale = (200.0 / 96.0_f32).min(6000.0 / sz.Width.max(sz.Height).max(1.0));
        let pw = (sz.Width * scale).round().max(1.0) as u32;
        let ph = (sz.Height * scale).round().max(1.0) as u32;
        let opt = PdfPageRenderOptions::new()?;
        opt.SetDestinationWidth(pw)?;
        opt.SetDestinationHeight(ph)?;
        opt.SetBitmapEncoderId(enc_id)?;
        let stream = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&stream, &opt)?.join()?;
        let len = stream.Size()? as u32;
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        reader.LoadAsync(len)?.join()?;
        let mut out = vec![0u8; len as usize];
        reader.ReadBytes(&mut out)?;
        Ok(out)
    };

    if count == 1 {
        if stop.load(Ordering::Relaxed) {
            return Err(String::new());
        }
        let bytes = render_page(0).map_err(|_| "Không thể kết xuất trang PDF.".to_string())?;
        let part = UnfinishedPart::begin(dir, &format!("{stem}.{ext}"))
            .map_err(|_| "Không có quyền ghi vào thư mục đích.".to_string())?;
        std::fs::write(&part.0, &bytes).map_err(|_| "Không thể lưu ảnh trang PDF.".to_string())?;
        let final_path = part
            .finish(dir, &stem, ext)
            .map_err(|_| "Không thể hoàn tất tệp ảnh.".to_string())?;
        progress(1.0);
        return Ok(vec![final_path]);
    }

    let out_dir = free_folder_name(dir, &format!("{stem}_pages"), |p| std::fs::create_dir(p))
        .map_err(|_| "Không thể tạo thư mục chứa các trang PDF.".to_string())?;
    let digits = count.to_string().len().max(2);
    let mut created = Vec::with_capacity(count as usize);
    for i in 0..count {
        if stop.load(Ordering::Relaxed) {
            let _ = std::fs::remove_dir_all(&out_dir);
            return Err(String::new());
        }
        let bytes = render_page(i).map_err(|_| format!("Lỗi kết xuất trang {}", i + 1))?;
        let page_path = out_dir.join(format!("{stem}_trang_{:0digits$}.{ext}", i + 1));
        std::fs::write(&page_path, &bytes)
            .map_err(|_| "Không đủ dung lượng hoặc quyền ghi ảnh PDF.".to_string())?;
        created.push(page_path);
        progress((i + 1) as f32 / count as f32);
    }
    Ok(created)
}

static ACTIVE_CONVERT_CANCEL: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

pub fn cancel_active_convert() {
    if let Some(flag) = ACTIVE_CONVERT_CANCEL
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
    {
        flag.store(true, Ordering::Relaxed);
    }
}

struct ComMtaGuard(bool);

impl ComMtaGuard {
    fn enter() -> Self {
        let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        Self(initialized)
    }
}

impl Drop for ComMtaGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

struct ActiveConvertClearGuard(Arc<AtomicBool>);

impl Drop for ActiveConvertClearGuard {
    fn drop(&mut self) {
        let mut slot = ACTIVE_CONVERT_CANCEL.lock().unwrap_or_else(|e| e.into_inner());
        if slot.as_ref().is_some_and(|cur| Arc::ptr_eq(cur, &self.0)) {
            *slot = None;
        }
    }
}

pub fn convert_files(
    paths: &[String],
    target_str: &str,
    on_progress: impl Fn(ConvertProgressPayload) + Sync,
) -> std::result::Result<ConvertOutcomeDto, String> {
    let target =
        ConvertTarget::parse(target_str).ok_or_else(|| "Định dạng đích không hợp lệ.".to_string())?;
    let (kind, files) = group_convertible_files(paths)
        .ok_or_else(|| "Không có tệp hợp lệ để chuyển đổi.".to_string())?;
    if !offered_targets(kind, &files).contains(&target) {
        return Err("Định dạng đích không hỗ trợ cho các tệp đã chọn.".into());
    }

    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut slot = ACTIVE_CONVERT_CANCEL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(prev) = slot.as_ref() {
            prev.store(true, Ordering::Relaxed);
        }
        *slot = Some(cancel.clone());
    }
    let _clear_guard = ActiveConvertClearGuard(cancel.clone());
    let _com_guard = ComMtaGuard::enter();

    let mut made_paths: Vec<PathBuf> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    let mut why = String::new();
    let mut stopped = false;
    let total = if kind == FileKind::Picture && target == ConvertTarget::Pdf {
        1
    } else {
        files.len()
    };

    let emit_prog = |done: usize, frac: f32| {
        let overall = ((done as f32 + frac.clamp(0.0, 1.0)) / total.max(1) as f32).clamp(0.0, 1.0);
        on_progress(ConvertProgressPayload {
            active: true,
            target: target.label().to_string(),
            percent: (overall * 100.0).round() as u32,
            done,
            total,
        });
    };
    emit_prog(0, 0.0);

    match kind {
        FileKind::Picture => {
            if target == ConvertTarget::Pdf {
                match convert_pictures(&files, target, &cancel, &|p| emit_prog(0, p)) {
                    Ok(v) => made_paths.extend(v),
                    Err(e) if e.is_empty() => stopped = true,
                    Err(e) => {
                        why = e;
                        failed.push(files[0].clone());
                    }
                }
            } else {
                for (i, f) in files.iter().enumerate() {
                    match convert_pictures(std::slice::from_ref(f), target, &cancel, &|p| emit_prog(i, p))
                    {
                        Ok(v) => made_paths.extend(v),
                        Err(e) if e.is_empty() => {
                            stopped = true;
                            break;
                        }
                        Err(e) => {
                            if why.is_empty() {
                                why = e;
                            }
                            failed.push(f.clone());
                        }
                    }
                }
            }
        }
        FileKind::Sound | FileKind::Video => {
            for (i, f) in files.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    stopped = true;
                    break;
                }
                let p = Path::new(f);
                let Some((dir, stem)) = p.parent().zip(p.file_stem()) else {
                    failed.push(f.clone());
                    continue;
                };
                let stem_str = stem.to_string_lossy();
                let out_stem = if target == ConvertTarget::Mp4Small {
                    format!("{stem_str} (720p)")
                } else {
                    stem_str.to_string()
                };
                let Ok(part) = UnfinishedPart::begin(dir, &format!("{out_stem}.{}", target.ext())) else {
                    if why.is_empty() {
                        why = "Không có quyền ghi vào thư mục đích.".into();
                    }
                    failed.push(f.clone());
                    continue;
                };
                match transcode_single_media(p, &part.0, target, &cancel, &|frac| emit_prog(i, frac)) {
                    Ok(()) => match part.finish(dir, &out_stem, target.ext()) {
                        Ok(final_p) => made_paths.push(final_p),
                        Err(_) => {
                            if why.is_empty() {
                                why = "Không thể lưu tệp đã chuyển đổi.".into();
                            }
                            failed.push(f.clone());
                        }
                    },
                    Err(e) if e.is_empty() => {
                        stopped = true;
                        break;
                    }
                    Err(e) => {
                        if why.is_empty() {
                            why = e;
                        }
                        failed.push(f.clone());
                    }
                }
            }
        }
        FileKind::Pdf => {
            for (i, f) in files.iter().enumerate() {
                match render_pdf_pages_to_files(Path::new(f), target, &cancel, &|frac| emit_prog(i, frac))
                {
                    Ok(v) => made_paths.extend(v),
                    Err(e) if e.is_empty() => {
                        stopped = true;
                        break;
                    }
                    Err(e) => {
                        if why.is_empty() {
                            why = e;
                        }
                        failed.push(f.clone());
                    }
                }
            }
        }
    }

    on_progress(ConvertProgressPayload {
        active: false,
        target: target.label().to_string(),
        percent: 100,
        done: total,
        total,
    });

    let made = made_paths
        .into_iter()
        .map(|p| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let sz = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            CreatedShelfFile {
                name,
                path: p.to_string_lossy().to_string(),
                size: crate::format_file_size(sz),
            }
        })
        .collect();

    Ok(ConvertOutcomeDto {
        made,
        failed,
        why,
        stopped,
    })
}

// ============================================================
// PHẦN B: KÉO THẢ OLE RA NGOÀI ỨNG DỤNG KHÁC (DoDragDrop)
// ============================================================

pub fn dropfiles_bytes(paths: &[String]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&20u32.to_le_bytes()); // pFiles
    b.extend_from_slice(&[0u8; 8]); // pt
    b.extend_from_slice(&0u32.to_le_bytes()); // fNC
    b.extend_from_slice(&1u32.to_le_bytes()); // fWide = 1
    for p in paths {
        for u in p.encode_utf16().chain([0]) {
            b.extend_from_slice(&u.to_le_bytes());
        }
    }
    b.extend_from_slice(&[0u8, 0u8]);
    b
}

#[implement(IDropSource)]
struct NimovayDropSource;

impl IDropSource_Impl for NimovayDropSource_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            DRAGDROP_S_CANCEL
        } else if (keys.0 & MK_LBUTTON.0) == 0
            && unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } >= 0
        {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }

    fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

fn alloc_hglobal(data: &[u8]) -> Result<HGLOBAL> {
    unsafe {
        let g = GlobalAlloc(GMEM_MOVEABLE, data.len().max(1))?;
        let p = GlobalLock(g) as *mut u8;
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
            let _ = GlobalUnlock(g);
        }
        Ok(g)
    }
}

fn set_hglobal_data(obj: &IDataObject, format: u16, bytes: &[u8]) -> Result<()> {
    let fmt = FORMATETC {
        cfFormat: format,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    };
    let medium = STGMEDIUM {
        tymed: TYMED_HGLOBAL.0 as u32,
        u: STGMEDIUM_0 {
            hGlobal: alloc_hglobal(bytes)?,
        },
        pUnkForRelease: std::mem::ManuallyDrop::new(None),
    };
    unsafe { obj.SetData(&fmt, &medium, true) }
}

#[derive(Clone, Debug, Serialize)]
pub struct DragOutcome {
    pub dropped: bool,
    pub moved_paths: Vec<String>,
}

pub enum DragPayloadKind {
    Files { paths: Vec<String>, move_mode: bool },
    Text(String),
    ClipImage { id: String, dib: Vec<u8> },
}

static DRAG_ACTIVE: AtomicBool = AtomicBool::new(false);

fn write_dib_to_temp_png(id: &str, dib: &[u8]) -> Result<PathBuf> {
    if dib.len() < 40 {
        return Err(windows::core::Error::empty());
    }
    let bmp_bytes = crate::island_search::bmp_bytes_from_dib(dib)
        .ok_or_else(windows::core::Error::empty)?;
    let dir = std::env::temp_dir().join("nimovay-drag");
    let _ = std::fs::create_dir_all(&dir);
    let safe_id: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(32)
        .collect();
    let out_path = dir.join(format!(
        "clip_{}.png",
        if safe_id.is_empty() { "image" } else { &safe_id }
    ));

    unsafe {
        let wic = wic_factory()?;
        let mem_stream = CreateStreamOnHGlobal(alloc_hglobal(&bmp_bytes)?, true)?;
        let dec = wic.CreateDecoderFromStream(&mem_stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let frame = dec.GetFrame(0)?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h)?;
        let conv = wic.CreateFormatConverter()?;
        conv.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeMedianCut,
        )?;
        let mut px = vec![0u8; w as usize * h as usize * 4];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
        let png = encode_pbgra_with_wic(&wic, w, h, &px, PicEncFmt::Png)?;
        std::fs::write(&out_path, &png).map_err(|_| windows::core::Error::empty())?;
    }
    Ok(out_path)
}

pub fn start_native_drag_out(payload: DragPayloadKind) -> std::result::Result<DragOutcome, String> {
    if DRAG_ACTIVE.swap(true, Ordering::AcqRel) {
        return Ok(DragOutcome {
            dropped: false,
            moved_paths: Vec::new(),
        });
    }

    let (tx, rx) = channel::<std::result::Result<DragOutcome, String>>();
    let _ = std::thread::Builder::new()
        .name("island-ole-drag".into())
        .spawn(move || {
            struct DragReset;
            impl Drop for DragReset {
                fn drop(&mut self) {
                    DRAG_ACTIVE.store(false, Ordering::Release);
                }
            }
            let _reset = DragReset;

            let res = (|| -> std::result::Result<DragOutcome, String> {
                let ole_ok = unsafe { OleInitialize(None) }.is_ok();
                struct OleGuard(bool);
                impl Drop for OleGuard {
                    fn drop(&mut self) {
                        if self.0 {
                            unsafe {
                                OleUninitialize();
                            }
                        }
                    }
                }
                let _ole = OleGuard(ole_ok);

                let obj: IDataObject = unsafe { SHCreateDataObject(None, None, None) }
                    .map_err(|e| format!("Không tạo được đối tượng kéo thả: {e}"))?;

                let (allowed, check_move_paths): (DROPEFFECT, Vec<String>) = match &payload {
                    DragPayloadKind::Files { paths, move_mode } => {
                        if paths.is_empty() {
                            return Ok(DragOutcome {
                                dropped: false,
                                moved_paths: Vec::new(),
                            });
                        }
                        set_hglobal_data(&obj, CF_HDROP.0, &dropfiles_bytes(paths))
                            .map_err(|e| format!("Không nạp được danh sách tệp: {e}"))?;
                        let pref = if *move_mode {
                            DROPEFFECT_MOVE
                        } else {
                            DROPEFFECT_COPY
                        };
                        let fmt_pref = unsafe { RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) } as u16;
                        if fmt_pref != 0 {
                            let _ = set_hglobal_data(&obj, fmt_pref, &pref.0.to_le_bytes());
                        }
                        let allowed = if *move_mode {
                            DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0)
                        } else {
                            DROPEFFECT_COPY
                        };
                        (allowed, if *move_mode { paths.clone() } else { Vec::new() })
                    }
                    DragPayloadKind::Text(txt) => {
                        let wide: Vec<u8> = txt
                            .encode_utf16()
                            .chain([0])
                            .flat_map(|u| u.to_le_bytes())
                            .collect();
                        set_hglobal_data(&obj, CF_UNICODETEXT.0, &wide)
                            .map_err(|e| format!("Không nạp được văn bản kéo thả: {e}"))?;
                        (DROPEFFECT_COPY, Vec::new())
                    }
                    DragPayloadKind::ClipImage { id, dib } => {
                        let _ = set_hglobal_data(&obj, CF_DIB.0, dib);
                        if let Ok(png_path) = write_dib_to_temp_png(id, dib) {
                            let one = vec![png_path.to_string_lossy().to_string()];
                            let _ = set_hglobal_data(&obj, CF_HDROP.0, &dropfiles_bytes(&one));
                        }
                        let fmt_pref = unsafe { RegisterClipboardFormatW(CFSTR_PREFERREDDROPEFFECT) } as u16;
                        if fmt_pref != 0 {
                            let _ = set_hglobal_data(&obj, fmt_pref, &DROPEFFECT_COPY.0.to_le_bytes());
                        }
                        (DROPEFFECT_COPY, Vec::new())
                    }
                };

                let source: IDropSource = NimovayDropSource.into();
                let mut effect = DROPEFFECT(0);
                let hr = unsafe { DoDragDrop(&obj, &source, allowed, &mut effect) };
                let dropped = hr == DRAGDROP_S_DROP;
                let moved_paths = if dropped && !check_move_paths.is_empty() {
                    check_move_paths
                        .into_iter()
                        .filter(|p| !Path::new(p).exists())
                        .collect()
                } else {
                    Vec::new()
                };
                Ok(DragOutcome {
                    dropped,
                    moved_paths,
                })
            })();
            let _ = tx.send(res);
        });

    rx.recv()
        .map_err(|_| "Luồng kéo thả đã kết thúc bất ngờ.".to_string())?
}

// ============================================================
// PHẦN C: CHỤP ẢNH MÀN HÌNH TÍCH HỢP (VÙNG / CỬA SỔ / TOÀN MÀN)
// ============================================================

#[derive(Clone, Debug, Serialize)]
pub struct ScreenshotItem {
    pub name: String,
    pub path: String,
    pub size: String,
    pub w: u32,
    pub h: u32,
    pub thumb_b64: String,
}

#[derive(Clone, Copy, Debug)]
struct RectI {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl RectI {
    fn width(self) -> i32 {
        (self.right - self.left).max(0)
    }
    fn height(self) -> i32 {
        (self.bottom - self.top).max(0)
    }
    fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

pub fn screenshots_dir(base_dir: &Path) -> PathBuf {
    base_dir.join("screenshots")
}

fn virtual_screen_rect() -> RectI {
    let m = |i| unsafe { GetSystemMetrics(i) };
    let left = m(SM_XVIRTUALSCREEN);
    let top = m(SM_YVIRTUALSCREEN);
    RectI {
        left,
        top,
        right: left + m(SM_CXVIRTUALSCREEN),
        bottom: top + m(SM_CYVIRTUALSCREEN),
    }
}

struct CapturedShot {
    rect: RectI,
    bgra: Vec<u8>,
}

fn grab_screen_rect(at: RectI) -> std::result::Result<CapturedShot, String> {
    let (w, h) = (at.width(), at.height());
    if w <= 0 || h <= 0 {
        return Err("Kích thước màn hình không hợp lệ.".into());
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bgra = vec![0u8; w as usize * h as usize * 4];
    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err("Không lấy được ngữ cảnh đồ họa màn hình.".into());
        }
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let bmp = CreateCompatibleBitmap(screen_dc, w, h);
        let old = SelectObject(mem_dc, HGDIOBJ(bmp.0));
        let ok = BitBlt(mem_dc, 0, 0, w, h, Some(screen_dc), at.left, at.top, SRCCOPY | CAPTUREBLT).is_ok();
        let lines = if ok {
            GetDIBits(
                mem_dc,
                bmp,
                0,
                h as u32,
                Some(bgra.as_mut_ptr() as *mut c_void),
                &mut { info },
                DIB_RGB_COLORS,
            )
        } else {
            0
        };
        SelectObject(mem_dc, old);
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);
        if !ok || lines <= 0 {
            return Err("Không thể chụp nội dung màn hình.".into());
        }
    }
    for px in bgra.chunks_exact_mut(4) {
        px[3] = 255;
    }
    Ok(CapturedShot { rect: at, bgra })
}

fn enumerate_visible_window_rects() -> Vec<RectI> {
    unsafe extern "system" fn enum_proc(hwnd: HWND, lp: LPARAM) -> BOOL {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return BOOL(1);
            }
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if (ex & WS_EX_TRANSPARENT.0) != 0 {
                return BOOL(1);
            }
            let mut cloaked = 0u32;
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut _ as *mut c_void,
                size_of::<u32>() as u32,
            )
            .is_ok()
                && cloaked != 0
            {
                return BOOL(1);
            }
            let mut cls = [0u16; 64];
            let cn = GetClassNameW(hwnd, &mut cls) as usize;
            let cls_name = String::from_utf16_lossy(&cls[..cn.min(cls.len())]);
            if matches!(cls_name.as_str(), "Progman" | "WorkerW" | "NimovayScreenshotPicker") {
                return BOOL(1);
            }
            let mut r = RECT::default();
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut r as *mut _ as *mut c_void,
                size_of::<RECT>() as u32,
            )
            .is_ok()
                && r.right > r.left
                && r.bottom > r.top
            {
                let out = &mut *(lp.0 as *mut Vec<RectI>);
                out.push(RectI {
                    left: r.left,
                    top: r.top,
                    right: r.right,
                    bottom: r.bottom,
                });
            }
            BOOL(1)
        }
    }
    let mut rects = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut rects as *mut _ as isize));
    }
    rects
}

fn crop_shot(shot: &CapturedShot, sub: RectI) -> Option<(u32, u32, Vec<u8>)> {
    let left = sub.left.max(shot.rect.left);
    let top = sub.top.max(shot.rect.top);
    let right = sub.right.min(shot.rect.right);
    let bottom = sub.bottom.min(shot.rect.bottom);
    let cw = (right - left) as usize;
    let ch = (bottom - top) as usize;
    if cw < 2 || ch < 2 {
        return None;
    }
    let full_w = shot.rect.width() as usize;
    let ox = (left - shot.rect.left) as usize;
    let oy = (top - shot.rect.top) as usize;
    let mut out = Vec::with_capacity(cw * ch * 4);
    for row in 0..ch {
        let start = ((oy + row) * full_w + ox) * 4;
        out.extend_from_slice(&shot.bgra[start..start + cw * 4]);
    }
    Some((cw as u32, ch as u32, out))
}

fn save_captured_rgba(
    base_dir: &Path,
    w: u32,
    h: u32,
    bgra: &[u8],
) -> std::result::Result<ScreenshotItem, String> {
    let dir = screenshots_dir(base_dir);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Không tạo được thư mục screenshots: {e}"))?;
    let st = unsafe { GetLocalTime() };
    let stem = format!(
        "Nimovay_{:04}{:02}{:02}_{:02}{:02}{:02}",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
    );
    let wic = wic_factory().map_err(|_| "Thiếu WIC để lưu ảnh chụp.".to_string())?;
    let png = encode_pbgra_with_wic(&wic, w, h, bgra, PicEncFmt::Png)
        .map_err(|_| "Không thể nén ảnh chụp PNG.".to_string())?;
    let part = UnfinishedPart::begin(&dir, &format!("{stem}.png"))
        .map_err(|_| "Không thể ghi ảnh chụp vào thư mục.".to_string())?;
    std::fs::write(&part.0, &png).map_err(|_| "Không thể ghi dữ liệu ảnh chụp.".to_string())?;
    let path = part
        .finish(&dir, &stem, "png")
        .map_err(|_| "Không thể hoàn tất tệp ảnh chụp.".to_string())?;

    // Ghi CF_DIB vào Clipboard để dán ngay (Ctrl+V).
    let dib = crate::island_search::dib_from_topdown_bgra(w, h, bgra);
    let _ = crate::island_search::write_dib_to_clipboard(&dib);

    // Tạo thumbnail nhỏ gọn (~240px) trả về UI.
    let thumb_b64 = make_thumb_data_url(&wic, w, h, bgra).unwrap_or_default();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let size = crate::format_file_size(png.len() as u64);
    Ok(ScreenshotItem {
        name,
        path: path.to_string_lossy().to_string(),
        size,
        w,
        h,
        thumb_b64,
    })
}

fn make_thumb_data_url(
    wic: &IWICImagingFactory,
    w: u32,
    h: u32,
    bgra: &[u8],
) -> Result<String> {
    let scale = (220.0 / w.max(h).max(1) as f32).min(1.0);
    let tw = ((w as f32 * scale).round() as u32).max(1);
    let th = ((h as f32 * scale).round() as u32).max(1);
    let src = unsafe {
        wic.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppPBGRA, w * 4, bgra)?
    };
    let scaler = unsafe { wic.CreateBitmapScaler()? };
    unsafe {
        scaler.Initialize(&src, tw, th, WICBitmapInterpolationModeFant)?;
    }
    let conv = unsafe { wic.CreateFormatConverter()? };
    unsafe {
        conv.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeMedianCut,
        )?;
    }
    let mut tpx = vec![0u8; tw as usize * th as usize * 4];
    unsafe {
        conv.CopyPixels(std::ptr::null(), tw * 4, &mut tpx)?;
    }
    let png = encode_pbgra_with_wic(wic, tw, th, &tpx, PicEncFmt::Png)?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    ))
}

struct PickerState {
    shot: CapturedShot,
    dim_bgra: Vec<u8>,
    windows: Vec<RectI>,
    drag_from: Option<(i32, i32)>,
    at: (i32, i32),
    picked: Option<RectI>,
    done: bool,
}

impl PickerState {
    fn selection_rect(&self) -> RectI {
        if let Some(f) = self.drag_from
            && ((f.0 - self.at.0).abs() >= 4 || (f.1 - self.at.1).abs() >= 4)
        {
            return RectI {
                left: f.0.min(self.at.0),
                top: f.1.min(self.at.1),
                right: f.0.max(self.at.0) + 1,
                bottom: f.1.max(self.at.1) + 1,
            };
        }
        self.windows
            .iter()
            .find(|r| r.contains(self.at.0, self.at.1))
            .copied()
            .unwrap_or(self.shot.rect)
    }
}

static PICKER_STATE_PTR: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

unsafe extern "system" fn picker_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    let ptr = PICKER_STATE_PTR.load(Ordering::Relaxed) as *mut PickerState;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
    }
    let st = unsafe { &mut *ptr };
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEMOVE => {
            let x = (lp.0 & 0xFFFF) as i16 as i32 + st.shot.rect.left;
            let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32 + st.shot.rect.top;
            st.at = (x, y);
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lp.0 & 0xFFFF) as i16 as i32 + st.shot.rect.left;
            let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32 + st.shot.rect.top;
            st.drag_from = Some((x, y));
            st.at = (x, y);
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if st.drag_from.is_some() {
                let x = (lp.0 & 0xFFFF) as i16 as i32 + st.shot.rect.left;
                let y = ((lp.0 >> 16) & 0xFFFF) as i16 as i32 + st.shot.rect.top;
                st.at = (x, y);
                st.picked = Some(st.selection_rect());
                st.done = true;
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            st.picked = None;
            st.done = true;
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_KEYDOWN if wp.0 as u16 == VK_ESCAPE.0 => {
            st.picked = None;
            st.done = true;
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_KEYDOWN if wp.0 as u16 == VK_RETURN.0 => {
            st.picked = Some(st.shot.rect);
            st.done = true;
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_ACTIVATE if (wp.0 as u32 & 0xFFFF) == WA_INACTIVE => {
            if !st.done {
                st.picked = None;
                st.done = true;
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            unsafe {
                let mut ps = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
                let hdc = windows::Win32::Graphics::Gdi::BeginPaint(hwnd, &mut ps);
                if !hdc.is_invalid() {
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    let w = st.shot.rect.width();
                    let h = st.shot.rect.height();
                    let mem = CreateCompatibleDC(Some(hdc));
                    let bmp = CreateCompatibleBitmap(hdc, w, h);
                    let old_bmp = SelectObject(mem, HGDIOBJ(bmp.0));

                    let info = BITMAPINFO {
                        bmiHeader: BITMAPINFOHEADER {
                            biSize: size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: w,
                            biHeight: -h,
                            biPlanes: 1,
                            biBitCount: 32,
                            biCompression: BI_RGB.0,
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    // Vẽ nền tối toàn màn hình
                    StretchDIBits(
                        mem,
                        0,
                        0,
                        w,
                        h,
                        0,
                        0,
                        w,
                        h,
                        Some(st.dim_bgra.as_ptr() as *const c_void),
                        &info,
                        DIB_RGB_COLORS,
                        SRCCOPY,
                    );

                    // Vẽ phần sáng trong vùng chọn
                    let sel = st.selection_rect();
                    let sx = (sel.left - st.shot.rect.left).clamp(0, w);
                    let sy = (sel.top - st.shot.rect.top).clamp(0, h);
                    let sw = (sel.right - st.shot.rect.left - sx).clamp(0, w - sx);
                    let sh = (sel.bottom - st.shot.rect.top - sy).clamp(0, h - sy);
                    if sw > 0 && sh > 0 {
                        StretchDIBits(
                            mem,
                            sx,
                            sy,
                            sw,
                            sh,
                            sx,
                            h - sy - sh,
                            sw,
                            sh,
                            Some(st.shot.bgra.as_ptr() as *const c_void),
                            &info,
                            DIB_RGB_COLORS,
                            SRCCOPY,
                        );
                        let pen = CreatePen(PS_SOLID, 2, COLORREF(0x00F8BD38)); // #38BDF8
                        let old_pen = SelectObject(mem, HGDIOBJ(pen.0));
                        let old_br = SelectObject(mem, GetStockObject(NULL_BRUSH));
                        let _ = windows::Win32::Graphics::Gdi::Rectangle(
                            mem,
                            sx,
                            sy,
                            sx + sw,
                            sy + sh,
                        );
                        SelectObject(mem, old_br);
                        SelectObject(mem, old_pen);
                        let _ = DeleteObject(HGDIOBJ(pen.0));

                        // Nhãn kích thước W x H
                        let dim_txt = format!("{sw} x {sh}");
                        let mut dim_w: Vec<u16> = dim_txt.encode_utf16().collect();
                        let lbl_y = if sy >= 30 { sy - 26 } else { sy + 8 };
                        let lbl_rc = RECT {
                            left: sx + 4,
                            top: lbl_y,
                            right: (sx + 116).min(w - 8),
                            bottom: lbl_y + 22,
                        };
                        let pill_br: HBRUSH = CreateSolidBrush(COLORREF(0x00241A15));
                        FillRect(mem, &lbl_rc, pill_br);
                        let _ = DeleteObject(HGDIOBJ(pill_br.0));
                        SetBkMode(mem, TRANSPARENT);
                        SetTextColor(mem, COLORREF(0x00FFFFFF));
                        let fnt = CreateFontW(
                            -12,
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
                        let old_f = SelectObject(mem, HGDIOBJ(fnt.0));
                        let mut d_rc = lbl_rc;
                        DrawTextW(
                            mem,
                            &mut dim_w,
                            &mut d_rc,
                            DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
                        );
                        SelectObject(mem, old_f);
                        let _ = DeleteObject(HGDIOBJ(fnt.0));
                    }

                    // Thanh hướng dẫn gọn trên cùng
                    let hint_w = 460.min(w - 24);
                    let hint_x = (w - hint_w) / 2;
                    let hint_rc = RECT {
                        left: hint_x,
                        top: 16,
                        right: hint_x + hint_w,
                        bottom: 48,
                    };
                    let hint_br: HBRUSH = CreateSolidBrush(COLORREF(0x00241A15));
                    let border_br: HBRUSH = CreateSolidBrush(COLORREF(0x006A5648));
                    FillRect(mem, &hint_rc, hint_br);
                    FrameRect(mem, &hint_rc, border_br);
                    let _ = DeleteObject(HGDIOBJ(hint_br.0));
                    let _ = DeleteObject(HGDIOBJ(border_br.0));

                    SetBkMode(mem, TRANSPARENT);
                    SetTextColor(mem, COLORREF(0x00F5F2EE));
                    let fnt_hint = CreateFontW(
                        -12,
                        0,
                        0,
                        0,
                        500,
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
                    let old_fh = SelectObject(mem, HGDIOBJ(fnt_hint.0));
                    let mut h_txt: Vec<u16> =
                        "Kéo chọn vùng hoặc bấm cửa sổ  ·  Enter: toàn màn  ·  Esc: hủy"
                            .encode_utf16()
                            .collect();
                    let mut h_rc = hint_rc;
                    DrawTextW(
                        mem,
                        &mut h_txt,
                        &mut h_rc,
                        DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
                    );
                    SelectObject(mem, old_fh);
                    let _ = DeleteObject(HGDIOBJ(fnt_hint.0));

                    let _ = BitBlt(hdc, 0, 0, w, h, Some(mem), 0, 0, SRCCOPY);
                    SelectObject(mem, old_bmp);
                    let _ = DeleteObject(HGDIOBJ(bmp.0));
                    let _ = DeleteDC(mem);
                    let _ = windows::Win32::Graphics::Gdi::EndPaint(hwnd, &ps);
                }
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

static SCREENSHOT_ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn capture_screenshot(
    base_dir: &Path,
    mode: &str,
) -> std::result::Result<Option<ScreenshotItem>, String> {
    if SCREENSHOT_ACTIVE.swap(true, Ordering::AcqRel) {
        return Ok(None);
    }
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            SCREENSHOT_ACTIVE.store(false, Ordering::Release);
        }
    }
    let _reset = Reset;

    let _com_guard = ComMtaGuard::enter();
    let all = virtual_screen_rect();
    if mode.eq_ignore_ascii_case("screen") {
        let shot = grab_screen_rect(all)?;
        let item = save_captured_rgba(base_dir, all.width() as u32, all.height() as u32, &shot.bgra)?;
        return Ok(Some(item));
    }

    let prev_fg = unsafe { GetForegroundWindow() };
    let windows = enumerate_visible_window_rects();
    let shot = grab_screen_rect(all)?;
    let dim_bgra: Vec<u8> = shot
        .bgra
        .chunks_exact(4)
        .flat_map(|p| [(p[0] as u16 * 45 / 100) as u8, (p[1] as u16 * 45 / 100) as u8, (p[2] as u16 * 45 / 100) as u8, 255])
        .collect();

    let mut cur_pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut cur_pt);
    }
    let mut state = PickerState {
        shot,
        dim_bgra,
        windows,
        drag_from: None,
        at: (cur_pt.x, cur_pt.y),
        picked: None,
        done: false,
    };

    static CLASS_ONCE: Once = Once::new();
    const CLASS_NAME: PCWSTR = w!("NimovayScreenshotPicker");
    CLASS_ONCE.call_once(|| unsafe {
        if let Ok(hi) = GetModuleHandleW(None) {
            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(picker_wnd_proc),
                hInstance: hi.into(),
                hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
                lpszClassName: CLASS_NAME,
                ..Default::default()
            };
            RegisterClassExW(&wc);
        }
    });

    PICKER_STATE_PTR.store(&mut state as *mut PickerState as isize, Ordering::Release);
    struct ClearPtr;
    impl Drop for ClearPtr {
        fn drop(&mut self) {
            PICKER_STATE_PTR.store(0, Ordering::Release);
        }
    }
    let _clear_ptr = ClearPtr;

    unsafe {
        let hi = GetModuleHandleW(None).map_err(|_| "Thiếu module handle.".to_string())?;
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS_NAME,
            w!("Nimovay Screenshot"),
            WS_POPUP,
            all.left,
            all.top,
            all.width(),
            all.height(),
            None,
            None,
            Some(hi.into()),
            None,
        )
        .map_err(|_| "Không mở được màn chọn vùng chụp.".to_string())?;
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            all.left,
            all.top,
            all.width(),
            all.height(),
            SWP_SHOWWINDOW,
        );
        let _ = SetForegroundWindow(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if !prev_fg.0.is_null() {
            let _ = SetForegroundWindow(prev_fg);
        }
    }

    let Some(picked_rect) = state.picked else {
        return Ok(None);
    };
    let Some((cw, ch, cropped)) = crop_shot(&state.shot, picked_rect) else {
        return Ok(None);
    };
    let item = save_captured_rgba(base_dir, cw, ch, &cropped)?;
    Ok(Some(item))
}

pub fn list_recent_screenshots(base_dir: &Path, limit: usize) -> Vec<ScreenshotItem> {
    let dir = screenshots_dir(base_dir);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf, u64)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            if !p.is_file() {
                return None;
            }
            let ext = p
                .extension()
                .map(|x| x.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if !matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
                return None;
            }
            let meta = e.metadata().ok()?;
            let mtime = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
            Some((mtime, p, meta.len()))
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));

    let _com_guard = ComMtaGuard::enter();
    let wic = wic_factory().ok();
    files
        .into_iter()
        .take(limit)
        .map(|(_, p, len)| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let path = p.to_string_lossy().to_string();
            let (w, h, thumb_b64) = if let Some(ref fac) = wic
                && let Ok((pw, ph, px)) = read_picture_pbgra(fac, &path, 1.0)
            {
                let b64 = make_thumb_data_url(fac, pw, ph, &px).unwrap_or_default();
                (pw, ph, b64)
            } else {
                (0, 0, String::new())
            };
            ScreenshotItem {
                name,
                path,
                size: crate::format_file_size(len),
                w,
                h,
                thumb_b64,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offered_targets_hide_already_matching_format_except_scale_and_720p() {
        let one_png = vec!["D:\\photo.png".to_string()];
        let png_targets = offered_targets(FileKind::Picture, &one_png);
        assert!(png_targets.contains(&ConvertTarget::Half));
        assert!(png_targets.contains(&ConvertTarget::Jpg));
        assert!(png_targets.contains(&ConvertTarget::Pdf));
        assert!(!png_targets.contains(&ConvertTarget::Png));

        let one_mp4 = vec!["D:\\clip.mp4".to_string()];
        let mp4_targets = offered_targets(FileKind::Video, &one_mp4);
        assert!(mp4_targets.contains(&ConvertTarget::Mp4Small));
        assert!(mp4_targets.contains(&ConvertTarget::Mp3));
        assert!(!mp4_targets.contains(&ConvertTarget::Mp4));
    }

    #[test]
    fn pdf_writer_builds_valid_xref_and_page_sizes() {
        assert_eq!(pdf_page_size((4000, 2000)), (842.0, 421.0));
        assert_eq!(pdf_page_size((100, 200)), (421.0, 842.0));
        let p = |b: u8| PdfImagePage {
            jpeg: vec![0xFF, 0xD8, b, 0xFF, 0xD9],
            size: (40, 20),
        };
        let pdf = write_images_pdf(&[p(1), p(2)]);
        assert!(pdf.starts_with(b"%PDF-1.4") && pdf.ends_with(b"%%EOF\n"));
        let needle = b"xref\n0 9\n";
        let xref_pos = pdf
            .windows(needle.len())
            .position(|w| w == needle)
            .expect("xref header");
        let entries = &pdf[xref_pos + needle.len() + 20..];
        for i in 0..8 {
            let off: usize = std::str::from_utf8(&entries[i * 20..i * 20 + 10])
                .unwrap()
                .parse()
                .unwrap();
            assert!(
                pdf[off..].starts_with(format!("{} 0 obj", i + 1).as_bytes()),
                "object {}",
                i + 1
            );
        }
    }

    #[test]
    fn dropfiles_bytes_encodes_wide_double_null_terminated_paths() {
        let bytes = dropfiles_bytes(&["C:\\a.txt".into()]);
        assert_eq!(u32::from_le_bytes(bytes[0..4].try_into().unwrap()), 20);
        assert_eq!(u32::from_le_bytes(bytes[16..20].try_into().unwrap()), 1);
        assert!(bytes.ends_with(&[0, 0, 0, 0]));
    }

    #[test]
    fn small_video_keeps_even_dimensions_and_proportional_bitrate() {
        assert_eq!(small_video_size(1920, 1080), (1280, 720));
        assert_eq!(small_video_size(640, 480), (640, 480));
        assert!(small_video_bitrate(8_000_000, (1920, 1080), (1280, 720)) < 4_000_000);
    }

    #[test]
    fn free_file_name_never_overwrites_existing_files() {
        let dir = Path::new("D:\\shots");
        let taken = |p: &Path| p == Path::new("D:\\shots\\a.png") || p == Path::new("D:\\shots\\a (2).png");
        assert_eq!(free_file_name(dir, "a", "png", taken), Path::new("D:\\shots\\a (3).png"));
    }

    #[test]
    fn convert_cancel_clear_guard_preserves_newer_token() {
        let t1 = Arc::new(AtomicBool::new(false));
        let t2 = Arc::new(AtomicBool::new(false));
        {
            let mut slot = ACTIVE_CONVERT_CANCEL.lock().unwrap();
            *slot = Some(t1.clone());
        }
        let guard1 = ActiveConvertClearGuard(t1.clone());
        {
            let mut slot = ACTIVE_CONVERT_CANCEL.lock().unwrap();
            *slot = Some(t2.clone());
        }
        drop(guard1);
        let cur = ACTIVE_CONVERT_CANCEL.lock().unwrap().clone();
        assert!(cur.as_ref().is_some_and(|c| Arc::ptr_eq(c, &t2)));
        drop(ActiveConvertClearGuard(t2));
        assert!(ACTIVE_CONVERT_CANCEL.lock().unwrap().is_none());
    }
}
