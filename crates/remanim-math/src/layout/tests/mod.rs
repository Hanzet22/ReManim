//! Test layout (bagian 1). (Dipecah dari layout.rs — verbatim.)

mod b;

use super::*;

use super::*;
use crate::glyphfont::BuiltinStrokeFont;
use crate::node::MathNode;
use crate::node::SymbolClass;

fn glyph(ch: char) -> MathNode {
    MathNode::Symbol {
        ch,
        class: SymbolClass::Letter,
    }
}

#[test]
fn simple_row_advances() {
    let f = BuiltinStrokeFont;
    let n = MathNode::Row(vec![glyph('1'), glyph('+'), glyph('2')]);
    let l = layout(&n, &f, 1.0);
    assert!(l.glyph_count() == 3);
    assert!(l.width > 1.0, "width = {}", l.width);
    // glyph kedua lebih kanan dari yang pertama
    if let [LayoutElem::Glyph { x: x0, .. }, LayoutElem::Glyph { x: x1, .. }, ..] =
        l.elems.as_slice()
    {
        assert!(x1 > x0);
    }
}

#[test]
fn frac_geometry() {
    let f = BuiltinStrokeFont;
    let n = MathNode::Frac {
        num: Box::new(glyph('1')),
        den: Box::new(glyph('2')),
    };
    let l = layout(&n, &f, 1.0);
    assert_eq!(l.glyph_count(), 2);
    let rules = l
        .elems
        .iter()
        .filter(|e| matches!(e, LayoutElem::Rule { .. }))
        .count();
    assert_eq!(rules, 1, "frac harus punya 1 rule (bar)");
    // baseline num di atas baseline den
    let ys: Vec<f32> = l
        .elems
        .iter()
        .filter_map(|e| match e {
            LayoutElem::Glyph { y, .. } => Some(*y),
            _ => None,
        })
        .collect();
    assert_eq!(ys.len(), 2);
    assert!(ys[0] > ys[1], "num harus di atas den");
    assert!(l.ascent > 0.7 && l.descent > 0.2);
}

#[test]
fn sqrt_has_radical_polyline() {
    let f = BuiltinStrokeFont;
    let n = MathNode::Sqrt {
        body: Box::new(glyph('4')),
    };
    let l = layout(&n, &f, 1.0);
    let poly = l
        .elems
        .iter()
        .any(|e| matches!(e, LayoutElem::Polyline { .. }));
    assert!(poly, "sqrt harus punya radical polyline");
}

#[test]
fn sup_shifted_up_and_smaller() {
    let f = BuiltinStrokeFont;
    let n = MathNode::Sup {
        base: Box::new(glyph('x')),
        sup: Box::new(glyph('2')),
    };
    let l = layout(&n, &f, 1.0);
    let ys: Vec<f32> = l
        .elems
        .iter()
        .filter_map(|e| match e {
            LayoutElem::Glyph { y, .. } => Some(*y),
            _ => None,
        })
        .collect();
    let sizes: Vec<f32> = l
        .elems
        .iter()
        .filter_map(|e| match e {
            LayoutElem::Glyph { size, .. } => Some(*size),
            _ => None,
        })
        .collect();
    assert_eq!(ys.len(), 2);
    assert!(ys[1] > 0.0, "sup harus di atas baseline");
    assert!((sizes[1] - SCRIPT_SCALE).abs() < 1e-6, "sup dikecilkan");
}

#[test]
fn binom_layout_parens_and_stack() {
    let f = BuiltinStrokeFont;
    let n = MathNode::Binom {
        top: Box::new(glyph('n')),
        bottom: Box::new(glyph('k')),
    };
    let l = layout(&n, &f, 1.0);
    let parens = l
        .elems
        .iter()
        .filter(|e| matches!(e, LayoutElem::Paren { .. }))
        .count();
    assert_eq!(parens, 2, "binom harus punya 2 kurung");
    assert_eq!(l.glyph_count(), 2);
    // baseline top di atas baseline bottom
    let ys: Vec<f32> = l
        .elems
        .iter()
        .filter_map(|e| match e {
            LayoutElem::Glyph { y, .. } => Some(*y),
            _ => None,
        })
        .collect();
    assert_eq!(ys.len(), 2);
    assert!(ys[0] > ys[1], "top harus di atas bottom");
}

#[test]
fn italic_flag_for_letters_only() {
    let f = BuiltinStrokeFont;
    // huruf math -> italic; angka & operator -> upright
    let n = MathNode::Row(vec![
        MathNode::Symbol {
            ch: 'x',
            class: SymbolClass::Letter,
        },
        MathNode::Symbol {
            ch: '1',
            class: SymbolClass::Digit,
        },
    ]);
    let l = layout(&n, &f, 1.0);
    let flags: Vec<bool> = l
        .elems
        .iter()
        .filter_map(|e| match e {
            LayoutElem::Glyph { italic, .. } => Some(*italic),
            _ => None,
        })
        .collect();
    assert_eq!(flags, vec![true, false]);
}

#[test]
fn op_spacing_applied() {
    let f = BuiltinStrokeFont;
    let row = MathNode::Row(vec![glyph('1'), glyph('+'), glyph('2')]);
    let with_op = layout(&row, &f, 1.0);
    let tight = MathNode::Row(vec![glyph('1'), glyph('2')]);
    let no_op = layout(&tight, &f, 1.0);
    // 1+2 = adv(1) + OP + adv(+) + OP + adv(2) — lebih lebar dari 1+2 tanpa op
    let adv = f.advance('1') + f.advance('2');
    assert!(with_op.width > no_op.width.min(adv));
    assert!(with_op.width >= adv + 2.0 * OP_SPACE - 0.01);
}
