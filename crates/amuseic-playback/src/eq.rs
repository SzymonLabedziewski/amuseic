use serde::{Deserialize, Serialize};
use std::f64::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const EQ_BAND_COUNT: usize = 10;
pub const EQ_BAND_FREQS: [f32; EQ_BAND_COUNT] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

fn default_true() -> bool {
    true
}

fn default_limiter_ceiling_db() -> f32 {
    -0.5
}

fn default_band_q() -> f32 {
    1.41
}

fn default_bass_freq_hz() -> f32 {
    85.0
}

fn default_clarity_freq_hz() -> f32 {
    3500.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MuseicEqConfig {
    pub enabled: bool,
    pub preset: String,
    pub bands_db: [f32; EQ_BAND_COUNT],
    pub preamp_db: f32,
    pub spatializer: f32,
    pub bass_boost: f32,
    pub clarity: f32,
    #[serde(default = "default_true")]
    pub auto_preamp: bool,
    #[serde(default = "default_true")]
    pub limiter_enabled: bool,
    #[serde(default = "default_limiter_ceiling_db")]
    pub limiter_ceiling_db: f32,
    #[serde(default = "default_band_q")]
    pub band_q: f32,
    #[serde(default)]
    pub balance: f32,
    #[serde(default)]
    pub mono_downmix: bool,
    #[serde(default)]
    pub subsonic_hpf_hz: f32,
    #[serde(default)]
    pub crossfeed: f32,
    #[serde(default = "default_bass_freq_hz")]
    pub bass_freq_hz: f32,
    #[serde(default = "default_clarity_freq_hz")]
    pub clarity_freq_hz: f32,
}

impl Default for MuseicEqConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            preset: "Flat".to_string(),
            bands_db: [0.0; EQ_BAND_COUNT],
            preamp_db: 0.0,
            spatializer: 0.0,
            bass_boost: 0.0,
            clarity: 0.0,
            auto_preamp: true,
            limiter_enabled: true,
            limiter_ceiling_db: -0.5,
            band_q: 1.41,
            balance: 0.0,
            mono_downmix: false,
            subsonic_hpf_hz: 0.0,
            crossfeed: 0.0,
            bass_freq_hz: 85.0,
            clarity_freq_hz: 3500.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn peaking(freq: f64, sample_rate: f64, q: f64, gain_db: f64) -> Self {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.48 {
            return Self::bypass();
        }
        let a = 10.0f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.clamp(0.3, 8.0));
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    fn low_shelf(freq: f64, sample_rate: f64, gain_db: f64) -> Self {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.48 {
            return Self::bypass();
        }
        let a = 10.0f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / 2.0 * ((a + 1.0 / a) * (1.0 / 0.707 - 1.0) + 2.0).max(0.01).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    fn high_shelf(freq: f64, sample_rate: f64, gain_db: f64) -> Self {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.48 {
            return Self::bypass();
        }
        let a = 10.0f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / 2.0 * ((a + 1.0 / a) * (1.0 / 0.707 - 1.0) + 2.0).max(0.01).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    fn high_pass(freq: f64, sample_rate: f64, q: f64) -> Self {
        if freq < 5.0 || freq >= sample_rate * 0.48 {
            return Self::bypass();
        }
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.clamp(0.3, 4.0));
        let b0 = (1.0 + cos_w0) / 2.0;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) / 2.0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    /// Exact squared magnitude response |H(e^{jw})|^2 at angular frequency w.
    fn mag_sq(&self, w: f64) -> f64 {
        let c1 = w.cos();
        let s1 = -w.sin();
        let c2 = (2.0 * w).cos();
        let s2 = -(2.0 * w).sin();
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = self.b1 * s1 + self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = self.a1 * s1 + self.a2 * s2;
        let den_sq = (den_re * den_re + den_im * den_im).max(1e-24);
        (num_re * num_re + num_im * num_im) / den_sq
    }
}

/// Transposed Direct Form II biquad state — numerically superior at low frequencies
/// (32 Hz / 64 Hz) and much cleaner during coefficient transitions.
#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, c: &BiquadCoeffs, x: f64) -> f64 {
        let y = c.b0 * x + self.z1;
        let nz1 = c.b1 * x - c.a1 * y + self.z2;
        let nz2 = c.b2 * x - c.a2 * y;
        self.z1 = if nz1.is_finite() && nz1.abs() >= 1e-24 {
            nz1
        } else {
            0.0
        };
        self.z2 = if nz2.is_finite() && nz2.abs() >= 1e-24 {
            nz2
        } else {
            0.0
        };
        if y.is_finite() { y } else { 0.0 }
    }
}

pub struct EqAudioProcessor {
    last_revision: u64,
    last_sample_rate: u32,
    was_enabled: bool,
    config: MuseicEqConfig,

    target_preamp_gain: f64,
    cur_preamp_gain: f64,
    target_bal_l: f64,
    target_bal_r: f64,
    cur_bal_l: f64,
    cur_bal_r: f64,
    smooth_coeff: f64,

    band_coeffs: [BiquadCoeffs; EQ_BAND_COUNT],
    band_active: [bool; EQ_BAND_COUNT],
    bass_shelf: BiquadCoeffs,
    clarity_shelf: BiquadCoeffs,
    subsonic_hpf: BiquadCoeffs,
    subsonic_active: bool,
    side_hpf: BiquadCoeffs,
    states_l: [BiquadState; EQ_BAND_COUNT + 3],
    states_r: [BiquadState; EQ_BAND_COUNT + 3],
    side_hpf_state: BiquadState,

    xfeed_lp_coeff: f64,
    xfeed_lp_l: f64,
    xfeed_lp_r: f64,

    limiter_ceiling: f64,
    limiter_attack_coeff: f64,
    limiter_release_coeff: f64,
    limiter_gain: f64,
}

impl EqAudioProcessor {
    pub fn new() -> Self {
        Self {
            last_revision: 0,
            last_sample_rate: 0,
            was_enabled: false,
            config: MuseicEqConfig::default(),
            target_preamp_gain: 1.0,
            cur_preamp_gain: 1.0,
            target_bal_l: 1.0,
            target_bal_r: 1.0,
            cur_bal_l: 1.0,
            cur_bal_r: 1.0,
            smooth_coeff: 0.002,
            band_coeffs: [BiquadCoeffs::bypass(); EQ_BAND_COUNT],
            band_active: [false; EQ_BAND_COUNT],
            bass_shelf: BiquadCoeffs::bypass(),
            clarity_shelf: BiquadCoeffs::bypass(),
            subsonic_hpf: BiquadCoeffs::bypass(),
            subsonic_active: false,
            side_hpf: BiquadCoeffs::bypass(),
            states_l: [BiquadState::default(); EQ_BAND_COUNT + 3],
            states_r: [BiquadState::default(); EQ_BAND_COUNT + 3],
            side_hpf_state: BiquadState::default(),
            xfeed_lp_coeff: 0.09,
            xfeed_lp_l: 0.0,
            xfeed_lp_r: 0.0,
            limiter_ceiling: 0.944,
            limiter_attack_coeff: 0.07,
            limiter_release_coeff: 0.0002,
            limiter_gain: 1.0,
        }
    }

    pub fn reset(&mut self) {
        self.states_l = [BiquadState::default(); EQ_BAND_COUNT + 3];
        self.states_r = [BiquadState::default(); EQ_BAND_COUNT + 3];
        self.side_hpf_state = BiquadState::default();
        self.xfeed_lp_l = 0.0;
        self.xfeed_lp_r = 0.0;
        self.limiter_gain = 1.0;
        self.cur_preamp_gain = self.target_preamp_gain;
        self.cur_bal_l = self.target_bal_l;
        self.cur_bal_r = self.target_bal_r;
    }

    fn compute_chain_peak_boost_db(&self, sr: f64) -> f64 {
        let f_min = 24.0f64;
        let f_max = (sr * 0.47).min(20000.0).max(f_min + 1.0);
        let log_min = f_min.ln();
        let log_max = f_max.ln();
        let mut max_db = 0.0f64;

        for step in 0..64 {
            let t = f64::from(step) / 63.0;
            let freq = (log_min + t * (log_max - log_min)).exp();
            let w = 2.0 * PI * freq / sr;
            let mut total_mag_sq = 1.0f64;

            for i in 0..EQ_BAND_COUNT {
                if self.band_active[i] {
                    total_mag_sq *= self.band_coeffs[i].mag_sq(w);
                }
            }
            if self.config.bass_boost > 0.01 {
                total_mag_sq *= self.bass_shelf.mag_sq(w);
            }
            if self.config.clarity > 0.01 {
                total_mag_sq *= self.clarity_shelf.mag_sq(w);
            }
            if self.subsonic_active {
                total_mag_sq *= self.subsonic_hpf.mag_sq(w);
            }

            let db = 10.0 * total_mag_sq.max(1e-12).log10();
            if db > max_db {
                max_db = db;
            }
        }

        // Spatializer boosts the side channel up to 1.85x; reserve modest extra headroom
        let spat = f64::from(self.config.spatializer.clamp(0.0, 1.0));
        if spat > 0.01 {
            max_db += spat * 2.0;
        }
        max_db.clamp(0.0, 24.0)
    }

    fn rebuild_filters(&mut self, sample_rate: u32) {
        let sr = f64::from(sample_rate.max(8000));
        let sr_changed = self.last_sample_rate != sample_rate;
        self.last_sample_rate = sample_rate;

        self.smooth_coeff = 1.0 - (-1.0 / (0.015 * sr)).exp();
        self.xfeed_lp_coeff = 1.0 - (-2.0 * PI * 700.0 / sr).exp();
        self.limiter_attack_coeff = 1.0 - (-1.0 / (0.0003 * sr)).exp();
        self.limiter_release_coeff = 1.0 - (-1.0 / (0.120 * sr)).exp();
        self.limiter_ceiling =
            10.0f64.powf(f64::from(self.config.limiter_ceiling_db.clamp(-6.0, -0.1)) / 20.0);

        let q = f64::from(self.config.band_q.clamp(0.4, 4.0));
        for i in 0..EQ_BAND_COUNT {
            let g = f64::from(self.config.bands_db[i].clamp(-12.0, 12.0));
            let freq = f64::from(EQ_BAND_FREQS[i]);
            let active = g.abs() >= 0.05 && freq < sr * 0.48;
            if !active && self.band_active[i] {
                self.states_l[i] = BiquadState::default();
                self.states_r[i] = BiquadState::default();
            }
            self.band_active[i] = active;
            self.band_coeffs[i] = match i {
                0 => BiquadCoeffs::low_shelf(freq, sr, g),
                9 => BiquadCoeffs::high_shelf(freq, sr, g),
                _ => BiquadCoeffs::peaking(freq, sr, q, g),
            };
        }

        let bass_db = f64::from(self.config.bass_boost.clamp(0.0, 1.0)) * 6.0;
        let bass_hz = f64::from(self.config.bass_freq_hz.clamp(45.0, 180.0));
        self.bass_shelf = BiquadCoeffs::low_shelf(bass_hz, sr, bass_db);

        let clarity_db = f64::from(self.config.clarity.clamp(0.0, 1.0)) * 4.5;
        let clarity_hz = f64::from(self.config.clarity_freq_hz.clamp(2000.0, 8000.0));
        self.clarity_shelf = BiquadCoeffs::high_shelf(clarity_hz, sr, clarity_db);

        let sub_hz = f64::from(self.config.subsonic_hpf_hz.clamp(0.0, 80.0));
        let sub_active = sub_hz >= 15.0;
        if !sub_active && self.subsonic_active {
            self.states_l[EQ_BAND_COUNT + 2] = BiquadState::default();
            self.states_r[EQ_BAND_COUNT + 2] = BiquadState::default();
        }
        self.subsonic_active = sub_active;
        self.subsonic_hpf = if sub_active {
            BiquadCoeffs::high_pass(sub_hz, sr, 0.707)
        } else {
            BiquadCoeffs::bypass()
        };

        self.side_hpf = BiquadCoeffs::high_pass(120.0, sr, 0.707);

        let user_preamp_db = f64::from(self.config.preamp_db.clamp(-12.0, 6.0));
        let auto_cut_db = if self.config.auto_preamp {
            self.compute_chain_peak_boost_db(sr)
        } else {
            0.0
        };
        let eff_preamp_db = (user_preamp_db - auto_cut_db).clamp(-24.0, 6.0);
        self.target_preamp_gain = 10.0f64.powf(eff_preamp_db / 20.0);

        let bal = f64::from(self.config.balance.clamp(-1.0, 1.0));
        self.target_bal_l = if bal > 0.0 { (1.0 - bal).sqrt() } else { 1.0 };
        self.target_bal_r = if bal < 0.0 { (1.0 + bal).sqrt() } else { 1.0 };

        if sr_changed {
            self.cur_preamp_gain = self.target_preamp_gain;
            self.cur_bal_l = self.target_bal_l;
            self.cur_bal_r = self.target_bal_r;
        }
    }

    #[inline]
    pub fn process_stereo(
        &mut self,
        engine: &SharedEqEngine,
        sample_rate: u32,
        in_l: f32,
        in_r: f32,
    ) -> (f32, f32) {
        if !engine.enabled.load(Ordering::Relaxed) {
            if self.was_enabled {
                self.was_enabled = false;
                self.reset();
            }
            return (in_l, in_r);
        }
        if !self.was_enabled {
            self.was_enabled = true;
            self.reset();
        }

        let rev = engine.revision.load(Ordering::Relaxed);
        if rev != self.last_revision || sample_rate != self.last_sample_rate {
            if let Ok(cfg) = engine.config.try_lock() {
                self.config = cfg.clone();
                self.last_revision = rev;
                self.rebuild_filters(sample_rate);
            } else if self.last_sample_rate == 0 {
                self.rebuild_filters(sample_rate);
            }
        }

        self.cur_preamp_gain +=
            self.smooth_coeff * (self.target_preamp_gain - self.cur_preamp_gain);
        self.cur_bal_l += self.smooth_coeff * (self.target_bal_l - self.cur_bal_l);
        self.cur_bal_r += self.smooth_coeff * (self.target_bal_r - self.cur_bal_r);

        let mut l = f64::from(in_l) * self.cur_preamp_gain;
        let mut r = f64::from(in_r) * self.cur_preamp_gain;

        if self.subsonic_active {
            l = self.states_l[EQ_BAND_COUNT + 2].process(&self.subsonic_hpf, l);
            r = self.states_r[EQ_BAND_COUNT + 2].process(&self.subsonic_hpf, r);
        }

        for i in 0..EQ_BAND_COUNT {
            if !self.band_active[i] {
                continue;
            }
            let c = &self.band_coeffs[i];
            l = self.states_l[i].process(c, l);
            r = self.states_r[i].process(c, r);
        }

        if self.config.bass_boost > 0.01 {
            l = self.states_l[EQ_BAND_COUNT].process(&self.bass_shelf, l);
            r = self.states_r[EQ_BAND_COUNT].process(&self.bass_shelf, r);
        }

        if self.config.clarity > 0.01 {
            l = self.states_l[EQ_BAND_COUNT + 1].process(&self.clarity_shelf, l);
            r = self.states_r[EQ_BAND_COUNT + 1].process(&self.clarity_shelf, r);
        }

        let spat = f64::from(self.config.spatializer.clamp(0.0, 1.0));
        if spat > 0.01 && !self.config.mono_downmix {
            let mid = 0.5 * (l + r);
            let side = 0.5 * (l - r);
            let side_hp = self.side_hpf_state.process(&self.side_hpf, side);
            let side_low = side - side_hp;
            let width = 1.0 + spat * 0.85;
            let wide_side = side_low + side_hp * width;
            l = mid + wide_side;
            r = mid - wide_side;
        }

        let xfeed = f64::from(self.config.crossfeed.clamp(0.0, 1.0));
        if xfeed > 0.01 && !self.config.mono_downmix {
            self.xfeed_lp_l += self.xfeed_lp_coeff * (l - self.xfeed_lp_l);
            self.xfeed_lp_r += self.xfeed_lp_coeff * (r - self.xfeed_lp_r);
            let bleed = xfeed * 0.30;
            let norm = 1.0 / (1.0 + bleed);
            let nl = (l + self.xfeed_lp_r * bleed) * norm;
            let nr = (r + self.xfeed_lp_l * bleed) * norm;
            l = nl;
            r = nr;
        }

        if self.config.mono_downmix {
            let m = 0.5 * (l + r);
            l = m;
            r = m;
        }

        l *= self.cur_bal_l;
        r *= self.cur_bal_r;

        if self.config.limiter_enabled {
            let peak = l.abs().max(r.abs());
            let target_g = if peak > self.limiter_ceiling {
                self.limiter_ceiling / peak
            } else {
                1.0
            };
            let coeff = if target_g < self.limiter_gain {
                self.limiter_attack_coeff
            } else {
                self.limiter_release_coeff
            };
            self.limiter_gain += coeff * (target_g - self.limiter_gain);
            l *= self.limiter_gain;
            r *= self.limiter_gain;
        }

        (
            (l as f32).clamp(-0.999, 0.999),
            (r as f32).clamp(-0.999, 0.999),
        )
    }
}

impl Default for EqAudioProcessor {
    fn default() -> Self {
        Self::new()
    }
}

pub struct SharedEqEngine {
    enabled: AtomicBool,
    revision: AtomicU64,
    config: Mutex<MuseicEqConfig>,
}

impl SharedEqEngine {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            enabled: AtomicBool::new(false),
            revision: AtomicU64::new(1),
            config: Mutex::new(MuseicEqConfig::default()),
        })
    }

    pub fn set_config(&self, cfg: MuseicEqConfig) {
        self.enabled.store(cfg.enabled, Ordering::SeqCst);
        if let Ok(mut guard) = self.config.lock() {
            *guard = cfg;
        }
        self.revision.fetch_add(1, Ordering::SeqCst);
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn config(&self) -> MuseicEqConfig {
        self.config.lock().map(|g| g.clone()).unwrap_or_default()
    }
}
