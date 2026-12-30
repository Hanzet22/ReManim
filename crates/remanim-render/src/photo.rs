//! Photo exporter — penguatan jalur **foto**: PNG (background
//! transparan opsional) dan JPEG via `jpeg-encoder`.
//!
//! Padankan `scene.save_image` / `scene.save_image_transparent`
//! ManimCE, di atas [`RasterRenderer`] existing (tiny-skia).

use remanim_core::mobject::{Rgba, VMobject};

use crate::raster::{FrameSize, RasterRenderer};

/// Konfigurasi foto (ukuran, background, transparansi default).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhotoConfig {
    pub width: u32,
    pub height: u32,
    /// Warna background bila tidak transparan (default hitam Manim).
    pub background: Rgba,
    /// Default transparansi bila pemanggil tidak menentukan eksplisit.
    pub transparent: bool,
}

impl Default for PhotoConfig {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            background: Rgba::BLACK,
            transparent: false,
        }
    }
}

/// Exporter foto: render VMobject ke Pixmap sekali, encode ke beberapa
/// format (PNG / JPEG).
#[derive(Debug, Clone)]
pub struct PhotoExporter {
    /// Konfigurasi ukuran & warna.
    pub config: PhotoConfig,
    /// Renderer raster di belakang (ukuran mengikuti config).
    pub renderer: RasterRenderer,
}

impl PhotoExporter {
    pub fn new(config: PhotoConfig) -> Self {
        Self {
            renderer: RasterRenderer::new(FrameSize {
                width: config.width,
                height: config.height,
            }),
            config,
        }
    }

    /// Render ke Pixmap tiny-skia. `transparent = true` -> background
    /// tidak di-fill sehingga alpha = 0 di area kosong.
    pub fn render_pixmap(&self, vmobjects: &[VMobject], transparent: bool) -> tiny_skia::Pixmap {
        let background = if transparent {
            None
        } else {
            Some(self.config.background)
        };
        self.renderer.render_pixmap_bg(vmobjects, background)
    }

    /// Render frame ke bytes PNG.
    pub fn png_bytes(&self, vmobjects: &[VMobject], transparent: bool) -> Vec<u8> {
        self.render_pixmap(vmobjects, transparent)
            .encode_png()
            .unwrap_or_default()
    }

    /// Render + simpan PNG ke file.
    pub fn save_png(
        &self,
        vmobjects: &[VMobject],
        path: &std::path::Path,
        transparent: bool,
    ) -> Result<(), String> {
        let pixmap = self.render_pixmap(vmobjects, transparent);
        pixmap
            .save_png(path)
            .map_err(|e| format!("gagal simpan {}: {:?}", path.display(), e))
    }

    /// Render frame ke bytes JPEG (RGB, alpha dikomposit ke
    /// background config). `quality` 1..=100 (di-clamp).
    pub fn jpeg_bytes(&self, vmobjects: &[VMobject], quality: u8) -> Result<Vec<u8>, String> {
        let pixmap = self.render_pixmap(vmobjects, self.config.transparent);
        let rgb = rgba_to_rgb(pixmap.data(), self.config.background);
        let mut out = Vec::new();
        let encoder = jpeg_encoder::Encoder::new(&mut out, quality.clamp(1, 100));
        encoder
            .encode(
                &rgb,
                pixmap.width() as u16,
                pixmap.height() as u16,
                jpeg_encoder::ColorType::Rgb,
            )
            .map_err(|e| format!("gagal encode JPEG: {e}"))?;
        Ok(out)
    }

    /// Render + simpan JPEG ke file.
    pub fn save_jpeg(
        &self,
        vmobjects: &[VMobject],
        path: &std::path::Path,
        quality: u8,
    ) -> Result<(), String> {
        let bytes = self.jpeg_bytes(vmobjects, quality)?;
        std::fs::write(path, bytes)
            .map_err(|e| format!("gagal simpan {}: {e}", path.display()))
    }
}

/// Konversi RGBA8 premultiplied (tiny-skia) ke RGB dengan komposit ke
/// background (JPEG tidak punya alpha):
/// `out = premul_rgb + bg * (1 - a)` — "over" pada background opaque.
/// Alpha background < 1 diabaikan (dianggap warna penuh).
fn rgba_to_rgb(data: &[u8], background: Rgba) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 4 * 3);
    for px in data.chunks_exact(4) {
        let a = px[3] as f32 / 255.0;
        let bg = [background.r, background.g, background.b];
        for (i, ch) in bg.iter().enumerate() {
            let src = px[i] as f32 / 255.0;
            let v = src + ch.clamp(0.0, 1.0) * (1.0 - a);
            out.push((v * 255.0 + 0.5).min(255.0) as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use remanim_core::point::Point3D;
    use remanim_core::shapes::circle;

    fn exporter() -> PhotoExporter {
        PhotoExporter::new(PhotoConfig {
            width: 320,
            height: 200,
            ..Default::default()
        })
    }

    fn scene() -> Vec<VMobject> {
        let mut c = circle(Point3D::ZERO, 2.0);
        c.fill_color = Rgba::BLUE;
        c.fill_opacity = 1.0;
        vec![c]
    }

    #[test]
    fn photo_config_default() {
        let cfg = PhotoConfig::default();
        assert_eq!(cfg.width, 1920);
        assert_eq!(cfg.height, 1080);
        assert!(!cfg.transparent);
        assert_eq!(cfg.background, Rgba::BLACK);
    }

    #[test]
    fn png_bytes_has_magic() {
        let png = exporter().png_bytes(&scene(), false);
        assert!(png.len() > 1000, "PNG kecil: {}", png.len());
        assert_eq!(&png[..4], &[0x89, b'P', b'N', b'G'], "magic bytes PNG");
    }

    #[test]
    fn png_transparent_has_alpha_zero() {
        let png = exporter().png_bytes(&scene(), true);
        let pixmap = tiny_skia::Pixmap::decode_png(&png).expect("decode PNG");
        // pojok kiri atas harus transparan penuh
        let px = &pixmap.data()[0..4];
        assert_eq!(px[3], 0, "alpha pojok harus 0: {:?}", px);
        // pusat scene (lingkaran) harus opaque
        let cx = (160 + 44) as usize; // radius 2 unit * ~22 px/unit
        let idx = (100 * 320 + cx) * 4;
        assert_eq!(pixmap.data()[idx + 3], 255);
    }

    #[test]
    fn png_opaque_background_black() {
        let png = exporter().png_bytes(&scene(), false);
        let pixmap = tiny_skia::Pixmap::decode_png(&png).expect("decode PNG");
        let px = &pixmap.data()[0..4];
        // background hitam opaque (premultiplied hitam = 0,0,0,255)
        assert_eq!(px[3], 255, "alpha pojok harus 255");
        assert_eq!(px[0], 0, "r hitam");
    }

    #[test]
    fn save_png_file_roundtrip() {
        let path = std::env::temp_dir().join("remanim_test_photo.png");
        let _ = std::fs::remove_file(&path);
        exporter().save_png(&scene(), &path, false).expect("save");
        let bytes = std::fs::read(&path).expect("baca file");
        assert_eq!(&bytes[..4], &[0x89, b'P', b'N', b'G']);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn jpeg_bytes_has_magic() {
        let jpg = exporter().jpeg_bytes(&scene(), 90).expect("encode JPEG");
        assert!(jpg.len() > 500, "JPEG kecil: {}", jpg.len());
        // magic: FF D8 (SOI)
        assert_eq!(&jpg[..2], &[0xFF, 0xD8], "magic bytes JPEG");
        // EOI marker di akhir: FF D9
        assert_eq!(&jpg[jpg.len() - 2..], &[0xFF, 0xD9], "EOI JPEG");
    }

    #[test]
    fn save_jpeg_file_roundtrip() {
        let path = std::env::temp_dir().join("remanim_test_photo.jpg");
        let _ = std::fs::remove_file(&path);
        exporter()
            .save_jpeg(&scene(), &path, 80)
            .expect("save JPEG");
        let bytes = std::fs::read(&path).expect("baca file");
        assert_eq!(&bytes[..2], &[0xFF, 0xD8]);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn jpeg_quality_extremes_no_panic() {
        let ex = exporter();
        let low = ex.jpeg_bytes(&scene(), 1).expect("quality 1");
        let high = ex.jpeg_bytes(&scene(), 255).expect("quality 255 (clamp 100)");
        assert!(!low.is_empty() && !high.is_empty());
        // kualitas tinggi biasanya lebih besar
        assert!(high.len() >= low.len(), "q100 ({}) >= q1 ({})", high.len(), low.len());
    }

    #[test]
    fn transparent_and_opaque_differ() {
        let ex = exporter();
        let opaque = ex.png_bytes(&scene(), false);
        let transparent = ex.png_bytes(&scene(), true);
        assert_ne!(opaque, transparent, "background harus membedakan output");
    }
}
