//! Backend OpenGL — headless EGL + glow (implementasi penuh Fase 8, subagent S1).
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
//! - FILL: triangle fan (centroid + polygon anchor) per kontur — **approximate**,
//!   lihat catatan batasan di [`build_geometry`].
//! - STROKE: `GL_LINE_STRIP` per kontur, `glLineWidth` = `stroke_width` pixel
//!   (konvensi ManimCE: TIDAK diskalakan resolusi).
//! - Urutan: fill dulu lalu stroke, self sebelum children (DFS), seperti raster.rs.
//!
//! Batasan kualitas yang harus diketahui (didokumentasikan juga di
//! [`build_geometry`]):
//! 1. Fill pakai triangle fan polygon anchor — hanya akurat untuk kontur
//!    convex-ish; kontur cekung/glyph kompleks bisa "overflow" dibanding
//!    hasil EvenOdd tiny-skia di raster.rs.
//! 2. Stroke pakai aliased `GL_LINE_STRIP` (tanpa AA) + `glLineWidth`;
//!    banyak driver GLES membatasi lebar garis ke 1.0.
//! 3. Komposit alpha memakai blending `SRC_ALPHA / ONE_MINUS_SRC_ALPHA`
//!    atas buffer straight-alpha; benar selama background selalu opaque
//!    (yang memang dipakai: clear hitam opaque, paritas raster.rs).