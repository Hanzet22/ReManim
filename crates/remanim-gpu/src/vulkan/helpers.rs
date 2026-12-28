//! Helper murni bebas-Vulkan (kompilasi selalu; test deterministik jalan di
//! kedua konfigurasi feature). (Dipecah dari vulkan.rs — verbatim.)

use crate::backend::GpuError;

/// Magic number SPIR-V (`SpvMagicNumber`, spesifikasi SPIR-V 1.0).
pub const SPIRV_MAGIC: u32 = 0x0723_0203;

/// Panjang header SPIR-V dalam byte: magic, versi, generator, bound, schema.
const SPIRV_HEADER_LEN: usize = 20;

/// Mapping vendor_id PCI -> nama vendor.
/// 0x10DE NVIDIA, 0x8086 Intel, 0x1002 AMD, 0x5143 Qualcomm;
/// selain itu hex (`0x1234`).
pub fn vendor_id_str(vendor_id: u32) -> String {
    match vendor_id {
        0x10DE => "NVIDIA".into(),
        0x8086 => "Intel".into(),
        0x1002 => "AMD".into(),
        0x5143 => "Qualcomm".into(),
        _ => format!("{:#06X}", vendor_id),
    }
}

/// Versi Vulkan terkemas (VK_VERSION) -> "major.minor".
pub fn api_version_str(version: u32) -> String {
    format!("{}.{}", version >> 22, (version >> 12) & 0x3FF)
}

/// Versi Vulkan terkemas -> "major.minor.patch" (variant diabaikan).
pub fn version_full_str(version: u32) -> String {
    format!(
        "{}.{}.{}",
        version >> 22,
        (version >> 12) & 0x3FF,
        version & 0xFFF
    )
}

/// Driver NVIDIA dikemas 3 komponen: major 10 bit (mulai bit 22), minor 8 bit
/// (mulai bit 14), patch 8 bit (mulai bit 6) — mis. driver 566.36.0.
/// (Minor hanya 8 bit; bila dianggap 10 bit, bit-nya tumpang tindih dengan
/// major dan hasil dekode salah.)
pub fn nvidia_driver_str(version: u32) -> String {
    format!(
        "{}.{}.{}",
        (version >> 22) & 0x3FF,
        (version >> 14) & 0xFF,
        (version >> 6) & 0xFF
    )
}

/// Loader SPIR-V: validasi panjang & magic number, lalu dekode ke kata u32.
///
/// Endianness dideteksi dari magic number sesuai spesifikasi SPIR-V:
/// modul little-endian diawali `0x07230203`, modul big-endian diawali
/// `0x03022307` (byte-swapped). Kesalahan apa pun -> [`GpuError::Shader`].
pub fn load_spirv(bytes: &[u8]) -> Result<Vec<u32>, GpuError> {
    if bytes.len() % 4 != 0 {
        return Err(GpuError::Shader(format!(
            "panjang SPIR-V bukan kelipatan 4 byte: {}",
            bytes.len()
        )));
    }
    if bytes.len() < SPIRV_HEADER_LEN {
        return Err(GpuError::Shader(format!(
            "SPIR-V terlalu pendek untuk header 5 kata (dapat {} byte)",
            bytes.len()
        )));
    }
    let first = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let big_endian = if first == SPIRV_MAGIC {
        false
    } else if first == SPIRV_MAGIC.swap_bytes() {
        true
    } else {
        return Err(GpuError::Shader(format!(
            "magic number SPIR-V tidak valid: 0x{first:08X} (harap 0x{SPIRV_MAGIC:08X})"
        )));
    };
    let mut words = Vec::with_capacity(bytes.len() / 4);
    for chunk in bytes.chunks_exact(4) {
        let arr = [chunk[0], chunk[1], chunk[2], chunk[3]];
        words.push(if big_endian {
            u32::from_be_bytes(arr)
        } else {
            u32::from_le_bytes(arr)
        });
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::GpuError;

    /// Test non-GPU deterministik: loader SPIR-V menolak input buruk dan
    /// menerima header valid (LE dan BE) — jalan di mesin tanpa Vulkan.
    #[test]
    fn load_spirv_validates_header() {
        // Bukan kelipatan 4 -> error path.
        let odd = vec![0x07u8, 0x23, 0x02];
        assert!(matches!(load_spirv(&odd), Err(GpuError::Shader(_))));

        // Terlalu pendek untuk header 5 kata.
        let short = SPIRV_MAGIC.to_le_bytes().to_vec();
        assert!(matches!(load_spirv(&short), Err(GpuError::Shader(_))));

        // Magic salah.
        let bad_magic = vec![0u8; 40];
        assert!(matches!(load_spirv(&bad_magic), Err(GpuError::Shader(_))));

        // Valid LE: header 5 kata + satu instruksi OpCapability Shader.
        let words: Vec<u32> = vec![
            SPIRV_MAGIC,
            0x0001_0000, // versi SPIR-V 1.0
            0,           // generator
            8,           // bound
            0,           // schema
            (2 << 16) | 17,
            1,
        ];
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        assert_eq!(load_spirv(&bytes).expect("LE harus lolos"), words);

        // Valid BE (endianness tertukar) — kata hasil dekode tetap sama.
        let bytes_be: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();
        assert_eq!(load_spirv(&bytes_be).expect("BE harus lolos"), words);
    }

    /// Test non-GPU deterministik: mapping vendor_id PCI.
    #[test]
    fn vendor_id_mapping() {
        assert_eq!(vendor_id_str(0x10DE), "NVIDIA");
        assert_eq!(vendor_id_str(0x8086), "Intel");
        assert_eq!(vendor_id_str(0x1002), "AMD");
        assert_eq!(vendor_id_str(0x5143), "Qualcomm");
        assert_eq!(vendor_id_str(0x1A2B), "0x1A2B");
        assert_eq!(vendor_id_str(0x000F), "0x000F");
    }

    /// Pengemasan versi Vulkan & driver NVIDIA.
    #[test]
    fn version_encoding() {
        let v = (1 << 22) | (3 << 12) | 42;
        assert_eq!(api_version_str(v), "1.3");
        assert_eq!(version_full_str(v), "1.3.42");
        // NVIDIA packed: major 566 (10 bit), minor 36 (8 bit), patch 2 (8 bit).
        // Roundtrip: encode seperti driver NVIDIA lalu dekode balik.
        let drv = (566 << 22) | (36 << 14) | (2 << 6);
        assert_eq!(nvidia_driver_str(drv), "566.36.2");
    }
}
