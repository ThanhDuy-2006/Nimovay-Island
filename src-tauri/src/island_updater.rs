use ed25519_dalek::{Signature, VerifyingKey};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use winreg::enums::*;
use winreg::RegKey;

use crate::island_system::{is_newer_version, parse_semver};

const CREATE_NO_WINDOW: u32 = 0x08000000;
const MANIFEST_ASSET_NAME: &str = "nimovay-update-manifest.json";
const MAX_MANIFEST_BYTES: usize = 512 * 1024;
const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;
const ALLOWED_UPDATE_HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "raw.githubusercontent.com",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallMode {
    Installed,
    Portable,
}

impl InstallMode {
    pub fn as_str(self) -> &'static str {
        match self {
            InstallMode::Installed => "installed",
            InstallMode::Portable => "portable",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateAssetInfo {
    pub name: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SignedManifestAssets {
    pub installed: Option<UpdateAssetInfo>,
    pub portable: Option<UpdateAssetInfo>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SignedUpdateManifest {
    pub schema: String,
    pub version: String,
    pub channel: String,
    pub published_at: String,
    pub notes: String,
    pub assets: SignedManifestAssets,
    pub signature: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct UpdateCheckResult {
    pub current: String,
    pub latest: String,
    pub has_update: bool,
    pub published_at: String,
    pub page_url: String,
    pub notes: String,
    pub install_mode: String,
    pub build_channel: String,
    pub is_personal: bool,
    pub can_auto_update: bool,
    pub manifest_verified: bool,
    pub manifest_error: Option<String>,
    pub asset_name: String,
    pub asset_url: String,
    pub asset_size: u64,
    pub asset_sha256: String,
    pub error: Option<String>,
    pub error_kind: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct UpdateProgressEvent {
    pub stage: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub version: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UpdateRecoveryNotice {
    pub from_version: String,
    pub to_version: String,
    pub recovered_from_failure: bool,
    pub succeeded: bool,
    pub backup_path: Option<String>,
    pub message: String,
    pub timestamp: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct UpdateStatusSnapshot {
    pub stage: String,
    pub current: String,
    pub install_mode: String,
    pub build_channel: String,
    pub is_personal: bool,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub staged_version: Option<String>,
    pub staged_path: Option<String>,
    pub staged_asset_name: Option<String>,
    pub staging_dir: String,
    pub last_recovery: Option<UpdateRecoveryNotice>,
    pub error: Option<String>,
    pub error_kind: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PendingUpdateMarker {
    from_version: String,
    to_version: String,
    install_mode: String,
    staged_path: String,
    backup_path: Option<String>,
    started_at: u64,
}

#[derive(Default)]
struct UpdaterRuntimeState {
    stage: String,
    downloaded_bytes: u64,
    total_bytes: u64,
    staged_version: Option<String>,
    staged_path: Option<PathBuf>,
    staged_sha256: Option<String>,
    staged_asset_name: Option<String>,
    staged_install_mode: Option<InstallMode>,
    last_check: Option<UpdateCheckResult>,
    last_recovery: Option<UpdateRecoveryNotice>,
    error: Option<String>,
    error_kind: Option<String>,
    cancel_flag: Option<Arc<AtomicBool>>,
    download_busy: bool,
}

static UPDATER_STATE: OnceLock<Mutex<UpdaterRuntimeState>> = OnceLock::new();

fn state_lock() -> &'static Mutex<UpdaterRuntimeState> {
    UPDATER_STATE.get_or_init(|| {
        Mutex::new(UpdaterRuntimeState {
            stage: "idle".into(),
            ..Default::default()
        })
    })
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn current_build_channel() -> &'static str {
    match option_env!("NIMOVAY_BUILD_CHANNEL") {
        Some("personal") => "personal",
        _ => "public",
    }
}

pub fn is_personal_build() -> bool {
    current_build_channel() == "personal"
}

pub fn configured_update_public_key_hex() -> &'static str {
    option_env!("NIMOVAY_UPDATE_PUBLIC_KEY")
        .unwrap_or("")
        .trim()
}

fn normalize_dir_for_compare(p: &Path) -> String {
    p.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .trim_end_matches(['\\', '/'])
        .to_lowercase()
}

pub fn classify_install_mode(
    _exe_dir: &Path,
    has_portable_marker: bool,
    matches_uninstall_reg: bool,
    under_program_dirs: bool,
    has_local_settings: bool,
    dir_writable: bool,
) -> InstallMode {
    if has_portable_marker {
        return InstallMode::Portable;
    }
    if matches_uninstall_reg || under_program_dirs {
        return InstallMode::Installed;
    }
    if has_local_settings || dir_writable {
        return InstallMode::Portable;
    }
    InstallMode::Installed
}

fn is_under_standard_install_dir(exe_dir: &Path) -> bool {
    let norm = normalize_dir_for_compare(exe_dir);
    for env_key in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(base) = std::env::var(env_key) {
            let b = normalize_dir_for_compare(Path::new(&base));
            if !b.is_empty() && norm.starts_with(&b) {
                return true;
            }
        }
    }
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let progs = Path::new(&local_app).join("Programs");
        let b = normalize_dir_for_compare(&progs);
        if !b.is_empty() && norm.starts_with(&b) {
            return true;
        }
    }
    false
}

fn uninstall_registry_matches_dir(exe_dir: &Path) -> bool {
    let target = normalize_dir_for_compare(exe_dir);
    if target.is_empty() {
        return false;
    }
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let root = RegKey::predef(hive);
        for sub in [
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ] {
            let Ok(uninst) = root.open_subkey(sub) else {
                continue;
            };
            for key_name in uninst.enum_keys().flatten() {
                let Ok(app_key) = uninst.open_subkey(&key_name) else {
                    continue;
                };
                let display: String = app_key.get_value("DisplayName").unwrap_or_default();
                if !display.to_lowercase().contains("nimovay") && !key_name.to_lowercase().contains("nimovay") {
                    continue;
                }
                let loc: String = app_key.get_value("InstallLocation").unwrap_or_default();
                if !loc.is_empty() && normalize_dir_for_compare(Path::new(loc.trim_matches('"'))) == target {
                    return true;
                }
                let uninst_str: String = app_key.get_value("UninstallString").unwrap_or_default();
                if uninst_str.to_lowercase().contains(&target) {
                    return true;
                }
            }
        }
    }
    false
}

fn is_dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".nimovay-write-probe-{}.tmp", std::process::id()));
    match File::create(&probe) {
        Ok(f) => {
            drop(f);
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

pub fn detect_install_mode_for_exe(exe_path: &Path) -> InstallMode {
    let Some(exe_dir) = exe_path.parent() else {
        return InstallMode::Installed;
    };
    let has_marker = exe_dir.join("nimovay.portable").is_file();
    let matches_reg = uninstall_registry_matches_dir(exe_dir);
    let under_prog = is_under_standard_install_dir(exe_dir);
    let has_local_settings = exe_dir.join("settings.txt").is_file();
    let writable = if matches_reg || under_prog {
        false
    } else {
        is_dir_writable(exe_dir)
    };
    classify_install_mode(
        exe_dir,
        has_marker,
        matches_reg,
        under_prog,
        has_local_settings,
        writable,
    )
}

pub fn detect_install_mode() -> InstallMode {
    match std::env::current_exe() {
        Ok(exe) => detect_install_mode_for_exe(&exe),
        Err(_) => InstallMode::Installed,
    }
}

pub fn staging_root_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("updates").join("staging")
}

fn updates_root_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("updates")
}

pub fn validate_repo_slug(repo: Option<&str>) -> Result<String, String> {
    let raw = repo.unwrap_or("").trim();
    if raw.is_empty() {
        return Err("Chưa cấu hình kho phát hành cập nhật".into());
    }
    if raw.contains("..") || raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Định dạng kho phát hành không hợp lệ".into());
    }
    let Some((owner, name)) = raw.split_once('/') else {
        return Err("Định dạng kho phát hành phải là owner/repo".into());
    };
    let valid_part = |p: &str| {
        !p.is_empty()
            && !p.contains('/')
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    if !valid_part(owner) || !valid_part(name) {
        return Err("Định dạng kho phát hành không hợp lệ".into());
    }
    Ok(format!("{owner}/{name}"))
}

pub fn validate_update_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        return Err("URL cập nhật không hợp lệ".into());
    }
    let parsed = reqwest::Url::parse(trimmed).map_err(|_| "URL cập nhật không hợp lệ".to_string())?;
    if parsed.scheme() != "https" {
        return Err("Chỉ cho phép tải bản cập nhật qua HTTPS".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URL cập nhật không được chứa thông tin đăng nhập".into());
    }
    let host = parsed
        .host_str()
        .map(|h| h.to_ascii_lowercase())
        .unwrap_or_default();
    if !ALLOWED_UPDATE_HOSTS.iter().any(|allowed| host == *allowed) {
        return Err(format!("Nguồn tải không nằm trong danh sách tin cậy: {host}"));
    }
    Ok(parsed.to_string())
}

pub fn decode_hex(raw: &str) -> Result<Vec<u8>, String> {
    let s = raw.trim();
    if s.len() % 2 != 0 {
        return Err("Chuỗi hex không hợp lệ".into());
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    for chunk in bytes.chunks_exact(2) {
        let hi = (chunk[0] as char)
            .to_digit(16)
            .ok_or_else(|| "Ký tự hex không hợp lệ".to_string())?;
        let lo = (chunk[1] as char)
            .to_digit(16)
            .ok_or_else(|| "Ký tự hex không hợp lệ".to_string())?;
        out.push(((hi << 4) | lo) as u8);
    }
    Ok(out)
}

pub fn encode_hex(bytes: &[u8]) -> String {
    const LUT: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(LUT[(b >> 4) as usize] as char);
        out.push(LUT[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn canonical_manifest_message(m: &SignedUpdateManifest) -> String {
    let fmt_asset = |opt: &Option<UpdateAssetInfo>| -> String {
        match opt {
            Some(a) => format!(
                "{}|{}|{}|{}",
                a.name.trim(),
                a.url.trim(),
                a.sha256.trim().to_ascii_lowercase(),
                a.size
            ),
            None => "none".into(),
        }
    };
    format!(
        "nimovay-update-v1\nversion={}\nchannel={}\npublished_at={}\ninstalled={}\nportable={}\n",
        m.version.trim(),
        m.channel.trim(),
        m.published_at.trim(),
        fmt_asset(&m.assets.installed),
        fmt_asset(&m.assets.portable)
    )
}

pub fn verify_manifest_signature_with_key(
    manifest: &SignedUpdateManifest,
    pubkey_hex: &str,
) -> Result<(), String> {
    if manifest.schema.trim() != "nimovay-update-manifest-v1" {
        return Err("Định dạng manifest cập nhật không được hỗ trợ".into());
    }
    let pk_bytes = decode_hex(pubkey_hex)
        .map_err(|_| "Khóa xác minh cập nhật chưa được cấu hình hợp lệ".to_string())?;
    let pk_arr: [u8; 32] = pk_bytes
        .try_into()
        .map_err(|_| "Độ dài khóa công khai Ed25519 không hợp lệ".to_string())?;
    let verifying_key = VerifyingKey::from_bytes(&pk_arr)
        .map_err(|_| "Khóa công khai Ed25519 không hợp lệ".to_string())?;

    let sig_bytes = decode_hex(&manifest.signature)
        .map_err(|_| "Chữ ký manifest không đúng định dạng hex".to_string())?;
    let sig_arr: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| "Độ dài chữ ký Ed25519 không hợp lệ".to_string())?;
    let sig = Signature::from_bytes(&sig_arr);

    let msg = canonical_manifest_message(manifest);
    verifying_key
        .verify_strict(msg.as_bytes(), &sig)
        .map_err(|_| "Chữ ký gói cập nhật không khớp với nhà phát hành".to_string())
}

pub fn verify_downloaded_file(
    path: &Path,
    expected_sha256_hex: &str,
    expected_size: u64,
    expect_zip: bool,
) -> Result<(), String> {
    let mut file = File::open(path).map_err(|e| format!("Không thể mở tệp đã tải: {e}"))?;
    let meta_len = file
        .metadata()
        .map_err(|e| format!("Không thể đọc kích thước tệp đã tải: {e}"))?
        .len();
    if meta_len == 0 || meta_len > MAX_DOWNLOAD_BYTES {
        return Err("Kích thước gói cập nhật không hợp lệ".into());
    }
    if expected_size > 0 && meta_len != expected_size {
        return Err(format!(
            "Dung lượng tệp không khớp ({meta_len} byte so với {expected_size} byte)"
        ));
    }

    let mut header = [0u8; 4];
    use std::io::Read;
    let n = file.read(&mut header).unwrap_or(0);
    if n < 2 {
        return Err("Tệp tải về bị hỏng hoặc quá nhỏ".into());
    }
    if expect_zip {
        if n < 4 || &header != b"PK\x03\x04" {
            return Err("Gói cập nhật portable không đúng định dạng ZIP hợp lệ".into());
        }
    } else if &header[0..2] != b"MZ" {
        return Err("Trình cài đặt cập nhật không đúng định dạng thực thi Windows hợp lệ".into());
    }

    use std::io::Seek;
    file.seek(std::io::SeekFrom::Start(0))
        .map_err(|e| format!("Lỗi đọc lại tệp tải về: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let read = file
            .read(&mut buf)
            .map_err(|e| format!("Lỗi băm SHA-256 tệp tải về: {e}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    let actual_hex = encode_hex(&hasher.finalize());
    let expected_norm = expected_sha256_hex.trim().to_ascii_lowercase();
    if expected_norm.len() != 64 || actual_hex != expected_norm {
        return Err("Mã kiểm tra SHA-256 của gói cập nhật không khớp".into());
    }
    Ok(())
}

pub fn is_allowed_update_redirect_url(url: &reqwest::Url) -> bool {
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let Some(host) = url.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    ALLOWED_UPDATE_HOSTS.iter().any(|allowed| host == *allowed)
}

fn build_http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(180))
        .user_agent(format!("Nimovay/{}", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 6 {
                return attempt.error("Quá nhiều lần chuyển hướng khi tải bản cập nhật");
            }
            if !is_allowed_update_redirect_url(attempt.url()) {
                return attempt.error("Chuyển hướng tới nguồn không nằm trong danh sách tin cậy");
            }
            attempt.follow()
        }))
        .build()
        .map_err(|e| format!("Không thể khởi tạo HTTP client: {e}"))
}

pub async fn check_app_update_async(
    repo: Option<String>,
    current_ver: &str,
) -> UpdateCheckResult {
    let install_mode = detect_install_mode();
    let build_channel = current_build_channel().to_string();
    let is_personal = is_personal_build();

    let base_err = |msg: String, kind: &str, page_url: String| UpdateCheckResult {
        current: current_ver.to_string(),
        latest: current_ver.to_string(),
        has_update: false,
        published_at: String::new(),
        page_url,
        notes: String::new(),
        install_mode: install_mode.as_str().into(),
        build_channel: build_channel.clone(),
        is_personal,
        can_auto_update: false,
        manifest_verified: false,
        manifest_error: None,
        asset_name: String::new(),
        asset_url: String::new(),
        asset_size: 0,
        asset_sha256: String::new(),
        error: Some(msg),
        error_kind: Some(kind.into()),
    };

    let repo_slug = match validate_repo_slug(repo.as_deref()) {
        Ok(s) => s,
        Err(msg) => return base_err(msg, "config", String::new()),
    };
    let releases_fallback = format!("https://github.com/{repo_slug}/releases");
    let api_url = format!("https://api.github.com/repos/{repo_slug}/releases/latest");
    let client = match build_http_client() {
        Ok(c) => c,
        Err(e) => return base_err(e, "network", releases_fallback),
    };

    let resp = match client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    {
        Ok(r) => r,
        Err(_) => return base_err("Không thể kết nối máy chủ phát hành GitHub".into(), "network", releases_fallback),
    };
    if resp.status().as_u16() == 404 {
        return base_err(
            "Chưa có bản phát hành công khai trên GitHub".into(),
            "not_found",
            releases_fallback,
        );
    }
    if !resp.status().is_success() {
        return base_err(
            format!("Máy chủ phát hành trả về mã HTTP {}", resp.status().as_u16()),
            "network",
            releases_fallback,
        );
    }
    let json: serde_json::Value = match resp.json().await {
        Ok(v) => v,
        Err(_) => return base_err("Phản hồi phát hành không hợp lệ".into(), "network", releases_fallback),
    };
    let Some(tag) = json.get("tag_name").and_then(|v| v.as_str()) else {
        return base_err("Không tìm thấy thông tin phiên bản trong bản phát hành".into(), "not_found", releases_fallback);
    };

    let clean = tag.trim_start_matches(['v', 'V']).to_string();
    let page_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .and_then(|u| validate_update_url(u).ok())
        .unwrap_or(releases_fallback);
    let published_at = json
        .get("published_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let release_notes: String = json
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .chars()
        .take(4096)
        .collect();
    let has_update = is_newer_version(&clean, current_ver);

    let mut manifest_verified = false;
    let mut manifest_error: Option<String> = None;
    let mut chosen_asset: Option<UpdateAssetInfo> = None;
    let mut final_notes = release_notes;
    let mut final_published = published_at;

    if has_update {
        let manifest_url = json
            .get("assets")
            .and_then(|v| v.as_array())
            .and_then(|arr| {
                arr.iter().find_map(|item| {
                    let name = item.get("name")?.as_str()?;
                    if name == MANIFEST_ASSET_NAME {
                        item.get("browser_download_url")?.as_str().map(str::to_string)
                    } else {
                        None
                    }
                })
            });

        if let Some(m_url) = manifest_url {
            match validate_update_url(&m_url) {
                Ok(safe_url) => match client.get(&safe_url).send().await {
                    Ok(m_resp) if m_resp.status().is_success() => {
                        match m_resp.bytes().await {
                            Ok(raw_bytes) if raw_bytes.len() <= MAX_MANIFEST_BYTES => {
                                match serde_json::from_slice::<SignedUpdateManifest>(&raw_bytes) {
                                    Ok(manifest) => {
                                        let pub_hex = configured_update_public_key_hex();
                                        if pub_hex.is_empty() {
                                            manifest_error = Some(
                                                "Bản build hiện tại chưa nhúng khóa xác minh chữ ký phát hành".into(),
                                            );
                                        } else if let Err(sig_err) = verify_manifest_signature_with_key(&manifest, pub_hex) {
                                            manifest_error = Some(sig_err);
                                        } else if manifest.version.trim().trim_start_matches(['v', 'V']) != clean {
                                            manifest_error = Some("Phiên bản trong manifest không khớp thẻ phát hành".into());
                                        } else {
                                            let picked = match install_mode {
                                                InstallMode::Installed => manifest.assets.installed.clone(),
                                                InstallMode::Portable => manifest.assets.portable.clone(),
                                            };
                                            match picked {
                                                Some(asset) if validate_update_url(&asset.url).is_ok() && asset.sha256.trim().len() == 64 => {
                                                    manifest_verified = true;
                                                    if !manifest.notes.trim().is_empty() {
                                                        final_notes = manifest.notes.chars().take(4096).collect();
                                                    }
                                                    if !manifest.published_at.trim().is_empty() {
                                                        final_published = manifest.published_at.clone();
                                                    }
                                                    chosen_asset = Some(asset);
                                                }
                                                _ => {
                                                    manifest_error = Some("Gói cài đặt phù hợp chế độ chạy không hợp lệ trong manifest".into());
                                                }
                                            }
                                        }
                                    }
                                    Err(_) => {
                                        manifest_error = Some("Không thể phân tích manifest cập nhật đã tải".into());
                                    }
                                }
                            }
                            _ => {
                                manifest_error = Some("Manifest cập nhật vượt quá dung lượng cho phép hoặc bị gián đoạn".into());
                            }
                        }
                    }
                    _ => {
                        manifest_error = Some("Không thể tải manifest xác minh cập nhật".into());
                    }
                },
                Err(e) => manifest_error = Some(e),
            }
        } else {
            manifest_error = Some("Bản phát hành chưa kèm manifest xác minh chữ ký".into());
        }
    }

    let can_auto_update = has_update && manifest_verified && chosen_asset.is_some();
    let asset = chosen_asset.unwrap_or_default();

    let result = UpdateCheckResult {
        current: current_ver.to_string(),
        latest: clean,
        has_update,
        published_at: final_published,
        page_url,
        notes: final_notes,
        install_mode: install_mode.as_str().into(),
        build_channel,
        is_personal,
        can_auto_update,
        manifest_verified,
        manifest_error: manifest_error.clone(),
        asset_name: asset.name,
        asset_url: asset.url,
        asset_size: asset.size,
        asset_sha256: asset.sha256,
        error: None,
        error_kind: if has_update && !manifest_verified {
            Some("verify".into())
        } else {
            None
        },
    };

    if let Ok(mut st) = state_lock().lock() {
        st.last_check = Some(result.clone());
        st.stage = if !result.has_update {
            "up_to_date".into()
        } else if result.manifest_verified {
            "available".into()
        } else {
            "verify_error".into()
        };
        st.error = result.manifest_error.clone();
        st.error_kind = result.error_kind.clone();
    }
    result
}

pub fn sanitize_ps_single_quoted(raw: &str) -> String {
    format!("'{}'", raw.replace('\'', "''"))
}

fn compute_file_sha256_hex(path: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut file = File::open(path).map_err(|e| format!("Không thể mở gói cập nhật: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("Lỗi đọc gói cập nhật: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(encode_hex(&hasher.finalize()))
}

pub fn build_installed_updater_ps1(
    app_pid: u32,
    installer_path: &Path,
    expected_sha256: &str,
    relaunch_exe: &Path,
    needs_elevation: bool,
) -> String {
    let inst_q = sanitize_ps_single_quoted(&installer_path.to_string_lossy());
    let exe_q = sanitize_ps_single_quoted(&relaunch_exe.to_string_lossy());
    let hash_q = sanitize_ps_single_quoted(&expected_sha256.trim().to_ascii_lowercase());
    let run_stmt = if needs_elevation {
        "$proc = Start-Process -FilePath $inst -ArgumentList '/S' -Verb RunAs -Wait -PassThru -ErrorAction Stop".to_string()
    } else {
        "$proc = Start-Process -FilePath $inst -ArgumentList '/S' -Wait -PassThru -ErrorAction Stop".to_string()
    };
    format!(
        "$ErrorActionPreference = 'Stop'\r\n\
         $appPid = {app_pid}\r\n\
         $inst = {inst_q}\r\n\
         $expectedSha256 = {hash_q}\r\n\
         $exe = {exe_q}\r\n\
         for ($i = 0; $i -lt 50; $i++) {{\r\n\
           if (-not (Get-Process -Id $appPid -ErrorAction SilentlyContinue)) {{ break }}\r\n\
           Start-Sleep -Milliseconds 300\r\n\
         }}\r\n\
         try {{\r\n\
           if ([string]::IsNullOrWhiteSpace($expectedSha256) -or $expectedSha256.Length -ne 64) {{ throw 'Missing expected SHA-256' }}\r\n\
           $actualHash = (Get-FileHash -LiteralPath $inst -Algorithm SHA256 -ErrorAction Stop).Hash.ToLowerInvariant()\r\n\
           if ($actualHash -ne $expectedSha256) {{ throw 'Staged installer SHA-256 mismatch' }}\r\n\
           {run_stmt}\r\n\
         }} catch {{}}\r\n\
         if (Test-Path -LiteralPath $exe) {{\r\n\
           Start-Process -FilePath $exe -WorkingDirectory (Split-Path -Parent $exe) | Out-Null\r\n\
         }}\r\n"
    )
}

pub fn build_portable_updater_ps1(
    app_pid: u32,
    staged_zip: &Path,
    expected_sha256: &str,
    target_dir: &Path,
    current_exe: &Path,
) -> String {
    let zip_q = sanitize_ps_single_quoted(&staged_zip.to_string_lossy());
    let dir_q = sanitize_ps_single_quoted(&target_dir.to_string_lossy());
    let exe_q = sanitize_ps_single_quoted(&current_exe.to_string_lossy());
    let hash_q = sanitize_ps_single_quoted(&expected_sha256.trim().to_ascii_lowercase());
    format!(
        "$ErrorActionPreference = 'Stop'\r\n\
         $appPid = {app_pid}\r\n\
         $zip = {zip_q}\r\n\
         $expectedSha256 = {hash_q}\r\n\
         $targetDir = {dir_q}\r\n\
         $exe = {exe_q}\r\n\
         $bak = \"$exe.bak\"\r\n\
         $unpack = Join-Path ([System.IO.Path]::GetDirectoryName($zip)) 'unpacked'\r\n\
         for ($i = 0; $i -lt 60; $i++) {{\r\n\
           if (-not (Get-Process -Id $appPid -ErrorAction SilentlyContinue)) {{ break }}\r\n\
           Start-Sleep -Milliseconds 300\r\n\
         }}\r\n\
         if (Test-Path -LiteralPath $unpack) {{ Remove-Item -LiteralPath $unpack -Recurse -Force -ErrorAction SilentlyContinue }}\r\n\
         try {{\r\n\
           if ([string]::IsNullOrWhiteSpace($expectedSha256) -or $expectedSha256.Length -ne 64) {{ throw 'Missing expected SHA-256' }}\r\n\
           $actualHash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256 -ErrorAction Stop).Hash.ToLowerInvariant()\r\n\
           if ($actualHash -ne $expectedSha256) {{ throw 'Staged zip SHA-256 mismatch' }}\r\n\
           Expand-Archive -LiteralPath $zip -DestinationPath $unpack -Force\r\n\
           $newExe = Get-ChildItem -LiteralPath $unpack -Filter 'Nimovay.exe' -Recurse | Select-Object -First 1\r\n\
           if (-not $newExe) {{ $newExe = Get-ChildItem -LiteralPath $unpack -Filter '*.exe' -Recurse | Select-Object -First 1 }}\r\n\
           if (-not $newExe) {{ throw 'Portable package missing executable' }}\r\n\
           $srcRoot = $newExe.Directory.FullName\r\n\
           if (Test-Path -LiteralPath $bak) {{ Remove-Item -LiteralPath $bak -Force -ErrorAction SilentlyContinue }}\r\n\
           if (Test-Path -LiteralPath $exe) {{ Move-Item -LiteralPath $exe -Destination $bak -Force }}\r\n\
           $preserve = @('settings.txt','todo.txt','notes.txt','dock_pins.txt','cc_layout.txt','desktop_widgets.txt','quick_actions.txt','water.txt','focus.txt','music_library.json','music_account.dat','google_tasks.txt','google_calendar.txt','calendar_store.json','calendar_events.txt','google_client_secret.dat','nimovay.portable','updates')\r\n\
           Get-ChildItem -LiteralPath $srcRoot -Force | ForEach-Object {{\r\n\
             if ($preserve -contains $_.Name) {{ return }}\r\n\
             $dest = Join-Path $targetDir $_.Name\r\n\
             Copy-Item -LiteralPath $_.FullName -Destination $dest -Recurse -Force\r\n\
           }}\r\n\
           Start-Process -FilePath $exe -WorkingDirectory $targetDir | Out-Null\r\n\
         }} catch {{\r\n\
           if ((Test-Path -LiteralPath $bak) -and (-not (Test-Path -LiteralPath $exe))) {{\r\n\
             Move-Item -LiteralPath $bak -Destination $exe -Force -ErrorAction SilentlyContinue\r\n\
           }}\r\n\
           if (Test-Path -LiteralPath $exe) {{\r\n\
             Start-Process -FilePath $exe -WorkingDirectory $targetDir | Out-Null\r\n\
           }}\r\n\
         }}\r\n"
    )
}

pub async fn download_app_update_async<F>(
    data_dir: PathBuf,
    target_version: Option<String>,
    allow_personal_override: bool,
    emit_progress: F,
) -> Result<UpdateStatusSnapshot, String>
where
    F: Fn(UpdateProgressEvent) + Send + Sync + 'static,
{
    let checked = {
        let mut st = state_lock().lock().map_err(|_| "Lỗi khóa trạng thái updater".to_string())?;
        if st.download_busy {
            return Err("Đang có tiến trình tải cập nhật khác".into());
        }
        let check = st
            .last_check
            .clone()
            .ok_or_else(|| "Vui lòng kiểm tra phiên bản mới trước khi tải".to_string())?;
        if !check.has_update || !check.manifest_verified || check.asset_url.is_empty() {
            return Err(
                check
                    .manifest_error
                    .unwrap_or_else(|| "Chưa có gói cập nhật hợp lệ đã xác minh".into()),
            );
        }
        if let Some(req_v) = target_version.as_deref() {
            if req_v.trim().trim_start_matches(['v', 'V']) != check.latest {
                return Err("Phiên bản yêu cầu không khớp với kết quả kiểm tra mới nhất".into());
            }
        }
        if check.is_personal && !allow_personal_override {
            return Err(
                "Bản build cá nhân đang có khóa/cấu hình riêng. Hãy xác nhận cho phép chuyển sang bản công khai trước khi tải.".into(),
            );
        }
        let cancel = Arc::new(AtomicBool::new(false));
        st.download_busy = true;
        st.cancel_flag = Some(cancel.clone());
        st.stage = "downloading".into();
        st.downloaded_bytes = 0;
        st.total_bytes = check.asset_size;
        st.error = None;
        st.error_kind = None;
        (check, cancel)
    };
    let (check, cancel_flag) = checked;

    let finish_err = |msg: String, kind: &str| {
        if let Ok(mut st) = state_lock().lock() {
            st.download_busy = false;
            st.cancel_flag = None;
            st.stage = if kind == "cancelled" {
                "available".into()
            } else if kind == "verify" {
                "verify_error".into()
            } else {
                "network_error".into()
            };
            st.error = if kind == "cancelled" {
                None
            } else {
                Some(msg.clone())
            };
            st.error_kind = if kind == "cancelled" {
                None
            } else {
                Some(kind.into())
            };
        }
        Err(msg)
    };

    let safe_url = match validate_update_url(&check.asset_url) {
        Ok(u) => u,
        Err(e) => return finish_err(e, "verify"),
    };
    let safe_file_name = Path::new(&check.asset_name)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty() && !s.contains(".."))
        .unwrap_or("nimovay-update.bin")
        .to_string();

    let version_dir = staging_root_dir(&data_dir).join(&check.latest);
    if let Err(e) = fs::create_dir_all(&version_dir) {
        return finish_err(format!("Không thể tạo thư mục tạm cập nhật: {e}"), "io");
    }
    let final_path = version_dir.join(&safe_file_name);
    let part_path = version_dir.join(format!("{safe_file_name}.part"));
    let _ = fs::remove_file(&part_path);

    let client = match build_http_client() {
        Ok(c) => c,
        Err(e) => return finish_err(e, "network"),
    };
    let resp = match client.get(&safe_url).send().await {
        Ok(r) => r,
        Err(_) => return finish_err("Mất kết nối khi tải gói cập nhật".into(), "network"),
    };
    if !resp.status().is_success() {
        return finish_err(
            format!("Không thể tải gói cập nhật (HTTP {})", resp.status().as_u16()),
            "network",
        );
    }
    let total_bytes = resp.content_length().unwrap_or(check.asset_size);
    if total_bytes > MAX_DOWNLOAD_BYTES {
        return finish_err("Gói cập nhật vượt quá giới hạn dung lượng cho phép".into(), "verify");
    }

    let mut out = match File::create(&part_path) {
        Ok(f) => f,
        Err(e) => return finish_err(format!("Không thể ghi tệp tải về: {e}"), "io"),
    };

    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_emit = Instant::now();
    emit_progress(UpdateProgressEvent {
        stage: "downloading".into(),
        downloaded_bytes: 0,
        total_bytes,
        percent: 0.0,
        version: check.latest.clone(),
        message: "Đang tải gói cập nhật...".into(),
    });

    while let Some(chunk_res) = stream.next().await {
        if cancel_flag.load(Ordering::Acquire) {
            drop(out);
            let _ = fs::remove_file(&part_path);
            return finish_err("Người dùng đã hủy tải cập nhật".into(), "cancelled");
        }
        let chunk = match chunk_res {
            Ok(b) => b,
            Err(_) => {
                drop(out);
                let _ = fs::remove_file(&part_path);
                return finish_err("Tải gói cập nhật bị gián đoạn giữa chừng".into(), "network");
            }
        };
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        if downloaded > MAX_DOWNLOAD_BYTES {
            drop(out);
            let _ = fs::remove_file(&part_path);
            return finish_err("Dữ liệu tải về vượt quá giới hạn an toàn".into(), "verify");
        }
        if let Err(e) = out.write_all(&chunk) {
            drop(out);
            let _ = fs::remove_file(&part_path);
            return finish_err(format!("Lỗi lưu gói cập nhật xuống đĩa: {e}"), "io");
        }
        if last_emit.elapsed() >= Duration::from_millis(120) || (total_bytes > 0 && downloaded >= total_bytes) {
            last_emit = Instant::now();
            if let Ok(mut st) = state_lock().lock() {
                st.downloaded_bytes = downloaded;
                st.total_bytes = total_bytes;
            }
            let pct = if total_bytes > 0 {
                ((downloaded as f64 / total_bytes as f64) * 100.0).min(100.0)
            } else {
                0.0
            };
            emit_progress(UpdateProgressEvent {
                stage: "downloading".into(),
                downloaded_bytes: downloaded,
                total_bytes,
                percent: pct,
                version: check.latest.clone(),
                message: "Đang tải gói cập nhật...".into(),
            });
        }
    }
    let _ = out.flush();
    drop(out);

    emit_progress(UpdateProgressEvent {
        stage: "verifying".into(),
        downloaded_bytes: downloaded,
        total_bytes: total_bytes.max(downloaded),
        percent: 100.0,
        version: check.latest.clone(),
        message: "Đang xác minh SHA-256 và cấu trúc gói cập nhật...".into(),
    });

    let expect_zip = safe_file_name.to_ascii_lowercase().ends_with(".zip");
    if let Err(v_err) = verify_downloaded_file(&part_path, &check.asset_sha256, check.asset_size, expect_zip) {
        let _ = fs::remove_file(&part_path);
        return finish_err(v_err, "verify");
    }

    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }
    if let Err(e) = fs::rename(&part_path, &final_path) {
        let _ = fs::remove_file(&part_path);
        return finish_err(format!("Không thể hoàn tất lưu gói cập nhật: {e}"), "io");
    }

    let mode = if check.install_mode == "portable" {
        InstallMode::Portable
    } else {
        InstallMode::Installed
    };
    if let Ok(mut st) = state_lock().lock() {
        st.download_busy = false;
        st.cancel_flag = None;
        st.stage = "ready".into();
        st.downloaded_bytes = downloaded;
        st.total_bytes = total_bytes.max(downloaded);
        st.staged_version = Some(check.latest.clone());
        st.staged_path = Some(final_path.clone());
        st.staged_sha256 = Some(check.asset_sha256.trim().to_ascii_lowercase());
        st.staged_asset_name = Some(safe_file_name);
        st.staged_install_mode = Some(mode);
        st.error = None;
        st.error_kind = None;
    }

    emit_progress(UpdateProgressEvent {
        stage: "ready".into(),
        downloaded_bytes: downloaded,
        total_bytes: total_bytes.max(downloaded),
        percent: 100.0,
        version: check.latest,
        message: "Đã tải và xác minh xong. Sẵn sàng khởi động lại để cập nhật.".into(),
    });

    Ok(get_update_status_snapshot(data_dir))
}

pub fn cancel_app_update_download() -> bool {
    if let Ok(st) = state_lock().lock() {
        if let Some(flag) = &st.cancel_flag {
            flag.store(true, Ordering::Release);
            return true;
        }
    }
    false
}

pub fn get_update_status_snapshot(data_dir: PathBuf) -> UpdateStatusSnapshot {
    let install_mode = detect_install_mode();
    let st = state_lock().lock().ok();
    match st {
        Some(g) => UpdateStatusSnapshot {
            stage: g.stage.clone(),
            current: env!("CARGO_PKG_VERSION").into(),
            install_mode: install_mode.as_str().into(),
            build_channel: current_build_channel().into(),
            is_personal: is_personal_build(),
            downloaded_bytes: g.downloaded_bytes,
            total_bytes: g.total_bytes,
            staged_version: g.staged_version.clone(),
            staged_path: g.staged_path.as_ref().map(|p| p.to_string_lossy().to_string()),
            staged_asset_name: g.staged_asset_name.clone(),
            staging_dir: staging_root_dir(&data_dir).to_string_lossy().to_string(),
            last_recovery: g.last_recovery.clone(),
            error: g.error.clone(),
            error_kind: g.error_kind.clone(),
        },
        None => UpdateStatusSnapshot {
            stage: "idle".into(),
            current: env!("CARGO_PKG_VERSION").into(),
            install_mode: install_mode.as_str().into(),
            build_channel: current_build_channel().into(),
            is_personal: is_personal_build(),
            downloaded_bytes: 0,
            total_bytes: 0,
            staged_version: None,
            staged_path: None,
            staged_asset_name: None,
            staging_dir: staging_root_dir(&data_dir).to_string_lossy().to_string(),
            last_recovery: None,
            error: None,
            error_kind: None,
        },
    }
}

pub fn create_pre_update_backup(
    data_dir: &Path,
    from_ver: &str,
    to_ver: &str,
) -> Result<PathBuf, String> {
    let backup_dir = updates_root_dir(data_dir)
        .join("backups")
        .join(format!("pre_{from_ver}_to_{to_ver}_{}", now_unix_secs()));
    fs::create_dir_all(&backup_dir).map_err(|e| format!("Không thể tạo thư mục sao lưu: {e}"))?;

    let keep_files = [
        "settings.txt",
        "todo.txt",
        "notes.txt",
        "dock_pins.txt",
        "cc_layout.txt",
        "desktop_widgets.txt",
        "quick_actions.txt",
        "water.txt",
        "focus.txt",
        "music_library.json",
        "music_account.dat",
        "google_tasks.txt",
    ];
    for name in keep_files {
        let src = data_dir.join(name);
        if src.is_file() {
            let _ = fs::copy(&src, backup_dir.join(name));
        }
    }
    Ok(backup_dir)
}

pub fn prepare_update_apply_script(data_dir: &Path) -> Result<(PathBuf, PathBuf), String> {
    let (staged_path, staged_ver, mode, expected_sha256) = {
        let st = state_lock().lock().map_err(|_| "Lỗi khóa trạng thái updater".to_string())?;
        let p = st
            .staged_path
            .clone()
            .filter(|p| p.is_file())
            .ok_or_else(|| "Chưa có gói cập nhật đã tải sẵn sàng".to_string())?;
        let v = st
            .staged_version
            .clone()
            .ok_or_else(|| "Thiếu thông tin phiên bản cập nhật".to_string())?;
        let h = st
            .staged_sha256
            .clone()
            .filter(|h| h.trim().len() == 64)
            .ok_or_else(|| "Thiếu mã SHA-256 xác minh gói cập nhật".to_string())?;
        let m = st.staged_install_mode.unwrap_or_else(detect_install_mode);
        (p, v, m, h)
    };

    let expect_zip = staged_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    verify_downloaded_file(&staged_path, &expected_sha256, 0, expect_zip)?;
    let verified_sha256 = compute_file_sha256_hex(&staged_path)?;
    if verified_sha256 != expected_sha256 {
        return Err("Phát hiện gói cập nhật bị thay đổi trước khi áp dụng".to_string());
    }

    let current_ver = env!("CARGO_PKG_VERSION");
    let backup_dir = create_pre_update_backup(data_dir, current_ver, &staged_ver)?;
    let exe_path = std::env::current_exe().map_err(|e| format!("Không xác định được đường dẫn ứng dụng: {e}"))?;
    let exe_dir = exe_path
        .parent()
        .ok_or_else(|| "Không xác định được thư mục ứng dụng".to_string())?;

    let helper_dir = updates_root_dir(data_dir).join("runner");
    fs::create_dir_all(&helper_dir).map_err(|e| format!("Không tạo được thư mục runner: {e}"))?;
    let ps1_path = helper_dir.join("apply_nimovay_update.ps1");
    let script = match mode {
        InstallMode::Installed => {
            let needs_elev = !is_dir_writable(exe_dir);
            build_installed_updater_ps1(
                std::process::id(),
                &staged_path,
                &verified_sha256,
                &exe_path,
                needs_elev,
            )
        }
        InstallMode::Portable => build_portable_updater_ps1(
            std::process::id(),
            &staged_path,
            &verified_sha256,
            exe_dir,
            &exe_path,
        ),
    };
    crate::atomic_write_file(&ps1_path, script.as_bytes())
        .map_err(|e| format!("Không thể ghi script cập nhật: {e}"))?;

    let pending = PendingUpdateMarker {
        from_version: current_ver.into(),
        to_version: staged_ver,
        install_mode: mode.as_str().into(),
        staged_path: staged_path.to_string_lossy().to_string(),
        backup_path: Some(backup_dir.to_string_lossy().to_string()),
        started_at: now_unix_secs(),
    };
    let marker_path = updates_root_dir(data_dir).join("pending_update.json");
    if let Ok(raw) = serde_json::to_string_pretty(&pending) {
        let _ = crate::atomic_write_file(&marker_path, raw.as_bytes());
    }

    Ok((ps1_path, staged_path))
}

pub fn spawn_prepared_update_helper(ps1_path: &Path) -> Result<(), String> {
    let ps_exe = crate::system32_binary(r"WindowsPowerShell\v1.0\powershell.exe");
    std::process::Command::new(ps_exe)
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(ps1_path)
        .spawn()
        .map_err(|e| format!("Không thể khởi chạy tiến trình cập nhật tách rời: {e}"))?;
    Ok(())
}

pub fn check_startup_recovery(data_dir: &Path) -> Option<UpdateRecoveryNotice> {
    let marker_path = updates_root_dir(data_dir).join("pending_update.json");
    let current_ver = env!("CARGO_PKG_VERSION");

    if let Ok(exe) = std::env::current_exe() {
        let bak = PathBuf::from(format!("{}.bak", exe.to_string_lossy()));
        if bak.is_file() {
            let _ = fs::remove_file(&bak);
        }
    }

    if !marker_path.is_file() {
        return None;
    }
    let raw = fs::read_to_string(&marker_path).ok()?;
    let pending: PendingUpdateMarker = serde_json::from_str(&raw).ok()?;
    let _ = fs::remove_file(&marker_path);

    let same_or_newer = !is_newer_version(&pending.to_version, current_ver)
        && parse_semver(current_ver) >= parse_semver(&pending.to_version);

    let notice = if same_or_newer {
        let _ = fs::remove_dir_all(staging_root_dir(data_dir).join(&pending.to_version));
        UpdateRecoveryNotice {
            from_version: pending.from_version,
            to_version: pending.to_version.clone(),
            recovered_from_failure: false,
            succeeded: true,
            backup_path: pending.backup_path,
            message: format!("Đã cập nhật Nimovay lên phiên bản {} và giữ nguyên dữ liệu.", pending.to_version),
            timestamp: now_unix_secs(),
        }
    } else {
        UpdateRecoveryNotice {
            from_version: pending.from_version,
            to_version: pending.to_version.clone(),
            recovered_from_failure: true,
            succeeded: false,
            backup_path: pending.backup_path,
            message: format!(
                "Quá trình cài đặt lên {} chưa hoàn tất; đã phục hồi an toàn về bản {} với nguyên dữ liệu của bạn.",
                pending.to_version, current_ver
            ),
            timestamp: now_unix_secs(),
        }
    };

    if let Ok(mut st) = state_lock().lock() {
        st.last_recovery = Some(notice.clone());
    }
    Some(notice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn test_temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "nimovay_updater_test_{}_{}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn install_mode_classification_matches_portable_vs_installed() {
        let d = Path::new(r"C:\Apps\Nimovay");
        assert_eq!(classify_install_mode(d, true, false, false, false, false), InstallMode::Portable);
        assert_eq!(classify_install_mode(d, false, true, false, false, true), InstallMode::Installed);
        assert_eq!(classify_install_mode(d, false, false, true, false, false), InstallMode::Installed);
        assert_eq!(classify_install_mode(d, false, false, false, true, true), InstallMode::Portable);
        assert_eq!(classify_install_mode(d, false, false, false, false, true), InstallMode::Portable);
        assert_eq!(classify_install_mode(d, false, false, false, false, false), InstallMode::Installed);
    }

    #[test]
    fn url_and_repo_validation_enforce_https_allowlist() {
        assert_eq!(validate_repo_slug(Some("owner/nimovay")).unwrap(), "owner/nimovay");
        assert!(validate_repo_slug(Some("../evil")).is_err());
        assert!(validate_repo_slug(Some("onlyowner")).is_err());

        assert!(validate_update_url("https://github.com/o/r/releases/download/v1.3.2/app.exe").is_ok());
        assert!(validate_update_url("https://objects.githubusercontent.com/pkg.zip").is_ok());
        assert!(validate_update_url("http://github.com/o/r").is_err());
        assert!(validate_update_url("https://user:pass@github.com/o/r").is_err());
        assert!(validate_update_url("https://evil.example.com/Nimovay.exe").is_err());
    }

    #[test]
    fn ed25519_manifest_signature_verifies_and_rejects_tamper() {
        let sk_bytes = [7u8; 32];
        let sk = SigningKey::from_bytes(&sk_bytes);
        let pk_hex = encode_hex(sk.verifying_key().as_bytes());

        let mut manifest = SignedUpdateManifest {
            schema: "nimovay-update-manifest-v1".into(),
            version: "1.3.2".into(),
            channel: "public".into(),
            published_at: "2026-12-06T10:00:00Z".into(),
            notes: "Changelog".into(),
            assets: SignedManifestAssets {
                installed: Some(UpdateAssetInfo {
                    name: "Nimovay_1.3.2_x64-setup.exe".into(),
                    url: "https://github.com/o/r/releases/download/v1.3.2/Nimovay_1.3.2_x64-setup.exe".into(),
                    sha256: "a".repeat(64),
                    size: 1234,
                }),
                portable: Some(UpdateAssetInfo {
                    name: "Nimovay_portable_1.3.2_x64.zip".into(),
                    url: "https://github.com/o/r/releases/download/v1.3.2/Nimovay_portable_1.3.2_x64.zip".into(),
                    sha256: "b".repeat(64),
                    size: 5678,
                }),
            },
            signature: String::new(),
        };
        let msg = canonical_manifest_message(&manifest);
        let sig = sk.sign(msg.as_bytes());
        manifest.signature = encode_hex(&sig.to_bytes());

        assert!(verify_manifest_signature_with_key(&manifest, &pk_hex).is_ok());

        let mut tampered = manifest.clone();
        tampered.assets.portable.as_mut().unwrap().sha256 = "c".repeat(64);
        assert!(verify_manifest_signature_with_key(&tampered, &pk_hex).is_err());

        let wrong_pk = encode_hex(&[9u8; 32]);
        assert!(verify_manifest_signature_with_key(&manifest, &wrong_pk).is_err());
    }

    #[test]
    fn verify_downloaded_file_checks_header_size_and_sha256() {
        let dir = test_temp_dir("verify_file");
        let exe = dir.join("setup.exe");
        let mut payload = Vec::from(&b"MZ\x90\x00hello-nimovay"[..]);
        fs::write(&exe, &payload).unwrap();
        let hash = encode_hex(&Sha256::digest(&payload));

        assert!(verify_downloaded_file(&exe, &hash, payload.len() as u64, false).is_ok());
        assert!(verify_downloaded_file(&exe, &"0".repeat(64), payload.len() as u64, false).is_err());
        assert!(verify_downloaded_file(&exe, &hash, payload.len() as u64 + 1, false).is_err());
        assert!(verify_downloaded_file(&exe, &hash, payload.len() as u64, true).is_err());

        let zip = dir.join("portable.zip");
        payload = Vec::from(&b"PK\x03\x04zip-body"[..]);
        fs::write(&zip, &payload).unwrap();
        let zhash = encode_hex(&Sha256::digest(&payload));
        assert!(verify_downloaded_file(&zip, &zhash, payload.len() as u64, true).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn updater_ps1_scripts_never_touch_explorer_and_preserve_data() {
        let dir = Path::new(r"D:\Portable\Nimovay's App");
        let exe = Path::new(r"D:\Portable\Nimovay's App\Nimovay.exe");
        let zip = Path::new(r"C:\Temp\Nimovay_portable_1.3.2_x64.zip");
        let sha = "a".repeat(64);
        let ps_port = build_portable_updater_ps1(4242, zip, &sha, dir, exe);
        assert!(!ps_port.to_lowercase().contains("explorer"));
        assert!(ps_port.contains("Nimovay''s App"));
        assert!(ps_port.contains("settings.txt"));
        assert!(ps_port.contains("desktop_widgets.txt"));
        assert!(ps_port.contains("google_calendar.txt"));
        assert!(ps_port.contains("Get-FileHash -LiteralPath $zip -Algorithm SHA256"));
        assert!(ps_port.contains(&sha));
        assert!(ps_port.contains("$bak"));

        let ps_inst =
            build_installed_updater_ps1(4242, Path::new(r"C:\Temp\setup.exe"), &sha, exe, false);
        assert!(!ps_inst.to_lowercase().contains("explorer"));
        assert!(ps_inst.contains("'/S'"));
        assert!(ps_inst.contains("Get-FileHash -LiteralPath $inst -Algorithm SHA256"));
        assert!(ps_inst.contains(&sha));
        assert!(ps_inst.contains("Wait"));
    }

    #[test]
    fn update_redirect_validator_pins_https_and_allowed_hosts() {
        assert!(is_allowed_update_redirect_url(
            &reqwest::Url::parse("https://release-assets.githubusercontent.com/a/b.exe").unwrap()
        ));
        assert!(!is_allowed_update_redirect_url(
            &reqwest::Url::parse("http://release-assets.githubusercontent.com/a/b.exe").unwrap()
        ));
        assert!(!is_allowed_update_redirect_url(
            &reqwest::Url::parse("https://evil.example.com/a/b.exe").unwrap()
        ));
        assert!(!is_allowed_update_redirect_url(
            &reqwest::Url::parse("https://127.0.0.1/b.exe").unwrap()
        ));
    }

    #[test]
    fn startup_recovery_handles_success_and_failure_markers() {
        let dir = test_temp_dir("recovery");
        let upd = updates_root_dir(&dir);
        fs::create_dir_all(&upd).unwrap();

        let marker_fail = PendingUpdateMarker {
            from_version: "1.3.1".into(),
            to_version: "9.9.9".into(),
            install_mode: "portable".into(),
            staged_path: "x".into(),
            backup_path: Some("bak".into()),
            started_at: 100,
        };
        fs::write(upd.join("pending_update.json"), serde_json::to_string(&marker_fail).unwrap()).unwrap();
        let n1 = check_startup_recovery(&dir).unwrap();
        assert!(n1.recovered_from_failure);
        assert!(!n1.succeeded);
        assert!(!upd.join("pending_update.json").exists());

        let marker_ok = PendingUpdateMarker {
            from_version: "1.0.0".into(),
            to_version: env!("CARGO_PKG_VERSION").into(),
            install_mode: "installed".into(),
            staged_path: "y".into(),
            backup_path: None,
            started_at: 100,
        };
        fs::write(upd.join("pending_update.json"), serde_json::to_string(&marker_ok).unwrap()).unwrap();
        let n2 = check_startup_recovery(&dir).unwrap();
        assert!(!n2.recovered_from_failure);
        assert!(n2.succeeded);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pre_update_backup_copies_user_data_files() {
        let dir = test_temp_dir("backup");
        fs::write(dir.join("settings.txt"), "{\"theme\":\"dark\"}").unwrap();
        fs::write(dir.join("music_library.json"), "{}").unwrap();
        let bdir = create_pre_update_backup(&dir, "1.3.1", "1.3.2").unwrap();
        assert!(bdir.join("settings.txt").is_file());
        assert!(bdir.join("music_library.json").is_file());
        let _ = fs::remove_dir_all(&dir);
    }
}
