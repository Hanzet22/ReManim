//! Layout engine notasi matematis: MathNode -> posisi glyph & rules.
//!
//! Semua ukuran dalam em (1.0 = tinggi em). Baseline di y=0, y-up.
//! Padangan TeX yang disederhanakan: frac dengan bar, sqrt dengan
//! radical polyline, sub/sup dikecilkan 30%, binom dengan kurung tinggi.
//! Dekorasi (`MathNode::Over` + konstanta `MARK_*`): overbrace/
//! underbrace (poliline kurawal horizontal + label), overline/underline
//! (rule poliline), `\boxed` (4 rule border), phantom (metrik saja,
//! tanpa elemen). Environment alignment dinormalisasi ke
//! `MathNode::Matrix` tanpa delimiter — grid center per kolom.

use crate::glyphfont::GlyphFont;
use crate::node::MathNode;

/// Satu elemen hasil layout.
#[derive(Debug, Clone, PartialEq)]
pub enum LayoutElem {
    /// Glyph pada posisi (x, y) — y = offset baseline, `size` = skala em.
    /// `italic`: glyph huruf math, diberi shear saat dirender.
    /// `bold`: tebal sintetis (double-strike saat konversi ke VMobject,
    /// hasil `\mathbf`) — `false` untuk semua glyph lama.
    Glyph {
        ch: char,
        x: f32,
        y: f32,
        size: f32,
        italic: bool,
        bold: bool,
    },
    /// Kotak solid (fraction bar) dalam em.
    Rule { x: f32, y: f32, w: f32, h: f32 },
    /// Garis terbuka (radical, arrow) dalam em.
    Polyline {
        pts: Vec<(f32, f32)>,
        thickness: f32,
    },
    /// Kurung tinggi parameteris (untuk \binom): kurva cubic tunggal.
    /// `left = true` -> kurung buka "(", `false` -> ")".
    Paren { x: f32, y: f32, h: f32, left: bool },
}

/// Hasil layout lengkap.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub elems: Vec<LayoutElem>,
    /// Lebar total (em).
    pub width: f32,
    /// Tinggi di atas baseline (em).
    pub ascent: f32,
    /// Kedalaman di bawah baseline (em, positif).
    pub descent: f32,
}

impl Layout {
    /// Jumlah glyph dalam layout.
    pub fn glyph_count(&self) -> usize {
        self.elems
            .iter()
            .filter(|e| matches!(e, LayoutElem::Glyph { .. }))
            .count()
    }
}

/// Padding em untuk spacing operator/relasi.
pub(super) const OP_SPACE: f32 = 0.22;
/// Ukuran script (sub/sup) relatif ke ukuran dasar.
pub(super) const SCRIPT_SCALE: f32 = 0.7;

/// Layout sebuah MathNode. `size` = ukuran em dalam unit scene.
pub fn layout(node: &MathNode, font: &dyn GlyphFont, size: f32) -> Layout {
    let mut elems = Vec::new();
    let (w, a, d) = lay(node, font, size, &mut elems, 0.0, 0.0);
    Layout {
        elems,
        width: w,
        ascent: a,
        descent: d,
    }
}

/// Layout node pada posisi (x, y) — menulis elemen ke `out`.
/// Mengembalikan (lebar, ascent, descent) dalam unit scene.

mod helpers;
mod lay;

use lay::lay;

#[cfg(test)]
mod tests;
