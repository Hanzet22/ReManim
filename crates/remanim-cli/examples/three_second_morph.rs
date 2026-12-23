//! Render a 3-second rectangle-to-circle morph with the ReManim Rust crates.
//!
//! Run from the repository root:
//! cargo run -p remanim-cli --example three_second_morph

use remanim_core::point::Point3D;
use remanim_core::shapes::{circle, rectangle};
use remanim_render::{FrameSize, RasterRenderer};
use remanim_scene::{animation::builders, Scene};
use std::{fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut scene = Scene::new();
    scene.add(rectangle(4.0, 2.5));
    scene.play(builders::transform_with(
        0,
        circle(Point3D::ZERO, 1.5),
        3.0,
    ));

    const FPS: u32 = 30;
    const DURATION_SECONDS: u32 = 3;
    let frame_count = FPS * DURATION_SECONDS;

    let output = PathBuf::from("target/remanim-three-second-morph");
    fs::create_dir_all(&output)?;

    let renderer = RasterRenderer::new(FrameSize::low());
    for frame in 0..=frame_count {
        let time = frame as f32 / FPS as f32;
        let objects = scene.mobjects_at_time(time);
        let png = renderer.render_png_bytes(&objects);
        if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err(format!("invalid PNG at frame {frame}").into());
        }
        fs::write(output.join(format!("frame-{frame:03}.png")), png)?;
    }

    println!(
        "Rendered {:.1}s at {} FPS: {} PNG frames in {}",
        scene.total_duration(),
        FPS,
        frame_count + 1,
        output.display()
    );
    Ok(())
}
