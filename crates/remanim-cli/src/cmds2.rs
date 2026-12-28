//! Perintah CLI: 3d/orbit/morph/font/latex-external.
//! (Dipecah dari main.rs — perilaku verbatim.)

use super::*;
use super::cmds1::demo_scene;

/// Scene 3D demo: ThreeDAxes + Sphere + Cube + Dot3D dari kamera default.
pub(super) fn scene_3d() -> Vec<remanim_core::mobject::VMobject> {
    let axes = three_d_axes(10.0, 8.0, 6.0, 3.0);
    let ball = sphere(Point3D::new(-2.5, 0.5, 0.0), 1.5, 10, 16, Rgba::BLUE);
    let cube = box3d(Point3D::new(2.5, 0.0, 0.0), 2.2, 2.2, 2.2, Rgba::RED);
    let dot = dot3d(Point3D::new(0.0, 2.0, 1.5), 0.25, Rgba::YELLOW);
    vec![axes, ball, cube, dot]
}

pub(super) fn cmd_3d(out: Option<&str>) {
    std::fs::create_dir_all("output").ok();
    let out_path = out.unwrap_or("output/3d.png");
    let camera = Camera3D::default();
    let px = RasterRenderer::new(FrameSize::hd());
    let objs = scene_3d();
    match px.save_png_3d(&objs, &camera, Path::new(out_path)) {
        Ok(()) => println!(
            "3d -> {out_path} (theta={:.1}°, phi={:.1}°, distance={}, perspective)",
            camera.theta.to_degrees(),
            camera.phi.to_degrees(),
            camera.distance
        ),
        Err(e) => {
            eprintln!("render 3d gagal: {e}");
            std::process::exit(1);
        }
    }
}

/// Orbit kamera mengelilingi sphere (60 frame @ 30fps = 2 detik).
pub(super) fn cmd_orbit(out: Option<&str>) {
    std::fs::create_dir_all("output").ok();
    let out_path = out.unwrap_or("output/orbit.mp4");
    let fps = 30u32;
    let frames_n = 60;
    let ball = sphere(Point3D::ZERO, 2.0, 10, 16, Rgba::BLUE);
    let axes = three_d_axes(9.0, 7.0, 5.0, 2.5);
    let px = RasterRenderer::new(FrameSize::low());
    let mut png_frames = Vec::with_capacity(frames_n);
    for i in 0..frames_n {
        let t = i as f32 / frames_n as f32;
        let mut cam = Camera3D::default();
        cam.rotate_camera(t * std::f32::consts::TAU, 0.0);
        png_frames.push(px.render_png_bytes_3d(&[axes.clone(), ball.clone()], &cam));
        if (i + 1) % 15 == 0 {
            println!(
                "  frame {}/{} selesai (theta={:.0}°)",
                i + 1,
                frames_n,
                t * 360.0
            );
        }
    }

    let writer = VideoWriter {
        fps,
        ..Default::default()
    };
    match writer.encode_png_frames(&png_frames, Path::new(out_path)) {
        Ok(p) => println!("orbit video: {} (2.0s)", p.display()),
        Err(e) => {
            eprintln!("gagal encode: {e}");
            std::process::exit(1);
        }
    }
}

/// Demo morph 3 detik: rectangle -> circle pakai TransformMatchingShapes,
/// plus Indicate di akhir — homage ke branch test/three-second-rectangle-circle-morph.
pub(super) fn cmd_morph(out: Option<&str>) {
    std::fs::create_dir_all("output").ok();
    let out_path = out.unwrap_or("output/morph.mp4");
    let fps = 30u32;

    let mut rect = remanim_core::shapes::rectangle(5.0, 3.0);
    rect.stroke_color = Rgba::YELLOW;
    rect.stroke_width = 6.0;
    rect.fill_color = Rgba::YELLOW;
    rect.fill_opacity = 0.3;

    let mut target = circle(Point3D::ZERO, 2.0);
    target.stroke_color = Rgba::BLUE;
    target.stroke_width = 6.0;
    target.fill_color = Rgba::BLUE;
    target.fill_opacity = 0.3;

    let mut scene = Scene::new();
    scene.add(rect.clone());
    // 3 detik morph (padanan test lama: three-second rectangle->circle)
    scene.play(builders::transform_matching_shapes(0, target.clone()));
    scene.play(builders::indicate(0));
    scene.play(builders::unwrite(0));

    let total = scene.total_duration();
    let n_frames = (total * fps as f32).ceil() as usize;
    println!("morph: {total:.1}s @ {fps}fps = {} frame", n_frames + 1);
    let px = RasterRenderer::new(FrameSize::low());
    let mut png_frames = Vec::with_capacity(n_frames + 1);
    for i in 0..=n_frames {
        let t = i as f32 / fps as f32;
        let mobjects = scene.mobjects_at_time(t);
        png_frames.push(px.render_png_bytes(&mobjects));
    }
    let writer = VideoWriter::default();
    match writer.encode_png_frames(&png_frames, Path::new(out_path)) {
        Ok(p) => println!("morph video: {}", p.display()),
        Err(e) => {
            eprintln!("gagal encode: {e}");
            std::process::exit(1);
        }
    }
}

/// Demo custom font: `remanim font "DejaVu Sans" "Teks" out.png`.
/// Family bisa nama sistem atau path file; fallback chain aktif.
pub(super) fn cmd_font(family: Option<&str>, text: Option<&str>, out: Option<&str>) {
    let family = family.unwrap_or("DejaVu Sans");
    let text = text.unwrap_or("ReManim Custom Font");
    let out_path = out.unwrap_or("output/font.png");

    let spec = FontSpec::new(family);
    let tr = TextRenderer::with_font(&spec);
    let mut vm = tr.render(text, Rgba::WHITE);
    let (dx, dy) = tr.center_offset(text);
    vm.shift(Point3D::new(dx, dy, 0.0));

    std::fs::create_dir_all("output").ok();
    let px = RasterRenderer::new(FrameSize::hd());
    match px.save_png(&[vm], Path::new(out_path)) {
        Ok(()) => println!("font '{family}' -> {out_path}"),
        Err(e) => {
            eprintln!("render gagal: {e}");
            std::process::exit(1);
        }
    }
}

/// Compile via LaTeX eksternal (latex + dvipng), fallback presisi penuh.
pub(super) fn cmd_latex_external(formula: Option<&str>, out: Option<&str>) {
    let formula = formula.unwrap_or(r"\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}");
    let out_path = out.unwrap_or("output/external_latex.png");

    let ext = ExternalLatex::new();
    if !ext.available() {
        eprintln!("latex/dvipng tidak ditemukan di PATH.");
        eprintln!(
            "Install TeX (mis. `apt install texlive texlive-latex-extra dvipng`) lalu coba lagi."
        );
        std::process::exit(1);
    }
    match ext.compile_png(formula, Path::new(out_path)) {
        Ok(p) => println!("latex-external -> {} (dpi={})", p.display(), ext.dpi),
        Err(e) => {
            eprintln!("compile gagal: {e}");
            std::process::exit(1);
        }
    }
}
