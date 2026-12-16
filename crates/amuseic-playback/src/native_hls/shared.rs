use super::ring::{
    RING_CAPACITY_FRAMES, RING_PAUSED_RECHECK_MS, RING_PUSH_BATCH_FRAMES, RING_REFILL_MS,
    RingSpaceGate, SING_MAX_QUEUE_SAMPLES, SpscFrameRing, StereoFrame,
};
use super::segmented::ActiveDecodeSource;
use crate::eq::SharedEqEngine;
use crate::sing::SharedSingEngine;
use crate::traits::{AudioFormat, BackendState, MediaMetadata, PlaybackEvent};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use tokio::sync::broadcast;

pub(super) fn state_to_u8(s: BackendState) -> u8 {
    match s {
        BackendState::Idle => 0,
        BackendState::Loading => 1,
        BackendState::Ready => 2,
        BackendState::Playing => 3,
        BackendState::Paused => 4,
        BackendState::Stopped => 5,
        BackendState::Ended => 6,
        BackendState::Error => 7,
    }
}

pub(super) fn u8_to_state(v: u8) -> BackendState {
    match v {
        1 => BackendState::Loading,
        2 => BackendState::Ready,
        3 => BackendState::Playing,
        4 => BackendState::Paused,
        5 => BackendState::Stopped,
        6 => BackendState::Ended,
        7 => BackendState::Error,
        _ => BackendState::Idle,
    }
}

pub(super) struct SingPipeState {
    pub(super) epoch: u64,
    pub(super) pcm_44100: VecDeque<f32>,
    pub(super) eof: bool,
}

#[inline]
pub(super) fn soft_clip_crossfade(x: f32) -> f32 {
    let ax = x.abs();
    if ax <= 0.88 {
        x
    } else {
        let excess = ax - 0.88;
        let limited = 0.88 + 0.12 * (excess / 0.12).tanh();
        x.signum() * limited
    }
}

pub(super) struct SharedAudio {
    pub(super) state: AtomicU8,
    pub(super) paused: AtomicBool,
    pub(super) seeking: AtomicBool,
    pub(super) decode_eof: AtomicBool,
    pub(super) decoder_alive: AtomicBool,
    pub(super) shutdown: AtomicBool,
    pub(super) volume: AtomicU32,
    pub(super) position_ms: AtomicU64,
    pub(super) anchor_pos_ms: AtomicU64,
    pub(super) played_frames: AtomicU64,
    pub(super) duration_ms: AtomicU64,
    pub(super) generation: AtomicU64,
    pub(super) out_sample_rate: AtomicU32,
    pub(super) src_sample_rate: AtomicU32,
    pub(super) src_bit_depth: AtomicU32,
    pub(super) rings: [SpscFrameRing; 2],
    pub(super) active_ring_idx: AtomicUsize,
    pub(super) ring_frames: AtomicUsize,
    pub(super) ring_epoch: AtomicU64,
    pub(super) sing_pipe: Mutex<SingPipeState>,
    pub(super) sing_pipe_cv: Condvar,
    pub(super) sing_pipe_space_cv: Condvar,
    pub(super) ring_space: RingSpaceGate,
    pub(super) resume: tokio::sync::Notify,
    pub(super) sing_epoch: AtomicU64,
    pub(super) sing: SharedSingEngine,
    pub(super) eq: Arc<SharedEqEngine>,
    pub(super) events: broadcast::Sender<PlaybackEvent>,
    pub(super) current_source: Mutex<Option<ActiveDecodeSource>>,
    pub(super) rt_handle: Mutex<Option<tokio::runtime::Handle>>,
    pub(super) current_format: Mutex<AudioFormat>,
    pub(super) current_meta: Mutex<MediaMetadata>,
    pub(super) seek_request_ms: Mutex<Option<u64>>,
    pub(super) seek_seq: AtomicU64,
    pub(super) headless_clock: AtomicBool,
    pub(super) gapless_enabled: AtomicBool,
    pub(super) crossfade_mode: AtomicU8,
    pub(super) crossfade_manual_ms: AtomicU64,
    pub(super) next_ring_frames: AtomicUsize,
    pub(super) next_ready: AtomicBool,
    pub(super) next_decode_eof: AtomicBool,
    pub(super) promoted_next_gen: AtomicU64,
    pub(super) next_gen: AtomicU64,
    pub(super) next_crossfade_ms: AtomicU64,
    pub(super) next_crossfade_start_ms: AtomicU64,
    pub(super) next_crossfade_curve: AtomicU8,
    pub(super) active_crossfade_curve: AtomicU8,
    pub(super) next_cf_out_exp: AtomicU32,
    pub(super) next_cf_in_exp: AtomicU32,
    pub(super) next_cf_in_fade_ratio: AtomicU32,
    pub(super) next_cf_bass_swap: AtomicU32,
    pub(super) next_cf_rel_gain: AtomicU32,
    pub(super) active_cf_out_exp: AtomicU32,
    pub(super) active_cf_in_exp: AtomicU32,
    pub(super) active_cf_in_fade_ratio: AtomicU32,
    pub(super) active_cf_bass_swap: AtomicU32,
    pub(super) active_cf_rel_gain: AtomicU32,
    pub(super) next_cf_lead_start_ms: AtomicU64,
    pub(super) next_cf_lead_end_ms: AtomicU64,
    pub(super) next_cf_lead_applied: AtomicBool,
    pub(super) next_cf_follow_start_ms: AtomicU64,
    pub(super) next_cf_follow_end_ms: AtomicU64,
    pub(super) next_cf_follow_applied: AtomicBool,
    pub(super) active_cf_lead_start_ms: AtomicU64,
    pub(super) active_cf_lead_end_ms: AtomicU64,
    pub(super) active_cf_lead_applied: AtomicBool,
    pub(super) active_cf_follow_start_ms: AtomicU64,
    pub(super) active_cf_follow_end_ms: AtomicU64,
    pub(super) active_cf_follow_applied: AtomicBool,
    pub(super) next_allow_tail_overlap: AtomicBool,
    pub(super) next_duration_ms: AtomicU64,
    pub(super) next_src_sample_rate: AtomicU32,
    pub(super) next_src_bit_depth: AtomicU32,
    pub(super) next_format: Mutex<AudioFormat>,
    pub(super) next_meta: Mutex<MediaMetadata>,
    pub(super) next_source: Mutex<Option<ActiveDecodeSource>>,
    pub(super) crossfade_active: AtomicBool,
    pub(super) crossfade_frame: AtomicU64,
    pub(super) crossfade_total_frames: AtomicU64,
    pub(super) next_elapsed_frames: AtomicU64,
    pub(super) next_trimmed_frames: AtomicU64,
    pub(super) next_intro_quiet: AtomicBool,
    pub(super) natural_overlap: AtomicBool,
    pub(super) transition_pending: AtomicBool,
    pub(super) underrun_events: AtomicU64,
    pub(super) sound_check_enabled: AtomicBool,
    pub(super) passthrough_enabled: AtomicBool,
    pub(super) passthrough_active: AtomicBool,
    pub(super) current_loudness_db: AtomicU32,
    pub(super) next_loudness_db: AtomicU32,
    pub(super) sound_check_track_seq: AtomicU64,
    pub(super) cast_tap: Arc<crate::cast::CastAudioTap>,
}

impl SharedAudio {
    pub(super) fn set_state(&self, s: BackendState) {
        self.state.store(state_to_u8(s), Ordering::SeqCst);
        let _ = self.events.send(PlaybackEvent::StateChanged(s));
    }

    #[inline]
    pub(super) fn active_ring(&self) -> &SpscFrameRing {
        &self.rings[self.active_ring_idx.load(Ordering::Acquire) & 1]
    }

    #[inline]
    pub(super) fn inactive_ring(&self) -> &SpscFrameRing {
        &self.rings[(self.active_ring_idx.load(Ordering::Acquire) ^ 1) & 1]
    }

    pub(super) fn clear_samples(&self) {
        self.ring_epoch.fetch_add(1, Ordering::SeqCst);
        let new_sing_epoch = self
            .sing_epoch
            .fetch_add(1, Ordering::SeqCst)
            .wrapping_add(1);
        self.active_ring().clear();
        self.ring_frames.store(0, Ordering::Release);
        if let Ok(mut pipe) = self.sing_pipe.lock() {
            pipe.epoch = new_sing_epoch;
            pipe.pcm_44100.clear();
            pipe.eof = false;
        }
        self.sing_pipe_cv.notify_all();
        self.sing_pipe_space_cv.notify_all();
        self.ring_space.wake();
    }

    pub(super) fn clear_next_sync(&self) {
        self.next_gen.fetch_add(1, Ordering::SeqCst);
        self.next_ready.store(false, Ordering::SeqCst);
        self.next_decode_eof.store(false, Ordering::SeqCst);
        self.crossfade_active.store(false, Ordering::SeqCst);
        self.crossfade_frame.store(0, Ordering::SeqCst);
        self.crossfade_total_frames.store(0, Ordering::SeqCst);
        self.next_crossfade_start_ms.store(0, Ordering::SeqCst);
        self.next_crossfade_curve.store(0, Ordering::SeqCst);
        self.active_crossfade_curve.store(0, Ordering::SeqCst);
        self.next_cf_out_exp
            .store(1.0f32.to_bits(), Ordering::SeqCst);
        self.next_cf_in_exp
            .store(1.0f32.to_bits(), Ordering::SeqCst);
        self.next_cf_in_fade_ratio
            .store(1.0f32.to_bits(), Ordering::SeqCst);
        self.next_cf_bass_swap
            .store(0.75f32.to_bits(), Ordering::SeqCst);
        self.next_cf_rel_gain
            .store(1.0f32.to_bits(), Ordering::SeqCst);
        self.active_cf_out_exp
            .store(1.0f32.to_bits(), Ordering::SeqCst);
        self.active_cf_in_exp
            .store(1.0f32.to_bits(), Ordering::SeqCst);
        self.active_cf_in_fade_ratio
            .store(1.0f32.to_bits(), Ordering::SeqCst);
        self.active_cf_bass_swap
            .store(0.75f32.to_bits(), Ordering::SeqCst);
        self.active_cf_rel_gain
            .store(1.0f32.to_bits(), Ordering::SeqCst);
        self.next_cf_lead_start_ms.store(0, Ordering::SeqCst);
        self.next_cf_lead_end_ms.store(0, Ordering::SeqCst);
        self.next_cf_lead_applied.store(false, Ordering::SeqCst);
        self.next_cf_follow_start_ms.store(0, Ordering::SeqCst);
        self.next_cf_follow_end_ms.store(0, Ordering::SeqCst);
        self.next_cf_follow_applied.store(false, Ordering::SeqCst);
        self.active_cf_lead_start_ms.store(0, Ordering::SeqCst);
        self.active_cf_lead_end_ms.store(0, Ordering::SeqCst);
        self.active_cf_lead_applied.store(false, Ordering::SeqCst);
        self.active_cf_follow_start_ms.store(0, Ordering::SeqCst);
        self.active_cf_follow_end_ms.store(0, Ordering::SeqCst);
        self.active_cf_follow_applied.store(false, Ordering::SeqCst);
        self.next_allow_tail_overlap.store(false, Ordering::SeqCst);
        self.next_elapsed_frames.store(0, Ordering::SeqCst);
        self.next_trimmed_frames.store(0, Ordering::SeqCst);
        self.next_intro_quiet.store(false, Ordering::SeqCst);
        self.natural_overlap.store(false, Ordering::SeqCst);
        self.transition_pending.store(false, Ordering::SeqCst);
        self.inactive_ring().clear();
        self.next_ring_frames.store(0, Ordering::Release);
        if let Ok(mut ns) = self.next_source.lock() {
            *ns = None;
        }
        self.ring_space.wake();
    }

    pub(super) fn effective_crossfade_ms(&self) -> u64 {
        match self.crossfade_mode.load(Ordering::Relaxed) {
            0 => 0,
            2 => self
                .crossfade_manual_ms
                .load(Ordering::Relaxed)
                .clamp(1000, 12000),
            _ => self.next_crossfade_ms.load(Ordering::Relaxed),
        }
    }

    pub(super) fn signal_decode_eof(&self) {
        if self.sing.is_enabled() {
            let cur_epoch = self.sing_epoch.load(Ordering::SeqCst);
            if let Ok(mut pipe) = self.sing_pipe.lock()
                && pipe.epoch == cur_epoch
            {
                pipe.eof = true;
            }
            self.sing_pipe_cv.notify_all();
        } else {
            self.seeking.store(false, Ordering::SeqCst);
            self.decode_eof.store(true, Ordering::SeqCst);
        }
    }

    #[inline]
    pub(super) fn is_primary_gen_active(&self, gen_id: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == gen_id
            && self.promoted_next_gen.load(Ordering::Acquire) == 0
    }

    pub(super) fn max_buffer_frames(&self, out_rate: u32) -> usize {
        let secs = if self.sing.is_enabled() { 20 } else { 14 };
        ((out_rate as usize) * secs).min(RING_CAPACITY_FRAMES - 16_384)
    }

    pub(super) fn push_stereo_blocking(&self, stereo: &[f32], to_next: bool) {
        let start_epoch = self.ring_epoch.load(Ordering::Acquire);
        let start_ring_idx = self.active_ring_idx.load(Ordering::Acquire);
        let cancelled = || {
            self.shutdown.load(Ordering::Relaxed)
                || (!to_next
                    && (self.sing.is_enabled()
                        || self.ring_epoch.load(Ordering::Acquire) != start_epoch
                        || self.active_ring_idx.load(Ordering::Acquire) != start_ring_idx))
        };
        let mut offset_frames = 0usize;
        let total_frames = stereo.len() / 2;
        while offset_frames < total_frames {
            if self.shutdown.load(Ordering::Relaxed) {
                return;
            }
            if !to_next
                && (self.sing.is_enabled()
                    || self.ring_epoch.load(Ordering::Acquire) != start_epoch
                    || self.active_ring_idx.load(Ordering::Acquire) != start_ring_idx)
            {
                return;
            }
            let ring = if to_next {
                self.inactive_ring()
            } else {
                self.active_ring()
            };
            let written = ring.push_stereo_interleaved(&stereo[offset_frames * 2..]);
            if written > 0 {
                offset_frames += written;
                if to_next {
                    self.next_ring_frames.store(ring.len(), Ordering::Release);
                } else {
                    self.ring_frames.store(ring.len(), Ordering::Release);
                }
            } else {
                self.ring_space.park_while(
                    || ring.is_full() && !cancelled(),
                    || Duration::from_millis(RING_REFILL_MS),
                );
            }
        }
    }

    pub(super) fn push_separated_batched(
        &self,
        inst: &[f32],
        voc: &[f32],
        epoch_for_chunk: u64,
        batch_buf: &mut Vec<StereoFrame>,
    ) {
        let total = inst.len().min(voc.len()) / 2;
        if total == 0 {
            return;
        }
        let mut offset = 0usize;
        while offset < total {
            if self.sing_epoch.load(Ordering::SeqCst) != epoch_for_chunk
                || !self.sing.is_enabled()
                || self.shutdown.load(Ordering::Relaxed)
            {
                return;
            }
            let end = (offset + RING_PUSH_BATCH_FRAMES).min(total);
            batch_buf.clear();
            for i in offset..end {
                let idx = i * 2;
                batch_buf.push(StereoFrame {
                    inst_l: inst[idx],
                    inst_r: inst[idx + 1],
                    voc_l: voc[idx],
                    voc_r: voc[idx + 1],
                });
            }
            let mut batch_off = 0usize;
            while batch_off < batch_buf.len() {
                if self.sing_epoch.load(Ordering::SeqCst) != epoch_for_chunk
                    || !self.sing.is_enabled()
                    || self.shutdown.load(Ordering::Relaxed)
                {
                    return;
                }
                let ring = self.active_ring();
                let written = ring.push_frames_slice(&batch_buf[batch_off..]);
                if written > 0 {
                    batch_off += written;
                    self.ring_frames.store(ring.len(), Ordering::Release);
                } else {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            offset = end;
        }
    }

    pub(super) fn wait_for_decoder_space(
        &self,
        out_rate: u32,
        gen_id: u64,
        local_seek_seq: u64,
    ) -> bool {
        if self.sing.is_enabled() {
            let Ok(mut pipe) = self.sing_pipe.lock() else {
                return false;
            };
            while pipe.pcm_44100.len() >= SING_MAX_QUEUE_SAMPLES && self.sing.is_enabled() {
                if !self.is_primary_gen_active(gen_id) || self.shutdown.load(Ordering::Relaxed) {
                    return false;
                }
                if self.seek_seq.load(Ordering::SeqCst) != local_seek_seq {
                    return true;
                }
                let Ok((g, _)) = self
                    .sing_pipe_space_cv
                    .wait_timeout(pipe, Duration::from_millis(25))
                else {
                    return false;
                };
                pipe = g;
            }
            return true;
        }

        let high = self.max_buffer_frames(out_rate);
        if self.active_ring().len() < high {
            return true;
        }
        let low = high.saturating_sub((out_rate as usize * RING_REFILL_MS as usize) / 1000);
        self.ring_space.park_while(
            || {
                self.active_ring().len() > low
                    && !self.sing.is_enabled()
                    && self.is_primary_gen_active(gen_id)
                    && !self.shutdown.load(Ordering::Relaxed)
                    && self.seek_seq.load(Ordering::SeqCst) == local_seek_seq
            },
            || {
                Duration::from_millis(if self.paused.load(Ordering::Relaxed) {
                    RING_PAUSED_RECHECK_MS
                } else {
                    RING_REFILL_MS
                })
            },
        );
        self.is_primary_gen_active(gen_id) && !self.shutdown.load(Ordering::Relaxed)
    }

    pub(super) fn reset_clock(&self, pos_ms: u64) {
        self.anchor_pos_ms.store(pos_ms, Ordering::SeqCst);
        self.played_frames.store(0, Ordering::SeqCst);
        self.position_ms.store(pos_ms, Ordering::SeqCst);
    }

    pub(super) fn current_clock_ms(&self) -> u64 {
        let rate = u64::from(self.out_sample_rate.load(Ordering::Relaxed).max(1));
        let frames = self.played_frames.load(Ordering::Relaxed);
        let anchor = self.anchor_pos_ms.load(Ordering::Relaxed);
        anchor.saturating_add((frames.saturating_mul(1000)) / rate)
    }
}
