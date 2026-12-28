//! Photo renderer: still image (PNG/JPEG) beresolusi preset.
//!
//! Jalur foto ala `manim --format=png`: satu frame di-render offline
//! dengan [`RasterRenderer`](crate::raster::RasterRenderer) lalu disimpan.
//! PNG mendukung background transparan (area kosong alpha 0); JPEG tidak
//! mendukung alpha, jadi selalu dirender opaque. Konversi JPEG dilakukan
//! via subprocess ffmpeg (`-q:v`) — tanpa dependency Rust baru.

use crate::quality::QualityPreset;
use crate::raster::{FrameSize, RasterRenderer, BACKGROUND};
use remanim_core::mobject::VMobject;
use std::path::Path;
use std::process::Command;

/// Opsi render foto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhotoOptions {
    /// Preset kualitas (menentukan resolusi dasar).
    /// Default [`QualityPreset::High`] (1920x1080).
    pub preset: QualityPreset,
    /// Pengali resolusi terhadap preset (1.0 = apa adanya).
    /// Nilai <= 0 atau NaN diabaikan (diperlakukan 1.0).
    pub scale: f32,
    /// Jika `true`, background tidak di-fill (alpha 0) — PNG transparan.
    /// Diabaikan untuk JPEG (formatnya tak punya alpha).
    pub transparent: bool,
}

impl Default for PhotoOptions {
    fn default() -> Self {
        Self {
            preset: QualityPreset::High,
            scale: 1.0,
            transparent: false,
        }
    }
}

impl PhotoOptions {
    /// [`FrameSize`] efektif: ukuran preset x [`scale`](Self::scale),
    /// minimal 1x1 piksel.
    pub fn frame_size(&self) -> FrameSize {
        let fs = self.preset.frame_size();
        let s = if self.scale.is_finite() && self.scale > 0.0 {
            self.scale
        } else {
            1.0
        };
        FrameSize {
            width: ((fs.width as f32 * s).round() as i64).max(1) as u32,
            height: ((fs.height as f32 * s).round() as i64).max(1) as u32,
        }
    }
}

/// Renderer foto (still image PNG/JPEG).
#[derive(Debug, Clone)]
pub struct PhotoRenderer {
    /// Opsi render (preset, scale, transparansi).
    pub opts: PhotoOptions,
    /// Nama/binary ffmpeg untuk konversi JPEG (default "ffmpeg").
    pub ffmpeg_bin: String,
}

impl Default for PhotoRenderer {
    fn default() -> Self {
        Self {
            opts: PhotoOptions::default(),
            ffmpeg_bin: "ffmpeg".to_string(),
        }
    }
}

/// Cek ketersediaan ffmpeg (helper lokal photo.rs, dipakai render_jpeg).
pub fn ffmpeg_available(bin: &str) -> bool {
    Command::new(bin)
        .arg("-version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

impl PhotoRenderer {
    /// Renderer foto dengan opsi tertentu (ffmpeg default).
    pub fn new(opts: PhotoOptions) -> Self {
        Self {
            opts,
            ffmpeg_bin: "ffmpeg".to_string(),
        }
    }

    /// Cek apakah ffmpeg tersedia (dibutuhkan untuk JPEG).
    pub fn ffmpeg_available(&self) -> bool {
        ffmpeg_available(&self.ffmpeg_bin)
    }

    /// RasterRenderer internal sesuai opsi (termasuk background transparan).
    fn renderer(&self) -> RasterRenderer {
        let mut r = RasterRenderer::new(self.opts.frame_size());
        if self.opts.transparent {
            r.background = None;
        }
        r
    }

    /// Render still foto ke file PNG (mendukung background transparan).
    pub fn render_png(&self, vmobjects: &[VMobject], path: &Path) -> Result<(), String> {
        self.renderer().save_png(vmobjects, path)
    }

    /// Render still foto langsung ke bytes PNG.
    pub fn render_png_bytes(&self, vmobjects: &[VMobject]) -> Vec<u8> {
        self.renderer().render_png_bytes(vmobjects)
    }

    /// Render still foto ke file JPEG via subprocess ffmpeg.
    ///
    /// `quality` dalam 1..=100 (makin besar makin bagus; di-clamp ke
    /// rentang valid). JPEG tidak mendukung alpha, jadi frame selalu
    /// dirender opaque (background hitam Manim) terlepas dari
    /// [`PhotoOptions::transparent`]. `path` sebaiknya berakhiran
    /// `.jpg`/`.jpeg` (ffmpeg memilih encoder dari ekstensi).
    ///
    /// Bila ffmpeg tidak tersedia -> `Err` (tidak panic).
    pub fn render_jpeg(
        &self,
        vmobjects: &[VMobject],
        path: &Path,
        quality: u8,
    ) -> Result<(), String> {
        let q = quality.clamp(1, 100);
        // -q:v ffmpeg untuk mjpeg: 2 (terbaik) .. 31 (terburuk) —
        // makin kecil makin bagus; kita petakan dari skala 1..=100.
        let qv = (2.0 + (100.0 - q as f32) * 29.0 / 99.0)
            .round()
            .clamp(2.0, 31.0) as u32;

        if !self.ffmpeg_available() {
            return Err(format!(
                "ffmpeg tidak ditemukan (binary '{}'). JPEG butuh ffmpeg.",
                self.ffmpeg_bin
            ));
        }

        let tmp = std::env::temp_dir().join(format!(
            "remanim_photo_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&tmp)
            .map_err(|e| format!("gagal buat dir temporer: {e}"))?;

        let result = (|| -> Result<(), String> {
            // Render PNG opaque dulu (JPEG tak punya channel alpha).
            let mut r = self.renderer();
            r.background = Some(BACKGROUND);
            let png = r.render_png_bytes(vmobjects);
            std::fs::write(tmp.join("input.png"), &png)
                .map_err(|e| format!("gagal tulis PNG sementara: {e}"))?;

            let out_abs = if path.is_absolute() {
                path.to_path_buf()
            } else {
                std::env::current_dir()
                    .map(|d| d.join(path))
                    .unwrap_or_else(|_| path.to_path_buf())
            };
            if let Some(parent) = out_abs.parent() {
                let _ = std::fs::create_dir_all(parent);
            }

            let status = Command::new(&self.ffmpeg_bin)
                .args(["-y"])
                .args(["-i", "input.png"])
                .args(["-q:v", &qv.to_string()])
                .arg(out_abs.to_string_lossy().as_ref())
                .current_dir(&tmp)
                .output();

            match status {
                Ok(o) if o.status.success() => Ok(()),
                Ok(o) => Err(format!(
                    "ffmpeg gagal (exit {:?}): {}",
                    o.status.code(),
                    String::from_utf8_lossy(&o.stderr)
                )),
                Err(e) => Err(format!("gagal menjalankan ffmpeg: {e}")),
            }?;

            let meta = std::fs::metadata(&out_abs)
                .map_err(|e| format!("file output tidak ada: {e}"))?;
            if meta.len() == 0 {
                return Err("file output JPEG kosong".to_string());
            }
            Ok(())
        })();

        // Bersihkan file sementara apapun yang terjadi.
        let _ = std::fs::remove_dir_all(&tmp);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use remanim_core::point::Point3D;
    use remanim_core::shapes::circle;

    /// Parse dimensi dari header PNG (lebar di offset 16..24, big-endian).
    fn png_dims(png: &[u8]) -> (u32, u32) {
        assert!(png.len() > 26, "PNG terlalu pendek");
        let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
        let h = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
        (w, h)
    }

    #[test]
    fn photo_png_ukuran_preset_dan_scale() {
        let pr = PhotoRenderer::new(PhotoOptions {
            preset: QualityPreset::Low,
            scale: 2.0,
            transparent: false,
        });
        let png = pr.render_png_bytes(&[]);
        assert_eq!(png_dims(&png), (1708, 960), "854x480 x skala 2");
        assert_eq!(png[25], 6, "IHDR color type harus RGBA (6)");
    }

    #[test]
    fn photo_options_frame_size() {
        assert_eq!(PhotoOptions::default().frame_size(), FrameSize::hd());
        let half = PhotoOptions {
            preset: QualityPreset::Ultra,
            scale: 0.5,
            ..Default::default()
        };
        assert_eq!(
            half.frame_size(),
            FrameSize {
                width: 1920,
                height: 1080
            }
        );
        // Scale invalid diabaikan (diperlakukan 1.0).
        let bad = PhotoOptions {
            scale: 0.0,
            ..Default::default()
        };
        assert_eq!(bad.frame_size(), FrameSize::hd());
    }

    #[test]
    fn photo_transparent_png() {
        let pr = PhotoRenderer::new(PhotoOptions {
            preset: QualityPreset::Low,
            scale: 1.0,
            transparent: true,
        });
        let png = pr.render_png_bytes(&[]);
        assert_eq!(png_dims(&png), (854, 480));
        assert_eq!(png[25], 6, "PNG transparan tetap color type RGBA");
        // Alpha benar-benar 0 di area kosong (cek buffer mentah render).
        let data = pr.renderer().render_frame(&[]);
        assert_eq!(data[3], 0, "alpha pojok harus 0 saat transparent");
    }

    #[test]
    fn photo_render_png_file() {
        let pr = PhotoRenderer::default();
        let path = std::env::temp_dir().join("remanim_photo_test.png");
        let _ = std::fs::remove_file(&path);
        pr.render_png(&[circle(Point3D::ZERO, 2.0)], &path)
            .expect("render png gagal");
        let meta = std::fs::metadata(&path).unwrap();
        assert!(meta.len() > 1000, "png terlalu kecil: {}", meta.len());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn photo_jpeg_via_ffmpeg() {
        let pr = PhotoRenderer::default();
        if !pr.ffmpeg_available() {
            eprintln!("ffmpeg tidak tersedia, test JPEG dilewati");
            return;
        }
        let path = std::env::temp_dir().join("remanim_photo_test.jpg");
        let _ = std::fs::remove_file(&path);
        pr.render_jpeg(&[circle(Point3D::ZERO, 2.0)], &path, 85)
            .expect("render jpeg gagal");
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.len() > 1000, "jpeg terlalu kecil: {} bytes", bytes.len());
        assert_eq!(&bytes[..3], &[0xFF, 0xD8, 0xFF], "magic JPEG");
        let _ = std::fs::remove_file(&path);
    }
}
