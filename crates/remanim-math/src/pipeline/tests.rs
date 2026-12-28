//! Test pipeline math. (Dipecah dari pipeline.rs — verbatim.)

use super::*;
use crate::layout::LayoutElem;
use remanim_core::mobject::Rgba;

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

#[test]
fn align_env_full_pipeline() {
    let r = renderer();
    let m = r
        .render(&MathSource::Latex(
            r"\begin{align} f(x) &= x^2 \\ g(x) &= 2x \end{align}".to_string(),
        ))
        .expect("parse align gagal");
    assert!(m.layout.glyph_count() > 6, "2 baris rumus: banyak glyph");
    let vms = m.to_vmobjects(Rgba::WHITE);
    assert!(!vms.is_empty());
    // width sudah dalam unit scene (font_size 0.6 em)
    assert!(m.layout.width > 2.0, "align lebar: {}", m.layout.width);
}

#[test]
fn decorations_full_pipeline() {
    let r = renderer();
    let m = r
        .render(&MathSource::Latex(
            r"\overbrace{a+b}^{c} + \underline{x} + \boxed{y}".to_string(),
        ))
        .expect("parse dekorasi gagal");
    let polys = m
        .layout
        .elems
        .iter()
        .filter(|e| matches!(e, LayoutElem::Polyline { .. }))
        .count();
    assert!(polys >= 2, "overbrace + underline = poliline: {polys}");
    let rules = m
        .layout
        .elems
        .iter()
        .filter(|e| matches!(e, LayoutElem::Rule { .. }))
        .count();
    assert_eq!(rules, 4, "boxed = 4 rule border");
    let vms = m.to_vmobjects(Rgba::WHITE);
    assert!(!vms.is_empty());
}

#[test]
fn phantom_no_glyph_in_layout() {
    let r = renderer();
    let m = r
        .render(&MathSource::Latex(r"a\phantom{xyz}b".to_string()))
        .expect("parse phantom gagal");
    assert_eq!(m.layout.glyph_count(), 2, "hanya a dan b");
    let plain = renderer()
        .render(&MathSource::Latex("ab".to_string()))
        .unwrap();
    assert!(
        m.layout.width > plain.layout.width + 0.8,
        "phantom menambah lebar: {} vs {}",
        m.layout.width,
        plain.layout.width
    );
}

#[test]
fn bold_glyph_double_strike() {
    let r = renderer();
    let bold = r
        .render(&MathSource::Latex(r"\mathbf{x}".to_string()))
        .expect("mathbf gagal");
    let plain = r
        .render(&MathSource::Latex("x".to_string()))
        .expect("x gagal");
    let count = |l: &RenderedMath| -> usize {
        l.to_vmobjects(Rgba::WHITE)
            .iter()
            .map(|v| v.num_curves())
            .sum()
    };
    assert!(count(&bold) > count(&plain), "bold = kurva ganda");
}
