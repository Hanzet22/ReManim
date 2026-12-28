//! Test environment matriks/alignment. (Dipecah — verbatim.)

use super::*;
use crate::node::{MathNode, MatrixDelim};

#[test]
fn matrix_2x2_plain() {
    let (rows, delim) = matrix_of(r"\begin{matrix} a & b \\ c & d \end{matrix}");
    assert_eq!(delim, MatrixDelim::None);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].len(), 2, "2 cell per baris");
    assert_eq!(rows[1].len(), 2);
    // cell pertama = Row berisi Symbol a
    match &rows[0][0] {
        MathNode::Row(inner) => assert!(matches!(inner[0], MathNode::Symbol { ch: 'a', .. })),
        other => panic!("cell harus Row, dapat {other:?}"),
    }
}

#[test]
fn pmatrix_delim() {
    let (rows, delim) = matrix_of(r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}");
    assert_eq!(delim, MatrixDelim::Paren);
    assert_eq!(rows.len(), 2);
}

#[test]
fn bmatrix_and_cases() {
    let (_, d1) = matrix_of(r"\begin{bmatrix} x \end{bmatrix}");
    let (_, d2) = matrix_of(r"\begin{cases} x \\ y \end{cases}");
    let (_, d3) = matrix_of(r"\begin{vmatrix} a \\ b \end{vmatrix}");
    assert_eq!(d1, MatrixDelim::Bracket);
    assert_eq!(d2, MatrixDelim::Cases);
    assert_eq!(d3, MatrixDelim::Bar);
}

#[test]
fn matrix_single_row_no_backslash() {
    let (rows, _) = matrix_of(r"\begin{matrix} 1 & 2 & 3 \end{matrix}");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].len(), 3, "3 cell");
}

#[test]
fn matrix_with_frac_cells() {
    let (rows, _) = matrix_of(r"\begin{pmatrix} \frac{1}{2} & b \\ \sqrt{c} & d \end{pmatrix}");
    assert_eq!(rows.len(), 2);
    // cell = Row berisi node cell — frac di dalam Row
    match &rows[0][0] {
        MathNode::Row(inner) => assert!(matches!(inner[0], MathNode::Frac { .. })),
        other => panic!("cell harus Row, dapat {other:?}"),
    }
    match &rows[1][0] {
        MathNode::Row(inner) => assert!(matches!(inner[0], MathNode::Sqrt { .. })),
        other => panic!("cell harus Row, dapat {other:?}"),
    }
}

#[test]
fn matrix_unmatched_end_errors() {
    let err = parse(r"\begin{matrix} a \end{pmatrix}").unwrap_err();
    assert!(err.message.contains("tidak cocok"), "err = {err}");
    let err2 = parse(r"\begin{matrix} a").unwrap_err();
    assert!(err2.message.contains("\\end"), "err2 = {err2}");
}

#[test]
fn unknown_env_errors() {
    let err = parse(r"\begin{tabular} a \end{tabular}").unwrap_err();
    assert!(err.message.contains("belum didukung"), "err = {err}");
}

// ------------------------------------------------------------------
// Environment alignment (align / aligned / gather / gathered)
// ------------------------------------------------------------------

#[test]
fn align_env_parses_to_matrix() {
    let (rows, delim) = matrix_of(r"\begin{align} f(x) &= x^2 \\ g(x) &= 2x \end{align}");
    assert_eq!(delim, MatrixDelim::None, "align tanpa delimiter");
    assert_eq!(rows.len(), 2, "2 baris");
    assert_eq!(rows[0].len(), 2, "2 kolom (anchor &)");
    assert_eq!(rows[1].len(), 2);
}

#[test]
fn alignment_env_variants() {
    for src in [
        r"\begin{aligned} a &= 1 \end{aligned}",
        r"\begin{align*} a &= 1 \end{align*}",
        r"\begin{gather} a \\ b \end{gather}",
        r"\begin{gather*} a \\ b \end{gather*}",
        r"\begin{gathered} a \\ b \end{gathered}",
    ] {
        let (rows, delim) = matrix_of(src);
        assert_eq!(delim, MatrixDelim::None, "{src}");
        assert!(!rows.is_empty(), "{src} punya baris");
    }
    // gather: satu kolom per baris
    let (rows, _) = matrix_of(r"\begin{gather} a \\ b \end{gather}");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].len(), 1);
    assert_eq!(rows[1].len(), 1);
}

#[test]
fn align_nested_inside_row() {
    // aligned di dalam formula biasa (nested di Row)
    let n = parse(r"x + \begin{aligned} a &= 1 \\ b &= 2 \end{aligned}").unwrap();
    match n {
        MathNode::Row(items) => {
            assert_eq!(items.len(), 3, "x, +, Matrix");
            assert!(matches!(items[2], MathNode::Matrix { .. }), "aligned nested");
        }
        _ => panic!("harus Row"),
    }
    // juga di dalam group {..}
    let n2 = parse(r"{\begin{gathered} a \end{gathered}}").unwrap();
    match n2 {
        MathNode::Row(items) => match &items[0] {
            MathNode::Row(inner) => {
                assert!(matches!(inner[0], MathNode::Matrix { .. }));
            }
            other => panic!("group harus Row, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
}

#[test]
fn align_unterminated_error_position() {
    let src = r"\begin{align} f(x) &= x^2";
    let err = parse(src).unwrap_err();
    assert!(err.message.contains("\\end"), "err = {err}");
    assert!(err.position.is_some(), "posisi error diketahui");
    assert!(err.position.unwrap_or(0) >= 4);
    // \end tidak cocok
    let err2 = parse(r"\begin{align*} a \end{gather*}").unwrap_err();
    assert!(err2.message.contains("tidak cocok"), "err2 = {err2}");
}

#[test]
fn align_empty_anchor_cell_keeps_column() {
    // `&` di awal (anchor kosong): kolom tetap terstruktur
    let (rows, _) = matrix_of(r"\begin{aligned} & x \\ & y \end{aligned}");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].len(), 2, "Space(0) + x");
    assert_eq!(rows[1].len(), 2);
    assert!(matches!(rows[0][0], MathNode::Space(_)));
}
