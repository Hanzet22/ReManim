//! Pipeline normalisasi: semua format -> GlyphRun -> VMobject.

use remanim_core::mobject::VMobject;

/// Sumber notasi matematis yang didukung.
#[derive(Debug, Clone, PartialEq)]
pub enum MathSource {
    /// Kode LaTeX, misal `r"\int_0^\infty e^{-x^2} dx"`.
    Latex(String),
    /// String KaTeX (subset LaTeX yang didukung KaTeX).
    Katex(String),
    /// Markup MathML (XML).
    MathML(String),
}

/// Hasil render: kumpulan glyph siap dirender sebagai kurva bezier.
#[derive(Debug, Clone, Default)]
pub struct GlyphRun {
    /// Offset baseline dalam koordinat scene.
    pub baseline_offset: (f32, f32),
    /// Ukuran total (width, height) dalam unit scene.
    pub size: (f32, f32),
    /// Path glyph (posisi & outline) — nanti diubah jadi VMobject.
    pub glyph_count: usize,
}

impl GlyphRun {
    /// Konversi ke VMobject (saat ini placeholder; implementasi penuh
    /// membutuhkan outline font/glyph paths).
    pub fn to_vmobject(&self) -> VMobject {
        VMobject::new()
    }
}

/// Trait renderer math text. Implementasi menyusul per-format:
/// - `LatexRenderer`   (tectonic / external TeX engine -> SVG -> paths)
/// - `KatexRenderer`   (embedded KaTeX via WASM -> HTML/SVG -> paths)
/// - `MathMlRenderer`  (XML parse -> layout -> glyph paths)
pub trait MathTextRenderer {
    fn render(&self, source: &MathSource) -> Result<GlyphRun, crate::error::MathError>;
}

/// Renderer stub — selalu mengembalikan GlyphRun kosong.
#[derive(Debug, Default, Clone, Copy)]
pub struct StubRenderer;

impl MathTextRenderer for StubRenderer {
    fn render(&self, _source: &MathSource) -> Result<GlyphRun, crate::error::MathError> {
        Ok(GlyphRun::default())
    }
}
