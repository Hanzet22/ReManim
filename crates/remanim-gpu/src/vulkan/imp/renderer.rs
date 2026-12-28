//! Renderer Vulkan headless: struct, probe, konstruk, dan disposal.
//! (Dipecah dari vulkan.rs — verbatim; field `pub(super)` supaya impl
//! block di modul sibling (`resources`, `pass`, `frames`) bisa mengakses.)

use std::mem::ManuallyDrop;

use ash::vk;
use ash::vk::Handle as _;
use ash::{Device as AshDevice, Entry, Instance as AshInstance};

use super::device::{build_device_info, create_device, create_instance, load_entry, pick_physical_device};
use crate::backend::{GpuDeviceInfo, GpuError};

/// Renderer Vulkan headless.
///
/// Semua resource Vulkan dimiliki struct ini dan di-destroy penuh di
/// [`Drop::drop`]. Field `instance`/`device` dibungkus [`ManuallyDrop`]
/// supaya disposal eksplisit di `Drop` kita (destroy_device ->
/// destroy_instance) dan tidak terjadi destroy ganda oleh Drop ash.
pub struct VulkanRenderer {
    pub(super) device_info: GpuDeviceInfo,
    pub(super) width: u32,
    pub(super) height: u32,

    // entry harus drop terakhir (menjaga libvulkan tetap termuat).
    // Diakses secara destruktif lewat Drop impl, bukan metode —
    // dead_code diredam secara eksplisit.
    #[allow(dead_code)]
    pub(super) entry: Entry,
    pub(super) instance: ManuallyDrop<AshInstance>,
    pub(super) device: ManuallyDrop<AshDevice>,
    pub(super) physical_device: vk::PhysicalDevice,

    pub(super) graphics_family: u32,
    // Family/queue transfer terpisah dipakai di Fase 9 (upload geometri);
    // disiapkan sekarang agar konstruksi device tidak berubah lagi.
    #[allow(dead_code)]
    pub(super) transfer_family: u32,
    pub(super) graphics_queue: vk::Queue,
    #[allow(dead_code)]
    pub(super) transfer_queue: vk::Queue,

    // Attachment offscreen + readback. Null berarti belum dibuat
    // (mis. resize gagal) — Drop dan clear_test memeriksa null dulu.
    pub(super) image: vk::Image,
    pub(super) image_memory: vk::DeviceMemory,
    pub(super) image_view: vk::ImageView,
    pub(super) dst_buffer: vk::Buffer,
    pub(super) dst_memory: vk::DeviceMemory,

    pub(super) command_pool: vk::CommandPool,
    pub(super) command_buffer: vk::CommandBuffer,
    pub(super) fence: vk::Fence,

    // Scaffold graphics pipeline (Fase 8).
    pub(super) render_pass: vk::RenderPass,
    pub(super) framebuffer: vk::Framebuffer,
    pub(super) pipeline_layout: vk::PipelineLayout,
    pub(super) pipeline: vk::Pipeline,
}

impl std::fmt::Debug for VulkanRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VulkanRenderer")
            .field("info", &self.device_info)
            .field("size", &(self.width, self.height))
            .finish()
    }
}

impl VulkanRenderer {
    /// Proba ketersediaan backend Vulkan: muat loader, buat instance,
    /// enumerasi physical device, pilih terbaik. Tidak menyimpan state
    /// apa pun (instance di-destroy penuh sebelum return) dan tidak
    /// panic bila libvulkan/ICD tidak ada.
    pub fn probe() -> Result<GpuDeviceInfo, GpuError> {
        let entry = load_entry()?;
        // ManuallyDrop: destroy_instance eksplisit di bawah pada semua
        // jalur; mencegah Drop ash memanggil destroy_instance lagi.
        let instance = ManuallyDrop::new(
            // SAFETY: entry valid dan hidup selama instance dipakai.
            unsafe { create_instance(&entry)? },
        );
        let result = Self::probe_with(&instance);
        // SAFETY: instance hanya dipakai oleh probe_with di atas; setelah
        // destroy tidak ada lagi panggilan Vulkan yang memakainya.
        unsafe { instance.destroy_instance(None) };
        result
    }

    /// Enumerasi + seleksi device (bagian bersama probe).
    fn probe_with(instance: &AshInstance) -> Result<GpuDeviceInfo, GpuError> {
        // SAFETY: instance valid.
        let devices = unsafe { instance.enumerate_physical_devices() }.map_err(|e| {
            GpuError::Context(format!("gagal enumerasi physical device: {e}"))
        })?;
        if devices.is_empty() {
            return Err(GpuError::Unavailable(
                "Vulkan",
                "loader Vulkan termuat, tapi tidak ada physical device \
                 (ICD/driver GPU tidak terpasang)"
                    .into(),
            ));
        }
        pick_physical_device(instance, &devices)
            .map(|(_, props)| build_device_info(&props))
            .ok_or_else(|| {
                GpuError::Unavailable("Vulkan", "tidak ada physical device yang cocok".into())
            })
    }

    /// Buat renderer offscreen persisten (image, buffer readback, command
    /// buffer, fence, render pass, framebuffer, graphics pipeline).
    pub fn new(width: u32, height: u32) -> Result<Self, GpuError> {
        if width == 0 || height == 0 {
            return Err(GpuError::Invalid(format!(
                "ukuran frame harus > 0 (dapat {width}x{height})"
            )));
        }
        let entry = load_entry()?;
        // SAFETY: entry valid. Kalau langkah berikutnya gagal, instance
        // di-drop otomatis oleh ash (destroy_instance) saat keluar scope.
        let instance = unsafe { create_instance(&entry)? };
        // SAFETY: instance valid.
        let devices = unsafe { instance.enumerate_physical_devices() }.map_err(|e| {
            GpuError::Context(format!("gagal enumerasi physical device: {e}"))
        })?;
        if devices.is_empty() {
            return Err(GpuError::Unavailable(
                "Vulkan",
                "loader Vulkan termuat, tapi tidak ada physical device \
                 (ICD/driver GPU tidak terpasang)"
                    .into(),
            ));
        }
        let (physical_device, props) = pick_physical_device(&instance, &devices).ok_or_else(
            || GpuError::Unavailable("Vulkan", "tidak ada physical device yang cocok".into()),
        )?;
        let device_info = build_device_info(&props);
        // SAFETY: physical_device berasal dari enumerasi instance ini.
        let (device, graphics_family, transfer_family) =
            unsafe { create_device(&instance, physical_device)? };
        // SAFETY: queue family sudah divalidasi saat membuat device.
        let graphics_queue = unsafe { device.get_device_queue(graphics_family, 0) };
        let transfer_queue = unsafe { device.get_device_queue(transfer_family, 0) };

        let mut renderer = VulkanRenderer {
            device_info,
            width,
            height,
            entry,
            instance: ManuallyDrop::new(instance),
            device: ManuallyDrop::new(device),
            physical_device,
            graphics_family,
            transfer_family,
            graphics_queue,
            transfer_queue,
            image: vk::Image::null(),
            image_memory: vk::DeviceMemory::null(),
            image_view: vk::ImageView::null(),
            dst_buffer: vk::Buffer::null(),
            dst_memory: vk::DeviceMemory::null(),
            command_pool: vk::CommandPool::null(),
            command_buffer: vk::CommandBuffer::null(),
            fence: vk::Fence::null(),
            render_pass: vk::RenderPass::null(),
            framebuffer: vk::Framebuffer::null(),
            pipeline_layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
        };
        // Sisa resource: bila ada langkah gagal, renderer di-drop dan
        // Drop membersihkan semua yang sudah dibuat (null-safe).
        if let Err(e) = unsafe { super::pass::init_resources(&mut renderer) } {
            drop(renderer);
            return Err(e);
        }
        Ok(renderer)
    }

    /// Ukuran data RGBA8 frame saat ini.
    pub(super) fn frame_bytes(&self) -> usize {
        self.width as usize * self.height as usize * 4
    }
}

/// Disposal penuh: pipeline -> layout -> framebuffer -> render pass ->
/// view -> fence -> command pool (membebaskan command buffer) ->
/// buffer+memori -> image+memori -> device -> instance.
impl Drop for VulkanRenderer {
    fn drop(&mut self) {
        // SAFETY: dipanggil tepat sekali oleh runtime; semua handle
        // dibuat/dimiliki VulkanRenderer. Field null dilewati (konstruksi
        // parsial aman). destroy_device lalu destroy_instance dilakukan
        // eksplisit lewat ManuallyDrop::drop (Drop ash yang sesungguhnya)
        // — ManuallyDrop mencegah destroy ganda, dan `entry` baru
        // diturunkan setelah body ini selesai sehingga libvulkan tetap
        // termuat sampai semua panggilan Vulkan berhenti.
        unsafe {
            let d: &AshDevice = &self.device;
            if !self.pipeline.is_null() {
                d.destroy_pipeline(self.pipeline, None);
            }
            if !self.pipeline_layout.is_null() {
                d.destroy_pipeline_layout(self.pipeline_layout, None);
            }
            if !self.framebuffer.is_null() {
                d.destroy_framebuffer(self.framebuffer, None);
            }
            if !self.render_pass.is_null() {
                d.destroy_render_pass(self.render_pass, None);
            }
            if !self.image_view.is_null() {
                d.destroy_image_view(self.image_view, None);
            }
            if !self.fence.is_null() {
                d.destroy_fence(self.fence, None);
            }
            if !self.command_pool.is_null() {
                d.destroy_command_pool(self.command_pool, None);
            }
            if !self.dst_buffer.is_null() {
                d.destroy_buffer(self.dst_buffer, None);
            }
            if !self.dst_memory.is_null() {
                d.free_memory(self.dst_memory, None);
            }
            if !self.image.is_null() {
                d.destroy_image(self.image, None);
            }
            if !self.image_memory.is_null() {
                d.free_memory(self.image_memory, None);
            }
            // ash Device::drop -> destroy_device; Instance::drop ->
            // destroy_instance. Urutan device dulu, instance belakangan.
            ManuallyDrop::drop(&mut self.device);
            ManuallyDrop::drop(&mut self.instance);
        }
    }
}
