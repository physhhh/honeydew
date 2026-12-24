//! Chroma ([`flm_audio::chroma`]), a port of Lyxberg's free HyperArea2.0: its params and value texts, in the
//! engine's order and laws.

use flm_audio::chroma::{
    self as c, DEGREES, DEFAULTS, EQ1_FREQ, EQ2_FREQ, EQ2_GAIN, EQ3_FREQ, EQ3_GAIN, EQ4_FREQ, EQ4_GAIN, MIX, OCTAVE,
    OUTPUT, PARAMS, ROOT, SCALE, SHIFT,
};

use super::{Display, ModuleSpec, ParamSpec as P};

/// The twelve roots.
const NOTES: &[&str] = &["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
/// The eight scales and Custom.
const SCALE_ITEMS: &[&str] = &[
    "Chromatic",
    "Major",
    "Minor",
    "Minor Pentatonic",
    "Major Pentatonic",
    "Dorian",
    "Phrygian",
    "Harmonic Minor",
    "Custom",
];
/// The octaves, centred.
const OCTAVE_ITEMS: &[&str] = &["-2", "-1", "0", "+1", "+2"];

/// A frequency's text: "Hz" below 1 kHz, "kHz" from there.
fn hz_text(hz: f32) -> String {
    if hz >= 1000.0 {
        format!("{:.2} kHz", hz / 1000.0)
    } else {
        format!("{hz:.0} Hz")
    }
}

/// EQ 1: the high-pass, 20…2000 Hz, skew 0.35.
fn eq1_text(v: f32) -> String {
    hz_text(c::skewed(20.0, 2000.0, 0.35, v))
}

/// EQ 2/3: a peaking band, 30…18 000 Hz, skew 0.28.
fn eq_peak_text(v: f32) -> String {
    hz_text(c::skewed(30.0, 18_000.0, 0.28, v))
}

/// EQ 4: the high shelf, 200…20 000 Hz, skew 0.35.
fn eq4_text(v: f32) -> String {
    hz_text(c::skewed(200.0, 20_000.0, 0.35, v))
}

static PARAM_SPECS: [P; PARAMS] = {
    let mut p = [P::ENABLE; PARAMS];
    p[ROOT] = P::menu("Root", DEFAULTS[ROOT], NOTES);
    p[SCALE] = P::menu("Scale", DEFAULTS[SCALE], SCALE_ITEMS);
    p[OCTAVE] = P::menu("Octave", DEFAULTS[OCTAVE], OCTAVE_ITEMS);
    p[SHIFT] = P::cont("Shift", DEFAULTS[SHIFT], Display::linear(-24.0, 24.0, 0, " st"));
    p[MIX] = P::cont("Mix", DEFAULTS[MIX], Display::linear(0.0, 100.0, 0, " %"));
    p[OUTPUT] = P::cont("Output", DEFAULTS[OUTPUT], Display::linear(-24.0, 24.0, 1, " dB"));
    p[EQ1_FREQ] = P::cont("EQ 1 Freq", DEFAULTS[EQ1_FREQ], Display::Custom(eq1_text));
    p[EQ2_FREQ] = P::cont("EQ 2 Freq", DEFAULTS[EQ2_FREQ], Display::Custom(eq_peak_text));
    p[EQ2_GAIN] = P::cont("EQ 2 Gain", DEFAULTS[EQ2_GAIN], Display::linear(-18.0, 18.0, 1, " dB"));
    p[EQ3_FREQ] = P::cont("EQ 3 Freq", DEFAULTS[EQ3_FREQ], Display::Custom(eq_peak_text));
    p[EQ3_GAIN] = P::cont("EQ 3 Gain", DEFAULTS[EQ3_GAIN], Display::linear(-18.0, 18.0, 1, " dB"));
    p[EQ4_FREQ] = P::cont("EQ 4 Freq", DEFAULTS[EQ4_FREQ], Display::Custom(eq4_text));
    p[EQ4_GAIN] = P::cont("EQ 4 Gain", DEFAULTS[EQ4_GAIN], Display::linear(-18.0, 18.0, 1, " dB"));
    p[DEGREES] = P::toggle("Deg 0", DEFAULTS[DEGREES]);
    p[DEGREES + 1] = P::toggle("Deg 1", DEFAULTS[DEGREES + 1]);
    p[DEGREES + 2] = P::toggle("Deg 2", DEFAULTS[DEGREES + 2]);
    p[DEGREES + 3] = P::toggle("Deg 3", DEFAULTS[DEGREES + 3]);
    p[DEGREES + 4] = P::toggle("Deg 4", DEFAULTS[DEGREES + 4]);
    p[DEGREES + 5] = P::toggle("Deg 5", DEFAULTS[DEGREES + 5]);
    p[DEGREES + 6] = P::toggle("Deg 6", DEFAULTS[DEGREES + 6]);
    p[DEGREES + 7] = P::toggle("Deg 7", DEFAULTS[DEGREES + 7]);
    p[DEGREES + 8] = P::toggle("Deg 8", DEFAULTS[DEGREES + 8]);
    p[DEGREES + 9] = P::toggle("Deg 9", DEFAULTS[DEGREES + 9]);
    p[DEGREES + 10] = P::toggle("Deg 10", DEFAULTS[DEGREES + 10]);
    p[DEGREES + 11] = P::toggle("Deg 11", DEFAULTS[DEGREES + 11]);
    p
};

/// The module. Not in [`super::modules`]: that is FL Studio Mobile's effects.
pub static MODULE: ModuleSpec =
    ModuleSpec::effect(c::CHROMA, "Chroma", "Chroma", false, &PARAM_SPECS, &[]);
