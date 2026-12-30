//! Backend **OpenGL 3.3** (glow) — render offscreen ke framebuffer
//! object (FBO) + texture RGBA8, lalu `glReadPixels` untuk mengambil
//! frame RGBA top-down.
//!
//! Pembuatan context headless dikelola **DI LUAR crate**: crate ini
//! sengaja tidak punya dependency windowing (glutin/winit/SDL/EGL).
//! Pemanggil membuat `glow::Context` (mis. via glutin + EGL, winit,
//! SDL2, atau offscreen EGL sendiri), lalu memasukkannya ke
//! [`GlRenderer::new`]. Lihat [`GlRenderer::create_headless_context_egl`]
//! untuk panduan integrasi EGL.

use glow::HasContext;

use crate::gpu::{
    FRAGMENT_SHADER_GLSL, GpuBackend, GpuCapabilities, GpuError, GpuFrame, GpuRenderer, Mesh,
    VERTEX_SHADER_GLSL,
};

/// Renderer OpenGL offscreen. Memiliki `glow::Context` yang dibuat
/// pemanggil (tidak di-clone supaya jelas pemiliknya).
pub struct GlRenderer {
    gl: glow::Context,
    program: glow::Program,
    vao: glow::VertexArray,
}

impl GlRenderer {
    /// Bangun pipeline: kompilasi shader GLSL (#version 330), link
    /// program, buat VAO. Context dibuat pemanggil.
    pub fn new(gl: glow::Context) -> Result<Self, GpuError> {
        unsafe {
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
            Ok(Self { gl, program, vao })
        }
    }

    /// Helper **dokumentasi-todo**: crate ini tidak membuat context
    /// sendiri (tanpa windowing dep), jadi selalu
    /// [`GpuError::NoContext`].
    ///
    /// Cara pakai yang benar — buat context di crate aplikasi lalu pass
    /// ke [`GlRenderer::new`], contoh dengan EGL + glutin:
    ///
    /// ```ignore
    /// // 1. bikin EGL display/surface offscreen (pbuffer) atau pakai
    /// //    glutin: glutin_egl::EglSurface... / winit + ContextBuilder
    /// //    .with_gl_profile(Core).with_gl_version((3, 3))
    /// // 2. pastikan konteks dibuat dengan versi >= 3.3 core
    /// // 3. bangun glow loader dari fungsiGetProcAddress context:
    /// let gl_ctx = unsafe {
    ///     glow::Context::from_loader_function(|name| egl_get_proc_address(name))
    /// };
    /// let renderer = remanim_render::gpu::opengl::GlRenderer::new(gl_ctx)?;
    /// ```
    pub fn create_headless_context_egl() -> Result<glow::Context, GpuError> {
        Err(GpuError::NoContext)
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
    unsafe {
        let shader = gl
            .create_shader(kind)
            .map_err(|e| GpuError::Backend(format!("create_shader: {e}")))?;
        gl.shader_source(shader, source);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            let log = gl.get_shader_info_log(shader);
            return Err(GpuError::ShaderCompile(format!("compile shader: {log}")));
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

    /// Render offscreen: FBO + texture RGBA8, clear background Manim,
    /// alpha blend, draw per mesh (fill lalu stroke — urutan painter
    /// Manim), `read_pixels` RGBA8.
    ///
    /// Vertex sudah memuat y-flip, sehingga hasil read (GL membaca baris
    /// bottom-up: baris 0 = NDC -1 = atas scene) langsung top-down.
    fn render_meshes(
        &mut self,
        meshes: &[Mesh],
        width: u32,
        height: u32,
    ) -> Result<GpuFrame, GpuError> {
        if width == 0 || height == 0 {
            return Err(GpuError::Backend("ukuran frame tidak boleh 0".into()));
        }
        unsafe {
            // 1. susun vertex/index buffer + rentang draw per submesh
            let (vertices, indices, draws) = crate::gpu::flatten_meshes(meshes);
            // interleaved f32: pos vec2 + color vec4 = 6 float per vertex
            let mut verts: Vec<f32> = Vec::with_capacity(vertices.len() * 6);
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

            // 2. texture offscreen + framebuffer
            let tex = self
                .gl
                .create_texture()
                .map_err(|e| GpuError::Backend(format!("create_texture: {e}")))?;
            self.gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            self.gl.tex_image_2d(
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
            self.gl
                .tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            self.gl
                .tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            self.gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_S,
                glow::CLAMP_TO_EDGE as i32,
            );
            self.gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_T,
                glow::CLAMP_TO_EDGE as i32,
            );
            let fbo = self
                .gl
                .create_framebuffer()
                .map_err(|e| GpuError::Backend(format!("create_framebuffer: {e}")))?;
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            self.gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(tex),
                0,
            );
            if self.gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                return Err(GpuError::InvalidFramebuffer(
                    "framebuffer offscreen tidak complete".into(),
                ));
            }

            // 3. clear background Manim (hitam) + blend
            let bg = crate::raster::BACKGROUND;
            self.gl.viewport(0, 0, width as i32, height as i32);
            self.gl.clear_color(bg.r, bg.g, bg.b, bg.a);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
            self.gl.enable(glow::BLEND);
            // straight alpha over — komposit sama seperti raster
            self.gl
                .blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

            // 4. upload + draw (fill dulu lalu stroke per mesh)
            if !indices.is_empty() {
                self.gl.bind_vertex_array(Some(self.vao));
                let vbo = self
                    .gl
                    .create_buffer()
                    .map_err(|e| GpuError::Backend(format!("create_buffer: {e}")))?;
                self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
                self.gl.buffer_data_u8_slice(
                    glow::ARRAY_BUFFER,
                    as_u8_slice(&verts),
                    glow::STATIC_DRAW,
                );
                let ibo = self
                    .gl
                    .create_buffer()
                    .map_err(|e| GpuError::Backend(format!("create_buffer: {e}")))?;
                self.gl
                    .bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ibo));
                self.gl.buffer_data_u8_slice(
                    glow::ELEMENT_ARRAY_BUFFER,
                    as_u8_slice(&indices),
                    glow::STATIC_DRAW,
                );
                // layout: pos vec2 (offset 0) + color vec4 (offset 8)
                self.gl.enable_vertex_attrib_array(0);
                self.gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 24, 0);
                self.gl.enable_vertex_attrib_array(1);
                self.gl.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, 24, 8);
                self.gl.use_program(Some(self.program));

                let mut offset: u32 = 0;
                for count in &draws {
                    self.gl.draw_elements(
                        glow::TRIANGLES,
                        *count as i32,
                        glow::UNSIGNED_INT,
                        (offset * 4) as i32,
                    );
                    offset += *count;
                }
                self.gl.bind_buffer(glow::ARRAY_BUFFER, None);
                self.gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
                self.gl.delete_buffer(vbo);
                self.gl.delete_buffer(ibo);
            }

            // 5. read back RGBA8
            let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];
            self.gl.read_pixels(
                0,
                0,
                width as i32,
                height as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );

            // 6. cleanup offscreen resource
            self.gl.bind_vertex_array(None);
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl.delete_framebuffer(fbo);
            self.gl.bind_texture(glow::TEXTURE_2D, None);
            self.gl.delete_texture(tex);

            GpuFrame::new(width, height, pixels)
        }
    }
}
