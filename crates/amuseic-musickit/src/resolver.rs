use crate::media_item::MediaItem;
use crate::storekit::StoreKit;
use amuseic_api::client::AmpClient;
use amuseic_api::query::AmpQuery;
use amuseic_playback::hls::{HlsPlaylist, parse_m3u8};
use amuseic_playback::{AudioFormat, AudioQuality};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use thiserror::Error;

#[derive(Debug, Clone, Default)]
pub struct ResolverOptions {
    pub preview_only: bool,
    pub has_subscription: bool,
    pub drm_available: bool,
    pub hls_encryption: Option<String>,
    pub hls_enhanced_asset: bool,
    pub preferred_encoding: String,
    pub preferred_bitrate: u32,
}

impl ResolverOptions {
    pub fn new_preview_or_stream(has_subscription: bool, drm_available: bool) -> Self {
        Self {
            preview_only: false,
            has_subscription,
            drm_available,
            hls_encryption: Some("CBC".into()),
            hls_enhanced_asset: drm_available,
            preferred_encoding: "cbcp".into(),
            preferred_bitrate: 256,
        }
    }

    pub fn with_audio_quality(mut self, quality: AudioQuality) -> Self {
        self.hls_enhanced_asset = self.drm_available && quality.requests_enhanced_hls();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedAsset {
    pub url: String,
    pub is_preview: bool,
    pub audio_format: AudioFormat,
    pub requires_drm: bool,
    pub key_server_url: Option<String>,
    pub fairplay_cert_url: Option<String>,
    pub widevine_cert_url: Option<String>,
    pub hls_session_data: HashMap<String, String>,
    pub fallback_preview_url: Option<String>,
    #[serde(default)]
    pub fallback_reason: Option<String>,
    #[serde(default)]
    pub resolved_adam_id: Option<String>,
    #[serde(default)]
    pub resolved_is_library: bool,
}

#[derive(Debug, Error)]
pub enum ResolverError {
    #[error("subscription required to resolve full catalog asset (mk-154)")]
    SubscriptionRequired,
    #[error("access denied to asset (mk-154): {0}")]
    AccessDenied(String),
    #[error("age verification required")]
    AgeVerificationRequired,
    #[error("server error resolving asset (mk-153): {0}")]
    ServerError(String),
    #[error("no playable asset or preview URL available for item {0}")]
    AssetUnavailable(String),
    #[error("AMP API error: {0}")]
    Api(String),
}

fn normalize_default_master_url(url: &str) -> String {
    let Some(m3u8_idx) = url.find(".m3u8") else {
        return url.to_owned();
    };
    let prefix = &url[..m3u8_idx];
    let Some(slash_idx) = prefix.rfind('/') else {
        return url.to_owned();
    };
    let filename = &prefix[slash_idx + 1..];
    if let Some(rest) = filename.strip_prefix('P')
        && let Some(underscore_idx) = rest.find('_')
    {
        let digits = &rest[..underscore_idx];
        if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
            return format!(
                "{}P{}_default{}",
                &url[..slash_idx + 1],
                digits,
                &url[m3u8_idx..]
            );
        }
    }
    url.to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ResolvedAssetKey {
    item_id: String,
    catalog_id: Option<String>,
    is_library: bool,
    preview_only: bool,
    has_subscription: bool,
    drm_available: bool,
    hls_enhanced_asset: bool,
    lang: String,
}

impl ResolvedAssetKey {
    fn from_parts(item: &MediaItem, options: &ResolverOptions, lang: &str) -> Self {
        Self {
            item_id: item.id.clone(),
            catalog_id: item.play_params.catalog_id.clone(),
            is_library: item.is_library_item(),
            preview_only: options.preview_only,
            has_subscription: options.has_subscription,
            drm_available: options.drm_available,
            hls_enhanced_asset: options.hls_enhanced_asset,
            lang: lang.to_owned(),
        }
    }
}

const RESOLVED_ASSET_TTL: Duration = Duration::from_secs(300);

#[derive(Debug, Default, Clone)]
pub struct MKPlayableAssetResolver {
    cache: Arc<Mutex<HashMap<ResolvedAssetKey, (Instant, ResolvedAsset)>>>,
}

impl MKPlayableAssetResolver {
    fn cached(&self, key: &ResolvedAssetKey, now: Instant) -> Option<ResolvedAsset> {
        let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let (stored_at, asset) = cache.get(key)?;
        if now.duration_since(*stored_at) < RESOLVED_ASSET_TTL {
            Some(asset.clone())
        } else {
            None
        }
    }

    fn store(&self, key: &ResolvedAssetKey, asset: &ResolvedAsset, now: Instant) {
        if asset.is_preview {
            return;
        }
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if cache.len() >= 64 {
            cache.retain(|_, (stored_at, _)| now.duration_since(*stored_at) < RESOLVED_ASSET_TTL);
            if cache.len() >= 64 {
                cache.clear();
            }
        }
        cache.insert(key.clone(), (now, asset.clone()));
    }

    pub fn clear_cache(&self) {
        self.cache.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    pub async fn resolve_asset_cached(
        &self,
        item: &MediaItem,
        options: &ResolverOptions,
        client: &AmpClient,
        storekit: &StoreKit,
        lang: &str,
    ) -> Result<ResolvedAsset, ResolverError> {
        if item.id.is_empty() {
            return self
                .resolve_asset(item, options, client, storekit, lang)
                .await;
        }
        let key = ResolvedAssetKey::from_parts(item, options, lang);
        if let Some(asset) = self.cached(&key, Instant::now()) {
            return Ok(asset);
        }
        let asset = self
            .resolve_asset(item, options, client, storekit, lang)
            .await?;
        self.store(&key, &asset, Instant::now());
        Ok(asset)
    }

    pub fn should_play_preview(item: &MediaItem, options: &ResolverOptions) -> bool {
        if item.is_live
            || !item.play_params.raw_asset_url.is_empty()
            || item.is_uts
            || item.is_library_item()
        {
            return false;
        }
        if options.preview_only || !item.is_playable {
            return true;
        }
        if !options.has_subscription {
            return true;
        }
        if item.play_params.has_drm == Some(false) {
            return false;
        }
        !options.drm_available && !item.preview_url.is_empty()
    }

    pub fn parse_play_assets_response(
        body: &Value,
        fallback_preview: Option<String>,
    ) -> Result<ResolvedAsset, ResolverError> {
        let asset = body
            .pointer("/results/assets/0")
            .or_else(|| body.pointer("/data/0"))
            .ok_or_else(|| ResolverError::AssetUnavailable("missing results.assets[0]".into()))?;
        let url = asset
            .get("url")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ResolverError::AssetUnavailable("missing asset url".into()))?
            .to_owned();
        let key_server_url = asset
            .get("keyServerUrl")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let fairplay_cert_url = asset
            .get("fairPlayKeyCertificateUrl")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let widevine_cert_url = asset
            .get("widevineKeyCertificateUrl")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        let requires_drm = key_server_url.is_some() || url.contains("MZPlay.woa/hls");
        Ok(ResolvedAsset {
            url,
            is_preview: false,
            audio_format: AudioFormat::Aac,
            requires_drm,
            key_server_url,
            fairplay_cert_url,
            widevine_cert_url,
            hls_session_data: HashMap::new(),
            fallback_preview_url: fallback_preview,
            fallback_reason: None,
            resolved_adam_id: None,
            resolved_is_library: false,
        })
    }

    pub fn parse_mzplay_response(
        body: &Value,
        encoding: &str,
        bitrate: u32,
        fallback_preview: Option<String>,
    ) -> Result<ResolvedAsset, ResolverError> {
        let song = body
            .pointer("/songList/0")
            .ok_or_else(|| ResolverError::AssetUnavailable("missing songList[0]".into()))?;
        let key_server_url = song
            .get("hls-key-server-url")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let fairplay_cert_url = song
            .get("hls-key-cert-url")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let widevine_cert_url = song
            .get("widevine-cert-url")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        if let Some(hls) = song
            .get("hls-playlist-url")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            return Ok(ResolvedAsset {
                url: hls.to_owned(),
                is_preview: false,
                audio_format: AudioFormat::Aac,
                requires_drm: true,
                key_server_url,
                fairplay_cert_url,
                widevine_cert_url,
                hls_session_data: HashMap::new(),
                fallback_preview_url: fallback_preview,
                fallback_reason: None,
                resolved_adam_id: None,
                resolved_is_library: false,
            });
        }
        let enc = if encoding.is_empty() {
            "cbcp"
        } else {
            encoding
        };
        let br = if bitrate == 0 { 64 } else { bitrate };
        let suffix = format!("{enc}{br}");

        let assets = song
            .get("assets")
            .and_then(Value::as_array)
            .ok_or_else(|| ResolverError::AssetUnavailable("missing songList[0].assets".into()))?;

        let chosen = assets
            .iter()
            .find(|a| {
                a.get("flavor")
                    .and_then(Value::as_str)
                    .is_some_and(|f| f.ends_with(&suffix))
            })
            .or_else(|| assets.first())
            .ok_or_else(|| ResolverError::AssetUnavailable("empty songList[0].assets".into()))?;

        let url = chosen
            .get("URL")
            .or_else(|| chosen.get("url"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ResolverError::AssetUnavailable("missing asset URL".into()))?
            .to_owned();

        Ok(ResolvedAsset {
            url,
            is_preview: false,
            audio_format: AudioFormat::Aac,
            requires_drm: true,
            key_server_url,
            fairplay_cert_url,
            widevine_cert_url,
            hls_session_data: HashMap::new(),
            fallback_preview_url: fallback_preview,
            fallback_reason: None,
            resolved_adam_id: None,
            resolved_is_library: false,
        })
    }

    pub fn parse_ext_x_session_data(base_url: &str, m3u8: &str) -> HashMap<String, String> {
        match parse_m3u8(base_url, m3u8) {
            Ok(HlsPlaylist::Master { session_data, .. })
            | Ok(HlsPlaylist::Media { session_data, .. }) => session_data,
            Err(_) => HashMap::new(),
        }
    }

    pub async fn resolve_asset(
        &self,
        item: &MediaItem,
        options: &ResolverOptions,
        client: &AmpClient,
        storekit: &StoreKit,
        lang: &str,
    ) -> Result<ResolvedAsset, ResolverError> {
        let fallback_preview = (!item.preview_url.is_empty()).then(|| item.preview_url.clone());

        if Self::should_play_preview(item, options) {
            if let Some(prev) = fallback_preview.clone() {
                let reason = if options.preview_only {
                    None
                } else if !options.has_subscription
                    && !item.is_live
                    && !item.is_library_item()
                    && !item.is_uts
                {
                    Some(
                        "Not signed in with an active Apple Music subscription (using preview)"
                            .into(),
                    )
                } else if !options.drm_available {
                    Some("No Widevine .wvd CDM loaded (using preview)".into())
                } else {
                    None
                };
                return Ok(ResolvedAsset {
                    url: prev,
                    is_preview: true,
                    audio_format: AudioFormat::Aac,
                    requires_drm: false,
                    key_server_url: None,
                    fairplay_cert_url: None,
                    widevine_cert_url: None,
                    hls_session_data: HashMap::new(),
                    fallback_preview_url: Some(item.preview_url.clone()),
                    fallback_reason: reason,
                    resolved_adam_id: None,
                    resolved_is_library: false,
                });
            }
            if options.preview_only {
                return Err(ResolverError::AssetUnavailable(item.id.clone()));
            }
        }

        if !item.play_params.raw_asset_url.is_empty() {
            if item.is_uts {
                let sep = if item.play_params.raw_asset_url.contains('?') {
                    '&'
                } else {
                    '?'
                };
                let uts_url = format!(
                    "{}{}webbrowser=true&supportsInterstitials=true",
                    item.play_params.raw_asset_url, sep
                );
                let hls_session_data = match client.http().get(&uts_url).send().await {
                    Ok(resp) if resp.status().is_success() => match resp.text().await {
                        Ok(m3u8) => Self::parse_ext_x_session_data(&uts_url, &m3u8),
                        Err(_) => HashMap::new(),
                    },
                    _ => HashMap::new(),
                };
                return Ok(ResolvedAsset {
                    url: uts_url,
                    is_preview: false,
                    audio_format: AudioFormat::Aac,
                    requires_drm: false,
                    key_server_url: None,
                    fairplay_cert_url: None,
                    widevine_cert_url: None,
                    hls_session_data,
                    fallback_preview_url: fallback_preview,
                    fallback_reason: None,
                    resolved_adam_id: None,
                    resolved_is_library: false,
                });
            }
            return Ok(ResolvedAsset {
                url: item.play_params.raw_asset_url.clone(),
                is_preview: false,
                audio_format: AudioFormat::Aac,
                requires_drm: false,
                key_server_url: None,
                fairplay_cert_url: None,
                widevine_cert_url: None,
                hls_session_data: HashMap::new(),
                fallback_preview_url: fallback_preview,
                fallback_reason: None,
                resolved_adam_id: None,
                resolved_is_library: false,
            });
        }

        let is_live = item.is_live || item.kind == "stations";
        let item_id = if !item.play_params.id.is_empty() {
            item.play_params.id.as_str()
        } else {
            item.id.as_str()
        };
        let normalized_kind = match item.play_params.kind.as_str() {
            "songs" => "song",
            "library-songs" => "library-song",
            "music-videos" => "musicVideo",
            "library-music-videos" => "library-music-video",
            "uploaded-videos" => "uploadedVideo",
            "uploaded-audios" => "uploadedAudio",
            "stations" => "radioStation",
            other => other,
        };

        let mut asset_candidates: Vec<(String, String, Option<String>)> = Vec::new();
        if item.is_library_item() && !is_live {
            let cat_id = item
                .play_params
                .catalog_id
                .clone()
                .filter(|s| !s.is_empty())
                .or_else(|| item_id.strip_prefix("a.").map(ToOwned::to_owned));
            if !item_id.is_empty() {
                asset_candidates.push((item_id.to_owned(), "song".to_owned(), cat_id.clone()));
                if normalized_kind != "song" && !normalized_kind.is_empty() {
                    asset_candidates.push((
                        item_id.to_owned(),
                        normalized_kind.to_owned(),
                        cat_id.clone(),
                    ));
                }
            }
            if let Some(cid) = cat_id.as_deref()
                && cid != item_id
            {
                asset_candidates.push((cid.to_owned(), "song".to_owned(), None));
            }
        } else {
            asset_candidates.push((item_id.to_owned(), normalized_kind.to_owned(), None));
        }

        // For live/3rd-party radio stations, Apple's MusicKit forwards EVERY field
        // of attributes.playParams   to /v1/play/assets?keyFormat=web
        let mut station_play_params: Vec<(String, String)> = Vec::new();
        if is_live && !item_id.is_empty() {
            let sf = storekit.storefront_country_code().await;
            let sf_code = if sf.trim().is_empty() {
                "us"
            } else {
                sf.trim()
            };
            let sq = AmpQuery::new(lang).without_format_map().without_art_url();
            if let Ok(sbody) = client
                .get_json(&format!("/v1/catalog/{sf_code}/stations/{item_id}"), &sq)
                .await
            {
                let pp = sbody.pointer("/data/0/attributes/playParams").or_else(|| {
                    sbody.pointer(&format!(
                        "/resources/stations/{item_id}/attributes/playParams"
                    ))
                });
                if let Some(obj) = pp.and_then(Value::as_object) {
                    for (k, v) in obj {
                        let val_str = match v {
                            Value::String(s) => s.clone(),
                            Value::Bool(b) => b.to_string(),
                            Value::Number(n) => n.to_string(),
                            _ => continue,
                        };
                        if !val_str.is_empty() {
                            station_play_params.push((k.clone(), val_str));
                        }
                    }
                }
            }
        }

        let mut errs: Vec<String> = Vec::new();
        for (cand_id, cand_kind, cand_cat_id) in asset_candidates {
            let mut q = AmpQuery::new(lang).without_format_map().without_art_url();
            if !cand_id.is_empty() {
                q = q.param("id", &cand_id);
            }
            if !cand_kind.is_empty() {
                q = q.param("kind", &cand_kind);
            }
            if let Some(cid) = cand_cat_id.as_deref() {
                q = q.param("isLibrary", "true").param("catalogId", cid);
            } else if item.is_library_item() && !is_live && cand_id == item_id {
                q = q.param("isLibrary", "true");
            }

            if is_live {
                for (k, v) in &station_play_params {
                    q = q.param(k.as_str(), v.as_str());
                }
                q = q.param("keyFormat", "web");
            } else {
                if !options.has_subscription
                    && !storekit.authorization_status().await.is_authorized()
                {
                    if let Some(prev) = fallback_preview {
                        return Ok(ResolvedAsset {
                            url: prev,
                            is_preview: true,
                            audio_format: AudioFormat::Aac,
                            requires_drm: false,
                            key_server_url: None,
                            fairplay_cert_url: None,
                            widevine_cert_url: None,
                            hls_session_data: HashMap::new(),
                            fallback_preview_url: None,
                            fallback_reason: Some(
                                "Sign in required for full track playback (using preview)".into(),
                            ),
                            resolved_adam_id: None,
                            resolved_is_library: false,
                        });
                    }
                    return Err(ResolverError::SubscriptionRequired);
                }
                q = q.param("includeLicenseUrls", "true").param(
                    "hlsEncryption",
                    options.hls_encryption.as_deref().unwrap_or("CBC"),
                );
                if options.hls_enhanced_asset {
                    q = q.param("hlsProfile", "enhancedHls");
                }
            }

            match client.get_json("/v1/play/assets", &q).await {
                Ok(body) => {
                    match Self::parse_play_assets_response(&body, fallback_preview.clone()) {
                        Ok(mut resolved) => {
                            let resolved_is_lib =
                                cand_id == item_id && item.is_library_item() && !is_live;
                            if options.hls_enhanced_asset {
                                resolved.url = normalize_default_master_url(&resolved.url);
                            }
                            resolved.resolved_adam_id = Some(cand_id.clone());
                            resolved.resolved_is_library = resolved_is_lib;
                            eprintln!(
                                "[amuseic-drm] /v1/play/assets OK: url={} cand_id={} is_lib={} enhanced={} key_server={:?} wv_cert={:?} fp_cert={:?}",
                                resolved.url,
                                cand_id,
                                resolved_is_lib,
                                options.hls_enhanced_asset,
                                resolved.key_server_url,
                                resolved.widevine_cert_url,
                                resolved.fairplay_cert_url
                            );
                            if resolved.requires_drm
                                && !options.drm_available
                                && let Some(prev) = fallback_preview
                            {
                                return Ok(ResolvedAsset {
                                    url: prev,
                                    is_preview: true,
                                    audio_format: AudioFormat::Aac,
                                    requires_drm: false,
                                    key_server_url: resolved.key_server_url,
                                    fairplay_cert_url: resolved.fairplay_cert_url,
                                    widevine_cert_url: resolved.widevine_cert_url,
                                    hls_session_data: HashMap::new(),
                                    fallback_preview_url: None,
                                    fallback_reason: Some(
                                        "No Widevine .wvd CDM loaded (using preview)".into(),
                                    ),
                                    resolved_adam_id: Some(cand_id),
                                    resolved_is_library: resolved_is_lib,
                                });
                            }
                            return Ok(resolved);
                        }
                        Err(err) => {
                            errs.push(format!("play/assets({cand_kind}) parse: {err}"));
                        }
                    }
                }
                Err(amuseic_api::client::ApiError::BadStatus {
                    status: 500, body, ..
                }) => {
                    errs.push(format!("mk-153 SERVER_ERROR: {body}"));
                }
                Err(amuseic_api::client::ApiError::BadStatus {
                    status: 403, body, ..
                }) => {
                    if body.contains(r#""40303""#) || body.contains("40303") {
                        return Err(ResolverError::SubscriptionRequired);
                    }
                    errs.push(format!("mk-154 ACCESS_DENIED: {body}"));
                }
                Err(err) => {
                    errs.push(format!("mk-155 play/assets({cand_kind}): {err}"));
                }
            }
        }

        if !is_live {
            match Self::resolve_mzplay_web_asset(
                item,
                client,
                storekit,
                &options.preferred_encoding,
                options.preferred_bitrate,
                fallback_preview.clone(),
            )
            .await
            {
                Ok(resolved) => return Ok(resolved),
                Err(err) => {
                    errs.push(format!("MZPlay: {err}"));
                }
            }
        }

        let reason = (!errs.is_empty()).then(|| errs.join(" | "));
        if let Some(prev) = fallback_preview {
            return Ok(ResolvedAsset {
                url: prev,
                is_preview: true,
                audio_format: AudioFormat::Aac,
                requires_drm: false,
                key_server_url: None,
                fairplay_cert_url: None,
                widevine_cert_url: None,
                hls_session_data: HashMap::new(),
                fallback_preview_url: None,
                fallback_reason: reason,
                resolved_adam_id: None,
                resolved_is_library: false,
            });
        }

        Err(ResolverError::AssetUnavailable(
            reason.unwrap_or_else(|| item.id.clone()),
        ))
    }

    fn mzplay_web_asset_payload(item: &MediaItem) -> Value {
        let raw_id = if !item.play_params.id.is_empty() {
            item.play_params.id.as_str()
        } else {
            item.id.as_str()
        };
        let mut payload = serde_json::Map::new();
        if item.is_library_item() {
            if let Some(pur_id) = item
                .play_params
                .purchased_id
                .as_deref()
                .filter(|s| !s.is_empty())
            {
                payload.insert("purchaseAdamId".into(), Value::String(pur_id.to_owned()));
            }
            if let Some(stripped) = raw_id.strip_prefix("a.") {
                payload.insert(
                    "subscriptionAdamId".into(),
                    Value::String(stripped.to_owned()),
                );
            } else if let Some(cat_id) = item
                .play_params
                .catalog_id
                .as_deref()
                .filter(|s| !s.is_empty())
            {
                payload.insert(
                    "subscriptionAdamId".into(),
                    Value::String(cat_id.to_owned()),
                );
            }
            let is_uli = raw_id.split_once('.').is_some_and(|(pfx, rest)| {
                matches!(pfx, "a" | "i" | "l" | "p")
                    && !rest.is_empty()
                    && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            });
            if is_uli {
                payload.insert(
                    "universalLibraryId".into(),
                    Value::String(raw_id.to_owned()),
                );
            }
        } else {
            payload.insert("salableAdamId".into(), Value::String(raw_id.to_owned()));
        }
        Value::Object(payload)
    }

    async fn resolve_mzplay_web_asset(
        item: &MediaItem,
        client: &AmpClient,
        storekit: &StoreKit,
        preferred_encoding: &str,
        preferred_bitrate: u32,
        fallback_preview: Option<String>,
    ) -> Result<ResolvedAsset, ResolverError> {
        let dev = client
            .developer_token(false)
            .await
            .map_err(|e| ResolverError::Api(e.to_string()))?;
        let user_tok = storekit
            .user_token()
            .await
            .ok_or(ResolverError::SubscriptionRequired)?;

        let payload = Self::mzplay_web_asset_payload(item);

        let resp = client
            .http()
            .post("https://play.itunes.apple.com/WebObjects/MZPlay.woa/wa/webPlayback")
            .header("Authorization", format!("Bearer {dev}"))
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .header("X-Apple-Music-User-Token", &user_tok)
            .header("Origin", "https://music.apple.com")
            .header("Referer", "https://music.apple.com/")
            .json(&payload)
            .send()
            .await
            .map_err(|e| ResolverError::Api(format!("webPlayback HTTP: {e}")))?;

        let status = resp.status();
        let body: Value = resp
            .json()
            .await
            .map_err(|e| ResolverError::Api(format!("webPlayback JSON ({status}): {e}")))?;
        if let Some(ft) = body.get("failureType").and_then(Value::as_str) {
            if ft.eq_ignore_ascii_case("AGE_VERIFICATION_REQUIRED") || ft == "3061" {
                return Err(ResolverError::AgeVerificationRequired);
            }
            return Err(ResolverError::Api(format!("webPlayback failureType={ft}")));
        }

        Self::parse_mzplay_response(
            &body,
            preferred_encoding,
            preferred_bitrate,
            fallback_preview,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media_item::PlayParams;

    #[test]
    fn should_play_preview_matches_dev_dnib_precedence_and_has_drm() {
        let opts_preview_no_drm = ResolverOptions {
            preview_only: true,
            has_subscription: false,
            drm_available: false,
            ..Default::default()
        };

        let live_station = MediaItem {
            id: "ra.1".into(),
            kind: "stations".into(),
            is_live: true,
            is_playable: false,
            preview_url: "https://example.com/p.m4a".into(),
            ..Default::default()
        };
        assert!(!MKPlayableAssetResolver::should_play_preview(
            &live_station,
            &opts_preview_no_drm
        ));

        let lib_item = MediaItem {
            id: "i.1".into(),
            kind: "library-songs".into(),
            is_playable: true,
            preview_url: "https://example.com/p.m4a".into(),
            play_params: PlayParams {
                is_library: true,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(!MKPlayableAssetResolver::should_play_preview(
            &lib_item,
            &opts_preview_no_drm
        ));

        let drm_free = MediaItem {
            id: "123".into(),
            kind: "songs".into(),
            is_playable: true,
            preview_url: "https://example.com/p.m4a".into(),
            play_params: PlayParams {
                has_drm: Some(false),
                ..Default::default()
            },
            ..Default::default()
        };
        let opts_sub_no_drm = ResolverOptions {
            preview_only: false,
            has_subscription: true,
            drm_available: false,
            ..Default::default()
        };
        assert!(!MKPlayableAssetResolver::should_play_preview(
            &drm_free,
            &opts_sub_no_drm
        ));
    }

    #[test]
    fn mzplay_payload_matches_dev_dnib_yv() {
        let a_item = MediaItem {
            id: "a.999".into(),
            kind: "library-songs".into(),
            play_params: PlayParams {
                id: "a.999".into(),
                is_library: true,
                catalog_id: Some("111".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        let p = MKPlayableAssetResolver::mzplay_web_asset_payload(&a_item);
        assert_eq!(p["subscriptionAdamId"], "999");
        assert_eq!(p["universalLibraryId"], "a.999");

        let non_uli_item = MediaItem {
            id: "12345".into(),
            kind: "library-songs".into(),
            play_params: PlayParams {
                id: "12345".into(),
                is_library: true,
                catalog_id: Some("12345".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        let p2 = MKPlayableAssetResolver::mzplay_web_asset_payload(&non_uli_item);
        assert!(p2.get("universalLibraryId").is_none());
    }

    fn test_item(id: &str) -> MediaItem {
        MediaItem {
            id: id.into(),
            kind: "songs".into(),
            play_params: PlayParams {
                id: id.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn test_asset(is_preview: bool) -> ResolvedAsset {
        ResolvedAsset {
            url: format!("https://example.com/{is_preview}.m3u8"),
            is_preview,
            audio_format: AudioFormat::Aac,
            requires_drm: false,
            key_server_url: None,
            fairplay_cert_url: None,
            widevine_cert_url: None,
            hls_session_data: HashMap::new(),
            fallback_preview_url: None,
            fallback_reason: None,
            resolved_adam_id: None,
            resolved_is_library: false,
        }
    }

    #[test]
    fn cache_returns_asset_before_ttl() {
        let resolver = MKPlayableAssetResolver::default();
        let item = test_item("123");
        let opts = ResolverOptions::new_preview_or_stream(true, true);
        let key = ResolvedAssetKey::from_parts(&item, &opts, "en-GB");
        let t0 = Instant::now();
        let asset = test_asset(false);
        resolver.store(&key, &asset, t0);
        assert_eq!(
            resolver.cached(&key, t0 + Duration::from_secs(299)),
            Some(asset)
        );
    }

    #[test]
    fn cache_expires_after_ttl() {
        let resolver = MKPlayableAssetResolver::default();
        let item = test_item("123");
        let opts = ResolverOptions::new_preview_or_stream(true, true);
        let key = ResolvedAssetKey::from_parts(&item, &opts, "en-GB");
        let t0 = Instant::now();
        resolver.store(&key, &test_asset(false), t0);
        assert_eq!(resolver.cached(&key, t0 + Duration::from_secs(301)), None);
    }

    #[test]
    fn cache_misses_for_different_key() {
        let resolver = MKPlayableAssetResolver::default();
        let item = test_item("123");
        let opts = ResolverOptions::new_preview_or_stream(true, true);
        let key = ResolvedAssetKey::from_parts(&item, &opts, "en-GB");
        let t0 = Instant::now();
        resolver.store(&key, &test_asset(false), t0);

        let other_quality = ResolverOptions {
            hls_enhanced_asset: !opts.hls_enhanced_asset,
            ..opts.clone()
        };
        let quality_key = ResolvedAssetKey::from_parts(&item, &other_quality, "en-GB");
        assert_eq!(
            resolver.cached(&quality_key, t0 + Duration::from_secs(1)),
            None
        );

        let other_sub = ResolverOptions {
            has_subscription: !opts.has_subscription,
            ..opts.clone()
        };
        let sub_key = ResolvedAssetKey::from_parts(&item, &other_sub, "en-GB");
        assert_eq!(resolver.cached(&sub_key, t0 + Duration::from_secs(1)), None);
    }

    #[test]
    fn store_skips_preview_assets() {
        let resolver = MKPlayableAssetResolver::default();
        let item = test_item("123");
        let opts = ResolverOptions::new_preview_or_stream(true, true);
        let key = ResolvedAssetKey::from_parts(&item, &opts, "en-GB");
        let t0 = Instant::now();
        resolver.store(&key, &test_asset(true), t0);
        assert_eq!(resolver.cached(&key, t0 + Duration::from_secs(1)), None);
    }

    #[test]
    fn cache_evicts_when_full() {
        let resolver = MKPlayableAssetResolver::default();
        let opts = ResolverOptions::default();
        let t0 = Instant::now();
        for i in 0..65 {
            let item = test_item(&format!("{i}"));
            let key = ResolvedAssetKey::from_parts(&item, &opts, "en-GB");
            resolver.store(&key, &test_asset(false), t0);
        }
        let len = resolver
            .cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len();
        assert!(len <= 64);
    }
}
