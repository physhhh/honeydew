//! Vital's `SynthLfo`, ported from `src/synthesis/modulators/synth_lfo.{h,cpp}` at its control rate: the phase and its
//! six sync types, the delay, the fade-in, the smoothing and the clamp — everything the modulator matrix reads.
//!
//! The source is a [`LineGenerator`](https://github.com/mtytel/vital) buffer in the original; here it is the
//! `&[f32]` a caller hands in, read with the same four-point Catmull-Rom interpolation
//! (`utils::getCatmullInterpolationMatrix`).
//!
//! Not ported yet: the audio-rate path (`processAudioRateEnvelope`, which spreads a block's move across its samples)
//! and the tempo-synced offset (`utils::getCycleOffsetFromSeconds` needs the transport); both arrive with the voice
//! handler, which is what feeds them.

/// `SynthLfo::kMaxPower`.
pub const MAX_POWER: f32 = 20.0;
/// `kHalfLifeRatio`: the smoothing time is a half-life times this.
pub const HALF_LIFE_RATIO: f32 = 0.2;
/// `kMinHalfLife`.
pub const MIN_HALF_LIFE: f32 = 0.0002;

/// `SynthLfo::SyncType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncType {
    /// Restarts on every note, free-running after that.
    Trigger,
    /// Follows the transport's beat.
    Sync,
    /// One shot a note: rises to the end and holds.
    Envelope,
    /// One shot, held at the release.
    SustainEnvelope,
    /// Loops between its phase and the end.
    LoopPoint,
    /// Loops, and holds while the note is held.
    LoopHold,
}

/// The LFO's inputs for a block, as `SynthLfo`'s processor inputs carry them.
#[derive(Clone, Copy, Debug)]
pub struct LfoParams {
    /// `kFrequency`, cycles a second.
    pub frequency: f32,
    /// `kPhase`, where the cycle starts.
    pub phase: f32,
    /// `kStereoPhase`: the right channel's offset, half of it either way.
    pub stereo_phase: f32,
    /// `kDelay`: how long the note waits before the LFO starts.
    pub delay: f32,
    /// `kFade`: the fade-in, s.
    pub fade: f32,
    /// `kSmoothMode`, and `kSmoothTime`.
    pub smooth_mode: bool,
    pub smooth_time: f32,
    pub sync_type: SyncType,
    /// The note is held (`held_mask_` in the original).
    pub held: bool,
}

impl Default for LfoParams {
    fn default() -> Self {
        Self {
            frequency: 1.0,
            phase: 0.0,
            stereo_phase: 0.0,
            delay: 0.0,
            fade: 0.0,
            smooth_mode: false,
            smooth_time: 0.2,
            sync_type: SyncType::Trigger,
            held: false,
        }
    }
}

/// `SynthLfo::LfoState`, one channel.
#[derive(Clone, Copy, Debug, Default)]
pub struct LfoState {
    delay_time_passed: f32,
    fade_amplitude: f32,
    smooth_value: f32,
    offset: f32,
    /// `held_mask_`.
    held: bool,
}

/// `SynthLfo`'s value for a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LfoOutput {
    /// `kValue`, clamped to `−1…1`.
    pub value: f32,
    /// `kOscPhase`, the phase the oscillator-shaped views read.
    pub phase: f32,
}

/// One LFO, one channel.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lfo {
    state: LfoState,
}

/// `utils::mod`: the positive remainder.
fn wrap(value: f32) -> f32 {
    let value = value % 1.0;
    if value < 0.0 { value + 1.0 } else { value }
}

/// `getValueAtPhase`: four-point Catmull-Rom over the source buffer.
/// The LFO's waveform menu: the shapes the one-cycle `source` line can take. Vital draws the line by hand, so this is
/// the port's fixed set — sine, triangle, square, saw and ramp (the inverted saw), plus a sample-and-hold whose steps
/// come from a fixed seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaveShape {
    Sine,
    Triangle,
    Square,
    Saw,
    Ramp,
    Random,
}

impl WaveShape {
    pub const COUNT: usize = 6;

    /// The menu law the audio and the panel share: item `k` at `k / 5`.
    pub fn of(value: f32) -> WaveShape {
        match (value * 5.0).round() as usize {
            0 => WaveShape::Sine,
            1 => WaveShape::Triangle,
            2 => WaveShape::Square,
            3 => WaveShape::Saw,
            4 => WaveShape::Ramp,
            _ => WaveShape::Random,
        }
    }

    /// One cycle of the shape over `points` samples. `Sine` at 512 is the buffer the player has always run.
    pub fn table(self, points: usize) -> Vec<f32> {
        let mut state: u32 = 0x9E3779B9;
        let mut held = 0.0f32;
        (0..points)
            .map(|i| {
                let t = i as f32 / points as f32;
                match self {
                    WaveShape::Sine => (2.0 * std::f32::consts::PI * t).sin(),
                    WaveShape::Triangle => 1.0 - 4.0 * (t - 0.5).abs(),
                    WaveShape::Square => {
                        if t < 0.5 {
                            1.0
                        } else {
                            -1.0
                        }
                    }
                    WaveShape::Saw => 2.0 * t - 1.0,
                    WaveShape::Ramp => 1.0 - 2.0 * t,
                    WaveShape::Random => {
                        // A new draw every 32 samples, held until the next: a sample-and-hold.
                        if i % 32 == 0 {
                            state ^= state << 13;
                            state ^= state >> 17;
                            state ^= state << 5;
                            held = (state as f32 / u32::MAX as f32) * 2.0 - 1.0;
                        }
                        held
                    }
                }
            })
            .collect()
    }
}

pub fn catmull(source: &[f32], phase: f32) -> f32 {
    let resolution = source.len() as f32;
    let boost = (phase * resolution).clamp(0.0, resolution);
    let index = (boost as i32).clamp(0, source.len() as i32 - 1) as usize;
    let t = boost - index as f32;
    // The original's buffer carries a sample either side; here the ends are held.
    let at = |i: i32| source[i.clamp(0, source.len() as i32 - 1) as usize];
    let (p0, p1, p2, p3) = (
        at(index as i32 - 1),
        at(index as i32),
        at(index as i32 + 1),
        at(index as i32 + 2),
    );
    let a = -0.5 * p0 + 1.5 * p1 - 1.5 * p2 + 0.5 * p3;
    let b = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
    let c = -0.5 * p0 + 0.5 * p2;
    ((a * t + b) * t + c) * t + p1
}

impl Lfo {
    pub fn new() -> Self {
        Self::default()
    }

    /// `processTrigger`: a note on resets the delay, the fade and the smoothing, and puts the phase where the sync
    /// type says.
    pub fn trigger(&mut self) {
        self.state.delay_time_passed = 0.0;
        self.state.fade_amplitude = 0.0;
        self.state.smooth_value = 0.0;
        self.state.held = true;
        self.state.offset = 0.0;
    }

    /// The note is released: only the hold loops care.
    pub fn release(&mut self) {
        self.state.held = false;
    }

    /// `processControlRate`: one step of `frames` samples.
    pub fn process_block(&mut self, params: &LfoParams, source: &[f32], frames: usize, sample_rate: f32) -> LfoOutput {
        let tick_time = 1.0 / sample_rate;
        let mut time_passed = tick_time * frames as f32;
        self.state.delay_time_passed += time_passed;
        time_passed = (self.state.delay_time_passed - params.delay).clamp(0.0, time_passed);

        let phase = params.phase + params.stereo_phase * 0.5;
        let frequency = params.frequency;
        let current_offset = self.state.offset;
        self.state.offset += frequency * time_passed;

        // The sync type decides what the offset means, and so where the value is read.
        let phased_offset = match params.sync_type {
            SyncType::Envelope => {
                self.state.offset = self.state.offset.min(1.0);
                (current_offset + phase).min(1.0)
            }
            SyncType::SustainEnvelope => {
                let cap = if self.state.held { phase } else { 1.0 };
                self.state.offset = self.state.offset.min(cap);
                current_offset
            }
            SyncType::Trigger | SyncType::Sync => {
                self.state.offset = wrap(self.state.offset);
                wrap(current_offset + phase)
            }
            SyncType::LoopPoint => {
                if self.state.offset >= 1.0 {
                    self.state.offset = self.state.offset - 1.0 + phase;
                }
                current_offset.min(1.0)
            }
            SyncType::LoopHold => {
                if self.state.held && self.state.offset >= phase {
                    self.state.offset = (self.state.offset - phase).min(1.0);
                }
                if self.state.held {
                    current_offset.min(phase)
                } else {
                    current_offset
                }
            }
        };
        self.state.held = params.held;

        // The fade-in: a block's share of the fade time, and full at once when the fade is off.
        let fade_time = params.fade;
        let fade_increase = time_passed / tick_time.max(time_passed).max(fade_time);
        self.state.fade_amplitude = (self.state.fade_amplitude + fade_increase).min(1.0);
        if fade_time == 0.0 {
            self.state.fade_amplitude = 1.0;
        }

        let value = catmull(source, phased_offset);
        let result = if params.smooth_mode {
            let half_life = params.smooth_time * HALF_LIFE_RATIO;
            if half_life > MIN_HALF_LIFE {
                let exponent = -time_passed / half_life.max(MIN_HALF_LIFE);
                let ratio = 2f32.powf(exponent);
                let smoothed = value + (self.state.smooth_value - value) * ratio;
                self.state.smooth_value = smoothed;
                smoothed
            } else {
                value
            }
        } else {
            // Without smoothing the value comes up from where the phase started, over the fade.
            let start_value = catmull(source, phase);
            start_value + (value - start_value) * self.state.fade_amplitude
        };

        LfoOutput {
            value: result.clamp(-1.0, 1.0),
            phase: phased_offset,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: f32 = 48000.0;
    const BLOCK: usize = 128;

    /// A 512-point sine, the shape an LFO's default line generates.
    fn sine_source() -> Vec<f32> {
        (0..512)
            .map(|i| (2.0 * std::f32::consts::PI * i as f32 / 512.0).sin())
            .collect()
    }

    fn running(sync_type: SyncType) -> LfoParams {
        LfoParams {
            frequency: 1.0,
            sync_type,
            ..Default::default()
        }
    }

    #[test]
    fn the_source_is_read_with_catmull_rom() {
        let source = sine_source();
        // At the sample points it is the sample itself.
        assert!(catmull(&source, 0.0).abs() < 1e-3);
        assert!((catmull(&source, 0.25) - 1.0).abs() < 1e-3);
        assert!((catmull(&source, 0.75) + 1.0).abs() < 1e-3);
        // Between them it interpolates smoothly: halfway up the first quarter it is between the two samples.
        let a = catmull(&source, 0.1);
        let b = catmull(&source, 0.1 + 1.0 / 512.0);
        let middle = catmull(&source, 0.1 + 0.5 / 512.0);
        assert!(middle > a.min(b) && middle < a.max(b), "{a} {middle} {b}");
    }

    #[test]
    fn a_free_lfo_completes_its_cycles() {
        let source = sine_source();
        let mut lfo = Lfo::new();
        let params = running(SyncType::Trigger);
        lfo.trigger();
        // A second of a 1 Hz LFO at 48 kHz: the value visits both halves of the cycle.
        let mut low = 0.0f32;
        let mut high = 0.0f32;
        for _ in 0..(SAMPLE_RATE as usize / BLOCK) {
            let out = lfo.process_block(&params, &source, BLOCK, SAMPLE_RATE);
            assert!(out.value.is_finite() && out.value.abs() <= 1.0, "{}", out.value);
            low = low.min(out.value);
            high = high.max(out.value);
        }
        assert!(high > 0.95 && low < -0.95, "{low} {high}");
    }

    #[test]
    fn the_envelope_sync_types_run_once_and_hold() {
        let source = sine_source();
        for sync in [SyncType::Envelope, SyncType::SustainEnvelope] {
            let mut lfo = Lfo::new();
            let params = LfoParams {
                frequency: 4.0,
                held: true,
                ..running(sync)
            };
            lfo.trigger();
            // Past a quarter second the 4 Hz one-shot is at its end, and it stays there.
            let mut outputs = Vec::new();
            for _ in 0..(SAMPLE_RATE as usize / BLOCK / 2) {
                outputs.push(lfo.process_block(&params, &source, BLOCK, SAMPLE_RATE).value);
            }
            let tail = &outputs[outputs.len() - 5..];
            let spread = tail.iter().fold(0.0f32, |m, v| m.max((v - tail[0]).abs()));
            assert!(spread < 0.05, "{sync:?}: {tail:?}");
            assert!(outputs.iter().all(|v| v.abs() <= 1.0), "{sync:?}");
        }
    }

    #[test]
    fn the_delay_keeps_the_lfo_still_first() {
        let source = sine_source();
        let mut lfo = Lfo::new();
        let params = LfoParams {
            delay: 0.5,
            phase: 0.0,
            ..running(SyncType::Trigger)
        };
        lfo.trigger();
        // Inside the delay the offset never moves, so every block reads the same phase.
        for _ in 0..10 {
            let out = lfo.process_block(&params, &source, BLOCK, SAMPLE_RATE);
            assert!(out.value.abs() < 0.05, "{}", out.value);
        }
        // Past the delay the offset starts moving: a second and a half covers a full cycle and a half.
        let mut moved = 0.0f32;
        for _ in 0..(SAMPLE_RATE as usize * 3 / 2 / BLOCK) {
            moved = moved.max(lfo.process_block(&params, &source, BLOCK, SAMPLE_RATE).value.abs());
        }
        assert!(moved > 0.5, "{moved}");
    }

    #[test]
    fn the_fade_brings_the_lfo_in() {
        let source = sine_source();
        let mut quick = Lfo::new();
        let mut slow = Lfo::new();
        let base = running(SyncType::Trigger);
        let fast = LfoParams {
            fade: 0.01,
            ..base
        };
        let gentle = LfoParams {
            fade: 2.0,
            ..base
        };
        quick.trigger();
        slow.trigger();
        // Ten milliseconds in, the quick fade is done and the slow one has barely started.
        let mut quick_out = 0.0f32;
        let mut slow_out = 0.0f32;
        for _ in 0..4 {
            quick_out = quick.process_block(&fast, &source, BLOCK, SAMPLE_RATE).value.abs();
            slow_out = slow.process_block(&gentle, &source, BLOCK, SAMPLE_RATE).value.abs();
        }
        assert!(quick_out > 0.5 * slow_out, "{quick_out} against {slow_out}");
    }

    #[test]
    fn smoothing_takes_the_steps_out() {
        let source = sine_source();
        let mut raw = Lfo::new();
        let mut smooth = Lfo::new();
        let plain = running(SyncType::Trigger);
        let softened = LfoParams {
            smooth_mode: true,
            smooth_time: 0.5,
            ..plain
        };
        raw.trigger();
        smooth.trigger();
        let mut raw_jump = 0.0f32;
        let mut smooth_jump = 0.0f32;
        let mut last_raw = raw.process_block(&plain, &source, BLOCK, SAMPLE_RATE).value;
        let mut last_smooth = smooth.process_block(&softened, &source, BLOCK, SAMPLE_RATE).value;
        for _ in 0..64 {
            let r = raw.process_block(&plain, &source, BLOCK, SAMPLE_RATE).value;
            let s = smooth.process_block(&softened, &source, BLOCK, SAMPLE_RATE).value;
            raw_jump = raw_jump.max((r - last_raw).abs());
            smooth_jump = smooth_jump.max((s - last_smooth).abs());
            last_raw = r;
            last_smooth = s;
        }
        assert!(smooth_jump < raw_jump, "{smooth_jump} against {raw_jump}");
    }
}
