use serde::{Deserialize, Serialize};

use super::constants::{
    CSS_SPRING_ELEVATION_DURATION_MS, EMPHASIS_DRIFT_RESYNC_MS, EMPHASIS_FRAME_COUNT,
    EMPHASIS_FRAME_STEPS, EMPHASIS_GLOW_MAX_SCALE, EMPHASIS_SCALE_GAIN,
};
use super::easing::{am_emphasis_ease, spring_progress};
use super::text_utils::js_to_fixed;

const DEFAULT_CHAR_WIDTH_EM: f64 = 0.6;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmphasisParams {
    pub delay: f64,
    pub hold: f64,
    pub phase_dur: f64,
    pub max_scale: f64,
    pub peak_envelope: f64,
    pub glow: f64,
    pub span_duration: f64,
    pub word_span_duration: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmphasisFrame {
    pub offset: f64,
    pub translate_x_em: f64,
    pub translate_y_val: f64,
    pub scale: f64,
    pub glow_opacity: f64,
    pub transform_css: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmphasisSample {
    pub translate_x_em: f64,
    pub translate_y_em: f64,
    pub scale: f64,
    pub glow_opacity: f64,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharEmphasisState {
    pub char_index: usize,
    pub start_delay_ms: f64,
    pub span_duration_ms: f64,
    pub end_ms: f64,
    pub is_active: bool,
    pub is_running: bool,
    pub anim_time_ms: f64,
    pub anchor_wall_ms: f64,
    pub playback_rate: f64,
    pub glow_epoch_ms: f64,
    pub fall_start_anim_ms: Option<f64>,
    pub fall_start_wall_ms: Option<f64>,
    pub fall_remaining_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordEmphasisRuntime {
    pub word_start_ms: f64,
    pub word_duration_ms: f64,
    pub char_count: usize,
    pub char_widths_em: Vec<f64>,
    pub elevation_em: f64,
    pub params: EmphasisParams,
    pub triggered: bool,
    pub deferred_cleanup: bool,
    pub chars: Vec<CharEmphasisState>,
}

impl WordEmphasisRuntime {
    pub fn prepare(
        word_start_ms: f64,
        word_duration_ms: f64,
        char_count: usize,
        elevation_em: f64,
    ) -> Self {
        let duration_sec = (word_duration_ms / 1000.0).max(0.001);
        let params = if char_count > 0 {
            get_emphasis_params(duration_sec, char_count)
        } else {
            EmphasisParams {
                delay: 0.0,
                hold: 0.0,
                phase_dur: duration_sec,
                max_scale: 1.0,
                peak_envelope: 0.0,
                glow: 0.0,
                span_duration: 0.0,
                word_span_duration: 0.0,
            }
        };
        let span_duration_ms = params.span_duration * 1000.0;
        let mut chars = Vec::with_capacity(char_count);
        for i in 0..char_count {
            let start_delay_ms = (i as f64) * params.delay * 1000.0;
            chars.push(CharEmphasisState {
                char_index: i,
                start_delay_ms,
                span_duration_ms,
                end_ms: span_duration_ms + start_delay_ms,
                is_active: false,
                is_running: false,
                anim_time_ms: 0.0,
                anchor_wall_ms: 0.0,
                playback_rate: 1.0,
                glow_epoch_ms: 0.0,
                fall_start_anim_ms: None,
                fall_start_wall_ms: None,
                fall_remaining_ms: 0.0,
            });
        }
        Self {
            word_start_ms,
            word_duration_ms,
            char_count,
            char_widths_em: vec![DEFAULT_CHAR_WIDTH_EM; char_count],
            elevation_em,
            params,
            triggered: false,
            deferred_cleanup: false,
            chars,
        }
    }

    fn live_char_time(c: &CharEmphasisState, now_ms: f64) -> f64 {
        let t = if c.is_running {
            c.anim_time_ms + (now_ms - c.anchor_wall_ms).max(0.0) * c.playback_rate
        } else {
            c.anim_time_ms
        };
        t.clamp(0.0, c.end_ms)
    }

    pub fn trigger(
        &mut self,
        current_time_ms: f64,
        is_playing: bool,
        playback_rate: f64,
        now_ms: f64,
    ) {
        if self.char_count == 0 {
            return;
        }
        let elapsed = current_time_ms - self.word_start_ms;
        if elapsed < 0.0 {
            return;
        }
        let rate = if playback_rate.is_finite() && playback_rate > 0.0 {
            playback_rate
        } else {
            1.0
        };
        self.triggered = true;
        self.deferred_cleanup = false;

        for c in &mut self.chars {
            c.is_active = true;
            c.fall_start_anim_ms = None;
            c.fall_start_wall_ms = None;
            c.fall_remaining_ms = 0.0;
            c.anim_time_ms = elapsed.min(c.end_ms);
            c.anchor_wall_ms = now_ms;
            c.playback_rate = rate;
            c.is_running = is_playing && elapsed < c.end_ms;
            c.glow_epoch_ms = elapsed;
        }
    }

    pub fn sync(
        &mut self,
        current_time_ms: f64,
        is_playing: bool,
        playback_rate: f64,
        now_ms: f64,
    ) {
        if !self.triggered || self.chars.is_empty() {
            return;
        }
        let elapsed = current_time_ms - self.word_start_ms;
        if elapsed < 0.0 {
            return;
        }
        let rate = if playback_rate.is_finite() && playback_rate > 0.0 {
            playback_rate
        } else {
            1.0
        };
        let first = &self.chars[0];
        let target_t = elapsed.min(first.end_ms);
        let cur_t = Self::live_char_time(first, now_ms);
        let should_be_running = is_playing && elapsed < first.end_ms;
        if should_be_running == first.is_running
            && (first.playback_rate - rate).abs() < f64::EPSILON
            && cur_t.is_finite()
            && (cur_t - target_t).abs() <= EMPHASIS_DRIFT_RESYNC_MS
        {
            return;
        }

        for c in &mut self.chars {
            let ct = elapsed.min(c.end_ms);
            c.playback_rate = rate;
            c.anim_time_ms = ct;
            c.anchor_wall_ms = now_ms;
            c.is_running = is_playing && elapsed < c.end_ms;
        }
    }

    pub fn is_running(&self, now_ms: f64) -> bool {
        if !self.triggered {
            return false;
        }
        self.chars.iter().any(|c| {
            if !c.is_active {
                return false;
            }
            if let Some(fall_wall) = c.fall_start_wall_ms {
                let fall_dur = CSS_SPRING_ELEVATION_DURATION_MS.max(c.fall_remaining_ms);
                if (now_ms - fall_wall) < fall_dur {
                    return true;
                }
            }
            let t = Self::live_char_time(c, now_ms);
            t < c.end_ms
        })
    }

    pub fn defer_cleanup_and_start_fall(&mut self, now_ms: f64) {
        if !self.triggered {
            return;
        }
        self.deferred_cleanup = true;
        for c in &mut self.chars {
            let cur = Self::live_char_time(c, now_ms);
            let remaining = (c.end_ms - cur).max(0.0);
            c.fall_start_anim_ms = Some(cur);
            c.fall_start_wall_ms = Some(now_ms);
            c.fall_remaining_ms = remaining;
        }
    }

    pub fn poll_deferred_cleanup(&mut self, now_ms: f64) -> bool {
        if !self.deferred_cleanup {
            return false;
        }
        if !self.is_running(now_ms) {
            self.clear();
            return true;
        }
        false
    }

    pub fn clear(&mut self) {
        self.triggered = false;
        self.deferred_cleanup = false;
        for c in &mut self.chars {
            c.is_active = false;
            c.is_running = false;
            c.anim_time_ms = 0.0;
            c.fall_start_anim_ms = None;
            c.fall_start_wall_ms = None;
            c.fall_remaining_ms = 0.0;
        }
    }

    pub fn eval_char_sample(&self, char_index: usize, now_ms: f64) -> EmphasisSample {
        let Some(c) = self.chars.get(char_index) else {
            return EmphasisSample {
                translate_x_em: 0.0,
                translate_y_em: 0.0,
                scale: 1.0,
                glow_opacity: 0.0,
                is_active: false,
            };
        };
        if !self.triggered || !c.is_active {
            return EmphasisSample {
                translate_x_em: 0.0,
                translate_y_em: 0.0,
                scale: 1.0,
                glow_opacity: 0.0,
                is_active: false,
            };
        }

        let live_elapsed = Self::live_char_time(c, now_ms);
        let mut sample = eval_emphasis_at_elapsed_ms_with_widths(
            self.word_duration_ms,
            self.char_count,
            char_index,
            live_elapsed,
            self.elevation_em,
            Some(&self.char_widths_em),
        );

        if let (Some(fall_start_anim), Some(fall_start_wall)) =
            (c.fall_start_anim_ms, c.fall_start_wall_ms)
        {
            let elapsed_since_deact = (now_ms - fall_start_wall).max(0.0);
            let fall_em = eval_emphasis_fall_em_at_snapshot(
                self.word_duration_ms,
                self.char_count,
                char_index,
                fall_start_anim,
                elapsed_since_deact,
                self.elevation_em,
            );
            sample.translate_y_em += fall_em;
        }

        sample
    }
}

pub fn get_emphasis_params(duration: f64, count: usize) -> EmphasisParams {
    let raw_dur = duration.max(0.001);
    let count_f = count.max(1) as f64;
    let phase_dur = 3.0_f64.min(raw_dur);
    let delay = ((0.4 * raw_dur) / count_f).min(0.4);
    let hold = (2.0 * raw_dur) / count_f;
    let scale_t = raw_dur.clamp(1.0, 2.0) - 1.0;
    let max_scale = 1.0 + EMPHASIS_SCALE_GAIN * scale_t;
    let peak_envelope = am_emphasis_ease((hold / phase_dur).min(1.0));
    let glow = EMPHASIS_GLOW_MAX_SCALE * peak_envelope;
    let span_duration = hold + phase_dur;
    let word_span_duration = (count.saturating_sub(1) as f64) * delay + span_duration;
    EmphasisParams {
        delay,
        hold,
        phase_dur,
        max_scale,
        peak_envelope,
        glow,
        span_duration,
        word_span_duration,
    }
}

fn eval_word_step_all_chars(
    params: &EmphasisParams,
    count: usize,
    char_widths_em: Option<&[f64]>,
    word_t_sec: f64,
    is_final_step: bool,
    elevation_num: f64,
) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
    let mut tx = vec![0.0_f64; count];
    let mut ty = vec![0.0_f64; count];
    let mut scales = vec![1.0_f64; count];
    let mut envs = vec![0.0_f64; count];
    let mut half_expand = vec![0.0_f64; count];

    for j in 0..count {
        let local_t = word_t_sec - (j as f64) * params.delay;
        let env = if !is_final_step && local_t > 0.0 && local_t < params.span_duration {
            if local_t <= params.hold {
                am_emphasis_ease(local_t / params.phase_dur)
            } else {
                params.peak_envelope
                    * (1.0 - am_emphasis_ease((local_t - params.hold) / params.phase_dur))
            }
        } else {
            0.0
        };
        let sc = 1.0 + (params.max_scale - 1.0) * env;
        let char_w = char_widths_em
            .and_then(|w| w.get(j).copied())
            .filter(|&w| w.is_finite() && w > 0.0)
            .unwrap_or(DEFAULT_CHAR_WIDTH_EM);
        half_expand[j] = ((sc - 1.0) * char_w) * 0.5;
        scales[j] = sc;
        envs[j] = env;

        let rise = if is_final_step {
            1.0
        } else {
            spring_progress(local_t)
        };
        ty[j] = elevation_num * rise;
    }

    if count > 1 {
        let mid = if count.is_multiple_of(2) {
            (count as f64) * 0.5 - 0.5
        } else {
            ((count as f64) * 0.5).floor()
        };
        let ceil_idx = if mid.ceil() == mid {
            (mid + 1.0) as usize
        } else {
            mid.ceil() as usize
        };
        let floor_idx = if mid.floor() == mid {
            (mid - 1.0) as isize
        } else {
            mid.floor() as isize
        };

        let mut j = floor_idx;
        while j >= 0 {
            let ju = j as usize;
            let mut shift = half_expand[ju];
            let next = ju + 1;
            if (next as f64) <= mid {
                shift += half_expand[next];
            }
            if (next as f64) < mid {
                shift += tx[next].abs();
            }
            tx[ju] = -shift * 0.5;
            j -= 1;
        }
        for ju in ceil_idx..count {
            let mut shift = half_expand[ju];
            if ju > 0 {
                let prev = ju - 1;
                if (prev as f64) >= mid {
                    shift += half_expand[prev];
                }
                if (prev as f64) > mid {
                    shift += tx[prev].abs();
                }
            }
            tx[ju] = shift * 0.5;
        }
    }

    (tx, ty, scales, envs)
}

pub fn build_emphasis_word_frames(
    duration: f64,
    char_widths_em: &[f64],
    elevation_num: f64,
    elevation_unit: &str,
) -> Vec<Vec<EmphasisFrame>> {
    let count = char_widths_em.len();
    if count == 0 {
        return Vec::new();
    }
    let params = get_emphasis_params(duration, count);
    let mut per_char: Vec<Vec<EmphasisFrame>> = (0..count)
        .map(|_| Vec::with_capacity(EMPHASIS_FRAME_COUNT))
        .collect();

    for step in 0..=EMPHASIS_FRAME_STEPS {
        let offset = step as f64 / EMPHASIS_FRAME_STEPS as f64;
        let word_t = params.word_span_duration * offset;
        let is_final = step == EMPHASIS_FRAME_STEPS;
        let (tx, ty, scales, envs) = eval_word_step_all_chars(
            &params,
            count,
            Some(char_widths_em),
            word_t,
            is_final,
            elevation_num,
        );
        for j in 0..count {
            let transform_css = format!(
                "translate3d({}em, {}{}, 1px) scale({})",
                js_to_fixed(tx[j], 4),
                js_to_fixed(ty[j], 4),
                elevation_unit,
                js_to_fixed(scales[j], 4)
            );
            per_char[j].push(EmphasisFrame {
                offset,
                translate_x_em: tx[j],
                translate_y_val: ty[j],
                scale: scales[j],
                glow_opacity: EMPHASIS_GLOW_MAX_SCALE * envs[j],
                transform_css,
            });
        }
    }

    per_char
}

pub fn get_emphasis_frames(
    duration: f64,
    count: usize,
    index: usize,
    elevation_num: f64,
    elevation_unit: &str,
) -> Vec<EmphasisFrame> {
    if count == 0 || index >= count {
        return Vec::new();
    }
    let widths = vec![DEFAULT_CHAR_WIDTH_EM; count];
    let mut all = build_emphasis_word_frames(duration, &widths, elevation_num, elevation_unit);
    all.swap_remove(index)
}

pub fn eval_emphasis_fall_em_at_snapshot(
    word_duration_ms: f64,
    char_count: usize,
    char_index: usize,
    cur_at_deact_ms: f64,
    elapsed_since_deactivate_ms: f64,
    elevation_em: f64,
) -> f64 {
    if char_count == 0 || elapsed_since_deactivate_ms <= 0.0 {
        return 0.0;
    }
    let duration_sec = (word_duration_ms / 1000.0).max(0.001);
    let params = get_emphasis_params(duration_sec, char_count);
    let fall_ms = CSS_SPRING_ELEVATION_DURATION_MS;
    let start_delay_ms = (char_index as f64) * params.delay * 1000.0;
    let total_end_ms = start_delay_ms + params.span_duration * 1000.0;
    let remaining = (total_end_ms - cur_at_deact_ms).max(0.0);

    if remaining <= 0.0 {
        if elapsed_since_deactivate_ms >= fall_ms {
            return -elevation_em;
        }
        let f = (elapsed_since_deactivate_ms / fall_ms).clamp(0.0, 1.0);
        return (-elevation_em) * spring_progress(f * (fall_ms / 1000.0));
    }

    let total_wall_dur = fall_ms.max(remaining);
    if elapsed_since_deactivate_ms >= total_wall_dur {
        return -elevation_em;
    }
    let ms = elapsed_since_deactivate_ms;
    let anim_t = cur_at_deact_ms + ms;
    let rise = if anim_t >= total_end_ms {
        1.0
    } else {
        spring_progress((anim_t - start_delay_ms) / 1000.0)
    };
    let fall_progress = if ms >= fall_ms {
        1.0
    } else {
        spring_progress(ms / 1000.0)
    };
    (-elevation_em) * rise * fall_progress
}

pub fn eval_emphasis_fall_em(
    word_duration_ms: f64,
    char_count: usize,
    char_index: usize,
    elapsed_since_word_ms: f64,
    elapsed_since_deactivate_ms: f64,
    elevation_em: f64,
) -> f64 {
    eval_emphasis_fall_em_at_snapshot(
        word_duration_ms,
        char_count,
        char_index,
        elapsed_since_word_ms - elapsed_since_deactivate_ms,
        elapsed_since_deactivate_ms,
        elevation_em,
    )
}

pub fn eval_emphasis_at_elapsed_ms_with_widths(
    word_duration_ms: f64,
    char_count: usize,
    char_index: usize,
    elapsed_ms: f64,
    elevation_em: f64,
    char_widths_em: Option<&[f64]>,
) -> EmphasisSample {
    if char_count == 0 || char_index >= char_count || elapsed_ms < 0.0 {
        return EmphasisSample {
            translate_x_em: 0.0,
            translate_y_em: 0.0,
            scale: 1.0,
            glow_opacity: 0.0,
            is_active: false,
        };
    }
    let duration_sec = (word_duration_ms / 1000.0).max(0.001);
    let params = get_emphasis_params(duration_sec, char_count);
    let word_span_ms = params.word_span_duration * 1000.0;
    let is_final = elapsed_ms >= word_span_ms;
    let word_t_sec = (elapsed_ms / 1000.0).clamp(0.0, params.word_span_duration);

    let (tx, ty, scales, envs) = eval_word_step_all_chars(
        &params,
        char_count,
        char_widths_em,
        word_t_sec,
        is_final,
        elevation_em,
    );

    EmphasisSample {
        translate_x_em: tx[char_index],
        translate_y_em: ty[char_index],
        scale: scales[char_index],
        glow_opacity: EMPHASIS_GLOW_MAX_SCALE * envs[char_index],
        is_active: elapsed_ms >= 0.0 && elapsed_ms <= word_span_ms,
    }
}

pub fn eval_emphasis_at_elapsed_ms(
    word_duration_ms: f64,
    char_count: usize,
    char_index: usize,
    elapsed_ms: f64,
    elevation_em: f64,
) -> EmphasisSample {
    eval_emphasis_at_elapsed_ms_with_widths(
        word_duration_ms,
        char_count,
        char_index,
        elapsed_ms,
        elevation_em,
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emphasis_params_and_outward_shift_match_js_reference() {
        let params = get_emphasis_params(2.0, 4);
        assert!((params.delay - 0.2).abs() < 1e-6);
        assert!((params.hold - 1.0).abs() < 1e-6);
        assert!((params.max_scale - 1.14).abs() < 1e-6);
        assert!((params.word_span_duration - (3.0 * 0.2 + 3.0)).abs() < 1e-6);

        let widths = [0.5, 0.8, 0.8, 0.5];
        let s0 =
            eval_emphasis_at_elapsed_ms_with_widths(2000.0, 4, 0, 500.0, -0.059, Some(&widths));
        let s3 =
            eval_emphasis_at_elapsed_ms_with_widths(2000.0, 4, 3, 500.0, -0.059, Some(&widths));
        assert!(
            s0.translate_x_em < 0.0,
            "left char shifts left: {}",
            s0.translate_x_em
        );
        assert!(
            s3.translate_x_em > 0.0,
            "right char shifts right: {}",
            s3.translate_x_em
        );
        assert!(s0.glow_opacity > 0.0 && s0.glow_opacity <= 0.5);
        assert!(s0.scale > 1.0 && s0.scale <= 1.14);
    }

    #[test]
    fn emphasis_fall_reaches_full_negative_elevation_at_1400ms() {
        let fall_mid = eval_emphasis_fall_em_at_snapshot(1500.0, 4, 0, 4000.0, 700.0, -0.059);
        assert!(fall_mid > 0.0 && fall_mid < 0.059, "fall_mid={fall_mid}");
        let fall_end = eval_emphasis_fall_em_at_snapshot(1500.0, 4, 0, 4000.0, 1400.0, -0.059);
        assert!((fall_end - 0.059).abs() < 1e-6, "fall_end={fall_end}");
    }
}
