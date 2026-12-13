use serde::{Deserialize, Serialize};

use super::constants::{
    CSS_BG_INACTIVE_SCALE, CSS_BG_SLIDE_Y_EM, CSS_BG_VOCAL_OPACITY, CSS_BLUR_AMOUNT_EM,
    CSS_BLUR_AMOUNT_NEAR_EM, CSS_BORDER_RADIUS_BASE_EM, CSS_FONT_SIZE_BASE_PX,
    CSS_FONT_SIZE_SUBTEXT_EM, CSS_GAP_DOT_MARGIN_EM, CSS_GAP_DOT_SIZE_EM, CSS_LYRICS_ELEVATION_EM,
    CSS_MASK_DIM_ALPHA, CSS_PADDING_BASE_EM, CSS_PADDING_GAP_EM, CSS_PADDING_LINE_PX,
    CSS_SWEEP_GRADIENT_WIDTH_EM, EMPHASIS_LIFT_EM, EMPHASIS_SCALE_GAIN, EMPHASIS_SPREAD_EM,
};
use super::model::SingerSide;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PhysicalAlign {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextDirection {
    Ltr,
    Rtl,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContainerStyleFlags {
    pub dual_side_lyrics: bool,
    pub mixed_direction_lyrics: bool,
    pub blur_inactive_enabled: bool,
    pub user_scrolling: bool,
    pub relax_scroll: bool,
    pub lightweight_mode: bool,
    pub line_by_line_mode: bool,
    pub plain_text_mode: bool,
    pub hide_offscreen: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineStyleFlags {
    pub singer_side: SingerSide,
    pub is_rtl: bool,
    pub is_gap: bool,
    pub is_gap_open: bool,
    pub is_active: bool,
    pub is_metadata: bool,
    pub is_viewport_hidden: bool,
    pub is_post_active: bool,
    pub is_next_active: bool,
    pub is_activest: bool,
    pub bg_on_top: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeInsetsPx {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedLineStyle {
    pub font_size_px: f64,
    pub direction: TextDirection,
    pub main_align: PhysicalAlign,
    pub translation_align_ltr: PhysicalAlign,
    pub translation_align_rtl: PhysicalAlign,
    pub romanization_align_ltr: PhysicalAlign,
    pub romanization_align_rtl: PhysicalAlign,
    pub line_padding_px: EdgeInsetsPx,
    pub dual_side_gutter_left_px: f64,
    pub dual_side_gutter_right_px: f64,
    pub hover_inset_left_px: f64,
    pub hover_inset_right_px: f64,
    pub hover_border_radius_px: f64,
    pub hover_bg_alpha: f64,
    pub line_container_origin_x: f64,
    pub main_vocal_origin_x: f64,
    pub bg_vocal_origin_x: f64,
    pub container_scale: f64,
    pub line_opacity: f64,
    pub blur_radius_px: f64,
    pub bg_vocal_opacity: f64,
    pub bg_vocal_scale: f64,
    pub bg_vocal_slide_y_px: f64,
    pub bg_wrap_padding_top_px: f64,
    pub bg_wrap_padding_bottom_px: f64,
    pub gap_height_px: f64,
    pub syllable_paint_bleed_px: EdgeInsetsPx,
    pub char_paint_bleed_px: EdgeInsetsPx,
    pub line_unclipped_bleed_px: EdgeInsetsPx,
    pub offscreen_hidden: bool,
}

pub fn compute_unclipped_paint_bleed(
    font_size_px: f64,
) -> (EdgeInsetsPx, EdgeInsetsPx, EdgeInsetsPx) {
    let syl_bleed = EdgeInsetsPx {
        top: 0.5 * font_size_px,
        right: 0.25 * font_size_px,
        bottom: 0.5 * font_size_px,
        left: 0.25 * font_size_px,
    };
    let char_bleed = EdgeInsetsPx {
        top: 0.5 * font_size_px,
        right: 0.1 * font_size_px,
        bottom: 0.5 * font_size_px,
        left: 0.1 * font_size_px,
    };
    let extra_lift_px = (CSS_LYRICS_ELEVATION_EM.abs() + EMPHASIS_LIFT_EM + 0.2) * font_size_px;
    let extra_spread_px = (EMPHASIS_SPREAD_EM + EMPHASIS_SCALE_GAIN * 0.5 + 0.25) * font_size_px;
    let line_bleed = EdgeInsetsPx {
        top: (syl_bleed.top + extra_lift_px).ceil(),
        right: (syl_bleed.right + extra_spread_px).ceil(),
        bottom: (syl_bleed.bottom + extra_lift_px).ceil(),
        left: (syl_bleed.left + extra_spread_px).ceil(),
    };
    (syl_bleed, char_bleed, line_bleed)
}

pub fn resolve_translation_align(
    container: &ContainerStyleFlags,
    line: &LineStyleFlags,
    translation_is_rtl: bool,
) -> PhysicalAlign {
    let is_right_singer = line.singer_side == SingerSide::SingerRight;
    let is_left_singer = !is_right_singer;

    if container.mixed_direction_lyrics && container.dual_side_lyrics {
        return if is_right_singer {
            PhysicalAlign::Right
        } else {
            PhysicalAlign::Left
        };
    }

    if translation_is_rtl {
        return PhysicalAlign::Right;
    }

    if line.is_rtl {
        if is_right_singer {
            PhysicalAlign::Left
        } else {
            PhysicalAlign::Right
        }
    } else {
        if is_right_singer && !is_left_singer {
            PhysicalAlign::Right
        } else {
            PhysicalAlign::Left
        }
    }
}

pub fn resolve_romanization_align(
    container: &ContainerStyleFlags,
    line: &LineStyleFlags,
    romanization_is_rtl: bool,
) -> PhysicalAlign {
    let is_right_singer = line.singer_side == SingerSide::SingerRight;

    if container.dual_side_lyrics && line.is_rtl {
        if container.mixed_direction_lyrics {
            return if is_right_singer {
                if romanization_is_rtl {
                    PhysicalAlign::Left
                } else {
                    PhysicalAlign::Right
                }
            } else if romanization_is_rtl {
                PhysicalAlign::Right
            } else {
                PhysicalAlign::Left
            };
        } else {
            return if is_right_singer {
                if romanization_is_rtl {
                    PhysicalAlign::Right
                } else {
                    PhysicalAlign::Left
                }
            } else if romanization_is_rtl {
                PhysicalAlign::Left
            } else {
                PhysicalAlign::Right
            };
        }
    }

    if romanization_is_rtl {
        return PhysicalAlign::Right;
    }

    if line.is_rtl {
        if is_right_singer {
            PhysicalAlign::Left
        } else {
            PhysicalAlign::Right
        }
    } else if is_right_singer {
        PhysicalAlign::Right
    } else {
        PhysicalAlign::Left
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RomanizationStyle {
    pub font_size_px: f64,
    pub padding_top_px: f64,
    pub opacity: f64,
    pub direction: TextDirection,
    pub align: PhysicalAlign,
    pub ruby_line_height_em: f64,
    pub ruby_font_size_px: f64,
    pub subrow_padding_top_px: f64,
    pub subrow_padding_bottom_px: f64,
    pub subrow_line_height_em: f64,
}

pub fn resolve_romanization_style(
    container: &ContainerStyleFlags,
    line: &LineStyleFlags,
    font_size_px: f64,
    romanization_is_rtl: bool,
) -> RomanizationStyle {
    let fs = if font_size_px > 0.0 {
        font_size_px
    } else {
        CSS_FONT_SIZE_BASE_PX
    };
    let subtext_fs = CSS_FONT_SIZE_SUBTEXT_EM * fs;
    let opacity = if container.line_by_line_mode && !line.is_gap {
        if line.is_active { 1.0 } else { 0.6 }
    } else {
        0.8
    };
    RomanizationStyle {
        font_size_px: subtext_fs,
        padding_top_px: 0.2 * fs,
        opacity,
        direction: if romanization_is_rtl {
            TextDirection::Rtl
        } else {
            TextDirection::Ltr
        },
        align: resolve_romanization_align(container, line, romanization_is_rtl),
        ruby_line_height_em: 1.5,
        ruby_font_size_px: subtext_fs,
        subrow_padding_top_px: 0.1 * subtext_fs,
        subrow_padding_bottom_px: 0.25 * subtext_fs,
        subrow_line_height_em: 1.3,
    }
}

pub fn resolve_line_style(
    container: &ContainerStyleFlags,
    line: &LineStyleFlags,
    container_width_px: f64,
    font_size_px: f64,
) -> ResolvedLineStyle {
    let fs = if font_size_px > 0.0 {
        font_size_px
    } else {
        CSS_FONT_SIZE_BASE_PX
    };
    let is_right_singer = line.singer_side == SingerSide::SingerRight;
    let is_left_singer = !is_right_singer;
    let direction = if line.is_rtl {
        TextDirection::Rtl
    } else {
        TextDirection::Ltr
    };

    let main_align =
        if container.mixed_direction_lyrics && container.dual_side_lyrics && line.is_rtl {
            if is_right_singer {
                PhysicalAlign::Right
            } else {
                PhysicalAlign::Left
            }
        } else if line.is_rtl {
            if is_right_singer {
                PhysicalAlign::Left
            } else {
                PhysicalAlign::Right
            }
        } else if is_right_singer {
            PhysicalAlign::Right
        } else {
            PhysicalAlign::Left
        };

    let gutter_20 = (container_width_px * 0.20).max(0.0);
    let mut dual_left = 0.0;
    let mut dual_right = 0.0;
    if container.dual_side_lyrics {
        if !line.is_rtl && is_left_singer {
            dual_right = gutter_20;
        } else if !line.is_rtl && is_right_singer {
            dual_left = gutter_20;
        } else if line.is_rtl && container.mixed_direction_lyrics {
            if is_left_singer {
                dual_right = gutter_20;
            } else {
                dual_left = gutter_20;
            }
        } else if line.is_rtl && !container.mixed_direction_lyrics {
            if is_right_singer {
                dual_right = gutter_20;
            } else {
                dual_left = gutter_20;
            }
        }
    }

    let base_pad = CSS_PADDING_LINE_PX;
    let line_padding_px = if line.is_gap {
        let gap_pad_h = CSS_PADDING_GAP_EM * fs;
        EdgeInsetsPx {
            top: 0.0,
            right: gap_pad_h,
            bottom: 0.0,
            left: gap_pad_h,
        }
    } else {
        EdgeInsetsPx {
            top: base_pad,
            right: if dual_right > 0.0 {
                dual_right
            } else {
                base_pad
            },
            bottom: base_pad,
            left: if dual_left > 0.0 { dual_left } else { base_pad },
        }
    };

    let hover_inset_left_px = if dual_left > base_pad {
        dual_left - base_pad
    } else {
        0.0
    };
    let hover_inset_right_px = if dual_right > base_pad {
        dual_right - base_pad
    } else {
        0.0
    };

    let origin_is_right = (is_right_singer && !line.is_rtl)
        || (line.is_rtl
            && !is_right_singer
            && !(container.mixed_direction_lyrics && container.dual_side_lyrics))
        || (container.mixed_direction_lyrics
            && container.dual_side_lyrics
            && line.is_rtl
            && is_right_singer);

    let line_container_origin_x = if origin_is_right { 1.0 } else { 0.0 };
    let main_vocal_origin_x = if origin_is_right { 0.95 } else { 0.05 };
    let bg_vocal_origin_x = if origin_is_right { 1.0 } else { 0.0 };

    let container_scale = if line.is_gap {
        1.0
    } else if line.is_active {
        1.001
    } else if container.relax_scroll {
        1.0
    } else {
        0.93
    };

    let line_opacity = if line.is_gap {
        if line.is_active { 1.0 } else { 0.0 }
    } else if line.is_active {
        1.0
    } else {
        0.8
    };

    let blur_radius_px = if !container.blur_inactive_enabled
        || container.user_scrolling
        || line.is_gap
        || line.is_active
        || (container.plain_text_mode && line.is_metadata)
    {
        0.0
    } else if line.is_metadata {
        if line.is_activest {
            0.0
        } else {
            CSS_BLUR_AMOUNT_EM * fs
        }
    } else if line.is_post_active || line.is_next_active || line.is_activest {
        CSS_BLUR_AMOUNT_NEAR_EM * fs
    } else {
        CSS_BLUR_AMOUNT_EM * fs
    };

    let subtext_fs = CSS_FONT_SIZE_SUBTEXT_EM * fs;
    let bg_vocal_opacity = if line.is_active {
        CSS_BG_VOCAL_OPACITY
    } else {
        0.0
    };
    let bg_vocal_scale = if line.is_active {
        1.0
    } else {
        CSS_BG_INACTIVE_SCALE
    };
    let bg_vocal_slide_y_px = if line.is_active {
        0.0
    } else if line.bg_on_top {
        -CSS_BG_SLIDE_Y_EM * subtext_fs
    } else {
        CSS_BG_SLIDE_Y_EM * subtext_fs
    };
    let (bg_wrap_padding_top_px, bg_wrap_padding_bottom_px) = if line.bg_on_top {
        (0.0, 0.6 * subtext_fs)
    } else {
        (0.6 * subtext_fs, 0.0)
    };

    let gap_height_px = if line.is_gap && line.is_gap_open {
        (1.0 + 2.0 * CSS_PADDING_GAP_EM) * fs
    } else {
        0.0
    };

    let (syllable_paint_bleed_px, char_paint_bleed_px, line_unclipped_bleed_px) =
        compute_unclipped_paint_bleed(fs);

    ResolvedLineStyle {
        font_size_px: fs,
        direction,
        main_align,
        translation_align_ltr: resolve_translation_align(container, line, false),
        translation_align_rtl: resolve_translation_align(container, line, true),
        romanization_align_ltr: resolve_romanization_align(container, line, false),
        romanization_align_rtl: resolve_romanization_align(container, line, true),
        line_padding_px,
        dual_side_gutter_left_px: dual_left,
        dual_side_gutter_right_px: dual_right,
        hover_inset_left_px,
        hover_inset_right_px,
        hover_border_radius_px: CSS_BORDER_RADIUS_BASE_EM * fs,
        hover_bg_alpha: 0x21 as f64 / 255.0,
        line_container_origin_x,
        main_vocal_origin_x,
        bg_vocal_origin_x,
        container_scale,
        line_opacity,
        blur_radius_px,
        bg_vocal_opacity,
        bg_vocal_scale,
        bg_vocal_slide_y_px,
        bg_wrap_padding_top_px,
        bg_wrap_padding_bottom_px,
        gap_height_px,
        syllable_paint_bleed_px,
        char_paint_bleed_px,
        line_unclipped_bleed_px,
        offscreen_hidden: container.hide_offscreen && line.is_viewport_hidden,
    }
}

pub fn compute_gap_dots_origin_x(
    container: &ContainerStyleFlags,
    line: &LineStyleFlags,
    container_width_px: f64,
    font_size_px: f64,
) -> f64 {
    let dots_center = 1.5 * (CSS_GAP_DOT_SIZE_EM + 2.0 * CSS_GAP_DOT_MARGIN_EM) * font_size_px;
    let is_right = line.singer_side == SingerSide::SingerRight;
    let from_right = (is_right && !line.is_rtl)
        || (line.is_rtl
            && !is_right
            && !(container.mixed_direction_lyrics && container.dual_side_lyrics))
        || (container.mixed_direction_lyrics
            && container.dual_side_lyrics
            && line.is_rtl
            && is_right);
    if from_right {
        (container_width_px - dots_center).max(0.0)
    } else {
        dots_center
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WrapWordInput {
    pub id: usize,
    pub visible_width_px: f64,
    pub trailing_space_width_px: f64,
    pub height_px: f64,
    pub allow_break: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacedWrapWord {
    pub id: usize,
    pub row_index: usize,
    pub x_px: f64,
    pub y_px: f64,
    pub visible_width_px: f64,
    pub effective_trailing_space_px: f64,
    pub height_px: f64,
    pub is_row_end: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WrappedVisualRow {
    pub row_index: usize,
    pub y_px: f64,
    pub row_height_px: f64,
    pub used_width_px: f64,
    pub start_x_px: f64,
    pub words: Vec<PlacedWrapWord>,
}

pub fn wrap_line_words_css(
    words: &[WrapWordInput],
    max_width_px: f64,
    align: PhysicalAlign,
    line_gap_px: f64,
) -> Vec<WrappedVisualRow> {
    if words.is_empty() {
        return Vec::new();
    }

    let limit = if max_width_px > 0.0 {
        max_width_px
    } else {
        f64::INFINITY
    };

    let mut raw_rows: Vec<Vec<&WrapWordInput>> = Vec::new();
    let mut cur_row: Vec<&WrapWordInput> = Vec::new();
    let mut cur_x = 0.0_f64;

    for w in words {
        if !cur_row.is_empty() && (cur_x + w.visible_width_px) > limit + 0.01 {
            raw_rows.push(std::mem::take(&mut cur_row));
            cur_x = 0.0;
        }
        cur_row.push(w);
        cur_x += w.visible_width_px + w.trailing_space_width_px;
    }
    if !cur_row.is_empty() {
        raw_rows.push(cur_row);
    }

    let mut out = Vec::with_capacity(raw_rows.len());
    let mut cur_y = 0.0_f64;

    for (row_idx, row) in raw_rows.into_iter().enumerate() {
        let len = row.len();
        let mut used_width = 0.0_f64;
        let mut row_height = 0.0_f64;
        for (i, w) in row.iter().enumerate() {
            let is_last = i + 1 == len;
            let eff_space = if is_last {
                0.0
            } else {
                w.trailing_space_width_px
            };
            used_width += w.visible_width_px + eff_space;
            if w.height_px > row_height {
                row_height = w.height_px;
            }
        }

        let start_x = match align {
            PhysicalAlign::Left => 0.0,
            PhysicalAlign::Right => {
                if limit.is_finite() {
                    (limit - used_width).max(0.0)
                } else {
                    0.0
                }
            }
        };

        let mut placed = Vec::with_capacity(len);
        let mut x = start_x;
        for (i, w) in row.iter().enumerate() {
            let is_last = i + 1 == len;
            let eff_space = if is_last {
                0.0
            } else {
                w.trailing_space_width_px
            };
            placed.push(PlacedWrapWord {
                id: w.id,
                row_index: row_idx,
                x_px: x,
                y_px: cur_y,
                visible_width_px: w.visible_width_px,
                effective_trailing_space_px: eff_space,
                height_px: w.height_px,
                is_row_end: is_last,
            });
            x += w.visible_width_px + eff_space;
        }

        out.push(WrappedVisualRow {
            row_index: row_idx,
            y_px: cur_y,
            row_height_px: row_height,
            used_width_px: used_width,
            start_x_px: start_x,
            words: placed,
        });

        cur_y += row_height + line_gap_px;
    }

    out
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CssBaseTokens {
    pub font_size_base_px: f64,
    pub padding_base_em: f64,
    pub padding_line_px: f64,
    pub padding_gap_em: f64,
    pub border_radius_base_em: f64,
    pub mask_dim_alpha: f64,
    pub sweep_gradient_width_em: f64,
    pub blur_amount_em: f64,
    pub blur_amount_near_em: f64,
    pub lyrics_elevation_em: f64,
}

impl Default for CssBaseTokens {
    fn default() -> Self {
        Self {
            font_size_base_px: CSS_FONT_SIZE_BASE_PX,
            padding_base_em: CSS_PADDING_BASE_EM,
            padding_line_px: CSS_PADDING_LINE_PX,
            padding_gap_em: CSS_PADDING_GAP_EM,
            border_radius_base_em: CSS_BORDER_RADIUS_BASE_EM,
            mask_dim_alpha: CSS_MASK_DIM_ALPHA,
            sweep_gradient_width_em: CSS_SWEEP_GRADIENT_WIDTH_EM,
            blur_amount_em: CSS_BLUR_AMOUNT_EM,
            blur_amount_near_em: CSS_BLUR_AMOUNT_NEAR_EM,
            lyrics_elevation_em: CSS_LYRICS_ELEVATION_EM,
        }
    }
}
