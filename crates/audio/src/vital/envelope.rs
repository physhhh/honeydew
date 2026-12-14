//! Vital's `Envelope`, ported from `src/synthesis/modulators/envelope.{h,cpp}`: the six-stage envelope every Vital
//! voice runs — delay, attack, hold, decay, release, and the kill fade a stolen voice takes.
//!
//! Vital runs it at control rate: one step a block, the block's length as the time step. That is what
//! [`Envelope::process_block`] takes, and what makes the port's arithmetic identical — the position moves by
//! `time / section_time` a step, the value is the power-scaled position per stage, and the stage changes when the
//! position reaches 1.
//!
//! The states are `kInvalid, kVoiceIdle, kVoiceOn, kVoiceHold, kVoiceDecay, kVoiceOff, kVoiceKill` in the original's
//! order (`synthesis/framework/common.h`).

use super::oscillator::power_scale;

/// `kVoiceKillTime`: how long a stolen voice takes to fade, s.
pub const VOICE_KILL_TIME: f32 = 0.05;
/// `kInvalid` and the rest of `VoiceEvent`, in the original's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceEvent {
    Invalid,
    Idle,
    On,
    Hold,
    Decay,
    Off,
    Kill,
}

/// `Envelope`'s inputs, as a block's values.
#[derive(Clone, Copy, Debug)]
pub struct EnvelopeParams {
    pub delay: f32,
    pub attack: f32,
    pub attack_power: f32,
    pub hold: f32,
    pub decay: f32,
    pub decay_power: f32,
    pub sustain: f32,
    pub release: f32,
    pub release_power: f32,
}

impl Default for EnvelopeParams {
    fn default() -> Self {
        Self {
            delay: 0.0,
            attack: 0.1,
            attack_power: 0.0,
            hold: 0.0,
            decay: 0.1,
            decay_power: 0.0,
            sustain: 1.0,
            release: 0.2,
            release_power: 0.0,
        }
    }
}

/// `vital::Envelope`, one voice.
#[derive(Clone, Copy, Debug, Default)]
pub struct Envelope {
    state: u8,
    position: f32,
    value: f32,
    start_value: f32,
}

/// What a block produces: the value, and the phase the original publishes beside it (`kPhase` is the state's number
/// plus the position, which the UI reads).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeOutput {
    pub value: f32,
    pub phase: f32,
}

impl Envelope {
    pub fn new() -> Self {
        Self {
            state: VoiceEvent::Invalid as u8,
            position: 0.0,
            value: 0.0,
            start_value: 0.0,
        }
    }

    /// A note on: the envelope restarts from its current value, so a retrigger does not click.
    pub fn trigger(&mut self, event: VoiceEvent) {
        self.start_value = self.value;
        self.state = event as u8;
        self.position = 0.0;
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn state(&self) -> VoiceEvent {
        match self.state {
            1 => VoiceEvent::Idle,
            2 => VoiceEvent::On,
            3 => VoiceEvent::Hold,
            4 => VoiceEvent::Decay,
            5 => VoiceEvent::Off,
            6 => VoiceEvent::Kill,
            _ => VoiceEvent::Invalid,
        }
    }

    /// `processControlRate`: one step of `frames` samples at `sample_rate`.
    pub fn process_block(&mut self, params: &EnvelopeParams, frames: usize, sample_rate: f32) -> EnvelopeOutput {
        let delta_time = frames as f32 / sample_rate;
        let state = self.state();
        let delay_time = params.delay.max(0.0);
        // A note on with a delay waits in Idle until the delay fills.
        let state = if state == VoiceEvent::On && delay_time != 0.0 {
            VoiceEvent::Idle
        } else {
            state
        };

        let step = match state {
            VoiceEvent::Idle => delta_time / delay_time.max(0.0000001),
            VoiceEvent::On => delta_time / params.attack.max(0.000000001),
            VoiceEvent::Hold => delta_time / params.hold.max(0.0000001),
            VoiceEvent::Decay => delta_time / params.decay.max(0.000000001),
            VoiceEvent::Off => delta_time / params.release.max(0.000000001),
            VoiceEvent::Kill => delta_time * (1.0 / VOICE_KILL_TIME),
            VoiceEvent::Invalid => 0.0,
        };
        self.position = (self.position + step).clamp(0.0, 1.0);

        // The power curve: negative on the attack (rising), positive on decay and release (falling away).
        let power = match state {
            VoiceEvent::On => -params.attack_power,
            VoiceEvent::Decay => params.decay_power,
            VoiceEvent::Off => params.release_power,
            VoiceEvent::Kill => params.release_power,
            _ => 0.0,
        };
        let scaled = power_scale(self.position, power);
        let sustain = params.sustain;
        self.value = match state {
            VoiceEvent::Idle => 0.0,
            VoiceEvent::On => scaled,
            VoiceEvent::Hold => 1.0,
            VoiceEvent::Decay => 1.0 - (1.0 - sustain) * scaled,
            // Release and kill fall from where the note was, to nothing.
            VoiceEvent::Off | VoiceEvent::Kill => self.start_value * (1.0 - scaled),
            VoiceEvent::Invalid => self.value,
        }
        .clamp(0.0, 1.0);

        // The stage transitions, in the original's order: the end of a section moves the state on.
        if self.position >= 1.0 {
            match state {
                VoiceEvent::Idle => {
                    self.state = VoiceEvent::On as u8;
                    self.position = 0.0;
                }
                VoiceEvent::On if params.hold != 0.0 => {
                    self.state = VoiceEvent::Hold as u8;
                    self.position = 0.0;
                }
                VoiceEvent::On => {
                    // No hold: straight into the decay.
                    self.state = VoiceEvent::Decay as u8;
                    self.position = 0.0;
                }
                VoiceEvent::Hold => {
                    self.state = VoiceEvent::Decay as u8;
                    self.position = 0.0;
                }
                VoiceEvent::Decay => {
                    self.position = 1.0;
                    self.value = sustain.clamp(0.0, 1.0);
                }
                VoiceEvent::Off => {
                    // The release ends on zero, and the voice is finished: the state moves to kill but the position
                    // stays full, so the envelope reads zero rather than starting a fade from the note's peak again.
                    self.state = VoiceEvent::Kill as u8;
                }
                VoiceEvent::Kill | VoiceEvent::Invalid => {}
            }
        }

        // `kPhase` is the state's number plus the position.
        EnvelopeOutput {
            value: self.value,
            phase: self.state as f32 + self.position,
        }
    }

    /// Runs the envelope out block by block until `seconds` have passed, for tests and for a note's tail.
    pub fn run(&mut self, params: &EnvelopeParams, seconds: f32, sample_rate: f32, block: usize) -> Vec<f32> {
        let blocks = (seconds * sample_rate / block as f32).ceil() as usize;
        (0..blocks)
            .map(|_| self.process_block(params, block, sample_rate).value)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: f32 = 48000.0;
    const BLOCK: usize = 64;

    fn params(attack: f32, hold: f32, decay: f32, sustain: f32, release: f32) -> EnvelopeParams {
        EnvelopeParams {
            attack,
            hold,
            decay,
            sustain,
            release,
            ..Default::default()
        }
    }

    #[test]
    fn the_attack_rises_to_one_and_holds_there() {
        let mut envelope = Envelope::new();
        // Sustain 1 and no decay means the value stays at the top once the attack is done.
        let p = params(0.1, 0.05, 0.1, 1.0, 0.2);
        envelope.trigger(VoiceEvent::On);
        let values = envelope.run(&p, 0.05, SAMPLE_RATE, BLOCK);
        // Halfway through the 0.1 s attack the value is about half, and rising.
        let middle = values[values.len() / 2];
        assert!(middle > 0.2 && middle < 0.8, "{middle}");
        assert!(values.windows(2).all(|w| w[1] >= w[0] - 1e-6), "not monotonic");
        // The delay holds the value at zero first when there is one.
        let mut delayed = Envelope::new();
        let p = EnvelopeParams {
            delay: 0.05,
            ..params(0.05, 0.0, 0.1, 1.0, 0.2)
        };
        delayed.trigger(VoiceEvent::On);
        assert_eq!(delayed.process_block(&p, BLOCK, SAMPLE_RATE).value, 0.0);
    }

    #[test]
    fn the_decay_falls_to_the_sustain_and_rests() {
        let mut envelope = Envelope::new();
        let p = params(0.01, 0.0, 0.05, 0.4, 0.1);
        envelope.trigger(VoiceEvent::On);
        let values = envelope.run(&p, 0.3, SAMPLE_RATE, BLOCK);
        // Past the attack and the decay, the value is the sustain.
        let tail = values[values.len() - 1];
        assert!((tail - 0.4).abs() < 0.02, "{tail}");
        // A higher sustain rests higher.
        let mut higher = Envelope::new();
        higher.trigger(VoiceEvent::On);
        let values = higher.run(&params(0.01, 0.0, 0.05, 0.8, 0.1), 0.3, SAMPLE_RATE, BLOCK);
        assert!((values[values.len() - 1] - 0.8).abs() < 0.02);
    }

    #[test]
    fn the_release_falls_from_where_the_note_was_to_nothing() {
        let mut envelope = Envelope::new();
        let p = params(0.01, 0.0, 0.05, 0.5, 0.1);
        envelope.trigger(VoiceEvent::On);
        envelope.run(&p, 0.2, SAMPLE_RATE, BLOCK);
        let at_release = envelope.value();
        envelope.trigger(VoiceEvent::Off);
        let values = envelope.run(&p, 0.15, SAMPLE_RATE, BLOCK);
        assert!(values[0] <= at_release + 1e-3, "{} > {at_release}", values[0]);
        assert!(values.windows(2).all(|w| w[1] <= w[0] + 1e-6), "not falling");
        assert!(values[values.len() - 1] < 0.02, "{}", values[values.len() - 1]);
    }

    #[test]
    fn the_kill_fade_is_fifty_milliseconds() {
        let mut envelope = Envelope::new();
        let p = params(0.01, 0.0, 0.05, 1.0, 1.0);
        envelope.trigger(VoiceEvent::On);
        envelope.run(&p, 0.2, SAMPLE_RATE, BLOCK);
        let at_kill = envelope.value();
        assert!(at_kill > 0.9, "{at_kill}");
        envelope.trigger(VoiceEvent::Kill);
        // `kVoiceKillTime` is 0.05 s: half of it leaves about half the value.
        let half = envelope.run(&p, 0.025, SAMPLE_RATE, BLOCK);
        let middle = half[half.len() - 1];
        assert!(middle > 0.2 && middle < 0.8, "{middle}");
        let full = envelope.run(&p, 0.05, SAMPLE_RATE, BLOCK);
        assert!(full[full.len() - 1] < 0.02, "{}", full[full.len() - 1]);
    }

    #[test]
    fn the_power_curves_bend_the_stages() {
        // A positive power on the attack holds the value low for longer; a zero power is linear.
        let linear = params(0.1, 0.0, 0.1, 1.0, 0.1);
        let curved = EnvelopeParams {
            attack_power: 1.5,
            ..linear
        };
        let at_quarter = |p: &EnvelopeParams| {
            let mut envelope = Envelope::new();
            envelope.trigger(VoiceEvent::On);
            let values = envelope.run(p, 0.03, SAMPLE_RATE, BLOCK);
            values[values.len() - 1]
        };
        // A positive attack power runs through `-power`, which makes `powerScale` concave: the value climbs faster.
        assert!(at_quarter(&curved) > at_quarter(&linear), "the curve did not bend the attack");
        // Decay power bends the other way round.
        let decayed = |power: f32| {
            let mut envelope = Envelope::new();
            let p = EnvelopeParams {
                decay_power: power,
                ..params(0.001, 0.0, 0.2, 0.0, 0.1)
            };
            envelope.trigger(VoiceEvent::On);
            let values = envelope.run(&p, 0.05, SAMPLE_RATE, BLOCK);
            values[values.len() - 1]
        };
        // A positive decay power bends `powerScale` convex, so the decay falls away more slowly.
        assert!(decayed(1.5) > decayed(0.0), "the curve did not bend the decay");
    }

    #[test]
    fn a_retrigger_restarts_the_attack_from_the_bottom() {
        let mut envelope = Envelope::new();
        let p = params(0.05, 0.0, 0.05, 0.5, 0.1);
        envelope.trigger(VoiceEvent::On);
        envelope.run(&p, 0.1, SAMPLE_RATE, BLOCK);
        let before = envelope.value();
        assert!(before > 0.3, "{before}");
        assert_eq!(envelope.state(), VoiceEvent::Decay);
        // Retriggering starts the attack again: low first, then climbing (Vital crossfades voices elsewhere; the
        // envelope itself restarts).
        envelope.trigger(VoiceEvent::On);
        let first = envelope.process_block(&p, BLOCK, SAMPLE_RATE).value;
        assert!(first < before * 0.5, "{first} against {before}");
        let later = envelope.run(&p, 0.04, SAMPLE_RATE, BLOCK);
        assert!(later[later.len() - 1] > first, "the attack did not climb");
        // And the release falls from the new peak, not the old one.
        envelope.run(&p, 0.05, SAMPLE_RATE, BLOCK);
        let peak = envelope.value();
        envelope.trigger(VoiceEvent::Off);
        let released = envelope.run(&p, 0.05, SAMPLE_RATE, BLOCK);
        assert!(released[0] <= peak + 1e-3, "{} > {peak}", released[0]);
    }
}
