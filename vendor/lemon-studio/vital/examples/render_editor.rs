// Renders the editor's VOICE view to a PPM (converted to PNG for review); no host window needed.
use os_ui::Canvas;
use vital::editor::{paint, EDITOR_H, EDITOR_W};
use vital::params::VitalParams;

fn main() {
    let params = VitalParams::default();
    let mut canvas = Canvas::new(EDITOR_W, EDITOR_H, 1.0).expect("canvas");
    paint(&mut canvas, &params);
    let mut pixels = vec![0u32; (EDITOR_W * EDITOR_H) as usize];
    canvas.copy_to_xrgb(&mut pixels);
    let mut out = Vec::with_capacity((EDITOR_W * EDITOR_H * 3 + 32) as usize);
    out.extend_from_slice(format!("P6\n{EDITOR_W} {EDITOR_H}\n255\n").as_bytes());
    for p in pixels {
        out.push(((p >> 16) & 0xff) as u8);
        out.push(((p >> 8) & 0xff) as u8);
        out.push((p & 0xff) as u8);
    }
    std::fs::write("/root/workspace/vital-editor.ppm", out).expect("write");
    println!("wrote /root/workspace/vital-editor.ppm");
}
