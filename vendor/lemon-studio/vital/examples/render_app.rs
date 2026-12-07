// Renders the actual plugin UI (src/view.rs).
use os_ui::Canvas;
use vital::params::VitalParams;
use vital::view;

fn main() {
    let p = VitalParams::default();
    let mut cv = Canvas::new(1280u32, 720u32, 1.0).unwrap();
    view::paint(&mut cv, &p);
    let mut px = vec![0u32; 1280 * 720];
    cv.copy_to_xrgb(&mut px);
    let mut out = Vec::with_capacity(px.len() * 3 + 32);
    out.extend_from_slice(b"P6\n1280 720\n255\n");
    for v in px {
        out.push(((v >> 16) & 0xff) as u8);
        out.push(((v >> 8) & 0xff) as u8);
        out.push((v & 0xff) as u8);
    }
    std::fs::write("/root/workspace/vital-app.ppm", out).unwrap();
    println!("wrote app ui");
}
