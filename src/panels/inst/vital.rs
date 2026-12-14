//! Vital (`flm_audio::vital_synth`), UIHeight 8.5 U: Honeydew's panel for the ported synth, a tab strip over six
//! pages. OSC is the wavetable and its unison, FILTER the SVF, ENV the two envelopes, LFO the modulator, MORPH the
//! spectral morph of the saw frame and MATRIX the three modulation rows.

use flm_audio::vital_synth::{
    AMP_ATTACK, AMP_DECAY, AMP_RELEASE, AMP_SUSTAIN, FILTER_ATTACK, FILTER_BLEND, FILTER_CUTOFF, FILTER_DECAY,
    FILTER_ENV_AMOUNT, FILTER_MODEL, FILTER_RELEASE, FILTER_RESONANCE, FILTER_STYLE, FILTER_SUSTAIN, LFO_AMOUNT, LFO_FADE, LFO_RATE,
    MATRIX_AMOUNT, MATRIX_DEST, MATRIX_SOURCE, OSC_DETUNE, OSC_DETUNE_POWER, OSC_DISTORTION, OSC_DISTORTION_AMOUNT,
    OSC_FRAME, OSC_LEVEL, OSC_MORPH, OSC_MORPH_AMOUNT, OSC_STACK_STYLE, OSC_UNISON, LFO_WAVE, PITCH_BEND, PORTAMENTO,
    TRANSPOSE, FM_AMOUNT, RM_AMOUNT, LFO_SYNC, KEYTRACK, FM_RATIO, LFO_AUDIO_RATE,
};

use crate::panels::build::*;

pub(in crate::panels) fn panel() -> Option<Panel> {
    Some(Panel::new(vstack([
        tabs(1, TABS).h(Size::U(1.25)),
        hstack([
            knob(2, "Frame").p(OSC_FRAME),
            knob(3, "Unison").p(OSC_UNISON),
            knob(4, "Detune").p(OSC_DETUNE),
            menu_button(5, "Distort").p(OSC_DISTORTION),
            knob(6, "Dist Amt").p(OSC_DISTORTION_AMOUNT),
            knob(7, "Level").p(OSC_LEVEL),
            knob(8, "Detune Power").p(OSC_DETUNE_POWER),
            menu_button(9, "Stack").p(OSC_STACK_STYLE),
        ])
        .h(Size::U(2.6))
        .show(Show::Tab(0)),
        hstack([
            knob(10, "Cutoff").p(FILTER_CUTOFF),
            knob(11, "Resonance").p(FILTER_RESONANCE),
            knob(12, "Blend").p(FILTER_BLEND),
            menu_button(13, "Style").p(FILTER_STYLE),
            knob(14, "Env Amt").p(FILTER_ENV_AMOUNT),
            menu_button(15, "Model").p(FILTER_MODEL),
        ])
        .h(Size::U(2.6))
        .show(Show::Tab(1)),
        vstack([
            hstack([
                text(16, "AMP").w(Size::U(1.2)),
                knob(17, "A").p(AMP_ATTACK),
                knob(18, "D").p(AMP_DECAY),
                knob(19, "S").p(AMP_SUSTAIN),
                knob(20, "R").p(AMP_RELEASE),
            ])
            ,
            hstack([
                text(21, "FILTER").w(Size::U(1.2)),
                knob(22, "A").p(FILTER_ATTACK),
                knob(23, "D").p(FILTER_DECAY),
                knob(24, "S").p(FILTER_SUSTAIN),
                knob(25, "R").p(FILTER_RELEASE),
            ])
            ,
        ])
        .h(Size::U(5.2))
        .show(Show::Tab(2)),
        hstack([
            knob(26, "Rate").p(LFO_RATE),
            knob(27, "Amount").p(LFO_AMOUNT),
            knob(28, "Fade").p(LFO_FADE),
            menu_button(29, "Wave").p(LFO_WAVE),
            toggle(52, "LFO Audio").p(LFO_AUDIO_RATE),
        ])
        .h(Size::U(2.6))
        .show(Show::Tab(3)),
        hstack([
            menu_button(30, "Morph").p(OSC_MORPH),
            knob(31, "Amt").p(OSC_MORPH_AMOUNT),
        ])
        .h(Size::U(2.6))
        .show(Show::Tab(4)),
        vstack([
            matrix_row(32, "1", 0),
            matrix_row(35, "2", 1),
            matrix_row(38, "3", 2),
        ])
        .h(Size::U(5.2))
        .show(Show::Tab(5)),
        hstack([
            knob(44, "Transpose").p(TRANSPOSE),
            knob(45, "Portamento").p(PORTAMENTO),
            knob(46, "Pitch Bend").p(PITCH_BEND),
            knob(47, "FM").p(FM_AMOUNT),
            knob(48, "RM").p(RM_AMOUNT),
            knob(49, "Keytrack").p(KEYTRACK),
            menu_button(50, "LFO Sync").p(LFO_SYNC),
            knob(51, "FM Ratio").p(FM_RATIO),
        ])
        .h(Size::U(2.6))
        .show(Show::Tab(6)),
    ])))
}

/// The tab strip's pages.
const TABS: &str = "OSC · FILTER · ENV · LFO · MORPH · MATRIX · VOICE";

/// One matrix row: its number, an XY pad whose X is the source and Y the destination — the drag editor — and the
/// amount, `#id` the first of the three.
fn matrix_row(id: u32, number: &'static str, row: usize) -> Part {
    hstack([
        text(id, number).w(Size::U(1.2)),
        xy_pad(id + 1, MATRIX_SOURCE[row], MATRIX_DEST[row]),
        knob(id + 2, "Amount").p(MATRIX_AMOUNT[row]),
    ])
}

/// The pad's axes: X picks the source, Y the destination; the label is left blank as the original's editor draws the
/// grid itself.

#[cfg(test)]
pub const REFERENCE: Reference = Reference {
    size: [14.0, 6.5],
    settings: &[],
    cases: &[
        Case {
            name: "OSC",
            tab: 0,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(2, Widget::Knob, "Frame", [0.0, 1.25, 1.75, 2.6]).p(1),
                row(3, Widget::Knob, "Unison", [1.75, 1.25, 1.75, 2.6]).p(2),
                row(4, Widget::Knob, "Detune", [3.5, 1.25, 1.75, 2.6]).p(3),
                row(5, Widget::MenuButton, "Distort", [5.25, 1.25, 1.75, 2.6]).p(4),
                row(6, Widget::Knob, "Dist Amt", [7.0, 1.25, 1.75, 2.6]).p(5),
                row(7, Widget::Knob, "Level", [8.75, 1.25, 1.75, 2.6]).p(6),
                row(8, Widget::Knob, "Detune Power", [10.5, 1.25, 1.75, 2.6]).p(36),
                row(9, Widget::MenuButton, "Stack", [12.25, 1.25, 1.75, 2.6]).p(37),
            ],
        },
        Case {
            name: "FILTER",
            tab: 1,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(10, Widget::Knob, "Cutoff", [0.0, 1.25, 2.33, 2.6]).p(7),
                row(11, Widget::Knob, "Resonance", [2.33, 1.25, 2.33, 2.6]).p(8),
                row(12, Widget::Knob, "Blend", [4.66, 1.25, 2.34, 2.6]).p(9),
                row(13, Widget::MenuButton, "Style", [7.0, 1.25, 2.33, 2.6]).p(10),
                row(14, Widget::Knob, "Env Amt", [9.33, 1.25, 2.33, 2.6]).p(11),
                row(15, Widget::MenuButton, "Model", [11.66, 1.25, 2.34, 2.6]).p(34),
            ],
        },
        Case {
            name: "ENV",
            tab: 2,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(16, Widget::Text, "AMP", [0.0, 1.25, 1.2, 2.6]).w(Size::U(1.2)),
                row(17, Widget::Knob, "A", [1.2, 1.25, 3.2, 2.6]).p(12),
                row(18, Widget::Knob, "D", [4.4, 1.25, 3.2, 2.6]).p(13),
                row(19, Widget::Knob, "S", [7.6, 1.25, 3.2, 2.6]).p(14),
                row(20, Widget::Knob, "R", [10.8, 1.25, 3.2, 2.6]).p(15),
                row(21, Widget::Text, "FILTER", [0.0, 3.85, 1.2, 2.6]).w(Size::U(1.2)),
                row(22, Widget::Knob, "A", [1.2, 3.85, 3.2, 2.6]).p(16),
                row(23, Widget::Knob, "D", [4.4, 3.85, 3.2, 2.6]).p(17),
                row(24, Widget::Knob, "S", [7.6, 3.85, 3.2, 2.6]).p(18),
                row(25, Widget::Knob, "R", [10.8, 3.85, 3.2, 2.6]).p(19),
            ],
        },
        Case {
            name: "MORPH",
            tab: 4,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(30, Widget::MenuButton, "Morph", [0.0, 1.25, 7.0, 2.6]).p(23),
                row(31, Widget::Knob, "Amt", [7.0, 1.25, 7.0, 2.6]).p(24),
            ],
        },
        Case {
            name: "MATRIX",
            tab: 5,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(32, Widget::Text, "1", [0.0, 1.25, 1.2, 1.73]).w(Size::U(1.2)),
                row(33, Widget::XyPad, "", [1.2, 1.25, 6.4, 1.73]).xy(25, 26),
                row(34, Widget::Knob, "Amount", [7.6, 1.25, 6.4, 1.73]).p(27),
                row(35, Widget::Text, "2", [0.0, 2.98, 1.2, 1.73]).w(Size::U(1.2)),
                row(36, Widget::XyPad, "", [1.2, 2.98, 6.4, 1.73]).xy(28, 29),
                row(37, Widget::Knob, "Amount", [7.6, 2.98, 6.4, 1.73]).p(30),
                row(38, Widget::Text, "3", [0.0, 4.71, 1.2, 1.73]).w(Size::U(1.2)),
                row(39, Widget::XyPad, "", [1.2, 4.71, 6.4, 1.73]).xy(31, 32),
                row(40, Widget::Knob, "Amount", [7.6, 4.71, 6.4, 1.73]).p(33),
            ],
        },
        Case {
            name: "LFO",
            tab: 3,
            params: &[],
            settings: &[],
            flags: &[],
            rows: &[
                row(1, Widget::Tabs, TABS, [0.0, 0.0, 14.0, 1.25]).h(Size::U(1.25)),
                row(26, Widget::Knob, "Rate", [0.0, 1.25, 2.8, 2.6]).p(20),
                row(27, Widget::Knob, "Amount", [2.8, 1.25, 2.8, 2.6]).p(21),
                row(28, Widget::Knob, "Fade", [5.6, 1.25, 2.8, 2.6]).p(22),
                row(29, Widget::MenuButton, "Wave", [8.4, 1.25, 2.8, 2.6]).p(35),
                row(52, Widget::Toggle, "LFO Audio", [11.2, 1.25, 2.8, 2.6]).p(46),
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
                row(44, Widget::Knob, "Transpose", [0.0, 1.25, 1.75, 2.6]).p(40),
                row(45, Widget::Knob, "Portamento", [1.75, 1.25, 1.75, 2.6]).p(38),
                row(46, Widget::Knob, "Pitch Bend", [3.5, 1.25, 1.75, 2.6]).p(39),
                row(47, Widget::Knob, "FM", [5.25, 1.25, 1.75, 2.6]).p(41),
                row(48, Widget::Knob, "RM", [7.0, 1.25, 1.75, 2.6]).p(42),
                row(49, Widget::Knob, "Keytrack", [8.75, 1.25, 1.75, 2.6]).p(44),
                row(50, Widget::MenuButton, "LFO Sync", [10.5, 1.25, 1.75, 2.6]).p(43),
                row(51, Widget::Knob, "FM Ratio", [12.25, 1.25, 1.75, 2.6]).p(45),
            ],
        },
    ],
};
