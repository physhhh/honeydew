//! `WavetableCreator`, the first slice: a stack of [`WaveSource`]s whose keyframes are copied or time-blended into
//! the frames, ported from `src/common/wavetable/wavetable_creator.{h,cpp}` and `wave_source.{h,cpp}`.
//!
//! The original is the editor's graph — groups of sources, warps, folds, windows, slew limits and keyframes, rendered
//! through `WavetableComponent`s and normalised in `Wavetable::postProcess`. This slice holds the part the morphs were
//! waiting for: a table of [`OSCILLATOR_WAVE_FRAMES`] frames whose spectra differ, so the skew's frame travel says
//! something. The warp and the rest of the component graph come later.

use super::wave_frame::{predefined, Shape, WaveFrame};
use super::wavetable::Wavetable;

/// `kNumOscillatorWaveFrames`: the frame count Vital's tables hold (`common/synth_constants.h:27`), and what
/// `spectral::MAX_OSCILLATOR_FRAMES` counts one of as its travel.
pub const OSCILLATOR_WAVE_FRAMES: usize = 257;

/// `WaveSource::InterpolationMode`: a keyframe's copy, a time-domain tween, or a frequency-domain tween.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interpolation {
    /// `kNone`: every frame reads the last keyframe at or before its position.
    None,
    /// `kTime`: the frames between two keyframes tween in the time domain.
    Linear,
    /// `kFrequency`: amplitudes are tweened in their magnitudes' square roots and the phases walk the shortest arc
    /// (`linearFrequencyInterpolate`), so the morphs between two shapes keep their partials instead of beating.
    Frequency,
}

/// A [`WaveSource`]'s one keyframe: a position over the table and the frame it holds there.
struct Keyframe {
    position: usize,
    frame: WaveFrame,
}

/// `WaveSource`: a list of keyframes over the table's positions and the way the frames between them are drawn.
pub struct WaveSource {
    keyframes: Vec<Keyframe>,
    interpolation: Interpolation,
}

impl WaveSource {
    pub fn new() -> Self {
        Self {
            keyframes: Vec::new(),
            interpolation: Interpolation::Linear,
        }
    }

    /// `insertNewKeyframe`: a copy of `frame` at `position`, kept in position order.
    pub fn insert_keyframe(&mut self, position: usize, frame: &WaveFrame) {
        let keyframe = Keyframe {
            position,
            frame: frame.clone(),
        };
        let index = self.keyframes.partition_point(|keyframe| keyframe.position <= position);
        self.keyframes.insert(index, keyframe);
    }

    pub fn set_interpolation(&mut self, interpolation: Interpolation) {
        self.interpolation = interpolation;
    }

    /// `getLastKeyframePosition`, or none with no keyframes.
    pub fn last_keyframe_position(&self) -> Option<usize> {
        self.keyframes.last().map(|keyframe| keyframe.position)
    }

    /// `render`: fills `frame` with what this source holds at `position` — the last keyframe at or before it, or the
    /// time tween to the next one.
    fn render(&self, frame: &mut WaveFrame, position: usize) {
        if self.keyframes.is_empty() {
            return;
        }
        let index = self.keyframes.partition_point(|keyframe| keyframe.position <= position);
        let from = &self.keyframes[index.saturating_sub(1)];
        let Some(to) = self.keyframes.get(index) else {
            frame.copy_from(&from.frame);
            return;
        };
        if from.position == to.position || self.interpolation == Interpolation::None {
            frame.copy_from(&from.frame);
            return;
        }
        let t = (position - from.position) as f32 / (to.position - from.position) as f32;
        if self.interpolation == Interpolation::Frequency {
            frame.frequency_interpolate(&from.frame, &to.frame, t);
            return;
        }
        for (sample, (a, b)) in frame.time_domain.iter_mut().zip(from.frame.time_domain.iter().zip(&to.frame.time_domain)) {
            *sample = a + (b - a) * t;
        }
        frame.to_frequency_domain();
    }
}

/// `highResPowerScale`: `(e^(power · |value|) − 1) / (e^power − 1)`, mirrored over the origin, and the identity while
/// `|power| < 0.01` — Vital's curve for the warp's horizontal and vertical knobs (`wave_warp_modifier.cpp`).
pub fn high_res_power_scale(value: f32, power: f32) -> f32 {
    const MIN_POWER: f32 = 0.01;
    if power.abs() < MIN_POWER {
        return value;
    }
    let numerator = (power * value.abs()).exp() - 1.0;
    let denominator = power.exp() - 1.0;
    if value >= 0.0 {
        numerator / denominator
    } else {
        -numerator / denominator
    }
}

/// One warp keyframe: the two powers, tweened between keyframes as the position moves.
#[derive(Clone, Copy)]
struct WarpKeyframe {
    horizontal_power: f32,
    vertical_power: f32,
}

/// `WaveWarpModifier`: bends the frame the source drew — each sample's position is pushed through the horizontal
/// power curve and its value through the vertical one, both by the keyframe at the position.
pub struct WaveWarpModifier {
    keyframes: Vec<(usize, WarpKeyframe)>,
    interpolation: Interpolation,
    horizontal_asymmetric: bool,
    vertical_asymmetric: bool,
}

impl WaveWarpModifier {
    pub fn new() -> Self {
        Self {
            keyframes: Vec::new(),
            interpolation: Interpolation::Linear,
            horizontal_asymmetric: false,
            vertical_asymmetric: false,
        }
    }

    pub fn insert_keyframe(&mut self, position: usize, horizontal_power: f32, vertical_power: f32) {
        let keyframe = WarpKeyframe {
            horizontal_power,
            vertical_power,
        };
        let index = self.keyframes.partition_point(|keyframe| keyframe.0 <= position);
        self.keyframes.insert(index, (position, keyframe));
    }

    pub fn set_interpolation(&mut self, interpolation: Interpolation) {
        self.interpolation = interpolation;
    }

    pub fn set_horizontal_asymmetric(&mut self, asymmetric: bool) {
        self.horizontal_asymmetric = asymmetric;
    }

    pub fn set_vertical_asymmetric(&mut self, asymmetric: bool) {
        self.vertical_asymmetric = asymmetric;
    }

    pub fn last_keyframe_position(&self) -> Option<usize> {
        self.keyframes.last().map(|keyframe| keyframe.0)
    }

    /// The keyframe at `position`: the last one at or before it, or the tween to the next.
    fn keyframe_at(&self, position: usize) -> Option<WarpKeyframe> {
        let (from_position, from) = self.keyframes.last().filter(|keyframe| keyframe.0 <= position)?;
        let Some((to_position, to)) = self.keyframes.iter().find(|keyframe| keyframe.0 > position) else {
            return Some(*from);
        };
        if *to_position == *from_position || self.interpolation == Interpolation::None {
            return Some(*from);
        }
        let t = (position - from_position) as f32 / (to_position - from_position) as f32;
        Some(WarpKeyframe {
            horizontal_power: from.horizontal_power + (to.horizontal_power - from.horizontal_power) * t,
            vertical_power: from.vertical_power + (to.vertical_power - from.vertical_power) * t,
        })
    }

    /// `render`: the warp in place. The original copies the time domain into the spectrum array as its scratch
    /// (same length), so nothing allocates; this port does the same.
    pub fn render(&self, frame: &mut WaveFrame, position: usize) {
        let Some(keyframe) = self.keyframe_at(position) else {
            return;
        };
        for (i, sample) in frame.time_domain.iter().enumerate() {
            frame.frequency_domain[i] = *sample;
        }
        for i in 0..frame.time_domain.len() {
            let horizontal = i as f32 / (frame.time_domain.len() - 1) as f32;
            let warped = if self.horizontal_asymmetric {
                high_res_power_scale(horizontal, keyframe.horizontal_power)
            } else {
                0.5 * high_res_power_scale(2.0 * horizontal - 1.0, keyframe.horizontal_power) + 0.5
            };
            let float_index = (frame.time_domain.len() - 1) as f32 * warped;
            let index = float_index as usize;
            let index = index.min(frame.time_domain.len() - 2);
            let t = float_index - index as f32;
            let vertical_from = frame.frequency_domain[index];
            let vertical_to = frame.frequency_domain[index + 1];
            let mut vertical = vertical_from + (vertical_to - vertical_from) * t;
            vertical = vertical.clamp(-1.0, 1.0);
            frame.time_domain[i] = if self.vertical_asymmetric {
                2.0 * high_res_power_scale(0.5 * vertical + 0.5, keyframe.vertical_power) - 1.0
            } else {
                high_res_power_scale(vertical, keyframe.vertical_power)
            };
        }
        frame.to_frequency_domain();
    }
}

/// A component's keyframes are `(position, payload)` pairs in position order; this picks the payload at a position —
/// the last at or before it, or the linear blend to the next.
fn tween_at<T: Copy>(
    keyframes: &[(usize, T)],
    interpolation: Interpolation,
    position: usize,
    blend: impl Fn(T, T, f32) -> T,
) -> Option<T> {
    let (from_position, from) = keyframes.last().filter(|keyframe| keyframe.0 <= position)?;
    let Some((to_position, to)) = keyframes.iter().find(|keyframe| keyframe.0 > position) else {
        return Some(*from);
    };
    if *to_position == *from_position || interpolation == Interpolation::None {
        return Some(*from);
    }
    let t = (position - from_position) as f32 / (to_position - from_position) as f32;
    Some(blend(*from, *to, t))
}

/// `WaveFoldModifier`: the waveform's own peak drives a sine fold — `sin(max · boost · asin(sample / max))`, so a
/// stronger boost bends the shape further into the sine's folds.
pub struct WaveFoldModifier {
    keyframes: Vec<(usize, f32)>,
    interpolation: Interpolation,
}

impl WaveFoldModifier {
    pub fn new() -> Self {
        Self {
            keyframes: Vec::new(),
            interpolation: Interpolation::Linear,
        }
    }

    pub fn insert_keyframe(&mut self, position: usize, fold_boost: f32) {
        let index = self.keyframes.partition_point(|keyframe| keyframe.0 <= position);
        self.keyframes.insert(index, (position, fold_boost));
    }

    pub fn set_interpolation(&mut self, interpolation: Interpolation) {
        self.interpolation = interpolation;
    }

    pub fn last_keyframe_position(&self) -> Option<usize> {
        self.keyframes.last().map(|keyframe| keyframe.0)
    }

    /// `render`: the fold in place. `getMaxZeroOffset` is the frame's peak magnitude, floored at 1 as the original
    /// does.
    pub fn render(&self, frame: &mut WaveFrame, position: usize) {
        let Some(fold_boost) = tween_at(&self.keyframes, self.interpolation, position, |from, to, t| {
            from + (to - from) * t
        }) else {
            return;
        };
        let max_value = frame
            .time_domain
            .iter()
            .fold(0.0f32, |max, sample| max.max(sample.abs()))
            .max(1.0);
        for sample in &mut frame.time_domain {
            let value = (*sample / max_value).clamp(-1.0, 1.0);
            *sample = (max_value * fold_boost * value.asin()).sin();
        }
        frame.to_frequency_domain();
    }
}

/// `applyWindow`'s shapes: the curve the edges of the frame are pulled down by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowShape {
    Linear,
    Cos,
    HalfSin,
    Square,
    Wiggle,
}

impl WindowShape {
    /// `applyWindow` (`wave_window_modifier.cpp:21-31`).
    fn apply(self, t: f32) -> f32 {
        match self {
            WindowShape::Linear => t,
            WindowShape::Cos => 0.5 - 0.5 * (std::f32::consts::PI * t).cos(),
            WindowShape::HalfSin => (std::f32::consts::PI * t / 2.0).sin(),
            WindowShape::Square => {
                if t < 1.0 {
                    0.0
                } else {
                    1.0
                }
            }
            WindowShape::Wiggle => t * (std::f32::consts::PI * (t * 1.5 + 0.5)).cos(),
        }
    }
}

/// `WaveWindowModifier`: the frame's edges are pulled down inside the window — the left edge up to `left_position`,
/// the right edge from `right_position` — by the window shape.
pub struct WaveWindowModifier {
    keyframes: Vec<(usize, (f32, f32))>,
    interpolation: Interpolation,
    shape: WindowShape,
}

impl WaveWindowModifier {
    pub fn new() -> Self {
        Self {
            keyframes: Vec::new(),
            interpolation: Interpolation::Linear,
            shape: WindowShape::Cos,
        }
    }

    pub fn insert_keyframe(&mut self, position: usize, left: f32, right: f32) {
        let index = self.keyframes.partition_point(|keyframe| keyframe.0 <= position);
        self.keyframes.insert(index, (position, (left, right)));
    }

    pub fn set_interpolation(&mut self, interpolation: Interpolation) {
        self.interpolation = interpolation;
    }

    pub fn set_shape(&mut self, shape: WindowShape) {
        self.shape = shape;
    }

    pub fn last_keyframe_position(&self) -> Option<usize> {
        self.keyframes.last().map(|keyframe| keyframe.0)
    }

    /// `render`: the window in place. The original's right edge walks from the last sample down (its index `N` reads
    /// one float past the array); this port walks from `N − 1`, the same window minus the out-of-bounds sample.
    pub fn render(&self, frame: &mut WaveFrame, position: usize) {
        let Some((left_position, right_position)) =
            tween_at(&self.keyframes, self.interpolation, position, |from, to, t| {
                (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
            })
        else {
            return;
        };
        let n = frame.time_domain.len();
        for i in 0..n {
            let t = i as f32 / (n - 1) as f32;
            if t >= left_position {
                break;
            }
            frame.time_domain[i] *= self.shape.apply(t / left_position);
        }
        for i in (0..n).rev() {
            let t = i as f32 / (n - 1) as f32;
            if t <= right_position {
                break;
            }
            frame.time_domain[i] *= self.shape.apply((1.0 - t) / (1.0 - right_position));
        }
        frame.to_frequency_domain();
    }
}

/// `SlewLimitModifier`: each sample can only rise or fall so far in one step, separately for up and down — a smoothing
/// that wraps around the frame's ends.
pub struct SlewLimitModifier {
    keyframes: Vec<(usize, (f32, f32))>,
    interpolation: Interpolation,
}

impl SlewLimitModifier {
    pub fn new() -> Self {
        Self {
            keyframes: Vec::new(),
            interpolation: Interpolation::Linear,
        }
    }

    pub fn insert_keyframe(&mut self, position: usize, up_run_rise: f32, down_run_rise: f32) {
        let index = self.keyframes.partition_point(|keyframe| keyframe.0 <= position);
        self.keyframes.insert(index, (position, (up_run_rise, down_run_rise)));
    }

    pub fn set_interpolation(&mut self, interpolation: Interpolation) {
        self.interpolation = interpolation;
    }

    pub fn last_keyframe_position(&self) -> Option<usize> {
        self.keyframes.last().map(|keyframe| keyframe.0)
    }

    /// `render`: the slew in place, walked twice around the frame so the last sample limits against the first.
    pub fn render(&self, frame: &mut WaveFrame, position: usize) {
        let Some((up_run_rise, down_run_rise)) =
            tween_at(&self.keyframes, self.interpolation, position, |from, to, t| {
                (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
            })
        else {
            return;
        };
        let n = frame.time_domain.len();
        let min_limit = 1.0 / n as f32;
        let max_up_delta = (2.0 / n as f32) / up_run_rise.max(min_limit);
        let max_down_delta = (2.0 / n as f32) / down_run_rise.max(min_limit);
        let mut current = frame.time_domain[0];
        for i in 1..2 * n {
            let index = i % n;
            let delta = frame.time_domain[index] - current;
            if delta > 0.0 {
                current += delta.min(max_up_delta);
            } else {
                current -= (-delta).min(max_down_delta);
            }
            frame.time_domain[index] = current;
        }
        frame.to_frequency_domain();
    }
}

/// `WavetableCreator`: owns the table it fills, and the sources whose frames it draws.
pub struct WavetableCreator {
    wavetable: Wavetable,
    sources: Vec<WaveSource>,
    warps: Vec<WaveWarpModifier>,
    folds: Vec<WaveFoldModifier>,
    windows: Vec<WaveWindowModifier>,
    slews: Vec<SlewLimitModifier>,
    full_normalize: bool,
    remove_all_dc: bool,
}

impl WavetableCreator {
    pub fn new(max_frames: usize) -> Self {
        Self {
            wavetable: Wavetable::new(max_frames),
            sources: Vec::new(),
            warps: Vec::new(),
            folds: Vec::new(),
            windows: Vec::new(),
            slews: Vec::new(),
            full_normalize: true,
            remove_all_dc: true,
        }
    }

    pub fn wavetable(&self) -> &Wavetable {
        &self.wavetable
    }

    pub fn add_source(&mut self, source: WaveSource) {
        self.sources.push(source);
    }

    /// A warp applied to every frame after the sources are summed, in the order added — the first modifier of the
    /// original's component chain.
    pub fn add_warp(&mut self, warp: WaveWarpModifier) {
        self.warps.push(warp);
    }

    pub fn add_fold(&mut self, fold: WaveFoldModifier) {
        self.folds.push(fold);
    }

    pub fn add_window(&mut self, window: WaveWindowModifier) {
        self.windows.push(window);
    }

    pub fn add_slew(&mut self, slew: SlewLimitModifier) {
        self.slews.push(slew);
    }

    /// Hands the filled table over, for the player to hold.
    pub fn into_wavetable(self) -> Wavetable {
        self.wavetable
    }

    /// `stateToJson`: the creator's components and flags as JSON — a source's keyframes carry their time-domain
    /// samples (the spectrum is rebuilt on the way back), a modifier's keyframes their parameters. The shape the
    /// editor saves, so a creator round-trips.
    pub fn state_to_json(&self) -> serde_json::Value {
        let interpolation = |i: Interpolation| match i {
            Interpolation::None => "none",
            Interpolation::Linear => "linear",
            Interpolation::Frequency => "frequency",
        };
        let mut components = Vec::new();
        for source in &self.sources {
            let keyframes: Vec<serde_json::Value> = source
                .keyframes
                .iter()
                .map(|k| {
                    serde_json::json!({
                        "position": k.position,
                        "samples": k.frame.time_domain.iter().map(|sample| sample.to_bits()).collect::<Vec<u32>>(),
                        "spectrum": k.frame.frequency_domain.iter().map(|sample| sample.to_bits()).collect::<Vec<u32>>(),
                    })
                })
                .collect();
            components.push(serde_json::json!({
                "type": "source",
                "interpolation": interpolation(source.interpolation),
                "keyframes": keyframes,
            }));
        }
        for warp in &self.warps {
            let keyframes: Vec<serde_json::Value> = warp
                .keyframes
                .iter()
                .map(|(position, k)| {
                    serde_json::json!({
                        "position": position,
                        "horizontal_power": k.horizontal_power,
                        "vertical_power": k.vertical_power,
                    })
                })
                .collect();
            components.push(serde_json::json!({
                "type": "warp",
                "interpolation": interpolation(warp.interpolation),
                "horizontal_asymmetric": warp.horizontal_asymmetric,
                "vertical_asymmetric": warp.vertical_asymmetric,
                "keyframes": keyframes,
            }));
        }
        for fold in &self.folds {
            let keyframes: Vec<serde_json::Value> = fold
                .keyframes
                .iter()
                .map(|(position, boost)| serde_json::json!({"position": position, "fold_boost": boost}))
                .collect();
            components.push(serde_json::json!({
                "type": "fold",
                "interpolation": interpolation(fold.interpolation),
                "keyframes": keyframes,
            }));
        }
        for window in &self.windows {
            let shape = match window.shape {
                WindowShape::Linear => "linear",
                WindowShape::Cos => "cos",
                WindowShape::HalfSin => "half_sin",
                WindowShape::Square => "square",
                WindowShape::Wiggle => "wiggle",
            };
            let keyframes: Vec<serde_json::Value> = window
                .keyframes
                .iter()
                .map(|(position, (left, right))| serde_json::json!({"position": position, "left": left, "right": right}))
                .collect();
            components.push(serde_json::json!({
                "type": "window",
                "interpolation": interpolation(window.interpolation),
                "shape": shape,
                "keyframes": keyframes,
            }));
        }
        for slew in &self.slews {
            let keyframes: Vec<serde_json::Value> = slew
                .keyframes
                .iter()
                .map(|(position, (up, down))| serde_json::json!({"position": position, "up_run_rise": up, "down_run_rise": down}))
                .collect();
            components.push(serde_json::json!({
                "type": "slew",
                "interpolation": interpolation(slew.interpolation),
                "keyframes": keyframes,
            }));
        }
        serde_json::json!({
            "name": self.wavetable.name(),
            "remove_all_dc": self.remove_all_dc,
            "full_normalize": self.full_normalize,
            "components": components,
        })
    }

    /// `jsonToState`: rebuild the creator from [`Self::state_to_json`]'s output, then render.
    pub fn json_to_state(&mut self, data: &serde_json::Value) {
        self.sources.clear();
        self.warps.clear();
        self.folds.clear();
        self.windows.clear();
        self.slews.clear();
        if let Some(name) = data.get("name").and_then(|n| n.as_str()) {
            self.wavetable.set_name(name);
        }
        self.remove_all_dc = data.get("remove_all_dc").and_then(|v| v.as_bool()).unwrap_or(true);
        self.full_normalize = data.get("full_normalize").and_then(|v| v.as_bool()).unwrap_or(false);
        let parse_interpolation = |i: &str| match i {
            "none" => Interpolation::None,
            "frequency" => Interpolation::Frequency,
            _ => Interpolation::Linear,
        };
        for component in data.get("components").and_then(|c| c.as_array()).into_iter().flatten() {
            let kind = component.get("type").and_then(|t| t.as_str()).unwrap_or("");
            match kind {
                "source" => {
                    let mut source = WaveSource::new();
                    source.set_interpolation(parse_interpolation(component.get("interpolation").and_then(|i| i.as_str()).unwrap_or("linear")));
                    for kf in component.get("keyframes").and_then(|k| k.as_array()).into_iter().flatten() {
                        let position = kf.get("position").and_then(|p| p.as_u64()).unwrap_or(0) as usize;
                        let mut frame = WaveFrame::new();
                        if let Some(samples) = kf.get("samples").and_then(|s| s.as_array()) {
                            for (slot, v) in frame.time_domain.iter_mut().zip(samples) {
                                *slot = f32::from_bits(v.as_u64().unwrap_or(0) as u32);
                            }
                        }
                        if let Some(spectrum) = kf.get("spectrum").and_then(|s| s.as_array()) {
                            for (slot, v) in frame.frequency_domain.iter_mut().zip(spectrum) {
                                *slot = f32::from_bits(v.as_u64().unwrap_or(0) as u32);
                            }
                        }
                        source.insert_keyframe(position, &frame);
                    }
                    self.sources.push(source);
                }
                "warp" => {
                    let mut warp = WaveWarpModifier::new();
                    warp.set_interpolation(parse_interpolation(component.get("interpolation").and_then(|i| i.as_str()).unwrap_or("linear")));
                    warp.set_horizontal_asymmetric(component.get("horizontal_asymmetric").and_then(|v| v.as_bool()).unwrap_or(false));
                    warp.set_vertical_asymmetric(component.get("vertical_asymmetric").and_then(|v| v.as_bool()).unwrap_or(false));
                    for kf in component.get("keyframes").and_then(|k| k.as_array()).into_iter().flatten() {
                        let position = kf.get("position").and_then(|p| p.as_u64()).unwrap_or(0) as usize;
                        let horizontal = kf.get("horizontal_power").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        let vertical = kf.get("vertical_power").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        warp.insert_keyframe(position, horizontal, vertical);
                    }
                    self.warps.push(warp);
                }
                "fold" => {
                    let mut fold = WaveFoldModifier::new();
                    fold.set_interpolation(parse_interpolation(component.get("interpolation").and_then(|i| i.as_str()).unwrap_or("linear")));
                    for kf in component.get("keyframes").and_then(|k| k.as_array()).into_iter().flatten() {
                        let position = kf.get("position").and_then(|p| p.as_u64()).unwrap_or(0) as usize;
                        let boost = kf.get("fold_boost").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        fold.insert_keyframe(position, boost);
                    }
                    self.folds.push(fold);
                }
                "window" => {
                    let mut window = WaveWindowModifier::new();
                    window.set_interpolation(parse_interpolation(component.get("interpolation").and_then(|i| i.as_str()).unwrap_or("linear")));
                    let shape = match component.get("shape").and_then(|s| s.as_str()).unwrap_or("cos") {
                        "linear" => WindowShape::Linear,
                        "half_sin" => WindowShape::HalfSin,
                        "square" => WindowShape::Square,
                        "wiggle" => WindowShape::Wiggle,
                        _ => WindowShape::Cos,
                    };
                    window.set_shape(shape);
                    for kf in component.get("keyframes").and_then(|k| k.as_array()).into_iter().flatten() {
                        let position = kf.get("position").and_then(|p| p.as_u64()).unwrap_or(0) as usize;
                        let left = kf.get("left").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        let right = kf.get("right").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        window.insert_keyframe(position, left, right);
                    }
                    self.windows.push(window);
                }
                "slew" => {
                    let mut slew = SlewLimitModifier::new();
                    slew.set_interpolation(parse_interpolation(component.get("interpolation").and_then(|i| i.as_str()).unwrap_or("linear")));
                    for kf in component.get("keyframes").and_then(|k| k.as_array()).into_iter().flatten() {
                        let position = kf.get("position").and_then(|p| p.as_u64()).unwrap_or(0) as usize;
                        let up = kf.get("up_run_rise").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        let down = kf.get("down_run_rise").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                        slew.insert_keyframe(position, up, down);
                    }
                    self.slews.push(slew);
                }
                _ => {}
            }
        }
        self.render_all();
    }

    /// `initPredefinedWaves`: the six shapes as stepped keyframes over the table — Vital's default creator. The frames
    /// between keyframes repeat the shape before them, so the table reads sine, saturated sine, triangle, square,
    /// pulse, saw as the position climbs.
    pub fn init_predefined_waves(&mut self) {
        self.sources.clear();
        let mut source = WaveSource::new();
        source.set_interpolation(Interpolation::None);
        let shapes = [Shape::Sin, Shape::SaturatedSin, Shape::Triangle, Shape::Square, Shape::Pulse, Shape::Saw];
        for (i, shape) in shapes.into_iter().enumerate() {
            let position = OSCILLATOR_WAVE_FRAMES * i / shapes.len();
            source.insert_keyframe(position, &predefined(shape));
        }
        self.full_normalize = false;
        self.remove_all_dc = false;
        self.sources.push(source);
        self.render_all();
    }

    /// `render(position)`: the frame every source agrees on — summed, averaged over the sources, DC removed — loaded
    /// into the table with its spectrum, returning the frame's span for the normalisation.
    fn render_frame(&mut self, position: usize) -> f32 {
        let mut frame = WaveFrame::new();
        for source in &self.sources {
            let mut part = WaveFrame::new();
            source.render(&mut part, position);
            frame.add_from(&part);
        }
        if self.sources.len() > 1 {
            frame.multiply(1.0 / self.sources.len() as f32);
        }
        for warp in &self.warps {
            warp.render(&mut frame, position);
        }
        for fold in &self.folds {
            fold.render(&mut frame, position);
        }
        for window in &self.windows {
            window.render(&mut frame, position);
        }
        for slew in &self.slews {
            slew.render(&mut frame, position);
        }
        if self.remove_all_dc {
            frame.removed_dc();
        }
        let span = frame
            .time_domain
            .iter()
            .fold((0.0f32, 0.0f32), |(min, max), &sample| (min.min(sample), max.max(sample)));
        let span = span.1 - span.0;
        frame.to_frequency_domain();
        self.wavetable.set_frame(position, &frame);
        self.wavetable.set_frame_spectrum(position, &frame);
        span
    }

    /// `render`: every source's last keyframe bounds the table, then each position is drawn in turn and the table is
    /// post-processed (the span normalisation and the cross-frame phase alignment).
    pub fn render_all(&mut self) {
        let last = self
            .sources
            .iter()
            .filter_map(WaveSource::last_keyframe_position)
            .chain(self.warps.iter().filter_map(WaveWarpModifier::last_keyframe_position))
            .chain(self.folds.iter().filter_map(WaveFoldModifier::last_keyframe_position))
            .chain(self.windows.iter().filter_map(WaveWindowModifier::last_keyframe_position))
            .chain(self.slews.iter().filter_map(SlewLimitModifier::last_keyframe_position))
            .max()
            .unwrap_or(0);
        self.wavetable.set_num_frames(last + 1);
        let mut max_span = 0.0f32;
        for position in 0..=last {
            max_span = max_span.max(self.render_frame(position));
        }
        self.post_render(max_span);
    }

    /// `postRender`: `postProcess(max_span)` when the creator normalises, `postProcess(0)` when it does not (the
    /// predefined table keeps its shapes' own levels).
    fn post_render(&mut self, max_span: f32) {
        self.wavetable.post_process(if self.full_normalize { max_span } else { 0.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A source with one keyframe: the sine at 0.
    fn sine_source() -> WaveSource {
        let mut source = WaveSource::new();
        source.insert_keyframe(0, &predefined(Shape::Sin));
        source
    }

    #[test]
    fn the_predefined_table_steps_through_the_six_shapes() {
        let mut creator = WavetableCreator::new(OSCILLATOR_WAVE_FRAMES);
        creator.init_predefined_waves();
        let data = creator.wavetable().data();
        // The last keyframe sits at 257·5/6 = 214, so the table holds 215 frames.
        assert_eq!(data.num_frames, 215);
        let amplitude = |frame: usize, harmonic: usize| data.spectrum(frame).amplitudes[harmonic - 1];
        // Frame 0 is the sine: only the fundamental.
        assert!(amplitude(0, 1) > 1000.0, "{}", amplitude(0, 1));
        assert!(amplitude(0, 2) < 0.01, "{}", amplitude(0, 2));
        // Frame 42 is the saturated sine: the tanh brings its odd harmonics in (the second stays out — the curve is
        // odd, so only the odd ones arrive).
        assert!(amplitude(42, 2) < 0.01, "{}", amplitude(42, 2));
        assert!(amplitude(42, 3) > 0.01, "{}", amplitude(42, 3));
        // Frame 214 is the saw: its second harmonic is 2/(2π) of the full-scale transform.
        let saw_second = 1024.0 * 2.0 / (2.0 * std::f32::consts::PI);
        assert!((amplitude(214, 2) - saw_second).abs() < 2.0, "{}", amplitude(214, 2));
    }

    #[test]
    fn a_linear_source_tweens_the_time_domain_between_keyframes() {
        let mut source = WaveSource::new();
        source.set_interpolation(Interpolation::Linear);
        source.insert_keyframe(0, &predefined(Shape::Sin));
        source.insert_keyframe(100, &predefined(Shape::Saw));
        let mut frame = WaveFrame::new();
        source.render(&mut frame, 50);
        let (sin, saw) = (predefined(Shape::Sin), predefined(Shape::Saw));
        for (sample, (a, b)) in frame.time_domain.iter().zip(sin.time_domain.iter().zip(&saw.time_domain)) {
            assert!((sample - (a + b) * 0.5).abs() < 1e-5, "{sample} against {}", (a + b) * 0.5);
        }
        // A position before the first keyframe holds the first keyframe, past the last one holds the last.
        let mut before = WaveFrame::new();
        source.render(&mut before, 0);
        assert_eq!(before.time_domain, sin.time_domain);
        let mut after = WaveFrame::new();
        source.render(&mut after, 100);
        assert_eq!(after.time_domain, saw.time_domain);
    }

    #[test]
    fn the_creator_normalizes_to_a_span_of_two() {
        // A loud frame ten times the saw's level: the default normalisation brings the table's span to exactly 2.
        let mut source = WaveSource::new();
        source.set_interpolation(Interpolation::None);
        let mut loud = predefined(Shape::Saw);
        loud.multiply(10.0);
        source.insert_keyframe(0, &loud);
        source.insert_keyframe(3, &loud);
        let mut creator = WavetableCreator::new(OSCILLATOR_WAVE_FRAMES);
        creator.add_source(source);
        creator.render_all();
        let data = creator.wavetable().data();
        assert_eq!(data.num_frames, 4);
        for frame in 0..4 {
            let min = data.wave_data[frame].iter().cloned().fold(f32::INFINITY, f32::min);
            let max = data.wave_data[frame].iter().cloned().fold(f32::NEG_INFINITY, f32::max);
            assert!((max - min - 2.0).abs() < 1e-3, "frame {frame} spans {}", max - min);
        }
    }
}

#[cfg(test)]
mod warp_tests {
    use super::*;

    /// A frame whose samples are a linear ramp, 0 at the start to 1 at the end — so the warp's positions read off the
    /// output directly.
    fn ramp_frame() -> WaveFrame {
        let mut frame = WaveFrame::new();
        let n = frame.time_domain.len() - 1;
        for (i, sample) in frame.time_domain.iter_mut().enumerate() {
            *sample = i as f32 / n as f32;
        }
        frame.to_frequency_domain();
        frame
    }

    #[test]
    fn the_power_scale_is_the_identity_near_zero_and_mirrors() {
        // `|power| < 0.01` is the identity.
        assert_eq!(high_res_power_scale(0.37, 0.0), 0.37);
        // Power 1: `(e^|v| − 1)/(e − 1)`, mirrored over the origin.
        let expected = |v: f32| (v.abs().exp() - 1.0) / (std::f32::consts::E - 1.0) * if v >= 0.0 { 1.0 } else { -1.0 };
        assert!((high_res_power_scale(0.5, 1.0) - expected(0.5)).abs() < 1e-5);
        assert!((high_res_power_scale(-0.5, 1.0) - expected(-0.5)).abs() < 1e-5);
        // The ends stay put whatever the power.
        assert!(high_res_power_scale(1.0, 3.0).abs() - 1.0 < 1e-5);
    }

    #[test]
    fn a_warp_with_no_power_is_the_identity() {
        let mut warp = WaveWarpModifier::new();
        warp.insert_keyframe(0, 0.0, 0.0);
        let mut frame = predefined(Shape::Saw);
        let before = frame.time_domain.clone();
        warp.render(&mut frame, 0);
        assert_eq!(frame.time_domain, before);
    }

    #[test]
    fn the_horizontal_warp_moves_each_sample_through_the_curve() {
        // The ramp's sample at i sits at position i/(N−1); warped horizontally by power 1 it lands at
        // 0.5·(e^(2p−1) − 1)/(e−1) + 0.5 for p < 0.5 (the negative mirror), read back out of the ramp as the output.
        let mut warp = WaveWarpModifier::new();
        warp.set_interpolation(Interpolation::None);
        warp.insert_keyframe(0, 1.0, 0.0);
        let mut frame = ramp_frame();
        warp.render(&mut frame, 0);
        let n = frame.time_domain.len() - 1;
        let position = |i: usize| i as f32 / n as f32;
        let warped = |p: f32| {
            let mirrored = high_res_power_scale(2.0 * p - 1.0, 1.0);
            0.5 * mirrored + 0.5
        };
        // A quarter of the way in, the ramp reads its warped position back.
        let i = n / 4;
        assert!((frame.time_domain[i] - warped(position(i))).abs() < 1e-3, "{}", frame.time_domain[i]);
        // The midpoint does not move, and the ends stay at the ends.
        assert!((frame.time_domain[n / 2] - 0.5).abs() < 1e-3);
        assert!(frame.time_domain[0].abs() < 1e-3 && (frame.time_domain[n] - 1.0).abs() < 1e-3);
    }

    #[test]
    fn the_vertical_warp_bends_the_values() {
        // Horizontal identity, vertical power 1: the ramp's value at i goes through `(e^v − 1)/(e − 1)`.
        let mut warp = WaveWarpModifier::new();
        warp.set_interpolation(Interpolation::None);
        warp.insert_keyframe(0, 0.0, 1.0);
        let mut frame = ramp_frame();
        warp.render(&mut frame, 0);
        let n = frame.time_domain.len() - 1;
        let v = 0.5;
        let i = (v * n as f32) as usize;
        assert!((frame.time_domain[i] - high_res_power_scale(v, 1.0)).abs() < 1e-3, "{}", frame.time_domain[i]);
        // A frame with no horizontal keyframes is left alone.
        let empty = WaveWarpModifier::new();
        let mut untouched = ramp_frame();
        let before = untouched.time_domain.clone();
        empty.render(&mut untouched, 5);
        assert_eq!(untouched.time_domain, before);
    }

    #[test]
    fn the_frequency_interpolation_keeps_the_partials() {
        // Half way between a sine (one partial) and a saw (all of them), the second harmonic's magnitude is the
        // tween of the square roots squared: √0 and √(2/(2π)) → (√(1/π)/2)² = 1/(4π) of the full-scale transform.
        let mut source = WaveSource::new();
        source.set_interpolation(Interpolation::Frequency);
        source.insert_keyframe(0, &predefined(Shape::Sin));
        source.insert_keyframe(100, &predefined(Shape::Saw));
        let mut frame = WaveFrame::new();
        source.render(&mut frame, 50);
        let expected = 1024.0 / (4.0 * std::f32::consts::PI);
        let second = frame.frequency_domain[4].hypot(frame.frequency_domain[5]);
        assert!((second - expected).abs() < 0.5, "{second} against {expected}");
        // The fundamental tweened too: (√1024 + √(2/π·1024))²/4.
        let fundamental_from = 1024.0f32.sqrt();
        let fundamental_to = (1024.0 * 2.0 / std::f32::consts::PI).sqrt();
        let fundamental = (fundamental_from + fundamental_to).powi(2) / 4.0;
        let first = frame.frequency_domain[2].hypot(frame.frequency_domain[3]);
        assert!((first - fundamental).abs() < 1.0, "{first} against {fundamental}");
    }
}

#[cfg(test)]
mod modifier_tests {
    use super::*;
    use crate::vital::wave_frame::{predefined, Shape, WaveFrame};

    fn ramp_frame() -> WaveFrame {
        let mut frame = WaveFrame::new();
        let n = frame.time_domain.len() - 1;
        for (i, sample) in frame.time_domain.iter_mut().enumerate() {
            *sample = i as f32 / n as f32;
        }
        frame.to_frequency_domain();
        frame
    }

    #[test]
    fn the_fold_bends_the_shape_by_the_boost() {
        // The ramp's peak is 1, so `max_value` stays 1: a sample at 0.5 through `sin(boost · asin(0.5))`.
        let mut fold = WaveFoldModifier::new();
        fold.set_interpolation(Interpolation::None);
        fold.insert_keyframe(0, 2.0);
        let mut frame = ramp_frame();
        fold.render(&mut frame, 0);
        let n = frame.time_domain.len() - 1;
        let at_half = frame.time_domain[n / 2];
        let expected = (2.0 * 0.5f32.asin()).sin();
        assert!((at_half - expected).abs() < 1e-3, "{at_half} against {expected}");
        // A boost of 1 is the identity for samples inside the peak, to the sine's own rounding.
        let mut identity = WaveFoldModifier::new();
        identity.set_interpolation(Interpolation::None);
        identity.insert_keyframe(0, 1.0);
        let mut untouched = ramp_frame();
        let before = untouched.time_domain.clone();
        identity.render(&mut untouched, 0);
        for (sample, expected) in untouched.time_domain.iter().zip(&before) {
            assert!((sample - expected).abs() < 1e-5, "{sample} against {expected}");
        }
    }

    #[test]
    fn the_window_pulls_the_edges_down_by_the_shape() {
        // The cos window: sample t in the left edge (t < 0.25) is scaled by `0.5 − 0.5·cos(π · t/0.25)`.
        let mut window = WaveWindowModifier::new();
        window.set_interpolation(Interpolation::None);
        window.insert_keyframe(0, 0.25, 0.75);
        let mut frame = ramp_frame();
        window.render(&mut frame, 0);
        let n = frame.time_domain.len() - 1;
        // The first sample is scaled to zero; an eighth in, half the cos curve.
        assert!(frame.time_domain[0].abs() < 1e-4, "{}", frame.time_domain[0]);
        let i = n / 8;
        let t = i as f32 / n as f32;
        let scaled = t * (0.5 - 0.5 * (std::f32::consts::PI * (t / 0.25)).cos());
        assert!((frame.time_domain[i] - scaled).abs() < 1e-3, "{}", frame.time_domain[i]);
        // The middle is untouched.
        assert!((frame.time_domain[n / 2] - 0.5).abs() < 1e-3);
        // The right edge, mirrored: at t = 0.875 the curve reads (1 − t)/(1 − 0.75) = 0.5.
        let i = n * 7 / 8;
        let t = i as f32 / n as f32;
        let scaled = t * (0.5 - 0.5 * (std::f32::consts::PI * 0.5).cos());
        assert!((frame.time_domain[i] - scaled).abs() < 1e-3, "{}", frame.time_domain[i]);
    }

    #[test]
    fn the_slew_limits_the_step_and_the_tiny_limit_is_the_identity() {
        // A step from 0 to 1: with `up_run_rise` 1 the rise is capped at 2/N a sample, so no step is steeper.
        let mut step = WaveFrame::new();
        let n = step.time_domain.len();
        for (i, sample) in step.time_domain.iter_mut().enumerate() {
            *sample = if i < n / 2 { 0.0 } else { 1.0 };
        }
        step.to_frequency_domain();
        let mut slew = SlewLimitModifier::new();
        slew.set_interpolation(Interpolation::None);
        slew.insert_keyframe(0, 1.0, 1.0);
        let mut limited = step.clone();
        slew.render(&mut limited, 0);
        let max_delta = 2.0 / n as f32;
        let worst = limited.time_domain.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0f32, f32::max);
        assert!(worst <= max_delta + 1e-6, "{worst} against {max_delta}");
        assert!(limited.time_domain.iter().all(|v| v.is_finite()));
        // A limit so tiny the step could never reach it leaves the frame alone.
        let mut free = SlewLimitModifier::new();
        free.set_interpolation(Interpolation::None);
        free.insert_keyframe(0, 0.0001, 0.0001);
        let mut untouched = step.clone();
        let before = untouched.time_domain.clone();
        free.render(&mut untouched, 0);
        assert_eq!(untouched.time_domain, before);
        // A fold after a source in the creator chain runs too.
        let mut creator = WavetableCreator::new(257);
        let mut source = WaveSource::new();
        source.insert_keyframe(0, &predefined(Shape::Saw));
        creator.add_source(source);
        let mut fold = WaveFoldModifier::new();
        fold.set_interpolation(Interpolation::None);
        fold.insert_keyframe(0, 1.0);
        creator.add_fold(fold);
        creator.render_all();
        assert!(creator.wavetable().data().num_frames == 1);
        assert!(creator.wavetable().data().wave_data[0].iter().all(|v| v.is_finite()));
    }
}

#[cfg(test)]
mod json_tests {
    use super::*;

    #[test]
    fn a_creator_round_trips_through_json() {
        // A creator with a source, a warp, a fold and a window: its JSON re-reads to an equal state.
        let mut creator = WavetableCreator::new(257);
        let mut source = WaveSource::new();
        source.set_interpolation(Interpolation::Frequency);
        source.insert_keyframe(0, &predefined(Shape::Sin));
        source.insert_keyframe(128, &predefined(Shape::Saw));
        creator.add_source(source);
        let mut warp = WaveWarpModifier::new();
        warp.set_horizontal_asymmetric(true);
        warp.insert_keyframe(0, 1.0, -0.5);
        creator.add_warp(warp);
        let mut fold = WaveFoldModifier::new();
        fold.insert_keyframe(64, 2.0);
        creator.add_fold(fold);
        creator.remove_all_dc = false;
        creator.render_all();

        let json = creator.state_to_json();
        let mut restored = WavetableCreator::new(257);
        restored.json_to_state(&json);

        assert_eq!(restored.wavetable().name(), creator.wavetable().name());
        assert_eq!(restored.state_to_json(), json);
        // The rendered frames agree.
        assert_eq!(
            restored.wavetable().data().wave_data,
            creator.wavetable().data().wave_data
        );
    }

    #[test]
    fn json_round_trips_every_modifier() {
        // A creator exercising every modifier type survives a JSON round trip.
        let mut creator = WavetableCreator::new(257);
        let mut source = WaveSource::new();
        source.insert_keyframe(0, &predefined(Shape::Triangle));
        creator.add_source(source);
        let mut warp = WaveWarpModifier::new();
        warp.insert_keyframe(0, 0.3, 0.4);
        creator.add_warp(warp);
        let mut fold = WaveFoldModifier::new();
        fold.insert_keyframe(0, 1.0);
        creator.add_fold(fold);
        let mut window = WaveWindowModifier::new();
        window.set_shape(WindowShape::HalfSin);
        window.insert_keyframe(0, 0.2, 0.8);
        creator.add_window(window);
        let mut slew = SlewLimitModifier::new();
        slew.insert_keyframe(0, 0.5, 0.5);
        creator.add_slew(slew);
        creator.render_all();

        let mut restored = WavetableCreator::new(257);
        restored.json_to_state(&creator.state_to_json());
        assert_eq!(restored.state_to_json(), creator.state_to_json());
    }
}
