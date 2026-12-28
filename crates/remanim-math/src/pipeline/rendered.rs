//! impl RenderedMath: konversi layout -> VMobject family.
//! (Dipecah dari pipeline.rs — perilaku verbatim.)

use super::{BOLD_OFFSET, ITALIC_SHEAR_DEG, RADIAL_SCALE_PX, MathSource, RenderedMath};
use crate::layout::LayoutElem;
use crate::error::MathError;
use crate::layout::Layout;
use super::curves::{map_curve, paren_curve, rect_curves, straight_curve};
use remanim_core::bezier::CubicBezier;
use remanim_core::mobject::{Rgba, VMobject};
use remanim_core::point::Point3D;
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
                    bold,
                } => {
                    let shear = if *italic {
                        ITALIC_SHEAR_DEG.to_radians().tan()
                    } else {
                        0.0
                    };
                    for c in self.font.curves(*ch) {
                        fill_curves.push(map_curve(c, *size, *x, *y, shear));
                    }
                    if *bold {
                        // fake bold (double strike): salin outline dengan
                        // offset tipis supaya stroke terlihat lebih tebal
                        for c in self.font.curves(*ch) {
                            fill_curves.push(map_curve(c, *size, *x + BOLD_OFFSET * size, *y, shear));
                        }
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
                    bold,
                } => {
                    let shear = if *italic {
                        ITALIC_SHEAR_DEG.to_radians().tan()
                    } else {
                        0.0
                    };
                    let mut curves: Vec<CubicBezier> = self
                        .font
                        .curves(*ch)
                        .iter()
                        .map(|c| map_curve(*c, *size, *x, *y, shear))
                        .collect();
                    if *bold {
                        // fake bold (double strike)
                        curves.extend(
                            self.font
                                .curves(*ch)
                                .iter()
                                .map(|c| map_curve(*c, *size, *x + BOLD_OFFSET * size, *y, shear)),
                        );
                    }
                    let mut v = VMobject::new();
                    v.set_from_curves(curves);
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
