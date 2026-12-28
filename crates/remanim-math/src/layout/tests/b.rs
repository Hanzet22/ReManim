//! Test layout (bagian 2). (Dipecah dari layout.rs — verbatim.)

use super::*;

// ------------------------------------------------------------------
// Matrix layout
// ------------------------------------------------------------------

fn cell(ch: char) -> MathNode {
    MathNode::Row(vec![MathNode::Symbol {
        ch,
        class: SymbolClass::Digit,
    }])
}

fn delim_parens(l: &Layout) -> usize {
    l.elems
        .iter()
        .filter(|e| matches!(e, LayoutElem::Paren { .. }))
        .count()
}

fn delim_polylines(l: &Layout) -> usize {
    l.elems
        .iter()
        .filter(|e| matches!(e, LayoutElem::Polyline { .. }))
        .count()
}

#[test]
fn matrix_layout_grid_and_parens() {
    let f = BuiltinStrokeFont;
    let n = MathNode::Matrix {
        rows: vec![vec![cell('1'), cell('2')], vec![cell('3'), cell('4')]],
        delim: crate::node::MatrixDelim::Paren,
    };
    let l = layout(&n, &f, 1.0);
    // 4 glyph cell + 2 paren tinggi
    assert_eq!(l.glyph_count(), 4);
    assert_eq!(delim_parens(&l), 2, "pmatrix = 2 paren");
    // matriks lebih tinggi dari satu baris biasa
    let single = layout(&cell('1'), &f, 1.0);
    assert!(l.ascent + l.descent > single.ascent + single.descent);
    // lebar >= 2 kolom + gap
    assert!(l.width > 1.2);
}

#[test]
fn matrix_column_alignment() {
    let f = BuiltinStrokeFont;
    let n = MathNode::Matrix {
        rows: vec![vec![cell('1')], vec![cell('2'), cell('3')]],
        delim: crate::node::MatrixDelim::None,
    };
    let l = layout(&n, &f, 1.0);
    assert_eq!(l.glyph_count(), 3);
    assert_eq!(delim_parens(&l), 0, "matrix polos tanpa delim");
    // kolom 0 rata: glyph '1' dan '2' (cell kolom pertama) harus
    // punya x yang sama setelah centering
    let xs: Vec<f32> = l
        .elems
        .iter()
        .filter_map(|e| match e {
            LayoutElem::Glyph { x, .. } => Some(*x),
            _ => None,
        })
        .collect();
    assert_eq!(xs.len(), 3);
    // baris beda: y '1' di atas y '2'/'3'
    let ys: Vec<f32> = l
        .elems
        .iter()
        .filter_map(|e| match e {
            LayoutElem::Glyph { y, .. } => Some(*y),
            _ => None,
        })
        .collect();
    assert!(ys[0] > ys[1] && ys[0] > ys[2], "baris pertama di atas");
}

#[test]
fn matrix_bracket_and_cases() {
    let f = BuiltinStrokeFont;
    let b = MathNode::Matrix {
        rows: vec![vec![cell('1')]],
        delim: crate::node::MatrixDelim::Bracket,
    };
    let lb = layout(&b, &f, 1.0);
    assert!(delim_polylines(&lb) >= 2, "bracket = poliline");
    let c = MathNode::Matrix {
        rows: vec![vec![cell('1'), cell('2')]],
        delim: crate::node::MatrixDelim::Cases,
    };
    let lc = layout(&c, &f, 1.0);
    assert!(delim_polylines(&lc) >= 1, "cases punya brace kiri");
    // cases tanpa delim kanan: tidak ada Paren
    assert_eq!(delim_parens(&lc), 0);
}

#[test]
fn matrix_3x3_sizes() {
    let f = BuiltinStrokeFont;
    let mut rows = Vec::new();
    for ch in ['1', '2', '3'] {
        rows.push(vec![cell(ch), cell(ch), cell(ch)]);
    }
    let n = MathNode::Matrix {
        rows,
        delim: crate::node::MatrixDelim::Bracket,
    };
    let l = layout(&n, &f, 1.0);
    assert_eq!(l.glyph_count(), 9);
    // lebar 3 kolom > lebar 1 kolom * 2
    let one = layout(&cell('1'), &f, 1.0);
    assert!(l.width > one.width * 2.0);
}

// ------------------------------------------------------------------
// Root & Over layout
// ------------------------------------------------------------------

#[test]
fn root_layout_has_radical_and_index() {
    let f = BuiltinStrokeFont;
    let n = MathNode::Root {
        body: Box::new(cell('8')),
        index: Box::new(MathNode::Row(vec![MathNode::Symbol {
            ch: '3',
            class: SymbolClass::Digit,
        }])),
    };
    let l = layout(&n, &f, 1.0);
    assert_eq!(l.glyph_count(), 2, "index + body");
    assert!(delim_polylines(&l) >= 1, "radical polyline");
    // index lebih kecil dari body
    let sizes: Vec<f32> = l
        .elems
        .iter()
        .filter_map(|e| match e {
            LayoutElem::Glyph { size, .. } => Some(*size),
            _ => None,
        })
        .collect();
    assert!((sizes[0] - 0.6).abs() < 1e-5, "index 0.6em: {sizes:?}");
}

#[test]
fn over_layout_places_mark_above() {
    let f = BuiltinStrokeFont;
    let n = MathNode::Over {
        base: Box::new(MathNode::Row(vec![MathNode::Symbol {
            ch: 'x',
            class: SymbolClass::Letter,
        }])),
        mark: '^',
        label: None,
    };
    let l = layout(&n, &f, 1.0);
    assert_eq!(l.glyph_count(), 2, "base + mark");
    let ys: Vec<f32> = l
        .elems
        .iter()
        .filter_map(|e| match e {
            LayoutElem::Glyph { y, .. } => Some(*y),
            _ => None,
        })
        .collect();
    // mark di atas baseline, base di baseline
    let (base_y, mark_y) = if ys[0] > ys[1] {
        (ys[1], ys[0])
    } else {
        (ys[0], ys[1])
    };
    assert!(base_y.abs() < 1e-6, "base di baseline: {ys:?}");
    assert!(mark_y > base_y, "mark di atas base: {ys:?}");
}

// ------------------------------------------------------------------
// Dekorasi: brace, rule, box, phantom
// ------------------------------------------------------------------

use crate::node::{
    MARK_BOXED, MARK_HPHANTOM, MARK_OVERBRACE, MARK_OVERLINE_RULE, MARK_PHANTOM,
    MARK_UNDERBRACE, MARK_UNDERLINE_RULE,
};

fn deco(base: MathNode, mark: char, label: Option<MathNode>) -> MathNode {
    MathNode::Over {
        base: Box::new(base),
        mark,
        label: label.map(Box::new),
    }
}

fn poly_pts(l: &Layout) -> Vec<(f32, f32)> {
    l.elems
        .iter()
        .flat_map(|e| match e {
            LayoutElem::Polyline { pts, .. } => pts.clone(),
            _ => Vec::new(),
        })
        .collect()
}

fn glyph_ys(l: &Layout) -> Vec<f32> {
    l.elems
        .iter()
        .filter_map(|e| match e {
            LayoutElem::Glyph { y, .. } => Some(*y),
            _ => None,
        })
        .collect()
}

#[test]
fn overbrace_layout_polyline_and_label_above() {
    let f = BuiltinStrokeFont;
    let base = MathNode::Row(vec![glyph('a'), glyph('+'), glyph('b')]);
    let n = deco(base, MARK_OVERBRACE, Some(glyph('c')));
    let l = layout(&n, &f, 1.0);
    let pts = poly_pts(&l);
    assert!(!pts.is_empty(), "overbrace menghasilkan poliline");
    assert_eq!(pts.len(), 7, "brace poliline 7 titik (dengan nub)");
    let poly_y = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max);
    // label (glyph 'c') di atas garis brace; brace di atas baseline
    let ys = glyph_ys(&l);
    assert_eq!(ys.len(), 4, "3 glyph base + 1 label");
    let label_y = ys.iter().copied().fold(f32::MIN, f32::max);
    assert!(label_y > poly_y, "label di atas brace: ys={ys:?} poly={poly_y}");
    assert!(l.ascent > 0.9, "ascent bertambah oleh brace+label");
}

#[test]
fn underbrace_below_with_label() {
    let f = BuiltinStrokeFont;
    let base = MathNode::Row(vec![glyph('a'), glyph('b')]);
    let n = deco(base, MARK_UNDERBRACE, Some(glyph('k')));
    let l = layout(&n, &f, 1.0);
    let pts = poly_pts(&l);
    let poly_min_y = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min);
    assert!(poly_min_y < 0.0, "brace di bawah baseline: {pts:?}");
    let ys = glyph_ys(&l);
    assert_eq!(ys.len(), 3, "2 glyph base + 1 label");
    // glyph base di baseline (y=0), label paling bawah
    let label_y = ys.iter().copied().fold(f32::MAX, f32::min);
    assert!(label_y < poly_min_y, "label di bawah brace");
    assert!(l.descent > 0.4, "descent bertambah oleh brace+label");
}

#[test]
fn overline_and_underline_rules() {
    let f = BuiltinStrokeFont;
    let base = MathNode::Row(vec![glyph('x')]);
    let ol = layout(&deco(base.clone(), MARK_OVERLINE_RULE, None), &f, 1.0);
    let pts = poly_pts(&ol);
    assert_eq!(pts.len(), 2, "overline = garis lurus");
    assert!(pts[0].1 > 0.6, "overline di atas glyph: {pts:?}");
    // lebar garis = lebar base
    let dx = (pts[1].0 - pts[0].0).abs();
    assert!(dx > 0.3, "garis selebar base: {pts:?}");

    let ul = layout(&deco(base, MARK_UNDERLINE_RULE, None), &f, 1.0);
    let pts = poly_pts(&ul);
    assert_eq!(pts.len(), 2, "underline = garis lurus");
    assert!(pts[0].1 < 0.0, "underline di bawah baseline: {pts:?}");
}

#[test]
fn boxed_border_four_rules() {
    let f = BuiltinStrokeFont;
    let base = MathNode::Row(vec![glyph('x')]);
    let plain = layout(&base.clone(), &f, 1.0);
    let l = layout(&deco(base, MARK_BOXED, None), &f, 1.0);
    let rules: Vec<(f32, f32, f32, f32)> = l
        .elems
        .iter()
        .filter_map(|e| match e {
            LayoutElem::Rule { x, y, w, h } => Some((*x, *y, *w, *h)),
            _ => None,
        })
        .collect();
    assert_eq!(rules.len(), 4, "border kotak = 4 rule, dapat {rules:?}");
    assert!(l.width > plain.width, "kotak lebih lebar dari base");
    assert!(l.ascent > plain.ascent && l.descent > plain.descent);
    // glyph base tetap digambar
    assert_eq!(l.glyph_count(), 1);
}

#[test]
fn phantom_reserves_space_without_glyph() {
    let f = BuiltinStrokeFont;
    let content = MathNode::Row(vec![glyph('a'), glyph('+'), glyph('b')]);
    let plain = layout(&content, &f, 1.0);
    // \phantom di depan: lebar bertambah, jumlah glyph tetap
    let n = MathNode::Row(vec![
        deco(content.clone(), MARK_PHANTOM, None),
        content.clone(),
    ]);
    let l = layout(&n, &f, 1.0);
    assert_eq!(l.glyph_count(), 3, "phantom tidak menambah glyph");
    assert!(
        l.width > plain.width + 0.8,
        "phantom menambah lebar: {} vs {}",
        l.width,
        plain.width
    );
    // \hphantom: lebar dicadangkan, tinggi nol
    let hp = layout(&deco(content, MARK_HPHANTOM, None), &f, 1.0);
    assert!(hp.width > 0.8, "hphantom cadangkan lebar");
    assert_eq!(hp.ascent, 0.0);
    assert_eq!(hp.descent, 0.0);
    assert_eq!(hp.elems.len(), 0, "hphantom tanpa elemen tergambar");
}

// ------------------------------------------------------------------
// Alignment matrix (representasi (a): grid center per kolom)
// ------------------------------------------------------------------

#[test]
fn align_matrix_centered_no_delim() {
    let f = BuiltinStrokeFont;
    let n = MathNode::Matrix {
        rows: vec![vec![cell('1'), cell('2')], vec![cell('3'), cell('4')]],
        delim: crate::node::MatrixDelim::None,
    };
    let l = layout(&n, &f, 1.0);
    assert_eq!(delim_parens(&l), 0, "align tanpa delimiter");
    assert_eq!(delim_polylines(&l), 0);
    assert_eq!(l.glyph_count(), 4);
    // dua baris: lebih tinggi dari satu baris tunggal
    let single = layout(&cell('1'), &f, 1.0);
    assert!(l.ascent + l.descent > (single.ascent + single.descent) * 1.5);
    // kolom 0 di-center: glyph '1' dan '3' (lebar sama) x-nya identik
    let xs: Vec<f32> = l
        .elems
        .iter()
        .filter_map(|e| match e {
            LayoutElem::Glyph { x, .. } => Some(*x),
            _ => None,
        })
        .collect();
    assert_eq!(xs.len(), 4);
    assert!((xs[0] - xs[2]).abs() < 1e-5, "kolom 0 rata tengah: {xs:?}");
}

// ------------------------------------------------------------------
// Bold flag pada glyph
// ------------------------------------------------------------------

#[test]
fn bold_flag_on_glyph() {
    let f = BuiltinStrokeFont;
    let n = MathNode::Row(vec![
        MathNode::Symbol {
            ch: 'x',
            class: SymbolClass::BoldLetter,
        },
        MathNode::Symbol {
            ch: '1',
            class: SymbolClass::BoldDigit,
        },
        MathNode::Symbol {
            ch: 'y',
            class: SymbolClass::Letter,
        },
    ]);
    let l = layout(&n, &f, 1.0);
    let flags: Vec<(bool, bool)> = l
        .elems
        .iter()
        .filter_map(|e| match e {
            LayoutElem::Glyph { italic, bold, .. } => Some((*italic, *bold)),
            _ => None,
        })
        .collect();
    assert_eq!(flags, vec![(false, true), (false, true), (true, false)]);
}
