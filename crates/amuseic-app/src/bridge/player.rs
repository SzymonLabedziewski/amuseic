use super::page::offline_album_key;
use super::qobject;
use super::state::{
    current_locale, is_local_cast_flag_enabled, load_persisted_playback_state, log_error,
    save_persisted_playback_state, settings_file_path, shared_cast_manager, shared_client,
    shared_controller, shared_hls_backend, shared_library_store, shared_runtime,
    wait_for_session_boot,
};
use amuseic_api::endpoints;
use amuseic_core::models::TrackItem;
use amuseic_musickit::controller::{MusicKitController, PlaybackSnapshot};
use amuseic_playback::WvdDeviceInfo;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use std::collections::HashMap;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock, RwLock as StdRwLock};
use std::time::{SystemTime, UNIX_EPOCH};

fn apple_store_2fa_sender() -> &'static Mutex<Option<std::sync::mpsc::Sender<String>>> {
    static TX: OnceLock<Mutex<Option<std::sync::mpsc::Sender<String>>>> = OnceLock::new();
    TX.get_or_init(|| Mutex::new(None))
}

pub struct PlayerBridgeRust {
    pub(super) is_playing: bool,
    pub(super) is_loading: bool,
    pub(super) has_track: bool,
    pub(super) is_preview: bool,
    pub(super) audio_badge: QString,
    pub(super) audio_detail: QString,
    pub(super) audio_quality: QString,
    pub(super) sing_available: bool,
    pub(super) sing_enabled: bool,
    pub(super) sing_downloading: bool,
    pub(super) sing_download_progress: f64,
    pub(super) sing_status: QString,
    pub(super) sing_backend: QString,
    pub(super) sing_model: QString,
    pub(super) vocal_level: f64,
    pub(super) track_id: QString,
    pub(super) track_kind: QString,
    pub(super) track_title: QString,
    pub(super) track_is_explicit: bool,
    pub(super) track_subtitle: QString,
    pub(super) track_artist: QString,
    pub(super) track_album: QString,
    pub(super) track_artwork_url: QString,
    pub(super) track_artwork_video_url: QString,
    pub(super) track_artist_id: QString,
    pub(super) track_artists_json: QString,
    pub(super) track_album_id: QString,
    pub(super) track_is_favorited: bool,
    pub(super) position_ms: i64,
    pub(super) duration_ms: i64,
    pub(super) progress: f64,
    pub(super) is_shuffled: bool,
    pub(super) repeat_mode: i32,
    pub(super) autoplay_enabled: bool,
    pub(super) volume: f64,
    pub(super) is_muted: bool,
    pub(super) lyrics_open: bool,
    pub(super) queue_open: bool,
    pub(super) current_index: i32,
    pub(super) queue_context_title: QString,
    pub(super) queue_json: QString,
    pub(super) history_json: QString,
    pub(super) playback_error: QString,
    pub(super) drm_cdm_loaded: bool,
    pub(super) drm_device_info: QString,
    pub(super) is_video: bool,
    pub(super) video_url: QString,
    pub(super) video_subtitles_json: QString,
    pub(super) discord_rpc_status: QString,
    pub(super) lastfm_status: QString,
    pub(super) listenbrainz_status: QString,
    pub(super) wrapper_status: QString,
    pub(super) apple_store_signed_in: bool,
    pub(super) apple_store_status: QString,
    pub(super) apple_store_needs_2fa: bool,
    pub(super) apple_store_device_info: QString,
    pub(super) apple_store_has_device: bool,
    pub(super) apple_store_device_limit: bool,
    pub(super) lastfm_pending_token: QString,
    pub(super) lastfm_auth_url: QString,
    pub(super) lastfm_session_key: QString,
    pub(super) lastfm_username: QString,
    pub(super) listenbrainz_username: QString,
    pub(super) offline_stats_json: QString,
    pub(super) offline_status_message: QString,
    pub(super) offline_revision: i32,
    pub(super) cast_connected: bool,
    pub(super) cast_connecting: bool,
    pub(super) cast_scanning: bool,
    pub(super) cast_device_id: QString,
    pub(super) cast_device_name: QString,
    pub(super) cast_device_protocol: QString,
    pub(super) cast_status_text: QString,
    pub(super) cast_devices_json: QString,
    pub(super) cast_stream_url: QString,
    pub(super) cast_error: QString,
    pub(super) cast_tv_visuals_active: bool,
    pub(super) cast_ffmpeg_available: bool,
    pub(super) cast_local_screen_enabled: bool,
    pub(super) last_video_seek_seq: u64,
}

impl Default for PlayerBridgeRust {
    fn default() -> Self {
        Self {
            is_playing: false,
            is_loading: false,
            has_track: false,
            is_preview: false,
            audio_badge: QString::default(),
            audio_detail: QString::default(),
            audio_quality: QString::from("aac"),
            sing_available: false,
            sing_enabled: false,
            sing_downloading: false,
            sing_download_progress: 0.0,
            sing_status: QString::from("Off"),
            sing_backend: QString::from("onnx_gpu"),
            sing_model: QString::from(
                amuseic_playback::SingModelKind::default_for_platform().as_str_key(),
            ),
            vocal_level: 0.15,
            track_id: QString::default(),
            track_kind: QString::default(),
            track_title: QString::default(),
            track_is_explicit: false,
            track_subtitle: QString::default(),
            track_artist: QString::default(),
            track_album: QString::default(),
            track_artwork_url: QString::default(),
            track_artwork_video_url: QString::default(),
            track_artist_id: QString::default(),
            track_artists_json: QString::from("[]"),
            track_album_id: QString::default(),
            track_is_favorited: false,
            position_ms: 0,
            duration_ms: 0,
            progress: 0.0,
            is_shuffled: false,
            repeat_mode: 0,
            autoplay_enabled: true,
            volume: 0.8,
            is_muted: false,
            lyrics_open: false,
            queue_open: false,
            current_index: -1,
            queue_context_title: QString::default(),
            queue_json: QString::from("[]"),
            history_json: QString::from("[]"),
            playback_error: QString::default(),
            drm_cdm_loaded: false,
            drm_device_info: QString::default(),
            is_video: false,
            video_url: QString::default(),
            video_subtitles_json: QString::from("[]"),
            discord_rpc_status: QString::from("Disabled"),
            lastfm_status: QString::from("Disabled"),
            listenbrainz_status: QString::from("Disabled"),
            wrapper_status: QString::from("Not configured"),
            apple_store_signed_in: false,
            apple_store_status: QString::from("Not signed in"),
            apple_store_needs_2fa: false,
            apple_store_device_info: QString::from("No local virtual device provisioned"),
            apple_store_has_device: false,
            apple_store_device_limit: false,
            lastfm_pending_token: QString::default(),
            lastfm_auth_url: QString::default(),
            lastfm_session_key: QString::default(),
            lastfm_username: QString::default(),
            listenbrainz_username: QString::default(),
            offline_stats_json: QString::from("{}"),
            offline_status_message: QString::default(),
            offline_revision: 0,
            cast_connected: false,
            cast_connecting: false,
            cast_scanning: false,
            cast_device_id: QString::default(),
            cast_device_name: QString::default(),
            cast_device_protocol: QString::default(),
            cast_status_text: QString::default(),
            cast_devices_json: QString::from("[]"),
            cast_stream_url: QString::default(),
            cast_error: QString::default(),
            cast_tv_visuals_active: false,
            cast_ffmpeg_available: amuseic_playback::cast::is_ffmpeg_available(),
            cast_local_screen_enabled: is_local_cast_flag_enabled(),
            last_video_seek_seq: 0,
        }
    }
}

fn format_wvd_info(info: &WvdDeviceInfo) -> String {
    let label = [info.company_name.as_str(), info.model_name.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if label.is_empty() {
        format!("Widevine L{}", info.security_level)
    } else {
        format!("Widevine L{} ({label})", info.security_level)
    }
}

fn resolve_cast_inputs(
    snap: &PlaybackSnapshot,
) -> (
    amuseic_playback::CastTrackMetadata,
    Option<amuseic_playback::CastDirectSource>,
    bool,
) {
    let meta = amuseic_playback::CastTrackMetadata {
        title: snap.track_title.clone(),
        artist: snap.track_artist.clone(),
        album: snap.track_album.clone(),
        artwork_url: snap.track_artwork_url.clone(),
        duration_ms: snap.duration_ms,
        is_video: snap.is_video,
    };
    if snap.is_video && !snap.video_url.trim().is_empty() {
        let lan_ip = amuseic_playback::cast::detect_lan_ipv4();
        let lan_url = snap
            .video_url
            .replace("http://127.0.0.1:", &format!("http://{lan_ip}:"))
            .replace("http://localhost:", &format!("http://{lan_ip}:"));
        let ctype = if lan_url.contains(".m3u8") {
            "application/vnd.apple.mpegurl"
        } else {
            "video/mp4"
        };
        return (
            meta,
            Some(amuseic_playback::CastDirectSource::DirectUrl {
                url: lan_url,
                content_type: ctype.to_owned(),
                is_live: false,
            }),
            false,
        );
    }
    let backend = shared_hls_backend();
    let sing_on = backend.sing_engine().is_enabled();
    let direct_source = if sing_on {
        None
    } else {
        backend.current_cast_source()
    };
    (meta, direct_source, sing_on)
}

fn apply_cast_status_to_qt(
    qt_thread: &cxx_qt::CxxQtThread<qobject::PlayerBridge>,
    st: amuseic_playback::CastStatus,
) {
    let _ = qt_thread.queue(move |mut qobj| {
        qobj.as_mut().set_cast_connected(st.connected);
        qobj.as_mut().set_cast_connecting(st.connecting);
        qobj.as_mut().set_cast_scanning(st.scanning);
        qobj.as_mut()
            .set_cast_device_id(QString::from(&st.device_id));
        qobj.as_mut()
            .set_cast_device_name(QString::from(&st.device_name));
        qobj.as_mut()
            .set_cast_device_protocol(QString::from(&st.protocol));
        qobj.as_mut().set_cast_status_text(QString::from(&st.state));
        qobj.as_mut()
            .set_cast_stream_url(QString::from(&st.stream_url));
        qobj.as_mut().set_cast_error(QString::from(&st.error));
        qobj.as_mut()
            .set_cast_tv_visuals_active(st.tv_visuals_active);
    });
}

fn spawn_cast_sing_refresh() {
    let cast = Arc::clone(shared_cast_manager());
    if !cast.is_active() {
        return;
    }
    let ctrl = Arc::clone(shared_controller());
    shared_runtime().spawn(async move {
        let snap = ctrl.snapshot().await;
        let (meta, direct_source, sing_on) = resolve_cast_inputs(&snap);
        cast.update_track(meta, direct_source, sing_on, snap.position_ms)
            .await;
    });
}

fn push_snapshot_to_qt(
    qt_thread: &cxx_qt::CxxQtThread<qobject::PlayerBridge>,
    snap: PlaybackSnapshot,
) {
    {
        let cast = Arc::clone(shared_cast_manager());
        if cast.is_active() {
            let (meta, direct_source, sing_on) = resolve_cast_inputs(&snap);
            let is_playing = snap.is_playing;
            let pos_ms = snap.position_ms;
            let qt_cast = qt_thread.clone();
            shared_runtime().spawn(async move {
                let prev_tv = cast.is_tv_visuals_active();
                cast.update_track(meta, direct_source, sing_on, pos_ms)
                    .await;
                cast.set_playing(is_playing).await;
                if cast.is_tv_visuals_active() != prev_tv {
                    let st = cast.status().await;
                    apply_cast_status_to_qt(&qt_cast, st);
                }
            });
        }
    }
    {
        let (sf, _) = current_locale();
        let track_snap = crate::integrations::TrackSnapshot {
            has_track: snap.has_track,
            is_playing: snap.is_playing,
            track_id: snap.track_id.clone(),
            title: snap.track_title.clone(),
            artist: snap.track_artist.clone(),
            album: snap.track_album.clone(),
            artwork_url: snap.track_artwork_url.clone(),
            position_ms: snap.position_ms,
            duration_ms: snap.duration_ms,
            storefront: sf,
        };
        let qt_int = qt_thread.clone();
        shared_runtime().spawn(async move {
            let (d_st, l_st, lb_st) = crate::integrations::shared_integrations()
                .on_playback_tick(track_snap)
                .await;
            if d_st.is_some() || l_st.is_some() || lb_st.is_some() {
                let _ = qt_int.queue(move |mut qobj| {
                    if let Some(ds) = d_st {
                        let q = QString::from(&ds);
                        if qobj.discord_rpc_status() != &q {
                            qobj.as_mut().set_discord_rpc_status(q);
                        }
                    }
                    if let Some(ls) = l_st {
                        let q = QString::from(&ls);
                        if qobj.lastfm_status() != &q {
                            qobj.as_mut().set_lastfm_status(q);
                        }
                    }
                    if let Some(lbs) = lb_st {
                        let q = QString::from(&lbs);
                        if qobj.listenbrainz_status() != &q {
                            qobj.as_mut().set_listenbrainz_status(q);
                        }
                    }
                });
            }
        });
    }
    let queue_json = serde_json::to_string(&snap.queue).unwrap_or_else(|_| "[]".into());
    let history_json = serde_json::to_string(&snap.history).unwrap_or_else(|_| "[]".into());
    let track_artists_json =
        serde_json::to_string(&snap.track_artists).unwrap_or_else(|_| "[]".into());
    let qt_thread_fav = qt_thread.clone();
    let qt_thread_artvid = qt_thread.clone();
    let _ = qt_thread.queue(move |mut qobj| {
        let new_tid = QString::from(&snap.track_id);
        let track_changed = qobj.track_id() != &new_tid;
        qobj.as_mut().set_is_playing(snap.is_playing);
        qobj.as_mut().set_is_loading(snap.is_loading);
        qobj.as_mut().set_has_track(snap.has_track);
        qobj.as_mut().set_is_preview(snap.is_preview);
        let sing_eng = shared_hls_backend().sing_engine();
        let eff_badge = if snap.audio_badge.is_empty() && sing_eng.is_enabled() {
            "Sing"
        } else {
            snap.audio_badge.as_str()
        };
        qobj.as_mut().set_audio_badge(QString::from(eff_badge));
        qobj.as_mut()
            .set_audio_detail(QString::from(&snap.audio_detail));
        qobj.as_mut()
            .set_audio_quality(QString::from(&snap.audio_quality));
        qobj.as_mut().set_track_id(new_tid);
        qobj.as_mut()
            .set_track_kind(QString::from(&snap.track_kind));
        qobj.as_mut()
            .set_track_title(QString::from(&snap.track_title));
        qobj.as_mut().set_track_is_explicit(snap.track_is_explicit);
        qobj.as_mut()
            .set_track_subtitle(QString::from(&snap.track_subtitle));
        qobj.as_mut()
            .set_track_artist(QString::from(&snap.track_artist));
        qobj.as_mut()
            .set_track_album(QString::from(&snap.track_album));
        qobj.as_mut()
            .set_track_artwork_url(QString::from(&snap.track_artwork_url));
        qobj.as_mut()
            .set_track_artist_id(QString::from(&snap.track_artist_id));
        qobj.as_mut()
            .set_track_artists_json(QString::from(&track_artists_json));
        qobj.as_mut()
            .set_track_album_id(QString::from(&snap.track_album_id));
        let synced_snap_pos = shared_cast_manager().sync_position_ms(snap.position_ms);
        let synced_snap_prog = if snap.duration_ms > 0 {
            (synced_snap_pos as f64 / snap.duration_ms as f64).clamp(0.0, 1.0)
        } else {
            snap.progress
        };
        qobj.as_mut().set_position_ms(synced_snap_pos as i64);
        qobj.as_mut().set_duration_ms(snap.duration_ms as i64);
        qobj.as_mut().set_progress(synced_snap_prog);
        qobj.as_mut().set_is_shuffled(snap.is_shuffled);
        qobj.as_mut().set_repeat_mode(snap.repeat_mode);
        qobj.as_mut().set_autoplay_enabled(snap.autoplay_enabled);
        qobj.as_mut().set_volume(snap.volume);
        qobj.as_mut().set_is_muted(snap.is_muted);
        qobj.as_mut().set_current_index(snap.current_index);
        let ctx_q = QString::from(&snap.queue_context_title);
        if qobj.queue_context_title() != &ctx_q {
            qobj.as_mut().set_queue_context_title(ctx_q);
        }
        let queue_q = QString::from(&queue_json);
        if qobj.queue_json() != &queue_q {
            qobj.as_mut().set_queue_json(queue_q);
        }
        let history_q = QString::from(&history_json);
        if qobj.history_json() != &history_q {
            qobj.as_mut().set_history_json(history_q);
        }
        qobj.as_mut().set_is_video(snap.is_video);
        qobj.as_mut().set_video_url(QString::from(&snap.video_url));
        qobj.as_mut()
            .set_video_subtitles_json(QString::from(&snap.video_subtitles_json));
        if snap.is_video && snap.video_seek_seq != qobj.rust().last_video_seek_seq {
            qobj.as_mut().rust_mut().last_video_seek_seq = snap.video_seek_seq;
            qobj.as_mut().video_seek_requested(snap.video_seek_ms as i64);
        }
        if !snap.status_notice.is_empty() {
            let notice = QString::from(&snap.status_notice);
            if qobj.playback_error() != &notice {
                qobj.as_mut().set_playback_error(notice);
            }
        }
        let limit_hit = shared_hls_backend().apple_store().last_device_limit_hit();
        if *qobj.apple_store_device_limit() != limit_hit {
            qobj.as_mut().set_apple_store_device_limit(limit_hit);
            if limit_hit {
                qobj.as_mut().set_playback_error(QString::from(
                    "Apple Music device limit reached. Open Settings → General → Manage Devices to remove unused devices.",
                ));
            }
        }
        if track_changed {
            qobj.as_mut().set_track_is_favorited(false);
            qobj.as_mut()
                .set_track_artwork_video_url(QString::default());
            let tid = snap.track_id.clone();
            let tkind = snap.track_kind.clone();
            let talb = snap.track_album_id.clone();
            let tart = snap.track_artist_id.clone();
            let t_artists_empty = snap.track_artists.is_empty();
            if !tid.is_empty() {
                if tart.is_empty() || talb.is_empty() || t_artists_empty {
                    let tid_rel = tid.clone();
                    let tkind_rel = tkind.clone();
                    let qt_thread_rel = qt_thread_fav.clone();
                    shared_runtime().spawn(async move {
                        let client = Arc::clone(shared_client());
                        let (sf, lang) = current_locale();
                        let (aid, albid, artists) = endpoints::fetch_track_artists_and_relations(
                            &client, &sf, &lang, &tid_rel, &tkind_rel,
                        )
                        .await;
                        if !aid.is_empty() || !albid.is_empty() || !artists.is_empty() {
                            let artists_json =
                                serde_json::to_string(&artists).unwrap_or_else(|_| "[]".into());
                            let expected = QString::from(&tid_rel);
                            let _ = qt_thread_rel.queue(move |mut q| {
                                if q.track_id() == &expected {
                                    if !aid.is_empty() && q.track_artist_id().is_empty() {
                                        q.as_mut().set_track_artist_id(QString::from(&aid));
                                    }
                                    if !albid.is_empty() && q.track_album_id().is_empty() {
                                        q.as_mut().set_track_album_id(QString::from(&albid));
                                    }
                                    if !artists.is_empty() {
                                        let cur = q.track_artists_json().to_string();
                                        if cur.is_empty() || cur == "[]" {
                                            q.as_mut()
                                                .set_track_artists_json(QString::from(&artists_json));
                                        }
                                    }
                                }
                            });
                        }
                    });
                }
                let tid_fav = tid.clone();
                let tkind_fav = tkind.clone();
                shared_runtime().spawn(async move {
                    let client = Arc::clone(shared_client());
                    let (sf, lang) = current_locale();
                    let fav = endpoints::fetch_track_favorite_state(
                        &client, &sf, &lang, &tkind_fav, &tid_fav,
                    )
                    .await;
                    let expected = QString::from(&tid_fav);
                    let _ = qt_thread_fav.queue(move |mut q| {
                        if q.track_id() == &expected {
                            q.as_mut().set_track_is_favorited(fav);
                        }
                    });
                });
                shared_runtime().spawn(async move {
                    static ART_VIDEO_CACHE: OnceLock<StdRwLock<HashMap<String, String>>> =
                        OnceLock::new();
                    let cache = ART_VIDEO_CACHE.get_or_init(|| StdRwLock::new(HashMap::new()));
                    let cache_key = if !talb.is_empty() {
                        talb.clone()
                    } else {
                        tid.clone()
                    };
                    let cached = cache.read().ok().and_then(|m| m.get(&cache_key).cloned());
                    let video_url = match cached {
                        Some(v) => v,
                        None => {
                            let client = Arc::clone(shared_client());
                            let (sf, lang) = current_locale();
                            let v = endpoints::fetch_track_editorial_video(
                                &client, &sf, &lang, &tid, &talb, &tkind,
                            )
                            .await;
                            if let Ok(mut m) = cache.write() {
                                if m.len() >= 256
                                    && let Some(evict_key) = m.keys().next().cloned() {
                                        m.remove(&evict_key);
                                    }
                                m.insert(cache_key, v.clone());
                            }
                            v
                        }
                    };
                    if !video_url.is_empty() {
                        let expected = QString::from(&tid);
                        let vq = QString::from(&video_url);
                        let _ = qt_thread_artvid.queue(move |mut q| {
                            if q.track_id() == &expected {
                                q.as_mut().set_track_artwork_video_url(vq);
                            }
                        });
                    }
                });
            }
        }
    });
}

fn parse_track_from_payload(val: &serde_json::Value) -> Option<TrackItem> {
    if let Ok(t) = serde_json::from_value::<TrackItem>(val.clone())
        && (!t.id.is_empty() || !t.preview_url.is_empty())
    {
        return Some(t);
    }
    None
}

async fn resolve_tracks_from_payload_json(
    payload_str: &str,
    sf: &str,
    lang: &str,
) -> Result<(Vec<TrackItem>, Option<String>, Option<String>), String> {
    let val: serde_json::Value =
        serde_json::from_str(payload_str).map_err(|e| format!("invalid payload: {e}"))?;
    if val.is_array() {
        let tracks: Vec<TrackItem> =
            serde_json::from_value(val).map_err(|e| format!("invalid tracks payload: {e}"))?;
        return Ok((tracks, None, None));
    }
    let kind = val
        .get("kind")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();
    let id = val
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();
    let payload_title = val
        .get("title")
        .or_else(|| val.get("name"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    let has_full_track_fields = val.get("preview_url").and_then(|v| v.as_str()).is_some()
        || val.get("track_number").is_some();
    if has_full_track_fields
        && let Some(t) = parse_track_from_payload(&val)
        && (!t.preview_url.is_empty() || !t.id.is_empty())
    {
        return Ok((vec![t], None, None));
    }

    if !id.is_empty() && kind == "downloaded-albums" {
        let mut album_tracks: Vec<TrackItem> = shared_controller()
            .list_downloaded_tracks()
            .into_iter()
            .filter(|t| offline_album_key(t) == id)
            .collect();
        album_tracks.sort_by(|a, b| {
            a.disc_number
                .cmp(&b.disc_number)
                .then_with(|| a.track_number.cmp(&b.track_number))
                .then_with(|| a.title.cmp(&b.title))
        });
        return Ok((album_tracks, Some(id), payload_title));
    }

    if !id.is_empty() && !kind.is_empty() {
        let tracks = endpoints::fetch_container_tracks(shared_client(), sf, lang, &kind, &id)
            .await
            .map_err(|e| e.to_string())?;
        let context_title = (!matches!(
            kind.as_str(),
            "songs" | "library-songs" | "music-videos" | "library-music-videos" | "uploaded-videos"
        ))
        .then_some(payload_title)
        .flatten();
        return Ok((tracks, Some(id), context_title));
    }
    Err("missing playable id or track payload".into())
}

fn spawn_batch_track_downloads(
    qt_thread: cxx_qt::CxxQtThread<qobject::PlayerBridge>,
    ctrl: Arc<MusicKitController>,
    tracks: Vec<TrackItem>,
) {
    shared_runtime().spawn(async move {
        let pending: Vec<TrackItem> = tracks
            .into_iter()
            .filter(|t| {
                !t.is_unavailable
                    && !matches!(
                        t.kind.as_str(),
                        "music-videos" | "library-music-videos" | "uploaded-videos" | "stations"
                    )
                    && !ctrl
                        .offline_storage()
                        .is_track_downloaded(&t.id, &t.catalog_id)
            })
            .collect();

        if pending.is_empty() {
            let stats = serde_json::to_string(&ctrl.offline_storage_stats())
                .unwrap_or_else(|_| "{}".into());
            let _ = qt_thread.queue(move |mut q| {
                q.as_mut().set_offline_stats_json(QString::from(&stats));
                q.as_mut()
                    .set_offline_status_message(QString::from("Album is already downloaded"));
            });
            return;
        }

        struct PollDoneGuard(Arc<std::sync::atomic::AtomicBool>);
        impl Drop for PollDoneGuard {
            fn drop(&mut self) {
                self.0.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        let poll_done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let _poll_guard = PollDoneGuard(Arc::clone(&poll_done));
        let poll_done_bg = Arc::clone(&poll_done);
        let ctrl_poll = Arc::clone(&ctrl);
        let qt_poll = qt_thread.clone();
        tokio::spawn(async move {
            let mut prev = String::new();
            while !poll_done_bg.load(std::sync::atomic::Ordering::Relaxed) {
                let json = serde_json::to_string(&ctrl_poll.offline_storage_stats())
                    .unwrap_or_else(|_| "{}".into());
                if json != prev {
                    prev = json.clone();
                    let _ = qt_poll.queue(move |mut q| {
                        q.as_mut().set_offline_stats_json(QString::from(&json));
                    });
                }
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        });

        let sem = Arc::new(tokio::sync::Semaphore::new(2));
        let mut handles = Vec::with_capacity(pending.len());
        for track in pending {
            let sem_c = Arc::clone(&sem);
            let ctrl_c = Arc::clone(&ctrl);
            handles.push(tokio::spawn(async move {
                let _permit = sem_c.acquire_owned().await;
                ctrl_c.download_track_for_offline(track).await.is_ok()
            }));
        }

        let mut ok_count = 0usize;
        let mut fail_count = 0usize;
        for h in handles {
            match h.await {
                Ok(true) => ok_count += 1,
                _ => fail_count += 1,
            }
        }
        poll_done.store(true, std::sync::atomic::Ordering::Relaxed);

        let stats_done =
            serde_json::to_string(&ctrl.offline_storage_stats()).unwrap_or_else(|_| "{}".into());
        let msg = if fail_count == 0 {
            format!("Downloaded {ok_count} song(s)")
        } else if ok_count == 0 {
            format!("Album download failed ({fail_count} song(s))")
        } else {
            format!("Downloaded {ok_count} song(s), {fail_count} failed")
        };
        let _ = qt_thread.queue(move |mut q| {
            q.as_mut()
                .set_offline_stats_json(QString::from(&stats_done));
            q.as_mut().set_offline_status_message(QString::from(&msg));
            let rev = *q.offline_revision() + 1;
            q.as_mut().set_offline_revision(rev);
        });
    });
}

fn parse_queue_indices(raw: &str) -> Vec<usize> {
    raw.split(',')
        .filter_map(|part| part.trim().parse::<usize>().ok())
        .collect()
}

impl qobject::PlayerBridge {
    pub fn init_player(mut self: Pin<&mut Self>) {
        static PLAYER_INIT: std::sync::atomic::AtomicBool =
            std::sync::atomic::AtomicBool::new(false);
        if PLAYER_INIT
            .compare_exchange(
                false,
                true,
                std::sync::atomic::Ordering::AcqRel,
                std::sync::atomic::Ordering::Acquire,
            )
            .is_err()
        {
            return;
        }
        let ctrl = Arc::clone(shared_controller());
        if let Some(dir) = amuseic_playback::widevine_cdm::default_wvd_config_path()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            && let Ok(saved) = std::fs::read_to_string(dir.join("audio_quality.txt"))
        {
            let parsed = amuseic_playback::AudioQuality::from_str_key(&saved);
            self.as_mut()
                .set_audio_quality(QString::from(parsed.as_str_key()));
            let ctrl_q = Arc::clone(&ctrl);
            shared_runtime().spawn(async move {
                ctrl_q.set_audio_quality(parsed).await;
            });
        }
        let sing_eng = shared_hls_backend().sing_engine();
        self.as_mut().set_sing_available(sing_eng.is_available());
        self.as_mut().set_sing_enabled(sing_eng.is_enabled());
        self.as_mut()
            .set_vocal_level(f64::from(sing_eng.vocal_level()));
        if let Some(info) = shared_hls_backend().cdm().device_info() {
            self.as_mut().set_drm_cdm_loaded(true);
            self.as_mut()
                .set_drm_device_info(QString::from(&format_wvd_info(&info)));
        }
        self.as_mut().refresh_apple_store_status();
        if let Some(settings_path) = settings_file_path()
            && settings_path.exists()
        {
            let settings = crate::settings::AppSettings::load_from_path(&settings_path);
            ctrl.set_song_cache_config(
                settings.song_cache_enabled,
                settings.song_cache_max_mb.saturating_mul(1024 * 1024),
            );
        }
        let purged = ctrl.enforce_offline_lease();
        let initial_stats_json =
            serde_json::to_string(&ctrl.offline_storage_stats()).unwrap_or_else(|_| "{}".into());
        self.as_mut()
            .set_offline_stats_json(QString::from(&initial_stats_json));
        if purged > 0 {
            self.as_mut()
                .set_offline_status_message(QString::from(&format!(
                    "{purged} offline download(s) expired after 30 days offline."
                )));
        }
        let qt_thread_cast = self.qt_thread();
        let ctrl_cast = Arc::clone(&ctrl);
        shared_runtime().spawn(async move {
            let mut rx = shared_cast_manager().subscribe_remote_events();
            loop {
                match rx.recv().await {
                    Ok(ev) => {
                        let cast = Arc::clone(shared_cast_manager());
                        if !cast.is_active() {
                            continue;
                        }
                        match ev {
                            amuseic_playback::CastRemoteEvent::Paused => {
                                cast.sync_remote_state(Some(false), None).await;
                                if ctrl_cast.snapshot().await.is_playing {
                                    let _ = ctrl_cast.pause().await;
                                }
                            }
                            amuseic_playback::CastRemoteEvent::Playing => {
                                cast.sync_remote_state(Some(true), None).await;
                                if !ctrl_cast.snapshot().await.is_playing {
                                    let _ = ctrl_cast.play().await;
                                }
                            }
                            amuseic_playback::CastRemoteEvent::Seeked(pos_ms) => {
                                let _ = ctrl_cast.seek_ms(pos_ms).await;
                            }
                            amuseic_playback::CastRemoteEvent::VolumeChanged { level, muted } => {
                                cast.sync_remote_state(None, Some((level, muted))).await;
                                let snap = ctrl_cast.snapshot().await;
                                if (snap.volume as f32 - level).abs() > 0.02 {
                                    let _ = ctrl_cast.set_volume(level).await;
                                }
                                if snap.is_muted != muted {
                                    let _ = ctrl_cast.toggle_mute().await;
                                }
                            }
                            amuseic_playback::CastRemoteEvent::Disconnected => {
                                let st = cast.disconnect().await;
                                apply_cast_status_to_qt(&qt_thread_cast, st);
                            }
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
        let qt_thread_cast_pos = self.qt_thread();
        let ctrl_cast_pos = Arc::clone(&ctrl);
        shared_runtime().spawn(async move {
            let mut last_pushed_ms: Option<u64> = None;
            loop {
                let cast = shared_cast_manager();
                if !cast.is_active() {
                    last_pushed_ms = None;
                    tokio::time::sleep(std::time::Duration::from_millis(2000)).await;
                    continue;
                }
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                let Some(remote_ms) = cast.remote_position_ms() else {
                    last_pushed_ms = None;
                    continue;
                };
                let snap = ctrl_cast_pos.snapshot().await;
                if !snap.has_track || (!snap.is_playing && last_pushed_ms == Some(remote_ms)) {
                    continue;
                }
                last_pushed_ms = Some(remote_ms);
                let dur = if snap.duration_ms > 0 {
                    snap.duration_ms
                } else {
                    cast.remote_duration_ms()
                };
                let clamped = if dur > 0 {
                    remote_ms.min(dur)
                } else {
                    remote_ms
                };
                let prog = if dur > 0 {
                    (clamped as f64 / dur as f64).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if snap.is_video {
                    ctrl_cast_pos.sync_video_progress(clamped, dur).await;
                }
                let _ = qt_thread_cast_pos.queue(move |mut qobj| {
                    qobj.as_mut().set_position_ms(clamped as i64);
                    if dur > 0 {
                        qobj.as_mut().set_duration_ms(dur as i64);
                    }
                    qobj.as_mut().set_progress(prog);
                });
            }
        });
        let qt_thread = self.qt_thread();
        let qt_thread_pos = self.qt_thread();
        let ctrl_pos = Arc::clone(&ctrl);
        let persist_notify = Arc::new(tokio::sync::Notify::new());
        let persist_notify_pos = Arc::clone(&persist_notify);
        let persist_notify_snap = Arc::clone(&persist_notify);
        let ctrl_persist = Arc::clone(&ctrl);
        shared_runtime().spawn(async move {
            loop {
                persist_notify.notified().await;
                let state = ctrl_persist.export_persisted_state().await;
                let _ = tokio::task::spawn_blocking(move || {
                    save_persisted_playback_state(&state);
                })
                .await;
            }
        });
        shared_runtime().spawn(async move {
            let mut pos_rx = ctrl_pos.subscribe_position_ticks();
            let mut last_persisted = std::time::Instant::now();
            loop {
                match pos_rx.recv().await {
                    Ok(tick) => {
                        let synced_pos = shared_cast_manager().sync_position_ms(tick.position_ms);
                        let synced_prog = if tick.duration_ms > 0 {
                            (synced_pos as f64 / tick.duration_ms as f64).clamp(0.0, 1.0)
                        } else {
                            tick.progress
                        };
                        let _ = qt_thread_pos.queue(move |mut qobj| {
                            qobj.as_mut().set_position_ms(synced_pos as i64);
                            if tick.duration_ms > 0 {
                                qobj.as_mut().set_duration_ms(tick.duration_ms as i64);
                            }
                            qobj.as_mut().set_progress(synced_prog);
                        });
                        let qt_thread_scrobble = qt_thread_pos.clone();
                        shared_runtime().spawn(async move {
                            let (l_st, lb_st) = crate::integrations::shared_integrations()
                                .on_position_tick(
                                    &tick.track_id,
                                    tick.position_ms,
                                    tick.duration_ms,
                                )
                                .await;
                            if l_st.is_some() || lb_st.is_some() {
                                let _ = qt_thread_scrobble.queue(move |mut qobj| {
                                    if let Some(status) = l_st {
                                        let q = QString::from(&status);
                                        if qobj.lastfm_status() != &q {
                                            qobj.as_mut().set_lastfm_status(q);
                                        }
                                    }
                                    if let Some(status) = lb_st {
                                        let q = QString::from(&status);
                                        if qobj.listenbrainz_status() != &q {
                                            qobj.as_mut().set_listenbrainz_status(q);
                                        }
                                    }
                                });
                            }
                        });
                        if last_persisted.elapsed() >= std::time::Duration::from_secs(5) {
                            last_persisted = std::time::Instant::now();
                            persist_notify_pos.notify_one();
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
        shared_runtime().spawn(async move {
            let (sf, lang) = current_locale();
            ctrl.set_locale(&sf, &lang).await;
            if let Some(saved) = load_persisted_playback_state() {
                ctrl.restore_persisted_state(saved).await;
            }
            push_snapshot_to_qt(&qt_thread, ctrl.snapshot().await);

            let mut rx = ctrl.subscribe_snapshots();
            loop {
                match rx.recv().await {
                    Ok(snap) => {
                        push_snapshot_to_qt(&qt_thread, snap);
                        persist_notify_snap.notify_one();
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
    }

    pub fn save_playback_state(&self) {
        let ctrl = Arc::clone(shared_controller());
        if let Ok(state) = shared_runtime().block_on(async move {
            tokio::time::timeout(
                std::time::Duration::from_millis(800),
                ctrl.export_persisted_state(),
            )
            .await
        }) {
            save_persisted_playback_state(&state);
        }
    }

    pub fn play_tracks_json(
        mut self: Pin<&mut Self>,
        tracks_json: &QString,
        start_index: i32,
        shuffled: bool,
        container_id: &QString,
        context_title: &QString,
    ) {
        self.as_mut().set_playback_error(QString::default());
        let raw = tracks_json.to_string();
        let cid_str = container_id.to_string();
        let ctx_str = context_title.to_string();
        let qt_thread = self.qt_thread();
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            wait_for_session_boot().await;
            let tracks: Vec<TrackItem> = match serde_json::from_str(&raw) {
                Ok(t) => t,
                Err(err) => {
                    let msg = format!("Invalid tracks list: {err}");
                    let _ = qt_thread
                        .queue(move |mut q| q.as_mut().set_playback_error(QString::from(&msg)));
                    return;
                }
            };
            let (sf, lang) = current_locale();
            ctrl.set_locale(&sf, &lang).await;
            let cid = (!cid_str.trim().is_empty()).then_some(cid_str);
            let ctx_title = (!ctx_str.trim().is_empty()).then_some(ctx_str);
            if let Err(err) = ctrl
                .play_tracks_with_context(
                    tracks,
                    start_index.max(0) as usize,
                    shuffled,
                    cid,
                    ctx_title,
                )
                .await
            {
                let msg = err.to_string();
                let _ = qt_thread
                    .queue(move |mut q| q.as_mut().set_playback_error(QString::from(&msg)));
            }
        });
    }

    pub fn play_payload_json(mut self: Pin<&mut Self>, payload_json: &QString, shuffled: bool) {
        self.as_mut().set_playback_error(QString::default());
        let raw = payload_json.to_string();
        let qt_thread = self.qt_thread();
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            wait_for_session_boot().await;
            let (sf, lang) = current_locale();
            ctrl.set_locale(&sf, &lang).await;
            let switch_seq = ctrl.begin_switch().await;
            match resolve_tracks_from_payload_json(&raw, &sf, &lang).await {
                Ok((tracks, cid, ctx_title)) => {
                    if let Err(err) = ctrl
                        .play_tracks_with_context(tracks, 0, shuffled, cid, ctx_title)
                        .await
                    {
                        ctrl.abort_switch(switch_seq).await;
                        let msg = err.to_string();
                        let _ = qt_thread
                            .queue(move |mut q| q.as_mut().set_playback_error(QString::from(&msg)));
                    }
                }
                Err(err) => {
                    ctrl.abort_switch(switch_seq).await;
                    let _ = qt_thread
                        .queue(move |mut q| q.as_mut().set_playback_error(QString::from(&err)));
                }
            }
        });
    }

    pub fn play_library_songs_shuffled(mut self: Pin<&mut Self>, context_title: &QString) {
        self.as_mut().set_playback_error(QString::default());
        let raw_title = context_title.to_string();
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            wait_for_session_boot().await;
            let (sf, lang) = current_locale();
            ctrl.set_locale(&sf, &lang).await;
            let cached = shared_library_store()
                .songs_all()
                .filter(|tracks| !tracks.iter().any(|t| t.id.starts_with("daap.")));
            let mut tracks = match cached {
                Some(tracks) => (*tracks).clone(),
                None => match endpoints::fetch_library_song_tracks(&client, &lang, None).await {
                    Ok(tracks) => {
                        shared_library_store().save_songs_shared(Arc::clone(&tracks));
                        (*tracks).clone()
                    }
                    Err(err) => {
                        let msg = err.to_string();
                        let _ = qt_thread.queue(move |mut q| {
                            q.as_mut().set_playback_error(QString::from(&msg));
                        });
                        return;
                    }
                },
            };
            if !ctrl.allow_explicit_content() && tracks.iter().any(|t| !t.is_explicit) {
                tracks.retain(|t| !t.is_explicit);
            }
            let start_index = if tracks.len() <= 1 {
                0
            } else {
                let mut z = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos() as u64
                    ^ 0x9e37_79b9_7f4a_7c15;
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                z ^= z >> 31;
                (z as usize) % tracks.len()
            };
            let title = (!raw_title.trim().is_empty()).then_some(raw_title);
            if let Err(err) = ctrl
                .play_tracks_with_context(tracks, start_index, true, None, title)
                .await
            {
                let msg = err.to_string();
                let _ = qt_thread
                    .queue(move |mut q| q.as_mut().set_playback_error(QString::from(&msg)));
            }
        });
    }

    pub fn play_next_json(self: Pin<&mut Self>, payload_json: &QString) {
        let raw = payload_json.to_string();
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            let (sf, lang) = current_locale();
            ctrl.set_locale(&sf, &lang).await;
            if let Ok((tracks, _, _)) = resolve_tracks_from_payload_json(&raw, &sf, &lang).await {
                ctrl.play_next_tracks(tracks, false).await;
            }
        });
    }

    pub fn play_later_json(self: Pin<&mut Self>, payload_json: &QString) {
        let raw = payload_json.to_string();
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            let (sf, lang) = current_locale();
            ctrl.set_locale(&sf, &lang).await;
            if let Ok((tracks, _, _)) = resolve_tracks_from_payload_json(&raw, &sf, &lang).await {
                ctrl.play_later_tracks(tracks).await;
            }
        });
    }

    pub fn insert_queue_tracks_json(self: Pin<&mut Self>, payload_json: &QString, slot: i32) {
        let raw = payload_json.to_string();
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            let (sf, lang) = current_locale();
            ctrl.set_locale(&sf, &lang).await;
            match resolve_tracks_from_payload_json(&raw, &sf, &lang).await {
                Ok((tracks, _, _)) => ctrl.insert_tracks_at(tracks, slot.max(0) as usize).await,
                Err(err) => log_error("playback", &err),
            }
        });
    }

    pub fn create_station(mut self: Pin<&mut Self>, seed_id: &QString, seed_kind: &QString) {
        self.as_mut().set_playback_error(QString::default());
        let sid = seed_id.to_string();
        let skind = seed_kind.to_string();
        if sid.is_empty() {
            return;
        }
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            wait_for_session_boot().await;
            let (sf, lang) = current_locale();
            ctrl.set_locale(&sf, &lang).await;
            let switch_seq = ctrl.begin_switch().await;
            let seeds = vec![(sid.clone(), skind.clone(), None)];
            match endpoints::create_continuous_station(&client, &lang, &seeds).await {
                Ok((station_id, mut tracks)) => {
                    if tracks.is_empty()
                        && let Some(ref st_id) = station_id
                        && let Ok(next_tracks) =
                            endpoints::fetch_station_next_tracks(&client, &lang, st_id).await
                    {
                        tracks = next_tracks;
                    }
                    if tracks.is_empty() {
                        ctrl.abort_switch(switch_seq).await;
                        let msg = format!("Create station returned no tracks for {skind}/{sid}");
                        log_error("playback", &msg);
                        let _ = qt_thread.queue(move |mut q| {
                            q.as_mut().set_playback_error(QString::from(&msg));
                        });
                    } else if let Err(err) = ctrl.play_tracks(tracks, 0, false, station_id).await {
                        let msg = err.to_string();
                        log_error("playback", &msg);
                        let _ = qt_thread.queue(move |mut q| {
                            q.as_mut().set_playback_error(QString::from(&msg));
                        });
                    }
                }
                Err(e) => {
                    ctrl.abort_switch(switch_seq).await;
                    let msg = format!("Create station failed: {e}");
                    log_error("playback", &msg);
                    let _ = qt_thread.queue(move |mut q| {
                        q.as_mut().set_playback_error(QString::from(&msg));
                    });
                }
            }
        });
    }

    pub fn toggle_play(self: Pin<&mut Self>) {
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            let _ = ctrl.toggle_play().await;
        });
    }

    pub fn pause_playback(self: Pin<&mut Self>) {
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            let _ = ctrl.pause().await;
        });
    }

    pub fn next_track(self: Pin<&mut Self>) {
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            let _ = ctrl.next().await;
        });
    }

    pub fn previous_track(self: Pin<&mut Self>) {
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            let _ = ctrl.previous().await;
        });
    }

    pub fn seek_ms(self: Pin<&mut Self>, pos_ms: i64) {
        let ctrl = Arc::clone(shared_controller());
        let cast = Arc::clone(shared_cast_manager());
        let target = pos_ms.max(0) as u64;
        shared_runtime().spawn(async move {
            let _ = ctrl.seek_ms(target).await;
            cast.seek(target).await;
        });
    }

    pub fn seek_fraction(self: Pin<&mut Self>, fraction: f64) {
        let ctrl = Arc::clone(shared_controller());
        let cast = Arc::clone(shared_cast_manager());
        shared_runtime().spawn(async move {
            let local_dur = ctrl.snapshot().await.duration_ms;
            let dur = if local_dur > 0 {
                local_dur
            } else {
                cast.remote_duration_ms()
            };
            if dur > 0 {
                let target = ((dur as f64) * fraction.clamp(0.0, 1.0)).round() as u64;
                let _ = ctrl.seek_ms(target).await;
                cast.seek(target).await;
            }
        });
    }

    pub fn set_volume_level(self: Pin<&mut Self>, volume: f64) {
        let ctrl = Arc::clone(shared_controller());
        let cast = Arc::clone(shared_cast_manager());
        shared_runtime().spawn(async move {
            let _ = ctrl.set_volume(volume as f32).await;
            cast.set_volume(volume as f32).await;
        });
    }

    pub fn toggle_mute(self: Pin<&mut Self>) {
        let ctrl = Arc::clone(shared_controller());
        let cast = Arc::clone(shared_cast_manager());
        shared_runtime().spawn(async move {
            let _ = ctrl.toggle_mute().await;
            let snap = ctrl.snapshot().await;
            cast.set_muted(snap.is_muted).await;
        });
    }

    pub fn toggle_shuffle(self: Pin<&mut Self>) {
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            ctrl.toggle_shuffle().await;
        });
    }

    pub fn cycle_repeat(self: Pin<&mut Self>) {
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            ctrl.cycle_repeat().await;
        });
    }

    pub fn toggle_autoplay(self: Pin<&mut Self>) {
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            ctrl.toggle_autoplay().await;
        });
    }

    pub fn play_queue_index(self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            let _ = ctrl.play_queue_index(index as usize).await;
        });
    }

    pub fn remove_queue_item(self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            ctrl.remove_queue_item(index as usize).await;
        });
    }

    pub fn remove_queue_items(self: Pin<&mut Self>, indices: &QString) {
        let indices = parse_queue_indices(&indices.to_string());
        if indices.is_empty() {
            return;
        }
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            ctrl.remove_queue_items(&indices).await;
        });
    }

    pub fn move_queue_items(self: Pin<&mut Self>, indices: &QString, slot: i32) {
        let indices = parse_queue_indices(&indices.to_string());
        if indices.is_empty() || slot < 0 {
            return;
        }
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            ctrl.move_queue_items(&indices, slot as usize).await;
        });
    }

    pub fn clear_queue(self: Pin<&mut Self>) {
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            ctrl.clear_upcoming_queue().await;
        });
    }

    pub fn clear_history(self: Pin<&mut Self>) {
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            ctrl.clear_history().await;
        });
    }

    pub fn load_preview_mock(mut self: Pin<&mut Self>) {
        let sample_queue = serde_json::json!([
            {
                "id": "1506824657-1",
                "kind": "songs",
                "title": "Por Primera Vez",
                "artist_name": "Camilo",
                "album_name": "Por Primera Vez",
                "artwork_url": "https://is1-ssl.mzstatic.com/image/thumb/Music125/v4/a5/62/6a/a5626ad3-8eca-1db3-fdac-2922982d1a9e/886448400929.jpg/600x600bb.webp",
                "duration_ms": 182000
            },
            {
                "id": "1833799253-1",
                "kind": "songs",
                "title": "Santri Indonesia",
                "artist_name": "Prominent Band",
                "album_name": "Santri Indonesia - Single",
                "artwork_url": "https://is1-ssl.mzstatic.com/image/thumb/Music221/v4/08/a2/93/08a29363-0b92-f9e6-13d4-4de798183ea5/artwork.jpg/600x600bb.webp",
                "duration_ms": 214000
            },
            {
                "id": "6835545591-1",
                "kind": "songs",
                "title": "Sebeeny",
                "artist_name": "TUL8TE",
                "album_name": "Sebeeny - Single",
                "artwork_url": "https://is1-ssl.mzstatic.com/image/thumb/Music211/v4/27/8e/25/278e255b-a3a7-9a10-8a1f-ae8f5acfa8ef/cover.jpg/600x600bb.webp",
                "duration_ms": 195000
            }
        ]);
        self.as_mut().set_has_track(true);
        self.as_mut().set_is_playing(true);
        self.as_mut().set_is_preview(true);
        self.as_mut().set_audio_badge(QString::from("PREVIEW"));
        self.as_mut().set_track_id(QString::from("1506824657-1"));
        self.as_mut().set_track_kind(QString::from("songs"));
        self.as_mut()
            .set_track_title(QString::from("Por Primera Vez"));
        self.as_mut()
            .set_track_subtitle(QString::from("Camilo · Por Primera Vez"));
        self.as_mut().set_track_artist(QString::from("Camilo"));
        self.as_mut()
            .set_track_album(QString::from("Por Primera Vez"));
        self.as_mut().set_track_artwork_url(QString::from(
            "https://is1-ssl.mzstatic.com/image/thumb/Music125/v4/a5/62/6a/a5626ad3-8eca-1db3-fdac-2922982d1a9e/886448400929.jpg/600x600bb.webp",
        ));
        self.as_mut().set_position_ms(14000);
        self.as_mut().set_duration_ms(30000);
        self.as_mut().set_progress(14000.0 / 30000.0);
        self.as_mut().set_current_index(0);
        self.as_mut()
            .set_queue_json(QString::from(&sample_queue.to_string()));
        self.as_mut().set_history_json(QString::from("[]"));
    }

    pub fn import_wvd_path(mut self: Pin<&mut Self>, path: &QString) {
        let raw = path.to_string();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            self.as_mut()
                .set_playback_error(QString::from("Enter a path to a .wvd device file"));
            return;
        }
        let src = std::path::Path::new(trimmed);
        let bytes = match std::fs::read(src) {
            Ok(b) => b,
            Err(err) => {
                self.as_mut()
                    .set_playback_error(QString::from(&format!("Unable to read .wvd: {err}")));
                return;
            }
        };
        let cdm = shared_hls_backend().cdm();
        match cdm.load_wvd_bytes(&bytes) {
            Ok(info) => {
                if let Some(cfg) = amuseic_playback::widevine_cdm::default_wvd_config_path() {
                    let _ = crate::external_lyrics::atomic_write(&cfg, &bytes);
                }
                self.as_mut().set_playback_error(QString::default());
                self.as_mut().set_drm_cdm_loaded(true);
                self.as_mut()
                    .set_drm_device_info(QString::from(&format_wvd_info(&info)));
            }
            Err(err) => {
                self.as_mut()
                    .set_playback_error(QString::from(&err.to_string()));
            }
        }
    }

    pub fn clear_wvd(mut self: Pin<&mut Self>) {
        shared_hls_backend().cdm().clear();
        if let Some(cfg) = amuseic_playback::widevine_cdm::default_wvd_config_path() {
            let _ = std::fs::remove_file(cfg);
        }
        self.as_mut().set_drm_cdm_loaded(false);
        self.as_mut().set_drm_device_info(QString::default());
    }

    pub fn set_track_favorited(mut self: Pin<&mut Self>, favorited: bool) {
        self.as_mut().set_track_is_favorited(favorited);
    }

    pub fn close_video(self: Pin<&mut Self>) {
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            ctrl.close_video().await;
        });
    }

    pub fn report_video_ended(self: Pin<&mut Self>) {
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            ctrl.report_video_ended().await;
        });
    }

    pub fn sync_video_progress(mut self: Pin<&mut Self>, position_ms: i64, duration_ms: i64) {
        let pos = position_ms.max(0) as u64;
        let dur = duration_ms.max(0) as u64;
        self.as_mut().set_position_ms(pos as i64);
        if dur > 0 {
            self.as_mut().set_duration_ms(dur as i64);
            self.as_mut()
                .set_progress((pos as f64 / dur as f64).clamp(0.0, 1.0));
        }
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            ctrl.sync_video_progress(pos, dur).await;
        });
    }

    pub fn sync_video_playing(self: Pin<&mut Self>, playing: bool) {
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            ctrl.sync_video_playing(playing).await;
        });
    }

    pub fn select_audio_quality(self: Pin<&mut Self>, quality: &QString) {
        let parsed = amuseic_playback::AudioQuality::from_str_key(&quality.to_string());
        if let Some(dir) = amuseic_playback::widevine_cdm::default_wvd_config_path()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        {
            let _ = crate::external_lyrics::atomic_write(
                &dir.join("audio_quality.txt"),
                parsed.as_str_key().as_bytes(),
            );
        }
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            ctrl.set_audio_quality(parsed).await;
        });
    }

    pub fn select_sing_backend(mut self: Pin<&mut Self>, backend: &QString) {
        let key = match backend.to_string().trim().to_ascii_lowercase().as_str() {
            #[cfg(target_os = "macos")]
            "ane" => "ane",
            "onnx_cpu" | "cpu" => "onnx_cpu",
            _ => "onnx_gpu",
        };
        if self.sing_backend().to_string() == key {
            return;
        }
        let mode = amuseic_playback::SingBackendMode::from_str_key(key);
        shared_hls_backend().set_sing_backend_mode(mode);
        self.as_mut().set_sing_backend(QString::from(key));

        let was_available = *self.sing_available();
        if was_available {
            shared_hls_backend().clear_sing_model();
            self.as_mut().set_sing_enabled(false);
            self.as_mut().set_sing_available(false);
            if self.audio_badge().to_string() == "Sing" {
                self.as_mut().set_audio_badge(QString::default());
            }
            self.enable_sing_on_the_fly();
        }
    }

    pub fn select_sing_model(mut self: Pin<&mut Self>, model: &QString) {
        let kind = amuseic_playback::SingModelKind::from_str_key(&model.to_string());
        let key = kind.as_str_key();
        if self.sing_model().to_string() == key {
            return;
        }
        shared_hls_backend().set_sing_model_kind(kind);
        self.as_mut().set_sing_model(QString::from(key));

        let was_available = *self.sing_available();
        if was_available {
            shared_hls_backend().clear_sing_model();
            self.as_mut().set_sing_enabled(false);
            self.as_mut().set_sing_available(false);
            if self.audio_badge().to_string() == "Sing" {
                self.as_mut().set_audio_badge(QString::default());
            }
            self.enable_sing_on_the_fly();
        }
    }

    pub fn enable_sing_on_the_fly(mut self: Pin<&mut Self>) {
        if *self.sing_downloading() {
            return;
        }
        let model_key = self.sing_model().to_string();
        let model_kind = amuseic_playback::SingModelKind::from_str_key(&model_key);
        shared_hls_backend().set_sing_model_kind(model_kind);

        let backend_key = self.sing_backend().to_string();
        let mode = amuseic_playback::SingBackendMode::from_str_key(&backend_key);
        shared_hls_backend().set_sing_backend_mode(mode);

        let ready_label = friendly_sing_ready_label(model_kind);
        let eng = shared_hls_backend().sing_engine();
        if eng.is_available() {
            self.as_mut().set_sing_available(true);
            self.as_mut().set_sing_status(QString::from(ready_label));
            return;
        }

        let cache_dir = sing_cache_dir();
        let (mlmodelc_name, onnx_name) = match model_kind {
            amuseic_playback::SingModelKind::UvrMdxNet => {
                (SING_UVR_COREML_DIRNAME, SING_UVR_ONNX_FILENAME)
            }
            amuseic_playback::SingModelKind::HtDemucs => {
                ("htdemucs_fp16_v2.mlmodelc", "htdemucs_fp16_v2.onnx")
            }
        };
        let mlmodelc_dir = cache_dir.join(mlmodelc_name);
        let onnx_path = cache_dir.join(onnx_name);
        let want_ane = mode == amuseic_playback::SingBackendMode::Ane;

        #[cfg(target_os = "macos")]
        if want_ane && mlmodelc_dir.is_dir() {
            if mlmodelc_dir.join(".e5_warmed").is_file()
                && eng.register_model_path(&mlmodelc_dir).is_ok()
            {
                self.as_mut().set_sing_available(true);
                self.as_mut().set_sing_status(QString::from(ready_label));
                return;
            }
            self.as_mut().set_sing_available(false);
            self.as_mut().set_sing_downloading(true);
            self.as_mut().set_sing_download_progress(0.95);
            self.as_mut()
                .set_sing_status(QString::from("Setting up for first use..."));
            let qt_thread = self.qt_thread();
            shared_runtime().spawn(async move {
                let res = prewarm_mlmodelc_subprocess(&mlmodelc_dir).await;
                let _ = qt_thread.queue(move |mut q| {
                    q.as_mut().set_sing_downloading(false);
                    match res {
                        Ok(()) => {
                            q.as_mut().set_sing_available(true);
                            q.as_mut().set_sing_download_progress(1.0);
                            q.as_mut().set_sing_status(QString::from(ready_label));
                        }
                        Err(err) => {
                            q.as_mut().set_sing_available(false);
                            q.as_mut().set_sing_download_progress(0.0);
                            q.as_mut()
                                .set_sing_status(QString::from(&format!("Setup failed: {err}")));
                        }
                    }
                });
            });
            return;
        }
        if !want_ane && onnx_path.is_file() && eng.register_model_path(&onnx_path).is_ok() {
            self.as_mut().set_sing_available(true);
            self.as_mut().set_sing_status(QString::from(ready_label));
            return;
        }

        self.as_mut().set_sing_downloading(true);
        self.as_mut().set_sing_download_progress(0.0);
        self.as_mut()
            .set_sing_status(QString::from("Downloading model..."));
        let qt_thread = self.qt_thread();

        shared_runtime().spawn(async move {
            let res = download_sing_model(&cache_dir, &qt_thread, model_kind, want_ane).await;
            let _ = qt_thread.queue(move |mut q| {
                q.as_mut().set_sing_downloading(false);
                match res {
                    Ok(_registered_path) => {
                        q.as_mut().set_sing_available(true);
                        q.as_mut().set_sing_download_progress(1.0);
                        q.as_mut().set_sing_status(QString::from(ready_label));
                    }
                    Err(err) => {
                        q.as_mut().set_sing_available(false);
                        q.as_mut().set_sing_download_progress(0.0);
                        q.as_mut()
                            .set_sing_status(QString::from(&format!("Download failed: {err}")));
                    }
                }
            });
        });
    }

    pub fn disable_sing_on_the_fly(mut self: Pin<&mut Self>, delete_cache: bool) {
        shared_hls_backend().clear_sing_model();
        spawn_cast_sing_refresh();
        self.as_mut().set_sing_enabled(false);
        self.as_mut().set_sing_available(false);
        if self.audio_badge().to_string() == "Sing" {
            self.as_mut().set_audio_badge(QString::default());
        }
        if delete_cache {
            let cache_dir = sing_cache_dir();
            let _ = std::fs::remove_dir_all(cache_dir.join("htdemucs_fp16_v2.mlmodelc"));
            let _ = std::fs::remove_file(cache_dir.join("htdemucs_fp16_v2.onnx"));
            let _ = std::fs::remove_dir_all(cache_dir.join(SING_UVR_COREML_DIRNAME));
            let _ = std::fs::remove_file(cache_dir.join(SING_UVR_ONNX_FILENAME));
            self.as_mut()
                .set_sing_status(QString::from("Off (data removed)"));
        } else {
            self.as_mut().set_sing_status(QString::from("Off"));
        }
    }

    pub fn toggle_sing_mode(mut self: Pin<&mut Self>) {
        let eng = Arc::clone(shared_hls_backend().sing_engine());
        if !eng.is_available() {
            return;
        }
        let next = !eng.is_enabled();
        if !next {
            self.as_mut().set_sing_enabled(false);
            self.as_mut().set_sing_status(QString::from("Ready"));
            if self.audio_badge().to_string() == "Sing" {
                self.as_mut().set_audio_badge(QString::default());
            }
            shared_runtime().spawn(async move {
                let _ = tokio::task::spawn_blocking(move || {
                    shared_hls_backend().set_sing_enabled(false);
                })
                .await;
                spawn_cast_sing_refresh();
            });
            return;
        }

        self.as_mut()
            .set_sing_status(QString::from("Turning on..."));
        let qt_thread = self.qt_thread();
        shared_runtime().spawn(async move {
            let eng_bg = Arc::clone(&eng);
            let active = tokio::task::spawn_blocking(move || {
                shared_hls_backend().set_sing_enabled(true);
                if eng_bg.is_enabled() {
                    eng_bg.set_vocal_level(0.10);
                    true
                } else {
                    false
                }
            })
            .await
            .unwrap_or(false);

            if active {
                spawn_cast_sing_refresh();
            }
            let _ = qt_thread.queue(move |mut q| {
                q.as_mut().set_sing_enabled(active);
                if active {
                    q.as_mut().set_vocal_level(0.10);
                    q.as_mut().set_sing_status(QString::from("Active"));
                    if q.audio_badge().is_empty() {
                        q.as_mut().set_audio_badge(QString::from("Sing"));
                    }
                } else {
                    q.as_mut()
                        .set_sing_status(QString::from("Could not start Sing Mode"));
                }
            });
        });
    }

    pub fn adjust_vocal_level(mut self: Pin<&mut Self>, level: f64) {
        let clamped = level.clamp(0.0, 1.0);
        let eng = shared_hls_backend().sing_engine();
        eng.set_vocal_level(clamped as f32);
        self.as_mut().set_vocal_level(clamped);
    }

    pub fn update_integrations_config(self: Pin<&mut Self>, config_json: &QString) {
        let raw = config_json.to_string();
        let cfg: crate::integrations::IntegrationConfig =
            serde_json::from_str(&raw).unwrap_or_default();
        let wrapper_url = cfg.wrapper_url.clone();
        let qt_thread = self.qt_thread();
        shared_runtime().spawn_blocking(move || {
            let wrapper_status = match shared_hls_backend()
                .fairplay_cdm()
                .set_wrapper_url(Some(&wrapper_url))
            {
                Ok(()) if wrapper_url.trim().is_empty() => {
                    if shared_hls_backend().fairplay_cdm().is_loaded() {
                        "Using environment configuration".to_owned()
                    } else {
                        "Not configured".to_owned()
                    }
                }
                Ok(()) => "Configured".to_owned(),
                Err(err) => format!("Configuration error: {err}"),
            };
            let (d_st, l_st, lb_st) = crate::integrations::shared_integrations().update_config(cfg);
            let _ = qt_thread.queue(move |mut qobj| {
                qobj.as_mut().set_discord_rpc_status(QString::from(&d_st));
                qobj.as_mut().set_lastfm_status(QString::from(&l_st));
                qobj.as_mut().set_listenbrainz_status(QString::from(&lb_st));
                qobj.as_mut()
                    .set_wrapper_status(QString::from(&wrapper_status));
            });
        });
    }

    pub fn sign_in_apple_store(mut self: Pin<&mut Self>, email: &QString, password: &QString) {
        let email = email.to_string();
        let password = password.to_string();
        if email.trim().is_empty() || password.is_empty() {
            self.as_mut()
                .set_apple_store_status(QString::from("Email and password are required"));
            return;
        }
        self.as_mut().set_apple_store_needs_2fa(false);
        self.as_mut()
            .set_apple_store_status(QString::from("Signing in to Apple Account Store..."));

        let (tx, rx) = std::sync::mpsc::channel::<String>();
        if let Ok(mut slot) = apple_store_2fa_sender().lock() {
            *slot = Some(tx);
        }

        let qt_thread = self.qt_thread();
        let qt_for_2fa = qt_thread.clone();
        shared_runtime().spawn_blocking(move || {
            let store = shared_hls_backend().apple_store();
            let res = store.login(&email, &password, move || {
                let _ = qt_for_2fa.queue(|mut qobj| {
                    qobj.as_mut().set_apple_store_needs_2fa(true);
                    qobj.as_mut()
                        .set_apple_store_status(QString::from("Enter 2FA verification code"));
                });
                rx.recv().ok()
            });
            if let Ok(mut slot) = apple_store_2fa_sender().lock() {
                *slot = None;
            }
            match res {
                Ok((account_id, storefront)) => {
                    store.clear_device_limit_hit();
                    shared_hls_backend()
                        .fairplay_cdm()
                        .set_apple_store(Some(Arc::clone(store)));
                    let label = match storefront {
                        Some(sf) => format!("Signed in (ID {account_id}, {sf})"),
                        None => format!("Signed in (ID {account_id})"),
                    };
                    let dev_info = store.device_summary();
                    let has_dev = store.has_device_provisioning();
                    let _ = qt_thread.queue(move |mut qobj| {
                        qobj.as_mut().set_apple_store_signed_in(true);
                        qobj.as_mut().set_apple_store_needs_2fa(false);
                        qobj.as_mut().set_apple_store_status(QString::from(&label));
                        qobj.as_mut()
                            .set_apple_store_device_info(QString::from(&dev_info));
                        qobj.as_mut().set_apple_store_has_device(has_dev);
                        qobj.as_mut().set_apple_store_device_limit(false);
                    });
                }
                Err(err) => {
                    let msg = format!("Sign-in failed: {err}");
                    let dev_info = store.device_summary();
                    let has_dev = store.has_device_provisioning();
                    let _ = qt_thread.queue(move |mut qobj| {
                        qobj.as_mut().set_apple_store_signed_in(false);
                        qobj.as_mut().set_apple_store_needs_2fa(false);
                        qobj.as_mut().set_apple_store_status(QString::from(&msg));
                        qobj.as_mut()
                            .set_apple_store_device_info(QString::from(&dev_info));
                        qobj.as_mut().set_apple_store_has_device(has_dev);
                    });
                }
            }
        });
    }

    pub fn submit_apple_store_2fa(mut self: Pin<&mut Self>, code: &QString) {
        let trimmed = code.to_string().trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        self.as_mut().set_apple_store_needs_2fa(false);
        self.as_mut()
            .set_apple_store_status(QString::from("Verifying 2FA code..."));
        if let Ok(mut slot) = apple_store_2fa_sender().lock()
            && let Some(tx) = slot.take()
        {
            let _ = tx.send(trimmed);
        }
    }

    pub fn refresh_apple_store_status(mut self: Pin<&mut Self>) {
        let store = shared_hls_backend().apple_store();
        if let Some((account_id, storefront)) = store.account_summary() {
            self.as_mut().set_apple_store_signed_in(true);
            let label = match storefront {
                Some(sf) => format!("Signed in (ID {account_id}, {sf})"),
                None => format!("Signed in (ID {account_id})"),
            };
            self.as_mut().set_apple_store_status(QString::from(&label));
        } else {
            self.as_mut().set_apple_store_signed_in(false);
            if self
                .apple_store_status()
                .to_string()
                .starts_with("Signed in")
            {
                self.as_mut()
                    .set_apple_store_status(QString::from("Not signed in"));
            }
        }
        self.as_mut()
            .set_apple_store_device_info(QString::from(&store.device_summary()));
        self.as_mut()
            .set_apple_store_has_device(store.has_device_provisioning());
        self.as_mut()
            .set_apple_store_device_limit(store.last_device_limit_hit());
    }

    pub fn sign_out_apple_store(mut self: Pin<&mut Self>) {
        let store = shared_hls_backend().apple_store();
        let _ = store.logout();
        shared_hls_backend().fairplay_cdm().set_apple_store(None);
        self.as_mut().set_apple_store_signed_in(false);
        self.as_mut().set_apple_store_needs_2fa(false);
        self.as_mut().set_apple_store_status(QString::from(
            "Signed out · Device profile saved for next sign-in",
        ));
        self.as_mut()
            .set_apple_store_device_info(QString::from(&store.device_summary()));
        self.as_mut()
            .set_apple_store_has_device(store.has_device_provisioning());
    }

    pub fn deauthorize_apple_store_device(mut self: Pin<&mut Self>) {
        self.as_mut().set_apple_store_needs_2fa(false);
        self.as_mut()
            .set_apple_store_status(QString::from("Deauthorizing & resetting device..."));
        let qt_thread = self.qt_thread();
        shared_runtime().spawn_blocking(move || {
            let store = shared_hls_backend().apple_store();
            let res = store.deauthorize_and_reset_device();
            shared_hls_backend().fairplay_cdm().set_apple_store(None);
            let dev_info = store.device_summary();
            let has_dev = store.has_device_provisioning();
            let msg = match res {
                Ok(true) => "Device deauthorized and reset.".to_owned(),
                Ok(false) => "Local device profile reset. To free a device slot, remove it in Manage Devices.".to_owned(),
                Err(err) => format!("Device reset failed: {err}"),
            };
            let _ = qt_thread.queue(move |mut qobj| {
                qobj.as_mut().set_apple_store_signed_in(false);
                qobj.as_mut().set_apple_store_needs_2fa(false);
                qobj.as_mut().set_apple_store_status(QString::from(&msg));
                qobj.as_mut().set_apple_store_device_info(QString::from(&dev_info));
                qobj.as_mut().set_apple_store_has_device(has_dev);
                qobj.as_mut().set_apple_store_device_limit(false);
            });
        });
    }

    pub fn open_apple_manage_devices(&self) {
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("open")
                .arg("itmss://buy.itunes.apple.com/WebObjects/MZFinance.woa/wa/accountSummary")
                .spawn();
        }
        #[cfg(target_os = "windows")]
        {
            let _ = std::process::Command::new("cmd")
                .args([
                    "/C",
                    "start",
                    "",
                    "https://finance-app.itunes.apple.com/account/settings",
                ])
                .spawn();
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = std::process::Command::new("xdg-open")
                .arg("https://finance-app.itunes.apple.com/account/settings")
                .spawn();
        }
    }

    pub fn start_lastfm_auth(mut self: Pin<&mut Self>, api_key: &QString, api_secret: &QString) {
        let key = api_key.to_string();
        let secret = api_secret.to_string();
        self.as_mut()
            .set_lastfm_status(QString::from("Requesting Last.fm token..."));
        self.as_mut().set_lastfm_auth_url(QString::default());
        let qt_thread = self.qt_thread();
        shared_runtime().spawn(async move {
            match crate::integrations::shared_integrations()
                .start_lastfm_auth(&key, &secret)
                .await
            {
                Ok((tok, url)) => {
                    let _ = qt_thread.queue(move |mut qobj| {
                        qobj.as_mut().set_lastfm_pending_token(QString::from(&tok));
                        qobj.as_mut().set_lastfm_auth_url(QString::from(&url));
                        qobj.as_mut().set_lastfm_status(QString::from(
                            "Approve in browser, then click Complete Authorization",
                        ));
                    });
                }
                Err(e) => {
                    let _ = qt_thread.queue(move |mut qobj| {
                        qobj.as_mut()
                            .set_lastfm_status(QString::from(&format!("Auth error: {e}")));
                    });
                }
            }
        });
    }

    pub fn complete_lastfm_auth(
        mut self: Pin<&mut Self>,
        api_key: &QString,
        api_secret: &QString,
        token: &QString,
    ) {
        let key = api_key.to_string();
        let secret = api_secret.to_string();
        let tok = token.to_string();
        self.as_mut()
            .set_lastfm_status(QString::from("Completing Last.fm authorization..."));
        let qt_thread = self.qt_thread();
        shared_runtime().spawn(async move {
            match crate::integrations::shared_integrations()
                .complete_lastfm_auth(&key, &secret, &tok)
                .await
            {
                Ok((user, sk)) => {
                    let _ = qt_thread.queue(move |mut qobj| {
                        qobj.as_mut().set_lastfm_session_key(QString::from(&sk));
                        qobj.as_mut().set_lastfm_username(QString::from(&user));
                        qobj.as_mut().set_lastfm_pending_token(QString::default());
                        qobj.as_mut().set_lastfm_auth_url(QString::default());
                        qobj.as_mut()
                            .set_lastfm_status(QString::from(&format!("Connected as {user}")));
                    });
                }
                Err(e) => {
                    let _ = qt_thread.queue(move |mut qobj| {
                        qobj.as_mut()
                            .set_lastfm_status(QString::from(&format!("Auth error: {e}")));
                    });
                }
            }
        });
    }

    pub fn disconnect_lastfm(mut self: Pin<&mut Self>) {
        self.as_mut().set_lastfm_session_key(QString::default());
        self.as_mut().set_lastfm_username(QString::default());
        self.as_mut().set_lastfm_pending_token(QString::default());
        self.as_mut().set_lastfm_auth_url(QString::default());
        self.as_mut()
            .set_lastfm_status(QString::from("Disconnected"));
    }

    pub fn validate_listenbrainz_token(mut self: Pin<&mut Self>, token: &QString) {
        let tok = token.to_string();
        self.as_mut()
            .set_listenbrainz_status(QString::from("Validating ListenBrainz token..."));
        let qt_thread = self.qt_thread();
        shared_runtime().spawn(async move {
            match crate::integrations::shared_integrations()
                .validate_listenbrainz_token(&tok)
                .await
            {
                Ok(user) => {
                    let _ = qt_thread.queue(move |mut qobj| {
                        qobj.as_mut()
                            .set_listenbrainz_username(QString::from(&user));
                        qobj.as_mut()
                            .set_listenbrainz_status(QString::from(&format!(
                                "Connected as {user}"
                            )));
                    });
                }
                Err(e) => {
                    let _ = qt_thread.queue(move |mut qobj| {
                        qobj.as_mut()
                            .set_listenbrainz_status(QString::from(&format!("Auth error: {e}")));
                    });
                }
            }
        });
    }

    pub fn disconnect_listenbrainz(mut self: Pin<&mut Self>) {
        self.as_mut().set_listenbrainz_username(QString::default());
        self.as_mut()
            .set_listenbrainz_status(QString::from("Disconnected"));
    }

    pub fn set_playback_transitions(
        self: Pin<&mut Self>,
        gapless: bool,
        crossfade_mode: &QString,
        crossfade_seconds: i32,
    ) {
        let mode = amuseic_playback::CrossfadeMode::from_str_key(&crossfade_mode.to_string());
        let secs = crossfade_seconds.clamp(1, 12) as u64;
        let cfg = amuseic_playback::CrossfadeConfig {
            mode,
            manual_duration_ms: secs * 1000,
            gapless,
        };
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            ctrl.set_crossfade_config(cfg).await;
        });
    }

    pub fn set_listening_history(&self, enabled: bool) {
        shared_controller().set_listening_history_enabled(enabled);
    }

    pub fn set_allow_explicit_content(&self, enabled: bool) {
        shared_controller().set_allow_explicit_content(enabled);
    }

    pub fn set_dolby_passthrough(&self, enabled: bool) {
        shared_controller().set_dolby_passthrough(enabled);
    }

    pub fn refresh_offline_stats(mut self: Pin<&mut Self>) {
        let ctrl = shared_controller();
        let _ = ctrl.enforce_offline_lease();
        let json =
            serde_json::to_string(&ctrl.offline_storage_stats()).unwrap_or_else(|_| "{}".into());
        self.as_mut().set_offline_stats_json(QString::from(&json));
    }

    pub fn set_song_cache_settings(mut self: Pin<&mut Self>, enabled: bool, max_mb: i32) {
        let clamped_mb = max_mb.max(64) as u64;
        let ctrl = shared_controller();
        ctrl.set_song_cache_config(enabled, clamped_mb.saturating_mul(1024 * 1024));
        let json =
            serde_json::to_string(&ctrl.offline_storage_stats()).unwrap_or_else(|_| "{}".into());
        self.as_mut().set_offline_stats_json(QString::from(&json));
        let rev = *self.offline_revision() + 1;
        self.as_mut().set_offline_revision(rev);
    }

    pub fn clear_song_cache(mut self: Pin<&mut Self>) {
        let ctrl = shared_controller();
        ctrl.clear_song_cache();
        let json =
            serde_json::to_string(&ctrl.offline_storage_stats()).unwrap_or_else(|_| "{}".into());
        self.as_mut().set_offline_stats_json(QString::from(&json));
        self.as_mut()
            .set_offline_status_message(QString::from("Temporary song cache cleared"));
        let rev = *self.offline_revision() + 1;
        self.as_mut().set_offline_revision(rev);
    }

    pub fn download_track_json(mut self: Pin<&mut Self>, track_json: &QString) {
        let raw = track_json.to_string();
        let val: serde_json::Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => {
                self.as_mut()
                    .set_offline_status_message(QString::from(&format!("Invalid track data: {e}")));
                return;
            }
        };
        let track = match parse_track_from_payload(&val) {
            Some(t) => t,
            None => {
                let id = val
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_owned();
                if id.is_empty() {
                    self.as_mut()
                        .set_offline_status_message(QString::from("Track cannot be downloaded"));
                    return;
                }
                TrackItem {
                    id,
                    catalog_id: val
                        .get("catalog_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_owned(),
                    title: val
                        .get("title")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Unknown Track")
                        .to_owned(),
                    artist_name: val
                        .get("artist_name")
                        .or_else(|| val.get("subtitle"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_owned(),
                    album_name: val
                        .get("album_name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_owned(),
                    artwork_url: val
                        .get("artwork_url")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_owned(),
                    duration_ms: val.get("duration_ms").and_then(|v| v.as_u64()).unwrap_or(0),
                    kind: val
                        .get("kind")
                        .and_then(|v| v.as_str())
                        .unwrap_or("songs")
                        .to_owned(),
                    artist_id: val
                        .get("artist_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_owned(),
                    album_id: val
                        .get("album_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_owned(),
                    ..Default::default()
                }
            }
        };

        let title = track.title.clone();
        self.as_mut()
            .set_offline_status_message(QString::from(&format!("Downloading \"{title}\"...")));
        let qt_thread = self.qt_thread();
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            struct PollDoneGuard(Arc<std::sync::atomic::AtomicBool>);
            impl Drop for PollDoneGuard {
                fn drop(&mut self) {
                    self.0.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
            let poll_done = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let _poll_guard = PollDoneGuard(Arc::clone(&poll_done));
            let poll_done_bg = Arc::clone(&poll_done);
            let ctrl_poll = Arc::clone(&ctrl);
            let qt_poll = qt_thread.clone();
            tokio::spawn(async move {
                let mut prev = String::new();
                while !poll_done_bg.load(std::sync::atomic::Ordering::Relaxed) {
                    let json = serde_json::to_string(&ctrl_poll.offline_storage_stats())
                        .unwrap_or_else(|_| "{}".into());
                    if json != prev {
                        prev = json.clone();
                        let _ = qt_poll.queue(move |mut q| {
                            q.as_mut().set_offline_stats_json(QString::from(&json));
                        });
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                }
            });

            let res = ctrl.download_track_for_offline(track).await;
            poll_done.store(true, std::sync::atomic::Ordering::Relaxed);
            let stats_done = serde_json::to_string(&ctrl.offline_storage_stats())
                .unwrap_or_else(|_| "{}".into());
            let msg = match res {
                Ok(rec) => format!("Downloaded \"{}\"", rec.track.title),
                Err(err) => format!("Download failed: {err}"),
            };
            let _ = qt_thread.queue(move |mut q| {
                q.as_mut()
                    .set_offline_stats_json(QString::from(&stats_done));
                q.as_mut().set_offline_status_message(QString::from(&msg));
                let rev = *q.offline_revision() + 1;
                q.as_mut().set_offline_revision(rev);
            });
        });
    }

    pub fn remove_offline_download(mut self: Pin<&mut Self>, track_id: &QString) {
        let tid = track_id.to_string();
        let ctrl = shared_controller();
        let removed = ctrl.remove_offline_download(&tid);
        let json =
            serde_json::to_string(&ctrl.offline_storage_stats()).unwrap_or_else(|_| "{}".into());
        self.as_mut().set_offline_stats_json(QString::from(&json));
        if removed {
            self.as_mut()
                .set_offline_status_message(QString::from("Removed offline download"));
        }
        let rev = *self.offline_revision() + 1;
        self.as_mut().set_offline_revision(rev);
    }

    pub fn clear_all_offline_downloads(mut self: Pin<&mut Self>) {
        let ctrl = shared_controller();
        ctrl.clear_all_offline_downloads();
        let json =
            serde_json::to_string(&ctrl.offline_storage_stats()).unwrap_or_else(|_| "{}".into());
        self.as_mut().set_offline_stats_json(QString::from(&json));
        self.as_mut()
            .set_offline_status_message(QString::from("All offline downloads removed"));
        let rev = *self.offline_revision() + 1;
        self.as_mut().set_offline_revision(rev);
    }

    pub fn verify_offline_lease(self: Pin<&mut Self>) {
        let qt_thread = self.qt_thread();
        let client = Arc::clone(shared_client());
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            let msg = match client.developer_token(true).await {
                Ok(_) => {
                    ctrl.record_online_checkin();
                    ctrl.resume_pending_offline_redownloads();
                    "Online check-in verified (30-day offline lease renewed)".to_owned()
                }
                Err(_) => {
                    let purged = ctrl.enforce_offline_lease();
                    if purged > 0 {
                        format!(
                            "Offline: {purged} download(s) expired after 30 days without internet"
                        )
                    } else {
                        "Unable to reach internet to renew offline lease".to_owned()
                    }
                }
            };
            let json = serde_json::to_string(&ctrl.offline_storage_stats())
                .unwrap_or_else(|_| "{}".into());
            let _ = qt_thread.queue(move |mut q| {
                q.as_mut().set_offline_stats_json(QString::from(&json));
                q.as_mut().set_offline_status_message(QString::from(&msg));
                let rev = *q.offline_revision() + 1;
                q.as_mut().set_offline_revision(rev);
            });
        });
    }

    pub fn download_tracks_json(mut self: Pin<&mut Self>, tracks_json: &QString) {
        let raw = tracks_json.to_string();
        let tracks: Vec<TrackItem> = match serde_json::from_str(&raw) {
            Ok(list) => list,
            Err(e) => {
                self.as_mut()
                    .set_offline_status_message(QString::from(&format!(
                        "Invalid album track list: {e}"
                    )));
                return;
            }
        };
        if tracks.is_empty() {
            return;
        }
        let qt_thread = self.qt_thread();
        let ctrl = Arc::clone(shared_controller());
        self.as_mut()
            .set_offline_status_message(QString::from(&format!(
                "Downloading {} song(s)...",
                tracks.len()
            )));
        spawn_batch_track_downloads(qt_thread, ctrl, tracks);
    }

    pub fn download_container_json(mut self: Pin<&mut Self>, payload_json: &QString) {
        let raw = payload_json.to_string();
        let qt_thread = self.qt_thread();
        let ctrl = Arc::clone(shared_controller());
        let (sf, lang) = current_locale();
        self.as_mut()
            .set_offline_status_message(QString::from("Preparing album download..."));
        shared_runtime().spawn(async move {
            match resolve_tracks_from_payload_json(&raw, &sf, &lang).await {
                Ok((tracks, _, _)) if !tracks.is_empty() => {
                    spawn_batch_track_downloads(qt_thread, ctrl, tracks);
                }
                Ok(_) => {
                    let _ = qt_thread.queue(move |mut q| {
                        q.as_mut().set_offline_status_message(QString::from(
                            "No downloadable songs found",
                        ));
                    });
                }
                Err(err) => {
                    let _ = qt_thread.queue(move |mut q| {
                        q.as_mut()
                            .set_offline_status_message(QString::from(&format!(
                                "Download failed: {err}"
                            )));
                    });
                }
            }
        });
    }

    pub fn remove_album_offline_downloads(mut self: Pin<&mut Self>, album_key: &QString) {
        let key = album_key.to_string();
        let ctrl = shared_controller();
        let to_remove: Vec<String> = ctrl
            .list_downloaded_tracks()
            .into_iter()
            .filter(|t| offline_album_key(t) == key)
            .map(|t| {
                if !t.catalog_id.is_empty() {
                    t.catalog_id
                } else {
                    t.id
                }
            })
            .collect();
        let mut removed = 0usize;
        for tid in to_remove {
            if ctrl.remove_offline_download(&tid) {
                removed += 1;
            }
        }
        let json =
            serde_json::to_string(&ctrl.offline_storage_stats()).unwrap_or_else(|_| "{}".into());
        self.as_mut().set_offline_stats_json(QString::from(&json));
        if removed > 0 {
            self.as_mut()
                .set_offline_status_message(QString::from(&format!(
                    "Removed {removed} downloaded song(s)"
                )));
        }
        let rev = *self.offline_revision() + 1;
        self.as_mut().set_offline_revision(rev);
    }

    pub fn remove_tracks_offline_json(mut self: Pin<&mut Self>, track_ids_json: &QString) {
        let raw = track_ids_json.to_string();
        let ids: Vec<String> = serde_json::from_str(&raw).unwrap_or_default();
        let ctrl = shared_controller();
        let mut removed = 0usize;
        for tid in ids {
            if !tid.is_empty() && ctrl.remove_offline_download(&tid) {
                removed += 1;
            }
        }
        let json =
            serde_json::to_string(&ctrl.offline_storage_stats()).unwrap_or_else(|_| "{}".into());
        self.as_mut().set_offline_stats_json(QString::from(&json));
        if removed > 0 {
            self.as_mut()
                .set_offline_status_message(QString::from(&format!(
                    "Removed {removed} downloaded song(s)"
                )));
        }
        let rev = *self.offline_revision() + 1;
        self.as_mut().set_offline_revision(rev);
    }

    pub fn set_sound_check(&self, enabled: bool) {
        shared_controller().set_sound_check_enabled(enabled);
    }

    pub fn set_capture_media_keys(&self, enabled: bool) {
        shared_controller().set_capture_media_keys(enabled);
    }

    pub fn set_museic_eq(self: Pin<&mut Self>, config_json: &QString) {
        let raw = config_json.to_string();
        if let Ok(cfg) = serde_json::from_str::<amuseic_playback::MuseicEqConfig>(&raw) {
            shared_controller().set_eq_config(cfg);
        }
    }

    pub fn scan_cast_devices(mut self: Pin<&mut Self>) {
        self.as_mut().set_cast_scanning(true);
        self.as_mut().set_cast_error(QString::default());
        let qt_thread = self.qt_thread();
        let cast = Arc::clone(shared_cast_manager());
        shared_runtime().spawn(async move {
            let devices = cast.discover(2600).await;
            let json = serde_json::to_string(&devices).unwrap_or_else(|_| "[]".into());
            let _ = qt_thread.queue(move |mut qobj| {
                qobj.as_mut().set_cast_devices_json(QString::from(&json));
                qobj.as_mut().set_cast_scanning(false);
            });
        });
    }

    pub fn connect_cast_device(mut self: Pin<&mut Self>, device_id: &QString) {
        let id = device_id.to_string();
        self.as_mut().set_cast_connecting(true);
        self.as_mut().set_cast_error(QString::default());
        let qt_thread = self.qt_thread();
        let cast = Arc::clone(shared_cast_manager());
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            let snap = ctrl.snapshot().await;
            let (meta, direct_source, sing_on) = resolve_cast_inputs(&snap);
            let _ = cast
                .connect_by_id(&id, meta, direct_source, sing_on, snap.position_ms)
                .await;
            let st = cast.status().await;
            apply_cast_status_to_qt(&qt_thread, st);
        });
    }

    pub fn connect_cast_manual(
        mut self: Pin<&mut Self>,
        protocol: &QString,
        host: &QString,
        port: i32,
        name: &QString,
    ) {
        let proto_str = protocol.to_string();
        let host_str = host.to_string();
        let name_str = name.to_string();
        let Some(proto) = amuseic_playback::CastProtocol::from_str_key(&proto_str) else {
            self.as_mut()
                .set_cast_error(QString::from("Unsupported cast protocol"));
            return;
        };
        let port_u16 = u16::try_from(port).unwrap_or(0);
        self.as_mut().set_cast_connecting(true);
        self.as_mut().set_cast_error(QString::default());
        let qt_thread = self.qt_thread();
        let cast = Arc::clone(shared_cast_manager());
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            let snap = ctrl.snapshot().await;
            let (meta, direct_source, sing_on) = resolve_cast_inputs(&snap);
            let opt_name = if name_str.trim().is_empty() {
                None
            } else {
                Some(name_str)
            };
            let _ = cast
                .connect_manual(
                    proto,
                    host_str,
                    port_u16,
                    opt_name,
                    meta,
                    direct_source,
                    sing_on,
                    snap.position_ms,
                )
                .await;
            let devices = cast.devices().await;
            let devices_json = serde_json::to_string(&devices).unwrap_or_else(|_| "[]".into());
            let st = cast.status().await;
            let _ = qt_thread.queue(move |mut qobj| {
                qobj.as_mut()
                    .set_cast_devices_json(QString::from(&devices_json));
            });
            apply_cast_status_to_qt(&qt_thread, st);
        });
    }

    pub fn set_cast_tv_visuals(self: Pin<&mut Self>, enabled: bool) {
        let cast = Arc::clone(shared_cast_manager());
        cast.set_tv_visuals_enabled(enabled);
        if cast.is_active() {
            let qt_thread = self.qt_thread();
            let ctrl = Arc::clone(shared_controller());
            shared_runtime().spawn(async move {
                let snap = ctrl.snapshot().await;
                let (meta, direct_source, sing_on) = resolve_cast_inputs(&snap);
                cast.update_track(meta, direct_source, sing_on, snap.position_ms)
                    .await;
                let st = cast.status().await;
                apply_cast_status_to_qt(&qt_thread, st);
            });
        }
    }

    pub fn set_cast_tv_video_config(
        self: Pin<&mut Self>,
        width: i32,
        height: i32,
        fps: i32,
        bitrate_kbps: i32,
    ) {
        shared_cast_manager().set_tv_video_config(
            width.max(0) as u32,
            height.max(0) as u32,
            fps.max(0) as u32,
            bitrate_kbps.max(0) as u32,
        );
    }

    pub fn disconnect_cast(self: Pin<&mut Self>) {
        let qt_thread = self.qt_thread();
        let cast = Arc::clone(shared_cast_manager());
        let ctrl = Arc::clone(shared_controller());
        shared_runtime().spawn(async move {
            let resume_pos = if cast.is_active() {
                let snap = ctrl.snapshot().await;
                if snap.has_track {
                    Some(cast.sync_position_ms(snap.position_ms))
                } else {
                    None
                }
            } else {
                None
            };
            let st = cast.disconnect().await;
            if let Some(pos_ms) = resume_pos {
                let _ = ctrl.seek_ms(pos_ms).await;
            }
            apply_cast_status_to_qt(&qt_thread, st);
        });
    }
}

pub fn init_sing_model(path: &std::path::Path) {
    if let Err(err) = shared_hls_backend().register_sing_model_path(path) {
        eprintln!("[amuseic-sing] failed to register Sing model: {err}");
    }
}

const SING_ONNX_URL: &str = "https://github.com/ibratabian17/download-mirror/releases/download/htdemucs/htdemucs_fp16_v2.onnx";
#[cfg(target_os = "macos")]
const SING_COREML_ZIP_URL: &str = "https://github.com/ibratabian17/download-mirror/releases/download/htdemucs/htdemucs_fp16_v2.mlmodelc.zip";
const SING_UVR_ONNX_URL: &str =
    "https://github.com/ibratabian17/download-mirror/releases/download/uvr/UVR-MDX-NET-Voc_FT.onnx";
#[cfg(target_os = "macos")]
const SING_UVR_COREML_ZIP_URL: &str = "https://github.com/ibratabian17/download-mirror/releases/download/uvr/UVR-MDX-NET-Voc_FT.mlmodelc.zip";
const SING_UVR_ONNX_FILENAME: &str = "UVR-MDX-NET-Voc_FT.onnx";
const SING_UVR_COREML_DIRNAME: &str = "UVR-MDX-NET-Voc_FT.mlmodelc";

fn friendly_sing_ready_label(kind: amuseic_playback::SingModelKind) -> &'static str {
    match kind {
        amuseic_playback::SingModelKind::UvrMdxNet => "Ready (UVR)",
        amuseic_playback::SingModelKind::HtDemucs => "Ready (HTDemucs)",
    }
}

fn sing_cache_dir() -> std::path::PathBuf {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        home.join("Library").join("Caches").join("amuseic")
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            if !local.is_empty() {
                return std::path::PathBuf::from(local).join("amuseic");
            }
        }
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        home.join(".cache").join("amuseic")
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME") {
            if !xdg.is_empty() {
                return std::path::PathBuf::from(xdg).join("amuseic");
            }
        }
        let home = std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        home.join(".cache").join("amuseic")
    }
}

#[cfg(target_os = "macos")]
async fn prewarm_mlmodelc_subprocess(mlmodelc_dir: &std::path::Path) -> Result<(), String> {
    let dir = mlmodelc_dir.to_path_buf();
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let status = tokio::task::spawn_blocking(move || {
        std::process::Command::new(exe)
            .arg("--compile-sing-model")
            .arg(&dir)
            .status()
    })
    .await
    .map_err(|e| format!("spawn_blocking: {e}"))?
    .map_err(|e| format!("compile subprocess: {e}"))?;

    if !status.success() {
        return Err(format!("compile helper exited with {status}"));
    }
    let _ = std::fs::write(mlmodelc_dir.join(".e5_warmed"), b"1");
    shared_hls_backend()
        .register_sing_model_path(mlmodelc_dir)
        .map_err(|e| e.to_string())?;
    Ok(())
}

async fn download_sing_model(
    cache_dir: &std::path::Path,
    qt_thread: &cxx_qt::CxxQtThread<qobject::PlayerBridge>,
    model_kind: amuseic_playback::SingModelKind,
    want_ane: bool,
) -> Result<std::path::PathBuf, String> {
    std::fs::create_dir_all(cache_dir).map_err(|e| format!("create cache dir: {e}"))?;
    let http = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .read_timeout(std::time::Duration::from_secs(30))
        .user_agent("amuseic-app/0.1")
        .build()
        .map_err(|e| format!("http client: {e}"))?;

    #[cfg(target_os = "macos")]
    if want_ane {
        let (zip_url, mlmodelc_name) = match model_kind {
            amuseic_playback::SingModelKind::UvrMdxNet => {
                (SING_UVR_COREML_ZIP_URL, SING_UVR_COREML_DIRNAME)
            }
            amuseic_playback::SingModelKind::HtDemucs => {
                (SING_COREML_ZIP_URL, "htdemucs_fp16_v2.mlmodelc")
            }
        };
        let zip_part = cache_dir.join(format!("{mlmodelc_name}.zip.part"));
        let zip_dst = cache_dir.join(format!("{mlmodelc_name}.zip"));
        let mlmodelc_dir = cache_dir.join(mlmodelc_name);
        if let Ok(resp) = http.get(zip_url).send().await
            && resp.status().is_success()
        {
            stream_response_to_file(resp, &zip_part, qt_thread).await?;
            std::fs::rename(&zip_part, &zip_dst).map_err(|e| format!("rename zip: {e}"))?;
            let _ = std::fs::remove_dir_all(&mlmodelc_dir);
            let cache_dir_owned = cache_dir.to_path_buf();
            let zip_dst_owned = zip_dst.clone();
            let ok = tokio::task::spawn_blocking(move || {
                std::process::Command::new("/usr/bin/ditto")
                    .arg("-xk")
                    .arg(&zip_dst_owned)
                    .arg(&cache_dir_owned)
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            })
            .await
            .unwrap_or(false);
            let _ = std::fs::remove_file(&zip_dst);
            if ok && mlmodelc_dir.is_dir() {
                let _ = qt_thread.queue(|mut q| {
                    q.as_mut().set_sing_download_progress(0.95);
                    q.as_mut()
                        .set_sing_status(QString::from("Setting up for first use..."));
                });
                prewarm_mlmodelc_subprocess(&mlmodelc_dir).await?;
                return Ok(mlmodelc_dir);
            }
        }
    }

    let (onnx_url, onnx_name) = match model_kind {
        amuseic_playback::SingModelKind::UvrMdxNet => (SING_UVR_ONNX_URL, SING_UVR_ONNX_FILENAME),
        amuseic_playback::SingModelKind::HtDemucs => (SING_ONNX_URL, "htdemucs_fp16_v2.onnx"),
    };
    let onnx_part = cache_dir.join(format!("{onnx_name}.part"));
    let onnx_dst = cache_dir.join(onnx_name);
    let resp = http
        .get(onnx_url)
        .send()
        .await
        .map_err(|e| format!("request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    stream_response_to_file(resp, &onnx_part, qt_thread).await?;
    std::fs::rename(&onnx_part, &onnx_dst).map_err(|e| format!("rename onnx: {e}"))?;
    shared_hls_backend()
        .register_sing_model_path(&onnx_dst)
        .map_err(|e| e.to_string())?;
    Ok(onnx_dst)
}

async fn stream_response_to_file(
    mut resp: reqwest::Response,
    part_path: &std::path::Path,
    qt_thread: &cxx_qt::CxxQtThread<qobject::PlayerBridge>,
) -> Result<(), String> {
    use std::io::Write;
    let total = resp.content_length().unwrap_or(0);
    let mut file = std::fs::File::create(part_path).map_err(|e| format!("create file: {e}"))?;
    let mut downloaded: u64 = 0;
    let mut last_pct: i32 = -1;
    while let Some(chunk) = resp.chunk().await.map_err(|e| format!("read chunk: {e}"))? {
        file.write_all(&chunk)
            .map_err(|e| format!("write file: {e}"))?;
        downloaded += chunk.len() as u64;
        if let Some(ratio) = (downloaded * 100).checked_div(total) {
            let pct = ratio.min(100) as i32;
            if pct != last_pct {
                last_pct = pct;
                let frac = (downloaded as f64) / (total as f64);
                let _ = qt_thread.queue(move |mut q| {
                    q.as_mut().set_sing_download_progress(frac);
                    q.as_mut()
                        .set_sing_status(QString::from(&format!("Downloading {pct}%...")));
                });
            }
        }
    }
    file.flush().map_err(|e| format!("flush file: {e}"))?;
    Ok(())
}
