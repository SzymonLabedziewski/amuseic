use super::qobject;
use amuseic_api::activity::PlayActivityClient;
use amuseic_api::client::AmpClient;
use amuseic_api::endpoints;
use amuseic_core::i18n::I18nCatalog;
use amuseic_core::models::{LockupItem, PinItem};
use amuseic_musickit::controller::{MusicKitController, PersistedPlaybackState};
use amuseic_musickit::instance::{MusicKitConfig, MusicKitInstance};
use amuseic_musickit::library_store::{
    LibraryCollection, LibraryDetailKind, LibraryProbeSnapshot, LibraryStore, LibrarySyncProgress,
    RECENTLY_ADDED_PROBE_LIMIT, now_unix_secs,
};
use amuseic_musickit::storekit::{CredentialStore, KeychainWithFallbackStore, StoreKit};
use amuseic_playback::{NativeHlsBackend, PlaybackBackend};
use cxx_qt_lib::QString;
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

fn current_auth_bridge_thread() -> Option<cxx_qt::CxxQtThread<qobject::AuthBridge>> {
    auth_bridge_thread_slot()
        .lock()
        .ok()
        .and_then(|g| g.clone())
}

static LIBRARY_SYNC_IN_FLIGHT: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static LIBRARY_SYNC_PERIODIC_STARTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Bumped on sign-out so a sync started by the previous account stops writing
/// its snapshot and state after the session has moved on.
static LIBRARY_SYNC_EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

const PERIODIC_SYNC_INTERVAL_SECS: u64 = 15 * 60;

fn library_sync_is_current(epoch: u64) -> bool {
    LIBRARY_SYNC_EPOCH.load(std::sync::atomic::Ordering::Acquire) == epoch
}

pub(crate) fn library_sync_state() -> &'static str {
    let progress = shared_library_store().progress();
    if progress.active {
        "building"
    } else if progress.last_sync_unix > 0 && progress.error.is_empty() {
        "ready"
    } else {
        "idle"
    }
}

fn publish_library_sync_progress(progress: LibrarySyncProgress) {
    shared_library_store().set_progress(progress.clone());
    if let Some(qt_thread) = current_auth_bridge_thread() {
        let _ = qt_thread.queue(move |mut qobj| {
            qobj.as_mut().set_library_sync_active(progress.active);
            qobj.as_mut()
                .set_library_sync_stage(QString::from(&progress.stage));
            qobj.as_mut().set_library_sync_progress(progress.progress);
            qobj.as_mut()
                .set_library_sync_completed_steps(progress.completed_steps as i32);
            qobj.as_mut()
                .set_library_sync_total_steps(progress.total_steps as i32);
            qobj.as_mut()
                .set_library_sync_last_unix(progress.last_sync_unix as i64);
            qobj.as_mut()
                .set_library_sync_error(QString::from(&progress.error));
        });
    }
}

fn publish_library_refresh(playlists: Option<Vec<LockupItem>>) {
    if let Some(qt_thread) = current_auth_bridge_thread() {
        let playlists_json = playlists.and_then(|items| serde_json::to_string(&items).ok());
        let _ = qt_thread.queue(move |mut qobj| {
            if let Some(json) = playlists_json {
                qobj.as_mut().set_playlists_json(QString::from(&json));
            }
            let next = qobj.as_ref().library_revision.wrapping_add(1);
            qobj.as_mut().set_library_revision(next);
        });
    }
}

fn ensure_periodic_library_sync(epoch: u64) {
    if LIBRARY_SYNC_PERIODIC_STARTED.swap(true, std::sync::atomic::Ordering::AcqRel) {
        return;
    }
    shared_runtime().spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(PERIODIC_SYNC_INTERVAL_SECS)).await;
            if !library_sync_is_current(epoch) {
                return;
            }
            if shared_client().has_user_token().await {
                spawn_library_sync(false);
            }
        }
    });
}

pub(super) fn reset_library_sync() {
    LIBRARY_SYNC_EPOCH.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    LIBRARY_SYNC_IN_FLIGHT.store(false, std::sync::atomic::Ordering::Release);
    LIBRARY_SYNC_PERIODIC_STARTED.store(false, std::sync::atomic::Ordering::Release);
    shared_library_store().clear_all();
    publish_library_sync_progress(LibrarySyncProgress::default());
}

pub(super) fn spawn_library_sync(force_full: bool) {
    if LIBRARY_SYNC_IN_FLIGHT.swap(true, std::sync::atomic::Ordering::AcqRel) {
        return;
    }
    let epoch = LIBRARY_SYNC_EPOCH.load(std::sync::atomic::Ordering::Acquire);
    ensure_periodic_library_sync(epoch);
    shared_runtime().spawn(async move {
        run_library_sync(epoch, force_full).await;
        if library_sync_is_current(epoch) {
            LIBRARY_SYNC_IN_FLIGHT.store(false, std::sync::atomic::Ordering::Release);
        }
    });
}

/// Refreshes Recently Added once Apple's list reflects an add, then syncs the
/// other collections. The list lags the add by a few seconds, and a full sync
/// can spend minutes on songs before it publishes, so the page is refreshed
/// here instead of waiting on it.
pub(super) fn spawn_library_sync_after_add() {
    let epoch = LIBRARY_SYNC_EPOCH.load(std::sync::atomic::Ordering::Acquire);
    shared_runtime().spawn(async move {
        let (_, lang) = current_locale();
        let client = shared_client();
        let store = shared_library_store();
        let before = store.recent_top_ids();
        for delay_secs in [1, 2, 3, 5, 8, 13] {
            tokio::time::sleep(std::time::Duration::from_secs(delay_secs)).await;
            match endpoints::fetch_library_recently_added_top_ids(
                client,
                &lang,
                RECENTLY_ADDED_PROBE_LIMIT,
            )
            .await
            {
                Ok(ids) if ids != before => {
                    match endpoints::fetch_library_recently_added(client, &lang).await {
                        Ok(page) if library_sync_is_current(epoch) => {
                            store.save_recently_added(
                                page.shelves.into_iter().flat_map(|s| s.items).collect(),
                            );
                            publish_library_refresh(None);
                        }
                        Ok(_) => return,
                        Err(err) => log_error(
                            "library-sync",
                            &format!("recently-added refresh failed: {err}"),
                        ),
                    }
                    break;
                }
                Ok(_) => {}
                Err(err) => {
                    log_error(
                        "library-sync",
                        &format!("recently-added probe failed: {err}"),
                    );
                    break;
                }
            }
        }
        spawn_library_sync(false);
    });
}

async fn run_library_sync(epoch: u64, force_full: bool) {
    wait_for_session_boot().await;
    if !library_sync_is_current(epoch) {
        return;
    }
    let client = shared_client();
    if !client.has_user_token().await {
        return;
    }
    let (_, lang) = current_locale();
    let store = shared_library_store();
    let has_cached_data = store.load_from_disk_if_needed();

    if let Some(tracks) = store.songs_all() {
        client
            .install_library_song_snapshot(
                &lang,
                None,
                tracks,
                std::time::Instant::now() + std::time::Duration::from_secs(7 * 24 * 3600),
            )
            .await;
    } else if let Some((tracks, _)) = crate::library_cache::load_library_snapshot(&lang, None) {
        store.save_songs(tracks.clone());
        client
            .install_library_song_snapshot(
                &lang,
                None,
                tracks,
                std::time::Instant::now() + std::time::Duration::from_secs(7 * 24 * 3600),
            )
            .await;
    }

    let prev_last_sync = store.progress().last_sync_unix;
    if force_full || !has_cached_data {
        publish_library_sync_progress(LibrarySyncProgress {
            active: true,
            stage: "checking".into(),
            progress: 0.05,
            completed_steps: 0,
            total_steps: LibraryCollection::ALL.len() as u32,
            last_sync_unix: prev_last_sync,
            error: String::new(),
        });
    }

    let (songs_total, albums_total, artists_total, mv_total, recent_ids, pl_fp) = tokio::join!(
        endpoints::fetch_library_collection_total(client, &lang, "/v1/me/library/songs"),
        endpoints::fetch_library_collection_total(client, &lang, "/v1/me/library/albums"),
        endpoints::fetch_library_collection_total(client, &lang, "/v1/me/library/artists"),
        endpoints::fetch_library_collection_total(client, &lang, "/v1/me/library/music-videos"),
        endpoints::fetch_library_recently_added_top_ids(client, &lang, RECENTLY_ADDED_PROBE_LIMIT),
        endpoints::fetch_library_playlist_fingerprints(client, &lang),
    );

    if !library_sync_is_current(epoch) {
        return;
    }

    let probe = LibraryProbeSnapshot {
        songs_total: songs_total.ok().flatten(),
        albums_total: albums_total.ok().flatten(),
        artists_total: artists_total.ok().flatten(),
        music_videos_total: mv_total.ok().flatten(),
        recent_top_ids: recent_ids.unwrap_or_default(),
        playlist_fingerprints: pl_fp.unwrap_or_default(),
    };

    let now = now_unix_secs();
    let needed = store.collections_needing_sync(&probe, &lang, now, force_full);
    if needed.is_empty() {
        store.record_probe_commit(&probe, &lang, now, false);
        publish_library_sync_progress(LibrarySyncProgress {
            active: false,
            stage: "ready".into(),
            progress: 1.0,
            completed_steps: 0,
            total_steps: 0,
            last_sync_unix: now,
            error: String::new(),
        });
        log_info("library-sync", "library up to date");
        return;
    }

    let total_steps = needed.len() as u32;
    let mut any_updated = false;
    let mut updated_playlists: Option<Vec<LockupItem>> = None;
    let mut first_error: Option<String> = None;

    for (idx, collection) in needed.iter().copied().enumerate() {
        if !library_sync_is_current(epoch) {
            return;
        }
        publish_library_sync_progress(LibrarySyncProgress {
            active: true,
            stage: collection.stage_key().into(),
            progress: (idx as f64 + 0.15) / (total_steps as f64),
            completed_steps: idx as u32,
            total_steps,
            last_sync_unix: prev_last_sync,
            error: String::new(),
        });

        match collection {
            LibraryCollection::Playlists => {
                match endpoints::fetch_library_all_playlists(client, &lang).await {
                    Ok(page) => {
                        let items: Vec<LockupItem> =
                            page.shelves.into_iter().flat_map(|s| s.items).collect();
                        if library_sync_is_current(epoch) {
                            store.save_playlists(items.clone());
                            updated_playlists = Some(items);
                            any_updated = true;
                        }
                    }
                    Err(err) => {
                        log_error("library-sync", &format!("playlists sync failed: {err}"));
                        first_error.get_or_insert_with(|| err.to_string());
                    }
                }
            }
            LibraryCollection::MadeForYou => {
                match endpoints::fetch_library_made_for_you(client, &lang, None).await {
                    Ok(page) => {
                        let items: Vec<LockupItem> =
                            page.shelves.into_iter().flat_map(|s| s.items).collect();
                        if library_sync_is_current(epoch) {
                            store.save_made_for_you(items);
                            any_updated = true;
                        }
                    }
                    Err(err) => {
                        log_error("library-sync", &format!("made-for-you sync failed: {err}"));
                        first_error.get_or_insert_with(|| err.to_string());
                    }
                }
            }
            LibraryCollection::RecentlyAdded => {
                match endpoints::fetch_library_recently_added(client, &lang).await {
                    Ok(page) => {
                        let items: Vec<LockupItem> =
                            page.shelves.into_iter().flat_map(|s| s.items).collect();
                        if library_sync_is_current(epoch) {
                            store.save_recently_added(items);
                            any_updated = true;
                        }
                    }
                    Err(err) => {
                        log_error(
                            "library-sync",
                            &format!("recently-added sync failed: {err}"),
                        );
                        first_error.get_or_insert_with(|| err.to_string());
                    }
                }
            }
            LibraryCollection::Albums => {
                match endpoints::fetch_library_albums(client, &lang, None).await {
                    Ok(page) => {
                        let items: Vec<LockupItem> =
                            page.shelves.into_iter().flat_map(|s| s.items).collect();
                        if library_sync_is_current(epoch) {
                            store.save_albums(items);
                            any_updated = true;
                        }
                    }
                    Err(err) => {
                        log_error("library-sync", &format!("albums sync failed: {err}"));
                        first_error.get_or_insert_with(|| err.to_string());
                    }
                }
            }
            LibraryCollection::Artists => {
                match endpoints::fetch_library_artists(client, &lang, None).await {
                    Ok(page) => {
                        let items: Vec<LockupItem> =
                            page.shelves.into_iter().flat_map(|s| s.items).collect();
                        if library_sync_is_current(epoch) {
                            store.save_artists(items);
                            any_updated = true;
                        }
                    }
                    Err(err) => {
                        log_error("library-sync", &format!("artists sync failed: {err}"));
                        first_error.get_or_insert_with(|| err.to_string());
                    }
                }
            }
            LibraryCollection::Songs => {
                match endpoints::warm_library_song_snapshot(client, &lang, None).await {
                    Ok(tracks) => {
                        if library_sync_is_current(epoch) {
                            store.save_songs(tracks.clone());
                            crate::library_cache::save_library_snapshot(&tracks, &lang, None);
                            any_updated = true;
                        }
                    }
                    Err(err) => {
                        log_error("library-sync", &format!("songs sync failed: {err}"));
                        first_error.get_or_insert_with(|| err.to_string());
                    }
                }
            }
            LibraryCollection::MusicVideos => {
                match endpoints::fetch_library_music_videos(client, &lang).await {
                    Ok(page) => {
                        let items: Vec<LockupItem> =
                            page.shelves.into_iter().flat_map(|s| s.items).collect();
                        if library_sync_is_current(epoch) {
                            store.save_music_videos(items, page.tracks);
                            any_updated = true;
                        }
                    }
                    Err(err) => {
                        log_error("library-sync", &format!("music-videos sync failed: {err}"));
                        first_error.get_or_insert_with(|| err.to_string());
                    }
                }
            }
        }
    }

    if !library_sync_is_current(epoch) {
        return;
    }

    let finished_unix = now_unix_secs();
    if let Some(err) = first_error {
        publish_library_sync_progress(LibrarySyncProgress {
            active: false,
            stage: "error".into(),
            progress: 0.0,
            completed_steps: 0,
            total_steps,
            last_sync_unix: prev_last_sync,
            error: err,
        });
    } else {
        if force_full {
            store.invalidate_all_details();
        } else {
            store.invalidate_changed_playlist_details(&probe.playlist_fingerprints);
            if needed.contains(&LibraryCollection::Albums) {
                store.invalidate_details_of_kind(LibraryDetailKind::Album);
            }
            if needed.contains(&LibraryCollection::Artists) {
                store.invalidate_details_of_kind(LibraryDetailKind::Artist);
            }
            if needed.contains(&LibraryCollection::Playlists) {
                store.invalidate_details_of_kind(LibraryDetailKind::PlaylistFolder);
            }
        }
        let full_done = force_full || needed.len() == LibraryCollection::ALL.len();
        store.record_probe_commit(&probe, &lang, finished_unix, full_done);
        publish_library_sync_progress(LibrarySyncProgress {
            active: false,
            stage: "ready".into(),
            progress: 1.0,
            completed_steps: total_steps,
            total_steps,
            last_sync_unix: finished_unix,
            error: String::new(),
        });
        log_info("library-sync", "library sync completed");
    }

    if any_updated {
        publish_library_refresh(updated_playlists);
    }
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
