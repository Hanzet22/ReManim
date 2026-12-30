//! Raster renderer: VMobject -> pixel buffer -> PNG.
//! Padanan jalur Cairo ManimCE, tapi pakai tiny-skia (pure Rust).
//!
//! Konversi koordinat: scene Manim (FRAME_WIDTH=14.2222, FRAME_HEIGHT=8.0)
//! -> pixel, dengan y dibalik (scene y-up, pixel y-down).

use remanim_core::bezier::CubicBezier;
use remanim_core::mobject::{Rgba, VMobject};
use remanim_core::point::Point3D;
use remanim_core::three::Camera3D;
use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

/// Ukuran frame Manim (unit scene) — re-export konstanta core.
pub use remanim_core::point::{FRAME_HEIGHT, FRAME_WIDTH};

/// Background default Manim (hitam).
pub const BACKGROUND: Rgba = Rgba::BLACK;

/// Resolusi frame.
#[derive(Debug, Clone, Copy)]
pub struct FrameSize {
    pub width: u32,
    pub height: u32,
}

impl FrameSize {
    /// 1920x1080 (default `-qh` ManimCE).
    pub fn hd() -> Self {
        Self {
            width: 1920,
            height: 1080,
        }
    }

    /// 854x480 (default `-ql` ManimCE).
    pub fn low() -> Self {
        Self {
            width: 854,
            height: 480,
        }
    }

    /// Skala scene-unit -> pixel.
    pub fn scale(&self) -> f32 {
        self.width as f32 / FRAME_WIDTH
    }
}

impl Default for FrameSize {
    fn default() -> Self {
        Self::hd()
    }
}

/// Rasterizer offline.
#[derive(Debug, Clone, Copy)]
pub struct RasterRenderer {
    pub size: FrameSize,
}

impl RasterRenderer {
    pub fn new(size: FrameSize) -> Self {
        Self { size }
    }

    /// Transformasi scene -> pixel (y dibalik), dihitung manual
    /// (tanpa matrix tiny-skia supaya bebas ambiguitas urutan).
    fn map_point(&self, p: Point3D) -> (f32, f32) {
        let s = self.size.scale();
        (
            (p.x + FRAME_WIDTH / 2.0) * s,
            (FRAME_HEIGHT / 2.0 - p.y) * s,
        )
    }

    /// Render satu frame ke PNG buffer (RGBA8).
    pub fn render_frame(&self, vmobjects: &[VMobject]) -> Vec<u8> {
        let pixmap = self.render_pixmap(vmobjects);
        pixmap.data().to_vec()
    }

    /// Render satu frame sebagai Pixmap tiny-skia.
    pub fn render_pixmap(&self, vmobjects: &[VMobject]) -> Pixmap {
        self.render_pixmap_bg(vmobjects, Some(BACKGROUND))
    }

    /// Render dengan background eksplisit (API baru). `None` = tidak
    /// di-fill sama sekali -> alpha 0 di area kosong (foto transparan,
    /// dipakai [`PhotoExporter`](crate::photo::PhotoExporter)).
    /// Perilaku `render_pixmap` lama tidak berubah.
    pub fn render_pixmap_bg(&self, vmobjects: &[VMobject], background: Option<Rgba>) -> Pixmap {
        let mut pixmap =
            Pixmap::new(self.size.width, self.size.height).expect("pixmap alloc gagal");
        if let Some(bg_color) = background {
            let bg =
                Color::from_rgba(bg_color.r, bg_color.g, bg_color.b, bg_color.a).unwrap();
            pixmap.fill(bg);
        }

        let t = Transform::identity();
        for v in vmobjects {
            self.draw_vmobject(&mut pixmap, v, t);
        }
        pixmap
    }

    /// Gambar satu VMobject (fill + stroke), lalu recurse ke
    /// submobjects — urutan DFS seperti Manim (self dulu, lalu anak).
    fn draw_vmobject(&self, pixmap: &mut Pixmap, v: &VMobject, t: Transform) {
        if !v.points().is_empty() {
            if let Some(path) = self.vmobject_to_path(v) {
                // Fill dulu (di bawah), lalu stroke di atasnya — urutan Manim.
                if v.fill_opacity > 0.0 {
                    let c = to_color(v.fill_color, v.fill_opacity);
                    if let Some(color) = c {
                        let paint = Paint {
                            shader: tiny_skia::Shader::SolidColor(color),
                            anti_alias: true,
                            ..Default::default()
                        };
                        pixmap.fill_path(&path, &paint, FillRule::EvenOdd, t, None);
                    }
                }

                if v.stroke_width > 0.0 && v.stroke_opacity > 0.0 {
                    let c = to_color(v.stroke_color, v.stroke_opacity);
                    if let Some(color) = c {
                        // Konvensi ManimCE: stroke_width dalam PIXEL layar,
                        // tidak diskalakan dengan resolusi.
                        let stroke = Stroke {
                            width: v.stroke_width,
                            line_cap: tiny_skia::LineCap::Round,
                            line_join: tiny_skia::LineJoin::Round,
                            ..Default::default()
                        };
                        let paint = Paint {
                            shader: tiny_skia::Shader::SolidColor(color),
                            anti_alias: true,
                            ..Default::default()
                        };
                        pixmap.stroke_path(&path, &paint, &stroke, t, None);
                    }
                }
            }
        }
        for sub in &v.submobjects {
            self.draw_vmobject(pixmap, sub, t);
        }
    }

    /// Bangun Path tiny-skia dari kurva-kurva VMobject, langsung dalam
    /// koordinat pixel.
    ///
    /// Penting: kurva berturut-turut hanya tersambung kalau anchor-nya
    /// kontinu (p3 == p0 berikutnya, konvensi Manim). Kalau putus
    /// (glyph multi-kontour, mis. 'b' punya badan + lubang; atau glyph
    /// berbeda dalam satu VMobject text), mulai subpath baru dengan
    /// move_to — kalau tidak, muncul garis penghubung palsu antar
    /// kontour (blob/wedge).
    fn vmobject_to_path(&self, v: &VMobject) -> Option<Path> {
        let curves: Vec<CubicBezier> = v.curves();
        if curves.is_empty() {
            return None;
        }
        let map = |p: Point3D| self.map_point(p);
        let (x0, y0) = map(curves[0].p0);
        let mut pb = PathBuilder::new();
        pb.move_to(x0, y0);
        let mut cur = curves[0].p0;
        for c in &curves {
            if (c.p0 - cur).length_squared() > 1e-10 {
                // subpath putus -> mulai kontour baru
                let (nx, ny) = map(c.p0);
                pb.move_to(nx, ny);
            }
            let (x1, y1) = map(c.p1);
            let (x2, y2) = map(c.p2);
            let (x3, y3) = map(c.p3);
            pb.cubic_to(x1, y1, x2, y2, x3, y3);
            cur = c.p3;
        }
        if v.is_closed() {
            pb.close();
        }
        pb.finish()
    }

    /// Render dan simpan ke file PNG.
    pub fn save_png(&self, vmobjects: &[VMobject], path: &std::path::Path) -> Result<(), String> {
        let pixmap = self.render_pixmap(vmobjects);
        pixmap
            .save_png(path)
            .map_err(|e| format!("gagal simpan {}: {:?}", path.display(), e))
    }

    /// Render satu frame langsung ke bytes PNG (untuk video writer).
    pub fn render_png_bytes(&self, vmobjects: &[VMobject]) -> Vec<u8> {
        let pixmap = self.render_pixmap(vmobjects);
        pixmap.encode_png().unwrap_or_default()
    }

    // ------------------------------------------------------------------
    // Jalur 3D — proyeksi kamera + painter's algorithm
    // ------------------------------------------------------------------

    /// Proyeksikan seluruh adegan 3D ke koordinat layar 2D lewat
    /// [`Camera3D`] dan urutkan jauh -> dekat (painter's algorithm).
    /// Padankan langkah kamera ManimGL sebelum raster.
    pub fn project_3d(&self, vmobjects: &[VMobject], camera: &Camera3D) -> Vec<VMobject> {
        let sorted = remanim_core::three::sort_by_depth(vmobjects, camera);
        sorted
            .into_iter()
            .map(|v| {
                v.mapped(|p| {
                    let q = camera.project(p);
                    Point3D::new(q.x, q.y, 0.0)
                })
            })
            .collect()
    }

    /// Render frame 3D (proyeksi + fill/stroke sama seperti 2D).
    pub fn render_pixmap_3d(&self, vmobjects: &[VMobject], camera: &Camera3D) -> Pixmap {
        let projected = self.project_3d(vmobjects, camera);
        self.render_pixmap(&projected)
    }

    /// Render frame 3D ke PNG bytes (untuk video writer).
    pub fn render_png_bytes_3d(&self, vmobjects: &[VMobject], camera: &Camera3D) -> Vec<u8> {
        let pixmap = self.render_pixmap_3d(vmobjects, camera);
        pixmap.encode_png().unwrap_or_default()
    }

    /// Render + simpan frame 3D ke file PNG.
    pub fn save_png_3d(
        &self,
        vmobjects: &[VMobject],
        camera: &Camera3D,
        path: &std::path::Path,
    ) -> Result<(), String> {
        let pixmap = self.render_pixmap_3d(vmobjects, camera);
        pixmap
            .save_png(path)
            .map_err(|e| format!("gagal simpan {}: {:?}", path.display(), e))
    }
}

/// Konversi Rgba (straight alpha) ke Color tiny-skia (premultiplied).
fn to_color(c: Rgba, opacity: f32) -> Option<Color> {
    let a = (c.a * opacity).clamp(0.0, 1.0);
    if a <= 0.0 {
        return None;
    }
    // tiny-skia Color::from_rgba menerima straight alpha dan
    // mengonversi ke premultiplied secara internal.
    Color::from_rgba(c.r, c.g, c.b, a)
}

/// Encode Pixmap ke bytes PNG (untuk video writer nanti).
pub fn pixmap_to_png_bytes(pixmap: &Pixmap) -> Vec<u8> {
    pixmap.encode_png().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use remanim_core::mobject::Rgba;
    use remanim_core::point::Point3D;
    use remanim_core::shapes::circle;
    use remanim_core::three::{box3d, Camera3D};

    #[test]
    fn render_frame_dimensions() {
        let r = RasterRenderer::new(FrameSize::low());
        let c = circle(Point3D::ZERO, 2.0);
        let data = r.render_frame(&[c]);
        assert_eq!(data.len(), (854 * 480 * 4) as usize);
    }

    #[test]
    fn render_pixmap_bg_transparent_and_custom() {
        let r = RasterRenderer::new(FrameSize {
            width: 64,
            height: 48,
        });
        let c = circle(Point3D::ZERO, 1.0);
        // None = tanpa fill -> alpha 0 di pojok
        let transparent = r.render_pixmap_bg(&[c.clone()], None);
        assert_eq!(transparent.data()[3], 0, "pojok harus alpha 0");
        // background custom merah
        let red = r.render_pixmap_bg(&[c.clone()], Some(Rgba::new(1.0, 0.0, 0.0, 1.0)));
        assert_eq!(red.data()[0], 255, "pojok harus merah");
        assert_eq!(red.data()[3], 255);
        // render_pixmap lama tetap background hitam
        let default = r.render_pixmap(&[c]);
        assert_eq!(default.data()[3], 255);
        assert_eq!(default.data()[0], 0);
    }

    #[test]
    fn project_3d_sorts_and_projects() {
        let cam = Camera3D::default();
        let near = box3d(Point3D::new(0.0, 0.0, 4.0), 1.0, 1.0, 1.0, Rgba::RED);
        let far = box3d(Point3D::new(0.0, 0.0, -4.0), 1.0, 1.0, 1.0, Rgba::BLUE);
        let r = RasterRenderer::new(FrameSize::low());
        let projected = r.project_3d(&[near, far], &cam);
        assert_eq!(projected.len(), 2);
        // semua titik hasil proyeksi finite dan z dibuang (0.0)
        for v in &projected {
            for p in v.points() {
                assert!(p.x.is_finite() && p.y.is_finite() && p.z == 0.0);
            }
        }
    }

    #[test]
    fn render_3d_frame_ok() {
        let cam = Camera3D::default();
        let cube = box3d(Point3D::ZERO, 3.0, 3.0, 3.0, Rgba::GREEN);
        let r = RasterRenderer::new(FrameSize::low());
        let png = r.render_png_bytes_3d(&[cube], &cam);
        assert!(png.len() > 1000, "PNG 3D harus ter-encode: {}", png.len());
        // header PNG
        assert_eq!(&png[..4], &[0x89, b'P', b'N', b'G']);
    }

    #[test]
    fn save_3d_png_file() {
        let cam = Camera3D::orthographic();
        let c = remanim_core::three::sphere(Point3D::ZERO, 2.0, 6, 10, Rgba::BLUE);
        let r = RasterRenderer::new(FrameSize::low());
        let path = std::env::temp_dir().join("remanim_test_3d.png");
        let _ = std::fs::remove_file(&path);
        r.save_png_3d(&[c], &cam, &path).expect("save 3d gagal");
        let meta = std::fs::metadata(&path).unwrap();
        assert!(meta.len() > 1000);
        let _ = std::fs::remove_file(&path);
    }
}
