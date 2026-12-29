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

use remanim_core::bezier::CubicBezier;
use remanim_core::mobject::{Rgba, VMobject};
use remanim_core::point::Point3D;

use crate::error::MathError;
use crate::glyphfont::{GlyphFont, MathFont};
use crate::layout::{Layout, LayoutElem};
use crate::node::MathNode;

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
const RADIAL_SCALE_PX: f32 = 135.0;

/// Sudut italic math (derajat) -> shear horizontal = tan(angle).
/// Padangan visual math italic ~ 12-14 derajat.
const ITALIC_SHEAR_DEG: f32 = 13.0;

impl RenderedMath {
    /// Ubah layout menjadi VMobject. Mengembalikan 1-2 VMobject:
    /// - fill (glyph outline + fraction bar), dan
    /// - stroke (radical sqrt, paren, polyline) — hanya kalau ada.
    pub fn to_vmobjects(&self, color: Rgba) -> Vec<VMobject> {
        let fs = self.font_size;
        let mut fill_curves: Vec<CubicBezier> = Vec::new();
        let mut stroke_curves: Vec<CubicBezier> = Vec::new();

        for elem in &self.layout.elems {
            match elem {
                LayoutElem::Glyph {
                    ch,
                    x,
                    y,
                    size,
                    italic,
                } => {
                    let shear = if *italic {
                        ITALIC_SHEAR_DEG.to_radians().tan()
                    } else {
                        0.0
                    };
                    for c in self.font.curves(*ch) {
                        fill_curves.push(map_curve(c, *size, *x, *y, shear));
                    }
                }
                LayoutElem::Rule { x, y, w, h } => {
                    fill_curves.extend(rect_curves(*x, *y, *w, *h));
                }
                LayoutElem::Polyline { pts, thickness: _ } => {
                    for pair in pts.windows(2) {
                        let a = Point3D::new(pair[0].0, pair[0].1, 0.0);
                        let b = Point3D::new(pair[1].0, pair[1].1, 0.0);
                        stroke_curves.push(straight_curve(a, b));
                    }
                }
                LayoutElem::Paren { x, y, h, left } => {
                    stroke_curves.push(paren_curve(*x, *y, *h, *left));
                }
            }
        }

        let mut out = Vec::new();
        if !fill_curves.is_empty() {
            let mut v = VMobject::new();
            v.set_from_curves(fill_curves);
            v.fill_color = color;
            v.fill_opacity = 1.0;
            v.stroke_width = 0.0;
            out.push(v);
        }
        if !stroke_curves.is_empty() {
            let mut v = VMobject::new();
            v.set_from_curves(stroke_curves);
            v.stroke_color = color;
            v.stroke_width = (0.05 * fs * RADIAL_SCALE_PX).clamp(1.5, 8.0);
            v.fill_opacity = 0.0;
            out.push(v);
        }
        out
    }

    /// Ubah layout menjadi FAMILY VMobject: satu VMobject per elemen
    /// layout (glyph/rule/paren/polyline) dalam urutan baca. Dipakai
    /// MathTex agar animasi Write/Create bisa menggambar per-glyph.
    pub fn to_vmobject_family(&self, color: Rgba) -> Vec<VMobject> {
        let mut out = Vec::new();
        for elem in &self.layout.elems {
            match elem {
                LayoutElem::Glyph {
                    ch,
                    x,
                    y,
                    size,
                    italic,
                } => {
                    let shear = if *italic {
                        ITALIC_SHEAR_DEG.to_radians().tan()
                    } else {
                        0.0
                    };
                    let mut v = VMobject::new();
                    v.set_from_curves(
                        self.font
                            .curves(*ch)
                            .iter()
                            .map(|c| map_curve(*c, *size, *x, *y, shear))
                            .collect(),
                    );
                    v.fill_color = color;
                    v.fill_opacity = 1.0;
                    v.stroke_width = 0.0;
                    out.push(v);
                }
                LayoutElem::Rule { x, y, w, h } => {
                    let mut v = VMobject::new();
                    v.set_from_curves(rect_curves(*x, *y, *w, *h));
                    v.fill_color = color;
                    v.fill_opacity = 1.0;
                    v.stroke_width = 0.0;
                    out.push(v);
                }
                LayoutElem::Polyline { pts, thickness: _ } => {
                    let curves: Vec<CubicBezier> = pts
                        .windows(2)
                        .map(|pair| {
                            let a = Point3D::new(pair[0].0, pair[0].1, 0.0);
                            let b = Point3D::new(pair[1].0, pair[1].1, 0.0);
                            straight_curve(a, b)
                        })
                        .collect();
                    if curves.is_empty() {
                        continue;
                    }
                    let mut v = VMobject::new();
                    v.set_from_curves(curves);
                    v.stroke_color = color;
                    v.fill_opacity = 0.0;
                    v.stroke_width = (0.05 * self.font_size * RADIAL_SCALE_PX).clamp(1.5, 8.0);
                    out.push(v);
                }
                LayoutElem::Paren { x, y, h, left } => {
                    let mut v = VMobject::new();
                    v.set_from_curves(vec![paren_curve(*x, *y, *h, *left)]);
                    v.stroke_color = color;
                    v.fill_opacity = 0.0;
                    v.stroke_width = (0.05 * self.font_size * RADIAL_SCALE_PX).clamp(1.5, 8.0);
                    out.push(v);
                }
            }
        }
        out
    }

    /// Offset supaya konten ter-center di origin (dx, dy) — dipakai
    /// sebelum shift VMobject. Catatan: width/ascent/descent dari
    /// layout SUDAH dalam unit scene (ukuran em sudah dikalikan saat
    /// layout), jadi tidak perlu dikalikan font_size lagi.
    pub fn center_offset(&self) -> (f32, f32) {
        let mid = (self.layout.ascent - self.layout.descent) / 2.0;
        (-self.layout.width / 2.0, -mid)
    }
}

fn map_curve(c: CubicBezier, glyph_size: f32, dx: f32, dy: f32, shear: f32) -> CubicBezier {
    let s = glyph_size;
    // shear di ruang glyph (baseline y=0): x' = x + shear * y
    let t = |p: Point3D| {
        let x = p.x + shear * p.y;
        Point3D::new(x * s + dx, p.y * s + dy, 0.0)
    };
    CubicBezier {
        p0: t(c.p0),
        p1: t(c.p1),
        p2: t(c.p2),
        p3: t(c.p3),
    }
}

/// Kurung tinggi parameteris sebagai kurva cubic tunggal (stroke).
/// Bulge proporsional dengan tinggi, arah tergantung `left`.
fn paren_curve(x: f32, y: f32, h: f32, left: bool) -> CubicBezier {
    let bulge = 0.22 * h;
    let sgn = if left { -1.0 } else { 1.0 };
    CubicBezier {
        p0: Point3D::new(x, y + h, 0.0),
        p1: Point3D::new(x + sgn * bulge, y + h * 0.75, 0.0),
        p2: Point3D::new(x + sgn * bulge, y + h * 0.25, 0.0),
        p3: Point3D::new(x, y, 0.0),
    }
}

/// Kotak tertutup (untuk Rule): 4 kurva garis lurus — pakai pattern
/// penutup EvenOdd fill biar bar pecahan terlihat solid.
fn rect_curves(x: f32, y: f32, w: f32, h: f32) -> Vec<CubicBezier> {
    let a = Point3D::new(x, y, 0.0);
    let b = Point3D::new(x + w, y, 0.0);
    let c = Point3D::new(x + w, y + h, 0.0);
    let d = Point3D::new(x, y + h, 0.0);
    vec![
        straight_curve(a, b),
        straight_curve(b, c),
        straight_curve(c, d),
        straight_curve(d, a),
    ]
}

fn straight_curve(a: Point3D, b: Point3D) -> CubicBezier {
    CubicBezier {
        p0: a,
        p1: a.lerp(b, 1.0 / 3.0),
        p2: a.lerp(b, 2.0 / 3.0),
        p3: b,
    }
}

/// Trait renderer math text.
pub trait MathTextRenderer {
    fn render(&self, source: &MathSource) -> Result<RenderedMath, MathError>;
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
mod tests {
    use super::*;

    fn renderer() -> ReMathRenderer {
        ReMathRenderer::builtin_only()
    }

    #[test]
    fn latex_to_vmobjects() {
        let r = renderer();
        let m = r
            .render(&MathSource::Latex("1+2".to_string()))
            .expect("parse gagal");
        let vms = m.to_vmobjects(Rgba::WHITE);
        assert!(!vms.is_empty());
        let total_curves: usize = vms.iter().map(|v| v.num_curves()).sum();
        assert!(
            total_curves >= 3,
            "3 glyph -> minimal 3 kurva, dapat {total_curves}"
        );
    }

    #[test]
    fn frac_full_pipeline() {
        let r = renderer();
        let m = r
            .render(&MathSource::Latex(r"\frac{1}{2}".to_string()))
            .expect("parse gagal");
        let vms = m.to_vmobjects(Rgba::WHITE);
        let total_points: usize = vms.iter().map(|v| v.points().len()).sum();
        assert!(total_points > 0);
        // glyph '1' dan '2' + bar
        assert_eq!(m.layout.glyph_count(), 2);
    }

    #[test]
    fn mathml_full_pipeline() {
        let r = renderer();
        let m = r
            .render(&MathSource::MathML(
                "<math><msup><mi>x</mi><mn>2</mn></msup></math>".to_string(),
            ))
            .expect("parse gagal");
        assert_eq!(m.layout.glyph_count(), 2);
        // sup di atas baseline
        let max_y = m
            .layout
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { y, .. } => Some(*y),
                _ => None,
            })
            .fold(f32::MIN, f32::max);
        assert!(max_y > 0.0);
    }

    #[test]
    fn katex_uses_latex_path() {
        let r = renderer();
        let m = r
            .render(&MathSource::Katex(r"\sqrt{2}".to_string()))
            .expect("parse gagal");
        assert_eq!(m.layout.glyph_count(), 1);
    }

    #[test]
    fn error_propagates() {
        let r = renderer();
        let err = r.render(&MathSource::Latex("\\unknowncmd".to_string()));
        assert!(err.is_err());
    }

    #[test]
    fn quadratic_formula_layout() {
        // formula klasik yang wajib jalan
        let r = renderer();
        let m = r
            .render(&MathSource::Latex(
                r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}".to_string(),
            ))
            .expect("parse gagal");
        assert!(m.layout.glyph_count() > 10);
        assert!(m.layout.width > 5.0, "formula harus lebar");
    }

    #[test]
    fn binom_full_pipeline() {
        let r = renderer();
        let m = r
            .render(&MathSource::Latex(
                r"\binom{n}{k} = \frac{n!}{k!(n-k)!}".to_string(),
            ))
            .expect("parse gagal");
        let parens = m
            .layout
            .elems
            .iter()
            .filter(|e| matches!(e, LayoutElem::Paren { .. }))
            .count();
        assert_eq!(parens, 2);
        let vms = m.to_vmobjects(Rgba::WHITE);
        assert!(!vms.is_empty());
    }

    #[test]
    fn italic_shear_applied() {
        let r = renderer();
        let m = r
            .render(&MathSource::Latex("x".to_string()))
            .expect("parse gagal");
        let vms = m.to_vmobjects(Rgba::WHITE);
        // glyph 'x' italic: titik atas harus lebih ke kanan daripada
        // titik bawah dengan x dasar sama (shear positif)
        let mut max_dx = 0.0f32;
        for v in &vms {
            let pts = v.points();
            if pts.len() < 2 {
                continue;
            }
            let y_min = pts.iter().map(|p| p.y).fold(f32::MAX, f32::min);
            let y_max = pts.iter().map(|p| p.y).fold(f32::MIN, f32::max);
            // bandingkan rata-rata x pada 20% atas vs 20% bawah
            let (mut sx_top, mut n_top, mut sx_bot, mut n_bot) = (0.0, 0, 0.0, 0);
            for p in pts {
                if p.y > y_max - 0.2 * (y_max - y_min) {
                    sx_top += p.x;
                    n_top += 1;
                } else if p.y < y_min + 0.2 * (y_max - y_min) {
                    sx_bot += p.x;
                    n_bot += 1;
                }
            }
            if n_top > 0 && n_bot > 0 {
                max_dx = max_dx.max(sx_top / n_top as f32 - sx_bot / n_bot as f32);
            }
        }
        assert!(
            max_dx > 0.0,
            "glyph italic harus miring ke kanan (dx={max_dx})"
        );
    }

    // ------------------------------------------------------------------
    // Render sanity fitur baru v1.0.3 — formula baru harus bisa
    // di-layout penuh (glyph/extent > 0)
    // ------------------------------------------------------------------

    /// Formula baru wajib ter-render: glyph > 0 dan extents positif.
    fn assert_renders(src: &str) {
        let r = renderer();
        let m = r
            .render(&MathSource::Latex(src.to_string()))
            .unwrap_or_else(|e| panic!("render gagal untuk {src}: {e}"));
        assert!(
            m.layout.glyph_count() > 0,
            "{src} harus punya glyph, dapat 0"
        );
        assert!(m.layout.width > 0.0, "{src} width > 0");
        assert!(m.layout.ascent > 0.0, "{src} ascent > 0");
        let vms = m.to_vmobjects(Rgba::WHITE);
        let curves: usize = vms.iter().map(|v| v.num_curves()).sum();
        assert!(curves > 0, "{src} menghasilkan kurva > 0");
    }

    #[test]
    fn new_features_render_pipeline() {
        // align & equation
        assert_renders(r"\begin{align} x &= 1 \\ y &= 2 \end{align}");
        assert_renders(r"\begin{equation} e = mc^2 \end{equation}");
        // dfrac/tfrac & displaystyle
        assert_renders(r"\dfrac{1}{2} + \tfrac{a}{b}");
        assert_renders(r"{\displaystyle \frac{1}{2}}");
        // overbrace / underbrace
        assert_renders(r"\overbrace{a+b+c}^{n}");
        assert_renders(r"\underbrace{x+y}_{m}");
        // overline/underline/phantom
        assert_renders(r"\overline{x+1}");
        assert_renders(r"\underline{y}");
        assert_renders(r"a\phantom{bc}d");
        assert_renders(r"a\hphantom{xy}b");
        // operatorname & font variants
        assert_renders(r"\operatorname{sgn}(x)");
        assert_renders(r"\mathbf{v} \cdot \mathit{w}");
        assert_renders(r"\mathrm{d}x");
        assert_renders(r"\mathsf{s}");
        // overset/underset/substack
        assert_renders(r"\overset{\wedge}{=}");
        assert_renders(r"\underset{\text{def}}{=}");
        assert_renders(r"\stackrel{a}{\to}");
        assert_renders(r"\sum_{\substack{i<j \\ k>0}} x_{ij}");
        // lim/sum dengan limits
        assert_renders(r"\lim_{x \to 0} \frac{\sin x}{x}");
        assert_renders(r"\sum_{i=0}^{n} i^2");
        assert_renders(r"\max_{x \in S} f(x)");
        // prime & not
        assert_renders("f'(x) + f''(y)");
        assert_renders(r"a \not= b");
        assert_renders(r"\not\in");
        // middle & big delimiters
        assert_renders(r"\begin{cases} x>0 & a \\ \middle| & b \end{cases}");
        assert_renders(r"\bigl( x+y \bigr)");
        assert_renders(r"\Bigl[ \sum_i k \Bigr]");
    }

    #[test]
    fn align_layout_extents() {
        let r = renderer();
        let m = r
            .render(&MathSource::Latex(
                r"\begin{align} f(x) &= x^2 + 1 \\ g(x) &= 2x \end{align}".to_string(),
            ))
            .expect("align parse gagal");
        // 2 baris: f ( x ) = x 2 + 1 (9 glyph) + g ( x ) = 2 x (7 glyph)
        assert_eq!(m.layout.glyph_count(), 16, "16 glyph align");
        assert!(m.layout.descent > 0.0, "baris kedua di bawah baseline");
        assert!(m.layout.width > 3.0);
    }

    #[test]
    fn sum_limits_layout_positions() {
        let r = renderer();
        let m = r
            .render(&MathSource::Latex(r"\sum_{i=0}^{n} a_i".to_string()))
            .expect("parse gagal");
        // ∑ i = 0 n a i = 7 glyph
        assert_eq!(m.layout.glyph_count(), 7, "sum+limits+term");
        // glyph '0' (sub) di bawah baseline, 'n' (sup) di atas
        let y_of = |ch: char| {
            m.layout
                .elems
                .iter()
                .find_map(move |e| match e {
                    LayoutElem::Glyph { ch: c, y, .. } if *c == ch => Some(*y),
                    _ => None,
                })
                .unwrap()
        };
        assert!(y_of('∑').abs() < 1e-6, "∑ di baseline");
        assert!(y_of('0') < 0.0, "sub di bawah");
        assert!(y_of('n') > 0.0, "sup di atas");
        // subscript 'i' milik a_i = 'i' TERAKHIR dalam urutan baca:
        // di samping 'a', di bawah baseline (script biasa, bukan limits)
        let a_x = m
            .layout
            .elems
            .iter()
            .find_map(|e| match e {
                LayoutElem::Glyph { ch: 'a', x, .. } => Some(*x),
                _ => None,
            })
            .unwrap();
        let (sub_i_x, sub_i_y) = m
            .layout
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { ch: 'i', x, y, .. } => Some((*x, *y)),
                _ => None,
            })
            .last()
            .unwrap();
        assert!(sub_i_x > a_x, "subscript di samping 'a'");
        assert!(sub_i_y < 0.0, "script biasa di bawah baseline");
    }

    #[test]
    fn mathml_new_elements_render() {
        let r = renderer();
        for ml in [
            "<math><mstyle displaystyle=\"true\"><mfrac><mn>1</mn><mn>2</mn></mfrac></mstyle></math>",
            "<math><menclose notation=\"box\"><mi>x</mi></menclose></math>",
            "<math><menclose notation=\"box-notch\"><mi>x</mi></menclose></math>",
            "<math><merror><mi>a</mi><mo>+</mo><mi>b</mi></merror></math>",
            "<math><munderover><mo>∑</mo><mi>i</mi><mi>n</mi></munderover></math>",
        ] {
            let m = r
                .render(&MathSource::MathML(ml.to_string()))
                .unwrap_or_else(|e| panic!("render MathML gagal: {ml}: {e}"));
            assert!(m.layout.width > 0.0, "{ml} width > 0");
        }
    }
}
