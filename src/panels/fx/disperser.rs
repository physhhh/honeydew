//! Disperser ([`flm_audio::disperser`]), UIHeight 6.5 U: the phase curve over three knobs — Frequency, Spread and
//! Amount. One page, no tab strip. The curve is the plug-in's face: the total phase the stack of all-pass sections
//! moves at each frequency, drawn over a log-frequency axis, so a bigger Amount reads as a taller phase wrap.

use eframe::egui::{Color32, Id, Rect, Stroke, Ui, pos2};
use flm_audio::disperser::{AMOUNT, FREQUENCY, SPREAD, amount_sections, frequency_hz, spread_hz};

use crate::panels::build::*;
use crate::ui::UiCtx;

pub(in crate::panels) fn panel() -> Panel {
    Panel::new(vstack([
        display(1).draw(curve).h(Size::U(2.1)),
        hstack([
            knob(2, "Frequency").p(FREQUENCY),
            knob(3, "Spread").p(SPREAD),
            knob(4, "Amount").p(AMOUNT),
        ])
        .h(Size::U(2.4)),
    ]))
}

/// The phase curve: the total phase (0…2π, folded) over log frequency 20 Hz…20 kHz. Read-only.
fn curve(
    ui: &mut Ui,
    cx: &UiCtx,
    _id: Id,
    rect: Rect,
    module: &mut ModuleInstance,
    _state: &mut PanelState,
    ink: Color32,
) -> Vec<usize> {
    let m = cx.m;
    let colors = &cx.theme.colors;
    let px = 1.0 / m.ppp();
    let painter = ui.painter();
    let background = colors.background.to_color32();
    let text = colors.text.to_color32();
    let grid = text.gamma_multiply(0.22);

    painter.rect_filled(rect, 0.0, background);

    let at = |i: usize| module.params.get(i).copied().unwrap_or(0.5);
    let cutoff = frequency_hz(at(FREQUENCY));
    let bandwidth = spread_hz(at(SPREAD));
    let sections = amount_sections(at(AMOUNT));
    let rate = crate::panels::sample_rate(ui);
    let rate = if rate.is_finite() && rate > 0.0 {
        rate
    } else {
        48_000.0
    };

    // The phase grid: 0°, 180° and 360° at the bottom, middle and top.
    for k in 0..=2 {
        let y = rect.bottom() - (k as f32 / 2.0) * rect.height();
        painter.line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            Stroke::new(px, grid),
        );
    }

    // The curve itself, folded into one turn.
    let fmin = 20.0_f32.ln();
    let fmax = 20_000.0_f32.ln();
    let steps = 256;
    let mut points = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let frequency = (fmin + (fmax - fmin) * t).exp();
        let phase = flm_audio::disperser::phase_response(cutoff, bandwidth, rate, sections, frequency);
        let x = rect.left() + t * rect.width();
        let y = rect.bottom() - (phase / std::f32::consts::TAU) * rect.height();
        points.push(pos2(x, y));
    }
    painter.add(eframe::egui::Shape::line(points, Stroke::new(1.5 * px, ink)));

    // The axis labels.
    painter.text(
        pos2(rect.left() + m.u(0.2), rect.top() + m.u(0.1)),
        eframe::egui::Align2::LEFT_TOP,
        "20 Hz",
        m.font_id(crate::metrics::FontSize::Pt6),
        text.gamma_multiply(0.7),
    );
    painter.text(
        pos2(rect.right() - m.u(0.2), rect.top() + m.u(0.1)),
        eframe::egui::Align2::RIGHT_TOP,
        "20 kHz",
        m.font_id(crate::metrics::FontSize::Pt6),
        text.gamma_multiply(0.7),
    );

    Vec::new()
}
