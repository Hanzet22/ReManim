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

    /// Render beberapa formula sekaligus, ditumpuk vertikal dan
    /// ter-center di origin — padanan beberapa baris MathTex / `\begin{aligned}`.
    /// Jarak antar baris mengikuti tinggi baris tertinggi.
    /// Satu submobject per baris (untuk animasi per-baris).
    pub fn from_lines(lines: &[&str], color: Rgba) -> Result<Self, MathError> {
        let mut line_vms = Vec::new();
        for line in lines {
            // tiap baris di-render lalu di-center di origin
            let m = Self::with_color(line, color)?;
            line_vms.push(m.vm);
        }
        let n = line_vms.len();
        // satu baris: identik dengan MathTex::new (submobject per glyph)
        if n == 1 {
            return Ok(Self {
                vm: line_vms.remove(0),
                source: lines[0].to_string(),
            });
        }
        // langkah vertikal = tinggi baris tertinggi + jarak antar baris
        let max_h = line_vms
            .iter()
            .map(|v| v.height())
            .fold(0.0f32, f32::max);
        let step = max_h * 1.35 + 1e-3;
        let total = step * (n.saturating_sub(1)) as f32;
        let family: Vec<VMobject> = line_vms
            .into_iter()
            .enumerate()
            .map(|(i, mut v)| {
                // baris pertama paling atas, turun ke bawah
                let y = total / 2.0 - i as f32 * step;
                v.shift(remanim_core::point::Point3D::new(0.0, y, 0.0));
                v
            })
            .collect();
        let mut vm = VMobject::vgroup(family);
        // center keseluruhan tumpukan
        let c = vm.center();
        vm.shift(-c);
        Ok(Self {
            vm,
            source: lines.join(" \\\\ "),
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

    // ------------------------------------------------------------------
    // Simbol & perintah baru v1.0.4 lewat mobject MathTex penuh
    // ------------------------------------------------------------------

    #[test]
    fn mathtex_boxed_renders() {
        let m = MathTex::new(r"\boxed{E = mc^2}").expect("boxed render gagal");
        assert!(m.len() > 4, "boxed = {n} glyph", n = m.len());
        // kotak keliling: bbox lebih lebar dari isi saja (garis + padding)
        let isi = MathTex::new(r"E = mc^2").unwrap();
        assert!(
            m.vm.width() > isi.vm.width(),
            "boxed {:?} harus lebih lebar dari isi {:?}",
            m.vm.width(),
            isi.vm.width()
        );
    }

    #[test]
    fn mathtex_new_symbols_render() {
        for tex_src in [
            r"\top \bot \therefore \because",
            r"\dashrightarrow \looparrowright \multimap \leftrightsquigarrow",
            r"\begin{pmatrix} \oslash & \boxplus \\ \circledast & \intercal \end{pmatrix}",
            r"\leqslant \subsetneq \varnothing \blacklozenge \bigstar",
            r"\mathcal{L}(f) = \int_{0}^{\infty} f(t) e^{-st} \, dt",
            r"\sum_{\substack{i<j \\ k>0}} \oslash_i",
            r"x \equiv a \pmod{p} \qquad y \coloneqq f'(x)",
        ] {
            let m = MathTex::new(tex_src)
                .unwrap_or_else(|e| panic!("render gagal untuk {tex_src}: {e}"));
            assert!(m.len() > 0, "{tex_src} harus punya submobject");
        }
    }

    #[test]
    fn mathtex_bmod_pmod_render() {
        let m = MathTex::new(r"5 \bmod 3 = 2").expect("bmod render gagal");
        assert!(m.len() > 4, "bmod = {}", m.len());
        let m2 = MathTex::new(r"a \equiv 1 \pmod{2}").expect("pmod render gagal");
        assert!(m2.len() > 6, "pmod = {}", m2.len());
    }

    // ------------------------------------------------------------------
    // MathTex::from_lines (v1.0.4)
    // ------------------------------------------------------------------

    #[test]
    fn mathtex_from_lines_stacks_vertically() {
        let satu = MathTex::from_lines(&["x + y"], Rgba::WHITE).expect("render gagal");
        let tiga = MathTex::from_lines(
            &["x + y", "a^2 + b^2 = c^2", r"\sum_{i=1}^{n} i"],
            Rgba::WHITE,
        )
        .expect("render gagal");
        assert!(
            tiga.vm.height() > satu.vm.height() * 1.5,
            "3 baris harus lebih tinggi: {} vs {}",
            tiga.vm.height(),
            satu.vm.height()
        );
        let c = tiga.vm.center();
        assert!(c.length() < 1.0, "tumpukan harus ter-center: {:?}", c);
        assert_eq!(
            tiga.vm.submobjects.len(),
            3,
            "satu submobject per baris"
        );
        // lebar tumpukan ~ lebar baris terlebar
        assert!(tiga.vm.width() >= satu.vm.width() * 0.5);
    }

    #[test]
    fn mathtex_from_lines_single_line_matches_new() {
        let a = MathTex::from_lines(&["x^2"], Rgba::WHITE).unwrap();
        let b = MathTex::new("x^2").unwrap();
        assert_eq!(a.len(), b.len(), "1 baris == MathTex::new");
    }

    #[test]
    fn mathtex_from_lines_error_propagates() {
        assert!(MathTex::from_lines(&["ok", r"\badcmd"], Rgba::WHITE).is_err());
    }

    #[test]
    fn mathtex_from_lines_respects_color() {
        let m = MathTex::from_lines(&["a", "b"], Rgba::RED).expect("render gagal");
        // warna merah harus diterapkan ke glyph baris-baris
        let child = &m.vm.submobjects[0].submobjects[0];
        assert!(
            (child.fill_color.r - 0.9).abs() < 1e-6 && (child.fill_color.g - 0.3).abs() < 1e-6,
            "fill = {:?}",
            child.fill_color
        );
    }

    // ------------------------------------------------------------------
    // Perintah struktural v1.0.5: genfrac / xarrow / smash lewat
    // mobject MathTex penuh
    // ------------------------------------------------------------------

    #[test]
    fn mathtex_genfrac_renders() {
        for tex_src in [
            r"\genfrac{}{}{0pt}{}{a}{b}",
            r"\genfrac{[}{]}{0.4pt}{0}{n}{k}",
            r"\genfrac{\{}{\}}{}{1}{x}{y}",
        ] {
            let m = MathTex::new(tex_src)
                .unwrap_or_else(|e| panic!("render gagal untuk {tex_src}: {e}"));
            assert!(m.len() > 0, "{tex_src} harus punya submobject");
        }
        // genfrac ber-delim lebih lebar dari isi saja (delimiter kiri/kanan)
        let with_delim = MathTex::new(r"\genfrac{[}{]}{0.4pt}{0}{a}{b}").unwrap();
        let plain = MathTex::new(r"\frac{a}{b}").unwrap();
        assert!(
            with_delim.vm.width() > plain.vm.width(),
            "delimiter menambah lebar: {} vs {}",
            with_delim.vm.width(),
            plain.vm.width()
        );
    }

    #[test]
    fn mathtex_xarrow_renders() {
        let m = MathTex::new(r"A \xrightarrow[k]{f} B \xleftarrow[g]{} C")
            .expect("xarrow render gagal");
        assert!(m.len() > 6, "xarrow minimal panah + script: {}", m.len());
        // formula dengan panah lebih lebar dari teks polos tanpa panah
        let plain = MathTex::new(r"A B C").unwrap();
        assert!(
            m.vm.width() > plain.vm.width(),
            "panah + script harus menambah lebar: {} vs {}",
            m.vm.width(),
            plain.vm.width()
        );
    }

    #[test]
    fn mathtex_smash_renders() {
        let m = MathTex::new(r"\smash{x^2}").expect("smash render gagal");
        // pass-through: body tetap digambar
        assert!(m.len() >= 2, "smash body tetap digambar: {}", m.len());
        let plain = MathTex::new(r"x^2").unwrap();
        assert!(
            (m.vm.width() - plain.vm.width()).abs() < 1e-3,
            "smash pass-through = ukuran body: {} vs {}",
            m.vm.width(),
            plain.vm.width()
        );
    }
}
