//! The Vital synth module's parameters: `crate::vital_synth`'s 47, named and given the laws its engine applies.

use flm_audio::vital_synth as v;

use super::{Display, ModuleSpec, ParamSpec as P};

/// Percent, 0–100.
const PERCENT: Display = Display::linear(0.0, 100.0, 0, " %");
/// A percent knob that reaches 200, as the distortion amount and the filter amount do.
const PERCENT_200: Display = Display::linear(0.0, 200.0, 0, " %");
/// A bipolar percent, −100…100, as the matrix's amounts are: half travel is no modulation.
const BIPOLAR: Display = Display::linear(-100.0, 100.0, 0, " %");
/// Detune in cents, ± a semitone.
const CENTS: Display = Display::linear(-50.0, 50.0, 0, " ct");
/// Times, in milliseconds: the engine's `5 ms · 400^v` law.
const TIME: Display = Display::exp(5.0, 2000.0, 0, " ms");
/// The LFO rate: `0.1 · 300^v`, in Hz.
const RATE: Display = Display::exp(0.1, 30.0, 2, " Hz");
/// The cutoff knob as the engine computes it: MIDI note 12…136, shown in Hz.
const CUTOFF: Display = Display::exp(16.35, 19_951.0, 0, " Hz");
/// The pitch bend, ∓2 semitones.
const BEND: Display = Display::linear(-2.0, 2.0, 1, " st");
/// The keyboard transpose, ±2 octaves.
const TRANSPOSE: Display = Display::linear(-24.0, 24.0, 0, " st");
/// The FM/RM modulator ratio, `0.5 · 16^v`.
const FM_RATIO: Display = Display::exp(0.5, 8.0, 2, " ×");

/// `SynthOscillator::DistortionType`, the six the module offers.
const DISTORTIONS: &[&str] = &["None", "Sync", "Formant", "Quantize", "Bend", "Squeeze", "Pulse"];
/// The six filter styles, in `Style`'s order.
const STYLES: &[&str] = &["12 dB", "24 dB", "Notch Swap", "Dual Notch", "Peak Notch", "Shelving"];
/// The eight filter models, in `Model`'s order. The ladder is ported; the others route through the digital core.
const MODELS: &[&str] = &["Analog", "Dirty", "Ladder", "Digital", "Diode", "Formant", "Comb", "Phase"];
/// The LFO's waveforms, in `lfo::WaveShape`'s order.
const LFO_WAVES: &[&str] = &["Sine", "Triangle", "Square", "Saw", "Ramp", "Random"];
/// The LFO's sync types, in `lfo::SyncType`'s order.
const LFO_SYNCS: &[&str] = &["Trigger", "Sync", "Envelope", "Sustain Env", "Loop Point", "Loop Hold"];
/// The unison stack's ratio tables, in `StackStyle::ALL`'s order.
const STACK_STYLES: &[&str] = &[
    "Normal", "Drop Oct", "Drop Oct2", "Octave", "Octave2", "Power", "Power2", "Major", "Minor", "Harmonic", "Odd",
];
/// The eleven spectral morphs ported so far, in `MorphKind`'s order.
const MORPHS: &[&str] = &["Smear", "Low Pass", "High Pass", "Harmonic", "Skew", "Phase", "Inharmonic", "Shepard", "Vocode", "Form", "Random"];
/// The matrix's sources, in `ModSource`'s order.
const SOURCES: &[&str] = &["Amp Env", "Filter Env", "LFO", "Velocity", "Key"];
/// What the matrix can drive: the twenty-two below Enable, in `vital_synth`'s order. A destination is one of them, so
/// the matrix reaches everything that sounds and neither itself nor the morph.
const DESTINATIONS: &[&str] = &[
    "Frame",
    "Unison",
    "Detune",
    "Distortion",
    "Distort Amt",
    "Osc Level",
    "Cutoff",
    "Resonance",
    "Blend",
    "Style",
    "Filter Amt",
    "Amp Attack",
    "Amp Decay",
    "Sustain",
    "Amp Release",
    "Filter Attack",
    "Filter Decay",
    "Filter Sustain",
    "Filter Release",
    "LFO Rate",
    "LFO Amt",
    "LFO Fade",
];

/// Enable and the forty-six below, in `vital_synth`'s order.
pub static VITAL: &[crate::params::ParamSpec] = &[
    P::ENABLE,                                              // 0
    P::cont("Frame", v::DEFAULTS[v::OSC_FRAME], PERCENT),    // 1
    P::cont("Unison", v::DEFAULTS[v::OSC_UNISON], PERCENT),  // 2
    P::cont("Detune", v::DEFAULTS[v::OSC_DETUNE], CENTS),    // 3
    P::menu("Distortion", v::DEFAULTS[v::OSC_DISTORTION], DISTORTIONS), // 4
    P::cont("Distort Amt", v::DEFAULTS[v::OSC_DISTORTION_AMOUNT], PERCENT), // 5
    P::cont("Osc Level", v::DEFAULTS[v::OSC_LEVEL], PERCENT), // 6
    P::cont("Cutoff", v::DEFAULTS[v::FILTER_CUTOFF], CUTOFF), // 7
    P::cont("Resonance", v::DEFAULTS[v::FILTER_RESONANCE], PERCENT), // 8
    P::cont("Blend", v::DEFAULTS[v::FILTER_BLEND], PERCENT), // 9
    P::menu("Style", v::DEFAULTS[v::FILTER_STYLE], STYLES),   // 10
    P::cont("Filter Amt", v::DEFAULTS[v::FILTER_ENV_AMOUNT], PERCENT_200), // 11
    P::cont("Amp Attack", v::DEFAULTS[v::AMP_ATTACK], TIME),  // 12
    P::cont("Amp Decay", v::DEFAULTS[v::AMP_DECAY], TIME),    // 13
    P::cont("Sustain", v::DEFAULTS[v::AMP_SUSTAIN], PERCENT), // 14
    P::cont("Amp Release", v::DEFAULTS[v::AMP_RELEASE], TIME), // 15
    P::cont("Filter Attack", v::DEFAULTS[v::FILTER_ATTACK], TIME), // 16
    P::cont("Filter Decay", v::DEFAULTS[v::FILTER_DECAY], TIME), // 17
    P::cont("Filter Sustain", v::DEFAULTS[v::FILTER_SUSTAIN], PERCENT), // 18
    P::cont("Filter Release", v::DEFAULTS[v::FILTER_RELEASE], TIME), // 19
    P::cont("LFO Rate", v::DEFAULTS[v::LFO_RATE], RATE),      // 20
    P::cont("LFO Amt", v::DEFAULTS[v::LFO_AMOUNT], PERCENT_200), // 21
    P::cont("LFO Fade", v::DEFAULTS[v::LFO_FADE], TIME),      // 22
    P::menu("Morph", v::DEFAULTS[v::OSC_MORPH], MORPHS),      // 23
    P::cont("Morph Amt", v::DEFAULTS[v::OSC_MORPH_AMOUNT], PERCENT), // 24
    // The matrix: three rows of source, destination and amount.
    P::menu("Source 1", v::DEFAULTS[v::MATRIX_SOURCE[0]], SOURCES), // 25
    P::menu("Dest 1", v::DEFAULTS[v::MATRIX_DEST[0]], DESTINATIONS), // 26
    P::cont("Amount 1", v::DEFAULTS[v::MATRIX_AMOUNT[0]], BIPOLAR), // 27
    P::menu("Source 2", v::DEFAULTS[v::MATRIX_SOURCE[1]], SOURCES), // 28
    P::menu("Dest 2", v::DEFAULTS[v::MATRIX_DEST[1]], DESTINATIONS), // 29
    P::cont("Amount 2", v::DEFAULTS[v::MATRIX_AMOUNT[1]], BIPOLAR), // 30
    P::menu("Source 3", v::DEFAULTS[v::MATRIX_SOURCE[2]], SOURCES), // 31
    P::menu("Dest 3", v::DEFAULTS[v::MATRIX_DEST[2]], DESTINATIONS), // 32
    P::cont("Amount 3", v::DEFAULTS[v::MATRIX_AMOUNT[2]], BIPOLAR), // 33
    P::menu("Model", v::DEFAULTS[v::FILTER_MODEL], MODELS),           // 34
    P::menu("LFO Wave", v::DEFAULTS[v::LFO_WAVE], LFO_WAVES),         // 35
    P::cont("Detune Power", v::DEFAULTS[v::OSC_DETUNE_POWER], PERCENT), // 36
    P::menu("Stack", v::DEFAULTS[v::OSC_STACK_STYLE], STACK_STYLES),  // 37
    P::cont("Portamento", v::DEFAULTS[v::PORTAMENTO], TIME),          // 38
    P::cont("Pitch Bend", v::DEFAULTS[v::PITCH_BEND], BEND),          // 39
    P::cont("Transpose", v::DEFAULTS[v::TRANSPOSE], TRANSPOSE),       // 40
    P::cont("FM Amount", v::DEFAULTS[v::FM_AMOUNT], PERCENT),         // 41
    P::cont("RM Amount", v::DEFAULTS[v::RM_AMOUNT], PERCENT),         // 42
    P::menu("LFO Sync", v::DEFAULTS[v::LFO_SYNC], LFO_SYNCS),         // 43
    P::cont("Keytrack", v::DEFAULTS[v::KEYTRACK], PERCENT),           // 44
    P::cont("FM Ratio", v::DEFAULTS[v::FM_RATIO], FM_RATIO),          // 45
    P::toggle("LFO Audio", v::DEFAULTS[v::LFO_AUDIO_RATE]),           // 46
    // The second oscillator, the same ten as the first.
    P::cont("Frame 2", v::DEFAULTS[v::OSC2_FRAME], PERCENT),          // 47
    P::cont("Unison 2", v::DEFAULTS[v::OSC2_UNISON], PERCENT),        // 48
    P::cont("Detune 2", v::DEFAULTS[v::OSC2_DETUNE], CENTS),          // 49
    P::menu("Distortion 2", v::DEFAULTS[v::OSC2_DISTORTION], DISTORTIONS), // 50
    P::cont("Distort Amt 2", v::DEFAULTS[v::OSC2_DISTORTION_AMOUNT], PERCENT), // 51
    P::cont("Osc Level 2", v::DEFAULTS[v::OSC2_LEVEL], PERCENT),      // 52
    P::menu("Morph 2", v::DEFAULTS[v::OSC2_MORPH], MORPHS),           // 53
    P::cont("Morph Amt 2", v::DEFAULTS[v::OSC2_MORPH_AMOUNT], PERCENT), // 54
    P::cont("Detune Power 2", v::DEFAULTS[v::OSC2_DETUNE_POWER], PERCENT), // 55
    P::menu("Stack 2", v::DEFAULTS[v::OSC2_STACK_STYLE], STACK_STYLES), // 56
    // The third oscillator.
    P::cont("Frame 3", v::DEFAULTS[v::OSC3_FRAME], PERCENT),          // 57
    P::cont("Unison 3", v::DEFAULTS[v::OSC3_UNISON], PERCENT),        // 58
    P::cont("Detune 3", v::DEFAULTS[v::OSC3_DETUNE], CENTS),          // 59
    P::menu("Distortion 3", v::DEFAULTS[v::OSC3_DISTORTION], DISTORTIONS), // 60
    P::cont("Distort Amt 3", v::DEFAULTS[v::OSC3_DISTORTION_AMOUNT], PERCENT), // 61
    P::cont("Osc Level 3", v::DEFAULTS[v::OSC3_LEVEL], PERCENT),      // 62
    P::menu("Morph 3", v::DEFAULTS[v::OSC3_MORPH], MORPHS),           // 63
    P::cont("Morph Amt 3", v::DEFAULTS[v::OSC3_MORPH_AMOUNT], PERCENT), // 64
    P::cont("Detune Power 3", v::DEFAULTS[v::OSC3_DETUNE_POWER], PERCENT), // 65
    P::menu("Stack 3", v::DEFAULTS[v::OSC3_STACK_STYLE], STACK_STYLES), // 66
];

/// The module itself: an instrument, six pages of parameters under a tab strip.
pub static VITAL_SPEC: ModuleSpec = ModuleSpec::instrument(
    TYPE_ID,
    "Vital",
    "Vital",
    VITAL,
    &[],
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::module_spec;

    #[test]
    fn the_table_matches_the_engine() {
        assert_eq!(VITAL.len(), v::PARAMS);
        for (index, spec) in VITAL.iter().enumerate() {
            assert_eq!(spec.default, v::DEFAULTS[index], "param {index} {}", spec.name);
        }
        // The spec is registered and is an instrument.
        let spec = module_spec(TYPE_ID).expect("registered");
        assert_eq!(spec.display_name, "Vital");
        assert_eq!(spec.params.len(), v::PARAMS);
    }

    #[test]
    fn the_matrix_menus_name_the_parameters_they_drive() {
        // The menus hold one item an engine entry, in the engine's order, so a name reads the parameter it picks.
        assert_eq!(MORPHS.len(), v::MORPH_KINDS);
        assert_eq!(SOURCES.len(), v::SOURCES);
        assert_eq!(DESTINATIONS.len(), v::DESTINATIONS);
        for (item, name) in DESTINATIONS.iter().copied().enumerate() {
            let param = v::destination_of(item as f32 / (v::DESTINATIONS - 1) as f32);
            assert_eq!(VITAL[param].name, name, "destination item {item}");
        }
        // The source menu picks the same source the audio does, at every item.
        for (item, name) in SOURCES.iter().copied().enumerate() {
            let value = item as f32 / (v::SOURCES - 1) as f32;
            assert_eq!(format!("{:?}", v::source_of(value)), debug_source(name), "source item {item}");
        }
        // The morph menu likewise, and the defaults sit on an item so their text is a name.
        for (item, name) in MORPHS.iter().copied().enumerate() {
            let value = item as f32 / (v::MORPH_KINDS - 1) as f32;
            assert_eq!(format!("{:?}", v::morph_of(value)), debug_morph(name), "morph item {item}");
        }
        for index in [v::OSC_MORPH, v::MATRIX_SOURCE[0], v::MATRIX_SOURCE[1], v::MATRIX_SOURCE[2]] {
            let spec = &VITAL[index];
            let items = spec.kind.items();
            let text = spec.display_text(spec.default);
            assert!(items.iter().any(|item| text == *item), "param {index} {} reads {text:?}", spec.name);
        }
    }

    /// The menu label as the engine's enum prints it: "Amp Env" is `AmpEnvelope`, "Low Pass" is `LowPass`.
    fn debug_source(name: &str) -> String {
        match name {
            "Amp Env" => "AmpEnvelope",
            "Filter Env" => "FilterEnvelope",
            "LFO" => "Lfo",
            other => other,
        }
        .to_string()
    }

    fn debug_morph(name: &str) -> String {
        match name {
            "Low Pass" => "LowPass",
            "High Pass" => "HighPass",
            "Harmonic" => "HarmonicScale",
            "Form" => "FormScale",
            other => other,
        }
        .to_string()
    }
}

/// The module type id: after OTT's 1009.
pub const TYPE_ID: u16 = 1010;
