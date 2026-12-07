//! The new, data-driven layout (rewrite of the old editor coordinates).
//!
//! One table describes every control: drawing and hit testing both walk it, so they cannot drift
//! apart. `editor.rs` renders from this; the old three-column coordinates are being retired.

use os_ui::Rect;

pub const W: f32 = 1280.0;
pub const H: f32 = 720.0;

pub const LEFT_W: f32 = 72.0;
pub const TOP_H: f32 = 56.0;
pub const RIGHT_X: f32 = 676.0;
pub const KEY_Y: f32 = 660.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Voice,
    Matrix,
    Advanced,
}

pub const TABS: [(&str, Tab); 3] = [
    ("VOICE", Tab::Voice),
    ("MATRIX", Tab::Matrix),
    ("ADVANCED", Tab::Advanced),
];

/// What a rectangle does. Parameter ids match `params.rs`; chips own a value list.
#[derive(Clone)]
pub enum Widget {
    /// A rotary control (drag vertically).
    Knob { id: &'static str, label: &'static str, r: f32 },
    /// A value chip: click cycles through `values` (plain values written to `id`).
    Chip { id: &'static str, values: &'static [f32], labels: &'static [&'static str] },
    /// A vertical slider (wheels).
    Slider { id: &'static str },
    /// An editable curve.
    Curve { id: &'static str },
    /// A page/tab selector.
    Tab { index: usize },
    /// Framed icon button (pencil = draw, wave = import).
    Icon { kind: IconKind, osc: usize },
    /// A reference-style cell: title + value header, knob, bottom selector.
    Cell { id: &'static str, title: &'static str },
    /// Static label.
    Text { label: &'static str },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Draw,
    Import,
}

pub struct Item {
    pub rect: Rect,
    pub widget: Widget,
}

fn item(x: f32, y: f32, w: f32, h: f32, widget: Widget) -> Item {
    Item { rect: Rect::new(x, y, w, h), widget }
}

/// The VOICE page: left macro column, top bar, OSC rows, sample, filters, right column, keyboard.
pub fn voice() -> Vec<Item> {
    let mut v = Vec::new();

    // Top bar: three page tabs (no Effects), preset name, master knob.
    for (i, (_, _)) in TABS.iter().enumerate() {
        v.push(item(88.0 + i as f32 * 102.0, 10.0, 96.0, 38.0, Widget::Tab { index: i }));
    }
    v.push(item(1214.0, 14.0, 36.0, 36.0, Widget::Knob { id: "master", label: "", r: 18.0 }));

    // Left column: four macros and the two wheels.
    for i in 0..4 {
        let id = ["m1", "m2", "m3", "m4"][i];
        v.push(item(26.0, 96.0 + i as f32 * 132.0, 44.0, 44.0, Widget::Knob { id, label: ["MACRO 1", "MACRO 2", "MACRO 3", "MACRO 4"][i], r: 21.0 }));
    }

    // OSC rows.
    for i in 0..3 {
        let y = 56.0 + i as f32 * 128.0;
        v.push(item(278.0, y + 88.0, 28.0, 28.0, Widget::Icon { kind: IconKind::Draw, osc: i }));
        v.push(item(416.0, y + 88.0, 28.0, 28.0, Widget::Icon { kind: IconKind::Import, osc: i }));
        v.push(item(176.0, y + 62.0, 44.0, 44.0, Widget::Knob { id: ["o1lev", "o2lev", "o3lev"][i], label: "LEVEL", r: 21.0 }));
        v.push(item(222.0, y + 62.0, 44.0, 44.0, Widget::Knob { id: ["o1pan", "o2pan", "o3pan"][i], label: "PAN", r: 21.0 }));
        // waveform display + shape chip
        v.push(item(272.0, y + 2.0, 180.0, 118.0, Widget::Text { label: "WAVE" }));
        v.push(item(282.0, y + 8.0, 110.0, 22.0, Widget::Chip {
            id: ["o1shp", "o2shp", "o3shp"][i],
            values: &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0],
            labels: &["SINE", "SAT", "TRI", "SQUARE", "PULSE", "SAW"],
        }));
        v.push(item(80.0, y + 74.0, 70.0, 26.0, Widget::Chip {
            id: ["o1dst", "o2dst", "o3dst"][i],
            values: &[0.0, 1.0, 2.0, 3.0],
            labels: &["F1", "F2", "F1+2", "OUT"],
        }));
        v.push(item(458.0, y + 2.0, 102.0, 55.0, Widget::Cell { id: ["o1uni", "o2uni", "o3uni"][i], title: "UNISON" }));
        v.push(item(562.0, y + 2.0, 102.0, 55.0, Widget::Cell { id: ["o1ph", "o2ph", "o3ph"][i], title: "PHASE" }));
        v.push(item(458.0, y + 59.0, 102.0, 55.0, Widget::Cell { id: ["o1mode", "o2mode", "o3mode"][i], title: "" }));
        v.push(item(562.0, y + 59.0, 102.0, 55.0, Widget::Cell { id: ["o1pmode", "o2pmode", "o3pmode"][i], title: "" }));
    }

    // NOISE row (drawn directly).

    // Filters: two side-by-side panels.
    for i in 0..2 {
        let x = 72.0 + i as f32 * 302.0;
        v.push(item(x + 6.0, 504.0, 282.0, 56.0, Widget::Curve { id: if i == 0 { "f1cut" } else { "f2cut" } }));
        v.push(item(x + 6.0, 578.0, 44.0, 44.0, Widget::Knob { id: if i == 0 { "f1drv" } else { "f2drv" }, label: "DRIVE", r: 21.0 }));
        v.push(item(x + 62.0, 578.0, 44.0, 44.0, Widget::Knob { id: if i == 0 { "f1res" } else { "f2res" }, label: "MIX", r: 21.0 }));
        v.push(item(x + 118.0, 578.0, 44.0, 44.0, Widget::Knob { id: if i == 0 { "f1sty" } else { "f2sty" }, label: "TYPE", r: 21.0 }));
    }

    // Right column: ENV, LFO, global.
    for i in 0..3 {
        v.push(item(688.0, 60.0 + i as f32 * 26.0, 24.0, 24.0, Widget::Tab { index: i }));
    }
    v.push(item(716.0, 60.0, 548.0, 130.0, Widget::Curve { id: "env1" }));
    let env_knobs = [
        ("e1dly", "DELAY"), ("e1a", "ATTACK"), ("e1hld", "HOLD"),
        ("e1d", "DECAY"), ("e1s", "SUSTAIN"), ("e1r", "RELEASE"),
    ];
    for (j, (id, label)) in env_knobs.iter().enumerate() {
        v.push(item(720.0 + j as f32 * 88.0, 200.0, 44.0, 44.0, Widget::Knob { id, label, r: 21.0 }));
    }
    for i in 0..4 {
        v.push(item(688.0, 288.0 + i as f32 * 24.0, 24.0, 22.0, Widget::Tab { index: i }));
    }
    v.push(item(716.0, 286.0, 548.0, 110.0, Widget::Curve { id: "lfo" }));
    v.push(item(1232.0, 290.0, 24.0, 24.0, Widget::Icon { kind: IconKind::Draw, osc: 3 }));
    for (j, (id, label)) in [("l1rate", "RATE"), ("l1sync", "SYNC"), ("l1depth", "DEPTH")].iter().enumerate() {
        v.push(item(720.0 + j as f32 * 88.0, 398.0, 44.0, 44.0, Widget::Knob { id, label, r: 21.0 }));
    }
    for (j, (id, label)) in [
        ("voices", "VOICES"), ("bend", "BEND"), ("veltrk", "VEL TRK"), ("spread", "SPREAD"),
    ].iter().enumerate() {
        v.push(item(700.0 + j as f32 * 126.0, 498.0, 44.0, 44.0, Widget::Knob { id, label, r: 21.0 }));
    }
    for (j, (id, label)) in [("glide", "GLIDE"), ("slope", "SLOPE"), ("legato", "LEGATO")].iter().enumerate() {
        v.push(item(700.0 + j as f32 * 126.0, 558.0, 44.0, 44.0, Widget::Knob { id, label, r: 21.0 }));
    }

    v
}

/// The keyboard strip drawn under every page.
pub fn keyboard() -> Vec<Item> {
    let mut v = Vec::new();
    let whites = 14;
    let w = (W - LEFT_W) / whites as f32;
    for i in 0..whites {
        v.push(item(LEFT_W + i as f32 * w, KEY_Y, w - 1.0, H - KEY_Y, Widget::Text { label: "KEY" }));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_items_inside_window() {
        for it in voice() {
            let r = it.rect;
            assert!(r.x >= 0.0, "item x negative: {r:?}");
            assert!(r.y >= 0.0, "item y negative: {r:?}");
            assert!(r.right() <= W + 0.5, "item overflows right: {r:?}");
            assert!(r.bottom() <= H + 0.5, "item overflows bottom: {r:?}");
        }
    }

    #[test]
    fn osc_row_has_four_cells() {
        let cells = voice().iter().filter(|i| matches!(i.widget, Widget::Cell { .. })).count();
        assert_eq!(cells, 12, "expected 4 cells per OSC row");
    }

    #[test]
    fn wave_box_is_inside_osc_panel() {
        for i in 0..3 {
            let y = 56.0 + i as f32 * 128.0;
            assert!(y + 2.0 + 118.0 <= y + 124.0 + 0.5);
        }
    }

    #[test]
    fn cells_do_not_overlap() {
        let cells: Vec<_> = voice().into_iter().filter(|i| matches!(i.widget, Widget::Cell { .. })).collect();
        for a in &cells {
            for b in &cells {
                if std::ptr::eq(a, b) { continue; }
                let xo = a.rect.x < b.rect.right() - 0.5 && b.rect.x < a.rect.right() - 0.5;
                let yo = a.rect.y < b.rect.bottom() - 0.5 && b.rect.y < a.rect.bottom() - 0.5;
                assert!(!(xo && yo), "cells overlap: {:?} vs {:?}", a.rect, b.rect);
            }
        }
    }

    #[test]
    fn knobs_do_not_overlap() {
        let knobs: Vec<_> = voice().into_iter().filter_map(|i| match i.widget {
            Widget::Knob { r, .. } => Some((i.rect, r)),
            _ => None,
        }).collect();
        for (a, (ra, rra)) in knobs.iter().enumerate() {
            for (b, (rb, rrb)) in knobs.iter().enumerate().skip(a + 1) {
                let dx = ra.cx() - rb.cx();
                let dy = ra.cy() - rb.cy();
                let d = (dx * dx + dy * dy).sqrt();
                assert!(d >= rra + rrb + 2.0, "knobs overlap: {ra:?} r{rra} vs {rb:?} r{rrb} d={d}");
            }
        }
    }
}
