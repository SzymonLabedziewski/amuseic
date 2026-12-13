use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::constants::{
    ACTIVATION_START_DELAY_LBL_MS, ACTIVATION_START_DELAY_WBW_MS, BACKWARD_SEEK_THRESHOLD_MS,
    CLICK_SEEK_WINDOW_MS, DEFAULT_SCROLL_BASE_DURATION_MS, DEFAULT_SUGGESTED_LINE_OFFSET_MS,
    INACTIVE_AFTER_BASE_MS, LAST_LINE_END_LOOK_AHEAD_MS, LYRIC_CLICK_LEAD_SEC,
    OVERLAP_LOOK_AHEAD_MIN_MS, PENDING_SEEK_WINDOW_MS, SCROLL_DURATION_MAX_MS,
    SCROLL_DURATION_MIN_MS, SCROLL_DURATION_SCALE, SCROLL_LEAD_GAP_MAX, SCROLL_LEAD_GAP_MIN,
    SCROLL_LEAD_MAX, SCROLL_LEAD_MIN, SEEK_JUMP_THRESHOLD_MS, SPRING_GAP_MAX_MS, SPRING_GAP_MIN_MS,
    SYNC_MAX_DELAY_MS, SYNC_MIN_TIMER_MS, SYNC_RAF_THRESHOLD_MS, USER_OFFSET_STEP_MS,
    WORD_OFFSET_MS,
};
use super::model::TimedLine;

#[inline]
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncState {
    pub last_active_index: usize,
    pub last_active_group_end_index: usize,
    pub active_line_indices: Vec<usize>,
    #[serde(default)]
    pub prev_active_line_indices: Vec<usize>,
    #[serde(default)]
    pub current_primary_active_index: Option<usize>,
    #[serde(default)]
    pub last_primary_active_index: Option<usize>,
    #[serde(default)]
    pub current_fullscreen_focused_index: Option<usize>,
    pub suggested_line_offset_ms: f64,
    pub scroll_base_duration_ms: f64,
    pub scroll_gap_t: Option<f64>,
    pub last_highlight_time: Option<f64>,
    pub last_predictive_time: Option<f64>,
    pub user_offset_ms: f64,
    pub offset_latency_ms: f64,
}

impl Default for SyncState {
    fn default() -> Self {
        Self {
            last_active_index: 0,
            last_active_group_end_index: 0,
            active_line_indices: Vec::new(),
            prev_active_line_indices: Vec::new(),
            current_primary_active_index: None,
            last_primary_active_index: None,
            current_fullscreen_focused_index: None,
            suggested_line_offset_ms: DEFAULT_SUGGESTED_LINE_OFFSET_MS,
            scroll_base_duration_ms: DEFAULT_SCROLL_BASE_DURATION_MS,
            scroll_gap_t: None,
            last_highlight_time: None,
            last_predictive_time: None,
            user_offset_ms: 0.0,
            offset_latency_ms: 0.0,
        }
    }
}

impl SyncState {
    pub fn reset_for_new_lyrics(&mut self) {
        self.last_active_index = 0;
        self.last_active_group_end_index = 0;
        self.active_line_indices.clear();
        self.prev_active_line_indices.clear();
        self.current_primary_active_index = None;
        self.last_primary_active_index = None;
        self.current_fullscreen_focused_index = None;
        self.suggested_line_offset_ms = DEFAULT_SUGGESTED_LINE_OFFSET_MS;
        self.scroll_base_duration_ms = DEFAULT_SCROLL_BASE_DURATION_MS;
        self.scroll_gap_t = None;
        self.last_highlight_time = None;
        self.last_predictive_time = None;
    }

    pub fn set_user_offset(&mut self, offset_ms: f64) -> bool {
        let next = js_round(offset_ms / USER_OFFSET_STEP_MS) * USER_OFFSET_STEP_MS;
        let changed = (self.user_offset_ms - next).abs() > f64::EPSILON;
        self.user_offset_ms = next;
        changed
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HighlightTickResult {
    pub effective_time_ms: f64,
    pub predictive_time_ms: f64,
    pub is_seek: bool,
    pub is_backward_seek: bool,
    pub active_indices: Vec<usize>,
    pub primary_active_index: Option<usize>,
    pub is_non_empty_subset_of_current: bool,
    pub scroll_duration_ms: f64,
    pub suggested_line_offset_ms: f64,
    pub scroll_base_duration_ms: f64,
    pub scroll_gap_t: Option<f64>,
    pub next_boundary_ms: Option<f64>,
    #[serde(default)]
    pub deactivating_indices: Vec<usize>,
    #[serde(default)]
    pub activating_indices: Vec<usize>,
    #[serde(default)]
    pub fullscreen_focused_index: Option<usize>,
    #[serde(default)]
    pub active_set_changed: bool,
    #[serde(default)]
    pub should_scroll: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncMeta {
    pub timestamp_ms: Option<f64>,
    pub playback_rate: Option<f64>,
    pub is_playing: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SyncScheduleAction {
    None,
    RequestAnimationFrame,
    Timer { delay_ms: u32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClockState {
    pub anchor_media_sec: f64,
    pub anchor_perf_ms: Option<f64>,
    pub playback_rate: f64,
    pub is_playing: bool,
    pub explicit_playback_state: Option<bool>,
    pub last_time_ms: f64,
    pub last_tick_media_ms: Option<f64>,
    pub last_tick_wall_ms: Option<f64>,
    pub pending_seek_until_ms: f64,
    pub click_seek_until_ms: f64,
}

impl Default for ClockState {
    fn default() -> Self {
        Self {
            anchor_media_sec: 0.0,
            anchor_perf_ms: None,
            playback_rate: 1.0,
            is_playing: false,
            explicit_playback_state: None,
            last_time_ms: 0.0,
            last_tick_media_ms: None,
            last_tick_wall_ms: None,
            pending_seek_until_ms: 0.0,
            click_seek_until_ms: 0.0,
        }
    }
}

impl ClockState {
    pub fn reset_for_new_lyrics(&mut self) {
        self.last_time_ms = 0.0;
        self.last_tick_media_ms = None;
        self.last_tick_wall_ms = None;
        self.pending_seek_until_ms = 0.0;
        self.click_seek_until_ms = 0.0;
    }

    pub fn effective_playback_rate(&self) -> f64 {
        if self.playback_rate.is_finite() && self.playback_rate > 0.0 {
            self.playback_rate
        } else {
            1.0
        }
    }

    pub fn effective_player_time_sec(&self, now_ms: f64) -> f64 {
        if let Some(anchor_perf) = self.anchor_perf_ms {
            if self.is_playing {
                let elapsed_sec =
                    ((now_ms - anchor_perf) / 1000.0).max(0.0) * self.effective_playback_rate();
                return self.anchor_media_sec + elapsed_sec;
            }
            return self.anchor_media_sec;
        }
        self.anchor_media_sec
    }

    pub fn effective_lyric_time_ms(
        &self,
        now_ms: f64,
        offset_latency_ms: f64,
        user_offset_ms: f64,
    ) -> f64 {
        self.effective_player_time_sec(now_ms) * 1000.0 - offset_latency_ms - user_offset_ms
    }

    pub fn set_playback_state(&mut self, is_playing: bool, now_ms: f64) {
        let current_media_sec = self.effective_player_time_sec(now_ms);
        self.anchor_media_sec = current_media_sec;
        self.anchor_perf_ms = Some(now_ms);
        self.explicit_playback_state = Some(is_playing);
        self.is_playing = is_playing;
    }

    pub fn mark_pending_seek(&mut self, now_ms: f64) {
        self.pending_seek_until_ms = now_ms + PENDING_SEEK_WINDOW_MS;
    }

    pub fn on_lyric_click(&mut self, line_start_sec: f64, user_offset_ms: f64, now_ms: f64) -> f64 {
        let offset_sec = user_offset_ms / 1000.0;
        self.click_seek_until_ms = now_ms + CLICK_SEEK_WINDOW_MS;
        self.pending_seek_until_ms = now_ms + PENDING_SEEK_WINDOW_MS;
        line_start_sec + offset_sec - LYRIC_CLICK_LEAD_SEC
    }

    pub fn is_click_seek_active(&self, now_ms: f64) -> bool {
        self.click_seek_until_ms > 0.0 && now_ms < self.click_seek_until_ms
    }

    pub fn ingest_tick(
        &mut self,
        current_time_sec: f64,
        now_ms: f64,
        sync_meta: Option<SyncMeta>,
    ) -> (f64, bool) {
        let prev_rate = self.effective_playback_rate();
        let was_playing = self.is_playing;

        self.anchor_media_sec = current_time_sec;
        self.anchor_perf_ms = Some(sync_meta.and_then(|m| m.timestamp_ms).unwrap_or(now_ms));

        if let Some(rate) = sync_meta.and_then(|m| m.playback_rate)
            && rate.is_finite()
            && rate > 0.0
        {
            self.playback_rate = rate;
        }
        if let Some(playing) = sync_meta.and_then(|m| m.is_playing) {
            self.is_playing = playing;
            self.explicit_playback_state = Some(playing);
        } else if self.explicit_playback_state.is_none() {
            self.is_playing = true;
            self.explicit_playback_state = Some(true);
        }

        let raw_ms = current_time_sec * 1000.0;
        let pending_seek = self.pending_seek_until_ms > 0.0 && now_ms < self.pending_seek_until_ms;
        if pending_seek {
            self.pending_seek_until_ms = 0.0;
        }
        let expected_ms = match (self.last_tick_wall_ms, self.last_tick_media_ms) {
            (Some(last_wall), Some(last_media)) if was_playing => {
                last_media + (now_ms - last_wall).max(0.0) * prev_rate
            }
            _ => self.last_time_ms,
        };
        let is_force_scroll = pending_seek || (raw_ms - expected_ms).abs() > SEEK_JUMP_THRESHOLD_MS;

        self.last_tick_media_ms = Some(raw_ms);
        self.last_tick_wall_ms = Some(now_ms);
        self.last_time_ms = raw_ms;

        (raw_ms, is_force_scroll)
    }

    pub fn consume_pending_seek(&mut self, now_ms: f64) -> bool {
        let pending = self.pending_seek_until_ms > 0.0 && now_ms < self.pending_seek_until_ms;
        if pending {
            self.pending_seek_until_ms = 0.0;
        }
        pending
    }
}

pub fn compute_next_sync_action(
    is_playing: bool,
    is_hidden: bool,
    has_lines: bool,
    current_time_ms: f64,
    next_boundary_ms: Option<f64>,
    playback_rate: f64,
) -> SyncScheduleAction {
    if !has_lines || is_hidden || !is_playing {
        return SyncScheduleAction::None;
    }
    let rate = if playback_rate.is_finite() && playback_rate > 0.0 {
        playback_rate
    } else {
        1.0
    };
    let raw_delta_ms = match next_boundary_ms {
        Some(nb) if nb.is_finite() => (nb - current_time_ms) / rate,
        _ => SYNC_MAX_DELAY_MS,
    };
    let delay_ms = SYNC_MAX_DELAY_MS.min(raw_delta_ms.max(0.0));
    if delay_ms <= SYNC_RAF_THRESHOLD_MS {
        SyncScheduleAction::RequestAnimationFrame
    } else {
        SyncScheduleAction::Timer {
            delay_ms: (delay_ms.floor().max(SYNC_MIN_TIMER_MS)) as u32,
        }
    }
}

pub fn get_line_index_at_time(lines: &[TimedLine], time_ms: f64, start_hint_index: isize) -> isize {
    let len = lines.len() as isize;
    if len == 0 {
        return -1;
    }

    if start_hint_index >= 0 && start_hint_index < len {
        let hi = start_hint_index as usize;
        let hint_line = &lines[hi];
        if time_ms >= hint_line.start_time_ms && time_ms < hint_line.end_time_ms {
            return start_hint_index;
        }
        if start_hint_index + 1 < len {
            let next_line = &lines[hi + 1];
            if time_ms >= next_line.start_time_ms && time_ms < next_line.end_time_ms {
                return start_hint_index + 1;
            }
        }
        if start_hint_index > 0 {
            let prev_line = &lines[hi - 1];
            if time_ms >= prev_line.start_time_ms && time_ms < prev_line.end_time_ms {
                return start_hint_index - 1;
            }
        }
    }

    let mut low: isize = 0;
    let mut high: isize = len - 1;
    let mut result: isize = -1;

    while low <= high {
        let mid = ((low + high) as usize) >> 1;
        let line = &lines[mid];
        if time_ms >= line.start_time_ms && time_ms < line.end_time_ms {
            return mid as isize;
        } else if time_ms < line.start_time_ms {
            high = mid as isize - 1;
        } else {
            low = mid as isize + 1;
            result = mid as isize;
        }
    }

    result
}

pub fn has_active_main_vocals(
    line: &TimedLine,
    current_time_ms: f64,
    _is_word_by_word: bool,
) -> bool {
    if line.is_gap {
        return false;
    }
    for syl in &line.syllables {
        if !syl.is_background
            && current_time_ms >= syl.start_time_ms
            && current_time_ms < syl.end_time_ms
        {
            return true;
        }
    }
    false
}

pub fn compute_next_boundary_ms(
    lines: &[TimedLine],
    state: &SyncState,
    current_time_ms: f64,
    is_word_by_word: bool,
) -> Option<f64> {
    compute_next_boundary_ms_with_fade_durations(
        lines,
        state,
        current_time_ms,
        is_word_by_word,
        None,
    )
}

pub fn compute_next_boundary_ms_with_fade_durations(
    lines: &[TimedLine],
    state: &SyncState,
    current_time_ms: f64,
    is_word_by_word: bool,
    mask_fade_durations: Option<&HashMap<usize, f64>>,
) -> Option<f64> {
    if lines.is_empty() {
        return None;
    }

    let lines_len = lines.len();
    let scroll_look_ahead_ms = -state.suggested_line_offset_ms;
    let activation_start_delay_ms = if is_word_by_word {
        ACTIVATION_START_DELAY_WBW_MS
    } else {
        ACTIVATION_START_DELAY_LBL_MS
    };
    let overlap_look_ahead_ms =
        OVERLAP_LOOK_AHEAD_MIN_MS.max(scroll_look_ahead_ms - activation_start_delay_ms);
    let last_line_end_look_ahead_ms = LAST_LINE_END_LOOK_AHEAD_MS;

    let mut min_next_ms = f64::INFINITY;
    let mut consider = |t: f64| {
        if t > current_time_ms && t < min_next_ms {
            min_next_ms = t;
        }
    };

    let start_scan = state.last_active_index.saturating_sub(2);
    let mut future_lines_checked: usize = 0;

    for i in start_scan..lines_len {
        let line = &lines[i];
        let s_ms = line.start_time_ms;
        let e_ms = line.end_time_ms;
        if !s_ms.is_finite() {
            continue;
        }

        consider(s_ms - scroll_look_ahead_ms);
        consider(s_ms - overlap_look_ahead_ms);
        consider(s_ms);

        if e_ms.is_finite() {
            consider(e_ms - scroll_look_ahead_ms);
            consider(e_ms - overlap_look_ahead_ms);
            consider(e_ms - last_line_end_look_ahead_ms);
            consider(e_ms);
            consider(e_ms + INACTIVE_AFTER_BASE_MS);
        }

        if s_ms - scroll_look_ahead_ms > current_time_ms {
            future_lines_checked += 1;
            if future_lines_checked == 1 {
                let w_off = if is_word_by_word { WORD_OFFSET_MS } else { 0.0 };
                for syl in &line.syllables {
                    consider(syl.start_time_ms + w_off);
                    consider(syl.end_time_ms + w_off + 1.0);
                }
                for dot in &line.gap_dots {
                    consider(dot.start_time_ms + w_off);
                    consider(dot.end_time_ms + w_off + 1.0);
                }
            }
            if future_lines_checked >= 3 {
                break;
            }
        }
    }

    let word_offset_ms = if is_word_by_word { WORD_OFFSET_MS } else { 0.0 };
    for &idx in &state.active_line_indices {
        if let Some(parent_line) = lines.get(idx) {
            let line_start = parent_line.start_time_ms;
            let fade_dur = mask_fade_durations
                .and_then(|m| m.get(&idx).copied())
                .filter(|&d| d.is_finite() && d > 0.0)
                .unwrap_or(parent_line.end_time_ms - line_start);
            if line_start.is_finite() {
                consider(line_start + word_offset_ms);
                if fade_dur.is_finite() && fade_dur > 0.0 {
                    consider(line_start + fade_dur + word_offset_ms);
                }
            }
            for syl in &parent_line.syllables {
                consider(syl.start_time_ms + word_offset_ms);
                consider(syl.end_time_ms + word_offset_ms + 1.0);
            }
            for dot in &parent_line.gap_dots {
                consider(dot.start_time_ms + word_offset_ms);
                consider(dot.end_time_ms + word_offset_ms + 1.0);
            }
        }
    }

    if min_next_ms.is_finite() {
        Some(min_next_ms)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreLeadTransition {
    pub target_idx: usize,
    pub active_group_end: usize,
    pub transition_time_ms: f64,
}

pub fn eval_raw_active_at(
    lines: &[TimedLine],
    probe_time_ms: f64,
    scroll_look_ahead_ms: f64,
    overlap_look_ahead_ms: f64,
    last_line_end_look_ahead_ms: f64,
    current_active_indices: &[usize],
    is_word_by_word: bool,
) -> Vec<usize> {
    let lines_len = lines.len();
    if lines_len == 0 {
        return Vec::new();
    }
    let predictive_time = probe_time_ms + scroll_look_ahead_ms;
    let overlap_time = probe_time_ms + overlap_look_ahead_ms;
    let last_line_predictive_time = probe_time_ms + last_line_end_look_ahead_ms;

    let hint = current_active_indices
        .first()
        .copied()
        .map(|v| v as isize)
        .unwrap_or(0);
    let search_idx = get_line_index_at_time(lines, predictive_time, hint);
    let base_idx = if search_idx != -1 {
        search_idx as usize
    } else {
        current_active_indices.first().copied().unwrap_or(0)
    };
    let mut scan_start = base_idx.saturating_sub(2);
    while scan_start > 0 && lines[scan_start - 1].end_time_ms > overlap_time {
        scan_start -= 1;
    }

    let mut raw_active: Vec<usize> = Vec::new();
    let mut max_active_end_ms = f64::NEG_INFINITY;
    for i in scan_start..lines_len {
        let line = &lines[i];
        if line.start_time_ms > predictive_time {
            break;
        }
        let is_overlapping_next = !raw_active.is_empty() && line.start_time_ms < max_active_end_ms;
        let already_active = current_active_indices.contains(&i);
        let start_check_time = if is_overlapping_next && !already_active {
            overlap_time
        } else {
            predictive_time
        };
        let next_line = lines.get(i + 1);
        let overlaps_next_line = next_line
            .is_some_and(|nl| !nl.is_gap && !line.is_gap && nl.start_time_ms < line.end_time_ms);
        let is_last_lyric_line = next_line.is_none_or(|nl| !nl.is_lyrics_line);
        let end_check_time = if overlaps_next_line {
            overlap_time
        } else if is_last_lyric_line {
            last_line_predictive_time
        } else {
            predictive_time
        };
        if start_check_time >= line.start_time_ms && end_check_time < line.end_time_ms {
            raw_active.push(i);
            if line.end_time_ms > max_active_end_ms {
                max_active_end_ms = line.end_time_ms;
            }
        }
    }

    if raw_active.len() >= 2 {
        let any_has_bg = raw_active
            .iter()
            .any(|&idx| lines[idx].has_background_vocals);
        if any_has_bg {
            let last_idx = raw_active[raw_active.len() - 1];
            let prev_idx = raw_active[raw_active.len() - 2];
            let is_consecutive = last_idx == prev_idx + 1;
            let prev_line = &lines[prev_idx];
            let last_line = &lines[last_idx];
            let prev_has_no_active_main =
                !has_active_main_vocals(prev_line, probe_time_ms, is_word_by_word);
            let prev_has_bg = prev_line.has_background_vocals;
            let last_has_bg = last_line.has_background_vocals;

            raw_active.clear();
            if is_consecutive && (prev_has_no_active_main || !prev_has_bg || !last_has_bg) {
                raw_active.push(prev_idx);
            }
            raw_active.push(last_idx);
        }
    }

    raw_active
}

fn resolve_primary_from_raw(raw: &[usize], current_active: &[usize]) -> Option<usize> {
    if raw.is_empty() {
        return None;
    }
    if raw.len() <= current_active.len() && raw.iter().all(|idx| current_active.contains(idx)) {
        let max_raw = raw[raw.len() - 1];
        let stays_subset = !current_active
            .iter()
            .any(|&cur_idx| !raw.contains(&cur_idx) && max_raw >= cur_idx + 2);
        if stays_subset {
            return None;
        }
    }
    let is_contiguous = raw.windows(2).all(|w| w[1] == w[0] + 1);
    let has_intersection = raw.iter().any(|idx| current_active.contains(idx));
    let r_first = raw[0];
    let r_last = raw[raw.len() - 1];
    let s_last = current_active
        .last()
        .copied()
        .map(|v| v as isize)
        .unwrap_or(-1);
    let primary = if has_intersection && (r_last as isize) > s_last && !is_contiguous {
        r_last
    } else if raw.len() > 3 {
        r_first.max(r_last.saturating_sub(2))
    } else {
        r_first
    };
    Some(primary)
}

pub fn find_next_pre_lead_transition(
    lines: &[TimedLine],
    current_time_ms: f64,
    max_probe_ms: f64,
    scroll_look_ahead_ms: f64,
    overlap_look_ahead_ms: f64,
    last_line_end_look_ahead_ms: f64,
    current_active_indices: &[usize],
    cur_primary_idx: usize,
    is_word_by_word: bool,
) -> Option<PreLeadTransition> {
    if lines.is_empty() || max_probe_ms <= 0.0 {
        return None;
    }
    let hi_ms = current_time_ms + max_probe_ms;
    let scan_end = lines.len().min(cur_primary_idx + 8);
    let mut boundaries: Vec<f64> = Vec::new();
    for line in &lines[cur_primary_idx.saturating_sub(1)..scan_end] {
        for t in [
            line.start_time_ms - scroll_look_ahead_ms,
            line.start_time_ms - overlap_look_ahead_ms,
            line.end_time_ms - scroll_look_ahead_ms,
            line.end_time_ms - overlap_look_ahead_ms,
            line.end_time_ms - last_line_end_look_ahead_ms,
        ] {
            if t.is_finite() && t > current_time_ms && t <= hi_ms {
                boundaries.push(t);
            }
        }
    }
    if boundaries.is_empty() {
        return None;
    }
    boundaries.sort_by(|a, b| a.total_cmp(b));
    let mut dedup: Vec<f64> = Vec::with_capacity(boundaries.len());
    for t in boundaries {
        if dedup.last().is_none_or(|&prev| (t - prev).abs() > 0.5) {
            dedup.push(t);
        }
    }

    for &t in &dedup {
        let raw = eval_raw_active_at(
            lines,
            t + 0.5,
            scroll_look_ahead_ms,
            overlap_look_ahead_ms,
            last_line_end_look_ahead_ms,
            current_active_indices,
            is_word_by_word,
        );
        if let Some(target_idx) = resolve_primary_from_raw(&raw, current_active_indices)
            && target_idx > cur_primary_idx
        {
            let confirm_raw = eval_raw_active_at(
                lines,
                t + 16.0,
                scroll_look_ahead_ms,
                overlap_look_ahead_ms,
                last_line_end_look_ahead_ms,
                current_active_indices,
                is_word_by_word,
            );
            if let Some(confirm_primary) =
                resolve_primary_from_raw(&confirm_raw, current_active_indices)
                && confirm_primary <= cur_primary_idx
            {
                continue;
            }
            let active_group_end = raw.last().copied().unwrap_or(target_idx).max(target_idx);
            return Some(PreLeadTransition {
                target_idx,
                active_group_end,
                transition_time_ms: t,
            });
        }
    }
    None
}

pub fn update_lyrics_highlight(
    lines: &[TimedLine],
    state: &mut SyncState,
    raw_current_time_ms: f64,
    is_force_scroll: bool,
    is_word_by_word: bool,
) -> HighlightTickResult {
    update_lyrics_highlight_with_fade_durations(
        lines,
        state,
        raw_current_time_ms,
        is_force_scroll,
        is_word_by_word,
        false,
        None,
    )
}

pub fn update_lyrics_highlight_with_fade_durations(
    lines: &[TimedLine],
    state: &mut SyncState,
    raw_current_time_ms: f64,
    is_force_scroll: bool,
    is_word_by_word: bool,
    is_user_controlling_scroll: bool,
    mask_fade_durations: Option<&HashMap<usize, f64>>,
) -> HighlightTickResult {
    let adjusted_input = raw_current_time_ms - state.offset_latency_ms - state.user_offset_ms;
    if lines.is_empty() {
        return HighlightTickResult {
            effective_time_ms: adjusted_input,
            predictive_time_ms: adjusted_input,
            is_seek: is_force_scroll,
            is_backward_seek: false,
            active_indices: Vec::new(),
            primary_active_index: None,
            is_non_empty_subset_of_current: false,
            scroll_duration_ms: SCROLL_DURATION_MIN_MS,
            suggested_line_offset_ms: state.suggested_line_offset_ms,
            scroll_base_duration_ms: state.scroll_base_duration_ms,
            scroll_gap_t: state.scroll_gap_t,
            next_boundary_ms: None,
            deactivating_indices: Vec::new(),
            activating_indices: Vec::new(),
            fullscreen_focused_index: None,
            active_set_changed: false,
            should_scroll: false,
        };
    }

    let lines_len = lines.len();
    let is_backward_seek = state
        .last_highlight_time
        .is_some_and(|last| (last - adjusted_input) > BACKWARD_SEEK_THRESHOLD_MS);
    let mut current_time = adjusted_input;
    if !is_force_scroll
        && !is_backward_seek
        && let Some(last) = state.last_highlight_time
        && current_time < last
    {
        current_time = last;
    }
    state.last_highlight_time = Some(current_time);

    let is_seek = is_force_scroll || is_backward_seek;
    if is_seek {
        state.suggested_line_offset_ms = DEFAULT_SUGGESTED_LINE_OFFSET_MS;
        state.scroll_base_duration_ms = DEFAULT_SCROLL_BASE_DURATION_MS;
    }

    let scroll_look_ahead_ms = -state.suggested_line_offset_ms;
    let mut predictive_time = current_time + scroll_look_ahead_ms;
    if !is_seek
        && let Some(last_pred) = state.last_predictive_time
        && predictive_time < last_pred
    {
        predictive_time = last_pred;
    }
    state.last_predictive_time = Some(predictive_time);

    let activation_start_delay_ms = if is_word_by_word {
        ACTIVATION_START_DELAY_WBW_MS
    } else {
        ACTIVATION_START_DELAY_LBL_MS
    };
    let overlap_look_ahead_ms =
        OVERLAP_LOOK_AHEAD_MIN_MS.max(scroll_look_ahead_ms - activation_start_delay_ms);
    let overlap_time = current_time + overlap_look_ahead_ms;
    let last_line_predictive_time = current_time + LAST_LINE_END_LOOK_AHEAD_MS;

    let hint = if is_seek {
        0
    } else {
        state.last_active_index as isize
    };
    let search_idx = get_line_index_at_time(lines, predictive_time, hint);

    let mut raw_active_indices: Vec<usize> = Vec::new();
    let base_idx = if search_idx != -1 {
        search_idx as usize
    } else {
        state.last_active_index
    };
    let mut scan_start = base_idx.saturating_sub(2);
    while scan_start > 0 && lines[scan_start - 1].end_time_ms > overlap_time {
        scan_start -= 1;
    }

    let mut max_active_end_ms = f64::NEG_INFINITY;
    for i in scan_start..lines_len {
        let line = &lines[i];
        if line.start_time_ms > predictive_time {
            break;
        }
        let is_overlapping_next =
            !raw_active_indices.is_empty() && line.start_time_ms < max_active_end_ms;
        let already_active = state.active_line_indices.contains(&i);
        let start_check_time = if is_overlapping_next && !already_active {
            overlap_time
        } else {
            predictive_time
        };
        let next_line = lines.get(i + 1);
        let overlaps_next_line = next_line
            .is_some_and(|nl| !nl.is_gap && !line.is_gap && nl.start_time_ms < line.end_time_ms);
        let is_last_lyric_line = next_line.is_none_or(|nl| !nl.is_lyrics_line);
        let end_check_time = if overlaps_next_line {
            overlap_time
        } else if is_last_lyric_line {
            last_line_predictive_time
        } else {
            predictive_time
        };
        if start_check_time >= line.start_time_ms && end_check_time < line.end_time_ms {
            raw_active_indices.push(i);
            if line.end_time_ms > max_active_end_ms {
                max_active_end_ms = line.end_time_ms;
            }
        }
    }

    if !is_seek && raw_active_indices.is_empty() && !state.active_line_indices.is_empty() {
        for &prev_idx in &state.active_line_indices {
            if let Some(prev_line) = lines.get(prev_idx) {
                let next_after_prev = lines.get(prev_idx + 1);
                let prev_is_last = next_after_prev.is_none_or(|nl| !nl.is_lyrics_line);
                let prev_end_check = if prev_is_last {
                    last_line_predictive_time
                } else {
                    predictive_time
                };
                if prev_end_check < prev_line.end_time_ms
                    && current_time + SCROLL_LEAD_MAX >= prev_line.start_time_ms
                {
                    raw_active_indices.push(prev_idx);
                }
            }
        }
    }

    if !is_seek && !raw_active_indices.is_empty() && !state.active_line_indices.is_empty() {
        let min_current_active = state.active_line_indices[0];
        raw_active_indices.retain(|&idx| !(idx > 0 && idx < min_current_active));
        if raw_active_indices.is_empty() {
            raw_active_indices.extend_from_slice(&state.active_line_indices);
        }
    }

    if raw_active_indices.len() >= 2 {
        let any_has_bg = raw_active_indices
            .iter()
            .any(|&idx| lines[idx].has_background_vocals);
        if any_has_bg {
            let last_idx = raw_active_indices[raw_active_indices.len() - 1];
            let prev_idx = raw_active_indices[raw_active_indices.len() - 2];
            let is_consecutive = last_idx == prev_idx + 1;
            let prev_line = &lines[prev_idx];
            let last_line = &lines[last_idx];
            let prev_has_no_active_main =
                !has_active_main_vocals(prev_line, current_time, is_word_by_word);
            let prev_has_bg = prev_line.has_background_vocals;
            let last_has_bg = last_line.has_background_vocals;

            raw_active_indices.clear();
            if is_consecutive && (prev_has_no_active_main || !prev_has_bg || !last_has_bg) {
                raw_active_indices.push(prev_idx);
            }
            raw_active_indices.push(last_idx);
        }
    }

    if raw_active_indices.is_empty() {
        let first_line_start = lines[0].start_time_ms;
        if predictive_time >= first_line_start && !is_seek && !state.active_line_indices.is_empty()
        {
            let last_prev_idx = state.active_line_indices[state.active_line_indices.len() - 1];
            let last_prev_line = lines.get(last_prev_idx);
            let next_after_prev = lines.get(last_prev_idx + 1);
            let has_next_lyric_line = next_after_prev.is_some_and(|nl| nl.is_lyrics_line);
            let exited_gap_line =
                last_prev_line.is_some_and(|l| l.is_gap && predictive_time >= l.end_time_ms);
            let exited_last_lyric_line = last_prev_line.is_some_and(|l| {
                !has_next_lyric_line && last_line_predictive_time >= l.end_time_ms
            });
            let mut max_prev_end_ms = last_prev_line
                .map(|l| l.end_time_ms)
                .unwrap_or(f64::NEG_INFINITY);
            for &idx in &state.active_line_indices {
                if let Some(l) = lines.get(idx)
                    && l.end_time_ms > max_prev_end_ms
                {
                    max_prev_end_ms = l.end_time_ms;
                }
            }
            let inactive_after = (predictive_time - max_prev_end_ms)
                >= INACTIVE_AFTER_BASE_MS + (-state.suggested_line_offset_ms);

            if !exited_gap_line && !exited_last_lyric_line && !inactive_after {
                for &idx in &state.active_line_indices {
                    if let Some(l) = lines.get(idx)
                        && !l.is_gap
                    {
                        raw_active_indices.push(idx);
                    }
                }
            }
        }
    }

    if !raw_active_indices.is_empty() {
        let last_active_idx = raw_active_indices[raw_active_indices.len() - 1];
        let last_active_line = &lines[last_active_idx];
        let is_real_line = |l: &TimedLine| !l.is_gap && l.is_lyrics_line;

        let mut raw_end = last_active_line.end_time_ms;
        for &idx in &raw_active_indices {
            if lines[idx].end_time_ms > raw_end {
                raw_end = lines[idx].end_time_ms;
            }
        }

        let mut next_real_line: Option<&TimedLine> = None;
        for k in (last_active_idx + 1)..lines_len {
            if is_real_line(&lines[k]) {
                next_real_line = Some(&lines[k]);
                break;
            }
        }
        let time_gap = next_real_line
            .map(|nl| nl.start_time_ms - raw_end)
            .unwrap_or(-1.0);
        let gap_range = SPRING_GAP_MAX_MS - SPRING_GAP_MIN_MS;
        state.scroll_gap_t = Some(if next_real_line.is_some() {
            ((time_gap - SPRING_GAP_MIN_MS) / gap_range).clamp(0.0, 1.0)
        } else {
            1.0
        });

        if is_word_by_word && is_real_line(last_active_line) {
            let next_line = lines.get(last_active_idx + 1);
            let lead_gap = next_line
                .filter(|nl| is_real_line(nl))
                .map(|nl| nl.start_time_ms - raw_end)
                .unwrap_or(-1.0);
            let clamped_gap = lead_gap.clamp(SCROLL_LEAD_GAP_MIN, SCROLL_LEAD_GAP_MAX);
            let t =
                (clamped_gap - SCROLL_LEAD_GAP_MIN) / (SCROLL_LEAD_GAP_MAX - SCROLL_LEAD_GAP_MIN);
            let i_round = js_round(SCROLL_LEAD_MIN + t * (SCROLL_LEAD_MAX - SCROLL_LEAD_MIN));
            state.suggested_line_offset_ms = -i_round;
            state.scroll_base_duration_ms = i_round;
        } else {
            state.suggested_line_offset_ms = DEFAULT_SUGGESTED_LINE_OFFSET_MS;
            state.scroll_base_duration_ms = DEFAULT_SCROLL_BASE_DURATION_MS;
        }
    }

    let base_for_scroll = if state.scroll_base_duration_ms != 0.0 {
        state.scroll_base_duration_ms
    } else {
        500.0
    };
    let scroll_duration_ms = js_round(base_for_scroll * SCROLL_DURATION_SCALE)
        .clamp(SCROLL_DURATION_MIN_MS, SCROLL_DURATION_MAX_MS);

    let mut is_non_empty_subset_of_current = false;
    if !is_seek
        && !raw_active_indices.is_empty()
        && raw_active_indices.len() <= state.active_line_indices.len()
    {
        is_non_empty_subset_of_current = raw_active_indices
            .iter()
            .all(|idx| state.active_line_indices.contains(idx));
        if is_non_empty_subset_of_current {
            let max_raw_idx = raw_active_indices[raw_active_indices.len() - 1];
            for &cur_idx in &state.active_line_indices {
                if !raw_active_indices.contains(&cur_idx) && max_raw_idx >= cur_idx + 2 {
                    is_non_empty_subset_of_current = false;
                    break;
                }
            }
        }
    }

    let old_active_snapshot = state.active_line_indices.clone();
    if !is_non_empty_subset_of_current {
        state.prev_active_line_indices = state.active_line_indices.clone();
        state.active_line_indices = raw_active_indices;
    }

    let primary_active_index = if !state.active_line_indices.is_empty() {
        let cur = &state.active_line_indices;
        let prev = &state.prev_active_line_indices;
        let is_contiguous = cur.windows(2).all(|w| w[1] == w[0] + 1);
        let has_intersection = cur.iter().any(|idx| prev.contains(idx));
        let r_first = cur[0];
        let r_last = cur[cur.len() - 1];
        let s_last = prev.last().copied().map(|v| v as isize).unwrap_or(-1);

        let primary = if has_intersection && (r_last as isize) > s_last && !is_contiguous {
            r_last
        } else if cur.len() > 3 {
            r_first.max(r_last.saturating_sub(2))
        } else {
            r_first
        };
        state.last_active_index = primary;
        state.last_active_group_end_index = r_last;
        Some(primary)
    } else if predictive_time < lines[0].start_time_ms {
        state.last_active_index = 0;
        state.last_active_group_end_index = 0;
        Some(0)
    } else if is_seek && search_idx >= 0 && (search_idx as usize) < lines_len {
        let si = search_idx as usize;
        state.last_active_index = si;
        state.last_active_group_end_index = si;
        Some(si)
    } else {
        Some(
            state
                .current_primary_active_index
                .unwrap_or(state.last_active_index)
                .min(lines_len - 1),
        )
    };

    let mut deactivating_indices = Vec::new();
    let mut activating_indices = Vec::new();
    let active_set_changed = old_active_snapshot.len() != state.active_line_indices.len()
        || state
            .active_line_indices
            .iter()
            .any(|idx| !old_active_snapshot.contains(idx));

    if active_set_changed {
        for &old_idx in &old_active_snapshot {
            if !state.active_line_indices.contains(&old_idx) {
                deactivating_indices.push(old_idx);
            }
        }
        for &new_idx in &state.active_line_indices {
            if !old_active_snapshot.contains(&new_idx) {
                activating_indices.push(new_idx);
            }
        }
    }

    let should_scroll = primary_active_index.is_some()
        && (primary_active_index != state.current_primary_active_index || is_force_scroll)
        && (!is_user_controlling_scroll || is_force_scroll);

    if should_scroll {
        state.last_primary_active_index = state.current_primary_active_index;
        state.current_primary_active_index = primary_active_index;
    }

    let fullscreen_focused_index = state.active_line_indices.last().copied();
    state.current_fullscreen_focused_index = fullscreen_focused_index;

    let next_boundary_ms = compute_next_boundary_ms_with_fade_durations(
        lines,
        state,
        current_time,
        is_word_by_word,
        mask_fade_durations,
    );

    HighlightTickResult {
        effective_time_ms: current_time,
        predictive_time_ms: predictive_time,
        is_seek,
        is_backward_seek,
        active_indices: state.active_line_indices.clone(),
        primary_active_index,
        is_non_empty_subset_of_current,
        scroll_duration_ms,
        suggested_line_offset_ms: state.suggested_line_offset_ms,
        scroll_base_duration_ms: state.scroll_base_duration_ms,
        scroll_gap_t: state.scroll_gap_t,
        next_boundary_ms,
        deactivating_indices,
        activating_indices,
        fullscreen_focused_index,
        active_set_changed,
        should_scroll,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lyric_line(idx: usize, start_ms: f64, end_ms: f64) -> TimedLine {
        TimedLine {
            index: idx,
            is_lyrics_line: true,
            start_time_ms: start_ms,
            end_time_ms: end_ms,
            ..Default::default()
        }
    }

    #[test]
    fn get_line_index_at_time_handles_empty_hints_and_gaps() {
        assert_eq!(get_line_index_at_time(&[], 500.0, 0), -1);

        let lines = vec![
            lyric_line(0, 1000.0, 2000.0),
            lyric_line(1, 2500.0, 4000.0),
            lyric_line(2, 5000.0, 6000.0),
        ];

        // Before first line
        assert_eq!(get_line_index_at_time(&lines, 500.0, -1), -1);
        // Hint hit, next, prev
        assert_eq!(get_line_index_at_time(&lines, 1500.0, 0), 0);
        assert_eq!(get_line_index_at_time(&lines, 3000.0, 0), 1);
        assert_eq!(get_line_index_at_time(&lines, 1500.0, 1), 0);
        // Binary search in gap between lines returns preceding line
        assert_eq!(get_line_index_at_time(&lines, 2200.0, 2), 0);
        // After last line
        assert_eq!(get_line_index_at_time(&lines, 7000.0, 0), 2);
    }

    #[test]
    fn update_lyrics_highlight_empty_lines_returns_idle_result() {
        let mut state = SyncState::default();
        let res = update_lyrics_highlight_with_fade_durations(
            &[],
            &mut state,
            1200.0,
            true,
            false,
            false,
            None,
        );
        assert_eq!(res.effective_time_ms, 1200.0);
        assert!(res.is_seek);
        assert!(!res.is_backward_seek);
        assert!(res.active_indices.is_empty());
        assert_eq!(res.primary_active_index, None);
        assert!(!res.should_scroll);
    }

    #[test]
    fn update_lyrics_highlight_progresses_and_handles_backward_seek_and_user_scroll() {
        let lines = vec![
            lyric_line(0, 1000.0, 3000.0),
            lyric_line(1, 3000.0, 5000.0),
            lyric_line(2, 5000.0, 7000.0),
        ];
        let mut state = SyncState::default();

        // First tick activates line 0
        let r1 = update_lyrics_highlight_with_fade_durations(
            &lines, &mut state, 1100.0, false, false, false, None,
        );
        assert_eq!(r1.active_indices, vec![0]);
        assert_eq!(r1.primary_active_index, Some(0));
        assert!(r1.active_set_changed);
        assert!(r1.should_scroll);

        // User controlling scroll suppresses should_scroll on non-forced advance
        let r2 = update_lyrics_highlight_with_fade_durations(
            &lines, &mut state, 5200.0, false, false, true, None,
        );
        assert_eq!(r2.active_indices, vec![2]);
        assert!(!r2.should_scroll);

        // Backward seek (> BACKWARD_SEEK_THRESHOLD_MS) resets back to line 0
        let r3 = update_lyrics_highlight_with_fade_durations(
            &lines, &mut state, 1200.0, false, false, false, None,
        );
        assert!(r3.is_backward_seek);
        assert!(r3.is_seek);
        assert_eq!(r3.active_indices, vec![0]);
        // current_primary_active_index stayed Some(0) during user-controlled scroll, so should_scroll is false
        assert!(!r3.should_scroll);
    }

    #[test]
    fn update_lyrics_highlight_uses_mask_fade_durations_for_next_boundary() {
        let lines = vec![lyric_line(0, 1000.0, 5000.0)];
        let mut state = SyncState::default();
        let mut fades = HashMap::new();
        fades.insert(0, 1500.0);

        let res = update_lyrics_highlight_with_fade_durations(
            &lines,
            &mut state,
            1100.0,
            false,
            false,
            false,
            Some(&fades),
        );
        // Line start (1000) + fade_dur (1500) = 2500
        assert_eq!(res.next_boundary_ms, Some(2500.0));
    }
}
