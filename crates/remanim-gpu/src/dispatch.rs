//! Dispatch backend render: pilih GPU bila tersedia, fallback CPU raster.
//!
//! Dua lapis API:
//! - [`resolve`] — pilihan -> *informasi* backend ([`ResolvedBackend`]),
//!   dipakai untuk diagnostik (`remanim gpu-probe`).
//! - [`RenderPipeline`] — pipeline render *satu pintu* ([`PipelineBackend`]
//!   = backend konkret yang benar-benar mengeksekusi frame), dipakai CLI
//!   (`remanim demo-gpu`) dan pemanggil lain yang hanya ingin hasil PNG/RGBA.
//!
//! (Kontrak `resolve()` stabil sejak awal; `RenderPipeline` finalisasi S7.)

use crate::backend::{GpuBackend, GpuDeviceInfo, GpuError, GpuFrameRenderer};
use remanim_core::mobject::VMobject;
use remanim_core::three::Camera3D;

/// Pilihan backend untuk pipeline render.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BackendChoice {
    /// Coba GPU (OpenGL dulu, lalu Vulkan), fallback CPU raster.
    Auto,
    /// Paksa backend GPU tertentu; error bila tidak tersedia.
    Force(GpuBackend),
    /// Langsung CPU (tiny-skia).
    Cpu,
}

/// Hasil resolve backend.
#[derive(Debug, Clone)]
pub enum ResolvedBackend {
    Cpu,
    Gpu(GpuDeviceInfo),
}

/// Resolve pilihan backend -> informasi backend yang benar-benar dipakai.
/// `Auto` selalu sukses (CPU fallback terakhir).
pub fn resolve(choice: BackendChoice) -> Result<ResolvedBackend, GpuError> {
    match choice {
        BackendChoice::Cpu => Ok(ResolvedBackend::Cpu),
        BackendChoice::Force(GpuBackend::OpenGL) => Ok(ResolvedBackend::Gpu(
            crate::opengl::OpenGLRenderer::probe()?,
        )),
        BackendChoice::Force(GpuBackend::Vulkan) => Ok(ResolvedBackend::Gpu(
            crate::vulkan::VulkanRenderer::probe()?,
        )),
        BackendChoice::Auto => {
            if let Ok(info) = crate::opengl::OpenGLRenderer::probe() {
                return Ok(ResolvedBackend::Gpu(info));
            }
            if let Ok(info) = crate::vulkan::VulkanRenderer::probe() {
                return Ok(ResolvedBackend::Gpu(info));
            }
            Ok(ResolvedBackend::Cpu)
        }
    }
}

// ---------------------------------------------------------------------------
// Pipeline render satu pintu (finalisasi S7)
// ---------------------------------------------------------------------------

/// Backend *konkret* yang dipakai [`RenderPipeline`] untuk eksekusi frame.
/// Beda dengan [`ResolvedBackend`] (level informasi): enum ini menandakan
/// jalur eksekusi nyata — konteks GL hidup, renderer Vulkan siap, atau
/// raster CPU tiny-skia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipelineBackend {
    /// Raster CPU (tiny-skia) — selalu tersedia, fallback terakhir.
    Cpu,
    /// Headless OpenGL (EGL + glow), konteks persisten.
    OpenGL,
    /// Headless Vulkan (ash). Fase 8: `render_frame` belum aktif (Fase 9),
    /// hanya `clear_test` yang jalan.
    Vulkan,
}

impl PipelineBackend {
    /// Nama backend untuk CLI/log ("Cpu" | "OpenGL" | "Vulkan").
    pub fn name(self) -> &'static str {
        match self {
            Self::Cpu => "Cpu",
            Self::OpenGL => "OpenGL",
            Self::Vulkan => "Vulkan",
        }
    }
}

/// Probe Vulkan sekali pakai: konstruk penuh offscreen + `clear_test`.
/// Renderer langsung dibuang — Fase 8 belum bisa mengeksekusi geometri
/// VMobject (Fase 9), jadi tidak ada state Vulkan yang perlu disimpan;
/// yang divalidasi hanyalah init device/image/pipeline-nya sendiri.
fn vulkan_probe(width: u32, height: u32) -> Result<(), GpuError> {
    let mut vk = crate::vulkan::VulkanRenderer::new(width, height)?;
    let frame = vk.clear_test(0.0, 0.0, 0.0)?;
    frame.validate()
}

/// Pipeline render satu pintu: satu objek untuk semua kebutuhan render
/// frame (RGBA mentah, bytes PNG, frame 3D) dengan pemilihan backend
/// otomatis ([`BackendChoice::Auto`] -> OpenGL -> Vulkan -> CPU, tidak
/// pernah error) atau dipaksa ([`BackendChoice::Force`] — wajib tersedia,
/// error bila tidak).
pub struct RenderPipeline {
    /// Pilihan awal pemanggil (menentukan perilaku fallback saat render).
    choice: BackendChoice,
    /// Backend yang benar-benar dipakai saat ini (bisa berubah Cpu bila
    /// jalur GPU gagal di tengah dan pilihan awal `Auto`).
    backend: PipelineBackend,
    /// Renderer raster CPU — selalu ada, dipakai langsung atau fallback.
    renderer_cpu: remanim_render::RasterRenderer,
    /// Konteks OpenGL persisten (None kecuali backend OpenGL aktif).
    gl: Option<crate::opengl::OpenGLRenderer>,
}

impl RenderPipeline {
    /// Bangun pipeline untuk frame `width x height` (pixel).
    ///
    /// - `Cpu` -> langsung raster CPU.
    /// - `Force(OpenGL)` -> wajib konteks GL; gagal -> [`GpuError`].
    /// - `Force(Vulkan)` -> wajib init Vulkan ( konstruk + `clear_test` );
    ///   gagal -> [`GpuError`]. Catatan Fase 8: render geometri Vulkan
    ///   masih mengembalikan error sampai Fase 9 (Force tidak fallback).
    /// - `Auto` -> coba OpenGL, lalu Vulkan, fallback CPU — **tidak pernah
    ///   mengembalikan error**. Bila Auto mendarat di Vulkan (yang belum
    ///   bisa render geometri), render pertama otomatis turun ke CPU.
    pub fn new(choice: BackendChoice, width: u32, height: u32) -> Result<Self, GpuError> {
        if width == 0 || height == 0 {
            return Err(GpuError::Invalid(format!(
                "ukuran frame harus > 0 (dapat {width}x{height})"
            )));
        }
        let renderer_cpu = remanim_render::RasterRenderer::new(remanim_render::FrameSize {
            width,
            height,
        });

        let mut gl = None;
        let backend = match choice {
            BackendChoice::Cpu => PipelineBackend::Cpu,
            BackendChoice::Force(GpuBackend::OpenGL) => {
                let renderer = crate::opengl::OpenGLRenderer::new(width, height)?;
                gl = Some(renderer);
                PipelineBackend::OpenGL
            }
            BackendChoice::Force(GpuBackend::Vulkan) => {
                vulkan_probe(width, height)?;
                PipelineBackend::Vulkan
            }
            BackendChoice::Auto => {
                match crate::opengl::OpenGLRenderer::new(width, height) {
                    Ok(renderer) => {
                        gl = Some(renderer);
                        PipelineBackend::OpenGL
                    }
                    Err(gl_err) => match vulkan_probe(width, height) {
                        Ok(()) => PipelineBackend::Vulkan,
                        // Auto tidak pernah error: kedua GPU gagal -> CPU.
                        Err(vk_err) => {
                            let _ = (gl_err, vk_err);
                            PipelineBackend::Cpu
                        }
                    },
                }
            }
        };
        Ok(Self {
            choice,
            backend,
            renderer_cpu,
            gl,
        })
    }

    /// Nama backend yang sedang dipakai ("Cpu" | "OpenGL" | "Vulkan").
    pub fn backend_name(&self) -> &'static str {
        self.backend.name()
    }

    /// Backend konkret saat ini (bisa berubah jadi Cpu setelah fallback Auto).
    pub fn backend(&self) -> PipelineBackend {
        self.backend
    }

    /// Turun ke CPU permanen bila pilihan awal `Auto` dan jalur GPU gagal.
    /// Mengembalikan `true` bila fallback memang terjadi.
    fn auto_fallback_cpu(&mut self) -> bool {
        if self.choice == BackendChoice::Auto && self.backend != PipelineBackend::Cpu {
            self.backend = PipelineBackend::Cpu;
            self.gl = None;
            true
        } else {
            false
        }
    }

    /// Pesan error untuk backend Vulkan saat render geometri (Fase 8).
    fn vulkan_fase9_error() -> GpuError {
        GpuError::Invalid(
            "pipeline geometri Vulkan belum aktif (Fase 9); gunakan clear_test \
             untuk smoke test Vulkan"
                .into(),
        )
    }

    /// Jalur GPU murni render RGBA (backend OpenGL/Vulkan saja).
    fn render_rgba_gpu(&mut self, vmobjects: &[VMobject]) -> Result<Vec<u8>, GpuError> {
        match self.backend {
            PipelineBackend::OpenGL => {
                let gl = self
                    .gl
                    .as_mut()
                    .ok_or_else(|| GpuError::Context("konteks OpenGL tidak ada".into()))?;
                let frame = gl.render_frame(vmobjects)?;
                frame.validate()?;
                Ok(frame.rgba)
            }
            PipelineBackend::Vulkan => Err(Self::vulkan_fase9_error()),
            PipelineBackend::Cpu => Ok(self.renderer_cpu.render_frame(vmobjects)),
        }
    }

    /// Jalur GPU murni render PNG (backend OpenGL/Vulkan saja).
    fn render_png_bytes_gpu(&mut self, vmobjects: &[VMobject]) -> Result<Vec<u8>, GpuError> {
        match self.backend {
            PipelineBackend::OpenGL => {
                let gl = self
                    .gl
                    .as_mut()
                    .ok_or_else(|| GpuError::Context("konteks OpenGL tidak ada".into()))?;
                let frame = gl.render_frame(vmobjects)?;
                let pm = frame.to_pixmap()?;
                pm.encode_png()
                    .map_err(|e| GpuError::Transfer(format!("gagal encode PNG: {e}")))
            }
            PipelineBackend::Vulkan => Err(Self::vulkan_fase9_error()),
            PipelineBackend::Cpu => Ok(self.renderer_cpu.render_png_bytes(vmobjects)),
        }
    }

    /// Jalur GPU murni render 3D (backend OpenGL/Vulkan saja).
    fn render_3d_rgba_gpu(
        &mut self,
        vmobjects: &[VMobject],
        camera: &Camera3D,
    ) -> Result<Vec<u8>, GpuError> {
        match self.backend {
            PipelineBackend::OpenGL => {
                let gl = self
                    .gl
                    .as_mut()
                    .ok_or_else(|| GpuError::Context("konteks OpenGL tidak ada".into()))?;
                let frame = gl.render_frame_3d(vmobjects, camera)?;
                frame.validate()?;
                Ok(frame.rgba)
            }
            PipelineBackend::Vulkan => Err(Self::vulkan_fase9_error()),
            PipelineBackend::Cpu => {
                let projected = self.renderer_cpu.project_3d(vmobjects, camera);
                Ok(self.renderer_cpu.render_frame(&projected))
            }
        }
    }

    /// Render frame 2D -> bytes RGBA8 (baris atas -> bawah, straight alpha).
    ///
    /// Jalur GPU error + pilihan awal `Auto` -> fallback CPU otomatis
    /// (backend berubah menjadi Cpu secara permanen) dan tetap `Ok`.
    pub fn render_rgba(&mut self, vmobjects: &[VMobject]) -> Result<Vec<u8>, GpuError> {
        match self.backend {
            PipelineBackend::Cpu => Ok(self.renderer_cpu.render_frame(vmobjects)),
            _ => match self.render_rgba_gpu(vmobjects) {
                Ok(rgba) => Ok(rgba),
                Err(e) => {
                    if self.auto_fallback_cpu() {
                        Ok(self.renderer_cpu.render_frame(vmobjects))
                    } else {
                        Err(e)
                    }
                }
            },
        }
    }

    /// Render frame 2D -> bytes PNG (siap tulis ke file).
    ///
    /// Pola fallback sama dengan [`RenderPipeline::render_rgba`].
    pub fn render_png_bytes(&mut self, vmobjects: &[VMobject]) -> Result<Vec<u8>, GpuError> {
        match self.backend {
            PipelineBackend::Cpu => Ok(self.renderer_cpu.render_png_bytes(vmobjects)),
            _ => match self.render_png_bytes_gpu(vmobjects) {
                Ok(png) => Ok(png),
                Err(e) => {
                    if self.auto_fallback_cpu() {
                        Ok(self.renderer_cpu.render_png_bytes(vmobjects))
                    } else {
                        Err(e)
                    }
                }
            },
        }
    }

    /// Render frame 3D dengan kamera orbit -> bytes RGBA8.
    ///
    /// OpenGL: proyeksi kamera di CPU (impl default trait
    /// [`GpuFrameRenderer::render_frame_3d`]) lalu raster di GPU.
    /// CPU: `project_3d` + `render_frame` raster langsung.
    pub fn render_3d_rgba(
        &mut self,
        vmobjects: &[VMobject],
        camera: &Camera3D,
    ) -> Result<Vec<u8>, GpuError> {
        match self.backend {
            PipelineBackend::Cpu => {
                let projected = self.renderer_cpu.project_3d(vmobjects, camera);
                Ok(self.renderer_cpu.render_frame(&projected))
            }
            _ => match self.render_3d_rgba_gpu(vmobjects, camera) {
                Ok(rgba) => Ok(rgba),
                Err(e) => {
                    if self.auto_fallback_cpu() {
                        let projected = self.renderer_cpu.project_3d(vmobjects, camera);
                        Ok(self.renderer_cpu.render_frame(&projected))
                    } else {
                        Err(e)
                    }
                }
            },
        }
    }
}

impl std::fmt::Debug for RenderPipeline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenderPipeline")
            .field("choice", &self.choice)
            .field("backend", &self.backend)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_always_resolves() {
        // Di mesin tanpa GPU harus jatuh ke CPU, bukan error.
        match resolve(BackendChoice::Auto) {
            Ok(ResolvedBackend::Cpu) => {}
            Ok(ResolvedBackend::Gpu(info)) => {
                eprintln!("GPU terdeteksi: {}", info.summary());
            }
            Err(e) => panic!("Auto tidak boleh error: {e}"),
        }
    }

    #[test]
    fn cpu_resolves_direct() {
        assert!(matches!(resolve(BackendChoice::Cpu), Ok(ResolvedBackend::Cpu)));
    }

    // ------------------------------------------------------------------
    // Test RenderPipeline (finalisasi S7) — hijau di mesin tanpa GPU.
    // ------------------------------------------------------------------

    /// Auto: tanpa GPU harus backend Cpu; render_rgba panjangnya benar
    /// (w*h*4) dan render kedua tetap sukses (fallback tidak bolak-balik).
    #[test]
    fn pipeline_auto_cpu_fallback_tanpa_gpu() {
        let gl_ok = crate::opengl::OpenGLRenderer::probe().is_ok();
        let mut p =
            RenderPipeline::new(BackendChoice::Auto, 256, 144).expect("Auto tidak pernah error");
        if !gl_ok {
            assert_eq!(p.backend_name(), "Cpu", "tanpa GPU Auto harus fallback CPU");
            assert_eq!(p.backend(), PipelineBackend::Cpu);
        }
        let rgba = p.render_rgba(&[]).expect("render_rgba harus sukses");
        assert_eq!(rgba.len(), 256usize * 144 * 4);
        let rgba2 = p.render_rgba(&[]).expect("render kedua harus sukses");
        assert_eq!(rgba2.len(), rgba.len());
    }

    /// Force(OpenGL): di mesin tanpa GPU -> Err (bukan panic); di mesin
    /// dengan GPU -> sukses.
    #[test]
    fn pipeline_force_opengl_err_tanpa_gpu() {
        let gl_ok = crate::opengl::OpenGLRenderer::probe().is_ok();
        let res = RenderPipeline::new(BackendChoice::Force(GpuBackend::OpenGL), 64, 64);
        if gl_ok {
            assert!(res.is_ok(), "GPU terdeteksi, Force(OpenGL) harus sukses");
        } else {
            assert!(res.is_err(), "Force(OpenGL) tanpa GPU harus Err, bukan panic");
        }
    }

    /// Force(Vulkan): di mesin tanpa stack Vulkan -> Err; bila berhasil
    /// dibangun, render geometri tetap Err Fase 9 (Force tidak fallback).
    #[test]
    fn pipeline_force_vulkan_fase9() {
        let vk_ok = crate::vulkan::VulkanRenderer::probe().is_ok();
        let res = RenderPipeline::new(BackendChoice::Force(GpuBackend::Vulkan), 64, 64);
        if !vk_ok {
            assert!(res.is_err(), "Force(Vulkan) tanpa stack Vulkan harus Err");
            return;
        }
        let mut p = res.expect("stack Vulkan ada, konstruk harus sukses");
        assert_eq!(p.backend_name(), "Vulkan");
        // Fase 8: render geometri belum aktif — Force TIDAK fallback CPU.
        let err = p
            .render_rgba(&[])
            .expect_err("render geometri Vulkan harus masih Err di Fase 8");
        assert!(matches!(err, GpuError::Invalid(_)), "dapat {err:?}");
    }

    /// CPU: render_png_bytes menghasilkan header PNG valid.
    #[test]
    fn pipeline_cpu_png_header_valid() {
        let mut p = RenderPipeline::new(BackendChoice::Cpu, 120, 80).unwrap();
        assert_eq!(p.backend_name(), "Cpu");
        let png = p.render_png_bytes(&[]).expect("render png CPU harus sukses");
        assert!(
            png.starts_with(&[0x89, b'P', b'N', b'G']),
            "header PNG tidak valid"
        );
    }

    /// Ukuran 0 -> Err (Invalid), bukan panic.
    #[test]
    fn pipeline_ukuran_nol_err() {
        assert!(matches!(
            RenderPipeline::new(BackendChoice::Cpu, 0, 10),
            Err(GpuError::Invalid(_))
        ));
        assert!(matches!(
            RenderPipeline::new(BackendChoice::Auto, 10, 0),
            Err(GpuError::Invalid(_))
        ));
    }

    /// CPU: render_3d_rgba via project_3d — panjang RGBA benar.
    #[test]
    fn pipeline_cpu_render_3d_rgba() {
        use remanim_core::three::Camera3D;
        let mut p = RenderPipeline::new(BackendChoice::Cpu, 160, 90).unwrap();
        let cam = Camera3D::default();
        let rgba = p.render_3d_rgba(&[], &cam).expect("render 3d CPU harus sukses");
        assert_eq!(rgba.len(), 160usize * 90 * 4);
    }
}
