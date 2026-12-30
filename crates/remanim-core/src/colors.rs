//! Palet warna Manim — padanan `manim.utils.color.manim_colors` (CE).
//!
//! Nilai hex diambil 1:1 dari sumber ManimCE (mis. BLUE_C = `#58C4DD`).
//! Warna tersimpan sebagai [`Rgba`] (komponen 0.0..1.0). Penamaan
//! mengikuti Manim: warna ber-suffix `_C` punya alias tanpa huruf di
//! Manim (mis. `GREEN == GREEN_C`, `ORANGE == ORANGE` langsung).
//! Konstanta `MAROON_X` adalah nama lama proyek ini untuk `MAROON_C`.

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

/// `#C7E9F1` — biru paling terang.
pub const BLUE_A: Rgba = from_hex_u32(0xC7E9F1);
/// `#9CDCEB` — biru terang.
pub const BLUE_B: Rgba = from_hex_u32(0x9CDCEB);
/// `#58C4DD` — biru standar Manim (`BLUE == BLUE_C`).
pub const BLUE_C: Rgba = from_hex_u32(0x58C4DD);
/// `#29ABCA` — biru agak gelap.
pub const BLUE_D: Rgba = from_hex_u32(0x29ABCA);
/// `#236B8E` — biru gelap.
pub const BLUE_E: Rgba = from_hex_u32(0x236B8E);
/// Alias `BLUE_C` (padanan `BLUE` Manim).
pub const BLUE: Rgba = BLUE_C;
/// Alias `BLUE_E` (padanan `DARK_BLUE` Manim).
pub const DARK_BLUE: Rgba = BLUE_E;

// --- Teal -------------------------------------------------------------------

/// `#ACEAD7` — teal paling terang.
pub const TEAL_A: Rgba = from_hex_u32(0xACEAD7);
/// `#76DDC0` — teal terang.
pub const TEAL_B: Rgba = from_hex_u32(0x76DDC0);
/// `#5CD0B3` — teal standar Manim (`TEAL == TEAL_C`).
pub const TEAL_C: Rgba = from_hex_u32(0x5CD0B3);
/// `#55C1A7` — teal agak gelap.
pub const TEAL_D: Rgba = from_hex_u32(0x55C1A7);
/// `#49A88F` — teal gelap.
pub const TEAL_E: Rgba = from_hex_u32(0x49A88F);
/// Alias `TEAL_C` (padanan `TEAL` Manim).
pub const TEAL: Rgba = TEAL_C;

// --- Green ------------------------------------------------------------------

/// `#C9E2AE` — hijau paling terang.
pub const GREEN_A: Rgba = from_hex_u32(0xC9E2AE);
/// `#A6CF8C` — hijau terang.
pub const GREEN_B: Rgba = from_hex_u32(0xA6CF8C);
/// `#83C167` — hijau standar Manim (`GREEN == GREEN_C`).
pub const GREEN_C: Rgba = from_hex_u32(0x83C167);
/// `#77B05D` — hijau agak gelap.
pub const GREEN_D: Rgba = from_hex_u32(0x77B05D);
/// `#699C52` — hijau gelap.
pub const GREEN_E: Rgba = from_hex_u32(0x699C52);
/// Alias `GREEN_C` (padanan `GREEN` Manim).
pub const GREEN: Rgba = GREEN_C;

// --- Yellow -----------------------------------------------------------------

/// `#FFF1B6` — kuning paling terang.
pub const YELLOW_A: Rgba = from_hex_u32(0xFFF1B6);
/// `#FFEA94` — kuning terang.
pub const YELLOW_B: Rgba = from_hex_u32(0xFFEA94);
/// `#F7D96F` — kuning standar Manim (`YELLOW == YELLOW_C`).
pub const YELLOW_C: Rgba = from_hex_u32(0xF7D96F);
/// `#F4D345` — kuning agak gelap.
pub const YELLOW_D: Rgba = from_hex_u32(0xF4D345);
/// `#E8C11C` — kuning gelap.
pub const YELLOW_E: Rgba = from_hex_u32(0xE8C11C);
/// Alias `YELLOW_C` (padanan `YELLOW` Manim).
pub const YELLOW: Rgba = YELLOW_C;

// --- Gold -------------------------------------------------------------------

/// `#F7C797` — gold paling terang.
pub const GOLD_A: Rgba = from_hex_u32(0xF7C797);
/// `#F9B775` — gold terang.
pub const GOLD_B: Rgba = from_hex_u32(0xF9B775);
/// `#F0AC5F` — gold standar Manim (`GOLD == GOLD_C`).
pub const GOLD_C: Rgba = from_hex_u32(0xF0AC5F);
/// `#E1A158` — gold agak gelap.
pub const GOLD_D: Rgba = from_hex_u32(0xE1A158);
/// `#C78D46` — gold gelap.
pub const GOLD_E: Rgba = from_hex_u32(0xC78D46);
/// Alias `GOLD_C` (padanan `GOLD` Manim).
pub const GOLD: Rgba = GOLD_C;

// --- Red --------------------------------------------------------------------

/// `#F7A1A3` — merah paling terang.
pub const RED_A: Rgba = from_hex_u32(0xF7A1A3);
/// `#FF8080` — merah terang.
pub const RED_B: Rgba = from_hex_u32(0xFF8080);
/// `#FC6255` — merah standar Manim (`RED == RED_C`).
pub const RED_C: Rgba = from_hex_u32(0xFC6255);
/// `#E65A4C` — merah agak gelap.
pub const RED_D: Rgba = from_hex_u32(0xE65A4C);
/// `#CF5044` — merah gelap.
pub const RED_E: Rgba = from_hex_u32(0xCF5044);
/// Alias `RED_C` (padanan `RED` Manim).
pub const RED: Rgba = RED_C;

// --- Maroon -----------------------------------------------------------------

/// `#ECABC1` — marun paling terang.
pub const MAROON_A: Rgba = from_hex_u32(0xECABC1);
/// `#EC92AB` — marun terang.
pub const MAROON_B: Rgba = from_hex_u32(0xEC92AB);
/// `#C55F73` — marun standar Manim (`MAROON == MAROON_C`).
pub const MAROON_C: Rgba = from_hex_u32(0xC55F73);
/// `#A24D61` — marun agak gelap.
pub const MAROON_D: Rgba = from_hex_u32(0xA24D61);
/// `#94424F` — marun gelap.
pub const MAROON_E: Rgba = from_hex_u32(0x94424F);
/// Alias `MAROON_C` (padanan `MAROON` Manim).
pub const MAROON: Rgba = MAROON_C;

// --- Purple -----------------------------------------------------------------

/// `#CAA3E8` — ungu paling terang.
pub const PURPLE_A: Rgba = from_hex_u32(0xCAA3E8);
/// `#B189C6` — ungu terang.
pub const PURPLE_B: Rgba = from_hex_u32(0xB189C6);
/// `#9A72AC` — ungu standar Manim (`PURPLE == PURPLE_C`).
pub const PURPLE_C: Rgba = from_hex_u32(0x9A72AC);
/// `#715582` — ungu agak gelap.
pub const PURPLE_D: Rgba = from_hex_u32(0x715582);
/// `#644172` — ungu gelap.
pub const PURPLE_E: Rgba = from_hex_u32(0x644172);
/// Alias `PURPLE_C` (padanan `PURPLE` Manim).
pub const PURPLE: Rgba = PURPLE_C;

// --- Netral & dasar --------------------------------------------------------

/// `#FFFFFF` — putih.
pub const WHITE: Rgba = from_hex_u32(0xFFFFFF);
/// `#000000` — hitam.
pub const BLACK: Rgba = from_hex_u32(0x000000);

/// `#DDDDDD` — abu-abu paling terang.
pub const GRAY_A: Rgba = from_hex_u32(0xDDDDDD);
/// `#BBBBBB` — abu-abu terang.
pub const GRAY_B: Rgba = from_hex_u32(0xBBBBBB);
/// `#888888` — abu-abu sedang (`GREY == GREY_C`).
pub const GREY_C: Rgba = from_hex_u32(0x888888);
/// `#444444` — abu-abu agak gelap.
pub const GRAY_D: Rgba = from_hex_u32(0x444444);
/// `#222222` — abu-abu gelap.
pub const GRAY_E: Rgba = from_hex_u32(0x222222);
/// Alias `GRAY_A` (padanan `GREY_A` Manim).
pub const GREY_A: Rgba = GRAY_A;
/// Alias `GRAY_B` (padanan `GREY_B` Manim).
pub const GREY_B: Rgba = GRAY_B;
/// Alias `GRAY_C` (padanan `GRAY_C` Manim).
pub const GRAY_C: Rgba = GREY_C;
/// Alias `GRAY_D` (padanan `GREY_D` Manim).
pub const GREY_D: Rgba = GRAY_D;
/// Alias `GRAY_E` (padanan `GREY_E` Manim).
pub const GREY_E: Rgba = GRAY_E;
/// Alias `GRAY_C` (padanan `GRAY` Manim).
pub const GRAY: Rgba = GREY_C;
/// Alias `GREY_C` (padanan `GREY` Manim).
pub const GREY: Rgba = GREY_C;
/// Alias `GRAY_A` (padanan `LIGHTER_GRAY` Manim).
pub const LIGHTER_GRAY: Rgba = GRAY_A;
/// Alias `GRAY_A` (padanan `LIGHTER_GREY` Manim).
pub const LIGHTER_GREY: Rgba = GRAY_A;
/// Alias `GRAY_B` (padanan `LIGHT_GRAY` Manim).
pub const LIGHT_GRAY: Rgba = GRAY_B;
/// Alias `GRAY_B` (padanan `LIGHT_GREY` Manim).
pub const LIGHT_GREY: Rgba = GRAY_B;
/// Alias `GRAY_D` (padanan `DARK_GRAY` Manim).
pub const DARK_GRAY: Rgba = GRAY_D;
/// Alias `GRAY_D` (padanan `DARK_GREY` Manim).
pub const DARK_GREY: Rgba = GRAY_D;
/// Alias `GRAY_E` (padanan `DARKER_GRAY` Manim).
pub const DARKER_GRAY: Rgba = GRAY_E;
/// Alias `GRAY_E` (padanan `DARKER_GREY` Manim).
pub const DARKER_GREY: Rgba = GRAY_E;
/// `#736357` — cokelat keabu-abuan (padanan `GRAY_BROWN` Manim).
pub const GRAY_BROWN: Rgba = from_hex_u32(0x736357);
/// Alias `GRAY_BROWN` (padanan `GREY_BROWN` Manim).
pub const GREY_BROWN: Rgba = GRAY_BROWN;

// --- Warna murni (padanan `PURE_*` Manim) -----------------------------------

/// `#FF0000` — merah murni.
pub const PURE_RED: Rgba = from_hex_u32(0xFF0000);
/// `#00FF00` — hijau murni.
pub const PURE_GREEN: Rgba = from_hex_u32(0x00FF00);
/// `#0000FF` — biru murni.
pub const PURE_BLUE: Rgba = from_hex_u32(0x0000FF);
/// `#00FFFF` — cyan murni.
pub const PURE_CYAN: Rgba = from_hex_u32(0x00FFFF);
/// `#FF00FF` — magenta murni.
pub const PURE_MAGENTA: Rgba = from_hex_u32(0xFF00FF);
/// `#FFFF00` — kuning murni.
pub const PURE_YELLOW: Rgba = from_hex_u32(0xFFFF00);

// --- Aksen -----------------------------------------------------------------

/// `#FF862F` — oranye.
pub const ORANGE: Rgba = from_hex_u32(0xFF862F);
/// `#D147BD` — pink.
pub const PINK: Rgba = from_hex_u32(0xD147BD);
/// `#DC75CD` — pink terang (padanan `LIGHT_PINK` Manim).
pub const LIGHT_PINK: Rgba = from_hex_u32(0xDC75CD);
/// `#CD853F` — cokelat terang (padanan `LIGHT_BROWN` Manim).
pub const LIGHT_BROWN: Rgba = from_hex_u32(0xCD853F);
/// `#8B4513` — cokelat gelap (padanan `DARK_BROWN` Manim).
pub const DARK_BROWN: Rgba = from_hex_u32(0x8B4513);
/// `#C55F73` — marun (nilai `MAROON_C`/`MAROON` di Manim; disediakan
/// untuk kompatibilitas dengan nama lama proyek ini).
pub const MAROON_X: Rgba = MAROON_C;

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

/// Interpolasi linier antar beberapa warna "stop" (padanan
/// `color_gradient` Manim): menghasilkan `n` warna dengan stop
/// `colors` tersebar merata pada alpha 0..1, tiap segmen diinterpolasi
/// linier per komponen RGB. `n == 0` atau `colors` kosong -> kosong;
/// satu warna -> diulang `n` kali; `n == 1` -> warna pertama.
pub fn color_gradient(colors: &[Rgba], n: usize) -> Vec<Rgba> {
    if n == 0 || colors.is_empty() {
        return Vec::new();
    }
    if colors.len() == 1 {
        return vec![colors[0]; n];
    }
    let m = colors.len();
    (0..n)
        .map(|i| {
            let alpha = if n == 1 {
                0.0
            } else {
                i as f32 / (n - 1) as f32
            };
            // posisi kontinu di ruang stop: 0 .. m-1
            let pos = alpha * (m - 1) as f32;
            let seg = (pos as usize).min(m - 2);
            let t = pos - seg as f32;
            interpolate_color(colors[seg], colors[seg + 1], t)
        })
        .collect()
}

/// Peta warna Manim: `(nama konstanta, warna)` — padanan kamus warna
/// di `manim.utils.color` (nama persis seperti namespace Python,
/// termasuk alias `GREY`/`GRAY`, `LIGHT_*`, `DARK_*`, dan `PURE_*`).
pub const MANIM_COLORS: &[(&str, Rgba)] = &[
    ("WHITE", WHITE),
    ("BLACK", BLACK),
    ("GRAY_A", GRAY_A),
    ("GRAY_B", GRAY_B),
    ("GRAY_C", GRAY_C),
    ("GRAY_D", GRAY_D),
    ("GRAY_E", GRAY_E),
    ("GREY_A", GREY_A),
    ("GREY_B", GREY_B),
    ("GREY_C", GREY_C),
    ("GREY_D", GREY_D),
    ("GREY_E", GREY_E),
    ("LIGHTER_GRAY", LIGHTER_GRAY),
    ("LIGHTER_GREY", LIGHTER_GREY),
    ("LIGHT_GRAY", LIGHT_GRAY),
    ("LIGHT_GREY", LIGHT_GREY),
    ("GRAY", GRAY),
    ("GREY", GREY),
    ("DARK_GRAY", DARK_GRAY),
    ("DARK_GREY", DARK_GREY),
    ("DARKER_GRAY", DARKER_GRAY),
    ("DARKER_GREY", DARKER_GREY),
    ("GRAY_BROWN", GRAY_BROWN),
    ("GREY_BROWN", GREY_BROWN),
    ("PURE_RED", PURE_RED),
    ("PURE_GREEN", PURE_GREEN),
    ("PURE_BLUE", PURE_BLUE),
    ("PURE_CYAN", PURE_CYAN),
    ("PURE_MAGENTA", PURE_MAGENTA),
    ("PURE_YELLOW", PURE_YELLOW),
    ("BLUE_A", BLUE_A),
    ("BLUE_B", BLUE_B),
    ("BLUE_C", BLUE_C),
    ("BLUE_D", BLUE_D),
    ("BLUE_E", BLUE_E),
    ("BLUE", BLUE),
    ("DARK_BLUE", DARK_BLUE),
    ("TEAL_A", TEAL_A),
    ("TEAL_B", TEAL_B),
    ("TEAL_C", TEAL_C),
    ("TEAL_D", TEAL_D),
    ("TEAL_E", TEAL_E),
    ("TEAL", TEAL),
    ("GREEN_A", GREEN_A),
    ("GREEN_B", GREEN_B),
    ("GREEN_C", GREEN_C),
    ("GREEN_D", GREEN_D),
    ("GREEN_E", GREEN_E),
    ("GREEN", GREEN),
    ("YELLOW_A", YELLOW_A),
    ("YELLOW_B", YELLOW_B),
    ("YELLOW_C", YELLOW_C),
    ("YELLOW_D", YELLOW_D),
    ("YELLOW_E", YELLOW_E),
    ("YELLOW", YELLOW),
    ("GOLD_A", GOLD_A),
    ("GOLD_B", GOLD_B),
    ("GOLD_C", GOLD_C),
    ("GOLD_D", GOLD_D),
    ("GOLD_E", GOLD_E),
    ("GOLD", GOLD),
    ("RED_A", RED_A),
    ("RED_B", RED_B),
    ("RED_C", RED_C),
    ("RED_D", RED_D),
    ("RED_E", RED_E),
    ("RED", RED),
    ("MAROON_A", MAROON_A),
    ("MAROON_B", MAROON_B),
    ("MAROON_C", MAROON_C),
    ("MAROON_D", MAROON_D),
    ("MAROON_E", MAROON_E),
    ("MAROON", MAROON),
    ("PURPLE_A", PURPLE_A),
    ("PURPLE_B", PURPLE_B),
    ("PURPLE_C", PURPLE_C),
    ("PURPLE_D", PURPLE_D),
    ("PURPLE_E", PURPLE_E),
    ("PURPLE", PURPLE),
    ("PINK", PINK),
    ("LIGHT_PINK", LIGHT_PINK),
    ("ORANGE", ORANGE),
    ("LIGHT_BROWN", LIGHT_BROWN),
    ("DARK_BROWN", DARK_BROWN),
];

/// Cari warna berdasarkan nama konstanta Manim (case-insensitive),
/// mis. `"BLUE_C"`, `"grey_d"`, `"ORANGE"`. Mengembalikan `None` bila
/// nama tidak dikenal.
pub fn color_by_name(name: &str) -> Option<Rgba> {
    let up = name.to_ascii_uppercase();
    MANIM_COLORS
        .iter()
        .find(|(n, _)| *n == up)
        .map(|(_, c)| *c)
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
        ("BLUE_A", BLUE_A, "#C7E9F1"),
        ("BLUE_B", BLUE_B, "#9CDCEB"),
        ("BLUE_C", BLUE_C, "#58C4DD"),
        ("BLUE_D", BLUE_D, "#29ABCA"),
        ("BLUE_E", BLUE_E, "#236B8E"),
        ("TEAL_A", TEAL_A, "#ACEAD7"),
        ("TEAL_B", TEAL_B, "#76DDC0"),
        ("TEAL_C", TEAL_C, "#5CD0B3"),
        ("TEAL_D", TEAL_D, "#55C1A7"),
        ("TEAL_E", TEAL_E, "#49A88F"),
        ("GREEN_A", GREEN_A, "#C9E2AE"),
        ("GREEN_B", GREEN_B, "#A6CF8C"),
        ("GREEN_C", GREEN_C, "#83C167"),
        ("GREEN_D", GREEN_D, "#77B05D"),
        ("GREEN_E", GREEN_E, "#699C52"),
        ("YELLOW_A", YELLOW_A, "#FFF1B6"),
        ("YELLOW_B", YELLOW_B, "#FFEA94"),
        ("YELLOW_C", YELLOW_C, "#F7D96F"),
        ("YELLOW_D", YELLOW_D, "#F4D345"),
        ("YELLOW_E", YELLOW_E, "#E8C11C"),
        ("GOLD_A", GOLD_A, "#F7C797"),
        ("GOLD_B", GOLD_B, "#F9B775"),
        ("GOLD_C", GOLD_C, "#F0AC5F"),
        ("GOLD_D", GOLD_D, "#E1A158"),
        ("GOLD_E", GOLD_E, "#C78D46"),
        ("RED_A", RED_A, "#F7A1A3"),
        ("RED_B", RED_B, "#FF8080"),
        ("RED_C", RED_C, "#FC6255"),
        ("RED_D", RED_D, "#E65A4C"),
        ("RED_E", RED_E, "#CF5044"),
        ("MAROON_A", MAROON_A, "#ECABC1"),
        ("MAROON_B", MAROON_B, "#EC92AB"),
        ("MAROON_C", MAROON_C, "#C55F73"),
        ("MAROON_D", MAROON_D, "#A24D61"),
        ("MAROON_E", MAROON_E, "#94424F"),
        ("PURPLE_A", PURPLE_A, "#CAA3E8"),
        ("PURPLE_B", PURPLE_B, "#B189C6"),
        ("PURPLE_C", PURPLE_C, "#9A72AC"),
        ("PURPLE_D", PURPLE_D, "#715582"),
        ("PURPLE_E", PURPLE_E, "#644172"),
        ("GRAY_A", GRAY_A, "#DDDDDD"),
        ("GRAY_B", GRAY_B, "#BBBBBB"),
        ("GRAY_C", GRAY_C, "#888888"),
        ("GRAY_D", GRAY_D, "#444444"),
        ("GRAY_E", GRAY_E, "#222222"),
        ("GRAY_BROWN", GRAY_BROWN, "#736357"),
        ("WHITE", WHITE, "#FFFFFF"),
        ("BLACK", BLACK, "#000000"),
        ("ORANGE", ORANGE, "#FF862F"),
        ("PINK", PINK, "#D147BD"),
        ("LIGHT_PINK", LIGHT_PINK, "#DC75CD"),
        ("LIGHT_BROWN", LIGHT_BROWN, "#CD853F"),
        ("DARK_BROWN", DARK_BROWN, "#8B4513"),
        ("PURE_RED", PURE_RED, "#FF0000"),
        ("PURE_GREEN", PURE_GREEN, "#00FF00"),
        ("PURE_BLUE", PURE_BLUE, "#0000FF"),
        ("PURE_CYAN", PURE_CYAN, "#00FFFF"),
        ("PURE_MAGENTA", PURE_MAGENTA, "#FF00FF"),
        ("PURE_YELLOW", PURE_YELLOW, "#FFFF00"),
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

    #[test]
    fn manim_aliases_match_base_colors() {
        // alias tanpa huruf = warna _C
        assert!(approx(BLUE.r, BLUE_C.r) && approx(BLUE.g, BLUE_C.g));
        assert!(approx(RED.r, RED_C.r) && approx(GREEN.b, GREEN_C.b));
        assert!(approx(YELLOW.r, YELLOW_C.r) && approx(TEAL.b, TEAL_C.b));
        assert!(approx(GOLD.r, GOLD_C.r) && approx(PURPLE.g, PURPLE_C.g));
        assert!(approx(MAROON.r, MAROON_C.r) && approx(MAROON.b, MAROON_X.b));
        assert!(approx(GRAY.r, GREY_C.r) && approx(GREY.r, GREY_C.r));
        assert!(approx(DARK_BLUE.r, BLUE_E.r));
        // alias GRAY/GREY & LIGHT/DARK
        assert!(approx(GREY_A.r, GRAY_A.r) && approx(GREY_E.r, GRAY_E.r));
        assert!(approx(LIGHT_GRAY.r, GRAY_B.r) && approx(LIGHT_GREY.r, GRAY_B.r));
        assert!(approx(LIGHTER_GRAY.r, GRAY_A.r));
        assert!(approx(DARK_GRAY.r, GRAY_D.r) && approx(DARKER_GREY.r, GRAY_E.r));
        assert!(approx(GREY_BROWN.r, GRAY_BROWN.r));
    }

    #[test]
    fn color_gradient_endpoints_and_mid() {
        let g = color_gradient(&[BLUE_C, YELLOW_C], 5);
        assert_eq!(g.len(), 5);
        assert!(approx(g[0].r, BLUE_C.r) && approx(g[0].b, BLUE_C.b));
        assert!(approx(g[4].r, YELLOW_C.r) && approx(g[4].b, YELLOW_C.b));
        let mid = interpolate_color(BLUE_C, YELLOW_C, 0.5);
        assert!(approx(g[2].r, mid.r) && approx(g[2].g, mid.g));
        // langkah antar sampel seragam (linier)
        let step01 = (g[1].r - g[0].r).abs();
        let step12 = (g[2].r - g[1].r).abs();
        assert!(approx(step01, step12));
    }

    #[test]
    fn color_gradient_multi_stop_passes_through_middle() {
        // 3 stop: warna tengah tepat muncul di alpha 0.5
        let g = color_gradient(&[RED_C, WHITE, BLUE_C], 11);
        assert_eq!(g.len(), 11);
        assert!(approx(g[5].r, WHITE.r) && approx(g[5].g, WHITE.g) && approx(g[5].b, WHITE.b));
        assert!(approx(g[0].r, RED_C.r));
        assert!(approx(g[10].b, BLUE_C.b));
    }

    #[test]
    fn color_gradient_edge_cases() {
        assert!(color_gradient(&[BLUE_C], 0).is_empty());
        assert!(color_gradient(&[], 5).is_empty());
        // satu warna -> diulang
        let rep = color_gradient(&[GREEN_C], 3);
        assert_eq!(rep.len(), 3);
        for c in &rep {
            assert!(approx(c.r, GREEN_C.r) && approx(c.b, GREEN_C.b));
        }
        // n == 1 -> warna pertama
        let one = color_gradient(&[RED_C, BLUE_C], 1);
        assert_eq!(one.len(), 1);
        assert!(approx(one[0].r, RED_C.r));
    }

    #[test]
    fn color_map_lookup() {
        // nama persis
        assert!(approx(color_by_name("BLUE_C").unwrap().r, BLUE_C.r));
        // alias ikut terdaftar
        assert!(approx(color_by_name("BLUE").unwrap().r, BLUE_C.r));
        assert!(approx(color_by_name("GREY").unwrap().r, GREY_C.r));
        assert!(approx(color_by_name("DARK_BLUE").unwrap().r, BLUE_E.r));
        // case-insensitive
        assert!(approx(color_by_name("grey_d").unwrap().r, GRAY_D.r));
        assert!(approx(color_by_name("OrAnGe").unwrap().r, ORANGE.r));
        // tidak dikenal
        assert!(color_by_name("NOT_A_COLOR").is_none());
        assert!(color_by_name("").is_none());
    }

    #[test]
    fn color_map_unique_names_and_valid_values() {
        // nama unik & setiap nilai komponennya valid
        for (i, (name, c)) in MANIM_COLORS.iter().enumerate() {
            assert!((0.0..=1.0).contains(&c.r) && (0.0..=1.0).contains(&c.b));
            assert!(c.a == 1.0);
            for (j, (other, _)) in MANIM_COLORS.iter().enumerate() {
                if i < j {
                    assert!(name != other, "nama duplikat: {name}");
                }
            }
        }
    }
}
