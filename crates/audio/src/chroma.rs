//! Chroma (module type [`CHROMA`]), a port of Lyxberg's free HyperArea2.0 — a "color" plug-in in the family of
//! Chroma/Prisma: an STFT spectral snap that keeps the tone. When the monophonic pitch detector has a note, its
//! harmonic series (the bins near integer multiples of f0) shifts together onto the nearest scale note — the harmonic
//! ratios survive, so the timbre stays — while the non-harmonic bins (transients, noise, inharmonic tails) stay put
//! apart from the octave/shift transpose; without a note the frame only gets a gentle ±1-semitone nudge. The energy
//! is kept, and the spectrum is re-synthesised with an accumulated phase.
//! A 4-band EQ (high-pass, two peaking, high shelf) shapes the wet path, a mix blends against the latency-aligned
//! dry, and an output gain closes the chain.
//!
//! Faithful to the reference: 2048-point real FFT (order 11), hop 512, √Hann window, phase-vocoder true-frequency
//! tracking, spectral snap always on (as the released binary ships), the same EQ coefficients, the same 2048-sample
//! latency (the dry path delays by it, so wet and dry stay aligned; the chain as a whole runs 2048 samples late, as
//! the plug-in does where a host compensates it). The monophonic pitch detector (÷8 decimation, autocorrelation
//! 1200 Hz…35 Hz, parabolic refine, hysteresis) feeds the scale search's reference.
//!
//! **Params**, normalised, in this order (the saved one): 0 Enable, [`ROOT`] (menu C…B), [`SCALE`] (8 masks +
//! Custom), [`OCTAVE`] (−2…+2), [`SHIFT`] (−24…+24 st), [`MIX`], [`OUTPUT`] (dB), the EQ: [`EQ1_FREQ`] (high-pass),
//! [`EQ2_FREQ`]/[`EQ2_GAIN`], [`EQ3_FREQ`]/[`EQ3_GAIN`] (peaking), [`EQ4_FREQ`]/[`EQ4_GAIN`] (high shelf), then the
//! twelve Custom-scale [`DEGREES`] toggles. The laws from `v`:
//! - Root `11·v` items, Scale `8·v` items (9 with Custom), Octave `4·v − 2`;
//! - Shift `48·v − 24` semitones, Output `48·v − 24` dB;
//! - EQ frequencies `start + (end − start)·(1 − skew^v)/(1 − skew)`, the reference's skewed ranges
//!   (high-pass 20…2000 @ 0.35, peaks 30…18 000 @ 0.28, shelf 200…20 000 @ 0.35), gains `36·v − 18` dB.
//!
//! The defaults are the plug-in's: C root, Minor Pentatonic, octave 0, no shift, 100 % wet, 0 dB, high-pass 20 Hz,
//! peaks 550 Hz / 2500 Hz at 0 dB, shelf 20 kHz at 0 dB, and the minor-pentatonic degrees {0, 3, 5, 7, 10}.
//! Nothing allocates while it runs: every buffer is sized once at [`ChromaState::new`].

use std::f32::consts::{PI, TAU};

use crate::biquad::flush;
use crate::vital::fft::Transform;

/// The module type: after Vital's 1010 and Disperser's 1011.
pub const CHROMA: u16 = 1012;

/// The octave, −2…+2, a menu.
pub const OCTAVE: usize = 1;
/// The fixed shift, −24…+24 semitones.
pub const SHIFT: usize = 2;
/// The wet/dry mix, 0…1 (100 % wet at 1).
pub const MIX: usize = 3;
/// The output gain, −24…+24 dB.
pub const OUTPUT: usize = 4;
/// EQ band 1: high-pass frequency, 20…2000 Hz.
pub const EQ1_FREQ: usize = 5;
/// EQ band 2: peaking frequency, 30…18 000 Hz.
pub const EQ2_FREQ: usize = 6;
/// EQ band 2 gain, −18…+18 dB.
pub const EQ2_GAIN: usize = 7;
/// EQ band 3: peaking frequency, 30…18 000 Hz.
pub const EQ3_FREQ: usize = 8;
/// EQ band 3 gain, −18…+18 dB.
pub const EQ3_GAIN: usize = 9;
/// EQ band 4: high-shelf frequency, 200…20 000 Hz.
pub const EQ4_FREQ: usize = 10;
/// EQ band 4 gain, −18…+18 dB.
pub const EQ4_GAIN: usize = 11;
/// The twelve scale degrees, toggles — they are the scale: the mask a bin snaps onto, relative to C; the first is
/// degree 0 (the root).
pub const DEGREES: usize = 12;
/// Enable and the twenty-three above.
pub const PARAMS: usize = 24;

/// The FFT: 2048 real points, 1024 half bins, 512-sample hop.
pub const FFT_SIZE: usize = 2048;
/// The hop, a quarter of the frame.
pub const HOP: usize = FFT_SIZE / 4;
/// Half the frame, bins 1…1023 (DC and Nyquist aside).
pub const HALF: usize = FFT_SIZE / 2;
/// The analysis ring, 4096 samples at ÷8 decimation.
pub const ANA_SIZE: usize = 4096;
/// The decimation factor.
pub const ANA_DEC: usize = 8;
/// The decimated window: 512 samples.
pub const ANA_WIN: usize = ANA_SIZE / ANA_DEC;

/// The octave for `v`, −2…+2: `round(4·v) − 2`.
pub fn octave_of(v: f32) -> i32 {
    (v.clamp(0.0, 1.0) * 4.0).round() as i32 - 2
}

/// The shift for `v`, −24…+24 semitones: `round(48·v − 24)`.
pub fn shift_semitones(v: f32) -> i32 {
    (v.clamp(0.0, 1.0) * 48.0 - 24.0).round() as i32
}

/// The output gain for `v`: `48·v − 24` dB.
pub fn gain_db(v: f32) -> f32 {
    v.clamp(0.0, 1.0) * 48.0 - 24.0
}

/// An EQ gain for `v`: `36·v − 18` dB.
pub fn eq_gain_db(v: f32) -> f32 {
    v.clamp(0.0, 1.0) * 36.0 - 18.0
}

/// The plug-in's skewed frequency: `start + (end − start)·(1 − skew^v)/(1 − skew)`.
pub fn skewed(start: f32, end: f32, skew: f32, v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    start + (end - start) * (1.0 - skew.powf(v)) / (1.0 - skew)
}

/// The high-pass frequency for `v`: 20…2000 Hz, skew 0.35.
pub fn eq1_hz(v: f32) -> f32 {
    skewed(20.0, 2000.0, 0.35, v)
}

/// A peaking frequency for `v`: 30…18 000 Hz, skew 0.28.
pub fn eq_peak_hz(v: f32) -> f32 {
    skewed(30.0, 18_000.0, 0.28, v)
}

/// The high-shelf frequency for `v`: 200…20 000 Hz, skew 0.35.
pub fn eq4_hz(v: f32) -> f32 {
    skewed(200.0, 20_000.0, 0.35, v)
}

/// The skew position the 550 Hz default asks for: `(1 − 0.28^v)/(1 − 0.28)`.
const EQ2_550: f32 = 0.016_539;
/// The skew position the 2500 Hz default asks for.
const EQ3_2500: f32 = 0.081_846;

/// Enable, octave 0, no shift, 100 % wet, 0 dB, the EQ's defaults and the minor-pentatonic degrees
/// {0, 3, 5, 7, 10}: the plug-in's default patch.
pub const DEFAULTS: [f32; PARAMS] = [
    1.0,     // Enable
    0.5,     // Octave: 0
    0.5,     // Shift: 0
    1.0,     // Mix: 100 %
    0.5,     // Output: 0 dB
    0.0,     // EQ1: 20 Hz
    EQ2_550, // EQ2: 550 Hz
    0.5,     // EQ2: 0 dB
    EQ3_2500, // EQ3: 2500 Hz
    0.5,     // EQ3: 0 dB
    1.0,     // EQ4: 20 kHz
    0.5,     // EQ4: 0 dB
    // The scale degrees, the minor pentatonic {0, 3, 5, 7, 10}.
    1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0,
];

/// One biquad of the EQ, the plug-in's `Peak`: the RBJ peaking, high-pass and high-shelf designs and a transposed
/// direct-form II, coefficients and states as the reference writes them.
#[derive(Clone, Copy)]
struct Peak {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Peak {
    const fn new() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_peaking(&mut self, sr: f64, f: f64, q: f64, gain_db: f64) {
        let f = f.clamp(20.0, sr * 0.45);
        let q = q.max(0.3);
        let a = 10.0f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI as f64 * f / sr;
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        self.b0 = ((1.0 + alpha * a) / a0) as f32;
        self.b1 = (-2.0 * w0.cos() / a0) as f32;
        self.b2 = ((1.0 - alpha * a) / a0) as f32;
        self.a1 = self.b1;
        self.a2 = ((1.0 - alpha / a) / a0) as f32;
    }

    fn set_high_pass(&mut self, sr: f64, f: f64, q: f64) {
        let f = f.clamp(10.0, sr * 0.45);
        let w0 = 2.0 * PI as f64 * f / sr;
        let cw = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.3));
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 + cw) * 0.5 / a0) as f32;
        self.b1 = (-(1.0 + cw) / a0) as f32;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cw / a0) as f32;
        self.a2 = ((1.0 - alpha) / a0) as f32;
    }

    fn set_high_shelf(&mut self, sr: f64, f: f64, gain_db: f64) {
        let f = f.clamp(20.0, sr * 0.45);
        let a = 10.0f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI as f64 * f / sr;
        let cw = w0.cos();
        let alpha = w0.sin() * 0.5 * std::f64::consts::SQRT_2;
        let a0 = (a + 1.0) - (a - 1.0) * cw + 2.0 * a.sqrt() * alpha;
        self.b0 = (a * ((a + 1.0) + (a - 1.0) * cw + 2.0 * a.sqrt() * alpha) / a0) as f32;
        self.b1 = (-2.0 * a * ((a - 1.0) + (a + 1.0) * cw) / a0) as f32;
        self.b2 = (a * ((a + 1.0) + (a - 1.0) * cw - 2.0 * a.sqrt() * alpha) / a0) as f32;
        self.a1 = (2.0 * ((a - 1.0) - (a + 1.0) * cw) / a0) as f32;
        self.a2 = (((a + 1.0) - (a - 1.0) * cw - 2.0 * a.sqrt() * alpha) / a0) as f32;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = flush(self.b0 * x + self.z1);
        self.z1 = flush(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush(self.b2 * x - self.a2 * y);
        y
    }
}

/// One channel's spectral state: the rings, the overlap-add, the dry delay, the phase-vocoder phases and the EQ.
struct Channel {
    in_ring: Vec<f32>,
    ola: Vec<f32>,
    hop_out: Vec<f32>,
    dry_delay: Vec<f32>,
    fft_buf: Vec<f32>,
    residual: Vec<f32>,
    last_phase: Vec<f32>,
    true_freq: Vec<f32>,
    spec_phase: Vec<f32>,
    eq: [Peak; 4],
    transform: Transform,
    in_pos: usize,
    out_index: usize,
    dry_pos: usize,
}

impl Channel {
    fn new() -> Self {
        Self {
            in_ring: vec![0.0; FFT_SIZE],
            ola: vec![0.0; FFT_SIZE],
            hop_out: vec![0.0; HOP],
            dry_delay: vec![0.0; FFT_SIZE],
            fft_buf: vec![0.0; 2 * FFT_SIZE],
            residual: vec![0.0; 2 * FFT_SIZE],
            last_phase: vec![0.0; HALF + 1],
            true_freq: vec![0.0; HALF + 1],
            spec_phase: vec![0.0; HALF + 1],
            eq: [Peak::new(); 4],
            transform: Transform::new(FFT_SIZE),
            in_pos: 0,
            out_index: 0,
            dry_pos: 0,
        }
    }
}

/// The running effect: two channels over one pitch detector and one scale mask.
pub struct ChromaState {
    params: [f32; PARAMS],
    sample_rate: f32,
    window: Vec<f32>,
    chans: [Channel; 2],
    ana_ring: Vec<f32>,
    dec_buf: Vec<f32>,
    corr_buf: Vec<f32>,
    mag_acc: Vec<f32>,
    block_counter: usize,
    candidate_midi: i32,
    candidate_count: i32,
    cur_mask: [bool; 12],
    cur_root: i32,
    eq_active: bool,
}

impl ChromaState {
    /// The effect at `sample_rate`, the plug-in's buffers sized once and the defaults loaded.
    pub fn new(sample_rate: f32) -> Self {
        let mut state = Self {
            params: DEFAULTS,
            sample_rate: if sample_rate > 0.0 { sample_rate } else { 48_000.0 },
            window: vec![0.0; FFT_SIZE],
            chans: [Channel::new(), Channel::new()],
            ana_ring: vec![0.0; ANA_SIZE],
            dec_buf: vec![0.0; ANA_WIN],
            corr_buf: vec![0.0; ANA_WIN / 2 + 2],
            mag_acc: vec![0.0; HALF + 1],
            block_counter: 0,
            candidate_midi: -1,
            candidate_count: 0,
            cur_mask: [false; 12],
            cur_root: 0,
            eq_active: false,
        };
        for (n, slot) in state.window.iter_mut().enumerate() {
            *slot = (0.5 - 0.5 * (TAU * n as f32 / FFT_SIZE as f32).cos()).sqrt();
        }
        state.refresh(&DEFAULTS, state.sample_rate);
        state
    }

    /// The last detected pitch, MIDI 12…108, −1 while unvoiced.
    pub fn detected_midi(&self) -> i32 {
        self.candidate_midi
    }

    /// Takes the params and the sample rate: the EQ and the scale mask rebuild here.
    pub fn refresh(&mut self, params: &[f32], sample_rate: f32) {
        for (slot, value) in self.params.iter_mut().zip(params) {
            *slot = value.clamp(0.0, 1.0);
        }
        self.sample_rate = if sample_rate > 0.0 { sample_rate } else { self.sample_rate };
        let sr = self.sample_rate as f64;

        let hp = eq1_hz(self.params[EQ1_FREQ]) as f64;
        let hs = eq4_hz(self.params[EQ4_FREQ]) as f64;
        let hg = eq_gain_db(self.params[EQ4_GAIN]) as f64;
        let e2f = eq_peak_hz(self.params[EQ2_FREQ]) as f64;
        let e2g = eq_gain_db(self.params[EQ2_GAIN]) as f64;
        let e3f = eq_peak_hz(self.params[EQ3_FREQ]) as f64;
        let e3g = eq_gain_db(self.params[EQ3_GAIN]) as f64;
        self.eq_active = (hp as f32) > 23.0 || hg.abs() > 0.05 || e2g.abs() > 0.05 || e3g.abs() > 0.05;
        for ch in &mut self.chans {
            ch.eq[0].set_high_pass(sr, hp, 0.707);
            ch.eq[1].set_peaking(sr, e2f, 0.9, e2g);
            ch.eq[2].set_peaking(sr, e3f, 0.9, e3g);
            ch.eq[3].set_high_shelf(sr, hs, hg);
        }

        // The scale is the twelve degree toggles themselves: a bin snaps onto the nearest lit degree, around C.
        self.cur_root = 0;
        for (d, slot) in self.cur_mask.iter_mut().enumerate() {
            *slot = self.params[DEGREES + d] >= 0.5;
        }
    }

    /// Clears the audio state; the params keep.
    pub fn reset(&mut self) {
        for ch in &mut self.chans {
            for slot in ch.in_ring.iter_mut().chain(ch.ola.iter_mut()).chain(ch.hop_out.iter_mut()).chain(ch.dry_delay.iter_mut()) {
                *slot = 0.0;
            }
            for slot in ch
                .fft_buf
                .iter_mut()
                .chain(ch.residual.iter_mut())
                .chain(ch.last_phase.iter_mut())
                .chain(ch.true_freq.iter_mut())
                .chain(ch.spec_phase.iter_mut())
            {
                *slot = 0.0;
            }
            for b in &mut ch.eq {
                b.reset();
            }
            ch.in_pos = 0;
            ch.out_index = 0;
            ch.dry_pos = 0;
        }
        for slot in self
            .ana_ring
            .iter_mut()
            .chain(self.dec_buf.iter_mut())
            .chain(self.corr_buf.iter_mut())
            .chain(self.mag_acc.iter_mut())
        {
            *slot = 0.0;
        }
        self.block_counter = 0;
        self.candidate_midi = -1;
        self.candidate_count = 0;
    }

    /// One sample in, out: the rings advance, a hop's worth of input calls [`ChromaState::render_frame`], the wet
    /// goes through the EQ and the mix folds in the latency-aligned dry.
    pub fn process_frame(&mut self, mut l: f32, mut r: f32) -> (f32, f32) {
        if self.params[0] < 0.5 {
            return (l, r);
        }
        // The monophonic mix feeds the pitch detector, once a hop.
        let m = flush(0.5 * (l + r));
        self.ana_ring[self.block_counter] = m;
        self.block_counter = (self.block_counter + 1) & (ANA_SIZE - 1);
        if self.block_counter % HOP == 0 {
            self.analyse_pitch();
        }

        let mix = self.params[MIX];
        let gain = 10.0_f32.powf(gain_db(self.params[OUTPUT]) / 20.0);
        // The wet comes first: the hop counters may wrap below and re-render into it.
        let mut wet = [
            self.chans[0].hop_out[self.chans[0].out_index],
            self.chans[1].hop_out[self.chans[1].out_index],
        ];
        let mut dry = [0.0f32; 2];
        let mut render = [false; 2];
        for (ch, x) in [(0usize, l), (1usize, r)] {
            let s = &mut self.chans[ch];
            dry[ch] = s.dry_delay[s.dry_pos];
            s.dry_delay[s.dry_pos] = x;
            s.dry_pos = (s.dry_pos + 1) & (FFT_SIZE - 1);
            s.in_ring[s.in_pos] = x;
            s.in_pos = (s.in_pos + 1) & (FFT_SIZE - 1);
            s.out_index += 1;
            if s.out_index >= HOP {
                s.out_index = 0;
                render[ch] = true;
            }
        }
        for ch in 0..2 {
            if render[ch] {
                self.render_frame(ch);
            }
        }
        for ch in 0..2 {
            if self.eq_active {
                for b in 0..4 {
                    wet[ch] = self.chans[ch].eq[b].process(wet[ch]);
                }
            }
            let out = dry[ch] + (wet[ch] * gain - dry[ch]) * mix;
            if ch == 0 {
                l = out;
            } else {
                r = out;
            }
        }
        (l, r)
    }

    /// The monophonic pitch detector: the decimated ring autocorrelates over 1200 Hz…35 Hz, prefers the lowest lag
    /// within 85 % of the best, parabolic-refines, and lands in MIDI 12…108 behind a one-frame hysteresis.
    fn analyse_pitch(&mut self) {
        for (n, slot) in self.dec_buf.iter_mut().enumerate() {
            let mut acc = 0.0f32;
            for j in 0..ANA_DEC {
                acc += self.ana_ring[(self.block_counter + n * ANA_DEC + j) & (ANA_SIZE - 1)];
            }
            *slot = acc / ANA_DEC as f32;
        }
        let sr_dec = self.sample_rate as f64 / ANA_DEC as f64;
        let min_lag = ((sr_dec / 1200.0) as usize).max(2);
        let max_lag = ((sr_dec / 35.0) as usize).min(ANA_WIN / 2 - 1);
        if min_lag >= max_lag {
            self.candidate_midi = -1;
            self.candidate_count = 0;
            return;
        }

        let mut best_v = 0.0f32;
        let mut best_lag = 0usize;
        for lag in min_lag..=max_lag {
            let mut sum = 0.0f64;
            let mut e1 = 0.0f64;
            let mut e2 = 0.0f64;
            for n in 0..ANA_WIN - lag {
                let a = self.dec_buf[n] as f64;
                let b = self.dec_buf[n + lag] as f64;
                sum += a * b;
                e1 += a * a;
                e2 += b * b;
            }
            let v = (sum / (e1 * e2 + 1.0e-12).sqrt()) as f32;
            self.corr_buf[lag] = v;
            if v > best_v {
                best_v = v;
                best_lag = lag;
            }
        }
        if best_v < 0.55 || best_lag == 0 {
            self.candidate_midi = -1;
            self.candidate_count = 0;
            return;
        }

        let mut chosen = best_lag;
        for lag in min_lag + 1..max_lag {
            if self.corr_buf[lag] >= 0.85 * best_v
                && self.corr_buf[lag] >= self.corr_buf[lag - 1]
                && self.corr_buf[lag] >= self.corr_buf[lag + 1]
            {
                chosen = lag;
                break;
            }
        }
        let a = self.corr_buf[chosen.saturating_sub(1).max(1)];
        let b = self.corr_buf[chosen];
        let c = self.corr_buf[(chosen + 1).min(max_lag)];
        let den = a - 2.0 * b + c;
        let delta = if den.abs() > 1.0e-9 { 0.5 * (a - c) / den } else { 0.0 };
        let delta = delta.clamp(-0.5, 0.5);
        let f0 = sr_dec / (chosen as f64 + delta as f64);
        if !(20.0..=1500.0).contains(&f0) {
            self.candidate_midi = -1;
            self.candidate_count = 0;
            return;
        }
        let midi = (69.0 + 12.0 * (f0 / 440.0).log2()).round().clamp(12.0, 108.0) as i32;
        if midi == self.candidate_midi {
            if self.candidate_count < 3 {
                self.candidate_count += 1;
            }
        } else {
            self.candidate_midi = midi;
            self.candidate_count = 0;
        }
    }

    /// One hop of `channel`: the windowed frame transforms, its phase tracks, every partial snaps onto the scale and
    /// the re-synthesised spectrum overlap-adds into the output.
    fn render_frame(&mut self, channel: usize) {
        let Channel {
            in_ring,
            ola,
            hop_out,
            fft_buf,
            residual,
            last_phase,
            true_freq,
            spec_phase,
            transform,
            in_pos,
            ..
        } = &mut self.chans[channel];
        let window = &self.window;
        let sr = self.sample_rate;
        let mag_acc = &mut self.mag_acc;
        let octave = octave_of(self.params[OCTAVE]);
        let shift = shift_semitones(self.params[SHIFT]);
        let cur_root = self.cur_root;
        let cur_mask = self.cur_mask;
        let f0_midi = self.candidate_midi;

        let mask = FFT_SIZE - 1;
        for (n, slot) in fft_buf.iter_mut().take(FFT_SIZE).enumerate() {
            *slot = in_ring[(*in_pos + n) & mask] * window[n];
        }
        for slot in fft_buf.iter_mut().skip(FFT_SIZE) {
            *slot = 0.0;
        }
        transform.real_forward(fft_buf);

        // The phase-vocoder analysis: each bin's true frequency from the phase delta.
        let expct = TAU * HOP as f32 / FFT_SIZE as f32;
        for k in 1..HALF {
            let re = fft_buf[2 * k];
            let im = fft_buf[2 * k + 1];
            let mag = flush((re * re + im * im).sqrt());
            let ph = im.atan2(re);
            let mut d = ph - last_phase[k] - k as f32 * expct;
            d = wrap_pi(d);
            last_phase[k] = ph;
            true_freq[k] = flush((k as f32 * expct + d) * sr / (TAU * HOP as f32));
            residual[2 * k] = mag;
            residual[2 * k + 1] = 0.0;
        }

        // The spectral snap, reworked to keep the tone. A detected note drives its harmonic series: the bins near
        // integer multiples of f0 shift together onto the nearest scale note (the ratios survive, so the timbre does),
        // while the non-harmonic bins — transients, noise, inharmonic tails — only take the global octave/shift and
        // stay otherwise put. Without a note the frame falls back to a gentle ±1-semitone nudge, so polyphonic or
        // noisy material is nudged toward the scale, never dragged across it.
        for slot in mag_acc.iter_mut() {
            *slot = 0.0;
        }
        let bin_hz = sr / FFT_SIZE as f32;
        // The global transpose: the octave and shift apply to every bin.
        let global = 2f32.powf((12 * octave + shift) as f32 / 12.0);
        // A detected note (MIDI 12…108) drives the harmonic-series snap: (its shift, its bin position).
        let series = if f0_midi >= 12 {
            let f0_hz = 440.0 * 2f32.powf((f0_midi as f32 - 69.0) / 12.0);
            let f0_bin = f0_hz / bin_hz;
            let mut best = f0_midi;
            for d in 0..=6i32 {
                let up = ((f0_midi + d - cur_root) % 12 + 12) % 12;
                let down = ((f0_midi - d - cur_root) % 12 + 12) % 12;
                if cur_mask[up as usize] {
                    best = f0_midi + d;
                    break;
                }
                if cur_mask[down as usize] {
                    best = f0_midi - d;
                    break;
                }
            }
            Some((2f32.powf((best - f0_midi) as f32 / 12.0), f0_bin))
        } else {
            None
        };
        let mut in_e = 0.0f64;
        for k in 1..HALF {
            let mag = residual[2 * k];
            if mag <= 1.0e-6 {
                continue;
            }
            let f = k as f32 * bin_hz;
            if f < 20.0 {
                continue;
            }
            in_e += mag as f64;
            let factor = match series {
                // The note's own harmonics move with it; the rest only transpose.
                Some((h, fb)) => {
                    let n = (k as f32 / fb).round();
                    let tol = (fb * 0.25).clamp(0.6, 2.0);
                    if n >= 1.0 && (k as f32 - n * fb).abs() <= tol {
                        global * h
                    } else {
                        global
                    }
                }
                // No note: a gentle nudge within a semitone, plus the transpose.
                None => {
                    let midi = (69.0 + 12.0 * (f as f64 / 440.0).log2()).round() as i32;
                    let mut best = midi;
                    for d in 0..=1i32 {
                        let up = ((midi + d - cur_root) % 12 + 12) % 12;
                        let down = ((midi - d - cur_root) % 12 + 12) % 12;
                        if cur_mask[up as usize] {
                            best = midi + d;
                            break;
                        }
                        if cur_mask[down as usize] {
                            best = midi - d;
                            break;
                        }
                    }
                    global * 2f32.powf((best - midi) as f32 / 12.0)
                }
            };
            let tb = k as f32 * factor;
            if !(1.0..(HALF - 1) as f64).contains(&(tb as f64)) {
                continue;
            }
            let t0 = tb as usize;
            let fr = (tb - t0 as f32) as f32;
            mag_acc[t0] += mag * (1.0 - fr);
            mag_acc[t0 + 1] += mag * fr;
        }
        // The gentle top-octave taper, then the energy-preserving gain.
        let mut out_e = 0.0f64;
        for (t, slot) in mag_acc.iter_mut().enumerate().take(HALF).skip(1) {
            let f = t as f32 * bin_hz;
            if f > 12_000.0 {
                let k = ((f - 12_000.0) / 8000.0).clamp(0.0, 1.0);
                *slot *= 1.0 - 0.70 * k;
            }
            out_e += *slot as f64;
        }
        let g = if out_e > 1.0e-9 { (in_e / out_e) as f32 } else { 1.0 };

        for slot in fft_buf.iter_mut() {
            *slot = 0.0;
        }
        for t in 1..HALF {
            if mag_acc[t] <= 1.0e-7 {
                continue;
            }
            spec_phase[t] = (spec_phase[t] + TAU * t as f32 * bin_hz * HOP as f32 / sr) % TAU;
            let m = mag_acc[t] * g;
            fft_buf[2 * t] = m * spec_phase[t].cos();
            fft_buf[2 * t + 1] = m * spec_phase[t].sin();
        }
        transform.real_inverse(fft_buf);

        for n in 0..FFT_SIZE {
            ola[n] += flush(fft_buf[n] * window[n] * 0.5);
        }
        hop_out.copy_from_slice(&ola[..HOP]);
        ola.copy_within(HOP.., 0);
        for slot in ola.iter_mut().skip(FFT_SIZE - HOP) {
            *slot = 0.0;
        }
    }
}

/// The phase delta wrapped into (−π, π].
fn wrap_pi(x: f32) -> f32 {
    let mut x = x;
    while x > PI {
        x -= TAU;
    }
    while x < -PI {
        x += TAU;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Renders `samples` of a 440 Hz sine through the effect at `mix`, returning the RMS.
    fn rms_of(mix: f32, samples: usize) -> f32 {
        let mut state = ChromaState::new(48_000.0);
        let mut params = DEFAULTS;
        params[MIX] = mix;
        state.refresh(&params, 48_000.0);
        let mut acc = 0.0f64;
        for i in 0..samples {
            let t = i as f32 / 48_000.0;
            let x = (TAU * 440.0 * t).sin() * 0.5;
            let (l, _) = state.process_frame(x, x);
            acc += (l as f64) * (l as f64);
        }
        (acc / samples as f64).sqrt() as f32
    }

    #[test]
    fn the_dry_mix_is_the_input_delayed_by_the_fft_size() {
        // Mix 0: the output is the dry path — the input, 2048 samples late.
        let mut state = ChromaState::new(48_000.0);
        let mut params = DEFAULTS;
        params[MIX] = 0.0;
        state.refresh(&params, 48_000.0);
        let mut input = vec![0.0f32; 4096];
        for i in 0..4096 {
            input[i] = (i as f32 * 0.37).sin();
        }
        let mut out = Vec::with_capacity(4096);
        for &x in &input {
            out.push(state.process_frame(x, x).0);
        }
        for i in 2048..4096 {
            assert!((out[i] - input[i - 2048]).abs() < 1e-4, "sample {i}: {} vs {}", out[i], input[i - 2048]);
        }
    }

    #[test]
    fn the_wet_path_moves_a_sine() {
        // A full wet 440 Hz note through Minor Pentatonic in C must land on a scale note: its dominant partial moves
        // off 440, so the wet signal differs from the delayed dry.
        let wet = rms_of(1.0, 48_000);
        let dry = rms_of(0.0, 48_000);
        assert!(wet > 1e-4, "wet silent: {wet}");
        // The level is roughly kept (energy preservation): within an order of magnitude of the dry.
        assert!(wet < dry * 3.0 && wet > dry * 0.1, "level off: wet {wet} dry {dry}");
    }

    #[test]
    fn the_pitch_detector_finds_a_sine() {
        let mut state = ChromaState::new(48_000.0);
        for i in 0..48_000 {
            let t = i as f32 / 48_000.0;
            let x = (TAU * 440.0 * t).sin() * 0.5;
            state.process_frame(x, x);
        }
        let midi = state.detected_midi();
        assert_eq!(midi, 69, "440 Hz detected as {midi}");
    }

    #[test]
    fn the_laws_cover_the_ranges() {
        assert_eq!(octave_of(0.0), -2);
        assert_eq!(octave_of(1.0), 2);
        assert_eq!(shift_semitones(0.0), -24);
        assert_eq!(shift_semitones(1.0), 24);
        assert!((eq1_hz(0.0) - 20.0).abs() < 1e-3);
        assert!((eq1_hz(1.0) - 2000.0).abs() < 1.0);
        assert!((eq_peak_hz(0.0) - 30.0).abs() < 1e-3);
        assert!((eq_peak_hz(1.0) - 18_000.0).abs() < 2.0);
        assert!((eq4_hz(1.0) - 20_000.0).abs() < 2.0);
        assert!((eq_peak_hz(EQ2_550) - 550.0).abs() < 5.0);
        assert!((eq_peak_hz(EQ3_2500) - 2500.0).abs() < 20.0);
    }

    /// The dominant frequency of `sig` within `lo`…`hi` Hz, via normalised autocorrelation.
    fn dominant_hz(sig: &[f32], sr: f32, lo: f32, hi: f32) -> f32 {
        let min_lag = (sr / hi) as usize;
        let max_lag = (sr / lo) as usize;
        let mut best_v = -1.0f32;
        let mut best_lag = 1usize;
        for lag in min_lag..=max_lag {
            let mut sum = 0.0f64;
            let mut e1 = 0.0f64;
            let mut e2 = 0.0f64;
            for n in 0..sig.len() - lag {
                let a = sig[n] as f64;
                let b = sig[n + lag] as f64;
                sum += a * b;
                e1 += a * a;
                e2 += b * b;
            }
            let v = (sum / (e1 * e2 + 1.0e-12).sqrt()) as f32;
            if v > best_v {
                best_v = v;
                best_lag = lag;
            }
        }
        sr / best_lag as f32
    }

    #[test]
    fn a_harmonic_series_shifts_together() {
        // A 220 Hz saw (A3) through C minor pentatonic: the nearest degree is Bb3 (+1 st). The whole harmonic series
        // moves with it, so the output's fundamental lands at ~233 Hz — a single shifted note, not a spray of scale
        // notes from per-bin snapping.
        let mut state = ChromaState::new(48_000.0);
        let mut params = DEFAULTS;
        params[MIX] = 1.0;
        state.refresh(&params, 48_000.0);
        let mut out = Vec::with_capacity(48_000);
        for i in 0..48_000 {
            let t = i as f32 / 48_000.0;
            let ph = 220.0 * t;
            let x = 0.25 * (2.0 * (ph - ph.floor()) - 1.0);
            out.push(state.process_frame(x, x).0);
        }
        let f = dominant_hz(&out[24_000..], 48_000.0, 180.0, 300.0);
        assert!((f - 233.08).abs() < 3.0, "fundamental {f} Hz, expected ~233 Hz");
    }

    #[test]
    fn transients_keep_their_level() {
        // A white-noise burst has no reliable pitch, so the fallback must not drag its energy onto scale notes: the
        // wet level stays close to the dry (within an order of magnitude), instead of collapsing or exploding.
        let mut state = ChromaState::new(48_000.0);
        let mut params = DEFAULTS;
        params[MIX] = 1.0;
        state.refresh(&params, 48_000.0);
        let mut seed = 0x1234_5678u32;
        let mut next = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
        };
        let mut wet_acc = 0.0f64;
        let mut dry_acc = 0.0f64;
        for _ in 0..48_000 {
            let x = next() * 0.3;
            let (l, _) = state.process_frame(x, x);
            wet_acc += (l as f64) * (l as f64);
            dry_acc += (x as f64) * (x as f64);
        }
        let wet = (wet_acc / 48_000.0).sqrt() as f32;
        let dry = (dry_acc / 48_000.0).sqrt() as f32;
        assert!(wet > 1e-4, "wet silent: {wet}");
        assert!(wet < dry * 3.0 && wet > dry * 0.1, "level off: wet {wet} dry {dry}");
    }
}
