//! Preset kualitas render ala ManimCE.
//!
//! Padanan flag CLI ManimCE: `-ql` (low), `-qm` (medium), `-qh` (high),
//! `-qk` (4K). Dipakai bersama [`FrameSize`](crate::raster::FrameSize)
//! untuk menentukan resolusi dan FPS render, misalnya oleh
//! [`PhotoRenderer`](crate::photo::PhotoRenderer) atau CLI.

use crate::raster::FrameSize;

/// Preset kualitas render, padanan `-ql`/`-qm`/`-qh`/`-qk` ManimCE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityPreset {
    /// 854x480 @ 15fps (ManimCE `-ql`).
    Low,
    /// 1280x720 @ 30fps (ManimCE `-qm`).
    Medium,
    /// 1920x1080 @ 60fps (ManimCE `-qh`, default).
    High,
    /// 3840x2160 @ 60fps (ManimCE `-qk`, 4K UHD).
    Ultra,
}

impl Default for QualityPreset {
    fn default() -> Self {
        // Default ManimCE adalah -qh.
        Self::High
    }
}

impl QualityPreset {
    /// Resolusi frame sesuai preset.
    pub fn frame_size(self) -> FrameSize {
        match self {
            Self::Low => FrameSize {
                width: 854,
                height: 480,
            },
            Self::Medium => FrameSize {
                width: 1280,
                height: 720,
            },
            Self::High => FrameSize {
                width: 1920,
                height: 1080,
            },
            Self::Ultra => FrameSize {
                width: 3840,
                height: 2160,
            },
        }
    }

    /// FPS render sesuai preset.
    pub fn fps(self) -> u32 {
        match self {
            Self::Low => 15,
            Self::Medium => 30,
            Self::High | Self::Ultra => 60,
        }
    }

    /// Nama preset (dipakai juga sebagai nilai CLI).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
        }
    }

    /// Parse dari string CLI: "low|medium|high|ultra" atau alias flag
    /// ManimCE "ql|qm|qh|qk" (tidak peka huruf besar/kecil, spasi di
    /// sekeliling diabaikan). Nilai tak dikenal -> `None`.
    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "low" | "ql" => Some(Self::Low),
            "medium" | "qm" => Some(Self::Medium),
            "high" | "qh" => Some(Self::High),
            "ultra" | "qk" => Some(Self::Ultra),
            _ => None,
        }
    }
}

impl std::str::FromStr for QualityPreset {
    type Err = String;

    /// Versi `Result` dari [`QualityPreset::from_str`] (untuk `"...".parse()`).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        QualityPreset::from_str(s).ok_or_else(|| {
            format!(
                "preset kualitas tidak dikenal: '{s}' (pilih low|medium|high|ultra atau ql|qm|qh|qk)"
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_mapping_lengkap() {
        assert_eq!(
            QualityPreset::Low.frame_size(),
            FrameSize {
                width: 854,
                height: 480
            }
        );
        assert_eq!(QualityPreset::Low.fps(), 15);
        assert_eq!(
            QualityPreset::Medium.frame_size(),
            FrameSize {
                width: 1280,
                height: 720
            }
        );
        assert_eq!(QualityPreset::Medium.fps(), 30);
        assert_eq!(QualityPreset::High.frame_size(), FrameSize::hd());
        assert_eq!(QualityPreset::High.fps(), 60);
        assert_eq!(QualityPreset::Ultra.frame_size(), FrameSize::uhd());
        assert_eq!(QualityPreset::Ultra.fps(), 60);
    }

    #[test]
    fn from_str_valid_dan_alias() {
        assert_eq!(QualityPreset::from_str("low"), Some(QualityPreset::Low));
        assert_eq!(QualityPreset::from_str("medium"), Some(QualityPreset::Medium));
        assert_eq!(QualityPreset::from_str("high"), Some(QualityPreset::High));
        assert_eq!(QualityPreset::from_str("ultra"), Some(QualityPreset::Ultra));
        // Alias flag CLI ManimCE.
        assert_eq!(QualityPreset::from_str("ql"), Some(QualityPreset::Low));
        assert_eq!(QualityPreset::from_str("qm"), Some(QualityPreset::Medium));
        assert_eq!(QualityPreset::from_str("qh"), Some(QualityPreset::High));
        assert_eq!(QualityPreset::from_str("qk"), Some(QualityPreset::Ultra));
        // Tidak peka huruf besar/kecil, spasi diabaikan.
        assert_eq!(QualityPreset::from_str(" HIGH "), Some(QualityPreset::High));
        assert_eq!(QualityPreset::from_str("QK"), Some(QualityPreset::Ultra));
        // Trait FromStr (untuk "...".parse()).
        assert!("ultra".parse::<QualityPreset>().is_ok());
        assert_eq!(
            "qm".parse::<QualityPreset>(),
            Ok(QualityPreset::Medium)
        );
    }

    #[test]
    fn from_str_invalid_none_dan_err() {
        assert_eq!(QualityPreset::from_str(""), None);
        assert_eq!(QualityPreset::from_str("4k"), None);
        assert_eq!(QualityPreset::from_str("super"), None);
        let err = "xxx".parse::<QualityPreset>().unwrap_err();
        assert!(err.contains("xxx"), "pesan error sebut nilai asal: {err}");
    }

    #[test]
    fn default_adalah_high() {
        assert_eq!(QualityPreset::default(), QualityPreset::High);
        assert_eq!(QualityPreset::High.as_str(), "high");
    }
}
