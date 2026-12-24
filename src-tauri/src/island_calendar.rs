use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::time::{Duration, Instant};
use tauri_plugin_opener::OpenerExt;

use crate::{
    app_file_path, atomic_write_file, base64url_no_pad, csprng_bytes, curl_http_json_bearer,
    curl_http_json_bearer_if_match, curl_post_form_secret, dpapi_decrypt_text, dpapi_encrypt_text,
    emit_to_allowed_windows, ensure_window_allowed, fetch_google_user_email,
    load_default_google_oauth_creds, load_settings_google_oauth_creds, now_unix_secs,
    pkce_s256_challenge, url_decode_component, url_encode,
};

const GCAL_SETTINGS_WINDOWS: &[&str] = &["main", "notch_*", "settings"];
const GCAL_WIDGET_WINDOWS: &[&str] = &[
    "main",
    "notch_*",
    "settings",
    "desktop_widgets",
    "desktop_widgets_*",
];
const GCAL_EVENT_LISTENERS: &[&str] = &["settings", "desktop_widgets", "desktop_widgets_*"];
const MAX_EVENTS_PER_CALENDAR: usize = 1500;
const MAX_TOTAL_CALENDAR_EVENTS: usize = 4000;
const GCAL_SCOPES: &str = "https://www.googleapis.com/auth/calendar https://www.googleapis.com/auth/userinfo.email";

static GOOGLE_CALENDAR_AUTH_SEQ: AtomicU64 = AtomicU64::new(0);
static PENDING_OP_SEQ: AtomicU64 = AtomicU64::new(1);
static CALENDAR_STORE_LOCK: Mutex<()> = Mutex::new(());
static GOOGLE_CALENDAR_SYNC_LOCK: Mutex<()> = Mutex::new(());
static GOOGLE_CALENDAR_SYNC_IN_FLIGHT: AtomicBool = AtomicBool::new(false);
static GOOGLE_CALENDAR_SYNC_RESCHEDULE: AtomicBool = AtomicBool::new(false);

fn next_pending_op_id(prefix: &str) -> String {
    format!(
        "{}_{}_{}",
        prefix,
        now_unix_secs(),
        PENDING_OP_SEQ.fetch_add(1, Ordering::Relaxed)
    )
}

fn lock_calendar_store() -> std::sync::MutexGuard<'static, ()> {
    CALENDAR_STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn try_begin_or_reschedule_sync(in_flight: &AtomicBool, reschedule: &AtomicBool) -> bool {
    if in_flight
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        reschedule.store(true, Ordering::Release);
        return false;
    }
    reschedule.store(false, Ordering::Release);
    true
}

pub(crate) fn finish_or_continue_sync(in_flight: &AtomicBool, reschedule: &AtomicBool) -> bool {
    if reschedule.swap(false, Ordering::AcqRel) {
        return true;
    }
    in_flight.store(false, Ordering::Release);
    if reschedule.swap(false, Ordering::AcqRel)
        && in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    {
        return true;
    }
    false
}

pub(crate) fn sanitize_hex_color(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    let hex = s.strip_prefix('#')?;
    if matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(s.to_string())
    } else {
        None
    }
}

pub(crate) fn has_calendar_scope(granted_scope: &str) -> bool {
    let tokens: HashSet<&str> = granted_scope.split_whitespace().collect();
    tokens.contains("https://www.googleapis.com/auth/calendar")
        || (tokens.contains("https://www.googleapis.com/auth/calendar.calendarlist.readonly")
            && tokens.contains("https://www.googleapis.com/auth/calendar.events"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GcalHttpErrorKind {
    ApiDisabled,
    InsufficientPermissions,
    AuthExpired,
    Other,
}

impl GcalHttpErrorKind {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            Self::ApiDisabled => "api_disabled",
            Self::InsufficientPermissions => "insufficient_permissions",
            Self::AuthExpired => "auth_expired",
            Self::Other => "other",
        }
    }
}

const DEFAULT_GCAL_CONSOLE_URL: &str =
    "https://console.cloud.google.com/apis/library/calendar-json.googleapis.com";

fn sanitize_google_console_url(raw: Option<&str>) -> String {
    if let Some(candidate) = raw.map(str::trim) {
        let valid_prefix = candidate.starts_with("https://console.developers.google.com/")
            || candidate.starts_with("https://console.cloud.google.com/");
        if valid_prefix
            && !candidate.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return candidate.to_string();
        }
    }
    DEFAULT_GCAL_CONSOLE_URL.to_string()
}

fn sanitize_short_api_text(raw: &str, max_chars: usize) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= max_chars {
        collapsed
    } else {
        let mut out: String = collapsed.chars().take(max_chars).collect();
        out.push_str("...");
        out
    }
}

pub(crate) fn classify_google_calendar_error(
    status: u16,
    body: &str,
) -> (GcalHttpErrorKind, String, String) {
    let v = serde_json::from_str::<serde_json::Value>(body).ok();
    let err_obj = v.as_ref().and_then(|x| x.get("error"));
    let err_status = err_obj
        .and_then(|e| e.get("status"))
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let err_msg = err_obj
        .and_then(|e| e.get("message"))
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let err_reason = err_obj
        .and_then(|e| e.get("errors"))
        .and_then(|x| x.as_array())
        .and_then(|arr| arr.first())
        .and_then(|item| item.get("reason"))
        .and_then(|x| x.as_str())
        .unwrap_or("");

    let mut detail_service_disabled = false;
    let mut activation_url: Option<&str> = None;
    if let Some(details) = err_obj
        .and_then(|e| e.get("details"))
        .and_then(|x| x.as_array())
    {
        for d in details {
            if d.get("reason").and_then(|x| x.as_str()) == Some("SERVICE_DISABLED") {
                detail_service_disabled = true;
            }
            if activation_url.is_none() {
                if let Some(u) = d
                    .get("metadata")
                    .and_then(|m| m.get("activationUrl"))
                    .and_then(|x| x.as_str())
                {
                    activation_url = Some(u);
                }
            }
        }
    }

    let msg_lower = err_msg.to_ascii_lowercase();
    if err_reason == "accessNotConfigured"
        || detail_service_disabled
        || msg_lower.contains("has not been used in project")
        || msg_lower.contains("is disabled")
    {
        let safe_url = sanitize_google_console_url(activation_url);
        return (
            GcalHttpErrorKind::ApiDisabled,
            "Google Calendar API chưa được bật trên dự án Google Cloud đang dùng (HTTP 403). Hãy bấm mở Google Cloud Console để bật Google Calendar API, chờ 1–2 phút rồi bấm Đồng bộ ngay.".to_string(),
            safe_url,
        );
    }

    if err_reason == "insufficientPermissions"
        || err_reason == "insufficient_scope"
        || err_reason == "ACCESS_TOKEN_SCOPE_INSUFFICIENT"
        || (err_status == "PERMISSION_DENIED"
            && (msg_lower.contains("insufficient authentication scopes")
                || msg_lower.contains("insufficient permission")))
        || msg_lower.contains("insufficient authentication scopes")
        || msg_lower.contains("insufficient permission")
    {
        return (
            GcalHttpErrorKind::InsufficientPermissions,
            "Tài khoản chưa cấp đủ quyền Google Calendar (HTTP 403). Hãy bấm 'Cấp quyền lại' và tích chọn ô quyền xem/sửa Google Calendar khi đăng nhập Google.".to_string(),
            String::new(),
        );
    }

    if status == 401 {
        return (
            GcalHttpErrorKind::AuthExpired,
            "Phiên Google Calendar đã hết hạn (HTTP 401). Vui lòng kết nối lại.".to_string(),
            String::new(),
        );
    }

    let detail_reason = sanitize_short_api_text(err_reason, 60);
    let detail_msg = sanitize_short_api_text(err_msg, 140);
    let detail = match (detail_reason.is_empty(), detail_msg.is_empty()) {
        (false, false) => format!("{}: {}", detail_reason, detail_msg),
        (false, true) => detail_reason,
        (true, false) => detail_msg,
        (true, true) => String::new(),
    };
    let msg = if detail.is_empty() {
        format!("Google Calendar trả về lỗi (HTTP {})", status)
    } else {
        format!("Google Calendar trả về lỗi (HTTP {}): {}", status, detail)
    };
    (GcalHttpErrorKind::Other, msg, String::new())
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct GoogleCalendarConfig {
    pub client_id: String,
    pub client_secret: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: u64,
    pub email: String,
    pub last_sync: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CalendarListEntry {
    pub id: String,
    pub summary: String,
    pub access_role: String,
    pub writable: bool,
    pub selected: bool,
    pub primary: bool,
    pub background_color: String,
}

impl Default for CalendarListEntry {
    fn default() -> Self {
        Self {
            id: "local".to_string(),
            summary: "Lịch trên máy".to_string(),
            access_role: "owner".to_string(),
            writable: true,
            selected: true,
            primary: false,
            background_color: "#0a84ff".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CalendarEventItem {
    pub id: String,
    pub google_id: Option<String>,
    pub calendar_id: String,
    pub etag: Option<String>,
    pub nimovay_event_id: String,
    pub title: String,
    pub all_day: bool,
    pub start_date: String,
    pub end_date: String,
    pub start_time: String,
    pub end_time: String,
    pub timezone: String,
    pub location: String,
    pub description: String,
    pub writable: bool,
    pub color: Option<String>,
    pub updated_at: u64,
    pub local_dirty: bool,
    pub deleted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CalendarConflict {
    pub event_id: String,
    pub calendar_id: String,
    pub google_id: String,
    pub local_event: CalendarEventItem,
    pub remote_event: CalendarEventItem,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PendingCalendarOp {
    pub op_id: String,
    pub kind: String, // "upsert" | "delete"
    pub event_id: String,
    pub calendar_id: String,
    pub google_id: Option<String>,
    pub etag: Option<String>,
    pub force: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CalendarStore {
    pub calendars: Vec<CalendarListEntry>,
    pub events: Vec<CalendarEventItem>,
    pub sync_tokens: HashMap<String, String>,
    pub selected_calendar_ids: Vec<String>,
    pub writable_calendar_id: String,
    pub pending_ops: Vec<PendingCalendarOp>,
    pub conflicts: Vec<CalendarConflict>,
    pub sync_status: String,
    pub last_sync: String,
    pub last_error: String,
    #[serde(default)]
    pub error_kind: String,
    #[serde(default)]
    pub action_url: String,
    pub google_connected: bool,
    pub pending_count: usize,
    #[serde(default)]
    pub user_customized_calendars: bool,
}

impl Default for CalendarStore {
    fn default() -> Self {
        Self {
            calendars: vec![CalendarListEntry::default()],
            events: Vec::new(),
            sync_tokens: HashMap::new(),
            selected_calendar_ids: vec!["local".to_string()],
            writable_calendar_id: "local".to_string(),
            pending_ops: Vec::new(),
            conflicts: Vec::new(),
            sync_status: "idle".to_string(),
            last_sync: String::new(),
            last_error: String::new(),
            error_kind: String::new(),
            action_url: String::new(),
            google_connected: false,
            pending_count: 0,
            user_customized_calendars: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GoogleCalendarStatus {
    pub connected: bool,
    pub email: String,
    pub sync_status: String,
    pub last_sync: String,
    pub last_error: String,
    #[serde(default)]
    pub error_kind: String,
    #[serde(default)]
    pub action_url: String,
    pub calendars: Vec<CalendarListEntry>,
    pub selected_calendar_ids: Vec<String>,
    pub writable_calendar_id: String,
    pub conflicts: usize,
    pub has_default_creds: bool,
    #[serde(default)]
    pub has_custom_secret: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CalendarUpsertInput {
    pub id: String,
    pub calendar_id: String,
    pub title: String,
    pub all_day: bool,
    pub start_date: String,
    pub end_date: String,
    pub start_time: String,
    pub end_time: String,
    pub location: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalendarResolveResult {
    pub status: GoogleCalendarStatus,
    pub state: CalendarStore,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalendarSyncResult {
    pub status: GoogleCalendarStatus,
    pub state: CalendarStore,
    pub synced_summary: String,
}

fn format_local_hm_label() -> String {
    let secs = (now_unix_secs() + 7 * 3600) % 86400;
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    format!("{:02}:{:02}", h, m)
}

fn is_leap_year(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0)
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn parse_ymd(s: &str) -> Result<(i32, u32, u32), String> {
    let trimmed = s.trim();
    let date_part = trimmed.get(..10).unwrap_or(trimmed);
    let mut parts = date_part.split('-');
    let y: i32 = parts
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| format!("Ngày không hợp lệ: {}", s))?;
    let m: u32 = parts
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| format!("Ngày không hợp lệ: {}", s))?;
    let d: u32 = parts
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| format!("Ngày không hợp lệ: {}", s))?;
    if !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
        return Err(format!("Ngày không hợp lệ: {}", s));
    }
    Ok((y, m, d))
}

fn add_days_ymd(s: &str, delta_days: i32) -> Result<String, String> {
    let (mut y, mut m, mut d) = parse_ymd(s)?;
    if delta_days > 0 {
        for _ in 0..delta_days {
            d += 1;
            if d > days_in_month(y, m) {
                d = 1;
                m += 1;
                if m > 12 {
                    m = 1;
                    y += 1;
                }
            }
        }
    } else if delta_days < 0 {
        for _ in 0..(-delta_days) {
            if d > 1 {
                d -= 1;
            } else if m > 1 {
                m -= 1;
                d = days_in_month(y, m);
            } else {
                y -= 1;
                m = 12;
                d = 31;
            }
        }
    }
    Ok(format!("{:04}-{:02}-{:02}", y, m, d))
}

/// Google Calendar v3 all-day `end.date` is EXCLUSIVE (the day after the event ends).
pub(crate) fn local_all_day_to_google_exclusive_end(inclusive_end: &str) -> Result<String, String> {
    add_days_ymd(inclusive_end, 1)
}

/// Converts Google Calendar v3 exclusive `end.date` back to inclusive local date.
pub(crate) fn google_exclusive_end_to_local_inclusive(start: &str, exclusive_end: &str) -> String {
    match add_days_ymd(exclusive_end, -1) {
        Ok(inc) if inc.as_str() >= start => inc,
        _ => start.to_string(),
    }
}

pub(crate) fn is_calendar_writable(cal: &CalendarListEntry) -> bool {
    cal.id == "local" || cal.access_role == "owner" || cal.access_role == "writer"
}

fn ymd_to_approx_day_num(ymd: &str) -> i64 {
    let b = ymd.as_bytes();
    if b.len() < 10 {
        return 0;
    }
    let y = ymd[..4].parse::<i64>().unwrap_or(0);
    let m = ymd[5..7].parse::<i64>().unwrap_or(1);
    let d = ymd[8..10].parse::<i64>().unwrap_or(1);
    y * 372 + m * 31 + d
}

pub(crate) fn prune_calendar_events_in_place(store: &mut CalendarStore, now_secs: u64) -> usize {
    let before = store.events.len();
    if before == 0 {
        return 0;
    }
    let (min_utc, max_utc) = default_calendar_sync_window_utc(now_secs);
    let min_ymd = &min_utc[..10];
    let max_ymd = &max_utc[..10];

    store.events.retain(|ev| {
        if ev.calendar_id == "local" || ev.local_dirty {
            return true;
        }
        let after_min = ev.end_date.is_empty() || ev.end_date.as_str() >= min_ymd;
        let before_max = ev.start_date.is_empty() || ev.start_date.as_str() <= max_ymd;
        after_min && before_max
    });

    if store.events.len() <= MAX_TOTAL_CALENDAR_EVENTS {
        let mut counts: HashMap<String, usize> = HashMap::new();
        let over_per_cal = store.events.iter().any(|ev| {
            if ev.calendar_id == "local" || ev.local_dirty {
                return false;
            }
            let c = counts.entry(ev.calendar_id.clone()).or_insert(0);
            *c += 1;
            *c > MAX_EVENTS_PER_CALENDAR
        });
        if !over_per_cal {
            return before.saturating_sub(store.events.len());
        }
    }

    let z = (now_secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as i64;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as i64;
    let year = y + if month <= 2 { 1 } else { 0 };
    let today_num = year * 372 + month * 31 + day;

    let mut pinned = vec![false; store.events.len()];
    let mut pinned_count = 0usize;
    let mut remote_indices: Vec<(i64, usize)> = Vec::new();

    for (idx, ev) in store.events.iter().enumerate() {
        if ev.calendar_id == "local" || ev.local_dirty {
            pinned[idx] = true;
            pinned_count += 1;
        } else {
            let dist = (ymd_to_approx_day_num(&ev.start_date) - today_num).abs();
            remote_indices.push((dist, idx));
        }
    }
    remote_indices.sort_by_key(|&(dist, idx)| (dist, idx));

    let mut total_kept = pinned_count;
    let mut per_cal: HashMap<String, usize> = HashMap::new();
    for &(_, idx) in &remote_indices {
        if total_kept >= MAX_TOTAL_CALENDAR_EVENTS {
            break;
        }
        let cid = &store.events[idx].calendar_id;
        let cal_count = per_cal.entry(cid.clone()).or_insert(0);
        if *cal_count >= MAX_EVENTS_PER_CALENDAR {
            continue;
        }
        *cal_count += 1;
        pinned[idx] = true;
        total_kept += 1;
    }

    let mut idx = 0usize;
    store.events.retain(|_| {
        let keep = pinned[idx];
        idx += 1;
        keep
    });
    before.saturating_sub(store.events.len())
}

fn sanitize_calendar_store_with_pruned(
    mut store: CalendarStore,
    connected: bool,
) -> (CalendarStore, usize) {
    if !store.calendars.iter().any(|c| c.id == "local") {
        store.calendars.insert(0, CalendarListEntry::default());
    }
    for c in &mut store.calendars {
        c.writable = is_calendar_writable(c);
        c.background_color = sanitize_hex_color(Some(&c.background_color))
            .unwrap_or_else(|| "#0a84ff".to_string());
    }
    for ev in &mut store.events {
        ev.color = sanitize_hex_color(ev.color.as_deref());
    }
    let pruned = prune_calendar_events_in_place(&mut store, now_unix_secs());
    if store.writable_calendar_id.trim().is_empty()
        || !store
            .calendars
            .iter()
            .any(|c| c.id == store.writable_calendar_id && c.writable)
    {
        store.writable_calendar_id = store
            .calendars
            .iter()
            .find(|c| c.writable)
            .map(|c| c.id.clone())
            .unwrap_or_else(|| "local".to_string());
    }
    store.pending_ops.retain(|op| {
        op.calendar_id != "local" && store.events.iter().any(|e| e.id == op.event_id)
    });
    store.pending_count = store.pending_ops.len();
    store.google_connected = connected;
    (store, pruned)
}

pub(crate) fn load_calendar_store(connected: bool) -> CalendarStore {
    let path = app_file_path("calendar_store.json");
    let raw = std::fs::read_to_string(&path).unwrap_or_default();
    let raw_len = raw.len();
    let parsed: CalendarStore = serde_json::from_str(&raw).unwrap_or_default();
    let (store, pruned) = sanitize_calendar_store_with_pruned(parsed, connected);
    if raw_len > 2 * 1024 * 1024 || pruned > 200 {
        let _ = save_calendar_store(&store);
    }
    store
}

pub(crate) fn save_calendar_store(store: &CalendarStore) -> Result<(), String> {
    let path = app_file_path("calendar_store.json");
    let json = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
    atomic_write_file(&path, json.as_bytes())
}

fn load_google_calendar_config() -> GoogleCalendarConfig {
    let path = app_file_path("google_calendar.txt");
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return GoogleCalendarConfig::default();
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return GoogleCalendarConfig::default();
    }
    if trimmed.starts_with('{') {
        if let Ok(cfg) = serde_json::from_str::<GoogleCalendarConfig>(trimmed) {
            let _ = save_google_calendar_config(&cfg);
            return cfg;
        }
    }
    if let Ok(plain) = dpapi_decrypt_text(trimmed) {
        if let Ok(cfg) = serde_json::from_str::<GoogleCalendarConfig>(&plain) {
            return cfg;
        }
    }
    GoogleCalendarConfig::default()
}

fn save_google_calendar_config(cfg: &GoogleCalendarConfig) -> Result<(), String> {
    let path = app_file_path("google_calendar.txt");
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    let encrypted = dpapi_encrypt_text(&json)?;
    atomic_write_file(&path, encrypted.as_bytes())
}

fn resolve_gcal_oauth_creds(
    cfg: &GoogleCalendarConfig,
    override_id: Option<&str>,
    override_secret: Option<&str>,
) -> (String, String) {
    let mut cid = override_id
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let s = cfg.client_id.trim();
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        })
        .unwrap_or("")
        .to_string();
    let mut csec = override_secret
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let s = cfg.client_secret.trim();
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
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

fn build_gcal_status(cfg: &GoogleCalendarConfig, store: &CalendarStore) -> GoogleCalendarStatus {
    let (def_id, def_sec) = load_default_google_oauth_creds();
    GoogleCalendarStatus {
        connected: !cfg.refresh_token.trim().is_empty(),
        email: cfg.email.clone(),
        sync_status: store.sync_status.clone(),
        last_sync: if !store.last_sync.is_empty() {
            store.last_sync.clone()
        } else {
            cfg.last_sync.clone()
        },
        last_error: store.last_error.clone(),
        error_kind: store.error_kind.clone(),
        action_url: store.action_url.clone(),
        calendars: store.calendars.clone(),
        selected_calendar_ids: store.selected_calendar_ids.clone(),
        writable_calendar_id: store.writable_calendar_id.clone(),
        conflicts: store.conflicts.len(),
        has_default_creds: (!def_id.is_empty() && !def_sec.is_empty())
            || crate::backend_google_oauth_available(),
        has_custom_secret: !crate::load_google_client_secret_dpapi().trim().is_empty()
            || !cfg.client_secret.trim().is_empty(),
    }
}

fn emit_calendar_updated(app_handle: &tauri::AppHandle, store: &CalendarStore) {
    let notice = serde_json::json!({
        "updated": true,
        "last_sync": store.last_sync,
        "sync_status": store.sync_status,
        "event_count": store.events.len()
    });
    emit_to_allowed_windows(
        app_handle,
        GCAL_EVENT_LISTENERS,
        "island-calendar-updated",
        &notice,
    );
}

fn refresh_gcal_access_token(cfg: &mut GoogleCalendarConfig) -> Result<String, String> {
    if cfg.refresh_token.trim().is_empty() {
        return Err("Chưa kết nối tài khoản Google Calendar".to_string());
    }
    let (cid, csec) = resolve_gcal_oauth_creds(cfg, None, None);
    let raw = if !cid.is_empty() && !csec.is_empty() {
        let form = format!(
            "client_id={}&client_secret={}&refresh_token={}&grant_type=refresh_token",
            url_encode(&cid),
            url_encode(&csec),
            url_encode(cfg.refresh_token.trim())
        );
        curl_post_form_secret("https://oauth2.googleapis.com/token", &form, 12)?
    } else if crate::backend_google_oauth_available() {
        crate::backend_refresh_google_token(cfg.refresh_token.trim())?
    } else {
        return Err("Thiếu khóa kết nối Google OAuth cho Google Calendar.".to_string());
    };
    let v: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|_| "Phản hồi làm mới phiên Google Calendar không hợp lệ".to_string())?;
    if let Some(err) = v.get("error").and_then(|e| e.as_str()) {
        if err == "invalid_grant" {
            cfg.access_token.clear();
            cfg.refresh_token.clear();
            cfg.expires_at = 0;
            let _ = save_google_calendar_config(cfg);
            return Err("Phiên Google Calendar đã hết hạn hoặc bị thu hồi. Vui lòng kết nối lại.".to_string());
        }
        let desc = v
            .get("error_description")
            .and_then(|d| d.as_str())
            .unwrap_or(err);
        return Err(format!("Không thể làm mới phiên Google Calendar: {}", desc));
    }
    let tok = v
        .get("access_token")
        .and_then(|t| t.as_str())
        .ok_or_else(|| "Google không trả về access_token mới".to_string())?
        .to_string();
    let expires_in = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600);
    cfg.access_token = tok.clone();
    cfg.expires_at = now_unix_secs() + expires_in;
    if cfg.email.is_empty() {
        if let Some(mail) = fetch_google_user_email(&tok) {
            cfg.email = mail;
        }
    }
    save_google_calendar_config(cfg)?;
    Ok(tok)
}

fn ensure_valid_gcal_token(cfg: &mut GoogleCalendarConfig) -> Result<String, String> {
    if !cfg.access_token.trim().is_empty() && cfg.expires_at > now_unix_secs() + 45 {
        return Ok(cfg.access_token.clone());
    }
    refresh_gcal_access_token(cfg)
}

fn upsert_event_in_store(
    store: &mut CalendarStore,
    input: CalendarUpsertInput,
) -> Result<CalendarEventItem, String> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err("Vui lòng nhập tên sự kiện.".to_string());
    }
    let cal_id = if input.calendar_id.trim().is_empty() {
        "local".to_string()
    } else {
        input.calendar_id.trim().to_string()
    };
    let cal = store
        .calendars
        .iter()
        .find(|c| c.id == cal_id)
        .cloned()
        .ok_or_else(|| format!("Không tìm thấy lịch '{}'", cal_id))?;
    if !is_calendar_writable(&cal) {
        return Err("Lịch này ở chế độ chỉ xem, không thể thêm hoặc sửa sự kiện.".to_string());
    }
    parse_ymd(&input.start_date)?;
    let end_date = if input.end_date.trim().is_empty() {
        input.start_date.clone()
    } else {
        parse_ymd(&input.end_date)?;
        if input.end_date.as_str() < input.start_date.as_str() {
            input.start_date.clone()
        } else {
            input.end_date.clone()
        }
    };

    let mut ev = if !input.id.trim().is_empty() {
        if let Some(existing) = store.events.iter().find(|e| e.id == input.id.trim()) {
            existing.clone()
        } else {
            CalendarEventItem::default()
        }
    } else {
        CalendarEventItem::default()
    };

    let now = now_unix_secs();
    if ev.id.is_empty() {
        ev.id = format!("ev_{}_{}", now, store.events.len() + 1);
    }
    if ev.nimovay_event_id.is_empty() {
        ev.nimovay_event_id = ev.id.clone();
    }
    ev.calendar_id = cal_id.clone();
    ev.title = title;
    ev.all_day = input.all_day;
    ev.start_date = input.start_date.trim().to_string();
    ev.end_date = end_date;
    ev.start_time = if input.all_day {
        String::new()
    } else {
        input.start_time.trim().to_string()
    };
    ev.end_time = if input.all_day {
        String::new()
    } else {
        input.end_time.trim().to_string()
    };
    if ev.timezone.is_empty() {
        ev.timezone = "Asia/Ho_Chi_Minh".to_string();
    }
    ev.location = input.location.trim().to_string();
    ev.description = input.description.trim().to_string();
    ev.writable = true;
    ev.color = Some(cal.background_color.clone());
    ev.updated_at = now;
    ev.deleted = false;
    ev.local_dirty = cal_id != "local";

    if let Some(slot) = store.events.iter_mut().find(|e| e.id == ev.id) {
        *slot = ev.clone();
    } else {
        store.events.push(ev.clone());
    }

    if cal_id != "local" {
        enqueue_pending_op(
            store,
            PendingCalendarOp {
                op_id: next_pending_op_id("op"),
                kind: "upsert".to_string(),
                event_id: ev.id.clone(),
                calendar_id: cal_id,
                google_id: ev.google_id.clone(),
                etag: ev.etag.clone(),
                force: false,
            },
        );
    }
    store.pending_count = store.pending_ops.len();
    Ok(ev)
}

fn delete_event_in_store(store: &mut CalendarStore, event_id: &str) -> Result<(), String> {
    let idx = store
        .events
        .iter()
        .position(|e| e.id == event_id)
        .ok_or_else(|| "Không tìm thấy sự kiện để xóa.".to_string())?;
    let cal_id = store.events[idx].calendar_id.clone();
    if let Some(cal) = store.calendars.iter().find(|c| c.id == cal_id) {
        if !is_calendar_writable(cal) {
            return Err("Lịch này ở chế độ chỉ xem, không thể xóa sự kiện.".to_string());
        }
    }
    if cal_id == "local" || store.events[idx].google_id.is_none() {
        let gid = store.events[idx].nimovay_event_id.clone();
        store.pending_ops.retain(|op| op.event_id != event_id && op.event_id != gid);
        store.events.remove(idx);
    } else {
        store.events[idx].deleted = true;
        store.events[idx].local_dirty = true;
        let ev = store.events[idx].clone();
        enqueue_pending_op(
            store,
            PendingCalendarOp {
                op_id: next_pending_op_id("op"),
                kind: "delete".to_string(),
                event_id: ev.id.clone(),
                calendar_id: ev.calendar_id.clone(),
                google_id: ev.google_id.clone(),
                etag: ev.etag.clone(),
                force: false,
            },
        );
    }
    store.conflicts.retain(|c| c.event_id != event_id);
    store.pending_count = store.pending_ops.len();
    Ok(())
}

fn enqueue_pending_op(store: &mut CalendarStore, op: PendingCalendarOp) {
    if let Some(existing) = store.pending_ops.iter_mut().find(|x| x.event_id == op.event_id) {
        *existing = op;
    } else {
        store.pending_ops.push(op);
    }
}

pub(crate) fn build_google_event_payload(ev: &CalendarEventItem) -> serde_json::Value {
    let start_obj = if ev.all_day {
        serde_json::json!({ "date": ev.start_date })
    } else {
        let st = if ev.start_time.is_empty() { "09:00" } else { ev.start_time.as_str() };
        serde_json::json!({
            "dateTime": format!("{}T{}:00+07:00", ev.start_date, st),
            "timeZone": if ev.timezone.is_empty() { "Asia/Ho_Chi_Minh" } else { ev.timezone.as_str() }
        })
    };
    let end_obj = if ev.all_day {
        let inc_end = if ev.end_date.is_empty() { ev.start_date.as_str() } else { ev.end_date.as_str() };
        let exc = local_all_day_to_google_exclusive_end(inc_end).unwrap_or_else(|_| ev.start_date.clone());
        serde_json::json!({ "date": exc })
    } else {
        let ed = if ev.end_date.is_empty() { ev.start_date.as_str() } else { ev.end_date.as_str() };
        let et = if ev.end_time.is_empty() { "10:00" } else { ev.end_time.as_str() };
        serde_json::json!({
            "dateTime": format!("{}T{}:00+07:00", ed, et),
            "timeZone": if ev.timezone.is_empty() { "Asia/Ho_Chi_Minh" } else { ev.timezone.as_str() }
        })
    };

    serde_json::json!({
        "summary": ev.title,
        "location": ev.location,
        "description": ev.description,
        "start": start_obj,
        "end": end_obj,
        "extendedProperties": {
            "private": {
                "nimovayEventId": ev.nimovay_event_id
            }
        }
    })
}

pub(crate) fn parse_google_event_item(
    raw: &serde_json::Value,
    calendar_id: &str,
    writable: bool,
    color: Option<String>,
) -> Option<CalendarEventItem> {
    let google_id = raw.get("id").and_then(|v| v.as_str())?.to_string();
    let status = raw.get("status").and_then(|v| v.as_str()).unwrap_or("confirmed");
    let etag = raw.get("etag").and_then(|v| v.as_str()).map(|s| s.to_string());
    let nimovay_id = raw
        .get("extendedProperties")
        .and_then(|x| x.get("private"))
        .and_then(|x| x.get("nimovayEventId"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("g_{}_{}", calendar_id, google_id));

    let start = raw.get("start").cloned().unwrap_or_default();
    let end = raw.get("end").cloned().unwrap_or_default();
    let all_day = start.get("date").and_then(|v| v.as_str()).is_some();

    let (start_date, start_time, end_date, end_time) = if all_day {
        let sd = start.get("date").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let ed_raw = end.get("date").and_then(|v| v.as_str()).unwrap_or(&sd);
        let inc_end = google_exclusive_end_to_local_inclusive(&sd, ed_raw);
        (sd, String::new(), inc_end, String::new())
    } else {
        let s_dt = start.get("dateTime").and_then(|v| v.as_str()).unwrap_or("");
        let e_dt = end.get("dateTime").and_then(|v| v.as_str()).unwrap_or(s_dt);
        let sd = s_dt.get(..10).unwrap_or("").to_string();
        let st = s_dt.get(11..16).unwrap_or("09:00").to_string();
        let ed = e_dt.get(..10).unwrap_or(&sd).to_string();
        let et = e_dt.get(11..16).unwrap_or("10:00").to_string();
        (sd, st, ed, et)
    };

    Some(CalendarEventItem {
        id: nimovay_id.clone(),
        google_id: Some(google_id),
        calendar_id: calendar_id.to_string(),
        etag,
        nimovay_event_id: nimovay_id,
        title: raw.get("summary").and_then(|v| v.as_str()).unwrap_or("(Không tiêu đề)").to_string(),
        all_day,
        start_date,
        end_date,
        start_time,
        end_time,
        timezone: start
            .get("timeZone")
            .and_then(|v| v.as_str())
            .unwrap_or("Asia/Ho_Chi_Minh")
            .to_string(),
        location: raw.get("location").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        description: raw.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        writable,
        color,
        updated_at: now_unix_secs(),
        local_dirty: false,
        deleted: status == "cancelled",
    })
}

pub(crate) fn default_calendar_sync_window_utc(now_secs: u64) -> (String, String) {
    // Howard Hinnant civil_from_days algorithm (UTC seconds -> year)
    let z = (now_secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (
        format!("{:04}-01-01T00:00:00Z", year - 1),
        format!("{:04}-01-01T00:00:00Z", year + 2),
    )
}

pub(crate) fn build_events_list_url(
    calendar_id: &str,
    sync_token: Option<&str>,
    page_token: Option<&str>,
) -> String {
    let mut url = format!(
        "https://www.googleapis.com/calendar/v3/calendars/{}/events",
        url_encode(calendar_id)
    );
    if let Some(tok) = sync_token.filter(|s| !s.trim().is_empty()) {
        // Google Calendar v3 requires omitting timeMin/timeMax/orderBy/q when syncToken is supplied.
        url.push_str("?maxResults=250&showDeleted=true&syncToken=");
        url.push_str(&url_encode(tok));
    } else {
        let (tmin, tmax) = default_calendar_sync_window_utc(now_unix_secs());
        url.push_str("?maxResults=2500&singleEvents=true&showDeleted=true&orderBy=startTime&timeZone=Asia%2FHo_Chi_Minh&timeMin=");
        url.push_str(&url_encode(&tmin));
        url.push_str("&timeMax=");
        url.push_str(&url_encode(&tmax));
    }
    if let Some(pt) = page_token.filter(|s| !s.trim().is_empty()) {
        url.push_str("&pageToken=");
        url.push_str(&url_encode(pt));
    }
    url
}

pub(crate) fn apply_remote_events_page(
    store: &mut CalendarStore,
    calendar_id: &str,
    items: &[serde_json::Value],
    next_sync_token: Option<&str>,
    writable: bool,
    color: Option<String>,
) {
    for raw in items {
        let Some(parsed) = parse_google_event_item(raw, calendar_id, writable, color.clone()) else {
            continue;
        };
        let existing_idx = store.events.iter().position(|e| {
            (e.calendar_id == calendar_id && e.google_id.as_deref() == parsed.google_id.as_deref())
                || (!parsed.nimovay_event_id.is_empty() && e.nimovay_event_id == parsed.nimovay_event_id)
        });

        if parsed.deleted {
            if let Some(idx) = existing_idx {
                if !store.events[idx].local_dirty {
                    store.events.remove(idx);
                }
            }
            continue;
        }

        if let Some(idx) = existing_idx {
            let preserve_id = store.events[idx].id.clone();
            if store.events[idx].local_dirty {
                // Keep unsynced local edits safely until conflict check or push resolves them.
                continue;
            }
            let mut merged = parsed;
            merged.id = preserve_id;
            store.events[idx] = merged;
        } else {
            store.events.push(parsed);
        }
    }

    if let Some(tok) = next_sync_token.filter(|s| !s.trim().is_empty()) {
        store.sync_tokens.insert(calendar_id.to_string(), tok.to_string());
    }
}

pub(crate) fn resolve_conflict_in_store(
    store: &mut CalendarStore,
    event_id: &str,
    resolution: &str,
) -> Result<(), String> {
    let idx = store
        .conflicts
        .iter()
        .position(|c| c.event_id == event_id)
        .ok_or_else(|| "Không tìm thấy xung đột cần xử lý.".to_string())?;
    let cf = store.conflicts.remove(idx);
    match resolution {
        "keep_remote" => {
            let mut rem = cf.remote_event;
            rem.id = cf.local_event.id.clone();
            rem.local_dirty = false;
            if let Some(slot) = store.events.iter_mut().find(|e| e.id == cf.event_id) {
                *slot = rem;
            } else if !rem.deleted {
                store.events.push(rem);
            }
            store.pending_ops.retain(|op| op.event_id != cf.event_id);
        }
        "keep_local" => {
            let mut loc = cf.local_event;
            loc.etag = cf.remote_event.etag.clone();
            loc.local_dirty = true;
            if let Some(slot) = store.events.iter_mut().find(|e| e.id == cf.event_id) {
                *slot = loc.clone();
            }
            enqueue_pending_op(
                store,
                PendingCalendarOp {
                    op_id: next_pending_op_id("op_resolve"),
                    kind: if loc.deleted { "delete" } else { "upsert" }.to_string(),
                    event_id: loc.id.clone(),
                    calendar_id: loc.calendar_id.clone(),
                    google_id: loc.google_id.clone(),
                    etag: loc.etag.clone(),
                    force: true,
                },
            );
        }
        _ => {
            store.conflicts.insert(idx, cf);
            return Err("Phương án xử lý xung đột không hợp lệ.".to_string());
        }
    }
    store.pending_count = store.pending_ops.len();
    if store.conflicts.is_empty() {
        store.sync_status = "idle".to_string();
    }
    Ok(())
}

pub(crate) fn record_precondition_conflict(
    store: &mut CalendarStore,
    local_ev: &CalendarEventItem,
    remote_ev: Option<CalendarEventItem>,
) {
    let rem = remote_ev.unwrap_or_else(|| {
        let mut fallback = local_ev.clone();
        fallback.title = format!("{} (Bản mới trên Google Calendar)", local_ev.title);
        fallback
    });
    let cf = CalendarConflict {
        event_id: local_ev.id.clone(),
        calendar_id: local_ev.calendar_id.clone(),
        google_id: local_ev.google_id.clone().unwrap_or_default(),
        local_event: local_ev.clone(),
        remote_event: rem,
        reason: "Sự kiện đã thay đổi ở nơi khác trước khi Nimovay gửi cập nhật.".to_string(),
    };
    if let Some(slot) = store.conflicts.iter_mut().find(|c| c.event_id == cf.event_id) {
        *slot = cf;
    } else {
        store.conflicts.push(cf);
    }
    store.sync_status = "conflict".to_string();
}

fn normalize_event_time<'a>(raw: &'a str, fallback: &'a str) -> &'a str {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        fallback
    } else {
        trimmed
    }
}

pub(crate) fn events_have_same_content(a: &CalendarEventItem, b: &CalendarEventItem) -> bool {
    if a.deleted || b.deleted || a.calendar_id != b.calendar_id || a.all_day != b.all_day {
        return false;
    }
    if !a.title.trim().eq_ignore_ascii_case(b.title.trim()) {
        return false;
    }
    let a_start = a.start_date.trim();
    let b_start = b.start_date.trim();
    if a_start != b_start {
        return false;
    }
    let a_end = if a.end_date.trim().is_empty() {
        a_start
    } else {
        a.end_date.trim()
    };
    let b_end = if b.end_date.trim().is_empty() {
        b_start
    } else {
        b.end_date.trim()
    };
    if a_end != b_end {
        return false;
    }
    if !a.all_day {
        let a_st = normalize_event_time(&a.start_time, "09:00");
        let b_st = normalize_event_time(&b.start_time, "09:00");
        let a_et = normalize_event_time(&a.end_time, "10:00");
        let b_et = normalize_event_time(&b.end_time, "10:00");
        if a_st != b_st || a_et != b_et {
            return false;
        }
    }
    true
}

pub(crate) fn find_matching_synced_event_on_calendar(
    store: &CalendarStore,
    ev: &CalendarEventItem,
) -> Option<(String, Option<String>)> {
    for other in &store.events {
        if other.id == ev.id || other.deleted || other.calendar_id != ev.calendar_id {
            continue;
        }
        let Some(gid) = other.google_id.as_deref().filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        let same_nimovay_id =
            !ev.nimovay_event_id.trim().is_empty() && other.nimovay_event_id == ev.nimovay_event_id;
        if same_nimovay_id || events_have_same_content(other, ev) {
            return Some((gid.to_string(), other.etag.clone()));
        }
    }
    None
}

fn lookup_remote_matching_event(
    ev: &CalendarEventItem,
    token: &str,
) -> Option<(String, Option<String>)> {
    if !ev.nimovay_event_id.trim().is_empty() {
        let prop = format!("nimovayEventId={}", ev.nimovay_event_id.trim());
        let url = format!(
            "https://www.googleapis.com/calendar/v3/calendars/{}/events?privateExtendedProperty={}&maxResults=5",
            url_encode(&ev.calendar_id),
            url_encode(&prop)
        );
        if let Ok((200, body)) = curl_http_json_bearer("GET", &url, None, token, 10) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
                if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
                    for raw in items {
                        if raw.get("status").and_then(|s| s.as_str()).unwrap_or("confirmed")
                            == "cancelled"
                        {
                            continue;
                        }
                        if let Some(gid) = raw
                            .get("id")
                            .and_then(|s| s.as_str())
                            .filter(|s| !s.trim().is_empty())
                        {
                            let etag = raw
                                .get("etag")
                                .and_then(|s| s.as_str())
                                .map(|s| s.to_string());
                            return Some((gid.to_string(), etag));
                        }
                    }
                }
            }
        }
    }

    let start_d = ev.start_date.trim();
    if start_d.is_empty() {
        return None;
    }
    let end_d = if ev.end_date.trim().is_empty() {
        start_d
    } else {
        ev.end_date.trim()
    };
    let tmin = format!("{}T00:00:00+07:00", start_d);
    let tmax = format!("{}T23:59:59+07:00", end_d);
    let url = format!(
        "https://www.googleapis.com/calendar/v3/calendars/{}/events?singleEvents=true&timeZone=Asia%2FHo_Chi_Minh&maxResults=50&timeMin={}&timeMax={}",
        url_encode(&ev.calendar_id),
        url_encode(&tmin),
        url_encode(&tmax)
    );
    if let Ok((200, body)) = curl_http_json_bearer("GET", &url, None, token, 10) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
            if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
                for raw in items {
                    if let Some(parsed) =
                        parse_google_event_item(raw, &ev.calendar_id, true, ev.color.clone())
                    {
                        if events_have_same_content(&parsed, ev) {
                            if let Some(gid) = parsed.google_id {
                                return Some((gid, parsed.etag));
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

pub(crate) fn link_local_event_to_existing_remote(
    store: &mut CalendarStore,
    local_event_id: &str,
    calendar_id: &str,
    remote_gid: String,
    remote_etag: Option<String>,
) {
    let has_other_owner = store.events.iter().any(|e| {
        e.id != local_event_id
            && !e.deleted
            && e.calendar_id == calendar_id
            && e.google_id.as_deref() == Some(remote_gid.as_str())
    });
    if has_other_owner {
        store.events.retain(|e| e.id != local_event_id);
        return;
    }
    if let Some(slot) = store.events.iter_mut().find(|e| e.id == local_event_id) {
        slot.google_id = Some(remote_gid);
        slot.etag = remote_etag;
        slot.local_dirty = false;
    }
}

fn push_pending_ops(store: &mut CalendarStore, token: &str) -> (usize, HashSet<String>) {
    let ops = store.pending_ops.clone();
    let mut remaining = Vec::new();
    let mut pushed = 0usize;
    let mut completed_op_ids: HashSet<String> = HashSet::new();

    for op in ops {
        let Some(ev_idx) = store.events.iter().position(|e| e.id == op.event_id) else {
            completed_op_ids.insert(op.op_id.clone());
            continue;
        };
        let ev = store.events[ev_idx].clone();
        let cal_writable = store
            .calendars
            .iter()
            .find(|c| c.id == ev.calendar_id)
            .map(is_calendar_writable)
            .unwrap_or(false);
        if !cal_writable {
            completed_op_ids.insert(op.op_id.clone());
            continue;
        }

        if op.kind == "delete" {
            if let Some(gid) = ev.google_id.as_deref() {
                let url = format!(
                    "https://www.googleapis.com/calendar/v3/calendars/{}/events/{}",
                    url_encode(&ev.calendar_id),
                    url_encode(gid)
                );
                let if_match = if op.force { None } else { op.etag.as_deref() };
                match curl_http_json_bearer_if_match("DELETE", &url, None, token, if_match, 12) {
                    Ok((code, _)) if code == 200 || code == 204 || code == 404 || code == 410 => {
                        store.events.retain(|e| e.id != op.event_id);
                        pushed += 1;
                        completed_op_ids.insert(op.op_id.clone());
                    }
                    Ok((code, _)) if code == 412 || code == 409 => {
                        record_precondition_conflict(store, &ev, None);
                        completed_op_ids.insert(op.op_id.clone());
                    }
                    _ => remaining.push(op),
                }
            } else {
                store.events.retain(|e| e.id != op.event_id);
                completed_op_ids.insert(op.op_id.clone());
            }
            continue;
        }

        let body_val = build_google_event_payload(&ev);
        let body_str = serde_json::to_string(&body_val).unwrap_or_default();
        if let Some(gid) = ev.google_id.as_deref() {
            let url = format!(
                "https://www.googleapis.com/calendar/v3/calendars/{}/events/{}",
                url_encode(&ev.calendar_id),
                url_encode(gid)
            );
            let if_match = if op.force { None } else { op.etag.as_deref() };
            match curl_http_json_bearer_if_match("PATCH", &url, Some(&body_str), token, if_match, 12) {
                Ok((200, resp_body)) => {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&resp_body) {
                        if let Some(slot) = store.events.iter_mut().find(|e| e.id == ev.id) {
                            slot.etag = v.get("etag").and_then(|x| x.as_str()).map(|s| s.to_string());
                            slot.local_dirty = false;
                        }
                    }
                    pushed += 1;
                    completed_op_ids.insert(op.op_id.clone());
                }
                Ok((code, _)) if code == 412 || code == 409 => {
                    let remote = curl_http_json_bearer("GET", &url, None, token, 10)
                        .ok()
                        .and_then(|(rc, rb)| if rc == 200 { serde_json::from_str(&rb).ok() } else { None })
                        .and_then(|rv| parse_google_event_item(&rv, &ev.calendar_id, true, ev.color.clone()));
                    record_precondition_conflict(store, &ev, remote);
                    completed_op_ids.insert(op.op_id.clone());
                }
                _ => remaining.push(op),
            }
        } else {
            if let Some((existing_gid, existing_etag)) =
                find_matching_synced_event_on_calendar(store, &ev)
                    .or_else(|| lookup_remote_matching_event(&ev, token))
            {
                link_local_event_to_existing_remote(
                    store,
                    &ev.id,
                    &ev.calendar_id,
                    existing_gid,
                    existing_etag,
                );
                completed_op_ids.insert(op.op_id.clone());
                continue;
            }
            let url = format!(
                "https://www.googleapis.com/calendar/v3/calendars/{}/events",
                url_encode(&ev.calendar_id)
            );
            match curl_http_json_bearer("POST", &url, Some(&body_str), token, 12) {
                Ok((200, resp_body)) | Ok((201, resp_body)) => {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&resp_body) {
                        if let Some(slot) = store.events.iter_mut().find(|e| e.id == ev.id) {
                            slot.google_id = v.get("id").and_then(|x| x.as_str()).map(|s| s.to_string());
                            slot.etag = v.get("etag").and_then(|x| x.as_str()).map(|s| s.to_string());
                            slot.local_dirty = false;
                        }
                    }
                    pushed += 1;
                    completed_op_ids.insert(op.op_id.clone());
                }
                _ => remaining.push(op),
            }
        }
    }

    store.pending_ops = remaining;
    store.pending_count = store.pending_ops.len();
    (pushed, completed_op_ids)
}

pub(crate) fn merge_inflight_calendar_ops(
    store: &mut CalendarStore,
    latest: &CalendarStore,
    completed_op_ids: &HashSet<String>,
) {
    for op in &latest.pending_ops {
        if completed_op_ids.contains(&op.op_id) {
            continue;
        }
        if store
            .pending_ops
            .iter()
            .any(|x| x.op_id == op.op_id || x.event_id == op.event_id)
        {
            continue;
        }
        let mut merged_op = op.clone();
        if op.kind == "upsert" {
            if let Some(ev) = latest.events.iter().find(|e| e.id == op.event_id) {
                let mut merged_ev = ev.clone();
                if let Some(slot) = store.events.iter_mut().find(|e| e.id == merged_ev.id) {
                    if merged_ev.google_id.is_none() && slot.google_id.is_some() {
                        merged_ev.google_id = slot.google_id.clone();
                        merged_ev.etag = slot.etag.clone();
                        merged_op.google_id = slot.google_id.clone();
                        merged_op.etag = slot.etag.clone();
                    }
                    *slot = merged_ev;
                } else {
                    store.events.push(merged_ev);
                }
            }
        } else if op.kind == "delete" {
            if let Some(slot) = store.events.iter_mut().find(|e| e.id == op.event_id) {
                if slot.google_id.is_some() {
                    if merged_op.google_id.is_none() {
                        merged_op.google_id = slot.google_id.clone();
                        merged_op.etag = slot.etag.clone();
                    }
                    slot.deleted = true;
                    slot.local_dirty = true;
                } else {
                    store.events.retain(|e| e.id != op.event_id);
                    continue;
                }
            } else if merged_op.google_id.is_some() {
                if let Some(mut ev) = latest.events.iter().find(|e| e.id == op.event_id).cloned() {
                    ev.deleted = true;
                    ev.local_dirty = true;
                    store.events.push(ev);
                }
            } else {
                continue;
            }
        }
        store.pending_ops.push(merged_op);
    }
}

fn is_subscribed_lunar_calendar(summary: &str, access_role: &str, primary: bool) -> bool {
    if primary || access_role != "reader" {
        return false;
    }
    let low = summary.to_lowercase();
    low.contains("lịch âm") || low.contains("lich am") || low.contains("lunar")
}

pub(crate) fn apply_google_calendar_list(
    store: &mut CalendarStore,
    items: &[serde_json::Value],
) {
    let mut next_cals = vec![CalendarListEntry::default()];
    let prev_selected: HashSet<String> = store.selected_calendar_ids.iter().cloned().collect();
    let has_google_selection = store.user_customized_calendars
        || store.selected_calendar_ids.iter().any(|id| id != "local");

    for item in items {
        let Some(cid) = item.get("id").and_then(|x| x.as_str()) else {
            continue;
        };
        let access_role = item
            .get("accessRole")
            .and_then(|x| x.as_str())
            .unwrap_or("reader")
            .to_string();
        let summary = item
            .get("summary")
            .and_then(|x| x.as_str())
            .unwrap_or(cid)
            .to_string();
        let primary = item.get("primary").and_then(|x| x.as_bool()).unwrap_or(false);
        let google_selected = item.get("selected").and_then(|x| x.as_bool()).unwrap_or(false);
        let skip_lunar_auto = is_subscribed_lunar_calendar(&summary, &access_role, primary);
        let def_sel = primary || access_role == "owner" || (google_selected && !skip_lunar_auto);
        let selected = if has_google_selection {
            prev_selected.contains(cid)
        } else {
            def_sel
        };
        let entry = CalendarListEntry {
            id: cid.to_string(),
            summary,
            access_role: access_role.clone(),
            writable: access_role == "owner" || access_role == "writer",
            selected,
            primary,
            background_color: sanitize_hex_color(
                item.get("backgroundColor").and_then(|x| x.as_str()),
            )
            .unwrap_or_else(|| "#0a84ff".to_string()),
        };
        next_cals.push(entry);
    }
    store.calendars = next_cals;
    if !has_google_selection {
        let mut selected_ids = vec!["local".to_string()];
        for cal in &store.calendars {
            if cal.id != "local" && cal.selected {
                selected_ids.push(cal.id.clone());
            }
        }
        store.selected_calendar_ids = selected_ids;
    } else {
        for cal in &mut store.calendars {
            cal.selected = store.selected_calendar_ids.contains(&cal.id);
        }
    }
    if store.writable_calendar_id == "local" || store.writable_calendar_id.is_empty() {
        if let Some(target) = store
            .calendars
            .iter()
            .find(|c| c.id != "local" && c.primary && c.writable)
            .or_else(|| {
                store
                    .calendars
                    .iter()
                    .find(|c| c.id != "local" && c.writable)
            })
        {
            store.writable_calendar_id = target.id.clone();
        }
    }
}

fn sync_google_calendars_and_events(
    cfg: &mut GoogleCalendarConfig,
    store: &mut CalendarStore,
) -> Result<String, String> {
    let mut token = ensure_valid_gcal_token(cfg)?;
    let (mut cl_status, mut cl_body) = curl_http_json_bearer(
        "GET",
        "https://www.googleapis.com/calendar/v3/users/me/calendarList?minAccessRole=reader",
        None,
        &token,
        12,
    )?;
    if cl_status == 401 {
        token = refresh_gcal_access_token(cfg)?;
        (cl_status, cl_body) = curl_http_json_bearer(
            "GET",
            "https://www.googleapis.com/calendar/v3/users/me/calendarList?minAccessRole=reader",
            None,
            &token,
            12,
        )?;
    }
    if cl_status != 200 {
        let (kind, msg, action_url) = classify_google_calendar_error(cl_status, &cl_body);
        store.error_kind = kind.as_str().to_string();
        store.action_url = action_url;
        return Err(msg);
    }

    let cl_json: serde_json::Value = serde_json::from_str(&cl_body)
        .map_err(|_| "Dữ liệu danh sách lịch Google không hợp lệ".to_string())?;
    let cl_items = cl_json
        .get("items")
        .and_then(|x| x.as_array())
        .map(|a| a.as_slice())
        .unwrap_or(&[]);
    apply_google_calendar_list(store, cl_items);

    let (pushed, completed_op_ids) = push_pending_ops(store, &token);

    let sel_set: HashSet<String> = store.selected_calendar_ids.iter().cloned().collect();
    let cals_to_pull: Vec<CalendarListEntry> = store
        .calendars
        .iter()
        .filter(|c| c.id != "local" && sel_set.contains(&c.id))
        .cloned()
        .collect();

    for cal in cals_to_pull {
        let mut sync_tok = store.sync_tokens.get(&cal.id).cloned();
        for attempt in 0..2 {
            let is_full_window = sync_tok.is_none();
            let mut page_tok: Option<String> = None;
            let mut need_full_resync = false;
            let mut completed_all_pages = false;
            let mut seen_google_ids: HashSet<String> = HashSet::new();
            for _page_idx in 0..4 {
                let url = build_events_list_url(&cal.id, sync_tok.as_deref(), page_tok.as_deref());
                let (mut code, mut body) = curl_http_json_bearer("GET", &url, None, &token, 15)?;
                if code == 401 {
                    token = refresh_gcal_access_token(cfg)?;
                    (code, body) = curl_http_json_bearer("GET", &url, None, &token, 15)?;
                }
                if code == 410 && attempt == 0 {
                    // syncToken invalidated -> clear and perform full sync.
                    store.sync_tokens.remove(&cal.id);
                    sync_tok = None;
                    need_full_resync = true;
                    break;
                }
                if code != 200 {
                    let (kind, msg, action_url) = classify_google_calendar_error(code, &body);
                    store.error_kind = kind.as_str().to_string();
                    store.action_url = action_url;
                    return Err(msg);
                }
                let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) else {
                    break;
                };
                let items = v
                    .get("items")
                    .and_then(|x| x.as_array())
                    .map(|a| a.as_slice())
                    .unwrap_or(&[]);
                if is_full_window {
                    for raw in items {
                        if raw.get("status").and_then(|s| s.as_str()).unwrap_or("confirmed") != "cancelled" {
                            if let Some(gid) = raw.get("id").and_then(|s| s.as_str()) {
                                seen_google_ids.insert(gid.to_string());
                            }
                        }
                    }
                }
                let next_sync = v.get("nextSyncToken").and_then(|x| x.as_str());
                apply_remote_events_page(
                    store,
                    &cal.id,
                    items,
                    next_sync,
                    cal.writable,
                    Some(cal.background_color.clone()),
                );
                page_tok = v
                    .get("nextPageToken")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string());
                if page_tok.is_none() {
                    completed_all_pages = true;
                    break;
                }
            }
            if is_full_window && completed_all_pages && !need_full_resync {
                store.events.retain(|e| {
                    if e.calendar_id != cal.id || e.local_dirty {
                        return true;
                    }
                    match e.google_id.as_deref() {
                        Some(gid) => seen_google_ids.contains(gid),
                        None => true,
                    }
                });
            }
            if !need_full_resync {
                break;
            }
        }
    }

    let hm = format_local_hm_label();
    cfg.last_sync = hm.clone();
    let sync_summary;
    {
        let _guard = lock_calendar_store();
        let connected = !cfg.refresh_token.trim().is_empty();
        let latest = load_calendar_store(connected);
        merge_inflight_calendar_ops(store, &latest, &completed_op_ids);
        store.last_sync = hm;
        store.last_error.clear();
        store.error_kind.clear();
        store.action_url.clear();
        if store.conflicts.is_empty() {
            store.sync_status = "idle".to_string();
        } else {
            store.sync_status = "conflict".to_string();
        }
        store.pending_count = store.pending_ops.len();
        prune_calendar_events_in_place(store, now_unix_secs());
        save_google_calendar_config(cfg)?;
        save_calendar_store(store)?;
        sync_summary = format!(
            "Đã đồng bộ Google Calendar ({} sự kiện · {} gửi lên)",
            store.events.len(),
            pushed
        );
    }
    Ok(sync_summary)
}

#[tauri::command]
pub(crate) fn calendar_get_state(window: tauri::Window) -> Result<CalendarStore, String> {
    ensure_window_allowed(window.label(), GCAL_WIDGET_WINDOWS)?;
    let _guard = lock_calendar_store();
    let cfg = load_google_calendar_config();
    Ok(load_calendar_store(!cfg.refresh_token.trim().is_empty()))
}

#[tauri::command]
pub(crate) fn calendar_upsert_event(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    event: CalendarUpsertInput,
) -> Result<CalendarStore, String> {
    ensure_window_allowed(window.label(), GCAL_WIDGET_WINDOWS)?;
    let store = {
        let _guard = lock_calendar_store();
        let cfg = load_google_calendar_config();
        let connected = !cfg.refresh_token.trim().is_empty();
        let mut store = load_calendar_store(connected);
        upsert_event_in_store(&mut store, event)?;
        save_calendar_store(&store)?;
        store
    };
    emit_calendar_updated(&app_handle, &store);
    if store.google_connected && !store.pending_ops.is_empty() {
        spawn_google_calendar_auto_sync(app_handle);
    }
    Ok(store)
}

#[tauri::command]
pub(crate) fn calendar_delete_event(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    event_id: String,
) -> Result<CalendarStore, String> {
    ensure_window_allowed(window.label(), GCAL_WIDGET_WINDOWS)?;
    let store = {
        let _guard = lock_calendar_store();
        let cfg = load_google_calendar_config();
        let connected = !cfg.refresh_token.trim().is_empty();
        let mut store = load_calendar_store(connected);
        delete_event_in_store(&mut store, event_id.trim())?;
        save_calendar_store(&store)?;
        store
    };
    emit_calendar_updated(&app_handle, &store);
    if store.google_connected && !store.pending_ops.is_empty() {
        spawn_google_calendar_auto_sync(app_handle);
    }
    Ok(store)
}

#[tauri::command]
pub(crate) fn calendar_resolve_conflict(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    event_id: String,
    resolution: String,
) -> Result<CalendarResolveResult, String> {
    ensure_window_allowed(window.label(), GCAL_WIDGET_WINDOWS)?;
    let (status, store) = {
        let _guard = lock_calendar_store();
        let cfg = load_google_calendar_config();
        let connected = !cfg.refresh_token.trim().is_empty();
        let mut store = load_calendar_store(connected);
        resolve_conflict_in_store(&mut store, event_id.trim(), resolution.trim())?;
        save_calendar_store(&store)?;
        (build_gcal_status(&cfg, &store), store)
    };
    emit_calendar_updated(&app_handle, &store);
    if store.google_connected && !store.pending_ops.is_empty() {
        spawn_google_calendar_auto_sync(app_handle);
    }
    Ok(CalendarResolveResult { status, state: store })
}

#[tauri::command]
pub(crate) fn google_calendar_get_status(window: tauri::Window) -> Result<GoogleCalendarStatus, String> {
    ensure_window_allowed(window.label(), GCAL_WIDGET_WINDOWS)?;
    let _guard = lock_calendar_store();
    let cfg = load_google_calendar_config();
    let store = load_calendar_store(!cfg.refresh_token.trim().is_empty());
    Ok(build_gcal_status(&cfg, &store))
}

#[tauri::command]
pub(crate) fn google_calendar_update_prefs(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    selected_calendar_ids: Vec<String>,
    writable_calendar_id: Option<String>,
) -> Result<GoogleCalendarStatus, String> {
    ensure_window_allowed(window.label(), GCAL_SETTINGS_WINDOWS)?;
    let (status, store, added_remote_cal) = {
        let _guard = lock_calendar_store();
        let cfg = load_google_calendar_config();
        let connected = !cfg.refresh_token.trim().is_empty();
        let mut store = load_calendar_store(connected);
        let prev_sel: HashSet<String> = store.selected_calendar_ids.iter().cloned().collect();
        let mut cleaned_sel: Vec<String> = selected_calendar_ids
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if !cleaned_sel.contains(&"local".to_string()) {
            cleaned_sel.insert(0, "local".to_string());
        }
        let added_remote = cleaned_sel
            .iter()
            .any(|id| id != "local" && !prev_sel.contains(id));
        store.selected_calendar_ids = cleaned_sel;
        store.user_customized_calendars = true;
        for cal in &mut store.calendars {
            cal.selected = store.selected_calendar_ids.contains(&cal.id);
        }
        if let Some(wid) = writable_calendar_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            if let Some(target_cal) = store.calendars.iter().find(|c| c.id == wid) {
                if !is_calendar_writable(target_cal) {
                    return Err("Lịch chỉ xem không thể chọn làm lịch mặc định để ghi sự kiện.".to_string());
                }
                store.writable_calendar_id = wid;
            }
        }
        save_calendar_store(&store)?;
        (build_gcal_status(&cfg, &store), store, added_remote)
    };
    emit_calendar_updated(&app_handle, &store);
    if store.google_connected && added_remote_cal {
        spawn_google_calendar_auto_sync(app_handle);
    }
    Ok(status)
}

#[tauri::command]
pub(crate) async fn google_calendar_disconnect(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
) -> Result<bool, String> {
    ensure_window_allowed(window.label(), GCAL_SETTINGS_WINDOWS)?;
    let store = {
        let _guard = lock_calendar_store();
        let mut cfg = load_google_calendar_config();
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
        save_google_calendar_config(&cfg)?;
        crate::cleanup_token_backups_for_file("google_calendar.txt");
        if !tok_to_revoke.trim().is_empty() {
            crate::revoke_google_oauth_token_best_effort(&tok_to_revoke);
        }

        let mut store = load_calendar_store(false);
        store.google_connected = false;
        store.calendars.retain(|c| c.id == "local");
        store.selected_calendar_ids = vec!["local".to_string()];
        store.writable_calendar_id = "local".to_string();
        store.user_customized_calendars = false;
        store.sync_tokens.clear();
        store.conflicts.clear();
        store.last_error.clear();
        store.error_kind.clear();
        store.action_url.clear();
        store.sync_status = "idle".to_string();
        save_calendar_store(&store)?;
        store
    };
    emit_calendar_updated(&app_handle, &store);
    Ok(true)
}

fn run_google_calendar_sync_blocking(
    app_handle: &tauri::AppHandle,
) -> Result<CalendarSyncResult, String> {
    let _sync_guard = GOOGLE_CALENDAR_SYNC_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let (mut cfg, mut store) = {
        let _guard = lock_calendar_store();
        let cfg = load_google_calendar_config();
        let connected = !cfg.refresh_token.trim().is_empty();
        let store = load_calendar_store(connected);
        (cfg, store)
    };
    if cfg.refresh_token.trim().is_empty() {
        return Err("Chưa kết nối Google Calendar.".to_string());
    }
    let summary = match sync_google_calendars_and_events(&mut cfg, &mut store) {
        Ok(s) => s,
        Err(e) => {
            let err_store = {
                let _guard = lock_calendar_store();
                let mut latest = load_calendar_store(!cfg.refresh_token.trim().is_empty());
                latest.last_error = e.clone();
                latest.error_kind = store.error_kind.clone();
                latest.action_url = store.action_url.clone();
                latest.sync_status = "error".to_string();
                let _ = save_calendar_store(&latest);
                latest
            };
            emit_calendar_updated(app_handle, &err_store);
            return Err(e);
        }
    };
    emit_calendar_updated(app_handle, &store);
    Ok(CalendarSyncResult {
        status: build_gcal_status(&cfg, &store),
        state: store,
        synced_summary: summary,
    })
}

pub(crate) fn spawn_google_calendar_auto_sync(app_handle: tauri::AppHandle) {
    if !try_begin_or_reschedule_sync(
        &GOOGLE_CALENDAR_SYNC_IN_FLIGHT,
        &GOOGLE_CALENDAR_SYNC_RESCHEDULE,
    ) {
        return;
    }
    tauri::async_runtime::spawn_blocking(move || {
        for _pass in 0..4 {
            let connected = !load_google_calendar_config().refresh_token.trim().is_empty();
            if connected {
                let _ = run_google_calendar_sync_blocking(&app_handle);
            }
            if !finish_or_continue_sync(
                &GOOGLE_CALENDAR_SYNC_IN_FLIGHT,
                &GOOGLE_CALENDAR_SYNC_RESCHEDULE,
            ) {
                return;
            }
        }
        GOOGLE_CALENDAR_SYNC_IN_FLIGHT.store(false, Ordering::Release);
        GOOGLE_CALENDAR_SYNC_RESCHEDULE.store(false, Ordering::Release);
    });
}

pub(crate) fn start_google_calendar_auto_sync_loop(app_handle: tauri::AppHandle) {
    let _ = std::thread::Builder::new()
        .name("island-gcal-autosync".to_string())
        .spawn(move || {
            std::thread::sleep(Duration::from_secs(8));
            loop {
                let connected = !load_google_calendar_config().refresh_token.trim().is_empty();
                if connected {
                    spawn_google_calendar_auto_sync(app_handle.clone());
                }
                std::thread::sleep(Duration::from_secs(90));
            }
        });
}

#[tauri::command]
pub(crate) async fn google_calendar_sync(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
) -> Result<CalendarSyncResult, String> {
    ensure_window_allowed(window.label(), GCAL_WIDGET_WINDOWS)?;
    let app_clone = app_handle.clone();
    tauri::async_runtime::spawn_blocking(move || run_google_calendar_sync_blocking(&app_clone))
        .await
        .map_err(|e| format!("Lỗi tác vụ đồng bộ lịch: {}", e))?
}

#[tauri::command]
pub(crate) async fn google_calendar_start_auth(
    window: tauri::Window,
    app_handle: tauri::AppHandle,
    client_id: Option<String>,
    client_secret: Option<String>,
) -> Result<GoogleCalendarStatus, String> {
    ensure_window_allowed(window.label(), GCAL_SETTINGS_WINDOWS)?;
    let seq = GOOGLE_CALENDAR_AUTH_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    let app_for_emit = app_handle.clone();

    tauri::async_runtime::spawn_blocking(move || -> Result<GoogleCalendarStatus, String> {
        let mut cfg = load_google_calendar_config();
        let ov_id = client_id.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty());
        let ov_sec = client_secret.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty());
        if let Some(id_val) = ov_id {
            cfg.client_id = id_val.to_string();
        }
        if let Some(sec_val) = ov_sec {
            cfg.client_secret = sec_val.to_string();
        }
        let (custom_id, custom_sec) = resolve_gcal_oauth_creds(&cfg, ov_id, ov_sec);
        let use_backend_oauth = custom_id.is_empty() || custom_sec.is_empty();
        let (eff_id, eff_sec) = if !use_backend_oauth {
            (custom_id, custom_sec)
        } else if crate::backend_google_oauth_available() {
            (crate::backend_fetch_google_client_id()?, String::new())
        } else {
            return Err("Thiếu khóa Google OAuth Desktop. Hãy mở Tùy chọn nâng cao để nạp file client_secret.json.".to_string());
        };

        let listener = std::net::TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("Không thể mở cổng đăng nhập cục bộ: {}", e))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Lỗi đọc cổng đăng nhập: {}", e))?
            .port();
        let _ = listener.set_nonblocking(true);

        let redirect_uri = format!("http://127.0.0.1:{}/callback", port);
        let state_token = base64url_no_pad(&csprng_bytes(24)?);
        let code_verifier = base64url_no_pad(&csprng_bytes(32)?);
        let code_challenge = pkce_s256_challenge(&code_verifier);
        let auth_url = format!(
            "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&state={}&code_challenge={}&code_challenge_method=S256",
            url_encode(&eff_id),
            url_encode(&redirect_uri),
            url_encode(GCAL_SCOPES),
            url_encode(&state_token),
            url_encode(&code_challenge)
        );

        app_for_emit
            .opener()
            .open_url(&auth_url, None::<&str>)
            .map_err(|e| format!("Không thể mở trình duyệt đăng nhập Google: {}", e))?;

        let deadline = Instant::now() + Duration::from_secs(180);
        let mut auth_code: Option<String> = None;

        while Instant::now() < deadline {
            if GOOGLE_CALENDAR_AUTH_SEQ.load(Ordering::SeqCst) != seq {
                return Err("Đã hủy phiên đăng nhập cũ do có yêu cầu mới.".to_string());
            }
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
                    let mut buf = [0u8; 4096];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let target = req.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("/");
                    if !target.starts_with("/callback") {
                        let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        continue;
                    }
                    let query = target.split_once('?').map(|(_, q)| q).unwrap_or("");
                    let mut code_val = None;
                    let mut err_val = None;
                    let mut ret_state = None;
                    for pair in query.split('&') {
                        if let Some((k, v)) = pair.split_once('=') {
                            match k {
                                "code" => code_val = Some(url_decode_component(v)),
                                "error" => err_val = Some(url_decode_component(v)),
                                "state" => ret_state = Some(url_decode_component(v)),
                                _ => {}
                            }
                        }
                    }
                    if !ret_state
                        .as_deref()
                        .is_some_and(|s| crate::constant_time_str_eq(s, &state_token))
                    {
                        let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                        continue;
                    }
                    let html = if err_val.is_some() {
                        "<!doctype html><html lang='vi'><meta charset='utf-8'><body style='font-family:Segoe UI,sans-serif;background:#141414;color:#f5f4ef;display:grid;place-items:center;height:100vh'><h2>Đã hủy kết nối Google Calendar. Bạn có thể đóng tab này.</h2></body></html>"
                    } else {
                        "<!doctype html><html lang='vi'><meta charset='utf-8'><body style='font-family:Segoe UI,sans-serif;background:#141414;color:#f5f4ef;display:grid;place-items:center;height:100vh'><h2>Đã kết nối Google Calendar với Nimovay! Bạn có thể đóng tab này.</h2></body></html>"
                    };
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        html.len(),
                        html
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                    if let Some(e) = err_val {
                        return Err(format!("Đăng nhập Google bị hủy: {}", e));
                    }
                    if let Some(c) = code_val {
                        auth_code = Some(c);
                        break;
                    }
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(80));
                }
                Err(_) => break,
            }
        }

        let code = auth_code.ok_or_else(|| "Hết thời gian chờ đăng nhập Google Calendar (180 giây).".to_string())?;
        let raw_tok = if use_backend_oauth {
            crate::backend_exchange_google_code(&code, &redirect_uri, &code_verifier)?
        } else {
            let form = format!(
                "code={}&client_id={}&client_secret={}&redirect_uri={}&grant_type=authorization_code&code_verifier={}",
                url_encode(&code),
                url_encode(&eff_id),
                url_encode(&eff_sec),
                url_encode(&redirect_uri),
                url_encode(&code_verifier)
            );
            curl_post_form_secret("https://oauth2.googleapis.com/token", &form, 12)?
        };
        let tok_json: serde_json::Value = serde_json::from_str(&raw_tok)
            .map_err(|_| "Phản hồi token Google Calendar không hợp lệ".to_string())?;
        if let Some(err) = tok_json.get("error").and_then(|x| x.as_str()) {
            return Err(format!("Không lấy được token Google Calendar: {}", err));
        }
        let acc = tok_json
            .get("access_token")
            .and_then(|x| x.as_str())
            .ok_or_else(|| "Thiếu access_token từ Google".to_string())?
            .to_string();
        if let Some(granted_scope) = tok_json.get("scope").and_then(|x| x.as_str()) {
            if !has_calendar_scope(granted_scope) {
                return Err("Bạn chưa tích chọn ô cấp quyền Google Calendar trên màn hình đăng nhập Google. Hãy bấm Kết nối lại và tích chọn quyền Lịch.".to_string());
            }
        }
        if let Some(ref_tok) = tok_json.get("refresh_token").and_then(|x| x.as_str()) {
            if !ref_tok.trim().is_empty() {
                cfg.refresh_token = ref_tok.to_string();
            }
        }
        cfg.access_token = acc.clone();
        cfg.expires_at = now_unix_secs() + tok_json.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600);
        if let Some(mail) = fetch_google_user_email(&acc) {
            cfg.email = mail;
        }
        {
            let _guard = lock_calendar_store();
            save_google_calendar_config(&cfg)?;
        }

        let mut store = {
            let _guard = lock_calendar_store();
            load_calendar_store(true)
        };
        if let Err(e) = sync_google_calendars_and_events(&mut cfg, &mut store) {
            let _guard = lock_calendar_store();
            let mut latest = load_calendar_store(!cfg.refresh_token.trim().is_empty());
            latest.last_error = e;
            latest.error_kind = store.error_kind.clone();
            latest.action_url = store.action_url.clone();
            latest.sync_status = "error".to_string();
            let _ = save_calendar_store(&latest);
            store = latest;
        }
        emit_calendar_updated(&app_for_emit, &store);
        Ok(build_gcal_status(&cfg, &store))
    })
    .await
    .map_err(|e| format!("Lỗi tác vụ đăng nhập Google Calendar: {}", e))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_day_inclusive_exclusive_dates_handle_months_and_leap_years() {
        assert_eq!(
            local_all_day_to_google_exclusive_end("2025-02-28").unwrap(),
            "2025-03-01"
        );
        assert_eq!(
            local_all_day_to_google_exclusive_end("2024-02-28").unwrap(),
            "2024-02-29"
        );
        assert_eq!(
            local_all_day_to_google_exclusive_end("2025-12-31").unwrap(),
            "2026-01-01"
        );
        assert_eq!(
            google_exclusive_end_to_local_inclusive("2025-02-28", "2025-03-01"),
            "2025-02-28"
        );
        assert_eq!(
            google_exclusive_end_to_local_inclusive("2025-12-30", "2026-01-01"),
            "2025-12-31"
        );
    }

    #[test]
    fn read_only_calendars_reject_writes_and_deletes() {
        let mut store = CalendarStore::default();
        store.calendars.push(CalendarListEntry {
            id: "vi.vietnamese#holiday@group.v.calendar.google.com".to_string(),
            summary: "Ngày lễ Việt Nam".to_string(),
            access_role: "reader".to_string(),
            writable: false,
            selected: true,
            primary: false,
            background_color: "#10b981".to_string(),
        });
        let err = upsert_event_in_store(
            &mut store,
            CalendarUpsertInput {
                calendar_id: "vi.vietnamese#holiday@group.v.calendar.google.com".to_string(),
                title: "Không được phép ghi".to_string(),
                start_date: "2026-02-17".to_string(),
                ..Default::default()
            },
        );
        assert!(err.is_err());
        assert!(err.unwrap_err().contains("chỉ xem"));
    }

    #[test]
    fn incremental_sync_url_and_nimovay_id_prevent_duplicates() {
        let inc_url = build_events_list_url("primary", Some("tok_123"), None);
        assert!(inc_url.contains("syncToken=tok_123"));
        assert!(!inc_url.contains("orderBy"));
        assert!(!inc_url.contains("timeMin"));

        let mut store = CalendarStore::default();
        store.calendars.push(CalendarListEntry {
            id: "primary".to_string(),
            summary: "Lịch chính".to_string(),
            access_role: "owner".to_string(),
            writable: true,
            selected: true,
            primary: true,
            background_color: "#0a84ff".to_string(),
        });
        let local_ev = upsert_event_in_store(
            &mut store,
            CalendarUpsertInput {
                calendar_id: "primary".to_string(),
                title: "Họp đầu tuần".to_string(),
                all_day: true,
                start_date: "2026-03-02".to_string(),
                end_date: "2026-03-02".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        // Mark synced local_dirty=false without google_id yet, then pull remote copy carrying nimovayEventId
        store.events.iter_mut().find(|e| e.id == local_ev.id).unwrap().local_dirty = false;
        let remote_raw = serde_json::json!({
            "id": "remote_abc",
            "etag": "\"etag_1\"",
            "summary": "Họp đầu tuần",
            "start": { "date": "2026-03-02" },
            "end": { "date": "2026-03-03" },
            "extendedProperties": { "private": { "nimovayEventId": local_ev.nimovay_event_id } }
        });
        apply_remote_events_page(&mut store, "primary", &[remote_raw], Some("tok_456"), true, None);
        assert_eq!(store.events.len(), 1);
        assert_eq!(store.events[0].google_id.as_deref(), Some("remote_abc"));
        assert_eq!(store.events[0].end_date, "2026-03-02");
        assert_eq!(store.sync_tokens.get("primary").map(|s| s.as_str()), Some("tok_456"));
    }

    #[test]
    fn conflict_preserves_both_sides_until_explicit_resolution() {
        let mut store = CalendarStore::default();
        store.calendars.push(CalendarListEntry {
            id: "primary".to_string(),
            access_role: "owner".to_string(),
            writable: true,
            ..Default::default()
        });
        let local_ev = CalendarEventItem {
            id: "ev_1".to_string(),
            google_id: Some("g_1".to_string()),
            calendar_id: "primary".to_string(),
            etag: Some("\"old\"".to_string()),
            nimovay_event_id: "ev_1".to_string(),
            title: "Bản trên máy".to_string(),
            start_date: "2026-04-01".to_string(),
            end_date: "2026-04-01".to_string(),
            writable: true,
            local_dirty: true,
            ..Default::default()
        };
        store.events.push(local_ev.clone());
        let mut remote_ev = local_ev.clone();
        remote_ev.title = "Bản trên Google".to_string();
        remote_ev.etag = Some("\"new\"".to_string());
        remote_ev.local_dirty = false;

        record_precondition_conflict(&mut store, &local_ev, Some(remote_ev));
        assert_eq!(store.conflicts.len(), 1);
        assert_eq!(store.sync_status, "conflict");

        resolve_conflict_in_store(&mut store, "ev_1", "keep_local").unwrap();
        assert!(store.conflicts.is_empty());
        assert_eq!(store.events[0].title, "Bản trên máy");
        assert_eq!(store.events[0].etag.as_deref(), Some("\"new\""));
        assert_eq!(store.pending_ops.len(), 1);
        assert!(store.pending_ops[0].force);
    }

    #[test]
    fn offline_edits_queue_and_resolve_keep_remote() {
        let mut store = CalendarStore::default();
        store.calendars.push(CalendarListEntry {
            id: "primary".to_string(),
            access_role: "writer".to_string(),
            writable: true,
            ..Default::default()
        });
        let ev = upsert_event_in_store(
            &mut store,
            CalendarUpsertInput {
                calendar_id: "primary".to_string(),
                title: "Tạo khi mất mạng".to_string(),
                start_date: "2026-05-10".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(store.pending_ops.len(), 1);
        assert_eq!(store.pending_ops[0].kind, "upsert");
        delete_event_in_store(&mut store, &ev.id).unwrap();
        assert!(store.pending_ops.is_empty());
        assert!(store.events.is_empty());
    }

    #[test]
    fn sanitize_hex_color_rejects_css_injection() {
        assert_eq!(sanitize_hex_color(Some(" #0a84ff ")).as_deref(), Some("#0a84ff"));
        assert_eq!(sanitize_hex_color(Some("#fff")).as_deref(), Some("#fff"));
        assert_eq!(sanitize_hex_color(Some("red;background-image:url(https://evil.tld)")), None);
        assert_eq!(sanitize_hex_color(Some("#12345")), None);
        assert_eq!(sanitize_hex_color(None), None);
    }

    #[test]
    fn has_calendar_scope_validates_full_or_granular_scopes() {
        assert!(has_calendar_scope(
            "https://www.googleapis.com/auth/userinfo.email https://www.googleapis.com/auth/calendar"
        ));
        assert!(has_calendar_scope(
            "https://www.googleapis.com/auth/calendar.calendarlist.readonly https://www.googleapis.com/auth/calendar.events"
        ));
        assert!(!has_calendar_scope(
            "https://www.googleapis.com/auth/userinfo.email"
        ));
        assert!(!has_calendar_scope(
            "https://www.googleapis.com/auth/calendar.calendarlist.readonly"
        ));
    }

    #[test]
    fn classify_google_calendar_error_detects_disabled_api_and_insufficient_scope() {
        let disabled_body = serde_json::json!({
            "error": {
                "code": 403,
                "message": "Google Calendar API has not been used in project 123456 before or it is disabled.",
                "status": "PERMISSION_DENIED",
                "errors": [{ "reason": "accessNotConfigured", "message": "Access Not Configured" }],
                "details": [{
                    "reason": "SERVICE_DISABLED",
                    "metadata": {
                        "activationUrl": "https://console.developers.google.com/apis/api/calendar-json.googleapis.com/overview?project=123456"
                    }
                }]
            }
        }).to_string();
        let (kind, msg, url) = classify_google_calendar_error(403, &disabled_body);
        assert_eq!(kind, GcalHttpErrorKind::ApiDisabled);
        assert!(msg.contains("Google Calendar API chưa được bật"));
        assert_eq!(
            url,
            "https://console.developers.google.com/apis/api/calendar-json.googleapis.com/overview?project=123456"
        );

        let evil_url_body = serde_json::json!({
            "error": {
                "code": 403,
                "message": "Calendar API is disabled.",
                "details": [{
                    "reason": "SERVICE_DISABLED",
                    "metadata": { "activationUrl": "https://evil.example.com/phish" }
                }]
            }
        }).to_string();
        let (kind2, _, fallback_url) = classify_google_calendar_error(403, &evil_url_body);
        assert_eq!(kind2, GcalHttpErrorKind::ApiDisabled);
        assert_eq!(fallback_url, DEFAULT_GCAL_CONSOLE_URL);

        let scope_body = serde_json::json!({
            "error": {
                "code": 403,
                "message": "Request had insufficient authentication scopes.",
                "status": "PERMISSION_DENIED",
                "errors": [{ "reason": "insufficientPermissions" }]
            }
        }).to_string();
        let (kind3, msg3, url3) = classify_google_calendar_error(403, &scope_body);
        assert_eq!(kind3, GcalHttpErrorKind::InsufficientPermissions);
        assert!(msg3.contains("Cấp quyền lại"));
        assert!(url3.is_empty());
    }

    #[test]
    fn first_google_sync_auto_selects_primary_and_google_selected_calendars() {
        let mut store = CalendarStore::default();
        assert_eq!(store.selected_calendar_ids, vec!["local".to_string()]);
        assert!(!store.user_customized_calendars);

        let items = vec![
            serde_json::json!({
                "id": "user@gmail.com",
                "summary": "Lịch chính",
                "accessRole": "owner",
                "primary": true,
                "selected": true,
                "backgroundColor": "#f98a69"
            }),
            serde_json::json!({
                "id": "vi.vietnamese#holiday@group.v.calendar.google.com",
                "summary": "Ngày lễ ở Việt Nam",
                "accessRole": "reader",
                "selected": true,
                "backgroundColor": "#10b981"
            }),
            serde_json::json!({
                "id": "extra@group.calendar.google.com",
                "summary": "Lịch ẩn trên điện thoại",
                "accessRole": "reader",
                "selected": false
            }),
        ];

        apply_google_calendar_list(&mut store, &items);
        assert!(store.selected_calendar_ids.contains(&"local".to_string()));
        assert!(store.selected_calendar_ids.contains(&"user@gmail.com".to_string()));
        assert!(store
            .selected_calendar_ids
            .contains(&"vi.vietnamese#holiday@group.v.calendar.google.com".to_string()));
        assert!(!store
            .selected_calendar_ids
            .contains(&"extra@group.calendar.google.com".to_string()));
        assert_eq!(store.writable_calendar_id, "user@gmail.com");

        // Once user explicitly customizes selection back to local-only, subsequent syncs respect it
        store.user_customized_calendars = true;
        store.selected_calendar_ids = vec!["local".to_string()];
        apply_google_calendar_list(&mut store, &items);
        assert_eq!(store.selected_calendar_ids, vec!["local".to_string()]);
        assert!(!store.calendars.iter().find(|c| c.id == "user@gmail.com").unwrap().selected);
    }

    #[test]
    fn full_events_list_url_includes_rolling_time_window_and_timezone() {
        let full_url = build_events_list_url("user@gmail.com", None, None);
        assert!(full_url.contains("singleEvents=true"));
        assert!(full_url.contains("timeMin="));
        assert!(full_url.contains("timeMax="));
        assert!(full_url.contains("timeZone=Asia%2FHo_Chi_Minh"));

        let inc_url = build_events_list_url("user@gmail.com", Some("tok_next"), None);
        assert!(inc_url.contains("syncToken=tok_next"));
        assert!(!inc_url.contains("timeMin="));
        assert!(!inc_url.contains("singleEvents="));

        let (tmin, tmax) = default_calendar_sync_window_utc(1_765_000_000);
        assert_eq!(tmin, "2024-01-01T00:00:00Z");
        assert_eq!(tmax, "2027-01-01T00:00:00Z");
    }

    #[test]
    fn calendar_event_pruning_caps_bloated_store_and_skips_auto_selecting_lunar_feed() {
        let mut store = CalendarStore::default();
        let now_secs = 1_796_700_000; // Late 2026
        store.events.push(CalendarEventItem {
            id: "local_1".into(),
            calendar_id: "local".into(),
            title: "Lịch cục bộ".into(),
            start_date: "2020-01-01".into(),
            end_date: "2020-01-01".into(),
            writable: true,
            ..Default::default()
        });
        store.events.push(CalendarEventItem {
            id: "dirty_1".into(),
            calendar_id: "primary".into(),
            title: "Chờ đẩy lên".into(),
            start_date: "2020-01-02".into(),
            end_date: "2020-01-02".into(),
            local_dirty: true,
            writable: true,
            ..Default::default()
        });
        for i in 0..3000 {
            store.events.push(CalendarEventItem {
                id: format!("lunar_{i}"),
                google_id: Some(format!("gl_{i}")),
                calendar_id: "lunar_sub".into(),
                title: format!("Ngày âm {i}"),
                start_date: "2026-12-08".into(),
                end_date: "2026-12-08".into(),
                ..Default::default()
            });
            store.events.push(CalendarEventItem {
                id: format!("old_{i}"),
                google_id: Some(format!("go_{i}")),
                calendar_id: "primary".into(),
                title: format!("Sự kiện cũ {i}"),
                start_date: "2018-05-01".into(),
                end_date: "2018-05-01".into(),
                ..Default::default()
            });
        }

        let pruned = prune_calendar_events_in_place(&mut store, now_secs);
        assert!(pruned >= 4500);
        assert!(store.events.len() <= MAX_TOTAL_CALENDAR_EVENTS);
        assert_eq!(
            store.events.iter().filter(|e| e.calendar_id == "lunar_sub").count(),
            MAX_EVENTS_PER_CALENDAR
        );
        assert!(store.events.iter().any(|e| e.id == "local_1"));
        assert!(store.events.iter().any(|e| e.id == "dirty_1"));

        let mut list_store = CalendarStore::default();
        let cal_items = vec![
            serde_json::json!({
                "id": "user@gmail.com",
                "summary": "user@gmail.com",
                "accessRole": "owner",
                "primary": true,
                "selected": true
            }),
            serde_json::json!({
                "id": "vi.holiday",
                "summary": "Ngày lễ ở Việt Nam",
                "accessRole": "reader",
                "selected": true
            }),
            serde_json::json!({
                "id": "lunar@group.v.calendar.google.com",
                "summary": "Lịch Âm",
                "accessRole": "reader",
                "selected": true
            }),
        ];
        apply_google_calendar_list(&mut list_store, &cal_items);
        assert!(list_store.selected_calendar_ids.contains(&"user@gmail.com".to_string()));
        assert!(list_store.selected_calendar_ids.contains(&"vi.holiday".to_string()));
        assert!(!list_store
            .selected_calendar_ids
            .contains(&"lunar@group.v.calendar.google.com".to_string()));
    }

    #[test]
    fn auto_sync_single_flight_coalesces_concurrent_triggers() {
        let in_flight = AtomicBool::new(false);
        let reschedule = AtomicBool::new(false);

        assert!(try_begin_or_reschedule_sync(&in_flight, &reschedule));
        assert!(in_flight.load(Ordering::Acquire));
        assert!(!reschedule.load(Ordering::Acquire));

        // Concurrent mutations while pass #1 is running coalesce into a single follow-up pass.
        assert!(!try_begin_or_reschedule_sync(&in_flight, &reschedule));
        assert!(!try_begin_or_reschedule_sync(&in_flight, &reschedule));
        assert!(reschedule.load(Ordering::Acquire));

        assert!(finish_or_continue_sync(&in_flight, &reschedule));
        assert!(in_flight.load(Ordering::Acquire));
        assert!(!reschedule.load(Ordering::Acquire));

        // After the follow-up pass finishes with no new requests, slot releases cleanly.
        assert!(!finish_or_continue_sync(&in_flight, &reschedule));
        assert!(!in_flight.load(Ordering::Acquire));
        assert!(try_begin_or_reschedule_sync(&in_flight, &reschedule));
    }

    #[test]
    fn completed_push_ops_are_not_resurrected_and_preserve_genuinely_new_inflight_ops() {
        let mut store = CalendarStore::default();
        store.events.push(CalendarEventItem {
            id: "ev_1".into(),
            nimovay_event_id: "ev_1".into(),
            calendar_id: "user@gmail.com".into(),
            google_id: Some("g_100".into()),
            etag: Some("\"e1\"".into()),
            title: "haha".into(),
            start_date: "2026-12-10".into(),
            end_date: "2026-12-10".into(),
            start_time: "09:00".into(),
            end_time: "10:00".into(),
            local_dirty: false,
            writable: true,
            ..Default::default()
        });

        let mut latest_stale = CalendarStore::default();
        latest_stale.events.push(CalendarEventItem {
            id: "ev_1".into(),
            nimovay_event_id: "ev_1".into(),
            calendar_id: "user@gmail.com".into(),
            google_id: None,
            etag: None,
            title: "haha".into(),
            start_date: "2026-12-10".into(),
            end_date: "2026-12-10".into(),
            start_time: "09:00".into(),
            end_time: "10:00".into(),
            local_dirty: true,
            writable: true,
            ..Default::default()
        });
        latest_stale.pending_ops.push(PendingCalendarOp {
            op_id: "op_old".into(),
            kind: "upsert".into(),
            event_id: "ev_1".into(),
            calendar_id: "user@gmail.com".into(),
            google_id: None,
            etag: None,
            force: false,
        });

        let completed: HashSet<String> = HashSet::from(["op_old".to_string()]);
        merge_inflight_calendar_ops(&mut store, &latest_stale, &completed);

        assert!(
            store.pending_ops.is_empty(),
            "already-pushed op_old must not be resurrected from stale disk snapshot"
        );
        assert_eq!(store.events[0].google_id.as_deref(), Some("g_100"));
        assert!(!store.events[0].local_dirty);

        // Concurrent user edit during sync mints a fresh op_new while latest still lacks google_id.
        let mut latest_concurrent = CalendarStore::default();
        latest_concurrent.events.push(CalendarEventItem {
            id: "ev_1".into(),
            nimovay_event_id: "ev_1".into(),
            calendar_id: "user@gmail.com".into(),
            google_id: None,
            etag: None,
            title: "haha edited".into(),
            start_date: "2026-12-10".into(),
            end_date: "2026-12-10".into(),
            start_time: "09:00".into(),
            end_time: "10:00".into(),
            local_dirty: true,
            writable: true,
            ..Default::default()
        });
        latest_concurrent.pending_ops.push(PendingCalendarOp {
            op_id: "op_new".into(),
            kind: "upsert".into(),
            event_id: "ev_1".into(),
            calendar_id: "user@gmail.com".into(),
            google_id: None,
            etag: None,
            force: false,
        });

        merge_inflight_calendar_ops(&mut store, &latest_concurrent, &completed);
        assert_eq!(store.pending_ops.len(), 1);
        assert_eq!(store.pending_ops[0].op_id, "op_new");
        assert_eq!(store.pending_ops[0].google_id.as_deref(), Some("g_100"));
        assert_eq!(store.events[0].title, "haha edited");
        assert_eq!(
            store.events[0].google_id.as_deref(),
            Some("g_100"),
            "concurrent edit must inherit newly assigned google_id so next pass uses PATCH instead of duplicate POST"
        );
    }

    #[test]
    fn idempotent_dedupe_links_existing_event_by_nimovay_id_or_content_without_duplicate() {
        let remote_same_content = CalendarEventItem {
            id: "g_user@gmail.com_gid_1".into(),
            nimovay_event_id: "g_user@gmail.com_gid_1".into(),
            calendar_id: "user@gmail.com".into(),
            google_id: Some("gid_1".into()),
            etag: Some("\"etag_1\"".into()),
            title: "haha".into(),
            start_date: "2026-12-10".into(),
            end_date: "2026-12-10".into(),
            start_time: "09:00".into(),
            end_time: "10:00".into(),
            ..Default::default()
        };
        let local_stub = CalendarEventItem {
            id: "ev_local_1".into(),
            nimovay_event_id: "ev_local_1".into(),
            calendar_id: "user@gmail.com".into(),
            google_id: None,
            title: " haha ".into(),
            start_date: "2026-12-10".into(),
            end_date: "".into(),
            start_time: "09:00".into(),
            end_time: "".into(),
            local_dirty: true,
            ..Default::default()
        };
        assert!(events_have_same_content(&remote_same_content, &local_stub));

        let different_time = CalendarEventItem {
            start_time: "14:00".into(),
            ..local_stub.clone()
        };
        assert!(!events_have_same_content(&remote_same_content, &different_time));

        let mut different_cal = local_stub.clone();
        different_cal.calendar_id = "other@gmail.com".into();
        assert!(!events_have_same_content(&remote_same_content, &different_cal));

        let mut store = CalendarStore::default();
        store.events.push(remote_same_content.clone());
        store.events.push(local_stub.clone());

        let found_by_content = find_matching_synced_event_on_calendar(&store, &local_stub);
        assert_eq!(
            found_by_content,
            Some(("gid_1".to_string(), Some("\"etag_1\"".to_string())))
        );

        let local_by_nid = CalendarEventItem {
            id: "ev_retry_stub".into(),
            nimovay_event_id: "shared_nimovay_id".into(),
            calendar_id: "user@gmail.com".into(),
            title: "renamed locally".into(),
            start_date: "2026-12-11".into(),
            end_date: "2026-12-11".into(),
            ..Default::default()
        };
        store.events.push(CalendarEventItem {
            id: "ev_remote_nid".into(),
            nimovay_event_id: "shared_nimovay_id".into(),
            calendar_id: "user@gmail.com".into(),
            google_id: Some("gid_nid".into()),
            etag: Some("\"etag_nid\"".into()),
            title: "original".into(),
            start_date: "2026-12-10".into(),
            end_date: "2026-12-10".into(),
            ..Default::default()
        });
        assert_eq!(
            find_matching_synced_event_on_calendar(&store, &local_by_nid),
            Some(("gid_nid".to_string(), Some("\"etag_nid\"".to_string())))
        );

        // Case 1: remote owner already present in store -> remove duplicate local stub cleanly.
        link_local_event_to_existing_remote(
            &mut store,
            "ev_local_1",
            "user@gmail.com",
            "gid_1".into(),
            Some("\"etag_1\"".into()),
        );
        assert!(!store.events.iter().any(|e| e.id == "ev_local_1"));
        assert_eq!(
            store
                .events
                .iter()
                .filter(|e| e.google_id.as_deref() == Some("gid_1"))
                .count(),
            1
        );

        // Case 2: remote match found via API and not yet in store -> bind google_id on local slot.
        store.events.push(CalendarEventItem {
            id: "ev_api_found".into(),
            nimovay_event_id: "ev_api_found".into(),
            calendar_id: "user@gmail.com".into(),
            google_id: None,
            local_dirty: true,
            title: "Found via API".into(),
            start_date: "2026-12-12".into(),
            end_date: "2026-12-12".into(),
            ..Default::default()
        });
        link_local_event_to_existing_remote(
            &mut store,
            "ev_api_found",
            "user@gmail.com",
            "gid_api".into(),
            Some("\"etag_api\"".into()),
        );
        let bound = store
            .events
            .iter()
            .find(|e| e.id == "ev_api_found")
            .expect("local slot should remain and be bound");
        assert_eq!(bound.google_id.as_deref(), Some("gid_api"));
        assert_eq!(bound.etag.as_deref(), Some("\"etag_api\""));
        assert!(!bound.local_dirty);
    }
}
