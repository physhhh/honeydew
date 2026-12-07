//! Paints the approved Vital layout from the data table in `layout.rs`.

use os_ui::{Canvas, Color, Font, Rect};

use crate::editor::value_of;
use crate::layout::{self, Widget};
use crate::params::VitalParams;

const BG: u32 = 0x0d141c;
const PANEL: u32 = 0x1b2533;
const PANEL_HI: u32 = 0x243140;
const LINE: u32 = 0x2c3a4a;
const TEXT: u32 = 0xdfeef3;
const DIM: u32 = 0x6b7688;
const CYAN: u32 = 0x4be0d0;
const PURPLE: u32 = 0xa78bfa;

fn c(v: u32) -> Color { Color::rgb(v) }

pub fn paint(cv: &mut Canvas, p: &VitalParams, custom: &[[f32; 64]; 3], drawn: &[bool; 3], lfo: &[f32; 64], lfo_custom: bool, env_idx: usize, lfo_idx: usize) {
    cv.fill_rect(Rect::new(0.0, 0.0, layout::W, layout::H), c(BG));
    cv.fill_rect(Rect::new(0.0, 0.0, layout::LEFT_W, layout::H), c(0x0c0e11));
    cv.line(layout::LEFT_W, layout::TOP_H, layout::LEFT_W, layout::H, 1.0, c(LINE));
    cv.line(layout::LEFT_W, layout::TOP_H, layout::W, layout::TOP_H, 1.0, c(LINE));
    cv.text(Font::new(20).bold(), 10.0, 34.0, c(CYAN), "VITAL");

    fn panel(cv: &mut Canvas, r: Rect, fill: u32, line: u32) {
        cv.fill_rect(r, c(fill));
        cv.line(r.x, r.y, r.right(), r.y, 1.0, c(line));
        cv.line(r.x, r.bottom(), r.right(), r.bottom(), 1.0, c(line));
        cv.line(r.x, r.y, r.x, r.bottom(), 1.0, c(line));
        cv.line(r.right(), r.y, r.right(), r.bottom(), 1.0, c(line));
    }
    for i in 0..3 {
        panel(cv, Rect::new(72.0, 58.0 + i as f32 * 128.0, 604.0, 122.0), PANEL, LINE);
    }
    panel(cv, Rect::new(72.0, 442.0, 604.0, 54.0), PANEL, LINE);
    for i in 0..2 {
        let on = if i == 0 { p.filter1_on.value() } else { p.filter2_on.value() } > 0.5;
        panel(cv, Rect::new(72.0 + i as f32 * 302.0, 500.0, 294.0, 156.0), if on { PANEL } else { 0x141b24 }, LINE);
    }
    panel(cv, Rect::new(676.0, 56.0, 592.0, 222.0), PANEL, LINE);
    panel(cv, Rect::new(676.0, 286.0, 592.0, 176.0), PANEL, LINE);
    panel(cv, Rect::new(676.0, 470.0, 592.0, 186.0), PANEL, LINE);

    for i in 0..3 {
        let y = 56.0 + i as f32 * 128.0;
        let on = p.osc_on(i) > 0.5;
        panel(cv, Rect::new(72.0, y + 2.0, 604.0, 122.0), if on { PANEL } else { 0x14171b }, LINE);
    }

    // OSC waveforms
    for i in 0..3 {
        let box_r = Rect::new(272.0, 56.0 + i as f32 * 128.0 + 26.0, 180.0, 94.0);
        cv.fill_rect(box_r, c(0x0a0c10));
        cv.line(box_r.x, box_r.y, box_r.right(), box_r.y, 1.0, c(0x1c2229));
        cv.line(box_r.x, box_r.bottom(), box_r.right(), box_r.bottom(), 1.0, c(0x1c2229));
        let on = p.osc_on(i) > 0.5;
        let shape = (match i { 0 => p.osc1_shape.value(), 1 => p.osc2_shape.value(), _ => p.osc3_shape.value() } * 5.0) as usize;
        let mid = box_r.cy();
        let amp = box_r.h * 0.30;
        let has_custom = drawn[i];
        let mut prev = (box_r.x + 6.0, mid);
        for k in 1..=120 {
            let t = k as f32 / 120.0;
            let v = if has_custom {
                let pos = t * 63.0;
                let i0 = pos.floor() as usize;
                let i1 = (i0 + 1).min(63);
                let f = pos - i0 as f32;
                custom[i][i0] * (1.0 - f) + custom[i][i1] * f
            } else {
                let ph = t;
                match shape {
                    0 => (ph * std::f32::consts::TAU).sin(),
                    1 => ((ph * std::f32::consts::TAU).sin() * 1.6).tanh(),
                    3 => if ph < 0.5 { 1.0 } else { -1.0 },
                    _ => 2.0 * ((ph + 0.5) % 1.0) - 1.0,
                }
            };
            let pt = (box_r.x + 6.0 + t * (box_r.w - 12.0), mid - v.clamp(-1.0, 1.0) * amp);
            cv.line(prev.0, prev.1, pt.0, pt.1, 2.0, c(if on { CYAN } else { 0x4a525c }));
            prev = pt;
        }
    }


    for it in layout::voice() {
        let r = it.rect;
        match &it.widget {
            Widget::Knob { id, label, r: rad } => {
                let v = value_of(p, id).clamp(0.0, 1.0);
                let dimmed = *id == "legato";
                let (cx, cy) = (r.cx(), r.cy());
                cv.fill_circle(cx, cy, *rad, c(PANEL_HI));
                cv.fill_circle(cx, cy, *rad - 2.0, c(0x11151a));
                let a = -2.356 + v * 4.712;
                cv.line(cx, cy, cx + a.cos() * (*rad - 4.0), cy + a.sin() * (*rad - 4.0), 2.0, c(if dimmed { DIM } else { CYAN }));
                if !label.is_empty() {
                    cv.text_center(Font::new(9), Rect::new(r.x - 6.0, r.bottom() + 2.0, r.w + 12.0, 12.0), c(DIM), label);
                }
            }
            Widget::Chip { id, values, labels } => {
                let mut now = value_of(p, id);
                if id.contains("shp") {
                    now *= 5.0;
                }
                let idx = values.iter().position(|v| (*v - now).abs() < 0.5).unwrap_or(0);
                cv.fill_rect(r, c(PANEL_HI));
                cv.line(r.x, r.y, r.right(), r.y, 1.0, c(LINE));
                cv.text_center(Font::new(9), r, c(CYAN), labels.get(idx).copied().unwrap_or(""));
            }
            Widget::Cell { id, title } => {
                let k = if id.starts_with("o1") { 0 } else if id.starts_with("o2") { 1 } else { 2 };
                let on = p.osc_on(k) > 0.5;
                panel(cv, r, if on { 0x15191f } else { 0x111317 }, LINE);
                // 1) header band
                cv.fill_rect(Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, 14.0), c(PANEL_HI));
                cv.text(Font::new(8), r.x + 5.0, r.y + 11.0, c(if on { DIM } else { 0x4a525c }), title);
                let modes = ["--", "WAVE", "PHASE", "LEVEL", "PAN", "SPEC", "WARP"];
                let (value, norm, is_mode) = if id.ends_with("uni") {
                    let u = [p.osc1_unison.value(), p.osc2_unison.value(), p.osc3_unison.value()][k];
                    let d = [p.osc1_detune.value(), p.osc2_detune.value(), p.osc3_detune.value()][k];
                    (format!("{:.0}v {:.0}%", u, d * 100.0), (u - 1.0) / 15.0, false)
                } else if id.ends_with("ph") {
                    let ph = [p.osc1_phase.value(), p.osc2_phase.value(), p.osc3_phase.value()][k];
                    (format!("{:.0} 100%", ph * 360.0), ph, false)
                } else {
                    let m = p.osc_morph(k);
                    (modes[(m as usize).min(6)].to_string(), m / 6.0, true)
                };
                if !is_mode {
                    cv.text_right(Font::new(8), r.right() - 5.0, r.y + 11.0, c(if on { TEXT } else { 0x4a525c }), &value);
                }
                // 2) knob band
                let has_bar = title.is_empty();
                let (cx, cy, rr) = (r.cx(), r.y + 14.0 + (r.h - 14.0 - if has_bar { 13.0 } else { 0.0 }) * 0.5, 14.0);
                cv.fill_circle(cx, cy, rr + 2.0, c(PANEL_HI));
                cv.fill_circle(cx, cy, rr, c(0x11151a));
                let mut prev = (cx + rr * 2.094f32.cos(), cy + rr * 2.094f32.sin());
                for i in 1..=32 {
                    let a = 2.094f32 + 5.236f32 * (i as f32 / 32.0);
                    let q = (cx + rr * a.cos(), cy + rr * a.sin());
                    cv.line(prev.0, prev.1, q.0, q.1, 1.5, c(LINE));
                    prev = q;
                }
                let end = 2.094f32 + 5.236 * norm.clamp(0.0, 1.0);
                let mut prev = (cx + rr * 2.094f32.cos(), cy + rr * 2.094f32.sin());
                for i in 1..=32 {
                    let a = 2.094f32 + 5.236 * norm.clamp(0.0, 1.0) * (i as f32 / 32.0);
                    let q = (cx + rr * a.cos(), cy + rr * a.sin());
                    cv.line(prev.0, prev.1, q.0, q.1, 2.0, c(if on { CYAN } else { 0x4a525c }));
                    prev = q;
                }
                cv.line(cx + end.cos() * (rr - 7.0), cy + end.sin() * (rr - 7.0), cx + end.cos() * (rr - 1.0), cy + end.sin() * (rr - 1.0), 1.5, c(if on { TEXT } else { 0x4a525c }));
                // 3) selector band
                if has_bar {
                    let bar = Rect::new(r.x + 4.0, r.y + r.h - 13.0, r.w - 8.0, 11.0);
                    cv.fill_rect(bar, c(0x1c2229));
                    cv.text_center(Font::new(8), bar, c(if on { DIM } else { 0x4a525c }), &value);
                    cv.text(Font::new(8), bar.x + 3.0, bar.bottom() - 2.0, c(DIM), "<");
                    cv.text_right(Font::new(8), bar.right() - 3.0, bar.bottom() - 2.0, c(DIM), ">");
                }
            }
            Widget::Slider { .. } => {
                cv.fill_rect(r, c(0x11151a));
                cv.line(r.x + 4.0, r.y + 4.0, r.x + 4.0, r.bottom() - 4.0, 2.0, c(LINE));
            }
            Widget::Curve { id } => {
                if *id == "f1cut" || *id == "f2cut" {
                    continue;
                }
                cv.fill_rect(r, c(0x0a0c10));
                cv.line(r.x, r.y, r.right(), r.y, 1.0, c(0x1c2229));
                cv.line(r.x, r.bottom(), r.right(), r.bottom(), 1.0, c(0x1c2229));
                if *id == "env1" {
                    for k in 0..8 {
                        let x = r.x + r.w * k as f32 / 8.0;
                        cv.line(x, r.y, x, r.bottom(), 1.0, c(0x161b21));
                    }
                }
                if *id == "lfo" {
                    for k in 1..8 {
                        let x = r.x + r.w * k as f32 / 8.0;
                        let y = r.y + r.h * k as f32 / 8.0;
                        cv.line(x, r.y, x, r.bottom(), 1.0, c(0x161b21));
                        cv.line(r.x, y, r.right(), y, 1.0, c(0x161b21));
                    }
                    for i in 0..16 {
                        let t = i as f32 / 15.0;
                        let x = r.x + 8.0 + t * (r.w - 16.0);
                        let v = if t <= 0.45 { -0.8 + (t / 0.45) * 1.8 } else { 1.0 - ((t - 0.45) / 0.55) * 1.9 };
                        let y = r.cy() - v * r.h * 0.34;
                        if i % 2 == 0 { cv.fill_circle(x, y, 2.5, c(PURPLE)); }
                        else { cv.fill_circle(x, y, 5.5, c(PURPLE)); cv.fill_circle(x, y, 3.0, c(0x0a0c10)); }
                    }
                }
            }
            Widget::Tab { index } => {
                let selected = if r.y < 50.0 {
                    *index == 0
                } else if r.y < 280.0 {
                    *index == env_idx
                } else {
                    *index == lfo_idx
                };
                cv.fill_rect(r, c(if selected { 0x243140 } else { PANEL_HI }));
                if r.y < 50.0 {
                    let name = ["VOICE", "MATRIX", "ADVANCED"][*index as usize % 3];
                    let col = if selected { CYAN } else { DIM };
                    cv.text_center(Font::new(10), r, c(col), name);
                } else {
                    cv.text_center(Font::new(9), r, c(if selected { CYAN } else { DIM }), &format!("{}", index + 1));
                }
            }
            Widget::Icon { kind, osc } => {
                let on = p.osc_on((*osc).min(2)) > 0.5;
                let col = if on { CYAN } else { 0x5a636e };
                cv.fill_rect(r, c(0x1c2229));
                cv.line(r.x, r.y, r.right(), r.y, 1.0, c(LINE));
                cv.line(r.x, r.bottom(), r.right(), r.bottom(), 1.0, c(LINE));
                cv.line(r.x, r.y, r.x, r.bottom(), 1.0, c(LINE));
                cv.line(r.right(), r.y, r.right(), r.bottom(), 1.0, c(LINE));
                match kind {
                    crate::layout::IconKind::Draw => {
                        cv.line(r.x + 7.0, r.bottom() - 7.0, r.right() - 8.0, r.y + 8.0, 2.0, c(col));
                        cv.line(r.x + 7.0, r.bottom() - 7.0, r.x + 12.0, r.bottom() - 9.0, 2.0, c(col));
                    }
                    crate::layout::IconKind::Import => {
                        cv.line(r.x + 8.0, r.cy(), r.right() - 8.0, r.cy(), 2.0, c(col));
                        cv.line(r.cx(), r.y + 8.0, r.cx(), r.bottom() - 8.0, 2.0, c(col));
                    }
                }
            }
            Widget::Text { .. } => {}
        }
    }

    for i in 0..2 {
        let x = 72.0 + i as f32 * 302.0;
        let on = if i == 0 { p.filter1_on.value() } else { p.filter2_on.value() } > 0.5;
        cv.fill_circle(x + 18.0, 516.0, 8.0, c(if on { 0x6fd67f } else { 0x3a424c }));
        cv.fill_circle(x + 18.0, 516.0, 5.0, c(if on { 0x1a1f26 } else { 0x14171b }));
        cv.text(Font::new(11), x + 32.0, 521.0, c(if on { 0xff9f43 } else { DIM }), &format!("FILTER {}", i + 1));
        let style = if i == 0 { p.filter1_style.value() } else { p.filter2_style.value() } as usize;
        let chip = Rect::new(x + 210.0, 618.0, 76.0, 24.0);
        cv.fill_rect(chip, c(PANEL_HI));
        let names = ["ANALOG", "DIRTY", "LADDER", "DIGITAL", "DIODE", "FORMANT", "COMB", "PHASER"];
        cv.text_center(Font::new(10), chip, c(if on { CYAN } else { DIM }), names[style.min(7)]);
    }
    // left column: vertical ENV/LFO titles
    for (k, ch) in ["E", "N", "V"].iter().enumerate() {
        cv.text(Font::new(9), 679.0, 152.0 + k as f32 * 11.0, c(CYAN), ch);
    }
    for (k, ch) in ["L", "F", "O"].iter().enumerate() {
        cv.text(Font::new(9), 679.0, 402.0 + k as f32 * 11.0, c(PURPLE), ch);
    }
    // OSC row headers: panel, on/off dot, title
    for i in 0..3 {
        let y = 56.0 + i as f32 * 128.0;
        let on = p.osc_on(i) > 0.5;
        cv.fill_circle(84.0, y + 12.0, 8.0, c(if on { 0x6fd67f } else { 0x3a424c }));
        cv.fill_circle(84.0, y + 12.0, 5.0, c(if on { 0x1a1f26 } else { 0x14171b }));
        cv.text(Font::new(12), 136.0, y + 20.0, c(if on { CYAN } else { DIM }), &format!("OSC {}", i + 1));
    }

    // ENV curve with hollow handles
    {
        let r = Rect::new(716.0, 60.0, 548.0, 130.0);
        cv.fill_rect(r, c(0x0a0c10));
        cv.line(r.x, r.y, r.right(), r.y, 1.0, c(0x1c2229));
        let a = p.env1_attack.value();
        let d = p.env1_decay.value();
        let sus = p.env1_sustain.value();
        let rel = p.env1_release.value();
        let (x0, x1, yb, yt) = (r.x + 8.0, r.right() - 8.0, r.bottom() - 8.0, r.y + 10.0);
        let ys = yb - (yb - yt) * sus;
        let p1 = (x0 + 20.0 + a * 90.0, yt);
        let p2 = (p1.0 + 30.0 + d * 90.0, ys);
        let p3 = (x1 - 30.0 - rel * 90.0, ys);
        for (ax, ay, bx, by) in [(x0, yb, p1.0, p1.1), (p1.0, p1.1, p2.0, p2.1), (p2.0, p2.1, p3.0, ys), (p3.0, ys, x1, yb)] {
            cv.line(ax, ay, bx, by, 2.0, c(CYAN));
        }
        for (x, y) in [p1, p2, (p3.0, ys)] {
            cv.fill_circle(x, y, 5.0, c(CYAN));
            cv.fill_circle(x, y, 2.5, c(0x0a0c10));
        }
    }

    // LFO curve line
    {
        let r = Rect::new(716.0, 286.0, 548.0, 110.0);
        let mut prev: Option<(f32, f32)> = None;
        let has_custom = lfo_custom;
        for i in 0..64 {
            let t = i as f32 / 63.0;
            let x = r.x + 8.0 + t * (r.w - 16.0);
            let v = if has_custom { lfo[i] } else if t <= 0.45 { -0.8 + (t / 0.45) * 1.8 } else { 1.0 - ((t - 0.45) / 0.55) * 1.9 };
            let y = r.cy() - v * r.h * 0.34;
            if let Some(q) = prev { cv.line(q.0, q.1, x, y, 2.0, c(PURPLE)); }
            prev = Some((x, y));
        }
        cv.text(Font::new(9), r.x + 10.0, r.y + 14.0, c(PURPLE), "CUSTOM");
    }

    // FILTER curves (lowpass: flat -> knee -> slope -> floor)
    for i in 0..2 {
        let x = 72.0 + i as f32 * 302.0;
        let on = if i == 0 { p.filter1_on.value() } else { p.filter2_on.value() } > 0.5;
        let cutoff = (if i == 0 { p.filter1_cutoff.value() } else { p.filter2_cutoff.value() }).clamp(0.3, 0.95);
        let reso = if i == 0 { p.filter1_resonance.value() } else { p.filter2_resonance.value() };
        let r = Rect::new(x + 6.0, 504.0, 282.0, 56.0);
        cv.fill_rect(r, c(if on { 0x0a0c10 } else { 0x10161d }));
        let col = if on { 0xffb03a } else { 0x50565e };
        let mut prev: Option<(f32, f32)> = None;
        for k in 0..40 {
            let t = k as f32 / 39.0;
            let gain = if t < cutoff {
                1.0 + (1.0 - t / cutoff) * 0.0 + (reso * 0.25 * (1.0 - ((t - cutoff).abs() / 0.12).min(1.0)))
            } else {
                (1.0 - (t - cutoff) / (1.0 - cutoff) * 0.85).max(0.12)
            };
            let xx = r.x + 4.0 + t * (r.w - 8.0);
            let yy = r.bottom() - 8.0 - gain.clamp(0.0, 1.2) * (r.h - 16.0);
            if let Some(q) = prev { cv.line(q.0, q.1, xx, yy, 2.0, c(col)); }
            prev = Some((xx, yy));
        }
    }

    // NOISE row
    {
        let noise = p.noise_on.value() > 0.5;
        cv.fill_circle(90.0, 472.0, 8.0, c(if noise { 0x6fd67f } else { 0x3a424c }));
        cv.fill_circle(90.0, 472.0, 5.0, c(if noise { 0x1a1f26 } else { 0x14171b }));
        cv.text(Font::new(11), 102.0, 476.0, c(if noise { 0x6fd67f } else { DIM }), "NOISE");
    }

    // FILTER titles + on-dots on top of the curve boxes
    for i in 0..2 {
        let x = 72.0 + i as f32 * 302.0;
        let on = if i == 0 { p.filter1_on.value() } else { p.filter2_on.value() } > 0.5;
        cv.fill_circle(x + 18.0, 516.0, 8.0, c(if on { 0x6fd67f } else { 0x3a424c }));
        cv.fill_circle(x + 18.0, 516.0, 5.0, c(if on { 0x1a1f26 } else { 0x14171b }));
        cv.text(Font::new(11), x + 32.0, 521.0, c(if on { 0xff9f43 } else { DIM }), &format!("FILTER {}", i + 1));
    }

    let kw = (layout::W - layout::LEFT_W) / 14.0;
    for i in 0..14 {
        let r = Rect::new(layout::LEFT_W + i as f32 * kw, layout::KEY_Y, kw - 1.0, 60.0);
        cv.fill_rect(r, c(0xe8e8e8));
        cv.line(r.x, r.y, r.x, r.bottom(), 1.0, c(0x333333));
    }
    for i in 0..14 {
        if [0usize, 1, 3, 4, 5].contains(&(i % 7)) {
            let bw = kw * 0.5;
            let bx = layout::LEFT_W + (i as f32 + 1.0) * kw - bw * 0.5;
            cv.fill_rect(Rect::new(bx, layout::KEY_Y, bw, 38.0), c(0x121216));
        }
    }
    let _ = TEXT;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paints_without_panic() {
        let p = VitalParams::default();
        let mut cv = Canvas::new(layout::W as u32, layout::H as u32, 1.0).unwrap();
        paint(&mut cv, &p, &[[0.0f32; 64]; 3], &[false; 3], &[0.0f32; 64], false, 0, 0);
    }
}
