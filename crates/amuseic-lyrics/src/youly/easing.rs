use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::f64::consts::PI;
use std::sync::{Mutex, OnceLock};

pub const LYRICS_ELEVATION_EM: f64 = -0.059;

pub const SPRING_ELEVATION_DURATION_MS: f64 = 1400.0;

pub const SPRING_ELEVATION_TIMING_POINTS: [f64; 41] = [
    0.0, 0.014, 0.049, 0.100, 0.160, 0.225, 0.292, 0.359, 0.425, 0.487, 0.545, 0.599, 0.648, 0.693,
    0.733, 0.769, 0.801, 0.830, 0.855, 0.877, 0.895, 0.912, 0.926, 0.938, 0.949, 0.957, 0.965,
    0.971, 0.977, 0.981, 0.985, 0.988, 0.990, 0.992, 0.994, 0.996, 0.997, 0.998, 0.998, 0.999, 1.0,
];

pub const SPRING_ZETA_TIGHT_GAP: f64 = 0.85;

pub const SPRING_ZETA_WIDE_GAP: f64 = 0.73;

pub const SPRING_ZETA_DEFAULT: f64 = 0.78;

pub const SPRING_SETTLE_RATIO_DEFAULT: f64 = 1.5;

pub const SPRING_ZETA_RELAX: f64 = 0.8;

pub const SPRING_SETTLE_RATIO_RELAX: f64 = 1.5;

const SPRING_EASING_CACHE_CAPACITY: usize = 64;

#[inline]
pub(crate) fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

pub fn cubic_bezier_y(t: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let cx = 3.0 * x1;
    let bx = 3.0 * (x2 - x1) - cx;
    let ax = 1.0 - cx - bx;
    let cy = 3.0 * y1;
    let by = 3.0 * (y2 - y1) - cy;
    let ay = 1.0 - cy - by;
    let mut u = t;
    for _ in 0..8 {
        let x = ((ax * u + bx) * u + cx) * u - t;
        let dx = (3.0 * ax * u + 2.0 * bx) * u + cx;
        if dx.abs() < 1e-6 {
            break;
        }
        u -= x / dx;
    }
    ((ay * u + by) * u + cy) * u
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpringEasing {
    pub easing: String,
    pub points: Vec<f64>,
    pub duration: u32,
}

struct SpringCache {
    entries: VecDeque<(String, SpringEasing)>,
}

impl SpringCache {
    fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(SPRING_EASING_CACHE_CAPACITY),
        }
    }

    fn get(&self, key: &str) -> Option<SpringEasing> {
        self.entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    }

    fn insert(&mut self, key: String, value: SpringEasing) {
        if self.entries.len() >= SPRING_EASING_CACHE_CAPACITY {
            self.entries.pop_front();
        }
        self.entries.push_back((key, value));
    }
}

fn spring_cache() -> &'static Mutex<SpringCache> {
    static CACHE: OnceLock<Mutex<SpringCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(SpringCache::new()))
}

pub fn clear_spring_easing_cache() {
    if let Ok(mut guard) = spring_cache().lock() {
        guard.entries.clear();
    }
}

pub fn get_spring_easing(
    peak_time_ms: f64,
    zeta: f64,
    settle_tail_ms: f64,
    mass: f64,
) -> SpringEasing {
    let peak_time_ms = (js_round(peak_time_ms / 20.0) * 20.0).max(10.0);
    let settle_tail_ms = (js_round(settle_tail_ms / 20.0) * 20.0).max(10.0);
    let key = format!("{peak_time_ms}:{zeta}:{settle_tail_ms}:{mass}");

    if let Ok(guard) = spring_cache().lock()
        && let Some(cached) = guard.get(&key)
    {
        return cached;
    }

    let peak_time_s = peak_time_ms / 1000.0;
    let settle_tail_s = settle_tail_ms / 1000.0;
    let omega_d = PI / peak_time_s;
    let omega_0 = omega_d / (1.0 - zeta * zeta).sqrt();
    let decay_rate = zeta * omega_0;
    let dt = 1.0 / 120.0;

    let mut peak_value = 1.0;
    let mut t = 0.0;
    while t <= peak_time_s {
        peak_value = 1.0
            - (-decay_rate * t).exp()
                * ((omega_d * t).cos() + (decay_rate / omega_d) * (omega_d * t).sin());
        t += dt;
    }

    let mut points = Vec::new();
    let mut t = 0.0;
    while t <= peak_time_s {
        let u = t / peak_time_s;
        points.push(peak_value * cubic_bezier_y(u, 0.41, 0.0, 0.12, 0.99));
        t += dt;
    }

    let mut t = dt;
    while t <= settle_tail_s {
        let u = t / settle_tail_s;
        points.push(1.0 + (peak_value - 1.0) * 0.5 * (1.0 + (PI * u).cos()));
        t += dt;
    }

    points.push(1.0);

    let formatted: Vec<String> = points.iter().map(|v| format!("{v:.4}")).collect();
    let easing = format!("linear({})", formatted.join(","));
    let duration = js_round((peak_time_s + settle_tail_s) * 1000.0) as u32;

    let result = SpringEasing {
        easing,
        points,
        duration,
    };

    if let Ok(mut guard) = spring_cache().lock() {
        guard.insert(key, result.clone());
    }

    result
}

#[inline]
pub fn spring_progress(time: f64) -> f64 {
    if time <= 0.0 {
        return 0.0;
    }
    let zeta = 0.93_f64;
    let omega_0 = 5.0_f64;
    let omega_d = omega_0 * (1.0 - zeta * zeta).sqrt();
    let decay = (-zeta * omega_0 * time).exp();
    let p = 1.0
        - decay * ((omega_d * time).cos() + (zeta * omega_0 / omega_d) * (omega_d * time).sin());
    p.clamp(0.0, 1.0)
}

#[inline]
pub fn am_emphasis_ease(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let mut u = x;
    for _ in 0..5 {
        let inv = 1.0 - u;
        let bx = 0.75 * inv * inv * u + 0.75 * inv * u * u + u * u * u;
        let d = 0.75 - 1.5 * u + 3.0 * u * u;
        if d.abs() < 1e-6 {
            break;
        }
        u = (u - (bx - x) / d).clamp(0.0, 1.0);
    }
    let inv = 1.0 - u;
    0.3 * inv * inv * u + 3.0 * inv * u * u + u * u * u
}

pub fn eval_linear_easing(points: &[f64], progress: f64) -> f64 {
    if points.is_empty() {
        return progress;
    }
    if points.len() == 1 {
        return points[0];
    }
    let last_idx = points.len() - 1;
    let scaled = progress * (last_idx as f64);
    if progress <= 0.0 {
        let slope = (points[1] - points[0]) * (last_idx as f64);
        return points[0] + slope * progress;
    }
    if progress >= 1.0 {
        let slope = (points[last_idx] - points[last_idx - 1]) * (last_idx as f64);
        return points[last_idx] + slope * (progress - 1.0);
    }
    let idx = (scaled.floor() as usize).min(last_idx - 1);
    let frac = scaled - (idx as f64);
    points[idx] + (points[idx + 1] - points[idx]) * frac
}

#[derive(Debug, Clone, PartialEq)]
pub enum WaapiEasing {
    Linear,
    Ease,
    EaseOut,
    EaseInOut,
    CubicBezier(f64, f64, f64, f64),
    LinearStops(Vec<f64>),
}

impl WaapiEasing {
    pub fn evaluate(&self, t: f64) -> f64 {
        let clamped = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => clamped,
            Self::Ease => cubic_bezier_y(clamped, 0.25, 0.1, 0.25, 1.0),
            Self::EaseOut => cubic_bezier_y(clamped, 0.0, 0.0, 0.58, 1.0),
            Self::EaseInOut => cubic_bezier_y(clamped, 0.42, 0.0, 0.58, 1.0),
            Self::CubicBezier(x1, y1, x2, y2) => cubic_bezier_y(clamped, *x1, *y1, *x2, *y2),
            Self::LinearStops(stops) => eval_linear_easing(stops, clamped),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaapiFillMode {
    None,
    Forwards,
    Backwards,
    Both,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WaapiScalarKeyframe {
    pub offset: f64,
    pub value: f64,
    pub easing: Option<WaapiEasing>,
}

pub fn eval_waapi_scalar(
    keyframes: &[WaapiScalarKeyframe],
    local_time_ms: f64,
    delay_ms: f64,
    duration_ms: f64,
    effect_easing: &WaapiEasing,
    fill: WaapiFillMode,
) -> Option<f64> {
    if keyframes.is_empty() {
        return None;
    }
    let active_time = local_time_ms - delay_ms;
    let raw_progress = if active_time < 0.0 {
        match fill {
            WaapiFillMode::Backwards | WaapiFillMode::Both => 0.0,
            WaapiFillMode::None | WaapiFillMode::Forwards => return None,
        }
    } else if duration_ms <= 0.0 {
        1.0
    } else if active_time >= duration_ms {
        match fill {
            WaapiFillMode::Forwards | WaapiFillMode::Both => 1.0,
            WaapiFillMode::None | WaapiFillMode::Backwards => return None,
        }
    } else {
        active_time / duration_ms
    };

    let transformed_progress = effect_easing.evaluate(raw_progress);
    if keyframes.len() == 1 {
        return Some(keyframes[0].value);
    }

    if transformed_progress <= keyframes[0].offset {
        return Some(keyframes[0].value);
    }
    let last = &keyframes[keyframes.len() - 1];
    if transformed_progress >= last.offset {
        return Some(last.value);
    }

    for pair in keyframes.windows(2) {
        let k0 = &pair[0];
        let k1 = &pair[1];
        if transformed_progress >= k0.offset && transformed_progress <= k1.offset {
            let span = k1.offset - k0.offset;
            if span <= 0.0 {
                return Some(k1.value);
            }
            let seg_t = (transformed_progress - k0.offset) / span;
            let eased_t = match &k0.easing {
                Some(e) => e.evaluate(seg_t),
                None => seg_t,
            };
            return Some(k0.value + (k1.value - k0.value) * eased_t);
        }
    }

    Some(last.value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_progress_matches_android_6_5_3_curve() {
        assert_eq!(spring_progress(0.0), 0.0);
        assert_eq!(spring_progress(-0.2), 0.0);
        let mid = spring_progress(0.35);
        assert!(mid > 0.3 && mid < 0.9, "mid={mid}");
        let near_end = spring_progress(1.4);
        assert!(near_end > 0.99 && near_end <= 1.0, "near_end={near_end}");
    }

    #[test]
    fn am_emphasis_ease_is_monotonic_on_unit_interval() {
        assert_eq!(am_emphasis_ease(0.0), 0.0);
        assert_eq!(am_emphasis_ease(1.0), 1.0);
        let mut prev = 0.0;
        for step in 1..=20 {
            let x = step as f64 / 20.0;
            let y = am_emphasis_ease(x);
            assert!(y >= prev && y <= 1.0, "step={step} prev={prev} y={y}");
            prev = y;
        }
    }
}
