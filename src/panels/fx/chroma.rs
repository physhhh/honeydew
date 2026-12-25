//! Chroma ([`flm_audio::chroma`]), UIHeight 16.9 U: one page laid out like the original HyperArea editor without its
//! visualisation — the root, scale and octave menus across the top, the mix knob big with the output and shift knobs
//! beside it, the twelve scale degrees as the original's round piano keys (the five black keys over the seven white),
//! and the four EQ bands at the bottom.

use eframe::egui::{Align2, Color32, Id, Rect, Sense, Ui, Vec2, pos2};

use flm_audio::chroma::{
    DEGREES, EQ1_FREQ, EQ2_FREQ, EQ2_GAIN, EQ3_FREQ, EQ3_GAIN, EQ4_FREQ, EQ4_GAIN, MIX, OCTAVE, OUTPUT, ROOT, SCALE,
    SHIFT,
};

use crate::panels::build::*;
use crate::ui::UiCtx;

/// The twelve degrees' names, semitones from the root.
const DEGREE_NAMES: [&str; 12] = ["R", "b2", "2", "b3", "3", "4", "b5", "5", "b6", "6", "b7", "7"];
/// The white keys' degrees, left to right.
const WHITE: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
/// The black keys' degrees, left to right.
const BLACK: [usize; 5] = [1, 3, 6, 8, 10];

/// The violet the original's accent uses for a degree that is on.
const ON: Color32 = Color32::from_rgb(0x94, 0x70, 0xe6);
/// A degree that is off.
const OFF: Color32 = Color32::from_rgb(0x3a, 0x3f, 0x45);
/// The key labels.
const KEY_TEXT: Color32 = Color32::from_rgb(0xd9, 0xdd, 0xe0);

/// The twelve round piano keys, five black above seven white: a tap toggles the Custom scale's degree, the root's
/// row lit as the original shows it.
fn degree_keyboard(
    ui: &mut Ui,
    _cx: &UiCtx,
    id: Id,
    r: Rect,
    module: &mut ModuleInstance,
    _state: &mut PanelState,
    _ink: Color32,
) -> Vec<usize> {
    let p = ui.painter();
    let w = r.width();
    let mut changed = Vec::new();
    let mut key = |deg: usize, white: bool| {
        let x = if white {
            r.left() + (WHITE.iter().position(|&d| d == deg).unwrap() as f32 + 0.5) * w / 7.0
        } else {
            r.left() + (BLACK.iter().position(|&d| d == deg).unwrap() as f32 + 1.0) * w / 7.0
        };
        let radius = if white { w / 7.0 * 0.42 } else { w / 7.0 * 0.28 };
        let c = pos2(x, if white { r.top() + 0.66 * r.height() } else { r.top() + 0.34 * r.height() });
        let rect = Rect::from_center_size(c, Vec2::splat(2.2 * radius));
        let resp = ui.interact(rect, id.with(("chroma key", deg)), Sense::click());
        if resp.clicked() {
            let v = module.params[DEGREES + deg];
            module.params[DEGREES + deg] = if v >= 0.5 { 0.0 } else { 1.0 };
            changed.push(DEGREES + deg);
        }
        let lit = module.params[DEGREES + deg] >= 0.5;
        p.circle_filled(c, radius, if lit { ON } else { OFF });
        p.text(
            c,
            Align2::CENTER_CENTER,
            DEGREE_NAMES[deg],
            eframe::egui::FontId::proportional(radius * 0.62),
            KEY_TEXT,
        );
    };
    for &deg in &BLACK {
        key(deg, false);
    }
    for &deg in &WHITE {
        key(deg, true);
    }
    changed
}

pub(in crate::panels) fn panel() -> Panel {
    Panel::new(vstack([
        // The bar: root, scale and octave, the original's three slots.
        hstack([
            menu_button(1, "Root").p(ROOT),
            menu_button(2, "Scale").p(SCALE),
            menu_button(3, "Octave").p(OCTAVE),
        ])
        .h(Size::U(2.62)),
        // The mix knob, big, with the output and shift knobs beside it.
        hstack([
            knob(4, "MIX").p(MIX).w(Size::U(7.0)),
            vstack([
                knob(5, "OUT").p(OUTPUT).h(Size::U(1.75)),
                knob(6, "SFT").p(SHIFT).h(Size::U(1.75)),
            ]),
        ])
        .h(Size::U(3.5)),
        // The degrees' params, bound to never-shown toggles; the keyboard display above edits them.
        hstack((0..12).map(|d| toggle(7 + d as u32, DEGREE_NAMES[d]).p(DEGREES + d)))
            .show(Show::Never),
        // The twelve round piano keys.
        display(19).h(Size::U(3.5)).draw(degree_keyboard),
        // The four EQ bands.
        hstack([
            knob(20, "HP").p(EQ1_FREQ),
            knob(21, "Mid F").p(EQ2_FREQ),
            knob(22, "Mid G").p(EQ2_GAIN),
            knob(23, "Mid 2 F").p(EQ3_FREQ),
        ])
        .h(Size::U(2.62)),
        hstack([
            knob(24, "Mid 2 G").p(EQ3_GAIN),
            knob(25, "Shelf F").p(EQ4_FREQ),
            knob(26, "Shelf G").p(EQ4_GAIN),
        ])
        .h(Size::U(2.62)),
    ]))
}
