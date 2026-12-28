//! Test backend Vulkan — skip pattern tanpa ICD. (Dipecah dari vulkan.rs.)

use super::renderer::VulkanRenderer;
use super::spirv::{spirv_bytes, FRAG_SPIRV, VERT_SPIRV};
use crate::backend::{GpuError, GpuFrameRenderer};
use crate::vulkan::helpers::{load_spirv, SPIRV_MAGIC};

/// Test GPU dengan pola skip: bila Vulkan tidak tersedia (loader/ICD
/// absen) cukup eprintln, JANGAN panic — CI tanpa GPU harus hijau.
#[test]
fn probe_or_skip() {
    let info = match VulkanRenderer::probe() {
        Ok(info) => info,
        Err(GpuError::Unavailable(_, why)) => {
            eprintln!("SKIP test Vulkan: backend tidak tersedia ({why})");
            return;
        }
        Err(e) => panic!("probe Vulkan gagal dengan error tak terduga: {e}"),
    };
    eprintln!("Vulkan terdeteksi: {}", info.summary());

    let mut renderer =
        VulkanRenderer::new(16, 16).expect("probe sukses tapi new() gagal");
    let frame = renderer.clear_test(0.1, 0.3, 0.9).expect("clear_test gagal");
    frame.validate().expect("frame tidak valid");
    assert_eq!((frame.width, frame.height), (16, 16));

    // Toleransi ±3/255 menutup perbedaan pembulatan unorm8 antar
    // implementasi (round vs truncate).
    let near = |actual: u8, want: f32| {
        (actual as i32 - (want * 255.0).round() as i32).abs() <= 3
    };
    let (w, h) = (frame.width as usize, frame.height as usize);
    let mid = ((h / 2) * w + (w / 2)) * 4;
    assert!(near(frame.rgba[mid], 0.1), "R tengah = {}", frame.rgba[mid]);
    assert!(near(frame.rgba[mid + 1], 0.3), "G tengah = {}", frame.rgba[mid + 1]);
    assert!(near(frame.rgba[mid + 2], 0.9), "B tengah = {}", frame.rgba[mid + 2]);
    assert_eq!(frame.rgba[mid + 3], 255, "alpha harus penuh");

    // Baris atas = baris bawah (clear seragam) — hanya sanity jumlah.
    let last_row = ((h - 1) * w + (w / 2)) * 4;
    assert_eq!(frame.rgba[last_row], frame.rgba[mid]);

    drop(renderer); // disposal penuh tanpa panic
}

/// SPIR-V embedded harus lolos loader (magic + kelipatan 4).
#[test]
fn embedded_spirv_valid() {
    let vert = load_spirv(&spirv_bytes(VERT_SPIRV)).expect("SPIR-V vertex valid");
    let frag = load_spirv(&spirv_bytes(FRAG_SPIRV)).expect("SPIR-V fragment valid");
    assert_eq!(vert[0], SPIRV_MAGIC);
    assert_eq!(frag[0], SPIRV_MAGIC);
}
