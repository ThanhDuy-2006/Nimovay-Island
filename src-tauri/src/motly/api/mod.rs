pub mod auth;
pub mod catalog;
pub mod hls_crypto;
pub mod oauth_login;
pub mod oauth_stream;
pub mod stream;
pub mod users;

use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_TYPE, ORIGIN, REFERER, USER_AGENT};
use reqwest::{Client, Method, StatusCode};
use serde::de::DeserializeOwned;
use std::net::IpAddr;
use tokio::sync::{Mutex, RwLock};
use url::Url;

use crate::motly::config::{normalize_oauth_api_host, normalize_oauth_token};

pub const SC_BASE_URL: &str = "https://soundcloud.com";
pub const SC_API_V2: &str = "https://api-v2.soundcloud.com";
pub const MOTLY_AUTH_API_HOST: &str = "https://motlysuana.org";
pub const FALLBACK_OAUTH_API_HOSTS: &[&str] = &[
    "https://api.scdinternal.site",
    "https://api.scnative.space",
];
pub const SC_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

const CLIENT_ID_MIN_REFRESH: Duration = Duration::from_secs(30);

/// Resolves the strict OAuth API host list for an active session so credentials from
/// `motlysuana.org` are never sent to fallback third-party hosts (and vice versa).
pub fn resolve_session_hosts(pinned_host: Option<&str>) -> &'static [&'static str] {
    match pinned_host.and_then(normalize_oauth_api_host).as_deref() {
        Some(MOTLY_AUTH_API_HOST) => &[MOTLY_AUTH_API_HOST],
        Some("https://api.scnative.space") => &[
            "https://api.scnative.space",
            "https://api.scdinternal.site",
        ],
        Some("https://api.scdinternal.site") | None | Some(_) => FALLBACK_OAUTH_API_HOSTS,
    }
}

/// Direct SoundCloud API v2 client supporting both `oauth_token` (direct api-v2 non-DRM HQ)
/// and one-click `oauth_session_id` (MotlySCL OAuth Allow flow via `motlysuana.org` or backup hosts).
#[derive(Clone)]
pub struct SoundCloudClient {
    pub(crate) http: Client,
    pub(crate) media_http: Client,
    pub(crate) no_redirect_http: Client,
    pub(crate) oauth_token: Arc<RwLock<Option<String>>>,
    pub(crate) oauth_session_id: Arc<RwLock<Option<String>>>,
    pub(crate) oauth_api_host: Arc<RwLock<Option<String>>>,
    pub(crate) client_id: Arc<RwLock<Option<String>>>,
    pub(crate) user_id: Arc<RwLock<Option<u64>>>,
    pub(crate) refresh_gate: Arc<Mutex<Option<Instant>>>,
}

impl SoundCloudClient {
    pub fn new(oauth_token: Option<String>, client_id: Option<String>) -> Result<Self, String> {
        let mut default_headers = HeaderMap::new();
        default_headers.insert(USER_AGENT, HeaderValue::from_static(SC_USER_AGENT));
        default_headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/json, text/javascript, */*; q=0.01"),
        );
        default_headers.insert(ORIGIN, HeaderValue::from_static(SC_BASE_URL));
        default_headers.insert(REFERER, HeaderValue::from_static("https://soundcloud.com/"));

        let http = Client::builder()
            .default_headers(default_headers)
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 5 { return attempt.error("Too many redirects"); }
                if verify_public_https_dns(attempt.url()).is_err()
                    || attempt.previous().last().is_some_and(|old| old.host_str() != attempt.url().host_str() || old.port_or_known_default() != attempt.url().port_or_known_default())
                {
                    return attempt.stop();
                }
                attempt.follow()
            }))
            .tcp_nodelay(true)
            .pool_max_idle_per_host(4)
            .connect_timeout(Duration::from_secs(6))
            .read_timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

        let mut media_headers = HeaderMap::new();
        media_headers.insert(USER_AGENT, HeaderValue::from_static(SC_USER_AGENT));
        media_headers.insert(ACCEPT, HeaderValue::from_static("*/*"));

        let media_http = Client::builder()
            .default_headers(media_headers.clone())
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 8 {
                    return attempt.error("Too many media redirects");
                }
                if verify_public_https_dns(attempt.url()).is_err() {
                    return attempt.error("Blocked unsafe or non-public media redirect target");
                }
                attempt.follow()
            }))
            .tcp_nodelay(true)
            .pool_max_idle_per_host(8)
            .connect_timeout(Duration::from_secs(6))
            .read_timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| format!("Failed to build media HTTP client: {e}"))?;

        let no_redirect_http = Client::builder()
            .default_headers(media_headers)
            .redirect(reqwest::redirect::Policy::none())
            .tcp_nodelay(true)
            .connect_timeout(Duration::from_secs(6))
            .read_timeout(Duration::from_secs(12))
            .build()
            .map_err(|e| format!("Failed to build no-redirect HTTP client: {e}"))?;

        let clean_token = oauth_token.as_deref().and_then(normalize_oauth_token);
        let clean_cid = client_id
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty());

        Ok(Self {
            http,
            media_http,
            no_redirect_http,
            oauth_token: Arc::new(RwLock::new(clean_token)),
            oauth_session_id: Arc::new(RwLock::new(None)),
            oauth_api_host: Arc::new(RwLock::new(None)),
            client_id: Arc::new(RwLock::new(clean_cid)),
            user_id: Arc::new(RwLock::new(None)),
            refresh_gate: Arc::new(Mutex::new(None)),
        })
    }

    pub fn http_client(&self) -> Client {
        self.http.clone()
    }

    pub async fn set_oauth_token(&self, token: Option<String>) {
        let clean = token.as_deref().and_then(normalize_oauth_token);
        *self.oauth_token.write().await = clean;
        if self.oauth_token.read().await.is_none() && self.oauth_session_id.read().await.is_none() {
            *self.user_id.write().await = None;
        }
    }

    pub async fn set_oauth_session_id(&self, session_id: Option<String>) {
        let clean = session_id
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && s != "undefined" && s != "null");
        *self.oauth_session_id.write().await = clean;
        if self.oauth_token.read().await.is_none() && self.oauth_session_id.read().await.is_none() {
            *self.user_id.write().await = None;
        }
    }

    pub async fn set_oauth_api_host(&self, host: Option<String>) {
        let clean = host.as_deref().and_then(normalize_oauth_api_host);
        *self.oauth_api_host.write().await = clean;
    }

    pub(crate) async fn active_oauth_hosts(&self) -> &'static [&'static str] {
        let guard = self.oauth_api_host.read().await;
        resolve_session_hosts(guard.as_deref())
    }

    /// Best-effort server-side session revocation (`POST /auth/logout` on `motly-auth-api`).
    pub async fn logout_remote_session(
        http: Client,
        session_id: String,
        pinned_host: Option<String>,
    ) {
        for &host in resolve_session_hosts(pinned_host.as_deref()) {
            let url = format!("{host}/auth/logout");
            match http
                .post(&url)
                .header("x-session-id", &session_id)
                .timeout(Duration::from_secs(6))
                .send()
                .await
            {
                Ok(resp)
                    if resp.status().is_success()
                        || resp.status() == StatusCode::UNAUTHORIZED
                        || resp.status() == StatusCode::NOT_FOUND =>
                {
                    break;
                }
                _ => {}
            }
        }
    }

    pub async fn set_user_id(&self, id: Option<u64>) {
        *self.user_id.write().await = id;
    }

    pub async fn current_session_id(&self) -> Option<String> {
        self.oauth_session_id.read().await.clone()
    }

    pub async fn has_direct_token(&self) -> bool {
        self.oauth_token.read().await.is_some()
    }

    pub(crate) async fn oauth_token_value(&self) -> Option<String> {
        self.oauth_token.read().await.clone()
    }

    pub(crate) async fn get_or_fetch_client_id(&self) -> Result<String, String> {
        if let Some(cid) = self.client_id.read().await.clone() {
            return Ok(cid);
        }
        self.coalesced_refresh_client_id(None).await
    }

    pub(crate) async fn coalesced_refresh_client_id(
        &self,
        failed_id: Option<&str>,
    ) -> Result<String, String> {
        let mut gate = self.refresh_gate.lock().await;
        if let Some(last) = *gate {
            if let Some(cached) = self.client_id.read().await.clone() {
                if last.elapsed() < CLIENT_ID_MIN_REFRESH
                    || failed_id.is_some_and(|f| f != cached)
                {
                    return Ok(cached);
                }
            }
        }
        let cid = auth::scrape_client_id(&self.http).await?;
        *self.client_id.write().await = Some(cid.clone());
        *gate = Some(Instant::now());
        Ok(cid)
    }

    /// Sends an authenticated SoundCloud API request and automatically refreshes
    /// `client_id` once if SoundCloud rejects a stale `client_id` with 401/403.
    pub(crate) async fn api_request_json<T: DeserializeOwned>(
        &self,
        method: Method,
        url_without_cid: &str,
    ) -> Result<T, String> {
        let cid = self.get_or_fetch_client_id().await?;
        match self
            .send_json_with_cid::<T>(method.clone(), url_without_cid, &cid)
            .await
        {
            Ok(val) => Ok(val),
            Err((Some(StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN), first_err)) => {
                // Only retry if scraping yields a different client_id; otherwise the OAuth token itself is rejected.
                let new_cid = match self.coalesced_refresh_client_id(Some(&cid)).await {
                    Ok(id) if id != cid => id,
                    _ => return Err(first_err),
                };
                self.send_json_with_cid::<T>(method, url_without_cid, &new_cid)
                    .await
                    .map_err(|(_, e)| e)
            }
            Err((_, err)) => Err(err),
        }
    }

    pub(crate) async fn api_send_empty(
        &self,
        method: Method,
        url_without_cid: &str,
    ) -> Result<(), String> {
        let cid = self.get_or_fetch_client_id().await?;
        match self
            .send_empty_with_cid(method.clone(), url_without_cid, &cid)
            .await
        {
            Ok(()) => Ok(()),
            Err((Some(StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN), first_err)) => {
                let new_cid = match self.coalesced_refresh_client_id(Some(&cid)).await {
                    Ok(id) if id != cid => id,
                    _ => return Err(first_err),
                };
                self.send_empty_with_cid(method, url_without_cid, &new_cid)
                    .await
                    .map_err(|(_, e)| e)
            }
            Err((_, err)) => Err(err),
        }
    }

    async fn send_json_with_cid<T: DeserializeOwned>(
        &self,
        method: Method,
        url: &str,
        cid: &str,
    ) -> Result<T, (Option<StatusCode>, String)> {
        let full_url = append_client_id(url, cid);
        let mut req = self.http.request(method, &full_url);
        if let Some(tok) = self.oauth_token.read().await.as_deref() {
            req = req.header(AUTHORIZATION, format!("OAuth {tok}"));
        }

        let resp = req
            .send()
            .await
            .map_err(|e| (None, format!("Network error: {e}")))?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            let detail = if body.trim().is_empty() {
                format!("HTTP {status}")
            } else {
                let snippet: String = body.trim().chars().take(160).collect();
                format!("HTTP {status}: {snippet}")
            };
            return Err((Some(status), detail));
        }
        resp.json::<T>()
            .await
            .map_err(|e| (Some(status), format!("JSON decode error: {e}")))
    }

    async fn send_empty_with_cid(
        &self,
        method: Method,
        url: &str,
        cid: &str,
    ) -> Result<(), (Option<StatusCode>, String)> {
        let full_url = append_client_id(url, cid);
        let mut req = self.http.request(method, &full_url);
        if let Some(tok) = self.oauth_token.read().await.as_deref() {
            req = req.header(AUTHORIZATION, format!("OAuth {tok}"));
        }

        let resp = req
            .send()
            .await
            .map_err(|e| (None, format!("Network error: {e}")))?;
        let status = resp.status();
        if !status.is_success() {
            return Err((Some(status), format!("HTTP {status}")));
        }
        Ok(())
    }

    pub(crate) async fn scnative_request_json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<serde_json::Value>,
    ) -> Result<T, String> {
        let sid = self
            .current_session_id()
            .await
            .ok_or_else(|| "Missing OAuth session".to_string())?;
        let mut last_err = "OAuth API unreachable".to_string();

        for &host in self.active_oauth_hosts().await {
            let url = format!("{host}{path}");
            let mut req = self
                .http
                .request(method.clone(), &url)
                .header("x-session-id", &sid)
                .timeout(Duration::from_secs(12));
            if let Some(ref b) = body {
                req = req
                    .header(CONTENT_TYPE, "application/json")
                    .json(b);
            }
            match req.send().await {
                Ok(resp) if resp.status().is_success() => {
                    return resp
                        .json::<T>()
                        .await
                        .map_err(|e| format!("JSON decode error: {e}"));
                }
                Ok(resp) => {
                    let st = resp.status();
                    last_err = format!("HTTP {st}");
                    if st == StatusCode::UNAUTHORIZED || st == StatusCode::NOT_FOUND {
                        return Err(last_err);
                    }
                }
                Err(e) => {
                    last_err = format!("Network error: {e}");
                }
            }
            if method != Method::GET {
                break;
            }
        }
        Err(last_err)
    }

    pub(crate) async fn scnative_send_empty(
        &self,
        method: Method,
        path: &str,
    ) -> Result<(), String> {
        let sid = self
            .current_session_id()
            .await
            .ok_or_else(|| "Missing OAuth session".to_string())?;
        let mut last_err = "OAuth API unreachable".to_string();

        for &host in self.active_oauth_hosts().await {
            let url = format!("{host}{path}");
            match self
                .http
                .request(method.clone(), &url)
                .header("x-session-id", &sid)
                .timeout(Duration::from_secs(10))
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => return Ok(()),
                Ok(resp) => {
                    let st = resp.status();
                    last_err = format!("HTTP {st}");
                    if st == StatusCode::UNAUTHORIZED {
                        return Err(last_err);
                    }
                }
                Err(e) => last_err = format!("Network error: {e}"),
            }
            if method != Method::GET {
                break;
            }
        }
        Err(last_err)
    }
}

pub(crate) fn is_non_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || (octets[0] == 100 && (octets[1] & 0b1100_0000) == 64)
                || octets[0] == 0
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_non_public_ip(IpAddr::V4(mapped));
            }
            let seg0 = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg0 & 0xfe00) == 0xfc00
                || (seg0 & 0xffc0) == 0xfe80
        }
    }
}

pub(crate) fn is_public_ip(ip: IpAddr) -> bool {
    !is_non_public_ip(ip)
}

pub(crate) fn verify_public_https_dns(url: &Url) -> Result<(), String> {
    if !is_public_https_url(url) {
        return Err("Blocked non-public or non-HTTPS URL".to_string());
    }
    let host_raw = url
        .host_str()
        .ok_or_else(|| "Missing host in URL".to_string())?;
    let host = host_raw
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.');
    if let Ok(ip) = host.parse::<IpAddr>() {
        return if is_public_ip(ip) {
            Ok(())
        } else {
            Err("Blocked non-public literal IP".to_string())
        };
    }
    let port = url.port_or_known_default().unwrap_or(443);
    use std::net::ToSocketAddrs;
    let addrs: Vec<std::net::SocketAddr> = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("DNS resolution failed for {host}: {e}"))?
        .collect();
    if addrs.is_empty() || addrs.iter().any(|a| !is_public_ip(a.ip())) {
        return Err("Blocked DNS resolution to non-public IP".to_string());
    }
    Ok(())
}

pub(crate) fn is_public_https_url(url: &Url) -> bool {
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let Some(raw_host) = url.host_str() else {
        return false;
    };
    let host = raw_host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
    {
        return false;
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        return !is_non_public_ip(ip);
    }
    true
}

pub(crate) fn is_soundcloud_auth_url(url: &Url) -> bool {
    if !is_public_https_url(url) {
        return false;
    }
    let Some(host) = url.host_str().map(|h| h.trim_end_matches('.').to_ascii_lowercase()) else {
        return false;
    };
    host == "soundcloud.com"
        || host.ends_with(".soundcloud.com")
        || host == "soundcloud.cloud"
        || host.ends_with(".soundcloud.cloud")
}

pub(crate) fn append_client_id(url: &str, client_id: &str) -> String {
    if url.contains("client_id=") {
        return url.to_string();
    }
    let sep = if url.contains('?') { '&' } else { '?' };
    format!("{url}{sep}client_id={client_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_client_id_preserves_existing_query_and_avoids_duplication() {
        assert_eq!(
            append_client_id("https://api-v2.soundcloud.com/me", "abc"),
            "https://api-v2.soundcloud.com/me?client_id=abc"
        );
        assert_eq!(
            append_client_id("https://api-v2.soundcloud.com/search/tracks?q=lofi", "abc"),
            "https://api-v2.soundcloud.com/search/tracks?q=lofi&client_id=abc"
        );
        assert_eq!(
            append_client_id("https://api-v2.soundcloud.com/me?client_id=xyz", "abc"),
            "https://api-v2.soundcloud.com/me?client_id=xyz"
        );
    }

    #[test]
    fn resolve_session_hosts_pins_motly_strictly_and_preserves_legacy_fallback() {
        assert_eq!(
            resolve_session_hosts(Some("https://motlysuana.org")),
            &["https://motlysuana.org"]
        );
        assert_eq!(
            resolve_session_hosts(Some("https://api.scnative.space")),
            &["https://api.scnative.space", "https://api.scdinternal.site"]
        );
        assert_eq!(resolve_session_hosts(None), FALLBACK_OAUTH_API_HOSTS);
        assert_eq!(
            resolve_session_hosts(Some("https://untrusted.example.com")),
            FALLBACK_OAUTH_API_HOSTS
        );
    }

    #[test]
    fn soundcloud_auth_and_public_https_reject_suffix_bypass_and_ssrf() {
        assert!(is_soundcloud_auth_url(
            &Url::parse("https://api-v2.soundcloud.com/key").unwrap()
        ));
        assert!(is_soundcloud_auth_url(
            &Url::parse("https://playback.media-streaming.soundcloud.cloud/k").unwrap()
        ));
        assert!(!is_soundcloud_auth_url(
            &Url::parse("https://evilsoundcloud.com/key").unwrap()
        ));
        assert!(!is_soundcloud_auth_url(
            &Url::parse("http://api-v2.soundcloud.com/key").unwrap()
        ));
        assert!(!is_public_https_url(
            &Url::parse("http://127.0.0.1:8080/key").unwrap()
        ));
        assert!(!is_public_https_url(
            &Url::parse("https://169.254.169.254/latest/meta-data/").unwrap()
        ));
        assert!(!is_public_https_url(
            &Url::parse("https://192.168.1.10/admin").unwrap()
        ));
        assert!(!is_public_https_url(
            &Url::parse("https://localhost/secret").unwrap()
        ));
    }

    #[test]
    fn public_ip_classifier_and_dns_check_reject_private_and_metadata() {
        assert!(!is_public_ip("127.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("10.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("169.254.169.254".parse().unwrap()));
        assert!(!is_public_ip("100.64.0.1".parse().unwrap()));
        assert!(!is_public_ip("::1".parse().unwrap()));
        assert!(!is_public_ip("fe80::1".parse().unwrap()));
        assert!(!is_public_ip("fc00::1".parse().unwrap()));
        assert!(is_public_ip("1.1.1.1".parse().unwrap()));
        assert!(is_public_ip("2606:4700:4700::1111".parse().unwrap()));
        assert!(verify_public_https_dns(&Url::parse("https://169.254.169.254/latest").unwrap()).is_err());
        assert!(verify_public_https_dns(&Url::parse("https://1.1.1.1/").unwrap()).is_ok());
    }
}
