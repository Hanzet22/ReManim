//! ReManim GPU — backend render OpenGL & Vulkan, headless (tanpa window).
//!
//! Filosofi ala ManimGL (GPU raster) tapi tetap cocok dengan pipeline
//! offline ReManim: frame GPU dibaca balik sebagai RGBA8 dan bisa langsung
//! di-encode PNG/MP4 via `remanim-render`.
//!
//! ```no_run
//! use remanim_gpu::dispatch::{resolve, BackendChoice};
//! let resolved = resolve(BackendChoice::Auto).unwrap();
//! println!("{resolved:?}"); // Gpu(info) bila ada GPU, Cpu bila tidak
//! ```

pub mod backend;
pub mod dispatch;
pub mod opengl;
pub mod vulkan;

pub use backend::{
    probe_all, GpuBackend, GpuDeviceInfo, GpuError, GpuFrame, GpuFrameRenderer,
};
pub use dispatch::*;
pub use opengl::*;
pub use vulkan::*;
