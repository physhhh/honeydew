//! Vital: a port of Matt Tytel's open-source wavetable synthesizer (GPLv3), built into Honeydew.
//!
//! The DSP is Vital's own C++ (vendored in `cpp/`, compiled by `build.rs`, no JUCE); this crate is the
//! instrument shell: parameters, MIDI handling, the editor.

pub mod engine;
pub mod layout;
#[cfg(feature = "editor")]
pub mod editor;
pub mod params;

/// Hand-drawn wavetables waiting to be installed on the audio thread.
pub mod waveq {
    use std::sync::Mutex;

    /// (osc index, flat (x, y) stroke points)
    pub static QUEUE: Mutex<Vec<(usize, Vec<f32>)>> = Mutex::new(Vec::new());

    /// (osc, mono samples, sample rate, frames) imported from a wav file.
    pub static IMPORT_QUEUE: Mutex<Vec<(usize, Vec<f32>, i32, i32)>> = Mutex::new(Vec::new());

    /// Keyboard notes from the editor: (note, on, velocity).
    pub static NOTES: Mutex<Vec<(u8, bool, f32)>> = Mutex::new(Vec::new());

    pub fn note(note: u8, on: bool) {
        if let Ok(mut q) = NOTES.lock() {
            q.push((note, on, 0.8));
        }
    }

    pub fn push_import(osc: usize, mono: Vec<f32>, rate: i32) {
        if let Ok(mut q) = IMPORT_QUEUE.lock() {
            q.push((osc, mono, rate, 1));
        }
    }

    pub fn push(osc: usize, pts: &[f32; 64]) {
        let mut stroke = Vec::with_capacity(128);
        for (i, v) in pts.iter().enumerate() {
            stroke.push(i as f32 / 63.0);
            stroke.push(*v);
        }
        if let Ok(mut q) = QUEUE.lock() {
            q.push((osc, stroke));
        }
    }
}
pub mod view;

use std::sync::Arc;

use nih_plug::prelude::*;

use params::{VitalParams, MOD_AMOUNT_NAMES, MOD_DESTS, MOD_SOURCES};

pub struct Vital {
    params: Arc<VitalParams>,
    engine: engine::Engine,
    /// What each modulation slot is connected to ((source, destination) indices; -1 = none).
    mod_state: [(i32, i32); 8],
    /// The builtin shape each oscillator's wavetable was set to (-1 = untouched).
    shape_state: [i32; 3],
    /// Oscillators whose wavetable was replaced by a hand-drawn stroke.
    custom_wave: [bool; 3],
}

impl Default for Vital {
    fn default() -> Self {
        Self {
            params: Arc::new(VitalParams::default()),
            engine: engine::Engine::new(44100.0),
            mod_state: [(-1, -1); 8],
            shape_state: [-1; 3],
            custom_wave: [false; 3],
        }
    }
}

impl Plugin for Vital {
    const NAME: &'static str = "Vital";
    const VENDOR: &'static str = "Lemon Studio";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: std::num::NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];
    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    #[cfg(feature = "editor")]
    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        Some(Box::new(editor::VitalEditor::new(self.params.clone())))
    }

    fn initialize(
        &mut self,
        _layout: &AudioIOLayout,
        config: &BufferConfig,
        _ctx: &mut impl InitContext<Self>,
    ) -> bool {
        self.engine = engine::Engine::new(config.sample_rate);
        true
    }

    fn reset(&mut self) {
        self.mod_state = [(-1, -1); 8];
        self.engine = engine::Engine::new(self.engine.rate() as f32);
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        ctx: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        self.params.apply(&self.engine);
        self.apply_shapes();
        self.apply_modulations();
        self.apply_hand_drawn_waves();
        let len = buffer.samples();
        let out = buffer.as_slice();
        for ch in out.iter_mut() {
            ch.fill(0.0);
        }
        if out.len() < 2 {
            return ProcessStatus::Normal;
        }
        let mut at = 0usize;
        while let Some(ev) = ctx.next_event() {
            let t = (ev.timing() as usize).min(len);
            if t > at {
                let (left, right) = out.split_at_mut(1);
                self.engine.render(&mut left[0][at..t], &mut right[0][at..t]);
                at = t;
            }
            match ev {
                NoteEvent::NoteOn { note, velocity, .. } => self.engine.note_on(note, velocity),
                NoteEvent::NoteOff { note, .. } => self.engine.note_off(note),
                NoteEvent::Choke { note, .. } => self.engine.note_off(note),
                NoteEvent::MidiCC { cc: 120 | 123, .. } => {
                    for note in 0..128u8 {
                        self.engine.note_off(note);
                    }
                }
                _ => {}
            }
        }
        if at < len {
            let (left, right) = out.split_at_mut(1);
            self.engine.render(&mut left[0][at..len], &mut right[0][at..len]);
        }
        ProcessStatus::KeepAlive
    }
}

impl Vital {
    /// Install a builtin shape when its parameter changed.
    fn apply_shapes(&mut self) {
        for i in 0..3 {
            let shape = self.params.osc_shape(i).round() as i32;
            if shape != self.shape_state[i] {
                self.custom_wave[i] = false;
                if self.engine.set_shape(i, shape) {
                    self.shape_state[i] = shape;
                }
            }
        }
    }

    fn apply_hand_drawn_waves(&mut self) {
        let Ok(mut q) = crate::waveq::QUEUE.lock() else { return };
        for (osc, stroke) in q.drain(..) {
            if self.engine.wavetable_draw(osc, &stroke, 128, 0.0) {
                self.custom_wave[osc] = true;
            }
        }
        if let Ok(mut nq) = crate::waveq::NOTES.lock() {
            for (note, on, vel) in nq.drain(..) {
                if on { self.engine.note_on(note, vel); } else { self.engine.note_off(note); }
            }
        }
        if let Ok(mut q) = crate::waveq::IMPORT_QUEUE.lock() {
            for (osc, mono, rate, frames) in q.drain(..) {
                if self.engine.wavetable_import(osc, &mono, rate, 0, frames) {
                    self.custom_wave[osc] = true;
                }
            }
        }
    }

    /// Reconnect the matrix rows whose source/destination changed, and follow the amounts.
    fn apply_modulations(&mut self) {
        for i in 0..8 {
            let source = self.params.mod_source(i).round().clamp(0.0, (MOD_SOURCES.len() - 1) as f32) as usize;
            let dest = self.params.mod_dest(i).round().clamp(0.0, (MOD_DESTS.len() - 1) as f32) as usize;
            let amount = self.params.mod_amount(i);
            let key = (source as i32, dest as i32);
            if amount.abs() < 0.001 {
                if self.mod_state[i] != (-1, -1) {
                    self.engine.disconnect_modulation(i);
                    self.mod_state[i] = (-1, -1);
                }
            } else if self.mod_state[i] != key {
                if self.mod_state[i] != (-1, -1) {
                    self.engine.disconnect_modulation(i);
                }
                if self.engine.connect_modulation(i, MOD_SOURCES[source], MOD_DESTS[dest]) {
                    self.mod_state[i] = key;
                }
            }
            self.engine.set(MOD_AMOUNT_NAMES[i], amount);
        }
    }
}

impl ClapPlugin for Vital {
    const CLAP_ID: &'static str = "org.openstudio.vital";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Vital: a wavetable synthesizer (port)");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for Vital {
    const VST3_CLASS_ID: [u8; 16] = *b"OpenStudioVital!";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

#[cfg(not(feature = "linked"))]
nih_export_clap!(Vital);
os_plugkit::linked_clap_entry!(Vital);
