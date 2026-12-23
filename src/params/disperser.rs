//! Disperser ([`flm_audio::disperser`]), a port of Sout Audio's free IM_DISPERSER: its params and value texts, in the
//! engine's order and laws.

use flm_audio::disperser::{self as d, AMOUNT, DEFAULTS, FREQUENCY, PARAMS, SPREAD};

use super::{Display, ModuleSpec, ParamSpec as P};

/// Frequency: 20·1000^v Hz, "115.4 Hz" below 1 kHz and "1.50 kHz" above.
const FREQ: Display = Display::Freq {
    min: 20.0,
    max: 20_000.0,
    hz_decimals: 1,
    khz_decimals: 2,
};
/// Spread: 0.1·20 000^v Hz, the same Hz/kHz text.
const SPREAD_LAW: Display = Display::Freq {
    min: 0.1,
    max: 2_000.0,
    hz_decimals: 1,
    khz_decimals: 2,
};
/// Amount: 0…100 sections, an integer.
const AMOUNT_LAW: Display = Display::linear(0.0, 100.0, 0, "");

static PARAM_SPECS: [P; PARAMS] = {
    let mut p = [P::ENABLE; PARAMS];
    p[FREQUENCY] = P::cont("Frequency", DEFAULTS[FREQUENCY], FREQ);
    p[SPREAD] = P::cont("Spread", DEFAULTS[SPREAD], SPREAD_LAW);
    p[AMOUNT] = P::cont("Amount", DEFAULTS[AMOUNT], AMOUNT_LAW);
    p
};

/// The module. Not in [`super::modules`]: that is FL Studio Mobile's effects.
pub static MODULE: ModuleSpec =
    ModuleSpec::effect(d::DISPERSER, "Disperser", "Disperser", false, &PARAM_SPECS, &[]);
