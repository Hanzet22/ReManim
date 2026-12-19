//! MathML parser (skeleton).
//!
//! MathML dipilih sebagai format semantik: ringan, tanpa dependency TeX,
//! dan bisa jadi jalur fallback ketika LaTeX/KaTeX engine tidak tersedia
//! (mis. di build WASM).

use crate::error::MathError;
use crate::pipeline::GlyphRun;

/// Parse markup MathML menjadi struktur layout (placeholder).
pub fn parse(_mathml: &str) -> Result<GlyphRun, MathError> {
    // TODO: XML parse -> Presentation MathML tree -> glyph layout
    Ok(GlyphRun::default())
}
