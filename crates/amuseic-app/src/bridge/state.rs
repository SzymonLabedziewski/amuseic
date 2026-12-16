use super::qobject;
use amuseic_api::activity::PlayActivityClient;
use amuseic_api::client::AmpClient;
use amuseic_core::i18n::I18nCatalog;
use amuseic_core::models::PinItem;
use amuseic_musickit::controller::{MusicKitController, PersistedPlaybackState};
use amuseic_musickit::instance::{MusicKitConfig, MusicKitInstance};
use amuseic_musickit::library_store::LibraryStore;
use amuseic_musickit::storekit::{CredentialStore, KeychainWithFallbackStore, StoreKit};
use amuseic_playback::{NativeHlsBackend, PlaybackBackend};
use std::sync::{Arc, Mutex, OnceLock, RwLock as StdRwLock};
use tokio::runtime::Runtime;

pub(super) fn shared_runtime() -> &'static Runtime {
    static RT: OnceLock<Runtime> = OnceLock::new();
    RT.get_or_init(|| Runtime::new().expect("tokio runtime must start"))
}

pub(super) fn shared_client() -> &'static Arc<AmpClient> {
    static CLIENT: OnceLock<Arc<AmpClient>> = OnceLock::new();
    CLIENT.get_or_init(|| {
        let client = Arc::new(AmpClient::new().expect("reqwest client must build"));
        let client_clone = Arc::clone(&client);
        let sk = Arc::clone(shared_storekit());
        let renewer: amuseic_api::client::TokenRenewer = Arc::new(move || {
            let sk = Arc::clone(&sk);
            Box::pin(async move { sk.renew_user_token().await.ok() })
        });
        let signer: amuseic_api::client::AmpRequestSigner =
            Arc::new(move |method, url, headers, body| {
                match shared_hls_backend()
                    .apple_store()
                    .sign_amp_request(method, url, headers, body)
                {
                    Ok(extra) => extra,
                    Err(err) => {
                        log_error("social", &format!("SAP request signing failed: {err}"));
                        Vec::new()
                    }
                }
            });
        shared_runtime().block_on(async {
            client_clone.set_user_token_renewer(Some(renewer)).await;
            client_clone.set_request_signer(Some(signer)).await;
        });
        client
    })
}

pub(super) fn shared_storekit() -> &'static Arc<StoreKit> {
    static SK: OnceLock<Arc<StoreKit>> = OnceLock::new();
    SK.get_or_init(|| {
        let store: Arc<dyn CredentialStore> = Arc::new(KeychainWithFallbackStore::default());
        Arc::new(StoreKit::new("", store))
    })
}

pub(super) fn shared_hls_backend() -> &'static Arc<NativeHlsBackend> {
    static BACKEND: OnceLock<Arc<NativeHlsBackend>> = OnceLock::new();
    BACKEND.get_or_init(|| {
        let _guard = shared_runtime().enter();
        let http = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(10))
            .read_timeout(std::time::Duration::from_secs(30))
            .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15")
            .build()
            .unwrap_or_default();
        Arc::new(NativeHlsBackend::new(http))
    })
}

pub(super) fn shared_cast_manager() -> &'static Arc<amuseic_playback::CastManager> {
    static CAST: OnceLock<Arc<amuseic_playback::CastManager>> = OnceLock::new();
    CAST.get_or_init(|| {
        let _guard = shared_runtime().enter();
        let http = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(10))
            .timeout(std::time::Duration::from_secs(20))
            .user_agent("AMuseic/0.1")
            .build()
            .unwrap_or_default();
        let tap = shared_hls_backend().cast_tap();
        Arc::new(amuseic_playback::CastManager::new(http, tap))
    })
}

pub(super) fn shared_controller() -> &'static Arc<MusicKitController> {
    static CTRL: OnceLock<Arc<MusicKitController>> = OnceLock::new();
    CTRL.get_or_init(|| {
        let _guard = shared_runtime().enter();
        let (sf, _) = current_locale();
        let sk = Arc::clone(shared_storekit());
        let instance = Arc::clone(MusicKitInstance::configure(
            MusicKitConfig {
                storefront: sf,
                autoplay_enabled: true,
                ..Default::default()
            },
            sk,
        ));
        let backend: Arc<dyn PlaybackBackend> = Arc::clone(shared_hls_backend()) as Arc<dyn PlaybackBackend>;
        let http = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(10))
            .timeout(std::time::Duration::from_secs(20))
            .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15")
            .build()
            .unwrap_or_default();
        let activity = PlayActivityClient::new(
            http,
            amuseic_api::activity::DEFAULT_PLAY_ACTIVITY_URL,
        );
        MusicKitController::new(instance, Arc::clone(shared_client()), backend, activity)
    })
}

#[derive(Debug, Clone)]
struct LocaleState {
    storefront: String,
    ui_language: String,
    language: String,
    supported_languages: Vec<String>,
    default_language: Option<String>,
}

fn fallback_storefront_languages(sf: &str) -> &'static [&'static str] {
    match sf {
        "id" => &["id", "en-GB"],
        "us" => &[
            "en-US",
            "es-MX",
            "ar",
            "ru",
            "zh-Hans-CN",
            "fr-FR",
            "ko",
            "pt-BR",
            "vi",
            "zh-Hant-TW",
        ],
        "gb" => &["en-GB"],
        "au" => &["en-AU"],
        "ca" => &["en-CA", "fr-CA"],
        "jp" => &["ja", "en-US"],
        "kr" => &["ko", "en-GB"],
        "cn" => &["zh-Hans-CN", "en-GB"],
        "hk" => &["zh-Hant-HK", "en-GB"],
        "tw" => &["zh-Hant-TW", "en-GB"],
        "fr" => &["fr-FR", "en-GB"],
        "de" => &["de-DE", "en-GB"],
        "ch" => &["de-CH", "fr-FR", "it", "en-GB"],
        "es" => &["es-ES", "en-GB"],
        "mx" => &["es-MX", "en-GB"],
        "it" => &["it", "en-GB"],
        "nl" => &["nl", "en-GB"],
        "br" => &["pt-BR", "en-GB"],
        "pt" => &["pt-PT", "en-GB"],
        "ru" => &["ru", "en-GB"],
        "kz" => &["ru", "en-GB"],
        "th" => &["th", "en-GB"],
        "vn" => &["vi", "en-GB"],
        "tr" => &["tr", "en-GB"],
        "ua" => &["uk", "en-GB"],
        "pl" => &["pl", "en-GB"],
        "se" => &["sv", "en-GB"],
        "dk" => &["da", "en-GB"],
        "fi" => &["fi", "en-GB"],
        "no" => &["nb", "en-GB"],
        "gr" => &["el", "en-GB"],
        "hu" => &["hu", "en-GB"],
        "cz" => &["cs", "en-GB"],
        "sa" => &["ar", "en-GB"],
        "il" => &["he", "en-GB"],
        "in" => &["en-GB", "hi"],
        "my" => &["ms", "en-GB"],
        _ => &["en-GB", "en-US"],
    }
}

fn normalize_amp_language(
    sf: &str,
    requested: &str,
    supported: &[String],
    default_lang: Option<&str>,
) -> String {
    let candidates: Vec<&str> = if !supported.is_empty() {
        supported.iter().map(String::as_str).collect()
    } else {
        fallback_storefront_languages(sf).to_vec()
    };

    let req = requested.trim();
    if !req.is_empty() {
        if let Some(exact) = candidates.iter().find(|t| t.eq_ignore_ascii_case(req)) {
            return (*exact).to_owned();
        }
        let req_base = req.split(['-', '_']).next().unwrap_or(req);
        if let Some(by_base) = candidates.iter().find(|t| {
            t.split(['-', '_'])
                .next()
                .unwrap_or(t)
                .eq_ignore_ascii_case(req_base)
        }) {
            return (*by_base).to_owned();
        }
    }

    if let Some(def) = default_lang.map(str::trim).filter(|s| !s.is_empty()) {
        return def.to_owned();
    }
    candidates.first().copied().unwrap_or("en-GB").to_owned()
}

pub(super) fn detect_system_locale() -> String {
    let mac_lang = qobject::amuseic_preferred_language().to_string();
    if !mac_lang.trim().is_empty() {
        return mac_lang.trim().to_owned();
    }
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && trimmed != "C" && trimmed != "POSIX" {
                let base = trimmed
                    .split('.')
                    .next()
                    .unwrap_or(trimmed)
                    .split('@')
                    .next()
                    .unwrap_or(trimmed);
                if !base.is_empty() {
                    return base.to_owned();
                }
            }
        }
    }
    "en-GB".to_owned()
}

pub(super) fn resolve_startup_locale() -> String {
    if let Some(path) = settings_file_path()
        && path.exists()
    {
        let settings = crate::settings::AppSettings::load_from_path(&path);
        let trimmed = settings.app_language.trim();
        if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("auto") {
            return trimmed.to_owned();
        }
    }
    detect_system_locale()
}

fn resolve_startup_storefront(resolved_lang: &str) -> String {
    if let Some(path) = settings_file_path()
        && path.exists()
    {
        let settings = crate::settings::AppSettings::load_from_path(&path);
        let trimmed = settings.auth_storefront.trim().to_ascii_lowercase();
        if !trimmed.is_empty() {
            return trimmed;
        }
    }
    match resolved_lang {
        "id" => "id",
        "ja" => "jp",
        "ko" => "kr",
        "zh-Hans-CN" => "cn",
        "zh-Hant-HK" => "hk",
        "zh-Hant-TW" => "tw",
        "en-GB" => "gb",
        "en-AU" => "au",
        "fr" => "fr",
        "fr-CA" => "ca",
        "de" => "de",
        "es-ES" => "es",
        "es" => "mx",
        "it" => "it",
        "nl" => "nl",
        "pt-BR" => "br",
        "pt-PT" => "pt",
        "ru" => "ru",
        "th" => "th",
        "vi" => "vn",
        "tr" => "tr",
        "uk" => "ua",
        "pl" => "pl",
        "sv" => "se",
        "da" => "dk",
        "fi" => "fi",
        "nb" => "no",
        "el" => "gr",
        "hu" => "hu",
        "cs" => "cz",
        "ar" => "sa",
        "he" => "il",
        "hi" => "in",
        "ms" => "my",
        _ => amuseic_core::DEFAULT_STOREFRONT,
    }
    .to_owned()
}

fn shared_locale() -> &'static StdRwLock<LocaleState> {
    static LOCALE: OnceLock<StdRwLock<LocaleState>> = OnceLock::new();
    LOCALE.get_or_init(|| {
        let initial = resolve_startup_locale();
        let resolved = I18nCatalog::for_locale(&initial)
            .map(|c| c.locale().to_owned())
            .unwrap_or_else(|_| "en-GB".to_owned());
        let storefront = resolve_startup_storefront(&resolved);
        let api_lang = normalize_amp_language(&storefront, &resolved, &[], None);
        StdRwLock::new(LocaleState {
            storefront,
            ui_language: resolved,
            language: api_lang,
            supported_languages: Vec::new(),
            default_language: None,
        })
    })
}

pub(super) fn current_locale() -> (String, String) {
    let g = shared_locale().read().unwrap_or_else(|e| e.into_inner());
    (g.storefront.clone(), g.language.clone())
}

pub(super) fn set_shared_locale(sf: &str, lang: &str) {
    let mut g = shared_locale().write().unwrap_or_else(|e| e.into_inner());
    let sf_changed = !sf.trim().is_empty() && g.storefront != sf.trim().to_ascii_lowercase();
    if !sf.trim().is_empty() {
        g.storefront = sf.trim().to_ascii_lowercase();
    }
    if sf_changed {
        g.supported_languages.clear();
        g.default_language = None;
    }
    if !lang.trim().is_empty() {
        g.ui_language = lang.trim().to_owned();
    }
    g.language = normalize_amp_language(
        &g.storefront,
        &g.ui_language,
        &g.supported_languages,
        g.default_language.as_deref(),
    );
}

pub(super) async fn sync_storefront_supported_languages(client: &AmpClient) {
    let (_, lang) = current_locale();
    if let Ok(val) = amuseic_api::extended_endpoints::fetch_me_storefront(client, &lang).await
        && let Some(attrs) = val
            .get("data")
            .and_then(|d| d.as_array())
            .and_then(|arr| arr.first())
            .and_then(|item| item.get("attributes"))
    {
        let supported: Vec<String> = attrs
            .get("supportedLanguageTags")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(ToOwned::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let default_lang = attrs
            .get("defaultLanguageTag")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        let mut g = shared_locale().write().unwrap_or_else(|e| e.into_inner());
        if !supported.is_empty() {
            g.supported_languages = supported;
        }
        if default_lang.is_some() {
            g.default_language = default_lang;
        }
        g.language = normalize_amp_language(
            &g.storefront,
            &g.ui_language,
            &g.supported_languages,
            g.default_language.as_deref(),
        );
    }
}

fn session_boot_gate() -> &'static (std::sync::atomic::AtomicBool, tokio::sync::Notify) {
    static GATE: OnceLock<(std::sync::atomic::AtomicBool, tokio::sync::Notify)> = OnceLock::new();
    GATE.get_or_init(|| {
        (
            std::sync::atomic::AtomicBool::new(false),
            tokio::sync::Notify::new(),
        )
    })
}

pub(super) fn mark_session_boot_ready() {
    let (done, notify) = session_boot_gate();
    done.store(true, std::sync::atomic::Ordering::Release);
    notify.notify_waiters();
}

pub(super) async fn wait_for_session_boot() {
    let (done, notify) = session_boot_gate();
    if done.load(std::sync::atomic::Ordering::Acquire) {
        return;
    }
    let _ = tokio::time::timeout(std::time::Duration::from_secs(3), notify.notified()).await;
}

pub(super) fn is_mock_auth_enabled() -> bool {
    std::env::var("AMUSEIC_MOCK_AUTH").is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
}

pub(super) fn mock_auth_state() -> &'static StdRwLock<bool> {
    static MOCK_AUTH: OnceLock<StdRwLock<bool>> = OnceLock::new();
    MOCK_AUTH.get_or_init(|| StdRwLock::new(is_mock_auth_enabled()))
}

pub(super) fn mock_pins_state() -> &'static StdRwLock<Vec<PinItem>> {
    static MOCK_PINS: OnceLock<StdRwLock<Vec<PinItem>>> = OnceLock::new();
    MOCK_PINS.get_or_init(|| {
        StdRwLock::new(vec![
            PinItem {
                id: "l.pin1".into(),
                kind: "library-albums".into(),
                title: "Random Access Memories".into(),
                subtitle: "Daft Punk".into(),
                artwork_url: String::new(),
                route_path: "/library/albums/l.pin1".into(),
                default_action: "play".into(),
                can_edit: true,
                is_explicit: false,
                position_id: "pos-1".into(),
            },
            PinItem {
                id: "p.pin2".into(),
                kind: "library-playlists".into(),
                title: "Late Night Focus".into(),
                subtitle: "Playlist".into(),
                artwork_url: String::new(),
                route_path: "/library/playlist/p.pin2".into(),
                default_action: "shuffle".into(),
                can_edit: true,
                is_explicit: false,
                position_id: "pos-2".into(),
            },
        ])
    })
}

/// Directory holding the app's user data files: Application Support on macOS,
/// APPDATA on Windows, and `~/.config` elsewhere. The crate root's caches read
/// it too, so it is visible outside this module.
pub(crate) fn app_support_dir() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return Some(
                std::path::PathBuf::from(home)
                    .join("Library")
                    .join("Application Support")
                    .join("amuseic"),
            );
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.trim().is_empty() {
                return Some(std::path::PathBuf::from(appdata).join("amuseic"));
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            if !profile.trim().is_empty() {
                return Some(
                    std::path::PathBuf::from(profile)
                        .join(".config")
                        .join("amuseic"),
                );
            }
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return Some(std::path::PathBuf::from(xdg).join("amuseic"));
    }
    std::env::var("HOME")
        .ok()
        .map(|h| std::path::PathBuf::from(h).join(".config").join("amuseic"))
}

pub(super) fn settings_file_path() -> Option<std::path::PathBuf> {
    app_support_dir().map(|dir| dir.join("settings.json"))
}

pub(super) fn shared_library_store() -> &'static Arc<LibraryStore> {
    static STORE: OnceLock<Arc<LibraryStore>> = OnceLock::new();
    STORE.get_or_init(|| Arc::new(LibraryStore::new(app_support_dir())))
}

fn auth_bridge_thread_slot() -> &'static Mutex<Option<cxx_qt::CxxQtThread<qobject::AuthBridge>>> {
    static SLOT: OnceLock<Mutex<Option<cxx_qt::CxxQtThread<qobject::AuthBridge>>>> =
        OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

pub(super) fn register_auth_bridge_thread(qt_thread: cxx_qt::CxxQtThread<qobject::AuthBridge>) {
    if let Ok(mut slot) = auth_bridge_thread_slot().lock() {
        *slot = Some(qt_thread);
    }
}

pub(super) fn current_auth_bridge_thread() -> Option<cxx_qt::CxxQtThread<qobject::AuthBridge>> {
    auth_bridge_thread_slot()
        .lock()
        .ok()
        .and_then(|g| g.clone())
}

pub fn settings_dir_path() -> Option<std::path::PathBuf> {
    settings_file_path().and_then(|p| p.parent().map(std::path::Path::to_path_buf))
}

fn playback_state_file_path() -> Option<std::path::PathBuf> {
    settings_file_path().map(|p| p.with_file_name("playback_state.json"))
}

pub(super) fn search_history_file_path() -> Option<std::path::PathBuf> {
    settings_file_path().map(|p| p.with_file_name("search_history.json"))
}

pub(super) fn load_persisted_playback_state() -> Option<PersistedPlaybackState> {
    let path = playback_state_file_path()?;
    let raw = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub(super) fn save_persisted_playback_state(state: &PersistedPlaybackState) {
    let Some(path) = playback_state_file_path() else {
        return;
    };
    if let Ok(json) = serde_json::to_string(state) {
        let _ = crate::external_lyrics::atomic_write(&path, json.as_bytes());
    }
}

pub(crate) fn log_error(scope: &str, msg: &str) {
    tracing::error!(target: "amuseic", scope = scope, "{msg}");
    eprintln!("[amuseic][ERROR][{scope}] {msg}");
}

pub(crate) fn log_info(scope: &str, msg: &str) {
    tracing::info!(target: "amuseic", scope = scope, "{msg}");
    eprintln!("[amuseic][INFO][{scope}] {msg}");
}

#[unsafe(no_mangle)]
pub extern "C" fn amuseic_cast_push_video_frame(
    rgba: *const u8,
    len: usize,
    width: u32,
    height: u32,
) {
    if rgba.is_null() || len == 0 {
        return;
    }
    let slice = unsafe { std::slice::from_raw_parts(rgba, len) };
    shared_cast_manager().push_video_frame(slice, width, height);
}

static LOCAL_CAST_FLAG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_local_cast_flag(enabled: bool) {
    LOCAL_CAST_FLAG.store(enabled, std::sync::atomic::Ordering::SeqCst);
}

pub fn is_local_cast_flag_enabled() -> bool {
    LOCAL_CAST_FLAG.load(std::sync::atomic::Ordering::Relaxed)
}
