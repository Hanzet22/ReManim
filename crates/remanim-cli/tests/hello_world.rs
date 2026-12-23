use remanim_core::{mobject::Rgba, point::Point3D};
use remanim_math::TextRenderer;
use remanim_render::{FrameSize, RasterRenderer};
use std::{fs, path::Path};

#[test]
fn renders_hello_world_this_is_remanim_frames() {
    const FPS: u32 = 30;
    const FRAMES: u32 = 90;
    const TEXT: &str = "Hello World, This is ReManim";

    let text_renderer = TextRenderer::with_default_font();
    let raster = RasterRenderer::new(FrameSize::low());
    let out = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/hello-world-remanim");
    fs::create_dir_all(&out).expect("create output directory");

    let (center_x, center_y) = text_renderer.center_offset(TEXT);

    for frame in 0..FRAMES {
        let progress = frame as f32 / (FRAMES - 1) as f32;
        // Smoothstep easing: enter from the left, then settle at center.
        let eased = progress * progress * (3.0 - 2.0 * progress);
        let slide_x = -3.0 * (1.0 - eased);

        let mut object = text_renderer.render(TEXT, Rgba::WHITE);
        object.shift(Point3D::new(center_x + slide_x, center_y, 0.0));

        let png = raster.render_png_bytes(&[object]);
        assert!(
            png.starts_with(b"\x89PNG\r\n\x1a\n"),
            "invalid PNG at frame {frame}"
        );
        fs::write(out.join(format!("frame-{frame:03}.png")), png)
            .expect("write rendered frame");
    }
}
