//! Ephemeral out-of-process WebView2 login helper (`tao` + `wry`) for SoundCloud and YouTube Music.
//! Runs outside the low-memory `--js-flags=--max-old-space-size=96` main browser environment so complex
//! OAuth pages (SoundCloud, Google, Apple, Facebook) never hit renderer Out-Of-Memory errors and all
//! WebView2 memory returns to the OS as soon as sign-in completes or cancels.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use url::Url;

pub const WEB_LOGIN_FLAG: &str = "--nimovay-web-login";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebLoginSite {
    SoundCloud,
    YouTube,
}

impl WebLoginSite {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SoundCloud => "soundcloud",
            Self::YouTube => "youtube",
        }
    }

    pub fn from_arg(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "soundcloud" => Some(Self::SoundCloud),
            "youtube" => Some(Self::YouTube),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::SoundCloud => "Đăng nhập SoundCloud — Nimovay",
            Self::YouTube => "Đăng nhập YouTube Music — Nimovay",
        }
    }

    pub fn start_url(self) -> &'static str {
        match self {
            Self::SoundCloud => "https://soundcloud.com/signin",
            Self::YouTube => {
                "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F"
            }
        }
    }

    pub fn cookie_target_url(self) -> &'static str {
        match self {
            Self::SoundCloud => "https://soundcloud.com/",
            Self::YouTube => "https://music.youtube.com/",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebLoginOutcome {
    Token(String),
    Cookie(String),
    Cancelled,
    Failed(String),
}

fn host_matches(host: &str, domain: &str) -> bool {
    host == domain
        || (host.len() > domain.len()
            && host.ends_with(domain)
            && host.as_bytes()[host.len() - domain.len() - 1] == b'.')
}

pub(crate) fn host_is_google_regional_domain(host: &str) -> bool {
    let parts: Vec<&str> = host.split('.').collect();
    let is_cc = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_lowercase());
    let n = parts.len();
    if n >= 2 && parts[n - 2] == "google" && is_cc(parts[n - 1]) {
        return true;
    }
    if n >= 3
        && parts[n - 3] == "google"
        && matches!(parts[n - 2], "com" | "co")
        && is_cc(parts[n - 1])
    {
        return true;
    }
    false
}

/// Restricts the isolated YouTube Music sign-in WebView2 window to Google and YouTube auth hosts.
pub fn is_allowed_ytm_login_nav_url(url: &Url) -> bool {
    if url.as_str() == "about:blank" {
        return true;
    }
    if url.scheme() != "https" {
        return false;
    }
    let Some(host) = url.host_str().map(|h| h.trim_end_matches('.').to_ascii_lowercase()) else {
        return false;
    };
    const ALLOWED_DOMAINS: &[&str] = &[
        "music.youtube.com",
        "youtube.com",
        "youtu.be",
        "youtube-nocookie.com",
        "accounts.google.com",
        "google.com",
        "gstatic.com",
        "googleusercontent.com",
        "googleapis.com",
        "ggpht.com",
        "gvt1.com",
        "gvt2.com",
        "recaptcha.net",
        "hcaptcha.com",
        "challenges.cloudflare.com",
        "cloudflare.com",
        "microsoftonline.com",
    ];
    ALLOWED_DOMAINS.iter().any(|d| host_matches(&host, d))
        || host_is_google_regional_domain(&host)
}

/// Restricts the optional isolated SoundCloud sign-in WebView2 window to SoundCloud + auth providers.
pub fn is_allowed_sc_login_nav_url(url: &Url) -> bool {
    if url.as_str() == "about:blank" {
        return true;
    }
    if url.scheme() != "https" {
        return false;
    }
    let Some(host) = url.host_str().map(|h| h.trim_end_matches('.').to_ascii_lowercase()) else {
        return false;
    };
    const ALLOWED_DOMAINS: &[&str] = &[
        "soundcloud.com",
        "soundcloud.cloud",
        "sndcdn.com",
        "youtube.com",
        "accounts.google.com",
        "google.com",
        "gstatic.com",
        "googleusercontent.com",
        "googleapis.com",
        "appleid.apple.com",
        "idmsa.apple.com",
        "apple.com",
        "cdn-apple.com",
        "facebook.com",
        "fbcdn.net",
        "messenger.com",
        "hcaptcha.com",
        "recaptcha.net",
        "arkoselabs.com",
        "funcaptcha.com",
        "challenges.cloudflare.com",
        "cloudflare.com",
    ];
    ALLOWED_DOMAINS.iter().any(|d| host_matches(&host, d))
        || host_is_google_regional_domain(&host)
}

pub fn is_allowed_site_nav_url(site: WebLoginSite, url: &Url) -> bool {
    match site {
        WebLoginSite::SoundCloud => is_allowed_sc_login_nav_url(url),
        WebLoginSite::YouTube => is_allowed_ytm_login_nav_url(url),
    }
}

/// Permits safe same-origin or OAuth popup requests (including empty/about:blank intermediate popups).
pub fn is_allowed_popup_uri(site: WebLoginSite, raw_uri: &str) -> bool {
    let trimmed = raw_uri.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("about:blank") {
        return true;
    }
    Url::parse(trimmed)
        .map(|parsed| is_allowed_site_nav_url(site, &parsed))
        .unwrap_or(false)
}

pub fn parse_helper_stdout_line(line: &str) -> Option<WebLoginOutcome> {
    let trimmed = line.trim();
    if let Some(tok) = trimmed.strip_prefix("token ") {
        let val = tok.trim();
        if !val.is_empty() {
            return Some(WebLoginOutcome::Token(val.to_string()));
        }
    } else if let Some(cookie) = trimmed.strip_prefix("cookie ") {
        let val = cookie.trim();
        if !val.is_empty() {
            return Some(WebLoginOutcome::Cookie(val.to_string()));
        }
    } else if trimmed == "cancelled" {
        return Some(WebLoginOutcome::Cancelled);
    } else if let Some(msg) = trimmed.strip_prefix("failed ") {
        let val = msg.trim();
        if !val.is_empty() {
            return Some(WebLoginOutcome::Failed(val.to_string()));
        }
    }
    None
}

#[derive(Debug, Clone)]
enum LoginEvent {
    PollCookies,
    PageLoaded(String),
}

fn is_valid_sc_web_token(tok: &str) -> bool {
    if crate::motly::config::normalize_oauth_token(tok).is_some() {
        return true;
    }
    let parts: Vec<&str> = tok.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
        && tok.len() >= 24
        && tok.len() <= 2048
}

fn extract_sc_cookie_token(cookies: &[(&str, &str)]) -> Option<String> {
    for (name, val) in cookies {
        if name.eq_ignore_ascii_case("oauth_token") {
            let trimmed = val.trim().trim_matches('"');
            if let Some(tok) = crate::motly::config::normalize_oauth_token(trimmed) {
                return Some(tok);
            }
            if is_valid_sc_web_token(trimmed) {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn check_site_cookies(
    site: WebLoginSite,
    webview: &wry::WebView,
    landed_ytm: bool,
) -> Result<Option<WebLoginOutcome>, String> {
    match site {
        WebLoginSite::SoundCloud => {
            let cookies = webview
                .cookies_for_url(site.cookie_target_url())
                .map_err(|e| format!("Không đọc được cookie SoundCloud: {e}"))?;
            let pairs: Vec<(&str, &str)> = cookies
                .iter()
                .map(|c| (c.name(), c.value()))
                .collect();
            if let Some(tok) = extract_sc_cookie_token(&pairs) {
                return Ok(Some(WebLoginOutcome::Token(tok)));
            }
            if let Ok(all_cookies) = webview.cookies() {
                let sc_pairs: Vec<(&str, &str)> = all_cookies
                    .iter()
                    .filter(|c| {
                        c.domain().is_none_or(|d| {
                            let d = d.trim_start_matches('.').to_ascii_lowercase();
                            d.is_empty() || host_matches(&d, "soundcloud.com")
                        })
                    })
                    .map(|c| (c.name(), c.value()))
                    .collect();
                if let Some(tok) = extract_sc_cookie_token(&sc_pairs) {
                    return Ok(Some(WebLoginOutcome::Token(tok)));
                }
            }
            Ok(None)
        }
        WebLoginSite::YouTube => {
            if !landed_ytm {
                return Ok(None);
            }
            let mut by_name: std::collections::BTreeMap<String, String> =
                std::collections::BTreeMap::new();
            let primary = webview
                .cookies_for_url(site.cookie_target_url())
                .map_err(|e| format!("Không đọc được cookie YouTube: {e}"))?;
            for c in &primary {
                if !c.name().is_empty() {
                    by_name.insert(c.name().to_string(), c.value().to_string());
                }
            }
            if let Ok(all_cookies) = webview.cookies() {
                for c in &all_cookies {
                    if c.name().is_empty() || by_name.contains_key(c.name()) {
                        continue;
                    }
                    let is_yt = c.domain().is_some_and(|d| {
                        let d = d.trim_start_matches('.').to_ascii_lowercase();
                        host_matches(&d, "youtube.com")
                    });
                    if is_yt {
                        by_name.insert(c.name().to_string(), c.value().to_string());
                    }
                }
            }
            let has_sapisid = ["SAPISID", "__Secure-1PAPISID"]
                .iter()
                .any(|k| by_name.get(*k).is_some_and(|v| !v.trim().is_empty()));
            let has_session_sid = ["SID", "__Secure-1PSID", "__Secure-3PSID", "LOGIN_INFO"]
                .iter()
                .any(|k| by_name.get(*k).is_some_and(|v| !v.trim().is_empty()));
            if !has_sapisid || !has_session_sid {
                return Ok(None);
            }
            let joined = by_name
                .into_iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; ");
            if joined.is_empty() {
                Ok(None)
            } else {
                Ok(Some(WebLoginOutcome::Cookie(joined)))
            }
        }
    }
}

fn run_child_window(site: WebLoginSite, profile_dir: PathBuf) -> Result<WebLoginOutcome, String> {
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::platform::run_return::EventLoopExtRunReturn;
    use tao::window::WindowBuilder;
    use wry::{PageLoadEvent, WebContext, WebViewBuilder};

    let _ = std::fs::create_dir_all(&profile_dir);
    let mut event_loop = EventLoopBuilder::<LoginEvent>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title(site.title())
        .with_inner_size(tao::dpi::LogicalSize::new(640.0, 760.0))
        .build(&event_loop)
        .map_err(|e| format!("Không tạo được cửa sổ đăng nhập: {e}"))?;

    let proxy_load = event_loop.create_proxy();
    let proxy_poll = event_loop.create_proxy();

    let mut context = WebContext::new(Some(profile_dir));
    let mut builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(site.start_url())
        .with_navigation_handler(move |raw| {
            Url::parse(&raw)
                .map(|parsed| is_allowed_site_nav_url(site, &parsed))
                .unwrap_or(false)
        })
        .with_new_window_req_handler(move |uri, _features| {
            if is_allowed_popup_uri(site, &uri) {
                wry::NewWindowResponse::Allow
            } else {
                wry::NewWindowResponse::Deny
            }
        })
        .with_on_page_load_handler(move |ev, url| {
            if matches!(ev, PageLoadEvent::Finished) {
                let _ = proxy_load.send_event(LoginEvent::PageLoaded(url));
            }
        });

    #[cfg(windows)]
    {
        use wry::WebViewBuilderExtWindows;
        const DEFAULT_FEATURES: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";
        let args = match site {
            WebLoginSite::SoundCloud => DEFAULT_FEATURES.to_string(),
            WebLoginSite::YouTube => format!(
                "{DEFAULT_FEATURES},DeviceBoundSessions,EnableBoundSessionCredentials"
            ),
        };
        builder = builder.with_additional_browser_args(args);
    }

    let webview = builder
        .build(&window)
        .map_err(|e| format!("Không khởi tạo được WebView2 đăng nhập: {e}"))?;

    let stop_poller = Arc::new(AtomicBool::new(false));
    let stop_flag = stop_poller.clone();
    std::thread::Builder::new()
        .name("nimovay-login-cookie-poll".into())
        .spawn(move || {
            while !stop_flag.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(500));
                if stop_flag.load(Ordering::Acquire) {
                    break;
                }
                if proxy_poll.send_event(LoginEvent::PollCookies).is_err() {
                    break;
                }
            }
        })
        .map_err(|e| format!("Không khởi chạy được bộ kiểm tra cookie: {e}"))?;

    let mut outcome = WebLoginOutcome::Cancelled;
    let mut landed_ytm = false;

    event_loop.run_return(|event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(LoginEvent::PageLoaded(url)) => {
                if site == WebLoginSite::YouTube
                    && (url.starts_with("https://music.youtube.com/")
                        || url.starts_with("https://www.youtube.com/"))
                {
                    landed_ytm = true;
                }
                match check_site_cookies(site, &webview, landed_ytm) {
                    Ok(Some(found)) => {
                        outcome = found;
                        *flow = ControlFlow::Exit;
                    }
                    Ok(None) => {}
                    Err(e) => {
                        outcome = WebLoginOutcome::Failed(e);
                        *flow = ControlFlow::Exit;
                    }
                }
            }
            Event::UserEvent(LoginEvent::PollCookies) => {
                if site == WebLoginSite::YouTube && !landed_ytm {
                    if let Ok(cur_url) = webview.url() {
                        if cur_url.starts_with("https://music.youtube.com/")
                            || cur_url.starts_with("https://www.youtube.com/")
                        {
                            landed_ytm = true;
                        }
                    }
                }
                match check_site_cookies(site, &webview, landed_ytm) {
                    Ok(Some(found)) => {
                        outcome = found;
                        *flow = ControlFlow::Exit;
                    }
                    Ok(None) => {}
                    Err(e) => {
                        outcome = WebLoginOutcome::Failed(e);
                        *flow = ControlFlow::Exit;
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                outcome = WebLoginOutcome::Cancelled;
                *flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });

    stop_poller.store(true, Ordering::Release);
    drop(webview);
    drop(window);
    Ok(outcome)
}

/// Child-process entrypoint invoked directly from `main()` before initializing the low-memory
/// WebView2 environment or single-instance process cleanup.
pub fn maybe_run_web_login_from_args() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) != Some(WEB_LOGIN_FLAG) {
        return None;
    }

    let Some(site) = args.get(2).and_then(|s| WebLoginSite::from_arg(s)) else {
        println!("failed Tham số trang đăng nhập không hợp lệ");
        let _ = std::io::stdout().flush();
        return Some(1);
    };
    let Some(profile_raw) = args.get(3).filter(|s| !s.trim().is_empty()) else {
        println!("failed Thiếu thư mục phiên đăng nhập tạm");
        let _ = std::io::stdout().flush();
        return Some(1);
    };

    let outcome = match run_child_window(site, PathBuf::from(profile_raw)) {
        Ok(o) => o,
        Err(e) => WebLoginOutcome::Failed(e),
    };

    match outcome {
        WebLoginOutcome::Token(tok) => println!("token {tok}"),
        WebLoginOutcome::Cookie(cookie) => println!("cookie {cookie}"),
        WebLoginOutcome::Cancelled => println!("cancelled"),
        WebLoginOutcome::Failed(err) => {
            let clean = err.replace(['\r', '\n'], " ");
            println!("failed {clean}");
        }
    }
    let _ = std::io::stdout().flush();
    Some(0)
}

fn cleanup_profile_dir_retry(dir: &Path) {
    for attempt in 0..8 {
        match std::fs::remove_dir_all(dir) {
            Ok(()) => return,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(_) if attempt < 7 => std::thread::sleep(Duration::from_millis(250)),
            Err(_) => return,
        }
    }
}

/// Spawns an isolated ephemeral login subprocess using the current binary and waits asynchronously
/// for completion, cancellation, or timeout. Cleans up the temporary profile directory afterward.
pub async fn spawn_web_login_helper(
    site: WebLoginSite,
    cancel: Arc<AtomicBool>,
    timeout_secs: u64,
) -> Result<WebLoginOutcome, String> {
    let rand_bytes = crate::csprng_bytes(8)?;
    let hex: String = rand_bytes.iter().map(|b| format!("{b:02x}")).collect();
    let profile_dir = std::env::temp_dir().join(format!(
        "nimovay-login-{}-{}-{}",
        site.as_str(),
        std::process::id(),
        hex
    ));

    let exe = std::env::current_exe()
        .map_err(|e| format!("Không tìm thấy tệp thực thi Nimovay: {e}"))?;

    let mut child = std::process::Command::new(exe)
        .arg(WEB_LOGIN_FLAG)
        .arg(site.as_str())
        .arg(&profile_dir)
        .env_remove("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS")
        .env_remove("WEBVIEW2_DEFAULT_BACKGROUND_COLOR")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Không mở được cửa sổ đăng nhập {}: {e}", site.as_str()))?;

    let stdout_handle = child.stdout.take().map(|mut pipe| {
        std::thread::spawn(move || {
            use std::io::Read;
            let mut raw_out = String::new();
            let _ = pipe.read_to_string(&mut raw_out);
            raw_out
        })
    });
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);

    let result = loop {
        if cancel.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            if let Some(h) = stdout_handle {
                let _ = h.join();
            }
            break Ok(WebLoginOutcome::Cancelled);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            if let Some(h) = stdout_handle {
                let _ = h.join();
            }
            break Err(format!(
                "Hết thời gian chờ đăng nhập {} ({} giây)",
                match site {
                    WebLoginSite::SoundCloud => "SoundCloud",
                    WebLoginSite::YouTube => "YouTube Music",
                },
                timeout_secs
            ));
        }

        match child.try_wait() {
            Ok(Some(_status)) => {
                let raw_out = stdout_handle
                    .and_then(|h| h.join().ok())
                    .unwrap_or_default();
                let parsed = raw_out
                    .lines()
                    .rev()
                    .find_map(parse_helper_stdout_line)
                    .unwrap_or(WebLoginOutcome::Cancelled);
                break Ok(parsed);
            }
            Ok(None) => tokio::time::sleep(Duration::from_millis(150)).await,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                if let Some(h) = stdout_handle {
                    let _ = h.join();
                }
                break Err(format!("Cửa sổ đăng nhập gặp lỗi: {e}"));
            }
        }
    };

    std::thread::spawn(move || cleanup_profile_dir_retry(&profile_dir));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_ytm_login_nav_url_enforces_https_and_identity_hosts() {
        assert!(is_allowed_ytm_login_nav_url(
            &Url::parse("https://accounts.google.com/ServiceLogin?service=youtube").unwrap()
        ));
        assert!(is_allowed_ytm_login_nav_url(
            &Url::parse("https://music.youtube.com/").unwrap()
        ));
        assert!(is_allowed_ytm_login_nav_url(
            &Url::parse("https://accounts.youtube.com/accounts/SetSID").unwrap()
        ));
        assert!(is_allowed_ytm_login_nav_url(
            &Url::parse("https://accounts.google.com.vn/accounts/SetSID").unwrap()
        ));
        assert!(is_allowed_ytm_login_nav_url(
            &Url::parse("about:blank").unwrap()
        ));
        assert!(!is_allowed_ytm_login_nav_url(
            &Url::parse("https://evil.google.com.evil.test/").unwrap()
        ));
        assert!(!is_allowed_ytm_login_nav_url(
            &Url::parse("http://music.youtube.com/").unwrap()
        ));
        assert!(!is_allowed_ytm_login_nav_url(
            &Url::parse("https://evil.example.com/phish").unwrap()
        ));
        assert!(!is_allowed_ytm_login_nav_url(
            &Url::parse("file:///C:/secret.txt").unwrap()
        ));
    }

    #[test]
    fn allowed_popup_uri_permits_blank_and_known_auth_hosts_only() {
        assert!(is_allowed_popup_uri(WebLoginSite::SoundCloud, ""));
        assert!(is_allowed_popup_uri(WebLoginSite::SoundCloud, "about:blank"));
        assert!(is_allowed_popup_uri(
            WebLoginSite::SoundCloud,
            "https://accounts.google.com/o/oauth2/v2/auth"
        ));
        assert!(is_allowed_popup_uri(
            WebLoginSite::SoundCloud,
            "https://appleid.apple.com/auth/authorize"
        ));
        assert!(is_allowed_popup_uri(
            WebLoginSite::SoundCloud,
            "https://www.facebook.com/login.php"
        ));
        assert!(!is_allowed_popup_uri(
            WebLoginSite::SoundCloud,
            "https://evil.example.org/popup"
        ));
        assert!(!is_allowed_popup_uri(
            WebLoginSite::YouTube,
            "javascript:alert(1)"
        ));
    }

    #[test]
    fn parse_helper_stdout_line_parses_all_outcomes() {
        assert_eq!(
            parse_helper_stdout_line("token 2-123-456-abcdef\r\n"),
            Some(WebLoginOutcome::Token("2-123-456-abcdef".into()))
        );
        assert_eq!(
            parse_helper_stdout_line("cookie SAPISID=abc; SID=xyz\n"),
            Some(WebLoginOutcome::Cookie("SAPISID=abc; SID=xyz".into()))
        );
        assert_eq!(
            parse_helper_stdout_line("cancelled"),
            Some(WebLoginOutcome::Cancelled)
        );
        assert_eq!(
            parse_helper_stdout_line("failed WebView2 crashed"),
            Some(WebLoginOutcome::Failed("WebView2 crashed".into()))
        );
        assert_eq!(parse_helper_stdout_line(""), None);
    }
}
