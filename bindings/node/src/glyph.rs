//! Bindings counter struktur math (LaTeX/MathML glyph + matriks).
//! (Dipecah dari lib.rs — verbatim.)

use napi::bindgen_prelude::Result;
use napi_derive::napi;
use super::napi_err;

fn glyph_count_of(node: &remanim_math::MathNode) -> u32 {
    use remanim_math::MathNode;
    match node {
        MathNode::Row(items) => items.iter().map(glyph_count_of).sum(),
        MathNode::Symbol { .. } => 1,
        MathNode::Frac { num, den } => glyph_count_of(num) + glyph_count_of(den) + 1, // +1 bar
        MathNode::Sqrt { body } => glyph_count_of(body) + 1,                          // +1 radical
        MathNode::Root { body, index } => glyph_count_of(body) + glyph_count_of(index) + 1,
        MathNode::Over { base, .. } => glyph_count_of(base) + 1,
        MathNode::Sub { base, sub } => glyph_count_of(base) + glyph_count_of(sub),
        MathNode::Sup { base, sup } => glyph_count_of(base) + glyph_count_of(sup),
        MathNode::SubSup { base, sub, sup } => {
            glyph_count_of(base) + glyph_count_of(sub) + glyph_count_of(sup)
        }
        MathNode::Binom { top, bottom } => {
            glyph_count_of(top) + glyph_count_of(bottom) + 2 // 2 paren
        }
        MathNode::Matrix { rows, delim } => {
            let cells: u32 = rows
                .iter()
                .map(|r| r.iter().map(glyph_count_of).sum::<u32>())
                .sum();
            let parens = match delim {
                remanim_math::MatrixDelim::None => 0,
                remanim_math::MatrixDelim::Cases => 1,
                _ => 2,
            };
            cells + parens
        }
        MathNode::Space(_) => 0,
    }
}

/// Hitung glyph/elemen layout formula LaTeX (pakai subset parser bawaan,
/// deterministik tanpa font sistem). Error bila parse gagal.
#[napi]
pub fn latex_glyph_count(tex: String) -> Result<u32> {
    let node = remanim_math::latex::parse(&tex).map_err(|e| napi_err(format!("LaTeX: {e}")))?;
    Ok(glyph_count_of(&node))
}

/// Hitung glyph/elemen markup MathML.
#[napi]
pub fn mathml_glyph_count(mathml: String) -> Result<u32> {
    let node =
        remanim_math::mathml::parse(&mathml).map_err(|e| napi_err(format!("MathML: {e}")))?;
    Ok(glyph_count_of(&node))
}

/// Info struktur matriks LaTeX pertama: `[rows, cols, delim]`.
/// delim: 0 = none, 1 = paren, 2 = bracket, 3 = brace, 4 = cases, 5 = bar.
/// `null` bila tidak ada environment matriks.
#[napi]
pub fn latex_matrix_info(tex: String) -> Result<Option<Vec<i32>>> {
    let node = remanim_math::latex::parse(&tex).map_err(|e| napi_err(format!("LaTeX: {e}")))?;
    fn find_matrix(node: &remanim_math::MathNode) -> Option<&remanim_math::MathNode> {
        use remanim_math::MathNode;
        match node {
            MathNode::Matrix { .. } => Some(node),
            MathNode::Row(items) => items.iter().find_map(find_matrix),
            _ => None,
        }
    }
    let m = find_matrix(&node);
    Ok(m.map(|node| {
        if let remanim_math::MathNode::Matrix { rows, delim } = node {
            let d = match delim {
                remanim_math::MatrixDelim::None => 0,
                remanim_math::MatrixDelim::Paren => 1,
                remanim_math::MatrixDelim::Bracket => 2,
                remanim_math::MatrixDelim::Brace => 3,
                remanim_math::MatrixDelim::Cases => 4,
                remanim_math::MatrixDelim::Bar => 5,
            };
            vec![
                rows.len() as i32,
                rows.iter().map(|r| r.len()).max().unwrap_or(0) as i32,
                d,
            ]
        } else {
            unreachable!()
        }
    }))
}
