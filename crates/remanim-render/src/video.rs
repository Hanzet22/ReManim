//! Video writer: deretan frame PNG -> video (MP4/GIF) via ffmpeg CLI.
//!
//! Ini jalur yang sama dengan filosofi ManimCE: renderer offline
//! menghasilkan frame, lalu ffmpeg meng-encode jadi video.
//! Tidak ada dependency Rust baru — ffmpeg dipanggil sebagai subprocess.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Format video output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoFormat {
    /// MP4 H.264 (`libx264 -pix_fmt yuv420p`) — kompatibel semua player.
    Mp4,
    /// GIF animasi (dua pass ffmpeg: `palettegen` + `paletteuse`).
    Gif,
}

/// Encoder video berbasis ffmpeg.
#[derive(Debug, Clone)]
pub struct VideoWriter {
    /// Frame per detik.
    pub fps: u32,
    /// Nama/binary ffmpeg (default "ffmpeg", bisa path absolut).
    pub ffmpeg_bin: String,
    /// CRF x264: 0 = lossless, 51 = terburuk. Default 18 (visual lossless-ish).
    pub crf: u16,
    /// Preset x264: ultrafast..veryslow. Default "medium".
    pub preset: String,
}

impl Default for VideoWriter {
    fn default() -> Self {
        Self {
            fps: 30,
            ffmpeg_bin: "ffmpeg".to_string(),
            crf: 18,
            preset: "medium".to_string(),
        }
    }
}

impl VideoWriter {
    /// Cek apakah ffmpeg tersedia di sistem.
    pub fn ffmpeg_available(&self) -> bool {
        Command::new(&self.ffmpeg_bin)
            .arg("-version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// Encode deretan frame (bytes PNG) menjadi video MP4.
    ///
    /// Frame ditulis ke direktori temporer sebagai `frame_%05d.png`,
    /// lalu di-encode dengan `libx264 -pix_fmt yuv420p` (kompatibel
    /// semua player). Direktori temp dibersihkan setelah selesai.
    ///
    /// API satu pintu: sama dengan
    /// [`encode_png_frames_format`](Self::encode_png_frames_format)
    /// dengan [`VideoFormat::Mp4`].
    pub fn encode_png_frames(
        &self,
        png_frames: &[Vec<u8>],
        out_path: &Path,
    ) -> Result<PathBuf, String> {
        self.encode_png_frames_format(VideoFormat::Mp4, png_frames, out_path)
    }

    /// Encode deretan frame (bytes PNG) sesuai format output.
    ///
    /// - [`VideoFormat::Mp4`] : H.264 via `libx264` (CRF/preset dari
    ///   field struct) — kualitas visual tinggi, lossless-ish pada CRF 18.
    /// - [`VideoFormat::Gif`] : dua pass ffmpeg — pass pertama membuat
    ///   palet global 256 warna (`-vf palettegen`) dari seluruh frame,
    ///   pass kedua menerapkannya (`paletteuse`) supaya dithering
    ///   konsisten antar frame. GIF hanya 256 warna, jadi kualitas warna
    ///   turun dibanding MP4 — cocok untuk preview/animasi web.
    ///
    /// Direktori temp dibersihkan setelah selesai.
    pub fn encode_png_frames_format(
        &self,
        format: VideoFormat,
        png_frames: &[Vec<u8>],
        out_path: &Path,
    ) -> Result<PathBuf, String> {
        if png_frames.is_empty() {
            return Err("tidak ada frame untuk di-encode".to_string());
        }
        if !self.ffmpeg_available() {
            return Err(format!(
                "ffmpeg tidak ditemukan (binary '{}'). Install ffmpeg dulu.",
                self.ffmpeg_bin
            ));
        }

        let tmp = write_frames_to_tmp(png_frames)?;
        let result = match format {
            VideoFormat::Mp4 => self.encode_mp4_in(&tmp, out_path),
            VideoFormat::Gif => self.encode_gif_in(&tmp, out_path),
        };

        // Bersihkan frame temporer apapun yang terjadi.
        let _ = std::fs::remove_dir_all(&tmp);
        result?;

        let out_abs = abs_path(out_path);
        let meta = std::fs::metadata(&out_abs)
            .map_err(|e| format!("file output tidak ada: {e}"))?;
        if meta.len() == 0 {
            return Err("file output kosong".to_string());
        }
        Ok(out_abs)
    }

    /// Jalankan ffmpeg untuk MP4 H.264 (frame sudah ada di `tmp`).
    fn encode_mp4_in(&self, tmp: &Path, out_path: &Path) -> Result<(), String> {
        let out_abs = abs_path(out_path);
        if let Some(parent) = out_abs.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let status = Command::new(&self.ffmpeg_bin)
            .args(["-y"])
            .args(["-framerate", &self.fps.to_string()])
            .args(["-i", "frame_%05d.png"])
            .args(["-c:v", "libx264"])
            .args(["-crf", &self.crf.to_string()])
            .args(["-preset", &self.preset])
            .args(["-pix_fmt", "yuv420p", "-movflags", "+faststart"])
            .arg(out_abs.to_string_lossy().as_ref())
            .current_dir(tmp)
            .output();
        ffmpeg_result(status)
    }

    /// Jalankan ffmpeg dua pass untuk GIF animasi:
    /// pass 1 `palettegen` (palet 256 warna global), pass 2 `paletteuse`.
    fn encode_gif_in(&self, tmp: &Path, out_path: &Path) -> Result<(), String> {
        let out_abs = abs_path(out_path);
        if let Some(parent) = out_abs.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // Pass 1: buat palet warna global dari seluruh frame.
        let pass1 = Command::new(&self.ffmpeg_bin)
            .args(["-y"])
            .args(["-framerate", &self.fps.to_string()])
            .args(["-i", "frame_%05d.png"])
            .args(["-vf", "palettegen"])
            .arg("palette.png")
            .current_dir(tmp)
            .output();
        ffmpeg_result(pass1)?;

        // Pass 2: terapkan palet supaya dithering konsisten antar frame.
        let pass2 = Command::new(&self.ffmpeg_bin)
            .args(["-y"])
            .args(["-framerate", &self.fps.to_string()])
            .args(["-i", "frame_%05d.png"])
            .args(["-i", "palette.png"])
            .args(["-filter_complex", "paletteuse"])
            .arg(out_abs.to_string_lossy().as_ref())
            .current_dir(tmp)
            .output();
        ffmpeg_result(pass2)
    }
}

/// Path absolut (aman walau cwd subprocess berbeda).
fn abs_path(p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|d| d.join(p))
            .unwrap_or_else(|_| p.to_path_buf())
    }
}

/// Konversi exit status ffmpeg ke `Result`.
fn ffmpeg_result(status: std::io::Result<std::process::Output>) -> Result<(), String> {
    match status {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(format!(
            "ffmpeg gagal (exit {:?}): {}",
            o.status.code(),
            String::from_utf8_lossy(&o.stderr)
        )),
        Err(e) => Err(format!("gagal menjalankan ffmpeg: {e}")),
    }
}

/// Tulis frame PNG ke direktori temporer sebagai `frame_%05d.png`.
fn write_frames_to_tmp(png_frames: &[Vec<u8>]) -> Result<PathBuf, String> {
    let tmp = std::env::temp_dir().join(format!(
        "remanim_frames_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&tmp)
        .map_err(|e| format!("gagal buat dir temporer: {e}"))?;

    for (i, png) in png_frames.iter().enumerate() {
        let p = tmp.join(format!("frame_{:05}.png", i));
        std::fs::write(&p, png).map_err(|e| format!("gagal tulis frame: {e}"))?;
    }
    Ok(tmp)
}

/// Tulis deretan frame PNG ke direktori sebagai sekuens bernomor:
/// `{prefix}_00001.png`, `{prefix}_00002.png`, dst. (1-based, 5 digit).
///
/// Berguna untuk pipeline eksternal (After Effects, Blender VSE, dll.)
/// yang membaca animasi sebagai file frame terpisah.
pub fn write_frame_sequence(frames: &[Vec<u8>], dir: &Path, prefix: &str) -> Result<(), String> {
    if frames.is_empty() {
        return Err("tidak ada frame untuk ditulis".to_string());
    }
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("gagal buat dir {}: {e}", dir.display()))?;
    for (i, frame) in frames.iter().enumerate() {
        let p = dir.join(format!("{prefix}_{:05}.png", i + 1));
        std::fs::write(&p, frame)
            .map_err(|e| format!("gagal tulis {}: {e}", p.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FrameSize, RasterRenderer};
    use remanim_core::point::Point3D;
    use remanim_core::shapes::circle;

    fn contoh_frames(n: usize) -> Vec<Vec<u8>> {
        let renderer = RasterRenderer::new(FrameSize::low());
        let c = circle(Point3D::ZERO, 2.0);
        (0..n)
            .map(|i| {
                let mut v = c.clone();
                v.shift(Point3D::new(i as f32 * 0.1, 0.0, 0.0));
                renderer.render_png_bytes(&[v])
            })
            .collect()
    }

    #[test]
    fn encode_small_video() {
        let writer = VideoWriter::default();
        if !writer.ffmpeg_available() {
            eprintln!("ffmpeg tidak tersedia, test dilewati");
            return;
        }

        let frames = contoh_frames(5);
        let out = std::env::temp_dir().join("remanim_test_video.mp4");
        let _ = std::fs::remove_file(&out);
        let saved = writer.encode_png_frames(&frames, &out).expect("encode gagal");
        assert!(saved.exists());
        let meta = std::fs::metadata(&saved).unwrap();
        assert!(meta.len() > 1000, "mp4 terlalu kecil: {} bytes", meta.len());
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn encode_gif_via_format() {
        let writer = VideoWriter::default();
        if !writer.ffmpeg_available() {
            eprintln!("ffmpeg tidak tersedia, test dilewati");
            return;
        }

        let frames = contoh_frames(4);
        let out = std::env::temp_dir().join("remanim_test_video.gif");
        let _ = std::fs::remove_file(&out);
        let saved = writer
            .encode_png_frames_format(VideoFormat::Gif, &frames, &out)
            .expect("encode gif gagal");
        assert!(saved.exists());
        let bytes = std::fs::read(&saved).unwrap();
        assert!(bytes.len() > 1000, "gif terlalu kecil: {} bytes", bytes.len());
        assert_eq!(&bytes[..4], b"GIF8", "magic GIF");
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn encode_empty_frames_err() {
        let writer = VideoWriter::default();
        let out = std::env::temp_dir().join("remanim_test_empty.mp4");
        assert!(writer.encode_png_frames(&[], &out).is_err());
    }

    #[test]
    fn write_sequence_names_and_order() {
        let dir = std::env::temp_dir().join(format!(
            "remanim_seq_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);

        let frames: Vec<Vec<u8>> = (0..3).map(|i| vec![i as u8; 16]).collect();
        write_frame_sequence(&frames, &dir, "img").expect("tulis sekuens gagal");
        for i in 1..=3 {
            let p = dir.join(format!("img_{:05}.png", i));
            assert!(p.exists(), "file {} tidak ada", p.display());
        }
        assert!(!dir.join("img_00004.png").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_sequence_empty_err() {
        let dir = std::env::temp_dir().join("remanim_seq_empty_test");
        assert!(write_frame_sequence(&[], &dir, "img").is_err());
    }
}
