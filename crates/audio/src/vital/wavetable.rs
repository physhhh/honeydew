//! `vital::Wavetable`, ported from `src/synthesis/lookups/wavetable.{h,cpp}`: a stack of [`WaveFrame`]s
//! plus the per-harmonic copies the oscillator reads while a note moves between frames.
//!
//! The original keeps its tables in a `WavetableData` that producer threads swap in atomically
//! (`active_audio_data_`); this port keeps the same split — a [`WavetableData`] the oscillator borrows, and
//! the owning [`Wavetable`] that builds it — but without the atomic swap, because the first slice has no
//! editing thread yet.

use super::wave_frame::{predefined, Shape, WaveFrame};
use super::{DEFAULT_SAMPLE_RATE, FRAME_SIZE};

/// `Wavetable::kFrequencyBins`.
pub const FREQUENCY_BINS: usize = super::FRAME_BITS;
/// `Wavetable::kNumHarmonics = kWaveformSize / 2 + 1`.
pub const NUM_HARMONICS: usize = FRAME_SIZE / 2 + 1;

/// A frame's spectrum, as the table keeps it for the morphs that read a *neighbouring* frame: each harmonic's
/// amplitude and the angle its phase sits at. `amplitudes[i − 1]` and `phases[i − 1]` are harmonic `i`'s pair, so the
/// bin the frame holds is `amplitude · (cos, sin)` of the angle.
///
/// Vital keeps four arrays in `WavetableData` (`frequency_amplitudes`, `normalized_frequencies`, both packed
/// `poly_float`); this port stores the angle where the original stores the unit-vector pair — the same direction in
/// 4 B instead of 8, rebuilt with a `sin_cos` where a morph reads it. The one place the original's pair is not unit
/// is the cross-frame phase alignment's straight-line blend, which only ever lands on harmonics whose amplitude is
/// below the 0.1 floor — so unitising on read is inaudible there.
#[derive(Clone, Default)]
pub struct FrameSpectrum {
    /// The DC bin's amplitude, and the angle its pair points along.
    pub dc_amplitude: f32,
    pub dc_phase: f32,
    pub amplitudes: Vec<f32>,
    pub phases: Vec<f32>,
}

impl FrameSpectrum {
    /// An empty spectrum: every harmonic silent, at phase zero.
    fn new() -> Self {
        // The harmonics the frames hold: bins 1 to `FRAME_SIZE − 1`, as `amplitudes` in the morphs counts them.
        let harmonics = FRAME_SIZE - 1;
        Self {
            dc_amplitude: 0.0,
            dc_phase: 0.0,
            amplitudes: vec![0.0; harmonics],
            phases: vec![0.0; harmonics],
        }
    }

    /// `read_spectrum`: fills the slices from a frame whose spectrum is current.
    fn read(&mut self, frame: &WaveFrame) {
        let bins = frame.frequency_domain.len() / 2;
        let (dc_re, dc_im) = (frame.frequency_domain[0], frame.frequency_domain[1]);
        self.dc_amplitude = (dc_re * dc_re + dc_im * dc_im).sqrt();
        self.dc_phase = dc_im.atan2(dc_re);
        let n = (bins - 1).min(self.amplitudes.len());
        for k in 1..=n {
            let (re, im) = (frame.frequency_domain[2 * k], frame.frequency_domain[2 * k + 1]);
            self.amplitudes[k - 1] = (re * re + im * im).sqrt();
            self.phases[k - 1] = im.atan2(re);
        }
        self.amplitudes[n..].fill(0.0);
        self.phases[n..].fill(0.0);
    }
}

/// `Wavetable::WavetableData`: what the oscillator reads, one frame a slot.
#[derive(Clone)]
pub struct WavetableData {
    pub num_frames: usize,
    pub frequency_ratio: f32,
    pub sample_rate: f32,
    pub version: i32,
    /// `wave_data[frame][sample]`.
    pub wave_data: Vec<Vec<f32>>,
    /// `frequency_amplitudes` and `normalized_frequencies`, one a frame: the spectra the skew and phase morphs read
    /// out of the frames they are not playing.
    pub spectra: Vec<FrameSpectrum>,
}

impl WavetableData {
    pub fn new(frames: usize, version: i32) -> Self {
        Self {
            num_frames: frames,
            frequency_ratio: 1.0,
            sample_rate: DEFAULT_SAMPLE_RATE,
            version,
            wave_data: vec![vec![0.0; FRAME_SIZE]; frames],
            spectra: (0..frames).map(|_| FrameSpectrum::new()).collect(),
        }
    }

    /// The spectrum of `frame`, kept current by [`Wavetable::rebuild_spectra`] or
    /// [`Wavetable::set_frame_spectrum`].
    pub fn spectrum(&self, frame: usize) -> &FrameSpectrum {
        &self.spectra[frame.min(self.num_frames.saturating_sub(1))]
    }
}

/// `vital::Wavetable`.
#[derive(Clone)]
pub struct Wavetable {
    max_frames: usize,
    name: String,
    author: String,
    data: WavetableData,
}

impl Wavetable {
    /// `Wavetable(max_frames)` with Vital's default one-frame table.
    pub fn new(max_frames: usize) -> Self {
        let mut table = Self {
            max_frames,
            name: String::new(),
            author: String::new(),
            data: WavetableData::new(max_frames.max(1), 0),
        };
        table.load_default();
        table
    }

    /// `loadDefaultWavetable`: a single sine frame (`loadDefaultWavetable` in the original fills the first
    /// frame with `PredefinedWaveFrames::kSin` and sets the count to one).
    pub fn load_default(&mut self) {
        let sine = predefined(Shape::Sin);
        self.data.wave_data[0].copy_from_slice(&sine.time_domain);
        self.data.num_frames = 1;
        self.rebuild_spectra();
    }

    /// `setNumFrames`, clamped to the table's capacity as the original's `setNumFrames` is.
    pub fn set_num_frames(&mut self, frames: usize) {
        let frames = frames.clamp(1, self.max_frames);
        self.data.num_frames = frames;
        for frame in &mut self.data.wave_data[..frames] {
            if frame.iter().all(|&v| v == 0.0) {
                frame.copy_from_slice(&predefined(Shape::Sin).time_domain);
            }
        }
        self.rebuild_spectra();
    }

    pub fn set_frequency_ratio(&mut self, ratio: f32) {
        self.data.frequency_ratio = ratio;
    }

    pub fn set_sample_rate(&mut self, rate: f32) {
        self.data.sample_rate = rate;
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn author(&self) -> &str {
        &self.author
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }

    pub fn set_author(&mut self, author: impl Into<String>) {
        self.author = author.into();
    }

    /// `getAllData`.
    pub fn data(&self) -> &WavetableData {
        &self.data
    }

    /// Fills frame `index`'s spectrum from a frame whose frequency domain the caller has already computed — the
    /// app-thread half of what Vital's `WavetableCreator` does when it commits a table.
    pub fn set_frame_spectrum(&mut self, index: usize, frame: &WaveFrame) {
        if let Some(spectrum) = self.data.spectra.get_mut(index) {
            spectrum.read(frame);
        }
    }

    /// Recomputes every frame's spectrum from its samples, transforming each one. Off the audio thread, as the table
    /// is built there; the audio thread only reads what this left.
    pub fn rebuild_spectra(&mut self) {
        let mut transform = super::fft::Transform::new(FRAME_SIZE);
        let mut data = vec![0.0; 2 * FRAME_SIZE];
        let mut frame = WaveFrame::new();
        for index in 0..self.data.num_frames {
            frame.time_domain.copy_from_slice(&self.data.wave_data[index]);
            frame.to_frequency_domain_with(&mut transform, &mut data);
            self.data.spectra[index].read(&frame);
        }
    }

    /// `postProcess`: with a positive span every frame's samples and amplitudes are scaled to a span of 2; either way
    /// the unit vectors are then aligned across the frames — each harmonic walks from the last frame whose amplitude
    /// was audible (the original's `kMinAmplitudePhase` 0.1), so the table interpolates through phases that agree.
    pub fn post_process(&mut self, max_span: f32) {
        const MIN_AMPLITUDE_PHASE: f32 = 0.1;
        let num_frames = self.data.num_frames;
        if max_span > 0.0 {
            let scale = 2.0 / max_span;
            for frame in 0..num_frames {
                for sample in &mut self.data.wave_data[frame] {
                    *sample *= scale;
                }
                let spectrum = &mut self.data.spectra[frame];
                for amplitude in &mut spectrum.amplitudes {
                    *amplitude *= scale;
                }
                spectrum.dc_amplitude *= scale;
            }
        }
        // The DC pair first: the same walk, over the pair beside the harmonic slices.
        let mut last: Option<(usize, f32)> = None;
        for w in 0..num_frames {
            if self.data.spectra[w].dc_amplitude > MIN_AMPLITUDE_PHASE {
                let current = self.data.spectra[w].dc_phase;
                if let Some((last_w, phase)) = last.as_mut() {
                    let delta = current - *phase;
                    for frame in *last_w + 1..w {
                        let t = (frame - *last_w) as f32 / (w - *last_w) as f32;
                        self.data.spectra[frame].dc_phase = *phase + delta * t;
                    }
                    (*last_w, *phase) = (w, current);
                } else {
                    // The original plants the first audible frame's walk at frame 0, whose own pair stays put.
                    last = Some((0, self.data.spectra[0].dc_phase));
                }
            }
        }
        if let Some((last_w, phase)) = last {
            for frame in last_w + 1..num_frames {
                self.data.spectra[frame].dc_phase = phase;
            }
        }
        // Then every harmonic's angle, the same walk.
        let harmonics = self.data.spectra[0].amplitudes.len();
        for i in 0..harmonics {
            let mut last: Option<(usize, f32)> = None;
            for w in 0..num_frames {
                if self.data.spectra[w].amplitudes[i] > MIN_AMPLITUDE_PHASE {
                    let current = self.data.spectra[w].phases[i];
                    if let Some((last_w, phase)) = last.as_mut() {
                        let delta = current - *phase;
                        for frame in *last_w + 1..w {
                            let t = (frame - *last_w) as f32 / (w - *last_w) as f32;
                            self.data.spectra[frame].phases[i] = *phase + delta * t;
                        }
                        (*last_w, *phase) = (w, current);
                    } else {
                        last = Some((0, self.data.spectra[0].phases[i]));
                    }
                }
            }
            if let Some((last_w, phase)) = last {
                for frame in last_w + 1..num_frames {
                    self.data.spectra[frame].phases[i] = phase;
                }
            }
        }
    }

    /// `clampFrame`: `min(frame, num_frames − 1)`.
    pub fn clamp_frame(&self, frame: i32) -> usize {
        (frame.max(0) as usize).min(self.data.num_frames - 1)
    }

    /// `getBuffer`.
    pub fn buffer(&self, frame: i32) -> &[f32] {
        &self.data.wave_data[self.clamp_frame(frame)]
    }

    /// `getFrequencyFloatBin`: `log2(1 / phase_increment)`.
    pub fn frequency_float_bin(phase_increment: f32) -> f32 {
        (1.0 / phase_increment).log2()
    }

    /// `getFrequencyBin`: `clamp(ilog2(1 / phase_increment), 0, kFrequencyBins − 1)`.
    pub fn frequency_bin(phase_increment: f32) -> usize {
        let num_waves = 1.0 / phase_increment;
        // `utils::ilog2`: the floor of the base-2 log, as an integer.
        let bin = if num_waves >= 1.0 {
            num_waves.log2().floor() as i32
        } else {
            -1
        };
        bin.clamp(0, FREQUENCY_BINS as i32 - 1) as usize
    }

    /// Loads `frame` (a whole [`WaveFrame`]) into slot `index`, as `WavetableCreator` does when it commits.
    pub fn set_frame(&mut self, index: usize, frame: &WaveFrame) {
        if index < self.data.num_frames {
            self.data.wave_data[index].copy_from_slice(&frame.time_domain);
        }
    }

    /// Reads slot `frame_index` at `phase` (0…1) with linear interpolation, which is what
    /// `Wavetable::getBuffer` + the oscillator's lookup do for the sample layer.
    pub fn sample(&self, frame_index: i32, phase: f32) -> f32 {
        let buffer = self.buffer(frame_index);
        let position = phase.rem_euclid(1.0) * FRAME_SIZE as f32;
        let index = position as usize % FRAME_SIZE;
        let fraction = position - position.floor();
        let a = buffer[index];
        let b = buffer[(index + 1) % FRAME_SIZE];
        a + (b - a) * fraction
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_table_is_one_sine_frame() {
        let table = Wavetable::new(8);
        assert_eq!(table.data().num_frames, 1);
        assert_eq!(table.clamp_frame(5), 0);
        // A unit cosine at phase 0, −1 at the halfway point.
        assert!((table.sample(0, 0.0) - 1.0).abs() < 5e-3);
        assert!((table.sample(0, 0.5) + 1.0).abs() < 5e-3);
        // Interpolating: a quarter cycle in, the cosine's slope carries it below zero.
        let quarter = table.sample(0, 0.25);
        assert!(quarter.abs() < 5e-3, "{quarter}");
    }

    #[test]
    fn frames_are_clamped_and_scalable() {
        let mut table = Wavetable::new(4);
        table.set_num_frames(3);
        assert_eq!(table.data().num_frames, 3);
        assert_eq!(table.clamp_frame(9), 2);
        // Past the capacity stays at the capacity, as the original's `setNumFrames` clamps.
        table.set_num_frames(99);
        assert_eq!(table.data().num_frames, 4);
    }

    #[test]
    fn the_frequency_bin_is_the_log_of_the_cycle_length() {
        // One cycle a sample is 2^0; two samples a cycle is 2^1.
        assert_eq!(Wavetable::frequency_bin(1.0), 0);
        assert_eq!(Wavetable::frequency_bin(0.5), 1);
        assert_eq!(Wavetable::frequency_bin(0.25), 2);
        // Anything slower than a whole frame per cycle tops out at the last bin.
        assert_eq!(Wavetable::frequency_bin(1.0 / 4096.0), FREQUENCY_BINS - 1);
        assert!((Wavetable::frequency_float_bin(0.5) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_frame_written_in_is_read_back_at_its_phases() {
        let mut table = Wavetable::new(4);
        table.set_num_frames(2);
        let saw = super::predefined(Shape::Saw);
        table.set_frame(1, &saw);
        let at = |phase: f32| table.sample(1, phase);
        // The original's two half ramps start a quarter frame in: −1 at phase 0.25, rising from there.
        assert!((at(0.25) + 1.0).abs() < 5e-3, "{}", at(0.25));
        assert!((at(0.5) + 0.5).abs() < 5e-3, "{}", at(0.5));
        for k in 0..8 {
            let (a, b) = (at(0.25 + k as f32 * 0.05), at(0.3 + k as f32 * 0.05));
            assert!(b > a, "the ramp rises: {a} then {b} at {k}");
        }
    }
}
