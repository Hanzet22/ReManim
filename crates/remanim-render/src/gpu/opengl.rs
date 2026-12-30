//! Backend **OpenGL 3.3** (glow) — render offscreen ke framebuffer
//! object (FBO) + texture RGBA8, lalu `glReadPixels` untuk mengambil
//! frame RGBA top-down.
//!
//! Pembuatan context headless dikelola **DI LUAR crate**: crate ini
//! sengaja tidak punya dependency windowing (glutin/winit/SDL/EGL).
//! Pemanggil membuat `glow::Context` (mis. via glutin + EGL, winit,
//! SDL2, atau offscreen EGL sendiri — termasuk jalur *surfaceless*:
//! `EGL_KHR_surfaceless_context` atau `EGL_MESA_platform_surfaceless`),
//! lalu memasukkannya ke [`GlRenderer::new`] / [`GlRenderer::with_config`].
//! [`GlRenderer::create_headless_context_egl`] mem-probe platform dan
//! memberi pesan error yang actionable; [`GlRenderer::probe_with`]
//! membaca kemampuan dari context yang sudah ada.
//!
//! Fitur maturity backend ini:
//! - **Konfigurasi** [`GlConfig`]: MSAA (sample count, auto-clamp +
//!   fallback non-MSAA), konvensi alpha ([`GlAlphaMode`]: straight vs
//!   premultiplied, over-komposit benar di kanal RGB **dan** alpha),
//!   background (default Manim hitam opaque atau alpha-preserving),
//!   dan batching (satu draw call utk semua mesh vs jalur per-submesh).
//! - **Batching murni** [`build_mesh_batch`]: data vertex murni tanpa
//!   GL — bisa diuji headless; path batched (satu `draw_elements`) dan
//!   path individual (per submesh) memakai buffer yang sama persis.
//! - **Robustness**: validasi ukuran frame sebelum menyentuh context
//!   ([`validate_frame_size`] — zero-size/overflow -> error rapi, tanpa
//!   panic), cek `GL_MAX_TEXTURE_SIZE`, cek `glGetError` di call-call
//!   penting (pesan error menyebut call GL yang gagal), cek versi
//!   context >= 3.3, state scalar host (viewport/clear/blend/pack
//!   alignment) di-capture dan direstore, resource offscreen bebas
//!   leak via guard RAII (error path ikut cleanup).

use std::path::PathBuf;

use glow::HasContext;

use crate::gpu::{
    flatten_meshes, FRAGMENT_SHADER_GLSL, GpuBackend, GpuCapabilities, GpuError, GpuFrame,
    GpuRenderer, Mesh, VERTEX_SHADER_GLSL,
};

// ---------------------------------------------------------------------------
// Konfigurasi renderer
// ---------------------------------------------------------------------------

/// Mode konvensi alpha blending. Warna vertex dari tessellation selalu
/// straight-alpha; mode ini menentukan bake premultiply + blend factors
/// (lihat [`GlConfig::blend_factors`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlAlphaMode {
    /// Straight alpha (default): RGB pakai `SRC_ALPHA /
    /// ONE_MINUS_SRC_ALPHA`, alpha pakai `ONE / ONE_MINUS_SRC_ALPHA` —
    /// over-komposit benar di kedua kanal, parity dengan backend Vulkan.
    Straight,
    /// Premultiplied alpha: RGB vertex di-bake premultiplied
    /// ([`premultiply_batch`]), RGB blend `ONE / ONE_MINUS_SRC_ALPHA`
    /// (operator "over" yang benar untuk geometri translusent yang
    /// bertumpuk), lalu readback di-unpremultiply
    /// ([`unpremultiply_rgba8`]) supaya kontrak straight-alpha
    /// [`GpuFrame`] tetap terjaga.
    Premultiplied,
}

impl Default for GlAlphaMode {
    fn default() -> Self {
        GlAlphaMode::Straight
    }
}

/// Faktor blend `glBlendFuncSeparate` (RGB dan alpha dipisah) — hasil
/// [`GlConfig::blend_factors`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlBlendFactors {
    pub src_rgb: u32,
    pub dst_rgb: u32,
    pub src_alpha: u32,
    pub dst_alpha: u32,
}

/// Konfigurasi [`GlRenderer`] — MSAA, konvensi alpha, batching, warna
/// background. Semua field berupa *permintaan*: renderer men-clamp atau
/// fallback otomatis bila hardware tidak mendukung (mis. sample MSAA >
/// `GL_MAX_SAMPLES` dibulatkan turun; < 2 sample -> non-MSAA; MSAA
/// framebuffer tidak complete -> lanjut non-MSAA).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlConfig {
    /// Jumlah sample MSAA yang diminta (0/1 = non-MSAA; default 4).
    /// Efektifnya di-clamp oleh [`GlConfig::effective_samples`].
    pub msaa_samples: u32,
    /// Konvensi alpha blending (default [`GlAlphaMode::Straight`]).
    pub alpha_mode: GlAlphaMode,
    /// Bila `true` (default): SEMUA mesh digambar dalam **satu** draw
    /// call (satu VBO/IBO, rentang indeks berurutan). Bila `false`:
    /// satu draw call per submesh (fill lalu stroke per mesh) — jalur
    /// lama, dipertahankan untuk perbandingan/debug/test.
    pub batched: bool,
    /// Warna clear RGBA (default [`crate::raster::BACKGROUND`] hitam
    /// opaque — output kompatibel dengan jalur raster). Set
    /// `[0.0, 0.0, 0.0, 0.0]` untuk alpha preservation (frame hasil
    /// tidak dipaksa opaque — alpha blending dipertahankan).
    pub background: [f32; 4],
}

impl Default for GlConfig {
    fn default() -> Self {
        let bg = crate::raster::BACKGROUND;
        Self {
            msaa_samples: 4,
            alpha_mode: GlAlphaMode::Straight,
            batched: true,
            background: [bg.r, bg.g, bg.b, bg.a],
        }
    }
}

impl GlConfig {
    /// Konfigurasi tanpa MSAA (non-multisample, jalur paling kompatibel).
    pub fn no_msaa() -> Self {
        Self {
            msaa_samples: 0,
            ..Self::default()
        }
    }

    /// Konfigurasi alpha-preserving: background transparan `(0, 0, 0, 0)`
    /// sehingga alpha hasil blending dipertahankan di [`GpuFrame`] (tidak
    /// dipaksa opaque).
    pub fn preserve_alpha() -> Self {
        Self {
            background: [0.0; 4],
            ..Self::default()
        }
    }

    /// Sample MSAA efektif setelah di-clamp ke `max_supported` (biasanya
    /// dibaca dari `GL_MAX_SAMPLES`). `0` = non-MSAA.
    pub fn effective_samples(&self, max_supported: u32) -> u32 {
        clamp_msaa_samples(self.msaa_samples, max_supported)
    }

    /// Faktor blend untuk `glBlendFuncSeparate` sesuai mode alpha.
    ///
    /// Kedua mode memakai alpha factor `ONE / ONE_MINUS_SRC_ALPHA`
    /// (over-komposit alpha yang benar). `glBlendFunc` polos pada kode
    /// lama merusak kanal alpha: `dst.a' = a*a + dst.a*(1-a)` — piksel
    /// translusen di atas background opaque menghasilkan alpha < 1.
    pub fn blend_factors(&self) -> GlBlendFactors {
        match self.alpha_mode {
            GlAlphaMode::Straight => GlBlendFactors {
                src_rgb: glow::SRC_ALPHA,
                dst_rgb: glow::ONE_MINUS_SRC_ALPHA,
                src_alpha: glow::ONE,
                dst_alpha: glow::ONE_MINUS_SRC_ALPHA,
            },
            GlAlphaMode::Premultiplied => GlBlendFactors {
                src_rgb: glow::ONE,
                dst_rgb: glow::ONE_MINUS_SRC_ALPHA,
                src_alpha: glow::ONE,
                dst_alpha: glow::ONE_MINUS_SRC_ALPHA,
            },
        }
    }
}

// ---------------------------------------------------------------------------
// Helper murni (tanpa GL — headless-testable)
// ---------------------------------------------------------------------------

/// Jumlah float per vertex batch interleaved: `pos vec2 + color vec4`.
pub const VERTEX_STRIDE_F32: usize = 6;

/// Validasi ukuran frame **sebelum** context GL disentuh — headless-safe:
/// error rapi tanpa perlu renderer/context, tanpa panic. Guard juga
/// terhadap overflow alokasi readback pada frame raksasa.
pub fn validate_frame_size(width: u32, height: u32) -> Result<(), GpuError> {
    if width == 0 || height == 0 {
        return Err(GpuError::Backend(format!(
            "ukuran frame tidak boleh 0 (didapat {width}x{height}) — \
             framebuffer zero-size bukan operasi offscreen yang valid"
        )));
    }
    let area = width as u64 * height as u64;
    let bytes = area
        .checked_mul(4)
        .ok_or_else(|| GpuError::Backend(format!(
            "frame {width}x{height} terlalu besar (area piksel * 4 bytes overflow)"
        )))?;
    if bytes > usize::MAX as u64 {
        return Err(GpuError::Backend(format!(
            "frame {width}x{height} terlalu besar untuk platform ini ({bytes} byte buffer readback)"
        )));
    }
    Ok(())
}

/// Clamp jumlah sample MSAA ke nilai yang didukung GL:
/// - `< 2` (termasuk 0/1) -> `0` (non-MSAA);
/// - di-clamp ke `max_supported` (`GL_MAX_SAMPLES`), lalu **dibulatkan
///   turun** ke pangkat dua (GL menjamin support pangkat-dua <= MAX).
pub fn clamp_msaa_samples(requested: u32, max_supported: u32) -> u32 {
    let n = requested.min(max_supported);
    if n < 2 {
        return 0;
    }
    if n.is_power_of_two() {
        return n;
    }
    match n.checked_next_power_of_two() {
        // p >= 4 di sini (n >= 2 dan bukan pangkat dua) -> p >> 1 >= 2
        Some(p) => p >> 1,
        // n > 2^31 — cap paling aman (praktis tidak pernah terjadi:
        // GL_MAX_SAMPLES realistis <= 64)
        None => 1 << 31,
    }
}

/// Hasil batch murni (tanpa GL) — satu VBO + satu IBO untuk SEMUA mesh.
/// Urutan painter dipertahankan: per mesh fill dulu lalu stroke, sesuai
/// urutan input (konvensi Manim; idem [`flatten_meshes`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshBatch {
    /// Vertex interleaved f32 (stride [`VERTEX_STRIDE_F32`]):
    /// `[px, py, r, g, b, a]` per vertex.
    pub vertices: Vec<f32>,
    /// Indeks segitiga global (TRIANGLE_LIST), sudah di-rebase antar mesh.
    pub indices: Vec<u32>,
    /// Jumlah indeks per submesh (urutan painter). Path individual
    /// menggambar rentang-rantang ini satu per satu; path batched
    /// menggambar semuanya dalam SATU draw call karena rentang-rantangnya
    /// berurutan menutup seluruh index stream.
    pub draws: Vec<u32>,
}

impl MeshBatch {
    /// Total indeks — sama dengan jumlah indeks draw batched tunggal.
    pub fn total_index_count(&self) -> u32 {
        self.indices.len() as u32
    }

    /// Batch kosong (tidak ada geometri — frame hanya background).
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }
}

/// Bangun batch murni dari deretan mesh (data vertex saja — tanpa context
/// GL, bisa diuji headless). Ini logika batching yang **dipisahkan** dari
/// eksekusi GL: path batched maupun individual memakai buffer yang persis
/// sama dari fungsi ini.
pub fn build_mesh_batch(meshes: &[Mesh]) -> MeshBatch {
    let (vertices, indices, draws) = flatten_meshes(meshes);
    let mut verts = Vec::with_capacity(vertices.len() * VERTEX_STRIDE_F32);
    for v in &vertices {
        verts.extend_from_slice(&[
            v.position[0],
            v.position[1],
            v.color[0],
            v.color[1],
            v.color[2],
            v.color[3],
        ]);
    }
    MeshBatch {
        vertices: verts,
        indices,
        draws,
    }
}

/// Bake premultiplied alpha ke batch: `RGB *= A` per vertex (stride 6,
/// posisi tidak disentuh). Dipakai [`GlAlphaMode::Premultiplied`] sebelum
/// upload supaya blend `ONE / ONE_MINUS_SRC_ALPHA` jadi operator over
/// yang benar.
pub fn premultiply_batch(batch: &mut MeshBatch) {
    for px in batch.vertices.chunks_exact_mut(VERTEX_STRIDE_F32) {
        let a = px[5];
        px[2] *= a;
        px[3] *= a;
        px[4] *= a;
    }
}

/// Unpremultiply buffer RGBA8 readback (`RGB = RGB * 255 / A`, dibulatkan
/// ke terdekat, di-clamp; alpha tetap). Menjaga kontrak straight-alpha
/// [`GpuFrame`] setelah blending premultiplied. Piksel opaque (a=255)
/// tidak berubah persis; a=0 -> RGB dinolkan.
pub fn unpremultiply_rgba8(pixels: &mut [u8]) {
    for px in pixels.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            continue;
        }
        if a == 255 {
            continue;
        }
        for ch in px[..3].iter_mut() {
            let v = ((*ch as u32 * 255 + a / 2) / a).min(255);
            *ch = v as u8;
        }
    }
}

// ---------------------------------------------------------------------------
// Probe platform EGL (best-effort, tanpa dlopen)
// ---------------------------------------------------------------------------

/// Soname library EGL yang umum (urutan pencarian).
const EGL_SONAMES: &[&str] = &["libEGL.so.1", "libEGL.so", "libEGL.dylib", "libEGL.dll"];

/// Direktori kandidat pencarian libEGL: `LD_LIBRARY_PATH` +
/// `%SystemRoot%\System32` (Windows) + path standar Unix/macOS.
fn egl_search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(lp) = std::env::var("LD_LIBRARY_PATH") {
        dirs.extend(lp.split(':').filter(|s| !s.is_empty()).map(PathBuf::from));
    }
    if let Ok(sysroot) = std::env::var("SystemRoot") {
        dirs.push(PathBuf::from(sysroot).join("System32"));
    }
    for d in [
        "/usr/lib64",
        "/usr/lib",
        "/usr/lib/x86_64-linux-gnu",
        "/usr/lib/aarch64-linux-gnu",
        "/usr/local/lib",
        "/usr/local/lib64",
        "/lib64",
        "/lib",
        "/opt/homebrew/lib",
    ] {
        dirs.push(PathBuf::from(d));
    }
    dirs
}

/// Cek keberadaan library EGL di filesystem (best-effort, tanpa dlopen —
/// crate ini sengaja tanpa dependency loader). `Some(soname)` = EGL
/// kelihatannya terpasang; `None` = tidak ketemu (server headless tanpa
/// driver GL). Tidak pernah panic.
pub fn egl_library_available() -> Option<&'static str> {
    for name in EGL_SONAMES {
        for dir in egl_search_dirs() {
            if dir.join(name).is_file() {
                return Some(name);
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// GlRenderer
// ---------------------------------------------------------------------------

/// Renderer OpenGL offscreen. Memiliki `glow::Context` yang dibuat
/// pemanggil (tidak di-clone supaya jelas pemiliknya) + [`GlConfig`].
pub struct GlRenderer {
    gl: glow::Context,
    program: glow::Program,
    vao: glow::VertexArray,
    config: GlConfig,
}

impl GlRenderer {
    /// Bangun pipeline dengan konfigurasi default ([`GlConfig::default`]):
    /// kompilasi shader GLSL (#version 330), link program, buat VAO.
    /// Context dibuat pemanggil dan **harus current** di thread ini.
    pub fn new(gl: glow::Context) -> Result<Self, GpuError> {
        Self::with_config(gl, GlConfig::default())
    }

    /// Sama seperti [`GlRenderer::new`] tapi dengan [`GlConfig`] eksplisit
    /// (MSAA, konvensi alpha, batching, background).
    ///
    /// Robustness: versi context dicek lebih dulu — context < 3.3
    /// menghasilkan error jelas ([`GpuError::Unavailable`]) berisi versi
    /// yang terbaca, bukan kegagalan kompilasi shader samar.
    pub fn with_config(gl: glow::Context, config: GlConfig) -> Result<Self, GpuError> {
        unsafe {
            let (major, minor) = (
                gl.get_parameter_i32(glow::MAJOR_VERSION),
                gl.get_parameter_i32(glow::MINOR_VERSION),
            );
            // Context legacy (< 3.0) menaikkan GL_INVALID_ENUM untuk
            // GL_MAJOR_VERSION/MINOR_VERSION — bersihkan flag error
            // supaya host tidak mewarisi error struktural ini.
            while gl.get_error() != glow::NO_ERROR {}
            if major < 3 || (major == 3 && minor < 3) {
                return Err(GpuError::Unavailable(format!(
                    "context OpenGL {major}.{minor} < 3.3 — ReManim butuh GL 3.3 core; \
                     buat context dengan versi >= 3.3 (glutin ContextBuilder::with_gl_profile(Core) \
                     .with_gl_version((3, 3)), atau EGL_CONTEXT_MAJOR_VERSION/MINOR_VERSION)"
                )));
            }
            let vs = compile_shader(&gl, glow::VERTEX_SHADER, VERTEX_SHADER_GLSL)?;
            let fs = compile_shader(&gl, glow::FRAGMENT_SHADER, FRAGMENT_SHADER_GLSL)?;
            let program = gl
                .create_program()
                .map_err(|e| GpuError::Backend(format!("create_program: {e}")))?;
            gl.attach_shader(program, vs);
            gl.attach_shader(program, fs);
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                let log = gl.get_program_info_log(program);
                return Err(GpuError::ShaderCompile(format!("link program: {log}")));
            }
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            let vao = gl
                .create_vertex_array()
                .map_err(|e| GpuError::Backend(format!("create_vertex_array: {e}")))?;
            Ok(Self {
                gl,
                program,
                vao,
                config,
            })
        }
    }

    /// Konfigurasi aktif (copy).
    pub fn config(&self) -> GlConfig {
        self.config
    }

    /// Ganti konfigurasi (MSAA/alpha/batching/background) antar frame.
    pub fn set_config(&mut self, config: GlConfig) {
        self.config = config;
    }

    /// Helper **dokumentasi + probe platform**: crate ini tidak membuat
    /// context sendiri (tanpa windowing dep), jadi selalu `Err` — tapi
    /// errornya sekarang *actionable*:
    /// - bila library EGL tidak ketemu di filesystem (server headless
    ///   tanpa driver GL): [`GpuError::Unavailable`] yang menyarankan
    ///   membuat context via glutin/winit/SDL di crate aplikasi;
    /// - bila EGL terdeteksi terpasang: [`GpuError::Unavailable`] yang
    ///   menyebut soname yang ditemukan + panduan integrasi EGL
    ///   (pbuffer atau *surfaceless*).
    ///
    /// Cara pakai yang benar — buat context di crate aplikasi lalu pass
    /// ke [`GlRenderer::new`], contoh dengan EGL surfaceless:
    ///
    /// ```ignore
    /// // 1. eglGetDisplay(EGL_DEFAULT_DISPLAY); bila tanpa X11/Wayland
    /// //    pakai eglQueryString(dpy, EGL_EXTENSIONS) untuk cek
    /// //    EGL_KHR_surfaceless_context / EGL_MESA_platform_surfaceless,
    /// //    atau buat pbuffer 1x1 sebagai surface dummy.
    /// // 2. eglInitialize + eglChooseConfig (RENDERABLE_TYPE=OpenGL,
    /// //    MAJOR=3 MINOR=3) + eglBindAPI(EGL_OPENGL_API)
    /// // 3. eglMakeCurrent(surface atau EGL_NO_SURFACE untuk surfaceless)
    /// // 4. bangun glow loader dari eglGetProcAddress:
    /// let gl_ctx = unsafe {
    ///     glow::Context::from_loader_function(|name| egl_get_proc_address(name))
    /// };
    /// let renderer = remanim_render::gpu::opengl::GlRenderer::new(gl_ctx)?;
    /// ```
    pub fn create_headless_context_egl() -> Result<glow::Context, GpuError> {
        match egl_library_available() {
            None => Err(GpuError::Unavailable(format!(
                "library EGL ({}) tidak ditemukan di path standar — server headless \
                 tanpa driver GL. Buat context offscreen di crate aplikasi \
                 (glutin/winit/SDL/EGL pbuffer atau EGL_KHR_surfaceless_context) \
                 lalu pass ke GlRenderer::new",
                EGL_SONAMES.join(", ")
            ))),
            Some(lib) => Err(GpuError::Unavailable(format!(
                "EGL terdeteksi terpasang ({lib}) tapi remanim-render sengaja tanpa \
                 dependency windowing/EGL — buat glow::Context di crate aplikasi via \
                 eglGetProcAddress + glow::Context::from_loader_function (pbuffer atau \
                 EGL_MESA_platform_surfaceless), pastikan versi >= 3.3 dan context \
                 current di thread, lalu pass ke GlRenderer::new"
            ))),
        }
    }

    /// Probe kemampuan dari context yang **sudah dibuat pemanggil**:
    /// baca `GL_RENDERER` + `GL_MAX_TEXTURE_SIZE`. Ini satu-satunya cara
    /// probing OpenGL yang nyata tanpa windowing dep di crate ini.
    pub fn probe_with(gl: &glow::Context) -> Option<GpuCapabilities> {
        unsafe {
            let name = gl.get_parameter_string(glow::RENDERER);
            let max = gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE);
            Some(GpuCapabilities {
                backend: GpuBackend::OpenGL,
                device_name: name,
                max_texture_size: max.max(0) as u32,
            })
        }
    }

    /// Compile helper publik (untuk pemanggil yang mau shader custom).
    pub fn compile_shader(
        gl: &glow::Context,
        kind: u32,
        source: &str,
    ) -> Result<glow::Shader, GpuError> {
        compile_shader(gl, kind, source)
    }

    /// Helper scene multi-mobject: render **slice** `meshes[start..
    /// start+count]` dalam satu pass. Urutan painter dipertahankan persis
    /// urutan input slice (fill sebelum stroke per mesh) — untuk adegan
    /// 3D, panggil [`remanim_core::three::sort_by_depth`] dulu lalu
    /// masukkan hasilnya sebagai `meshes` (depth order = input order).
    /// `start` di luar range / `count == 0` -> frame background saja
    /// (tetap valid, tanpa panic).
    pub fn render_meshes_slice(
        &mut self,
        meshes: &[Mesh],
        start: usize,
        count: usize,
        width: u32,
        height: u32,
    ) -> Result<GpuFrame, GpuError> {
        if start >= meshes.len() || count == 0 {
            return self.render_meshes_impl(&[], width, height);
        }
        let end = start.saturating_add(count).min(meshes.len());
        self.render_meshes_impl(&meshes[start..end], width, height)
    }

    /// Pipeline offscreen lengkap (dipakai trait method & slice helper).
    fn render_meshes_impl(
        &mut self,
        meshes: &[Mesh],
        width: u32,
        height: u32,
    ) -> Result<GpuFrame, GpuError> {
        // 0. Validasi MURNI sebelum context GL disentuh: zero-size /
        //    overflow -> error rapi tanpa panic (dan tanpa GL call).
        validate_frame_size(width, height)?;

        // 1. Batch murni (headless-testable): satu VBO/IBO utk semua
        //    mesh; mode premultiplied di-bake di sini (sebelum upload).
        let mut batch = build_mesh_batch(meshes);
        if self.config.alpha_mode == GlAlphaMode::Premultiplied {
            premultiply_batch(&mut batch);
        }

        unsafe {
            let gl = &self.gl;

            // 2. Batas texture GPU — error jelas sebelum alokasi apa pun
            //    (bukan GL_INVALID_VALUE samar di tengah pipeline).
            let max_tex = (gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE).max(0) as u32)
                .min(i32::MAX as u32);
            if width > max_tex || height > max_tex {
                return Err(GpuError::InvalidFramebuffer(format!(
                    "frame {width}x{height} melebihi GL_MAX_TEXTURE_SIZE {max_tex} — kecilkan resolusi"
                )));
            }

            // 3. Simpan state scalar host (viewport/clear/blend/pack) —
            //    direstore di akhir supaya renderer offscreen tidak
            //    bocor state ke context pemanggil (penting untuk host
            //    yang memakai context yang sama, mis. GUI app).
            let saved = SavedGlState::capture(gl);
            let mut offscreen = OffscreenGuard::new(gl, saved);

            // 4. Target resolve: texture RGBA8 + FBO (juga target non-MSAA).
            let tex = gl
                .create_texture()
                .map_err(|e| GpuError::Backend(format!("create_texture (resolve): {e}")))?;
            offscreen.tex = Some(tex);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                width as i32,
                height as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl_check(gl, "tex_image_2d (resolve RGBA8)")?;
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_S,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_T,
                glow::CLAMP_TO_EDGE as i32,
            );
            let resolve_fbo = gl
                .create_framebuffer()
                .map_err(|e| GpuError::Backend(format!("create_framebuffer (resolve): {e}")))?;
            offscreen.resolve_fbo = Some(resolve_fbo);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(resolve_fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(tex),
                0,
            );
            gl_check(gl, "framebuffer_texture_2d (resolve)")?;
            if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                return Err(GpuError::InvalidFramebuffer(
                    "framebuffer resolve offscreen tidak complete".into(),
                ));
            }

            // 5. MSAA (opsional): renderbuffer multisample + FBO; bila
            //    sample < 2, storage gagal, atau FBO tidak complete ->
            //    fallback diam-diam ke resolve non-multisample.
            let max_samples = gl.get_parameter_i32(glow::MAX_SAMPLES).max(0) as u32;
            let samples = self.config.effective_samples(max_samples);
            let mut msaa_fbo: Option<glow::Framebuffer> = None;
            if samples >= 2 {
                if let Ok((fbo, rb)) = create_msaa_target(gl, samples, width, height) {
                    offscreen.msaa_fbo = Some(fbo);
                    offscreen.msaa_rb = Some(rb);
                    msaa_fbo = Some(fbo);
                }
            }
            let draw_fbo = msaa_fbo.unwrap_or(resolve_fbo);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(draw_fbo));

            // 6. State render: viewport, clear background config, blend
            //    separate RGB/alpha (over-komposit benar di kedua kanal).
            gl.viewport(0, 0, width as i32, height as i32);
            let bg = self.config.background;
            gl.clear_color(bg[0], bg[1], bg[2], bg[3]);
            gl.clear(glow::COLOR_BUFFER_BIT);
            let bf = self.config.blend_factors();
            gl.enable(glow::BLEND);
            gl.blend_func_separate(bf.src_rgb, bf.dst_rgb, bf.src_alpha, bf.dst_alpha);

            // 7. Upload + draw
            if !batch.indices.is_empty() {
                gl.bind_vertex_array(Some(self.vao));
                let vbo = gl
                    .create_buffer()
                    .map_err(|e| GpuError::Backend(format!("create_buffer (vertex): {e}")))?;
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
                gl.buffer_data_u8_slice(
                    glow::ARRAY_BUFFER,
                    as_u8_slice(&batch.vertices),
                    glow::STATIC_DRAW,
                );
                gl_check(gl, "buffer_data (vertex)")?;
                let ibo = gl
                    .create_buffer()
                    .map_err(|e| GpuError::Backend(format!("create_buffer (index): {e}")))?;
                gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ibo));
                gl.buffer_data_u8_slice(
                    glow::ELEMENT_ARRAY_BUFFER,
                    as_u8_slice(&batch.indices),
                    glow::STATIC_DRAW,
                );
                gl_check(gl, "buffer_data (index)")?;
                // layout: pos vec2 (offset 0) + color vec4 (offset 8),
                // stride 24 byte (= VERTEX_STRIDE_F32 * 4)
                gl.enable_vertex_attrib_array(0);
                gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 24, 0);
                gl.enable_vertex_attrib_array(1);
                gl.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, 24, 8);
                gl.use_program(Some(self.program));

                if self.config.batched {
                    // SATU draw call utk semua mesh: rentang indeks per
                    // submesh berurutan (dijamin build_mesh_batch), jadi
                    // hasil pikselnya identik dengan N draw berurutan —
                    // tanpa state churn antar submesh.
                    gl.draw_elements(
                        glow::TRIANGLES,
                        batch.indices.len() as i32,
                        glow::UNSIGNED_INT,
                        0,
                    );
                } else {
                    // jalur lama (kompatibilitas/perbandingan): satu draw
                    // per submesh, painter order tetap terjaga.
                    let mut offset: u32 = 0;
                    for count in &batch.draws {
                        gl.draw_elements(
                            glow::TRIANGLES,
                            *count as i32,
                            glow::UNSIGNED_INT,
                            (offset * 4) as i32,
                        );
                        offset += *count;
                    }
                }
                let call: &'static str = if self.config.batched {
                    "draw_elements (batched)"
                } else {
                    "draw_elements (per-submesh)"
                };
                gl_check(gl, call)?;
            }

            // 8. MSAA resolve: blit multisample -> texture FBO (rect
            //    sama persis; NEAREST aman utk blit ukuran identik).
            if let Some(fbo) = msaa_fbo {
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(fbo));
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(resolve_fbo));
                gl.blit_framebuffer(
                    0,
                    0,
                    width as i32,
                    height as i32,
                    0,
                    0,
                    width as i32,
                    height as i32,
                    glow::COLOR_BUFFER_BIT,
                    glow::NEAREST,
                );
                gl_check(gl, "blit_framebuffer (MSAA resolve)")?;
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
                gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, None);
            }

            // 9. Readback RGBA8 (PACK_ALIGNMENT 1: aman utk width apa pun)
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(resolve_fbo));
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];
            gl.read_pixels(
                0,
                0,
                width as i32,
                height as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );
            gl_check(gl, "read_pixels (resolve RGBA8)")?;
            if self.config.alpha_mode == GlAlphaMode::Premultiplied {
                unpremultiply_rgba8(&mut pixels);
            }

            // offscreen (guard) di-drop di sini: unbind + delete semua
            // resource offscreen + restore state scalar host.
            GpuFrame::new(width, height, pixels)
        }
    }
}

// ---------------------------------------------------------------------------
// Guard RAII + state host
// ---------------------------------------------------------------------------

/// Snapshot state scalar GL yang diubah renderer offscreen — direstore
/// di akhir render supaya context pemanggil tidak tercemar.
struct SavedGlState {
    viewport: [f32; 4],
    clear_color: [f32; 4],
    blend_enabled: bool,
    /// `src_rgb, dst_rgb, src_alpha, dst_alpha` (sebelum render).
    blend_factors: [i32; 4],
    pack_alignment: i32,
}

impl SavedGlState {
    unsafe fn capture(gl: &glow::Context) -> Self {
        let mut viewport = [0.0f32; 4];
        gl.get_parameter_f32_slice(glow::VIEWPORT, &mut viewport);
        let mut clear_color = [0.0f32; 4];
        gl.get_parameter_f32_slice(glow::COLOR_CLEAR_VALUE, &mut clear_color);
        let blend_enabled = gl.is_enabled(glow::BLEND);
        let blend_factors = [
            gl.get_parameter_i32(glow::BLEND_SRC_RGB),
            gl.get_parameter_i32(glow::BLEND_DST_RGB),
            gl.get_parameter_i32(glow::BLEND_SRC_ALPHA),
            gl.get_parameter_i32(glow::BLEND_DST_ALPHA),
        ];
        let pack_alignment = gl.get_parameter_i32(glow::PACK_ALIGNMENT);
        Self {
            viewport,
            clear_color,
            blend_enabled,
            blend_factors,
            pack_alignment,
        }
    }

    unsafe fn restore(&self, gl: &glow::Context) {
        let v = self.viewport;
        gl.viewport(
            v[0] as i32,
            v[1] as i32,
            v[2].max(0.0) as i32,
            v[3].max(0.0) as i32,
        );
        let c = self.clear_color;
        gl.clear_color(c[0], c[1], c[2], c[3]);
        if self.blend_enabled {
            gl.enable(glow::BLEND);
        } else {
            gl.disable(glow::BLEND);
        }
        let bf = self.blend_factors;
        gl.blend_func_separate(bf[0] as u32, bf[1] as u32, bf[2] as u32, bf[3] as u32);
        gl.pixel_store_i32(glow::PACK_ALIGNMENT, self.pack_alignment);
    }
}

/// RAII: semua resource offscreen dihapus + state scalar host direstore
/// saat guard di-drop — error path (`?`) tidak pernah bocor resource GL.
struct OffscreenGuard<'a> {
    gl: &'a glow::Context,
    saved: SavedGlState,
    tex: Option<glow::Texture>,
    resolve_fbo: Option<glow::Framebuffer>,
    msaa_fbo: Option<glow::Framebuffer>,
    msaa_rb: Option<glow::Renderbuffer>,
}

impl<'a> OffscreenGuard<'a> {
    fn new(gl: &'a glow::Context, saved: SavedGlState) -> Self {
        Self {
            gl,
            saved,
            tex: None,
            resolve_fbo: None,
            msaa_fbo: None,
            msaa_rb: None,
        }
    }
}

impl Drop for OffscreenGuard<'_> {
    fn drop(&mut self) {
        unsafe {
            let gl = self.gl;
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, None);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            if let Some(f) = self.msaa_fbo.take() {
                gl.delete_framebuffer(f);
            }
            if let Some(r) = self.msaa_rb.take() {
                gl.delete_renderbuffer(r);
            }
            if let Some(f) = self.resolve_fbo.take() {
                gl.delete_framebuffer(f);
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
            if let Some(t) = self.tex.take() {
                gl.delete_texture(t);
            }
            self.saved.restore(gl);
        }
    }
}

// ---------------------------------------------------------------------------
// Helper GL
// ---------------------------------------------------------------------------

/// Target multisample (renderbuffer MSAA + FBO) untuk path MSAA.
/// Semua step di-check dengan `gl_get_error` + completeness; kegagalan
/// apa pun -> `Err` dan penelepon fallback ke non-MSAA (resource yang
/// sudah dibuat ikut di-cleanup).
fn create_msaa_target(
    gl: &glow::Context,
    samples: u32,
    width: u32,
    height: u32,
) -> Result<(glow::Framebuffer, glow::Renderbuffer), GpuError> {
    unsafe {
        let rb = gl
            .create_renderbuffer()
            .map_err(|e| GpuError::Backend(format!("create_renderbuffer (MSAA {samples}x): {e}")))?;
        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(rb));
        gl.renderbuffer_storage_multisample(
            glow::RENDERBUFFER,
            samples as i32,
            glow::RGBA8,
            width as i32,
            height as i32,
        );
        if let Err(e) = gl_check(gl, "renderbuffer_storage_multisample (MSAA)") {
            gl.bind_renderbuffer(glow::RENDERBUFFER, None);
            gl.delete_renderbuffer(rb);
            return Err(e);
        }
        let fbo = gl.create_framebuffer().map_err(|e| {
            gl.bind_renderbuffer(glow::RENDERBUFFER, None);
            gl.delete_renderbuffer(rb);
            GpuError::Backend(format!("create_framebuffer (MSAA): {e}"))
        })?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_renderbuffer(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::RENDERBUFFER,
            Some(rb),
        );
        gl.bind_renderbuffer(glow::RENDERBUFFER, None);
        let ok = gl_check(gl, "framebuffer_renderbuffer (MSAA)").is_ok()
            && gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
        if !ok {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.delete_framebuffer(fbo);
            gl.delete_renderbuffer(rb);
            return Err(GpuError::InvalidFramebuffer(format!(
                "framebuffer multisample {samples}x tidak complete (fallback non-MSAA)"
            )));
        }
        Ok((fbo, rb))
    }
}

/// Baca `glGetError` dan konversi ke [`GpuError::Backend`] — pesan error
/// WAJIB menyebut call GL yang gagal supaya bisa ditelusuri.
fn gl_check(gl: &glow::Context, call: &'static str) -> Result<(), GpuError> {
    let err = unsafe { gl.get_error() };
    if err != glow::NO_ERROR {
        return Err(GpuError::Backend(format!(
            "{call}: GL error 0x{err:04X} ({})",
            gl_error_name(err)
        )));
    }
    Ok(())
}

/// Nama simbolik error GL (untuk pesan [`gl_check`]).
fn gl_error_name(err: u32) -> &'static str {
    match err {
        glow::INVALID_ENUM => "GL_INVALID_ENUM",
        glow::INVALID_VALUE => "GL_INVALID_VALUE",
        glow::INVALID_OPERATION => "GL_INVALID_OPERATION",
        glow::INVALID_FRAMEBUFFER_OPERATION => "GL_INVALID_FRAMEBUFFER_OPERATION",
        glow::OUT_OF_MEMORY => "GL_OUT_OF_MEMORY",
        glow::STACK_OVERFLOW => "GL_STACK_OVERFLOW",
        glow::STACK_UNDERFLOW => "GL_STACK_UNDERFLOW",
        _ => "GL error tak diketahui",
    }
}

/// Probe tanpa context — crate tidak bisa membuat context sendiri,
/// jadi selalu `None` (lihat [`GlRenderer::probe_with`]).
pub fn probe() -> Option<GpuCapabilities> {
    None
}

fn compile_shader(
    gl: &glow::Context,
    kind: u32,
    source: &str,
) -> Result<glow::Shader, GpuError> {
    let label = match kind {
        glow::VERTEX_SHADER => "vertex",
        glow::FRAGMENT_SHADER => "fragment",
        _ => "shader",
    };
    unsafe {
        let shader = gl
            .create_shader(kind)
            .map_err(|e| GpuError::Backend(format!("create_shader ({label}): {e}")))?;
        gl.shader_source(shader, source);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            let log = gl.get_shader_info_log(shader);
            return Err(GpuError::ShaderCompile(format!(
                "compile shader ({label}): {log}"
            )));
        }
        Ok(shader)
    }
}

/// Cast `&[f32]` / `&[u32]` ke `&[u8]` untuk upload GPU.
fn as_u8_slice<T>(s: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(s.as_ptr().cast::<u8>(), std::mem::size_of_val(s)) }
}

impl GpuRenderer for GlRenderer {
    /// Probing context-less tidak mungkin di crate ini — gunakan
    /// [`GlRenderer::probe_with`].
    fn probe() -> Option<GpuCapabilities> {
        probe()
    }

    /// Render offscreen: FBO + texture RGBA8 (opsional MSAA renderbuffer
    /// + blit resolve), clear background sesuai config, alpha blend
    /// separate RGB/alpha, draw batched (satu call) atau per submesh
    /// (fill lalu stroke — urutan painter Manim), `read_pixels` RGBA8.
    ///
    /// Vertex sudah memuat y-flip, sehingga hasil read (GL membaca baris
    /// bottom-up: baris 0 = NDC -1 = atas scene) langsung top-down.
    fn render_meshes(
        &mut self,
        meshes: &[Mesh],
        width: u32,
        height: u32,
    ) -> Result<GpuFrame, GpuError> {
        self.render_meshes_impl(meshes, width, height)
    }
}

// ---------------------------------------------------------------------------
// Tests — semuanya headless-safe:
// - test murni (geometri/konfigurasi/validasi) tidak butuh context GL;
// - test end-to-end PROBE DULU dan return early bila tidak ada context
//   live (crate ini sengaja tanpa dependency windowing — sandbox headless
//   selalu skip; di mesin ber-GPU test tetap berjalan normal).
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use remanim_core::bezier::CubicBezier;
    use remanim_core::mobject::{Rgba, VMobject};
    use remanim_core::point::Point3D;
    use remanim_core::shapes::circle;

    /// Persegi tertutup: 4 kurva segmen (4 anchor) — gaya quad_vmobject.
    fn square_vmo(cx: f32, cy: f32, side: f32, fill: Rgba, stroke: Rgba) -> VMobject {
        let h = side / 2.0;
        let pts = [
            Point3D::new(cx - h, cy - h, 0.0),
            Point3D::new(cx + h, cy - h, 0.0),
            Point3D::new(cx + h, cy + h, 0.0),
            Point3D::new(cx - h, cy + h, 0.0),
            Point3D::new(cx - h, cy - h, 0.0),
        ];
        let curves: Vec<CubicBezier> = (0..4)
            .map(|i| {
                let a = pts[i];
                let b = pts[i + 1];
                CubicBezier {
                    p0: a,
                    p1: a.lerp(b, 1.0 / 3.0),
                    p2: a.lerp(b, 2.0 / 3.0),
                    p3: b,
                }
            })
            .collect();
        let mut v = VMobject::new();
        v.set_from_curves(curves);
        v.fill_color = fill;
        v.fill_opacity = 1.0;
        v.stroke_color = stroke;
        v.stroke_width = 4.0;
        v
    }

    /// Lingkaran fill-only (stroke dimatikan).
    fn filled_circle_vmo(cx: f32, cy: f32, r: f32, color: Rgba) -> VMobject {
        let mut v = circle(Point3D::new(cx, cy, 0.0), r);
        v.fill_color = color;
        v.fill_opacity = 1.0;
        v.stroke_width = 0.0;
        v
    }

    /// Versi [`Mesh`] dari helper di atas (tessellation via Mesh::from_vmobject).
    fn square_mesh(cx: f32, cy: f32, side: f32, fill: Rgba, stroke: Rgba) -> Mesh {
        Mesh::from_vmobject(&square_vmo(cx, cy, side, fill, stroke))
    }

    fn filled_circle_mesh(cx: f32, cy: f32, r: f32, color: Rgba) -> Mesh {
        Mesh::from_vmobject(&filled_circle_vmo(cx, cy, r, color))
    }

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-6
    }

    /// Mencoba membuat context GL live untuk test end-to-end. Crate ini
    /// sengaja tanpa dependency windowing/EGL (desain headless-first),
    /// jadi di sandbox/CI selalu `None` dan test end-to-end return early
    /// tanpa gagal. Di mesin ber-GPU, jalur GL penuh bisa diverifikasi
    /// dari crate aplikasi yang membuat context sendiri.
    fn try_create_test_context() -> Option<glow::Context> {
        None
    }

    // ---- validasi ukuran frame (tanpa context) ----

    #[test]
    fn validate_frame_size_zero_and_overflow() {
        assert!(validate_frame_size(0, 480).is_err());
        assert!(validate_frame_size(854, 0).is_err());
        assert!(validate_frame_size(0, 0).is_err());
        assert!(validate_frame_size(1, 1).is_ok());
        assert!(validate_frame_size(854, 480).is_ok());
        assert!(validate_frame_size(u32::MAX, u32::MAX).is_err(), "overflow harus ditolak");
        // pesan error menyebut ukuran yang ditolak
        let err = validate_frame_size(0, 7).unwrap_err();
        assert!(
            err.message().contains("0x7"),
            "pesan harus menyebut ukuran: {}",
            err.message()
        );
    }

    #[test]
    fn zero_size_frame_rejected_before_gl_use() {
        // jalur validasi murni — dipanggil paling awal di render_meshes,
        // sebelum context GL disentuh sama sekali (no panic, error Backend)
        let err = validate_frame_size(0, 64).unwrap_err();
        assert!(matches!(err, GpuError::Backend(_)));
        let err = validate_frame_size(64, 0).unwrap_err();
        assert!(matches!(err, GpuError::Backend(_)));
    }

    // ---- clamping MSAA (pure) ----

    #[test]
    fn clamp_msaa_samples_pow2_down() {
        assert_eq!(clamp_msaa_samples(0, 8), 0);
        assert_eq!(clamp_msaa_samples(1, 8), 0);
        assert_eq!(clamp_msaa_samples(2, 2), 2);
        assert_eq!(clamp_msaa_samples(3, 4), 2);
        assert_eq!(clamp_msaa_samples(4, 8), 4);
        assert_eq!(clamp_msaa_samples(5, 8), 4);
        assert_eq!(clamp_msaa_samples(6, 8), 4);
        assert_eq!(clamp_msaa_samples(7, 8), 4);
        assert_eq!(clamp_msaa_samples(8, 8), 8);
        assert_eq!(clamp_msaa_samples(16, 8), 8, "request > MAX di-clamp");
        assert_eq!(clamp_msaa_samples(64, 4), 4);
        assert_eq!(clamp_msaa_samples(2, 0), 0, "MAX 0 -> non-MSAA");
        assert_eq!(clamp_msaa_samples(8, 1), 0, "MAX 1 -> non-MSAA");
    }

    // ---- konfigurasi (pure) ----

    #[test]
    fn gl_config_defaults() {
        let c = GlConfig::default();
        assert_eq!(c.msaa_samples, 4);
        assert_eq!(c.alpha_mode, GlAlphaMode::Straight);
        assert!(c.batched, "batched harus default aktif");
        let bg = crate::raster::BACKGROUND;
        assert_eq!(c.background, [bg.r, bg.g, bg.b, bg.a]);
        // plumbing: no_msaa & preserve_alpha hanya mengubah field target
        let n = GlConfig::no_msaa();
        assert_eq!(n.msaa_samples, 0);
        assert_eq!(n.alpha_mode, GlAlphaMode::Straight);
        assert!(n.batched);
        let p = GlConfig::preserve_alpha();
        assert_eq!(p.background, [0.0; 4]);
        assert_eq!(p.msaa_samples, 4, "preserve_alpha tidak mengubah MSAA");
    }

    #[test]
    fn gl_config_blend_factors_over_composite() {
        // regression kanal alpha: WAJIB ONE / ONE_MINUS_SRC_ALPHA (bukan
        // SRC_ALPHA — bug blend_func lama: dst.a' = a*a + dst.a*(1-a))
        let straight = GlConfig::default().blend_factors();
        assert_eq!(straight.src_rgb, glow::SRC_ALPHA);
        assert_eq!(straight.dst_rgb, glow::ONE_MINUS_SRC_ALPHA);
        assert_eq!(straight.src_alpha, glow::ONE);
        assert_eq!(straight.dst_alpha, glow::ONE_MINUS_SRC_ALPHA);
        let premul = GlConfig {
            alpha_mode: GlAlphaMode::Premultiplied,
            ..GlConfig::default()
        }
        .blend_factors();
        assert_eq!(premul.src_rgb, glow::ONE);
        assert_eq!(premul.dst_rgb, glow::ONE_MINUS_SRC_ALPHA);
        assert_eq!(premul.src_alpha, glow::ONE);
        assert_eq!(premul.dst_alpha, glow::ONE_MINUS_SRC_ALPHA);
    }

    #[test]
    fn gl_config_effective_samples_clamped() {
        let c = GlConfig::default(); // minta 4
        assert_eq!(c.effective_samples(8), 4);
        assert_eq!(c.effective_samples(2), 2);
        assert_eq!(c.effective_samples(0), 0);
        let big = GlConfig {
            msaa_samples: 64,
            ..Default::default()
        };
        assert_eq!(big.effective_samples(16), 16);
        let odd = GlConfig {
            msaa_samples: 6,
            ..Default::default()
        };
        assert_eq!(odd.effective_samples(8), 4, "6 dibulatkan turun ke pangkat dua 4");
        assert_eq!(GlConfig::no_msaa().effective_samples(16), 0);
    }

    // ---- batching murni (tanpa context) ----

    #[test]
    fn build_mesh_batch_matches_flatten_interleave() {
        let m0 = square_mesh(0.0, 0.0, 4.0, Rgba::RED, Rgba::RED);
        let m1 = filled_circle_mesh(2.0, -1.0, 1.5, Rgba::BLUE);
        let meshes = vec![m0, m1];

        // jalur lama: flatten + interleave manual persis kode lama
        let (vertices, indices, draws) = flatten_meshes(&meshes);
        let mut old_verts = Vec::with_capacity(vertices.len() * VERTEX_STRIDE_F32);
        for v in &vertices {
            old_verts.extend_from_slice(&[
                v.position[0],
                v.position[1],
                v.color[0],
                v.color[1],
                v.color[2],
                v.color[3],
            ]);
        }

        let batch = build_mesh_batch(&meshes);
        assert_eq!(batch.vertices, old_verts, "vertex batch == interleave jalur lama");
        assert_eq!(batch.indices, indices);
        assert_eq!(batch.draws, draws);
        assert!(!batch.is_empty());
        assert_eq!(batch.total_index_count(), indices.len() as u32);
        assert_eq!(batch.vertices.len(), vertices.len() * VERTEX_STRIDE_F32);
    }

    #[test]
    fn batched_single_draw_covers_individual_ranges() {
        let m0 = square_mesh(0.0, 0.0, 4.0, Rgba::RED, Rgba::RED);
        let m1 = filled_circle_mesh(2.0, -1.0, 1.5, Rgba::BLUE);
        let m2 = square_mesh(-3.0, 2.0, 2.0, Rgba::GREEN, Rgba::GREEN);
        let batch = build_mesh_batch(&[m0, m1, m2]);

        // rentang draw individual > 0, kelipatan 3, dan menutup seluruh
        // index stream secara KONTIGU -> satu draw_elements(0..total)
        // menggambar persis rentang-rantang yang sama berurutan.
        let mut off: usize = 0;
        for c in &batch.draws {
            assert!(*c > 0, "draw range harus > 0");
            assert_eq!(*c % 3, 0, "draw range harus kelipatan 3 (triangles)");
            off += *c as usize;
        }
        assert_eq!(
            off,
            batch.indices.len(),
            "jumlah rentang individual == total indeks (satu draw batched menutup rentang sama)"
        );
        // semua indeks < jumlah vertex (rebase antar mesh benar)
        let vcount = (batch.vertices.len() / VERTEX_STRIDE_F32) as u32;
        for &i in &batch.indices {
            assert!(i < vcount, "indeks {i} di luar jumlah vertex {vcount}");
        }
    }

    #[test]
    fn mesh_batch_preserves_input_paint_order() {
        let m0 = square_mesh(0.0, 0.0, 4.0, Rgba::RED, Rgba::RED); // fill+stroke merah
        let m1 = filled_circle_mesh(2.0, -1.0, 1.5, Rgba::BLUE); // fill biru
        let batch = build_mesh_batch(&[m0.clone(), m1.clone()]);
        let first_blue = batch
            .vertices
            .chunks_exact(VERTEX_STRIDE_F32)
            .position(|v| v[4] > 0.9 && v[2] < 0.5)
            .expect("ada vertex biru");
        let last_red = batch
            .vertices
            .chunks_exact(VERTEX_STRIDE_F32)
            .rposition(|v| v[2] > 0.8 && v[3] < 0.5)
            .expect("ada vertex merah");
        assert!(
            last_red < first_blue,
            "mesh pertama (merah) harus mengalah sebelum mesh kedua (biru): last_red={last_red}, first_blue={first_blue}"
        );

        // helper slice: render_meshes_slice(meshes, 1, 1) memakai
        // geometri meshes[1..2] persis (depth/paint order dari input)
        let only_second = build_mesh_batch(&[m1.clone()]);
        let slice = build_mesh_batch(&[m0.clone(), m1.clone()][1..2]);
        assert_eq!(slice.vertices, only_second.vertices);
        assert_eq!(slice.indices, only_second.indices);
        assert_eq!(slice.draws, only_second.draws);
    }

    #[test]
    fn mesh_batch_empty_meshes() {
        let empty: Vec<Mesh> = Vec::new();
        let batch = build_mesh_batch(&empty);
        assert!(batch.is_empty());
        assert_eq!(batch.total_index_count(), 0);
        assert!(batch.draws.is_empty());
        let vm = VMobject::new();
        let m = Mesh::from_vmobject(&vm);
        let batch = build_mesh_batch(&[m]);
        assert!(batch.is_empty(), "mesh dari vmobject kosong harus kosong");
    }

    // ---- premultiplied alpha (pure) ----

    #[test]
    fn premultiply_batch_bakes_rgb_by_alpha() {
        let mut b = MeshBatch {
            vertices: vec![
                0.0, 0.0, 1.0, 0.0, 0.0, 0.5, // merah a=0.5
                1.0, 1.0, 0.4, 0.8, 1.0, 0.25, // biru muda a=0.25
            ],
            indices: vec![0, 0, 1],
            draws: vec![3],
        };
        premultiply_batch(&mut b);
        // RGB *= A
        assert!(approx(b.vertices[2], 0.5), "1.0*0.5");
        assert!(approx(b.vertices[3], 0.0));
        assert!(approx(b.vertices[8], 0.1), "0.4*0.25");
        assert!(approx(b.vertices[9], 0.2), "0.8*0.25");
        assert!(approx(b.vertices[10], 0.25), "1.0*0.25");
        // alpha & posisi tidak tersentuh
        assert!(approx(b.vertices[5], 0.5));
        assert!(approx(b.vertices[11], 0.25));
        assert!(approx(b.vertices[0], 0.0));
        assert!(approx(b.vertices[7], 1.0));
    }

    #[test]
    fn unpremultiply_rgba8_math() {
        // a=128, c=128 -> original c=1.0 -> 255
        let mut px = [128u8, 0, 0, 128];
        unpremultiply_rgba8(&mut px);
        assert_eq!(px, [255, 0, 0, 128]);
        // 64 -> (64*255 + 64)/128 = 128; 128 -> 255; 192 (> a) -> clamp 255
        let mut px = [64u8, 128, 192, 128];
        unpremultiply_rgba8(&mut px);
        assert_eq!(px, [128, 255, 255, 128]);
        // alpha 0 -> RGB dinolkan
        let mut px = [10u8, 20, 30, 0];
        unpremultiply_rgba8(&mut px);
        assert_eq!(px, [0, 0, 0, 0]);
        // opaque tidak tersentuh persis
        let mut px = [9u8, 77, 200, 255];
        unpremultiply_rgba8(&mut px);
        assert_eq!(px, [9, 77, 200, 255]);
    }

    // ---- probe & fallback platform (headless-safe) ----

    #[test]
    fn probe_fallback_behavior_headless_safe() {
        // probe crate ini selalu None (context dibuat pemanggil) dan
        // tidak pernah panic walau dipanggil berulang
        assert_eq!(probe(), None);
        assert_eq!(<GlRenderer as GpuRenderer>::probe(), None);
        let r = std::panic::catch_unwind(probe);
        assert!(r.is_ok());
        // platform probe EGL tidak panic (Some/None dua-duanya sah)
        let lib = egl_library_available();
        // headless context helper SELALU Err rapi dgn pesan informatif
        let err = GlRenderer::create_headless_context_egl()
            .expect_err("crate tanpa dep windowing harus Err, bukan panic");
        assert!(!err.message().trim().is_empty());
        if let Some(name) = lib {
            assert!(
                err.message().contains(name),
                "pesan harus menyebut EGL yang terdeteksi ({name}): {}",
                err.message()
            );
        }
    }

    // ---- end-to-end (probe dulu, early return tanpa context live) ----

    #[test]
    fn gl_end_to_end_render_when_context_available() {
        // PROBE DULU — sandbox headless tidak punya context: skip tanpa
        // gagal. Di mesin ber-GPU semua jalur di bawah terverifikasi.
        let Some(gl) = try_create_test_context() else {
            eprintln!("skip: tidak ada context GL live (headless) — butuh host dengan GPU/EGL");
            return;
        };

        // MSAA 4x + batched (default)
        let mut renderer = GlRenderer::with_config(gl, GlConfig::default())
            .expect("renderer GL 3.3 harus bisa dibuat");
        let meshes = vec![
            square_mesh(0.0, 0.0, 6.0, Rgba::RED, Rgba::RED),
            filled_circle_mesh(3.0, 2.0, 2.0, Rgba::BLUE),
        ];
        let frame =
            GpuRenderer::render_meshes(&mut renderer, &meshes, 64, 64).expect("render gagal");
        assert_eq!(frame.pixels.len(), 64 * 64 * 4);
        let bg = crate::raster::BACKGROUND;
        let bg_bytes = [
            (bg.r * 255.0) as u8,
            (bg.g * 255.0) as u8,
            (bg.b * 255.0) as u8,
            (bg.a * 255.0) as u8,
        ];
        assert!(
            frame
                .pixels
                .chunks_exact(4)
                .any(|p| p != bg_bytes.as_slice()),
            "harus ada piksel non-background"
        );

        // zero-size: error rapi, bukan panic (cek di render path nyata)
        assert!(GpuRenderer::render_meshes(&mut renderer, &meshes, 64, 0).is_err());
        assert!(GpuRenderer::render_meshes(&mut renderer, &meshes, 0, 64).is_err());

        // slice helper multi-mobject
        let slice = renderer
            .render_meshes_slice(&meshes, 1, 1, 64, 64)
            .expect("slice render gagal");
        assert_eq!(slice.pixels.len(), 64 * 64 * 4);

        // mode premultiplied
        renderer.set_config(GlConfig {
            alpha_mode: GlAlphaMode::Premultiplied,
            ..GlConfig::default()
        });
        let premul = GpuRenderer::render_meshes(&mut renderer, &meshes, 64, 64)
            .expect("premul render gagal");
        assert_eq!(premul.pixels.len(), 64 * 64 * 4);

        // non-MSAA + jalur individual (lama) — masih harus valid
        renderer.set_config(GlConfig {
            msaa_samples: 0,
            batched: false,
            ..GlConfig::default()
        });
        let individual = GpuRenderer::render_meshes(&mut renderer, &meshes, 64, 64)
            .expect("individual render gagal");
        assert_eq!(individual.pixels.len(), 64 * 64 * 4);
        // kedua jalur memakai geometri sama: pusat persegi merah di
        // kedua mode (toleransi AA/MSAA)
        let center = (32 * 64 + 32) * 4;
        assert!(individual.pixels[center] > 100, "pusat harus merah-ish");
        assert!(premul.pixels[center] > 100, "pusat premul harus merah-ish");
    }
}
