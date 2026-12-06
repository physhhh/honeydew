// SPDX-License-Identifier: GPL-3.0-or-later
// This file is new (not from Lemon Studio): Honeydew's built-in OTT, a three-band upward/downward compressor after
// Xfer Records' OTT. It uses Lemon Studio's small-effect plugin skeleton (`lemon_small_fx`): the settings and the
// editor's description are `Spec`, the sound is a `Sound` of our own, and the plugin type is `SmallFx<OttKind>`.

//! OTT: a three-band up/down compressor, after Xfer Records' OTT.
//!
//! The split is fixed, as OTT's: 88.3 Hz and 2.5 kHz (Linkwitz-Riley, two Butterworth biquads each). Each band is
//! compressed downward above its threshold and upward below it, at once, with the two amounts scaled by Depth; Time
//! scales the attack and release (the low band slower than the high one, as OTT's).

#![allow(semicolon_in_expressions_from_non_local_macros)]

use std::f32::consts::{FRAC_1_SQRT_2, PI};

use lemon_small_fx::params::{leading_number, nearest};
use lemon_small_fx::{Card, Control, Kind, Mark, Setting, SmallFx, Sound, Spec};
use nih_plug::prelude::*;
use os_ui::Rect;

/// The settings' places, in the saved state's order.
pub const DEPTH: usize = 0;
pub const UP: usize = 1;
pub const DOWN: usize = 2;
pub const TIME: usize = 3;
pub const MIX: usize = 4;
pub const OUT: usize = 5;
pub const PARAMS: usize = 6;

/// The settings' ranges: percentages of Depth, Up, Down and Time; Mix a percentage; Out in 0.25 dB steps around unity.
const RANGES: [(i32, i32); PARAMS] = [(0, 200), (0, 200), (0, 200), (0, 200), (0, 100), (0, 200)];
const DEFAULTS: [i32; PARAMS] = [100, 100, 100, 100, 100, 100];

/// The split's fixed crossovers, as OTT's.
const LOW_HZ: f32 = 88.3;
const HIGH_HZ: f32 = 2500.0;

/// Downward compression: the level above which sound is turned down, and the ratio.
const DOWN_THRESHOLD: f32 = -18.0;
const DOWN_RATIO: f32 = 4.0;
/// Upward compression: the level under which quiet sound is lifted, and its ratio.
const UP_THRESHOLD: f32 = -30.0;
const UP_RATIO: f32 = 2.0;

/// The band gain's limits, so that a silent input cannot lift a band by hundreds of dB.
const GAIN_MIN: f32 = -36.0;
const GAIN_MAX: f32 = 24.0;

/// Out's step: 0.25 dB, unity at 100.
const OUT_STEP: f32 = 0.25;

/// The settings in the saved state's order, as the small effects' description wants them.
pub const SETTINGS: [Setting; PARAMS] = [
    Setting { id: "depth", name: "Depth", range: RANGES[DEPTH], start: DEFAULTS[DEPTH], magnet: Some(100) },
    Setting { id: "up", name: "Up", range: RANGES[UP], start: DEFAULTS[UP], magnet: Some(100) },
    Setting { id: "down", name: "Down", range: RANGES[DOWN], start: DEFAULTS[DOWN], magnet: Some(100) },
    Setting { id: "time", name: "Time", range: RANGES[TIME], start: DEFAULTS[TIME], magnet: Some(100) },
    Setting { id: "mix", name: "Mix", range: RANGES[MIX], start: DEFAULTS[MIX], magnet: Some(100) },
    Setting { id: "out", name: "Out", range: RANGES[OUT], start: DEFAULTS[OUT], magnet: Some(100) },
];

/// Editor layout: one card, two rows of three dials, the hint well under it.
const CARDS: [Card; 1] = [Card { x0: 8.0, x1: 312.0, y0: 28.0, y1: 148.0, heading: "OTT" }];

const CONTROLS: [Control; PARAMS] = [
    Control::Knob { id: "depth", cx: 54.0, cy: 66.0, r: 18.0, caption: "DEPTH", bipolar: false },
    Control::Knob { id: "up", cx: 160.0, cy: 66.0, r: 18.0, caption: "UP", bipolar: false },
    Control::Knob { id: "down", cx: 266.0, cy: 66.0, r: 18.0, caption: "DOWN", bipolar: false },
    Control::Knob { id: "time", cx: 54.0, cy: 116.0, r: 18.0, caption: "TIME", bipolar: false },
    Control::Knob { id: "mix", cx: 160.0, cy: 116.0, r: 18.0, caption: "MIX", bipolar: false },
    Control::Knob { id: "out", cx: 266.0, cy: 116.0, r: 18.0, caption: "OUT", bipolar: false },
];

pub const SPEC: &Spec = &Spec {
    name: "Lemon OTT",
    word: "OTT",
    about: "OTT, a three-band up/down compressor after Xfer Records' OTT",
    settings: &SETTINGS,
    version: None,
    any_version: false,
    fields: &[],
    tail: &[],
    blank: None,
    locate: None,
    size: (320, 186),
    cards: &CARDS,
    controls: &CONTROLS,
    display: None,
    mark: Mark { x: 312.0, y: 174.0, anchor: 1.0, stacked: false },
    hint: Some(Rect::new(8.0, 156.0, 304.0, 22.0)),
    labels: &[],
    text,
    parse,
    sound,
    rings: false,
};

/// Out's gain for a value.
pub fn out_gain(v: i32) -> f32 {
    10f32.powf((v as f32 - 100.0) * OUT_STEP / 20.0)
}

/// Value texts: percentages, Out as dB.
fn text(k: usize, v: i32) -> String {
    match k {
        OUT => {
            let db = (v as f32 - 100.0) * OUT_STEP;
            if db == 0.0 { "0.0dB".into() } else { format!("{db:+.1}dB") }
        }
        _ => format!("{v}%"),
    }
}

/// A typed value: a number, of percent or of dB (Out).
fn parse(k: usize, s: &str) -> Option<i32> {
    let range = SETTINGS[k].range;
    match k {
        OUT => {
            let x = leading_number(s)?;
            nearest(range, x, |v| Some(f64::from((v as f32 - 100.0) * OUT_STEP)))
        }
        _ => {
            let x = leading_number(s)?;
            nearest(range, x, |v| Some(f64::from(v)))
        }
    }
}

/// A second-order section, transposed direct form II; its coefficients are already divided by `a0`.
#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    /// A Butterworth section (Q = 1/√2): two of them in a row make the Linkwitz-Riley fourth order the split uses.
    fn new(rate: f32, hz: f32, high: bool) -> Biquad {
        let w0 = 2.0 * PI * (hz / rate).clamp(1e-6, 0.49);
        let (sin, cos) = (w0.sin(), w0.cos());
        let alpha = sin / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let (b0, b1, b2) = if high {
            ((1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0)
        } else {
            ((1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0)
        };
        Biquad {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: (-2.0 * cos) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// One channel's split into three bands: low (LP4 at 88.3 Hz), mid (HP4 at 88.3 Hz then LP4 at 2.5 kHz) and high
/// (HP4 at 2.5 kHz).
#[derive(Clone, Copy, Default)]
struct Split {
    low: [Biquad; 2],
    high_of_low: [Biquad; 2],
    low_of_high: [Biquad; 2],
    high: [Biquad; 2],
}

impl Split {
    fn set_rate(&mut self, rate: f32) {
        self.low = [Biquad::new(rate, LOW_HZ, false); 2];
        self.high_of_low = [Biquad::new(rate, LOW_HZ, true); 2];
        self.low_of_high = [Biquad::new(rate, HIGH_HZ, false); 2];
        self.high = [Biquad::new(rate, HIGH_HZ, true); 2];
    }

    #[inline]
    fn bands(&mut self, x: f32) -> [f32; 3] {
        let low = self.low[0].run(x);
        let low = self.low[1].run(low);
        let above_low = self.high_of_low[0].run(x);
        let above_low = self.high_of_low[1].run(above_low);
        let mid = self.low_of_high[0].run(above_low);
        let mid = self.low_of_high[1].run(mid);
        let high = self.high[0].run(x);
        let high = self.high[1].run(high);
        [low, mid, high]
    }

    fn reset(&mut self) {
        for b in self.low.iter_mut().chain(&mut self.high_of_low).chain(&mut self.low_of_high).chain(&mut self.high) {
            b.reset();
        }
    }
}

/// OTT's sound: the three bands' up/down compression, mixed with the dry signal, then Out's gain.
pub struct Ott {
    rate: f32,
    split: [Split; 2],
    /// Each band's level, as a peak follower (the louder channel's).
    env: [f32; 3],
    /// Each band's gain in dB, smoothed.
    gain: [f32; 3],
    attack: [f32; 3],
    release: [f32; 3],
    up: f32,
    down: f32,
    out: f32,
    mix: f32,
    time: f32,
}

impl Ott {
    pub fn new(rate: u32, v: &[i32]) -> Ott {
        let mut ott = Ott {
            rate: rate.max(1) as f32,
            split: [Split::default(); 2],
            env: [0.0; 3],
            gain: [0.0; 3],
            attack: [0.0; 3],
            release: [0.0; 3],
            up: 0.0,
            down: 0.0,
            out: 1.0,
            mix: 1.0,
            time: 1.0,
        };
        ott.set_rate(ott.rate);
        ott.set(v);
        ott
    }

    fn set_rate(&mut self, rate: f32) {
        self.rate = rate.max(1.0);
        for s in &mut self.split {
            s.set_rate(self.rate);
        }
        self.set_times();
    }

    /// The band attack and release one-pole coefficients: Time scales both, the low band slower.
    fn set_times(&mut self) {
        let t = (self.time / 2.0).clamp(0.0, 1.0);
        let attack_ms = 0.5 + 9.5 * t;
        let release_ms = 20.0 + 160.0 * t;
        for (b, factor) in [2.0f32, 1.2, 0.8].into_iter().enumerate() {
            let a = (attack_ms * factor * 0.001 * self.rate).max(1.0);
            let r = (release_ms * factor * 0.001 * self.rate).max(1.0);
            self.attack[b] = 1.0 - (-1.0 / a).exp();
            self.release[b] = 1.0 - (-1.0 / r).exp();
        }
    }

    /// The band gain for a band's level in dB, before smoothing.
    fn target(&self, db: f32, band: usize) -> f32 {
        // The bands sit slightly apart, as OTT's do: the low one lower, the high one higher.
        let offset = match band {
            0 => -1.5,
            2 => 1.5,
            _ => 0.0,
        };
        let db = db + offset;
        let mut g = 0.0;
        let over = db - DOWN_THRESHOLD;
        if over > 0.0 {
            g -= over * (1.0 - 1.0 / DOWN_RATIO) * self.down;
        }
        let under = UP_THRESHOLD - db;
        if under > 0.0 {
            g += under * (1.0 - 1.0 / UP_RATIO) * self.up;
        }
        g.clamp(GAIN_MIN, GAIN_MAX)
    }
}

impl Sound for Ott {
    fn set(&mut self, v: &[i32]) {
        let depth = v[DEPTH].clamp(0, 200) as f32 / 100.0;
        self.up = v[UP].clamp(0, 200) as f32 / 100.0 * depth;
        self.down = v[DOWN].clamp(0, 200) as f32 / 100.0 * depth;
        self.mix = v[MIX].clamp(0, 100) as f32 / 100.0;
        self.out = out_gain(v[OUT].clamp(0, 200));
        self.time = v[TIME].clamp(0, 200) as f32 / 100.0;
        self.set_times();
    }

    fn set_sample_rate(&mut self, rate: u32) {
        self.set_rate(rate as f32);
    }

    fn reset(&mut self) {
        for s in &mut self.split {
            s.reset();
        }
        self.env = [0.0; 3];
        self.gain = [0.0; 3];
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        for i in 0..left.len().min(right.len()) {
            let (l, r) = (left[i], right[i]);
            let bl = self.split[0].bands(l);
            let br = self.split[1].bands(r);
            let (mut wet_l, mut wet_r) = (0.0f32, 0.0f32);
            for b in 0..3 {
                let peak = bl[b].abs().max(br[b].abs());
                let (attack, release) = (self.attack[b], self.release[b]);
                let env = &mut self.env[b];
                let coef = if peak > *env { attack } else { release };
                *env += (peak - *env) * coef;
                let db = 20.0 * env.max(1e-6).log10();
                let target = self.target(db, b);
                let gain = &mut self.gain[b];
                let coef = if target < *gain { attack } else { release };
                *gain += (target - *gain) * coef;
                let amp = 10f32.powf(*gain / 20.0);
                wet_l += bl[b] * amp;
                wet_r += br[b] * amp;
            }
            let (wet_l, wet_r) = (wet_l * self.out, wet_r * self.out);
            left[i] = l + (wet_l - l) * self.mix;
            right[i] = r + (wet_r - r) * self.mix;
        }
    }
}

fn sound(rate: u32, v: &[i32]) -> Box<dyn Sound> {
    Box::new(Ott::new(rate, v))
}

pub struct OttKind;

impl Kind for OttKind {
    const SPEC: &'static Spec = SPEC;
    const CLAP_ID: &'static str = "org.openstudio.ott";
    const CLAP_DESCRIPTION: &'static str = "OTT, a three-band up/down compressor after Xfer Records' OTT";
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::AudioEffect, ClapFeature::Compressor, ClapFeature::Stereo];
    const VST3_CLASS_ID: [u8; 16] = *b"OpenStudioOTT!!!";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Fx, Vst3SubCategory::Dynamics];
}

pub type LemonOtt = SmallFx<OttKind>;

// Built as a plugin module: the C entry points hosts look for. Linked into Honeydew (`linked` feature): only the
// symbol-free table, so several plugins fit in one program.
#[cfg(not(feature = "linked"))]
nih_export_clap!(LemonOtt);
#[cfg(not(feature = "linked"))]
nih_export_vst3!(LemonOtt);
os_plugkit::linked_clap_entry!(LemonOtt);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_texts_and_typed_values() {
        assert_eq!(text(DEPTH, 100), "100%");
        assert_eq!(text(OUT, 100), "0.0dB");
        assert_eq!(text(OUT, 140), "+10.0dB");
        assert_eq!(text(OUT, 60), "-10.0dB");
        assert_eq!(parse(DEPTH, "150%"), Some(150));
        assert_eq!(parse(OUT, "10dB"), Some(140));
        assert_eq!(parse(OUT, "-10"), Some(60));
        assert_eq!(parse(OUT, "0"), Some(100));
    }

    #[test]
    fn the_split_adds_back_to_the_input() {
        // The three bands of a low sine come back as it (Linkwitz-Riley sums flat in magnitude). Depth 0 leaves both
        // amounts at zero, Mix at 100% and Out at unity, so only the split is heard.
        let v = [0, 0, 0, 0, 100, 100];
        let mut s = Ott::new(48_000, &v);
        let mut l: Vec<f32> = (0..4096).map(|i| (i as f32 * 2.0 * PI * 100.0 / 48_000.0).sin()).collect();
        let mut r = l.clone();
        s.process(&mut l, &mut r);
        let peak = |xs: &[f32]| xs.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        // The first samples settle the filters; look at the second half.
        let (pl, pr) = (peak(&l[2048..]), peak(&r[2048..]));
        assert!((pl - 1.0).abs() < 0.1, "the split sums to the input: {pl}");
        assert!((pr - 1.0).abs() < 0.1, "{pr}");
    }

    #[test]
    fn a_quiet_signal_is_lifted_and_the_blocks_stay_finite() {
        let v = [100, 100, 100, 100, 100, 100];
        let mut s = Ott::new(48_000, &v);
        let mut l: Vec<f32> = (0..24_000).map(|i| 0.01 * (i as f32 * 2.0 * PI * 220.0 / 48_000.0).sin()).collect();
        let mut r = l.clone();
        s.process(&mut l, &mut r);
        let tail = &l[12_000..];
        let peak = tail.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        assert!(peak > 0.011, "upward compression lifts a quiet sine: {peak}");
        assert!(l.iter().chain(&r).all(|v| v.is_finite()));
        // Silence in, silence out (no NaN from the level's log).
        let mut l = vec![0.0f32; 1024];
        let mut r = l.clone();
        s.process(&mut l, &mut r);
        assert!(l.iter().chain(&r).all(|v| *v == 0.0));
    }

    #[test]
    fn every_setting_has_a_text_that_reads_back() {
        for (k, set) in SETTINGS.iter().enumerate() {
            for v in set.range.0..=set.range.1 {
                let t = text(k, v);
                let back = parse(k, &t).unwrap_or_else(|| panic!("{} {v}: {t}", set.id));
                assert_eq!(text(k, back), t, "{} {v}", set.id);
            }
        }
    }
}
