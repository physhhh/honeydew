//! The editor: three pages (VOICE / MATRIX / ADVANCED) painted with the os-ui canvas, in the Vital
//! layout. Knobs drag vertically; the tabs, the filter switches and the oscillator routing chips are
//! clickable.

use std::any::Any;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use nih_plug::prelude::*;
use os_ui::{Canvas, Color, Font, Rect};

use crate::params::{VitalParams, MOD_DEST_NAMES, MOD_SOURCE_NAMES};

pub const EDITOR_W: u32 = 1280;
pub const EDITOR_H: u32 = 720;

const BG: u32 = 0x101216;
const PANEL: u32 = 0x1a1f26;
const PANEL_HI: u32 = 0x222831;
const LINE: u32 = 0x2b333d;
const TEXT: u32 = 0xcfd8e3;
const DIM: u32 = 0x6b7688;
const CYAN: u32 = 0x38e0cf;
const ORANGE: u32 = 0xff9f43;
const PURPLE: u32 = 0xa78bfa;
const GREEN: u32 = 0x6fd67f;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Voice,
    Matrix,
    Advanced,
}

const TABS: [(&str, Tab); 3] = [
    ("VOICE", Tab::Voice),
    ("MATRIX", Tab::Matrix),
    ("ADVANCED", Tab::Advanced),
];

const TAB_X: f32 = 112.0;
const TAB_Y: f32 = 10.0;
const TAB_W: f32 = 96.0;
const TAB_H: f32 = 38.0;

fn tab_rect(i: usize) -> Rect {
    Rect::new(TAB_X + i as f32 * (TAB_W + 6.0), TAB_Y, TAB_W, TAB_H)
}

pub struct VitalEditor {
    params: Arc<VitalParams>,
    scale: AtomicU32,
    #[cfg(any(target_os = "linux", all(feature = "embed", not(target_os = "macos"))))]
    slot: os_plugkit::gui::Slot,
}

impl VitalEditor {
    pub fn new(params: Arc<VitalParams>) -> Self {
        Self {
            params,
            scale: AtomicU32::new(1.0f32.to_bits()),
            #[cfg(any(target_os = "linux", all(feature = "embed", not(target_os = "macos"))))]
            slot: Default::default(),
        }
    }
}

impl Editor for VitalEditor {
    fn spawn(
        &self,
        parent: ParentWindowHandle,
        context: Arc<dyn GuiContext>,
    ) -> Box<dyn Any + Send> {
        let scale = f32::from_bits(self.scale.load(Ordering::Relaxed));
        match parent {
            #[cfg(any(target_os = "linux", all(feature = "embed", not(target_os = "macos"))))]
            ParentWindowHandle::X11Window(window) => {
                Box::new(gui::open(window, scale, self.params.clone(), context, &self.slot))
            }
            #[cfg(target_os = "macos")]
            ParentWindowHandle::AppKitNsView(view) => {
                let scale = os_plugkit::gui::backing_scale(view as usize);
                Box::new(gui::open(view as usize, scale, self.params.clone(), context, &self.slot))
            }
            _ => {
                let _ = (context, scale);
                Box::new(())
            }
        }
    }

    fn size(&self) -> (u32, u32) {
        (EDITOR_W, EDITOR_H)
    }

    fn set_scale_factor(&self, factor: f32) -> bool {
        self.scale.store(factor.to_bits(), Ordering::Relaxed);
        true
    }

    fn param_value_changed(&self, _id: &str, _normalized_value: f32) {
        self.notify();
    }

    fn param_modulation_changed(&self, _id: &str, _modulation_offset: f32) {
        self.notify();
    }

    fn param_values_changed(&self) {
        self.notify();
    }
}

impl VitalEditor {
    fn notify(&self) {
        #[cfg(any(target_os = "linux", all(feature = "embed", not(target_os = "macos"))))]
        os_plugkit::gui::notify(&self.slot);
    }
}

struct Knob {
    id: &'static str,
    label: &'static str,
    cx: f32,
    cy: f32,
    r: f32,
    color: u32,
}

fn knob(id: &'static str, label: &'static str, cx: f32, cy: f32, r: f32, color: u32) -> Knob {
    Knob { id, label, cx, cy, r, color }
}

/// Knobs of the VOICE page (1280×720 logical pixels).
fn layout() -> Vec<Knob> {
    let mut ks = Vec::new();
    for (i, y0) in [62.0f32, 248.0, 434.0].iter().enumerate() {
        let ids = match i {
            0 => ("o1lev", "o1pan", "o1tr", "o1uni", "o1det", "o1fr"),
            1 => ("o2lev", "o2pan", "o2tr", "o2uni", "o2det", "o2fr"),
            _ => ("o3lev", "o3pan", "o3tr", "o3uni", "o3det", "o3fr"),
        };
        let row = [
            (ids.0, "LEVEL"),
            (ids.1, "PAN"),
            (ids.2, "PITCH"),
            (ids.3, "UNISON"),
            (ids.4, "DETUNE"),
            (ids.5, "FRAME"),
        ];
        for (j, (id, label)) in row.iter().enumerate() {
            ks.push(knob(id, label, 45.0 + j as f32 * 62.0, y0 + 150.0, 18.0, CYAN));
        }
    }
    for (i, y0) in [(62.0f32), (344.0)].iter().enumerate() {
        let base = if i == 0 {
            ["f1cut", "f1res", "f1drv", "f1sty"]
        } else {
            ["f2cut", "f2res", "f2drv", "f2sty"]
        };
        for (j, id) in base.iter().enumerate() {
            let label = ["CUTOFF", "RESO", "DRIVE", "STYLE"][j];
            ks.push(knob(id, label, 500.0 + j as f32 * 92.0, y0 + 196.0, 20.0, ORANGE));
        }
    }
    for (j, id) in ["e1a", "e1d", "e1s", "e1r"].iter().enumerate() {
        let label = ["A", "D", "S", "R"][j];
        ks.push(knob(id, label, 890.0 + j as f32 * 70.0, 266.0, 18.0, CYAN));
    }
    ks.push(knob("master", "MASTER", 1238.0, 28.0, 16.0, CYAN));
    for (j, id) in ["m1", "m2", "m3", "m4"].iter().enumerate() {
        ks.push(knob(id, ["M1", "M2", "M3", "M4"][j], 1042.0 + j as f32 * 46.0, 28.0, 15.0, PURPLE));
    }
    ks
}

fn param<'a>(p: &'a VitalParams, id: &str) -> Option<&'a FloatParam> {
    Some(match id {
        "master" => &p.master,
        "m1" => &p.macro_1,
        "m2" => &p.macro_2,
        "m3" => &p.macro_3,
        "m4" => &p.macro_4,
        "o1lev" => &p.osc1_level,
        "o1pan" => &p.osc1_pan,
        "o1tr" => &p.osc1_transpose,
        "o1uni" => &p.osc1_unison,
        "o1det" => &p.osc1_detune,
        "o1fr" => &p.osc1_frame,
        "o2lev" => &p.osc2_level,
        "o2pan" => &p.osc2_pan,
        "o2tr" => &p.osc2_transpose,
        "o2uni" => &p.osc2_unison,
        "o2det" => &p.osc2_detune,
        "o2fr" => &p.osc2_frame,
        "o3lev" => &p.osc3_level,
        "o3pan" => &p.osc3_pan,
        "o3tr" => &p.osc3_transpose,
        "o3uni" => &p.osc3_unison,
        "o3det" => &p.osc3_detune,
        "o3fr" => &p.osc3_frame,
        "f1cut" => &p.filter1_cutoff,
        "f1res" => &p.filter1_resonance,
        "f1drv" => &p.filter1_drive,
        "f1sty" => &p.filter1_style,
        "f2cut" => &p.filter2_cutoff,
        "f2res" => &p.filter2_resonance,
        "f2drv" => &p.filter2_drive,
        "f2sty" => &p.filter2_style,
        "e1a" => &p.env1_attack,
        "e1d" => &p.env1_decay,
        "e1s" => &p.env1_sustain,
        "e1r" => &p.env1_release,
        "f1on" => &p.filter1_on,
        "f2on" => &p.filter2_on,
        "o1dst" => &p.osc1_destination,
        "o2dst" => &p.osc2_destination,
        "o3dst" => &p.osc3_destination,
        "o1shp" => &p.osc1_shape,
        "o2shp" => &p.osc2_shape,
        "o3shp" => &p.osc3_shape,
        "ms1" => &p.mod1_src,
        "md1" => &p.mod1_dst,
        "ma1" => &p.mod1_amt,
        "ms2" => &p.mod2_src,
        "md2" => &p.mod2_dst,
        "ma2" => &p.mod2_amt,
        "ms3" => &p.mod3_src,
        "md3" => &p.mod3_dst,
        "ma3" => &p.mod3_amt,
        "ms4" => &p.mod4_src,
        "md4" => &p.mod4_dst,
        "ma4" => &p.mod4_amt,
        "ms5" => &p.mod5_src,
        "md5" => &p.mod5_dst,
        "ma5" => &p.mod5_amt,
        "ms6" => &p.mod6_src,
        "md6" => &p.mod6_dst,
        "ma6" => &p.mod6_amt,
        "ms7" => &p.mod7_src,
        "md7" => &p.mod7_dst,
        "ma7" => &p.mod7_amt,
        "ms8" => &p.mod8_src,
        "md8" => &p.mod8_dst,
        "ma8" => &p.mod8_amt,
        _ => return None,
    })
}

fn c(hex: u32) -> Color {
    Color::rgb(hex)
}

fn panel(canvas: &mut Canvas, x: f32, y: f32, w: f32, h: f32, title: &str, col: u32) {
    canvas.fill_rect(Rect::new(x, y, w, h), c(PANEL));
    canvas.line(x, y, x + w, y, 1.0, c(LINE));
    canvas.line(x, y + h, x + w, y + h, 1.0, c(LINE));
    canvas.line(x, y, x, y + h, 1.0, c(LINE));
    canvas.line(x + w, y, x + w, y + h, 1.0, c(LINE));
    if !title.is_empty() {
        canvas.text(Font::new(14), x + 12.0, y + 20.0, c(col), title);
    }
}

fn ring_seg(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, start: f32, sweep: f32, col: u32) {
    let steps = ((sweep.abs() * r / 1.5) as usize).clamp(6, 96);
    let mut prev = (cx + r * start.cos(), cy + r * start.sin());
    for i in 1..=steps {
        let a = start + sweep * i as f32 / steps as f32;
        let p = (cx + r * a.cos(), cy + r * a.sin());
        canvas.line(prev.0, prev.1, p.0, p.1, 4.0, c(col));
        prev = p;
    }
}

fn draw_knob(canvas: &mut Canvas, k: &Knob, value: f32) {
    canvas.fill_circle(k.cx, k.cy, k.r, c(PANEL_HI));
    let ring = k.r - 3.0;
    ring_seg(canvas, k.cx, k.cy, ring, 2.0944, 5.236, LINE);
    let sweep = 5.236 * value.clamp(0.0, 1.0);
    if sweep > 0.001 {
        ring_seg(canvas, k.cx, k.cy, ring, 2.0944, sweep, k.color);
    }
    let a = 2.0944 + sweep;
    canvas.fill_circle(k.cx + ring * a.cos(), k.cy + ring * a.sin(), 3.0, c(k.color));
    canvas.text_center(Font::new(10), Rect::new(k.cx - 34.0, k.cy + k.r + 4.0, 68.0, 13.0), c(DIM), k.label);
}

fn chip(canvas: &mut Canvas, r: Rect, text: &str, active: bool, col: u32) {
    canvas.fill_rect(r, c(if active { PANEL_HI } else { PANEL }));
    canvas.text_center(Font::new(11), r, c(if active { col } else { DIM }), text);
    canvas.line(r.x, r.y, r.right(), r.y, 1.0, c(if active { col } else { LINE }));
    canvas.line(r.x, r.bottom(), r.right(), r.bottom(), 1.0, c(if active { col } else { LINE }));
}

fn shape_value(shape: usize, phase: f32) -> f32 {
    let t = phase.fract();
    match shape {
        0 => (t * std::f32::consts::TAU).sin(),
        1 => ((t * std::f32::consts::TAU).sin() * 1.6).tanh(),
        2 => 4.0 * (t - 0.5).abs() - 1.0,
        3 => if t < 0.5 { 1.0 } else { -1.0 },
        4 => if t < 0.25 { 1.0 } else { -1.0 },
        _ => 2.0 * t - 1.0,
    }
}

fn draw_wave(canvas: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, cycles: f32, shape: usize) {
    let mid = (y0 + y1) * 0.5;
    let amp = (y1 - y0) * 0.35;
    let mut prev = (x0, mid);
    for i in 1..=240 {
        let t = i as f32 / 240.0;
        let v = shape_value(shape, t * cycles);
        let p = (x0 + (x1 - x0) * t, mid - v * amp);
        canvas.line(prev.0, prev.1, p.0, p.1, 2.0, c(CYAN));
        prev = p;
    }
}

fn top_bar(canvas: &mut Canvas, tab: Tab) {
    canvas.fill_rect(Rect::new(0.0, 0.0, EDITOR_W as f32, 58.0), c(PANEL));
    canvas.text(Font::new(26).bold(), 16.0, 38.0, c(CYAN), "VITAL");
    for (i, (name, t)) in TABS.iter().enumerate() {
        let r = tab_rect(i);
        chip(canvas, r, name, *t == tab, CYAN);
        if *t == tab {
            canvas.fill_rect(Rect::new(r.x, r.bottom() - 2.0, r.w, 2.0), c(CYAN));
        }
    }
    canvas.fill_rect(Rect::new(440.0, 14.0, 300.0, 30.0), c(BG));
    canvas.text(Font::new(11), 454.0, 34.0, c(TEXT), "INIT PRESET");
}

fn page_voice(canvas: &mut Canvas, params: &VitalParams) {
    for i in 0..3 {
        let y0 = [62.0f32, 248.0, 434.0][i];
        panel(canvas, 8.0, y0, 416.0, 180.0, &format!("OSC {}", i + 1), CYAN);
        let dest = match i {
            0 => params.osc1_destination.value(),
            1 => params.osc2_destination.value(),
            _ => params.osc3_destination.value(),
        } as usize;
        for (j, name) in ["F1", "F2", "F1+2", "OUT"].iter().enumerate() {
            let r = Rect::new(268.0 + j as f32 * 38.0, y0 + 10.0, 34.0, 24.0);
            chip(canvas, r, name, dest == j, CYAN);
        }
        let shape = params.osc_shape(i).round().clamp(0.0, 5.0) as usize;
        draw_wave(canvas, 24.0, y0 + 36.0, 256.0, y0 + 104.0, 2.0, shape);
        chip(canvas, Rect::new(268.0, y0 + 42.0, 140.0, 26.0), crate::params::SHAPE_NAMES[shape], true, CYAN);
        canvas.text(Font::new(10), 24.0, y0 + 124.0, c(DIM), "WAVETABLE");
    }
    panel(canvas, 8.0, 622.0, 416.0, 84.0, "SAMPLE / NOISE", GREEN);
    canvas.text(Font::new(11), 24.0, 668.0, c(DIM), "SOURCE  NO SAMPLE");

    for i in 0..2 {
        let y0 = [62.0f32, 344.0][i];
        panel(canvas, 432.0, y0, 416.0, 274.0, &format!("FILTER {}", i + 1), ORANGE);
        let on = if i == 0 { params.filter1_on.value() } else { params.filter2_on.value() } > 0.5;
        canvas.fill_rect(Rect::new(760.0, y0 + 10.0, 70.0, 26.0), c(if on { PANEL_HI } else { BG }));
        canvas.text_center(Font::new(11), Rect::new(760.0, y0 + 10.0, 70.0, 26.0), c(if on { GREEN } else { DIM }), if on { "ON" } else { "OFF" });
        canvas.text_right(Font::new(10), 700.0, y0 + 28.0, c(DIM), if i == 0 { "LADDER 24" } else { "SVF 12" });
        let mut prev = (446.0f32, y0 + 130.0f32);
        for j in 0..120 {
            let t = j as f32 / 119.0;
            let v = 1.0f32 / (1.0 + ((t - 0.55) * 9.0).exp());
            let p = (446.0 + t * 388.0, y0 + 130.0 - v * 96.0);
            canvas.line(prev.0, prev.1, p.0, p.1, 2.0, c(ORANGE));
            prev = p;
        }
    }
    panel(canvas, 432.0, 626.0, 416.0, 80.0, "ROUTING", DIM);
    canvas.text(Font::new(10), 446.0, 662.0, c(DIM), "OSC 1 → F1+F2    OSC 2 → F1    FILTER 1 ⇄ 2 SERIAL");

    panel(canvas, 852.0, 62.0, 420.0, 238.0, "ENV 1 · AMP", CYAN);
    let pts = [(868.0f32, 236.0f32), (900.0, 96.0), (960.0, 140.0), (1060.0, 140.0), (1256.0, 236.0)];
    for w in pts.windows(2) {
        canvas.line(w[0].0, w[0].1, w[1].0, w[1].1, 2.0, c(CYAN));
    }
    panel(canvas, 852.0, 308.0, 420.0, 192.0, "LFO", PURPLE);
    for (i, name) in ["LFO 1", "LFO 2", "LFO 3", "LFO 4"].iter().enumerate() {
        let y = 340.0 + i as f32 * 38.0;
        canvas.text(Font::new(11), 866.0, y + 8.0, c(TEXT), name);
        canvas.text(Font::new(10), 930.0, y + 8.0, c(DIM), "SINE · 1/4");
    }
    panel(canvas, 852.0, 508.0, 420.0, 198.0, "MODULATION", ORANGE);
    for i in 0..4 {
        let y = 540.0 + i as f32 * 38.0;
        canvas.text(Font::new(10), 866.0, y + 8.0, c(DIM), ["ENV 1 → OSC 1 LEVEL", "LFO 1 → FILTER 1 CUTOFF", "VELOCITY → OSC 2 PITCH", "MACRO 1 → FILTER 2 RESO"][i]);
    }
    for k in layout() {
        let v = param(params, k.id).map_or(0.0, |p| p.unmodulated_normalized_value());
        draw_knob(canvas, &k, v);
    }
}

fn page_matrix(canvas: &mut Canvas, params: &VitalParams) {
    panel(canvas, 8.0, 62.0, 1264.0, 644.0, "MODULATION MATRIX", ORANGE);
    for (name, x) in [("SOURCE", 30.0), ("DESTINATION", 250.0), ("AMOUNT", 560.0), ("", 1030.0)] {
        if !name.is_empty() {
            canvas.text(Font::new(11), x, 100.0, c(DIM), name);
        }
    }
    for r in 0..8 {
        let y = 120.0 + r as f32 * 70.0;
        let src = params.mod_source(r).round().clamp(0.0, 7.0) as usize;
        let dst = params.mod_dest(r).round().clamp(0.0, 7.0) as usize;
        let amt = params.mod_amount(r);
        chip(canvas, mod_rect(r, 0), MOD_SOURCE_NAMES[src], true, CYAN);
        chip(canvas, mod_rect(r, 1), MOD_DEST_NAMES[dst], true, ORANGE);
        let slider = mod_rect(r, 2);
        canvas.fill_rect(Rect::new(slider.x, slider.y + 8.0, slider.w, 8.0), c(BG));
        canvas.fill_rect(Rect::new(slider.x + slider.w * 0.5 - 0.5, slider.y + 3.0, 1.0, 18.0), c(DIM));
        let mid = slider.x + slider.w * 0.5;
        let end = mid + slider.w * 0.5 * amt;
        canvas.fill_rect(Rect::new(mid.min(end), slider.y + 8.0, (end - mid).abs(), 8.0), c(ORANGE));
        canvas.text(Font::new(10), 1010.0, y + 23.0, c(TEXT), &format!("{amt:+.2}"));
    }
    canvas.text(Font::new(10), 30.0, 690.0, c(DIM), "点 SOURCE / DEST 切换目标，拖 AMOUNT 调深度；深度非 0 时接入引擎");
}

/// A matrix row's clickable rects: 0 = source, 1 = destination, 2 = amount.
fn mod_rect(row: usize, part: usize) -> Rect {
    let y = 120.0 + row as f32 * 70.0;
    match part {
        0 => Rect::new(30.0, y, 200.0, 34.0),
        1 => Rect::new(250.0, y, 290.0, 34.0),
        _ => Rect::new(560.0, y + 4.0, 440.0, 24.0),
    }
}

fn page_advanced(canvas: &mut Canvas, params: &VitalParams) {
    panel(canvas, 8.0, 62.0, 620.0, 300.0, "VOICING", CYAN);
    canvas.text(Font::new(11), 28.0, 110.0, c(TEXT), &format!("POLYPHONY  {:.0}", params.polyphony.value()));
    canvas.text(Font::new(11), 28.0, 140.0, c(DIM), "LEGATO      OFF");
    canvas.text(Font::new(11), 28.0, 170.0, c(DIM), "BEND RANGE  ±2 SEMITONES");
    panel(canvas, 8.0, 380.0, 620.0, 300.0, "QUALITY", CYAN);
    canvas.text(Font::new(11), 28.0, 430.0, c(DIM), "OVERSAMPLING  2x");
    canvas.text(Font::new(11), 28.0, 460.0, c(DIM), "SAMPLE RATE   follows the host");
    panel(canvas, 640.0, 62.0, 632.0, 618.0, "ABOUT", DIM);
    canvas.text(Font::new(11), 660.0, 110.0, c(TEXT), "Vital — a wavetable synthesizer port.");
    canvas.text(Font::new(10), 660.0, 140.0, c(DIM), "Based on Vital by Matt Tytel (GPLv3).");
    canvas.text(Font::new(10), 660.0, 170.0, c(DIM), "No effects: the effects rack is not exposed.");
    canvas.text(Font::new(10), 660.0, 220.0, c(DIM), "Matrix connections land in the next build.");
}

pub fn paint(canvas: &mut Canvas, params: &VitalParams, tab: Tab) {
    canvas.fill_rect(Rect::new(0.0, 0.0, EDITOR_W as f32, EDITOR_H as f32), c(BG));
    top_bar(canvas, tab);
    match tab {
        Tab::Voice => page_voice(canvas, params),
        Tab::Matrix => page_matrix(canvas, params),
        Tab::Advanced => page_advanced(canvas, params),
    }
}

#[derive(Clone, Copy)]
enum Drag {
    Knob(&'static str, f32),
    Mod(usize, f32),
}

#[cfg(any(target_os = "linux", all(feature = "embed", not(target_os = "macos"))))]
mod gui {
    use std::sync::Arc;

    use nih_plug::prelude::{GuiContext, Param};
    use os_plugkit::gui::{self as px, Button, Input};
    use os_ui::Canvas;

    use super::{mod_rect, paint, param, Drag, Tab, EDITOR_H, EDITOR_W, TAB_H, TAB_W, TAB_X, TAB_Y, VitalParams};

    pub struct Handle(Option<px::EditorThread>);

    pub fn open(
        parent: px::Parent,
        scale: f32,
        params: Arc<VitalParams>,
        context: Arc<dyn GuiContext>,
        slot: &px::Slot,
    ) -> Handle {
        let scale = if scale > 0.0 { scale } else { 1.0 };
        let size = (
            (EDITOR_W as f32 * scale).round() as u32,
            (EDITOR_H as f32 * scale).round() as u32,
        );
        let thread = px::spawn(parent, size, slot, move |win| {
            let Ok(canvas) = Canvas::new(size.0, size.1, scale) else { return };
            let ed = Ed { win, canvas, buf: Vec::new(), size, scale, params, ctx: context, tab: Tab::Voice, drag: None, dirty: true };
            ed.run();
        });
        Handle(thread)
    }

    /// The params of each matrix row: source, destination, amount.
    const MODS: [[&str; 3]; 8] = [
        ["ms1", "md1", "ma1"], ["ms2", "md2", "ma2"], ["ms3", "md3", "ma3"], ["ms4", "md4", "ma4"],
        ["ms5", "md5", "ma5"], ["ms6", "md6", "ma6"], ["ms7", "md7", "ma7"], ["ms8", "md8", "ma8"],
    ];
    fn px2(v: f32) -> f32 { v }
    fn py2(v: f32) -> f32 { v }

    struct Ed {
        win: px::Window,
        canvas: Canvas,
        buf: Vec<u32>,
        size: (u32, u32),
        scale: f32,
        params: Arc<VitalParams>,
        ctx: Arc<dyn GuiContext>,
        tab: Tab,
        drag: Option<Drag>,
        dirty: bool,
    }

    fn tab_at(x: f32, y: f32) -> Option<Tab> {
        for (i, (_, t)) in super::TABS.iter().enumerate() {
            let tx = TAB_X + i as f32 * (TAB_W + 6.0);
            if x >= tx && x <= tx + TAB_W && y >= TAB_Y && y <= TAB_Y + TAB_H {
                return Some(*t);
            }
        }
        None
    }

    impl Ed {
        fn run(mut self) {
            while let Some(input) = self.win.next() {
                match input {
                    Input::Expose | Input::Tick => self.dirty = true,
                    Input::Down { x, y, btn: Button::Left, .. } => {
                        let (x, y) = (x / self.scale, y / self.scale);
                        if let Some(t) = tab_at(x, y) {
                            self.tab = t;
                            self.dirty = true;
                            continue;
                        }
                        if self.tab == Tab::Matrix {
                            for row in 0..8 {
                                if mod_rect(row, 0).contains(px2(x), py2(y)) {
                                    let id = MODS[row][0];
                                    let n = (param(&self.params, id).map_or(0.0, |p| p.value()).round() + 1.0) % 8.0;
                                    self.set_plain(id, n);
                                    self.dirty = true;
                                    break;
                                }
                                if mod_rect(row, 1).contains(px2(x), py2(y)) {
                                    let id = MODS[row][1];
                                    let n = (param(&self.params, id).map_or(0.0, |p| p.value()).round() + 1.0) % 8.0;
                                    self.set_plain(id, n);
                                    self.dirty = true;
                                    break;
                                }
                                if mod_rect(row, 2).contains(px2(x), py2(y)) {
                                    let id = MODS[row][2];
                                    if let Some(p) = param(&self.params, id) {
                                        unsafe { self.ctx.raw_begin_set_parameter(p.as_ptr()) };
                                        self.drag = Some(Drag::Mod(row, p.value()));
                                    }
                                    break;
                                }
                            }
                            continue;
                        }
                        if self.tab == Tab::Voice {
                            if self.click_voice(x, y) {
                                self.dirty = true;
                                continue;
                            }
                            let hit = super::layout().into_iter().find(|k| {
                                (x - k.cx).powi(2) + (y - k.cy).powi(2) <= (k.r + 10.0).powi(2)
                            });
                            if let Some(k) = hit {
                                if let Some(p) = param(&self.params, k.id) {
                                    unsafe { self.ctx.raw_begin_set_parameter(p.as_ptr()) };
                                    self.drag = Some(Drag::Knob(k.id, p.unmodulated_normalized_value()));
                                    self.win.lock();
                                }
                            }
                        }
                    }
                    Input::Delta { dy, .. } => {
                        match self.drag {
                            Some(Drag::Knob(id, value)) => {
                                let value = (value - dy / 240.0).clamp(0.0, 1.0);
                                self.drag = Some(Drag::Knob(id, value));
                                self.set(id, value);
                                self.dirty = true;
                            }
                            Some(Drag::Mod(row, value)) => {
                                let value = (value - dy / 60.0).clamp(-1.0, 1.0);
                                self.drag = Some(Drag::Mod(row, value));
                                self.set_plain(MODS[row][2], value);
                                self.dirty = true;
                            }
                            None => {}
                        }
                    }
                    Input::Up { .. } => {
                        if let Some(drag) = self.drag.take() {
                            let id = match drag {
                                Drag::Knob(id, _) => Some(id),
                                Drag::Mod(row, _) => Some(MODS[row][2]),
                            };
                            if let Some(id) = id {
                                if let Some(p) = param(&self.params, id) {
                                    unsafe { self.ctx.raw_end_set_parameter(p.as_ptr()) };
                                }
                            }
                        }
                        self.win.unlock();
                    }
                    Input::Wheel { x, y, notches, .. } => {
                        let (x, y) = (x / self.scale, y / self.scale);
                        if self.tab == Tab::Matrix {
                            for row in 0..8 {
                                if mod_rect(row, 0).contains(px2(x), py2(y)) {
                                    let id = MODS[row][0];
                                    let n = (param(&self.params, id).map_or(0.0, |p| p.value()).round() + 1.0) % 8.0;
                                    self.set_plain(id, n);
                                    self.dirty = true;
                                    break;
                                }
                                if mod_rect(row, 1).contains(px2(x), py2(y)) {
                                    let id = MODS[row][1];
                                    let n = (param(&self.params, id).map_or(0.0, |p| p.value()).round() + 1.0) % 8.0;
                                    self.set_plain(id, n);
                                    self.dirty = true;
                                    break;
                                }
                                if mod_rect(row, 2).contains(px2(x), py2(y)) {
                                    let id = MODS[row][2];
                                    if let Some(p) = param(&self.params, id) {
                                        unsafe { self.ctx.raw_begin_set_parameter(p.as_ptr()) };
                                        self.drag = Some(Drag::Mod(row, p.value()));
                                    }
                                    break;
                                }
                            }
                            continue;
                        }
                        if self.tab == Tab::Voice {
                            let hit = super::layout().into_iter().find(|k| {
                                (x - k.cx).powi(2) + (y - k.cy).powi(2) <= (k.r + 10.0).powi(2)
                            });
                            if let Some(k) = hit {
                                let v = (param(&self.params, k.id).map_or(0.0, |p| p.unmodulated_normalized_value())
                                    + notches / 100.0)
                                    .clamp(0.0, 1.0);
                                self.set(k.id, v);
                                self.dirty = true;
                            }
                        }
                    }
                    Input::Down { .. } | Input::Move { .. } | Input::Leave | Input::Key { .. } | Input::Drop { .. } => {}
                }
                if self.dirty && self.win.idle() {
                    self.paint();
                }
            }
            os_plugkit::park!(self);
        }

        /// The filter switches, the oscillator routing chips and the shape chips: click = set the plain value.
        fn click_voice(&self, x: f32, y: f32) -> bool {
            for i in 0..2 {
                let y0 = [62.0f32, 344.0][i];
                if x >= 760.0 && x <= 830.0 && y >= y0 + 10.0 && y <= y0 + 36.0 {
                    let id = if i == 0 { "f1on" } else { "f2on" };
                    let now = param(&self.params, id).map_or(0.0, |p| p.value());
                    self.set_plain(id, if now > 0.5 { 0.0 } else { 1.0 });
                    return true;
                }
            }
            for i in 0..3 {
                let y0 = [62.0f32, 248.0, 434.0][i];
                for j in 0..4 {
                    let rx = 268.0 + j as f32 * 38.0;
                    if x >= rx && x <= rx + 34.0 && y >= y0 + 10.0 && y <= y0 + 34.0 {
                        let id = ["o1dst", "o2dst", "o3dst"][i];
                        let now = param(&self.params, id).map_or(0.0, |p| p.value()).round();
                        self.set_plain(id, (now + 1.0) % 4.0);
                        return true;
                    }
                }
                if x >= 268.0 && x <= 408.0 && y >= y0 + 42.0 && y <= y0 + 68.0 {
                    let id = ["o1shp", "o2shp", "o3shp"][i];
                    let now = param(&self.params, id).map_or(0.0, |p| p.value()).round();
                    self.set_plain(id, (now + 1.0) % 6.0);
                    return true;
                }
            }
            false
        }

        /// Sets a parameter by its plain value (the engine's own units).
        fn set_plain(&self, id: &str, plain: f32) {
            if let Some(p) = param(&self.params, id) {
                let norm = p.preview_normalized(plain);
                unsafe { self.ctx.raw_set_parameter_normalized(p.as_ptr(), norm) };
            }
        }

        fn set(&self, id: &str, value: f32) {
            if let Some(p) = param(&self.params, id) {
                unsafe { self.ctx.raw_set_parameter_normalized(p.as_ptr(), value) };
            }
        }

        fn paint(&mut self) {
            self.dirty = false;
            paint(&mut self.canvas, &self.params, self.tab);
            self.buf.resize((self.size.0 * self.size.1) as usize, 0);
            self.canvas.copy_to_xrgb(&mut self.buf);
            self.win.blit(&self.buf, self.size.0, self.size.1);
        }
    }
}
