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
use crate::font::{FontSpec, FontStack};
use crate::glyphfont::MathFont;
use crate::pipeline::{MathSource, MathTextRenderer, ReMathRenderer, DEFAULT_FONT_SIZE};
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
        Self::render_with(tex, color, DEFAULT_FONT_SIZE, None)
    }

    /// Render dengan ukuran em kustom (padanan `font_size=` ManimCE).
    pub fn with_font_size(tex: &str, font_size: f32, color: Rgba) -> Result<Self, MathError> {
        Self::render_with(tex, color, font_size, None)
    }

    /// Render dengan custom font (padanan `font=` ManimCE):
    /// `FontSpec::new("DejaVu Sans").bold()`, atau path file langsung.
    /// Fallback chain: font spec -> font default sistem -> builtin.
    pub fn with_font_spec(tex: &str, spec: &FontSpec, color: Rgba) -> Result<Self, MathError> {
        let stack = FontStack::from_spec(spec);
        Self::render_with(
            tex,
            color,
            DEFAULT_FONT_SIZE,
            Some(std::sync::Arc::new(stack)),
        )
    }

    fn render_with(
        tex: &str,
        color: Rgba,
        font_size: f32,
        font: Option<std::sync::Arc<dyn crate::glyphfont::GlyphFont>>,
    ) -> Result<Self, MathError> {
        let renderer = match font {
            Some(f) => ReMathRenderer::new(f),
            None => ReMathRenderer::new(std::sync::Arc::new(MathFont::with_default_font())),
        };
        let renderer = renderer.with_font_size(font_size);
        let rendered = renderer.render(&MathSource::Latex(tex.to_string()))?;
        let family = rendered.to_vmobject_family(color);

        let mut vm = VMobject::vgroup(family);
        // center via bounding box family — paling akurat untuk formula
        let c = vm.center();
        vm.shift(-c);

        Ok(Self {
            vm,
            source: tex.to_string(),
        })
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

    #[test]
    fn mathtex_font_size_scales() {
        let small = MathTex::with_font_size("1+2", 0.3, Rgba::WHITE).unwrap();
        let big = MathTex::with_font_size("1+2", 1.2, Rgba::WHITE).unwrap();
        assert!(
            big.vm.width() > small.vm.width() * 2.0,
            "font_size harus menskalakan lebar: {} vs {}",
            big.vm.width(),
            small.vm.width()
        );
    }

    #[test]
    fn mathtex_custom_font_spec() {
        // pakai builtin stack (spec tak mungkin resolve di semua sistem
        // CI) — hasil tetap harus ter-render via fallback chain.
        let spec = FontSpec::new("NoSuchFontFamilyXYZ");
        let m = MathTex::with_font_spec("x^2", &spec, Rgba::WHITE)
            .expect("fallback chain harus menyelamatkan render");
        assert!(m.len() >= 2, "x^2 = minimal 2 glyph, dapat {}", m.len());
    }

    #[test]
    fn mathtex_matrix_renders() {
        let m = MathTex::new(r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}")
            .expect("matrix render gagal");
        assert!(m.len() >= 6, "matrix minimal 4 glyph + paren: {}", m.len());
    }

    #[test]
    fn mathtex_katex_source() {
        let r = ReMathRenderer::builtin_only();
        let rendered = r
            .render(&MathSource::Katex(r"\hat{x}".to_string()))
            .expect("katex accent gagal");
        assert!(rendered.layout.glyph_count() >= 2, "base + accent mark");
    }

    // ------------------------------------------------------------------
    // Sintaks baru v1.0.3 lewat mobject MathTex penuh
    // ------------------------------------------------------------------

    #[test]
    fn mathtex_align_renders() {
        let m = MathTex::new(r"\begin{align} x &= 1 \\ y &= 2 \end{align}")
            .expect("align render gagal");
        assert!(m.len() >= 6, "align minimal 6 glyph: {}", m.len());
        // multi-baris: tinggi mobject > satu baris
        assert!(m.vm.height() > 0.3, "tinggi = {:?}", m.vm.height());
    }

    #[test]
    fn mathtex_sum_limits_renders() {
        let m = MathTex::new(r"\sum_{i=0}^{n} a_i").expect("sum render gagal");
        assert!(m.len() >= 7, "sum + limits: {}", m.len());
    }

    #[test]
    fn mathtex_overbrace_renders() {
        let m = MathTex::new(r"\overbrace{a+b+c}^{n}").expect("overbrace render gagal");
        assert!(m.len() >= 5, "a + b + c + n + brace: {}", m.len());
    }

    #[test]
    fn mathtex_new_operators_render() {
        for tex_src in [
            r"\lim_{x \to 0} \frac{\sin x}{x} = 1",
            r"f'(x) - f''(x)",
            r"\dfrac{1}{2} + \sqrt{\tfrac{a}{b}}",
            r"\overline{AB} \cdot \underline{CD}",
            r"a \not= b",
            r"\mathbf{v} = \operatorname{grad} f",
            r"\begin{equation} \lim_{n \to \infty} \left(1 + \tfrac{1}{n}\right)^n = e \end{equation}",
        ] {
            let m = MathTex::new(tex_src)
                .unwrap_or_else(|e| panic!("render gagal untuk {tex_src}: {e}"));
            assert!(m.len() > 0, "{tex_src} harus punya submobject");
        }
    }
}
