//! Vital: a port of Matt Tytel's open-source wavetable synthesizer (GPLv3), built into Honeydew.
//!
//! The DSP is Vital's own C++ (vendored in `cpp/`, compiled by `build.rs`, no JUCE); this crate is the
//! instrument shell: parameters, MIDI handling, the editor.

pub mod engine;
#[cfg(feature = "editor")]
pub mod editor;
pub mod params;

use std::sync::Arc;

use nih_plug::prelude::*;

use params::VitalParams;

pub struct Vital {
    params: Arc<VitalParams>,
    engine: engine::Engine,
}

impl Default for Vital {
    fn default() -> Self {
        Self {
            params: Arc::new(VitalParams::default()),
            engine: engine::Engine::new(44100.0),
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
        self.engine = engine::Engine::new(self.engine.rate() as f32);
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        ctx: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        self.params.apply(&self.engine);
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
