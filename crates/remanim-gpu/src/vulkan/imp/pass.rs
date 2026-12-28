//! Render pass + framebuffer + graphics pipeline (Fase 8 scaffold).
//! (Dipecah dari vulkan.rs — verbatim.)

use ash::vk;
use ash::Device as AshDevice;

use super::renderer::VulkanRenderer;
use super::spirv::{spirv_bytes, FRAG_SPIRV, VERT_SPIRV};
use crate::backend::GpuError;
use crate::vulkan::helpers::load_spirv;

impl VulkanRenderer {
    /// Render pass satu attachment RGBA8 (layout akhir TRANSFER_SRC
    /// supaya bisa langsung di-copy ke buffer setelah render).
    pub(super) unsafe fn create_render_pass(&mut self) -> Result<(), GpuError> {
        let d: &AshDevice = &self.device;
        let attachment = vk::AttachmentDescription {
            format: vk::Format::R8G8B8A8_UNORM,
            samples: vk::SampleCountFlags::TYPE_1,
            load_op: vk::AttachmentLoadOp::CLEAR,
            store_op: vk::AttachmentStoreOp::STORE,
            stencil_load_op: vk::AttachmentLoadOp::DONT_CARE,
            stencil_store_op: vk::AttachmentStoreOp::DONT_CARE,
            initial_layout: vk::ImageLayout::UNDEFINED,
            final_layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            ..Default::default()
        };
        let color_ref = vk::AttachmentReference {
            attachment: 0,
            layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        };
        let subpass = vk::SubpassDescription {
            pipeline_bind_point: vk::PipelineBindPoint::GRAPHICS,
            color_attachment_count: 1,
            // Catatan: field pointer *const T — array->pointer butuh
            // konversi eksplisit (as_ptr), bukan koersi implisit.
            p_color_attachments: [color_ref].as_ptr(),
            ..Default::default()
        };
        let dependency = vk::SubpassDependency {
            src_subpass: vk::SUBPASS_EXTERNAL,
            dst_subpass: 0,
            src_stage_mask: vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
            dst_stage_mask: vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
            src_access_mask: vk::AccessFlags::empty(),
            dst_access_mask: vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
            ..Default::default()
        };
        // SAFETY: semua struct referensi hidup selama pemanggilan.
        let render_pass = unsafe {
            d.create_render_pass(
                &vk::RenderPassCreateInfo {
                    attachment_count: 1,
                    p_attachments: [attachment].as_ptr(),
                    subpass_count: 1,
                    p_subpasses: [subpass].as_ptr(),
                    dependency_count: 1,
                    p_dependencies: [dependency].as_ptr(),
                    ..Default::default()
                },
                None,
            )
        }
        .map_err(|e| GpuError::Context(format!("gagal membuat render pass: {e}")))?;
        self.render_pass = render_pass;
        Ok(())
    }

    /// Framebuffer ukuran saat ini (dibuat ulang oleh `resize`).
    pub(super) unsafe fn create_framebuffer(&mut self) -> Result<(), GpuError> {
        let d: &AshDevice = &self.device;
        // SAFETY: render pass + image view sudah ada dan valid.
        let framebuffer = unsafe {
            d.create_framebuffer(
                &vk::FramebufferCreateInfo {
                    render_pass: self.render_pass,
                    attachment_count: 1,
                    p_attachments: [self.image_view].as_ptr(),
                    width: self.width,
                    height: self.height,
                    layers: 1,
                    ..Default::default()
                },
                None,
            )
        }
        .map_err(|e| GpuError::Context(format!("gagal membuat framebuffer: {e}")))?;
        self.framebuffer = framebuffer;
        Ok(())
    }

    /// Graphics pipeline scaffolding (Fase 8): SPIR-V embedded ->
    /// shader module, pipeline layout tanpa descriptor, vertex input
    /// pos vec2 + color vec4, dynamic viewport/scissor, blend alpha
    /// non-premultiplied (straight).
    pub(super) unsafe fn create_pipeline(&mut self) -> Result<(), GpuError> {
        let d: &AshDevice = &self.device;
        let vert_bytes = spirv_bytes(VERT_SPIRV);
        let frag_bytes = spirv_bytes(FRAG_SPIRV);
        let vert_words = load_spirv(&vert_bytes)?;
        let frag_words = load_spirv(&frag_bytes)?;
        let make_module = |words: &[u32]| {
            // SAFETY: `words` valid selama pemanggilan create_shader_module.
            unsafe {
                d.create_shader_module(
                    &vk::ShaderModuleCreateInfo {
                        code_size: words.len() * 4,
                        p_code: words.as_ptr(),
                        ..Default::default()
                    },
                    None,
                )
            }
        };
        let vert_module = match make_module(&vert_words) {
            Ok(m) => m,
            Err(e) => return Err(GpuError::Shader(format!("module vertex: {e}"))),
        };
        let frag_module = match make_module(&frag_words) {
            Ok(m) => m,
            Err(e) => {
                // SAFETY: module vertex baru dibuat, tidak sedang dipakai.
                unsafe { d.destroy_shader_module(vert_module, None) };
                return Err(GpuError::Shader(format!("module fragment: {e}")));
            }
        };
        let layout = match unsafe {
            d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)
        } {
            Ok(l) => l,
            Err(e) => {
                // SAFETY: kedua module baru dibuat, tidak sedang dipakai.
                unsafe {
                    d.destroy_shader_module(vert_module, None);
                    d.destroy_shader_module(frag_module, None);
                }
                return Err(GpuError::Context(format!("gagal membuat pipeline layout: {e}")));
            }
        };

        let stages = [
            vk::PipelineShaderStageCreateInfo {
                stage: vk::ShaderStageFlags::VERTEX,
                module: vert_module,
                p_name: c"main".as_ptr(),
                ..Default::default()
            },
            vk::PipelineShaderStageCreateInfo {
                stage: vk::ShaderStageFlags::FRAGMENT,
                module: frag_module,
                p_name: c"main".as_ptr(),
                ..Default::default()
            },
        ];
        // Vertex input: satu binding stride 24 byte (vec2 pos + vec4 color).
        let binding = vk::VertexInputBindingDescription {
            binding: 0,
            stride: (2 + 4) * 4,
            input_rate: vk::VertexInputRate::VERTEX,
        };
        let attributes = [
            vk::VertexInputAttributeDescription {
                location: 0,
                binding: 0,
                format: vk::Format::R32G32_SFLOAT,
                offset: 0,
            },
            vk::VertexInputAttributeDescription {
                location: 1,
                binding: 0,
                format: vk::Format::R32G32B32A32_SFLOAT,
                offset: 8,
            },
        ];
        let vertex_input = vk::PipelineVertexInputStateCreateInfo {
            vertex_binding_description_count: 1,
            p_vertex_binding_descriptions: [binding].as_ptr(),
            vertex_attribute_description_count: 2,
            p_vertex_attribute_descriptions: attributes.as_ptr(),
            ..Default::default()
        };
        let input_assembly = vk::PipelineInputAssemblyStateCreateInfo {
            topology: vk::PrimitiveTopology::TRIANGLE_LIST,
            ..Default::default()
        };
        // Viewport/scissor dynamic — di-set per-draw di Fase 9.
        let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic_state = vk::PipelineDynamicStateCreateInfo {
            dynamic_state_count: dynamic_states.len() as u32,
            p_dynamic_states: dynamic_states.as_ptr(),
            ..Default::default()
        };
        let viewport_state = vk::PipelineViewportStateCreateInfo {
            viewport_count: 1,
            scissor_count: 1,
            ..Default::default()
        };
        let rasterization = vk::PipelineRasterizationStateCreateInfo {
            polygon_mode: vk::PolygonMode::FILL,
            cull_mode: vk::CullModeFlags::NONE,
            front_face: vk::FrontFace::COUNTER_CLOCKWISE,
            line_width: 1.0,
            ..Default::default()
        };
        let multisample = vk::PipelineMultisampleStateCreateInfo {
            rasterization_samples: vk::SampleCountFlags::TYPE_1,
            ..Default::default()
        };
        // Blend non-premultiplied: out.rgb = src.rgb*src.a + dst.rgb*(1-src.a),
        // out.a = src.a. Konsisten dengan konvensi straight alpha GpuFrame.
        let blend_attachment = vk::PipelineColorBlendAttachmentState {
            blend_enable: vk::TRUE,
            src_color_blend_factor: vk::BlendFactor::SRC_ALPHA,
            dst_color_blend_factor: vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
            color_blend_op: vk::BlendOp::ADD,
            src_alpha_blend_factor: vk::BlendFactor::ONE,
            dst_alpha_blend_factor: vk::BlendFactor::ZERO,
            alpha_blend_op: vk::BlendOp::ADD,
            color_write_mask: vk::ColorComponentFlags::RGBA,
        };
        let color_blend = vk::PipelineColorBlendStateCreateInfo {
            attachment_count: 1,
            p_attachments: [blend_attachment].as_ptr(),
            ..Default::default()
        };
        let pipeline_ci = vk::GraphicsPipelineCreateInfo {
            stage_count: stages.len() as u32,
            p_stages: stages.as_ptr(),
            p_vertex_input_state: &vertex_input,
            p_input_assembly_state: &input_assembly,
            p_viewport_state: &viewport_state,
            p_rasterization_state: &rasterization,
            p_multisample_state: &multisample,
            p_color_blend_state: &color_blend,
            p_dynamic_state: &dynamic_state,
            layout,
            render_pass: self.render_pass,
            subpass: 0,
            ..Default::default()
        };
        // SAFETY: semua struct referensi hidup selama pemanggilan.
        let pipelines = match unsafe {
            d.create_graphics_pipelines(vk::PipelineCache::null(), &[pipeline_ci], None)
        } {
            Ok(p) => p,
            Err((_, result)) => {
                // SAFETY: resource baru dibuat, tidak sedang dipakai GPU.
                unsafe {
                    d.destroy_pipeline_layout(layout, None);
                    d.destroy_shader_module(vert_module, None);
                    d.destroy_shader_module(frag_module, None);
                }
                return Err(GpuError::Context(format!(
                    "gagal membuat graphics pipeline: {result}"
                )));
            }
        };
        let pipeline = pipelines[0];
        // Shader module boleh di-destroy setelah pipeline dibuat.
        // SAFETY: kedua module tidak dipakai lagi oleh apa pun.
        unsafe {
            d.destroy_shader_module(vert_module, None);
            d.destroy_shader_module(frag_module, None);
        }
        self.pipeline_layout = layout;
        self.pipeline = pipeline;
        Ok(())
    }
}

/// Inisialisasi seluruh resource offscreen (dipanggil dari `new`).
///
/// # Safety
/// `r` harus berada dalam keadaan hasil `new` sebagian: instance/device
/// valid, field resource masih null.
pub(super) unsafe fn init_resources(r: &mut VulkanRenderer) -> Result<(), GpuError> {
    // SAFETY: setiap fn berikut mengelola cleanup parsialnya sendiri.
    unsafe {
        r.create_image_and_memory()?;
        r.create_readback_buffer()?;
        r.create_command_resources()?;
        r.create_render_pass()?;
        r.create_framebuffer()?;
        r.create_pipeline()?;
    }
    Ok(())
}
