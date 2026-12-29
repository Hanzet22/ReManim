//! ReManim CLI.
//!
//! Subcommands:
//! - `demo`                        : render 3 frame PNG dari demo scene
//! - `render [out.mp4]`            : render seluruh timeline demo scene jadi MP4 (ffmpeg)
//! - `math [formula] [out.png]`    : render formula LaTeX/KaTeX/MathML jadi PNG
//! - `text [string] [out.png]`     : render teks biasa jadi PNG (multi-baris via \n)
//! - `formula`                     : demo scene MathTex + Write animation
//! - `matrix [out.png]`            : demo matriks pmatrix + cases + determinant
//! - `3d [out.png]`                : demo scene 3D (axes + sphere + cube) via kamera orbit
//! - `orbit [out.mp4]`             : orbit kamera mengelilingi sphere -> MP4
//! - `morph [out.mp4]`             : demo morph rectangle -> circle 3 detik (TransformMatchingShapes)
//! - `font <family> [text] [out.png]` : demo custom font (FontSpec + fallback chain)
//! - `latex-external [formula] [out.png]` : compile via LaTeX eksternal (latex+dvipng)
//! - `lang <language> <source|--file path> [--latex]` : evaluasi bahasa matematika
//!   (haskell | j | k | lean | pascal | perl); `--latex` cetak versi LaTeX
//! - `kdis <source>`               : kompilasi K + listing bytecode (bila kvm tersedia)
//! - `langdemo [out.png]`          : demo visual hasil beberapa bahasa sebagai teks/matematika
//! - `version`                     : info versi

use remanim_core::mobject::Rgba;
use remanim_core::point::{Point3D, DOWN, UP};
use remanim_core::shapes::{circle, square};
use remanim_core::three::{box3d, dot3d, sphere, three_d_axes, Camera3D};
use remanim_math::{
    ExternalLatex, FontSpec, MathSource, MathTex, MathTextRenderer, ReMathRenderer, TextRenderer,
};
use remanim_render::{FrameSize, RasterRenderer, VideoWriter};
use remanim_scene::animation::builders;
use remanim_scene::Scene;
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("demo") => cmd_demo(),
        Some("render") => cmd_render(args.get(1).map(|s| s.as_str())),
        Some("math") => cmd_math(
            args.get(1).map(|s| s.as_str()),
            args.get(2).map(|s| s.as_str()),
        ),
        Some("text") => cmd_text(
            args.get(1).map(|s| s.as_str()),
            args.get(2).map(|s| s.as_str()),
        ),
        Some("formula") => cmd_formula(),
        Some("matrix") => cmd_matrix(args.get(1).map(|s| s.as_str())),
        Some("3d") => cmd_3d(args.get(1).map(|s| s.as_str())),
        Some("orbit") => cmd_orbit(args.get(1).map(|s| s.as_str())),
        Some("morph") => cmd_morph(args.get(1).map(|s| s.as_str())),
        Some("font") => cmd_font(
            args.get(1).map(|s| s.as_str()),
            args.get(2).map(|s| s.as_str()),
            args.get(3).map(|s| s.as_str()),
        ),
        Some("latex-external") => cmd_latex_external(
            args.get(1).map(|s| s.as_str()),
            args.get(2).map(|s| s.as_str()),
        ),
        Some("lang") => cmd_lang(&args[1..]),
        Some("kdis") => cmd_kdis(args.get(1).map(|s| s.as_str())),
        Some("langdemo") => cmd_langdemo(args.get(1).map(|s| s.as_str())),
        Some("version") | Some("--version") | Some("-V") => cmd_version(),
        _ => help(),
    }
}

fn help() {
    println!("remanim — port gabungan ManimCE + ManimGL ke Rust");
    println!();
    println!("Pemakaian:");
    println!("  remanim demo                    render 3 frame PNG demo scene");
    println!("  remanim render [out.mp4]        render demo scene jadi video MP4 (via ffmpeg)");
    println!("  remanim math [formula] [out.png] render formula math jadi PNG");
    println!("                                  (mulai dengan '<' = MathML, default LaTeX)");
    println!("  remanim text [string] [out.png] render teks biasa jadi PNG");
    println!("  remanim formula                 demo scene MathTex + Write animation");
    println!("  remanim matrix [out.png]        demo matriks (pmatrix + cases + determinant)");
    println!("  remanim 3d [out.png]            demo scene 3D: axes + sphere + cube + arrow");
    println!("  remanim orbit [out.mp4]         orbit kamera mengelilingi sphere (MP4)");
    println!("  remanim morph [out.mp4]         morph rectangle -> circle 3 detik (MP4)");
    println!("  remanim font <family> [text] [out.png]");
    println!("                                  render dengan custom font (nama/path + fallback)");
    println!("  remanim latex-external [formula] [out.png]");
    println!("                                  compile via LaTeX eksternal (latex + dvipng)");
    println!("  remanim lang <language> <source|--file path> [--latex]");
    println!("                                  evaluasi bahasa matematika:");
    println!("                                  haskell | j | k | lean | pascal | perl");
    println!("                                  (--latex = cetak hasil sebagai LaTeX)");
    println!("  remanim kdis <source>           listing bytecode K (bila kvm tersedia)");
    println!("  remanim langdemo [out.png]      demo visual hasil beberapa bahasa");
    println!("  remanim version                 info versi");
}

fn cmd_version() {
    println!("remanim v{}", env!("CARGO_PKG_VERSION"));
    println!("crates: remanim-core, remanim-math, remanim-render, remanim-scene, remanim-cli");
}

/// Formula demo: rumus kuadrat klasik.
const DEFAULT_FORMULA: &str = r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}";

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

/// Render formula math jadi PNG.
/// Input diawali '<' -> MathML, selain itu LaTeX/KaTeX.
fn cmd_math(formula: Option<&str>, out: Option<&str>) {
    let src = formula.unwrap_or(DEFAULT_FORMULA);
    let out_path = out.unwrap_or("output/math.png");

    let renderer = ReMathRenderer::with_default_font();
    if !renderer_has_ttf(&renderer) {
        println!("(catatan: font TTF sistem tidak ketemu, pakai builtin geometric font)");
    }

    let source = if src.trim_start().starts_with('<') {
        MathSource::MathML(src.to_string())
    } else {
        MathSource::Latex(src.to_string())
    };

    let rendered = match renderer.render(&source) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("parse gagal: {e}");
            std::process::exit(1);
        }
    };

    let mut vms = rendered.to_vmobjects(Rgba::WHITE);
    // geser ke origin (center berdasarkan bbox semua titik)
    let (dx, dy) = rendered.center_offset();
    for v in vms.iter_mut() {
        v.shift(Point3D::new(dx, dy, 0.0));
    }

    std::fs::create_dir_all("output").ok();
    let px = RasterRenderer::new(FrameSize::hd());
    match px.save_png(&vms, Path::new(out_path)) {
        Ok(()) => println!(
            "math: {} glyph -> {out_path} ({} vmobject)",
            rendered.layout.glyph_count(),
            vms.len()
        ),
        Err(e) => {
            eprintln!("render gagal: {e}");
            std::process::exit(1);
        }
    }
}

/// Cek ketersediaan TTF (tanpa expose tipe internal).
fn renderer_has_ttf(r: &ReMathRenderer) -> bool {
    // render huruf sederhana; kalau glyph 'x' ada = font sistem aktif
    let probe = r.render(&MathSource::Latex("x".to_string())).ok();
    match probe {
        Some(p) => {
            let vms = p.to_vmobjects(Rgba::WHITE);
            vms.iter().any(|v| v.num_curves() > 2) // 'x' TTF punya banyak kurva
        }
        None => false,
    }
}

/// Render teks biasa (multi-baris via \n) jadi PNG.
fn cmd_text(text: Option<&str>, out: Option<&str>) {
    let s = text.unwrap_or("ReManim\nPure-Rust vector animation engine");
    let out_path = out.unwrap_or("output/text.png");

    let tr = TextRenderer::with_default_font();
    let layout = tr.layout(s);
    let mut vm = tr.render(s, Rgba::WHITE);

    // center di origin
    let (dx, dy) = tr.center_offset(s);
    vm.shift(Point3D::new(dx, dy, 0.0));

    std::fs::create_dir_all("output").ok();
    let px = RasterRenderer::new(FrameSize::hd());
    match px.save_png(&[vm], Path::new(out_path)) {
        Ok(()) => println!(
            "text: {} glyph, {} baris -> {out_path}",
            layout.glyphs.len(),
            layout.lines
        ),
        Err(e) => {
            eprintln!("render gagal: {e}");
            std::process::exit(1);
        }
    }
}

/// Demo scene formula: MathTex di-Write, lalu label teks FadeIn di
/// bawahnya — padanan `self.play(Write(formula), FadeIn(label))`.
fn cmd_formula() {
    std::fs::create_dir_all("output").expect("buat dir output");

    let formula = match MathTex::new(r"\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}") {
        Ok(m) => m.into_vmobject(),
        Err(e) => {
            eprintln!("render formula gagal: {e}");
            std::process::exit(1);
        }
    };
    let mut formula = formula;
    formula.to_edge(UP, 0.6);

    let mut label = remanim_math::tex("Gaussian integral — rendered by pure Rust", Rgba::YELLOW);
    label.next_to(&formula, DOWN, 0.4);

    let mut scene = Scene::new();
    scene.add(formula);
    scene.add(label);
    scene.play(builders::create(0));
    scene.play(builders::fade_in(1));

    let renderer = RasterRenderer::new(FrameSize::hd());
    for (name, t) in [
        ("output/formula_writing.png", 0.8),
        ("output/formula_done.png", 1.5),
        ("output/formula_labeled.png", 2.2),
    ] {
        let mobjects = scene.mobjects_at_time(t);
        renderer
            .save_png(&mobjects, Path::new(name))
            .expect("render gagal");
        println!("rendered {name} (t={t}s)");
    }
}

/// Demo matriks: pmatrix 2x2 + cases + determinant vmatrix, di-render
/// berdampingan — padanan MathTex(r"\begin{pmatrix}...").
fn cmd_matrix(out: Option<&str>) {
    std::fs::create_dir_all("output").ok();
    let out_path = out.unwrap_or("output/matrix.png");

    let renderer = ReMathRenderer::with_default_font();
    let sources: [(&str, MathSource); 3] = [
        (
            r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}",
            MathSource::Latex(r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}".into()),
        ),
        (
            "cases",
            MathSource::Latex(r"|x| = \begin{cases} x & x \ge 0 \\ -x & x < 0 \end{cases}".into()),
        ),
        (
            "determinan",
            MathSource::Latex(r"\begin{vmatrix} 2 & 1 \\ 4 & 3 \end{vmatrix}".into()),
        ),
    ];

    let mut vms = Vec::new();
    for (i, (label, src)) in sources.iter().enumerate() {
        match renderer.render(src) {
            Ok(rendered) => {
                let mut group = rendered.to_vmobjects(Rgba::WHITE);
                let (dx, dy) = rendered.center_offset();
                for v in group.iter_mut() {
                    v.shift(Point3D::new(dx, dy - i as f32 * 2.2, 0.0));
                }
                vms.extend(group);
                println!("  {label}: {} glyph", rendered.layout.glyph_count());
            }
            Err(e) => {
                eprintln!("parse {label} gagal: {e}");
                std::process::exit(1);
            }
        }
    }

    let px = RasterRenderer::new(FrameSize::hd());
    match px.save_png(&vms, Path::new(out_path)) {
        Ok(()) => println!("matrix -> {out_path}"),
        Err(e) => {
            eprintln!("render gagal: {e}");
            std::process::exit(1);
        }
    }
}

/// Scene 3D demo: ThreeDAxes + Sphere + Cube + Dot3D dari kamera default.
fn scene_3d() -> Vec<remanim_core::mobject::VMobject> {
    let axes = three_d_axes(10.0, 8.0, 6.0, 3.0);
    let ball = sphere(Point3D::new(-2.5, 0.5, 0.0), 1.5, 10, 16, Rgba::BLUE);
    let cube = box3d(Point3D::new(2.5, 0.0, 0.0), 2.2, 2.2, 2.2, Rgba::RED);
    let dot = dot3d(Point3D::new(0.0, 2.0, 1.5), 0.25, Rgba::YELLOW);
    vec![axes, ball, cube, dot]
}

fn cmd_3d(out: Option<&str>) {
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
fn cmd_orbit(out: Option<&str>) {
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
fn cmd_morph(out: Option<&str>) {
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
fn cmd_font(family: Option<&str>, text: Option<&str>, out: Option<&str>) {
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
fn cmd_latex_external(formula: Option<&str>, out: Option<&str>) {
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

/// `lang <language> <source|--file path> [--latex]` — evaluasi bahasa
/// matematika via `remanim_lang::evaluator`; hasil dicetak sebagai
/// `LangValue::Display` atau versi LaTeX (`--latex`).
fn cmd_lang(rest: &[String]) {
    let mut latex_flag = false;
    let mut pos: Vec<&String> = Vec::new();
    for a in rest {
        if a == "--latex" {
            latex_flag = true;
        } else {
            pos.push(a);
        }
    }
    if pos.is_empty() {
        eprintln!("lang butuh <language> <source|--file path>");
        eprintln!("language: haskell j k lean pascal perl");
        std::process::exit(1);
    }
    let lang_name = pos[0].as_str();
    let evaluator = match remanim_lang::evaluator(lang_name) {
        Some(e) => e,
        None => {
            eprintln!("unknown language (pilih: haskell j k lean pascal perl)");
            std::process::exit(1);
        }
    };
    let source = match (pos.get(1).map(|s| s.as_str()), pos.get(2).map(|s| s.as_str())) {
        (Some("--file"), Some(path)) => match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("gagal membaca '{path}': {e}");
                std::process::exit(1);
            }
        },
        (Some("--file"), None) => {
            eprintln!("--file butuh path: lang <language> --file <path>");
            std::process::exit(1);
        }
        (Some(src), _) => src.to_string(),
        (None, _) => {
            eprintln!("lang butuh <source> atau --file <path>");
            std::process::exit(1);
        }
    };
    match evaluator.eval(&source) {
        Ok(v) => {
            if latex_flag {
                println!("{}", remanim_lang::bridge::lang_value_to_latex(&v));
            } else {
                println!("{v}");
            }
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

/// `kdis <source>` — listing bytecode K via `kvm::compile` + `kvm::disassemble`.
///
/// Catatan integrasi: modul `remanim-lang::kvm` (kompiler bytecode K + VM)
/// ditulis oleh agen lain. Ketika modulnya belum menyediakan
/// `compile`/`disassemble`, perintah ini menampilkan pesan fallback.
/// Evaluasi K tetap bisa lewat `lang k` (jalur `klang::eval`).
fn cmd_kdis(source: Option<&str>) {
    let Some(src) = source else {
        println!("kdis butuh <source>: remanim kdis \"(+/) 1 2 3\"");
        std::process::exit(1);
    };
    match remanim_lang::kvm::compile(src) {
        Ok(prog) => {
            println!("bytecode: {} op, {} konstanta", prog.ops.len(), prog.consts.len());
            println!("{}", remanim_lang::kvm::disassemble(&prog));
        }
        Err(e) => {
            eprintln!("compile K gagal: {e}");
            std::process::exit(1);
        }
    }
}

/// `langdemo [out.png]` — demo visual: hasil beberapa bahasa di-render
/// sebagai teks (TextRenderer::render_family) + satu baris LaTeX (MathTex)
/// dari hasil numerik pertama yang berhasil.
///
/// Bila evaluator suatu bahasa masih stub (error "belum diimplementasikan"),
/// barisnya diganti `<lang>: (stub)` — CLI tidak panic.
fn cmd_langdemo(out: Option<&str>) {
    let out_path = out.unwrap_or("output/langdemo.png");

    let cases: [(&str, &str); 6] = [
        ("j", "+/ 1 2 3"),
        ("haskell", "fact 0 = 1\nfact n = n * fact (n - 1)\nmain = print (fact 5)"),
        ("k", "{x*y}[3;4]"),
        ("lean", "theorem demo : 2 + 2 = 4 := by simp"),
        ("pascal", "begin write(2 + 3 * 4); end."),
        ("perl", "2 + 3 * 4"),
    ];

    let mut lines: Vec<String> = Vec::new();
    for (name, src) in &cases {
        let line = match remanim_lang::evaluator(name) {
            Some(ev) => match remanim_lang::bridge::lang_summary(ev.as_ref(), src) {
                Ok(s) => s,
                Err(_) => format!("{name}: (stub)"),
            },
            None => format!("{name}: evaluator tidak dikenal"),
        };
        println!("  {line}");
        lines.push(line);
    }

    let tr = TextRenderer::with_default_font();
    let mut mobjects: Vec<remanim_core::mobject::VMobject> = Vec::new();

    let mut title = remanim_math::tex("ReManim langdemo", Rgba::YELLOW);
    title.to_edge(UP, 0.5);
    mobjects.push(title.clone());

    let body_text = lines.join("\n");
    let mut body = tr.render_family(&body_text, Rgba::WHITE);
    body.next_to(&title, DOWN, 0.6);
    mobjects.push(body.clone());

    // satu baris LaTeX (hasil numerik pertama yang bisa dikonversi bridge)
    for (name, src) in &cases {
        if let Some(ev) = remanim_lang::evaluator(name) {
            if let Ok(texline) = remanim_lang::bridge::lang_eval_to_latex(ev.as_ref(), src) {
                if let Ok(m) = MathTex::new(&texline) {
                    let mut vm = m.into_vmobject();
                    vm.next_to(&body, DOWN, 0.8);
                    println!("  latex [{name}]: {texline}");
                    mobjects.push(vm);
                    break;
                }
            }
        }
    }

    std::fs::create_dir_all("output").ok();
    let px = RasterRenderer::new(FrameSize::hd());
    match px.save_png(&mobjects, Path::new(out_path)) {
        Ok(()) => println!("langdemo -> {out_path} ({} vmobject)", mobjects.len()),
        Err(e) => {
            eprintln!("render gagal: {e}");
            std::process::exit(1);
        }
    }
}
