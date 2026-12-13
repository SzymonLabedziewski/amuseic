use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::constants::{
    BG_HEIGHT_EPSILON_PX, CSS_SPRING_SETTLE_RATIO, CSS_SPRING_SETTLE_RATIO_RELAX, CSS_SPRING_ZETA,
    CSS_SPRING_ZETA_RELAX, FLIP_EPSILON_PX, NATIVE_SCROLL_DISTANCE_RATIO, SCROLL_DURATION_CAP_MS,
    SCROLL_FLAT_CUBIC_BEZIER, SCROLL_FLIP_DURATION_MS, SCROLL_RELAX_DURATION_MULT,
    SCROLL_TAIL_MARGIN_PX, SCROLL_TAIL_MIN_LINES, SCROLL_UNLOCK_BASE_DURATION_MS,
    SPRING_ZETA_TIGHT_GAP, SPRING_ZETA_WIDE_GAP, TOUCH_SCROLL_THRESHOLD_PX, USER_SCROLL_IDLE_MS,
};
use super::easing::{SpringEasing, cubic_bezier_y, eval_linear_easing, get_spring_easing};

#[inline]
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

pub fn compute_am_stagger_delay(step: usize, is_relax_mode: bool) -> f64 {
    if step == 0 {
        return 0.0;
    }
    let base_ms = if is_relax_mode { 32.0 } else { 25.0 };
    let k = step.min(4) as f64;
    js_round((base_ms * 0.25) * (5.0 * k - (k * (k + 1.0)) * 0.5))
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreLeadContext {
    pub real_vis_start: usize,
    pub target_idx: usize,
    pub active_group_end: usize,
    pub steps: usize,
    pub pre_lead_ms: f64,
    pub late_ms: f64,
    pub transition_time_ms: f64,
}

pub fn get_real_viewport_start_index(
    lines: &[LineGeometry],
    scroll_top: f64,
    start_hint: usize,
    max_idx: usize,
    shifts: &[LayoutShift],
) -> usize {
    let len = lines.len();
    if len == 0 {
        return 0;
    }
    let cap = max_idx.min(len - 1);
    let mut idx = start_hint.min(cap);
    let shift_at = |i: usize| -> f64 {
        let mut sum = 0.0;
        for s in shifts {
            if s.idx < i {
                sum += s.shift;
            }
        }
        sum
    };
    while idx < cap {
        let bottom = lines[idx].offset_top + shift_at(idx) + lines[idx].offset_height;
        if bottom > scroll_top + 1.0 {
            break;
        }
        idx += 1;
    }
    idx
}

pub fn resolve_pre_lead_window(
    lines: &[LineGeometry],
    real_vis_start: usize,
    target_idx: usize,
    max_steps: usize,
) -> (usize, usize) {
    if target_idx == 0 || target_idx <= real_vis_start || lines.is_empty() {
        return (real_vis_start, 0);
    }
    let mut steps = 0usize;
    let mut first_stagger_idx = target_idx;
    let mut i = target_idx;
    while i > real_vis_start && steps < max_steps {
        i -= 1;
        first_stagger_idx = i;
        if !lines[i].is_gap {
            steps += 1;
        }
    }
    (first_stagger_idx, steps)
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineGeometry {
    pub offset_top: f64,
    pub offset_height: f64,
    pub is_gap: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrollContainerGeometry {
    pub scroll_height: f64,
    pub client_height: f64,
    pub scroll_top: f64,
    pub scroll_padding_top: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LayoutShift {
    pub idx: usize,
    pub shift: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpringConfig {
    pub enabled: bool,
    pub zeta: f64,
    pub settle_ratio: f64,
    pub zeta_relax: f64,
    pub dynamic_zeta: bool,
    pub zeta_tight: f64,
    pub zeta_wide: f64,
    pub settle_ratio_relax: f64,
    pub sweep_enabled: bool,
    pub sweep_zeta: f64,
    pub sweep_response: f64,
}

impl Default for SpringConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            zeta: CSS_SPRING_ZETA,
            settle_ratio: CSS_SPRING_SETTLE_RATIO,
            zeta_relax: CSS_SPRING_ZETA_RELAX,
            dynamic_zeta: true,
            zeta_tight: SPRING_ZETA_TIGHT_GAP,
            zeta_wide: SPRING_ZETA_WIDE_GAP,
            settle_ratio_relax: CSS_SPRING_SETTLE_RATIO_RELAX,
            sweep_enabled: false,
            sweep_zeta: 1.0,
            sweep_response: 0.18,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrollSnapshot {
    pub padding_top: f64,
    pub scroll_height: f64,
    pub client_height: f64,
    pub scroll_top: f64,
    pub active_offset_top: f64,
    pub target_top: f64,
    pub delta: f64,
    pub reference_index: usize,
    pub vis_min: usize,
    pub vis_max: usize,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineScrollAnim {
    pub line_index: usize,
    pub start_translate_y_px: f64,
    pub delay_ms: f64,
    pub duration_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScrollMode {
    None,
    NativeSmooth,
    FlipSpring,
    FlipClickSeek,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrollAnimationPlan {
    pub mode: ScrollMode,
    pub target_top: f64,
    pub delta: f64,
    pub effective_zeta: f64,
    pub scroll_duration_ms: f64,
    pub spring_easing: Option<SpringEasing>,
    pub scrolling_down: bool,
    pub line_anims: Vec<LineScrollAnim>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FlipEasing {
    FlatCubicBezier,
    Spring(SpringEasing),
}

impl FlipEasing {
    pub fn eval(&self, t: f64) -> f64 {
        let clamped = t.clamp(0.0, 1.0);
        match self {
            Self::FlatCubicBezier => {
                let (x1, y1, x2, y2) = SCROLL_FLAT_CUBIC_BEZIER;
                cubic_bezier_y(clamped, x1, y1, x2, y2)
            }
            Self::Spring(sp) => eval_linear_easing(&sp.points, clamped),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdditiveFlipAnim {
    pub line_index: usize,
    pub start_px: f64,
    pub start_wall_ms: f64,
    pub delay_ms: f64,
    pub duration_ms: f64,
    pub easing: FlipEasing,
}

impl AdditiveFlipAnim {
    pub fn eval_at(&self, now_ms: f64) -> f64 {
        let elapsed = now_ms - self.start_wall_ms;
        if elapsed <= self.delay_ms {
            return self.start_px;
        }
        let local = elapsed - self.delay_ms;
        if local >= self.duration_ms || self.duration_ms <= 0.0 {
            return 0.0;
        }
        let t = (local / self.duration_ms).clamp(0.0, 1.0);
        self.start_px * (1.0 - self.easing.eval(t))
    }

    pub fn is_finished(&self, now_ms: f64) -> bool {
        now_ms - self.start_wall_ms >= self.delay_ms + self.duration_ms
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BgVocalToggleEvent {
    pub line_index: usize,
    pub expanding: bool,
    pub bg_height_px: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BgSiblingFlip {
    pub line_index: usize,
    pub start_px: f64,
    pub duration_ms: f64,
    pub delay_ms: f64,
    pub easing: FlipEasing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BgVocalReflowResult {
    pub applied_scroll_delta: f64,
    pub new_scroll_top: Option<f64>,
    pub sibling_flips: Vec<BgSiblingFlip>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayModeFlipResult {
    pub applied_scroll_delta: f64,
    pub new_scroll_top: Option<f64>,
    pub flipped_line_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrollRuntime {
    pub is_animating: bool,
    pub unlock_deadline_ms: Option<f64>,
    pub pending_update: Option<f64>,
    pub current_scroll_offset: f64,
    pub scroll_anim_t0_ms: f64,
    pub last_scroll_duration_ms: f64,
    pub applied_scroll_easing: Option<SpringEasing>,
    pub active_scroll_plan: Option<ScrollAnimationPlan>,
    pub active_line_delays: HashMap<usize, f64>,
    pub additive_flips: Vec<AdditiveFlipAnim>,
    pub is_user_controlling_scroll: bool,
    pub user_scroll_idle_deadline_ms: Option<f64>,
}

impl Default for ScrollRuntime {
    fn default() -> Self {
        Self {
            is_animating: false,
            unlock_deadline_ms: None,
            pending_update: None,
            current_scroll_offset: 0.0,
            scroll_anim_t0_ms: -1e9,
            last_scroll_duration_ms: 400.0,
            applied_scroll_easing: None,
            active_scroll_plan: None,
            active_line_delays: HashMap::new(),
            additive_flips: Vec::new(),
            is_user_controlling_scroll: false,
            user_scroll_idle_deadline_ms: None,
        }
    }
}

impl ScrollRuntime {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn cancel_prev_scroll_anims(&mut self) {
        self.active_scroll_plan = None;
        self.active_line_delays.clear();
    }

    pub fn prune_finished(&mut self, now_ms: f64) {
        self.additive_flips.retain(|a| !a.is_finished(now_ms));
        if let Some(plan) = &self.active_scroll_plan {
            let elapsed = now_ms - self.scroll_anim_t0_ms;
            let all_done = plan
                .line_anims
                .iter()
                .all(|a| elapsed >= a.delay_ms + a.duration_ms);
            if all_done {
                self.active_scroll_plan = None;
                self.active_line_delays.clear();
            }
        }
    }

    pub fn set_user_scrolled(&mut self, is_user_scrolling: bool, now_ms: f64) {
        if is_user_scrolling {
            self.is_user_controlling_scroll = true;
            self.user_scroll_idle_deadline_ms = Some(now_ms + USER_SCROLL_IDLE_MS);
        } else {
            self.is_user_controlling_scroll = false;
            self.user_scroll_idle_deadline_ms = None;
        }
    }

    pub fn poll_user_scroll_idle(&mut self, now_ms: f64) -> bool {
        if let Some(deadline) = self.user_scroll_idle_deadline_ms
            && now_ms >= deadline
        {
            self.is_user_controlling_scroll = false;
            self.user_scroll_idle_deadline_ms = None;
            return true;
        }
        false
    }

    pub fn handle_touch_move(
        &mut self,
        start_x: f64,
        start_y: f64,
        cur_x: f64,
        cur_y: f64,
        now_ms: f64,
    ) -> bool {
        let diff_x = (cur_x - start_x).abs();
        let diff_y = (cur_y - start_y).abs();
        if diff_y > TOUCH_SCROLL_THRESHOLD_PX || diff_x > TOUCH_SCROLL_THRESHOLD_PX {
            self.set_user_scrolled(true, now_ms);
            true
        } else {
            false
        }
    }

    pub fn push_additive_flip(
        &mut self,
        line_index: usize,
        px: f64,
        duration_ms: f64,
        easing: FlipEasing,
        delay_ms: f64,
        now_ms: f64,
    ) {
        if px.abs() < FLIP_EPSILON_PX {
            return;
        }
        self.additive_flips.push(AdditiveFlipAnim {
            line_index,
            start_px: px,
            start_wall_ms: now_ms,
            delay_ms,
            duration_ms,
            easing,
        });
    }

    pub fn remaining_scroll_delay(&self, line_index: usize, now_ms: f64) -> f64 {
        if self.is_user_controlling_scroll {
            return 0.0;
        }
        let Some(&delay) = self.active_line_delays.get(&line_index) else {
            return 0.0;
        };
        let elapsed = now_ms - self.scroll_anim_t0_ms;
        (delay - elapsed).max(0.0)
    }

    pub fn scroll_to_active_line(
        &mut self,
        lines: &[LineGeometry],
        snapshot: &ScrollSnapshot,
        cfg: &SpringConfig,
        raw_duration_ms: f64,
        is_relax_mode: bool,
        is_lightweight: bool,
        force_scroll: bool,
        is_resize: bool,
        click_seek: bool,
        scroll_gap_t: Option<f64>,
        last_active_index: usize,
        last_active_group_end_index: usize,
        gap_shifts: &[LayoutShift],
        now_ms: f64,
    ) -> Option<ScrollAnimationPlan> {
        let target_scroll_top = snapshot.target_top;
        let target_translate_y = -target_scroll_top;

        if !force_scroll
            && gap_shifts.is_empty()
            && (snapshot.scroll_top - target_scroll_top).abs() < 1.0
        {
            return None;
        }

        if self.is_user_controlling_scroll {
            self.is_user_controlling_scroll = false;
        }
        self.user_scroll_idle_deadline_ms = None;

        if is_resize {
            self.current_scroll_offset = target_translate_y;
            return Some(ScrollAnimationPlan {
                mode: ScrollMode::None,
                target_top: target_scroll_top,
                delta: snapshot.delta,
                effective_zeta: cfg.zeta,
                scroll_duration_ms: 0.0,
                spring_easing: None,
                scrolling_down: snapshot.delta >= 0.0,
                line_anims: Vec::new(),
            });
        }

        self.animate_scroll(
            lines,
            snapshot,
            target_translate_y,
            cfg,
            raw_duration_ms,
            is_relax_mode,
            is_lightweight,
            force_scroll,
            click_seek,
            scroll_gap_t,
            last_active_index,
            last_active_group_end_index,
            gap_shifts,
            now_ms,
        )
    }

    pub fn animate_scroll(
        &mut self,
        lines: &[LineGeometry],
        snapshot: &ScrollSnapshot,
        new_translate_y: f64,
        cfg: &SpringConfig,
        raw_duration_ms: f64,
        is_relax_mode: bool,
        is_lightweight: bool,
        force_scroll: bool,
        click_seek: bool,
        scroll_gap_t: Option<f64>,
        last_active_index: usize,
        last_active_group_end_index: usize,
        gap_shifts: &[LayoutShift],
        now_ms: f64,
    ) -> Option<ScrollAnimationPlan> {
        let has_gap_shifts = !gap_shifts.is_empty();
        if self.is_animating && !force_scroll && !has_gap_shifts {
            self.pending_update = Some(new_translate_y);
            return None;
        }

        self.unlock_deadline_ms = None;

        let plan = plan_animate_scroll(
            lines,
            snapshot,
            cfg,
            raw_duration_ms,
            is_relax_mode,
            is_lightweight,
            force_scroll,
            click_seek,
            scroll_gap_t,
            last_active_index,
            last_active_group_end_index,
            gap_shifts,
        );

        self.current_scroll_offset = -plan.target_top;

        match plan.mode {
            ScrollMode::NativeSmooth => {
                self.is_animating = false;
                self.pending_update = None;
                self.cancel_prev_scroll_anims();
            }
            ScrollMode::None => {
                self.is_animating = false;
                self.pending_update = None;
            }
            ScrollMode::FlipClickSeek => {
                self.is_animating = false;
                self.pending_update = None;
                self.last_scroll_duration_ms = plan.scroll_duration_ms;
                self.applied_scroll_easing = None;
                self.scroll_anim_t0_ms = now_ms;
                self.active_line_delays.clear();
                for a in &plan.line_anims {
                    self.active_line_delays.insert(a.line_index, a.delay_ms);
                }
                self.active_scroll_plan = Some(plan.clone());
            }
            ScrollMode::FlipSpring => {
                self.is_animating = true;
                self.unlock_deadline_ms = Some(now_ms + SCROLL_UNLOCK_BASE_DURATION_MS);
                self.last_scroll_duration_ms = plan.scroll_duration_ms;
                self.applied_scroll_easing = plan.spring_easing.clone();
                self.cancel_prev_scroll_anims();
                self.scroll_anim_t0_ms = now_ms;
                for a in &plan.line_anims {
                    self.active_line_delays.insert(a.line_index, a.delay_ms);
                }
                self.active_scroll_plan = Some(plan.clone());
            }
        }

        Some(plan)
    }

    pub fn poll_unlock(
        &mut self,
        now_ms: f64,
        primary_offset_top: Option<f64>,
        scroll_padding_top: f64,
    ) -> Option<f64> {
        let deadline = self.unlock_deadline_ms?;
        if now_ms < deadline {
            return None;
        }
        self.unlock_deadline_ms = None;
        self.is_animating = false;

        let mut pending = self.pending_update.take()?;
        if !self.is_user_controlling_scroll
            && let Some(p_top) = primary_offset_top
        {
            pending = scroll_padding_top - p_top;
        }
        Some(pending)
    }

    pub fn animate_bg_vocal_reflow(
        &mut self,
        line_count: usize,
        toggled: &[BgVocalToggleEvent],
        reanchor: bool,
        anchor_idx: Option<usize>,
        scroller_snap: Option<&ScrollContainerGeometry>,
        visible_indices: &HashSet<usize>,
        now_ms: f64,
    ) -> BgVocalReflowResult {
        if line_count == 0 || toggled.is_empty() {
            return BgVocalReflowResult {
                applied_scroll_delta: 0.0,
                new_scroll_top: None,
                sibling_flips: Vec::new(),
            };
        }

        let mut events: Vec<(usize, f64)> = toggled
            .iter()
            .filter(|ev| ev.bg_height_px >= BG_HEIGHT_EPSILON_PX && ev.line_index < line_count)
            .map(|ev| {
                (
                    ev.line_index,
                    if ev.expanding {
                        ev.bg_height_px
                    } else {
                        -ev.bg_height_px
                    },
                )
            })
            .collect();
        if events.is_empty() {
            return BgVocalReflowResult {
                applied_scroll_delta: 0.0,
                new_scroll_top: None,
                sibling_flips: Vec::new(),
            };
        }
        events.sort_by_key(|(idx, _)| *idx);

        let mut applied = 0.0;
        let mut new_scroll_top = None;
        let resolved_anchor_idx = if reanchor { anchor_idx } else { None };
        if let Some(a_idx) = resolved_anchor_idx {
            let mut moved = 0.0;
            for &(ev_idx, delta) in &events {
                if ev_idx < a_idx {
                    moved += delta;
                }
            }
            if moved.abs() >= FLIP_EPSILON_PX {
                let before = scroller_snap
                    .map(|s| s.scroll_top)
                    .unwrap_or(-self.current_scroll_offset);
                let max_scroll = scroller_snap
                    .map(|s| (s.scroll_height - s.client_height).max(0.0))
                    .unwrap_or(f64::INFINITY);
                let next_top = (before + moved).clamp(0.0, max_scroll);
                applied = next_top - before;
                new_scroll_top = Some(next_top);
                self.current_scroll_offset = -next_top;
                if let Some(p) = &mut self.pending_update {
                    *p -= applied;
                }
            }
        }

        let ms = if self.last_scroll_duration_ms > 0.0 {
            self.last_scroll_duration_ms
        } else {
            400.0
        };
        let easing = match &self.applied_scroll_easing {
            Some(sp) => FlipEasing::Spring(sp.clone()),
            None => FlipEasing::FlatCubicBezier,
        };

        let mut vis_min = usize::MAX;
        let mut vis_max = 0usize;
        let mut any_vis = false;
        for &v in visible_indices {
            if v < vis_min {
                vis_min = v;
            }
            if v > vis_max {
                vis_max = v;
            }
            any_vis = true;
        }
        let last_event = events[events.len() - 1].0;
        let anchor_max = resolved_anchor_idx.unwrap_or(0);
        let last = line_count.min(vis_max.max(last_event).max(anchor_max) + 2);
        let first = if any_vis {
            vis_min.saturating_sub(1)
        } else {
            0
        };

        let mut ei = 0usize;
        let mut above = 0.0;
        for i in first..last {
            while ei < events.len() && events[ei].0 < i {
                above += events[ei].1;
                ei += 1;
            }
            let delay = self.remaining_scroll_delay(i, now_ms);
            self.push_additive_flip(i, applied - above, ms, easing.clone(), delay, now_ms);
        }

        let mut sibling_flips = Vec::with_capacity(events.len());
        for &(ev_idx, delta) in &events {
            let own_delay = self.remaining_scroll_delay(ev_idx, now_ms);
            sibling_flips.push(BgSiblingFlip {
                line_index: ev_idx,
                start_px: -delta,
                duration_ms: ms,
                delay_ms: own_delay,
                easing: easing.clone(),
            });
        }

        BgVocalReflowResult {
            applied_scroll_delta: applied,
            new_scroll_top,
            sibling_flips,
        }
    }

    pub fn animate_display_mode_in_place_flip(
        &mut self,
        before_tops: &[(usize, f64)],
        after_geoms: &[LineGeometry],
        anchor_top_before: Option<f64>,
        anchor_idx: Option<usize>,
        scroll_top_before: f64,
        scroll_height_after: f64,
        client_height: f64,
        now_ms: f64,
    ) -> DisplayModeFlipResult {
        let mut applied = 0.0;
        let mut new_scroll_top = None;
        let mut scroll_top_after = scroll_top_before;

        if let (Some(a_before), Some(a_idx)) = (anchor_top_before, anchor_idx)
            && let Some(a_geom) = after_geoms.get(a_idx)
        {
            let anchor_delta = a_geom.offset_top - a_before;
            if anchor_delta.abs() >= FLIP_EPSILON_PX {
                let max_scroll = (scroll_height_after - client_height).max(0.0);
                let next_top = (scroll_top_before + anchor_delta).clamp(0.0, max_scroll);
                applied = next_top - scroll_top_before;
                scroll_top_after = next_top;
                new_scroll_top = Some(next_top);
                self.current_scroll_offset = -next_top;
                if let Some(p) = &mut self.pending_update {
                    *p -= applied;
                }
            }
        }

        let ms = if self.last_scroll_duration_ms > 0.0 {
            self.last_scroll_duration_ms
        } else {
            400.0
        };
        let easing = match &self.applied_scroll_easing {
            Some(sp) => FlipEasing::Spring(sp.clone()),
            None => FlipEasing::FlatCubicBezier,
        };

        let mut count = 0usize;
        for &(line_idx, top_before) in before_tops {
            if let Some(after) = after_geoms.get(line_idx) {
                let dy = (top_before - scroll_top_before) - (after.offset_top - scroll_top_after);
                if dy.abs() >= FLIP_EPSILON_PX {
                    let delay = self.remaining_scroll_delay(line_idx, now_ms);
                    self.push_additive_flip(line_idx, dy, ms, easing.clone(), delay, now_ms);
                    count += 1;
                }
            }
        }

        DisplayModeFlipResult {
            applied_scroll_delta: applied,
            new_scroll_top,
            flipped_line_count: count,
        }
    }

    pub fn eval_line_total_translate_y(&self, line_index: usize, now_ms: f64) -> f64 {
        let mut total = 0.0;
        if let Some(plan) = &self.active_scroll_plan {
            let elapsed = now_ms - self.scroll_anim_t0_ms;
            for a in &plan.line_anims {
                if a.line_index == line_index {
                    total += eval_line_scroll_translate_y(a, plan, elapsed);
                    break;
                }
            }
        }
        for flip in &self.additive_flips {
            if flip.line_index == line_index && !flip.is_finished(now_ms) {
                total += flip.eval_at(now_ms);
            }
        }
        total
    }
}

pub fn capture_scroll_snapshot(
    lines: &[LineGeometry],
    container: &ScrollContainerGeometry,
    active_line_idx: usize,
    reference_index: usize,
    visible_indices: &HashSet<usize>,
    layout_shifts: &[LayoutShift],
) -> ScrollSnapshot {
    let mut offset_above_delta = 0.0;
    let mut total_height_delta = 0.0;
    for s in layout_shifts {
        total_height_delta += s.shift;
        if s.idx < active_line_idx {
            offset_above_delta += s.shift;
        }
    }

    let padding_top = container.scroll_padding_top;
    let scroll_height = container.scroll_height + total_height_delta;
    let client_height = container.client_height;
    let scroll_top = container.scroll_top;
    let active_offset_top = lines
        .get(active_line_idx)
        .map(|l| l.offset_top)
        .unwrap_or(0.0)
        + offset_above_delta;
    let max_scroll = 0.0_f64.max(scroll_height - client_height);
    let target_top = max_scroll.min(0.0_f64.max(active_offset_top - padding_top));
    let delta = (-scroll_top) - (-target_top);

    let len = lines.len();
    let mut vis_min = reference_index;
    let mut vis_max = reference_index;
    for &vi in visible_indices {
        if vi < vis_min {
            vis_min = vi;
        }
        if vi > vis_max {
            vis_max = vi;
        }
    }

    let shift_above_line = |line_idx: usize| -> f64 {
        if layout_shifts.is_empty() {
            return offset_above_delta;
        }
        let mut sum = 0.0;
        for s in layout_shifts {
            if s.idx < line_idx {
                sum += s.shift;
            }
        }
        sum
    };

    let reach_bottom = target_top + client_height + delta.abs() + SCROLL_TAIL_MARGIN_PX;
    let mut end = len.min(vis_max.max(reference_index) + 1);
    while end < len && (lines[end].offset_top + shift_above_line(end)) < reach_bottom {
        end += 1;
    }
    end = len.min(end + SCROLL_TAIL_MIN_LINES);

    ScrollSnapshot {
        padding_top,
        scroll_height,
        client_height,
        scroll_top,
        active_offset_top,
        target_top,
        delta,
        reference_index,
        vis_min,
        vis_max,
        start: vis_min.min(reference_index),
        end,
    }
}

pub fn plan_animate_scroll(
    lines: &[LineGeometry],
    snapshot: &ScrollSnapshot,
    cfg: &SpringConfig,
    raw_duration_ms: f64,
    is_relax_mode: bool,
    is_lightweight: bool,
    force_scroll: bool,
    click_seek: bool,
    scroll_gap_t: Option<f64>,
    last_active_index: usize,
    last_active_group_end_index: usize,
    gap_shifts: &[LayoutShift],
) -> ScrollAnimationPlan {
    plan_animate_scroll_with_pre_lead(
        lines,
        snapshot,
        cfg,
        raw_duration_ms,
        is_relax_mode,
        is_lightweight,
        force_scroll,
        click_seek,
        scroll_gap_t,
        last_active_index,
        last_active_group_end_index,
        gap_shifts,
        None,
    )
}

pub fn plan_animate_scroll_with_pre_lead(
    lines: &[LineGeometry],
    snapshot: &ScrollSnapshot,
    cfg: &SpringConfig,
    raw_duration_ms: f64,
    is_relax_mode: bool,
    is_lightweight: bool,
    force_scroll: bool,
    click_seek: bool,
    scroll_gap_t: Option<f64>,
    last_active_index: usize,
    last_active_group_end_index: usize,
    gap_shifts: &[LayoutShift],
    pre_lead: Option<PreLeadContext>,
) -> ScrollAnimationPlan {
    let target_top = snapshot.target_top;
    let prev_offset = -snapshot.scroll_top;
    let delta = prev_offset - (-target_top);

    if is_lightweight {
        return ScrollAnimationPlan {
            mode: ScrollMode::NativeSmooth,
            target_top,
            delta,
            effective_zeta: cfg.zeta,
            scroll_duration_ms: 0.0,
            spring_easing: None,
            scrolling_down: delta >= 0.0,
            line_anims: Vec::new(),
        };
    }

    let mut duration = SCROLL_DURATION_CAP_MS.min(if raw_duration_ms > 0.0 {
        raw_duration_ms
    } else {
        300.0
    });
    if is_relax_mode {
        duration *= SCROLL_RELAX_DURATION_MULT;
    }

    let mut zeta = if is_relax_mode {
        cfg.zeta_relax
    } else {
        cfg.zeta
    };
    if cfg.dynamic_zeta
        && !force_scroll
        && let Some(gap_t) = scroll_gap_t
    {
        zeta = cfg.zeta_tight + (cfg.zeta_wide - cfg.zeta_tight) * gap_t;
        if is_relax_mode {
            zeta = 0.95_f64.min(zeta + 0.05);
        }
    }
    zeta = js_round(zeta.clamp(0.3, 0.97) * 50.0) / 50.0;
    let settle_tail = duration
        * if is_relax_mode {
            cfg.settle_ratio_relax
        } else {
            cfg.settle_ratio
        };

    let (spring_easing, scroll_duration) = if cfg.enabled {
        let sp = get_spring_easing(duration, zeta, settle_tail, 1.0);
        let d = sp.duration as f64;
        (Some(sp), d)
    } else {
        (None, duration + settle_tail)
    };

    let gap_shift_at = |i: usize| -> f64 {
        let mut sh = 0.0;
        for g in gap_shifts {
            if i > g.idx {
                sh += g.shift;
            }
        }
        sh
    };

    let is_far_jump = delta.abs() > snapshot.client_height * NATIVE_SCROLL_DISTANCE_RATIO;

    if force_scroll || is_far_jump {
        if !click_seek {
            return ScrollAnimationPlan {
                mode: ScrollMode::NativeSmooth,
                target_top,
                delta,
                effective_zeta: zeta,
                scroll_duration_ms: scroll_duration,
                spring_easing,
                scrolling_down: delta >= 0.0,
                line_anims: Vec::new(),
            };
        }
        if delta.abs() < FLIP_EPSILON_PX {
            return ScrollAnimationPlan {
                mode: ScrollMode::None,
                target_top,
                delta,
                effective_zeta: zeta,
                scroll_duration_ms: SCROLL_FLIP_DURATION_MS,
                spring_easing: None,
                scrolling_down: delta >= 0.0,
                line_anims: Vec::new(),
            };
        }

        let prev_top = -prev_offset;
        let margin = 200.0;
        let old_lo = prev_top - margin;
        let old_hi = prev_top + snapshot.client_height + margin;
        let new_lo = target_top - margin;
        let new_hi = target_top + snapshot.client_height + margin;

        let mut flip_idx: Vec<usize> = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let top = line.offset_top;
            let bottom = top + line.offset_height;
            if (bottom > old_lo && top < old_hi) || (bottom > new_lo && top < new_hi) {
                flip_idx.push(i);
            }
        }

        let anchor_top = snapshot.active_offset_top;
        let mut anchor_idx = 0usize;
        for (i, line) in lines.iter().enumerate() {
            if line.offset_top <= anchor_top + 1.0 {
                anchor_idx = i;
            } else {
                break;
            }
        }

        let down = delta > 0.0;
        let mut counter = 0usize;
        let mut line_anims = Vec::new();
        if down {
            for &i in &flip_idx {
                if i > anchor_idx && !lines[i].is_gap {
                    counter += 1;
                }
                let delay = if i > anchor_idx {
                    compute_am_stagger_delay(counter, is_relax_mode)
                } else {
                    0.0
                };
                let d = delta - gap_shift_at(i);
                if d.abs() >= FLIP_EPSILON_PX {
                    line_anims.push(LineScrollAnim {
                        line_index: i,
                        start_translate_y_px: d,
                        delay_ms: delay,
                        duration_ms: SCROLL_FLIP_DURATION_MS,
                    });
                }
            }
        } else {
            for &i in flip_idx.iter().rev() {
                if i < anchor_idx && !lines[i].is_gap {
                    counter += 1;
                }
                let mut delay = if i < anchor_idx {
                    compute_am_stagger_delay(counter, is_relax_mode)
                } else {
                    0.0
                };
                if is_relax_mode {
                    delay = js_round(delay * 0.5);
                }
                let d = delta - gap_shift_at(i);
                if d.abs() >= FLIP_EPSILON_PX {
                    line_anims.push(LineScrollAnim {
                        line_index: i,
                        start_translate_y_px: d,
                        delay_ms: delay,
                        duration_ms: SCROLL_FLIP_DURATION_MS,
                    });
                }
            }
        }

        return ScrollAnimationPlan {
            mode: ScrollMode::FlipClickSeek,
            target_top,
            delta,
            effective_zeta: zeta,
            scroll_duration_ms: SCROLL_FLIP_DURATION_MS,
            spring_easing: None,
            scrolling_down: down,
            line_anims,
        };
    }

    let total_shift: f64 = gap_shifts.iter().map(|g| g.shift).sum();
    let scrolling_down = if let Some(pl) = pre_lead {
        pl.target_idx >= snapshot.reference_index
    } else if last_active_index > snapshot.reference_index {
        true
    } else if last_active_index < snapshot.reference_index {
        false
    } else {
        (delta - total_shift) >= 0.0
    };

    let mut line_anims = Vec::new();
    let start = snapshot.start.min(lines.len());
    let end = snapshot.end.min(lines.len());

    if scrolling_down {
        if let Some(pl) = pre_lead.filter(|p| p.steps > 0) {
            let pre_vis_start = pl.real_vis_start;
            let target_idx = pl.target_idx;
            let group_end_idx = pl.active_group_end.max(target_idx);
            let pre_lead_ms = pl.pre_lead_ms;
            let late_ms = pl.late_ms.max(0.0);
            let mut above_counter = 0usize;
            let mut below_counter = 0usize;
            for i in start..end {
                let delay = if i < pre_vis_start {
                    0.0
                } else if i < target_idx {
                    let d_ms =
                        (compute_am_stagger_delay(above_counter, is_relax_mode) - late_ms).max(0.0);
                    if !lines[i].is_gap {
                        above_counter += 1;
                    }
                    d_ms
                } else if i <= group_end_idx {
                    (pre_lead_ms - late_ms).max(0.0)
                } else {
                    if !lines[i].is_gap {
                        below_counter += 1;
                    }
                    (pre_lead_ms + compute_am_stagger_delay(below_counter, is_relax_mode) - late_ms)
                        .max(0.0)
                };
                let d = delta - gap_shift_at(i);
                if d.abs() >= FLIP_EPSILON_PX {
                    line_anims.push(LineScrollAnim {
                        line_index: i,
                        start_translate_y_px: d,
                        delay_ms: delay,
                        duration_ms: scroll_duration,
                    });
                }
            }
        } else {
            let stagger_after_index = snapshot
                .reference_index
                .max(last_active_index)
                .max(last_active_group_end_index);
            let mut delay_counter = 0usize;
            for i in start..end {
                if i > stagger_after_index && !lines[i].is_gap {
                    delay_counter += 1;
                }
                let delay = if i > stagger_after_index {
                    compute_am_stagger_delay(delay_counter, is_relax_mode)
                } else {
                    0.0
                };
                let d = delta - gap_shift_at(i);
                if d.abs() >= FLIP_EPSILON_PX {
                    line_anims.push(LineScrollAnim {
                        line_index: i,
                        start_translate_y_px: d,
                        delay_ms: delay,
                        duration_ms: scroll_duration,
                    });
                }
            }
        }
    } else {
        let mut delay_counter = 0usize;
        for i in (start..end).rev() {
            let mut delay = if i <= snapshot.reference_index {
                compute_am_stagger_delay(delay_counter, is_relax_mode)
            } else {
                0.0
            };
            if i <= snapshot.reference_index && !lines[i].is_gap {
                delay_counter += 1;
            }
            if is_relax_mode {
                delay = js_round(delay * 0.5);
            }
            let d = delta - gap_shift_at(i);
            if d.abs() >= FLIP_EPSILON_PX {
                line_anims.push(LineScrollAnim {
                    line_index: i,
                    start_translate_y_px: d,
                    delay_ms: delay,
                    duration_ms: scroll_duration,
                });
            }
        }
    }

    ScrollAnimationPlan {
        mode: ScrollMode::FlipSpring,
        target_top,
        delta,
        effective_zeta: zeta,
        scroll_duration_ms: scroll_duration,
        spring_easing,
        scrolling_down,
        line_anims,
    }
}

pub fn eval_line_scroll_translate_y(
    anim: &LineScrollAnim,
    plan: &ScrollAnimationPlan,
    elapsed_ms: f64,
) -> f64 {
    if elapsed_ms <= anim.delay_ms {
        return anim.start_translate_y_px;
    }
    let local = elapsed_ms - anim.delay_ms;
    if local >= anim.duration_ms || anim.duration_ms <= 0.0 {
        return 0.0;
    }
    let t = (local / anim.duration_ms).clamp(0.0, 1.0);
    let eased = match plan.mode {
        ScrollMode::FlipSpring => {
            if let Some(sp) = &plan.spring_easing {
                eval_linear_easing(&sp.points, t)
            } else {
                let (x1, y1, x2, y2) = SCROLL_FLAT_CUBIC_BEZIER;
                cubic_bezier_y(t, x1, y1, x2, y2)
            }
        }
        ScrollMode::FlipClickSeek => {
            let (x1, y1, x2, y2) = SCROLL_FLAT_CUBIC_BEZIER;
            cubic_bezier_y(t, x1, y1, x2, y2)
        }
        _ => t,
    };
    anim.start_translate_y_px * (1.0 - eased)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinePositionState {
    pub index: usize,
    pub position_class: String,
    pub is_past_line: bool,
}

pub fn compute_position_classes(
    line_count: usize,
    scroll_line_index: usize,
) -> Vec<LinePositionState> {
    let mut out = Vec::with_capacity(line_count);
    for i in 0..line_count {
        let diff = i as isize - scroll_line_index as isize;
        let position_class = match diff {
            0 => "lyrics-activest".to_string(),
            -1 => "post-active-line".to_string(),
            1 => "next-active-line".to_string(),
            -4..=-2 => format!("prev-{}", -diff),
            2..=4 => format!("next-{}", diff),
            _ => String::new(),
        };
        out.push(LinePositionState {
            index: i,
            position_class,
            is_past_line: i < scroll_line_index,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_lines() -> Vec<LineGeometry> {
        (0..6)
            .map(|i| LineGeometry {
                offset_top: i as f64 * 60.0,
                offset_height: 50.0,
                is_gap: false,
            })
            .collect()
    }

    fn sample_snapshot(scroll_top: f64, target_top: f64, reference_index: usize) -> ScrollSnapshot {
        ScrollSnapshot {
            padding_top: 100.0,
            scroll_height: 1000.0,
            client_height: 400.0,
            scroll_top,
            active_offset_top: target_top + 100.0,
            target_top,
            delta: target_top - scroll_top,
            reference_index,
            vis_min: 0,
            vis_max: 5,
            start: 0,
            end: 6,
        }
    }

    #[test]
    fn plan_animate_scroll_lightweight_returns_native_smooth() {
        let lines = sample_lines();
        let snap = sample_snapshot(0.0, 120.0, 2);
        let cfg = SpringConfig::default();

        let plan = plan_animate_scroll(
            &lines,
            &snap,
            &cfg,
            400.0,
            false,
            true,
            false,
            false,
            None,
            0,
            0,
            &[],
        );

        assert_eq!(plan.mode, ScrollMode::NativeSmooth);
        assert_eq!(plan.target_top, 120.0);
        assert_eq!(plan.delta, 120.0);
        assert!(plan.line_anims.is_empty());
    }

    #[test]
    fn plan_animate_scroll_force_scroll_without_click_seek_uses_native_smooth() {
        let lines = sample_lines();
        let snap = sample_snapshot(0.0, 120.0, 2);
        let cfg = SpringConfig::default();

        let plan = plan_animate_scroll(
            &lines,
            &snap,
            &cfg,
            400.0,
            false,
            false,
            true,
            false,
            None,
            0,
            0,
            &[],
        );

        assert_eq!(plan.mode, ScrollMode::NativeSmooth);
        assert!(plan.line_anims.is_empty());
        assert!(plan.scrolling_down);
    }

    #[test]
    fn plan_animate_scroll_click_seek_tiny_delta_returns_none() {
        let lines = sample_lines();
        let snap = sample_snapshot(100.0, 100.1, 2);
        let cfg = SpringConfig::default();

        let plan = plan_animate_scroll(
            &lines,
            &snap,
            &cfg,
            400.0,
            false,
            false,
            true,
            true,
            None,
            0,
            0,
            &[],
        );

        assert_eq!(plan.mode, ScrollMode::None);
        assert!(plan.line_anims.is_empty());
    }

    #[test]
    fn plan_animate_scroll_click_seek_builds_flip_click_seek_anims() {
        let lines = sample_lines();
        let snap = sample_snapshot(0.0, 180.0, 3);
        let cfg = SpringConfig::default();

        let plan = plan_animate_scroll(
            &lines,
            &snap,
            &cfg,
            400.0,
            false,
            false,
            true,
            true,
            None,
            0,
            0,
            &[],
        );

        assert_eq!(plan.mode, ScrollMode::FlipClickSeek);
        assert!(plan.scrolling_down);
        assert!(!plan.line_anims.is_empty());
        assert!(
            plan.line_anims
                .iter()
                .all(|a| a.start_translate_y_px == 180.0)
        );
    }

    #[test]
    fn plan_animate_scroll_normal_spring_down_and_up_with_gap_shift() {
        let lines = sample_lines();
        let cfg = SpringConfig::default();

        let snap_down = sample_snapshot(0.0, 120.0, 2);
        let shifts = vec![LayoutShift {
            idx: 1,
            shift: 20.0,
        }];
        let down_plan = plan_animate_scroll(
            &lines,
            &snap_down,
            &cfg,
            350.0,
            false,
            false,
            false,
            false,
            Some(0.5),
            1,
            1,
            &shifts,
        );

        assert_eq!(down_plan.mode, ScrollMode::FlipSpring);
        // Current behavior: scrolling_down is false when last_active_index < reference_index
        assert!(!down_plan.scrolling_down);
        assert!(down_plan.spring_easing.is_some());
        assert_eq!(down_plan.line_anims.len(), 6);
        // Reverse order because scrolling_down is false: line 5 is first, line 0 is last
        assert_eq!(down_plan.line_anims[0].line_index, 5);
        assert_eq!(down_plan.line_anims[0].start_translate_y_px, 100.0);
        assert_eq!(down_plan.line_anims[5].line_index, 0);
        assert_eq!(down_plan.line_anims[5].start_translate_y_px, 120.0);

        let snap_up = sample_snapshot(200.0, 80.0, 1);
        let up_plan = plan_animate_scroll(
            &lines,
            &snap_up,
            &cfg,
            350.0,
            true,
            false,
            false,
            false,
            Some(0.5),
            3,
            3,
            &[],
        );
        assert_eq!(up_plan.mode, ScrollMode::FlipSpring);
        // Current behavior: scrolling_down is true when last_active_index > reference_index
        assert!(up_plan.scrolling_down);
        assert_eq!(up_plan.line_anims[0].line_index, 0);
    }

    #[test]
    fn compute_am_stagger_delay_matches_tapering_schedule() {
        let normal: Vec<f64> = (0..=5)
            .map(|s| compute_am_stagger_delay(s, false))
            .collect();
        assert_eq!(normal, vec![0.0, 25.0, 44.0, 56.0, 63.0, 63.0]);

        let relax: Vec<f64> = (0..=5).map(|s| compute_am_stagger_delay(s, true)).collect();
        assert_eq!(relax, vec![0.0, 32.0, 56.0, 72.0, 80.0, 80.0]);
    }

    #[test]
    fn pre_lead_scroll_assigns_early_above_stagger_and_pre_lead_target_delay() {
        let lines = sample_lines();
        let snap = sample_snapshot(0.0, 120.0, 1);
        let cfg = SpringConfig::default();
        let pre_lead = PreLeadContext {
            real_vis_start: 0,
            target_idx: 2,
            active_group_end: 2,
            steps: 2,
            pre_lead_ms: 44.0,
            late_ms: 4.0,
            transition_time_ms: 5000.0,
        };
        let plan = plan_animate_scroll_with_pre_lead(
            &lines,
            &snap,
            &cfg,
            350.0,
            false,
            false,
            false,
            false,
            Some(0.5),
            1,
            1,
            &[],
            Some(pre_lead),
        );
        assert_eq!(plan.mode, ScrollMode::FlipSpring);
        let delay_of = |idx: usize| {
            plan.line_anims
                .iter()
                .find(|a| a.line_index == idx)
                .map(|a| a.delay_ms)
                .unwrap()
        };
        assert_eq!(delay_of(0), 0.0);
        assert_eq!(delay_of(1), 21.0);
        assert_eq!(delay_of(2), 40.0);
        assert_eq!(delay_of(3), 65.0);
    }
}
