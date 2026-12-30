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
    /// Faktor supersampling anti-aliasing (SSAA). `1` = off (default,
    /// perilaku byte-identik dengan versi lama); `n >= 2` = render di
    /// `size * n` lalu box-downsample ke `size` ([`downsample_pixmap`]).
    /// Lebar stroke ikut diskalakan `n`-kali supaya tebal akhirnya
    /// konsisten (konvensi ManimCE: stroke dalam pixel layar).
    pub ssaa: u32,
}

impl RasterRenderer {
    pub fn new(size: FrameSize) -> Self {
        Self { size, ssaa: 1 }
    }

    /// Renderer dengan supersampling AA (faktor di-clamp ke 1..=8).
    pub fn with_ssaa(size: FrameSize, ssaa: u32) -> Self {
        Self {
            size,
            ssaa: ssaa.clamp(1, 8),
        }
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
    ///
    /// Bila `ssaa > 1` frame dirender di `size * ssaa` (stroke diskalakan
    /// `ssaa`-kali) lalu box-downsample ke `size` — tepi lebih halus.
    /// `ssaa <= 1` byte-identik dengan jalur lama.
    pub fn render_pixmap_bg(&self, vmobjects: &[VMobject], background: Option<Rgba>) -> Pixmap {
        if self.ssaa > 1 {
            let f = self.ssaa.clamp(2, 8);
            let sup = RasterRenderer::new(FrameSize {
                width: self.size.width.saturating_mul(f),
                height: self.size.height.saturating_mul(f),
            })
            .draw_scene(vmobjects, background, f as f32);
            downsample_pixmap(&sup, f)
        } else {
            self.draw_scene(vmobjects, background, 1.0)
        }
    }

    /// Badan render: fill background + gambar semua VMobject (DFS).
    /// `stroke_scale` = faktor tebal stroke (supersampling).
    fn draw_scene(&self, vmobjects: &[VMobject], background: Option<Rgba>, stroke_scale: f32) -> Pixmap {
        let mut pixmap =
            Pixmap::new(self.size.width, self.size.height).expect("pixmap alloc gagal");
        if let Some(bg_color) = background {
            let bg =
                Color::from_rgba(bg_color.r, bg_color.g, bg_color.b, bg_color.a).unwrap();
            pixmap.fill(bg);
        }

        let t = Transform::identity();
        for v in vmobjects {
            self.draw_vmobject(&mut pixmap, v, t, stroke_scale);
        }
        pixmap
    }

    /// Gambar satu VMobject (fill + stroke), lalu recurse ke
    /// submobjects — urutan DFS seperti Manim (self dulu, lalu anak).
    /// `stroke_scale` mengalikan tebal stroke (1.0 = persis konvensi lama).
    fn draw_vmobject(&self, pixmap: &mut Pixmap, v: &VMobject, t: Transform, stroke_scale: f32) {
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
                        // tidak diskalakan dengan resolusi. Saat supersampling
                        // buffer n-kali, stroke ikut dikalikan n supaya setelah
                        // downsample tebal efektifnya tetap sama.
                        let stroke = Stroke {
                            width: v.stroke_width * stroke_scale,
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
            self.draw_vmobject(pixmap, sub, t, stroke_scale);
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

/// Box-downsample pixmap sebesar `factor` (supersampling anti-alias):
/// setiap pixel output = rata-rata blok `factor x factor` pixel input,
/// dihitung di ruang **premultiplied** RGBA (filter box benar di ruang
/// premultiplied — alpha & warna ter-blend linear).
///
/// - `factor <= 1` -> salinan identik byte-per-byte.
/// - Dimensi tak habis dibagi `factor` -> di-crop (sisa piksel di tepi
///   kanan/bawah diabaikan), output `floor(w/f) x floor(h/f)`.
/// - Bila hasil output 0 (pixmap lebih kecil dari factor) -> salinan
///   input dikembalikan apa adanya.
pub fn downsample_pixmap(src: &Pixmap, factor: u32) -> Pixmap {
    let f = factor.max(1) as usize;
    let ow = (src.width() as usize) / f;
    let oh = (src.height() as usize) / f;
    if ow == 0 || oh == 0 {
        return src.clone();
    }
    let mut out = Pixmap::new(ow as u32, oh as u32).expect("pixmap alloc gagal");
    let data = src.data();
    let sw = src.width() as usize;
    let area = (f * f) as u32;
    let half = area / 2;
    let out_data = out.data_mut();
    for oy in 0..oh {
        for ox in 0..ow {
            let mut sum = [0u32; 4];
            for dy in 0..f {
                let row = (oy * f + dy) * sw;
                for dx in 0..f {
                    let idx = (row + ox * f + dx) * 4;
                    sum[0] += data[idx] as u32;
                    sum[1] += data[idx + 1] as u32;
                    sum[2] += data[idx + 2] as u32;
                    sum[3] += data[idx + 3] as u32;
                }
            }
            let oidx = (oy * ow + ox) * 4;
            for c in 0..4 {
                out_data[oidx + c] = ((sum[c] + half) / area) as u8;
            }
        }
    }
    out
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

    // ------------------------------------------------------------------
    // Supersampling: downsample_pixmap + integrasi ssaa
    // ------------------------------------------------------------------

    /// Pixmap uji dengan warna solid per pixel (premultiplied == straight
    /// karena alpha penuh).
    fn solid_pixmap(w: u32, h: u32, rgba: [u8; 4]) -> Pixmap {
        let mut px = Pixmap::new(w, h).expect("alloc");
        for p in px.data_mut().chunks_exact_mut(4) {
            p.copy_from_slice(&rgba);
        }
        px
    }

    #[test]
    fn downsample_factor_one_is_identity() {
        let mut px = solid_pixmap(7, 5, [10, 20, 30, 40]);
        // variasikan beberapa pixel supaya identitas benar-benar dicek
        px.data_mut()[0..4].copy_from_slice(&[255, 0, 0, 255]);
        px.data_mut()[16..20].copy_from_slice(&[0, 255, 0, 255]);
        let out = downsample_pixmap(&px, 1);
        assert_eq!((out.width(), out.height()), (7, 5));
        assert_eq!(out.data(), px.data(), "factor 1 = identitas byte");
        // factor 0 juga diperlakukan sebagai 1
        let out0 = downsample_pixmap(&px, 0);
        assert_eq!(out0.data(), px.data());
    }

    #[test]
    fn downsample_known_2x2_blocks() {
        // 4x4: dua blok 2x2 — kiri merah, kanan hijau -> hasil [merah, hijau]
        let mut px = Pixmap::new(4, 4).expect("alloc");
        for y in 0..4usize {
            for x in 0..4usize {
                let c: [u8; 4] = if x < 2 { [255, 0, 0, 255] } else { [0, 255, 0, 255] };
                let idx = (y * 4 + x) * 4;
                px.data_mut()[idx..idx + 4].copy_from_slice(&c);
            }
        }
        let out = downsample_pixmap(&px, 2);
        assert_eq!((out.width(), out.height()), (2, 2));
        assert_eq!(&out.data()[0..4], &[255, 0, 0, 255], "blok kiri merah murni");
        assert_eq!(&out.data()[4..8], &[0, 255, 0, 255], "blok kanan hijau murni");

        // blok campur: 2x2 (1 putih + 3 hitam, semua opaque) -> rata-rata
        let mut px2 = Pixmap::new(2, 2).expect("alloc");
        for p in px2.data_mut().chunks_exact_mut(4) {
            p.copy_from_slice(&[0, 0, 0, 255]);
        }
        px2.data_mut()[0..4].copy_from_slice(&[255, 255, 255, 255]);
        let avg = downsample_pixmap(&px2, 2);
        assert_eq!((avg.width(), avg.height()), (1, 1));
        assert_eq!(&avg.data()[0..4], &[64, 64, 64, 255], "rata-rata 255/4 = 64 (rounded)");
    }

    #[test]
    fn downsample_odd_dimensions_crop() {
        // 5x3 uniform, factor 2 -> floor(5/2)=2 x floor(3/2)=1 (kolom/baris
        // sisa di-crop), warna uniform tetap uniform
        let px = solid_pixmap(5, 3, [12, 34, 56, 78]);
        let out = downsample_pixmap(&px, 2);
        assert_eq!((out.width(), out.height()), (2, 1), "dimensi ganjil di-crop");
        for p in out.data().chunks_exact(4) {
            assert_eq!(p, &[12, 34, 56, 78], "uniform tetap uniform");
        }
        // hasil lebih kecil: 320x200 -> 160x100
        let big = solid_pixmap(320, 200, [1, 2, 3, 255]);
        let small = downsample_pixmap(&big, 2);
        assert_eq!((small.width(), small.height()), (160, 100));
    }

    #[test]
    fn downsample_tiny_pixmap_returns_clone() {
        // 1x1 dengan factor 4 -> output 0x0 -> fallback salinan
        let px = solid_pixmap(1, 1, [9, 9, 9, 9]);
        let out = downsample_pixmap(&px, 4);
        assert_eq!((out.width(), out.height()), (1, 1));
        assert_eq!(out.data(), px.data());
    }

    #[test]
    fn ssaa_off_is_default_and_byte_identical_path() {
        // new() = ssaa 1 (perilaku lama); with_ssaa clamp
        let r = RasterRenderer::new(FrameSize::low());
        assert_eq!(r.ssaa, 1);
        let r2 = RasterRenderer::with_ssaa(FrameSize::low(), 0);
        assert_eq!(r2.ssaa, 1, "clamp bawah ke 1");
        let r3 = RasterRenderer::with_ssaa(FrameSize::low(), 99);
        assert_eq!(r3.ssaa, 8, "clamp atas ke 8");
        // ssaa=1 vs konstruksi lama harus render identik
        let c = circle(Point3D::ZERO, 2.0);
        let a = r.render_pixmap(&[c.clone()]);
        let b = RasterRenderer::with_ssaa(FrameSize::low(), 1).render_pixmap(&[c]);
        assert_eq!(a.data(), b.data());
    }

    #[test]
    fn ssaa_smooths_edges_and_keeps_dims() {
        let size = FrameSize {
            width: 200,
            height: 120,
        };
        let c = circle(Point3D::ZERO, 2.0);
        let plain = RasterRenderer::new(size).render_pixmap(&[c.clone()]);
        let aa = RasterRenderer::with_ssaa(size, 4).render_pixmap(&[c]);
        // dimensi output tetap (supersample -> downsample balik)
        assert_eq!((aa.width(), aa.height()), (200, 120));
        // piksel AA berbeda dari tanpa AA (tepi lebih halus)
        assert_ne!(plain.data(), aa.data(), "AA harus mengubah piksel tepi");
        // background pojok sama-sama hitam opaque
        assert_eq!(aa.data()[3], 255);
        assert_eq!(aa.data()[0], 0);
        // jumlah piksel non-background tidak meledak (downsample benar):
        // lingkaran radius 2 unit pada skala ~14 px/unit -> area ~2450 px
        let non_bg = aa
            .data()
            .chunks_exact(4)
            .filter(|p| p[0] != 0 || p[3] != 255)
            .count();
        let non_bg_plain = plain
            .data()
            .chunks_exact(4)
            .filter(|p| p[0] != 0 || p[3] != 255)
            .count();
        assert!(
            (non_bg as i64 - non_bg_plain as i64).abs() < 600,
            "area terisi harus konsisten: aa={non_bg} plain={non_bg_plain}"
        );
    }

    #[test]
    fn ssaa_transparent_background_stays_transparent() {
        let size = FrameSize {
            width: 100,
            height: 80,
        };
        let c = circle(Point3D::ZERO, 1.5);
        let aa = RasterRenderer::with_ssaa(size, 2).render_pixmap_bg(&[c], None);
        // pojok tetap alpha 0 (downsample premultiplied menjaga transparansi)
        assert_eq!(aa.data()[3], 0, "pojok tetap transparan");
        assert_eq!(aa.data()[0], 0);
    }
}
