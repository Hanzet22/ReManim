//! Video writer: deretan frame PNG -> MP4 (H.264) via ffmpeg CLI.
//!
//! Ini jalur yang sama dengan filosofi ManimCE: renderer offline
//! menghasilkan frame, lalu ffmpeg meng-encode jadi video.
//! Tidak ada dependency Rust baru — ffmpeg dipanggil sebagai subprocess.

use std::path::{Path, PathBuf};
use std::process::Command;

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
    pub fn encode_png_frames(
        &self,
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

        // Path output absolut supaya aman walau cwd ffmpeg = dir temp.
        let out_abs = if out_path.is_absolute() {
            out_path.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|d| d.join(out_path))
                .unwrap_or_else(|_| out_path.to_path_buf())
        };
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
            .current_dir(&tmp)
            .output();

        let result = match status {
            Ok(o) if o.status.success() => Ok(()),
            Ok(o) => Err(format!(
                "ffmpeg gagal (exit {:?}): {}",
                o.status.code(),
                String::from_utf8_lossy(&o.stderr)
            )),
            Err(e) => Err(format!("gagal menjalankan ffmpeg: {e}")),
        };

        // Bersihkan frame temporer apapun yang terjadi.
        let _ = std::fs::remove_dir_all(&tmp);
        result?;

        let meta = std::fs::metadata(&out_abs)
            .map_err(|e| format!("file output tidak ada: {e}"))?;
        if meta.len() == 0 {
            return Err("file output MP4 kosong".to_string());
        }
        Ok(out_abs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FrameSize, RasterRenderer};
    use remanim_core::point::Point3D;
    use remanim_core::shapes::circle;

    #[test]
    fn encode_small_video() {
        let writer = VideoWriter::default();
        if !writer.ffmpeg_available() {
            eprintln!("ffmpeg tidak tersedia, test dilewati");
            return;
        }

        let renderer = RasterRenderer::new(FrameSize::low());
        let c = circle(Point3D::ZERO, 2.0);
        let frames: Vec<Vec<u8>> = (0..5)
            .map(|i| {
                let mut v = c.clone();
                v.shift(Point3D::new(i as f32 * 0.1, 0.0, 0.0));
                renderer.render_png_bytes(&[v])
            })
            .collect();

        let out = std::env::temp_dir().join("remanim_test_video.mp4");
        let _ = std::fs::remove_file(&out);
        let saved = writer.encode_png_frames(&frames, &out).expect("encode gagal");
        assert!(saved.exists());
        let meta = std::fs::metadata(&saved).unwrap();
        assert!(meta.len() > 1000, "mp4 terlalu kecil: {} bytes", meta.len());
        let _ = std::fs::remove_file(&out);
    }
}
