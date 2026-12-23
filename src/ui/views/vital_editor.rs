//! The full-screen Vital editor: the ported synth's own window, laid out after `synth_interface.svg` — a top bar, a
//! left macro strip, one section per page (OSC 1/2/3, FILTER, ENV, LFO, VOICE, MATRIX) and a playable keyboard that
//! stays at the bottom of every page. The oscillator pages draw the real wavetable frame, the filter page draws the
//! style's curve, the ENV and LFO pages have selectors for all four envelopes/LFOs with draggable curves, and every
//! knob animates the modulation the matrix routes into it. Long-pressing a control opens a menu to reset it, link it
//! to the mod wheel, or send it into the ENV/LFO modulation.

use eframe::egui::{self, Area, Color32, Id, LayerId, Order, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};

use flm_audio::vital::wavetable::Wavetable;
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

/// The four envelopes the ENV page switches between: (label, the A/D/S/R params).
const ENV_PAGES: [(&str, [usize; 4]); 4] = [
    ("AMP", [v::AMP_ATTACK, v::AMP_DECAY, v::AMP_SUSTAIN, v::AMP_RELEASE]),
    ("FLT", [v::FILTER_ATTACK, v::FILTER_DECAY, v::FILTER_SUSTAIN, v::FILTER_RELEASE]),
    ("ENV 3", [v::ENV3_ATTACK, v::ENV3_DECAY, v::ENV3_SUSTAIN, v::ENV3_RELEASE]),
    ("ENV 4", [v::ENV4_ATTACK, v::ENV4_DECAY, v::ENV4_SUSTAIN, v::ENV4_RELEASE]),
];

/// The four LFOs the LFO page switches between: (label, wave/rate/beats params, the salt, whether it has its own
/// amount).
const LFO_PAGES: [(&str, [usize; 3], &str); 4] = [
    ("LFO", [v::LFO_WAVE, v::LFO_RATE, v::LFO_BEATS], "lfo"),
    ("LFO 2", [v::LFO2_WAVE, v::LFO2_RATE, v::LFO2_BEATS], "lfo 2"),
    ("LFO 3", [v::LFO3_WAVE, v::LFO3_RATE, v::LFO3_BEATS], "lfo 3"),
    ("LFO 4", [v::LFO4_WAVE, v::LFO4_RATE, v::LFO4_BEATS], "lfo 4"),
];

/// The long-press menu hanging off a control: which parameter, at which screen position.
struct KnobMenu {
    index: usize,
    pos: Pos2,
}

#[derive(Default)]
pub struct State {
    /// The top bar's page: 0 OSC 1, 1 OSC 2, 2 OSC 3, 3 FILTER, 4 ENV, 5 LFO, 6 VOICE, 7 MATRIX.
    tab: usize,
    /// The ENV page's selected envelope, an index into [`ENV_PAGES`].
    env_page: usize,
    /// The LFO page's selected LFO, an index into [`LFO_PAGES`].
    lfo_page: usize,
    /// The control long-pressed this frame, if any.
    menu: Option<KnobMenu>,
    /// The editor's wavetable, built lazily for the oscillator previews: the same predefined waves the engine plays.
    table: Option<Wavetable>,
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
    let time = ui.input(|i| i.time) as f32;
    let bpm = app.song.tempo_bpm;

    Area::new(id)
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .constrain(false)
        .fade_in(false)
        .show(&ctx, |ui| {
            ui.allocate_exact_size(screen.size(), Sense::hover());
            ui.painter().rect_filled(rect, 6.0, BG);
            ui.painter().rect_stroke(rect, 6.0, stroke(1.0, Color32::from_rgb(0x45, 0x4a, 0x51)), egui::StrokeKind::Inside);

            // Top bar and the page below it.
            let bar = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 0.055 * rect.height()));
            ui.painter().rect_filled(bar, 0.0, TOP);
            draw_top(ui, bar, state);
            let body = Rect::from_min_max(pos2(rect.left(), bar.bottom()), rect.max);

            let strip_w = 0.055 * rect.width();
            let strip = Rect::from_min_max(body.min, pos2(body.left() + strip_w, body.bottom()));
            ui.painter().rect_filled(strip, 0.0, WELL);

            // One section fills the page; the keyboard stays at the bottom on every page.
            let kb_h = 0.06 * rect.height();
            let page = Rect::from_min_max(pos2(strip.right(), body.top()), pos2(body.right(), body.bottom() - kb_h));
            let kb = Rect::from_min_max(pos2(strip.right(), page.bottom()), pos2(body.right(), body.bottom()));

            let table = state.table.get_or_insert_with(|| {
                let mut creator = flm_audio::vital::wavetable_creator::WavetableCreator::new(257);
                creator.init_predefined_waves();
                creator.into_wavetable()
            });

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
                draw_macros(ui, strip, params, &mut changed, &mut state.menu, time, bpm);
                match state.tab {
                    0 => draw_osc(ui, page, 0, table, params, &mut changed, &mut state.menu, time, bpm),
                    1 => draw_osc(ui, page, 1, table, params, &mut changed, &mut state.menu, time, bpm),
                    2 => draw_osc(ui, page, 2, table, params, &mut changed, &mut state.menu, time, bpm),
                    3 => draw_filter(ui, page, params, &mut changed, &mut state.menu, time, bpm),
                    4 => draw_env(ui, page, &mut state.env_page, params, &mut changed, &mut state.menu, time, bpm),
                    5 => draw_lfo(ui, page, &mut state.lfo_page, params, &mut changed, &mut state.menu, time, bpm),
                    6 => draw_voice(ui, page, params, &mut changed, &mut state.menu, time, bpm),
                    _ => draw_matrix_full(ui, page, params, &mut changed, &mut state.menu, time, bpm),
                }
                if let Some(menu) = state.menu.take() {
                    draw_knob_menu(ui, menu, params, &mut changed);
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

            draw_keyboard(ui, kb, state, channel, app);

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

/// The top bar: the VITAL mark and the page tabs.
fn draw_top(ui: &egui::Ui, bar: Rect, state: &mut State) {
    let p = ui.painter();
    let h = bar.height();
    let cx = bar.center().y;
    let logo = Rect::from_center_size(pos2(bar.left() + 0.04 * bar.width(), cx), vec2(0.05 * bar.width(), 0.7 * h));
    p.rect_filled(logo, 4.0, VIOLET);
    p.text(logo.center(), egui::Align2::CENTER_CENTER, "VITAL", egui::FontId::proportional(0.35 * h), Color32::BLACK);
    let tabs = ["OSC 1", "OSC 2", "OSC 3", "FILTER", "ENV", "LFO", "VOICE", "MATRIX"];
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
}

/// The four macro knobs and the pitch/mod wheels. The macros drive the matrix amounts and the LFO amount for now.
fn draw_macros(
    ui: &egui::Ui,
    strip: Rect,
    params: &mut Vec<f32>,
    changed: &mut Vec<(usize, f32)>,
    menu: &mut Option<KnobMenu>,
    time: f32,
    bpm: f64,
) {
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
        let mod_amount = mod_value(params, MACRO_TARGETS[i], time, bpm);
        set_knob(ui, r, params, MACRO_TARGETS[i], MACRO_LABELS[i], "macro", mod_amount, menu, changed);
    }
}

/// The oscillator page: the wavetable frame's real wave and the oscillator's parameter rows.
fn draw_osc(
    ui: &egui::Ui,
    rect: Rect,
    osc: usize,
    table: &Wavetable,
    params: &mut Vec<f32>,
    changed: &mut Vec<(usize, f32)>,
    menu: &mut Option<KnobMenu>,
    time: f32,
    bpm: f64,
) {
    let p = ui.painter();
    p.rect_filled(rect, 8.0, PANEL);
    p.rect_stroke(rect, 8.0, stroke(1.0, Color32::from_rgb(0x41, 0x46, 0x4c)), egui::StrokeKind::Inside);
    let title = ["OSC 1", "OSC 2", "OSC 3"][osc];
    p.text(pos2(rect.left() + 0.02 * rect.width(), rect.top() + 0.05 * rect.height()), egui::Align2::LEFT_CENTER, title, egui::FontId::proportional(0.06 * rect.height()), TEXT);

    let wave = Rect::from_min_max(
        pos2(rect.left() + 0.06 * rect.width(), rect.top() + 0.16 * rect.height()),
        pos2(rect.left() + 0.5 * rect.width(), rect.bottom() - 0.08 * rect.height()),
    );
    p.rect_filled(wave, 6.0, SCREEN);
    p.rect_stroke(wave, 6.0, stroke(1.0, Color32::from_rgb(0x37, 0x3c, 0x42)), egui::StrokeKind::Inside);
    p.add(egui::Shape::line(
        table_wave_points(table, params[v::OSC_PARAM[osc][v::O_FRAME]], wave),
        stroke(2.0, VIOLET),
    ));

    let rows = [
        &[(v::O_FRAME, "Frame"), (v::O_MORPH, "Morph"), (v::O_MORPH_AMOUNT, "Morph Amt"), (v::O_LEVEL, "Level")][..],
        &[(v::O_DISTORTION, "Distort"), (v::O_DISTORTION_AMOUNT, "Dist Amt"), (v::O_UNISON, "Unison"), (v::O_DETUNE, "Detune")][..],
        &[(v::O_DETUNE_POWER, "Detune Power"), (v::O_STACK, "Stack")][..],
    ];
    let mut y = rect.top() + 0.2 * rect.height();
    let row_h = 0.24 * rect.height();
    for row in rows {
        let n = row.len() as f32;
        let x0 = rect.left() + 0.54 * rect.width();
        let w = (rect.right() - x0 - 0.04 * rect.width()) / n;
        for (j, (sub, label)) in row.iter().enumerate() {
            let index = v::OSC_PARAM[osc][*sub];
            let r = Rect::from_min_max(pos2(x0 + j as f32 * w, y), pos2(x0 + (j as f32 + 1.0) * w, y + row_h));
            let mod_amount = mod_value(params, index, time, bpm);
            set_knob(ui, r, params, index, label, ["osc 1", "osc 2", "osc 3"][osc], mod_amount, menu, changed);
        }
        y += row_h;
    }
}

/// The filter page: the style's response curve and the model, style, cutoff, resonance, mix and key-track knobs.
fn draw_filter(
    ui: &egui::Ui,
    rect: Rect,
    params: &mut Vec<f32>,
    changed: &mut Vec<(usize, f32)>,
    menu: &mut Option<KnobMenu>,
    time: f32,
    bpm: f64,
) {
    let p = ui.painter();
    p.rect_filled(rect, 8.0, PANEL);
    p.rect_stroke(rect, 8.0, stroke(1.0, Color32::from_rgb(0x41, 0x46, 0x4c)), egui::StrokeKind::Inside);
    p.text(pos2(rect.left() + 0.02 * rect.width(), rect.top() + 0.05 * rect.height()), egui::Align2::LEFT_CENTER, "FILTER", egui::FontId::proportional(0.06 * rect.height()), TEXT);

    let curve = Rect::from_min_max(
        pos2(rect.left() + 0.04 * rect.width(), rect.top() + 0.14 * rect.height()),
        pos2(rect.left() + 0.56 * rect.width(), rect.bottom() - 0.1 * rect.height()),
    );
    p.rect_filled(curve, 6.0, SCREEN);
    p.add(egui::Shape::line(
        filter_points(curve, params[v::FILTER_CUTOFF], params[v::FILTER_RESONANCE], params[v::FILTER_STYLE]),
        stroke(2.0, Color32::from_rgb(0x56, 0x7a, 0x82)),
    ));

    let rows = [
        &[(v::FILTER_MODEL, "Model"), (v::FILTER_STYLE, "Style"), (v::FILTER_ENV_AMOUNT, "Env Amt")][..],
        &[(v::FILTER_CUTOFF, "Cut"), (v::FILTER_RESONANCE, "Res"), (v::FILTER_BLEND, "Mix"), (v::KEYTRACK, "Key Trk")][..],
    ];
    let x0 = rect.left() + 0.6 * rect.width();
    let w = rect.right() - 0.03 * rect.width() - x0;
    for (row_i, row) in rows.iter().enumerate() {
        let y = rect.top() + (0.14 + row_i as f32 * 0.37) * rect.height();
        let row_h = 0.33 * rect.height();
        let n = row.len() as f32;
        for (j, (index, label)) in row.iter().enumerate() {
            let r = Rect::from_min_max(pos2(x0 + j as f32 * w / n, y), pos2(x0 + (j as f32 + 1.0) * w / n, y + row_h));
            let mod_amount = mod_value(params, *index, time, bpm);
            set_knob(ui, r, params, *index, label, "filter", mod_amount, menu, changed);
        }
    }
}

/// The envelope page: a selector over the four envelopes, their curve with draggable breakpoints and the ADSR knobs.
fn draw_env(
    ui: &egui::Ui,
    rect: Rect,
    env_page: &mut usize,
    params: &mut Vec<f32>,
    changed: &mut Vec<(usize, f32)>,
    menu: &mut Option<KnobMenu>,
    time: f32,
    bpm: f64,
) {
    let p = ui.painter();
    p.rect_filled(rect, 8.0, PANEL);
    p.rect_stroke(rect, 8.0, stroke(1.0, Color32::from_rgb(0x41, 0x46, 0x4c)), egui::StrokeKind::Inside);
    p.text(pos2(rect.left() + 0.02 * rect.width(), rect.top() + 0.03 * rect.height()), egui::Align2::LEFT_CENTER, "ENV", egui::FontId::proportional(0.05 * rect.height()), TEXT);

    // The envelope selector.
    let mut x = rect.left() + 0.12 * rect.width();
    for (i, (name, _)) in ENV_PAGES.iter().enumerate() {
        let font = egui::FontId::proportional(0.04 * rect.height());
        let galley = p.layout_no_wrap((*name).to_string(), font.clone(), TEXT);
        let w = galley.size().x;
        let tab = Rect::from_min_size(pos2(x, rect.top() + 0.02 * rect.height()), vec2(w + 0.02 * rect.width(), 0.06 * rect.height()));
        let resp = ui.interact(tab, ui.id().with(("env sel", i)), Sense::click());
        if resp.clicked() {
            *env_page = i;
        }
        let col = if i == *env_page { TEAL } else { DIM };
        let galley = p.layout_no_wrap((*name).to_string(), font, col);
        p.galley(pos2(x, tab.center().y - galley.size().y * 0.5), galley, col);
        if i == *env_page {
            p.line_segment([pos2(x, tab.bottom() - 1.0), pos2(x + w, tab.bottom() - 1.0)], stroke(2.0, TEAL));
        }
        x += w + 0.02 * rect.width();
    }

    let (_, pages) = ENV_PAGES[*env_page];
    let curve = Rect::from_min_max(
        pos2(rect.left() + 0.04 * rect.width(), rect.top() + 0.12 * rect.height()),
        pos2(rect.left() + 0.56 * rect.width(), rect.bottom() - 0.1 * rect.height()),
    );
    p.rect_filled(curve, 6.0, SCREEN);
    let points = env_points(curve, params[pages[0]], params[pages[1]], params[pages[2]], params[pages[3]]);
    p.add(egui::Shape::line(points.clone(), stroke(2.0, TEAL)));
    // The four draggable breakpoints: attack peak, decay knee, sustain end, release end.
    let handle = ui.interact(curve, ui.id().with(("env drag", *env_page)), Sense::click_and_drag());
    if let Some(pos) = handle.interact_pointer_pos() {
        let dx = (pos.x - curve.left()) / curve.width();
        let dy = ((curve.bottom() - pos.y) / curve.height()).clamp(0.0, 1.0);
        // Which handle is nearest? The attack peak, the decay knee, the sustain end or the release end.
        let ax = 0.15 + 0.1 * params[pages[0]];
        let ddx = ax + 0.1 + 0.08 * params[pages[1]];
        let sx = ddx + 0.42;
        let rx = (sx + 0.1 + 0.12 * params[pages[3]]).min(1.0);
        let s = params[pages[2]];
        let dist = [
            ((dx - ax).powi(2) + (dy - 1.0).powi(2)).sqrt(),
            ((dx - ddx).powi(2) + (dy - s).powi(2)).sqrt(),
            ((dx - sx).powi(2) + (dy - s).powi(2)).sqrt(),
            ((dx - rx).powi(2) + dy.powi(2)).sqrt(),
        ];
        let nearest = dist.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)).map(|(i, _)| i).unwrap_or(0);
        if dist[nearest] < 0.15 {
            match nearest {
                0 => changed.push((pages[0], ((dx - 0.15) / 0.1).clamp(0.0, 1.0))),
                1 => {
                    changed.push((pages[1], ((dx - ax - 0.1) / 0.08).clamp(0.0, 1.0)));
                    changed.push((pages[2], dy));
                }
                2 => changed.push((pages[2], dy)),
                _ => changed.push((pages[3], ((dx - sx - 0.1) / 0.12).clamp(0.0, 1.0))),
            }
        }
    }
    // Handle markers.
    let markers = [
        (points[1], VIOLET),
        (points[2], VIOLET),
        (points[3], Color32::from_rgb(0x56, 0x7a, 0x82)),
        (points[4], DIM),
    ];
    for (pt, col) in markers {
        p.circle_filled(pt, 0.008 * rect.height(), col);
    }

    let x0 = rect.left() + 0.6 * rect.width();
    let w = rect.right() - 0.03 * rect.width() - x0;
    let labels = ["A", "D", "S", "R"];
    let y = rect.top() + 0.12 * rect.height();
    let row_h = 0.72 * rect.height();
    for (j, index) in pages.iter().enumerate() {
        let r = Rect::from_min_max(pos2(x0 + j as f32 * w / 4.0, y), pos2(x0 + (j as f32 + 1.0) * w / 4.0, y + row_h));
        let mod_amount = mod_value(params, *index, time, bpm);
        set_knob(ui, r, params, *index, labels[j], "env", mod_amount, menu, changed);
    }
}

/// The LFO page: a selector over the four LFOs, a draggable waveform preview and the rate, wave, sync and beat
/// controls. The host's BPM sits at the top of the page.
fn draw_lfo(
    ui: &egui::Ui,
    rect: Rect,
    lfo_page: &mut usize,
    params: &mut Vec<f32>,
    changed: &mut Vec<(usize, f32)>,
    menu: &mut Option<KnobMenu>,
    time: f32,
    bpm: f64,
) {
    let p = ui.painter();
    p.rect_filled(rect, 8.0, PANEL);
    p.rect_stroke(rect, 8.0, stroke(1.0, Color32::from_rgb(0x41, 0x46, 0x4c)), egui::StrokeKind::Inside);
    p.text(pos2(rect.left() + 0.02 * rect.width(), rect.top() + 0.03 * rect.height()), egui::Align2::LEFT_CENTER, "LFO", egui::FontId::proportional(0.05 * rect.height()), TEXT);
    p.text(pos2(rect.right() - 0.04 * rect.width(), rect.top() + 0.03 * rect.height()), egui::Align2::RIGHT_CENTER, format!("BPM {bpm:.0}"), egui::FontId::proportional(0.04 * rect.height()), DIM);

    // The LFO selector.
    let mut x = rect.left() + 0.12 * rect.width();
    for (i, (name, _, _)) in LFO_PAGES.iter().enumerate() {
        let font = egui::FontId::proportional(0.04 * rect.height());
        let galley = p.layout_no_wrap((*name).to_string(), font.clone(), TEXT);
        let w = galley.size().x;
        let tab = Rect::from_min_size(pos2(x, rect.top() + 0.02 * rect.height()), vec2(w + 0.02 * rect.width(), 0.06 * rect.height()));
        let resp = ui.interact(tab, ui.id().with(("lfo sel", i)), Sense::click());
        if resp.clicked() {
            *lfo_page = i;
        }
        let col = if i == *lfo_page { TEAL } else { DIM };
        let galley = p.layout_no_wrap((*name).to_string(), font, col);
        p.galley(pos2(x, tab.center().y - galley.size().y * 0.5), galley, col);
        if i == *lfo_page {
            p.line_segment([pos2(x, tab.bottom() - 1.0), pos2(x + w, tab.bottom() - 1.0)], stroke(2.0, TEAL));
        }
        x += w + 0.02 * rect.width();
    }

    let (_, pages, salt) = LFO_PAGES[*lfo_page];
    let wave = Rect::from_min_max(
        pos2(rect.left() + 0.04 * rect.width(), rect.top() + 0.12 * rect.height()),
        pos2(rect.left() + 0.56 * rect.width(), rect.bottom() - 0.1 * rect.height()),
    );
    p.rect_filled(wave, 6.0, SCREEN);
    p.add(egui::Shape::line(lfo_points(wave, params[pages[0]]), stroke(2.0, TEAL)));
    // Dragging the wave: horizontally the rate, vertically the amount (the first LFO's; the free LFOs read their
    // depth from the matrix).
    let handle = ui.interact(wave, ui.id().with(("lfo drag", *lfo_page)), Sense::click_and_drag());
    if handle.dragged() {
        let dx = -handle.drag_delta().x / (4.0 * wave.width());
        let dy = -handle.drag_delta().y / (4.0 * wave.height());
        let rate = (params[pages[1]] + dx).clamp(0.0, 1.0);
        changed.push((pages[1], rate));
        if *lfo_page == 0 {
            changed.push((v::LFO_AMOUNT, (params[v::LFO_AMOUNT] + dy).clamp(0.0, 1.0)));
        }
    }

    let x0 = rect.left() + 0.6 * rect.width();
    let w = rect.right() - 0.03 * rect.width() - x0;
    // Row one: the rate knob (or the beats menu on the right), row two: wave, sync and beats.
    let rate_row = if *lfo_page == 0 {
        vec![(pages[1], "Freq", false), (v::LFO_AMOUNT, "Amt", false), (v::LFO_FADE, "Fade", false)]
    } else {
        vec![(pages[1], "Freq", false)]
    };
    let menu_row = if *lfo_page == 0 {
        vec![(pages[0], "Wave", true), (v::LFO_SYNC, "Mode", true), (pages[2], "Beats", true), (v::LFO_AUDIO_RATE, "Audio", true)]
    } else {
        vec![(pages[0], "Wave", true), (pages[2], "Beats", true)]
    };
    for (row_i, row) in [&rate_row, &menu_row].iter().enumerate() {
        let y = rect.top() + (0.14 + row_i as f32 * 0.37) * rect.height();
        let row_h = 0.33 * rect.height();
        let n = row.len() as f32;
        for (j, &(index, label, is_menu)) in row.iter().enumerate() {
            let r = Rect::from_min_max(pos2(x0 + j as f32 * w / n, y), pos2(x0 + (j as f32 + 1.0) * w / n, y + row_h));
            let mod_amount = mod_value(params, index, time, bpm);
            if is_menu {
                let items = match index {
                    i if i == v::LFO_AUDIO_RATE => &["Off", "On"][..],
                    _ => lfo_menu_items(index),
                };
                set_menu_knob(ui, r, params, index, label, salt, items, mod_amount, menu, changed);
            } else {
                set_knob(ui, r, params, index, label, salt, mod_amount, menu, changed);
            }
        }
    }
}

/// The menu item names a param's menu uses, shared with the rack panel's tables.
fn lfo_menu_items(index: usize) -> &'static [&'static str] {
    const WAVES: &[&str] = &["Sine", "Triangle", "Square", "Saw", "Ramp", "Random"];
    const SYNCS: &[&str] = &["Trigger", "Sync", "Envelope", "Sustain Env", "Loop Point", "Loop Hold"];
    const BEATS: &[&str] = &["Off", "1/16", "1/8", "1/4", "1/2", "1/1", "2/1", "4/1"];
    match index {
        i if i == v::LFO_SYNC => SYNCS,
        i if i == v::LFO_BEATS || i == v::LFO2_BEATS || i == v::LFO3_BEATS || i == v::LFO4_BEATS => BEATS,
        _ => WAVES,
    }
}

/// The voice page: bend, glide, transpose and the FM/RM amounts.
fn draw_voice(
    ui: &egui::Ui,
    rect: Rect,
    params: &mut Vec<f32>,
    changed: &mut Vec<(usize, f32)>,
    menu: &mut Option<KnobMenu>,
    time: f32,
    bpm: f64,
) {
    let p = ui.painter();
    p.rect_filled(rect, 8.0, PANEL);
    p.rect_stroke(rect, 8.0, stroke(1.0, Color32::from_rgb(0x41, 0x46, 0x4c)), egui::StrokeKind::Inside);
    p.text(pos2(rect.left() + 0.02 * rect.width(), rect.top() + 0.05 * rect.height()), egui::Align2::LEFT_CENTER, "VOICE", egui::FontId::proportional(0.06 * rect.height()), TEXT);
    let rows = [
        &[(v::PITCH_BEND, "Bend"), (v::PORTAMENTO, "Glide"), (v::TRANSPOSE, "Transpose")][..],
        &[(v::FM_AMOUNT, "FM"), (v::RM_AMOUNT, "RM"), (v::FM_RATIO, "FM Ratio")][..],
    ];
    let x0 = rect.left() + 0.1 * rect.width();
    let w = rect.right() - 0.1 * rect.width() - x0;
    for (row_i, row) in rows.iter().enumerate() {
        let y = rect.top() + (0.16 + row_i as f32 * 0.37) * rect.height();
        let row_h = 0.3 * rect.height();
        let n = row.len() as f32;
        for (j, (index, label)) in row.iter().enumerate() {
            let r = Rect::from_min_max(pos2(x0 + j as f32 * w / n, y), pos2(x0 + (j as f32 + 1.0) * w / n, y + row_h));
            let mod_amount = mod_value(params, *index, time, bpm);
            set_knob(ui, r, params, *index, label, "voice", mod_amount, menu, changed);
        }
    }
}

/// The modulation matrix, drawn full width on the MATRIX page: eight rows in two columns, each a source menu, a
/// destination menu and an amount knob, under column headers.
fn draw_matrix_full(
    ui: &egui::Ui,
    rect: Rect,
    params: &mut Vec<f32>,
    changed: &mut Vec<(usize, f32)>,
    menu: &mut Option<KnobMenu>,
    time: f32,
    bpm: f64,
) {
    let p = ui.painter();
    p.rect_filled(rect, 8.0, PANEL);
    p.rect_stroke(rect, 8.0, stroke(1.0, Color32::from_rgb(0x41, 0x46, 0x4c)), egui::StrokeKind::Inside);
    p.text(pos2(rect.left() + 0.02 * rect.width(), rect.top() + 0.03 * rect.height()), egui::Align2::LEFT_CENTER, "MODULATION MATRIX", egui::FontId::proportional(0.05 * rect.height()), TEXT);
    const SOURCE_ITEMS: &[&str] = &["None", "Amp Env", "Filter Env", "Env 3", "Env 4", "LFO", "LFO 2", "LFO 3", "LFO 4", "Velocity", "Key", "Mod Wheel"];
    let dest_names: &[&str] = &[
        "Frame", "Unison", "Detune", "Distortion", "Distort Amt", "Osc Level", "Morph", "Morph Amt", "Detune Power",
        "Stack", "Cutoff", "Resonance", "Blend", "Style", "Filter Amt", "Model", "Keytrack", "Amp Attack", "Amp Decay",
        "Sustain", "Amp Release", "Filter Attack", "Filter Decay", "Filter Sustain", "Filter Release", "LFO Rate",
        "LFO Amt", "LFO Fade", "Portamento", "Pitch Bend", "Transpose", "FM Amount", "RM Amount", "FM Ratio",
        "Frame 2", "Unison 2", "Detune 2", "Distortion 2", "Distort Amt 2", "Osc Level 2", "Morph 2", "Morph Amt 2",
        "Detune Power 2", "Stack 2", "Frame 3", "Unison 3", "Detune 3", "Distortion 3", "Distort Amt 3", "Osc Level 3",
        "Morph 3", "Morph Amt 3", "Detune Power 3", "Stack 3", "Env 3 Attack", "Env 3 Decay", "Env 3 Sustain",
        "Env 3 Release", "Env 4 Attack", "Env 4 Decay", "Env 4 Sustain", "Env 4 Release", "LFO 2 Rate", "LFO 3 Rate",
        "LFO 4 Rate",
    ];
    // Two columns of four rows.
    for column in 0..2 {
        let cx0 = rect.left() + 0.03 * rect.width() + column as f32 * 0.48 * rect.width();
        let w = 0.44 * rect.width() / 3.0;
        for (j, name) in ["SOURCE", "DESTINATION", "AMOUNT"].iter().enumerate() {
            p.text(pos2(cx0 + j as f32 * w + w / 2.0, rect.top() + 0.11 * rect.height()), egui::Align2::CENTER_CENTER, *name, egui::FontId::proportional(0.03 * rect.height()), DIM);
        }
        for r in 0..4 {
            let row = column * 4 + r;
            let y = rect.top() + 0.17 * rect.height() + r as f32 * 0.19 * rect.height();
            let h = 0.16 * rect.height();
            for (j, (index, label, items)) in [
                (v::MATRIX_SOURCE[row], "Source", SOURCE_ITEMS),
                (v::MATRIX_DEST[row], "Dest", dest_names),
                (v::MATRIX_AMOUNT[row], "Amount", &[][..]),
            ]
            .iter()
            .enumerate()
            {
                let r = Rect::from_min_max(pos2(cx0 + j as f32 * w, y), pos2(cx0 + (j as f32 + 1.0) * w, y + h));
                let mod_amount = mod_value(params, *index, time, bpm);
                if items.is_empty() {
                    set_knob(ui, r, params, *index, label, "matrix", mod_amount, menu, changed);
                } else {
                    set_menu_knob(ui, r, params, *index, label, "matrix", items, mod_amount, menu, changed);
                }
            }
        }
    }
}

/// The modulation the matrix routes into `index` right now, for the knob animation: the routes' amounts times their
/// sources' preview values at `time`.
fn mod_value(params: &[f32], index: usize, time: f32, bpm: f64) -> f32 {
    let mut sum = 0.0f32;
    for row in 0..v::MATRIX_ROWS {
        if v::destination_of(params[v::MATRIX_DEST[row]]) != index {
            continue;
        }
        let amount = params[v::MATRIX_AMOUNT[row]] * 2.0 - 1.0;
        sum += amount * source_preview(v::source_of(params[v::MATRIX_SOURCE[row]]), params, time, bpm);
    }
    sum
}

/// A source's preview value at `time`: the LFOs as their waves at their rates (or beat divisions, at the host's
/// tempo), the envelopes as a repeating attack-decay-sustain-release cycle, everything else zero.
fn source_preview(source: v::ModSource, params: &[f32], time: f32, bpm: f64) -> f32 {
    let lfo_val = |rate: f32, beats: f32| -> f32 {
        let f = if beats > 1e-4 {
            (bpm as f32 / 60.0) / v::lfo_beat_seconds(beats)
        } else {
            v::lfo_rate(rate)
        };
        (std::f32::consts::TAU * f * time).sin()
    };
    match source {
        v::ModSource::Lfo => lfo_val(params[v::LFO_RATE], params[v::LFO_BEATS]),
        v::ModSource::Lfo2 => lfo_val(params[v::LFO2_RATE], params[v::LFO2_BEATS]),
        v::ModSource::Lfo3 => lfo_val(params[v::LFO3_RATE], params[v::LFO3_BEATS]),
        v::ModSource::Lfo4 => lfo_val(params[v::LFO4_RATE], params[v::LFO4_BEATS]),
        v::ModSource::AmpEnvelope | v::ModSource::FilterEnvelope | v::ModSource::Env3 | v::ModSource::Env4 => {
            // A repeating envelope-shaped preview: up, down to sustain, held, released.
            let cycle = 1.5f32;
            let ph = (time / cycle).fract();
            if ph < 0.2 {
                ph / 0.2
            } else if ph < 0.5 {
                1.0 - 0.5 * (ph - 0.2) / 0.3
            } else if ph < 0.8 {
                0.5
            } else {
                0.5 * (1.0 - (ph - 0.8) / 0.2)
            }
        }
        _ => 0.0,
    }
}

/// Draws a knob in `rect` bound to `params[index]`, recording the new value while the pointer drags it, animating
/// the matrix modulation into it, and opening the long-press menu on a long press. `salt` names the knob's spot so
/// two knobs that mirror one param (a macro and its target) keep separate widget ids.
#[allow(clippy::too_many_arguments)]
fn set_knob(
    ui: &egui::Ui,
    rect: Rect,
    params: &mut Vec<f32>,
    index: usize,
    label: &str,
    salt: &'static str,
    mod_amount: f32,
    menu: &mut Option<KnobMenu>,
    changed: &mut Vec<(usize, f32)>,
) {
    let value = params[index];
    let resp = knob(ui, rect, value, label, index, salt, mod_amount, None);
    if resp.opened_menu && menu.is_none() {
        *menu = Some(KnobMenu { index, pos: rect.center() });
    } else if let Some(nv) = resp.value {
        params[index] = nv;
        changed.push((index, nv));
    }
}

/// Like [`set_knob`], for a menu parameter: the drag snaps to the menu's items and the current item's name shows
/// under the knob.
#[allow(clippy::too_many_arguments)]
fn set_menu_knob(
    ui: &egui::Ui,
    rect: Rect,
    params: &mut Vec<f32>,
    index: usize,
    label: &str,
    salt: &'static str,
    items: &[&str],
    mod_amount: f32,
    menu: &mut Option<KnobMenu>,
    changed: &mut Vec<(usize, f32)>,
) {
    let value = params[index];
    let resp = knob(ui, rect, value, label, index, salt, mod_amount, Some(items));
    if resp.opened_menu && menu.is_none() {
        *menu = Some(KnobMenu { index, pos: rect.center() });
    } else if let Some(mut nv) = resp.value {
        if let Some(items) = items.first().map(|_| items) {
            let steps = (items.len() - 1) as f32;
            nv = (nv * steps).round() / steps;
        }
        params[index] = nv;
        changed.push((index, nv));
    }
}

struct KnobResponse {
    value: Option<f32>,
    opened_menu: bool,
}

/// Draws a knob in `rect` at `value` and returns the new value while dragged, `None` otherwise. `mod_amount` draws a
/// teal arc over the value's modulation, and `items` snaps the knob to a menu's items with the current item's name
/// as the label.
#[allow(clippy::too_many_arguments)]
fn knob(
    ui: &egui::Ui,
    rect: Rect,
    value: f32,
    label: &str,
    index: usize,
    salt: &'static str,
    mod_amount: f32,
    items: Option<&[&str]>,
) -> KnobResponse {
    let p = ui.painter();
    let id = ui.id().with(("vital knob", salt, index));
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let d = rect.width().min(rect.height());
    let disc = Rect::from_center_size(rect.center(), vec2(0.7 * d, 0.7 * d));
    p.circle_filled(disc.center(), disc.width() / 2.0, WELL);
    p.circle_stroke(disc.center(), disc.width() / 2.0, stroke(1.0, Color32::from_rgb(0x55, 0x5a, 0x60)));
    let angle = |v: f32| -0.75 * std::f32::consts::PI + v.clamp(0.0, 1.0) * 1.5 * std::f32::consts::PI;
    let len = disc.width() / 2.0 - 2.0;
    let tip = |v: f32| disc.center() + vec2(angle(v).cos() * len, angle(v).sin() * len);
    // The modulation arc: from the base value to where the matrix pushes it.
    if mod_amount.abs() > 0.002 {
        let to = (value + mod_amount).clamp(0.0, 1.0);
        let (a0, a1) = if to >= value { (angle(value), angle(to)) } else { (angle(to), angle(value)) };
        let steps = (((a1 - a0).abs() / 0.15).ceil() as usize).max(2);
        let arc: Vec<Pos2> = (0..=steps)
            .map(|i| {
                let a = a0 + (a1 - a0) * i as f32 / steps as f32;
                disc.center() + vec2(a.cos() * len, a.sin() * len)
            })
            .collect();
        p.add(egui::Shape::line(arc, stroke(3.0, TEAL)));
        p.line_segment([disc.center(), tip(to)], stroke(1.5, TEAL));
    }
    p.line_segment([disc.center(), tip(value)], stroke(2.0, TEXT));
    let item_text = items.and_then(|items| {
        let n = items.len().max(2);
        items.get(((value.clamp(0.0, 1.0) * (n - 1) as f32).round() as usize).min(items.len() - 1))
    });
    let (top, bottom) = match item_text {
        Some(name) => (Some(label), Some(*name)),
        None => (None, Some(label)),
    };
    if let Some(text) = top {
        p.text(rect.center_top() + vec2(0.0, 0.02 * d), egui::Align2::CENTER_TOP, text, egui::FontId::proportional(0.11 * d), DIM);
    }
    if let Some(text) = bottom {
        p.text(rect.center_bottom() + vec2(0.0, -0.06 * d), egui::Align2::CENTER_BOTTOM, text, egui::FontId::proportional(0.12 * d), TEXT);
    }
    let opened_menu = resp.long_touched() || resp.secondary_clicked();
    if resp.dragged() && !opened_menu {
        let nv = (value - resp.drag_delta().y / (4.0 * d)).clamp(0.0, 1.0);
        KnobResponse { value: Some(nv), opened_menu: false }
    } else {
        KnobResponse { value: None, opened_menu }
    }
}

/// The long-press menu: reset the parameter, link it to the mod wheel, or send it into an envelope's or LFO's
/// modulation (the first free matrix row takes the route).
fn draw_knob_menu(ui: &egui::Ui, menu: KnobMenu, params: &mut Vec<f32>, changed: &mut Vec<(usize, f32)>) {
    let p = ui.painter();
    let items: &[(&str, Option<v::ModSource>)] = &[
        ("Reset", None),
        ("Link Mod Wheel", Some(v::ModSource::ModWheel)),
        ("Send: Amp Env", Some(v::ModSource::AmpEnvelope)),
        ("Send: Filter Env", Some(v::ModSource::FilterEnvelope)),
        ("Send: Env 3", Some(v::ModSource::Env3)),
        ("Send: Env 4", Some(v::ModSource::Env4)),
        ("Send: LFO", Some(v::ModSource::Lfo)),
        ("Send: LFO 2", Some(v::ModSource::Lfo2)),
        ("Send: LFO 3", Some(v::ModSource::Lfo3)),
        ("Send: LFO 4", Some(v::ModSource::Lfo4)),
    ];
    let w = 0.18 * ui.available_width();
    let h = 0.032 * ui.available_height();
    let top = menu.pos + vec2(-w / 2.0, h);
    let r = Rect::from_min_size(top, vec2(w, h * items.len() as f32 + 2.0 * 6.0));
    p.rect_filled(r, 6.0, Color32::from_rgb(0x2e, 0x34, 0x3b));
    p.rect_stroke(r, 6.0, stroke(1.0, Color32::from_rgb(0x55, 0x5a, 0x60)), egui::StrokeKind::Inside);
    for (i, (name, source)) in items.iter().enumerate() {
        let item_r = Rect::from_min_size(pos2(top.x + 6.0, top.y + 6.0 + i as f32 * h), vec2(w - 12.0, h));
        let resp = ui.interact(item_r, ui.id().with(("knob menu", menu.index, i)), Sense::click());
        let hover = resp.hovered();
        if hover {
            p.rect_filled(item_r, 3.0, Color32::from_rgb(0x3d, 0x44, 0x4d));
        }
        p.text(item_r.left_center() + vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, *name, egui::FontId::proportional(0.5 * h), TEXT);
        if resp.clicked() {
            match source {
                None => changed.push((menu.index, v::DEFAULTS[menu.index])),
                Some(source) => assign_route(params, menu.index, *source, changed),
            }
            break;
        }
    }
    // Closing on a press elsewhere.
    let _ = ui.interact(ui.max_rect(), ui.id().with(("knob menu", menu.index, "close")), Sense::click());
}

/// Gives `dest` a matrix route from `source` at full depth, on the first row that is still off.
fn assign_route(params: &mut Vec<f32>, dest: usize, source: v::ModSource, changed: &mut Vec<(usize, f32)>) {
    let row = (0..v::MATRIX_ROWS)
        .find(|&r| v::source_of(params[v::MATRIX_SOURCE[r]]) == v::ModSource::None)
        .unwrap_or(0);
    let source_value = source as usize as f32 / (v::SOURCES - 1) as f32;
    let dest_value = v::DEST_PARAMS
        .iter()
        .position(|&p| p == dest)
        .map(|i| i as f32 / (v::DESTINATIONS - 1) as f32)
        .unwrap_or(0.0);
    changed.push((v::MATRIX_SOURCE[row], source_value));
    changed.push((v::MATRIX_DEST[row], dest_value));
    changed.push((v::MATRIX_AMOUNT[row], 1.0));
}

/// The oscillator wave preview: the wavetable frame the frame knob reads, straight from the engine's table.
fn table_wave_points(table: &Wavetable, frame: f32, r: Rect) -> Vec<Pos2> {
    let frames = table.data().num_frames;
    let index = (frame.clamp(0.0, 1.0) * (frames as f32 - 1.0)).round() as usize;
    let wave = &table.data().wave_data[index];
    let n = wave.len();
    let mid = r.center().y;
    let amp = r.height() * 0.42;
    (0..=96)
        .map(|i| {
            let pos = i as f32 / 96.0 * n as f32;
            let i0 = pos as usize;
            let frac = pos - i0 as f32;
            let v = wave[i0 % n] + (wave[(i0 + 1) % n] - wave[i0 % n]) * frac;
            pos2(r.left() + i as f32 / 96.0 * r.width(), mid - v * amp)
        })
        .collect()
}

/// The filter's response curve, shaped by the style: a low-pass for the two dB slopes, notches, a peak and a shelf.
fn filter_points(r: Rect, cut: f32, res: f32, style: f32) -> Vec<Pos2> {
    let top = r.top() + r.height() * 0.15;
    let bottom = r.bottom();
    let cut_x = r.left() + (0.12 + 0.72 * cut) * r.width();
    let peak = top - res * (bottom - top) * 0.4;
    let style_kind = (style * 5.0).round() as usize;
    (0..=40)
        .map(|i| {
            let x = r.left() + (i as f32 / 40.0) * r.width();
            let rel = ((x - cut_x) / (r.width() * 0.07)).clamp(-4.0, 4.0);
            let g = (-(rel * rel)).exp();
            let y = match style_kind {
                // The notch styles dip at the cutoff and recover either side.
                2 | 3 => top + (bottom - top) * (1.0 - g * 0.85),
                // The peak style rings at the cutoff like a resonant band.
                4 => {
                    let base = top + (bottom - top) * 0.45;
                    base - (bottom - top) * (0.1 + 0.35 * res) * g
                }
                // The shelf boosts above the cutoff.
                5 => {
                    let above = (x >= cut_x) as usize as f32;
                    let edge = if x >= cut_x {
                        top + (bottom - top) * 0.25 * g
                    } else {
                        bottom - (bottom - top) * 0.75 * (1.0 - g)
                    };
                    (1.0 - above) * bottom + above * (top + 0.35 * (bottom - top) * 0.0) + edge * above
                }
                // The low-pass slopes: a resonance peak then a fall.
                _ => {
                    if x <= cut_x {
                        peak + (top - peak) * (1.0 - g)
                    } else {
                        top + (bottom - top) * ((x - cut_x) / (r.width() * 0.7)).min(1.0)
                    }
                }
            };
            pos2(x, y)
        })
        .collect()
}

/// The envelope curve: rise, fall to the sustain, hold, release.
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
