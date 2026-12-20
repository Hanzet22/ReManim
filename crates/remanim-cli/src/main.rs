//! ReManim CLI.
//!
//! Subcommands:
//! - `demo`              : render 3 frame PNG dari demo scene
//! - `render [out.mp4]`  : render seluruh timeline demo scene jadi MP4 (ffmpeg)
//! - `version`           : info versi

use remanim_core::mobject::Rgba;
use remanim_core::point::Point3D;
use remanim_core::shapes::{circle, square};
use remanim_render::{FrameSize, RasterRenderer, VideoWriter};
use remanim_scene::animation::builders;
use remanim_scene::Scene;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("demo") => cmd_demo(),
        Some("render") => cmd_render(args.get(1).map(|s| s.as_str())),
        Some("version") | Some("--version") | Some("-V") => cmd_version(),
        _ => help(),
    }
}

fn help() {
    println!("remanim v0.1.0 — port gabungan ManimCE + ManimGL ke Rust");
    println!();
    println!("Pemakaian:");
    println!("  remanim demo              render 3 frame PNG demo scene");
    println!("  remanim render [out.mp4]  render demo scene jadi video MP4 (via ffmpeg)");
    println!("  remanim version           info versi");
}

fn cmd_version() {
    println!("remanim v0.1.0");
    println!("crates: remanim-core, remanim-math, remanim-render, remanim-scene, remanim-cli");
}

/// Demo scene: Create lingkaran kuning -> Transform jadi persegi biru
/// -> Wait -> FadeOut. Padanan alur `self.play(...)` Manim.
fn demo_scene() -> Scene {
    let mut c = circle(Point3D::ZERO, 2.0);
    c.stroke_color = Rgba::YELLOW;
    c.stroke_width = 6.0;
    c.fill_color = Rgba::YELLOW;
    c.fill_opacity = 0.35;

    let mut sq = square(4.0);
    sq.stroke_color = Rgba::BLUE;
    sq.stroke_width = 6.0;
    sq.fill_color = Rgba::BLUE;
    sq.fill_opacity = 0.35;

    let mut scene = Scene::new();
    scene.add(c);
    scene.play(builders::create(0));
    scene.play(builders::transform(0, sq));
    scene.play(builders::wait(0.4));
    scene.play(builders::fade_out(0));
    scene
}

fn cmd_demo() {
    std::fs::create_dir_all("output").expect("buat dir output");
    let scene = demo_scene();
    let renderer = RasterRenderer::new(FrameSize::low());

    let shots: [(&str, f32); 3] = [
        ("output/demo_create.png", 0.6), // Create setengah jalan
        ("output/demo_morph.png", 1.5),  // Transform circle -> square
        ("output/demo_square.png", 2.3), // persegi utuh sebelum FadeOut
    ];
    for (name, t) in shots {
        let mobjects = scene.mobjects_at_time(t);
        renderer
            .save_png(&mobjects, Path::new(name))
            .expect("render gagal");
        println!("rendered {name} (t={t}s)");
    }
}

fn cmd_render(out: Option<&str>) {
    let scene = demo_scene();
    let fps = 30u32;
    let renderer = RasterRenderer::new(FrameSize::hd());
    let total = scene.total_duration();
    let n_frames = (total * fps as f32).ceil() as usize;

    println!(
        "render video: {:.1}s @ {}fps = {} frame ({}x{})",
        total,
        fps,
        n_frames + 1,
        FrameSize::hd().width,
        FrameSize::hd().height
    );

    let mut frames: Vec<Vec<u8>> = Vec::with_capacity(n_frames + 1);
    for i in 0..=n_frames {
        let t = i as f32 / fps as f32;
        let mobjects = scene.mobjects_at_time(t);
        frames.push(renderer.render_png_bytes(&mobjects));
        if (i + 1) % 30 == 0 || i == n_frames {
            println!("  frame {}/{} selesai", i + 1, n_frames + 1);
        }
    }

    let out_path = out.unwrap_or("output/remanim_demo.mp4");
    let writer = VideoWriter::default();
    match writer.encode_png_frames(&frames, Path::new(out_path)) {
        Ok(p) => println!("video tersimpan: {} ({:.2}s)", p.display(), total),
        Err(e) => {
            eprintln!("gagal encode video: {e}");
            std::process::exit(1);
        }
    }
}
