//! Shader GLSL + pembangun geometri dari VMobject (koordinat pixel).
//! (Dipecah dari opengl.rs — perilaku verbatim, lihat mod.rs untuk gambaran.)

use remanim_core::mobject::VMobject;
use remanim_core::point::{Point3D, FRAME_HEIGHT, FRAME_WIDTH};

// ------------------------------------------------------------------
// Shader GLSL — header tergantung API konteks (desktop vs ES).
// ------------------------------------------------------------------

pub(super) const VS_BODY: &str = r#"
uniform mat4 u_ortho;
in vec2 a_pos;
void main() { gl_Position = u_ortho * vec4(a_pos, 0.0, 1.0); }
"#;

pub(super) const FS_BODY: &str = r#"
out vec4 u_out;
uniform vec4 u_color;
void main() { u_out = u_color; }
"#;

pub(super) fn vs_source(api: super::ffi::GlApi) -> String {
    match api {
        super::ffi::GlApi::Desktop => format!("#version 330 core\n{}", VS_BODY),
        super::ffi::GlApi::Es => format!("#version 300 es\nprecision highp float;\n{}", VS_BODY),
    }
}

pub(super) fn fs_source(api: super::ffi::GlApi) -> String {
    match api {
        super::ffi::GlApi::Desktop => format!("#version 330 core\n{}", FS_BODY),
        super::ffi::GlApi::Es => format!("#version 300 es\nprecision highp float;\n{}", FS_BODY),
    }
}

/// Matriks ortho kolom-major: pixel (0,0) kiri-ATAS -> clip (-1, 1).
/// y pixel dibalik karena readback glReadPixels bottom-up.
pub(super) fn ortho_matrix(width: u32, height: u32) -> [f32; 16] {
    let iw = 2.0 / width as f32;
    let ih = 2.0 / height as f32;
    [
        iw, 0.0, 0.0, 0.0, // kolom 0: x_clip = 2x/w - 1
        0.0, -ih, 0.0, 0.0, // kolom 1: y_clip = 1 - 2y/h
        0.0, 0.0, -1.0, 0.0, // kolom 2: z tidak dipakai (depth off)
        -1.0, 1.0, 0.0, 1.0, // kolom 3: offset
    ]
}

// ------------------------------------------------------------------
// Pembangun geometri — semantik IDENTIK dengan raster.rs
// ------------------------------------------------------------------

/// Epsilon pemisahan kontur pada koordinat scene — sama persis dengan
/// raster.rs (`(c.p0 - cur).length_squared() > 1e-10`).
const CONTOUR_EPS2: f32 = 1e-10;
/// Epsilon pixel untuk dedupe anchor penutup & segmen penutupan strip.
const PIXEL_EPS: f32 = 1e-3;

/// Hasil pembangunan geometri untuk satu VMobject (koordinat pixel).
#[derive(Debug, Default)]
pub(super) struct GeomData {
    /// Vertices fill sebagai pasangan (x, y) — digambar `GL_TRIANGLES`
    /// (triangle fan: centroid + polygon anchor per kontur).
    pub(super) fill: Vec<f32>,
    /// Kontur stroke: tiap kontur deretan titik (x, y) — digambar
    /// `GL_LINE_STRIP` per kontur.
    pub(super) strokes: Vec<Vec<(f32, f32)>>,
}

/// Konversi koordinat scene Manim -> pixel, y dibalik (identik
/// `RasterRenderer::map_point` di raster.rs).
fn map_scene_to_pixel(p: Point3D, width: u32) -> (f32, f32) {
    let s = width as f32 / FRAME_WIDTH;
    (
        (p.x + FRAME_WIDTH / 2.0) * s,
        (FRAME_HEIGHT / 2.0 - p.y) * s,
    )
}

/// Bangun geometri GPU dari satu VMobject — semantik identik dengan
/// `vmobject_to_path` raster.rs:
/// - kurva dari `v.curves()`; subpath baru ketika `p0` kurva != `p3`
///   kurva sebelumnya (epsilon 1e-10 pada length_squared, scene space);
/// - anchor kontur = p0 kontur lalu p3 tiap kurva dalam kontur.
///
/// # Batasan kualitas (dokumentasi wajib)
/// - **FILL approximate**: triangle fan dari polygon anchor + centroid.
///   Akurat untuk kontur convex-ish (lingkaran, persegi, poligon biasa)
///   tapi BISA salah untuk kontur cekung ekstrem — sisi-sisi fan bisa
///   keluar dari polygon. Raster.rs memakai `FillRule::EvenOdd` tiny-skia
///   yang selalu benar; GPU path sengaja menukar kebenaran topologis
///   dengan kesederhanaan pipeline (tanpa triangulasi ear-clipping).
/// - **STROKE** pakai `GL_LINE_STRIP` aliasing tanpa anti-alias, dan
///   `glLineWidth` di banyak driver GLES dibatasi maksimum 1.0.
/// - Penutupan strip hanya pada kontur TERAKHIR bila `v.is_closed()` —
///   paritas `PathBuilder::close()` tiny-skia di raster.rs.
pub(super) fn build_geometry(v: &VMobject, width: u32) -> GeomData {
    let mut out = GeomData::default();
    let curves = v.curves();
    if curves.is_empty() {
        return out;
    }

    // --- pecah kontur (paritas raster.rs vmobject_to_path) ---
    let mut contours: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut cur = curves[0].p0;
    contours.push(vec![map_scene_to_pixel(curves[0].p0, width)]);
    for c in &curves {
        if (c.p0 - cur).length_squared() > CONTOUR_EPS2 {
            // subpath putus -> mulai kontur baru (tanpa garis penghubung)
            contours.push(vec![map_scene_to_pixel(c.p0, width)]);
        }
        let (x, y) = map_scene_to_pixel(c.p3, width);
        contours.last_mut().unwrap().push((x, y));
        cur = c.p3;
    }

    // --- FILL: triangle fan per kontur (centroid + polygon anchor) ---
    if v.fill_opacity > 0.0 && v.fill_color.a * v.fill_opacity > 0.0 {
        for poly in &contours {
            // Buang anchor terakhir yang nyaris duplikat awal (kontur
            // tertutup) supaya fan tidak punya triangle degenerate.
            let mut pts: Vec<(f32, f32)> = poly.clone();
            if pts.len() > 1 {
                let first = pts[0];
                let last = *pts.last().unwrap();
                let dx = first.0 - last.0;
                let dy = first.1 - last.1;
                if dx * dx + dy * dy < PIXEL_EPS * PIXEL_EPS {
                    pts.pop();
                }
            }
            let n = pts.len();
            if n < 3 {
                continue; // garis/titik tidak punya area
            }
            let cx = pts.iter().map(|p| p.0).sum::<f32>() / n as f32;
            let cy = pts.iter().map(|p| p.1).sum::<f32>() / n as f32;
            for i in 0..n {
                let a = pts[i];
                let b = pts[(i + 1) % n]; // polygon tertutup (wrap)
                out.fill.extend_from_slice(&[cx, cy, a.0, a.1, b.0, b.1]);
            }
        }
    }

    // --- STROKE: line strip per kontur ---
    if v.stroke_width > 0.0 && v.stroke_opacity > 0.0 {
        let mut strips = contours.clone();
        // Paritas raster.rs: `if v.is_closed() { pb.close(); }` — close()
        // tiny-skia hanya menutup kontur TERAKHIR kembali ke titik awalnya.
        if v.is_closed() {
            if let Some(last) = strips.last_mut() {
                if let (Some(&first), Some(&end)) = (last.first(), last.last()) {
                    let dx = first.0 - end.0;
                    let dy = first.1 - end.1;
                    if dx * dx + dy * dy > PIXEL_EPS * PIXEL_EPS {
                        last.push(first);
                    }
                }
            }
        }
        out.strokes = strips;
    }

    out
}
