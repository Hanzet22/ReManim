//! Sesi EGL yang hidup: display + context + pbuffer 1x1 + parser versi GL.
//! (Dipecah dari opengl.rs — perilaku verbatim, lihat mod.rs untuk gambaran.)

use std::ffi::CStr;

use super::ffi::*;
use crate::backend::{GpuBackend, GpuDeviceInfo, GpuError};

/// Bersihkan sesi EGL parsial pada jalur gagal [`EglCtx::create`].
///
/// # Safety
/// Pemanggil harus menjamin display/surface/context masih valid dan libEGL
/// masih dimuat (dipanggil sebelum `RawEgl` di-drop).
pub(super) unsafe fn destroy_session(
    egl: &RawEgl,
    display: EglDisplay,
    surface: EglSurface,
    context: EglContext,
) {
    // Lepas current dulu (EGL_NO_SURFACE / EGL_NO_CONTEXT = NULL).
    (egl.make_current)(display, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
    (egl.destroy_surface)(display, surface);
    (egl.destroy_context)(display, context);
    (egl.terminate)(display);
}

/// Sesi EGL yang hidup: display + context + pbuffer 1x1, konteks current
/// pada thread pembuat. [`Drop`] merapikan semuanya dalam urutan aman.
pub(super) struct EglCtx {
    pub(super) egl: RawEgl,
    pub(super) display: EglDisplay,
    pub(super) surface: EglSurface,
    pub(super) context: EglContext,
    pub(super) api: GlApi,
    /// True bila display diperoleh via platform surfaceless (Mesa).
    pub(super) platform_ext: bool,
}

impl EglCtx {
    /// Bangun sesi EGL headless dan buat konteks current.
    ///
    /// Urutan percobaan: platform surfaceless Mesa -> default display;
    /// desktop GL 3.3 core -> desktop default -> OpenGL ES 3.0.
    pub(super) fn create() -> Result<Self, GpuError> {
        let egl = RawEgl::load()?;

        // --- pilih display ---
        let mut display: EglDisplay = std::ptr::null_mut();
        let mut platform_ext = false;
        if let Some(gpd) = egl.get_platform_display_ext {
            // SAFETY: argumen sesuai EGL_EXT_platform_base; native display
            // NULL (EGL_DEFAULT_DISPLAY) untuk platform surfaceless Mesa.
            let d = unsafe { gpd(EGL_PLATFORM_SURFACELESS_MESA, std::ptr::null_mut(), std::ptr::null()) };
            if !d.is_null() {
                // SAFETY: drain error state sebelum memakai display baru.
                let err = unsafe { (egl.get_error)() };
                if err == EGL_SUCCESS {
                    display = d;
                    platform_ext = true;
                }
            }
        }
        if display.is_null() {
            // SAFETY: EGL_DEFAULT_DISPLAY (NULL) — implementasi memilih
            // backend sendiri (X11/Wayland/GBM sesuai lingkungan).
            let d = unsafe { (egl.get_display)(std::ptr::null_mut()) };
            if !d.is_null() {
                display = d;
                platform_ext = false;
            }
        }
        if display.is_null() {
            return Err(GpuError::Unavailable(
                "OpenGL",
                "tidak bisa memperoleh EGL display (libEGL ada tapi tidak ada backend GPU)".into(),
            ));
        }

        // --- initialize ---
        let (mut major, mut minor) = (0i32, 0i32);
        // SAFETY: pointer keluaran valid; display valid dari langkah di atas.
        let ok = unsafe { (egl.initialize)(display, &mut major, &mut minor) };
        if ok == EGL_FALSE {
            let err = egl_error_str(&egl);
            // SAFETY: terminate display yang gagal initialize; libEGL masih dimuat.
            unsafe { (egl.terminate)(display) };
            return Err(GpuError::Unavailable(
                "OpenGL",
                format!("eglInitialize gagal (EGL {major}.{minor}): {err}"),
            ));
        }

        // --- coba kombinasi API/config/konteks ---
        for att in attempts() {
            if let Some(bind) = egl.bind_api {
                // SAFETY: FFI eglBindAPI (EGL 1.2+); API sesuai percobaan.
                if unsafe { bind(att.bind) } == EGL_FALSE {
                    continue;
                }
            } else if att.api != GlApi::Es {
                // Tanpa eglBindAPI, default API EGL adalah OpenGL ES —
                // percobaan desktop tidak akan valid.
                continue;
            }

            let Some(config) = choose_config(&egl, display, att.renderable) else {
                continue;
            };
            // SAFETY: config valid dari choose_config; share context NULL.
            let context = unsafe {
                (egl.create_context)(display, config, std::ptr::null_mut(), att.ctx_attribs.as_ptr())
            };
            if context.is_null() {
                continue;
            }
            // Pbuffer 1x1 hanya agar konteks bisa current — render nyata
            // lewat FBO (lihat modul doc).
            let pbuf = [EGL_WIDTH, 1, EGL_HEIGHT, 1, EGL_NONE];
            // SAFETY: config valid; atribut pbuffer null-terminated.
            let surface = unsafe { (egl.create_pbuffer_surface)(display, config, pbuf.as_ptr()) };
            if surface.is_null() {
                // SAFETY: context valid dan harus dibuang sebelum lanjut.
                unsafe { (egl.destroy_context)(display, context) };
                continue;
            }
            // SAFETY: semua handle valid dari langkah sebelumnya.
            let cur = unsafe { (egl.make_current)(display, surface, surface, context) };
            if cur == EGL_FALSE {
                // SAFETY: surface/context valid.
                unsafe { (egl.destroy_surface)(display, surface) };
                // SAFETY: context valid.
                unsafe { (egl.destroy_context)(display, context) };
                continue;
            }

            // Validasi GL_VERSION SEBELUM glow dibangun: glow mem-`unwrap`
            // hasil parse versi dan akan PANIK pada string aneh; kita
            // ubah jadi GpuError agar probe()/new() tidak pernah panik.
            let version = match gl_get_string(&egl, att.api, GL_VERSION) {
                Ok(v) => v,
                Err(e) => {
                    // SAFETY: sesi parsial valid.
                    unsafe { destroy_session(&egl, display, surface, context) };
                    return Err(e);
                }
            };
            if parse_gl_version(&version).is_none() {
                let msg = format!("GL_VERSION tidak valid: `{version}`");
                // SAFETY: sesi parsial valid.
                unsafe { destroy_session(&egl, display, surface, context) };
                return Err(GpuError::Context(msg));
            }

            return Ok(Self {
                egl,
                display,
                surface,
                context,
                api: att.api,
                platform_ext,
            });
        }

        Err(GpuError::Unavailable(
            "OpenGL",
            "tidak ada kombinasi config/context yang berhasil (GL 3.3 core / GL default / ES 3.0)".into(),
        ))
    }

    /// Label platform EGL yang berhasil dipakai (untuk `api_version`).
    fn platform_label(&self) -> &'static str {
        if self.platform_ext {
            "surfaceless"
        } else {
            "default"
        }
    }

    /// Info perangkat GPU. Konteks harus masih current (thread pembuat).
    pub(super) fn device_info(&self) -> Result<GpuDeviceInfo, GpuError> {
        let version = gl_get_string(&self.egl, self.api, GL_VERSION)?;
        let renderer = gl_get_string(&self.egl, self.api, GL_RENDERER)?;
        let vendor = gl_get_string(&self.egl, self.api, GL_VENDOR)?;
        let (major, minor, is_es) = parse_gl_version(&version).ok_or_else(|| {
            GpuError::Context(format!("GL_VERSION tidak bisa diparse: `{version}`"))
        })?;
        let api_name = if is_es { "OpenGL ES" } else { "OpenGL" };
        Ok(GpuDeviceInfo {
            backend: GpuBackend::OpenGL,
            api_version: format!("{api_name} {major}.{minor} (EGL {})", self.platform_label()),
            vendor,
            device_name: renderer,
            driver_version: self.egl_driver_version().unwrap_or_default(),
        })
    }

    /// Versi driver best-effort dari string EGL_VERSION (umumnya
    /// `"1.5 Mesa 24.0.9-..."` -> ambil bagian setelah kata `Mesa`).
    /// Kosong bila pola tidak dikenali.
    fn egl_driver_version(&self) -> Option<String> {
        // SAFETY: display valid; hasil adalah string C milik libEGL yang
        // stabil sampai panggilan berikutnya (kita segera konversi).
        let raw = unsafe { (self.egl.query_string)(self.display, EGL_VERSION) };
        if raw.is_null() {
            return None;
        }
        // SAFETY: pointer string C valid (null-terminated).
        let s = unsafe { CStr::from_ptr(raw) }.to_string_lossy();
        let idx = s.find(" Mesa ")? + " Mesa ".len();
        let rest = &s[idx..];
        Some(rest.split(' ').next().unwrap_or(rest).to_string())
    }
}

impl Drop for EglCtx {
    fn drop(&mut self) {
        // Urutan teardown: lepas current -> destroy surface -> destroy
        // context -> terminate display. Library (field `egl`) baru
        // di-unload SETELAH body Drop ini selesai, jadi pointer fungsi
        // masih valid.
        // SAFETY: display/surface/context dibuat di create() dan belum
        // pernah dibuang; libEGL masih dimuat selama body ini.
        unsafe {
            destroy_session(&self.egl, self.display, self.surface, self.context);
        }
    }
}

/// Pilih satu config RGBA8888 yang mendukung pbuffer untuk bit renderable
/// tertentu. None bila tidak ada config yang cocok.
pub(super) fn choose_config(egl: &RawEgl, display: EglDisplay, renderable: u32) -> Option<EglConfig> {
    let attribs: [i32; 13] = [
        EGL_SURFACE_TYPE,
        EGL_PBUFFER_BIT as i32,
        EGL_RENDERABLE_TYPE,
        renderable as i32,
        EGL_RED_SIZE,
        8,
        EGL_GREEN_SIZE,
        8,
        EGL_BLUE_SIZE,
        8,
        EGL_ALPHA_SIZE,
        8,
        EGL_NONE,
    ];
    let mut config: EglConfig = std::ptr::null_mut();
    let mut num_config = 0i32;
    // SAFETY: buffer keluaran valid; jumlah yang diminta 1.
    let ok = unsafe {
        (egl.choose_config)(display, attribs.as_ptr(), &mut config, 1, &mut num_config)
    };
    if ok == EGL_FALSE || num_config < 1 || config.is_null() {
        return None;
    }
    Some(config)
}

/// Parse "major.minor" ala `glow::Version::parse` (lenient; memahami
/// prefix "OpenGL ES"). Dipakai sebagai (a) validator supaya `glow` tidak
/// pernah panik saat mem-parse GL_VERSION, dan (b) sumber angka versi
/// untuk `GpuDeviceInfo::api_version`.
pub(super) fn parse_gl_version(src: &str) -> Option<(u32, u32, bool)> {
    let mut s = src;
    let mut is_es = false;
    if let Some(pos) = s.rfind(" ES ") {
        s = &s[pos + 4..];
        is_es = true;
    }
    let version = s.split(' ').next()?;
    let mut it = version.split('.');
    let major: u32 = it.next()?.parse().ok()?;
    let minor_raw = it.next()?;
    // Mirror persis logika trim glow: token minor berawalan '0' dianggap "0".
    let minor: u32 = if minor_raw.starts_with('0') {
        "0"
    } else {
        minor_raw.trim_end_matches('0')
    }
    .parse()
    .ok()?;
    Some((major, minor, is_es))
}
