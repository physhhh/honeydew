//! Vital's lookup layer, ported 1:1 from `src/synthesis/lookups/` and `src/common/fourier_transform.h`.
//!
//! This is the bottom of the port: the wavetables everything else reads. The C++ originals are
//! `WaveFrame` (`wave_frame.{h,cpp}`, 2048-sample frames carried in both domains) and `Wavetable`
//! (`wavetable.{h,cpp}`, a stack of frames plus its per-harmonic copies). Names, constants and the
//! order of operations follow the originals so the two can be read side by side;
//! [`docs/vital-port.md`](../../../docs/vital-port.md) keeps the mapping table and what is still missing.
//!
//! Deviations, all documented where they happen: Vital carries four voices per `poly_float` (SIMD); this
//! port is scalar until the voice layer lands; and the FFT is our own instead of IPPS/JUCE/vDSP, written
//! to the same conventions (see [`fft`]).

pub mod distortion;
pub mod envelope;
pub mod fft;
pub mod filter;
pub mod lfo;
pub mod oscillator;
pub mod spectral;
pub mod wave_frame;
pub mod wavetable;
pub mod wavetable_creator;

pub use oscillator::{
    cents_to_ratio, midi_note_to_frequency, phase_increment, power_scale, set_phase_inc_mults, Phase,
    PhaseIncrements, StackStyle,
};
pub use wave_frame::{predefined, Shape, WaveFrame};
pub use wavetable::{Wavetable, WavetableData};

/// `WaveFrame::kWaveformBits`: a frame is 2^11 samples.
pub const FRAME_BITS: usize = 11;
/// `WaveFrame::kWaveformSize`.
pub const FRAME_SIZE: usize = 1 << FRAME_BITS;
/// Vital's default for a frame that has no rate of its own (`kDefaultSampleRate`).
pub const DEFAULT_SAMPLE_RATE: f32 = 44100.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// The pieces so far, end to end: a unison oscillator's output through the digital SVF, which is the shortest
    /// chain Vital's voice runs.
    #[test]
    fn an_oscillator_through_the_filter_is_a_tone() {
        let table = Wavetable::new(4);
        let mut stack = oscillator::VoiceStack::new(57.0, 48000.0, 4, 20.0, 1.0, StackStyle::Normal);
        let coefficients = filter::setup(filter::FilterSettings {
            midi_cutoff: 69.0,
            resonance_percent: 0.2,
            drive: 1.0,
            gain: 0.0,
            pass_blend: 0.0,
            sample_rate: 48000.0,
        }, filter::Style::Db12);
        let mut svf = filter::DigitalSvf::new();
        let raw = stack.render(&table, 0.0, 12000);
        let filtered: Vec<f32> = raw
            .iter()
            .map(|sample| svf.process(*sample, &coefficients, filter::Style::Db12))
            .collect();
        assert!(filtered.iter().all(|s| s.is_finite()));
        let rms = (filtered.iter().map(|s| s * s).sum::<f32>() / filtered.len() as f32).sqrt();
        assert!(rms > 0.001, "silent: {rms}");
        // The low-pass takes the top off: the filtered signal's peak is no higher than the raw one's.
        let raw_peak = raw.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let filtered_peak = filtered.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(filtered_peak <= raw_peak + 0.2, "{filtered_peak} against {raw_peak}");
    }
}
