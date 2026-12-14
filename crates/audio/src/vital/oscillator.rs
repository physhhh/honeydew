//! The oscillator's tuning and unison spread, ported from `src/synthesis/producers/synth_oscillator.cpp`:
//! the pitch constants (lines 50-56), `setPhaseIncMults` (605-633), the stack table (504-516) and the
//! fixed-point phase the whole oscillator counts in (28-38).
//!
//! Vital keeps a voice's phase as a wrapping `uint32` where a full cycle is `2^32`; the wavetable lookups shift it
//! down to a frame index. This port keeps the same representation so the arithmetic matches bit for bit, and
//! [`Phase::table_index`] does the same shift `Wavetable::getBuffer` does.

use super::wavetable::Wavetable;
use super::{FRAME_BITS, FRAME_SIZE};

/// `kMidi0Frequency` (`synthesis/framework/common.h`): note 0, in Hz.
pub const MIDI_0_FREQUENCY: f32 = 8.1757989156;
/// `kCentsPerNote`, `kNotesPerOctave`.
pub const CENTS_PER_NOTE: f32 = 100.0;
pub const NOTES_PER_OCTAVE: f32 = 12.0;
/// `kFullPhase`: one cycle in the fixed-point phase.
pub const FULL_PHASE: f64 = 4_294_967_296.0;
/// `kPhaseMult`, the same as an `f32` scale factor.
pub const PHASE_MULT: f32 = 4_294_967_296.0;
/// `kNoMidiTrackDefault`: the note an oscillator plays when it does not track the keyboard.
pub const NO_MIDI_TRACK_DEFAULT: f32 = 48.0;
/// `kMaxUnison`.
pub const MAX_UNISON: usize = 16;

/// The unison stack styles, in `kStackMultipliers`' order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StackStyle {
    Normal,
    CenterDropOctave,
    CenterDropOctave2,
    Octave,
    Octave2,
    PowerChord,
    PowerChord2,
    MajorChord,
    MinorChord,
    HarmonicSeries,
    OddHarmonicSeries,
}

impl StackStyle {
    pub const ALL: [StackStyle; 11] = [
        StackStyle::Normal,
        StackStyle::CenterDropOctave,
        StackStyle::CenterDropOctave2,
        StackStyle::Octave,
        StackStyle::Octave2,
        StackStyle::PowerChord,
        StackStyle::PowerChord2,
        StackStyle::MajorChord,
        StackStyle::MinorChord,
        StackStyle::HarmonicSeries,
        StackStyle::OddHarmonicSeries,
    ];
}

/// `kFifthMult`, `kMajorThirdMult`, `kMinorThirdMult`.
pub const FIFTH_MULT: f32 = 1.49830707688;
pub const MAJOR_THIRD_MULT: f32 = 1.25992104989;
pub const MINOR_THIRD_MULT: f32 = 1.189207115;

/// `kStackMultipliers[kNumUnisonStackTypes][kNumPolyPhase]`: the ratio each of the eight detune slots takes, four
/// voices a lane (Vital's `kNumPolyPhase = kMaxUnison / 2`).
pub const STACK_MULTIPLIERS: [[f32; 8]; 11] = [
    [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    [0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    [0.25, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    [1.0, 2.0, 1.0, 2.0, 1.0, 2.0, 1.0, 2.0],
    [1.0, 2.0, 3.0, 1.0, 2.0, 3.0, 1.0, 2.0],
    [1.0, FIFTH_MULT, 2.0, 1.0, FIFTH_MULT, 2.0, 1.0, FIFTH_MULT],
    [1.0, FIFTH_MULT, 2.0, 2.0 * FIFTH_MULT, 4.0, 1.0, FIFTH_MULT, 2.0],
    [1.0, MAJOR_THIRD_MULT, FIFTH_MULT, 2.0, 1.0, MAJOR_THIRD_MULT, FIFTH_MULT, 2.0],
    [1.0, MINOR_THIRD_MULT, FIFTH_MULT, 2.0, 1.0, MINOR_THIRD_MULT, FIFTH_MULT, 2.0],
    [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0],
    [1.0, 3.0, 5.0, 7.0, 9.0, 11.0, 13.0, 15.0],
];

/// A wrapping fixed-point phase: one cycle is `2^32`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Phase(pub u32);

impl Phase {
    /// The phase at `fraction` of a cycle.
    pub fn from_fraction(fraction: f32) -> Self {
        Self((fraction * PHASE_MULT) as u32)
    }

    /// `utils::toFloat(phase) * (1 / kPhaseMult)`: the phase in `0…1`.
    pub fn fraction(self) -> f32 {
        self.0 as f32 / PHASE_MULT
    }

    /// The frame index the lookups use: the top `kWaveformBits` of the phase, as `Wavetable` reads it.
    pub fn table_index(self) -> usize {
        (self.0 >> (32 - FRAME_BITS)) as usize % FRAME_SIZE
    }

    /// Wrapping advance by `increment`, as the oscillator's `phases_ += increment` does.
    pub fn advance(&mut self, increment: u32) {
        self.0 = self.0.wrapping_add(increment);
    }
}

/// `utils::midiNoteToFrequency`.
pub fn midi_note_to_frequency(note: f32) -> f32 {
    MIDI_0_FREQUENCY * 2f32.powf(note * CENTS_PER_NOTE / (CENTS_PER_NOTE * NOTES_PER_OCTAVE))
}

/// `utils::centsToRatio`.
pub fn cents_to_ratio(cents: f32) -> f32 {
    2f32.powf(cents / (CENTS_PER_NOTE * NOTES_PER_OCTAVE))
}

/// `futils::midiOffsetToRatio`: semitones to a frequency ratio.
pub fn midi_offset_to_ratio(offset: f32) -> f32 {
    2f32.powf(offset / NOTES_PER_OCTAVE)
}

/// `futils::powerScale`: the unison spread curve. A power under 0.01 is the identity, so a detune of zero leaves
/// the voices evenly spread instead of collapsing them.
pub fn power_scale(value: f32, power: f32) -> f32 {
    const MIN_POWER: f32 = 0.01;
    if power.abs() < MIN_POWER {
        return value;
    }
    ((power * value).exp() - 1.0) / (power.exp() - 1.0)
}

/// The phase increment of a note, as `setPhaseIncBufferSnap` computes it:
/// `midiNoteToFrequency(note) * kPhaseMult / sampleRate`.
pub fn phase_increment(note: f32, sample_rate: f32) -> f32 {
    midi_note_to_frequency(note) * PHASE_MULT / sample_rate
}

/// A voice's phase multiplier from [`set_phase_inc_mults`]: the detune ratio times the stack ratio.
#[derive(Clone, Debug, PartialEq)]
pub struct PhaseIncrements {
    /// One a voice, in the order the oscillator sums them (the original's `poly_float` lanes, four voices a lane).
    pub multipliers: Vec<f32>,
}

/// `SynthOscillator::setPhaseIncMults`: `unison` voices spread over `±cents` and scaled by the stack's ratios.
///
/// `cents` is `detune_range * unison_detune` in the original; `power` is the spread curve. With an odd count the
/// voices gather slightly sharper than flat (Vital's `bump`), and the two halves of each pair take a ratio above and
/// below the centre, so the stack stays in tune at its middle.
pub fn set_phase_inc_mults(unison: usize, cents: f32, power: f32, stack: StackStyle) -> PhaseIncrements {
    let unison = unison.clamp(1, MAX_UNISON);
    let mut multipliers = vec![1.0; unison];
    fill_phase_inc_mults(unison, cents, power, stack, &mut multipliers);
    PhaseIncrements { multipliers }
}

/// The allocation-free core of [`set_phase_inc_mults`]: writes the `unison` multipliers into `out`. Used by the
/// voice block on the audio thread, where a per-block allocation is not allowed.
pub fn fill_phase_inc_mults(unison: usize, cents: f32, power: f32, stack: StackStyle, out: &mut [f32]) {
    let unison = unison.clamp(1, MAX_UNISON);
    let stack_settings = STACK_MULTIPLIERS[stack as usize];
    let divisor = (unison as f32 - 1.0).max(1.0);
    let bump = if unison % 2 == 0 { 1 } else { 0 };
    let lanes = unison.div_ceil(2);
    // Each lane holds a sharp and a flat voice; `sharp` alternates which half of the lane is which.
    let mut sharp = true;
    let mut written = 0;
    for i in 0..lanes {
        let t = (2 * i + bump) as f32 / divisor;
        let adjusted = power_scale(t, power);
        let oscillator_cents = adjusted * cents;
        let up_ratio = cents_to_ratio(oscillator_cents);
        let down_ratio = 1.0 / up_ratio;
        let stack_ratio = stack_settings[i.min(stack_settings.len() - 1)];
        let (a, b) = if sharp {
            (up_ratio * stack_ratio, down_ratio * stack_ratio)
        } else {
            (down_ratio * stack_ratio, up_ratio * stack_ratio)
        };
        if written < out.len() && written < unison {
            out[written] = a;
            written += 1;
        }
        if written < out.len() && written < unison {
            out[written] = b;
            written += 1;
        }
        sharp = !sharp;
    }
}

/// Reads a wavetable at a fixed-point phase, interpolating between samples and between the two frames a voice sits
/// between — the sample layer of `processOscillators` without its distortion and spectral morph.
pub fn read_phase(table: &Wavetable, frame: f32, phase: Phase) -> f32 {
    let position = phase.table_index();
    let fraction = (phase.0 & ((1 << (32 - FRAME_BITS)) - 1)) as f32 / (1u64 << (32 - FRAME_BITS)) as f32;
    let next = (position + 1) % FRAME_SIZE;
    let below = table.clamp_frame(frame.floor() as i32);
    let above = table.clamp_frame(frame.ceil() as i32);
    let frame_fraction = frame - frame.floor();
    let sample = |index: i32| {
        let a = table.buffer(index)[position];
        let b = table.buffer(index)[next];
        a + (b - a) * fraction
    };
    let low = sample(below as i32);
    let high = sample(above as i32);
    low + (high - low) * frame_fraction
}


/// One oscillator voice stack, ready to render: the phase increments [`set_phase_inc_mults`] hands out, and where each
/// voice's phase sits. This is `SynthOscillator`'s sample path with its modulation inputs held still — enough to hear
/// (and measure) the tuning and the stack, before the distortion and spectral-morph types land.
pub struct VoiceStack {
    /// The note's increment, before detune.
    pub base_increment: f32,
    /// `base_increment * multiplier`, one a voice.
    pub increments: Vec<f32>,
    phases: Vec<Phase>,
}

impl VoiceStack {
    /// A stack at `note` (MIDI, fractional), `unison` voices, detuned by `detune_range * unison_detune` cents.
    pub fn new(note: f32, sample_rate: f32, unison: usize, cents: f32, power: f32, stack: StackStyle) -> Self {
        let base_increment = phase_increment(note, sample_rate);
        let increments: Vec<f32> = set_phase_inc_mults(unison, cents, power, stack)
            .multipliers
            .iter()
            .map(|multiplier| base_increment * multiplier)
            .collect();
        // Vital starts every voice at the same phase unless Random Phase is on; so does this.
        let phases = vec![Phase::default(); increments.len()];
        Self {
            base_increment,
            increments,
            phases,
        }
    }

    /// One frame of the stack: every voice reads `table` at `frame` and is summed, the way `processOscillators`
    /// sums its voices before levelling.
    pub fn tick(&mut self, table: &Wavetable, frame: f32) -> f32 {
        let mut sum = 0.0;
        for (phase, increment) in self.phases.iter_mut().zip(&self.increments) {
            sum += read_phase(table, frame, *phase);
            phase.advance(*increment as u32);
        }
        sum
    }

    /// `frames` samples of the stack, normalised by the voice count (`setAmplitude` divides by the unison as the
    /// original levels its output).
    pub fn render(&mut self, table: &Wavetable, frame: f32, frames: usize) -> Vec<f32> {
        let scale = 1.0 / self.increments.len() as f32;
        (0..frames).map(|_| self.tick(table, frame) * scale).collect()
    }

    /// Where voice `index`'s phase is, in cycles.
    pub fn phase_of(&self, index: usize) -> f32 {
        self.phases[index].fraction()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a4_is_440_hertz_and_its_increment_is_the_fraction_of_a_cycle_it_moves() {
        assert!((midi_note_to_frequency(69.0) - 440.0).abs() < 0.01);
        assert!((midi_note_to_frequency(60.0) - 261.6256).abs() < 0.01);
        // At 48 kHz A4 moves 440/48000 of a cycle a sample.
        let increment = phase_increment(69.0, 48000.0);
        // 2^32 over 48 kHz is 3.9e7, where an f32 only resolves about 4: allow a few counts.
        assert!((increment - 440.0 / 48000.0 * PHASE_MULT).abs() < 16.0, "{increment}");
        // A12 above A4 is an octave: twice the rate.
        let octave = phase_increment(81.0, 48000.0);
        assert!((octave / increment - 2.0).abs() < 1e-5);
    }

    #[test]
    fn the_phase_wraps_and_indexes_the_frame() {
        let mut phase = Phase::from_fraction(0.0);
        assert_eq!(phase.table_index(), 0);
        phase.advance(Phase::from_fraction(0.25).0);
        assert_eq!(phase.table_index(), FRAME_SIZE / 4);
        // Three quarters more wraps to zero without overflowing.
        phase.advance(Phase::from_fraction(0.75).0);
        assert_eq!(phase.table_index(), 0);
        assert!((phase.fraction() - 0.0).abs() < 1e-6);
        // Past the top, the fixed-point phase wraps as the original's `uint32` does.
        let mut high = Phase(u32::MAX);
        high.advance(2);
        assert_eq!(high.0, 1);
    }

    #[test]
    fn the_stack_tables_are_the_originals() {
        // The stack ratio is a lane's, so both voices of a lane share it: Octave gives 1, 1, 2, 2, 1, 1, 2, 2.
        let octave = set_phase_inc_mults(8, 0.0, 1.0, StackStyle::Octave);
        let expected = [1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 2.0, 2.0];
        for (got, want) in octave.multipliers.iter().zip(expected) {
            assert!((got - want).abs() < 1e-6, "{got} against {want}");
        }
        // Harmonic series: 1 to 4 by lane, so 1, 1, 2, 2, 3, 3, 4, 4.
        let harmonics = set_phase_inc_mults(8, 0.0, 1.0, StackStyle::HarmonicSeries);
        for (k, got) in harmonics.multipliers.iter().enumerate() {
            let want = (k / 2 + 1) as f32;
            assert!((got - want).abs() < 1e-6, "{k}: {got}");
        }
        // A power chord is root, fifth, octave, root: 1, 1, fifth, fifth, 2, 2, 1, 1.
        let power = set_phase_inc_mults(8, 0.0, 1.0, StackStyle::PowerChord);
        let want = [1.0, 1.0, FIFTH_MULT, FIFTH_MULT, 2.0, 2.0, 1.0, 1.0];
        for (k, got) in power.multipliers.iter().enumerate() {
            assert!((got - want[k]).abs() < 1e-6, "{k}: {got}");
        }
    }

    #[test]
    fn detune_spreads_the_voices_evenly_around_the_note() {
        // Eight voices over ±50 cents: the outermost take ±50, the pair beside them a third of the way in.
        let spread = set_phase_inc_mults(8, 50.0, 1.0, StackStyle::Normal);
        assert_eq!(spread.multipliers.len(), 8);
        let ratio_to_cents = |ratio: f32| 1200.0 * ratio.log2();
        let mut cents: Vec<f32> = spread.multipliers.iter().map(|r| ratio_to_cents(*r)).collect();
        cents.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!((cents[0] + 50.0).abs() < 1.0, "{cents:?}");
        assert!((cents[7] - 50.0).abs() < 1.0, "{cents:?}");
        // Symmetric about zero: the pairs cancel.
        for k in 0..4 {
            assert!((cents[k] + cents[7 - k]).abs() < 1.0, "{cents:?}");
        }
        // One voice means no spread at all.
        let single = set_phase_inc_mults(1, 50.0, 1.0, StackStyle::Normal);
        assert_eq!(single.multipliers, vec![1.0]);
    }

    #[test]
    fn a_detune_power_of_one_keeps_the_spread_linear_and_zero_leaves_it_flat() {
        // powerScale is the identity below 0.01, so the voices sit at even fractions of the range.
        for value in [0.0, 0.25, 0.5, 1.0] {
            assert!((power_scale(value, 0.0) - value).abs() < 1e-6);
        }
        // A power of 1 pulls the low end together: the midpoint of the range lands below the halfway detune.
        assert!(power_scale(0.5, 1.0) < 0.5);
        assert!((power_scale(0.0, 1.0)).abs() < 1e-6);
        assert!((power_scale(1.0, 1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn reading_a_phase_interpolates_the_sine_table() {
        let table = Wavetable::new(4);
        let at = |fraction: f32| read_phase(&table, 0.0, Phase::from_fraction(fraction));
        // The default table is a unit cosine.
        assert!((at(0.0) - 1.0).abs() < 5e-3, "{}", at(0.0));
        assert!((at(0.5) + 1.0).abs() < 5e-3, "{}", at(0.5));
        assert!(at(0.25).abs() < 5e-3, "{}", at(0.25));
        // Halfway between samples the interpolation lands between them.
        let a = at(0.1);
        let b = at(0.1 + 1.0 / FRAME_SIZE as f32);
        let middle = at(0.1 + 0.5 / FRAME_SIZE as f32);
        assert!(middle > a.min(b) && middle < a.max(b), "{a} {middle} {b}");
    }

    #[test]
    fn a_rendered_note_is_the_pitch_it_says() {
        let table = Wavetable::new(4);
        let mut stack = VoiceStack::new(69.0, 48000.0, 1, 0.0, 1.0, StackStyle::Normal);
        // A quarter second at 440 Hz: 110 cycles, so the signal crosses zero 220 times.
        let buffer = stack.render(&table, 0.0, 12000);
        let crossings = buffer
            .windows(2)
            .filter(|pair| (pair[0] <= 0.0) != (pair[1] <= 0.0))
            .count();
        assert!((crossings as i32 - 220).abs() <= 2, "{crossings} crossings");
        let rms = (buffer.iter().map(|v| v * v).sum::<f32>() / buffer.len() as f32).sqrt();
        assert!((rms - 0.5f32.sqrt()).abs() < 0.01, "{rms}");
    }

    #[test]
    fn a_detuned_unison_beats_but_keeps_its_level() {
        let table = Wavetable::new(4);
        let mut stack = VoiceStack::new(57.0, 48000.0, 8, 40.0, 1.0, StackStyle::Normal);
        let buffer = stack.render(&table, 0.0, 24000);
        let rms = (buffer.iter().map(|v| v * v).sum::<f32>() / buffer.len() as f32).sqrt();
        // Voice levels add in power for uncorrelated phases; the level stays in the same range as one voice.
        assert!(rms > 0.05 && rms < 0.5f32.sqrt() * 4.0, "{rms}");
        assert!(buffer.iter().all(|v| v.is_finite()));
        // The detune spreads the voices: after a block they are not all on the same phase.
        for k in 1..8 {
            assert!((stack.phase_of(k) - stack.phase_of(0)).abs() > 1e-4, "voice {k}");
        }
    }
}
