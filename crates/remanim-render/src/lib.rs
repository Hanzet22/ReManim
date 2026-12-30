//! ReManim renderer.
//!
//! Jalur render sesuai filosofi gabungan CE + GL:
//! - `raster`: offline, frame-by-frame ke PNG (ala ManimCE Cairo),
//!   dengan supersampling AA opsional ([`downsample_pixmap`], SSAA)
//! - `photo` : export foto PNG transparan / JPEG + **APNG** animasi
//! - `video` : frame -> MP4 / WebM / GIF / PNG sequence
//! - `gpu`   : render offscreen via **OpenGL** (feature `opengl`) dan
//!             **Vulkan** (feature `vulkan`) dengan fallback software
//!             satu API — arsitektur ala ManimGL

pub mod gpu;
pub mod photo;
pub mod raster;
pub mod video;

pub use gpu::{
    camera_matrix, clip_to_ndc, frame_matrix_2d, mesh_from_vmobject, mesh_from_vmobject_camera,
    mesh_from_vmobject_target, probe_all, probe_opengl, probe_vulkan, anchor_polyline, triangulate_ear_clip,
    triangulate_fan, GpuBackend, GpuCapabilities, GpuError, GpuFrame, GpuRenderer, Mat4, Mesh,
    MeshVertex, SoftwareGpuFallback, SubMesh, FRAGMENT_SHADER_GLSL, VERTEX_SHADER_GLSL,
};
pub use photo::{apng_bytes, pixmap_to_straight_rgba, save_apng, PhotoConfig, PhotoExporter};
pub use raster::{downsample_pixmap, pixmap_to_png_bytes, FrameSize, RasterRenderer};
pub use remanim_core::three::{sort_by_depth, Camera3D};
pub use video::{
    container_from_path, probe_ffmpeg, Container, FrameCallback, Quality, RenderConfig, VideoWriter,
};
