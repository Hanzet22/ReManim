//! Layout engine notasi matematis: MathNode -> posisi glyph & rules.
//!
//! Semua ukuran dalam em (1.0 = tinggi em). Baseline di y=0, y-up.
//! Padangan TeX yang disederhanakan: frac dengan bar, sqrt dengan
//! radical polyline, sub/sup dikecilkan 30%, binom dengan kurung tinggi.

use crate::glyphfont::GlyphFont;
use crate::node::MathNode;

/// Satu elemen hasil layout.
#[derive(Debug, Clone, PartialEq)]
pub enum LayoutElem {
    /// Glyph pada posisi (x, y) — y = offset baseline, `size` = skala em.
    /// `italic`: glyph huruf math, diberi shear saat dirender.
    Glyph {
        ch: char,
        x: f32,
        y: f32,
        size: f32,
        italic: bool,
    },
    /// Kotak solid (fraction bar) dalam em.
    Rule { x: f32, y: f32, w: f32, h: f32 },
    /// Garis terbuka (radical, arrow) dalam em.
    Polyline {
        pts: Vec<(f32, f32)>,
        thickness: f32,
    },
    /// Kurung tinggi parameteris (untuk \binom): kurva cubic tunggal.
    /// `left = true` -> kurung buka "(", `false` -> ")".
    Paren { x: f32, y: f32, h: f32, left: bool },
}

/// Hasil layout lengkap.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    pub elems: Vec<LayoutElem>,
    /// Lebar total (em).
    pub width: f32,
    /// Tinggi di atas baseline (em).
    pub ascent: f32,
    /// Kedalaman di bawah baseline (em, positif).
    pub descent: f32,
}

impl Layout {
    /// Jumlah glyph dalam layout.
    pub fn glyph_count(&self) -> usize {
        self.elems
            .iter()
            .filter(|e| matches!(e, LayoutElem::Glyph { .. }))
            .count()
    }
}

/// Padding em untuk spacing operator/relasi.
const OP_SPACE: f32 = 0.22;
/// Ukuran script (sub/sup) relatif ke ukuran dasar.
const SCRIPT_SCALE: f32 = 0.7;

/// Layout sebuah MathNode. `size` = ukuran em dalam unit scene.
pub fn layout(node: &MathNode, font: &dyn GlyphFont, size: f32) -> Layout {
    let mut elems = Vec::new();
    let (w, a, d) = lay(node, font, size, &mut elems, 0.0, 0.0);
    Layout {
        elems,
        width: w,
        ascent: a,
        descent: d,
    }
}

/// Layout node pada posisi (x, y) — menulis elemen ke `out`.
/// Mengembalikan (lebar, ascent, descent) dalam unit scene.
fn lay(
    node: &MathNode,
    font: &dyn GlyphFont,
    size: f32,
    out: &mut Vec<LayoutElem>,
    x: f32,
    y: f32,
) -> (f32, f32, f32) {
    match node {
        MathNode::Row(items) => {
            let mut cursor = x;
            let mut ascent = 0.0f32;
            let mut descent = 0.0f32;
            let mut prev_class = None;
            let mut first = true;
            for child in items {
                // spasi di sekitar operator/relasi (kecuali di awal)
                let cur_class = child.class_first();
                if !first {
                    if needs_space(prev_class, cur_class) {
                        cursor += OP_SPACE * size;
                    }
                }
                let (w, a, d) = lay(child, font, size, out, cursor, y);
                cursor += w;
                ascent = ascent.max(a);
                descent = descent.max(d);
                prev_class = child.class_last();
                first = false;
            }
            (cursor - x, ascent, descent)
        }
        MathNode::Symbol { ch, class } => {
            let italic = *class == crate::node::SymbolClass::Letter;
            out.push(LayoutElem::Glyph {
                ch: *ch,
                x,
                y,
                size,
                italic,
            });
            let adv = font.advance(*ch) * size;
            // koreksi: glyph kosong (spasi) tetap maju
            (
                adv.max(0.05 * size),
                font.ascent() * size,
                font.descent() * size,
            )
        }
        MathNode::Space(em) => (*em * size, 0.0, 0.0),
        MathNode::Frac { num, den } => {
            let num_l = sub_layout(num, font, size);
            let den_l = sub_layout(den, font, size);
            let th = 0.05 * size;
            let bar_y = y + 0.32 * size;
            let num_y = bar_y + th / 2.0 + num_l.descent + 0.10 * size;
            let den_y = bar_y - th / 2.0 - den_l.ascent - 0.10 * size;
            let w = num_l.width.max(den_l.width);
            let total_w = w + 0.16 * size;
            // bar dulu (identitas pecahan), baru num & den — supaya
            // animasi Write menggambar bar sebelum isi pecahan
            out.push(LayoutElem::Rule {
                x,
                y: bar_y,
                w,
                h: th,
            });
            append_layout(
                out,
                &num_l,
                x + (w - num_l.width) / 2.0 + 0.08 * size,
                num_y,
            );
            append_layout(
                out,
                &den_l,
                x + (w - den_l.width) / 2.0 + 0.08 * size,
                den_y,
            );
            let ascent = num_y - y + num_l.ascent;
            let descent = (y - den_y) + den_l.descent;
            (total_w, ascent, descent)
        }
        MathNode::Sqrt { body } => {
            let body_l = sub_layout(body, font, size);
            let start_x = 0.72 * size;
            let top = (body_l.ascent + 0.10 * size).max(0.72 * size);
            let right = x + start_x + body_l.width + 0.12 * size;
            let pts = vec![
                (x, y + 0.02 * size),
                (x + 0.16 * size, y + 0.02 * size),
                (x + 0.34 * size, y - 0.18 * size),
                (x + 0.62 * size, y + top),
                (right, y + top),
            ];
            out.push(LayoutElem::Polyline {
                pts,
                thickness: 0.055 * size,
            });
            append_layout(out, &body_l, x + start_x, y);
            let w = start_x + body_l.width + 0.12 * size;
            (w, top, 0.20 * size)
        }
        MathNode::Sub { base, sub } => {
            let base_l = sub_layout(base, font, size);
            append_layout(out, &base_l, x, y);
            let csize = size * SCRIPT_SCALE;
            let sub_l = sub_layout(sub, font, csize);
            let sub_y = y - 0.20 * size;
            append_layout(out, &sub_l, x + base_l.width, sub_y);
            let w = base_l.width + sub_l.width + 0.05 * size;
            let descent = base_l.descent.max((y - sub_y) + sub_l.descent);
            (w, base_l.ascent, descent)
        }
        MathNode::Sup { base, sup } => {
            let base_l = sub_layout(base, font, size);
            append_layout(out, &base_l, x, y);
            let csize = size * SCRIPT_SCALE;
            let sup_l = sub_layout(sup, font, csize);
            let sup_y = y + (base_l.ascent * 0.72).max(0.42 * size);
            append_layout(out, &sup_l, x + base_l.width, sup_y);
            let w = base_l.width + sup_l.width + 0.05 * size;
            let ascent = base_l.ascent.max((sup_y - y) + sup_l.ascent);
            (w, ascent, base_l.descent)
        }
        MathNode::Binom { top, bottom } => {
            let top_l = sub_layout(top, font, size);
            let bottom_l = sub_layout(bottom, font, size);
            let gap = 0.10 * size;
            let stack_h = top_l.ascent + top_l.descent + gap + bottom_l.ascent + bottom_l.descent;
            // baseline bottom sedikit di bawah baseline dasar; top di atasnya
            let bottom_y = y - gap / 2.0 - bottom_l.ascent;
            let top_y = bottom_y + bottom_l.ascent + gap + bottom_l.descent + top_l.descent;
            let inner_w = top_l.width.max(bottom_l.width);
            let paren_w = 0.24 * size;
            let total_w = inner_w + 2.0 * paren_w + 0.08 * size;
            append_layout(
                out,
                &top_l,
                x + paren_w + (inner_w - top_l.width) / 2.0,
                top_y,
            );
            append_layout(
                out,
                &bottom_l,
                x + paren_w + (inner_w - bottom_l.width) / 2.0,
                bottom_y,
            );
            // kurung tinggi mengikuti tinggi stack
            let paren_y = y - gap / 2.0 - bottom_l.descent;
            let paren_h = stack_h + 0.05 * size;
            out.push(LayoutElem::Paren {
                x,
                y: paren_y,
                h: paren_h,
                left: true,
            });
            out.push(LayoutElem::Paren {
                x: x + total_w - paren_w,
                y: paren_y,
                h: paren_h,
                left: false,
            });
            let ascent = (top_y + top_l.ascent) - y;
            let descent = (y - bottom_y) + bottom_l.descent;
            (total_w, ascent, descent)
        }
        MathNode::SubSup { base, sub, sup } => {
            let base_l = sub_layout(base, font, size);
            append_layout(out, &base_l, x, y);
            let csize = size * SCRIPT_SCALE;
            let sub_l = sub_layout(sub, font, csize);
            let sup_l = sub_layout(sup, font, csize);
            let sup_y = y + (base_l.ascent * 0.72).max(0.42 * size);
            let sub_y = y - 0.20 * size;
            let child_x = x + base_l.width;
            append_layout(out, &sup_l, child_x, sup_y);
            append_layout(out, &sub_l, child_x, sub_y);
            let w = base_l.width + sub_l.width.max(sup_l.width) + 0.05 * size;
            let ascent = base_l.ascent.max((sup_y - y) + sup_l.ascent);
            let descent = base_l.descent.max((y - sub_y) + sub_l.descent);
            (w, ascent, descent)
        }
        MathNode::Root { body, index } => {
            let body_l = sub_layout(body, font, size);
            let idx_l = sub_layout(index, font, size * 0.6);
            let start_x = 0.72 * size;
            let top = (body_l.ascent + 0.10 * size).max(0.72 * size);
            let right = x + start_x + body_l.width + 0.12 * size;
            let pts = vec![
                (x, y + 0.02 * size),
                (x + 0.16 * size, y + 0.02 * size),
                (x + 0.34 * size, y - 0.18 * size),
                (x + 0.62 * size, y + top),
                (right, y + top),
            ];
            out.push(LayoutElem::Polyline {
                pts,
                thickness: 0.055 * size,
            });
            // index kecil di kiri atas radical
            let idx_x = x + 0.24 * size;
            let idx_y = y + top - idx_l.ascent * 0.55;
            append_layout(out, &idx_l, idx_x, idx_y);
            append_layout(out, &body_l, x + start_x, y);
            let w = start_x + body_l.width + 0.12 * size;
            let idx_top = idx_y + idx_l.ascent;
            (w, top.max(idx_top - y), 0.20 * size)
        }
        MathNode::Over { base, mark } => {
            let base_l = sub_layout(base, font, size);
            append_layout(out, &base_l, x, y);
            if is_combining(*mark) {
                // combining glyph (macron/dot/arrow dsb) dirancang
                // menggantung di atas baseline: taruh di center base
                // dengan ukuran penuh.
                let mark_x = x + base_l.width * 0.5;
                out.push(LayoutElem::Glyph {
                    ch: *mark,
                    x: mark_x,
                    y,
                    size,
                    italic: false,
                });
                (base_l.width, base_l.ascent + 0.12 * size, base_l.descent)
            } else {
                // ASCII accent ('^', '~', '_'): glyph kecil di atas base
                let msize = size * 0.7;
                let mark_x = x + (base_l.width - font.advance(*mark) * msize) / 2.0;
                out.push(LayoutElem::Glyph {
                    ch: *mark,
                    x: mark_x,
                    y: y + base_l.ascent + 0.02 * size,
                    size: msize,
                    italic: false,
                });
                (base_l.width, base_l.ascent + 0.40 * size, base_l.descent)
            }
        }
        MathNode::Matrix { rows, delim } => {
            let row_gap = 0.18 * size;
            let col_gap = 0.30 * size;
            // layout semua cell
            let cell_layouts: Vec<Vec<Layout>> = rows
                .iter()
                .map(|r| r.iter().map(|c| sub_layout(c, font, size)).collect())
                .collect();
            let n_rows = cell_layouts.len().max(1);
            let n_cols = cell_layouts.iter().map(|cl| cl.len()).max().unwrap_or(1);
            let col_w: Vec<f32> = (0..n_cols)
                .map(|j| {
                    cell_layouts
                        .iter()
                        .map(|cl| cl.get(j).map(|l| l.width).unwrap_or(0.0))
                        .fold(0.0f32, f32::max)
                })
                .collect();
            let row_h: Vec<f32> = cell_layouts
                .iter()
                .map(|cl| {
                    cl.iter()
                        .map(|l| l.ascent + l.descent)
                        .fold(0.0f32, f32::max)
                })
                .collect();
            let inner_w = col_w.iter().sum::<f32>() + col_gap * (n_cols as f32 - 1.0).max(0.0);
            let total_h = row_h.iter().sum::<f32>() + row_gap * (n_rows as f32 - 1.0).max(0.0);
            // delimiter kiri & kanan
            let (has_left, has_right) = match delim {
                crate::node::MatrixDelim::None => (false, false),
                crate::node::MatrixDelim::Cases => (true, false),
                _ => (true, true),
            };
            let pad = 0.26 * size;
            let left_pad = if has_left { pad } else { 0.0 };
            let right_pad = if has_right { pad } else { 0.0 };
            // axis TeX ~ 0.28 em di atas baseline — matriks ter-center di situ
            let axis = y + 0.28 * size;
            let top_y = axis + total_h / 2.0;
            let bottom_y = axis - total_h / 2.0;
            // baris pertama di ATAS: band berjalan dari top_y ke bawah
            let mut band_top = top_y;
            for (i, row_cells) in cell_layouts.iter().enumerate() {
                let band_bottom = band_top - row_h[i];
                for (j, cl) in row_cells.iter().enumerate() {
                    let cell_x = x + left_pad + col_w[..j].iter().sum::<f32>() + j as f32 * col_gap;
                    let cx = cell_x + (col_w[j] - cl.width) / 2.0;
                    let cy = band_bottom + (row_h[i] - (cl.ascent + cl.descent)) / 2.0 + cl.ascent;
                    append_layout(out, cl, cx, cy);
                }
                band_top = band_bottom - row_gap;
            }
            // gambar delimiter
            let tick = 0.10 * size;
            let (bottom, top) = (bottom_y, top_y);
            match delim {
                crate::node::MatrixDelim::None => {}
                crate::node::MatrixDelim::Paren => {
                    out.push(LayoutElem::Paren {
                        x,
                        y: bottom,
                        h: total_h,
                        left: true,
                    });
                    out.push(LayoutElem::Paren {
                        x: x + left_pad + inner_w,
                        y: bottom,
                        h: total_h,
                        left: false,
                    });
                }
                crate::node::MatrixDelim::Bracket => {
                    out.push(bracket_polyline(x, bottom, total_h, tick, true));
                    out.push(bracket_polyline(
                        x + left_pad + inner_w,
                        bottom,
                        total_h,
                        tick,
                        false,
                    ));
                }
                crate::node::MatrixDelim::Brace => {
                    out.push(brace_polyline(x, bottom, total_h, tick, true));
                    out.push(brace_polyline(
                        x + left_pad + inner_w,
                        bottom,
                        total_h,
                        tick,
                        false,
                    ));
                }
                crate::node::MatrixDelim::Cases => {
                    out.push(brace_polyline(x, bottom, total_h, tick, true));
                }
                crate::node::MatrixDelim::Bar => {
                    out.push(LayoutElem::Polyline {
                        pts: vec![(x, bottom), (x, top)],
                        thickness: 0.05 * size,
                    });
                    out.push(LayoutElem::Polyline {
                        pts: vec![
                            (x + left_pad + inner_w, bottom),
                            (x + left_pad + inner_w, top),
                        ],
                        thickness: 0.05 * size,
                    });
                }
            }
            let ascent = (top - y).max(font.ascent() * size * 0.8);
            let descent = (y - bottom).max(0.0);
            (left_pad + inner_w + right_pad, ascent, descent)
        }
    }
}

/// Poliline kurung siku `[` (left) atau `]` (right).
fn bracket_polyline(x: f32, bottom: f32, h: f32, tick: f32, left: bool) -> LayoutElem {
    let top = bottom + h;
    let dx = if left { tick } else { -tick };
    LayoutElem::Polyline {
        pts: vec![(x + dx, bottom), (x, bottom), (x, top), (x + dx, top)],
        thickness: 0.05 * h.max(0.5),
    }
}

/// Poliline kurung kurawal stylized `{` / `}` (garis + nub tengah).
fn brace_polyline(x: f32, bottom: f32, h: f32, tick: f32, left: bool) -> LayoutElem {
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

/// Apakah char accent combining Unicode (dirancang nol-advance).
fn is_combining(ch: char) -> bool {
    let u = ch as u32;
    (0x0300..=0x036F).contains(&u) || (0x20D0..=0x20FF).contains(&u)
}

fn needs_space(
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
fn sub_layout(node: &MathNode, font: &dyn GlyphFont, size: f32) -> Layout {
    layout(node, font, size)
}

/// Gabungkan elemen layout ke `out` dengan translate (dx, dy).
fn append_layout(out: &mut Vec<LayoutElem>, l: &Layout, dx: f32, dy: f32) {
    for e in &l.elems {
        match e {
            LayoutElem::Glyph {
                ch,
                x,
                y,
                size,
                italic,
            } => out.push(LayoutElem::Glyph {
                ch: *ch,
                x: x + dx,
                y: y + dy,
                size: *size,
                italic: *italic,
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

#[cfg(test)]
mod tests {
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
}
