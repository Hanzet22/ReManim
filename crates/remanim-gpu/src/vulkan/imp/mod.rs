//! Modul implementasi Vulkan (feature "vulkan") — submodul:
//! spirv (SPIR-V embedded), device (loader/instance/queue), renderer
//! (struct + probe + Drop), resources (image/buffer/cmd), pass (render
//! pass/framebuffer/pipeline), frames (clear/readback + trait impl).
//! Perilaku identik dengan implementasi satu-file asli Fase 8.

mod device;
mod frames;
mod pass;
mod renderer;
mod resources;
mod spirv;

#[cfg(test)]
mod tests;

pub(crate) use renderer::VulkanRenderer;
