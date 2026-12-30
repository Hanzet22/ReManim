//! Palet warna Manim — padanan `manim.utils.color.manim_colors` (CE).
//!
//! Nilai hex diambil 1:1 dari sumber ManimCE (mis. BLUE_C = `#58C4DD`).
//! Warna tersimpan sebagai [`Rgba`] (komponen 0.0..1.0). Penamaan
//! mengikuti Manim: warna ber-suffix `_C` punya alias tanpa huruf di
//! Manim (mis. `GREEN == GREEN_C`, `ORANGE == ORANGE` langsung).
//!
//! Catatan: Manim tidak memiliki varian `MAROON_X`; konstanta ini
//! disediakan sesuai kebutuhan proyek dengan nilai `MAROON_C`
//! (`#C55F73`, juga alias `MAROON` di Manim).

use crate::mobject::Rgba;

/// Helper const: u32 0xRRGGBB -> Rgba (alpha 1.0).
const fn from_hex_u32(hex: u32) -> Rgba {
    Rgba {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a: 1.0,
    }
}

// --- Blue -----------------------------------------------------------------

/// `#58C4DD` — biru standar Manim (`BLUE == BLUE_C`).
pub const BLUE_C: Rgba = from_hex_u32(0x58C4DD);
/// `#29ABCA` — biru agak gelap.
pub const BLUE_D: Rgba = from_hex_u32(0x29ABCA);
/// `#236B8E` — biru gelap.
pub const BLUE_E: Rgba = from_hex_u32(0x236B8E);

// --- Teal / Green / Red / Yellow ------------------------------------------

/// `#5CD0B3` — teal standar Manim (`TEAL == TEAL_C`).
pub const TEAL_C: Rgba = from_hex_u32(0x5CD0B3);
/// `#83C167` — hijau standar Manim (`GREEN == GREEN_C`).
pub const GREEN_C: Rgba = from_hex_u32(0x83C167);
/// `#FC6255` — merah standar Manim (`RED == RED_C`).
pub const RED_C: Rgba = from_hex_u32(0xFC6255);
/// `#F7D96F` — kuning versi palet Manim (`YELLOW == YELLOW_C`).
pub const YELLOW_C: Rgba = from_hex_u32(0xF7D96F);

// --- Netral & dasar --------------------------------------------------------

/// `#FFFFFF` — putih.
pub const WHITE: Rgba = from_hex_u32(0xFFFFFF);
/// `#000000` — hitam.
pub const BLACK: Rgba = from_hex_u32(0x000000);
/// `#888888` — abu-abu sedang (`GREY == GREY_C`).
pub const GREY_C: Rgba = from_hex_u32(0x888888);

// --- Aksen -----------------------------------------------------------------

/// `#FF862F` — oranye.
pub const ORANGE: Rgba = from_hex_u32(0xFF862F);
/// `#9A72AC` — ungu standar Manim (`PURPLE == PURPLE_C`).
pub const PURPLE: Rgba = from_hex_u32(0x9A72AC);
/// `#D147BD` — pink.
pub const PINK: Rgba = from_hex_u32(0xD147BD);
/// `#C55F73` — marun (nilai `MAROON_C`/`MAROON` di Manim; Manim tidak
/// punya varian `X`, konstanta ini untuk kebutuhan proyek).
pub const MAROON_X: Rgba = from_hex_u32(0xC55F73);

// ---------------------------------------------------------------------------
// Utilitas warna
// ---------------------------------------------------------------------------

/// Padanan `interpolate_color(a, b, alpha)` Manim: lerp linier per
/// komponen RGBA. `alpha` tidak di-clamp (alpha > 1 = ekstrapolasi,
/// konsisten dengan [`Rgba::lerp`] dan `interpolate` Manim).
pub fn interpolate_color(a: Rgba, b: Rgba, alpha: f32) -> Rgba {
    a.lerp(b, alpha)
}

/// Konversi [`Rgba`] ke hex string `#RRGGBB` (alpha diabaikan; padanan
/// `ManimColor.to_hex()` Manim). Komponen dibulatkan ke 0..255.
pub fn rgb_to_hex(c: Rgba) -> String {
    let byte = |v: f32| -> u32 { (v * 255.0).round().clamp(0.0, 255.0) as u32 };
    format!("#{:02X}{:02X}{:02X}", byte(c.r), byte(c.g), byte(c.b))
}

/// Parse hex string menjadi [`Rgba`]. Format diterima: `#RRGGBB`,
/// `RRGGBB`, `#RRGGBBAA`, `RRGGBBAA` (case-insensitive). Mengembalikan
/// `None` kalau format tidak valid (panjang salah / karakter bukan hex).
pub fn hex_to_rgb(hex: &str) -> Option<Rgba> {
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    match hex.len() {
        6 => {
            let v = u32::from_str_radix(hex, 16).ok()?;
            Some(Rgba {
                r: ((v >> 16) & 0xFF) as f32 / 255.0,
                g: ((v >> 8) & 0xFF) as f32 / 255.0,
                b: (v & 0xFF) as f32 / 255.0,
                a: 1.0,
            })
        }
        8 => {
            let v = u32::from_str_radix(hex, 16).ok()?;
            Some(Rgba {
                r: ((v >> 24) & 0xFF) as f32 / 255.0,
                g: ((v >> 16) & 0xFF) as f32 / 255.0,
                b: ((v >> 8) & 0xFF) as f32 / 255.0,
                a: (v & 0xFF) as f32 / 255.0,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    /// (nama, konstanta, hex sumber ManimCE) — nilai diambil dari
    /// `manim/utils/color/manim_colors.py`.
    const PALETTE: &[(&str, Rgba, &str)] = &[
        ("BLUE_C", BLUE_C, "#58C4DD"),
        ("BLUE_D", BLUE_D, "#29ABCA"),
        ("BLUE_E", BLUE_E, "#236B8E"),
        ("TEAL_C", TEAL_C, "#5CD0B3"),
        ("GREEN_C", GREEN_C, "#83C167"),
        ("RED_C", RED_C, "#FC6255"),
        ("YELLOW_C", YELLOW_C, "#F7D96F"),
        ("WHITE", WHITE, "#FFFFFF"),
        ("BLACK", BLACK, "#000000"),
        ("GREY_C", GREY_C, "#888888"),
        ("ORANGE", ORANGE, "#FF862F"),
        ("PURPLE", PURPLE, "#9A72AC"),
        ("PINK", PINK, "#D147BD"),
        ("MAROON_X", MAROON_X, "#C55F73"),
    ];

    #[test]
    fn palette_matches_manim_hex() {
        for (name, color, hex) in PALETTE {
            assert_eq!(&rgb_to_hex(*color), hex, "warna {} salah", name);
        }
    }

    #[test]
    fn blue_c_components() {
        // #58C4DD = (88, 196, 221)
        assert!(approx(BLUE_C.r, 88.0 / 255.0));
        assert!(approx(BLUE_C.g, 196.0 / 255.0));
        assert!(approx(BLUE_C.b, 221.0 / 255.0));
        assert!(approx(BLUE_C.a, 1.0));
    }

    #[test]
    fn hex_roundtrip() {
        for (_name, color, _hex) in PALETTE {
            let back = hex_to_rgb(&rgb_to_hex(*color)).unwrap();
            assert!(approx(back.r, color.r) && approx(back.g, color.g) && approx(back.b, color.b));
            assert!(approx(back.a, 1.0));
        }
    }

    #[test]
    fn hex_to_rgb_accepts_variants() {
        let full = hex_to_rgb("#58C4DD").unwrap();
        let bare = hex_to_rgb("58C4DD").unwrap();
        let lower = hex_to_rgb("#58c4dd").unwrap();
        assert!(approx(full.r, bare.r) && approx(full.g, bare.g) && approx(full.b, bare.b));
        assert!(approx(lower.b, full.b));
        // 8 digit: alpha ikut
        let alpha = hex_to_rgb("#58C4DD80").unwrap();
        assert!(approx(alpha.a, 0x80 as f32 / 255.0));
        assert!(approx(alpha.r, full.r));
    }

    #[test]
    fn hex_to_rgb_rejects_invalid() {
        assert!(hex_to_rgb("").is_none());
        assert!(hex_to_rgb("#12345").is_none());
        assert!(hex_to_rgb("#12345G").is_none());
        assert!(hex_to_rgb("zzzzzz").is_none());
    }

    #[test]
    fn interpolate_color_endpoints_and_mid() {
        let a = BLUE_C;
        let b = YELLOW_C;
        let at0 = interpolate_color(a, b, 0.0);
        let at1 = interpolate_color(a, b, 1.0);
        let mid = interpolate_color(a, b, 0.5);
        assert!(approx(at0.r, a.r) && approx(at0.b, a.b));
        assert!(approx(at1.g, b.g));
        assert!(approx(mid.r, (a.r + b.r) / 2.0));
        // alpha > 1: ekstrapolasi (tidak di-clamp, padanan Manim)
        let over = interpolate_color(WHITE, BLACK, 2.0);
        assert!(approx(over.r, -1.0));
    }

    #[test]
    fn interpolate_color_grayscale() {
        let q = interpolate_color(WHITE, BLACK, 0.25);
        assert!(approx(q.r, 0.75) && approx(q.g, 0.75) && approx(q.b, 0.75));
        assert!(approx(q.a, 1.0));
    }
}
