//! Frame path Vulkan: clear color + readback buffer, resize, dan impl
//! trait [`GpuFrameRenderer`]. (Dipecah dari vulkan.rs — verbatim.)

use ash::vk;
use ash::vk::Handle as _;
use ash::Device as AshDevice;
use remanim_core::mobject::VMobject;

use super::device::full_color_range;
use super::renderer::VulkanRenderer;
use crate::backend::{GpuDeviceInfo, GpuError, GpuFrame, GpuFrameRenderer};

impl VulkanRenderer {
    /// Record + submit clear color image, baca balik ke [`GpuFrame`].
    ///
    /// Urutan command: barrier UNDEFINED -> TRANSFER_DST_OPTIMAL,
    /// `vkCmdClearColorImage`, barrier -> TRANSFER_SRC_OPTIMAL,
    /// `vkCmdCopyImageToBuffer` (`bufferRowLength = 0` = tightly packed),
    /// barrier TRANSFER -> HOST, submit + wait fence, map -> copy.
    pub(super) fn clear_color_image(&mut self, r: f32, g: f32, b: f32) -> Result<GpuFrame, GpuError> {
        if self.image.is_null() || self.dst_buffer.is_null() || self.command_buffer.is_null() {
            return Err(GpuError::Context(
                "resource offscreen belum siap (konstruksi/resize gagal?)".into(),
            ));
        }
        let d: &AshDevice = &self.device;
        let range = full_color_range();
        let size = self.frame_bytes();
        // SAFETY: semua handle dibuat oleh new/resize dan masih valid;
        // fence di-reset dulu karena operasi sebelumnya pasti sudah selesai
        // (setiap submit selalu diakhiri wait_for_fences).
        unsafe {
            d.reset_fences(&[self.fence])
                .map_err(|e| GpuError::Transfer(format!("gagal reset fence: {e}")))?;
            d.reset_command_buffer(
                self.command_buffer,
                vk::CommandBufferResetFlags::RELEASE_RESOURCES,
            )
            .map_err(|e| GpuError::Transfer(format!("gagal reset command buffer: {e}")))?;
            d.begin_command_buffer(
                self.command_buffer,
                &vk::CommandBufferBeginInfo {
                    flags: vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT,
                    ..Default::default()
                },
            )
            .map_err(|e| GpuError::Transfer(format!("gagal begin command buffer: {e}")))?;

            // UNDEFINED -> TRANSFER_DST_OPTIMAL (siap menerima clear).
            let to_dst = vk::ImageMemoryBarrier {
                src_access_mask: vk::AccessFlags::empty(),
                dst_access_mask: vk::AccessFlags::TRANSFER_WRITE,
                old_layout: vk::ImageLayout::UNDEFINED,
                new_layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                image: self.image,
                subresource_range: range,
                ..Default::default()
            };
            d.cmd_pipeline_barrier(
                self.command_buffer,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_dst],
            );

            // Clear warna solid, alpha penuh.
            let clear = vk::ClearColorValue {
                float32: [r, g, b, 1.0],
            };
            d.cmd_clear_color_image(
                self.command_buffer,
                self.image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &clear,
                &[range],
            );

            // TRANSFER_DST_OPTIMAL -> TRANSFER_SRC_OPTIMAL (siap disalin).
            let to_src = vk::ImageMemoryBarrier {
                src_access_mask: vk::AccessFlags::TRANSFER_WRITE,
                dst_access_mask: vk::AccessFlags::TRANSFER_READ,
                old_layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                new_layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                src_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                dst_queue_family_index: vk::QUEUE_FAMILY_IGNORED,
                image: self.image,
                subresource_range: range,
                ..Default::default()
            };
            d.cmd_pipeline_barrier(
                self.command_buffer,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_src],
            );

            // Copy image -> buffer. bufferRowLength/Height = 0 berarti
            // tightly packed (tanpa padding), baris atas dulu (origin
            // Vulkan kiri-atas) — langsung cocok dengan konvensi GpuFrame.
            let copy = vk::BufferImageCopy {
                buffer_offset: 0,
                buffer_row_length: 0,
                buffer_image_height: 0,
                image_subresource: vk::ImageSubresourceLayers {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    mip_level: 0,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                image_offset: vk::Offset3D::default(),
                image_extent: vk::Extent3D {
                    width: self.width,
                    height: self.height,
                    depth: 1,
                },
                ..Default::default()
            };
            d.cmd_copy_image_to_buffer(
                self.command_buffer,
                self.image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                self.dst_buffer,
                &[copy],
            );

            // TRANSFER -> HOST: jaminan hasil copy terlihat oleh map
            // (dengan HOST_COHERENT ini redundant, tapi eksplisit).
            let to_host = vk::MemoryBarrier {
                src_access_mask: vk::AccessFlags::TRANSFER_WRITE,
                dst_access_mask: vk::AccessFlags::HOST_READ,
                ..Default::default()
            };
            d.cmd_pipeline_barrier(
                self.command_buffer,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::HOST,
                vk::DependencyFlags::empty(),
                &[to_host],
                &[],
                &[],
            );

            d.end_command_buffer(self.command_buffer)
                .map_err(|e| GpuError::Transfer(format!("gagal end command buffer: {e}")))?;

            let submit = vk::SubmitInfo {
                command_buffer_count: 1,
                p_command_buffers: [self.command_buffer].as_ptr(),
                ..Default::default()
            };
            d.queue_submit(self.graphics_queue, &[submit], self.fence)
                .map_err(|e| GpuError::Transfer(format!("gagal submit: {e}")))?;
            d.wait_for_fences(&[self.fence], true, u64::MAX)
                .map_err(|e| GpuError::Transfer(format!("gagal menunggu fence: {e}")))?;

            // Map + salin ke buffer host. HOST_COHERENT membuat tulisan
            // device langsung terlihat tanpa flush memori.
            let ptr = d
                .map_memory(self.dst_memory, 0, size as u64, vk::MemoryMapFlags::empty())
                .map_err(|e| GpuError::Transfer(format!("gagal map memori: {e}")))?;
            let mut rgba = vec![0u8; size];
            // SAFETY: buffer host berukuran tepat `size` byte, baru
            // dialokasikan (belum ada referensi lain), ptr valid sepanjang
            // `size` byte karena map sukses dengan rentang yang sama.
            std::ptr::copy_nonoverlapping(ptr.cast::<u8>(), rgba.as_mut_ptr(), size);
            // SAFETY: rentang yang sama dengan yang dipanggil map_memory.
            d.unmap_memory(self.dst_memory);
            Ok(GpuFrame {
                width: self.width,
                height: self.height,
                rgba,
            })
        }
    }

    /// Ganti ukuran attachment offscreen (image, memori, view, buffer,
    /// framebuffer). Render pass & pipeline dipertahankan (format sama).
    pub(super) fn recreate_targets(&mut self, width: u32, height: u32) -> Result<(), GpuError> {
        // SAFETY: destroy resource lama setelah device idle, lalu buat
        // ulang; kegagalan di tengah meninggalkan field null (guard di
        // clear_test/Drop menanganinya tanpa UB).
        unsafe {
            let d: &AshDevice = &self.device;
            d.device_wait_idle()
                .map_err(|e| GpuError::Context(format!("device_wait_idle gagal: {e}")))?;
            if !self.framebuffer.is_null() {
                d.destroy_framebuffer(self.framebuffer, None);
                self.framebuffer = vk::Framebuffer::null();
            }
            if !self.image_view.is_null() {
                d.destroy_image_view(self.image_view, None);
                self.image_view = vk::ImageView::null();
            }
            if !self.image.is_null() {
                d.destroy_image(self.image, None);
                self.image = vk::Image::null();
            }
            if !self.image_memory.is_null() {
                d.free_memory(self.image_memory, None);
                self.image_memory = vk::DeviceMemory::null();
            }
            if !self.dst_buffer.is_null() {
                d.destroy_buffer(self.dst_buffer, None);
                self.dst_buffer = vk::Buffer::null();
            }
            if !self.dst_memory.is_null() {
                d.free_memory(self.dst_memory, None);
                self.dst_memory = vk::DeviceMemory::null();
            }
            self.width = width;
            self.height = height;
            self.create_image_and_memory()?;
            self.create_readback_buffer()?;
            self.create_framebuffer()?;
        }
        Ok(())
    }
}

impl GpuFrameRenderer for VulkanRenderer {
    fn info(&self) -> &GpuDeviceInfo {
        &self.device_info
    }

    fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<(), GpuError> {
        if width == 0 || height == 0 {
            return Err(GpuError::Invalid(format!(
                "ukuran frame harus > 0 (dapat {width}x{height})"
            )));
        }
        if width == self.width && height == self.height {
            return Ok(());
        }
        self.recreate_targets(width, height)
    }

    /// Fase 8: scaffolding saja. Geometri VMobject dieksekusi di Fase 9.
    fn render_frame(&mut self, _vmobjects: &[VMobject]) -> Result<GpuFrame, GpuError> {
        Err(GpuError::Invalid(
            "pipeline geometri belum aktif (Fase 9); gunakan clear_test \
             untuk smoke test Vulkan"
                .into(),
        ))
    }

    fn clear_test(&mut self, r: f32, g: f32, b: f32) -> Result<GpuFrame, GpuError> {
        self.clear_color_image(r, g, b)
    }
}
