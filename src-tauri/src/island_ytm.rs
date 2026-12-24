//! Anonymous YouTube Music InnerTube catalog, lyrics tab, and audio streaming client.
//! Inspired by ytm-rs (GPL-3.0-only): uses WEB_REMIX for catalog/metadata and
//! VISIONOS / ANDROID_VR InnerTube player endpoints for plain MP4/AAC streams.

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use reqwest::header::{
    HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, COOKIE, ORIGIN, REFERER, USER_AGENT,
};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::{Mutex, RwLock};
use url::Url;

use crate::motly::api::stream::{OffsetStreamOutcome, StreamSink};
use crate::motly::api::verify_public_https_dns;
use crate::motly::models::{StreamQuality, Track};

pub const YTM_URN_PREFIX: &str = "youtube:video:";
pub const YTM_TRACK_ID_FLAG: u64 = 0x0018_0000_0000_0000;
const YTM_TRACK_ID_MASK: u64 = 0x0007_FFFF_FFFF_FFFF;

const YTM_ORIGIN: &str = "https://music.youtube.com";
const YT_ORIGIN: &str = "https://www.youtube.com";
const FALLBACK_WEB_VERSION: &str = "1.20261006.10.00";
const WEB_CACHE_TTL_SECS: u64 = 24 * 3600;
const CONSENT_COOKIE: &str = "SOCS=CAISAiAD";

const WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const VISIONOS_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const ANDROID_VR_VERSION: &str = "1.73.21";
const ANDROID_VR_UA: &str = "com.google.android.apps.youtube.vr.pico/1.73.21 (Linux; U; Android 10; A8110 Build/QKQ1) gzip";

const FILTER_SONGS: &str = "EgWKAQIIAWoQEAMQBBAJEAoQBRAREBAQFQ%3D%3D";
const FILTER_VIDEOS: &str = "EgWKAQIQAWoQEAMQBBAJEAoQBRAREBAQFQ%3D%3D";

const FIRST_CHUNK_BYTES: u64 = 64 * 1024;
const STREAM_CHUNK_BYTES: u64 = 256 * 1024;
const MAX_STREAM_REFRESHES: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum YtmUrlTarget {
    Video(String),
    Playlist(String),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct WebClientCache {
    version: String,
    visitor_data: String,
    fetched_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct YtmUser {
    pub name: String,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct YtmSession {
    pub cookie: String,
    #[serde(default)]
    pub session_index: u32,
    #[serde(default)]
    pub page_id: Option<String>,
    #[serde(default)]
    pub visitor_data: Option<String>,
    pub user: YtmUser,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct YtmPlaylistSummary {
    pub id: String,
    pub title: String,
    pub creator: String,
    pub track_count: u32,
    pub artwork_url: Option<String>,
}

/// Compact pure-Rust RFC 3174 SHA-1 hex digest used only for YouTube Music `SAPISIDHASH` headers.
fn sha1_hex(data: &[u8]) -> String {
    let mut msg = data.to_vec();
    let bit_len = (msg.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, &wt) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wt);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    format!(
        "{:08x}{:08x}{:08x}{:08x}{:08x}",
        h[0], h[1], h[2], h[3], h[4]
    )
}

fn cookie_value<'a>(cookie: &'a str, name: &str) -> Option<&'a str> {
    cookie.split(';').find_map(|pair| {
        let trimmed = pair.trim();
        let (k, v) = trimmed.split_once('=')?;
        if k.trim() == name {
            let v = v.trim();
            (!v.is_empty()).then_some(v)
        } else {
            None
        }
    })
}

pub fn has_ytm_auth_cookie(cookie: &str) -> bool {
    cookie_value(cookie, "SAPISID").is_some()
        || cookie_value(cookie, "__Secure-1PAPISID").is_some()
}

/// Accepts raw `Cookie` strings, `Cookie: ...`, or pasted browser cURL snippets containing YouTube cookies.
pub fn parse_ytm_cookie_input(raw: &str) -> Result<String, String> {
    let mut candidate = raw.replace(['\r', '\n'], " ").trim().to_string();
    if candidate.is_empty() {
        return Err("Hãy dán chuỗi Cookie từ music.youtube.com".into());
    }
    if candidate.to_ascii_lowercase().starts_with("curl ") {
        for flag in ["-H 'cookie:", "-H \"cookie:", "-H 'Cookie:", "-H \"Cookie:", "-b '", "-b \""] {
            if let Some(idx) = candidate.find(flag) {
                let quote = if flag.contains('\'') { '\'' } else { '"' };
                let after = &candidate[idx + flag.len()..];
                if let Some(end) = after.find(quote) {
                    candidate = after[..end].trim().to_string();
                    break;
                }
            }
        }
    }
    if let Some((_, rest)) = candidate.split_once(':') {
        if candidate[..candidate.find(':').unwrap_or(0)]
            .trim()
            .eq_ignore_ascii_case("cookie")
        {
            candidate = rest.trim().to_string();
        }
    }
    let clean = candidate
        .trim_matches(|c| c == '"' || c == '\'')
        .trim()
        .to_string();
    if !has_ytm_auth_cookie(&clean) {
        return Err("Không tìm thấy cookie SAPISID hoặc __Secure-1PAPISID hợp lệ của YouTube".into());
    }
    Ok(clean)
}

pub fn build_sapisidhash_header(cookie: &str, origin: &str, ts_secs: u64) -> Result<String, String> {
    let parts: Vec<String> = [
        ("SAPISIDHASH", "SAPISID"),
        ("SAPISID1PHASH", "__Secure-1PAPISID"),
        ("SAPISID3PHASH", "__Secure-3PAPISID"),
    ]
    .iter()
    .filter_map(|(scheme, name)| {
        let sid = cookie_value(cookie, name)?;
        let digest = sha1_hex(format!("{ts_secs} {sid} {origin}").as_bytes());
        Some(format!("{scheme} {ts_secs}_{digest}"))
    })
    .collect();
    if parts.is_empty() {
        return Err("Phiên YouTube Music thiếu SAPISID để ký xác thực".into());
    }
    Ok(parts.join(" "))
}

pub fn merge_rotated_cookies(existing: &str, set_cookies: &[String]) -> Option<String> {
    if set_cookies.is_empty() {
        return None;
    }
    let current_year = 1970 + unix_secs() / 31_556_952;
    let mut jar: Vec<(String, String)> = existing
        .split(';')
        .filter_map(|kv| {
            let (k, v) = kv.trim().split_once('=')?;
            Some((k.trim().to_string(), v.trim().to_string()))
        })
        .collect();
    let mut changed = false;

    for line in set_cookies {
        let mut parts = line.split(';');
        let Some((name, value)) = parts.next().and_then(|kv| kv.trim().split_once('=')) else {
            continue;
        };
        let name = name.trim();
        let value = value.trim();
        let attrs: Vec<&str> = parts.collect();
        let attr = |key: &str| {
            attrs.iter().find_map(|a| {
                a.trim()
                    .split_once('=')
                    .filter(|(k, _)| k.trim().eq_ignore_ascii_case(key))
                    .map(|(_, v)| v.trim())
            })
        };
        let wide = attr("domain").is_some_and(|d| {
            let d = d.trim_start_matches('.');
            d.eq_ignore_ascii_case("youtube.com") || d.eq_ignore_ascii_case("music.youtube.com")
        });
        let expired = value.is_empty()
            || attr("max-age").is_some_and(|a| a.parse::<i64>().is_ok_and(|n| n <= 0))
            || attr("expires")
                .and_then(|e| {
                    e.split(|c: char| !c.is_ascii_digit())
                        .find(|t| t.len() == 4)?
                        .parse::<u64>()
                        .ok()
                })
                .is_some_and(|y| y < current_year);
        if !wide || expired {
            continue;
        }
        match jar.iter_mut().find(|(k, _)| k == name) {
            Some((_, prev)) if prev == value => {}
            Some((_, prev)) => {
                *prev = value.to_string();
                changed = true;
            }
            None => {
                jar.push((name.to_string(), value.to_string()));
                changed = true;
            }
        }
    }

    changed.then(|| {
        jar.into_iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ")
    })
}

fn find_json_key<'a>(v: &'a Value, target: &str) -> Option<&'a Value> {
    match v {
        Value::Object(map) => {
            if let Some(hit) = map.get(target) {
                return Some(hit);
            }
            for child in map.values() {
                if let Some(hit) = find_json_key(child, target) {
                    return Some(hit);
                }
            }
            None
        }
        Value::Array(items) => {
            for child in items {
                if let Some(hit) = find_json_key(child, target) {
                    return Some(hit);
                }
            }
            None
        }
        _ => None,
    }
}

pub fn is_logged_out_response(v: &Value) -> bool {
    arr(&v["responseContext"]["serviceTrackingParams"])
        .iter()
        .flat_map(|s| arr(&s["params"]))
        .any(|p| p["key"] == "logged_in" && p["value"] == "0")
}

fn best_thumb_any(node: &Value) -> Option<String> {
    for list in [
        &node["thumbnail"]["musicThumbnailRenderer"]["thumbnail"]["thumbnails"],
        &node["thumbnailRenderer"]["musicThumbnailRenderer"]["thumbnail"]["thumbnails"],
        &node["thumbnail"]["thumbnails"],
        &node["thumbnails"],
    ] {
        let hit = arr(list)
            .iter()
            .filter_map(|t| {
                let u = t["url"].as_str()?;
                let w = t["width"].as_u64().unwrap_or(0);
                Some((w, upgrade_thumb_url(u)))
            })
            .filter(|(_, u)| !u.is_empty())
            .max_by_key(|(w, _)| *w)
            .map(|(_, u)| u);
        if hit.is_some() {
            return hit;
        }
    }
    None
}

pub fn parse_account_menu(v: &Value) -> YtmUser {
    let Some(header) = find_json_key(v, "activeAccountHeaderRenderer") else {
        return YtmUser {
            name: "YouTube Music".to_string(),
            avatar_url: None,
        };
    };
    let name = runs_text(&header["accountName"])
        .or_else(|| header["accountName"]["simpleText"].as_str().map(str::to_string))
        .unwrap_or_else(|| "YouTube Music".to_string());
    let avatar_url = arr(&header["accountPhoto"]["thumbnails"])
        .iter()
        .filter_map(|t| {
            let u = t["url"].as_str()?;
            Some((t["width"].as_u64().unwrap_or(0), upgrade_thumb_url(u)))
        })
        .filter(|(_, u)| !u.is_empty())
        .max_by_key(|(w, _)| *w)
        .map(|(_, u)| u);
    YtmUser { name, avatar_url }
}

fn parse_two_row_playlist(r: &Value) -> Option<YtmPlaylistSummary> {
    if r.is_null() {
        return None;
    }
    let browse_id = r["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str()?;
    let id = browse_id.strip_prefix("VL").unwrap_or(browse_id);
    if id.is_empty() || !is_valid_list_id(id) || id == "LM" {
        return None;
    }
    let title = runs_text(&r["title"])?;
    let sub_runs = arr(&r["subtitle"]["runs"]);
    let mut creator = String::new();
    let mut track_count: u32 = 0;
    for run in sub_runs {
        let text = run["text"].as_str().unwrap_or_default().trim();
        if text.is_empty() || text == "•" || text == "|" {
            continue;
        }
        let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
        if (text.contains("song") || text.contains("bài") || text.contains("video"))
            && !digits.is_empty()
        {
            if let Ok(n) = digits.parse::<u32>() {
                track_count = n;
                continue;
            }
        }
        if !matches!(text, "Playlist" | "Danh sách phát" | "Album") && creator.is_empty() {
            creator = text.to_string();
        }
    }
    if creator.is_empty() {
        creator = "YouTube Music".to_string();
    }
    Some(YtmPlaylistSummary {
        id: id.to_string(),
        title,
        creator,
        track_count,
        artwork_url: best_thumb_any(r),
    })
}

pub fn parse_library_playlists(v: &Value) -> Vec<YtmPlaylistSummary> {
    let mut out = Vec::new();
    let sections = {
        let top = arr(
            &v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]
                ["content"]["sectionListRenderer"]["contents"],
        );
        if !top.is_empty() {
            top
        } else {
            arr(&v["continuationContents"]["sectionListContinuation"]["contents"])
        }
    };
    for s in sections {
        for item in arr(&s["gridRenderer"]["items"]) {
            if let Some(p) = parse_two_row_playlist(&item["musicTwoRowItemRenderer"]) {
                if !out.iter().any(|x: &YtmPlaylistSummary| x.id == p.id) {
                    out.push(p);
                }
            }
        }
        for item in arr(&s["musicCarouselShelfRenderer"]["contents"]) {
            if let Some(p) = parse_two_row_playlist(&item["musicTwoRowItemRenderer"]) {
                if !out.iter().any(|x: &YtmPlaylistSummary| x.id == p.id) {
                    out.push(p);
                }
            }
        }
    }
    for item in arr(&v["continuationContents"]["gridContinuation"]["items"]) {
        if let Some(p) = parse_two_row_playlist(&item["musicTwoRowItemRenderer"]) {
            if !out.iter().any(|x: &YtmPlaylistSummary| x.id == p.id) {
                out.push(p);
            }
        }
    }
    out
}

pub fn parse_history_tracks(v: &Value) -> Vec<Track> {
    let sections = arr(
        &v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]
            ["sectionListRenderer"]["contents"],
    );
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for s in sections {
        for item in arr(&s["musicShelfRenderer"]["contents"]) {
            if let Some(track) = parse_responsive_list_item(&item["musicResponsiveListItemRenderer"]) {
                let key = youtube_video_id(&track)
                    .map(str::to_string)
                    .unwrap_or_else(|| track.urn.clone());
                if seen.insert(key) {
                    out.push(track);
                }
            }
        }
    }
    out
}

fn sanitize_ytm_playlist_title(raw: &str) -> Result<String, String> {
    let clean: String = raw
        .trim()
        .chars()
        .filter(|c| !matches!(c, '<' | '>'))
        .take(100)
        .collect::<String>()
        .trim()
        .to_string();
    if clean.is_empty() {
        return Err("Hãy nhập tên playlist hợp lệ".into());
    }
    Ok(clean)
}

fn normalize_ytm_video_ids(video_ids: &[String]) -> Result<Vec<String>, String> {
    let mut seen = std::collections::HashSet::new();
    let mut clean = Vec::new();
    for raw in video_ids {
        let vid = raw.trim();
        if vid.is_empty() {
            continue;
        }
        if !is_valid_video_id(vid) {
            return Err("Mã bài hát YouTube không hợp lệ".into());
        }
        if seen.insert(vid.to_string()) {
            clean.push(vid.to_string());
            if clean.len() >= 200 {
                break;
            }
        }
    }
    Ok(clean)
}

fn normalize_mutable_ytm_playlist_id(playlist_id: &str) -> Result<String, String> {
    let raw_id = playlist_id.trim().strip_prefix("VL").unwrap_or(playlist_id.trim());
    if !is_valid_list_id(raw_id) || raw_id == "LM" {
        return Err("Mã playlist YouTube không hợp lệ".into());
    }
    Ok(raw_id.to_string())
}

fn check_ytm_write_status(v: &Value, err_msg: &str) -> Result<(), String> {
    if v["status"]
        .as_str()
        .is_some_and(|s| !s.contains("SUCCEEDED"))
    {
        return Err(err_msg.to_string());
    }
    Ok(())
}

fn push_playlist_items(
    items: &[Value],
    mark_liked: bool,
    tracks: &mut Vec<Track>,
    next: &mut Option<String>,
) {
    for item in items {
        if let Some(mut t) = parse_responsive_list_item(&item["musicResponsiveListItemRenderer"]) {
            if mark_liked {
                t.liked = true;
            }
            tracks.push(t);
        } else if next.is_none() {
            *next = item["continuationItemRenderer"]["continuationEndpoint"]
                ["continuationCommand"]["token"]
                .as_str()
                .map(str::to_string);
        }
    }
}

pub fn parse_ytm_playlist_items(v: &Value, mark_liked: bool) -> (Vec<Track>, Option<String>) {
    let mut tracks = Vec::new();
    let mut next: Option<String> = None;

    let two = &v["contents"]["twoColumnBrowseResultsRenderer"];
    for s in arr(&two["secondaryContents"]["sectionListRenderer"]["contents"]) {
        for shelf_key in ["musicPlaylistShelfRenderer", "musicShelfRenderer"] {
            let shelf = &s[shelf_key];
            if !shelf.is_null() {
                push_playlist_items(arr(&shelf["contents"]), mark_liked, &mut tracks, &mut next);
                if next.is_none() {
                    next = shelf["continuations"][0]["nextContinuationData"]["continuation"]
                        .as_str()
                        .map(str::to_string);
                }
            }
        }
    }

    if tracks.is_empty() {
        for s in arr(
            &v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]
                ["content"]["sectionListRenderer"]["contents"],
        ) {
            for shelf_key in ["musicPlaylistShelfRenderer", "musicShelfRenderer"] {
                let shelf = &s[shelf_key];
                if !shelf.is_null() {
                    push_playlist_items(arr(&shelf["contents"]), mark_liked, &mut tracks, &mut next);
                    if next.is_none() {
                        next = shelf["continuations"][0]["nextContinuationData"]["continuation"]
                            .as_str()
                            .map(str::to_string);
                    }
                }
            }
        }
    }

    for action in arr(&v["onResponseReceivedActions"]) {
        push_playlist_items(
            arr(&action["appendContinuationItemsAction"]["continuationItems"]),
            mark_liked,
            &mut tracks,
            &mut next,
        );
    }

    for cont_key in ["musicPlaylistShelfContinuation", "musicShelfContinuation"] {
        let cont = &v["continuationContents"][cont_key];
        if !cont.is_null() {
            push_playlist_items(arr(&cont["contents"]), mark_liked, &mut tracks, &mut next);
            if next.is_none() {
                next = cont["continuations"][0]["nextContinuationData"]["continuation"]
                    .as_str()
                    .map(str::to_string);
            }
        }
    }

    (tracks, next)
}

#[derive(Debug, Clone)]
pub struct YtmAudioStream {
    pub url: String,
    pub size: u64,
    pub duration_ms: u64,
    pub quality: StreamQuality,
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn is_valid_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn is_valid_list_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Deterministic 53-bit JS-safe track ID for a YouTube video ID.
pub fn ytm_track_id(video_id: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in video_id.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    YTM_TRACK_ID_FLAG | (hash & YTM_TRACK_ID_MASK)
}

pub fn youtube_video_id(track: &Track) -> Option<&str> {
    track
        .urn
        .strip_prefix(YTM_URN_PREFIX)
        .filter(|id| is_valid_video_id(id))
}

pub fn is_safe_ytm_art_host(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    matches!(
        h.as_str(),
        "lh3.googleusercontent.com"
            | "i.ytimg.com"
            | "yt3.ggpht.com"
            | "yt3.googleusercontent.com"
    )
}

pub fn is_safe_ytm_page_host(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    matches!(
        h.as_str(),
        "music.youtube.com" | "www.youtube.com" | "youtube.com" | "m.youtube.com" | "youtu.be"
    )
}

pub fn extract_youtube_url_target(raw: &str) -> Option<YtmUrlTarget> {
    let parsed = Url::parse(raw.trim()).ok()?;
    if parsed.scheme() != "https" {
        return None;
    }
    let host = parsed.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    if !is_safe_ytm_page_host(&host) {
        return None;
    }
    let query_param = |name: &str| {
        parsed
            .query_pairs()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
    };

    if host == "youtu.be" {
        let seg = parsed.path_segments()?.next()?.trim();
        if is_valid_video_id(seg) {
            return Some(YtmUrlTarget::Video(seg.to_string()));
        }
        return None;
    }

    let segs: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();
    match segs.first().copied() {
        Some("watch") => {
            if let Some(v) = query_param("v").filter(|v| is_valid_video_id(v)) {
                return Some(YtmUrlTarget::Video(v));
            }
            if let Some(list) = query_param("list").filter(|l| is_valid_list_id(l)) {
                return Some(YtmUrlTarget::Playlist(list));
            }
            None
        }
        Some("playlist") => query_param("list")
            .filter(|l| is_valid_list_id(l))
            .map(YtmUrlTarget::Playlist),
        Some("shorts" | "live" | "embed") => segs
            .get(1)
            .copied()
            .filter(|v| is_valid_video_id(v))
            .map(|v| YtmUrlTarget::Video(v.to_string())),
        _ => None,
    }
}

fn upgrade_thumb_url(raw: &str) -> String {
    let Ok(u) = Url::parse(raw) else {
        return raw.to_string();
    };
    if u.scheme() != "https" {
        return String::new();
    }
    let Some(host) = u.host_str() else {
        return String::new();
    };
    if !is_safe_ytm_art_host(host) {
        return String::new();
    }
    if host == "lh3.googleusercontent.com" {
        if let Some(eq_idx) = raw.rfind('=') {
            let suffix = &raw[eq_idx..];
            if suffix.contains("-w") || suffix.contains("-h") || suffix.starts_with("=s") {
                return format!("{}=w544-h544-l90-rj", &raw[..eq_idx]);
            }
        }
    }
    raw.to_string()
}

fn is_original_xtags(xtags: &str) -> bool {
    const PAIR: &[u8] = b"\x05acont\x12\x08original";
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(xtags.trim_end_matches('='))
        .is_ok_and(|b| b.windows(PAIR.len()).any(|w| w == PAIR))
}

fn select_audio_format<'a>(formats: &'a [Value], itag: u64) -> Option<&'a Value> {
    let same = || formats.iter().filter(move |f| f["itag"].as_u64() == Some(itag));
    same()
        .find(|f| f["xtags"].as_str().is_some_and(is_original_xtags))
        .or_else(|| same().find(|f| f["audioTrack"]["audioIsDefault"] == true))
        .or_else(|| same().next())
}

pub fn pick_mp4_audio_stream(resp: &Value) -> Result<YtmAudioStream, String> {
    let formats = resp["streamingData"]["adaptiveFormats"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    for (itag, quality) in [(140u64, StreamQuality::Hq160), (139u64, StreamQuality::Standard)] {
        if let Some(f) = select_audio_format(formats, itag) {
            if let Some(url) = f["url"].as_str().filter(|u| !u.is_empty()) {
                let size = f["contentLength"]
                    .as_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .or_else(|| f["contentLength"].as_u64())
                    .unwrap_or(0);
                if size == 0 {
                    continue;
                }
                let duration_ms = f["approxDurationMs"]
                    .as_str()
                    .and_then(|d| d.parse::<u64>().ok())
                    .or_else(|| f["approxDurationMs"].as_u64())
                    .unwrap_or(0);
                return Ok(YtmAudioStream {
                    url: url.to_string(),
                    size,
                    duration_ms,
                    quality,
                });
            }
        }
    }
    Err("Không tìm thấy luồng âm thanh MP4/AAC từ YouTube Music".into())
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn runs_text(v: &Value) -> Option<String> {
    let s: String = arr(&v["runs"])
        .iter()
        .filter_map(|r| r["text"].as_str())
        .collect();
    let trimmed = s.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn parse_duration_secs(s: &str) -> Option<u64> {
    let trimmed = s.trim();
    if trimmed.is_empty() || !trimmed.contains(':') {
        return None;
    }
    let mut acc: u64 = 0;
    for part in trimmed.split(':') {
        let n = part.trim().parse::<u64>().ok()?;
        acc = acc.checked_mul(60)?.checked_add(n)?;
    }
    Some(acc)
}

fn looks_like_duration(s: &str) -> bool {
    let t = s.trim();
    t.contains(':')
        && t.split(':')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

fn best_thumb_from_node(node: &Value) -> Option<String> {
    arr(&node["thumbnail"]["thumbnails"])
        .iter()
        .filter_map(|t| {
            let u = t["url"].as_str()?;
            let w = t["width"].as_u64().unwrap_or(0);
            Some((w, upgrade_thumb_url(u)))
        })
        .filter(|(_, u)| !u.is_empty())
        .max_by_key(|(w, _)| *w)
        .map(|(_, u)| u)
}

fn build_ytm_track(
    video_id: String,
    title: String,
    artist: String,
    duration_ms: u64,
    artwork_url: Option<String>,
) -> Track {
    let id = ytm_track_id(&video_id);
    Track {
        id,
        urn: format!("{YTM_URN_PREFIX}{video_id}"),
        title,
        artist: if artist.is_empty() {
            "YouTube Music".to_string()
        } else {
            artist
        },
        artist_id: None,
        artist_urn: None,
        artist_avatar_url: None,
        duration_ms,
        artwork_url,
        permalink_url: Some(format!("https://music.youtube.com/watch?v={video_id}")),
        track_authorization: None,
        is_go_plus: false,
        liked: false,
    }
}

pub fn parse_responsive_list_item(r: &Value) -> Option<Track> {
    if r.is_null() {
        return None;
    }
    let cols = arr(&r["flexColumns"]);
    let col_text = |i: usize| {
        cols.get(i)
            .map(|c| &c["musicResponsiveListItemFlexColumnRenderer"]["text"])
    };
    let title_col = col_text(0)?;
    let title = runs_text(title_col)?;
    let video_id = r["playlistItemData"]["videoId"]
        .as_str()
        .or_else(|| {
            arr(&title_col["runs"])
                .iter()
                .find_map(|run| run["navigationEndpoint"]["watchEndpoint"]["videoId"].as_str())
        })
        .or_else(|| {
            r["overlay"]["musicItemThumbnailOverlayRenderer"]["content"]["musicPlayButtonRenderer"]
                ["playNavigationEndpoint"]["watchEndpoint"]["videoId"]
                .as_str()
        })?
        .to_string();
    if !is_valid_video_id(&video_id) {
        return None;
    }

    let mut artists: Vec<String> = Vec::new();
    let mut duration_secs: Option<u64> = None;

    for c_idx in 1..cols.len() {
        let Some(col) = col_text(c_idx) else {
            continue;
        };
        let mut in_artists = c_idx == 1;
        for (i, run) in arr(&col["runs"]).iter().enumerate() {
            let text = run["text"].as_str().unwrap_or_default();
            let trimmed = text.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed == "•" || trimmed == "|" {
                in_artists = false;
                continue;
            }
            if looks_like_duration(trimmed) {
                duration_secs = duration_secs.or_else(|| parse_duration_secs(trimmed));
                in_artists = false;
                continue;
            }
            let page_type = run["navigationEndpoint"]["browseEndpoint"]
                ["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]
                ["pageType"]
                .as_str();
            if i == 0
                && matches!(
                    trimmed,
                    "Song" | "Video" | "Episode" | "Bài hát" | "Thể loại"
                )
                && page_type.is_none()
            {
                continue;
            }
            if page_type == Some("MUSIC_PAGE_TYPE_ALBUM") {
                in_artists = false;
                continue;
            }
            let is_separator = matches!(trimmed, "," | "&" | "、" | "và" | "and" | "feat." | "ft.");
            if is_separator {
                continue;
            }
            if in_artists
                && page_type.is_none_or(|p| {
                    p == "MUSIC_PAGE_TYPE_ARTIST" || p == "MUSIC_PAGE_TYPE_USER_CHANNEL"
                })
                && !trimmed.ends_with("plays")
                && !trimmed.ends_with("lượt phát")
                && !trimmed.ends_with("views")
                && !trimmed.ends_with("lượt xem")
            {
                if !artists.iter().any(|a| a == trimmed) {
                    artists.push(trimmed.to_string());
                }
            }
        }
    }

    if duration_secs.is_none() {
        if let Some(fixed) = r["fixedColumns"][0]["musicResponsiveListItemFixedColumnRenderer"]
            ["text"]["runs"][0]["text"]
            .as_str()
        {
            duration_secs = parse_duration_secs(fixed);
        }
    }

    let thumb = best_thumb_from_node(&r["thumbnail"]["musicThumbnailRenderer"])
        .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));

    Some(build_ytm_track(
        video_id,
        title,
        artists.join(", "),
        duration_secs.unwrap_or(0) * 1000,
        thumb,
    ))
}

fn parse_panel_item(r: &Value) -> Option<Track> {
    if r.is_null() {
        return None;
    }
    let video_id = r["videoId"].as_str()?.to_string();
    if !is_valid_video_id(&video_id) {
        return None;
    }
    let title = runs_text(&r["title"])?;
    let mut artists: Vec<String> = Vec::new();
    for run in arr(&r["longBylineText"]["runs"]) {
        let text = run["text"].as_str().unwrap_or_default().trim();
        if text.is_empty() || matches!(text, "•" | "," | "&" | "、") {
            continue;
        }
        let page_type = run["navigationEndpoint"]["browseEndpoint"]
            ["browseEndpointContextSupportedConfigs"]["browseEndpointContextMusicConfig"]
            ["pageType"]
            .as_str();
        if matches!(
            page_type,
            Some("MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL")
        ) && !artists.iter().any(|a| a == text)
        {
            artists.push(text.to_string());
        }
    }
    if artists.is_empty() {
        if let Some(first) = arr(&r["longBylineText"]["runs"])
            .first()
            .and_then(|run| run["text"].as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            artists.push(first.to_string());
        }
    }
    let duration_secs = runs_text(&r["lengthText"])
        .as_deref()
        .and_then(parse_duration_secs)
        .unwrap_or(0);
    let thumb = best_thumb_from_node(r)
        .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));
    Some(build_ytm_track(
        video_id,
        title,
        artists.join(", "),
        duration_secs * 1000,
        thumb,
    ))
}

fn parse_search_page(v: &Value) -> (Vec<Track>, Option<String>) {
    let mut tracks = Vec::new();
    let mut token: Option<String> = None;

    let sections = arr(
        &v["contents"]["tabbedSearchResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]
            ["sectionListRenderer"]["contents"],
    );
    if !sections.is_empty() {
        for s in sections {
            let shelf = &s["musicShelfRenderer"];
            if shelf.is_null() {
                continue;
            }
            for item in arr(&shelf["contents"]) {
                if let Some(t) = parse_responsive_list_item(&item["musicResponsiveListItemRenderer"])
                {
                    tracks.push(t);
                }
            }
            if token.is_none() {
                token = shelf["continuations"][0]["nextContinuationData"]["continuation"]
                    .as_str()
                    .map(str::to_owned);
            }
        }
        return (tracks, token);
    }

    let shelf = &v["continuationContents"]["musicShelfContinuation"];
    if !shelf.is_null() {
        for item in arr(&shelf["contents"]) {
            if let Some(t) = parse_responsive_list_item(&item["musicResponsiveListItemRenderer"]) {
                tracks.push(t);
            }
        }
        token = shelf["continuations"][0]["nextContinuationData"]["continuation"]
            .as_str()
            .map(str::to_owned);
    }
    (tracks, token)
}

pub struct YtmClient {
    http: Client,
    media_http: Client,
    cache_path: PathBuf,
    web: Mutex<Option<WebClientCache>>,
    session: RwLock<Option<YtmSession>>,
}

impl YtmClient {
    pub fn new(dir: PathBuf) -> Result<Self, String> {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(WEB_UA));
        headers.insert(ACCEPT, HeaderValue::from_static("application/json, */*"));

        let http = Client::builder()
            .default_headers(headers)
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 5 {
                    return attempt.error("Too many redirects");
                }
                if verify_public_https_dns(attempt.url()).is_err() {
                    return attempt.error("Blocked unsafe redirect target");
                }
                attempt.follow()
            }))
            .tcp_nodelay(true)
            .pool_max_idle_per_host(4)
            .connect_timeout(Duration::from_secs(8))
            .read_timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| format!("Không khởi tạo được HTTP client cho YouTube Music: {e}"))?;

        let mut media_headers = HeaderMap::new();
        media_headers.insert(USER_AGENT, HeaderValue::from_static(VISIONOS_UA));
        media_headers.insert(ACCEPT, HeaderValue::from_static("*/*"));

        let media_http = Client::builder()
            .default_headers(media_headers)
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 8 {
                    return attempt.error("Too many media redirects");
                }
                if verify_public_https_dns(attempt.url()).is_err() {
                    return attempt.error("Blocked unsafe media redirect target");
                }
                attempt.follow()
            }))
            .tcp_nodelay(true)
            .pool_max_idle_per_host(6)
            .connect_timeout(Duration::from_secs(8))
            .read_timeout(Duration::from_secs(25))
            .build()
            .map_err(|e| format!("Không khởi tạo được Media HTTP client cho YouTube Music: {e}"))?;

        let cache_path = dir.join("ytm_web.json");
        let cached = std::fs::read(&cache_path)
            .ok()
            .and_then(|b| serde_json::from_slice::<WebClientCache>(&b).ok());

        Ok(Self {
            http,
            media_http,
            cache_path,
            web: Mutex::new(cached),
            session: RwLock::new(None),
        })
    }

    pub async fn set_session(&self, session: Option<YtmSession>) {
        *self.session.write().await = session;
    }

    pub async fn current_session(&self) -> Option<YtmSession> {
        self.session.read().await.clone()
    }

    async fn apply_rotated_set_cookies(&self, set_cookies: &[String]) {
        if set_cookies.is_empty() {
            return;
        }
        let mut slot = self.session.write().await;
        if let Some(ref mut sess) = *slot {
            if let Some(updated) = merge_rotated_cookies(&sess.cookie, set_cookies) {
                sess.cookie = updated;
            }
        }
    }

    async fn web_context(&self, force_fresh: bool) -> WebClientCache {
        let mut slot = self.web.lock().await;
        let now = unix_secs();
        let stale = slot.as_ref().is_none_or(|w| {
            force_fresh
                || now.saturating_sub(w.fetched_at) > WEB_CACHE_TTL_SECS
                || w.visitor_data.is_empty()
        });
        if stale {
            if let Ok(fresh) = self.fetch_web_context().await {
                if let Ok(bytes) = serde_json::to_vec(&fresh) {
                    let _ = crate::atomic_write_file(&self.cache_path, &bytes);
                }
                *slot = Some(fresh.clone());
                return fresh;
            }
        }
        slot.clone().unwrap_or_else(|| WebClientCache {
            version: FALLBACK_WEB_VERSION.to_string(),
            visitor_data: String::new(),
            fetched_at: 0,
        })
    }

    async fn fetch_web_context(&self) -> Result<WebClientCache, String> {
        let resp = self
            .http
            .get(YTM_ORIGIN)
            .header(COOKIE, CONSENT_COOKIE)
            .timeout(Duration::from_secs(12))
            .send()
            .await
            .map_err(|e| format!("Không kết nối được YouTube Music: {e}"))?
            .error_for_status()
            .map_err(|e| format!("YouTube Music trả lỗi: {e}"))?;

        let cookie_visitor = resp
            .headers()
            .get_all("set-cookie")
            .iter()
            .find_map(|c| {
                let v = c.to_str().ok()?.strip_prefix("__Secure-YEC=")?.split(';').next()?;
                (!v.is_empty()).then(|| v.to_string())
            });
        let html = resp
            .text()
            .await
            .map_err(|e| format!("Không đọc được phản hồi YouTube Music: {e}"))?;

        let version = extract_json_str_field(&html, "INNERTUBE_CLIENT_VERSION")
            .unwrap_or_else(|| FALLBACK_WEB_VERSION.to_string());
        let visitor_data = extract_json_str_field(&html, "VISITOR_DATA")
            .or(cookie_visitor)
            .unwrap_or_default();

        Ok(WebClientCache {
            version,
            visitor_data,
            fetched_at: unix_secs(),
        })
    }

    async fn call_web_remix(&self, endpoint: &str, body: Value) -> Result<Value, String> {
        let sess = self.current_session().await;
        self.call_web_remix_with_session(endpoint, body, sess.as_ref(), false)
            .await
    }

    async fn call_web_remix_with_session(
        &self,
        endpoint: &str,
        body: Value,
        session: Option<&YtmSession>,
        require_auth: bool,
    ) -> Result<Value, String> {
        if require_auth && session.is_none() {
            return Err("Hãy kết nối tài khoản YouTube Music trước.".into());
        }
        for attempt in 0..2 {
            let web = self.web_context(attempt > 0).await;
            let visitor = session
                .and_then(|s| s.visitor_data.clone())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| web.visitor_data.clone());
            let mut payload = body.clone();
            payload["context"] = json!({
                "client": {
                    "clientName": "WEB_REMIX",
                    "clientVersion": web.version,
                    "platform": "DESKTOP",
                    "originalUrl": YTM_ORIGIN,
                    "visitorData": visitor,
                    "hl": "vi",
                    "gl": "VN",
                    "timeZone": "Asia/Ho_Chi_Minh",
                    "utcOffsetMinutes": 420,
                },
                "request": { "useSsl": true },
                "user": { "lockedSafetyMode": false },
            });

            let url = format!("{YTM_ORIGIN}/youtubei/v1/{endpoint}?prettyPrint=false");
            let mut req = self
                .http
                .post(&url)
                .header(ORIGIN, YTM_ORIGIN)
                .header(REFERER, YTM_ORIGIN)
                .header("X-Origin", YTM_ORIGIN)
                .header("X-YouTube-Client-Name", "67")
                .header("X-YouTube-Client-Version", &web.version)
                .timeout(Duration::from_secs(12));
            if let Some(sess) = session {
                let auth_hdr = build_sapisidhash_header(&sess.cookie, YTM_ORIGIN, unix_secs())?;
                req = req
                    .header(COOKIE, &sess.cookie)
                    .header(AUTHORIZATION, auth_hdr)
                    .header("X-Goog-AuthUser", sess.session_index.to_string());
                if let Some(page_id) = sess.page_id.as_deref().filter(|s| !s.is_empty()) {
                    req = req.header("X-Goog-PageId", page_id);
                }
            } else {
                req = req.header(COOKIE, CONSENT_COOKIE);
            }
            if !visitor.is_empty() {
                req = req.header("X-Goog-Visitor-Id", &visitor);
            }
            let resp = req
                .json(&payload)
                .send()
                .await
                .map_err(|e| format!("Lỗi kết nối YouTube Music: {e}"))?;
            let set_cookies: Vec<String> = resp
                .headers()
                .get_all("set-cookie")
                .iter()
                .filter_map(|c| c.to_str().ok().map(str::to_string))
                .collect();
            if session.is_some() {
                self.apply_rotated_set_cookies(&set_cookies).await;
            }
            let status = resp.status();
            if status.is_success() {
                let v = resp
                    .json::<Value>()
                    .await
                    .map_err(|e| format!("Lỗi đọc dữ liệu YouTube Music: {e}"))?;
                if require_auth && is_logged_out_response(&v) {
                    return Err("Phiên YouTube Music đã hết hạn. Hãy kết nối lại.".into());
                }
                return Ok(v);
            }
            if attempt == 0
                && (status == StatusCode::FORBIDDEN
                    || status.is_server_error()
                    || status == StatusCode::BAD_REQUEST)
            {
                tokio::time::sleep(Duration::from_millis(350)).await;
                continue;
            }
            return Err(format!("YouTube Music trả mã lỗi HTTP {}", status.as_u16()));
        }
        Err("Không thể tải dữ liệu từ YouTube Music".into())
    }

    pub async fn verify_cookie_and_fetch_session(&self, raw_cookie: &str) -> Result<YtmSession, String> {
        let mut cookie = parse_ytm_cookie_input(raw_cookie)?;
        let mut page_id = None;
        let mut session_index = 0u32;
        let mut visitor_data = None;

        // Best-effort read of YouTube page globals (brand page_id / session_index / visitorData).
        // Authoritative verification happens immediately below via signed-in `account/account_menu`.
        if let Ok(resp) = self
            .http
            .get("https://www.youtube.com/results?search_query=")
            .header(COOKIE, &cookie)
            .timeout(Duration::from_secs(12))
            .send()
            .await
        {
            let set_cookies: Vec<String> = resp
                .headers()
                .get_all("set-cookie")
                .iter()
                .filter_map(|c| c.to_str().ok().map(str::to_string))
                .collect();
            if let Some(updated) = merge_rotated_cookies(&cookie, &set_cookies) {
                cookie = updated;
            }
            if resp.status().is_success() {
                if let Ok(html) = resp.text().await {
                    page_id = extract_json_str_field(&html, "datasyncId").and_then(|d| {
                        let (page, user) = d.split_once("||")?;
                        (!user.is_empty() && !page.is_empty()).then(|| page.to_string())
                    });
                    session_index = extract_json_str_field(&html, "SESSION_INDEX")
                        .and_then(|s| s.parse::<u32>().ok())
                        .unwrap_or(0);
                    visitor_data = extract_json_str_field(&html, "VISITOR_DATA");
                }
            }
        }

        let mut sess = YtmSession {
            cookie,
            session_index,
            page_id,
            visitor_data,
            user: YtmUser {
                name: "YouTube Music".to_string(),
                avatar_url: None,
            },
        };
        let menu = self
            .call_web_remix_with_session("account/account_menu", json!({}), Some(&sess), true)
            .await
            .map_err(|e| format!("Cookie YouTube không hợp lệ hoặc phiên đã hết hạn ({e})"))?;
        if find_json_key(&menu, "activeAccountHeaderRenderer").is_none() {
            return Err("Cookie YouTube không chứa phiên đã đăng nhập hoặc đã hết hạn — hãy đăng nhập lại.".into());
        }
        sess.user = parse_account_menu(&menu);
        Ok(sess)
    }

    pub async fn fetch_liked_tracks(
        &self,
        continuation: Option<&str>,
    ) -> Result<(Vec<Track>, Option<String>), String> {
        let sess = self
            .current_session()
            .await
            .ok_or_else(|| "Đăng nhập YouTube Music để xem bài đã thích".to_string())?;
        let body = match continuation {
            Some(tok) if !tok.is_empty() => json!({ "continuation": tok }),
            _ => json!({ "browseId": "VLLM" }),
        };
        let v = self
            .call_web_remix_with_session("browse", body, Some(&sess), true)
            .await?;
        Ok(parse_ytm_playlist_items(&v, true))
    }

    pub async fn fetch_library_playlists(&self) -> Result<Vec<YtmPlaylistSummary>, String> {
        let sess = self
            .current_session()
            .await
            .ok_or_else(|| "Đăng nhập YouTube Music để xem playlist".to_string())?;
        let v = self
            .call_web_remix_with_session(
                "browse",
                json!({ "browseId": "FEmusic_liked_playlists" }),
                Some(&sess),
                true,
            )
            .await?;
        let mut list = parse_library_playlists(&v);
        if list.is_empty() {
            if let Ok(cont_v) = self
                .call_web_remix_with_session(
                    "browse",
                    json!({
                        "continuation": "4qmFsgIrEhdGRW11c2ljX2xpa2VkX3BsYXlsaXN0cxoQZ2dNR0tnUUlBQkFCb0FZQg%3D%3D"
                    }),
                    Some(&sess),
                    true,
                )
                .await
            {
                list = parse_library_playlists(&cont_v);
            }
        }
        Ok(list)
    }

    pub async fn fetch_playlist_tracks(&self, playlist_id: &str) -> Result<Vec<Track>, String> {
        let clean = playlist_id.trim();
        let raw_id = clean.strip_prefix("VL").unwrap_or(clean);
        if !is_valid_list_id(raw_id) {
            return Err("Mã playlist YouTube không hợp lệ".into());
        }
        let browse_id = format!("VL{raw_id}");
        let sess = self.current_session().await;
        let v = self
            .call_web_remix_with_session(
                "browse",
                json!({ "browseId": browse_id }),
                sess.as_ref(),
                false,
            )
            .await?;
        let (mut tracks, mut next) = parse_ytm_playlist_items(&v, raw_id == "LM");
        for _ in 0..3 {
            if tracks.len() >= 150 {
                break;
            }
            let Some(tok) = next.take() else {
                break;
            };
            let Ok(more_v) = self
                .call_web_remix_with_session(
                    "browse",
                    json!({ "continuation": tok }),
                    sess.as_ref(),
                    false,
                )
                .await
            else {
                break;
            };
            let (more, next_tok) = parse_ytm_playlist_items(&more_v, raw_id == "LM");
            if more.is_empty() {
                break;
            }
            tracks.extend(more);
            next = next_tok;
        }
        tracks.truncate(150);
        Ok(tracks)
    }

    pub async fn set_track_liked(&self, video_id: &str, liked: bool) -> Result<(), String> {
        let vid = video_id.trim();
        if !is_valid_video_id(vid) {
            return Err("Mã video YouTube không hợp lệ".into());
        }
        let sess = self
            .current_session()
            .await
            .ok_or_else(|| "Cần đăng nhập YouTube Music".to_string())?;
        let endpoint = if liked { "like/like" } else { "like/removelike" };
        self.call_web_remix_with_session(
            endpoint,
            json!({ "target": { "videoId": vid } }),
            Some(&sess),
            true,
        )
        .await?;
        Ok(())
    }

    pub async fn fetch_history_tracks(&self) -> Result<Vec<Track>, String> {
        let sess = self
            .current_session()
            .await
            .ok_or_else(|| "Đăng nhập YouTube Music để xem lịch sử nghe".to_string())?;
        let v = self
            .call_web_remix_with_session(
                "browse",
                json!({ "browseId": "FEmusic_history", "params": "oggECgIIAQ%3D%3D" }),
                Some(&sess),
                true,
            )
            .await?;
        Ok(parse_history_tracks(&v))
    }

    pub async fn create_playlist(
        &self,
        title: &str,
        video_ids: &[String],
    ) -> Result<String, String> {
        let sess = self
            .current_session()
            .await
            .ok_or_else(|| "Đăng nhập YouTube Music để tạo playlist".to_string())?;
        let clean_title = sanitize_ytm_playlist_title(title)?;
        let clean_ids = normalize_ytm_video_ids(video_ids)?;
        let mut body = json!({
            "title": clean_title,
            "description": "",
            "privacyStatus": "PRIVATE"
        });
        if !clean_ids.is_empty() {
            body["videoIds"] = json!(clean_ids);
        }
        let v = self
            .call_web_remix_with_session("playlist/create", body, Some(&sess), true)
            .await?;
        check_ytm_write_status(&v, "YouTube Music không chấp nhận tạo playlist này")?;
        v["playlistId"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| "YouTube Music không trả về mã playlist mới".to_string())
    }

    pub async fn add_videos_to_playlist(
        &self,
        playlist_id: &str,
        video_ids: &[String],
    ) -> Result<(), String> {
        let sess = self
            .current_session()
            .await
            .ok_or_else(|| "Đăng nhập YouTube Music để thêm vào playlist".to_string())?;
        let raw_id = normalize_mutable_ytm_playlist_id(playlist_id)?;
        let clean_ids = normalize_ytm_video_ids(video_ids)?;
        if clean_ids.is_empty() {
            return Err("Chưa có bài hát YouTube nào để thêm vào playlist".into());
        }
        for chunk in clean_ids.chunks(100) {
            let actions: Vec<Value> = chunk
                .iter()
                .map(|vid| {
                    json!({
                        "action": "ACTION_ADD_VIDEO",
                        "addedVideoId": vid,
                        "dedupeOption": "DEDUPE_OPTION_DROP_DUPLICATE"
                    })
                })
                .collect();
            let v = self
                .call_web_remix_with_session(
                    "browse/edit_playlist",
                    json!({ "playlistId": raw_id, "actions": actions }),
                    Some(&sess),
                    true,
                )
                .await?;
            check_ytm_write_status(&v, "Không thể thêm bài vào playlist YouTube Music")?;
        }
        Ok(())
    }

    pub async fn remove_video_from_playlist(
        &self,
        playlist_id: &str,
        video_id: &str,
    ) -> Result<(), String> {
        let sess = self
            .current_session()
            .await
            .ok_or_else(|| "Đăng nhập YouTube Music để sửa playlist".to_string())?;
        let raw_id = normalize_mutable_ytm_playlist_id(playlist_id)?;
        let vid = video_id.trim();
        if !is_valid_video_id(vid) {
            return Err("Mã bài hát YouTube không hợp lệ".into());
        }
        let v = self
            .call_web_remix_with_session(
                "browse/edit_playlist",
                json!({
                    "playlistId": raw_id,
                    "actions": [{ "action": "ACTION_REMOVE_VIDEO_BY_VIDEO_ID", "removedVideoId": vid }]
                }),
                Some(&sess),
                true,
            )
            .await?;
        check_ytm_write_status(&v, "Không thể xóa bài khỏi playlist YouTube Music")?;
        Ok(())
    }

    pub async fn search_songs(
        &self,
        query: &str,
        continuation: Option<&str>,
    ) -> Result<(Vec<Track>, Option<String>), String> {
        let body = match continuation {
            Some(tok) if !tok.is_empty() => json!({ "continuation": tok }),
            _ => json!({ "query": query, "params": FILTER_SONGS }),
        };
        let v = self.call_web_remix("search", body).await?;
        let (tracks, next) = parse_search_page(&v);
        if tracks.is_empty() && continuation.is_none() {
            return self.search_videos(query, None).await;
        }
        Ok((tracks, next))
    }

    pub async fn search_videos(
        &self,
        query: &str,
        continuation: Option<&str>,
    ) -> Result<(Vec<Track>, Option<String>), String> {
        let body = match continuation {
            Some(tok) if !tok.is_empty() => json!({ "continuation": tok }),
            _ => json!({ "query": query, "params": FILTER_VIDEOS }),
        };
        let v = self.call_web_remix("search", body).await?;
        Ok(parse_search_page(&v))
    }

    pub async fn discover(&self, mood: &str) -> Result<Vec<Track>, String> {
        if mood == "trending_vn" {
            if let Ok(top) = self.trending().await {
                if !top.is_empty() {
                    return Ok(top);
                }
            }
        }
        let q = match mood {
            "trending_vn" => "nhac tre viet nam thinh hanh",
            "vpop" => "vpop hit viet nam",
            "lofi chill" => "lofi chill vietnamese",
            "vietnam indie" => "indie viet hay nhat",
            "usuk" => "top pop hits english",
            "kpop" => "kpop hit songs",
            "anime" => "anime opening ost",
            "piano ambient" => "piano relax ambient",
            other if !other.trim().is_empty() => other,
            _ => "nhac tre viet nam",
        };
        let (tracks, _) = self.search_songs(q, None).await?;
        Ok(tracks)
    }

    pub async fn trending(&self) -> Result<Vec<Track>, String> {
        let body = json!({
            "browseId": "FEmusic_charts",
            "params": "sgYPRkVtdXNpY19leHBsb3Jl",
            "formData": { "selectedValues": ["VN"] },
        });
        if let Ok(v) = self.call_web_remix("browse", body).await {
            let mut out = Vec::new();
            let sections = arr(
                &v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]
                    ["content"]["sectionListRenderer"]["contents"],
            );
            for s in sections {
                for item in arr(&s["musicCarouselShelfRenderer"]["contents"]) {
                    if let Some(t) =
                        parse_responsive_list_item(&item["musicResponsiveListItemRenderer"])
                    {
                        out.push(t);
                        if out.len() >= 24 {
                            return Ok(out);
                        }
                    }
                }
            }
            if !out.is_empty() {
                return Ok(out);
            }
        }
        let (fallback, _) = self.search_songs("top nhac viet nam", None).await?;
        Ok(fallback)
    }

    pub async fn related(&self, video_id: &str) -> Result<Vec<Track>, String> {
        if !is_valid_video_id(video_id) {
            return Err("Mã video YouTube không hợp lệ".into());
        }
        let body = json!({
            "playlistId": format!("RDAMVM{video_id}"),
            "params": "wAEB8gECeAE%3D",
            "enablePersistentPlaylistPanel": true,
            "isAudioOnly": true,
            "tunerSettingValue": "AUTOMIX_SETTING_NORMAL",
        });
        let v = self.call_web_remix("next", body).await?;
        let panel = &v["contents"]["singleColumnMusicWatchNextResultsRenderer"]["tabbedRenderer"]
            ["watchNextTabbedResultsRenderer"]["tabs"][0]["tabRenderer"]["content"]
            ["musicQueueRenderer"]["content"]["playlistPanelRenderer"];
        let mut out = Vec::new();
        for item in arr(&panel["contents"]) {
            let wrapped =
                &item["playlistPanelVideoWrapperRenderer"]["primaryRenderer"]["playlistPanelVideoRenderer"];
            let node = if wrapped.is_null() {
                &item["playlistPanelVideoRenderer"]
            } else {
                wrapped
            };
            if let Some(t) = parse_panel_item(node) {
                if youtube_video_id(&t) != Some(video_id) {
                    out.push(t);
                }
            }
        }
        Ok(out)
    }

    pub async fn resolve_url(&self, raw_url: &str) -> Result<Vec<Track>, String> {
        let target = extract_youtube_url_target(raw_url)
            .ok_or_else(|| "Link YouTube / YouTube Music không hợp lệ".to_string())?;
        match target {
            YtmUrlTarget::Video(video_id) => {
                let body = json!({
                    "videoId": video_id,
                    "isAudioOnly": true,
                    "enablePersistentPlaylistPanel": true,
                });
                let v = self.call_web_remix("next", body).await?;
                let panel = &v["contents"]["singleColumnMusicWatchNextResultsRenderer"]
                    ["tabbedRenderer"]["watchNextTabbedResultsRenderer"]["tabs"][0]
                    ["tabRenderer"]["content"]["musicQueueRenderer"]["content"]
                    ["playlistPanelRenderer"];
                for item in arr(&panel["contents"]) {
                    let wrapped = &item["playlistPanelVideoWrapperRenderer"]["primaryRenderer"]
                        ["playlistPanelVideoRenderer"];
                    let node = if wrapped.is_null() {
                        &item["playlistPanelVideoRenderer"]
                    } else {
                        wrapped
                    };
                    if let Some(t) = parse_panel_item(node) {
                        if youtube_video_id(&t) == Some(video_id.as_str()) {
                            return Ok(vec![t]);
                        }
                    }
                }
                let player = self.call_player_visionos(&video_id).await?;
                let details = &player["videoDetails"];
                let title = details["title"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Bài hát YouTube")
                    .to_string();
                let artist = details["author"].as_str().unwrap_or_default().to_string();
                let dur_secs = details["lengthSeconds"]
                    .as_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                let thumb = best_thumb_from_node(details)
                    .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")));
                Ok(vec![build_ytm_track(
                    video_id,
                    title,
                    artist,
                    dur_secs * 1000,
                    thumb,
                )])
            }
            YtmUrlTarget::Playlist(list_id) => {
                let browse_id = if list_id.starts_with("VL") {
                    list_id
                } else {
                    format!("VL{list_id}")
                };
                let v = self
                    .call_web_remix("browse", json!({ "browseId": browse_id }))
                    .await?;
                let two = &v["contents"]["twoColumnBrowseResultsRenderer"];
                let shelf = &two["secondaryContents"]["sectionListRenderer"]["contents"][0];
                let items_node = if !shelf["musicPlaylistShelfRenderer"].is_null() {
                    &shelf["musicPlaylistShelfRenderer"]["contents"]
                } else if !shelf["musicShelfRenderer"].is_null() {
                    &shelf["musicShelfRenderer"]["contents"]
                } else {
                    &v["contents"]["singleColumnBrowseResultsRenderer"]["tabs"][0]["tabRenderer"]
                        ["content"]["sectionListRenderer"]["contents"][0]
                        ["musicPlaylistShelfRenderer"]["contents"]
                };
                let mut tracks = Vec::new();
                for item in arr(items_node) {
                    if let Some(t) =
                        parse_responsive_list_item(&item["musicResponsiveListItemRenderer"])
                    {
                        tracks.push(t);
                        if tracks.len() >= 100 {
                            break;
                        }
                    }
                }
                if tracks.is_empty() {
                    return Err("Không đọc được bài hát nào trong playlist YouTube này".into());
                }
                Ok(tracks)
            }
        }
    }

    pub async fn fetch_lyrics_plain(&self, video_id: &str) -> Result<Option<String>, String> {
        if !is_valid_video_id(video_id) {
            return Ok(None);
        }
        let watch = self
            .call_web_remix("next", json!({ "videoId": video_id }))
            .await?;
        let tabs = arr(
            &watch["contents"]["singleColumnMusicWatchNextResultsRenderer"]["tabbedRenderer"]
                ["watchNextTabbedResultsRenderer"]["tabs"],
        );
        let Some(browse_id) = tabs
            .iter()
            .filter_map(|t| t["tabRenderer"]["endpoint"]["browseEndpoint"]["browseId"].as_str())
            .find(|id| id.starts_with("MPLY"))
        else {
            return Ok(None);
        };
        let page = self
            .call_web_remix("browse", json!({ "browseId": browse_id }))
            .await?;
        let text: String = arr(&page["contents"]["sectionListRenderer"]["contents"])
            .iter()
            .flat_map(|s| arr(&s["musicDescriptionShelfRenderer"]["description"]["runs"]))
            .filter_map(|r| r["text"].as_str())
            .collect();
        let trimmed = text.trim();
        Ok((!trimmed.is_empty()).then(|| trimmed.to_string()))
    }

    async fn call_player_visionos(&self, video_id: &str) -> Result<Value, String> {
        let web = self.web_context(false).await;
        let body = json!({
            "context": {
                "client": {
                    "clientName": "VISIONOS",
                    "clientVersion": "1.02",
                    "deviceMake": "Apple",
                    "deviceModel": "RealityDevice17,1",
                    "userAgent": VISIONOS_UA,
                    "osName": "visionOS",
                    "osVersion": "26.5.23O471",
                    "hl": "en",
                    "gl": "US",
                    "visitorData": web.visitor_data,
                }
            },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });
        let mut req = self
            .media_http
            .post(format!("{YT_ORIGIN}/youtubei/v1/player?prettyPrint=false"))
            .header(USER_AGENT, VISIONOS_UA)
            .header(ORIGIN, YT_ORIGIN)
            .header("X-YouTube-Client-Name", "101")
            .header("X-YouTube-Client-Version", "1.02")
            .timeout(Duration::from_secs(10));
        if !web.visitor_data.is_empty() {
            req = req.header("X-Goog-Visitor-Id", &web.visitor_data);
        }
        let resp: Value = req
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Không gọi được YouTube player: {e}"))?
            .error_for_status()
            .map_err(|e| format!("YouTube player lỗi HTTP: {e}"))?
            .json()
            .await
            .map_err(|e| format!("Lỗi JSON từ YouTube player: {e}"))?;

        if resp["playabilityStatus"]["status"].as_str() == Some("OK") {
            return Ok(resp);
        }

        // Secondary fallback via ANDROID_VR client when VISIONOS refuses (e.g. Made for Kids).
        let vr_body = json!({
            "context": {
                "client": {
                    "clientName": "ANDROID_VR",
                    "clientVersion": ANDROID_VR_VERSION,
                    "deviceMake": "Pico",
                    "deviceModel": "A8110",
                    "osName": "Android",
                    "osVersion": "10",
                    "androidSdkVersion": 29,
                    "hl": "en",
                    "gl": "US",
                }
            },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });
        let vr_resp: Value = self
            .media_http
            .post(format!("{YT_ORIGIN}/youtubei/v1/player?prettyPrint=false"))
            .header(USER_AGENT, ANDROID_VR_UA)
            .header(ORIGIN, YT_ORIGIN)
            .header("X-YouTube-Client-Name", "28")
            .header("X-YouTube-Client-Version", ANDROID_VR_VERSION)
            .timeout(Duration::from_secs(10))
            .json(&vr_body)
            .send()
            .await
            .map_err(|e| format!("Không gọi được YouTube VR player: {e}"))?
            .error_for_status()
            .map_err(|e| format!("YouTube VR player lỗi HTTP: {e}"))?
            .json()
            .await
            .map_err(|e| format!("Lỗi JSON từ YouTube VR player: {e}"))?;

        if vr_resp["playabilityStatus"]["status"].as_str() == Some("OK") {
            return Ok(vr_resp);
        }

        let reason = resp["playabilityStatus"]["reason"]
            .as_str()
            .or_else(|| vr_resp["playabilityStatus"]["reason"].as_str())
            .unwrap_or("Video không khả dụng để phát trực tiếp");
        Err(format!("Không phát được bài YouTube này: {reason}"))
    }

    pub async fn resolve_audio_stream(&self, video_id: &str) -> Result<YtmAudioStream, String> {
        if !is_valid_video_id(video_id) {
            return Err("Mã video YouTube không hợp lệ".into());
        }
        let resp = self.call_player_visionos(video_id).await?;
        let stream = pick_mp4_audio_stream(&resp)?;
        let parsed = Url::parse(&stream.url).map_err(|_| "URL phát nhạc không hợp lệ".to_string())?;
        verify_public_https_dns(&parsed).map_err(|e| format!("URL luồng YouTube không an toàn: {e}"))?;
        Ok(stream)
    }

    pub async fn stream_to_sink(
        &self,
        video_id: &str,
        sink: &dyn StreamSink,
    ) -> Result<OffsetStreamOutcome, String> {
        let mut stream = self.resolve_audio_stream(video_id).await?;
        sink.on_stream_origin(0.0, true);
        sink.on_start(stream.size);
        if stream.duration_ms > 0 {
            sink.on_resolved_duration(stream.duration_ms as f64 / 1000.0);
        }

        let mut offset: u64 = 0;
        let mut refreshes = 0usize;
        let mut chunk_idx = 0usize;

        while offset < stream.size {
            let chunk_size = if chunk_idx == 0 {
                FIRST_CHUNK_BYTES
            } else {
                STREAM_CHUNK_BYTES
            };
            let end = (offset + chunk_size - 1).min(stream.size - 1);
            let sep = if stream.url.contains('?') { '&' } else { '?' };
            let ranged_url = format!("{}{}range={offset}-{end}", stream.url, sep);

            let resp = self
                .media_http
                .get(&ranged_url)
                .timeout(Duration::from_secs(20))
                .send()
                .await;

            let resp = match resp {
                Ok(r) => r,
                Err(e) => {
                    if refreshes < MAX_STREAM_REFRESHES {
                        refreshes += 1;
                        stream = self.resolve_audio_stream(video_id).await?;
                        continue;
                    }
                    return Err(format!("Mất kết nối khi tải âm thanh YouTube: {e}"));
                }
            };

            let status = resp.status();
            if (status == StatusCode::FORBIDDEN || status == StatusCode::GONE)
                && refreshes < MAX_STREAM_REFRESHES
            {
                refreshes += 1;
                stream = self.resolve_audio_stream(video_id).await?;
                continue;
            }
            if !status.is_success() {
                return Err(format!(
                    "Máy chủ âm thanh YouTube trả lỗi HTTP {}",
                    status.as_u16()
                ));
            }

            let bytes = resp
                .bytes()
                .await
                .map_err(|e| format!("Lỗi đọc dữ liệu âm thanh YouTube: {e}"))?;
            if bytes.is_empty() {
                break;
            }
            sink.on_chunk(&bytes)?;
            offset += bytes.len() as u64;
            chunk_idx += 1;
        }

        if offset == 0 {
            return Err("Không nhận được dữ liệu âm thanh từ YouTube".into());
        }

        Ok(OffsetStreamOutcome {
            quality: stream.quality,
            is_complete_from_zero: offset >= stream.size,
            resolved_duration_secs: (stream.duration_ms > 0)
                .then_some(stream.duration_ms as f64 / 1000.0),
        })
    }
}

fn extract_json_str_field(html: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let pos = html.find(&needle)?;
    let rest = &html[pos + needle.len()..];
    let end = rest.find('"')?;
    let val = &rest[..end];
    (!val.is_empty() && val.len() < 512).then(|| val.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ytm_track_id_is_js_safe_and_deterministic() {
        let a = ytm_track_id("dQw4w9WgXcQ");
        let b = ytm_track_id("dQw4w9WgXcQ");
        let c = ytm_track_id("Xk_vH2uOb2c");
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a >= YTM_TRACK_ID_FLAG);
        assert!(a < 9_007_199_254_740_991);
    }

    #[test]
    fn extract_youtube_url_target_handles_watch_short_music_and_playlist_and_rejects_bad_schemes() {
        assert_eq!(
            extract_youtube_url_target("https://music.youtube.com/watch?v=dQw4w9WgXcQ&si=123"),
            Some(YtmUrlTarget::Video("dQw4w9WgXcQ".into()))
        );
        assert_eq!(
            extract_youtube_url_target("https://youtu.be/dQw4w9WgXcQ?t=12"),
            Some(YtmUrlTarget::Video("dQw4w9WgXcQ".into()))
        );
        assert_eq!(
            extract_youtube_url_target("https://music.youtube.com/playlist?list=PL1234567890"),
            Some(YtmUrlTarget::Playlist("PL1234567890".into()))
        );
        assert_eq!(
            extract_youtube_url_target("http://youtube.com/watch?v=dQw4w9WgXcQ"),
            None
        );
        assert_eq!(
            extract_youtube_url_target("https://evil.example.com/watch?v=dQw4w9WgXcQ"),
            None
        );
    }

    #[test]
    fn pick_audio_prefers_original_xtags_itag_140_over_dub() {
        let dub_xtags = "Cg8KBWFjb250EgZkdWJiZWQKCgoEbGFuZxICYXI";
        let orig_xtags = "ChEKBWFjb250EghvcmlnaW5hbAoNCgRsYW5nEgVlbi1VUw";
        let resp = json!({
            "streamingData": {
                "adaptiveFormats": [
                    {
                        "itag": 140,
                        "url": "https://rr1.googlevideo.com/dub",
                        "contentLength": "1000000",
                        "approxDurationMs": "180000",
                        "xtags": dub_xtags,
                        "audioTrack": { "id": "ar.3", "audioIsDefault": true }
                    },
                    {
                        "itag": 140,
                        "url": "https://rr1.googlevideo.com/orig",
                        "contentLength": "2000000",
                        "approxDurationMs": "180000",
                        "xtags": orig_xtags,
                        "audioTrack": { "id": "en.4", "audioIsDefault": false }
                    }
                ]
            }
        });
        let picked = pick_mp4_audio_stream(&resp).unwrap();
        assert_eq!(picked.url, "https://rr1.googlevideo.com/orig");
        assert_eq!(picked.size, 2_000_000);
        assert_eq!(picked.quality, StreamQuality::Hq160);
    }

    #[test]
    fn parse_ytm_search_items_extracts_title_artist_duration_and_thumb() {
        let item = json!({
            "playlistItemData": { "videoId": "dQw4w9WgXcQ" },
            "thumbnail": {
                "musicThumbnailRenderer": {
                    "thumbnail": {
                        "thumbnails": [
                            { "url": "https://lh3.googleusercontent.com/abc=w120-h120-l90-rj", "width": 120 }
                        ]
                    }
                }
            },
            "flexColumns": [
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": { "runs": [{ "text": "Never Gonna Give You Up" }] }
                    }
                },
                {
                    "musicResponsiveListItemFlexColumnRenderer": {
                        "text": {
                            "runs": [
                                {
                                    "text": "Rick Astley",
                                    "navigationEndpoint": {
                                        "browseEndpoint": {
                                            "browseEndpointContextSupportedConfigs": {
                                                "browseEndpointContextMusicConfig": { "pageType": "MUSIC_PAGE_TYPE_ARTIST" }
                                            }
                                        }
                                    }
                                },
                                { "text": " • " },
                                { "text": "3:33" }
                            ]
                        }
                    }
                }
            ]
        });
        let track = parse_responsive_list_item(&item).unwrap();
        assert_eq!(track.title, "Never Gonna Give You Up");
        assert_eq!(track.artist, "Rick Astley");
        assert_eq!(track.duration_ms, 213_000);
        assert_eq!(track.urn, "youtube:video:dQw4w9WgXcQ");
        assert_eq!(
            track.artwork_url.as_deref(),
            Some("https://lh3.googleusercontent.com/abc=w544-h544-l90-rj")
        );
    }

    #[test]
    fn parse_ytm_cookie_and_sapisidhash_signatures_work() {
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        let parsed = parse_ytm_cookie_input(
            "curl 'https://music.youtube.com/' -H 'cookie: PREF=1; SAPISID=test_sid_123; SID=xyz'",
        )
        .unwrap();
        assert_eq!(parsed, "PREF=1; SAPISID=test_sid_123; SID=xyz");
        assert!(parse_ytm_cookie_input("PREF=1; SID=xyz").is_err());

        let hdr = build_sapisidhash_header(&parsed, "https://music.youtube.com", 1700000000).unwrap();
        assert!(hdr.starts_with("SAPISIDHASH 1700000000_"));
        assert_eq!(hdr.len(), "SAPISIDHASH 1700000000_".len() + 40);
    }

    #[test]
    fn parse_ytm_account_menu_and_library_playlists() {
        let menu = json!({
            "actions": [{
                "openPopupAction": {
                    "popup": {
                        "multiPageMenuRenderer": {
                            "header": {
                                "activeAccountHeaderRenderer": {
                                    "accountName": { "runs": [{ "text": "Duy Music" }] },
                                    "accountPhoto": {
                                        "thumbnails": [{ "url": "https://lh3.googleusercontent.com/avatar=s88", "width": 88 }]
                                    }
                                }
                            }
                        }
                    }
                }
            }]
        });
        let user = parse_account_menu(&menu);
        assert_eq!(user.name, "Duy Music");
        assert_eq!(
            user.avatar_url.as_deref(),
            Some("https://lh3.googleusercontent.com/avatar=w544-h544-l90-rj")
        );

        let playlists_resp = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "gridRenderer": {
                                            "items": [
                                                {
                                                    "musicTwoRowItemRenderer": {
                                                        "title": { "runs": [{ "text": "Liked Music" }] },
                                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "VLLM" } }
                                                    }
                                                },
                                                {
                                                    "musicTwoRowItemRenderer": {
                                                        "title": { "runs": [{ "text": "Chill Đêm" }] },
                                                        "subtitle": { "runs": [{ "text": "Duy" }, { "text": " • " }, { "text": "25 songs" }] },
                                                        "thumbnailRenderer": {
                                                            "musicThumbnailRenderer": {
                                                                "thumbnail": { "thumbnails": [{ "url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg", "width": 480 }] }
                                                            }
                                                        },
                                                        "navigationEndpoint": { "browseEndpoint": { "browseId": "VLPLabc12345" } }
                                                    }
                                                }
                                            ]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let pls = parse_library_playlists(&playlists_resp);
        assert_eq!(pls.len(), 1);
        assert_eq!(pls[0].id, "PLabc12345");
        assert_eq!(pls[0].title, "Chill Đêm");
        assert_eq!(pls[0].creator, "Duy");
        assert_eq!(pls[0].track_count, 25);
    }

    #[test]
    fn parse_ytm_history_deduplicates_newest_first_and_validates_playlist_inputs() {
        let row = |vid: &str, title: &str| {
            json!({
                "musicResponsiveListItemRenderer": {
                    "playlistItemData": { "videoId": vid },
                    "flexColumns": [
                        {
                            "musicResponsiveListItemFlexColumnRenderer": {
                                "text": { "runs": [{ "text": title, "navigationEndpoint": { "watchEndpoint": { "videoId": vid } } }] }
                            }
                        },
                        {
                            "musicResponsiveListItemFlexColumnRenderer": {
                                "text": { "runs": [{ "text": "Artist" }, { "text": " • " }, { "text": "3:10" }] }
                            }
                        }
                    ]
                }
            })
        };
        let hist = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [
                                        { "musicShelfRenderer": { "contents": [row("dQw4w9WgXcQ", "First Play"), row("9bZkp7q19f0", "Second Play")] } },
                                        { "musicShelfRenderer": { "contents": [row("dQw4w9WgXcQ", "Older Repeat")] } }
                                    ]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let tracks = parse_history_tracks(&hist);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].title, "First Play");
        assert_eq!(tracks[1].title, "Second Play");

        assert_eq!(sanitize_ytm_playlist_title(" <My Mix> ").unwrap(), "My Mix");
        assert!(sanitize_ytm_playlist_title("   <> ").is_err());
        assert_eq!(normalize_mutable_ytm_playlist_id("VLPLabc12345").unwrap(), "PLabc12345");
        assert!(normalize_mutable_ytm_playlist_id("LM").is_err());
        assert!(normalize_mutable_ytm_playlist_id("bad id!").is_err());
        assert_eq!(
            normalize_ytm_video_ids(&["dQw4w9WgXcQ".into(), "dQw4w9WgXcQ".into(), "9bZkp7q19f0".into()]).unwrap(),
            vec!["dQw4w9WgXcQ", "9bZkp7q19f0"]
        );
        assert!(normalize_ytm_video_ids(&["invalid video id".into()]).is_err());
    }
}
