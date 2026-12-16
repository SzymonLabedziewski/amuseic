use super::decoders::{
    run_live_icy_decoder, run_next_track_decoder, run_passthrough_hls_decoder,
    run_streaming_hls_decoder, run_symphonia_decoder,
};
use super::device::AudioDeviceThread;
use super::probe::{DecodedAudioSummary, decode_audio_bytes_internal};
use super::ring::{RING_CAPACITY_FRAMES, RingSpaceGate, SpscFrameRing};
use super::segmented::{ActiveDecodeSource, SegmentedStreamState};
use super::shared::{SharedAudio, SingPipeState, state_to_u8, u8_to_state};
use super::sing_worker::spawn_sing_worker;
use crate::eq::{MuseicEqConfig, SharedEqEngine};
use crate::fairplay::{FairPlayCdmManager, FairPlayKeyProvider};
use crate::hls::{
    PreparedAudioStream, ResolvedVideoPlayback, decrypt_raw_hls_segment,
    fetch_playable_audio_with_drm, fetch_playable_video_with_cdm, fetch_raw_hls_segment,
    prepare_audio_stream_with_drm,
};
use crate::sing::{DEMUCS_SAMPLE_RATE, SharedSingEngine, SingModeEngine};
use crate::traits::{
    AudioFormat, AudioQuality, BackendState, BoxFuture, CrossfadeConfig, CrossfadeMode,
    CrossfadePlan, LoadSource, MediaMetadata, PlaybackBackend, PlaybackError, PlaybackEvent,
    RawAudioPackage, RawHlsSegment, SerializableHlsEncryption,
};
use crate::widevine_cdm::{WidevineCdmManager, default_wvd_config_path};
use amuseic_apple_auth::AppleMusicStore;
use reqwest::Client;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

fn take_cached_prepared_stream(
    cache: &mut Option<(String, PreparedAudioStream)>,
    key: &str,
) -> Option<PreparedAudioStream> {
    if cache.as_ref().is_some_and(|(stored, _)| stored == key) {
        cache.take().map(|(_, stream)| stream)
    } else {
        *cache = None;
        None
    }
}

/// Stable identity for the prepared-stream cache. Asset URLs carry per-resolve
/// signatures, so matching on the URL misses the stream prefetched seconds earlier.
fn prepared_stream_cache_key(source: &LoadSource) -> Option<String> {
    source
        .adam_id
        .as_deref()
        .filter(|s| !s.is_empty())
        .or(source.catalog_id.as_deref().filter(|s| !s.is_empty()))
        .map(str::to_owned)
}

pub struct NativeHlsBackend {
    http: Client,
    shared: Arc<SharedAudio>,
    device: Mutex<Option<AudioDeviceThread>>,
    cdm: Arc<WidevineCdmManager>,
    fairplay: Arc<FairPlayCdmManager>,
    apple_store: Arc<AppleMusicStore>,
    prepared_stream_cache: Mutex<Option<(String, PreparedAudioStream)>>,
}

impl Drop for NativeHlsBackend {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::SeqCst);
        self.shared.sing_pipe_cv.notify_all();
        self.shared.sing_pipe_space_cv.notify_all();
        self.shared.ring_space.wake();
        self.shared.resume.notify_one();
    }
}

impl Default for NativeHlsBackend {
    fn default() -> Self {
        Self::new(Client::new())
    }
}

impl NativeHlsBackend {
    pub fn new(http: Client) -> Self {
        let cdm = Arc::new(WidevineCdmManager::new());
        let _ = cdm.auto_load_default();
        let sing = Arc::new(SingModeEngine::new());
        let (events, _) = broadcast::channel(256);
        let shared = Arc::new(SharedAudio {
            state: AtomicU8::new(state_to_u8(BackendState::Idle)),
            paused: AtomicBool::new(true),
            seeking: AtomicBool::new(false),
            decode_eof: AtomicBool::new(false),
            decoder_alive: AtomicBool::new(false),
            shutdown: AtomicBool::new(false),
            volume: AtomicU32::new(0.8f32.to_bits()),
            position_ms: AtomicU64::new(0),
            anchor_pos_ms: AtomicU64::new(0),
            played_frames: AtomicU64::new(0),
            duration_ms: AtomicU64::new(0),
            generation: AtomicU64::new(0),
            out_sample_rate: AtomicU32::new(48_000),
            src_sample_rate: AtomicU32::new(0),
            src_bit_depth: AtomicU32::new(0),
            rings: [
                SpscFrameRing::with_capacity(RING_CAPACITY_FRAMES),
                SpscFrameRing::with_capacity(RING_CAPACITY_FRAMES),
            ],
            active_ring_idx: AtomicUsize::new(0),
            ring_frames: AtomicUsize::new(0),
            ring_epoch: AtomicU64::new(1),
            sing_pipe: Mutex::new(SingPipeState {
                epoch: 1,
                pcm_44100: VecDeque::new(),
                eof: false,
            }),
            sing_pipe_cv: Condvar::new(),
            sing_pipe_space_cv: Condvar::new(),
            ring_space: RingSpaceGate::new(),
            resume: tokio::sync::Notify::new(),
            sing_epoch: AtomicU64::new(1),
            sing: Arc::clone(&sing),
            eq: SharedEqEngine::new(),
            events,
            current_source: Mutex::new(None),
            rt_handle: Mutex::new(None),
            current_format: Mutex::new(AudioFormat::Unknown),
            current_meta: Mutex::new(MediaMetadata::default()),
            seek_request_ms: Mutex::new(None),
            seek_seq: AtomicU64::new(0),
            headless_clock: AtomicBool::new(false),
            gapless_enabled: AtomicBool::new(true),
            crossfade_mode: AtomicU8::new(1),
            crossfade_manual_ms: AtomicU64::new(5000),
            next_ring_frames: AtomicUsize::new(0),
            next_ready: AtomicBool::new(false),
            next_decode_eof: AtomicBool::new(false),
            promoted_next_gen: AtomicU64::new(0),
            next_gen: AtomicU64::new(0),
            next_crossfade_ms: AtomicU64::new(0),
            next_crossfade_start_ms: AtomicU64::new(0),
            next_crossfade_curve: AtomicU8::new(0),
            active_crossfade_curve: AtomicU8::new(0),
            next_cf_out_exp: AtomicU32::new(1.0f32.to_bits()),
            next_cf_in_exp: AtomicU32::new(1.0f32.to_bits()),
            next_cf_in_fade_ratio: AtomicU32::new(1.0f32.to_bits()),
            next_cf_bass_swap: AtomicU32::new(0.0f32.to_bits()),
            next_cf_rel_gain: AtomicU32::new(1.0f32.to_bits()),
            active_cf_out_exp: AtomicU32::new(1.0f32.to_bits()),
            active_cf_in_exp: AtomicU32::new(1.0f32.to_bits()),
            active_cf_in_fade_ratio: AtomicU32::new(1.0f32.to_bits()),
            active_cf_bass_swap: AtomicU32::new(0.0f32.to_bits()),
            active_cf_rel_gain: AtomicU32::new(1.0f32.to_bits()),
            next_cf_lead_start_ms: AtomicU64::new(0),
            next_cf_lead_end_ms: AtomicU64::new(0),
            next_cf_lead_applied: AtomicBool::new(false),
            next_cf_follow_start_ms: AtomicU64::new(0),
            next_cf_follow_end_ms: AtomicU64::new(0),
            next_cf_follow_applied: AtomicBool::new(false),
            active_cf_lead_start_ms: AtomicU64::new(0),
            active_cf_lead_end_ms: AtomicU64::new(0),
            active_cf_lead_applied: AtomicBool::new(false),
            active_cf_follow_start_ms: AtomicU64::new(0),
            active_cf_follow_end_ms: AtomicU64::new(0),
            active_cf_follow_applied: AtomicBool::new(false),
            next_allow_tail_overlap: AtomicBool::new(false),
            next_duration_ms: AtomicU64::new(0),
            next_src_sample_rate: AtomicU32::new(0),
            next_src_bit_depth: AtomicU32::new(0),
            next_format: Mutex::new(AudioFormat::Unknown),
            next_meta: Mutex::new(MediaMetadata::default()),
            next_source: Mutex::new(None),
            crossfade_active: AtomicBool::new(false),
            crossfade_frame: AtomicU64::new(0),
            crossfade_total_frames: AtomicU64::new(0),
            next_elapsed_frames: AtomicU64::new(0),
            next_trimmed_frames: AtomicU64::new(0),
            next_intro_quiet: AtomicBool::new(false),
            natural_overlap: AtomicBool::new(false),
            transition_pending: AtomicBool::new(false),
            underrun_events: AtomicU64::new(0),
            sound_check_enabled: AtomicBool::new(false),
            passthrough_enabled: AtomicBool::new(
                std::env::var("AMUSEIC_DOLBY_PASSTHROUGH").is_ok_and(|v| v == "1"),
            ),
            passthrough_active: AtomicBool::new(false),
            current_loudness_db: AtomicU32::new(f32::NAN.to_bits()),
            next_loudness_db: AtomicU32::new(f32::NAN.to_bits()),
            sound_check_track_seq: AtomicU64::new(0),
            cast_tap: Arc::new(crate::cast::CastAudioTap::new(48_000)),
        });

        spawn_sing_worker(Arc::clone(&shared));

        let ticker_shared = Arc::clone(&shared);
        tokio::spawn(async move {
            let mut last_tick = Instant::now();
            let mut last_logged_underruns = 0u64;
            loop {
                if ticker_shared.paused.load(Ordering::Relaxed) {
                    ticker_shared.resume.notified().await;
                    last_tick = Instant::now();
                    if ticker_shared.shutdown.load(Ordering::Relaxed) {
                        return;
                    }
                    continue;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
                if ticker_shared.shutdown.load(Ordering::Relaxed) {
                    return;
                }
                let now = Instant::now();
                let dt_ms = now.duration_since(last_tick).as_millis() as u64;
                last_tick = now;

                if u8_to_state(ticker_shared.state.load(Ordering::Relaxed)) != BackendState::Playing
                    || ticker_shared.paused.load(Ordering::Relaxed)
                    || ticker_shared.seeking.load(Ordering::Relaxed)
                {
                    continue;
                }

                let cur_underruns = ticker_shared.underrun_events.load(Ordering::Relaxed);
                if cur_underruns != last_logged_underruns {
                    let delta = cur_underruns.saturating_sub(last_logged_underruns);
                    last_logged_underruns = cur_underruns;
                    eprintln!(
                        "[amuseic-audio] buffer underrun (+{} callbacks, total={}, ring_frames={}, sing={})",
                        delta,
                        cur_underruns,
                        ticker_shared.ring_frames.load(Ordering::Relaxed),
                        ticker_shared.sing.is_enabled()
                    );
                }

                if ticker_shared
                    .transition_pending
                    .swap(false, Ordering::SeqCst)
                {
                    ticker_shared.ring_space.wake();
                    if let (Ok(mut cf), Ok(nf)) = (
                        ticker_shared.current_format.lock(),
                        ticker_shared.next_format.lock(),
                    ) {
                        *cf = *nf;
                    }
                    if let (Ok(mut cm), Ok(nm)) = (
                        ticker_shared.current_meta.lock(),
                        ticker_shared.next_meta.lock(),
                    ) {
                        *cm = nm.clone();
                    }
                    if let (Ok(mut cs), Ok(mut ns)) = (
                        ticker_shared.current_source.lock(),
                        ticker_shared.next_source.lock(),
                    ) {
                        *cs = ns.take();
                    }
                    if let Ok(mut pipe) = ticker_shared.sing_pipe.lock() {
                        pipe.epoch = ticker_shared.sing_epoch.load(Ordering::SeqCst);
                        pipe.pcm_44100.clear();
                        pipe.eof = false;
                    }
                    let fmt = ticker_shared
                        .current_format
                        .lock()
                        .map(|f| *f)
                        .unwrap_or(AudioFormat::Unknown);
                    let next_dur = ticker_shared.duration_ms.load(Ordering::Relaxed);
                    let next_pos = ticker_shared.current_clock_ms();
                    let _ = ticker_shared.events.send(PlaybackEvent::NextTrackStarted {
                        format: fmt,
                        duration_ms: next_dur,
                        position_ms: next_pos,
                    });
                }

                let dur = ticker_shared.duration_ms.load(Ordering::Relaxed);
                let pos = if ticker_shared.headless_clock.load(Ordering::Relaxed) {
                    ticker_shared
                        .position_ms
                        .fetch_add(dt_ms, Ordering::Relaxed)
                        .saturating_add(dt_ms)
                } else {
                    let computed = ticker_shared.current_clock_ms();
                    ticker_shared.position_ms.store(computed, Ordering::Relaxed);
                    computed
                };
                let buf_empty = ticker_shared.ring_frames.load(Ordering::Acquire) == 0;
                let eof = ticker_shared.decode_eof.load(Ordering::Relaxed);

                // With a prepared gapless next, the audio callback promotes once the
                // current ring drains; ending on the clock alone forces a silent reload.
                let defer_for_promotion = dur > 0
                    && pos >= dur
                    && pos < dur.saturating_add(2000)
                    && !buf_empty
                    && ticker_shared.next_ready.load(Ordering::SeqCst)
                    && ticker_shared.gapless_enabled.load(Ordering::SeqCst);
                if ((eof && buf_empty && pos >= 300) || (dur > 0 && pos >= dur))
                    && !defer_for_promotion
                {
                    if dur > 0 {
                        ticker_shared.position_ms.store(dur, Ordering::Relaxed);
                    }
                    ticker_shared.paused.store(true, Ordering::Relaxed);
                    ticker_shared.set_state(BackendState::Ended);
                    let _ = ticker_shared.events.send(PlaybackEvent::TrackEnded);
                } else {
                    let _ = ticker_shared.events.send(PlaybackEvent::PositionUpdated {
                        position_ms: pos.min(if dur > 0 { dur } else { pos }),
                        duration_ms: dur,
                    });
                }
            }
        });

        let fairplay = Arc::new(FairPlayCdmManager::new());
        let store_path = default_wvd_config_path()
            .map(|p| p.with_file_name("apple_store.json"))
            .unwrap_or_else(|| std::path::PathBuf::from("apple_store.json"));
        let apple_store = Arc::new(AppleMusicStore::new(store_path));
        match apple_store.load_saved() {
            Ok(true) => {
                eprintln!(
                    "[amuseic-drm] loaded saved Apple Store session ({})",
                    apple_store.state_path().display()
                );
                fairplay.set_apple_store(Some(Arc::clone(&apple_store)));
            }
            Ok(false) => {
                eprintln!(
                    "[amuseic-drm] no saved Apple Store session at {}",
                    apple_store.state_path().display()
                );
            }
            Err(err) => {
                eprintln!(
                    "[amuseic-drm] failed to load Apple Store session ({}): {err}",
                    apple_store.state_path().display()
                );
            }
        }

        Self {
            http,
            shared,
            device: Mutex::new(None),
            cdm,
            fairplay,
            apple_store,
            prepared_stream_cache: Mutex::new(None),
        }
    }

    pub fn cdm(&self) -> &Arc<WidevineCdmManager> {
        &self.cdm
    }

    pub fn fairplay_cdm(&self) -> &Arc<FairPlayCdmManager> {
        &self.fairplay
    }

    pub fn apple_store(&self) -> &Arc<AppleMusicStore> {
        &self.apple_store
    }

    fn take_prepared_stream(&self, url: &str) -> Option<PreparedAudioStream> {
        let mut cache = self.prepared_stream_cache.lock().ok()?;
        take_cached_prepared_stream(&mut cache, url)
    }

    async fn resolve_store_playback_source(&self, mut source: LoadSource) -> LoadSource {
        let wants_store_manifest = source.audio_quality != AudioQuality::Aac;
        if wants_store_manifest && !source.metadata.is_preview && self.apple_store.is_signed_in() {
            let numeric_id = source
                .catalog_id
                .as_deref()
                .or(source.adam_id.as_deref())
                .map(str::trim)
                .filter(|s| !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit()))
                .map(str::to_owned);
            if let Some(track_id) = numeric_id {
                let store = Arc::clone(&self.apple_store);
                let tid = track_id.clone();
                match tokio::task::spawn_blocking(move || store.get_playback_hls_url(&tid)).await {
                    Ok(Ok(Some(store_url))) => {
                        eprintln!(
                            "[amuseic-drm] Store subDownload HLS URL acquired for track_id={track_id}"
                        );
                        source.url = store_url;
                    }
                    Ok(Ok(None)) => {
                        eprintln!(
                            "[amuseic-drm] Store subDownload returned no HLS URL for track_id={track_id}; using MusicKit URL"
                        );
                    }
                    Ok(Err(err)) => {
                        eprintln!(
                            "[amuseic-drm] Store subDownload failed for track_id={track_id} ({err}); using MusicKit URL"
                        );
                    }
                    Err(err) => {
                        eprintln!(
                            "[amuseic-drm] Store subDownload task panicked for track_id={track_id}: {err}"
                        );
                    }
                }
            }
        }
        source
    }

    /// Take the prefetched stream for an AAC source, or prepare it now.
    async fn prepared_stream_or_prepare(
        &self,
        source: &LoadSource,
    ) -> Result<PreparedAudioStream, PlaybackError> {
        if source.audio_quality == AudioQuality::Aac
            && let Some(key) = prepared_stream_cache_key(source)
            && let Some(stream) = self.take_prepared_stream(&key)
        {
            return Ok(stream);
        }
        prepare_audio_stream_with_drm(&self.http, source, &self.cdm, &self.fairplay).await
    }

    pub fn set_fairplay_provider(&self, provider: Option<Arc<dyn FairPlayKeyProvider>>) {
        self.fairplay.set_provider(provider);
    }

    pub fn sing_engine(&self) -> &SharedSingEngine {
        &self.shared.sing
    }

    pub fn cast_tap(&self) -> Arc<crate::cast::CastAudioTap> {
        Arc::clone(&self.shared.cast_tap)
    }

    /// Returns the currently loaded decrypted audio source for zero-transcode
    /// direct proxy casting (used when Sing Mode is off).
    pub fn current_cast_source(&self) -> Option<crate::cast::CastDirectSource> {
        let src = self.shared.current_source.lock().ok()?.clone()?;
        let fmt = self
            .shared
            .current_format
            .lock()
            .map(|f| *f)
            .unwrap_or(AudioFormat::Unknown);
        match src {
            ActiveDecodeSource::Progressive(bytes) => {
                let (content_type, ext) = match fmt {
                    AudioFormat::Mp3 => ("audio/mpeg", "mp3"),
                    AudioFormat::Flac => ("audio/flac", "flac"),
                    AudioFormat::Pcm => ("audio/wav", "wav"),
                    _ => ("audio/mp4", "m4a"),
                };
                Some(crate::cast::CastDirectSource::Progressive {
                    bytes,
                    content_type,
                    ext,
                })
            }
            ActiveDecodeSource::Segmented(seg) => Some(crate::cast::CastDirectSource::Hls(
                seg as Arc<dyn crate::cast::CastHlsSource>,
            )),
            ActiveDecodeSource::LiveIcy {
                url, content_type, ..
            } => Some(crate::cast::CastDirectSource::DirectUrl {
                url,
                content_type,
                is_live: true,
            }),
        }
    }

    pub fn register_sing_model_path(&self, path: &std::path::Path) -> Result<(), PlaybackError> {
        self.shared.sing.register_model_path(path)
    }

    pub fn load_sing_model(&self, path: &std::path::Path) -> Result<(), PlaybackError> {
        self.shared.sing.load_model(path)
    }

    pub fn set_sing_enabled(&self, enabled: bool) {
        let was_enabled = self.shared.sing.is_enabled();
        if was_enabled == enabled {
            return;
        }
        self.shared.sing.set_enabled(enabled);
        self.shared.ring_space.wake();
        if enabled && !self.shared.sing.is_enabled() {
            return;
        }

        let new_epoch = self
            .shared
            .sing_epoch
            .fetch_add(1, Ordering::SeqCst)
            .wrapping_add(1);
        if let Ok(mut pipe) = self.shared.sing_pipe.lock() {
            pipe.epoch = new_epoch;
            pipe.pcm_44100.clear();
            pipe.eof = false;
        }
        self.shared.sing_pipe_cv.notify_all();
        self.shared.sing_pipe_space_cv.notify_all();

        let dur = self.shared.duration_ms.load(Ordering::Relaxed);
        let active_src = self
            .shared
            .current_source
            .lock()
            .ok()
            .and_then(|g| g.clone());
        let st = u8_to_state(self.shared.state.load(Ordering::Relaxed));
        if dur > 0
            && active_src.is_some()
            && matches!(
                st,
                BackendState::Playing | BackendState::Paused | BackendState::Ready
            )
        {
            let cur_ms = self.shared.current_clock_ms().min(dur);
            self.shared.seeking.store(true, Ordering::SeqCst);
            self.shared.seek_seq.fetch_add(1, Ordering::SeqCst);
            self.shared.clear_samples();
            self.shared.reset_clock(cur_ms);
            if !self.shared.decoder_alive.load(Ordering::SeqCst) {
                if let (Some(src), Some(rh)) = (
                    active_src,
                    self.shared.rt_handle.lock().ok().and_then(|g| g.clone()),
                ) {
                    let next_gen = self
                        .shared
                        .generation
                        .fetch_add(1, Ordering::SeqCst)
                        .wrapping_add(1);
                    self.shared.decode_eof.store(false, Ordering::SeqCst);
                    self.spawn_decode_loop(src, next_gen, cur_ms, rh);
                }
            } else if let Ok(mut sr) = self.shared.seek_request_ms.lock() {
                *sr = Some(cur_ms);
            }
        }
    }

    pub fn clear_sing_model(&self) {
        self.shared.sing.clear_model();
    }

    pub fn set_sing_backend_mode(&self, mode: crate::sing::SingBackendMode) {
        self.shared.sing.set_backend_mode(mode);
    }

    pub fn set_sing_model_kind(&self, kind: crate::sing::SingModelKind) {
        self.shared.sing.set_model_kind(kind);
    }

    pub fn set_vocal_level(&self, level: f32) {
        self.shared.sing.set_vocal_level(level);
    }

    fn ensure_device_for_rate(&self, desired_rate: u32) -> u32 {
        if let Ok(mut guard) = self.device.lock() {
            let need_respawn = guard
                .as_ref()
                .is_some_and(|d| !d.available && !d.explicit_headless);
            if need_respawn {
                *guard = None;
            }
            if let Some(d) = guard.as_mut() {
                if desired_rate >= 44_100 {
                    return d.set_sample_rate(desired_rate);
                }
                return d.ensure_active();
            }
            let spawned = AudioDeviceThread::spawn(Arc::clone(&self.shared), desired_rate);
            let sr = spawned.sample_rate;
            *guard = Some(spawned);
            return sr;
        }
        48_000
    }

    fn spawn_decode_loop(
        &self,
        source: ActiveDecodeSource,
        gen_id: u64,
        start_ms: u64,
        rt_handle: tokio::runtime::Handle,
    ) {
        let shared = Arc::clone(&self.shared);
        let out_rate = shared.out_sample_rate.load(Ordering::Relaxed).max(8_000);
        shared.promoted_next_gen.store(0, Ordering::SeqCst);
        shared.decoder_alive.store(true, Ordering::SeqCst);
        std::thread::Builder::new()
            .name(format!("amuseic-decode-{gen_id}"))
            .spawn(move || {
                match source {
                    ActiveDecodeSource::Progressive(bytes) => {
                        run_symphonia_decoder(
                            Arc::clone(&shared),
                            bytes,
                            gen_id,
                            out_rate,
                            start_ms,
                        );
                    }
                    ActiveDecodeSource::Segmented(stream) => {
                        let handled = shared.passthrough_active.load(Ordering::SeqCst)
                            && run_passthrough_hls_decoder(
                                Arc::clone(&shared),
                                Arc::clone(&stream),
                                gen_id,
                                out_rate,
                                start_ms,
                                rt_handle.clone(),
                            );
                        if !handled {
                            run_streaming_hls_decoder(
                                Arc::clone(&shared),
                                stream,
                                gen_id,
                                out_rate,
                                start_ms,
                                rt_handle,
                            );
                        }
                    }
                    ActiveDecodeSource::LiveIcy {
                        url,
                        content_type,
                        http,
                    } => {
                        run_live_icy_decoder(
                            Arc::clone(&shared),
                            http,
                            url,
                            content_type,
                            gen_id,
                            out_rate,
                            rt_handle,
                        );
                    }
                }
                if shared.is_primary_gen_active(gen_id) {
                    shared.decoder_alive.store(false, Ordering::SeqCst);
                }
            })
            .ok();
    }

    fn spawn_next_decode_loop(
        &self,
        source: ActiveDecodeSource,
        active_gen: u64,
        next_gen: u64,
        rt_handle: tokio::runtime::Handle,
    ) {
        let shared = Arc::clone(&self.shared);
        let out_rate = shared.out_sample_rate.load(Ordering::Relaxed).max(8_000);
        std::thread::Builder::new()
            .name(format!("amuseic-next-decode-{next_gen}"))
            .spawn(move || {
                run_next_track_decoder(shared, source, active_gen, next_gen, out_rate, rt_handle);
            })
            .ok();
    }
}

impl PlaybackBackend for NativeHlsBackend {
    fn load(&self, source: LoadSource) -> BoxFuture<'_, Result<(), PlaybackError>> {
        Box::pin(async move {
            let load_started = Instant::now();
            if source.offline_segments.is_none()
                && source.preloaded_bytes.is_none()
                && source.url.trim().is_empty()
            {
                return Err(PlaybackError::MissingSource);
            }
            let rt_handle = tokio::runtime::Handle::current();
            if let Ok(mut rh) = self.shared.rt_handle.lock() {
                *rh = Some(rt_handle.clone());
            }

            let load_gen = self
                .shared
                .generation
                .fetch_add(1, Ordering::SeqCst)
                .wrapping_add(1);
            self.shared.paused.store(true, Ordering::SeqCst);
            self.shared.seeking.store(false, Ordering::SeqCst);
            self.shared.decode_eof.store(false, Ordering::SeqCst);
            self.shared.clear_next_sync();
            self.shared.clear_samples();
            self.shared.reset_clock(0);
            let known_db = source
                .loudness_db
                .map(|v| v as f32)
                .filter(|v| v.is_finite())
                .unwrap_or(f32::NAN);
            self.shared
                .current_loudness_db
                .store(known_db.to_bits(), Ordering::SeqCst);
            self.shared
                .next_loudness_db
                .store(f32::NAN.to_bits(), Ordering::SeqCst);
            self.shared
                .sound_check_track_seq
                .fetch_add(1, Ordering::SeqCst);
            self.shared
                .duration_ms
                .store(source.metadata.duration_ms, Ordering::SeqCst);
            if let Ok(mut m) = self.shared.current_meta.lock() {
                *m = source.metadata.clone();
            }
            self.shared.set_state(BackendState::Loading);

            let offline_segments = source.offline_segments.clone();
            let (active_source, hls_fmt, summary, total_dur_ms) = if let Some(offline) =
                offline_segments
            {
                let total_duration_ms = offline.total_duration_ms();
                let format = offline.format();
                let seg_state = SegmentedStreamState::new_offline(offline);
                let seg0 = match seg_state.get_segment(0).await {
                    Ok(s) => s,
                    Err(e) => {
                        if self.shared.generation.load(Ordering::SeqCst) == load_gen {
                            self.shared.set_state(BackendState::Error);
                        }
                        return Err(e);
                    }
                };
                if self.shared.generation.load(Ordering::SeqCst) != load_gen {
                    return Err(PlaybackError::Io("playback load preempted".into()));
                }
                let mut probe_buf = Vec::with_capacity(seg_state.init_plain.len() + seg0.len());
                probe_buf.extend_from_slice(&seg_state.init_plain);
                probe_buf.extend_from_slice(&seg0);
                let summary = match tokio::task::spawn_blocking(move || {
                    decode_audio_bytes_internal(&probe_buf, true)
                })
                .await
                .map_err(|e| PlaybackError::Decode(e.to_string()))?
                {
                    Ok(v) => v,
                    Err(e) => {
                        if self.shared.generation.load(Ordering::SeqCst) == load_gen {
                            self.shared.set_state(BackendState::Error);
                        }
                        return Err(e);
                    }
                };
                let dur = if total_duration_ms > 0 {
                    total_duration_ms
                } else {
                    summary.duration_ms
                };
                (
                    ActiveDecodeSource::Segmented(seg_state),
                    format,
                    summary,
                    dur,
                )
            } else {
                let prepared_res = if let Some(bytes) = source.preloaded_bytes {
                    Ok(PreparedAudioStream::Progressive {
                        bytes,
                        format: source.metadata.audio_format,
                    })
                } else {
                    let effective_source = self.resolve_store_playback_source(source.clone()).await;
                    self.prepared_stream_or_prepare(&effective_source).await
                };
                let prepared = match prepared_res {
                    Ok(v) => v,
                    Err(e) => {
                        if self.shared.generation.load(Ordering::SeqCst) == load_gen {
                            self.shared.set_state(BackendState::Error);
                        }
                        return Err(e);
                    }
                };
                if self.shared.generation.load(Ordering::SeqCst) != load_gen {
                    return Err(PlaybackError::Io("playback load preempted".into()));
                }

                match prepared {
                    PreparedAudioStream::Progressive { bytes, format } => {
                        let arc_bytes = Arc::new(bytes);
                        let probe_bytes = Arc::clone(&arc_bytes);
                        let summary = match tokio::task::spawn_blocking(move || {
                            decode_audio_bytes_internal(&probe_bytes, true)
                        })
                        .await
                        .map_err(|e| PlaybackError::Decode(e.to_string()))?
                        {
                            Ok(v) => v,
                            Err(e) => {
                                if self.shared.generation.load(Ordering::SeqCst) == load_gen {
                                    self.shared.set_state(BackendState::Error);
                                }
                                return Err(e);
                            }
                        };
                        let dur = summary.duration_ms;
                        (
                            ActiveDecodeSource::Progressive(arc_bytes),
                            format,
                            summary,
                            dur,
                        )
                    }
                    PreparedAudioStream::SegmentedHls {
                        init_plain,
                        segments,
                        total_duration_ms,
                        format,
                        encryption,
                        bearer_token,
                        user_token,
                        media_playlist_url,
                        is_live,
                        prefetched_seg0,
                        fallback,
                    } => {
                        let seg_state = SegmentedStreamState::new(
                            self.http.clone(),
                            init_plain,
                            segments,
                            encryption,
                            bearer_token,
                            user_token,
                            media_playlist_url,
                            is_live,
                            prefetched_seg0,
                            fallback,
                        );
                        let seg0 = match seg_state.get_segment(0).await {
                            Ok(s) => s,
                            Err(e) => {
                                if self.shared.generation.load(Ordering::SeqCst) == load_gen {
                                    self.shared.set_state(BackendState::Error);
                                }
                                return Err(e);
                            }
                        };
                        if self.shared.generation.load(Ordering::SeqCst) != load_gen {
                            return Err(PlaybackError::Io("playback load preempted".into()));
                        }
                        let mut probe_buf =
                            Vec::with_capacity(seg_state.init_plain.len() + seg0.len());
                        probe_buf.extend_from_slice(&seg_state.init_plain);
                        probe_buf.extend_from_slice(&seg0);
                        let probe_started = Instant::now();
                        let probe_result = tokio::task::spawn_blocking(move || {
                            decode_audio_bytes_internal(&probe_buf, true)
                        })
                        .await
                        .map_err(|e| PlaybackError::Decode(e.to_string()))?;
                        eprintln!(
                            "[amuseic-latency] probe decode in {}ms",
                            probe_started.elapsed().as_millis()
                        );
                        let summary = match probe_result {
                            Ok(v) => v,
                            Err(e) => {
                                if self.shared.generation.load(Ordering::SeqCst) == load_gen {
                                    self.shared.set_state(BackendState::Error);
                                }
                                return Err(e);
                            }
                        };
                        let dur = if is_live {
                            0
                        } else if total_duration_ms > 0 {
                            total_duration_ms
                        } else {
                            summary.duration_ms
                        };
                        (
                            ActiveDecodeSource::Segmented(seg_state),
                            format,
                            summary,
                            dur,
                        )
                    }
                    PreparedAudioStream::LiveIcy {
                        stream_url,
                        content_type,
                        format,
                    } => {
                        let summary = DecodedAudioSummary {
                            sample_rate: 44_100,
                            bit_depth: 0,
                            channels: 2,
                            decoded_frames: 0,
                            duration_ms: 0,
                            format,
                        };
                        (
                            ActiveDecodeSource::LiveIcy {
                                url: stream_url,
                                content_type,
                                http: self.http.clone(),
                            },
                            format,
                            summary,
                            0,
                        )
                    }
                }
            };

            if self.shared.generation.load(Ordering::SeqCst) != load_gen {
                return Err(PlaybackError::Io("playback load preempted".into()));
            }

            let chosen_fmt = if hls_fmt != AudioFormat::Unknown {
                hls_fmt
            } else if source.metadata.audio_format != AudioFormat::Unknown {
                source.metadata.audio_format
            } else {
                summary.format
            };
            if let Ok(mut f) = self.shared.current_format.lock() {
                *f = chosen_fmt;
            }
            self.shared
                .src_sample_rate
                .store(summary.sample_rate, Ordering::Relaxed);
            self.shared
                .src_bit_depth
                .store(summary.bit_depth, Ordering::Relaxed);
            if total_dur_ms > 0 {
                self.shared
                    .duration_ms
                    .store(total_dur_ms, Ordering::SeqCst);
            }

            let pt_rate = if self.shared.passthrough_enabled.load(Ordering::SeqCst)
                && !self.shared.sing.is_enabled()
                && matches!(active_source, ActiveDecodeSource::Segmented(_))
            {
                match chosen_fmt {
                    AudioFormat::Atmos | AudioFormat::Ec3 => Some(192_000),
                    AudioFormat::Ac3 => Some(48_000),
                    _ => None,
                }
            } else {
                None
            };
            self.shared
                .passthrough_active
                .store(pt_rate.is_some(), Ordering::SeqCst);
            let target_hw_rate = if let Some(r) = pt_rate {
                r
            } else if self.shared.sing.is_enabled() {
                DEMUCS_SAMPLE_RATE
            } else {
                summary.sample_rate
            };
            self.ensure_device_for_rate(target_hw_rate);
            if let Ok(mut cs) = self.shared.current_source.lock() {
                *cs = Some(active_source.clone());
            }
            if self.shared.sing.is_enabled() && total_dur_ms > 0 {
                self.shared.seeking.store(true, Ordering::SeqCst);
            }
            self.spawn_decode_loop(active_source, load_gen, 0, rt_handle);

            let target_prebuffer_frames =
                (self.shared.out_sample_rate.load(Ordering::Relaxed) as usize) / 4;
            let prebuf_deadline = Instant::now() + Duration::from_millis(450);
            while Instant::now() < prebuf_deadline {
                if self.shared.generation.load(Ordering::SeqCst) != load_gen {
                    return Err(PlaybackError::Io("playback load preempted".into()));
                }
                let buffered = self.shared.ring_frames.load(Ordering::Acquire);
                let eof = self.shared.decode_eof.load(Ordering::Relaxed);
                if buffered >= target_prebuffer_frames || eof {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            if self.shared.generation.load(Ordering::SeqCst) != load_gen {
                return Err(PlaybackError::Io("playback load preempted".into()));
            }
            eprintln!(
                "[amuseic-latency] first audio ready in {}ms since load start",
                load_started.elapsed().as_millis()
            );
            self.shared.set_state(BackendState::Ready);
            let _ = self
                .shared
                .events
                .send(PlaybackEvent::FormatDetected(chosen_fmt));
            Ok(())
        })
    }

    fn play(&self) -> BoxFuture<'_, Result<(), PlaybackError>> {
        Box::pin(async move {
            self.ensure_device_for_rate(0);
            self.shared.paused.store(false, Ordering::SeqCst);
            self.shared.ring_space.wake();
            self.shared.resume.notify_one();
            self.shared.set_state(BackendState::Playing);
            Ok(())
        })
    }

    fn pause(&self) -> BoxFuture<'_, Result<(), PlaybackError>> {
        Box::pin(async move {
            self.shared.paused.store(true, Ordering::SeqCst);
            if !self.shared.headless_clock.load(Ordering::Relaxed) {
                let exact = self.shared.current_clock_ms();
                self.shared.reset_clock(exact);
            }
            self.shared.set_state(BackendState::Paused);
            Ok(())
        })
    }

    fn stop(&self) -> BoxFuture<'_, Result<(), PlaybackError>> {
        Box::pin(async move {
            self.shared.generation.fetch_add(1, Ordering::SeqCst);
            self.shared.decoder_alive.store(false, Ordering::SeqCst);
            self.shared.paused.store(true, Ordering::SeqCst);
            self.shared.seeking.store(false, Ordering::SeqCst);
            self.shared.clear_next_sync();
            if let Ok(mut src) = self.shared.current_source.lock() {
                *src = None;
            }
            self.shared.clear_samples();
            self.shared.reset_clock(0);
            self.shared
                .current_loudness_db
                .store(f32::NAN.to_bits(), Ordering::SeqCst);
            self.shared
                .next_loudness_db
                .store(f32::NAN.to_bits(), Ordering::SeqCst);
            self.shared
                .sound_check_track_seq
                .fetch_add(1, Ordering::SeqCst);
            self.shared.set_state(BackendState::Stopped);
            Ok(())
        })
    }

    fn seek(&self, position_ms: u64) -> BoxFuture<'_, Result<(), PlaybackError>> {
        Box::pin(async move {
            let dur = self.shared.duration_ms.load(Ordering::Relaxed);
            let clamped = if dur > 0 {
                position_ms.min(dur)
            } else {
                position_ms
            };
            self.shared.seeking.store(true, Ordering::SeqCst);
            self.shared.seek_seq.fetch_add(1, Ordering::SeqCst);
            if let Ok(src) = self.shared.current_source.lock()
                && let Some(ActiveDecodeSource::Segmented(state)) = src.as_ref()
            {
                state.abort_capture();
            }
            self.shared.crossfade_active.store(false, Ordering::SeqCst);
            self.shared.crossfade_frame.store(0, Ordering::SeqCst);
            self.shared.clear_samples();
            self.shared.reset_clock(clamped);

            if !self.shared.decoder_alive.load(Ordering::SeqCst) {
                let src = self
                    .shared
                    .current_source
                    .lock()
                    .ok()
                    .and_then(|g| g.clone());
                let rh = self
                    .shared
                    .rt_handle
                    .lock()
                    .ok()
                    .and_then(|g| g.clone())
                    .unwrap_or_else(tokio::runtime::Handle::current);
                if let Some(active) = src {
                    let next_gen = self
                        .shared
                        .generation
                        .fetch_add(1, Ordering::SeqCst)
                        .wrapping_add(1);
                    self.shared.decode_eof.store(false, Ordering::SeqCst);
                    self.shared.clear_samples();
                    self.spawn_decode_loop(active, next_gen, clamped, rh);
                }
            } else if let Ok(mut sr) = self.shared.seek_request_ms.lock() {
                *sr = Some(clamped);
            }

            let _ = self.shared.events.send(PlaybackEvent::PositionUpdated {
                position_ms: clamped,
                duration_ms: dur,
            });
            Ok(())
        })
    }

    fn set_volume(&self, volume: f32) -> BoxFuture<'_, Result<(), PlaybackError>> {
        Box::pin(async move {
            let v = volume.clamp(0.0, 1.0);
            self.shared.volume.store(v.to_bits(), Ordering::SeqCst);
            Ok(())
        })
    }

    fn state(&self) -> BackendState {
        u8_to_state(self.shared.state.load(Ordering::Relaxed))
    }

    fn position_ms(&self) -> u64 {
        self.shared.position_ms.load(Ordering::Relaxed)
    }

    fn duration_ms(&self) -> u64 {
        self.shared.duration_ms.load(Ordering::Relaxed)
    }

    fn current_format(&self) -> AudioFormat {
        self.shared
            .current_format
            .lock()
            .map(|f| *f)
            .unwrap_or(AudioFormat::Unknown)
    }

    fn sample_rate_hz(&self) -> u32 {
        self.shared.src_sample_rate.load(Ordering::Relaxed)
    }

    fn bit_depth(&self) -> u32 {
        self.shared.src_bit_depth.load(Ordering::Relaxed)
    }

    fn has_drm_cdm(&self) -> bool {
        self.cdm.is_loaded() || self.fairplay.is_loaded()
    }

    fn prepare_video(
        &self,
        source: LoadSource,
    ) -> BoxFuture<'_, Result<ResolvedVideoPlayback, PlaybackError>> {
        Box::pin(async move { fetch_playable_video_with_cdm(&self.http, &source, &self.cdm).await })
    }

    fn subscribe(&self) -> broadcast::Receiver<PlaybackEvent> {
        self.shared.events.subscribe()
    }

    fn clear_next(&self) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            self.shared.clear_next_sync();
        })
    }

    fn set_crossfade_config(&self, config: CrossfadeConfig) {
        self.shared
            .gapless_enabled
            .store(config.gapless, Ordering::SeqCst);
        let mode_u8 = match config.mode {
            CrossfadeMode::Off => 0,
            CrossfadeMode::Automatic => 1,
            CrossfadeMode::Manual => 2,
        };
        self.shared.crossfade_mode.store(mode_u8, Ordering::SeqCst);
        self.shared.crossfade_manual_ms.store(
            config.manual_duration_ms.clamp(1000, 12000),
            Ordering::SeqCst,
        );
    }

    fn set_eq_config(&self, config: MuseicEqConfig) {
        self.shared.eq.set_config(config);
    }

    fn set_sound_check(&self, enabled: bool) {
        self.shared
            .sound_check_enabled
            .store(enabled, Ordering::SeqCst);
    }

    fn set_dolby_passthrough(&self, enabled: bool) {
        self.shared
            .passthrough_enabled
            .store(enabled, Ordering::SeqCst);
    }

    fn set_current_loudness_db(&self, loudness_db: Option<f64>) {
        let val = loudness_db
            .map(|v| v as f32)
            .filter(|v| v.is_finite())
            .unwrap_or(f32::NAN);
        self.shared
            .current_loudness_db
            .store(val.to_bits(), Ordering::SeqCst);
    }

    fn fetch_full_audio(
        &self,
        source: LoadSource,
    ) -> BoxFuture<'_, Result<(Vec<u8>, AudioFormat), PlaybackError>> {
        Box::pin(async move {
            let effective_source = self.resolve_store_playback_source(source).await;
            let (bytes, format) = fetch_playable_audio_with_drm(
                &self.http,
                &effective_source,
                &self.cdm,
                &self.fairplay,
            )
            .await?;
            let verify_bytes = bytes.clone();
            let summary = tokio::task::spawn_blocking(move || {
                decode_audio_bytes_internal(&verify_bytes, true)
            })
            .await
            .map_err(|e| PlaybackError::Decode(e.to_string()))??;
            if summary.decoded_frames == 0 {
                return Err(PlaybackError::Decode(
                    "fetched audio payload produced no decodable frames".into(),
                ));
            }
            let eff_format = if format != AudioFormat::Unknown {
                format
            } else {
                summary.format
            };
            Ok((bytes, eff_format))
        })
    }

    fn fetch_raw_offline_package(
        &self,
        source: LoadSource,
    ) -> BoxFuture<'_, Result<RawAudioPackage, PlaybackError>> {
        Box::pin(async move {
            let effective_source = self.resolve_store_playback_source(source).await;
            let prepared = prepare_audio_stream_with_drm(
                &self.http,
                &effective_source,
                &self.cdm,
                &self.fairplay,
            )
            .await?;

            match prepared {
                PreparedAudioStream::Progressive { bytes, format } => {
                    let verify_bytes = bytes.clone();
                    let summary = tokio::task::spawn_blocking(move || {
                        decode_audio_bytes_internal(&verify_bytes, true)
                    })
                    .await
                    .map_err(|e| PlaybackError::Decode(e.to_string()))??;
                    if summary.decoded_frames == 0 {
                        return Err(PlaybackError::Decode(
                            "fetched audio payload produced no decodable frames".into(),
                        ));
                    }
                    let eff_format = if format != AudioFormat::Unknown {
                        format
                    } else {
                        summary.format
                    };
                    Ok(RawAudioPackage::Progressive {
                        bytes,
                        format: eff_format,
                    })
                }
                PreparedAudioStream::SegmentedHls {
                    init_plain,
                    segments,
                    total_duration_ms,
                    format,
                    encryption,
                    bearer_token,
                    user_token,
                    is_live,
                    ..
                } => {
                    if is_live || segments.is_empty() {
                        return Err(PlaybackError::Io(
                            "live or empty HLS streams cannot be saved offline".into(),
                        ));
                    }
                    let opaque_fairplay = encryption
                        .as_ref()
                        .is_some_and(|e| !e.fairplay_templates.is_empty() && e.keys.is_empty());
                    if opaque_fairplay {
                        let (bytes, fetched_fmt) = fetch_playable_audio_with_drm(
                            &self.http,
                            &effective_source,
                            &self.cdm,
                            &self.fairplay,
                        )
                        .await?;
                        let verify_bytes = bytes.clone();
                        let summary = tokio::task::spawn_blocking(move || {
                            decode_audio_bytes_internal(&verify_bytes, true)
                        })
                        .await
                        .map_err(|e| PlaybackError::Decode(e.to_string()))??;
                        if summary.decoded_frames == 0 {
                            return Err(PlaybackError::Decode(
                                "fetched audio payload produced no decodable frames".into(),
                            ));
                        }
                        let eff_format = if fetched_fmt != AudioFormat::Unknown {
                            fetched_fmt
                        } else if format != AudioFormat::Unknown {
                            format
                        } else {
                            summary.format
                        };
                        return Ok(RawAudioPackage::Progressive {
                            bytes,
                            format: eff_format,
                        });
                    }

                    let sem = Arc::new(tokio::sync::Semaphore::new(4));
                    let mut handles = Vec::with_capacity(segments.len());
                    for (idx, seg) in segments.into_iter().enumerate() {
                        let http = self.http.clone();
                        let sem = Arc::clone(&sem);
                        let bt = bearer_token.clone();
                        let ut = user_token.clone();
                        handles.push(tokio::spawn(async move {
                            let _permit = sem
                                .acquire_owned()
                                .await
                                .map_err(|_| PlaybackError::Io("download cancelled".into()))?;
                            let bytes =
                                fetch_raw_hls_segment(&http, &seg, bt.as_deref(), ut.as_deref())
                                    .await?;
                            Ok::<(usize, RawHlsSegment), PlaybackError>((
                                idx,
                                RawHlsSegment {
                                    bytes,
                                    start_ms: seg.start_ms,
                                    duration_ms: seg.duration_ms,
                                },
                            ))
                        }));
                    }

                    let mut ordered: Vec<Option<RawHlsSegment>> = vec![None; handles.len()];
                    for h in handles {
                        let (idx, seg) =
                            h.await.map_err(|e| PlaybackError::Io(e.to_string()))??;
                        ordered[idx] = Some(seg);
                    }
                    let raw_segments: Vec<RawHlsSegment> = ordered.into_iter().flatten().collect();

                    let first_dec =
                        decrypt_raw_hls_segment(&raw_segments[0].bytes, encryption.as_ref())?;
                    let mut probe_buf = Vec::with_capacity(init_plain.len() + first_dec.len());
                    probe_buf.extend_from_slice(&init_plain);
                    probe_buf.extend_from_slice(&first_dec);
                    let summary = tokio::task::spawn_blocking(move || {
                        decode_audio_bytes_internal(&probe_buf, true)
                    })
                    .await
                    .map_err(|e| PlaybackError::Decode(e.to_string()))??;
                    if summary.decoded_frames == 0 {
                        return Err(PlaybackError::Decode(
                            "fetched audio segment produced no decodable frames".into(),
                        ));
                    }
                    let eff_format = if format != AudioFormat::Unknown {
                        format
                    } else {
                        summary.format
                    };
                    let ser_enc = encryption.map(|e| SerializableHlsEncryption {
                        defaults: e.defaults,
                        keys: e.keys.into_iter().collect(),
                    });

                    Ok(RawAudioPackage::SegmentedHls {
                        init_plain,
                        segments: raw_segments,
                        total_duration_ms,
                        format: eff_format,
                        encryption: ser_enc,
                    })
                }
                PreparedAudioStream::LiveIcy { .. } => Err(PlaybackError::Io(
                    "live streams cannot be saved offline".into(),
                )),
            }
        })
    }

    fn capture_current_stream(
        &self,
    ) -> Option<BoxFuture<'static, Result<RawAudioPackage, PlaybackError>>> {
        let src = self.shared.current_source.lock().ok()?.clone()?;
        let format = self.current_format();
        match src {
            ActiveDecodeSource::Progressive(bytes) => Some(Box::pin(async move {
                Ok(RawAudioPackage::Progressive {
                    bytes: (*bytes).clone(),
                    format,
                })
            })),
            ActiveDecodeSource::Segmented(state) => {
                let rx = state.start_capture()?;
                let init_plain = Arc::clone(&state.init_plain);
                let timings: Vec<(u64, u64)> = state
                    .segments
                    .lock()
                    .map(|segs| segs.iter().map(|s| (s.start_ms, s.duration_ms)).collect())
                    .unwrap_or_default();
                let total_duration_ms = timings
                    .last()
                    .map(|(start_ms, duration_ms)| start_ms.saturating_add(*duration_ms))
                    .unwrap_or(0);
                Some(Box::pin(async move {
                    let captured = rx.await.map_err(|_| {
                        PlaybackError::Io("stream replaced before capture completed".into())
                    })?;
                    let segments = timings
                        .iter()
                        .zip(captured)
                        .map(|(&(start_ms, duration_ms), bytes)| RawHlsSegment {
                            bytes: Arc::try_unwrap(bytes).unwrap_or_else(|b| (*b).clone()),
                            start_ms,
                            duration_ms,
                        })
                        .collect();
                    Ok(RawAudioPackage::SegmentedHls {
                        init_plain: init_plain.to_vec(),
                        segments,
                        total_duration_ms,
                        format,
                        encryption: None,
                    })
                }))
            }
            ActiveDecodeSource::LiveIcy { .. } => None,
        }
    }

    fn prepare_next(
        &self,
        source: LoadSource,
        plan: CrossfadePlan,
    ) -> BoxFuture<'_, Result<(), PlaybackError>> {
        Box::pin(async move {
            if source.offline_segments.is_none()
                && source.preloaded_bytes.is_none()
                && source.url.trim().is_empty()
            {
                return Err(PlaybackError::MissingSource);
            }
            let rt_handle = tokio::runtime::Handle::current();
            let active_gen = self.shared.generation.load(Ordering::SeqCst);
            self.shared.clear_next_sync();
            let my_next_gen = self.shared.next_gen.load(Ordering::SeqCst);

            let offline_segments = source.offline_segments.clone();
            let (active_source, hls_fmt, summary, total_dur_ms) =
                if let Some(offline) = offline_segments {
                    let total_duration_ms = offline.total_duration_ms();
                    let format = offline.format();
                    let seg_state = SegmentedStreamState::new_offline(offline);
                    let seg0 = seg_state.get_segment(0).await?;
                    if self.shared.generation.load(Ordering::SeqCst) != active_gen
                        || self.shared.next_gen.load(Ordering::SeqCst) != my_next_gen
                    {
                        return Ok(());
                    }
                    let mut probe_buf = Vec::with_capacity(seg_state.init_plain.len() + seg0.len());
                    probe_buf.extend_from_slice(&seg_state.init_plain);
                    probe_buf.extend_from_slice(&seg0);
                    let summary = tokio::task::spawn_blocking(move || {
                        decode_audio_bytes_internal(&probe_buf, true)
                    })
                    .await
                    .map_err(|e| PlaybackError::Decode(e.to_string()))??;
                    let dur = if total_duration_ms > 0 {
                        total_duration_ms
                    } else {
                        summary.duration_ms
                    };
                    (
                        ActiveDecodeSource::Segmented(seg_state),
                        format,
                        summary,
                        dur,
                    )
                } else {
                    let prepared = if let Some(bytes) = source.preloaded_bytes {
                        PreparedAudioStream::Progressive {
                            bytes,
                            format: source.metadata.audio_format,
                        }
                    } else {
                        self.prepared_stream_or_prepare(&source).await?
                    };
                    if self.shared.generation.load(Ordering::SeqCst) != active_gen
                        || self.shared.next_gen.load(Ordering::SeqCst) != my_next_gen
                    {
                        return Ok(());
                    }

                    match prepared {
                        PreparedAudioStream::Progressive { bytes, format } => {
                            let arc_bytes = Arc::new(bytes);
                            let probe_bytes = Arc::clone(&arc_bytes);
                            let summary = tokio::task::spawn_blocking(move || {
                                decode_audio_bytes_internal(&probe_bytes, true)
                            })
                            .await
                            .map_err(|e| PlaybackError::Decode(e.to_string()))??;
                            let dur = summary.duration_ms;
                            (
                                ActiveDecodeSource::Progressive(arc_bytes),
                                format,
                                summary,
                                dur,
                            )
                        }
                        PreparedAudioStream::SegmentedHls {
                            init_plain,
                            segments,
                            total_duration_ms,
                            format,
                            encryption,
                            bearer_token,
                            user_token,
                            media_playlist_url,
                            is_live,
                            prefetched_seg0,
                            fallback,
                        } => {
                            let seg_state = SegmentedStreamState::new(
                                self.http.clone(),
                                init_plain,
                                segments,
                                encryption,
                                bearer_token,
                                user_token,
                                media_playlist_url,
                                is_live,
                                prefetched_seg0,
                                fallback,
                            );
                            let seg0 = seg_state.get_segment(0).await?;
                            if self.shared.generation.load(Ordering::SeqCst) != active_gen
                                || self.shared.next_gen.load(Ordering::SeqCst) != my_next_gen
                            {
                                return Ok(());
                            }
                            let mut probe_buf =
                                Vec::with_capacity(seg_state.init_plain.len() + seg0.len());
                            probe_buf.extend_from_slice(&seg_state.init_plain);
                            probe_buf.extend_from_slice(&seg0);
                            let summary = tokio::task::spawn_blocking(move || {
                                decode_audio_bytes_internal(&probe_buf, true)
                            })
                            .await
                            .map_err(|e| PlaybackError::Decode(e.to_string()))??;
                            let dur = if is_live {
                                0
                            } else if total_duration_ms > 0 {
                                total_duration_ms
                            } else {
                                summary.duration_ms
                            };
                            (
                                ActiveDecodeSource::Segmented(seg_state),
                                format,
                                summary,
                                dur,
                            )
                        }
                        PreparedAudioStream::LiveIcy {
                            stream_url,
                            content_type,
                            format,
                        } => {
                            let summary = DecodedAudioSummary {
                                sample_rate: 44_100,
                                bit_depth: 0,
                                channels: 2,
                                decoded_frames: 0,
                                duration_ms: 0,
                                format,
                            };
                            (
                                ActiveDecodeSource::LiveIcy {
                                    url: stream_url,
                                    content_type,
                                    http: self.http.clone(),
                                },
                                format,
                                summary,
                                0,
                            )
                        }
                    }
                };

            if self.shared.generation.load(Ordering::SeqCst) != active_gen
                || self.shared.next_gen.load(Ordering::SeqCst) != my_next_gen
            {
                return Ok(());
            }

            let chosen_fmt = if hls_fmt != AudioFormat::Unknown {
                hls_fmt
            } else if source.metadata.audio_format != AudioFormat::Unknown {
                source.metadata.audio_format
            } else {
                summary.format
            };
            if let Ok(mut nf) = self.shared.next_format.lock() {
                *nf = chosen_fmt;
            }
            if let Ok(mut nm) = self.shared.next_meta.lock() {
                *nm = source.metadata.clone();
            }
            if let Ok(mut ns) = self.shared.next_source.lock() {
                *ns = Some(active_source.clone());
            }
            self.shared
                .next_src_sample_rate
                .store(summary.sample_rate, Ordering::Relaxed);
            self.shared
                .next_src_bit_depth
                .store(summary.bit_depth, Ordering::Relaxed);
            self.shared
                .next_duration_ms
                .store(total_dur_ms, Ordering::SeqCst);
            self.shared
                .next_crossfade_ms
                .store(plan.duration_ms, Ordering::SeqCst);
            self.shared
                .next_crossfade_start_ms
                .store(plan.start_at_ms.unwrap_or(0), Ordering::SeqCst);
            self.shared
                .next_crossfade_curve
                .store(plan.curve.to_u8(), Ordering::SeqCst);
            self.shared.next_cf_out_exp.store(
                plan.out_curve_exp.clamp(0.60, 1.85).to_bits(),
                Ordering::SeqCst,
            );
            self.shared.next_cf_in_exp.store(
                plan.in_curve_exp.clamp(0.60, 1.85).to_bits(),
                Ordering::SeqCst,
            );
            self.shared.next_cf_in_fade_ratio.store(
                plan.in_fade_ratio.clamp(0.0, 1.0).to_bits(),
                Ordering::SeqCst,
            );
            self.shared
                .next_cf_bass_swap
                .store(plan.bass_swap.clamp(0.0, 1.0).to_bits(), Ordering::SeqCst);
            self.shared.next_cf_rel_gain.store(
                plan.next_rel_gain.clamp(0.65, 1.50).to_bits(),
                Ordering::SeqCst,
            );
            self.shared
                .next_cf_lead_start_ms
                .store(plan.lead_fade_start_ms.unwrap_or(0), Ordering::SeqCst);
            self.shared
                .next_cf_lead_end_ms
                .store(plan.lead_fade_end_ms.unwrap_or(0), Ordering::SeqCst);
            self.shared
                .next_cf_lead_applied
                .store(plan.lead_fade_applied, Ordering::SeqCst);
            self.shared
                .next_cf_follow_start_ms
                .store(plan.follow_fade_start_ms.unwrap_or(0), Ordering::SeqCst);
            self.shared
                .next_cf_follow_end_ms
                .store(plan.follow_fade_end_ms.unwrap_or(0), Ordering::SeqCst);
            self.shared
                .next_cf_follow_applied
                .store(plan.follow_fade_applied, Ordering::SeqCst);
            self.shared
                .next_allow_tail_overlap
                .store(plan.allow_tail_overlap, Ordering::SeqCst);
            let next_db = source
                .loudness_db
                .map(|v| v as f32)
                .filter(|v| v.is_finite())
                .unwrap_or(f32::NAN);
            self.shared
                .next_loudness_db
                .store(next_db.to_bits(), Ordering::SeqCst);

            self.spawn_next_decode_loop(active_source, active_gen, my_next_gen, rt_handle);

            let target_prebuffer_frames =
                (self.shared.out_sample_rate.load(Ordering::Relaxed) as usize) / 4;
            let deadline = Instant::now() + Duration::from_millis(2000);
            while Instant::now() < deadline {
                if self.shared.generation.load(Ordering::SeqCst) != active_gen
                    || self.shared.next_gen.load(Ordering::SeqCst) != my_next_gen
                {
                    return Ok(());
                }
                let buffered = self.shared.next_ring_frames.load(Ordering::Acquire);
                let eof = self.shared.next_decode_eof.load(Ordering::Relaxed);
                if buffered >= target_prebuffer_frames || eof {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(15)).await;
            }
            if self.shared.generation.load(Ordering::SeqCst) == active_gen
                && self.shared.next_gen.load(Ordering::SeqCst) == my_next_gen
            {
                let out_sr = self
                    .shared
                    .out_sample_rate
                    .load(Ordering::Relaxed)
                    .max(44_100) as usize;
                let mut adjusted_cf = plan.duration_ms;
                let is_apple_auto = plan.curve == crate::traits::CrossfadeCurve::AppleMusicAuto;
                let has_analysis_plan = plan.start_at_ms.is_some();
                let should_trim_silence =
                    !is_apple_auto && (plan.duration_ms > 0 || plan.allow_tail_overlap);
                {
                    let nr = self.shared.inactive_ring();
                    if should_trim_silence {
                        let max_trim_frames = (out_sr * 5 / 2).min(nr.len());
                        let trimmed = nr.trim_leading_silence_staged(max_trim_frames, 0.002);
                        if trimmed > 0 {
                            self.shared
                                .next_ring_frames
                                .store(nr.len(), Ordering::Release);
                            self.shared
                                .next_trimmed_frames
                                .store(trimmed as u64, Ordering::SeqCst);
                        }
                    }

                    let intro_frames = ((out_sr * 3) / 2).min(nr.len());
                    let intro_rms = nr.intro_rms_staged(intro_frames);

                    self.shared
                        .next_intro_quiet
                        .store(intro_rms < 0.045, Ordering::Relaxed);
                    if !has_analysis_plan
                        && !is_apple_auto
                        && self.shared.crossfade_mode.load(Ordering::Relaxed) == 1
                        && adjusted_cf > 0
                        && intro_rms > 0.16
                    {
                        adjusted_cf = adjusted_cf.min(2200);
                    }
                }
                self.shared
                    .next_crossfade_ms
                    .store(adjusted_cf, Ordering::SeqCst);
                self.shared.next_ready.store(true, Ordering::SeqCst);
            }
            Ok(())
        })
    }

    fn prefetch_next_stream(&self, source: LoadSource) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            if source.offline_segments.is_some() || source.preloaded_bytes.is_some() {
                return;
            }
            if source.audio_quality == AudioQuality::Aac {
                match prepare_audio_stream_with_drm(&self.http, &source, &self.cdm, &self.fairplay)
                    .await
                {
                    Ok(stream) => {
                        eprintln!(
                            "[amuseic-drm] stream prefetched ({:?})",
                            source.audio_quality
                        );
                        if let Some(key) = prepared_stream_cache_key(&source)
                            && let Ok(mut cache) = self.prepared_stream_cache.lock()
                        {
                            *cache = Some((key, stream));
                        }
                    }
                    Err(err) => {
                        eprintln!("[amuseic-drm] stream prefetch failed: {err}");
                        let _ = crate::hls::prefetch_audio_drm_keys(
                            &self.http,
                            &source,
                            &self.fairplay,
                        )
                        .await;
                    }
                }
            } else {
                let _ =
                    crate::hls::prefetch_audio_drm_keys(&self.http, &source, &self.fairplay).await;
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn progressive_stream() -> PreparedAudioStream {
        PreparedAudioStream::Progressive {
            bytes: b"x".to_vec(),
            format: AudioFormat::Aac,
        }
    }

    #[test]
    fn prepared_stream_cache_key_prefers_adam_id_then_catalog_id() {
        let mut source = LoadSource {
            adam_id: Some("1720704575".into()),
            catalog_id: Some("1720704576".into()),
            ..Default::default()
        };
        assert_eq!(
            prepared_stream_cache_key(&source).as_deref(),
            Some("1720704575")
        );
        source.adam_id = None;
        assert_eq!(
            prepared_stream_cache_key(&source).as_deref(),
            Some("1720704576")
        );
        source.catalog_id = Some(String::new());
        assert_eq!(prepared_stream_cache_key(&source), None);
    }

    #[test]
    fn prepared_stream_cache_returns_stream_on_match() {
        let mut cache = Some((
            "https://example.test/a.m3u8".to_owned(),
            progressive_stream(),
        ));
        let stream = take_cached_prepared_stream(&mut cache, "https://example.test/a.m3u8");
        assert!(matches!(
            stream,
            Some(PreparedAudioStream::Progressive { .. })
        ));
        assert!(cache.is_none());
    }

    #[test]
    fn prepared_stream_cache_clears_on_mismatch() {
        let mut cache = Some((
            "https://example.test/a.m3u8".to_owned(),
            progressive_stream(),
        ));
        let stream = take_cached_prepared_stream(&mut cache, "https://example.test/b.m3u8");
        assert!(stream.is_none());
        assert!(cache.is_none());
    }
}
