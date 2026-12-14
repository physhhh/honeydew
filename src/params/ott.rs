//! OTT ([`flm_audio::ott`]), FL Studio Mobile's own effect: its params and value texts, in the engine's order and laws.

use flm_audio::ott::{
    self as o, BAND_GAIN_MAX_DB, DEFAULTS, DEPTH, DOWNWARD, GAIN_H, GAIN_L, GAIN_M, IN_GAIN,
    IN_GAIN_MAX_DB, IN_GAIN_MIN_DB, PARAMS, STRENGTH_MAX, THRESH_H, THRESH_L, THRESH_M, TIME,
    TIME_MAX, UPWARD,
};

use super::{Display, ModuleSpec, ParamSpec as P};

/// 0…100 % rounded, as the plug-in's Depth reads.
const PERCENT: Display = Display::linear(0.0, 100.0, 0, " %");
/// 0…`max` %, the plug-in's Time (0…1000 %) and its Upwd, Dnwd and Thresh (0…200 %).
const fn strength(max: f64) -> Display {
    Display::linear(0.0, max, 0, " %")
}
/// A band gain: 0…6 dB.
const BAND_DB: Display = Display::linear(0.0, BAND_GAIN_MAX_DB as f64, 1, " dB");

const STRENGTH: Display = strength(STRENGTH_MAX as f64);
const TIME_LAW: Display = strength(TIME_MAX as f64);
const IN_GAIN_LAW: Display = Display::linear(IN_GAIN_MIN_DB as f64, IN_GAIN_MAX_DB as f64, 1, " dB");

static PARAM_SPECS: [P; PARAMS] = {
    let mut p = [P::ENABLE; PARAMS];
    p[DEPTH] = P::cont("Depth", DEFAULTS[DEPTH], PERCENT);
    p[TIME] = P::cont("Time", DEFAULTS[TIME], TIME_LAW);
    p[IN_GAIN] = P::cont("In Gain", DEFAULTS[IN_GAIN], IN_GAIN_LAW);
    p[UPWARD] = P::cont("Upward", DEFAULTS[UPWARD], STRENGTH);
    p[DOWNWARD] = P::cont("Downward", DEFAULTS[DOWNWARD], STRENGTH);
    p[THRESH_L] = P::cont("Thresh L", DEFAULTS[THRESH_L], STRENGTH);
    p[THRESH_M] = P::cont("Thresh M", DEFAULTS[THRESH_M], STRENGTH);
    p[THRESH_H] = P::cont("Thresh H", DEFAULTS[THRESH_H], STRENGTH);
    p[GAIN_L] = P::cont("Gain L", DEFAULTS[GAIN_L], BAND_DB);
    p[GAIN_M] = P::cont("Gain M", DEFAULTS[GAIN_M], BAND_DB);
    p[GAIN_H] = P::cont("Gain H", DEFAULTS[GAIN_H], BAND_DB);
    p
};

/// The module. Not in [`super::modules`]: that is FL Studio Mobile's effects.
pub static MODULE: ModuleSpec = ModuleSpec::effect(o::OTT, "OTT", "OTT", false, &PARAM_SPECS, &[]);
