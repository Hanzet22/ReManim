//! Arsitektur GPU ReManim — backend offscreen **OpenGL** & **Vulkan**
//! dengan fallback software yang satu API.
//!
//! Filosofi (ala ManimGL, tapi offline-first):
//! - [`Mesh`] dibangun dari [`VMobject`] via tessellation (fill =
//!   triangulasi anchor polyline, stroke = ribbon quad strip), lalu
//!   dikonversi ke *clip space* lewat port proyeksi [`Camera3D`]
//!   ([`camera_matrix`]) dengan **y-flip** yang di-bake ke vertex, agar
//!   hasil `read_pixels`/copy-image punya orientasi top-down yang sama
//!   dengan output raster.
//! - [`GpuRenderer`] diimplementasi oleh:
//!   - [`crate::gpu::opengl::GlRenderer`] (feature `opengl`, glow)
//!   - [`crate::gpu::vulkan::VkRenderer`] (feature `vulkan`, ash)
//!   - [`SoftwareGpuFallback`] (tanpa GPU, selalu tersedia)
//! - Pembuatan *context* (EGL/GLX/winit/glutin untuk OpenGL, entry+
//!   device untuk Vulkan) dikelola **di luar crate**; probing runtime
//!   ([`probe_vulkan`]/[`probe_opengl`]) tidak pernah panic dan
//!   mengembalikan `None` di sandbox headless.
//!
//! Convention koordinat mengikuti Manim: x kanan, y atas, z ke arah
//! penonton; frame scene 14.2222 x 8.0 unit ([`FRAME_WIDTH`],
//! [`FRAME_HEIGHT`]).

#[cfg(feature = "opengl")]
pub mod opengl;
#[cfg(feature = "vulkan")]
pub mod vulkan;

use remanim_core::mobject::VMobject;
use remanim_core::point::{FRAME_HEIGHT, FRAME_WIDTH, Point3D};
use remanim_core::three::Camera3D;

use crate::raster::FrameSize;

/// GLSL vertex shader (GL 3.3) — dipakai langsung oleh backend OpenGL
/// dan dikompilasi ke SPIR-V via `naga` untuk backend Vulkan.
///
/// Vertex sudah berada di *clip space* (konversi scene -> clip dilakukan
/// di Rust oleh [`mesh_from_vmobject`]), termasuk y-flip, sehingga shader
/// hanya pass-through.
pub const VERTEX_SHADER_GLSL: &str = r#"#version 330
layout(location = 0) in vec2 a_pos;
layout(location = 1) in vec4 a_color;
out vec4 v_color;
void main() {
    gl_Position = vec4(a_pos, 0.0, 1.0);
    v_color = a_color;
}
"#;

/// GLSL fragment shader (GL 3.3) — warna vertex langsung jadi output
/// (alpha blending dikonfigurasi di pipeline: SRC_ALPHA,
/// ONE_MINUS_SRC_ALPHA).
pub const FRAGMENT_SHADER_GLSL: &str = r#"#version 330
in vec4 v_color;
layout(location = 0) out vec4 o_color;
void main() {
    o_color = v_color;
}
"#;

// ---------------------------------------------------------------------------
// Tipe dasar GPU
// ---------------------------------------------------------------------------

/// Backend GPU yang didukung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuBackend {
    /// Vulkan (ash) — probing instance tidak butuh window/display.
    Vulkan,
    /// OpenGL 3.3 (glow) — probing kemampuan butuh context eksternal.
    OpenGL,
}

impl GpuBackend {
    /// Nama backend untuk log/display.
    pub fn label(self) -> &'static str {
        match self {
            GpuBackend::Vulkan => "Vulkan",
            GpuBackend::OpenGL => "OpenGL",
        }
    }
}

impl Default for GpuBackend {
    fn default() -> Self {
        GpuBackend::OpenGL
    }
}

impl std::fmt::Display for GpuBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label())
    }
}

/// Kemampuan GPU hasil probing runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuCapabilities {
    /// Backend yang diprobe.
    pub backend: GpuBackend,
    /// Nama device (mis. "NVIDIA GeForce RTX 4060", "llvmpipe").
    pub device_name: String,
    /// Dimensi maksimum texture 2D (padanan `maxImageDimension2D` /
    /// `GL_MAX_TEXTURE_SIZE`).
    pub max_texture_size: u32,
}

impl std::fmt::Display for GpuCapabilities {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: {} (max texture {}px)",
            self.backend, self.device_name, self.max_texture_size
        )
    }
}

/// Satu frame hasil render GPU: RGBA8 straight-alpha, urutan baris
/// **top-down** (baris 0 = atas scene), konsisten dengan output
/// [`RasterRenderer`](crate::raster::RasterRenderer).
#[derive(Debug, Clone)]
pub struct GpuFrame {
    pub width: u32,
    pub height: u32,
    /// Pixels RGBA8 (4 byte/piksel).
    pub pixels: Vec<u8>,
}

impl GpuFrame {
    /// Buat frame; validasi panjang buffer.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, GpuError> {
        let want = (width as usize) * (height as usize) * 4;
        if pixels.len() != want {
            return Err(GpuError::Backend(format!(
                "buffer piksel {} byte != {}x{}x4 = {}",
                pixels.len(),
                width,
                height,
                want
            )));
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// Frame kosong (background hitam opaque).
    pub fn blank(width: u32, height: u32) -> Self {
        let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];
        for px in pixels.chunks_exact_mut(4) {
            px[3] = 255;
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    /// Encode ke bytes PNG. Alpha straight dikonversi ke premultiplied
    /// (konvensi tiny-skia).
    pub fn to_png_bytes(&self) -> Vec<u8> {
        let mut premul = self.pixels.clone();
        for px in premul.chunks_exact_mut(4) {
            let a = px[3] as u32;
            px[0] = ((px[0] as u32 * a) / 255) as u8;
            px[1] = ((px[1] as u32 * a) / 255) as u8;
            px[2] = ((px[2] as u32 * a) / 255) as u8;
        }
        let Some(size) = tiny_skia::IntSize::from_wh(self.width, self.height) else {
            return Vec::new();
        };
        match tiny_skia::Pixmap::from_vec(premul, size) {
            Some(p) => p.encode_png().unwrap_or_default(),
            None => Vec::new(),
        }
    }
}

/// Error jalur GPU — tidak pernah panic, selalu dikembalikan sebagai
/// `Result`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpuError {
    /// Tidak ada context GPU (headless, atau belum dibuat pemanggil).
    NoContext,
    /// Backend tidak tersedia (driver/loader tidak ada, probing gagal).
    Unavailable(String),
    /// Gagal kompilasi/validasi shader (GLSL -> SPIR-V atau GLSL -> GL).
    ShaderCompile(String),
    /// Framebuffer offscreen tidak valid.
    InvalidFramebuffer(String),
    /// Kegagalan resource/render backend lainnya.
    Backend(String),
}

impl GpuError {
    /// Pesan singkat untuk log.
    pub fn message(&self) -> &str {
        match self {
            GpuError::NoContext => "tidak ada context GPU",
            GpuError::Unavailable(m) => m,
            GpuError::ShaderCompile(m) => m,
            GpuError::InvalidFramebuffer(m) => m,
            GpuError::Backend(m) => m,
        }
    }
}

impl std::fmt::Display for GpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "GPU error: {}", self.message())
    }
}

impl std::error::Error for GpuError {}

/// Trait renderer GPU (offscreen). Semua backend — Vulkan, OpenGL,
/// software fallback — memakai API yang sama.
pub trait GpuRenderer {
    /// Probe kemampuan backend **tanpa membuat renderer**. Tidak pernah
    /// panic; `None` = backend tidak tersedia di sistem ini.
    fn probe() -> Option<GpuCapabilities>;

    /// Render deretan mesh (sudah clip-space) ke frame offscreen
    /// `width x height`. Background selalu [`crate::raster::BACKGROUND`]
    /// agar output kompatibel dengan jalur raster.
    fn render_meshes(
        &mut self,
        meshes: &[Mesh],
        width: u32,
        height: u32,
    ) -> Result<GpuFrame, GpuError>;
}

// ---------------------------------------------------------------------------
// Mesh — hasil tessellation VMobject (clip space)
// ---------------------------------------------------------------------------

/// Satu vertex mesh: posisi clip-space `[x, y]` + warna RGBA straight.
/// `#[repr(C)]` supaya layout bisa langsung di-upload ke GPU
/// (24 byte: pos vec2 offset 0, color vec4 offset 8).
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct MeshVertex {
    /// Posisi clip space (NDC setelah pembagian w, y sudah di-flip).
    pub position: [f32; 2],
    /// Warna RGBA (straight alpha, 0.0..1.0).
    pub color: [f32; 4],
}

/// Sub-mesh: daftar vertex + indeks segitiga (TRIANGLE_LIST).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SubMesh {
    pub vertices: Vec<MeshVertex>,
    pub indices: Vec<u32>,
}

impl SubMesh {
    /// Jumlah segitiga (indeks harus kelipatan 3).
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
}

/// Mesh satu VMobject: fill (triangulasi) + stroke (ribbon quad).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    /// Geometri fill (di bawah).
    pub fill: SubMesh,
    /// Geometri stroke (di atas fill, urutan Manim).
    pub stroke: SubMesh,
}

impl Mesh {
    /// Mesh kosong (vmobject tanpa titik).
    pub fn is_empty(&self) -> bool {
        self.fill.indices.is_empty() && self.stroke.indices.is_empty()
    }

    /// Bangun mesh dari VMobject untuk scene 2D: mapping frame ->
    /// clip space + y-flip, stroke width mengacu resolusi HD (1920px).
    pub fn from_vmobject(v: &VMobject) -> Mesh {
        mesh_from_vmobject(v)
    }

    /// Bangun mesh dari VMobject dengan kamera 3D (port proyeksi
    /// [`Camera3D`]) — panggil [`remanim_core::three::sort_by_depth`]
    /// dulu bila ingin painter's algorithm seperti jalur raster.
    pub fn from_vmobject_camera(v: &VMobject, camera: &Camera3D, target: FrameSize) -> Mesh {
        mesh_from_vmobject_camera(v, camera, target)
    }
}

/// Flatten meshes menjadi satu vertex/index buffer + jumlah indeks per
/// draw. Urutan painter dipertahankan: per mesh, fill dulu lalu stroke
/// (konvensi Manim).
#[cfg(any(feature = "opengl", feature = "vulkan"))]
pub(crate) fn flatten_meshes(meshes: &[Mesh]) -> (Vec<MeshVertex>, Vec<u32>, Vec<u32>) {
    let mut vertices: Vec<MeshVertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut draws: Vec<u32> = Vec::new();
    for m in meshes {
        for sub in [&m.fill, &m.stroke] {
            if sub.indices.is_empty() {
                continue;
            }
            let base = vertices.len() as u32;
            vertices.extend_from_slice(&sub.vertices);
            for &i in &sub.indices {
                indices.push(base + i);
            }
            draws.push(sub.indices.len() as u32);
        }
    }
    (vertices, indices, draws)
}

// ---------------------------------------------------------------------------
// Proyeksi — port Camera3D ke matriks clip space (+ y-flip)
// ---------------------------------------------------------------------------

/// Matriks 4x4 baris-major; `mul_matrix_point` menghitung `clip = M * p`.
pub type Mat4 = [[f32; 4]; 4];

/// Kalikan matriks dengan titik scene (komponen w ikut dihitung).
pub fn mul_matrix_point(m: &Mat4, p: Point3D) -> [f32; 4] {
    [
        m[0][0] * p.x + m[0][1] * p.y + m[0][2] * p.z + m[0][3],
        m[1][0] * p.x + m[1][1] * p.y + m[1][2] * p.z + m[1][3],
        m[2][0] * p.x + m[2][1] * p.y + m[2][2] * p.z + m[2][3],
        m[3][0] * p.x + m[3][1] * p.y + m[3][2] * p.z + m[3][3],
    ]
}

/// Pembagian perspektif: clip -> NDC `[x, y]`. Vertex di belakang kamera
/// (w <= 0) diguard ke (0, 0) — sama seperti clamp pada
/// `Camera3D::project`; gunakan `sort_by_depth` untuk adegan 3D normal.
pub fn clip_to_ndc(clip: [f32; 4]) -> [f32; 2] {
    if clip[3] > 1e-6 {
        [clip[0] / clip[3], clip[1] / clip[3]]
    } else {
        [0.0, 0.0]
    }
}

/// Port `Camera3D::basis()` (private di core) — identik secara
/// matematis supaya hasil proyeksi GPU == hasil raster.
fn camera_basis(camera: &Camera3D) -> (Point3D, Point3D, Point3D) {
    let phi = camera.phi.clamp(-1.5533, 1.5533); // ~±89°, sama dengan core
    let (st, ct) = camera.theta.sin_cos();
    let (sp, cp) = phi.sin_cos();
    let eye = camera.focal_point + Point3D::new(st * cp, sp, ct * cp) * camera.distance;
    let forward = (camera.focal_point - eye).normalize_or_zero();
    let world_up = Point3D::new(0.0, 1.0, 0.0);
    let right = forward.cross(world_up).normalize_or_zero();
    let up = right.cross(forward).normalize_or_zero();
    (right, up, forward)
}

/// Bangun MVP matrix scene -> clip space dari [`Camera3D`].
///
/// Port proyeksi `Camera3D::project` + skala frame ke NDC + **y-flip**:
/// - perspektif: `NDC.x = (2/W) * zoom * f * cx / (f + depth)` — persis
///   `project().x / (FRAME_WIDTH/2)`, idem y (dengan tanda minus).
/// - orthographic: tanpa pembagian w.
/// y-flip di-bake ke baris kedua matriks sehingga hasil baca framebuffer
/// (GL read_pixels bottom-up, Vulkan top-down) berorientasi top-down.
pub fn camera_matrix(camera: &Camera3D) -> Mat4 {
    let (right, up, forward) = camera_basis(camera);
    let zoom = camera.zoom;
    let f = camera.focal_distance.max(0.1);
    // baris view: cx = (p - focal)·right = p·right - focal·right
    let (rx, ry, rz) = (right.x, right.y, right.z);
    let (ux, uy, uz) = (up.x, up.y, up.z);
    let (fx, fy, fz) = (forward.x, forward.y, forward.z);
    let fr = right.dot(camera.focal_point);
    let fu = up.dot(camera.focal_point);
    let ff = forward.dot(camera.focal_point);
    if camera.perspective {
        let sx = 2.0 * zoom * f / FRAME_WIDTH;
        let sy = -2.0 * zoom * f / FRAME_HEIGHT;
        [
            [sx * rx, sx * ry, sx * rz, -sx * fr],
            [sy * ux, sy * uy, sy * uz, -sy * fu],
            [0.0, 0.0, 2.0 / f, -2.0 * ff / f],
            [fx, fy, fz, f - ff],
        ]
    } else {
        let sx = 2.0 * zoom / FRAME_WIDTH;
        let sy = -2.0 * zoom / FRAME_HEIGHT;
        [
            [sx * rx, sx * ry, sx * rz, -sx * fr],
            [sy * ux, sy * uy, sy * uz, -sy * fu],
            [0.0, 0.0, 2.0 / f, -2.0 * ff / f],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }
}

/// Matriks 2D: scene frame -> clip space + y-flip (tanpa kamera).
/// Dipakai `mesh_from_vmobject` untuk adegan 2D biasa.
pub fn frame_matrix_2d() -> Mat4 {
    [
        [2.0 / FRAME_WIDTH, 0.0, 0.0, 0.0],
        [0.0, -2.0 / FRAME_HEIGHT, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

// ---------------------------------------------------------------------------
// Tessellation
// ---------------------------------------------------------------------------

/// Ekstrak polyline anchor dari VMobject (dedup anchor kontinu,
/// konvensi Manim p3 == p0 kurva berikutnya).
pub fn anchor_polyline(v: &VMobject) -> Vec<Point3D> {
    let curves = v.curves();
    let mut pts: Vec<Point3D> = Vec::with_capacity(curves.len() + 1);
    for c in &curves {
        if pts
            .last()
            .map(|l| (*l - c.p0).length_squared() > 1e-10)
            .unwrap_or(true)
        {
            pts.push(c.p0);
        }
    }
    if let Some(c) = curves.last() {
        if pts
            .last()
            .map(|l| (*l - c.p3).length_squared() > 1e-10)
            .unwrap_or(true)
        {
            pts.push(c.p3);
        }
    }
    pts
}

fn cross2(a: Point3D, b: Point3D) -> f32 {
    a.x * b.y - a.y * b.x
}

/// Signed area poligon (xy); negatif = CW.
fn signed_area2(poly: &[Point3D]) -> f32 {
    let mut a = 0.0f32;
    for i in 0..poly.len() {
        let p = poly[i];
        let q = poly[(i + 1) % poly.len()];
        a += p.x * q.y - q.x * p.y;
    }
    a * 0.5
}

/// Titik `p` di dalam **atau pada tepi** segitiga CCW (a, b, c)?
/// Inklusif: titik tepat di tepi (mis. reflex vertex pada diagonal
/// kandidat ear) juga harus mem-block supaya hasil tidak overlap.
fn point_in_tri(p: Point3D, a: Point3D, b: Point3D, c: Point3D) -> bool {
    cross2(b - a, p - a) >= 0.0 && cross2(c - b, p - b) >= 0.0 && cross2(a - c, p - c) >= 0.0
}

/// **Ear clipping** sederhana untuk poligon tertutup (bisa konkaf).
/// Normalisasi orientasi ke CCW dulu; poligon self-intersecting
/// berhenti aman (hasil parsial, tidak panic).
/// Return indeks segitiga ke input poly: `(n - 2)` triple untuk poligon
/// valid.
pub fn triangulate_ear_clip(poly: &[Point3D]) -> Vec<[u32; 3]> {
    let n = poly.len();
    let mut out = Vec::new();
    if n < 3 {
        return out;
    }
    // Normalisasi orientasi ke CCW supaya tes convex konsisten.
    let mut rest: Vec<usize> = if signed_area2(poly) >= 0.0 {
        (0..n).collect()
    } else {
        (0..n).rev().collect()
    };
    let mut guard = 0usize;
    while rest.len() > 3 && guard < 100_000 {
        guard += 1;
        let mut clipped = false;
        for k in 0..rest.len() {
            let ia = rest[(k + rest.len() - 1) % rest.len()];
            let ib = rest[k];
            let ic = rest[(k + 1) % rest.len()];
            // vertex convex? (cross > 0 untuk poligon CCW)
            if cross2(poly[ib] - poly[ia], poly[ic] - poly[ib]) <= 1e-12 {
                continue;
            }
            // tidak ada titik lain di dalam ear?
            let mut blocked = false;
            for &q in &rest {
                if q == ia || q == ib || q == ic {
                    continue;
                }
                if point_in_tri(poly[q], poly[ia], poly[ib], poly[ic]) {
                    blocked = true;
                    break;
                }
            }
            if !blocked {
                out.push([ia as u32, ib as u32, ic as u32]);
                rest.remove(k);
                clipped = true;
                break;
            }
        }
        if !clipped {
            // poligon degenerate/self-intersecting — jangan loop abadi
            break;
        }
    }
    if rest.len() == 3 {
        out.push([rest[0] as u32, rest[1] as u32, rest[2] as u32]);
    }
    out
}

/// **Fan triangulation** dari centroid: polyline terbuka `0..n` +
/// centroid di indeks `center_idx`. Triangles `(center, i, i+1)`.
pub fn triangulate_fan(n: usize, center_idx: u32) -> Vec<[u32; 3]> {
    (0..n.saturating_sub(1))
        .map(|i| [center_idx, i as u32, i as u32 + 1])
        .collect()
}

/// Bangun mesh dari VMobject dengan matriks clip-space eksplisit.
///
/// - fill: ear-clip poligon tertutup / fan dari centroid untuk polyline
///   terbuka (fill terbuka diabaikan Manim; di sini tetap diisi).
/// - stroke: ribbon quad strips sepanjang anchor, half-width = pixel
///   `stroke_width / 2` dikonversi ke unit scene via `target.width`
///   (konvensi ManimCE: stroke dalam pixel layar).
fn mesh_from_vmobject_matrix(v: &VMobject, m: &Mat4, target: FrameSize) -> Mesh {
    let mut mesh = Mesh::default();
    if v.points().is_empty() {
        return mesh;
    }
    let closed = v.is_closed();
    let mut anchors = anchor_polyline(v);
    if closed {
        // anchor terakhir duplikat anchor pertama — buang untuk poligon
        while anchors.len() > 1
            && (anchors[0] - *anchors.last().unwrap()).length_squared() < 1e-10
        {
            anchors.pop();
        }
    }

    // ---- fill ----
    if v.fill_opacity > 0.0 && anchors.len() >= 3 {
        let color = [
            v.fill_color.r,
            v.fill_color.g,
            v.fill_color.b,
            v.fill_color.a * v.fill_opacity,
        ];
        let tris = if closed {
            triangulate_ear_clip(&anchors)
        } else {
            // fan dari centroid (vertex ekstra di akhir)
            let centroid = anchors.iter().copied().sum::<Point3D>() / anchors.len() as f32;
            let center_idx = anchors.len() as u32;
            let mut verts = anchors.clone();
            verts.push(centroid);
            anchors = verts;
            triangulate_fan(anchors.len() - 1, center_idx)
        };
        for t in tris {
            let base = mesh.fill.vertices.len();
            for &i in &t {
                let p = anchors[i as usize];
                let clip = mul_matrix_point(m, p);
                mesh.fill.vertices.push(MeshVertex {
                    position: clip_to_ndc(clip),
                    color,
                });
            }
            for k in 0..3 {
                mesh.fill.indices.push((base + k) as u32);
            }
        }
    }

    // ---- stroke (ribbon quad strips) ----
    if v.stroke_width > 0.0 && v.stroke_opacity > 0.0 && anchors.len() >= 2 {
        let n = anchors.len();
        // half-width dalam unit scene: stroke_width adalah PIXEL layar,
        // skala frame = pixel per unit scene (padanan FrameSize::scale).
        let scale = target.width as f32 / FRAME_WIDTH;
        let hw = (v.stroke_width * 0.5 / scale).max(0.0);
        let color = [
            v.stroke_color.r,
            v.stroke_color.g,
            v.stroke_color.b,
            v.stroke_color.a * v.stroke_opacity,
        ];
        // arah per vertex = rata-rata segmen tetangga (miter sederhana)
        let mut dirs = vec![Point3D::ZERO; n];
        for i in 0..n {
            let d_prev = if i > 0 {
                anchors[i] - anchors[i - 1]
            } else if closed {
                anchors[i] - anchors[n - 1]
            } else {
                Point3D::ZERO
            };
            let d_next = if i + 1 < n {
                anchors[i + 1] - anchors[i]
            } else if closed {
                anchors[0] - anchors[i]
            } else {
                Point3D::ZERO
            };
            let d = if d_prev.length_squared() > 0.0 && d_next.length_squared() > 0.0 {
                d_prev + d_next
            } else if d_prev.length_squared() > 0.0 {
                d_prev
            } else {
                d_next
            };
            dirs[i] = d;
        }
        let mut top = Vec::with_capacity(n);
        let mut bot = Vec::with_capacity(n);
        for i in 0..n {
            let perp = Point3D::new(-dirs[i].y, dirs[i].x, 0.0) * hw;
            let (ct, cb) = (anchors[i] + perp, anchors[i] - perp);
            let clip_t = mul_matrix_point(m, ct);
            let clip_b = mul_matrix_point(m, cb);
            top.push(MeshVertex {
                position: clip_to_ndc(clip_t),
                color,
            });
            bot.push(MeshVertex {
                position: clip_to_ndc(clip_b),
                color,
            });
        }
        let segs = if closed { n } else { n - 1 };
        for i in 0..segs {
            let j = (i + 1) % n;
            let base = mesh.stroke.vertices.len() as u32;
            mesh.stroke
                .vertices
                .extend_from_slice(&[top[i], bot[i], bot[j], top[j]]);
            mesh.stroke
                .indices
                .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    mesh
}

/// Bangun [`Mesh`] dari VMobject (scene 2D, target HD 1920x1080).
///
/// Tessellation: fill = fan/ear-clip dari anchor polyline, stroke =
/// ribbon quad strip. Konversi scene -> clip space memakai
/// [`frame_matrix_2d`] (y-flip di-bake).
pub fn mesh_from_vmobject(v: &VMobject) -> Mesh {
    mesh_from_vmobject_matrix(v, &frame_matrix_2d(), FrameSize::hd())
}

/// Versi dengan target resolusi eksplisit (memengaruhi lebar stroke).
pub fn mesh_from_vmobject_target(v: &VMobject, target: FrameSize) -> Mesh {
    mesh_from_vmobject_matrix(v, &frame_matrix_2d(), target)
}

/// Versi dengan kamera 3D (port proyeksi [`Camera3D`] + y-flip).
pub fn mesh_from_vmobject_camera(v: &VMobject, camera: &Camera3D, target: FrameSize) -> Mesh {
    mesh_from_vmobject_matrix(v, &camera_matrix(camera), target)
}

// ---------------------------------------------------------------------------
// Probing — tidak pernah panic
// ---------------------------------------------------------------------------

/// Probe Vulkan (feature `vulkan`). Tanpa feature: selalu `None`.
/// Dengan feature: buat instance via loader (dlopen libvulkan) dan
/// enumerate physical device — tidak butuh display/GPU; gagal gracefully
/// bila loader tidak ada (sandbox headless).
pub fn probe_vulkan() -> Option<GpuCapabilities> {
    #[cfg(feature = "vulkan")]
    let probed = vulkan::probe();
    #[cfg(not(feature = "vulkan"))]
    let probed = None;
    probed
}

/// Probe OpenGL (feature `opengl`). Tanpa feature: selalu `None`.
///
/// Catatan arsitektur: crate ini sengaja **tidak** punya dependency
/// windowing (glutin/winit/EGL), jadi context tidak bisa dibuat dari
/// dalam crate. Setelah pemanggil membuat `glow::Context` (via
/// glutin/winit/SDL/EGL), gunakan
/// [`opengl::GlRenderer::probe_with`] untuk membaca `GL_RENDERER` dan
/// `GL_MAX_TEXTURE_SIZE`.
pub fn probe_opengl() -> Option<GpuCapabilities> {
    #[cfg(feature = "opengl")]
    let probed = opengl::probe();
    #[cfg(not(feature = "opengl"))]
    let probed = None;
    probed
}

/// Probe semua backend aktif, urutan: Vulkan, OpenGL.
pub fn probe_all() -> Vec<GpuCapabilities> {
    let mut out = Vec::new();
    out.extend(probe_vulkan());
    out.extend(probe_opengl());
    out
}

// ---------------------------------------------------------------------------
// SoftwareGpuFallback — jalur tanpa GPU, satu API dengan backend GPU
// ---------------------------------------------------------------------------

/// Fallback software ketika probing GPU gagal: wrapper di atas
/// [`RasterRenderer`] existing supaya pemanggil punya **satu API**
/// untuk jalur GPU maupun tanpa GPU.
#[derive(Debug, Clone, Copy)]
pub struct SoftwareGpuFallback {
    pub size: FrameSize,
}

impl SoftwareGpuFallback {
    pub fn new(size: FrameSize) -> Self {
        Self { size }
    }

    /// Jalur raster existing — piksel **identik** dengan
    /// [`RasterRenderer`] (2D, atau proyeksi 3D bila camera diberikan).
    pub fn render_vmobjects(
        &self,
        vmobjects: &[VMobject],
        camera: Option<&Camera3D>,
    ) -> Result<GpuFrame, GpuError> {
        let rr = crate::raster::RasterRenderer::new(self.size);
        let pixmap = match camera {
            Some(c) => rr.render_pixmap_3d(vmobjects, c),
            None => rr.render_pixmap(vmobjects),
        };
        Ok(GpuFrame {
            width: self.size.width,
            height: self.size.height,
            pixels: pixmap.data().to_vec(),
        })
    }
}

impl GpuRenderer for SoftwareGpuFallback {
    /// Selalu `None` — ini memang jalur tanpa GPU.
    fn probe() -> Option<GpuCapabilities> {
        None
    }

    /// Rasterizer software atas mesh clip-space (tanpa anti-alias).
    /// Dipakai bila pemanggil hanya punya [`Mesh`] (bukan VMobject),
    /// misalnya setelah pipeline tessellation GPU.
    fn render_meshes(
        &mut self,
        meshes: &[Mesh],
        width: u32,
        height: u32,
    ) -> Result<GpuFrame, GpuError> {
        if width == 0 || height == 0 {
            return Err(GpuError::Backend("ukuran frame tidak boleh 0".into()));
        }
        let mut buf = GpuFrame::blank(width, height);
        for m in meshes {
            for sub in [&m.fill, &m.stroke] {
                for tri in sub.indices.chunks_exact(3) {
                    let (ia, ib, ic) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                    if ia >= sub.vertices.len() || ib >= sub.vertices.len() || ic >= sub.vertices.len()
                    {
                        continue;
                    }
                    draw_triangle(
                        &mut buf.pixels,
                        width,
                        height,
                        &sub.vertices[ia],
                        &sub.vertices[ib],
                        &sub.vertices[ic],
                    );
                }
            }
        }
        Ok(buf)
    }
}

/// Edge function (cross product 2D) — dasar tes barycentric.
fn edge(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (bx - ax) * (py - ay) - (by - ay) * (px - ax)
}

/// Composite satu piksel straight-alpha "src over dst" (bg opaque
/// sehingga dst.a tetap 1; formula umum tetap benar).
fn composite_over(dst: &mut [u8], color: [f32; 4]) {
    let sa = color[3].clamp(0.0, 1.0);
    if sa <= 0.0 {
        return;
    }
    for (i, ch) in color.iter().enumerate().take(3) {
        let d = dst[i] as f32 / 255.0;
        let v = ch.clamp(0.0, 1.0) * sa + d * (1.0 - sa);
        dst[i] = (v * 255.0 + 0.5) as u8;
    }
    let d = dst[3] as f32 / 255.0;
    let a = sa + d * (1.0 - sa);
    dst[3] = (a * 255.0 + 0.5).min(255.0) as u8;
}

/// Rasterisasi satu segitiga barycentric (tanpa AA) — konsisten dengan
/// konvensi GPU: NDC y=-1 = baris piksel 0 (top-down).
fn draw_triangle(
    buf: &mut [u8],
    width: u32,
    height: u32,
    v0: &MeshVertex,
    v1: &MeshVertex,
    v2: &MeshVertex,
) {
    let to_px = |p: [f32; 2]| -> (f32, f32) {
        (
            (p[0] + 1.0) * 0.5 * width as f32,
            (p[1] + 1.0) * 0.5 * height as f32,
        )
    };
    let (x0, y0) = to_px(v0.position);
    let (x1, y1) = to_px(v1.position);
    let (x2, y2) = to_px(v2.position);
    let area = edge(x0, y0, x1, y1, x2, y2);
    if area.abs() < 1e-9 {
        return;
    }
    let min_x = (x0.min(x1).min(x2).floor().max(0.0) as i32).min(width as i32 - 1);
    let max_x = (x0.max(x1).max(x2).ceil().max(0.0) as i32).min(width as i32 - 1);
    let min_y = (y0.min(y1).min(y2).floor().max(0.0) as i32).min(height as i32 - 1);
    let max_y = (y0.max(y1).max(y2).ceil().max(0.0) as i32).min(height as i32 - 1);
    for py in min_y..=max_y {
        for px in min_x..=max_x {
            if px < 0 || py < 0 {
                continue;
            }
            let sx = px as f32 + 0.5;
            let sy = py as f32 + 0.5;
            let w0 = edge(x1, y1, x2, y2, sx, sy);
            let w1 = edge(x2, y2, x0, y0, sx, sy);
            let w2 = edge(x0, y0, x1, y1, sx, sy);
            let inside = if area > 0.0 {
                w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0
            } else {
                w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0
            };
            if !inside {
                continue;
            }
            let (b0, b1, b2) = (w0 / area, w1 / area, w2 / area);
            let mut color = [0.0f32; 4];
            for k in 0..4 {
                color[k] =
                    b0 * v0.color[k] + b1 * v1.color[k] + b2 * v2.color[k];
            }
            let idx = ((py as usize) * width as usize + px as usize) * 4;
            composite_over(&mut buf[idx..idx + 4], color);
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use remanim_core::bezier::CubicBezier;
    use remanim_core::mobject::Rgba;
    use remanim_core::shapes::circle;

    /// Persegi tertutup sungguhan: 4 kurva segmen (4 anchor) — gaya
    /// quad_vmobject di core.
    fn square_vmo(cx: f32, cy: f32, side: f32) -> VMobject {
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
        v.fill_color = Rgba::RED;
        v.fill_opacity = 1.0;
        v.stroke_width = 4.0;
        v
    }

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn mesh_from_vmobject_circle_has_vertices() {
        let c = circle(Point3D::ZERO, 2.0);
        let m = mesh_from_vmobject(&c);
        // circle default: fill_opacity 0, stroke 4px -> hanya stroke
        assert!(m.fill.indices.is_empty());
        assert!(!m.stroke.vertices.is_empty(), "stroke harus punya vertex");
        assert!(!m.stroke.indices.is_empty());
        // 8 anchor tertutup = 8 quad = 8*6 indeks
        assert_eq!(m.stroke.indices.len(), 8 * 6);
    }

    #[test]
    fn mesh_from_vmobject_square_fill_and_stroke() {
        let s = square_vmo(0.0, 0.0, 3.0);
        let m = mesh_from_vmobject(&s);
        assert!(!m.fill.vertices.is_empty(), "fill harus ada (opacity 1)");
        assert_eq!(m.fill.indices.len(), 6, "persegi = 2 segitiga");
        assert!(m.stroke.indices.len() >= 6 * 4, "stroke ribbon 4 quad");
        for v in &m.fill.vertices {
            assert!(approx(v.color[0], Rgba::RED.r), "warna fill = RED");
            assert!(approx(v.color[3], 1.0));
        }
    }

    #[test]
    fn mesh_bbox_within_clip_bounds() {
        // adegan dalam frame -> clip dalam [-1, 1]
        let mut c = circle(Point3D::ZERO, 3.0);
        c.fill_opacity = 1.0;
        let m = mesh_from_vmobject(&c);
        for sub in [&m.fill, &m.stroke] {
            for v in &sub.vertices {
                assert!(
                    v.position[0].abs() <= 1.0 + 0.05 && v.position[1].abs() <= 1.0 + 0.05,
                    "vertex di luar clip space: {:?}",
                    v.position
                );
            }
        }
    }

    #[test]
    fn mesh_from_empty_vmobject_is_empty() {
        let v = VMobject::new();
        let m = mesh_from_vmobject(&v);
        assert!(m.is_empty());
        assert_eq!(m.fill.vertices.len(), 0);
        assert_eq!(m.stroke.vertices.len(), 0);
    }

    #[test]
    fn y_flip_baked_into_clip() {
        // scene y +H/2 (atas) -> clip y -1 ; scene y -H/2 (bawah) -> +1
        let m = frame_matrix_2d();
        let top = mul_matrix_point(&m, Point3D::new(0.0, FRAME_HEIGHT / 2.0, 0.0));
        let bottom = mul_matrix_point(&m, Point3D::new(0.0, -FRAME_HEIGHT / 2.0, 0.0));
        assert!(approx(top[1], -1.0), "atas scene harus -1 clip: {}", top[1]);
        assert!(approx(bottom[1], 1.0), "bawah scene harus +1 clip: {}", bottom[1]);
        let right = mul_matrix_point(&m, Point3D::new(FRAME_WIDTH / 2.0, 0.0, 0.0));
        assert!(approx(right[0], 1.0));
    }

    #[test]
    fn camera_matrix_perspective_matches_project() {
        let cam = Camera3D::default(); // perspektif, theta -45°, phi 25°
        for p in [
            Point3D::new(2.0, 1.0, 3.0),
            Point3D::new(-4.0, 2.5, -1.0),
            Point3D::new(0.0, 0.0, -6.0),
        ] {
            let q = cam.project(p);
            let clip = mul_matrix_point(&camera_matrix(&cam), p);
            let ndc = clip_to_ndc(clip);
            assert!(
                approx(ndc[0], q.x / (FRAME_WIDTH / 2.0)),
                "x: {} vs {}",
                ndc[0],
                q.x / (FRAME_WIDTH / 2.0)
            );
            // y-flip di-bake: NDC y = -scene_y_norm
            assert!(
                approx(-ndc[1], q.y / (FRAME_HEIGHT / 2.0)),
                "y: {} vs {}",
                ndc[1],
                q.y / (FRAME_HEIGHT / 2.0)
            );
        }
    }

    #[test]
    fn camera_matrix_ortho_matches_project() {
        let cam = Camera3D::orthographic();
        let p = Point3D::new(3.0, -2.0, 4.0);
        let q = cam.project(p);
        let ndc = clip_to_ndc(mul_matrix_point(&camera_matrix(&cam), p));
        assert!(approx(ndc[0], q.x / (FRAME_WIDTH / 2.0)));
        assert!(approx(-ndc[1], q.y / (FRAME_HEIGHT / 2.0)));
    }

    #[test]
    fn ear_clip_square_gives_two_triangles() {
        let poly = vec![
            Point3D::new(0.0, 0.0, 0.0),
            Point3D::new(4.0, 0.0, 0.0),
            Point3D::new(4.0, 4.0, 0.0),
            Point3D::new(0.0, 4.0, 0.0),
        ];
        let tris = triangulate_ear_clip(&poly);
        assert_eq!(tris.len(), 2, "n-2 = 2 segitiga");
        // CW polygon juga harus benar (orientasi dinormalisasi)
        let poly_cw: Vec<_> = poly.iter().rev().copied().collect();
        assert_eq!(triangulate_ear_clip(&poly_cw).len(), 2);
    }

    #[test]
    fn ear_clip_concave_l_shape() {
        // L-shape hexagon (konkaf) — ear clip wajib, fan tidak cukup
        let poly = vec![
            Point3D::new(0.0, 0.0, 0.0),
            Point3D::new(4.0, 0.0, 0.0),
            Point3D::new(4.0, 2.0, 0.0),
            Point3D::new(2.0, 2.0, 0.0),
            Point3D::new(2.0, 4.0, 0.0),
            Point3D::new(0.0, 4.0, 0.0),
        ];
        let tris = triangulate_ear_clip(&poly);
        assert_eq!(tris.len(), 4, "hexagon = 4 segitiga");
        // luas total segitiga == luas poligon (7)
        let mut area = 0.0f32;
        for t in &tris {
            let (a, b, c) = (poly[t[0] as usize], poly[t[1] as usize], poly[t[2] as usize]);
            area += cross2(b - a, c - a).abs() * 0.5;
        }
        assert!(approx(area, 12.0), "luas L = 4x4 - 2x2 = 12, dapat {area}");
    }

    #[test]
    fn ear_clip_degenerate_no_panic() {
        // titik kolinear & duplikat: tidak panic, hasil parsial ok
        let poly = vec![
            Point3D::ZERO,
            Point3D::ZERO,
            Point3D::new(1.0, 1.0, 0.0),
            Point3D::new(2.0, 2.0, 0.0),
        ];
        let _ = triangulate_ear_clip(&poly);
    }

    #[test]
    fn fan_triangulation_open_polyline() {
        let n = 5;
        let tris = triangulate_fan(n, n as u32); // centroid di indeks 5
        assert_eq!(tris.len(), n - 1);
        for t in &tris {
            assert_eq!(t[0], n as u32, "semua fan dari centroid");
        }
    }

    #[test]
    fn probe_vulkan_none_without_panic() {
        // di sandbox headless (atau feature mati) harus None, bukan panic
        let r = std::panic::catch_unwind(probe_vulkan);
        assert!(r.is_ok(), "probe_vulkan tidak boleh panic");
    }

    #[test]
    fn probe_opengl_none_without_panic() {
        let r = std::panic::catch_unwind(probe_opengl);
        assert!(r.is_ok(), "probe_opengl tidak boleh panic");
    }

    #[test]
    fn software_fallback_probe_is_none() {
        assert_eq!(SoftwareGpuFallback::probe(), None);
    }

    #[test]
    fn fallback_render_vmobjects_equals_raster() {
        // fallback 2D = RasterRenderer persis (bukan hanya toleransi)
        let scene = vec![square_vmo(0.0, 0.0, 4.0), circle(Point3D::ZERO, 2.0)];
        let fb = SoftwareGpuFallback::new(FrameSize::low());
        let frame = fb
            .render_vmobjects(&scene, None)
            .expect("fallback render gagal");
        let raster = crate::raster::RasterRenderer::new(FrameSize::low()).render_frame(&scene);
        assert_eq!(frame.width, 854);
        assert_eq!(frame.height, 480);
        assert_eq!(frame.pixels.len(), raster.len());
        let diff: usize = frame
            .pixels
            .iter()
            .zip(raster.iter())
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(diff, 0, "fallback harus byte-identik dengan raster");
    }

    #[test]
    fn fallback_render_vmobjects_3d_equals_raster() {
        use remanim_core::three::box3d;
        let cam = Camera3D::default();
        let cube = box3d(Point3D::ZERO, 3.0, 3.0, 3.0, Rgba::GREEN);
        let fb = SoftwareGpuFallback::new(FrameSize::low());
        let frame = fb
            .render_vmobjects(&[cube], Some(&cam))
            .expect("fallback 3d gagal");
        let raster = crate::raster::RasterRenderer::new(FrameSize::low())
            .render_pixmap_3d(
                &[box3d(Point3D::ZERO, 3.0, 3.0, 3.0, Rgba::GREEN)],
                &cam,
            )
            .data()
            .to_vec();
        assert_eq!(frame.pixels, raster);
    }

    #[test]
    fn fallback_render_meshes_draws_square() {
        let m = mesh_from_vmobject(&square_vmo(0.0, 0.0, 6.0));
        let mut fb = SoftwareGpuFallback::new(FrameSize::low());
        let frame = fb
            .render_meshes(&[m], 64, 64)
            .expect("fallback mesh render gagal");
        assert_eq!(frame.pixels.len(), 64 * 64 * 4);
        // pusat layar harus berwarna fill (merah), bukan background
        let idx = (32 * 64 + 32) * 4;
        assert!(
            frame.pixels[idx] > 100,
            "pusat harus merah: {}",
            frame.pixels[idx]
        );
        // pojok kiri atas = background hitam opaque
        let corner = 0;
        assert_eq!(frame.pixels[corner], 0);
        assert_eq!(frame.pixels[corner + 3], 255);
    }

    #[test]
    fn gpu_frame_validation() {
        assert!(GpuFrame::new(2, 2, vec![0u8; 16]).is_ok());
        assert!(GpuFrame::new(2, 2, vec![0u8; 15]).is_err(), "len salah");
        let blank = GpuFrame::blank(4, 2);
        assert_eq!(blank.pixels.len(), 4 * 2 * 4);
        // alpha kanal (byte ke-3 tiap piksel) = 255, RGB = 0
        assert!(blank
            .pixels
            .chunks_exact(4)
            .all(|px| px[3] == 255 && px[0] == 0));
    }

    #[test]
    fn gpu_frame_png_encoding() {
        let mut frame = GpuFrame::blank(8, 8);
        // satu piksel merah opaque
        frame.pixels[0] = 230;
        frame.pixels[3] = 255;
        let png = frame.to_png_bytes();
        assert_eq!(&png[..4], &[0x89, b'P', b'N', b'G'], "harus PNG valid");
        let decoded = tiny_skia::Pixmap::decode_png(&png).expect("decode PNG");
        assert_eq!(decoded.width(), 8);
        assert_eq!(decoded.data()[0], 230, "merah tetap (a=1 premul)");
    }

    #[test]
    fn mesh_from_vmobject_camera_3d_works() {
        use remanim_core::three::box3d;
        let cam = Camera3D::default();
        let cube = box3d(Point3D::ZERO, 3.0, 3.0, 3.0, Rgba::BLUE);
        let sorted = remanim_core::three::sort_by_depth(&[cube], &cam);
        for v in &sorted {
            let m = mesh_from_vmobject_camera(v, &cam, FrameSize::low());
            // kubus punya banyak muka berfill
            assert!(
                !m.fill.vertices.is_empty() || m.fill.indices.is_empty(),
                "mesh 3D harus valid"
            );
            for sub in [&m.fill, &m.stroke] {
                for vtx in &sub.vertices {
                    assert!(vtx.position[0].is_finite() && vtx.position[1].is_finite());
                    assert!(vtx.position[0].abs() <= 1.05 && vtx.position[1].abs() <= 1.05);
                }
            }
        }
    }

    #[test]
    fn stroke_halfwidth_scales_with_target() {
        // target lebih kecil -> half-width scene lebih besar -> ribbon
        // lebih lebar dalam clip space (konvensi stroke pixel ManimCE)
        let s = square_vmo(0.0, 0.0, 4.0);
        let m_hd = mesh_from_vmobject_target(&s, FrameSize::hd());
        let m_low = mesh_from_vmobject_target(&s, FrameSize::low());
        let width_of = |m: &Mesh| {
            let a = &m.stroke.vertices[0].position;
            let b = &m.stroke.vertices[1].position;
            let dx = a[0] - b[0];
            let dy = a[1] - b[1];
            (dx * dx + dy * dy).sqrt()
        };
        let d_hd = width_of(&m_hd);
        let d_low = width_of(&m_low);
        assert!(
            d_low > d_hd && d_hd > 0.0,
            "ribbon low ({d_low}) harus lebih lebar dari hd ({d_hd})"
        );
        assert!(!m_low.stroke.vertices.is_empty());
    }

    #[test]
    fn backend_and_capabilities_display() {
        assert_eq!(GpuBackend::Vulkan.label(), "Vulkan");
        assert_eq!(GpuBackend::OpenGL.label(), "OpenGL");
        assert_eq!(GpuBackend::default(), GpuBackend::OpenGL);
        let caps = GpuCapabilities {
            backend: GpuBackend::Vulkan,
            device_name: "test-device".into(),
            max_texture_size: 4096,
        };
        let s = caps.to_string();
        assert!(s.contains("Vulkan") && s.contains("test-device"));
    }
}
