//! Backend **Vulkan** (ash) — render offscreen ke image
//! `R8G8R8A8_UNORM` via renderpass, lalu `cmd_copy_image_to_buffer`
//! + map memory untuk mengambil frame RGBA top-down.
//!
//! Pembagian tanggung jawab (pola sama dengan backend OpenGL):
//! - pemanggil membuat `ash::Entry` (loader) — crate hanya menyediakan
//!   helper [`build_instance`], [`find_graphics_queue_family`],
//!   [`create_logical_device`];
//! - [`VkRenderer`] memiliki pipeline graphics (SPIR-V dikompilasi
//!   runtime dari GLSL via `naga`), renderpass, dan command pool;
//! - sinkronisasi memakai fence per frame (submit + wait).

use std::ffi::CString;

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

// ---------------------------------------------------------------------------
// Helper instance / device (dipanggil pemanggil crate via Entry)
// ---------------------------------------------------------------------------

/// Bangun `vk::Instance` — helper layer + extension builder.
///
/// Offscreen rendering **tidak butuh surface extension** (tanpa
/// VK_KHR_surface), jadi instance bisa dibuat di server headless
/// sekalipun, selama loader `libvulkan.so.1` ada.
/// `enable_validation` hanya mengaktifkan layer bila memang tersedia.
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
    if enable_validation {
        let want = CString::new(VALIDATION_LAYER).expect("CString valid");
        let available = unsafe { entry.enumerate_instance_layer_properties() }.unwrap_or_default();
        let has_layer = available.iter().any(|l| {
            let bytes: Vec<u8> = l
                .layer_name
                .iter()
                .map(|&c| c as u8)
                .take_while(|&b| b != 0)
                .collect();
            bytes.as_slice() == want.as_bytes()
        });
        if has_layer {
            layers.push(want);
        }
    }
    let layer_ptrs: Vec<*const std::os::raw::c_char> =
        layers.iter().map(|l| l.as_ptr()).collect();
    // offscreen: tanpa instance extension
    let ext_ptrs: Vec<*const std::os::raw::c_char> = Vec::new();

    let ci = vk::InstanceCreateInfo::default()
        .application_info(&app_info)
        .enabled_layer_names(&layer_ptrs)
        .enabled_extension_names(&ext_ptrs);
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

/// Probe Vulkan: load entry (dlopen `libvulkan.so.1`) + instance +
/// enumerate physical device pertama. Tidak butuh display/GPU aktif;
/// sandbox headless tanpa loader -> `None`. Tidak pernah panic.
pub fn probe() -> Option<GpuCapabilities> {
    let entry = unsafe { Entry::load() }.ok()?;
    let instance = build_instance(&entry, false).ok()?;
    let caps = unsafe {
        let pdevices = instance.enumerate_physical_devices().ok()?;
        let pd = *pdevices.first()?;
        let props = instance.get_physical_device_properties(pd);
        let name: Vec<u8> = props
            .device_name
            .iter()
            .map(|&c| c as u8)
            .take_while(|&b| b != 0)
            .collect();
        GpuCapabilities {
            backend: GpuBackend::Vulkan,
            device_name: String::from_utf8_lossy(&name).to_string(),
            max_texture_size: props.limits.max_image_dimension2_d,
        }
    };
    unsafe { instance.destroy_instance(None) };
    Some(caps)
}

// ---------------------------------------------------------------------------
// Kompilasi GLSL -> SPIR-V via naga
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

// ---------------------------------------------------------------------------
// VkRenderer
// ---------------------------------------------------------------------------

/// Renderer Vulkan offscreen. Memiliki `Instance` + `Device` (created
/// oleh pemanggil lewat helper di atas) dan menghancurkannya di `Drop`.
pub struct VkRenderer {
    instance: Instance,
    device: Device,
    physical_device: vk::PhysicalDevice,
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
}

impl VkRenderer {
    /// Bangun pipeline dari instance/device yang dibuat pemanggil
    /// (mis. via [`build_instance`] + [`create_logical_device`], atau
    /// instance/device sendiri dengan swapchain lain).
    ///
    /// Langkah: kompilasi GLSL -> SPIR-V (naga), buat shader module,
    /// renderpass offscreen (final layout TRANSFER_SRC), graphics
    /// pipeline (viewport/scissor dinamis, blending SRC_ALPHA), dan
    /// command pool.
    pub fn new(
        instance: Instance,
        device: Device,
        physical_device: vk::PhysicalDevice,
        queue_family_index: u32,
        queue: vk::Queue,
    ) -> Result<Self, GpuError> {
        unsafe {
            let vs_code = compile_glsl(naga::ShaderStage::Vertex, VERTEX_SHADER_GLSL, "vertex")?;
            let fs_code =
                compile_glsl(naga::ShaderStage::Fragment, FRAGMENT_SHADER_GLSL, "fragment")?;
            let vs_module = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&vs_code), None)
                .map_err(|e| GpuError::Backend(format!("create_shader_module (vs): {e}")))?;
            let fs_module = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&fs_code), None)
                .map_err(|e| GpuError::Backend(format!("create_shader_module (fs): {e}")))?;

            // ---- renderpass offscreen ----
            let attachment = vk::AttachmentDescription::default()
                .format(COLOR_FORMAT)
                .samples(vk::SampleCountFlags::TYPE_1)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
                .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
                .initial_layout(vk::ImageLayout::UNDEFINED)
                .final_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL);
            let color_ref = vk::AttachmentReference::default()
                .attachment(0)
                .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
            let subpass = vk::SubpassDescription::default()
                .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
                .color_attachments(std::slice::from_ref(&color_ref));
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
                .attachments(std::slice::from_ref(&attachment))
                .subpasses(std::slice::from_ref(&subpass))
                .dependencies(&dependencies);
            let render_pass = device
                .create_render_pass(&rp_ci, None)
                .map_err(|e| GpuError::Backend(format!("create_render_pass: {e}")))?;

            // ---- pipeline graphics ----
            let entry_name = CString::new("main").expect("CString valid");
            let stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(vs_module)
                    .name(&entry_name),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(fs_module)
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
                .rasterization_samples(vk::SampleCountFlags::TYPE_1);
            // straight alpha over — komposit sama seperti raster/GL
            let blend_attachment = vk::PipelineColorBlendAttachmentState::default()
                .blend_enable(true)
                .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
                .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .color_blend_op(vk::BlendOp::ADD)
                .src_alpha_blend_factor(vk::BlendFactor::ONE)
                .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                .alpha_blend_op(vk::BlendOp::ADD)
                .color_write_mask(vk::ColorComponentFlags::RGBA);
            let color_blend = vk::PipelineColorBlendStateCreateInfo::default()
                .attachments(std::slice::from_ref(&blend_attachment));
            let depth_stencil = vk::PipelineDepthStencilStateCreateInfo::default();
            let dynamic_state = vk::PipelineDynamicStateCreateInfo::default()
                .dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
            let pipeline_layout = device
                .create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)
                .map_err(|e| GpuError::Backend(format!("create_pipeline_layout: {e}")))?;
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
                .layout(pipeline_layout)
                .render_pass(render_pass)
                .subpass(0);
            let pipelines = device
                .create_graphics_pipelines(vk::PipelineCache::null(), &[pipeline_ci], None)
                .map_err(|(_pipes, e)| GpuError::Backend(format!("create_graphics_pipelines: {e}")))?;
            let pipeline = pipelines[0];

            let command_pool = device
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
                        .queue_family_index(queue_family_index),
                    None,
                )
                .map_err(|e| GpuError::Backend(format!("create_command_pool: {e}")))?;

            Ok(Self {
                instance,
                device,
                physical_device,
                queue_family_index,
                queue,
                pipeline,
                pipeline_layout,
                render_pass,
                command_pool,
                vs_module,
                fs_module,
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
        let type_index = self.find_memory_type(reqs, props)?;
        let memory = self
            .device
            .allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(reqs.size)
                    .memory_type_index(type_index),
                None,
            )
            .map_err(|e| GpuError::Backend(format!("allocate_memory (buffer): {e}")))?;
        self.device
            .bind_buffer_memory(buffer, memory, 0)
            .map_err(|e| GpuError::Backend(format!("bind_buffer_memory: {e}")))?;
        Ok((buffer, memory))
    }

    /// Buat image offscreen 2D (COLOR_ATTACHMENT | TRANSFER_SRC) +
    /// alokasi DEVICE_LOCAL + bind.
    unsafe fn create_offscreen_image(
        &self,
        width: u32,
        height: u32,
    ) -> Result<(vk::Image, vk::DeviceMemory), GpuError> {
        let image = self
            .device
            .create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(COLOR_FORMAT)
                    .extent(vk::Extent3D::default().width(width).height(height).depth(1))
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .initial_layout(vk::ImageLayout::UNDEFINED),
                None,
            )
            .map_err(|e| GpuError::Backend(format!("create_image: {e}")))?;
        let reqs = self.device.get_image_memory_requirements(image);
        let type_index = self.find_memory_type(reqs, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
        let memory = self
            .device
            .allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(reqs.size)
                    .memory_type_index(type_index),
                None,
            )
            .map_err(|e| GpuError::Backend(format!("allocate_memory (image): {e}")))?;
        self.device
            .bind_image_memory(image, memory, 0)
            .map_err(|e| GpuError::Backend(format!("bind_image_memory: {e}")))?;
        Ok((image, memory))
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
        let ptr = self
            .device
            .map_memory(memory, 0, size, vk::MemoryMapFlags::empty())
            .map_err(|e| GpuError::Backend(format!("map_memory: {e}")))?;
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.cast::<u8>(), data.len());
        self.device.unmap_memory(memory);
        Ok(())
    }

    /// Render offscreen lengkap: upload vertex/index -> renderpass
    /// (clear background Manim, draw fill lalu stroke per mesh) ->
    /// copy image ke buffer host -> fence wait -> readback RGBA.
    pub fn render_meshes(
        &mut self,
        meshes: &[Mesh],
        width: u32,
        height: u32,
    ) -> Result<GpuFrame, GpuError> {
        if width == 0 || height == 0 {
            return Err(GpuError::Backend("ukuran frame tidak boleh 0".into()));
        }
        unsafe {
            let (vertices, indices, draws) = flatten_meshes(meshes);
            let vertex_bytes: &[u8] = as_u8_slice(&vertices);
            let index_bytes: &[u8] = as_u8_slice(&indices);
            let readback_len = (width as usize) * (height as usize) * 4;
            let host_visible =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;

            // 1. resource per-call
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
            let (staging, staging_mem) = self.create_buffer(
                readback_len as vk::DeviceSize,
                vk::BufferUsageFlags::TRANSFER_DST,
                host_visible,
            )?;
            let (image, image_mem) = self.create_offscreen_image(width, height)?;
            let view = self
                .device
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
                .map_err(|e| GpuError::Backend(format!("create_image_view: {e}")))?;
            let framebuffer = self
                .device
                .create_framebuffer(
                    &vk::FramebufferCreateInfo::default()
                        .render_pass(self.render_pass)
                        .attachments(std::slice::from_ref(&view))
                        .width(width)
                        .height(height)
                        .layers(1),
                    None,
                )
                .map_err(|e| GpuError::Backend(format!("create_framebuffer: {e}")))?;

            // 2. upload vertex/index
            self.upload_to_memory(vbo_mem, vertex_bytes.len() as vk::DeviceSize, vertex_bytes)?;
            self.upload_to_memory(ibo_mem, index_bytes.len() as vk::DeviceSize, index_bytes)?;

            // 3. record command buffer
            let cmd = self
                .device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(self.command_pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )
                .map_err(|e| GpuError::Backend(format!("allocate_command_buffers: {e}")))?[0];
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
                    .framebuffer(framebuffer)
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
            self.device.cmd_end_render_pass(cmd);

            // copy image -> buffer host (layout sudah TRANSFER_SRC via
            // finalLayout renderpass)
            self.device.cmd_copy_image_to_buffer(
                cmd,
                image,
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

            // 4. submit + fence sync
            let fence = self
                .device
                .create_fence(&vk::FenceCreateInfo::default(), None)
                .map_err(|e| GpuError::Backend(format!("create_fence: {e}")))?;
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

            // 5. readback
            let mut pixels = vec![0u8; readback_len];
            let ptr = self
                .device
                .map_memory(staging_mem, 0, readback_len as vk::DeviceSize, vk::MemoryMapFlags::empty())
                .map_err(|e| GpuError::Backend(format!("map_memory (readback): {e}")))?;
            std::ptr::copy_nonoverlapping(ptr.cast::<u8>(), pixels.as_mut_ptr(), readback_len);
            self.device.unmap_memory(staging_mem);

            // 6. cleanup resource per-call
            self.device.destroy_fence(fence, None);
            self.device
                .free_command_buffers(self.command_pool, &[cmd]);
            self.device.destroy_framebuffer(framebuffer, None);
            self.device.destroy_image_view(view, None);
            self.device.destroy_image(image, None);
            self.device.free_memory(image_mem, None);
            self.device.destroy_buffer(staging, None);
            self.device.free_memory(staging_mem, None);
            self.device.destroy_buffer(vbo, None);
            self.device.free_memory(vbo_mem, None);
            self.device.destroy_buffer(ibo, None);
            self.device.free_memory(ibo_mem, None);

            GpuFrame::new(width, height, pixels)
        }
    }
}

impl Drop for VkRenderer {
    fn drop(&mut self) {
        // ash 0.38 tidak punya Drop otomatis — destroy manual, urutan
        // child -> device -> instance.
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

    /// Probe di sandbox headless (tanpa libvulkan) -> None, tanpa panic.
    #[test]
    fn vulkan_probe_graceful_without_loader() {
        let caps = std::panic::catch_unwind(probe);
        assert!(caps.is_ok());
        // di sandbox ini tidak ada libvulkan -> None (bila ada loader,
        // Some juga valid)
    }

    /// build_instance butuh loader — di sandbox harus error rapi.
    #[test]
    fn build_instance_no_panic_without_loader() {
        let result = std::panic::catch_unwind(|| {
            unsafe { Entry::load() }.ok().and_then(|entry| build_instance(&entry, false).ok())
        });
        assert!(result.is_ok());
    }
}
