//! Backend **Vulkan** (ash) — render offscreen ke image
//! `R8G8B8A8_UNORM` via renderpass, lalu `cmd_copy_image_to_buffer`
//! + map memory untuk mengambil frame RGBA top-down.
//!
//! Pembagian tanggung jawab (pola sama dengan backend OpenGL):
//! - pemanggil membuat `ash::Entry` (loader) — crate menyediakan helper
//!   [`load_entry`], [`build_instance`], [`select_physical_device`],
//!   [`create_logical_device`];
//! - [`VkRenderer`] memiliki pipeline graphics (SPIR-V dikompilasi
//!   runtime dari GLSL via `naga`, di-cache proses-global), renderpass,
//!   dan command pool;
//! - sinkronisasi memakai fence per frame (submit + wait).
//!
//! ## API dua mode
//! - **satu panggilan**: [`VkRenderer::render_meshes`] — alokasi +
//!   render + readback + cleanup per frame (mudah, cocok untuk video).
//! - **begin/end split**: [`VkRenderer::begin_frame`] +
//!   [`VkRenderer::draw_meshes`] (boleh dipanggil berkali-kali dalam satu
//!   render pass) + [`VkRenderer::end_frame`] — alokasi renderpass sekali
//!   per frame, banyak batch draw tanpa keluar-masuk render pass.
//!
//! ## Konfigurasi environment (opsional)
//! - `REMANIM_VK_VALIDATION=1` — aktifkan layer validation
//!   `VK_LAYER_KHRONOS_validation` bila terpasang + `VK_EXT_debug_utils`
//!   callback ke stderr. Tanpa env ini, tidak ada layer yang dibutuhkan.
//! - `REMANIM_VK_MSAA=<n>` — jumlah sampel MSAA default untuk
//!   [`VkRenderer::create`] (di-clamp ke yang didukung device; default 1 =
//!   tanpa MSAA, output identik dengan sebelumnya).
//! - `REMANIM_VK_DEVICE=<substring>` — filter nama physical device
//!   (case-insensitive), mis. `REMANIM_VK_DEVICE=llvmpipe`.
//!
//! Semua jalur error mengembalikan `Result` dengan pesan yang menyebut
//! panggilan Vulkan / `VkResult` yang gagal; probing tidak pernah panic
//! dan headless tanpa loader/ICD mengembalikan error/`None` yang jelas.

use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

use ash::vk;
use ash::{Device, Entry, Instance};

use crate::gpu::{
    flatten_meshes, FRAGMENT_SHADER_GLSL, GpuBackend, GpuCapabilities, GpuError, GpuFrame,
    GpuRenderer, Mesh, MeshVertex, VERTEX_SHADER_GLSL,
};

/// Format target offscreen — RGBA order supaya tidak perlu swizzle
/// saat baca ke `GpuFrame.pixels` (RGBA8).
pub const COLOR_FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;

const VALIDATION_LAYER: &str = "VK_LAYER_KHRONOS_validation";

/// Env flag untuk validation layer (`=1`, `=true`, `=on`, `=yes`).
const ENV_VALIDATION: &str = "REMANIM_VK_VALIDATION";
/// Env jumlah sampel MSAA default (`=1|2|4|8|16|32|64`).
const ENV_MSAA: &str = "REMANIM_VK_MSAA";
/// Env filter nama physical device (substring, case-insensitive).
const ENV_DEVICE: &str = "REMANIM_VK_DEVICE";

/// Batas sampel MSAA maksimum yang pernah ada di spek Vulkan (64x).
const MAX_MSAA_SAMPLES: u32 = 64;

// ---------------------------------------------------------------------------
// Helper environment / konfigurasi (murni, bisa diuji tanpa device)
// ---------------------------------------------------------------------------

/// Parse env flag boolean longgar: `1|true|on|yes` (case-insensitive)
/// = aktif; nilai lain / kosong = mati.
pub fn env_flag(value: Option<&str>) -> bool {
    matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("1") | Some("true") | Some("on") | Some("yes")
    )
}

/// Parse env MSAA: angka `1..=64`. Nilai tidak valid / 0 / di luar
/// rentang -> 1 (tanpa MSAA). Angka tidak bulat -> 1.
pub fn env_msaa(value: Option<&str>) -> u32 {
    let Some(raw) = value else { return 1 };
    match raw.trim().parse::<u32>() {
        Ok(n) if n >= 1 && n <= MAX_MSAA_SAMPLES => n,
        _ => 1,
    }
}

/// Validation layer diaktifkan? Hanya bila `REMANIM_VK_VALIDATION=1`
/// (atau true/on/yes). Default: mati — crate tidak pernah *butuh* layer.
pub fn validation_enabled() -> bool {
    env_flag(std::env::var(ENV_VALIDATION).ok().as_deref())
}

/// Sampel MSAA default dari `REMANIM_VK_MSAA` (default 1 = off).
pub fn default_msaa_samples() -> u32 {
    env_msaa(std::env::var(ENV_MSAA).ok().as_deref())
}

/// Filter nama device dari `REMANIM_VK_DEVICE` (trim; kosong -> None).
pub fn device_filter() -> Option<String> {
    std::env::var(ENV_DEVICE)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Clamp jumlah sampel yang diminta ke yang didukung framebuffer device.
///
/// - `requested == 0` atau tidak didukung sama sekali -> `TYPE_1`.
/// - Pilih sampel didukung **terbesar** yang `<= requested`.
/// - Nilai yang tidak kelipatan pangkat-2 dinormalisasi turun
///   (Vulkan hanya mengizinkan pangkat dua: 1, 2, 4, 8, 16, 32, 64).
pub fn clamp_msaa_samples(requested: u32, supported: vk::SampleCountFlags) -> vk::SampleCountFlags {
    let mut best = vk::SampleCountFlags::TYPE_1;
    for &n in &[1u32, 2, 4, 8, 16, 32, 64] {
        if n <= requested {
            let flag = vk::SampleCountFlags::from_raw(1u32 << n.ilog2());
            if n <= MAX_MSAA_SAMPLES && supported.contains(flag) {
                best = flag;
            }
        }
    }
    best
}

/// Validasi ukuran framebuffer **sebelum alokasi apa pun**.
/// - 0 -> [`GpuError::InvalidFramebuffer`] (tidak pernah panic/alloc 0).
/// - melebihi `max_dimension` (mis. `maxImageDimension2D`) -> error.
/// - buffer readback `w*h*4` yang overflow platform -> error.
pub fn validate_frame_size(width: u32, height: u32, max_dimension: u32) -> Result<(), GpuError> {
    if width == 0 || height == 0 {
        return Err(GpuError::InvalidFramebuffer(format!(
            "ukuran framebuffer tidak boleh 0 (dapat {width}x{height})"
        )));
    }
    if width > max_dimension || height > max_dimension {
        return Err(GpuError::InvalidFramebuffer(format!(
            "ukuran framebuffer {width}x{height} melebihi limit device {max_dimension}px"
        )));
    }
    let total = (width as u64) * (height as u64) * 4;
    if total > usize::MAX as u64 {
        return Err(GpuError::InvalidFramebuffer(format!(
            "buffer readback {width}x{height} ({total} byte) terlalu besar untuk platform ini"
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Pemilihan physical device (murni, bisa diuji tanpa device)
// ---------------------------------------------------------------------------

/// Kandidat physical device untuk pemilihan (murni, tanpa handle asli
/// diuji pun bisa — handle hanya label).
#[derive(Clone, PartialEq, Eq)]
pub struct DeviceCandidate {
    /// Handle `vk::PhysicalDevice` (dalam tes murni bisa dibuat-buat).
    pub handle: vk::PhysicalDevice,
    /// Tipe device (discrete/integrated/virtual/cpu).
    pub device_type: vk::PhysicalDeviceType,
    /// Nama device (`deviceName`, NUL-dipotong).
    pub name: String,
    /// Punya queue family GRAPHICS (syarat mutlak).
    pub has_graphics: bool,
    /// `maxImageDimension2D`.
    pub max_texture_size: u32,
    /// `device_id` (tie-break deterministik).
    pub device_id: u32,
}

/// Skor preferensi device: discrete > integrated > virtual > cpu >
/// lainnya. Device **tanpa queue GRAPHICS** selalu 0 (tidak layak render).
pub fn device_score(device_type: vk::PhysicalDeviceType, has_graphics: bool) -> u32 {
    if !has_graphics {
        return 0;
    }
    match device_type {
        vk::PhysicalDeviceType::DISCRETE_GPU => 4000,
        vk::PhysicalDeviceType::INTEGRATED_GPU => 3000,
        vk::PhysicalDeviceType::VIRTUAL_GPU => 2000,
        vk::PhysicalDeviceType::CPU => 1000,
        _ => 0,
    }
}

/// Pilih kandidat terbaik: skor tertinggi, tie-break `max_texture_size`
/// lalu `device_id`. Bila `filter` (mis. dari `REMANIM_VK_DEVICE`)
/// diberikan, kandidat difilter dulu — tidak ada yang cocok -> error
/// berisi daftar nama yang tersedia.
pub fn rank_devices(candidates: &[DeviceCandidate], filter: Option<&str>) -> Result<usize, GpuError> {
    let pool: Vec<usize> = match filter {
        Some(f) => {
            let needle = f.to_lowercase();
            let hits: Vec<usize> = candidates
                .iter()
                .enumerate()
                .filter(|(_, c)| c.name.to_lowercase().contains(&needle))
                .map(|(i, _)| i)
                .collect();
            if hits.is_empty() {
                let names: Vec<&str> = candidates.iter().map(|c| c.name.as_str()).collect();
                return Err(GpuError::Unavailable(format!(
                    "filter device {f:?} tidak cocok dengan device apa pun; tersedia: {names:?}"
                )));
            }
            hits
        }
        None => (0..candidates.len()).collect(),
    };
    pool.into_iter()
        .max_by_key(|&i| {
            let c = &candidates[i];
            (device_score(c.device_type, c.has_graphics), c.max_texture_size, c.device_id)
        })
        .ok_or_else(|| GpuError::Unavailable("tidak ada kandidat physical device".into()))
}

// ---------------------------------------------------------------------------
// Helper instance / device (dipanggil pemanggil crate via Entry)
// ---------------------------------------------------------------------------

/// Konversi `[c_char; N]` Vulkan (mis. `deviceName`) ke String
/// (NUL-dipotong, lossy UTF-8).
fn cchars_to_string(chars: &[std::os::raw::c_char]) -> String {
    let bytes: Vec<u8> = chars
        .iter()
        .map(|&c| c as u8)
        .take_while(|&b| b != 0)
        .collect();
    String::from_utf8_lossy(&bytes).to_string()
}

/// Muat loader Vulkan (`dlopen libvulkan.so.1` / dylib / dll).
/// Error berisi panduan singkat bila loader tidak ada (headless).
pub fn load_entry() -> Result<Entry, GpuError> {
    unsafe { Entry::load() }.map_err(|e| {
        GpuError::Unavailable(format!(
            "loader Vulkan tidak dapat dimuat (libvulkan.so.1 / libvulkan.dylib / vulkan-1.dll): {e}. \
             Install Vulkan loader + ICD, mis. paket `vulkan-loader` + `mesa-vulkan-drivers` \
             (Linux) atau driver GPU resmi (NVIDIA/AMD/Intel)."
        ))
    })
}

/// Callback `VK_EXT_debug_utils` — cetak pesan validation ke stderr.
/// Tidak pernah memutus eksekusi (selalu return `VK_FALSE`).
unsafe extern "system" fn vk_debug_callback(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _types: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    _user_data: *mut std::os::raw::c_void,
) -> vk::Bool32 {
    if !data.is_null() {
        let data = unsafe { &*data };
        let msg: std::borrow::Cow<'_, str> = if data.p_message.is_null() {
            std::borrow::Cow::Borrowed("")
        } else {
            unsafe { CStr::from_ptr(data.p_message) }.to_string_lossy()
        };
        let label = match severity {
            vk::DebugUtilsMessageSeverityFlagsEXT::ERROR => "ERROR",
            vk::DebugUtilsMessageSeverityFlagsEXT::WARNING => "WARNING",
            vk::DebugUtilsMessageSeverityFlagsEXT::INFO => "INFO",
            _ => "VERBOSE",
        };
        eprintln!("[ReManim Vulkan {label}] {msg}");
    }
    vk::FALSE
}

/// Apakah instance extension tersedia di loader (opsional — dipakai
/// hanya untuk `VK_EXT_debug_utils` saat validation diminta).
fn has_instance_extension(entry: &Entry, want: &CStr) -> bool {
    let available = unsafe { entry.enumerate_instance_extension_properties(None) }.unwrap_or_default();
    available.iter().any(|e| {
        let name = cchars_to_string(&e.extension_name);
        name.as_bytes() == want.to_bytes()
    })
}

/// Bangun `ash::Instance` — helper layer + extension builder.
///
/// Offscreen rendering **tidak butuh surface extension** (tanpa
/// VK_KHR_surface), jadi instance bisa dibuat di server headless
/// sekalipun, selama loader `libvulkan.so.1` ada.
/// `enable_validation` hanya mengaktifkan layer bila memang tersedia,
/// dan hanya butuh `VK_EXT_debug_utils` bila loader menyediakannya —
/// dengan env flag mati (default) tidak ada layer/extension yang
/// diminta sama sekali.
pub fn build_instance(entry: &Entry, enable_validation: bool) -> Result<Instance, GpuError> {
    // try_...: loader < 1.1 tidak punya fungsi ini -> fallback 1.0
    let api_version = unsafe { entry.try_enumerate_instance_version() }
        .unwrap_or(None)
        .unwrap_or(vk::API_VERSION_1_0);
    let app_name = CString::new("ReManim").expect("CString valid");
    let engine_name = CString::new("ReManim GPU").expect("CString valid");
    let app_info = vk::ApplicationInfo::default()
        .application_name(&app_name)
        .application_version(vk::make_api_version(0, 1, 0, 3))
        .engine_name(&engine_name)
        .engine_version(vk::make_api_version(0, 1, 0, 3))
        .api_version(api_version);

    // validation layer hanya bila tersedia di sistem
    let mut layers: Vec<CString> = Vec::new();
    let mut extensions: Vec<CString> = Vec::new();
    // pNext messenger dibuat bersama instance (loader menghancurkannya
    // otomatis di vkDestroyInstance) — tidak ada handle yang dipegang.
    let mut debug_ci: Option<vk::DebugUtilsMessengerCreateInfoEXT> = None;
    if enable_validation {
        let want = CString::new(VALIDATION_LAYER).expect("CString valid");
        let available = unsafe { entry.enumerate_instance_layer_properties() }.unwrap_or_default();
        let has_layer = available.iter().any(|l| {
            let name = cchars_to_string(&l.layer_name);
            name.as_bytes() == want.as_bytes()
        });
        if has_layer {
            layers.push(want);
        }
        if has_instance_extension(entry, vk::EXT_DEBUG_UTILS_NAME) {
            extensions.push(CString::from(vk::EXT_DEBUG_UTILS_NAME));
            debug_ci = Some(
                vk::DebugUtilsMessengerCreateInfoEXT::default()
                    .message_severity(
                        vk::DebugUtilsMessageSeverityFlagsEXT::WARNING
                            | vk::DebugUtilsMessageSeverityFlagsEXT::ERROR,
                    )
                    .message_type(
                        vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                            | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                            | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
                    )
                    .pfn_user_callback(Some(vk_debug_callback)),
            );
        }
    }
    let layer_ptrs: Vec<*const std::os::raw::c_char> = layers.iter().map(|l| l.as_ptr()).collect();
    let ext_ptrs: Vec<*const std::os::raw::c_char> =
        extensions.iter().map(|l| l.as_ptr()).collect();

    let mut ci = vk::InstanceCreateInfo::default()
        .application_info(&app_info)
        .enabled_layer_names(&layer_ptrs)
        .enabled_extension_names(&ext_ptrs);
    if let Some(d) = debug_ci.as_mut() {
        ci = ci.push_next(d);
    }
    unsafe { entry.create_instance(&ci, None) }
        .map_err(|e| GpuError::Unavailable(format!("create_instance: {e}")))
}

/// Cari queue family pertama yang punya GRAPHICS capability.
pub fn find_graphics_queue_family(
    instance: &Instance,
    physical_device: vk::PhysicalDevice,
) -> Option<u32> {
    let families = unsafe { instance.get_physical_device_queue_family_properties(physical_device) };
    families
        .iter()
        .position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS))
        .map(|i| i as u32)
}

/// Pilih physical device terbaik (discrete > integrated > virtual > cpu),
/// wajib punya queue GRAPHICS. Return `(handle, device_name)`.
/// `filter` (mis. dari [`device_filter`]) menyaring nama device;
/// tidak ada yang cocok -> [`GpuError::Unavailable`] berisi daftar nama.
pub fn select_physical_device(
    instance: &Instance,
    filter: Option<&str>,
) -> Result<(vk::PhysicalDevice, String), GpuError> {
    let pdevices = unsafe { instance.enumerate_physical_devices() }
        .map_err(|e| GpuError::Unavailable(format!("enumerate_physical_devices: {e}")))?;
    if pdevices.is_empty() {
        return Err(GpuError::Unavailable(
            "tidak ada physical device Vulkan di sistem ini (loader ada, ICD tidak terpasang?)"
                .into(),
        ));
    }
    let mut candidates = Vec::with_capacity(pdevices.len());
    for &pd in &pdevices {
        let props = unsafe { instance.get_physical_device_properties(pd) };
        candidates.push(DeviceCandidate {
            handle: pd,
            device_type: props.device_type,
            name: cchars_to_string(&props.device_name),
            has_graphics: find_graphics_queue_family(instance, pd).is_some(),
            max_texture_size: props.limits.max_image_dimension2_d,
            device_id: props.device_id,
        });
    }
    let idx = rank_devices(&candidates, filter)?;
    let c = &candidates[idx];
    Ok((c.handle, c.name.clone()))
}

/// Buat logical device + ambil graphics queue (helper convenience).
/// Offscreen: tidak butuh device extension apa pun (tanpa swapchain).
pub fn create_logical_device(
    instance: &Instance,
    physical_device: vk::PhysicalDevice,
) -> Result<(Device, u32, vk::Queue), GpuError> {
    let queue_family_index = find_graphics_queue_family(instance, physical_device).ok_or_else(
        || GpuError::Unavailable("tidak ada queue family GRAPHICS".into()),
    )?;
    let priority = [1.0f32];
    let queue_ci = vk::DeviceQueueCreateInfo::default()
        .queue_family_index(queue_family_index)
        .queue_priorities(&priority);
    let ci = vk::DeviceCreateInfo::default()
        .queue_create_infos(std::slice::from_ref(&queue_ci))
        .enabled_extension_names(&[] as &[*const std::os::raw::c_char]);
    let device = unsafe { instance.create_device(physical_device, &ci, None) }
        .map_err(|e| GpuError::Unavailable(format!("create_device: {e}")))?;
    let queue = unsafe { device.get_device_queue(queue_family_index, 0) };
    Ok((device, queue_family_index, queue))
}

// ---------------------------------------------------------------------------
// Probing
// ---------------------------------------------------------------------------

/// Probe Vulkan dengan **error detail**: load entry (dlopen
/// `libvulkan.so.1`) + instance + pilih physical device terbaik. Tidak
/// butuh display/GPU aktif; sandbox headless tanpa loader -> error jelas.
/// Tidak pernah panic.
pub fn probe_with_error() -> Result<GpuCapabilities, GpuError> {
    let entry = load_entry()?;
    let instance = build_instance(&entry, false)?;
    let result = (|| {
        let (pd, name) = select_physical_device(&instance, None)?;
        let props = unsafe { instance.get_physical_device_properties(pd) };
        Ok(GpuCapabilities {
            backend: GpuBackend::Vulkan,
            device_name: name,
            max_texture_size: props.limits.max_image_dimension2_d,
        })
    })();
    unsafe { instance.destroy_instance(None) };
    result
}

/// Probe Vulkan: versi `Option` dari [`probe_with_error`] (API lama —
/// tetap tersedia). Tidak pernah panic.
pub fn probe() -> Option<GpuCapabilities> {
    probe_with_error().ok()
}

// ---------------------------------------------------------------------------
// Kompilasi GLSL -> SPIR-V via naga (+ cache proses-global)
// ---------------------------------------------------------------------------

/// Naikkan versi GLSL 330 -> 450 untuk frontend naga (naga 24 hanya
/// menerima 440/450/460; body shader identik antara GL 3.3 dan GLSL 450).
fn glsl_for_naga(source: &str) -> String {
    source.replacen("#version 330", "#version 450", 1)
}

/// Kompilasi GLSL ke SPIR-V u32 dengan `naga` (glsl-in + spv-out).
fn compile_glsl(stage: naga::ShaderStage, source: &str, label: &str) -> Result<Vec<u32>, GpuError> {
    let options = naga::front::glsl::Options {
        stage,
        defines: Default::default(),
    };
    let module = naga::front::glsl::Frontend::default()
        .parse(&options, &glsl_for_naga(source))
        .map_err(|e| GpuError::ShaderCompile(format!("GLSL {label}: {e}")))?;
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    let info = validator
        .validate(&module)
        .map_err(|e| GpuError::ShaderCompile(format!("validasi {label}: {e}")))?;
    naga::back::spv::write_vec(
        &module,
        &info,
        &naga::back::spv::Options::default(),
        None,
    )
    .map_err(|e| GpuError::ShaderCompile(format!("SPIR-V {label}: {e}")))
}

/// Kunci cache modul SPIR-V: stage + hash sumber (hash std, tanpa dep
/// tambahan; deterministik per proses — cukup untuk cache runtime).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShaderCacheKey {
    stage: u8,
    source_hash: u64,
}

impl ShaderCacheKey {
    pub fn new(stage: naga::ShaderStage, source: &str) -> Self {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        source.hash(&mut hasher);
        Self {
            stage: match stage {
                naga::ShaderStage::Vertex => 0,
                naga::ShaderStage::Fragment => 1,
                naga::ShaderStage::Compute => 2,
            },
            source_hash: hasher.finish(),
        }
    }
}

/// Cache modul SPIR-V proses-global — shader dibuat sekali per
/// (stage, source) walau `VkRenderer` dibangun berulang-ulang.
static SPIRV_CACHE: OnceLock<Mutex<HashMap<ShaderCacheKey, Arc<Vec<u32>>>>> = OnceLock::new();

/// Kompilasi GLSL -> SPIR-V via cache (hit = clone `Arc`, tanpa
/// kompilasi ulang). Lock yang poisoned tetap dipakai (tanpa panic).
fn compile_glsl_cached(
    stage: naga::ShaderStage,
    source: &str,
    label: &str,
) -> Result<Arc<Vec<u32>>, GpuError> {
    let key = ShaderCacheKey::new(stage, source);
    let cache = SPIRV_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = match cache.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    if let Some(hit) = guard.get(&key) {
        return Ok(hit.clone());
    }
    let module = Arc::new(compile_glsl(stage, source, label)?);
    guard.insert(key, module.clone());
    Ok(module)
}

// ---------------------------------------------------------------------------
// Mode blending (konsisten dengan semantik backend OpenGL)
// ---------------------------------------------------------------------------

/// Mode blending pipeline. `StraightAlpha` = default, RGB identik dengan
/// `glBlendFunc(SRC_ALPHA, ONE_MINUS_SRC_ALPHA)` di backend OpenGL;
/// kanal alpha memakai faktor over yang benar (`ONE`,
/// `ONE_MINUS_SRC_ALPHA`) supaya `GpuFrame.pixels` tetap straight-alpha
/// valid (alpha background transparan ikut terkomposit, tidak "dropped").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VkBlendMode {
    /// Straight alpha over (default — sama dengan backend GL):
    /// RGB `SRC_ALPHA / ONE_MINUS_SRC_ALPHA`.
    #[default]
    StraightAlpha,
    /// Input warna sudah premultiplied:
    /// RGB `ONE / ONE_MINUS_SRC_ALPHA`.
    Premultiplied,
    /// Blend dimatikan total (tulisan langsung; cocok untuk debug/opacity).
    Disabled,
}

impl VkBlendMode {
    /// State blend attachment pipeline untuk mode ini.
    pub fn attachment_state(self) -> vk::PipelineColorBlendAttachmentState {
        let st = vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA);
        match self {
            Self::StraightAlpha => st
                .blend_enable(true)
                .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
                .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .color_blend_op(vk::BlendOp::ADD)
                .src_alpha_blend_factor(vk::BlendFactor::ONE)
                .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .alpha_blend_op(vk::BlendOp::ADD),
            Self::Premultiplied => st
                .blend_enable(true)
                .src_color_blend_factor(vk::BlendFactor::ONE)
                .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .color_blend_op(vk::BlendOp::ADD)
                .src_alpha_blend_factor(vk::BlendFactor::ONE)
                .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .alpha_blend_op(vk::BlendOp::ADD),
            Self::Disabled => st.blend_enable(false),
        }
    }
}

// ---------------------------------------------------------------------------
// Frame state (begin/end split)
// ---------------------------------------------------------------------------

/// Resource per-frame yang dibuat di [`VkRenderer::begin_frame`] dan
/// dihancurkan di [`VkRenderer::end_frame`]/[`VkRenderer::abort_frame`].
/// Field `Option` supaya cleanup partial-failure aman (tidak ada
/// double-destroy, tidak ada handle yatim).
struct FrameState {
    width: u32,
    height: u32,
    /// Buffer readback host-visible (`w*h*4` byte).
    staging: Option<(vk::Buffer, vk::DeviceMemory)>,
    /// Image output `TYPE_1` (resolve target saat MSAA aktif).
    color_image: Option<(vk::Image, vk::DeviceMemory)>,
    /// Image multisample (ada hanya saat samples > 1).
    msaa_image: Option<(vk::Image, vk::DeviceMemory)>,
    color_view: Option<vk::ImageView>,
    msaa_view: Option<vk::ImageView>,
    framebuffer: Option<vk::Framebuffer>,
    cmd: Option<vk::CommandBuffer>,
    fence: Option<vk::Fence>,
    /// VBO/IBO yang dibuat per-batch di [`VkRenderer::draw_meshes`]
    /// (bisa lebih dari satu batch per frame).
    extra_buffers: Vec<(vk::Buffer, vk::DeviceMemory)>,
}

impl FrameState {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            staging: None,
            color_image: None,
            msaa_image: None,
            color_view: None,
            msaa_view: None,
            framebuffer: None,
            cmd: None,
            fence: None,
            extra_buffers: Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// VkRenderer
// ---------------------------------------------------------------------------

/// Renderer Vulkan offscreen. Memiliki `Instance` + `Device` (created
/// oleh pemanggil lewat helper di atas, atau via [`VkRenderer::create`])
/// dan menghancurkannya di `Drop`.
pub struct VkRenderer {
    instance: Instance,
    device: Device,
    physical_device: vk::PhysicalDevice,
    /// Cache properti device (limit sampel MSAA, max image dim, dst).
    device_props: vk::PhysicalDeviceProperties,
    /// Queue family graphics yang dipakai (pub: berguna untuk pemanggil
    /// yang ingin record command buffer sendiri).
    pub queue_family_index: u32,
    queue: vk::Queue,
    pipeline: vk::Pipeline,
    pipeline_layout: vk::PipelineLayout,
    render_pass: vk::RenderPass,
    command_pool: vk::CommandPool,
    vs_module: vk::ShaderModule,
    fs_module: vk::ShaderModule,
    /// Sampel MSAA render pass aktif (1 = tanpa MSAA).
    msaa_samples: vk::SampleCountFlags,
    /// Mode blending pipeline aktif.
    blend_mode: VkBlendMode,
    /// Frame aktif (ada hanya di antara begin_frame/end_frame).
    frame: Option<FrameState>,
}

impl VkRenderer {
    /// Bangun pipeline dari instance/device yang dibuat pemanggil
    /// (mis. via [`build_instance`] + [`create_logical_device`], atau
    /// instance/device sendiri dengan swapchain lain).
    ///
    /// Langkah: kompilasi GLSL -> SPIR-V (naga, cached), buat shader
    /// module, renderpass offscreen `TYPE_1` (final layout TRANSFER_SRC),
    /// graphics pipeline (viewport/scissor dinamis, blending
    /// [`VkBlendMode::StraightAlpha`]), dan command pool.
    pub fn new(
        instance: Instance,
        device: Device,
        physical_device: vk::PhysicalDevice,
        queue_family_index: u32,
        queue: vk::Queue,
    ) -> Result<Self, GpuError> {
        unsafe {
            let device_props = instance.get_physical_device_properties(physical_device);
            let vs_code = compile_glsl_cached(naga::ShaderStage::Vertex, VERTEX_SHADER_GLSL, "vertex")?;
            let fs_code =
                compile_glsl_cached(naga::ShaderStage::Fragment, FRAGMENT_SHADER_GLSL, "fragment")?;
            let vs_module = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(vs_code.as_slice()), None)
                .map_err(|e| GpuError::Backend(format!("create_shader_module (vs): {e}")))?;
            let fs_module = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(fs_code.as_slice()), None)
                .map_err(|e| GpuError::Backend(format!("create_shader_module (fs): {e}")))?;
            let pipeline_layout = device
                .create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)
                .map_err(|e| GpuError::Backend(format!("create_pipeline_layout: {e}")))?;

            let renderer = Self {
                instance,
                device,
                physical_device,
                device_props,
                queue_family_index,
                queue,
                // diisi build_render_pass + build_graphics_pipeline
                pipeline: vk::Pipeline::null(),
                pipeline_layout,
                render_pass: vk::RenderPass::null(),
                command_pool: vk::CommandPool::null(),
                vs_module,
                fs_module,
                msaa_samples: vk::SampleCountFlags::TYPE_1,
                blend_mode: VkBlendMode::StraightAlpha,
                frame: None,
            };

            let render_pass = renderer.build_render_pass(vk::SampleCountFlags::TYPE_1)?;
            let pipeline = renderer.build_graphics_pipeline(
                render_pass,
                vk::SampleCountFlags::TYPE_1,
                VkBlendMode::StraightAlpha,
            )?;
            let command_pool = renderer.device.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
                    .queue_family_index(queue_family_index),
                None,
            ).map_err(|e| GpuError::Backend(format!("create_command_pool: {e}")))?;

            let mut renderer = renderer;
            renderer.render_pass = render_pass;
            renderer.pipeline = pipeline;
            renderer.command_pool = command_pool;
            Ok(renderer)
        }
    }

    /// Path offscreen satu-panggilan: muat loader, buat instance
    /// (validation mengikuti `REMANIM_VK_VALIDATION`), pilih physical
    /// device terbaik (discrete > integrated; filter `REMANIM_VK_DEVICE`),
    /// buat logical device, lalu pipeline. MSAA default mengikuti
    /// `REMANIM_VK_MSAA` (di-clamp ke yang didukung device).
    pub fn create() -> Result<Self, GpuError> {
        let entry = load_entry()?;
        let instance = build_instance(&entry, validation_enabled())?;
        let (physical_device, _name) =
            select_physical_device(&instance, device_filter().as_deref())?;
        let (device, queue_family_index, queue) =
            create_logical_device(&instance, physical_device)?;
        let mut renderer = Self::new(instance, device, physical_device, queue_family_index, queue)?;
        let want = default_msaa_samples();
        if want > 1 {
            renderer.set_msaa_samples(want)?;
        }
        Ok(renderer)
    }

    // ---- konfigurasi runtime ----

    /// Nama physical device aktif (`deviceName`).
    pub fn device_name(&self) -> String {
        cchars_to_string(&self.device_props.device_name)
    }

    /// Sampel MSAA aktif (1 = tanpa MSAA).
    pub fn msaa_samples(&self) -> u32 {
        self.msaa_samples.as_raw()
    }

    /// Bitmask sampel yang didukung device untuk framebuffer warna
    /// (`limits.framebuffer_color_sample_counts`).
    pub fn supported_sample_counts(&self) -> vk::SampleCountFlags {
        self.device_props.limits.framebuffer_color_sample_counts
    }

    /// Set jumlah sampel MSAA (di-clamp ke yang didukung device;
    /// render pass + pipeline di-rebuild bila berubah). Tidak boleh
    /// dipanggil saat frame aktif. Return: sampel yang benar-benar
    /// terpasang (bisa lebih kecil dari permintaan).
    pub fn set_msaa_samples(&mut self, samples: u32) -> Result<u32, GpuError> {
        if self.frame.is_some() {
            return Err(GpuError::Backend(
                "set_msaa_samples tidak boleh dipanggil saat frame aktif".into(),
            ));
        }
        let clamped = clamp_msaa_samples(samples, self.supported_sample_counts());
        if clamped == self.msaa_samples {
            return Ok(self.msaa_samples.as_raw());
        }
        let previous = self.msaa_samples;
        self.msaa_samples = clamped;
        match unsafe { self.rebuild_render_pass_and_pipeline() } {
            Ok(()) => Ok(clamped.as_raw()),
            Err(e) => {
                // rollback: pipeline lama tetap valid
                self.msaa_samples = previous;
                Err(e)
            }
        }
    }

    /// Mode blending aktif.
    pub fn blend_mode(&self) -> VkBlendMode {
        self.blend_mode
    }

    /// Set mode blending (pipeline di-rebuild; render pass tidak berubah).
    /// Tidak boleh dipanggil saat frame aktif.
    pub fn set_blend_mode(&mut self, mode: VkBlendMode) -> Result<(), GpuError> {
        if self.frame.is_some() {
            return Err(GpuError::Backend(
                "set_blend_mode tidak boleh dipanggil saat frame aktif".into(),
            ));
        }
        if mode == self.blend_mode {
            return Ok(());
        }
        let previous = self.blend_mode;
        self.blend_mode = mode;
        match unsafe { self.rebuild_render_pass_and_pipeline() } {
            Ok(()) => Ok(()),
            Err(e) => {
                self.blend_mode = previous;
                Err(e)
            }
        }
    }

    /// Rebuild render pass + pipeline untuk konfigurasi (msaa, blend)
    /// yang sedang dipilih. Lama dihancurkan hanya **setelah** yang baru
    /// sukses dibuat — kegagalan meninggalkan konfigurasi lama utuh.
    unsafe fn rebuild_render_pass_and_pipeline(&mut self) -> Result<(), GpuError> {
        unsafe {
            let render_pass = self.build_render_pass(self.msaa_samples)?;
            let pipeline =
                self.build_graphics_pipeline(render_pass, self.msaa_samples, self.blend_mode)?;
            self.device.destroy_pipeline(self.pipeline, None);
            self.device.destroy_render_pass(self.render_pass, None);
            self.render_pass = render_pass;
            self.pipeline = pipeline;
            Ok(())
        }
    }

    /// Render pass offscreen untuk `samples`:
    /// - `TYPE_1`: satu attachment color (final TRANSFER_SRC_OPTIMAL).
    /// - MSAA: attachment multisample (store DONT_CARE) + attachment
    ///   resolve `TYPE_1` (final TRANSFER_SRC_OPTIMAL) — resolve dilakukan
    ///   subpass, jadi readback tetap dari image resolve tunggal.
    unsafe fn build_render_pass(&self, samples: vk::SampleCountFlags) -> Result<vk::RenderPass, GpuError> {
        unsafe {
            let msaa = samples != vk::SampleCountFlags::TYPE_1;
            let out_attachment = vk::AttachmentDescription::default()
                .format(COLOR_FORMAT)
                .samples(vk::SampleCountFlags::TYPE_1)
                .load_op(if msaa {
                    // resolve selalu menimpa — clear dilakukan di image MSAA
                    vk::AttachmentLoadOp::DONT_CARE
                } else {
                    vk::AttachmentLoadOp::CLEAR
                })
                .store_op(vk::AttachmentStoreOp::STORE)
                .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
                .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
                .initial_layout(vk::ImageLayout::UNDEFINED)
                .final_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL);
            let color_ref = vk::AttachmentReference::default()
                .attachment(0)
                .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
            // resolve ref harus hidup selama subpass dipakai — deklarasi
            // di luar blok if
            let resolve_ref = vk::AttachmentReference::default()
                .attachment(1)
                .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);

            let (attachments, subpass): ([vk::AttachmentDescription; 2], vk::SubpassDescription) = if msaa {
                let msaa_attachment = vk::AttachmentDescription::default()
                    .format(COLOR_FORMAT)
                    .samples(samples)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::DONT_CARE)
                    .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
                    .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
                    .initial_layout(vk::ImageLayout::UNDEFINED)
                    .final_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
                let sub = vk::SubpassDescription::default()
                    .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
                    .color_attachments(std::slice::from_ref(&color_ref))
                    .resolve_attachments(std::slice::from_ref(&resolve_ref));
                ([msaa_attachment, out_attachment], sub)
            } else {
                let sub = vk::SubpassDescription::default()
                    .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
                    .color_attachments(std::slice::from_ref(&color_ref));
                ([out_attachment, vk::AttachmentDescription::default()], sub)
            };
            // hanya attachment pertama yang dipakai pada mode non-MSAA
            let attachments = if msaa {
                &attachments[..]
            } else {
                &attachments[..1]
            };

            let dependencies = [
                vk::SubpassDependency::default()
                    .src_subpass(vk::SUBPASS_EXTERNAL)
                    .dst_subpass(0)
                    .src_stage_mask(vk::PipelineStageFlags::TOP_OF_PIPE)
                    .src_access_mask(vk::AccessFlags::empty())
                    .dst_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
                    .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE),
                vk::SubpassDependency::default()
                    .src_subpass(0)
                    .dst_subpass(vk::SUBPASS_EXTERNAL)
                    .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
                    .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags::TRANSFER)
                    .dst_access_mask(vk::AccessFlags::TRANSFER_READ),
            ];
            let rp_ci = vk::RenderPassCreateInfo::default()
                .attachments(attachments)
                .subpasses(std::slice::from_ref(&subpass))
                .dependencies(&dependencies);
            self.device
                .create_render_pass(&rp_ci, None)
                .map_err(|e| GpuError::Backend(format!("create_render_pass (samples={}): {e}", samples.as_raw())))
        }
    }

    /// Graphics pipeline: shader pass-through (clip space sudah dibake di
    /// vertex oleh tessellator — tanpa descriptor/push constant), viewport
    /// & scissor dinamis, blending dari `blend`, multisample dari
    /// `samples`. Layout **tidak** di-rebuild (caching: satu layout
    /// dipakai ulang oleh semua varian pipeline).
    unsafe fn build_graphics_pipeline(
        &self,
        render_pass: vk::RenderPass,
        samples: vk::SampleCountFlags,
        blend: VkBlendMode,
    ) -> Result<vk::Pipeline, GpuError> {
        unsafe {
            let entry_name = CString::new("main").expect("CString valid");
            let stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(self.vs_module)
                    .name(&entry_name),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(self.fs_module)
                    .name(&entry_name),
            ];
            let binding = vk::VertexInputBindingDescription::default()
                .binding(0)
                .stride(std::mem::size_of::<MeshVertex>() as u32)
                .input_rate(vk::VertexInputRate::VERTEX);
            let attrs = [
                vk::VertexInputAttributeDescription::default()
                    .binding(0)
                    .location(0)
                    .format(vk::Format::R32G32_SFLOAT)
                    .offset(0),
                vk::VertexInputAttributeDescription::default()
                    .binding(0)
                    .location(1)
                    .format(vk::Format::R32G32B32A32_SFLOAT)
                    .offset(8),
            ];
            let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
                .vertex_binding_descriptions(std::slice::from_ref(&binding))
                .vertex_attribute_descriptions(&attrs);
            let input_assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
                .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
            // viewport/scissor dinamis: satu pipeline untuk semua ukuran
            let viewport_state = vk::PipelineViewportStateCreateInfo::default()
                .viewport_count(1)
                .scissor_count(1);
            let rasterization = vk::PipelineRasterizationStateCreateInfo::default()
                .polygon_mode(vk::PolygonMode::FILL)
                .cull_mode(vk::CullModeFlags::NONE)
                .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
                .line_width(1.0);
            let multisample = vk::PipelineMultisampleStateCreateInfo::default()
                .rasterization_samples(samples);
            let blend_attachment = blend.attachment_state();
            let color_blend = vk::PipelineColorBlendStateCreateInfo::default()
                .attachments(std::slice::from_ref(&blend_attachment));
            let depth_stencil = vk::PipelineDepthStencilStateCreateInfo::default();
            let dynamic_state = vk::PipelineDynamicStateCreateInfo::default()
                .dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
            let pipeline_ci = vk::GraphicsPipelineCreateInfo::default()
                .stages(&stages)
                .vertex_input_state(&vertex_input)
                .input_assembly_state(&input_assembly)
                .viewport_state(&viewport_state)
                .rasterization_state(&rasterization)
                .multisample_state(&multisample)
                .depth_stencil_state(&depth_stencil)
                .color_blend_state(&color_blend)
                .dynamic_state(&dynamic_state)
                .layout(self.pipeline_layout)
                .render_pass(render_pass)
                .subpass(0);
            let pipelines = self
                .device
                .create_graphics_pipelines(vk::PipelineCache::null(), &[pipeline_ci], None)
                .map_err(|(_pipes, e)| {
                    GpuError::Backend(format!("create_graphics_pipelines: {e}"))
                })?;
            pipelines.first().copied().ok_or_else(|| {
                GpuError::Backend("create_graphics_pipelines: hasil kosong".into())
            })
        }
    }

    // ---- resource helpers ----

    /// Cari memory type index yang cocok dengan requirements + props.
    unsafe fn find_memory_type(
        &self,
        requirements: vk::MemoryRequirements,
        props: vk::MemoryPropertyFlags,
    ) -> Result<u32, GpuError> {
        let mem_props = self
            .instance
            .get_physical_device_memory_properties(self.physical_device);
        for (i, ty) in mem_props.memory_types.iter().enumerate() {
            let bit = 1u32 << i;
            if requirements.memory_type_bits & bit != 0 && ty.property_flags.contains(props) {
                return Ok(i as u32);
            }
        }
        Err(GpuError::Backend("tidak ada tipe memori yang cocok".into()))
    }

    /// Buat buffer + alokasi + bind memory (HOST_VISIBLE umumnya).
    unsafe fn create_buffer(
        &self,
        size: vk::DeviceSize,
        usage: vk::BufferUsageFlags,
        props: vk::MemoryPropertyFlags,
    ) -> Result<(vk::Buffer, vk::DeviceMemory), GpuError> {
        unsafe {
            let buffer = self
                .device
                .create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(size.max(1))
                        .usage(usage)
                        .sharing_mode(vk::SharingMode::EXCLUSIVE),
                    None,
                )
                .map_err(|e| GpuError::Backend(format!("create_buffer: {e}")))?;
            let reqs = self.device.get_buffer_memory_requirements(buffer);
            let type_index = match self.find_memory_type(reqs, props) {
                Ok(i) => i,
                Err(e) => {
                    self.device.destroy_buffer(buffer, None);
                    return Err(e);
                }
            };
            let memory = match self.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(reqs.size)
                    .memory_type_index(type_index),
                None,
            ) {
                Ok(m) => m,
                Err(e) => {
                    self.device.destroy_buffer(buffer, None);
                    return Err(GpuError::Backend(format!("allocate_memory (buffer): {e}")));
                }
            };
            if let Err(e) = self.device.bind_buffer_memory(buffer, memory, 0) {
                self.device.free_memory(memory, None);
                self.device.destroy_buffer(buffer, None);
                return Err(GpuError::Backend(format!("bind_buffer_memory: {e}")));
            }
            Ok((buffer, memory))
        }
    }

    /// Buat image offscreen 2D + alokasi + bind. MSAA image mencoba
    /// `LAZILY_ALLOCATED` dulu (tile memory), fallback `DEVICE_LOCAL`.
    unsafe fn create_image(
        &self,
        width: u32,
        height: u32,
        samples: vk::SampleCountFlags,
        usage: vk::ImageUsageFlags,
    ) -> Result<(vk::Image, vk::DeviceMemory), GpuError> {
        unsafe {
            let image = self
                .device
                .create_image(
                    &vk::ImageCreateInfo::default()
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(COLOR_FORMAT)
                        .extent(vk::Extent3D::default().width(width).height(height).depth(1))
                        .mip_levels(1)
                        .array_layers(1)
                        .samples(samples)
                        .tiling(vk::ImageTiling::OPTIMAL)
                        .usage(usage)
                        .sharing_mode(vk::SharingMode::EXCLUSIVE)
                        .initial_layout(vk::ImageLayout::UNDEFINED),
                    None,
                )
                .map_err(|e| GpuError::Backend(format!("create_image (samples={}): {e}", samples.as_raw())))?;
            let reqs = self.device.get_image_memory_requirements(image);
            let type_index = if samples != vk::SampleCountFlags::TYPE_1 {
                // prefer lazy allocation untuk transient MSAA
                match self.find_memory_type(
                    reqs,
                    vk::MemoryPropertyFlags::LAZILY_ALLOCATED,
                ) {
                    Ok(i) => i,
                    Err(_) => self.find_memory_type(reqs, vk::MemoryPropertyFlags::DEVICE_LOCAL)?,
                }
            } else {
                self.find_memory_type(reqs, vk::MemoryPropertyFlags::DEVICE_LOCAL)?
            };
            let memory = match self.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(reqs.size)
                    .memory_type_index(type_index),
                None,
            ) {
                Ok(m) => m,
                Err(e) => {
                    self.device.destroy_image(image, None);
                    return Err(GpuError::Backend(format!("allocate_memory (image): {e}")));
                }
            };
            if let Err(e) = self.device.bind_image_memory(image, memory, 0) {
                self.device.free_memory(memory, None);
                self.device.destroy_image(image, None);
                return Err(GpuError::Backend(format!("bind_image_memory: {e}")));
            }
            Ok((image, memory))
        }
    }

    /// Map memory host-visible + copy data (HOST_COHERENT: tanpa flush).
    unsafe fn upload_to_memory(
        &self,
        memory: vk::DeviceMemory,
        size: vk::DeviceSize,
        data: &[u8],
    ) -> Result<(), GpuError> {
        if data.is_empty() {
            return Ok(());
        }
        unsafe {
            let ptr = self
                .device
                .map_memory(memory, 0, size, vk::MemoryMapFlags::empty())
                .map_err(|e| GpuError::Backend(format!("map_memory: {e}")))?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.cast::<u8>(), data.len());
            self.device.unmap_memory(memory);
            Ok(())
        }
    }

    /// Buat image view 2D biasa untuk format target.
    unsafe fn create_color_view(&self, image: vk::Image) -> Result<vk::ImageView, GpuError> {
        unsafe {
            self.device
                .create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(image)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(COLOR_FORMAT)
                        .subresource_range(
                            vk::ImageSubresourceRange::default()
                                .aspect_mask(vk::ImageAspectFlags::COLOR)
                                .level_count(1)
                                .layer_count(1),
                        ),
                    None,
                )
                .map_err(|e| GpuError::Backend(format!("create_image_view: {e}")))
        }
    }

    // ---- begin/end frame split ----

    /// Mulai frame offscreen: validasi ukuran, alokasi resource per-frame
    /// (staging readback, image output ± MSAA, framebuffer, command
    /// buffer), begin render pass dengan clear background Manim +
    /// viewport/scissor. Setelah ini, [`VkRenderer::draw_meshes`] boleh
    /// dipanggil berkali-kali; selesaikan dengan [`VkRenderer::end_frame`]
    /// (atau batalkan dengan [`VkRenderer::abort_frame`]).
    ///
    /// Gagal di tengah -> semua resource yang sudah dibuat ikut dihancurkan
    /// (tidak ada leak), error dikembalikan.
    pub fn begin_frame(&mut self, width: u32, height: u32) -> Result<(), GpuError> {
        if self.frame.is_some() {
            return Err(GpuError::Backend(
                "begin_frame dipanggil saat frame masih aktif (end_frame/abort_frame dulu)".into(),
            ));
        }
        validate_frame_size(width, height, self.device_props.limits.max_image_dimension2_d)?;
        let mut st = FrameState::new(width, height);
        let result = self.fill_frame_state(&mut st, width, height);
        self.frame = Some(st);
        if result.is_err() {
            self.destroy_frame_state();
            return result;
        }
        Ok(())
    }

    /// Isi `FrameState`: alokasi + record awal command buffer
    /// (render pass begin + pipeline bind + viewport). Posisi harus
    /// dipanggil sebelum `self.frame` di-set.
    fn fill_frame_state(
        &self,
        st: &mut FrameState,
        width: u32,
        height: u32,
    ) -> Result<(), GpuError> {
        unsafe {
            let readback_len = (width as usize) * (height as usize) * 4;
            let host_visible =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;

            // 1. staging readback
            st.staging = Some(self.create_buffer(
                readback_len as vk::DeviceSize,
                vk::BufferUsageFlags::TRANSFER_DST,
                host_visible,
            )?);

            // 2. image output (resolve target) + MSAA bila aktif
            st.color_image = Some(self.create_image(
                width,
                height,
                vk::SampleCountFlags::TYPE_1,
                vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
            )?);
            st.color_view = Some(self.create_color_view(st.color_image.unwrap().0)?);
            if self.msaa_samples != vk::SampleCountFlags::TYPE_1 {
                st.msaa_image = Some(self.create_image(
                    width,
                    height,
                    self.msaa_samples,
                    vk::ImageUsageFlags::COLOR_ATTACHMENT
                        | vk::ImageUsageFlags::TRANSIENT_ATTACHMENT,
                )?);
                st.msaa_view = Some(self.create_color_view(st.msaa_image.unwrap().0)?);
            }

            // 3. framebuffer — urutan attachment harus sama dengan render
            //    pass (MSAA: [msaa, resolve]; non-MSAA: [color])
            let fb_array: [vk::ImageView; 2] =
                [st.msaa_view.unwrap_or_default(), st.color_view.unwrap()];
            let fb_attachments: &[vk::ImageView] = if st.msaa_view.is_some() {
                &fb_array
            } else {
                &fb_array[..1]
            };
            st.framebuffer = Some(
                self.device
                    .create_framebuffer(
                        &vk::FramebufferCreateInfo::default()
                            .render_pass(self.render_pass)
                            .attachments(fb_attachments)
                            .width(width)
                            .height(height)
                            .layers(1),
                        None,
                    )
                    .map_err(|e| GpuError::Backend(format!("create_framebuffer: {e}")))?,
            );

            // 4. command buffer + begin render pass
            let cmd = self
                .device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(self.command_pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )
                .map_err(|e| GpuError::Backend(format!("allocate_command_buffers: {e}")))?[0];
            st.cmd = Some(cmd);
            self.device
                .begin_command_buffer(
                    cmd,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                )
                .map_err(|e| GpuError::Backend(format!("begin_command_buffer: {e}")))?;

            let bg = crate::raster::BACKGROUND;
            let clear_value = vk::ClearValue {
                color: vk::ClearColorValue {
                    float32: [bg.r, bg.g, bg.b, bg.a],
                },
            };
            let render_area = vk::Rect2D::default()
                .offset(vk::Offset2D::default())
                .extent(vk::Extent2D::default().width(width).height(height));
            self.device.cmd_begin_render_pass(
                cmd,
                &vk::RenderPassBeginInfo::default()
                    .render_pass(self.render_pass)
                    .framebuffer(st.framebuffer.unwrap())
                    .render_area(render_area)
                    .clear_values(&[clear_value]),
                vk::SubpassContents::INLINE,
            );
            self.device
                .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
            self.device.cmd_set_viewport(
                cmd,
                0,
                &[vk::Viewport::default()
                    .x(0.0)
                    .y(0.0)
                    .width(width as f32)
                    .height(height as f32)
                    .min_depth(0.0)
                    .max_depth(1.0)],
            );
            self.device.cmd_set_scissor(cmd, 0, &[render_area]);
            Ok(())
        }
    }

    /// Rekam satu batch mesh ke render pass yang sedang aktif
    /// (upload vertex/index -> bind buffer -> draw per submesh).
    /// Boleh dipanggil berkali-kali antara [`begin_frame`] dan
    /// [`end_frame`] — semua batch digambar dalam satu render pass.
    ///
    /// Gagal di tengah: buffer batch ikut dihancurkan, frame tetap
    /// valid (bisa retry atau abort).
    pub fn draw_meshes(&mut self, meshes: &[Mesh]) -> Result<(), GpuError> {
        let cmd = {
            let st = self.frame.as_ref().ok_or_else(|| {
                GpuError::Backend("draw_meshes tanpa frame aktif (begin_frame dulu)".into())
            })?;
            st.cmd
        };
        let cmd = cmd.ok_or_else(|| {
            GpuError::Backend("frame aktif tanpa command buffer (state korup)".into())
        })?;

        unsafe {
            let (vertices, indices, draws) = flatten_meshes(meshes);
            let vertex_bytes: &[u8] = as_u8_slice(&vertices);
            let index_bytes: &[u8] = as_u8_slice(&indices);
            let host_visible =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;

            // buat buffer dulu lalu daftarkan ke frame (cleanup aman
            // bila langkah berikutnya gagal)
            let (vbo, vbo_mem) = self.create_buffer(
                vertex_bytes.len() as vk::DeviceSize,
                vk::BufferUsageFlags::VERTEX_BUFFER,
                host_visible,
            )?;
            let (ibo, ibo_mem) = self.create_buffer(
                index_bytes.len() as vk::DeviceSize,
                vk::BufferUsageFlags::INDEX_BUFFER,
                host_visible,
            )?;
            if let Some(st) = self.frame.as_mut() {
                st.extra_buffers.push((vbo, vbo_mem));
                st.extra_buffers.push((ibo, ibo_mem));
            }

            self.upload_to_memory(vbo_mem, vertex_bytes.len() as vk::DeviceSize, vertex_bytes)
                .map_err(|e| {
                    GpuError::Backend(format!("upload vertex buffer: {}", e.message()))
                })?;
            self.upload_to_memory(ibo_mem, index_bytes.len() as vk::DeviceSize, index_bytes)
                .map_err(|e| GpuError::Backend(format!("upload index buffer: {}", e.message())))?;

            if !indices.is_empty() {
                self.device
                    .cmd_bind_vertex_buffers(cmd, 0, &[vbo], &[0]);
                self.device.cmd_bind_index_buffer(cmd, ibo, 0, vk::IndexType::UINT32);
                let mut first_index: u32 = 0;
                for count in &draws {
                    self.device.cmd_draw_indexed(cmd, *count, 1, first_index, 0, 0);
                    first_index += *count;
                }
            }
            Ok(())
        }
    }

    /// Selesaikan frame: end render pass, copy image -> buffer host,
    /// submit + fence wait, readback RGBA, hancurkan semua resource
    /// per-frame. Error apa pun tetap membersihkan resource.
    pub fn end_frame(&mut self) -> Result<GpuFrame, GpuError> {
        let (width, height, cmd, staging, color_image) = {
            let st = self.frame.as_ref().ok_or_else(|| {
                GpuError::Backend("end_frame tanpa frame aktif (begin_frame dulu)".into())
            })?;
            (st.width, st.height, st.cmd, st.staging, st.color_image)
        };
        let Some(cmd) = cmd else {
            self.destroy_frame_state();
            return Err(GpuError::Backend(
                "frame aktif tanpa command buffer (state korup)".into(),
            ));
        };
        let Some((staging, staging_mem)) = staging else {
            self.destroy_frame_state();
            return Err(GpuError::Backend(
                "frame aktif tanpa staging buffer (state korup)".into(),
            ));
        };
        let Some(color_image) = color_image else {
            self.destroy_frame_state();
            return Err(GpuError::Backend(
                "frame aktif tanpa image output (state korup)".into(),
            ));
        };

        let result = self.finish_and_readback(
            cmd, width, height, staging, staging_mem, color_image.0,
        );
        self.destroy_frame_state();
        result
    }

    /// Bagian eksekusi GPU `end_frame` — fence didaftarkan ke frame state
    /// segera setelah dibuat, sehingga submit/wait/map yang gagal pun
    /// tetap dibersihkan oleh `destroy_frame_state`.
    fn finish_and_readback(
        &mut self,
        cmd: vk::CommandBuffer,
        width: u32,
        height: u32,
        staging: vk::Buffer,
        staging_mem: vk::DeviceMemory,
        color_image: vk::Image,
    ) -> Result<GpuFrame, GpuError> {
        unsafe {
            let readback_len = (width as usize) * (height as usize) * 4;

            self.device.cmd_end_render_pass(cmd);
            // copy image -> buffer host (layout sudah TRANSFER_SRC via
            // finalLayout render pass, berlaku juga untuk resolve target)
            self.device.cmd_copy_image_to_buffer(
                cmd,
                color_image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                staging,
                &[vk::BufferImageCopy::default()
                    .buffer_offset(0)
                    .buffer_row_length(0)
                    .buffer_image_height(0)
                    .image_subresource(
                        vk::ImageSubresourceLayers::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .mip_level(0)
                            .base_array_layer(0)
                            .layer_count(1),
                    )
                    .image_offset(vk::Offset3D::default())
                    .image_extent(vk::Extent3D::default().width(width).height(height).depth(1))],
            );
            self.device
                .end_command_buffer(cmd)
                .map_err(|e| GpuError::Backend(format!("end_command_buffer: {e}")))?;

            let fence = self
                .device
                .create_fence(&vk::FenceCreateInfo::default(), None)
                .map_err(|e| GpuError::Backend(format!("create_fence: {e}")))?;
            if let Some(st) = self.frame.as_mut() {
                st.fence = Some(fence);
            }

            self.device
                .queue_submit(
                    self.queue,
                    &[vk::SubmitInfo::default().command_buffers(&[cmd])],
                    fence,
                )
                .map_err(|e| GpuError::Backend(format!("queue_submit: {e}")))?;
            self.device
                .wait_for_fences(&[fence], true, u64::MAX)
                .map_err(|e| GpuError::Backend(format!("wait_for_fences: {e}")))?;

            let mut pixels = vec![0u8; readback_len];
            let ptr = self
                .device
                .map_memory(staging_mem, 0, readback_len as vk::DeviceSize, vk::MemoryMapFlags::empty())
                .map_err(|e| GpuError::Backend(format!("map_memory (readback): {e}")))?;
            std::ptr::copy_nonoverlapping(ptr.cast::<u8>(), pixels.as_mut_ptr(), readback_len);
            self.device.unmap_memory(staging_mem);

            GpuFrame::new(width, height, pixels)
        }
    }

    /// Batalkan frame aktif dan hancurkan semua resource per-frame
    /// (aman dipanggil kapan saja; no-op bila tidak ada frame).
    pub fn abort_frame(&mut self) {
        self.destroy_frame_state();
    }

    /// Hancurkan seluruh resource `FrameState` (partial-safe: hanya
    /// field `Some` yang dihancurkan) dan kosongkan state.
    fn destroy_frame_state(&mut self) {
        let Some(st) = self.frame.take() else {
            return;
        };
        unsafe {
            if let Some(fence) = st.fence {
                self.device.destroy_fence(fence, None);
            }
            if let Some(cmd) = st.cmd {
                self.device.free_command_buffers(self.command_pool, &[cmd]);
            }
            if let Some(fb) = st.framebuffer {
                self.device.destroy_framebuffer(fb, None);
            }
            if let Some(view) = st.msaa_view {
                self.device.destroy_image_view(view, None);
            }
            if let Some(view) = st.color_view {
                self.device.destroy_image_view(view, None);
            }
            if let Some((image, mem)) = st.msaa_image {
                self.device.destroy_image(image, None);
                self.device.free_memory(mem, None);
            }
            if let Some((image, mem)) = st.color_image {
                self.device.destroy_image(image, None);
                self.device.free_memory(mem, None);
            }
            if let Some((buffer, mem)) = st.staging {
                self.device.destroy_buffer(buffer, None);
                self.device.free_memory(mem, None);
            }
            for (buffer, mem) in st.extra_buffers {
                self.device.destroy_buffer(buffer, None);
                self.device.free_memory(mem, None);
            }
        }
    }

    /// Render offscreen lengkap satu panggilan: [`begin_frame`] +
    /// [`draw_meshes`] + [`end_frame`]. Bila `draw_meshes` gagal, frame
    /// di-abort otomatis (tanpa leak). Background selalu
    /// [`crate::raster::BACKGROUND`].
    pub fn render_meshes(
        &mut self,
        meshes: &[Mesh],
        width: u32,
        height: u32,
    ) -> Result<GpuFrame, GpuError> {
        self.begin_frame(width, height)?;
        let result = match self.draw_meshes(meshes) {
            Ok(()) => self.end_frame(),
            Err(e) => Err(e),
        };
        if result.is_err() {
            self.abort_frame();
        }
        result
    }
}

impl Drop for VkRenderer {
    fn drop(&mut self) {
        // ash 0.38 tidak punya Drop otomatis — destroy manual, urutan
        // child -> device -> instance. Frame aktif dibersihkan dulu.
        self.destroy_frame_state();
        unsafe {
            self.device.destroy_shader_module(self.vs_module, None);
            self.device.destroy_shader_module(self.fs_module, None);
            self.device.destroy_command_pool(self.command_pool, None);
            self.device.destroy_pipeline(self.pipeline, None);
            self.device
                .destroy_pipeline_layout(self.pipeline_layout, None);
            self.device.destroy_render_pass(self.render_pass, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

impl GpuRenderer for VkRenderer {
    fn probe() -> Option<GpuCapabilities> {
        probe()
    }

    fn render_meshes(
        &mut self,
        meshes: &[Mesh],
        width: u32,
        height: u32,
    ) -> Result<GpuFrame, GpuError> {
        self.render_meshes(meshes, width, height)
    }
}

/// Cast `&[T]` ke `&[u8]` untuk upload (MeshVertex repr(C), f32 arrays).
fn as_u8_slice<T>(s: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(s.as_ptr().cast::<u8>(), std::mem::size_of_val(s)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::Handle as _;

    /// naga pure-Rust: GLSL -> SPIR-V bisa diuji TANPA GPU/driver.
    #[test]
    fn glsl_compiles_to_spirv_runtime() {
        let vs = compile_glsl(naga::ShaderStage::Vertex, VERTEX_SHADER_GLSL, "vertex")
            .expect("vertex shader harus valid");
        let fs = compile_glsl(naga::ShaderStage::Fragment, FRAGMENT_SHADER_GLSL, "fragment")
            .expect("fragment shader harus valid");
        // SPIR-V magic number 0x07230203 (little-endian byte pertama word)
        assert_eq!(vs[0], 0x07230203, "magic SPIR-V vs");
        assert_eq!(fs[0], 0x07230203, "magic SPIR-V fs");
        assert!(vs.len() > 20 && fs.len() > 20, "modul SPIR-V terlalu kecil");
    }

    /// Cache SPIR-V: kunci deterministik + hit tanpa kompilasi ulang
    /// (Arc identik), stage berbeda -> kunci berbeda. Tanpa device.
    #[test]
    fn spirv_cache_key_and_hits() {
        let vs_key = ShaderCacheKey::new(naga::ShaderStage::Vertex, VERTEX_SHADER_GLSL);
        let vs_key2 = ShaderCacheKey::new(naga::ShaderStage::Vertex, VERTEX_SHADER_GLSL);
        assert_eq!(vs_key, vs_key2, "kunci sumber sama harus identik");

        let a = compile_glsl_cached(naga::ShaderStage::Vertex, VERTEX_SHADER_GLSL, "vertex")
            .expect("compile vs 1");
        let b = compile_glsl_cached(naga::ShaderStage::Vertex, VERTEX_SHADER_GLSL, "vertex")
            .expect("compile vs 2");
        assert!(Arc::ptr_eq(&a, &b), "hit cache harus modul yang sama");

        let fs = compile_glsl_cached(naga::ShaderStage::Fragment, FRAGMENT_SHADER_GLSL, "fragment")
            .expect("compile fs");
        assert!(!Arc::ptr_eq(&a, &fs), "stage berbeda = modul berbeda");
    }

    /// glsl_for_naga: hanya baris #version pertama yang diubah.
    #[test]
    fn glsl_version_bump_only_first_line() {
        let bumped = glsl_for_naga(VERTEX_SHADER_GLSL);
        assert!(bumped.starts_with("#version 450"));
        assert!(VERTEX_SHADER_GLSL.starts_with("#version 330"));
        // string tanpa versi 330 tidak berubah
        let plain = glsl_for_naga("#version 450\nvoid main() {}");
        assert_eq!(plain, "#version 450\nvoid main() {}");
    }

    /// Probe di sandbox headless (tanpa libvulkan) -> None, tanpa panic.
    #[test]
    fn vulkan_probe_graceful_without_loader() {
        let caps = std::panic::catch_unwind(probe);
        assert!(caps.is_ok());
        // di sandbox ini tidak ada libvulkan -> None (bila ada loader,
        // Some juga valid)
    }

    /// probe_with_error: Ok (ada loader+ICD) atau Err dengan pesan
    /// yang informatif (menyebut loader libvulkan) — tanpa panic.
    #[test]
    fn probe_with_error_message_is_informative() {
        let result = std::panic::catch_unwind(probe_with_error);
        assert!(result.is_ok(), "probe_with_error tidak boleh panic");
        match result.expect("tidak panic") {
            Ok(caps) => assert!(caps.max_texture_size > 0, "caps valid"),
            Err(e) => {
                let msg = e.to_string();
                assert!(!msg.is_empty());
                assert!(
                    msg.to_lowercase().contains("vulkan"),
                    "pesan error harus menyebut Vulkan: {msg}"
                );
            }
        }
    }

    /// build_instance butuh loader — di sandbox harus error rapi.
    #[test]
    fn build_instance_no_panic_without_loader() {
        let result = std::panic::catch_unwind(|| {
            unsafe { Entry::load() }.ok().and_then(|entry| build_instance(&entry, false).ok())
        });
        assert!(result.is_ok());
    }

    /// load_entry: tanpa loader -> GpuError::Unavailable dengan pesan
    /// yang menyebut libvulkan; dengan loader -> Ok.
    #[test]
    fn load_entry_reports_missing_loader_clearly() {
        match load_entry() {
            Ok(_) => {} // loader ada — valid di mesin dengan Vulkan
            Err(e) => {
                let msg = e.to_string().to_lowercase();
                assert!(msg.contains("libvulkan"), "pesan harus menyebut libvulkan: {msg}");
                assert!(msg.contains("install") || msg.contains("loader"),
                    "pesan harus menyertakan panduan: {msg}");
            }
        }
    }

    /// validate_frame_size: 0 -> InvalidFramebuffer sebelum alokasi;
    /// ukuran normal -> Ok; melebihi limit device -> error; overflow
    /// platform -> error (semua tanpa device).
    #[test]
    fn frame_size_validation() {
        assert!(validate_frame_size(0, 10, 16384).is_err(), "width 0");
        assert!(validate_frame_size(10, 0, 16384).is_err(), "height 0");
        assert!(validate_frame_size(0, 0, 16384).is_err(), "kedua 0");
        assert!(validate_frame_size(64, 64, 16384).is_ok());
        assert!(validate_frame_size(16384, 16384, 16384).is_ok());
        assert!(validate_frame_size(16385, 8, 16384).is_err(), "lewat limit");
        // overflow readback: 4096^2 * 4 = 64 MB ok, tapi bila limit
        // platform 32-bit akan ditolak — gunakan u64 math internal
        assert!(validate_frame_size(4096, 4096, 16384).is_ok());
    }

    /// clamp_msaa_samples: default/0 -> 1; pilih sampel didukung
    /// terbesar <= permintaan; tidak didukung -> fallback 1.
    #[test]
    fn msaa_clamping() {
        let all = vk::SampleCountFlags::TYPE_1
            | vk::SampleCountFlags::TYPE_2
            | vk::SampleCountFlags::TYPE_4
            | vk::SampleCountFlags::TYPE_8;
        let only1 = vk::SampleCountFlags::TYPE_1;
        let one_and_four = vk::SampleCountFlags::TYPE_1 | vk::SampleCountFlags::TYPE_4;

        assert!(clamp_msaa_samples(0, all) == vk::SampleCountFlags::TYPE_1);
        assert!(clamp_msaa_samples(1, only1) == vk::SampleCountFlags::TYPE_1);
        assert!(clamp_msaa_samples(4, all) == vk::SampleCountFlags::TYPE_4);
        assert!(clamp_msaa_samples(8, all) == vk::SampleCountFlags::TYPE_8);
        assert!(
            clamp_msaa_samples(64, all) == vk::SampleCountFlags::TYPE_8,
            "clamp ke terbesar didukung"
        );
        assert!(
            clamp_msaa_samples(3, one_and_four) == vk::SampleCountFlags::TYPE_1,
            "2 tidak didukung -> 1"
        );
        assert!(
            clamp_msaa_samples(2, one_and_four) == vk::SampleCountFlags::TYPE_1,
            "2 tidak didukung -> 1"
        );
        assert!(clamp_msaa_samples(4, one_and_four) == vk::SampleCountFlags::TYPE_4);
        assert!(clamp_msaa_samples(16, one_and_four) == vk::SampleCountFlags::TYPE_4);
        assert!(
            clamp_msaa_samples(16, only1) == vk::SampleCountFlags::TYPE_1,
            "fallback 1"
        );
    }

    /// env_flag: hanya 1/true/on/yes (case-insensitive) yang aktif.
    #[test]
    fn env_flag_parsing() {
        for on in ["1", "true", "TRUE", "On", "yes", " 1 "] {
            assert!(env_flag(Some(on)), "{on} harus aktif");
        }
        for off in [None, Some(""), Some("0"), Some("false"), Some("no"), Some("y"), Some("junk")] {
            assert!(!env_flag(off), "{off:?} harus mati");
        }
    }

    /// env_msaa: angka valid dipakai; invalid/0/luar rentang -> 1.
    #[test]
    fn env_msaa_parsing() {
        assert_eq!(env_msaa(None), 1);
        assert_eq!(env_msaa(Some("")), 1);
        assert_eq!(env_msaa(Some("0")), 1);
        assert_eq!(env_msaa(Some("-4")), 1);
        assert_eq!(env_msaa(Some("abc")), 1);
        assert_eq!(env_msaa(Some("4.5")), 1);
        assert_eq!(env_msaa(Some("1")), 1);
        assert_eq!(env_msaa(Some("2")), 2);
        assert_eq!(env_msaa(Some("4")), 4);
        assert_eq!(env_msaa(Some("64")), 64);
        assert_eq!(env_msaa(Some("65")), 1, "lewat batas -> 1");
        assert_eq!(env_msaa(Some(" 8 ")), 8, "whitespace di-trim");
    }

    /// device_score: discrete > integrated > virtual > cpu > other;
    /// tanpa graphics = 0 apa pun tipenya.
    #[test]
    fn device_score_ordering() {
        let discrete = device_score(vk::PhysicalDeviceType::DISCRETE_GPU, true);
        let integrated = device_score(vk::PhysicalDeviceType::INTEGRATED_GPU, true);
        let virtual_ = device_score(vk::PhysicalDeviceType::VIRTUAL_GPU, true);
        let cpu = device_score(vk::PhysicalDeviceType::CPU, true);
        let other = device_score(vk::PhysicalDeviceType::OTHER, true);
        assert!(discrete > integrated && integrated > virtual_ && virtual_ > cpu && cpu > other);
        assert_eq!(device_score(vk::PhysicalDeviceType::DISCRETE_GPU, false), 0);
        assert_eq!(device_score(vk::PhysicalDeviceType::CPU, false), 0);
    }

    /// rank_devices (murni): discrete dipilih walau bukan kandidat
    /// pertama; device tanpa graphics terakhir; filter substring
    /// case-insensitive; filter tidak cocok -> error berisi daftar.
    #[test]
    fn rank_devices_prefers_discrete_and_graphics() {
        use vk::PhysicalDeviceType as T;
        let pd = |n: u64| vk::PhysicalDevice::from_raw(n);
        let c = |handle: vk::PhysicalDevice,
                 ty: vk::PhysicalDeviceType,
                 name: &str,
                 gfx: bool|
         -> DeviceCandidate {
            DeviceCandidate {
                handle,
                device_type: ty,
                name: name.into(),
                has_graphics: gfx,
                max_texture_size: 8192,
                device_id: 1,
            }
        };
        // integrated duluan di daftar, discrete belakangan -> discrete menang
        let list = [
            c(pd(1), T::INTEGRATED_GPU, "Intel UHD", true),
            c(pd(2), T::DISCRETE_GPU, "NVIDIA GeForce", true),
        ];
        assert_eq!(rank_devices(&list, None).expect("ada"), 1);

        // tanpa graphics: kandidat kedua (punya graphics) menang
        let list = [
            c(pd(1), T::DISCRETE_GPU, "NVIDIA Headless", false),
            c(pd(2), T::CPU, "llvmpipe", true),
        ];
        assert_eq!(rank_devices(&list, None).expect("ada"), 1);

        // semua tanpa graphics -> skor 0 semua, tetap ada pilihan terbaik
        let list = [c(pd(1), T::CPU, "llvmpipe", false)];
        assert_eq!(rank_devices(&list, None).expect("ada"), 0);

        // filter substring case-insensitive
        let list = [c(pd(1), T::CPU, "llvmpipe (LLVM)", true), c(pd(2), T::CPU, "SwiftShader", true)];
        assert_eq!(rank_devices(&list, Some("LLVM")).expect("cocok"), 0);
        assert_eq!(rank_devices(&list, Some("swiftshader")).expect("cocok"), 1);
        let err = rank_devices(&list, Some("rtx4090")).expect_err("tidak ada cocok");
        assert!(err.to_string().contains("llvmpipe"), "error harus daftar nama: {err}");
    }

    /// VkBlendMode: StraightAlpha = faktor SRC_ALPHA/1-SA (RGB sama
    /// dengan glBlendFunc backend GL) dengan alpha over yang benar;
    /// Premultiplied = ONE/1-SA; Disabled = blend off.
    #[test]
    fn blend_mode_attachment_state() {
        let st = VkBlendMode::StraightAlpha.attachment_state();
        assert!(st.blend_enable == vk::TRUE);
        assert!(st.src_color_blend_factor == vk::BlendFactor::SRC_ALPHA);
        assert!(st.dst_color_blend_factor == vk::BlendFactor::ONE_MINUS_SRC_ALPHA);
        assert!(st.src_alpha_blend_factor == vk::BlendFactor::ONE);
        assert!(st.dst_alpha_blend_factor == vk::BlendFactor::ONE_MINUS_SRC_ALPHA);
        assert!(st.color_write_mask == vk::ColorComponentFlags::RGBA);

        let pre = VkBlendMode::Premultiplied.attachment_state();
        assert!(pre.blend_enable == vk::TRUE);
        assert!(pre.src_color_blend_factor == vk::BlendFactor::ONE);
        assert!(pre.dst_color_blend_factor == vk::BlendFactor::ONE_MINUS_SRC_ALPHA);

        let off = VkBlendMode::Disabled.attachment_state();
        assert!(off.blend_enable == vk::FALSE);

        assert!(VkBlendMode::default() == VkBlendMode::StraightAlpha);
    }

    /// create() satu-panggilan: di headless tanpa loader -> error rapi
    /// (tidak panic); di mesin ber-Vulkan -> renderer hidup: jalur
    /// zero-size error, MSAA plumbing, blend mode, dan frame split
    /// diuji bila device tersedia.
    #[test]
    fn create_offscreen_clean_error_or_working_renderer() {
        let result = std::panic::catch_unwind(|| {
            VkRenderer::create().map(|mut r| {
                // jalur zero-size: error sebelum alokasi apa pun
                assert!(r.render_meshes(&[], 0, 10).is_err(), "width 0 harus error");
                assert!(r.render_meshes(&[], 10, 0).is_err(), "height 0 harus error");
                assert!(r.render_meshes(&[], 0, 0).is_err(), "0x0 harus error");

                // default konfigurasi
                assert_eq!(r.msaa_samples(), 1, "default tanpa MSAA");
                assert_eq!(r.blend_mode(), VkBlendMode::StraightAlpha);
                assert!(!r.device_name().is_empty());
                let supported = r.supported_sample_counts();
                assert!(supported.contains(vk::SampleCountFlags::TYPE_1));

                // MSAA plumbing: clamp + rebuild pipeline
                let got = r.set_msaa_samples(4).expect("set msaa 4");
                assert!(got >= 1 && (got as f64).log2().fract() == 0.0, "pangkat dua: {got}");
                assert_eq!(r.msaa_samples(), got);
                // render sekali dengan MSAA aktif (ukuran kecil)
                let frame = r.render_meshes(&[], 16, 16).expect("render msaa");
                assert_eq!(frame.pixels.len(), 16 * 16 * 4);
                // kembali ke 1
                r.set_msaa_samples(1).expect("set msaa 1");
                assert_eq!(r.msaa_samples(), 1);

                // blend mode config
                r.set_blend_mode(VkBlendMode::Premultiplied).expect("set blend");
                assert_eq!(r.blend_mode(), VkBlendMode::Premultiplied);
                r.set_blend_mode(VkBlendMode::StraightAlpha).expect("set blend");

                // begin/draw/end split: dua batch dalam satu render pass
                r.begin_frame(16, 16).expect("begin");
                r.begin_frame(16, 16).expect_err("begin ganda harus error");
                r.draw_meshes(&[]).expect("draw 1");
                r.draw_meshes(&[]).expect("draw 2");
                r.end_frame().expect("end");

                // end tanpa frame -> error rapi, bukan panic
                assert!(r.end_frame().is_err(), "end tanpa frame");
                assert!(r.draw_meshes(&[]).is_err(), "draw tanpa frame");

                // abort_frame tanpa frame: no-op aman
                r.abort_frame();

                // render full dengan ukuran besar-kecil tetap ok
                let frame = r.render_meshes(&[], 8, 8).expect("render akhir");
                assert_eq!(frame.pixels.len(), 8 * 8 * 4);
                r
            })
        });
        assert!(result.is_ok(), "create() tidak boleh panic headless");
    }
}
