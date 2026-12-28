//! Test Fase 8 (S7): pipeline dispatch GPU/CPU + subcommand-level unit
//! untuk photo/preset + runner program matematika (k, perl) + folder progs/.
//!
//! Semua test dirancang HIJAU di mesin tanpa GPU dan tanpa tool eksternal
//! (skip pattern ala backend GPU): bila OpenGL/perl tidak ada, jalur GPU
//! /tool diverifikasi sebagai error yang rapi, bukan panic.

use remanim_core::shapes::{circle, square};
use remanim_core::{mobject::Rgba, point::Point3D};
use remanim_gpu::backend::GpuBackend;
use remanim_gpu::dispatch::{BackendChoice, RenderPipeline};
use remanim_gpu::opengl::OpenGLRenderer;
use remanim_prog::registry::runner_by_lang;
use remanim_prog::ProgValue;
use remanim_render::{FrameSize, PhotoOptions, PhotoRenderer, QualityPreset, RasterRenderer};
use remanim_scene::animation::builders;
use remanim_scene::Scene;
use std::path::Path;

/// Replika `demo_scene()` CLI (crate CLI = binary, tidak bisa di-import).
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

/// Path file sample di folder progs/ (root repo).
fn prog_path(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../progs/{name}"))
}

// ---------------------------------------------------------------------------
// RenderPipeline (dispatch.rs)
// ---------------------------------------------------------------------------

/// Pipeline Auto: di mesin tanpa GPU harus backend Cpu, dan render PNG
/// demo scene menghasilkan bytes PNG valid (signature header).
#[test]
fn pipeline_auto_cpu_fallback_dan_png_valid() {
    let gl_ok = OpenGLRenderer::probe().is_ok();
    let mut pipeline =
        RenderPipeline::new(BackendChoice::Auto, 320, 180).expect("Auto tidak pernah error");
    if !gl_ok {
        assert_eq!(
            pipeline.backend_name(),
            "Cpu",
            "mesin tanpa GPU: Auto harus fallback CPU"
        );
    }
    let scene = demo_scene();
    let mobs = scene.mobjects_at_time(1.5);
    let png = pipeline
        .render_png_bytes(&mobs)
        .expect("render PNG pipeline harus sukses");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "header PNG tidak valid");
}

/// Pipeline Auto: render_rgba mengembalikan buffer RGBA berukuran w*h*4.
#[test]
fn pipeline_auto_render_rgba_len() {
    let mut pipeline =
        RenderPipeline::new(BackendChoice::Auto, 256, 144).expect("Auto tidak pernah error");
    let rgba = pipeline.render_rgba(&[]).expect("render_rgba harus sukses");
    assert_eq!(rgba.len(), 256usize * 144 * 4);
}

/// Pipeline Force(OpenGL): di mesin tanpa GPU -> Err yang rapi (bukan
/// panic); di mesin dengan GPU -> sukses.
#[test]
fn pipeline_force_opengl_err_tanpa_gpu() {
    let gl_ok = OpenGLRenderer::probe().is_ok();
    let res = RenderPipeline::new(BackendChoice::Force(GpuBackend::OpenGL), 64, 64);
    if gl_ok {
        assert!(res.is_ok(), "GPU terdeteksi: Force(OpenGL) harus sukses");
    } else {
        assert!(res.is_err(), "Force(OpenGL) tanpa GPU harus Err, bukan panic");
    }
}

/// Pipeline CPU murni: PNG header valid pada frame demo scene.
#[test]
fn pipeline_cpu_png_header_valid() {
    let mut pipeline = RenderPipeline::new(BackendChoice::Cpu, 160, 90).unwrap();
    assert_eq!(pipeline.backend_name(), "Cpu");
    let scene = demo_scene();
    let mobs = scene.mobjects_at_time(1.5);
    let png = pipeline
        .render_png_bytes(&mobs)
        .expect("render PNG CPU harus sukses");
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
}

// ---------------------------------------------------------------------------
// Prog runners (remanim-prog) + folder progs/
// ---------------------------------------------------------------------------

/// Serialisasi test yang mengeksekusi runner perl: TempProgram menamai
/// direktori temp `{tag}_{pid}_{millis}` — dua runner perl paralel dalam
/// satu proses test bisa mendarat di direktori yang sama (milidetik sama)
/// dan saling menimpa `prog.pl` sebelum dibaca interpreter.
static PERL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Semantik K kanan-ke-kiri lewat runner registry: `2+2*3` = 2+(2*3) = 8.
#[test]
fn prog_k_right_to_left_arithmetic() {
    let runner = runner_by_lang("k").expect("kmini embedded selalu tersedia");
    let out = runner.run("2+2*3").expect("kmini tidak butuh binary eksternal");
    assert!(out.success());
    assert_eq!(out.value, ProgValue::Number(8.0));
}

/// File sample `progs/demo.k` (`+/!101` = jumlah 0..100 = 5050) jalan
/// via runner embedded kmini.
#[test]
fn prog_k_file_demo_k() {
    let runner = runner_by_lang("k").expect("kmini embedded selalu tersedia");
    let src =
        std::fs::read_to_string(prog_path("demo.k")).expect("progs/demo.k harus ada di repo");
    let out = runner.run(&src).expect("kmini harus bisa menjalankan demo.k");
    assert!(out.success());
    assert_eq!(out.value, ProgValue::Number(5050.0));
    assert_eq!(out.stdout.trim(), "5050");
}

/// Runner Perl (sandbox/CI dengan perl di PATH): `print 6*7;` -> Number(42).
#[test]
fn prog_perl_number() {
    // Lihat PERL_LOCK: mencegah tabrakan dir temp antar runner perl paralel.
    let _guard = PERL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let runner = runner_by_lang("perl").expect("registry memuat runner perl");
    if runner.detect().is_none() {
        eprintln!("skip: perl tidak ada di PATH");
        return;
    }
    let out = runner.run("print 6*7;").expect("perl harus jalan");
    assert!(out.success());
    assert_eq!(out.value, ProgValue::Number(42.0));
}

/// File sample `progs/demo.pl` -> List [2, 4, 6, 8, 10] (skip tanpa perl).
#[test]
fn prog_perl_file_demo_pl() {
    // Lihat PERL_LOCK: mencegah tabrakan dir temp antar runner perl paralel.
    let _guard = PERL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let runner = runner_by_lang("perl").expect("registry memuat runner perl");
    if runner.detect().is_none() {
        eprintln!("skip: perl tidak ada di PATH");
        return;
    }
    let src =
        std::fs::read_to_string(prog_path("demo.pl")).expect("progs/demo.pl harus ada di repo");
    let out = runner.run(&src).expect("perl harus bisa menjalankan demo.pl");
    assert!(out.success());
    assert_eq!(
        out.value,
        ProgValue::List(
            (1..=5)
                .map(|i| ProgValue::Number(i as f64 * 2.0))
                .collect()
        )
    );
}

/// Bahasa yang tool-nya tidak ada di PATH tetap error rapi, bukan panic
/// (semua runner kontrak tidak-panic) — contoh: haskell tanpa ghc.
#[test]
fn prog_runner_tanpa_tool_error_rapi() {
    let runner = runner_by_lang("haskell").expect("registry memuat runner haskell");
    if runner.detect().is_some() {
        eprintln!("skip: ghc/runghc ada di PATH, jalur tanpa tool tidak teruji");
        return;
    }
    let err = runner
        .run("main = print 1")
        .expect_err("tanpa tool harus Err");
    assert!(
        err.to_string().to_lowercase().contains("tidak ditemukan"),
        "pesan harus jelas: {err}"
    );
}

// ---------------------------------------------------------------------------
// Photo / preset (level unit untuk subcommand photo)
// ---------------------------------------------------------------------------

/// PhotoRenderer transparan atas demo scene t=1.5: byte alpha pojok
/// (pixel kiri-atas) harus 0, dan PNG output tetap RGBA (color type 6).
#[test]
fn photo_transparent_alpha_pojok_nol() {
    let opts = PhotoOptions {
        preset: QualityPreset::Low,
        scale: 1.0,
        transparent: true,
    };
    let pr = PhotoRenderer::new(opts);
    let scene = demo_scene();
    let mobs = scene.mobjects_at_time(1.5);

    // Buffer mentah RGBA (konfigurasi identik dengan renderer internal
    // PhotoRenderer: background None).
    let raw = RasterRenderer::new(opts.frame_size())
        .without_background()
        .render_frame(&mobs);
    assert_eq!(raw[3], 0, "alpha pojok kiri-atas harus 0 saat transparent");

    // PNG yang dihasilkan tetap color type RGBA (6).
    let png = pr.render_png_bytes(&mobs);
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(png[25], 6, "PNG transparan harus RGBA (color type 6)");
}

/// PhotoRenderer opaque: alpha pojok = 255 (background hitam Manim).
#[test]
fn photo_opaque_alpha_pojok_penuh() {
    let opts = PhotoOptions {
        preset: QualityPreset::Low,
        scale: 1.0,
        transparent: false,
    };
    let pr = PhotoRenderer::new(opts);
    let scene = demo_scene();
    let mobs = scene.mobjects_at_time(1.5);
    let png = pr.render_png_bytes(&mobs);
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(png[25], 6);
    // Buffer opaque: background Manim selalu alpha 255.
    let raw = RasterRenderer::new(opts.frame_size()).render_frame(&mobs);
    assert_eq!(raw[3], 255, "alpha pojok harus 255 saat opaque");
}

// ---------------------------------------------------------------------------
// QualityPreset alias flag ManimCE
// ---------------------------------------------------------------------------

/// `qk` -> Ultra (dan sisa alias ql/qm/qh) — kontrak parsing CLI.
#[test]
fn preset_alias_qk_adalah_ultra() {
    assert_eq!(QualityPreset::from_str("qk"), Some(QualityPreset::Ultra));
    assert_eq!(QualityPreset::from_str("ql"), Some(QualityPreset::Low));
    assert_eq!(QualityPreset::from_str("qm"), Some(QualityPreset::Medium));
    assert_eq!(QualityPreset::from_str("qh"), Some(QualityPreset::High));
    assert_eq!(QualityPreset::Ultra.frame_size(), FrameSize::uhd());
}
