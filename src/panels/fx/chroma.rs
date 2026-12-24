//! Chroma ([`flm_audio::chroma`]), UIHeight 13.75 U: three pages — SNAP (the pitch settings), DEGREES (the Custom
//! scale's twelve degrees, by their semitone names) and EQ (the four bands). One page a tab.

use flm_audio::chroma::{
    DEGREES, EQ1_FREQ, EQ2_FREQ, EQ2_GAIN, EQ3_FREQ, EQ3_GAIN, EQ4_FREQ, EQ4_GAIN, MIX, OCTAVE, OUTPUT, ROOT, SCALE,
    SHIFT,
};

use crate::panels::build::*;

/// The tab strip's pages.
const TABS: &str = "SNAP · DEGREES · EQ";

/// The twelve degrees' names, semitones from the root.
const DEGREE_NAMES: [&str; 12] = ["R", "b2", "2", "b3", "3", "4", "b5", "5", "b6", "6", "b7", "7"];

/// Three Custom-scale degree toggles, `start` the first of them.
fn degree_row(id: u32, start: usize) -> Part {
    hstack([
        toggle(id, DEGREE_NAMES[start]).p(DEGREES + start),
        toggle(id + 1, DEGREE_NAMES[start + 1]).p(DEGREES + start + 1),
        toggle(id + 2, DEGREE_NAMES[start + 2]).p(DEGREES + start + 2),
    ])
}

pub(in crate::panels) fn panel() -> Panel {
    Panel::new(vstack([
        tabs(1, TABS).h(Size::U(1.25)),
        // SNAP: where the pitch lands.
        vstack([
            hstack([
                menu_button(2, "Root").p(ROOT),
                menu_button(3, "Scale").p(SCALE),
                menu_button(4, "Octave").p(OCTAVE),
            ])
            .h(Size::U(2.62)),
            hstack([
                knob(5, "Shift").p(SHIFT),
                knob(6, "Mix").p(MIX),
                knob(7, "Output").p(OUTPUT),
            ])
            .h(Size::U(2.62)),
        ])
        .show(Show::Tab(0)),
        // DEGREES: the Custom scale.
        vstack([
            degree_row(8, 0).h(Size::U(2.62)),
            degree_row(11, 3).h(Size::U(2.62)),
            degree_row(14, 6).h(Size::U(2.62)),
            degree_row(17, 9).h(Size::U(2.62)),
        ])
        .show(Show::Tab(1)),
        // EQ: the four bands on the wet path.
        vstack([
            hstack([
                knob(20, "EQ 1 Freq").p(EQ1_FREQ),
                knob(21, "EQ 2 Freq").p(EQ2_FREQ),
                knob(22, "EQ 2 Gain").p(EQ2_GAIN),
            ])
            .h(Size::U(2.62)),
            hstack([
                knob(23, "EQ 3 Freq").p(EQ3_FREQ),
                knob(24, "EQ 3 Gain").p(EQ3_GAIN),
                knob(25, "EQ 4 Freq").p(EQ4_FREQ),
            ])
            .h(Size::U(2.62)),
            hstack([knob(26, "EQ 4 Gain").p(EQ4_GAIN).w(Size::U(4.66))]).h(Size::U(2.62)),
        ])
        .show(Show::Tab(2)),
    ]))
}
