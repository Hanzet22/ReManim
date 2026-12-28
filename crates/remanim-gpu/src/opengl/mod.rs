//! Backend OpenGL — headless EGL + glow (implementasi penuh Fase 8).
//!
//! Strategi EGL (tanpa window, tanpa link-time libEGL):
//! - libEGL dimuat runtime via `libloading` (coba `libEGL.so.1` lalu `libEGL.so`);
//!   bila tidak ada -> [`GpuError::Unavailable`] tanpa panic (CI tanpa GPU tetap hijau).
//! - Display: `eglGetPlatformDisplayEXT(EGL_PLATFORM_SURFACELESS_MESA)` dulu
//!   (jalan di mesin headless tanpa X11/Wayland), fallback `eglGetDisplay(EGL_DEFAULT_DISPLAY)`.
//! - Config RGBA8888 + pbuffer 1x1 hanya untuk membuat konteks *current*;
//!   rendering nyata dilakukan ke FBO (texture RGBA8), bukan ke pbuffer.
//! - Konteks: desktop OpenGL 3.3 core dulu, lalu fallback default-desktop,
//!   lalu OpenGL ES 3.0 (semuanya dicoba; yang pertama berhasil dipakai).
//! - Fungsi GL untuk glow dimuat via `eglGetProcAddress` dengan fallback
//!   dlsym ke libGL.so.1 (desktop) / libGLESv2 (ES).
//!
//! Pipeline render (paritas `remanim-render/src/raster.rs`):
//! - Koordinat scene -> pixel: `((x + FRAME_WIDTH/2)*s, (FRAME_HEIGHT/2 - y)*s)`
//!   dengan `s = width / FRAME_WIDTH` (y dibalik; readback dibalik lagi jadi atas->bawah).
//! - FILL: triangle fan (centroid + polygon anchor) per kontur — **approximate**.
//! - STROKE: `GL_LINE_STRIP` per kontur, `glLineWidth` = `stroke_width` pixel
//!   (konvensi ManimCE: TIDAK diskalakan resolusi).
//! - Urutan: fill dulu lalu stroke, self sebelum children (DFS), seperti raster.rs.
//!
//! Batasan kualitas:
//! 1. Fill triangle fan hanya akurat untuk kontur convex-ish; kontur cekung
//!    ekstrem bisa "overflow" dibanding EvenOdd tiny-skia (raster.rs).
//! 2. Stroke aliased tanpa AA; banyak driver GLES membatasi glLineWidth ke 1.0.
//! 3. Komposit alpha benar selama background opaque (clear hitam opaque).
//!
//! Struktur modul (dipecah dari satu file — perilaku tidak berubah):
//! - `imp::ffi` — FFI EGL mentah via libloading + `RawEgl`
//! - `imp::egl` — sesi EGL (`EglCtx`) + parser versi GL
//! - `imp::geom` — shader GLSL + pembangun geometri dari VMobject
//! - `imp::render` — `OpenGLRenderer` + impl `GpuFrameRenderer`
//! - `imp::tests` — test (skip pattern tanpa GPU)

#[cfg(feature = "opengl")]
mod imp;

#[cfg(not(feature = "opengl"))]
mod imp {
    use crate::backend::{GpuDeviceInfo, GpuError};

    /// Renderer OpenGL headless — stub pada build tanpa feature `opengl`.
    #[derive(Debug, Clone, Copy)]
    pub struct OpenGLRenderer;

    impl OpenGLRenderer {
        /// Proba ketersediaan — selalu gagal tanpa feature `opengl`.
        pub fn probe() -> Result<GpuDeviceInfo, GpuError> {
            Err(GpuError::Unavailable(
                "OpenGL",
                "crate dibangun tanpa feature `opengl`".into(),
            ))
        }

        /// Membuat renderer — selalu gagal tanpa feature `opengl`.
        pub fn new(_width: u32, _height: u32) -> Result<Self, GpuError> {
            Err(GpuError::Unavailable(
                "OpenGL",
                "crate dibangun tanpa feature `opengl`".into(),
            ))
        }
    }
}

pub use imp::*;
