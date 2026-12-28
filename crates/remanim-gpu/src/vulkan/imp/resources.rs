//! Resource offscreen Vulkan: image RGBA8 + memori, buffer readback,
//! command pool/buffer + fence. (Dipecah dari vulkan.rs — verbatim.)

use ash::vk;
use ash::Device as AshDevice;

use super::device::find_memory_type;
use super::renderer::VulkanRenderer;
use crate::backend::GpuError;

impl VulkanRenderer {
    /// Image RGBA8 + device memory DEVICE_LOCAL + image view.
    ///
    /// Field hanya diisi saat semua langkah sukses; kegagalan di tengah
    /// membersihkan resource parsial dan membiarkan field null.
    pub(super) unsafe fn create_image_and_memory(&mut self) -> Result<(), GpuError> {
        let d: &AshDevice = &self.device;
        // SAFETY: device valid; semua handle baru dibuat di fungsi ini.
        let image = unsafe {
            d.create_image(
                &vk::ImageCreateInfo {
                    image_type: vk::ImageType::TYPE_2D,
                    format: vk::Format::R8G8B8A8_UNORM,
                    extent: vk::Extent3D {
                        width: self.width,
                        height: self.height,
                        depth: 1,
                    },
                    mip_levels: 1,
                    array_layers: 1,
                    samples: vk::SampleCountFlags::TYPE_1,
                    tiling: vk::ImageTiling::OPTIMAL,
                    usage: vk::ImageUsageFlags::COLOR_ATTACHMENT
                        | vk::ImageUsageFlags::TRANSFER_SRC,
                    sharing_mode: vk::SharingMode::EXCLUSIVE,
                    initial_layout: vk::ImageLayout::UNDEFINED,
                    ..Default::default()
                },
                None,
            )
        }
        .map_err(|e| GpuError::Context(format!("gagal membuat image offscreen: {e}")))?;
        // SAFETY: image baru saja dibuat.
        let reqs = unsafe { d.get_image_memory_requirements(image) };
        // SAFETY: physical_device milik instance yang membuat device ini.
        let mem_props = unsafe {
            self.instance
                .get_physical_device_memory_properties(self.physical_device)
        };
        let type_bits = reqs.memory_type_bits;
        // Utamakan DEVICE_LOCAL (GPU memory); fallback ke tipe apa pun
        // (mis. implementasi software) supaya tetap berfungsi di CI.
        let idx = find_memory_type(&mem_props, type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)
            .or_else(|| find_memory_type(&mem_props, type_bits, vk::MemoryPropertyFlags::empty()))
            .ok_or_else(|| {
                GpuError::Context("tidak ada tipe memori yang cocok untuk image".into())
            })?;
        let memory = match unsafe {
            d.allocate_memory(
                &vk::MemoryAllocateInfo {
                    allocation_size: reqs.size,
                    memory_type_index: idx,
                    ..Default::default()
                },
                None,
            )
        } {
            Ok(m) => m,
            Err(e) => {
                // SAFETY: image baru dibuat, belum pernah dipakai.
                unsafe { d.destroy_image(image, None) };
                return Err(GpuError::Context(format!("gagal alokasi memori image: {e}")));
            }
        };
        if let Err(e) = unsafe { d.bind_image_memory(image, memory, 0) } {
            // SAFETY: keduanya baru dibuat, tidak sedang dipakai GPU.
            unsafe {
                d.free_memory(memory, None);
                d.destroy_image(image, None);
            }
            return Err(GpuError::Context(format!("gagal bind memori image: {e}")));
        }
        let view = match unsafe {
            d.create_image_view(
                &vk::ImageViewCreateInfo {
                    image,
                    view_type: vk::ImageViewType::TYPE_2D,
                    format: vk::Format::R8G8B8A8_UNORM,
                    subresource_range: super::device::full_color_range(),
                    ..Default::default()
                },
                None,
            )
        } {
            Ok(v) => v,
            Err(e) => {
                // SAFETY: keduanya baru dibuat, tidak sedang dipakai GPU.
                unsafe {
                    d.free_memory(memory, None);
                    d.destroy_image(image, None);
                }
                return Err(GpuError::Context(format!("gagal membuat image view: {e}")));
            }
        };
        self.image = image;
        self.image_memory = memory;
        self.image_view = view;
        Ok(())
    }

    /// Buffer readback TRANSFER_DST + memory HOST_VISIBLE|HOST_COHERENT.
    pub(super) unsafe fn create_readback_buffer(&mut self) -> Result<(), GpuError> {
        let d: &AshDevice = &self.device;
        let size = self.frame_bytes();
        // SAFETY: device valid; handle baru dibuat di fungsi ini.
        let buffer = unsafe {
            d.create_buffer(
                &vk::BufferCreateInfo {
                    size: size as vk::DeviceSize,
                    usage: vk::BufferUsageFlags::TRANSFER_DST,
                    sharing_mode: vk::SharingMode::EXCLUSIVE,
                    ..Default::default()
                },
                None,
            )
        }
        .map_err(|e| GpuError::Context(format!("gagal membuat buffer readback: {e}")))?;
        // SAFETY: buffer baru saja dibuat.
        let reqs = unsafe { d.get_buffer_memory_requirements(buffer) };
        // SAFETY: physical_device milik instance yang membuat device ini.
        let mem_props = unsafe {
            self.instance
                .get_physical_device_memory_properties(self.physical_device)
        };
        let idx = find_memory_type(
            &mem_props,
            reqs.memory_type_bits,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )
        .ok_or_else(|| {
            GpuError::Context(
                "tidak ada tipe memori HOST_VISIBLE|HOST_COHERENT untuk buffer readback".into(),
            )
        })
        .inspect_err(|_| {
            // SAFETY: buffer baru dibuat, belum pernah dipakai.
            unsafe { d.destroy_buffer(buffer, None) };
        })?;
        let memory = match unsafe {
            d.allocate_memory(
                &vk::MemoryAllocateInfo {
                    allocation_size: reqs.size,
                    memory_type_index: idx,
                    ..Default::default()
                },
                None,
            )
        } {
            Ok(m) => m,
            Err(e) => {
                // SAFETY: buffer baru dibuat, belum pernah dipakai.
                unsafe { d.destroy_buffer(buffer, None) };
                return Err(GpuError::Context(format!("gagal alokasi memori buffer: {e}")));
            }
        };
        if let Err(e) = unsafe { d.bind_buffer_memory(buffer, memory, 0) } {
            // SAFETY: keduanya baru dibuat, tidak sedang dipakai GPU.
            unsafe {
                d.free_memory(memory, None);
                d.destroy_buffer(buffer, None);
            }
            return Err(GpuError::Context(format!("gagal bind memori buffer: {e}")));
        }
        self.dst_buffer = buffer;
        self.dst_memory = memory;
        Ok(())
    }

    /// Command pool + command buffer (satu, reusable) + fence.
    pub(super) unsafe fn create_command_resources(&mut self) -> Result<(), GpuError> {
        let d: &AshDevice = &self.device;
        // SAFETY: device valid; handle baru dibuat di fungsi ini.
        let pool = unsafe {
            d.create_command_pool(
                &vk::CommandPoolCreateInfo {
                    // RESET_COMMAND_BUFFER: command buffer boleh di-reset
                    // satu-satu antar frame (tanpa reset pool).
                    flags: vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER,
                    queue_family_index: self.graphics_family,
                    ..Default::default()
                },
                None,
            )
        }
        .map_err(|e| GpuError::Context(format!("gagal membuat command pool: {e}")))?;
        let command_buffer = match unsafe {
            d.allocate_command_buffers(&vk::CommandBufferAllocateInfo {
                command_pool: pool,
                level: vk::CommandBufferLevel::PRIMARY,
                command_buffer_count: 1,
                ..Default::default()
            })
        } {
            Ok(cbs) => cbs[0],
            Err(e) => {
                // SAFETY: pool baru dibuat, tidak ada pending work.
                unsafe { d.destroy_command_pool(pool, None) };
                return Err(GpuError::Context(format!("gagal alokasi command buffer: {e}")));
            }
        };
        let fence = match unsafe {
            d.create_fence(&vk::FenceCreateInfo::default(), None)
        } {
            Ok(f) => f,
            Err(e) => {
                // SAFETY: pool baru dibuat, tidak ada pending work.
                unsafe { d.destroy_command_pool(pool, None) };
                return Err(GpuError::Context(format!("gagal membuat fence: {e}")));
            }
        };
        self.command_pool = pool;
        self.command_buffer = command_buffer;
        self.fence = fence;
        Ok(())
    }
}
