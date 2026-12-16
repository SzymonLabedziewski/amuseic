use crate::hls::{
    HlsFallbackStream, HlsStreamEncryption, PreparedSegment, decrypt_raw_hls_segment,
    fetch_and_decrypt_hls_segment, refresh_live_hls_segments,
};
use crate::traits::{AudioFormat, OfflineSegmentSource, PlaybackError};
use reqwest::Client;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

/// Collects every decrypted segment the decoder fetches, so the temp cache can reuse them.
pub(super) struct SegmentCapture {
    slots: Vec<Option<Arc<Vec<u8>>>>,
    filled: usize,
    taken: bool,
}

impl SegmentCapture {
    fn new(count: usize) -> Self {
        Self {
            slots: vec![None; count],
            filled: 0,
            taken: false,
        }
    }

    fn insert(&mut self, idx: usize, bytes: Arc<Vec<u8>>) -> Option<Vec<Arc<Vec<u8>>>> {
        if self.taken {
            return None;
        }
        let slot = self.slots.get_mut(idx)?;
        if slot.is_none() {
            *slot = Some(bytes);
            self.filled += 1;
        }
        if self.filled < self.slots.len() {
            return None;
        }
        self.taken = true;
        self.slots.iter().cloned().collect()
    }
}

pub(super) type SegmentCaptureSlot =
    Mutex<Option<(SegmentCapture, oneshot::Sender<Vec<Arc<Vec<u8>>>>)>>;

pub(super) struct SegmentedFallbackState {
    init_plain: Arc<Vec<u8>>,
    segments: Vec<PreparedSegment>,
    encryption: Option<HlsStreamEncryption>,
    format: AudioFormat,
    cache: Mutex<HashMap<usize, Arc<Vec<u8>>>>,
}

pub(super) struct FetchedHlsSegment {
    pub(super) init_plain: Arc<Vec<u8>>,
    pub(super) seg_bytes: Arc<Vec<u8>>,
    pub(super) use_fallback: bool,
    pub(super) seg_idx: usize,
    pub(super) intra_seek_ms: u64,
    pub(super) exact_skip_src_frames: Option<u64>,
}

pub(super) struct SegmentedStreamState {
    pub(super) http: Client,
    pub(super) init_plain: Arc<Vec<u8>>,
    pub(super) segments: Mutex<Vec<PreparedSegment>>,
    pub(super) encryption: Option<HlsStreamEncryption>,
    pub(super) bearer_token: Option<String>,
    pub(super) user_token: Option<String>,
    pub(super) media_playlist_url: String,
    pub(super) is_live: AtomicBool,
    pub(super) cache: Mutex<HashMap<usize, Arc<Vec<u8>>>>,
    pub(super) fallback: Option<SegmentedFallbackState>,
    pub(super) drm_cutoff_ms: AtomicU64,
    pub(super) offline_source: Option<Arc<dyn OfflineSegmentSource>>,
    pub(super) capture: SegmentCaptureSlot,
}

fn segment_index_for_slice(segs: &[PreparedSegment], target_ms: u64) -> (usize, u64) {
    if segs.is_empty() {
        return (0, 0);
    }
    for (idx, seg) in segs.iter().enumerate() {
        let end_ms = seg.start_ms.saturating_add(seg.duration_ms);
        if target_ms < end_ms || idx + 1 == segs.len() {
            return (idx, target_ms.saturating_sub(seg.start_ms));
        }
    }
    (0, 0)
}

impl SegmentedStreamState {
    pub(super) fn new(
        http: Client,
        init_plain: Vec<u8>,
        segments: Vec<PreparedSegment>,
        encryption: Option<HlsStreamEncryption>,
        bearer_token: Option<String>,
        user_token: Option<String>,
        media_playlist_url: String,
        is_live: bool,
        prefetched_seg0: Option<Vec<u8>>,
        fallback: Option<Box<HlsFallbackStream>>,
    ) -> Arc<Self> {
        let mut init_cache = HashMap::new();
        if let Some(seg0) = prefetched_seg0 {
            init_cache.insert(0, Arc::new(seg0));
        }
        let fb_state = fallback.map(|fb| SegmentedFallbackState {
            init_plain: Arc::new(fb.init_plain),
            segments: fb.segments,
            encryption: fb.encryption,
            format: fb.format,
            cache: Mutex::new(HashMap::new()),
        });
        Arc::new(Self {
            http,
            init_plain: Arc::new(init_plain),
            segments: Mutex::new(segments),
            encryption,
            bearer_token,
            user_token,
            media_playlist_url,
            is_live: AtomicBool::new(is_live),
            cache: Mutex::new(init_cache),
            fallback: fb_state,
            drm_cutoff_ms: AtomicU64::new(u64::MAX),
            offline_source: None,
            capture: Mutex::new(None),
        })
    }

    pub(super) fn new_offline(source: Arc<dyn OfflineSegmentSource>) -> Arc<Self> {
        let init_plain = Arc::new(source.init_plain().to_vec());
        let segments: Vec<PreparedSegment> = source
            .segments()
            .iter()
            .map(|m| PreparedSegment {
                uri: String::new(),
                byterange: None,
                start_ms: m.start_ms,
                duration_ms: m.duration_ms,
            })
            .collect();
        let encryption = source.encryption().cloned();
        Arc::new(Self {
            http: Client::new(),
            init_plain,
            segments: Mutex::new(segments),
            encryption,
            bearer_token: None,
            user_token: None,
            media_playlist_url: String::new(),
            is_live: AtomicBool::new(false),
            cache: Mutex::new(HashMap::new()),
            fallback: None,
            drm_cutoff_ms: AtomicU64::new(u64::MAX),
            offline_source: Some(source),
            capture: Mutex::new(None),
        })
    }

    pub(super) fn active_segment_count(&self, use_fallback: bool) -> usize {
        if use_fallback {
            self.fallback
                .as_ref()
                .map(|f| f.segments.len())
                .unwrap_or(0)
        } else {
            self.segment_count()
        }
    }

    pub(super) fn segment_count(&self) -> usize {
        self.segments.lock().map(|s| s.len()).unwrap_or(0)
    }

    /// The receiver yields every decrypted segment once all are fetched; it errors when the stream drops first.
    pub(super) fn start_capture(&self) -> Option<oneshot::Receiver<Vec<Arc<Vec<u8>>>>> {
        if self.offline_source.is_some() || self.is_live.load(Ordering::Relaxed) {
            return None;
        }
        let count = self.segment_count();
        if count == 0 {
            return None;
        }
        let mut slot = self.capture.lock().ok()?;
        if slot.is_some() {
            return None;
        }
        let mut capture = SegmentCapture::new(count);
        let mut complete = None;
        if let Ok(cache) = self.cache.lock() {
            for (&idx, bytes) in cache.iter() {
                complete = capture.insert(idx, Arc::clone(bytes)).or(complete);
            }
        }
        let (tx, rx) = oneshot::channel();
        match complete {
            Some(list) => {
                let _ = tx.send(list);
            }
            None => *slot = Some((capture, tx)),
        }
        Some(rx)
    }

    /// Give up on an in-flight capture so its receiver errors instead of waiting.
    pub(super) fn abort_capture(&self) {
        if let Ok(mut slot) = self.capture.lock() {
            slot.take();
        }
    }

    fn feed_capture(&self, idx: usize, bytes: Arc<Vec<u8>>) {
        let Ok(mut slot) = self.capture.lock() else {
            return;
        };
        let filled = match slot.as_mut() {
            Some((capture, _)) => capture.insert(idx, bytes),
            None => return,
        };
        if let Some(list) = filled
            && let Some((_, tx)) = slot.take()
        {
            let _ = tx.send(list);
        }
    }

    pub(super) fn segment_index_for_cursor(&self, target_ms: u64) -> (bool, usize, u64) {
        if let Some(ref fb) = self.fallback {
            let cutoff = self.drm_cutoff_ms.load(Ordering::Relaxed);
            if target_ms >= cutoff {
                let (idx, intra) = segment_index_for_slice(&fb.segments, target_ms);
                return (true, idx, intra);
            }
        }
        let (idx, intra) = self.segment_index_for_ms(target_ms);
        (false, idx, intra)
    }

    pub(super) fn segment_index_for_ms(&self, target_ms: u64) -> (usize, u64) {
        let Ok(segs) = self.segments.lock() else {
            return (0, 0);
        };
        segment_index_for_slice(&segs, target_ms)
    }

    pub(super) async fn refresh_live_segments(&self) -> Result<usize, PlaybackError> {
        if !self.is_live.load(Ordering::Relaxed) || self.media_playlist_url.is_empty() {
            return Ok(0);
        }
        let next_start_ms = self
            .segments
            .lock()
            .ok()
            .and_then(|s| s.last().map(|l| l.start_ms.saturating_add(l.duration_ms)))
            .unwrap_or(0);
        let (latest, still_live) = refresh_live_hls_segments(
            &self.http,
            &self.media_playlist_url,
            next_start_ms,
            self.bearer_token.as_deref(),
            self.user_token.as_deref(),
        )
        .await?;
        self.is_live.store(still_live, Ordering::Relaxed);
        let mut added = 0usize;
        if let Ok(mut segs) = self.segments.lock() {
            for cand in latest {
                let already_present = segs.iter().rev().take(32).any(|existing| {
                    existing.uri == cand.uri && existing.byterange == cand.byterange
                });
                if !already_present {
                    segs.push(cand);
                    added += 1;
                }
            }
        }
        Ok(added)
    }

    pub(super) async fn get_segment(&self, idx: usize) -> Result<Arc<Vec<u8>>, PlaybackError> {
        if let Ok(cache) = self.cache.lock()
            && let Some(hit) = cache.get(&idx)
        {
            return Ok(Arc::clone(hit));
        }
        let decrypted = if let Some(ref offline) = self.offline_source {
            let offline = Arc::clone(offline);
            let encryption = self.encryption.clone();
            tokio::task::spawn_blocking(move || {
                let raw = offline.read_raw_segment(idx)?;
                decrypt_raw_hls_segment(&raw, encryption.as_ref())
            })
            .await
            .map_err(|e| PlaybackError::Decode(e.to_string()))??
        } else {
            let seg = self
                .segments
                .lock()
                .ok()
                .and_then(|s| s.get(idx).cloned())
                .ok_or_else(|| PlaybackError::Io(format!("segment index {idx} out of bounds")))?;
            fetch_and_decrypt_hls_segment(
                &self.http,
                &seg,
                self.encryption.as_ref(),
                self.bearer_token.as_deref(),
                self.user_token.as_deref(),
            )
            .await?
        };
        let arc = Arc::new(decrypted);
        if let Ok(mut cache) = self.cache.lock() {
            if cache.len() >= 24
                && let Some(&evict_key) = cache.keys().min()
                && evict_key != idx
            {
                cache.remove(&evict_key);
            }
            cache.insert(idx, Arc::clone(&arc));
        }
        if self.offline_source.is_none() {
            self.feed_capture(idx, Arc::clone(&arc));
        }
        Ok(arc)
    }

    pub(super) async fn get_fallback_segment(
        &self,
        fb: &SegmentedFallbackState,
        idx: usize,
    ) -> Result<Arc<Vec<u8>>, PlaybackError> {
        self.abort_capture();
        if let Ok(cache) = fb.cache.lock()
            && let Some(hit) = cache.get(&idx)
        {
            return Ok(Arc::clone(hit));
        }
        let seg = fb.segments.get(idx).ok_or_else(|| {
            PlaybackError::Io(format!("fallback segment index {idx} out of bounds"))
        })?;
        let decrypted = fetch_and_decrypt_hls_segment(
            &self.http,
            seg,
            fb.encryption.as_ref(),
            self.bearer_token.as_deref(),
            self.user_token.as_deref(),
        )
        .await?;
        let arc = Arc::new(decrypted);
        if let Ok(mut cache) = fb.cache.lock() {
            if cache.len() >= 24
                && let Some(&evict_key) = cache.keys().min()
                && evict_key != idx
            {
                cache.remove(&evict_key);
            }
            cache.insert(idx, Arc::clone(&arc));
        }
        Ok(arc)
    }

    pub(super) async fn get_fallback_segment_by_idx(
        &self,
        idx: usize,
    ) -> Result<Arc<Vec<u8>>, PlaybackError> {
        let fb = self
            .fallback
            .as_ref()
            .ok_or_else(|| PlaybackError::Io("missing HLS fallback stream".into()))?;
        self.get_fallback_segment(fb, idx).await
    }

    pub(super) async fn get_segment_with_fallback(
        &self,
        use_fallback: bool,
        idx: usize,
        intra_seek_ms: u64,
        exact_pos_us: Option<u64>,
    ) -> Result<FetchedHlsSegment, PlaybackError> {
        if use_fallback {
            let fb = self
                .fallback
                .as_ref()
                .ok_or_else(|| PlaybackError::Io("missing HLS fallback stream".into()))?;
            let seg_bytes = self.get_fallback_segment(fb, idx).await?;
            return Ok(FetchedHlsSegment {
                init_plain: Arc::clone(&fb.init_plain),
                seg_bytes,
                use_fallback: true,
                seg_idx: idx,
                intra_seek_ms,
                exact_skip_src_frames: None,
            });
        }

        match self.get_segment(idx).await {
            Ok(seg_bytes) => Ok(FetchedHlsSegment {
                init_plain: Arc::clone(&self.init_plain),
                seg_bytes,
                use_fallback: false,
                seg_idx: idx,
                intra_seek_ms,
                exact_skip_src_frames: None,
            }),
            Err(PlaybackError::DrmRequired(_)) if self.fallback.is_some() => {
                let fb = self.fallback.as_ref().unwrap();
                let seg_start_ms = self
                    .segments
                    .lock()
                    .ok()
                    .and_then(|s| s.get(idx).map(|x| x.start_ms))
                    .unwrap_or(0);
                let prev_cutoff = self
                    .drm_cutoff_ms
                    .fetch_min(seg_start_ms, Ordering::Relaxed);
                if prev_cutoff == u64::MAX {
                    eprintln!(
                        "[amuseic-drm] ALAC DRM reached at {}ms (seg {}); continuing on {:?}",
                        seg_start_ms, idx, fb.format
                    );
                }
                let switch_ms = if intra_seek_ms == 0 {
                    exact_pos_us.map(|us| us / 1000).unwrap_or(seg_start_ms)
                } else {
                    seg_start_ms.saturating_add(intra_seek_ms)
                };
                let (mut fb_idx, fb_intra_ms) = segment_index_for_slice(&fb.segments, switch_ms);
                let mut seg_bytes = self.get_fallback_segment(fb, fb_idx).await?;
                let mut exact_skip_src_frames = None;
                if let Some(pos_us) = exact_pos_us.filter(|_| intra_seek_ms == 0)
                    && let Some((timescale, elst_media_time, mut seg_tfdt)) =
                        crate::cenc::extract_fmp4_timing(&fb.init_plain, &seg_bytes)
                {
                    let target_media_samples = ((u128::from(pos_us) * u128::from(timescale))
                        / 1_000_000) as u64
                        + elst_media_time;
                    if target_media_samples < seg_tfdt && fb_idx > 0 {
                        fb_idx -= 1;
                        seg_bytes = self.get_fallback_segment(fb, fb_idx).await?;
                        if let Some((_, _, prev_tfdt)) =
                            crate::cenc::extract_fmp4_timing(&fb.init_plain, &seg_bytes)
                        {
                            seg_tfdt = prev_tfdt;
                        }
                    }
                    exact_skip_src_frames = Some(target_media_samples.saturating_sub(seg_tfdt));
                }
                Ok(FetchedHlsSegment {
                    init_plain: Arc::clone(&fb.init_plain),
                    seg_bytes,
                    use_fallback: true,
                    seg_idx: fb_idx,
                    intra_seek_ms: fb_intra_ms,
                    exact_skip_src_frames,
                })
            }
            Err(err) => Err(err),
        }
    }

    pub(super) async fn prefetch_segment(&self, use_fallback: bool, idx: usize) {
        if use_fallback {
            if let Some(ref fb) = self.fallback {
                let _ = self.get_fallback_segment(fb, idx).await;
            }
        } else {
            let seg_start_ms = self
                .segments
                .lock()
                .ok()
                .and_then(|s| s.get(idx).map(|seg| seg.start_ms));
            let Some(start_ms) = seg_start_ms else {
                return;
            };
            if start_ms >= self.drm_cutoff_ms.load(Ordering::Relaxed) {
                if let Some(ref fb) = self.fallback {
                    let (fb_idx, _) = segment_index_for_slice(&fb.segments, start_ms);
                    if fb_idx > 0 {
                        let _ = self.get_fallback_segment(fb, fb_idx - 1).await;
                    }
                    let _ = self.get_fallback_segment(fb, fb_idx).await;
                }
                return;
            }
            if let Err(PlaybackError::DrmRequired(_)) = self.get_segment(idx).await
                && let Some(ref fb) = self.fallback
            {
                self.drm_cutoff_ms.fetch_min(start_ms, Ordering::Relaxed);
                let (fb_idx, _) = segment_index_for_slice(&fb.segments, start_ms);
                if fb_idx > 0 {
                    let _ = self.get_fallback_segment(fb, fb_idx - 1).await;
                }
                let _ = self.get_fallback_segment(fb, fb_idx).await;
                if fb_idx + 1 < fb.segments.len() {
                    let _ = self.get_fallback_segment(fb, fb_idx + 1).await;
                }
            }
        }
    }
}

impl crate::cast::CastHlsSource for SegmentedStreamState {
    fn init_plain(&self) -> Arc<Vec<u8>> {
        Arc::clone(&self.init_plain)
    }

    fn segment_durations_ms(&self) -> Vec<u64> {
        self.segments
            .lock()
            .map(|segs| segs.iter().map(|s| s.duration_ms).collect())
            .unwrap_or_default()
    }

    fn is_live(&self) -> bool {
        self.is_live.load(Ordering::Relaxed)
    }

    fn fetch_segment(&self, idx: usize) -> crate::cast::audio_server::BoxSegmentFuture<'_> {
        Box::pin(async move { self.get_segment(idx).await.ok() })
    }
}

#[derive(Clone)]
pub(super) enum ActiveDecodeSource {
    Progressive(Arc<Vec<u8>>),
    Segmented(Arc<SegmentedStreamState>),
    LiveIcy {
        url: String,
        content_type: String,
        http: Client,
    },
}

#[cfg(test)]
mod tests {
    use super::{SegmentCapture, SegmentedStreamState};
    use crate::hls::PreparedSegment;
    use reqwest::Client;
    use std::sync::Arc;

    fn bytes(tag: u8) -> Arc<Vec<u8>> {
        Arc::new(vec![tag])
    }

    fn streaming_state() -> Arc<SegmentedStreamState> {
        let segments = (0..3u64)
            .map(|i| PreparedSegment {
                uri: format!("seg{i}.m4s"),
                byterange: None,
                start_ms: i * 1000,
                duration_ms: 1000,
            })
            .collect();
        SegmentedStreamState::new(
            Client::new(),
            vec![0xaa],
            segments,
            None,
            None,
            None,
            String::new(),
            false,
            Some(vec![0]),
            None,
        )
    }

    #[test]
    fn capture_completes_on_last_fill_in_any_order() {
        let mut capture = SegmentCapture::new(3);
        assert!(capture.insert(2, bytes(2)).is_none());
        assert!(capture.insert(0, bytes(0)).is_none());
        let full = capture.insert(1, bytes(1)).expect("last fill completes");
        assert_eq!(full.len(), 3);
        assert_eq!(*full[0], vec![0]);
        assert_eq!(*full[1], vec![1]);
        assert_eq!(*full[2], vec![2]);
    }

    #[test]
    fn capture_with_missing_index_never_completes() {
        let mut capture = SegmentCapture::new(3);
        assert!(capture.insert(0, bytes(0)).is_none());
        assert!(capture.insert(2, bytes(2)).is_none());
        assert!(capture.insert(2, bytes(2)).is_none());
    }

    #[test]
    fn capture_ignores_duplicates_and_out_of_range() {
        let mut capture = SegmentCapture::new(2);
        assert!(capture.insert(0, bytes(0)).is_none());
        assert!(capture.insert(0, bytes(9)).is_none());
        assert!(capture.insert(7, bytes(7)).is_none());
        let full = capture
            .insert(1, bytes(1))
            .expect("completes once both fill");
        assert_eq!(*full[0], vec![0]);
    }

    #[test]
    fn capture_returns_the_list_only_once() {
        let mut capture = SegmentCapture::new(1);
        assert!(capture.insert(0, bytes(0)).is_some());
        assert!(capture.insert(0, bytes(0)).is_none());
    }

    #[test]
    fn start_capture_seeds_cache_then_completes_in_index_order() {
        let state = streaming_state();
        let mut rx = state.start_capture().expect("capture starts");
        state.feed_capture(2, bytes(2));
        state.feed_capture(1, bytes(1));
        let full = rx.try_recv().expect("capture completes");
        assert_eq!(full.len(), 3);
        assert_eq!(*full[0], vec![0]);
        assert_eq!(*full[1], vec![1]);
        assert_eq!(*full[2], vec![2]);
    }

    #[test]
    fn abort_capture_errors_the_receiver() {
        let state = streaming_state();
        let mut rx = state.start_capture().expect("capture starts");
        state.abort_capture();
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn dropping_the_state_errors_the_receiver() {
        let state = streaming_state();
        let mut rx = state.start_capture().expect("capture starts");
        drop(state);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn start_capture_only_starts_once() {
        let state = streaming_state();
        assert!(state.start_capture().is_some());
        assert!(state.start_capture().is_none());
    }
}
