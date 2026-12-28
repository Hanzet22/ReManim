//! ReManim renderer.
//!
//! Jalur-jalur render sesuai filosofi gabungan CE + GL:
//! - `raster` : offline, frame-by-frame ke PNG (ala ManimCE Cairo),
//!   dengan dukungan background transparan
//! - `video`  : frame PNG -> MP4/GIF via ffmpeg subprocess
//! - `photo`  : still image PNG/JPEG beresolusi preset (ala `--format=png`)
//! - `gpu`    : real-time via wgpu (ala ManimGL) — menyusul

pub mod photo;
pub mod quality;
pub mod raster;
pub mod video;

pub use photo::{PhotoOptions, PhotoRenderer};
pub use quality::QualityPreset;
pub use raster::{FrameSize, RasterRenderer};
pub use remanim_core::three::{sort_by_depth, Camera3D};
pub use video::{VideoFormat, VideoWriter, write_frame_sequence};
