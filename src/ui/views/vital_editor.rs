//! The full-screen Vital editor: the ported synth's own window, laid out after `synth_interface.svg` — a top bar, a
//! left macro strip, the oscillator and filter panels, the envelope and LFO panels with their preview curves, the
//! voice row and a playable keyboard. Every control reads and writes the module's 47 parameters and the keyboard
//! plays the instrument, so it is the rack card's panel blown up to a whole screen.

use eframe::egui::{self, Area, Color32, Id, LayerId, Order, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};

use flm_audio::vital_synth as v;

use crate::icons::{IconId, draw_icon};
use crate::ui::anim;
use crate::ui::buttons::filled_circle_button;
use super::{AppCtx, Nav};
use flm_audio::device::AudioCommand;

/// The palette of `synth_interface.svg`.
const BG: Color32 = Color32::from_rgb(0x17, 0x1b, 0x20);
const TOP: Color32 = Color32::from_rgb(0x22, 0x26, 0x2b);
const PANEL: Color32 = Color32::from_rgb(0x26, 0x2b, 0x31);
const WELL: Color32 = Color32::from_rgb(0x1f, 0x23, 0x28);
const SCREEN: Color32 = Color32::from_rgb(0x17, 0x1c, 0x20);
const TEXT: Color32 = Color32::from_rgb(0xd3, 0xd6, 0xd6);
const DIM: Color32 = Color32::from_rgb(0x8c, 0x92, 0x98);
const VIOLET: Color32 = Color32::from_rgb(0x8f, 0x6b, 0xe8);
const TEAL: Color32 = Color32::from_rgb(0x35, 0xd8, 0xc4);

/// What the four macro knobs drive until the engine has real macros: the three matrix amounts and the LFO amount.
const MACRO_TARGETS: [usize; 4] = [v::MATRIX_AMOUNT[0], v::MATRIX_AMOUNT[1], v::MATRIX_AMOUNT[2], v::LFO_AMOUNT];
const MACRO_LABELS: [&str; 4] = ["MACRO 1", "MACRO 2", "MACRO 3", "MACRO 4"];

#[derive(Default)]
pub struct State {
    /// The top bar's page: 0 VOICE, 1 EFFECTS, 2 MATRIX, 3 ADVANCED.
    tab: usize,
    held: Vec<u8>,
}

/// Shows the full-screen editor of the Vital module `module` on `channel`. `Nav::Close` once it closes, or once the
/// module is gone.
pub fn show(
    state: &mut State,
    ui: &egui::Ui,
    app: &mut AppCtx,
    channel: usize,
    module: i32,
) -> Option<Nav> {
    let gone = !app
        .song
        .channels
        .get(channel)
        .is_some_and(|c| c.rack.get(module).is_some_and(|m| m.type_id == 1010));
    if gone {
        return Some(Nav::Close);
    }
    let ctx = ui.ctx().clone();
    if crate::ui::close_pressed(&ctx) {
        return Some(Nav::Close);
    }
    let m = app.cx.m;
    let screen = app.regions.screen;
    let id = Id::new("vital full screen");
    crate::ui::backdrop(&ctx, id);
    let dim = ctx.layer_painter(LayerId::new(Order::Middle, id.with("backdrop")));
    dim.rect_filled(screen, 0.0, anim::dim(BG, anim::DIM_ALPHA));

    let rect = fit(screen);
    let mut close = false;

    Area::new(id)
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .constrain(false)
        .fade_in(false)
        .show(&ctx, |ui| {
            ui.allocate_exact_size(screen.size(), Sense::hover());
            ui.painter().rect_filled(rect, 6.0, BG);
            ui.painter().rect_stroke(rect, 6.0, stroke(1.0, Color32::from_rgb(0x45, 0x4a, 0x51)), egui::StrokeKind::Inside);

            // Top bar and the columns below it.
            let bar = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 0.055 * rect.height()));
            ui.painter().rect_filled(bar, 0.0, TOP);
            draw_top(ui, bar, state);
            let body = Rect::from_min_max(pos2(rect.left(), bar.bottom()), rect.max);

            let strip_w = 0.055 * rect.width();
            let strip = Rect::from_min_max(body.min, pos2(body.left() + strip_w, body.bottom()));
            ui.painter().rect_filled(strip, 0.0, WELL);

            let split = strip.right() + 0.59 * (rect.right() - strip.right());
            let main = Rect::from_min_max(pos2(strip.right(), body.top()), pos2(split, body.bottom()));
            let right = Rect::from_min_max(pos2(split, body.top()), body.max);
            let mh = main.height();
            let osc1 = Rect::from_min_max(main.min, pos2(main.right(), main.top() + 0.22 * mh));
            let osc2 = Rect::from_min_max(pos2(main.left(), main.top() + 0.23 * mh), pos2(main.right(), main.top() + 0.45 * mh));
            let osc3 = Rect::from_min_max(pos2(main.left(), main.top() + 0.46 * mh), pos2(main.right(), main.top() + 0.68 * mh));
            let filter = Rect::from_min_max(pos2(main.left(), main.top() + 0.69 * mh), main.max);

            // The module's params, edited in place; the edits are sent to the audio thread after the borrow ends.
            let mut changed: Vec<(usize, f32)> = Vec::new();
            {
                let Some(module_ref) = app
                    .song
                    .channels
                    .get_mut(channel)
                    .and_then(|c| c.rack.get_mut(module))
                else {
                    return;
                };
                let params = &mut module_ref.params;
                draw_macros(ui, strip, params, &mut changed);
                match state.tab {
                    2 => draw_matrix_full(ui, main, params, &mut changed),
                    0 => {
                        draw_osc(ui, osc1, 0, params, &mut changed);
                        draw_osc(ui, osc2, 1, params, &mut changed);
                        draw_osc(ui, osc3, 2, params, &mut changed);
                        draw_filter(ui, filter, params, &mut changed);
                        draw_env(ui, right, params, &mut changed);
                        draw_lfo(ui, right, params, &mut changed);
                        draw_voice(ui, right, params, &mut changed);
                    }
                    _ => draw_placeholder(ui, main, state.tab),
                }
            }
            for (index, value) in changed {
                app.audio.send(AudioCommand::SetParam {
                    channel,
                    instance_id: module,
                    index: index as i32,
                    value,
                });
            }

            if state.tab == 0 {
                let kb = Rect::from_min_max(pos2(strip.right(), right.bottom() - 0.06 * rect.height()), pos2(rect.right(), right.bottom()));
                draw_keyboard(ui, kb, state, channel, app);
            }

            let disc = Rect::from_center_size(
                pos2(rect.right() - 0.03 * rect.width(), rect.top() + 0.03 * rect.height()),
                Vec2::splat(0.03 * rect.width()),
            );
            if filled_circle_button(ui, id.with("close"), disc.center(), disc.width(), BG).clicked() {
                close = true;
            }
            draw_icon(ui.painter(), disc, IconId::Close, TEXT, 0.7, m);
        });

    close.then_some(Nav::Close)
}

/// A stroke from a width and colour (the explicit `f32` keeps egui's `impl Into<f32>` from widening the literal).
fn stroke(w: f32, c: Color32) -> Stroke {
    Stroke::new(w, c)
}

/// Letterboxes the screen to the editor's aspect.
fn fit(screen: Rect) -> Rect {
    let aspect = 1482.0 / 868.0;
    let mut w = screen.width();
    let mut h = w / aspect;
    if h > screen.height() {
        h = screen.height();
        w = h * aspect;
    }
    Rect::from_center_size(screen.center(), vec2(w, h))
}

/// The top bar: the VITAL mark, the page tabs and the preset name.
fn draw_top(ui: &egui::Ui, bar: Rect, state: &mut State) {
    let p = ui.painter();
    let h = bar.height();
    let cx = bar.center().y;
    let logo = Rect::from_center_size(pos2(bar.left() + 0.04 * bar.width(), cx), vec2(0.05 * bar.width(), 0.7 * h));
    p.rect_filled(logo, 4.0, VIOLET);
    p.text(logo.center(), egui::Align2::CENTER_CENTER, "VITAL", egui::FontId::proportional(0.35 * h), Color32::BLACK);
    let tabs = ["VOICE", "EFFECTS", "MATRIX", "ADVANCED"];
    let mut x = logo.right() + 0.04 * bar.width();
    for (i, name) in tabs.iter().enumerate() {
        let font = egui::FontId::proportional(0.34 * h);
        let galley = p.layout_no_wrap((*name).to_string(), font.clone(), TEXT);
        let w = galley.size().x;
        let tab = Rect::from_min_size(pos2(x, bar.top()), vec2(w + 0.03 * bar.width(), bar.height()));
        let resp = ui.interact(tab, ui.id().with(("vital tab", i)), Sense::click());
        if resp.clicked() {
            state.tab = i;
        }
        let col = if i == state.tab { VIOLET } else { DIM };
        let galley = p.layout_no_wrap((*name).to_string(), font, col);
        p.galley(pos2(x, cx - galley.size().y * 0.5), galley, col);
        if i == state.tab {
            p.line_segment([pos2(x, bar.bottom() - 2.0), pos2(x + w, bar.bottom() - 2.0)], stroke(2.0, VIOLET));
        }
        x += w + 0.03 * bar.width();
    }
    let preset = Rect::from_center_size(pos2(bar.center().x, cx), vec2(0.3 * bar.width(), 0.7 * h));
    p.rect_filled(preset, 4.0, WELL);
    p.rect_stroke(preset, 4.0, stroke(1.0, Color32::from_rgb(0x39, 0x3e, 0x44)), egui::StrokeKind::Inside);
    p.text(preset.center(), egui::Align2::CENTER_CENTER, "Init Preset", egui::FontId::proportional(0.34 * h), TEXT);
}

/// The four macro knobs and the pitch/mod wheels: drawn as the SVG shows them. They have no engine counterpart yet, so
/// they are visual only.
/// The four macro knobs and the pitch/mod wheels. The macros drive the matrix amounts and the LFO amount for now.
fn draw_macros(ui: &egui::Ui, strip: Rect, params: &mut Vec<f32>, changed: &mut Vec<(usize, f32)>) {
    let p = ui.painter();
    let n = 4.0;
    let gap = 0.02 * strip.height();
    let cell = (strip.height() - gap * (n + 1.0)) / n;
    for i in 0..4usize {
        let r = Rect::from_min_max(
            pos2(strip.left() + 0.1 * strip.width(), strip.top() + gap + (i as f32) * (cell + gap)),
            pos2(strip.right() - 0.1 * strip.width(), strip.top() + gap + (i as f32) * (cell + gap) + cell),
        );
        p.rect_filled(r, 6.0, PANEL);
        p.rect_stroke(r, 6.0, stroke(1.0, Color32::from_rgb(0x3d, 0x42, 0x48)), egui::StrokeKind::Inside);
        set_knob(ui, r, params, MACRO_TARGETS[i], MACRO_LABELS[i], "macro", changed);
    }
}

/// The oscillator panel: a wave preview and the wavetable, morph, distortion and unison rows.
/// One oscillator panel: a wave preview and the wavetable, morph, distortion and unison rows, all reading the
/// oscillator's own parameters.
fn draw_osc(ui: &egui::Ui, rect: Rect, osc: usize, params: &mut Vec<f32>, changed: &mut Vec<(usize, f32)>) {
    let p = ui.painter();
    p.rect_filled(rect, 8.0, PANEL);
    p.rect_stroke(rect, 8.0, stroke(1.0, Color32::from_rgb(0x41, 0x46, 0x4c)), egui::StrokeKind::Inside);
    let title = ["OSC 1", "OSC 2", "OSC 3"][osc];
    p.text(pos2(rect.left() + 0.02 * rect.width(), rect.top() + 0.05 * rect.height()), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(0.16 * rect.height()), TEXT);

    let wave = Rect::from_min_max(
        pos2(rect.left() + 0.06 * rect.width(), rect.top() + 0.2 * rect.height()),
        pos2(rect.left() + 0.5 * rect.width(), rect.bottom() - 0.12 * rect.height()),
    );
    p.rect_filled(wave, 6.0, SCREEN);
    p.rect_stroke(wave, 6.0, stroke(1.0, Color32::from_rgb(0x37, 0x3c, 0x42)), egui::StrokeKind::Inside);
    p.add(egui::Shape::line(wave_points(wave, params[v::OSC_PARAM[osc][v::O_FRAME]], params[v::OSC_PARAM[osc][v::O_MORPH_AMOUNT]]), stroke(2.0, VIOLET)));

    let rows = [
        &[(v::O_FRAME, "Frame"), (v::O_MORPH, "Morph"), (v::O_MORPH_AMOUNT, "Morph Amt"), (v::O_LEVEL, "Level")][..],
        &[(v::O_DISTORTION, "Distort"), (v::O_DISTORTION_AMOUNT, "Dist Amt"), (v::O_UNISON, "Unison"), (v::O_DETUNE, "Detune")][..],
        &[(v::O_DETUNE_POWER, "Detune Power"), (v::O_STACK, "Stack")][..],
    ];
    let mut y = rect.top() + 0.22 * rect.height();
    let row_h = 0.24 * rect.height();
    for row in rows {
        let n = row.len() as f32;
        let x0 = rect.left() + 0.54 * rect.width();
        let w = (rect.right() - x0 - 0.04 * rect.width()) / n;
        for (j, (sub, label)) in row.iter().enumerate() {
            let index = v::OSC_PARAM[osc][*sub];
            let r = Rect::from_min_max(pos2(x0 + j as f32 * w, y), pos2(x0 + (j as f32 + 1.0) * w, y + row_h));
            set_knob(ui, r, params, index, label, ["osc 1", "osc 2", "osc 3"][osc], changed);
        }
        y += row_h;
    }
}

/// The filter panel: a response curve and the model, style, cutoff, resonance, mix, key-track row.
fn draw_filter(ui: &egui::Ui, rect: Rect, params: &mut Vec<f32>, changed: &mut Vec<(usize, f32)>) {
    let p = ui.painter();
    let panel = rect;
    p.rect_filled(panel, 8.0, PANEL);
    p.rect_stroke(panel, 8.0, stroke(1.0, Color32::from_rgb(0x41, 0x46, 0x4c)), egui::StrokeKind::Inside);
    p.text(pos2(panel.left() + 0.02 * panel.width(), panel.top() + 0.07 * panel.height()), egui::Align2::LEFT_CENTER, "FILTER", egui::FontId::proportional(0.16 * panel.height()), TEXT);

    let curve = Rect::from_min_max(
        pos2(panel.left() + 0.04 * panel.width(), panel.top() + 0.2 * panel.height()),
        pos2(panel.left() + 0.62 * panel.width(), panel.bottom() - 0.1 * panel.height()),
    );
    p.rect_filled(curve, 6.0, SCREEN);
    p.add(egui::Shape::line(filter_points(curve, params[v::FILTER_CUTOFF], params[v::FILTER_RESONANCE]), stroke(2.0, Color32::from_rgb(0x56, 0x7a, 0x82))));

    let rows = [
        &[(v::FILTER_MODEL, "Model"), (v::FILTER_STYLE, "Style"), (v::FILTER_ENV_AMOUNT, "Env Amt")][..],
        &[(v::FILTER_CUTOFF, "Cut"), (v::FILTER_RESONANCE, "Res"), (v::FILTER_BLEND, "Mix"), (v::KEYTRACK, "Key Trk")][..],
    ];
    let mut y = panel.top() + 0.18 * panel.height();
    let row_h = 0.36 * panel.height();
    for row in rows {
        let n = row.len() as f32;
        let x0 = panel.left() + 0.66 * panel.width();
        let w = (panel.right() - x0 - 0.04 * panel.width()) / n;
        for (j, (index, label)) in row.iter().enumerate() {
            let r = Rect::from_min_max(pos2(x0 + j as f32 * w, y), pos2(x0 + (j as f32 + 1.0) * w, y + row_h));
            set_knob(ui, r, params, *index, label, "filter", changed);
        }
        y += row_h;
    }
}

/// The envelope panel: the amp envelope curve and its ADSR, then the filter envelope's.
fn draw_env(ui: &egui::Ui, right: Rect, params: &mut Vec<f32>, changed: &mut Vec<(usize, f32)>) {
    let p = ui.painter();
    let panel = Rect::from_min_max(right.min, pos2(right.right(), right.top() + 0.24 * right.height()));
    p.rect_filled(panel, 8.0, PANEL);
    p.rect_stroke(panel, 8.0, stroke(1.0, Color32::from_rgb(0x41, 0x46, 0x4c)), egui::StrokeKind::Inside);
    p.text(pos2(panel.left() + 0.02 * panel.width(), panel.top() + 0.06 * panel.height()), egui::Align2::LEFT_CENTER, "ENV", egui::FontId::proportional(0.16 * panel.height()), TEXT);

    let curve = Rect::from_min_max(
        pos2(panel.left() + 0.04 * panel.width(), panel.top() + 0.14 * panel.height()),
        pos2(panel.left() + 0.6 * panel.width(), panel.top() + 0.55 * panel.height()),
    );
    p.rect_filled(curve, 6.0, SCREEN);
    p.add(egui::Shape::line(env_points(curve, params[v::AMP_ATTACK], params[v::AMP_DECAY], params[v::AMP_SUSTAIN], params[v::AMP_RELEASE]), stroke(2.0, TEAL)));

    let r1 = Rect::from_min_max(pos2(panel.left() + 0.64 * panel.width(), panel.top() + 0.1 * panel.height()), pos2(panel.right() - 0.03 * panel.width(), panel.top() + 0.5 * panel.height()));
    for (j, (index, label)) in [(v::AMP_ATTACK, "A"), (v::AMP_DECAY, "D"), (v::AMP_SUSTAIN, "S"), (v::AMP_RELEASE, "R")].iter().enumerate() {
        let cell = Rect::from_min_max(pos2(r1.left() + j as f32 * r1.width() / 4.0, r1.top()), pos2(r1.left() + (j as f32 + 1.0) * r1.width() / 4.0, r1.bottom()));
        set_knob(ui, cell, params, *index, label, "env", changed);
    }
    let r2 = Rect::from_min_max(pos2(panel.left() + 0.64 * panel.width(), panel.top() + 0.52 * panel.height()), pos2(panel.right() - 0.03 * panel.width(), panel.top() + 0.92 * panel.height()));
    for (j, (index, label)) in [(v::FILTER_ATTACK, "A"), (v::FILTER_DECAY, "D"), (v::FILTER_SUSTAIN, "S"), (v::FILTER_RELEASE, "R")].iter().enumerate() {
        let cell = Rect::from_min_max(pos2(r2.left() + j as f32 * r2.width() / 4.0, r2.top()), pos2(r2.left() + (j as f32 + 1.0) * r2.width() / 4.0, r2.bottom()));
        set_knob(ui, cell, params, *index, label, "env", changed);
    }
}

/// The LFO panel: a waveform preview and its rate/amount/fade/wave, sync and audio-rate rows.
fn draw_lfo(ui: &egui::Ui, right: Rect, params: &mut Vec<f32>, changed: &mut Vec<(usize, f32)>) {
    let p = ui.painter();
    let panel = Rect::from_min_max(pos2(right.left(), right.top() + 0.26 * right.height()), pos2(right.right(), right.top() + 0.50 * right.height()));
    p.rect_filled(panel, 8.0, PANEL);
    p.rect_stroke(panel, 8.0, stroke(1.0, Color32::from_rgb(0x41, 0x46, 0x4c)), egui::StrokeKind::Inside);
    p.text(pos2(panel.left() + 0.02 * panel.width(), panel.top() + 0.06 * panel.height()), egui::Align2::LEFT_CENTER, "LFO", egui::FontId::proportional(0.16 * panel.height()), TEXT);

    let wave = Rect::from_min_max(
        pos2(panel.left() + 0.04 * panel.width(), panel.top() + 0.16 * panel.height()),
        pos2(panel.left() + 0.6 * panel.width(), panel.top() + 0.6 * panel.height()),
    );
    p.rect_filled(wave, 6.0, SCREEN);
    p.add(egui::Shape::line(lfo_points(wave, params[v::LFO_WAVE]), stroke(2.0, TEAL)));

    let rows = [
        &[(v::LFO_RATE, "Freq"), (v::LFO_AMOUNT, "Amt"), (v::LFO_FADE, "Fade"), (v::LFO_WAVE, "Wave")][..],
        &[(v::LFO_SYNC, "Mode"), (v::LFO_AUDIO_RATE, "Audio")][..],
    ];
    let mut y = panel.top() + 0.12 * panel.height();
    let row_h = 0.4 * panel.height();
    for row in rows {
        let n = row.len() as f32;
        let x0 = panel.left() + 0.64 * panel.width();
        let w = (panel.right() - x0 - 0.03 * panel.width()) / n;
        for (j, (index, label)) in row.iter().enumerate() {
            let r = Rect::from_min_max(pos2(x0 + j as f32 * w, y), pos2(x0 + (j as f32 + 1.0) * w, y + row_h));
            set_knob(ui, r, params, *index, label, "lfo", changed);
        }
        y += row_h;
    }
}

/// The voice row: bend, glide, transpose and the FM/RM amounts.
fn draw_voice(ui: &egui::Ui, right: Rect, params: &mut Vec<f32>, changed: &mut Vec<(usize, f32)>) {
    let p = ui.painter();
    let panel = Rect::from_min_max(pos2(right.left(), right.top() + 0.52 * right.height()), pos2(right.right(), right.top() + 0.66 * right.height()));
    p.rect_filled(panel, 8.0, PANEL);
    p.rect_stroke(panel, 8.0, stroke(1.0, Color32::from_rgb(0x41, 0x46, 0x4c)), egui::StrokeKind::Inside);
    p.text(pos2(panel.left() + 0.02 * panel.width(), panel.top() + 0.06 * panel.height()), egui::Align2::LEFT_CENTER, "VOICE", egui::FontId::proportional(0.16 * panel.height()), TEXT);
    let rows = [
        &[(v::PITCH_BEND, "Bend"), (v::PORTAMENTO, "Glide"), (v::TRANSPOSE, "Transpose")][..],
        &[(v::FM_AMOUNT, "FM"), (v::RM_AMOUNT, "RM"), (v::FM_RATIO, "FM Ratio")][..],
    ];
    let mut y = panel.top() + 0.2 * panel.height();
    let row_h = 0.34 * panel.height();
    for row in rows {
        let n = row.len() as f32;
        let x0 = panel.left() + 0.04 * panel.width();
        let w = (panel.right() - x0 - 0.04 * panel.width()) / n;
        for (j, (index, label)) in row.iter().enumerate() {
            let r = Rect::from_min_max(pos2(x0 + j as f32 * w, y), pos2(x0 + (j as f32 + 1.0) * w, y + row_h));
            set_knob(ui, r, params, *index, label, "voice", changed);
        }
        y += row_h;
    }
}

/// The modulation matrix: three rows of a source menu, a destination menu and an amount.
/// The modulation matrix, drawn full width on the MATRIX page: three rows of a source menu, a destination menu and an
/// amount, under column headers.
fn draw_matrix_full(ui: &egui::Ui, main: Rect, params: &mut Vec<f32>, changed: &mut Vec<(usize, f32)>) {
    let p = ui.painter();
    p.rect_filled(main, 8.0, PANEL);
    p.rect_stroke(main, 8.0, stroke(1.0, Color32::from_rgb(0x41, 0x46, 0x4c)), egui::StrokeKind::Inside);
    p.text(pos2(main.left() + 0.02 * main.width(), main.top() + 0.04 * main.height()), egui::Align2::LEFT_CENTER, "MODULATION MATRIX", egui::FontId::proportional(0.08 * main.height()), TEXT);
    let x0 = main.left() + 0.04 * main.width();
    let w = (main.right() - x0 - 0.04 * main.width()) / 3.0;
    for (j, name) in ["SOURCE", "DESTINATION", "AMOUNT"].iter().enumerate() {
        p.text(pos2(x0 + j as f32 * w + w / 2.0, main.top() + 0.13 * main.height()), egui::Align2::CENTER_CENTER, *name, egui::FontId::proportional(0.06 * main.height()), DIM);
    }
    for row in 0..3 {
        let y = main.top() + 0.2 * main.height() + row as f32 * 0.24 * main.height();
        let h = 0.2 * main.height();
        for (j, (index, label)) in [
            (v::MATRIX_SOURCE[row], "Source"),
            (v::MATRIX_DEST[row], "Dest"),
            (v::MATRIX_AMOUNT[row], "Amount"),
        ]
        .iter()
        .enumerate()
        {
            let r = Rect::from_min_max(pos2(x0 + j as f32 * w, y), pos2(x0 + (j as f32 + 1.0) * w, y + h));
            set_knob(ui, r, params, *index, label, "matrix", changed);
        }
    }
}

/// A page the port has nothing for yet (EFFECTS, ADVANCED).
fn draw_placeholder(ui: &egui::Ui, main: Rect, tab: usize) {
    let p = ui.painter();
    let name = ["VOICE", "EFFECTS", "MATRIX", "ADVANCED"][tab];
    p.rect_filled(main, 8.0, PANEL);
    p.rect_stroke(main, 8.0, stroke(1.0, Color32::from_rgb(0x41, 0x46, 0x4c)), egui::StrokeKind::Inside);
    p.text(main.center(), egui::Align2::CENTER_CENTER, format!("{name} — nothing here yet"), egui::FontId::proportional(0.04 * main.height()), DIM);
}

/// Draws a knob in `rect` bound to `params[index]`, recording the new value while the pointer drags it. `salt` names
/// the knob's spot (the panel it sits on), so two knobs that mirror one param (a macro and its target) keep separate
/// widget ids.
fn set_knob(ui: &egui::Ui, rect: Rect, params: &mut Vec<f32>, index: usize, label: &str, salt: &'static str, changed: &mut Vec<(usize, f32)>) {
    let value = params[index];
    if let Some(nv) = knob(ui, rect, value, label, index, salt) {
        params[index] = nv;
        changed.push((index, nv));
    }
}

/// Draws a knob in `rect` at `value` and returns the new value while dragged, `None` otherwise.
fn knob(ui: &egui::Ui, rect: Rect, value: f32, label: &str, index: usize, salt: &'static str) -> Option<f32> {
    let p = ui.painter();
    let id = ui.id().with(("vital knob", salt, index));
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let d = rect.width().min(rect.height());
    let disc = Rect::from_center_size(rect.center(), vec2(0.7 * d, 0.7 * d));
    p.circle_filled(disc.center(), disc.width() / 2.0, WELL);
    p.circle_stroke(disc.center(), disc.width() / 2.0, stroke(1.0, Color32::from_rgb(0x55, 0x5a, 0x60)));
    let angle = -0.75 * std::f32::consts::PI + value * 1.5 * std::f32::consts::PI;
    let len = disc.width() / 2.0 - 2.0;
    let tip = disc.center() + vec2(angle.cos() * len, angle.sin() * len);
    p.line_segment([disc.center(), tip], stroke(2.0, TEXT));
    p.text(rect.center_bottom() + vec2(0.0, -0.12 * d), egui::Align2::CENTER_BOTTOM, label, egui::FontId::proportional(0.14 * d), DIM);
    if resp.dragged() {
        let nv = (value - resp.drag_delta().y / (4.0 * d)).clamp(0.0, 1.0);
        Some(nv)
    } else {
        None
    }
}

/// The oscillator wave preview: a wave whose phase follows the frame and harmonics follow the morph amount.
fn wave_points(r: Rect, frame: f32, morph: f32) -> Vec<Pos2> {
    let n = 64;
    let phase = frame * std::f32::consts::TAU;
    let mid = r.center().y;
    let amp = r.height() * 0.4;
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let v = 0.36 * (t * std::f32::consts::TAU + phase).sin()
                + 0.14 * (3.0 * t * std::f32::consts::TAU - phase).sin() * (1.0 - morph)
                + 0.1 * morph * (5.0 * t * std::f32::consts::TAU + 2.0 * phase).sin();
            pos2(r.left() + t * r.width(), mid - v * amp)
        })
        .collect()
}

/// The filter's low-pass response curve.
fn filter_points(r: Rect, cut: f32, res: f32) -> Vec<Pos2> {
    let top = r.top() + r.height() * 0.15;
    let bottom = r.bottom();
    let cut_x = r.left() + (0.12 + 0.72 * cut) * r.width();
    let peak = top - res * (bottom - top) * 0.4;
    (0..=40)
        .map(|i| {
            let x = r.left() + (i as f32 / 40.0) * r.width();
            let y = if x <= cut_x {
                let g = (-((x - cut_x) / (r.width() * 0.05)).powi(2)).exp();
                peak + (top - peak) * (1.0 - g)
            } else {
                top + (bottom - top) * ((x - cut_x) / (r.width() * 0.7)).min(1.0)
            };
            pos2(x, y)
        })
        .collect()
}

/// The amp envelope curve.
fn env_points(r: Rect, a: f32, d: f32, s: f32, rel: f32) -> Vec<Pos2> {
    let x = |t: f32| r.left() + t * r.width();
    let y = |v: f32| r.bottom() - v * r.height();
    let ax = 0.15 + 0.1 * a;
    let dx = ax + 0.1 + 0.08 * d;
    let sx = dx + 0.42;
    let rx = (sx + 0.1 + 0.12 * rel).min(1.0);
    vec![pos2(x(0.0), y(0.0)), pos2(x(ax), y(1.0)), pos2(x(dx), y(s)), pos2(x(sx), y(s)), pos2(x(rx), y(0.0))]
}

/// One cycle of the LFO wave.
fn lfo_points(r: Rect, wave: f32) -> Vec<Pos2> {
    let idx = (wave * 5.0).round() as usize;
    let mid = r.center().y;
    let amp = r.height() * 0.4;
    (0..=48)
        .map(|i| {
            let t = i as f32 / 48.0;
            let v = match idx {
                0 => 0.5 + 0.5 * (t * std::f32::consts::TAU).sin(),
                1 => 1.0 - 2.0 * (t - 0.5).abs(),
                2 => {
                    if t < 0.5 {
                        1.0
                    } else {
                        0.0
                    }
                }
                3 => t,
                4 => 1.0 - t,
                _ => {
                    let k = (t * 8.0).floor() as u32;
                    ((k.wrapping_mul(2_654_435_761) >> 16) & 0xffff) as f32 / 65535.0
                }
            };
            pos2(r.left() + t * r.width(), mid - (v - 0.5) * 2.0 * amp)
        })
        .collect()
}

/// The piano keyboard: clicks play notes on the instrument.
fn draw_keyboard(ui: &egui::Ui, r: Rect, state: &mut State, channel: usize, app: &mut AppCtx) {
    let p = ui.painter();
    let white = [0, 2, 4, 5, 7, 9, 11];
    let n = 3 * 7;
    let key_w = r.width() / n as f32;
    // White keys.
    for i in 0..n {
        let oct = i / 7;
        let midi = 48 + oct * 12 + white[i % 7];
        let kr = Rect::from_min_max(pos2(r.left() + i as f32 * key_w, r.top()), pos2(r.left() + (i as f32 + 1.0) * key_w, r.bottom()));
        let down = state.held.contains(&(midi as u8));
        p.rect_filled(kr, 2.0, if down { VIOLET } else { Color32::from_rgb(0xd9, 0xdd, 0xe0) });
        p.rect_stroke(kr, 2.0, stroke(1.0, Color32::from_rgb(0x6b, 0x70, 0x75)), egui::StrokeKind::Inside);
        press(ui, kr, ui.id().with(("key", midi)), midi as u8, state, channel, app);
    }
    // Black keys, on top: one between each white key that a black semitone follows (C#, D#, F#, G#, A#), straddling
    // the boundary to the next white key.
    for i in 0..n {
        let oct = i / 7;
        let semitone = white[i % 7];
        if !matches!(semitone, 0 | 2 | 5 | 7 | 9) {
            continue;
        }
        let midi = 48 + oct * 12 + semitone + 1;
        if midi >= 48 + 3 * 12 {
            continue;
        }
        let bw = key_w * 0.6;
        let x = r.left() + (i as f32 + 1.0) * key_w;
        let br = Rect::from_min_max(pos2(x - bw / 2.0, r.top()), pos2(x + bw / 2.0, r.top() + 0.6 * r.height()));
        let down = state.held.contains(&(midi as u8));
        p.rect_filled(br, 2.0, if down { VIOLET } else { Color32::from_rgb(0x15, 0x18, 0x1b) });
        press(ui, br, ui.id().with(("key", midi)), midi as u8, state, channel, app);
    }
}

/// A held note on `midi`: while the pointer is down on the key the note is on, and it is released when the pointer
/// leaves it. A key is pressed once and held until the finger lifts.
fn press(
    ui: &egui::Ui,
    rect: Rect,
    id: Id,
    midi: u8,
    state: &mut State,
    channel: usize,
    app: &mut AppCtx,
) {
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let down = resp.is_pointer_button_down_on();
    let held = state.held.contains(&midi);
    if down && !held {
        state.held.push(midi);
        app.audio.send(AudioCommand::NoteOn { channel, key: midi, velocity: 1.0 });
    } else if !down && held {
        state.held.retain(|&k| k != midi);
        app.audio.send(AudioCommand::NoteOff { channel, key: midi });
    }
}

