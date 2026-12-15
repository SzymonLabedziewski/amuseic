use crate::endpoints::{AudioAnalysisPayload, FadeWindowMs};

const FRAME_DURATION_S: f32 = 0.5;
const FRAMES_PER_SECOND: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelComposerParams {
    pub max_transition_duration_s: f32,
    pub area_ratio_threshold_in: f32,
    pub area_ratio_threshold_out: f32,
    pub min_overlap_ratio: f32,
    pub max_sum_threshold: f32,
    pub max_delta_s: f32,
    pub fallback_transition_duration_s: f32,
}

impl Default for LevelComposerParams {
    fn default() -> Self {
        Self {
            max_transition_duration_s: 8.0,
            area_ratio_threshold_in: 0.1,
            area_ratio_threshold_out: 0.1,
            min_overlap_ratio: 0.1,
            max_sum_threshold: 0.9,
            max_delta_s: 2.0,
            fallback_transition_duration_s: 6.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeAutomation {
    pub start_ms: u64,
    pub end_ms: u64,
    pub start_level: f32,
    pub end_level: f32,
}

impl FadeAutomation {
    pub fn is_fading(&self) -> bool {
        self.end_ms > self.start_ms && (self.start_level - self.end_level).abs() > 1e-4
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComposedCrossfade {
    pub second_track_offset_ms: u64,
    pub crossing_time_ms: u64,
    pub transition_start_ms: u64,
    pub transition_end_ms: u64,
    pub lead_fade: FadeAutomation,
    pub follow_fade: FadeAutomation,
    pub is_fallback: bool,
}

#[derive(Debug, Clone)]
pub struct TrackFeatures<'a> {
    pub duration_s: f32,
    pub loudness_curve: &'a [f32],
    pub fade_in: Option<(f32, f32)>,
    pub fade_out: Option<(f32, f32)>,
    pub beats_ms: &'a [u64],
    pub downbeats_ms: &'a [u64],
}

impl<'a> TrackFeatures<'a> {
    pub fn from_analysis(analysis: &'a AudioAnalysisPayload, duration_ms: u64) -> Self {
        Self {
            duration_s: (duration_ms as f32) / 1000.0,
            loudness_curve: &analysis.loudness_curve,
            fade_in: analysis.fades.fade_in.map(fade_window_to_secs),
            fade_out: analysis.fades.fade_out.map(fade_window_to_secs),
            beats_ms: &analysis.beats.beats_ms,
            downbeats_ms: &analysis.beats.bars_ms,
        }
    }
}

fn fade_window_to_secs(w: FadeWindowMs) -> (f32, f32) {
    (w.start_ms as f32 / 1000.0, w.end_ms as f32 / 1000.0)
}

#[derive(Debug, Clone, Copy)]
struct OverlapMetrics {
    overlap_frames: usize,
    gap_score: f32,
    max_sum: f32,
    crossing_frame: usize,
    area_ratio_in: f32,
    area_ratio_out: f32,
}

pub struct LevelComposer {
    params: LevelComposerParams,
}

impl LevelComposer {
    pub fn new(params: LevelComposerParams) -> Self {
        Self { params }
    }

    pub fn compose(
        &self,
        lead: Option<&TrackFeatures<'_>>,
        follow: Option<&TrackFeatures<'_>>,
        lead_duration_ms: u64,
        follow_duration_ms: u64,
    ) -> Option<ComposedCrossfade> {
        let min_duration_ms = 4_000;
        if lead_duration_ms < min_duration_ms || follow_duration_ms < min_duration_ms {
            return None;
        }

        if let (Some(lead_feat), Some(follow_feat)) = (lead, follow)
            && let Some(composed) = self.compose_internal(lead_feat, follow_feat)
        {
            return Some(composed);
        }

        self.fallback_transition(lead_duration_ms, follow_duration_ms)
    }

    fn fallback_transition(
        &self,
        lead_duration_ms: u64,
        follow_duration_ms: u64,
    ) -> Option<ComposedCrossfade> {
        let lead_s = lead_duration_ms as f32 / 1000.0;
        let follow_s = follow_duration_ms as f32 / 1000.0;
        let fallback_s = self
            .params
            .fallback_transition_duration_s
            .clamp(1.0, 12.0)
            .min(lead_s * 0.45)
            .min(follow_s * 0.45);
        if fallback_s < 1.0 {
            return None;
        }

        let offset_s = (lead_s - fallback_s).max(0.0);
        let offset_ms = secs_to_ms(offset_s);
        let end_ms = lead_duration_ms;
        let crossing_ms = secs_to_ms(offset_s + fallback_s * 0.5);

        Some(ComposedCrossfade {
            second_track_offset_ms: offset_ms,
            crossing_time_ms: crossing_ms,
            transition_start_ms: offset_ms,
            transition_end_ms: end_ms,
            lead_fade: FadeAutomation {
                start_ms: offset_ms,
                end_ms,
                start_level: 1.0,
                end_level: 0.0,
            },
            follow_fade: FadeAutomation {
                start_ms: offset_ms,
                end_ms,
                start_level: 0.0,
                end_level: 1.0,
            },
            is_fallback: true,
        })
    }

    fn has_correct_overlap(&self, lead: &TrackFeatures<'_>, follow: &TrackFeatures<'_>) -> bool {
        if lead.duration_s <= 0.0 || follow.duration_s <= 0.0 {
            return false;
        }
        if lead.loudness_curve.is_empty() || follow.loudness_curve.is_empty() {
            return false;
        }
        let (Some((out_start, out_end)), Some((in_start, in_end))) =
            (lead.fade_out, follow.fade_in)
        else {
            return false;
        };
        if out_end <= out_start || in_end <= in_start {
            return false;
        }
        if out_end < in_end {
            return false;
        }
        true
    }

    fn compose_internal(
        &self,
        lead: &TrackFeatures<'_>,
        follow: &TrackFeatures<'_>,
    ) -> Option<ComposedCrossfade> {
        if !self.has_correct_overlap(lead, follow) {
            return None;
        }

        let (raw_out_start, raw_out_end) = lead.fade_out?;
        let (raw_in_start, raw_in_end) = follow.fade_in?;

        let max_dur = self.params.max_transition_duration_s.max(1.0);
        let out_end = raw_out_end.min(lead.duration_s);
        let out_start = raw_out_start.max(out_end - max_dur).max(0.0);
        let in_start = raw_in_start.max(0.0);
        let in_end = raw_in_end.min(in_start + max_dur).min(follow.duration_s);

        let (lead_times, lead_db) =
            slice_loudness_window(lead.loudness_curve, out_start, out_end, lead.duration_s);
        let (follow_times, follow_db) =
            slice_loudness_window(follow.loudness_curve, in_start, in_end, follow.duration_s);
        if lead_db.len() < 2 || follow_db.len() < 2 {
            return None;
        }

        let lead_power: Vec<f32> = lead_db.iter().map(|&db| 10.0_f32.powf(db / 10.0)).collect();
        let follow_power: Vec<f32> = follow_db
            .iter()
            .map(|&db| 10.0_f32.powf(db / 10.0))
            .collect();

        let lead_mono = monotonic_decreasing(&lead_power);
        let follow_mono = monotonic_increasing(&follow_power);
        if lead_mono.len() < 2 || follow_mono.len() < 2 {
            return None;
        }

        let max_overlap = lead_mono.len().min(follow_mono.len());
        let all_metrics: Vec<OverlapMetrics> = (1..=max_overlap)
            .map(|k| evaluate_overlap(&lead_mono, &follow_mono, k))
            .collect();
        if all_metrics.is_empty() {
            return None;
        }

        let peak_ref = (lead_mono.first().copied().unwrap_or(1.0)
            + follow_mono.last().copied().unwrap_or(1.0))
            * 0.5;
        let peak_ref = peak_ref.max(1e-9);

        let initial_idx =
            pick_initial_overlap(&all_metrics, peak_ref, self.params.max_sum_threshold);
        let initial_overlap = all_metrics[initial_idx].overlap_frames;

        let lead_end_s = lead_times.last().copied().unwrap_or(out_end);
        let follow_start_s = follow_times.first().copied().unwrap_or(in_start);

        let mut second_track_offset_s =
            (lead_end_s - follow_start_s - (initial_overlap as f32) * FRAME_DURATION_S)
                .clamp(0.0, lead.duration_s);
        let mut final_overlap = initial_overlap;

        if let Some(delta_s) = self.align_markers(
            lead,
            follow,
            &all_metrics,
            initial_overlap,
            second_track_offset_s,
            peak_ref,
        ) {
            let shifted_offset = (second_track_offset_s + delta_s).clamp(0.0, lead.duration_s);
            let shifted_overlap = ((lead_end_s - follow_start_s - shifted_offset)
                * FRAMES_PER_SECOND)
                .round()
                .max(1.0) as usize;
            if shifted_overlap >= 1 && shifted_overlap <= all_metrics.len() {
                second_track_offset_s = shifted_offset;
                final_overlap = shifted_overlap;
            }
        }

        let chosen = all_metrics[final_overlap - 1];
        let crossing_time_s = (second_track_offset_s
            + follow_start_s
            + (chosen.crossing_frame as f32) * FRAME_DURATION_S)
            .clamp(second_track_offset_s, lead.duration_s);

        let apply_fade_in = chosen.area_ratio_in > self.params.area_ratio_threshold_in;
        let apply_fade_out = chosen.area_ratio_out > self.params.area_ratio_threshold_out;

        let lead_fade_end_s = lead_end_s.min(lead.duration_s);
        let follow_fade_start_s = (second_track_offset_s + follow_start_s).min(lead.duration_s);

        let lead_fade = if apply_fade_out && crossing_time_s < lead_fade_end_s - 0.1 {
            FadeAutomation {
                start_ms: secs_to_ms(crossing_time_s),
                end_ms: secs_to_ms(lead_fade_end_s),
                start_level: 1.0,
                end_level: 0.0,
            }
        } else if apply_fade_out && second_track_offset_s < lead_fade_end_s - 0.1 {
            FadeAutomation {
                start_ms: secs_to_ms(second_track_offset_s),
                end_ms: secs_to_ms(lead_fade_end_s),
                start_level: 1.0,
                end_level: 0.0,
            }
        } else {
            let end_ms = secs_to_ms(lead_fade_end_s);
            FadeAutomation {
                start_ms: end_ms,
                end_ms,
                start_level: 1.0,
                end_level: 1.0,
            }
        };

        let follow_fade = if apply_fade_in && follow_fade_start_s < crossing_time_s - 0.1 {
            FadeAutomation {
                start_ms: secs_to_ms(follow_fade_start_s),
                end_ms: secs_to_ms(crossing_time_s),
                start_level: 0.0,
                end_level: 1.0,
            }
        } else if apply_fade_in && follow_fade_start_s < lead_fade_end_s - 0.1 {
            FadeAutomation {
                start_ms: secs_to_ms(follow_fade_start_s),
                end_ms: secs_to_ms(lead_fade_end_s),
                start_level: 0.0,
                end_level: 1.0,
            }
        } else {
            let start_ms = secs_to_ms(follow_fade_start_s);
            FadeAutomation {
                start_ms,
                end_ms: start_ms,
                start_level: 1.0,
                end_level: 1.0,
            }
        };

        let second_track_offset_ms = secs_to_ms(second_track_offset_s);
        let transition_end_ms = secs_to_ms(lead_fade_end_s).max(second_track_offset_ms);
        if transition_end_ms.saturating_sub(second_track_offset_ms) < 500 {
            return None;
        }

        Some(ComposedCrossfade {
            second_track_offset_ms,
            crossing_time_ms: secs_to_ms(crossing_time_s),
            transition_start_ms: second_track_offset_ms.min(lead_fade.start_ms),
            transition_end_ms,
            lead_fade,
            follow_fade,
            is_fallback: false,
        })
    }

    fn align_markers(
        &self,
        lead: &TrackFeatures<'_>,
        follow: &TrackFeatures<'_>,
        metrics: &[OverlapMetrics],
        current_overlap: usize,
        second_track_offset_s: f32,
        peak_ref: f32,
    ) -> Option<f32> {
        let min_overlap = ((metrics.len() as f32) * self.params.min_overlap_ratio)
            .ceil()
            .max(1.0) as usize;
        let max_delta = self.params.max_delta_s;
        let current_metrics = metrics.get(current_overlap.saturating_sub(1))?;
        let crossing_s =
            second_track_offset_s + (current_metrics.crossing_frame as f32) * FRAME_DURATION_S;
        let window_start = (second_track_offset_s - max_delta).max(0.0);
        let window_end = lead.duration_s;

        let lead_markers =
            collect_markers(lead.beats_ms, lead.downbeats_ms, window_start, window_end);
        let follow_markers = collect_markers(
            follow.beats_ms,
            follow.downbeats_ms,
            0.0,
            (lead.duration_s - second_track_offset_s + max_delta).max(0.0),
        );
        if lead_markers.is_empty() || follow_markers.is_empty() {
            return None;
        }

        let max_dist = ((current_overlap as f32) * FRAME_DURATION_S).max(1.0);
        let mut best_score = 0.0_f32;
        let mut best_delta: Option<f32> = None;

        for &(lm_s, lm_w) in &lead_markers {
            for &(fm_s, fm_w) in &follow_markers {
                let delta_s = lm_s - (second_track_offset_s + fm_s);
                if delta_s.abs() > max_delta {
                    continue;
                }
                let shift_frames = (-delta_s * FRAMES_PER_SECOND).round() as isize;
                let cand_overlap = (current_overlap as isize + shift_frames).max(0) as usize;
                if cand_overlap < min_overlap || cand_overlap > metrics.len() {
                    continue;
                }
                let cand = &metrics[cand_overlap - 1];

                let dist_norm = ((lm_s - crossing_s).abs() / max_dist).clamp(0.0, 1.0);
                let dist_score = (1.0 - dist_norm * dist_norm).clamp(0.0, 1.0);
                let sum_excess = ((cand.max_sum / peak_ref) - 1.0).max(0.0);
                let max_sum_score = (1.0 - sum_excess).clamp(0.0, 1.0);
                let gap_score = (1.0 - cand.gap_score).clamp(0.0, 1.0);
                let marker_score = lm_w * fm_w;

                let total = marker_score * dist_score * max_sum_score * gap_score;
                if total > best_score {
                    best_score = total;
                    best_delta = Some(delta_s);
                }
            }
        }

        best_delta
    }
}

fn collect_markers(
    beats_ms: &[u64],
    downbeats_ms: &[u64],
    min_s: f32,
    max_s: f32,
) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    for &ms in downbeats_ms {
        let s = ms as f32 / 1000.0;
        if s >= min_s && s <= max_s {
            out.push((s, 1.0));
        }
    }
    for &ms in beats_ms {
        let s = ms as f32 / 1000.0;
        if s >= min_s && s <= max_s && !out.iter().any(|&(existing, _)| (existing - s).abs() < 0.04)
        {
            out.push((s, 0.5));
        }
    }
    out
}

fn slice_loudness_window(
    curve: &[f32],
    start_s: f32,
    end_s: f32,
    duration_s: f32,
) -> (Vec<f32>, Vec<f32>) {
    if curve.is_empty() || end_s <= start_s {
        return (Vec::new(), Vec::new());
    }
    let step_s = if curve.len() > 1 && duration_s > 0.0 {
        let inferred = duration_s / (curve.len() as f32);
        if (inferred - FRAME_DURATION_S).abs() <= 0.15 {
            FRAME_DURATION_S
        } else {
            inferred.max(0.05)
        }
    } else {
        FRAME_DURATION_S
    };

    let mut times = Vec::new();
    let mut values = Vec::new();
    for (idx, &val) in curve.iter().enumerate() {
        let t = idx as f32 * step_s;
        if t >= start_s - step_s * 0.5 && t <= end_s + step_s * 0.5 && val.is_finite() {
            times.push(t);
            values.push(val);
        }
    }
    (times, values)
}

fn monotonic_decreasing(values: &[f32]) -> Vec<f32> {
    if values.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(values.len());
    let mut running = values[0].max(1e-12);
    for &v in values {
        let clamped = v.max(1e-12);
        if clamped < running {
            running = clamped;
        }
        out.push(running);
    }
    out
}

fn monotonic_increasing(values: &[f32]) -> Vec<f32> {
    if values.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(values.len());
    let mut running = values[0].max(1e-12);
    for &v in values {
        let clamped = v.max(1e-12);
        if clamped > running {
            running = clamped;
        }
        out.push(running);
    }
    out
}

fn evaluate_overlap(lead_mono: &[f32], follow_mono: &[f32], overlap: usize) -> OverlapMetrics {
    let lead_offset = lead_mono.len().saturating_sub(overlap);
    let lead_slice = &lead_mono[lead_offset..];
    let follow_slice = &follow_mono[..overlap];

    let mut sum_curve = Vec::with_capacity(overlap);
    let mut max_sum = 0.0_f32;
    let mut crossing_frame = overlap / 2;
    let mut found_crossing = false;

    for i in 0..overlap {
        let l = lead_slice[i];
        let f = follow_slice[i];
        let s = l + f;
        if s > max_sum {
            max_sum = s;
        }
        if !found_crossing && f >= l {
            crossing_frame = i;
            found_crossing = true;
        }
        sum_curve.push(s);
    }

    let endpoint_ref = (sum_curve.first().copied().unwrap_or(0.0)
        + sum_curve.last().copied().unwrap_or(0.0))
        * 0.5;
    let total_sum: f32 = sum_curve.iter().copied().sum();
    let expected_sum = endpoint_ref * (overlap as f32);
    let dip: f32 = sum_curve.iter().map(|&s| (endpoint_ref - s).max(0.0)).sum();
    let gap_score = if expected_sum > 1e-9 {
        (dip / expected_sum).clamp(0.0, 1.0)
    } else if total_sum > 1e-9 {
        0.0
    } else {
        1.0
    };

    let lead_total: f32 = lead_slice.iter().copied().sum();
    let lead_after: f32 = lead_slice[crossing_frame..].iter().copied().sum();
    let area_ratio_out = if lead_total > 1e-9 {
        (lead_after / lead_total).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let follow_total: f32 = follow_slice.iter().copied().sum();
    let follow_before: f32 = follow_slice[..crossing_frame].iter().copied().sum();
    let area_ratio_in = if follow_total > 1e-9 {
        (follow_before / follow_total).clamp(0.0, 1.0)
    } else {
        0.0
    };

    OverlapMetrics {
        overlap_frames: overlap,
        gap_score,
        max_sum,
        crossing_frame,
        area_ratio_in,
        area_ratio_out,
    }
}

fn pick_initial_overlap(
    metrics: &[OverlapMetrics],
    peak_ref: f32,
    max_sum_threshold: f32,
) -> usize {
    let mut best_idx = 0usize;
    let mut best_cost = f32::INFINITY;
    let limit = peak_ref * (1.0 + (1.0 - max_sum_threshold).max(0.05));

    for (idx, m) in metrics.iter().enumerate() {
        let overshoot = ((m.max_sum - peak_ref) / peak_ref).max(0.0);
        let cost = m.gap_score + overshoot * 1.5;
        if cost < best_cost {
            best_cost = cost;
            best_idx = idx;
        }
    }

    while best_idx > 0 && metrics[best_idx].max_sum > limit {
        best_idx -= 1;
    }
    best_idx
}

fn secs_to_ms(secs: f32) -> u64 {
    if !secs.is_finite() || secs <= 0.0 {
        0
    } else {
        (secs * 1000.0).round() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endpoints::{AudioBeats, AudioFades};

    fn make_fading_out_analysis(duration_s: usize) -> AudioAnalysisPayload {
        let total_frames = duration_s * 2;
        let mut curve = vec![-8.0_f32; total_frames];
        let fade_frames = 16;
        let start = total_frames - fade_frames;
        for i in 0..fade_frames {
            let frac = i as f32 / (fade_frames - 1) as f32;
            curve[start + i] = -8.0 - frac * 30.0;
        }
        AudioAnalysisPayload {
            song_id: "lead".into(),
            loudness_curve: curve,
            fades: AudioFades {
                fade_in: Some(FadeWindowMs {
                    start_ms: 0,
                    end_ms: 2_000,
                }),
                fade_out: Some(FadeWindowMs {
                    start_ms: ((duration_s - 8) * 1000) as u64,
                    end_ms: (duration_s * 1000) as u64,
                }),
            },
            beats: AudioBeats {
                bars_ms: (0..duration_s)
                    .step_by(2)
                    .map(|s| (s * 1000) as u64)
                    .collect(),
                beats_ms: (0..duration_s * 2).map(|i| (i * 500) as u64).collect(),
            },
            ..Default::default()
        }
    }

    fn make_fading_in_analysis(duration_s: usize) -> AudioAnalysisPayload {
        let total_frames = duration_s * 2;
        let mut curve = vec![-8.0_f32; total_frames];
        let fade_frames = 16;
        for i in 0..fade_frames {
            let frac = i as f32 / (fade_frames - 1) as f32;
            curve[i] = -38.0 + frac * 30.0;
        }
        AudioAnalysisPayload {
            song_id: "follow".into(),
            loudness_curve: curve,
            fades: AudioFades {
                fade_in: Some(FadeWindowMs {
                    start_ms: 0,
                    end_ms: 8_000,
                }),
                fade_out: Some(FadeWindowMs {
                    start_ms: ((duration_s - 4) * 1000) as u64,
                    end_ms: (duration_s * 1000) as u64,
                }),
            },
            beats: AudioBeats {
                bars_ms: (0..duration_s)
                    .step_by(2)
                    .map(|s| (s * 1000) as u64)
                    .collect(),
                beats_ms: (0..duration_s * 2).map(|i| (i * 500) as u64).collect(),
            },
            ..Default::default()
        }
    }

    #[test]
    fn composes_loudness_matched_crossfade_from_curves_and_fades() {
        let lead_analysis = make_fading_out_analysis(180);
        let follow_analysis = make_fading_in_analysis(180);
        let lead = TrackFeatures::from_analysis(&lead_analysis, 180_000);
        let follow = TrackFeatures::from_analysis(&follow_analysis, 180_000);

        let composer = LevelComposer::new(LevelComposerParams::default());
        let composed = composer
            .compose(Some(&lead), Some(&follow), 180_000, 180_000)
            .expect("should compose crossfade");

        assert!(!composed.is_fallback);
        assert!(composed.second_track_offset_ms >= 171_000);
        assert!(composed.second_track_offset_ms < 180_000);
        assert!(composed.crossing_time_ms >= composed.second_track_offset_ms);
        assert!(composed.crossing_time_ms <= 180_000);
    }

    #[test]
    fn falls_back_to_configured_duration_when_curves_missing() {
        let composer = LevelComposer::new(LevelComposerParams {
            fallback_transition_duration_s: 6.0,
            ..Default::default()
        });
        let composed = composer
            .compose(None, None, 200_000, 180_000)
            .expect("fallback should still produce a transition");

        assert!(composed.is_fallback);
        assert_eq!(composed.second_track_offset_ms, 194_000);
        assert_eq!(composed.lead_fade.start_ms, 194_000);
        assert_eq!(composed.lead_fade.end_ms, 200_000);
        assert_eq!(composed.follow_fade.start_ms, 194_000);
        assert_eq!(composed.follow_fade.end_ms, 200_000);
    }

    #[test]
    fn skips_tracks_shorter_than_minimum_duration() {
        let composer = LevelComposer::new(LevelComposerParams::default());
        assert!(composer.compose(None, None, 3_000, 180_000).is_none());
        assert!(composer.compose(None, None, 180_000, 3_000).is_none());
    }

    #[test]
    fn hard_outro_into_hard_intro_applies_additional_fades() {
        let mut lead_a = make_fading_out_analysis(120);
        let start = lead_a.loudness_curve.len() - 16;
        for i in 0..16 {
            lead_a.loudness_curve[start + i] = -7.0 - (i as f32) * 0.05;
        }
        let mut follow_a = make_fading_in_analysis(120);
        for i in 0..16 {
            follow_a.loudness_curve[i] = -7.5 + (i as f32) * 0.05;
        }

        let lead = TrackFeatures::from_analysis(&lead_a, 120_000);
        let follow = TrackFeatures::from_analysis(&follow_a, 120_000);
        let composed = LevelComposer::new(LevelComposerParams::default())
            .compose(Some(&lead), Some(&follow), 120_000, 120_000)
            .expect("should compose");

        assert!(!composed.is_fallback);
        assert!(composed.lead_fade.is_fading() || composed.follow_fade.is_fading());
    }
}
