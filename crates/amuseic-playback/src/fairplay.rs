use crate::cenc::ENHANCED_HLS_PREFETCH_KEY;
use crate::traits::{BoxFuture, PlaybackError};
use crate::widevine_cdm::{build_apple_license_body_for, extract_apple_license_b64};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use kotone::tllv::RngLike as _;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use temari::rounds::Template;
use temari::template::template_from_json;
use url::Url;

pub const DEFAULT_APPLE_FPS_URL: &str =
    "https://play.itunes.apple.com/WebObjects/MZPlay.woa/music/fps";

pub const DEFAULT_APPLE_FPS_CERT_URL: &str = "https://s.mzstatic.com/skdtool_2021_certbundle.bin";

pub const FAIRPLAY_KEY_SYSTEM: &str = "com.apple.streamingkeydelivery";

const AMP_API_BASE: &str = "https://amp-api.music.apple.com";
const KOTONE_KEY_CACHE_LIMIT: usize = 128;
const FAIRPLAY_DISK_KEY_LIMIT: usize = 4096;
static FAIRPLAY_KEY_CACHE_TMP_SEQ: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);
const MAX_CERT_BUNDLE_BYTES: usize = 64 * 1024;
const MAX_CKC_BASE64_BYTES: usize = 1024 * 1024 * 4 / 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FairPlayProtocol {
    Simplified,
    Legacy,
}

#[derive(Debug, Clone)]
pub struct FairPlayKeyRequest {
    pub key_uri: String,
    pub adam_id: String,
    pub is_library: bool,
    pub is_prefetch: bool,
    pub key_server_url: String,
    pub cert_url: String,
    pub bearer_token: Option<String>,
    pub user_token: Option<String>,
}

#[derive(Clone)]
pub enum FairPlayDecryptionMaterial {
    ContentKey([u8; 16]),
    TemariTemplate(Arc<Template>),
}

impl fmt::Debug for FairPlayDecryptionMaterial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ContentKey(_) => f.debug_tuple("ContentKey").field(&"<16 bytes>").finish(),
            Self::TemariTemplate(_) => f
                .debug_tuple("TemariTemplate")
                .field(&"<Template>")
                .finish(),
        }
    }
}

pub trait FairPlayKeyProvider: Send + Sync {
    fn name(&self) -> &str;

    fn acquire_content_key<'a>(
        &'a self,
        http: &'a Client,
        req: &'a FairPlayKeyRequest,
    ) -> BoxFuture<'a, Result<[u8; 16], PlaybackError>>;

    fn acquire_decryption_material<'a>(
        &'a self,
        http: &'a Client,
        req: &'a FairPlayKeyRequest,
    ) -> BoxFuture<'a, Result<FairPlayDecryptionMaterial, PlaybackError>> {
        Box::pin(async move {
            let key = self.acquire_content_key(http, req).await?;
            Ok(FairPlayDecryptionMaterial::ContentKey(key))
        })
    }
}

/// FairPlay key provider backed by the Android Apple Music Client Wrapper.
pub struct WrapperKeyProvider {
    server_url: String,
    abbel_wrapper_endpoint: bool,
    cache: Mutex<HashMap<(String, String), Arc<Template>>>,
}

impl WrapperKeyProvider {
    pub fn new(server_url: impl Into<String>) -> Result<Self, PlaybackError> {
        let raw = server_url.into();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(PlaybackError::DrmRequired("Wrapper URL is empty".into()));
        }
        let normalized = if trimmed.contains("://") {
            trimmed.to_owned()
        } else {
            format!("http://{trimmed}")
        };
        let parsed = Url::parse(&normalized).map_err(|e| {
            PlaybackError::DrmRequired(format!("invalid wrapper URL '{normalized}': {e}"))
        })?;
        let abbel_wrapper_endpoint = parsed
            .path()
            .trim_end_matches('/')
            .ends_with("/wrapper/key");
        Ok(Self {
            server_url: normalized,
            abbel_wrapper_endpoint,
            cache: Mutex::new(HashMap::new()),
        })
    }

    pub fn server_url(&self) -> &str {
        &self.server_url
    }

    fn build_request_url(&self, adam_id: &str, key_uri: &str) -> Result<String, PlaybackError> {
        let mut url = Url::parse(&self.server_url)
            .map_err(|e| PlaybackError::DrmRequired(format!("invalid wrapper URL: {e}")))?;
        if !url.path().trim_end_matches('/').ends_with("/key") {
            let path = url.path().trim_end_matches('/');
            url.set_path(&format!("{path}/key"));
        }
        url.query_pairs_mut()
            .append_pair("adamId", adam_id)
            .append_pair("uri", key_uri);
        Ok(url.into())
    }

    fn extract_template(&self, body: &str) -> Result<String, PlaybackError> {
        let response: Value = serde_json::from_str(body).map_err(|e| {
            PlaybackError::DrmRequired(format!("invalid wrapper key response: {e}"))
        })?;
        let template = if self.abbel_wrapper_endpoint {
            if response.get("ok").and_then(Value::as_bool) != Some(true) {
                let reason = response
                    .get("error")
                    .or_else(|| response.get("message"))
                    .and_then(Value::as_str)
                    .unwrap_or("key relay rejected the request");
                return Err(PlaybackError::DrmRequired(format!(
                    "Abbel wrapper key relay failed: {reason}"
                )));
            }
            response.get("template").cloned()
        } else {
            if response.get("code").and_then(Value::as_i64) != Some(0) {
                let reason = response
                    .get("msg")
                    .and_then(Value::as_str)
                    .unwrap_or("wrapper rejected the request");
                return Err(PlaybackError::DrmRequired(format!(
                    "Android wrapper key request failed: {reason}"
                )));
            }
            let data = response
                .get("data")
                .and_then(Value::as_object)
                .ok_or_else(|| {
                    PlaybackError::DrmRequired(
                        "Android wrapper key response did not contain template data".into(),
                    )
                })?;
            let fields = ["ctx", "state", "rcx", "rax", "rdx", "r9", "rbp"];
            let template = fields
                .into_iter()
                .filter_map(|field| {
                    data.get(field)
                        .cloned()
                        .map(|value| (field.to_owned(), value))
                })
                .collect::<serde_json::Map<_, _>>();
            Some(Value::Object(template))
        }
        .ok_or_else(|| {
            PlaybackError::DrmRequired("wrapper key response did not contain a template".into())
        })?;
        serde_json::to_string(&template)
            .map_err(|e| PlaybackError::DrmRequired(format!("invalid wrapper template: {e}")))
    }
}

impl FairPlayKeyProvider for WrapperKeyProvider {
    fn name(&self) -> &str {
        "android-apple-music-client-wrapper"
    }

    fn acquire_content_key<'a>(
        &'a self,
        _http: &'a Client,
        req: &'a FairPlayKeyRequest,
    ) -> BoxFuture<'a, Result<[u8; 16], PlaybackError>> {
        let is_prefetch = req.is_prefetch;
        Box::pin(async move {
            if is_prefetch {
                return Ok(ENHANCED_HLS_PREFETCH_KEY);
            }
            Err(PlaybackError::DrmRequired(
                "Wrapper provider produces a FairPlay template rather than a raw AES-128 key"
                    .into(),
            ))
        })
    }

    fn acquire_decryption_material<'a>(
        &'a self,
        http: &'a Client,
        req: &'a FairPlayKeyRequest,
    ) -> BoxFuture<'a, Result<FairPlayDecryptionMaterial, PlaybackError>> {
        Box::pin(async move {
            if req.is_prefetch {
                return Ok(FairPlayDecryptionMaterial::ContentKey(
                    ENHANCED_HLS_PREFETCH_KEY,
                ));
            }
            let cache_key = (req.adam_id.clone(), req.key_uri.clone());
            if let Ok(guard) = self.cache.lock()
                && let Some(cached) = guard.get(&cache_key)
            {
                return Ok(FairPlayDecryptionMaterial::TemariTemplate(Arc::clone(
                    cached,
                )));
            }

            let url = if self.abbel_wrapper_endpoint {
                self.server_url.clone()
            } else {
                self.build_request_url(&req.adam_id, &req.key_uri)?
            };
            let request = if self.abbel_wrapper_endpoint {
                http.post(&url)
                    .json(&json!({"adamId": req.adam_id, "uri": req.key_uri}))
            } else {
                http.get(&url)
            };
            let resp = request.send().await.map_err(|e| {
                PlaybackError::DrmRequired(format!("wrapper key request failed: {e}"))
            })?;
            let status = resp.status();
            let body = resp.text().await.map_err(|e| {
                PlaybackError::DrmRequired(format!("wrapper key response read failed: {e}"))
            })?;
            if !status.is_success() {
                return Err(PlaybackError::DrmRequired(format!(
                    "wrapper key endpoint returned HTTP {status}: {body}"
                )));
            }
            let template_json = self.extract_template(&body)?;
            let tmpl = template_from_json(&template_json).map_err(|e| {
                PlaybackError::DrmRequired(format!("invalid Temari JSON template: {e}"))
            })?;
            let arc = Arc::new(tmpl);
            if let Ok(mut guard) = self.cache.lock() {
                if guard.len() >= 128
                    && !guard.contains_key(&cache_key)
                    && let Some(evict_key) = guard.keys().next().cloned()
                {
                    guard.remove(&evict_key);
                }
                guard.insert(cache_key, Arc::clone(&arc));
            }
            Ok(FairPlayDecryptionMaterial::TemariTemplate(arc))
        })
    }
}

pub struct KotoneKeyProvider {
    cert_cache: Mutex<HashMap<String, Arc<Vec<u8>>>>,
    key_cache: Mutex<HashMap<(String, String), [u8; 16]>>,
}

impl Default for KotoneKeyProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl KotoneKeyProvider {
    pub fn new() -> Self {
        Self {
            cert_cache: Mutex::new(HashMap::new()),
            key_cache: Mutex::new(HashMap::new()),
        }
    }

    async fn fetch_certificate(
        &self,
        http: &Client,
        cert_url: &str,
    ) -> Result<Arc<Vec<u8>>, PlaybackError> {
        let cert_url = normalize_cert_url(cert_url);
        if let Ok(guard) = self.cert_cache.lock()
            && let Some(cached) = guard.get(&cert_url)
        {
            return Ok(Arc::clone(cached));
        }

        let resp = http
            .get(&cert_url)
            .header("Accept", "*/*")
            .send()
            .await
            .map_err(|e| PlaybackError::Io(format!("GET {cert_url}: {e}")))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(PlaybackError::DrmRequired(format!(
                "FairPlay certificate endpoint returned HTTP {status}"
            )));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| PlaybackError::Io(format!("FairPlay certificate read: {e}")))?
            .to_vec();
        if bytes.is_empty() || bytes.len() > MAX_CERT_BUNDLE_BYTES || bytes.starts_with(b"<") {
            return Err(PlaybackError::DrmRequired(
                "FairPlay certificate endpoint returned an invalid bundle".into(),
            ));
        }

        let cert = Arc::new(bytes);
        if let Ok(mut guard) = self.cert_cache.lock() {
            if guard.len() >= 8
                && !guard.contains_key(&cert_url)
                && let Some(evict) = guard.keys().next().cloned()
            {
                guard.remove(&evict);
            }
            guard.insert(cert_url, Arc::clone(&cert));
        }
        Ok(cert)
    }

    async fn request_license(
        &self,
        http: &Client,
        req: &FairPlayKeyRequest,
        spc_b64: &str,
    ) -> Result<String, PlaybackError> {
        let key_server_url = normalize_key_server_url(&req.key_server_url);
        let key_server_path = key_server_url
            .split(['?', '#'])
            .next()
            .unwrap_or(&key_server_url);
        let is_store_fps = key_server_path.ends_with("/music/fps");

        let mut http_req = http
            .post(&key_server_url)
            .header("Accept", "application/json")
            .header("Content-Type", "application/json");

        if is_store_fps {
            let mut body = serde_json::Map::new();
            if let Ok(guid) = std::env::var("AMUSEIC_STORE_GUID") {
                let trimmed = guid.trim();
                if !trimmed.is_empty() {
                    body.insert("guid".into(), Value::String(trimmed.to_owned()));
                }
            }
            body.insert("offline".into(), Value::String("true".into()));
            body.insert("adamId".into(), Value::String(req.adam_id.clone()));
            body.insert("spc".into(), Value::String(spc_b64.to_owned()));
            body.insert("keyUri".into(), Value::String(req.key_uri.clone()));
            http_req = http_req.json(&Value::Object(body));
        } else {
            let body = build_apple_license_body_for(
                FAIRPLAY_KEY_SYSTEM,
                &key_server_url,
                spc_b64,
                &req.key_uri,
                &req.adam_id,
                req.is_library,
            );
            http_req = http_req
                .header("Origin", "https://music.apple.com")
                .header("Referer", "https://music.apple.com/")
                .json(&body);
            if let Some(dev) = req.bearer_token.as_deref().filter(|s| !s.is_empty()) {
                http_req = http_req.header("Authorization", format!("Bearer {dev}"));
            }
            if let Some(ut) = req.user_token.as_deref().filter(|s| !s.is_empty()) {
                http_req = http_req.header("X-Apple-Music-User-Token", ut);
            }
        }

        let resp = http_req.send().await.map_err(|e| {
            PlaybackError::DrmRequired(format!("FairPlay license request failed: {e}"))
        })?;
        let status = resp.status();
        let raw = resp.text().await.map_err(|e| {
            PlaybackError::DrmRequired(format!("FairPlay license response read failed: {e}"))
        })?;
        let json: Value = serde_json::from_str(&raw).map_err(|e| {
            PlaybackError::DrmRequired(format!(
                "invalid FairPlay license response (HTTP {status}): {e}"
            ))
        })?;
        let license = extract_apple_license_b64(&json).map_err(|err| {
            PlaybackError::DrmRequired(format!(
                "FairPlay license rejected (HTTP {status}, adamId={}): {err}",
                req.adam_id
            ))
        })?;
        if license.len() > MAX_CKC_BASE64_BYTES {
            return Err(PlaybackError::DrmRequired(
                "FairPlay license payload exceeds maximum CKC size".into(),
            ));
        }
        Ok(license)
    }
}

impl FairPlayKeyProvider for KotoneKeyProvider {
    fn name(&self) -> &str {
        "kotone"
    }

    fn acquire_content_key<'a>(
        &'a self,
        http: &'a Client,
        req: &'a FairPlayKeyRequest,
    ) -> BoxFuture<'a, Result<[u8; 16], PlaybackError>> {
        Box::pin(async move {
            if req.is_prefetch {
                return Ok(ENHANCED_HLS_PREFETCH_KEY);
            }
            let cache_key = (req.adam_id.clone(), req.key_uri.clone());
            if let Ok(guard) = self.key_cache.lock()
                && let Some(cached) = guard.get(&cache_key)
            {
                return Ok(*cached);
            }

            let cert = self.fetch_certificate(http, &req.cert_url).await?;
            let challenge = build_kotone_challenge(&cert, &req.adam_id, &req.key_uri)?;
            let license = self.request_license(http, req, &challenge.spc_b64).await?;
            let key = challenge.unwrap_license(&license)?;

            if let Ok(mut guard) = self.key_cache.lock() {
                if guard.len() >= KOTONE_KEY_CACHE_LIMIT
                    && !guard.contains_key(&cache_key)
                    && let Some(evict) = guard.keys().next().cloned()
                {
                    guard.remove(&evict);
                }
                guard.insert(cache_key, key);
            }
            Ok(key)
        })
    }
}

struct KotoneChallenge {
    sk: [u8; 16],
    r1: Vec<u8>,
    anti_replay_seed: [u8; 16],
    spc_b64: String,
}

impl KotoneChallenge {
    fn unwrap_license(&self, license_b64: &str) -> Result<[u8; 16], PlaybackError> {
        let bytes = B64.decode(license_b64.trim()).map_err(|e| {
            PlaybackError::DrmRequired(format!("invalid FairPlay license base64: {e}"))
        })?;
        let message = kotone::ckc::parse_ckc(&bytes).map_err(|e| {
            PlaybackError::DrmRequired(format!("invalid FairPlay CKC container: {e}"))
        })?;
        if message.version != 1 {
            return Err(PlaybackError::DrmRequired(format!(
                "unsupported FairPlay CKC version {}",
                message.version
            )));
        }
        let content = kotone::ckc::unwrap_ckc(&message, &self.r1, &self.anti_replay_seed, &self.sk)
            .map_err(|e| PlaybackError::DrmRequired(format!("FairPlay CKC unwrap failed: {e}")))?;
        content
            .key
            .as_slice()
            .try_into()
            .map_err(|_| PlaybackError::DrmRequired("FairPlay content key is not 16 bytes".into()))
    }
}

fn build_kotone_challenge(
    cert_der: &[u8],
    adam_id: &str,
    key_uri: &str,
) -> Result<KotoneChallenge, PlaybackError> {
    let adam_id = parse_numeric_adam_id(adam_id)?;
    validate_fairplay_key_uri(key_uri)?;
    let mut rng = kotone::tllv::OsRng;
    let sk: [u8; 16] = rng.rand_bytes(16).as_slice().try_into().map_err(|_| {
        PlaybackError::DrmRequired("failed to generate FairPlay session key".into())
    })?;
    let r1 = rng.rand_bytes(44);

    let mut request = kotone::generator::SpcRequest::new(cert_der.to_vec(), key_uri);
    request.adam_id = adam_id;
    request.sk = Some(sk.to_vec());
    request.r1 = Some(r1.clone());
    let result = kotone::generator::generate(&request)
        .map_err(|e| PlaybackError::DrmRequired(format!("FairPlay SPC generation failed: {e}")))?;

    let mut anti_replay_seed = None;
    for block in kotone::tllv::parse_tllv_stream(&result.tllv)
        .map_err(|e| PlaybackError::DrmRequired(format!("FairPlay TLLV parse failed: {e}")))?
    {
        if block.tag == kotone::tllv::TAG_ANTI_REPLAY_SEED {
            if block.value.len() != 16 {
                return Err(PlaybackError::DrmRequired(
                    "FairPlay anti-replay seed has invalid length".into(),
                ));
            }
            anti_replay_seed =
                Some(
                    block.value.as_slice().try_into().map_err(|_| {
                        PlaybackError::DrmRequired("invalid anti-replay seed".into())
                    })?,
                );
            break;
        }
    }
    let anti_replay_seed = anti_replay_seed.ok_or_else(|| {
        PlaybackError::DrmRequired("FairPlay SPC is missing the anti-replay seed".into())
    })?;

    Ok(KotoneChallenge {
        sk,
        r1,
        anti_replay_seed,
        spc_b64: B64.encode(&result.data),
    })
}

fn parse_numeric_adam_id(raw: &str) -> Result<u64, PlaybackError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 20 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return Err(PlaybackError::DrmRequired(format!(
            "FairPlay requires a numeric catalog media ID, got '{raw}'"
        )));
    }
    let parsed = trimmed.parse::<u64>().map_err(|_| {
        PlaybackError::DrmRequired(format!("FairPlay media ID '{raw}' is out of range"))
    })?;
    if parsed == 0 {
        return Err(PlaybackError::DrmRequired(
            "FairPlay requires a non-zero numeric catalog media ID".into(),
        ));
    }
    Ok(parsed)
}

fn validate_fairplay_key_uri(key_uri: &str) -> Result<(), PlaybackError> {
    if !key_uri.starts_with("skd://")
        || key_uri.len() <= "skd://".len()
        || key_uri.len() > 8192
        || !key_uri.is_ascii()
        || key_uri.bytes().any(|b| b.is_ascii_control())
    {
        return Err(PlaybackError::DrmRequired(format!(
            "FairPlay requires a valid SKD key URI, got '{key_uri}'"
        )));
    }
    Ok(())
}

fn normalize_key_server_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return DEFAULT_APPLE_FPS_URL.to_owned();
    }
    if trimmed.starts_with("//") {
        return format!("https:{trimmed}");
    }
    if trimmed.starts_with('/') {
        return format!("{AMP_API_BASE}{trimmed}");
    }
    if trimmed.contains("://") {
        return trimmed.to_owned();
    }
    format!("https://{trimmed}")
}

fn normalize_cert_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        DEFAULT_APPLE_FPS_CERT_URL.to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn env_flag(name: &str) -> bool {
    std::env::var(name).ok().is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

fn kotone_disabled_by_env() -> bool {
    env_flag("AMUSEIC_DISABLE_KOTONE")
}

pub struct FairPlayCdmManager {
    provider: Mutex<Option<Arc<dyn FairPlayKeyProvider>>>,
    apple_store: Mutex<Option<Arc<amuseic_apple_auth::AppleMusicStore>>>,
}

impl FairPlayCdmManager {
    pub fn set_apple_store(&self, store: Option<Arc<amuseic_apple_auth::AppleMusicStore>>) {
        if let Ok(mut g) = self.apple_store.lock() {
            *g = store.clone();
        }
        let is_wrapper = self
            .provider()
            .is_some_and(|p| p.name() == "android-apple-music-client-wrapper");
        if !is_wrapper {
            if let Some(s) = store.filter(|s| s.is_signed_in()) {
                self.set_provider(Some(Arc::new(StoreFairPlayProvider::new(s))));
            } else {
                self.set_provider(default_fairplay_provider());
            }
        }
    }
}

struct FairPlayKeyDiskCache {
    path: Option<PathBuf>,
    entries: Mutex<Option<HashMap<String, [u8; 16]>>>,
}

impl FairPlayKeyDiskCache {
    fn new(path: Option<PathBuf>) -> Self {
        Self {
            path,
            entries: Mutex::new(None),
        }
    }

    fn get(&self, adam_id: &str, key_uri: &str) -> Option<[u8; 16]> {
        let map_key = fairplay_disk_cache_key(adam_id, key_uri);
        let mut guard = self.entries.lock().ok()?;
        if guard.is_none() {
            *guard = Some(load_fairplay_key_cache(self.path.as_deref()));
        }
        guard.as_ref()?.get(&map_key).copied()
    }

    fn insert(&self, adam_id: &str, key_uri: &str, key: [u8; 16]) {
        let Some(path) = self.path.as_deref() else {
            return;
        };
        let map_key = fairplay_disk_cache_key(adam_id, key_uri);
        let mut guard = match self.entries.lock() {
            Ok(guard) => guard,
            Err(_) => return,
        };
        if guard.is_none() {
            *guard = Some(load_fairplay_key_cache(Some(path)));
        }
        let Some(entries) = guard.as_mut() else {
            return;
        };
        if entries.len() >= FAIRPLAY_DISK_KEY_LIMIT
            && !entries.contains_key(&map_key)
            && let Some(evict) = entries.keys().next().cloned()
        {
            entries.remove(&evict);
        }
        entries.insert(map_key, key);
        let _ = save_fairplay_key_cache(path, entries);
    }
}

fn fairplay_disk_cache_key(adam_id: &str, key_uri: &str) -> String {
    format!("{adam_id}|{key_uri}")
}

fn load_fairplay_key_cache(path: Option<&Path>) -> HashMap<String, [u8; 16]> {
    let Some(path) = path else {
        return HashMap::new();
    };
    let Ok(raw) = std::fs::read(path) else {
        return HashMap::new();
    };
    let Ok(disk) = serde_json::from_slice::<HashMap<String, String>>(&raw) else {
        return HashMap::new();
    };
    disk.into_iter()
        .filter_map(|(key, value)| fairplay_key_from_hex(&value).map(|key_bytes| (key, key_bytes)))
        .collect()
}

fn save_fairplay_key_cache(
    path: &Path,
    entries: &HashMap<String, [u8; 16]>,
) -> std::io::Result<()> {
    let encoded: HashMap<&str, String> = entries
        .iter()
        .map(|(key, value)| (key.as_str(), fairplay_key_to_hex(value)))
        .collect();
    let body = serde_json::to_vec(&encoded)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let tmp_path = {
        let seq = FAIRPLAY_KEY_CACHE_TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut tmp = path.to_path_buf().into_os_string();
        tmp.push(format!(".tmp.{}.{seq}", std::process::id()));
        PathBuf::from(tmp)
    };
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let write_result = options
        .open(&tmp_path)
        .and_then(|mut file| file.write_all(&body));
    if let Err(err) = write_result {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }
    std::fs::rename(&tmp_path, path)?;
    Ok(())
}

fn fairplay_key_to_hex(key: &[u8; 16]) -> String {
    key.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn fairplay_key_from_hex(raw: &str) -> Option<[u8; 16]> {
    if raw.len() != 32 {
        return None;
    }
    let mut key = [0u8; 16];
    for (index, pair) in raw.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let high = (pair[0] as char).to_digit(16)?;
        let low = (pair[1] as char).to_digit(16)?;
        key[index] = (high * 16 + low) as u8;
    }
    Some(key)
}

pub struct StoreFairPlayProvider {
    store: Arc<amuseic_apple_auth::AppleMusicStore>,
    key_cache: Mutex<HashMap<(String, String), [u8; 16]>>,
    disk: FairPlayKeyDiskCache,
}

impl StoreFairPlayProvider {
    pub fn new(store: Arc<amuseic_apple_auth::AppleMusicStore>) -> Self {
        let disk = FairPlayKeyDiskCache::new(
            crate::widevine_cdm::default_wvd_config_path()
                .map(|p| p.with_file_name("fairplay_keys.json")),
        );
        Self {
            store,
            key_cache: Mutex::new(HashMap::new()),
            disk,
        }
    }

    fn cache_in_memory(&self, cache_key: (String, String), key: [u8; 16]) {
        if let Ok(mut guard) = self.key_cache.lock() {
            if guard.len() >= KOTONE_KEY_CACHE_LIMIT
                && !guard.contains_key(&cache_key)
                && let Some(evict) = guard.keys().next().cloned()
            {
                guard.remove(&evict);
            }
            guard.insert(cache_key, key);
        }
    }
}

impl FairPlayKeyProvider for StoreFairPlayProvider {
    fn name(&self) -> &str {
        "apple-auth-store"
    }

    fn acquire_content_key<'a>(
        &'a self,
        _http: &'a Client,
        req: &'a FairPlayKeyRequest,
    ) -> BoxFuture<'a, Result<[u8; 16], PlaybackError>> {
        Box::pin(async move {
            if req.is_prefetch {
                return Ok(ENHANCED_HLS_PREFETCH_KEY);
            }
            let cache_key = (req.adam_id.clone(), req.key_uri.clone());
            if let Ok(guard) = self.key_cache.lock()
                && let Some(cached) = guard.get(&cache_key)
            {
                eprintln!("[amuseic-drm] FairPlay key cache hit (memory)");
                return Ok(*cached);
            }
            if let Some(cached) = self.disk.get(&req.adam_id, &req.key_uri) {
                eprintln!("[amuseic-drm] FairPlay key cache hit (disk)");
                self.cache_in_memory(cache_key, cached);
                return Ok(cached);
            }
            let store = Arc::clone(&self.store);
            let adam_id = req.adam_id.clone();
            let key_uri = req.key_uri.clone();
            let key =
                tokio::task::spawn_blocking(move || store.get_fairplay_key(&adam_id, &key_uri))
                    .await
                    .map_err(|e| {
                        PlaybackError::DrmRequired(format!("Store FairPlay task failed: {e}"))
                    })?
                    .map_err(|e| {
                        PlaybackError::DrmRequired(format!("Store FairPlay key failed: {e}"))
                    })?;
            eprintln!("[amuseic-drm] FairPlay key fetched (network)");

            self.cache_in_memory(cache_key, key);
            self.disk.insert(&req.adam_id, &req.key_uri, key);
            Ok(key)
        })
    }
}

fn env_wrapper_provider() -> Option<Arc<dyn FairPlayKeyProvider>> {
    std::env::var("AMUSEIC_WRAPPER_URL")
        .ok()
        .or_else(|| std::env::var("AMUSEIC_TEMARI_SERVER").ok())
        .or_else(|| std::env::var("TEMARI_SERVER").ok())
        .filter(|s| !s.trim().is_empty())
        .and_then(|url| WrapperKeyProvider::new(url).ok())
        .map(|p| Arc::new(p) as Arc<dyn FairPlayKeyProvider>)
}

fn default_fairplay_provider() -> Option<Arc<dyn FairPlayKeyProvider>> {
    env_wrapper_provider().or_else(|| {
        (!kotone_disabled_by_env())
            .then(|| Arc::new(KotoneKeyProvider::new()) as Arc<dyn FairPlayKeyProvider>)
    })
}

impl Default for FairPlayCdmManager {
    fn default() -> Self {
        Self::new()
    }
}

impl FairPlayCdmManager {
    pub fn new() -> Self {
        Self {
            provider: Mutex::new(default_fairplay_provider()),
            apple_store: Mutex::new(None),
        }
    }

    pub fn set_provider(&self, provider: Option<Arc<dyn FairPlayKeyProvider>>) {
        if let Ok(mut g) = self.provider.lock() {
            *g = provider;
        }
    }

    pub fn set_wrapper_url(&self, wrapper_url: Option<&str>) -> Result<(), PlaybackError> {
        match wrapper_url.map(str::trim).filter(|s| !s.is_empty()) {
            Some(url) => {
                let provider = Arc::new(WrapperKeyProvider::new(url)?);
                self.set_provider(Some(provider));
                Ok(())
            }
            None => {
                let store_provider = self
                    .apple_store
                    .lock()
                    .ok()
                    .and_then(|g| g.clone())
                    .filter(|s| s.is_signed_in())
                    .map(|s| {
                        Arc::new(StoreFairPlayProvider::new(s)) as Arc<dyn FairPlayKeyProvider>
                    });
                self.set_provider(store_provider.or_else(default_fairplay_provider));
                Ok(())
            }
        }
    }

    pub fn is_loaded(&self) -> bool {
        self.provider.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    pub fn provider(&self) -> Option<Arc<dyn FairPlayKeyProvider>> {
        self.provider.lock().ok().and_then(|g| g.clone())
    }

    pub async fn acquire_materials_for_uris(
        &self,
        http: &Client,
        key_uris: &[String],
        adam_id: &str,
        is_library: bool,
        key_server_url: Option<&str>,
        cert_url: Option<&str>,
        bearer_token: Option<&str>,
        user_token: Option<&str>,
    ) -> Result<HashMap<String, FairPlayDecryptionMaterial>, PlaybackError> {
        let Some(provider) = self.provider() else {
            return Err(PlaybackError::DrmRequired(
                "no FairPlay key provider configured".into(),
            ));
        };
        let key_srv = normalize_key_server_url(key_server_url.unwrap_or_default());
        let cert = normalize_cert_url(cert_url.unwrap_or_default());

        let mut out = HashMap::new();
        for uri in key_uris {
            let is_prefetch = uri.contains("P000000000");
            let req = FairPlayKeyRequest {
                key_uri: uri.clone(),
                adam_id: if is_prefetch {
                    "0".to_owned()
                } else {
                    adam_id.to_owned()
                },
                is_library: is_library && !is_prefetch,
                is_prefetch,
                key_server_url: key_srv.clone(),
                cert_url: cert.clone(),
                bearer_token: bearer_token.map(str::to_owned),
                user_token: user_token.map(str::to_owned),
            };
            let material = provider.acquire_decryption_material(http, &req).await?;
            out.insert(uri.clone(), material);
        }
        Ok(out)
    }

    pub async fn acquire_keys_for_uris(
        &self,
        http: &Client,
        key_uris: &[String],
        adam_id: &str,
        is_library: bool,
        key_server_url: Option<&str>,
        cert_url: Option<&str>,
        bearer_token: Option<&str>,
        user_token: Option<&str>,
    ) -> Result<HashMap<String, [u8; 16]>, PlaybackError> {
        let materials = self
            .acquire_materials_for_uris(
                http,
                key_uris,
                adam_id,
                is_library,
                key_server_url,
                cert_url,
                bearer_token,
                user_token,
            )
            .await?;
        let mut out = HashMap::with_capacity(materials.len());
        for (uri, mat) in materials {
            match mat {
                FairPlayDecryptionMaterial::ContentKey(k) => {
                    out.insert(uri, k);
                }
                FairPlayDecryptionMaterial::TemariTemplate(_) => {
                    return Err(PlaybackError::DrmRequired(
                        "FairPlay provider returned a Temari template, not a raw AES-128 key"
                            .into(),
                    ));
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD as B64;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn sample_temari_json() -> String {
        let ctx = B64.encode(vec![0u8; 0x8000]);
        let state = B64.encode(vec![0u8; 0x2000]);
        format!(
            r#"{{"ctx":"{ctx}","state":"{state}","rcx":"0x1","rax":"0x2","rdx":"0x3","r9":"0x4","rbp":"0x5"}}"#
        )
    }

    #[test]
    fn wrapper_provider_normalizes_and_builds_key_url() {
        assert!(WrapperKeyProvider::new("   ").is_err());
        let p = WrapperKeyProvider::new("127.0.0.1:12340").expect("valid host:port");
        assert_eq!(p.server_url(), "http://127.0.0.1:12340");
        let req_url = p
            .build_request_url("1720704575", "skd://itunes.apple.com/p683167073/c23")
            .expect("build request url");
        assert_eq!(
            req_url,
            "http://127.0.0.1:12340/key?adamId=1720704575&uri=skd%3A%2F%2Fitunes.apple.com%2Fp683167073%2Fc23"
        );
        let abbel = WrapperKeyProvider::new("http://127.0.0.1:12340/wrapper/key")
            .expect("valid Abbel wrapper URL");
        assert!(abbel.abbel_wrapper_endpoint);
        assert_eq!(abbel.server_url(), "http://127.0.0.1:12340/wrapper/key");
    }

    #[tokio::test]
    async fn wrapper_provider_fetches_caches_and_handles_prefetch() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_srv = Arc::clone(&hits);
        let template: Value =
            serde_json::from_str(&sample_temari_json()).expect("sample template JSON");
        let body = json!({
            "code": 0,
            "msg": "SUCCESS",
            "data": {
                "adamId": "1720704575",
                "keyUri": "skd://itunes.apple.com/p683167073/c23",
                "contentKey": "not-used-by-template-decryption",
                "ctx": template["ctx"],
                "state": template["state"],
                "rcx": template["rcx"],
                "rax": template["rax"],
                "rdx": template["rdx"],
                "r9": template["r9"],
                "rbp": template["rbp"]
            }
        })
        .to_string();

        let server = tokio::spawn(async move {
            while let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
                let count = sock.read(&mut buf).await.expect("read request");
                let request = String::from_utf8_lossy(&buf[..count]);
                assert!(request.starts_with(
                    "GET /key?adamId=1720704575&uri=skd%3A%2F%2Fitunes.apple.com%2Fp683167073%2Fc23 HTTP/1.1\r\n"
                ));
                hits_srv.fetch_add(1, Ordering::SeqCst);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.shutdown().await;
            }
        });

        let mgr = FairPlayCdmManager::new();
        mgr.set_wrapper_url(Some(&format!("http://{addr}")))
            .expect("set wrapper URL");
        assert!(mgr.is_loaded());

        let client = Client::new();
        let uris = vec![
            "skd://itunes.apple.com/P000000000/s1/e1".to_owned(),
            "skd://itunes.apple.com/p683167073/c23".to_owned(),
        ];
        let mats = mgr
            .acquire_materials_for_uris(&client, &uris, "1720704575", false, None, None, None, None)
            .await
            .expect("acquire materials");

        assert!(matches!(
            mats.get(&uris[0]),
            Some(FairPlayDecryptionMaterial::ContentKey(k)) if *k == ENHANCED_HLS_PREFETCH_KEY
        ));
        assert!(matches!(
            mats.get(&uris[1]),
            Some(FairPlayDecryptionMaterial::TemariTemplate(_))
        ));
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        // Second call for the same content URI should hit the in-memory template cache.
        let _ = mgr
            .acquire_materials_for_uris(
                &client,
                &[uris[1].clone()],
                "1720704575",
                false,
                None,
                None,
                None,
                None,
            )
            .await
            .expect("cached acquire");
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        server.abort();
    }

    #[tokio::test]
    async fn wrapper_provider_keeps_abbel_relay_compatibility() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let template = sample_temari_json();
        let body = format!(r#"{{"ok":true,"template":{template}}}"#);

        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept");
            let mut request = Vec::new();
            let mut chunk = [0u8; 1024];
            loop {
                let count = socket.read(&mut chunk).await.expect("read request");
                if count == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..count]);
                if let Some(header_end) = request.windows(4).position(|w| w == b"\r\n\r\n") {
                    let headers = String::from_utf8_lossy(&request[..header_end]);
                    let content_length = headers
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            name.eq_ignore_ascii_case("content-length")
                                .then(|| value.trim().parse::<usize>().ok())
                                .flatten()
                        })
                        .expect("content length");
                    if request.len() >= header_end + 4 + content_length {
                        break;
                    }
                }
            }

            let request_text = String::from_utf8(request).expect("UTF-8 request");
            assert!(request_text.starts_with("POST /wrapper/key HTTP/1.1\r\n"));
            let (_, request_body) = request_text.split_once("\r\n\r\n").expect("body");
            let parsed: Value = serde_json::from_str(request_body).expect("JSON request body");
            assert_eq!(parsed["adamId"], "1720704575");
            assert_eq!(parsed["uri"], "skd://itunes.apple.com/p683167073/c23");

            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            socket
                .write_all(response.as_bytes())
                .await
                .expect("write response");
        });

        let provider = WrapperKeyProvider::new(format!("http://{addr}/wrapper/key"))
            .expect("valid Abbel wrapper URL");
        let req = FairPlayKeyRequest {
            key_uri: "skd://itunes.apple.com/p683167073/c23".to_owned(),
            adam_id: "1720704575".to_owned(),
            is_library: false,
            is_prefetch: false,
            key_server_url: String::new(),
            cert_url: String::new(),
            bearer_token: None,
            user_token: None,
        };
        let material = provider
            .acquire_decryption_material(&Client::new(), &req)
            .await
            .expect("acquire Abbel template");
        assert!(matches!(
            material,
            FairPlayDecryptionMaterial::TemariTemplate(_)
        ));
        server.await.expect("Abbel test server");
    }

    fn make_test_certificate() -> Vec<u8> {
        use rand::rngs::OsRng as RandOsRng;
        use rsa::RsaPrivateKey;
        use rsa::pkcs8::{EncodePrivateKey, LineEnding};

        let key = RsaPrivateKey::new(&mut RandOsRng, 2048).expect("generate RSA test key");
        let pem = key.to_pkcs8_pem(LineEnding::LF).expect("RSA key to PEM");
        let key_pair = rcgen::KeyPair::from_pem(&pem).expect("rcgen key pair");
        let cert = rcgen::CertificateParams::new(vec!["amuseic test".to_owned()])
            .expect("certificate params")
            .self_signed(&key_pair)
            .expect("self-signed certificate");
        cert.der().as_ref().to_vec()
    }

    #[test]
    fn kotone_challenge_contains_spc_and_anti_replay_seed() {
        let cert = make_test_certificate();
        let challenge =
            build_kotone_challenge(&cert, "1720704575", "skd://itunes.apple.com/p683167073/c23")
                .expect("build Kotone challenge");
        assert!(!challenge.spc_b64.is_empty());
        assert_eq!(challenge.r1.len(), 44);
        let spc = B64.decode(&challenge.spc_b64).expect("base64 SPC");
        assert!(spc.len() > 32);
    }

    #[test]
    fn kotone_rejects_non_numeric_and_zero_media_ids_and_invalid_uris() {
        assert_eq!(parse_numeric_adam_id("1720704575").unwrap(), 1720704575);
        assert!(parse_numeric_adam_id("0").is_err());
        assert!(parse_numeric_adam_id("").is_err());
        assert!(parse_numeric_adam_id("i.123456789").is_err());
        assert!(parse_numeric_adam_id("ra.978194965").is_err());

        assert!(validate_fairplay_key_uri("skd://itunes.apple.com/p683167073/c23").is_ok());
        assert!(validate_fairplay_key_uri("skd://").is_err());
        assert!(validate_fairplay_key_uri("https://example.com/key").is_err());
        assert!(validate_fairplay_key_uri("skd://bad\nuri").is_err());
    }

    #[test]
    fn key_server_normalization_handles_relative_and_missing_urls() {
        assert_eq!(
            normalize_key_server_url("/v1/hls/streaming-key-delivery"),
            "https://amp-api.music.apple.com/v1/hls/streaming-key-delivery"
        );
        assert_eq!(
            normalize_key_server_url("https://play.itunes.apple.com/fps"),
            "https://play.itunes.apple.com/fps"
        );
        assert_eq!(normalize_key_server_url(""), DEFAULT_APPLE_FPS_URL);
        assert_eq!(
            normalize_cert_url(""),
            "https://s.mzstatic.com/skdtool_2021_certbundle.bin"
        );
    }

    #[test]
    fn fairplay_license_body_selects_endpoint_shape_and_key_system() {
        let flat = build_apple_license_body_for(
            FAIRPLAY_KEY_SYSTEM,
            "https://play.itunes.apple.com/WebObjects/MZPlay.woa/wa/acquireWebPlaybackLicense",
            "CHALLENGE",
            "skd://itunes.apple.com/p683167073/c23",
            "1720704575",
            false,
        );
        assert_eq!(flat["key-system"], FAIRPLAY_KEY_SYSTEM);
        assert_eq!(flat["adamId"], "1720704575");
        assert!(flat.get("streaming-request").is_none());

        let nested = build_apple_license_body_for(
            FAIRPLAY_KEY_SYSTEM,
            "https://amp-api.music.apple.com/v1/hls/streaming-key-delivery?foo=bar",
            "CHALLENGE",
            "skd://itunes.apple.com/p683167073/c23",
            "1720704575",
            false,
        );
        assert_eq!(
            nested["streaming-request"]["streaming-keys"][0]["key-system"],
            FAIRPLAY_KEY_SYSTEM
        );
    }

    #[tokio::test]
    async fn kotone_provider_prefetch_short_circuits_without_network() {
        let provider = KotoneKeyProvider::new();
        assert_eq!(provider.name(), "kotone");
        let req = FairPlayKeyRequest {
            key_uri: "skd://itunes.apple.com/P000000000/s1/e1".to_owned(),
            adam_id: "0".to_owned(),
            is_library: false,
            is_prefetch: true,
            key_server_url: String::new(),
            cert_url: String::new(),
            bearer_token: None,
            user_token: None,
        };
        let key = provider
            .acquire_content_key(&Client::new(), &req)
            .await
            .expect("prefetch key");
        assert_eq!(key, ENHANCED_HLS_PREFETCH_KEY);
    }

    #[tokio::test]
    async fn kotone_provider_posts_store_fps_payload_and_unwraps_ckc() {
        use kotone::ckc::{TAG_ENCRYPTED_CK, TAG_R1};
        use kotone::container::{aes128_cbc_encrypt_nopad, aes128_ecb_encrypt, parse_spc};
        use kotone::session_key::dfunc;
        use kotone::tllv::{TAG_ANTI_REPLAY_SEED, TAG_R2, TAG_SESSION_KEY_R1, parse_tllv_stream};
        use rand::rngs::OsRng as RandOsRng;
        use rsa::RsaPrivateKey;
        use rsa::pkcs8::{EncodePrivateKey, LineEnding};

        let key = RsaPrivateKey::new(&mut RandOsRng, 2048).expect("generate RSA test key");
        let pem = key.to_pkcs8_pem(LineEnding::LF).expect("RSA key to PEM");
        let key_pair = rcgen::KeyPair::from_pem(&pem).expect("rcgen key pair");
        let cert_der = rcgen::CertificateParams::new(vec!["amuseic fps test".to_owned()])
            .expect("certificate params")
            .self_signed(&key_pair)
            .expect("self-signed certificate")
            .der()
            .as_ref()
            .to_vec();
        let expected_ck: [u8; 16] = *b"amuseic-fps-key1";

        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let cert_for_srv = cert_der.clone();
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut socket, _) = listener.accept().await.expect("accept");
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                loop {
                    let n = socket.read(&mut tmp).await.expect("read");
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                    if let Some(hdr_end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&buf[..hdr_end]);
                        let clen = headers
                            .lines()
                            .find_map(|l| {
                                let (k, v) = l.split_once(':')?;
                                k.eq_ignore_ascii_case("content-length")
                                    .then(|| v.trim().parse::<usize>().ok())
                                    .flatten()
                            })
                            .unwrap_or(0);
                        if buf.len() >= hdr_end + 4 + clen {
                            break;
                        }
                    }
                }
                let req_str = String::from_utf8_lossy(&buf);
                if req_str.starts_with("GET /cert ") {
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        cert_for_srv.len()
                    );
                    socket.write_all(hdr.as_bytes()).await.unwrap();
                    socket.write_all(&cert_for_srv).await.unwrap();
                } else if req_str.starts_with("POST /WebObjects/MZPlay.woa/music/fps ") {
                    let (_, body) = req_str.split_once("\r\n\r\n").unwrap();
                    let parsed: Value = serde_json::from_str(body).unwrap();
                    assert_eq!(parsed["offline"], "true");
                    assert_eq!(parsed["adamId"], "12345");
                    assert_eq!(parsed["keyUri"], "skd://itunes.apple.com/p1/c1");
                    let spc = B64.decode(parsed["spc"].as_str().unwrap()).unwrap();
                    let parsed_spc = parse_spc(&spc, None, None, None, Some(&key)).unwrap();
                    let blocks =
                        parse_tllv_stream(parsed_spc.plaintext_tllv.as_deref().unwrap()).unwrap();
                    let r2 = &blocks.iter().find(|b| b.tag == TAG_R2).unwrap().value;
                    let r1_blob = &blocks
                        .iter()
                        .find(|b| b.tag == TAG_SESSION_KEY_R1)
                        .unwrap()
                        .value;
                    let anti_replay = &blocks
                        .iter()
                        .find(|b| b.tag == TAG_ANTI_REPLAY_SEED)
                        .unwrap()
                        .value;
                    let dask = dfunc(r2).unwrap();
                    let plain = kotone::container::aes128_cbc_decrypt_nopad(
                        &dask,
                        &r1_blob[..16],
                        &r1_blob[16..],
                    )
                    .unwrap();
                    let sk = &plain[..16];
                    let r1 = &plain[36..80];

                    let mut payload = Vec::new();
                    let mut pack_slab = |tag: u64, val: &[u8]| {
                        let padded = val.len().div_ceil(16) * 16;
                        payload.extend_from_slice(&tag.to_be_bytes());
                        payload.extend_from_slice(&(padded as u32).to_be_bytes());
                        payload.extend_from_slice(&(val.len() as u32).to_be_bytes());
                        payload.extend_from_slice(val);
                        payload.resize(payload.len() + padded - val.len(), 0);
                    };
                    pack_slab(TAG_R1, r1);
                    let mut ck_val = vec![b'I'; 16];
                    ck_val.extend_from_slice(&aes128_ecb_encrypt(sk, &expected_ck).unwrap());
                    pack_slab(TAG_ENCRYPTED_CK, &ck_val);

                    let ckc_iv = [b'C'; 16];
                    let wrap_key = kotone::ckc::ckc_wrap_key(r1, anti_replay).unwrap();
                    let enc = aes128_cbc_encrypt_nopad(&wrap_key, &ckc_iv, &payload).unwrap();
                    let mut ckc_bytes = Vec::new();
                    ckc_bytes.extend_from_slice(&1u32.to_be_bytes());
                    ckc_bytes.extend_from_slice(&0u32.to_be_bytes());
                    ckc_bytes.extend_from_slice(&ckc_iv);
                    ckc_bytes.extend_from_slice(&(enc.len() as u32).to_be_bytes());
                    ckc_bytes.extend_from_slice(&enc);
                    let resp_body = json!({ "ckc": B64.encode(ckc_bytes) }).to_string();
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        resp_body.len(),
                        resp_body
                    );
                    socket.write_all(hdr.as_bytes()).await.unwrap();
                } else {
                    panic!("unexpected request: {req_str}");
                }
            }
        });

        let provider = KotoneKeyProvider::new();
        let req = FairPlayKeyRequest {
            key_uri: "skd://itunes.apple.com/p1/c1".to_owned(),
            adam_id: "12345".to_owned(),
            is_library: false,
            is_prefetch: false,
            key_server_url: format!("http://{addr}/WebObjects/MZPlay.woa/music/fps"),
            cert_url: format!("http://{addr}/cert"),
            bearer_token: None,
            user_token: None,
        };
        let ck = provider
            .acquire_content_key(&Client::new(), &req)
            .await
            .expect("unwrap CKC");
        assert_eq!(ck, expected_ck);
        server.await.expect("test server");
    }

    fn fairplay_key_disk_temp_path(tag: &str) -> std::path::PathBuf {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let count = COUNTER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!(
            "amuseic-fairplay-{}-{tag}-{count}.json",
            std::process::id()
        ))
    }

    #[test]
    fn fairplay_key_disk_roundtrip_across_instances() {
        let path = fairplay_key_disk_temp_path("roundtrip");
        let key = [7u8; 16];
        let first = FairPlayKeyDiskCache::new(Some(path.clone()));
        first.insert("1720704575", "skd://itunes.apple.com/p1/c1", key);

        let second = FairPlayKeyDiskCache::new(Some(path.clone()));
        assert_eq!(
            second.get("1720704575", "skd://itunes.apple.com/p1/c1"),
            Some(key)
        );
        assert_eq!(
            second.get("1720704575", "skd://itunes.apple.com/p1/c2"),
            None
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn fairplay_key_disk_ignores_corrupt_file() {
        let path = fairplay_key_disk_temp_path("corrupt");
        std::fs::write(&path, b"not valid json").expect("write corrupt cache");

        let cache = FairPlayKeyDiskCache::new(Some(path.clone()));
        assert_eq!(
            cache.get("1720704575", "skd://itunes.apple.com/p1/c1"),
            None
        );

        let key = [9u8; 16];
        cache.insert("1720704575", "skd://itunes.apple.com/p1/c1", key);
        assert_eq!(
            cache.get("1720704575", "skd://itunes.apple.com/p1/c1"),
            Some(key)
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn fairplay_key_disk_caps_entries() {
        let path = fairplay_key_disk_temp_path("cap");
        let cache = FairPlayKeyDiskCache::new(Some(path.clone()));
        for index in 0..=FAIRPLAY_DISK_KEY_LIMIT {
            let mut key = [0u8; 16];
            key[..8].copy_from_slice(&(index as u64).to_be_bytes());
            cache.insert(&format!("adam-{index}"), "skd://cap", key);
        }

        let reloaded = FairPlayKeyDiskCache::new(Some(path.clone()));
        let _ = reloaded.get("adam-0", "skd://cap");
        let guard = reloaded.entries.lock().expect("entries lock");
        let count = guard.as_ref().map(|entries| entries.len()).unwrap_or(0);
        drop(guard);
        assert!(
            count <= FAIRPLAY_DISK_KEY_LIMIT,
            "disk cache cap exceeded: {count}"
        );

        let _ = std::fs::remove_file(&path);
    }
}
