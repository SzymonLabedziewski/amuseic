pub const RTL_RE_PATTERN: &str = r"[\u{0600}-\u{06FF}\u{0750}-\u{077F}\u{0590}-\u{05FF}\u{08A0}-\u{08FF}\u{FB50}-\u{FDCF}\u{FDF0}-\u{FDFF}\u{FE70}-\u{FEFF}]";

pub const CJK_RE_PATTERN: &str =
    r"[\u{4E00}-\u{9FFF}\u{3000}-\u{303F}\u{3040}-\u{309F}\u{30A0}-\u{30FF}\u{AC00}-\u{D7AF}]";

pub const NEED_SPLIT_RE_PATTERN: &str =
    r"[\u{4E00}-\u{9FFF}\u{3000}-\u{303F}\u{3040}-\u{309F}\u{30A0}-\u{30FF}]";

pub const LATIN_RE_PATTERN: &str = r"^[\p{Script=Latin}\p{N}\p{P}\p{S}\s]*$";

pub const BIDI_CHECK_RE_PATTERN: &str = r"[\p{Script=Latin}\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}\p{Script=Cyrillic}]";

pub const LETTER_OR_NUM_RE_PATTERN: &str = r"[\p{L}\p{N}]";

pub const NEED_SPLIT_CHAR_RE_PATTERN: &str =
    r"[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}]";

pub const NEED_SPLIT_ONLY_RE_PATTERN: &str =
    r"^[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\u{30FC}\p{P}\p{S}\s]+$";

pub const JOIN_TAIL_RE_PATTERN: &str = r"[\p{Script=Arabic}\p{M}]$";

pub const JOIN_HEAD_RE_PATTERN: &str = r"^[\p{Script=Arabic}\p{M}]";

pub const TRAILING_PUNCT_RE_PATTERN: &str = r"^[!?.,;:~…‥。、！？]";

pub const FONT_SIZE_RE_PATTERN: &str = r"(\d+(?:\.\d+)?)px";

pub const WHITESPACE_ONLY_RE_PATTERN: &str = r"^\s+$";

pub const MASK_LEAD_TRIM: f64 = 1.0;

pub const WORD_OFFSET_MS: f64 = -100.0;

pub const NATIVE_SCROLL_DISTANCE_RATIO: f64 = 2.0;

pub const SCROLL_LEAD_GAP_MIN: f64 = 200.0;

pub const SCROLL_LEAD_GAP_MAX: f64 = 750.0;

pub const SCROLL_LEAD_MIN: f64 = 480.0;

pub const SCROLL_LEAD_MAX: f64 = 750.0;

pub const SPRING_GAP_MIN_MS: f64 = 0.0;

pub const SPRING_GAP_MAX_MS: f64 = 2500.0;

pub const SPRING_ZETA_TIGHT_GAP: f64 = 0.85;

pub const SPRING_ZETA_WIDE_GAP: f64 = 0.73;

pub const POSITION_CLASSES: [&str; 11] = [
    "lyrics-activest",
    "post-active-line",
    "next-active-line",
    "prev-1",
    "prev-2",
    "prev-3",
    "prev-4",
    "next-1",
    "next-2",
    "next-3",
    "next-4",
];

pub const DUAL_SIDE_FLIP_PERCENT: i32 = 85;

pub const DUAL_SIDE_MAX_LEFT_RATIO: f64 = 90.0;

pub const GAP_END_LEAD_SEC: f64 = 0.5;

pub const GAP_THRESHOLD_SEC: f64 = 7.0;

pub const METADATA_START_DELAY_SEC: f64 = 0.8;
pub const METADATA_END_SEC: f64 = 99999999999999.0;

pub const GAP_START_OFFSET_SEC: f64 = 0.31;

pub const GAP_SYLLABLE_DURATION_RATIO: f64 = 0.7;

pub const GAP_SYLLABLE_PADDING_RATIO: f64 = 0.3;

pub const GAP_HIDE_DELAY_MS: f64 = 850.0;

pub const GAP_FLIP_DURATION_MS: f64 = 350.0;
pub const GAP_FLIP_STAGGER_MS: f64 = 40.0;

pub const GAP_ENDED_ANIM_DURATION_MS: f64 = 800.0;

pub const GAP_LOOP_HALF_PERIOD_MS: f64 = 4000.0;

pub const DEFAULT_SUGGESTED_LINE_OFFSET_MS: f64 = -500.0;

pub const DEFAULT_SCROLL_BASE_DURATION_MS: f64 = 750.0;

pub const BACKWARD_SEEK_THRESHOLD_MS: f64 = 80.0;

pub const SEEK_JUMP_THRESHOLD_MS: f64 = 1000.0;

pub const PENDING_SEEK_WINDOW_MS: f64 = 500.0;
pub const CLICK_SEEK_WINDOW_MS: f64 = 500.0;

pub const LYRIC_CLICK_LEAD_SEC: f64 = 0.05;

pub const USER_SCROLL_IDLE_MS: f64 = 5000.0;

pub const TOUCH_SCROLL_THRESHOLD_PX: f64 = 10.0;

pub const USER_OFFSET_STEP_MS: f64 = 10.0;

pub const SYNC_MAX_DELAY_MS: f64 = 1000.0;
pub const SYNC_RAF_THRESHOLD_MS: f64 = 16.0;
pub const SYNC_MIN_TIMER_MS: f64 = 4.0;

pub const ACTIVATION_START_DELAY_WBW_MS: f64 = 150.0;

pub const ACTIVATION_START_DELAY_LBL_MS: f64 = 250.0;

pub const OVERLAP_LOOK_AHEAD_MIN_MS: f64 = 250.0;

pub const LAST_LINE_END_LOOK_AHEAD_MS: f64 = 200.0;

pub const INACTIVE_AFTER_BASE_MS: f64 = 1000.0;

pub const SCROLL_DURATION_SCALE: f64 = 0.65;
pub const SCROLL_DURATION_MIN_MS: f64 = 350.0;
pub const SCROLL_DURATION_MAX_MS: f64 = 500.0;

pub const SCROLL_TAIL_MARGIN_PX: f64 = 200.0;
pub const SCROLL_TAIL_MIN_LINES: usize = 3;

pub const SCROLL_DURATION_CAP_MS: f64 = 450.0;
pub const SCROLL_RELAX_DURATION_MULT: f64 = 1.5;
pub const SCROLL_DELAY_INCREMENT_NORMAL: f64 = 0.1;
pub const SCROLL_DELAY_INCREMENT_RELAX: f64 = 0.05;
pub const SCROLL_FLIP_DURATION_MS: f64 = 380.0;
pub const SCROLL_FLIP_MAX_STAGGER: usize = 6;
pub const SCROLL_UNLOCK_BASE_DURATION_MS: f64 = 400.0;
pub const SCROLL_FLAT_CUBIC_BEZIER: (f64, f64, f64, f64) = (0.41, 0.0, 0.12, 0.99);

pub const FLIP_EPSILON_PX: f64 = 0.5;
pub const BG_HEIGHT_EPSILON_PX: f64 = 0.5;

pub const FILL_TO_END_DURATION_MS: f64 = 250.0;

pub const MASK_DRIFT_RESYNC_MS: f64 = 16.0;

pub const SYLLABLE_CLEANUP_DELAY_MS: f64 = 16.0;

pub const SPLIT_RUSH_TAIL_MS: f64 = 500.0;

pub const DEFAULT_SWEEP_SPRING_ZETA: f64 = 1.0;
pub const DEFAULT_SWEEP_SPRING_RESPONSE_SEC: f64 = 0.18;

pub const EMPHASIS_SPREAD_EM: f64 = 0.05;
pub const EMPHASIS_LIFT_EM: f64 = 0.035;
pub const EMPHASIS_SCALE_GAIN: f64 = 0.14;
pub const EMPHASIS_GLOW_MAX_SCALE: f64 = 0.5;
pub const EMPHASIS_GLOW_RAMP_DIVISOR: f64 = 0.5;
pub const EMPHASIS_FRAME_STEPS: usize = 60;
pub const EMPHASIS_FRAME_COUNT: usize = 61;
pub const EMPHASIS_CACHE_MAX_ENTRIES: usize = 256;
pub const EMPHASIS_DRIFT_RESYNC_MS: f64 = 50.0;
pub const EMPHASIS_FALL_MAX_MS: f64 = 1400.0;
pub const EMPHASIS_FALL_STEPS: usize = 30;

pub const CSS_PADDING_BASE_EM: f64 = 1.0;
pub const CSS_PADDING_LINE_PX: f64 = 10.0;
pub const CSS_PADDING_GAP_EM: f64 = 0.4;
pub const CSS_BORDER_RADIUS_BASE_EM: f64 = 0.6;
pub const CSS_GAP_DOT_SIZE_EM: f64 = 0.4;
pub const CSS_GAP_DOT_MARGIN_EM: f64 = 0.1;
pub const CSS_FONT_SIZE_BASE_PX: f64 = 25.0;
pub const CSS_FONT_SIZE_SUBTEXT_EM: f64 = 0.6;
pub const CSS_BG_VOCAL_OPACITY: f64 = 0.6;
pub const CSS_BG_SLIDE_Y_EM: f64 = -0.5;
pub const CSS_BG_INACTIVE_SCALE: f64 = 0.95;
pub const CSS_MASK_DIM_ALPHA: f64 = 0.35;
pub const CSS_SWEEP_GRADIENT_WIDTH_EM: f64 = 0.88;
pub const CSS_BLUR_AMOUNT_EM: f64 = 0.07;
pub const CSS_BLUR_AMOUNT_NEAR_EM: f64 = 0.035;
pub const CSS_LYRICS_ELEVATION_EM: f64 = -0.059;
pub const CSS_SPRING_ELEVATION_DURATION_MS: f64 = 1400.0;
pub const CSS_SPRING_ZETA: f64 = 0.78;
pub const CSS_SPRING_SETTLE_RATIO: f64 = 1.5;
pub const CSS_SPRING_ZETA_RELAX: f64 = 0.8;
pub const CSS_SPRING_SETTLE_RATIO_RELAX: f64 = 1.5;

pub const MESH_RENDER_SCALE: f64 = 0.35;
pub const MESH_RENDER_SCALE_LIGHTWEIGHT: f64 = 0.2;
pub const MESH_BLUR_DOWNSAMPLE: u32 = 4;
pub const MESH_MAX_BLUR_RADIUS: i32 = 512;
pub const MESH_INSTANCE_SCRIM_STEP: f64 = 0.0075;
pub const MESH_WARP_PERIOD_DIVISOR: f64 = 3.5;
pub const MESH_TRANSITION_DURATION: f64 = 0.8;
pub const MESH_CROSSFADE_DURATION: f64 = 1.0;
pub const MESH_BLUR_RADIUS_POINTS_PER_SECOND: f64 = 60.0;
pub const MESH_TARGET_FPS: u32 = 30;
pub const MESH_DEFAULT_BLACK_SCRIM: f64 = 0.5;
pub const MESH_DEFAULT_WHITE_SCRIM: f64 = 0.1;
pub const MESH_DEFAULT_BRIGHTNESS: f64 = 1.0;
pub const MESH_DEFAULT_CONTRAST: f64 = 1.0;
pub const MESH_DEFAULT_SATURATE: f64 = 1.0;
