//! Perintah CLI: demo_scene/render/math/text/formula/matrix.
//! (Dipecah dari main.rs — perilaku verbatim.)

use super::*;

/// Demo scene: Create lingkaran kuning -> Transform jadi persegi biru
/// -> Wait -> FadeOut. Padanan alur `self.play(...)` Manim.
pub(super) fn demo_scene() -> Scene {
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

pub(super) fn cmd_demo() {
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

pub(super) fn cmd_render(out: Option<&str>) {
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
pub(super) fn cmd_math(formula: Option<&str>, out: Option<&str>) {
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
pub(super) fn renderer_has_ttf(r: &ReMathRenderer) -> bool {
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
pub(super) fn cmd_text(text: Option<&str>, out: Option<&str>) {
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
pub(super) fn cmd_formula() {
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
pub(super) fn cmd_matrix(out: Option<&str>) {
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
