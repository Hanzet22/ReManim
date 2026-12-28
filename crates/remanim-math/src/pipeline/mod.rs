//! Pipeline utama: semua format -> MathNode -> Layout -> VMobject.
//!
//! Alur:
//! 1. Parse: `LaTeX`/`KaTeX` -> [`latex::parse`], `MathML` -> [`mathml::parse`].
//!    (KaTeX lewat parser LaTeX karena sintaksnya adalah subset LaTeX.)
//! 2. Layout: [`layout::layout`] menghitung posisi glyph/rule/polyline
//!    pakai metrik [`GlyphFont`].
//! 3. [`RenderedMath::to_vmobjects`] mengubah layout menjadi VMobject
//!    siap dirender (glyph & rule jadi path fill, radical jadi stroke).

use std::sync::Arc;

use crate::error::MathError;
use crate::glyphfont::{GlyphFont, MathFont};
use crate::layout::Layout;
use crate::node::MathNode;

mod curves;
mod rendered;

use curves::MathTextRenderer;

pub use curves::MathTextRenderer as _MathTextRendererTrait;
pub use curves::MathTextRenderer;

/// Sumber notasi matematis yang didukung.
#[derive(Debug, Clone, PartialEq)]
pub enum MathSource {
    /// Kode LaTeX, misal `r"\int_0^\infty e^{-x^2} dx"`.
    Latex(String),
    /// String KaTeX (subset LaTeX — parse pakai jalur LaTeX).
    Katex(String),
    /// Markup MathML (XML).
    MathML(String),
}

/// Hasil render: node tree + layout siap dijadikan VMobject.
#[derive(Clone)]
pub struct RenderedMath {
    /// Tree hasil parse.
    pub node: MathNode,
    /// Posisi glyph & rules (satuan em).
    pub layout: Layout,
    /// Ukuran em dalam unit scene.
    pub font_size: f32,
    /// Font yang dipakai (untuk konversi glyph -> curves).
    font: Arc<dyn GlyphFont>,
}

/// Ukuran em default dalam unit scene (~ 'X' tinggi 0.42 unit).
pub const DEFAULT_FONT_SIZE: f32 = 0.6;

/// Asumsi skala pixel untuk stroke radical (HD 1080p: 135 px/unit).
pub(super) const RADIAL_SCALE_PX: f32 = 135.0;

/// Sudut italic math (derajat) -> shear horizontal = tan(angle).
/// Padangan visual math italic ~ 12-14 derajat.
pub(super) const ITALIC_SHEAR_DEG: f32 = 13.0;

/// Offset horizontal fake-bold (em) — outline digambar dua kali dengan
/// offset ini (`\mathbf`, double-strike ala mesin ketik).
pub(super) const BOLD_OFFSET: f32 = 0.035;

impl RenderedMath {
    /// Font yang dipakai renderer ini (clone Arc).
    pub(super) fn font(&self) -> Arc<dyn GlyphFont> {
        Arc::clone(&self.font)
    }
}

/// Renderer utama ReManim.
#[derive(Clone)]
pub struct ReMathRenderer {
    font: Arc<dyn GlyphFont>,
    font_size: f32,
}

impl ReMathRenderer {
    /// Renderer dengan font sistem (TTF) + fallback builtin.
    pub fn with_default_font() -> Self {
        Self {
            font: Arc::new(MathFont::with_default_font()),
            font_size: DEFAULT_FONT_SIZE,
        }
    }

    /// Renderer dengan font builtin geometris saja (deterministik).
    pub fn builtin_only() -> Self {
        Self {
            font: Arc::new(MathFont::builtin_only()),
            font_size: DEFAULT_FONT_SIZE,
        }
    }

    pub fn new(font: Arc<dyn GlyphFont>) -> Self {
        Self {
            font,
            font_size: DEFAULT_FONT_SIZE,
        }
    }

    /// Atur ukuran em (unit scene).
    pub fn with_font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }
}

impl MathTextRenderer for ReMathRenderer {
    fn render(&self, source: &MathSource) -> Result<RenderedMath, MathError> {
        let node = match source {
            MathSource::Latex(src) => {
                crate::latex::parse(src).map_err(|e| MathError::LatexCompile(e.to_string()))?
            }
            MathSource::Katex(src) => {
                crate::katex::parse(src).map_err(|e| MathError::Katex(e.to_string()))?
            }
            MathSource::MathML(src) => crate::mathml::parse(src)?,
        };
        let layout = crate::layout::layout(&node, &*self.font, self.font_size);
        Ok(RenderedMath {
            node,
            layout,
            font_size: self.font_size,
            font: Arc::clone(&self.font),
        })
    }
}

#[cfg(test)]
mod tests;
