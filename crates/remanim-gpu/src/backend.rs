//! Kontrak backend GPU — semua backend (OpenGL, Vulkan) mengikuti trait ini.
//!
//! Desain ala ManimGL tapi *headless*: backend GPU merender frame vector
//! offscreen (tanpa window), hasil RGBA8 dibaca balik dan bisa langsung
//! dipakai pipeline PNG/MP4 yang sudah ada (`remanim-render`). Ini artinya:
//! - `cargo test` di CI tanpa GPU tetap hijau (probe gagal -> skip),
//! - mesin dengan GPU dapat jalur akselerasi nyata (OpenGL/Vulkan).

use remanim_core::mobject::VMobject;
use remanim_core::three::Camera3D;
use tiny_skia::Pixmap;

/// Backend GPU yang tersedia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GpuBackend {
    /// Headless OpenGL (EGL + glow).
    OpenGL,
    /// Headless Vulkan (ash, loaded runtime).
    Vulkan,
}

impl GpuBackend {
    pub fn name(self) -> &'static str {
        match self {
            GpuBackend::OpenGL => "OpenGL",
            GpuBackend::Vulkan => "Vulkan",
        }
    }
}

/// Informasi perangkat GPU yang terdeteksi.
#[derive(Debug, Clone)]
pub struct GpuDeviceInfo {
    pub backend: GpuBackend,
    /// Mis. "OpenGL 4.6 (EGL surfaceless)" atau "Vulkan 1.3".
    pub api_version: String,
    pub vendor: String,
    pub device_name: String,
    /// Versi driver bila tersedia ("", kalau tidak ada).
    pub driver_version: String,
}

impl GpuDeviceInfo {
    /// Ringkasan satu baris untuk CLI/log.
    pub fn summary(&self) -> String {
        let drv = if self.driver_version.is_empty() {
            String::new()
        } else {
            format!(" driver={}", self.driver_version)
        };
        format!(
            "{} | {} | {} / {}{}",
            self.backend.name(),
            self.api_version,
            self.vendor,
            self.device_name,
            drv
        )
    }
}

/// Frame hasil render GPU: RGBA8, baris atas -> bawah (konvensi gambar).
#[derive(Debug, Clone)]
pub struct GpuFrame {
    pub width: u32,
    pub height: u32,
    /// RGBA8 straight (tidak premultiplied), baris atas -> bawah.
    pub rgba: Vec<u8>,
}

impl GpuFrame {
    /// Ukuran data RGBA8 yang diharapkan.
    pub fn expected_len(width: u32, height: u32) -> usize {
        width as usize * height as usize * 4
    }

    /// Validasi konsistensi buffer.
    pub fn validate(&self) -> Result<(), GpuError> {
        if self.rgba.len() != Self::expected_len(self.width, self.height) {
            return Err(GpuError::Transfer(format!(
                "panjang buffer RGBA tidak cocok: {} != {}",
                self.rgba.len(),
                Self::expected_len(self.width, self.height)
            )));
        }
        Ok(())
    }

    /// Konversi ke Pixmap tiny-skia (premultiplied) supaya bisa langsung
    /// dipakai pipeline PNG/MP4 `remanim-render`.
    pub fn to_pixmap(&self) -> Result<Pixmap, GpuError> {
        self.validate()?;
        let mut pm = Pixmap::new(self.width, self.height)
            .ok_or_else(|| GpuError::Transfer("gagal alokasi pixmap".into()))?;
        // tiny-skia memakai premultiplied alpha; GPU memberi straight alpha.
        for (i, px) in pm.pixels_mut().iter_mut().enumerate() {
            let a = self.rgba[i * 4 + 3] as u32;
            let r = (self.rgba[i * 4] as u32 * a / 255) as u8;
            let g = (self.rgba[i * 4 + 1] as u32 * a / 255) as u8;
            let b = (self.rgba[i * 4 + 2] as u32 * a / 255) as u8;
            if let Some(c) = tiny_skia::PremultipliedColorU8::from_rgba(r, g, b, self.rgba[i * 4 + 3]) {
                *px = c;
            }
        }
        Ok(pm)
    }
}

/// Error backend GPU.
#[derive(Debug, thiserror::Error)]
pub enum GpuError {
    #[error("backend {0} tidak tersedia di sistem ini: {1}")]
    Unavailable(&'static str, String),
    #[error("gagal membuat konteks GPU: {0}")]
    Context(String),
    #[error("gagal compile/link shader: {0}")]
    Shader(String),
    #[error("gagal transfer buffer GPU: {0}")]
    Transfer(String),
    #[error("parameter tidak valid: {0}")]
    Invalid(String),
}

/// Trait semua backend GPU render frame vector (VMobject) offscreen.
///
/// Backend TIDAK butuh window — headless penuh (ala ManimGL tanpa Window,
/// cocok untuk CI dan render offline). Kontrak:
/// - `render_frame` menerima VMobject 2D dalam koordinat scene Manim
///   (FRAME_WIDTH=14.2222, FRAME_HEIGHT=8.0, y ke atas),
/// - hasil RGBA8 baris atas -> bawah (sama seperti PNG).
pub trait GpuFrameRenderer {
    /// Info perangkat yang sedang dipakai.
    fn info(&self) -> &GpuDeviceInfo;

    /// Ukuran framebuffer (pixel).
    fn size(&self) -> (u32, u32);

    /// Ubah ukuran framebuffer (mengganti attachment).
    fn resize(&mut self, width: u32, height: u32) -> Result<(), GpuError>;

    /// Render frame 2D -> RGBA8.
    fn render_frame(&mut self, vmobjects: &[VMobject]) -> Result<GpuFrame, GpuError>;

    /// Render frame 3D dengan kamera orbit -> RGBA8.
    ///
    /// Default: proyeksikan kamera di CPU (pantulan behavior raster.rs,
    /// painter's sort) lalu render hasil 2D di GPU. Backend boleh
    /// override untuk proyeksi di shader.
    fn render_frame_3d(
        &mut self,
        vmobjects: &[VMobject],
        camera: &Camera3D,
    ) -> Result<GpuFrame, GpuError> {
        let (w, h) = self.size();
        let raster = remanim_render::RasterRenderer::new(remanim_render::FrameSize {
            width: w,
            height: h,
        });
        let projected = raster.project_3d(vmobjects, camera);
        self.render_frame(&projected)
    }

    /// Smoke test pipeline: clear ke warna solid lalu baca balik.
    /// Pixel tengah harus ≈ warna yang diminta.
    fn clear_test(&mut self, r: f32, g: f32, b: f32) -> Result<GpuFrame, GpuError>;
}

/// Proba ketersediaan semua backend. Urutan: OpenGL dulu (lebih portabel),
/// lalu Vulkan. Device tanpa ICD/EGL -> backend terlewat tanpa panic.
pub fn probe_all() -> Vec<GpuDeviceInfo> {
    let mut out = Vec::new();
    if let Ok(info) = crate::opengl::OpenGLRenderer::probe() {
        out.push(info);
    }
    if let Ok(info) = crate::vulkan::VulkanRenderer::probe() {
        out.push(info);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_frame_validate_and_pixmap() {
        let mut rgba = vec![255u8; 4 * 2 * 2];
        rgba[3] = 128; // alpha pertama setengah
        let f = GpuFrame {
            width: 2,
            height: 2,
            rgba: rgba.clone(),
        };
        assert!(f.validate().is_ok());
        let pm = f.to_pixmap().unwrap();
        assert_eq!(pm.width(), 2);
        assert_eq!(pm.height(), 2);
        // premultiply: 255 * 128/255 = 128
        assert_eq!(pm.pixels()[0].red(), 128);

        let bad = GpuFrame {
            width: 4,
            height: 4,
            rgba: vec![0; 10],
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn backend_names() {
        assert_eq!(GpuBackend::OpenGL.name(), "OpenGL");
        assert_eq!(GpuBackend::Vulkan.name(), "Vulkan");
    }
}
