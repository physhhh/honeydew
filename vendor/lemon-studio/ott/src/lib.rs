// SPDX-License-Identifier: GPL-3.0-or-later
// This file is new (not from Lemon Studio): Honeydew's built-in OTT, a three-band upward/downward compressor after
// Xfer Records' OTT. It uses Lemon Studio's small-effect plugin skeleton (`lemon_small_fx`): the settings and the
// editor's description are `Spec`, the sound is a `Sound` of our own, and the plugin type is `SmallFx<OttKind>`.

//! OTT: a three-band up/down compressor, after Xfer Records' OTT.
//!
//! The split is fixed, as OTT's: 88.3 Hz and 2.5 kHz (Linkwitz-Riley, two Butterworth biquads each). Each band is
//! compressed downward above its threshold and upward below it, at once, with the two amounts scaled by Depth; Time
//! scales the attack and release (the low band slower than the high one, as OTT's). Each band's threshold is its own
//! setting (H/M/L), drawn as three bars in the editor's middle.

#![allow(semicolon_in_expressions_from_non_local_macros)]

use std::f32::consts::{FRAC_1_SQRT_2, PI};
use std::sync::atomic::{AtomicI32, Ordering};

use lemon_small_fx::params::{leading_number, nearest};
use lemon_small_fx::{Card, Control, Display, Kind, Mark, Setting, SmallFx, Sound, Spec};
use nih_plug::prelude::*;
use os_ui::{Canvas, Color, Font, Rect};

/// The settings' places, in the saved state's order.
pub const DEPTH: usize = 0;
pub const TIME: usize = 1;
pub const IN: usize = 2;
pub const OUT: usize = 3;
pub const UP: usize = 4;
pub const DOWN: usize = 5;
pub const THR_H: usize = 6;
pub const THR_M: usize = 7;
pub const THR_L: usize = 8;
pub const PARAMS: usize = 9;

/// Percentages for Depth, Time, Up and Down; gains in 0.25 dB steps (Out's unity at 100, In's at 0); thresholds in
/// 0.5 dB steps around the default (-18 dB: 24 is 0 dB of offset).
const RANGES: [(i32, i32); PARAMS] =
    [(0, 100), (0, 100), (-48, 48), (0, 200), (0, 100), (0, 100), (0, 48), (0, 48), (0, 48)];
const DEFAULTS: [i32; PARAMS] = [100, 100, 0, 100, 100, 100, 24, 24, 24];

/// The split's fixed crossovers, as OTT's.
const LOW_HZ: f32 = 88.3;
const HIGH_HZ: f32 = 2500.0;

/// Downward compression: the level above which sound is turned down, and the ratio.
const DOWN_THRESHOLD: f32 = -18.0;
const DOWN_RATIO: f32 = 4.0;
/// Upward compression: the level under which quiet sound is lifted, and its ratio.
const UP_THRESHOLD: f32 = -30.0;
const UP_RATIO: f32 = 2.0;

/// A band threshold moves the two by the same offset: -12..+12 dB around the defaults.
const THR_MIN: f32 = DOWN_THRESHOLD - 12.0;
const THR_MAX: f32 = DOWN_THRESHOLD + 12.0;

/// The band gain's limits, so that a silent input cannot lift a band by hundreds of dB.
const GAIN_MIN: f32 = -36.0;
const GAIN_MAX: f32 = 24.0;

/// Out's step: 0.25 dB, unity at 100. In's the same step around 0.
const OUT_STEP: f32 = 0.25;
const IN_STEP: f32 = 0.25;

/// The settings in the saved state's order.
pub const SETTINGS: [Setting; PARAMS] = [
    Setting { id: "depth", name: "Depth", range: RANGES[DEPTH], start: DEFAULTS[DEPTH], magnet: Some(100) },
    Setting { id: "time", name: "Time", range: RANGES[TIME], start: DEFAULTS[TIME], magnet: Some(100) },
    Setting { id: "in", name: "In gain", range: RANGES[IN], start: DEFAULTS[IN], magnet: Some(0) },
    Setting { id: "out", name: "Out gain", range: RANGES[OUT], start: DEFAULTS[OUT], magnet: Some(100) },
    Setting { id: "up", name: "Upwd", range: RANGES[UP], start: DEFAULTS[UP], magnet: Some(100) },
    Setting { id: "down", name: "Dnwd", range: RANGES[DOWN], start: DEFAULTS[DOWN], magnet: Some(100) },
    Setting { id: "thr_h", name: "High threshold", range: RANGES[THR_H], start: DEFAULTS[THR_H], magnet: Some(24) },
    Setting { id: "thr_m", name: "Mid threshold", range: RANGES[THR_M], start: DEFAULTS[THR_M], magnet: Some(24) },
    Setting { id: "thr_l", name: "Low threshold", range: RANGES[THR_L], start: DEFAULTS[THR_L], magnet: Some(24) },
];

/// Editor layout, as the original's: the four dials of the left (depth, time, in and out gain), the three bands'
/// bars in the middle and their threshold dials at the right, the up/down amounts under the bars.
const CARDS: [Card; 0] = [];

/// The editor's own look: a dark slate panel, coral dials with a dot on the arc, the three bands' bars in the middle.
const ACCENT: Color = Color::rgb(0xff5b62);
const PANEL: Color = Color::rgb(0x2c313a);
const WELL: Color = Color::rgb(0x23282f);
const DISC: Color = Color::rgb(0x353c47);
const INK: Color = Color::rgb(0xd8dde5);

/// The three bands' levels for the editor's labels: dB × 10 (the audio thread writes, the editor reads).
static LEVELS: [AtomicI32; 3] = [AtomicI32::new(-1200), AtomicI32::new(-1200), AtomicI32::new(-1200)];

/// A level as the editor shows it: `-inf` for silence, else the dB with one decimal (signed).
fn level_text(db: f32) -> String {
    if db <= -99.0 { "-inf".into() } else if db >= 0.0 { format!("{db:+.1}") } else { format!("{db:.1}") }
}

/// The panel's accent: the host's channel colour when it gives one (Honeydew passes it, so an OTT looks like its
/// track), the coral red otherwise (a plain host, or the desktop build on its own).
fn accent() -> Color {
    #[cfg(feature = "embed")]
    let tinted = os_plugkit::embed::tint().map(Color::rgb);
    #[cfg(not(feature = "embed"))]
    let tinted = None;
    tinted.unwrap_or(ACCENT)
}

/// Knob centres: the left column, the bands' thresholds on the right, the amounts at the bottom. The editor draws
/// its own look over them (`editor`); the controls are where their dials are, for the drags.
const CONTROLS: [Control; 9] = [
    Control::Knob { id: "depth", cx: 74.0, cy: 86.0, r: 34.0, caption: "", bipolar: false },
    Control::Knob { id: "time", cx: 190.0, cy: 86.0, r: 34.0, caption: "", bipolar: false },
    Control::Knob { id: "in", cx: 74.0, cy: 196.0, r: 34.0, caption: "", bipolar: true },
    Control::Knob { id: "out", cx: 190.0, cy: 196.0, r: 34.0, caption: "", bipolar: true },
    Control::Knob { id: "up", cx: 258.0, cy: 284.0, r: 26.0, caption: "", bipolar: false },
    Control::Knob { id: "down", cx: 346.0, cy: 284.0, r: 26.0, caption: "", bipolar: false },
    Control::Knob { id: "thr_h", cx: 410.0, cy: 64.0, r: 22.0, caption: "", bipolar: true },
    Control::Knob { id: "thr_m", cx: 410.0, cy: 144.0, r: 22.0, caption: "", bipolar: true },
    Control::Knob { id: "thr_l", cx: 410.0, cy: 224.0, r: 22.0, caption: "", bipolar: true },
];

/// Titles are drawn by the editor itself (`editor`), over the dials.
const LABELS: [(f32, f32, &str); 0] = [];

pub const SPEC: &Spec = &Spec {
    name: "OTT",
    word: "OTT",
    about: "OTT, a three-band up/down compressor after Xfer Records' OTT",
    settings: &SETTINGS,
    version: None,
    any_version: false,
    fields: &[],
    tail: &[],
    blank: None,
    locate: None,
    size: (470, 342),
    cards: &CARDS,
    controls: &CONTROLS,
    display: Some(Display { r: Rect::new(0.0, 0.0, 470.0, 342.0), draw: editor }),
    mark: Mark { x: 8.0, y: 420.0, anchor: 0.0, stacked: false },
    hint: None,
    labels: &LABELS,
    text,
    parse,
    sound,
    rings: false,
};

/// Out's gain for a value.
pub fn out_gain(v: i32) -> f32 {
    10f32.powf((v as f32 - 100.0) * OUT_STEP / 20.0)
}

/// In's gain for a value.
pub fn in_gain(v: i32) -> f32 {
    10f32.powf(v as f32 * IN_STEP / 20.0)
}

/// A threshold value's offset from the default in dB.
pub fn thr_offset(v: i32) -> f32 {
    (v.clamp(0, 48) as f32 - 24.0) * 0.5
}

/// A threshold value's downward-compression level in dB.
pub fn threshold_db(v: i32) -> f32 {
    DOWN_THRESHOLD + thr_offset(v)
}

/// Value texts: percentages, gains and thresholds as dB.
fn text(k: usize, v: i32) -> String {
    match k {
        IN => format!("{:+.1}dB", v as f32 * IN_STEP),
        OUT => db_text((v as f32 - 100.0) * OUT_STEP),
        THR_H | THR_M | THR_L => db_text(threshold_db(v)),
        _ => format!("{v}%"),
    }
}

/// A dB text with its sign kept for 0.
fn db_text(db: f32) -> String {
    if db == 0.0 { "0.0dB".into() } else { format!("{db:+.1}dB") }
}

/// A typed value.
fn parse(k: usize, s: &str) -> Option<i32> {
    let range = SETTINGS[k].range;
    let x = leading_number(s)?;
    match k {
        IN => nearest(range, x, |v| Some(f64::from(v as f32 * IN_STEP))),
        OUT => nearest(range, x, |v| Some(f64::from((v as f32 - 100.0) * OUT_STEP))),
        THR_H | THR_M | THR_L => nearest(range, x, |v| Some(f64::from(threshold_db(v)))),
        _ => nearest(range, x, |v| Some(f64::from(v))),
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

/// OTT's sound: the three bands' up/down compression (each with its own threshold), in and out gain.
pub struct Ott {
    rate: f32,
    split: [Split; 2],
    /// Each band's level, as a peak follower (the louder channel's).
    env: [f32; 3],
    /// Each band's gain in dB, smoothed.
    gain: [f32; 3],
    attack: [f32; 3],
    release: [f32; 3],
    /// The bands' downward and upward thresholds in dB.
    thr: [f32; 3],
    up_thr: [f32; 3],
    up: f32,
    down: f32,
    in: f32,
    out: f32,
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
            thr: [DOWN_THRESHOLD; 3],
            up_thr: [UP_THRESHOLD; 3],
            up: 0.0,
            down: 0.0,
            in: 1.0,
            out: 1.0,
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
        let mut g = 0.0;
        let over = db - self.thr[band];
        if over > 0.0 {
            g -= over * (1.0 - 1.0 / DOWN_RATIO) * self.down;
        }
        let under = self.up_thr[band] - db;
        if under > 0.0 {
            g += under * (1.0 - 1.0 / UP_RATIO) * self.up;
        }
        g.clamp(GAIN_MIN, GAIN_MAX)
    }
}

impl Sound for Ott {
    fn set(&mut self, v: &[i32]) {
        let depth = v[DEPTH].clamp(0, 100) as f32 / 100.0;
        self.up = v[UP].clamp(0, 100) as f32 / 100.0 * depth;
        self.down = v[DOWN].clamp(0, 100) as f32 / 100.0 * depth;
        self.in = in_gain(v[IN].clamp(-48, 48));
        self.out = out_gain(v[OUT].clamp(0, 200));
        self.time = v[TIME].clamp(0, 100) as f32 / 100.0;
        for (b, k) in [THR_H, THR_M, THR_L].into_iter().enumerate() {
            let off = thr_offset(v[k]);
            self.thr[b] = DOWN_THRESHOLD + off;
            self.up_thr[b] = UP_THRESHOLD + off;
        }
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
        for level in &LEVELS {
            level.store(-1200, Ordering::Relaxed);
        }
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        for i in 0..left.len().min(right.len()) {
            let (l, r) = (left[i] * self.in, right[i] * self.in);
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
            left[i] = wet_l * self.out;
            right[i] = wet_r * self.out;
        }
        for b in 0..3 {
            let db = 20.0 * self.env[b].max(1e-6).log10();
            LEVELS[b].store((db.clamp(-120.0, 12.0) * 10.0) as i32, Ordering::Relaxed);
        }
    }
}

/// One dial: an arc with a dot on its end, the value inside the disc, the title above.
fn knob(c: &mut Canvas, cx: f32, cy: f32, r: f32, v: f32, bipolar: bool, inside: &str, title: &str) {
    let accent = accent();
    let font = Font::new(11);
    let big = if r >= 30.0 { Font::new(13).bold() } else if r >= 26.0 { Font::new(10).bold() } else { Font::new(12).bold() };
    if !title.is_empty() {
        let w = c.text_width(font, title);
        c.text(font, cx - w / 2.0, cy - r - 20.0, accent, title);
    }
    // The ring: nearly all the way round, as the reference's, with a dot at the value's end.
    let lw = if r < 26.0 { 6.0 } else { 7.0 };
    let ring = r - lw / 2.0;
    let (start, sweep) = (2.0 * PI / 3.0, 5.0 * PI / 3.0);
    c.arc(cx, cy, ring, start, sweep, lw, WELL);
    let a0 = if bipolar { start + sweep / 2.0 } else { start };
    let a = start + sweep * v.clamp(0.0, 1.0);
    if (a - a0).abs() > 0.02 {
        c.arc(cx, cy, ring, a0.min(a), (a - a0).abs(), lw, accent);
    }
    c.fill_circle(cx + ring * a.cos(), cy + ring * a.sin(), 5.0, accent);
    let disc = r - lw - 2.0;
    c.fill_circle(cx, cy, disc, DISC);
    c.stroke_circle(cx, cy, disc - 0.5, 1.0, WELL);
    let lh = c.line_height(big);
    c.text_center(big, Rect::new(cx - r, cy - lh / 2.0, 2.0 * r, lh), accent, inside);
}

/// The middle's three bars: each band's threshold (H, M, L from the top), its level under it.
fn editor(c: &mut Canvas, r: Rect, v: &[i32]) {
    let accent = accent();
    c.fill_rect(r, PANEL);
    let small = Font::new(11);
    let bar_x = r.x + 238.0;
    for (i, name) in ["H", "M", "L"].into_iter().enumerate() {
        let k = [THR_H, THR_M, THR_L][i];
        let db = threshold_db(v[k]);
        let n = ((db - THR_MIN) / (THR_MAX - THR_MIN)).clamp(0.0, 1.0);
        // The bars and their dials share the row's centre line, y = 82 / 162 / 242.
        let cy = r.y + 64.0 + i as f32 * 80.0;
        let level = LEVELS[i].load(Ordering::Relaxed) as f32 / 10.0;
        let cap = format!("{}  {}", name, level_text(level));
        c.text(small, bar_x, cy - 18.0, INK, &cap);
        let bar = Rect::new(bar_x, cy - 8.0, 130.0, 16.0);
        c.fill_rrect(bar, 4.0, WELL);
        c.fill_rrect(Rect::new(bar.x, bar.y, bar.w * n, bar.h), 4.0, accent);
        c.fill_rect(Rect::new((bar.x + bar.w * n).round(), bar.y - 3.0, 2.0, bar.h + 6.0), INK);
    }
    // The left dials: depth, time, in and out gain.
    knob(c, 74.0, 86.0, 34.0, v[DEPTH].clamp(0, 100) as f32 / 100.0, false, &format!("{}%", v[DEPTH].clamp(0, 100)), "Depth");
    knob(c, 190.0, 86.0, 34.0, v[TIME].clamp(0, 100) as f32 / 100.0, false, &format!("{}%", v[TIME].clamp(0, 100)), "Time");
    knob(c, 74.0, 196.0, 34.0, (v[IN].clamp(-48, 48) as f32 + 48.0) / 96.0, true, &text(IN, v[IN].clamp(-48, 48)), "In gain");
    knob(c, 190.0, 196.0, 34.0, v[OUT].clamp(0, 200) as f32 / 200.0, true, &text(OUT, v[OUT].clamp(0, 200)), "Out gain");
    // The bands' thresholds, the letter inside the disc, each on its bar's line.
    for (i, (name, k)) in [("H", THR_H), ("M", THR_M), ("L", THR_L)].into_iter().enumerate() {
        let cy = 64.0 + i as f32 * 80.0;
        knob(c, 410.0, cy, 22.0, v[k].clamp(0, 48) as f32 / 48.0, true, name, "");
    }
    // The amounts under the bars.
    knob(c, 258.0, 284.0, 26.0, v[UP].clamp(0, 100) as f32 / 100.0, false, &format!("{}%", v[UP].clamp(0, 100)), "Upwd");
    knob(c, 346.0, 284.0, 26.0, v[DOWN].clamp(0, 100) as f32 / 100.0, false, &format!("{}%", v[DOWN].clamp(0, 100)), "Dnwd");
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
        assert_eq!(text(IN, 4), "+1.0dB");
        assert_eq!(text(IN, -4), "-1.0dB");
        assert_eq!(text(THR_M, 24), "-18.0dB");
        assert_eq!(text(THR_M, 48), "-6.0dB");
        assert_eq!(parse(IN, "1dB"), Some(4));
        assert_eq!(parse(THR_M, "-18"), Some(24));
        assert_eq!(parse(OUT, "10"), Some(140));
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

    #[test]
    fn the_split_adds_back_to_the_input() {
        // Depth 0 leaves both amounts at zero, so only the split is heard; the gains are at unity.
        let v = [0, 100, 0, 100, 0, 0, 24, 24, 24];
        let mut s = Ott::new(48_000, &v);
        let mut l: Vec<f32> = (0..4096).map(|i| (i as f32 * 2.0 * PI * 100.0 / 48_000.0).sin()).collect();
        let mut r = l.clone();
        s.process(&mut l, &mut r);
        let peak = |xs: &[f32]| xs.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        let (pl, pr) = (peak(&l[2048..]), peak(&r[2048..]));
        assert!((pl - 1.0).abs() < 0.1, "the split sums to the input: {pl}");
        assert!((pr - 1.0).abs() < 0.1, "{pr}");
    }

    #[test]
    fn a_quiet_signal_is_lifted_and_the_blocks_stay_finite() {
        let v = [100, 100, 0, 100, 100, 100, 24, 24, 24];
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
    fn the_band_thresholds_move_the_compression() {
        // The same loud sine: lifting the mid threshold compresses it more.
        let run = |thr: i32| {
            let v = [100, 100, 0, 100, 100, 100, 24, thr, 24];
            let mut s = Ott::new(48_000, &v);
            let mut l: Vec<f32> = (0..24_000).map(|i| 0.5 * (i as f32 * 2.0 * PI * 440.0 / 48_000.0).sin()).collect();
            let mut r = l.clone();
            s.process(&mut l, &mut r);
            l[12_000..].iter().fold(0.0f32, |a, x| a.max(x.abs()))
        };
        let low = run(0);
        let high = run(48);
        assert!(high < low * 0.9, "a higher threshold compresses more: {low} vs {high}");
    }
}
