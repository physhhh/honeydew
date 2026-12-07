//! The exposed parameters. Vital's engine has ~770 controls; this first pass exposes the ones the VOICE
//! view needs and maps them to the engine's own names/units in `apply`.

use nih_plug::prelude::*;
use std::sync::Arc;

fn linear(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min, max })
}

#[derive(Params)]
pub struct VitalParams {
    #[id = "master"]
    pub master: FloatParam,
    #[id = "m1"]
    pub macro_1: FloatParam,
    #[id = "m2"]
    pub macro_2: FloatParam,
    #[id = "m3"]
    pub macro_3: FloatParam,
    #[id = "m4"]
    pub macro_4: FloatParam,

    #[id = "o1lev"]
    pub osc1_level: FloatParam,
    #[id = "o1pan"]
    pub osc1_pan: FloatParam,
    #[id = "o1tr"]
    pub osc1_transpose: FloatParam,
    #[id = "o1uni"]
    pub osc1_unison: FloatParam,
    #[id = "o1det"]
    pub osc1_detune: FloatParam,
    #[id = "o1fr"]
    pub osc1_frame: FloatParam,

    #[id = "o2lev"]
    pub osc2_level: FloatParam,
    #[id = "o2pan"]
    pub osc2_pan: FloatParam,
    #[id = "o2tr"]
    pub osc2_transpose: FloatParam,
    #[id = "o2uni"]
    pub osc2_unison: FloatParam,
    #[id = "o2det"]
    pub osc2_detune: FloatParam,
    #[id = "o2fr"]
    pub osc2_frame: FloatParam,

    #[id = "o3lev"]
    pub osc3_level: FloatParam,
    #[id = "o3pan"]
    pub osc3_pan: FloatParam,
    #[id = "o3tr"]
    pub osc3_transpose: FloatParam,
    #[id = "o3uni"]
    pub osc3_unison: FloatParam,
    #[id = "o3det"]
    pub osc3_detune: FloatParam,
    #[id = "o3fr"]
    pub osc3_frame: FloatParam,

    #[id = "f1cut"]
    pub filter1_cutoff: FloatParam,
    #[id = "f1res"]
    pub filter1_resonance: FloatParam,
    #[id = "f1drv"]
    pub filter1_drive: FloatParam,
    #[id = "f1sty"]
    pub filter1_style: FloatParam,

    #[id = "f2cut"]
    pub filter2_cutoff: FloatParam,
    #[id = "f2res"]
    pub filter2_resonance: FloatParam,
    #[id = "f2drv"]
    pub filter2_drive: FloatParam,
    #[id = "f2sty"]
    pub filter2_style: FloatParam,

    #[id = "e1a"]
    pub env1_attack: FloatParam,
    #[id = "e1d"]
    pub env1_decay: FloatParam,
    #[id = "e1s"]
    pub env1_sustain: FloatParam,
    #[id = "e1r"]
    pub env1_release: FloatParam,

    #[id = "poly"]
    pub polyphony: FloatParam,
    #[id = "f1on"]
    pub filter1_on: FloatParam,
    #[id = "f2on"]
    pub filter2_on: FloatParam,
    #[id = "o1dst"]
    pub osc1_destination: FloatParam,
    #[id = "o2dst"]
    pub osc2_destination: FloatParam,
    #[id = "o3dst"]
    pub osc3_destination: FloatParam,
}

impl Default for VitalParams {
    fn default() -> Self {
        Self {
            master: linear("Master", 0.74, 0.0, 1.0),
            macro_1: linear("Macro 1", 0.0, 0.0, 1.0),
            macro_2: linear("Macro 2", 0.0, 0.0, 1.0),
            macro_3: linear("Macro 3", 0.0, 0.0, 1.0),
            macro_4: linear("Macro 4", 0.0, 0.0, 1.0),
            osc1_level: linear("Osc 1 Level", 0.8, 0.0, 1.0),
            osc1_pan: linear("Osc 1 Pan", 0.0, -1.0, 1.0),
            osc1_transpose: linear("Osc 1 Transpose", 0.0, -48.0, 48.0),
            osc1_unison: linear("Osc 1 Unison", 1.0, 1.0, 16.0),
            osc1_detune: linear("Osc 1 Detune", 0.0, 0.0, 1.0),
            osc1_frame: linear("Osc 1 Frame", 0.0, 0.0, 1.0),
            osc2_level: linear("Osc 2 Level", 0.0, 0.0, 1.0),
            osc2_pan: linear("Osc 2 Pan", 0.0, -1.0, 1.0),
            osc2_transpose: linear("Osc 2 Transpose", 0.0, -48.0, 48.0),
            osc2_unison: linear("Osc 2 Unison", 1.0, 1.0, 16.0),
            osc2_detune: linear("Osc 2 Detune", 0.0, 0.0, 1.0),
            osc2_frame: linear("Osc 2 Frame", 0.0, 0.0, 1.0),
            osc3_level: linear("Osc 3 Level", 0.0, 0.0, 1.0),
            osc3_pan: linear("Osc 3 Pan", 0.0, -1.0, 1.0),
            osc3_transpose: linear("Osc 3 Transpose", 0.0, -48.0, 48.0),
            osc3_unison: linear("Osc 3 Unison", 1.0, 1.0, 16.0),
            osc3_detune: linear("Osc 3 Detune", 0.0, 0.0, 1.0),
            osc3_frame: linear("Osc 3 Frame", 0.0, 0.0, 1.0),
            filter1_cutoff: linear("Filter 1 Cutoff", 60.0, 8.0, 136.0),
            filter1_resonance: linear("Filter 1 Resonance", 0.0, 0.0, 1.0),
            filter1_drive: linear("Filter 1 Drive", 0.0, 0.0, 1.0),
            filter1_style: linear("Filter 1 Style", 0.0, 0.0, 9.0),
            filter2_cutoff: linear("Filter 2 Cutoff", 60.0, 8.0, 136.0),
            filter2_resonance: linear("Filter 2 Resonance", 0.0, 0.0, 1.0),
            filter2_drive: linear("Filter 2 Drive", 0.0, 0.0, 1.0),
            filter2_style: linear("Filter 2 Style", 0.0, 0.0, 9.0),
            env1_attack: linear("Env 1 Attack", 0.15, 0.0, 1.0),
            env1_decay: linear("Env 1 Decay", 0.4, 0.0, 1.0),
            env1_sustain: linear("Env 1 Sustain", 0.8, 0.0, 1.0),
            env1_release: linear("Env 1 Release", 0.3, 0.0, 1.0),
            polyphony: linear("Polyphony", 16.0, 1.0, 32.0),
            filter1_on: linear("Filter 1 On", 0.0, 0.0, 1.0),
            filter2_on: linear("Filter 2 On", 0.0, 0.0, 1.0),
            osc1_destination: linear("Osc 1 Destination", 0.0, 0.0, 3.0),
            osc2_destination: linear("Osc 2 Destination", 0.0, 0.0, 3.0),
            osc3_destination: linear("Osc 3 Destination", 0.0, 0.0, 3.0),
        }
    }
}

impl VitalParams {
    /// Push every exposed parameter into the engine (Vital's engine stores them as plain values).
    /// Names are `'static` so the engine can cache their C strings: no allocation on the audio thread.
    pub fn apply(&self, engine: &crate::engine::Engine) {
        let v = |p: &FloatParam| p.value();
        let seconds = |p: &FloatParam| v(p) * 2.38;
        engine.set("volume", v(&self.master) * 7399.44);
        engine.set("macro_control_1", v(&self.macro_1));
        engine.set("macro_control_2", v(&self.macro_2));
        engine.set("macro_control_3", v(&self.macro_3));
        engine.set("macro_control_4", v(&self.macro_4));
        const OSC_NAMES: [[&str; 6]; 3] = [
            ["osc_1_level", "osc_1_pan", "osc_1_transpose", "osc_1_unison_voices", "osc_1_unison_detune", "osc_1_wave_frame"],
            ["osc_2_level", "osc_2_pan", "osc_2_transpose", "osc_2_unison_voices", "osc_2_unison_detune", "osc_2_wave_frame"],
            ["osc_3_level", "osc_3_pan", "osc_3_transpose", "osc_3_unison_voices", "osc_3_unison_detune", "osc_3_wave_frame"],
        ];
        let osc_values: [[&FloatParam; 6]; 3] = [
            [&self.osc1_level, &self.osc1_pan, &self.osc1_transpose, &self.osc1_unison, &self.osc1_detune, &self.osc1_frame],
            [&self.osc2_level, &self.osc2_pan, &self.osc2_transpose, &self.osc2_unison, &self.osc2_detune, &self.osc2_frame],
            [&self.osc3_level, &self.osc3_pan, &self.osc3_transpose, &self.osc3_unison, &self.osc3_detune, &self.osc3_frame],
        ];
        for i in 0..3 {
            for j in 0..6 {
                engine.set(OSC_NAMES[i][j], v(osc_values[i][j]));
            }
        }
        const FILTER_NAMES: [[&str; 4]; 2] = [
            ["filter_1_cutoff", "filter_1_resonance", "filter_1_drive", "filter_1_style"],
            ["filter_2_cutoff", "filter_2_resonance", "filter_2_drive", "filter_2_style"],
        ];
        let filter_values: [[&FloatParam; 4]; 2] = [
            [&self.filter1_cutoff, &self.filter1_resonance, &self.filter1_drive, &self.filter1_style],
            [&self.filter2_cutoff, &self.filter2_resonance, &self.filter2_drive, &self.filter2_style],
        ];
        for i in 0..2 {
            // Vital's init patch leaves both filters off; their knobs stay neutral until an on-switch exists.
            let on = if i == 0 { v(&self.filter1_on) } else { v(&self.filter2_on) };
            engine.set(if i == 0 { "filter_1_on" } else { "filter_2_on" }, if on > 0.5 { 1.0 } else { 0.0 });
            for j in 0..4 {
                engine.set(FILTER_NAMES[i][j], v(filter_values[i][j]));
            }
        }
        engine.set("env_1_attack", seconds(&self.env1_attack));
        engine.set("env_1_decay", seconds(&self.env1_decay));
        engine.set("env_1_sustain", v(&self.env1_sustain));
        engine.set("env_1_release", seconds(&self.env1_release));
        engine.set("polyphony", v(&self.polyphony));
        engine.set("osc_1_destination", v(&self.osc1_destination));
        engine.set("osc_2_destination", v(&self.osc2_destination));
        engine.set("osc_3_destination", v(&self.osc3_destination));
    }
}

pub fn params() -> Arc<VitalParams> {
    Arc::new(VitalParams::default())
}
