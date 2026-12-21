use super::qobject;
use super::state::{
    current_locale, detect_system_locale, resolve_startup_locale, search_history_file_path,
    set_shared_locale, settings_file_path, shared_client, shared_controller, shared_runtime,
};
use amuseic_core::i18n::I18nCatalog;
use amuseic_core::router::Route;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use std::collections::HashMap;
use std::pin::Pin;
use std::sync::Arc;

#[derive(Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default)]
pub struct MacosMenuState {
    pub has_track: bool,
    pub is_playing: bool,
    pub is_shuffled: bool,
    pub repeat_mode: i32,
    pub autoplay_enabled: bool,
    pub is_muted: bool,
    pub lyrics_open: bool,
    pub queue_open: bool,
    pub miniplayer_open: bool,
    pub track_is_favorited: bool,
    pub has_album: bool,
    pub has_artist: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_authenticated: bool,
    pub user_display_name: String,
}

fn parse_i18n_vars(vars_json: &QString) -> HashMap<String, String> {
    let raw = vars_json.to_string();
    if raw.trim().is_empty() {
        return HashMap::new();
    }
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str(&raw) else {
        return HashMap::new();
    };
    map.into_iter()
        .map(|(k, v)| {
            let s = match v {
                serde_json::Value::String(s) => s,
                serde_json::Value::Null => String::new(),
                other => other.to_string(),
            };
            (k, s)
        })
        .collect()
}

pub struct AppBridgeRust {
    pub(super) app_title: QString,
    pub(super) is_playing: bool,
    pub(super) is_shuffled: bool,
    pub(super) repeat_mode: i32,
    pub(super) volume: f64,
    pub(super) is_muted: bool,
    pub(super) lyrics_open: bool,
    pub(super) queue_open: bool,
    pub(super) i18n_revision: i32,
    pub(super) active_locale: QString,
    pub(super) themes_revision: i32,
    pub(super) theme_install_busy: bool,
    pub(super) theme_install_status: QString,
    pub(super) theme_install_error: QString,
    pub(super) last_installed_theme_id: QString,
    pub(super) theme_browser_busy: bool,
    pub(super) theme_browser_results_json: QString,
    pub(super) theme_browser_error: QString,
    pub(super) i18n: I18nCatalog,
}

impl Default for AppBridgeRust {
    fn default() -> Self {
        let initial = resolve_startup_locale();
        let i18n = I18nCatalog::for_locale(&initial)
            .unwrap_or_else(|_| I18nCatalog::en_gb().expect("bundled en-GB.json must load"));
        let active_locale = i18n.locale().to_owned();
        Self {
            app_title: QString::from("AMuseic"),
            is_playing: false,
            is_shuffled: false,
            repeat_mode: 0,
            volume: 0.8,
            is_muted: false,
            lyrics_open: false,
            queue_open: false,
            i18n_revision: 0,
            active_locale: QString::from(&active_locale),
            themes_revision: 0,
            theme_install_busy: false,
            theme_install_status: QString::from(""),
            theme_install_error: QString::from(""),
            last_installed_theme_id: QString::from(""),
            theme_browser_busy: false,
            theme_browser_results_json: QString::from("[]"),
            theme_browser_error: QString::from(""),
            i18n,
        }
    }
}

impl qobject::AppBridge {
    pub fn set_app_language(mut self: Pin<&mut Self>, locale_code: &QString) {
        let raw = locale_code.to_string();
        let trimmed = raw.trim();
        let target = if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
            detect_system_locale()
        } else {
            trimmed.to_owned()
        };
        if let Ok(catalog) = I18nCatalog::for_locale(&target) {
            let resolved = catalog.locale().to_owned();
            let (sf, _) = current_locale();
            set_shared_locale(&sf, &resolved);
            let (eff_sf, eff_lang) = current_locale();
            let client = Arc::clone(shared_client());
            let ctrl = Arc::clone(shared_controller());
            shared_runtime().spawn(async move {
                client.clear_cache().await;
                ctrl.set_locale(&eff_sf, &eff_lang).await;
            });
            self.as_mut().rust_mut().i18n = catalog;
            self.as_mut().set_active_locale(QString::from(&resolved));
            let next_rev = *self.i18n_revision() + 1;
            self.as_mut().set_i18n_revision(next_rev);
        }
    }

    pub fn available_languages_json(&self) -> QString {
        let items: Vec<serde_json::Value> = I18nCatalog::available_locales()
            .iter()
            .map(|(code, label)| serde_json::json!({ "value": code, "label": label }))
            .collect();
        QString::from(&serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_owned()))
    }
    pub fn translate(&self, key: &QString, vars_json: &QString) -> QString {
        let key_str = key.to_string();
        let parsed = parse_i18n_vars(vars_json);
        let pairs: Vec<(&str, &str)> = parsed
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        QString::from(&self.i18n.t(&key_str, &pairs))
    }

    pub fn plural(&self, base_key: &QString, count: i32, vars_json: &QString) -> QString {
        let key_str = base_key.to_string();
        let n = count.max(0) as usize;
        let parsed = parse_i18n_vars(vars_json);
        let pairs: Vec<(&str, &str)> = parsed
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        QString::from(&self.i18n.plural(&key_str, n, &pairs))
    }

    pub fn resolve_route(&self, path: &QString) -> QString {
        let route = Route::parse(&path.to_string());
        QString::from(&route.canonical_path())
    }

    pub fn restart_app(&self) {
        if let Ok(exe) = std::env::current_exe() {
            let args: Vec<_> = std::env::args_os().skip(1).collect();
            let _ = std::process::Command::new(exe).args(args).env_remove("QT_SCALE_FACTOR").spawn();
        }
        std::process::exit(0);
    }

    pub fn window_chrome_mode(&self) -> QString {
        #[cfg(target_os = "macos")]
        {
            QString::from("macos")
        }
        #[cfg(not(target_os = "macos"))]
        {
            if std::env::var("AMUSEIC_NATIVE_WINDOW")
                .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
                .unwrap_or(false)
            {
                return QString::from("native");
            }
            #[cfg(target_os = "windows")]
            {
                return QString::from("windows-expanded");
            }
            #[cfg(not(target_os = "windows"))]
            {
                let has_tiling_sock = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
                    || std::env::var_os("SWAYSOCK").is_some()
                    || std::env::var_os("I3SOCK").is_some();
                let desktop = [
                    "XDG_CURRENT_DESKTOP",
                    "XDG_SESSION_DESKTOP",
                    "DESKTOP_SESSION",
                ]
                .iter()
                .filter_map(|k| std::env::var(k).ok())
                .collect::<Vec<_>>()
                .join(":")
                .to_ascii_lowercase();
                let is_tiling_wm = has_tiling_sock
                    || [
                        "hyprland",
                        "sway",
                        "i3",
                        "bspwm",
                        "dwm",
                        "river",
                        "niri",
                        "awesome",
                        "qtile",
                        "xmonad",
                        "herbstluftwm",
                        "leftwm",
                    ]
                    .iter()
                    .any(|wm| desktop.split(':').any(|part| part.trim() == *wm));
                if is_tiling_wm {
                    return QString::from("linux-tiling");
                }
                return QString::from("linux-csd");
            }
        }
    }

    pub fn configure_window(&self) {
        use cxx_qt::Threading;
        static MENU_THREAD: std::sync::OnceLock<cxx_qt::CxxQtThread<qobject::AppBridge>> =
            std::sync::OnceLock::new();
        static MENU_CB_REGISTERED: std::sync::Once = std::sync::Once::new();

        unsafe extern "C" {
            fn amuseic_set_menu_action_callback(cb: extern "C" fn(*const std::ffi::c_char));
        }

        extern "C" fn on_macos_menu_action(action_id: *const std::ffi::c_char) {
            if action_id.is_null() {
                return;
            }
            let Ok(action) = unsafe { std::ffi::CStr::from_ptr(action_id) }.to_str() else {
                return;
            };
            let action = action.to_owned();
            if let Some(qt_thread) = MENU_THREAD.get() {
                let _ = qt_thread.queue(move |mut qobj| {
                    qobj.as_mut().menu_action(QString::from(&action));
                });
            }
        }

        let _ = MENU_THREAD.set(self.qt_thread());
        super::debug_server::set_navigation_thread(self.qt_thread());
        MENU_CB_REGISTERED.call_once(|| unsafe {
            amuseic_set_menu_action_callback(on_macos_menu_action);
        });
        qobject::amuseic_configure_macos_windows();
    }

    pub fn set_keep_awake(&self, enabled: bool) {
        qobject::amuseic_set_keep_awake(enabled);
    }

    pub fn update_macos_menu_state(&self, state_json: &QString) {
        let raw = state_json.to_string();
        let state: MacosMenuState = serde_json::from_str(&raw).unwrap_or_default();
        let display_name = QString::from(&state.user_display_name);
        qobject::amuseic_update_macos_menu_state(
            state.has_track,
            state.is_playing,
            state.is_shuffled,
            state.repeat_mode,
            state.autoplay_enabled,
            state.is_muted,
            state.lyrics_open,
            state.queue_open,
            state.miniplayer_open,
            state.track_is_favorited,
            state.has_album,
            state.has_artist,
            state.can_go_back,
            state.can_go_forward,
            state.is_authenticated,
            &display_name,
        );
    }

    pub fn load_settings_json(&self) -> QString {
        let Some(path) = settings_file_path() else {
            return QString::from("");
        };
        if !path.exists() {
            return QString::from("");
        }
        let settings = crate::settings::AppSettings::load_from_path(&path);
        let json = serde_json::to_string(&settings).unwrap_or_default();
        QString::from(&json)
    }

    pub fn save_settings_json(&self, json: &QString) {
        let Some(path) = settings_file_path() else {
            return;
        };
        let settings = crate::settings::AppSettings::load_from_json_str(&json.to_string());
        let _ = settings.save_to_path(&path);
    }

    pub fn load_search_history_json(&self) -> QString {
        let Some(path) = search_history_file_path() else {
            return QString::from("[]");
        };
        match std::fs::read_to_string(&path) {
            Ok(content) => QString::from(&content),
            Err(_) => QString::from("[]"),
        }
    }

    pub fn save_search_history_json(&self, json: &QString) {
        let Some(path) = search_history_file_path() else {
            return;
        };
        let _ = crate::external_lyrics::atomic_write(&path, json.to_string().as_bytes());
    }

    pub fn clear_cache(&self) {
        unsafe extern "C" {
            fn amuseic_clear_image_cache();
        }
        unsafe {
            amuseic_clear_image_cache();
        }
        crate::animated_artwork_cache::clear_cache();
    }

    pub fn cached_video_url(&self, url: &QString) -> QString {
        let raw = url.to_string();
        QString::from(&crate::animated_artwork_cache::cached_url(
            &raw,
            shared_runtime().handle(),
        ))
    }

    pub fn library_sync_state(&self) -> QString {
        QString::from(super::library_sync::library_sync_state())
    }

    pub fn toggle_play(self: Pin<&mut Self>) {
        let next = !*self.is_playing();
        self.set_is_playing(next);
    }

    pub fn toggle_shuffle(self: Pin<&mut Self>) {
        let next = !*self.is_shuffled();
        self.set_is_shuffled(next);
    }

    pub fn cycle_repeat(self: Pin<&mut Self>) {
        let next = (*self.repeat_mode() + 1) % 3;
        self.set_repeat_mode(next);
    }

    pub fn toggle_mute(self: Pin<&mut Self>) {
        let next = !*self.is_muted();
        self.set_is_muted(next);
    }

    pub fn list_themes_json(&self) -> QString {
        QString::from(&crate::theme_manager::list_themes_json())
    }

    pub fn load_theme_json(&self, theme_id: &QString, config_overrides_json: &QString) -> QString {
        QString::from(&crate::theme_manager::load_theme_json(
            &theme_id.to_string(),
            &config_overrides_json.to_string(),
        ))
    }

    pub fn reload_themes(mut self: Pin<&mut Self>) {
        crate::theme_manager::clear_qml_cache();
        let next = *self.themes_revision() + 1;
        self.as_mut().set_themes_revision(next);
    }

    pub fn open_themes_folder(&self) {
        crate::theme_manager::open_themes_folder();
    }

    pub fn themes_dir_path(&self) -> QString {
        let p = crate::theme_manager::themes_dir_path()
            .map(|d| d.to_string_lossy().to_string())
            .unwrap_or_default();
        QString::from(&p)
    }

    pub fn install_github_theme(mut self: Pin<&mut Self>, repo_spec: &QString) {
        use cxx_qt::Threading;
        if *self.theme_install_busy() {
            return;
        }
        let spec = repo_spec.to_string();
        self.as_mut().set_theme_install_busy(true);
        self.as_mut().set_theme_install_error(QString::from(""));
        self.as_mut()
            .set_theme_install_status(QString::from("Downloading theme from GitHub..."));
        let qt_thread = self.qt_thread();
        shared_runtime().spawn(async move {
            let res = crate::theme_manager::install_github_theme(&spec).await;
            let _ = qt_thread.queue(move |mut qobj| {
                qobj.as_mut().set_theme_install_busy(false);
                match res {
                    Ok(theme_id) => {
                        crate::theme_manager::clear_qml_cache();
                        qobj.as_mut().set_theme_install_error(QString::from(""));
                        qobj.as_mut()
                            .set_theme_install_status(QString::from(&format!(
                                "Installed {theme_id}"
                            )));
                        qobj.as_mut()
                            .set_last_installed_theme_id(QString::from(&theme_id));
                        let next = *qobj.themes_revision() + 1;
                        qobj.as_mut().set_themes_revision(next);
                    }
                    Err(err) => {
                        qobj.as_mut().set_theme_install_status(QString::from(""));
                        qobj.as_mut().set_theme_install_error(QString::from(&err));
                    }
                }
            });
        });
    }

    pub fn search_github_themes(mut self: Pin<&mut Self>, query: &QString, sort: &QString) {
        use cxx_qt::Threading;
        if *self.theme_browser_busy() {
            return;
        }
        let q = query.to_string();
        let s = sort.to_string();
        self.as_mut().set_theme_browser_busy(true);
        self.as_mut().set_theme_browser_error(QString::from(""));
        let qt_thread = self.qt_thread();
        shared_runtime().spawn(async move {
            let res = crate::theme_manager::search_github_themes(&q, &s).await;
            let _ = qt_thread.queue(move |mut qobj| {
                qobj.as_mut().set_theme_browser_busy(false);
                match res {
                    Ok(json) => {
                        qobj.as_mut().set_theme_browser_error(QString::from(""));
                        qobj.as_mut()
                            .set_theme_browser_results_json(QString::from(&json));
                    }
                    Err(err) => {
                        qobj.as_mut().set_theme_browser_error(QString::from(&err));
                    }
                }
            });
        });
    }

    pub fn delete_user_theme(mut self: Pin<&mut Self>, theme_id: &QString) -> bool {
        let ok = crate::theme_manager::delete_user_theme(&theme_id.to_string());
        if ok {
            crate::theme_manager::clear_qml_cache();
            let next = *self.themes_revision() + 1;
            self.as_mut().set_themes_revision(next);
        }
        ok
    }

    pub fn read_theme_css(&self, theme_id: &QString) -> QString {
        QString::from(&crate::theme_manager::read_theme_css(&theme_id.to_string()))
    }

    pub fn save_theme_css(mut self: Pin<&mut Self>, theme_id: &QString, css: &QString) -> bool {
        let ok = crate::theme_manager::save_theme_css(&theme_id.to_string(), &css.to_string());
        if ok {
            crate::theme_manager::clear_qml_cache();
            let next = *self.themes_revision() + 1;
            self.as_mut().set_themes_revision(next);
        }
        ok
    }

    pub fn create_theme_from_css(
        mut self: Pin<&mut Self>,
        name: &QString,
        css: &QString,
    ) -> QString {
        let slug = crate::theme_manager::create_theme_from_css(&name.to_string(), &css.to_string());
        if !slug.is_empty() {
            crate::theme_manager::clear_qml_cache();
            let next = *self.themes_revision() + 1;
            self.as_mut().set_themes_revision(next);
        }
        QString::from(&slug)
    }
}

#[cfg(test)]
mod tests {
    use super::parse_i18n_vars;
    use cxx_qt_lib::QString;

    #[test]
    fn parses_string_and_numeric_vars() {
        let vars = parse_i18n_vars(&QString::from(r#"{"discNumber":2,"name":"Sun Ra"}"#));
        assert_eq!(vars.get("discNumber").map(String::as_str), Some("2"));
        assert_eq!(vars.get("name").map(String::as_str), Some("Sun Ra"));
    }

    #[test]
    fn empty_vars_yield_empty_map() {
        assert!(parse_i18n_vars(&QString::from("")).is_empty());
        assert!(parse_i18n_vars(&QString::from("not json")).is_empty());
    }
}
