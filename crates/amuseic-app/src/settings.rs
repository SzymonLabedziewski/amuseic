use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub color_mode: String,
    pub active_theme_id: String,
    pub allow_custom_qml_slots: bool,
    pub theme_debug_enabled: bool,
    pub theme_configs: Map<String, Value>,
    pub accent_preset: String,
    pub increased_contrast: bool,
    pub reduced_motion: bool,
    pub animated_art: bool,
    pub mini_player_on_top: bool,
    pub search_scope: String,
    pub startup_route: String,
    pub use_listening_history: bool,
    pub notify_artists_and_shows: bool,
    pub notify_friends: bool,
    pub ambient_page_tint: bool,
    pub sidebar_blur_bleed: bool,
    pub glass_tint_opacity: f64,
    pub glass_blur_strength: f64,
    pub glass_saturation: f64,
    pub right_panel_width: i32,
    pub lyrics_font_size: i32,
    pub fullscreen_lyrics_font_size: i32,
    pub lyrics_renderer: String,
    pub lyrics_blur_inactive: bool,
    pub lyrics_relax_scroll: bool,
    pub lyrics_larger_text_mode: String,
    pub lyrics_offline_romanization: bool,
    pub lyrics_compact_pronunciation: bool,
    pub lyrics_pronounce_latin_words: bool,
    pub lyrics_external_enabled: bool,
    pub lyrics_prefer_external: bool,
    pub lyrics_preferred_provider: String,
    pub lyrics_custom_kpoe_url: String,
    pub lyrics_provider_order: String,
    pub lyrics_source_order: String,
    pub lyrics_prefer_unison_video: bool,
    pub lyrics_cache_strategy: String,
    pub lyrics_translation_provider: String,
    pub lyrics_romanization_provider: String,
    pub lyrics_transliteration_target_script: String,
    pub lyrics_override_translate_target: bool,
    pub lyrics_custom_translate_target: String,
    pub lyrics_gemini_api_key: String,
    pub lyrics_gemini_model: String,
    pub lyrics_gemini_romanization_model: String,
    pub lyrics_open_router_api_key: String,
    pub lyrics_open_router_model: String,
    #[serde(rename = "lyricsDeepLApiKey")]
    pub lyrics_deepl_api_key: String,
    pub lyrics_override_gemini_prompt: bool,
    pub lyrics_custom_gemini_prompt: String,
    pub lyrics_override_gemini_romanize_prompt: bool,
    pub lyrics_custom_gemini_romanize_prompt: String,
    pub gapless_playback: bool,
    pub sound_check: bool,
    pub dolby_passthrough: bool,
    pub cast_tv_visuals: bool,
    pub cast_tv_preset: String,
    pub cast_tv_bitrate_kbps: i32,
    pub recent_searches: Vec<String>,
    pub cast_local_screen: bool,
    pub crossfade_mode: String,
    pub crossfade_duration_sec: i32,
    pub eq_enabled: bool,
    pub eq_preset: String,
    pub eq_bands: Vec<f64>,
    pub eq_preamp_db: f64,
    pub eq_spatializer: f64,
    pub eq_bass_boost: f64,
    pub eq_clarity: f64,
    pub eq_auto_preamp: bool,
    pub eq_limiter_enabled: bool,
    pub eq_limiter_ceiling_db: f64,
    pub eq_band_q: f64,
    pub eq_balance: f64,
    pub eq_mono_downmix: bool,
    pub eq_subsonic_hpf_hz: f64,
    pub eq_crossfeed: f64,
    pub eq_bass_freq_hz: f64,
    pub eq_clarity_freq_hz: f64,
    pub audio_quality: String,
    pub song_cache_enabled: bool,
    pub song_cache_max_mb: u64,
    pub sing_feature_enabled: bool,
    pub sing_backend: String,
    pub sing_model: String,
    pub discord_rpc_enabled: bool,
    pub discord_client_id: String,
    pub discord_details_format: String,
    pub discord_state_format: String,
    pub discord_large_text_format: String,
    pub discord_show_timestamps: bool,
    pub discord_show_artwork: bool,
    pub discord_show_when_paused: bool,
    pub discord_show_button: bool,
    pub discord_activity_type: i32,
    pub lastfm_enabled: bool,
    pub lastfm_api_key: String,
    pub lastfm_api_secret: String,
    pub lastfm_session_key: String,
    pub lastfm_username: String,
    pub lastfm_scrobble_percent: i32,
    pub listenbrainz_enabled: bool,
    pub listenbrainz_token: String,
    pub listenbrainz_username: String,
    pub listenbrainz_scrobble_percent: i32,
    pub wrapper_enabled: Option<bool>,
    pub wrapper_url: String,
    pub app_language: String,
    pub auth_storefront: String,
    pub window_width: i32,
    pub window_height: i32,
    pub window_x: i32,
    pub window_y: i32,
    pub window_has_position: bool,
    pub window_maximized: bool,
    pub ui_scale: f64,
    pub albums_sort_key: String,
    pub albums_sort_asc: bool,
    pub songs_sort_key: String,
    pub songs_sort_asc: bool,
    pub fullscreen_right_pane_mode: String,
    pub lyrics_drawer_open: bool,
    pub queue_drawer_open: bool,
    pub lyrics_show_translation: bool,
    pub lyrics_show_transliteration: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            color_mode: "auto".into(),
            active_theme_id: "default".into(),
            allow_custom_qml_slots: false,
            theme_debug_enabled: false,
            theme_configs: Map::new(),
            accent_preset: "blue".into(),
            increased_contrast: false,
            reduced_motion: false,
            animated_art: true,
            mini_player_on_top: false,
            search_scope: "apple_music".into(),
            startup_route: "/home".into(),
            use_listening_history: true,
            notify_artists_and_shows: true,
            notify_friends: true,
            ambient_page_tint: true,
            sidebar_blur_bleed: true,
            glass_tint_opacity: 0.42,
            glass_blur_strength: 0.90,
            glass_saturation: 1.85,
            right_panel_width: 320,
            lyrics_font_size: 28,
            fullscreen_lyrics_font_size: 38,
            lyrics_renderer: "youly".into(),
            lyrics_blur_inactive: true,
            lyrics_relax_scroll: false,
            lyrics_larger_text_mode: "lyrics".into(),
            lyrics_offline_romanization: false,
            lyrics_compact_pronunciation: true,
            lyrics_pronounce_latin_words: true,
            lyrics_external_enabled: true,
            lyrics_prefer_external: false,
            lyrics_preferred_provider: "auto".into(),
            lyrics_custom_kpoe_url: String::new(),
            lyrics_provider_order: "kpoe,lrcred,unison,lrclib".into(),
            lyrics_source_order: "lyricsplus,qq".into(),
            lyrics_prefer_unison_video: false,
            lyrics_cache_strategy: "aggressive".into(),
            lyrics_translation_provider: "google".into(),
            lyrics_romanization_provider: "offline".into(),
            lyrics_transliteration_target_script: "latin".into(),
            lyrics_override_translate_target: false,
            lyrics_custom_translate_target: String::new(),
            lyrics_gemini_api_key: String::new(),
            lyrics_gemini_model: "gemini-2.5-flash".into(),
            lyrics_gemini_romanization_model: "gemini-2.5-flash".into(),
            lyrics_open_router_api_key: String::new(),
            lyrics_open_router_model: "google/gemini-2.0-flash-001".into(),
            lyrics_deepl_api_key: String::new(),
            lyrics_override_gemini_prompt: false,
            lyrics_custom_gemini_prompt: String::new(),
            lyrics_override_gemini_romanize_prompt: false,
            lyrics_custom_gemini_romanize_prompt: String::new(),
            gapless_playback: true,
            sound_check: false,
            dolby_passthrough: false,
            cast_tv_visuals: false,
            cast_tv_preset: "1080p60".into(),
            cast_tv_bitrate_kbps: 8000,
            recent_searches: Vec::new(),
            cast_local_screen: false,
            crossfade_mode: "automatic".into(),
            crossfade_duration_sec: 5,
            eq_enabled: false,
            eq_preset: "Flat".into(),
            eq_bands: vec![0.0; 10],
            eq_preamp_db: 0.0,
            eq_spatializer: 0.0,
            eq_bass_boost: 0.0,
            eq_clarity: 0.0,
            eq_auto_preamp: true,
            eq_limiter_enabled: true,
            eq_limiter_ceiling_db: -0.5,
            eq_band_q: 1.41,
            eq_balance: 0.0,
            eq_mono_downmix: false,
            eq_subsonic_hpf_hz: 0.0,
            eq_crossfeed: 0.0,
            eq_bass_freq_hz: 85.0,
            eq_clarity_freq_hz: 3500.0,
            audio_quality: "aac".into(),
            song_cache_enabled: true,
            song_cache_max_mb: 512,
            sing_feature_enabled: false,
            sing_backend: "auto".into(),
            sing_model: String::new(),
            discord_rpc_enabled: false,
            discord_client_id: String::new(),
            discord_details_format: "{title}".into(),
            discord_state_format: "{artist}".into(),
            discord_large_text_format: "{album}".into(),
            discord_show_timestamps: true,
            discord_show_artwork: true,
            discord_show_when_paused: false,
            discord_show_button: true,
            discord_activity_type: 2,
            lastfm_enabled: false,
            lastfm_api_key: String::new(),
            lastfm_api_secret: String::new(),
            lastfm_session_key: String::new(),
            lastfm_username: String::new(),
            lastfm_scrobble_percent: 50,
            listenbrainz_enabled: false,
            listenbrainz_token: String::new(),
            listenbrainz_username: String::new(),
            listenbrainz_scrobble_percent: 50,
            wrapper_enabled: None,
            wrapper_url: String::new(),
            app_language: "auto".into(),
            auth_storefront: String::new(),
            window_width: 1200,
            window_height: 800,
            window_x: 0,
            window_y: 0,
            window_has_position: false,
            window_maximized: false,
            ui_scale: 1.0,
            albums_sort_key: "title".to_string(),
            albums_sort_asc: true,
            songs_sort_key: "title".to_string(),
            songs_sort_asc: true,
            fullscreen_right_pane_mode: "lyrics".into(),
            lyrics_drawer_open: false,
            queue_drawer_open: false,
            lyrics_show_translation: false,
            lyrics_show_transliteration: false,
            extra: Map::new(),
        }
    }
}

impl AppSettings {
    pub fn validate(&mut self) {
        if self.active_theme_id.trim().is_empty() {
            self.active_theme_id = "default".into();
        }
        if self.search_scope != "apple_music" && self.search_scope != "library" {
            self.search_scope = "apple_music".into();
        }
        const STARTUP_ROUTES: [&str; 10] = [
            "/home",
            "/new",
            "/radio",
            "/search",
            "/library/recently-added",
            "/library/songs",
            "/library/albums",
            "/library/artist/all",
            "/library/made-for-you",
            "/library/downloaded",
        ];
        if !STARTUP_ROUTES.contains(&self.startup_route.trim()) {
            self.startup_route = "/home".into();
        }
        self.glass_tint_opacity = self.glass_tint_opacity.clamp(0.15, 0.85);
        self.glass_blur_strength = self.glass_blur_strength.clamp(0.20, 1.0);
        self.glass_saturation = self.glass_saturation.clamp(0.60, 2.4);
        self.right_panel_width = self.right_panel_width.clamp(280, 440);
        self.lyrics_font_size = self.lyrics_font_size.clamp(18, 36);
        self.fullscreen_lyrics_font_size = self.fullscreen_lyrics_font_size.clamp(28, 56);
        if self.lyrics_renderer != "youly" && self.lyrics_renderer != "yourLyrics" {
            self.lyrics_renderer = "youly".into();
        }
        if self.lyrics_larger_text_mode != "lyrics"
            && self.lyrics_larger_text_mode != "romanization"
        {
            self.lyrics_larger_text_mode = "lyrics".into();
        }
        let ksrc: Vec<&str> = self
            .lyrics_source_order
            .split(',')
            .map(str::trim)
            .filter(|x| matches!(x.to_ascii_lowercase().as_str(), "lyricsplus" | "qq"))
            .collect();
        self.lyrics_source_order = if ksrc.is_empty() {
            "lyricsplus,qq".into()
        } else {
            ksrc.join(",").to_ascii_lowercase()
        };
        if !matches!(
            self.cast_tv_preset.as_str(),
            "720p30" | "720p60" | "1080p30" | "1080p60"
        ) {
            self.cast_tv_preset = "1080p60".into();
        }
        let rounded_bitrate = ((self.cast_tv_bitrate_kbps as f64 / 500.0).round() as i32) * 500;
        self.cast_tv_bitrate_kbps = rounded_bitrate.clamp(2500, 16000);
        self.recent_searches.retain(|s| !s.trim().is_empty());
        self.recent_searches.truncate(8);
        self.crossfade_duration_sec = self.crossfade_duration_sec.clamp(1, 12);
        if self.eq_bands.len() != 10 {
            self.eq_bands.resize(10, 0.0);
        }
        for b in &mut self.eq_bands {
            *b = if b.is_finite() {
                b.clamp(-12.0, 12.0)
            } else {
                0.0
            };
        }
        self.eq_preamp_db = self.eq_preamp_db.clamp(-12.0, 6.0);
        self.eq_spatializer = self.eq_spatializer.clamp(0.0, 1.0);
        self.eq_bass_boost = self.eq_bass_boost.clamp(0.0, 1.0);
        self.eq_clarity = self.eq_clarity.clamp(0.0, 1.0);
        self.eq_limiter_ceiling_db = self.eq_limiter_ceiling_db.clamp(-6.0, -0.1);
        self.eq_band_q = self.eq_band_q.clamp(0.4, 4.0);
        self.eq_balance = self.eq_balance.clamp(-1.0, 1.0);
        self.eq_subsonic_hpf_hz = self.eq_subsonic_hpf_hz.clamp(0.0, 80.0);
        self.eq_crossfeed = self.eq_crossfeed.clamp(0.0, 1.0);
        self.eq_bass_freq_hz = self.eq_bass_freq_hz.clamp(45.0, 180.0);
        self.eq_clarity_freq_hz = self.eq_clarity_freq_hz.clamp(2000.0, 8000.0);
        self.song_cache_max_mb = self.song_cache_max_mb.clamp(64, 8192);
        if self.discord_state_format == "{artist} — {album}" {
            self.discord_state_format = "{artist}".into();
        }
        self.discord_activity_type = if self.discord_activity_type == 0 {
            0
        } else {
            2
        };
        self.lastfm_scrobble_percent = self.lastfm_scrobble_percent.clamp(25, 95);
        self.listenbrainz_scrobble_percent = self.listenbrainz_scrobble_percent.clamp(25, 95);
        if self.wrapper_url.is_empty()
            && let Some(legacy) = self.extra.get("temariServerUrl").and_then(Value::as_str)
        {
            self.wrapper_url = legacy.to_owned();
        }
        if self.wrapper_enabled.is_none() {
            self.wrapper_enabled = Some(!self.wrapper_url.trim().is_empty());
        }
        if self.window_width < 320 {
            self.window_width = 1200;
        }
        if self.window_height < 480 {
            self.window_height = 800;
        }
        if !matches!(
            self.fullscreen_right_pane_mode.as_str(),
            "lyrics" | "queue" | "clean"
        ) {
            self.fullscreen_right_pane_mode = "lyrics".into();
        }
    }

    pub fn load_from_json_str(raw: &str) -> Self {
        let mut s: Self = serde_json::from_str(raw).unwrap_or_default();
        s.validate();
        s
    }

    pub fn load_from_path(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(raw) => Self::load_from_json_str(&raw),
            Err(_) => Self::default(),
        }
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        let mut sanitized = self.clone();
        sanitized.validate();
        let bytes = serde_json::to_vec(&sanitized).map_err(|e| e.to_string())?;
        crate::external_lyrics::atomic_write(path, &bytes).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_round_trip() {
        let def = AppSettings::default();
        let json = serde_json::to_string(&def).expect("serialize default");
        let parsed = AppSettings::load_from_json_str(&json);
        assert_eq!(parsed.song_cache_max_mb, 512);
        assert_eq!(parsed.glass_tint_opacity, 0.42);
        assert_eq!(parsed.eq_bands.len(), 10);
        assert_eq!(parsed.wrapper_enabled, Some(false));
    }

    #[test]
    fn startup_route_keeps_known_routes_and_rejects_unknown() {
        let mut settings = AppSettings::default();
        assert_eq!(settings.startup_route, "/home");

        settings.startup_route = "/library/recently-added".into();
        settings.validate();
        assert_eq!(settings.startup_route, "/library/recently-added");

        settings.startup_route = "/not-a-route".into();
        settings.validate();
        assert_eq!(settings.startup_route, "/home");

        let parsed = AppSettings::load_from_json_str(r#"{"startupRoute":"/library/songs"}"#);
        assert_eq!(parsed.startup_route, "/library/songs");
    }

    #[test]
    fn legacy_settings_compatibility_and_clamping() {
        let raw = r#"{
            "glassTintOpacity": 5.0,
            "lyricsFontSize": 99,
            "songCacheMaxMb": 10,
            "castTvBitrateKbps": 7300,
            "temariServerUrl": "http://127.0.0.1:12340",
            "discordStateFormat": "{artist} — {album}",
            "customLegacyKey": "preserved"
        }"#;
        let parsed = AppSettings::load_from_json_str(raw);
        assert_eq!(parsed.glass_tint_opacity, 0.85);
        assert_eq!(parsed.lyrics_font_size, 36);
        assert_eq!(parsed.song_cache_max_mb, 64);
        assert_eq!(parsed.cast_tv_bitrate_kbps, 7500);
        assert_eq!(parsed.wrapper_url, "http://127.0.0.1:12340");
        assert_eq!(parsed.wrapper_enabled, Some(true));
        assert_eq!(parsed.discord_state_format, "{artist}");
        assert_eq!(
            parsed.extra.get("customLegacyKey").and_then(Value::as_str),
            Some("preserved")
        );
    }
}
