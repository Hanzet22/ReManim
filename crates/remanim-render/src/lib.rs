//! ReManim renderer.
//!
//! Dua jalur render sesuai filosofi gabungan CE + GL:
//! - `raster`: offline, frame-by-frame ke PNG (ala ManimCE Cairo)
//! - `gpu`   : real-time via wgpu (ala ManimGL) — menyusul

pub mod raster;
pub mod video;

pub use raster::{FrameSize, RasterRenderer};
pub use remanim_core::three::{sort_by_depth, Camera3D};
pub use video::VideoWriter;
