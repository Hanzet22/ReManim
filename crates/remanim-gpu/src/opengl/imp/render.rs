//! `OpenGLRenderer` — konteks EGL persisten + FBO RGBA8 + pipeline render.
//! (Dipecah dari opengl.rs — perilaku verbatim, lihat mod.rs untuk gambaran.)

use glow::HasContext;
use remanim_core::mobject::VMobject;

use super::egl::EglCtx;
use super::ffi::GlApi;
use super::geom::{build_geometry, fs_source, ortho_matrix, vs_source};
use crate::backend::{GpuDeviceInfo, GpuError, GpuFrame, GpuFrameRenderer};

/// Renderer OpenGL headless: konteks EGL persisten + FBO RGBA8.
///
/// Konteks dibuat & dipakai pada thread yang sama (tidak `Send`);
/// `Drop` merapikan resource GL lalu teardown EGL dalam urutan aman.
pub struct OpenGLRenderer {
    /// Konteks glow. Ditaruh sebelum `egl` supaya kalau-kalau drop order
    /// relevan, konteks GL "mati" sebelum sesi EGL dibongkar.
    gl: glow::Context,
    egl: EglCtx,
    info: GpuDeviceInfo,
    width: u32,
    height: u32,
    program: glow::Program,
    u_ortho: glow::UniformLocation,
    u_color: glow::UniformLocation,
    a_pos: u32,
    vbo: glow::Buffer,
    fbo: glow::Framebuffer,
    color_tex: glow::Texture,
}

impl std::fmt::Debug for OpenGLRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenGLRenderer")
            .field("info", &self.info)
            .field("size", &(self.width, self.height))
            .field("api", &self.egl.api)
            .finish()
    }
}

impl OpenGLRenderer {
    /// Proba ketersediaan: buat konteks EGL headless sementara, baca
    /// GL_VERSION / GL_RENDERER / GL_VENDOR, lalu bongkar.
    /// Tidak panic bila libEGL tidak ada — return [`GpuError::Unavailable`].
    pub fn probe() -> Result<GpuDeviceInfo, GpuError> {
        // Sesi sekali pakai: Drop akan teardown EGL rapi saat keluar scope.
        let session = EglCtx::create()?;
        session.device_info()
    }

    /// Buat renderer dengan framebuffer `width x height` (pixel).
    /// Konteks EGL persisten: shader, VBO, dan FBO disiapkan sekali.
    pub fn new(width: u32, height: u32) -> Result<Self, GpuError> {
        if width == 0 || height == 0 {
            return Err(GpuError::Invalid("ukuran framebuffer harus > 0".into()));
        }
        let session = EglCtx::create()?;
        let info = session.device_info()?;
        let api = session.api;

        // SAFETY: konteks EGL sudah current di thread ini; loader memakai
        // eglGetProcAddress + fallback dlsym (RawEgl::load_gl_symbol).
        // GL_VERSION sudah divalidasi parse-able di create(), jadi `glow`
        // tidak akan panik.
        let gl = unsafe {
            let egl = &session.egl;
            glow::Context::from_loader_function(move |name: &str| egl.load_gl_symbol(api, name))
        };

        // Safeguard tambahan: pipeline butuh FBO core (GL 3.0 / ES 3.0).
        // Percobaan "desktop default" bisa mendarat di konteks lebih lama
        // tanpa ARB_framebuffer_object — glow akan panic saat memanggil
        // fungsi yang tidak dimuat; kita tolak lebih awal dengan error.
        let version = gl.version();
        let fbo_capable = version.major >= 3;
        if !fbo_capable {
            return Err(GpuError::Context(format!(
                "konteks GL {}.{} tidak mendukung FBO core (butuh GL 3.0 / ES 3.0)",
                version.major, version.minor
            )));
        }

        // SAFETY: konteks GL current; kegagalan apa pun dikembalikan
        // sebagai GpuError (semua resource parsial dibersihkan saat
        // EglCtx di-drop bersama context-nya).
        let (program, u_ortho, u_color, a_pos, vbo) = create_shader_pipeline(&gl, api)?;
        // SAFETY: konteks GL current; FBO kosong masih sah dibuat tanpa
        // attachment (texture dipasang di attach_color_texture).
        let fbo = unsafe {
            gl.create_framebuffer()
                .map_err(|e| GpuError::Context(format!("create_framebuffer gagal: {e}")))?
        };
        let color_tex = attach_color_texture(&gl, fbo, width, height)?;

        Ok(Self {
            gl,
            egl: session,
            info,
            width,
            height,
            program,
            u_ortho,
            u_color,
            a_pos,
            vbo,
            fbo,
            color_tex,
        })
    }

    /// Set warna uniform fragment (straight alpha).
    fn set_color(&self, r: f32, g: f32, b: f32, a: f32) {
        // SAFETY: konteks GL current (thread pembuat); uniform valid.
        unsafe { self.gl.uniform_4_f32(Some(&self.u_color), r, g, b, a) };
    }

    /// Upload vertices + satu draw call. `verts` = pasangan (x, y) pixel.
    fn draw_vertices(&self, verts: &[f32], mode: u32) -> Result<(), GpuError> {
        if verts.is_empty() {
            return Ok(());
        }
        debug_assert_eq!(verts.len() % 2, 0);
        // SAFETY: konteks current; slice f32 POD tanpa padding sehingga
        // dipandang sebagai u8 aman (panjang = len*4, alignment u8 = 1).
        unsafe {
            let bytes =
                std::slice::from_raw_parts(verts.as_ptr().cast::<u8>(), verts.len() * 4);
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            self.gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::DYNAMIC_DRAW);
            self.gl.vertex_attrib_pointer_f32(self.a_pos, 2, glow::FLOAT, false, 0, 0);
            self.gl.enable_vertex_attrib_array(self.a_pos);
            self.gl.draw_arrays(mode, 0, (verts.len() / 2) as i32);
        }
        Ok(())
    }

    /// Gambar satu VMobject (fill dulu, lalu stroke) lalu recurse
    /// children — urutan DFS identik raster.rs.
    fn draw_vmobject(&self, v: &VMobject) -> Result<(), GpuError> {
        if !v.points().is_empty() {
            let geom = build_geometry(v, self.width);
            // FILL dulu (di bawah) — warna fill_color * fill_opacity.
            if v.fill_opacity > 0.0 {
                let a = v.fill_color.a * v.fill_opacity;
                if a > 0.0 && !geom.fill.is_empty() {
                    self.set_color(v.fill_color.r, v.fill_color.g, v.fill_color.b, a);
                    self.draw_vertices(&geom.fill, glow::TRIANGLES)?;
                }
            }
            // STROKE di atas fill — warna stroke_color * stroke_opacity;
            // lebar garis = stroke_width PIXEL (tidak diskalakan resolusi,
            // konvensi ManimCE). GL meng-clamp ke [min, max] driver.
            if v.stroke_width > 0.0 && v.stroke_opacity > 0.0 {
                let a = v.stroke_color.a * v.stroke_opacity;
                if a > 0.0 {
                    self.set_color(v.stroke_color.r, v.stroke_color.g, v.stroke_color.b, a);
                    // SAFETY: konteks current; lebar >= 0.
                    unsafe { self.gl.line_width(v.stroke_width) };
                    for strip in &geom.strokes {
                        let flat: Vec<f32> =
                            strip.iter().flat_map(|&(x, y)| [x, y]).collect();
                        self.draw_vertices(&flat, glow::LINE_STRIP)?;
                    }
                }
            }
        }
        for sub in &v.submobjects {
            self.draw_vmobject(sub)?;
        }
        Ok(())
    }

    /// Baca isi FBO -> [`GpuFrame`] (flip baris bottom-up -> atas ke bawah).
    fn read_back(&self) -> Result<GpuFrame, GpuError> {
        let (w, h) = (self.width, self.height);
        let len = GpuFrame::expected_len(w, h);
        let mut bottom_up = vec![0u8; len];
        // SAFETY: konteks current; buffer cukup untuk w*h*4 (RGBA8).
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            self.gl.read_pixels(
                0,
                0,
                w as i32,
                h as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut bottom_up)),
            );
        }
        // Flip: baris 0 readback = baris TERAKHIR gambar.
        let stride = w as usize * 4;
        let mut rgba = vec![0u8; len];
        for row in 0..h as usize {
            let src = (h as usize - 1 - row) * stride;
            rgba[row * stride..(row + 1) * stride]
                .copy_from_slice(&bottom_up[src..src + stride]);
        }
        Ok(GpuFrame {
            width: w,
            height: h,
            rgba,
        })
    }
}

impl GpuFrameRenderer for OpenGLRenderer {
    fn info(&self) -> &GpuDeviceInfo {
        &self.info
    }

    fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Realokasi texture warna (FBO dipertahankan, attachment diganti).
    fn resize(&mut self, width: u32, height: u32) -> Result<(), GpuError> {
        if width == 0 || height == 0 {
            return Err(GpuError::Invalid("ukuran framebuffer harus > 0".into()));
        }
        // SAFETY: konteks current (thread pembuat).
        let new_tex = unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, None);
            self.gl.delete_texture(self.color_tex);
            attach_color_texture(&self.gl, self.fbo, width, height)?
        };
        self.color_tex = new_tex;
        self.width = width;
        self.height = height;
        Ok(())
    }

    /// Render frame 2D: clear background hitam opaque (paritas
    /// `BACKGROUND` raster.rs), gambar semua vmobject, readback.
    fn render_frame(&mut self, vmobjects: &[VMobject]) -> Result<GpuFrame, GpuError> {
        // SAFETY: konteks current (thread pembuat); blending didisable
        // depth test sehingga urutan draw menentukan hasil (painter's).
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            self.gl.viewport(0, 0, self.width as i32, self.height as i32);
            self.gl.clear_color(0.0, 0.0, 0.0, 1.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
            // Komposit straight alpha: rgb pakai SRC_ALPHA (over), alpha
            // akumulasi ke opaque (background selalu alpha 1).
            self.gl.enable(glow::BLEND);
            self.gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
            self.gl.use_program(Some(self.program));
            self.gl.uniform_matrix_4_f32_slice(
                Some(&self.u_ortho),
                false,
                &ortho_matrix(self.width, self.height),
            );
        }
        for v in vmobjects {
            self.draw_vmobject(v)?;
        }
        self.read_back()
    }

    /// Smoke test pipeline: clear ke warna solid (alpha 1) lalu baca balik.
    fn clear_test(&mut self, r: f32, g: f32, b: f32) -> Result<GpuFrame, GpuError> {
        // SAFETY: konteks current (thread pembuat); clear bypass blending.
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            self.gl.viewport(0, 0, self.width as i32, self.height as i32);
            self.gl.clear_color(r, g, b, 1.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
        self.read_back()
    }
}

impl Drop for OpenGLRenderer {
    fn drop(&mut self) {
        // Kontrak glow::HasContext: konteks harus current saat resource
        // GL dibuang. Re-current defensif lalu hapus semua object; sisa
        // (bila ada) ikut musnah bersama destroy_context di EglCtx::drop.
        // SAFETY: konteks dibuat & hanya dipakai di thread ini; handle EGL
        // masih valid (field `egl` di-drop SETELAH body Drop selesai).
        unsafe {
            let e = &self.egl;
            let _ = (e.egl.make_current)(e.display, e.surface, e.surface, e.context);
            self.gl.delete_program(self.program);
            self.gl.delete_buffer(self.vbo);
            self.gl.delete_texture(self.color_tex);
            self.gl.delete_framebuffer(self.fbo);
        }
    }
}

/// Bikin program shader + uniform/attrib handle + VBO.
/// Konteks harus current. Semua kegagalan -> [`GpuError::Shader`/`Context`].
fn create_shader_pipeline(
    gl: &glow::Context,
    api: GlApi,
) -> Result<
    (
        glow::Program,
        glow::UniformLocation,
        glow::UniformLocation,
        u32,
        glow::Buffer,
    ),
    GpuError,
> {
    // SAFETY: konteks current; resource GL dikelola glow.
    unsafe {
        let vs = compile_shader(gl, glow::VERTEX_SHADER, &vs_source(api))?;
        let fs = compile_shader(gl, glow::FRAGMENT_SHADER, &fs_source(api))?;
        let program = gl
            .create_program()
            .map_err(|e| GpuError::Shader(format!("create_program gagal: {e}")))?;
        gl.attach_shader(program, vs);
        gl.attach_shader(program, fs);
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            let log = gl.get_program_info_log(program);
            return Err(GpuError::Shader(format!("link program gagal: {log}")));
        }
        // Shader object sudah tertanam di program — boleh dibuang.
        gl.delete_shader(vs);
        gl.delete_shader(fs);

        let u_ortho = gl
            .get_uniform_location(program, "u_ortho")
            .ok_or_else(|| GpuError::Shader("uniform `u_ortho` tidak ditemukan".into()))?;
        let u_color = gl
            .get_uniform_location(program, "u_color")
            .ok_or_else(|| GpuError::Shader("uniform `u_color` tidak ditemukan".into()))?;
        let a_pos = gl.get_attrib_location(program, "a_pos").unwrap_or(0);
        let vbo = gl
            .create_buffer()
            .map_err(|e| GpuError::Context(format!("create_buffer gagal: {e}")))?;
        Ok((program, u_ortho, u_color, a_pos, vbo))
    }
}

/// Compile satu shader; error dikembalikan dengan info log.
fn compile_shader(gl: &glow::Context, kind: u32, src: &str) -> Result<glow::Shader, GpuError> {
    // SAFETY: konteks current.
    unsafe {
        let shader = gl
            .create_shader(kind)
            .map_err(|e| GpuError::Shader(format!("create_shader gagal: {e}")))?;
        gl.shader_source(shader, src);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            let log = gl.get_shader_info_log(shader);
            return Err(GpuError::Shader(format!("compile shader gagal: {log}")));
        }
        Ok(shader)
    }
}

/// Buat texture RGBA8 dan pasang sebagai COLOR_ATTACHMENT0 pada `fbo`.
/// Dipakai `new()` dan `resize()`. Konteks harus current.
fn attach_color_texture(
    gl: &glow::Context,
    fbo: glow::Framebuffer,
    width: u32,
    height: u32,
) -> Result<glow::Texture, GpuError> {
    // SAFETY: konteks current; ukuran > 0 diverifikasi pemanggil.
    unsafe {
        let tex = gl
            .create_texture()
            .map_err(|e| GpuError::Context(format!("create_texture gagal: {e}")))?;
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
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
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(tex),
            0,
        );
        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        if status != glow::FRAMEBUFFER_COMPLETE {
            return Err(GpuError::Context(format!(
                "framebuffer tidak lengkap: {status:#06x}"
            )));
        }
        Ok(tex)
    }
}
