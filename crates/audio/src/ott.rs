//! OTT (module type [`OTT`]), a port of Xfer Records' free OTT: a three-band upward/downward compressor.
//!
//! The modelling is David Braun's `xfer_ott` in Faust's `compressors.lib` (MIT), fitted constant by constant to
//! measurements of the plug-in binary (v1.3.1): static curves within 0.03-0.04 dB (median), 1 dB at most. The port
//! keeps its structure, its fitted numbers and the two single-precision guards; what is not ported is the plug-in's
//! "Clean XOV" crossover option (the reference leaves it out too) and its release counted in samples.
//!
//! **Split.** Two series 4th-order Linkwitz-Riley crossovers, at [`F1`] and [`F2`]: `low` is the low-pass at F1
//! followed by the 2nd-order all-pass at F2 that lines it up with the other two; the high-pass at F1 is split again
//! into `mid` (low-pass at F2) and `high` (high-pass at F2). Each section is a Simper state-variable filter, the
//! low-pass and high-pass cascaded twice at Q = 1/√2. The three bands sum back flat.
//!
//! **Bands.** Per band, a switching one-pole envelope on the channels' mean square `(l² + r²)/2` (channels linked as
//! the plug-in links them), attack fixed per band, release a fitted piecewise law of Time. The band's gain in dB is
//! `makeup + upward − downward`, floored:
//! - makeup, a cubic in Depth (0 dB at Depth 0, the fitted band gain at Depth 1);
//! - upward, a soft knee rising at about 0.75:1 below its threshold at Depth 1, scaled by Depth and Upward, capped
//!   at about 36 dB: loud enough to lift quiet material, which is what OTT is for;
//! - downward, a soft knee into an infinite-ratio ceiling above its threshold, scaled by a piecewise law of Downward
//!   and by a cubic of Depth;
//! - the floor, −26.3 / −31.7 / −26.0 dB, reached with loud input at low thresholds.
//! Thresh moves both of a band's knees together, 23.0 / 23.7 / 24.0 dB per unit.
//!
//! **Params**, normalized, in this order (the saved one): 0 Enable, [`DEPTH`], [`TIME`], [`IN_GAIN`], [`UPWARD`],
//! [`DOWNWARD`], [`THRESH_L`], [`THRESH_M`], [`THRESH_H`], [`GAIN_L`], [`GAIN_M`], [`GAIN_H`]. Post Gain, Mix and Wet
//! Pan are the rack's (`CommonModule`), which is why the plug-in's Out Gain has no param here, and the plug-in's
//! per-branch bypasses, its "Clean XOV" and its strength knobs are off the model: the bars carry the thresholds and
//! both branches always run. The laws from `v`:
//! - Depth `v`: the plug-in's Depth, 0-100 %.
//! - Time `1000v` %: the plug-in's Time, 0-1000 %; it scales the release only, as on the plug-in.
//! - In Gain [`IN_GAIN_MIN_DB`]`…`[`IN_GAIN_MAX_DB`] dB, linear in `v` (the plug-in's law runs from −∞, its readout
//!   stops at +19.1 dB; this one stays a readable linear range, `0.5` being 0 dB).
//! - Upward `2v`, Downward `2v`: 0-200 %, 100 % at the middle.
//! - Thresh L/M/H `2v`: 0-200 %, 100 % at the middle.
//! - Gain L/M/H `6v` dB: 0-6 dB of per-band makeup, as the plug-in's band gains.
//!
//! **Peaks.** Like the plug-in the output can peak well above the input: the attack takes a few ms and a quiet band
//! sits at up to about +50 dB of upward gain, so a tone starting after silence overshoots its steady level by about
//! 10 dB. A Limiter after it is the usual pairing.
//!
//! Nothing allocates while it runs.

/// The module type: FL Studio Mobile's own id, which a song file keeps apart from FL Studio Mobile's modules.
pub const OTT: u16 = 1009;

pub const DEPTH: usize = 1;
pub const TIME: usize = 2;
pub const IN_GAIN: usize = 3;
pub const UPWARD: usize = 4;
pub const DOWNWARD: usize = 5;
pub const THRESH_L: usize = 6;
pub const THRESH_M: usize = 7;
pub const THRESH_H: usize = 8;
pub const GAIN_L: usize = 9;
pub const GAIN_M: usize = 10;
pub const GAIN_H: usize = 11;
/// Enable and the eleven above.
pub const PARAMS: usize = 12;

/// Enable, Depth 100 %, Time 100 %, In Gain 0 dB, Upward and Downward 100 %, Thresh 100 %, 0 dB of band gain: the
/// plug-in's default patch.
pub const DEFAULTS: [f32; PARAMS] = [
    1.0,
    1.0, // Depth
    0.1, // Time: 100 %
    0.5, // In Gain: 0 dB
    0.5, // Upward: 100 %
    0.5, // Downward: 100 %
    0.5, // Thresh L
    0.5, // Thresh M
    0.5, // Thresh H
    0.0, // Gain L
    0.0, // Gain M
    0.0, // Gain H
];

/// The In Gain range, dB, the ends of [`IN_GAIN`]'s law.
pub const IN_GAIN_MIN_DB: f32 = -18.0;
pub const IN_GAIN_MAX_DB: f32 = 18.0;
/// The most Time asks for, percent of the plug-in's Time knob.
pub const TIME_MAX: f32 = 1000.0;
/// Upward, Downward and Thresh at the top of their range, percent.
pub const STRENGTH_MAX: f32 = 200.0;
/// A band gain's top, dB.
pub const BAND_GAIN_MAX_DB: f32 = 6.0;

/// In Gain for `v`, dB.
pub fn in_gain_db(v: f32) -> f32 {
    IN_GAIN_MIN_DB + (IN_GAIN_MAX_DB - IN_GAIN_MIN_DB) * v.clamp(0.0, 1.0)
}

/// Time for `v`, percent.
pub fn time_percent(v: f32) -> f32 {
    TIME_MAX * v.clamp(0.0, 1.0)
}

/// Upward, Downward or a band's Thresh for `v`, percent.
pub fn strength_percent(v: f32) -> f32 {
    STRENGTH_MAX * v.clamp(0.0, 1.0)
}

/// A band gain for `v`, dB.
pub fn band_gain_db(v: f32) -> f32 {
    BAND_GAIN_MAX_DB * v.clamp(0.0, 1.0)
}

// ---- the fitted constants of the reference, per band (0 low, 1 mid, 2 high) ----

/// The crossovers, Hz: the reference's `F1` and `F2`.
const F1: f32 = 88.3;
const F2: f32 = 2500.0;

/// Upward knee, dB: threshold, knee width, slope, cap.
const TU: [f32; 3] = [-46.0171, -46.5885, -47.4393];
const WU: [f32; 3] = [0.0552, 0.4509, 0.0338];
const SU: [f32; 3] = [0.74786, 0.75601, 0.74738];
const CU: [f32; 3] = [35.901, 36.285, 35.872];
/// Downward knee, dB: threshold and knee width.
const TD: [f32; 3] = [-38.9401, -34.8204, -41.6879];
const WD: [f32; 3] = [0.5, 0.530023, 0.5];
/// Makeup gain at Depth 1, dB.
const MK: [f32; 3] = [14.0348, 9.05203, 14.064];
/// The floor on a band's gain, dB.
const GMIN: [f32; 3] = [-26.26, -31.70, -25.95];
/// Attack, s.
const TA: [f32; 3] = [0.00621537, 0.006, 0.0096577];
/// Release at Time 0, 50 and 100 %, s.
const TR0: [f32; 3] = [0.0100376, 0.0118089, 0.00702632];
const TR50: [f32; 3] = [0.0148167, 0.0174314, 0.00702632];
const TR100: [f32; 3] = [0.030877, 0.030877, 0.0103717];
/// Threshold shift per unit of Thresh above 100 %, dB.
const TSHIFT: [f32; 3] = [23.009, 23.743, 24.021];

/// Depth's makeup shape (a cubic through the origin, 1 at Depth 1).
fn makeup_shape(k: usize, d: f32) -> f32 {
    match k {
        0 => d * (1.83819 + d * (-1.21424 + d * 0.37606)),
        1 => d * (1.63851 + d * (-0.83224 + d * 0.19373)),
        _ => d * (1.84440 + d * (-1.22723 + d * 0.38284)),
    }
}

/// Depth's downward shape (a cubic through the origin, 1 at Depth 1).
fn down_shape(k: usize, d: f32) -> f32 {
    match k {
        0 => d * (0.96509 + d * (0.03154 + d * 0.00337)),
        1 => d * (0.96161 + d * (0.02205 + d * 0.01634)),
        _ => d * (0.97286 + d * (0.05778 + d * -0.03064)),
    }
}

/// Downward strength's piecewise-linear law, 1 at 100 %, continuing straight to 2 at 200 %.
fn down_strength(p: f32) -> f32 {
    const P: [f32; 6] = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0];
    const V: [f32; 6] = [0.0, 0.189716, 0.389364, 0.590038, 0.793116, 1.0];
    if p >= 1.0 {
        return p;
    }
    if p <= 0.0 {
        return 0.0;
    }
    let mut i = 1;
    while i < P.len() && p > P[i] {
        i += 1;
    }
    let (p0, p1) = (P[i - 1], P[i]);
    let (v0, v1) = (V[i - 1], V[i]);
    v0 + (v1 - v0) * (p - p0) / (p1 - p0)
}

/// A band's release constant at `pct` percent of Time, s: the reference's breakpoints.
fn release(k: usize, pct: f32) -> f32 {
    let (a, b, c) = (TR0[k], TR50[k], TR100[k]);
    if pct <= 50.0 {
        a + (b - a) * (pct / 50.0)
    } else {
        b + (c - b) * ((pct - 50.0) / 50.0)
    }
}

/// The softplus hinge: 0 below `z = 0`, `z` above, `w` dB wide in between.
fn soft(w: f32, z: f32) -> f32 {
    z.max(0.0) + w * (-z.abs() / w).exp().ln_1p()
}

fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// A Simper state-variable section (the reference's `svf`, a trapezoidal state-variable filter).
#[derive(Clone, Copy, Default)]
struct Svf {
    ic1: f32,
    ic2: f32,
}

impl Svf {
    /// The low-pass of `x`.
    #[inline]
    fn lp(&mut self, g: f32, k: f32, x: f32) -> f32 {
        self.run(g, k, x).2
    }

    /// The high-pass of `x`.
    #[inline]
    fn hp(&mut self, g: f32, k: f32, x: f32) -> f32 {
        self.run(g, k, x).0
    }

    /// The all-pass of `x`.
    #[inline]
    fn ap(&mut self, g: f32, k: f32, x: f32) -> f32 {
        let (_, v1, _) = self.run(g, k, x);
        x - 2.0 * k * v1
    }

    /// The section's `(high-pass, band-pass, low-pass)` of `x`, its states advanced.
    #[inline]
    fn run(&mut self, g: f32, k: f32, x: f32) -> (f32, f32, f32) {
        // The delay-free loop solved for the high-pass, so that each state moves by a small increment: solving it for
        // the band-pass instead multiplies `ic1` by a factor close to 1 at low cutoffs and loses the damping.
        let hp = (x - (g + k) * self.ic1 - self.ic2) / (1.0 + g * (g + k));
        let v1 = g * hp + self.ic1;
        let v2 = g * v1 + self.ic2;
        self.ic1 = v1 + g * hp;
        self.ic2 = v2 + g * v1;
        (hp, v1, v2)
    }
}

/// One channel's split into the three bands.
#[derive(Clone, Copy, Default)]
struct Split {
    /// The low band: the LR4 low-pass at F1, then the all-pass at F2 that lines it up with the other two.
    low_a: Svf,
    low_b: Svf,
    low_ap: Svf,
    /// The high part of F1: the LR4 high-pass.
    high_a: Svf,
    high_b: Svf,
    /// F2 on the high part: the LR4 low-pass (mid) and the LR4 high-pass (high).
    mid_a: Svf,
    mid_b: Svf,
    top_a: Svf,
    top_b: Svf,
}

impl Split {
    /// The three bands of `x`, low first.
    #[inline]
    fn split(&mut self, g1: f32, g2: f32, k: f32, x: f32) -> [f32; 3] {
        let low = self.low_a.lp(g1, k, x);
        let low = self.low_b.lp(g1, k, low);
        let high = self.high_a.hp(g1, k, x);
        let high = self.high_b.hp(g1, k, high);
        let low = self.low_ap.ap(g2, k, low);
        let mid = self.mid_a.lp(g2, k, high);
        let mid = self.mid_b.lp(g2, k, mid);
        let top = self.top_a.hp(g2, k, high);
        let top = self.top_b.hp(g2, k, top);
        [low, mid, top]
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

pub struct OttState {
    sample_rate: f32,
    /// `tan(π·f/SR)` of the two crossovers, and the LR sections' `k` (√2) and the all-pass's.
    g1: f32,
    g2: f32,
    k_lr: f32,
    /// In Gain's amplitude.
    in_gain: f32,
    /// Depth, Time as the release scale, Upward's slope factor, Downward's.
    depth: f32,
    time_scale: f32,
    upward: f32,
    downward: f32,
    /// Per band: the threshold shift, the makeup (dB) and the band gain (amplitude).
    shift: [f32; 3],
    makeup: [f32; 3],
    band_gain: [f32; 3],
    /// Per band: the envelope's attack and release coefficients.
    attack: [f32; 3],
    release: [f32; 3],
    /// Per band: the envelope, on the mean square.
    env: [f32; 3],
    /// The two channels' crossovers.
    split: [Split; 2],
    /// The reference's subnormal guard: a −600 dB signal of DC plus a quarter of the sample rate, added before the
    /// crossovers so that no state lingers in the subnormal range after the input stops.
    guard_phase: u8,
}

/// The guard's four phases: the reference's `[1, 0, 1, 2] × 10⁻³⁰`.
const GUARD: [f32; 4] = [1e-30, 0.0, 1e-30, 2e-30];

impl OttState {
    pub fn new(params: &[f32], sample_rate: f32) -> Self {
        let mut state = Self {
            sample_rate,
            g1: 0.0,
            g2: 0.0,
            k_lr: std::f32::consts::SQRT_2,
            in_gain: 1.0,
            depth: 1.0,
            time_scale: 1.0,
            upward: 1.0,
            downward: 1.0,
            shift: [0.0; 3],
            makeup: [0.0; 3],
            band_gain: [1.0; 3],
            attack: [0.0; 3],
            release: [0.0; 3],
            env: [0.0; 3],
            split: [Split::default(); 2],
            guard_phase: 0,
        };
        state.refresh(params, sample_rate);
        state
    }

    pub fn refresh(&mut self, params: &[f32], sample_rate: f32) {
        if sample_rate != self.sample_rate {
            let params = params.to_vec();
            *self = Self::new(&params, sample_rate);
            return;
        }
        let at = |i: usize| params.get(i).copied().unwrap_or(0.0);
        // The crossovers' coefficients, from the sample rate alone.
        let nyquist = 0.499 * std::f32::consts::PI;
        self.g1 = (F1 * std::f32::consts::PI / sample_rate).clamp(0.0, nyquist).tan();
        self.g2 = (F2 * std::f32::consts::PI / sample_rate).clamp(0.0, nyquist).tan();

        let depth = at(DEPTH).clamp(0.0, 1.0);
        let percent = time_percent(at(TIME));
        self.depth = depth;
        self.time_scale = (percent / 100.0).max(1.0);
        self.in_gain = db_to_lin(in_gain_db(at(IN_GAIN)));
        self.upward = (strength_percent(at(UPWARD)) / 100.0).max(0.0);
        self.downward = (strength_percent(at(DOWNWARD)) / 100.0).max(0.0);
        let gains = [GAIN_L, GAIN_M, GAIN_H];
        let threshes = [THRESH_L, THRESH_M, THRESH_H];
        for k in 0..3 {
            let thresh = strength_percent(at(threshes[k])) / 100.0;
            self.shift[k] = (thresh - 1.0) * TSHIFT[k];
            self.makeup[k] = makeup_shape(k, depth) * MK[k];
            self.band_gain[k] = db_to_lin(band_gain_db(at(gains[k])));
            // The release is in seconds and independent of the sample rate; the reference's rate term is its
            // substitute for the plug-in counting part of its release in samples.
            let release = release(k, percent.min(100.0)) * self.time_scale;
            self.attack[k] = 1.0 - (-1.0 / (TA[k].max(1e-5) * sample_rate)).exp();
            self.release[k] = 1.0 - (-1.0 / (release.max(1e-4) * sample_rate)).exp();
        }
    }

    pub fn reset(&mut self) {
        self.env = [0.0; 3];
        for split in &mut self.split {
            split.reset();
        }
        self.guard_phase = 0;
    }

    pub fn process_frame(&mut self, l: f32, r: f32) -> (f32, f32) {
        let guard = GUARD[usize::from(self.guard_phase)];
        self.guard_phase = (self.guard_phase + 1) & 3;
        let xl = l * self.in_gain + guard;
        let xr = r * self.in_gain + guard;
        let bands_l = self.split[0].split(self.g1, self.g2, self.k_lr, xl);
        let bands_r = self.split[1].split(self.g1, self.g2, self.k_lr, xr);
        let (mut out_l, mut out_r) = (0.0, 0.0);
        for k in 0..3 {
            let (bl, br) = (bands_l[k], bands_r[k]);
            // The channels' mean square, the envelope on it (attack up, release down).
            let x2 = 0.5 * (bl * bl + br * br);
            let env = self.env[k];
            let coefficient = if x2 > env {
                self.attack[k]
            } else {
                self.release[k]
            };
            let next = env + coefficient * (x2 - env);
            // Flushed below the subnormal range, as the reference does.
            self.env[k] = if next > 1e-30 { next } else { 0.0 };
            let e = 10.0 * self.env[k].max(1e-20).log10();
            let up = self.depth * self.upward;
            let down = (down_shape(k, self.depth) * down_strength(self.downward)).min(1.0);
            let gain_db = self.makeup[k]
                + CU[k].min(up * SU[k] * soft(WU[k], TU[k] + self.shift[k] - e))
                - down * soft(WD[k], e - TD[k] - self.shift[k]);
            let gain = self.band_gain[k] * db_to_lin(gain_db.max(GMIN[k]));
            out_l += gain * bl;
            out_r += gain * br;
        }
        (out_l, out_r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A state at `params` on top of [`DEFAULTS`], at 48 kHz.
    fn state() -> OttState {
        OttState::new(&DEFAULTS, 48000.0)
    }

    fn with(params: &[(usize, f32)]) -> OttState {
        let mut values = DEFAULTS;
        for &(i, v) in params {
            values[i] = v;
        }
        OttState::new(&values, 48000.0)
    }

    /// The RMS of `f` fed a sine at `hz` and `db` dBFS on the left channel, measured over the last `frames` of
    /// `frames + 1 s`. A sine of amplitude `A` reads `A/2` here: the mean square is `(l² + r²)/2`.
    fn rms(f: &mut OttState, hz: f32, db: f32, frames: usize) -> f32 {
        let amplitude = 10f32.powf(db / 20.0);
        let step = 2.0 * std::f32::consts::PI * hz / 48000.0;
        let total = frames + 48000;
        let mut sum = 0.0;
        for i in 0..total {
            let (l, r) = f.process_frame(amplitude * (step * i as f32).sin(), 0.0);
            if i >= frames {
                sum += 0.5 * (l * l + r * r);
            }
        }
        assert!(sum.is_finite(), "non-finite output");
        (sum / (total - frames) as f32).max(1e-30).sqrt()
    }

    #[test]
    fn params_table_matches_defaults() {
        assert_eq!(DEFAULTS.len(), PARAMS);
        assert_eq!(DEFAULTS[0], 1.0);
        // The band gains start at 0 dB.
        for i in GAIN_L..=GAIN_H {
            assert_eq!(DEFAULTS[i], 0.0);
        }
    }

    #[test]
    fn the_three_bands_sum_flat() {
        // No band gain, no makeup, no compression: what is left is the crossover, which must sum flat.
        let mut f = with(&[
            (DEPTH, 0.0),
            (UPWARD, 0.0),
            (DOWNWARD, 0.0),
            (IN_GAIN, 0.5),
        ]);
        for hz in [40.0, 88.3, 200.0, 1000.0, 2500.0, 5000.0, 12000.0] {
            let out = rms(&mut f, hz, -20.0, 48000);
            f.reset();
            let expected = 10f32.powf(-20.0 / 20.0) / 2.0;
            let error_db = 20.0 * (out / expected).log10();
            assert!(
                error_db.abs() < 0.6,
                "{hz} Hz: {error_db:.2} dB off ({out} against {expected})"
            );
        }
    }

    #[test]
    fn upward_lifts_a_quiet_signal() {
        let mut f = with(&[(DOWNWARD, 0.0)]);
        let quiet = rms(&mut f, 1000.0, -50.0, 48000);
        let dry = 10f32.powf(-50.0 / 20.0) / 2.0;
        let gain_db = 20.0 * (quiet / dry).log10();
        assert!(gain_db > 6.0, "upward gain {gain_db:.1} dB");
    }

    #[test]
    fn downward_lowers_a_loud_signal() {
        let mut f = with(&[(UPWARD, 0.0), (GAIN_L, 0.0), (GAIN_M, 0.0), (GAIN_H, 0.0)]);
        let loud = rms(&mut f, 1000.0, -3.0, 48000);
        let dry = 10f32.powf(-3.0 / 20.0) / 2.0;
        let gain_db = 20.0 * (loud / dry).log10();
        // The makeup is still in (Depth 100 %), so the ceiling only has to win near the top: the mid band's makeup
        // is about 9 dB at Depth 1, and a -3 dBFS tone sits far above its -34.8 dB threshold.
        assert!(gain_db < 2.0, "downward gain {gain_db:.1} dB");
    }

    #[test]
    fn depth_zero_is_the_plug_in_passing_by() {
        let mut f = with(&[(DEPTH, 0.0)]);
        let out = rms(&mut f, 440.0, -20.0, 24000);
        let dry = 10f32.powf(-20.0 / 20.0) / 2.0;
        assert!((20.0 * (out / dry).log10()).abs() < 0.6);
    }

    #[test]
    fn silence_stays_silent_and_reset_clears_the_envelopes() {
        let mut f = state();
        for _ in 0..48000 {
            f.process_frame(0.0, 0.0);
        }
        // Upward gain would lift any residue: the output must be below the reference's -540 dBFS guard level.
        let (l, r) = f.process_frame(0.0, 0.0);
        assert!(l.abs() < 1e-25 && r.abs() < 1e-25, "{l} {r}");
        f.reset();
        assert_eq!(f.env, [0.0; 3]);
    }

    /// The engine builds module type 1009 with the whole param table, and a quiet tone comes out louder: the wiring
    /// from `effect_info` through `Processor::Ott` to the bands.
    #[test]
    fn the_engine_runs_it() {
        let info = crate::effect_info(OTT).expect("OTT is registered");
        assert_eq!(info.parameter_count, PARAMS);
        let mut fx = crate::AudioEffect::new(OTT, 48000.0).expect("OTT builds");
        assert_eq!(fx.params.len(), PARAMS);
        assert_eq!(fx.params[DEPTH], DEFAULTS[DEPTH]);
        // Depth 50 %: the reference's law from the normalised param.
        fx.set_parameter(DEPTH, 0.5).unwrap();
        let step = 2.0 * std::f32::consts::PI * 1000.0 / 48000.0;
        let amplitude = 10f32.powf(-50.0 / 20.0);
        let context = crate::ProcessContext {
            sample_rate: 48000.0,
            tempo_bpm: 120.0,
            start_beat: 0.0,
            playing: true,
        };
        let frames = 48000;
        let mut left = vec![0.0; frames];
        let mut right = vec![0.0; frames];
        for (i, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            *l = amplitude * (step * i as f32).sin();
            *r = *l;
        }
        fx.process(&mut left, &mut right, context).expect("OTT runs");
        let rms = (left.iter().map(|x| x * x).sum::<f32>() / frames as f32).sqrt();
        assert!(rms.is_finite());
        // -50 dBFS in, upward compression on: well above the dry level both channels would read.
        let dry = amplitude / 2f32.sqrt();
        assert!(rms > 1.5 * dry, "rms {rms} against dry {dry}");
    }
}
