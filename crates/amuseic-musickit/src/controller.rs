use crate::instance::{
    MusicKitEvent, MusicKitInstance, PlaybackStates, PlayerRepeatMode, PlayerShuffleMode,
};
use crate::media_item::{MediaItem, MediaItemState};
use crate::offline::{
    CachedAudioPayload, OfflineStorageManager, OfflineStorageStats, OfflineTrackRecord,
    canonical_track_id,
};
use crate::queue::{AdvanceOutcome, QueueManager};
use crate::resolver::{MKPlayableAssetResolver, ResolverError, ResolverOptions};
use amuseic_api::activity::{
    PlayActivityClient, PlayActivityEndReasonType, PlayActivityEventType, PlayActivityRecord,
    PlayModePayload,
};
use amuseic_api::client::{AmpClient, ApiError};
use amuseic_api::endpoints;
use amuseic_core::artwork::{ArtworkFormat, format_artwork_url};
use amuseic_core::models::{ArtistCredit, TrackItem};
use amuseic_playback::{
    AudioFormat, AudioQuality, BackendState, CrossfadeConfig, CrossfadeCurve, CrossfadeMode,
    CrossfadePlan, LoadSource, MediaMetadata, OsMediaCommand, OsMediaControls, PlaybackBackend,
    PlaybackEvent, TimedMetadata,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tokio::sync::{Notify, RwLock, Semaphore, broadcast, mpsc};

#[derive(Debug, thiserror::Error)]
pub enum ControllerError {
    #[error(transparent)]
    Api(#[from] ApiError),
    #[error(transparent)]
    Resolver(#[from] ResolverError),
    #[error("{0}")]
    Playback(String),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlaybackSnapshot {
    pub playback_state: i32,
    pub is_playing: bool,
    pub is_loading: bool,
    pub has_track: bool,
    pub is_preview: bool,
    pub audio_badge: String,
    #[serde(default)]
    pub audio_detail: String,
    #[serde(default)]
    pub audio_quality: String,
    pub track_id: String,
    pub track_kind: String,
    pub track_title: String,
    #[serde(default)]
    pub track_is_explicit: bool,
    pub track_subtitle: String,
    pub track_artist: String,
    pub track_album: String,
    pub track_artwork_url: String,
    pub track_artist_id: String,
    #[serde(default)]
    pub track_artists: Vec<ArtistCredit>,
    pub track_album_id: String,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub progress: f64,
    pub is_shuffled: bool,
    pub repeat_mode: i32,
    pub autoplay_enabled: bool,
    pub volume: f64,
    pub is_muted: bool,
    pub current_index: i32,
    #[serde(default)]
    pub queue_context_title: String,
    pub queue: Vec<MediaItem>,
    pub history: Vec<MediaItem>,
    pub status_notice: String,
    pub is_video: bool,
    pub video_url: String,
    pub video_subtitles_json: String,
    pub video_seek_seq: u64,
    pub video_seek_ms: u64,
}

fn default_true() -> bool {
    true
}

fn default_volume() -> f32 {
    0.8
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedPlaybackState {
    #[serde(default)]
    pub items: Vec<MediaItem>,
    #[serde(default)]
    pub unshuffled_items: Vec<MediaItem>,
    #[serde(default)]
    pub history: Vec<MediaItem>,
    #[serde(default)]
    pub current_index: Option<usize>,
    #[serde(default)]
    pub shuffle_mode: PlayerShuffleMode,
    #[serde(default)]
    pub repeat_mode: PlayerRepeatMode,
    #[serde(default = "default_true")]
    pub autoplay_enabled: bool,
    #[serde(default)]
    pub context_container_id: Option<String>,
    #[serde(default)]
    pub context_title: Option<String>,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default)]
    pub muted: bool,
    #[serde(default = "default_volume")]
    pub saved_volume: f32,
    #[serde(default)]
    pub position_ms: u64,
}

#[derive(Debug, Clone, Default)]
pub struct PositionTick {
    pub position_ms: u64,
    pub duration_ms: u64,
    pub progress: f64,
    pub track_id: String,
}

struct ControllerInner {
    state: PlaybackStates,
    queue: QueueManager,
    volume: f32,
    muted: bool,
    saved_volume: f32,
    is_preview: bool,
    audio_format: AudioFormat,
    audio_quality: AudioQuality,
    position_ms: u64,
    duration_ms: u64,
    active_play_started_ms: Option<u64>,
    locale_sf: String,
    locale_lang: String,
    status_notice: String,
    is_video: bool,
    loading_video: bool,
    video_url: String,
    video_subtitles_json: String,
    video_seek_seq: u64,
    video_seek_ms: u64,
    video_server: Option<amuseic_playback::LocalHlsServerHandle>,
    crossfade_config: CrossfadeConfig,
    prefetched_for_seq: Option<u64>,
    prefetched_stream_for_seq: Option<u64>,
    /// Quality the prepared next track was fetched at; None when it must not be temp-cached (preview or unknown).
    prefetched_cache_quality: Option<AudioQuality>,
    timed_metadata: Option<TimedMetadata>,
    pending_resume_position_ms: Option<u64>,
}

pub struct MusicKitController {
    instance: Arc<MusicKitInstance>,
    client: Arc<AmpClient>,
    backend: Arc<dyn PlaybackBackend>,
    resolver: MKPlayableAssetResolver,
    activity: PlayActivityClient,
    media_controls: Arc<OsMediaControls>,
    inner: Arc<RwLock<ControllerInner>>,
    snapshot_tx: broadcast::Sender<PlaybackSnapshot>,
    position_tx: broadcast::Sender<PositionTick>,
    play_seq: AtomicU64,
    prefetch_seq: AtomicU64,
    autoplay_notify: Arc<Notify>,
    autoplay_inflight: AtomicBool,
    listening_history_enabled: AtomicBool,
    allow_explicit_content: AtomicBool,
    sound_check_enabled: AtomicBool,
    last_media_controls_pos_ms: AtomicU64,
    temp_cache_sem: Arc<Semaphore>,
    offline: Arc<OfflineStorageManager>,
    offline_redownload_inflight: AtomicBool,
    audio_analysis_cache: Arc<RwLock<HashMap<String, endpoints::AudioAnalysisPayload>>>,
}

impl MusicKitController {
    pub fn new(
        instance: Arc<MusicKitInstance>,
        client: Arc<AmpClient>,
        backend: Arc<dyn PlaybackBackend>,
        activity: PlayActivityClient,
    ) -> Arc<Self> {
        let (cmd_tx, mut cmd_rx) = mpsc::channel(256);
        let media_controls = Arc::new(OsMediaControls::new(cmd_tx));
        let (snapshot_tx, _) = broadcast::channel(128);
        let (position_tx, _) = broadcast::channel(256);

        let inner = Arc::new(RwLock::new(ControllerInner {
            state: PlaybackStates::None,
            queue: QueueManager {
                autoplay_enabled: instance.config.autoplay_enabled,
                ..Default::default()
            },
            volume: 0.8,
            muted: false,
            saved_volume: 0.8,
            is_preview: false,
            audio_format: AudioFormat::Unknown,
            audio_quality: AudioQuality::Aac,
            position_ms: 0,
            duration_ms: 0,
            active_play_started_ms: None,
            locale_sf: instance.config.storefront.clone(),
            locale_lang: "en-GB".into(),
            status_notice: String::new(),
            is_video: false,
            loading_video: false,
            video_url: String::new(),
            video_subtitles_json: String::new(),
            video_seek_seq: 0,
            video_seek_ms: 0,
            video_server: None,
            crossfade_config: CrossfadeConfig::default(),
            prefetched_for_seq: None,
            prefetched_stream_for_seq: None,
            prefetched_cache_quality: None,
            timed_metadata: None,
            pending_resume_position_ms: None,
        }));

        let ctrl = Arc::new(Self {
            instance,
            client,
            backend,
            resolver: MKPlayableAssetResolver::default(),
            activity,
            media_controls,
            inner,
            snapshot_tx,
            position_tx,
            play_seq: AtomicU64::new(0),
            prefetch_seq: AtomicU64::new(0),
            autoplay_notify: Arc::new(Notify::new()),
            autoplay_inflight: AtomicBool::new(false),
            listening_history_enabled: AtomicBool::new(true),
            allow_explicit_content: AtomicBool::new(true),
            sound_check_enabled: AtomicBool::new(false),
            last_media_controls_pos_ms: AtomicU64::new(0),
            temp_cache_sem: Arc::new(Semaphore::new(2)),
            offline: Arc::new(OfflineStorageManager::new_default()),
            offline_redownload_inflight: AtomicBool::new(false),
            audio_analysis_cache: Arc::new(RwLock::new(HashMap::new())),
        });

        let ctrl_ap = Arc::downgrade(&ctrl);
        let ap_notify = Arc::clone(&ctrl.autoplay_notify);
        tokio::spawn(async move {
            loop {
                ap_notify.notified().await;
                let Some(ctrl_ap) = ctrl_ap.upgrade() else {
                    break;
                };
                ctrl_ap.maybe_populate_autoplay_ahead().await;
            }
        });

        let ctrl_be = Arc::downgrade(&ctrl);
        let mut rx = ctrl.backend.subscribe();
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(ev) => {
                        let Some(ctrl_be) = ctrl_be.upgrade() else {
                            break;
                        };
                        ctrl_be.handle_backend_event(ev).await;
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        });

        let ctrl_os = Arc::downgrade(&ctrl);
        tokio::spawn(async move {
            while let Some(cmd) = cmd_rx.recv().await {
                let Some(ctrl_os) = ctrl_os.upgrade() else {
                    break;
                };
                match cmd {
                    OsMediaCommand::Play => {
                        let _ = ctrl_os.play().await;
                    }
                    OsMediaCommand::Pause => {
                        let _ = ctrl_os.pause().await;
                    }
                    OsMediaCommand::Toggle => {
                        let _ = ctrl_os.toggle_play().await;
                    }
                    OsMediaCommand::Next => {
                        let _ = ctrl_os.next().await;
                    }
                    OsMediaCommand::Previous => {
                        let _ = ctrl_os.previous().await;
                    }
                    OsMediaCommand::Stop => {
                        let _ = ctrl_os.stop().await;
                    }
                    OsMediaCommand::SetPositionMs(ms) => {
                        let _ = ctrl_os.seek_ms(ms).await;
                    }
                    OsMediaCommand::SeekOffsetMs(delta) => {
                        let cur = ctrl_os.snapshot().await.position_ms as i64;
                        let _ = ctrl_os.seek_ms((cur + delta).max(0) as u64).await;
                    }
                }
            }
        });

        ctrl
    }

    pub fn subscribe_snapshots(&self) -> broadcast::Receiver<PlaybackSnapshot> {
        self.snapshot_tx.subscribe()
    }

    pub fn subscribe_position_ticks(&self) -> broadcast::Receiver<PositionTick> {
        self.position_tx.subscribe()
    }

    pub async fn set_locale(&self, storefront: &str, lang: &str) {
        let mut g = self.inner.write().await;
        g.locale_sf = storefront.to_ascii_lowercase();
        g.locale_lang = lang.to_owned();
        self.resolver.clear_cache();
    }

    pub async fn snapshot(&self) -> PlaybackSnapshot {
        let g = self.inner.read().await;
        self.build_snapshot(&g)
    }

    fn build_snapshot(&self, g: &ControllerInner) -> PlaybackSnapshot {
        let cur = g.queue.current_item();
        let dur = if g.duration_ms > 0 {
            g.duration_ms
        } else {
            cur.map(|c| c.duration_ms).unwrap_or(0)
        };
        let progress = if dur > 0 {
            (g.position_ms as f64 / dur as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let is_live_station = cur
            .map(|c| c.is_live || c.kind == "stations")
            .unwrap_or(false);
        let live_tm = if is_live_station {
            g.timed_metadata.as_ref()
        } else {
            None
        };
        let eff_title = live_tm
            .filter(|tm| !tm.title.is_empty())
            .map(|tm| tm.title.clone())
            .unwrap_or_else(|| cur.map(|c| c.title.clone()).unwrap_or_default());
        let eff_artist = live_tm
            .filter(|tm| !tm.artist.is_empty())
            .map(|tm| tm.artist.clone())
            .unwrap_or_else(|| cur.map(|c| c.artist_name.clone()).unwrap_or_default());
        let eff_album = live_tm
            .filter(|tm| !tm.album.is_empty())
            .map(|tm| tm.album.clone())
            .unwrap_or_else(|| cur.map(|c| c.album_name.clone()).unwrap_or_default());
        let eff_artwork = live_tm
            .filter(|tm| !tm.artwork_url.is_empty())
            .map(|tm| {
                format_artwork_url(
                    &tm.artwork_url,
                    500,
                    500,
                    None,
                    None,
                    ArtworkFormat::Jpeg,
                    2.0,
                )
            })
            .unwrap_or_else(|| {
                cur.map(|c| {
                    let cid = c.play_params.catalog_id.as_deref().unwrap_or("");
                    self.offline
                        .offline_artwork_file_url(&c.id, cid)
                        .unwrap_or_else(|| c.artwork_url_for(500, 500, 2.0))
                })
                .unwrap_or_default()
            });
        let subtitle = if !eff_album.is_empty() && !eff_artist.is_empty() {
            format!("{eff_artist} · {eff_album}")
        } else if !eff_artist.is_empty() {
            eff_artist.clone()
        } else {
            eff_album.clone()
        };

        let sr_hz = self.backend.sample_rate_hz();
        let bit_depth = self.backend.bit_depth();
        let format_khz = if sr_hz > 0 {
            if sr_hz.is_multiple_of(1000) {
                format!("{} kHz", sr_hz / 1000)
            } else {
                format!("{:.1} kHz", (sr_hz as f64) / 1000.0)
            }
        } else {
            String::new()
        };
        let lossless_spec = |codec: &str| match (bit_depth > 0, !format_khz.is_empty()) {
            (true, true) => format!("{bit_depth}-bit/{format_khz} {codec}"),
            (true, false) => format!("{bit_depth}-bit {codec}"),
            (false, true) => format!("{format_khz} {codec}"),
            (false, false) => codec.to_owned(),
        };
        let audio_badge = if g.is_preview {
            "PREVIEW".into()
        } else if g.audio_format == AudioFormat::Alac && sr_hz > 48_000 {
            "Hi-Res Lossless".into()
        } else {
            g.audio_format.badge_label().to_owned()
        };
        let audio_detail = if g.is_preview {
            "Preview AAC".into()
        } else {
            match g.audio_format {
                AudioFormat::Alac => lossless_spec("ALAC"),
                AudioFormat::Flac => lossless_spec("FLAC"),
                AudioFormat::Atmos => "Dolby Atmos".into(),
                AudioFormat::Ec3 => {
                    if format_khz.is_empty() {
                        "Dolby Digital Plus".into()
                    } else {
                        format!("{format_khz} E-AC-3")
                    }
                }
                AudioFormat::Ac3 => "Dolby Digital (AC-3)".into(),
                AudioFormat::Aac | AudioFormat::HeAac => "256 kbps AAC".into(),
                AudioFormat::Mp3 => "MP3".into(),
                AudioFormat::Pcm => "PCM".into(),
                AudioFormat::Unknown => String::new(),
            }
        };

        PlaybackSnapshot {
            playback_state: g.state as i32,
            is_playing: g.state == PlaybackStates::Playing,
            is_loading: matches!(g.state, PlaybackStates::Loading | PlaybackStates::Waiting),
            has_track: cur.is_some(),
            is_preview: g.is_preview,
            audio_badge,
            audio_detail,
            audio_quality: g.audio_quality.as_str_key().to_owned(),
            track_id: cur.map(|c| c.id.clone()).unwrap_or_default(),
            track_kind: cur.map(|c| c.kind.clone()).unwrap_or_default(),
            track_title: eff_title,
            track_is_explicit: cur.map(|c| c.is_explicit).unwrap_or(false),
            track_subtitle: subtitle,
            track_artist: eff_artist,
            track_album: eff_album,
            track_artwork_url: eff_artwork,
            track_artist_id: cur.map(|c| c.artist_id.clone()).unwrap_or_default(),
            track_artists: cur.map(|c| c.artists.clone()).unwrap_or_default(),
            track_album_id: cur.map(|c| c.album_id.clone()).unwrap_or_default(),
            position_ms: g.position_ms,
            duration_ms: dur,
            progress,
            is_shuffled: g.queue.shuffle_mode == PlayerShuffleMode::On,
            repeat_mode: match g.queue.repeat_mode {
                PlayerRepeatMode::Off | PlayerRepeatMode::Unknown => 0,
                PlayerRepeatMode::One => 1,
                PlayerRepeatMode::All => 2,
            },
            autoplay_enabled: g.queue.autoplay_enabled,
            volume: f64::from(g.volume),
            is_muted: g.muted,
            current_index: g.queue.current_index.map(|i| i as i32).unwrap_or(-1),
            queue_context_title: g.queue.context_title.clone().unwrap_or_default(),
            queue: g.queue.items.clone(),
            history: g.queue.history.clone(),
            status_notice: g.status_notice.clone(),
            is_video: g.is_video,
            video_url: g.video_url.clone(),
            video_subtitles_json: g.video_subtitles_json.clone(),
            video_seek_seq: g.video_seek_seq,
            video_seek_ms: g.video_seek_ms,
        }
    }

    async fn emit_snapshot(&self) {
        let snap = self.snapshot().await;
        let _ = self.snapshot_tx.send(snap);
    }

    pub async fn set_audio_quality(&self, quality: AudioQuality) {
        {
            let mut g = self.inner.write().await;
            g.audio_quality = quality;
        }
        self.emit_snapshot().await;
    }

    pub async fn audio_quality(&self) -> AudioQuality {
        self.inner.read().await.audio_quality
    }

    async fn handle_backend_event(self: &Arc<Self>, ev: PlaybackEvent) {
        match ev {
            PlaybackEvent::PositionUpdated {
                position_ms,
                duration_ms,
            } => {
                let mut g = self.inner.write().await;
                if g.is_video || g.loading_video {
                    return;
                }
                g.position_ms = position_ms;
                if duration_ms > 0 {
                    g.duration_ms = duration_ms;
                }
                let dur = g.duration_ms;
                let playing = g.state == PlaybackStates::Playing;
                let has = g.queue.current_item().is_some();
                let track_id = g
                    .queue
                    .current_item()
                    .map(|c| c.id.clone())
                    .unwrap_or_default();
                drop(g);
                let progress = if dur > 0 {
                    (position_ms as f64 / dur as f64).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let prev_mc = self.last_media_controls_pos_ms.load(Ordering::Relaxed);
                if position_ms.abs_diff(prev_mc) >= 1000 {
                    self.last_media_controls_pos_ms
                        .store(position_ms, Ordering::Relaxed);
                    self.media_controls
                        .update_playback(playing, has, position_ms);
                }
                self.instance.emit(MusicKitEvent::PlaybackTimeDidChange {
                    position_ms,
                    duration_ms: dur,
                });
                let _ = self.position_tx.send(PositionTick {
                    position_ms,
                    duration_ms: dur,
                    progress,
                    track_id,
                });
                if dur > 0 {
                    let rem = dur.saturating_sub(position_ms);
                    let near_end = rem <= 30_000 || (dur < 60_000 && position_ms >= dur / 2);
                    if near_end {
                        self.maybe_prefetch_next(dur, false).await;
                    } else if position_ms >= 3_000 {
                        self.maybe_prefetch_next(dur, true).await;
                    }
                }
            }
            PlaybackEvent::NextTrackStarted {
                format,
                duration_ms,
                position_ms,
            } => {
                self.send_play_end_async(PlayActivityEndReasonType::NaturalEndOfTrack)
                    .await;
                let _ = self.play_seq.fetch_add(1, Ordering::SeqCst);
                let (cur_idx, cur_item, meta_opt, next_quality) = {
                    let mut g = self.inner.write().await;
                    let _ = g.queue.advance_on_end();
                    g.position_ms = position_ms;
                    g.timed_metadata = None;
                    g.duration_ms = duration_ms;
                    g.audio_format = format;
                    g.state = PlaybackStates::Playing;
                    g.prefetched_for_seq = None;
                    g.prefetched_stream_for_seq = None;
                    if let Some(c) = g.queue.current_item_mut() {
                        c.transition_state(MediaItemState::Playing);
                        if duration_ms > 0 {
                            c.duration_ms = duration_ms;
                        }
                    }
                    let idx = g.queue.current_index;
                    let item = g.queue.current_item().cloned();
                    let is_prev = g.is_preview;
                    let next_quality = g.prefetched_cache_quality.take();
                    let meta = item.as_ref().map(|m| MediaMetadata {
                        title: m.title.clone(),
                        artist: m.artist_name.clone(),
                        album: m.album_name.clone(),
                        artwork_url: m.artwork_url_for(300, 300, 2.0),
                        duration_ms: if duration_ms > 0 {
                            duration_ms
                        } else {
                            m.duration_ms
                        },
                        is_preview: is_prev,
                        audio_format: format,
                    });
                    (idx, item, meta, next_quality)
                };
                if let Some(item) = cur_item.as_ref()
                    && let Some(quality) = next_quality
                    && !item.is_live
                    && self.offline.is_cache_enabled()
                {
                    self.start_temp_cache(item, duration_ms, quality);
                }
                self.instance
                    .emit(MusicKitEvent::QueuePositionDidChange { position: cur_idx });
                self.instance
                    .emit(MusicKitEvent::NowPlayingItemDidChange { item: cur_item });
                if let Some(ref m) = meta_opt {
                    self.media_controls.update_metadata(m);
                }
                self.media_controls.update_playback(true, true, 0);
                self.send_play_start_async().await;
                self.emit_snapshot().await;
                self.autoplay_notify.notify_one();
            }
            PlaybackEvent::FormatDetected(fmt) => {
                let mut g = self.inner.write().await;
                g.audio_format = fmt;
                drop(g);
                self.emit_snapshot().await;
            }
            PlaybackEvent::TimedMetadataChanged(tm) => {
                let meta_opt = {
                    let mut g = self.inner.write().await;
                    let is_live = g
                        .queue
                        .current_item()
                        .map(|c| c.is_live || c.kind == "stations")
                        .unwrap_or(false);
                    if !is_live {
                        return;
                    }
                    g.timed_metadata = Some(tm.clone());
                    let is_prev = g.is_preview;
                    let fmt = g.audio_format;
                    g.queue.current_item().map(|c| MediaMetadata {
                        title: if !tm.title.is_empty() {
                            tm.title.clone()
                        } else {
                            c.title.clone()
                        },
                        artist: if !tm.artist.is_empty() {
                            tm.artist.clone()
                        } else {
                            c.artist_name.clone()
                        },
                        album: if !tm.album.is_empty() {
                            tm.album.clone()
                        } else {
                            c.album_name.clone()
                        },
                        artwork_url: if !tm.artwork_url.is_empty() {
                            format_artwork_url(
                                &tm.artwork_url,
                                300,
                                300,
                                None,
                                None,
                                ArtworkFormat::Jpeg,
                                2.0,
                            )
                        } else {
                            c.artwork_url_for(300, 300, 2.0)
                        },
                        duration_ms: 0,
                        is_preview: is_prev,
                        audio_format: fmt,
                    })
                };
                if let Some(ref m) = meta_opt {
                    self.media_controls.update_metadata(m);
                }
                self.emit_snapshot().await;
            }
            PlaybackEvent::StateChanged(bs) => {
                {
                    let g = self.inner.read().await;
                    if g.is_video || g.loading_video {
                        return;
                    }
                    // Our own backend.stop() reports Stopped after the switch has already entered Loading.
                    if matches!(bs, BackendState::Stopped) && g.state == PlaybackStates::Loading {
                        return;
                    }
                }
                let mapped = match bs {
                    BackendState::Idle => PlaybackStates::None,
                    BackendState::Loading => PlaybackStates::Loading,
                    BackendState::Ready => PlaybackStates::Paused,
                    BackendState::Playing => PlaybackStates::Playing,
                    BackendState::Paused => PlaybackStates::Paused,
                    BackendState::Stopped => PlaybackStates::Stopped,
                    BackendState::Ended => PlaybackStates::Ended,
                    BackendState::Error => PlaybackStates::Stopped,
                };
                let (old, pos, has) = {
                    let mut g = self.inner.write().await;
                    let old = g.state;
                    g.state = mapped;
                    if let Some(cur) = g.queue.current_item_mut() {
                        cur.transition_state(match bs {
                            BackendState::Loading => MediaItemState::Loading,
                            BackendState::Ready => MediaItemState::Ready,
                            BackendState::Playing => MediaItemState::Playing,
                            BackendState::Ended => MediaItemState::Ended,
                            BackendState::Error => MediaItemState::Error,
                            _ => MediaItemState::Ready,
                        });
                    }
                    (old, g.position_ms, g.queue.current_item().is_some())
                };
                if old != mapped {
                    self.instance.emit(MusicKitEvent::PlaybackStateDidChange {
                        state: mapped,
                        old_state: old,
                    });
                }
                self.media_controls
                    .update_playback(mapped == PlaybackStates::Playing, has, pos);
                self.emit_snapshot().await;
            }
            PlaybackEvent::TrackEnded => {
                let cur_state = self.inner.read().await.state;
                if matches!(cur_state, PlaybackStates::Loading | PlaybackStates::Stopped) {
                    return;
                }
                self.send_play_end_async(PlayActivityEndReasonType::NaturalEndOfTrack)
                    .await;
                let outcome = {
                    let mut g = self.inner.write().await;
                    g.queue.advance_on_end()
                };
                match outcome {
                    AdvanceOutcome::RepeatCurrent => {
                        let _ = self.seek_ms(0).await;
                        let _ = self.play().await;
                    }
                    AdvanceOutcome::MoveTo(_) => {
                        let _ = self.start_current_item().await;
                    }
                    AdvanceOutcome::NeedAutoplay => {
                        if self.populate_autoplay_tracks().await {
                            let next_outcome = {
                                let mut g = self.inner.write().await;
                                g.queue.advance()
                            };
                            if let AdvanceOutcome::MoveTo(_) = next_outcome {
                                let _ = self.start_current_item().await;
                                return;
                            }
                        }
                        self.set_stopped_ended().await;
                    }
                    AdvanceOutcome::QueueEnded => {
                        self.set_stopped_ended().await;
                    }
                }
            }
            PlaybackEvent::Error(msg) => {
                self.instance.emit(MusicKitEvent::PlaybackError(msg));
            }
        }
    }

    async fn set_stopped_ended(&self) {
        {
            let mut g = self.inner.write().await;
            g.state = PlaybackStates::Completed;
            g.position_ms = g.duration_ms;
        }
        self.media_controls.update_playback(false, true, 0);
        self.emit_snapshot().await;
    }

    pub async fn export_persisted_state(&self) -> PersistedPlaybackState {
        let g = self.inner.read().await;
        let history_len = g.queue.history.len();
        let history = if history_len > 100 {
            g.queue.history[history_len - 100..].to_vec()
        } else {
            g.queue.history.clone()
        };
        PersistedPlaybackState {
            items: g.queue.items.clone(),
            unshuffled_items: g.queue.unshuffled_items.clone(),
            history,
            current_index: g.queue.current_index,
            shuffle_mode: g.queue.shuffle_mode,
            repeat_mode: g.queue.repeat_mode,
            autoplay_enabled: g.queue.autoplay_enabled,
            context_container_id: g.queue.context_container_id.clone(),
            context_title: g.queue.context_title.clone(),
            volume: g.volume,
            muted: g.muted,
            saved_volume: g.saved_volume,
            position_ms: g.position_ms,
        }
    }

    pub async fn restore_persisted_state(&self, state: PersistedPlaybackState) {
        let volume = state.volume.clamp(0.0, 1.0);
        let saved_volume = if state.saved_volume > 0.0 {
            state.saved_volume.clamp(0.0, 1.0)
        } else {
            0.8
        };
        let effective_vol = if state.muted { 0.0 } else { volume };
        let _ = self.backend.set_volume(effective_vol).await;

        let valid_idx = state.current_index.filter(|&idx| idx < state.items.len());
        let restored_meta = {
            let mut g = self.inner.write().await;
            g.volume = volume;
            g.muted = state.muted;
            g.saved_volume = saved_volume;
            g.queue.shuffle_mode = state.shuffle_mode;
            g.queue.repeat_mode = state.repeat_mode;
            g.queue.autoplay_enabled = state.autoplay_enabled;
            g.queue.context_container_id = state.context_container_id;
            g.queue.context_title = state.context_title;
            g.queue.items = state.items;
            g.queue.unshuffled_items = if state.unshuffled_items.is_empty() {
                g.queue.items.clone()
            } else {
                state.unshuffled_items
            };
            g.queue.history = state.history;
            g.queue.current_index = valid_idx;

            if let Some(cur) = g.queue.current_item().cloned() {
                g.state = PlaybackStates::Stopped;
                g.duration_ms = cur.duration_ms;
                let pos = if cur.is_live {
                    0
                } else if cur.duration_ms > 0 {
                    state.position_ms.min(cur.duration_ms.saturating_sub(1000))
                } else {
                    state.position_ms
                };
                g.position_ms = pos;
                g.pending_resume_position_ms = (pos > 0 && !cur.is_live).then_some(pos);
                Some((
                    MediaMetadata {
                        title: cur.title.clone(),
                        artist: cur.artist_name.clone(),
                        album: cur.album_name.clone(),
                        artwork_url: cur.artwork_url_for(300, 300, 2.0),
                        duration_ms: cur.duration_ms,
                        is_preview: false,
                        audio_format: AudioFormat::Unknown,
                    },
                    pos,
                ))
            } else {
                g.state = PlaybackStates::None;
                g.position_ms = 0;
                g.duration_ms = 0;
                g.pending_resume_position_ms = None;
                None
            }
        };

        if let Some((meta, pos)) = restored_meta {
            self.media_controls.update_metadata(&meta);
            self.media_controls.update_playback(false, true, pos);
        }
        self.emit_snapshot().await;
    }

    pub async fn play_tracks(
        &self,
        tracks: Vec<TrackItem>,
        start_index: usize,
        shuffled: bool,
        container_id: Option<String>,
    ) -> Result<(), ControllerError> {
        self.play_tracks_with_context(tracks, start_index, shuffled, container_id, None)
            .await
    }

    pub async fn play_tracks_with_context(
        &self,
        tracks: Vec<TrackItem>,
        start_index: usize,
        shuffled: bool,
        container_id: Option<String>,
        context_title: Option<String>,
    ) -> Result<(), ControllerError> {
        let playable: Vec<(usize, MediaItem)> = tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.is_unavailable)
            .map(|(i, t)| (i, MediaItem::from_track_item(t, container_id.clone())))
            .collect();
        if playable.is_empty() {
            return Err(ControllerError::Playback(
                "No playable tracks in selection".into(),
            ));
        }
        let effective_start = playable
            .iter()
            .position(|(orig_idx, _)| *orig_idx >= start_index)
            .unwrap_or(0);
        let items: Vec<MediaItem> = playable.into_iter().map(|(_, item)| item).collect();
        self.play_media_items_with_context(
            items,
            effective_start,
            shuffled,
            container_id,
            context_title,
        )
        .await
    }

    pub async fn play_media_items(
        &self,
        items: Vec<MediaItem>,
        start_index: usize,
        shuffled: bool,
        container_id: Option<String>,
    ) -> Result<(), ControllerError> {
        self.play_media_items_with_context(items, start_index, shuffled, container_id, None)
            .await
    }

    pub async fn play_media_items_with_context(
        &self,
        items: Vec<MediaItem>,
        start_index: usize,
        shuffled: bool,
        container_id: Option<String>,
        context_title: Option<String>,
    ) -> Result<(), ControllerError> {
        if items.is_empty() {
            return Err(ControllerError::Playback(
                "No playable tracks in selection".into(),
            ));
        }
        if !self.allow_explicit_content() {
            let target_explicit = if shuffled {
                items.iter().all(|it| it.is_explicit)
            } else {
                items
                    .get(start_index)
                    .or_else(|| items.first())
                    .map(|it| it.is_explicit)
                    .unwrap_or(false)
            };
            if target_explicit {
                return Err(ControllerError::Playback(
                    "EXPLICIT_CONTENT_RESTRICTED".into(),
                ));
            }
        }
        self.send_play_end_async(PlayActivityEndReasonType::ManuallySelectedDifferentItem)
            .await;

        let shuffle_override = if shuffled {
            Some(PlayerShuffleMode::On)
        } else {
            None
        };
        let station_seed_id = container_id
            .as_ref()
            .filter(|cid| cid.starts_with("ra."))
            .cloned();
        let queue_len = {
            let mut g = self.inner.write().await;
            g.pending_resume_position_ms = None;
            g.queue
                .replace_queue(items, start_index, shuffle_override, None, container_id);
            g.queue.set_context_title(context_title);
            if let Some(sid) = station_seed_id {
                g.queue.continuous_station_id = Some(sid);
            }
            g.queue.items.len()
        };
        self.instance
            .emit(MusicKitEvent::QueueItemsDidChange { len: queue_len });
        self.start_current_item().await
    }

    pub async fn play_container(
        &self,
        kind: &str,
        id: &str,
        shuffled: bool,
    ) -> Result<(), ControllerError> {
        let (sf, lang) = {
            let g = self.inner.read().await;
            (g.locale_sf.clone(), g.locale_lang.clone())
        };
        let tracks = endpoints::fetch_container_tracks(&self.client, &sf, &lang, kind, id).await?;
        self.play_tracks(tracks, 0, shuffled, Some(id.to_owned()))
            .await
    }

    pub async fn play_next_tracks(&self, tracks: Vec<TrackItem>, clear: bool) {
        let items: Vec<MediaItem> = tracks
            .iter()
            .filter(|t| !t.is_unavailable)
            .map(|t| MediaItem::from_track_item(t, None))
            .collect();
        if items.is_empty() {
            return;
        }
        let was_empty = {
            let mut g = self.inner.write().await;
            let empty = g.queue.items.is_empty();
            g.queue.play_next(items, clear);
            empty
        };
        self.clear_prepared_next().await;
        let len = self.inner.read().await.queue.items.len();
        self.instance
            .emit(MusicKitEvent::QueueItemsDidChange { len });
        self.emit_snapshot().await;
        if was_empty || clear {
            let _ = self.start_current_item().await;
        }
    }

    pub async fn play_later_tracks(&self, tracks: Vec<TrackItem>) {
        let items: Vec<MediaItem> = tracks
            .iter()
            .filter(|t| !t.is_unavailable)
            .map(|t| MediaItem::from_track_item(t, None))
            .collect();
        if items.is_empty() {
            return;
        }
        let was_empty = {
            let mut g = self.inner.write().await;
            let empty = g.queue.items.is_empty();
            g.queue.play_later(items);
            empty
        };
        self.clear_prepared_next().await;
        let len = self.inner.read().await.queue.items.len();
        self.instance
            .emit(MusicKitEvent::QueueItemsDidChange { len });
        self.emit_snapshot().await;
        if was_empty {
            let _ = self.start_current_item().await;
        }
    }

    pub async fn insert_tracks_at(&self, tracks: Vec<TrackItem>, slot: usize) {
        let items: Vec<MediaItem> = tracks
            .iter()
            .filter(|t| !t.is_unavailable)
            .map(|t| MediaItem::from_track_item(t, None))
            .collect();
        if items.is_empty() {
            return;
        }
        let was_empty = {
            let mut g = self.inner.write().await;
            let empty = g.queue.items.is_empty();
            g.queue.play_at(slot, items);
            empty
        };
        self.clear_prepared_next().await;
        let len = self.inner.read().await.queue.items.len();
        self.instance
            .emit(MusicKitEvent::QueueItemsDidChange { len });
        self.emit_snapshot().await;
        if was_empty {
            let _ = self.start_current_item().await;
        }
    }

    pub async fn set_crossfade_config(&self, config: CrossfadeConfig) {
        {
            let mut g = self.inner.write().await;
            g.crossfade_config = config;
        }
        self.backend.set_crossfade_config(config);
        self.clear_prepared_next().await;
    }

    async fn clear_prepared_next(&self) {
        self.prefetch_seq.fetch_add(1, Ordering::SeqCst);
        {
            let mut g = self.inner.write().await;
            g.prefetched_for_seq = None;
            g.prefetched_stream_for_seq = None;
            g.prefetched_cache_quality = None;
        }
        self.backend.clear_next().await;
    }

    pub fn set_eq_config(&self, config: amuseic_playback::MuseicEqConfig) {
        self.backend.set_eq_config(config);
    }

    pub fn set_dolby_passthrough(&self, enabled: bool) {
        self.backend.set_dolby_passthrough(enabled);
    }

    pub fn set_capture_media_keys(&self, enabled: bool) {
        self.media_controls.set_capture_media_keys(enabled);
    }

    pub fn set_sound_check_enabled(&self, enabled: bool) {
        self.sound_check_enabled.store(enabled, Ordering::SeqCst);
        self.backend.set_sound_check(enabled);
    }

    async fn fetch_audio_analysis_cached(
        &self,
        sf: &str,
        lang: &str,
        item_id: &str,
        catalog_id: Option<&str>,
    ) -> Option<endpoints::AudioAnalysisPayload> {
        let lookup_id = catalog_id
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with("i."))
            .unwrap_or_else(|| item_id.trim());
        if lookup_id.is_empty() {
            return None;
        }
        let cache_key = format!("{sf}:{lookup_id}");
        if let Some(hit) = self
            .audio_analysis_cache
            .read()
            .await
            .get(&cache_key)
            .cloned()
        {
            return Some(hit);
        }
        let payload = endpoints::fetch_song_audio_analysis(&self.client, sf, lang, lookup_id)
            .await
            .ok()?;
        let mut cache = self.audio_analysis_cache.write().await;
        if cache.len() >= 64 {
            cache.clear();
        }
        cache.insert(cache_key, payload.clone());
        Some(payload)
    }

    fn is_consecutive_album_transition(
        cur: &MediaItem,
        next: &MediaItem,
        is_shuffled: bool,
    ) -> bool {
        if is_shuffled || cur.id == next.id {
            return false;
        }
        let same_album = if !cur.album_id.is_empty() && !next.album_id.is_empty() {
            cur.album_id == next.album_id
        } else if !cur.album_name.is_empty() && !next.album_name.is_empty() {
            cur.album_name.eq_ignore_ascii_case(&next.album_name)
                && ((!cur.artist_id.is_empty() && cur.artist_id == next.artist_id)
                    || (!cur.artist_name.is_empty()
                        && cur.artist_name.eq_ignore_ascii_case(&next.artist_name)))
        } else {
            false
        };
        if !same_album {
            return false;
        }
        if cur.track_number > 0 && next.track_number > 0 {
            if cur.disc_number == next.disc_number {
                next.track_number == cur.track_number + 1
            } else {
                cur.disc_number > 0
                    && next.disc_number == cur.disc_number + 1
                    && next.track_number == 1
            }
        } else {
            cur.container_id.is_some() && cur.container_id == next.container_id
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn build_crossfade_plan(
        &self,
        cf_cfg: CrossfadeConfig,
        current_dur_ms: u64,
        cur_item: Option<&MediaItem>,
        next_item: &MediaItem,
        is_shuffled: bool,
        repeat_mode: PlayerRepeatMode,
        sf: &str,
        lang: &str,
    ) -> (CrossfadePlan, Option<f64>) {
        let next_cid = next_item.play_params.catalog_id.as_deref();
        let mut next_loudness_db: Option<f64> = None;
        let is_album_sequential = cur_item
            .is_some_and(|cur| Self::is_consecutive_album_transition(cur, next_item, is_shuffled));

        let plan = if is_album_sequential || repeat_mode == PlayerRepeatMode::One {
            CrossfadePlan::none()
        } else {
            match cf_cfg.mode {
                CrossfadeMode::Off => CrossfadePlan::none(),
                CrossfadeMode::Manual => {
                    CrossfadePlan::from_duration_ms(cf_cfg.manual_duration_ms.clamp(1000, 12000))
                }
                CrossfadeMode::Automatic => {
                    let cur_id = cur_item.map(|m| m.id.as_str()).unwrap_or("");
                    let cur_catalog_id = cur_item.and_then(|m| m.play_params.catalog_id.as_deref());
                    let eff_cur_dur_ms = if current_dur_ms > 0 {
                        current_dur_ms
                    } else {
                        cur_item.map(|m| m.duration_ms).unwrap_or(0)
                    };
                    let eff_next_dur_ms = next_item.duration_ms;

                    let (cur_opt, next_opt) = if !cur_id.is_empty() || cur_catalog_id.is_some() {
                        tokio::join!(
                            self.fetch_audio_analysis_cached(sf, lang, cur_id, cur_catalog_id),
                            self.fetch_audio_analysis_cached(sf, lang, &next_item.id, next_cid),
                        )
                    } else {
                        (None, None)
                    };
                    if let Some(ref na) = next_opt {
                        next_loudness_db = na.loudness_db;
                    }

                    let lead_feat = cur_opt.as_ref().map(|a| {
                        amuseic_api::level_composer::TrackFeatures::from_analysis(a, eff_cur_dur_ms)
                    });
                    let follow_feat = next_opt.as_ref().map(|a| {
                        amuseic_api::level_composer::TrackFeatures::from_analysis(
                            a,
                            eff_next_dur_ms,
                        )
                    });
                    let composer = amuseic_api::level_composer::LevelComposer::new(
                        amuseic_api::level_composer::LevelComposerParams::default(),
                    );
                    match composer.compose(
                        lead_feat.as_ref(),
                        follow_feat.as_ref(),
                        eff_cur_dur_ms,
                        eff_next_dur_ms,
                    ) {
                        Some(composed) => {
                            let duration_ms = composed
                                .transition_end_ms
                                .max(composed.lead_fade.end_ms)
                                .max(composed.follow_fade.end_ms)
                                .saturating_sub(composed.second_track_offset_ms);
                            CrossfadePlan {
                                duration_ms,
                                start_at_ms: Some(composed.second_track_offset_ms),
                                next_entry_offset_ms: 0,
                                curve: CrossfadeCurve::AppleMusicAuto,
                                out_curve_exp: 1.0,
                                in_curve_exp: 1.0,
                                in_fade_ratio: if composed.follow_fade.is_fading() {
                                    1.0
                                } else {
                                    0.0
                                },
                                bass_swap: 0.0,
                                next_rel_gain: 1.0,
                                allow_tail_overlap: false,
                                lead_fade_start_ms: Some(composed.lead_fade.start_ms),
                                lead_fade_end_ms: Some(composed.lead_fade.end_ms),
                                lead_fade_applied: composed.lead_fade.is_fading(),
                                follow_fade_start_ms: Some(composed.follow_fade.start_ms),
                                follow_fade_end_ms: Some(composed.follow_fade.end_ms),
                                follow_fade_applied: composed.follow_fade.is_fading(),
                                crossing_time_ms: Some(composed.crossing_time_ms),
                            }
                        }
                        None => CrossfadePlan::none(),
                    }
                }
            }
        };

        if next_loudness_db.is_none()
            && self.sound_check_enabled.load(Ordering::Relaxed)
            && (!next_item.id.is_empty() || next_cid.is_some())
            && let Some(na) = self
                .fetch_audio_analysis_cached(sf, lang, &next_item.id, next_cid)
                .await
        {
            next_loudness_db = na.loudness_db;
        }

        (plan, next_loudness_db)
    }

    fn prefetch_is_current(&self, play_seq: u64, prefetch_seq: u64) -> bool {
        self.play_seq.load(Ordering::SeqCst) == play_seq
            && self.prefetch_seq.load(Ordering::SeqCst) == prefetch_seq
    }

    async fn maybe_prefetch_next(self: &Arc<Self>, current_dur_ms: u64, early: bool) {
        let (
            cur_seq,
            prefetch_seq,
            next_item_opt,
            cur_item_opt,
            is_shuffled,
            repeat_mode,
            sf,
            lang,
            audio_quality,
            cf_cfg,
            is_video,
            full_prepare,
        ) = {
            let mut g = self.inner.write().await;
            if g.is_video || g.loading_video {
                return;
            }
            let cur_seq = self.play_seq.load(Ordering::SeqCst);
            let prefetch_seq = self.prefetch_seq.load(Ordering::SeqCst);
            let next_item = g.queue.peek_next_item().cloned();
            let cur_item = g.queue.current_item().cloned();
            let is_shuffled = g.queue.shuffle_mode == PlayerShuffleMode::On;
            let repeat_mode = g.queue.repeat_mode;
            let cf_cfg = g.crossfade_config;
            let full_prepare = cf_cfg.gapless || cf_cfg.mode != CrossfadeMode::Off;
            if early {
                if g.prefetched_stream_for_seq == Some(cur_seq) {
                    return;
                }
                g.prefetched_stream_for_seq = Some(cur_seq);
            } else if full_prepare {
                if g.prefetched_for_seq == Some(cur_seq) {
                    return;
                }
                g.prefetched_for_seq = Some(cur_seq);
            } else {
                if g.prefetched_stream_for_seq == Some(cur_seq) {
                    return;
                }
                g.prefetched_stream_for_seq = Some(cur_seq);
            }
            (
                cur_seq,
                prefetch_seq,
                next_item,
                cur_item,
                is_shuffled,
                repeat_mode,
                g.locale_sf.clone(),
                g.locale_lang.clone(),
                g.audio_quality,
                cf_cfg,
                g.is_video,
                full_prepare,
            )
        };
        if is_video {
            return;
        }
        let Some(next_item) = next_item_opt else {
            return;
        };
        if next_item.kind.contains("video") || (next_item.is_live && !full_prepare) {
            return;
        }

        let ctrl = Arc::clone(self);
        tokio::spawn(async move {
            if !next_item.is_live {
                let next_cid = next_item.play_params.catalog_id.as_deref().unwrap_or("");
                if let Some(hit) =
                    ctrl.offline
                        .load_local_audio(&next_item.id, next_cid, audio_quality)
                {
                    if !full_prepare {
                        return;
                    }
                    if !ctrl.prefetch_is_current(cur_seq, prefetch_seq) {
                        return;
                    }
                    let (plan, next_loudness_db) = ctrl
                        .build_crossfade_plan(
                            cf_cfg,
                            current_dur_ms,
                            cur_item_opt.as_ref(),
                            &next_item,
                            is_shuffled,
                            repeat_mode,
                            &sf,
                            &lang,
                        )
                        .await;
                    if !ctrl.prefetch_is_current(cur_seq, prefetch_seq) {
                        return;
                    }
                    let local_art = ctrl
                        .offline
                        .offline_artwork_file_url(&next_item.id, next_cid)
                        .unwrap_or_else(|| next_item.artwork_url_for(300, 300, 2.0));
                    let meta = MediaMetadata {
                        title: next_item.title.clone(),
                        artist: next_item.artist_name.clone(),
                        album: next_item.album_name.clone(),
                        artwork_url: local_art,
                        duration_ms: next_item.duration_ms,
                        is_preview: false,
                        audio_format: hit.format,
                    };
                    let (preloaded_bytes, offline_segments) = match hit.payload {
                        CachedAudioPayload::Segmented(seg) => (None, Some(seg)),
                        CachedAudioPayload::Progressive(bytes) => (Some(bytes), None),
                    };
                    let src = LoadSource {
                        url: if hit.is_offline_download {
                            format!("offline://{}", next_item.id)
                        } else {
                            format!("cache://{}", next_item.id)
                        },
                        metadata: meta,
                        audio_quality,
                        adam_id: (!next_item.id.is_empty()).then(|| next_item.id.clone()),
                        catalog_id: next_item.play_params.catalog_id.clone(),
                        is_library: next_item.is_library_item(),
                        loudness_db: next_loudness_db,
                        preloaded_bytes,
                        offline_segments,
                        ..Default::default()
                    };
                    if ctrl.backend.prepare_next(src, plan).await.is_ok()
                        && ctrl.prefetch_is_current(cur_seq, prefetch_seq)
                    {
                        let mut g = ctrl.inner.write().await;
                        g.prefetched_cache_quality = Some(audio_quality);
                    }
                    return;
                }
            }

            let is_auth = ctrl
                .instance
                .storekit
                .authorization_status()
                .await
                .is_authorized();
            let has_sub = if !is_auth {
                false
            } else {
                ctrl.instance
                    .storekit
                    .has_music_subscription()
                    .await
                    .unwrap_or(true)
            };
            let drm_ready = ctrl.backend.has_drm_cdm();
            let opts = ResolverOptions::new_preview_or_stream(has_sub, drm_ready)
                .with_audio_quality(audio_quality);
            let Ok(resolved) = ctrl
                .resolver
                .resolve_asset_cached(
                    &next_item,
                    &opts,
                    &ctrl.client,
                    &ctrl.instance.storekit,
                    &lang,
                )
                .await
            else {
                return;
            };
            if !ctrl.prefetch_is_current(cur_seq, prefetch_seq) {
                return;
            }

            if early || !full_prepare {
                let meta = MediaMetadata {
                    title: next_item.title.clone(),
                    artist: next_item.artist_name.clone(),
                    album: next_item.album_name.clone(),
                    artwork_url: next_item.artwork_url_for(300, 300, 2.0),
                    duration_ms: next_item.duration_ms,
                    is_preview: resolved.is_preview,
                    audio_format: resolved.audio_format,
                };
                let eff_adam_id = resolved
                    .resolved_adam_id
                    .clone()
                    .or_else(|| (!next_item.id.is_empty()).then(|| next_item.id.clone()));
                let eff_is_library = if resolved.resolved_adam_id.is_some() {
                    resolved.resolved_is_library
                } else {
                    next_item.is_library_item()
                };
                let src = LoadSource {
                    url: resolved.url,
                    metadata: meta,
                    audio_quality,
                    bearer_token: ctrl.client.developer_token(false).await.ok(),
                    user_token: ctrl.instance.storekit.user_token().await,
                    key_server_url: resolved.key_server_url,
                    widevine_cert_url: resolved.widevine_cert_url,
                    fairplay_cert_url: resolved.fairplay_cert_url,
                    adam_id: eff_adam_id,
                    catalog_id: next_item.play_params.catalog_id.clone(),
                    is_library: eff_is_library,
                    loudness_db: None,
                    preloaded_bytes: None,
                    offline_segments: None,
                };
                ctrl.backend.prefetch_next_stream(src).await;
                return;
            }

            let (plan, next_loudness_db) = ctrl
                .build_crossfade_plan(
                    cf_cfg,
                    current_dur_ms,
                    cur_item_opt.as_ref(),
                    &next_item,
                    is_shuffled,
                    repeat_mode,
                    &sf,
                    &lang,
                )
                .await;

            if !ctrl.prefetch_is_current(cur_seq, prefetch_seq) {
                return;
            }

            let next_is_preview = resolved.is_preview;
            let meta = MediaMetadata {
                title: next_item.title.clone(),
                artist: next_item.artist_name.clone(),
                album: next_item.album_name.clone(),
                artwork_url: next_item.artwork_url_for(300, 300, 2.0),
                duration_ms: next_item.duration_ms,
                is_preview: next_is_preview,
                audio_format: resolved.audio_format,
            };
            let eff_adam_id = resolved
                .resolved_adam_id
                .clone()
                .or_else(|| (!next_item.id.is_empty()).then(|| next_item.id.clone()));
            let eff_is_library = if resolved.resolved_adam_id.is_some() {
                resolved.resolved_is_library
            } else {
                next_item.is_library_item()
            };
            let src = LoadSource {
                url: resolved.url,
                metadata: meta,
                audio_quality,
                bearer_token: ctrl.client.developer_token(false).await.ok(),
                user_token: ctrl.instance.storekit.user_token().await,
                key_server_url: resolved.key_server_url,
                widevine_cert_url: resolved.widevine_cert_url,
                fairplay_cert_url: resolved.fairplay_cert_url,
                adam_id: eff_adam_id,
                catalog_id: next_item.play_params.catalog_id.clone(),
                is_library: eff_is_library,
                loudness_db: next_loudness_db,
                preloaded_bytes: None,
                offline_segments: None,
            };
            if ctrl.backend.prepare_next(src, plan).await.is_ok()
                && ctrl.prefetch_is_current(cur_seq, prefetch_seq)
            {
                let mut g = ctrl.inner.write().await;
                g.prefetched_cache_quality = (!next_is_preview).then_some(audio_quality);
            }
        });
    }
}

enum PlaySource {
    LocalAudio(LoadSource),
    RemoteVideo {
        load_source: LoadSource,
        meta: MediaMetadata,
        fallback_preview_url: Option<String>,
        dev_tok: Option<String>,
        user_tok: Option<String>,
        audio_format: AudioFormat,
        is_preview: bool,
        notice: String,
        drm_ready: bool,
        is_auth: bool,
    },
    RemoteAudio {
        load_source: LoadSource,
        meta: MediaMetadata,
        fallback_preview_url: Option<String>,
        dev_tok: Option<String>,
        user_tok: Option<String>,
        audio_quality: AudioQuality,
        is_preview: bool,
        notice: String,
        drm_ready: bool,
        is_auth: bool,
    },
}

enum LoadOutcome {
    Preempted,
    VideoReady,
    LocalFailed,
    AudioReady {
        be_dur: u64,
        bg_cache: bool,
        audio_quality: AudioQuality,
        is_preview: bool,
    },
}

impl MusicKitController {
    /// Stops the current track and shows Loading while the caller resolves what to play next.
    /// Pass the returned seq to `abort_switch` if nothing ends up playing.
    pub async fn begin_switch(&self) -> u64 {
        let seq = self.play_seq.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        let _ = self.backend.stop().await;
        self.inner.write().await.state = PlaybackStates::Loading;
        self.emit_snapshot().await;
        seq
    }

    /// Leaves Loading after a failed switch, unless a newer play request already owns the state.
    pub async fn abort_switch(&self, seq: u64) {
        if self.play_seq.load(Ordering::SeqCst) != seq {
            return;
        }
        {
            let mut g = self.inner.write().await;
            if g.state != PlaybackStates::Loading {
                return;
            }
            g.state = PlaybackStates::Stopped;
        }
        self.emit_snapshot().await;
    }

    async fn start_current_item(&self) -> Result<(), ControllerError> {
        let my_seq = self.play_seq.fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        let result = self.load_current_item(my_seq).await;
        if result.is_err() {
            self.abort_switch(my_seq).await;
        }
        result
    }

    async fn load_current_item(&self, my_seq: u64) -> Result<(), ControllerError> {
        let _ = self.backend.stop().await;
        let (mut item, lang, cur_idx, resume_pos) = {
            let mut g = self.inner.write().await;
            let resume_pos = g.pending_resume_position_ms.take();
            g.position_ms = resume_pos.unwrap_or(0);
            g.timed_metadata = None;
            g.state = PlaybackStates::Loading;
            g.status_notice.clear();
            g.is_video = false;
            g.loading_video = false;
            g.video_url.clear();
            g.video_subtitles_json.clear();
            g.video_server = None;
            if let Some(c) = g.queue.current_item_mut() {
                c.transition_state(MediaItemState::Loading);
                g.duration_ms = c.duration_ms;
            }
            (
                g.queue.current_item().cloned(),
                g.locale_lang.clone(),
                g.queue.current_index,
                resume_pos,
            )
        };

        let Some(ref mut media_item) = item else {
            return Err(ControllerError::Playback("Queue is empty".into()));
        };

        self.instance
            .emit(MusicKitEvent::QueuePositionDidChange { position: cur_idx });
        self.instance.emit(MusicKitEvent::NowPlayingItemDidChange {
            item: Some(media_item.clone()),
        });
        self.emit_snapshot().await;

        let is_video_item = matches!(
            media_item.kind.as_str(),
            "music-videos" | "library-music-videos" | "uploaded-videos"
        );
        let audio_quality = { self.inner.read().await.audio_quality };

        if let Some(local_src) = self.resolve_local_source(media_item, is_video_item, audio_quality)
        {
            match self.load(local_src, media_item, my_seq).await? {
                LoadOutcome::Preempted => return Ok(()),
                LoadOutcome::AudioReady {
                    be_dur,
                    bg_cache,
                    audio_quality,
                    is_preview,
                } => {
                    return self
                        .post_start_tasks(
                            media_item,
                            resume_pos,
                            be_dur,
                            bg_cache,
                            audio_quality,
                            is_preview,
                            true,
                        )
                        .await;
                }
                LoadOutcome::LocalFailed | LoadOutcome::VideoReady => {}
            }
        }

        let Some(remote_src) = self
            .resolve_source(media_item, &lang, is_video_item, audio_quality, my_seq)
            .await?
        else {
            return Ok(());
        };

        match self.load(remote_src, media_item, my_seq).await? {
            LoadOutcome::Preempted | LoadOutcome::VideoReady | LoadOutcome::LocalFailed => Ok(()),
            LoadOutcome::AudioReady {
                be_dur,
                bg_cache,
                audio_quality,
                is_preview,
            } => {
                self.post_start_tasks(
                    media_item,
                    resume_pos,
                    be_dur,
                    bg_cache,
                    audio_quality,
                    is_preview,
                    false,
                )
                .await
            }
        }
    }

    fn resolve_local_source(
        &self,
        media_item: &MediaItem,
        is_video_item: bool,
        audio_quality: AudioQuality,
    ) -> Option<PlaySource> {
        if is_video_item || media_item.is_live {
            return None;
        }
        let cid = media_item.play_params.catalog_id.as_deref().unwrap_or("");
        let hit = self
            .offline
            .load_local_audio(&media_item.id, cid, audio_quality)?;
        let local_art = self
            .offline
            .offline_artwork_file_url(&media_item.id, cid)
            .unwrap_or_else(|| media_item.artwork_url_for(300, 300, 2.0));
        let meta = MediaMetadata {
            title: media_item.title.clone(),
            artist: media_item.artist_name.clone(),
            album: media_item.album_name.clone(),
            artwork_url: local_art,
            duration_ms: media_item.duration_ms,
            is_preview: false,
            audio_format: hit.format,
        };
        self.media_controls.update_metadata(&meta);
        let (preloaded_bytes, offline_segments) = match hit.payload {
            CachedAudioPayload::Segmented(seg) => (None, Some(seg)),
            CachedAudioPayload::Progressive(bytes) => (Some(bytes), None),
        };
        Some(PlaySource::LocalAudio(LoadSource {
            url: if hit.is_offline_download {
                format!("offline://{}", media_item.id)
            } else {
                format!("cache://{}", media_item.id)
            },
            metadata: meta,
            audio_quality,
            adam_id: (!media_item.id.is_empty()).then(|| media_item.id.clone()),
            catalog_id: media_item.play_params.catalog_id.clone(),
            is_library: media_item.is_library_item(),
            preloaded_bytes,
            offline_segments,
            ..Default::default()
        }))
    }

    async fn resolve_source(
        &self,
        media_item: &mut MediaItem,
        lang: &str,
        is_video_item: bool,
        audio_quality: AudioQuality,
        my_seq: u64,
    ) -> Result<Option<PlaySource>, ControllerError> {
        let dev_tok = self.client.developer_token(false).await.ok();
        if let Some(ref dev) = dev_tok
            && self.instance.storekit.developer_token().await.is_empty()
        {
            self.instance
                .storekit
                .set_developer_token(dev.as_str())
                .await;
        }
        let is_auth = self
            .instance
            .storekit
            .authorization_status()
            .await
            .is_authorized();
        let has_sub = if !is_auth {
            false
        } else {
            match self.instance.storekit.has_music_subscription().await {
                Ok(v) => v,
                Err(err) => {
                    eprintln!(
                        "[amuseic-drm] subscription lookup error ({err}); probing /v1/play/assets anyway"
                    );
                    true
                }
            }
        };
        let drm_ready = self.backend.has_drm_cdm();
        let opts = ResolverOptions::new_preview_or_stream(has_sub, drm_ready)
            .with_audio_quality(audio_quality);
        let resolved = self
            .resolver
            .resolve_asset_cached(
                media_item,
                &opts,
                &self.client,
                &self.instance.storekit,
                lang,
            )
            .await?;
        self.offline.record_online_checkin();
        if self.play_seq.load(Ordering::SeqCst) != my_seq {
            return Ok(None);
        }
        if resolved.is_preview {
            eprintln!(
                "[amuseic-drm] resolver selected preview for {} (id={} kind={} sub={} drm={}): reason={:?}",
                media_item.title,
                media_item.id,
                media_item.kind,
                has_sub,
                drm_ready,
                resolved.fallback_reason
            );
        }

        let meta = MediaMetadata {
            title: media_item.title.clone(),
            artist: media_item.artist_name.clone(),
            album: media_item.album_name.clone(),
            artwork_url: media_item.artwork_url_for(300, 300, 2.0),
            duration_ms: media_item.duration_ms,
            is_preview: resolved.is_preview,
            audio_format: resolved.audio_format,
        };
        self.media_controls.update_metadata(&meta);

        let user_tok = self.instance.storekit.user_token().await;
        let notice = resolved.fallback_reason.clone().unwrap_or_default();
        let eff_adam_id = resolved
            .resolved_adam_id
            .clone()
            .or_else(|| (!media_item.id.is_empty()).then(|| media_item.id.clone()));
        let eff_is_library = if resolved.resolved_adam_id.is_some() {
            resolved.resolved_is_library
        } else {
            media_item.is_library_item()
        };
        let load_source = LoadSource {
            url: resolved.url.clone(),
            metadata: meta.clone(),
            audio_quality,
            bearer_token: dev_tok.clone(),
            user_token: user_tok.clone(),
            key_server_url: resolved.key_server_url.clone(),
            widevine_cert_url: resolved.widevine_cert_url.clone(),
            fairplay_cert_url: resolved.fairplay_cert_url.clone(),
            adam_id: eff_adam_id,
            catalog_id: media_item.play_params.catalog_id.clone(),
            is_library: eff_is_library,
            loudness_db: None,
            preloaded_bytes: None,
            offline_segments: None,
        };

        if is_video_item {
            Ok(Some(PlaySource::RemoteVideo {
                load_source,
                meta,
                fallback_preview_url: resolved.fallback_preview_url,
                dev_tok,
                user_tok,
                audio_format: resolved.audio_format,
                is_preview: resolved.is_preview,
                notice,
                drm_ready,
                is_auth,
            }))
        } else {
            Ok(Some(PlaySource::RemoteAudio {
                load_source,
                meta,
                fallback_preview_url: resolved.fallback_preview_url,
                dev_tok,
                user_tok,
                audio_quality,
                is_preview: resolved.is_preview,
                notice,
                drm_ready,
                is_auth,
            }))
        }
    }

    async fn load(
        &self,
        source: PlaySource,
        media_item: &MediaItem,
        my_seq: u64,
    ) -> Result<LoadOutcome, ControllerError> {
        match source {
            PlaySource::LocalAudio(local_source) => {
                let audio_quality = local_source.audio_quality;
                let is_temp_cache = local_source.url.starts_with("cache://");
                let load_res = self.backend.load(local_source).await;
                if self.play_seq.load(Ordering::SeqCst) != my_seq
                    || load_res
                        .as_ref()
                        .is_err_and(|e| e.to_string().contains("preempted"))
                {
                    return Ok(LoadOutcome::Preempted);
                }
                if let Err(err) = load_res {
                    if is_temp_cache {
                        let cid = media_item.play_params.catalog_id.as_deref().unwrap_or("");
                        tracing::warn!("evicting corrupt temp cache for {}: {err}", media_item.id);
                        self.offline
                            .remove_temp_cache(&media_item.id, cid, audio_quality);
                    }
                    return Ok(LoadOutcome::LocalFailed);
                }
                let be_dur = self.backend.duration_ms();
                {
                    let mut g = self.inner.write().await;
                    g.is_preview = false;
                    g.audio_format = self.backend.current_format();
                    if be_dur > 0 {
                        g.duration_ms = be_dur;
                    }
                    g.active_play_started_ms = Some(0);
                    if let Some(c) = g.queue.current_item_mut() {
                        c.transition_state(MediaItemState::Playing);
                    }
                }
                Ok(LoadOutcome::AudioReady {
                    be_dur,
                    bg_cache: false,
                    audio_quality,
                    is_preview: false,
                })
            }
            PlaySource::RemoteVideo {
                load_source,
                meta,
                fallback_preview_url,
                dev_tok,
                user_tok,
                audio_format,
                is_preview,
                mut notice,
                drm_ready,
                is_auth,
            } => {
                {
                    let mut g = self.inner.write().await;
                    g.loading_video = true;
                }
                let _ = self.backend.stop().await;
                let video_res = self.backend.prepare_video(load_source).await;
                if self.play_seq.load(Ordering::SeqCst) != my_seq
                    || video_res
                        .as_ref()
                        .is_err_and(|e| e.to_string().contains("preempted"))
                {
                    return Ok(LoadOutcome::Preempted);
                }
                let mut loaded_is_preview = is_preview;
                let vid = match video_res {
                    Ok(v) => v,
                    Err(err) => {
                        eprintln!("[amuseic-drm] {} video load error: {err}", media_item.title);
                        if let Some(prev_url) = fallback_preview_url {
                            notice = format!("DRM fallback to preview: {err}");
                            loaded_is_preview = true;
                            let prev_res = self
                                .backend
                                .prepare_video(LoadSource {
                                    url: prev_url,
                                    metadata: meta,
                                    bearer_token: dev_tok,
                                    user_token: user_tok,
                                    ..Default::default()
                                })
                                .await;
                            if self.play_seq.load(Ordering::SeqCst) != my_seq {
                                return Ok(LoadOutcome::Preempted);
                            }
                            prev_res.map_err(|e| {
                                eprintln!(
                                    "[amuseic-drm] {} video preview error: {e}",
                                    media_item.title
                                );
                                ControllerError::Playback(e.to_string())
                            })?
                        } else {
                            let mut g = self.inner.write().await;
                            g.loading_video = false;
                            g.state = PlaybackStates::Stopped;
                            if let Some(c) = g.queue.current_item_mut() {
                                c.transition_state(MediaItemState::Error);
                            }
                            drop(g);
                            self.emit_snapshot().await;
                            return Err(ControllerError::Playback(err.to_string()));
                        }
                    }
                };
                let subs_json =
                    serde_json::to_string(&vid.subtitles).unwrap_or_else(|_| "[]".into());
                {
                    let mut g = self.inner.write().await;
                    g.loading_video = false;
                    g.is_video = true;
                    g.video_url = vid.play_url;
                    g.video_subtitles_json = subs_json;
                    g.video_server = vid.server;
                    g.is_preview = loaded_is_preview;
                    g.audio_format = audio_format;
                    g.active_play_started_ms = Some(0);
                    g.state = PlaybackStates::Playing;
                    if drm_ready && is_auth && !notice.is_empty() {
                        g.status_notice = notice;
                    }
                    if let Some(c) = g.queue.current_item_mut() {
                        c.transition_state(MediaItemState::Playing);
                    }
                }
                self.media_controls.update_playback(true, true, 0);
                self.send_play_start_async().await;
                self.emit_snapshot().await;
                Ok(LoadOutcome::VideoReady)
            }
            PlaySource::RemoteAudio {
                load_source,
                meta,
                fallback_preview_url,
                dev_tok,
                user_tok,
                audio_quality,
                is_preview,
                mut notice,
                drm_ready,
                is_auth,
            } => {
                let mut loaded_is_preview = is_preview;
                let load_res = self.backend.load(load_source).await;
                if self.play_seq.load(Ordering::SeqCst) != my_seq
                    || load_res
                        .as_ref()
                        .is_err_and(|e| e.to_string().contains("preempted"))
                {
                    return Ok(LoadOutcome::Preempted);
                }

                if let Err(err) = load_res {
                    eprintln!("[amuseic-drm] {} audio load error: {err}", media_item.title);
                    if let Some(prev_url) = fallback_preview_url {
                        let err_msg = format!("DRM fallback to preview: {err}");
                        eprintln!("[amuseic-drm] {}: {err_msg}", media_item.title);
                        notice = err_msg;
                        loaded_is_preview = true;
                        self.backend
                            .load(LoadSource {
                                url: prev_url,
                                metadata: meta,
                                bearer_token: dev_tok,
                                user_token: user_tok,
                                ..Default::default()
                            })
                            .await
                            .map_err(|e| {
                                eprintln!(
                                    "[amuseic-drm] {} audio preview error: {e}",
                                    media_item.title
                                );
                                ControllerError::Playback(e.to_string())
                            })?;
                        if self.play_seq.load(Ordering::SeqCst) != my_seq {
                            return Ok(LoadOutcome::Preempted);
                        }
                    } else {
                        let mut g = self.inner.write().await;
                        g.state = PlaybackStates::Stopped;
                        if let Some(c) = g.queue.current_item_mut() {
                            c.transition_state(MediaItemState::Error);
                        }
                        drop(g);
                        self.emit_snapshot().await;
                        return Err(ControllerError::Playback(err.to_string()));
                    }
                }

                let be_dur = self.backend.duration_ms();
                {
                    let mut g = self.inner.write().await;
                    g.is_preview = loaded_is_preview;
                    g.audio_format = self.backend.current_format();
                    if be_dur > 0 {
                        g.duration_ms = be_dur;
                    }
                    g.active_play_started_ms = Some(0);
                    if drm_ready && is_auth && !notice.is_empty() {
                        g.status_notice = notice;
                    }
                    if let Some(c) = g.queue.current_item_mut() {
                        c.transition_state(MediaItemState::Playing);
                    }
                }

                Ok(LoadOutcome::AudioReady {
                    be_dur,
                    bg_cache: true,
                    audio_quality,
                    is_preview: loaded_is_preview,
                })
            }
        }
    }

    fn start_temp_cache(&self, media_item: &MediaItem, be_dur: u64, audio_quality: AudioQuality) {
        let tid = media_item.id.clone();
        let cid = media_item
            .play_params
            .catalog_id
            .clone()
            .unwrap_or_default();
        let canon = canonical_track_id(&tid, &cid);
        if !canon.is_empty() && self.offline.try_begin_temp_cache(&canon, audio_quality) {
            match self.backend.capture_current_stream() {
                Some(capture) => {
                    let offline = Arc::clone(&self.offline);
                    let sem = Arc::clone(&self.temp_cache_sem);
                    let dur_ms = be_dur.max(media_item.duration_ms);
                    tokio::spawn(async move {
                        struct TempCacheGuard {
                            offline: Arc<OfflineStorageManager>,
                            canon: String,
                            quality: AudioQuality,
                        }
                        impl Drop for TempCacheGuard {
                            fn drop(&mut self) {
                                self.offline.finish_temp_cache(&self.canon, self.quality);
                            }
                        }
                        let _guard = TempCacheGuard {
                            offline: Arc::clone(&offline),
                            canon,
                            quality: audio_quality,
                        };
                        let Ok(package) = capture.await else {
                            return;
                        };
                        let Ok(_permit) = sem.acquire_owned().await else {
                            return;
                        };
                        let _ =
                            offline.store_temp_cache(&tid, &cid, audio_quality, dur_ms, &package);
                    });
                }
                None => self.offline.finish_temp_cache(&canon, audio_quality),
            }
        }
    }

    async fn post_start_tasks(
        &self,
        media_item: &MediaItem,
        resume_pos: Option<u64>,
        be_dur: u64,
        bg_cache: bool,
        audio_quality: AudioQuality,
        loaded_is_preview: bool,
        is_local: bool,
    ) -> Result<(), ControllerError> {
        if bg_cache
            && !loaded_is_preview
            && !media_item.is_live
            && self.offline.is_cache_enabled()
            && !resume_pos.is_some_and(|ms| ms > 0)
        {
            self.start_temp_cache(media_item, be_dur, audio_quality);
        }

        self.backend
            .play()
            .await
            .map_err(|e| ControllerError::Playback(e.to_string()))?;
        let mut effective_pos = 0u64;
        if let Some(resume_ms) = resume_pos
            && resume_ms > 0
            && (is_local || !media_item.is_live)
        {
            let target = if be_dur > 0 {
                resume_ms.min(be_dur.saturating_sub(1000))
            } else {
                resume_ms
            };
            if target > 0 && self.backend.seek(target).await.is_ok() {
                effective_pos = target;
                let mut g = self.inner.write().await;
                g.position_ms = target;
                g.active_play_started_ms = Some(target);
            }
        }

        if !is_local {
            let (need_analysis, sf, lang) = {
                let g = self.inner.read().await;
                let want = (self.sound_check_enabled.load(Ordering::Relaxed)
                    || g.crossfade_config.mode == CrossfadeMode::Automatic)
                    && (!media_item.id.is_empty() || media_item.play_params.catalog_id.is_some());
                (want, g.locale_sf.clone(), g.locale_lang.clone())
            };
            if need_analysis {
                let client = self.client.clone();
                let backend = Arc::clone(&self.backend);
                let inner = Arc::clone(&self.inner);
                let cache = Arc::clone(&self.audio_analysis_cache);
                let sound_check_on = self.sound_check_enabled.load(Ordering::Relaxed);
                let song_id = media_item.id.clone();
                let lookup_id = media_item
                    .play_params
                    .catalog_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && !s.starts_with("i."))
                    .unwrap_or_else(|| song_id.trim())
                    .to_owned();
                tokio::spawn(async move {
                    let cache_key = format!("{sf}:{lookup_id}");
                    let cached = cache.read().await.get(&cache_key).cloned();
                    let analysis_opt = match cached {
                        Some(hit) => Some(hit),
                        None => {
                            if let Ok(a) = endpoints::fetch_song_audio_analysis(
                                &client, &sf, &lang, &lookup_id,
                            )
                            .await
                            {
                                let mut cg = cache.write().await;
                                if cg.len() >= 64 {
                                    cg.clear();
                                }
                                cg.insert(cache_key, a.clone());
                                Some(a)
                            } else {
                                None
                            }
                        }
                    };
                    if sound_check_on
                        && let Some(loudness_db) = analysis_opt.and_then(|a| a.loudness_db)
                    {
                        let still_current = inner
                            .read()
                            .await
                            .queue
                            .current_item()
                            .is_some_and(|c| c.id == song_id);
                        if still_current {
                            backend.set_current_loudness_db(Some(loudness_db));
                        }
                    }
                });
            }
        }

        {
            let mut g = self.inner.write().await;
            g.state = PlaybackStates::Playing;
        }
        self.media_controls
            .update_playback(true, true, effective_pos);
        if !is_local {
            self.send_play_start_async().await;
        }
        self.emit_snapshot().await;
        self.autoplay_notify.notify_one();
        Ok(())
    }

    pub async fn play(&self) -> Result<(), ControllerError> {
        if self.inner.read().await.queue.current_item().is_none() {
            return Ok(());
        }
        let (state, is_video) = {
            let g = self.inner.read().await;
            (g.state, g.is_video)
        };
        if matches!(
            state,
            PlaybackStates::Ended
                | PlaybackStates::Completed
                | PlaybackStates::Stopped
                | PlaybackStates::None
        ) {
            return self.start_current_item().await;
        }
        if !is_video {
            self.backend
                .play()
                .await
                .map_err(|e| ControllerError::Playback(e.to_string()))?;
        }
        let needs_play_start = state != PlaybackStates::Playing;
        let pos = {
            let mut g = self.inner.write().await;
            g.state = PlaybackStates::Playing;
            let pos = g.position_ms;
            if g.active_play_started_ms.is_none() {
                g.active_play_started_ms = Some(pos);
            }
            if let Some(c) = g.queue.current_item_mut() {
                c.transition_state(MediaItemState::Playing);
            }
            pos
        };
        self.media_controls.update_playback(true, true, pos);
        if needs_play_start {
            self.send_play_start_async().await;
        }
        self.emit_snapshot().await;
        Ok(())
    }

    pub async fn pause(&self) -> Result<(), ControllerError> {
        let is_video = self.inner.read().await.is_video;
        if !is_video {
            self.backend
                .pause()
                .await
                .map_err(|e| ControllerError::Playback(e.to_string()))?;
        }
        let (pos, has) = {
            let mut g = self.inner.write().await;
            g.state = PlaybackStates::Paused;
            if let Some(c) = g.queue.current_item_mut() {
                c.transition_state(MediaItemState::Ready);
            }
            (g.position_ms, g.queue.current_item().is_some())
        };
        self.media_controls.update_playback(false, has, pos);
        self.send_play_end_async(PlayActivityEndReasonType::Paused)
            .await;
        self.emit_snapshot().await;
        Ok(())
    }

    pub async fn sync_video_progress(&self, position_ms: u64, duration_ms: u64) {
        let tick = {
            let mut g = self.inner.write().await;
            if !g.is_video {
                return;
            }
            g.position_ms = position_ms;
            if duration_ms > 0 {
                g.duration_ms = duration_ms;
            }
            let d = g.duration_ms;
            let p = if d > 0 {
                (position_ms as f64 / d as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let track_id = g
                .queue
                .current_item()
                .map(|c| c.id.clone())
                .unwrap_or_default();
            PositionTick {
                position_ms,
                duration_ms: d,
                progress: p,
                track_id,
            }
        };
        let _ = self.position_tx.send(tick);
    }

    pub async fn sync_video_playing(&self, playing: bool) {
        let target_state = if playing {
            PlaybackStates::Playing
        } else {
            PlaybackStates::Paused
        };
        let changed = {
            let mut g = self.inner.write().await;
            if !g.is_video || g.state == target_state {
                None
            } else {
                g.state = target_state;
                if let Some(c) = g.queue.current_item_mut() {
                    c.transition_state(if playing {
                        MediaItemState::Playing
                    } else {
                        MediaItemState::Ready
                    });
                }
                Some((g.position_ms, g.queue.current_item().is_some()))
            }
        };
        if let Some((pos, has)) = changed {
            self.media_controls.update_playback(playing, has, pos);
            self.emit_snapshot().await;
        }
    }

    pub async fn close_video(&self) {
        self.send_play_end_async(PlayActivityEndReasonType::Stopped)
            .await;
        {
            let mut g = self.inner.write().await;
            g.is_video = false;
            g.loading_video = false;
            g.video_url.clear();
            g.video_subtitles_json.clear();
            g.video_server = None;
            g.state = PlaybackStates::Paused;
            if let Some(c) = g.queue.current_item_mut() {
                c.transition_state(MediaItemState::Ready);
            }
        }
        self.emit_snapshot().await;
    }

    pub async fn report_video_ended(&self) {
        self.send_play_end_async(PlayActivityEndReasonType::NaturalEndOfTrack)
            .await;
        let outcome = {
            let mut g = self.inner.write().await;
            g.is_video = false;
            g.loading_video = false;
            g.video_url.clear();
            g.video_subtitles_json.clear();
            g.video_server = None;
            g.queue.advance_on_end()
        };
        match outcome {
            AdvanceOutcome::RepeatCurrent => {
                let _ = self.start_current_item().await;
            }
            AdvanceOutcome::MoveTo(_) => {
                let _ = self.start_current_item().await;
            }
            AdvanceOutcome::NeedAutoplay => {
                if self.populate_autoplay_tracks().await {
                    let next_outcome = {
                        let mut g = self.inner.write().await;
                        g.queue.advance()
                    };
                    if let AdvanceOutcome::MoveTo(_) = next_outcome {
                        let _ = self.start_current_item().await;
                        return;
                    }
                }
                self.inner.write().await.state = PlaybackStates::Ended;
                self.emit_snapshot().await;
            }
            _ => {
                self.inner.write().await.state = PlaybackStates::Ended;
                self.emit_snapshot().await;
            }
        }
    }

    pub async fn stop(&self) -> Result<(), ControllerError> {
        self.send_play_end_async(PlayActivityEndReasonType::Stopped)
            .await;
        self.backend
            .stop()
            .await
            .map_err(|e| ControllerError::Playback(e.to_string()))?;
        {
            let mut g = self.inner.write().await;
            g.state = PlaybackStates::Stopped;
            g.position_ms = 0;
            g.timed_metadata = None;
            g.is_video = false;
            g.loading_video = false;
            g.video_url.clear();
            g.video_subtitles_json.clear();
            g.video_server = None;
        }
        self.media_controls.update_playback(false, false, 0);
        self.emit_snapshot().await;
        Ok(())
    }

    pub async fn toggle_play(&self) -> Result<(), ControllerError> {
        let is_playing = self.inner.read().await.state == PlaybackStates::Playing;
        if is_playing {
            self.pause().await
        } else {
            self.play().await
        }
    }

    pub async fn next(&self) -> Result<(), ControllerError> {
        self.send_play_end_async(PlayActivityEndReasonType::TrackSkipped)
            .await;
        let outcome = {
            let mut g = self.inner.write().await;
            g.pending_resume_position_ms = None;
            g.queue.advance()
        };
        match outcome {
            AdvanceOutcome::MoveTo(_) => self.start_current_item().await,
            AdvanceOutcome::NeedAutoplay => {
                if self.populate_autoplay_tracks().await {
                    let next_out = self.inner.write().await.queue.advance();
                    if let AdvanceOutcome::MoveTo(_) = next_out {
                        return self.start_current_item().await;
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub async fn previous(&self) -> Result<(), ControllerError> {
        let pos = self.inner.read().await.position_ms;
        if pos > 3000 {
            return self.seek_ms(0).await;
        }
        self.send_play_end_async(PlayActivityEndReasonType::TrackSkipped)
            .await;
        let prev_idx = {
            let mut g = self.inner.write().await;
            g.pending_resume_position_ms = None;
            g.queue.previous()
        };
        if prev_idx.is_some() {
            self.start_current_item().await
        } else {
            Ok(())
        }
    }

    pub async fn seek_ms(&self, position_ms: u64) -> Result<(), ControllerError> {
        let (clamped_ms, had_active, is_video, is_stopped) = {
            let g = self.inner.read().await;
            let d = g.duration_ms;
            let clamped = if d > 0 {
                position_ms.min(d)
            } else {
                position_ms
            };
            (
                clamped,
                g.active_play_started_ms.is_some(),
                g.is_video,
                matches!(g.state, PlaybackStates::Stopped | PlaybackStates::None),
            )
        };
        if had_active {
            self.send_play_end_async(PlayActivityEndReasonType::ScrubBegin)
                .await;
        }
        if !is_video && !is_stopped {
            self.backend
                .seek(clamped_ms)
                .await
                .map_err(|e| ControllerError::Playback(e.to_string()))?;
        }
        let (dur, progress, is_playing, track_id) = {
            let mut g = self.inner.write().await;
            g.position_ms = clamped_ms;
            if is_stopped {
                g.pending_resume_position_ms = (clamped_ms > 0).then_some(clamped_ms);
            }
            if g.is_video {
                g.video_seek_seq = g.video_seek_seq.wrapping_add(1);
                g.video_seek_ms = clamped_ms;
            }
            let is_playing = g.state == PlaybackStates::Playing;
            if is_playing {
                g.active_play_started_ms = Some(clamped_ms);
            }
            let d = g.duration_ms;
            let p = if d > 0 {
                (clamped_ms as f64 / d as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let track_id = g
                .queue
                .current_item()
                .map(|c| c.id.clone())
                .unwrap_or_default();
            (d, p, is_playing, track_id)
        };
        if is_playing && had_active {
            self.send_play_start_async().await;
        }
        let _ = self.position_tx.send(PositionTick {
            position_ms: clamped_ms,
            duration_ms: dur,
            progress,
            track_id,
        });
        self.emit_snapshot().await;
        Ok(())
    }

    pub async fn set_volume(&self, volume: f32) -> Result<(), ControllerError> {
        let clamped = volume.clamp(0.0, 1.0);
        {
            let mut g = self.inner.write().await;
            g.volume = clamped;
            if clamped > 0.0 {
                g.muted = false;
                g.saved_volume = clamped;
            }
        }
        let eff = if self.inner.read().await.muted {
            0.0
        } else {
            clamped
        };
        self.backend
            .set_volume(eff)
            .await
            .map_err(|e| ControllerError::Playback(e.to_string()))?;
        self.emit_snapshot().await;
        Ok(())
    }

    pub async fn toggle_mute(&self) -> Result<(), ControllerError> {
        let effective = {
            let mut g = self.inner.write().await;
            g.muted = !g.muted;
            if g.muted {
                if g.volume > 0.0 {
                    g.saved_volume = g.volume;
                }
                0.0
            } else {
                let restore = if g.saved_volume > 0.0 {
                    g.saved_volume
                } else {
                    0.8
                };
                g.volume = restore;
                restore
            }
        };
        self.backend
            .set_volume(effective)
            .await
            .map_err(|e| ControllerError::Playback(e.to_string()))?;
        self.emit_snapshot().await;
        Ok(())
    }

    pub async fn toggle_shuffle(&self) {
        let mode = {
            let mut g = self.inner.write().await;
            let next = if g.queue.shuffle_mode == PlayerShuffleMode::On {
                PlayerShuffleMode::Off
            } else {
                PlayerShuffleMode::On
            };
            g.queue.set_shuffle_mode(next);
            next
        };
        self.clear_prepared_next().await;
        self.instance
            .emit(MusicKitEvent::ShuffleModeDidChange(mode));
        self.emit_snapshot().await;
    }

    pub async fn cycle_repeat(&self) {
        let mode = {
            let mut g = self.inner.write().await;
            let next = match g.queue.repeat_mode {
                PlayerRepeatMode::Off | PlayerRepeatMode::Unknown => PlayerRepeatMode::All,
                PlayerRepeatMode::All => PlayerRepeatMode::One,
                PlayerRepeatMode::One => PlayerRepeatMode::Off,
            };
            g.queue.set_repeat_mode(next);
            next
        };
        self.clear_prepared_next().await;
        self.instance.emit(MusicKitEvent::RepeatModeDidChange(mode));
        self.emit_snapshot().await;
    }

    pub async fn toggle_autoplay(&self) {
        let (enabled, len) = {
            let mut g = self.inner.write().await;
            g.queue.autoplay_enabled = !g.queue.autoplay_enabled;
            if !g.queue.autoplay_enabled {
                g.queue.clear_autoplay_upcoming();
            }
            (g.queue.autoplay_enabled, g.queue.items.len())
        };
        if !enabled {
            self.clear_prepared_next().await;
        }
        self.instance
            .emit(MusicKitEvent::AutoplayModeDidChange(enabled));
        if !enabled {
            self.instance
                .emit(MusicKitEvent::QueueItemsDidChange { len });
        }
        self.emit_snapshot().await;
        if enabled {
            self.autoplay_notify.notify_one();
        }
    }

    pub async fn play_queue_index(&self, index: usize) -> Result<(), ControllerError> {
        let valid = {
            let mut g = self.inner.write().await;
            if index < g.queue.items.len() {
                g.pending_resume_position_ms = None;
                g.queue.record_current_in_history();
                g.queue.current_index = Some(index);
                true
            } else {
                false
            }
        };
        if valid {
            self.start_current_item().await
        } else {
            Ok(())
        }
    }

    pub async fn remove_queue_item(&self, index: usize) {
        let (removed, was_current) = {
            let mut g = self.inner.write().await;
            let is_cur = g.queue.current_index == Some(index);
            let ok = g.queue.remove_item(index);
            (ok, is_cur)
        };
        if removed {
            self.clear_prepared_next().await;
            let len = self.inner.read().await.queue.items.len();
            self.instance
                .emit(MusicKitEvent::QueueItemsDidChange { len });
            if was_current && len > 0 {
                let _ = self.start_current_item().await;
            } else {
                self.emit_snapshot().await;
            }
        }
    }

    /// Removes several entries in one pass so every index is resolved against the
    /// queue as it was before the selection, not against async single-item removals.
    pub async fn remove_queue_items(&self, indices: &[usize]) {
        let mut sorted: Vec<usize> = indices.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        if sorted.is_empty() {
            return;
        }
        let (removed, was_current, len) = {
            let mut g = self.inner.write().await;
            let was_current = g
                .queue
                .current_index
                .is_some_and(|cur| sorted.contains(&cur));
            let mut removed = false;
            for &index in sorted.iter().rev() {
                removed |= g.queue.remove_item(index);
            }
            (removed, was_current, g.queue.items.len())
        };
        if !removed {
            return;
        }
        self.clear_prepared_next().await;
        self.instance
            .emit(MusicKitEvent::QueueItemsDidChange { len });
        if was_current && len > 0 {
            let _ = self.start_current_item().await;
        } else {
            self.emit_snapshot().await;
        }
    }

    /// Moves a block of entries so it starts at `slot`, a boundary in the original
    /// queue order. See [`QueueManager::move_items`].
    pub async fn move_queue_items(&self, indices: &[usize], slot: usize) {
        let moved = self.inner.write().await.queue.move_items(indices, slot);
        if moved {
            self.clear_prepared_next().await;
            let len = self.inner.read().await.queue.items.len();
            self.instance
                .emit(MusicKitEvent::QueueItemsDidChange { len });
            self.emit_snapshot().await;
        }
    }

    pub async fn clear_upcoming_queue(&self) {
        let should_notify = {
            let mut g = self.inner.write().await;
            g.queue.clear_upcoming();
            g.queue.autoplay_enabled
        };
        self.clear_prepared_next().await;
        let len = self.inner.read().await.queue.items.len();
        self.instance
            .emit(MusicKitEvent::QueueItemsDidChange { len });
        self.emit_snapshot().await;
        if should_notify {
            self.autoplay_notify.notify_one();
        }
    }

    pub async fn clear_history(&self) {
        self.inner.write().await.queue.clear_history();
        self.emit_snapshot().await;
    }

    async fn maybe_populate_autoplay_ahead(&self) {
        let should_populate = {
            let g = self.inner.read().await;
            if !g.queue.autoplay_enabled
                || matches!(
                    g.queue.repeat_mode,
                    PlayerRepeatMode::One | PlayerRepeatMode::All
                )
            {
                false
            } else if let (Some(idx), Some(cur)) = (g.queue.current_index, g.queue.current_item()) {
                !(cur.is_live || cur.kind == "stations")
                    && !g.queue.items[idx + 1..].iter().any(|it| it.is_autoplay)
            } else {
                false
            }
        };
        if should_populate {
            let _ = self.populate_autoplay_tracks().await;
        }
    }

    async fn populate_autoplay_tracks(&self) -> bool {
        if self
            .autoplay_inflight
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return false;
        }
        let res = self.populate_autoplay_tracks_inner().await;
        self.autoplay_inflight.store(false, Ordering::SeqCst);
        res
    }

    async fn populate_autoplay_tracks_inner(&self) -> bool {
        let (station_id, seeds, lang, authed) = {
            let g = self.inner.read().await;
            (
                g.queue.continuous_station_id.clone(),
                g.queue.seedable_autoplay_items(),
                g.locale_lang.clone(),
                self.client.has_user_token().await,
            )
        };
        if !authed || seeds.is_empty() {
            return false;
        }
        let allow_explicit = self.allow_explicit_content();
        if let Some(sid) = station_id {
            match endpoints::fetch_station_next_tracks(&self.client, &lang, &sid).await {
                Ok(tracks) if !tracks.is_empty() => {
                    let items: Vec<MediaItem> = tracks
                        .iter()
                        .map(|t| MediaItem::from_track_item(t, None))
                        .filter(|it| allow_explicit || !it.is_explicit)
                        .collect();
                    if !items.is_empty() {
                        self.inner
                            .write()
                            .await
                            .queue
                            .append_autoplay_tracks(items, Some(sid));
                        let len = self.inner.read().await.queue.items.len();
                        self.instance
                            .emit(MusicKitEvent::QueueItemsDidChange { len });
                        self.emit_snapshot().await;
                        return true;
                    }
                }
                Ok(_) => {}
                Err(err) => {
                    tracing::warn!("fetch_station_next_tracks({sid}) failed: {err}");
                }
            }
        }
        match endpoints::create_continuous_station(&self.client, &lang, &seeds).await {
            Ok((new_sid, mut tracks)) => {
                if tracks.is_empty()
                    && let Some(ref st_id) = new_sid
                {
                    match endpoints::fetch_station_next_tracks(&self.client, &lang, st_id).await {
                        Ok(next_tracks) => tracks = next_tracks,
                        Err(err) => {
                            tracing::warn!(
                                "autoplay fallback fetch_station_next_tracks({st_id}) failed: {err}"
                            );
                        }
                    }
                }
                if !tracks.is_empty() {
                    let items: Vec<MediaItem> = tracks
                        .iter()
                        .map(|t| MediaItem::from_track_item(t, None))
                        .filter(|it| allow_explicit || !it.is_explicit)
                        .collect();
                    if !items.is_empty() {
                        self.inner
                            .write()
                            .await
                            .queue
                            .append_autoplay_tracks(items, new_sid);
                        let len = self.inner.read().await.queue.items.len();
                        self.instance
                            .emit(MusicKitEvent::QueueItemsDidChange { len });
                        self.emit_snapshot().await;
                        return true;
                    }
                }
                tracing::warn!(
                    "create_continuous_station returned 0 tracks for {} seeds",
                    seeds.len()
                );
            }
            Err(err) => {
                tracing::warn!("create_continuous_station failed: {err}");
            }
        }
        false
    }

    pub fn set_listening_history_enabled(&self, enabled: bool) {
        self.listening_history_enabled
            .store(enabled, Ordering::Relaxed);
    }

    pub fn set_allow_explicit_content(&self, enabled: bool) {
        self.allow_explicit_content
            .store(enabled, Ordering::Relaxed);
    }

    pub fn allow_explicit_content(&self) -> bool {
        self.allow_explicit_content.load(Ordering::Relaxed)
    }

    pub fn offline_storage(&self) -> &Arc<OfflineStorageManager> {
        &self.offline
    }

    pub fn set_song_cache_config(&self, enabled: bool, max_bytes: u64) {
        self.offline.set_cache_config(enabled, max_bytes);
    }

    pub fn clear_song_cache(&self) {
        self.offline.clear_temp_cache();
    }

    pub fn remove_offline_download(&self, track_id: &str) -> bool {
        self.offline.remove_offline_download(track_id)
    }

    pub fn clear_all_offline_downloads(&self) {
        self.offline.clear_all_offline_downloads();
    }

    pub fn list_downloaded_tracks(&self) -> Vec<TrackItem> {
        self.offline.list_downloaded_tracks()
    }

    pub fn offline_storage_stats(&self) -> OfflineStorageStats {
        self.offline.stats()
    }

    pub fn record_online_checkin(&self) {
        self.offline.record_online_checkin();
    }

    pub fn enforce_offline_lease(&self) -> usize {
        self.offline.enforce_offline_lease()
    }

    pub fn resume_pending_offline_redownloads(self: &Arc<Self>) {
        if !self.offline.has_pending_redownloads() {
            return;
        }
        if self
            .offline_redownload_inflight
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let ctrl = Arc::clone(self);
        tokio::spawn(async move {
            struct RedownloadGuard(Arc<MusicKitController>);
            impl Drop for RedownloadGuard {
                fn drop(&mut self) {
                    self.0
                        .offline_redownload_inflight
                        .store(false, Ordering::SeqCst);
                }
            }
            let _guard = RedownloadGuard(Arc::clone(&ctrl));

            if !ctrl
                .instance
                .storekit
                .authorization_status()
                .await
                .is_authorized()
            {
                return;
            }
            let pending = ctrl.offline.pending_redownloads();
            for (track, quality) in pending {
                if let Err(err) = ctrl
                    .download_track_for_offline_with_quality(track.clone(), Some(quality))
                    .await
                {
                    tracing::warn!("legacy offline re-download failed for {}: {err}", track.id);
                }
            }
        });
    }

    pub async fn download_track_for_offline(
        &self,
        track: TrackItem,
    ) -> Result<OfflineTrackRecord, ControllerError> {
        self.download_track_for_offline_with_quality(track, None)
            .await
    }

    pub async fn download_track_for_offline_with_quality(
        &self,
        track: TrackItem,
        quality_override: Option<AudioQuality>,
    ) -> Result<OfflineTrackRecord, ControllerError> {
        if track.is_unavailable {
            return Err(ControllerError::Playback("Track is unavailable".into()));
        }
        let canon = canonical_track_id(&track.id, &track.catalog_id);
        if canon.is_empty() {
            return Err(ControllerError::Playback(
                "Track has no valid identifier".into(),
            ));
        }
        if !self.offline.begin_download_task(&canon, &track) {
            return Err(ControllerError::Playback(
                "Download already in progress".into(),
            ));
        }
        struct DownloadTaskGuard<'a> {
            offline: &'a OfflineStorageManager,
            canon: String,
        }
        impl Drop for DownloadTaskGuard<'_> {
            fn drop(&mut self) {
                self.offline.finish_download_task(&self.canon);
            }
        }
        let _dl_guard = DownloadTaskGuard {
            offline: &self.offline,
            canon: canon.clone(),
        };

        self.download_track_for_offline_inner(&canon, track, quality_override)
            .await
    }

    async fn download_track_for_offline_inner(
        &self,
        canon: &str,
        track: TrackItem,
        quality_override: Option<AudioQuality>,
    ) -> Result<OfflineTrackRecord, ControllerError> {
        let (sf, lang, default_quality) = {
            let g = self.inner.read().await;
            (g.locale_sf.clone(), g.locale_lang.clone(), g.audio_quality)
        };
        let audio_quality = quality_override.unwrap_or(default_quality);
        let media_item = MediaItem::from_track_item(&track, None);
        if media_item.is_live
            || matches!(
                media_item.kind.as_str(),
                "music-videos" | "library-music-videos" | "uploaded-videos" | "stations"
            )
        {
            return Err(ControllerError::Playback(
                "Only songs can be downloaded for offline playback".into(),
            ));
        }

        let dev_tok = self.client.developer_token(false).await.ok();
        if let Some(ref dev) = dev_tok
            && self.instance.storekit.developer_token().await.is_empty()
        {
            self.instance
                .storekit
                .set_developer_token(dev.as_str())
                .await;
        }
        let is_auth = self
            .instance
            .storekit
            .authorization_status()
            .await
            .is_authorized();
        let has_sub = if !is_auth {
            false
        } else {
            self.instance
                .storekit
                .has_music_subscription()
                .await
                .unwrap_or(true)
        };
        let drm_ready = self.backend.has_drm_cdm();
        let opts = ResolverOptions::new_preview_or_stream(has_sub, drm_ready)
            .with_audio_quality(audio_quality);
        let resolved = self
            .resolver
            .resolve_asset(
                &media_item,
                &opts,
                &self.client,
                &self.instance.storekit,
                &lang,
            )
            .await?;

        self.offline.record_online_checkin();

        if resolved.is_preview {
            return Err(ControllerError::Playback(
                "Sign in with an active Apple Music subscription and Widevine CDM to download full songs for offline playback."
                    .into(),
            ));
        }

        let user_tok = self.instance.storekit.user_token().await;
        let eff_adam_id = resolved
            .resolved_adam_id
            .clone()
            .or_else(|| (!media_item.id.is_empty()).then(|| media_item.id.clone()));
        let eff_is_library = if resolved.resolved_adam_id.is_some() {
            resolved.resolved_is_library
        } else {
            media_item.is_library_item()
        };
        let meta = MediaMetadata {
            title: media_item.title.clone(),
            artist: media_item.artist_name.clone(),
            album: media_item.album_name.clone(),
            artwork_url: media_item.artwork_url_for(300, 300, 2.0),
            duration_ms: media_item.duration_ms,
            is_preview: false,
            audio_format: resolved.audio_format,
        };
        let load_source = LoadSource {
            url: resolved.url,
            metadata: meta,
            audio_quality,
            bearer_token: dev_tok,
            user_token: user_tok,
            key_server_url: resolved.key_server_url,
            widevine_cert_url: resolved.widevine_cert_url,
            fairplay_cert_url: resolved.fairplay_cert_url,
            adam_id: eff_adam_id,
            catalog_id: media_item.play_params.catalog_id.clone(),
            is_library: eff_is_library,
            loudness_db: None,
            preloaded_bytes: None,
            offline_segments: None,
        };

        self.offline
            .update_download_progress(canon, 0.35, "downloading");
        let package = self
            .backend
            .fetch_raw_offline_package(load_source)
            .await
            .map_err(|e| ControllerError::Playback(e.to_string()))?;

        self.offline
            .update_download_progress(canon, 0.85, "encrypting");
        let tid = track.id.clone();
        let cid = track.catalog_id.clone();
        let rec = self
            .offline
            .store_offline_download(track, audio_quality, &package)
            .map_err(ControllerError::Playback)?;

        let lyrics_id = if !cid.is_empty() {
            cid.as_str()
        } else {
            tid.as_str()
        };
        if !lyrics_id.is_empty()
            && let Ok(payload) =
                endpoints::fetch_song_lyrics(&self.client, &sf, &lang, lyrics_id).await
            && !payload.ttml.trim().is_empty()
        {
            let _ = self
                .offline
                .store_offline_lyrics(&tid, &cid, "ttml", "apple", &payload.ttml);
        }

        let art_url = media_item.artwork_url_for(600, 600, 1.0);
        if (art_url.starts_with("http://") || art_url.starts_with("https://"))
            && let Ok(resp) = self.client.http().get(&art_url).send().await
            && resp.status().is_success()
        {
            let ext = resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(|ct| {
                    let lower = ct.to_ascii_lowercase();
                    if lower.contains("webp") {
                        "webp"
                    } else if lower.contains("png") {
                        "png"
                    } else {
                        "jpg"
                    }
                })
                .unwrap_or("jpg")
                .to_owned();
            if let Ok(bytes) = resp.bytes().await
                && !bytes.is_empty()
            {
                let _ = self.offline.store_offline_artwork(&tid, &cid, &bytes, &ext);
            }
        }


        let art_url = media_item.artwork_url_for(600, 600, 1.0);
        if (art_url.starts_with("http://") || art_url.starts_with("https://"))
            && let Ok(resp) = self.client.http().get(&art_url).send().await
            && resp.status().is_success()
        {
            let ext = resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(|ct| {
                    let lower = ct.to_ascii_lowercase();
                    if lower.contains("webp") {
                        "webp"
                    } else if lower.contains("png") {
                        "png"
                    } else {
                        "jpg"
                    }
                })
                .unwrap_or("jpg")
                .to_owned();
            if let Ok(bytes) = resp.bytes().await
                && !bytes.is_empty()
            {
                let _ = self
                    .offline
                    .store_offline_artwork(&tid, &cid, &bytes, &ext);
            }
        }

        Ok(rec)
    }

    pub fn listening_history_enabled(&self) -> bool {
        self.listening_history_enabled.load(Ordering::Relaxed)
    }

    pub async fn send_lyric_display(
        &self,
        lyric_id: &str,
        lyric_language: &str,
        display_type: &str,
        display_translation: bool,
        display_transliteration: bool,
        lyric_duration_ms: u64,
    ) {
        if !self.listening_history_enabled.load(Ordering::Relaxed) {
            return;
        }
        let dev = self.client.developer_token(false).await.unwrap_or_default();
        let ut = self
            .instance
            .storekit
            .user_token()
            .await
            .unwrap_or_default();
        if dev.is_empty() || ut.is_empty() {
            return;
        }
        let (sf, item_kind, media_dur) = {
            let g = self.inner.read().await;
            let (kind, dur) = g
                .queue
                .current_item()
                .map(|it| (it.kind.clone(), g.duration_ms.max(it.duration_ms)))
                .unwrap_or_else(|| ("song".into(), lyric_duration_ms));
            (g.locale_sf.clone(), kind, dur)
        };
        let record = PlayActivityRecord::new_lyric_display(
            lyric_id,
            &item_kind,
            media_dur,
            lyric_duration_ms,
            lyric_language,
            display_type,
            display_translation,
            display_transliteration,
            &sf,
            &dev,
            &ut,
        );
        let activity = self.activity.clone();
        tokio::spawn(async move {
            if let Err(err) = activity.send(record).await {
                tracing::debug!("LYRIC_DISPLAY telemetry skipped: {err}");
            }
        });
    }

    async fn send_play_start_async(&self) {
        self.spawn_activity(PlayActivityEventType::PlayStart, None)
            .await;
    }

    async fn send_play_end_async(&self, reason: PlayActivityEndReasonType) {
        let has_active = self.inner.read().await.active_play_started_ms.is_some();
        if has_active {
            self.spawn_activity(PlayActivityEventType::PlayEnd, Some(reason))
                .await;
        }
    }

    async fn spawn_activity(
        &self,
        event_type: PlayActivityEventType,
        end_reason: Option<PlayActivityEndReasonType>,
    ) {
        if !self.listening_history_enabled.load(Ordering::Relaxed) {
            return;
        }
        let dev = self.client.developer_token(false).await.unwrap_or_default();
        let ut = self
            .instance
            .storekit
            .user_token()
            .await
            .unwrap_or_default();
        if dev.is_empty() || ut.is_empty() {
            return;
        }

        let record = {
            let mut g = self.inner.write().await;
            let Some(item) = g.queue.current_item().cloned() else {
                return;
            };
            let start_pos = g.active_play_started_ms.unwrap_or(0);
            let end_pos = g.position_ms;
            if event_type == PlayActivityEventType::PlayEnd {
                g.active_play_started_ms = None;
            }
            let mode = PlayModePayload {
                auto_play_mode: if g.queue.autoplay_enabled { 2 } else { 1 },
                repeat_play_mode: g.queue.repeat_mode as i32,
                shuffle_play_mode: g.queue.shuffle_mode as i32,
            };
            let container_id = item
                .container_id
                .as_deref()
                .or(g.queue.context_container_id.as_deref());
            PlayActivityRecord::new(
                event_type,
                &item.id,
                &item.kind,
                g.duration_ms.max(item.duration_ms),
                start_pos,
                end_pos,
                end_reason,
                &g.locale_sf,
                &dev,
                &ut,
                "now_playing",
                mode,
            )
            .with_catalog_id(item.play_params.catalog_id.as_deref())
            .with_container_id(container_id)
        };

        let activity = self.activity.clone();
        let client = Arc::clone(&self.client);
        tokio::spawn(async move {
            match activity.send(record).await {
                Ok(()) => {
                    client
                        .invalidate_cache_containing("/v1/me/recommendations")
                        .await;
                    client
                        .invalidate_cache_containing("/v1/me/recent/played")
                        .await;
                    client.invalidate_cache_containing("/v1/me/history").await;
                }
                Err(err) => {
                    tracing::warn!("PlayActivity telemetry failed: {err}");
                }
            }
        });
    }
}
