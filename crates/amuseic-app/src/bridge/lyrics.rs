use super::qobject;
use super::state::{
    current_locale, log_error, shared_client, shared_controller, shared_runtime,
    wait_for_session_boot,
};
use amuseic_api::endpoints;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use std::pin::Pin;
use std::sync::Arc;

use amuseic_lyrics::{
    LyricDisplayTracker, LyricsSyncEngine, LyricsTiming, ParseOptions, ParsedLyrics, parse_lyrics,
    parse_lyrics_with_options, romanize::apply_offline_romanization,
};

const SAMPLE_MOCK_TTML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml"
    xmlns:itunes="http://music.apple.com/lyric-ttml-internal"
    xmlns:ttm="http://www.w3.org/ns/ttml#metadata"
    itunes:timing="Word"
    xml:lang="es">
  <head>
    <metadata>
      <ttm:agent type="person" xml:id="v1"/>
      <ttm:agent type="person" xml:id="v2"/>
      <iTunesMetadata>
        <songwriters>
          <songwriter>Camilo Echeverry</songwriter>
          <songwriter>Evaluna Montaner</songwriter>
        </songwriters>
        <translations>
          <translation type="subtitle" xml:lang="en">
            <text for="L1">I feel like I knew you already <span ttm:role="x-bg">(oh yeah)</span></text>
            <text for="L2">From the very first time I saw you</text>
            <text for="L3">Counting every beat tonight</text>
          </translation>
        </translations>
        <transliterations>
          <transliteration xml:lang="en-Latn">
            <text for="L1">Sien-to que ya te co-no-cí-a</text>
            <text for="L2">Des-de la pri-me-ra vez</text>
          </transliteration>
        </transliterations>
      </iTunesMetadata>
    </metadata>
  </head>
  <body dur="0:30.000">
    <div begin="0:02.000" end="0:28.000" itunes:songPart="Chorus">
      <p begin="0:02.000" end="0:08.500" itunes:key="L1" ttm:agent="v1">
        <span begin="0:02.000" end="0:03.200">Siento</span> <span begin="0:03.200" end="0:04.200">que</span> <span begin="0:04.200" end="0:05.000">ya</span> <span begin="0:05.000" end="0:07.200">te conocía</span>
        <span ttm:role="x-bg" begin="0:07.200" end="0:08.500"><span begin="0:07.200" end="0:07.800">(oh</span> <span begin="0:07.800" end="0:08.500">yeah)</span></span>
      </p>
      <p begin="0:10.000" end="0:17.500" itunes:key="L2" ttm:agent="v2">
        <span begin="0:10.000" end="0:12.000">Desde</span> <span begin="0:12.000" end="0:13.500">la</span> <span begin="0:13.500" end="0:15.500">prime</span><span begin="0:15.500" end="0:16.500">ra</span> <span begin="0:16.500" end="0:17.500">vez</span>
      </p>
      <p begin="0:18.500" end="0:26.000" itunes:key="L3" ttm:agent="v1">
        <span begin="0:18.500" end="0:21.000">Contando</span> <span begin="0:21.000" end="0:23.500">cada</span> <span begin="0:23.500" end="0:26.000">latido hoy</span>
      </p>
    </div>
  </body>
</tt>"#;

pub struct LyricsBridgeRust {
    pub(super) loading: bool,
    pub(super) has_lyrics: bool,
    pub(super) is_synced: bool,
    pub(super) is_word_synced: bool,
    pub(super) song_id: QString,
    pub(super) language: QString,
    pub(super) timing_mode: QString,
    pub(super) has_translations: bool,
    pub(super) has_transliterations: bool,
    pub(super) show_translation: bool,
    pub(super) show_transliteration: bool,
    pub(super) translation_loading: bool,
    pub(super) transliteration_loading: bool,
    pub(super) offline_romanization_enabled: bool,
    pub(super) lines_json: QString,
    pub(super) agents_json: QString,
    pub(super) songwriters_json: QString,
    pub(super) lyrics_source: QString,
    pub(super) lyrics_source_url: QString,
    pub(super) lyrics_curator: QString,
    pub(super) lyrics_curator_url: QString,
    pub(super) active_provider: QString,
    pub(super) external_lyrics_enabled: bool,
    pub(super) prefer_external_lyrics: bool,
    pub(super) preferred_provider: QString,
    pub(super) custom_kpoe_url: QString,
    pub(super) error_message: QString,
    pub(super) active_line_index: i32,
    pub(super) active_word_index: i32,
    pub(super) active_word_progress: f64,
    pub(super) active_bg_word_index: i32,
    pub(super) snippet_loading: bool,
    pub(super) snippet_json: QString,
    pub(super) snippet_error: QString,
    pub(super) engine: Option<LyricsSyncEngine>,
    pub(super) tracker: LyricDisplayTracker,
    pub(super) active_req_id: u64,
    pub(super) trans_req_id: u64,
    pub(super) rom_req_id: u64,
    pub(super) snippet_req_id: u64,
    pub(super) loaded_song_id: String,
    pub(super) drawer_open: bool,
    pub(super) lyrics_config: crate::external_lyrics::LyricsConfig,
}

impl Default for LyricsBridgeRust {
    fn default() -> Self {
        Self {
            loading: false,
            has_lyrics: false,
            is_synced: false,
            is_word_synced: false,
            song_id: QString::default(),
            language: QString::default(),
            timing_mode: QString::from("None"),
            has_translations: false,
            has_transliterations: false,
            show_translation: false,
            show_transliteration: false,
            translation_loading: false,
            transliteration_loading: false,
            offline_romanization_enabled: false,
            lines_json: QString::from("[]"),
            agents_json: QString::from("{}"),
            songwriters_json: QString::from("[]"),
            lyrics_source: QString::default(),
            lyrics_source_url: QString::default(),
            lyrics_curator: QString::default(),
            lyrics_curator_url: QString::default(),
            active_provider: QString::default(),
            external_lyrics_enabled: true,
            prefer_external_lyrics: false,
            preferred_provider: QString::from("auto"),
            custom_kpoe_url: QString::default(),
            error_message: QString::default(),
            active_line_index: -1,
            active_word_index: -1,
            active_word_progress: 0.0,
            active_bg_word_index: -1,
            snippet_loading: false,
            snippet_json: QString::from("{}"),
            snippet_error: QString::default(),
            engine: None,
            tracker: LyricDisplayTracker::default(),
            active_req_id: 0,
            trans_req_id: 0,
            rom_req_id: 0,
            snippet_req_id: 0,
            loaded_song_id: String::new(),
            drawer_open: false,
            lyrics_config: crate::external_lyrics::LyricsConfig::default(),
        }
    }
}

fn now_epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn spawn_lyric_telemetry(
    lyric_id: String,
    language: String,
    display_type: String,
    display_translation: bool,
    display_transliteration: bool,
    duration_ms: u64,
) {
    let ctrl = Arc::clone(shared_controller());
    shared_runtime().spawn(async move {
        ctrl.send_lyric_display(
            &lyric_id,
            &language,
            &display_type,
            display_translation,
            display_transliteration,
            duration_ms,
        )
        .await;
    });
}

struct PreparedLyricsPayload {
    song_id: String,
    provider: String,
    parsed: ParsedLyrics,
    lines_json: String,
    agents_json: String,
    writers_json: String,
}

fn prepare_lyrics_payload(
    song_id: String,
    provider: String,
    parsed: ParsedLyrics,
) -> PreparedLyricsPayload {
    let lines_json = serde_json::to_string(&parsed.lines).unwrap_or_else(|_| "[]".into());
    let agents_map: std::collections::HashMap<&str, serde_json::Value> = parsed
        .agent_types
        .iter()
        .map(|(k, v)| (k.as_str(), serde_json::json!({ "type": v })))
        .collect();
    let agents_json = serde_json::to_string(&agents_map).unwrap_or_else(|_| "{}".into());
    let writers_json = serde_json::to_string(&parsed.songwriters).unwrap_or_else(|_| "[]".into());
    PreparedLyricsPayload {
        song_id,
        provider,
        parsed,
        lines_json,
        agents_json,
        writers_json,
    }
}

fn prefers_offline_romanization(cfg: &crate::external_lyrics::LyricsConfig) -> bool {
    let prov = cfg.romanization_provider.trim();
    let script = cfg.transliteration_target_script.trim();
    (prov.is_empty() || prov.eq_ignore_ascii_case("offline"))
        && (script.is_empty() || script.eq_ignore_ascii_case("latin"))
}

fn needs_transliteration_fetch(
    parsed: &ParsedLyrics,
    cfg: &crate::external_lyrics::LyricsConfig,
) -> bool {
    let script = cfg.transliteration_target_script.trim();
    let non_latin = !script.is_empty() && !script.eq_ignore_ascii_case("latin");
    if !parsed.has_transliterations || non_latin {
        return true;
    }
    parsed.is_transliteration_automatically_created == Some(true)
        && !prefers_offline_romanization(cfg)
}

fn apply_parsed_lyrics(
    qobj: Pin<&mut qobject::LyricsBridge>,
    song_id: &str,
    provider: &str,
    parsed: ParsedLyrics,
) {
    let prep = prepare_lyrics_payload(song_id.to_owned(), provider.to_owned(), parsed);
    apply_prepared_lyrics(qobj, prep);
}

fn apply_prepared_lyrics(mut qobj: Pin<&mut qobject::LyricsBridge>, prep: PreparedLyricsPayload) {
    let song_id = prep.song_id;
    let provider = prep.provider;
    let parsed = prep.parsed;
    let lines_json = prep.lines_json;
    let agents_json = prep.agents_json;
    let writers_json = prep.writers_json;
    let engine = LyricsSyncEngine::new(parsed.clone());
    let synced = engine.is_synced();
    let word_synced = parsed.timing == LyricsTiming::Word;
    let has_lines = !parsed.lines.is_empty();

    qobj.as_mut().set_loading(false);
    qobj.as_mut().set_has_lyrics(has_lines);
    qobj.as_mut().set_is_synced(synced);
    qobj.as_mut().set_is_word_synced(word_synced);
    qobj.as_mut().set_song_id(QString::from(&song_id));
    qobj.as_mut().set_language(QString::from(&parsed.lang));
    qobj.as_mut()
        .set_timing_mode(QString::from(parsed.timing.as_display_type()));
    qobj.as_mut().set_has_translations(parsed.has_translations);
    qobj.as_mut()
        .set_has_transliterations(parsed.has_transliterations);
    qobj.as_mut().set_lines_json(QString::from(&lines_json));
    qobj.as_mut().set_agents_json(QString::from(&agents_json));
    qobj.as_mut()
        .set_songwriters_json(QString::from(&writers_json));
    qobj.as_mut()
        .set_lyrics_source(QString::from(parsed.source_name.as_deref().unwrap_or("")));
    qobj.as_mut()
        .set_lyrics_source_url(QString::from(parsed.source_url.as_deref().unwrap_or("")));
    qobj.as_mut()
        .set_lyrics_curator(QString::from(parsed.curator_name.as_deref().unwrap_or("")));
    qobj.as_mut()
        .set_lyrics_curator_url(QString::from(parsed.curator_url.as_deref().unwrap_or("")));
    qobj.as_mut().set_active_provider(QString::from(&provider));
    qobj.as_mut().set_error_message(QString::default());
    qobj.as_mut().set_active_line_index(-1);
    qobj.as_mut().set_active_word_index(-1);
    qobj.as_mut().set_active_word_progress(0.0);
    qobj.as_mut().set_active_bg_word_index(-1);

    let drawer_open = qobj.as_ref().drawer_open;
    let show_tr = qobj.as_ref().show_translation;
    let show_tl = qobj.as_ref().show_transliteration;
    let mut rust = qobj.as_mut().rust_mut();
    rust.loaded_song_id = song_id.clone();
    rust.engine = Some(engine);
    if drawer_open && has_lines {
        let ev = rust
            .tracker
            .start(&song_id, &parsed, show_tr, show_tl, now_epoch_ms());
        spawn_lyric_telemetry(
            ev.lyric_id,
            ev.language,
            ev.display_type,
            ev.display_translation,
            ev.display_transliteration,
            ev.duration_ms,
        );
    }
}

impl qobject::LyricsBridge {
    pub fn load_for_track(self: Pin<&mut Self>, song_id: &QString) {
        self.start_lyrics_load(song_id.to_string(), None);
    }

    pub fn reload_with_provider(self: Pin<&mut Self>, provider: &QString) {
        let sid = self.song_id.to_string();
        if sid.trim().is_empty() {
            return;
        }
        let prov = provider.to_string().trim().to_owned();
        let override_prov = if prov.is_empty() { None } else { Some(prov) };
        self.start_lyrics_load(sid, override_prov);
    }

    fn start_lyrics_load(
        mut self: Pin<&mut Self>,
        raw_song_id: String,
        provider_override: Option<String>,
    ) {
        let sid = raw_song_id.trim().to_owned();
        if sid.is_empty() || sid.starts_with("ra.") {
            if let Some(stop_ev) = self.as_mut().rust_mut().tracker.stop(now_epoch_ms()) {
                spawn_lyric_telemetry(
                    stop_ev.lyric_id,
                    stop_ev.language,
                    stop_ev.display_type,
                    stop_ev.display_translation,
                    stop_ev.display_transliteration,
                    stop_ev.duration_ms,
                );
            }
            let next_req = self.active_req_id.wrapping_add(1);
            let mut rust = self.as_mut().rust_mut();
            rust.active_req_id = next_req;
            rust.loaded_song_id.clear();
            rust.engine = None;
            self.as_mut().set_loading(false);
            self.as_mut().set_has_lyrics(false);
            self.as_mut().set_is_synced(false);
            self.as_mut().set_is_word_synced(false);
            self.as_mut().set_song_id(QString::default());
            self.as_mut().set_lines_json(QString::from("[]"));
            self.as_mut().set_agents_json(QString::from("{}"));
            self.as_mut().set_songwriters_json(QString::from("[]"));
            self.as_mut().set_lyrics_source(QString::default());
            self.as_mut().set_lyrics_source_url(QString::default());
            self.as_mut().set_lyrics_curator(QString::default());
            self.as_mut().set_lyrics_curator_url(QString::default());
            self.as_mut().set_active_provider(QString::default());
            self.as_mut().set_active_line_index(-1);
            return;
        }
        if provider_override.is_none() && sid == self.loaded_song_id && self.has_lyrics {
            return;
        }

        if let Some(stop_ev) = self.as_mut().rust_mut().tracker.stop(now_epoch_ms()) {
            spawn_lyric_telemetry(
                stop_ev.lyric_id,
                stop_ev.language,
                stop_ev.display_type,
                stop_ev.display_translation,
                stop_ev.display_transliteration,
                stop_ev.duration_ms,
            );
        }

        let external_enabled = self.external_lyrics_enabled;
        let prefer_external = self.prefer_external_lyrics;
        let preferred_provider = self
            .preferred_provider
            .to_string()
            .trim()
            .to_ascii_lowercase();
        let custom_kpoe_url = self.custom_kpoe_url.to_string();
        let mut lyrics_cfg = self.lyrics_config.clone();
        if lyrics_cfg.custom_kpoe_url.trim().is_empty() && !custom_kpoe_url.trim().is_empty() {
            lyrics_cfg.custom_kpoe_url = custom_kpoe_url.clone();
        }
        let offline_rom =
            self.offline_romanization_enabled && prefers_offline_romanization(&lyrics_cfg);
        let force_reload = provider_override.is_some();
        let source_mode = provider_override
            .map(|p| p.to_ascii_lowercase())
            .unwrap_or_else(|| {
                if preferred_provider.is_empty() {
                    "auto".to_owned()
                } else {
                    preferred_provider
                }
            });

        let req_id = self.active_req_id.wrapping_add(1);
        {
            let mut rust = self.as_mut().rust_mut();
            rust.active_req_id = req_id;
            rust.loaded_song_id = sid.clone();
            rust.engine = None;
        }
        self.as_mut().set_loading(true);
        self.as_mut().set_translation_loading(false);
        self.as_mut().set_transliteration_loading(false);
        self.as_mut().set_has_lyrics(false);
        self.as_mut().set_is_synced(false);
        self.as_mut().set_is_word_synced(false);
        self.as_mut().set_has_translations(false);
        self.as_mut().set_has_transliterations(false);
        self.as_mut().set_song_id(QString::from(&sid));
        self.as_mut().set_lines_json(QString::from("[]"));
        self.as_mut().set_songwriters_json(QString::from("[]"));
        self.as_mut().set_lyrics_source(QString::default());
        self.as_mut().set_lyrics_source_url(QString::default());
        self.as_mut().set_lyrics_curator(QString::default());
        self.as_mut().set_lyrics_curator_url(QString::default());
        self.as_mut().set_active_provider(QString::default());
        self.as_mut().set_error_message(QString::default());
        self.as_mut().set_active_line_index(-1);
        self.as_mut().set_active_word_index(-1);
        self.as_mut().set_active_word_progress(0.0);
        self.as_mut().set_active_bg_word_index(-1);

        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        let ctrl = Arc::clone(shared_controller());

        shared_runtime().spawn(async move {
            let cfg_sig = format!(
                "{}|{}|{}|{}",
                lyrics_cfg.lyrics_provider_order,
                lyrics_cfg.lyrics_source_order,
                lyrics_cfg.custom_kpoe_url,
                lyrics_cfg.prefer_unison_video
            );
            let cache_ttl = lyrics_cfg.cache_ttl_secs();
            let session_key = format!(
                "{sid}|{source_mode}|{prefer_external}|{external_enabled}|{offline_rom}|{cfg_sig}"
            );
            let ext_disk_key = format!("{sid}|{source_mode}|{offline_rom}|{cfg_sig}");

            enum LyricsOutcome {
                Found {
                    song_id: String,
                    provider: String,
                    parsed: ParsedLyrics,
                },
                NotFound,
                Error(String),
            }

            let mut outcome_opt: Option<LyricsOutcome> = None;

            if !force_reload {
                if let Some(cached) =
                    crate::external_lyrics::get_cached_session_lyrics(&session_key)
                {
                    outcome_opt = Some(LyricsOutcome::Found {
                        song_id: cached.song_id,
                        provider: cached.provider,
                        parsed: cached.parsed,
                    });
                } else if source_mode != "apple" && source_mode != "auto" && external_enabled {
                    let disk_key = ext_disk_key.clone();
                    if let Ok(Some(cached)) = tokio::task::spawn_blocking(move || {
                        crate::external_lyrics::get_cached_external_disk(&disk_key, cache_ttl)
                    })
                    .await
                    {
                        let entry = crate::external_lyrics::CachedLyricsEntry {
                            song_id: cached.song_id.clone(),
                            provider: cached.provider.clone(),
                            parsed: cached.parsed.clone(),
                        };
                        crate::external_lyrics::put_cached_session_lyrics(
                            session_key.clone(),
                            entry,
                        );
                        outcome_opt = Some(LyricsOutcome::Found {
                            song_id: cached.song_id,
                            provider: cached.provider,
                            parsed: cached.parsed,
                        });
                    }
                }
            }

            let outcome = if let Some(cached_outcome) = outcome_opt {
                cached_outcome
            } else {
                wait_for_session_boot().await;
                let (sf, lang) = current_locale();
                let opts = ParseOptions {
                    offline_romanization: offline_rom,
                };

                let snap = ctrl.snapshot().await;
                let query = if snap.track_id == sid
                    && (!snap.track_title.is_empty() || !snap.track_artist.is_empty())
                {
                    Some(crate::external_lyrics::TrackLyricsQuery {
                        title: snap.track_title,
                        artist: snap.track_artist,
                        album: snap.track_album,
                        duration_secs: (snap.duration_ms as f64) / 1000.0,
                        is_video: snap.is_video,
                        isrc: None,
                    })
                } else {
                    None
                };



                let ensure_external_songwriters =
                    |parsed: &mut ParsedLyrics, fallback_writers: &[String]| {
                        if parsed.songwriters.is_empty() && !fallback_writers.is_empty() {
                            parsed.songwriters = fallback_writers.to_vec();
                        }
                    };

                let res = if source_mode == "apple" {
                    match endpoints::fetch_song_lyrics(&client, &sf, &lang, &sid).await {
                        Ok(payload) => match parse_lyrics_with_options(&payload.ttml, &opts) {
                            Ok(parsed) => LyricsOutcome::Found {
                                song_id: payload.song_id,
                                provider: "apple".to_owned(),
                                parsed,
                            },
                            Err(err) => LyricsOutcome::Error(err.to_string()),
                        },
                        Err(err) => {
                            let is_not_found = matches!(
                                err,
                                amuseic_api::client::ApiError::BadStatus { status: 404, .. }
                                    | amuseic_api::client::ApiError::EmptyBody(_)
                            );
                            if is_not_found {
                                tracing::debug!(target: "amuseic", scope = "lyrics", "No lyrics available: {err}");
                                LyricsOutcome::NotFound
                            } else {
                                LyricsOutcome::Error(err.to_string())
                            }
                        }
                    }
                } else if source_mode != "auto" {
                    if let Some(ref q) = query {
                        if let Some((prov, mut ext_parsed)) =
                            crate::external_lyrics::fetch_external_specific(
                                &source_mode,
                                q,
                                &lyrics_cfg,
                                force_reload,
                                &opts,
                            )
                            .await
                        {
                            if ext_parsed.songwriters.is_empty()
                                && let Ok(writers) =
                                    endpoints::fetch_song_songwriters(&client, &sf, &lang, &sid)
                                        .await
                                {
                                    ext_parsed.songwriters = writers;
                                }
                            LyricsOutcome::Found {
                                song_id: sid.clone(),
                                provider: prov,
                                parsed: ext_parsed,
                            }
                        } else {
                            LyricsOutcome::NotFound
                        }
                    } else {
                        LyricsOutcome::NotFound
                    }
                } else {
                    let apple_res = endpoints::fetch_song_lyrics(&client, &sf, &lang, &sid).await;
                    match apple_res {
                        Ok(payload) => match parse_lyrics_with_options(&payload.ttml, &opts) {
                            Ok(apple_parsed) => {
                                if external_enabled
                                    && prefer_external
                                    && apple_parsed.timing != LyricsTiming::Word
                                {
                                    let disk_ext = if !force_reload {
                                        let dk = ext_disk_key.clone();
                                        tokio::task::spawn_blocking(move || {
                                            crate::external_lyrics::get_cached_external_disk(&dk, cache_ttl)
                                                .map(|c| (c.provider, c.parsed))
                                        })
                                        .await
                                        .ok()
                                        .flatten()
                                    } else {
                                        None
                                    };
                                    let fetched_ext = if disk_ext.is_some() {
                                        disk_ext
                                    } else if let Some(ref q) = query {
                                        crate::external_lyrics::fetch_external_best(
                                            q,
                                            &lyrics_cfg,
                                            force_reload,
                                            &opts,
                                        )
                                        .await
                                    } else {
                                        None
                                    };
                                    if let Some((prov, mut ext_parsed)) = fetched_ext {
                                        let ext_score =
                                            amuseic_lyrics::external::score_lyrics(&ext_parsed);
                                        let apple_score =
                                            amuseic_lyrics::external::score_lyrics(&apple_parsed);
                                        let use_ext = ext_parsed.timing == LyricsTiming::Word
                                            || (ext_parsed.timing == apple_parsed.timing
                                                && ext_score > apple_score);
                                        if use_ext {
                                            ensure_external_songwriters(
                                                &mut ext_parsed,
                                                &apple_parsed.songwriters,
                                            );
                                            if ext_parsed.songwriters.is_empty()
                                                && let Ok(writers) =
                                                    endpoints::fetch_song_songwriters(
                                                        &client, &sf, &lang, &sid,
                                                    )
                                                    .await
                                                {
                                                    ext_parsed.songwriters = writers;
                                                }
                                            LyricsOutcome::Found {
                                                song_id: payload.song_id,
                                                provider: prov,
                                                parsed: ext_parsed,
                                            }
                                        } else {
                                            LyricsOutcome::Found {
                                                song_id: payload.song_id,
                                                provider: "apple".to_owned(),
                                                parsed: apple_parsed,
                                            }
                                        }
                                    } else {
                                        LyricsOutcome::Found {
                                            song_id: payload.song_id,
                                            provider: "apple".to_owned(),
                                            parsed: apple_parsed,
                                        }
                                    }
                                } else {
                                    LyricsOutcome::Found {
                                        song_id: payload.song_id,
                                        provider: "apple".to_owned(),
                                        parsed: apple_parsed,
                                    }
                                }
                            }
                            Err(err) => LyricsOutcome::Error(err.to_string()),
                        },
                        Err(err) => {
                            let is_not_found = matches!(
                                err,
                                amuseic_api::client::ApiError::BadStatus { status: 404, .. }
                                    | amuseic_api::client::ApiError::EmptyBody(_)
                            );
                            let mut ext_outcome = None;
                            if external_enabled {
                                let disk_ext = if !force_reload {
                                    let dk = ext_disk_key.clone();
                                    tokio::task::spawn_blocking(move || {
                                        crate::external_lyrics::get_cached_external_disk(&dk, cache_ttl)
                                            .map(|c| (c.provider, c.parsed))
                                    })
                                    .await
                                    .ok()
                                    .flatten()
                                } else {
                                    None
                                };
                                let fetched_ext = if disk_ext.is_some() {
                                    disk_ext
                                } else if let Some(ref q) = query {
                                    crate::external_lyrics::fetch_external_best(
                                        q,
                                        &lyrics_cfg,
                                        force_reload,
                                        &opts,
                                    )
                                    .await
                                } else {
                                    None
                                };
                                if let Some((prov, mut ext_parsed)) = fetched_ext {
                                    if ext_parsed.songwriters.is_empty()
                                        && let Ok(writers) = endpoints::fetch_song_songwriters(
                                            &client, &sf, &lang, &sid,
                                        )
                                        .await
                                        {
                                            ext_parsed.songwriters = writers;
                                        }
                                    ext_outcome = Some(LyricsOutcome::Found {
                                        song_id: sid.clone(),
                                        provider: prov,
                                        parsed: ext_parsed,
                                    });
                                }
                            }
                            if let Some(found) = ext_outcome {
                                found
                            } else if is_not_found {
                                tracing::debug!(target: "amuseic", scope = "lyrics", "No lyrics available: {err}");
                                LyricsOutcome::NotFound
                            } else {
                                LyricsOutcome::Error(err.to_string())
                            }
                        }
                    }
                };

                let res = match res {
                    LyricsOutcome::Found {
                        song_id,
                        provider,
                        parsed,
                    } => {
                        let offline_mgr = Arc::clone(shared_controller().offline_storage());
                        if offline_mgr.is_track_downloaded(&sid, &song_id)
                            && let Ok(parsed_json) = serde_json::to_string(&parsed) {
                                let tid_c = sid.clone();
                                let cid_c = song_id.clone();
                                let prov_c = provider.clone();
                                tokio::task::spawn_blocking(move || {
                                    let _ = offline_mgr.store_offline_lyrics(
                                        &tid_c,
                                        &cid_c,
                                        "parsed_json",
                                        &prov_c,
                                        &parsed_json,
                                    );
                                });
                            }
                        LyricsOutcome::Found {
                            song_id,
                            provider,
                            parsed,
                        }
                    }
                    other => {
                        let offline_mgr = Arc::clone(shared_controller().offline_storage());
                        let sid_off = sid.clone();
                        let off_payload = tokio::task::spawn_blocking(move || {
                            offline_mgr.load_offline_lyrics(&sid_off, &sid_off)
                        })
                        .await
                        .ok()
                        .flatten();
                        if let Some(off) = off_payload {
                            let parsed_opt = if off.kind == "ttml" {
                                parse_lyrics_with_options(&off.data, &opts).ok()
                            } else {
                                serde_json::from_str::<ParsedLyrics>(&off.data).ok()
                            };
                            if let Some(parsed) = parsed_opt {
                                LyricsOutcome::Found {
                                    song_id: sid.clone(),
                                    provider: off.provider,
                                    parsed,
                                }
                            } else {
                                other
                            }
                        } else {
                            other
                        }
                    }
                };

                if let LyricsOutcome::Found {
                    ref song_id,
                    ref provider,
                    ref parsed,
                } = res
                {
                    let entry = crate::external_lyrics::CachedLyricsEntry {
                        song_id: song_id.clone(),
                        provider: provider.clone(),
                        parsed: parsed.clone(),
                    };
                    crate::external_lyrics::put_cached_session_lyrics(
                        session_key,
                        entry.clone(),
                    );
                    if provider != "apple" {
                        let dk = ext_disk_key.clone();
                        tokio::task::spawn_blocking(move || {
                            crate::external_lyrics::put_cached_external_disk(&dk, &entry, cache_ttl);
                        });
                    }
                }
                res
            };

            let prepared_outcome = match outcome {
                LyricsOutcome::Found {
                    song_id,
                    provider,
                    parsed,
                } => Ok(prepare_lyrics_payload(song_id, provider, parsed)),
                LyricsOutcome::NotFound => Err(None),
                LyricsOutcome::Error(msg) => Err(Some(msg)),
            };

            let _ = qt_thread.queue(move |mut qobj| {
                if qobj.as_ref().active_req_id != req_id {
                    return;
                }
                match prepared_outcome {
                    Ok(prep) => {
                        let has_tr = prep.parsed.has_translations;
                        let need_tl_for_parsed = needs_transliteration_fetch(
                            &prep.parsed,
                            &qobj.as_ref().lyrics_config,
                        );
                        let has_lines = !prep.parsed.lines.is_empty();
                        apply_prepared_lyrics(qobj.as_mut(), prep);
                        if has_lines {
                            let allow_ext_tr_tl = qobj.as_ref().offline_romanization_enabled;
                            let need_tr = allow_ext_tr_tl
                                && qobj.as_ref().show_translation
                                && (!has_tr || qobj.as_ref().lyrics_config.override_translate_target);
                            let need_tl = allow_ext_tr_tl
                                && qobj.as_ref().show_transliteration
                                && need_tl_for_parsed;
                            if need_tr {
                                qobj.as_mut().request_translation(false);
                            }
                            if need_tl {
                                qobj.as_mut().request_transliteration(false);
                            }
                        }
                    }
                    Err(None) => {
                        qobj.as_mut().set_loading(false);
                        qobj.as_mut().set_has_lyrics(false);
                        qobj.as_mut().set_error_message(QString::default());
                    }
                    Err(Some(msg)) => {
                        log_error("lyrics", &msg);
                        qobj.as_mut().set_loading(false);
                        qobj.as_mut().set_has_lyrics(false);
                        qobj.as_mut()
                            .set_error_message(QString::from("Unable to load lyrics"));
                    }
                }
            });
        });
    }

    pub fn update_playback_position(mut self: Pin<&mut Self>, pos_ms: i64) {
        let Some(state) = self
            .as_ref()
            .engine
            .as_ref()
            .map(|e| e.state_at(pos_ms.max(0) as u64))
        else {
            return;
        };
        let line_idx = state.active_line_index.map(|i| i as i32).unwrap_or(-1);
        let word_idx = state.active_word_index.map(|i| i as i32).unwrap_or(-1);
        let bg_idx = state.active_bg_word_index.map(|i| i as i32).unwrap_or(-1);

        if self.active_line_index != line_idx {
            self.as_mut().set_active_line_index(line_idx);
        }
        if self.active_word_index != word_idx {
            self.as_mut().set_active_word_index(word_idx);
        }
        if (self.active_word_progress - state.active_word_progress).abs() > 0.015 {
            self.as_mut()
                .set_active_word_progress(state.active_word_progress);
        }
        if self.active_bg_word_index != bg_idx {
            self.as_mut().set_active_bg_word_index(bg_idx);
        }
    }

    pub fn update_lyrics_config(mut self: Pin<&mut Self>, config_json: &QString) {
        let cfg = crate::external_lyrics::LyricsConfig::from_json(&config_json.to_string());
        let rom_cfg_changed = {
            let prev = &self.as_ref().lyrics_config;
            prev.romanization_provider != cfg.romanization_provider
                || prev.transliteration_target_script != cfg.transliteration_target_script
                || prev.gemini_romanization_model != cfg.gemini_romanization_model
                || prev.open_router_model != cfg.open_router_model
        };
        let custom_url = cfg.custom_kpoe_url.clone();
        self.as_mut().rust_mut().lyrics_config = cfg;
        self.as_mut()
            .set_custom_kpoe_url(QString::from(&custom_url));
        if rom_cfg_changed
            && self.offline_romanization_enabled
            && self.show_transliteration
            && self.has_lyrics
        {
            let need_tl = self
                .as_ref()
                .engine
                .as_ref()
                .map(|e| needs_transliteration_fetch(e.parsed(), &self.as_ref().lyrics_config))
                .unwrap_or(false);
            if need_tl {
                self.request_transliteration(false);
            }
        }
    }

    pub fn clear_lyrics_cache(self: Pin<&mut Self>) {
        shared_runtime().spawn(async {
            let _ =
                tokio::task::spawn_blocking(crate::external_lyrics::clear_all_lyrics_caches).await;
        });
    }

    pub fn request_translation(mut self: Pin<&mut Self>, force_reload: bool) {
        let Some(parsed) = self.as_ref().engine.as_ref().map(|e| e.parsed().clone()) else {
            return;
        };
        if parsed.lines.is_empty() {
            return;
        }
        let sid = self.song_id.to_string();
        let active_prov = self.active_provider.to_string();
        let cfg = self.lyrics_config.clone();
        let base_req_id = self.active_req_id;
        let next_trans_req = self.trans_req_id.wrapping_add(1);
        self.as_mut().rust_mut().trans_req_id = next_trans_req;
        self.as_mut().set_translation_loading(true);

        let qt_thread = self.qt_thread();
        let ctrl = Arc::clone(shared_controller());

        shared_runtime().spawn(async move {
            let (_, app_lang) = current_locale();
            let snap = ctrl.snapshot().await;
            let query = if snap.track_id == sid
                && (!snap.track_title.is_empty() || !snap.track_artist.is_empty())
            {
                Some(crate::external_lyrics::TrackLyricsQuery {
                    title: snap.track_title,
                    artist: snap.track_artist,
                    album: snap.track_album,
                    duration_secs: (snap.duration_ms as f64) / 1000.0,
                    is_video: snap.is_video,
                    isrc: None,
                })
            } else {
                None
            };

            let res = crate::lyrics_translation::translate_parsed_lyrics(
                &parsed,
                &sid,
                &active_prov,
                query.as_ref(),
                &app_lang,
                &cfg,
                force_reload,
            )
            .await;

            let _ = qt_thread.queue(move |mut qobj| {
                if qobj.as_ref().active_req_id != base_req_id
                    || qobj.as_ref().trans_req_id != next_trans_req
                {
                    return;
                }
                qobj.as_mut().set_translation_loading(false);
                match res {
                    Ok(translated) => {
                        let mut merged = qobj
                            .as_ref()
                            .engine
                            .as_ref()
                            .map(|e| e.parsed().clone())
                            .unwrap_or_else(|| translated.clone());
                        if merged.lines.len() == translated.lines.len() {
                            for (dst, src) in merged.lines.iter_mut().zip(translated.lines.iter()) {
                                dst.translation = src.translation.clone();
                            }
                            for (dv, sv) in merged.verses.iter_mut().zip(translated.verses.iter()) {
                                for (dl, sl) in dv.lines.iter_mut().zip(sv.lines.iter()) {
                                    dl.translation = sl.translation.clone();
                                }
                            }
                            merged.has_translations = translated.has_translations;
                            merged.is_translation_automatically_created =
                                translated.is_translation_automatically_created;
                        } else {
                            merged = translated;
                        }
                        apply_parsed_lyrics(qobj, &sid, &active_prov, merged);
                    }
                    Err(err) => {
                        log_error("lyrics_translation", &err);
                    }
                }
            });
        });
    }

    pub fn request_transliteration(mut self: Pin<&mut Self>, force_reload: bool) {
        let Some(parsed) = self.as_ref().engine.as_ref().map(|e| e.parsed().clone()) else {
            return;
        };
        if parsed.lines.is_empty() {
            return;
        }
        let sid = self.song_id.to_string();
        let active_prov = self.active_provider.to_string();
        let cfg = self.lyrics_config.clone();
        let base_req_id = self.active_req_id;
        let next_rom_req = self.rom_req_id.wrapping_add(1);
        self.as_mut().rust_mut().rom_req_id = next_rom_req;
        self.as_mut().set_transliteration_loading(true);

        let qt_thread = self.qt_thread();
        let ctrl = Arc::clone(shared_controller());

        shared_runtime().spawn(async move {
            let (_, app_lang) = current_locale();
            let snap = ctrl.snapshot().await;
            let query = if snap.track_id == sid
                && (!snap.track_title.is_empty() || !snap.track_artist.is_empty())
            {
                Some(crate::external_lyrics::TrackLyricsQuery {
                    title: snap.track_title,
                    artist: snap.track_artist,
                    album: snap.track_album,
                    duration_secs: (snap.duration_ms as f64) / 1000.0,
                    is_video: snap.is_video,
                    isrc: None,
                })
            } else {
                None
            };

            let res = crate::lyrics_translation::romanize_parsed_lyrics(
                &parsed,
                &sid,
                &active_prov,
                query.as_ref(),
                &app_lang,
                &cfg,
                force_reload,
            )
            .await;

            let _ = qt_thread.queue(move |mut qobj| {
                if qobj.as_ref().active_req_id != base_req_id
                    || qobj.as_ref().rom_req_id != next_rom_req
                {
                    return;
                }
                qobj.as_mut().set_transliteration_loading(false);
                match res {
                    Ok(romanized) => {
                        let mut merged = qobj
                            .as_ref()
                            .engine
                            .as_ref()
                            .map(|e| e.parsed().clone())
                            .unwrap_or_else(|| romanized.clone());
                        if merged.lines.len() == romanized.lines.len() {
                            for (dst, src) in merged.lines.iter_mut().zip(romanized.lines.iter()) {
                                dst.transliteration = src.transliteration.clone();
                                dst.transliteration_text = src.transliteration_text.clone();
                            }
                            for (dv, sv) in merged.verses.iter_mut().zip(romanized.verses.iter()) {
                                for (dl, sl) in dv.lines.iter_mut().zip(sv.lines.iter()) {
                                    dl.transliteration = sl.transliteration.clone();
                                    dl.transliteration_text = sl.transliteration_text.clone();
                                }
                            }
                            merged.has_transliterations = romanized.has_transliterations;
                            merged.is_transliteration_automatically_created =
                                romanized.is_transliteration_automatically_created;
                        } else {
                            merged = romanized;
                        }
                        apply_parsed_lyrics(qobj, &sid, &active_prov, merged);
                    }
                    Err(err) => {
                        log_error("lyrics_romanization", &err);
                    }
                }
            });
        });
    }

    pub fn set_translation_enabled(mut self: Pin<&mut Self>, enabled: bool) {
        self.as_mut().set_show_translation(enabled);
        let show_tl = self.show_transliteration;
        if let Some(ev) = self
            .as_mut()
            .rust_mut()
            .tracker
            .update(enabled, show_tl, now_epoch_ms())
        {
            spawn_lyric_telemetry(
                ev.lyric_id,
                ev.language,
                ev.display_type,
                ev.display_translation,
                ev.display_transliteration,
                ev.duration_ms,
            );
        }
        if enabled
            && self.offline_romanization_enabled
            && self.has_lyrics
            && (!self.has_translations || self.lyrics_config.override_translate_target)
        {
            self.request_translation(false);
        }
    }

    pub fn set_transliteration_enabled(mut self: Pin<&mut Self>, enabled: bool) {
        self.as_mut().set_show_transliteration(enabled);
        let show_tr = self.show_translation;
        if let Some(ev) = self
            .as_mut()
            .rust_mut()
            .tracker
            .update(show_tr, enabled, now_epoch_ms())
        {
            spawn_lyric_telemetry(
                ev.lyric_id,
                ev.language,
                ev.display_type,
                ev.display_translation,
                ev.display_transliteration,
                ev.duration_ms,
            );
        }
        if enabled && self.offline_romanization_enabled && self.has_lyrics {
            let need_tl = self
                .as_ref()
                .engine
                .as_ref()
                .map(|e| needs_transliteration_fetch(e.parsed(), &self.as_ref().lyrics_config))
                .unwrap_or(!self.has_transliterations);
            if need_tl {
                self.request_transliteration(false);
            }
        }
    }

    pub fn set_offline_romanizer_enabled(mut self: Pin<&mut Self>, enabled: bool) {
        self.as_mut().set_offline_romanization_enabled(enabled);
        if !enabled {
            return;
        }
        if !prefers_offline_romanization(&self.as_ref().lyrics_config) {
            if self.show_transliteration && self.has_lyrics {
                let need_tl = self
                    .as_ref()
                    .engine
                    .as_ref()
                    .map(|e| needs_transliteration_fetch(e.parsed(), &self.as_ref().lyrics_config))
                    .unwrap_or(false);
                if need_tl {
                    self.request_transliteration(false);
                }
            }
            return;
        }
        let sid = self.song_id.to_string();
        let maybe_updated = self
            .as_ref()
            .engine
            .as_ref()
            .map(|e| e.parsed().clone())
            .filter(|p| !p.has_transliterations)
            .and_then(|mut parsed| {
                if apply_offline_romanization(&mut parsed.lines, &mut parsed.verses) {
                    parsed.has_transliterations = true;
                    if parsed.is_transliteration_automatically_created.is_none() {
                        parsed.is_transliteration_automatically_created = Some(true);
                    }
                    Some(parsed)
                } else {
                    None
                }
            });
        if let Some(parsed) = maybe_updated {
            let cur_prov = self.active_provider.to_string();
            apply_parsed_lyrics(self, &sid, &cur_prov, parsed);
        }
    }

    pub fn set_drawer_open(mut self: Pin<&mut Self>, open: bool) {
        let was_open = self.drawer_open;
        let show_tr = self.show_translation;
        let show_tl = self.show_transliteration;
        let sid = self.song_id.to_string();
        let mut rust = self.as_mut().rust_mut();
        rust.drawer_open = open;
        if open && !was_open {
            let rust_ref = &mut *rust;
            if let Some(parsed) = rust_ref.engine.as_ref().map(|e| e.parsed())
                && !parsed.lines.is_empty()
                && !sid.is_empty()
            {
                let ev = rust_ref
                    .tracker
                    .start(&sid, parsed, show_tr, show_tl, now_epoch_ms());
                spawn_lyric_telemetry(
                    ev.lyric_id,
                    ev.language,
                    ev.display_type,
                    ev.display_translation,
                    ev.display_transliteration,
                    ev.duration_ms,
                );
            }
        } else if !open
            && was_open
            && let Some(stop_ev) = rust.tracker.stop(now_epoch_ms())
        {
            spawn_lyric_telemetry(
                stop_ev.lyric_id,
                stop_ev.language,
                stop_ev.display_type,
                stop_ev.display_translation,
                stop_ev.display_transliteration,
                stop_ev.duration_ms,
            );
        }
    }

    pub fn fetch_snippet(
        mut self: Pin<&mut Self>,
        song_id: &QString,
        ts_ms: i64,
        te_ms: i64,
        tk: &QString,
        fallback_lines_json: &QString,
        title: &QString,
        artist: &QString,
        album: &QString,
        artwork_url: &QString,
    ) {
        let sid = song_id.to_string();
        let tk_str = tk.to_string();
        let ts = ts_ms.max(0) as u64;
        let te = te_ms.max(ts_ms).max(0) as u64;
        let fallback_lines: Vec<String> =
            serde_json::from_str(&fallback_lines_json.to_string()).unwrap_or_default();
        let t_str = title.to_string();
        let ar_str = artist.to_string();
        let al_str = album.to_string();
        let art_str = artwork_url.to_string();

        let req_id = self.snippet_req_id.wrapping_add(1);
        self.as_mut().rust_mut().snippet_req_id = req_id;
        self.as_mut().set_snippet_loading(true);
        self.as_mut().set_snippet_error(QString::default());

        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());

        shared_runtime().spawn(async move {
            let (sf, lang) = current_locale();
            let payload = match endpoints::fetch_lyrics_snippet(
                &client, &sf, &lang, &sid, ts, te, &tk_str,
            )
            .await
            {
                Ok(mut p) => {
                    if p.snippet_lines.is_empty() {
                        p.snippet_lines = fallback_lines;
                    }
                    if p.song_name.is_empty() {
                        p.song_name = t_str;
                    }
                    if p.artist_name.is_empty() {
                        p.artist_name = ar_str;
                    }
                    if p.album_name.is_empty() {
                        p.album_name = al_str;
                    }
                    if p.artwork_url.is_empty() {
                        p.artwork_url = art_str;
                    }
                    if p.share_url.is_empty() {
                        p.share_url = format!(
                            "https://music.apple.com/{sf}/lyrics/{sid}?ts={ts}&te={te}&tk={tk_str}"
                        );
                    }
                    p
                }
                Err(_) => endpoints::LyricsSnippetPayload {
                    song_id: sid.clone(),
                    song_name: t_str,
                    artist_name: ar_str,
                    album_name: al_str,
                    artwork_url: art_str,
                    share_url: format!(
                        "https://music.apple.com/{sf}/lyrics/{sid}?ts={ts}&te={te}&tk={tk_str}"
                    ),
                    snippet_lines: fallback_lines,
                    start_ms: ts,
                    end_ms: te,
                },
            };

            let json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into());
            let _ = qt_thread.queue(move |mut qobj| {
                if qobj.as_ref().snippet_req_id != req_id {
                    return;
                }
                qobj.as_mut().set_snippet_loading(false);
                qobj.as_mut().set_snippet_json(QString::from(&json));
            });
        });
    }

    pub fn load_mock_ttml_sample(mut self: Pin<&mut Self>) {
        if let Ok(parsed) = parse_lyrics(SAMPLE_MOCK_TTML) {
            let next_req = self.active_req_id.wrapping_add(1);
            self.as_mut().rust_mut().active_req_id = next_req;
            apply_parsed_lyrics(self.as_mut(), "1506824657-1", "apple", parsed);
            self.as_mut().set_show_translation(true);
            self.as_mut().update_playback_position(14_000);
        }
    }
}
