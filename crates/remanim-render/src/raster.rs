//! Raster renderer skeleton: VMobject -> pixel buffer.
//! Implementasi penuh akan pakai lyon untuk tessellation + fill/stroke.

use remanim_core::mobject::VMobject;

/// Resolusi frame.
#[derive(Debug, Clone, Copy)]
pub struct FrameSize {
    pub width: u32,
    pub height: u32,
}

impl Default for FrameSize {
    fn default() -> Self {
        // 1920x1080, default ManimCE
        Self { width: 1920, height: 1080 }
    }
}

/// Rasterizer offline.
#[derive(Debug, Clone, Copy)]
pub struct RasterRenderer {
    pub size: FrameSize,
}

impl RasterRenderer {
    pub fn new(size: FrameSize) -> Self {
        Self { size }
    }

    /// Render satu frame (placeholder — mengembalikan buffer kosong).
    pub fn render_frame(&self, _vmobjects: &[VMobject]) -> Vec<u8> {
        vec![0u8; (self.size.width * self.size.height * 4) as usize]
    }
}
