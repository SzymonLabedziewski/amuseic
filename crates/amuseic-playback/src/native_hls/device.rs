use super::ring::StereoFrame;
use super::shared::{SharedAudio, soft_clip_crossfade, u8_to_state};
use crate::eq::EqAudioProcessor;
use crate::traits::{BackendState, CrossfadeCurve};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const RT_LOCAL_BUF_FRAMES: usize = 8192;

#[inline]
fn apple_music_fade_out_gain(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    (10.0_f32.powf(1.0 - u) - 1.0) / 9.0
}

#[inline]
fn apple_music_fade_in_gain(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    (1.0 + u).log2()
}

#[inline(always)]
fn write_out_frame(out: &mut [f32], base: usize, channels: usize, l: f32, r: f32) {
    if channels == 1 {
        out[base] = (0.5 * (l + r)).clamp(-1.0, 1.0);
    } else {
        out[base] = l;
        out[base + 1] = r;
        for ch in 2..channels {
            out[base + ch] = 0.0;
        }
    }
}

#[cfg(target_os = "macos")]
fn should_match_hw_sample_rate(shared: &SharedAudio) -> bool {
    // On macOS (especially macOS 15 Sequoia), mutating CoreAudio's nominal
    // sample rate per track can stall or drop AudioUnit callbacks on built-in
    // speakers, AirPods, and virtual devices. Keep the hardware's current rate
    // (resampling in software) unless Dolby passthrough is active or the user
    // explicitly opts in via AMUSEIC_MACOS_MATCH_SAMPLE_RATE=1.
    shared.passthrough_active.load(Ordering::Relaxed)
        || std::env::var("AMUSEIC_MACOS_MATCH_SAMPLE_RATE")
            .is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"))
}

#[cfg(not(target_os = "macos"))]
fn should_match_hw_sample_rate(_shared: &SharedAudio) -> bool {
    true
}

fn build_output_stream_for_rate(
    device: &cpal::Device,
    desired_rate: u32,
    shared: &Arc<SharedAudio>,
    stream_errored: &Arc<AtomicBool>,
    callback_ticks: &Arc<AtomicU64>,
) -> Option<(cpal::Stream, u32)> {
    let default_cfg = device.default_output_config().ok()?;
    let default_channels = default_cfg.channels();
    let default_rate = default_cfg.sample_rate();
    let match_rate = should_match_hw_sample_rate(shared);
    let effective_desired = if match_rate && desired_rate >= 44_100 {
        desired_rate
    } else {
        0
    };
    let mut target_rate = default_rate;
    #[allow(unused_mut)]
    let mut chosen_buffer_size = cpal::BufferSize::Default;
    #[cfg(not(target_os = "macos"))]
    let preferred_frames: u32 = 1024;

    if let Ok(configs) = device.supported_output_configs() {
        for r in configs {
            if r.sample_format() != cpal::SampleFormat::F32 || r.channels() != default_channels {
                continue;
            }
            let rate_ok = if effective_desired >= 44_100 {
                r.min_sample_rate() <= effective_desired && effective_desired <= r.max_sample_rate()
            } else {
                r.min_sample_rate() <= target_rate && target_rate <= r.max_sample_rate()
            };
            if rate_ok {
                if effective_desired >= 44_100 {
                    target_rate = effective_desired;
                }
                #[cfg(not(target_os = "macos"))]
                if let cpal::SupportedBufferSize::Range { min, max } = r.buffer_size() {
                    if *min <= preferred_frames && preferred_frames <= *max {
                        chosen_buffer_size = cpal::BufferSize::Fixed(preferred_frames);
                    }
                }
                break;
            }
        }
    }

    let mut candidates: Vec<cpal::StreamConfig> = Vec::with_capacity(3);
    candidates.push(cpal::StreamConfig {
        channels: default_channels,
        sample_rate: target_rate,
        buffer_size: chosen_buffer_size,
    });
    if matches!(chosen_buffer_size, cpal::BufferSize::Fixed(_)) {
        candidates.push(cpal::StreamConfig {
            channels: default_channels,
            sample_rate: target_rate,
            buffer_size: cpal::BufferSize::Default,
        });
    }
    if target_rate != default_rate {
        candidates.push(cpal::StreamConfig {
            channels: default_channels,
            sample_rate: default_rate,
            buffer_size: cpal::BufferSize::Default,
        });
    }

    for stream_config in candidates {
        let actual_rate = stream_config.sample_rate;
        let buf_desc = stream_config.buffer_size;
        stream_errored.store(false, Ordering::Release);
        match build_output_stream_with_config(
            device,
            stream_config,
            desired_rate,
            shared,
            stream_errored,
            callback_ticks,
        ) {
            Ok(stream) => return Some((stream, actual_rate)),
            Err(err) => {
                tracing::warn!(
                    "cpal output stream init failed (rate={} Hz, ch={}, buf={:?}): {err}",
                    actual_rate,
                    default_channels,
                    buf_desc
                );
                eprintln!(
                    "[amuseic-audio] output stream init failed (rate={} Hz, ch={}, buf={:?}): {err}",
                    actual_rate, default_channels, buf_desc
                );
            }
        }
    }
    None
}

fn build_output_stream_with_config(
    device: &cpal::Device,
    stream_config: cpal::StreamConfig,
    desired_rate: u32,
    shared: &Arc<SharedAudio>,
    stream_errored: &Arc<AtomicBool>,
    callback_ticks: &Arc<AtomicU64>,
) -> Result<cpal::Stream, String> {
    let target_rate = stream_config.sample_rate;
    let channels = usize::from(stream_config.channels).max(1);
    let buf_desc = stream_config.buffer_size;

    let cb_shared = Arc::clone(shared);
    let cb_ticks = Arc::clone(callback_ticks);
    let err_flag = Arc::clone(stream_errored);
    let err_cb = move |err| {
        tracing::warn!("cpal output stream error: {err}");
        eprintln!("[amuseic-audio] output stream error: {err}");
        err_flag.store(true, Ordering::Release);
    };
    let mut eq_proc = EqAudioProcessor::new();
    let mut local_frames: Vec<StereoFrame> = vec![StereoFrame::default(); RT_LOCAL_BUF_FRAMES];
    let mut local_next: Vec<StereoFrame> = vec![StereoFrame::default(); RT_LOCAL_BUF_FRAMES];
    let mut local_flush_epochs: [u64; 2] = [
        shared.rings[0].flush_epoch.load(Ordering::Acquire),
        shared.rings[1].flush_epoch.load(Ordering::Acquire),
    ];
    /// Maps a linear `[0.0, 1.0]` UI slider position to a logarithmic (dB) amplitude gain.
    #[inline]
    fn slider_to_log_gain(slider: f32, db_range: f32) -> f32 {
        let v = slider.clamp(0.0, 1.0);
        if v <= 0.0 {
            0.0
        } else if v >= 1.0 {
            1.0
        } else {
            10.0f32.powf((v - 1.0) * (db_range / 20.0))
        }
    }

    #[inline]
    fn slider_to_volume_gain(slider: f32) -> f32 {
        slider_to_log_gain(slider, 60.0)
    }

    #[inline]
    fn slider_to_vocal_gain(slider: f32) -> f32 {
        slider.clamp(0.0, 1.0)
    }

    let mut smooth_vol =
        slider_to_volume_gain(f32::from_bits(shared.volume.load(Ordering::Relaxed)));
    let mut smooth_voc = 1.0f32;
    let mut smooth_sc = 1.0f32;
    shared.cast_tap.set_sample_rate(target_rate);
    let mut sc_meter = crate::sound_check::SoundCheckMeter::new(target_rate);
    // yourLyrics' loudness analyzer (C++), fed the pre-volume mono mix so the
    // backdrop pulse does not depend on the volume slider. Everything it needs
    // is allocated here, never in the callback.
    let mut backdrop_loudness = crate::loudness::LoudnessAnalyzer::new();
    let mut mono_tap: Vec<f32> = vec![0.0; RT_LOCAL_BUF_FRAMES];
    let mut last_sc_seq = shared.sound_check_track_seq.load(Ordering::Relaxed);
    let mut gate_gain = 0.0f32;
    let mut last_l = 0.0f32;
    let mut last_r = 0.0f32;
    let mut last_epoch = shared.ring_epoch.load(Ordering::Relaxed);
    let ramp_step = 1.0 / ((target_rate as f32) * 0.005).max(1.0);
    let vol_alpha = 1.0 - (-1.0 / ((target_rate as f32) * 0.008).max(1.0)).exp();
    let voc_alpha = 1.0 - (-1.0 / ((target_rate as f32) * 0.012).max(1.0)).exp();
    let sc_alpha = 1.0 - (-1.0 / ((target_rate as f32) * 0.080).max(1.0)).exp();
    let anti_click = ((u64::from(target_rate) * 20) / 1000).max(1) as f32;
    let cf_lp_alpha =
        1.0 - (-2.0 * std::f32::consts::PI * 150.0 / (target_rate as f32).max(1.0)).exp();
    let cf_env_alpha = 1.0 - (-1.0 / ((target_rate as f32) * 0.120).max(1.0)).exp();
    let post_cf_alpha = 1.0 - (-1.0 / ((target_rate as f32) * 0.450).max(1.0)).exp();
    let mut lp_a_l = 0.0f32;
    let mut lp_a_r = 0.0f32;
    let mut lp_b_l = 0.0f32;
    let mut lp_b_r = 0.0f32;
    let mut cf_env_a = 0.0f32;
    let mut cf_env_b = 0.0f32;
    let mut post_cf_gain = 1.0f32;
    let mut last_cf_in_gain = 1.0f32;
    let mut active_cf_origin_ms = 0u64;
    let mut tail_rms_pow = 0.0f32;
    let mut tail_quiet_frames = 0u64;
    let tail_quiet_threshold = (u64::from(target_rate) * 280) / 1000;

    let stream = device
        .build_output_stream(
            stream_config,
            move |out: &mut [f32], _| {
                cb_ticks.fetch_add(1, Ordering::Relaxed);
                let total_needed = out.len() / channels;
                let cur_epoch = cb_shared.ring_epoch.load(Ordering::Relaxed);
                if cur_epoch != last_epoch {
                    eq_proc.reset();
                    last_epoch = cur_epoch;
                    gate_gain = 0.0;
                }

                cb_shared.rings[0].apply_flush(&mut local_flush_epochs[0]);
                cb_shared.rings[1].apply_flush(&mut local_flush_epochs[1]);

                let paused = cb_shared.paused.load(Ordering::Relaxed)
                    || cb_shared.seeking.load(Ordering::Relaxed);
                if paused {
                    if gate_gain > 0.0 || last_l.abs() > 1e-5 || last_r.abs() > 1e-5 {
                        for f in 0..total_needed {
                            let base = f * channels;
                            last_l *= 0.985;
                            last_r *= 0.985;
                            gate_gain = (gate_gain - ramp_step).max(0.0);
                            write_out_frame(out, base, channels, last_l, last_r);
                        }
                        if last_l.abs() <= 1e-5 {
                            last_l = 0.0;
                        }
                        if last_r.abs() <= 1e-5 {
                            last_r = 0.0;
                        }
                    } else {
                        out.fill(0.0);
                    }
                    return;
                }

                let target_vol =
                    slider_to_volume_gain(f32::from_bits(cb_shared.volume.load(Ordering::Relaxed)));
                let target_voc = if cb_shared.sing.is_enabled() {
                    slider_to_vocal_gain(cb_shared.sing.vocal_level())
                } else {
                    1.0
                };
                let eq_on = cb_shared.eq.is_enabled();
                let sc_on = cb_shared.sound_check_enabled.load(Ordering::Relaxed);
                let sc_seq = cb_shared.sound_check_track_seq.load(Ordering::Relaxed);
                if sc_seq != last_sc_seq {
                    last_sc_seq = sc_seq;
                    sc_meter.reset();
                }

                let mut out_frame_offset = 0usize;
                while out_frame_offset < total_needed {
                    let frames_needed = (total_needed - out_frame_offset).min(RT_LOCAL_BUF_FRAMES);

                    let cur_idx = cb_shared.active_ring_idx.load(Ordering::Acquire) & 1;
                    let nxt_idx = cur_idx ^ 1;
                    let cur_ring = &cb_shared.rings[cur_idx];
                    let nxt_ring = &cb_shared.rings[nxt_idx];

                    let eof = cb_shared.decode_eof.load(Ordering::Relaxed);
                    let gapless_on = cb_shared.gapless_enabled.load(Ordering::Relaxed);
                    let next_ready = cb_shared.next_ready.load(Ordering::Acquire);
                    let cf_ms = cb_shared.effective_crossfade_ms();
                    let cf_total_target = if cf_ms > 0 {
                        ((cf_ms * u64::from(target_rate)) / 1000).max(1)
                    } else {
                        0
                    };

                    let cur_avail_before = cur_ring.len();
                    let next_avail = next_ready && !nxt_ring.is_empty();
                    let allow_tail = cb_shared.next_allow_tail_overlap.load(Ordering::Relaxed);
                    if next_avail
                        && (cf_total_target > 0 || allow_tail)
                        && !cb_shared.crossfade_active.load(Ordering::Relaxed)
                    {
                        let cf_mode = cb_shared.crossfade_mode.load(Ordering::Relaxed);
                        let planned_start_ms = if cf_mode == 1 {
                            cb_shared.next_crossfade_start_ms.load(Ordering::Relaxed)
                        } else {
                            0
                        };
                        let cur_pos_ms = cb_shared.current_clock_ms();
                        let cur_dur_ms = cb_shared.duration_ms.load(Ordering::Relaxed);
                        let in_tail_window =
                            cur_dur_ms > 12_000 && cur_pos_ms >= cur_dur_ms.saturating_sub(12_000);
                        let trigger_by_quiet_tail = cf_mode == 1
                            && allow_tail
                            && in_tail_window
                            && tail_quiet_frames >= tail_quiet_threshold;
                        let trigger_by_plan = cf_total_target > 0
                            && planned_start_ms > 0
                            && cur_pos_ms >= planned_start_ms;
                        let trigger_by_eof = cf_total_target > 0
                            && eof
                            && cur_avail_before <= (cf_total_target as usize);
                        let trigger_by_dur = cf_total_target > 0
                            && planned_start_ms == 0
                            && cur_dur_ms > cf_ms
                            && cur_pos_ms >= cur_dur_ms.saturating_sub(cf_ms);
                        if trigger_by_plan
                            || trigger_by_eof
                            || trigger_by_dur
                            || trigger_by_quiet_tail
                        {
                            let curve = if trigger_by_quiet_tail
                                && (cf_total_target == 0 || !trigger_by_plan)
                            {
                                CrossfadeCurve::NaturalOverlap
                            } else if cf_mode == 1 {
                                CrossfadeCurve::from_u8(
                                    cb_shared.next_crossfade_curve.load(Ordering::Relaxed),
                                )
                            } else {
                                CrossfadeCurve::EqualPower
                            };
                            cb_shared
                                .active_crossfade_curve
                                .store(curve.to_u8(), Ordering::Relaxed);
                            let out_e = if cf_mode == 1 {
                                cb_shared.next_cf_out_exp.load(Ordering::Relaxed)
                            } else {
                                1.0f32.to_bits()
                            };
                            let in_e = if cf_mode == 1 {
                                cb_shared.next_cf_in_exp.load(Ordering::Relaxed)
                            } else {
                                1.0f32.to_bits()
                            };
                            let in_ratio = if cf_mode == 1 {
                                let planned = f32::from_bits(
                                    cb_shared.next_cf_in_fade_ratio.load(Ordering::Relaxed),
                                );
                                if planned_start_ms == 0
                                    && cb_shared.next_intro_quiet.load(Ordering::Relaxed)
                                    && curve != CrossfadeCurve::SmoothDip
                                {
                                    planned.min(0.60).to_bits()
                                } else {
                                    planned.to_bits()
                                }
                            } else {
                                1.0f32.to_bits()
                            };
                            let b_swap = if cf_mode == 1 {
                                cb_shared.next_cf_bass_swap.load(Ordering::Relaxed)
                            } else {
                                0.0f32.to_bits()
                            };
                            let r_gain = if cf_mode == 1 {
                                cb_shared.next_cf_rel_gain.load(Ordering::Relaxed)
                            } else {
                                1.0f32.to_bits()
                            };
                            cb_shared.active_cf_out_exp.store(out_e, Ordering::Relaxed);
                            cb_shared.active_cf_in_exp.store(in_e, Ordering::Relaxed);
                            cb_shared
                                .active_cf_in_fade_ratio
                                .store(in_ratio, Ordering::Relaxed);
                            cb_shared
                                .active_cf_bass_swap
                                .store(b_swap, Ordering::Relaxed);
                            cb_shared
                                .active_cf_rel_gain
                                .store(r_gain, Ordering::Relaxed);
                            cb_shared.active_cf_lead_start_ms.store(
                                cb_shared.next_cf_lead_start_ms.load(Ordering::Relaxed),
                                Ordering::Relaxed,
                            );
                            cb_shared.active_cf_lead_end_ms.store(
                                cb_shared.next_cf_lead_end_ms.load(Ordering::Relaxed),
                                Ordering::Relaxed,
                            );
                            cb_shared.active_cf_lead_applied.store(
                                cb_shared.next_cf_lead_applied.load(Ordering::Relaxed),
                                Ordering::Relaxed,
                            );
                            cb_shared.active_cf_follow_start_ms.store(
                                cb_shared.next_cf_follow_start_ms.load(Ordering::Relaxed),
                                Ordering::Relaxed,
                            );
                            cb_shared.active_cf_follow_end_ms.store(
                                cb_shared.next_cf_follow_end_ms.load(Ordering::Relaxed),
                                Ordering::Relaxed,
                            );
                            cb_shared.active_cf_follow_applied.store(
                                cb_shared.next_cf_follow_applied.load(Ordering::Relaxed),
                                Ordering::Relaxed,
                            );
                            active_cf_origin_ms = cur_pos_ms;
                            lp_a_l = 0.0;
                            lp_a_r = 0.0;
                            lp_b_l = 0.0;
                            lp_b_r = 0.0;
                            cf_env_a = 0.0;
                            cf_env_b = 0.0;
                            last_cf_in_gain = 0.0;
                            tail_quiet_frames = 0;
                            let fallback_tail_frames = (u64::from(target_rate) * 6).max(1);
                            let eff_target = if cf_total_target > 0 {
                                cf_total_target
                            } else {
                                fallback_tail_frames
                            };
                            let total_frames = if eof {
                                (cur_avail_before as u64).max(1).min(eff_target)
                            } else {
                                eff_target
                            };
                            cb_shared.crossfade_active.store(true, Ordering::Relaxed);
                            cb_shared.crossfade_frame.store(0, Ordering::Relaxed);
                            cb_shared
                                .crossfade_total_frames
                                .store(total_frames, Ordering::Relaxed);
                            cb_shared.next_elapsed_frames.store(0, Ordering::Relaxed);
                        }
                    }

                    let mut popped = cur_ring.pop_into(
                        &mut local_frames[..frames_needed],
                        &mut local_flush_epochs[cur_idx],
                    );
                    let cf_was_active = cb_shared.crossfade_active.load(Ordering::Relaxed);

                    let mut cf_count = 0usize;
                    let mut cf_start_frame = 0u64;
                    let mut cf_total_frames = 1u64;
                    let mut cf_curve = CrossfadeCurve::EqualPower;
                    let mut cf_out_exp = 1.0f32;
                    let mut cf_in_exp = 1.0f32;
                    let mut cf_in_fade_ratio = 1.0f32;
                    let mut cf_bass_swap = 0.75f32;
                    let mut cf_rel_gain = 1.0f32;
                    let mut cf_finished = false;
                    let mut next_popped = 0usize;

                    if popped > 0 && cf_was_active {
                        cf_count = popped;
                        cf_start_frame = cb_shared
                            .crossfade_frame
                            .fetch_add(popped as u64, Ordering::Relaxed);
                        cf_total_frames = cb_shared
                            .crossfade_total_frames
                            .load(Ordering::Relaxed)
                            .max(1);
                        cf_curve = CrossfadeCurve::from_u8(
                            cb_shared.active_crossfade_curve.load(Ordering::Relaxed),
                        );
                        cf_out_exp =
                            f32::from_bits(cb_shared.active_cf_out_exp.load(Ordering::Relaxed))
                                .clamp(0.60, 1.85);
                        cf_in_exp =
                            f32::from_bits(cb_shared.active_cf_in_exp.load(Ordering::Relaxed))
                                .clamp(0.60, 1.85);
                        cf_in_fade_ratio = f32::from_bits(
                            cb_shared.active_cf_in_fade_ratio.load(Ordering::Relaxed),
                        )
                        .clamp(0.0, 1.0);
                        cf_bass_swap =
                            f32::from_bits(cb_shared.active_cf_bass_swap.load(Ordering::Relaxed))
                                .clamp(0.0, 1.0);
                        cf_rel_gain =
                            f32::from_bits(cb_shared.active_cf_rel_gain.load(Ordering::Relaxed))
                                .clamp(0.65, 1.50);
                        if cf_start_frame.saturating_add(popped as u64) >= cf_total_frames {
                            cf_finished = true;
                        }
                        if next_ready {
                            next_popped = nxt_ring.pop_into(
                                &mut local_next[..popped],
                                &mut local_flush_epochs[nxt_idx],
                            );
                            cb_shared
                                .next_ring_frames
                                .store(nxt_ring.len(), Ordering::Release);
                            if next_popped > 0 {
                                cb_shared
                                    .next_elapsed_frames
                                    .fetch_add(next_popped as u64, Ordering::Relaxed);
                            }
                        }
                    }

                    let mut promoted_during_cb = false;
                    let mut post_promote_played = 0u64;

                    let next_still_avail = next_ready && !nxt_ring.is_empty();
                    let promote_on_eof = cur_ring.is_empty()
                        && eof
                        && next_still_avail
                        && (gapless_on || cf_was_active);
                    let apple_auto_done = if cf_was_active
                        && cf_curve == CrossfadeCurve::AppleMusicAuto
                    {
                        let lead_applied = cb_shared.active_cf_lead_applied.load(Ordering::Relaxed);
                        if lead_applied {
                            let t_end_ms = active_cf_origin_ms as f32
                                + ((cf_start_frame.saturating_add(popped as u64) as f32) * 1000.0)
                                    / (target_rate.max(1) as f32);
                            let lead_s =
                                cb_shared.active_cf_lead_start_ms.load(Ordering::Relaxed) as f32;
                            let lead_e =
                                cb_shared.active_cf_lead_end_ms.load(Ordering::Relaxed) as f32;
                            let follow_applied =
                                cb_shared.active_cf_follow_applied.load(Ordering::Relaxed);
                            let follow_s =
                                cb_shared.active_cf_follow_start_ms.load(Ordering::Relaxed) as f32;
                            let follow_e =
                                cb_shared.active_cf_follow_end_ms.load(Ordering::Relaxed) as f32;
                            let g_o = if lead_e > lead_s {
                                apple_music_fade_out_gain((t_end_ms - lead_s) / (lead_e - lead_s))
                            } else if t_end_ms >= lead_e {
                                0.0
                            } else {
                                1.0
                            };
                            let g_i = if !follow_applied {
                                1.0
                            } else if follow_e > follow_s {
                                apple_music_fade_in_gain(
                                    (t_end_ms - follow_s) / (follow_e - follow_s),
                                )
                            } else if t_end_ms >= follow_e {
                                1.0
                            } else {
                                0.0
                            };
                            cf_finished || (g_o < 0.05 && g_i > 0.95)
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    let promote_on_cf_done = cf_was_active
                        && next_still_avail
                        && match cf_curve {
                            CrossfadeCurve::NaturalOverlap => false,
                            CrossfadeCurve::AppleMusicAuto => apple_auto_done,
                            _ => cf_finished,
                        };
                    if promote_on_eof || promote_on_cf_done {
                        cb_shared.active_ring_idx.store(nxt_idx, Ordering::Release);
                        cb_shared.sing_epoch.fetch_add(1, Ordering::SeqCst);
                        let elapsed_next_frames = cb_shared
                            .next_trimmed_frames
                            .swap(0, Ordering::Relaxed)
                            .saturating_add(
                                cb_shared.next_elapsed_frames.swap(0, Ordering::Relaxed),
                            );
                        let elapsed_ms =
                            (elapsed_next_frames * 1000) / u64::from(target_rate.max(1));
                        let next_dur = cb_shared.next_duration_ms.load(Ordering::Relaxed);
                        let next_eof = cb_shared.next_decode_eof.load(Ordering::Relaxed);
                        let next_sr = cb_shared.next_src_sample_rate.load(Ordering::Relaxed);
                        let next_bd = cb_shared.next_src_bit_depth.load(Ordering::Relaxed);
                        cb_shared.duration_ms.store(next_dur, Ordering::Relaxed);
                        cb_shared.decode_eof.store(next_eof, Ordering::Relaxed);
                        cb_shared.src_sample_rate.store(next_sr, Ordering::Relaxed);
                        cb_shared.src_bit_depth.store(next_bd, Ordering::Relaxed);
                        cb_shared.reset_clock(elapsed_ms);
                        cb_shared.next_ready.store(false, Ordering::Release);
                        cb_shared.crossfade_active.store(false, Ordering::Relaxed);
                        cb_shared.crossfade_frame.store(0, Ordering::Relaxed);
                        cb_shared.natural_overlap.store(false, Ordering::Relaxed);
                        cb_shared
                            .next_crossfade_start_ms
                            .store(0, Ordering::Relaxed);
                        cb_shared.active_crossfade_curve.store(0, Ordering::Relaxed);
                        let promoted_gen = cb_shared.next_gen.load(Ordering::Relaxed);
                        cb_shared
                            .promoted_next_gen
                            .store(promoted_gen, Ordering::SeqCst);
                        let next_db_bits = cb_shared
                            .next_loudness_db
                            .swap(f32::NAN.to_bits(), Ordering::Relaxed);
                        cb_shared
                            .current_loudness_db
                            .store(next_db_bits, Ordering::Relaxed);
                        sc_meter.reset();
                        if cf_was_active && last_cf_in_gain.is_finite() {
                            post_cf_gain = last_cf_in_gain.clamp(0.25, 1.50);
                        } else {
                            post_cf_gain = 1.0;
                        }
                        cb_shared.transition_pending.store(true, Ordering::SeqCst);
                        cb_shared.next_ring_frames.store(0, Ordering::Release);
                        tail_rms_pow = 0.0;
                        tail_quiet_frames = 0;
                        promoted_during_cb = true;

                        let post_need = frames_needed.saturating_sub(popped);
                        if post_need > 0 {
                            let extra = nxt_ring.pop_into(
                                &mut local_frames[popped..popped + post_need],
                                &mut local_flush_epochs[nxt_idx],
                            );
                            popped += extra;
                            post_promote_played = extra as u64;
                        }
                        cb_shared
                            .ring_frames
                            .store(nxt_ring.len(), Ordering::Release);
                    } else {
                        cb_shared
                            .ring_frames
                            .store(cur_ring.len(), Ordering::Release);
                    }

                    let known_db =
                        f32::from_bits(cb_shared.current_loudness_db.load(Ordering::Relaxed));
                    let has_known_db = known_db.is_finite();
                    let next_known_db =
                        f32::from_bits(cb_shared.next_loudness_db.load(Ordering::Relaxed));

                    // Dolby passthrough carries an IEC 61937 bitstream: any gain, EQ or
                    // ramp would corrupt it, so always take the raw copy path.
                    let passthrough = cb_shared.passthrough_active.load(Ordering::Relaxed);
                    let cast_active = cb_shared.cast_tap.is_active();
                    let fast_bit_perfect = if cast_active {
                        false
                    } else if passthrough {
                        popped == frames_needed && cf_count == 0 && channels == 2
                    } else {
                        popped == frames_needed
                            && cf_count == 0
                            && !eq_on
                            && !sc_on
                            && (smooth_sc - 1.0).abs() < 1e-6
                            && !cb_shared.sing.is_enabled()
                            && channels == 2
                            && (smooth_vol - 1.0).abs() < 1e-6
                            && (target_vol - 1.0).abs() < 1e-6
                            && (post_cf_gain - 1.0).abs() < 1e-5
                            && gate_gain >= 1.0
                    };

                    let track_tail_rms = next_ready
                        && !cf_was_active
                        && cb_shared.crossfade_mode.load(Ordering::Relaxed) == 1
                        && {
                            let d = cb_shared.duration_ms.load(Ordering::Relaxed);
                            d > 12_000 && cb_shared.current_clock_ms() >= d.saturating_sub(12_000)
                        };
                    if track_tail_rms && popped > 0 {
                        for fr in &local_frames[..popped] {
                            let p = 0.5 * (fr.inst_l * fr.inst_l + fr.inst_r * fr.inst_r);
                            tail_rms_pow += (p - tail_rms_pow) * cf_env_alpha;
                            if tail_rms_pow < 0.0030 {
                                tail_quiet_frames = tail_quiet_frames.saturating_add(1);
                            } else {
                                tail_quiet_frames = 0;
                            }
                        }
                    } else if !track_tail_rms {
                        tail_quiet_frames = 0;
                    }

                    if fast_bit_perfect {
                        let out_slice =
                            &mut out[out_frame_offset * 2..(out_frame_offset + frames_needed) * 2];
                        let src_slice = &local_frames[..frames_needed];
                        for (i, (dst_pair, fr)) in out_slice
                            .as_chunks_mut::<2>()
                            .0
                            .iter_mut()
                            .zip(src_slice.iter())
                            .enumerate()
                        {
                            dst_pair[0] = fr.inst_l;
                            dst_pair[1] = fr.inst_r;
                            // A Dolby passthrough stream is a bitstream, not audio.
                            mono_tap[i] = if passthrough {
                                0.0
                            } else {
                                0.5 * (fr.inst_l + fr.inst_r)
                            };
                        }
                        if let Some(last) = src_slice.last() {
                            last_l = last.inst_l;
                            last_r = last.inst_r;
                        }
                    } else {
                        for f in 0..frames_needed {
                            let base = (out_frame_offset + f) * channels;
                            if f < popped {
                                let fr = local_frames[f];
                                smooth_vol += (target_vol - smooth_vol) * vol_alpha;
                                if (target_vol - smooth_vol).abs() < 1e-5 {
                                    smooth_vol = target_vol;
                                }
                                smooth_voc += (target_voc - smooth_voc) * voc_alpha;
                                gate_gain = (gate_gain + ramp_step).min(1.0);

                                if sc_on && !has_known_db {
                                    sc_meter.process_frame(
                                        fr.inst_l + smooth_voc * fr.voc_l,
                                        fr.inst_r + smooth_voc * fr.voc_r,
                                    );
                                }
                                let target_sc = if !sc_on {
                                    1.0
                                } else if has_known_db {
                                    crate::sound_check::loudness_db_to_gain(known_db)
                                } else {
                                    sc_meter.current_gain()
                                };
                                smooth_sc += (target_sc - smooth_sc) * sc_alpha;
                                if (target_sc - smooth_sc).abs() < 1e-5 {
                                    smooth_sc = target_sc;
                                }

                                let is_cf_sample = f < cf_count;
                                let has_voc_stem = fr.voc_l != 0.0 || fr.voc_r != 0.0;
                                let bit_perfect = !is_cf_sample
                                    && !eq_on
                                    && !sc_on
                                    && (smooth_sc - 1.0).abs() < 1e-6
                                    && !has_voc_stem
                                    && (smooth_vol - 1.0).abs() < 1e-6
                                    && (target_vol - 1.0).abs() < 1e-6
                                    && (post_cf_gain - 1.0).abs() < 1e-5
                                    && gate_gain >= 1.0;

                                let (out_l, out_r) = if bit_perfect {
                                    mono_tap[f] = 0.5 * (fr.inst_l + fr.inst_r);
                                    (fr.inst_l, fr.inst_r)
                                } else {
                                    let mut l = fr.inst_l + smooth_voc * fr.voc_l;
                                    let mut r = fr.inst_r + smooth_voc * fr.voc_r;
                                    let use_soft_knee = is_cf_sample || has_voc_stem;

                                    if !is_cf_sample && (post_cf_gain - 1.0).abs() >= 1e-5 {
                                        post_cf_gain += (1.0 - post_cf_gain) * post_cf_alpha;
                                        if (1.0 - post_cf_gain).abs() < 1e-5 {
                                            post_cf_gain = 1.0;
                                        }
                                        l *= post_cf_gain;
                                        r *= post_cf_gain;
                                    }

                                    if is_cf_sample {
                                        let cf_f = cf_start_frame + (f as u64);
                                        let t =
                                            (cf_f as f32 / cf_total_frames as f32).clamp(0.0, 1.0);
                                        let (mut g_out_mid, mut g_in_mid) = match cf_curve {
                                            CrossfadeCurve::AppleMusicAuto => {
                                                let t_ms = active_cf_origin_ms as f32
                                                    + (cf_f as f32 * 1000.0)
                                                        / (target_rate.max(1) as f32);
                                                let lead_applied = cb_shared
                                                    .active_cf_lead_applied
                                                    .load(Ordering::Relaxed);
                                                let g_o = if !lead_applied {
                                                    1.0
                                                } else {
                                                    let lead_s = cb_shared
                                                        .active_cf_lead_start_ms
                                                        .load(Ordering::Relaxed)
                                                        as f32;
                                                    let lead_e = cb_shared
                                                        .active_cf_lead_end_ms
                                                        .load(Ordering::Relaxed)
                                                        as f32;
                                                    if lead_e > lead_s {
                                                        apple_music_fade_out_gain(
                                                            (t_ms - lead_s) / (lead_e - lead_s),
                                                        )
                                                    } else if t_ms >= lead_e {
                                                        0.0
                                                    } else {
                                                        1.0
                                                    }
                                                };
                                                let follow_applied = cb_shared
                                                    .active_cf_follow_applied
                                                    .load(Ordering::Relaxed);
                                                let g_i = if !follow_applied {
                                                    let ac =
                                                        (cf_f as f32 / anti_click).clamp(0.0, 1.0);
                                                    0.5 * (1.0 - (std::f32::consts::PI * ac).cos())
                                                } else {
                                                    let follow_s = cb_shared
                                                        .active_cf_follow_start_ms
                                                        .load(Ordering::Relaxed)
                                                        as f32;
                                                    let follow_e = cb_shared
                                                        .active_cf_follow_end_ms
                                                        .load(Ordering::Relaxed)
                                                        as f32;
                                                    if follow_e > follow_s {
                                                        apple_music_fade_in_gain(
                                                            (t_ms - follow_s)
                                                                / (follow_e - follow_s),
                                                        )
                                                    } else if t_ms >= follow_e {
                                                        1.0
                                                    } else {
                                                        0.0
                                                    }
                                                };
                                                (g_o, g_i)
                                            }
                                            CrossfadeCurve::NaturalOverlap => {
                                                let ac = (cf_f as f32 / anti_click).clamp(0.0, 1.0);
                                                let g_i =
                                                    0.5 * (1.0 - (std::f32::consts::PI * ac).cos());
                                                (1.0, g_i)
                                            }
                                            CrossfadeCurve::SmoothDip => {
                                                let out_u =
                                                    (t / 0.85).clamp(0.0, 1.0).powf(cf_out_exp);
                                                let g_o = 0.5
                                                    * (1.0 + (std::f32::consts::PI * out_u).cos());
                                                let g_i = if cf_in_fade_ratio <= 0.01 {
                                                    let ac =
                                                        (cf_f as f32 / anti_click).clamp(0.0, 1.0);
                                                    0.5 * (1.0 - (std::f32::consts::PI * ac).cos())
                                                } else {
                                                    let in_u = (t / cf_in_fade_ratio)
                                                        .clamp(0.0, 1.0)
                                                        .powf(cf_in_exp);
                                                    0.5 * (1.0
                                                        - (std::f32::consts::PI * in_u).cos())
                                                };
                                                (g_o, g_i)
                                            }
                                            CrossfadeCurve::SoftIntro
                                            | CrossfadeCurve::NaturalOutro
                                            | CrossfadeCurve::EqualPower => {
                                                let t_o = t.powf(cf_out_exp);
                                                let g_o = (t_o * std::f32::consts::FRAC_PI_2).cos();
                                                let g_i = if cf_in_fade_ratio <= 0.01 {
                                                    let ac =
                                                        (cf_f as f32 / anti_click).clamp(0.0, 1.0);
                                                    0.5 * (1.0 - (std::f32::consts::PI * ac).cos())
                                                } else {
                                                    let t_i = (t / cf_in_fade_ratio)
                                                        .clamp(0.0, 1.0)
                                                        .powf(cf_in_exp);
                                                    (t_i * std::f32::consts::FRAC_PI_2).sin()
                                                };
                                                (g_o, g_i)
                                            }
                                        };
                                        if f < next_popped {
                                            let nfr = local_next[f];
                                            let next_sc_rel = if sc_on && next_known_db.is_finite()
                                            {
                                                crate::sound_check::loudness_db_to_gain(
                                                    next_known_db,
                                                ) / smooth_sc.max(1e-4)
                                            } else {
                                                let _ = cf_rel_gain;
                                                1.0
                                            };
                                            let nb_l = nfr.inst_l * next_sc_rel;
                                            let nb_r = nfr.inst_r * next_sc_rel;

                                            if matches!(
                                                cf_curve,
                                                CrossfadeCurve::NaturalOverlap
                                                    | CrossfadeCurve::AppleMusicAuto
                                            ) {
                                                last_cf_in_gain = g_in_mid * next_sc_rel;
                                                l = l * g_out_mid + nb_l * g_in_mid;
                                                r = r * g_out_mid + nb_r * g_in_mid;
                                            } else {
                                                let a_pow = 0.5 * (l * l + r * r);
                                                let b_pow = 0.5 * (nb_l * nb_l + nb_r * nb_r);
                                                cf_env_a += (a_pow - cf_env_a) * cf_env_alpha;
                                                cf_env_b += (b_pow - cf_env_b) * cf_env_alpha;
                                                let rms_a = cf_env_a.sqrt();
                                                let rms_b = cf_env_b.sqrt();

                                                if rms_a < 0.035 && t > 0.12 {
                                                    let boost = ((0.035 - rms_a) / 0.035)
                                                        .clamp(0.0, 1.0)
                                                        * (t * 1.4).min(0.85);
                                                    g_in_mid = (g_in_mid
                                                        + boost * (1.0 - g_in_mid))
                                                        .clamp(0.0, 1.0);
                                                }
                                                if rms_a > 0.14 && rms_b > 0.14 {
                                                    let clash = ((rms_a.min(rms_b) - 0.14) / 0.24)
                                                        .clamp(0.0, 1.0)
                                                        * t;
                                                    g_out_mid *= 1.0 - 0.35 * clash;
                                                }

                                                lp_a_l += (l - lp_a_l) * cf_lp_alpha;
                                                lp_a_r += (r - lp_a_r) * cf_lp_alpha;
                                                let hi_a_l = l - lp_a_l;
                                                let hi_a_r = r - lp_a_r;

                                                lp_b_l += (nb_l - lp_b_l) * cf_lp_alpha;
                                                lp_b_r += (nb_r - lp_b_r) * cf_lp_alpha;
                                                let hi_b_l = nb_l - lp_b_l;
                                                let hi_b_r = nb_r - lp_b_r;

                                                let g_out_lo_swap = ((t / 0.58).clamp(0.0, 1.0)
                                                    * std::f32::consts::FRAC_PI_2)
                                                    .cos();
                                                let g_out_lo = g_out_mid * (1.0 - cf_bass_swap)
                                                    + g_out_lo_swap * cf_bass_swap;
                                                let g_in_lo = if cf_in_fade_ratio <= 0.01 {
                                                    g_in_mid
                                                } else {
                                                    let g_in_lo_swap = (((t - 0.30) / 0.58)
                                                        .clamp(0.0, 1.0)
                                                        * std::f32::consts::FRAC_PI_2)
                                                        .sin();
                                                    g_in_mid * (1.0 - cf_bass_swap)
                                                        + g_in_lo_swap * cf_bass_swap
                                                };

                                                last_cf_in_gain = g_in_mid * next_sc_rel;
                                                l = (hi_a_l * g_out_mid + lp_a_l * g_out_lo)
                                                    + (hi_b_l * g_in_mid + lp_b_l * g_in_lo);
                                                r = (hi_a_r * g_out_mid + lp_a_r * g_out_lo)
                                                    + (hi_b_r * g_in_mid + lp_b_r * g_in_lo);
                                            }
                                        } else {
                                            l *= g_out_mid;
                                            r *= g_out_mid;
                                        }
                                    }

                                    (l, r) =
                                        eq_proc.process_stereo(&cb_shared.eq, target_rate, l, r);
                                    mono_tap[f] = 0.5 * (l + r);
                                    if cast_active {
                                        let cast_gain = smooth_sc * gate_gain;
                                        let (cl, cr) = if use_soft_knee {
                                            (
                                                soft_clip_crossfade(l * cast_gain),
                                                soft_clip_crossfade(r * cast_gain),
                                            )
                                        } else {
                                            (
                                                (l * cast_gain).clamp(-1.0, 1.0),
                                                (r * cast_gain).clamp(-1.0, 1.0),
                                            )
                                        };
                                        cb_shared.cast_tap.push_stereo_f32(cl, cr);
                                        (0.0, 0.0)
                                    } else {
                                        let gain = smooth_vol * smooth_sc * gate_gain;
                                        if use_soft_knee {
                                            (
                                                soft_clip_crossfade(l * gain),
                                                soft_clip_crossfade(r * gain),
                                            )
                                        } else {
                                            (
                                                (l * gain).clamp(-1.0, 1.0),
                                                (r * gain).clamp(-1.0, 1.0),
                                            )
                                        }
                                    }
                                };
                                if bit_perfect && cast_active {
                                    cb_shared.cast_tap.push_stereo_f32(out_l, out_r);
                                }
                                let (local_l, local_r) = if cast_active {
                                    (0.0, 0.0)
                                } else {
                                    (out_l, out_r)
                                };
                                last_l = local_l;
                                last_r = local_r;

                                write_out_frame(out, base, channels, local_l, local_r);
                            } else {
                                last_l *= 0.985;
                                last_r *= 0.985;
                                gate_gain = 0.0;
                                mono_tap[f] = 0.0;
                                if cast_active {
                                    cb_shared.cast_tap.push_stereo_f32(0.0, 0.0);
                                    write_out_frame(out, base, channels, 0.0, 0.0);
                                } else {
                                    write_out_frame(out, base, channels, last_l, last_r);
                                }
                            }
                        }
                    }

                    if let Some(lanes) = backdrop_loudness
                        .ingest_mono(&mono_tap[..frames_needed], target_rate as f64)
                    {
                        crate::loudness::publish(lanes);
                    }

                    if popped < frames_needed && !eof {
                        cb_shared.underrun_events.fetch_add(1, Ordering::Relaxed);
                        if cb_shared.sing.is_enabled() && cur_ring.is_empty() {
                            cb_shared.seeking.store(true, Ordering::SeqCst);
                        }
                    }
                    if promoted_during_cb {
                        cb_shared
                            .played_frames
                            .store(post_promote_played, Ordering::Relaxed);
                    } else if popped > 0 {
                        cb_shared
                            .played_frames
                            .fetch_add(popped as u64, Ordering::Relaxed);
                    }

                    out_frame_offset += frames_needed;
                }
            },
            err_cb,
            None,
        )
        .map_err(|e| format!("build_output_stream failed: {e}"))?;
    stream
        .play()
        .map_err(|e| format!("stream.play failed: {e}"))?;
    let dev_label = device
        .id()
        .map(|id| id.to_string())
        .unwrap_or_else(|_| format!("{device}"));
    eprintln!(
        "[amuseic-audio] output stream active: device={} hw_rate={} Hz ch={} buf={:?} (requested={} Hz, rate_matched={})",
        dev_label,
        target_rate,
        channels,
        buf_desc,
        desired_rate,
        desired_rate == 0 || target_rate == desired_rate
    );
    Ok(stream)
}

pub(super) enum AudioThreadCmd {
    SetSampleRate {
        desired_sr: u32,
        reply_tx: std::sync::mpsc::SyncSender<u32>,
    },
    EnsureActive {
        reply_tx: std::sync::mpsc::SyncSender<u32>,
    },
}

// Keep `cpal::Stream` owned on a dedicated OS audio thread for CoreAudio thread safety.
pub(super) struct AudioDeviceThread {
    pub(super) sample_rate: u32,
    pub(super) available: bool,
    pub(super) explicit_headless: bool,
    pub(super) cmd_tx: Option<std::sync::mpsc::Sender<AudioThreadCmd>>,
}

impl AudioDeviceThread {
    pub(super) fn spawn(shared: Arc<SharedAudio>, initial_desired_rate: u32) -> Self {
        let headless = std::env::var("AMUSEIC_HEADLESS_AUDIO")
            .is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
        if headless {
            shared.headless_clock.store(true, Ordering::SeqCst);
            shared.out_sample_rate.store(48_000, Ordering::SeqCst);
            return Self {
                sample_rate: 48_000,
                available: false,
                explicit_headless: true,
                cmd_tx: None,
            };
        }

        let (tx, rx) = std::sync::mpsc::sync_channel::<(u32, bool)>(1);
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<AudioThreadCmd>();
        let thread_shared = Arc::clone(&shared);
        let spawn_res = std::thread::Builder::new()
            .name("amuseic-cpal-audio".into())
            .spawn(move || {
                let shared = thread_shared;
                let host = cpal::default_host();
                let stream_errored = Arc::new(AtomicBool::new(false));
                let callback_ticks = Arc::new(AtomicU64::new(0));

                let mut current_stream: Option<cpal::Stream> = None;
                let mut current_sr: u32 = 48_000;
                let mut desired_sr_pref: u32 = initial_desired_rate;
                let mut active_device_id: Option<cpal::DeviceId> = None;
                #[allow(unused_assignments)]
                let mut active_default_rate: u32 = 0;
                let mut last_ticks: u64 = 0;
                let mut last_tick_advance = Instant::now();
                let mut last_retry = Instant::now() - Duration::from_secs(5);
                let mut last_device_poll = Instant::now();
                let mut was_playing = false;
                let mut suspended = false;
                let mut paused_since: Option<Instant> = None;

                let open_default_stream = |req_sr: u32,
                                           reason: &str,
                                           current_stream: &mut Option<cpal::Stream>,
                                           current_sr: &mut u32,
                                           active_device_id: &mut Option<cpal::DeviceId>,
                                           active_default_rate: &mut u32,
                                           last_ticks: &mut u64,
                                           last_tick_advance: &mut Instant|
                 -> bool {
                    let had_stream = current_stream.take().is_some();
                    #[cfg(target_os = "macos")]
                    if had_stream {
                        // Give CoreAudio a brief window to tear down the prior AudioUnit
                        // before re-opening or changing devices on macOS 15 Sequoia.
                        std::thread::sleep(Duration::from_millis(40));
                    }
                    let Some(device) = host.default_output_device() else {
                        tracing::warn!("no default output device available ({reason})");
                        *active_device_id = None;
                        *active_default_rate = 0;
                        shared.headless_clock.store(true, Ordering::SeqCst);
                        return false;
                    };
                    let dev_id = device.id().ok();
                    let dev_default_sr = device
                        .default_output_config()
                        .map(|c| c.sample_rate())
                        .unwrap_or(0);
                    if let Some((stream, actual_sr)) = build_output_stream_for_rate(
                        &device,
                        req_sr,
                        &shared,
                        &stream_errored,
                        &callback_ticks,
                    ) {
                        if actual_sr != *current_sr && !shared.headless_clock.load(Ordering::Relaxed) {
                            let cur_ms = shared.current_clock_ms();
                            shared.reset_clock(cur_ms);
                        }
                        *current_stream = Some(stream);
                        *current_sr = actual_sr;
                        *active_device_id = dev_id;
                        *active_default_rate = dev_default_sr;
                        *last_ticks = callback_ticks.load(Ordering::Relaxed);
                        *last_tick_advance = Instant::now();
                        shared.out_sample_rate.store(actual_sr, Ordering::SeqCst);
                        shared.headless_clock.store(false, Ordering::SeqCst);
                        true
                    } else {
                        tracing::warn!("failed to open audio output stream ({reason})");
                        *active_device_id = None;
                        *active_default_rate = 0;
                        shared.headless_clock.store(true, Ordering::SeqCst);
                        false
                    }
                };

                let _ = open_default_stream(
                    initial_desired_rate,
                    "initial-open",
                    &mut current_stream,
                    &mut current_sr,
                    &mut active_device_id,
                    &mut active_default_rate,
                    &mut last_ticks,
                    &mut last_tick_advance,
                );
                if current_stream.is_none() {
                    shared.out_sample_rate.store(current_sr, Ordering::SeqCst);
                }
                // Keep the audio thread alive even if no device was ready at startup
                // so it can automatically attach as soon as an output device appears.
                let _ = tx.send((current_sr, true));

                while !shared.shutdown.load(Ordering::Relaxed) {
                    let recv_res = if suspended {
                        match cmd_rx.recv() {
                            Ok(cmd) => Ok(cmd),
                            Err(_) => Err(std::sync::mpsc::RecvTimeoutError::Disconnected),
                        }
                    } else {
                        cmd_rx.recv_timeout(Duration::from_millis(250))
                    };
                    match recv_res {
                        Ok(AudioThreadCmd::SetSampleRate {
                            desired_sr,
                            reply_tx,
                        }) => {
                            suspended = false;
                            paused_since = None;
                            desired_sr_pref = desired_sr;
                            let errored = stream_errored.swap(false, Ordering::AcqRel);
                            let dev_changed = match host.default_output_device() {
                                Some(ref dev) => {
                                    let new_id = dev.id().ok();
                                    new_id.is_some() && new_id != active_device_id
                                }
                                None => current_stream.is_some(),
                            };
                            let need_rate_switch = should_match_hw_sample_rate(&shared)
                                && desired_sr >= 44_100
                                && desired_sr != current_sr
                                && host.default_output_device().is_some_and(|dev| {
                                    let default_ch = dev
                                        .default_output_config()
                                        .map(|c| c.channels())
                                        .unwrap_or(2);
                                    dev.supported_output_configs().ok().is_some_and(
                                        |mut configs| {
                                            configs.any(|r| {
                                                r.sample_format() == cpal::SampleFormat::F32
                                                    && r.channels() == default_ch
                                                    && r.min_sample_rate() <= desired_sr
                                                    && desired_sr <= r.max_sample_rate()
                                            })
                                        },
                                    )
                                });
                            if current_stream.is_none() || errored || dev_changed || need_rate_switch {
                                let _ = open_default_stream(
                                    desired_sr,
                                    "set-sample-rate",
                                    &mut current_stream,
                                    &mut current_sr,
                                    &mut active_device_id,
                                    &mut active_default_rate,
                                    &mut last_ticks,
                                    &mut last_tick_advance,
                                );
                            }
                            let _ = reply_tx.send(current_sr);
                        }
                        Ok(AudioThreadCmd::EnsureActive { reply_tx }) => {
                            suspended = false;
                            paused_since = None;
                            let errored = stream_errored.swap(false, Ordering::AcqRel);
                            let mut need_rebuild = current_stream.is_none() || errored;
                            if !need_rebuild {
                                if let Some(dev) = host.default_output_device() {
                                    let new_id = dev.id().ok();
                                    if new_id.is_some() && new_id != active_device_id {
                                        need_rebuild = true;
                                    } else {
                                        #[cfg(target_os = "macos")]
                                        if !should_match_hw_sample_rate(&shared) {
                                            let cur_def_sr = dev
                                                .default_output_config()
                                                .map(|c| c.sample_rate())
                                                .unwrap_or(0);
                                            if cur_def_sr > 0 && cur_def_sr != active_default_rate {
                                                need_rebuild = true;
                                            }
                                        }
                                    }
                                } else {
                                    need_rebuild = true;
                                }
                            }
                            if need_rebuild {
                                let _ = open_default_stream(
                                    desired_sr_pref,
                                    "ensure-active",
                                    &mut current_stream,
                                    &mut current_sr,
                                    &mut active_device_id,
                                    &mut active_default_rate,
                                    &mut last_ticks,
                                    &mut last_tick_advance,
                                );
                            } else {
                                last_ticks = callback_ticks.load(Ordering::Relaxed);
                                last_tick_advance = Instant::now();
                            }
                            let _ = reply_tx.send(current_sr);
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                            // Suspend the CoreAudio/OS output stream when paused or idle so
                            // coreaudiod releases PreventUserIdleSystemSleep and this thread
                            // stops waking up until playback resumes.
                            let cur_state = u8_to_state(shared.state.load(Ordering::Relaxed));
                            let is_paused_idle = shared.paused.load(Ordering::Relaxed)
                                && cur_state != BackendState::Loading;
                            if is_paused_idle {
                                let since = *paused_since.get_or_insert_with(Instant::now);
                                let grace = match cur_state {
                                    BackendState::Stopped
                                    | BackendState::Ended
                                    | BackendState::Idle
                                    | BackendState::Error => Duration::from_millis(150),
                                    _ => Duration::from_millis(1500),
                                };
                                if since.elapsed() >= grace {
                                    if current_stream.take().is_some() {
                                        eprintln!(
                                            "[amuseic-audio] output stream suspended (state={cur_state:?}); releasing audio device"
                                        );
                                    }
                                    active_device_id = None;
                                    active_default_rate = 0;
                                    was_playing = false;
                                    suspended = true;
                                    paused_since = None;
                                } else {
                                    was_playing = false;
                                }
                                continue;
                            }
                            paused_since = None;

                            // Recover immediately if cpal reported a stream error.
                            if stream_errored.swap(false, Ordering::AcqRel) {
                                eprintln!(
                                    "[amuseic-audio] recovering from output stream error; rebuilding stream"
                                );
                                let _ = open_default_stream(
                                    desired_sr_pref,
                                    "stream-error",
                                    &mut current_stream,
                                    &mut current_sr,
                                    &mut active_device_id,
                                    &mut active_default_rate,
                                    &mut last_ticks,
                                    &mut last_tick_advance,
                                );
                                last_retry = Instant::now();
                                last_device_poll = Instant::now();
                                continue;
                            }

                            // Periodically retry if no output stream is currently active.
                            if current_stream.is_none() {
                                if last_retry.elapsed() >= Duration::from_secs(1) {
                                    last_retry = Instant::now();
                                    let _ = open_default_stream(
                                        desired_sr_pref,
                                        "retry-open",
                                        &mut current_stream,
                                        &mut current_sr,
                                        &mut active_device_id,
                                        &mut active_default_rate,
                                        &mut last_ticks,
                                        &mut last_tick_advance,
                                    );
                                }
                                continue;
                            }

                            // Detect macOS/OS default output device changes (AirPods,
                            // headphones, HDMI/DisplayPort, Control Center switch) and
                            // external CoreAudio nominal sample-rate changes.
                            if last_device_poll.elapsed() >= Duration::from_millis(500) {
                                last_device_poll = Instant::now();
                                match host.default_output_device() {
                                    Some(dev) => {
                                        let new_id = dev.id().ok();
                                        let device_switched =
                                            new_id.is_some() && new_id != active_device_id;
                                        #[cfg(target_os = "macos")]
                                        let rate_changed_externally =
                                            !should_match_hw_sample_rate(&shared)
                                                && dev
                                                    .default_output_config()
                                                    .map(|c| c.sample_rate())
                                                    .is_ok_and(|sr| {
                                                        sr > 0 && sr != active_default_rate
                                                    });
                                        #[cfg(not(target_os = "macos"))]
                                        let rate_changed_externally = { let _ = active_default_rate; false };

                                        if device_switched || rate_changed_externally {
                                            eprintln!(
                                                "[amuseic-audio] default output device or hardware rate changed; rebuilding stream"
                                            );
                                            let _ = open_default_stream(
                                                desired_sr_pref,
                                                if device_switched {
                                                    "device-changed"
                                                } else {
                                                    "hw-rate-changed"
                                                },
                                                &mut current_stream,
                                                &mut current_sr,
                                                &mut active_device_id,
                                                &mut active_default_rate,
                                                &mut last_ticks,
                                                &mut last_tick_advance,
                                            );
                                            continue;
                                        }
                                    }
                                    None => {
                                        eprintln!(
                                            "[amuseic-audio] default output device disappeared; releasing stream"
                                        );
                                        drop(current_stream.take());
                                        active_device_id = None;
                                        active_default_rate = 0;
                                        shared.headless_clock.store(true, Ordering::SeqCst);
                                        last_retry = Instant::now();
                                        continue;
                                    }
                                }
                            }

                            // Watchdog for silent CoreAudio callback stalls (no error
                            // callback fired, e.g. after sleep/wake or Sequoia HAL glitch).
                            let is_playing = !shared.paused.load(Ordering::Relaxed)
                                && u8_to_state(shared.state.load(Ordering::Relaxed))
                                    == BackendState::Playing;
                            if is_playing {
                                let cur_ticks = callback_ticks.load(Ordering::Relaxed);
                                if !was_playing || cur_ticks != last_ticks {
                                    last_ticks = cur_ticks;
                                    last_tick_advance = Instant::now();
                                } else if last_tick_advance.elapsed() >= Duration::from_millis(1500)
                                {
                                    eprintln!(
                                        "[amuseic-audio] output stream stalled (no audio callbacks for >=1500ms); rebuilding stream"
                                    );
                                    let _ = open_default_stream(
                                        desired_sr_pref,
                                        "callback-stall",
                                        &mut current_stream,
                                        &mut current_sr,
                                        &mut active_device_id,
                                        &mut active_default_rate,
                                        &mut last_ticks,
                                        &mut last_tick_advance,
                                    );
                                }
                            }
                            was_playing = is_playing;
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
                drop(current_stream);
            });

        if spawn_res.is_err() {
            shared.headless_clock.store(true, Ordering::SeqCst);
            shared.out_sample_rate.store(48_000, Ordering::SeqCst);
            return Self {
                sample_rate: 48_000,
                available: false,
                explicit_headless: false,
                cmd_tx: None,
            };
        }

        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok((sample_rate, available)) => Self {
                sample_rate,
                available,
                explicit_headless: false,
                cmd_tx: if available { Some(cmd_tx) } else { None },
            },
            Err(_) => {
                shared.headless_clock.store(true, Ordering::SeqCst);
                shared.out_sample_rate.store(48_000, Ordering::SeqCst);
                Self {
                    sample_rate: 48_000,
                    available: false,
                    explicit_headless: false,
                    cmd_tx: None,
                }
            }
        }
    }

    pub(super) fn set_sample_rate(&mut self, desired_rate: u32) -> u32 {
        if !self.available || desired_rate < 44_100 {
            return self.sample_rate;
        }
        let Some(ref tx) = self.cmd_tx else {
            return self.sample_rate;
        };
        let (reply_tx, reply_rx) = std::sync::mpsc::sync_channel::<u32>(1);
        if tx
            .send(AudioThreadCmd::SetSampleRate {
                desired_sr: desired_rate,
                reply_tx,
            })
            .is_ok()
            && let Ok(actual) = reply_rx.recv_timeout(Duration::from_secs(3))
        {
            self.sample_rate = actual;
        }
        self.sample_rate
    }

    pub(super) fn ensure_active(&mut self) -> u32 {
        if !self.available {
            return self.sample_rate;
        }
        let Some(ref tx) = self.cmd_tx else {
            return self.sample_rate;
        };
        let (reply_tx, reply_rx) = std::sync::mpsc::sync_channel::<u32>(1);
        if tx.send(AudioThreadCmd::EnsureActive { reply_tx }).is_ok()
            && let Ok(actual) = reply_rx.recv_timeout(Duration::from_secs(3))
        {
            self.sample_rate = actual;
        }
        self.sample_rate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apple_music_fade_curves_match_reference_endpoints_and_shape() {
        assert!((apple_music_fade_out_gain(0.0) - 1.0).abs() < 1e-6);
        assert!((apple_music_fade_out_gain(1.0) - 0.0).abs() < 1e-6);
        let mid_out = apple_music_fade_out_gain(0.5);
        assert!(mid_out > 0.23 && mid_out < 0.25);

        assert!((apple_music_fade_in_gain(0.0) - 0.0).abs() < 1e-6);
        assert!((apple_music_fade_in_gain(1.0) - 1.0).abs() < 1e-6);
        let mid_in = apple_music_fade_in_gain(0.5);
        assert!(mid_in > 0.58 && mid_in < 0.59);
    }
}
