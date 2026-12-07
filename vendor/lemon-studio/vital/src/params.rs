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
    #[id = "o1ph"]
    pub osc1_phase: FloatParam,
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
    #[id = "o2ph"]
    pub osc2_phase: FloatParam,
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
    #[id = "o3ph"]
    pub osc3_phase: FloatParam,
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
    #[id = "e1ap"]
    pub env1_attack_power: FloatParam,
    #[id = "e1dp"]
    pub env1_decay_power: FloatParam,
    #[id = "e1rp"]
    pub env1_release_power: FloatParam,

    #[id = "poly"]
    pub polyphony: FloatParam,
    #[id = "voices"]
    pub voices: FloatParam,
    #[id = "bend"]
    pub bend: FloatParam,
    #[id = "veltrk"]
    pub veltrk: FloatParam,
    #[id = "spread"]
    pub spread: FloatParam,
    #[id = "glide"]
    pub glide: FloatParam,
    #[id = "slope"]
    pub slope: FloatParam,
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
    #[id = "o1shp"]
    pub osc1_shape: FloatParam,
    #[id = "o2shp"]
    pub osc2_shape: FloatParam,
    #[id = "o3shp"]
    pub osc3_shape: FloatParam,
    #[id = "o1pmorph"]
    pub osc1_pmorph: FloatParam,
    #[id = "o2pmorph"]
    pub osc2_pmorph: FloatParam,
    #[id = "o3pmorph"]
    pub osc3_pmorph: FloatParam,
    #[id = "l1freq"]
    pub lfo1_rate: FloatParam,
    #[id = "l1sync"]
    pub lfo1_sync: FloatParam,
    #[id = "o1morph"]
    pub osc1_morph: FloatParam,
    #[id = "o2morph"]
    pub osc2_morph: FloatParam,
    #[id = "o3morph"]
    pub osc3_morph: FloatParam,
    #[id = "o1on"]
    pub osc1_on: FloatParam,
    #[id = "o2on"]
    pub osc2_on: FloatParam,
    #[id = "o3on"]
    pub osc3_on: FloatParam,
    #[id = "noise"]
    pub noise_on: FloatParam,
    #[id = "ms1"]
    pub mod1_src: FloatParam,
    #[id = "md1"]
    pub mod1_dst: FloatParam,
    #[id = "ma1"]
    pub mod1_amt: FloatParam,
    #[id = "ms2"]
    pub mod2_src: FloatParam,
    #[id = "md2"]
    pub mod2_dst: FloatParam,
    #[id = "ma2"]
    pub mod2_amt: FloatParam,
    #[id = "ms3"]
    pub mod3_src: FloatParam,
    #[id = "md3"]
    pub mod3_dst: FloatParam,
    #[id = "ma3"]
    pub mod3_amt: FloatParam,
    #[id = "ms4"]
    pub mod4_src: FloatParam,
    #[id = "md4"]
    pub mod4_dst: FloatParam,
    #[id = "ma4"]
    pub mod4_amt: FloatParam,
    #[id = "ms5"]
    pub mod5_src: FloatParam,
    #[id = "md5"]
    pub mod5_dst: FloatParam,
    #[id = "ma5"]
    pub mod5_amt: FloatParam,
    #[id = "ms6"]
    pub mod6_src: FloatParam,
    #[id = "md6"]
    pub mod6_dst: FloatParam,
    #[id = "ma6"]
    pub mod6_amt: FloatParam,
    #[id = "ms7"]
    pub mod7_src: FloatParam,
    #[id = "md7"]
    pub mod7_dst: FloatParam,
    #[id = "ma7"]
    pub mod7_amt: FloatParam,
    #[id = "ms8"]
    pub mod8_src: FloatParam,
    #[id = "md8"]
    pub mod8_dst: FloatParam,
    #[id = "ma8"]
    pub mod8_amt: FloatParam,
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
            osc1_phase: linear("Osc 1 Phase", 0.0, 0.0, 1.0),
            osc2_phase: linear("Osc 2 Phase", 0.0, 0.0, 1.0),
            osc3_phase: linear("Osc 3 Phase", 0.0, 0.0, 1.0),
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
            env1_attack_power: linear("Env 1 Attack Curve", 1.0, 0.1, 4.0),
            env1_decay_power: linear("Env 1 Decay Curve", 1.0, 0.1, 4.0),
            env1_release_power: linear("Env 1 Release Curve", 1.0, 0.1, 4.0),
            polyphony: linear("Polyphony", 16.0, 1.0, 32.0),
            voices: linear("Voices", 16.0, 1.0, 32.0),
            bend: linear("Bend Range", 2.0, 0.0, 24.0),
            veltrk: linear("Velocity Track", 0.5, 0.0, 1.0),
            spread: linear("Voice Spread", 0.0, -1.0, 1.0),
            glide: linear("Glide", 0.0, 0.0, 2.0),
            slope: linear("Portamento Slope", 0.5, 0.0, 1.0),
            filter1_on: linear("Filter 1 On", 0.0, 0.0, 1.0),
            filter2_on: linear("Filter 2 On", 0.0, 0.0, 1.0),
            osc1_destination: linear("Osc 1 Destination", 0.0, 0.0, 3.0),
            osc2_destination: linear("Osc 2 Destination", 0.0, 0.0, 3.0),
            osc3_destination: linear("Osc 3 Destination", 0.0, 0.0, 3.0),
            osc1_shape: linear("Osc 1 Shape", 5.0, 0.0, 5.0),
            osc2_shape: linear("Osc 2 Shape", 0.0, 0.0, 5.0),
            osc3_shape: linear("Osc 3 Shape", 0.0, 0.0, 5.0),
            osc1_pmorph: linear("Osc 1 Phase Morph", 0.0, 0.0, 6.0),
            osc2_pmorph: linear("Osc 2 Phase Morph", 0.0, 0.0, 6.0),
            osc3_pmorph: linear("Osc 3 Phase Morph", 0.0, 0.0, 6.0),
            lfo1_rate: linear("LFO 1 Rate", 0.5, 0.0, 1.0),
            lfo1_sync: linear("LFO 1 Sync", 1.0, 0.0, 1.0),
            osc1_morph: linear("Osc 1 Morph", 0.0, 0.0, 6.0),
            osc2_morph: linear("Osc 2 Morph", 0.0, 0.0, 6.0),
            osc3_morph: linear("Osc 3 Morph", 0.0, 0.0, 6.0),
            osc1_on: linear("Osc 1 On", 1.0, 0.0, 1.0),
            osc2_on: linear("Osc 2 On", 0.0, 0.0, 1.0),
            osc3_on: linear("Osc 3 On", 0.0, 0.0, 1.0),
            noise_on: linear("Noise On", 0.0, 0.0, 1.0),
            mod1_src: linear("Mod 1 Source", 0.0, 0.0, 7.0),
            mod1_dst: linear("Mod 1 Destination", 0.0, 0.0, 7.0),
            mod1_amt: linear("Mod 1 Amount", 0.0, -1.0, 1.0),
            mod2_src: linear("Mod 2 Source", 0.0, 0.0, 7.0),
            mod2_dst: linear("Mod 2 Destination", 0.0, 0.0, 7.0),
            mod2_amt: linear("Mod 2 Amount", 0.0, -1.0, 1.0),
            mod3_src: linear("Mod 3 Source", 0.0, 0.0, 7.0),
            mod3_dst: linear("Mod 3 Destination", 0.0, 0.0, 7.0),
            mod3_amt: linear("Mod 3 Amount", 0.0, -1.0, 1.0),
            mod4_src: linear("Mod 4 Source", 0.0, 0.0, 7.0),
            mod4_dst: linear("Mod 4 Destination", 0.0, 0.0, 7.0),
            mod4_amt: linear("Mod 4 Amount", 0.0, -1.0, 1.0),
            mod5_src: linear("Mod 5 Source", 0.0, 0.0, 7.0),
            mod5_dst: linear("Mod 5 Destination", 0.0, 0.0, 7.0),
            mod5_amt: linear("Mod 5 Amount", 0.0, -1.0, 1.0),
            mod6_src: linear("Mod 6 Source", 0.0, 0.0, 7.0),
            mod6_dst: linear("Mod 6 Destination", 0.0, 0.0, 7.0),
            mod6_amt: linear("Mod 6 Amount", 0.0, -1.0, 1.0),
            mod7_src: linear("Mod 7 Source", 0.0, 0.0, 7.0),
            mod7_dst: linear("Mod 7 Destination", 0.0, 0.0, 7.0),
            mod7_amt: linear("Mod 7 Amount", 0.0, -1.0, 1.0),
            mod8_src: linear("Mod 8 Source", 0.0, 0.0, 7.0),
            mod8_dst: linear("Mod 8 Destination", 0.0, 0.0, 7.0),
            mod8_amt: linear("Mod 8 Amount", 0.0, -1.0, 1.0),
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
        engine.set("env_1_attack_power", v(&self.env1_attack_power));
        engine.set("env_1_decay_power", v(&self.env1_decay_power));
        engine.set("env_1_release_power", v(&self.env1_release_power));
        engine.set("polyphony", v(&self.voices));
        engine.set("pitch_bend_range", v(&self.bend));
        engine.set("velocity_track", v(&self.veltrk));
        engine.set("voice_tune", v(&self.spread));
        engine.set("portamento_time", v(&self.glide));
        engine.set("portamento_slope", v(&self.slope));
        engine.set("osc_1_on", v(&self.osc1_on));
        engine.set("osc_2_on", v(&self.osc2_on));
        engine.set("osc_3_on", v(&self.osc3_on));
        engine.set("sample_on", v(&self.noise_on));
        engine.set("lfo_1_sync", v(&self.lfo1_sync));
        engine.set("lfo_1_frequency", v(&self.lfo1_rate));
        engine.set("osc_1_phase", v(&self.osc1_phase));
        engine.set("osc_2_phase", v(&self.osc2_phase));
        engine.set("osc_3_phase", v(&self.osc3_phase));
        engine.set("osc_1_frame", v(&self.osc1_frame));
        engine.set("osc_2_frame", v(&self.osc2_frame));
        engine.set("osc_3_frame", v(&self.osc3_frame));
        engine.set("osc_1_destination", v(&self.osc1_destination));
        engine.set("osc_2_destination", v(&self.osc2_destination));
        engine.set("osc_3_destination", v(&self.osc3_destination));
    }
}

/// Vital's modulation sources and the destinations the matrix exposes.
pub const MOD_SOURCES: [&str; 14] = [
    "env_1", "env_2", "env_3", "lfo_1", "lfo_2", "lfo_3", "lfo_4", "lfo_5",
    "lfo_6", "lfo_7", "lfo_8", "velocity", "mod_wheel", "random",
];
pub const MOD_SOURCE_NAMES: [&str; 14] = [
    "ENV 1", "ENV 2", "ENV 3", "LFO 1", "LFO 2", "LFO 3", "LFO 4", "LFO 5",
    "LFO 6", "LFO 7", "LFO 8", "VELOCITY", "MOD WHEEL", "RANDOM",
];
pub const MOD_DESTS: [&str; 14] = [
    "osc_1_level", "osc_1_pan", "osc_1_transpose", "osc_1_frame", "osc_1_phase", "osc_1_unison_detune",
    "osc_2_level", "osc_2_pan", "osc_2_transpose", "osc_2_frame",
    "filter_1_cutoff", "filter_1_resonance", "filter_2_cutoff", "filter_2_resonance",
];
pub const MOD_DEST_NAMES: [&str; 14] = [
    "OSC 1 LEVEL", "OSC 1 PAN", "OSC 1 PITCH", "OSC 1 FRAME", "OSC 1 PHASE", "OSC 1 DETUNE",
    "OSC 2 LEVEL", "OSC 2 PAN", "OSC 2 PITCH", "OSC 2 FRAME",
    "FILTER 1 CUTOFF", "FILTER 1 RESO", "FILTER 2 CUTOFF", "FILTER 2 RESO",
];
pub const MOD_AMOUNT_NAMES: [&str; 8] = [
    "modulation_1_amount", "modulation_2_amount", "modulation_3_amount", "modulation_4_amount",
    "modulation_5_amount", "modulation_6_amount", "modulation_7_amount", "modulation_8_amount",
];

pub const FILTER_MODEL_NAMES: [&str; 8] = ["ANALOG", "DIRTY", "LADDER", "DIGITAL", "DIODE", "FORMANT", "COMB", "PHASER"];

pub const SHAPE_NAMES: [&str; 6] = ["SINE", "SAW", "TRI", "SQUARE", "PULSE", "SAW"];

impl VitalParams {
    pub fn osc_morph(&self, i: usize) -> f32 {
        [&self.osc1_morph, &self.osc2_morph, &self.osc3_morph][i].value()
    }
    pub fn osc_frame(&self, i: usize) -> f32 {
        [&self.osc1_frame, &self.osc2_frame, &self.osc3_frame][i].value()
    }
    pub fn osc_on(&self, i: usize) -> f32 {
        [&self.osc1_on, &self.osc2_on, &self.osc3_on][i].value()
    }
    pub fn osc_shape(&self, i: usize) -> f32 {
        [&self.osc1_shape, &self.osc2_shape, &self.osc3_shape][i].value()
    }

    pub fn mod_source(&self, i: usize) -> f32 { [&self.mod1_src, &self.mod2_src, &self.mod3_src, &self.mod4_src, &self.mod5_src, &self.mod6_src, &self.mod7_src, &self.mod8_src][i].value() }
    pub fn mod_dest(&self, i: usize) -> f32 { [&self.mod1_dst, &self.mod2_dst, &self.mod3_dst, &self.mod4_dst, &self.mod5_dst, &self.mod6_dst, &self.mod7_dst, &self.mod8_dst][i].value() }
    pub fn mod_amount(&self, i: usize) -> f32 { [&self.mod1_amt, &self.mod2_amt, &self.mod3_amt, &self.mod4_amt, &self.mod5_amt, &self.mod6_amt, &self.mod7_amt, &self.mod8_amt][i].value() }
}

pub fn params() -> Arc<VitalParams> {
    Arc::new(VitalParams::default())
}
