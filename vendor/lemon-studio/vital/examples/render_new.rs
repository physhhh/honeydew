// Renders the plugin UI exactly as the app paints it (view::paint), for screenshots.
use os_ui::Canvas;
use vital::layout::{H, W};
use vital::params::VitalParams;
use vital::view;

fn main() {
    let p = VitalParams::default();
    let mut cv = Canvas::new(W as u32, H as u32, 1.0).unwrap();
    let custom = [[0.0f32; 64]; 3];
    let lfo = [0.0f32; 64];
    view::paint(&mut cv, &p, &custom, &[false; 3], &lfo, false, 0, 0);

    let mut px = vec![0u32; (W as u32 * H as u32) as usize];
    cv.copy_to_xrgb(&mut px);
    let mut out = Vec::with_capacity(px.len() * 3 + 32);
    out.extend_from_slice(format!("P6\n{} {}\n255\n", W as u32, H as u32).as_bytes());
    for v in px {
        out.push(((v >> 16) & 0xff) as u8);
        out.push(((v >> 8) & 0xff) as u8);
        out.push((v & 0xff) as u8);
    }
    std::fs::write("/root/workspace/vital-new.ppm", out).unwrap();
    println!("wrote app render");
}
