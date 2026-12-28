//! Backend Vulkan — headless offscreen via ash (loaded runtime).
//!
//! Implementasi Fase 8. Kontrak ada di [`crate::backend`] dan tidak diubah
//! di sini. Filosofi ala ManimGL: render offscreen tanpa window, hasil
//! dibaca balik sebagai RGBA8 langsung pakai [`GpuFrame`].
//!
//! # Arsitektur offscreen
//!
//! - Loader Vulkan di-dlopen runtime (tanpa link-time libvulkan) dengan
//!   mencoba beberapa nama kandidat: `libvulkan.so.1`, `libvulkan.so`
//!   (Linux), `libvulkan.dylib` (macOS), `vulkan-1.dll` (Windows).
//! - Instance tanpa extension wajib (API 1.1, diturunkan bila loader 1.0).
//! - Device: satu queue family graphics+transfer bila ada, fallback graphics
//!   saja + transfer terpisah.
//! - Target render: image RGBA8 (`COLOR_ATTACHMENT | TRANSFER_SRC`) di
//!   DEVICE_LOCAL, dibaca balik lewat buffer HOST_VISIBLE|HOST_COHERENT
//!   (`TRANSFER_DST`) via `vkCmdCopyImageToBuffer`.
//!
//! # Urutan baris (kenapa tidak perlu flip)
//!
//! Vulkan menggambar dan menyimpan image dengan origin **kiri-atas** (row 0
//! di memori = baris paling atas gambar). `vkCmdCopyImageToBuffer` menyalin
//! baris image ke buffer dalam urutan image-space yang sama (atas ke bawah),
//! sehingga **byte 0..w*4 di buffer = baris atas**. Konvensi [`GpuFrame`]
//! adalah RGBA8 baris atas -> bawah, jadi hasil copy **langsung cocok tanpa
//! flip**. (Beda dengan OpenGL `glReadPixels` yang bottom-up dan butuh flip
//! manual.)
//!
//! # Batasan Fase 8
//!
//! `render_frame` masih scaffolding: render pass + framebuffer + graphics
//! pipeline (SPIR-V loader, vertex input pos vec2 + color vec4, dynamic
//! viewport/scissor, blend alpha non-premultiplied) sudah dibuat nyata, tapi
//! eksekusi geometri VMobject didelegasikan ke Fase 9 — panggilan
//! `render_frame` saat ini mengembalikan [`GpuError::Invalid`]. Gunakan
//! `clear_test` untuk smoke test Vulkan.
//!
//! # Struktur modul (dipecah dari satu file; perilaku tidak berubah)
//! - [`helpers`] — helper bebas-Vulkan: SPIR-V loader, vendor/version str
//! - `imp::spirv` — SPIR-V embedded vertex/fragment passthrough
//! - `imp::device` — loader dlopen, instance, seleksi device/queue
//! - `imp::renderer` — struct `VulkanRenderer` + probe/new/Drop
//! - `imp::resources` — image/buffer/command resource
//! - `imp::pass` — render pass + framebuffer + graphics pipeline
//! - `imp::frames` — clear+readback, resize, impl `GpuFrameRenderer`

#[cfg(feature = "vulkan")]
mod imp;

#[cfg(not(feature = "vulkan"))]
mod imp {
    use remanim_core::mobject::VMobject;

    use crate::backend::{GpuBackend, GpuDeviceInfo, GpuError, GpuFrame, GpuFrameRenderer};

    fn unavailable() -> GpuError {
        GpuError::Unavailable(
            "Vulkan",
            "crate dibangun tanpa feature \"vulkan\" — kompilasi ulang dengan \
             --features vulkan"
                .into(),
        )
    }

    /// Renderer Vulkan headless (stub tanpa feature "vulkan").
    #[derive(Debug)]
    pub struct VulkanRenderer;

    impl VulkanRenderer {
        /// Proba ketersediaan: selalu [`GpuError::Unavailable`].
        pub fn probe() -> Result<GpuDeviceInfo, GpuError> {
            Err(unavailable())
        }

        /// Konstruksi: selalu [`GpuError::Unavailable`].
        pub fn new(_width: u32, _height: u32) -> Result<Self, GpuError> {
            Err(unavailable())
        }
    }

    impl GpuFrameRenderer for VulkanRenderer {
        fn info(&self) -> &GpuDeviceInfo {
            // Placeholder statis: struct stub memang bisa dibangun (unit
            // struct pub), jadi jangan panic — kembalikan info kosong.
            static PLACEHOLDER: std::sync::OnceLock<GpuDeviceInfo> = std::sync::OnceLock::new();
            PLACEHOLDER.get_or_init(|| GpuDeviceInfo {
                backend: GpuBackend::Vulkan,
                api_version: String::new(),
                vendor: String::new(),
                device_name: String::new(),
                driver_version: String::new(),
            })
        }

        fn size(&self) -> (u32, u32) {
            (0, 0)
        }

        fn resize(&mut self, _width: u32, _height: u32) -> Result<(), GpuError> {
            Err(unavailable())
        }

        fn render_frame(&mut self, _vmobjects: &[VMobject]) -> Result<GpuFrame, GpuError> {
            Err(unavailable())
        }

        fn clear_test(&mut self, _r: f32, _g: f32, _b: f32) -> Result<GpuFrame, GpuError> {
            Err(unavailable())
        }
    }
}

pub use imp::*;

pub mod helpers;

pub use helpers::{
    api_version_str, load_spirv, nvidia_driver_str, vendor_id_str, version_full_str, SPIRV_MAGIC,
};
