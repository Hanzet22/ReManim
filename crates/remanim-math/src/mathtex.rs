//! MathTex & Tex — mobject teks matematika, padanan
//! `manim.mobject.text.tex_mobject.MathTex` / `Tex`.
//!
//! Berbeda dengan Manim asli (butuh LaTeX engine eksternal), di sini
//! formula di-render penuh oleh pipeline Rust: parse LaTeX/KaTeX ->
//! layout -> glyph bezier dari font TTF/builtin. Hasilnya VMobject
//! dengan submobject per-glyph — jadi `Create`/`Write` bisa menggambar
//! formula secara berurutan seperti Manim sungguhan.

use remanim_core::mobject::{Rgba, VMobject};

use crate::error::MathError;
use crate::glyphfont::MathFont;
use crate::pipeline::{MathSource, MathTextRenderer, ReMathRenderer};
use crate::text::TextRenderer;

/// Mobject formula matematika (LaTeX/KaTeX).
#[derive(Debug, Clone)]
pub struct MathTex {
    /// VMobject hasil render — parent berisi submobject per-glyph.
    pub vm: VMobject,
    /// Sumber LaTeX aslinya.
    pub source: String,
}

impl MathTex {
    /// Render formula dengan warna default (putih).
    /// Formula ter-center di origin.
    pub fn new(tex: &str) -> Result<Self, MathError> {
        Self::with_color(tex, Rgba::WHITE)
    }

    /// Render formula dengan warna tertentu.
    pub fn with_color(tex: &str, color: Rgba) -> Result<Self, MathError> {
        let renderer = ReMathRenderer::new(std::sync::Arc::new(MathFont::with_default_font()));
        let rendered = renderer.render(&MathSource::Latex(tex.to_string()))?;
        let family = rendered.to_vmobject_family(color);

        let mut vm = VMobject::vgroup(family);
        // center via bounding box family — paling akurat untuk formula
        let c = vm.center();
        vm.shift(-c);

        Ok(Self { vm, source: tex.to_string() })
    }

    /// Ambil VMobject (untuk scene.add / animasi).
    pub fn into_vmobject(self) -> VMobject {
        self.vm
    }

    /// Banyak glyph/elemen dalam formula.
    pub fn len(&self) -> usize {
        self.vm.submobjects.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Mobject teks biasa (padanan `Tex` / `Text` Manim) — upright,
/// multi-baris via `\n`. Ter-center di origin.
pub fn tex(s: &str, color: Rgba) -> VMobject {
    let tr = TextRenderer::new(std::sync::Arc::new(MathFont::with_default_font()));
    tr.render(s, color)
}

/// Versi family teks: satu submobject per glyph (untuk Write per-huruf).
pub fn tex_family(s: &str, color: Rgba) -> VMobject {
    let tr = TextRenderer::new(std::sync::Arc::new(MathFont::with_default_font()));
    tr.render_family(s, color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mathtex_builds_family() {
        let m = MathTex::new(r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}").expect("render gagal");
        assert!(m.len() > 10, "formula kuadrat harus punya banyak glyph");
        // center di origin
        let c = m.vm.center();
        assert!(c.length() < 1.0, "center = {:?}", c);
        assert!((m.vm.width() > 4.0));
    }

    #[test]
    fn mathtex_children_are_glyphs() {
        let m = MathTex::new("1+2").expect("render gagal");
        assert_eq!(m.len(), 3, "1+2 = 3 glyph terpisah");
        // tiap child punya fill putih
        for child in &m.vm.submobjects {
            assert!((child.fill_opacity - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn mathtex_error_propagates() {
        assert!(MathTex::new(r"\unknowncmd").is_err());
    }

    #[test]
    fn tex_plain_text() {
        let v = tex("Hello", Rgba::WHITE);
        assert!(v.num_curves() > 0);
        let c = v.center();
        assert!(c.length() < 1.0, "text harus ter-center: {:?}", c);
    }

    #[test]
    fn tex_family_per_glyph() {
        let v = tex_family("ab", Rgba::WHITE);
        assert_eq!(v.submobjects.len(), 2, "2 huruf = 2 submobject");
    }
}
