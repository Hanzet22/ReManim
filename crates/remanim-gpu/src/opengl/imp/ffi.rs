//! FFI EGL mentah (via libloading) — dipilih daripada khronos-egl supaya
//! tidak ada link-time dependency dan setiap signature bisa diaudit.
//! Semua tipe sesuai EGL 1.5: EGLint = i32, EGLBoolean/EGLenum = u32,
//! handle = pointer opaque.

use std::ffi::{c_char, c_void, CStr, CString};

use crate::backend::GpuError;

pub(super) type EglDisplay = *mut c_void;
pub(super) type EglContext = *mut c_void;
pub(super) type EglSurface = *mut c_void;
pub(super) type EglConfig = *mut c_void;

pub(super) const EGL_FALSE: u32 = 0;
/// EGL_SUCCESS.
pub(super) const EGL_SUCCESS: u32 = 0x3000;
/// Penanda akhir daftar atribut.
pub(super) const EGL_NONE: i32 = 0x3038;
pub(super) const EGL_SURFACE_TYPE: i32 = 0x3033;
/// Bit config: mendukung pbuffer.
pub(super) const EGL_PBUFFER_BIT: u32 = 0x0001;
pub(super) const EGL_RENDERABLE_TYPE: i32 = 0x3040;
/// Bit config: konteks desktop OpenGL.
pub(super) const EGL_OPENGL_BIT: u32 = 0x0008;
/// Bit config: konteks OpenGL ES 3.x.
pub(super) const EGL_OPENGL_ES3_BIT: u32 = 0x0040;
pub(super) const EGL_RED_SIZE: i32 = 0x3024;
pub(super) const EGL_GREEN_SIZE: i32 = 0x3025;
pub(super) const EGL_BLUE_SIZE: i32 = 0x3026;
pub(super) const EGL_ALPHA_SIZE: i32 = 0x3027;
pub(super) const EGL_WIDTH: i32 = 0x3057;
pub(super) const EGL_HEIGHT: i32 = 0x3056;
/// Nama query string versi EGL (untuk hint versi driver).
pub(super) const EGL_VERSION: i32 = 0x3054;
pub(super) const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
pub(super) const EGL_CONTEXT_MAJOR_VERSION: i32 = 0x3098;
pub(super) const EGL_CONTEXT_MINOR_VERSION: i32 = 0x30FB;
pub(super) const EGL_CONTEXT_OPENGL_PROFILE_MASK: i32 = 0x30FD;
pub(super) const EGL_CONTEXT_OPENGL_CORE_PROFILE_BIT: i32 = 0x0001;
pub(super) const EGL_OPENGL_ES_API: u32 = 0x30A0;
pub(super) const EGL_OPENGL_API: u32 = 0x30A1;
/// EGL_PLATFORM_SURFACELESS_MESA (ekstensi Mesa; jalan tanpa X11/Wayland).
pub(super) const EGL_PLATFORM_SURFACELESS_MESA: u32 = 0x31DD;

// Enum glGetString yang dibutuhkan di luar glow (0x1F0x, sama di GL/GLES).
pub(super) const GL_VENDOR: u32 = 0x1F00;
pub(super) const GL_RENDERER: u32 = 0x1F01;
pub(super) const GL_VERSION: u32 = 0x1F02;

type EglGetErrorFn = unsafe extern "C" fn() -> u32;
type EglGetProcAddressFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type EglGetDisplayFn = unsafe extern "C" fn(*mut c_void) -> EglDisplay;
/// Tipe `eglGetPlatformDisplayEXT` (spec EGL_EXT_platform_base).
type EglGetPlatformDisplayExtFn =
    unsafe extern "C" fn(u32, *mut c_void, *const i32) -> EglDisplay;
type EglInitializeFn = unsafe extern "C" fn(EglDisplay, *mut i32, *mut i32) -> u32;
type EglTerminateFn = unsafe extern "C" fn(EglDisplay) -> u32;
type EglChooseConfigFn =
    unsafe extern "C" fn(EglDisplay, *const i32, *mut EglConfig, i32, *mut i32) -> u32;
type EglCreateContextFn =
    unsafe extern "C" fn(EglDisplay, EglConfig, EglContext, *const i32) -> EglContext;
type EglDestroyContextFn = unsafe extern "C" fn(EglDisplay, EglContext) -> u32;
type EglCreatePbufferSurfaceFn =
    unsafe extern "C" fn(EglDisplay, EglConfig, *const i32) -> EglSurface;
type EglDestroySurfaceFn = unsafe extern "C" fn(EglDisplay, EglSurface) -> u32;
type EglMakeCurrentFn =
    unsafe extern "C" fn(EglDisplay, EglSurface, EglSurface, EglContext) -> u32;
type EglBindApiFn = unsafe extern "C" fn(u32) -> u32;
type EglQueryStringFn = unsafe extern "C" fn(EglDisplay, i32) -> *const c_char;
/// `const GLubyte* glGetString(GLenum)`.
type GlGetStringFn = unsafe extern "C" fn(u32) -> *const u8;

/// API GL yang akhirnya dipakai konteks (menentukan sumber dlsym fallback
/// dan gaya shader GLSL).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GlApi {
    Desktop,
    Es,
}

/// Kumpulan pointer fungsi EGL + handle library yang menahannya tetap hidup.
pub(super) struct RawEgl {
    /// libEGL harus tetap dimuat selama semua pointer fungsi dipakai.
    pub(super) _lib_egl: libloading::Library,
    /// Fallback dlsym untuk fungsi GL desktop (libGL.so.1), bila ada.
    pub(super) lib_desktop: Option<libloading::Library>,
    /// Fallback dlsym untuk fungsi GL ES (libGLESv2), bila ada.
    pub(super) lib_es: Option<libloading::Library>,
    pub(super) get_error: EglGetErrorFn,
    pub(super) proc_address: EglGetProcAddressFn,
    pub(super) get_display: EglGetDisplayFn,
    pub(super) get_platform_display_ext: Option<EglGetPlatformDisplayExtFn>,
    pub(super) initialize: EglInitializeFn,
    pub(super) terminate: EglTerminateFn,
    pub(super) choose_config: EglChooseConfigFn,
    pub(super) create_context: EglCreateContextFn,
    pub(super) destroy_context: EglDestroyContextFn,
    pub(super) create_pbuffer_surface: EglCreatePbufferSurfaceFn,
    pub(super) destroy_surface: EglDestroySurfaceFn,
    pub(super) make_current: EglMakeCurrentFn,
    pub(super) bind_api: Option<EglBindApiFn>,
    pub(super) query_string: EglQueryStringFn,
}

/// Muat simbol wajib dari libEGL yang sudah dimuat.
fn egl_sym<T: Copy + 'static>(lib: &libloading::Library, name: &str) -> Result<T, GpuError> {
    try_egl_sym(lib, name).ok_or_else(|| {
        GpuError::Context(format!("simbol `{name}` tidak ditemukan di libEGL"))
    })
}

/// Muat simbol opsional dari libEGL (None bila tidak ada — versi terlalu lama).
fn try_egl_sym<T: Copy + 'static>(lib: &libloading::Library, name: &str) -> Option<T> {
    // SAFETY: dlsym pada library EGL yang valid; tipe T hanya pointer fungsi
    // dengan signature sesuai deklarasi resmi EGL 1.5 (lihat typedef di atas).
    match unsafe { lib.get::<T>(name.as_bytes()) } {
        Ok(sym) => Some(*sym),
        Err(_) => None,
    }
}

/// Ambil (dan drain) error EGL terakhir sebagai teks.
pub(super) fn egl_error_str(egl: &RawEgl) -> String {
    // SAFETY: FFI eglGetError tanpa efek samping selain drain error.
    format!("EGL error {:#06x}", unsafe { (egl.get_error)() })
}

impl RawEgl {
    /// Muat libEGL + semua fungsi inti. Tidak panic — semua kegagalan
    /// menjadi [`GpuError::Unavailable`] / [`GpuError::Context`].
    pub(super) fn load() -> Result<Self, GpuError> {
        let mut lib_egl = None;
        for name in ["libEGL.so.1", "libEGL.so"] {
            // SAFETY: dlopen libEGL; handle disimpan agar pointer fungsi valid.
            if let Ok(lib) = unsafe { libloading::Library::new(name) } {
                lib_egl = Some(lib);
                break;
            }
        }
        let Some(lib_egl) = lib_egl else {
            return Err(GpuError::Unavailable(
                "OpenGL",
                "libEGL.so.1 tidak ditemukan di sistem (sandbox/CI tanpa driver GPU)".into(),
            ));
        };

        let get_error: EglGetErrorFn = egl_sym(&lib_egl, "eglGetError")?;
        let proc_address: EglGetProcAddressFn = egl_sym(&lib_egl, "eglGetProcAddress")?;
        let get_display: EglGetDisplayFn = egl_sym(&lib_egl, "eglGetDisplay")?;
        let initialize: EglInitializeFn = egl_sym(&lib_egl, "eglInitialize")?;
        let terminate: EglTerminateFn = egl_sym(&lib_egl, "eglTerminate")?;
        let choose_config: EglChooseConfigFn = egl_sym(&lib_egl, "eglChooseConfig")?;
        let create_context: EglCreateContextFn = egl_sym(&lib_egl, "eglCreateContext")?;
        let destroy_context: EglDestroyContextFn = egl_sym(&lib_egl, "eglDestroyContext")?;
        let create_pbuffer_surface: EglCreatePbufferSurfaceFn =
            egl_sym(&lib_egl, "eglCreatePbufferSurface")?;
        let destroy_surface: EglDestroySurfaceFn = egl_sym(&lib_egl, "eglDestroySurface")?;
        let make_current: EglMakeCurrentFn = egl_sym(&lib_egl, "eglMakeCurrent")?;
        let query_string: EglQueryStringFn = egl_sym(&lib_egl, "eglQueryString")?;
        let bind_api: Option<EglBindApiFn> = try_egl_sym(&lib_egl, "eglBindAPI");

        // eglGetPlatformDisplayEXT adalah fungsi ekstensi — wajib via
        // eglGetProcAddress.
        let get_platform_display_ext: Option<EglGetPlatformDisplayExtFn> = {
            // SAFETY: FFI eglGetProcAddress dengan nama ekstensi yang
            // null-terminated.
            let raw = unsafe { (proc_address)(b"eglGetPlatformDisplayEXT\0".as_ptr().cast()) };
            if raw.is_null() {
                None
            } else {
                // SAFETY: pointer dikembalikan driver untuk nama
                // `eglGetPlatformDisplayEXT`; tipe tujuan sesuai spec
                // EGL_EXT_platform_base.
                Some(unsafe { std::mem::transmute::<*mut c_void, EglGetPlatformDisplayExtFn>(raw) })
            }
        };

        // Library GL untuk fallback dlsym — sebagian driver mengembalikan
        // NULL dari eglGetProcAddress untuk fungsi inti.
        let lib_desktop = ["libGL.so.1", "libGL.so"].iter().find_map(|n| {
            // SAFETY: dlopen library GL desktop; opsional (bisa tidak ada).
            unsafe { libloading::Library::new(n).ok() }
        });
        let lib_es = ["libGLESv2.so.2", "libGLESv2.so", "libGLESv2.so.1"].iter().find_map(|n| {
            // SAFETY: dlopen library GLES; opsional (bisa tidak ada).
            unsafe { libloading::Library::new(n).ok() }
        });

        Ok(Self {
            _lib_egl: lib_egl,
            lib_desktop,
            lib_es,
            get_error,
            proc_address,
            get_display,
            get_platform_display_ext,
            initialize,
            terminate,
            choose_config,
            create_context,
            destroy_context,
            create_pbuffer_surface,
            destroy_surface,
            make_current,
            bind_api,
            query_string,
        })
    }

    /// Cari simbol GL: `eglGetProcAddress` dulu, lalu dlsym ke library GL
    /// yang cocok dengan API konteks. NULL bila keduanya gagal.
    pub(super) fn load_gl_symbol(&self, api: GlApi, name: &str) -> *const c_void {
        let Ok(cname) = CString::new(name) else {
            return std::ptr::null();
        };
        // SAFETY: FFI eglGetProcAddress; string nama valid selama panggilan.
        let via_proc = unsafe { (self.proc_address)(cname.as_ptr()) };
        if !via_proc.is_null() {
            return via_proc;
        }
        let primary = match api {
            GlApi::Desktop => &self.lib_desktop,
            GlApi::Es => &self.lib_es,
        };
        for lib in [primary, &None].into_iter().flatten() {
            // SAFETY: dlsym simbol GL pada library yang valid; hasil hanya
            // dipakai sebagai pointer mentah (dipanggil via glow).
            if let Ok(f) = unsafe { lib.get::<unsafe extern "C" fn()>(cname.to_bytes_with_nul()) } {
                let p = *f as *const c_void;
                if !p.is_null() {
                    return p;
                }
            }
        }
        std::ptr::null()
    }
}

/// Daftar percobaan konteks, urut prioritas: GL 3.3 core, GL default,
/// ES 3.0.
pub(super) fn attempts() -> Vec<Attempt> {
    vec![
        Attempt {
            api: GlApi::Desktop,
            renderable: EGL_OPENGL_BIT,
            bind: EGL_OPENGL_API,
            // EGL 1.5 style: versi eksplisit + core profile.
            ctx_attribs: vec![
                EGL_CONTEXT_MAJOR_VERSION,
                3,
                EGL_CONTEXT_MINOR_VERSION,
                3,
                EGL_CONTEXT_OPENGL_PROFILE_MASK,
                EGL_CONTEXT_OPENGL_CORE_PROFILE_BIT,
                EGL_NONE,
            ],
        },
        Attempt {
            api: GlApi::Desktop,
            renderable: EGL_OPENGL_BIT,
            bind: EGL_OPENGL_API,
            // Tanpa atribut versi (kompatibel EGL lama).
            ctx_attribs: vec![EGL_NONE],
        },
        Attempt {
            api: GlApi::Es,
            renderable: EGL_OPENGL_ES3_BIT,
            bind: EGL_OPENGL_ES_API,
            ctx_attribs: vec![EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE],
        },
    ]
}

/// Satu kombinasi API + config + atribut konteks untuk dicoba.
pub(super) struct Attempt {
    pub(super) api: GlApi,
    pub(super) renderable: u32,
    pub(super) bind: u32,
    pub(super) ctx_attribs: Vec<i32>,
}

/// Baca string GL via glGetString. Konteks harus current.
pub(super) fn gl_get_string(egl: &RawEgl, api: GlApi, which: u32) -> Result<String, GpuError> {
    let raw = egl.load_gl_symbol(api, "glGetString");
    if raw.is_null() {
        return Err(GpuError::Context(
            "glGetString tidak tersedia (eglGetProcAddress dan dlsym gagal)".into(),
        ));
    }
    // SAFETY: pointer dikembalikan untuk nama `glGetString`; tipe sesuai
    // spec GL (const GLubyte* glGetString(GLenum)).
    let f: GlGetStringFn = unsafe { std::mem::transmute(raw) };
    // SAFETY: konteks GL current; hasil string C milik driver.
    let s = unsafe { f(which) };
    if s.is_null() {
        return Err(GpuError::Context(format!("glGetString({which:#x}) mengembalikan NULL")));
    }
    // SAFETY: pointer string C valid (null-terminated).
    Ok(unsafe { CStr::from_ptr(s.cast()) }.to_string_lossy().into_owned())
}
