//! Vital's spectral morphs, ported from `src/synthesis/producers/spectral_morph.h` — the part the oscillator applies to
//! a frame's harmonic amplitudes before it reads them.
//!
//! The original works on its four-wide `poly_float` buffer, four harmonics a float, and rebuilds the waveform from the
//! morphed spectrum with its own Fourier transform. This port keeps the arithmetic and drops the packing: a spectrum is
//! a slice of harmonic amplitudes, `index 0` the fundamental, and the caller turns the result back into a frame.
//!
//! Ported here: [`smear`], [`low_pass`], [`high_pass`] and [`harmonic_scale`]. The remaining morphs (`shepard`,
//! `wavetable_skew`, `phase`, `even_odd_vocode`, `inharmonic_scale`, `random_amplitude`) need the packed buffer or the
//! random tables and come with them.

use super::fft::Transform;
use super::wavetable::{Wavetable, FREQUENCY_BINS as NUM_FREQUENCY_BINS, NUM_HARMONICS};
use super::wave_frame::WaveFrame;
use super::FRAME_SIZE;

/// `utils::interpolate`: `a + (b − a) · t`.
fn interpolate(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `out = amplitudes`, zero past whichever is shorter.
fn copy_in(amplitudes: &[f32], out: &mut [f32]) {
    let n = amplitudes.len().min(out.len());
    out[..n].copy_from_slice(&amplitudes[..n]);
    out[n..].fill(0.0);
}

/// `smearMorph`: each harmonic takes some of the one below it, so a spectrum's peaks broaden into a smear.
///
/// The original walks the amplitudes with a running value: `amplitude = interpolate(original, amplitude, smear)` and
/// then `amplitude *= (i + 0.25) / i`, which keeps the slope the same as it spreads.
pub fn smear(amplitudes: &[f32], smear: f32) -> Vec<f32> {
    let mut out = vec![0.0; amplitudes.len()];
    smear_into(amplitudes, smear, &mut out);
    out
}

/// [`smear`] into a caller's buffer.
pub fn smear_into(amplitudes: &[f32], smear: f32, out: &mut [f32]) {
    let smear = smear.clamp(0.0, 1.0);
    out.fill(0.0);
    if amplitudes.is_empty() || out.is_empty() {
        return;
    }
    out[0] = amplitudes[0] * (1.0 - smear);
    let mut amplitude = out[0];
    for i in 1..amplitudes.len().min(out.len()) {
        amplitude = interpolate(amplitudes[i], amplitude, smear);
        out[i] = amplitude;
        // The original's slope correction, in its own order: multiply after writing.
        amplitude *= (i as f32 + 0.25) / i as f32;
    }
}

/// `lowPassMorph`: harmonics above the cutoff go, the one at it is faded by where the cutoff falls between two.
///
/// `cutoff_t` is the morph's knob, `0…1`; the original maps it as `2^((kFrequencyBins − 1) · t) + 1` harmonics.
pub fn low_pass(amplitudes: &[f32], cutoff_t: f32) -> Vec<f32> {
    let mut out = amplitudes.to_vec();
    low_pass_into(amplitudes, cutoff_t, &mut out);
    out
}

/// [`low_pass`] into a caller's buffer.
pub fn low_pass_into(amplitudes: &[f32], cutoff_t: f32, out: &mut [f32]) {
    let cutoff = 2f32.powf(10.0 * cutoff_t) + 1.0;
    copy_in(amplitudes, out);
    for (i, value) in out.iter_mut().enumerate() {
        let position = i as f32 + 1.0;
        if position > cutoff + 1.0 {
            *value = 0.0;
        } else if position > cutoff {
            // Between the last whole harmonic and the next: fade, as the original's `last_mult` does.
            *value *= 1.0 - (position - cutoff);
        }
    }
}

/// `highPassMorph`: the mirror of [`low_pass`], keeping what it drops.
pub fn high_pass(amplitudes: &[f32], cutoff_t: f32) -> Vec<f32> {
    let mut out = amplitudes.to_vec();
    high_pass_into(amplitudes, cutoff_t, &mut out);
    out
}

/// [`high_pass`] into a caller's buffer.
pub fn high_pass_into(amplitudes: &[f32], cutoff_t: f32, out: &mut [f32]) {
    let cutoff = 2f32.powf(10.0 * cutoff_t);
    copy_in(amplitudes, out);
    for (i, value) in out.iter_mut().enumerate() {
        let position = i as f32 + 1.0;
        if position < cutoff {
            *value = 0.0;
        } else if position > cutoff && position < cutoff + 1.0 {
            *value *= position - cutoff;
        }
    }
}

/// `harmonicScaleMorph`: the spectrum stretched over the harmonic series, so a harmonic's energy moves up by the
/// scale. `scale` of 1 leaves it alone; `2` moves every harmonic to twice its index.
pub fn harmonic_scale(amplitudes: &[f32], scale: f32) -> Vec<f32> {
    let mut out = vec![0.0; amplitudes.len()];
    harmonic_scale_into(amplitudes, scale, &mut out);
    out
}

/// [`harmonic_scale`] into a caller's buffer.
pub fn harmonic_scale_into(amplitudes: &[f32], scale: f32, out: &mut [f32]) {
    out.fill(0.0);
    if scale <= 0.0 {
        return;
    }
    for (i, &value) in amplitudes.iter().enumerate() {
        let target = ((i + 1) as f32 * scale).round() as usize;
        if target >= 1 && target <= out.len() {
            out[target - 1] += value;
        }
    }
}

/// Which of the ported morphs to apply to a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MorphKind {
    Smear,
    LowPass,
    HighPass,
    HarmonicScale,
    /// `wavetableSkewMorph`: every harmonic reads a different frame of the table, so the spectrum skews sideways as
    /// the knob turns. Needs the table, so it comes through [`skew_frame_with`], not [`morph_frame_with`].
    Skew,
    /// `phaseMorph`: rotates each harmonic's phase by an angle that grows with its distance from the middle of the
    /// spectrum, leaving every amplitude where it was. Reads its own frame's spectrum, so it comes through
    /// [`phase_frame_with`].
    Phase,
    /// `inharmonicScaleMorph`: pushes each harmonic to a fractional position that grows with its octave, splitting its
    /// energy between the two whole harmonics it falls between. Reads its own frame's spectrum, so it comes through
    /// [`inharmonic_frame_with`].
    Inharmonic,
    /// `shepardMorph`: a Shepard step — every even harmonic cross-fades with the harmonic an octave below it (its
    /// half), and the odd ones fade out, so the whole spectrum slides up an octave while it keeps the same notes.
    /// Reads its own frame's spectrum, so it comes through [`shepard_frame_with`].
    Shepard,
    /// `evenOddVocodeMorph` with the vocode's reach: `shift = 2^(−4 · amount)`, identity at no amount.
    Vocode,
    /// `evenOddVocodeMorph` with the formant scale's reach: `shift = 2^(−2 · amount)`, identity at no amount.
    FormScale,
    /// `randomAmplitudeMorph`: scales each harmonic by a stage of seeded noise, blended stage to stage as the amount
    /// turns. Needs the random stages, so it comes through [`random_frame_with`].
    Random,
}

/// The buffers a morph needs, reused across calls so a morph on the audio thread allocates nothing: the transform,
/// its interleaved work buffer, and the harmonic magnitudes before and after.
pub struct MorphScratch {
    transform: Transform,
    data: Vec<f32>,
    amplitudes: Vec<f32>,
    morphed: Vec<f32>,
}

impl Default for MorphScratch {
    fn default() -> Self {
        Self::new()
    }
}

impl MorphScratch {
    pub fn new() -> Self {
        // The amplitude buffers cover every harmonic [`amplitudes`] reads: the bins from 1 to `FRAME_SIZE - 1`.
        let harmonics = FRAME_SIZE - 1;
        Self {
            transform: Transform::new(FRAME_SIZE),
            data: vec![0.0; 2 * FRAME_SIZE],
            amplitudes: vec![0.0; harmonics],
            morphed: vec![0.0; harmonics],
        }
    }

}

/// A frame's harmonic amplitudes, from its spectrum: `index 0` the fundamental.
fn amplitudes(frame: &crate::vital::wave_frame::WaveFrame, out: &mut [f32]) {
    let bins = frame.frequency_domain.len() / 2;
    let n = (bins - 1).min(out.len());
    for k in 1..=n {
        let (re, im) = (frame.frequency_domain[2 * k], frame.frequency_domain[2 * k + 1]);
        out[k - 1] = (re * re + im * im).sqrt();
    }
    out[n..].fill(0.0);
}

/// Writes `magnitudes` back over the frame's spectrum, keeping each bin's phase.
fn write_amplitudes(frame: &mut WaveFrame, magnitudes: &[f32]) {
    for (i, &magnitude) in magnitudes.iter().enumerate() {
        let k = i + 1;
        if 2 * k + 1 >= frame.frequency_domain.len() {
            break;
        }
        let (re, im) = (frame.frequency_domain[2 * k], frame.frequency_domain[2 * k + 1]);
        let current = (re * re + im * im).sqrt();
        if current > 1e-12 {
            let scale = magnitude / current;
            frame.frequency_domain[2 * k] = re * scale;
            frame.frequency_domain[2 * k + 1] = im * scale;
        } else if magnitude > 0.0 {
            // A harmonic the frame had nothing at (the harmonic scale's fresh slots): write it at phase zero.
            frame.frequency_domain[2 * k] = magnitude;
            frame.frequency_domain[2 * k + 1] = 0.0;
        }
    }
}

/// Applies a morph to `frame` in place: out to the spectrum, morph the harmonics, back to the time domain — the round
/// trip Vital's oscillator makes each time its morph changes.
///
/// `harmonic_scale` re-indexes harmonics, so it needs the magnitudes rather than a per-bin gain; the other three are
/// per-bin gains and keep every phase.
pub fn morph_frame(frame: &mut WaveFrame, kind: MorphKind, amount: f32) {
    morph_frame_with(frame, kind, amount, &mut MorphScratch::new());
}

/// `kNumOscillatorWaveFrames − 1` = 257 − 1 = **256** (`common/synth_constants.h:27` declares the 257;
/// `spectral_morph.h:149` takes one off it). Both places it appears here are the skew's: as the divisor of the playing
/// index (`base_t = index / MAX`) and as the multiplier that turns a position back into a frame
/// (`shifted = (1 − |v|) · MAX`). Off by one and every harmonic reads the wrong frame — see
/// `the_skew_travel_is_vitals_two_hundred_and_fifty_six`.
pub const MAX_OSCILLATOR_FRAMES: f32 = 256.0;

/// `wavetableSkewMorph` (`spectral_morph.h:132-176`): each harmonic's amplitude and phase are read from a frame of the
/// table chosen by the harmonic's own position, so the spectrum skews while the frame it writes stays the one being
/// played.
///
/// For harmonic `i` the frame index is
/// `(1 − |1 − mod((base_t + shift · log2(i) / kFrequencyBins) · 0.5) · 2|) · max_frame`, interpolated between the two
/// frames it falls between — `log2(i)` is what makes the skew denser up the harmonic series. `base_t` is the played
/// frame over `max_frame`, so on frame 0 every harmonic reads frame 0 and the morph is the identity there.
///
/// Reads `table`'s spectra; writes `frame`'s frequency domain directly (no forward transform, unlike the other morphs)
/// and transforms it back through `scratch`. A one-frame table has no neighbour to read, so the frame is left alone.
pub fn skew_frame_with(
    table: &Wavetable,
    wavetable_index: usize,
    frame: &mut WaveFrame,
    amount: f32,
    scratch: &mut MorphScratch,
) {
    let data = table.data();
    let num_frames = data.num_frames;
    if num_frames <= 1 {
        return;
    }
    let last_harmonic = (NUM_HARMONICS - 2).min(scratch.amplitudes.len());
    let own = data.spectrum(wavetable_index.min(num_frames - 1));
    frame.frequency_domain.fill(0.0);
    let (dc_sin, dc_cos) = own.dc_phase.sin_cos();
    frame.frequency_domain[0] = own.dc_amplitude * dc_cos;
    frame.frequency_domain[1] = own.dc_amplitude * dc_sin;
    let base_t = wavetable_index as f32 / MAX_OSCILLATOR_FRAMES;
    let bins = NUM_FREQUENCY_BINS as f32;
    for i in 1..=last_harmonic {
        let shift_scale = (i as f32).log2() / bins;
        // `utils::mod` is the fractional part, sign kept, as `modff` gives it.
        let travel = (base_t + amount * shift_scale) * 0.5;
        let base_value = 1.0 - (travel - travel.trunc()) * 2.0;
        let shifted = (1.0 - base_value.abs()) * MAX_OSCILLATOR_FRAMES;
        let from = (shifted as usize).min(num_frames - 2);
        let t = (shifted - from as f32).min(1.0);
        let to = from + 1;
        let (a, b) = (data.spectrum(from), data.spectrum(to));
        let k = i - 1;
        let amplitude = interpolate(a.amplitudes[k], b.amplitudes[k], t);
        // The unit pair rebuilt from the angle, then blended in a straight line as the original blends its pairs.
        let (a_sin, a_cos) = a.phases[k].sin_cos();
        let (b_sin, b_cos) = b.phases[k].sin_cos();
        let re = interpolate(a_cos, b_cos, t);
        let im = interpolate(a_sin, b_sin, t);
        frame.frequency_domain[2 * i] = amplitude * re;
        frame.frequency_domain[2 * i + 1] = amplitude * im;
    }
    frame.to_time_domain_with(&mut scratch.transform, &mut scratch.data);
}

/// `phaseMorph`'s `kCenterMorph`: the harmonic the rotation is centred on, so the ones far from it move most.
pub const PHASE_CENTER: f32 = 24.0;

/// `phaseMorph` (`spectral_morph.h:184-222`): every harmonic keeps its amplitude and is rotated by
/// `mod(((index − kCenterMorph)² · amount − (kCenterMorph − 1)² · amount) · 0.5/π)` turns, `index` counting from the
/// fundamental — so the rotation grows with the distance from harmonic 24 and the two harmonics at `index 1` and
/// `index 47` (the fundamental's neighbours of the centre) do not move at all. Amplitudes are untouched, so the wave
/// keeps its spectrum and only its shape over time changes.
///
/// The original rotates a packed `(re, im)` pair by writing `(re·cos − im·sin, re·sin + im·cos)` out of two lanes
/// (`shift = sin1(phase)`, the quarter-turn offset lane giving the cosine); this is the same rotation written plainly.
/// `mod` is `modff` — the sign survives — which is what makes the rotation turn the way the knob says.
pub fn phase_frame_with(
    table: &Wavetable,
    wavetable_index: usize,
    frame: &mut WaveFrame,
    amount: f32,
    scratch: &mut MorphScratch,
) {
    let data = table.data();
    let own = data.spectrum(wavetable_index.min(data.num_frames.saturating_sub(1)));
    frame.frequency_domain.fill(0.0);
    let (dc_sin, dc_cos) = own.dc_phase.sin_cos();
    frame.frequency_domain[0] = own.dc_amplitude * dc_cos;
    frame.frequency_domain[1] = own.dc_amplitude * dc_sin;
    let last_harmonic = (NUM_HARMONICS - 2).min(own.amplitudes.len());
    let offset = -(PHASE_CENTER - 1.0) * (PHASE_CENTER - 1.0) * amount;
    let scale = 0.5 / std::f32::consts::PI;
    for i in 1..=last_harmonic {
        let index = (i - 1) as f32;
        let delta_center = (index - PHASE_CENTER) * (index - PHASE_CENTER) * amount + offset;
        // `utils::mod`: the fractional part, sign kept, as `modff` gives it.
        let turns = delta_center * scale;
        let turns = turns - turns.trunc();
        let angle = std::f32::consts::TAU * turns;
        let (sin, cos) = angle.sin_cos();
        let k = i - 1;
        let amplitude = own.amplitudes[k];
        let (unit_sin, unit_cos) = own.phases[k].sin_cos();
        frame.frequency_domain[2 * i] = amplitude * (unit_cos * cos - unit_sin * sin);
        frame.frequency_domain[2 * i + 1] = amplitude * (unit_cos * sin + unit_sin * cos);
    }
    frame.to_time_domain_with(&mut scratch.transform, &mut scratch.data);
}

/// `inharmonicScaleMorph`'s ceiling: `kMaxInharmonicScale`, the multiplier the full knob reaches.
pub const MAX_INHARMONIC_SCALE: f32 = 12.0;

/// `kSkewScale`: the skew morph's travel at the full knob, squared on the way in, as the original's `v² · kSkewScale`.
pub const SKEW_SCALE: f32 = 16.0;

/// `kPhaseDisperseScale`: the phase morph's rotation at the full knob, bipolar.
pub const PHASE_DISPERSE_SCALE: f32 = 0.05;

/// `inharmonicScaleMorph` (`spectral_morph.h:389-441`): harmonic `h` moves to
/// `max(1, mult^(log2(h) / (kFrequencyBins − 1)) · (h − 1) + 1)` and its amplitude is split between the two whole
/// harmonics either side of that position, so the series stops being whole-numbered — the further up the harmonic, the
/// further it travels (`pitch drift` is what the original calls it).
///
/// `mult` is `2^(24 · amount)`: `1` at no amount (nothing moves), `2^12` at full, which is `kMaxInharmonicScale`'s
/// reach through the `1 / 10` exponent. Vital centres that travel on the middle of a bipolar knob
/// (`setPowerDistortionValues`'s `2^((v − 0.5) · 2 · 12)`); this port's morph amounts all read `0` as the identity, so
/// the same reach sits on `0…1` here, as `harmonic_scale`'s does.
pub fn inharmonic_frame_with(
    table: &Wavetable,
    wavetable_index: usize,
    frame: &mut WaveFrame,
    amount: f32,
    scratch: &mut MorphScratch,
) {
    let data = table.data();
    let num_frames = data.num_frames;
    let own = data.spectrum(wavetable_index.min(num_frames.saturating_sub(1)));
    let last_harmonic = (NUM_HARMONICS - 2).min(own.amplitudes.len());
    let mult = (MAX_INHARMONIC_SCALE * amount).exp2();
    // Two accumulators, reused: the shifted position of one harmonic lands between two whole ones, so bins gather
    // from their neighbours before the frame is written.
    let (real, imag) = (&mut scratch.amplitudes, &mut scratch.morphed);
    real.fill(0.0);
    imag.fill(0.0);
    let scale = 1.0 / (NUM_FREQUENCY_BINS - 1) as f32;
    for h in 1..=last_harmonic {
        let index = h as f32;
        let shift = mult.powf(index.log2() * scale);
        let shifted = (shift * (index - 1.0) + 1.0).max(1.0);
        let dest = shifted as usize;
        if dest + 1 >= real.len() {
            break;
        }
        let t = shifted - dest as f32;
        let amplitude = own.amplitudes[h - 1];
        let (sin, cos) = own.phases[h - 1].sin_cos();
        let (re, im) = (cos, sin);
        let (low, high) = ((1.0 - t) * amplitude, t * amplitude);
        real[dest] += low * re;
        imag[dest] += low * im;
        real[dest + 1] += high * re;
        imag[dest + 1] += high * im;
    }
    frame.frequency_domain.fill(0.0);
    let (dc_sin, dc_cos) = own.dc_phase.sin_cos();
    frame.frequency_domain[0] = own.dc_amplitude * dc_cos;
    frame.frequency_domain[1] = own.dc_amplitude * dc_sin;
    for h in 1..=last_harmonic.min(real.len() - 1) {
        frame.frequency_domain[2 * h] = real[h];
        frame.frequency_domain[2 * h + 1] = imag[h];
    }
    frame.to_time_domain_with(&mut scratch.transform, &mut scratch.data);
}

/// `shepardMorph`'s amplitude gate: the two harmonics blend their phases on the shortest arc only while their
/// amplitudes are within a factor of two of each other; further apart, their unit vectors blend in a straight line.
pub const SHEPARD_MIN_AMPLITUDE_RATIO: f32 = 2.0;
const SHEPARD_MIN_AMPLITUDE_ADD: f32 = 0.001;

/// `shepardMorph` (`spectral_morph.h:71-130`): the Shepard step. The odd harmonics keep their pairs, scaled by
/// `1 − shift`; every even harmonic `h` blends its amplitude and phase with the harmonic `h / 2` (one octave below)
/// by `shift`, so at no amount nothing has moved, at the full amount the spectrum has doubled its frequency and the
/// timbre has not changed.
///
/// The original writes the odd pass as packed lanes masked by `kSecondMask` and the even pass from the mono arrays
/// (`phases[2i]` holds the angle of harmonic `i`, `amplitudes[2i]` its amplitude duplicated into both slots); the
/// port has one angle a harmonic to recover from its unit vector, so the two passes are plain loops. The phase blend
/// is `mod(phase + 0.75) − 0.5` and `mod(phase + 0.5) − 0.5` through a turn-based sine — the quarter-turn offset
/// turning one into the cosine — which is a rotation of the unit vector to the blended angle, wrapped to the shortest
/// arc by `wraps = (int(delta) + 1) / 2` (C++ integer division, truncating).
pub fn shepard_frame_with(
    table: &Wavetable,
    wavetable_index: usize,
    frame: &mut WaveFrame,
    shift: f32,
    scratch: &mut MorphScratch,
) {
    let data = table.data();
    let own = data.spectrum(wavetable_index.min(data.num_frames.saturating_sub(1)));
    let last_harmonic = (NUM_HARMONICS - 2).min(own.amplitudes.len());
    frame.frequency_domain.fill(0.0);
    // The odd harmonics: their pairs scaled by how far the octave slide has gone.
    let regular_amount = 1.0 - shift;
    for h in (1..=last_harmonic).step_by(2) {
        let k = h - 1;
        let amplitude = own.amplitudes[k] * regular_amount;
        let (sin, cos) = own.phases[k].sin_cos();
        frame.frequency_domain[2 * h] = amplitude * cos;
        frame.frequency_domain[2 * h + 1] = amplitude * sin;
    }
    // The even harmonics (and the DC, which blends with itself): cross-fade with the harmonic one octave below.
    for h in (0..=last_harmonic).step_by(2) {
        if h == 0 {
            // The DC has no octave below it: its blend is itself, and its pair lives beside the harmonic slices.
            let (dc_sin, dc_cos) = own.dc_phase.sin_cos();
            frame.frequency_domain[0] = own.dc_amplitude * dc_cos;
            frame.frequency_domain[1] = own.dc_amplitude * dc_sin;
            continue;
        }
        let (fundamental_k, shepard_k) = (h - 1, h / 2 - 1);
        let (fundamental_amplitude, shepard_amplitude) = (own.amplitudes[fundamental_k], own.amplitudes[shepard_k]);
        let amplitude =
            fundamental_amplitude + (shepard_amplitude - fundamental_amplitude) * shift;
        let ratio = (fundamental_amplitude + SHEPARD_MIN_AMPLITUDE_ADD)
            / (shepard_amplitude + SHEPARD_MIN_AMPLITUDE_ADD);
        let (real, imag) = if ratio < SHEPARD_MIN_AMPLITUDE_RATIO && ratio > 1.0 / SHEPARD_MIN_AMPLITUDE_RATIO {
            // Close enough in level: blend the angles along the shortest arc.
            let turns = |angle: f32| angle * (0.5 / std::f32::consts::PI);
            let fundamental_phase = turns(phase_of(own, fundamental_k));
            let shepard_phase = turns(phase_of(own, shepard_k));
            let mut delta_phase = shepard_phase - fundamental_phase;
            let mut wraps = delta_phase as i32;
            wraps = (wraps + 1) / 2;
            delta_phase -= 2.0 * wraps as f32;
            let phase = fundamental_phase + delta_phase * shift;
            // `futils::sin` takes turns, so a quarter of one is the cosine.
            let turns_sin = |x: f32| (std::f32::consts::TAU * x).sin();
            let real = turns_sin(frac(phase + 0.75) - 0.5);
            let imag = turns_sin(frac(phase + 0.5) - 0.5);
            (real, imag)
        } else {
            // Levels far apart: blend the unit vectors in a straight line.
            let (a_sin, a_cos) = own.phases[fundamental_k].sin_cos();
            let (b_sin, b_cos) = own.phases[shepard_k].sin_cos();
            let real = (b_cos - a_cos) * shift + a_cos;
            let imag = (b_sin - a_sin) * shift + a_sin;
            (real, imag)
        };
        frame.frequency_domain[2 * h] = amplitude * real;
        frame.frequency_domain[2 * h + 1] = amplitude * imag;
    }
    frame.to_time_domain_with(&mut scratch.transform, &mut scratch.data);
}

/// A harmonic's angle, in radians, `k` the slice index (`h − 1`).
fn phase_of(spectrum: &super::wavetable::FrameSpectrum, k: usize) -> f32 {
    spectrum.phases[k]
}

/// `utils::mod`: the fractional part, sign kept, as `modff` gives it.
fn frac(value: f32) -> f32 {
    value - value.trunc()
}

/// `evenOddVocodeMorph` (`spectral_morph.h:307-347`): the kernel behind the vocode and the formant scale. Harmonic `i`
/// reads the two harmonics of its own parity that bracket `i · shift` — `index_start` is `i · shift` snapped to the
/// same parity, the pair `index_start` and `index_start + 2` interpolated by half the leftover — and lands scaled by
/// `shift`, so the spectrum is resampled onto its even and odd tracks separately. `shift = 1` is the identity, `shift
/// > 1` slides the harmonics up, `< 1` slides them down; the DC pair passes through.
///
/// Vital feeds it the morph amount directly (its knob is centred on 1); this port maps the amount through the same
/// `2^(−k · amount)` law the other morphs use so `0` is the identity — `k = 4` for the vocode, `k = 2` for the form
/// scale (the `kMaxEvenOddFormantShift` / `kMaxFormantShift` reaches).
pub fn vocode_frame_with(
    table: &Wavetable,
    wavetable_index: usize,
    frame: &mut WaveFrame,
    shift: f32,
    scratch: &mut MorphScratch,
) {
    let data = table.data();
    let own = data.spectrum(wavetable_index.min(data.num_frames.saturating_sub(1)));
    let last_index = ((NUM_HARMONICS - 2) as f32).min(FRAME_SIZE as f32 / (2.0 * shift)) as usize;
    frame.frequency_domain.fill(0.0);
    let (dc_sin, dc_cos) = own.dc_phase.sin_cos();
    frame.frequency_domain[0] = own.dc_amplitude * dc_cos;
    frame.frequency_domain[1] = own.dc_amplitude * dc_sin;
    for i in 1..=last_index {
        let shifted_index = (i as f32 * shift).max(1.0);
        let mut index_start = shifted_index as usize;
        index_start -= (i + index_start) % 2;
        let t = (shifted_index - index_start as f32) * 0.5;
        let (from, to) = (pair_of(own, index_start), pair_of(own, index_start + 2));
        let (re, im) = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        frame.frequency_domain[2 * i] = shift * re;
        frame.frequency_domain[2 * i + 1] = shift * im;
    }
    frame.to_time_domain_with(&mut scratch.transform, &mut scratch.data);
}

/// The complex pair of the harmonic whose slice index is `k` (harmonic `k + 1`), with the DC pair standing in for
/// `k = usize::MAX`'s neighbour: `amplitude · (cos, sin)` of the angle, as the morphs write it. Past the last harmonic
/// it is silent.
fn pair_of(spectrum: &super::wavetable::FrameSpectrum, k: usize) -> (f32, f32) {
    let (amplitude, angle) = if k == 0 {
        (spectrum.dc_amplitude, spectrum.dc_phase)
    } else {
        let k = k - 1;
        if k >= spectrum.amplitudes.len() {
            return (0.0, 0.0);
        }
        (spectrum.amplitudes[k], spectrum.phases[k])
    };
    let (sin, cos) = angle.sin_cos();
    (amplitude * cos, amplitude * sin)
}

/// `kRandomAmplitudeStages`: how many stages of noise the random morph blends between, and the amount's ceiling.
pub const RANDOM_STAGES: usize = 16;
/// A stage's stride in the flat random buffer: `kNumHarmonics / 4 · 4` mono floats, as Vital lays its stages out — the
/// two slots a harmonic has (the amplitude's duplicated pair) leave `2 · h` the index of harmonic `h`'s draw.
const RANDOM_STAGE_STRIDE: usize = 1024;

/// `randomAmplitudeMorph` (`spectral_morph.h:443-475`): harmonic `h` is scaled by
/// `(1 + shift) · max(1 − shift − shift · r, 0)` where `r` is the harmonic's draw from the random stage, blended with
/// the next stage by the fractional part of `shift` (0…`RANDOM_STAGES − 1`), and the result is capped at 1024 — the
/// spectrum dances as the knob turns and the whole level breathes with it.
///
/// `random` is the flat stage buffer: `random[stage · 1024 + 2h]` is harmonic `h`'s draw (harmonic 0 is the DC pair).
/// Vital fills it from a `std::mt19937` seeded `0x4`; the port's [`RandomStages`] uses an xorshift with the same seed,
/// so the numbers differ but the stream is just as fixed. Like the original, harmonics past half a stage read the next
/// stage's draws (the loop spans two strides); that is Vital's own layout, kept rather than "fixed".
pub fn random_frame_with(
    table: &Wavetable,
    wavetable_index: usize,
    frame: &mut WaveFrame,
    shift: f32,
    random: &[f32],
    scratch: &mut MorphScratch,
) {
    let data = table.data();
    let own = data.spectrum(wavetable_index.min(data.num_frames.saturating_sub(1)));
    let last_harmonic = (NUM_HARMONICS - 2).min(own.amplitudes.len());
    frame.frequency_domain.fill(0.0);
    let index = (shift as usize).min(RANDOM_STAGES - 2);
    let t = shift - index as f32;
    let (scale, center, mult) = (shift, 1.0 - shift, 1.0 + shift);
    let gain = |h: usize| {
        let (r1, r2) = (
            random[index * RANDOM_STAGE_STRIDE + 2 * h],
            random[(index + 1) * RANDOM_STAGE_STRIDE + 2 * h],
        );
        let (g1, g2) = (mult * (center - scale * r1).max(0.0), mult * (center - scale * r2).max(0.0));
        g1 + (g2 - g1) * t
    };
    for h in 0..=last_harmonic {
        if h == 0 {
            let amplitude = (gain(0) * own.dc_amplitude).min(1024.0);
            let (sin, cos) = own.dc_phase.sin_cos();
            frame.frequency_domain[0] = amplitude * cos;
            frame.frequency_domain[1] = amplitude * sin;
        } else {
            let k = h - 1;
            let amplitude = (gain(h) * own.amplitudes[k]).min(1024.0);
            let (sin, cos) = own.phases[k].sin_cos();
            frame.frequency_domain[2 * h] = amplitude * cos;
            frame.frequency_domain[2 * h + 1] = amplitude * sin;
        }
    }
    frame.to_time_domain_with(&mut scratch.transform, &mut scratch.data);
}

/// Vital's `RandomValues`: [`RANDOM_STAGES`] stages of uniform `[−1, 1)` noise, one draw a harmonic slot, seeded with
/// the original's `0x4`. Built once and passed into [`random_frame_with`] from the audio thread, so nothing allocates
/// there; the xorshift stands in for Vital's `std::mt19937`, so the exact numbers differ and the stream is fixed.
pub struct RandomStages {
    values: Vec<f32>,
}

impl RandomStages {
    pub fn vital() -> Self {
        let mut state: u32 = 0x4;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state as f32 / u32::MAX as f32) * 2.0 - 1.0
        };
        Self {
            // One stage more than `RANDOM_STAGES`, as the original allocates: the last blend reads stage `index + 1`.
            values: (0..(RANDOM_STAGES + 1) * RANDOM_STAGE_STRIDE).map(|_| next()).collect(),
        }
    }

    pub fn values(&self) -> &[f32] {
        &self.values
    }
}

/// [`morph_frame`] over a caller's [`MorphScratch`]: the same round trip, allocating nothing, for the audio thread.
pub fn morph_frame_with(frame: &mut WaveFrame, kind: MorphKind, amount: f32, scratch: &mut MorphScratch) {
    frame.to_frequency_domain_with(&mut scratch.transform, &mut scratch.data);
    amplitudes(frame, &mut scratch.amplitudes);
    let (input, out) = (&scratch.amplitudes, &mut scratch.morphed);
    match kind {
        // These read the table (a neighbouring frame, or this one's own spectrum); see `skew_frame_with` and
        // `phase_frame_with`.
        MorphKind::Skew | MorphKind::Phase | MorphKind::Inharmonic | MorphKind::Shepard | MorphKind::Vocode
        | MorphKind::FormScale | MorphKind::Random => return,
        // The amount the engine passes is the bipolar morph value (identity at 0): the smear, as the original, is
        // `1 − (1 − v)³` so it starts flat and ends steep.
        MorphKind::Smear => smear_into(input, 1.0 - (1.0 - amount).powi(3), out),
        // Both passes are open (identity) at no amount, so a fresh mode never changes the wave: the low pass closes
        // as the knob turns up, the high pass's open end is already its zero.
        MorphKind::LowPass => low_pass_into(input, 1.0 - amount, out),
        MorphKind::HighPass => high_pass_into(input, amount, out),
        // `2 ^ (kMaxHarmonicScale · v)`: the bipolar value scales the harmonic positions by a power, one at no
        // amount.
        MorphKind::HarmonicScale => harmonic_scale_into(input, (4.0 * amount).exp2(), out),
    }
    write_amplitudes(frame, out);
    frame.to_time_domain_with(&mut scratch.transform, &mut scratch.data);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A saw's amplitudes: `1 / n` a harmonic.
    fn saw(harmonics: usize) -> Vec<f32> {
        (1..=harmonics).map(|n| 1.0 / n as f32).collect()
    }

    #[test]
    fn smearing_spreads_the_peaks_and_keeps_the_fundamental() {
        // A single harmonic smears downwards into the ones above it.
        let mut spectrum = vec![0.0; 32];
        spectrum[0] = 1.0;
        let smeared = smear(&spectrum, 0.5);
        assert!((smeared[0] - 0.5).abs() < 1e-6, "{}", smeared[0]);
        assert!(smeared[1] > 0.0 && smeared[1] < smeared[0], "{:?}", &smeared[..4]);
        // A full smear is silence in the original too: the carried amplitude starts at `first · (1 − 1)` and every
        // harmonic takes that zero. Half a smear tilts the spectrum down instead.
        assert!(smear(&saw(16), 1.0).iter().all(|v| *v == 0.0));
        let tilted = smear(&saw(16), 0.5);
        assert!(tilted[0] > tilted[3] && tilted[3] > tilted[8], "{:?}", &tilted[..10]);
        // Nothing smeared is the spectrum itself.
        let plain = smear(&saw(16), 0.0);
        for (a, b) in plain.iter().zip(saw(16)) {
            assert!((a - b).abs() < 1e-6);
        }
    }

    #[test]
    fn the_low_and_high_passes_split_the_spectrum() {
        let spectrum = saw(64);
        // A low cutoff keeps the bottom and drops the top.
        let low = low_pass(&spectrum, 0.0);
        assert!(low[0] > 0.0);
        assert_eq!(low[32], 0.0, "a harmonic above the cutoff survived");
        // A high cutoff keeps nearly everything.
        let open = low_pass(&spectrum, 1.0);
        assert!(open[32] > 0.0);
        // The high pass is the other way round: at no amount it is open, at the middle it drops the bottom and
        // keeps the top.
        let open_hp = high_pass(&spectrum, 0.0);
        assert!(open_hp[0] > 0.0, "the fundamental dropped at no amount");
        let high = high_pass(&spectrum, 0.5);
        assert_eq!(high[0], 0.0, "the fundamental survived a high pass");
        assert!(high[high.len() - 1] > 0.0);
        // Both keep the level where they pass: no harmonic is amplified.
        for (i, (&before, &after)) in spectrum.iter().zip(&open).enumerate() {
            assert!(after <= before + 1e-6, "harmonic {i}: {after} against {before}");
        }
    }

    #[test]
    fn scaling_the_harmonics_moves_the_energy_up() {
        let spectrum = vec![1.0, 0.5, 0.25, 0.0, 0.0, 0.0, 0.0, 0.0];
        // A scale of one is the identity; two moves harmonic 1 to 2, 2 to 4.
        let same = harmonic_scale(&spectrum, 1.0);
        for (a, b) in same.iter().zip(&spectrum) {
            assert!((a - b).abs() < 1e-6);
        }
        let doubled = harmonic_scale(&spectrum, 2.0);
        assert!(doubled[1] > 0.9, "{doubled:?}");
        assert!(doubled[3] > 0.4, "{doubled:?}");
        assert_eq!(doubled[0], 0.0);
        // Nothing lands outside the buffer.
        let stretch = harmonic_scale(&spectrum, 8.0);
        assert_eq!(stretch.len(), spectrum.len());
        assert!(stretch.iter().all(|v| v.is_finite()));
    }


    #[test]
    fn a_frame_morphs_in_the_spectrum_and_comes_back() {
        let saw = crate::vital::predefined(crate::vital::Shape::Saw);
        let bright = |frame: &crate::vital::WaveFrame| {
            // Energy in the top half of the spectrum, as a brightness proxy.
            // The real spectrum holds 1024 bins: DC, Nyquist and 1023 complex ones.
            let n = frame.frequency_domain.len() / 2;
            (n / 4..n / 2)
                .map(|k| {
                    let (re, im) = (frame.frequency_domain[2 * k], frame.frequency_domain[2 * k + 1]);
                    re * re + im * im
                })
                .sum::<f32>()
        };
        let plain = bright(&saw);
        // The passes are open at no amount (identity) and close as the amount rises.
        let mut filtered = crate::vital::predefined(crate::vital::Shape::Saw);
        morph_frame(&mut filtered, MorphKind::LowPass, 1.0);
        assert!(bright(&filtered) < plain * 0.5, "{} against {plain}", bright(&filtered));
        // A high pass at the top drops the bottom.
        let mut highs = crate::vital::predefined(crate::vital::Shape::Saw);
        morph_frame(&mut highs, MorphKind::HighPass, 1.0);
        let fundamental = highs.frequency_domain[2].hypot(highs.frequency_domain[3]);
        assert!(fundamental < 1.0, "the fundamental survived: {fundamental}");
        // Every morph leaves a finite waveform where it passes something: the cutoffs map onto a log scale, so a
        // high pass sits at the bottom of its knob to keep any band.
        for (kind, amount) in [
            (MorphKind::Smear, 0.3),
            (MorphKind::LowPass, 0.2),
            (MorphKind::HighPass, 0.3),
            (MorphKind::HarmonicScale, 0.25),
        ] {
            let mut frame = crate::vital::predefined(crate::vital::Shape::Square);
            morph_frame(&mut frame, kind, amount);
            assert!(frame.time_domain.iter().all(|v| v.is_finite()), "{kind:?} {amount}");
            assert!(frame.time_domain.iter().any(|v| v.abs() > 1e-4), "{kind:?} went silent");
        }
        let mut dead = crate::vital::predefined(crate::vital::Shape::Square);
        morph_frame(&mut dead, MorphKind::Smear, 1.0);
        assert!(dead.time_domain.iter().all(|v| v.abs() < 1e-4));
    }

    /// A table of three frames (sine, saw, square) with every frame's spectrum built.
    fn three_frame_table() -> Wavetable {
        let mut table = Wavetable::new(4);
        table.set_num_frames(3);
        table.set_frame(0, &crate::vital::predefined(crate::vital::Shape::Sin));
        table.set_frame(1, &crate::vital::predefined(crate::vital::Shape::Saw));
        table.set_frame(2, &crate::vital::predefined(crate::vital::Shape::Square));
        table.rebuild_spectra();
        table
    }

    /// Every amplitude these tests read is scaled by the forward transform's `N/2`, so a sine of amplitude `a` reads
    /// `1024 · a`.
    const FFT_SCALE: f32 = FRAME_SIZE as f32 / 2.0;

    /// Harmonic `i`'s amplitude (1 is the fundamental) as the frame's spectrum holds it, unscaled.
    fn harmonic_of(frame: &WaveFrame, i: usize) -> f32 {
        frame.frequency_domain[2 * i].hypot(frame.frequency_domain[2 * i + 1]) / FFT_SCALE
    }

    /// A table of [`MAX_OSCILLATOR_FRAMES`] + 1 frames, frame `n` a sine of amplitude `n / 256` plus a third harmonic
    /// at a third of that — so the skew's answer is a number that can be checked by hand: the frame index over 256.
    fn ramp_table() -> Wavetable {
        let frames = MAX_OSCILLATOR_FRAMES as usize + 1;
        let mut table = Wavetable::new(frames);
        table.set_num_frames(frames);
        let mut frame = WaveFrame::new();
        for n in 0..frames {
            let amplitude = n as f32 / MAX_OSCILLATOR_FRAMES;
            for (i, sample) in frame.time_domain.iter_mut().enumerate() {
                let phase = std::f32::consts::TAU * i as f32 / FRAME_SIZE as f32;
                *sample = amplitude * (phase.sin() + phase.mul_add(3.0, 0.0).sin() / 3.0);
            }
            table.set_frame(n, &frame);
        }
        table.rebuild_spectra();
        table
    }

    #[test]
    fn the_skew_reads_each_harmonic_out_of_the_frame_the_formula_picks() {
        // `shifted_index = (1 − |1 − mod((base_t + shift · log2(i) / kFrequencyBins) · 0.5) · 2|) · 256`, and the two
        // frames either side of it are interpolated. On the ramp table a harmonic's amplitude *is* the frame index over
        // 256, so the formula reads straight off the output.
        let table = ramp_table();
        let mut scratch = MorphScratch::new();
        let read = |index: usize, amount: f32, harmonic: usize, scratch: &mut MorphScratch| {
            let mut frame = WaveFrame::new();
            skew_frame_with(&table, index, &mut frame, amount, scratch);
            harmonic_of(&frame, harmonic)
        };
        // `log2(1)` is zero, so the fundamental ignores the amount and reads `base_t` exactly: 64 of 256.
        let fundamental = read(64, 0.0, 1, &mut scratch);
        assert!((fundamental - 64.0 / 256.0).abs() < 2e-3, "{fundamental}");
        // Moving the playing index one frame moves the read one frame.
        let next = read(65, 0.0, 1, &mut scratch);
        assert!((next - 65.0 / 256.0).abs() < 2e-3, "{next}");
        // The third harmonic's `log2(3) / 11` pushes its read further up the table for the same base index, so at full
        // amount it sits above the fundamental's own read and below the top of the ramp.
        let third = read(64, 1.0, 3, &mut scratch) * 3.0;
        assert!(third > fundamental + 0.02, "{third} against {fundamental}");
        assert!(third < 1.0, "{third}");
        // The whole frame stays a sound where a table exists.
        let mut frame = WaveFrame::new();
        skew_frame_with(&table, 200, &mut frame, 0.5, &mut scratch);
        assert!(frame.time_domain.iter().all(|v| v.is_finite()));
        assert!(frame.time_domain.iter().any(|v| v.abs() > 1e-3));
    }

    #[test]
    fn the_skew_travel_is_vitals_two_hundred_and_fifty_six() {
        // The ramp table is built from this constant too, so a wrong value keeps every other skew test green: it would
        // scale the expectation and the answer together. This one is the guard that fails instead.
        assert_eq!(MAX_OSCILLATOR_FRAMES, 256.0);
    }

    #[test]
    fn a_one_frame_table_has_nothing_to_skew_and_is_left_alone() {
        let mut table = Wavetable::new(4);
        table.set_num_frames(1);
        table.set_frame(0, &crate::vital::predefined(crate::vital::Shape::Saw));
        table.rebuild_spectra();
        let mut frame = crate::vital::predefined(crate::vital::Shape::Saw);
        let before = frame.time_domain.clone();
        skew_frame_with(&table, 0, &mut frame, 1.0, &mut MorphScratch::new());
        assert_eq!(frame.time_domain, before);
    }

    #[test]
    fn the_phase_morph_turns_harmonics_without_touching_their_amplitudes() {
        // It reads frame 1's own spectrum, so the two-frame table is enough here — unlike the skew's cross-frame read.
        let table = three_frame_table();
        let mut scratch = MorphScratch::new();
        let original = table.data().spectrum(1).amplitudes.clone();
        let mut bins = |amount: f32| {
            let mut frame = WaveFrame::new();
            phase_frame_with(&table, 1, &mut frame, amount, &mut scratch);
            frame
        };
        // No amount is no rotation: the frame comes back as the table holds it.
        let still = bins(0.0);
        for i in 1..=8 {
            let (re, im) = (still.frequency_domain[2 * i], still.frequency_domain[2 * i + 1]);
            assert!((re.hypot(im) - original[i - 1]).abs() < 0.5, "harmonic {i} moved at no amount");
        }
        // Turning the knob leaves every amplitude where it was — it only turns the phases.
        let turned = bins(0.4);
        for i in 1..=64 {
            let amplitude = turned.frequency_domain[2 * i].hypot(turned.frequency_domain[2 * i + 1]);
            assert!((amplitude - original[i - 1]).abs() < 0.5, "harmonic {i}: {amplitude} against {}", original[i - 1]);
        }
        // The centre's neighbours do not turn: `index 1` and `index 47`, so harmonics 2 and 48, have `delta == 0`.
        for i in [2, 48] {
            for j in 0..2 {
                let (before, after) = (still.frequency_domain[2 * i + j], turned.frequency_domain[2 * i + j]);
                assert!((before - after).abs() < 1e-3, "harmonic {i} turned: {before} against {after}");
            }
        }
        // A quarter turn clockwise is a rotated pair, and the sign of `mod` is what decides the direction: harmonic 34
        // sits at `index 33`, `delta = (81 − 529) · amount`, so `amount = 0.25 / (448 · 0.5/π)` turns it by −0.25.
        let quarter = bins(0.25 / (448.0 * 0.5 / std::f32::consts::PI));
        let (re, im) = (still.frequency_domain[68], still.frequency_domain[69]);
        let (out_re, out_im) = (quarter.frequency_domain[68], quarter.frequency_domain[69]);
        // `(re, im)` turned by −90° is `(im, −re)`.
        assert!((out_re - im).abs() < 2.0, "{out_re} against {im}");
        assert!((out_im + re).abs() < 2.0, "{out_im} against {}", -re);
        // And it stays a sound.
        let wobble = bins(1.0);
        assert!(wobble.time_domain.iter().all(|v| v.is_finite()));
        assert!(wobble.time_domain.iter().any(|v| v.abs() > 1e-3));
    }

    #[test]
    fn the_inharmonic_morph_moves_a_harmonic_between_its_neighbours() {
        // The saw's second harmonic sits at 0.3183 (2/2π, times the transform's 1024). The full knob is `mult = 2^12`,
        // and harmonic 2's `log2(2) / 10` gives `2.2974` — the harmonic lands at 1 + 2.2974 = 3.2974, so three tenths of
        // it go to harmonic 4 and the rest to harmonic 3, and nothing is left at 2.
        let table = three_frame_table();
        let mut scratch = MorphScratch::new();
        let saw_second = table.data().spectrum(1).amplitudes[1];
        let mut frame = WaveFrame::new();
        inharmonic_frame_with(&table, 1, &mut frame, 1.0, &mut scratch);
        let at = |i: usize| frame.frequency_domain[2 * i].hypot(frame.frequency_domain[2 * i + 1]);
        let t = 2f32.powf(1.2) - 2.0; // 3.2974 − 3
        assert!(at(2) < saw_second * 0.05, "harmonic 2 kept {} of {}", at(2), saw_second);
        assert!((at(3) - (1.0 - t) * saw_second).abs() < saw_second * 0.05, "{} against {}", at(3), (1.0 - t) * saw_second);
        assert!((at(4) - t * saw_second).abs() < saw_second * 0.05, "{} against {}", at(4), t * saw_second);
        // No amount is `mult = 1`, so nothing moves at all.
        let mut still = WaveFrame::new();
        inharmonic_frame_with(&table, 1, &mut still, 0.0, &mut scratch);
        for i in 1..=8 {
            assert!((at_of(&still, i) - at_of(&frame_for(&table, 1), i)).abs() < 0.5, "harmonic {i} moved at no amount");
        }
        // And it stays a sound at the top of the knob.
        let mut far = WaveFrame::new();
        inharmonic_frame_with(&table, 1, &mut far, 1.0, &mut scratch);
        assert!(far.time_domain.iter().all(|v| v.is_finite()));
        assert!(far.time_domain.iter().any(|v| v.abs() > 1e-3));
    }

    /// Harmonic `i`'s amplitude as a frame holds it.
    fn at_of(frame: &WaveFrame, i: usize) -> f32 {
        frame.frequency_domain[2 * i].hypot(frame.frequency_domain[2 * i + 1])
    }

    /// The table's own frame `index`, written out as a fresh frame: what a morph that changes nothing leaves behind.
    fn frame_for(table: &Wavetable, index: usize) -> WaveFrame {
        let mut frame = WaveFrame::new();
        let spectrum = table.data().spectrum(index);
        for i in 1..=64 {
            let k = i - 1;
            let (sin, cos) = spectrum.phases[k].sin_cos();
            frame.frequency_domain[2 * i] = spectrum.amplitudes[k] * cos;
            frame.frequency_domain[2 * i + 1] = spectrum.amplitudes[k] * sin;
        }
        frame
    }

    /// A table of two frames whose spectra are written by hand, so every number in the shepard tests is known:
    /// frame 0 holds a fundamental of amplitude 2 (arg 0), a second harmonic of amplitude 1 at a quarter turn, and a
    /// fourth of amplitude 1 at arg 0; frame 1 a second at 0.9 turns and a fourth of amplitude 1.2 at −0.35 turns —
    /// the pair whose blend has to wrap.
    fn shepard_table() -> Wavetable {
        let mut table = Wavetable::new(3);
        table.set_num_frames(2);
        let write = |table: &mut Wavetable, frame: usize, bins: &[(usize, f32, f32)]| {
            let mut wave = WaveFrame::new();
            wave.frequency_domain.fill(0.0);
            for &(harmonic, re, im) in bins {
                wave.frequency_domain[2 * harmonic] = re;
                wave.frequency_domain[2 * harmonic + 1] = im;
            }
            table.set_frame(frame, &wave);
            table.set_frame_spectrum(frame, &wave);
        };
        write(&mut table, 0, &[(1, 2.0, 0.0), (2, 0.0, 1.0), (4, 1.0, 0.0)]);
        let (c, s) = (std::f32::consts::TAU * 0.9, std::f32::consts::TAU * -0.35);
        write(&mut table, 1, &[(2, c.cos(), c.sin()), (4, 1.2 * s.cos(), 1.2 * s.sin())]);
        table
    }

    #[test]
    fn the_shepard_step_blends_each_even_harmonic_with_the_octave_below() {
        let table = shepard_table();
        let mut scratch = MorphScratch::new();
        let bin = |shift: f32, harmonic: usize, scratch: &mut MorphScratch| {
            let mut frame = WaveFrame::new();
            shepard_frame_with(&table, 0, &mut frame, shift, scratch);
            (frame.frequency_domain[2 * harmonic], frame.frequency_domain[2 * harmonic + 1])
        };
        // No step is the frame itself.
        assert!((bin(0.0, 1, &mut scratch).0 - 2.0).abs() < 1e-3);
        assert!((bin(0.0, 4, &mut scratch).0 - 1.0).abs() < 1e-3);
        assert!(bin(0.0, 4, &mut scratch).1.abs() < 1e-3);
        // The full step: odd harmonics gone, even ones carrying the octave below's amplitude and angle.
        let (re, im) = bin(1.0, 4, &mut scratch);
        assert!((re - 0.0).abs() < 1e-3 && (im - 1.0).abs() < 1e-3, "harmonic 4 at a full step: {re}, {im}");
        assert!((bin(1.0, 1, &mut scratch).0).abs() < 1e-3, "the odd fundamental survived the step");
        // Half a step, equal amplitudes: the angle turns half way — a quarter turn from 0 is (√2/2, √2/2).
        let (re, im) = bin(0.5, 4, &mut scratch);
        let half = std::f32::consts::FRAC_1_SQRT_2;
        assert!((re - half).abs() < 1e-3 && (im - half).abs() < 1e-3, "harmonic 4 at half: {re}, {im}");
        // The odd fundamental fades with the step, keeping its angle: amplitude 2 → 1 at half.
        let (re, im) = bin(0.5, 1, &mut scratch);
        assert!((re - 1.0).abs() < 1e-3 && im.abs() < 1e-3, "the fundamental at half: {re}, {im}");
    }

    #[test]
    fn the_shepard_phase_takes_the_short_arc() {
        // Frame 1's fourth harmonic sits at −0.35 turns, the second (its octave below) at 0.9: the raw delta is 1.25,
        // which the wrap takes to −0.75, so a full step blends to −1.1 turns — whose sine is negative. An unwrapped
        // blend would land at +0.9 turns and its imaginary part would come out positive.
        let table = shepard_table();
        let mut scratch = MorphScratch::new();
        let mut frame = WaveFrame::new();
        shepard_frame_with(&table, 1, &mut frame, 1.0, &mut scratch);
        let (re, im) = (frame.frequency_domain[8], frame.frequency_domain[9]);
        let (expected_re, expected_im) = {
            // The full step hands harmonic 4 the octave below's amplitude (1, not its own 1.2) and its angle −0.1
            // turns — the wrapped blend of −0.35 and 0.9 lands at −1.1 ≡ −0.1.
            let angle = std::f32::consts::TAU * -0.1;
            (angle.cos(), angle.sin())
        };
        assert!((re - expected_re).abs() < 1e-2, "{re} against {expected_re}");
        assert!((im - expected_im).abs() < 1e-2, "{im} against {expected_im}");
        assert!(im < 0.0, "the wrap took the long way: {im}");
        assert!(frame.time_domain.iter().all(|v| v.is_finite()));
    }

    /// A frame whose harmonics are known numbers: the fundamental is `1 + 0i`, the second `0 + 2i`, the third `3 + 0i`
    /// and the fourth `0 + 4i` — the pairs the vocode reads at every shift the tests ask for.
    fn vocode_table() -> Wavetable {
        let mut table = Wavetable::new(2);
        table.set_num_frames(1);
        let mut wave = WaveFrame::new();
        wave.frequency_domain.fill(0.0);
        for (h, re, im) in [(1, 1.0, 0.0), (2, 0.0, 2.0), (3, 3.0, 0.0), (4, 0.0, 4.0)] {
            wave.frequency_domain[2 * h] = re;
            wave.frequency_domain[2 * h + 1] = im;
        }
        table.set_frame(0, &wave);
        table.set_frame_spectrum(0, &wave);
        table
    }

    #[test]
    fn the_vocode_resamples_the_spectrum_onto_each_parity() {
        let table = vocode_table();
        let mut scratch = MorphScratch::new();
        let bin = |shift: f32, harmonic: usize, scratch: &mut MorphScratch| {
            let mut frame = WaveFrame::new();
            vocode_frame_with(&table, 0, &mut frame, shift, scratch);
            (frame.frequency_domain[2 * harmonic], frame.frequency_domain[2 * harmonic + 1])
        };
        // `shift = 1` is the identity: `i · 1` snaps to `i` itself, the leftover is zero.
        assert!(bin(1.0, 1, &mut scratch).0 - 1.0 < 1e-3);
        assert!(bin(1.0, 2, &mut scratch).1 - 2.0 < 1e-3);
        assert!(bin(1.0, 3, &mut scratch).0 - 3.0 < 1e-3);
        // Half: harmonic 2 reads 1 → snaps to 0 (the DC, silent) and 2, half way → (0, 0.5); harmonic 4 reads 2 and
        // lands on (0, 1); harmonic 3 reads 1.5 → snaps to 1, reads 1 and 3 a quarter way → (0.75, 0).
        let (re, im) = bin(0.5, 2, &mut scratch);
        assert!(re.abs() < 1e-3 && (im - 0.5).abs() < 1e-3, "harmonic 2 at half: {re}, {im}");
        let (re, im) = bin(0.5, 4, &mut scratch);
        assert!(re.abs() < 1e-3 && (im - 1.0).abs() < 1e-3, "harmonic 4 at half: {re}, {im}");
        let (re, im) = bin(0.5, 3, &mut scratch);
        assert!((re - 0.75).abs() < 1e-3 && im.abs() < 1e-3, "harmonic 3 at half: {re}, {im}");
        // Double: harmonic 1 reads 2, which is the wrong parity, so it snaps to 1 and blends 1 and 3 half way, scaled
        // by 2 — (4, 0).
        let (re, im) = bin(2.0, 1, &mut scratch);
        assert!((re - 4.0).abs() < 1e-3 && im.abs() < 1e-3, "harmonic 1 at double: {re}, {im}");
        // Every frame stays finite and audible.
        let mut frame = WaveFrame::new();
        vocode_frame_with(&table, 0, &mut frame, 0.25, &mut scratch);
        assert!(frame.time_domain.iter().all(|v| v.is_finite()));
        assert!(frame.time_domain.iter().any(|v| v.abs() > 1e-3));
    }

    #[test]
    fn the_random_morph_scales_by_the_stages_draw() {
        // A hand-built random buffer where every harmonic draws 0.25, so the gain is `(1 + s)(1 − s − s/4)` by hand:
        // half the knob is `1.5 · 0.375 = 0.5625`, and the fundamental's amplitude of 1 becomes 0.5625.
        let table = vocode_table(); // its harmonic 1 holds amplitude 1, real.
        let random = vec![0.25; (RANDOM_STAGES + 1) * RANDOM_STAGE_STRIDE];
        let mut scratch = MorphScratch::new();
        let amp = |shift: f32, scratch: &mut MorphScratch| {
            let mut frame = WaveFrame::new();
            random_frame_with(&table, 0, &mut frame, shift, &random, scratch);
            frame.frequency_domain[2].hypot(frame.frequency_domain[3])
        };
        // No amount is the frame itself.
        assert!((amp(0.0, &mut scratch) - 1.0).abs() < 1e-3, "{}", amp(0.0, &mut scratch));
        // Half: 1.5 · (0.5 − 0.5 · 0.25).
        assert!((amp(0.5, &mut scratch) - 0.5625).abs() < 1e-3, "{}", amp(0.5, &mut scratch));
        // Full: the draw can only take level away, so a full knob is silence.
        assert!(amp(1.0, &mut scratch) < 1e-3, "{}", amp(1.0, &mut scratch));
        // The stage blend interpolates between draws: stage 0 draws 0.25, stage 1 draws 0.5, half a stage between
        // them reads 0.375 at a shift of 0.5.
        let mut two_stage = random.clone();
        for slot in (RANDOM_STAGE_STRIDE..2 * RANDOM_STAGE_STRIDE).step_by(2) {
            two_stage[slot] = 0.5;
        }
        let mut frame = WaveFrame::new();
        random_frame_with(&table, 0, &mut frame, 0.5, &two_stage, &mut scratch);
        let expected = 1.0 * 1.5 * (0.5 - 0.5 * 0.375);
        assert!((frame.frequency_domain[2].hypot(frame.frequency_domain[3]) - expected).abs() < 1e-3);
        assert!(frame.time_domain.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn the_random_morph_caps_a_harmonic_at_1024() {
        // A fundamental of amplitude 2000 stays at 1024, whatever the gain says.
        let mut table = Wavetable::new(2);
        table.set_num_frames(1);
        let mut wave = WaveFrame::new();
        wave.frequency_domain.fill(0.0);
        wave.frequency_domain[2] = 2000.0;
        table.set_frame(0, &wave);
        table.set_frame_spectrum(0, &wave);
        let random = vec![0.0; (RANDOM_STAGES + 1) * RANDOM_STAGE_STRIDE];
        let mut frame = WaveFrame::new();
        random_frame_with(&table, 0, &mut frame, 0.0, &random, &mut MorphScratch::new());
        let capped = frame.frequency_domain[2].hypot(frame.frequency_domain[3]);
        assert!((capped - 1024.0).abs() < 1e-2, "{capped}");
    }

    /// A full table through [`crate::vital::wavetable_creator::WavetableCreator`]: frames 0–128 a sine, 129–256 a saw —
    /// the step the skew reaches across.
    pub(crate) fn stepped_table() -> Wavetable {
        let mut creator = crate::vital::wavetable_creator::WavetableCreator::new(257);
        let mut source = crate::vital::wavetable_creator::WaveSource::new();
        source.set_interpolation(crate::vital::wavetable_creator::Interpolation::None);
        source.insert_keyframe(0, &crate::vital::predefined(crate::vital::Shape::Sin));
        source.insert_keyframe(129, &crate::vital::predefined(crate::vital::Shape::Saw));
        // The creator renders through the last keyframe only, so the saw is planted again at the end of the table.
        source.insert_keyframe(256, &crate::vital::predefined(crate::vital::Shape::Saw));
        creator.add_source(source);
        creator.render_all();
        // The creator owns the table; hand it out through the test's own copy of the frames.
        let mut table = Wavetable::new(257);
        table.set_num_frames(257);
        for frame in 0..257 {
            let samples = creator.wavetable().data().wave_data[frame].clone();
            let mut wave = WaveFrame::new();
            wave.time_domain.copy_from_slice(&samples);
            wave.to_frequency_domain();
            table.set_frame(frame, &wave);
            table.set_frame_spectrum(frame, &wave);
        }
        table
    }

    #[test]
    fn the_skew_reaches_across_a_full_table() {
        // Playing frame 128 (a sine), a full skew sends each harmonic to `(1 − |1 − 2·mod(…)|)·256`: the fundamental
        // stays at 128 (its `log2` is zero), while the second reads frame 151.3 and the third 164.9 — both inside the
        // saw half — so the sine gains the saw's harmonic series. On the two-frame table the same call changed
        // nothing; on the creator's 257 frames it draws the series out of the other half.
        let table = stepped_table();
        let mut scratch = MorphScratch::new();
        let mut frame = WaveFrame::new();
        skew_frame_with(&table, 128, &mut frame, 1.0, &mut scratch);
        assert!((harmonic_of(&frame, 1) - 1.0).abs() < 0.02, "{}", harmonic_of(&frame, 1));
        let expected = |harmonic: usize| 2.0 / (harmonic as f32 * std::f32::consts::PI);
        assert!((harmonic_of(&frame, 2) - expected(2)).abs() < 0.02, "{}", harmonic_of(&frame, 2));
        assert!((harmonic_of(&frame, 3) - expected(3)).abs() < 0.02, "{}", harmonic_of(&frame, 3));
        // And the sine at no amount stays a sine.
        let mut still = WaveFrame::new();
        skew_frame_with(&table, 128, &mut still, 0.0, &mut scratch);
        assert!((harmonic_of(&still, 1) - 1.0).abs() < 0.02);
        assert!(harmonic_of(&still, 2) < 0.02, "{}", harmonic_of(&still, 2));
    }

    #[test]
    fn the_spectra_are_the_frames_their_samples_hold() {
        // The table's spectrum is the frame's own: a sine's fundamental is one, a saw's harmonics fall as 1/n and a
        // square's as 1/n over the odd ones only — the shapes' own series (`predefined` scales them by 2/π and 4/π).
        let table = three_frame_table();
        let amplitude = |frame: usize, harmonic: usize| table.data().spectrum(frame).amplitudes[harmonic - 1] / FFT_SCALE;
        assert!((amplitude(0, 1) - 1.0).abs() < 0.01, "{}", amplitude(0, 1));
        assert!(amplitude(0, 2).abs() < 0.01);
        assert!((amplitude(1, 3) - 2.0 / (3.0 * std::f32::consts::PI)).abs() < 0.01, "{}", amplitude(1, 3));
        assert!(amplitude(2, 2).abs() < 0.01, "{}", amplitude(2, 2));
        assert!((amplitude(2, 3) - 4.0 / (3.0 * std::f32::consts::PI)).abs() < 0.01, "{}", amplitude(2, 3));
        // The angle and the amplitude multiply back to the bin the frame holds.
        let spectrum = table.data().spectrum(1);
        let (sin, cos) = spectrum.phases[1].sin_cos();
        let (re, im) = (spectrum.amplitudes[1] * cos, spectrum.amplitudes[1] * sin);
        assert!((re.hypot(im) - spectrum.amplitudes[1]).abs() < 1e-2);
    }
}

