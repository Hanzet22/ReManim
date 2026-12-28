//! Perintah CLI Fase 8: gpu-probe/demo-gpu/photo/frames/gif/prog/align.
//! (Dipecah dari main.rs — perilaku verbatim.)

use super::*;
use super::cmds1::demo_scene;

/// Tulis bytes PNG ke path (direktori induk dibuat otomatis bila perlu).
/// Gagal menulis -> pesan jelas + exit 1 (bukan panic).
pub(super) fn write_png_bytes(path: &str, png: &[u8]) {
    let p = Path::new(path);
    if let Some(parent) = p.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    if let Err(e) = std::fs::write(p, png) {
        eprintln!("gagal menulis {path}: {e}");
        std::process::exit(1);
    }
}

/// Parse preset kualitas dari argumen CLI (None -> default). Nilai tak
/// dikenal -> pesan jelas + exit 1.
pub(super) fn parse_preset_or_exit(arg: Option<&str>, default: QualityPreset) -> QualityPreset {
    match arg {
        None => default,
        Some(s) => match QualityPreset::from_str(s) {
            Some(p) => p,
            None => {
                eprintln!("preset tidak dikenal: '{s}' (pilih low|medium|high|ultra atau ql|qm|qh|qk)");
                std::process::exit(1);
            }
        },
    }
}

/// `gpu-probe`: tampilkan hasil probe semua backend GPU + keputusan
/// `resolve(Auto)`. Operasi diagnostik — selalu exit 0 walau tanpa GPU.
pub(super) fn cmd_gpu_probe() {
    println!("probe backend GPU:");
    let devices = remanim_gpu::backend::probe_all();
    if devices.is_empty() {
        println!("  (tidak ada backend GPU terdeteksi — sandbox/CI tanpa driver GPU)");
    }
    for (i, d) in devices.iter().enumerate() {
        println!("  [{i}] {}", d.summary());
    }
    match remanim_gpu::dispatch::resolve(BackendChoice::Auto) {
        Ok(ResolvedBackend::Gpu(info)) => println!("resolve(Auto) -> GPU: {}", info.summary()),
        Ok(ResolvedBackend::Cpu) => println!("resolve(Auto) -> CPU fallback (raster tiny-skia)"),
        Err(e) => println!("resolve(Auto) -> error: {e}"),
    }
}

/// `demo-gpu [out.png]`: render satu frame demo scene (t=1.5) lewat
/// [`RenderPipeline`] `Auto` — GPU bila ada, fallback CPU raster.
/// Di mesin tanpa GPU backend yang tercetak memang "Cpu" (perilaku benar).
pub(super) fn cmd_demo_gpu(out: Option<&str>) {
    let out_path = out.unwrap_or("output/demo_gpu.png");
    let size = FrameSize::hd();
    let mut pipeline = match RenderPipeline::new(BackendChoice::Auto, size.width, size.height) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("gagal membuat pipeline: {e}");
            std::process::exit(1);
        }
    };
    let scene = demo_scene();
    let mobjects = scene.mobjects_at_time(1.5);
    let png = match pipeline.render_png_bytes(&mobjects) {
        Ok(png) => png,
        Err(e) => {
            eprintln!("render pipeline gagal: {e}");
            std::process::exit(1);
        }
    };
    write_png_bytes(out_path, &png);
    println!(
        "demo-gpu: backend={} -> {out_path} ({}x{})",
        pipeline.backend_name(),
        size.width,
        size.height
    );
}

/// `photo [out] [preset] [transparent]`: still photo demo scene t=1.5
/// ala `manim --format=png` — resolusi dari preset kualitas, flag
/// "transparent" (huruf kecil apa adanya) menghasilkan PNG ber-alpha.
pub(super) fn cmd_photo(out: Option<&str>, preset: Option<&str>, transparent_flag: Option<&str>) {
    let out_path = out.unwrap_or("output/photo.png");
    let preset = parse_preset_or_exit(preset, QualityPreset::High);
    let transparent = transparent_flag == Some("transparent");

    let opts = PhotoOptions {
        preset,
        scale: 1.0,
        transparent,
    };
    let pr = PhotoRenderer::new(opts);
    let scene = demo_scene();
    let mobjects = scene.mobjects_at_time(1.5);
    let fs = opts.frame_size();
    match pr.render_png(&mobjects, Path::new(out_path)) {
        Ok(()) => println!(
            "photo: {}x{} preset={} transparent={} -> {out_path}",
            fs.width,
            fs.height,
            preset.as_str(),
            transparent
        ),
        Err(e) => {
            eprintln!("render photo gagal: {e}");
            std::process::exit(1);
        }
    }
}

/// `frames [dir] [preset]`: 12 frame demo scene dengan t merata 0..total,
/// ditulis sebagai sekuens `{dir}/remanim_00001.png` .. (prefix "remanim",
/// 1-based 5 digit) — siap dipakai pipeline eksternal (Blender VSE dll.).
pub(super) fn cmd_frames(dir: Option<&str>, preset: Option<&str>) {
    let dir = dir.unwrap_or("output/frames");
    let preset = parse_preset_or_exit(preset, QualityPreset::Low);
    let fs = preset.frame_size();
    let renderer = RasterRenderer::new(fs);
    let scene = demo_scene();
    let total = scene.total_duration();

    let n = 12usize;
    let mut frames = Vec::with_capacity(n);
    for i in 0..n {
        let t = total * i as f32 / (n - 1) as f32;
        let mobjects = scene.mobjects_at_time(t);
        frames.push(renderer.render_png_bytes(&mobjects));
    }
    match write_frame_sequence(&frames, Path::new(dir), "remanim") {
        Ok(()) => println!(
            "frames: {n} frame {}x{} (t 0..{total:.1}s) -> {dir}/remanim_00001.png .. remanim_{n:05}.png",
            fs.width, fs.height
        ),
        Err(e) => {
            eprintln!("gagal tulis sekuens frame: {e}");
            std::process::exit(1);
        }
    }
}

/// `gif [out.gif] [preset]`: seluruh timeline demo scene -> GIF animasi
/// (dua pass ffmpeg: palettegen + paletteuse). Tanpa ffmpeg -> pesan
/// jelas + exit 1, bukan crash.
pub(super) fn cmd_gif(out: Option<&str>, preset: Option<&str>) {
    let out_path = out.unwrap_or("output/demo.gif");
    let preset = parse_preset_or_exit(preset, QualityPreset::Low);
    let fs = preset.frame_size();
    let fps = preset.fps();

    let scene = demo_scene();
    let total = scene.total_duration();
    let n_frames = (total * fps as f32).ceil() as usize;
    println!(
        "gif: {total:.1}s @ {fps}fps = {} frame ({}x{})",
        n_frames + 1,
        fs.width,
        fs.height
    );

    let renderer = RasterRenderer::new(fs);
    let mut frames = Vec::with_capacity(n_frames + 1);
    for i in 0..=n_frames {
        let t = i as f32 / fps as f32;
        let mobjects = scene.mobjects_at_time(t);
        frames.push(renderer.render_png_bytes(&mobjects));
    }

    let writer = VideoWriter {
        fps,
        ..Default::default()
    };
    if !writer.ffmpeg_available() {
        eprintln!(
            "ffmpeg tidak ditemukan (binary '{}'). GIF butuh ffmpeg — install dulu.",
            writer.ffmpeg_bin
        );
        std::process::exit(1);
    }
    match writer.encode_png_frames_format(VideoFormat::Gif, &frames, Path::new(out_path)) {
        Ok(p) => println!("gif tersimpan: {} ({total:.1}s)", p.display()),
        Err(e) => {
            eprintln!("gagal encode gif: {e}");
            std::process::exit(1);
        }
    }
}

/// `prog <lang> <source|@file> [out.png]` — jalankan program matematika
/// eksternal (haskell/j/k/lean/pascal/perl). Sumber diawali "@" dibaca
/// dari file (mis. `@progs/demo.k`). Argumen out.png (opsional) me-render
/// nilai terstruktur sebagai teks "= nilai" di tengah frame (PNG low).
/// `prog --list` menampilkan tabel status deteksi semua bahasa.
pub(super) fn cmd_prog(rest: &[String]) {
    let Some(lang) = rest.first().map(|s| s.as_str()) else {
        eprintln!("pemakaian: remanim prog <lang> <source|@file> [out.png]");
        eprintln!("           remanim prog --list");
        std::process::exit(2);
    };

    if lang == "--list" || lang == "-l" {
        println!("{:<9}{:<8}{:<28}{}", "bahasa", "status", "binary", "versi");
        for s in registry::detect_all() {
            match &s.tool {
                Some(t) => println!("{:<9}{:<8}{:<28}{}", s.lang, "ok", t.binary, t.version),
                None => println!("{:<9}{:<8}{:<28}{}", s.lang, "-", "-", "-"),
            }
        }
        return;
    }

    let Some(source_arg) = rest.get(1) else {
        eprintln!("pemakaian: remanim prog {lang} <source|@file> [out.png]");
        std::process::exit(2);
    };
    let Some(runner) = registry::runner_by_lang(lang) else {
        eprintln!(
            "bahasa tidak dikenal: '{lang}' (pilihan: haskell, j, k, lean, pascal, perl)"
        );
        std::process::exit(1);
    };

    // Sumber: "@path" = baca isi file; selain itu kode literal.
    let source = if let Some(file) = source_arg.strip_prefix('@') {
        match std::fs::read_to_string(file) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("gagal membaca file sumber {file}: {e}");
                std::process::exit(1);
            }
        }
    } else {
        source_arg.clone()
    };

    let out = match runner.run(&source) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("eksekusi {lang} gagal: {e}");
            std::process::exit(1);
        }
    };
    if !out.stdout.is_empty() {
        // stdout mentah apa adanya; kmini mengeluarkan nilai tanpa newline
        // di akhir — tambahkan agar tidak menyatu dengan baris berikutnya.
        if out.stdout.ends_with('\n') {
            print!("{}", out.stdout);
        } else {
            println!("{}", out.stdout);
        }
    }
    if !out.stderr.is_empty() {
        eprintln!("stderr: {}", out.stderr);
    }
    println!("nilai: {}", out.value.to_display());

    // Opsional: render nilai terstruktur sebagai PNG "= nilai".
    if let Some(png_path) = rest.get(2).map(|s| s.as_str()) {
        match result_to_vmobject(&out, Rgba::WHITE) {
            Ok(vm) => {
                let png = RasterRenderer::new(FrameSize::low()).render_png_bytes(&[vm]);
                write_png_bytes(png_path, &png);
                println!("nilai -> {png_path}");
            }
            Err(e) => {
                eprintln!("render nilai gagal: {e}");
                std::process::exit(1);
            }
        }
    }
}

/// `align [out.png]`: demo environment LaTeX `align` — dua baris equation
/// dengan alignment pada `&` (pola sama dengan cmd_matrix).
pub(super) fn cmd_align(out: Option<&str>) {
    let out_path = out.unwrap_or("output/align.png");
    let src = MathSource::Latex(r"\begin{align} f(x) &= x^2 \\ g(x) &= 2x \end{align}".into());

    let renderer = ReMathRenderer::with_default_font();
    let rendered = match renderer.render(&src) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("parse align gagal: {e}");
            std::process::exit(1);
        }
    };

    let mut vms = rendered.to_vmobjects(Rgba::WHITE);
    let (dx, dy) = rendered.center_offset();
    for v in vms.iter_mut() {
        v.shift(Point3D::new(dx, dy, 0.0));
    }

    let px = RasterRenderer::new(FrameSize::hd());
    match px.save_png(&vms, Path::new(out_path)) {
        Ok(()) => println!(
            "align -> {out_path} ({} vmobject, {} glyph)",
            vms.len(),
            rendered.layout.glyph_count()
        ),
        Err(e) => {
            eprintln!("render gagal: {e}");
            std::process::exit(1);
        }
    }
}
