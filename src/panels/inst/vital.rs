//! Vital (`flm_audio::vital_synth`), UIHeight 20.5 U: a tab strip over eight pages — OSC 1/2/3, FILTER, ENV, LFO,
//! VOICE and MATRIX — one section a page. The curve grids are tall; the ENV and LFO pages pick their envelope or LFO
//! with a switcher above the grid, the ENV curve's attack/decay/sustain/release handles drag, and the LFO wave drags
//! (left/right the rate, up/down the first LFO's amount). Rows hold up to four controls of 3.5 U (menus where the
//! parameter has one), and the matrix's eight routes sit two a line, each a source menu, a destination menu and an
//! amount knob.

use eframe::egui::{Align2, Color32, Id, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2};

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

/// The tab strip's pages.
const TABS: &str = "OSC 1 · OSC 2 · OSC 3 · FILTER · ENV · LFO · VOICE · MATRIX";

/// The envelope switcher's setting key: its spinner's id.
const ENV_SWITCH: u32 = 43;
/// The LFO switcher's setting key: its spinner's id.
const LFO_SWITCH: u32 = 65;

/// The four envelopes the ENV page switches between, a name and its attack/decay/sustain/release params.
const ENV_NAMES: [&str; 4] = ["Amp", "Flt", "Env 3", "Env 4"];
const ENV_PARAMS: [[usize; 4]; 4] = [
    [AMP_ATTACK, AMP_DECAY, AMP_SUSTAIN, AMP_RELEASE],
    [FILTER_ATTACK, FILTER_DECAY, FILTER_SUSTAIN, FILTER_RELEASE],
    [ENV3_ATTACK, ENV3_DECAY, ENV3_SUSTAIN, ENV3_RELEASE],
    [ENV4_ATTACK, ENV4_DECAY, ENV4_SUSTAIN, ENV4_RELEASE],
];

/// The four LFOs the LFO page switches between, a name and its wave/rate/beats params.
const LFO_NAMES: [&str; 4] = ["LFO 1", "LFO 2", "LFO 3", "LFO 4"];
const LFO_TRIPLES: [[usize; 3]; 4] = [
    [LFO_WAVE, LFO_RATE, LFO_BEATS],
    [LFO2_WAVE, LFO2_RATE, LFO2_BEATS],
    [LFO3_WAVE, LFO3_RATE, LFO3_BEATS],
    [LFO4_WAVE, LFO4_RATE, LFO4_BEATS],
];

/// One oscillator page: the wave preview, then the frame/morph row, the distortion/unison row and the detune-power
/// and stack row. `base` is the first of the eleven ids, `frame` the oscillator's frame parameter.
fn osc_page(
    base: u32,
    tab: usize,
    frame: usize,
    morph: usize,
    morph_amt: usize,
    level: usize,
    distortion: usize,
    distortion_amt: usize,
    unison: usize,
    detune: usize,
    detune_power: usize,
    stack: usize,
    draw: crate::panels::Draw,
    amount_text: fn(&[f32], f32) -> String,
) -> Part {
    vstack([
        display(base).h(Size::U(2.5)).draw(draw),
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
            display(35).h(Size::U(2.5)).draw(filter_curve),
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
        // ENV: the switcher, the selected envelope's draggable curve, then all four A/D/S/R rows.
        vstack([
            hstack([spinner(ENV_SWITCH, "Env").items(&ENV_NAMES).w(Size::U(4.0))]).h(Size::U(0.9)),
            display(44).h(Size::U(3.5)).draw(env_grid),
            env_row(45, "Amp", AMP_ATTACK, AMP_DECAY, AMP_SUSTAIN, AMP_RELEASE).show(Show::Setting(ENV_SWITCH, 0)).h(Size::U(2.62)),
            env_row(50, "Flt", FILTER_ATTACK, FILTER_DECAY, FILTER_SUSTAIN, FILTER_RELEASE).show(Show::Setting(ENV_SWITCH, 1)).h(Size::U(2.62)),
            env_row(55, "Env 3", ENV3_ATTACK, ENV3_DECAY, ENV3_SUSTAIN, ENV3_RELEASE).show(Show::Setting(ENV_SWITCH, 2)).h(Size::U(2.62)),
            env_row(60, "Env 4", ENV4_ATTACK, ENV4_DECAY, ENV4_SUSTAIN, ENV4_RELEASE).show(Show::Setting(ENV_SWITCH, 3)).h(Size::U(2.62)),
        ])
        .show(Show::Tab(4)),
        // LFO: the switcher, the selected LFO's draggable wave, then the five rows.
        vstack([
            hstack([spinner(LFO_SWITCH, "LFO").items(&LFO_NAMES).w(Size::U(4.0))]).h(Size::U(0.9)),
            display(66).h(Size::U(3.0)).draw(lfo_grid),
            lfo_row(67, "LFO 1", LFO_WAVE, LFO_RATE, LFO_BEATS).show(Show::Setting(LFO_SWITCH, 0)).h(Size::U(2.62)),
            hstack([
                vknob(71, "Amt").p(LFO_AMOUNT),
                vknob(72, "Fade").p(LFO_FADE),
                menu_button(73, "Mode").p(LFO_SYNC),
                toggle(74, "Audio").p(LFO_AUDIO_RATE),
            ])
            .show(Show::Setting(LFO_SWITCH, 0))
            .h(Size::U(2.62)),
            lfo_row(75, "LFO 2", LFO2_WAVE, LFO2_RATE, LFO2_BEATS).show(Show::Setting(LFO_SWITCH, 1)).h(Size::U(2.62)),
            lfo_row(79, "LFO 3", LFO3_WAVE, LFO3_RATE, LFO3_BEATS).show(Show::Setting(LFO_SWITCH, 2)).h(Size::U(2.62)),
            lfo_row(83, "LFO 4", LFO4_WAVE, LFO4_RATE, LFO4_BEATS).show(Show::Setting(LFO_SWITCH, 3)).h(Size::U(2.62)),
        ])
        .show(Show::Tab(5)),
        // VOICE: the keyboard row and the FM/RM amounts.
        vstack([
            hstack([
                vknob(87, "Bend").p(PITCH_BEND),
                vknob(88, "Portamento").p(PORTAMENTO),
                vknob(89, "Transpose").p(TRANSPOSE),
            ])
            .h(Size::U(2.62)),
            hstack([
                vknob(90, "FM").p(FM_AMOUNT),
                vknob(91, "RM").p(RM_AMOUNT),
                vknob(92, "FM Ratio").p(FM_RATIO),
            ])
            .h(Size::U(2.62)),
        ])
        .show(Show::Tab(6)),
        // MATRIX: the eight routes, two a line.
        vstack([
            matrix_line(93, "1", 0, "5", 4).h(Size::U(2.62)),
            matrix_line(101, "2", 1, "6", 5).h(Size::U(2.62)),
            matrix_line(109, "3", 2, "7", 6).h(Size::U(2.62)),
            matrix_line(117, "4", 3, "8", 7).h(Size::U(2.62)),
        ])
        .show(Show::Tab(7)),
    ]))
    .hook(vital_hook),
    )
}

/// A knob that shows its modulation: [`vital_modulation`] adds the matrix's routes onto the drawn value, and a drag
/// moves the param itself, so the needle never fights the LFO or envelope.
fn vknob(id: u32, label: &'static str) -> Part {
    knob(id, label).mod_fn(vital_modulation)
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

/// The LFO's value at `time`: a square wave at the rate knob, or at the beat division at the song tempo — the panel's
/// preview squares the LFO the same way the engine's source does.
fn lfo_preview(rate: f32, beats: f32, time: f32, tempo: f64) -> f32 {
    let frequency = if beats > 1e-3 {
        (tempo as f32 / 60.0) / lfo_beat_seconds(beats)
    } else {
        lfo_rate(rate)
    };
    (time * frequency * std::f32::consts::TAU).sin().signum()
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

/// The oscillator's wavetable preview, doubling as Vital's draw tool: the shape the frame knob points at, as the morph
/// amount shapes it, and the user drags on it to draw a new waveform. A drag reshapes the samples under the pointer (a
/// short taper so a finger paints a smooth line); on release the drawn wave is left in [`PanelState::waveform`] for the
/// rack to send to the audio.
fn wave_draw(
    ui: &mut Ui,
    cx: &UiCtx,
    id: Id,
    r: Rect,
    module: &mut ModuleInstance,
    _state: &mut PanelState,
    frame_param: usize,
    kind_param: usize,
    morph_param: usize,
    osc: usize,
) -> Vec<usize> {
    let n = 256;
    let frame = module.params[frame_param];
    let morph = module.params[morph_param];
    // The drawn wave in −1…1, remembered while the frame and the morph amount are unchanged; it starts as the shape
    // the frame shows at the morph. The morph is part of the key: a knob turn must re-shape the preview, or a drawn
    // wave would stick at what it looked like when it was drawn.
    let key = id.with("drawn wave");
    let (stored, mut wave): ((f32, f32), Vec<f32>) = ui
        .data_mut(|d| d.get_persisted::<((f32, f32), Vec<f32>)>(key))
        .unwrap_or(((f32::NAN, f32::NAN), Vec::new()));
    if stored != (frame, morph) || wave.len() != n {
        wave = shape_samples(frame, morph, module.params[kind_param], n);
    }
    let resp = ui.interact(r, id.with("wave draw"), Sense::click_and_drag());
    if resp.dragged() && let Some(p) = resp.interact_pointer_pos() {
        let t = ((p.x - r.left()) / r.width()).clamp(0.0, 1.0);
        let amp = 1.0 - 2.0 * ((p.y - r.top()) / r.height()).clamp(0.0, 1.0);
        let at = (t * (n - 1) as f32).round() as usize;
        for k in at.saturating_sub(2)..=(at + 2).min(n - 1) {
            let falloff = (1.0 - (k as f32 - at as f32).abs() / 3.0).max(0.0);
            wave[k] += (amp - wave[k]) * falloff * 0.6;
        }
        ui.data_mut(|d| d.insert_persisted(key, ((frame, morph), wave.clone())));
    }
    if resp.drag_stopped() {
        crate::panels::push_waveform(ui.ctx(), module.instance_id, osc, wave.clone());
    }
    let h = r.height();
    let y = |v: f32| r.top() + (0.5 - v.clamp(-1.0, 1.0) * 0.45) * h;
    let mut points = Vec::with_capacity(n);
    for (i, &v) in wave.iter().enumerate() {
        let t = i as f32 / (n - 1) as f32;
        points.push(pos2(r.left() + t * r.width(), y(v)));
    }
    let px = 1.0 / cx.m.ppp();
    filled_curve(ui, &points, r.bottom(), VIOLET.gamma_multiply(0.15), VIOLET, px);
    Vec::new()
}

/// The shape the frame knob shows, as `n` samples in −1…1, the same approximation the display drew. `morph` is the
/// engine's amount and `kind` the morph menu value: the bipolar kinds map around the centre (`(v − 0.5) · 2`, identity
/// at 0.5) so the preview rests where the engine rests, the rest pass straight through.
fn shape_samples(frame: f32, morph: f32, kind: f32, n: usize) -> Vec<f32> {
    let morph = if morph_bipolar(morph_of(kind)) { (morph - 0.5) * 2.0 } else { morph };
    let idx = (frame * 214.0).round() as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / (n - 1) as f32;
            let v = if idx < 64 {
                (t * std::f32::consts::TAU).sin()
            } else if idx < 107 {
                1.0 - 2.0 * (t - 0.5).abs()
            } else if idx < 150 {
                if t < 0.5 { 1.0 } else { -1.0 }
            } else if idx < 193 {
                if t < 0.3 { 1.0 } else { -1.0 }
            } else {
                1.0 - 2.0 * t
            };
            (v + 0.1 * morph * (3.0 * t * std::f32::consts::TAU).sin()).clamp(-1.0, 1.0)
        })
        .collect()
}

fn osc1_wave(ui: &mut Ui, cx: &UiCtx, id: Id, r: Rect, module: &mut ModuleInstance, state: &mut PanelState, _ink: Color32) -> Vec<usize> {
    wave_draw(ui, cx, id, r, module, state, OSC_FRAME, OSC_MORPH, OSC_MORPH_AMOUNT, 0)
}

fn osc2_wave(ui: &mut Ui, cx: &UiCtx, id: Id, r: Rect, module: &mut ModuleInstance, state: &mut PanelState, _ink: Color32) -> Vec<usize> {
    wave_draw(ui, cx, id, r, module, state, OSC2_FRAME, OSC2_MORPH, OSC2_MORPH_AMOUNT, 1)
}

fn osc3_wave(ui: &mut Ui, cx: &UiCtx, id: Id, r: Rect, module: &mut ModuleInstance, state: &mut PanelState, _ink: Color32) -> Vec<usize> {
    wave_draw(ui, cx, id, r, module, state, OSC3_FRAME, OSC3_MORPH, OSC3_MORPH_AMOUNT, 2)
}

/// The envelope curve of the switcher's envelope: draggable attack, decay, sustain and release handles, the
/// envelope's name in the corner.
fn env_grid(
    ui: &mut Ui,
    cx: &UiCtx,
    id: Id,
    r: Rect,
    module: &mut ModuleInstance,
    state: &mut PanelState,
    _ink: Color32,
) -> Vec<usize> {
    let sel = state.settings.get(&ENV_SWITCH).copied().unwrap_or(0.0).round() as usize;
    let (name, params) = (ENV_NAMES[sel.min(ENV_NAMES.len() - 1)], ENV_PARAMS[sel.min(ENV_PARAMS.len() - 1)]);
    let (a, d, s, rel) = (
        module.params[params[0]],
        module.params[params[1]],
        module.params[params[2]],
        module.params[params[3]],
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
                    module.params[params[0]] = a;
                    changed.push(params[0]);
                }
                // The knee: its x is the decay time, its height the sustain.
                1 => {
                    let d = ((px_pos - ax - 0.1) / 0.08).clamp(0.0, 1.0);
                    let s = py_pos.clamp(0.0, 1.0);
                    module.params[params[1]] = d;
                    module.params[params[2]] = s;
                    changed.push(params[1]);
                    changed.push(params[2]);
                }
                // The release end: its x is the release time.
                _ => {
                    let rel = ((px_pos - sx - 0.1) / 0.12).clamp(0.0, 1.0);
                    module.params[params[3]] = rel;
                    changed.push(params[3]);
                }
            }
        }
    }
    ui.painter().text(pos2(r.left() + 0.02 * r.width(), r.top() + 0.1 * r.height()), Align2::LEFT_CENTER, name, eframe::egui::FontId::proportional(0.22 * r.height()), GRAY);
    filled_curve(ui, &points, r.bottom(), TEAL.gamma_multiply(0.18), TEAL, px);
    for handle in handles {
        ui.painter().circle_filled(handle, 5.0 * px * 2.0, TEAL);
    }
    changed
}

/// One LFO wave, its shape taken from the wave menu.
fn lfo_shape(wave: usize, t: f32) -> f32 {
    match wave {
        0 => 0.5 + 0.5 * (t * std::f32::consts::TAU).sin(), // Sine
        1 => 1.0 - 2.0 * (t - 0.5).abs(),                   // Triangle
        2 => {
            if t < 0.5 {
                1.0
            } else {
                0.0
            }
        } // Square
        3 => t, // Saw
        4 => 1.0 - t, // Ramp
        _ => {
            let k = (t * 8.0).floor() as u32;
            ((k.wrapping_mul(2_654_435_761) >> 16) & 0xffff) as f32 / 65535.0
        }
    }
}

/// The switcher's LFO wave with a draggable surface: left/right moves the rate, up/down the first LFO's amount.
fn lfo_grid(
    ui: &mut Ui,
    cx: &UiCtx,
    id: Id,
    r: Rect,
    module: &mut ModuleInstance,
    state: &mut PanelState,
    _ink: Color32,
) -> Vec<usize> {
    let sel = state.settings.get(&LFO_SWITCH).copied().unwrap_or(0.0).round() as usize;
    let (name, triple) = (LFO_NAMES[sel.min(LFO_NAMES.len() - 1)], LFO_TRIPLES[sel.min(LFO_TRIPLES.len() - 1)]);
    let wave_v = module.params[triple[0]];
    let wave_idx = (wave_v * 6.0).round() as usize;
    let custom = wave_idx >= 6;
    // The drawn curve in −1…1, remembered while the wave stays Custom; a preset resets it.
    let n = 256;
    let key = id.with(("lfo curve", sel));
    let (stored_v, mut curve): (f32, Vec<f32>) = ui
        .data_mut(|d| d.get_persisted::<(f32, Vec<f32>)>(key))
        .unwrap_or((f32::NAN, Vec::new()));
    if !custom || (stored_v - wave_v).abs() > 1e-4 || curve.len() != n {
        curve = (0..n).map(|i| lfo_shape(wave_idx.min(5), i as f32 / n as f32)).collect();
    }
    let h = r.height();
    let y = |v: f32| r.bottom() - (0.5 + 0.45 * v) * h;
    let mut points = Vec::with_capacity(n + 1);
    for (i, &v) in curve.iter().enumerate() {
        points.push(pos2(r.left() + i as f32 / (n - 1) as f32 * r.width(), y(v)));
    }
    let px = 1.0 / cx.m.ppp();
    let mut changed = Vec::new();
    // The curve editor: press and drag to draw the LFO's cycle, like Vital's LFO editor.
    let resp = ui.interact(r, id.with("lfo curve draw"), Sense::click_and_drag());
    if resp.is_pointer_button_down_on()
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let t = ((pos.x - r.left()) / r.width()).clamp(0.0, 1.0);
        let target = (((r.bottom() - pos.y) / h - 0.5) / 0.45).clamp(-1.0, 1.0);
        let center = (t * (n - 1) as f32).round() as usize;
        let radius = n / 16;
        for i in center.saturating_sub(radius)..=(center + radius).min(n - 1) {
            let d = (i as f32 - center as f32).abs() / radius as f32;
            let w = (1.0 - d).max(0.0) * 0.6;
            curve[i] += (target - curve[i]) * w;
        }
        if !custom {
            // Drawing switches the wave to Custom: the drawn cycle becomes the source.
            module.params[triple[0]] = 1.0;
            changed.push(triple[0]);
        }
        ui.data_mut(|d| d.insert_persisted(key, (module.params[triple[0]], curve.clone())));
        if resp.drag_stopped() {
            crate::panels::push_lfo_waveform(ui.ctx(), module.instance_id, sel, curve.clone());
        }
    }
    ui.painter().text(pos2(r.left() + 0.02 * r.width(), r.top() + 0.1 * r.height()), Align2::LEFT_CENTER, name, eframe::egui::FontId::proportional(0.22 * r.height()), GRAY);
    ui.painter().text(pos2(r.right() - 0.02 * r.width(), r.bottom() - 0.06 * r.height()), Align2::RIGHT_BOTTOM, "drag: draw the curve", eframe::egui::FontId::proportional(0.16 * r.height()), GRAY);
    filled_curve(ui, &points, r.bottom(), TEAL.gamma_multiply(0.18), TEAL, px);
    changed
}

/// The filter's response curve: a low-pass slope for the two ladder styles, a notch for the notch styles, a peak
/// ring for the peak and a shelf for the shelving style, each with a resonance bump at the cutoff.
fn filter_curve(ui: &mut Ui, cx: &UiCtx, _id: Id, r: Rect, module: &mut ModuleInstance, _state: &mut PanelState, _ink: Color32) -> Vec<usize> {
    let (cut, res, style, model) = (
        module.params[FILTER_CUTOFF],
        module.params[FILTER_RESONANCE],
        module.params[FILTER_STYLE],
        module.params[FILTER_MODEL],
    );
    let top = r.top() + r.height() * 0.18;
    let bottom = r.bottom();
    let cut_x = r.left() + (0.12 + 0.72 * cut) * r.width();
    let s = (style * 5.0).round() as usize;
    let m = (model * 7.0).round() as usize;
    let n = 48;
    let mut points = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let x = r.left() + (i as f32 / n as f32) * r.width();
        let t = i as f32 / n as f32;
        let y = match m {
            // Formant: three vowel bumps, slid by the cutoff and brightened by the resonance.
            5 => {
                let bump = |center: f32| (-((t - center) / 0.07).powi(2)).exp();
                top + (bottom - top)
                    * (0.6 * bump(0.25 + 0.2 * cut) + 0.9 * bump(0.5 + 0.2 * cut) + 0.5 * bump(0.75 + 0.2 * cut))
                        .min(1.0)
            }
            // Comb: evenly spaced teeth, denser with the cutoff, deeper with the resonance.
            6 => {
                let teeth = (4.0 + 8.0 * cut).max(4.0);
                let phase = (t * teeth * 2.0 * std::f32::consts::PI).cos();
                top + (bottom - top) * (0.5 + 0.5 * phase * (0.6 + 0.4 * res))
            }
            // Phase: marching notches, deepening with the resonance.
            7 => {
                let notches = (3.0 + 6.0 * cut).max(3.0);
                let dip = 1.0 - (-((((t * notches + 0.5) % 1.0) - 0.5) / 0.06).powi(2)).exp();
                top + (bottom - top) * dip * (0.5 + 0.5 * res)
            }
            // The low-pass models keep the style's curve.
            _ => match s {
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
            },
        };
        points.push(pos2(x, y));
    }
    let px = 1.0 / cx.m.ppp();
    let ink = GRAY.gamma_multiply(0.8);
    ui.painter().add(Shape::line(points, Stroke::new(px, ink)));
    Vec::new()
}

/// Switching a morph mode recentres its amount to the kind's resting spot: 0 for the unipolar kinds, the centre for
/// the bipolar ones.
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

#[cfg(test)]
pub const REFERENCE: Reference = Reference {
    size: [14.0, 11.75],
    settings: &[(43, 0.0), (65, 0.0)],
    cases: &[
        Case {
            name: "OSC 1",
            tab: 0,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(2, Widget::Display, "", [0.0, 1.25, 14.0, 2.5]).h(Size::U(2.5)),
                row(3, Widget::Knob, "Frame", [0.0, 3.75, 3.5, 2.62]).p(1),
                row(4, Widget::MenuButton, "Morph", [3.5, 3.75, 3.5, 2.62]).p(23),
                row(5, Widget::Knob, "Morph Amt", [7.0, 3.75, 3.5, 2.62]).p(24).value("0 %"),
                row(6, Widget::Knob, "Level", [10.5, 3.75, 3.5, 2.62]).p(6),
                row(7, Widget::MenuButton, "Distort", [0.0, 6.37, 3.5, 2.62]).p(4),
                row(8, Widget::Knob, "Dist Amt", [3.5, 6.37, 3.5, 2.62]).p(5),
                row(9, Widget::Knob, "Unison", [7.0, 6.37, 3.5, 2.62]).p(2),
                row(10, Widget::Knob, "Detune", [10.5, 6.37, 3.5, 2.62]).p(3),
                row(11, Widget::Knob, "Detune Power", [0.0, 8.99, 7.0, 2.62]).w(Size::U(7.0)).p(36),
                row(12, Widget::MenuButton, "Stack", [7.0, 8.99, 7.0, 2.62]).w(Size::U(7.0)).p(37),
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
                row(13, Widget::Display, "", [0.0, 1.25, 14.0, 2.5]).h(Size::U(2.5)),
                row(14, Widget::Knob, "Frame", [0.0, 3.75, 3.5, 2.62]).p(47),
                row(15, Widget::MenuButton, "Morph", [3.5, 3.75, 3.5, 2.62]).p(53),
                row(16, Widget::Knob, "Morph Amt", [7.0, 3.75, 3.5, 2.62]).p(54).value("0 %"),
                row(17, Widget::Knob, "Level", [10.5, 3.75, 3.5, 2.62]).p(52),
                row(18, Widget::MenuButton, "Distort", [0.0, 6.37, 3.5, 2.62]).p(50),
                row(19, Widget::Knob, "Dist Amt", [3.5, 6.37, 3.5, 2.62]).p(51),
                row(20, Widget::Knob, "Unison", [7.0, 6.37, 3.5, 2.62]).p(48),
                row(21, Widget::Knob, "Detune", [10.5, 6.37, 3.5, 2.62]).p(49),
                row(22, Widget::Knob, "Detune Power", [0.0, 8.99, 7.0, 2.62]).w(Size::U(7.0)).p(55),
                row(23, Widget::MenuButton, "Stack", [7.0, 8.99, 7.0, 2.62]).w(Size::U(7.0)).p(56),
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
                row(24, Widget::Display, "", [0.0, 1.25, 14.0, 2.5]).h(Size::U(2.5)),
                row(25, Widget::Knob, "Frame", [0.0, 3.75, 3.5, 2.62]).p(57),
                row(26, Widget::MenuButton, "Morph", [3.5, 3.75, 3.5, 2.62]).p(63),
                row(27, Widget::Knob, "Morph Amt", [7.0, 3.75, 3.5, 2.62]).p(64).value("0 %"),
                row(28, Widget::Knob, "Level", [10.5, 3.75, 3.5, 2.62]).p(62),
                row(29, Widget::MenuButton, "Distort", [0.0, 6.37, 3.5, 2.62]).p(60),
                row(30, Widget::Knob, "Dist Amt", [3.5, 6.37, 3.5, 2.62]).p(61),
                row(31, Widget::Knob, "Unison", [7.0, 6.37, 3.5, 2.62]).p(58),
                row(32, Widget::Knob, "Detune", [10.5, 6.37, 3.5, 2.62]).p(59),
                row(33, Widget::Knob, "Detune Power", [0.0, 8.99, 7.0, 2.62]).w(Size::U(7.0)).p(65),
                row(34, Widget::MenuButton, "Stack", [7.0, 8.99, 7.0, 2.62]).w(Size::U(7.0)).p(66),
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
                row(35, Widget::Display, "", [0.0, 1.25, 14.0, 2.5]).h(Size::U(2.5)),
                row(36, Widget::MenuButton, "Model", [0.0, 3.75, 4.66, 2.62]).p(34),
                row(37, Widget::MenuButton, "Style", [4.66, 3.75, 4.67, 2.62]).p(10),
                row(38, Widget::Knob, "Env Amt", [9.33, 3.75, 4.67, 2.62]).p(11),
                row(39, Widget::Knob, "Cut", [0.0, 6.37, 3.5, 2.62]).p(7),
                row(40, Widget::Knob, "Res", [3.5, 6.37, 3.5, 2.62]).p(8),
                row(41, Widget::Knob, "Mix", [7.0, 6.37, 3.5, 2.62]).p(9),
                row(42, Widget::Knob, "Key Trk", [10.5, 6.37, 3.5, 2.62]).p(44),
            ],
        },
        Case {
            name: "Amp",
            tab: 4,
            params: &[],
            settings: &[(43, 0.0), (65, 0.0)],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(43, Widget::Spinner, "Env", [0.0, 1.25, 4.0, 0.9]).w(Size::U(4.0)).items("Amp · Flt · Env 3 · Env 4"),
                row(44, Widget::Display, "", [0.0, 2.15, 14.0, 3.5]).h(Size::U(3.5)),
                row(45, Widget::Text, "Amp", [0.0, 5.65, 1.2, 2.62]).w(Size::U(1.2)),
                row(46, Widget::Knob, "A", [1.2, 5.65, 3.2, 2.62]).p(12),
                row(47, Widget::Knob, "D", [4.4, 5.65, 3.2, 2.62]).p(13),
                row(48, Widget::Knob, "S", [7.6000000000000005, 5.65, 3.2, 2.62]).p(14),
                row(49, Widget::Knob, "R", [10.8, 5.65, 3.2, 2.62]).p(15),
            ],
        },
        Case {
            name: "Flt",
            tab: 4,
            params: &[],
            settings: &[(43, 1.0), (65, 0.0)],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(43, Widget::Spinner, "Env", [0.0, 1.25, 4.0, 0.9]).w(Size::U(4.0)).items("Amp · Flt · Env 3 · Env 4"),
                row(44, Widget::Display, "", [0.0, 2.15, 14.0, 3.5]).h(Size::U(3.5)),
                row(50, Widget::Text, "Flt", [0.0, 5.65, 1.2, 2.62]).w(Size::U(1.2)),
                row(51, Widget::Knob, "A", [1.2, 5.65, 3.2, 2.62]).p(16),
                row(52, Widget::Knob, "D", [4.4, 5.65, 3.2, 2.62]).p(17),
                row(53, Widget::Knob, "S", [7.6000000000000005, 5.65, 3.2, 2.62]).p(18),
                row(54, Widget::Knob, "R", [10.8, 5.65, 3.2, 2.62]).p(19),
            ],
        },
        Case {
            name: "Env 3",
            tab: 4,
            params: &[],
            settings: &[(43, 2.0), (65, 0.0)],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(43, Widget::Spinner, "Env", [0.0, 1.25, 4.0, 0.9]).w(Size::U(4.0)).items("Amp · Flt · Env 3 · Env 4"),
                row(44, Widget::Display, "", [0.0, 2.15, 14.0, 3.5]).h(Size::U(3.5)),
                row(55, Widget::Text, "Env 3", [0.0, 5.65, 1.2, 2.62]).w(Size::U(1.2)),
                row(56, Widget::Knob, "A", [1.2, 5.65, 3.2, 2.62]).p(82),
                row(57, Widget::Knob, "D", [4.4, 5.65, 3.2, 2.62]).p(83),
                row(58, Widget::Knob, "S", [7.6000000000000005, 5.65, 3.2, 2.62]).p(84),
                row(59, Widget::Knob, "R", [10.8, 5.65, 3.2, 2.62]).p(85),
            ],
        },
        Case {
            name: "Env 4",
            tab: 4,
            params: &[],
            settings: &[(43, 3.0), (65, 0.0)],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(43, Widget::Spinner, "Env", [0.0, 1.25, 4.0, 0.9]).w(Size::U(4.0)).items("Amp · Flt · Env 3 · Env 4"),
                row(44, Widget::Display, "", [0.0, 2.15, 14.0, 3.5]).h(Size::U(3.5)),
                row(60, Widget::Text, "Env 4", [0.0, 5.65, 1.2, 2.62]).w(Size::U(1.2)),
                row(61, Widget::Knob, "A", [1.2, 5.65, 3.2, 2.62]).p(86),
                row(62, Widget::Knob, "D", [4.4, 5.65, 3.2, 2.62]).p(87),
                row(63, Widget::Knob, "S", [7.6000000000000005, 5.65, 3.2, 2.62]).p(88),
                row(64, Widget::Knob, "R", [10.8, 5.65, 3.2, 2.62]).p(89),
            ],
        },

        Case {
            name: "LFO 1",
            tab: 5,
            params: &[],
            settings: &[(43, 0.0), (65, 0.0)],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(65, Widget::Spinner, "LFO", [0.0, 1.25, 4.0, 0.9]).w(Size::U(4.0)).items("LFO 1 · LFO 2 · LFO 3 · LFO 4"),
                row(66, Widget::Display, "", [0.0, 2.15, 14.0, 3.0]).h(Size::U(3.0)),
                row(67, Widget::Text, "LFO 1", [0.0, 5.15, 1.2, 2.62]).w(Size::U(1.2)),
                row(68, Widget::MenuButton, "Wave", [1.2, 5.15, 4.26, 2.62]).p(35),
                row(69, Widget::Knob, "Rate", [5.46, 5.15, 4.27, 2.62]).p(20),
                row(70, Widget::MenuButton, "Beats", [9.73, 5.15, 4.27, 2.62]).p(99),
                row(71, Widget::Knob, "Amt", [0.0, 7.77, 3.5, 2.62]).p(21),
                row(72, Widget::Knob, "Fade", [3.5, 7.77, 3.5, 2.62]).p(22),
                row(73, Widget::MenuButton, "Mode", [7.0, 7.77, 3.5, 2.62]).p(43),
                row(74, Widget::Toggle, "Audio", [10.5, 7.77, 3.5, 2.62]).p(46),
            ],
        },
        Case {
            name: "LFO 2",
            tab: 5,
            params: &[],
            settings: &[(43, 0.0), (65, 1.0)],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(65, Widget::Spinner, "LFO", [0.0, 1.25, 4.0, 0.9]).w(Size::U(4.0)).items("LFO 1 · LFO 2 · LFO 3 · LFO 4"),
                row(66, Widget::Display, "", [0.0, 2.15, 14.0, 3.0]).h(Size::U(3.0)),
                row(75, Widget::Text, "LFO 2", [0.0, 5.15, 1.2, 2.62]).w(Size::U(1.2)),
                row(76, Widget::MenuButton, "Wave", [1.2, 5.15, 4.26, 2.62]).p(90),
                row(77, Widget::Knob, "Rate", [5.46, 5.15, 4.27, 2.62]).p(91),
                row(78, Widget::MenuButton, "Beats", [9.73, 5.15, 4.27, 2.62]).p(92),
            ],
        },
        Case {
            name: "LFO 3",
            tab: 5,
            params: &[],
            settings: &[(43, 0.0), (65, 2.0)],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(65, Widget::Spinner, "LFO", [0.0, 1.25, 4.0, 0.9]).w(Size::U(4.0)).items("LFO 1 · LFO 2 · LFO 3 · LFO 4"),
                row(66, Widget::Display, "", [0.0, 2.15, 14.0, 3.0]).h(Size::U(3.0)),
                row(79, Widget::Text, "LFO 3", [0.0, 5.15, 1.2, 2.62]).w(Size::U(1.2)),
                row(80, Widget::MenuButton, "Wave", [1.2, 5.15, 4.26, 2.62]).p(93),
                row(81, Widget::Knob, "Rate", [5.46, 5.15, 4.27, 2.62]).p(94),
                row(82, Widget::MenuButton, "Beats", [9.73, 5.15, 4.27, 2.62]).p(95),
            ],
        },
        Case {
            name: "LFO 4",
            tab: 5,
            params: &[],
            settings: &[(43, 0.0), (65, 3.0)],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(65, Widget::Spinner, "LFO", [0.0, 1.25, 4.0, 0.9]).w(Size::U(4.0)).items("LFO 1 · LFO 2 · LFO 3 · LFO 4"),
                row(66, Widget::Display, "", [0.0, 2.15, 14.0, 3.0]).h(Size::U(3.0)),
                row(83, Widget::Text, "LFO 4", [0.0, 5.15, 1.2, 2.62]).w(Size::U(1.2)),
                row(84, Widget::MenuButton, "Wave", [1.2, 5.15, 4.26, 2.62]).p(96),
                row(85, Widget::Knob, "Rate", [5.46, 5.15, 4.27, 2.62]).p(97),
                row(86, Widget::MenuButton, "Beats", [9.73, 5.15, 4.27, 2.62]).p(98),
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
                row(87, Widget::Knob, "Bend", [0.0, 1.25, 4.66, 2.62]).p(39),
                row(88, Widget::Knob, "Portamento", [4.66, 1.25, 4.67, 2.62]).p(38),
                row(89, Widget::Knob, "Transpose", [9.33, 1.25, 4.67, 2.62]).p(40),
                row(90, Widget::Knob, "FM", [0.0, 3.87, 4.66, 2.62]).p(41),
                row(91, Widget::Knob, "RM", [4.66, 3.87, 4.67, 2.62]).p(42),
                row(92, Widget::Knob, "FM Ratio", [9.33, 3.87, 4.67, 2.62]).p(45),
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
                row(93, Widget::Text, "1", [0.0, 1.25, 0.8, 2.62]).w(Size::U(0.8)),
                row(94, Widget::MenuButton, "Source", [0.8, 1.25, 2.0, 2.62]).w(Size::U(2.0)).p(25),
                row(95, Widget::MenuButton, "Dest", [2.8, 1.25, 2.0, 2.62]).w(Size::U(2.0)).p(26),
                row(96, Widget::Knob, "Amount", [4.8, 1.25, 2.2, 2.62]).w(Size::U(2.2)).p(27),
                row(97, Widget::Text, "5", [7.0, 1.25, 0.8, 2.62]).w(Size::U(0.8)),
                row(98, Widget::MenuButton, "Source", [7.8, 1.25, 2.0, 2.62]).w(Size::U(2.0)).p(70),
                row(99, Widget::MenuButton, "Dest", [9.8, 1.25, 2.0, 2.62]).w(Size::U(2.0)).p(71),
                row(100, Widget::Knob, "Amount", [11.8, 1.25, 2.2, 2.62]).w(Size::U(2.2)).p(72),
                row(101, Widget::Text, "2", [0.0, 3.87, 0.8, 2.62]).w(Size::U(0.8)),
                row(102, Widget::MenuButton, "Source", [0.8, 3.87, 2.0, 2.62]).w(Size::U(2.0)).p(28),
                row(103, Widget::MenuButton, "Dest", [2.8, 3.87, 2.0, 2.62]).w(Size::U(2.0)).p(29),
                row(104, Widget::Knob, "Amount", [4.8, 3.87, 2.2, 2.62]).w(Size::U(2.2)).p(30),
                row(105, Widget::Text, "6", [7.0, 3.87, 0.8, 2.62]).w(Size::U(0.8)),
                row(106, Widget::MenuButton, "Source", [7.8, 3.87, 2.0, 2.62]).w(Size::U(2.0)).p(73),
                row(107, Widget::MenuButton, "Dest", [9.8, 3.87, 2.0, 2.62]).w(Size::U(2.0)).p(74),
                row(108, Widget::Knob, "Amount", [11.8, 3.87, 2.2, 2.62]).w(Size::U(2.2)).p(75),
                row(109, Widget::Text, "3", [0.0, 6.49, 0.8, 2.62]).w(Size::U(0.8)),
                row(110, Widget::MenuButton, "Source", [0.8, 6.49, 2.0, 2.62]).w(Size::U(2.0)).p(31),
                row(111, Widget::MenuButton, "Dest", [2.8, 6.49, 2.0, 2.62]).w(Size::U(2.0)).p(32),
                row(112, Widget::Knob, "Amount", [4.8, 6.49, 2.2, 2.62]).w(Size::U(2.2)).p(33),
                row(113, Widget::Text, "7", [7.0, 6.49, 0.8, 2.62]).w(Size::U(0.8)),
                row(114, Widget::MenuButton, "Source", [7.8, 6.49, 2.0, 2.62]).w(Size::U(2.0)).p(76),
                row(115, Widget::MenuButton, "Dest", [9.8, 6.49, 2.0, 2.62]).w(Size::U(2.0)).p(77),
                row(116, Widget::Knob, "Amount", [11.8, 6.49, 2.2, 2.62]).w(Size::U(2.2)).p(78),
                row(117, Widget::Text, "4", [0.0, 9.11, 0.8, 2.62]).w(Size::U(0.8)),
                row(118, Widget::MenuButton, "Source", [0.8, 9.11, 2.0, 2.62]).w(Size::U(2.0)).p(67),
                row(119, Widget::MenuButton, "Dest", [2.8, 9.11, 2.0, 2.62]).w(Size::U(2.0)).p(68),
                row(120, Widget::Knob, "Amount", [4.8, 9.11, 2.2, 2.62]).w(Size::U(2.2)).p(69),
                row(121, Widget::Text, "8", [7.0, 9.11, 0.8, 2.62]).w(Size::U(0.8)),
                row(122, Widget::MenuButton, "Source", [7.8, 9.11, 2.0, 2.62]).w(Size::U(2.0)).p(79),
                row(123, Widget::MenuButton, "Dest", [9.8, 9.11, 2.0, 2.62]).w(Size::U(2.0)).p(80),
                row(124, Widget::Knob, "Amount", [11.8, 9.11, 2.2, 2.62]).w(Size::U(2.2)).p(81),
            ],
        },
    ],
};
