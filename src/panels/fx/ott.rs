//! OTT (`flm_audio::ott`), UIHeight 9 U: FL Studio Mobile's own panel, the plug-in's face: its three band bars ([`bars`])
//! over eight knobs, the bands' gains beside Depth, then Time, In Gain, Upward, Downward. One page, no tab strip: the
//! plug-in has no more controls than this on its face either.
//!
//! **The bars** are the plug-in's: one per band, low on top, each a track whose handle is that band's Thresh, moving
//! from 0 % at the left to 200 % at the right, 100 % in the middle. Press a bar to take the band, then drag: the
//! handle follows the pointer and the band's Thresh goes with it. The bars are the display #21 (it has no param of
//! its own; what it changes are [`THRESH_L`], [`THRESH_M`] and [`THRESH_H`]).

use eframe::egui::{Align2, Color32, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use flm_audio::ott::{
    DEPTH, DOWNWARD, GAIN_H, GAIN_L, GAIN_M, IN_GAIN, THRESH_H, THRESH_L, THRESH_M, TIME, UPWARD,
    strength_percent,
};

use crate::metrics::Metrics;
use crate::panels::build::*;
use crate::ui::UiCtx;

/// The bands' Thresh params, low first.
const THRESHES: [usize; 3] = [THRESH_L, THRESH_M, THRESH_H];
/// The bands' names, as the bars letter them.
const NAMES: [&str; 3] = ["L", "M", "H"];

pub(in crate::panels) fn panel() -> Panel {
    Panel::new(vstack([
        display(21).draw(bars).h(Size::U(2.0)),
        hstack([
            knob(2, "Gain L").p(GAIN_L),
            knob(3, "Gain M").p(GAIN_M),
            knob(4, "Gain H").p(GAIN_H),
            knob(5, "Depth").p(DEPTH),
        ])
        .h(Size::U(2.4)),
        hstack([
            knob(6, "Time").p(TIME),
            knob(7, "In Gain").p(IN_GAIN),
            knob(8, "Upward").p(UPWARD),
            knob(9, "Downward").p(DOWNWARD),
        ])
        .h(Size::U(2.4)),
    ]))
}

/// Which bar a pass holds between passes (a press picks one, then the drag moves with the pointer).
#[derive(Clone, Copy, Default)]
struct Held {
    band: Option<usize>,
}

/// The three bars: the touch first (a press picks a band, then its x writes that band's Thresh), then the drawing.
fn bars(
    ui: &mut Ui,
    cx: &UiCtx,
    id: Id,
    rect: Rect,
    module: &mut ModuleInstance,
    _state: &mut PanelState,
    ink: Color32,
) -> Vec<usize> {
    let m = cx.m;
    let rows = rows(rect, m);
    // Clicks only, and the press is claimed for the drag: a press on a bar moves its handle, one elsewhere in the
    // rack still scrolls it.
    let _response = ui.interact(rect, id, Sense::click());
    let (at, pressed, down) = ui.input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
        )
    });
    let mut held: Held = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    let mut set = Vec::new();
    // A press picks the band under it and gives it the press's x; the frames while it is down follow the pointer.
    if pressed {
        held.band = at
            .filter(|at| rect.contains(*at))
            .and_then(|at| rows.iter().position(|row| at.y >= row.top() && at.y < row.bottom()));
        if held.band.is_some() {
            ui.ctx().set_dragged_id(id);
        }
    } else if !down {
        held.band = None;
    }
    if let (Some(band), Some(at)) = (held.band, at) {
        let v = ((at.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let p = THRESHES[band];
        if let Some(slot) = module.params.get_mut(p) {
            if *slot != v {
                *slot = v;
                set.push(p);
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(id, held));

    // The drawing: a trough a band, its fill up to the threshold, the handle there, the band's letter at the left.
    let colors = &cx.theme.colors;
    let trough = colors.control_fill.to_color32();
    // The part left of the handle: the band's colour, dimmed, so the handle reads as a threshold.
    let fill = ink.gamma_multiply(0.22);
    let text = colors.text.to_color32();
    let background = colors.background.to_color32();
    let px = 1.0 / m.ppp();
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, background);
    for (k, row) in rows.iter().enumerate() {
        let track = row.shrink2(vec2(0.0, px));
        painter.rect_filled(track, m.u(0.12), trough);
        let v = module.params.get(THRESHES[k]).copied().unwrap_or(0.5);
        let x = rect.left() + v.clamp(0.0, 1.0) * rect.width();
        let filled = Rect::from_min_max(track.min, pos2(x, track.max.y));
        painter.rect_filled(filled, m.u(0.12), fill);
        // 100 %: the unchanged threshold, a tick in the band's colour.
        let mid = rect.left() + rect.width() / 2.0;
        painter.rect_filled(
            Rect::from_x_y_ranges(mid..=mid + px, track.y_range()),
            0.0,
            ink.gamma_multiply(0.5),
        );
        painter.rect(
            track,
            m.u(0.12),
            Color32::TRANSPARENT,
            Stroke::new(px, background),
            StrokeKind::Inside,
        );
        let radius = (track.height() / 2.6).min(m.u(0.3));
        painter.circle(pos2(x, row.center().y), radius, ink, Stroke::new(px, text));
        // The letter at the left, the value at the right, both inside the bar.
        painter.text(
            pos2(rect.left() + m.u(0.3), row.center().y),
            Align2::LEFT_CENTER,
            NAMES[k],
            m.font_id(FontSize::Pt8),
            text,
        );
        painter.text(
            pos2(rect.right() - m.u(0.3), row.center().y),
            Align2::RIGHT_CENTER,
            format!("{:.0} %", strength_percent(v)),
            m.font_id(FontSize::Pt6),
            text.gamma_multiply(0.8),
        );
    }
    set
}

/// The three bands' rows in `rect`, low on top, with the gaps between them.
fn rows(rect: Rect, m: &Metrics) -> [Rect; 3] {
    let gap = m.u(0.08);
    let height = (rect.height() - 2.0 * gap) / 3.0;
    std::array::from_fn(|k| {
        let top = rect.top() + k as f32 * (height + gap);
        Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), height))
    })
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Pos2, Rect, pos2, vec2};

    use super::*;
    use crate::panels::tests::{Rig, U};

    /// The content rect of the 14 U × 8.5 U card.
    fn content() -> Rect {
        Rect::from_min_size(pos2(20.0, 80.0), vec2(14.0 * U, 7.0 * U))
    }

    /// The bars display, the first row of the panel.
    fn bars_rect() -> Rect {
        let content = content();
        Rect::from_min_size(content.min, vec2(content.width(), 2.0 * U))
    }

    fn rig() -> Rig {
        let panel = crate::panels::panel_for(flm_audio::ott::OTT)
            .expect("OTT has a panel")
            .clone();
        Rig::new(flm_audio::ott::OTT, panel, content())
    }

    /// A point on band `k`'s bar, `f` across it.
    fn at(k: usize, f: f32) -> Pos2 {
        let rect = bars_rect();
        let gap = 0.08 * U;
        let height = (rect.height() - 2.0 * gap) / 3.0;
        let top = rect.top() + k as f32 * (height + gap);
        pos2(rect.left() + f * rect.width(), top + height / 2.0)
    }

    #[test]
    fn a_tap_on_a_bar_writes_that_bands_thresh() {
        let mut rig = rig();
        let at = at(0, 0.25);
        // The press itself writes, so the pass reports the param (the renderer's `Edits`).
        rig.frame(vec![eframe::egui::Event::PointerMoved(at)]);
        rig.frame(vec![eframe::egui::Event::PointerButton {
            pos: at,
            button: eframe::egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        }]);
        assert!(rig.changed.contains(&THRESH_L), "{:?}", rig.changed);
        rig.frame(vec![eframe::egui::Event::PointerButton {
            pos: at,
            button: eframe::egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        }]);
        let v = rig.module.params[THRESH_L];
        assert!((v - 0.25).abs() < 0.02, "Thresh L {v}");
        // The other two keep their defaults.
        assert_eq!(rig.module.params[THRESH_M], 0.5);
        assert_eq!(rig.module.params[THRESH_H], 0.5);
    }

    #[test]
    fn a_drag_moves_the_handle_and_only_its_band() {
        let mut rig = rig();
        let (press, drag) = (at(2, 0.2), at(2, 0.8));
        rig.frame(vec![eframe::egui::Event::PointerMoved(press)]);
        rig.frame(vec![eframe::egui::Event::PointerButton {
            pos: press,
            button: eframe::egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        }]);
        rig.frame(vec![eframe::egui::Event::PointerMoved(drag)]);
        let v = rig.module.params[THRESH_H];
        assert!((v - 0.8).abs() < 0.02, "Thresh H {v}");
        assert_eq!(rig.module.params[THRESH_L], 0.5);
        assert_eq!(rig.module.params[THRESH_M], 0.5);
    }
}
