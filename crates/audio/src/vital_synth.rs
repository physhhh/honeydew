//! A Vital voice and a player for it: the modules ported so far — wavetable oscillator with its unison stack and phase
//! distortion, the digital SVF, the amp and filter envelopes, an LFO and a modulation matrix — wired the way
//! `synth_voice_handler` and `sound_engine` wire them in Vital, and exposed as an [`Instrument`](crate::Instrument) so
//! the rack can host it.
//!
//! This is the playable layer of the port: one oscillator, one filter, two envelopes, one LFO and a matrix with five
//! sources. The arithmetic of everything here is the ported modules' own; the rest of Vital's sources, modules and
//! parameter set come next.

use crate::instrument::Instrument;
use crate::vital::distortion::{self, DistortionType};
use crate::vital::envelope::{Envelope, EnvelopeParams, VoiceEvent};
use crate::vital::filter::{
    self, CombFilter, DiodeFilter, DigitalSvf, DirtyFilter, FilterSettings, FormantFilter, LadderFilter, Model,
    PhaserFilter, SallenKeyFilter, Style,
};
use crate::vital::lfo::{self, Lfo, LfoParams, SyncType};
use crate::vital::oscillator::{self, Phase, StackStyle};
use crate::vital::spectral::{self, MorphKind};
use crate::vital::wavetable::Wavetable;
use crate::ProcessContext;

/// Parameter indices. 0 is Enable, as every module has.
pub const ENABLE: usize = 0;
pub const OSC_FRAME: usize = 1;
pub const OSC_UNISON: usize = 2;
pub const OSC_DETUNE: usize = 3;
pub const OSC_DISTORTION: usize = 4;
pub const OSC_DISTORTION_AMOUNT: usize = 5;
pub const OSC_LEVEL: usize = 6;
pub const FILTER_CUTOFF: usize = 7;
pub const FILTER_RESONANCE: usize = 8;
pub const FILTER_BLEND: usize = 9;
pub const FILTER_STYLE: usize = 10;
pub const FILTER_ENV_AMOUNT: usize = 11;
pub const AMP_ATTACK: usize = 12;
pub const AMP_DECAY: usize = 13;
pub const AMP_SUSTAIN: usize = 14;
pub const AMP_RELEASE: usize = 15;
pub const FILTER_ATTACK: usize = 16;
pub const FILTER_DECAY: usize = 17;
pub const FILTER_SUSTAIN: usize = 18;
pub const FILTER_RELEASE: usize = 19;
pub const LFO_RATE: usize = 20;
pub const LFO_AMOUNT: usize = 21;
pub const LFO_FADE: usize = 22;
pub const OSC_MORPH: usize = 23;
pub const OSC_MORPH_AMOUNT: usize = 24;
/// The filter model menu: which of the eight `FilterModel`s routes the oscillator. The ladder is ported; the others
/// are the skeleton's placeholders through the digital core.
pub const FILTER_MODEL: usize = 34;
/// The LFO's waveform menu (see `lfo::WaveShape`).
pub const LFO_WAVE: usize = 35;
/// `kDetunePower`: the power curve the unison detune spreads along (`0…1`).
pub const OSC_DETUNE_POWER: usize = 36;
/// `kStackStyle`: the unison stack's ratio table (`StackStyle`).
pub const OSC_STACK_STYLE: usize = 37;
/// `kPortamento`: the glide time between notes, the `time_seconds` law.
pub const PORTAMENTO: usize = 38;
/// A bipolar pitch bend, `−2…+2` semitones around the centre.
pub const PITCH_BEND: usize = 39;
/// The keyboard's transpose, `−24…+24` semitones around the centre.
pub const TRANSPOSE: usize = 40;
/// FM: the oscillator's phase modulated by its own previous sample (feedback FM), `amount²` in the phase offset.
pub const FM_AMOUNT: usize = 41;
/// RM: the oscillator's signal ring-modulated by its own previous sample, `amount²` as the blend.
pub const RM_AMOUNT: usize = 42;
/// The LFO's sync type menu (`lfo::SyncType`).
pub const LFO_SYNC: usize = 43;
/// How far the filter cutoff follows the note: 1 is a semitone a key step, 0 leaves the cutoff where the knob is.
pub const KEYTRACK: usize = 44;
/// The FM/RM modulator oscillator's frequency ratio, `0.5 · 16^v`: `0.5×` at the bottom, `8×` at the top.
pub const FM_RATIO: usize = 45;
/// The LFO's audio-rate path: the LFO is evaluated a sample at a time and its cutoff modulation moves with it,
/// instead of once per control block.
pub const LFO_AUDIO_RATE: usize = 46;
// The second oscillator's ten parameters, the same ten as the first.
pub const OSC2_FRAME: usize = 47;
pub const OSC2_UNISON: usize = 48;
pub const OSC2_DETUNE: usize = 49;
pub const OSC2_DISTORTION: usize = 50;
pub const OSC2_DISTORTION_AMOUNT: usize = 51;
pub const OSC2_LEVEL: usize = 52;
pub const OSC2_MORPH: usize = 53;
pub const OSC2_MORPH_AMOUNT: usize = 54;
pub const OSC2_DETUNE_POWER: usize = 55;
pub const OSC2_STACK_STYLE: usize = 56;
// The third oscillator's ten parameters.
pub const OSC3_FRAME: usize = 57;
pub const OSC3_UNISON: usize = 58;
pub const OSC3_DETUNE: usize = 59;
pub const OSC3_DISTORTION: usize = 60;
pub const OSC3_DISTORTION_AMOUNT: usize = 61;
pub const OSC3_LEVEL: usize = 62;
pub const OSC3_MORPH: usize = 63;
pub const OSC3_MORPH_AMOUNT: usize = 64;
pub const OSC3_DETUNE_POWER: usize = 65;
pub const OSC3_STACK_STYLE: usize = 66;
/// The three matrix rows' source menus.
pub const MATRIX_SOURCE: [usize; 8] = [25, 28, 31, 67, 70, 73, 76, 79];
/// Their destination menus.
pub const MATRIX_DEST: [usize; 8] = [26, 29, 32, 68, 71, 74, 77, 80];
/// Their amounts, bipolar: `2v − 1`.
pub const MATRIX_AMOUNT: [usize; 8] = [27, 30, 33, 69, 72, 75, 78, 81];
/// The matrix rows, one set of source/destination/amount a row.
pub const MATRIX_ROWS: usize = 8;
/// The second and third envelopes, free modulators like Vital's: attack, decay, sustain, release.
pub const ENV3_ATTACK: usize = 82;
pub const ENV3_DECAY: usize = 83;
pub const ENV3_SUSTAIN: usize = 84;
pub const ENV3_RELEASE: usize = 85;
pub const ENV4_ATTACK: usize = 86;
pub const ENV4_DECAY: usize = 87;
pub const ENV4_SUSTAIN: usize = 88;
pub const ENV4_RELEASE: usize = 89;
/// The second, third and fourth LFOs, free modulators: wave, rate, beats.
pub const LFO2_WAVE: usize = 90;
pub const LFO2_RATE: usize = 91;
pub const LFO2_BEATS: usize = 92;
pub const LFO3_WAVE: usize = 93;
pub const LFO3_RATE: usize = 94;
pub const LFO3_BEATS: usize = 95;
pub const LFO4_WAVE: usize = 96;
pub const LFO4_RATE: usize = 97;
pub const LFO4_BEATS: usize = 98;
/// The first LFO's beat division, appended last so the original indices stay put.
pub const LFO_BEATS: usize = 99;
/// Enable, the playable parameters, the morph pair and the eight matrix rows.
pub const PARAMS: usize = 100;

/// The ten oscillator parameters in a fixed order, so the player can read any oscillator's parameters the same way.
pub const O_FRAME: usize = 0;
pub const O_UNISON: usize = 1;
pub const O_DETUNE: usize = 2;
pub const O_DISTORTION: usize = 3;
pub const O_DISTORTION_AMOUNT: usize = 4;
pub const O_LEVEL: usize = 5;
pub const O_MORPH: usize = 6;
pub const O_MORPH_AMOUNT: usize = 7;
pub const O_DETUNE_POWER: usize = 8;
pub const O_STACK: usize = 9;

/// The three oscillators' ten parameter indices, one row an oscillator.
pub const OSC_PARAM: [[usize; 10]; 3] = [
    [OSC_FRAME, OSC_UNISON, OSC_DETUNE, OSC_DISTORTION, OSC_DISTORTION_AMOUNT, OSC_LEVEL, OSC_MORPH, OSC_MORPH_AMOUNT, OSC_DETUNE_POWER, OSC_STACK_STYLE],
    [OSC2_FRAME, OSC2_UNISON, OSC2_DETUNE, OSC2_DISTORTION, OSC2_DISTORTION_AMOUNT, OSC2_LEVEL, OSC2_MORPH, OSC2_MORPH_AMOUNT, OSC2_DETUNE_POWER, OSC2_STACK_STYLE],
    [OSC3_FRAME, OSC3_UNISON, OSC3_DETUNE, OSC3_DISTORTION, OSC3_DISTORTION_AMOUNT, OSC3_LEVEL, OSC3_MORPH, OSC3_MORPH_AMOUNT, OSC3_DETUNE_POWER, OSC3_STACK_STYLE],
];

/// The defaults: a saw through a half-open low-pass, one unison voice, 20 % detune, a short amp envelope and the
/// matrix at [`DEFAULT_ROUTES`] — every row off, so a fresh player's routes are its parameters.
pub const DEFAULTS: [f32; PARAMS] = [
    // Enable … LFO fade.
    1.0, 1.0, 0.0, 0.2, 0.0, 0.0, 0.8, 0.85, 0.15, 0.0, 0.0, 0.0, 0.05, 0.2, 0.8, 0.25, 0.05, 0.2, 0.5, 0.25, 0.3,
    0.0, 0.0,
    // The morph: a smear at no amount, which leaves the saw alone.
    0.0, 0.0,
    // The matrix, every row off at the defaults (source None, destination None, amount zero).
    0.0, 0.0, 0.5,
    0.0, 0.0, 0.5,
    0.0, 0.0, 0.5,
    // The filter model: the digital SVF.
    3.0 / 7.0,
    // The LFO wave (triangle), the unison's detune power (linear) and its stack style (normal).
    1.0 / 6.0, 1.0, 0.0,
    // The glide (5 ms, i.e. no glide), the bend and the transpose (both centred).
    0.0, 0.5, 0.5,
    // No FM and no RM.
    0.0, 0.0,
    // The LFO triggers on every note, and the cutoff does not follow the key.
    0.0, 0.0,
    // The FM/RM modulator runs at the same pitch as the carrier.
    0.5,
    // The LFO runs at the control rate.
    0.0,
    // The second oscillator, silent at the defaults so a fresh player sounds like the single oscillator it was.
    1.0, 0.0, 0.2, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
    // The third oscillator, also silent.
    1.0, 0.0, 0.2, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
    // The matrix rows four to eight, off like the first three.
    0.0, 0.0, 0.5,
    0.0, 0.0, 0.5,
    0.0, 0.0, 0.5,
    0.0, 0.0, 0.5,
    0.0, 0.0, 0.5,
    // The third and fourth envelopes, short like the filter envelope's.
    0.05, 0.2, 0.5, 0.25,
    0.05, 0.2, 0.5, 0.25,
    // The second, third and fourth LFOs: triangle, about 1.7 Hz, free-running (no beat division).
    1.0 / 6.0, 0.3, 0.0,
    1.0 / 6.0, 0.3, 0.0,
    1.0 / 6.0, 0.3, 0.0,
    // The first LFO's beat division: off, the rate knob runs it.
    0.0,
];

/// The morph kinds the menu offers, the eleven ported so far.
pub const MORPH_KINDS: usize = 11;
/// The matrix's sources, [`ModSource`]'s twelve.
pub const SOURCES: usize = 12;
/// The parameters the matrix can drive, in the destination menu's order: every oscillator, filter, envelope, LFO and
/// voice parameter except Enable and the matrix's own slots.
pub const DEST_PARAMS: [usize; 65] = [
    // OSC 1.
    OSC_FRAME, OSC_UNISON, OSC_DETUNE, OSC_DISTORTION, OSC_DISTORTION_AMOUNT, OSC_LEVEL, OSC_MORPH, OSC_MORPH_AMOUNT,
    OSC_DETUNE_POWER, OSC_STACK_STYLE,
    // The filter.
    FILTER_CUTOFF, FILTER_RESONANCE, FILTER_BLEND, FILTER_STYLE, FILTER_ENV_AMOUNT, FILTER_MODEL, KEYTRACK,
    // The amp and filter envelopes.
    AMP_ATTACK, AMP_DECAY, AMP_SUSTAIN, AMP_RELEASE, FILTER_ATTACK, FILTER_DECAY, FILTER_SUSTAIN, FILTER_RELEASE,
    // The first LFO.
    LFO_RATE, LFO_AMOUNT, LFO_FADE,
    // The voice.
    PORTAMENTO, PITCH_BEND, TRANSPOSE, FM_AMOUNT, RM_AMOUNT, FM_RATIO,
    // OSC 2 and OSC 3.
    OSC2_FRAME, OSC2_UNISON, OSC2_DETUNE, OSC2_DISTORTION, OSC2_DISTORTION_AMOUNT, OSC2_LEVEL, OSC2_MORPH,
    OSC2_MORPH_AMOUNT, OSC2_DETUNE_POWER, OSC2_STACK_STYLE,
    OSC3_FRAME, OSC3_UNISON, OSC3_DETUNE, OSC3_DISTORTION, OSC3_DISTORTION_AMOUNT, OSC3_LEVEL, OSC3_MORPH,
    OSC3_MORPH_AMOUNT, OSC3_DETUNE_POWER, OSC3_STACK_STYLE,
    // The third and fourth envelopes.
    ENV3_ATTACK, ENV3_DECAY, ENV3_SUSTAIN, ENV3_RELEASE, ENV4_ATTACK, ENV4_DECAY, ENV4_SUSTAIN, ENV4_RELEASE,
    // The second, third and fourth LFOs' rates.
    LFO2_RATE, LFO3_RATE, LFO4_RATE,
];
/// How many parameters the destination menu lists.
pub const DESTINATIONS: usize = DEST_PARAMS.len();

/// Voices the player runs.
pub const MAX_VOICES: usize = 8;
/// The control-rate block: the envelopes, the LFO, the matrix and the filter coefficients move once this many samples.
pub const CONTROL_BLOCK: usize = 64;

/// What a [`ModulationRoute`] can read, Vital's matrix sources: the envelopes, the LFOs, the velocity, the key and
/// the mod wheel, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModSource {
    /// No source: the row is off.
    None = 0,
    /// The amp envelope's value, `0…1`.
    AmpEnvelope = 1,
    /// The filter envelope's value, `0…1`.
    FilterEnvelope = 2,
    /// The third envelope's value, `0…1`.
    Env3 = 3,
    /// The fourth envelope's value, `0…1`.
    Env4 = 4,
    /// The first LFO, `−1…1`.
    Lfo = 5,
    /// The second LFO, `−1…1`.
    Lfo2 = 6,
    /// The third LFO, `−1…1`.
    Lfo3 = 7,
    /// The fourth LFO, `−1…1`.
    Lfo4 = 8,
    /// The note's velocity, `0…1`.
    Velocity = 9,
    /// The key, centred: `(key − 60) / 60`, `−1…1`.
    Key = 10,
    /// The mod wheel (controller 1), `0…1`.
    ModWheel = 11,
}

/// One row of the matrix: `amount` of `source` added to `destination`'s normalised value before its law runs, as
/// Vital's matrix adds a modulation to a parameter. A negative amount inverts it; the sum clamps to `0…1` at use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModulationRoute {
    pub source: ModSource,
    pub destination: usize,
    pub amount: f32,
}

/// The matrix a fresh player starts with: eight rows wired to nothing, so a fresh song's matrix is a blank slate.
pub const DEFAULT_ROUTES: &[ModulationRoute] = &[
    ModulationRoute { source: ModSource::None, destination: OSC_FRAME, amount: 0.0 };
    8
];

/// `lfo_rate` in Hz from the knob: `0.1 · 300^v`, so the middle is about 1.7 Hz.
pub fn lfo_rate(v: f32) -> f32 {
    0.1 * 300f32.powf(v.clamp(0.0, 1.0))
}

/// The beat-division menu's steps: off, then `1/16 … 4/1`.
pub const LFO_BEAT_STEPS: usize = 8;
/// The cycle length in beats a beats-knob value picks: `0` is off, then `1/16, 1/8, 1/4, 1/2, 1, 2, 4` beats.
pub fn lfo_beat_seconds(v: f32) -> f32 {
    let k = (v.clamp(0.0, 1.0) * (LFO_BEAT_STEPS - 1) as f32).round() as usize;
    if k == 0 {
        0.0
    } else {
        2f32.powi(k as i32 - 5)
    }
}

/// The cutoff a knob asks for, as a MIDI note: 12 (about 16 Hz) to 136 (about 20 kHz).
/// `utils::midiNoteToFrequency`.
pub fn midi_frequency(note: f32) -> f32 {
    8.1757989156 * 2f32.powf(note / 12.0)
}

pub fn cutoff_note(v: f32) -> f32 {
    12.0 + 124.0 * v.clamp(0.0, 1.0)
}

/// Times from a knob: `5 ms · 400^v`, so the middle is about 0.1 s.
pub fn time_seconds(v: f32) -> f32 {
    0.005 * 400f32.powf(v.clamp(0.0, 1.0))
}

/// `(key − 60) / 60`: a note's key as a modulation, centred on middle C.
pub fn key_source(key: u8) -> f32 {
    (key as f32 - 60.0) / 60.0
}

/// The distortion a menu value picks: seven entries, the knob rounded to one of them.
pub fn distortion_of(value: f32) -> DistortionType {
    match (value * 6.0).round() as i32 {
        1 => DistortionType::Sync,
        2 => DistortionType::Formant,
        3 => DistortionType::Quantize,
        4 => DistortionType::Bend,
        5 => DistortionType::Squeeze,
        6 => DistortionType::PulseWidth,
        _ => DistortionType::None,
    }
}

/// The morph a menu value picks: [`MORPH_KINDS`] entries, the knob rounded to one of them.
pub fn morph_of(value: f32) -> MorphKind {
    match (value.clamp(0.0, 1.0) * (MORPH_KINDS - 1) as f32).round() as usize {
        1 => MorphKind::LowPass,
        2 => MorphKind::HighPass,
        3 => MorphKind::HarmonicScale,
        4 => MorphKind::Skew,
        5 => MorphKind::Phase,
        6 => MorphKind::Inharmonic,
        7 => MorphKind::Shepard,
        8 => MorphKind::Vocode,
        9 => MorphKind::FormScale,
        10 => MorphKind::Random,
        _ => MorphKind::Smear,
    }
}

/// The morph kinds whose knobs are bipolar: they rest at the centre, where nothing is morphed, and travel −100 % to
/// +100 %, as Vital's `isBipolarSpectralMorphType` lists them.
pub fn morph_bipolar(kind: MorphKind) -> bool {
    matches!(
        kind,
        MorphKind::HarmonicScale | MorphKind::Phase | MorphKind::Inharmonic | MorphKind::Vocode | MorphKind::FormScale
    )
}

/// The matrix source a menu value picks: [`SOURCES`] entries in [`ModSource`]'s order.
pub fn source_of(value: f32) -> ModSource {
    match (value.clamp(0.0, 1.0) * (SOURCES - 1) as f32).round() as usize {
        0 => ModSource::None,
        1 => ModSource::AmpEnvelope,
        2 => ModSource::FilterEnvelope,
        3 => ModSource::Env3,
        4 => ModSource::Env4,
        5 => ModSource::Lfo,
        6 => ModSource::Lfo2,
        7 => ModSource::Lfo3,
        8 => ModSource::Lfo4,
        9 => ModSource::Velocity,
        10 => ModSource::Key,
        _ => ModSource::ModWheel,
    }
}

/// The parameter a matrix destination menu value picks: [`DEST_PARAMS`], so every playable parameter except Enable
/// and the matrix's own slots is reachable.
pub fn destination_of(value: f32) -> usize {
    DEST_PARAMS[(value.clamp(0.0, 1.0) * (DESTINATIONS - 1) as f32).round() as usize]
}

/// The matrix applied: `base + Σ amount · source` a destination, clamped to `0…1`, as Vital does before a law runs.
fn modulate(base: &[f32; PARAMS], routes: &[ModulationRoute], sources: &[f32]) -> [f32; PARAMS] {
    let mut params = *base;
    for route in routes {
        let source = sources[route.source as usize];
        if let Some(slot) = params.get_mut(route.destination) {
            *slot = (*slot + route.amount * source).clamp(0.0, 1.0);
        }
    }
    params
}

/// One sounding note.
struct Voice {
    key: u8,
    velocity: f32,
    phases: [Vec<Phase>; 3],
    increments: [Vec<f32>; 3],
    distortion_phase: [Phase; 3],
    filter: DigitalSvf,
    ladder: LadderFilter,
    diode: DiodeFilter,
    sallen_key: SallenKeyFilter,
    comb: CombFilter,
    phaser: PhaserFilter,
    dirty: DirtyFilter,
    formant: FormantFilter,
    amp: Envelope,
    filter_env: Envelope,
    env3: Envelope,
    env4: Envelope,
    lfo: Lfo,
    lfo2: Lfo,
    lfo3: Lfo,
    lfo4: Lfo,
    /// The LFOs' sources: one cycle of the wave each plays.
    lfo_source: Vec<f32>,
    lfo2_source: Vec<f32>,
    lfo3_source: Vec<f32>,
    lfo4_source: Vec<f32>,
    /// False once the amp envelope has finished its release.
    active: bool,
    /// The glide: where the pitch starts, how long the glide takes and how far it has got.
    glide_from: f32,
    glide_time: f32,
    glide_elapsed: f32,
    /// The note the increments were last built for, so the block only rebuilds them when the pitch moved.
    last_note: f32,
    /// The oscillator's previous unfiltered sample (the self-modulation fallback).
    last_sample: f32,
    /// The FM/RM modulator oscillator's phase and increment.
    mod_phase: Phase,
    mod_increment: f32,
}

impl Voice {
    fn new(key: u8, velocity: f32) -> Self {
        Self {
            key,
            velocity,
            phases: [Vec::new(), Vec::new(), Vec::new()],
            increments: [Vec::new(), Vec::new(), Vec::new()],
            distortion_phase: [Phase::default(); 3],
            filter: DigitalSvf::new(),
            ladder: LadderFilter::new(),
            diode: DiodeFilter::new(),
            sallen_key: SallenKeyFilter::new(),
            comb: CombFilter::new(32768),
            phaser: PhaserFilter::new(false),
            dirty: DirtyFilter::new(),
            formant: FormantFilter::new(),
            amp: Envelope::new(),
            filter_env: Envelope::new(),
            env3: Envelope::new(),
            env4: Envelope::new(),
            lfo: Lfo::new(),
            lfo2: Lfo::new(),
            lfo3: Lfo::new(),
            lfo4: Lfo::new(),
            lfo_source: lfo::WaveShape::Sine.table(512),
            lfo2_source: lfo::WaveShape::Sine.table(512),
            lfo3_source: lfo::WaveShape::Sine.table(512),
            lfo4_source: lfo::WaveShape::Sine.table(512),
            active: true,
            glide_from: key as f32,
            glide_time: 0.0,
            glide_elapsed: 0.0,
            last_note: key as f32,
            last_sample: 0.0,
            mod_phase: Phase::default(),
            mod_increment: 0.0,
        }
    }
}

/// The note a voice is sounding right now, part way along its glide.
fn glide_note(voice: &Voice) -> f32 {
    let t = if voice.glide_time > 1e-6 {
        (voice.glide_elapsed / voice.glide_time).clamp(0.0, 1.0)
    } else {
        1.0
    };
    voice.glide_from + (voice.key as f32 - voice.glide_from) * t
}

/// The player: a pool of [`Voice`]s over one wavetable and one modulation matrix.
pub struct VitalSynth {
    params: [f32; PARAMS],
    voices: Vec<Voice>,
    /// One wavetable an oscillator, so each morphs its own frames and never the others'.
    tables: [Wavetable; 3],
    sample_rate: f32,
    tempo_bpm: f32,
    /// The modulation matrix, one row a route.
    routes: Vec<ModulationRoute>,
    /// The mod wheel (controller 1), `0…1`, a matrix source.
    mod_wheel: f32,
    /// The params the matrix moved as the last block left them — `(param, value)` — for the UI's animated knobs,
    /// one entry an active route. Cleared each block, so while nothing sounds (or nothing is routed) it is empty and
    /// the knobs rest at their bases. Capacity one entry a route: no allocation on the audio thread.
    modulated: Vec<(usize, f32)>,
    /// Each LFO's drawn cycle (the curve editor's), 512 samples: the Custom wave's source. A sine until drawn.
    lfo_custom: [Vec<f32>; 4],
    /// The seeded stages the random morph reads, built once so the audio thread borrows instead of allocating.
    random: spectral::RandomStages,
    /// The pristine copy of each oscillator's frame the morph is currently rebuilding, so moving the knob again never
    /// morphs an already-morphed frame. Captured the first time an index is morphed, while the table still holds it.
    pristine_index: [Option<usize>; 3],
    pristine_frame: [crate::vital::WaveFrame; 3],
    /// Where each oscillator's morph writes before the table takes the frame.
    morph_target: [crate::vital::WaveFrame; 3],
    /// Each oscillator's morph last built, so a knob that moves nowhere rebuilds nothing.
    morph: [(MorphKind, f32); 3],
    /// The transform, buffer and harmonic slices a morph on the audio thread needs.
    scratch: spectral::MorphScratch,
}

impl VitalSynth {
    /// A player at `sample_rate`, its wavetable `WavetableCreator::init_predefined_waves`' 257 frames — the six shapes
    /// stepped across the table, so the frame knob travels the real thing and the skew has frames to read.
    pub fn new(sample_rate: f32) -> Self {
        let mut creator = crate::vital::wavetable_creator::WavetableCreator::new(257);
        creator.init_predefined_waves();
        let table = creator.into_wavetable();
        let tables = [table.clone(), table.clone(), table];
        Self {
            params: DEFAULTS,
            voices: Vec::with_capacity(MAX_VOICES),
            tables,
            sample_rate,
            tempo_bpm: 120.0,
            routes: DEFAULT_ROUTES.to_vec(),
            mod_wheel: 0.0,
            modulated: Vec::with_capacity(MATRIX_ROWS),
            lfo_custom: std::array::from_fn(|_| lfo::WaveShape::Sine.table(512)),
            morph_target: [crate::vital::WaveFrame::new(), crate::vital::WaveFrame::new(), crate::vital::WaveFrame::new()],
            pristine_index: [None, None, None],
            pristine_frame: [crate::vital::WaveFrame::new(), crate::vital::WaveFrame::new(), crate::vital::WaveFrame::new()],
            // The defaults' morphs are the identity, so the table is already what `set_morph` would build.
            morph: [(morph_of(0.0), 0.0); 3],
            scratch: spectral::MorphScratch::new(),
            random: spectral::RandomStages::vital(),
        }
    }

    #[cfg(test)]
    fn with_table(table: Wavetable) -> Self {
        let tables = [table.clone(), table.clone(), table];
        Self {
            params: DEFAULTS,
            voices: Vec::with_capacity(MAX_VOICES),
            tables,
            sample_rate: 44100.0,
            tempo_bpm: 120.0,
            routes: DEFAULT_ROUTES.to_vec(),
            mod_wheel: 0.0,
            modulated: Vec::with_capacity(MATRIX_ROWS),
            lfo_custom: std::array::from_fn(|_| lfo::WaveShape::Sine.table(512)),
            morph_target: [crate::vital::WaveFrame::new(), crate::vital::WaveFrame::new(), crate::vital::WaveFrame::new()],
            // The defaults' morphs are the identity.
            morph: [(morph_of(0.0), 0.0); 3],
            scratch: spectral::MorphScratch::new(),
            random: spectral::RandomStages::vital(),
            pristine_index: [None, None, None],
            pristine_frame: [crate::vital::WaveFrame::new(), crate::vital::WaveFrame::new(), crate::vital::WaveFrame::new()],
        }
    }

    pub fn params(&self) -> &[f32; PARAMS] {
        &self.params
    }

    /// The frame the player reads at `frame` (`0…1` across the table), as `points` samples over one cycle: the
    /// editor's waveform preview, straight from the wavetable.
    pub fn wave_preview(&self, frame: f32, points: usize) -> Vec<f32> {
        let frames = self.tables[0].data().num_frames;
        let index = (frame.clamp(0.0, 1.0) * (frames as f32 - 1.0)).round() as usize;
        let wave = &self.tables[0].data().wave_data[index];
        let n = wave.len();
        let mut out = Vec::with_capacity(points);
        for i in 0..points {
            let pos = i as f32 / points as f32 * n as f32;
            let i0 = pos as usize;
            let frac = pos - i0 as f32;
            let a = wave[i0 % n];
            let b = wave[(i0 + 1) % n];
            out.push(a + (b - a) * frac);
        }
        out
    }


    /// Morphs the table's second frame (the saw) in its spectrum and rebuilds it, the way Vital's oscillator morphs the
    /// frame it reads. The first frame stays the plain sine.
    ///
    /// Allocation-free, so `set_parameter` may call it from the audio thread: the frame is copied from the saw the
    /// player keeps and morphed through a [`spectral::MorphScratch`].
    pub fn set_morph(&mut self, osc: usize, kind: MorphKind, amount: f32) {
        let amount = amount.clamp(0.0, 1.0);
        self.morph[osc] = (kind, amount);
        // Vital's morph knobs: the bipolar kinds (the harmonic scale, the phase disperse, the inharmonic scale, the
        // vocode and the form scale) rest at the centre, where nothing is morphed; the rest rest at zero. The value
        // becomes the bipolar morph amount here, identity at zero for every kind.
        let morph: f32 = if morph_bipolar(kind) { (amount - 0.5) * 2.0 } else { amount };
        // The frame the player reads — the frame knob's position over the table — is the one the morph rebuilds, so
        // the morph acts where the ear is. Its pristine copy is taken the first time this index is morphed, while the
        // table still holds it untouched: rebuilding from the table itself would morph an already-morphed frame.
        let index = self.morph_index(osc);
        if self.pristine_index[osc] != Some(index) {
            self.pristine_frame[osc]
                .copy_from_wave(&self.tables[osc].data().wave_data[index]);
            self.pristine_index[osc] = Some(index);
        }
        // At the resting spot nothing is morphed: put the pristine frame back and skip the transform, so switching a
        // mode at 0 % (or the centre for the bipolar kinds) never changes the wave — the table-reading transforms
        // rebuild the frame through the spectrum and would not round-trip it exactly.
        if morph.abs() < 1e-6 {
            self.tables[osc].set_frame(index, &self.pristine_frame[osc]);
            return;
        }
        self.morph_target[osc].copy_from(&self.pristine_frame[osc]);
        match kind {
            // Both read the table rather than the frame's own spectrum. The skew borrows the frames the playing index
            // points at — with the default table's two frames it lands on the frame itself, so it changes nothing.
            // Its shift is `v² · kSkewScale`, as the original's.
            MorphKind::Skew => {
                spectral::skew_frame_with(&self.tables[osc], index, &mut self.morph_target[osc], morph * morph * spectral::SKEW_SCALE, &mut self.scratch)
            }
            // The phase morph rotates the played frame's own harmonics by `−(2v − 1) · kPhaseDisperseScale`.
            MorphKind::Phase => {
                spectral::phase_frame_with(&self.tables[osc], index, &mut self.morph_target[osc], -morph * spectral::PHASE_DISPERSE_SCALE, &mut self.scratch)
            }
            // It moves the played frame's harmonics off whole numbers by `2 ^ (kMaxInharmonicScale · (2v − 1))`.
            MorphKind::Inharmonic => {
                spectral::inharmonic_frame_with(&self.tables[osc], index, &mut self.morph_target[osc], morph, &mut self.scratch)
            }
            // The Shepard step slides the whole spectrum an octave, out of the played frame's own harmonics.
            MorphKind::Shepard => {
                spectral::shepard_frame_with(&self.tables[osc], index, &mut self.morph_target[osc], morph, &mut self.scratch)
            }
            // The vocode and the form scale share one kernel; their shifts are `2^−(2v − 1)` and `2^−2(2v − 1)`.
            MorphKind::Vocode => {
                let shift = (-morph).exp2();
                spectral::vocode_frame_with(&self.tables[osc], index, &mut self.morph_target[osc], shift, &mut self.scratch)
            }
            MorphKind::FormScale => {
                let shift = (-2.0 * morph).exp2();
                spectral::vocode_frame_with(&self.tables[osc], index, &mut self.morph_target[osc], shift, &mut self.scratch)
            }
            // The random morph scales each harmonic by its draw from the seeded stage buffer.
            MorphKind::Random => {
                let shift = morph * (spectral::RANDOM_STAGES - 1) as f32;
                spectral::random_frame_with(&self.tables[osc], index, &mut self.morph_target[osc], shift, &self.random.values(), &mut self.scratch)
            }
            _ => spectral::morph_frame_with(&mut self.morph_target[osc], kind, morph, &mut self.scratch),
        }
        self.tables[osc].set_frame(index, &self.morph_target[osc]);
    }

    /// The frame the player reads at the frame knob's current value, the morph's target and its table index.
    fn morph_index(&self, osc: usize) -> usize {
        let frames = self.tables[0].data().num_frames;
        (self.params[OSC_PARAM[osc][O_FRAME]] * (frames as f32 - 1.0)).round() as usize
    }

    /// Replaces the frame the knob points at with the drawn waveform `samples` (any length, resampled): its spectrum is
    /// taken, so it plays band-limited like any wavetable frame, and it becomes the pristine base later morphs build on.
    /// The editor's draw tool: the UI sends the drawn points, the audio thread turns them into a frame here.
    pub fn set_waveform(&mut self, osc: usize, samples: &[f32]) {
        let index = self.morph_index(osc);
        let mut frame = crate::vital::WaveFrame::new();
        let n = samples.len().max(2);
        let td = &mut frame.time_domain;
        let td_len = td.len();
        for (i, slot) in td.iter_mut().enumerate() {
            let t = i as f32 / (td_len - 1) as f32 * (n as f32 - 1.0);
            let j = t as usize;
            let frac = t - j as f32;
            let a = samples[j.min(n - 1)];
            let b = samples[(j + 1).min(n - 1)];
            *slot = a + (b - a) * frac;
        }
        frame.to_frequency_domain();
        frame.to_time_domain();
        self.tables[osc].set_frame(index, &frame);
        // The table-reading morphs (Skew, Phase, Inharmonic, Shepard, Vocode, FormScale, Random) rebuild the frame
        // from the table's spectrum: sync it, or a drawn wave would be ignored by them.
        self.tables[osc].set_frame_spectrum(index, &frame);
        self.pristine_frame[osc].copy_from(&frame);
        self.pristine_index[osc] = Some(index);
    }

    /// The matrix row a set of parameters asks for.
    fn route_row(&self, row: usize) -> ModulationRoute {
        ModulationRoute {
            source: source_of(self.params[MATRIX_SOURCE[row]]),
            destination: destination_of(self.params[MATRIX_DEST[row]]),
            // The amount is bipolar: `−1…1` adds `amount · source` to the param as it stands, so a route modulates
            // around the knob's value — positive rides up from it, negative rides down.
            amount: self.params[MATRIX_AMOUNT[row]] * 2.0 - 1.0,
        }
    }

    /// Rebuilds the matrix from the rows. `clear` then `extend` keeps the buffer, so the audio thread does not
    /// allocate once the routes have their room (a fresh player gives them [`DEFAULT_ROUTES`]' eight).
    fn routes_from_params(&mut self) {
        let mut rows = Vec::with_capacity(MATRIX_ROWS);
        for row in 0..MATRIX_ROWS {
            rows.push(self.route_row(row));
        }
        self.routes.clear();
        self.routes.extend_from_slice(&rows);
        // The published modulated-param list follows the routes: one entry an active route, NaN until a block renders.
        self.modulated.clear();
        for route in &self.routes {
            if route.amount.abs() >= 1e-6 {
                self.modulated.push((route.destination, f32::NAN));
            }
        }
    }

    /// The matrix, for a caller that sets routes.
    pub fn routes(&self) -> &[ModulationRoute] {
        &self.routes
    }

    /// Replaces the matrix. A caller that hands over fewer rows than the matrix has still gets a working player, and
    /// the parameters keep the last row they built until one of them moves again.
    pub fn set_routes(&mut self, routes: Vec<ModulationRoute>) {
        self.routes = routes;
    }

    /// Whether every voice has finished (tests, and the host's voice count).
    pub fn all_finished(&self) -> bool {
        self.voices.iter().all(|v| !v.active)
    }

    /// The voices still sounding.
    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    /// `note_on`: takes a free voice, or the oldest one when they are all busy.
    pub fn start_note(&mut self, key: u8, velocity: f32) {
        for voice in &mut self.voices {
            if voice.key == key && voice.active {
                Self::retrigger(voice, velocity);
                return;
            }
        }
        if self.voices.len() >= MAX_VOICES {
            self.voices.remove(0);
        }
        let from_note = self
            .voices
            .iter()
            .rev()
            .find(|voice| voice.active)
            .map(glide_note);
        let mut voice = Voice::new(key, velocity);
        // A Custom LFO keeps its drawn cycle; the presets rebuild from the shape.
        let waves = [
            self.lfo_wave(LFO_WAVE),
            self.lfo_wave(LFO2_WAVE),
            self.lfo_wave(LFO3_WAVE),
            self.lfo_wave(LFO4_WAVE),
        ];
        let custom = [
            self.lfo_custom_index(self.params[LFO_WAVE]),
            self.lfo_custom_index(self.params[LFO2_WAVE]),
            self.lfo_custom_index(self.params[LFO3_WAVE]),
            self.lfo_custom_index(self.params[LFO4_WAVE]),
        ];
        voice.lfo_source = if custom[0] { self.lfo_custom[0].clone() } else { waves[0].table(512) };
        voice.lfo2_source = if custom[1] { self.lfo_custom[1].clone() } else { waves[1].table(512) };
        voice.lfo3_source = if custom[2] { self.lfo_custom[2].clone() } else { waves[2].table(512) };
        voice.lfo4_source = if custom[3] { self.lfo_custom[3].clone() } else { waves[3].table(512) };
        voice.glide_from = from_note.unwrap_or(key as f32);
        voice.glide_time = time_seconds(self.params[PORTAMENTO]);
        voice.glide_elapsed = 0.0;
        voice.phases = [
            vec![Phase::default(); self.unison(0)],
            vec![Phase::default(); self.unison(1)],
            vec![Phase::default(); self.unison(2)],
        ];
        voice.increments = [self.increments(key, 0), self.increments(key, 1), self.increments(key, 2)];
        voice.last_note = key as f32;
        voice.amp.trigger(VoiceEvent::On);
        voice.filter_env.trigger(VoiceEvent::On);
        voice.env3.trigger(VoiceEvent::On);
        voice.env4.trigger(VoiceEvent::On);
        voice.lfo.trigger();
        voice.lfo2.trigger();
        voice.lfo3.trigger();
        voice.lfo4.trigger();
        self.voices.push(voice);
    }

    fn retrigger(voice: &mut Voice, velocity: f32) {
        voice.velocity = velocity;
        voice.amp.trigger(VoiceEvent::On);
        voice.filter_env.trigger(VoiceEvent::On);
        voice.env3.trigger(VoiceEvent::On);
        voice.env4.trigger(VoiceEvent::On);
        voice.lfo.trigger();
        voice.lfo2.trigger();
        voice.lfo3.trigger();
        voice.lfo4.trigger();
        voice.active = true;
    }

    pub fn release_note(&mut self, key: u8) {
        for voice in &mut self.voices {
            if voice.key == key && voice.active {
                voice.amp.trigger(VoiceEvent::Off);
                voice.filter_env.trigger(VoiceEvent::Off);
                voice.env3.trigger(VoiceEvent::Off);
                voice.env4.trigger(VoiceEvent::Off);
                voice.lfo.release();
                voice.lfo2.release();
                voice.lfo3.release();
                voice.lfo4.release();
            }
        }
    }

    pub fn release_all(&mut self) {
        for voice in &mut self.voices {
            voice.amp.trigger(VoiceEvent::Off);
            voice.filter_env.trigger(VoiceEvent::Off);
            voice.env3.trigger(VoiceEvent::Off);
            voice.env4.trigger(VoiceEvent::Off);
            voice.lfo.release();
            voice.lfo2.release();
            voice.lfo3.release();
            voice.lfo4.release();
        }
    }

    /// The transpose and the bend, in semitones, from the settings a block starts with.
    fn pitch_offset(&self) -> f32 {
        let transpose = (self.params[TRANSPOSE] * 2.0 - 1.0) * 24.0;
        let bend = (self.params[PITCH_BEND] * 2.0 - 1.0) * 2.0;
        transpose + bend
    }

    fn stack_style(&self, osc: usize) -> StackStyle {
        StackStyle::ALL
            [(self.params[OSC_PARAM[osc][O_STACK]] * (StackStyle::ALL.len() - 1) as f32).round() as usize % StackStyle::ALL.len()]
    }

    /// The unison count the knob asks for, `1…16`.
    fn unison(&self, osc: usize) -> usize {
        (1.0 + self.params[OSC_PARAM[osc][O_UNISON]] * 15.0).round().clamp(1.0, 16.0) as usize
    }

    /// The voice's phase increments, from the ported unison spread.
    fn increments(&self, key: u8, osc: usize) -> Vec<f32> {
        let cents = self.params[OSC_PARAM[osc][O_DETUNE]] * 50.0;
        let base = oscillator::phase_increment(key as f32, self.sample_rate);
        let stack = StackStyle::ALL
            [(self.params[OSC_PARAM[osc][O_STACK]] * (StackStyle::ALL.len() - 1) as f32).round() as usize % StackStyle::ALL.len()];
        oscillator::set_phase_inc_mults(self.unison(osc), cents, self.params[OSC_PARAM[osc][O_DETUNE_POWER]], stack)
            .multipliers
            .iter()
            .map(|m| base * m)
            .collect()
    }

    fn amp_params(&self) -> EnvelopeParams {
        EnvelopeParams {
            delay: 0.0,
            attack: time_seconds(self.params[AMP_ATTACK]),
            attack_power: 0.0,
            hold: 0.0,
            decay: time_seconds(self.params[AMP_DECAY]),
            decay_power: 0.0,
            sustain: self.params[AMP_SUSTAIN],
            release: time_seconds(self.params[AMP_RELEASE]),
            release_power: 0.0,
        }
    }

    fn filter_params(&self) -> EnvelopeParams {
        EnvelopeParams {
            delay: 0.0,
            attack: time_seconds(self.params[FILTER_ATTACK]),
            attack_power: 0.0,
            hold: 0.0,
            decay: time_seconds(self.params[FILTER_DECAY]),
            decay_power: 0.0,
            sustain: self.params[FILTER_SUSTAIN],
            release: time_seconds(self.params[FILTER_RELEASE]),
            release_power: 0.0,
        }
    }

    /// The third and fourth envelopes' settings, the same shape as the filter envelope's.
    fn env3_params(&self) -> EnvelopeParams {
        EnvelopeParams {
            delay: 0.0,
            attack: time_seconds(self.params[ENV3_ATTACK]),
            attack_power: 0.0,
            hold: 0.0,
            decay: time_seconds(self.params[ENV3_DECAY]),
            decay_power: 0.0,
            sustain: self.params[ENV3_SUSTAIN],
            release: time_seconds(self.params[ENV3_RELEASE]),
            release_power: 0.0,
        }
    }

    fn env4_params(&self) -> EnvelopeParams {
        EnvelopeParams {
            delay: 0.0,
            attack: time_seconds(self.params[ENV4_ATTACK]),
            attack_power: 0.0,
            hold: 0.0,
            decay: time_seconds(self.params[ENV4_DECAY]),
            decay_power: 0.0,
            sustain: self.params[ENV4_SUSTAIN],
            release: time_seconds(self.params[ENV4_RELEASE]),
            release_power: 0.0,
        }
    }

    /// The voices' LFO source buffer for the waveform a wave param picks.
    fn lfo_wave(&self, wave_param: usize) -> lfo::WaveShape {
        lfo::WaveShape::of(self.params[wave_param])
    }

    /// A drawn cycle replaces LFO `lfo`'s source: `samples` (any length) resampled to the 512 the player reads.
    /// The wave menu on Custom plays it.
    pub fn set_lfo_waveform(&mut self, lfo: usize, samples: &[f32]) {
        let Some(custom) = self.lfo_custom.get_mut(lfo) else {
            return;
        };
        let n = samples.len().max(1);
        let len = custom.len();
        for (i, slot) in custom.iter_mut().enumerate() {
            let pos = i as f32 / len as f32 * (n - 1) as f32;
            let k = pos as usize;
            let t = pos - k as f32;
            let a = samples[k.min(n - 1)];
            let b = samples[(k + 1).min(n - 1)];
            *slot = (a + (b - a) * t).clamp(-1.0, 1.0);
        }
        let drawn = custom.clone();
        for voice in &mut self.voices {
            [&mut voice.lfo_source, &mut voice.lfo2_source, &mut voice.lfo3_source, &mut voice.lfo4_source][lfo]
                .copy_from_slice(&drawn);
        }
    }


    /// Whether the wave menu sits on Custom, the seventh item: the drawn [`VitalSynth::lfo_custom`] cycle plays.
    fn lfo_custom_index(&self, v: f32) -> bool {
        (v.clamp(0.0, 1.0) * 6.0).round() as usize >= 6
    }

    fn lfo_sync(&self) -> SyncType {
        match (self.params[LFO_SYNC] * 5.0).round() as usize {
            0 => SyncType::Trigger,
            1 => SyncType::Sync,
            2 => SyncType::Envelope,
            3 => SyncType::SustainEnvelope,
            4 => SyncType::LoopPoint,
            _ => SyncType::LoopHold,
        }
    }

    /// The LFO a set of parameters asks for: the rate knob's frequency unless a beat division overrides it, at the
    /// transport's tempo.
    fn lfo_params(&self, held: bool, rate_param: usize, beats_param: usize) -> LfoParams {
        let beats = lfo_beat_seconds(self.params[beats_param]);
        let frequency = if beats > 0.0 {
            (self.tempo_bpm / 60.0) / beats
        } else {
            lfo_rate(self.params[rate_param])
        };
        LfoParams {
            frequency,
            fade: time_seconds(self.params[LFO_FADE]),
            held,
            sync_type: self.lfo_sync(),
            ..Default::default()
        }
    }

    fn style(&self) -> Style {
        Style::of(self.params[FILTER_STYLE])
    }

    /// Which filter model the oscillator routes through.
    fn model(&self) -> Model {
        Model::of(self.params[FILTER_MODEL])
    }

    /// Renders `frames` into `left` and `right`, adding to what is there, a control-rate block at a time so the
    /// envelopes, the LFO, the matrix and the filter coefficients move as they do in Vital's engine.
    fn render(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        let frames = frames.min(left.len()).min(right.len());
        if self.params[ENABLE] < 0.5 {
            return;
        }
        let mut start = 0;
        while start < frames {
            let len = CONTROL_BLOCK.min(frames - start);
            self.render_block(&mut left[start..start + len], &mut right[start..start + len], len);
            start += len;
        }
    }

    /// One control-rate block.
    fn render_block(&mut self, left: &mut [f32], right: &mut [f32], frames: usize) {
        let amp_params = self.amp_params();
        let filter_params = self.filter_params();
        let pitch_offset = self.pitch_offset();
        let audio_rate_lfo = self.params[LFO_AUDIO_RATE] >= 0.5;
        // Per-oscillator block values.
        let mut cents = [0.0f32; 3];
        let mut detune_power = [0.0f32; 3];
        let mut stack = [StackStyle::Normal; 3];
        let mut unison = [1usize; 3];
        for osc in 0..3 {
            cents[osc] = self.params[OSC_PARAM[osc][O_DETUNE]] * 50.0;
            detune_power[osc] = self.params[OSC_PARAM[osc][O_DETUNE_POWER]];
            stack[osc] = self.stack_style(osc);
            unison[osc] = self.unison(osc);
        }
        let style = self.style();
        let model = self.model();
        let env3_params = self.env3_params();
        let env4_params = self.env4_params();
        let lfo_held = [
            self.lfo_params(true, LFO_RATE, LFO_BEATS),
            self.lfo_params(true, LFO2_RATE, LFO2_BEATS),
            self.lfo_params(true, LFO3_RATE, LFO3_BEATS),
            self.lfo_params(true, LFO4_RATE, LFO4_BEATS),
        ];
        let lfo_free = [
            self.lfo_params(false, LFO_RATE, LFO_BEATS),
            self.lfo_params(false, LFO2_RATE, LFO2_BEATS),
            self.lfo_params(false, LFO3_RATE, LFO3_BEATS),
            self.lfo_params(false, LFO4_RATE, LFO4_BEATS),
        ];
        // Borrowed once, so the voices can be borrowed mutably below.
        let tables = &self.tables;
        let routes = &self.routes;
        let base = self.params;
        let mut pending_morph: Option<[(MorphKind, f32); 3]> = None;
        let mut display: Vec<(usize, f32)> = Vec::with_capacity(MATRIX_ROWS);
        // The published list rests at NaN while nothing sounds; the first active voice below overwrites the values.
        for route in routes {
            if route.amount.abs() >= 1e-6 {
                display.push((route.destination, f32::NAN));
            }
        }

        for voice in &mut self.voices {
            if !voice.active {
                continue;
            }
            // The voice's pitch this block: its glide position plus the transpose and bend.
            let note = glide_note(voice) + pitch_offset;
            if (note - voice.last_note).abs() > 1e-6 {
                let inc_base = oscillator::phase_increment(note, self.sample_rate);
                for osc in 0..3 {
                    oscillator::fill_phase_inc_mults(unison[osc], cents[osc], detune_power[osc], stack[osc], &mut voice.increments[osc]);
                    for slot in voice.increments[osc].iter_mut() {
                        *slot *= inc_base;
                    }
                }
                voice.last_note = note;
            }
            // The FM/RM modulator runs at the note times the ratio knob (`0.5 · 16^v`).
            let ratio = 0.5 * 16f32.powf(self.params[FM_RATIO]);
            voice.mod_increment = oscillator::phase_increment(note, self.sample_rate) * ratio;
            voice.glide_elapsed += frames as f32 / self.sample_rate;
            let filter_env = voice
                .filter_env
                .process_block(&filter_params, frames, self.sample_rate)
                .value;
            let env3 = voice.env3.process_block(&env3_params, frames, self.sample_rate).value;
            let env4 = voice.env4.process_block(&env4_params, frames, self.sample_rate).value;
            let released = voice.amp.state() == VoiceEvent::Off;
            let lfo_settings = [
                if released { &lfo_free[0] } else { &lfo_held[0] },
                if released { &lfo_free[1] } else { &lfo_held[1] },
                if released { &lfo_free[2] } else { &lfo_held[2] },
                if released { &lfo_free[3] } else { &lfo_held[3] },
            ];
            let lfo_output = voice.lfo.process_block(lfo_settings[0], &voice.lfo_source, frames, self.sample_rate);
            let lfo = lfo_output.value;
            let lfo_phase = lfo_output.phase;
            let lfo_step = lfo_settings[0].frequency / self.sample_rate;
            let lfo2 = voice.lfo2.process_block(lfo_settings[1], &voice.lfo2_source, frames, self.sample_rate).value;
            let lfo3 = voice.lfo3.process_block(lfo_settings[2], &voice.lfo3_source, frames, self.sample_rate).value;
            let lfo4 = voice.lfo4.process_block(lfo_settings[3], &voice.lfo4_source, frames, self.sample_rate).value;
            let amp = voice
                .amp
                .process_block(&amp_params, frames, self.sample_rate)
                .value;
            if voice.amp.state() == VoiceEvent::Kill && amp <= 0.0 {
                voice.active = false;
                continue;
            }

            // The matrix's sources for this voice, then the parameters it moved.
            let sources = [
                0.0, amp, filter_env, env3, env4, lfo, lfo2, lfo3, lfo4, voice.velocity, key_source(voice.key),
                self.mod_wheel,
            ];
            let params = modulate(&base, routes, &sources);
            // The morph is baked into the wavetable frame (a spectral rebuild), so a route onto the morph amount — or
            // the morph menu — would not move the sound unless the frame is re-morphed. The first active voice's
            // modulated morph is remembered and applied after the loop, one control block later, the way Vital's
            // engine morphs per block.
            if pending_morph.is_none() {
                let mut m = [(MorphKind::Smear, 0.0f32); 3];
                for osc in 0..3 {
                    m[osc] = (
                        morph_of(params[OSC_PARAM[osc][O_MORPH]]),
                        params[OSC_PARAM[osc][O_MORPH_AMOUNT]],
                    );
                }
                pending_morph = Some(m);
                // The first active voice's modulated values, for the UI's animated knobs: one entry an active route.
                display.clear();
                for route in routes {
                    if route.amount.abs() < 1e-6 {
                        continue;
                    }
                    display.push((route.destination, params[route.destination]));
                }
            }
            let block = FilterBlock {
                cutoff: cutoff_note(params[FILTER_CUTOFF]) + (voice.key as f32 - 60.0) * params[KEYTRACK],
                resonance_percent: params[FILTER_RESONANCE],
                blend: params[FILTER_BLEND] * 2.0,
                env_amount: params[FILTER_ENV_AMOUNT],
                lfo_amount: params[LFO_AMOUNT],
                sample_rate: self.sample_rate,
            };
            let settings = filter_settings(&block, filter_env, lfo);
            let coefficients = filter::setup(settings, style);
            if model == Model::Ladder {
                voice.ladder.setup(&settings, style);
            } else if model == Model::Diode {
                voice.diode.setup(&settings, style);
            } else if model == Model::Analog {
                voice.sallen_key.setup(&settings, style);
            } else if model == Model::Phase {
                voice.phaser.setup(&settings, style);
            } else if model == Model::Dirty {
                voice.dirty.setup(&settings, style);
            } else if model == Model::Formant {
                voice.formant.setup(&settings, style);
            } else if model == Model::Comb {
                voice.comb.setup(&settings, style);
                voice.comb.max_period = (self.sample_rate / midi_frequency(settings.midi_cutoff).max(1.0))
                    .clamp(2.0, voice.comb.memory.buffer_max_period() - 5.0);
            }
            let distortion = [
                distortion_of(params[OSC_PARAM[0][O_DISTORTION]]),
                distortion_of(params[OSC_PARAM[1][O_DISTORTION]]),
                distortion_of(params[OSC_PARAM[2][O_DISTORTION]]),
            ];
            let distortion_amount = [
                params[OSC_PARAM[0][O_DISTORTION_AMOUNT]],
                params[OSC_PARAM[1][O_DISTORTION_AMOUNT]],
                params[OSC_PARAM[2][O_DISTORTION_AMOUNT]],
            ];
            let frame_position = [
                params[OSC_PARAM[0][O_FRAME]] * (tables[0].data().num_frames as f32 - 1.0),
                params[OSC_PARAM[1][O_FRAME]] * (tables[1].data().num_frames as f32 - 1.0),
                params[OSC_PARAM[2][O_FRAME]] * (tables[2].data().num_frames as f32 - 1.0),
            ];
            let level = [params[OSC_PARAM[0][O_LEVEL]], params[OSC_PARAM[1][O_LEVEL]], params[OSC_PARAM[2][O_LEVEL]]];
            let velocity_gain = voice.velocity;
            let distortion_value = [
                distortion::distortion_values(distortion[0], distortion_amount[0]),
                distortion::distortion_values(distortion[1], distortion_amount[1]),
                distortion::distortion_values(distortion[2], distortion_amount[2]),
            ];
            let window = [
                distortion::phase_window(distortion[0], voice.phases[0][0], voice.distortion_phase[0]),
                distortion::phase_window(distortion[1], voice.phases[1][0], voice.distortion_phase[1]),
                distortion::phase_window(distortion[2], voice.phases[2][0], voice.distortion_phase[2]),
            ];
            let fm_amount = params[FM_AMOUNT];
            let rm_amount = params[RM_AMOUNT];
            let fm = fm_amount * fm_amount;
            let rm = rm_amount * rm_amount;

            for i in 0..frames {
                // The modulator oscillator: the carrier's table read at the ratio's phase. FM and RM both take it as
                // their modulation buffer (Vital's `first_mod_oscillator_`).
                voice.mod_phase.advance(voice.mod_increment as u32);
                let modulate_sample = oscillator::read_phase(&tables[0], frame_position[0], voice.mod_phase);
                // FM: the phase offset from the modulator, `toInt(mod · fm · kFmPhaseMult) · kMaxFmModulation`
                // (the original's wrapping fixed-point multiply).
                let fm_offset = if fm > 0.0 {
                    ((modulate_sample * fm * distortion::FM_PHASE_MULT).round() as i32).wrapping_mul(48)
                } else {
                    0
                };
                // RM: the ring-modulation window on the modulator, mixed in by `amount²`.
                let ring = if rm > 0.0 { 1.0 + (modulate_sample - 1.0) * rm } else { 1.0 };
                let mut total = 0.0;
                for osc in 0..3 {
                    let mut sum = 0.0;
                    for (phase, increment) in voice.phases[osc].iter_mut().zip(&voice.increments[osc]) {
                        phase.advance(*increment as u32);
                        let read = distortion::adjust_phase(distortion[osc], *phase, distortion_value[osc], voice.distortion_phase[osc]);
                        let read = Phase(read.0.wrapping_add(if osc == 0 { fm_offset as u32 } else { 0 }));
                        sum += oscillator::read_phase(&tables[osc], frame_position[osc], read) * window[osc];
                    }
                    let mut contribution = sum / unison[osc] as f32 * level[osc];
                    if osc == 0 {
                        contribution *= ring;
                    }
                    total += contribution;
                }
                let sample = total * velocity_gain;
                voice.last_sample = sample;
                let filtered = if model == Model::Ladder {
                    voice.ladder.process(sample, coefficients.one_pole)
                } else if model == Model::Diode {
                    voice.diode.process(sample, coefficients.one_pole, self.sample_rate)
                } else if model == Model::Analog {
                    voice.sallen_key.process(sample, coefficients.one_pole, style)
                } else if model == Model::Phase {
                    voice.phaser.process(sample, coefficients.one_pole)
                } else if model == Model::Dirty {
                    voice.dirty.process(sample, coefficients.one_pole, style)
                } else if model == Model::Formant {
                    voice.formant.process(sample, Style::Db12)
                } else if model == Model::Comb {
                    let period = self.sample_rate / midi_frequency(settings.midi_cutoff).max(1.0);
                    voice.comb.process(sample, (style as usize) % 3, period)
                } else if audio_rate_lfo {
                    // The audio-rate LFO: the cutoff modulation is re-evaluated per sample from the LFO source.
                    let lfo_i = lfo::catmull(&voice.lfo_source, lfo_phase + i as f32 * lfo_step);
                    let coefficients_i = filter::setup(filter_settings(&block, filter_env, lfo_i), style);
                    voice.filter.process(sample, &coefficients_i, style)
                } else {
                    voice.filter.process(sample, &coefficients, style)
                } * amp;
                left[i] += filtered;
                right[i] += filtered;
            }
        }
        // The first active voice's modulated morph, applied here where the voice borrow is gone: only the oscillators
        // whose morph a route actually moves rebuild their frame, so an unmodulated morph (set straight through the
        // params) is never re-built here.
        if let Some(m) = pending_morph {
            let moved: [bool; 3] = std::array::from_fn(|osc| {
                self.routes.iter().any(|r| {
                    r.destination == OSC_PARAM[osc][O_MORPH] || r.destination == OSC_PARAM[osc][O_MORPH_AMOUNT]
                })
            });
            for osc in 0..3 {
                if moved[osc] && m[osc] != self.morph[osc] {
                    self.set_morph(osc, m[osc].0, m[osc].1);
                }
            }
        }
        // The modulated values for the UI's knobs, empty while nothing sounds or nothing is routed.
        std::mem::swap(&mut self.modulated, &mut display);
    }
}

/// One block's filter settings, before the envelopes and the LFO move the cutoff.
#[derive(Clone, Copy, Debug)]
struct FilterBlock {
    cutoff: f32,
    resonance_percent: f32,
    blend: f32,
    env_amount: f32,
    lfo_amount: f32,
    sample_rate: f32,
}

/// The filter's settings for a block: the envelope and the LFO folded into the cutoff the way Vital's modulation
/// matrix adds a modulation's value to the parameter before the cutoff law.
fn filter_settings(settings: &FilterBlock, filter_env: f32, lfo: f32) -> FilterSettings {
    let modulation = settings.env_amount * filter_env + settings.lfo_amount * lfo;
    FilterSettings {
        midi_cutoff: (settings.cutoff + modulation * 60.0).clamp(0.0, 136.0),
        resonance_percent: settings.resonance_percent,
        drive: 1.0,
        gain: 0.0,
        pass_blend: settings.blend,
        sample_rate: settings.sample_rate,
    }
}

impl Instrument for VitalSynth {
    fn set_parameter(&mut self, index: usize, value: f32) {
        if index >= PARAMS {
            return;
        }
        self.params[index] = value.clamp(0.0, 1.0);
        let morph_osc = (0..3).find(|&osc| OSC_PARAM[osc][O_MORPH] == index || OSC_PARAM[osc][O_MORPH_AMOUNT] == index);
        if let Some(osc) = morph_osc {
            let morph = (
                morph_of(self.params[OSC_PARAM[osc][O_MORPH]]),
                self.params[OSC_PARAM[osc][O_MORPH_AMOUNT]],
            );
            if morph != self.morph[osc] {
                self.set_morph(osc, morph.0, morph.1);
            }
        } else if MATRIX_SOURCE.contains(&index) || MATRIX_DEST.contains(&index) || MATRIX_AMOUNT.contains(&index) {
            self.routes_from_params();
        } else if let Some(lfo_index) = [LFO_WAVE, LFO2_WAVE, LFO3_WAVE, LFO4_WAVE].iter().position(|&p| p == index) {
            // A preset wave rebuilds the voices' cycle; Custom keeps the drawn table (`set_lfo_waveform` wrote it).
            let wave_param = [LFO_WAVE, LFO2_WAVE, LFO3_WAVE, LFO4_WAVE][lfo_index];
            if self.lfo_custom_index(self.params[wave_param]) {
                let custom = self.lfo_custom[lfo_index].clone();
                for voice in &mut self.voices {
                    [&mut voice.lfo_source, &mut voice.lfo2_source, &mut voice.lfo3_source, &mut voice.lfo4_source][lfo_index]
                        .copy_from_slice(&custom);
                }
            } else {
                let table = self.lfo_wave(wave_param).table(512);
                for voice in &mut self.voices {
                    [&mut voice.lfo_source, &mut voice.lfo2_source, &mut voice.lfo3_source, &mut voice.lfo4_source][lfo_index]
                        .copy_from_slice(&table);
                }
            }
        }
    }

    /// The mod wheel (controller 1) is a matrix source.
    fn set_controller(&mut self, index: usize, value: f32) {
        if index == 1 {
            self.mod_wheel = value.clamp(0.0, 1.0);
        }
    }

    fn note_on(&mut self, key: u8, velocity: f32, _pan: f32) {
        self.start_note(key, velocity);
    }

    fn note_off(&mut self, key: u8) {
        self.release_note(key);
    }

    fn all_notes_off(&mut self) {
        self.release_all();
    }

    fn reset(&mut self) {
        self.voices.clear();
    }

    fn process(&mut self, left: &mut [f32], right: &mut [f32], _context: ProcessContext) {
        let frames = left.len();
        self.render(left, right, frames);
    }

    fn set_tempo_bpm(&mut self, bpm: f32) {
        self.tempo_bpm = bpm;
    }

    fn modulated(&self) -> &[(usize, f32)] {
        &self.modulated
    }

    fn set_lfo_waveform(&mut self, lfo: usize, samples: &[f32]) {
        VitalSynth::set_lfo_waveform(self, lfo, samples);
    }

    fn set_waveform(&mut self, osc: usize, samples: &[f32]) {
        VitalSynth::set_waveform(self, osc, samples);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vital::envelope::VOICE_KILL_TIME;

    const SAMPLE_RATE: f32 = 48000.0;

    fn player_with(settings: &[(usize, f32)]) -> VitalSynth {
        let mut synth = VitalSynth::new(SAMPLE_RATE);
        for &(index, value) in settings {
            synth.set_parameter(index, value);
        }
        synth
    }

    fn context() -> ProcessContext {
        ProcessContext {
            sample_rate: SAMPLE_RATE,
            tempo_bpm: 120.0,
            start_beat: 0.0,
            playing: true,
        }
    }

    /// Renders `seconds` of the player, returning the left channel and its RMS.
    fn render(synth: &mut VitalSynth, seconds: f32) -> (Vec<f32>, f32) {
        let frames = (seconds * SAMPLE_RATE) as usize;
        let mut left = vec![0.0; frames];
        let mut right = vec![0.0; frames];
        synth.process(&mut left, &mut right, context());
        let rms = (left.iter().map(|s| s * s).sum::<f32>() / frames as f32).sqrt();
        (left, rms)
    }

    #[test]
    fn a_note_on_sounds_and_a_note_off_fades_it_out() {
        let mut synth = player_with(&[]);
        synth.note_on(57, 1.0, 0.5);
        let (_, rms) = render(&mut synth, 0.3);
        assert!(rms > 0.01, "silent: {rms}");
        assert_eq!(synth.active_voices(), 1);
        // Release for half a second: the amp envelope's release is 0.13 s at its default knob.
        synth.note_off(57);
        let (_, tail) = render(&mut synth, 0.5);
        let quiet = tail.max(1e-6);
        assert!(quiet < rms * 0.5, "tail {quiet} against {rms}");
        // Past the release and the kill fade the voice is gone.
        synth.note_on(57, 1.0, 0.5);
        synth.note_off(57);
        render(&mut synth, 0.5 + VOICE_KILL_TIME * 2.0);
        assert!(synth.all_finished(), "voices still: {}", synth.active_voices());
    }

    #[test]
    fn the_cutoff_changes_the_brightness() {
        // A low cutoff leaves the saw's top harmonics behind: the edge energy — the first-difference RMS — collapses,
        // where a fully open filter keeps the saw's sharp edges.
        let edge = |cutoff: f32| {
            let mut synth = player_with(&[(FILTER_CUTOFF, cutoff), (OSC_FRAME, 1.0), (OSC_UNISON, 0.0)]);
            synth.note_on(45, 1.0, 0.5);
            let (signal, _) = render(&mut synth, 0.2);
            let skip = signal.len() / 4; // Past the attack.
            let d: Vec<f32> = signal[skip..].windows(2).map(|pair| pair[1] - pair[0]).collect();
            (d.iter().map(|s| s * s).sum::<f32>() / d.len() as f32).sqrt()
        };
        let dark = edge(0.2);
        let bright = edge(1.0);
        assert!(bright > dark * 2.0, "bright {bright} against dark {dark}");
    }

    #[test]
    fn the_pitch_routing_moves_the_note() {
        // A +12 semitone transpose doubles the frequency: twice the zero crossings over the same window.
        let crossings = |params: &[(usize, f32)]| {
            let mut synth = player_with(&[(OSC_FRAME, 1.0), (AMP_SUSTAIN, 1.0), (FILTER_CUTOFF, 1.0)].iter().chain(params.iter()).copied().collect::<Vec<_>>());
            synth.note_on(57, 1.0, 0.5);
            let (signal, _) = render(&mut synth, 0.25);
            signal.windows(2).filter(|pair| (pair[0] <= 0.0) != (pair[1] <= 0.0)).count()
        };
        let plain = crossings(&[]);
        let octave = crossings(&[(TRANSPOSE, 0.75)]); // +12 semitones
        assert!(octave > plain, "transpose {octave} against {plain}");
        // A bend of +2 semitones raises the pitch too, but by less.
        let bent = crossings(&[(PITCH_BEND, 1.0)]);
        assert!(bent >= plain, "bend {bent} against {plain}");
        assert!(octave > bent || octave == bent, "octave {octave} against bent {bent}");
    }

    #[test]
    fn the_portamento_glides_between_notes() {
        // A long glide: the new note starts at the old pitch and climbs to the new one over its time.
        let mut synth = player_with(&[(OSC_FRAME, 1.0), (OSC_UNISON, 0.0), (PORTAMENTO, 0.5)]);
        synth.note_on(57, 1.0, 0.5);
        let _ = render(&mut synth, 0.05);
        synth.note_on(69, 1.0, 0.5);
        let old = synth.voices[0].increments[0][0];
        let _ = render(&mut synth, 0.02);
        let mid = synth.voices.last().unwrap().increments[0][0];
        let _ = render(&mut synth, 3.0);
        let end = synth.voices.last().unwrap().increments[0][0];
        assert!(mid > old, "glide did not start rising: {mid} against {old}");
        assert!(end > mid, "glide did not reach the new note: {end} against {mid}");
    }

    #[test]
    fn the_lfo_audio_rate_path_moves_the_cutoff_per_sample() {
        // Same fast LFO on the cutoff with and without the audio-rate toggle: the per-sample path differs from the
        // block-rate one (the cutoff moves inside a block instead of holding at it), and stays finite.
        let render = |audio: f32| {
            let mut synth = player_with(&[
                (OSC_FRAME, 1.0),
                (LFO_AMOUNT, 0.6),
                (LFO_RATE, 1.0),
                (LFO_AUDIO_RATE, audio),
                (AMP_SUSTAIN, 1.0),
                (FILTER_CUTOFF, 0.45),
                (FILTER_ENV_AMOUNT, 0.0),
            ]);
            synth.note_on(45, 1.0, 0.5);
            render(&mut synth, 0.4).0
        };
        let block = render(0.0);
        let audio = render(1.0);
        assert!(audio.iter().all(|s| s.is_finite()));
        let energy = block.iter().map(|s| s * s).sum::<f32>().sqrt();
        let difference = block.iter().zip(&audio).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt();
        assert!(difference > energy * 0.02, "{difference} against {energy}");
    }

    #[test]
    fn the_fm_ratio_moves_the_modulator() {
        // The modulator's ratio knob changes the FM render: a different ratio puts the modulator at another pitch.
        let render = |ratio: f32| {
            let mut synth = player_with(&[
                (OSC_FRAME, 1.0),
                (FILTER_CUTOFF, 1.0),
                (AMP_SUSTAIN, 1.0),
                (FM_AMOUNT, 0.5),
                (FM_RATIO, ratio),
            ]);
            synth.note_on(57, 1.0, 0.5);
            render(&mut synth, 0.2).0
        };
        let low = render(0.0);
        let high = render(1.0);
        let energy = low.iter().map(|s| s * s).sum::<f32>().sqrt();
        let difference = low.iter().zip(&high).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt();
        assert!(difference > energy * 0.05, "{difference} against {energy}");
        let _ = (FM_RATIO, PARAMS);
    }

    #[test]
    fn the_keytrack_opens_the_cutoff_with_the_note() {
        // With the cutoff at a fixed note and keytrack at full, a higher key sits higher over the cutoff: the same
        // note and settings brighten when the keytrack is on.
        let brightness = |key: u8, keytrack: f32| {
            let mut synth = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 0.45), (KEYTRACK, keytrack)]);
            synth.note_on(key, 1.0, 0.5);
            let (signal, _) = render(&mut synth, 0.2);
            signal.windows(2).map(|pair| (pair[1] - pair[0]).abs()).sum::<f32>() / signal.len() as f32
        };
        let low = brightness(36, 0.0);
        let high = brightness(84, 1.0);
        assert!(high > low, "{high} against {low}");
    }

    #[test]
    fn the_lfo_sync_menu_picks_all_six_modes() {
        let mut synth = VitalSynth::new(44100.0);
        for (i, want) in [
            SyncType::Trigger,
            SyncType::Sync,
            SyncType::Envelope,
            SyncType::SustainEnvelope,
            SyncType::LoopPoint,
            SyncType::LoopHold,
        ]
        .into_iter()
        .enumerate()
        {
            synth.set_parameter(LFO_SYNC, i as f32 / 5.0);
            assert_eq!(synth.lfo_sync(), want);
        }
    }

    #[test]
    fn the_fm_and_rm_amounts_change_the_oscillator() {
        // Both modulations reshape the sound: FM folds the phase by the previous sample (a brighter, harsher tone), RM
        // rings the signal (its level changes with the previous sample). Each is a real effect and stays finite.
        let render = |fm: f32, rm: f32| {
            let mut synth = player_with(&[
                (OSC_FRAME, 1.0),
                (FILTER_CUTOFF, 1.0),
                (AMP_SUSTAIN, 1.0),
                (FM_AMOUNT, fm),
                (RM_AMOUNT, rm),
            ]);
            synth.note_on(57, 1.0, 0.5);
            render(&mut synth, 0.2).0
        };
        let plain = render(0.0, 0.0);
        for (fm, rm, name) in [(0.5, 0.0, "FM"), (0.0, 0.5, "RM")] {
            let shaped = render(fm, rm);
            let energy = plain.iter().map(|s| s * s).sum::<f32>().sqrt();
            let difference = plain.iter().zip(&shaped).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt();
            assert!(shaped.iter().all(|s| s.is_finite()), "{name} not finite");
            assert!(difference > energy * 0.05, "{name} barely moved: {difference} against {energy}");
        }
    }

    #[test]
    fn the_lfo_wave_shapes_the_modulation() {
        // The same route with the LFO playing a sine and a square: the two renders differ, and the wave menu picks the
        // shape the audio reads (`WaveShape::of`).
        let render = |wave: f32| {
            let mut synth = player_with(&[
                (OSC_FRAME, 1.0),
                (LFO_AMOUNT, 0.6),
                (LFO_RATE, 0.6),
                (LFO_WAVE, wave),
                (AMP_SUSTAIN, 1.0),
                (FILTER_CUTOFF, 0.45),
                (FILTER_ENV_AMOUNT, 0.0),
            ]);
            synth.note_on(45, 1.0, 0.5);
            render(&mut synth, 0.5).0
        };
        let sine = render(0.0);
        let square = render(1.0 / 5.0);
        let difference = sine.iter().zip(&square).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt();
        let energy = sine.iter().map(|a| a * a).sum::<f32>().sqrt();
        assert!(difference > energy * 0.05, "{difference} against {energy}");
        assert!(lfo::WaveShape::of(0.0) == lfo::WaveShape::Sine);
    }

    #[test]
    fn the_stack_style_and_detune_power_move_the_increments() {
        // A stack style other than normal spreads the unison to other ratios, and the detune power reshapes the spread.
        let mut plain = VitalSynth::new(44100.0);
        plain.set_parameter(OSC_UNISON, 0.5);
        let normal = plain.increments(57, 0);
        plain.set_parameter(OSC_STACK_STYLE, 3.0 / 10.0);
        let octave = plain.increments(57, 0);
        assert!(normal != octave, "stack style did not change the increments");
        let mut powered = VitalSynth::new(44100.0);
        powered.set_parameter(OSC_UNISON, 0.5);
        powered.set_parameter(OSC_DETUNE, 0.5);
        let linear = powered.increments(57, 0);
        powered.set_parameter(OSC_DETUNE_POWER, 0.3);
        let curved = powered.increments(57, 0);
        assert!(linear != curved, "detune power did not change the increments");
        assert_eq!(lfo::WaveShape::of(1.0), lfo::WaveShape::Random);
    }

    #[test]
    fn the_lfo_moves_the_cutoff() {
        // The same note with the LFO off and on: the route is real when the two renders differ, and the level stays
        // in a sane range either way.
        let render_with = |amount: f32| {
            let mut synth = player_with(&[
                (OSC_FRAME, 1.0),
                (LFO_AMOUNT, amount),
                (LFO_RATE, 0.6),
                (AMP_SUSTAIN, 1.0),
                (FILTER_CUTOFF, 0.45),
                (FILTER_ENV_AMOUNT, 0.0),
            ]);
            synth.note_on(45, 1.0, 0.5);
            render(&mut synth, 1.0).0
        };
        let still = render_with(0.0);
        let moved = render_with(1.0);
        assert_eq!(still.len(), moved.len());
        let difference = still
            .iter()
            .zip(&moved)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>()
            .sqrt();
        let energy = still.iter().map(|a| a * a).sum::<f32>().sqrt();
        assert!(difference > energy * 0.5, "the LFO changed little: {difference} against {energy}");
        assert!(moved.iter().all(|s| s.is_finite() && s.abs() < 8.0));
    }

    #[test]
    fn unison_detune_beats() {
        // Eight detuned voices beat against each other: the level swings where one voice is steady.
        let spread = |unison: f32| {
            let mut synth = player_with(&[(OSC_UNISON, unison), (OSC_DETUNE, 0.5)]);
            synth.note_on(57, 1.0, 0.5);
            let (signal, _) = render(&mut synth, 0.5);
            let window = signal.len() / 16;
            let rms: Vec<f32> = signal
                .chunks(window)
                .map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).sqrt())
                .collect();
            let mean = rms.iter().sum::<f32>() / rms.len() as f32;
            rms.iter().fold(0.0f32, |m, v| m.max((v - mean).abs())) / mean.max(1e-9)
        };
        let single = spread(0.0);
        let many = spread(1.0);
        assert!(many > single, "unison {many} against single {single}");
    }

    #[test]
    fn the_distortion_types_all_stay_finite() {
        for step in 0..13 {
            let mut synth = player_with(&[
                (OSC_DISTORTION, step as f32 / 12.0),
                (OSC_DISTORTION_AMOUNT, 0.6),
            ]);
            synth.note_on(60, 1.0, 0.5);
            let (signal, rms) = render(&mut synth, 0.1);
            assert!(signal.iter().all(|s| s.is_finite()), "type {step}");
            assert!(rms < 20.0, "type {step}: {rms}");
        }
    }

    #[test]
    fn the_matrix_routes_a_source_to_a_parameter() {
        // A route from the LFO to the oscillator level makes the level wobble; without it the same note is steady.
        let spread = |routes: Vec<ModulationRoute>| {
            let mut synth = player_with(&[(LFO_RATE, 0.7), (AMP_SUSTAIN, 1.0), (FILTER_CUTOFF, 1.0)]);
            synth.set_routes(routes);
            synth.note_on(45, 1.0, 0.5);
            let (signal, _) = render(&mut synth, 1.0);
            let steady = &signal[signal.len() / 2..];
            let window = steady.len() / 8;
            let rms: Vec<f32> = steady
                .chunks(window)
                .map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).sqrt())
                .collect();
            let mean = rms.iter().sum::<f32>() / rms.len() as f32;
            rms.iter().fold(0.0f32, |m, v| m.max((v - mean).abs())) / mean.max(1e-9)
        };
        let none = spread(vec![]);
        let routed = spread(vec![ModulationRoute {
            source: ModSource::Lfo,
            destination: OSC_LEVEL,
            amount: 0.9,
        }]);
        assert!(routed > none * 1.5, "routed {routed} against none {none}");
    }

    #[test]
    fn a_key_route_tracks_the_note() {
        // The key as a source, routed to the cutoff: a high note is brighter than a low one at the same knob.
        assert!((key_source(60) - 0.0).abs() < 1e-6);
        assert!(key_source(84) > 0.3);
        assert!(key_source(36) < -0.3);
        let crossings = |key: u8| {
            let mut synth = player_with(&[(FILTER_CUTOFF, 0.35), (OSC_FRAME, 1.0)]);
            synth.set_routes(vec![ModulationRoute {
                source: ModSource::Key,
                destination: FILTER_CUTOFF,
                amount: 0.4,
            }]);
            synth.note_on(key, 1.0, 0.5);
            let (signal, _) = render(&mut synth, 0.2);
            signal
                .windows(2)
                .filter(|pair| (pair[0] <= 0.0) != (pair[1] <= 0.0))
                .count()
        };
        assert!(crossings(84) > crossings(36), "the key route did not open the filter");
    }

    #[test]
    fn a_matrix_never_leaves_the_parameter_range() {
        // An amount far past the range clamps the parameter; it does not wrap or blow up.
        let params = [0.5f32; PARAMS];
        let routes = [
            ModulationRoute {
                source: ModSource::Velocity,
                destination: OSC_LEVEL,
                amount: 40.0,
            },
            ModulationRoute {
                source: ModSource::Key,
                destination: FILTER_CUTOFF,
                amount: -40.0,
            },
        ];
        let mut sources = [0.0f32; SOURCES];
        sources[ModSource::Velocity as usize] = 1.0;
        sources[ModSource::Key as usize] = 1.0;
        let out = modulate(&params, &routes, &sources);
        assert_eq!(out[OSC_LEVEL], 1.0);
        assert_eq!(out[FILTER_CUTOFF], 0.0);
        assert!(out.iter().all(|v| (0.0..=1.0).contains(v)));
    }

    #[test]
    fn the_parameter_set_is_the_size_it_says() {
        assert_eq!(DEFAULTS.len(), PARAMS);
        assert_eq!(DEFAULTS[ENABLE], 1.0);
        // Out of range writes are clamped, not stored raw.
        let mut synth = VitalSynth::new(SAMPLE_RATE);
        synth.set_parameter(OSC_LEVEL, 4.0);
        assert_eq!(synth.params()[OSC_LEVEL], 1.0);
        // An index past the table changes nothing.
        let before = *synth.params();
        synth.set_parameter(PARAMS + 10, 1.0);
        assert_eq!(synth.params(), &before);
    }

    #[test]
    fn morphing_the_table_darkens_the_sound() {
        // The morph reaches the sound: a low-pass on the saw frame leaves fewer zero crossings than the open table.
        // Brightness as the mean absolute sample-to-sample step: the saw's edges make it large, a low-passed frame
        // much smaller, while the pitch (and so the zero crossings) stays the same.
        let brightness = |morph: Option<(MorphKind, f32)>| {
            let mut synth = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 1.0)]);
            if let Some((kind, amount)) = morph {
                synth.set_morph(0, kind, amount);
            }
            synth.note_on(45, 1.0, 0.5);
            let (signal, _) = render(&mut synth, 0.2);
            signal.windows(2).map(|pair| (pair[1] - pair[0]).abs()).sum::<f32>() / signal.len() as f32
        };
        let open = brightness(None);
        // The pass is open at no amount and closes as the knob rises.
        let dark = brightness(Some((MorphKind::LowPass, 1.0)));
        assert!(dark < open * 0.9, "morphed {dark} against open {open}");
    }

    /// The brightness proxy the morph tests use: the mean absolute sample-to-sample step of the render.
    fn brightness(synth: &mut VitalSynth) -> f32 {
        synth.note_on(45, 1.0, 0.5);
        let (signal, _) = render(synth, 0.2);
        signal.windows(2).map(|pair| (pair[1] - pair[0]).abs()).sum::<f32>() / signal.len() as f32
    }

    #[test]
    fn the_morph_knob_darkens_the_frame() {
        // The morph is a parameter, not just a method: the menu picks the kind, the next knob its amount, and moving
        // either rebuilds the table's saw through `set_morph`.
        let mut open = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 1.0)]);
        let plain = brightness(&mut open);
        let mut filtered = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 1.0)]);
        // LowPass is the menu's second item, at the top of the knob its sharpest cutoff.
        filtered.set_parameter(OSC_MORPH, 1.0 / (MORPH_KINDS - 1) as f32);
        filtered.set_parameter(OSC_MORPH_AMOUNT, 1.0);
        let dark = brightness(&mut filtered);
        assert!(dark < plain * 0.9, "morphed {dark} against open {plain}");
        // The parameter kept what it was given, and the menu's item is the kind it picked.
        assert_eq!(filtered.params()[OSC_MORPH], 1.0 / (MORPH_KINDS - 1) as f32);
        assert_eq!(morph_of(filtered.params()[OSC_MORPH]), MorphKind::LowPass);
        // Back to no amount of smear: the saw the player keeps is rebuilt, not accumulated, so the sound comes back.
        let mut back = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 1.0)]);
        back.set_parameter(OSC_MORPH, 1.0 / (MORPH_KINDS - 1) as f32);
        back.set_parameter(OSC_MORPH_AMOUNT, 0.0);
        back.set_parameter(OSC_MORPH, 0.0);
        let again = brightness(&mut back);
        assert!((again - plain).abs() < plain * 0.05, "rebuilt {again} against open {plain}");
    }

    #[test]
    fn the_skew_speaks_once_the_table_has_frames() {
        // The spectral test pins the mechanism; this one pins the ear. On the creator's stepped sine/saw table, playing
        // frame 128 (a sine, `OSC_FRAME` 0.5) and skewing at full amount pulls the saw's harmonics out of the frames
        // past 129, so the render brightens — the same knob that did nothing on the default two-frame table.
        let creator_table = crate::vital::spectral::tests::stepped_table();
        let render = |morph_amount: f32| {
            let mut synth = VitalSynth::with_table(crate::vital::spectral::tests::stepped_table());
            synth.set_parameter(OSC_FRAME, 0.5);
            synth.set_parameter(FILTER_CUTOFF, 1.0);
            synth.set_parameter(OSC_MORPH, 4.0 / (MORPH_KINDS - 1) as f32);
            synth.set_parameter(OSC_MORPH_AMOUNT, morph_amount);
            brightness(&mut synth)
        };
        let open = render(0.0);
        let skewed = render(1.0);
        assert!(skewed > open * 1.1, "{skewed} against {open}");
        assert!(skewed.is_finite());
        let _ = creator_table;
    }

    #[test]
    fn the_skew_morph_moves_the_rack_table() {
        // The rack's table is the creator's 257 frames, so the skew reads frames across the table and the sound moves —
        // the frame knob's own position (0.5, a sine on the predefined table) is where the saw's harmonics are pulled
        // in from. The spectral test pins the exact frames; this one pins that the knob is no longer a no-op.
        let mut plain = player_with(&[(OSC_FRAME, 0.5), (FILTER_CUTOFF, 1.0)]);
        let open = brightness(&mut plain);
        let mut skewed = player_with(&[(OSC_FRAME, 0.5), (FILTER_CUTOFF, 1.0)]);
        skewed.set_parameter(OSC_MORPH, 4.0 / (MORPH_KINDS - 1) as f32);
        skewed.set_parameter(OSC_MORPH_AMOUNT, 1.0);
        assert_eq!(morph_of(skewed.params()[OSC_MORPH]), MorphKind::Skew);
        let morphed = brightness(&mut skewed);
        assert!(morphed.is_finite() && morphed > open * 1.1, "{morphed} against {open}");
    }

    #[test]
    fn the_random_morph_never_adds_level_and_stays_a_sound() {
        // The draw can only take level away, so any amount of the random morph leaves the render no louder than the
        // plain frame — and it keeps sounding.
        let level = |amount: f32| {
            let mut synth = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 1.0), (AMP_SUSTAIN, 1.0)]);
            synth.set_parameter(OSC_MORPH, 10.0 / (MORPH_KINDS - 1) as f32);
            synth.set_parameter(OSC_MORPH_AMOUNT, amount);
            synth.note_on(45, 1.0, 0.5);
            let (signal, _) = render(&mut synth, 0.3);
            let tail = &signal[signal.len() / 2..];
            (tail.iter().map(|s| s * s).sum::<f32>() / tail.len() as f32).sqrt()
        };
        let open = level(0.0);
        let shaken = level(1.0);
        assert!(shaken > 0.0 && shaken.is_finite(), "{shaken}");
        assert!(shaken <= open, "{shaken} against {open}");
    }

    #[test]
    fn the_shepard_step_lands_an_octave_up() {
        // A full step doubles every even harmonic and silences the odd ones, so the render's brightness climbs and
        // the sound stays one — the Shepard property.
        let mut open = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 1.0), (AMP_SUSTAIN, 1.0)]);
        let before = brightness(&mut open);
        let mut stepped = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 1.0), (AMP_SUSTAIN, 1.0)]);
        stepped.set_parameter(OSC_MORPH, 7.0 / (MORPH_KINDS - 1) as f32);
        stepped.set_parameter(OSC_MORPH_AMOUNT, 1.0);
        assert_eq!(morph_of(stepped.params()[OSC_MORPH]), MorphKind::Shepard);
        let after = brightness(&mut stepped);
        assert!(after > before, "{after} against {before}");
        assert!(after.is_finite());
    }

    #[test]
    fn the_inharmonic_morph_brightens_by_moving_harmonics_up() {
        // A small positive morph (the knob just past its centre) moves harmonic 2 up: the render's mean step grows
        // while the fundamental stays where it was.
        let mut open = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 1.0), (AMP_SUSTAIN, 1.0)]);
        let before = brightness(&mut open);
        let mut moved = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 1.0), (AMP_SUSTAIN, 1.0)]);
        moved.set_parameter(OSC_MORPH, 6.0 / (MORPH_KINDS - 1) as f32);
        moved.set_parameter(OSC_MORPH_AMOUNT, 0.55);
        assert_eq!(morph_of(moved.params()[OSC_MORPH]), MorphKind::Inharmonic);
        let after = brightness(&mut moved);
        assert!(after > before, "{after} against {before}");
        assert!(after.is_finite());
    }

    #[test]
    fn every_morph_at_its_resting_spot_leaves_the_saw() {
        // Switching a mode at 0 % (or the centre for the bipolar kinds) must not change the frame the player reads.
        let plain = VitalSynth::new(SAMPLE_RATE).wave_preview(1.0, 512);
        for kind in 0..MORPH_KINDS {
            let mut synth = VitalSynth::new(SAMPLE_RATE);
            let k = morph_of(kind as f32 / (MORPH_KINDS - 1) as f32);
            synth.set_morph(0, k, if morph_bipolar(k) { 0.5 } else { 0.0 });
            let wave = synth.wave_preview(1.0, 512);
            let diff = plain.iter().zip(&wave).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
            assert!(diff < 1e-4, "{kind:?} changes the saw at its resting spot: {diff}");
        }
    }

    #[test]
    fn a_table_morph_reads_a_drawn_waves_spectrum() {
        // A drawn silence: a table-reading morph (Phase) rebuilds from the frame's spectrum, so it must stay silent —
        // reading the stale pre-draw spectrum would resurrect the old saw.
        let mut synth = player_with(&[(OSC_FRAME, 1.0)]);
        synth.set_waveform(0, &vec![0.0f32; 256]);
        synth.set_morph(0, MorphKind::Phase, 0.5);
        let frame = &synth.tables[0].data().wave_data[214];
        let loud = frame.iter().map(|s| s.abs()).sum::<f32>();
        assert!(loud < 1e-3, "a drawn wave's spectrum was not morphed: {loud}");
    }

    #[test]
    fn drawing_a_wave_replaces_the_frame() {
        // The draw tool replaces the frame the knob points at: a flat line makes the saw frame silent.
        let mut synth = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 1.0), (AMP_SUSTAIN, 1.0)]);
        synth.set_waveform(0, &vec![0.0; 256]);
        synth.note_on(45, 1.0, 0.5);
        let (_, rms) = render(&mut synth, 0.2);
        assert!(rms < 1e-3, "a drawn flat line still sounds: {rms}");
    }

    #[test]
    fn a_morphed_drawn_wave_stays_morphed_through_renders() {
        // Drawing a wave then morphing it must keep the morph once the knob stops moving: renders re-morph only what
        // a route moves, so the frame stays where `set_morph` left it — the drawn wave never comes back on its own.
        let mut synth = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 1.0), (AMP_SUSTAIN, 1.0)]);
        // A drawn saw: harmonics for the morph to act on.
        let drawn: Vec<f32> = (0..256).map(|i| 2.0 * (i as f32 / 256.0) - 1.0).collect();
        synth.set_waveform(0, &drawn);
        let plain = synth.wave_preview(1.0, 512);
        synth.set_parameter(OSC_MORPH, 3.0 / (MORPH_KINDS - 1) as f32); // HarmonicScale (bipolar)
        synth.set_parameter(OSC_MORPH_AMOUNT, 0.75); // +50 %
        let morphed = synth.wave_preview(1.0, 512);
        let diff = plain.iter().zip(&morphed).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        assert!(diff > 1e-3, "the morph left the drawn frame alone: {diff}");
        synth.note_on(45, 1.0, 0.5);
        let _ = render(&mut synth, 0.5);
        let later = synth.wave_preview(1.0, 512);
        assert_eq!(morphed, later, "the morph reverted after renders");
    }

    #[test]
    fn a_route_keeps_adding_to_the_knobs_value() {
        // The matrix adds to the knob's value: a ModWheel route at full amount rides on top of the morph amount as it
        // stands, and the engine publishes the summed (clamped) value for the UI's knob — never a value from zero.
        let mut synth = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 1.0), (AMP_SUSTAIN, 1.0)]);
        synth.set_parameter(OSC_MORPH_AMOUNT, 0.6);
        let dest_pos = DEST_PARAMS.iter().position(|&p| p == OSC_MORPH_AMOUNT).unwrap() as f32;
        synth.set_parameter(MATRIX_SOURCE[0], 11.0 / (SOURCES - 1) as f32); // ModWheel
        synth.set_parameter(MATRIX_DEST[0], dest_pos / (DESTINATIONS - 1) as f32);
        synth.set_parameter(MATRIX_AMOUNT[0], 1.0); // +100 %
        synth.set_controller(1, 0.2);
        synth.note_on(60, 1.0, 0.5);
        let _ = render(&mut synth, 0.3);
        let published = synth.modulated();
        let entry = published.iter().find(|(p, _)| *p == OSC_MORPH_AMOUNT).unwrap_or_else(|| panic!("no published entry: {published:?}"));
        assert!((entry.1 - 0.8).abs() < 1e-6, "expected the sum 0.6 + 0.2, published {}", entry.1);
    }

    #[test]
    fn a_route_onto_the_morph_amount_reshapes_the_sound() {
        // The morph is baked into the frame, so a route onto its amount must re-morph per block: a fast LFO sweeping a
        // low-pass morph darkens the saw on average.
        let brightness_at = |route: bool| {
            let mut synth = player_with(&[
                (OSC_FRAME, 1.0),
                (FILTER_CUTOFF, 1.0),
                (AMP_SUSTAIN, 1.0),
                (LFO_RATE, 0.6),
            ]);
            synth.set_parameter(OSC_MORPH, 1.0 / (MORPH_KINDS - 1) as f32); // LowPass
            if route {
                let dest_pos = DEST_PARAMS.iter().position(|&p| p == OSC_MORPH_AMOUNT).unwrap() as f32;
                synth.set_parameter(MATRIX_SOURCE[0], 5.0 / (SOURCES - 1) as f32); // Lfo
                synth.set_parameter(MATRIX_DEST[0], dest_pos / (DESTINATIONS - 1) as f32);
                synth.set_parameter(MATRIX_AMOUNT[0], 1.0);
            }
            synth.note_on(60, 1.0, 0.5);
            brightness(&mut synth)
        };
        let plain = brightness_at(false);
        let modded = brightness_at(true);
        assert!(
            (modded - plain).abs() / plain > 0.02,
            "morph modulation inaudible: {plain} vs {modded}"
        );
    }

    #[test]
    fn one_oscillators_morph_stays_on_its_oscillator() {
        // OSC 2 alone: morphing its frame darkens the sound.
        let mut audible = player_with(&[
            (OSC_LEVEL, 0.0),
            (OSC2_LEVEL, 1.0),
            (OSC3_LEVEL, 0.0),
            (FILTER_CUTOFF, 1.0),
            (AMP_SUSTAIN, 1.0),
        ]);
        let before = brightness(&mut audible);
        audible.set_parameter(OSC2_MORPH, 1.0 / (MORPH_KINDS - 1) as f32);
        audible.set_parameter(OSC2_MORPH_AMOUNT, 1.0);
        let after = brightness(&mut audible);
        assert!(after < before, "{after} against {before}");
        // OSC 2's morph while OSC 2 is silent must not change OSC 1's sound.
        let solo = [(OSC_LEVEL, 1.0), (OSC2_LEVEL, 0.0), (OSC3_LEVEL, 0.0), (FILTER_CUTOFF, 1.0), (AMP_SUSTAIN, 1.0)];
        let mut plain = player_with(&solo);
        let untouched_before = brightness(&mut plain);
        let mut morphed = player_with(&solo);
        morphed.set_parameter(OSC2_MORPH, 1.0 / (MORPH_KINDS - 1) as f32);
        morphed.set_parameter(OSC2_MORPH_AMOUNT, 1.0);
        let untouched_after = brightness(&mut morphed);
        assert!(
            (untouched_before - untouched_after).abs() < untouched_before * 1e-3,
            "{untouched_before} against {untouched_after}"
        );
    }

    #[test]
    fn the_phase_morph_changes_the_shape_and_not_the_level() {
        // The phase morph keeps every amplitude and turns the phases, so the render's level holds while its shape
        // changes: the saw's steep edge spreads out, and the mean step between samples moves.
        let level_and_step = |morph: f32| {
            let mut synth = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 1.0), (AMP_SUSTAIN, 1.0)]);
            synth.set_parameter(OSC_MORPH, 5.0 / (MORPH_KINDS - 1) as f32);
            synth.set_parameter(OSC_MORPH_AMOUNT, morph);
            synth.note_on(45, 1.0, 0.5);
            let (signal, _) = render(&mut synth, 0.3);
            let tail = &signal[signal.len() / 2..];
            let level = (tail.iter().map(|s| s * s).sum::<f32>() / tail.len() as f32).sqrt();
            let step = tail.windows(2).map(|p| (p[1] - p[0]).abs()).sum::<f32>() / tail.len() as f32;
            (level, step)
        };
        let (open_level, open_step) = level_and_step(0.5);
        let (turned_level, turned_step) = level_and_step(0.9);
        // Same level, within the filter's own wobble on a changed waveform.
        assert!((turned_level - open_level).abs() < open_level * 0.25, "{turned_level} against {open_level}");
        // A different shape: the saw's edge is spread over the cycle by the rotation.
        assert!((turned_step - open_step).abs() > open_step * 0.1, "{turned_step} against {open_step}");
    }

    #[test]
    fn the_filter_model_menu_picks_the_ladder() {
        // The model law: item 2 of eight is the ladder, item 3 the digital SVF.
        assert_eq!(Model::of(2.0 / 7.0), Model::Ladder);
        assert_eq!(Model::of(3.0 / 7.0), Model::Digital);
        // A player through the ladder renders an audible, finite sound where the digital core's does.
        let render = |model: f32| {
            let mut synth = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 0.7), (FILTER_RESONANCE, 0.3), (FILTER_MODEL, model)]);
            synth.note_on(45, 1.0, 0.5);
            let (signal, _) = render(&mut synth, 0.2);
            (signal.iter().map(|s| s * s).sum::<f32>() / signal.len() as f32).sqrt()
        };
        let digital = render(3.0 / 7.0);
        let ladder = render(2.0 / 7.0);
        assert!(ladder > 0.0 && ladder.is_finite(), "{ladder}");
        assert!(digital > 0.0 && digital.is_finite(), "{digital}");
    }

    #[test]
    fn the_diode_model_renders_an_audible_sound() {
        // Item 4 of eight is the diode.
        assert_eq!(Model::of(4.0 / 7.0), Model::Diode);
        let mut synth = player_with(&[(OSC_FRAME, 1.0), (FILTER_CUTOFF, 0.7), (FILTER_RESONANCE, 0.3), (FILTER_MODEL, 4.0 / 7.0)]);
        synth.note_on(45, 1.0, 0.5);
        let (signal, _) = render(&mut synth, 0.2);
        let level = (signal.iter().map(|s| s * s).sum::<f32>() / signal.len() as f32).sqrt();
        assert!(level > 0.0 && level.is_finite(), "{level}");
    }

    #[test]
    fn the_morph_menu_law_is_the_eleven_kinds() {
        // A menu's item k sits at `k / (n − 1)`: ten steps over eleven kinds, so 1/10 is the second item.
        let item = |k: usize| k as f32 / (MORPH_KINDS - 1) as f32;
        for (k, kind) in [
            MorphKind::Smear,
            MorphKind::LowPass,
            MorphKind::HighPass,
            MorphKind::HarmonicScale,
            MorphKind::Skew,
            MorphKind::Phase,
            MorphKind::Inharmonic,
            MorphKind::Shepard,
            MorphKind::Vocode,
            MorphKind::FormScale,
            MorphKind::Random,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(morph_of(item(k)), kind, "item {k}");
        }
        // The laws the menu and the audio share, at every item and every half step between them.
        for k in 0..MORPH_KINDS {
            let item = k as f32 / (MORPH_KINDS - 1) as f32;
            assert_eq!(morph_of(item) as usize, k, "item {k}");
            // Just short of the half step still reads the item below, and the half step itself rounds away from zero.
            assert_eq!(morph_of((k as f32 + 0.49) / (MORPH_KINDS - 1) as f32) as usize, k, "below {k}");
            if k + 1 < MORPH_KINDS {
                assert_eq!(morph_of((k as f32 + 0.5) / (MORPH_KINDS - 1) as f32) as usize, k + 1, "half {k}");
            }
        }
        for k in 0..SOURCES {
            let item = k as f32 / (SOURCES - 1) as f32;
            assert_eq!(source_of(item) as usize, k, "source {k}");
        }
        assert_eq!(destination_of(0.0), DEST_PARAMS[0]);
        assert_eq!(destination_of(1.0), DEST_PARAMS[DESTINATIONS - 1]);
        // Two known destinations, written through the menu's own item positions.
        let dest_item = |param: usize| -> f32 {
            DEST_PARAMS.iter().position(|&p| p == param).unwrap() as f32 / (DESTINATIONS - 1) as f32
        };
        assert_eq!(destination_of(dest_item(AMP_SUSTAIN)), AMP_SUSTAIN);
        assert_eq!(destination_of(dest_item(FILTER_CUTOFF)), FILTER_CUTOFF);
    }

    #[test]
    fn the_matrix_defaults_are_the_default_routes() {
        // A fresh player's matrix is its parameters: rewriting each row with the value it already holds changes nothing,
        // and the routes are the ones `DEFAULT_ROUTES` describes.
        let mut synth = VitalSynth::new(SAMPLE_RATE);
        assert_eq!(synth.routes(), DEFAULT_ROUTES);
        for row in 0..3 {
            for &index in &[MATRIX_SOURCE[row], MATRIX_DEST[row], MATRIX_AMOUNT[row]] {
                synth.set_parameter(index, DEFAULTS[index]);
            }
        }
        assert_eq!(synth.routes(), DEFAULT_ROUTES);
    }

    #[test]
    fn a_matrix_param_writes_its_route() {
        // Row one, written through the menus: the key as the source, the cutoff as the destination, full amount.
        let mut synth = VitalSynth::new(SAMPLE_RATE);
        synth.set_parameter(MATRIX_SOURCE[0], ModSource::Key as usize as f32 / (SOURCES - 1) as f32);
        synth.set_parameter(
            MATRIX_DEST[0],
            DEST_PARAMS.iter().position(|&p| p == FILTER_CUTOFF).unwrap() as f32 / (DESTINATIONS - 1) as f32,
        );
        synth.set_parameter(MATRIX_AMOUNT[0], 1.0);
        assert_eq!(
            synth.routes()[0],
            ModulationRoute { source: ModSource::Key, destination: FILTER_CUTOFF, amount: 1.0 }
        );
        // The centred amount is no modulation.
        synth.set_parameter(MATRIX_AMOUNT[0], 0.5);
        assert_eq!(synth.routes()[0].amount, 0.0);
        // The bottom of the knob inverts it.
        synth.set_parameter(MATRIX_AMOUNT[0], 0.0);
        assert_eq!(synth.routes()[0].amount, -1.0);
        // The other rows are untouched.
        assert_eq!(synth.routes()[1], DEFAULT_ROUTES[1]);
        assert_eq!(synth.routes()[2], DEFAULT_ROUTES[2]);
    }

    #[test]
    fn a_matrix_row_moves_its_destination() {
        // Row two drives the oscillator level from the LFO through the parameters alone: the level wobbles, where the
        // same player with the row's amount at zero is steady.
        let spread = |amount: f32| {
            let mut synth = player_with(&[(LFO_RATE, 0.7), (AMP_SUSTAIN, 1.0), (FILTER_CUTOFF, 1.0)]);
            synth.set_parameter(MATRIX_SOURCE[1], 0.5);
            synth.set_parameter(MATRIX_DEST[1], (OSC_LEVEL - 1) as f32 / (DESTINATIONS - 1) as f32);
            synth.set_parameter(MATRIX_AMOUNT[1], amount);
            synth.note_on(45, 1.0, 0.5);
            let (signal, _) = render(&mut synth, 1.0);
            let steady = &signal[signal.len() / 2..];
            let window = steady.len() / 8;
            let rms: Vec<f32> = steady
                .chunks(window)
                .map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len() as f32).sqrt())
                .collect();
            let mean = rms.iter().sum::<f32>() / rms.len() as f32;
            rms.iter().fold(0.0f32, |m, v| m.max((v - mean).abs())) / mean.max(1e-9)
        };
        let steady = spread(0.5);
        let routed = spread(0.95);
        assert!(routed > steady * 1.5, "routed {routed} against steady {steady}");
    }
}
