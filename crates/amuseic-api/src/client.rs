use crate::query::AmpQuery;
use amuseic_core::models::TrackItem;
use reqwest::{Client, Method, StatusCode};
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use thiserror::Error;
use tokio::sync::RwLock;

pub const AMP_API_BASE: &str = "https://amp-api.music.apple.com";
pub const AMP_API_EDGE_BASE: &str = "https://amp-api-edge.music.apple.com";

pub const DEFAULT_RATE_LIMIT_SECS: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmpHost {
    Default,
    Edge,
}

#[derive(Debug, Clone)]
pub struct AmpResponse {
    pub body: Value,
    pub status_code: u16,
    pub expiration_unix_ms: Option<u64>,
}

pub type TokenRenewer =
    Arc<dyn Fn() -> Pin<Box<dyn Future<Output = Option<String>> + Send>> + Send + Sync>;

pub type AmpRequestSigner =
    Arc<dyn Fn(&str, &str, &[(String, String)], &[u8]) -> Vec<(String, String)> + Send + Sync>;

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("HTTP request failed: {0}")]
    Http(String),
    #[error("bad status code {status} for {url}")]
    BadStatus {
        status: u16,
        url: String,
        body: String,
    },
    #[error("empty response body for {0}")]
    EmptyBody(String),
    #[error("failed to resolve AMP developerToken: {0}")]
    DeveloperToken(String),
}

impl From<reqwest::Error> for ApiError {
    fn from(err: reqwest::Error) -> Self {
        let url = err.url().map(ToString::to_string);
        ApiError::Http(http_error_detail(&err, url.as_deref()))
    }
}

pub fn http_error_detail(err: &reqwest::Error, url: Option<&str>) -> String {
    let mut detail = err.to_string();
    if err.url().is_none()
        && let Some(u) = url.filter(|u| !u.is_empty())
    {
        detail.push_str(&format!(" for url ({u})"));
    }
    let mut causes: Vec<String> = Vec::new();
    let mut src = std::error::Error::source(err);
    while let Some(cause) = src {
        causes.push(cause.to_string());
        src = std::error::Error::source(cause);
    }
    if !causes.is_empty() {
        detail.push_str(&format!(" ({})", causes.join(": ")));
    }
    detail
}

fn is_retryable_http(err: &reqwest::Error) -> bool {
    !err.is_timeout() && (err.is_connect() || err.is_request() || err.is_decode())
}

#[derive(Debug, Clone)]
struct CachedAmpResponse {
    response: AmpResponse,
    expires_at: Instant,
    last_accessed: Instant,
    approx_bytes: usize,
    is_user_scoped: bool,
}

const MAX_CACHE_ENTRIES: usize = 128;
const MAX_CACHE_BYTES: usize = 16 * 1024 * 1024;

struct LibrarySongSnapshot {
    lang: String,
    sort: Option<String>,
    tracks: Arc<Vec<TrackItem>>,
    expires_at: Instant,
}

#[derive(Default)]
struct LibrarySongSnapshotState {
    snapshot: Option<LibrarySongSnapshot>,
    generation: u64,
}

fn approx_json_bytes(val: &Value) -> usize {
    match val {
        Value::Null | Value::Bool(_) => 8,
        Value::Number(_) => 16,
        Value::String(s) => 24 + s.capacity(),
        Value::Array(arr) => 24 + arr.iter().map(approx_json_bytes).sum::<usize>(),
        Value::Object(map) => {
            48 + map
                .iter()
                .map(|(k, v)| 24 + k.capacity() + approx_json_bytes(v))
                .sum::<usize>()
        }
    }
}

#[derive(Clone)]
pub struct AmpClient {
    http: Client,
    base_url: String,
    edge_base_url: String,
    dev_token: Arc<RwLock<Option<String>>>,
    user_token: Arc<RwLock<Option<String>>>,
    dev_token_fetch: Arc<tokio::sync::Mutex<()>>,
    rate_limit_until: Arc<RwLock<Option<Instant>>>,
    user_token_renewer: Arc<RwLock<Option<TokenRenewer>>>,
    dev_token_renewer: Arc<RwLock<Option<TokenRenewer>>>,
    request_signer: Arc<RwLock<Option<AmpRequestSigner>>>,
    cache: Arc<RwLock<HashMap<String, CachedAmpResponse>>>,
    library_songs: Arc<RwLock<LibrarySongSnapshotState>>,
    library_songs_load_lock: Arc<tokio::sync::Mutex<()>>,
}

impl AmpClient {
    pub fn new() -> Result<Self, ApiError> {
        Self::with_bases(AMP_API_BASE, AMP_API_EDGE_BASE)
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Result<Self, ApiError> {
        let base = base_url.into();
        let edge = if base.trim_end_matches('/') == AMP_API_BASE {
            AMP_API_EDGE_BASE.to_owned()
        } else {
            base.clone()
        };
        Self::with_bases(base, edge)
    }

    pub fn with_bases(
        base_url: impl Into<String>,
        edge_base_url: impl Into<String>,
    ) -> Result<Self, ApiError> {
        let http = Client::builder()
            .cookie_store(true)
            .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15")
            .connect_timeout(Duration::from_secs(10))
            // The developer-token bootstrap downloads ~5.7 MB from
            // music.apple.com (HTML + JS bundle), which needs far more than a
            // tight total budget on a slow link; when it fires mid-read the
            // failure surfaces as an opaque "error decoding response body".
            .timeout(Duration::from_secs(60))
            .build()?;
        Ok(Self {
            http,
            base_url: base_url.into().trim_end_matches('/').to_owned(),
            edge_base_url: edge_base_url.into().trim_end_matches('/').to_owned(),
            dev_token: Arc::new(RwLock::new(None)),
            user_token: Arc::new(RwLock::new(None)),
            dev_token_fetch: Arc::new(tokio::sync::Mutex::new(())),
            rate_limit_until: Arc::new(RwLock::new(None)),
            user_token_renewer: Arc::new(RwLock::new(None)),
            dev_token_renewer: Arc::new(RwLock::new(None)),
            request_signer: Arc::new(RwLock::new(None)),
            cache: Arc::new(RwLock::new(HashMap::new())),
            library_songs: Arc::new(RwLock::new(LibrarySongSnapshotState::default())),
            library_songs_load_lock: Arc::new(tokio::sync::Mutex::new(())),
        })
    }

    pub fn http(&self) -> &Client {
        &self.http
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn edge_base_url(&self) -> &str {
        &self.edge_base_url
    }

    pub async fn set_developer_token(&self, token: Option<String>) {
        *self.dev_token.write().await = token;
    }

    pub async fn set_user_token(&self, token: Option<String>) {
        *self.user_token.write().await = token.filter(|t| !t.trim().is_empty());
        self.clear_cache().await;
    }

    async fn set_renewed_user_token(&self, token: String) {
        *self.user_token.write().await = Some(token);
    }

    pub async fn clear_cache(&self) {
        self.cache.write().await.clear();
        self.invalidate_library_song_snapshot().await;
    }

    pub async fn invalidate_cache_containing(&self, needle: &str) {
        self.cache.write().await.retain(|k, _| !k.contains(needle));
        if needle.contains("/v1/me/library") {
            self.invalidate_library_song_snapshot().await;
        }
    }

    async fn invalidate_user_cache(&self) {
        self.cache.write().await.retain(|_, v| !v.is_user_scoped);
        self.invalidate_library_song_snapshot().await;
    }

    async fn invalidate_library_song_snapshot(&self) {
        let mut guard = self.library_songs.write().await;
        guard.snapshot = None;
        guard.generation = guard.generation.wrapping_add(1);
    }

    pub async fn cached_library_song_snapshot(
        &self,
        lang: &str,
        sort: Option<&str>,
    ) -> Option<Arc<Vec<TrackItem>>> {
        let now = Instant::now();
        let guard = self.library_songs.read().await;
        let snapshot = guard.snapshot.as_ref()?;
        if snapshot.lang == lang && snapshot.sort.as_deref() == sort && snapshot.expires_at > now {
            Some(Arc::clone(&snapshot.tracks))
        } else {
            None
        }
    }

    pub async fn library_song_snapshot_status(&self) -> Option<(usize, u64, u64)> {
        let guard = self.library_songs.read().await;
        let snapshot = guard.snapshot.as_ref()?;
        let remaining = snapshot
            .expires_at
            .saturating_duration_since(Instant::now())
            .as_secs();
        Some((snapshot.tracks.len(), guard.generation, remaining))
    }

    pub(crate) fn library_songs_load_lock(&self) -> Arc<tokio::sync::Mutex<()>> {
        self.library_songs_load_lock.clone()
    }

    pub(crate) async fn library_song_snapshot_generation(&self) -> u64 {
        self.library_songs.read().await.generation
    }

    pub(crate) async fn finish_library_song_snapshot(
        &self,
        generation: u64,
        lang: &str,
        sort: Option<&str>,
        tracks: Arc<Vec<TrackItem>>,
        expires_at: Option<Instant>,
    ) -> Result<(), ApiError> {
        let mut guard = self.library_songs.write().await;
        if guard.generation != generation {
            return Err(ApiError::Http(
                "library songs load superseded by account change".into(),
            ));
        }
        let Some(expires_at) = expires_at.filter(|expiry| *expiry > Instant::now()) else {
            return Ok(());
        };
        guard.snapshot = Some(LibrarySongSnapshot {
            lang: lang.to_owned(),
            sort: sort.map(str::to_owned),
            tracks,
            expires_at,
        });
        Ok(())
    }

    /// Installs a snapshot loaded from disk so views can serve immediately while a refresh runs.
    pub async fn install_library_song_snapshot(
        &self,
        lang: &str,
        sort: Option<&str>,
        tracks: Arc<Vec<TrackItem>>,
        expires_at: Instant,
    ) {
        let mut guard = self.library_songs.write().await;
        guard.snapshot = Some(LibrarySongSnapshot {
            lang: lang.to_owned(),
            sort: sort.map(str::to_owned),
            tracks,
            expires_at,
        });
    }

    pub async fn set_user_token_renewer(&self, renewer: Option<TokenRenewer>) {
        *self.user_token_renewer.write().await = renewer;
    }

    pub async fn set_request_signer(&self, signer: Option<AmpRequestSigner>) {
        *self.request_signer.write().await = signer;
    }

    #[cfg(test)]
    async fn set_dev_token_renewer(&self, renewer: Option<TokenRenewer>) {
        *self.dev_token_renewer.write().await = renewer;
    }

    pub async fn user_token(&self) -> Option<String> {
        self.user_token.read().await.clone()
    }

    pub async fn has_user_token(&self) -> bool {
        self.user_token
            .read()
            .await
            .as_ref()
            .is_some_and(|t| !t.is_empty())
    }

    pub async fn developer_token(&self, force_refresh: bool) -> Result<String, ApiError> {
        if !force_refresh {
            if let Some(tok) = self.dev_token.read().await.as_ref() {
                return Ok(tok.clone());
            }
            if let Ok(env_tok) = std::env::var("AMUSEIC_DEVELOPER_TOKEN")
                && !env_tok.trim().is_empty()
            {
                let tok = env_tok.trim().to_owned();
                *self.dev_token.write().await = Some(tok.clone());
                return Ok(tok);
            }
            if let Some(cached) = read_cached_dev_token() {
                *self.dev_token.write().await = Some(cached.clone());
                return Ok(cached);
            }
        }

        // Single-flight the scrape: a page load racing the sign-in flow (or
        // several concurrent 401 retries) would otherwise each download the
        // multi-megabyte music.apple.com bundle, and the slowest copy is the
        // one most likely to blow the request deadline.
        let _fetch_guard = self.dev_token_fetch.lock().await;
        if !force_refresh {
            if let Some(tok) = self.dev_token.read().await.as_ref() {
                return Ok(tok.clone());
            }
            if let Some(cached) = read_cached_dev_token() {
                *self.dev_token.write().await = Some(cached.clone());
                return Ok(cached);
            }
        }

        let extracted = self.fetch_developer_token_from_web().await?;
        write_cached_dev_token(&extracted);
        *self.dev_token.write().await = Some(extracted.clone());
        Ok(extracted)
    }

    async fn fetch_developer_token_from_web(&self) -> Result<String, ApiError> {
        let html = self
            .http
            .get("https://music.apple.com/us/new")
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;

        let js_path = find_index_asset_path(&html).ok_or_else(|| {
            ApiError::DeveloperToken("could not locate /assets/index~*.js in HTML".into())
        })?;
        let js_url = if js_path.starts_with("http") {
            js_path
        } else {
            format!("https://music.apple.com{js_path}")
        };

        let js = self
            .http
            .get(&js_url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;

        extract_jwt_from_js(&js).ok_or_else(|| {
            ApiError::DeveloperToken("could not locate ES256 developerToken JWT in bundle".into())
        })
    }

    fn build_url(&self, host: AmpHost, path_or_url: &str, query: &AmpQuery) -> String {
        let base = if path_or_url.starts_with("http://") || path_or_url.starts_with("https://") {
            path_or_url.to_owned()
        } else {
            let root = match host {
                AmpHost::Default => &self.base_url,
                AmpHost::Edge => &self.edge_base_url,
            };
            let norm_path = if path_or_url.starts_with('/') {
                path_or_url.to_owned()
            } else {
                format!("/{path_or_url}")
            };
            format!("{root}{norm_path}")
        };
        let qs = query.encode();
        if qs.is_empty() {
            base
        } else if let Some((_, existing_qs)) = base.split_once('?') {
            let existing_keys: std::collections::HashSet<&str> = existing_qs
                .split('&')
                .filter_map(|pair| pair.split_once('=').map(|(k, _)| k))
                .collect();
            let filtered: Vec<&str> = qs
                .split('&')
                .filter(|pair| {
                    let key = pair.split_once('=').map(|(k, _)| k).unwrap_or(pair);
                    !existing_keys.contains(key)
                })
                .collect();
            if filtered.is_empty() {
                base
            } else {
                format!("{base}&{}", filtered.join("&"))
            }
        } else {
            format!("{base}?{qs}")
        }
    }

    pub async fn request_raw(
        &self,
        method: Method,
        path_or_url: &str,
        query: &AmpQuery,
        body: Option<String>,
    ) -> Result<(StatusCode, String, String), ApiError> {
        let (status, body_text, url, _exp) = self
            .request_raw_on_host(AmpHost::Default, method, path_or_url, query, body)
            .await?;
        Ok((status, body_text, url))
    }

    pub async fn request_raw_on_host(
        &self,
        host: AmpHost,
        method: Method,
        path_or_url: &str,
        query: &AmpQuery,
        body: Option<String>,
    ) -> Result<(StatusCode, String, String, Option<u64>), ApiError> {
        let url = self.build_url(host, path_or_url, query);
        let mut refreshed_dev_token = false;
        let mut refreshed_user_token = false;

        for attempt in 0..3u32 {
            // Fail fast instead of blocking UI threads when remaining rate-limit cooldown > 5s.
            if let Some(until) = *self.rate_limit_until.read().await {
                let now = Instant::now();
                if until > now {
                    let rem = until - now;
                    if rem > Duration::from_secs(5) {
                        return Err(ApiError::BadStatus {
                            status: 429,
                            url,
                            body: format!(
                                "rate-limited cooldown active ({}s remaining)",
                                rem.as_secs()
                            ),
                        });
                    }
                    tokio::time::sleep(rem).await;
                }
            }

            let dev_tok = self.developer_token(false).await?;
            let auth_header = format!("Bearer {dev_tok}");
            let mut req_headers: Vec<(String, String)> = vec![
                ("Authorization".into(), auth_header),
                ("Origin".into(), "https://music.apple.com".into()),
                ("Referer".into(), "https://music.apple.com/".into()),
                ("Accept".into(), "application/json".into()),
            ];
            if let Some(lang) = query.language() {
                req_headers.push(("Accept-Language".into(), lang.to_owned()));
            }

            let has_ut = {
                let ut_guard = self.user_token.read().await;
                if let Some(ut) = ut_guard.as_ref() {
                    req_headers.push(("Media-User-Token".into(), ut.clone()));
                    true
                } else {
                    false
                }
            };
            if body.is_some() || matches!(method, Method::POST | Method::PUT | Method::PATCH) {
                req_headers.push(("Content-Type".into(), "application/json".into()));
            }

            let needs_signing = url.contains("/v1/me/social/") || url.contains("/v1/social/");
            if needs_signing && let Some(signer) = self.request_signer.read().await.clone() {
                let method_str = method.as_str().to_owned();
                let url_clone = url.clone();
                let hdrs_clone = req_headers.clone();
                let body_bytes = body.as_deref().map(str::as_bytes).unwrap_or(&[]).to_vec();
                if let Ok(extra) = tokio::task::spawn_blocking(move || {
                    (signer)(&method_str, &url_clone, &hdrs_clone, &body_bytes)
                })
                .await
                {
                    req_headers.extend(extra);
                }
            }

            let mut req = self.http.request(method.clone(), &url);
            for (k, v) in &req_headers {
                req = req.header(k.as_str(), v.as_str());
            }
            if let Some(ref payload) = body {
                req = req.body(payload.clone());
            } else if matches!(method, Method::POST | Method::PUT | Method::PATCH) {
                req = req.body(String::new());
            }

            // Connection resets and mid-read body failures are transient; GETs
            // are idempotent, so give them one more try before surfacing the
            // error to the caller.
            let resp = match req.send().await {
                Ok(resp) => resp,
                Err(err) if method == Method::GET && attempt < 2 && is_retryable_http(&err) => {
                    tokio::time::sleep(Duration::from_millis(300 * u64::from(attempt + 1))).await;
                    continue;
                }
                Err(err) => return Err(ApiError::Http(http_error_detail(&err, Some(&url)))),
            };
            let status = resp.status();

            if status == StatusCode::UNAUTHORIZED {
                if has_ut && !refreshed_user_token {
                    refreshed_user_token = true;
                    let renewer = self.user_token_renewer.read().await.clone();
                    if let Some(renew_fn) = renewer
                        && let Some(new_ut) = (renew_fn)().await
                    {
                        self.set_renewed_user_token(new_ut).await;
                        continue;
                    }
                }
                if !refreshed_dev_token && self.base_url == AMP_API_BASE {
                    refreshed_dev_token = true;
                    let _ = self.developer_token(true).await;
                    continue;
                }
                if !refreshed_dev_token
                    && let Some(renew_fn) = self.dev_token_renewer.read().await.clone()
                {
                    refreshed_dev_token = true;
                    if let Some(new_dev) = (renew_fn)().await {
                        self.set_developer_token(Some(new_dev)).await;
                        continue;
                    }
                }
            }

            if status == StatusCode::TOO_MANY_REQUESTS {
                let now_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                let wait_secs = resp
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| parse_retry_after_secs(s, now_ms))
                    .unwrap_or(DEFAULT_RATE_LIMIT_SECS);
                let cooldown = Duration::from_secs(wait_secs);
                *self.rate_limit_until.write().await = Some(Instant::now() + cooldown);
                if wait_secs <= 5 && attempt < 2 {
                    tokio::time::sleep(cooldown).await;
                    continue;
                }
                let body_text = resp.text().await.unwrap_or_default();
                return Ok((status, body_text, url, None));
            }

            // Apple sometimes omits Cache-Control on library song pages. Give
            // those a short default expiry so the complete-library snapshot can
            // reuse them; an explicit header (no-store, max-age=0, ...) wins.
            let mut expiration_ms = compute_expiration_unix_ms(resp.headers());
            if method == Method::GET
                && !resp.headers().contains_key("cache-control")
                && resp.url().path() == "/v1/me/library/songs"
            {
                let now_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                expiration_ms = Some(now_ms.saturating_add(60_000));
            }
            let body_text = match resp.text().await {
                Ok(text) => text,
                Err(err) if method == Method::GET && attempt < 2 && is_retryable_http(&err) => {
                    tokio::time::sleep(Duration::from_millis(300 * u64::from(attempt + 1))).await;
                    continue;
                }
                Err(err) => return Err(ApiError::Http(http_error_detail(&err, Some(&url)))),
            };
            if !status.is_success() {
                let is_expected_404 = status == StatusCode::NOT_FOUND
                    && (url.contains("/v1/me/ratings/")
                        || url.contains("/syllable-lyrics")
                        || url.contains("/lyrics?")
                        || url.contains("/audio-analysis"));
                if !is_expected_404 {
                    let preview: String = body_text.chars().take(300).collect();
                    eprintln!(
                        "[amuseic-api] ERROR {} {} -> HTTP {}: {}",
                        method,
                        url,
                        status.as_u16(),
                        preview
                    );
                }
            }
            return Ok((status, body_text, url, expiration_ms));
        }

        Err(ApiError::BadStatus {
            status: 429,
            url,
            body: "rate limited after retries".into(),
        })
    }

    async fn send_json_on_host(
        &self,
        host: AmpHost,
        method: Method,
        path: &str,
        query: &AmpQuery,
        body: Option<String>,
        allow_empty_ok: bool,
    ) -> Result<AmpResponse, ApiError> {
        let (status, body_text, url, expiration_unix_ms) = self
            .request_raw_on_host(host, method, path, query, body)
            .await?;
        if !status.is_success() {
            return Err(ApiError::BadStatus {
                status: status.as_u16(),
                url,
                body: body_text,
            });
        }
        if body_text.trim().is_empty() {
            if allow_empty_ok {
                return Ok(AmpResponse {
                    body: Value::Null,
                    status_code: status.as_u16(),
                    expiration_unix_ms,
                });
            }
            return Err(ApiError::EmptyBody(url));
        }
        let json: Value = serde_json::from_str(&body_text)
            .map_err(|e| ApiError::DeveloperToken(format!("JSON parse error: {e}")))?;
        Ok(AmpResponse {
            body: json,
            status_code: status.as_u16(),
            expiration_unix_ms,
        })
    }

    fn cache_ttl_for_path(path: &str, expiration_unix_ms: Option<u64>) -> Option<Duration> {
        // Never cache live polling / mutation-adjacent endpoints
        if path.contains("/pins")
            || path.contains("/next-tracks")
            || path.contains("/ratings")
            || path.contains("/account")
            || path.contains("/import")
        {
            return None;
        }
        if let Some(exp_ms) = expiration_unix_ms {
            let now_ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            if exp_ms > now_ms {
                let secs = ((exp_ms - now_ms) / 1000).clamp(10, 1800);
                return Some(Duration::from_secs(secs));
            }
        }
        None
    }

    pub async fn get_json(&self, path: &str, query: &AmpQuery) -> Result<Value, ApiError> {
        Ok(self
            .get_json_with_meta(AmpHost::Default, path, query)
            .await?
            .body)
    }

    pub async fn get_json_no_cache(&self, path: &str, query: &AmpQuery) -> Result<Value, ApiError> {
        Ok(self
            .get_json_with_meta_no_cache(AmpHost::Default, path, query)
            .await?
            .body)
    }

    pub async fn get_json_with_meta_no_cache(
        &self,
        host: AmpHost,
        path: &str,
        query: &AmpQuery,
    ) -> Result<AmpResponse, ApiError> {
        self.send_json_on_host(host, Method::GET, path, query, None, false)
            .await
    }

    pub async fn get_edge_json(&self, path: &str, query: &AmpQuery) -> Result<Value, ApiError> {
        Ok(self
            .get_json_with_meta(AmpHost::Edge, path, query)
            .await?
            .body)
    }

    pub async fn get_json_with_meta(
        &self,
        host: AmpHost,
        path: &str,
        query: &AmpQuery,
    ) -> Result<AmpResponse, ApiError> {
        let is_user_scoped = path.starts_with("/v1/me/") || self.has_user_token().await;
        let cache_key = format!(
            "{:?}|{}|{}|{}",
            host,
            path,
            query.encode(),
            if is_user_scoped { "u" } else { "a" }
        );

        let now = Instant::now();
        if let Some(hit) = {
            let mut guard = self.cache.write().await;
            if let Some(entry) = guard.get_mut(&cache_key) {
                if entry.expires_at > now {
                    entry.last_accessed = now;
                    Some(entry.response.clone())
                } else {
                    guard.remove(&cache_key);
                    None
                }
            } else {
                None
            }
        } {
            return Ok(hit);
        }

        let resp = self
            .send_json_on_host(host, Method::GET, path, query, None, false)
            .await?;

        if let Some(ttl) = Self::cache_ttl_for_path(path, resp.expiration_unix_ms) {
            let entry_bytes = cache_key.len() + approx_json_bytes(&resp.body);
            if entry_bytes <= MAX_CACHE_BYTES {
                let mut guard = self.cache.write().await;
                guard.remove(&cache_key);
                guard.retain(|_, v| v.expires_at > now);
                let mut total_bytes: usize = guard.values().map(|v| v.approx_bytes).sum();
                while guard.len() >= MAX_CACHE_ENTRIES
                    || total_bytes + entry_bytes > MAX_CACHE_BYTES
                {
                    if let Some(lru_k) = guard
                        .iter()
                        .min_by_key(|(_, v)| v.last_accessed)
                        .map(|(k, _)| k.clone())
                    {
                        if let Some(removed) = guard.remove(&lru_k) {
                            total_bytes = total_bytes.saturating_sub(removed.approx_bytes);
                        }
                    } else {
                        break;
                    }
                }
                guard.insert(
                    cache_key,
                    CachedAmpResponse {
                        response: resp.clone(),
                        expires_at: now + ttl,
                        last_accessed: now,
                        approx_bytes: entry_bytes,
                        is_user_scoped,
                    },
                );
            }
        }

        Ok(resp)
    }

    pub async fn post_json(
        &self,
        path: &str,
        query: &AmpQuery,
        body: Option<Value>,
    ) -> Result<Value, ApiError> {
        let body_str = body.map(|v| v.to_string());
        let res = self
            .send_json_on_host(AmpHost::Default, Method::POST, path, query, body_str, true)
            .await?
            .body;
        self.invalidate_user_cache().await;
        Ok(res)
    }

    pub async fn put_json(
        &self,
        path: &str,
        query: &AmpQuery,
        body: Option<Value>,
    ) -> Result<Value, ApiError> {
        let body_str = body.map(|v| v.to_string());
        let res = self
            .send_json_on_host(AmpHost::Default, Method::PUT, path, query, body_str, true)
            .await?
            .body;
        self.invalidate_user_cache().await;
        Ok(res)
    }

    pub async fn patch_json(
        &self,
        path: &str,
        query: &AmpQuery,
        body: Option<Value>,
    ) -> Result<Value, ApiError> {
        let body_str = body.map(|v| v.to_string());
        let res = self
            .send_json_on_host(AmpHost::Default, Method::PATCH, path, query, body_str, true)
            .await?
            .body;
        self.invalidate_user_cache().await;
        Ok(res)
    }

    pub async fn delete_json(&self, path: &str, query: &AmpQuery) -> Result<Value, ApiError> {
        let res = self
            .send_json_on_host(AmpHost::Default, Method::DELETE, path, query, None, true)
            .await?
            .body;
        self.invalidate_user_cache().await;
        Ok(res)
    }

    pub async fn delete_json_with_body(
        &self,
        path: &str,
        query: &AmpQuery,
        body: Value,
    ) -> Result<Value, ApiError> {
        let res = self
            .send_json_on_host(
                AmpHost::Default,
                Method::DELETE,
                path,
                query,
                Some(body.to_string()),
                true,
            )
            .await?
            .body;
        self.invalidate_user_cache().await;
        Ok(res)
    }
}

pub fn compute_expiration_unix_ms(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    let cc = headers.get("cache-control")?.to_str().ok()?;
    let max_age_secs = cc.split(',').find_map(|part| {
        let p = part.trim().to_ascii_lowercase();
        p.strip_prefix("max-age=")?.trim().parse::<u64>().ok()
    })?;
    let base_ms = headers
        .get("date")
        .and_then(|v| v.to_str().ok())
        .and_then(parse_http_date_ms)
        .or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .ok()
                .map(|d| d.as_millis() as u64)
        })?;
    Some(base_ms.saturating_add(max_age_secs.saturating_mul(1000)))
}

fn parse_http_date_ms(s: &str) -> Option<u64> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() < 5 {
        return None;
    }
    let day: i64 = parts[1].parse().ok()?;
    let month: i64 = match parts[2] {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    let year: i64 = parts[3].parse().ok()?;
    let mut hms = parts[4].split(':');
    let hour: i64 = hms.next()?.parse().ok()?;
    let min: i64 = hms.next()?.parse().ok()?;
    let sec: i64 = hms.next()?.parse().ok()?;
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let total_secs = days * 86400 + hour * 3600 + min * 60 + sec;
    if total_secs < 0 {
        return None;
    }
    Some((total_secs as u64).saturating_mul(1000))
}

fn parse_retry_after_secs(s: &str, now_ms: u64) -> Option<u64> {
    let trimmed = s.trim();
    if let Ok(secs) = trimmed.parse::<u64>() {
        return Some(secs);
    }
    let target_ms = parse_http_date_ms(trimmed)?;
    Some(target_ms.saturating_sub(now_ms).div_ceil(1000))
}

fn find_index_asset_path(html: &str) -> Option<String> {
    let marker = "/assets/index~";
    let start = html.find(marker)?;
    let rest = &html[start..];
    let end = rest.find(".js")? + 3;
    Some(rest[..end].to_owned())
}

fn extract_jwt_from_js(js: &str) -> Option<String> {
    let mut search_from = 0;
    while let Some(rel) = js[search_from..].find("eyJ") {
        let start = search_from + rel;
        let slice = &js[start..];
        let end = slice
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.'))
            .unwrap_or(slice.len());
        let candidate = &slice[..end];
        let parts: Vec<&str> = candidate.split('.').collect();
        if parts.len() == 3 && parts[0].len() >= 10 && parts[1].len() >= 20 && parts[2].len() >= 20
        {
            return Some(candidate.to_owned());
        }
        search_from = start + 3;
    }
    None
}

fn cache_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(appdata).join("amuseic").join("dev_token.txt"));
        }
        if let Some(profile) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
            return Some(
                PathBuf::from(profile)
                    .join(".config")
                    .join("amuseic")
                    .join("dev_token.txt"),
            );
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(xdg).join("amuseic").join("dev_token.txt"));
        }
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|h| h.join(".config").join("amuseic").join("dev_token.txt"))
}

fn read_cached_dev_token() -> Option<String> {
    let path = cache_path()?;
    let contents = std::fs::read_to_string(path).ok()?;
    let trimmed = contents.trim();
    if trimmed.starts_with("eyJ") && trimmed.split('.').count() == 3 {
        Some(trimmed.to_owned())
    } else {
        None
    }
}

fn write_cached_dev_token(token: &str) {
    if let Some(path) = cache_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, token);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_index_bundle_and_jwt() {
        let html = r#"<script type="module" src="/assets/index~B8RKPfmaCI.js"></script>"#;
        assert_eq!(
            find_index_asset_path(html).as_deref(),
            Some("/assets/index~B8RKPfmaCI.js")
        );

        let fake_js = r#"const token="eyJhbGciOiJFUzI1NiJ9.eyJpc3MiOiJBQkNERUZHSElKS0xNTk9QUVJTVFVWV1hZWiJ9.c2lnbmF0dXJlX3BhcnRfMDEyMzQ1Njc4OUFCQ0RFRg";"#;
        assert!(extract_jwt_from_js(fake_js).is_some());
    }

    #[test]
    fn parses_cache_control_max_age() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert("cache-control", "public, max-age=120".parse().unwrap());
        assert!(compute_expiration_unix_ms(&headers).is_some());
    }

    #[tokio::test]
    async fn signed_in_401_refreshes_expired_developer_token() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            for _ in 0..4 {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let resp = if req.contains("Bearer fresh-dev") {
                        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}"
                    } else {
                        "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    };
                    let _ = sock.write_all(resp.as_bytes()).await;
                });
            }
        });

        let client = AmpClient::with_base_url(format!("http://{addr}")).unwrap();
        client.set_developer_token(Some("expired-dev".into())).await;
        client.set_user_token(Some("valid-ut".into())).await;
        client
            .set_user_token_renewer(Some(Arc::new(|| {
                Box::pin(async { Some("renewed-ut".into()) })
            })))
            .await;
        client
            .set_dev_token_renewer(Some(Arc::new(|| {
                Box::pin(async { Some("fresh-dev".into()) })
            })))
            .await;

        let (status, _, _) = client
            .request_raw(
                Method::GET,
                "/v1/me/storefront",
                &AmpQuery::new("en-US"),
                None,
            )
            .await
            .unwrap();
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn renewed_user_token_keeps_library_song_snapshot() {
        // A 401 answered by the renewer must not invalidate the complete library
        // snapshot: the renewal is the same account with a rotated token.
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            for _ in 0..4 {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let resp = if req.contains("media-user-token: renewed-ut") {
                        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}"
                    } else {
                        "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    };
                    let _ = sock.write_all(resp.as_bytes()).await;
                });
            }
        });

        let client = AmpClient::with_base_url(format!("http://{addr}")).unwrap();
        client.set_developer_token(Some("dev".into())).await;
        client.set_user_token(Some("old-ut".into())).await;
        client
            .install_library_song_snapshot(
                "en-us",
                None,
                Arc::new(Vec::new()),
                Instant::now() + Duration::from_secs(60),
            )
            .await;
        client
            .set_user_token_renewer(Some(Arc::new(|| {
                Box::pin(async { Some("renewed-ut".into()) })
            })))
            .await;

        let (status, _, _) = client
            .request_raw(
                Method::GET,
                "/v1/me/storefront",
                &AmpQuery::new("en-US"),
                None,
            )
            .await
            .unwrap();
        assert_eq!(status, StatusCode::OK);
        assert!(
            client
                .cached_library_song_snapshot("en-us", None)
                .await
                .is_some(),
            "a token refresh must keep the library snapshot"
        );
    }

    #[tokio::test]
    async fn read_mutate_read_does_not_return_stale_data() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let mutated = Arc::new(AtomicUsize::new(0));
        let mutated_c = mutated.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let mutated_c = mutated_c.clone();
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    if req.starts_with("PATCH ") {
                        mutated_c.store(1, Ordering::SeqCst);
                        let _ = sock
                            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                            .await;
                    } else {
                        let v = if mutated_c.load(Ordering::SeqCst) == 1 {
                            r#"{"v":2}"#
                        } else {
                            r#"{"v":1}"#
                        };
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nCache-Control: max-age=60\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            v.len(),
                            v
                        );
                        let _ = sock.write_all(resp.as_bytes()).await;
                    }
                });
            }
        });

        let client = AmpClient::with_base_url(format!("http://{addr}")).unwrap();
        client.set_developer_token(Some("dev-tok".into())).await;
        client.set_user_token(Some("user-tok".into())).await;

        let first = client
            .get_json("/v1/me/social/profile", &AmpQuery::new("en-US"))
            .await
            .unwrap();
        assert_eq!(first["v"], 1);
        client
            .patch_json(
                "/v1/me/social/profile",
                &AmpQuery::new("en-US"),
                Some(serde_json::json!({})),
            )
            .await
            .unwrap();
        let second = client
            .get_json("/v1/me/social/profile", &AmpQuery::new("en-US"))
            .await
            .unwrap();
        assert_eq!(second["v"], 2);
    }

    #[tokio::test]
    async fn responses_without_cache_control_are_not_cached() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_c = hits.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let hits_c = hits_c.clone();
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let _ = sock.read(&mut buf).await;
                    hits_c.fetch_add(1, Ordering::SeqCst);
                    let _ = sock
                        .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                        .await;
                });
            }
        });

        let client = AmpClient::with_base_url(format!("http://{addr}")).unwrap();
        client.set_developer_token(Some("dev-tok".into())).await;

        let _ = client
            .get_json("/v1/catalog/us/albums/123", &AmpQuery::new("en-US"))
            .await
            .unwrap();
        let _ = client
            .get_json("/v1/catalog/us/albums/123", &AmpQuery::new("en-US"))
            .await
            .unwrap();
        assert_eq!(
            hits.load(Ordering::SeqCst),
            2,
            "responses without Cache-Control must not be cached"
        );
    }

    #[tokio::test]
    async fn library_songs_default_cache_invalidated_by_token_and_mutation() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let gets = Arc::new(AtomicUsize::new(0));
        let gets_c = gets.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let gets_c = gets_c.clone();
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    if req.starts_with("GET ") {
                        gets_c.fetch_add(1, Ordering::SeqCst);
                    }
                    let body = b"{\"data\":[]}";
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                    let _ = sock.write_all(body).await;
                });
            }
        });

        let client = AmpClient::with_base_url(format!("http://{addr}")).unwrap();
        client.set_developer_token(Some("dev-tok".into())).await;
        let path = "/v1/me/library/songs";
        let q = AmpQuery::new("en-US");

        client.get_json(path, &q).await.unwrap();
        client.get_json(path, &q).await.unwrap();
        assert_eq!(
            gets.load(Ordering::SeqCst),
            1,
            "headerless library songs must be cached"
        );

        client.set_user_token(Some("token-b".into())).await;
        client.get_json(path, &q).await.unwrap();
        assert_eq!(
            gets.load(Ordering::SeqCst),
            2,
            "changing the user token must invalidate cached library pages"
        );

        client.post_json("/v1/me/library", &q, None).await.unwrap();
        client.get_json(path, &q).await.unwrap();
        assert_eq!(
            gets.load(Ordering::SeqCst),
            3,
            "a successful library mutation must invalidate cached library pages"
        );
    }

    #[tokio::test]
    async fn library_songs_no_store_disables_default_cache() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_c = hits.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let hits_c = hits_c.clone();
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let _ = sock.read(&mut buf).await;
                    hits_c.fetch_add(1, Ordering::SeqCst);
                    let _ = sock
                        .write_all(b"HTTP/1.1 200 OK\r\nCache-Control: no-store\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}")
                        .await;
                });
            }
        });

        let client = AmpClient::with_base_url(format!("http://{addr}")).unwrap();
        client.set_developer_token(Some("dev-tok".into())).await;

        let _ = client
            .get_json("/v1/me/library/songs", &AmpQuery::new("en-US"))
            .await
            .unwrap();
        let _ = client
            .get_json("/v1/me/library/songs", &AmpQuery::new("en-US"))
            .await
            .unwrap();
        assert_eq!(
            hits.load(Ordering::SeqCst),
            2,
            "explicit no-store must override the default library songs cache"
        );
    }

    #[test]
    fn retry_after_accepts_http_date_format() {
        let now_ms = parse_http_date_ms("Thu, 26 Nov 2026 06:00:00 GMT").unwrap();
        assert_eq!(parse_retry_after_secs("15", now_ms), Some(15));
        assert_eq!(
            parse_retry_after_secs("Thu, 26 Nov 2026 06:02:00 GMT", now_ms),
            Some(120)
        );
    }
}
