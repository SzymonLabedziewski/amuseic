use std::f64::consts::PI;

/// Target integrated loudness for Apple Music Sound Check (-16.0 LUFS).
pub const SOUND_CHECK_TARGET_LUFS: f32 = -16.0;

const MIN_GAIN_DB: f32 = -18.0;
const MAX_GAIN_DB: f32 = 12.0;
const SILENCE_GATE_LUFS: f64 = -70.0;
const MIN_MEASUREMENT_BLOCKS: u64 = 4; // 400 ms

/// Converts a measured/known integrated loudness (in LUFS/dB) to linear Sound Check gain.
#[inline]
pub fn loudness_db_to_gain(loudness_db: f32) -> f32 {
    if !loudness_db.is_finite() || loudness_db < -70.0 || loudness_db > 0.0 {
        return 1.0;
    }
    let delta_db = (SOUND_CHECK_TARGET_LUFS - loudness_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB);
    10.0f32.powf(delta_db / 20.0)
}

#[derive(Clone, Copy, Default)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

#[derive(Clone, Copy, Default)]
struct BiquadState {
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, c: &BiquadCoeffs, x: f64) -> f64 {
        let y = c.b0 * x + c.b1 * self.x1 + c.b2 * self.x2 - c.a1 * self.y1 - c.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// ITU-R BS.1770-4 Stage 1 high-shelf pre-filter (+3.9998 dB @ 1681.97 Hz, Q = 0.707175).
fn bs1770_shelf_coeffs(sample_rate: u32) -> BiquadCoeffs {
    let fs = f64::from(sample_rate.max(8000));
    let db = 3.999843853973347;
    let f0 = 1681.974450955533;
    let q = 0.7071752369554196;

    let k = (PI * f0 / fs).tan();
    let vh = 10.0f64.powf(db / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q + k * k;
    BiquadCoeffs {
        b0: (vh + vb * k / q + k * k) / a0,
        b1: 2.0 * (k * k - vh) / a0,
        b2: (vh - vb * k / q + k * k) / a0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
    }
}

/// ITU-R BS.1770-4 Stage 2 RLB high-pass filter (38.135 Hz, Q = 0.500327).
fn bs1770_highpass_coeffs(sample_rate: u32) -> BiquadCoeffs {
    let fs = f64::from(sample_rate.max(8000));
    let f0 = 38.13547087602444;
    let q = 0.5003270373238773;

    let k = (PI * f0 / fs).tan();
    let a0 = 1.0 + k / q + k * k;
    BiquadCoeffs {
        b0: 1.0 / a0,
        b1: -2.0 / a0,
        b2: 1.0 / a0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
    }
}

/// Lightweight real-time ITU-R BS.1770-4 K-weighted stereo loudness meter.
///
/// Used as a fallback when Apple Music `audio-analysis` loudness metadata is unavailable.
pub struct SoundCheckMeter {
    sample_rate: u32,
    shelf: BiquadCoeffs,
    hp: BiquadCoeffs,
    l_shelf: BiquadState,
    r_shelf: BiquadState,
    l_hp: BiquadState,
    r_hp: BiquadState,
    block_frames: usize,
    block_count: usize,
    block_energy_sum: f64,
    gated_blocks: u64,
    gated_energy_sum: f64,
    cached_gain: f32,
}

impl SoundCheckMeter {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(8000);
        Self {
            sample_rate: sr,
            shelf: bs1770_shelf_coeffs(sr),
            hp: bs1770_highpass_coeffs(sr),
            l_shelf: BiquadState::default(),
            r_shelf: BiquadState::default(),
            l_hp: BiquadState::default(),
            r_hp: BiquadState::default(),
            block_frames: ((sr as usize) / 10).max(1), // 100 ms blocks
            block_count: 0,
            block_energy_sum: 0.0,
            gated_blocks: 0,
            gated_energy_sum: 0.0,
            cached_gain: 1.0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        let sr = sample_rate.max(8000);
        if sr != self.sample_rate {
            *self = Self::new(sr);
        }
    }

    pub fn reset(&mut self) {
        self.l_shelf.reset();
        self.r_shelf.reset();
        self.l_hp.reset();
        self.r_hp.reset();
        self.block_count = 0;
        self.block_energy_sum = 0.0;
        self.gated_blocks = 0;
        self.gated_energy_sum = 0.0;
        self.cached_gain = 1.0;
    }

    /// Feeds one stereo frame (pre-volume, pre-EQ) and returns the current estimated Sound Check gain.
    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> f32 {
        let l1 = self.l_shelf.process(&self.shelf, f64::from(left));
        let r1 = self.r_shelf.process(&self.shelf, f64::from(right));
        let l2 = self.l_hp.process(&self.hp, l1);
        let r2 = self.r_hp.process(&self.hp, r1);

        self.block_energy_sum += l2 * l2 + r2 * r2;
        self.block_count += 1;

        if self.block_count >= self.block_frames {
            let block_mean = self.block_energy_sum / (self.block_count as f64);
            self.block_energy_sum = 0.0;
            self.block_count = 0;

            if block_mean > 0.0 {
                let block_lufs = -0.691 + 10.0 * block_mean.log10();
                if block_lufs >= SILENCE_GATE_LUFS {
                    self.gated_blocks += 1;
                    self.gated_energy_sum += block_mean;
                    if self.gated_blocks >= MIN_MEASUREMENT_BLOCKS {
                        let integrated_mean = self.gated_energy_sum / (self.gated_blocks as f64);
                        let integrated_lufs = (-0.691 + 10.0 * integrated_mean.log10()) as f32;
                        self.cached_gain = loudness_db_to_gain(integrated_lufs);
                    }
                }
            }
        }

        self.cached_gain
    }

    #[inline]
    pub fn current_gain(&self) -> f32 {
        self.cached_gain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_loudness_maps_to_minus_16_lufs() {
        assert!((loudness_db_to_gain(-16.0) - 1.0).abs() < 1e-6);
        assert!((loudness_db_to_gain(-10.0) - 0.5011872).abs() < 1e-4);
        assert!((loudness_db_to_gain(-22.0) - 1.9952623).abs() < 1e-4);
        assert_eq!(loudness_db_to_gain(f32::NAN), 1.0);
    }

    #[test]
    fn meter_attenuates_full_scale_sine() {
        let sr = 48000;
        let mut meter = SoundCheckMeter::new(sr);
        let freq = 1000.0f64;
        for i in 0..(sr as usize) {
            let s = (2.0 * PI * freq * (i as f64) / (sr as f64)).sin() as f32;
            meter.process_frame(s, s);
        }
        // Full-scale 1 kHz stereo sine is ~0 dBFS -> well above -16 LUFS, so gain < 0.25
        assert!(meter.current_gain() < 0.25, "gain={}", meter.current_gain());
    }
}
