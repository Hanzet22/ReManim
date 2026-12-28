//! Modul implementasi OpenGL (feature "opengl") — gabungan submodul:
//! ffi (FFI EGL) + egl (sesi) + geom (shader/geometri) + render (renderer).
//! Perilaku identik dengan implementasi satu-file asli Fase 8.

mod egl;
mod ffi;
mod geom;
mod render;

#[cfg(test)]
mod tests;

pub(crate) use render::OpenGLRenderer;
