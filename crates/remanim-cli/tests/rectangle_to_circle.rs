use remanim_core::point::Point3D;
use remanim_core::shapes::{circle, rectangle};
use remanim_render::{FrameSize, RasterRenderer};
use remanim_scene::{animation::builders, Scene};
use std::{fs, path::Path};

#[test]
fn renders_three_second_rectangle_to_circle_morph() {
    let source = rectangle(4.0, 2.5);
    let target = circle(Point3D::ZERO, 1.5);

    let mut scene = Scene::new();
    scene.add(source);
    scene.play(builders::transform_with(0, target, 3.0));

    assert!((scene.total_duration() - 3.0).abs() < 1e-6);

    let start = scene.mobjects_at_time(0.0);
    let middle = scene.mobjects_at_time(1.5);
    let end = scene.mobjects_at_time(3.0);
    assert!((start[0].width() - 4.0).abs() < 1e-4);
    assert!((start[0].height() - 2.5).abs() < 1e-4);
    assert!((end[0].width() - 3.0).abs() < 0.05);
    assert!((end[0].height() - 3.0).abs() < 0.05);
    assert!(middle[0].width().is_finite() && middle[0].height().is_finite());
    assert!(middle[0].width() > 0.0 && middle[0].height() > 0.0);

    // 30 fps over exactly 3 seconds: frames at 0.00s through 3.00s (91 PNGs).
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/morph-rectangle-to-circle");
    fs::create_dir_all(&out).expect("create frame output directory");
    let renderer = RasterRenderer::new(FrameSize::low());
    for frame in 0..=90 {
        let t = frame as f32 / 30.0;
        let objects = scene.mobjects_at_time(t);
        let png = renderer.render_png_bytes(&objects);
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "invalid PNG at frame {frame}");
        fs::write(out.join(format!("frame-{frame:03}.png")), png)
            .expect("write rendered frame");
    }
}
