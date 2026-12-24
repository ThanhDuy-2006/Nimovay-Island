//! Multi-source word-synced & rich-synced lyrics engine ported from ytm-rs (GPL-3.0-only).
//! Supports Apple-style TTML (Unison), Enhanced LRC (LRCLib/Unison), NetEase word-by-word
//! YRC + romanization, recording/duration matching, instrumental gap
//! detection, and YouTube Music native lyrics fallback.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue, REFERER, USER_AGENT};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

use crate::motly::api::verify_public_https_dns;

const UNISON_API: &str = "https://unison.betterlyrics.org/lyrics";
const LRCLIB_GET: &str = "https://lrclib.net/api/get";
const LRCLIB_SEARCH: &str = "https://lrclib.net/api/search";
const NETEASE_API: &str = "https://music.163.com";
const LYRICS_UA: &str = "Nimovay/1.2 (https://github.com/ThanhDuy-Dev2006/Nimovay-Island)";
const INSTRUMENTAL_GAP_MS: i32 = 5000;

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct LyricPart {
    pub start: f64,
    pub dur: f64,
    pub text: String,
    #[serde(default)]
    pub bg: bool,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct LyricLine {
    pub time: f64,
    pub text: String,
    #[serde(default)]
    pub dur: f64,
    #[serde(default)]
    pub parts: Vec<LyricPart>,
    #[serde(default)]
    pub instrumental: bool,
    #[serde(default)]
    pub agent: Option<String>,
    #[serde(default)]
    pub romanization: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct LyricsResponse {
    pub found: bool,
    pub source: String,
    pub lines: Vec<LyricLine>,
    #[serde(default)]
    pub sync_type: String,
    #[serde(default)]
    pub credit: Option<String>,
}

#[derive(Clone, Debug)]
struct Candidate {
    priority: u8,
    source: String,
    sync_type: &'static str,
    credit: Option<String>,
    lines: Vec<LyricLine>,
}

fn lyrics_http_client() -> Option<&'static Client> {
    static CLIENT: OnceLock<Option<Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            let mut headers = HeaderMap::new();
            headers.insert(USER_AGENT, HeaderValue::from_static(LYRICS_UA));
            Client::builder()
                .default_headers(headers)
                .redirect(reqwest::redirect::Policy::custom(|attempt| {
                    if attempt.previous().len() >= 4 {
                        return attempt.error("Too many redirects");
                    }
                    if verify_public_https_dns(attempt.url()).is_err() {
                        return attempt.error("Blocked unsafe redirect target");
                    }
                    attempt.follow()
                }))
                .tcp_nodelay(true)
                .connect_timeout(Duration::from_secs(4))
                .read_timeout(Duration::from_secs(7))
                .build()
                .ok()
        })
        .as_ref()
}

pub fn derive_sync_type(lines: &[LyricLine]) -> &'static str {
    if lines
        .iter()
        .any(|l| !l.instrumental && l.parts.iter().any(|p| p.dur > 0.0))
    {
        "word"
    } else if lines.iter().any(|l| !l.instrumental && l.time > 0.0) || lines.len() > 1 && lines[1].time > 0.0 {
        "line"
    } else {
        "none"
    }
}

// These labels identify a different recording; duration alone cannot verify its vocal timing.
const RECORDING_VERSIONS: &[&str] = &[
    "lofi", "remix", "slowed", "sped up", "speed up", "nightcore", "daycore",
    "reverb", "live", "acoustic", "cover", "edit",
];

fn recording_versions(title: &str) -> Vec<&'static str> {
    let normalized = title.to_lowercase().replace("lo-fi", "lofi");
    let words = normalized.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    let padded = format!(" {words} ");
    RECORDING_VERSIONS.iter().copied()
        .filter(|version| padded.contains(&format!(" {version} "))).collect()
}

pub fn has_explicit_recording_version(title: &str) -> bool {
    !recording_versions(title).is_empty()
}

fn recording_query_title(clean_title: &str, raw_title: &str) -> String {
    let mut query = clean_title.to_string();
    let existing = recording_versions(clean_title);
    for version in recording_versions(raw_title) {
        if !existing.contains(&version) {
            query.push(' ');
            query.push_str(version);
        }
    }
    query
}

fn has_sung_lines(lines: &[LyricLine]) -> bool {
    lines
        .iter()
        .any(|l| !l.instrumental && !l.text.trim().is_empty())
}

// ------------------------------------------------------------------- Instrumental gaps

pub fn insert_instrumentals(mut lines: Vec<LyricLine>, song_ms: i32) -> Vec<LyricLine> {
    if lines.is_empty() {
        return lines;
    }
    let song_secs = (song_ms.max(0) as f64) / 1000.0;
    let gap_secs = (INSTRUMENTAL_GAP_MS as f64) / 1000.0;

    for i in 0..lines.len() {
        if lines[i].dur <= 0.0 {
            let next_start = lines.get(i + 1).map_or(song_secs, |n| n.time);
            if next_start > lines[i].time {
                lines[i].dur = (next_start - lines[i].time).max(0.0);
            }
        }
    }

    let make_gap = |start: f64, dur: f64| LyricLine {
        time: start,
        text: String::new(),
        dur,
        parts: Vec::new(),
        instrumental: true,
        agent: None,
        romanization: None,
    };

    let mut out = Vec::with_capacity(lines.len() + 4);
    if lines[0].time > gap_secs {
        out.push(make_gap(0.0, lines[0].time));
    }
    let last_end = lines
        .iter()
        .map(|l| l.time + l.dur.max(0.0))
        .fold(0.0f64, f64::max);

    for i in 0..lines.len() {
        out.push(lines[i].clone());
        if i + 1 < lines.len() {
            let end = lines[i].time + lines[i].dur.max(0.0);
            let gap = lines[i + 1].time - end;
            if gap > gap_secs {
                out.push(make_gap(end, gap));
            }
        }
    }
    if song_secs - last_end > gap_secs {
        out.push(make_gap(last_end, song_secs - last_end));
    }
    out
}

// ------------------------------------------------------------------- Credit line helpers

const CREDIT_LABELS: &[&str] = &[
    "词", "詞", "作词", "作詞", "曲", "作曲", "词曲", "詞曲", "作词作曲", "作詞作曲",
    "编曲", "編曲", "和声", "和聲", "混音", "吉他", "制作人", "製作人", "演唱", "原唱",
    "翻唱", "后期", "後期", "和音", "录音", "錄音", "策划", "策劃", "伴奏", "美工",
    "海报", "海報", "旁白", "writtenby", "lyricsby", "composedby", "lyricist", "composer",
    "producedby", "arrangedby", "mixing", "mastering", "vocal", "vocals", "guitar",
    "bass", "drums", "producer", "arranger",
];
const CREDIT_SUFFIXES: &[char] = &['词', '詞', '曲', '声', '聲', '音'];

fn is_credit_line(t: &str) -> bool {
    let trimmed = t.trim();
    let Some(i) = trimmed.find([':', '：']) else {
        return false;
    };
    let sep = trimmed[i..].chars().next().map_or(1, char::len_utf8);
    let name = &trimmed[..i];
    let rest = trimmed[i + sep..].trim();
    if name.is_empty() || rest.is_empty() {
        return false;
    }
    let norm: String = name.to_lowercase().split_whitespace().collect();
    if CREDIT_LABELS.contains(&norm.as_str()) {
        return true;
    }
    let no_latin: String = norm.chars().filter(|c| !c.is_ascii_lowercase()).collect();
    let pieces: Vec<&str> = no_latin
        .split(['/', '&', '、', ',', '，', '・', '·'])
        .filter(|s| !s.is_empty())
        .collect();
    !pieces.is_empty()
        && pieces.iter().all(|p| {
            CREDIT_LABELS.contains(p) || (p.chars().count() <= 4 && p.ends_with(CREDIT_SUFFIXES))
        })
}

fn netease_notice(t: &str) -> bool {
    t.contains("纯音乐，请欣赏")
        || t.split_once([':', '：'])
            .is_some_and(|(label, _)| label.contains("版权"))
}

// ------------------------------------------------------------------- Enhanced LRC parser

const LRC_META_TAGS: &[&str] = &[
    "ti", "ar", "al", "au", "lr", "length", "by", "offset", "re", "tool", "ve", "#",
];

fn lrc_time_ms(t: &str) -> i32 {
    let p: Vec<&str> = t.split(':').collect();
    let ms = match p.len() {
        1 => p[0].parse::<f64>().unwrap_or(0.0) * 1000.0,
        2 => {
            p[0].parse::<f64>().unwrap_or(0.0).trunc() * 60_000.0
                + p[1].parse::<f64>().unwrap_or(0.0) * 1000.0
        }
        3 => {
            p[0].parse::<f64>().unwrap_or(0.0).trunc() * 3_600_000.0
                + p[1].parse::<f64>().unwrap_or(0.0).trunc() * 60_000.0
                + p[2].parse::<f64>().unwrap_or(0.0) * 1000.0
        }
        _ => 0.0,
    };
    ms.round() as i32
}

fn stamps(s: &str, open: char, close: char) -> Vec<(std::ops::Range<usize>, &str)> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(o) = s[i..].find(open) {
        let o = i + o;
        let Some(c) = s[o + 1..].find(close) else {
            break;
        };
        let inner = &s[o + 1..o + 1 + c];
        let is_time = inner.split_once(':').is_some_and(|(m, sec)| {
            !m.is_empty()
                && m.bytes().all(|b| b.is_ascii_digit())
                && sec.split_once('.').is_some_and(|(a, b)| {
                    !a.is_empty()
                        && !b.is_empty()
                        && a.bytes().chain(b.bytes()).all(|d| d.is_ascii_digit())
                })
        });
        if is_time {
            out.push((o..o + c + 2, inner));
            i = o + c + 2;
        } else {
            i = o + open.len_utf8();
        }
    }
    out
}

fn split_word_stamps(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut at = 0;
    for (r, t) in stamps(s, '<', '>') {
        out.push(&s[at..r.start]);
        out.push(t);
        at = r.end;
    }
    out.push(&s[at..]);
    out
}

fn remove_ranges(s: &str, ranges: &[(std::ops::Range<usize>, &str)]) -> String {
    let mut out = String::with_capacity(s.len());
    let mut at = 0;
    for (r, _) in ranges {
        out.push_str(&s[at..r.start]);
        at = r.end;
    }
    out.push_str(&s[at..]);
    out
}

/// Parses line-synced LRC, Enhanced LRC (`<mm:ss.xx>word`), and `[bg: ...]` background vocals.
pub fn parse_enhanced_lrc(text: &str, song_ms: i32) -> Vec<LyricLine> {
    struct RawLine {
        start: i32,
        dur: i32,
        text: String,
        parts: Vec<(i32, i32, String, bool)>,
    }

    let mut raw_lines: Vec<RawLine> = Vec::new();
    let mut offset_ms: i32 = 0;

    for raw in text.lines() {
        let a = raw.trim();
        if a.is_empty() {
            continue;
        }
        if let Some(inner) = a.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            if let Some((tag, val)) = inner.split_once(':') {
                if !tag.is_empty()
                    && tag.chars().all(|c| c.is_alphanumeric() || c == '_')
                    && LRC_META_TAGS.contains(&tag.to_ascii_lowercase().as_str())
                {
                    if tag.eq_ignore_ascii_case("offset") {
                        offset_ms = (val.trim().parse::<f64>().unwrap_or(0.0) * 1000.0) as i32;
                    }
                    continue;
                }
            }
        }
        let ls = stamps(a, '[', ']');
        if ls.is_empty() {
            continue;
        }
        let times: Vec<i32> = ls.iter().map(|(_, t)| lrc_time_ms(t)).collect();
        let (min_t, max_t) = (*times.iter().min().unwrap_or(&0), *times.iter().max().unwrap_or(&0));
        let body = remove_ranges(a, &ls).trim().to_owned();
        if body.is_empty() {
            continue;
        }

        let (main, bg) = match body.rfind("[bg:") {
            Some(i) if body[i..].trim_end().ends_with(']') => {
                let inner = body[i + 4..].trim_end();
                (body[..i].to_owned(), Some(inner[..inner.len() - 1].to_owned()))
            }
            _ => (body.clone(), None),
        };

        let plain_main = remove_ranges(&main, &stamps(&main, '<', '>'));
        if is_credit_line(&plain_main) || netease_notice(&plain_main) {
            continue;
        }

        let o = split_word_stamps(&main);
        let spaced = o.iter().enumerate().any(|(e, w)| {
            e % 2 == 0 && e > 0 && e < o.len() - 1 && !w.is_empty() && w.trim().is_empty()
        });
        let mut parts: Vec<(i32, i32, String, bool)> = Vec::new();
        let mut prev: Option<i32> = None;
        let mut built_text = String::new();

        let mut walk = |w: &str, is_bg: bool| {
            for (m, seg) in split_word_stamps(w).into_iter().enumerate() {
                if m % 2 == 0 {
                    let mut d = seg.to_owned();
                    if spaced {
                        let t = d.trim();
                        d = if t.is_empty() && !d.is_empty() {
                            " ".to_owned()
                        } else {
                            t.to_owned()
                        };
                    }
                    if !is_bg {
                        built_text.push_str(&d);
                    }
                    if let Some(last) = parts.last_mut() {
                        last.2.push_str(&d);
                    }
                } else {
                    let t_ms = lrc_time_ms(seg);
                    if let (Some(p), Some(last)) = (prev, parts.last_mut()) {
                        last.1 = (t_ms - p).max(0);
                    }
                    parts.push((t_ms, 0, String::new(), is_bg));
                    prev = Some(t_ms);
                }
            }
        };

        walk(&main, false);
        if let Some(ref bg_txt) = bg {
            walk(bg_txt, true);
        }

        let line_text = if built_text.trim().is_empty() {
            plain_main.trim().to_owned()
        } else {
            built_text.trim().to_owned()
        };
        if line_text.is_empty() {
            continue;
        }
        raw_lines.push(RawLine {
            start: min_t,
            dur: (max_t - min_t).max(0),
            text: line_text,
            parts,
        });
    }

    raw_lines.sort_by_key(|l| l.start);
    let n = raw_lines.len();
    for i in 0..n {
        if i + 1 < n {
            let next_start = raw_lines[i + 1].start;
            let cur = &mut raw_lines[i];
            if cur.dur == 0 {
                cur.dur = (next_start - cur.start).max(0);
            }
            if !cur.parts.is_empty() {
                let mut end_t = next_start;
                for p in &cur.parts {
                    end_t = end_t.max(p.0);
                }
                if let Some(last) = cur.parts.last_mut() {
                    last.1 = (next_start - last.0).max(0);
                }
                cur.dur = (end_t - cur.start).max(0);
            }
        } else {
            let cur = &mut raw_lines[i];
            let rem = song_ms - cur.start;
            if cur.dur == 0 && rem > 0 {
                cur.dur = rem;
            }
            if let Some(last) = cur.parts.last_mut() {
                let rem_p = song_ms - last.0;
                if rem_p > 0 {
                    last.1 = rem_p;
                }
            }
        }
    }

    let lines: Vec<LyricLine> = raw_lines
        .into_iter()
        .map(|mut r| {
            r.start = (r.start - offset_ms).max(0);
            let parts = r
                .parts
                .into_iter()
                .filter(|p| !p.2.is_empty())
                .map(|p| LyricPart {
                    start: ((p.0 - offset_ms).max(0) as f64) / 1000.0,
                    dur: (p.1.max(0) as f64) / 1000.0,
                    text: p.2,
                    bg: p.3,
                })
                .collect();
            LyricLine {
                time: (r.start as f64) / 1000.0,
                text: r.text,
                dur: (r.dur.max(0) as f64) / 1000.0,
                parts,
                instrumental: false,
                agent: None,
                romanization: None,
            }
        })
        .collect();

    if lines.is_empty() {
        return lines;
    }
    insert_instrumentals(lines, song_ms)
}

pub fn parse_plain_lines(text: &str) -> Vec<LyricLine> {
    text.lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !is_credit_line(s) && !netease_notice(s))
        .enumerate()
        .map(|(i, s)| LyricLine {
            time: (i as f64) * 3.5,
            text: s.to_string(),
            dur: 3.5,
            ..Default::default()
        })
        .collect()
}

// ------------------------------------------------------------------- TTML parser (Unison / Better Lyrics)

pub fn ttml_time_ms(t: &str) -> i32 {
    let t = t.trim();
    if t.is_empty() {
        return 0;
    }
    for (suffix, mul) in [("ms", 1.0), ("h", 3_600_000.0), ("m", 60_000.0), ("s", 1000.0)] {
        if let Some(n) = t.strip_suffix(suffix) {
            if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                return (n.parse::<f64>().unwrap_or(0.0) * mul).round() as i32;
            }
        }
    }
    let parts: Vec<f64> = t
        .split(':')
        .map(|p| {
            p.chars()
                .filter(|c| c.is_ascii_digit() || *c == '.')
                .collect::<String>()
                .parse::<f64>()
                .unwrap_or(0.0)
        })
        .collect();
    let ms = match parts.len() {
        1 => parts[0] * 1000.0,
        2 => parts[0].trunc() * 60_000.0 + parts[1] * 1000.0,
        3 => parts[0].trunc() * 3_600_000.0 + parts[1].trunc() * 60_000.0 + parts[2] * 1000.0,
        _ => 0.0,
    };
    ms.round() as i32
}

fn bind_ttml_prefixes(t: &str) -> String {
    let Some(start) = t.find("<tt") else {
        return t.to_owned();
    };
    let Some(len) = t[start..].find('>') else {
        return t.to_owned();
    };
    let tag = &t[start..start + len + 1];
    let mut declared: Vec<String> = vec!["xml".into(), "xmlns".into()];
    for (i, _) in tag.match_indices("xmlns:") {
        let name: String = tag[i + 6..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-'))
            .collect();
        declared.push(name);
    }
    let mut used: Vec<String> = Vec::new();
    let chars: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let at_tag = chars[i] == '<' || (chars[i] == '/' && i > 0 && chars[i - 1] == '<');
        let at_attr = chars[i].is_whitespace();
        if at_tag || at_attr {
            let mut j = i + 1;
            let mut name = String::new();
            while j < chars.len() && (chars[j].is_alphanumeric() || matches!(chars[j], '_' | '.' | '-')) {
                name.push(chars[j]);
                j += 1;
            }
            if !name.is_empty()
                && name.starts_with(|c: char| c.is_ascii_alphabetic())
                && j < chars.len()
                && chars[j] == ':'
            {
                let ok = if at_attr {
                    let mut k = j + 1;
                    while k < chars.len()
                        && (chars[k].is_alphanumeric() || matches!(chars[k], '_' | '.' | '-'))
                    {
                        k += 1;
                    }
                    while k < chars.len() && chars[k].is_whitespace() {
                        k += 1;
                    }
                    k < chars.len() && chars[k] == '='
                } else {
                    true
                };
                if ok && !used.contains(&name) {
                    used.push(name);
                }
            }
        }
        i += 1;
    }
    let missing: Vec<&String> = used.iter().filter(|u| !declared.contains(u)).collect();
    if missing.is_empty() {
        return t.to_owned();
    }
    let extra: String = missing
        .iter()
        .map(|m| format!(" xmlns:{m}=\"urn:nimovay:unbound:{m}\""))
        .collect();
    let new_tag = format!("{}{}>", &tag[..tag.len() - 1], extra);
    t.replacen(tag, &new_tag, 1)
}

fn xml_attr<'a>(n: roxmltree::Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == name).map(|a| a.value())
}

fn xml_span_text(n: roxmltree::Node) -> String {
    let mut s = String::new();
    for c in n.children() {
        if let Some(t) = c.text().filter(|_| c.is_text()) {
            s.push_str(t);
        } else if c.is_element() && c.tag_name().name() == "span" {
            s.push_str(&xml_span_text(c));
        }
    }
    s
}

fn ttml_parts(node: roxmltree::Node, line_start_ms: i32) -> (Vec<LyricPart>, String, bool) {
    let mut full_main = String::new();
    let mut parts: Vec<LyricPart> = Vec::new();
    let mut timed = false;

    for u in node.children() {
        let bg = u.is_element() && xml_attr(u, "role") == Some("x-bg");
        let group: Vec<roxmltree::Node> = if bg { u.children().collect() } else { vec![u] };
        for m in group {
            if m.is_text() {
                let t = m.text().unwrap_or_default();
                if t.is_empty() {
                    continue;
                }
                if t.trim().is_empty() {
                    // Ignore XML indentation/newlines; collapse inline spaces onto the previous token.
                    if !t.contains('\n') && !t.contains('\r') {
                        if !bg && !full_main.is_empty() && !full_main.ends_with(' ') {
                            full_main.push(' ');
                        }
                        if let Some(prev) = parts.last_mut() {
                            if prev.bg == bg && !prev.text.ends_with(char::is_whitespace) {
                                prev.text.push(' ');
                            }
                        }
                    }
                    continue;
                }
                if !bg {
                    full_main.push_str(t);
                }
                let start = parts
                    .last()
                    .map_or((line_start_ms as f64) / 1000.0, |p| p.start + p.dur);
                parts.push(LyricPart {
                    start,
                    dur: 0.0,
                    text: t.to_owned(),
                    bg,
                });
            } else if m.is_element() && m.tag_name().name() == "span" {
                let p = xml_span_text(m);
                if p.is_empty() {
                    continue;
                }
                let b_ms = ttml_time_ms(xml_attr(m, "begin").unwrap_or_default());
                let e_ms = ttml_time_ms(xml_attr(m, "end").unwrap_or_default());
                parts.push(LyricPart {
                    start: (b_ms.max(0) as f64) / 1000.0,
                    dur: ((e_ms - b_ms).max(0) as f64) / 1000.0,
                    text: p.clone(),
                    bg,
                });
                if !bg {
                    full_main.push_str(&p);
                }
                timed = true;
            }
        }
    }
    if !timed {
        parts.clear();
    }
    let clean_text = full_main.split_whitespace().collect::<Vec<_>>().join(" ");
    (parts, clean_text, timed)
}

pub fn parse_ttml(text: &str, song_ms: i32) -> (Vec<LyricLine>, bool) {
    let src = bind_ttml_prefixes(&text.replace("\\\"", "\""));
    let Ok(doc) = roxmltree::Document::parse_with_options(
        &src,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    ) else {
        return (Vec::new(), false);
    };
    let tt = doc.root_element();
    if tt.tag_name().name() != "tt" {
        return (Vec::new(), false);
    }
    let Some(body) = tt.children().find(|n| n.tag_name().name() == "body") else {
        return (Vec::new(), false);
    };
    let head_meta = tt
        .children()
        .find(|n| n.tag_name().name() == "head")
        .and_then(|h| h.children().find(|n| n.tag_name().name() == "metadata"));

    let mut agents: HashMap<String, String> = HashMap::new();
    if let Some(m) = head_meta {
        let mut k = 0usize;
        for a in m.children().filter(|n| n.tag_name().name() == "agent") {
            let Some(id) = xml_attr(a, "id") else {
                continue;
            };
            let kind = xml_attr(a, "type").unwrap_or_default();
            if kind == "person" || kind == "character" {
                k += 1;
                agents.insert(id.to_owned(), format!("v{k}"));
            } else {
                agents.insert(id.to_owned(), "v1000".to_owned());
            }
        }
    }

    let ps: Vec<roxmltree::Node> = body
        .children()
        .filter(|n| n.tag_name().name() == "div")
        .flat_map(|d| d.children().filter(|n| n.tag_name().name() == "p"))
        .collect();
    if ps.is_empty() {
        return (Vec::new(), false);
    }

    let mut lines: Vec<LyricLine> = Vec::new();
    let mut keys: HashMap<String, Vec<usize>> = HashMap::new();
    let mut word_synced = false;

    for p in ps {
        let Some(begin) = xml_attr(p, "begin") else {
            continue;
        };
        let start_ms = ttml_time_ms(begin);
        let end_ms = ttml_time_ms(xml_attr(p, "end").unwrap_or_default());
        let (parts, text, timed) = ttml_parts(p, start_ms);
        if text.is_empty() && parts.is_empty() {
            continue;
        }
        word_synced |= timed;
        let agent = xml_attr(p, "agent").map(|a| agents.get(a).cloned().unwrap_or_else(|| a.to_owned()));
        if let Some(k) = xml_attr(p, "key") {
            keys.entry(k.to_owned()).or_default().push(lines.len());
        }
        let dur_ms = if end_ms > start_ms { end_ms - start_ms } else { 0 };
        lines.push(LyricLine {
            time: (start_ms.max(0) as f64) / 1000.0,
            text,
            dur: (dur_ms as f64) / 1000.0,
            parts,
            instrumental: false,
            agent,
            romanization: None,
        });
    }

    let meta_root = head_meta
        .and_then(|m| m.descendants().find(|n| n.tag_name().name() == "iTunesMetadata"))
        .or(head_meta);
    if let Some(m) = meta_root {
        if let Some(ts) = m.descendants().find(|n| n.tag_name().name() == "transliterations") {
            for t in ts.children().filter(|n| n.tag_name().name() == "transliteration") {
                for item in t.children().filter(|n| n.is_element()) {
                    let Some(key) = xml_attr(item, "for") else {
                        continue;
                    };
                    for &idx in keys.get(key).map(Vec::as_slice).unwrap_or_default() {
                        let (_, r_text, _) = ttml_parts(item, (lines[idx].time * 1000.0) as i32);
                        if !r_text.is_empty() {
                            lines[idx].romanization = Some(r_text);
                        }
                    }
                }
            }
        }
    }

    let dur_ms = xml_attr(body, "dur").map(ttml_time_ms).unwrap_or(song_ms);
    (insert_instrumentals(lines, dur_ms), word_synced)
}

// ------------------------------------------------------------------- NetEase YRC & Matching

fn netease_norm(name: &str) -> String {
    let n: String = name
        .nfkc()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    n.replace("sloweddown", "slowed")
        .replace("speedup", "spedup")
}

fn netease_names(v: &Value) -> Vec<String> {
    let other = ["alia", "alias", "tns", "transNames"]
        .into_iter()
        .filter_map(|k| v[k].as_array())
        .flatten()
        .filter_map(Value::as_str);
    v["name"]
        .as_str()
        .into_iter()
        .chain(other)
        .map(netease_norm)
        .filter(|n| !n.is_empty())
        .collect()
}

fn is_latin(s: &str) -> bool {
    s.chars()
        .filter(|c| c.is_alphabetic())
        .all(|c| c.is_ascii() || matches!(c, '\u{C0}'..='\u{24F}' | '\u{1E00}'..='\u{1EFF}'))
}

fn netease_base(title: &str) -> Option<String> {
    const VERSION_WORDS: &[&str] = &[
        "live", "remix", "mix", "edit", "slowed", "sped", "speed", "nightcore", "daycore",
        "reverb", "acoustic", "instrumental", "inst", "version", "ver", "cover", "demo",
        "karaoke", "remaster", "remastered",
    ];
    let t: String = title.nfkc().collect();
    let t = t.trim_end();
    let (base, extra) = match t.rfind(['(', '[']) {
        Some(open) if t.ends_with([')', ']']) => t.split_at(open),
        _ => [" - ", " – ", " — "]
            .into_iter()
            .find_map(|dash| t.rsplit_once(dash))
            .filter(|(_, extra)| extra.chars().any(char::is_alphabetic) && is_latin(extra))?,
    };
    let extra_l = extra.to_lowercase();
    let version = extra_l
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| VERSION_WORDS.contains(&w))
        || ["版", "现场", "現場", "伴奏", "翻唱"]
            .iter()
            .any(|w| extra_l.contains(w));
    let base = (!version && base.chars().any(char::is_alphabetic) && !is_latin(base))
        .then(|| base.trim_end().to_owned())?;
    Some(netease_base(&base).unwrap_or(base))
}

fn yrc_ms(s: &str) -> Option<i32> {
    s.trim()
        .parse()
        .ok()
        .filter(|ms| (0..=86_400_000).contains(ms))
}

fn yrc_stamp(s: &str) -> Option<(i32, i32, &str)> {
    let (inner, after) = s.strip_prefix('(')?.split_once(')')?;
    let mut n = inner.split(',');
    let (Some(start), Some(dur), Some(flag), None) = (
        n.next().and_then(yrc_ms),
        n.next().and_then(yrc_ms),
        n.next(),
        n.next(),
    ) else {
        return None;
    };
    flag.trim().parse::<i32>().ok()?;
    Some((start, dur, after))
}

/// Parses NetEase word-timed `yrc`: `[start,dur](start,dur,0)word...`
pub fn parse_yrc(text: &str, song_ms: i32) -> Vec<LyricLine> {
    let mut lines: Vec<LyricLine> = Vec::new();
    for raw in text.lines() {
        let Some((head, mut rest)) = raw.trim().strip_prefix('[').and_then(|r| r.split_once(']'))
        else {
            continue;
        };
        let Some((Some(start_ms), Some(dur_ms))) =
            head.split_once(',').map(|(s, d)| (yrc_ms(s), yrc_ms(d)))
        else {
            continue;
        };
        let mut parts: Vec<LyricPart> = Vec::new();
        while let Some(c) = rest.chars().next() {
            if let Some((w_start, w_dur, after)) = yrc_stamp(rest) {
                parts.push(LyricPart {
                    start: (w_start as f64) / 1000.0,
                    dur: (w_dur as f64) / 1000.0,
                    text: String::new(),
                    bg: false,
                });
                rest = after;
            } else {
                if let Some(p) = parts.last_mut() {
                    p.text.push(c);
                }
                rest = &rest[c.len_utf8()..];
            }
        }
        let line_text = parts
            .iter()
            .map(|p| p.text.as_str())
            .collect::<String>()
            .trim()
            .to_owned();
        if line_text.is_empty() || is_credit_line(&line_text) || netease_notice(&line_text) {
            continue;
        }
        lines.push(LyricLine {
            time: (start_ms as f64) / 1000.0,
            text: line_text,
            dur: (dur_ms as f64) / 1000.0,
            parts,
            instrumental: false,
            agent: None,
            romanization: None,
        });
    }
    insert_instrumentals(lines, song_ms)
}

fn attach_romanization(lines: &mut [LyricLine], extras: &[LyricLine]) {
    for e in extras {
        if e.instrumental || e.text.trim().is_empty() {
            continue;
        }
        let near = lines
            .iter_mut()
            .filter(|l| !l.instrumental && !l.text.trim().is_empty() && (l.time - e.time).abs() <= 0.12)
            .min_by(|a, b| {
                (a.time - e.time)
                    .abs()
                    .partial_cmp(&(b.time - e.time).abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        if let Some(line) = near {
            if line.text != e.text && line.romanization.is_none() {
                line.romanization = Some(e.text.clone());
            }
        }
    }
}

fn netease_matches(hits: &Value, title: &str, artist: &str, duration_ms: u32) -> Vec<u64> {
    struct Hit<'a> {
        shortened: bool,
        aliased: bool,
        delta: u64,
        id: u64,
        length: u64,
        name: String,
        first: &'a str,
        credits: Vec<String>,
    }
    let titles: Vec<String> = std::iter::once(title.to_owned())
        .chain(netease_base(title))
        .map(|t| netease_norm(&t))
        .filter(|t| !t.is_empty())
        .collect();
    let (artist_latin, artist_norm) = (is_latin(artist), netease_norm(artist));
    if titles.is_empty() {
        return Vec::new();
    }
    let mut all = Vec::new();
    let mut named = Vec::new();
    let mut by_length = Vec::new();
    for song in hits.as_array().into_iter().flatten() {
        let (Some(id), Some(length)) = (
            song["id"].as_u64(),
            song["dt"].as_u64().or_else(|| song["duration"].as_u64()),
        ) else {
            continue;
        };
        let delta = if duration_ms > 0 {
            length.abs_diff(u64::from(duration_ms))
        } else {
            0
        };
        if duration_ms > 0 && delta > 4500 {
            continue;
        }
        let names = netease_names(song);
        if !names.iter().any(|n| titles.contains(n)) {
            continue;
        }
        let artists = song["ar"]
            .as_array()
            .or_else(|| song["artists"].as_array())
            .map(Vec::as_slice)
            .unwrap_or_default();
        let first = artists.first().and_then(|a| a["name"].as_str()).unwrap_or_default();
        let mut credits: Vec<String> = artists
            .iter()
            .map(|a| netease_norm(a["name"].as_str().unwrap_or_default()))
            .collect();
        credits.sort();
        let shortened = !names.contains(&titles[0]);
        let name = netease_norm(song["name"].as_str().unwrap_or_default());
        let hit = Hit {
            shortened,
            aliased: !titles.contains(&name),
            delta,
            id,
            length,
            name,
            first,
            credits,
        };
        if artist_norm.is_empty()
            || artists.iter().any(|a| netease_names(a).contains(&artist_norm))
        {
            named.push(all.len());
        } else if !first.is_empty() && delta <= 1200 && is_latin(first) != artist_latin {
            by_length.push(all.len());
        }
        all.push(hit);
    }
    let picks = if !named.is_empty() || by_length.windows(2).any(|w| all[w[0]].first != all[w[1]].first) {
        named
    } else {
        by_length
    };
    let Some(best) = picks
        .iter()
        .map(|&i| &all[i])
        .min_by_key(|h| (h.shortened, h.aliased, h.delta, h.id))
    else {
        return Vec::new();
    };
    let mut same: Vec<&Hit> = all
        .iter()
        .filter(|h| h.name == best.name && h.credits == best.credits && h.length.abs_diff(best.length) <= 1000)
        .collect();
    same.sort_by_key(|h| (h.id != best.id, h.delta, h.id));
    same.iter().map(|h| h.id).collect()
}

// ------------------------------------------------------------------- Parallel Async Fetcher

async fn fetch_unison(
    client: &Client,
    video_id: Option<&str>,
    song: &str,
    artist: &str,
    duration_secs: f64,
) -> Vec<Candidate> {
    let mut params: Vec<(&str, String)> = Vec::new();
    if let Some(vid) = video_id.filter(|v| !v.is_empty()) {
        params.push(("v", vid.to_string()));
    }
    if !song.is_empty() {
        params.push(("song", song.to_string()));
    }
    if !artist.is_empty() {
        params.push(("artist", artist.to_string()));
    }
    if duration_secs > 1.0 {
        params.push(("duration", (duration_secs.round() as u32).to_string()));
    }
    if params.is_empty() {
        return Vec::new();
    }
    let Ok(resp) = client
        .get(UNISON_API)
        .query(&params)
        .timeout(Duration::from_secs(5))
        .send()
        .await
    else {
        return Vec::new();
    };
    if resp.status() == StatusCode::NOT_FOUND || !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(v) = resp.json::<Value>().await else {
        return Vec::new();
    };
    let data = &v["data"];
    let (Some(format), Some(raw)) = (data["format"].as_str(), data["lyrics"].as_str()) else {
        return Vec::new();
    };
    let dur_ms = (duration_secs * 1000.0).round() as i32;
    let submitter = data["submitter"]["displayName"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(|name| format!("Unison ({name})"))
        .or_else(|| Some("Unison".to_string()));

    let mut out = Vec::new();
    match format {
        "ttml" => {
            let (lines, word_synced) = parse_ttml(raw, dur_ms);
            if has_sung_lines(&lines) {
                out.push(Candidate {
                    priority: if word_synced { 10 } else { 30 },
                    source: "Unison".to_string(),
                    sync_type: if word_synced { "word" } else { "line" },
                    credit: submitter,
                    lines,
                });
            }
        }
        "lrc" => {
            let lines = parse_enhanced_lrc(raw, dur_ms);
            if has_sung_lines(&lines) {
                let st = derive_sync_type(&lines);
                out.push(Candidate {
                    priority: if st == "word" { 15 } else { 32 },
                    source: "Unison".to_string(),
                    sync_type: st,
                    credit: submitter,
                    lines,
                });
            }
        }
        "plain" => {
            let lines = parse_plain_lines(raw);
            if has_sung_lines(&lines) {
                out.push(Candidate {
                    priority: 75,
                    source: "Unison".to_string(),
                    sync_type: "none",
                    credit: submitter,
                    lines,
                });
            }
        }
        _ => {}
    }
    out
}

fn lrclib_matches(item: &Value, title: &str, artist: &str, duration: f64) -> bool {
    item["instrumental"] != true
        && item["trackName"].as_str().is_some_and(|name| netease_norm(name) == netease_norm(title))
        && (artist.is_empty() || item["artistName"].as_str().is_some_and(|name| netease_norm(name) == netease_norm(artist)))
        && (duration <= 1.0 || item["duration"].as_f64()
        .is_some_and(|d| (d - duration).abs() <= 4.5))
}

fn lrclib_sync_rank(item: &Value, song_ms: i32) -> u8 {
    item["syncedLyrics"].as_str().map_or(2, |raw| {
        match derive_sync_type(&parse_enhanced_lrc(raw, song_ms)) {
            "word" => 0,
            "line" => 1,
            _ => 2,
        }
    })
}

async fn fetch_lrclib(
    client: &Client,
    clean_t: &str,
    clean_a: &str,
    duration_secs: f64,
) -> Vec<Candidate> {
    let mut out = Vec::new();
    let dur_ms = (duration_secs * 1000.0).round() as i32;

    if !clean_t.is_empty() && !clean_a.is_empty() {
        let mut params = vec![("track_name", clean_t.to_string()), ("artist_name", clean_a.to_string())];
        if duration_secs > 1.0 {
            params.push(("duration", (duration_secs.round() as u32).to_string()));
        }
        if let Ok(resp) = client
            .get(LRCLIB_GET)
            .query(&params)
            .timeout(Duration::from_secs(5))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Some(item) = resp.json::<Value>().await.ok()
                    .filter(|item| lrclib_matches(item, clean_t, clean_a, duration_secs)) {
                    if let Some(synced) = item["syncedLyrics"].as_str().filter(|s| !s.trim().is_empty()) {
                        let lines = parse_enhanced_lrc(synced, dur_ms);
                        if has_sung_lines(&lines) {
                            let st = derive_sync_type(&lines);
                            out.push(Candidate {
                                priority: if st == "word" { 18 } else { 35 },
                                source: "LRCLib".to_string(),
                                sync_type: st,
                                credit: None,
                                lines,
                            });
                        }
                    } else if let Some(plain) = item["plainLyrics"].as_str().filter(|s| !s.trim().is_empty()) {
                        let lines = parse_plain_lines(plain);
                        if has_sung_lines(&lines) {
                            out.push(Candidate {
                                priority: 78,
                                source: "LRCLib".to_string(),
                                sync_type: "none",
                                credit: None,
                                lines,
                            });
                        }
                    }
                }
            }
        }
    }

    if out.iter().any(|c| c.sync_type == "word") {
        return out;
    }

    if !clean_t.is_empty() {
        let query = if clean_a.is_empty() {
            clean_t.to_string()
        } else {
            format!("{clean_t} {clean_a}")
        };
        if let Ok(resp) = client
            .get(LRCLIB_SEARCH)
            .query(&[("q", query.as_str())])
            .timeout(Duration::from_secs(5))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(Value::Array(items)) = resp.json::<Value>().await {
                    let best = items
                        .iter()
                        .filter(|h| lrclib_matches(h, clean_t, clean_a, duration_secs))
                        .min_by_key(|h| {
                            let sync_rank = lrclib_sync_rank(h, dur_ms);
                            let diff = h["duration"].as_f64()
                                .map_or(9999, |d| ((d - duration_secs).abs() * 100.0) as i64);
                            (sync_rank, diff)
                        });
                    if let Some(h) = best {
                        if let Some(synced) = h["syncedLyrics"].as_str().filter(|s| !s.trim().is_empty()) {
                            let lines = parse_enhanced_lrc(synced, dur_ms);
                            if has_sung_lines(&lines) {
                                let st = derive_sync_type(&lines);
                                out.push(Candidate {
                                    priority: if st == "word" { 20 } else { 36 },
                                    source: "LRCLib".to_string(),
                                    sync_type: st,
                                    credit: None,
                                    lines,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    out
}

async fn fetch_netease_rich(
    client: &Client,
    clean_t: &str,
    clean_a: &str,
    duration_secs: f64,
) -> Vec<Candidate> {
    if clean_t.is_empty() {
        return Vec::new();
    }
    let dur_ms = (duration_secs * 1000.0).round().max(0.0) as u32;
    let query_title = netease_base(clean_t).unwrap_or_else(|| clean_t.to_string());
    let q = if clean_a.is_empty() {
        query_title
    } else {
        format!("{query_title} {clean_a}")
    };

    let Ok(search_resp) = client
        .get(format!("{NETEASE_API}/api/cloudsearch/pc"))
        .header(REFERER, NETEASE_API)
        .query(&[("s", q.as_str()), ("type", "1"), ("limit", "8")])
        .timeout(Duration::from_secs(4))
        .send()
        .await
    else {
        return Vec::new();
    };
    if !search_resp.status().is_success() {
        return Vec::new();
    }
    let Ok(found) = search_resp.json::<Value>().await else {
        return Vec::new();
    };

    let ids = netease_matches(&found["result"]["songs"], clean_t, clean_a, dur_ms);
    let Some(&first_id) = ids.first() else {
        return Vec::new();
    };

    let fetch_song = |id: u64| async move {
        let resp = client
            .get(format!("{NETEASE_API}/api/song/lyric/v1"))
            .header(REFERER, NETEASE_API)
            .query(&[
                ("id", id.to_string().as_str()),
                ("lv", "-1"),
                ("tv", "-1"),
                ("rv", "-1"),
                ("yv", "-1"),
            ])
            .timeout(Duration::from_secs(4))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.json::<Value>().await.ok()
    };

    let mut val = match fetch_song(first_id).await {
        Some(v) => v,
        None => return Vec::new(),
    };

    let has_yrc = |v: &Value| {
        v["yrc"]["lyric"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
    };
    if !has_yrc(&val) {
        if let Some(&second_id) = ids.get(1) {
            if let Some(alt) = fetch_song(second_id).await {
                if has_yrc(&alt) {
                    val = alt;
                }
            }
        }
    }

    let song_ms = dur_ms as i32;
    let strip_json_credits = |t: &str| -> String {
        t.lines()
            .filter(|l| !l.trim_start().starts_with('{'))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut out = Vec::new();

    if let Some(yrc_raw) = val["yrc"]["lyric"].as_str().filter(|s| !s.trim().is_empty()) {
        let mut lines = parse_yrc(yrc_raw, song_ms);
        if let Some(roma_raw) = val["yromalrc"]["lyric"]
            .as_str()
            .or_else(|| val["romalrc"]["lyric"].as_str())
        {
            let roma_lines = parse_enhanced_lrc(&strip_json_credits(roma_raw), song_ms);
            attach_romanization(&mut lines, &roma_lines);
        }
        if has_sung_lines(&lines) && derive_sync_type(&lines) == "word" {
            out.push(Candidate {
                priority: 16,
                source: "NetEase Karaoke".to_string(),
                sync_type: "word",
                credit: None,
                lines,
            });
        }
    }

    if let Some(lrc_raw) = val["lrc"]["lyric"].as_str().filter(|s| !s.trim().is_empty()) {
        let mut lines = parse_enhanced_lrc(&strip_json_credits(lrc_raw), song_ms);
        if let Some(roma_raw) = val["romalrc"]["lyric"].as_str() {
            let roma_lines = parse_enhanced_lrc(&strip_json_credits(roma_raw), song_ms);
            attach_romanization(&mut lines, &roma_lines);
        }
        if has_sung_lines(&lines) {
            let st = derive_sync_type(&lines);
            out.push(Candidate {
                priority: if st == "word" { 19 } else { 40 },
                source: "NetEase LRC".to_string(),
                sync_type: st,
                credit: None,
                lines,
            });
        }
    }

    out
}

async fn fetch_ytm_native_plain(video_id: Option<&str>) -> Option<Candidate> {
    let vid = video_id.filter(|v| crate::island_ytm::is_valid_video_id(v))?;
    let ytm = crate::island_music::ytm_client()?;
    let text = ytm.fetch_lyrics_plain(vid).await.ok().flatten()?;
    let lines = parse_plain_lines(&text);
    if !has_sung_lines(&lines) {
        return None;
    }
    Some(Candidate {
        priority: 85,
        source: "YouTube Music".to_string(),
        sync_type: "none",
        credit: None,
        lines,
    })
}

pub async fn fetch_rich_lyrics(
    clean_t: &str,
    clean_a: &str,
    raw_t: &str,
    raw_a: &str,
    duration_secs: f64,
    video_id: Option<&str>,
) -> Option<LyricsResponse> {
    let client = lyrics_http_client()?;
    let query = recording_query_title(if clean_t.is_empty() { raw_t } else { clean_t }, raw_t);
    let song_q = query.as_str();
    let artist_q = if clean_a.is_empty() { raw_a } else { clean_a };

    let (unison, lrclib, netease, ytm_plain) = tokio::join!(
        async {
            if video_id.is_none() && has_explicit_recording_version(raw_t) {
                Vec::new()
            } else {
                fetch_unison(client, video_id, song_q, artist_q, duration_secs).await
            }
        },
        fetch_lrclib(client, song_q, artist_q, duration_secs),
        fetch_netease_rich(client, song_q, artist_q, duration_secs),
        fetch_ytm_native_plain(video_id)
    );

    let mut all: Vec<Candidate> = Vec::new();
    all.extend(unison);
    all.extend(lrclib);
    all.extend(netease);
    if let Some(y) = ytm_plain {
        all.push(y);
    }

    all.into_iter()
        .filter(|c| has_sung_lines(&c.lines))
        .min_by_key(|c| c.priority)
        .map(|best| LyricsResponse {
            found: true,
            source: best.source,
            lines: best.lines,
            sync_type: best.sync_type.to_string(),
            credit: best.credit,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edited_recording_queries_retain_speed_and_version_markers() {
        assert!(has_explicit_recording_version("Song |Lofi -|- Singer"));
        assert!(has_explicit_recording_version("Song (Slowed + Reverb)"));
        assert!(!has_explicit_recording_version("Olive - Song"));
        assert_eq!(recording_query_title("Song", "Song (Slowed + Reverb)"), "Song slowed reverb");
        assert_eq!(recording_query_title("Song Lofi", "Song Lofi"), "Song Lofi");
    }

    #[test]
    fn lrclib_same_recording_prefers_provider_word_timestamps() {
        let line = serde_json::json!({"syncedLyrics":"[00:08.00]Hello world\n[00:10.00]Next"});
        let word = serde_json::json!({"syncedLyrics":"[00:08.00]<00:08.00>Hello <00:08.50>world\n[00:10.00]Next"});
        assert!(lrclib_sync_rank(&word, 20000) < lrclib_sync_rank(&line, 20000));
        assert!(parse_enhanced_lrc(line["syncedLyrics"].as_str().unwrap(), 20000)
            .iter().all(|l| l.parts.is_empty()));
    }

    #[test]
    fn lrclib_rejects_other_recordings_with_similar_duration() {
        let item = serde_json::json!({"trackName":"Song", "artistName":"Singer", "duration":198});
        assert!(lrclib_matches(&item, "Song", "Singer", 198.0));
        assert!(!lrclib_matches(&item, "Song Lofi", "Singer", 198.0));
        assert!(!lrclib_matches(&item, "Song", "Different singer", 198.0));
        assert!(!lrclib_matches(&item, "Different song", "Singer", 198.0));
        assert!(!lrclib_matches(&item, "Song", "Singer", 230.0));
    }

    #[test]
    fn parse_ttml_extracts_word_parts_bg_vocals_duet_agents_and_romanization() {
        let xml = r#"
        <tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata" xmlns:itunes="http://music.apple.com/lyric-ttml-internal">
          <head>
            <metadata>
              <ttm:agent type="person" xml:id="v1"/>
              <ttm:agent type="person" xml:id="v2"/>
              <iTunesMetadata>
                <transliterations>
                  <transliteration>
                    <text for="L1"><span>a</span> <span>b</span></text>
                  </transliteration>
                </transliterations>
              </iTunesMetadata>
            </metadata>
          </head>
          <body dur="25.0s">
            <div>
              <p begin="1.0s" end="3.0s" ttm:agent="v1" itunes:key="L1">
                <span begin="1.0s" end="1.8s">Hello </span>
                <span begin="1.8s" end="2.5s">world</span>
                <span ttm:role="x-bg"><span begin="2.5s" end="3.0s">ooh</span></span>
              </p>
              <p begin="10.0s" end="12.0s" ttm:agent="v2">
                <span begin="10.0s" end="11.0s">Answer</span>
              </p>
            </div>
          </body>
        </tt>"#;
        let (lines, word_synced) = parse_ttml(xml, 25_000);
        assert!(word_synced);
        assert!(lines.iter().any(|l| l.instrumental));
        let first = lines.iter().find(|l| l.text == "Hello world").unwrap();
        assert_eq!(first.agent.as_deref(), Some("v1"));
        assert_eq!(first.romanization.as_deref(), Some("a b"));
        assert_eq!(first.parts.len(), 3);
        assert!(!first.parts[0].bg);
        assert!(first.parts[2].bg);
        assert_eq!(first.parts[2].text, "ooh");
        let second = lines.iter().find(|l| l.text == "Answer").unwrap();
        assert_eq!(second.agent.as_deref(), Some("v2"));
    }

    #[test]
    fn parse_enhanced_lrc_extracts_word_stamps_and_bg_vocals() {
        let lrc = "[00:08.00]<00:08.00>Never <00:08.50>gonna <00:09.00>give [bg: <00:09.20>yeah]\n[00:10.00]Next line";
        let lines = parse_enhanced_lrc(lrc, 20_000);
        assert_eq!(derive_sync_type(&lines), "word");
        let first = lines.iter().find(|l| !l.instrumental).unwrap();
        assert_eq!(first.text, "Never gonna give");
        assert_eq!(first.parts.len(), 4);
        assert_eq!(first.parts[0].text, "Never ");
        assert!((first.parts[0].dur - 0.5).abs() < 1e-6);
        assert!(first.parts[3].bg);
        assert_eq!(first.parts[3].text, "yeah");
    }

    #[test]
    fn parse_yrc_extracts_netease_word_timings_and_instrumentals() {
        let yrc = "[8000,2000](8000,500,0)Anh (8500,700,0)nho (9200,800,0)em\n[18000,1500](18000,1500,0)Mai";
        let lines = parse_yrc(yrc, 25_000);
        assert_eq!(derive_sync_type(&lines), "word");
        assert!(lines[0].instrumental, "8s intro must be marked instrumental");
        let sung1 = &lines[1];
        assert_eq!(sung1.parts.len(), 3);
        assert!((sung1.parts[1].start - 8.5).abs() < 1e-6);
        assert!(lines[2].instrumental, "8s interlude must be marked instrumental");
    }

    #[test]
    fn insert_instrumentals_marks_gaps_over_five_seconds() {
        let lines = vec![
            LyricLine {
                time: 7.0,
                dur: 2.0,
                text: "First".into(),
                ..Default::default()
            },
            LyricLine {
                time: 16.0,
                dur: 2.0,
                text: "Second".into(),
                ..Default::default()
            },
        ];
        let out = insert_instrumentals(lines, 26_000);
        assert_eq!(out.len(), 5);
        assert!(out[0].instrumental);
        assert!(!out[1].instrumental);
        assert!(out[2].instrumental);
        assert!(!out[3].instrumental);
        assert!(out[4].instrumental);
    }
}
