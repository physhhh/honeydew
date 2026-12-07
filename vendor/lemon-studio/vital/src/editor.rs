//! The editor: the VOICE view (oscillators, filters, envelopes, LFOs) painted with the os-ui canvas,
//! in the Vital layout. Knobs drag vertically; the host's own window hosts it (`os_plugkit::embed`).

use std::any::Any;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use nih_plug::prelude::*;
use os_ui::{Canvas, Color, Font, Rect};

use crate::params::VitalParams;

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

/// A knob in the layout: which parameter, where, and its caption.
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

/// The parameters the VOICE view shows, laid out as in the mockup (1280×720 logical pixels).
fn layout() -> Vec<Knob> {
    let mut ks = Vec::new();
    for (i, y0) in [62.0f32, 248.0, 434.0].iter().enumerate() {
        let (lvl, pan, tr, uni, det, fr) = match i {
            0 => ("o1lev", "o1pan", "o1tr", "o1uni", "o1det", "o1fr"),
            1 => ("o2lev", "o2pan", "o2tr", "o2uni", "o2det", "o2fr"),
            _ => ("o3lev", "o3pan", "o3tr", "o3uni", "o3det", "o3fr"),
        };
        let row = [
            (lvl, "LEVEL"),
            (pan, "PAN"),
            (tr, "PITCH"),
            (uni, "UNISON"),
            (det, "DETUNE"),
            (fr, "FRAME"),
        ];
        for (j, (id, label)) in row.iter().enumerate() {
            ks.push(knob(id, label, 45.0 + j as f32 * 62.0, y0 + 150.0, 15.0, CYAN));
        }
    }
    for (i, (y0, _y1)) in [(62.0f32, 336.0f32), (344.0, 618.0)].iter().enumerate() {
        let base = if i == 0 {
            ["f1cut", "f1res", "f1drv", "f1sty"]
        } else {
            ["f2cut", "f2res", "f2drv", "f2sty"]
        };
        for (j, id) in base.iter().enumerate() {
            let label = ["CUTOFF", "RESO", "DRIVE", "STYLE"][j];
            ks.push(knob(id, label, 490.0 + j as f32 * 95.0, y0 + 195.0, 17.0, ORANGE));
        }
    }
    for (j, id) in ["e1a", "e1d", "e1s", "e1r"].iter().enumerate() {
        let label = ["A", "D", "S", "R"][j];
        ks.push(knob(id, label, 890.0 + j as f32 * 70.0, 268.0, 15.0, CYAN));
    }
    ks.push(knob("master", "MASTER", 1240.0, 26.0, 13.0, CYAN));
    for (j, id) in ["m1", "m2", "m3", "m4"].iter().enumerate() {
        ks.push(knob(id, ["M1", "M2", "M3", "M4"][j], 1050.0 + j as f32 * 44.0, 26.0, 12.0, PURPLE));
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
        canvas.text(Font::new(13), x + 12.0, y + 18.0, c(col), title);
    }
}

/// A ring segment drawn as a polyline (the canvas arc is unreliable at these small radii).
fn ring_seg(canvas: &mut Canvas, cx: f32, cy: f32, r: f32, start: f32, sweep: f32, col: u32) {
    let steps = ((sweep.abs() * r / 1.5) as usize).clamp(6, 96);
    let mut prev = (cx + r * start.cos(), cy + r * start.sin());
    for i in 1..=steps {
        let a = start + sweep * i as f32 / steps as f32;
        let p = (cx + r * a.cos(), cy + r * a.sin());
        canvas.line(prev.0, prev.1, p.0, p.1, 3.0, c(col));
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
    canvas.fill_rect(
        Rect::new(k.cx + ring * a.cos() - 2.5, k.cy + ring * a.sin() - 2.5, 5.0, 5.0),
        c(k.color),
    );
    canvas.text_center(Font::new(9), Rect::new(k.cx - 30.0, k.cy + k.r + 3.0, 60.0, 12.0), c(DIM), k.label);
}

fn wave(canvas: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, cycles: f32) {
    let mid = (y0 + y1) * 0.5;
    let amp = (y1 - y0) * 0.35;
    let mut prev = (x0, mid);
    let steps = 160;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let v = (t * cycles * std::f32::consts::TAU).sin();
        let p = (x0 + (x1 - x0) * t, mid - v * amp);
        canvas.line(prev.0, prev.1, p.0, p.1, 2.0, c(CYAN));
        prev = p;
    }
}

pub fn paint(canvas: &mut Canvas, params: &VitalParams) {
    canvas.fill_rect(Rect::new(0.0, 0.0, EDITOR_W as f32, EDITOR_H as f32), c(BG));
    canvas.fill_rect(Rect::new(0.0, 0.0, EDITOR_W as f32, 52.0), c(PANEL));
    canvas.text(Font::new(24).bold(), 16.0, 34.0, c(CYAN), "VITAL");
    for (i, name) in ["VOICE", "MATRIX", "ADVANCED"].iter().enumerate() {
        let x = 120.0 + i as f32 * 70.0;
        canvas.fill_rect(Rect::new(x, 14.0, 62.0, 24.0), c(if i == 0 { PANEL_HI } else { BG }));
        canvas.text_center(Font::new(10), Rect::new(x, 14.0, 62.0, 24.0), c(if i == 0 { CYAN } else { DIM }), name);
    }
    canvas.fill_rect(Rect::new(390.0, 13.0, 300.0, 26.0), c(BG));
    canvas.text(Font::new(10), 402.0, 31.0, c(TEXT), "INIT PRESET");

    // Oscillators.
    for i in 0..3 {
        let y0 = [62.0f32, 248.0, 434.0][i];
        panel(canvas, 8.0, y0, 416.0, 178.0, &format!("OSC {}", i + 1), CYAN);
        for (j, name) in ["F1", "F2", "F1+2", "OUT"].iter().enumerate() {
            let x = 280.0 + j as f32 * 34.0;
            canvas.fill_rect(Rect::new(x, y0 + 8.0, 30.0, 18.0), c(PANEL_HI));
            canvas.text_center(Font::new(9), Rect::new(x, y0 + 8.0, 30.0, 18.0), c(CYAN), name);
        }
        wave(canvas, 22.0, y0 + 32.0, 410.0, y0 + 96.0, 3.0 + i as f32);
        canvas.text(Font::new(9), 22.0, y0 + 112.0, c(DIM), &format!("WAVETABLE {} · FRAME", ["SAW 2", "SQUARE 1", "SINE"][i]));
    }
    panel(canvas, 8.0, 620.0, 416.0, 86.0, "SAMPLE / NOISE", GREEN);
    canvas.text(Font::new(10), 22.0, 668.0, c(DIM), "SOURCE  NO SAMPLE");

    // Filters.
    for i in 0..2 {
        let y0 = [62.0f32, 344.0][i];
        panel(canvas, 432.0, y0, 416.0, 274.0, &format!("FILTER {}", i + 1), ORANGE);
        canvas.text_right(Font::new(9), 838.0, y0 + 18.0, c(DIM), if i == 0 { "LADDER 24" } else { "SVF 12" });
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
    canvas.text(Font::new(9), 444.0, 660.0, c(DIM), "OSC 1 → F1+F2    OSC 2 → F1    FILTER 1 ⇄ 2 SERIAL");

    // Envelope 1.
    panel(canvas, 852.0, 62.0, 420.0, 238.0, "ENV 1 · AMP", CYAN);
    let pts = [(868.0f32, 236.0f32), (900.0, 96.0), (960.0, 140.0), (1060.0, 140.0), (1256.0, 236.0)];
    for w in pts.windows(2) {
        canvas.line(w[0].0, w[0].1, w[1].0, w[1].1, 2.0, c(CYAN));
    }

    // LFOs (the first pass shows their four rows; their parameters land next).
    panel(canvas, 852.0, 308.0, 420.0, 192.0, "LFO", PURPLE);
    for (i, name) in ["LFO 1", "LFO 2", "LFO 3", "LFO 4"].iter().enumerate() {
        let y = 340.0 + i as f32 * 38.0;
        canvas.text(Font::new(10), 866.0, y + 8.0, c(TEXT), name);
        canvas.text(Font::new(9), 930.0, y + 8.0, c(DIM), "SINE · 1/4");
    }

    panel(canvas, 852.0, 508.0, 420.0, 198.0, "MODULATION", ORANGE);
    for i in 0..4 {
        let y = 540.0 + i as f32 * 38.0;
        canvas.text(Font::new(9), 866.0, y + 8.0, c(DIM), ["ENV 1 → OSC 1 LEVEL", "LFO 1 → FILTER 1 CUTOFF", "VELOCITY → OSC 2 PITCH", "MACRO 1 → FILTER 2 RESO"][i]);
    }

    for k in layout() {
        let v = param(params, k.id).map_or(0.0, |p| p.unmodulated_normalized_value());
        draw_knob(canvas, &k, v);
    }
}

#[cfg(any(target_os = "linux", all(feature = "embed", not(target_os = "macos"))))]
mod gui {
    use std::sync::Arc;

    use nih_plug::prelude::{GuiContext, Param};
    use os_plugkit::gui::{self as px, Button, Input};
    use os_ui::Canvas;

    use super::{paint, param, EDITOR_H, EDITOR_W, VitalParams};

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
            let ed = Ed {
                win,
                canvas,
                buf: Vec::new(),
                size,
                scale,
                params,
                ctx: context,
                drag: None,
                dirty: true,
            };
            ed.run();
        });
        Handle(thread)
    }

    struct Ed {
        win: px::Window,
        canvas: Canvas,
        buf: Vec<u32>,
        size: (u32, u32),
        scale: f32,
        params: Arc<VitalParams>,
        ctx: Arc<dyn GuiContext>,
        drag: Option<(&'static str, f32)>,
        dirty: bool,
    }

    impl Ed {
        fn run(mut self) {
            while let Some(input) = self.win.next() {
                match input {
                    Input::Expose | Input::Tick => self.dirty = true,
                    Input::Down { x, y, btn: Button::Left, .. } => {
                        let (x, y) = (x / self.scale, y / self.scale);
                        let hit = super::layout().into_iter().find(|k| {
                            (x - k.cx).powi(2) + (y - k.cy).powi(2) <= (k.r + 8.0).powi(2)
                        });
                        if let Some(k) = hit {
                            if let Some(p) = param(&self.params, k.id) {
                                unsafe { self.ctx.raw_begin_set_parameter(p.as_ptr()) };
                                self.drag = Some((k.id, p.unmodulated_normalized_value()));
                                self.win.lock();
                            }
                        }
                    }
                    Input::Delta { dy, .. } => {
                        if let Some((id, value)) = self.drag {
                            let value = (value - dy / 200.0).clamp(0.0, 1.0);
                            self.drag = Some((id, value));
                            self.set(id, value);
                            self.dirty = true;
                        }
                    }
                    Input::Up { .. } => {
                        if let Some((id, _)) = self.drag.take() {
                            if let Some(p) = param(&self.params, id) {
                                unsafe { self.ctx.raw_end_set_parameter(p.as_ptr()) };
                            }
                        }
                        self.win.unlock();
                    }
                    Input::Wheel { x, y, notches, .. } => {
                        let (x, y) = (x / self.scale, y / self.scale);
                        let hit = super::layout().into_iter().find(|k| {
                            (x - k.cx).powi(2) + (y - k.cy).powi(2) <= (k.r + 8.0).powi(2)
                        });
                        if let Some(k) = hit {
                            let v = (param(&self.params, k.id)
                                .map_or(0.0, |p| p.unmodulated_normalized_value())
                                + notches / 128.0)
                                .clamp(0.0, 1.0);
                            self.set(k.id, v);
                            self.dirty = true;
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

        fn set(&self, id: &str, value: f32) {
            if let Some(p) = param(&self.params, id) {
                unsafe { self.ctx.raw_set_parameter_normalized(p.as_ptr(), value) };
            }
        }

        fn paint(&mut self) {
            self.dirty = false;
            paint(&mut self.canvas, &self.params);
            self.buf.resize((self.size.0 * self.size.1) as usize, 0);
            self.canvas.copy_to_xrgb(&mut self.buf);
            self.win.blit(&self.buf, self.size.0, self.size.1);
        }
    }
}
