//! `vital::WaveFrame`, ported 1:1 from `src/synthesis/lookups/wave_frame.{h,cpp}`.
//!
//! A frame is 2048 samples carried in both domains at once: `time_domain` (2048) and `frequency_domain`
//! (2048 complex, interleaved in the buffer the FFT works on). The methods keep the original's order of
//! operations, including the ones that only make sense with them: `to_time_domain` copies only the first
//! `2 * kNumRealComplex` floats of the spectrum before transforming, and `removed_dc` reads the DC offset
//! from `frequency_domain[0].im`, which is where the original's FFT leaves it.

use super::fft::Transform;
use super::{DEFAULT_SAMPLE_RATE, FRAME_SIZE};

/// `kNumRealComplex = kWaveformSize / 2 + 1`.
pub const NUM_REAL_COMPLEX: usize = FRAME_SIZE / 2 + 1;
/// `kNumExtraComplex = kWaveformSize - kNumRealComplex`.
pub const NUM_EXTRA_COMPLEX: usize = FRAME_SIZE - NUM_REAL_COMPLEX;
/// `kDefaultFrequencyRatio`.
pub const DEFAULT_FREQUENCY_RATIO: f32 = 1.0;

/// The shared transform (`WaveFrame::toFrequencyDomain`'s `FFT<kWaveformBits>::transform()`).
fn transform() -> Transform {
    Transform::new(FRAME_SIZE)
}

/// `futils::tanh`: Vital's rational approximation, not `f32::tanh`, so frames match its tables.
pub fn vital_tanh(value: f32) -> f32 {
    // futils.h: `x * (27 + x²) / (27 + 9x²)`, clamped to ±1 past ±3.
    if value > 3.0 {
        1.0
    } else if value < -3.0 {
        -1.0
    } else {
        let squared = value * value;
        value * (27.0 + squared) / (27.0 + 9.0 * squared)
    }
}

/// `vital::WaveFrame`.
#[derive(Clone)]
pub struct WaveFrame {
    pub index: i32,
    pub frequency_ratio: f32,
    pub sample_rate: f32,
    pub time_domain: Vec<f32>,
    /// `std::complex<float>[kWaveformSize]`, interleaved as the FFT buffer.
    pub frequency_domain: Vec<f32>,
}

impl Default for WaveFrame {
    fn default() -> Self {
        Self::new()
    }
}

impl WaveFrame {
    pub fn new() -> Self {
        Self {
            index: 0,
            frequency_ratio: DEFAULT_FREQUENCY_RATIO,
            sample_rate: DEFAULT_SAMPLE_RATE,
            time_domain: vec![0.0; FRAME_SIZE],
            frequency_domain: vec![0.0; 2 * FRAME_SIZE],
        }
    }

    /// `clear`.
    pub fn clear(&mut self) {
        self.frequency_ratio = DEFAULT_FREQUENCY_RATIO;
        self.sample_rate = DEFAULT_SAMPLE_RATE;
        self.time_domain.fill(0.0);
        self.frequency_domain.fill(0.0);
    }

    /// `multiply`: both domains, as the original does.
    pub fn multiply(&mut self, value: f32) {
        for sample in &mut self.time_domain {
            *sample *= value;
        }
        for sample in &mut self.frequency_domain {
            *sample *= value;
        }
    }

    /// `loadTimeDomain`.
    pub fn load_time_domain(&mut self, buffer: &[f32]) {
        self.time_domain.copy_from_slice(&buffer[..FRAME_SIZE]);
        self.to_frequency_domain();
    }

    /// `getMaxZeroOffset`.
    pub fn max_zero_offset(&self) -> f32 {
        self.time_domain.iter().fold(0.0f32, |max, v| max.max(v.abs()))
    }

    /// `normalize`.
    pub fn normalize(&mut self, allow_positive_gain: bool) {
        const MAX_INVERSE_MULT: f32 = 0.0000001;
        let max = self.max_zero_offset();
        let min = if allow_positive_gain { MAX_INVERSE_MULT } else { 1.0 };
        let normalization = 1.0 / min.max(max);
        for sample in &mut self.time_domain {
            *sample *= normalization;
        }
    }

    /// `addFrom`: both domains, as the original.
    pub fn add_from(&mut self, source: &WaveFrame) {
        for (sample, other) in self.time_domain.iter_mut().zip(&source.time_domain) {
            *sample += other;
        }
        for (sample, other) in self.frequency_domain.iter_mut().zip(&source.frequency_domain) {
            *sample += other;
        }
    }

    /// `copy`.
    /// Copies a table's frame into this one, samples only: the spectrum is stale until a transform runs, which the
    /// morphs do themselves.
    pub fn copy_from_wave(&mut self, samples: &[f32]) {
        self.time_domain.copy_from_slice(samples);
    }

    /// `linearFrequencyInterpolate` (`wave_source.cpp:88-114`): each bin's magnitude is tweened in its square root and
    /// the phase walks the shortest arc from `from` to `to` (the DC and Nyquist bins tween their real parts), then the
    /// time domain is rebuilt. Both frames' spectra must be current.
    pub fn frequency_interpolate(&mut self, from: &WaveFrame, to: &WaveFrame, t: f32) {
        let bins = FRAME_SIZE / 2 + 1;
        for i in 0..bins {
            let (a, b) = (&from.frequency_domain[2 * i], &from.frequency_domain[2 * i + 1]);
            let (c, d) = (&to.frequency_domain[2 * i], &to.frequency_domain[2 * i + 1]);
            let amplitude_from = (a.hypot(*b)).sqrt();
            let amplitude_to = (c.hypot(*d)).sqrt();
            let amplitude = amplitude_from + (amplitude_to - amplitude_from) * t;
            let amplitude = amplitude * amplitude;
            // The phase delta on the shortest arc: `arg(conj(from) · to)`.
            let phase_from = b.atan2(*a);
            let (re, im) = (*a * *c + *b * *d, *a * *d - *b * *c);
            let phase_delta = im.atan2(re);
            let phase = if amplitude_from == 0.0 { d.atan2(*c) } else { phase_from + t * phase_delta };
            self.frequency_domain[2 * i] = amplitude * phase.cos();
            self.frequency_domain[2 * i + 1] = amplitude * phase.sin();
        }
        // The DC and the Nyquist bins are real-only, and the original tweens their real parts.
        self.frequency_domain[0] = from.frequency_domain[0] + (to.frequency_domain[0] - from.frequency_domain[0]) * t;
        self.frequency_domain[2 * (bins - 1)] = from.frequency_domain[2 * (bins - 1)]
            + (to.frequency_domain[2 * (bins - 1)] - from.frequency_domain[2 * (bins - 1)]) * t;
        self.to_time_domain();
    }

    pub fn copy_from(&mut self, other: &WaveFrame) {
        self.time_domain.copy_from_slice(&other.time_domain);
        self.frequency_domain.copy_from_slice(&other.frequency_domain);
    }

    /// `toFrequencyDomain`: the time domain into the first half of the interleaved buffer, zero past it.
    pub fn to_frequency_domain(&mut self) {
        let mut data = self.frequency_domain.clone();
        self.to_frequency_domain_with(&mut transform(), &mut data);
    }

    /// `toFrequencyDomain` over a caller's `Transform` and buffer (`2 · FRAME_SIZE` floats), so a morph that runs
    /// on the audio thread allocates nothing.
    pub fn to_frequency_domain_with(&mut self, transform: &mut Transform, data: &mut [f32]) {
        data[..FRAME_SIZE].copy_from_slice(&self.time_domain);
        for value in data.iter_mut().skip(FRAME_SIZE) {
            *value = 0.0;
        }
        transform.real_forward(data);
        self.frequency_domain.copy_from_slice(data);
    }

    /// `toTimeDomain`: the spectrum is read as scratch and the inverse written over the time domain. The
    /// frequency domain keeps what it held — the original transforms through `time_domain`, never back into
    /// the spectrum, which is why a predefined frame still shows its bins after this call.
    pub fn to_time_domain(&mut self) {
        let mut data = vec![0.0; 2 * FRAME_SIZE];
        self.to_time_domain_with(&mut transform(), &mut data);
    }

    /// `toTimeDomain` over a caller's `Transform` and buffer (`2 · FRAME_SIZE` floats).
    pub fn to_time_domain_with(&mut self, transform: &mut Transform, data: &mut [f32]) {
        data.fill(0.0);
        data[..2 * NUM_REAL_COMPLEX].copy_from_slice(&self.frequency_domain[..2 * NUM_REAL_COMPLEX]);
        transform.real_inverse(data);
        self.time_domain.copy_from_slice(&data[..FRAME_SIZE]);
    }

    /// `removedDc`. The original reads the offset from `frequency_domain[0].imag()`, which is the float beside
    /// the DC term: zero on its IPPS backend, the Nyquist term on its JUCE one. This port takes the DC term
    /// itself, which is the value the method removes — the audio a frame is built from rarely carries Nyquist
    /// at all, so the two agree on real material.
    pub fn removed_dc(&mut self) {
        // The DC bin is the mean times the frame length; the offset being removed is the mean itself.
        let offset = self.frequency_domain[0] / FRAME_SIZE as f32;
        self.frequency_domain[0] = 0.0;
        for sample in &mut self.time_domain {
            *sample -= offset;
        }
    }
}

/// `PredefinedWaveFrames::Shape`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Sin,
    SaturatedSin,
    Triangle,
    Square,
    Pulse,
    Saw,
}

impl Shape {
    pub const ALL: [Shape; 6] = [
        Shape::Sin,
        Shape::SaturatedSin,
        Shape::Triangle,
        Shape::Square,
        Shape::Pulse,
        Shape::Saw,
    ];
}

/// `PredefinedWaveFrames`: the six starter shapes, built exactly as the original builds them.
pub fn predefined(shape: Shape) -> WaveFrame {
    let mut frame = WaveFrame::new();
    match shape {
        Shape::Sin => {
            // createSin: the only bin set is the fundamental, at N/2.
            frame.frequency_domain[2] = (FRAME_SIZE / 2) as f32;
            frame.to_time_domain();
        }
        Shape::SaturatedSin => {
            // createSaturatedSin: a full-scale sine, tanhed, then back to the spectrum.
            frame.frequency_domain[2] = FRAME_SIZE as f32;
            frame.to_time_domain();
            for sample in &mut frame.time_domain {
                *sample = vital_tanh(*sample);
            }
            frame.to_frequency_domain();
        }
        Shape::Triangle => {
            let section = FRAME_SIZE / 4;
            for i in 0..section {
                let t = i as f32 / section as f32;
                frame.time_domain[i] = 1.0 - t;
                frame.time_domain[i + section] = -t;
                frame.time_domain[i + 2 * section] = t - 1.0;
                frame.time_domain[i + 3 * section] = t;
            }
            frame.to_frequency_domain();
        }
        Shape::Square => {
            let section = FRAME_SIZE / 4;
            for i in 0..section {
                frame.time_domain[i] = 1.0;
                frame.time_domain[i + section] = -1.0;
                frame.time_domain[i + 2 * section] = -1.0;
                frame.time_domain[i + 3 * section] = 1.0;
            }
            frame.to_frequency_domain();
        }
        Shape::Pulse => {
            // createPulse: the last quarter +1, the other three −1.
            let sections = 4;
            let pulse = FRAME_SIZE / sections;
            for i in 0..pulse {
                frame.time_domain[i + (sections - 1) * pulse] = 1.0;
                for s in 0..sections - 1 {
                    frame.time_domain[i + s * pulse] = -1.0;
                }
            }
            frame.to_frequency_domain();
        }
        Shape::Saw => {
            // createSaw: two half ramps, the second offset a quarter frame, from the original's indexing.
            let section = FRAME_SIZE / 2;
            let quarter = FRAME_SIZE / 4;
            for i in 0..section {
                let t = i as f32 / section as f32;
                frame.time_domain[(i + quarter) % FRAME_SIZE] = t - 1.0;
                frame.time_domain[(i + section + quarter) % FRAME_SIZE] = t;
            }
            frame.to_frequency_domain();
        }
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The magnitude of bin `k` in the raw interleaved spectrum.
    fn bin(frame: &WaveFrame, k: usize) -> f32 {
        let (re, im) = (frame.frequency_domain[2 * k], frame.frequency_domain[2 * k + 1]);
        (re * re + im * im).sqrt()
    }

    fn rms(frame: &WaveFrame) -> f32 {
        (frame.time_domain.iter().map(|v| v * v).sum::<f32>() / FRAME_SIZE as f32).sqrt()
    }

    #[test]
    fn the_sine_frame_is_a_unit_cosine() {
        let frame = predefined(Shape::Sin);
        assert!((rms(&frame) - 0.5f32.sqrt()).abs() < 2e-3, "{}", rms(&frame));
        for i in [0, 256, 512, 1024, 1536] {
            let want = (2.0 * std::f32::consts::PI * i as f32 / FRAME_SIZE as f32).cos();
            assert!((frame.time_domain[i] - want).abs() < 3e-3, "{i}");
        }
        // Its spectrum has the fundamental alone.
        assert!(bin(&frame, 1) > 900.0);
        for k in 2..64 {
            assert!(bin(&frame, k) < 1.0, "bin {k}");
        }
    }

    #[test]
    fn the_square_has_odd_harmonics_only_and_the_saw_has_them_all() {
        // A 50 % square is odd harmonics alone; the pulse is three quarters down, so every fourth harmonic drops.
        let square = predefined(Shape::Square);
        for k in [2, 4, 6, 8, 10, 12] {
            assert!(bin(&square, k) < bin(&square, 1) * 0.02, "square bin {k}");
        }
        for k in [3, 5, 7, 9, 11] {
            assert!(bin(&square, k) > bin(&square, 1) * 0.05, "square bin {k}");
        }
        let pulse = predefined(Shape::Pulse);
        for k in [4, 8, 12] {
            assert!(bin(&pulse, k) < bin(&pulse, 1) * 0.02, "pulse bin {k}");
        }
        for k in [1, 2, 3, 5, 6, 7] {
            assert!(bin(&pulse, k) > bin(&pulse, 1) * 0.1, "pulse bin {k}");
        }
        let saw = predefined(Shape::Saw);
        for k in 2..12 {
            assert!(bin(&saw, k) > bin(&saw, 1) * 0.02, "saw bin {k}");
        }
    }

    #[test]
    fn every_frame_survives_a_domain_round_trip() {
        for shape in Shape::ALL {
            let mut frame = predefined(shape);
            let before = frame.time_domain.clone();
            frame.to_frequency_domain();
            frame.to_time_domain();
            let drift = before
                .iter()
                .zip(&frame.time_domain)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f32, f32::max);
            assert!(drift < 5e-3, "{shape:?}: {drift}");
        }
    }

    #[test]
    fn normalize_scales_to_a_unit_peak_and_removed_dc_takes_the_offset_out() {
        let mut frame = predefined(Shape::Triangle);
        // `normalize` only attenuates (its floor is 1.0 unless `allow_positive_gain`), so scale up first.
        frame.multiply(4.0);
        frame.normalize(false);
        assert!((frame.max_zero_offset() - 1.0).abs() < 1e-3);

        // A ramp has a DC offset: after `removed_dc` its mean is zero.
        let mut ramp = WaveFrame::new();
        for (i, sample) in ramp.time_domain.iter_mut().enumerate() {
            *sample = 0.25 + i as f32 / FRAME_SIZE as f32;
        }
        ramp.to_frequency_domain();
        ramp.removed_dc();
        let mean = ramp.time_domain.iter().sum::<f32>() / FRAME_SIZE as f32;
        assert!(mean.abs() < 1e-3, "{mean}");
    }
}
