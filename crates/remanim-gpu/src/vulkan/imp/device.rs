//! Loader Vulkan, instance, seleksi device, dan helper queue/memory.
//! (Dipecah dari vulkan.rs — verbatim; lihat vulkan/mod.rs.)

use std::ffi::c_char;

use ash::vk;
use ash::{Device as AshDevice, Entry, Instance as AshInstance};

use crate::backend::{GpuBackend, GpuDeviceInfo, GpuError};
use crate::vulkan::helpers::{api_version_str, nvidia_driver_str, vendor_id_str, version_full_str};

/// Nama kandidat libvulkan yang dicoba berurutan sesuai platform.
pub(super) fn loader_candidates() -> &'static [&'static str] {
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios"))))]
    {
        &["libvulkan.so.1", "libvulkan.so"]
    }
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        &["libvulkan.dylib"]
    }
    #[cfg(windows)]
    {
        &["vulkan-1.dll"]
    }
}

/// dlopen loader Vulkan: coba tiap nama kandidat sampai berhasil.
/// Gagal semua -> [`GpuError::Unavailable`] (tidak panic).
pub(super) fn load_entry() -> Result<Entry, GpuError> {
    let candidates = loader_candidates();
    let mut last: Option<String> = None;
    for name in candidates {
        // SAFETY: dlopen libvulkan (runtime loader resmi). Entry yang
        // dihasilkan menyimpan guard Library-nya sendiri, dan kita
        // memastikan semua panggilan Vulkan berhenti sebelum Entry drop
        // (lihat Drop VulkanRenderer: device/instance di-destroy dulu).
        match unsafe { Entry::load_from(name) } {
            Ok(entry) => return Ok(entry),
            Err(e) => last = Some(e.to_string()),
        }
    }
    Err(GpuError::Unavailable(
        "Vulkan",
        format!(
            "tidak bisa memuat loader Vulkan (kandidat {:?}): {}",
            candidates,
            last.unwrap_or_else(|| "tidak ada kandidat".into()),
        ),
    ))
}

/// Buat instance Vulkan tanpa extension/layer, API 1.1 (diturunkan ke 1.0
/// bila loader hanya mendukung 1.0).
///
/// # Safety
/// `entry` harus valid dan tetap hidup selama instance dipakai.
pub(super) unsafe fn create_instance(entry: &Entry) -> Result<AshInstance, GpuError> {
    // Coba tanya versi instance yang didukung loader (Vulkan 1.1+);
    // `None` berarti loader 1.0. Kalau query gagal, pakai 1.1 saja.
    let requested = match entry.try_enumerate_instance_version() {
        Ok(Some(v)) => v.min(vk::make_api_version(0, 1, 1, 0)),
        Ok(None) => vk::make_api_version(0, 1, 0, 0),
        Err(_) => vk::make_api_version(0, 1, 1, 0),
    };
    let app_info = vk::ApplicationInfo {
        api_version: requested,
        ..Default::default()
    };
    let ci = vk::InstanceCreateInfo {
        p_application_info: &app_info,
        ..Default::default()
    };
    // SAFETY: `ci` dan `app_info` hidup selama pemanggilan; tanpa callback.
    // Kegagalan di sini hampir selalu berarti stack Vulkan tidak ada
    // (loader < 1.1 meminta API baru, atau VK_ERROR_INCOMPATIBLE_DRIVER
    // karena tidak ada ICD) -> Unavailable agar pemanggil bisa skip
    // dengan benar, bukan dianggap bug implementasi.
    entry.create_instance(&ci, None).map_err(|e| {
        GpuError::Unavailable(
            "Vulkan",
            format!("gagal membuat instance Vulkan (stack Vulkan tidak lengkap?): {e}"),
        )
    })
}

/// Skor preferensi physical device: discrete > integrated > lainnya.
fn device_type_score(device_type: vk::PhysicalDeviceType) -> u32 {
    match device_type {
        vk::PhysicalDeviceType::DISCRETE_GPU => 3,
        vk::PhysicalDeviceType::INTEGRATED_GPU => 2,
        _ => 1,
    }
}

/// Pilih physical device terbaik (discrete > integrated > lainnya;
/// seri -> yang pertama ditemukan).
pub(super) fn pick_physical_device(
    instance: &AshInstance,
    devices: &[vk::PhysicalDevice],
) -> Option<(vk::PhysicalDevice, vk::PhysicalDeviceProperties)> {
    let mut best: Option<(u32, vk::PhysicalDevice, vk::PhysicalDeviceProperties)> = None;
    for &d in devices {
        // SAFETY: instance valid, handle device berasal dari enumerate.
        let props = unsafe { instance.get_physical_device_properties(d) };
        let score = device_type_score(props.device_type);
        if best.as_ref().is_none_or(|(s, _, _)| score > *s) {
            best = Some((score, d, props));
        }
    }
    best.map(|(_, d, props)| (d, props))
}

/// Susun [`GpuDeviceInfo`] dari properties physical device.
pub(super) fn build_device_info(props: &vk::PhysicalDeviceProperties) -> GpuDeviceInfo {
    // Driver NVIDIA dikemas 3 komponen (10|8|8 bit mulai bit 22/14/6);
    // vendor lain memakai pengemasan versi Vulkan biasa (major.minor.patch).
    let driver_version = if props.vendor_id == 0x10DE {
        nvidia_driver_str(props.driver_version)
    } else {
        version_full_str(props.driver_version)
    };
    GpuDeviceInfo {
        backend: GpuBackend::Vulkan,
        api_version: api_version_str(props.api_version),
        vendor: vendor_id_str(props.vendor_id),
        device_name: c_chars_to_string(&props.device_name),
        driver_version,
    }
}

/// `device_name` bertipe `[c_char; 256]` (C string) -> String UTF-8.
fn c_chars_to_string(chars: &[c_char]) -> String {
    // Aman: hanya membaca elemen sampai NUL, konversi ke byte lalu lossy.
    let bytes: Vec<u8> = chars
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Cari indeks memory type yang memenuhi `required` flags di dalam
/// `type_bits` (bitmask dari `MemoryRequirements`).
pub(super) fn find_memory_type(
    props: &vk::PhysicalDeviceMemoryProperties,
    type_bits: u32,
    required: vk::MemoryPropertyFlags,
) -> Option<u32> {
    (0..props.memory_type_count).find(|&i| {
        type_bits & (1 << i) != 0
            && props.memory_types[i as usize].property_flags.contains(required)
    })
}

/// Buat device + pilih queue family (graphics+transfer bila ada, fallback
/// graphics saja dengan transfer di family terpisah/tetangga).
///
/// # Safety
/// `instance` valid dan `physical_device` berasal dari instance itu.
pub(super) unsafe fn create_device(
    instance: &AshInstance,
    physical_device: vk::PhysicalDevice,
) -> Result<(AshDevice, u32, u32), GpuError> {
    // SAFETY: instance valid.
    let families = unsafe { instance.get_physical_device_queue_family_properties(physical_device) };
    let mut unified: Option<u32> = None;
    let mut graphics: Option<u32> = None;
    let mut transfer: Option<u32> = None;
    for (i, f) in families.iter().enumerate() {
        let i = i as u32;
        let flags = f.queue_flags;
        if flags.contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::TRANSFER)
            && unified.is_none()
        {
            unified = Some(i);
        }
        if flags.contains(vk::QueueFlags::GRAPHICS) && graphics.is_none() {
            graphics = Some(i);
        }
        if flags.contains(vk::QueueFlags::TRANSFER) && transfer.is_none() {
            transfer = Some(i);
        }
    }
    let (graphics_family, transfer_family) = match (unified, graphics, transfer) {
        (Some(u), _, _) => (u, u),
        (None, Some(g), Some(t)) => (g, t),
        // Semua queue implisit mendukung transfer; tanpa family TRANSFER
        // eksplisit, family graphics dipakai juga untuk transfer.
        (None, Some(g), None) => (g, g),
        _ => {
            return Err(GpuError::Context(
                "tidak ada queue family graphics pada physical device ini".into(),
            ))
        }
    };
    // Satu DeviceQueueCreateInfo per family unik.
    let priorities = [1.0f32];
    let mut uniq: Vec<u32> = Vec::new();
    for f in [graphics_family, transfer_family] {
        if !uniq.contains(&f) {
            uniq.push(f);
        }
    }
    let queue_infos: Vec<vk::DeviceQueueCreateInfo> = uniq
        .iter()
        .map(|&f| vk::DeviceQueueCreateInfo {
            queue_family_index: f,
            queue_count: 1,
            p_queue_priorities: priorities.as_ptr(),
            ..Default::default()
        })
        .collect();
    let ci = vk::DeviceCreateInfo {
        queue_create_info_count: queue_infos.len() as u32,
        p_queue_create_infos: queue_infos.as_ptr(),
        ..Default::default()
    };
    // SAFETY: queue infos valid selama pemanggilan; tanpa extension.
    let device = unsafe { instance.create_device(physical_device, &ci, None) }
        .map_err(|e| GpuError::Context(format!("gagal membuat device Vulkan: {e}")))?;
    Ok((device, graphics_family, transfer_family))
}

/// Subresource range penuh (aspect COLOR, mip 0, layer 0..1).
pub(super) fn full_color_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 0,
        level_count: 1,
        base_array_layer: 0,
        layer_count: 1,
    }
}
