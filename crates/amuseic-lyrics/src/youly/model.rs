use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::constants::{
    DUAL_SIDE_FLIP_PERCENT, DUAL_SIDE_MAX_LEFT_RATIO, GAP_END_LEAD_SEC, GAP_START_OFFSET_SEC,
    GAP_SYLLABLE_DURATION_RATIO, GAP_SYLLABLE_PADDING_RATIO, GAP_THRESHOLD_SEC, METADATA_END_SEC,
    METADATA_START_DELAY_SEC,
};
use super::text_utils::{
    RawSyllable, approx_text_width, count_graphemes, first_letter_or_num, has_bidi_check_script,
    is_cjk, is_need_split_char, is_need_split_only, is_rtl, merge_joining_syllables,
    segment_graphemes, split_need_split_syllable,
};
use crate::ParsedLyrics;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum SingerSide {
    #[default]
    None,
    SingerLeft,
    SingerRight,
}

impl SingerSide {
    pub fn as_class(self) -> &'static str {
        match self {
            SingerSide::None => "",
            SingerSide::SingerLeft => "singer-left",
            SingerSide::SingerRight => "singer-right",
        }
    }

    pub fn flip(self) -> Self {
        match self {
            SingerSide::SingerLeft => SingerSide::SingerRight,
            SingerSide::SingerRight => SingerSide::SingerLeft,
            SingerSide::None => SingerSide::None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentInfo {
    #[serde(rename = "type")]
    pub agent_type: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawLyricLine {
    pub time: f64,
    pub duration: f64,
    pub text: String,
    #[serde(default)]
    pub syllabus: Vec<RawSyllable>,
    #[serde(default)]
    pub singer: Option<String>,
    #[serde(default)]
    pub translated_text: Option<String>,
    #[serde(default)]
    pub romanized_text: Option<String>,
    #[serde(default)]
    pub translit_syllabus: Vec<RawSyllable>,
    #[serde(default)]
    pub bg_translated_text: Option<String>,
    #[serde(default)]
    pub bg_romanized_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SingerAssignmentResult {
    pub line_sides: Vec<SingerSide>,
    pub singer_class_map: HashMap<String, SingerSide>,
    pub is_dual_side: bool,
}

pub fn assign_singer_sides(
    lines: &[RawLyricLine],
    agents: &HashMap<String, AgentInfo>,
) -> SingerAssignmentResult {
    let mut line_sides = vec![SingerSide::None; lines.len()];
    let mut singer_class_map: HashMap<String, SingerSide> = HashMap::new();

    if lines.is_empty() {
        return SingerAssignmentResult {
            line_sides,
            singer_class_map,
            is_dual_side: false,
        };
    }

    let mut current_side_is_left = true;
    let mut last_person_singer_id: Option<&str> = None;
    let mut right_count: usize = 0;
    let mut total_count: usize = 0;

    for (index, line) in lines.iter().enumerate() {
        let singer_id = line.singer.as_deref().filter(|s| !s.is_empty());
        let mut side_class = SingerSide::None;

        if let Some(sid) = singer_id {
            let agent_type = if let Some(agent_data) = agents.get(sid) {
                agent_data.agent_type.as_str()
            } else if sid == "v1000" {
                "group"
            } else if sid == "v2000" {
                "other"
            } else {
                "person"
            };

            if agent_type == "group" {
                side_class = SingerSide::SingerLeft;
            } else {
                if last_person_singer_id.is_none() {
                    current_side_is_left = agent_type != "other";
                } else if Some(sid) != last_person_singer_id {
                    current_side_is_left = !current_side_is_left;
                }

                side_class = if current_side_is_left {
                    SingerSide::SingerLeft
                } else {
                    SingerSide::SingerRight
                };
                last_person_singer_id = Some(sid);
            }
        }

        if side_class != SingerSide::None {
            total_count += 1;
            if side_class == SingerSide::SingerRight {
                right_count += 1;
            }
        }

        line_sides[index] = side_class;
        if let Some(sid) = singer_id {
            singer_class_map.insert(sid.to_string(), side_class);
        }
    }

    if total_count > 0 {
        let right_pct = ((right_count as f64 / total_count as f64) * 100.0).round() as i32;
        if right_pct >= DUAL_SIDE_FLIP_PERCENT {
            for side in &mut line_sides {
                *side = side.flip();
            }
            for side in singer_class_map.values_mut() {
                *side = side.flip();
            }
        }
    }

    let mut left_count: usize = 0;
    let mut right_side_count: usize = 0;
    for &side in &line_sides {
        match side {
            SingerSide::SingerLeft => left_count += 1,
            SingerSide::SingerRight => right_side_count += 1,
            SingerSide::None => {}
        }
    }
    let total_side_lines = left_count + right_side_count;
    let left_ratio = if total_side_lines > 0 {
        (left_count as f64 / total_side_lines as f64) * 100.0
    } else {
        0.0
    };

    let is_dual_side =
        left_count > 0 && right_side_count > 0 && left_ratio <= DUAL_SIDE_MAX_LEFT_RATIO;

    // Parity with lyricsRenderer.js:982-988, 1465-1471: lines without a singer default to singer-left
    // after dual-side ratio calculation so adjacent gaps also inherit singer-left.
    for side in &mut line_sides {
        if *side == SingerSide::None {
            *side = SingerSide::SingerLeft;
        }
    }

    SingerAssignmentResult {
        line_sides,
        singer_class_map,
        is_dual_side,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GapDotSyllable {
    pub index: usize,
    pub start_time_ms: f64,
    pub duration_ms: f64,
    pub end_time_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimedWordGroup {
    pub word_group_idx: usize,
    pub is_background: bool,
    pub is_growable: bool,
    pub allow_break: bool,
    pub start_time_ms: f64,
    pub duration_ms: f64,
    pub end_time_ms: f64,
    pub word_char_len: usize,
    pub has_trailing_space: bool,
    pub syllable_indices: Vec<usize>,
    pub total_non_space_chars: usize,
    #[serde(default)]
    pub is_rtl_word: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TimedLine {
    pub id: String,
    pub index: usize,
    pub is_gap: bool,
    pub is_lyrics_line: bool,
    pub start_time_ms: f64,
    pub end_time_ms: f64,
    pub text: String,
    pub is_rtl: bool,
    pub singer_side: SingerSide,
    pub has_background_vocals: bool,
    #[serde(default)]
    pub bg_on_top: bool,
    #[serde(default)]
    pub is_line_bidi: bool,
    #[serde(default)]
    pub is_metadata: bool,
    pub syllables: Vec<TimedSyllable>,
    #[serde(default)]
    pub word_groups: Vec<TimedWordGroup>,
    #[serde(default)]
    pub translit_syllables: Vec<TimedSyllable>,
    pub gap_dots: Vec<GapDotSyllable>,
    #[serde(default)]
    pub translated_text: Option<String>,
    #[serde(default)]
    pub romanized_text: Option<String>,
    #[serde(default)]
    pub bg_translated_text: Option<String>,
    #[serde(default)]
    pub bg_romanized_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TimedSyllable {
    pub text: String,
    pub start_time_ms: f64,
    pub duration_ms: f64,
    pub end_time_ms: f64,
    pub is_background: bool,
    pub is_growable: bool,
    pub syllable_idx: usize,
    #[serde(default)]
    pub graphemes: Vec<String>,
    #[serde(default)]
    pub is_word_end: bool,
    #[serde(default)]
    pub word_group_idx: usize,
    #[serde(default)]
    pub word_start_ms: f64,
    #[serde(default)]
    pub word_duration_ms: f64,
    #[serde(default)]
    pub word_char_len: usize,
    #[serde(default)]
    pub syl_char_len: usize,
    #[serde(default)]
    pub is_sub_syllable: bool,
    #[serde(default)]
    pub is_standalone_syl: bool,
    #[serde(default)]
    pub is_split_script: bool,
    #[serde(default)]
    pub char_index_offset: usize,
    #[serde(default)]
    pub word_total_chars: usize,
    #[serde(default)]
    pub romanized_text: Option<String>,
    #[serde(default)]
    pub orig_syl_idx: usize,
    #[serde(default)]
    pub is_split_piece: bool,
    #[serde(default)]
    pub orig_piece_pos: usize,
    #[serde(default)]
    pub orig_piece_count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub segments: Option<Vec<crate::youly::sweep::WordSegment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_word_group_idx: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssembledLyrics {
    pub lines: Vec<TimedLine>,
    pub is_dual_side: bool,
    pub is_mixed_direction: bool,
    pub is_word_by_word: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssembleOptions {
    pub bkg_overlap: bool,
    pub hide_phonetic_dup: bool,
}

impl Default for AssembleOptions {
    fn default() -> Self {
        Self {
            bkg_overlap: true,
            hide_phonetic_dup: false,
        }
    }
}

pub(crate) fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn strip_parens(s: &str) -> String {
    s.chars().filter(|&c| c != '(' && c != ')').collect()
}

fn norm_for_compare(s: &str) -> String {
    s.to_lowercase().replace(' ', "").trim().to_string()
}

fn resolve_line_rtl(text: &str, syllabus: &[RawSyllable], word_by_word: bool) -> (bool, bool) {
    let rtl = is_rtl(text);
    let is_line_bidi = word_by_word && !text.is_empty() && rtl && has_bidi_check_script(text);
    if !rtl {
        return (false, is_line_bidi);
    }
    if word_by_word {
        if is_line_bidi {
            let mut first: Option<&str> = None;
            let first_valid = syllabus
                .iter()
                .find(|s| first_letter_or_num(&s.text).is_some());
            if let Some(fv) = first_valid {
                first = Some(fv.text.as_str());
            }
            let owned_fallback;
            if first.is_none() {
                owned_fallback = first_letter_or_num(text).map(|m| m.to_string());
                first = owned_fallback.as_deref();
            }
            if let Some(f) = first
                && !f.is_empty()
                && !is_rtl(f)
            {
                return (false, is_line_bidi);
            }
        }
        (true, is_line_bidi)
    } else {
        if let Some(first_char) = first_letter_or_num(text)
            && !is_rtl(first_char)
        {
            return (false, is_line_bidi);
        }
        (true, is_line_bidi)
    }
}

pub fn build_gap_line(
    gap_start_sec: f64,
    gap_end_sec: f64,
    inherit_rtl: bool,
    inherit_side: SingerSide,
) -> TimedLine {
    let gap_duration = gap_end_sec - gap_start_sec;
    let mut gap_dots = Vec::with_capacity(3);
    for i in 0..3 {
        let segment_duration_ms = (gap_duration / 3.0) * 1000.0;
        let syllable_duration = segment_duration_ms * GAP_SYLLABLE_DURATION_RATIO;
        let gap_padding = segment_duration_ms * GAP_SYLLABLE_PADDING_RATIO;
        let syllable_start =
            (gap_start_sec * 1000.0) + (i as f64 * segment_duration_ms) + gap_padding;
        gap_dots.push(GapDotSyllable {
            index: i,
            start_time_ms: syllable_start,
            duration_ms: syllable_duration,
            end_time_ms: syllable_start + syllable_duration,
        });
    }

    TimedLine {
        id: String::new(),
        index: 0,
        is_gap: true,
        is_lyrics_line: true,
        start_time_ms: gap_start_sec * 1000.0,
        end_time_ms: gap_end_sec * 1000.0,
        text: "•••".to_string(),
        is_rtl: inherit_rtl,
        singer_side: inherit_side,
        has_background_vocals: false,
        bg_on_top: false,
        is_line_bidi: false,
        is_metadata: false,
        syllables: Vec::new(),
        word_groups: Vec::new(),
        translit_syllables: Vec::new(),
        gap_dots,
        translated_text: None,
        romanized_text: None,
        bg_translated_text: None,
        bg_romanized_text: None,
    }
}

fn build_word_segments(
    parts: Option<&Vec<RawSyllable>>,
    full_text: &str,
    is_background: bool,
) -> Option<Vec<crate::youly::sweep::WordSegment>> {
    let parts = parts?;
    if parts.len() <= 1 {
        return None;
    }
    let full_trimmed = full_text.trim();
    let full_w = approx_text_width(full_trimmed);
    if full_w <= 0.0 {
        return None;
    }
    let mut segments = Vec::with_capacity(parts.len());
    let mut acc = String::new();
    let mut prev_w = 0.0_f64;
    for (k, p) in parts.iter().enumerate() {
        let seg_text = if is_background {
            strip_parens(&p.text)
        } else {
            p.text.clone()
        };
        acc.push_str(&seg_text);
        let w = if k + 1 == parts.len() {
            full_w
        } else {
            full_w.min(approx_text_width(acc.trim()))
        };
        segments.push(crate::youly::sweep::WordSegment {
            text: Some(seg_text),
            start_time: p.time,
            end_time: p.time + p.duration,
            frac: (w - prev_w).max(0.0) / full_w,
        });
        prev_w = prev_w.max(w);
    }
    Some(segments)
}

struct BuiltLine {
    syllables: Vec<TimedSyllable>,
    word_groups: Vec<TimedWordGroup>,
    translit_syllables: Vec<TimedSyllable>,
    bg_on_top: bool,
}

fn build_word_groups_and_syllables(
    raw_syllabus: &[RawSyllable],
    raw_translit: &[RawSyllable],
    opts: &AssembleOptions,
    lightweight: bool,
) -> BuiltLine {
    let merged = merge_joining_syllables(raw_syllabus, |s| s.text.as_str());

    let mut roman_by_merged: Vec<Option<String>> = merged
        .iter()
        .map(|s| s.romanized_text.clone().filter(|t| !t.is_empty()))
        .collect();
    let main_indices: Vec<usize> = merged
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.is_background)
        .map(|(i, _)| i)
        .collect();
    let bg_indices: Vec<usize> = merged
        .iter()
        .enumerate()
        .filter(|(_, s)| s.is_background)
        .map(|(i, _)| i)
        .collect();
    if !raw_translit.is_empty() && !merged.is_empty() {
        let translit_fg: Vec<&RawSyllable> =
            raw_translit.iter().filter(|s| !s.is_background).collect();
        let translit_bg: Vec<&RawSyllable> =
            raw_translit.iter().filter(|s| s.is_background).collect();

        if raw_translit.len() == merged.len() {
            for (i, tw) in raw_translit.iter().enumerate() {
                if roman_by_merged[i].is_none() && !tw.text.is_empty() {
                    roman_by_merged[i] = Some(tw.text.clone());
                }
            }
        } else if (!main_indices.is_empty() && translit_fg.len() == main_indices.len())
            || (!bg_indices.is_empty() && translit_bg.len() == bg_indices.len())
        {
            if translit_fg.len() == main_indices.len() {
                for (ti, &si) in main_indices.iter().enumerate() {
                    if roman_by_merged[si].is_none() && !translit_fg[ti].text.is_empty() {
                        roman_by_merged[si] = Some(translit_fg[ti].text.clone());
                    }
                }
            }
            if translit_bg.len() == bg_indices.len() {
                for (ti, &si) in bg_indices.iter().enumerate() {
                    if roman_by_merged[si].is_none() && !translit_bg[ti].text.is_empty() {
                        roman_by_merged[si] = Some(translit_bg[ti].text.clone());
                    }
                }
            }
        } else {
            let mut assigned: Vec<String> = vec![String::new(); merged.len()];
            for tw in raw_translit {
                if tw.text.is_empty() {
                    continue;
                }
                let ts_start = tw.time;
                let ts_end = ts_start + tw.duration.max(1.0);
                let ts_mid = 0.5 * (ts_start + ts_end);
                let mut best_idx: Option<usize> = None;
                let mut best_overlap = -1.0_f64;
                let mut best_start_diff = f64::INFINITY;
                let mut best_mid_diff = f64::INFINITY;
                for (i, s) in merged.iter().enumerate() {
                    if s.is_background != tw.is_background {
                        continue;
                    }
                    let s_start = s.time;
                    let s_end = s_start + s.duration.max(1.0);
                    let overlap = ts_end.min(s_end) - ts_start.max(s_start);
                    let start_diff = (s_start - ts_start).abs();
                    let mid_diff = (0.5 * (s_start + s_end) - ts_mid).abs();
                    let is_better = if overlap > best_overlap + 1e-6 {
                        true
                    } else if (overlap - best_overlap).abs() <= 1e-6 {
                        if start_diff + 1e-6 < best_start_diff {
                            true
                        } else if (start_diff - best_start_diff).abs() <= 1e-6 {
                            mid_diff < best_mid_diff
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    if is_better {
                        best_overlap = overlap;
                        best_start_diff = start_diff;
                        best_mid_diff = mid_diff;
                        best_idx = Some(i);
                    }
                }
                if let Some(idx) = best_idx {
                    assigned[idx].push_str(&tw.text);
                }
            }
            for (i, text) in assigned.into_iter().enumerate() {
                if roman_by_merged[i].is_none() && !text.is_empty() {
                    roman_by_merged[i] = Some(text);
                }
            }
        }
    }

    let line_or_translit_is_rtl = merged.iter().any(|s| is_rtl(&s.text))
        || roman_by_merged
            .iter()
            .any(|r| r.as_deref().is_some_and(is_rtl));
    let has_per_syllable = !line_or_translit_is_rtl
        && merged.iter().enumerate().any(|(i, s)| {
            roman_by_merged[i].as_deref().is_some_and(|r| {
                let r = r.trim();
                let o = s.text.trim();
                !r.is_empty() && !o.is_empty() && r != o
            })
        });
    for (i, s) in merged.iter().enumerate() {
        if !has_per_syllable
            || (opts.hide_phonetic_dup
                && roman_by_merged[i]
                    .as_deref()
                    .is_some_and(|r| r.trim() == s.text.trim()))
        {
            roman_by_merged[i] = None;
        }
    }

    let mut pieces: Vec<(RawSyllable, usize, usize, usize, bool)> =
        Vec::with_capacity(merged.len());
    for (oi, s) in merged.iter().enumerate() {
        match split_need_split_syllable(s, approx_text_width) {
            Some(ps) => {
                let n = ps.len();
                for (pi, p) in ps.into_iter().enumerate() {
                    pieces.push((p, oi, pi, n, true));
                }
            }
            None => pieces.push((s.clone(), oi, 0, 1, false)),
        }
    }
    let render: Vec<&RawSyllable> = pieces.iter().map(|p| &p.0).collect();

    let mut logical_groups: Vec<Vec<usize>> = Vec::new();
    let mut cur_buf: Vec<usize> = Vec::new();
    for (idx, s) in render.iter().enumerate() {
        cur_buf.push(idx);
        let next = render.get(idx + 1);
        let ends_with_delim = s.is_line_ending == Some(true)
            || s.text.chars().last().is_some_and(|c| c.is_whitespace())
            || next.is_some_and(|n| n.is_background != s.is_background);
        if ends_with_delim {
            logical_groups.push(std::mem::take(&mut cur_buf));
        }
    }
    if !cur_buf.is_empty() {
        logical_groups.push(cur_buf);
    }

    let mut syllables: Vec<TimedSyllable> = Vec::with_capacity(render.len());
    for (si, (s, orig_idx, pos, count, is_piece)) in pieces.iter().enumerate() {
        let display_text = if s.is_background {
            strip_parens(&s.text)
        } else {
            s.text.clone()
        };
        let trimmed = display_text.trim();
        let romanized = if *is_piece {
            if *pos == 0 {
                roman_by_merged[*orig_idx].clone()
            } else {
                None
            }
        } else {
            roman_by_merged[*orig_idx].clone()
        };
        let romanized = romanized.map(|r| if s.is_background { strip_parens(&r) } else { r });
        let segments = if *is_piece {
            None
        } else {
            build_word_segments(s.parts.as_ref(), &display_text, s.is_background)
        };
        syllables.push(TimedSyllable {
            text: display_text.clone(),
            start_time_ms: s.time,
            duration_ms: s.duration,
            end_time_ms: s.time + s.duration,
            is_background: s.is_background,
            is_growable: false,
            syllable_idx: si,
            graphemes: Vec::new(),
            is_word_end: false,
            word_group_idx: 0,
            word_start_ms: s.time,
            word_duration_ms: s.duration,
            word_char_len: 0,
            syl_char_len: count_graphemes(trimmed),
            is_sub_syllable: false,
            is_standalone_syl: true,
            is_split_script: is_need_split_char(trimmed),
            char_index_offset: 0,
            word_total_chars: 0,
            romanized_text: romanized,
            orig_syl_idx: *orig_idx,
            is_split_piece: *is_piece,
            orig_piece_pos: *pos,
            orig_piece_count: *count,
            segments,
            linked_word_group_idx: None,
        });
    }

    let mut first_main_start = f64::INFINITY;
    for group in &logical_groups {
        if let Some(&first_idx) = group.first()
            && !render[first_idx].is_background
        {
            for &i in group {
                if render[i].time < first_main_start {
                    first_main_start = render[i].time;
                }
            }
        }
    }
    let mut word_groups: Vec<TimedWordGroup> = Vec::new();
    let mut bg_on_top: Option<bool> = None;
    for group in logical_groups {
        if group.is_empty() {
            continue;
        }
        let is_bg = render[group[0]].is_background;
        let group_text: String = group.iter().map(|&i| render[i].text.as_str()).collect();
        let trimmed_group = group_text.trim();
        let group_duration: f64 = group.iter().map(|&i| render[i].duration).sum();

        let is_group_growable = !is_bg
            && !lightweight
            && !is_rtl(&group_text)
            && !is_need_split_only(&group_text)
            && !trimmed_group.is_empty()
            && count_graphemes(trimmed_group) <= 7
            && group_duration >= 1000.0;

        let visual_buffers: Vec<Vec<usize>> = if is_group_growable {
            // Parity with lyricsRenderer.js:1374-1380: recover the original unsplit syllable
            // (p._origSyl || p) rather than dropping subsequent split pieces.
            let mut deduped = Vec::with_capacity(group.len());
            let mut last_orig: Option<usize> = None;
            for si in group {
                let oi = syllables[si].orig_syl_idx;
                if last_orig != Some(oi) {
                    if syllables[si].is_split_piece
                        && let Some(orig) = merged.get(oi)
                    {
                        let full_text = if orig.is_background {
                            strip_parens(&orig.text)
                        } else {
                            orig.text.clone()
                        };
                        let trimmed = full_text.trim();
                        syllables[si].text = full_text.clone();
                        syllables[si].start_time_ms = orig.time;
                        syllables[si].duration_ms = orig.duration;
                        syllables[si].end_time_ms = orig.time + orig.duration;
                        syllables[si].syl_char_len = count_graphemes(trimmed);
                        syllables[si].is_split_piece = false;
                        syllables[si].orig_piece_count = 1;
                    }
                    deduped.push(si);
                    last_orig = Some(oi);
                }
            }
            vec![deduped]
        } else {
            let mut out = Vec::new();
            let mut buf = Vec::new();
            let g_len = group.len();
            for (pos, &si) in group.iter().enumerate() {
                buf.push(si);
                let is_last = pos == g_len - 1;
                if (utf16_len(trimmed_group) >= 12 && render[si].text.ends_with('-')) || is_last {
                    out.push(std::mem::take(&mut buf));
                }
            }
            out
        };

        for vbuf in visual_buffers {
            if vbuf.is_empty() {
                continue;
            }
            let wg_idx = word_groups.len();
            let word_start_ms = render[vbuf[0]].time;
            let last_s = render[*vbuf.last().unwrap()];
            let word_end_ms = last_s.time + last_s.duration;
            let word_duration_ms = word_end_ms - word_start_ms;
            let combined: String = vbuf.iter().map(|&i| render[i].text.as_str()).collect();
            let combined_trimmed = combined.trim();
            let word_char_len = count_graphemes(combined_trimmed);
            let allow_break = utf16_len(combined_trimmed) >= 16 || is_cjk(combined_trimmed);
            let has_trailing_space = combined.chars().last().is_some_and(|c| c.is_whitespace());
            let is_bg_word = render[vbuf[0]].is_background;

            if !is_bg_word {
                for &i in &vbuf {
                    if render[i].time < first_main_start {
                        first_main_start = render[i].time;
                    }
                }
            } else if bg_on_top.is_none() {
                bg_on_top = Some(opts.bkg_overlap && word_start_ms < first_main_start);
            }

            let mut running_char_offset = 0usize;
            if is_group_growable {
                for &si in &vbuf {
                    let gs = segment_graphemes(&syllables[si].text);
                    let non_space = gs.iter().filter(|g| g.as_str() != " ").count();
                    syllables[si].graphemes = gs;
                    syllables[si].char_index_offset = running_char_offset;
                    running_char_offset += non_space;
                }
            }

            let vlen = vbuf.len();
            for (pos, &si) in vbuf.iter().enumerate() {
                let is_piece = syllables[si].is_split_piece;
                let syl = &mut syllables[si];
                syl.word_group_idx = wg_idx;
                syl.is_growable = is_group_growable;
                syl.word_start_ms = word_start_ms;
                syl.word_duration_ms = word_duration_ms;
                syl.word_char_len = word_char_len;
                syl.is_sub_syllable = pos < vlen - 1;
                syl.is_standalone_syl = !is_piece && vlen == 1;
                syl.is_word_end = pos == vlen - 1;
                syl.word_total_chars = running_char_offset;
            }

            word_groups.push(TimedWordGroup {
                word_group_idx: wg_idx,
                is_background: is_bg,
                is_growable: is_group_growable,
                allow_break,
                start_time_ms: word_start_ms,
                duration_ms: word_duration_ms,
                end_time_ms: word_end_ms,
                word_char_len,
                has_trailing_space,
                syllable_indices: vbuf,
                total_non_space_chars: running_char_offset,
                is_rtl_word: is_rtl(&combined),
            });
        }
    }

    // Parity with lyricsRenderer.js:1309-1312: suppress trailing space on the last word in each container.
    if let Some(last_main) = word_groups.iter_mut().rev().find(|w| !w.is_background) {
        last_main.has_trailing_space = false;
    }
    if let Some(last_bg) = word_groups.iter_mut().rev().find(|w| w.is_background) {
        last_bg.has_trailing_space = false;
    }

    let translit_syllables: Vec<TimedSyllable> = if has_per_syllable || !line_or_translit_is_rtl {
        Vec::new()
    } else {
        let main_wgs: Vec<&TimedWordGroup> =
            word_groups.iter().filter(|wg| !wg.is_background).collect();
        let mut wg_idx_to_main_pos: HashMap<usize, usize> = HashMap::with_capacity(main_wgs.len());
        for (pos, wg) in main_wgs.iter().enumerate() {
            wg_idx_to_main_pos.insert(wg.word_group_idx, pos);
        }
        let mut orig_to_main_pos: HashMap<usize, usize> = HashMap::new();
        for syl in &syllables {
            if !syl.is_background
                && let Some(&pos) = wg_idx_to_main_pos.get(&syl.word_group_idx)
            {
                orig_to_main_pos.entry(syl.orig_syl_idx).or_insert(pos);
            }
        }
        let translit_fg: Vec<&RawSyllable> =
            raw_translit.iter().filter(|s| !s.is_background).collect();
        let exact_fg_match = line_or_translit_is_rtl
            && !main_indices.is_empty()
            && translit_fg.len() == main_indices.len();
        #[cfg(debug_assertions)]
        if line_or_translit_is_rtl
            && !main_wgs.is_empty()
            && !exact_fg_match
            && !translit_fg.is_empty()
        {
            eprintln!(
                "[amuseic-lyrics] RTL-04 overlap fallback: translit_fg={} != main_indices={} (main_wgs={})",
                translit_fg.len(),
                main_indices.len(),
                main_wgs.len()
            );
        }

        let mut out: Vec<TimedSyllable> = translit_fg
            .iter()
            .enumerate()
            .map(|(ti, s)| {
                let linked_word_group_idx = if !line_or_translit_is_rtl || main_wgs.is_empty() {
                    None
                } else if exact_fg_match {
                    orig_to_main_pos.get(&main_indices[ti]).copied()
                } else {
                    let ts_start = s.time;
                    let ts_end = ts_start + s.duration.max(1.0);
                    let mut best_pos = 0usize;
                    let mut best_overlap = f64::NEG_INFINITY;
                    for (pos, wg) in main_wgs.iter().enumerate() {
                        let wg_end = wg.start_time_ms + wg.duration_ms.max(1.0);
                        let overlap = ts_end.min(wg_end) - ts_start.max(wg.start_time_ms);
                        if overlap > best_overlap {
                            best_overlap = overlap;
                            best_pos = pos;
                        }
                    }
                    Some(best_pos)
                };
                TimedSyllable {
                    text: s.text.clone(),
                    start_time_ms: s.time,
                    duration_ms: s.duration,
                    end_time_ms: s.time + s.duration,
                    is_background: false,
                    syllable_idx: ti,
                    is_word_end: s.text.ends_with(' ') || ti + 1 >= translit_fg.len(),
                    word_group_idx: ti,
                    word_start_ms: s.time,
                    word_duration_ms: s.duration,
                    word_char_len: count_graphemes(s.text.trim()),
                    syl_char_len: count_graphemes(s.text.trim()),
                    is_standalone_syl: true,
                    is_split_script: is_need_split_char(s.text.trim()),
                    orig_syl_idx: ti,
                    orig_piece_count: 1,
                    linked_word_group_idx,
                    ..Default::default()
                }
            })
            .collect();

        let bg_wgs: Vec<&TimedWordGroup> =
            word_groups.iter().filter(|wg| wg.is_background).collect();
        let mut wg_idx_to_bg_pos: HashMap<usize, usize> = HashMap::with_capacity(bg_wgs.len());
        for (pos, wg) in bg_wgs.iter().enumerate() {
            wg_idx_to_bg_pos.insert(wg.word_group_idx, pos);
        }
        let mut orig_to_bg_pos: HashMap<usize, usize> = HashMap::new();
        for syl in &syllables {
            if syl.is_background
                && let Some(&pos) = wg_idx_to_bg_pos.get(&syl.word_group_idx)
            {
                orig_to_bg_pos.entry(syl.orig_syl_idx).or_insert(pos);
            }
        }
        let translit_bg: Vec<&RawSyllable> =
            raw_translit.iter().filter(|s| s.is_background).collect();
        let exact_bg_match = line_or_translit_is_rtl
            && !bg_indices.is_empty()
            && translit_bg.len() == bg_indices.len();
        for (bi, s) in translit_bg.iter().enumerate() {
            let clean_text = strip_parens(&s.text);
            let linked_word_group_idx = if !line_or_translit_is_rtl || bg_wgs.is_empty() {
                None
            } else if exact_bg_match {
                orig_to_bg_pos.get(&bg_indices[bi]).copied()
            } else {
                let ts_start = s.time;
                let ts_end = ts_start + s.duration.max(1.0);
                let mut best_pos = 0usize;
                let mut best_overlap = f64::NEG_INFINITY;
                for (pos, wg) in bg_wgs.iter().enumerate() {
                    let wg_end = wg.start_time_ms + wg.duration_ms.max(1.0);
                    let overlap = ts_end.min(wg_end) - ts_start.max(wg.start_time_ms);
                    if overlap > best_overlap {
                        best_overlap = overlap;
                        best_pos = pos;
                    }
                }
                Some(best_pos)
            };
            let full_idx = out.len();
            out.push(TimedSyllable {
                text: clean_text.clone(),
                start_time_ms: s.time,
                duration_ms: s.duration,
                end_time_ms: s.time + s.duration,
                is_background: true,
                syllable_idx: full_idx,
                is_word_end: clean_text.ends_with(' ') || bi + 1 >= translit_bg.len(),
                word_group_idx: full_idx,
                word_start_ms: s.time,
                word_duration_ms: s.duration,
                word_char_len: count_graphemes(clean_text.trim()),
                syl_char_len: count_graphemes(clean_text.trim()),
                is_standalone_syl: true,
                is_split_script: is_need_split_char(clean_text.trim()),
                orig_syl_idx: full_idx,
                orig_piece_count: 1,
                linked_word_group_idx,
                ..Default::default()
            });
        }
        out
    };

    BuiltLine {
        syllables,
        word_groups,
        translit_syllables,
        bg_on_top: bg_on_top.unwrap_or(false),
    }
}

pub fn assemble_timed_lines(
    raw_lines: &[RawLyricLine],
    agents: &HashMap<String, AgentInfo>,
    is_word_by_word: bool,
) -> AssembledLyrics {
    assemble_timed_lines_with_options(
        raw_lines,
        agents,
        is_word_by_word,
        &AssembleOptions::default(),
    )
}

pub fn assemble_timed_lines_with_options(
    raw_lines: &[RawLyricLine],
    agents: &HashMap<String, AgentInfo>,
    is_word_by_word: bool,
    opts: &AssembleOptions,
) -> AssembledLyrics {
    let mut has_rtl = false;
    let mut has_ltr = false;
    for line in raw_lines {
        if is_rtl(&line.text) {
            has_rtl = true;
        } else {
            has_ltr = true;
        }
        if has_rtl && has_ltr {
            break;
        }
    }

    let side_res = assign_singer_sides(raw_lines, agents);

    let mut original_lines: Vec<TimedLine> = Vec::with_capacity(raw_lines.len());
    for (idx, raw) in raw_lines.iter().enumerate() {
        let start_ms = raw.time * 1000.0;
        let end_ms = (raw.time + raw.duration) * 1000.0;
        let has_bg = is_word_by_word && raw.syllabus.iter().any(|s| s.is_background);
        let built = if is_word_by_word {
            build_word_groups_and_syllables(&raw.syllabus, &raw.translit_syllabus, opts, false)
        } else {
            BuiltLine {
                syllables: Vec::new(),
                word_groups: Vec::new(),
                translit_syllables: Vec::new(),
                bg_on_top: false,
            }
        };
        let (line_rtl, line_bidi) = resolve_line_rtl(&raw.text, &raw.syllabus, is_word_by_word);

        let translated_text = raw
            .translated_text
            .clone()
            .filter(|t| !t.is_empty())
            .filter(|t| norm_for_compare(&raw.text) != norm_for_compare(t));
        let romanized_text = raw
            .romanized_text
            .clone()
            .filter(|r| !r.is_empty())
            .filter(|r| raw.text.trim() != r.trim());

        original_lines.push(TimedLine {
            id: String::new(),
            index: idx,
            is_gap: false,
            is_lyrics_line: true,
            start_time_ms: start_ms,
            end_time_ms: end_ms,
            text: raw.text.clone(),
            is_rtl: line_rtl,
            singer_side: side_res.line_sides[idx],
            has_background_vocals: has_bg,
            bg_on_top: built.bg_on_top,
            is_line_bidi: line_bidi,
            is_metadata: false,
            syllables: built.syllables,
            word_groups: built.word_groups,
            translit_syllables: built.translit_syllables,
            gap_dots: Vec::new(),
            translated_text,
            romanized_text,
            bg_translated_text: raw.bg_translated_text.clone(),
            bg_romanized_text: raw.bg_romanized_text.clone().filter(|r| !r.is_empty()),
        });
    }

    let mut all_timed_lines: Vec<TimedLine> = Vec::with_capacity(original_lines.len() + 8);

    if let Some(first_line) = original_lines.first() {
        let first_start_sec = first_line.start_time_ms / 1000.0;
        if first_start_sec >= GAP_THRESHOLD_SEC {
            all_timed_lines.push(build_gap_line(
                0.0,
                first_start_sec - GAP_END_LEAD_SEC,
                first_line.is_rtl,
                first_line.singer_side,
            ));
        }
    }

    for i in 0..original_lines.len() {
        let cur_end_sec = original_lines[i].end_time_ms / 1000.0;
        let next_info = if i + 1 < original_lines.len() {
            let nl = &original_lines[i + 1];
            Some((nl.start_time_ms / 1000.0, nl.is_rtl, nl.singer_side))
        } else {
            None
        };
        all_timed_lines.push(original_lines[i].clone());
        if let Some((next_start_sec, next_rtl, next_side)) = next_info
            && next_start_sec - cur_end_sec >= GAP_THRESHOLD_SEC
        {
            all_timed_lines.push(build_gap_line(
                cur_end_sec + GAP_START_OFFSET_SEC,
                next_start_sec - GAP_END_LEAD_SEC,
                next_rtl,
                next_side,
            ));
        }
    }

    if !original_lines.is_empty() {
        let last_end_sec = raw_lines.last().map(|l| l.time + l.duration).unwrap_or(0.0);
        let (m_start, m_end) = if last_end_sec != 0.0 {
            (
                (last_end_sec + METADATA_START_DELAY_SEC) * 1000.0,
                (last_end_sec + METADATA_END_SEC) * 1000.0,
            )
        } else {
            (f64::NAN, f64::NAN)
        };
        all_timed_lines.push(TimedLine {
            is_metadata: true,
            is_lyrics_line: false,
            start_time_ms: m_start,
            end_time_ms: m_end,
            text: String::new(),
            ..Default::default()
        });
    }

    for (i, line) in all_timed_lines.iter_mut().enumerate() {
        line.id = format!("line-{i}");
        line.index = i;
    }

    AssembledLyrics {
        lines: all_timed_lines,
        is_dual_side: side_res.is_dual_side,
        is_mixed_direction: has_rtl && has_ltr,
        is_word_by_word,
    }
}

pub fn from_parsed_lyrics(parsed: &ParsedLyrics, word_by_word_enabled: bool) -> AssembledLyrics {
    let mut raw_lines = Vec::with_capacity(parsed.lines.len());
    for line in &parsed.lines {
        let start_sec = line.begin_ms as f64 / 1000.0;
        let end_sec = line.end_ms as f64 / 1000.0;
        let duration_sec = (end_sec - start_sec).max(0.0);
        let mut syllabus = Vec::new();
        for w in &line.words {
            let mut text = w.content.clone();
            if w.has_trailing_whitespace {
                text.push(' ');
            }
            syllabus.push(RawSyllable {
                text,
                romanized_text: None,
                time: w.begin_ms as f64,
                duration: w.end_ms.saturating_sub(w.begin_ms) as f64,
                is_background: false,
                is_line_ending: None,
                parts: None,
            });
        }
        if let Some(bg) = &line.bg {
            for bgw in &bg.words {
                let mut text = bgw.content.clone();
                if bgw.has_trailing_whitespace {
                    text.push(' ');
                }
                syllabus.push(RawSyllable {
                    text,
                    romanized_text: None,
                    time: bgw.begin_ms as f64,
                    duration: bgw.end_ms.saturating_sub(bgw.begin_ms) as f64,
                    is_background: true,
                    is_line_ending: None,
                    parts: None,
                });
            }
        }
        let mut translit_syllabus = Vec::new();
        for tw in &line.transliteration {
            let mut text = tw.content.clone();
            if tw.has_trailing_whitespace {
                text.push(' ');
            }
            translit_syllabus.push(RawSyllable {
                text,
                romanized_text: None,
                time: tw.begin_ms as f64,
                duration: tw.end_ms.saturating_sub(tw.begin_ms) as f64,
                is_background: false,
                is_line_ending: None,
                parts: None,
            });
        }
        if let Some(bg) = &line.bg {
            for bgtw in &bg.transliteration {
                let mut text = bgtw.content.clone();
                if bgtw.has_trailing_whitespace {
                    text.push(' ');
                }
                translit_syllabus.push(RawSyllable {
                    text,
                    romanized_text: None,
                    time: bgtw.begin_ms as f64,
                    duration: bgtw.end_ms.saturating_sub(bgtw.begin_ms) as f64,
                    is_background: true,
                    is_line_ending: None,
                    parts: None,
                });
            }
        }
        raw_lines.push(RawLyricLine {
            time: start_sec,
            duration: duration_sec,
            text: line.content.clone(),
            syllabus,
            singer: if line.agent.is_empty() {
                None
            } else {
                Some(line.agent.clone())
            },
            translated_text: line.translation.clone(),
            romanized_text: line.transliteration_text.clone(),
            translit_syllabus,
            bg_translated_text: line.bg.as_ref().and_then(|b| b.translation.clone()),
            bg_romanized_text: line
                .bg
                .as_ref()
                .and_then(|b| b.transliteration_text.clone()),
        });
    }
    let agents: HashMap<String, AgentInfo> = parsed
        .agent_types
        .iter()
        .map(|(k, v)| {
            (
                k.clone(),
                AgentInfo {
                    agent_type: v.clone(),
                },
            )
        })
        .collect();
    let is_wbw = parsed.timing == crate::LyricsTiming::Word && word_by_word_enabled;
    assemble_timed_lines(&raw_lines, &agents, is_wbw)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LargerTextMode {
    #[default]
    Lyrics,
    Romanization,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullAssembleOptions {
    pub bkg_overlap: bool,
    pub hide_phonetic_dup: bool,
    pub lightweight: bool,
    pub larger_text_mode: LargerTextMode,
}

impl Default for FullAssembleOptions {
    fn default() -> Self {
        Self {
            bkg_overlap: true,
            hide_phonetic_dup: false,
            lightweight: false,
            larger_text_mode: LargerTextMode::Lyrics,
        }
    }
}

pub fn get_data_text<'a>(
    base_text: &'a str,
    romanized_text: Option<&'a str>,
    larger_text_mode: LargerTextMode,
    is_original: bool,
) -> &'a str {
    let rom = romanized_text.filter(|r| !r.is_empty());
    match (larger_text_mode, is_original) {
        (LargerTextMode::Romanization, true) => rom.unwrap_or(base_text),
        (LargerTextMode::Romanization, false) => base_text,
        (LargerTextMode::Lyrics, true) => base_text,
        (LargerTextMode::Lyrics, false) => rom.unwrap_or(base_text),
    }
}

pub fn assemble_timed_lines_full(
    raw_lines: &[RawLyricLine],
    agents: &HashMap<String, AgentInfo>,
    is_word_by_word: bool,
    opts: &FullAssembleOptions,
) -> AssembledLyrics {
    let base_opts = AssembleOptions {
        bkg_overlap: opts.bkg_overlap,
        hide_phonetic_dup: opts.hide_phonetic_dup,
    };
    if !opts.lightweight && opts.larger_text_mode == LargerTextMode::Lyrics {
        return assemble_timed_lines_with_options(raw_lines, agents, is_word_by_word, &base_opts);
    }

    let effective_lines: Vec<RawLyricLine> = if opts.larger_text_mode
        == LargerTextMode::Romanization
    {
        raw_lines
            .iter()
            .map(|l| {
                let mut cloned = l.clone();
                if let Some(ref rom) = l.romanized_text
                    && !rom.is_empty()
                    && rom.trim() != l.text.trim()
                {
                    cloned.text = rom.clone();
                    cloned.romanized_text = Some(l.text.clone());
                }
                let orig_bg_joined: String = l
                    .syllabus
                    .iter()
                    .filter(|s| s.is_background)
                    .map(|s| strip_parens(&s.text))
                    .collect();
                if let Some(ref bg_rom) = l.bg_romanized_text
                    && !bg_rom.is_empty()
                    && !orig_bg_joined.trim().is_empty()
                    && bg_rom.trim() != orig_bg_joined.trim()
                {
                    cloned.bg_romanized_text = Some(orig_bg_joined.trim().to_string());
                }
                if !cloned.translit_syllabus.is_empty()
                    && cloned.syllabus.iter().all(|s| s.romanized_text.is_none())
                {
                    if cloned.translit_syllabus.len() == cloned.syllabus.len() {
                        for (s, tw) in cloned
                            .syllabus
                            .iter_mut()
                            .zip(cloned.translit_syllabus.iter())
                        {
                            if !tw.text.is_empty() {
                                s.romanized_text = Some(tw.text.clone());
                            }
                        }
                        cloned.translit_syllabus.clear();
                    } else {
                        let fg_idx: Vec<usize> = cloned
                            .syllabus
                            .iter()
                            .enumerate()
                            .filter(|(_, s)| !s.is_background)
                            .map(|(i, _)| i)
                            .collect();
                        let tr_fg: Vec<&RawSyllable> = cloned
                            .translit_syllabus
                            .iter()
                            .filter(|s| !s.is_background)
                            .collect();
                        let fg_exact = !fg_idx.is_empty() && tr_fg.len() == fg_idx.len();
                        if fg_exact {
                            for (ti, &si) in fg_idx.iter().enumerate() {
                                if !tr_fg[ti].text.is_empty() {
                                    cloned.syllabus[si].romanized_text =
                                        Some(tr_fg[ti].text.clone());
                                }
                            }
                        }
                        let bg_idx: Vec<usize> = cloned
                            .syllabus
                            .iter()
                            .enumerate()
                            .filter(|(_, s)| s.is_background)
                            .map(|(i, _)| i)
                            .collect();
                        let tr_bg: Vec<&RawSyllable> = cloned
                            .translit_syllabus
                            .iter()
                            .filter(|s| s.is_background)
                            .collect();
                        let bg_exact = !bg_idx.is_empty() && tr_bg.len() == bg_idx.len();
                        if bg_exact {
                            for (ti, &si) in bg_idx.iter().enumerate() {
                                if !tr_bg[ti].text.is_empty() {
                                    cloned.syllabus[si].romanized_text =
                                        Some(tr_bg[ti].text.clone());
                                }
                            }
                        }
                        if (!fg_exact && !fg_idx.is_empty() && !tr_fg.is_empty())
                            || (!bg_exact && !bg_idx.is_empty() && !tr_bg.is_empty())
                        {
                            let mut assigned: Vec<String> =
                                vec![String::new(); cloned.syllabus.len()];
                            for tw in &cloned.translit_syllabus {
                                if tw.text.is_empty()
                                    || (!tw.is_background && fg_exact)
                                    || (tw.is_background && bg_exact)
                                {
                                    continue;
                                }
                                let ts_start = tw.time;
                                let ts_end = ts_start + tw.duration.max(1.0);
                                let ts_mid = 0.5 * (ts_start + ts_end);
                                let mut best_idx: Option<usize> = None;
                                let mut best_overlap = -1.0_f64;
                                let mut best_start_diff = f64::INFINITY;
                                let mut best_mid_diff = f64::INFINITY;
                                for (i, s) in cloned.syllabus.iter().enumerate() {
                                    if s.is_background != tw.is_background {
                                        continue;
                                    }
                                    let s_start = s.time;
                                    let s_end = s_start + s.duration.max(1.0);
                                    let overlap = ts_end.min(s_end) - ts_start.max(s_start);
                                    let start_diff = (s_start - ts_start).abs();
                                    let mid_diff = (0.5 * (s_start + s_end) - ts_mid).abs();
                                    let is_better = if overlap > best_overlap + 1e-6 {
                                        true
                                    } else if (overlap - best_overlap).abs() <= 1e-6 {
                                        if start_diff + 1e-6 < best_start_diff {
                                            true
                                        } else if (start_diff - best_start_diff).abs() <= 1e-6 {
                                            mid_diff < best_mid_diff
                                        } else {
                                            false
                                        }
                                    } else {
                                        false
                                    };
                                    if is_better {
                                        best_overlap = overlap;
                                        best_start_diff = start_diff;
                                        best_mid_diff = mid_diff;
                                        best_idx = Some(i);
                                    }
                                }
                                if let Some(idx) = best_idx {
                                    assigned[idx].push_str(&tw.text);
                                }
                            }
                            for (i, text) in assigned.into_iter().enumerate() {
                                if cloned.syllabus[i].romanized_text.is_none() && !text.is_empty() {
                                    cloned.syllabus[i].romanized_text = Some(text);
                                }
                            }
                        }
                        cloned.translit_syllabus.clear();
                    }
                }
                for s in &mut cloned.syllabus {
                    if let Some(ref rom) = s.romanized_text
                        && !rom.is_empty()
                        && rom.trim() != s.text.trim()
                    {
                        let orig = s.text.clone();
                        s.text = rom.clone();
                        s.romanized_text = Some(orig);
                    }
                }
                cloned
            })
            .collect()
    } else {
        raw_lines.to_vec()
    };

    let mut assembled =
        assemble_timed_lines_with_options(&effective_lines, agents, is_word_by_word, &base_opts);
    if opts.lightweight {
        for line in &mut assembled.lines {
            for wg in &mut line.word_groups {
                wg.is_growable = false;
                wg.total_non_space_chars = 0;
            }
            for syl in &mut line.syllables {
                syl.is_growable = false;
                syl.graphemes.clear();
                syl.char_index_offset = 0;
                syl.word_total_chars = 0;
            }
        }
    }
    assembled
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhysicsPreHighlight {
    pub delay_ms: f64,
    pub duration_ms: f64,
}

pub fn calculate_physics_pre_highlight_delay(
    text_width_px: f64,
    current_duration_ms: f64,
    gradient_distance_px: f64,
) -> PhysicsPreHighlight {
    if text_width_px <= 0.1 || current_duration_ms <= 0.0 {
        return PhysicsPreHighlight {
            delay_ms: 0.0,
            duration_ms: 0.0,
        };
    }
    let velocity_px_per_ms = text_width_px / current_duration_ms;
    let gradient_duration_ms = gradient_distance_px / velocity_px_per_ms;
    PhysicsPreHighlight {
        delay_ms: current_duration_ms - gradient_duration_ms,
        duration_ms: gradient_duration_ms,
    }
}

pub fn render_plain_lyrics(lines: &[(String, Option<usize>)]) -> String {
    let mut full_text = String::new();
    let mut current_song_part_index: usize = 0;
    for (text, part_idx) in lines {
        let p_idx = part_idx.unwrap_or(0);
        if p_idx != current_song_part_index && !full_text.is_empty() {
            full_text.push('\n');
        }
        if text.trim().is_empty() {
            full_text.push('\n');
        } else {
            full_text.push_str(text);
            full_text.push('\n');
        }
        if let Some(p) = part_idx
            && *p != 0
        {
            current_song_part_index = *p;
        }
    }
    full_text
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderedLyricsState {
    pub song_key: String,
    pub provider: String,
    pub is_word_by_word_mode: bool,
    pub larger_text_mode: LargerTextMode,
    pub lightweight: bool,
    pub bkg_overlap: bool,
    pub hide_phonetic_dup: bool,
    pub target_script: String,
    pub main_used_roman: bool,
    pub main_used_replacement: bool,
}

pub fn can_update_in_place(
    prev_state: &RenderedLyricsState,
    next_state: &RenderedLyricsState,
    prev_lines: &[TimedLine],
    next_raw_lines: &[RawLyricLine],
) -> bool {
    if prev_lines.is_empty() || prev_lines.len() != next_raw_lines.len() {
        return false;
    }
    if prev_state != next_state {
        return false;
    }
    for (dom_line, raw_line) in prev_lines.iter().zip(next_raw_lines.iter()) {
        let start_ms = raw_line.time * 1000.0;
        let end_ms = (raw_line.time + raw_line.duration) * 1000.0;
        if !dom_line.start_time_ms.is_finite()
            || !dom_line.end_time_ms.is_finite()
            || !start_ms.is_finite()
            || !end_ms.is_finite()
            || (dom_line.start_time_ms - start_ms).abs() > 1.0
            || (dom_line.end_time_ms - end_ms).abs() > 1.0
        {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::youly::sweep::{
        SweepWord, build_row_sweep_timeline, build_target_mask_frames, eval_mask_x_px,
        flatten_segments,
    };

    #[test]
    fn build_word_segments_three_part_rtl_order_and_is_background() {
        let mk_part = |text: &str, time: f64, duration: f64| RawSyllable {
            text: text.to_string(),
            romanized_text: None,
            time,
            duration,
            is_background: false,
            is_line_ending: None,
            parts: None,
        };
        let parts = vec![
            mk_part("ال", 1000.0, 200.0),
            mk_part("سلا", 1200.0, 300.0),
            mk_part("ما", 1500.0, 250.0),
        ];
        let segs = build_word_segments(Some(&parts), "السلاما", false).expect("3 segments");
        assert_eq!(segs.len(), 3);
        assert!((segs[0].frac - 16.0 / 56.0).abs() < 1e-6);
        assert!((segs[1].frac - 24.0 / 56.0).abs() < 1e-6);
        assert!((segs[2].frac - 16.0 / 56.0).abs() < 1e-6);
        assert_eq!(segs[0].start_time, 1000.0);
        assert_eq!(segs[0].end_time, 1200.0);
        assert_eq!(segs[1].start_time, 1200.0);
        assert_eq!(segs[1].end_time, 1500.0);
        assert_eq!(segs[2].start_time, 1500.0);
        assert_eq!(segs[2].end_time, 1750.0);

        let bg_parts = vec![
            mk_part("(ال", 1000.0, 200.0),
            mk_part("سلا", 1200.0, 300.0),
            mk_part("ما)", 1500.0, 250.0),
        ];
        let bg_segs = build_word_segments(Some(&bg_parts), "السلاما", true).expect("3 bg segments");
        assert_eq!(bg_segs[0].text.as_deref(), Some("ال"));
        assert_eq!(bg_segs[2].text.as_deref(), Some("ما"));
        assert!((bg_segs[0].frac - 16.0 / 56.0).abs() < 1e-6);

        let word = SweepWord {
            word: "السلاما".into(),
            start_time: 1000.0,
            end_time: 1750.0,
            width: 56.0,
            span_width: Some(56.0),
            row_x: Some(0.0),
            padding: 0.0,
            gap_after: 0.0,
            is_sub_syllable: Some(false),
            is_internal_segment: false,
            is_standalone_syl: Some(true),
            word_char_len: Some(7),
            syl_char_len: Some(7),
            is_split_script: Some(false),
            has_wider_wrap: false,
            is_pronunciation: false,
            segments: Some(segs),
            word_idx: 0,
        };
        let pieces = flatten_segments(std::slice::from_ref(&word));
        assert!((pieces[0].row_x.unwrap() - 0.0).abs() < 1e-6);
        assert!((pieces[1].row_x.unwrap() - 16.0).abs() < 1e-6);
        assert!((pieces[2].row_x.unwrap() - 40.0).abs() < 1e-6);

        let tl = build_row_sweep_timeline(&[word], 20.0, 1000.0, 750.0, 56.0, f64::INFINITY);
        let frames = build_target_mask_frames(&tl, 56.0, 0.0, 0.0, 20.0, true);
        assert!((eval_mask_x_px(&frames, 0.0) - 0.0).abs() < 1e-6);
        assert!((eval_mask_x_px(&frames, 200.0 / 750.0) - (-16.0)).abs() < 0.05);
        assert!((eval_mask_x_px(&frames, 500.0 / 750.0) - (-40.0)).abs() < 0.05);
        assert!((eval_mask_x_px(&frames, 1.0) - (-76.0)).abs() < 0.05);
    }

    #[test]
    fn translit_overlap_fallback_prefers_tighter_start_when_previous_syllable_overlaps() {
        let mk_syl = |text: &str, time: f64, duration: f64| RawSyllable {
            text: text.to_string(),
            time,
            duration,
            is_background: false,
            romanized_text: None,
            is_line_ending: None,
            parts: None,
        };
        // Preceding phrase-end syllable "右手" has a held end timestamp (1000..2500)
        // enclosing the next syllable "一个" (1600..2100).
        // Transliteration has 3 items ("you ", "shou ", "yi ge") vs 2 merged syllables so it hits
        // the time-overlap fallback. Both syllables have identical 500ms raw overlap with "yi ge".
        let raw_syllables = vec![
            mk_syl("右手", 1000.0, 1500.0),
            mk_syl("一个", 1600.0, 500.0),
        ];
        let raw_translit = vec![
            mk_syl("you ", 1000.0, 250.0),
            mk_syl("shou ", 1250.0, 250.0),
            mk_syl("yi ge", 1600.0, 500.0),
        ];
        let built = build_word_groups_and_syllables(
            &raw_syllables,
            &raw_translit,
            &AssembleOptions::default(),
            false,
        );
        let romans: Vec<Option<&str>> = built
            .syllables
            .iter()
            .map(|s| s.romanized_text.as_deref())
            .collect();
        assert_eq!(romans, vec![Some("you shou "), None, Some("yi ge"), None]);
    }

    #[test]
    fn background_vocal_inline_and_rtl_romanization_and_swap() {
        let mk_syl = |text: &str, time: f64, duration: f64, is_bg: bool| RawSyllable {
            text: text.to_string(),
            time,
            duration,
            is_background: is_bg,
            romanized_text: None,
            is_line_ending: None,
            parts: None,
        };
        // 1. Non-RTL CJK with background vocal inline romanization
        let line = RawLyricLine {
            time: 1.0,
            duration: 3.0,
            text: "愛してる".into(),
            syllabus: vec![
                mk_syl("愛", 1000.0, 500.0, false),
                mk_syl("してる", 1500.0, 500.0, false),
                mk_syl("(ずっと)", 2000.0, 1000.0, true),
            ],
            singer: None,
            translated_text: None,
            romanized_text: Some("aishiteru".into()),
            translit_syllabus: vec![
                mk_syl("ai", 1000.0, 500.0, false),
                mk_syl("shiteru", 1500.0, 500.0, false),
                mk_syl("(zutto)", 2000.0, 1000.0, true),
            ],
            bg_translated_text: None,
            bg_romanized_text: Some("zutto".into()),
        };
        let assembled = assemble_timed_lines_full(
            std::slice::from_ref(&line),
            &HashMap::new(),
            true,
            &FullAssembleOptions::default(),
        );
        let tl = &assembled.lines[0];
        let bg_syls: Vec<&TimedSyllable> =
            tl.syllables.iter().filter(|s| s.is_background).collect();
        assert!(!bg_syls.is_empty());
        assert_eq!(bg_syls[0].romanized_text.as_deref(), Some("zutto"));

        // 2. LargerTextMode::Romanization swaps both main and bg syllables
        let swapped = assemble_timed_lines_full(
            std::slice::from_ref(&line),
            &HashMap::new(),
            true,
            &FullAssembleOptions {
                larger_text_mode: LargerTextMode::Romanization,
                ..Default::default()
            },
        );
        let stl = &swapped.lines[0];
        let sbg: Vec<&TimedSyllable> = stl.syllables.iter().filter(|s| s.is_background).collect();
        assert_eq!(sbg[0].text, "zutto");
        assert_eq!(sbg[0].romanized_text.as_deref(), Some("ずっと"));
        assert_eq!(stl.bg_romanized_text.as_deref(), Some("ずっと"));

        // 3. RTL line preserves background translit_syllables
        let rtl_built = build_word_groups_and_syllables(
            &[
                mk_syl("سلام", 1000.0, 500.0, false),
                mk_syl("(يا حبيبي)", 1500.0, 500.0, true),
            ],
            &[
                mk_syl("salam", 1000.0, 500.0, false),
                mk_syl("(ya habibi)", 1500.0, 500.0, true),
            ],
            &AssembleOptions::default(),
            false,
        );
        let bg_tr: Vec<&TimedSyllable> = rtl_built
            .translit_syllables
            .iter()
            .filter(|s| s.is_background)
            .collect();
        assert_eq!(bg_tr.len(), 1);
        assert_eq!(bg_tr[0].text, "ya habibi");
    }
}
