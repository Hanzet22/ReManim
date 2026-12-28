//! Layout inti `lay()` — traversal node -> LayoutElem.
//! (Dipecah dari layout.rs — perilaku verbatim.)

use super::helpers::{append_layout, bracket_polyline, brace_polyline, hbrace_polyline, is_combining, needs_space, sub_layout};
use super::{Layout, LayoutElem, OP_SPACE, SCRIPT_SCALE};
use crate::glyphfont::GlyphFont;
use crate::node::{MathNode, SymbolClass};
pub(super) fn lay(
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
            let bold = matches!(
                class,
                crate::node::SymbolClass::BoldLetter | crate::node::SymbolClass::BoldDigit
            );
            out.push(LayoutElem::Glyph {
                ch: *ch,
                x,
                y,
                size,
                italic,
                bold,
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
        MathNode::Over { base, mark, label } => {
            let base_l = sub_layout(base, font, size);
            match *mark {
                crate::node::MARK_OVERBRACE | crate::node::MARK_UNDERBRACE => {
                    // brace horizontal di atas/bawah base + label opsional
                    append_layout(out, &base_l, x, y);
                    let is_over = *mark == crate::node::MARK_OVERBRACE;
                    let gap = 0.14 * size;
                    let brace_y = if is_over {
                        y + base_l.ascent + gap
                    } else {
                        y - base_l.descent - gap
                    };
                    out.push(hbrace_polyline(x, brace_y, base_l.width, size, is_over));
                    let lbl_l = label.as_ref().map(|l| sub_layout(l, font, size * SCRIPT_SCALE));
                    let mut ascent = base_l.ascent + gap + 0.03 * size;
                    let mut descent = base_l.descent + gap + 0.03 * size;
                    if let Some(lbl) = &lbl_l {
                        let lbl_x = x + (base_l.width - lbl.width) / 2.0;
                        let lbl_y = if is_over {
                            ascent += gap + lbl.ascent;
                            brace_y + gap
                        } else {
                            descent += gap + lbl.descent;
                            brace_y - gap - lbl.descent
                        };
                        append_layout(out, lbl, lbl_x, lbl_y);
                    }
                    (base_l.width, ascent, descent)
                }
                crate::node::MARK_OVERLINE_RULE => {
                    // garis rule di atas base, selebar base
                    append_layout(out, &base_l, x, y);
                    let y_line = y + base_l.ascent + 0.14 * size;
                    out.push(LayoutElem::Polyline {
                        pts: vec![(x, y_line), (x + base_l.width, y_line)],
                        thickness: 0.05 * size,
                    });
                    (base_l.width, base_l.ascent + 0.19 * size, base_l.descent)
                }
                crate::node::MARK_UNDERLINE_RULE => {
                    // garis rule di bawah base, selebar base
                    append_layout(out, &base_l, x, y);
                    let y_line = y - base_l.descent - 0.14 * size;
                    out.push(LayoutElem::Polyline {
                        pts: vec![(x, y_line), (x + base_l.width, y_line)],
                        thickness: 0.05 * size,
                    });
                    (base_l.width, base_l.ascent, base_l.descent + 0.19 * size)
                }
                crate::node::MARK_BOXED => {
                    // kotak border 4 rule mengelilingi base
                    append_layout(out, &base_l, x, y);
                    let pad = 0.16 * size;
                    let th = 0.045 * size;
                    let left = x - pad - th;
                    let right = x + base_l.width + pad;
                    let bottom = y - base_l.descent - pad - th;
                    let top = y + base_l.ascent + pad + th;
                    let (w_tot, h_tot) = (right - left, top - bottom);
                    out.push(LayoutElem::Rule {
                        x: left,
                        y: top - th,
                        w: w_tot,
                        h: th,
                    });
                    out.push(LayoutElem::Rule {
                        x: left,
                        y: bottom,
                        w: w_tot,
                        h: th,
                    });
                    out.push(LayoutElem::Rule {
                        x: left,
                        y: bottom,
                        w: th,
                        h: h_tot,
                    });
                    out.push(LayoutElem::Rule {
                        x: right - th,
                        y: bottom,
                        w: th,
                        h: h_tot,
                    });
                    (w_tot, top - y, y - bottom)
                }
                crate::node::MARK_PHANTOM | crate::node::MARK_HPHANTOM
                | crate::node::MARK_VPHANTOM => {
                    // phantom: ruang dicadangkan, tidak ada elemen digambar
                    match *mark {
                        crate::node::MARK_PHANTOM => (base_l.width, base_l.ascent, base_l.descent),
                        crate::node::MARK_HPHANTOM => (base_l.width, 0.0, 0.0),
                        _ => (0.0, base_l.ascent, base_l.descent),
                    }
                }
                _ => {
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
                            bold: false,
                        });
                        (base_l.width, base_l.ascent + 0.12 * size, base_l.descent)
                    } else {
                        // ASCII accent ('^', '~'): glyph kecil di atas base
                        let msize = size * 0.7;
                        let mark_x = x + (base_l.width - font.advance(*mark) * msize) / 2.0;
                        out.push(LayoutElem::Glyph {
                            ch: *mark,
                            x: mark_x,
                            y: y + base_l.ascent + 0.02 * size,
                            size: msize,
                            italic: false,
                            bold: false,
                        });
                        (base_l.width, base_l.ascent + 0.40 * size, base_l.descent)
                    }
                }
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
