//! Offscreen SVG of a module panel: what the renderer paints, as a file to look at without a window.
//!
//! `PANEL_SVG_DIR=/some/dir cargo test --lib the_ott_panel_saves_its_pages_as_svg -- --ignored` writes one SVG a page.
//! Text goes out as `<text>` in the UI's font, so the page needs that font installed (or an SVG viewer with it) to look
//! right; the layout, the colours and the shapes are the renderer's own.

use eframe::egui::epaint::{ClippedShape, ColorMode, Shape, TextShape};
use eframe::egui::{Color32, Pos2, Rect, Vec2};

/// The UI's font family, as an SVG `font-family` names it.
const FONT: &str = "Open Sans SemiCondensed";

/// `shapes` as an SVG of `size` points over `background`, with `origin` (the card's top left, in the shapes' points)
/// at the file's top left.
pub(crate) fn svg(shapes: &[ClippedShape], size: Vec2, origin: Pos2, background: Color32) -> String {
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.0}\" height=\"{h:.0}\" \
         viewBox=\"0 0 {w:.0} {h:.0}\">\n",
        w = size.x,
        h = size.y
    );
    out.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{:.0}\" height=\"{:.0}\" fill=\"{}\"/>\n",
        size.x,
        size.y,
        hex(background)
    ));
    out.push_str(&format!(
        "<clipPath id=\"card\"><rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.0}\" height=\"{:.0}\"/></clipPath>\n",
        origin.x, origin.y, size.x, size.y
    ));
    // The translate outside, the clip inside: a clip-path is read in the coordinate system the element is stacked
    // in, before its own transform.
    out.push_str(&format!(
        "<g transform=\"translate({:.2} {:.2})\"><g clip-path=\"url(#card)\">\n",
        -origin.x, -origin.y
    ));
    for clipped in shapes {
        walk(&clipped.shape, &mut out);
    }
    out.push_str("</g></g>\n");
    out.push_str("</svg>\n");
    out
}

fn walk(shape: &Shape, out: &mut String) {
    match shape {
        Shape::Noop => {}
        Shape::Vec(shapes) => {
            for shape in shapes {
                walk(shape, out);
            }
        }
        Shape::Circle(c) => {
            out.push_str(&format!(
                "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\"{}/>\n",
                c.center.x,
                c.center.y,
                c.radius,
                hex(c.fill),
                stroke_attrs(c.stroke.width, c.stroke.color)
            ));
        }
        Shape::Ellipse(e) => {
            out.push_str(&format!(
                "<ellipse cx=\"{:.2}\" cy=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{}\"{}/>\n",
                e.center.x,
                e.center.y,
                e.radius.x,
                e.radius.y,
                hex(e.fill),
                stroke_attrs(e.stroke.width, e.stroke.color)
            ));
        }
        Shape::LineSegment { points, stroke } => {
            out.push_str(&format!(
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\"{} stroke-linecap=\"round\"/>\n",
                points[0].x,
                points[0].y,
                points[1].x,
                points[1].y,
                stroke_attrs(stroke.width, stroke.color)
            ));
        }
        Shape::Path(p) => {
            if p.points.is_empty() {
                return;
            }
            let mut d = String::new();
            for (i, point) in p.points.iter().enumerate() {
                let cmd = if i == 0 { 'M' } else { 'L' };
                d.push_str(&format!("{cmd}{:.2} {:.2} ", point.x, point.y));
            }
            if p.closed {
                d.push('Z');
            }
            let color = solid(&p.stroke.color);
            out.push_str(&format!(
                "<path d=\"{d}\" fill=\"{}\"{} stroke-linejoin=\"round\"/>\n",
                hex(p.fill),
                stroke_attrs(p.stroke.width, color)
            ));
        }
        Shape::Rect(r) => {
            let radius = r.corner_radius.nw.max(r.corner_radius.ne);
            out.push_str(&format!(
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{radius}\" fill=\"{}\"{}/>\n",
                r.rect.min.x,
                r.rect.min.y,
                r.rect.width(),
                r.rect.height(),
                hex(r.fill),
                stroke_attrs(r.stroke.width, r.stroke.color)
            ));
        }
        Shape::Text(t) => text(t, out),
        // Icons and gradients: triangles of one colour each, the mean of their corners'.
        Shape::Mesh(mesh) => {
            for triangle in mesh.indices.chunks_exact(3) {
                let v = |i: u32| mesh.vertices[i as usize];
                let (a, b, c) = (v(triangle[0]), v(triangle[1]), v(triangle[2]));
                let color = mean(&[a.color, b.color, c.color]);
                out.push_str(&format!(
                    "<path d=\"M{:.2} {:.2}L{:.2} {:.2}L{:.2} {:.2}Z\" fill=\"{}\"/>\n",
                    a.pos.x,
                    a.pos.y,
                    b.pos.x,
                    b.pos.y,
                    c.pos.x,
                    c.pos.y,
                    hex(color)
                ));
            }
        }
        Shape::QuadraticBezier(b) => {
            out.push_str(&format!(
                "<path d=\"M{:.2} {:.2}Q{:.2} {:.2} {:.2} {:.2}\" fill=\"none\"{}/>\n",
                b.points[0].x,
                b.points[0].y,
                b.points[1].x,
                b.points[1].y,
                b.points[2].x,
                b.points[2].y,
                stroke_attrs(b.stroke.width, solid(&b.stroke.color))
            ));
        }
        Shape::CubicBezier(b) => {
            out.push_str(&format!(
                "<path d=\"M{:.2} {:.2}C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}\" fill=\"none\"{}/>\n",
                b.points[0].x,
                b.points[0].y,
                b.points[1].x,
                b.points[1].y,
                b.points[2].x,
                b.points[2].y,
                b.points[3].x,
                b.points[3].y,
                stroke_attrs(b.stroke.width, solid(&b.stroke.color))
            ));
        }
        _ => {}
    }
}

/// A text shape, one `<text>` a row.
fn text(t: &TextShape, out: &mut String) {
    let color = t.override_text_color.unwrap_or_else(|| {
        t.galley
            .job
            .sections
            .first()
            .map_or(t.fallback_color, |s| s.format.color)
    });
    for row in &t.galley.rows {
        let Some(first) = row.row.glyphs.first() else {
            continue;
        };
        let mut line = String::new();
        for glyph in &row.row.glyphs {
            if !matches!(glyph.chr, '\u{FFFD}' | '\0') {
                line.push(glyph.chr);
            }
        }
        if line.trim().is_empty() {
            continue;
        }
        let x = t.pos.x + row.pos.x + first.pos.x;
        let y = t.pos.y + row.pos.y + first.pos.y;
        // The font's line height against the font's own size, Open Sans' 1.36 em.
        let size = first.line_height / 1.36;
        out.push_str(&format!(
            "<text x=\"{x:.2}\" y=\"{y:.2}\" font-family=\"{FONT}\" font-size=\"{size:.2}\" \
             font-weight=\"600\" fill=\"{}\" xml:space=\"preserve\">{}</text>\n",
            hex(color),
            escape(&line)
        ));
    }
}

fn solid(mode: &ColorMode) -> Color32 {
    match mode {
        ColorMode::Solid(color) => *color,
        ColorMode::UV(_) => Color32::TRANSPARENT,
    }
}

fn mean(colors: &[Color32]) -> Color32 {
    let n = colors.len().max(1) as u32;
    let sum = colors.iter().fold([0u32; 4], |mut acc, c| {
        acc[0] += u32::from(c.r());
        acc[1] += u32::from(c.g());
        acc[2] += u32::from(c.b());
        acc[3] += u32::from(c.a());
        acc
    });
    Color32::from_rgba_unmultiplied(
        (sum[0] / n) as u8,
        (sum[1] / n) as u8,
        (sum[2] / n) as u8,
        (sum[3] / n) as u8,
    )
}

fn stroke_attrs(width: f32, color: Color32) -> String {
    if width <= 0.0 || color.a() == 0 {
        return String::new();
    }
    format!(
        " stroke=\"{}\" stroke-width=\"{width:.2}\"",
        hex(color)
    )
}

fn hex(color: Color32) -> String {
    if color.a() == 0 {
        return "none".to_owned();
    }
    let [r, g, b, a] = color.to_array();
    if a == 255 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!(
            "#{r:02x}{g:02x}{b:02x}\" fill-opacity=\"{:.3}",
            f32::from(a) / 255.0
        )
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// How far down, in card points, the shapes reach, ignoring one that covers the whole screen (the test rig's
/// background).
pub(crate) fn bottom(shapes: &[ClippedShape], origin: Pos2) -> f32 {
    let mut bottom = 0.0f32;
    for clipped in shapes {
        let rect = clipped.shape.visual_bounding_rect();
        if rect.width() > 400.0 && rect.height() > 300.0 {
            continue;
        }
        bottom = bottom.max(rect.bottom() - origin.y);
    }
    bottom
}

/// The card's size for `module_height` U and `width` U: the content rect the renderer takes.
pub(crate) fn content_rect(height: f32, width: f32) -> Rect {
    Rect::from_min_size(
        Pos2::new(20.0, 80.0),
        Vec2::new(width * crate::panels::tests::U, (height - 2.0) * crate::panels::tests::U - 1.0),
    )
}
