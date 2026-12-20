//! Contoh: Square di-transform jadi Circle, dirender ke PNG.
//!
//! Jalankan: cargo run -p remanim-cli --example render_shapes
//! Output: output/shapes_t0.png, shapes_t05.png, shapes_t1.png

use remanim_core::mobject::Rgba;
use remanim_core::point::Point3D;
use remanim_core::shapes::{circle, square};
use remanim_render::{FrameSize, RasterRenderer};
use remanim_scene::animation::builders;
use remanim_scene::Scene;

fn main() {
    std::fs::create_dir_all("output").expect("buat dir output");

    let square = square(4.0);
    let target_circle = circle(Point3D::ZERO, 2.0);

    let mut scene = Scene::new();
    let mut sq = square;
    sq.stroke_color = Rgba::YELLOW;
    sq.stroke_width = 6.0;
    sq.fill_color = Rgba::YELLOW;
    sq.fill_opacity = 0.35;
    scene.add(sq);
    scene.play(builders::transform(0, target_circle));
    scene.play(builders::wait(0.5));

    let renderer = RasterRenderer::new(FrameSize::hd());

    for (name, t) in [("shapes_t0", 0.0f32), ("shapes_t05", 0.5), ("shapes_t1", 1.0)] {
        let mobjects = scene.mobjects_at_time(t);
        let path = format!("output/{name}.png");
        renderer
            .save_png(&mobjects, std::path::Path::new(&path))
            .expect("render gagal");
        println!("rendered {path} (t={t}s, {} curves)", mobjects[0].num_curves());
    }

    println!("Scene total duration: {:.1}s", scene.total_duration());
}
