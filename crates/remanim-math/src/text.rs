//! Text (plain) — layout string -> VMobject.
//!
//! Berbeda dengan math (italic + spacing TeX), text upright dengan
//! advance font biasa. Support multi-baris via `\n` dengan line
//! spacing. Font sama dengan math (`GlyphFont`): TTF sistem atau
//! builtin geometric.

use std::sync::Arc;

use remanim_core::bezier::CubicBezier;
use remanim_core::mobject::{Rgba, VMobject};
use remanim_core::point::Point3D;

use crate::font::{FontSpec, FontStack};
use crate::glyphfont::{GlyphFont, MathFont};

/// Ukuran em default text dalam unit scene.
pub const DEFAULT_TEXT_SIZE: f32 = 0.5;

/// Jarak antar baris relatif ke tinggi em (default, padanan
/// `line_spacing=1.35`-ish ManimCE).
pub const DEFAULT_LINE_SPACING: f32 = 1.35;

/// Hasil layout text: glyph per karakter + metrik total.
#[derive(Debug, Clone)]
pub struct TextLayout {
    /// (ch, x, y) — posisi dalam UNIT SCENE (sudah dikali size).
    pub glyphs: Vec<(char, f32, f32)>,
    /// Lebar baris terpanjang (unit scene).
    pub width: f32,
    /// Tinggi total (unit scene) termasuk semua baris.
    pub height: f32,
    /// Jumlah baris.
    pub lines: usize,
    /// Ukuran em yang dipakai saat layout (untuk scaling glyph).
    pub size: f32,
    /// Line spacing yang dipakai (untuk center_offset).
    pub line_spacing: f32,
}

/// Layout string multi-baris. `size` = ukuran em dalam unit scene.
pub fn layout_text(s: &str, font: &dyn GlyphFont, size: f32) -> TextLayout {
    layout_text_with_spacing(s, font, size, DEFAULT_LINE_SPACING)
}

/// Layout dengan line spacing kustom (padanan `line_spacing=` ManimCE).
pub fn layout_text_with_spacing(
    s: &str,
    font: &dyn GlyphFont,
    size: f32,
    line_spacing: f32,
) -> TextLayout {
    let ls = line_spacing.max(0.5);
    let line_h = (font.ascent() + font.descent()).max(1.0) * ls;
    let mut glyphs = Vec::new();
    let mut max_line_w = 0.0f32;
    let mut cursor_x = 0.0f32;
    let mut line = 0usize;
    for ch in s.chars() {
        match ch {
            '\n' => {
                max_line_w = max_line_w.max(cursor_x);
                cursor_x = 0.0;
                line += 1;
            }
            ' ' => {
                cursor_x += font.advance(' ') * size;
            }
            '\t' => {
                cursor_x += font.advance(' ') * size * 4.0;
            }
            c => {
                let adv = font.advance(c).max(0.08) * size;
                // baseline baris: baris 0 di y=0, baris berikut turun
                let baseline_y = -(line as f32) * line_h * size;
                glyphs.push((c, cursor_x, baseline_y));
                cursor_x += adv;
            }
        }
    }
    max_line_w = max_line_w.max(cursor_x);
    let lines = (line + 1).max(1);
    // tinggi total: ascent baris pertama sampai descent baris terakhir
    let height =
        (lines as f32 - 1.0) * line_h * size + font.ascent() * size + font.descent() * size;
    TextLayout {
        glyphs,
        width: max_line_w,
        height,
        lines,
        size,
        line_spacing: ls,
    }
}

/// Konversi text layout menjadi VMobject (fill solid, satu VMobject).
pub fn text_vmobject(s: &str, font: &dyn GlyphFont, size: f32, color: Rgba) -> VMobject {
    let layout = layout_text(s, font, size);
    text_layout_to_vmobject(&layout, font, color)
}

/// Konversi TextLayout menjadi VMobject (fill solid, satu VMobject).
/// Glyph curves (em units) diskalakan dengan `layout.size` lalu
/// dipindahkan ke posisi hasil layout.
pub fn text_layout_to_vmobject(layout: &TextLayout, font: &dyn GlyphFont, color: Rgba) -> VMobject {
    let s = layout.size;
    let mut curves: Vec<CubicBezier> = Vec::new();
    for (ch, x, y) in &layout.glyphs {
        for c in font.curves(*ch) {
            let t = |p: Point3D| Point3D::new(p.x * s + x, p.y * s + y, 0.0);
            curves.push(CubicBezier {
                p0: t(c.p0),
                p1: t(c.p1),
                p2: t(c.p2),
                p3: t(c.p3),
            });
        }
    }
    let mut v = VMobject::new();
    v.set_from_curves(curves);
    v.fill_color = color;
    v.fill_opacity = 1.0;
    v.stroke_width = 0.0;
    v
}

/// Renderer text praktis: gabung font + konversi dalam satu panggilan.
#[derive(Clone)]
pub struct TextRenderer {
    font: Arc<dyn GlyphFont>,
    size: f32,
    line_spacing: f32,
}

impl TextRenderer {
    /// Dengan font sistem (TTF) + fallback builtin.
    pub fn with_default_font() -> Self {
        Self {
            font: Arc::new(MathFont::with_default_font()),
            size: DEFAULT_TEXT_SIZE,
            line_spacing: DEFAULT_LINE_SPACING,
        }
    }

    /// Font builtin geometris saja (deterministik — tests & WASM).
    pub fn builtin_only() -> Self {
        Self {
            font: Arc::new(MathFont::builtin_only()),
            size: DEFAULT_TEXT_SIZE,
            line_spacing: DEFAULT_LINE_SPACING,
        }
    }

    pub fn new(font: Arc<dyn GlyphFont>) -> Self {
        Self {
            font,
            size: DEFAULT_TEXT_SIZE,
            line_spacing: DEFAULT_LINE_SPACING,
        }
    }

    /// Custom font (padanan `font=` ManimCE) dengan fallback chain:
    /// font spec -> font default sistem -> builtin geometris.
    pub fn with_font(spec: &FontSpec) -> Self {
        Self::new(Arc::new(FontStack::from_spec(spec)))
    }

    /// Atur ukuran em (unit scene).
    pub fn with_size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Atur line spacing (padanan `line_spacing=` ManimCE).
    pub fn with_line_spacing(mut self, spacing: f32) -> Self {
        self.line_spacing = spacing.max(0.5);
        self
    }

    /// Render string multi-baris jadi VMobject.
    pub fn render(&self, s: &str, color: Rgba) -> VMobject {
        text_vmobject(s, &*self.font, self.size, color)
    }

    /// Render sebagai FAMILY: satu submobject per glyph — dipakai
    /// animasi Write agar huruf muncul berurutan.
    pub fn render_family(&self, s: &str, color: Rgba) -> VMobject {
        let layout = layout_text_with_spacing(s, &*self.font, self.size, self.line_spacing);
        let s_scale = layout.size;
        let children: Vec<VMobject> = layout
            .glyphs
            .iter()
            .map(|(ch, x, y)| {
                let mut v = VMobject::new();
                v.set_from_curves(
                    self.font
                        .curves(*ch)
                        .iter()
                        .map(|c| {
                            let t = |p: Point3D| {
                                Point3D::new(p.x * s_scale + x, p.y * s_scale + y, 0.0)
                            };
                            CubicBezier {
                                p0: t(c.p0),
                                p1: t(c.p1),
                                p2: t(c.p2),
                                p3: t(c.p3),
                            }
                        })
                        .collect(),
                );
                v.fill_color = color;
                v.fill_opacity = 1.0;
                v.stroke_width = 0.0;
                v
            })
            .collect();
        let mut parent = VMobject::vgroup(children);
        let (dx, dy) = layout.center_offset(&*self.font);
        parent.shift(Point3D::new(dx, dy, 0.0));
        parent
    }

    /// Layout saja (tanpa curves) — untuk positioning/ukuran.
    pub fn layout(&self, s: &str) -> TextLayout {
        layout_text_with_spacing(s, &*self.font, self.size, self.line_spacing)
    }

    /// Offset supaya hasil `render(s)` ter-center di origin.
    pub fn center_offset(&self, s: &str) -> (f32, f32) {
        let l = self.layout(s);
        l.center_offset(&*self.font)
    }
}

impl TextLayout {
    /// Offset supaya text ter-center di origin — dipakai sebelum shift
    /// VMobject. Butuh font untuk metrik ascent/descent.
    pub fn center_offset(&self, font: &dyn GlyphFont) -> (f32, f32) {
        let s = self.size;
        let line_h = (font.ascent() + font.descent()).max(1.0) * self.line_spacing * s;
        let top = font.ascent() * s;
        let bottom = -((self.lines as f32 - 1.0) * line_h + font.descent() * s);
        let dy = -(top + bottom) / 2.0;
        (-self.width / 2.0, dy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn renderer() -> TextRenderer {
        TextRenderer::builtin_only()
    }

    #[test]
    fn single_line_layout() {
        let r = renderer();
        let l = r.layout("abc");
        assert_eq!(l.glyphs.len(), 3);
        assert!(l.width > 0.0);
        assert_eq!(l.lines, 1);
        // x naik monoton
        assert!(l.glyphs[1].1 > l.glyphs[0].1);
        assert!(l.glyphs[2].1 > l.glyphs[1].1);
    }

    #[test]
    fn spaces_advance_but_no_glyph() {
        let r = renderer();
        let l = r.layout("a b");
        assert_eq!(l.glyphs.len(), 2, "spasi tidak jadi glyph");
        // jarak a -> b lebih jauh dari a -> a (karena ada advance spasi)
        let l2 = r.layout("ab");
        let gap_spaced = l.glyphs[1].1 - l.glyphs[0].1;
        let gap_tight = l2.glyphs[1].1 - l2.glyphs[0].1;
        assert!(gap_spaced > gap_tight);
    }

    #[test]
    fn multiline_stacks_downward() {
        let r = renderer();
        let l = r.layout("baris1\nbaris2");
        assert_eq!(l.lines, 2);
        assert_eq!(l.glyphs.len(), 12);
        // baseline baris kedua di bawah baris pertama
        let first_y = l.glyphs[0].2;
        let second_y = l.glyphs[6].2;
        assert!(second_y < first_y);
        assert!(l.height > 1.0);
    }

    #[test]
    fn text_vmobject_has_curves() {
        let r = renderer();
        let v = r.render("Hi", Rgba::WHITE);
        assert!(v.num_curves() > 0);
        assert!((v.fill_opacity - 1.0).abs() < 1e-6);
    }

    #[test]
    fn render_with_system_font_if_available() {
        let r = TextRenderer::with_default_font();
        let l = r.layout("Rust");
        assert_eq!(l.glyphs.len(), 4);
        let v = r.render("Rust", Rgba::WHITE);
        assert!(v.num_curves() > 0);
    }

    #[test]
    fn font_spec_fallback_renders() {
        // family tidak ada: fallback chain tetap menghasilkan glyph
        let spec = crate::font::FontSpec::new("NoSuchFontFamilyXYZ");
        let r = TextRenderer::with_font(&spec);
        let v = r.render("Hi", Rgba::WHITE);
        assert!(v.num_curves() > 0, "fallback chain harus merender");
    }

    #[test]
    fn line_spacing_affects_layout() {
        let r = TextRenderer::builtin_only().with_line_spacing(2.0);
        let loose = r.layout("a\nb");
        let tight = TextRenderer::builtin_only()
            .with_line_spacing(1.0)
            .layout("a\nb");
        let dy_loose = loose.glyphs[0].2 - loose.glyphs[1].2;
        let dy_tight = tight.glyphs[0].2 - tight.glyphs[1].2;
        assert!(dy_loose > dy_tight, "spacing besar = baris lebih renggang");
    }
}
