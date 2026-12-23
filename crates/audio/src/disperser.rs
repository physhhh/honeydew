//! Disperser (module type [`DISPERSER`]), a port of Sout Audio's free IM_DISPERSER, itself built on IAMMRGODIE's
//! `i_am_dsp` `Disperser`: a stack of identical all-pass filters that smears a signal's phase around a cutoff, turning
//! a transient into a "dispersed" wash — the classic bass/percussion phase-shaper.
//!
//! Each section is an RBJ band-pass redesigned as an all-pass, exactly as the reference's `transform_to_allpass`:
//! the band-pass coefficients are `b = [α, 0, −α] / (1+α)`, `a = [−2·cos, 1−α] / (1+α)`, and the all-pass transform
//! `b0 ← 2·b0 − 1`, `b1 ← 2·b1 − a1`, `b2 ← 2·b2 − a2` leaves `a` alone, yielding a unity-gain section that only moves
//! phase. Every section shares one set of coefficients — the design runs once and the numbers are copied — so a cutoff
//! sweep costs one design per move, not one per section.
//!
//! **Params**, normalised, in this order (the saved one): 0 Enable, [`FREQUENCY`] (the cutoff, Hz), [`SPREAD`] (the
//! bandwidth, Hz), [`AMOUNT`] (the number of sections, 0…100). The laws from `v`:
//! - Frequency `20·1000^v` Hz, 20…20 000, the plug-in's skewed Frequency;
//! - Spread `0.1·20 000^v` Hz, 0.1…2 000, the plug-in's skewed Spread;
//! - Amount `100·v` sections, the plug-in's 0…100 count.
//!
//! The plug-in's defaults — 1145 Hz on both Frequency and Spread and 80 sections — are the defaults here too. Nothing
//! allocates while it runs: the sections are a fixed [`MAX_SECTIONS`]-long array and `Amount` only moves the active
//! count, the states are zeroed on [`DisperserState::reset`] and every state write goes through [`flush`] so a tail
//! ends instead of circling as subnormal floats.

use std::f32::consts::PI;

use crate::biquad::flush;

/// The module type: after OTT's 1009 and Vital's 1010.
pub const DISPERSER: u16 = 1011;

/// Cutoff (Hz), the plug-in's Frequency.
pub const FREQUENCY: usize = 1;
/// Bandwidth (Hz), the plug-in's Spread.
pub const SPREAD: usize = 2;
/// The number of all-pass sections, the plug-in's Amount (0…100).
pub const AMOUNT: usize = 3;
/// Enable and the three above.
pub const PARAMS: usize = 4;

/// The most sections [`AMOUNT`] asks for, the plug-in's 0…100.
pub const MAX_SECTIONS: usize = 100;

/// Frequency for `v`, Hz: `20·1000^v`.
pub fn frequency_hz(v: f32) -> f32 {
    20.0 * 1000.0_f32.powf(v.clamp(0.0, 1.0))
}

/// Spread for `v`, Hz: `0.1·20 000^v`.
pub fn spread_hz(v: f32) -> f32 {
    0.1 * 20_000.0_f32.powf(v.clamp(0.0, 1.0))
}

/// Amount for `v`, a section count: `100·v`, rounded to the nearest whole section.
pub fn amount_sections(v: f32) -> usize {
    (v.clamp(0.0, 1.0) * 100.0).round() as usize
}

/// Enable, Frequency 1145 Hz, Spread 1145 Hz, Amount 80: the plug-in's default patch.
pub const DEFAULTS: [f32; PARAMS] = [
    1.0,
    0.585_925_16, // Frequency: 1145 Hz
    0.943_682_20, // Spread: 1145 Hz
    0.8,          // Amount: 80 sections
];

/// The lowest cutoff a section may be designed for, Hz (the reference's `MIN_FREQUENCY`).
const MIN_FREQUENCY: f32 = 10.0;
/// The highest cutoff, as a fraction of the sample rate (the reference's `MAX_FREQUENCY_RATIO`). At exactly Nyquist the
/// coefficients land on the unit circle and a single section diverges to NaN, so the design keeps a little short.
const MAX_FREQUENCY_RATIO: f32 = 0.49;

/// The phase (radians, in [0, 2π)) one all-pass section moves at `frequency`, for the given coefficients and sample
/// rate.
fn section_phase(coeff: [f32; 5], sample_rate: f32, frequency: f32) -> f32 {
    let [b0, b1, b2, a1, a2] = coeff;
    let w = 2.0 * PI * frequency / sample_rate;
    let (sin, cos) = w.sin_cos();
    let cos2 = 2.0 * cos * cos - 1.0;
    let sin2 = 2.0 * cos * sin;
    let real_n = b0 + b1 * cos + b2 * cos2;
    let imag_n = -(b1 * sin + b2 * sin2);
    let real_d = 1.0 + a1 * cos + a2 * cos2;
    let imag_d = -(a1 * sin + a2 * sin2);
    (imag_n.atan2(real_n) - imag_d.atan2(real_d)).rem_euclid(2.0 * PI)
}

/// The disperser's total phase response (radians, in [0, 2π)) at `frequency`: one section's phase times the count. The
/// panel draws this as the phase curve, and the tests read it directly, so the curve and the audio share the math.
pub fn phase_response(
    cutoff: f32,
    bandwidth: f32,
    sample_rate: f32,
    sections: usize,
    frequency: f32,
) -> f32 {
    let coeff = design_allpass(cutoff, bandwidth, sample_rate);
    (section_phase(coeff, sample_rate, frequency) * sections as f32).rem_euclid(2.0 * PI)
}

/// The coefficients of one all-pass section, `[b0, b1, b2, a1, a2]`, shared by every section.
fn design_allpass(cutoff: f32, bandwidth: f32, sample_rate: f32) -> [f32; 5] {
    let cutoff = cutoff.clamp(MIN_FREQUENCY, sample_rate * MAX_FREQUENCY_RATIO);
    let w0 = 2.0 * PI * cutoff / sample_rate;
    let q = cutoff / bandwidth.max(1e-3);
    let alpha = w0.sin() / (2.0 * q);
    let cos = w0.cos();
    let a0 = 1.0 + alpha;
    // The RBJ band-pass, normalised by a0.
    let b0 = alpha / a0;
    let b1 = 0.0;
    let b2 = -alpha / a0;
    let a1 = -2.0 * cos / a0;
    let a2 = (1.0 - alpha) / a0;
    // The all-pass transform.
    [2.0 * b0 - 1.0, 2.0 * b1 - a1, 2.0 * b2 - a2, a1, a2]
}

/// One all-pass section's per-channel state, in direct-form I.
#[derive(Clone, Copy)]
struct Section {
    x1: [f32; 2],
    x2: [f32; 2],
    y1: [f32; 2],
    y2: [f32; 2],
}

impl Default for Section {
    fn default() -> Self {
        Self {
            x1: [0.0; 2],
            x2: [0.0; 2],
            y1: [0.0; 2],
            y2: [0.0; 2],
        }
    }
}

pub struct DisperserState {
    sample_rate: f32,
    /// The shared coefficients, `[b0, b1, b2, a1, a2]`.
    coeff: [f32; 5],
    /// How many of [`Self::sections`] are active.
    count: usize,
    sections: [Section; MAX_SECTIONS],
}

impl DisperserState {
    pub fn new(params: &[f32], sample_rate: f32) -> Self {
        let mut state = Self {
            sample_rate,
            coeff: [0.0; 5],
            count: 0,
            sections: [Section::default(); MAX_SECTIONS],
        };
        state.refresh(params, sample_rate);
        state
    }

    pub fn refresh(&mut self, params: &[f32], sample_rate: f32) {
        if sample_rate != self.sample_rate {
            *self = Self::new(params, sample_rate);
            return;
        }
        let at = |i: usize| params.get(i).copied().unwrap_or(0.0);
        let cutoff = frequency_hz(at(FREQUENCY));
        let bandwidth = spread_hz(at(SPREAD));
        self.count = amount_sections(at(AMOUNT)).min(MAX_SECTIONS);
        self.coeff = design_allpass(cutoff, bandwidth, sample_rate);
    }

    pub fn reset(&mut self) {
        for section in &mut self.sections {
            *section = Section::default();
        }
    }

    pub fn process_frame(&mut self, l: f32, r: f32) -> (f32, f32) {
        let [b0, b1, b2, a1, a2] = self.coeff;
        let mut x = [l, r];
        for section in &mut self.sections[..self.count] {
            for channel in 0..2 {
                let input = x[channel];
                let y = b0 * input + b1 * section.x1[channel] + b2 * section.x2[channel]
                    - a1 * section.y1[channel]
                    - a2 * section.y2[channel];
                section.x2[channel] = section.x1[channel];
                section.x1[channel] = input;
                section.y2[channel] = section.y1[channel];
                section.y1[channel] = flush(y);
                x[channel] = y;
            }
        }
        (x[0], x[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(params: &[(usize, f32)]) -> DisperserState {
        let mut values = DEFAULTS;
        for &(i, v) in params {
            values[i] = v;
        }
        DisperserState::new(&values, 48_000.0)
    }

    /// The amount of a 1 kHz sine the disperser leaves in `frames` of output, as an RMS on the left channel, measured
    /// after a one-second settle.
    fn rms(state: &mut DisperserState, frames: usize) -> f32 {
        let step = 2.0 * PI * 1_000.0 / 48_000.0;
        let total = frames + 48_000;
        let mut sum = 0.0_f64;
        for i in 0..total {
            let x = 0.5 * (step * i as f32).sin();
            let (l, _r) = state.process_frame(x, x);
            if i >= frames {
                sum += (l as f64) * (l as f64);
            }
        }
        (sum / frames as f64).sqrt() as f32
    }

    /// An all-pass section leaves the level alone: unity gain, however many sections stack.
    #[test]
    fn a_stack_of_sections_keeps_the_level() {
        for amount in [1.0, 0.5, 1.0] {
            let mut state = with(&[(AMOUNT, amount)]);
            let out = rms(&mut state, 48_000);
            let input = 0.5 / 2.0_f32.sqrt();
            assert!(
                (out / input - 1.0).abs() < 0.02,
                "Amount {amount} changed the level to {}",
                out / input
            );
        }
    }

    /// More sections move more phase: the total phase at 1 kHz grows with the count.
    #[test]
    fn more_sections_move_more_phase() {
        let phase = |amount: usize| -> f32 {
            phase_response(
                frequency_hz(DEFAULTS[FREQUENCY]),
                spread_hz(DEFAULTS[SPREAD]),
                48_000.0,
                amount,
                1_000.0,
            )
        };
        // 80 sections wrap phase past 2π; unwind the wrap to compare magnitudes.
        let one = phase(1);
        let many = phase(80);
        let many_unwrapped = many + (many < one) as u8 as f32 * 2.0 * PI;
        assert!(
            many_unwrapped > one,
            "a stack of 80 did not move more phase than one ({one} vs {many})"
        );
    }

    /// Amount at zero is identity: the samples pass through untouched.
    #[test]
    fn zero_sections_are_identity() {
        let mut state = with(&[(AMOUNT, 0.0)]);
        for i in 0..100 {
            let x = (i as f32 * 0.1).sin();
            let (l, r) = state.process_frame(x, -x);
            assert_eq!(l, x);
            assert_eq!(r, -x);
        }
    }
}
