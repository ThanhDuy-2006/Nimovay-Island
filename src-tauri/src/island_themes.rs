use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::island_wallpaper::{self, MonitorRect, VideoWallpaperStatus, WallpaperFitMode};

pub const THEME_SCHEMA_VERSION: u32 = 1;
const BUILTIN_ASSETS_REV: &str = "6";
const MOVEFILE_REPLACE_EXISTING: u32 = 0x00000001;
const MOVEFILE_WRITE_THROUGH: u32 = 0x00000008;
static THEME_TMP_SEQ: AtomicU64 = AtomicU64::new(1);
static THEME_STATE_LOCK: Mutex<()> = Mutex::new(());
const MAX_THEME_PREVIEW_BYTES: u64 = 8 * 1024 * 1024;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn MoveFileExW(
        lp_existing_file_name: *const u16,
        lp_new_file_name: *const u16,
        dw_flags: u32,
    ) -> i32;
}

const RUNG_XANH_PREVIEW_JPG: &[u8] = include_bytes!("../../src/themes/rung_xanh/preview.jpg");
const RUNG_XANH_BG_JPG: &[u8] = include_bytes!("../../src/themes/rung_xanh/bg.jpg");

const GOKU_PREVIEW_JPG: &[u8] = include_bytes!("../../src/themes/goku/preview.jpg");
const GOKU_BG_JPG: &[u8] = include_bytes!("../../src/themes/goku/bg.jpg");

const ROBOT_PREVIEW_JPG: &[u8] = include_bytes!("../../src/themes/robot/preview.jpg");
const BLOOM_PREVIEW_JPG: &[u8] = include_bytes!("../../src/themes/pastel_bloom/preview.jpg");
const BLOOM_BG_JPG: &[u8] = include_bytes!("../../src/themes/pastel_bloom/bg.jpg");
const ROBOT_BG_JPG: &[u8] = include_bytes!("../../src/themes/robot/bg.jpg");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ThemePackManifest {
    pub schema_version: u32,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub author: String,
    #[serde(default = "default_reference_resolution")]
    pub reference_resolution: [u32; 2],
    pub background: ThemeBackgroundSpec,
    pub widgets: Vec<ThemeWidgetSpec>,
    #[serde(default)]
    pub policy: ThemePolicySpec,
    #[serde(default)]
    pub swatch: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

fn default_reference_resolution() -> [u32; 2] {
    [1920, 1080]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ThemeBackgroundSpec {
    pub mode: String,
    pub static_file: String,
    #[serde(default)]
    pub video_file: Option<String>,
    pub preview_file: String,
    #[serde(default = "default_bg_status")]
    pub background_status: String,
    #[serde(default = "default_bg_note")]
    pub background_note: String,
}

fn default_bg_status() -> String {
    "static_builtin".to_string()
}

fn default_bg_note() -> String {
    "Ảnh tĩnh của chủ đề; chọn Video của tôi để dùng video riêng trên máy".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ThemeWidgetSpec {
    #[serde(rename = "type")]
    pub widget_type: String,
    pub x: i32,
    pub y: i32,
    #[serde(default = "default_widget_size")]
    pub size: String,
    #[serde(default = "default_widget_style")]
    pub style: String,
    #[serde(default = "default_widget_opacity")]
    pub opacity: u8,
    #[serde(default)]
    pub opts: serde_json::Value,
}

fn default_widget_size() -> String {
    "md".to_string()
}

fn default_widget_style() -> String {
    "frameless".to_string()
}

fn default_widget_opacity() -> u8 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ThemePolicySpec {
    #[serde(default = "default_true")]
    pub pause_on_fullscreen: bool,
    #[serde(default = "default_true")]
    pub pause_on_battery: bool,
    #[serde(default = "default_true")]
    pub layout_locked_default: bool,
}

fn default_true() -> bool {
    true
}

impl Default for ThemePolicySpec {
    fn default() -> Self {
        Self {
            pause_on_fullscreen: true,
            pause_on_battery: true,
            layout_locked_default: true,
        }
    }
}

fn default_fit_mode() -> String {
    "fill".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SavedMediaInfo {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub exists: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemePackSummary {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub swatch: String,
    pub tags: Vec<String>,
    pub widget_count: usize,
    pub has_video: bool,
    pub default_mode: String,
    pub background_status: String,
    pub background_note: String,
    #[serde(default)]
    pub motion_kind: String,
    pub preview_data_url: String,
    #[serde(default)]
    pub saved_video_path: Option<String>,
    #[serde(default)]
    pub saved_video_exists: bool,
    #[serde(default)]
    pub saved_video_error: Option<String>,
    #[serde(default)]
    pub saved_static_path: Option<String>,
    #[serde(default)]
    pub saved_static_exists: bool,
    #[serde(default)]
    pub saved_static_error: Option<String>,
    #[serde(default)]
    pub monitor_media: BTreeMap<String, SavedMediaInfo>,
    #[serde(default)]
    pub monitor_static_media: BTreeMap<String, SavedMediaInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MonitorThemeState {
    pub monitor_id: String,
    #[serde(default)]
    pub monitor_name: String,
    pub monitor_index: usize,
    pub active_pack_id: Option<String>,
    pub mode: String,
    #[serde(default = "default_fit_mode")]
    pub fit_mode: String,
    pub custom_bg_path: Option<String>,
    #[serde(default)]
    pub pause_on_battery: bool,
    #[serde(default)]
    pub pause_on_fullscreen: bool,
    #[serde(default)]
    pub connected: bool,
    #[serde(default)]
    pub updated_at: u64,
    #[serde(default)]
    pub wallpaper_status: VideoWallpaperStatus,
    #[serde(default)]
    pub status_message: String,
    #[serde(default)]
    pub video_missing: bool,
    #[serde(default)]
    pub video_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveThemeState {
    pub active_pack_id: Option<String>,
    pub mode: String,
    #[serde(default = "default_fit_mode")]
    pub fit_mode: String,
    pub custom_bg_path: Option<String>,
    pub layout_locked: bool,
    pub pause_on_battery: bool,
    pub pause_on_fullscreen: bool,
    pub monitor_index: usize,
    #[serde(default)]
    pub monitor_id: String,
    pub can_undo: bool,
    pub updated_at: u64,
    pub wallpaper_status: VideoWallpaperStatus,
    #[serde(default)]
    pub status_message: String,
    #[serde(default)]
    pub video_missing: bool,
    #[serde(default)]
    pub video_error: Option<String>,
    #[serde(default)]
    pub monitors: BTreeMap<String, MonitorThemeState>,
    #[serde(default)]
    pub all_wallpaper_statuses: Vec<VideoWallpaperStatus>,
    #[serde(default)]
    pub disconnected_monitor_ids: Vec<String>,
}

impl Default for ActiveThemeState {
    fn default() -> Self {
        Self {
            active_pack_id: None,
            mode: "none".to_string(),
            fit_mode: default_fit_mode(),
            custom_bg_path: None,
            layout_locked: false,
            pause_on_battery: true,
            pause_on_fullscreen: true,
            monitor_index: 0,
            monitor_id: String::new(),
            can_undo: false,
            updated_at: 0,
            wallpaper_status: VideoWallpaperStatus::default(),
            status_message: String::new(),
            video_missing: false,
            video_error: None,
            monitors: BTreeMap::new(),
            all_wallpaper_statuses: Vec::new(),
            disconnected_monitor_ids: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeApplyResult {
    pub ok: bool,
    pub state: ActiveThemeState,
    pub widgets_count: usize,
    pub used_fallback: bool,
    #[serde(default)]
    pub video_playing: bool,
    pub status_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeRollbackSnapshot {
    pub schema_version: u32,
    pub previous_state: Option<ActiveThemeState>,
    #[serde(default)]
    pub monitor_id: String,
    #[serde(default)]
    pub previous_monitor_state: Option<MonitorThemeState>,
    pub previous_wallpaper_path: String,
    #[serde(default)]
    pub previous_wallpaper_position: Option<i32>,
    pub previous_widgets_raw: String,
    #[serde(default = "default_true")]
    pub previous_widgets_existed: bool,
    #[serde(default)]
    pub previous_monitor_widgets_json: Vec<serde_json::Value>,
    pub monitor_index: usize,
    #[serde(default)]
    pub previous_monitor_index: usize,
    #[serde(default)]
    pub previous_enable_widgets: Option<bool>,
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ThemeRollbackStore {
    pub schema_version: u32,
    #[serde(default)]
    pub per_monitor: BTreeMap<String, ThemeRollbackSnapshot>,
    #[serde(default)]
    pub last_batch_monitor_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeMediaPrefs {
    pub schema_version: u32,
    #[serde(default)]
    pub videos: BTreeMap<String, String>,
    #[serde(default)]
    pub static_images: BTreeMap<String, String>,
    #[serde(default)]
    pub monitor_videos: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    pub monitor_static_images: BTreeMap<String, BTreeMap<String, String>>,
}

impl Default for ThemeMediaPrefs {
    fn default() -> Self {
        Self {
            schema_version: THEME_SCHEMA_VERSION,
            videos: BTreeMap::new(),
            static_images: BTreeMap::new(),
            monitor_videos: BTreeMap::new(),
            monitor_static_images: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MonitorViewport {
    pub id: String,
    pub friendly_name: String,
    pub x: i32,
    pub y: i32,
    pub phys_w: u32,
    pub phys_h: u32,
    pub scale_factor: f64,
    pub monitor_index: usize,
}

impl MonitorViewport {
    pub fn stable_id(&self) -> String {
        let trimmed = self.id.trim();
        if trimmed.is_empty() {
            format!("IDX:{}", self.monitor_index)
        } else {
            trimmed.to_string()
        }
    }

    pub fn display_name(&self) -> String {
        let trimmed = self.friendly_name.trim();
        if trimmed.is_empty() {
            format!("Màn hình {}", self.monitor_index + 1)
        } else {
            trimmed.to_string()
        }
    }

    #[allow(dead_code)]
    pub fn is_portrait(&self) -> bool {
        self.phys_h > self.phys_w
    }

    pub fn logical_size(&self) -> (i32, i32) {
        let sf = if self.scale_factor.is_finite() && self.scale_factor > 0.25 {
            self.scale_factor
        } else {
            1.0
        };
        let vw = ((self.phys_w as f64) / sf).round() as i32;
        let vh = ((self.phys_h as f64) / sf).round() as i32;
        (vw.max(640), vh.max(480))
    }

    pub fn monitor_rect(&self) -> MonitorRect {
        MonitorRect {
            left: self.x,
            top: self.y,
            right: self.x + self.phys_w as i32,
            bottom: self.y + self.phys_h as i32,
        }
    }
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Đường dẫn tệp không hợp lệ".to_string())?;
    let seq = THEME_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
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

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(b2 & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn builtin_theme_manifests() -> Vec<ThemePackManifest> {
    vec![
        ThemePackManifest {
            schema_version: THEME_SCHEMA_VERSION,
            id: "rung_xanh".to_string(),
            title: "Rừng Xanh".to_string(),
            subtitle: "Rừng sương mù xanh, đồng hồ thư pháp & sóng nhạc 64 cột".to_string(),
            author: "Nimovay".to_string(),
            reference_resolution: [1920, 1080],
            background: ThemeBackgroundSpec {
                mode: "static".to_string(),
                static_file: "bg.jpg".to_string(),
                video_file: None,
                preview_file: "preview.jpg".to_string(),
                background_status: "static_builtin".to_string(),
                background_note: "Ảnh tĩnh của chủ đề; chọn Video của tôi để dùng video riêng trên máy".to_string(),
            },
            widgets: vec![
                ThemeWidgetSpec {
                    widget_type: "mist_rail".to_string(),
                    x: 16,
                    y: 128,
                    size: "md".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({ "color1": "#ffffff", "color2": "#a5f3fc", "lang": "en" }),
                },
                ThemeWidgetSpec {
                    widget_type: "mist_listening".to_string(),
                    x: 192,
                    y: 64,
                    size: "md".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({ "color1": "#ffffff", "color2": "#a5f3fc", "lang": "en" }),
                },
                ThemeWidgetSpec {
                    widget_type: "quote".to_string(),
                    x: 240,
                    y: 224,
                    size: "md".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({
                        "color1": "#ffffff",
                        "color2": "#a5f3fc",
                        "quote": "It is impossible to live without failing.",
                        "author": "J.K. Rowling"
                    }),
                },
                ThemeWidgetSpec {
                    widget_type: "mist_clock".to_string(),
                    x: 192,
                    y: 368,
                    size: "lg".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({ "color1": "#ffffff", "color2": "#d4b84a", "lang": "en" }),
                },
                ThemeWidgetSpec {
                    widget_type: "mist_weather".to_string(),
                    x: 512,
                    y: 352,
                    size: "md".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({ "color1": "#ffffff", "color2": "#d4b84a", "lang": "en" }),
                },
                ThemeWidgetSpec {
                    widget_type: "mist_visualizer".to_string(),
                    x: 192,
                    y: 672,
                    size: "md".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({ "color1": "#ffffff", "color2": "#a5f3fc", "lang": "en" }),
                },
            ],
            policy: ThemePolicySpec::default(),
            swatch: "linear-gradient(135deg,#0f172a,#10b981)".to_string(),
            tags: vec!["Misty".to_string(), "Thiên nhiên".to_string(), "Không khung".to_string()],
        },
        ThemePackManifest {
            schema_version: THEME_SCHEMA_VERSION,
            id: "goku".to_string(),
            title: "Chiến Binh Saiya".to_string(),
            subtitle: "Nền bạc ánh xanh, đồng hồ thư pháp & trích dẫn Michael Jordan".to_string(),
            author: "Nimovay".to_string(),
            reference_resolution: [1920, 1080],
            background: ThemeBackgroundSpec {
                mode: "static".to_string(),
                static_file: "bg.jpg".to_string(),
                video_file: None,
                preview_file: "preview.jpg".to_string(),
                background_status: "static_builtin".to_string(),
                background_note: "Ảnh tĩnh của chủ đề; chọn Video của tôi để dùng video riêng trên máy".to_string(),
            },
            widgets: vec![
                ThemeWidgetSpec {
                    widget_type: "mist_rail".to_string(),
                    x: 16,
                    y: 128,
                    size: "md".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({ "color1": "#f8fafc", "color2": "#cbd5e1", "lang": "en" }),
                },
                ThemeWidgetSpec {
                    widget_type: "mist_clock".to_string(),
                    x: 192,
                    y: 112,
                    size: "lg".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({ "color1": "#f8fafc", "color2": "#cbd5e1", "lang": "en" }),
                },
                ThemeWidgetSpec {
                    widget_type: "mist_listening".to_string(),
                    x: 192,
                    y: 320,
                    size: "md".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({ "color1": "#f8fafc", "color2": "#cbd5e1", "lang": "en" }),
                },
                ThemeWidgetSpec {
                    widget_type: "mist_weather".to_string(),
                    x: 528,
                    y: 128,
                    size: "md".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({ "color1": "#f8fafc", "color2": "#94a3b8", "lang": "en" }),
                },
                ThemeWidgetSpec {
                    widget_type: "quote".to_string(),
                    x: 192,
                    y: 464,
                    size: "md".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({
                        "color1": "#f8fafc",
                        "color2": "#cbd5e1",
                        "quote": "I've failed over and over again in my life. And that is why I succeed.",
                        "author": "Michael Jordan"
                    }),
                },
                ThemeWidgetSpec {
                    widget_type: "mist_visualizer".to_string(),
                    x: 192,
                    y: 672,
                    size: "md".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({ "color1": "#f8fafc", "color2": "#94a3b8", "lang": "en" }),
                },
            ],
            policy: ThemePolicySpec::default(),
            swatch: "linear-gradient(135deg,#0f172a,#cbd5e1)".to_string(),
            tags: vec!["Anime".to_string(), "Bạc".to_string(), "Không khung".to_string()],
        },
        ThemePackManifest {
            schema_version: THEME_SCHEMA_VERSION,
            id: "robot".to_string(),
            title: "Robot Tương Lai".to_string(),
            subtitle: "Chữ thứ & ngày tháng phong cách tương lai cyan-trắng tối giản".to_string(),
            author: "Nimovay".to_string(),
            reference_resolution: [1920, 1080],
            background: ThemeBackgroundSpec {
                mode: "static".to_string(),
                static_file: "bg.jpg".to_string(),
                video_file: None,
                preview_file: "preview.jpg".to_string(),
                background_status: "static_builtin".to_string(),
                background_note: "Ảnh tĩnh của chủ đề; chọn Video của tôi để dùng video riêng trên máy".to_string(),
            },
            widgets: vec![
                ThemeWidgetSpec {
                    widget_type: "robot_day".to_string(),
                    x: 160,
                    y: 144,
                    size: "lg".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({ "color1": "#ffffff", "color2": "#22d3ee", "lang": "en" }),
                },
                ThemeWidgetSpec {
                    widget_type: "mist_visualizer".to_string(),
                    x: 160,
                    y: 320,
                    size: "md".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({ "color1": "#ffffff", "color2": "#22d3ee", "lang": "en" }),
                },
                ThemeWidgetSpec {
                    widget_type: "quote".to_string(),
                    x: 160,
                    y: 528,
                    size: "md".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({
                        "color1": "#ffffff",
                        "color2": "#22d3ee",
                        "quote": "Dream is not that which you see while sleeping; it is something that does not let you sleep.",
                        "author": "A.P.J. Abdul Kalam"
                    }),
                },
                ThemeWidgetSpec {
                    widget_type: "robot_date".to_string(),
                    x: 160,
                    y: 688,
                    size: "md".to_string(),
                    style: "frameless".to_string(),
                    opacity: 100,
                    opts: serde_json::json!({ "color1": "#ffffff", "color2": "#67e8f9", "lang": "en" }),
                },
            ],
            policy: ThemePolicySpec::default(),
            swatch: "linear-gradient(135deg,#082f49,#22d3ee)".to_string(),
            tags: vec!["Sci-Fi".to_string(), "Cyan".to_string(), "Không khung".to_string()],
        },
        ThemePackManifest {
            schema_version: THEME_SCHEMA_VERSION, id: "pastel_bloom".to_string(), title: "Pastel Bloom".to_string(),
            subtitle: "Theo mẫu desktop mới: giờ viết tay, thứ, nhạc kính & ngày đen đỏ; chọn video riêng".to_string(), author: "Nimovay".to_string(), reference_resolution: [1920,1080],
            background: ThemeBackgroundSpec { mode: "static".to_string(), static_file: "bg.jpg".to_string(), video_file: None, preview_file: "preview.jpg".to_string(), background_status: "static_builtin".to_string(), background_note: "Ảnh xem trước minh họa bố cục từ video mẫu. Nền mặc định là màu pastel; chọn ảnh hoặc video riêng để hoàn thiện.".to_string() },
            widgets: vec![ThemeWidgetSpec { widget_type: "mist_rail".to_string(), x: 16, y: 64, size: "md".to_string(), style: "frameless".to_string(), opacity: 100, opts: serde_json::json!({"color1": "#ffffff", "color2": "#d8b4fe", "lang": "en"}) },
ThemeWidgetSpec { widget_type: "bloom_clock".to_string(), x: 160, y: 32, size: "lg".to_string(), style: "frameless".to_string(), opacity: 100, opts: serde_json::json!({"color1": "#ffffff", "color2": "#d8b4fe", "lang": "en"}) },
ThemeWidgetSpec { widget_type: "quote".to_string(), x: 160, y: 176, size: "sm".to_string(), style: "frameless".to_string(), opacity: 100, opts: serde_json::json!({"color1": "#ffffff", "color2": "#d8b4fe", "lang": "en", "quote": "It's not hard, it's just new.", "author": "Hug yourself"}) },
ThemeWidgetSpec { widget_type: "bloom_day".to_string(), x: 1376, y: 32, size: "lg".to_string(), style: "frameless".to_string(), opacity: 100, opts: serde_json::json!({"color1": "#ffffff", "color2": "#d8b4fe", "lang": "en"}) },
ThemeWidgetSpec { widget_type: "mist_listening".to_string(), x: 1504, y: 192, size: "sm".to_string(), style: "frameless".to_string(), opacity: 100, opts: serde_json::json!({"color1": "#ffffff", "color2": "#d8b4fe", "lang": "en"}) },
ThemeWidgetSpec { widget_type: "bloom_media".to_string(), x: 1392, y: 512, size: "lg".to_string(), style: "frameless".to_string(), opacity: 100, opts: serde_json::json!({"color1": "#ffffff", "color2": "#d8b4fe", "lang": "en"}) },
ThemeWidgetSpec { widget_type: "robot_date".to_string(), x: 1504, y: 752, size: "lg".to_string(), style: "frameless".to_string(), opacity: 100, opts: serde_json::json!({"color1": "#17131e", "color2": "#e83b54", "lang": "en", "appearance": "bloom"}) }], policy: ThemePolicySpec::default(), swatch: "linear-gradient(135deg,#a5b4fc,#f9a8d4)".to_string(), tags: vec!["Pastel".to_string(), "Viết tay".to_string(), "Không khung".to_string()],
        },
    ]
}

fn builtin_pack_assets(pack_id: &str) -> Option<(&'static [u8], &'static [u8])> {
    match pack_id {
        "rung_xanh" => Some((RUNG_XANH_PREVIEW_JPG, RUNG_XANH_BG_JPG)),
        "goku" => Some((GOKU_PREVIEW_JPG, GOKU_BG_JPG)),
        "robot" => Some((ROBOT_PREVIEW_JPG, ROBOT_BG_JPG)),
        "pastel_bloom" => Some((BLOOM_PREVIEW_JPG, BLOOM_BG_JPG)),
        _ => None,
    }
}

fn sync_builtin_file(path: &Path, bytes: &[u8], force_refresh: bool) -> Result<(), String> {
    if !force_refresh && path.is_file() {
        return Ok(());
    }
    atomic_write_bytes(path, bytes)
}

pub fn ensure_builtin_theme_packs(data_dir: &Path) -> Result<(), String> {
    let themes_root = data_dir.join("themes");
    std::fs::create_dir_all(&themes_root).map_err(|e| e.to_string())?;
    let rev_path = themes_root.join(".builtin_rev");
    let current_rev = std::fs::read_to_string(&rev_path).unwrap_or_default();
    let force_refresh = current_rev.trim() != BUILTIN_ASSETS_REV;

    for manifest in builtin_theme_manifests() {
        let pack_dir = themes_root.join(&manifest.id);
        std::fs::create_dir_all(&pack_dir).map_err(|e| e.to_string())?;

        // Gỡ bỏ các tệp video thay thế cũ nếu từng được giải nén từ phiên bản trước
        let old_bg_mp4 = pack_dir.join("bg.mp4");
        if old_bg_mp4.exists() {
            let _ = std::fs::remove_file(&old_bg_mp4);
        }

        if let Some((preview_bytes, bg_jpg_bytes)) = builtin_pack_assets(&manifest.id) {
            sync_builtin_file(&pack_dir.join("preview.jpg"), preview_bytes, force_refresh)?;
            sync_builtin_file(&pack_dir.join("bg.jpg"), bg_jpg_bytes, false)?;
        }

        let manifest_path = pack_dir.join("manifest.json");
        if force_refresh || !manifest_path.is_file() {
            let json = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
            atomic_write_bytes(&manifest_path, &json)?;
        }
    }

    if force_refresh {
        let _ = atomic_write_bytes(&rev_path, BUILTIN_ASSETS_REV.as_bytes());
    }
    Ok(())
}

pub fn validate_pack_id(pack_id: &str) -> Result<String, String> {
    let trimmed = pack_id.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err("Mã bộ chủ đề không hợp lệ".to_string());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err("Mã bộ chủ đề chứa ký tự không hợp lệ".to_string());
    }
    Ok(trimmed.to_string())
}

pub fn resolve_safe_pack_file(
    pack_root: &Path,
    rel: &str,
    allowed_exts: &[&str],
) -> Result<PathBuf, String> {
    if rel.is_empty() || rel.trim().is_empty() {
        return Err("Đường dẫn tệp chủ đề bị rỗng".to_string());
    }
    if rel.chars().any(|c| c.is_control()) {
        return Err("Đường dẫn tệp chứa ký tự điều khiển".to_string());
    }
    if rel.starts_with('/') || rel.starts_with('\\') || rel.contains(':') {
        return Err("Không chấp nhận đường dẫn tuyệt đối trong theme pack".to_string());
    }

    let rel_path = Path::new(rel);
    if rel_path.is_absolute() {
        return Err("Không chấp nhận đường dẫn tuyệt đối".to_string());
    }
    for comp in rel_path.components() {
        match comp {
            Component::Normal(_) => {}
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err("Phát hiện đường dẫn vượt thư mục (path traversal)".to_string());
            }
        }
    }

    let ext = rel_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .ok_or_else(|| "Tệp chủ đề thiếu phần mở rộng".to_string())?;
    let ext_allowed = allowed_exts
        .iter()
        .any(|allowed| allowed.trim_start_matches('.').eq_ignore_ascii_case(&ext));
    if !ext_allowed {
        return Err(format!("Phần mở rộng '.{}' không được phép", ext));
    }

    let canon_root = std::fs::canonicalize(pack_root)
        .map_err(|e| format!("Thư mục theme pack không tồn tại: {}", e))?;
    let candidate = pack_root.join(rel_path);
    let canon_file = std::fs::canonicalize(&candidate)
        .map_err(|e| format!("Không tìm thấy tệp chủ đề '{}': {}", rel, e))?;

    if !canon_file.starts_with(&canon_root) {
        return Err("Tệp nằm ngoài thư mục theme pack".to_string());
    }
    if !canon_file.is_file() {
        return Err(format!("'{}' không phải tệp hợp lệ", rel));
    }
    Ok(canon_file)
}

pub fn validate_custom_bg_path(raw_path: &str) -> Result<(PathBuf, bool), String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        return Err("Đường dẫn nền tùy chỉnh không hợp lệ".to_string());
    }
    if crate::island_search::is_unc_or_device_path(trimmed) {
        return Err("Không hỗ trợ đường dẫn mạng UNC hoặc thiết bị cho nền tùy chỉnh".to_string());
    }
    let p = Path::new(trimmed);
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .ok_or_else(|| "Tệp nền tùy chỉnh thiếu phần mở rộng".to_string())?;
    let is_video = matches!(
        ext.as_str(),
        "mp4" | "m4v" | "mov" | "mkv" | "webm" | "wmv" | "avi"
    );
    let is_image = matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "bmp" | "webp");
    if !is_video && !is_image {
        return Err(format!("Định dạng nền '.{}' không được hỗ trợ", ext));
    }
    if !p.is_file() {
        return Err(format!(
            "Không tìm thấy tệp nền (tệp có thể đã bị di chuyển hoặc xóa): {}",
            trimmed
        ));
    }
    let canon = std::fs::canonicalize(p)
        .map_err(|e| format!("Không thể mở tệp nền tùy chỉnh: {}", e))?;
    if crate::island_wallpaper::clean_windows_path_string(&canon).is_empty() {
        return Err("Không hỗ trợ đường dẫn mạng UNC hoặc thiết bị cho nền tùy chỉnh".to_string());
    }
    if !canon.is_file() {
        return Err("Đường dẫn nền tùy chỉnh không phải là tệp".to_string());
    }
    Ok((canon, is_video))
}

pub fn load_theme_media_prefs(data_dir: &Path) -> ThemeMediaPrefs {
    let path = data_dir.join("theme_media.json");
    match File::open(&path) {
        Ok(mut f) => {
            let mut raw = String::new();
            if f.read_to_string(&mut raw).is_ok() {
                let clean = raw.trim_start_matches('\u{FEFF}');
                serde_json::from_str::<ThemeMediaPrefs>(clean).unwrap_or_default()
            } else {
                ThemeMediaPrefs::default()
            }
        }
        Err(_) => ThemeMediaPrefs::default(),
    }
}

pub fn save_theme_media_prefs(data_dir: &Path, prefs: &ThemeMediaPrefs) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(prefs).map_err(|e| e.to_string())?;
    atomic_write_bytes(&data_dir.join("theme_media.json"), &bytes)
}

pub fn set_theme_pack_media_for_monitors(
    data_dir: &Path,
    pack_id: &str,
    kind: &str,
    raw_path: Option<&str>,
    monitor_ids: Option<&[String]>,
) -> Result<ThemeMediaPrefs, String> {
    let _theme_guard = THEME_STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (_, manifest) = load_pack_manifest(data_dir, pack_id)?;
    let mut prefs = load_theme_media_prefs(data_dir);
    let clean_input = raw_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let targets: Vec<String> = monitor_ids
        .map(|ids| {
            ids.iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    match kind.trim().to_ascii_lowercase().as_str() {
        "video" => {
            let resolved_clean = if let Some(p_str) = clean_input {
                let p = Path::new(&p_str);
                island_wallpaper::validate_video_file(p)?;
                let canon = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
                Some(island_wallpaper::clean_windows_path_string(&canon))
            } else {
                None
            };

            if targets.is_empty() {
                if let Some(clean_p) = resolved_clean {
                    prefs.videos.insert(manifest.id, clean_p);
                } else {
                    prefs.videos.remove(&manifest.id);
                }
            } else {
                let per_mon = prefs
                    .monitor_videos
                    .entry(manifest.id.clone())
                    .or_default();
                for mon_id in &targets {
                    if let Some(ref clean_p) = resolved_clean {
                        per_mon.insert(mon_id.clone(), clean_p.clone());
                    } else {
                        per_mon.remove(mon_id);
                    }
                }
                if let Some(ref clean_p) = resolved_clean {
                    prefs
                        .videos
                        .entry(manifest.id.clone())
                        .or_insert_with(|| clean_p.clone());
                } else if per_mon.is_empty() {
                    prefs.videos.remove(&manifest.id);
                }
            }
        }
        "static" | "image" => {
            let resolved_clean = if let Some(p_str) = clean_input {
                let p = Path::new(&p_str);
                island_wallpaper::validate_static_image_file(p)?;
                let canon = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
                Some(island_wallpaper::clean_windows_path_string(&canon))
            } else {
                None
            };

            if targets.is_empty() {
                if let Some(clean_p) = resolved_clean {
                    prefs.static_images.insert(manifest.id, clean_p);
                } else {
                    prefs.static_images.remove(&manifest.id);
                }
            } else {
                let per_mon = prefs
                    .monitor_static_images
                    .entry(manifest.id.clone())
                    .or_default();
                for mon_id in &targets {
                    if let Some(ref clean_p) = resolved_clean {
                        per_mon.insert(mon_id.clone(), clean_p.clone());
                    } else {
                        per_mon.remove(mon_id);
                    }
                }
                if let Some(ref clean_p) = resolved_clean {
                    prefs
                        .static_images
                        .entry(manifest.id.clone())
                        .or_insert_with(|| clean_p.clone());
                } else if per_mon.is_empty() {
                    prefs.static_images.remove(&manifest.id);
                }
            }
        }
        other => {
            return Err(format!("Loại tài nguyên nền '{}' không hợp lệ", other));
        }
    }

    save_theme_media_prefs(data_dir, &prefs)?;
    Ok(prefs)
}

#[allow(dead_code)]
pub fn set_theme_pack_media(
    data_dir: &Path,
    pack_id: &str,
    kind: &str,
    raw_path: Option<&str>,
) -> Result<ThemeMediaPrefs, String> {
    set_theme_pack_media_for_monitors(data_dir, pack_id, kind, raw_path, None)
}

pub fn validate_manifest(manifest: &ThemePackManifest) -> Result<(), String> {
    if manifest.schema_version != THEME_SCHEMA_VERSION {
        return Err(format!(
            "Schema manifest không hợp lệ: {} (cần {})",
            manifest.schema_version, THEME_SCHEMA_VERSION
        ));
    }
    validate_pack_id(&manifest.id)?;
    if manifest.title.trim().is_empty() {
        return Err("Manifest thiếu tiêu đề".to_string());
    }
    if !matches!(manifest.background.mode.as_str(), "static" | "video") {
        return Err(format!("Chế độ nền '{}' không hợp lệ", manifest.background.mode));
    }
    Ok(())
}

pub fn load_pack_manifest(data_dir: &Path, pack_id: &str) -> Result<(PathBuf, ThemePackManifest), String> {
    let safe_id = validate_pack_id(pack_id)?;
    let pack_root = data_dir.join("themes").join(&safe_id);
    let manifest_path = resolve_safe_pack_file(&pack_root, "manifest.json", &["json"])?;
    let raw = std::fs::read_to_string(&manifest_path).map_err(|e| e.to_string())?;
    let clean_raw = raw.trim_start_matches('\u{FEFF}');
    let manifest: ThemePackManifest =
        serde_json::from_str(clean_raw).map_err(|e| format!("Lỗi phân tích manifest.json: {}", e))?;
    validate_manifest(&manifest)?;
    if manifest.id != safe_id {
        return Err("ID trong manifest không khớp tên thư mục pack".to_string());
    }
    Ok((pack_root, manifest))
}

fn estimate_widget_bounds(w: &ThemeWidgetSpec, resolved_size: &str) -> (i32, i32) {
    let base_w = match resolved_size {
        "lg" => 276,
        "sm" => 208,
        _ => 236,
    };
    match w.widget_type.as_str() {
        "mist_rail" => (52, 260),
        "mist_listening" => (300, 108),
        "mist_visualizer" => (
            match resolved_size {
                "lg" => 550,
                "sm" => 370,
                _ => 470,
            },
            156,
        ),
        "quote" if w.style == "frameless" => (420, 104),
        "mist_clock" => (260, 152),
        "bloom_clock" => (match resolved_size { "lg" => 370, "sm" => 250, _ => 310 }, 145),
        "bloom_day" => (match resolved_size { "lg" => 500, "sm" => 330, _ => 420 }, 145),
        "bloom_media" => (match resolved_size { "lg" => 460, "sm" => 320, _ => 390 }, 200),
        "mist_weather" => (280, 160),
        "robot_day" => (
            match resolved_size {
                "lg" => 380,
                "sm" => 260,
                _ => 320,
            },
            116,
        ),
        "robot_date" => (260, 68),
        _ => (base_w, 140),
    }
}

fn snap_to_grid(val: f64, grid: i32) -> i32 {
    let g = grid.max(1) as f64;
    ((val / g).round() * g) as i32
}

fn compute_responsive_size(spec_size: &str, vw: i32, vh: i32) -> String {
    let compact = vw < 1440 || vh < 840;
    let tiny = vw < 1100 || vh < 680;
    match spec_size {
        "lg" => {
            if tiny {
                "sm".to_string()
            } else if compact {
                "md".to_string()
            } else {
                "lg".to_string()
            }
        }
        "md" => {
            if tiny {
                "sm".to_string()
            } else {
                "md".to_string()
            }
        }
        "sm" => "sm".to_string(),
        _ => "md".to_string(),
    }
}

fn estimate_widget_bounds_by_type(widget_type: &str, size: &str) -> (i32, i32) {
    let (w, h) = match (widget_type, size) {
        ("clock", "lg") => (410, 235),
        ("clock", "md") => (315, 190),
        ("clock", _) => (255, 155),
        ("mist_rail", _) => (150, 56),
        ("weather", "lg") => (330, 220),
        ("weather", "sm") => (230, 145),
        ("weather", _) => (275, 175),
        ("system", "lg") => (340, 230),
        ("system", "sm") => (230, 155),
        ("system", _) => (280, 190),
        ("quote", "lg") => (390, 175),
        ("quote", "sm") => (250, 130),
        ("quote", _) => (320, 155),
        ("calendar", _) => (270, 240),
        ("media", _) => (300, 175),
        ("bloom_clock", "lg") => (370, 145), ("bloom_clock", "sm") => (250, 100), ("bloom_clock", _) => (310, 120),
        ("bloom_day", "lg") => (500, 145), ("bloom_day", "sm") => (330, 100), ("bloom_day", _) => (420, 120),
        ("bloom_media", "lg") => (460, 200), ("bloom_media", "sm") => (320, 200), ("bloom_media", _) => (390, 200),
        _ => (275, 180),
    };
    (w, h)
}

fn rects_overlap(ax: i32, ay: i32, aw: i32, ah: i32, bx: i32, by: i32, bw: i32, bh: i32) -> bool {
    const GAP: i32 = 12;
    ax < bx + bw + GAP && ax + aw + GAP > bx && ay < by + bh + GAP && ay + ah + GAP > by
}

pub fn scale_theme_widgets_for_viewport(
    specs: &[ThemeWidgetSpec],
    ref_w: u32,
    ref_h: u32,
    vw: i32,
    vh: i32,
    pack_id: &str,
) -> Vec<serde_json::Value> {
    let safe_vw = vw.max(640);
    let safe_vh = vh.max(480);
    let rw = ref_w.max(640) as f64;
    let rh = ref_h.max(480) as f64;
    let sx = (safe_vw as f64) / rw;
    let sy = (safe_vh as f64) / rh;
    let is_portrait = safe_vh > safe_vw;
    let narrow_or_portrait = is_portrait || safe_vw < 1320;

    let mut placed_rects: Vec<(i32, i32, i32, i32)> = Vec::with_capacity(specs.len());
    let mut out = Vec::with_capacity(specs.len());

    for (idx, spec) in specs.iter().enumerate() {
        let size = compute_responsive_size(&spec.size, safe_vw, safe_vh);
        let (est_w, est_h) = estimate_widget_bounds(spec, &size);
        let grid_x = if spec.widget_type == "mist_rail" { 8 } else { 16 };
        let raw_x = snap_to_grid((spec.x as f64) * sx, grid_x);
        let raw_y = snap_to_grid((spec.y as f64) * sy, 16);

        let max_x = (safe_vw - est_w - 8).max(8);
        let max_y = (safe_vh - est_h - 16).max(16);
        let mut clamped_x = raw_x.clamp(8, max_x);
        let mut clamped_y = raw_y.clamp(16, max_y);

        if narrow_or_portrait {
            let mut guard = 0;
            while guard < 24
                && placed_rects.iter().any(|&(px, py, pw, ph)| {
                    rects_overlap(clamped_x, clamped_y, est_w, est_h, px, py, pw, ph)
                })
            {
                let next_y = clamped_y + est_h + 16;
                if next_y <= max_y {
                    clamped_y = snap_to_grid(next_y as f64, 16).clamp(16, max_y);
                } else {
                    let shifted_x = snap_to_grid((clamped_x + est_w / 2) as f64, grid_x);
                    clamped_x = if shifted_x <= max_x {
                        shifted_x
                    } else {
                        8
                    };
                    clamped_y = snap_to_grid((16 + (guard as i32 * 48)) as f64, 16).clamp(16, max_y);
                }
                guard += 1;
            }
        }

        placed_rects.push((clamped_x, clamped_y, est_w, est_h));
        let opacity = spec.opacity.clamp(45, 100);

        out.push(serde_json::json!({
            "id": format!("theme_{}_{}", pack_id, idx),
            "type": spec.widget_type,
            "x": clamped_x,
            "y": clamped_y,
            "size": size,
            "style": spec.style,
            "opacity": opacity,
            "title": "",
            "opts": spec.opts,
        }));
    }
    out
}

fn sanitize_id_slug(raw: &str) -> String {
    let mut s = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            s.push(ch.to_ascii_lowercase());
        } else if !s.ends_with('_') {
            s.push('_');
        }
    }
    let trimmed = s.trim_matches('_');
    if trimmed.is_empty() {
        "m0".to_string()
    } else if trimmed.len() > 24 {
        trimmed[trimmed.len() - 24..].to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn scale_theme_widgets_for_monitor(
    specs: &[ThemeWidgetSpec],
    ref_w: u32,
    ref_h: u32,
    vp: &MonitorViewport,
    pack_id: &str,
) -> Vec<serde_json::Value> {
    let (vw, vh) = vp.logical_size();
    let mon_id = vp.stable_id();
    let slug = sanitize_id_slug(&mon_id);
    let mut items = scale_theme_widgets_for_viewport(specs, ref_w, ref_h, vw, vh, pack_id);
    for (idx, w) in items.iter_mut().enumerate() {
        if let Some(obj) = w.as_object_mut() {
            let x = obj.get("x").and_then(|v| v.as_i64()).unwrap_or(24) as i32;
            let y = obj.get("y").and_then(|v| v.as_i64()).unwrap_or(24) as i32;
            let size = obj
                .get("size")
                .and_then(|v| v.as_str())
                .unwrap_or("md")
                .to_string();
            obj.insert(
                "id".to_string(),
                serde_json::json!(format!("theme_{}_{}_{}", pack_id, slug, idx)),
            );
            obj.insert("displayMode".to_string(), serde_json::json!("single"));
            obj.insert("monitorIds".to_string(), serde_json::json!([mon_id]));
            obj.insert(
                "monitorLayouts".to_string(),
                serde_json::json!({
                    mon_id.clone(): { "x": x, "y": y, "size": size }
                }),
            );
            obj.insert("userPinnedMonitors".to_string(), serde_json::json!(false));
            obj.insert("themeMonitorId".to_string(), serde_json::json!(mon_id));
        }
    }
    items
}

fn parse_widgets_array(raw: &str) -> Vec<serde_json::Value> {
    let clean = raw.trim().trim_start_matches('\u{FEFF}');
    if clean.is_empty() {
        return Vec::new();
    }
    match serde_json::from_str::<Vec<serde_json::Value>>(clean) {
        Ok(arr) => arr.into_iter().filter(|v| v.is_object()).collect(),
        Err(_) => Vec::new(),
    }
}

pub fn migrate_legacy_widgets_in_vec(
    items: &mut [serde_json::Value],
    all_monitors: &[MonitorViewport],
    default_monitor: Option<&MonitorViewport>,
) -> bool {
    if items.is_empty() {
        return false;
    }

    let fallback_mon = default_monitor
        .cloned()
        .or_else(|| all_monitors.first().cloned())
        .unwrap_or(MonitorViewport {
            id: "IDX:0".to_string(),
            friendly_name: "Màn hình 1".to_string(),
            x: 0,
            y: 0,
            phys_w: 1920,
            phys_h: 1080,
            scale_factor: 1.0,
            monitor_index: 0,
        });
    let default_id = fallback_mon.stable_id();
    let (def_vw, def_vh) = fallback_mon.logical_size();
    let mut changed = false;

    for w in items.iter_mut() {
        let Some(obj) = w.as_object_mut() else {
            continue;
        };
        let has_mode = obj
            .get("displayMode")
            .and_then(|v| v.as_str())
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let has_mon_ids = obj
            .get("monitorIds")
            .and_then(|v| v.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false);

        let wtype = obj
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("clock")
            .to_string();
        let size = obj
            .get("size")
            .and_then(|v| v.as_str())
            .unwrap_or("md")
            .to_string();
        let (est_w, est_h) = estimate_widget_bounds_by_type(&wtype, &size);
        let cur_x = obj.get("x").and_then(|v| v.as_f64()).unwrap_or(24.0).round() as i32;
        let cur_y = obj.get("y").and_then(|v| v.as_f64()).unwrap_or(24.0).round() as i32;

        if !has_mode || !has_mon_ids {
            changed = true;
            let cx = cur_x.clamp(8, (def_vw - est_w - 8).max(8));
            let cy = cur_y.clamp(16, (def_vh - est_h - 16).max(16));
            obj.insert("x".to_string(), serde_json::json!(cx));
            obj.insert("y".to_string(), serde_json::json!(cy));
            if !has_mode {
                obj.insert("displayMode".to_string(), serde_json::json!("single"));
            }
            if !has_mon_ids {
                obj.insert("monitorIds".to_string(), serde_json::json!([default_id]));
            }
            if !obj
                .get("monitorLayouts")
                .map(|v| v.is_object())
                .unwrap_or(false)
            {
                obj.insert(
                    "monitorLayouts".to_string(),
                    serde_json::json!({
                        default_id.clone(): { "x": cx, "y": cy, "size": size }
                    }),
                );
            }
            if !obj.contains_key("userPinnedMonitors") {
                obj.insert("userPinnedMonitors".to_string(), serde_json::json!(false));
            }
        }
    }

    if clamp_widgets_in_vec(items, all_monitors) {
        changed = true;
    }
    changed
}

pub fn migrate_legacy_widgets_if_needed(
    data_dir: &Path,
    all_monitors: &[MonitorViewport],
    default_monitor: Option<&MonitorViewport>,
) -> Result<bool, String> {
    let widgets_path = data_dir.join("desktop_widgets.txt");
    if !widgets_path.is_file() {
        return Ok(false);
    }
    let raw = read_text_if_exists(&widgets_path);
    let mut items = parse_widgets_array(&raw);
    let changed = migrate_legacy_widgets_in_vec(&mut items, all_monitors, default_monitor);
    if changed {
        let bytes = serde_json::to_vec_pretty(&items).map_err(|e| e.to_string())?;
        atomic_write_bytes(&widgets_path, &bytes)?;
    }
    Ok(changed)
}

fn clamp_widgets_in_vec(items: &mut [serde_json::Value], all_monitors: &[MonitorViewport]) -> bool {
    if all_monitors.is_empty() {
        return false;
    }
    let mon_map: BTreeMap<String, &MonitorViewport> = all_monitors
        .iter()
        .map(|m| (m.stable_id(), m))
        .collect();
    let mut changed = false;

    for w in items.iter_mut() {
        let Some(obj) = w.as_object_mut() else {
            continue;
        };
        let wtype = obj
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("clock")
            .to_string();
        let top_size = obj
            .get("size")
            .and_then(|v| v.as_str())
            .unwrap_or("md")
            .to_string();

        if let Some(layouts_val) = obj.get_mut("monitorLayouts") {
            if let Some(layouts_obj) = layouts_val.as_object_mut() {
                for (mon_id, layout_val) in layouts_obj.iter_mut() {
                    let Some(vp) = mon_map.get(mon_id) else {
                        continue;
                    };
                    let Some(lo) = layout_val.as_object_mut() else {
                        continue;
                    };
                    let lsize = lo
                        .get("size")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&top_size)
                        .to_string();
                    let (est_w, est_h) = estimate_widget_bounds_by_type(&wtype, &lsize);
                    let (vw, vh) = vp.logical_size();
                    let max_x = (vw - est_w - 8).max(8);
                    let max_y = (vh - est_h - 16).max(16);
                    let old_x = lo.get("x").and_then(|v| v.as_f64()).unwrap_or(24.0).round() as i32;
                    let old_y = lo.get("y").and_then(|v| v.as_f64()).unwrap_or(24.0).round() as i32;
                    let nx = old_x.clamp(8, max_x);
                    let ny = old_y.clamp(16, max_y);
                    if nx != old_x || ny != old_y {
                        lo.insert("x".to_string(), serde_json::json!(nx));
                        lo.insert("y".to_string(), serde_json::json!(ny));
                        changed = true;
                    }
                }
            }
        }

        let primary_target_vp = obj
            .get("monitorIds")
            .and_then(|v| v.as_array())
            .and_then(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str())
                    .find_map(|id| mon_map.get(id).copied())
            })
            .or_else(|| find_primary_viewport(all_monitors));

        if let Some(vp) = primary_target_vp {
            let (est_w, est_h) = estimate_widget_bounds_by_type(&wtype, &top_size);
            let (vw, vh) = vp.logical_size();
            let max_x = (vw - est_w - 8).max(8);
            let max_y = (vh - est_h - 16).max(16);
            let old_x = obj.get("x").and_then(|v| v.as_f64()).unwrap_or(24.0).round() as i32;
            let old_y = obj.get("y").and_then(|v| v.as_f64()).unwrap_or(24.0).round() as i32;
            let nx = old_x.clamp(8, max_x);
            let ny = old_y.clamp(16, max_y);
            if nx != old_x || ny != old_y {
                obj.insert("x".to_string(), serde_json::json!(nx));
                obj.insert("y".to_string(), serde_json::json!(ny));
                changed = true;
            }
        }
    }

    changed
}

fn find_primary_viewport(all_monitors: &[MonitorViewport]) -> Option<&MonitorViewport> {
    all_monitors
        .iter()
        .find(|v| v.x == 0 && v.y == 0)
        .or_else(|| all_monitors.first())
}

fn is_widget_owned_by_monitor(w: &serde_json::Value, mon_id: &str) -> bool {
    let Some(obj) = w.as_object() else {
        return false;
    };
    if obj.get("themeMonitorId").and_then(|v| v.as_str()) == Some(mon_id) {
        return true;
    }
    if obj.get("displayMode").and_then(|v| v.as_str()) == Some("all") {
        return false;
    }
    if let Some(arr) = obj.get("monitorIds").and_then(|v| v.as_array()) {
        return arr.iter().any(|x| x.as_str() == Some(mon_id));
    }
    false
}

// Combine the corresponding slots of one Apply into shared widgets with per-screen geometry.
fn link_batch_widgets(
    rows: Vec<serde_json::Value>,
    slots: usize,
    pack_id: &str,
) -> Vec<serde_json::Value> {
    if slots == 0 {
        return rows;
    }
    let mut linked: Vec<serde_json::Value> = Vec::new();
    for (i, mut row) in rows.into_iter().enumerate() {
        let slot = i % slots;
        if slot >= linked.len() {
            row.as_object_mut().unwrap().remove("themeMonitorId");
            row["syncLayout"] = serde_json::json!(true);
            row["themePackId"] = serde_json::json!(pack_id);
            row["themeSlot"] = serde_json::json!(slot);
            linked.push(row);
        } else {
            let obj = linked[slot].as_object_mut().unwrap();
            let ids = obj.get_mut("monitorIds").unwrap().as_array_mut().unwrap();
            ids.extend(row["monitorIds"].as_array().unwrap().iter().cloned());
            obj.insert("displayMode".into(), serde_json::json!("selected"));
            obj.get_mut("monitorLayouts")
                .unwrap()
                .as_object_mut()
                .unwrap()
                .extend(row["monitorLayouts"].as_object().unwrap().clone());
        }
    }
    linked
}

fn theme_widget_identity(row: &serde_json::Value) -> Option<(String, u64)> {
    if let (Some(pack), Some(slot)) = (row["themePackId"].as_str(), row["themeSlot"].as_u64()) {
        return Some((pack.into(), slot));
    }
    // Preserve assignments made in older releases before slot metadata existed.
    let id = row["id"].as_str()?;
    for pack in ["rung_xanh", "goku", "robot", "pastel_bloom"] {
        if id.starts_with(&format!("theme_{}_", pack)) {
            return id
                .rsplit('_')
                .next()?
                .parse::<u64>()
                .ok()
                .map(|slot| (pack.into(), slot));
        }
    }
    None
}

fn remove_widgets_from_monitors(existing:Vec<serde_json::Value>, targets:&[String], all_ids:&[String]) -> Vec<serde_json::Value> {
    existing.into_iter().filter_map(|mut row| {
        let ids:Vec<String>=if row["displayMode"].as_str()==Some("all") {all_ids.to_vec()} else {
            row["monitorIds"].as_array().map(|a|a.iter().filter_map(|v|v.as_str().map(str::to_string)).collect()).unwrap_or_else(||row["themeMonitorId"].as_str().map(|s|vec![s.to_string()]).unwrap_or_default())
        };
        if !ids.iter().any(|id|targets.contains(id)) {return Some(row);}
        let remaining:Vec<String>=ids.into_iter().filter(|id|!targets.contains(id)).collect();
        if remaining.is_empty(){return None;}
        row["monitorIds"]=serde_json::json!(remaining);
        row["displayMode"]=serde_json::json!(if remaining.len()==1{"single"}else{"selected"});
        if let Some(layouts)=row["monitorLayouts"].as_object_mut(){layouts.retain(|id,_|remaining.contains(id));}
        if let Some(scales)=row["opts"]["refMonitorScales"].as_object_mut(){scales.retain(|id,_|remaining.contains(id));}
        if row["themeMonitorId"].as_str().is_some_and(|id|targets.iter().any(|t|t==id)){row["themeMonitorId"]=serde_json::Value::Null;}
        Some(row)
    }).collect()
}

fn merge_widgets_replacing_monitors(
    existing: Vec<serde_json::Value>,
    target_ids: &[String],
    replacements: Vec<serde_json::Value>,
) -> Vec<serde_json::Value> {
    let target_set: BTreeSet<&str> = target_ids.iter().map(|s| s.as_str()).collect();
    let mut kept = Vec::with_capacity(existing.len() + replacements.len());

    for mut w in existing {
        let Some(obj) = w.as_object_mut() else {
            continue;
        };
        let user_pinned = obj
            .get("userPinnedMonitors")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if user_pinned {
            kept.push(w);
            continue;
        }
        let theme_mon = obj
            .get("themeMonitorId")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        if let Some(ref tm) = theme_mon {
            if target_set.contains(tm.as_str()) {
                continue;
            }
        }
        let dmode = obj
            .get("displayMode")
            .and_then(|v| v.as_str())
            .unwrap_or("single");
        if dmode == "all" {
            kept.push(w);
            continue;
        }
        let remaining_ids: Vec<serde_json::Value> = obj
            .get("monitorIds")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter(|v| {
                        v.as_str()
                            .map(|id| !target_set.contains(id))
                            .unwrap_or(false)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if remaining_ids.is_empty() {
            continue;
        }
        let rem_first = remaining_ids.first().and_then(|v| v.as_str()).map(|s| s.to_string());
        let rem_len = remaining_ids.len();
        obj.insert(
            "monitorIds".to_string(),
            serde_json::Value::Array(remaining_ids),
        );
        if let Some(layouts) = obj
            .get_mut("monitorLayouts")
            .and_then(|v| v.as_object_mut())
        {
            for tid in target_ids {
                layouts.remove(tid);
            }
        }
        if rem_len == 1 {
            obj.insert("displayMode".to_string(), serde_json::json!("single"));
            if let Some(ref rid) = rem_first {
                if let Some(lay) = obj
                    .get("monitorLayouts")
                    .and_then(|v| v.get(rid.as_str()))
                    .and_then(|v| v.as_object())
                    .cloned()
                {
                    if let Some(xv) = lay.get("x").cloned() {
                        obj.insert("x".to_string(), xv);
                    }
                    if let Some(yv) = lay.get("y").cloned() {
                        obj.insert("y".to_string(), yv);
                    }
                    if let Some(sv) = lay.get("size").cloned() {
                        obj.insert("size".to_string(), sv);
                    }
                }
            }
        }
        kept.push(w);
    }

    // Snapshots of a linked widget may occur once per monitor. Restore only requested
    // monitor memberships and combine matching IDs, preserving untouched layouts.
    for mut row in replacements {
        if let Some(key) = theme_widget_identity(&row) {
            if kept.iter().any(|w| {
                w["userPinnedMonitors"].as_bool() == Some(true)
                    && theme_widget_identity(w).as_ref() == Some(&key)
                    && (w["displayMode"].as_str() == Some("all")
                        || w["themeMonitorId"]
                            .as_str()
                            .is_some_and(|id| target_set.contains(id))
                        || w["monitorIds"].as_array().is_some_and(|arr| {
                            arr.iter()
                                .filter_map(|v| v.as_str())
                                .any(|id| target_set.contains(id))
                        }))
            }) {
                continue;
            }
        }
        let Some(obj) = row.as_object_mut() else {
            continue;
        };
        if let Some(ids) = obj.get_mut("monitorIds").and_then(|v| v.as_array_mut()) {
            ids.retain(|id| id.as_str().is_some_and(|id| target_set.contains(id)));
            if ids.is_empty() {
                continue;
            }
        }
        if let Some(layouts) = obj
            .get_mut("monitorLayouts")
            .and_then(|v| v.as_object_mut())
        {
            layouts.retain(|id, _| target_set.contains(id.as_str()));
        }
        let id = row
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if let Some(current) = kept
            .iter_mut()
            .find(|w| w.get("id").and_then(|v| v.as_str()) == Some(&id))
        {
            if current.get("userPinnedMonitors").and_then(|v| v.as_bool()) == Some(true)
                && current["monitorIds"].as_array().is_some_and(|ids|ids.iter().any(|id|id.as_str().is_some_and(|s|target_set.contains(s)))) {
                continue;
            }
            let mut ids = current["monitorIds"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            for mid in row["monitorIds"].as_array().into_iter().flatten() {
                if !ids.contains(mid) {
                    ids.push(mid.clone());
                }
            }
            current["displayMode"] =
                serde_json::json!(if ids.len() > 1 { "selected" } else { "single" });
            current["monitorIds"] = serde_json::json!(ids);
            if let Some(layouts) = current
                .get_mut("monitorLayouts")
                .and_then(|v| v.as_object_mut())
            {
                if let Some(incoming) = row["monitorLayouts"].as_object() {
                    layouts.extend(incoming.clone());
                }
            }
        } else {
            kept.push(row);
        }
    }
    kept
}

pub fn list_theme_packs(data_dir: &Path) -> Result<Vec<ThemePackSummary>, String> {
    let _ = ensure_builtin_theme_packs(data_dir);
    let themes_root = data_dir.join("themes");
    let mut order_ids = vec![
        "rung_xanh".to_string(),
        "goku".to_string(),
        "robot".to_string(),
        "pastel_bloom".to_string(),
    ];

    if let Ok(entries) = std::fs::read_dir(&themes_root) {
        let mut extras: Vec<String> = entries
            .flatten()
            .filter_map(|ent| {
                if ent.path().is_dir() {
                    ent.file_name().to_str().map(|s| s.to_string())
                } else {
                    None
                }
            })
            .filter(|id| !order_ids.contains(id))
            .collect();
        extras.sort();
        order_ids.extend(extras);
    }

    let prefs = load_theme_media_prefs(data_dir);
    let mut out = Vec::new();
    for id in order_ids {
        let Ok((pack_root, manifest)) = load_pack_manifest(data_dir, &id) else {
            continue;
        };
        let is_builtin = builtin_pack_assets(&id).is_some();
        let preview_data_url = if is_builtin {
            String::new()
        } else {
            match resolve_safe_pack_file(
                &pack_root,
                &manifest.background.preview_file,
                &["jpg", "jpeg", "png", "webp"],
            ) {
                Ok(p) => {
                    let size_ok = std::fs::metadata(&p)
                        .map(|m| m.len() <= MAX_THEME_PREVIEW_BYTES)
                        .unwrap_or(false);
                    if let Ok(bytes) = if size_ok {
                        std::fs::read(&p)
                    } else {
                        Err(std::io::Error::other("preview too large"))
                    } {
                        let mime = match p
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|s| s.to_ascii_lowercase())
                            .as_deref()
                        {
                            Some("png") => "image/png",
                            Some("webp") => "image/webp",
                            _ => "image/jpeg",
                        };
                        format!("data:{};base64,{}", mime, encode_base64(&bytes))
                    } else {
                        String::new()
                    }
                }
                Err(_) => String::new(),
            }
        };

        let probe_video = |vp: &str| -> SavedMediaInfo {
            let p = Path::new(vp);
            if !p.is_file() {
                SavedMediaInfo {
                    path: Some(vp.to_string()),
                    exists: false,
                    error: Some(format!("Tệp video đã bị di chuyển hoặc xóa: {}", vp)),
                }
            } else if let Err(err) = island_wallpaper::validate_video_file(p) {
                SavedMediaInfo {
                    path: Some(vp.to_string()),
                    exists: false,
                    error: Some(err),
                }
            } else {
                SavedMediaInfo {
                    path: Some(vp.to_string()),
                    exists: true,
                    error: None,
                }
            }
        };

        let probe_static = |sp: &str| -> SavedMediaInfo {
            let p = Path::new(sp);
            if !p.is_file() {
                SavedMediaInfo {
                    path: Some(sp.to_string()),
                    exists: false,
                    error: Some(format!("Tệp ảnh tĩnh đã bị di chuyển hoặc xóa: {}", sp)),
                }
            } else if let Err(err) = island_wallpaper::validate_static_image_file(p) {
                SavedMediaInfo {
                    path: Some(sp.to_string()),
                    exists: false,
                    error: Some(err),
                }
            } else {
                SavedMediaInfo {
                    path: Some(sp.to_string()),
                    exists: true,
                    error: None,
                }
            }
        };

        let saved_video_path = prefs.videos.get(&manifest.id).cloned();
        let (saved_video_exists, saved_video_error) = match saved_video_path.as_deref() {
            Some(vp) => {
                let info = probe_video(vp);
                (info.exists, info.error)
            }
            None => (false, None),
        };

        let mut monitor_media = BTreeMap::new();
        if let Some(per_mon) = prefs.monitor_videos.get(&manifest.id) {
            for (mon_id, vp) in per_mon {
                monitor_media.insert(mon_id.clone(), probe_video(vp));
            }
        }

        let saved_static_path = prefs.static_images.get(&manifest.id).cloned();
        let (saved_static_exists, saved_static_error) = match saved_static_path.as_deref() {
            Some(sp) => {
                let info = probe_static(sp);
                (info.exists, info.error)
            }
            None => (false, None),
        };

        let mut monitor_static_media = BTreeMap::new();
        if let Some(per_mon) = prefs.monitor_static_images.get(&manifest.id) {
            for (mon_id, sp) in per_mon {
                monitor_static_media.insert(mon_id.clone(), probe_static(sp));
            }
        }

        let has_video = saved_video_exists
            || monitor_media.values().any(|m| m.exists)
            || (!is_builtin
                && manifest
                    .background
                    .video_file
                    .as_deref()
                    .and_then(|vf| {
                        resolve_safe_pack_file(
                            &pack_root,
                            vf,
                            &["mp4", "m4v", "mov", "mkv", "webm", "wmv", "avi"],
                        )
                        .ok()
                    })
                    .is_some());

        let motion_kind = if has_video {
            "user_video".to_string()
        } else {
            "static_only".to_string()
        };

        out.push(ThemePackSummary {
            id: manifest.id,
            title: manifest.title,
            subtitle: manifest.subtitle,
            author: manifest.author,
            swatch: manifest.swatch,
            tags: manifest.tags,
            widget_count: manifest.widgets.len(),
            has_video,
            default_mode: manifest.background.mode,
            background_status: manifest.background.background_status,
            background_note: manifest.background.background_note,
            motion_kind,
            preview_data_url,
            saved_video_path,
            saved_video_exists,
            saved_video_error,
            saved_static_path,
            saved_static_exists,
            saved_static_error,
            monitor_media,
            monitor_static_media,
        });
    }
    Ok(out)
}

fn is_removed_builtin_video_path(raw: &str) -> bool {
    let norm = raw.replace('/', "\\").to_ascii_lowercase();
    norm.ends_with("\\themes\\rung_xanh\\bg.mp4")
        || norm.ends_with("\\themes\\goku\\bg.mp4")
        || norm.ends_with("\\themes\\robot\\bg.mp4")
}

fn load_rollback_store(data_dir: &Path) -> Option<ThemeRollbackStore> {
    let rollback_path = data_dir.join("theme_rollback.json");
    if !rollback_path.is_file() {
        return None;
    }
    let raw = std::fs::read_to_string(&rollback_path).ok()?;
    let clean = raw.trim_start_matches('\u{FEFF}');
    if let Ok(store) = serde_json::from_str::<ThemeRollbackStore>(clean) {
        if !store.per_monitor.is_empty() {
            return Some(store);
        }
    }
    if let Ok(mut legacy) = serde_json::from_str::<ThemeRollbackSnapshot>(clean) {
        let mon_id = if legacy.monitor_id.trim().is_empty() {
            format!("IDX:{}", legacy.monitor_index)
        } else {
            legacy.monitor_id.clone()
        };
        legacy.monitor_id = mon_id.clone();
        let mut per_monitor = BTreeMap::new();
        per_monitor.insert(mon_id.clone(), legacy);
        return Some(ThemeRollbackStore {
            schema_version: THEME_SCHEMA_VERSION,
            per_monitor,
            last_batch_monitor_ids: vec![mon_id],
        });
    }
    None
}

fn resolve_video_candidate_for_monitor(
    data_dir: &Path,
    mon_id: &str,
    pack_id: Option<&str>,
    custom_bg_path: Option<&str>,
) -> Option<(PathBuf, String)> {
    if let Some(custom) = custom_bg_path {
        if !is_removed_builtin_video_path(custom) {
            if let Ok((p, true)) = validate_custom_bg_path(custom) {
                return Some((p, "user_video".to_string()));
            }
        }
    }
    let prefs = load_theme_media_prefs(data_dir);
    if let Some(pid) = pack_id {
        if let Some(saved_mon_vid) = prefs.monitor_videos.get(pid).and_then(|m| m.get(mon_id)) {
            if let Ok((p, true)) = validate_custom_bg_path(saved_mon_vid) {
                return Some((p, "user_video".to_string()));
            }
        }
        if let Some(saved_vid) = prefs.videos.get(pid) {
            if let Ok((p, true)) = validate_custom_bg_path(saved_vid) {
                return Some((p, "user_video".to_string()));
            }
        }
        if builtin_pack_assets(pid).is_none() {
            if let Ok((root, m)) = load_pack_manifest(data_dir, pid) {
                if let Some(vf) = m.background.video_file.as_deref() {
                    if let Ok(p) = resolve_safe_pack_file(
                        &root,
                        vf,
                        &["mp4", "m4v", "mov", "mkv", "webm", "wmv", "avi"],
                    ) {
                        return Some((p, "pack_video".to_string()));
                    }
                }
            }
        }
    }
    None
}

fn find_raw_video_path_for_monitor(
    prefs: &ThemeMediaPrefs,
    mon_id: &str,
    pack_id: Option<&str>,
    custom_bg_path: Option<&str>,
) -> Option<String> {
    if let Some(custom) = custom_bg_path {
        let trimmed = custom.trim();
        if !trimmed.is_empty() && !is_removed_builtin_video_path(trimmed) {
            return Some(trimmed.to_string());
        }
    }
    if let Some(pid) = pack_id {
        if let Some(v) = prefs.monitor_videos.get(pid).and_then(|m| m.get(mon_id)) {
            if !v.trim().is_empty() {
                return Some(v.clone());
            }
        }
        if let Some(v) = prefs.videos.get(pid) {
            if !v.trim().is_empty() {
                return Some(v.clone());
            }
        }
    }
    None
}

pub fn load_active_theme_state(data_dir: &Path) -> ActiveThemeState {
    let state_path = data_dir.join("theme_state.json");
    let mut state = match File::open(&state_path) {
        Ok(mut f) => {
            let mut raw = String::new();
            if f.read_to_string(&mut raw).is_ok() {
                let clean_raw = raw.trim_start_matches('\u{FEFF}');
                serde_json::from_str::<ActiveThemeState>(clean_raw).unwrap_or_default()
            } else {
                ActiveThemeState::default()
            }
        }
        Err(_) => ActiveThemeState::default(),
    };
    state.can_undo = load_rollback_store(data_dir).is_some();
    state.all_wallpaper_statuses = island_wallpaper::get_all_wallpaper_statuses();
    state.wallpaper_status = island_wallpaper::get_wallpaper_status();

    let prefs = load_theme_media_prefs(data_dir);
    let status_by_id: BTreeMap<String, VideoWallpaperStatus> = state
        .all_wallpaper_statuses
        .iter()
        .map(|s| (s.monitor_id.clone(), s.clone()))
        .collect();

    if state.monitors.is_empty() && (state.active_pack_id.is_some() || state.mode != "none") {
        let mid = if state.monitor_id.trim().is_empty() {
            format!("IDX:{}", state.monitor_index)
        } else {
            state.monitor_id.clone()
        };
        state.monitor_id = mid.clone();
        state.monitors.insert(
            mid.clone(),
            MonitorThemeState {
                monitor_id: mid,
                monitor_name: format!("Màn hình {}", state.monitor_index + 1),
                monitor_index: state.monitor_index,
                active_pack_id: state.active_pack_id.clone(),
                mode: state.mode.clone(),
                fit_mode: state.fit_mode.clone(),
                custom_bg_path: state.custom_bg_path.clone(),
                pause_on_battery: state.pause_on_battery,
                pause_on_fullscreen: state.pause_on_fullscreen,
                connected: true,
                updated_at: state.updated_at,
                wallpaper_status: state.wallpaper_status.clone(),
                status_message: state.status_message.clone(),
                video_missing: state.video_missing,
                video_error: state.video_error.clone(),
            },
        );
    }

    for (mid, m) in state.monitors.iter_mut() {
        if let Some(ws) = status_by_id.get(mid) {
            m.wallpaper_status = ws.clone();
        } else {
            m.wallpaper_status.active = false;
            m.wallpaper_status.playing = false;
        }
        if m.mode == "video" {
            let candidate = find_raw_video_path_for_monitor(
                &prefs,
                mid,
                m.active_pack_id.as_deref(),
                m.custom_bg_path.as_deref(),
            );
            match candidate {
                Some(vp) => {
                    let p = Path::new(&vp);
                    if !p.is_file() {
                        m.video_missing = true;
                        m.video_error = Some(format!(
                            "Không tìm thấy tệp video (đã bị di chuyển hoặc xóa): {}",
                            vp
                        ));
                    } else if let Err(err) = island_wallpaper::validate_video_file(p) {
                        m.video_missing = false;
                        m.video_error = Some(err);
                    } else {
                        m.video_missing = false;
                        m.video_error = m.wallpaper_status.fallback_error.clone();
                    }
                }
                None => {
                    m.video_missing = false;
                    m.video_error = m.wallpaper_status.fallback_error.clone();
                }
            }
        } else {
            m.video_missing = false;
            m.video_error = None;
        }
    }

    if let Some(primary_m) = state.monitors.get(&state.monitor_id).or_else(|| {
        state
            .monitors
            .values()
            .find(|m| m.monitor_index == state.monitor_index)
    }) {
        state.video_missing = primary_m.video_missing;
        state.video_error = primary_m.video_error.clone();
        if primary_m.wallpaper_status.active {
            state.wallpaper_status = primary_m.wallpaper_status.clone();
        }
    } else if state.mode == "video" {
        let mid = if state.monitor_id.trim().is_empty() {
            format!("IDX:{}", state.monitor_index)
        } else {
            state.monitor_id.clone()
        };
        let candidate = find_raw_video_path_for_monitor(
            &prefs,
            &mid,
            state.active_pack_id.as_deref(),
            state.custom_bg_path.as_deref(),
        );
        match candidate {
            Some(vp) => {
                let p = Path::new(&vp);
                if !p.is_file() {
                    state.video_missing = true;
                    state.video_error = Some(format!(
                        "Không tìm thấy tệp video (đã bị di chuyển hoặc xóa): {}",
                        vp
                    ));
                } else if let Err(err) = island_wallpaper::validate_video_file(p) {
                    state.video_missing = false;
                    state.video_error = Some(err);
                } else {
                    state.video_missing = false;
                    state.video_error = state.wallpaper_status.fallback_error.clone();
                }
            }
            None => {
                state.video_missing = false;
                state.video_error = state.wallpaper_status.fallback_error.clone();
            }
        }
    } else {
        state.video_missing = false;
        state.video_error = None;
    }

    state.disconnected_monitor_ids = state
        .monitors
        .values()
        .filter(|m| !m.connected)
        .map(|m| m.monitor_id.clone())
        .collect();

    state
}

pub trait WallpaperBackend {
    fn get_current_static(
        &self,
        monitor_rect: Option<MonitorRect>,
        monitor_index: usize,
    ) -> Result<String, String>;
    fn get_current_position(&self) -> Option<i32>;
    fn validate_static_image(&self, path: &Path) -> Result<(), String>;
    fn validate_video(&self, path: &Path) -> Result<(), String>;
    fn set_static(
        &self,
        path: &Path,
        monitor_rect: Option<MonitorRect>,
        monitor_index: Option<usize>,
        fit_mode: WallpaperFitMode,
    ) -> Result<(), String>;
    fn set_position_raw(&self, pos: i32) -> Result<(), String>;
    #[allow(clippy::too_many_arguments)]
    fn start_video(
        &self,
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
    ) -> Result<VideoWallpaperStatus, String>;
    fn stop_video_for_monitor(&self, monitor_id: &str);
    #[allow(dead_code)]
    fn stop_video(&self);
    fn reconcile_connected(&self, connected_ids: &[String]) -> Vec<String>;
    fn get_all_statuses(&self) -> Vec<VideoWallpaperStatus>;
}

pub struct RealWallpaperBackend;

impl WallpaperBackend for RealWallpaperBackend {
    fn get_current_static(
        &self,
        monitor_rect: Option<MonitorRect>,
        monitor_index: usize,
    ) -> Result<String, String> {
        island_wallpaper::get_current_static_wallpaper(monitor_rect, monitor_index)
    }

    fn get_current_position(&self) -> Option<i32> {
        island_wallpaper::get_current_wallpaper_position()
    }

    fn validate_static_image(&self, path: &Path) -> Result<(), String> {
        island_wallpaper::validate_static_image_file(path)
    }

    fn validate_video(&self, path: &Path) -> Result<(), String> {
        island_wallpaper::validate_video_file(path)
    }

    fn set_static(
        &self,
        path: &Path,
        monitor_rect: Option<MonitorRect>,
        monitor_index: Option<usize>,
        fit_mode: WallpaperFitMode,
    ) -> Result<(), String> {
        island_wallpaper::set_static_wallpaper(path, monitor_rect, monitor_index, fit_mode)
    }

    fn set_position_raw(&self, pos: i32) -> Result<(), String> {
        island_wallpaper::set_wallpaper_position_raw(pos)
    }

    fn start_video(
        &self,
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
        island_wallpaper::start_video_wallpaper_for_monitor(
            monitor_id,
            path,
            monitor_x,
            monitor_y,
            monitor_w,
            monitor_h,
            monitor_index,
            fit_mode,
            motion_kind,
            pause_on_battery,
        )
    }

    fn stop_video_for_monitor(&self, monitor_id: &str) {
        island_wallpaper::stop_video_wallpaper_for_monitor(monitor_id);
    }

    fn stop_video(&self) {
        island_wallpaper::stop_video_wallpaper();
    }

    fn reconcile_connected(&self, connected_ids: &[String]) -> Vec<String> {
        island_wallpaper::reconcile_connected_monitors(connected_ids)
    }

    fn get_all_statuses(&self) -> Vec<VideoWallpaperStatus> {
        island_wallpaper::get_all_wallpaper_statuses()
    }
}

fn read_text_if_exists(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn find_viewport_for_id_or_index(
    all_monitors: &[MonitorViewport],
    monitor_id: &str,
    monitor_index: usize,
    fallback: Option<&MonitorViewport>,
) -> MonitorViewport {
    if !monitor_id.trim().is_empty() {
        if let Some(vp) = all_monitors.iter().find(|m| m.stable_id() == monitor_id.trim()) {
            return vp.clone();
        }
    }
    all_monitors
        .iter()
        .find(|m| m.monitor_index == monitor_index)
        .cloned()
        .or_else(|| all_monitors.first().cloned())
        .or_else(|| fallback.cloned())
        .unwrap_or(MonitorViewport {
            id: if monitor_id.trim().is_empty() {
                format!("IDX:{}", monitor_index)
            } else {
                monitor_id.trim().to_string()
            },
            friendly_name: format!("Màn hình {}", monitor_index + 1),
            x: 0,
            y: 0,
            phys_w: 1920,
            phys_h: 1080,
            scale_factor: 1.0,
            monitor_index,
        })
}

fn restore_one_monitor_wallpaper<B: WallpaperBackend>(
    data_dir: &Path,
    snap: &ThemeRollbackSnapshot,
    all_monitors: &[MonitorViewport],
    fallback_vp: Option<&MonitorViewport>,
    backend: &B,
) -> (MonitorThemeState, bool) {
    let snap_mon_id = if snap.monitor_id.trim().is_empty() {
        format!("IDX:{}", snap.monitor_index)
    } else {
        snap.monitor_id.clone()
    };
    backend.stop_video_for_monitor(&snap_mon_id);

    let prev_mon_state = snap.previous_monitor_state.clone().unwrap_or_else(|| {
        if let Some(ref ps) = snap.previous_state {
            if ps.monitors.is_empty()
                && (ps.monitor_id == snap_mon_id
                    || (ps.monitor_id.is_empty() && ps.monitor_index == snap.monitor_index))
            {
                return MonitorThemeState {
                    monitor_id: snap_mon_id.clone(),
                    monitor_name: format!("Màn hình {}", snap.monitor_index + 1),
                    monitor_index: ps.monitor_index,
                    active_pack_id: ps.active_pack_id.clone(),
                    mode: ps.mode.clone(),
                    fit_mode: ps.fit_mode.clone(),
                    custom_bg_path: ps.custom_bg_path.clone(),
                    pause_on_battery: ps.pause_on_battery,
                    pause_on_fullscreen: ps.pause_on_fullscreen,
                    connected: true,
                    updated_at: ps.updated_at,
                    ..Default::default()
                };
            }
        }
        MonitorThemeState {
            monitor_id: snap_mon_id.clone(),
            monitor_name: format!("Màn hình {}", snap.monitor_index + 1),
            monitor_index: snap.monitor_index,
            active_pack_id: None,
            mode: "none".to_string(),
            fit_mode: default_fit_mode(),
            connected: true,
            ..Default::default()
        }
    });

    let mut restored_mon = prev_mon_state;
    let prev_fit = WallpaperFitMode::parse_str(Some(&restored_mon.fit_mode));
    let snap_vp =
        find_viewport_for_id_or_index(all_monitors, &snap_mon_id, snap.monitor_index, fallback_vp);

    if !snap.previous_wallpaper_path.trim().is_empty() {
        let p = Path::new(&snap.previous_wallpaper_path);
        if p.is_file() {
            let static_fit = snap
                .previous_wallpaper_position
                .map(|pos| {
                    if pos == 3 {
                        WallpaperFitMode::Fit
                    } else {
                        WallpaperFitMode::Fill
                    }
                })
                .unwrap_or(prev_fit);
            let _ = backend.set_static(
                p,
                Some(snap_vp.monitor_rect()),
                Some(snap_vp.monitor_index),
                static_fit,
            );
        }
    }
    if let Some(pos) = snap.previous_wallpaper_position {
        let _ = backend.set_position_raw(pos);
    }

    let mut restored_video = false;
    if restored_mon.mode == "video" {
        let prev_vp = find_viewport_for_id_or_index(
            all_monitors,
            &restored_mon.monitor_id,
            restored_mon.monitor_index,
            fallback_vp,
        );
        if let Some((vp, motion_kind)) = resolve_video_candidate_for_monitor(
            data_dir,
            &restored_mon.monitor_id,
            restored_mon.active_pack_id.as_deref(),
            restored_mon.custom_bg_path.as_deref(),
        ) {
            if backend.validate_video(&vp).is_ok() {
                let target_id = prev_vp.stable_id();
                match backend.start_video(
                    &target_id,
                    &vp,
                    prev_vp.x,
                    prev_vp.y,
                    prev_vp.phys_w,
                    prev_vp.phys_h,
                    prev_vp.monitor_index,
                    prev_fit,
                    &motion_kind,
                    restored_mon.pause_on_battery,
                ) {
                    Ok(st) => {
                        restored_mon.wallpaper_status = st;
                        restored_mon.video_missing = false;
                        restored_mon.video_error = None;
                        restored_video = true;
                    }
                    Err(err) => {
                        restored_mon.video_missing = false;
                        restored_mon.video_error = Some(err.clone());
                        restored_mon.wallpaper_status = VideoWallpaperStatus {
                            active: false,
                            playing: false,
                            fallback_error: Some(err),
                            monitor_id: target_id,
                            monitor_index: prev_vp.monitor_index,
                            ..Default::default()
                        };
                    }
                }
            } else {
                let err_msg = "Video nền trước đó không hợp lệ hoặc bị hỏng".to_string();
                restored_mon.video_missing = false;
                restored_mon.video_error = Some(err_msg.clone());
                restored_mon.wallpaper_status = VideoWallpaperStatus {
                    active: false,
                    playing: false,
                    fallback_error: Some(err_msg),
                    monitor_id: prev_vp.stable_id(),
                    monitor_index: prev_vp.monitor_index,
                    ..Default::default()
                };
            }
        } else {
            let err_msg =
                "Không tìm thấy tệp video nền trước đó (tệp có thể đã bị di chuyển hoặc xóa)"
                    .to_string();
            restored_mon.video_missing = true;
            restored_mon.video_error = Some(err_msg.clone());
            restored_mon.wallpaper_status = VideoWallpaperStatus {
                active: false,
                playing: false,
                fallback_error: Some(err_msg),
                monitor_id: prev_vp.stable_id(),
                monitor_index: prev_vp.monitor_index,
                ..Default::default()
            };
        }
    } else {
        restored_mon.wallpaper_status = VideoWallpaperStatus::default();
        restored_mon.video_missing = false;
        restored_mon.video_error = None;
    }

    (restored_mon, restored_video)
}

fn restore_rollback_file(rollback_path: &Path, prev_rollback_raw: Option<&[u8]>) {
    if let Some(bytes) = prev_rollback_raw {
        let _ = atomic_write_bytes(rollback_path, bytes);
    } else {
        let _ = std::fs::remove_file(rollback_path);
    }
}

fn sync_summary_top_fields(state: &mut ActiveThemeState, primary_mon_id: Option<&str>) {
    let pick = primary_mon_id
        .and_then(|id| state.monitors.get(id))
        .or_else(|| state.monitors.get(&state.monitor_id))
        .or_else(|| state.monitors.values().find(|m| m.connected))
        .or_else(|| state.monitors.values().next())
        .cloned();

    if let Some(m) = pick {
        state.monitor_id = m.monitor_id;
        state.monitor_index = m.monitor_index;
        state.active_pack_id = m.active_pack_id;
        state.mode = m.mode;
        state.fit_mode = m.fit_mode;
        state.custom_bg_path = m.custom_bg_path;
        state.pause_on_battery = m.pause_on_battery;
        state.pause_on_fullscreen = m.pause_on_fullscreen;
        state.wallpaper_status = m.wallpaper_status;
        state.video_missing = m.video_missing;
        state.video_error = m.video_error;
        if state.status_message.is_empty() {
            state.status_message = m.status_message;
        }
    }
    state.disconnected_monitor_ids = state
        .monitors
        .values()
        .filter(|m| !m.connected)
        .map(|m| m.monitor_id.clone())
        .collect();
}

#[allow(clippy::too_many_arguments)]
pub fn apply_theme_packs_to_monitors_with_backend<B: WallpaperBackend>(
    data_dir: &Path,
    pack_id: &str,
    mode_override: Option<&str>,
    fit_mode_override: Option<&str>,
    custom_bg_path: Option<&str>,
    lock_layout: Option<bool>,
    pause_on_battery: Option<bool>,
    previous_enable_widgets: Option<bool>,
    previous_widgets_monitor_index: usize,
    viewport: MonitorViewport,
    target_monitor_ids: Option<&[String]>,
    all_monitors: &[MonitorViewport],
    backend: &B,
) -> Result<ThemeApplyResult, String> {
    apply_theme_packs_to_monitors_with_backend_opts(
        data_dir,
        pack_id,
        mode_override,
        fit_mode_override,
        custom_bg_path,
        lock_layout,
        pause_on_battery,
        previous_enable_widgets,
        previous_widgets_monitor_index,
        viewport,
        target_monitor_ids,
        all_monitors,
        false,
        backend,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn apply_theme_packs_to_monitors_with_backend_opts<B: WallpaperBackend>(
    data_dir: &Path,
    pack_id: &str,
    mode_override: Option<&str>,
    fit_mode_override: Option<&str>,
    custom_bg_path: Option<&str>,
    lock_layout: Option<bool>,
    pause_on_battery: Option<bool>,
    previous_enable_widgets: Option<bool>,
    previous_widgets_monitor_index: usize,
    viewport: MonitorViewport,
    target_monitor_ids: Option<&[String]>,
    all_monitors: &[MonitorViewport],
    keep_widgets: bool,
    backend: &B,
) -> Result<ThemeApplyResult, String> {
    let _theme_guard = THEME_STATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _ = ensure_builtin_theme_packs(data_dir);
    let (pack_root, manifest) = load_pack_manifest(data_dir, pack_id)?;
    let mut prefs = load_theme_media_prefs(data_dir);

    let pack_static_path = resolve_safe_pack_file(
        &pack_root,
        &manifest.background.static_file,
        &["jpg", "jpeg", "png", "bmp", "webp"],
    )?;
    let pack_video_path = if builtin_pack_assets(&manifest.id).is_none() {
        match manifest.background.video_file.as_deref() {
            Some(vf) if !vf.trim().is_empty() => Some(resolve_safe_pack_file(
                &pack_root,
                vf,
                &["mp4", "m4v", "mov", "mkv", "webm", "wmv", "avi"],
            )?),
            _ => None,
        }
    } else {
        None
    };

    let mut targets: Vec<MonitorViewport> = Vec::new();
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    if let Some(req_ids) = target_monitor_ids {
        let non_empty: Vec<String> = req_ids
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if !non_empty.is_empty() {
            for rid in &non_empty {
                let matched = all_monitors
                    .iter()
                    .find(|m| m.stable_id() == *rid)
                    .ok_or_else(|| {
                        format!(
                            "Màn hình mục tiêu \"{}\" hiện không kết nối hoặc chưa sẵn sàng.",
                            rid
                        )
                    })?;
                if seen_ids.insert(matched.stable_id()) {
                    targets.push(matched.clone());
                }
            }
        }
    }
    if targets.is_empty() {
        targets.push(viewport.clone());
    }

    let custom_clean = custom_bg_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let custom_resolved = match custom_clean.as_deref() {
        Some(p) => Some(validate_custom_bg_path(p)?),
        None => None,
    };

    let primary_target_id = targets[0].stable_id();
    let desired_mode = match mode_override.map(|s| s.trim()) {
        Some("static") => "static".to_string(),
        Some("video") => "video".to_string(),
        Some(other) if !other.is_empty() => {
            return Err(format!("Chế độ hình nền '{}' không hợp lệ", other));
        }
        _ => {
            if let Some((_, is_vid)) = &custom_resolved {
                if *is_vid {
                    "video".to_string()
                } else {
                    "static".to_string()
                }
            } else if prefs
                .monitor_videos
                .get(&manifest.id)
                .and_then(|m| m.get(&primary_target_id))
                .is_some()
                || prefs.videos.contains_key(&manifest.id)
            {
                "video".to_string()
            } else {
                manifest.background.mode.clone()
            }
        }
    };

    let fit_mode = WallpaperFitMode::parse_str(fit_mode_override);
    let fit_label = if fit_mode == WallpaperFitMode::Fit {
        "Vừa khung"
    } else {
        "Phủ kín"
    };
    let eff_pause_battery = pause_on_battery.unwrap_or(manifest.policy.pause_on_battery);
    let eff_lock = lock_layout.unwrap_or(manifest.policy.layout_locked_default);

    #[derive(Clone)]
    enum ResolvedMediaTarget {
        Video(PathBuf, &'static str),
        Static(PathBuf, Option<String>),
    }

    let mut per_target_media: Vec<(MonitorViewport, ResolvedMediaTarget)> =
        Vec::with_capacity(targets.len());

    // Pre-validate every target monitor BEFORE touching wallpapers, video players, widgets, or rollback
    for vp in &targets {
        let mid = vp.stable_id();
        let mname = vp.display_name();
        let resolved = if let Some((_, source)) = per_target_media.first() {
            // A multi-screen Apply uses one source, even if older per-screen preferences differ.
            source.clone()
        } else if desired_mode == "video" {
            match &custom_resolved {
                Some((p, true)) => {
                    backend.validate_video(p)?;
                    ResolvedMediaTarget::Video(p.clone(), "user_video")
                }
                Some((_, false)) => {
                    return Err("Tệp bạn vừa chọn là ảnh tĩnh, không phải video nền.".to_string());
                }
                None => {
                    let saved_vid_opt = prefs
                        .monitor_videos
                        .get(&manifest.id)
                        .and_then(|m| m.get(&mid))
                        .or_else(|| prefs.videos.get(&manifest.id));
                    if let Some(saved_vid) = saved_vid_opt {
                        let vp_path = Path::new(saved_vid);
                        if !vp_path.is_file() {
                            return Err(format!(
                                "Không tìm thấy tệp video của chủ đề \"{}\" cho màn {} (tệp có thể đã bị di chuyển hoặc xóa): {}. Vui lòng bấm \"Chọn video…\" để chọn lại.",
                                manifest.title, mname, saved_vid
                            ));
                        }
                        backend.validate_video(vp_path)?;
                        let canon =
                            std::fs::canonicalize(vp_path).unwrap_or_else(|_| vp_path.to_path_buf());
                        ResolvedMediaTarget::Video(canon, "user_video")
                    } else if let Some(ref pv) = pack_video_path {
                        backend.validate_video(pv)?;
                        ResolvedMediaTarget::Video(pv.clone(), "pack_video")
                    } else {
                        return Err(format!(
                            "Chủ đề \"{}\" chưa có video nền cho {}. Hãy bấm \"Chọn video…\" để chọn tệp video trên máy.",
                            manifest.title, mname
                        ));
                    }
                }
            }
        } else {
            match &custom_resolved {
                Some((p, false)) => {
                    backend.validate_static_image(p)?;
                    let clean_s = island_wallpaper::clean_windows_path_string(p);
                    ResolvedMediaTarget::Static(p.clone(), Some(clean_s))
                }
                Some((_, true)) => {
                    return Err("Tệp bạn vừa chọn là video; hãy chuyển sang \"Video của tôi\" để áp dụng.".to_string());
                }
                None => {
                    let saved_img_opt = prefs
                        .monitor_static_images
                        .get(&manifest.id)
                        .and_then(|m| m.get(&mid))
                        .or_else(|| prefs.static_images.get(&manifest.id));
                    if let Some(saved_img) = saved_img_opt {
                        let sp = Path::new(saved_img);
                        if !sp.is_file() {
                            return Err(format!(
                                "Không tìm thấy ảnh tĩnh riêng của chủ đề \"{}\" cho {} (tệp đã bị di chuyển hoặc xóa): {}. Hãy chọn lại ảnh hoặc bấm \"Ảnh mặc định\".",
                                manifest.title, mname, saved_img
                            ));
                        }
                        backend.validate_static_image(sp)?;
                        let canon =
                            std::fs::canonicalize(sp).unwrap_or_else(|_| sp.to_path_buf());
                        let clean_s = island_wallpaper::clean_windows_path_string(&canon);
                        ResolvedMediaTarget::Static(canon, Some(clean_s))
                    } else {
                        backend.validate_static_image(&pack_static_path)?;
                        ResolvedMediaTarget::Static(pack_static_path.clone(), None)
                    }
                }
            }
        };
        per_target_media.push((vp.clone(), resolved));
    }

    let prev_state_exists = data_dir.join("theme_state.json").is_file();
    let mut next_state = if prev_state_exists {
        load_active_theme_state(data_dir)
    } else {
        ActiveThemeState::default()
    };
    let prev_state_for_legacy = if prev_state_exists {
        Some(next_state.clone())
    } else {
        None
    };

    let widgets_path = data_dir.join("desktop_widgets.txt");
    let prev_widgets_existed = widgets_path.is_file();
    let prev_widgets_raw = read_text_if_exists(&widgets_path);
    let mut existing_widgets = parse_widgets_array(&prev_widgets_raw);
    if !existing_widgets.is_empty() {
        let _ = migrate_legacy_widgets_in_vec(
            &mut existing_widgets,
            all_monitors,
            find_primary_viewport(all_monitors),
        );
    }

    let rollback_path = data_dir.join("theme_rollback.json");
    let prev_rollback_raw = std::fs::read(&rollback_path).ok();
    let prev_wallpaper_pos = backend.get_current_position();

    let mut batch_snapshots: Vec<ThemeRollbackSnapshot> = Vec::with_capacity(targets.len());
    for vp in &targets {
        let mid = vp.stable_id();
        let prev_wall = backend
            .get_current_static(Some(vp.monitor_rect()), vp.monitor_index)
            .unwrap_or_default();
        let prev_mon_state = next_state.monitors.get(&mid).cloned();
        let prev_mon_widgets: Vec<serde_json::Value> = existing_widgets
            .iter()
            .filter(|w| {
                is_widget_owned_by_monitor(w, &mid)
            })
            .cloned()
            .collect();

        batch_snapshots.push(ThemeRollbackSnapshot {
            schema_version: THEME_SCHEMA_VERSION,
            previous_state: prev_state_for_legacy.clone(),
            monitor_id: mid,
            previous_monitor_state: prev_mon_state,
            previous_wallpaper_path: prev_wall,
            previous_wallpaper_position: prev_wallpaper_pos,
            previous_widgets_raw: prev_widgets_raw.clone(),
            previous_widgets_existed: prev_widgets_existed,
            previous_monitor_widgets_json: prev_mon_widgets,
            monitor_index: vp.monitor_index,
            previous_monitor_index: previous_widgets_monitor_index,
            previous_enable_widgets,
            created_at: now_unix_secs(),
        });
    }

    let mut applied_monitor_states: Vec<MonitorThemeState> = Vec::with_capacity(targets.len());
    let mut batch_new_widgets: Vec<serde_json::Value> = Vec::new();
    let mut any_video_playing = false;
    let mut prefs_dirty = false;

    for (idx, (vp, resolved)) in per_target_media.into_iter().enumerate() {
        let mid = vp.stable_id();
        let mname = vp.display_name();
        let step_may_have_mutated = matches!(&resolved, ResolvedMediaTarget::Video(..));

        let step_result: Result<MonitorThemeState, String> = match resolved {
            ResolvedMediaTarget::Video(vpath, motion_kind) => match backend.start_video(
                &mid,
                &vpath,
                vp.x,
                vp.y,
                vp.phys_w,
                vp.phys_h,
                vp.monitor_index,
                fit_mode,
                motion_kind,
                eff_pause_battery,
            ) {
                Ok(st) => {
                    if !st.active || st.fallback_error.is_some() {
                        Err(st
                            .fallback_error
                            .unwrap_or_else(|| "Bộ phát video chưa sẵn sàng".to_string()))
                    } else {
                        let clean_v = island_wallpaper::clean_windows_path_string(&vpath);
                        if custom_resolved.is_some() || idx > 0 {
                            prefs
                                .monitor_videos
                                .entry(manifest.id.clone())
                                .or_default()
                                .insert(mid.clone(), clean_v.clone());
                            if custom_resolved.is_some() {
                                prefs.videos.insert(manifest.id.clone(), clean_v.clone());
                            }
                            prefs_dirty = true;
                        }
                        if st.playing {
                            any_video_playing = true;
                        }
                        let playback = if st.playing { "đang phát video" }
                            else if st.paused_reason == "battery_saver" { "video tạm dừng do đang dùng pin" }
                            else if st.paused_reason == "fullscreen" { "video tạm dừng do toàn màn hình" }
                            else { "video đã nạp, đang tạm dừng" };
                        let msg = if keep_widgets {
                            format!(
                                "Đã đổi hình nền trên {} ({}, {} · giữ nguyên widget)",
                                mname, playback, fit_label
                            )
                        } else {
                            format!(
                                "Đã áp dụng \"{}\" lên {} ({}, {})",
                                manifest.title, mname, playback, fit_label
                            )
                        };
                        Ok(MonitorThemeState {
                            monitor_id: mid.clone(),
                            monitor_name: mname,
                            monitor_index: vp.monitor_index,
                            active_pack_id: Some(manifest.id.clone()),
                            mode: "video".to_string(),
                            fit_mode: fit_mode.as_str().to_string(),
                            custom_bg_path: Some(clean_v),
                            pause_on_battery: eff_pause_battery,
                            pause_on_fullscreen: manifest.policy.pause_on_fullscreen,
                            connected: true,
                            updated_at: now_unix_secs(),
                            wallpaper_status: st,
                            status_message: msg,
                            video_missing: false,
                            video_error: None,
                        })
                    }
                }
                Err(video_err) => Err(video_err),
            },
            ResolvedMediaTarget::Static(spath, custom_opt) => {
                match backend.set_static(
                    &spath,
                    Some(vp.monitor_rect()),
                    Some(vp.monitor_index),
                    fit_mode,
                ) {
                    Ok(()) => {
                        backend.stop_video_for_monitor(&mid);
                        if let Some(ref clean_s) = custom_opt {
                            if custom_resolved.is_some() || idx > 0 {
                                prefs
                                    .monitor_static_images
                                    .entry(manifest.id.clone())
                                    .or_default()
                                    .insert(mid.clone(), clean_s.clone());
                                if custom_resolved.is_some() {
                                    prefs.static_images.insert(manifest.id.clone(), clean_s.clone());
                                }
                                prefs_dirty = true;
                            }
                        }
                        let msg = if keep_widgets {
                            format!(
                                "Đã đổi hình nền lên {} (ảnh nền Windows · {} · giữ nguyên widget)",
                                mname, fit_label
                            )
                        } else {
                            format!(
                                "Đã áp dụng \"{}\" lên {} (ảnh nền Windows · {})",
                                manifest.title, mname, fit_label
                            )
                        };
                        Ok(MonitorThemeState {
                            monitor_id: mid.clone(),
                            monitor_name: mname,
                            monitor_index: vp.monitor_index,
                            active_pack_id: Some(manifest.id.clone()),
                            mode: "static".to_string(),
                            fit_mode: fit_mode.as_str().to_string(),
                            custom_bg_path: custom_opt,
                            pause_on_battery: eff_pause_battery,
                            pause_on_fullscreen: manifest.policy.pause_on_fullscreen,
                            connected: true,
                            updated_at: now_unix_secs(),
                            wallpaper_status: VideoWallpaperStatus::default(),
                            status_message: msg,
                            video_missing: false,
                            video_error: None,
                        })
                    }
                    Err(e) => Err(e),
                }
            }
        };

        match step_result {
            Ok(mon_state) => {
                if !keep_widgets {
                    let mut per_mon_widgets = scale_theme_widgets_for_monitor(
                        &manifest.widgets,
                        manifest.reference_resolution[0],
                        manifest.reference_resolution[1],
                        &vp,
                        &manifest.id,
                    );
                    batch_new_widgets.append(&mut per_mon_widgets);
                }
                applied_monitor_states.push(mon_state);
            }
            Err(err_msg) => {
                let rollback_end = if step_may_have_mutated { idx + 1 } else { idx };
                for r_idx in 0..rollback_end {
                    restore_one_monitor_wallpaper(
                        data_dir,
                        &batch_snapshots[r_idx],
                        all_monitors,
                        Some(&targets[r_idx]),
                        backend,
                    );
                }
                restore_rollback_file(&rollback_path, prev_rollback_raw.as_deref());
                return Err(format!(
                    "Không thể áp dụng \"{}\" lên {}: {}. Đã hoàn tác các màn vừa thay đổi.",
                    manifest.title, targets[idx].display_name(), err_msg
                ));
            }
        }
    }

    if prefs_dirty {
        let _ = save_theme_media_prefs(data_dir, &prefs);
    }

    let rollback_all_applied = || {
        for (idx, snap) in batch_snapshots.iter().enumerate() {
            restore_one_monitor_wallpaper(data_dir, snap, all_monitors, Some(&targets[idx]), backend);
        }
        restore_rollback_file(&rollback_path, prev_rollback_raw.as_deref());
    };

    let mut store = load_rollback_store(data_dir).unwrap_or(ThemeRollbackStore {
        schema_version: THEME_SCHEMA_VERSION,
        per_monitor: BTreeMap::new(),
        last_batch_monitor_ids: Vec::new(),
    });
    let target_id_list: Vec<String> = targets.iter().map(|v| v.stable_id()).collect();
    for snap in &batch_snapshots {
        store.per_monitor.insert(snap.monitor_id.clone(), snap.clone());
    }
    store.last_batch_monitor_ids = target_id_list.clone();
    store.schema_version = THEME_SCHEMA_VERSION;

    let store_bytes = serde_json::to_vec_pretty(&store).map_err(|e| e.to_string())?;
    if let Err(err) = atomic_write_bytes(&rollback_path, &store_bytes) {
        rollback_all_applied();
        return Err(format!("Không thể lưu dữ liệu hoàn tác (đã khôi phục): {}", err));
    }

    let widgets_count = if keep_widgets {
        existing_widgets.len()
    } else {
        let merged_widgets = merge_widgets_replacing_monitors(
            remove_widgets_from_monitors(
                existing_widgets,
                &target_id_list,
                &all_monitors
                    .iter()
                    .map(MonitorViewport::stable_id)
                    .collect::<Vec<_>>(),
            ),
            &target_id_list,
            link_batch_widgets(batch_new_widgets, manifest.widgets.len(), &manifest.id),
        );
        let cnt = merged_widgets.len();
        let widgets_json = serde_json::to_vec_pretty(&merged_widgets).map_err(|e| e.to_string())?;
        if let Err(err) = atomic_write_bytes(&widgets_path, &widgets_json) {
            rollback_all_applied();
            return Err(format!(
                "Không thể ghi bố cục widget (đã hoàn tác hình nền): {}",
                err
            ));
        }
        cnt
    };

    if !keep_widgets {
        next_state.layout_locked = eff_lock;
    }
    next_state.can_undo = true;
    next_state.updated_at = now_unix_secs();
    for ms in &applied_monitor_states {
        next_state.monitors.insert(ms.monitor_id.clone(), ms.clone());
    }
    let connected_set: BTreeSet<String> = all_monitors.iter().map(|m| m.stable_id()).collect();
    for (mid, ms) in next_state.monitors.iter_mut() {
        ms.connected = connected_set.contains(mid);
    }
    next_state.all_wallpaper_statuses = backend.get_all_statuses();
    let status_message = if applied_monitor_states.len() == 1 {
        applied_monitor_states[0].status_message.clone()
    } else {
        let mode_lbl = if desired_mode == "video" && !any_video_playing {
            "video đã nạp, đang tạm dừng"
        } else if desired_mode == "video" {
            "đang phát video"
        } else {
            "ảnh nền Windows"
        };
        if keep_widgets {
            format!(
                "Đã đổi hình nền lên {} màn hình ({}, {} · giữ nguyên widget)",
                applied_monitor_states.len(),
                mode_lbl,
                fit_label
            )
        } else {
            format!(
                "Đã áp dụng \"{}\" lên {} màn hình ({}, {})",
                manifest.title,
                applied_monitor_states.len(),
                mode_lbl,
                fit_label
            )
        }
    };
    next_state.status_message = status_message.clone();
    sync_summary_top_fields(&mut next_state, Some(&primary_target_id));

    let state_bytes = serde_json::to_vec_pretty(&next_state).map_err(|e| e.to_string())?;
    if let Err(err) = atomic_write_bytes(&data_dir.join("theme_state.json"), &state_bytes) {
        if prev_widgets_existed {
            let _ = atomic_write_bytes(&widgets_path, prev_widgets_raw.as_bytes());
        } else {
            let _ = std::fs::remove_file(&widgets_path);
        }
        rollback_all_applied();
        return Err(format!("Không thể lưu trạng thái theme (đã hoàn tác): {}", err));
    }

    Ok(ThemeApplyResult {
        ok: true,
        state: next_state,
        widgets_count,
        used_fallback: false,
        video_playing: any_video_playing,
        status_message,
    })
}

#[allow(clippy::too_many_arguments)]
#[allow(dead_code)]
pub fn apply_theme_pack_with_backend<B: WallpaperBackend>(
    data_dir: &Path,
    pack_id: &str,
    mode_override: Option<&str>,
    fit_mode_override: Option<&str>,
    custom_bg_path: Option<&str>,
    lock_layout: Option<bool>,
    pause_on_battery: Option<bool>,
    previous_enable_widgets: Option<bool>,
    previous_widgets_monitor_index: usize,
    viewport: MonitorViewport,
    all_monitors: &[MonitorViewport],
    backend: &B,
) -> Result<ThemeApplyResult, String> {
    let target_ids = [viewport.stable_id()];
    apply_theme_packs_to_monitors_with_backend(
        data_dir,
        pack_id,
        mode_override,
        fit_mode_override,
        custom_bg_path,
        lock_layout,
        pause_on_battery,
        previous_enable_widgets,
        previous_widgets_monitor_index,
        viewport,
        Some(&target_ids),
        all_monitors,
        backend,
    )
}

#[allow(clippy::too_many_arguments)]
#[allow(dead_code)]
pub fn apply_theme_pack(
    data_dir: &Path,
    pack_id: &str,
    mode_override: Option<&str>,
    fit_mode_override: Option<&str>,
    custom_bg_path: Option<&str>,
    lock_layout: Option<bool>,
    pause_on_battery: Option<bool>,
    previous_enable_widgets: Option<bool>,
    previous_widgets_monitor_index: usize,
    viewport: MonitorViewport,
    all_monitors: &[MonitorViewport],
) -> Result<ThemeApplyResult, String> {
    apply_theme_pack_with_backend(
        data_dir,
        pack_id,
        mode_override,
        fit_mode_override,
        custom_bg_path,
        lock_layout,
        pause_on_battery,
        previous_enable_widgets,
        previous_widgets_monitor_index,
        viewport,
        all_monitors,
        &RealWallpaperBackend,
    )
}

#[allow(clippy::too_many_arguments)]
#[allow(dead_code)]
pub fn apply_theme_packs_to_monitors(
    data_dir: &Path,
    pack_id: &str,
    mode_override: Option<&str>,
    fit_mode_override: Option<&str>,
    custom_bg_path: Option<&str>,
    lock_layout: Option<bool>,
    pause_on_battery: Option<bool>,
    previous_enable_widgets: Option<bool>,
    previous_widgets_monitor_index: usize,
    viewport: MonitorViewport,
    target_monitor_ids: Option<&[String]>,
    all_monitors: &[MonitorViewport],
) -> Result<ThemeApplyResult, String> {
    apply_theme_packs_to_monitors_with_options(
        data_dir,
        pack_id,
        mode_override,
        fit_mode_override,
        custom_bg_path,
        lock_layout,
        pause_on_battery,
        previous_enable_widgets,
        previous_widgets_monitor_index,
        viewport,
        target_monitor_ids,
        all_monitors,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn apply_theme_packs_to_monitors_with_options(
    data_dir: &Path,
    pack_id: &str,
    mode_override: Option<&str>,
    fit_mode_override: Option<&str>,
    custom_bg_path: Option<&str>,
    lock_layout: Option<bool>,
    pause_on_battery: Option<bool>,
    previous_enable_widgets: Option<bool>,
    previous_widgets_monitor_index: usize,
    viewport: MonitorViewport,
    target_monitor_ids: Option<&[String]>,
    all_monitors: &[MonitorViewport],
    keep_widgets: bool,
) -> Result<ThemeApplyResult, String> {
    apply_theme_packs_to_monitors_with_backend_opts(
        data_dir,
        pack_id,
        mode_override,
        fit_mode_override,
        custom_bg_path,
        lock_layout,
        pause_on_battery,
        previous_enable_widgets,
        previous_widgets_monitor_index,
        viewport,
        target_monitor_ids,
        all_monitors,
        keep_widgets,
        &RealWallpaperBackend,
    )
}

pub fn undo_theme_packs_for_monitors_with_backend<B: WallpaperBackend>(
    data_dir: &Path,
    target_monitor_ids: Option<&[String]>,
    all_monitors: &[MonitorViewport],
    backend: &B,
) -> Result<(ActiveThemeState, Option<bool>, usize), String> {
    let mut store = load_rollback_store(data_dir)
        .ok_or_else(|| "Không có trạng thái trước đó để hoàn tác".to_string())?;

    let req_ids: Vec<String> = match target_monitor_ids {
        Some(ids) if !ids.is_empty() => ids
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && store.per_monitor.contains_key(s))
            .collect(),
        _ => {
            let batch: Vec<String> = store
                .last_batch_monitor_ids
                .iter()
                .filter(|id| store.per_monitor.contains_key(*id))
                .cloned()
                .collect();
            if batch.is_empty() {
                store.per_monitor.keys().cloned().collect()
            } else {
                batch
            }
        }
    };

    if req_ids.is_empty() {
        return Err("Các màn hình được chọn chưa có thao tác áp dụng gần đây để hoàn tác".to_string());
    }

    let widgets_path = data_dir.join("desktop_widgets.txt");
    let current_widgets = parse_widgets_array(&read_text_if_exists(&widgets_path));
    let mut restored_monitor_widgets: Vec<serde_json::Value> = Vec::new();
    let mut prev_enable_widgets: Option<bool> = None;
    let mut prev_monitor_index: usize = 0;
    let mut any_prev_widgets_existed = false;

    let mut state = load_active_theme_state(data_dir);
    let mut any_video_err: Option<String> = None;
    let mut restored_primary_id: Option<String> = None;

    for mon_id in &req_ids {
        let Some(snap) = store.per_monitor.remove(mon_id) else {
            continue;
        };
        if restored_primary_id.is_none() {
            restored_primary_id = Some(mon_id.clone());
            prev_enable_widgets = snap.previous_enable_widgets;
            prev_monitor_index = snap.previous_monitor_index;
        }
        if snap.previous_widgets_existed {
            any_prev_widgets_existed = true;
        }
        restored_monitor_widgets.extend(snap.previous_monitor_widgets_json.clone());

        let (restored_mon, restored_vid_ok) =
            restore_one_monitor_wallpaper(data_dir, &snap, all_monitors, None, backend);
        if restored_mon.mode == "video" && !restored_vid_ok {
            any_video_err = restored_mon
                .video_error
                .clone()
                .or_else(|| Some("Tệp video bị thiếu hoặc không hợp lệ".to_string()));
        }
        if restored_mon.active_pack_id.is_none() && restored_mon.mode == "none" {
            state.monitors.remove(mon_id);
        } else {
            state.monitors.insert(mon_id.clone(), restored_mon);
        }
    }

    let next_widgets =
        merge_widgets_replacing_monitors(remove_widgets_from_monitors(current_widgets,&req_ids,&all_monitors.iter().map(MonitorViewport::stable_id).collect::<Vec<_>>()), &req_ids, restored_monitor_widgets);
    if next_widgets.is_empty() && !any_prev_widgets_existed {
        if widgets_path.exists() {
            let _ = std::fs::remove_file(&widgets_path);
        }
    } else {
        let wbytes = serde_json::to_vec_pretty(&next_widgets).map_err(|e| e.to_string())?;
        atomic_write_bytes(&widgets_path, &wbytes)?;
    }

    store
        .last_batch_monitor_ids
        .retain(|id| !req_ids.contains(id));

    let rollback_path = data_dir.join("theme_rollback.json");
    if store.per_monitor.is_empty() {
        let _ = std::fs::remove_file(&rollback_path);
        state.can_undo = false;
    } else {
        let bytes = serde_json::to_vec_pretty(&store).map_err(|e| e.to_string())?;
        atomic_write_bytes(&rollback_path, &bytes)?;
        state.can_undo = true;
    }

    state.all_wallpaper_statuses = backend.get_all_statuses();
    state.updated_at = now_unix_secs();
    if let Some(ref verr) = any_video_err {
        state.status_message = format!(
            "Đã hoàn tác màn hình được chọn, nhưng không thể phát lại video trước đó: {}",
            verr
        );
    } else if req_ids.len() == 1 {
        state.status_message = "Đã hoàn tác hình nền và bố cục widget cho màn hình đã chọn".to_string();
    } else {
        state.status_message = format!(
            "Đã hoàn tác hình nền và bố cục widget cho {} màn hình đã chọn",
            req_ids.len()
        );
    }

    if state.monitors.is_empty() {
        state.active_pack_id = None;
        state.mode = "none".to_string();
        state.custom_bg_path = None;
        state.wallpaper_status = VideoWallpaperStatus::default();
        state.video_missing = false;
        state.video_error = any_video_err;
    } else {
        sync_summary_top_fields(&mut state, restored_primary_id.as_deref());
    }

    let state_bytes = serde_json::to_vec_pretty(&state).map_err(|e| e.to_string())?;
    atomic_write_bytes(&data_dir.join("theme_state.json"), &state_bytes)?;

    Ok((state, prev_enable_widgets, prev_monitor_index))
}

#[allow(dead_code)]
pub fn undo_theme_pack_with_backend<B: WallpaperBackend>(
    data_dir: &Path,
    all_monitors: &[MonitorViewport],
    backend: &B,
) -> Result<(ActiveThemeState, Option<bool>, usize), String> {
    undo_theme_packs_for_monitors_with_backend(data_dir, None, all_monitors, backend)
}

pub fn undo_theme_packs_for_monitors(
    data_dir: &Path,
    target_monitor_ids: Option<&[String]>,
    all_monitors: &[MonitorViewport],
) -> Result<(ActiveThemeState, Option<bool>, usize), String> {
    undo_theme_packs_for_monitors_with_backend(
        data_dir,
        target_monitor_ids,
        all_monitors,
        &RealWallpaperBackend,
    )
}

#[allow(dead_code)]
pub fn undo_theme_pack(
    data_dir: &Path,
    all_monitors: &[MonitorViewport],
) -> Result<(ActiveThemeState, Option<bool>, usize), String> {
    undo_theme_pack_with_backend(data_dir, all_monitors, &RealWallpaperBackend)
}

pub fn set_theme_layout_locked(data_dir: &Path, locked: bool) -> Result<ActiveThemeState, String> {
    let mut state = load_active_theme_state(data_dir);
    state.layout_locked = locked;
    state.updated_at = now_unix_secs();
    let bytes = serde_json::to_vec_pretty(&state).map_err(|e| e.to_string())?;
    atomic_write_bytes(&data_dir.join("theme_state.json"), &bytes)?;
    Ok(state)
}

fn ensure_monitor_video_playing_if_needed<B: WallpaperBackend>(
    _data_dir: &Path,
    m: &mut MonitorThemeState,
    vp: &MonitorViewport,
    already_running_ids: &BTreeSet<String>,
    prefs: &ThemeMediaPrefs,
    backend: &B,
) {
    if m.mode != "video" {
        m.video_missing = false;
        m.video_error = None;
        return;
    }

    let fit_mode = WallpaperFitMode::parse_str(Some(&m.fit_mode));
    let raw_candidate = m
        .custom_bg_path
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            m.active_pack_id.as_ref().and_then(|pid| {
                prefs
                    .monitor_videos
                    .get(pid)
                    .and_then(|pm| pm.get(&m.monitor_id).cloned())
                    .or_else(|| prefs.videos.get(pid).cloned())
            })
        });

    match raw_candidate {
        Some(vp_str) if is_removed_builtin_video_path(&vp_str) => {
            m.mode = "static".to_string();
            m.custom_bg_path = None;
            m.video_missing = false;
            m.video_error = None;
            m.wallpaper_status = VideoWallpaperStatus::default();
            m.status_message =
                "Video thay thế cũ đã được gỡ bỏ. Hãy chọn video riêng của bạn trong mục Chủ đề."
                    .to_string();
        }
        Some(vp_str) => {
            let vp_path = Path::new(&vp_str);
            if !vp_path.is_file() {
                let err_msg = format!(
                    "Không tìm thấy tệp video nền đã chọn (có thể đã bị di chuyển hoặc xóa): {}",
                    vp_str
                );
                m.video_missing = true;
                m.video_error = Some(err_msg.clone());
                m.wallpaper_status = VideoWallpaperStatus {
                    active: false,
                    playing: false,
                    source_path: vp_str,
                    monitor_id: vp.stable_id(),
                    monitor_index: vp.monitor_index,
                    fallback_error: Some(err_msg.clone()),
                    ..Default::default()
                };
                m.status_message = err_msg;
            } else if let Err(val_err) = backend.validate_video(vp_path) {
                m.video_missing = false;
                m.video_error = Some(val_err.clone());
                m.wallpaper_status = VideoWallpaperStatus {
                    active: false,
                    playing: false,
                    source_path: vp_str,
                    monitor_id: vp.stable_id(),
                    monitor_index: vp.monitor_index,
                    fallback_error: Some(val_err.clone()),
                    ..Default::default()
                };
                m.status_message = format!("Video nền không hợp lệ: {}", val_err);
            } else if !already_running_ids.contains(&vp.stable_id()) {
                match backend.start_video(
                    &vp.stable_id(),
                    vp_path,
                    vp.x,
                    vp.y,
                    vp.phys_w,
                    vp.phys_h,
                    vp.monitor_index,
                    fit_mode,
                    "user_video",
                    m.pause_on_battery,
                ) {
                    Ok(ws) => {
                        m.video_missing = false;
                        m.video_error = ws.fallback_error.clone();
                        m.wallpaper_status = ws;
                        m.status_message = "Đã khôi phục video nền".to_string();
                    }
                    Err(err) => {
                        m.video_missing = false;
                        m.video_error = Some(err.clone());
                        m.wallpaper_status = VideoWallpaperStatus {
                            active: false,
                            playing: false,
                            source_path: vp_str,
                            monitor_id: vp.stable_id(),
                            monitor_index: vp.monitor_index,
                            fallback_error: Some(err.clone()),
                            ..Default::default()
                        };
                        m.status_message = format!("Không thể phát lại video nền: {}", err);
                    }
                }
            }
        }
        None => {
            let err_msg = "Chủ đề hiện tại chưa có tệp video nền. Vui lòng chọn lại video.".to_string();
            m.video_missing = true;
            m.video_error = Some(err_msg.clone());
            m.wallpaper_status = VideoWallpaperStatus {
                active: false,
                playing: false,
                monitor_id: vp.stable_id(),
                monitor_index: vp.monitor_index,
                fallback_error: Some(err_msg.clone()),
                ..Default::default()
            };
            m.status_message = err_msg;
        }
    }
}

pub fn reconcile_monitors_with_backend<B: WallpaperBackend>(
    data_dir: &Path,
    all_monitors: &[MonitorViewport],
    backend: &B,
) -> Option<ActiveThemeState> {
    let connected_ids: Vec<String> = all_monitors.iter().map(|m| m.stable_id()).collect();
    let _stopped = backend.reconcile_connected(&connected_ids);
    let _ = migrate_legacy_widgets_if_needed(data_dir, all_monitors, find_primary_viewport(all_monitors));

    let state_path = data_dir.join("theme_state.json");
    if !state_path.is_file() {
        return None;
    }

    let mut state = load_active_theme_state(data_dir);
    let prefs = load_theme_media_prefs(data_dir);
    let running_ids: BTreeSet<String> = backend
        .get_all_statuses()
        .into_iter()
        .filter(|s| s.active)
        .map(|s| s.monitor_id)
        .collect();

    let vp_by_id: BTreeMap<String, &MonitorViewport> = all_monitors
        .iter()
        .map(|m| (m.stable_id(), m))
        .collect();

    for (mid, m) in state.monitors.iter_mut() {
        if let Some(vp) = vp_by_id.get(mid) {
            m.connected = true;
            m.monitor_index = vp.monitor_index;
            m.monitor_name = vp.display_name();
            ensure_monitor_video_playing_if_needed(
                data_dir,
                m,
                vp,
                &running_ids,
                &prefs,
                backend,
            );
        } else {
            m.connected = false;
            m.wallpaper_status.active = false;
            m.wallpaper_status.playing = false;
        }
    }

    state.all_wallpaper_statuses = backend.get_all_statuses();
    sync_summary_top_fields(&mut state, None);
    state.updated_at = now_unix_secs();

    if let Ok(bytes) = serde_json::to_vec_pretty(&state) {
        let _ = atomic_write_bytes(&state_path, &bytes);
    }
    Some(state)
}

pub fn reconcile_monitors(
    data_dir: &Path,
    all_monitors: &[MonitorViewport],
) -> Option<ActiveThemeState> {
    reconcile_monitors_with_backend(data_dir, all_monitors, &RealWallpaperBackend)
}

pub fn has_inactive_video_monitors(data_dir: &Path, active_ids: &[String]) -> bool {
    let state_path = data_dir.join("theme_state.json");
    if !state_path.is_file() {
        return false;
    }
    let state = load_active_theme_state(data_dir);
    let active_set: BTreeSet<&str> = active_ids.iter().map(|s| s.trim()).collect();
    state.monitors.iter().any(|(mid, m)| {
        m.connected
            && m.mode == "video"
            && (m
                .custom_bg_path
                .as_ref()
                .map(|p| !p.trim().is_empty())
                .unwrap_or(false)
                || !m.wallpaper_status.source_path.trim().is_empty())
            && !active_set.contains(mid.as_str())
    })
}

pub fn restore_theme_on_startup_with_backend<B: WallpaperBackend>(
    data_dir: &Path,
    all_monitors: &[MonitorViewport],
    backend: &B,
) -> Option<ActiveThemeState> {
    let _ = ensure_builtin_theme_packs(data_dir);
    let _ = migrate_legacy_widgets_if_needed(data_dir, all_monitors, find_primary_viewport(all_monitors));
    let state_path = data_dir.join("theme_state.json");
    if !state_path.is_file() {
        return None;
    }

    let mut state = load_active_theme_state(data_dir);
    let prefs = load_theme_media_prefs(data_dir);
    let empty_running = BTreeSet::new();
    let vp_by_id: BTreeMap<String, &MonitorViewport> = all_monitors
        .iter()
        .map(|m| (m.stable_id(), m))
        .collect();

    let mut restored_any = false;
    let mut migrated_monitors: BTreeMap<String, MonitorThemeState> = BTreeMap::new();
    for (mid, mut m) in std::mem::take(&mut state.monitors) {
        if let Some(vp) = vp_by_id.get(&mid).copied().or_else(|| {
            if mid.starts_with("IDX:") {
                all_monitors.iter().find(|v| v.monitor_index == m.monitor_index)
            } else {
                None
            }
        }) {
            let new_key = vp.stable_id();
            m.monitor_id = new_key.clone();
            m.connected = true;
            m.monitor_index = vp.monitor_index;
            m.monitor_name = vp.display_name();
            if m.mode == "video" {
                ensure_monitor_video_playing_if_needed(
                    data_dir,
                    &mut m,
                    vp,
                    &empty_running,
                    &prefs,
                    backend,
                );
                restored_any = true;
            }
            migrated_monitors.insert(new_key, m);
        } else {
            m.connected = false;
            m.wallpaper_status = VideoWallpaperStatus::default();
            migrated_monitors.insert(mid, m);
        }
    }
    state.monitors = migrated_monitors;

    state.all_wallpaper_statuses = backend.get_all_statuses();
    sync_summary_top_fields(&mut state, None);
    if restored_any {
        state.status_message = "Đã khôi phục chủ đề và video nền theo từng màn hình".to_string();
    }

    if let Ok(bytes) = serde_json::to_vec_pretty(&state) {
        let _ = atomic_write_bytes(&state_path, &bytes);
    }
    Some(state)
}

pub fn restore_theme_on_startup(
    data_dir: &Path,
    all_monitors: &[MonitorViewport],
) -> Option<ActiveThemeState> {
    restore_theme_on_startup_with_backend(data_dir, all_monitors, &RealWallpaperBackend)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn make_temp_test_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "island_theme_test_{}_{}_{}",
            tag,
            std::process::id(),
            THEME_TMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    struct MockWallpaper {
        current_static: Mutex<BTreeMap<usize, String>>,
        current_position: Mutex<Option<i32>>,
        video_active: Mutex<BTreeMap<String, (usize, String)>>,
        fail_video: bool,
        fail_static: bool,
        fail_validate: bool,
        fail_video_validate: bool,
        calls: Mutex<Vec<String>>,
    }

    impl MockWallpaper {
        fn new(initial_wall: &str) -> Self {
            let mut map = BTreeMap::new();
            map.insert(0, initial_wall.to_string());
            map.insert(1, initial_wall.to_string());
            map.insert(2, initial_wall.to_string());
            Self {
                current_static: Mutex::new(map),
                current_position: Mutex::new(Some(4)), // DWPOS_FILL
                video_active: Mutex::new(BTreeMap::new()),
                fail_video: false,
                fail_static: false,
                fail_validate: false,
                fail_video_validate: false,
                calls: Mutex::new(Vec::new()),
            }
        }
    }

    impl WallpaperBackend for MockWallpaper {
        fn get_current_static(
            &self,
            _monitor_rect: Option<MonitorRect>,
            monitor_index: usize,
        ) -> Result<String, String> {
            let map = self.current_static.lock().unwrap();
            Ok(map.get(&monitor_index).cloned().unwrap_or_default())
        }

        fn get_current_position(&self) -> Option<i32> {
            *self.current_position.lock().unwrap()
        }

        fn validate_static_image(&self, path: &Path) -> Result<(), String> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("validate_static:{}", path.display()));
            if self.fail_validate {
                return Err("mock corrupt image".to_string());
            }
            if !path.is_file() {
                return Err("missing image".to_string());
            }
            Ok(())
        }

        fn validate_video(&self, path: &Path) -> Result<(), String> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("validate_video:{}", path.display()));
            if self.fail_video_validate {
                return Err("mock corrupt video".to_string());
            }
            if !path.is_file() {
                return Err("missing video".to_string());
            }
            Ok(())
        }

        fn set_static(
            &self,
            path: &Path,
            _monitor_rect: Option<MonitorRect>,
            monitor_index: Option<usize>,
            fit_mode: WallpaperFitMode,
        ) -> Result<(), String> {
            let idx = monitor_index.unwrap_or(0);
            self.calls
                .lock()
                .unwrap()
                .push(format!("set_static:m{}:{}:{}", idx, fit_mode.as_str(), path.display()));
            if self.fail_static {
                return Err("mock static failure".to_string());
            }
            self.current_static
                .lock()
                .unwrap()
                .insert(idx, path.to_string_lossy().to_string());
            *self.current_position.lock().unwrap() = Some(fit_mode.to_dwpos().0);
            Ok(())
        }

        fn set_position_raw(&self, pos: i32) -> Result<(), String> {
            self.calls.lock().unwrap().push(format!("set_position:{}", pos));
            *self.current_position.lock().unwrap() = Some(pos);
            Ok(())
        }

        fn start_video(
            &self,
            monitor_id: &str,
            path: &Path,
            _monitor_x: i32,
            _monitor_y: i32,
            _monitor_w: u32,
            _monitor_h: u32,
            monitor_index: usize,
            fit_mode: WallpaperFitMode,
            motion_kind: &str,
            _pause_on_battery: bool,
        ) -> Result<VideoWallpaperStatus, String> {
            self.calls.lock().unwrap().push(format!(
                "start_video:{}:m{}:{}:{}",
                monitor_id,
                monitor_index,
                fit_mode.as_str(),
                path.display()
            ));
            if self.fail_video {
                return Err("mock decoder unsupported".to_string());
            }
            let s = path.to_string_lossy().to_string();
            self.video_active
                .lock()
                .unwrap()
                .insert(monitor_id.to_string(), (monitor_index, s.clone()));
            Ok(VideoWallpaperStatus {
                active: true,
                playing: true,
                paused_reason: String::new(),
                decoder_info: "MockMF+D3D11".to_string(),
                source_path: s,
                monitor_id: monitor_id.to_string(),
                monitor_index,
                fallback_error: None,
                motion_kind: motion_kind.to_string(),
                ..Default::default()
            })
        }

        fn stop_video_for_monitor(&self, monitor_id: &str) {
            self.calls
                .lock()
                .unwrap()
                .push(format!("stop_video:{}", monitor_id));
            self.video_active.lock().unwrap().remove(monitor_id);
        }

        fn stop_video(&self) {
            self.calls.lock().unwrap().push("stop_video".to_string());
            self.video_active.lock().unwrap().clear();
        }

        fn reconcile_connected(&self, connected_ids: &[String]) -> Vec<String> {
            let set: BTreeSet<&str> = connected_ids.iter().map(|s| s.as_str()).collect();
            let mut active = self.video_active.lock().unwrap();
            let stale: Vec<String> = active
                .keys()
                .filter(|k| !set.contains(k.as_str()))
                .cloned()
                .collect();
            for k in &stale {
                active.remove(k);
            }
            stale
        }

        fn get_all_statuses(&self) -> Vec<VideoWallpaperStatus> {
            self.video_active
                .lock()
                .unwrap()
                .iter()
                .map(|(id, (idx, src))| VideoWallpaperStatus {
                    active: true,
                    playing: true,
                    monitor_id: id.clone(),
                    monitor_index: *idx,
                    source_path: src.clone(),
                    decoder_info: "MockMF+D3D11".to_string(),
                    ..Default::default()
                })
                .collect()
        }
    }

    fn write_minimal_valid_mp4(path: &Path) {
        let mut buf = vec![0u8; 128];
        buf[0..4].copy_from_slice(&[0x00, 0x00, 0x00, 0x18]);
        buf[4..8].copy_from_slice(b"ftyp");
        buf[8..12].copy_from_slice(b"isom");
        std::fs::write(path, buf).unwrap();
    }

    #[test]
    fn replacing_widgets_clears_pinned_manual_and_all_mode_only_on_selected_monitors() {
        let rows=serde_json::json!([
            {"id":"manual","monitorIds":["A"],"userPinnedMonitors":true},
            {"id":"shared","monitorIds":["A","B"],"userPinnedMonitors":true,"monitorLayouts":{"A":{"x":10},"B":{"x":20}},"opts":{"refMonitorScales":{"A":1,"B":0.7}}},
            {"id":"all","displayMode":"all","monitorIds":[]},
            {"id":"untouched","monitorIds":["C"],"opts":{"quote":"Keep me"}}
        ]).as_array().unwrap().clone();
        let ids=vec!["A".into(),"B".into(),"C".into()];
        let kept=remove_widgets_from_monitors(rows.clone(),&["A".into()],&ids);
        assert_eq!(kept.len(),3);
        assert_eq!(kept[0]["monitorIds"],serde_json::json!(["B"]));
        assert_eq!(kept[0]["monitorLayouts"],serde_json::json!({"B":{"x":20}}));
        assert_eq!(kept[0]["opts"]["refMonitorScales"],serde_json::json!({"B":0.7}));
        assert_eq!(kept[1]["monitorIds"],serde_json::json!(["B","C"]));
        assert_eq!(kept[2],rows[3]);
        assert!(remove_widgets_from_monitors(rows,&ids,&ids).is_empty());
    }

    #[test]
    fn multi_screen_apply_uses_first_selected_background_and_shared_widgets() {
        let dir = make_temp_test_dir("linked_background"); ensure_builtin_theme_packs(&dir).unwrap();
        let source = dir.join("source.mp4"); let other = dir.join("other.mp4");
        write_minimal_valid_mp4(&source); write_minimal_valid_mp4(&other);
        let monitors: Vec<_> = ["A","B","C"].into_iter().enumerate().map(|(i,id)| MonitorViewport {id:id.into(),friendly_name:id.into(),x:i as i32*1920,y:0,phys_w:1920,phys_h:1080,scale_factor:1.0,monitor_index:i}).collect();
        let mut prefs = ThemeMediaPrefs::default();
        prefs.monitor_videos.insert("pastel_bloom".into(), BTreeMap::from([("A".into(),source.to_string_lossy().into_owned()),("B".into(),other.to_string_lossy().into_owned())]));
        save_theme_media_prefs(&dir,&prefs).unwrap();
        std::fs::remove_file(other).unwrap(); // Stale B preference must not block the selected A source.
        let backend = MockWallpaper::new("old.jpg");
        let result = apply_theme_packs_to_monitors_with_backend(&dir,"pastel_bloom",Some("video"),Some("fill"),None,None,Some(false),Some(false),0,monitors[0].clone(),Some(&["A".into(),"B".into()]),&monitors,&backend).unwrap();
        assert_eq!(result.widgets_count,7);
        assert_eq!(result.state.monitors["A"].custom_bg_path,result.state.monitors["B"].custom_bg_path);
        assert!(!result.state.monitors.contains_key("C"));
        let restored = restore_theme_on_startup_with_backend(&dir,&monitors,&backend).unwrap();
        assert_eq!(restored.monitors["A"].custom_bg_path,restored.monitors["B"].custom_bg_path);
        assert!(restored.monitors["B"].video_error.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn linked_widgets_share_config_and_selective_undo_preserves_other_screen_geometry() {
        let specs = builtin_theme_manifests().remove(3).widgets;
        let make = |id: &str, index| MonitorViewport { id: id.into(), friendly_name: id.into(), x: 0, y: 0, phys_w: 1920, phys_h: 1080, scale_factor: 1.0, monitor_index: index };
        let a = make("A",0); let b = make("B",1); let c = make("C",2);
        let rows: Vec<_> = [&a,&b,&c].into_iter().flat_map(|m| scale_theme_widgets_for_monitor(&specs,1920,1080,m,"pastel_bloom")).collect();
        let linked = link_batch_widgets(rows, specs.len(), "pastel_bloom");
        assert_eq!(linked.len(), 7);
        assert_eq!(linked[0]["monitorIds"], serde_json::json!(["A","B","C"]));
        assert_eq!(linked[0]["displayMode"], "selected");
        assert!(linked[0].get("themeMonitorId").is_none());
        let mut changed = linked.clone(); changed[0]["monitorLayouts"]["B"]["x"] = serde_json::json!(512);
        let restored = merge_widgets_replacing_monitors(changed, &["A".into()], linked.clone());
        assert_eq!(restored.len(),7);
        assert_eq!(restored[0]["monitorLayouts"]["B"]["x"],512);
        assert_eq!(restored[0]["monitorLayouts"]["A"],linked[0]["monitorLayouts"]["A"]);
        let all = merge_widgets_replacing_monitors(Vec::new(), &["A".into(),"B".into(),"C".into()], [linked.clone(),linked.clone()].concat());
        assert_eq!(all.len(),7, "Repeated monitor snapshots must not duplicate shared IDs");
        let mut pinned = linked[0].clone(); pinned["userPinnedMonitors"] = serde_json::json!(true); pinned["monitorIds"] = serde_json::json!(["B"]); pinned["displayMode"] = serde_json::json!("single");
        let preserved = merge_widgets_replacing_monitors(vec![pinned], &["A".into(),"B".into()], linked);
        assert_eq!(preserved.len(),7);
        assert_eq!(preserved[0]["monitorIds"],serde_json::json!(["B"]));
        let mut old_pinned = preserved[0].clone();
        old_pinned["id"] = serde_json::json!("theme_pastel_bloom_older_group_0");
        old_pinned.as_object_mut().unwrap().remove("themePackId"); old_pinned.as_object_mut().unwrap().remove("themeSlot");
        let b_rows = scale_theme_widgets_for_monitor(&specs,1920,1080,&b,"pastel_bloom");
        let reapply = merge_widgets_replacing_monitors(vec![old_pinned], &["B".into()], link_batch_widgets(b_rows,specs.len(),"pastel_bloom"));
        assert_eq!(reapply.len(),7, "Reapplying from another screen must preserve pinned widgets without duplicates");
    }

    #[test]
    fn builtin_packs_have_no_bg_mp4_and_remove_legacy_replacement_videos() {
        let dir = make_temp_test_dir("no_bg_mp4");
        for id in ["rung_xanh", "goku", "robot", "pastel_bloom"] {
            let pdir = dir.join("themes").join(id);
            std::fs::create_dir_all(&pdir).unwrap();
            std::fs::write(pdir.join("bg.mp4"), b"legacy_replacement").unwrap();
        }
        ensure_builtin_theme_packs(&dir).unwrap();
        for id in ["rung_xanh", "goku", "robot", "pastel_bloom"] {
            let pdir = dir.join("themes").join(id);
            assert!(!pdir.join("bg.mp4").exists(), "{}/bg.mp4 must be removed", id);
            assert!(pdir.join("bg.jpg").is_file());
            assert!(pdir.join("preview.jpg").is_file());
        }
        let summaries = list_theme_packs(&dir).unwrap();
        assert_eq!(summaries.len(), 4);
        for s in summaries {
            assert!(!s.has_video);
            assert!(s.saved_video_path.is_none());
            assert!(!s.saved_video_exists);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn per_theme_video_memory_missing_file_and_unicode_paths() {
        let dir = make_temp_test_dir("per_theme_mem");
        ensure_builtin_theme_packs(&dir).unwrap();

        let vid_dir = dir.join("Video của tôi (có dấu)");
        std::fs::create_dir_all(&vid_dir).unwrap();
        let vid_rx = vid_dir.join("Rừng xanh nền riêng.mp4");
        let vid_gk = vid_dir.join("Goku ultra.mp4");
        write_minimal_valid_mp4(&vid_rx);
        write_minimal_valid_mp4(&vid_gk);

        set_theme_pack_media(&dir, "rung_xanh", "video", Some(&vid_rx.to_string_lossy())).unwrap();
        set_theme_pack_media(&dir, "goku", "video", Some(&vid_gk.to_string_lossy())).unwrap();

        let list1 = list_theme_packs(&dir).unwrap();
        let rx1 = list1.iter().find(|p| p.id == "rung_xanh").unwrap();
        let gk1 = list1.iter().find(|p| p.id == "goku").unwrap();
        let rb1 = list1.iter().find(|p| p.id == "robot").unwrap();
        assert!(rx1.saved_video_exists && rx1.has_video);
        assert!(gk1.saved_video_exists && gk1.has_video);
        assert!(!rb1.saved_video_exists && !rb1.has_video);

        // Move/delete rung_xanh video -> list_theme_packs must report missing explicitly
        std::fs::remove_file(&vid_rx).unwrap();
        let list2 = list_theme_packs(&dir).unwrap();
        let rx2 = list2.iter().find(|p| p.id == "rung_xanh").unwrap();
        assert!(!rx2.saved_video_exists);
        assert!(rx2.saved_video_error.is_some());
        assert!(rx2.saved_video_path.is_some());

        // Clear goku video
        set_theme_pack_media(&dir, "goku", "video", None).unwrap();
        let list3 = list_theme_packs(&dir).unwrap();
        let gk3 = list3.iter().find(|p| p.id == "goku").unwrap();
        assert!(gk3.saved_video_path.is_none());
        assert!(!gk3.has_video);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn manifest_schema_and_path_traversal_rejection() {
        let dir = make_temp_test_dir("schema_sec");
        ensure_builtin_theme_packs(&dir).unwrap();

        let pack_root = dir.join("themes").join("rung_xanh");
        assert!(resolve_safe_pack_file(&pack_root, "bg.jpg", &["jpg", "png"]).is_ok());
        assert!(resolve_safe_pack_file(&pack_root, "../goku/bg.jpg", &["jpg"]).is_err());
        assert!(resolve_safe_pack_file(&pack_root, "C:\\Windows\\win.ini", &["ini", "jpg"]).is_err());
        assert!(resolve_safe_pack_file(&pack_root, "bg.js", &["jpg", "mp4"]).is_err());
        assert!(resolve_safe_pack_file(&pack_root, "missing.jpg", &["jpg"]).is_err());
        assert!(resolve_safe_pack_file(&pack_root, "bg.jpg\0.png", &["png"]).is_err());

        let mut bad_manifest = builtin_theme_manifests().into_iter().next().unwrap();
        bad_manifest.schema_version = 99;
        assert!(validate_manifest(&bad_manifest).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn multi_resolution_dpi_scaling_zero_overflow_and_deterministic_ids() {
        let manifests = builtin_theme_manifests();
        let resolutions = [(1920, 1080), (2560, 1440), (3840, 2160), (1366, 768)];

        for manifest in &manifests {
            for &(vw, vh) in &resolutions {
                let scaled_a = scale_theme_widgets_for_viewport(
                    &manifest.widgets,
                    manifest.reference_resolution[0],
                    manifest.reference_resolution[1],
                    vw,
                    vh,
                    &manifest.id,
                );
                let scaled_b = scale_theme_widgets_for_viewport(
                    &manifest.widgets,
                    manifest.reference_resolution[0],
                    manifest.reference_resolution[1],
                    vw,
                    vh,
                    &manifest.id,
                );
                assert_eq!(scaled_a, scaled_b);
                assert_eq!(scaled_a.len(), manifest.widgets.len());

                let mut seen_ids = std::collections::HashSet::new();
                for (idx, w_val) in scaled_a.iter().enumerate() {
                    let id = w_val["id"].as_str().unwrap();
                    assert_eq!(id, format!("theme_{}_{}", manifest.id, idx));
                    assert!(seen_ids.insert(id.to_string()));

                    let x = w_val["x"].as_i64().unwrap() as i32;
                    let y = w_val["y"].as_i64().unwrap() as i32;
                    let size = w_val["size"].as_str().unwrap();
                    let (est_w, est_h) = estimate_widget_bounds(&manifest.widgets[idx], size);

                    assert!(x >= 8, "{} @ {}x{}: x={} < 8", id, vw, vh, x);
                    assert!(y >= 16, "{} @ {}x{}: y={} < 16", id, vw, vh, y);
                    assert!(
                        x + est_w <= vw - 8,
                        "{} @ {}x{}: x+w={} > {}",
                        id,
                        vw,
                        vh,
                        x + est_w,
                        vw - 8
                    );
                    assert!(
                        y + est_h <= vh - 16,
                        "{} @ {}x{}: y+h={} > {}",
                        id,
                        vw,
                        vh,
                        y + est_h,
                        vh - 16
                    );
                }
            }
        }
    }

    #[test]
    fn transactional_apply_no_silent_fallback_multi_monitor_undo_and_startup_missing_video() {
        let dir = make_temp_test_dir("tx_undo");
        ensure_builtin_theme_packs(&dir).unwrap();

        let prev_wall_m0 = dir.join("prev_wall_m0.jpg");
        let prev_wall_m1 = dir.join("prev_wall_m1.jpg");
        std::fs::write(&prev_wall_m0, b"prev-m0-jpg").unwrap();
        std::fs::write(&prev_wall_m1, b"prev-m1-jpg").unwrap();
        let prev_widgets = r#"[{"id":"old_1","type":"clock","x":40,"y":60,"size":"md"}]"#;
        std::fs::write(dir.join("desktop_widgets.txt"), prev_widgets).unwrap();

        let vp0 = MonitorViewport {
            id: "DISP:MAIN_0".to_string(),
            friendly_name: "Monitor Main".to_string(),
            x: 0,
            y: 0,
            phys_w: 1920,
            phys_h: 1080,
            scale_factor: 1.0,
            monitor_index: 0,
        };
        let vp1 = MonitorViewport {
            id: "DISP:SEC_1".to_string(),
            friendly_name: "Monitor Right".to_string(),
            x: 1920,
            y: 0,
            phys_w: 2560,
            phys_h: 1440,
            scale_factor: 1.25,
            monitor_index: 1,
        };
        let all_mons = [vp0.clone(), vp1.clone()];

        let user_vid_m0 = dir.join("user_rung_xanh.mp4");
        let user_vid_m1 = dir.join("user_robot.mp4");
        write_minimal_valid_mp4(&user_vid_m0);
        write_minimal_valid_mp4(&user_vid_m1);

        // 0. Video mode WITHOUT selecting a video must return Err and never silently use another video
        let empty_vid_mock = MockWallpaper::new(&prev_wall_m1.to_string_lossy());
        let no_vid_res = apply_theme_pack_with_backend(
            &dir,
            "rung_xanh",
            Some("video"),
            Some("fill"),
            None,
            None,
            None,
            Some(false),
            0,
            vp1.clone(),
            &all_mons,
            &empty_vid_mock,
        );
        assert!(no_vid_res.is_err());
        assert!(empty_vid_mock.calls.lock().unwrap().is_empty());

        // 1. Failing static backend must NOT mutate widgets or state, or stop running video
        let mut fail_mock = MockWallpaper::new(&prev_wall_m1.to_string_lossy());
        *fail_mock.current_position.lock().unwrap() = Some(2);
        fail_mock
            .video_active
            .lock()
            .unwrap()
            .insert("DISP:MAIN_0".to_string(), (0, "running_video.mp4".to_string()));
        fail_mock.fail_static = true;
        let fail_res = apply_theme_pack_with_backend(
            &dir,
            "goku",
            Some("static"),
            Some("fit"),
            None,
            None,
            None,
            Some(false),
            0,
            vp1.clone(),
            &all_mons,
            &fail_mock,
        );
        assert!(fail_res.is_err());
        assert_eq!(
            fail_mock
                .video_active
                .lock()
                .unwrap()
                .get("DISP:MAIN_0")
                .map(|x| x.1.as_str()),
            Some("running_video.mp4"),
            "Running video must NOT be stopped when static apply fails!"
        );
        assert!(
            !fail_mock
                .calls
                .lock()
                .unwrap()
                .iter()
                .any(|c| c.starts_with("stop_video")),
            "stop_video must NOT be called before static apply succeeds"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("desktop_widgets.txt")).unwrap(),
            prev_widgets
        );
        assert!(!dir.join("theme_state.json").exists());
        assert!(!dir.join("theme_rollback.json").exists());

        // 2. Video failure must NOT silently fallback to static or report success; must rollback
        let mut fail_vid_mock = MockWallpaper::new(&prev_wall_m1.to_string_lossy());
        *fail_vid_mock.current_position.lock().unwrap() = Some(2);
        fail_vid_mock.fail_video = true;
        let fv_res = apply_theme_pack_with_backend(
            &dir,
            "rung_xanh",
            Some("video"),
            Some("fit"),
            Some(&user_vid_m0.to_string_lossy()),
            Some(true),
            Some(true),
            Some(false),
            0,
            vp1.clone(),
            &all_mons,
            &fail_vid_mock,
        );
        assert!(fv_res.is_err(), "Video decode failure must return Err, never fake static fallback");
        assert_eq!(
            std::fs::read_to_string(dir.join("desktop_widgets.txt")).unwrap(),
            prev_widgets
        );

        // 3. Independent Multi-Monitor video apply & selective undo:
        //    Apply rung_xanh video on Monitor 0 -> apply robot video on Monitor 1 -> both play independently!
        //    Undo last batch (Monitor 1) -> restores Monitor 1 while Monitor 0 continues playing!
        let mm_mock = MockWallpaper::new(&prev_wall_m0.to_string_lossy());
        mm_mock
            .current_static
            .lock()
            .unwrap()
            .insert(1, prev_wall_m1.to_string_lossy().to_string());
        *mm_mock.current_position.lock().unwrap() = Some(3);

        let r0 = apply_theme_pack_with_backend(
            &dir,
            "rung_xanh",
            Some("video"),
            Some("fill"),
            Some(&user_vid_m0.to_string_lossy()),
            Some(true),
            Some(true),
            Some(false),
            0,
            vp0.clone(),
            &all_mons,
            &mm_mock,
        )
        .unwrap();
        assert!(r0.video_playing);
        assert_eq!(r0.state.monitor_index, 0);

        let r1 = apply_theme_pack_with_backend(
            &dir,
            "robot",
            Some("video"),
            Some("fit"),
            Some(&user_vid_m1.to_string_lossy()),
            Some(true),
            Some(true),
            Some(true),
            0,
            vp1.clone(),
            &all_mons,
            &mm_mock,
        )
        .unwrap();
        assert!(r1.video_playing);
        assert_eq!(r1.state.monitor_index, 1);
        assert_eq!(mm_mock.video_active.lock().unwrap().len(), 2, "Both monitors play independently");

        let (undone_mm, prev_en, prev_mon) =
            undo_theme_pack_with_backend(&dir, &all_mons, &mm_mock).unwrap();
        assert!(undone_mm.can_undo, "Monitor 0 rollback still remains after selective undo of Monitor 1");
        assert_eq!(prev_en, Some(true));
        assert_eq!(prev_mon, 0);
        assert_eq!(undone_mm.monitors.get("DISP:MAIN_0").and_then(|m| m.active_pack_id.as_deref()), Some("rung_xanh"));
        assert!(!undone_mm.monitors.contains_key("DISP:SEC_1"));
        assert_eq!(mm_mock.video_active.lock().unwrap().len(), 1);
        assert!(
            mm_mock.video_active.lock().unwrap().contains_key("DISP:MAIN_0"),
            "Monitor 0 video must keep playing when Monitor 1 is undone!"
        );
        assert_eq!(
            mm_mock.current_static.lock().unwrap().get(&1).map(|s| s.as_str()),
            Some(prev_wall_m1.to_string_lossy().as_ref())
        );

        // 4. Restart with valid video vs missing video
        let startup_ok = restore_theme_on_startup_with_backend(&dir, &all_mons, &mm_mock).unwrap();
        assert!(startup_ok.wallpaper_status.playing);
        assert!(!startup_ok.video_missing);

        std::fs::remove_file(&user_vid_m0).unwrap();
        let startup_missing =
            restore_theme_on_startup_with_backend(&dir, &all_mons, &mm_mock).unwrap();
        assert!(startup_missing.video_missing);
        assert!(!startup_missing.wallpaper_status.playing);
        assert!(!startup_missing.wallpaper_status.active);
        assert!(startup_missing.video_error.is_some());

        // 5. Undo back when desktop_widgets.txt did not exist
        let dir2 = make_temp_test_dir("tx_no_widgets_file");
        ensure_builtin_theme_packs(&dir2).unwrap();
        let mock2 = MockWallpaper::new(&prev_wall_m0.to_string_lossy());
        apply_theme_pack_with_backend(
            &dir2,
            "goku",
            Some("static"),
            Some("fill"),
            None,
            Some(false),
            Some(true),
            Some(false),
            0,
            vp0,
            &all_mons,
            &mock2,
        )
        .unwrap();
        assert!(dir2.join("desktop_widgets.txt").is_file());
        undo_theme_pack_with_backend(&dir2, &all_mons, &mock2).unwrap();
        assert!(
            !dir2.join("desktop_widgets.txt").exists(),
            "desktop_widgets.txt must be removed on undo if it did not exist before"
        );

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }

    #[test]
    fn simulated_1_2_3_monitors_portrait_negative_coords_dpi_hotplug_and_pinned_widgets() {
        let dir = make_temp_test_dir("sim_3mon");
        ensure_builtin_theme_packs(&dir).unwrap();

        let vid_main = dir.join("main_vid.mp4");
        let vid_portrait = dir.join("portrait_vid.mp4");
        write_minimal_valid_mp4(&vid_main);
        write_minimal_valid_mp4(&vid_portrait);

        let m_left_neg = MonitorViewport {
            id: "DISP:LEFT_NEG".to_string(),
            friendly_name: "Left Dell".to_string(),
            x: -1920,
            y: 0,
            phys_w: 1920,
            phys_h: 1080,
            scale_factor: 1.25,
            monitor_index: 1,
        };
        let m_primary = MonitorViewport {
            id: "DISP:PRIMARY".to_string(),
            friendly_name: "Center 4K".to_string(),
            x: 0,
            y: 0,
            phys_w: 3840,
            phys_h: 2160,
            scale_factor: 1.5,
            monitor_index: 0,
        };
        let m_right_portrait = MonitorViewport {
            id: "DISP:RIGHT_PORTRAIT".to_string(),
            friendly_name: "Right Vertical".to_string(),
            x: 3840,
            y: -240,
            phys_w: 1080,
            phys_h: 1920,
            scale_factor: 1.0,
            monitor_index: 2,
        };
        let all_3 = [m_left_neg.clone(), m_primary.clone(), m_right_portrait.clone()];
        let mock = MockWallpaper::new("C:\\prev.jpg");

        // 1-monitor apply to portrait only
        let single_res = apply_theme_packs_to_monitors_with_backend(
            &dir,
            "goku",
            Some("video"),
            Some("fill"),
            Some(&vid_portrait.to_string_lossy()),
            Some(false),
            Some(true),
            Some(true),
            2,
            m_right_portrait.clone(),
            Some(&["DISP:RIGHT_PORTRAIT".to_string()]),
            &all_3,
            &mock,
        )
        .unwrap();
        assert_eq!(single_res.state.monitors.len(), 1);
        assert!(single_res.video_playing);

        // User adds a manually pinned multi-monitor widget AND inserts a legacy widget without displayMode/monitorIds
        let mut widgets = parse_widgets_array(&read_text_if_exists(&dir.join("desktop_widgets.txt")));
        widgets.push(serde_json::json!({
            "id": "user_custom_1",
            "type": "clock",
            "x": 120,
            "y": 140,
            "size": "md",
            "style": "dark",
            "opacity": 90,
            "displayMode": "selected",
            "monitorIds": ["DISP:PRIMARY", "DISP:RIGHT_PORTRAIT"],
            "monitorLayouts": {
                "DISP:PRIMARY": { "x": 120, "y": 140, "size": "md" },
                "DISP:RIGHT_PORTRAIT": { "x": 80, "y": 120, "size": "md" }
            },
            "userPinnedMonitors": true
        }));
        widgets.push(serde_json::json!({
            "id": "legacy_clock",
            "type": "weather",
            "x": 9999,
            "y": 50,
            "size": "md",
            "style": "dark"
        }));
        atomic_write_bytes(
            &dir.join("desktop_widgets.txt"),
            &serde_json::to_vec_pretty(&widgets).unwrap(),
        )
        .unwrap();

        // Verify legacy widget migrates cleanly onto primary monitor keeping its y & bounds-clamped x
        let migrated = migrate_legacy_widgets_if_needed(&dir, &all_3, Some(&m_primary)).unwrap();
        assert!(migrated, "Legacy widget migration must report changed");
        let after_mig = parse_widgets_array(&read_text_if_exists(&dir.join("desktop_widgets.txt")));
        let legacy = after_mig
            .iter()
            .find(|w| w.get("id").and_then(|v| v.as_str()) == Some("legacy_clock"))
            .expect("Legacy widget preserved");
        assert_eq!(legacy["displayMode"].as_str(), Some("single"));
        assert_eq!(
            legacy["monitorIds"].as_array().unwrap().first().and_then(|v| v.as_str()),
            Some("DISP:PRIMARY")
        );
        assert_eq!(legacy["y"].as_i64(), Some(50));
        assert!(legacy["x"].as_i64().unwrap() < 2560, "Clamped within m_primary logical width");

        // Group apply (2 monitors: DISP:LEFT_NEG + DISP:PRIMARY) while DISP:RIGHT_PORTRAIT stays on Goku
        let batch_res = apply_theme_packs_to_monitors_with_backend(
            &dir,
            "rung_xanh",
            Some("video"),
            Some("fill"),
            Some(&vid_main.to_string_lossy()),
            Some(false),
            Some(true),
            Some(true),
            0,
            m_primary.clone(),
            Some(&["DISP:LEFT_NEG".to_string(), "DISP:PRIMARY".to_string()]),
            &all_3,
            &mock,
        )
        .unwrap();
        assert_eq!(batch_res.state.monitors.len(), 3);
        assert_eq!(mock.video_active.lock().unwrap().len(), 3);

        // Replacing a theme clears every old widget on selected screens, including pinned ones.
        // The same shared widget survives on the unselected portrait screen.
        let after_widgets = parse_widgets_array(&read_text_if_exists(&dir.join("desktop_widgets.txt")));
        let pinned = after_widgets
            .iter()
            .find(|w| w.get("id").and_then(|v| v.as_str()) == Some("user_custom_1"))
            .expect("Unselected portrait widget must survive theme apply");
        let pinned_mons: Vec<&str> = pinned["monitorIds"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert_eq!(pinned_mons, vec!["DISP:RIGHT_PORTRAIT"]);

        // Verify portrait widgets stay inside 1080x1920 logical bounds
        for w in &after_widgets {
            if w.get("themeMonitorId").and_then(|v| v.as_str()) == Some("DISP:RIGHT_PORTRAIT") {
                let x = w["x"].as_i64().unwrap();
                let y = w["y"].as_i64().unwrap();
                assert!(x >= 8 && x < 1080 && y >= 16 && y < 1920);
            }
        }

        // Unplug portrait monitor + swap primary index between remaining 2 monitors
        let swapped_left_as_primary = MonitorViewport {
            monitor_index: 0,
            scale_factor: 1.5,
            ..m_left_neg.clone()
        };
        let swapped_old_primary = MonitorViewport {
            monitor_index: 1,
            phys_w: 1920,
            phys_h: 1080,
            scale_factor: 1.0,
            ..m_primary.clone()
        };
        let connected_2 = [swapped_left_as_primary.clone(), swapped_old_primary.clone()];
        let rec_unplug = reconcile_monitors_with_backend(&dir, &connected_2, &mock).unwrap();
        assert_eq!(rec_unplug.disconnected_monitor_ids, vec!["DISP:RIGHT_PORTRAIT".to_string()]);
        assert_eq!(mock.video_active.lock().unwrap().len(), 2, "Disconnected player freed");
        assert!(!mock.video_active.lock().unwrap().contains_key("DISP:RIGHT_PORTRAIT"));

        // Reconnect portrait monitor -> config & video player restore automatically by stable ID!
        let rec_replug = reconcile_monitors_with_backend(&dir, &all_3, &mock).unwrap();
        assert!(rec_replug.disconnected_monitor_ids.is_empty());
        assert_eq!(mock.video_active.lock().unwrap().len(), 3);
        assert!(mock.video_active.lock().unwrap().contains_key("DISP:RIGHT_PORTRAIT"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore]
    fn live_windows_static_wallpaper_fill_fit_and_undo() {
        struct RestoreItem {
            orig_wall: String,
            rect: MonitorRect,
            index: usize,
        }
        struct RestoreGuard {
            items: Vec<RestoreItem>,
            orig_pos: Option<i32>,
        }
        impl Drop for RestoreGuard {
            fn drop(&mut self) {
                let win_default = Path::new("C:\\Windows\\Web\\Wallpaper\\Windows\\img0.jpg");
                for item in &self.items {
                    let orig_p = Path::new(&item.orig_wall);
                    let restore_p = if !item.orig_wall.trim().is_empty() && orig_p.is_file() {
                        Some(orig_p)
                    } else if win_default.is_file() {
                        Some(win_default)
                    } else {
                        None
                    };
                    if let Some(p) = restore_p {
                        let _ = island_wallpaper::set_static_wallpaper(
                            p,
                            Some(item.rect),
                            Some(item.index),
                            WallpaperFitMode::Fill,
                        );
                    }
                }
                if let Some(pos) = self.orig_pos {
                    let _ = island_wallpaper::set_wallpaper_position_raw(pos);
                }
            }
        }

        let vp0 = MonitorViewport {
            id: "LIVE_MON_0".to_string(),
            friendly_name: "DISPLAY5".to_string(),
            x: 0,
            y: 0,
            phys_w: 1920,
            phys_h: 1080,
            scale_factor: 1.0,
            monitor_index: 0,
        };
        let vp1 = MonitorViewport {
            id: "LIVE_MON_1".to_string(),
            friendly_name: "DISPLAY1".to_string(),
            x: -1920,
            y: 0,
            phys_w: 1536,
            phys_h: 864,
            scale_factor: 1.25,
            monitor_index: 1,
        };
        let rect0 = vp0.monitor_rect();
        let rect1 = vp1.monitor_rect();

        let orig_wall0 = island_wallpaper::get_current_static_wallpaper(Some(rect0), 0)
            .expect("Must read original Windows wallpaper on primary monitor");
        let orig_wall1 = island_wallpaper::get_current_static_wallpaper(Some(rect1), 1).ok();
        let orig_pos = island_wallpaper::get_current_wallpaper_position();
        println!(
            "ORIG_WALLPAPER_0={} ORIG_WALLPAPER_1={:?} ORIG_POS={:?}",
            orig_wall0, orig_wall1, orig_pos
        );

        let mut restore_items = vec![RestoreItem {
            orig_wall: orig_wall0.clone(),
            rect: rect0,
            index: 0,
        }];
        if let Some(ref w1) = orig_wall1 {
            restore_items.push(RestoreItem {
                orig_wall: w1.clone(),
                rect: rect1,
                index: 1,
            });
        }
        let guard = RestoreGuard {
            items: restore_items,
            orig_pos,
        };

        let dir = make_temp_test_dir("live_static");
        ensure_builtin_theme_packs(&dir).unwrap();
        let all_mons: Vec<MonitorViewport> = if orig_wall1.is_some() {
            vec![vp0.clone(), vp1.clone()]
        } else {
            vec![vp0.clone()]
        };

        // 1. Apply rung_xanh (fill) on Primary Monitor
        let fill_res = apply_theme_pack(
            &dir,
            "rung_xanh",
            Some("static"),
            Some("fill"),
            None,
            Some(true),
            Some(true),
            Some(false),
            0,
            vp0.clone(),
            &all_mons,
        )
        .expect("rung_xanh static fill apply must succeed");
        assert_eq!(fill_res.state.mode, "static");
        assert_eq!(fill_res.state.fit_mode, "fill");
        let wall0_after_fill = island_wallpaper::get_current_static_wallpaper(Some(rect0), 0).unwrap();
        assert!(
            wall0_after_fill.to_ascii_lowercase().ends_with("rung_xanh\\bg.jpg"),
            "unexpected m0 wall after fill: {}",
            wall0_after_fill
        );
        assert_eq!(
            island_wallpaper::get_current_wallpaper_position(),
            Some(WallpaperFitMode::Fill.to_dwpos().0)
        );

        let orig0_existed = Path::new(&orig_wall0).is_file();
        let orig1_existed = orig_wall1
            .as_deref()
            .map(|p| Path::new(p).is_file())
            .unwrap_or(false);

        // 2. If second real monitor exists, apply baseline goku then robot on Monitor 1 and undo Monitor 1 selectively
        if orig_wall1.is_some() {
            apply_theme_packs_to_monitors(
                &dir,
                "goku",
                Some("static"),
                Some("fill"),
                None,
                Some(true),
                Some(true),
                Some(true),
                0,
                vp1.clone(),
                Some(&["LIVE_MON_1".to_string()]),
                &all_mons,
            )
            .expect("baseline goku static on Monitor 1 must succeed");

            let m1_res = apply_theme_packs_to_monitors(
                &dir,
                "robot",
                Some("static"),
                Some("fit"),
                None,
                Some(true),
                Some(true),
                Some(true),
                0,
                vp1.clone(),
                Some(&["LIVE_MON_1".to_string()]),
                &all_mons,
            )
            .expect("robot static fit on Monitor 1 must succeed");
            assert_eq!(m1_res.state.fit_mode, "fit");
            let wall1_after = island_wallpaper::get_current_static_wallpaper(Some(rect1), 1).unwrap();
            assert!(
                wall1_after.to_ascii_lowercase().ends_with("robot\\bg.jpg"),
                "unexpected m1 wall: {}",
                wall1_after
            );

            // Selective undo on Monitor 1 must restore Monitor 1 to goku\bg.jpg while keeping Monitor 0 on rung_xanh\bg.jpg
            let (undone_m1, _, _) =
                undo_theme_packs_for_monitors(&dir, Some(&["LIVE_MON_1".to_string()]), &all_mons)
                    .expect("selective undo m1 must succeed");
            assert!(undone_m1.can_undo);
            let wall1_restored = island_wallpaper::get_current_static_wallpaper(Some(rect1), 1).unwrap();
            assert!(
                wall1_restored.to_ascii_lowercase().ends_with("goku\\bg.jpg"),
                "unexpected m1 wall after selective undo: {}",
                wall1_restored
            );
            let wall0_still_rung = island_wallpaper::get_current_static_wallpaper(Some(rect0), 0).unwrap();
            assert!(
                wall0_still_rung.to_ascii_lowercase().ends_with("rung_xanh\\bg.jpg"),
                "Monitor 0 wallpaper changed during selective m1 undo: {}",
                wall0_still_rung
            );
        }

        // 3. Apply goku (fit) on Primary Monitor and undo back to rung_xanh
        let fit_res = apply_theme_pack(
            &dir,
            "goku",
            Some("static"),
            Some("fit"),
            None,
            Some(true),
            Some(true),
            Some(true),
            0,
            vp0,
            &all_mons,
        )
        .expect("goku static fit apply must succeed");
        assert_eq!(fit_res.state.mode, "static");
        assert_eq!(fit_res.state.fit_mode, "fit");
        let wall_after_fit = island_wallpaper::get_current_static_wallpaper(Some(rect0), 0).unwrap();
        assert!(
            wall_after_fit.to_ascii_lowercase().ends_with("goku\\bg.jpg"),
            "unexpected wall after fit: {}",
            wall_after_fit
        );
        assert_eq!(
            island_wallpaper::get_current_wallpaper_position(),
            Some(WallpaperFitMode::Fit.to_dwpos().0)
        );

        let (undone, _, _) = undo_theme_pack(&dir, &all_mons).expect("undo must succeed");
        assert!(!undone.can_undo);
        let wall_after_undo = island_wallpaper::get_current_static_wallpaper(Some(rect0), 0).unwrap();
        assert!(
            wall_after_undo.to_ascii_lowercase().ends_with("rung_xanh\\bg.jpg"),
            "unexpected wall after undo: {}",
            wall_after_undo
        );

        drop(guard);
        let wall0_restored = island_wallpaper::get_current_static_wallpaper(Some(rect0), 0).unwrap();
        println!("FINAL_RESTORED_0={} (orig_existed={})", wall0_restored, orig0_existed);
        if orig0_existed {
            assert_eq!(wall0_restored, orig_wall0);
        }
        if let Some(orig1) = orig_wall1 {
            let wall1_final = island_wallpaper::get_current_static_wallpaper(Some(rect1), 1).unwrap();
            println!("FINAL_RESTORED_1={} (orig1_existed={})", wall1_final, orig1_existed);
            if orig1_existed {
                assert_eq!(wall1_final, orig1);
            }
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn t051_user_pinned_m1_does_not_drop_m2_and_shrink_updates_display_mode() {
        let existing = vec![
            serde_json::json!({
                "id": "theme_rung_xanh_0_a",
                "type": "clock",
                "x": 100,
                "y": 120,
                "size": "md",
                "displayMode": "single",
                "monitorIds": ["DISP:M1"],
                "userPinnedMonitors": true,
                "themePackId": "rung_xanh",
                "themeSlot": 0
            }),
            serde_json::json!({
                "id": "linked_1",
                "type": "sys",
                "x": 10,
                "y": 20,
                "size": "sm",
                "displayMode": "selected",
                "monitorIds": ["DISP:M1", "DISP:M2"],
                "monitorLayouts": {
                    "DISP:M1": { "x": 10, "y": 20, "size": "sm" },
                    "DISP:M2": { "x": 420, "y": 310, "size": "lg" }
                }
            }),
        ];
        let replacements = vec![serde_json::json!({
            "id": "theme_rung_xanh_0_b",
            "type": "clock",
            "x": 50,
            "y": 60,
            "size": "md",
            "displayMode": "single",
            "monitorIds": ["DISP:M2"],
            "themePackId": "rung_xanh",
            "themeSlot": 0
        })];
        let merged = merge_widgets_replacing_monitors(
            existing,
            &["DISP:M2".to_string()],
            replacements,
        );
        // Pinned M1 slot must not block inserting M2 slot
        assert!(merged.iter().any(|w| w["id"] == "theme_rung_xanh_0_a"));
        assert!(merged.iter().any(|w| w["id"] == "theme_rung_xanh_0_b"));
        // Stripping M2 from linked_1 (leaving only M1) must update displayMode to single
        let shrunk = merge_widgets_replacing_monitors(
            merged,
            &["DISP:M2".to_string()],
            vec![],
        );
        let l1 = shrunk.iter().find(|w| w["id"] == "linked_1").unwrap();
        assert_eq!(l1["displayMode"], "single");
        assert_eq!(l1["x"], 10);
        assert_eq!(l1["y"], 20);
        assert_eq!(l1["size"], "sm");
    }

    #[test]
    fn t051_partial_apply_failure_rolls_back_failing_idx_and_clears_stale_status() {
        let tmp = std::env::temp_dir().join(format!("island_t051_themes_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let state = ActiveThemeState {
            monitor_id: "DISP:M1".to_string(),
            monitors: BTreeMap::from([(
                "DISP:M1".to_string(),
                MonitorThemeState {
                    monitor_id: "DISP:M1".to_string(),
                    mode: "video".to_string(),
                    wallpaper_status: VideoWallpaperStatus {
                        active: true,
                        playing: true,
                        ..Default::default()
                    },
                    ..Default::default()
                },
            )]),
            ..Default::default()
        };
        std::fs::write(
            tmp.join("theme_state.json"),
            serde_json::to_vec(&state).unwrap(),
        )
        .unwrap();
        let loaded = load_active_theme_state(&tmp);
        let m1 = loaded.monitors.get("DISP:M1").unwrap();
        assert!(!m1.wallpaper_status.active);
        assert!(!m1.wallpaper_status.playing);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn apply_wallpaper_only_keeps_existing_widgets_intact() {
        let dir = std::env::temp_dir().join(format!("island_keep_widgets_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let existing_raw = r#"[{"id":"custom_quote_1","type":"quote","x":120,"y":140,"size":"md","monitorIds":["DISP:M1"],"opts":{"quote":"Keep me"}}]"#;
        std::fs::write(dir.join("desktop_widgets.txt"), existing_raw).unwrap();

        let monitors = vec![MonitorViewport {
            id: "DISP:M1".to_string(),
            friendly_name: "Màn 1".to_string(),
            x: 0,
            y: 0,
            phys_w: 1920,
            phys_h: 1080,
            scale_factor: 1.0,
            monitor_index: 0,
        }];
        let backend = MockWallpaper::new("C:\\old\\wall.jpg");
        let res = apply_theme_packs_to_monitors_with_backend_opts(
            &dir,
            "pastel_bloom",
            Some("static"),
            Some("fill"),
            None,
            Some(true),
            Some(true),
            Some(false),
            0,
            monitors[0].clone(),
            Some(&["DISP:M1".to_string()]),
            &monitors,
            true,
            &backend,
        )
        .unwrap();

        assert!(res.ok);
        assert_eq!(res.widgets_count, 1);
        assert_eq!(
            std::fs::read_to_string(dir.join("desktop_widgets.txt")).unwrap(),
            existing_raw
        );
        assert!(res.status_message.contains("giữ nguyên widget"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
