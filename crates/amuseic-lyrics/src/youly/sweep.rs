use serde::{Deserialize, Serialize};

use super::constants::{
    DEFAULT_SWEEP_SPRING_RESPONSE_SEC, DEFAULT_SWEEP_SPRING_ZETA, MASK_DRIFT_RESYNC_MS,
    SPLIT_RUSH_TAIL_MS,
};
use super::scroll::SpringConfig;
use super::text_utils::{count_graphemes, is_need_split_char};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordSegment {
    pub text: Option<String>,
    pub start_time: f64,
    pub end_time: f64,
    pub frac: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SweepWord {
    pub word: String,
    pub start_time: f64,
    pub end_time: f64,
    pub width: f64,
    #[serde(default)]
    pub span_width: Option<f64>,
    #[serde(default)]
    pub row_x: Option<f64>,
    #[serde(default)]
    pub padding: f64,
    #[serde(default)]
    pub gap_after: f64,
    #[serde(default)]
    pub is_sub_syllable: Option<bool>,
    #[serde(default)]
    pub is_internal_segment: bool,
    #[serde(default)]
    pub is_standalone_syl: Option<bool>,
    #[serde(default)]
    pub word_char_len: Option<usize>,
    #[serde(default)]
    pub syl_char_len: Option<usize>,
    #[serde(default)]
    pub is_split_script: Option<bool>,
    #[serde(default)]
    pub has_wider_wrap: bool,
    #[serde(default)]
    pub is_pronunciation: bool,
    #[serde(default)]
    pub segments: Option<Vec<WordSegment>>,
    #[serde(default, rename = "_wordIdx")]
    pub word_idx: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RowSweepTimeline {
    pub times: Vec<f64>,
    pub positions: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FadeGradientSpec {
    pub gradient_css: String,
    pub total_aspect: f64,
    pub left_percent: f64,
    pub right_percent: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaskKeyframe {
    pub offset: f64,
    pub x_pos_px: f64,
    pub position_css: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasuredTrackItem {
    pub target_id: usize,
    pub track_key: String,
    pub word: String,
    pub start_time: f64,
    pub end_time: f64,
    pub width: f64,
    pub wrap_width: f64,
    pub height: f64,
    pub sweep_width: f64,
    pub padding: f64,
    pub gap_after: f64,
    pub row_top: Option<f64>,
    pub row_left: Option<f64>,
    pub is_sub_syllable: bool,
    pub is_standalone_syl: bool,
    pub word_char_len: usize,
    pub syl_char_len: usize,
    pub is_split_script: bool,
    pub has_wider_wrap: bool,
    pub is_pronunciation: bool,
    pub container_width: f64,
    pub rtl: bool,
    #[serde(default)]
    pub segments: Option<Vec<WordSegment>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualRowLayout {
    pub track_key: String,
    pub target_ids: Vec<usize>,
    pub words: Vec<SweepWord>,
    pub fade_width: f64,
    pub container_width: f64,
    pub next_row_snap_ms: f64,
    pub rtl_flags: Vec<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineMaskLayout {
    pub rows: Vec<VisualRowLayout>,
    pub line_start_time_ms: f64,
    pub line_end_time_ms: f64,
    pub total_fade_duration_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MaskPlayState {
    Paused,
    Running,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaskTrackAnim {
    pub target_id: usize,
    pub frames: Vec<MaskKeyframe>,
    pub bounds_lo_ms: f64,
    pub bounds_hi_ms: f64,
    pub gradient: FadeGradientSpec,
    pub size_css: String,
    pub rtl: bool,
    pub play_state: MaskPlayState,
    pub current_time_ms: f64,
    pub playback_rate: f64,
    pub anchor_wall_ms: f64,
}

impl MaskTrackAnim {
    pub fn live_time_ms(&self, now_ms: f64, total_fade_duration: f64) -> f64 {
        let t = match self.play_state {
            MaskPlayState::Running => {
                self.current_time_ms + (now_ms - self.anchor_wall_ms).max(0.0) * self.playback_rate
            }
            MaskPlayState::Paused => self.current_time_ms,
        };
        t.clamp(0.0, total_fade_duration)
    }

    pub fn pause_at(&mut self, time_ms: f64, now_ms: f64) {
        self.current_time_ms = time_ms;
        self.anchor_wall_ms = now_ms;
        self.play_state = MaskPlayState::Paused;
    }

    pub fn play_from(&mut self, time_ms: f64, rate: f64, now_ms: f64) {
        self.current_time_ms = time_ms;
        self.playback_rate = rate;
        self.anchor_wall_ms = now_ms;
        self.play_state = MaskPlayState::Running;
    }

    pub fn eval_x_px(&self, now_ms: f64, total_fade_duration: f64) -> f64 {
        if total_fade_duration <= 0.0 {
            return eval_mask_x_px(&self.frames, 1.0);
        }
        let t_norm =
            (self.live_time_ms(now_ms, total_fade_duration) / total_fade_duration).clamp(0.0, 1.0);
        eval_mask_x_px(&self.frames, t_norm)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineMaskAnimator {
    pub tracks: Vec<MaskTrackAnim>,
    pub total_fade_duration: f64,
    pub last_t: f64,
    pub playing: bool,
    pub rate: f64,
    pub filling: bool,
    pub fill_deadline_ms: Option<f64>,
}

impl LineMaskAnimator {
    pub fn from_layout(
        layout: &LineMaskLayout,
        spring_cfg: &SpringConfig,
        use_background_wipe: bool,
    ) -> Self {
        let total_fade_duration = layout.total_fade_duration_ms.max(1.0);
        let mut tracks = Vec::new();

        for row in &layout.rows {
            if row.words.is_empty() {
                continue;
            }
            let mut row_timeline = build_row_sweep_timeline(
                &row.words,
                row.fade_width,
                layout.line_start_time_ms,
                total_fade_duration,
                row.container_width,
                row.next_row_snap_ms,
            );
            if spring_cfg.sweep_enabled {
                row_timeline = apply_spring_to_row_timeline(
                    &row_timeline,
                    total_fade_duration,
                    spring_cfg.sweep_zeta,
                    spring_cfg.sweep_response,
                );
            }

            for (i, w) in row.words.iter().enumerate() {
                let target_id = row.target_ids.get(i).copied().unwrap_or(i);
                let rtl = row.rtl_flags.get(i).copied().unwrap_or(false);
                let width_before = w.row_x.unwrap_or(0.0);
                let total_word_width = (w.width + w.padding * 2.0).max(1.0);
                let gradient = generate_fade_gradient(
                    row.fade_width / total_word_width,
                    if rtl { "to left" } else { "to right" },
                    use_background_wipe,
                );
                let size_css = format!("{:.3}% 100%", gradient.total_aspect * 100.0);
                let frames = build_target_mask_frames(
                    &row_timeline,
                    w.width,
                    w.padding,
                    width_before,
                    row.fade_width,
                    rtl,
                );
                let (lo_norm, hi_norm) = mask_static_window(&frames);
                tracks.push(MaskTrackAnim {
                    target_id,
                    frames,
                    bounds_lo_ms: lo_norm * total_fade_duration,
                    bounds_hi_ms: hi_norm * total_fade_duration,
                    gradient,
                    size_css,
                    rtl,
                    play_state: MaskPlayState::Paused,
                    current_time_ms: 0.0,
                    playback_rate: 1.0,
                    anchor_wall_ms: 0.0,
                });
            }
        }

        Self {
            tracks,
            total_fade_duration,
            last_t: -1.0,
            playing: false,
            rate: 1.0,
            filling: false,
            fill_deadline_ms: None,
        }
    }

    pub fn get_current_time(&mut self, now_ms: f64) -> f64 {
        if self.playing && !self.tracks.is_empty() {
            for track in &self.tracks {
                if track.play_state == MaskPlayState::Running {
                    let ct = track.live_time_ms(now_ms, self.total_fade_duration);
                    if ct.is_finite() {
                        self.last_t = ct.clamp(0.0, self.total_fade_duration);
                        break;
                    }
                }
            }
        }
        self.last_t
    }

    pub fn sync(
        &mut self,
        relative_time_ms: f64,
        is_playing: bool,
        playback_rate: f64,
        now_ms: f64,
    ) {
        if self.filling {
            self.cancel_fill(now_ms);
        }
        let rate = if playback_rate.is_finite() && playback_rate > 0.0 {
            playback_rate
        } else {
            1.0
        };
        if !is_playing || relative_time_ms < 0.0 {
            let clamped = relative_time_ms.clamp(0.0, self.total_fade_duration);
            if self.playing {
                self.playing = false;
                for track in &mut self.tracks {
                    track.pause_at(clamped, now_ms);
                }
                self.last_t = clamped;
                return;
            }
            self.set_current_time(clamped, now_ms);
            return;
        }

        let t = relative_time_ms.clamp(0.0, self.total_fade_duration);
        let rate_changed = (self.rate - rate).abs() > f64::EPSILON;
        self.rate = rate;

        if !self.playing {
            self.playing = true;
            self.last_t = t;
            for track in &mut self.tracks {
                if t >= track.bounds_hi_ms {
                    track.playback_rate = rate;
                    track.pause_at(self.total_fade_duration, now_ms);
                } else {
                    track.play_from(t, rate, now_ms);
                }
            }
            return;
        }

        self.last_t = t;
        for track in &mut self.tracks {
            if rate_changed && (track.playback_rate - rate).abs() > f64::EPSILON {
                let live = track.live_time_ms(now_ms, self.total_fade_duration);
                track.current_time_ms = live;
                track.anchor_wall_ms = now_ms;
                track.playback_rate = rate;
            }
            if t >= track.bounds_hi_ms {
                if track.play_state == MaskPlayState::Running {
                    track.pause_at(self.total_fade_duration, now_ms);
                }
                continue;
            }
            let cur = track.live_time_ms(now_ms, self.total_fade_duration);
            if track.play_state != MaskPlayState::Running
                || !cur.is_finite()
                || (cur - t).abs() > MASK_DRIFT_RESYNC_MS
            {
                track.play_from(t, rate, now_ms);
            }
        }
    }

    pub fn pause(&mut self, relative_time_ms: Option<f64>, now_ms: f64) {
        if self.filling {
            return;
        }
        let clamped = match relative_time_ms {
            Some(rt) => rt.clamp(0.0, self.total_fade_duration),
            None => self.get_current_time(now_ms),
        };
        self.playing = false;
        self.last_t = clamped.max(0.0);
        for track in &mut self.tracks {
            if clamped >= 0.0 {
                track.pause_at(clamped, now_ms);
            } else {
                track.play_state = MaskPlayState::Paused;
            }
        }
    }

    pub fn set_current_time(&mut self, relative_time_ms: f64, now_ms: f64) {
        if self.filling {
            self.cancel_fill(now_ms);
        }
        if self.playing {
            self.playing = false;
            for track in &mut self.tracks {
                let live = track.live_time_ms(now_ms, self.total_fade_duration);
                track.pause_at(live, now_ms);
            }
        }
        let t = relative_time_ms.clamp(0.0, self.total_fade_duration);
        if (t - self.last_t).abs() < f64::EPSILON {
            return;
        }
        let prev = self.last_t;
        self.last_t = t;
        if prev < 0.0 {
            for track in &mut self.tracks {
                track.pause_at(t, now_ms);
            }
            return;
        }
        for track in &mut self.tracks {
            if t < track.bounds_lo_ms && prev < track.bounds_lo_ms {
                continue;
            }
            if t > track.bounds_hi_ms && prev > track.bounds_hi_ms {
                continue;
            }
            track.pause_at(t, now_ms);
        }
    }

    pub fn cancel_fill(&mut self, now_ms: f64) {
        self.fill_deadline_ms = None;
        if self.filling || self.playing {
            self.filling = false;
            self.playing = false;
            for track in &mut self.tracks {
                let live = track.live_time_ms(now_ms, self.total_fade_duration);
                track.pause_at(live, now_ms);
                track.playback_rate = 1.0;
            }
            self.last_t = -1.0;
        }
    }

    pub fn fill_to_end(&mut self, duration_ms: f64, now_ms: f64) -> bool {
        self.fill_deadline_ms = None;
        let live_t = self.get_current_time(now_ms);
        self.playing = false;
        let start_t = live_t.clamp(0.0, self.total_fade_duration);
        let remaining = self.total_fade_duration - start_t;
        if !(remaining > 1.0) || !(duration_ms > 0.0) || self.tracks.is_empty() {
            self.dispose();
            return true;
        }
        self.filling = true;
        self.fill_deadline_ms = Some(now_ms + duration_ms);
        let fill_rate = remaining / duration_ms;
        for track in &mut self.tracks {
            if start_t >= track.bounds_hi_ms {
                track.pause_at(self.total_fade_duration, now_ms);
            } else {
                track.play_from(start_t, fill_rate, now_ms);
            }
        }
        false
    }

    pub fn poll_fill_done(&mut self, now_ms: f64) -> bool {
        if let Some(deadline) = self.fill_deadline_ms
            && now_ms >= deadline
        {
            self.dispose();
            return true;
        }
        false
    }

    pub fn eval_target_x_px(&self, target_id: usize, now_ms: f64) -> Option<f64> {
        self.tracks
            .iter()
            .find(|t| t.target_id == target_id)
            .map(|t| t.eval_x_px(now_ms, self.total_fade_duration))
    }

    pub fn dispose(&mut self) {
        self.fill_deadline_ms = None;
        self.filling = false;
        self.playing = false;
        self.tracks.clear();
    }
}

pub fn split_visual_rows_and_compute_layout(
    items: &[MeasuredTrackItem],
    line_start_time_ms: f64,
    initial_line_end_time_ms: f64,
    main_sweep_width: f64,
) -> LineMaskLayout {
    let mut track_order: Vec<String> = Vec::new();
    let mut grouped: Vec<Vec<&MeasuredTrackItem>> = Vec::new();
    let mut line_end_time = initial_line_end_time_ms;

    for item in items {
        if item.end_time > line_end_time {
            line_end_time = item.end_time;
        }
        if let Some(pos) = track_order.iter().position(|k| k == &item.track_key) {
            grouped[pos].push(item);
        } else {
            track_order.push(item.track_key.clone());
            grouped.push(vec![item]);
        }
    }

    let mut row_items: Vec<Vec<&MeasuredTrackItem>> = Vec::new();
    let mut row_keys: Vec<String> = Vec::new();

    for (t_idx, list) in grouped.into_iter().enumerate() {
        if list.is_empty() {
            continue;
        }
        let key = &track_order[t_idx];
        let mut cur_row: Vec<&MeasuredTrackItem> = vec![list[0]];
        let mut cur_top = list[0].row_top;

        for &item in &list[1..] {
            let prev = *cur_row.last().unwrap();
            let min_step = 6.0_f64.max(prev.height.min(item.height) * 0.6);
            let vertical_wrap = match (cur_top, item.row_top) {
                (Some(ct), Some(it)) => (it - ct).abs() > min_step,
                _ => false,
            };
            let dir_wrap = item.rtl != prev.rtl;
            let horizontal_wrap = if !dir_wrap {
                match (item.row_left, prev.row_left) {
                    (Some(il), Some(pl)) => {
                        if !item.rtl {
                            il < pl - 2.0
                        } else {
                            il > pl + 2.0
                        }
                    }
                    _ => false,
                }
            } else {
                false
            };

            if vertical_wrap || dir_wrap || horizontal_wrap {
                row_items.push(cur_row);
                row_keys.push(key.clone());
                cur_row = vec![item];
                cur_top = item.row_top;
            } else {
                cur_row.push(item);
                if cur_top.is_none() && item.row_top.is_some() {
                    cur_top = item.row_top;
                }
            }
        }
        if !cur_row.is_empty() {
            row_items.push(cur_row);
            row_keys.push(key.clone());
        }
    }

    let mut rows: Vec<VisualRowLayout> = Vec::with_capacity(row_items.len());
    for (r, row) in row_items.iter().enumerate() {
        let m = row.len();
        if m == 0 {
            continue;
        }
        let row0 = row[0];
        let row_rtl = row0.rtl;
        let has_native_coords = row0.row_left.is_some();
        let origin_edge = if let Some(rl0) = row0.row_left {
            if row_rtl {
                rl0 + row0.padding + row0.width
            } else {
                rl0 + row0.padding
            }
        } else {
            0.0
        };

        let mut row_xs = vec![0.0_f64; m];
        let mut fallback_x = 0.0_f64;
        for i in 0..m {
            let w = row[i];
            let mut rx = fallback_x;
            if has_native_coords
                && w.rtl == row_rtl
                && let Some(rl) = w.row_left
            {
                let edge = if row_rtl {
                    rl + w.padding + w.width
                } else {
                    rl + w.padding
                };
                let native_x = if row_rtl {
                    origin_edge - edge
                } else {
                    edge - origin_edge
                };
                if i == 0 || native_x >= fallback_x - 2.0 {
                    rx = native_x.max(0.0);
                }
            }
            row_xs[i] = rx;
            let base_advance = if w.has_wider_wrap && !w.is_sub_syllable {
                w.width.max(w.wrap_width)
            } else {
                w.width
            } + w.gap_after;
            fallback_x = rx + base_advance;
        }

        let mut sweep_words = Vec::with_capacity(m);
        let mut target_ids = Vec::with_capacity(m);
        let mut rtl_flags = Vec::with_capacity(m);
        for i in 0..m {
            let w = row[i];
            let span_width = if i + 1 < m {
                w.width.max(row_xs[i + 1] - row_xs[i])
            } else {
                w.width
            };
            target_ids.push(w.target_id);
            rtl_flags.push(w.rtl);
            sweep_words.push(SweepWord {
                word: w.word.clone(),
                start_time: w.start_time,
                end_time: w.end_time,
                width: w.width,
                span_width: Some(span_width),
                row_x: Some(row_xs[i]),
                padding: w.padding,
                gap_after: w.gap_after,
                is_sub_syllable: Some(w.is_sub_syllable),
                is_internal_segment: false,
                is_standalone_syl: Some(w.is_standalone_syl),
                word_char_len: Some(w.word_char_len),
                syl_char_len: Some(w.syl_char_len),
                is_split_script: Some(w.is_split_script),
                has_wider_wrap: w.has_wider_wrap,
                is_pronunciation: w.is_pronunciation,
                segments: w.segments.clone(),
                word_idx: i,
            });
        }

        if let Some(last_w) = row.last()
            && last_w.is_split_script
            && !last_w.is_pronunciation
        {
            let tail_end = last_w.end_time + SPLIT_RUSH_TAIL_MS;
            if tail_end > line_end_time {
                line_end_time = tail_end;
            }
        }

        let fade_width = if main_sweep_width > 0.0 {
            main_sweep_width
        } else if row0.sweep_width > 0.0 {
            row0.sweep_width
        } else {
            row0.height * 0.88
        };

        let mut next_row_snap_ms = f64::INFINITY;
        if r + 1 < row_items.len()
            && row_keys[r + 1] == row_keys[r]
            && let Some(next_first) = row_items[r + 1].first()
            && (next_first.is_pronunciation || !next_first.is_split_script)
        {
            next_row_snap_ms = next_first.start_time;
        }

        rows.push(VisualRowLayout {
            track_key: row_keys[r].clone(),
            target_ids,
            words: sweep_words,
            fade_width,
            container_width: row0.container_width,
            next_row_snap_ms,
            rtl_flags,
        });
    }

    let total_fade_duration_ms = (line_end_time - line_start_time_ms).max(1.0);
    LineMaskLayout {
        rows,
        line_start_time_ms,
        line_end_time_ms: line_end_time,
        total_fade_duration_ms,
    }
}

pub fn generate_fade_gradient(
    width_ratio: f64,
    dir: &str,
    is_background: bool,
) -> FadeGradientSpec {
    let total_aspect = 2.0 + width_ratio;
    let half_fade_percent = (width_ratio / total_aspect) * 50.0;
    let left_percent = 50.0 - half_fade_percent;
    let right_percent = 50.0 + half_fade_percent;

    let gradient_css = if is_background {
        let bright = "var(--lyplus-text-primary, #fff)";
        let dark = "var(--lyplus-text-secondary, rgba(255, 255, 255, 0.35))";
        format!(
            "linear-gradient({dir}, {bright} {:.3}%, {dark} {:.3}%)",
            left_percent, right_percent
        )
    } else {
        let bright = "rgb(0 0 0 / 1)";
        let dark = "rgb(0 0 0 / var(--lyplus-mask-dim-alpha, 0.35))";
        format!(
            "linear-gradient({dir}, {bright} {:.3}%, {dark} {:.3}%)",
            left_percent, right_percent
        )
    };

    FadeGradientSpec {
        gradient_css,
        total_aspect,
        left_percent,
        right_percent,
    }
}

pub fn mask_static_window(frames: &[MaskKeyframe]) -> (f64, f64) {
    let n = frames.len();
    if n < 2 {
        return (-1.0, 2.0);
    }
    let first = &frames[0].position_css;
    let last = &frames[n - 1].position_css;
    let mut lo = 0usize;
    while lo + 1 < n && frames[lo + 1].position_css == *first {
        lo += 1;
    }
    let mut hi = n - 1;
    while hi > 0 && frames[hi - 1].position_css == *last {
        hi -= 1;
    }
    (frames[lo].offset, frames[hi].offset)
}

pub fn flatten_segments(words: &[SweepWord]) -> Vec<SweepWord> {
    let any = words.iter().any(|w| w.segments.is_some());
    if !any {
        return words
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let mut cloned = w.clone();
                cloned.word_idx = i;
                cloned
            })
            .collect();
    }

    let mut pieces = Vec::new();
    for (i, w) in words.iter().enumerate() {
        let Some(segs) = w.segments.as_ref() else {
            let mut cloned = w.clone();
            cloned.word_idx = i;
            pieces.push(cloned);
            continue;
        };
        let base_row_x = w.row_x.unwrap_or(0.0);
        let total_span = w.span_width.unwrap_or(w.width + w.gap_after);
        let mut cum_w = 0.0;
        for (k, seg) in segs.iter().enumerate() {
            let is_last_seg = k + 1 == segs.len();
            let seg_w = w.width * seg.frac;
            let seg_span = if is_last_seg {
                seg_w.max(total_span - cum_w)
            } else {
                seg_w
            };
            pieces.push(SweepWord {
                word_idx: i,
                word: seg.text.clone().unwrap_or_else(|| w.word.clone()),
                start_time: seg.start_time,
                end_time: seg.end_time,
                width: seg_w,
                span_width: Some(seg_span),
                row_x: Some(base_row_x + cum_w),
                padding: w.padding,
                gap_after: if is_last_seg { w.gap_after } else { 0.0 },
                is_sub_syllable: if is_last_seg {
                    w.is_sub_syllable
                } else {
                    Some(true)
                },
                is_internal_segment: !is_last_seg,
                is_standalone_syl: if is_last_seg {
                    w.is_standalone_syl
                } else {
                    Some(false)
                },
                word_char_len: w.word_char_len,
                syl_char_len: w.syl_char_len,
                is_split_script: w.is_split_script,
                has_wider_wrap: w.has_wider_wrap,
                is_pronunciation: w.is_pronunciation,
                segments: None,
            });
            cum_w += seg_w;
        }
    }
    pieces
}

pub fn compute_sweep_lead(fade_width: f64, piece: &SweepWord, is_row_end: bool) -> f64 {
    if piece.is_internal_segment {
        return 0.0;
    }

    let is_split_script = piece
        .is_split_script
        .unwrap_or_else(|| is_need_split_char(piece.word.trim()));
    if is_split_script && !piece.has_wider_wrap {
        return 0.0;
    }

    if is_row_end {
        return fade_width;
    }

    let is_sub_syllable = piece.is_sub_syllable.unwrap_or(piece.gap_after == 0.0);
    let syl_len = piece
        .syl_char_len
        .unwrap_or_else(|| count_graphemes(piece.word.trim()));
    if is_sub_syllable {
        return fade_width * if syl_len <= 2 { 0.25 } else { 0.12 };
    }

    let word_len = piece.word_char_len.unwrap_or(syl_len);
    fade_width * if word_len <= 2 { 0.5 } else { 0.25 }
}

pub fn build_row_sweep_timeline(
    words: &[SweepWord],
    fade_width: f64,
    line_start_time: f64,
    total_fade_duration: f64,
    row_container_width: f64,
    next_row_snap_ms: f64,
) -> RowSweepTimeline {
    let pieces = flatten_segments(words);
    let mut times: Vec<f64> = vec![0.0];
    let mut positions: Vec<f64> = vec![0.0];
    let mut last_time = 0.0_f64;
    let mut last_time_ms = line_start_time;
    let mut current_line_p = 0.0_f64;

    let push_point =
        |t: f64, p: f64, times: &mut Vec<f64>, positions: &mut Vec<f64>, last_time: &mut f64| {
            let time = 1.0_f64.min((*last_time).max(t));
            let len = times.len();
            if len >= 2
                && (positions[len - 1] - p).abs() < 0.01
                && (positions[len - 2] - p).abs() < 0.01
            {
                times[len - 1] = time;
                positions[len - 1] = p;
            } else if len >= 1
                && (times[len - 1] - time).abs() < 1e-6
                && (positions[len - 1] - p).abs() < 0.01
            {
                positions[len - 1] = p;
            } else {
                times.push(time);
                positions.push(p);
            }
            *last_time = time;
        };

    let mut fallback_x = 0.0_f64;
    for j in 0..pieces.len() {
        let piece = &pieces[j];
        let piece_x = piece.row_x.unwrap_or(fallback_x);
        let word_width = piece.width + piece.gap_after;
        let span_width = piece.span_width.unwrap_or(word_width);

        let effective_start = last_time_ms.max(piece.start_time);
        let effective_end = effective_start.max(piece.end_time);
        let start_offset =
            1.0_f64.min(last_time.max((effective_start - line_start_time) / total_fade_duration));
        let start_line_p = current_line_p.max(piece_x);

        if start_offset > last_time {
            push_point(
                start_offset,
                current_line_p,
                &mut times,
                &mut positions,
                &mut last_time,
            );
            if (start_line_p - current_line_p).abs() > 0.01 {
                push_point(
                    start_offset,
                    start_line_p,
                    &mut times,
                    &mut positions,
                    &mut last_time,
                );
            }
        } else if (start_line_p - current_line_p).abs() > 0.01 {
            if j == 0 && times.len() == 1 && start_offset == 0.0 {
                positions[0] = start_line_p;
            } else {
                push_point(
                    start_offset,
                    start_line_p,
                    &mut times,
                    &mut positions,
                    &mut last_time,
                );
            }
        }
        current_line_p = start_line_p;

        let next_piece = pieces.get(j + 1);
        let is_row_end = j + 1 == pieces.len();
        let next_start_time = if let Some(np) = next_piece {
            np.start_time
        } else if is_row_end && next_row_snap_ms.is_finite() {
            next_row_snap_ms
        } else {
            f64::INFINITY
        };

        let lead_px = compute_sweep_lead(fade_width, piece, is_row_end);
        let is_split_script = piece
            .is_split_script
            .unwrap_or_else(|| is_need_split_char(piece.word.trim()));
        let include_end_pad =
            is_row_end && !piece.is_internal_segment && (!is_split_script || piece.has_wider_wrap);
        let target_end_line_p = current_line_p.max(
            piece_x + word_width + lead_px + if include_end_pad { piece.padding } else { 0.0 },
        );
        let move_px = target_end_line_p - current_line_p;
        let dur = effective_end - effective_start;
        let allow_split_rush =
            is_row_end && !piece.is_internal_segment && is_split_script && !piece.is_pronunciation;
        let row_edge_full_p = row_container_width.max(piece_x + word_width) + fade_width;
        let pad_snap_p = piece_x + word_width + fade_width + piece.padding;

        if dur > 0.0 && next_start_time < effective_end {
            let cut_time = effective_start.max(next_start_time);
            let fraction = (cut_time - effective_start) / dur;
            let cut_offset =
                1.0_f64.min(start_offset.max((cut_time - line_start_time) / total_fade_duration));

            if fraction > 0.0 && cut_offset > start_offset {
                current_line_p += move_px * fraction;
                push_point(
                    cut_offset,
                    current_line_p,
                    &mut times,
                    &mut positions,
                    &mut last_time,
                );
            }
            current_line_p = if is_row_end {
                target_end_line_p.max(pad_snap_p)
            } else {
                target_end_line_p
            };
            push_point(
                cut_offset,
                current_line_p,
                &mut times,
                &mut positions,
                &mut last_time,
            );
            last_time_ms = cut_time;
        } else {
            let end_offset = if dur > 0.0 {
                1.0_f64
                    .min(start_offset.max((effective_end - line_start_time) / total_fade_duration))
            } else {
                start_offset
            };

            current_line_p = target_end_line_p;
            push_point(
                end_offset,
                current_line_p,
                &mut times,
                &mut positions,
                &mut last_time,
            );
            last_time_ms = effective_end;

            if allow_split_rush {
                let tail_end_ms =
                    (line_start_time + total_fade_duration).min(effective_end + SPLIT_RUSH_TAIL_MS);
                let tail_offset = 1.0_f64
                    .min(end_offset.max((tail_end_ms - line_start_time) / total_fade_duration));
                let tail_target_p = current_line_p.max(row_edge_full_p).max(pad_snap_p);
                if tail_offset > last_time {
                    current_line_p = tail_target_p;
                    push_point(
                        tail_offset,
                        current_line_p,
                        &mut times,
                        &mut positions,
                        &mut last_time,
                    );
                    last_time_ms = tail_end_ms;
                }
            }
        }

        fallback_x = piece_x + span_width;
    }

    if last_time < 1.0 {
        push_point(
            1.0,
            current_line_p,
            &mut times,
            &mut positions,
            &mut last_time,
        );
    }
    if let Some(last) = times.last_mut() {
        *last = 1.0;
    }

    RowSweepTimeline { times, positions }
}

pub fn apply_spring_to_row_timeline(
    timeline: &RowSweepTimeline,
    total_fade_duration_ms: f64,
    zeta: f64,
    response_sec: f64,
) -> RowSweepTimeline {
    let src_times = &timeline.times;
    let src_pos = &timeline.positions;
    if src_times.len() < 2 || total_fade_duration_ms <= 0.0 || response_sec <= 0.0 {
        return timeline.clone();
    }

    let total_sec = total_fade_duration_ms / 1000.0;
    let omega = (2.0 * std::f64::consts::PI) / response_sec.max(0.02);
    let omega_sq = omega * omega;
    let damp = 2.0 * zeta * omega;

    let sample_dt_ms = 12.0_f64.max(total_fade_duration_ms / 480.0);
    let num_samples = 2usize.max((total_fade_duration_ms / sample_dt_ms).ceil() as usize);
    let dt_out_sec = total_sec / num_samples as f64;
    let sub_steps = 1usize.max((dt_out_sec / 0.004).ceil() as usize);
    let dt = dt_out_sec / sub_steps as f64;

    let mut seg = 0usize;
    let mut sample_target = |t_norm: f64| -> f64 {
        while seg < src_times.len() - 2 && t_norm > src_times[seg + 1] {
            seg += 1;
        }
        let t0 = src_times[seg];
        let t1 = src_times[seg + 1];
        if t1 <= t0 {
            return src_pos[seg + 1];
        }
        let alpha = ((t_norm - t0) / (t1 - t0)).clamp(0.0, 1.0);
        src_pos[seg] + (src_pos[seg + 1] - src_pos[seg]) * alpha
    };

    let mut x = src_pos[0];
    let mut v = 0.0_f64;
    let mut out_times = vec![0.0_f64];
    let mut out_pos = vec![x];
    let mut last_emitted_x = x;
    let mut was_idle = false;
    let mut last_idle_time = 0.0_f64;
    let mut last_idle_x = x;

    for i in 1..=num_samples {
        let t_start_sec = (i - 1) as f64 * dt_out_sec;
        for s in 0..sub_steps {
            let t_sub_norm = 1.0_f64.min((t_start_sec + (s + 1) as f64 * dt) / total_sec);
            let target = sample_target(t_sub_norm);
            let acc = omega_sq * (target - x) - damp * v;
            v += acc * dt;
            x += v * dt;
        }

        let t_norm = if i == num_samples {
            1.0
        } else {
            i as f64 / num_samples as f64
        };
        let target_now = sample_target(t_norm);
        let is_idle =
            (x - last_emitted_x).abs() < 0.05 && v.abs() < 0.5 && (target_now - x).abs() < 0.05;

        if is_idle && i < num_samples {
            was_idle = true;
            last_idle_time = t_norm;
            last_idle_x = x;
            continue;
        }

        if was_idle {
            out_times.push(last_idle_time);
            out_pos.push(last_idle_x);
            was_idle = false;
        }

        let final_x = if i == num_samples {
            src_pos[src_pos.len() - 1]
        } else {
            x
        };
        out_times.push(t_norm);
        out_pos.push(final_x);
        last_emitted_x = final_x;
    }

    RowSweepTimeline {
        times: out_times,
        positions: out_pos,
    }
}

pub fn apply_spring_to_row_timeline_default(
    timeline: &RowSweepTimeline,
    total_fade_duration_ms: f64,
) -> RowSweepTimeline {
    apply_spring_to_row_timeline(
        timeline,
        total_fade_duration_ms,
        DEFAULT_SWEEP_SPRING_ZETA,
        DEFAULT_SWEEP_SPRING_RESPONSE_SEC,
    )
}

fn format_fixed_2(val: f64) -> String {
    super::text_utils::js_to_fixed(val, 2)
}

pub fn build_target_mask_frames(
    timeline: &RowSweepTimeline,
    target_width: f64,
    target_padding: f64,
    width_before: f64,
    fade_width: f64,
    rtl: bool,
) -> Vec<MaskKeyframe> {
    let min_offset = -(target_width + target_padding * 2.0 + fade_width);
    let base_shift = min_offset + target_padding - width_before;
    let times = &timeline.times;
    let positions = &timeline.positions;

    let mut frames: Vec<MaskKeyframe> = Vec::new();
    let mut pos_tags: Vec<String> = Vec::new();

    let emit_clamped = |time: f64,
                        clamped_val: f64,
                        frames: &mut Vec<MaskKeyframe>,
                        pos_tags: &mut Vec<String>| {
        let raw_x = if rtl {
            min_offset - clamped_val
        } else {
            clamped_val
        };
        let x_tag = format_fixed_2(raw_x);
        let x_parsed = x_tag.parse::<f64>().unwrap_or(raw_x);
        let pos_css = format!("{x_tag}px 0");
        let f_len = frames.len();
        if f_len >= 2 && pos_tags[f_len - 1] == x_tag && pos_tags[f_len - 2] == x_tag {
            frames[f_len - 1].offset = time;
            return;
        }
        if f_len >= 1
            && (frames[f_len - 1].offset - time).abs() < 1e-6
            && pos_tags[f_len - 1] == x_tag
        {
            return;
        }
        frames.push(MaskKeyframe {
            offset: time,
            x_pos_px: x_parsed,
            position_css: pos_css,
        });
        pos_tags.push(x_tag);
    };

    let mut last_pos = base_shift + positions[0];
    let mut last_time = times[0];
    let init_clamped = if positions[0] <= 0.0 {
        min_offset
    } else {
        last_pos.clamp(min_offset, 0.0)
    };
    emit_clamped(last_time, init_clamped, &mut frames, &mut pos_tags);

    for k in 1..times.len() {
        let time = 1.0_f64.min(last_time.max(times[k]));
        let prev_p = positions[k - 1];
        let cur_p = positions[k];
        if prev_p <= 0.0 && cur_p > 0.0 && base_shift > min_offset {
            emit_clamped(
                last_time,
                base_shift.clamp(min_offset, 0.0),
                &mut frames,
                &mut pos_tags,
            );
        }
        let cur_pos = base_shift + cur_p;
        let move_offset = cur_pos - last_pos;
        let duration = time - last_time;

        if duration > 0.0 && move_offset != 0.0 {
            let ms_per_pixel = (duration / move_offset).abs();

            if cur_pos > min_offset && last_pos < min_offset {
                let static_time =
                    duration.min(0.0_f64.max((last_pos - min_offset).abs() * ms_per_pixel));
                emit_clamped(
                    1.0_f64.min(last_time.max(last_time + static_time)),
                    min_offset,
                    &mut frames,
                    &mut pos_tags,
                );
            }

            if cur_pos > 0.0 && last_pos < 0.0 {
                let static_time = duration.min(0.0_f64.max(last_pos.abs() * ms_per_pixel));
                emit_clamped(
                    1.0_f64.min(last_time.max(last_time + static_time)),
                    0.0,
                    &mut frames,
                    &mut pos_tags,
                );
            }
        }

        let clamped = if cur_p <= 0.0 {
            min_offset
        } else {
            cur_pos.clamp(min_offset, 0.0)
        };
        emit_clamped(time, clamped, &mut frames, &mut pos_tags);
        last_pos = cur_pos;
        last_time = time;
    }

    if frames.len() == 1 {
        emit_clamped(
            1.0,
            last_pos.clamp(min_offset, 0.0),
            &mut frames,
            &mut pos_tags,
        );
    } else if let Some(last) = frames.last_mut() {
        last.offset = 1.0;
    }

    frames
}

pub fn build_mask_frames(
    words: &[SweepWord],
    target_index: usize,
    fade_width: f64,
    line_start_time: f64,
    total_fade_duration: f64,
    rtl: bool,
    width_before_opt: Option<f64>,
) -> Vec<MaskKeyframe> {
    let target_word = &words[target_index];
    let width_before = match width_before_opt {
        Some(wb) => wb,
        None => {
            if let Some(rx) = target_word.row_x {
                rx
            } else {
                let mut wb = 0.0;
                for wk in &words[..target_index] {
                    wb += wk.span_width.unwrap_or(wk.width + wk.gap_after);
                }
                wb
            }
        }
    };
    let timeline = build_row_sweep_timeline(
        words,
        fade_width,
        line_start_time,
        total_fade_duration,
        0.0,
        f64::INFINITY,
    );
    build_target_mask_frames(
        &timeline,
        target_word.width,
        target_word.padding,
        width_before,
        fade_width,
        rtl,
    )
}

pub fn eval_mask_x_px(frames: &[MaskKeyframe], t_norm: f64) -> f64 {
    if frames.is_empty() {
        return 0.0;
    }
    if t_norm <= frames[0].offset {
        return frames[0].x_pos_px;
    }
    let last = &frames[frames.len() - 1];
    if t_norm >= last.offset {
        return last.x_pos_px;
    }
    for i in 0..frames.len() - 1 {
        let a = &frames[i];
        let b = &frames[i + 1];
        if t_norm >= a.offset && t_norm <= b.offset {
            let span = b.offset - a.offset;
            if span <= 1e-12 {
                return b.x_pos_px;
            }
            let local_t = (t_norm - a.offset) / span;
            return a.x_pos_px + (b.x_pos_px - a.x_pos_px) * local_t;
        }
    }
    last.x_pos_px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_row_sweep_timeline_includes_end_pad_and_smooth_split_rush() {
        let normal_word = SweepWord {
            word: "hello".to_string(),
            start_time: 1000.0,
            end_time: 2000.0,
            width: 80.0,
            span_width: Some(80.0),
            row_x: Some(0.0),
            padding: 10.0,
            gap_after: 0.0,
            is_sub_syllable: Some(false),
            is_internal_segment: false,
            is_standalone_syl: Some(true),
            word_char_len: Some(5),
            syl_char_len: Some(5),
            is_split_script: Some(false),
            has_wider_wrap: false,
            is_pronunciation: false,
            segments: None,
            word_idx: 0,
        };
        let tl =
            build_row_sweep_timeline(&[normal_word], 22.0, 1000.0, 1000.0, 200.0, f64::INFINITY);
        assert!((tl.positions.last().copied().unwrap() - (80.0 + 22.0 + 10.0)).abs() < 1e-6);

        let split_word = SweepWord {
            word: "桜".to_string(),
            start_time: 1000.0,
            end_time: 2000.0,
            width: 30.0,
            span_width: Some(30.0),
            row_x: Some(0.0),
            padding: 10.0,
            gap_after: 0.0,
            is_sub_syllable: Some(false),
            is_internal_segment: false,
            is_standalone_syl: Some(true),
            word_char_len: Some(1),
            syl_char_len: Some(1),
            is_split_script: Some(true),
            has_wider_wrap: false,
            is_pronunciation: false,
            segments: None,
            word_idx: 0,
        };
        let tl_split =
            build_row_sweep_timeline(&[split_word], 22.0, 1000.0, 1500.0, 100.0, f64::INFINITY);
        assert!(tl_split.positions.last().copied().unwrap() >= 100.0 + 22.0 - 1e-6);
    }
}
