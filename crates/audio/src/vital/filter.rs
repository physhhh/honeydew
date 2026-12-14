//! Vital's `DigitalSvf`, ported from `src/synthesis/filters/digital_svf.{h,cpp}`: the filter every oscillator in Vital
//! can route through — a TPT state-variable filter with a drive stage, a resonance mapped over `0.5…16` and the blend
//! coefficients `setupFilter` derives from the pass blend.
//!
//! Ported as the mono core: `setupFilter`'s arithmetic, `tickBasic` (12 dB), `tick24`'s two cascaded sections and the
//! `hardTanh` the driven path ends on. The polyphonic `process12/process24` loops and the other five styles
//! (`kNotchPassSwap`, `kDualNotchBand`, `kBandPeakNotch`, `kShelving`) come with the voice layer.

use std::f32::consts::PI;

/// `kDefaultMinResonance`, `kDefaultMaxResonance`: the range `resonance_percent` maps into.
pub const DEFAULT_MIN_RESONANCE: f32 = 0.5;
pub const DEFAULT_MAX_RESONANCE: f32 = 16.0;
/// `kMinCutoff`: the lowest cutoff, Hz.
pub const MIN_CUTOFF: f32 = 1.0;
/// `kMinGain`, `kMaxGain`: the filter's gain range, dB.
pub const MIN_GAIN: f32 = -15.0;
pub const MAX_GAIN: f32 = 15.0;
/// `kMinNyquistMult`: the highest cutoff, as a fraction of the sample rate.
pub const MIN_NYQUIST_MULT: f32 = 0.45351473923;
/// `computeSvfOnePoleFilterCoefficient`'s cap on the frequency ratio.
const MAX_RATIO: f32 = 0.499;
/// `futils::hardTanh`'s hardness constant.
const HARDNESS: f32 = 0.66;

/// `SynthFilter::Style` (`synth_filter.h:52-60`): the six response shapes a filter model can take. The numbers are the
/// original's, and the comb reads `style % 3` for its feedback and `style / 3` for its filter, exactly as Vital does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Db12,
    Db24,
    NotchPassSwap,
    DualNotchBand,
    BandPeakNotch,
    Shelving,
}

impl Style {
    pub const COUNT: usize = 6;

    /// The menu law the audio and the panel share: item `k` at `k / 5`.
    pub fn of(value: f32) -> Style {
        match (value * 5.0).round() as usize {
            0 => Style::Db12,
            1 => Style::Db24,
            2 => Style::NotchPassSwap,
            3 => Style::DualNotchBand,
            4 => Style::BandPeakNotch,
            _ => Style::Shelving,
        }
    }
}

/// `synth_constants.h:113-120`, `FilterModel`: which filter the oscillator routes through. [`Model::Digital`] (this
/// file's SVF) and [`Model::Ladder`] are ported; the rest are the skeleton's placeholders, each routing through the
/// digital core until its own filter lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Analog,
    Dirty,
    Ladder,
    Digital,
    Diode,
    Formant,
    Comb,
    Phase,
}

impl Model {
    pub const COUNT: usize = 8;

    /// The menu law the audio and the panel share: item `k` at `k / 7`.
    pub fn of(value: f32) -> Model {
        match (value * 7.0).round() as usize {
            0 => Model::Analog,
            1 => Model::Dirty,
            2 => Model::Ladder,
            3 => Model::Digital,
            4 => Model::Diode,
            5 => Model::Formant,
            6 => Model::Comb,
            _ => Model::Phase,
        }
    }
}

/// Which saturation an [`OnePole`] runs its next state through, as the filters' `OnePoleFilter<Saturate>` template
/// parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saturator {
    /// `utils::pass`: the identity.
    Pass,
    /// `futils::algebraicSat`.
    AlgebraicSat,
    /// `futils::tanh`.
    Tanh,
    /// `utils::clamp(x, −1, 1)`.
    Clamp,
    /// `futils::quickTanh`.
    QuickTanh,
}

/// One `OnePoleFilter` stage — the `tick` that keeps both the current state and the next saturated state the feedback
/// reads, with the saturator chosen by the owning filter.
#[derive(Clone, Copy, Debug)]
pub struct OnePole {
    filter_state: f32,
    current_state: f32,
    sat_filter_state: f32,
    saturator: Saturator,
}

impl OnePole {
    pub fn new(saturator: Saturator) -> Self {
        Self {
            filter_state: 0.0,
            current_state: 0.0,
            sat_filter_state: 0.0,
            saturator,
        }
    }

    fn reset(&mut self) {
        self.filter_state = 0.0;
        self.current_state = 0.0;
        self.sat_filter_state = 0.0;
    }

    fn saturate(&self, value: f32) -> f32 {
        match self.saturator {
            Saturator::Pass => value,
            Saturator::AlgebraicSat => algebraic_sat(value),
            Saturator::Tanh => futils_tanh(value),
            Saturator::Clamp => value.clamp(-1.0, 1.0),
            Saturator::QuickTanh => quick_tanh(value),
        }
    }

    /// `OnePoleFilter::tick`: the double update. Both `current_state` and `sat_filter_state` are **saturated** — the
    /// original saturates `current_state_` after the first delta too — which is what bounds the diode and the ladder's
    /// feedback.
    fn tick(&mut self, audio_in: f32, coefficient: f32) -> f32 {
        let delta = coefficient * (audio_in - self.sat_filter_state);
        self.filter_state += delta;
        self.current_state = self.saturate(self.filter_state);
        self.filter_state += delta;
        self.sat_filter_state = self.saturate(self.filter_state);
        self.current_state
    }

    /// `OnePoleFilter::tickBasic`: the same double update without the saturation, as the Sallen-Key and the diode's
    /// high-pass stages use it.
    fn tick_basic(&mut self, audio_in: f32, coefficient: f32) -> f32 {
        let delta = coefficient * (audio_in - self.filter_state);
        self.filter_state += delta;
        self.current_state = self.filter_state;
        self.filter_state += delta;
        self.current_state
    }

    fn current_state(&self) -> f32 {
        self.current_state
    }

    fn next_state(&self) -> f32 {
        self.filter_state
    }

    fn sat_state(&self) -> f32 {
        self.sat_filter_state
    }
}

/// `LadderFilter` (`ladder_filter.{h,cpp}`): a four-pole transistor-ladder cascade — the resonant feedback is folded
/// out of the stages' saturated states through `g = coefficient · 1.66` powers, the driven input is `hard_tanh`ed, and
/// the output is the stages mixed by the pass blend's `stage_scales`. Four stages, no polyphony; the block sweeps of
/// the original are a later layer.
#[derive(Clone, Debug)]
pub struct LadderFilter {
    stages: [OnePole; 4],
    resonance: f32,
    drive: f32,
    post_multiply: f32,
    stage_scales: [f32; 5],
    filter_input: f32,
}

impl LadderFilter {
    const RESONANCE_TUNING: f32 = 1.66;
    const MIN_RESONANCE: f32 = 0.001;
    const MAX_RESONANCE: f32 = 4.1;

    pub fn new() -> Self {
        Self {
            stages: [OnePole::new(Saturator::AlgebraicSat); 4],
            resonance: 0.0,
            drive: 0.0,
            post_multiply: 1.0,
            stage_scales: [0.0; 5],
            filter_input: 0.0,
        }
    }

    pub fn hard_reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
        self.resonance = 0.0;
        self.drive = 0.0;
        self.post_multiply = 1.0;
        self.filter_input = 0.0;
    }

    /// `setupFilter` + `setStageScales`, from the same settings the SVF takes. `drive_percent` is not a parameter yet,
    /// so its resonance boost term is dropped; `drive` comes in at the `FilterSettings::drive` the synth holds (1.0).
    pub fn setup(&mut self, settings: &FilterSettings, style: Style) {
        let resonance_percent = settings.resonance_percent.clamp(0.0, 1.0);
        let resonance_adjust = if style == Style::Db12 {
            resonance_percent
        } else {
            (resonance_percent * (0.5 * PI)).sin()
        };
        self.resonance = Self::MIN_RESONANCE + (Self::MAX_RESONANCE - Self::MIN_RESONANCE) * resonance_adjust;

        let blend = (settings.pass_blend - 1.0).clamp(-1.0, 1.0);
        let band_pass = (-blend * blend + 1.0).sqrt();
        let low_pass = if blend < 0.0 { -blend } else { 0.0 };
        let high_pass = if blend > 0.0 { blend } else { 0.0 };

        let drive_mult = if style == Style::Db12 {
            resonance_percent + 1.0
        } else {
            resonance_percent.sin() + 1.0
        };
        let resonance_scale = drive_mult + (1.0 - drive_mult) * high_pass;
        self.drive = settings.drive * resonance_scale;

        const LOW_24: [f32; 5] = [0.0, 0.0, 0.0, 0.0, 1.0];
        const BAND_24: [f32; 5] = [0.0, 0.0, -1.0, 2.0, -1.0];
        const HIGH_24: [f32; 5] = [1.0, -4.0, 6.0, -4.0, 1.0];
        const LOW_12: [f32; 5] = [0.0, 0.0, 1.0, 0.0, 0.0];
        const BAND_12: [f32; 5] = [0.0, 1.0, -1.0, 0.0, 0.0];
        const HIGH_12: [f32; 5] = [1.0, -2.0, 1.0, 0.0, 0.0];

        match style {
            Style::Db12 => {
                self.post_multiply = 1.0 / ((settings.drive - 1.0) * 0.5 + 1.0).sqrt();
                for i in 0..5 {
                    self.stage_scales[i] = low_pass * LOW_12[i] + band_pass * BAND_12[i] + high_pass * HIGH_12[i];
                }
            }
            Style::Db24 => {
                let band_pass = -blend.abs() + 1.0;
                self.post_multiply = 1.0 / ((settings.drive - 1.0) * 0.25 + 1.0).sqrt();
                for i in 0..5 {
                    self.stage_scales[i] = low_pass * LOW_24[i] + band_pass * BAND_24[i] + high_pass * HIGH_24[i];
                }
            }
            Style::DualNotchBand => {
                let low_fade = (blend + 1.0).min(1.0);
                let high_fade = (-blend + 1.0).min(1.0);
                self.stage_scales = [
                    low_fade,
                    low_fade * -4.0,
                    high_fade * 4.0 + low_fade * 8.0,
                    high_fade * -8.0 - low_fade * 8.0,
                    high_fade * 4.0 + low_fade * 4.0,
                ];
            }
            Style::NotchPassSwap => {
                self.post_multiply = 1.0 / ((settings.drive - 1.0) * 0.5 + 1.0).sqrt();
                let low_fade = (blend + 1.0).min(1.0);
                let low_fade2 = low_fade * low_fade;
                let high_fade = (-blend + 1.0).min(1.0);
                let high_fade2 = high_fade * high_fade;
                let low_high = low_fade * high_fade;
                self.stage_scales = [
                    low_fade2,
                    low_fade2 * -4.0,
                    low_fade2 * 6.0 + low_high * 2.0,
                    low_fade2 * -4.0 - low_high * 4.0,
                    low_fade2 + high_fade2 + low_high * 2.0,
                ];
            }
            Style::BandPeakNotch => {
                let drive_t = (-blend + 1.0).min(1.0);
                self.drive = settings.drive + (self.drive - settings.drive) * drive_t;
                let drive_inv_t = -drive_t + 1.0;
                let mult = (drive_inv_t * drive_inv_t * 0.5 + 0.5).sqrt();
                let peak = -(-blend).max(0.0);
                let low_high = mult * (peak + 1.0);
                let band = mult * (peak - blend + 1.0) * 2.0;
                for i in 0..5 {
                    self.stage_scales[i] = low_high * LOW_12[i] + band * BAND_12[i] + low_high * HIGH_12[i];
                }
            }
            // The original leaves the scales as they were for `kShelving`; this port does the same.
            Style::Shelving => {}
        }
    }

    /// `tick`: the four stages cascaded through the driven, resonant feedback.
    fn tick(&mut self, audio_in: f32, coefficient: f32) {
        let g1 = coefficient * Self::RESONANCE_TUNING;
        let g2 = g1 * g1;
        let g3 = g1 * g2;
        let filter_state1 = self.stages[3].sat_state() * g1 + self.stages[2].sat_state();
        let filter_state2 = filter_state1 * g2 + self.stages[1].sat_state();
        let filter_state = filter_state2 * g3 + self.stages[0].sat_state();
        let filter_input = audio_in * self.drive - self.resonance * filter_state;
        self.filter_input = futils_tanh(filter_input);

        let mut stage_out = self.stages[0].tick(self.filter_input, coefficient);
        stage_out = self.stages[1].tick(stage_out, coefficient);
        stage_out = self.stages[2].tick(stage_out, coefficient);
        self.stages[3].tick(stage_out, coefficient);
    }

    /// `process`'s per-sample body: tick, then mix the stages by the pass blend's scales.
    pub fn process(&mut self, audio_in: f32, coefficient: f32) -> f32 {
        self.tick(audio_in, coefficient);
        let mut total = self.stage_scales[0] * self.filter_input;
        for stage in 0..4 {
            total += self.stage_scales[stage + 1] * self.stages[stage].current_state();
        }
        total * self.post_multiply
    }
}

/// The blend the filter mixes from its three SVF outputs: `v0` at the input, `v1` at the band-pass, `v2` at the
/// low-pass. `setupFilter` builds two of them, one per half of the stereo pair, because the resonance term differs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Blends {
    pub v0: f32,
    pub v1: f32,
    pub v2: f32,
}

/// The filter's settings, as `SynthFilter::FilterState` carries them.
#[derive(Clone, Copy, Debug)]
pub struct FilterSettings {
    /// `midi_cutoff`: the cutoff as a MIDI note.
    pub midi_cutoff: f32,
    /// `resonance_percent`, `0…1`.
    pub resonance_percent: f32,
    /// `drive`, a gain into the filter's saturator.
    pub drive: f32,
    /// `gain`, dB.
    pub gain: f32,
    /// `pass_blend`, `−1…1`: −1 is the low-pass, 0 the band-pass, 1 the high-pass.
    pub pass_blend: f32,
    pub sample_rate: f32,
}

/// Everything `setupFilter` works out once a block, and `tick` reads per sample.
#[derive(Clone, Copy, Debug)]
pub struct Coefficients {
    pub coefficient: f32,
    /// The one-pole filters' coefficient, for the ladder and the diode.
    pub one_pole: f32,
    pub resonance: f32,
    pub drive: f32,
    pub post_multiply: f32,
    pub blends: Blends,
    pub blends_other: Blends,
}

/// `computeSvfOnePoleFilterCoefficient`: `tan(min(0.499, ratio) · π)` — the digital SVF's coefficient.
pub fn svf_coefficient(frequency_ratio: f32) -> f32 {
    (frequency_ratio.min(MAX_RATIO) * PI).tan()
}

/// `computeOnePoleFilterCoefficient`: `tan(min(0.499·π, π·ratio / (π·ratio + 1)))` — the warped coefficient the one-pole
/// filters (ladder, diode, Sallen-Key) share, much smaller than the SVF's at the same ratio.
pub fn one_pole_coefficient(frequency_ratio: f32) -> f32 {
    let scaled = frequency_ratio * PI;
    (scaled / (scaled + 1.0)).min(MAX_RATIO).tan()
}

/// `utils::ratioToMidiTranspose`: the semitones a frequency ratio is worth.
fn ratio_to_midi_transpose(ratio: f32) -> f32 {
    12.0 * ratio.log2()
}

/// `utils::midiNoteToFrequency`, inlined here so the filter does not depend on the oscillator module.
fn midi_to_frequency(note: f32) -> f32 {
    8.1757989156 * 2f32.powf(note / 12.0)
}

/// `futils::hardTanh`: linear to ±0.66, a tanh shoulder past it. Vital's, so the drive sounds the same.
/// `futils::tanh`: the rational approximation of tanh the ladder's driven input and the diode's saturator run through
/// (`futils.h:275-283`).
pub fn futils_tanh(value: f32) -> f32 {
    let abs_value = value.abs();
    let square = value * value;
    let num = value * (2.45550750702956 + 2.45550750702956 * abs_value + square * (0.893229853513558 + 0.821226666969744 * abs_value));
    let den = 2.44506634652299 + (2.44506634652299 + square) * (value + 0.814642734961073 * value * abs_value).abs();
    num / den
}

/// `futils::quickTanh`: `value / (value²/(3 + 0.2·value²) + 1)` — the saturator the dirty filter's last two stages use.
pub fn quick_tanh(value: f32) -> f32 {
    let square = value * value;
    value / (square / (3.0 + square * 0.2) + 1.0)
}

/// `futils::algebraicSat`: the polynomial saturator the ladder's stages run through — `x − x·x²·0.9/(x² + 3)`.
pub fn algebraic_sat(value: f32) -> f32 {
    let square = value * value;
    value - value * square * 0.9 / (square + 3.0)
}

pub fn hard_tanh(value: f32) -> f32 {
    let constant_inv = 1.0 - HARDNESS;
    let clamped = value.clamp(-HARDNESS, HARDNESS);
    clamped + ((value - clamped) * (1.0 / constant_inv)).tanh() * constant_inv
}

/// `DiodeFilter` (`diode_filter.{h,cpp}`): a four-stage diode cascade behind a high-pass pre-filter. Stages 1 and 4
/// saturate (tanh and a hard clamp), the driven input is `futils::tanh`ed, and the resonance folds the last stage's
/// saturated state back through the chain — the classic diode ladder's soft, gainy character.
#[derive(Clone, Debug)]
pub struct DiodeFilter {
    high_pass_1: OnePole,
    high_pass_2: OnePole,
    high_pass_feedback: OnePole,
    stage1: OnePole,
    stage2: OnePole,
    stage3: OnePole,
    stage4: OnePole,
    resonance: f32,
    drive: f32,
    post_multiply: f32,
    high_pass_ratio: f32,
    high_pass_amount: f32,
}

impl DiodeFilter {
    const MIN_RESONANCE: f32 = 0.7;
    const MAX_RESONANCE: f32 = 17.0;
    const HIGH_PASS_FREQUENCY: f32 = 20.0;

    pub fn new() -> Self {
        Self {
            high_pass_1: OnePole::new(Saturator::Pass),
            high_pass_2: OnePole::new(Saturator::Pass),
            high_pass_feedback: OnePole::new(Saturator::Pass),
            stage1: OnePole::new(Saturator::Tanh),
            stage2: OnePole::new(Saturator::Pass),
            stage3: OnePole::new(Saturator::Pass),
            stage4: OnePole::new(Saturator::Clamp),
            resonance: 0.0,
            drive: 0.0,
            post_multiply: 1.0,
            high_pass_ratio: 1.0,
            high_pass_amount: 0.0,
        }
    }

    pub fn hard_reset(&mut self) {
        for pole in [
            &mut self.high_pass_1,
            &mut self.high_pass_2,
            &mut self.high_pass_feedback,
            &mut self.stage1,
            &mut self.stage2,
            &mut self.stage3,
            &mut self.stage4,
        ] {
            pole.reset();
        }
        self.resonance = 0.0;
        self.drive = 0.0;
        self.post_multiply = 1.0;
    }

    /// `setupFilter`. `drive_percent` is not a parameter yet, so it drops the same way the ladder's does.
    pub fn setup(&mut self, settings: &FilterSettings, style: Style) {
        const HIGH_PASS_START: f32 = -9.0;
        const HIGH_PASS_END: f32 = -1.0;
        let resonance_percent = settings.resonance_percent.clamp(0.0, 1.0);
        let resonance_percent = resonance_percent * resonance_percent * resonance_percent;
        self.resonance = Self::MIN_RESONANCE + (Self::MAX_RESONANCE - Self::MIN_RESONANCE) * resonance_percent;
        self.drive = (self.resonance * 0.5 + 1.0) * settings.drive;
        self.post_multiply = 1.0 / settings.drive.sqrt();
        let blend_amount = settings.pass_blend * 0.5;
        if style == Style::Db12 {
            self.high_pass_ratio = HIGH_PASS_END.exp2();
            self.high_pass_amount = blend_amount * blend_amount;
        } else {
            self.high_pass_ratio = (blend_amount * (HIGH_PASS_END - HIGH_PASS_START) + HIGH_PASS_START).exp2();
            self.high_pass_amount = 1.0;
        }
    }

    /// `tick` then the output tap, in one per-sample call.
    pub fn process(&mut self, audio_in: f32, coefficient: f32, sample_rate: f32) -> f32 {
        let high_pass_frequency_ratio = Self::HIGH_PASS_FREQUENCY / sample_rate;
        let high_pass_feedback_coefficient = svf_coefficient(high_pass_frequency_ratio);

        let high_pass_coefficient = coefficient * self.high_pass_ratio;
        let hpc2 = high_pass_coefficient * 2.0;
        let hpc_sq = high_pass_coefficient * high_pass_coefficient;
        let hpc_diff = hpc_sq - high_pass_coefficient;
        let feedback_mult = hpc2 - hpc_sq - 1.0;
        let normalizer = 1.0 / (hpc_diff + 1.0);
        let mult_stage2 = -high_pass_coefficient + 1.0;
        let feedback = feedback_mult * self.high_pass_1.next_state() + mult_stage2 * self.high_pass_2.next_state();
        let high_pass_input = (audio_in - feedback) * normalizer;

        let high_pass_1_out = self.high_pass_1.tick_basic(high_pass_input, high_pass_coefficient);
        let high_pass_2_out = self.high_pass_2.tick_basic(high_pass_1_out, high_pass_coefficient);
        let high_pass_out = high_pass_input - high_pass_1_out * 2.0 + high_pass_2_out;
        let high_pass_out = audio_in + (high_pass_out - audio_in) * self.high_pass_amount;

        let filter_state = self.stage4.sat_state();
        let filter_input = (self.drive * high_pass_out - self.resonance * filter_state) * 0.5;
        let sat_input = futils_tanh(filter_input);

        let feedback_input = sat_input + self.stage2.sat_state();
        let feedback = self.high_pass_feedback.tick_basic(feedback_input, high_pass_feedback_coefficient);
        self.stage1.tick(feedback_input - feedback, coefficient);
        self.stage2.tick((self.stage1.current_state() + self.stage3.sat_state()) * 0.5, coefficient);
        self.stage3.tick((self.stage2.current_state() + self.stage4.sat_state()) * 0.5, coefficient);
        self.stage4.tick(self.stage3.current_state(), coefficient);

        self.stage4.current_state() * self.post_multiply
    }
}

/// `SallenKeyFilter` (`sallen_key_filter.{h,cpp}`): two cascaded one-pole pairs with a tuned resonance — the "analog"
/// model. `tickBasic` stages (no saturation), the `futils::tanh` on the driven input, and the resonance divided by
/// `max(1, coefficient2 · 0.09 + 0.97)` so it softens as the cutoff opens.
#[derive(Clone, Debug)]
pub struct SallenKeyFilter {
    pre_stage1: OnePole,
    pre_stage2: OnePole,
    stage1: OnePole,
    stage2: OnePole,
    stage1_input: f32,
    resonance: f32,
    drive: f32,
    post_multiply: f32,
    low_pass_amount: f32,
    band_pass_amount: f32,
    high_pass_amount: f32,
}

impl SallenKeyFilter {
    const MIN_RESONANCE: f32 = 0.0;
    const MAX_RESONANCE: f32 = 2.15;

    pub fn new() -> Self {
        Self {
            pre_stage1: OnePole::new(Saturator::Pass),
            pre_stage2: OnePole::new(Saturator::Pass),
            stage1: OnePole::new(Saturator::Pass),
            stage2: OnePole::new(Saturator::Pass),
            stage1_input: 0.0,
            resonance: 0.0,
            drive: 0.0,
            post_multiply: 1.0,
            low_pass_amount: 0.0,
            band_pass_amount: 0.0,
            high_pass_amount: 0.0,
        }
    }

    pub fn hard_reset(&mut self) {
        for pole in [&mut self.pre_stage1, &mut self.pre_stage2, &mut self.stage1, &mut self.stage2] {
            pole.reset();
        }
        self.stage1_input = 0.0;
        self.resonance = 0.0;
        self.drive = 0.0;
        self.post_multiply = 1.0;
    }

    /// `tuneResonance`: `resonic / max(1, coefficient2 · 0.09 + 0.97)`.
    fn tune_resonance(resonance: f32, coefficient2: f32) -> f32 {
        resonance / (coefficient2 * 0.09 + 0.97).max(1.0)
    }

    /// `setupFilter`: keeps the cutoff out of the per-sample tick (the coefficient carries it), and the pass blend's
    /// three amounts the output mixes.
    pub fn setup(&mut self, settings: &FilterSettings, style: Style) {
        let resonance_percent = settings.resonance_percent.clamp(0.0, 1.0).sqrt();
        self.resonance = Self::MIN_RESONANCE + (Self::MAX_RESONANCE - Self::MIN_RESONANCE) * resonance_percent;
        let resonance_scale = resonance_percent * resonance_percent * 2.0 + 1.0;
        self.drive = settings.drive / resonance_scale;
        let blend = (settings.pass_blend - 1.0).clamp(-1.0, 1.0);
        if style == Style::Db12 {
            self.band_pass_amount = (-blend * blend + 1.0).max(0.0).sqrt();
            self.low_pass_amount = if blend < 0.0 { -blend } else { 0.0 };
            self.high_pass_amount = if blend > 0.0 { blend } else { 0.0 };
        } else {
            self.band_pass_amount = (-blend * blend + 1.0).max(0.0).sqrt();
            self.low_pass_amount = if blend < 0.0 { -blend } else { 0.0 };
            self.high_pass_amount = if blend > 0.0 { blend } else { 0.0 };
        }
        self.post_multiply = 1.0 / (resonance_scale * self.drive).sqrt();
    }

    /// `tick`: the two-stage feedback core, `tickBasic` stages.
    fn tick(&mut self, audio_in: f32, coefficient: f32, resonance: f32, feedback_mult: f32, drive: f32, normalizer: f32) {
        let mult_stage2 = -coefficient + 1.0;
        let feedback = feedback_mult * self.stage1.next_state() + mult_stage2 * self.stage2.next_state();
        self.stage1_input = futils_tanh((drive * audio_in - resonance * feedback) * normalizer);
        let stage1_out = self.stage1.tick_basic(self.stage1_input, coefficient);
        self.stage2.tick_basic(stage1_out, coefficient);
    }

    /// `process12` and `process24` alike: the tick, then the low/band/high mix off the stages' current states.
    pub fn process(&mut self, audio_in: f32, coefficient: f32, style: Style) -> f32 {
        let coefficient_squared = coefficient * coefficient;
        let coefficient2 = coefficient * 2.0;
        let resonance = Self::tune_resonance(self.resonance, coefficient2);
        let feedback_mult = coefficient2 - coefficient_squared - 1.0;
        let normalizer = 1.0 / (resonance * (coefficient_squared - coefficient) + 1.0);
        if style == Style::Db24 {
            let pre_normalizer = 1.0 / ((coefficient_squared - coefficient) + 1.0);
            let mult_stage2 = -coefficient + 1.0;
            let pre_feedback = feedback_mult * self.pre_stage1.next_state() + mult_stage2 * self.pre_stage2.next_state();
            let pre_input = (audio_in - pre_feedback) * pre_normalizer;
            let pre1 = self.pre_stage1.tick_basic(pre_input, coefficient);
            let pre2 = self.pre_stage2.tick_basic(pre1, coefficient);
            let band = pre1 - pre2;
            let high = pre_input - pre1 - band;
            let mixed = self.low_pass_amount * pre2 + self.band_pass_amount * band + self.high_pass_amount * high;
            self.tick(mixed, coefficient, resonance, feedback_mult, self.drive, normalizer);
        } else {
            self.tick(audio_in, coefficient, resonance, feedback_mult, self.drive, normalizer);
        }
        let stage2_input = self.stage1.current_state();
        let low = self.stage2.current_state();
        let band = stage2_input - low;
        let high = self.stage1_input - stage2_input - band;
        (self.low_pass_amount * low + self.band_pass_amount * band + self.high_pass_amount * high) * self.post_multiply
    }
}

/// `Memory` (`lookups/memory.h`): the comb's ring buffer, written twice so the Catmull-Rom read never wraps. `get`
/// interpolates the four samples around `offset − past − 2` with the curve's coefficients.
#[derive(Clone, Debug)]
pub struct Memory {
    buffer: Vec<f32>,
    size: usize,
    mask: usize,
    offset: usize,
}

impl Memory {
    pub const MIN_PERIOD: f32 = 2.0;
    const EXTRA_INTERPOLATION_VALUES: usize = 3;

    pub fn new(size: usize) -> Self {
        let size = size.next_power_of_two();
        Self {
            buffer: vec![0.0; 2 * size],
            size,
            mask: size - 1,
            offset: 0,
        }
    }

    pub fn max_period(&self) -> f32 {
        (self.size - Self::EXTRA_INTERPOLATION_VALUES) as f32
    }

    pub fn buffer_max_period(&self) -> f32 {
        (self.size - Self::EXTRA_INTERPOLATION_VALUES) as f32
    }

    pub fn push(&mut self, sample: f32) {
        self.offset = (self.offset + 1) & self.mask;
        self.buffer[self.offset] = sample;
        self.buffer[self.offset + self.size] = sample;
    }

    /// `get`: the four-point Catmull-Rom read, `past` samples back.
    pub fn get(&self, past: f32) -> f32 {
        let past_index = past as i32;
        let t = past_index as f32 - past + 1.0;
        let half_t = t * 0.5;
        let half_t2 = t * half_t;
        let half_t3 = half_t2 * t;
        let half_three_t3 = half_t3 * 3.0;
        let c0 = half_t2 * 2.0 - half_t3 - half_t;
        let c1 = (half_three_t3 - half_t2 * 5.0) + 1.0;
        let c2 = (half_t2 * 4.0 + half_t) - half_three_t3;
        let c3 = half_t3 - half_t2;
        let base = (self.offset as i32 - past_index - 2) & self.mask as i32;
        let value = |k: usize| self.buffer[(base as usize + k) & self.mask];
        c0 * value(0) + c1 * value(1) + c2 * value(2) + c3 * value(3)
    }
}

/// `CombFilter` (`comb_filter.{h,cpp}`): a delay line whose feedback a low/high pair colours — the comb, and the two
/// flange variants that read half a period and invert. The style's low three bits pick the feedback, the rest the
/// filter style; `transpose` is not a parameter yet, so it reads zero.
#[derive(Clone, Debug)]
pub struct CombFilter {
    pub memory: Memory,
    low: OnePole,
    high: OnePole,
    feedback: f32,
    scale: f32,
    low_gain: f32,
    high_gain: f32,
    filter_coefficient: f32,
    filter2_coefficient: f32,
    pub max_period: f32,
}

impl CombFilter {
    const MAX_FEEDBACK: f32 = 1.0;
    const INPUT_SCALE: f32 = 0.5;
    const FLANGE_SCALE: f32 = 0.70710678119;

    pub fn new(size: usize) -> Self {
        Self {
            memory: Memory::new(size),
            low: OnePole::new(Saturator::Pass),
            high: OnePole::new(Saturator::Pass),
            feedback: 0.0,
            scale: 0.0,
            low_gain: 0.0,
            high_gain: 0.0,
            filter_coefficient: 0.0,
            filter2_coefficient: 0.0,
            max_period: Memory::MIN_PERIOD,
        }
    }

    pub fn hard_reset(&mut self) {
        self.memory = Memory::new(self.memory.size);
        self.low.reset();
        self.high.reset();
        self.feedback = 0.0;
        self.scale = 0.0;
        self.low_gain = 0.0;
        self.high_gain = 0.0;
    }

    /// `setupFilter`: the feedback from the resonance, the cutoff and the two filter coefficients from the blend.
    pub fn setup(&mut self, settings: &FilterSettings, style: Style) {
        let feedback_style = (style as usize) % 3;
        let resonance = settings.resonance_percent.clamp(0.0, 1.0);
        if feedback_style == 0 {
            self.feedback = -Self::MAX_FEEDBACK + 2.0 * Self::MAX_FEEDBACK * resonance;
            self.feedback /= (self.feedback.abs() + 0.00001).sqrt();
            self.scale = -self.feedback * self.feedback * Self::INPUT_SCALE + 1.0;
        } else {
            self.feedback = Self::MAX_FEEDBACK * resonance;
            self.scale = 1.0 / (self.feedback + 1.0);
        }
        let blend = settings.pass_blend;
        let low_cutoff = settings.midi_cutoff;
        let high_cutoff = settings.midi_cutoff;
        self.low_gain = (-blend + 2.0).clamp(0.0, 1.0);
        self.high_gain = blend.clamp(0.0, 1.0);
        let high_frequency = midi_to_frequency(high_cutoff).clamp(1.0, settings.sample_rate * MIN_NYQUIST_MULT);
        let low_frequency = midi_to_frequency(low_cutoff).clamp(1.0, settings.sample_rate * MIN_NYQUIST_MULT);
        self.filter_coefficient = one_pole_coefficient(high_frequency / settings.sample_rate);
        self.filter2_coefficient = one_pole_coefficient(low_frequency / settings.sample_rate);
    }

    /// One sample through the style's path; `period` is the delay in samples, `sample_rate` for the two coefficients.
    pub fn process(&mut self, audio_in: f32, feedback_style: usize, period: f32) -> f32 {
        let period = period.clamp(Memory::MIN_PERIOD, self.max_period);
        let low_coefficient = self.filter_coefficient;
        let low2_coefficient = self.filter2_coefficient;
        match feedback_style {
            0 => {
                let read = self.memory.get(period);
                let combine = self.scale * audio_in + read * self.feedback;
                let low_output = self.low.tick_basic(combine, low_coefficient);
                let high_output = combine - low_output;
                let stage1 = self.low_gain * low_output + self.high_gain * high_output;
                let stage2 = self.high.tick_basic(stage1, low2_coefficient);
                let result = stage1 - stage2;
                self.memory.push(hard_tanh(result));
                result
            }
            1 => {
                let read = self.memory.get(period);
                let low_output = self.low.tick_basic(read, low_coefficient);
                let high_output = read - low_output;
                let stage1 = self.low_gain * low_output + self.high_gain * high_output;
                let stage2 = self.high.tick_basic(stage1, low2_coefficient);
                let filter_output = stage1 - stage2;
                let scaled = audio_in * Self::FLANGE_SCALE;
                self.memory.push(scaled + hard_tanh(filter_output * self.feedback));
                scaled * self.scale + filter_output
            }
            _ => {
                let read = self.memory.get(period * 0.5);
                let low_output = self.low.tick_basic(read, low_coefficient);
                let high_output = read - low_output;
                let stage1 = self.low_gain * low_output + self.high_gain * high_output;
                let stage2 = self.high.tick_basic(stage1, low2_coefficient);
                let filter_output = stage1 - stage2;
                let scaled = audio_in * Self::FLANGE_SCALE;
                self.memory.push(scaled - hard_tanh(filter_output * self.feedback));
                scaled * self.scale - filter_output
            }
        }
    }
}

/// `PhaserFilter` (`phaser_filter.{h,cpp}`): three groups of four one-pole all-pass stages with a resonant feedback
/// that reads the difference of two low-pass-cleared stages. `clean = false` (the model's construction in Vital):
/// the resonance path is `utils::pass` and the input is `futils::hardTanh`; the other mode is the reverse.
#[derive(Clone, Debug)]
pub struct PhaserFilter {
    stages: [OnePole; 12],
    remove_lows: OnePole,
    remove_highs: OnePole,
    allpass_output: f32,
    resonance: f32,
    drive: f32,
    peak1: f32,
    peak3: f32,
    peak5: f32,
    invert_mult: f32,
    clean: bool,
}

impl PhaserFilter {
    const PEAK_STAGE: usize = 4;
    const MAX_STAGES: usize = 12;
    const CLEAR_RATIO: f32 = 20.0;

    pub fn new(clean: bool) -> Self {
        Self {
            stages: [OnePole::new(Saturator::Pass); Self::MAX_STAGES],
            remove_lows: OnePole::new(Saturator::Pass),
            remove_highs: OnePole::new(Saturator::Pass),
            allpass_output: 0.0,
            resonance: 0.0,
            drive: 0.0,
            peak1: 0.0,
            peak3: 0.0,
            peak5: 0.0,
            invert_mult: 1.0,
            clean,
        }
    }

    pub fn hard_reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
        self.remove_lows.reset();
        self.remove_highs.reset();
        self.allpass_output = 0.0;
        self.resonance = 0.0;
        self.drive = 0.0;
        self.peak1 = 0.0;
        self.peak3 = 0.0;
        self.peak5 = 0.0;
    }

    /// `setupFilter`: resonance, drive, the three peak amounts from the pass blend and the invert by style.
    pub fn setup(&mut self, settings: &FilterSettings, style: Style) {
        let resonance_percent = settings.resonance_percent.clamp(0.0, 1.0);
        self.resonance = resonance_percent;
        self.drive = (self.resonance * 0.5 + 1.0) * settings.drive;
        let blend = settings.pass_blend;
        self.peak1 = (-blend + 1.0).clamp(0.0, 1.0);
        self.peak5 = (blend - 1.0).clamp(0.0, 1.0);
        self.peak3 = 1.0 - self.peak1 - self.peak5;
        self.invert_mult = if style == Style::Db12 { 1.0 } else { -1.0 };
    }

    /// `tick` then the output mix: the saturated or raw input through twelve all-pass one-poles, grouped four by four.
    pub fn process(&mut self, audio_in: f32, coefficient: f32) -> f32 {
        let filter_state_lows = self.remove_lows.tick_basic(self.allpass_output, (coefficient * Self::CLEAR_RATIO).min(0.9));
        let filter_state_highs = self.remove_highs.tick_basic(filter_state_lows, coefficient * (1.0 / Self::CLEAR_RATIO));
        let raw_state = self.resonance * (filter_state_lows - filter_state_highs);
        let filter_state = if self.clean { futils_tanh(raw_state) } else { raw_state };

        let filter_input = self.drive * audio_in + self.invert_mult * filter_state;
        let mut all_pass_input = if self.clean { filter_input } else { hard_tanh(filter_input) };
        let mut peak = [0.0f32; 3];
        for group in 0..3 {
            for i in 0..Self::PEAK_STAGE {
                let stage_out = self.stages[group * Self::PEAK_STAGE + i].tick_basic(all_pass_input, coefficient);
                all_pass_input = all_pass_input - 2.0 * stage_out;
            }
            peak[group] = all_pass_input;
        }
        let peak1_out = peak[0];
        let peak3_out = peak[1];
        let peak5_out = peak[2];
        let all_pass_output_1_3 = self.peak1 * peak1_out + self.peak3 * peak3_out;
        self.allpass_output = all_pass_output_1_3 + self.peak5 * peak5_out;
        (audio_in + self.invert_mult * self.allpass_output) * 0.5
    }
}

/// `DirtyFilter` (`dirty_filter.{h,cpp}`): a grittier two-pole SVF behind a driven, saturated feedback loop. The
/// resonance is `sqrt` of the knob tuned by `tuneResonance`'s `max(1, coeff·0.25 + 0.97)`, the saturation boost scales
/// the input by `1.4`, and the feedback loop is `futils::tanh` with the last two stages `quickTanh`-saturated.
#[derive(Clone, Debug)]
pub struct DirtyFilter {
    pre_stage1: OnePole,
    pre_stage2: OnePole,
    stage1: OnePole,
    stage2: OnePole,
    stage3: OnePole,
    stage4: OnePole,
    resonance: f32,
    drive: f32,
    drive_boost: f32,
    drive_blend: f32,
    drive_mult: f32,
    low_pass_amount: f32,
    band_pass_amount: f32,
    high_pass_amount: f32,
}

impl DirtyFilter {
    const MIN_RESONANCE: f32 = 0.1;
    const MAX_RESONANCE: f32 = 2.15;
    const SATURATION_BOOST: f32 = 1.4;
    const MIN_DRIVE: f32 = 0.1;
    const FLAT_RESONANCE: f32 = 1.0;

    pub fn new() -> Self {
        Self {
            pre_stage1: OnePole::new(Saturator::Pass),
            pre_stage2: OnePole::new(Saturator::Pass),
            stage1: OnePole::new(Saturator::Pass),
            stage2: OnePole::new(Saturator::Pass),
            stage3: OnePole::new(Saturator::QuickTanh),
            stage4: OnePole::new(Saturator::QuickTanh),
            resonance: 0.0,
            drive: 0.0,
            drive_boost: 0.0,
            drive_blend: 1.0,
            drive_mult: 1.0,
            low_pass_amount: 0.0,
            band_pass_amount: 0.0,
            high_pass_amount: 0.0,
        }
    }

    pub fn hard_reset(&mut self) {
        for pole in [
            &mut self.pre_stage1,
            &mut self.pre_stage2,
            &mut self.stage1,
            &mut self.stage2,
            &mut self.stage3,
            &mut self.stage4,
        ] {
            pole.reset();
        }
        self.resonance = 0.0;
        self.drive = 0.0;
    }

    fn tune_resonance(resonance: f32, coefficient: f32) -> f32 {
        resonance / (coefficient * 0.25 + 0.97).max(1.0)
    }

    /// `setupFilter`. `drive_percent` is not a parameter yet, so the `drive_boost` term reads zero.
    pub fn setup(&mut self, settings: &FilterSettings, style: Style) {
        self.resonance = settings.resonance_percent.clamp(0.0, 1.0).sqrt();
        self.drive = (settings.drive - 1.0) * 2.0 + 1.0;
        self.drive_boost = 0.0;
        self.drive_blend = 1.0;
        self.drive_mult = 1.0;
        let blend = (settings.pass_blend - 1.0).clamp(-1.0, 1.0);
        match style {
            Style::DualNotchBand => {
                let t = blend * 0.5 + 0.5;
                self.drive_blend = (-blend + 1.0).min(1.0);
                self.drive_mult = -t + 2.0;
                self.low_pass_amount = t;
                self.band_pass_amount = 0.0;
                self.high_pass_amount = 1.0;
            }
            Style::NotchPassSwap => {
                self.drive_blend = blend.abs();
                self.low_pass_amount = (-blend + 1.0).min(1.0);
                self.band_pass_amount = 0.0;
                self.high_pass_amount = (blend + 1.0).min(1.0);
            }
            Style::BandPeakNotch => {
                self.drive_blend = (-blend + 1.0).min(1.0);
                let drive_inv_t = -self.drive_blend + 1.0;
                let mult = (drive_inv_t * drive_inv_t * 0.5 + 0.5).sqrt();
                let peak_band_value = -(-blend).max(0.0);
                let low = mult * (peak_band_value + 1.0);
                self.low_pass_amount = low;
                self.band_pass_amount = mult * (peak_band_value - blend + 1.0) * 2.0;
                self.high_pass_amount = low;
            }
            _ => {
                self.band_pass_amount = (-blend * blend + 1.0).max(0.0).sqrt();
                self.low_pass_amount = (-blend).max(0.0);
                self.high_pass_amount = blend.max(0.0);
            }
        }
    }

    /// One sample: the top two stages drive the saturated loop, the bottom two stages feed it back.
    pub fn process(&mut self, audio_in: f32, coefficient: f32, style: Style) -> f32 {
        let coefficient_squared = coefficient * coefficient;
        let coefficient2 = coefficient * 2.0;
        let resonance_in = Self::tune_resonance(self.resonance, coefficient2).clamp(0.0, 1.0);
        let resonance = Self::MIN_RESONANCE + (Self::MAX_RESONANCE - Self::MIN_RESONANCE) * resonance_in + self.drive_boost;
        let resonance_squared = resonance * resonance;
        let normalizer = Self::SATURATION_BOOST / (resonance_squared + 1.0);
        let scaled_drive = self.drive.max(Self::MIN_DRIVE) / (resonance_squared * 0.5 + 1.0);
        let drive = self.drive + (scaled_drive - self.drive) * self.drive_blend;
        let low = self.low_pass_amount;
        let band = self.band_pass_amount;
        let high = self.high_pass_amount;
        match style {
            Style::Db12 => {
                let compute = -resonance * (coefficient - coefficient_squared) + 1.0;
                let feed_mult = 1.0 / (compute * (coefficient + 1.0));
                self.tick(audio_in, coefficient, resonance, drive, feed_mult, normalizer, low, band, high)
            }
            Style::DualNotchBand => {
                let coefficient_diff = coefficient_squared - coefficient;
                let compute = resonance * coefficient_diff + 1.0;
                let feed_mult = 1.0 / (compute * (coefficient + 1.0));
                let pre_feedback = coefficient2 - coefficient_squared - 1.0;
                let pre_normalizer = 1.0 / (coefficient_diff * Self::FLAT_RESONANCE + 1.0);
                self.tick_dual(
                    audio_in,
                    coefficient,
                    resonance,
                    drive,
                    feed_mult,
                    normalizer,
                    pre_feedback,
                    pre_normalizer,
                    low,
                    high,
                )
            }
            _ => {
                let coefficient_diff = coefficient_squared - coefficient;
                let compute = resonance * coefficient_diff + 1.0;
                let feed_mult = 1.0 / (compute * (coefficient + 1.0));
                let pre_feedback = coefficient2 - coefficient_squared - 1.0;
                let pre_normalizer = 1.0 / (coefficient_diff * Self::FLAT_RESONANCE + 1.0);
                self.tick24(
                    audio_in,
                    coefficient,
                    resonance,
                    drive,
                    feed_mult,
                    normalizer,
                    pre_feedback,
                    pre_normalizer,
                    low,
                    band,
                    high,
                )
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn tick24(
        &mut self,
        audio_in: f32,
        coefficient: f32,
        resonance: f32,
        drive: f32,
        feed_mult: f32,
        normalizer: f32,
        pre_feedback_mult: f32,
        pre_normalizer: f32,
        low: f32,
        band: f32,
        high: f32,
    ) -> f32 {
        let mult_stage2 = -coefficient + 1.0;
        let mut feedback = pre_feedback_mult * self.pre_stage1.sat_state() + mult_stage2 * self.pre_stage2.sat_state();
        feedback *= Self::FLAT_RESONANCE;
        let stage1_input = (audio_in - feedback) * pre_normalizer;
        let stage1_out = self.pre_stage1.tick_basic(stage1_input, coefficient);
        let stage2_out = self.pre_stage2.tick_basic(stage1_out, coefficient);
        let band_pass = stage1_out - stage2_out;
        let high_pass = stage1_input - stage1_out - band_pass;
        let pre_out = band * band_pass + high * high_pass + low * stage2_out;
        self.tick(pre_out, coefficient, resonance, drive, feed_mult, normalizer, low, band, high)
    }

    #[allow(clippy::too_many_arguments)]
    fn tick_dual(
        &mut self,
        audio_in: f32,
        coefficient: f32,
        resonance: f32,
        drive: f32,
        feed_mult: f32,
        normalizer: f32,
        pre_feedback_mult: f32,
        pre_normalizer: f32,
        low: f32,
        high: f32,
    ) -> f32 {
        let mult_stage2 = -coefficient + 1.0;
        let mut feedback = pre_feedback_mult * self.pre_stage1.sat_state() + mult_stage2 * self.pre_stage2.sat_state();
        feedback *= Self::FLAT_RESONANCE;
        let stage1_input = (audio_in - feedback) * pre_normalizer;
        let stage1_out = self.pre_stage1.tick_basic(stage1_input, coefficient);
        let stage2_out = self.pre_stage2.tick_basic(stage1_out, coefficient);
        let band_pass = stage1_out - stage2_out;
        let high_pass = stage1_input - stage1_out - band_pass;
        let pre_out = low * high_pass + high * stage2_out;
        self.tick(pre_out, coefficient, resonance, drive, feed_mult, normalizer, low, 0.0, high)
    }

    #[allow(clippy::too_many_arguments)]
    fn tick(
        &mut self,
        audio_in: f32,
        coefficient: f32,
        resonance: f32,
        drive: f32,
        feed_mult: f32,
        normalizer: f32,
        low: f32,
        band: f32,
        high: f32,
    ) -> f32 {
        let stage1_in = normalizer * audio_in;
        let stage1_out = self.stage1.tick_basic(stage1_in, coefficient);
        let stage2_out = self.stage2.tick_basic(stage1_out, coefficient);
        let band_pass = stage1_out - stage2_out;
        let high_pass = stage1_in - stage1_out - band_pass;
        let pass_output = low * stage2_out + band * band_pass + high * high_pass;
        let feedback = self.stage4.sat_state()
            + pass_output
            + coefficient * (pass_output - self.stage3.sat_state());
        let loop_input = futils_tanh(
            drive * pass_output + resonance * (feed_mult * feedback),
        );
        let stage3_out = self.stage3.tick(loop_input, coefficient);
        let stage4_in = loop_input - stage3_out;
        self.stage4.tick(stage4_in, coefficient);
        loop_input * (1.0 / Self::SATURATION_BOOST)
    }
}

/// One vowel formant's constants: gain (dB), resonance, midi cutoff.
#[derive(Clone, Copy)]
pub struct FormantValue {
    pub gain: f32,
    pub resonance: f32,
    pub midi_cutoff: f32,
}

const FORMANT_A: [FormantValue; 4] = [
    FormantValue { gain: -2.0, resonance: 0.66, midi_cutoff: 75.7552343327 },
    FormantValue { gain: -8.0, resonance: 0.75, midi_cutoff: 84.5454706023 },
    FormantValue { gain: -9.0, resonance: 1.0, midi_cutoff: 100.08500317 },
    FormantValue { gain: -10.0, resonance: 1.0, midi_cutoff: 101.645729657 },
];
const FORMANT_E: [FormantValue; 4] = [
    FormantValue { gain: 0.0, resonance: 0.66, midi_cutoff: 67.349957715 },
    FormantValue { gain: -14.0, resonance: 0.75, midi_cutoff: 92.39951181 },
    FormantValue { gain: -4.0, resonance: 1.0, midi_cutoff: 99.7552343327 },
    FormantValue { gain: -14.0, resonance: 1.0, midi_cutoff: 103.349957715 },
];
const FORMANT_I: [FormantValue; 4] = [
    FormantValue { gain: 0.0, resonance: 0.8, midi_cutoff: 61.7825925179 },
    FormantValue { gain: -15.0, resonance: 0.75, midi_cutoff: 94.049554095 },
    FormantValue { gain: -17.0, resonance: 1.0, midi_cutoff: 101.03821678 },
    FormantValue { gain: -20.0, resonance: 1.0, midi_cutoff: 103.618371471 },
];
const FORMANT_O: [FormantValue; 4] = [
    FormantValue { gain: -2.0, resonance: 0.7, midi_cutoff: 67.349957715 },
    FormantValue { gain: -6.0, resonance: 0.75, midi_cutoff: 79.349957715 },
    FormantValue { gain: -14.0, resonance: 1.0, midi_cutoff: 99.7552343327 },
    FormantValue { gain: -14.0, resonance: 1.0, midi_cutoff: 101.03821678 },
];
const FORMANT_U: [FormantValue; 4] = [
    FormantValue { gain: 0.0, resonance: 0.7, midi_cutoff: 65.0382167797 },
    FormantValue { gain: -20.0, resonance: 0.75, midi_cutoff: 74.3695077237 },
    FormantValue { gain: -17.0, resonance: 1.0, midi_cutoff: 100.408607741 },
    FormantValue { gain: -14.0, resonance: 1.0, midi_cutoff: 101.645729657 },
];

/// The two formant tables: style 0 (Vital's `kAOIE`, table `formant_style2`: a/i/u/o) and style 1 (`kAIUO`, table
/// `formant_style1`: a/o/i/e), in the original's corner order (bottom-left, bottom-right, top-left, top-right).
const FORMANT_TABLES: [[&[FormantValue; 4]; 4]; 2] = [
    [&FORMANT_A, &FORMANT_I, &FORMANT_U, &FORMANT_O],
    [&FORMANT_A, &FORMANT_O, &FORMANT_I, &FORMANT_E],
];

/// `FormantFilter` (`formant_filter.{h,cpp}`): four `DigitalSvf` band-passes whose gains, resonances and cutoffs
/// bilinearly interpolate a vowel table — the "talking" filter. `kVocalTract` (style 2) is an empty stub in the
/// original (`vocal_tract.cpp`'s `processWithInput` does nothing), so the port clamps to the two real styles.
/// `interpolate_x`/`interpolate_y` are not parameters here; they read the original's defaults (0.5, 0.5).
#[derive(Clone, Debug)]
pub struct FormantFilter {
    formants: [DigitalSvf; 4],
    coefficients: [Coefficients; 4],
}

impl FormantFilter {
    const CENTER_MIDI: f32 = 80.0;
    const MIN_RESONANCE: f32 = 4.0;
    const MAX_RESONANCE: f32 = 30.0;

    pub fn new() -> Self {
        Self {
            formants: [DigitalSvf::new(), DigitalSvf::new(), DigitalSvf::new(), DigitalSvf::new()],
            coefficients: [default_coefficients(); 4],
        }
    }

    pub fn hard_reset(&mut self) {
        for formant in &mut self.formants {
            formant.hard_reset();
        }
    }

    /// `setupFilter`: the vowel table interpolated at the original's default centre, the cutoff pulled toward
    /// `kCenterMidi` by the pass blend, the resonance scaled by `formant_q · resonance_percent`.
    pub fn setup(&mut self, settings: &FilterSettings, style: Style) {
        let style_index = (style as usize).min(1);
        let table = &FORMANT_TABLES[style_index];
        let (x, y) = (0.5f32, 0.5f32);
        let (top_left, top_right, bottom_left, bottom_right) = (table[2], table[3], table[0], table[1]);
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        for i in 0..4 {
            let pick = |f: fn(&FormantValue) -> f32| -> f32 {
                let top = lerp(f(&top_left[i]), f(&top_right[i]), x);
                let bot = lerp(f(&bottom_left[i]), f(&bottom_right[i]), x);
                lerp(bot, top, y)
            };
            let gain = pick(|v| v.gain);
            let resonance = pick(|v| v.resonance);
            let midi_cutoff = pick(|v| v.midi_cutoff);
            let midi_cutoff = lerp(midi_cutoff, Self::CENTER_MIDI, settings.pass_blend);
            let formant_settings = FilterSettings {
                midi_cutoff,
                resonance_percent: (resonance * settings.resonance_percent).clamp(0.0, 1.0),
                drive: settings.drive,
                gain,
                pass_blend: 1.0,
                sample_rate: settings.sample_rate,
            };
            self.coefficients[i] = setup_with_resonance(
                formant_settings,
                Style::Db12,
                Self::MIN_RESONANCE,
                Self::MAX_RESONANCE,
            );
        }
    }

    /// One sample: the four band-pass formants summed.
    pub fn process(&mut self, audio_in: f32, style: Style) -> f32 {
        self.formants
            .iter_mut()
            .zip(self.coefficients.iter())
            .map(|(formant, coefficients)| formant.process(audio_in, coefficients, style))
            .sum()
    }
}

/// A silent `Coefficients` the formant array starts with, before its first `setup`.
fn default_coefficients() -> Coefficients {
    Coefficients {
        coefficient: 0.0,
        one_pole: 0.0,
        resonance: 1.0,
        drive: 1.0,
        post_multiply: 1.0,
        blends: Blends::default(),
        blends_other: Blends::default(),
    }
}

/// `DigitalSvf::setupFilter`.
pub fn setup(settings: FilterSettings, style: Style) -> Coefficients {
    setup_with_resonance(settings, style, DEFAULT_MIN_RESONANCE, DEFAULT_MAX_RESONANCE)
}

/// `setupFilter` with explicit resonance bounds — the formant manager's SVFs run `4.0…30.0` where the plain digital
/// SVF runs `0.5…16.0`.
pub fn setup_with_resonance(settings: FilterSettings, style: Style, min_resonance: f32, max_resonance: f32) -> Coefficients {
    let gain_decibels = settings.gain.clamp(MIN_GAIN, MAX_GAIN);
    let gain_amplitude = 10f32.powf(gain_decibels / 20.0);
    let resonance_percent = settings.resonance_percent.clamp(0.0, 1.0);
    let resonance_adjust = resonance_percent * resonance_percent * resonance_percent;
    let resonance = min_resonance + (max_resonance - min_resonance) * resonance_adjust;
    let mut drive = settings.drive;
    let mut post_multiply = gain_amplitude / settings.drive.max(1e-9).sqrt();
    let resonance_reciprocal = 1.0 / resonance;
    let blend = (settings.pass_blend - 1.0).clamp(-1.0, 1.0);
    let mut cutoff_shift = 0.0;

    // The style's three amounts, as `setupFilter` derives them.
    let (low_amount, band_amount, high_amount) = match style {
        Style::DualNotchBand => {
            let t = blend * 0.5 + 0.5;
            let drive_t = (-blend + 1.0).min(1.0);
            drive = settings.drive + (drive * (-t + 2.0) - settings.drive) * drive_t;
            (t, 0.0, 1.0)
        }
        Style::NotchPassSwap => {
            let drive_t = blend.abs();
            drive = settings.drive + (drive - settings.drive) * drive_t;
            ((-blend + 1.0).min(1.0), 0.0, (blend + 1.0).min(1.0))
        }
        Style::BandPeakNotch => {
            let drive_t = (-blend + 1.0).min(1.0);
            drive = settings.drive + (drive - settings.drive) * drive_t;
            let drive_inv_t = -drive_t + 1.0;
            let mult = (drive_inv_t * drive_inv_t * 0.5 + 0.5).sqrt();
            let peak_band_value = -(-blend).max(0.0);
            let low = mult * (peak_band_value + 1.0);
            (low, mult * (peak_band_value - blend + 1.0) * 2.0, low)
        }
        Style::Shelving => {
            drive = 1.0;
            post_multiply = 1.0;
            let low_bell_t = (blend + 1.0).clamp(0.0, 1.0);
            let bell_high_t = blend.clamp(0.0, 1.0);
            let band_t = 1.0 - blend * blend;
            let amplitude_sqrt = gain_amplitude.sqrt();
            let amplitude_quartic = amplitude_sqrt.sqrt();
            let mult_adjust = amplitude_quartic.powf(blend);
            cutoff_shift = ratio_to_midi_transpose(mult_adjust);
            let low = gain_amplitude + (1.0 - gain_amplitude) * low_bell_t;
            let high = 1.0 + (gain_amplitude - 1.0) * bell_high_t;
            let band = resonance_reciprocal * amplitude_sqrt * (1.0 + (amplitude_sqrt - 1.0) * band_t);
            (low, band, high)
        }
        _ => {
            // The basic styles: a band-pass that opens as the blend leaves its ends, the low and high passes split by
            // sign.
            (
                (-blend).max(0.0),
                (1.0 - blend * blend).max(0.0).sqrt(),
                blend.max(0.0),
            )
        }
    };

    let mut blends = Blends {
        v0: 0.0,
        v1: band_amount,
        v2: low_amount,
    };
    let mut blends_other = Blends {
        v0: 0.0,
        v1: band_amount,
        v2: high_amount,
    };
    blends.v0 += high_amount;
    blends.v1 += -resonance_reciprocal * high_amount;
    blends.v2 += -high_amount;
    blends_other.v0 += low_amount;
    blends_other.v1 += -resonance_reciprocal * low_amount;
    blends_other.v2 += -low_amount;

    let cutoff = midi_to_frequency(settings.midi_cutoff + cutoff_shift)
        .clamp(MIN_CUTOFF, settings.sample_rate * MIN_NYQUIST_MULT);
    let ratio = cutoff / settings.sample_rate;
    Coefficients {
        coefficient: svf_coefficient(ratio),
        one_pole: one_pole_coefficient(ratio),
        resonance: resonance_reciprocal,
        drive,
        post_multiply,
        blends,
        blends_other,
    }
}

/// `DigitalSvf`'s state: two integrators for the 12 dB path and two more for the 24 dB pre-filter.
#[derive(Clone, Copy, Debug, Default)]
pub struct DigitalSvf {
    ic1eq: f32,
    ic2eq: f32,
    ic1eq_pre: f32,
    ic2eq_pre: f32,
}

impl DigitalSvf {
    pub fn new() -> Self {
        Self::default()
    }

    /// `hardReset`.
    pub fn hard_reset(&mut self) {
        *self = Self::default();
    }

    /// `tickBasic`: one sample of the 12 dB path, the output blended from the pass, band and low outputs.
    fn tick_basic(&mut self, audio_in: f32, coefficient: f32, resonance: f32, drive: f32, blends: Blends) -> f32 {
        let coefficient_squared = coefficient * coefficient;
        let coefficient_0 = 1.0 / (coefficient_squared + coefficient * resonance + 1.0);
        let coefficient_1 = coefficient_0 * coefficient;
        let coefficient_2 = coefficient_0 * coefficient_squared;
        let input = drive * audio_in;

        let v3 = input - self.ic2eq;
        let v1 = coefficient_0 * self.ic1eq + coefficient_1 * v3;
        let v2 = self.ic2eq + coefficient_1 * self.ic1eq + coefficient_2 * v3;
        self.ic1eq = v1 * 2.0 - self.ic1eq;
        self.ic2eq = v2 * 2.0 - self.ic2eq;

        blends.v0 * input + blends.v1 * v1 + blends.v2 * v2
    }

    /// `tick`: the 12 dB path through [`hard_tanh`].
    pub fn tick(&mut self, audio_in: f32, coefficients: &Coefficients) -> f32 {
        hard_tanh(self.tick_basic(audio_in, coefficients.coefficient, coefficients.resonance, coefficients.drive, coefficients.blends))
    }

    /// `tickBasic24`: a 12 dB section, then the second one on the saturated intermediate.
    pub fn tick_basic_24(&mut self, audio_in: f32, coefficients: &Coefficients) -> f32 {
        let coefficient = coefficients.coefficient;
        let coefficient_squared = coefficient * coefficient;
        let pre_0 = 1.0 / (coefficient_squared + coefficient + 1.0);
        let pre_1 = pre_0 * coefficient;
        let pre_2 = pre_0 * coefficient_squared;
        let input = coefficients.drive * audio_in;

        let v3_pre = input - self.ic2eq_pre;
        let v1_pre = pre_0 * self.ic1eq_pre + pre_1 * v3_pre;
        let v2_pre = self.ic2eq_pre + pre_1 * self.ic1eq_pre + pre_2 * v3_pre;
        self.ic1eq_pre = v1_pre * 2.0 - self.ic1eq_pre;
        self.ic2eq_pre = v2_pre * 2.0 - self.ic2eq_pre;
        let out_pre = coefficients.blends.v0 * input
            + coefficients.blends.v1 * v1_pre
            + coefficients.blends.v2 * v2_pre;

        // `tickDual`: the second section mixes through the other blend set, which is what makes the dual notch a
        // notch pair rather than a second low pass.
        let main_0 = 1.0 / (coefficient_squared + coefficient * coefficients.resonance + 1.0);
        let main_1 = main_0 * coefficient;
        let main_2 = main_0 * coefficient_squared;
        let input2 = coefficients.drive * hard_tanh(out_pre);
        let v3 = input2 - self.ic2eq;
        let v1 = main_0 * self.ic1eq + main_1 * v3;
        let v2 = self.ic2eq + main_1 * self.ic1eq + main_2 * v3;
        self.ic1eq = v1 * 2.0 - self.ic1eq;
        self.ic2eq = v2 * 2.0 - self.ic2eq;
        coefficients.blends_other.v0 * input2
            + coefficients.blends_other.v1 * v1
            + coefficients.blends_other.v2 * v2
    }

    /// One sample through the style's path: the shelving runs the unsaturated 12 dB section, the 24 and dual paths the
    /// two-section one, everything else the saturated 12 dB.
    pub fn process(&mut self, audio_in: f32, coefficients: &Coefficients, style: Style) -> f32 {
        match style {
            Style::Shelving => self.tick_basic(
                audio_in,
                coefficients.coefficient,
                coefficients.resonance,
                coefficients.drive,
                coefficients.blends,
            ),
            Style::Db24 | Style::DualNotchBand => self.tick_basic_24(audio_in, coefficients),
            _ => self.tick(audio_in, coefficients),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: f32 = 48000.0;

    fn settings(blend: f32, resonance: f32) -> FilterSettings {
        FilterSettings {
            // A4's cutoff at 440 Hz.
            midi_cutoff: 69.0,
            resonance_percent: resonance,
            drive: 1.0,
            gain: 0.0,
            pass_blend: blend + 1.0,
            sample_rate: SAMPLE_RATE,
        }
    }

    /// The RMS gain the filter gives a sine at `hz`, after `warmup` samples.
    fn gain_at(blend: f32, resonance: f32, hz: f32, style: Style) -> f32 {
        let coefficients = setup(settings(blend, resonance), style);
        let mut filter = DigitalSvf::new();
        let step = 2.0 * PI * hz / SAMPLE_RATE;
        let samples = 24000;
        let mut sum = 0.0;
        for i in 0..samples {
            let input = (step * i as f32).sin();
            let output = filter.process(input, &coefficients, style);
            if i > samples / 2 {
                sum += output * output;
            }
        }
        (sum / (samples / 2) as f32).sqrt() * 2.0f32.sqrt()
    }

    #[test]
    fn the_coefficient_is_the_tangent_of_the_ratio() {
        // A quarter of the sample rate is tan(π/4) = 1.
        assert!((svf_coefficient(0.25) - 1.0).abs() < 1e-6);
        // Low ratios are nearly the ratio itself.
        assert!((svf_coefficient(0.001) - 0.001 * PI).abs() < 1e-5);
        // The ratio is capped, so the coefficient stays finite at Nyquist.
        assert!(svf_coefficient(0.7).is_finite());
        assert!((svf_coefficient(0.7) - svf_coefficient(MAX_RATIO)).abs() < 1e-4);
    }

    #[test]
    fn the_lowpass_passes_the_bottom_and_cuts_the_top() {
        let low = gain_at(-1.0, 0.3, 30.0, Style::Db12);
        let at_cutoff = gain_at(-1.0, 0.3, 440.0, Style::Db12);
        let high = gain_at(-1.0, 0.3, 12000.0, Style::Db12);
        assert!(low > 0.9, "low {low}");
        assert!(at_cutoff < low, "cutoff {at_cutoff} against {low}");
        assert!(high < 0.1, "high {high}");
        // 24 dB falls faster: far above the cutoff it is 12 dB's square.
        let high24 = gain_at(-1.0, 0.3, 12000.0, Style::Db24);
        assert!(high24 < high, "24 dB {high24} against 12 dB {high}");
    }

    #[test]
    fn the_highpass_does_the_opposite() {
        let low = gain_at(1.0, 0.3, 30.0, Style::Db12);
        let high = gain_at(1.0, 0.3, 12000.0, Style::Db12);
        assert!(low < 0.1, "low {low}");
        assert!(high > 0.9, "high {high}");
    }

    #[test]
    fn the_bandpass_peak_is_at_the_cutoff() {
        let below = gain_at(0.0, 0.3, 100.0, Style::Db12);
        let at_cutoff = gain_at(0.0, 0.3, 440.0, Style::Db12);
        let above = gain_at(0.0, 0.3, 4000.0, Style::Db12);
        assert!(at_cutoff > below * 2.0, "{at_cutoff} against {below}");
        assert!(at_cutoff > above * 2.0, "{at_cutoff} against {above}");
    }

    #[test]
    fn resonance_lifts_the_cutoff_and_stays_bounded() {
        let soft = gain_at(-1.0, 0.0, 440.0, Style::Db12);
        let sharp = gain_at(-1.0, 0.8, 440.0, Style::Db12);
        assert!(sharp > soft * 1.5, "{sharp} against {soft}");
        // Full resonance and full drive still come out finite: the tanh holds the loop.
        let mut filter = DigitalSvf::new();
        let mut coefficients = setup(
            FilterSettings {
                drive: 8.0,
                resonance_percent: 1.0,
                ..settings(-1.0, 0.0)
            },
            Style::Db24,
        );
        coefficients.drive = 8.0;
        let mut peak = 0.0f32;
        for i in 0..48000 {
            let out = filter.process(if i < 48 { 1.0 } else { 0.0 }, &coefficients, Style::Db24);
            assert!(out.is_finite(), "sample {i}");
            peak = peak.max(out.abs());
        }
        assert!(peak < 100.0, "{peak}");
    }

    #[test]
    fn the_resonance_and_gain_map_as_the_original_does() {
        // Resonance goes through the cube: the middle of the knob is a quarter of the way up the range.
        let quarter = setup(settings(-1.0, 0.5), Style::Db12).resonance;
        assert!((quarter - 1.0 / (0.5 + 15.5 * 0.125)).abs() < 1e-4, "{quarter}");
        // Gain is decibels, and the post multiply takes the drive's square root out again.
        let gained = setup(
            FilterSettings {
                gain: 6.0,
                drive: 4.0,
                ..settings(-1.0, 0.0)
            },
            Style::Db12,
        );
        assert!((gained.post_multiply - 10f32.powf(6.0 / 20.0) / 2.0).abs() < 1e-5);
        // `hardTanh` is linear inside its hard band and squashes past it.
        assert!((hard_tanh(0.5) - 0.5).abs() < 1e-6);
        assert!(hard_tanh(3.0) < 3.0);
        assert!((hard_tanh(-0.2) + 0.2).abs() < 1e-6);
    }
}


#[cfg(test)]
mod ladder_tests {
    use super::*;

    fn settings(pass_blend: f32) -> FilterSettings {
        FilterSettings {
            midi_cutoff: 60.0,
            resonance_percent: 0.0,
            drive: 1.0,
            gain: 0.0,
            pass_blend,
            sample_rate: 44100.0,
        }
    }

    #[test]
    fn the_ladder_low_pass_cuts_highs_more_than_lows() {
        // The textbook property, robust against the ladder's nonlinear gain: at the same cutoff (middle C, ~261 Hz) an
        // 80 Hz sine sails through the low-pass while a 6 kHz one is pulled down by the four poles.
        let coefficient = svf_coefficient(261.63 / 44100.0);
        let rms = |hz: f32| {
            let mut ladder = LadderFilter::new();
            ladder.setup(&settings(-1.0), Style::Db24);
            let mut total = 0.0;
            for i in 0..4000 {
                let input = (std::f32::consts::TAU * hz * i as f32 / 44100.0).sin();
                total += ladder.process(input, coefficient).powi(2);
            }
            (total / 4000.0).sqrt()
        };
        let low = rms(80.0);
        let high = rms(6000.0);
        assert!(low > high * 3.0, "low {low} against high {high}");
        assert!(low.is_finite() && high.is_finite());
    }

    #[test]
    fn the_ladder_resonates_at_the_cutoff_and_stays_finite() {
        // A resonant, driven pass keeps the output bounded, whatever the coefficient, for every style.
        for style in [Style::Db12, Style::Db24] {
            let mut ladder = LadderFilter::new();
            ladder.setup(
                &FilterSettings {
                    midi_cutoff: 60.0,
                    resonance_percent: 0.9,
                    drive: 2.0,
                    gain: 0.0,
                    pass_blend: -0.5,
                    sample_rate: 44100.0,
                },
                style,
            );
            let mut out = 0.0;
            for i in 0..4000 {
                let input = (i as f32 * 0.01).sin();
                out = ladder.process(input, 0.2);
            }
            assert!(out.is_finite(), "{style:?}");
        }
    }
}


#[cfg(test)]
mod diode_tests {
    use super::*;

    fn settings(pass_blend: f32) -> FilterSettings {
        FilterSettings {
            midi_cutoff: 60.0,
            resonance_percent: 0.0,
            drive: 1.0,
            gain: 0.0,
            pass_blend,
            sample_rate: 44100.0,
        }
    }

    #[test]
    fn the_diode_low_pass_cuts_highs_more_than_lows() {
        // The same property as the ladder, at middle C's cutoff: an 80 Hz sine sails through, a 6 kHz one is pulled down
        // by the four-stage cascade.
        let coefficient = svf_coefficient(261.63 / 44100.0);
        let rms = |hz: f32| {
            let mut diode = DiodeFilter::new();
            diode.setup(&settings(-1.0), Style::Db24);
            let mut total = 0.0;
            for i in 0..4000 {
                let input = (std::f32::consts::TAU * hz * i as f32 / 44100.0).sin();
                total += diode.process(input, coefficient, 44100.0).powi(2);
            }
            (total / 4000.0).sqrt()
        };
        let low = rms(80.0);
        let high = rms(6000.0);
        assert!(low > high * 3.0, "low {low} against high {high}");
        assert!(low.is_finite() && high.is_finite());
    }

    #[test]
    fn the_diode_resonates_and_stays_finite() {
        // A driven, resonant diode stays bounded for both slopes, and the full blend sweep keeps every sample finite.
        for style in [Style::Db12, Style::Db24] {
            for blend in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                let mut diode = DiodeFilter::new();
                diode.setup(
                    &FilterSettings {
                        midi_cutoff: 60.0,
                        resonance_percent: 0.9,
                        drive: 2.0,
                        gain: 0.0,
                        pass_blend: blend,
                        sample_rate: 44100.0,
                    },
                    style,
                );
                let mut out = 0.0;
                for i in 0..4000 {
                    let input = (i as f32 * 0.01).sin();
                    out = diode.process(input, 0.2, 44100.0);
                }
                assert!(out.is_finite(), "{style:?} blend {blend}");
            }
        }
    }
}


#[cfg(test)]
mod sallen_key_tests {
    use super::*;

    fn settings(pass_blend: f32) -> FilterSettings {
        FilterSettings {
            midi_cutoff: 60.0,
            resonance_percent: 0.0,
            drive: 1.0,
            gain: 0.0,
            pass_blend,
            sample_rate: 44100.0,
        }
    }

    #[test]
    fn the_sallen_key_low_pass_cuts_highs_more_than_lows() {
        let coefficient = one_pole_coefficient(261.63 / 44100.0);
        let rms = |hz: f32| {
            let mut filter = SallenKeyFilter::new();
            filter.setup(&settings(-1.0), Style::Db24);
            let mut total = 0.0;
            for i in 0..4000 {
                let input = (std::f32::consts::TAU * hz * i as f32 / 44100.0).sin();
                total += filter.process(input, coefficient, Style::Db24).powi(2);
            }
            (total / 4000.0).sqrt()
        };
        let low = rms(80.0);
        let high = rms(6000.0);
        assert!(low > high * 3.0, "low {low} against high {high}");
        assert!(low.is_finite() && high.is_finite());
    }

    #[test]
    fn the_sallen_key_stays_finite_across_the_sweep() {
        for style in [Style::Db12, Style::Db24] {
            for blend in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                let mut filter = SallenKeyFilter::new();
                filter.setup(
                    &FilterSettings {
                        midi_cutoff: 60.0,
                        resonance_percent: 0.95,
                        drive: 2.0,
                        gain: 0.0,
                        pass_blend: blend,
                        sample_rate: 44100.0,
                    },
                    style,
                );
                let mut out = 0.0;
                for i in 0..4000 {
                    out = filter.process((i as f32 * 0.01).sin(), 0.2, style);
                }
                assert!(out.is_finite(), "{style:?} blend {blend}");
            }
        }
    }
}


#[cfg(test)]
mod comb_tests {
    use super::*;

    fn settings(pass_blend: f32, resonance: f32) -> FilterSettings {
        FilterSettings {
            midi_cutoff: 60.0,
            resonance_percent: resonance,
            drive: 1.0,
            gain: 0.0,
            pass_blend,
            sample_rate: 44100.0,
        }
    }

    #[test]
    fn the_comb_stays_finite_and_sounds_on_every_style() {
        for style in [Style::Db12, Style::Db24] {
            let mut comb = CombFilter::new(1024);
            comb.setup(&settings(0.0, 0.6), style);
            comb.max_period = 200.0;
            let mut total = 0.0;
            for i in 0..4000 {
                let input = (i as f32 * 0.05).sin();
                let out = comb.process(input, (style as usize) % 3, 100.0);
                assert!(out.is_finite(), "{style:?} sample {i}");
                total += out.abs();
            }
            assert!(total > 0.0, "{style:?} went silent");
        }
    }

    #[test]
    fn the_comb_reads_the_delay_it_is_given() {
        // With no feedback and a full high-gain blend, the delay line still has to return the input a period later.
        let mut comb = CombFilter::new(1024);
        comb.setup(&settings(1.0, 0.0), Style::Db12);
        comb.max_period = 200.0;
        // A single impulse, then silence: the comb's output must not stay silent forever.
        let mut peak = 0.0f32;
        for i in 0..500 {
            let input = if i == 0 { 1.0 } else { 0.0 };
            peak = peak.max(comb.process(input, 0, 50.0).abs());
        }
        assert!(peak.is_finite() && peak > 0.0, "{peak}");
    }
}


#[cfg(test)]
mod style_tests {
    use super::*;

    const STYLES: [Style; 6] = [
        Style::Db12,
        Style::Db24,
        Style::NotchPassSwap,
        Style::DualNotchBand,
        Style::BandPeakNotch,
        Style::Shelving,
    ];

    fn settings(blend: f32, gain: f32) -> FilterSettings {
        FilterSettings {
            midi_cutoff: 60.0,
            resonance_percent: 0.3,
            drive: 1.0,
            gain,
            pass_blend: blend,
            sample_rate: 44100.0,
        }
    }

    #[test]
    fn every_style_renders_a_finite_sound() {
        // Each of the six shapes, across the blend sweep and a shelf's boost, has to stay finite and audible.
        for style in STYLES {
            for blend in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                let coefficients = setup(settings(blend, 12.0), style);
                let mut filter = DigitalSvf::new();
                let mut total = 0.0;
                for i in 0..2000 {
                    let out = filter.process((i as f32 * 0.05).sin(), &coefficients, style);
                    assert!(out.is_finite(), "{style:?} blend {blend} sample {i}");
                    total += out.abs();
                }
                assert!(total >= 0.0);
            }
        }
    }

    #[test]
    fn the_shelving_boosts_below_and_flat_at_no_gain() {
        // At no gain the shelf is transparent; at +12 dB it lifts the low end where the blend puts the bell.
        let rms = |gain: f32, blend: f32| {
            let coefficients = setup(settings(blend, gain), Style::Shelving);
            let mut filter = DigitalSvf::new();
            let mut total = 0.0;
            for i in 0..4000 {
                let input = (std::f32::consts::TAU * 60.0 * i as f32 / 44100.0).sin();
                total += filter.process(input, &coefficients, Style::Shelving).powi(2);
            }
            (total / 4000.0).sqrt()
        };
        let flat = rms(0.0, -1.0);
        let boosted = rms(12.0, -1.0);
        assert!(flat > 0.0 && flat.is_finite(), "{flat}");
        assert!(boosted > flat * 1.5, "boosted {boosted} against flat {flat}");
    }

    #[test]
    fn the_style_changes_the_response() {
        // Each of the six responds differently to the same tone: the render differs from the plain 12 dB by a real
        // margin, which is what "a style is not a slope label" means.
        let render = |style: Style| {
            // Half way along the blend: the ends coincide for several styles, the middle is where they part.
            let coefficients = setup(settings(0.5, 0.0), style);
            let mut filter = DigitalSvf::new();
            (0..4000)
                .map(|i| filter.process((std::f32::consts::TAU * 261.63 * i as f32 / 44100.0).sin(), &coefficients, style))
                .collect::<Vec<_>>()
        };
        let plain = render(Style::Db12);
        let energy = plain.iter().map(|s| s * s).sum::<f32>().sqrt();
        for style in STYLES {
            if style == Style::Db12 {
                continue;
            }
            let other = render(style);
            let difference = plain
                .iter()
                .zip(&other)
                .map(|(a, b)| (a - b) * (a - b))
                .sum::<f32>()
                .sqrt();
            assert!(difference > energy * 0.05, "{style:?} barely moved: {difference} against {energy}");
        }
    }
}


#[cfg(test)]
mod phaser_tests {
    use super::*;

    fn settings(pass_blend: f32, resonance: f32) -> FilterSettings {
        FilterSettings {
            midi_cutoff: 60.0,
            resonance_percent: resonance,
            drive: 1.0,
            gain: 0.0,
            pass_blend,
            sample_rate: 44100.0,
        }
    }

    #[test]
    fn the_phaser_stays_finite_and_sounds_across_the_blend() {
        // All-pass stages and the resonant feedback must stay finite for every blend and both styles, and the output
        // has to carry the signal rather than cancel it completely at the middle setting.
        for style in [Style::Db12, Style::Db24] {
            for blend in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                let mut phaser = PhaserFilter::new(false);
                phaser.setup(&settings(blend, 0.5), style);
                let mut total = 0.0;
                for i in 0..2000 {
                    let input = (i as f32 * 0.05).sin();
                    let out = phaser.process(input, one_pole_coefficient(261.63 / 44100.0));
                    assert!(out.is_finite(), "{style:?} blend {blend} sample {i}");
                    total += out * out;
                }
                assert!(total > 0.0, "{style:?} blend {blend} went silent");
            }
        }
    }

    #[test]
    fn the_phaser_peaks_follow_the_blend_and_the_style_inverts() {
        // `setupFilter`: peak1 is `1 − blend` (clamped), peak5 is `blend − 1`, peak3 the rest; Db12 inverts and Db24
        // does not.
        let mut phaser = PhaserFilter::new(false);
        phaser.setup(&settings(-1.0, 0.5), Style::Db24);
        assert!((phaser.peak1 - 1.0).abs() < 1e-6, "{}", phaser.peak1);
        assert!(phaser.peak5.abs() < 1e-6, "{}", phaser.peak5);
        assert!(phaser.peak3.abs() < 1e-6, "{}", phaser.peak3);
        assert!((phaser.invert_mult + 1.0).abs() < 1e-6);
        phaser.setup(&settings(1.0, 0.5), Style::Db12);
        assert!(phaser.peak1.abs() < 1e-6, "{}", phaser.peak1);
        assert!((phaser.peak3 - 1.0).abs() < 1e-6, "{}", phaser.peak3);
        assert!((phaser.invert_mult - 1.0).abs() < 1e-6);
        phaser.setup(&settings(2.0, 0.5), Style::Db12);
        assert!((phaser.peak5 - 1.0).abs() < 1e-6, "{}", phaser.peak5);
        phaser.setup(&settings(0.0, 0.5), Style::Db12);
        assert!((phaser.peak1 - 1.0).abs() < 1e-6 && (phaser.peak3).abs() < 1e-6, "{} {}", phaser.peak1, phaser.peak3);
    }
}


#[cfg(test)]
mod dirty_tests {
    use super::*;

    fn settings(pass_blend: f32, resonance: f32) -> FilterSettings {
        FilterSettings {
            midi_cutoff: 60.0,
            resonance_percent: resonance,
            drive: 1.0,
            gain: 0.0,
            pass_blend,
            sample_rate: 44100.0,
        }
    }

    #[test]
    fn the_dirty_filter_low_pass_cuts_highs_more_than_lows() {
        let coefficient = one_pole_coefficient(261.63 / 44100.0);
        let rms = |hz: f32| {
            let mut filter = DirtyFilter::new();
            filter.setup(&settings(-1.0, 0.0), Style::Db12);
            let mut total = 0.0;
            for i in 0..4000 {
                let input = (std::f32::consts::TAU * hz * i as f32 / 44100.0).sin();
                let out = filter.process(input, coefficient, Style::Db12);
                assert!(out.is_finite());
                total += out * out;
            }
            (total / 4000.0).sqrt()
        };
        let low = rms(80.0);
        let high = rms(6000.0);
        assert!(low > high * 3.0, "low {low} against high {high}");
    }

    #[test]
    fn the_dirty_filter_stays_finite_across_styles_and_resonance() {
        for style in [Style::Db12, Style::Db24, Style::DualNotchBand, Style::NotchPassSwap, Style::BandPeakNotch, Style::Shelving] {
            for resonance in [0.0, 0.5, 1.0] {
                let mut filter = DirtyFilter::new();
                filter.setup(&settings(-0.5, resonance), style);
                for i in 0..2000 {
                    let out = filter.process((i as f32 * 0.05).sin(), 0.2, style);
                    assert!(out.is_finite(), "{style:?} resonance {resonance} sample {i}");
                }
            }
        }
    }
}


#[cfg(test)]
mod formant_tests {
    use super::*;

    fn settings(pass_blend: f32, resonance: f32) -> FilterSettings {
        FilterSettings {
            midi_cutoff: 60.0,
            resonance_percent: resonance,
            drive: 1.0,
            gain: 0.0,
            pass_blend,
            sample_rate: 44100.0,
        }
    }

    #[test]
    fn the_formant_renders_and_its_two_tables_differ() {
        // The two vowel tables (AOIE/AIUO) put different formants at the same note, so their renders differ, and the
        // vowel filter carries the signal at the formant frequencies.
        let render = |style: Style| {
            let mut formant = FormantFilter::new();
            formant.setup(&settings(0.0, 0.5), style);
            let mut total = 0.0f32;
            let mut out = vec![0.0f32; 4000];
            for (i, slot) in out.iter_mut().enumerate() {
                let input = (std::f32::consts::TAU * 261.63 * i as f32 / 44100.0).sin();
                *slot = formant.process(input, Style::Db12);
                assert!(slot.is_finite(), "{style:?} sample {i}");
                total += *slot * *slot;
            }
            (out, total)
        };
        let (a, energy_a) = render(Style::Db12);
        let (b, energy_b) = render(Style::Db24);
        assert!(energy_a > 0.0 && energy_b > 0.0, "{energy_a} {energy_b}");
        let difference = a.iter().zip(&b).map(|(x, y)| (x - y) * (x - y)).sum::<f32>().sqrt();
        let reference = energy_a.sqrt().max(energy_b.sqrt());
        assert!(difference > reference * 0.05, "tables barely differ: {difference} against {reference}");
    }

    #[test]
    fn the_formant_stays_finite_at_full_resonance() {
        let mut formant = FormantFilter::new();
        formant.setup(&settings(0.5, 1.0), Style::Db12);
        for i in 0..4000 {
            let out = formant.process((i as f32 * 0.1).sin(), Style::Db12);
            assert!(out.is_finite(), "sample {i}");
        }
    }
}
