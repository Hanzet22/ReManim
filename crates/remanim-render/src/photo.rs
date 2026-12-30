//! Photo exporter — penguatan jalur **foto**: PNG (background
//! transparan opsional), JPEG via `jpeg-encoder`, dan **APNG**
//! (animated PNG) via crate `png`.
//!
//! Padankan `scene.save_image` / `scene.save_image_transparent`
//! ManimCE, di atas [`RasterRenderer`] existing (tiny-skia).
//!
//! Ekstra v1.0.4: supersampling AA ([`PhotoConfig::scale`], render
//! `n`-kali lalu box-downsample), kualitas JPEG di config
//! ([`PhotoConfig::jpeg_quality`]), background eksplisit per-panggilan
//! ([`PhotoExporter::png_bytes_with_config`]), dan API APNG
//! ([`apng_bytes`], [`save_apng`], [`PhotoExporter::apng_bytes`]).

use remanim_core::mobject::{Rgba, VMobject};

use crate::raster::{FrameSize, RasterRenderer};

/// Konfigurasi foto (ukuran, background, transparansi default,
/// supersampling, kualitas JPEG).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhotoConfig {
    pub width: u32,
    pub height: u32,
    /// Warna background bila tidak transparan (default hitam Manim).
    pub background: Rgba,
    /// Default transparansi bila pemanggil tidak menentukan eksplisit.
    pub transparent: bool,
    /// Faktor supersampling anti-alias: render di `width * n x
    /// height * n` lalu box-downsample ke `width x height` (dimensi
    /// output tetap; tepi lebih halus). `1` = off (default), clamp 1..=8.
    pub scale: u32,
    /// Kualitas JPEG default 1..=100 (di-clamp saat encode). Default 90.
    pub jpeg_quality: u8,
}

impl PhotoConfig {
    /// Background efektif sebagai `Option`: `None` bila `transparent`,
    /// `Some(background)` bila opaque — padanan semantic `Option<Rgba>`
    /// untuk jalur PNG (fill vs transparan).
    pub fn background_option(&self) -> Option<Rgba> {
        if self.transparent {
            None
        } else {
            Some(self.background)
        }
    }
}

impl Default for PhotoConfig {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            background: Rgba::BLACK,
            transparent: false,
            scale: 1,
            jpeg_quality: 90,
        }
    }
}

/// Exporter foto: render VMobject ke Pixmap sekali, encode ke beberapa
/// format (PNG / JPEG / APNG).
#[derive(Debug, Clone)]
pub struct PhotoExporter {
    /// Konfigurasi ukuran & warna.
    pub config: PhotoConfig,
    /// Renderer raster di belakang (ukuran mengikuti config, ssaa
    /// mengikuti `config.scale`).
    pub renderer: RasterRenderer,
}

impl PhotoExporter {
    pub fn new(config: PhotoConfig) -> Self {
        Self {
            renderer: RasterRenderer::with_ssaa(
                FrameSize {
                    width: config.width,
                    height: config.height,
                },
                config.scale,
            ),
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

    /// PNG dengan background eksplisit per-panggilan (menimpa config):
    /// `Some(color)` = PNG opaque yang di-fill `color`,
    /// `None` = transparan penuh (alpha 0 di area kosong).
    pub fn png_bytes_with_config(
        &self,
        vmobjects: &[VMobject],
        background: Option<Rgba>,
    ) -> Vec<u8> {
        self.renderer
            .render_pixmap_bg(vmobjects, background)
            .encode_png()
            .unwrap_or_default()
    }

    /// Render + simpan PNG dengan background eksplisit per-panggilan.
    pub fn save_png_with_config(
        &self,
        vmobjects: &[VMobject],
        background: Option<Rgba>,
        path: &std::path::Path,
    ) -> Result<(), String> {
        let pixmap = self.renderer.render_pixmap_bg(vmobjects, background);
        pixmap
            .save_png(path)
            .map_err(|e| format!("gagal simpan {}: {:?}", path.display(), e))
    }

    /// Render frame ke bytes JPEG (RGB, alpha dikomposit ke
    /// background config). `quality` 1..=100 (di-clamp).
    /// Untuk memakai kualitas dari config lihat [`PhotoExporter::jpeg_bytes_with_config`].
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

    /// JPEG dengan kualitas dari [`PhotoConfig::jpeg_quality`]
    /// (default 90, di-clamp 1..=100 saat encode).
    pub fn jpeg_bytes_with_config(&self, vmobjects: &[VMobject]) -> Result<Vec<u8>, String> {
        self.jpeg_bytes(vmobjects, self.config.jpeg_quality)
    }

    /// Render + simpan JPEG dengan kualitas dari config.
    pub fn save_jpeg_with_config(
        &self,
        vmobjects: &[VMobject],
        path: &std::path::Path,
    ) -> Result<(), String> {
        let bytes = self.jpeg_bytes_with_config(vmobjects)?;
        std::fs::write(path, bytes)
            .map_err(|e| format!("gagal simpan {}: {e}", path.display()))
    }

    // ------------------------------------------------------------------
    // APNG (animated PNG)
    // ------------------------------------------------------------------

    /// Render deretan adegan (satu `Vec<VMobject>` per frame) menjadi
    /// bytes APNG. Tiap frame dirender dengan config (background /
    /// transparansi / supersampling); delay per frame `delay_ms` (loop
    /// tak terbatas).
    pub fn apng_bytes(&self, scenes: &[Vec<VMobject>], delay_ms: u32) -> Result<Vec<u8>, String> {
        let frames: Vec<Vec<u8>> = scenes
            .iter()
            .map(|s| pixmap_to_straight_rgba(&self.render_pixmap(s, self.config.transparent)))
            .collect();
        apng_bytes(&frames, self.config.width, self.config.height, delay_ms)
    }

    /// Render + simpan APNG ke file.
    pub fn save_apng(
        &self,
        scenes: &[Vec<VMobject>],
        delay_ms: u32,
        path: &std::path::Path,
    ) -> Result<(), String> {
        let bytes = self.apng_bytes(scenes, delay_ms)?;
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
    for px in data.as_chunks::<4>().0 {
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

/// Konversi data Pixmap tiny-skia (RGBA8 **premultiplied**) ke RGBA8
/// straight-alpha — sama seperti yang dilakukan `Pixmap::encode_png`
/// sebelum masuk encoder PNG (PNG/APNG memakai straight alpha).
pub fn pixmap_to_straight_rgba(pixmap: &tiny_skia::Pixmap) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixmap.data().len());
    for p in pixmap.pixels() {
        let c = p.demultiply();
        out.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    out
}

/// Encode deretan frame menjadi bytes **APNG** (animated PNG) memakai
/// crate `png` (acTL/fcTL/fdAT). Frame adalah RGBA8 straight-alpha
/// (`len == width * height * 4` per frame, urutan major-row).
///
/// - `delay_ms`: durasi tiap frame dalam milidetik (numerator/denominator
///   = `delay_ms`/1000; numerator di-clamp ke u16).
/// - Loop animasi tak terbatas (`num_plays = 0`), blend `Source`,
///   dispose `None` (tiap frame full-size menggantikan frame sebelumnya).
pub fn apng_bytes(
    frames: &[Vec<u8>],
    width: u32,
    height: u32,
    delay_ms: u32,
) -> Result<Vec<u8>, String> {
    if frames.is_empty() {
        return Err("APNG butuh minimal 1 frame".to_string());
    }
    let expected = width as usize * height as usize * 4;
    for (i, f) in frames.iter().enumerate() {
        if f.len() != expected {
            return Err(format!(
                "frame {i} ukuran {} != {expected} (RGBA {width}x{height})",
                f.len()
            ));
        }
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .set_animated(frames.len() as u32, 0)
            .map_err(|e| format!("gagal set APNG: {e}"))?;
        encoder
            .set_frame_delay(delay_ms.min(u16::MAX as u32) as u16, 1000)
            .map_err(|e| format!("gagal set delay APNG: {e}"))?;
        encoder
            .set_blend_op(png::BlendOp::Source)
            .map_err(|e| format!("gagal set blend APNG: {e}"))?;
        encoder
            .set_dispose_op(png::DisposeOp::None)
            .map_err(|e| format!("gagal set dispose APNG: {e}"))?;
        let mut writer = encoder
            .write_header()
            .map_err(|e| format!("gagal tulis header APNG: {e}"))?;
        for f in frames {
            writer
                .write_image_data(f)
                .map_err(|e| format!("gagal tulis frame APNG: {e}"))?;
        }
        writer
            .finish()
            .map_err(|e| format!("gagal finalisasi APNG: {e}"))?;
    }
    Ok(out)
}

/// Encode + simpan APNG ke file.
pub fn save_apng(
    frames: &[Vec<u8>],
    width: u32,
    height: u32,
    delay_ms: u32,
    path: &std::path::Path,
) -> Result<(), String> {
    let bytes = apng_bytes(frames, width, height, delay_ms)?;
    std::fs::write(path, bytes).map_err(|e| format!("gagal simpan {}: {e}", path.display()))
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

    // ------------------------------------------------------------------
    // Config baru: scale (supersampling) + jpeg_quality
    // ------------------------------------------------------------------

    #[test]
    fn photo_config_extended_defaults() {
        let cfg = PhotoConfig::default();
        assert_eq!(cfg.scale, 1, "supersampling default off");
        assert_eq!(cfg.jpeg_quality, 90);
        // background_option: Option semantics — None = transparan
        assert_eq!(cfg.background_option(), Some(Rgba::BLACK));
        let tr = PhotoConfig {
            transparent: true,
            ..Default::default()
        };
        assert_eq!(tr.background_option(), None);
    }

    #[test]
    fn jpeg_quality_config_deterministic() {
        let scene = scene();
        let ex60 = PhotoExporter::new(PhotoConfig {
            width: 320,
            height: 200,
            jpeg_quality: 60,
            ..Default::default()
        });
        let ex95 = PhotoExporter::new(PhotoConfig {
            width: 320,
            height: 200,
            jpeg_quality: 95,
            ..Default::default()
        });
        let a = ex60.jpeg_bytes_with_config(&scene).expect("q60");
        let a2 = ex60.jpeg_bytes_with_config(&scene).expect("q60 ulang");
        assert_eq!(a, a2, "kualitas sama -> bytes deterministik");
        let b = ex95.jpeg_bytes_with_config(&scene).expect("q95");
        assert_ne!(a, b, "kualitas beda -> bytes beda");
        assert!(b.len() >= a.len(), "q95 ({}) >= q60 ({})", b.len(), a.len());
    }

    #[test]
    fn png_background_fill_lands_on_corner() {
        let scene = scene();
        let bg = Rgba::new(0.2, 0.4, 0.8, 1.0);
        let ex = PhotoExporter::new(PhotoConfig {
            width: 64,
            height: 48,
            background: bg,
            ..Default::default()
        });
        // Some(bg) -> pojok persis warna fill (toleransi rounding 8-bit)
        let png = ex.png_bytes_with_config(&scene, Some(bg));
        let px = tiny_skia::Pixmap::decode_png(&png).expect("decode");
        let corner = &px.data()[0..4];
        let expect = [
            (0.2 * 255.0) as u8,
            (0.4 * 255.0) as u8,
            (0.8 * 255.0) as u8,
            255,
        ];
        for c in 0..4 {
            assert!(
                (corner[c] as i32 - expect[c] as i32).abs() <= 2,
                "pojok {:?} vs {:?}",
                corner,
                expect
            );
        }
        assert_eq!(corner[3], 255, "alpha pojok opaque");
        // None -> transparan penuh di pojok
        let png_tr = ex.png_bytes_with_config(&scene, None);
        let px_tr = tiny_skia::Pixmap::decode_png(&png_tr).expect("decode");
        assert_eq!(px_tr.data()[3], 0, "pojok alpha 0 bila None");
        // dua output harus berbeda
        assert_ne!(png, png_tr);
    }

    #[test]
    fn photo_scale_supersamples_then_downsamples() {
        let scene = scene();
        let base = PhotoConfig {
            width: 160,
            height: 100,
            ..Default::default()
        };
        let ex1 = PhotoExporter::new(base);
        let ex2 = PhotoExporter::new(PhotoConfig {
            scale: 2,
            ..base
        });
        // renderer internal ikut scale (buffer supersample lebih besar)
        assert_eq!(ex2.renderer.ssaa, 2);
        let p1 = ex1.png_bytes(&scene, false);
        let p2 = ex2.png_bytes(&scene, false);
        // dimensi output tetap width x height (buffer n-kali di-downsample)
        let pm1 = tiny_skia::Pixmap::decode_png(&p1).expect("decode scale 1");
        let pm2 = tiny_skia::Pixmap::decode_png(&p2).expect("decode scale 2");
        assert_eq!((pm1.width(), pm1.height()), (160, 100));
        assert_eq!((pm2.width(), pm2.height()), (160, 100));
        // AA mengubah piksel (tepi lebih halus) tapi ukuran sama
        assert_ne!(p1, p2, "supersampling harus mengubah piksel");
        // background pojok sama (fill hitam tetap hitam setelah rata-rata)
        assert_eq!(pm2.data()[0..4], pm1.data()[0..4]);
    }

    // ------------------------------------------------------------------
    // APNG (animated PNG)
    // ------------------------------------------------------------------

    /// Frame RGBA solid opaque (straight == premultiplied karena alpha 255).
    fn solid_frame(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
        let mut v = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..w * h {
            v.extend_from_slice(&rgba);
        }
        v
    }

    #[test]
    fn apng_bytes_roundtrip_three_frames() {
        let colors: [[u8; 4]; 3] = [
            [0, 40, 255, 255],
            [70, 40, 185, 255],
            [140, 40, 115, 255],
        ];
        let frames: Vec<Vec<u8>> = colors
            .iter()
            .map(|c| solid_frame(32, 24, *c))
            .collect();
        let apng = apng_bytes(&frames, 32, 24, 100).expect("encode APNG");
        assert_eq!(&apng[..4], &[0x89, b'P', b'N', b'G'], "magic PNG");
        assert!(apng.len() > 200, "APNG terlalu kecil: {}", apng.len());

        let mut reader = png::Decoder::new(std::io::Cursor::new(&apng[..]))
            .read_info()
            .expect("read info APNG");
        let (num_frames, num_plays, w, h) = {
            let info = reader.info();
            let ac = info.animation_control.expect("acTL harus ada");
            (ac.num_frames, ac.num_plays, info.width, info.height)
        };
        assert_eq!(num_frames, 3, "jumlah frame di acTL");
        assert_eq!(num_plays, 0, "loop tak terbatas");
        assert_eq!((w, h), (32, 24));

        let mut buf = vec![0u8; reader.output_buffer_size()];
        assert_eq!(buf.len(), 32 * 24 * 4);
        for (i, color) in colors.iter().enumerate() {
            let out = reader.next_frame(&mut buf).expect("decode frame");
            assert_eq!((out.width, out.height), (32, 24));
            assert_eq!(&buf[0..4], color, "pixel(0,0) frame {i}");
            assert_eq!(&buf[buf.len() - 4..], color, "pixel terakhir frame {i}");
        }
        assert!(
            reader.next_frame(&mut buf).is_err(),
            "frame ke-4 harus habis"
        );
    }

    #[test]
    fn apng_frame_delay_metadata() {
        let frames = vec![solid_frame(8, 8, [1, 2, 3, 255]); 2];
        let apng = apng_bytes(&frames, 8, 8, 100).expect("encode");
        let mut reader = png::Decoder::new(std::io::Cursor::new(&apng[..]))
            .read_info()
            .expect("read info");
        // delay per frame = delay_ms / 1000 detik
        let fc = reader.next_frame_info().expect("fcTL");
        assert_eq!(fc.delay_num, 100);
        assert_eq!(fc.delay_den, 1000);
    }

    #[test]
    fn apng_validation_errors() {
        // kosong
        assert!(apng_bytes(&[], 8, 8, 100).is_err());
        // ukuran frame salah
        let bad = vec![vec![0u8; 8 * 8 * 4], vec![0u8; 7 * 8 * 4]];
        let err = apng_bytes(&bad, 8, 8, 100).unwrap_err();
        assert!(err.contains("frame 1"), "err: {err}");
        // delay_ms sangat besar di-clamp (tidak panic)
        let ok = vec![solid_frame(8, 8, [9, 9, 9, 255])];
        assert!(apng_bytes(&ok, 8, 8, u32::MAX).is_ok());
    }

    #[test]
    fn save_apng_file_roundtrip() {
        let frames = vec![solid_frame(16, 12, [200, 10, 10, 255]); 2];
        let path = std::env::temp_dir().join("remanim_test_photo.apng");
        let _ = std::fs::remove_file(&path);
        save_apng(&frames, 16, 12, 80, &path).expect("save APNG");
        let bytes = std::fs::read(&path).expect("baca file");
        assert_eq!(&bytes[..4], &[0x89, b'P', b'N', b'G']);
        let reader = png::Decoder::new(std::io::Cursor::new(&bytes[..]))
            .read_info()
            .expect("read info");
        assert_eq!(reader.info().animation_control.unwrap().num_frames, 2);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn exporter_apng_three_moving_frames() {
        let ex = exporter(); // 320x200, opaque hitam
        let scenes: Vec<Vec<VMobject>> = (0..3)
            .map(|i| {
                let mut v = circle(Point3D::ZERO, 2.0);
                v.fill_color = Rgba::BLUE;
                v.fill_opacity = 1.0;
                v.shift(Point3D::new(i as f32 * 0.2, 0.0, 0.0));
                vec![v]
            })
            .collect();
        let apng = ex.apng_bytes(&scenes, 50).expect("exporter APNG");
        let mut reader = png::Decoder::new(std::io::Cursor::new(&apng[..]))
            .read_info()
            .expect("read info");
        let (num_frames, w, h) = {
            let info = reader.info();
            let ac = info.animation_control.expect("acTL");
            (ac.num_frames, info.width, info.height)
        };
        assert_eq!(num_frames, 3);
        assert_eq!((w, h), (320, 200), "dimensi = config dims");
        let mut bufs = Vec::new();
        let mut buf = vec![0u8; reader.output_buffer_size()];
        for _ in 0..3 {
            reader.next_frame(&mut buf).expect("decode frame");
            bufs.push(buf.clone());
        }
        // tiap frame hasil render berbeda (lingkaran bergerak)
        assert_ne!(bufs[0], bufs[1]);
        assert_ne!(bufs[1], bufs[2]);
        // pojok = background hitam opaque
        assert_eq!(&bufs[0][0..4], &[0, 0, 0, 255]);
    }

    #[test]
    fn exporter_save_apng_file() {
        let ex = exporter();
        let scenes: Vec<Vec<VMobject>> = (0..2)
            .map(|_| scene())
            .collect();
        let path = std::env::temp_dir().join("remanim_test_photo_exporter.apng");
        let _ = std::fs::remove_file(&path);
        ex.save_apng(&scenes, 120, &path).expect("save exporter APNG");
        let bytes = std::fs::read(&path).expect("baca");
        let reader = png::Decoder::new(std::io::Cursor::new(&bytes[..]))
            .read_info()
            .expect("read info");
        assert_eq!(reader.info().animation_control.unwrap().num_frames, 2);
        let _ = std::fs::remove_file(&path);
    }
}
