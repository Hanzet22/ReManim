//! ReManim renderer.
//!
//! Jalur render sesuai filosofi gabungan CE + GL:
//! - `raster`: offline, frame-by-frame ke PNG (ala ManimCE Cairo)
//! - `photo` : export foto PNG transparan / JPEG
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
pub use photo::{PhotoConfig, PhotoExporter};
pub use raster::{FrameSize, RasterRenderer};
pub use remanim_core::three::{sort_by_depth, Camera3D};
pub use video::{probe_ffmpeg, Container, FrameCallback, Quality, RenderConfig, VideoWriter};
