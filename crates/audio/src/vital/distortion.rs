//! The oscillator's phase distortion, ported from `src/synthesis/producers/synth_oscillator.cpp`: the distort and
//! window function pairs (lines 60-140), the type table (`SynthOscillator::DistortionType`), the dispatch
//! `adjustPhase` / `getPhaseWindow` (1163-1195) and the amount shaping `setDistortionValues` (1020-1075).
//!
//! Phase is the same wrapping `u32` [`super::oscillator::Phase`] uses, and the arithmetic is Vital's own: it works in
//! signed `int` around `kHalfPhase = INT_MIN`, so a phase's signed form is the value reinterpreted as `i32`.

use super::oscillator::{Phase, PHASE_MULT};

/// `kHalfPhase`: half a cycle, as a signed phase.
pub const HALF_PHASE: i32 = i32::MIN;
/// `kMaxSyncPower`, `kMaxSync`: the sync multiplier's range and its phase scale.
pub const MAX_SYNC_POWER: f32 = 4.0;
pub const MAX_SYNC: f32 = 16.0;
/// `kMaxFmModulation`: how many phase steps one unit of FM modulation adds.
pub const MAX_FM_MODULATION: i32 = 48;
/// `kMaxQuantize`: the deepest a quantize distortion bites, as a fraction of the phase.
pub const MAX_QUANTIZE: f32 = 0.85;
/// `kDistortBits`: the phase's width in bits.
pub const DISTORT_BITS: f32 = 32.0;
/// `kMaxSqueezePercent`.
pub const MAX_SQUEEZE_PERCENT: f32 = 0.95;
/// `kFmPhaseMult`, `kPhaseMult / 8`.
pub const FM_PHASE_MULT: f32 = PHASE_MULT / 8.0;

/// `SynthOscillator::DistortionType`, in the original's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DistortionType {
    None,
    Sync,
    Formant,
    Quantize,
    Bend,
    Squeeze,
    PulseWidth,
    FmOscillatorA,
    FmOscillatorB,
    FmSample,
    RmOscillatorA,
    RmOscillatorB,
    RmSample,
}

impl DistortionType {
    /// `usesDistortionPhase`: the six types whose distortion reads the phase it started from.
    pub fn uses_distortion_phase(self) -> bool {
        matches!(
            self,
            DistortionType::Sync
                | DistortionType::Formant
                | DistortionType::Quantize
                | DistortionType::Bend
                | DistortionType::Squeeze
                | DistortionType::PulseWidth
        )
    }

    /// `isFirstModulation` / `isSecondModulation`: the types driven by oscillator A or B.
    pub fn is_first_modulation(self) -> bool {
        matches!(self, DistortionType::FmOscillatorA | DistortionType::RmOscillatorA)
    }

    pub fn is_second_modulation(self) -> bool {
        matches!(self, DistortionType::FmOscillatorB | DistortionType::RmOscillatorB)
    }
}

/// `utils::toFloat(phase)`: the signed value as a float.
fn to_float(value: i32) -> f32 {
    value as f32
}

/// `utils::toInt(float)`: truncation toward zero, then the 32-bit wrap a C++ cast has. Rust's `as i32` saturates
/// instead, which would pin a phase that ran past `INT_MAX` to the top of the range rather than wrapping it.
fn to_int(value: f32) -> i32 {
    let truncated = value.trunc() as i64;
    truncated as i32
}

/// The distort half of a type: `SynthOscillator::adjust_phase`.
pub fn adjust_phase(kind: DistortionType, phase: Phase, distortion: f32, distortion_phase: Phase) -> Phase {
    let signed = phase.0 as i32;
    let shifted = distortion_phase.0 as i32;
    match kind {
        DistortionType::Sync | DistortionType::Formant => Phase(sync_phase(signed, distortion) as u32),
        DistortionType::Quantize => Phase(quantize_phase(signed, distortion, shifted) as u32),
        DistortionType::Bend => Phase(bend_phase(signed, distortion, shifted) as u32),
        DistortionType::Squeeze => Phase(squeeze_phase(signed, distortion, shifted) as u32),
        DistortionType::PulseWidth => Phase(pulse_width_phase(signed, distortion) as u32),
        _ => phase,
    }
}

/// The window half: `SynthOscillator::get_phase_window`.
pub fn phase_window(kind: DistortionType, phase: Phase, distorted_phase: Phase) -> f32 {
    match kind {
        DistortionType::Formant => half_sin_window(phase),
        DistortionType::PulseWidth => pulse_width_window(distorted_phase),
        _ => 1.0,
    }
}

/// `syncPhase`: the phase running `distortion` times faster, restarted every cycle.
fn sync_phase(phase: i32, distortion: f32) -> i32 {
    let value = to_float(phase.wrapping_add(HALF_PHASE)) * distortion;
    to_int(value).wrapping_mul(MAX_SYNC as i32).wrapping_add(HALF_PHASE)
}

/// `quantizePhase`: the phase held on a grid of `distortion` steps.
fn quantize_phase(phase: i32, distortion: f32, distortion_phase: i32) -> i32 {
    let normal_phase = to_float(phase) * distortion / PHASE_MULT;
    let adjustment = to_float(distortion_phase) / PHASE_MULT;
    let floored = (normal_phase + adjustment).trunc() - adjustment;
    to_int((floored / distortion) * PHASE_MULT).wrapping_sub(distortion_phase)
}

/// `bendPhase`: a cubic that pushes the phase towards the start or the end.
fn bend_phase(phase: i32, distortion: f32, distortion_phase: i32) -> i32 {
    let float_phase = to_float(phase.wrapping_sub(distortion_phase)) / PHASE_MULT + 0.5;
    let distortion_offset = (distortion - distortion * distortion) * 2.0;
    let squared = float_phase * float_phase;
    let cubed = float_phase * squared;
    let scale = distortion * 3.0;
    let middle1 = (scale + distortion_offset) * (squared - cubed);
    let middle2 = (scale - distortion_offset) * (float_phase - squared * 2.0 + cubed);
    let new_phase = cubed + middle1 + middle2;
    to_int((new_phase - 0.5) * PHASE_MULT)
}

/// `squeezePhase`: the phase squeezed towards the centre.
fn squeeze_phase(phase: i32, distortion: f32, distortion_phase: i32) -> i32 {
    let center_phase = PHASE_MULT / 4.0;
    let max_phase = PHASE_MULT / 2.0;
    let float_phase = to_float(phase.wrapping_sub(distortion_phase));
    let positive = float_phase > 0.0;
    let float_phase = float_phase.abs();
    let pivot = distortion * center_phase;
    let right_half = float_phase > pivot;
    let left_phase = float_phase / distortion;
    let right_phase = max_phase - (max_phase - float_phase) / (2.0 - distortion);
    let new_phase = if right_half { right_phase } else { left_phase };
    to_int(if positive { new_phase } else { -new_phase })
}

/// `pulseWidthPhase`: the phase scaled, which moves the waveform's edge.
fn pulse_width_phase(phase: i32, distortion: f32) -> i32 {
    let distorted = to_float(phase) * distortion;
    // `utils::clamp(distorted_phase, INT_MIN, INT_MAX)`, which an f32 already satisfies.
    to_int(distorted)
}

/// `halfSinWindow`: the half sine that makes a formant's cycle an envelope.
fn half_sin_window(phase: Phase) -> f32 {
    // `kInvPhaseMult / 2`: a turn is `1 / (2 · 2^32)` of the signed phase.
    let normal_phase = to_float((phase.0 as i32).wrapping_add(i32::MAX)) / (PHASE_MULT * 2.0);
    // `futils::sin(x)`: Vital's sine approximation takes turns, not radians (`futils::sin` in futils.h).
    vital_sin(normal_phase + 0.25)
}

/// `pulseWidthWindow`: zero at exactly half a cycle, where the pulse's edge lands.
fn pulse_width_window(distorted_phase: Phase) -> f32 {
    if distorted_phase.0 as i32 == HALF_PHASE {
        0.0
    } else {
        1.0
    }
}

/// `futils::sin`: `quickSin` (a parabola over a turn) corrected towards a sine. Its input is a turn, not radians,
/// and the caller keeps it inside `0…0.5`, where the result stays in `−1.3…1`.
pub fn vital_sin(turn: f32) -> f32 {
    let approx = quick_sin(turn);
    approx * (0.776 + 0.224 * approx.abs())
}

/// `futils::quickSin`.
fn quick_sin(turn: f32) -> f32 {
    turn * (8.0 - 16.0 * turn.abs())
}

/// `setDistortionValues`: the amount a type actually distorts by, from its knob's `0…1`.
///
/// Sync and Formant spread the knob over `±kMaxSyncPower` in powers of two, Quantize turns it into a phase step,
/// Squeeze maps it into `1 − kMaxSqueezePercent … 1 + kMaxSqueezePercent`, Pulse Width into `1 … ∞`, and the FM and RM
/// types square it.
pub fn distortion_values(kind: DistortionType, amount: f32) -> f32 {
    match kind {
        DistortionType::FmOscillatorA
        | DistortionType::FmOscillatorB
        | DistortionType::FmSample
        | DistortionType::RmOscillatorA
        | DistortionType::RmOscillatorB
        | DistortionType::RmSample => amount * amount,
        DistortionType::Sync | DistortionType::Formant => {
            // `setPowerDistortionValues(values, 1, kMaxSyncPower, spread = false)` then `*= 1 / kMaxSync`.
            2f32.powf((amount - 0.5) * 2.0 * MAX_SYNC_POWER) / MAX_SYNC
        }
        DistortionType::Quantize => {
            let distortion = 1.0 - amount;
            let distortion = distortion * distortion * distortion * MAX_QUANTIZE;
            2f32.powf(distortion * DISTORT_BITS + 1.0)
        }
        DistortionType::Squeeze => amount * 2.0 * MAX_SQUEEZE_PERCENT + (1.0 - MAX_SQUEEZE_PERCENT),
        DistortionType::PulseWidth => 1.0 / (1.0 - amount).max(1.0 / u32::MAX as f32),
        DistortionType::None | DistortionType::Bend => amount,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phase(fraction: f32) -> Phase {
        Phase::from_fraction(fraction)
    }

    /// `adjust_phase` at an amount, as a fraction of a cycle.
    fn at(kind: DistortionType, amount: f32, fraction: f32) -> f32 {
        adjust_phase(kind, phase(fraction), amount, Phase(0)).fraction()
    }

    #[test]
    fn the_identity_amounts_leave_the_phase_alone() {
        // Each type is the identity where its amount law makes the amount 1: Sync, Bend and Squeeze at the middle of
        // the knob, Pulse Width at the bottom (`1 / (1 - knob)`).
        for (kind, knob) in [
            (DistortionType::Sync, 0.5),
            (DistortionType::Bend, 0.5),
            (DistortionType::Squeeze, 0.5),
            (DistortionType::PulseWidth, 0.0),
        ] {
            let amount = distortion_values(kind, knob);
            for k in 0..64 {
                let fraction = k as f32 / 64.0;
                let got = at(kind, amount, fraction);
                let drift = (got - fraction).abs();
                let drift = drift.min(1.0 - drift);
                assert!(drift < 1e-3, "{kind:?} at {fraction}: {got} (amount {amount})");
            }
        }
    }

    #[test]
    fn the_distortions_map_known_phases_to_known_values() {
        // Each value is the C++ expression worked by hand, so a change in the port shows up as a number.
        // Sync at 1/64: a quarter cycle lands at 7/16, a quarter below half (the phase counts from −½).
        assert!((at(DistortionType::Sync, 1.0 / 64.0, 0.25) - 0.4375).abs() < 1e-5);
        // Bend at 0.25: the cubic pushes an early phase down and a late one up.
        assert!((at(DistortionType::Bend, 0.25, 0.1) - 0.914).abs() < 1e-2);
        assert!((at(DistortionType::Bend, 0.25, 0.25) - 0.09765625).abs() < 1e-5);
        assert!((at(DistortionType::Bend, 0.25, 0.75) - 0.62109375).abs() < 1e-5);
        // Squeeze at 0.525: each half of the cycle is scaled by the amount.
        assert!((at(DistortionType::Squeeze, 0.525, 0.1) - 0.19047621).abs() < 1e-4);
        // Pulse Width at 1.5: half a cycle, scaled, taken from the negative side.
        assert!((at(DistortionType::PulseWidth, 1.5, 0.5) - 0.25).abs() < 1e-3);
        // Quantize at 2: the first half cycle is one step.
        assert!(at(DistortionType::Quantize, 2.0, 0.1).abs() < 1e-5);
    }

    #[test]
    fn every_type_stays_finite_over_its_whole_range() {
        for kind in [
            DistortionType::None,
            DistortionType::Sync,
            DistortionType::Formant,
            DistortionType::Quantize,
            DistortionType::Bend,
            DistortionType::Squeeze,
            DistortionType::PulseWidth,
        ] {
            for step in 0..=20 {
                let amount = distortion_values(kind, step as f32 / 20.0);
                for i in 0..64 {
                    let fraction = i as f32 / 64.0;
                    let out = adjust_phase(kind, phase(fraction), amount, Phase(0));
                    assert!(out.fraction().is_finite(), "{kind:?} {amount} {fraction}");
                    assert!(phase_window(kind, phase(fraction), out).is_finite(), "{kind:?} window");
                }
            }
        }
    }

    #[test]
    fn pulse_width_shuts_the_window_at_the_edge() {
        assert_eq!(pulse_width_window(Phase(HALF_PHASE as u32)), 0.0);
        assert_eq!(pulse_width_window(Phase(0)), 1.0);
        // Only the exact edge is shut.
        assert_eq!(pulse_width_window(Phase(HALF_PHASE as u32 + 1)), 1.0);
    }

    #[test]
    fn the_formant_window_is_the_half_sine() {
        // The window is `futils::sin` over the shifted phase: clear at a cycle's start, full at its middle.
        assert!(half_sin_window(phase(0.0)).abs() < 1e-2, "{}", half_sin_window(phase(0.0)));
        assert!((half_sin_window(phase(0.5)) - 1.0).abs() < 1e-2, "{}", half_sin_window(phase(0.5)));
        // `futils::sin`'s own shape: zero at a turn's start, one at its quarter, zero at its half.
        assert!(vital_sin(0.0).abs() < 1e-6);
        assert!((vital_sin(0.25) - 1.0).abs() < 1e-6, "{}", vital_sin(0.25));
        assert!(vital_sin(0.5).abs() < 1e-6);
    }

    #[test]
    fn the_amounts_take_the_shapes_the_original_gives_them() {
        // Sync spreads over 2^±4 and is then scaled by 1/16: the middle of the knob is 1/16, the top 1, the bottom
        // 1/256.
        assert!((distortion_values(DistortionType::Sync, 0.5) - 1.0 / 16.0).abs() < 1e-6);
        assert!((distortion_values(DistortionType::Sync, 1.0) - 1.0).abs() < 1e-6);
        assert!((distortion_values(DistortionType::Sync, 0.0) - 1.0 / 256.0).abs() < 1e-6);
        // Squeeze spans 0.05…1.95; Pulse Width starts at 1 and grows without bound.
        assert!((distortion_values(DistortionType::Squeeze, 0.0) - 0.05).abs() < 1e-6);
        assert!((distortion_values(DistortionType::Squeeze, 1.0) - 1.95).abs() < 1e-6);
        assert!((distortion_values(DistortionType::PulseWidth, 0.0) - 1.0).abs() < 1e-6);
        assert!(distortion_values(DistortionType::PulseWidth, 0.999) > 900.0);
        // Quantize bites deeper as its knob falls; the FM types square the knob.
        assert!(
            distortion_values(DistortionType::Quantize, 0.1) > distortion_values(DistortionType::Quantize, 0.9)
        );
        assert!((distortion_values(DistortionType::FmOscillatorA, 0.5) - 0.25).abs() < 1e-6);
        // Bend passes its knob through untouched.
        assert!((distortion_values(DistortionType::Bend, 0.37) - 0.37).abs() < 1e-6);
    }

    #[test]
    fn the_type_table_answers_as_the_original_does() {
        for kind in [
            DistortionType::Sync,
            DistortionType::Formant,
            DistortionType::Quantize,
            DistortionType::Bend,
            DistortionType::Squeeze,
            DistortionType::PulseWidth,
        ] {
            assert!(kind.uses_distortion_phase(), "{kind:?}");
        }
        for kind in [DistortionType::None, DistortionType::FmOscillatorA, DistortionType::RmSample] {
            assert!(!kind.uses_distortion_phase(), "{kind:?}");
        }
        assert!(DistortionType::FmOscillatorA.is_first_modulation());
        assert!(DistortionType::FmOscillatorB.is_second_modulation());
        assert!(!DistortionType::RmOscillatorA.is_second_modulation());
    }
}
