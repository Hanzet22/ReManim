//! Video writer: deretan frame PNG -> MP4 (H.264) / WebM (VP9) / GIF
//! (dua pass palette) via ffmpeg CLI, atau PNG sequence tanpa ffmpeg.
//!
//! Ini jalur yang sama dengan filosofi ManimCE: renderer offline
//! menghasilkan frame, lalu encoder eksternal meng-generate video.
//! API lama [`VideoWriter::encode_png_frames`] tetap utuh; API baru
//! ([`RenderConfig`], [`Container`], [`Quality`], callback progres,
//! PNG sequence) ditambahkan di atasnya.

use std::path::{Path, PathBuf};
use std::process::Command;

// ---------------------------------------------------------------------------
// Konfigurasi render — Quality / Container / RenderConfig
// ---------------------------------------------------------------------------

/// Profil kualitas encode — pemetaan CRF (lower = better).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    /// CRF 28 — draft cepat (padanan `-ql`).
    Low,
    /// CRF 23 — sedang.
    Medium,
    /// CRF 18 — visual lossless-ish (padanan `-qh`).
    High,
    /// CRF 12 — arsip hampir lossless (padanan `-qk`).
    Ultra,
}

impl Quality {
    /// Nilai CRF untuk H.264/VP9: Low 28, Medium 23, High 18, Ultra 12.
    pub fn crf(self) -> u16 {
        match self {
            Quality::Low => 28,
            Quality::Medium => 23,
            Quality::High => 18,
            Quality::Ultra => 12,
        }
    }

    /// Label pendek untuk log/CLI.
    pub fn label(self) -> &'static str {
        match self {
            Quality::Low => "low",
            Quality::Medium => "medium",
            Quality::High => "high",
            Quality::Ultra => "ultra",
        }
    }

    /// Preset encoder x264 sesuai profil kualitas (trade-off
    /// cepat vs kompresi): Low -> `veryfast` (draft), Medium & High ->
    /// `medium` (seimbang), Ultra -> `slow` (kompresi terbaik).
    /// Bisa ditimpa lewat [`VideoWriter::preset`].
    pub fn preset(self) -> &'static str {
        match self {
            Quality::Low => "veryfast",
            Quality::Medium => "medium",
            Quality::High => "medium",
            Quality::Ultra => "slow",
        }
    }
}

impl Default for Quality {
    fn default() -> Self {
        Quality::High
    }
}

/// Container output video.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Container {
    /// MP4 / H.264 (libx264, pix_fmt yuv420p + faststart) — default.
    Mp4,
    /// WebM / VP9 (libvpx-vp9, mode CRF `-b:v 0`).
    WebM,
    /// GIF animasi — dua pass ffmpeg: palettegen + paletteuse.
    Gif,
    /// PNG sequence: tulis `frame_%05d.png` ke direktori **tanpa
    /// ffmpeg** (selalu tersedia, walau ffmpeg tidak terinstall).
    PngSeq,
}

impl Container {
    /// Ekstensi file output; untuk [`Container::PngSeq`] output adalah
    /// direktori berisi frame `.png`.
    pub fn extension(self) -> &'static str {
        match self {
            Container::Mp4 => "mp4",
            Container::WebM => "webm",
            Container::Gif => "gif",
            Container::PngSeq => "png",
        }
    }

    /// Butuh binary ffmpeg? (PngSeq tidak.)
    pub fn needs_ffmpeg(self) -> bool {
        !matches!(self, Container::PngSeq)
    }
}

/// Petakan ekstensi file output -> [`Container`] (case-insensitive):
/// `mp4` -> Mp4, `webm` -> WebM, `gif` -> Gif, `png` -> PngSeq
/// (jalur video). Ekstensi lain / tanpa ekstensi -> default Mp4.
pub fn container_from_path(path: &Path) -> Container {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("mp4") => Container::Mp4,
        Some("webm") => Container::WebM,
        Some("gif") => Container::Gif,
        Some("png") => Container::PngSeq,
        _ => Container::Mp4,
    }
}

impl Default for Container {
    fn default() -> Self {
        Container::Mp4
    }
}

/// Konfigurasi render video penuh — masukan [`VideoWriter::with_config`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderConfig {
    /// Lebar frame (pixel).
    pub width: u32,
    /// Tinggi frame (pixel).
    pub height: u32,
    /// Frame per detik.
    pub fps: u32,
    /// Profil kualitas (CRF + preset).
    pub quality: Quality,
    /// Container output.
    pub container: Container,
    /// Ukuran GOP / interval keyframe (`-g`). `0` = biarkan default
    /// encoder. Default 250 (10 detik @ 30fps — default x264).
    pub gop_size: u32,
}

impl Default for RenderConfig {
    /// 1920x1080 @ 30fps, High (CRF 18, preset medium), MP4, GOP 250 —
    /// padanan `-qh`.
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            fps: 30,
            quality: Quality::High,
            container: Container::Mp4,
            gop_size: 250,
        }
    }
}

// ---------------------------------------------------------------------------
// probe_ffmpeg
// ---------------------------------------------------------------------------

/// Versi ffmpeg di sistem (mis. `"7.1.6-0+deb13u1"`), `None` bila
/// binary tidak ada / tidak bisa dijalankan.
pub fn probe_ffmpeg() -> Option<String> {
    let out = Command::new("ffmpeg").arg("-version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let first = stdout.lines().next()?;
    // format: "ffmpeg version 7.1.6-0+deb13u1 Copyright (c) ..."
    let version = first
        .strip_prefix("ffmpeg version ")
        .unwrap_or(first)
        .trim()
        .to_string();
    if version.is_empty() {
        None
    } else {
        Some(version)
    }
}

// ---------------------------------------------------------------------------
// VideoWriter
// ---------------------------------------------------------------------------

/// Encoder video berbasis ffmpeg (atau PNG sequence tanpa ffmpeg).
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
    /// Konfigurasi render lengkap (baru) — dipakai
    /// [`VideoWriter::encode_with_callback`] untuk memilih container
    /// dan resolusi. API lama tidak membaca field ini.
    pub config: RenderConfig,
}

impl Default for VideoWriter {
    fn default() -> Self {
        Self {
            fps: 30,
            ffmpeg_bin: "ffmpeg".to_string(),
            crf: 18,
            preset: "medium".to_string(),
            config: RenderConfig::default(),
        }
    }
}

/// Callback progres per frame (indeks 0-based). Return `false` untuk
/// **membatalkan** render.
pub type FrameCallback = Box<dyn FnMut(u32) -> bool>;

impl VideoWriter {
    /// Buat writer dari [`RenderConfig`] — fps, CRF, dan preset diambil
    /// dari config (quality), field lain default.
    pub fn with_config(config: RenderConfig) -> Self {
        Self {
            fps: config.fps,
            crf: config.quality.crf(),
            preset: config.quality.preset().to_string(),
            config,
            ..Default::default()
        }
    }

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
        self.encode_ffmpeg(png_frames, out_path, &self.mp4_args(), None)
    }

    /// Encode sesuai `self.config.container` dengan callback progres.
    /// Callback dipanggil setelah setiap frame ditulis (indeks
    /// 0-based); return `false` membatalkan render (resource temp
    /// dibersihkan untuk jalur ffmpeg; PNG sequence meninggalkan
    /// frame yang sudah ditulis).
    pub fn encode_with_callback(
        &self,
        png_frames: &[Vec<u8>],
        out_path: &Path,
        frame_callback: Option<FrameCallback>,
    ) -> Result<PathBuf, String> {
        match self.config.container {
            Container::PngSeq => self.encode_png_sequence(png_frames, out_path, frame_callback),
            Container::Mp4 => self.encode_ffmpeg(png_frames, out_path, &self.mp4_args(), frame_callback),
            Container::WebM => self.encode_ffmpeg(png_frames, out_path, &self.vp9_args(), frame_callback),
            Container::Gif => self.encode_gif(png_frames, out_path, frame_callback),
        }
    }

    /// Argumen encoder H.264/libx264. fps output dikontrol di sisi input
    /// (`-framerate` pada demuxer image2) sehingga tidak perlu `-vf fps=`
    /// — semua container menerima fps yang sama tanpa mismatch.
    fn mp4_args(&self) -> Vec<String> {
        let mut args = vec![
            "-c:v".into(),
            "libx264".into(),
            "-crf".into(),
            self.crf.to_string(),
            "-preset".into(),
            self.preset.clone(),
            "-pix_fmt".into(),
            "yuv420p".into(),
        ];
        if self.config.gop_size > 0 {
            args.extend(["-g".into(), self.config.gop_size.to_string()]);
        }
        args.extend(["-movflags".into(), "+faststart".into()]);
        args
    }

    /// Argumen encoder VP9/libvpx-vp9 untuk WebM (mode CRF butuh `-b:v 0`).
    fn vp9_args(&self) -> Vec<String> {
        let mut args = vec![
            "-c:v".into(),
            "libvpx-vp9".into(),
            "-crf".into(),
            self.crf.to_string(),
            // VP9 mode CRF butuh bitrate 0 (constrained quality off)
            "-b:v".into(),
            "0".into(),
            "-pix_fmt".into(),
            "yuv420p".into(),
        ];
        if self.config.gop_size > 0 {
            args.extend(["-g".into(), self.config.gop_size.to_string()]);
        }
        args
    }

    /// Jalur PNG sequence — **tanpa ffmpeg**: tulis
    /// `out_path/frame_%05d.png` langsung. Callback progres per frame;
    /// `false` = berhenti (frame yang sudah ditulis dibiarkan di dir).
    pub fn encode_png_sequence(
        &self,
        png_frames: &[Vec<u8>],
        out_dir: &Path,
        frame_callback: Option<FrameCallback>,
    ) -> Result<PathBuf, String> {
        if png_frames.is_empty() {
            return Err("tidak ada frame untuk di-encode".to_string());
        }
        std::fs::create_dir_all(out_dir)
            .map_err(|e| format!("gagal buat direktori {}: {e}", out_dir.display()))?;
        let mut callback = frame_callback;
        for (i, png) in png_frames.iter().enumerate() {
            // callback dipanggil SEBELUM frame ditulis: return false =
            // batalkan, frame ke-i tidak ditulis
            if let Some(cb) = callback.as_mut() {
                if !cb(i as u32) {
                    return Err(format!("render dibatalkan pada frame {}", i));
                }
            }
            let p = out_dir.join(format!("frame_{:05}.png", i));
            std::fs::write(&p, png).map_err(|e| format!("gagal tulis frame {}: {e}", i))?;
        }
        Ok(out_dir.to_path_buf())
    }

    /// Encode via ffmpeg: tulis frame ke dir temporer, jalankan ffmpeg
    /// dengan argumen codec ekstra, bersihkan temp.
    fn encode_ffmpeg(
        &self,
        png_frames: &[Vec<u8>],
        out_path: &Path,
        codec_args: &[String],
        mut frame_callback: Option<FrameCallback>,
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

        let result = (|| -> Result<PathBuf, String> {
            for (i, png) in png_frames.iter().enumerate() {
                // callback SEBELUM tulis: false = batalkan frame ke-i
                if let Some(cb) = frame_callback.as_mut() {
                    if !cb(i as u32) {
                        return Err(format!("render dibatalkan pada frame {}", i));
                    }
                }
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

            let fps = self.fps.to_string();
            let status = Command::new(&self.ffmpeg_bin)
                .args(["-y"])
                .args(["-framerate", &fps])
                .args(["-i", "frame_%05d.png"])
                .args(codec_args)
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
                return Err("file output kosong".to_string());
            }
            Ok(out_abs)
        })();

        // Bersihkan frame temporer apapun yang terjadi.
        let _ = std::fs::remove_dir_all(&tmp);
        result
    }

    /// GIF dua pass ffmpeg: pass 1 `palettegen`, pass 2 `paletteuse`
    /// (palet per-video -> kualitas GIF jauh lebih baik dari dithering
    /// default).
    fn encode_gif(
        &self,
        png_frames: &[Vec<u8>],
        out_path: &Path,
        mut frame_callback: Option<FrameCallback>,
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
            "remanim_gif_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&tmp)
            .map_err(|e| format!("gagal buat dir temporer: {e}"))?;

        let result = (|| -> Result<PathBuf, String> {
            for (i, png) in png_frames.iter().enumerate() {
                // callback SEBELUM tulis: false = batalkan frame ke-i
                if let Some(cb) = frame_callback.as_mut() {
                    if !cb(i as u32) {
                        return Err(format!("render dibatalkan pada frame {}", i));
                    }
                }
                let p = tmp.join(format!("frame_{:05}.png", i));
                std::fs::write(&p, png).map_err(|e| format!("gagal tulis frame: {e}"))?;
            }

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
            let out_str = out_abs.to_string_lossy().to_string();
            let fps = self.fps.to_string();

            // pass 1: buat palet global dari seluruh frame
            let p1 = Command::new(&self.ffmpeg_bin)
                .args(["-y"])
                .args(["-framerate", &fps])
                .args(["-i", "frame_%05d.png"])
                .args(["-vf", &format!("fps={fps},palettegen")])
                .arg("palette.png")
                .current_dir(&tmp)
                .output();
            match p1 {
                Ok(o) if o.status.success() => {}
                Ok(o) => {
                    return Err(format!(
                        "ffmpeg palettegen gagal (exit {:?}): {}",
                        o.status.code(),
                        String::from_utf8_lossy(&o.stderr)
                    ))
                }
                Err(e) => return Err(format!("gagal menjalankan ffmpeg: {e}")),
            }

            // pass 2: terapkan palet (paletteuse)
            let p2 = Command::new(&self.ffmpeg_bin)
                .args(["-y"])
                .args(["-framerate", &fps])
                .args(["-i", "frame_%05d.png"])
                .args(["-i", "palette.png"])
                .args(["-filter_complex", "[0:v][1:v]paletteuse"])
                .arg(&out_str)
                .current_dir(&tmp)
                .output();
            match p2 {
                Ok(o) if o.status.success() => {}
                Ok(o) => {
                    return Err(format!(
                        "ffmpeg paletteuse gagal (exit {:?}): {}",
                        o.status.code(),
                        String::from_utf8_lossy(&o.stderr)
                    ))
                }
                Err(e) => return Err(format!("gagal menjalankan ffmpeg: {e}")),
            }

            let meta = std::fs::metadata(&out_abs)
                .map_err(|e| format!("file output tidak ada: {e}"))?;
            if meta.len() == 0 {
                return Err("file output GIF kosong".to_string());
            }
            Ok(out_abs)
        })();

        let _ = std::fs::remove_dir_all(&tmp);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FrameSize, RasterRenderer};
    use remanim_core::point::Point3D;
    use remanim_core::shapes::circle;

    /// 5 frame lingkaran bergerak — fixture test.
    fn frames() -> Vec<Vec<u8>> {
        let renderer = RasterRenderer::new(FrameSize {
            width: 320,
            height: 180,
        });
        let c = circle(Point3D::ZERO, 2.0);
        (0..5)
            .map(|i| {
                let mut v = c.clone();
                v.shift(Point3D::new(i as f32 * 0.1, 0.0, 0.0));
                renderer.render_png_bytes(&[v])
            })
            .collect()
    }

    #[test]
    fn render_config_default_and_quality_crf() {
        let cfg = RenderConfig::default();
        assert_eq!(cfg.width, 1920);
        assert_eq!(cfg.height, 1080);
        assert_eq!(cfg.fps, 30);
        assert_eq!(cfg.quality, Quality::High);
        assert_eq!(cfg.container, Container::Mp4);
        // pemetaan CRF 28/23/18/12
        assert_eq!(Quality::Low.crf(), 28);
        assert_eq!(Quality::Medium.crf(), 23);
        assert_eq!(Quality::High.crf(), 18);
        assert_eq!(Quality::Ultra.crf(), 12);
        assert_eq!(Quality::Low.label(), "low");
    }

    #[test]
    fn container_extension_and_needs_ffmpeg() {
        assert_eq!(Container::Mp4.extension(), "mp4");
        assert_eq!(Container::WebM.extension(), "webm");
        assert_eq!(Container::Gif.extension(), "gif");
        assert_eq!(Container::PngSeq.extension(), "png");
        assert!(!Container::PngSeq.needs_ffmpeg());
        assert!(Container::WebM.needs_ffmpeg());
    }

    #[test]
    fn with_config_maps_fps_and_crf() {
        let w = VideoWriter::with_config(RenderConfig {
            fps: 15,
            quality: Quality::Low,
            container: Container::WebM,
            ..Default::default()
        });
        assert_eq!(w.fps, 15);
        assert_eq!(w.crf, 28);
        assert_eq!(w.config.container, Container::WebM);
        // API lama masih bisa dipakai seperti sebelumnya
        let old = VideoWriter {
            fps: 60,
            ..Default::default()
        };
        assert_eq!(old.fps, 60);
        assert_eq!(old.crf, 18);
    }

    #[test]
    fn quality_preset_mapping() {
        assert_eq!(Quality::Low.preset(), "veryfast");
        assert_eq!(Quality::Medium.preset(), "medium");
        assert_eq!(Quality::High.preset(), "medium");
        assert_eq!(Quality::Ultra.preset(), "slow");
        // with_config mengambil preset dari quality
        let w = VideoWriter::with_config(RenderConfig {
            quality: Quality::Ultra,
            ..Default::default()
        });
        assert_eq!(w.preset, "slow");
        // preset masih bisa ditimpa manual setelah with_config
        let mut w2 = VideoWriter::with_config(RenderConfig::default());
        w2.preset = "ultrafast".to_string();
        assert_eq!(w2.preset, "ultrafast");
    }

    #[test]
    fn gop_size_plumbed_into_codec_args() {
        // default GOP 250 (default x264)
        assert_eq!(RenderConfig::default().gop_size, 250);
        let w = VideoWriter::with_config(RenderConfig {
            container: Container::Mp4,
            ..Default::default()
        });
        let args = w.mp4_args();
        let gi = args.iter().position(|a| a == "-g").expect("-g ada di args MP4");
        assert_eq!(args[gi + 1], "250");
        // WebM VP9 juga menerima -g
        let wv = VideoWriter::with_config(RenderConfig {
            container: Container::WebM,
            gop_size: 125,
            ..Default::default()
        });
        let va = wv.vp9_args();
        let vi = va.iter().position(|a| a == "-g").expect("-g ada di args VP9");
        assert_eq!(va[vi + 1], "125");
        // gop 0 = biarkan default encoder -> tanpa -g
        let w0 = VideoWriter::with_config(RenderConfig {
            container: Container::Mp4,
            gop_size: 0,
            ..Default::default()
        });
        assert!(!w0.mp4_args().iter().any(|a| a == "-g"));
        assert!(!w0.vp9_args().iter().any(|a| a == "-g"));
        // preset & pix_fmt tetap di args MP4
        assert!(args.contains(&"yuv420p".to_string()));
        assert!(args.windows(2).any(|p| p[0] == "-preset" && p[1] == "medium"));
    }

    #[test]
    fn container_from_path_maps_extensions() {
        assert_eq!(container_from_path(Path::new("out.mp4")), Container::Mp4);
        assert_eq!(container_from_path(Path::new("out.webm")), Container::WebM);
        assert_eq!(container_from_path(Path::new("out.gif")), Container::Gif);
        assert_eq!(container_from_path(Path::new("frames.png")), Container::PngSeq);
        // case-insensitive
        assert_eq!(container_from_path(Path::new("MOVIE.MP4")), Container::Mp4);
        assert_eq!(container_from_path(Path::new("anim.GIF")), Container::Gif);
        // ekstensi tak dikenal / tanpa ekstensi -> default Mp4
        assert_eq!(container_from_path(Path::new("out.avi")), Container::Mp4);
        assert_eq!(container_from_path(Path::new("out.mkv")), Container::Mp4);
        assert_eq!(container_from_path(Path::new("noext")), Container::Mp4);
        assert_eq!(container_from_path(Path::new("dir.d/out")), Container::Mp4);
        // ekstensi dan container saling cocok
        for c in [Container::Mp4, Container::WebM, Container::Gif] {
            let name = format!("x.{}", c.extension());
            assert_eq!(container_from_path(Path::new(&name)), c);
        }
    }

    #[test]
    fn probe_ffmpeg_does_not_panic() {
        // di sandbox ini ffmpeg ada -> Some("7.1.6-..."); di sistem
        // tanpa ffmpeg -> None. Keduanya valid, tidak boleh panic.
        let v = probe_ffmpeg();
        match v {
            Some(ver) => assert!(!ver.is_empty()),
            None => {}
        }
    }

    #[test]
    fn pngseq_encode_without_ffmpeg() {
        // PngSeq harus jalan walau ffmpeg tidak ada — kita simulasikan
        // dengan binary yang pasti tidak ada.
        let mut w = VideoWriter::with_config(RenderConfig {
            width: 320,
            height: 180,
            fps: 5,
            quality: Quality::Medium,
            container: Container::PngSeq,
            ..Default::default()
        });
        w.ffmpeg_bin = "ffmpeg-pasti-tidak-ada-xyz".to_string();
        let out = std::env::temp_dir().join(format!(
            "remanim_pngseq_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&out);
        let saved = w
            .encode_with_callback(&frames(), &out, None)
            .expect("PngSeq harus sukses tanpa ffmpeg");
        assert_eq!(saved, out);
        for i in 0..5 {
            let p = out.join(format!("frame_{:05}.png", i));
            let bytes = std::fs::read(&p).unwrap_or_default();
            assert_eq!(
                &bytes[..4.min(bytes.len())],
                &[0x89, b'P', b'N', b'G'],
                "frame {i} harus PNG"
            );
        }
        assert!(!out.join("frame_00005.png").exists());
        let _ = std::fs::remove_dir_all(&out);
    }

    #[test]
    fn pngseq_callback_cancel_stops() {
        let w = VideoWriter::with_config(RenderConfig {
            container: Container::PngSeq,
            ..Default::default()
        });
        let out = std::env::temp_dir().join(format!(
            "remanim_pngseq_cancel_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&out);
        // lanjut sampai frame ke-2, lalu batalkan
        let cb: FrameCallback = Box::new(|i: u32| i < 2);
        let result = w.encode_with_callback(&frames(), &out, Some(cb));
        assert!(result.is_err(), "harus dibatalkan");
        assert!(
            result.err().unwrap().contains("dibatalkan pada frame 2"),
            "pesan cancel"
        );
        // frame 0 & 1 sudah tertulis, frame 2 tidak
        assert!(out.join("frame_00000.png").exists());
        assert!(out.join("frame_00001.png").exists());
        assert!(!out.join("frame_00002.png").exists());
        let _ = std::fs::remove_dir_all(&out);
    }

    #[test]
    fn encode_empty_frames_error() {
        let w = VideoWriter::with_config(RenderConfig {
            container: Container::PngSeq,
            ..Default::default()
        });
        let out = std::env::temp_dir().join(format!("remanim_empty_{}", std::process::id()));
        assert!(w.encode_with_callback(&[], &out, None).is_err());
        let w2 = VideoWriter::default();
        assert!(w2.encode_png_frames(&[], &out).is_err());
        let _ = std::fs::remove_dir_all(&out);
    }

    #[test]
    fn missing_ffmpeg_fails_gracefully() {
        // jalur ffmpeg dengan binary palsu -> error jelas, bukan panic
        let mut w = VideoWriter::with_config(RenderConfig {
            container: Container::Mp4,
            ..Default::default()
        });
        w.ffmpeg_bin = "ffmpeg-pasti-tidak-ada-xyz".to_string();
        let out = std::env::temp_dir().join(format!("remanim_noffmpeg_{}.mp4", std::process::id()));
        let err = w.encode_with_callback(&frames(), &out, None).unwrap_err();
        assert!(err.contains("ffmpeg tidak ditemukan"), "err: {err}");
    }

    #[test]
    fn callback_runs_for_every_frame_pngseq() {
        let w = VideoWriter::with_config(RenderConfig {
            container: Container::PngSeq,
            ..Default::default()
        });
        let out = std::env::temp_dir().join(format!(
            "remanim_pngseq_cb_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&out);
        let mut count = 0u32;
        let cb: FrameCallback = Box::new(move |i: u32| {
            assert_eq!(i, count, "indeks callback harus urut 0..n");
            count += 1;
            true
        });
        w.encode_with_callback(&frames(), &out, Some(cb))
            .expect("harus sukses");
        let _ = std::fs::remove_dir_all(&out);
    }

    // ------------------------------------------------------------------
    // Test berikut butuh ffmpeg — auto-skip bila tidak ada.
    // ------------------------------------------------------------------

    #[test]
    fn encode_mp4_with_config() {
        if probe_ffmpeg().is_none() {
            eprintln!("ffmpeg tidak tersedia, test dilewati");
            return;
        }
        let w = VideoWriter::with_config(RenderConfig {
            width: 320,
            height: 180,
            fps: 10,
            quality: Quality::Ultra,
            container: Container::Mp4,
            ..Default::default()
        });
        let out = std::env::temp_dir().join(format!("remanim_test_cfg_{}.mp4", std::process::id()));
        let _ = std::fs::remove_file(&out);
        let saved = w
            .encode_with_callback(&frames(), &out, None)
            .expect("encode MP4 gagal");
        assert!(saved.exists());
        assert!(std::fs::metadata(&saved).unwrap().len() > 1000);
        // magic ftyp MP4
        let bytes = std::fs::read(&saved).unwrap();
        assert_eq!(&bytes[4..8], b"ftyp", "harus container MP4");
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn encode_mp4_with_gop_size() {
        if probe_ffmpeg().is_none() {
            eprintln!("ffmpeg tidak tersedia, test dilewati");
            return;
        }
        let w = VideoWriter::with_config(RenderConfig {
            width: 320,
            height: 180,
            fps: 10,
            quality: Quality::High,
            container: Container::Mp4,
            gop_size: 5,
        });
        let out = std::env::temp_dir().join(format!("remanim_test_gop_{}.mp4", std::process::id()));
        let _ = std::fs::remove_file(&out);
        let saved = w
            .encode_with_callback(&frames(), &out, None)
            .expect("encode MP4 dengan GOP gagal");
        let bytes = std::fs::read(&saved).unwrap();
        assert_eq!(&bytes[4..8], b"ftyp", "harus container MP4");
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn encode_mp4_callback_progress() {
        if probe_ffmpeg().is_none() {
            eprintln!("ffmpeg tidak tersedia, test dilewati");
            return;
        }
        let w = VideoWriter::with_config(RenderConfig::default());
        let out = std::env::temp_dir().join(format!("remanim_test_cb_{}.mp4", std::process::id()));
        let _ = std::fs::remove_file(&out);
        let max_seen = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let seen = max_seen.clone();
        let cb: FrameCallback = Box::new(move |i: u32| {
            seen.set(seen.get().max(i));
            true
        });
        w.encode_with_callback(&frames(), &out, Some(cb))
            .expect("encode gagal");
        assert_eq!(max_seen.get(), 4, "callback harus dipanggil sampai frame 4");
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn encode_webm_vp9() {
        if probe_ffmpeg().is_none() {
            eprintln!("ffmpeg tidak tersedia, test dilewati");
            return;
        }
        let w = VideoWriter::with_config(RenderConfig {
            width: 320,
            height: 180,
            fps: 10,
            quality: Quality::Medium,
            container: Container::WebM,
            ..Default::default()
        });
        let out = std::env::temp_dir().join(format!("remanim_test_{}.webm", std::process::id()));
        let _ = std::fs::remove_file(&out);
        let saved = w
            .encode_with_callback(&frames(), &out, None)
            .expect("encode WebM gagal");
        let bytes = std::fs::read(&saved).unwrap();
        // EBML magic WebM/MKV
        assert_eq!(&bytes[..4], &[0x1A, 0x45, 0xDF, 0xA3], "harus EBML/WebM");
        assert!(bytes.len() > 500, "webm terlalu kecil: {}", bytes.len());
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn encode_gif_two_pass() {
        if probe_ffmpeg().is_none() {
            eprintln!("ffmpeg tidak tersedia, test dilewati");
            return;
        }
        let w = VideoWriter::with_config(RenderConfig {
            width: 320,
            height: 180,
            fps: 5,
            quality: Quality::High,
            container: Container::Gif,
            ..Default::default()
        });
        let out = std::env::temp_dir().join(format!("remanim_test_{}.gif", std::process::id()));
        let _ = std::fs::remove_file(&out);
        let saved = w
            .encode_with_callback(&frames(), &out, None)
            .expect("encode GIF gagal");
        let bytes = std::fs::read(&saved).unwrap();
        assert_eq!(&bytes[..3], b"GIF", "magic bytes GIF");
        assert!(bytes.len() > 500, "gif terlalu kecil: {}", bytes.len());
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn old_api_still_works() {
        if probe_ffmpeg().is_none() {
            eprintln!("ffmpeg tidak tersedia, test dilewati");
            return;
        }
        let writer = VideoWriter::default();
        assert!(writer.ffmpeg_available());
        let out = std::env::temp_dir().join("remanim_test_video_old.mp4");
        let _ = std::fs::remove_file(&out);
        let saved = writer
            .encode_png_frames(&frames(), &out)
            .expect("encode API lama gagal");
        assert!(saved.exists());
        let _ = std::fs::remove_file(&out);
    }
}
