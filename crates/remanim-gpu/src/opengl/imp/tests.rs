//! Test backend OpenGL — skip pattern: di mesin tanpa GPU semua test GPU
//! tetap HIJAU. (Dipecah dari opengl.rs — perilaku verbatim.)

use remanim_core::mobject::{Rgba, VMobject};
use remanim_core::point::Point3D;
use remanim_core::shapes;

use super::geom::build_geometry;
use super::render::OpenGLRenderer;
use crate::backend::{GpuBackend, GpuError, GpuFrameRenderer};

/// Renderer GPU bila tersedia; None (skip) bila tidak — tanpa panic.
fn gpu_or_skip(width: u32, height: u32) -> Option<OpenGLRenderer> {
    match OpenGLRenderer::new(width, height) {
        Ok(r) => Some(r),
        Err(e) => {
            eprintln!("GPU tidak tersedia, skip: {e}");
            None
        }
    }
}

/// (a) probe atau skip: Err -> catat & return; Ok -> lanjut render.
#[test]
fn probe_or_skip() {
    match OpenGLRenderer::probe() {
        Err(e) => eprintln!("GPU tidak tersedia, skip: {e}"),
        Ok(info) => {
            eprintln!("GPU terdeteksi: {}", info.summary());
            // Lanjut: renderer harus bisa dibuat & render.
            if let Ok(mut r) = OpenGLRenderer::new(32, 32) {
                assert_eq!(r.info().backend, GpuBackend::OpenGL);
                assert_eq!(r.size(), (32, 32));
                let _ = r.clear_test(0.0, 0.0, 0.0);
            }
        }
    }
}

/// Probe dua kali tidak boleh panik dan harus deterministik.
#[test]
fn probe_repeatable_without_panic() {
    let a = OpenGLRenderer::probe();
    let b = OpenGLRenderer::probe();
    assert_eq!(a.is_ok(), b.is_ok(), "probe harus deterministik");
}

/// (b) clear_test 0.2, 0.4, 0.6 — pixel tengah = (51, 102, 153, 255)
/// dengan toleransi +-3/255. Skip bila GPU tidak ada.
#[test]
fn clear_test_matches_color_when_gpu_available() {
    let Some(mut r) = gpu_or_skip(64, 64) else { return };
    let f = r.clear_test(0.2, 0.4, 0.6).expect("clear_test gagal");
    f.validate().expect("frame tidak valid");
    assert_eq!((f.width, f.height), (64, 64));
    let (w, h) = (f.width as usize, f.height as usize);
    let idx = ((h / 2) * w + w / 2) * 4;
    let expected = [51u8, 102, 153, 255];
    for (i, &exp) in expected.iter().enumerate() {
        let got = f.rgba[idx + i] as i32;
        assert!(
            (got - exp as i32).abs() <= 3,
            "channel {i}: got {got}, expected {exp}"
        );
    }
}

/// Resize realokasi texture; clear setelah resize tetap benar. Skip
/// bila GPU tidak ada.
#[test]
fn resize_then_clear_when_gpu_available() {
    let Some(mut r) = gpu_or_skip(32, 32) else { return };
    r.resize(96, 64).expect("resize gagal");
    assert_eq!(r.size(), (96, 64));
    let f = r.clear_test(0.0, 1.0, 0.0).expect("clear setelah resize gagal");
    assert_eq!((f.width, f.height), (96, 64));
    let idx = ((64 / 2) * 96 + 96 / 2) * 4;
    assert!(f.rgba[idx] <= 3, "R: {}", f.rgba[idx]);
    assert!(f.rgba[idx + 1] >= 252, "G: {}", f.rgba[idx + 1]);
    assert!(f.rgba[idx + 2] <= 3, "B: {}", f.rgba[idx + 2]);
}

/// End-to-end: stroke lingkaran benar-benar tergambar di atas
/// background hitam. Skip bila GPU tidak ada.
#[test]
fn render_frame_draws_stroke_when_gpu_available() {
    let Some(mut r) = gpu_or_skip(64, 64) else { return };
    let circle = shapes::circle(Point3D::ZERO, 3.0);
    let f = r.render_frame(&[circle]).expect("render_frame gagal");
    // pixel tengah = interior lingkaran tanpa stroke -> background.
    let (w, h) = (f.width as usize, f.height as usize);
    let idx = ((h / 2) * w + w / 2) * 4;
    assert!(f.rgba[idx] <= 3 && f.rgba[idx + 1] <= 3 && f.rgba[idx + 2] <= 3);
    // ada minimal satu pixel stroke (terang) di frame.
    let lit = f.rgba.chunks_exact(4).filter(|p| p[0] > 16 && p[1] > 16 && p[2] > 16).count();
    assert!(lit > 0, "stroke lingkaran harus terlihat");
}

/// (c) Deterministik non-GPU: builder geometri dari `shapes::circle`
/// menghasilkan vertex > 0 dan semua koordinat dalam rentang pixel.
#[test]
fn geometry_builder_circle_vertices_in_pixel_range() {
    let circle = shapes::circle(Point3D::ZERO, 2.0);
    let (width, height) = (854u32, 480u32);
    let geom = build_geometry(&circle, width);
    // circle default: fill_opacity 0 -> tanpa vertex fill.
    assert!(geom.fill.is_empty());
    // 8 kurva kontinu -> 1 kontur stroke.
    assert_eq!(geom.strokes.len(), 1);
    let total: usize = geom.strokes.iter().map(|s| s.len()).sum();
    assert!(total > 0, "circle harus menghasilkan vertex stroke");
    for (x, y) in geom.strokes.iter().flatten().copied() {
        assert!(x.is_finite() && y.is_finite(), "koordinat tidak finite");
        assert!(x >= -1.0 && x <= width as f32 + 1.0, "x={x} di luar frame");
        assert!(y >= -1.0 && y <= height as f32 + 1.0, "y={y} di luar frame");
    }
}

/// Fill persegi: fan 4 anchor -> 4 triangle = 24 float; stroke mati
/// karena stroke_width 0.
#[test]
fn geometry_builder_fill_square_fan() {
    let mut sq = shapes::square(4.0);
    sq.fill_color = Rgba::RED;
    sq.fill_opacity = 1.0;
    sq.stroke_width = 0.0;
    let geom = build_geometry(&sq, 854);
    assert_eq!(geom.fill.len(), 24);
    assert!(geom.strokes.is_empty());
}

/// Dua lingkaran terpisah dalam satu VMobject -> 2 kontur (tidak ada
/// garis penghubung palsu), fill fan 2 polygon.
#[test]
fn geometry_builder_splits_disconnected_contours() {
    let c1 = shapes::circle(Point3D::ZERO, 1.0);
    let c2 = shapes::circle(Point3D::new(5.0, 0.0, 0.0), 1.0);
    let mut merged = VMobject::new();
    let mut curves = c1.curves();
    curves.extend(c2.curves());
    merged.set_from_curves(curves);
    merged.fill_color = Rgba::BLUE;
    merged.fill_opacity = 1.0;
    let geom = build_geometry(&merged, 854);
    assert_eq!(geom.strokes.len(), 2, "harus terpecah 2 kontur");
    // 2 polygon x 8 anchor x 3 vertex x 2 koordinat = 96 float
    assert_eq!(geom.fill.len(), 96);
}

/// Konstanta GpuError tersedia lewat jalur super (sanity import).
#[test]
fn gpu_error_displayable() {
    let e = GpuError::Invalid("tes".into());
    assert!(e.to_string().contains("tes"));
}
