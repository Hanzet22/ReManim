//! Helper layout: polyline bracket/brace, spacing, sub-layout.
//! (Dipecah dari layout.rs — perilaku verbatim.)

use super::{layout, Layout, LayoutElem};
use crate::glyphfont::GlyphFont;
use crate::node::MathNode;

/// Poliline kurung siku `[` (left) atau `]` (right).
pub(super) fn bracket_polyline(x: f32, bottom: f32, h: f32, tick: f32, left: bool) -> LayoutElem {
    let top = bottom + h;
    let dx = if left { tick } else { -tick };
    LayoutElem::Polyline {
        pts: vec![(x + dx, bottom), (x, bottom), (x, top), (x + dx, top)],
        thickness: 0.05 * h.max(0.5),
    }
}

/// Poliline kurung kurawal stylized `{` / `}` (garis + nub tengah).
pub(super) fn brace_polyline(x: f32, bottom: f32, h: f32, tick: f32, left: bool) -> LayoutElem {
    let top = bottom + h;
    let mid = bottom + h / 2.0;
    let dx = if left { tick } else { -tick };
    let nub = 0.06 * h.max(0.5);
    LayoutElem::Polyline {
        pts: vec![
            (x + dx, bottom),
            (x, bottom),
            (x, mid - nub),
            (x + dx, mid),
            (x, mid + nub),
            (x, top),
            (x + dx, top),
        ],
        thickness: 0.05 * h.max(0.5),
    }
}

/// Poliline kurawal HORIZONTAL (overbrace/underbrace): garis sepanjang
/// `w` pada ketinggian `y` dengan nub tengah yang menunjuk ke arah base.
/// `above = true` → brace di atas base, nub mengarah ke bawah.
pub(super) fn hbrace_polyline(x: f32, y: f32, w: f32, size: f32, above: bool) -> LayoutElem {
    let tick = 0.10 * w.max(0.5);
    let nub = 0.14 * size;
    let dir: f32 = if above { -1.0 } else { 1.0 };
    let mid = x + w / 2.0;
    LayoutElem::Polyline {
        pts: vec![
            (x, y),
            (x + tick, y),
            (mid - nub, y),
            (mid, y + dir * nub),
            (mid + nub, y),
            (x + w - tick, y),
            (x + w, y),
        ],
        thickness: 0.05 * size,
    }
}

/// Apakah char accent combining Unicode (dirancang nol-advance).
pub(super) fn is_combining(ch: char) -> bool {
    let u = ch as u32;
    (0x0300..=0x036F).contains(&u) || (0x20D0..=0x20FF).contains(&u)
}

pub(super) fn needs_space(
    prev: Option<crate::node::SymbolClass>,
    cur: Option<crate::node::SymbolClass>,
) -> bool {
    use crate::node::SymbolClass::*;
    let prev_opish = matches!(prev, Some(Operator) | Some(Relation));
    let cur_opish = matches!(cur, Some(Operator) | Some(Relation));
    // spasi kalau salah satu sisi adalah operator/relasi dan keduanya
    // bukan pembuka/penutup
    let cur_open = matches!(cur, Some(Open) | Some(Punct));
    let prev_close = matches!(prev, Some(Close) | Some(Punct));
    (prev_opish || cur_opish) && !cur_open && !prev_close
}

/// Layout node ke layout terpisah (origin di (0, baseline 0)).
pub(super) fn sub_layout(node: &MathNode, font: &dyn GlyphFont, size: f32) -> Layout {
    layout(node, font, size)
}

/// Gabungkan elemen layout ke `out` dengan translate (dx, dy).
pub(super) fn append_layout(out: &mut Vec<LayoutElem>, l: &Layout, dx: f32, dy: f32) {
    for e in &l.elems {
        match e {
            LayoutElem::Glyph {
                ch,
                x,
                y,
                size,
                italic,
                bold,
            } => out.push(LayoutElem::Glyph {
                ch: *ch,
                x: x + dx,
                y: y + dy,
                size: *size,
                italic: *italic,
                bold: *bold,
            }),
            LayoutElem::Rule { x, y, w, h } => out.push(LayoutElem::Rule {
                x: x + dx,
                y: y + dy,
                w: *w,
                h: *h,
            }),
            LayoutElem::Polyline { pts, thickness } => out.push(LayoutElem::Polyline {
                pts: pts.iter().map(|(px, py)| (px + dx, py + dy)).collect(),
                thickness: *thickness,
            }),
            LayoutElem::Paren { x, y, h, left } => out.push(LayoutElem::Paren {
                x: x + dx,
                y: y + dy,
                h: *h,
                left: *left,
            }),
        }
    }
}
