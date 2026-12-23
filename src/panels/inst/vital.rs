//! Vital (`flm_audio::vital_synth`), UIHeight 16.5 U: a tab strip over eight pages — OSC 1/2/3, FILTER, ENV, LFO,
//! VOICE and MATRIX — one section a page, split the same way the full-screen editor is. Rows hold up to four
//! controls of 3.5 U (menus where the parameter has one), the envelopes are four A/D/S/R rows, the LFOs five rows
//! (the first LFO's depth, fade, mode and audio switch get a row of their own) and the matrix's eight routes sit
//! two a line, each route a source menu, a destination menu and an amount knob.

use eframe::egui::{Color32, Id, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2};

use flm_audio::vital_synth::{
    AMP_ATTACK, AMP_DECAY, AMP_RELEASE, AMP_SUSTAIN, ENV3_ATTACK, ENV3_DECAY, ENV3_RELEASE, ENV3_SUSTAIN,
    ENV4_ATTACK, ENV4_DECAY, ENV4_RELEASE, ENV4_SUSTAIN, FILTER_ATTACK, FILTER_BLEND, FILTER_CUTOFF, FILTER_DECAY,
    FILTER_ENV_AMOUNT, FILTER_MODEL, FILTER_RELEASE, FILTER_RESONANCE, FILTER_STYLE, FILTER_SUSTAIN, KEYTRACK,
    LFO_AMOUNT, LFO_AUDIO_RATE, LFO_BEATS, LFO_FADE, LFO_RATE, LFO_SYNC, LFO_WAVE, LFO2_BEATS, LFO2_RATE, LFO2_WAVE,
    LFO3_BEATS, LFO3_RATE, LFO3_WAVE, LFO4_BEATS, LFO4_RATE, LFO4_WAVE, MATRIX_AMOUNT, MATRIX_DEST, MATRIX_ROWS,
    MATRIX_SOURCE, ModSource, OSC_DETUNE, OSC_DETUNE_POWER, OSC_DISTORTION, OSC_DISTORTION_AMOUNT, OSC_FRAME,
    OSC_LEVEL, OSC_MORPH, OSC_MORPH_AMOUNT, OSC_STACK_STYLE, OSC_UNISON, OSC2_DETUNE, OSC2_DETUNE_POWER,
    OSC2_DISTORTION, OSC2_DISTORTION_AMOUNT, OSC2_FRAME, OSC2_LEVEL, OSC2_MORPH, OSC2_MORPH_AMOUNT, OSC2_STACK_STYLE,
    OSC2_UNISON, OSC3_DETUNE, OSC3_DETUNE_POWER, OSC3_DISTORTION, OSC3_DISTORTION_AMOUNT, OSC3_FRAME, OSC3_LEVEL,
    OSC3_MORPH, OSC3_MORPH_AMOUNT, OSC3_STACK_STYLE, OSC3_UNISON, PITCH_BEND, PORTAMENTO, RM_AMOUNT, FM_AMOUNT,
    FM_RATIO, TRANSPOSE, destination_of, lfo_beat_seconds, lfo_rate, morph_bipolar, morph_of, source_of,
    time_seconds,
};

use crate::panels::build::*;
use crate::ui::UiCtx;

/// The violet the original draws its wavetable with.
const VIOLET: Color32 = Color32::from_rgb(0x94, 0x70, 0xe6);
/// The grey the original draws its filter response with.
const GRAY: Color32 = Color32::from_rgb(0x56, 0x7a, 0x82);
/// The teal the original fills its envelope and LFO curves with.
const TEAL: Color32 = Color32::from_rgb(0x35, 0xd8, 0xc4);

/// The tab strip's pages, the same eight the full-screen editor has.
const TABS: &str = "OSC 1 · OSC 2 · OSC 3 · FILTER · ENV · LFO · VOICE · MATRIX";

/// One oscillator page: the wave preview, then the frame/morph row, the distortion/unison row and the detune-power
/// and stack row. `base` is the first of the eleven ids, `frame` the oscillator's frame parameter.
fn osc_page(base: u32, tab: usize, frame: usize, morph: usize, morph_amt: usize, level: usize, distortion: usize, distortion_amt: usize, unison: usize, detune: usize, detune_power: usize, stack: usize, draw: crate::panels::Draw, amount_text: fn(&[f32], f32) -> String) -> Part {
    vstack([
        display(base).h(Size::U(1.0)).draw(draw),
        hstack([
            vknob(base + 1, "Frame").p(frame),
            menu_button(base + 2, "Morph").p(morph),
            vknob(base + 3, "Morph Amt").p(morph_amt).value_fn(amount_text),
            vknob(base + 4, "Level").p(level),
        ])
        .h(Size::U(2.62)),
        hstack([
            menu_button(base + 5, "Distort").p(distortion),
            vknob(base + 6, "Dist Amt").p(distortion_amt),
            vknob(base + 7, "Unison").p(unison),
            vknob(base + 8, "Detune").p(detune),
        ])
        .h(Size::U(2.62)),
        hstack([
            vknob(base + 9, "Detune Power").p(detune_power).w(Size::U(7.0)),
            menu_button(base + 10, "Stack").p(stack).w(Size::U(7.0)),
        ])
        .h(Size::U(2.62)),
    ])
    .show(Show::Tab(tab))
}

/// One matrix line: two routes side by side, each its number, a source menu, a destination menu and an amount.
fn matrix_line(id: u32, a: &'static str, ra: usize, b: &'static str, rb: usize) -> Part {
    hstack([
        text(id, a).w(Size::U(0.8)),
        menu_button(id + 1, "Source").p(MATRIX_SOURCE[ra]).w(Size::U(2.0)),
        menu_button(id + 2, "Dest").p(MATRIX_DEST[ra]).w(Size::U(2.0)),
        vknob(id + 3, "Amount").p(MATRIX_AMOUNT[ra]).w(Size::U(2.2)),
        text(id + 4, b).w(Size::U(0.8)),
        menu_button(id + 5, "Source").p(MATRIX_SOURCE[rb]).w(Size::U(2.0)),
        menu_button(id + 6, "Dest").p(MATRIX_DEST[rb]).w(Size::U(2.0)),
        vknob(id + 7, "Amount").p(MATRIX_AMOUNT[rb]).w(Size::U(2.2)),
    ])
}

/// One envelope row: its name, then the A/D/S/R knobs.
fn env_row(id: u32, name: &'static str, attack: usize, decay: usize, sustain: usize, release: usize) -> Part {
    hstack([
        text(id, name).w(Size::U(1.2)),
        vknob(id + 1, "A").p(attack),
        vknob(id + 2, "D").p(decay),
        vknob(id + 3, "S").p(sustain),
        vknob(id + 4, "R").p(release),
    ])
}

/// One LFO row: its name, then the wave menu, the rate knob and the beats menu.
fn lfo_row(id: u32, name: &'static str, wave: usize, rate: usize, beats: usize) -> Part {
    hstack([
        text(id, name).w(Size::U(1.2)),
        menu_button(id + 1, "Wave").p(wave),
        vknob(id + 2, "Rate").p(rate),
        menu_button(id + 3, "Beats").p(beats),
    ])
}

pub(in crate::panels) fn panel() -> Option<Panel> {
    Some(Panel::new(vstack([
        tabs(1, TABS).h(Size::U(1.25)),
        osc_page(
            2, 0, OSC_FRAME, OSC_MORPH, OSC_MORPH_AMOUNT, OSC_LEVEL, OSC_DISTORTION, OSC_DISTORTION_AMOUNT, OSC_UNISON,
            OSC_DETUNE, OSC_DETUNE_POWER, OSC_STACK_STYLE, osc1_wave, morph_amt_1,
        ),
        osc_page(
            13, 1, OSC2_FRAME, OSC2_MORPH, OSC2_MORPH_AMOUNT, OSC2_LEVEL, OSC2_DISTORTION, OSC2_DISTORTION_AMOUNT,
            OSC2_UNISON, OSC2_DETUNE, OSC2_DETUNE_POWER, OSC2_STACK_STYLE, osc2_wave, morph_amt_2,
        ),
        osc_page(
            24, 2, OSC3_FRAME, OSC3_MORPH, OSC3_MORPH_AMOUNT, OSC3_LEVEL, OSC3_DISTORTION, OSC3_DISTORTION_AMOUNT,
            OSC3_UNISON, OSC3_DETUNE, OSC3_DETUNE_POWER, OSC3_STACK_STYLE, osc3_wave, morph_amt_3,
        ),
        // FILTER: the response curve, then the selectors and the tone row.
        vstack([
            display(35).h(Size::U(1.0)).draw(filter_curve),
            hstack([
                menu_button(36, "Model").p(FILTER_MODEL),
                menu_button(37, "Style").p(FILTER_STYLE),
                vknob(38, "Env Amt").p(FILTER_ENV_AMOUNT),
            ])
            .h(Size::U(2.62)),
            hstack([
                vknob(39, "Cut").p(FILTER_CUTOFF),
                vknob(40, "Res").p(FILTER_RESONANCE),
                vknob(41, "Mix").p(FILTER_BLEND),
                vknob(42, "Key Trk").p(KEYTRACK),
            ])
            .h(Size::U(2.62)),
        ])
        .show(Show::Tab(3)),
        // ENV: the amp envelope's draggable curve, then the four envelopes, A/D/S/R a row.
        vstack([
            display(43).h(Size::U(1.0)).draw(env_grid),
            env_row(44, "Amp", AMP_ATTACK, AMP_DECAY, AMP_SUSTAIN, AMP_RELEASE).h(Size::U(2.62)),
            env_row(49, "Flt", FILTER_ATTACK, FILTER_DECAY, FILTER_SUSTAIN, FILTER_RELEASE).h(Size::U(2.62)),
            env_row(54, "Env 3", ENV3_ATTACK, ENV3_DECAY, ENV3_SUSTAIN, ENV3_RELEASE).h(Size::U(2.62)),
            env_row(59, "Env 4", ENV4_ATTACK, ENV4_DECAY, ENV4_SUSTAIN, ENV4_RELEASE).h(Size::U(2.62)),
        ])
        .show(Show::Tab(4)),
        // LFO: the first LFO's draggable wave, then its depth, fade, mode and audio-rate row and the three extra LFOs.
        vstack([
            display(64).h(Size::U(1.0)).draw(lfo_grid),
            lfo_row(65, "LFO 1", LFO_WAVE, LFO_RATE, LFO_BEATS).h(Size::U(2.62)),
            hstack([
                vknob(69, "Amt").p(LFO_AMOUNT),
                vknob(70, "Fade").p(LFO_FADE),
                menu_button(71, "Mode").p(LFO_SYNC),
                toggle(72, "Audio").p(LFO_AUDIO_RATE),
            ])
            .h(Size::U(2.62)),
            lfo_row(73, "LFO 2", LFO2_WAVE, LFO2_RATE, LFO2_BEATS).h(Size::U(2.62)),
            lfo_row(77, "LFO 3", LFO3_WAVE, LFO3_RATE, LFO3_BEATS).h(Size::U(2.62)),
            lfo_row(81, "LFO 4", LFO4_WAVE, LFO4_RATE, LFO4_BEATS).h(Size::U(2.62)),
        ])
        .show(Show::Tab(5)),
        // VOICE: the keyboard row and the FM/RM amounts.
        vstack([
            hstack([
                vknob(85, "Bend").p(PITCH_BEND),
                vknob(86, "Portamento").p(PORTAMENTO),
                vknob(87, "Transpose").p(TRANSPOSE),
            ])
            .h(Size::U(2.62)),
            hstack([
                vknob(88, "FM").p(FM_AMOUNT),
                vknob(89, "RM").p(RM_AMOUNT),
                vknob(90, "FM Ratio").p(FM_RATIO),
            ])
            .h(Size::U(2.62)),
        ])
        .show(Show::Tab(6)),
        // MATRIX: the eight routes, two a line.
        vstack([
            matrix_line(91, "1", 0, "5", 4).h(Size::U(2.62)),
            matrix_line(99, "2", 1, "6", 5).h(Size::U(2.62)),
            matrix_line(107, "3", 2, "7", 6).h(Size::U(2.62)),
            matrix_line(115, "4", 3, "8", 7).h(Size::U(2.62)),
        ])
        .show(Show::Tab(7)),
    ]))
    .hook(vital_hook))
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

/// The oscillator's wave preview: the frame the knob points at, as the predefined table's shapes — the sine and
/// saturated sine to frame 63, the triangle to 106, the square to 149, the pulse to 192 and the saw after that —
/// with the morph amount folding a third harmonic in, so the preview moves like the engine sounds.
fn wave_draw(
    ui: &mut Ui,
    cx: &UiCtx,
    r: Rect,
    module: &mut ModuleInstance,
    frame_param: usize,
    morph_param: usize,
) -> Vec<usize> {
    let frame = module.params[frame_param];
    let morph = module.params[morph_param];
    let idx = (frame * 214.0).round() as usize;
    let h = r.height();
    let y = |v: f32| r.top() + (0.5 - v.clamp(0.0, 1.0) * 0.45) * h;
    let n = 64;
    let mut points = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let v = if idx < 64 {
            0.5 + 0.45 * (t * std::f32::consts::TAU).sin()
        } else if idx < 107 {
            1.0 - 2.0 * (t - 0.5).abs()
        } else if idx < 150 {
            if t < 0.5 { 1.0 } else { 0.0 }
        } else if idx < 193 {
            if t < 0.3 { 1.0 } else { 0.0 }
        } else {
            1.0 - t
        };
        let v = (v + 0.1 * morph * (3.0 * t * std::f32::consts::TAU).sin()).clamp(0.0, 1.0);
        points.push(pos2(r.left() + t * r.width(), y(v)));
    }
    let px = 1.0 / cx.m.ppp();
    filled_curve(ui, &points, r.bottom(), VIOLET.gamma_multiply(0.15), VIOLET, px);
    Vec::new()
}

fn osc1_wave(ui: &mut Ui, cx: &UiCtx, _id: Id, r: Rect, module: &mut ModuleInstance, _state: &mut PanelState, _ink: Color32) -> Vec<usize> {
    wave_draw(ui, cx, r, module, OSC_FRAME, OSC_MORPH_AMOUNT)
}

fn osc2_wave(ui: &mut Ui, cx: &UiCtx, _id: Id, r: Rect, module: &mut ModuleInstance, _state: &mut PanelState, _ink: Color32) -> Vec<usize> {
    wave_draw(ui, cx, r, module, OSC2_FRAME, OSC2_MORPH_AMOUNT)
}

fn osc3_wave(ui: &mut Ui, cx: &UiCtx, _id: Id, r: Rect, module: &mut ModuleInstance, _state: &mut PanelState, _ink: Color32) -> Vec<usize> {
    wave_draw(ui, cx, r, module, OSC3_FRAME, OSC3_MORPH_AMOUNT)
}

/// The amp envelope's curve with draggable breakpoints: the attack peak, the decay-to-sustain knee (its height is
/// the sustain, its x the decay) and the release end. Dragging a breakpoint writes the envelope's parameters.
fn env_grid(ui: &mut Ui, cx: &UiCtx, id: Id, r: Rect, module: &mut ModuleInstance, _state: &mut PanelState, _ink: Color32) -> Vec<usize> {
    let (a, d, s, rel) = (
        module.params[AMP_ATTACK],
        module.params[AMP_DECAY],
        module.params[AMP_SUSTAIN],
        module.params[AMP_RELEASE],
    );
    let x = |t: f32| r.left() + t * r.width();
    let y = |v: f32| r.bottom() - v * r.height();
    let ax = 0.15 + 0.1 * a;
    let dx = ax + 0.1 + 0.08 * d;
    let sx = dx + 0.42;
    let rx = (sx + 0.1 + 0.12 * rel).min(1.0);
    let handles = [pos2(x(ax), y(1.0)), pos2(x(dx), y(s)), pos2(x(rx), y(0.0))];
    let points = [pos2(x(0.0), y(0.0)), handles[0], handles[1], pos2(x(sx), y(s)), handles[2]];
    let px = 1.0 / cx.m.ppp();
    let mut changed = Vec::new();
    if let Some(pointer) = ui.interact(r, id.with("env grid"), Sense::drag()).interact_pointer_pos() {
        let px_pos = (pointer.x - r.left()) / r.width();
        let py_pos = (r.bottom() - pointer.y) / r.height();
        let mut nearest = None;
        for (i, handle) in handles.iter().enumerate() {
            let dist = ((handle.x - pointer.x) / r.width()).abs().max((handle.y - pointer.y) / r.height()).abs();
            if nearest.map_or(true, |(_, best)| dist < best) {
                nearest = Some((i, dist));
            }
        }
        if let Some((i, dist)) = nearest && dist < 0.18 {
            match i {
                // The attack peak: its x is the attack time.
                0 => {
                    let a = ((px_pos - 0.15) / 0.1).clamp(0.0, 1.0);
                    module.params[AMP_ATTACK] = a;
                    changed.push(AMP_ATTACK);
                }
                // The knee: its x is the decay time, its height the sustain.
                1 => {
                    let d = ((px_pos - ax - 0.1) / 0.08).clamp(0.0, 1.0);
                    let s = py_pos.clamp(0.0, 1.0);
                    module.params[AMP_DECAY] = d;
                    module.params[AMP_SUSTAIN] = s;
                    changed.push(AMP_DECAY);
                    changed.push(AMP_SUSTAIN);
                }
                // The release end: its x is the release time.
                _ => {
                    let rel = ((px_pos - sx - 0.1) / 0.12).clamp(0.0, 1.0);
                    module.params[AMP_RELEASE] = rel;
                    changed.push(AMP_RELEASE);
                }
            }
        }
    }
    filled_curve(ui, &points, r.bottom(), TEAL.gamma_multiply(0.18), TEAL, px);
    for handle in handles {
        ui.painter().circle_filled(handle, 5.0 * px * 2.0, TEAL);
    }
    changed
}

/// The first LFO's wave with a draggable surface: dragging left/right moves the rate, dragging up/down the amount.
fn lfo_grid(ui: &mut Ui, cx: &UiCtx, id: Id, r: Rect, module: &mut ModuleInstance, _state: &mut PanelState, _ink: Color32) -> Vec<usize> {
    let wave = (module.params[LFO_WAVE] * 5.0).round() as usize;
    let h = r.height();
    let y = |v: f32| r.bottom() - v * h;
    let n = 48;
    let mut points = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let v = match wave {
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
                let k = (t * 8.0).floor() as u32;
                ((k.wrapping_mul(2_654_435_761) >> 16) & 0xffff) as f32 / 65535.0
            }
        };
        points.push(pos2(r.left() + t * r.width(), y(v)));
    }
    let px = 1.0 / cx.m.ppp();
    let mut changed = Vec::new();
    let lfo_resp = ui.interact(r, id.with("lfo grid"), Sense::drag());
    if lfo_resp.dragged() {
        let delta = lfo_resp.drag_delta();
        if delta.x.abs() > delta.y.abs() {
            let rate = (module.params[LFO_RATE] - delta.x / (6.0 * r.width())).clamp(0.0, 1.0);
            module.params[LFO_RATE] = rate;
            changed.push(LFO_RATE);
        } else {
            let amount = (module.params[LFO_AMOUNT] + delta.y / (4.0 * r.height())).clamp(0.0, 1.0);
            module.params[LFO_AMOUNT] = amount;
            changed.push(LFO_AMOUNT);
        }
    }
    filled_curve(ui, &points, r.bottom(), TEAL.gamma_multiply(0.18), TEAL, px);
    changed
}

/// The filter's response curve: a low-pass slope for the two ladder styles, a notch for the notch styles, a peak
/// ring for the peak and a shelf for the shelving style, each with a resonance bump at the cutoff.
fn filter_curve(ui: &mut Ui, cx: &UiCtx, _id: Id, r: Rect, module: &mut ModuleInstance, _state: &mut PanelState, _ink: Color32) -> Vec<usize> {
    let (cut, res, style) = (module.params[FILTER_CUTOFF], module.params[FILTER_RESONANCE], module.params[FILTER_STYLE]);
    let top = r.top() + r.height() * 0.18;
    let bottom = r.bottom();
    let cut_x = r.left() + (0.12 + 0.72 * cut) * r.width();
    let s = (style * 5.0).round() as usize;
    let n = 40;
    let mut points = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let x = r.left() + (i as f32 / n as f32) * r.width();
        let y = match s {
            // The two low-pass slopes, the second steeper.
            0 | 1 => {
                let slope = if s == 0 { 0.6 } else { 1.1 };
                if x <= cut_x {
                    top
                } else {
                    top + (bottom - top) * ((x - cut_x) / (r.width() * slope)).min(1.0)
                }
            }
            // The notch styles dip at the cutoff; the resonance deepens the dip.
            2 | 3 => {
                let depth = 0.35 + 0.5 * res;
                top + (bottom - top) * (depth * (-((x - cut_x) / (r.width() * 0.08)).powi(2)).exp() + (1.0 - depth))
            }
            // The peak rings at the cutoff.
            4 => {
                let bump = 0.3 + 0.6 * res;
                top + (bottom - top) * (1.0 - bump * (-((x - cut_x) / (r.width() * 0.08)).powi(2)).exp())
            }
            // The shelf: flat either side of the cutoff.
            _ => {
                if x <= cut_x {
                    top
                } else {
                    top + (bottom - top) * 0.5
                }
            }
        };
        points.push(pos2(x, y));
    }
    let px = 1.0 / cx.m.ppp();
    let ink = GRAY.gamma_multiply(0.8);
    ui.painter().add(Shape::line(points, Stroke::new(px, ink)));
    Vec::new()
}

/// A knob that shows its modulation: [`vital_modulation`] adds the matrix's routes onto the drawn value, and a drag
/// moves the param itself, so the needle never fights the LFO or envelope.
fn vknob(id: u32, label: &'static str) -> Part {
    knob(id, label).mod_fn(vital_modulation)
}

/// When a morph mode menu moves, the amount knob takes the mode's resting spot — zero for the unipolar kinds, the
/// centre for the bipolar ones, as Vital's knobs do — so a fresh mode never starts morphing.
fn vital_hook(module: &mut ModuleInstance, _state: &mut PanelState, edited: &[u32]) -> Vec<usize> {
    let mut changed = Vec::new();
    for (menu_id, kind_param, amount_param) in [(4u32, 23usize, 24usize), (15, 53, 54), (26, 63, 64)] {
        if edited.contains(&menu_id) && module.params.len() > kind_param.max(amount_param) {
            let default = if morph_bipolar(morph_of(module.params[kind_param])) { 0.5 } else { 0.0 };
            if (module.params[amount_param] - default).abs() > 1e-6 {
                module.params[amount_param] = default;
                changed.push(amount_param);
            }
        }
    }
    changed
}

/// The morph amount's value text: the bipolar kinds show −100 % … +100 % around the centre, the rest 0…100 %.
fn morph_amt_text(params: &[f32], kind_param: usize, v: f32) -> String {
    if params.len() > kind_param && morph_bipolar(morph_of(params[kind_param])) {
        format!("{:+.0} %", (v - 0.5) * 200.0)
    } else {
        format!("{:.0} %", v * 100.0)
    }
}

fn morph_amt_1(params: &[f32], v: f32) -> String {
    morph_amt_text(params, OSC_MORPH, v)
}

fn morph_amt_2(params: &[f32], v: f32) -> String {
    morph_amt_text(params, OSC2_MORPH, v)
}

fn morph_amt_3(params: &[f32], v: f32) -> String {
    morph_amt_text(params, OSC3_MORPH, v)
}

/// The modulation a matrix route adds to `index` at `time`: every route onto the param's amount times its source's
/// current value — the LFOs sine at their rate (or beat division at the tempo), the envelopes a repeating
/// attack–decay–sustain–release cycle, the others nothing. The audio hears the same shape from the engine.
fn vital_modulation(params: &[f32], index: usize, time: f32, tempo: f64) -> f32 {
    let mut total = 0.0;
    for row in 0..MATRIX_ROWS {
        if destination_of(params[MATRIX_DEST[row]]) != index {
            continue;
        }
        let amount = params[MATRIX_AMOUNT[row]] * 2.0 - 1.0;
        if amount.abs() < 1e-6 {
            continue;
        }
        total += amount * source_preview(params, source_of(params[MATRIX_SOURCE[row]]), time, tempo);
    }
    total
}

/// A source's value at `time`, the same shape the engine's control-rate block reads.
fn source_preview(params: &[f32], source: ModSource, time: f32, tempo: f64) -> f32 {
    match source {
        ModSource::Lfo => lfo_preview(params[LFO_RATE], params[LFO_BEATS], time, tempo),
        ModSource::Lfo2 => lfo_preview(params[LFO2_RATE], params[LFO2_BEATS], time, tempo),
        ModSource::Lfo3 => lfo_preview(params[LFO3_RATE], params[LFO3_BEATS], time, tempo),
        ModSource::Lfo4 => lfo_preview(params[LFO4_RATE], params[LFO4_BEATS], time, tempo),
        ModSource::AmpEnvelope => env_preview(params, AMP_ATTACK, time),
        ModSource::FilterEnvelope => env_preview(params, FILTER_ATTACK, time),
        ModSource::Env3 => env_preview(params, ENV3_ATTACK, time),
        ModSource::Env4 => env_preview(params, ENV4_ATTACK, time),
        _ => 0.0,
    }
}

/// The LFO's value at `time`: a sine at the rate knob, or at the beat division at the song tempo.
fn lfo_preview(rate: f32, beats: f32, time: f32, tempo: f64) -> f32 {
    let frequency = if beats > 1e-3 {
        (tempo as f32 / 60.0) / lfo_beat_seconds(beats)
    } else {
        lfo_rate(rate)
    };
    (time * frequency * std::f32::consts::TAU).sin()
}

/// The envelope's value at `time`, as a repeating attack–decay–sustain–release cycle (`attack` the first of its
/// four params).
fn env_preview(params: &[f32], attack: usize, time: f32) -> f32 {
    let a = time_seconds(params[attack]);
    let d = time_seconds(params[attack + 1]);
    let s = params[attack + 2];
    let r = time_seconds(params[attack + 3]);
    let hold = 0.4;
    let cycle = a + d + hold + r;
    if cycle <= 1e-4 {
        return 0.0;
    }
    let t = time % cycle;
    if t < a {
        t / a.max(1e-4)
    } else if t < a + d {
        1.0 + (s - 1.0) * ((t - a) / d.max(1e-4))
    } else if t < a + d + hold {
        s
    } else {
        s * (1.0 - (t - a - d - hold) / r.max(1e-4))
    }
}

#[cfg(test)]
pub const REFERENCE: Reference = Reference {
    size: [14.0, 15.5],
    settings: &[],
    cases: &[
        Case {
            name: "OSC 1",
            tab: 0,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(2, Widget::Display, "", [0.0, 1.25, 14.0, 1.0]).h(Size::U(1.0)),
                row(3, Widget::Knob, "Frame", [0.0, 2.25, 3.5, 2.62]).p(1),
                row(4, Widget::MenuButton, "Morph", [3.5, 2.25, 3.5, 2.62]).p(23),
                row(5, Widget::Knob, "Morph Amt", [7.0, 2.25, 3.5, 2.62]).p(24).value("0 %"),
                row(6, Widget::Knob, "Level", [10.5, 2.25, 3.5, 2.62]).p(6),
                row(7, Widget::MenuButton, "Distort", [0.0, 4.87, 3.5, 2.62]).p(4),
                row(8, Widget::Knob, "Dist Amt", [3.5, 4.87, 3.5, 2.62]).p(5),
                row(9, Widget::Knob, "Unison", [7.0, 4.87, 3.5, 2.62]).p(2),
                row(10, Widget::Knob, "Detune", [10.5, 4.87, 3.5, 2.62]).p(3),
                row(11, Widget::Knob, "Detune Power", [0.0, 7.49, 7.0, 2.62]).p(36).w(Size::U(7.0)),
                row(12, Widget::MenuButton, "Stack", [7.0, 7.49, 7.0, 2.62]).p(37).w(Size::U(7.0)),
            ],
        },
        Case {
            name: "OSC 2",
            tab: 1,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(13, Widget::Display, "", [0.0, 1.25, 14.0, 1.0]).h(Size::U(1.0)),
                row(14, Widget::Knob, "Frame", [0.0, 2.25, 3.5, 2.62]).p(47),
                row(15, Widget::MenuButton, "Morph", [3.5, 2.25, 3.5, 2.62]).p(53),
                row(16, Widget::Knob, "Morph Amt", [7.0, 2.25, 3.5, 2.62]).p(54).value("0 %"),
                row(17, Widget::Knob, "Level", [10.5, 2.25, 3.5, 2.62]).p(52),
                row(18, Widget::MenuButton, "Distort", [0.0, 4.87, 3.5, 2.62]).p(50),
                row(19, Widget::Knob, "Dist Amt", [3.5, 4.87, 3.5, 2.62]).p(51),
                row(20, Widget::Knob, "Unison", [7.0, 4.87, 3.5, 2.62]).p(48),
                row(21, Widget::Knob, "Detune", [10.5, 4.87, 3.5, 2.62]).p(49),
                row(22, Widget::Knob, "Detune Power", [0.0, 7.49, 7.0, 2.62]).p(55).w(Size::U(7.0)),
                row(23, Widget::MenuButton, "Stack", [7.0, 7.49, 7.0, 2.62]).p(56).w(Size::U(7.0)),
            ],
        },
        Case {
            name: "OSC 3",
            tab: 2,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(24, Widget::Display, "", [0.0, 1.25, 14.0, 1.0]).h(Size::U(1.0)),
                row(25, Widget::Knob, "Frame", [0.0, 2.25, 3.5, 2.62]).p(57),
                row(26, Widget::MenuButton, "Morph", [3.5, 2.25, 3.5, 2.62]).p(63),
                row(27, Widget::Knob, "Morph Amt", [7.0, 2.25, 3.5, 2.62]).p(64).value("0 %"),
                row(28, Widget::Knob, "Level", [10.5, 2.25, 3.5, 2.62]).p(62),
                row(29, Widget::MenuButton, "Distort", [0.0, 4.87, 3.5, 2.62]).p(60),
                row(30, Widget::Knob, "Dist Amt", [3.5, 4.87, 3.5, 2.62]).p(61),
                row(31, Widget::Knob, "Unison", [7.0, 4.87, 3.5, 2.62]).p(58),
                row(32, Widget::Knob, "Detune", [10.5, 4.87, 3.5, 2.62]).p(59),
                row(33, Widget::Knob, "Detune Power", [0.0, 7.49, 7.0, 2.62]).p(65).w(Size::U(7.0)),
                row(34, Widget::MenuButton, "Stack", [7.0, 7.49, 7.0, 2.62]).p(66).w(Size::U(7.0)),
            ],
        },
        Case {
            name: "FILTER",
            tab: 3,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(35, Widget::Display, "", [0.0, 1.25, 14.0, 1.0]).h(Size::U(1.0)),
                row(36, Widget::MenuButton, "Model", [0.0, 2.25, 4.66, 2.62]).p(34),
                row(37, Widget::MenuButton, "Style", [4.66, 2.25, 4.67, 2.62]).p(10),
                row(38, Widget::Knob, "Env Amt", [9.33, 2.25, 4.67, 2.62]).p(11),
                row(39, Widget::Knob, "Cut", [0.0, 4.87, 3.5, 2.62]).p(7),
                row(40, Widget::Knob, "Res", [3.5, 4.87, 3.5, 2.62]).p(8),
                row(41, Widget::Knob, "Mix", [7.0, 4.87, 3.5, 2.62]).p(9),
                row(42, Widget::Knob, "Key Trk", [10.5, 4.87, 3.5, 2.62]).p(44),
            ],
        },
        Case {
            name: "ENV",
            tab: 4,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(43, Widget::Display, "", [0.0, 1.25, 14.0, 1.0]).h(Size::U(1.0)),
                row(44, Widget::Text, "Amp", [0.0, 2.25, 1.2, 2.62]).w(Size::U(1.2)),
                row(45, Widget::Knob, "A", [1.2, 2.25, 3.2, 2.62]).p(12),
                row(46, Widget::Knob, "D", [4.4, 2.25, 3.2, 2.62]).p(13),
                row(47, Widget::Knob, "S", [7.6, 2.25, 3.2, 2.62]).p(14),
                row(48, Widget::Knob, "R", [10.8, 2.25, 3.2, 2.62]).p(15),
                row(49, Widget::Text, "Flt", [0.0, 4.87, 1.2, 2.62]).w(Size::U(1.2)),
                row(50, Widget::Knob, "A", [1.2, 4.87, 3.2, 2.62]).p(16),
                row(51, Widget::Knob, "D", [4.4, 4.87, 3.2, 2.62]).p(17),
                row(52, Widget::Knob, "S", [7.6, 4.87, 3.2, 2.62]).p(18),
                row(53, Widget::Knob, "R", [10.8, 4.87, 3.2, 2.62]).p(19),
                row(54, Widget::Text, "Env 3", [0.0, 7.49, 1.2, 2.62]).w(Size::U(1.2)),
                row(55, Widget::Knob, "A", [1.2, 7.49, 3.2, 2.62]).p(82),
                row(56, Widget::Knob, "D", [4.4, 7.49, 3.2, 2.62]).p(83),
                row(57, Widget::Knob, "S", [7.6, 7.49, 3.2, 2.62]).p(84),
                row(58, Widget::Knob, "R", [10.8, 7.49, 3.2, 2.62]).p(85),
                row(59, Widget::Text, "Env 4", [0.0, 10.11, 1.2, 2.62]).w(Size::U(1.2)),
                row(60, Widget::Knob, "A", [1.2, 10.11, 3.2, 2.62]).p(86),
                row(61, Widget::Knob, "D", [4.4, 10.11, 3.2, 2.62]).p(87),
                row(62, Widget::Knob, "S", [7.6, 10.11, 3.2, 2.62]).p(88),
                row(63, Widget::Knob, "R", [10.8, 10.11, 3.2, 2.62]).p(89),
            ],
        },
        Case {
            name: "LFO",
            tab: 5,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(64, Widget::Display, "", [0.0, 1.25, 14.0, 1.0]).h(Size::U(1.0)),
                row(65, Widget::Text, "LFO 1", [0.0, 2.25, 1.2, 2.62]).w(Size::U(1.2)),
                row(66, Widget::MenuButton, "Wave", [1.2, 2.25, 4.26, 2.62]).p(35),
                row(67, Widget::Knob, "Rate", [5.46, 2.25, 4.27, 2.62]).p(20),
                row(68, Widget::MenuButton, "Beats", [9.73, 2.25, 4.27, 2.62]).p(99),
                row(69, Widget::Knob, "Amt", [0.0, 4.87, 3.5, 2.62]).p(21),
                row(70, Widget::Knob, "Fade", [3.5, 4.87, 3.5, 2.62]).p(22),
                row(71, Widget::MenuButton, "Mode", [7.0, 4.87, 3.5, 2.62]).p(43),
                row(72, Widget::Toggle, "Audio", [10.5, 4.87, 3.5, 2.62]).p(46),
                row(73, Widget::Text, "LFO 2", [0.0, 7.49, 1.2, 2.62]).w(Size::U(1.2)),
                row(74, Widget::MenuButton, "Wave", [1.2, 7.49, 4.26, 2.62]).p(90),
                row(75, Widget::Knob, "Rate", [5.46, 7.49, 4.27, 2.62]).p(91),
                row(76, Widget::MenuButton, "Beats", [9.73, 7.49, 4.27, 2.62]).p(92),
                row(77, Widget::Text, "LFO 3", [0.0, 10.11, 1.2, 2.62]).w(Size::U(1.2)),
                row(78, Widget::MenuButton, "Wave", [1.2, 10.11, 4.26, 2.62]).p(93),
                row(79, Widget::Knob, "Rate", [5.46, 10.11, 4.27, 2.62]).p(94),
                row(80, Widget::MenuButton, "Beats", [9.73, 10.11, 4.27, 2.62]).p(95),
                row(81, Widget::Text, "LFO 4", [0.0, 12.73, 1.2, 2.62]).w(Size::U(1.2)),
                row(82, Widget::MenuButton, "Wave", [1.2, 12.73, 4.26, 2.62]).p(96),
                row(83, Widget::Knob, "Rate", [5.46, 12.73, 4.27, 2.62]).p(97),
                row(84, Widget::MenuButton, "Beats", [9.73, 12.73, 4.27, 2.62]).p(98),
            ],
        },
        Case {
            name: "VOICE",
            tab: 6,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(85, Widget::Knob, "Bend", [0.0, 1.25, 4.66, 2.62]).p(39),
                row(86, Widget::Knob, "Portamento", [4.66, 1.25, 4.67, 2.62]).p(38),
                row(87, Widget::Knob, "Transpose", [9.33, 1.25, 4.67, 2.62]).p(40),
                row(88, Widget::Knob, "FM", [0.0, 3.87, 4.66, 2.62]).p(41),
                row(89, Widget::Knob, "RM", [4.66, 3.87, 4.67, 2.62]).p(42),
                row(90, Widget::Knob, "FM Ratio", [9.33, 3.87, 4.67, 2.62]).p(45),
            ],
        },
        Case {
            name: "MATRIX",
            tab: 7,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(91, Widget::Text, "1", [0.0, 1.25, 0.8, 2.62]).w(Size::U(0.8)),
                row(92, Widget::MenuButton, "Source", [0.8, 1.25, 2.0, 2.62]).p(25).w(Size::U(2.0)),
                row(93, Widget::MenuButton, "Dest", [2.8, 1.25, 2.0, 2.62]).p(26).w(Size::U(2.0)),
                row(94, Widget::Knob, "Amount", [4.8, 1.25, 2.2, 2.62]).p(27).w(Size::U(2.2)),
                row(95, Widget::Text, "5", [7.0, 1.25, 0.8, 2.62]).w(Size::U(0.8)),
                row(96, Widget::MenuButton, "Source", [7.8, 1.25, 2.0, 2.62]).p(70).w(Size::U(2.0)),
                row(97, Widget::MenuButton, "Dest", [9.8, 1.25, 2.0, 2.62]).p(71).w(Size::U(2.0)),
                row(98, Widget::Knob, "Amount", [11.8, 1.25, 2.2, 2.62]).p(72).w(Size::U(2.2)),
                row(99, Widget::Text, "2", [0.0, 3.87, 0.8, 2.62]).w(Size::U(0.8)),
                row(100, Widget::MenuButton, "Source", [0.8, 3.87, 2.0, 2.62]).p(28).w(Size::U(2.0)),
                row(101, Widget::MenuButton, "Dest", [2.8, 3.87, 2.0, 2.62]).p(29).w(Size::U(2.0)),
                row(102, Widget::Knob, "Amount", [4.8, 3.87, 2.2, 2.62]).p(30).w(Size::U(2.2)),
                row(103, Widget::Text, "6", [7.0, 3.87, 0.8, 2.62]).w(Size::U(0.8)),
                row(104, Widget::MenuButton, "Source", [7.8, 3.87, 2.0, 2.62]).p(73).w(Size::U(2.0)),
                row(105, Widget::MenuButton, "Dest", [9.8, 3.87, 2.0, 2.62]).p(74).w(Size::U(2.0)),
                row(106, Widget::Knob, "Amount", [11.8, 3.87, 2.2, 2.62]).p(75).w(Size::U(2.2)),
                row(107, Widget::Text, "3", [0.0, 6.49, 0.8, 2.62]).w(Size::U(0.8)),
                row(108, Widget::MenuButton, "Source", [0.8, 6.49, 2.0, 2.62]).p(31).w(Size::U(2.0)),
                row(109, Widget::MenuButton, "Dest", [2.8, 6.49, 2.0, 2.62]).p(32).w(Size::U(2.0)),
                row(110, Widget::Knob, "Amount", [4.8, 6.49, 2.2, 2.62]).p(33).w(Size::U(2.2)),
                row(111, Widget::Text, "7", [7.0, 6.49, 0.8, 2.62]).w(Size::U(0.8)),
                row(112, Widget::MenuButton, "Source", [7.8, 6.49, 2.0, 2.62]).p(76).w(Size::U(2.0)),
                row(113, Widget::MenuButton, "Dest", [9.8, 6.49, 2.0, 2.62]).p(77).w(Size::U(2.0)),
                row(114, Widget::Knob, "Amount", [11.8, 6.49, 2.2, 2.62]).p(78).w(Size::U(2.2)),
                row(115, Widget::Text, "4", [0.0, 9.11, 0.8, 2.62]).w(Size::U(0.8)),
                row(116, Widget::MenuButton, "Source", [0.8, 9.11, 2.0, 2.62]).p(67).w(Size::U(2.0)),
                row(117, Widget::MenuButton, "Dest", [2.8, 9.11, 2.0, 2.62]).p(68).w(Size::U(2.0)),
                row(118, Widget::Knob, "Amount", [4.8, 9.11, 2.2, 2.62]).p(69).w(Size::U(2.2)),
                row(119, Widget::Text, "8", [7.0, 9.11, 0.8, 2.62]).w(Size::U(0.8)),
                row(120, Widget::MenuButton, "Source", [7.8, 9.11, 2.0, 2.62]).p(79).w(Size::U(2.0)),
                row(121, Widget::MenuButton, "Dest", [9.8, 9.11, 2.0, 2.62]).p(80).w(Size::U(2.0)),
                row(122, Widget::Knob, "Amount", [11.8, 9.11, 2.2, 2.62]).p(81).w(Size::U(2.2)),
            ],
        },
    ],
};
