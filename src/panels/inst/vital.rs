//! Vital (`flm_audio::vital_synth`), UIHeight 37.5 U: Honeydew's panel for the ported synth, one tall page that
//! follows the original's wireframe order — the oscillator section (wavetable preview, morph, distortion and the
//! unison strip), the filter (response curve and its selectors), the envelopes (curve over the ADSR rows), the LFO
//! (waveform preview), the voice row and the modulation matrix — each under a small section header, so every
//! parameter is reachable without a tab strip. Rows hold four controls of 3.5 U (menus where the parameter has one),
//! and each matrix route is a source menu, a destination menu and an amount knob.

use eframe::egui::{Color32, Id, Mesh, Pos2, Rect, Shape, Stroke, Ui, pos2};

use flm_audio::vital_synth::{
    AMP_ATTACK, AMP_DECAY, AMP_RELEASE, AMP_SUSTAIN, FILTER_ATTACK, FILTER_BLEND, FILTER_CUTOFF, FILTER_DECAY,
    FILTER_ENV_AMOUNT, FILTER_MODEL, FILTER_RELEASE, FILTER_RESONANCE, FILTER_STYLE, FILTER_SUSTAIN, LFO_AMOUNT, LFO_FADE, LFO_RATE,
    MATRIX_AMOUNT, MATRIX_DEST, MATRIX_SOURCE, OSC_DETUNE, OSC_DETUNE_POWER, OSC_DISTORTION, OSC_DISTORTION_AMOUNT,
    OSC_FRAME, OSC_LEVEL, OSC_MORPH, OSC_MORPH_AMOUNT, OSC_STACK_STYLE, OSC_UNISON, LFO_WAVE, PITCH_BEND, PORTAMENTO,
    TRANSPOSE, FM_AMOUNT, RM_AMOUNT, LFO_SYNC, KEYTRACK, FM_RATIO, LFO_AUDIO_RATE,
    OSC2_FRAME, OSC2_UNISON, OSC2_DETUNE, OSC2_DISTORTION, OSC2_DISTORTION_AMOUNT, OSC2_LEVEL, OSC2_MORPH,
    OSC2_MORPH_AMOUNT, OSC2_DETUNE_POWER, OSC2_STACK_STYLE,
    OSC3_FRAME, OSC3_UNISON, OSC3_DETUNE, OSC3_DISTORTION, OSC3_DISTORTION_AMOUNT, OSC3_LEVEL, OSC3_MORPH,
    OSC3_MORPH_AMOUNT, OSC3_DETUNE_POWER, OSC3_STACK_STYLE,
};

use crate::panels::build::*;
use crate::ui::UiCtx;

/// The teal the original fills its envelope and LFO curves with.
const TEAL: Color32 = Color32::from_rgb(0x35, 0xd8, 0xc4);
/// The violet the original draws its wavetable with.
const VIOLET: Color32 = Color32::from_rgb(0x94, 0x70, 0xe6);
/// The grey the original draws its filter response with.
const GRAY: Color32 = Color32::from_rgb(0x56, 0x7a, 0x82);

pub(in crate::panels) fn panel() -> Option<Panel> {
    Some(Panel::new(vstack([
        header(1, "OSC"),
        display(2).h(Size::U(1.5)).draw(wave_preview),
        hstack([
            knob(3, "Frame").p(OSC_FRAME),
            menu_button(4, "Morph").p(OSC_MORPH),
            knob(5, "Morph Amt").p(OSC_MORPH_AMOUNT),
            knob(6, "Level").p(OSC_LEVEL),
        ])
        .h(Size::U(2.0)),
        hstack([
            menu_button(7, "Distort").p(OSC_DISTORTION),
            knob(8, "Dist Amt").p(OSC_DISTORTION_AMOUNT),
            knob(9, "Unison").p(OSC_UNISON),
            knob(10, "Detune").p(OSC_DETUNE),
        ])
        .h(Size::U(2.0)),
        hstack([
            knob(11, "Detune Power").p(OSC_DETUNE_POWER),
            menu_button(12, "Stack").p(OSC_STACK_STYLE),
        ])
        .h(Size::U(2.0)),
        header(13, "FILTER"),
        display(14).h(Size::U(1.0)).draw(filter_curve),
        hstack([
            menu_button(15, "Model").p(FILTER_MODEL),
            menu_button(16, "Style").p(FILTER_STYLE),
            knob(17, "Env Amt").p(FILTER_ENV_AMOUNT),
        ])
        .h(Size::U(2.0)),
        hstack([
            knob(18, "Cut").p(FILTER_CUTOFF),
            knob(19, "Res").p(FILTER_RESONANCE),
            knob(20, "Mix").p(FILTER_BLEND),
            knob(21, "Key Trk").p(KEYTRACK),
        ])
        .h(Size::U(2.0)),
        header(22, "ENV"),
        display(23).h(Size::U(1.0)).draw(envelope),
        hstack([
            text(24, "Amp").w(Size::U(1.2)),
            knob(25, "A").p(AMP_ATTACK),
            knob(26, "D").p(AMP_DECAY),
            knob(27, "S").p(AMP_SUSTAIN),
            knob(28, "R").p(AMP_RELEASE),
        ])
        .h(Size::U(2.0)),
        hstack([
            text(29, "Flt").w(Size::U(1.2)),
            knob(30, "A").p(FILTER_ATTACK),
            knob(31, "D").p(FILTER_DECAY),
            knob(32, "S").p(FILTER_SUSTAIN),
            knob(33, "R").p(FILTER_RELEASE),
        ])
        .h(Size::U(2.0)),
        header(34, "LFO"),
        display(35).h(Size::U(1.0)).draw(lfo_wave),
        hstack([
            knob(36, "Freq").p(LFO_RATE),
            knob(37, "Amt").p(LFO_AMOUNT),
            knob(38, "Fade").p(LFO_FADE),
            menu_button(39, "Wave").p(LFO_WAVE),
        ])
        .h(Size::U(2.0)),
        hstack([
            menu_button(40, "Mode").p(LFO_SYNC),
            toggle(41, "Audio").p(LFO_AUDIO_RATE),
        ])
        .h(Size::U(2.0)),
        header(42, "VOICE"),
        hstack([
            knob(43, "Bend").p(PITCH_BEND),
            knob(44, "Portamento").p(PORTAMENTO),
            knob(45, "Transpose").p(TRANSPOSE),
        ])
        .h(Size::U(2.0)),
        hstack([
            knob(46, "FM").p(FM_AMOUNT),
            knob(47, "RM").p(RM_AMOUNT),
            knob(48, "FM Ratio").p(FM_RATIO),
        ])
        .h(Size::U(2.0)),
        header(49, "MATRIX"),
        matrix_row(50, "1", 0).h(Size::U(2.0)),
        matrix_row(54, "2", 1).h(Size::U(2.0)),
        matrix_row(58, "3", 2).h(Size::U(2.0)),
        header(62, "OSC 2"),
        hstack([
            knob(63, "Frame").p(OSC2_FRAME),
            menu_button(64, "Morph").p(OSC2_MORPH),
            knob(65, "Morph Amt").p(OSC2_MORPH_AMOUNT),
            knob(66, "Level").p(OSC2_LEVEL),
        ])
        .h(Size::U(2.0)),
        hstack([
            menu_button(67, "Distort").p(OSC2_DISTORTION),
            knob(68, "Dist Amt").p(OSC2_DISTORTION_AMOUNT),
            knob(69, "Unison").p(OSC2_UNISON),
            knob(70, "Detune").p(OSC2_DETUNE),
        ])
        .h(Size::U(2.0)),
        hstack([
            knob(71, "Detune Power").p(OSC2_DETUNE_POWER),
            menu_button(72, "Stack").p(OSC2_STACK_STYLE),
        ])
        .h(Size::U(2.0)),
        header(73, "OSC 3"),
        hstack([
            knob(74, "Frame").p(OSC3_FRAME),
            menu_button(75, "Morph").p(OSC3_MORPH),
            knob(76, "Morph Amt").p(OSC3_MORPH_AMOUNT),
            knob(77, "Level").p(OSC3_LEVEL),
        ])
        .h(Size::U(2.0)),
        hstack([
            menu_button(78, "Distort").p(OSC3_DISTORTION),
            knob(79, "Dist Amt").p(OSC3_DISTORTION_AMOUNT),
            knob(80, "Unison").p(OSC3_UNISON),
            knob(81, "Detune").p(OSC3_DETUNE),
        ])
        .h(Size::U(2.0)),
        hstack([
            knob(82, "Detune Power").p(OSC3_DETUNE_POWER),
            menu_button(83, "Stack").p(OSC3_STACK_STYLE),
        ])
        .h(Size::U(2.0)),
    ])))
}

/// A section header: a short all-caps label over its controls.
fn header(id: u32, label: &'static str) -> Part {
    text(id, label).h(Size::U(0.5))
}

/// One matrix row: its number, the source menu, the destination menu and the amount, `#id` the first of the four.
fn matrix_row(id: u32, number: &'static str, row: usize) -> Part {
    hstack([
        text(id, number).w(Size::U(1.2)),
        menu_button(id + 1, "Source").p(MATRIX_SOURCE[row]),
        menu_button(id + 2, "Dest").p(MATRIX_DEST[row]),
        knob(id + 3, "Amount").p(MATRIX_AMOUNT[row]),
    ])
}

/// Fills the area under `points` down to `bottom` and strokes the polyline on top.
fn filled_curve(ui: &Ui, points: &[Pos2], bottom: f32, fill: Color32, ink: Color32, px: f32) {
    let mut mesh = Mesh::default();
    for w in points.windows(2) {
        let i = mesh.vertices.len() as u32;
        for v in [w[0], w[1], pos2(w[1].x, bottom), pos2(w[0].x, bottom)] {
            mesh.colored_vertex(v, fill);
        }
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i, i + 2, i + 3);
    }
    ui.painter().add(Shape::mesh(mesh));
    ui.painter().add(Shape::line(points.to_vec(), Stroke::new(px, ink)));
}

/// Vertical grid lines and small handle dots, as the original's envelope and LFO plots draw them.
fn grid_handles(ui: &Ui, r: Rect, lines: usize, handles: &[(f32, f32)], ink: Color32, px: f32) {
    let grid = ink.gamma_multiply(0.35);
    for k in 1..lines {
        let x = r.left() + (k as f32 / lines as f32) * r.width();
        ui.painter().line_segment(
            [pos2(x, r.top()), pos2(x, r.bottom())],
            Stroke::new(px, grid),
        );
    }
    for &(t, v) in handles {
        let c = pos2(r.left() + t * r.width(), r.bottom() - v * r.height());
        ui.painter().circle_filled(c, 2.5 * px * 2.0, ink);
    }
}

/// The oscillator's wavetable preview: a filled wave whose phase follows the frame and whose upper harmonics follow
/// the morph amount, the original's wave box.
fn wave_preview(
    ui: &mut Ui,
    cx: &UiCtx,
    _id: Id,
    r: Rect,
    module: &mut ModuleInstance,
    _state: &mut PanelState,
    _ink: Color32,
) -> Vec<usize> {
    let (frame, morph) = (module.params[OSC_FRAME], module.params[OSC_MORPH_AMOUNT]);
    let h = r.height();
    let y = |v: f32| r.top() + (0.5 - v.clamp(0.0, 1.0) * 0.45) * h;
    let phase = frame * std::f32::consts::TAU;
    let n = 64;
    let mut points = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let v = 0.5
            + 0.36 * (t * std::f32::consts::TAU + phase).sin()
            + 0.14 * (3.0 * t * std::f32::consts::TAU - phase).sin() * (1.0 - morph)
            + 0.1 * morph * (5.0 * t * std::f32::consts::TAU + 2.0 * phase).sin();
        points.push(pos2(r.left() + t * r.width(), y(v)));
    }
    let px = 1.0 / cx.m.ppp();
    filled_curve(ui, &points, r.bottom(), VIOLET.gamma_multiply(0.15), VIOLET, px);
    Vec::new()
}

/// The Amp envelope: attack up to full, decay to the sustain level, hold, release down, filled teal. The attack and
/// release legs widen with their times.
fn envelope(
    ui: &mut Ui,
    cx: &UiCtx,
    _id: Id,
    r: Rect,
    module: &mut ModuleInstance,
    _state: &mut PanelState,
    _ink: Color32,
) -> Vec<usize> {
    let (a, d, s, rel) = (
        module.params[AMP_ATTACK],
        module.params[AMP_DECAY],
        module.params[AMP_SUSTAIN],
        module.params[AMP_RELEASE],
    );
    let h = r.height();
    let x = |t: f32| r.left() + t * r.width();
    let y = |v: f32| r.bottom() - v * h;
    let ax = 0.15 + 0.1 * a;
    let dx = ax + 0.1 + 0.08 * d;
    let sx = dx + 0.42;
    let rx = (sx + 0.1 + 0.12 * rel).min(1.0);
    let points = [
        pos2(x(0.0), y(0.0)),
        pos2(x(ax), y(1.0)),
        pos2(x(dx), y(s)),
        pos2(x(sx), y(s)),
        pos2(x(rx), y(0.0)),
    ];
    let px = 1.0 / cx.m.ppp();
    grid_handles(ui, r, 5, &[(ax, 1.0), (dx, s)], TEAL, px);
    filled_curve(ui, &points, r.bottom(), TEAL.gamma_multiply(0.18), TEAL, px);
    Vec::new()
}

/// One cycle of the LFO's wave, filled teal, as the original's LFO display draws it.
fn lfo_wave(
    ui: &mut Ui,
    cx: &UiCtx,
    _id: Id,
    r: Rect,
    module: &mut ModuleInstance,
    _state: &mut PanelState,
    _ink: Color32,
) -> Vec<usize> {
    let idx = (module.params[LFO_WAVE] * 5.0).round() as usize;
    let h = r.height();
    let y = |v: f32| r.bottom() - v * h;
    let n = 48;
    let mut points = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let v = match idx {
            0 => 0.5 + 0.5 * (t * std::f32::consts::TAU).sin(), // Sine
            1 => 1.0 - 2.0 * (t - 0.5).abs(),                   // Triangle
            2 => {
                if t < 0.5 {
                    1.0
                } else {
                    0.0
                }
            } // Square
            3 => t,                          // Saw
            4 => 1.0 - t,                    // Ramp
            _ => {
                // Random: eight deterministic steps.
                let k = (t * 8.0).floor() as u32;
                ((k.wrapping_mul(2_654_435_761) >> 16) & 0xffff) as f32 / 65535.0
            }
        };
        points.push(pos2(r.left() + t * r.width(), y(v)));
    }
    let px = 1.0 / cx.m.ppp();
    grid_handles(ui, r, 4, &[(0.25, 0.75), (0.5, 1.0), (0.75, 0.75)], TEAL, px);
    filled_curve(ui, &points, r.bottom(), TEAL.gamma_multiply(0.18), TEAL, px);
    Vec::new()
}

/// The filter's low-pass response: flat in the passband, then a roll-off at the cutoff, with a resonance bump just
/// below it, the original's subtle response curve.
fn filter_curve(
    ui: &mut Ui,
    cx: &UiCtx,
    _id: Id,
    r: Rect,
    module: &mut ModuleInstance,
    _state: &mut PanelState,
    _ink: Color32,
) -> Vec<usize> {
    let (cut, res) = (module.params[FILTER_CUTOFF], module.params[FILTER_RESONANCE]);
    let top = r.top() + r.height() * 0.18;
    let bottom = r.bottom();
    let cut_x = r.left() + (0.12 + 0.72 * cut) * r.width();
    let peak = (top - (top - bottom) * 0.15) - res * (top - bottom) * 0.35;
    let n = 40;
    let mut points = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let x = r.left() + (i as f32 / n as f32) * r.width();
        let y = if x <= cut_x {
            let g = (-((x - cut_x) / (r.width() * 0.05)).powi(2)).exp();
            peak + (top - peak) * (1.0 - g)
        } else {
            top + (bottom - top) * ((x - cut_x) / (r.width() * 0.7)).min(1.0)
        };
        points.push(pos2(x, y));
    }
    let px = 1.0 / cx.m.ppp();
    let ink = GRAY.gamma_multiply(0.8);
    ui.painter().add(Shape::line(points, Stroke::new(px, ink)));
    Vec::new()
}

#[cfg(test)]
pub const REFERENCE: Reference = Reference {
    size: [14.0, 48.5],
    settings: &[],
    cases: &[Case {
        name: "page",
        tab: 0,
        params: &[],
        settings: &[],
        flags: &[],
        rows: &[
            row(1, Widget::Text, "OSC", [0.0, 0.0, 14.0, 0.5]).h(Size::U(0.5)),
            row(2, Widget::Display, "", [0.0, 0.5, 14.0, 1.5]).h(Size::U(1.5)),
            row(3, Widget::Knob, "Frame", [0.0, 2.0, 3.5, 2.0]).p(1),
            row(4, Widget::MenuButton, "Morph", [3.5, 2.0, 3.5, 2.0]).p(23),
            row(5, Widget::Knob, "Morph Amt", [7.0, 2.0, 3.5, 2.0]).p(24),
            row(6, Widget::Knob, "Level", [10.5, 2.0, 3.5, 2.0]).p(6),
            row(7, Widget::MenuButton, "Distort", [0.0, 4.0, 3.5, 2.0]).p(4),
            row(8, Widget::Knob, "Dist Amt", [3.5, 4.0, 3.5, 2.0]).p(5),
            row(9, Widget::Knob, "Unison", [7.0, 4.0, 3.5, 2.0]).p(2),
            row(10, Widget::Knob, "Detune", [10.5, 4.0, 3.5, 2.0]).p(3),
            row(11, Widget::Knob, "Detune Power", [0.0, 6.0, 7.0, 2.0]).p(36),
            row(12, Widget::MenuButton, "Stack", [7.0, 6.0, 7.0, 2.0]).p(37),
            row(13, Widget::Text, "FILTER", [0.0, 8.0, 14.0, 0.5]).h(Size::U(0.5)),
            row(14, Widget::Display, "", [0.0, 8.5, 14.0, 1.0]).h(Size::U(1.0)),
            row(15, Widget::MenuButton, "Model", [0.0, 9.5, 4.66, 2.0]).p(34),
            row(16, Widget::MenuButton, "Style", [4.66, 9.5, 4.67, 2.0]).p(10),
            row(17, Widget::Knob, "Env Amt", [9.33, 9.5, 4.67, 2.0]).p(11),
            row(18, Widget::Knob, "Cut", [0.0, 11.5, 3.5, 2.0]).p(7),
            row(19, Widget::Knob, "Res", [3.5, 11.5, 3.5, 2.0]).p(8),
            row(20, Widget::Knob, "Mix", [7.0, 11.5, 3.5, 2.0]).p(9),
            row(21, Widget::Knob, "Key Trk", [10.5, 11.5, 3.5, 2.0]).p(44),
            row(22, Widget::Text, "ENV", [0.0, 13.5, 14.0, 0.5]).h(Size::U(0.5)),
            row(23, Widget::Display, "", [0.0, 14.0, 14.0, 1.0]).h(Size::U(1.0)),
            row(24, Widget::Text, "Amp", [0.0, 15.0, 1.2, 2.0]).w(Size::U(1.2)),
            row(25, Widget::Knob, "A", [1.2, 15.0, 3.2, 2.0]).p(12),
            row(26, Widget::Knob, "D", [4.4, 15.0, 3.2, 2.0]).p(13),
            row(27, Widget::Knob, "S", [7.6, 15.0, 3.2, 2.0]).p(14),
            row(28, Widget::Knob, "R", [10.8, 15.0, 3.2, 2.0]).p(15),
            row(29, Widget::Text, "Flt", [0.0, 17.0, 1.2, 2.0]).w(Size::U(1.2)),
            row(30, Widget::Knob, "A", [1.2, 17.0, 3.2, 2.0]).p(16),
            row(31, Widget::Knob, "D", [4.4, 17.0, 3.2, 2.0]).p(17),
            row(32, Widget::Knob, "S", [7.6, 17.0, 3.2, 2.0]).p(18),
            row(33, Widget::Knob, "R", [10.8, 17.0, 3.2, 2.0]).p(19),
            row(34, Widget::Text, "LFO", [0.0, 19.0, 14.0, 0.5]).h(Size::U(0.5)),
            row(35, Widget::Display, "", [0.0, 19.5, 14.0, 1.0]).h(Size::U(1.0)),
            row(36, Widget::Knob, "Freq", [0.0, 20.5, 3.5, 2.0]).p(20),
            row(37, Widget::Knob, "Amt", [3.5, 20.5, 3.5, 2.0]).p(21),
            row(38, Widget::Knob, "Fade", [7.0, 20.5, 3.5, 2.0]).p(22),
            row(39, Widget::MenuButton, "Wave", [10.5, 20.5, 3.5, 2.0]).p(35),
            row(40, Widget::MenuButton, "Mode", [0.0, 22.5, 7.0, 2.0]).p(43),
            row(41, Widget::Toggle, "Audio", [7.0, 22.5, 7.0, 2.0]).p(46),
            row(42, Widget::Text, "VOICE", [0.0, 24.5, 14.0, 0.5]).h(Size::U(0.5)),
            row(43, Widget::Knob, "Bend", [0.0, 25.0, 4.66, 2.0]).p(39),
            row(44, Widget::Knob, "Portamento", [4.66, 25.0, 4.67, 2.0]).p(38),
            row(45, Widget::Knob, "Transpose", [9.33, 25.0, 4.67, 2.0]).p(40),
            row(46, Widget::Knob, "FM", [0.0, 27.0, 4.66, 2.0]).p(41),
            row(47, Widget::Knob, "RM", [4.66, 27.0, 4.67, 2.0]).p(42),
            row(48, Widget::Knob, "FM Ratio", [9.33, 27.0, 4.67, 2.0]).p(45),
            row(49, Widget::Text, "MATRIX", [0.0, 29.0, 14.0, 0.5]).h(Size::U(0.5)),
            row(50, Widget::Text, "1", [0.0, 29.5, 1.2, 2.0]).w(Size::U(1.2)),
            row(51, Widget::MenuButton, "Source", [1.2, 29.5, 4.26, 2.0]).p(25),
            row(52, Widget::MenuButton, "Dest", [5.46, 29.5, 4.27, 2.0]).p(26),
            row(53, Widget::Knob, "Amount", [9.73, 29.5, 4.27, 2.0]).p(27),
            row(54, Widget::Text, "2", [0.0, 31.5, 1.2, 2.0]).w(Size::U(1.2)),
            row(55, Widget::MenuButton, "Source", [1.2, 31.5, 4.26, 2.0]).p(28),
            row(56, Widget::MenuButton, "Dest", [5.46, 31.5, 4.27, 2.0]).p(29),
            row(57, Widget::Knob, "Amount", [9.73, 31.5, 4.27, 2.0]).p(30),
            row(58, Widget::Text, "3", [0.0, 33.5, 1.2, 2.0]).w(Size::U(1.2)),
            row(59, Widget::MenuButton, "Source", [1.2, 33.5, 4.26, 2.0]).p(31),
            row(60, Widget::MenuButton, "Dest", [5.46, 33.5, 4.27, 2.0]).p(32),
            row(61, Widget::Knob, "Amount", [9.73, 33.5, 4.27, 2.0]).p(33),
            row(62, Widget::Text, "OSC 2", [0.0, 35.5, 14.0, 0.5]).h(Size::U(0.5)),
            row(63, Widget::Knob, "Frame", [0.0, 36.0, 3.5, 2.0]).p(47),
            row(64, Widget::MenuButton, "Morph", [3.5, 36.0, 3.5, 2.0]).p(53),
            row(65, Widget::Knob, "Morph Amt", [7.0, 36.0, 3.5, 2.0]).p(54),
            row(66, Widget::Knob, "Level", [10.5, 36.0, 3.5, 2.0]).p(52),
            row(67, Widget::MenuButton, "Distort", [0.0, 38.0, 3.5, 2.0]).p(50),
            row(68, Widget::Knob, "Dist Amt", [3.5, 38.0, 3.5, 2.0]).p(51),
            row(69, Widget::Knob, "Unison", [7.0, 38.0, 3.5, 2.0]).p(48),
            row(70, Widget::Knob, "Detune", [10.5, 38.0, 3.5, 2.0]).p(49),
            row(71, Widget::Knob, "Detune Power", [0.0, 40.0, 7.0, 2.0]).p(55),
            row(72, Widget::MenuButton, "Stack", [7.0, 40.0, 7.0, 2.0]).p(56),
            row(73, Widget::Text, "OSC 3", [0.0, 42.0, 14.0, 0.5]).h(Size::U(0.5)),
            row(74, Widget::Knob, "Frame", [0.0, 42.5, 3.5, 2.0]).p(57),
            row(75, Widget::MenuButton, "Morph", [3.5, 42.5, 3.5, 2.0]).p(63),
            row(76, Widget::Knob, "Morph Amt", [7.0, 42.5, 3.5, 2.0]).p(64),
            row(77, Widget::Knob, "Level", [10.5, 42.5, 3.5, 2.0]).p(62),
            row(78, Widget::MenuButton, "Distort", [0.0, 44.5, 3.5, 2.0]).p(60),
            row(79, Widget::Knob, "Dist Amt", [3.5, 44.5, 3.5, 2.0]).p(61),
            row(80, Widget::Knob, "Unison", [7.0, 44.5, 3.5, 2.0]).p(58),
            row(81, Widget::Knob, "Detune", [10.5, 44.5, 3.5, 2.0]).p(59),
            row(82, Widget::Knob, "Detune Power", [0.0, 46.5, 7.0, 2.0]).p(65),
            row(83, Widget::MenuButton, "Stack", [7.0, 46.5, 7.0, 2.0]).p(66),
        ],
    }],
};
