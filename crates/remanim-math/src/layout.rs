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
#[derive(Debug, Clone, Default, PartialEq)]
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

/// Padding em untuk spacing operator/relasi (display style).
const OP_SPACE: f32 = 0.22;
/// Faktor spacing operator pada text/script style — `displaystyle="false"`
/// membuat jarak operator sedikit lebih rapat (padangan TeX \textstyle).
const OP_SPACE_TEXT: f32 = 0.165;
/// Ukuran script (sub/sup) relatif ke ukuran dasar.
const SCRIPT_SCALE: f32 = 0.7;

/// Konteks style saat layout: display vs text style + varian font.
/// Padangan TeX: mode display (default di sini) menempatkan limits
/// big-op di bawah/atas; mode text menempatkannya di samping.
#[derive(Debug, Clone, Copy)]
struct Ctx {
    /// Display style? (`\displaystyle` vs `\textstyle`)
    display: bool,
    /// Varian font aktif (`\mathrm \mathbf \mathit \mathsf`).
    variant: crate::node::MathVariant,
}

impl Ctx {
    /// Konteks root: display style, huruf math italic.
    fn root() -> Self {
        Self {
            display: true,
            variant: crate::node::MathVariant::Math,
        }
    }

    /// Konteks untuk script (sub/sup/limit): selalu text style.
    fn script(self) -> Self {
        Self {
            display: false,
            ..self
        }
    }

    /// Ganti varian font (untuk node [`MathNode::Font`]).
    fn with_variant(self, variant: crate::node::MathVariant) -> Self {
        Self { variant, ..self }
    }

    /// Set display style eksplisit (untuk node [`MathNode::Style`]).
    fn with_display(self, display: bool) -> Self {
        Self { display, ..self }
    }

    /// Jarak spasi operator/relasi dalam em — lebih rapat saat
    /// text/script style (`displaystyle="false"` MathML / `\textstyle`).
    fn op_space(self) -> f32 {
        if self.display {
            OP_SPACE
        } else {
            OP_SPACE_TEXT
        }
    }
}

/// Layout sebuah MathNode. `size` = ukuran em dalam unit scene.
/// Mode display (default) — limits big-op di bawah/atas.
pub fn layout(node: &MathNode, font: &dyn GlyphFont, size: f32) -> Layout {
    layout_ctx(node, font, size, Ctx::root())
}

/// Layout dengan konteks style eksplisit.
fn layout_ctx(node: &MathNode, font: &dyn GlyphFont, size: f32, ctx: Ctx) -> Layout {
    let mut elems = Vec::new();
    let (w, a, d) = lay(node, font, size, ctx, &mut elems, 0.0, 0.0);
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
    ctx: Ctx,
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
                if !first && needs_space(prev_class, cur_class) {
                    cursor += ctx.op_space() * size;
                }
                let (w, a, d) = lay(child, font, size, ctx, out, cursor, y);
                cursor += w;
                ascent = ascent.max(a);
                descent = descent.max(d);
                prev_class = child.class_last();
                first = false;
            }
            (cursor - x, ascent, descent)
        }
        MathNode::Symbol { ch, class } => {
            let italic = match ctx.variant {
                crate::node::MathVariant::Math | crate::node::MathVariant::Italic => {
                    *class == crate::node::SymbolClass::Letter
                }
                _ => false,
            };
            let adv = font.advance(*ch) * size;
            if ctx.variant == crate::node::MathVariant::Bold {
                // mathbf: double-draw dengan offset kecil = tebal
                for dx in [0.0, 0.03 * size] {
                    out.push(LayoutElem::Glyph {
                        ch: *ch,
                        x: x + dx,
                        y,
                        size,
                        italic,
                    });
                }
                (
                    adv.max(0.05 * size) + 0.03 * size,
                    font.ascent() * size,
                    font.descent() * size,
                )
            } else {
                out.push(LayoutElem::Glyph {
                    ch: *ch,
                    x,
                    y,
                    size,
                    italic,
                });
                // koreksi: glyph kosong (spasi) tetap maju
                (
                    adv.max(0.05 * size),
                    font.ascent() * size,
                    font.descent() * size,
                )
            }
        }
        MathNode::Space(em) => (*em * size, 0.0, 0.0),
        MathNode::Frac { num, den } => {
            // display style: num/den ukuran penuh; text style (\tfrac
            // atau frac dalam script): dikecilkan scriptstyle
            let csize = if ctx.display {
                size
            } else {
                size * SCRIPT_SCALE
            };
            let sctx = ctx.script();
            let num_l = sub_layout(num, font, csize, sctx);
            let den_l = sub_layout(den, font, csize, sctx);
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
            let body_l = sub_layout(body, font, size, ctx);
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
            let base_l = sub_layout(base, font, size, ctx);
            append_layout(out, &base_l, x, y);
            let csize = size * SCRIPT_SCALE;
            let sub_l = sub_layout(sub, font, csize, ctx.script());
            let sub_y = y - 0.20 * size;
            append_layout(out, &sub_l, x + base_l.width, sub_y);
            let w = base_l.width + sub_l.width + 0.05 * size;
            let descent = base_l.descent.max((y - sub_y) + sub_l.descent);
            (w, base_l.ascent, descent)
        }
        MathNode::Sup { base, sup } => {
            let base_l = sub_layout(base, font, size, ctx);
            append_layout(out, &base_l, x, y);
            let csize = size * SCRIPT_SCALE;
            let sup_l = sub_layout(sup, font, csize, ctx.script());
            let sup_y = y + (base_l.ascent * 0.72).max(0.42 * size);
            append_layout(out, &sup_l, x + base_l.width, sup_y);
            let w = base_l.width + sup_l.width + 0.05 * size;
            let ascent = base_l.ascent.max((sup_y - y) + sup_l.ascent);
            (w, ascent, base_l.descent)
        }
        MathNode::Binom { top, bottom } => {
            let top_l = sub_layout(top, font, size, ctx);
            let bottom_l = sub_layout(bottom, font, size, ctx);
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
            let base_l = sub_layout(base, font, size, ctx);
            append_layout(out, &base_l, x, y);
            let csize = size * SCRIPT_SCALE;
            let sub_l = sub_layout(sub, font, csize, ctx.script());
            let sup_l = sub_layout(sup, font, csize, ctx.script());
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
            let body_l = sub_layout(body, font, size, ctx);
            let idx_l = sub_layout(index, font, size * 0.6, ctx.script());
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
            let base_l = sub_layout(base, font, size, ctx);
            append_layout(out, &base_l, x, y);
            if is_combining(*mark) {
                // combining glyph (macron/dot/arrow dsb) dirancang
                // menggantung di atas baseline: taruh di center base
                // dengan ukuran penuh. Mark *bawah* (munder accent —
                // U+0332 low line dll) menggantung di bawah baseline:
                // asimetris, memperpanjang descent bukan ascent.
                let mark_x = x + base_l.width * 0.5;
                out.push(LayoutElem::Glyph {
                    ch: *mark,
                    x: mark_x,
                    y,
                    size,
                    italic: false,
                });
                if is_combining_below(*mark) {
                    (
                        base_l.width,
                        base_l.ascent,
                        base_l.descent + 0.12 * size,
                    )
                } else {
                    (
                        base_l.width,
                        base_l.ascent + 0.12 * size,
                        base_l.descent,
                    )
                }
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
            // Matrix (LaTeX environment): sel ter-center per kolom &
            // per baris — perilaku bawaan lay_grid.
            lay_grid(rows, *delim, &[], &[], font, size, ctx, out, x, y)
        }
        MathNode::Table {
            rows,
            delim,
            colalign,
            rowalign,
        } => {
            // mtable@columnalign/rowalign MathML: perataan sel eksplisit.
            lay_grid(rows, *delim, colalign, rowalign, font, size, ctx, out, x, y)
        }
        MathNode::Style { body, display } => {
            // \displaystyle / \textstyle: ubah konteks untuk sisanya
            lay(body, font, size, ctx.with_display(*display), out, x, y)
        }
        MathNode::Font { body, variant } => match variant {
            // Math = marker transparan parser MathML (munder): konteks
            // dan ukuran tidak berubah sama sekali.
            crate::node::MathVariant::Math => {
                lay(body, font, size, ctx, out, x, y)
            }
            // Script (mstyle scriptlevel>0): konten digambar 30% kecil.
            crate::node::MathVariant::Script => {
                lay(body, font, size * SCRIPT_SCALE, ctx, out, x, y)
            }
            _ => lay(body, font, size, ctx.with_variant(*variant), out, x, y),
        },
        MathNode::Phantom { body, horizontal } => {
            // ukur konten tapi JANGAN menggambar apa pun
            let l = sub_layout(body, font, size, ctx);
            if *horizontal {
                (l.width, 0.0, 0.0)
            } else {
                (l.width, l.ascent, l.descent)
            }
        }
        MathNode::Not { body } => {
            // slash overlay: coret diagonal base (padanan \not=)
            let base_l = sub_layout(body, font, size, ctx);
            append_layout(out, &base_l, x, y);
            let pad = 0.04 * size;
            out.push(LayoutElem::Polyline {
                pts: vec![
                    (x - pad, y - base_l.descent - 0.06 * size),
                    (x + base_l.width + pad, y + base_l.ascent + 0.06 * size),
                ],
                thickness: 0.055 * size,
            });
            (
                base_l.width + 2.0 * pad,
                base_l.ascent + 0.10 * size,
                base_l.descent + 0.10 * size,
            )
        }
        MathNode::OverUnder { base, over } => {
            // \overline / \underline: rule selebar konten
            let base_l = sub_layout(base, font, size, ctx);
            append_layout(out, &base_l, x, y);
            let th = 0.05 * size;
            if *over {
                out.push(LayoutElem::Rule {
                    x,
                    y: y + base_l.ascent + 0.08 * size,
                    w: base_l.width,
                    h: th,
                });
                (base_l.width, base_l.ascent + 0.13 * size, base_l.descent)
            } else {
                out.push(LayoutElem::Rule {
                    x,
                    y: y - base_l.descent - 0.13 * size,
                    w: base_l.width,
                    h: th,
                });
                (base_l.width, base_l.ascent, base_l.descent + 0.18 * size)
            }
        }
        MathNode::Limits { base, sub, sup } => {
            // \lim / \sum / \overset: limits di bawah/atas saat display
            // style, di samping saat inline (degrade ke msub/msup).
            // Pengecualian: `<munder>` MathML — parser membungkus base
            // dengan Font{variant: Math} sebagai marker transparan, dan
            // munder menurut spesifikasi MathML SELALU menempatkan
            // script di bawah base, apa pun display style-nya.
            let munder_marker = matches!(
                &**base,
                MathNode::Font {
                    variant: crate::node::MathVariant::Math,
                    ..
                }
            );
            let base_l = sub_layout(base, font, size, ctx);
            append_layout(out, &base_l, x, y);
            let csize = size * SCRIPT_SCALE;
            let sctx = ctx.script();
            match (sub, sup) {
                (sub, sup)
                    if (ctx.display || munder_marker)
                        && (sub.is_some() || sup.is_some()) =>
                {
                    let mut ascent = base_l.ascent;
                    let mut descent = base_l.descent;
                    let mut w = base_l.width;
                    if let Some(sup) = sup {
                        let sup_l = sub_layout(sup, font, csize, sctx);
                        let sup_y = y + base_l.ascent + 0.18 * size;
                        append_layout(
                            out,
                            &sup_l,
                            x + (base_l.width - sup_l.width) / 2.0,
                            sup_y,
                        );
                        ascent = ascent.max((sup_y - y) + sup_l.ascent);
                        w = w.max(sup_l.width);
                    }
                    if let Some(sub) = sub {
                        let sub_l = sub_layout(sub, font, csize, sctx);
                        let sub_y = y - base_l.descent - 0.22 * size - sub_l.ascent;
                        append_layout(
                            out,
                            &sub_l,
                            x + (base_l.width - sub_l.width) / 2.0,
                            sub_y,
                        );
                        descent = descent.max((y - sub_y) + sub_l.descent);
                        w = w.max(sub_l.width);
                    }
                    (w, ascent, descent)
                }
                (sub, sup) => {
                    // inline: script di samping (seperti x_i^2)
                    let mut w = base_l.width;
                    let mut ascent = base_l.ascent;
                    let mut descent = base_l.descent;
                    let child_x = x + base_l.width;
                    if let Some(sup) = sup {
                        let sup_l = sub_layout(sup, font, csize, sctx);
                        let sup_y = y + (base_l.ascent * 0.72).max(0.42 * size);
                        append_layout(out, &sup_l, child_x, sup_y);
                        w += sup_l.width + 0.05 * size;
                        ascent = ascent.max((sup_y - y) + sup_l.ascent);
                    }
                    if let Some(sub) = sub {
                        let sub_l = sub_layout(sub, font, csize, sctx);
                        let sub_y = y - 0.20 * size;
                        append_layout(out, &sub_l, child_x, sub_y);
                        w += sub_l.width + 0.05 * size;
                        descent = descent.max((y - sub_y) + sub_l.descent);
                    }
                    (w, ascent, descent)
                }
            }
        }
        MathNode::Stack { rows } => {
            // align / aligned / substack: baris ter-center ditumpukan
            let gap = 0.30 * size;
            let layouts: Vec<Layout> = rows
                .iter()
                .map(|r| sub_layout(r, font, size, ctx))
                .collect();
            let max_w = layouts.iter().map(|l| l.width).fold(0.0f32, f32::max);
            let mut baseline = y;
            let mut descent = 0.0f32;
            for (i, l) in layouts.iter().enumerate() {
                append_layout(out, l, x + (max_w - l.width) / 2.0, baseline);
                if i + 1 < layouts.len() {
                    baseline -= l.ascent + l.descent + gap;
                }
            }
            let ascent = layouts.first().map(|l| l.ascent).unwrap_or(0.0);
            if let Some(last) = layouts.last() {
                descent = (y - baseline) + last.descent;
            }
            (max_w, ascent, descent)
        }
        MathNode::Brace { body, label, over } => {
            // \overbrace / \underbrace: kurawal horizontal + label
            let base_l = sub_layout(body, font, size, ctx);
            append_layout(out, &base_l, x, y);
            let w = base_l.width.max(0.4 * size);
            let tick = 0.09 * size;
            let nub = 0.09 * size;
            let mid = x + w / 2.0;
            let csize = size * SCRIPT_SCALE;
            if *over {
                let hb = y + base_l.ascent + 0.08 * size;
                out.push(LayoutElem::Polyline {
                    pts: vec![
                        (x, hb + tick),
                        (x, hb),
                        (mid - nub, hb),
                        (mid, hb + tick),
                        (mid + nub, hb),
                        (x + w, hb),
                        (x + w, hb + tick),
                    ],
                    thickness: 0.05 * size,
                });
                let mut ascent = (hb + tick) - y;
                if let Some(label) = label {
                    let label_l = sub_layout(label, font, csize, ctx.script());
                    let ly = hb + tick + 0.05 * size + label_l.ascent;
                    append_layout(out, &label_l, x + (w - label_l.width) / 2.0, ly);
                    ascent = ((ly + label_l.ascent) - y).max(ascent);
                }
                (w, ascent, base_l.descent)
            } else {
                let hb = y - base_l.descent - 0.08 * size;
                out.push(LayoutElem::Polyline {
                    pts: vec![
                        (x, hb - tick),
                        (x, hb),
                        (mid - nub, hb),
                        (mid, hb - tick),
                        (mid + nub, hb),
                        (x + w, hb),
                        (x + w, hb - tick),
                    ],
                    thickness: 0.05 * size,
                });
                let mut descent = (y - (hb - tick)) + tick;
                if let Some(label) = label {
                    let label_l = sub_layout(label, font, csize, ctx.script());
                    let ly = hb - tick - 0.05 * size - label_l.ascent;
                    append_layout(out, &label_l, x + (w - label_l.width) / 2.0, ly);
                    descent = ((y - ly) + label_l.descent).max(descent);
                }
                (w, base_l.ascent, descent)
            }
        }
        MathNode::Enclose { body, kind } => {
            // \menclose: kotak poliline keliling konten
            let base_l = sub_layout(body, font, size, ctx);
            append_layout(out, &base_l, x, y);
            let pad = 0.10 * size;
            let x0 = x - pad;
            let x1 = x + base_l.width + pad;
            let y0 = y - base_l.descent - pad;
            let y1 = y + base_l.ascent + pad;
            let pts = match kind {
                crate::node::EncloseKind::Box => vec![
                    (x0, y0),
                    (x1, y0),
                    (x1, y1),
                    (x0, y1),
                    (x0, y0),
                ],
                crate::node::EncloseKind::BoxNotch => {
                    let notch = 0.28 * size;
                    vec![
                        (x0, y0),
                        (x1, y0),
                        (x1, y1 - notch),
                        (x1 - notch, y1),
                        (x0, y1),
                        (x0, y0),
                    ]
                }
                crate::node::EncloseKind::Rounded => {
                    // kotak sudut membulat — polyline tak bisa melengkung,
                    // approximasi kotak bersudut terpotong (chamfer).
                    let cut = 0.16 * size;
                    vec![
                        (x0 + cut, y0),
                        (x1 - cut, y0),
                        (x1, y0 + cut),
                        (x1, y1 - cut),
                        (x1 - cut, y1),
                        (x0 + cut, y1),
                        (x0, y1 - cut),
                        (x0, y0 + cut),
                        (x0 + cut, y0),
                    ]
                }
                crate::node::EncloseKind::Longdiv => {
                    // pembagian panjang: kait kiri-atas + bar atas +
                    // dinding kanan
                    vec![
                        (x0, y1 - 0.24 * size),
                        (x0 + 0.14 * size, y1),
                        (x1, y1),
                        (x1, y0),
                    ]
                }
                crate::node::EncloseKind::Actuarial => {
                    // bar atas + dinding kanan saja (seperti ¬)
                    vec![(x0, y1), (x1, y1), (x1, y0)]
                }
            };
            out.push(LayoutElem::Polyline {
                pts,
                thickness: 0.05 * size,
            });
            (
                base_l.width + 2.0 * pad,
                base_l.ascent + pad,
                base_l.descent + pad,
            )
        }
    }
}

/// Layout grid tabel (Matrix & Table): sel diatur per kolom dengan
/// lebar kolom seragam (max lebar cell) dan band per baris. `colalign`/
/// `rowalign` mengatur perataan sel dalam kolom/band-nya; daftar kosong
/// atau lebih pendek dari jumlah kolom/baris berarti nilai TERAKHIR
/// diulang (kosong = semua center, perilaku Matrix bawaan).
///
/// RowAlign::Baseline fallback ke Center — band layout tidak menyimpan
/// info baseline antar cell (approximasi terdokumentasi).
#[allow(clippy::too_many_arguments)]
fn lay_grid(
    rows: &[Vec<MathNode>],
    delim: crate::node::MatrixDelim,
    colalign: &[crate::node::ColAlign],
    rowalign: &[crate::node::RowAlign],
    font: &dyn GlyphFont,
    size: f32,
    ctx: Ctx,
    out: &mut Vec<LayoutElem>,
    x: f32,
    y: f32,
) -> (f32, f32, f32) {
    use crate::node::ColAlign;
    use crate::node::RowAlign;
    let col_at = |j: usize| -> ColAlign {
        if colalign.is_empty() {
            ColAlign::Center
        } else {
            colalign[j.min(colalign.len() - 1)]
        }
    };
    let row_at = |i: usize| -> RowAlign {
        if rowalign.is_empty() {
            RowAlign::Center
        } else {
            rowalign[i.min(rowalign.len() - 1)]
        }
    };
    let row_gap = 0.18 * size;
    let col_gap = 0.30 * size;
    // layout semua cell
    let cell_layouts: Vec<Vec<Layout>> = rows
        .iter()
        .map(|r| r.iter().map(|c| sub_layout(c, font, size, ctx)).collect())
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
            let cx = match col_at(j) {
                ColAlign::Left => cell_x,
                ColAlign::Center => cell_x + (col_w[j] - cl.width) / 2.0,
                ColAlign::Right => cell_x + col_w[j] - cl.width,
            };
            let cy = match row_at(i) {
                RowAlign::Top => band_top - cl.ascent,
                RowAlign::Bottom => band_bottom + cl.descent,
                // Center & Baseline (fallback): ter-center pada band
                _ => band_bottom + (row_h[i] - (cl.ascent + cl.descent)) / 2.0 + cl.ascent,
            };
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

/// Apakah char combining yang dirancang MENGGANTUNG DI BAWAH baseline
/// (low line U+0332, macron below U+0331, tilde below U+0330, dsb. dan
/// blok combining marks for symbols below U+20EC–U+20EF) — dipakai
/// layout `Over` untuk accent `munder` (mark di bawah base).
fn is_combining_below(ch: char) -> bool {
    let u = ch as u32;
    (0x0316..=0x033F).contains(&u) || (0x20EC..=0x20EF).contains(&u)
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

/// Layout node ke layout terpisah (origin di (0, baseline 0)) dengan
/// konteks style yang diwariskan.
fn sub_layout(node: &MathNode, font: &dyn GlyphFont, size: f32, ctx: Ctx) -> Layout {
    layout_ctx(node, font, size, ctx)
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

    // ------------------------------------------------------------------
    // Node baru v1.0.3: Stack, Limits, Style, Phantom, Font, Not,
    // OverUnder, Brace, Enclose
    // ------------------------------------------------------------------

    fn sym(ch: char, class: SymbolClass) -> MathNode {
        MathNode::Symbol { ch, class }
    }

    fn sum_limits() -> MathNode {
        MathNode::Limits {
            base: Box::new(sym('∑', SymbolClass::Operator)),
            sub: Some(Box::new(MathNode::Row(vec![sym('i', SymbolClass::Letter)]))),
            sup: Some(Box::new(MathNode::Row(vec![sym('n', SymbolClass::Letter)]))),
        }
    }

    fn count_polylines(l: &Layout) -> usize {
        l.elems
            .iter()
            .filter(|e| matches!(e, LayoutElem::Polyline { .. }))
            .count()
    }

    fn count_rules(l: &Layout) -> usize {
        l.elems
            .iter()
            .filter(|e| matches!(e, LayoutElem::Rule { .. }))
            .count()
    }

    #[test]
    fn stack_layout_rows_stacked() {
        let f = BuiltinStrokeFont;
        let n = MathNode::Stack {
            rows: vec![
                MathNode::Row(vec![sym('1', SymbolClass::Digit)]),
                MathNode::Row(vec![sym('2', SymbolClass::Digit)]),
            ],
        };
        let l = layout(&n, &f, 1.0);
        assert_eq!(l.glyph_count(), 2);
        let ys: Vec<f32> = l
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { y, .. } => Some(*y),
                _ => None,
            })
            .collect();
        assert!(ys[0] > ys[1], "baris pertama di atas: {ys:?}");
        assert!(l.width > 0.0 && l.ascent > 0.0 && l.descent > 0.0);
    }

    #[test]
    fn limits_display_under_over() {
        let f = BuiltinStrokeFont;
        let l = layout(&sum_limits(), &f, 1.0);
        // ∑ di baseline, i di bawah, n di atas
        let glyphs: Vec<(char, f32, f32)> = l
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { ch, x, y, .. } => Some((*ch, *x, *y)),
                _ => None,
            })
            .collect();
        assert_eq!(glyphs.len(), 3, "{glyphs:?}");
        let sum_y = glyphs.iter().find(|g| g.0 == '∑').unwrap().2;
        let sub_y = glyphs.iter().find(|g| g.0 == 'i').unwrap().2;
        let sup_y = glyphs.iter().find(|g| g.0 == 'n').unwrap().2;
        assert!(sum_y.abs() < 1e-6, "∑ di baseline");
        assert!(sub_y < sum_y, "i di bawah ∑: {glyphs:?}");
        assert!(sup_y > sum_y, "n di atas ∑: {glyphs:?}");
    }

    #[test]
    fn limits_inline_beside() {
        let f = BuiltinStrokeFont;
        // textstyle -> script di samping (seperti subscript biasa)
        let n = MathNode::Style {
            body: Box::new(sum_limits()),
            display: false,
        };
        let l = layout(&n, &f, 1.0);
        let glyphs: Vec<(char, f32, f32)> = l
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { ch, x, y, .. } => Some((*ch, *x, *y)),
                _ => None,
            })
            .collect();
        assert_eq!(glyphs.len(), 3);
        let (sum_x, _) = glyphs.iter().find(|g| g.0 == '∑').map(|g| (g.1, g.2)).unwrap();
        let (sub_x, sub_y) = glyphs.iter().find(|g| g.0 == 'i').map(|g| (g.1, g.2)).unwrap();
        let (sup_x, sup_y) = glyphs.iter().find(|g| g.0 == 'n').map(|g| (g.1, g.2)).unwrap();
        // di samping: x script > x base
        assert!(sub_x > sum_x && sup_x > sum_x, "script di samping: {glyphs:?}");
        assert!(sub_y < 0.0 && sup_y > 0.0);
    }

    #[test]
    fn style_display_toggles_frac_size() {
        let f = BuiltinStrokeFont;
        let frac = || MathNode::Frac {
            num: Box::new(sym('1', SymbolClass::Digit)),
            den: Box::new(sym('2', SymbolClass::Digit)),
        };
        let disp = layout(
            &MathNode::Style { body: Box::new(frac()), display: true },
            &f,
            1.0,
        );
        let text = layout(
            &MathNode::Style { body: Box::new(frac()), display: false },
            &f,
            1.0,
        );
        let max_size = |l: &Layout| {
            l.elems
                .iter()
                .filter_map(|e| match e {
                    LayoutElem::Glyph { size, .. } => Some(*size),
                    _ => None,
                })
                .fold(0.0f32, f32::max)
        };
        assert!((max_size(&disp) - 1.0).abs() < 1e-6, "display = ukuran penuh");
        assert!(
            (max_size(&text) - SCRIPT_SCALE).abs() < 1e-6,
            "text = scriptsize: {}",
            max_size(&text)
        );
    }

    #[test]
    fn phantom_no_glyphs_but_width() {
        let f = BuiltinStrokeFont;
        let body = || {
            MathNode::Row(vec![
                sym('a', SymbolClass::Letter),
                sym('b', SymbolClass::Letter),
            ])
        };
        let p = layout(
            &MathNode::Phantom { body: Box::new(body()), horizontal: false },
            &f,
            1.0,
        );
        assert_eq!(p.glyph_count(), 0, "tanpa glyph");
        assert!(p.width > 0.0, "lebar tetap dipertahankan");
        assert!(p.ascent > 0.0, "tinggi tetap");
        let hp = layout(
            &MathNode::Phantom { body: Box::new(body()), horizontal: true },
            &f,
            1.0,
        );
        assert_eq!(hp.glyph_count(), 0);
        assert!(hp.width > 0.0);
        assert!(hp.ascent < 1e-6, "hphantom tidak menyimpan tinggi");
        // lebar phantom sama dengan lebar konten aslinya
        let real = layout(&body(), &f, 1.0);
        assert!((p.width - real.width).abs() < 1e-5);
    }

    #[test]
    fn brace_over_has_polyline_and_label() {
        let f = BuiltinStrokeFont;
        let n = MathNode::Brace {
            body: Box::new(MathNode::Row(vec![
                sym('a', SymbolClass::Letter),
                sym('+', SymbolClass::Operator),
                sym('b', SymbolClass::Letter),
            ])),
            label: Some(Box::new(MathNode::Row(vec![sym('n', SymbolClass::Letter)]))),
            over: true,
        };
        let l = layout(&n, &f, 1.0);
        assert_eq!(count_polylines(&l), 1, "kurawal horizontal = polyline");
        assert_eq!(l.glyph_count(), 4, "a + b + label n");
        // label di atas baseline
        let label_y = l
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { ch, y, .. } if *ch == 'n' => Some(*y),
                _ => None,
            })
            .next()
            .unwrap();
        assert!(label_y > 0.0, "label n di atas: {label_y}");
    }

    #[test]
    fn underbrace_label_below() {
        let f = BuiltinStrokeFont;
        let n = MathNode::Brace {
            body: Box::new(MathNode::Row(vec![sym('x', SymbolClass::Letter)])),
            label: Some(Box::new(MathNode::Row(vec![sym('m', SymbolClass::Letter)]))),
            over: false,
        };
        let l = layout(&n, &f, 1.0);
        assert_eq!(count_polylines(&l), 1);
        let label_y = l
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { ch, y, .. } if *ch == 'm' => Some(*y),
                _ => None,
            })
            .next()
            .unwrap();
        assert!(label_y < 0.0, "label di bawah: {label_y}");
    }

    #[test]
    fn enclose_box_and_notch_polylines() {
        let f = BuiltinStrokeFont;
        let body = || Box::new(sym('x', SymbolClass::Letter));
        let b = layout(
            &MathNode::Enclose { body: body(), kind: crate::node::EncloseKind::Box },
            &f,
            1.0,
        );
        let pts_box = b
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Polyline { pts, .. } => Some(pts.len()),
                _ => None,
            })
            .next()
            .unwrap();
        assert_eq!(pts_box, 5, "kotak tertutup = 5 titik");
        let bn = layout(
            &MathNode::Enclose { body: body(), kind: crate::node::EncloseKind::BoxNotch },
            &f,
            1.0,
        );
        let pts_notch = bn
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Polyline { pts, .. } => Some(pts.len()),
                _ => None,
            })
            .next()
            .unwrap();
        assert_eq!(pts_notch, 6, "box-notch = 6 titik (sudut terpotong)");
        // enclose lebih lebar dari base (padding)
        let base = layout(&body(), &f, 1.0);
        assert!(b.width > base.width);
    }

    #[test]
    fn not_slash_overlay() {
        let f = BuiltinStrokeFont;
        let n = MathNode::Not {
            body: Box::new(sym('=', SymbolClass::Relation)),
        };
        let l = layout(&n, &f, 1.0);
        assert_eq!(l.glyph_count(), 1, "base '=' tetap digambar");
        assert_eq!(count_polylines(&l), 1, "slash overlay");
        // slash menembus kotak base
        let (y0, y1) = l
            .elems
            .iter()
            .find_map(|e| match e {
                LayoutElem::Polyline { pts, .. } => Some((pts[0].1, pts[1].1)),
                _ => None,
            })
            .unwrap();
        assert!(y1 > y0, "slash diagonal naik");
    }

    #[test]
    fn overline_underline_rules() {
        let f = BuiltinStrokeFont;
        let base = || Box::new(MathNode::Row(vec![sym('x', SymbolClass::Letter)]));
        let over = layout(
            &MathNode::OverUnder { base: base(), over: true },
            &f,
            1.0,
        );
        assert_eq!(count_rules(&over), 1, "overline = rule");
        let glyph_y = over
            .elems
            .iter()
            .find_map(|e| match e {
                LayoutElem::Glyph { y, .. } => Some(*y),
                _ => None,
            })
            .unwrap();
        let rule_y = over
            .elems
            .iter()
            .find_map(|e| match e {
                LayoutElem::Rule { y, .. } => Some(*y),
                _ => None,
            })
            .unwrap();
        assert!(rule_y > glyph_y, "rule overline di atas base");
        let under = layout(
            &MathNode::OverUnder { base: base(), over: false },
            &f,
            1.0,
        );
        let rule_y2 = under
            .elems
            .iter()
            .find_map(|e| match e {
                LayoutElem::Rule { y, .. } => Some(*y),
                _ => None,
            })
            .unwrap();
        assert!(rule_y2 < glyph_y, "rule underline di bawah base");
    }

    #[test]
    fn font_variant_layout_flags() {
        let f = BuiltinStrokeFont;
        let letter_x = || Box::new(MathNode::Row(vec![sym('x', SymbolClass::Letter)]));
        // bold: double-draw -> 2 glyph, upright
        let bold = layout(
            &MathNode::Font { body: letter_x(), variant: crate::node::MathVariant::Bold },
            &f,
            1.0,
        );
        assert_eq!(bold.glyph_count(), 2, "mathbf = double-draw");
        let italics: Vec<bool> = bold
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { italic, .. } => Some(*italic),
                _ => None,
            })
            .collect();
        assert!(italics.iter().all(|i| !i), "mathbf upright");
        assert!(bold.width > layout(&letter_x(), &f, 1.0).width, "bold lebih lebar");
        // italic eksplisit
        let it = layout(
            &MathNode::Font { body: letter_x(), variant: crate::node::MathVariant::Italic },
            &f,
            1.0,
        );
        assert_eq!(it.glyph_count(), 1);
        // normal upright: italic = false
        let rm = layout(
            &MathNode::Font { body: letter_x(), variant: crate::node::MathVariant::Normal },
            &f,
            1.0,
        );
        let flags: Vec<bool> = rm
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { italic, .. } => Some(*italic),
                _ => None,
            })
            .collect();
        assert_eq!(flags, vec![false], "mathrm upright");
        // default math: huruf tetap italic
        let plain = layout(&letter_x(), &f, 1.0);
        let flags2: Vec<bool> = plain
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { italic, .. } => Some(*italic),
                _ => None,
            })
            .collect();
        assert_eq!(flags2, vec![true]);
    }

    #[test]
    fn prime_layout_above_base() {
        let f = BuiltinStrokeFont;
        // f' -> Sup{f, ′}: prime kecil di atas kanan
        let n = MathNode::Sup {
            base: Box::new(sym('f', SymbolClass::Letter)),
            sup: Box::new(sym('′', SymbolClass::Other)),
        };
        let l = layout(&n, &f, 1.0);
        assert_eq!(l.glyph_count(), 2);
        let sizes: Vec<f32> = l
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { size, .. } => Some(*size),
                _ => None,
            })
            .collect();
        assert!((sizes[1] - SCRIPT_SCALE).abs() < 1e-6, "prime scriptsize");
    }

    // ------------------------------------------------------------------
    // munder nyata / scriptlevel / mathvariant / spacing text — v1.0.4
    // ------------------------------------------------------------------

    /// Parse MathML & ambil node pertama (untuk smoke test layout).
    fn first_node(mathml: &str) -> MathNode {
        match crate::mathml::parse(mathml).unwrap() {
            MathNode::Row(items) => items.into_iter().next().unwrap(),
            other => other,
        }
    }

    #[test]
    fn munder_script_below_even_in_text_style() {
        let f = BuiltinStrokeFont;
        // munder MathML: script di bawah base APA PUN display style-nya
        let inner = first_node("<math><munder><mi>x</mi><mi>i</mi></munder></math>");
        let n = MathNode::Style {
            body: Box::new(inner),
            display: false,
        };
        let l = layout(&n, &f, 1.0);
        let glyphs: Vec<(char, f32, f32, f32)> = l
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { ch, x, y, size, .. } => Some((*ch, *x, *y, *size)),
                _ => None,
            })
            .collect();
        assert_eq!(glyphs.len(), 2, "{glyphs:?}");
        let (_, base_x, base_y, _) = glyphs.iter().find(|g| g.0 == 'x').copied().unwrap();
        let (_, sub_x, sub_y, sub_size) = glyphs.iter().find(|g| g.0 == 'i').copied().unwrap();
        assert!(base_y.abs() < 1e-6, "base di baseline");
        assert!(sub_y < base_y, "script di BAWAH base (bukan di samping): {glyphs:?}");
        // ter-center di bawah base — bukan terdorong ke kanan seperti msub
        let base_w = f.advance('x');
        assert!(
            sub_x < base_x + base_w,
            "script center di bawah base: base_x={base_x} sub_x={sub_x}"
        );
        // script 30% lebih kecil
        assert!((sub_size - SCRIPT_SCALE).abs() < 1e-6, "sub_size={sub_size}");
    }

    #[test]
    fn munder_display_mode_below_too() {
        let f = BuiltinStrokeFont;
        let n = first_node("<math><munder><mo>∑</mo><mi>i</mi></munder></math>");
        let l = layout(&n, &f, 1.0);
        let glyphs: Vec<(char, f32, f32)> = l
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { ch, x, y, .. } => Some((*ch, *x, *y)),
                _ => None,
            })
            .collect();
        let sum_y = glyphs.iter().find(|g| g.0 == '∑').unwrap().2;
        let sub_y = glyphs.iter().find(|g| g.0 == 'i').unwrap().2;
        assert!(sum_y.abs() < 1e-6 && sub_y < sum_y, "{glyphs:?}");
    }

    #[test]
    fn over_below_mark_extends_descent() {
        let f = BuiltinStrokeFont;
        // munder dengan accent bawah (U+0332 low line) -> mark di bawah
        let n = first_node("<math><munder><mi>x</mi><mo>\u{0332}</mo></munder></math>");
        let l = layout(&n, &f, 1.0);
        assert_eq!(l.glyph_count(), 2, "base + mark");
        // mark pada baseline (combining menggantung ke bawah), descent
        // bertambah, ascent tidak
        let base = layout(&MathNode::Symbol { ch: 'x', class: SymbolClass::Letter }, &f, 1.0);
        assert!(l.descent > base.descent, "descent bertambah: {}", l.descent);
        assert!((l.ascent - base.ascent).abs() < 1e-5, "ascent tetap");
        // Over dengan mark ATAS tetap memperpanjang ascent (regresi)
        let over = layout(
            &MathNode::Over {
                base: Box::new(MathNode::Symbol { ch: 'x', class: SymbolClass::Letter }),
                mark: '\u{0304}',
            },
            &f,
            1.0,
        );
        assert!(over.ascent > base.ascent, "mark atas tetap di atas");
    }

    #[test]
    fn font_math_marker_is_transparent() {
        let f = BuiltinStrokeFont;
        let inner = MathNode::Symbol {
            ch: 'x',
            class: SymbolClass::Letter,
        };
        let plain = layout(&inner, &f, 1.0);
        let marked = layout(
            &MathNode::Font {
                body: Box::new(inner.clone()),
                variant: crate::node::MathVariant::Math,
            },
            &f,
            1.0,
        );
        assert_eq!(plain, marked, "marker Font{{Math}} tidak mengubah layout");
    }

    #[test]
    fn font_script_variant_shrinks_size() {
        let f = BuiltinStrokeFont;
        let inner = || {
            MathNode::Symbol {
                ch: 'x',
                class: SymbolClass::Letter,
            }
        };
        let l = layout(
            &MathNode::Font {
                body: Box::new(inner()),
                variant: crate::node::MathVariant::Script,
            },
            &f,
            1.0,
        );
        let sizes: Vec<f32> = l
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { size, .. } => Some(*size),
                _ => None,
            })
            .collect();
        assert_eq!(sizes, vec![SCRIPT_SCALE], "scriptlevel 1 = 0.7em");
        // bersarang dua level = 0.49
        let l2 = layout(
            &MathNode::Font {
                body: Box::new(MathNode::Font {
                    body: Box::new(inner()),
                    variant: crate::node::MathVariant::Script,
                }),
                variant: crate::node::MathVariant::Script,
            },
            &f,
            1.0,
        );
        let sizes2: Vec<f32> = l2
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { size, .. } => Some(*size),
                _ => None,
            })
            .collect();
        assert!((sizes2[0] - SCRIPT_SCALE * SCRIPT_SCALE).abs() < 1e-6);
    }

    #[test]
    fn text_style_tightens_op_spacing() {
        let f = BuiltinStrokeFont;
        let row = || {
            MathNode::Row(vec![
                sym('1', SymbolClass::Digit),
                sym('+', SymbolClass::Operator),
                sym('2', SymbolClass::Digit),
            ])
        };
        let disp = layout(&row(), &f, 1.0);
        let text = layout(
            &MathNode::Style {
                body: Box::new(row()),
                display: false,
            },
            &f,
            1.0,
        );
        assert!(
            text.width < disp.width,
            "displaystyle=false merapatkan operator: {} < {}",
            text.width,
            disp.width
        );
        assert!((text.width - disp.width + 2.0 * (OP_SPACE - OP_SPACE_TEXT)).abs() < 1e-4);
    }

    #[test]
    fn enclose_rounded_longdiv_actuarial_polylines() {
        let f = BuiltinStrokeFont;
        let body = || Box::new(sym('x', SymbolClass::Letter));
        let pts_of = |k: crate::node::EncloseKind| {
            let l = layout(
                &MathNode::Enclose { body: body(), kind: k },
                &f,
                1.0,
            );
            l.elems
                .iter()
                .find_map(|e| match e {
                    LayoutElem::Polyline { pts, .. } => Some(pts.len()),
                    _ => None,
                })
                .unwrap_or(0)
        };
        assert_eq!(pts_of(crate::node::EncloseKind::Rounded), 9, "chamfer 8 sudut + tutup");
        assert_eq!(pts_of(crate::node::EncloseKind::Longdiv), 4, "kait + bar + dinding");
        assert_eq!(pts_of(crate::node::EncloseKind::Actuarial), 3, "bar + dinding");
        // lebar tetap lebih besar dari base (padding kotak)
        let ld = layout(
            &MathNode::Enclose { body: body(), kind: crate::node::EncloseKind::Longdiv },
            &f,
            1.0,
        );
        assert!(ld.width > layout(&body(), &f, 1.0).width);
    }

    // ------------------------------------------------------------------
    // mfrac linethickness / mspace / mtable align — v1.0.5
    // ------------------------------------------------------------------

    #[test]
    fn frac_linethickness_zero_has_no_rule() {
        let f = BuiltinStrokeFont;
        // mfrac linethickness="0" -> Stack tanpa bar: TIDAK ada Rule
        let barless = first_node(
            "<math><mfrac linethickness=\"0\"><mn>1</mn><mn>2</mn></mfrac></math>",
        );
        let l0 = layout(&barless, &f, 1.0);
        assert_eq!(
            l0.elems
                .iter()
                .filter(|e| matches!(e, LayoutElem::Rule { .. }))
                .count(),
            0,
            "linethickness 0: tanpa fraction rule"
        );
        assert_eq!(l0.glyph_count(), 2, "num & den tetap digambar");
        // mfrac default -> Frac dengan 1 rule (regresi)
        let default_frac =
            first_node("<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>");
        let l1 = layout(&default_frac, &f, 1.0);
        assert_eq!(
            l1.elems
                .iter()
                .filter(|e| matches!(e, LayoutElem::Rule { .. }))
                .count(),
            1,
            "mfrac default: 1 rule (bar)"
        );
    }

    #[test]
    fn mspace_scene_width() {
        let f = BuiltinStrokeFont;
        // lebar Space = em * size (unit scene). Pada pipeline default
        // (pipeline::DEFAULT_FONT_SIZE = 0.6): width="1em" = 0.6 unit
        // scene di frame Manim.
        let s = layout(&MathNode::Space(1.0), &f, 0.6);
        assert!((s.width - 0.6).abs() < 1e-6, "1em @0.6: {}", s.width);
        let s2 = layout(&MathNode::Space(0.5), &f, 1.0);
        assert!((s2.width - 0.5).abs() < 1e-6, "0.5em @1.0: {}", s2.width);
    }

    #[test]
    fn negative_space_narrows_row() {
        let f = BuiltinStrokeFont;
        let a = || MathNode::Symbol {
            ch: 'a',
            class: SymbolClass::Letter,
        };
        let plain = layout(&MathNode::Row(vec![a(), a()]), &f, 1.0);
        let kerned = layout(
            &MathNode::Row(vec![a(), MathNode::Space(-0.5), a()]),
            &f,
            1.0,
        );
        // lebar berkurang tepat 0.5em
        assert!((kerned.width - plain.width + 0.5).abs() < 1e-5);
        // glyph kedua bergeser mundur melewati lebar glyph pertama
        let xs: Vec<f32> = kerned
            .elems
            .iter()
            .filter_map(|e| match e {
                LayoutElem::Glyph { x, .. } => Some(*x),
                _ => None,
            })
            .collect();
        assert!(xs[1] < xs[0] + f.advance('a') + 1e-6, "xs = {xs:?}");
    }

    #[test]
    fn table_columnalign_positions() {
        let f = BuiltinStrokeFont;
        let glyphs_x = |l: &Layout| -> Vec<f32> {
            l.elems
                .iter()
                .filter_map(|e| match e {
                    LayoutElem::Glyph { x, .. } => Some(*x),
                    _ => None,
                })
                .collect()
        };
        let ml = |align: &str| {
            format!(
                "<math><mtable columnalign=\"{align}\"><mtr><mtd><mn>1</mn></mtd></mtr>\
                 <mtr><mtd><mn>333</mn></mtd></mtr></mtable></math>"
            )
        };
        // left: kedua glyph mulai di tepi kiri kolom (x=0)
        let left = layout(&first_node(&ml("left")), &f, 1.0);
        let xs_left = glyphs_x(&left);
        assert!(
            xs_left[0].abs() < 1e-5 && xs_left[1].abs() < 1e-5,
            "left: {xs_left:?}"
        );
        // center (default): glyph pendek ter-center (x > 0), glyph
        // selebar kolom di x=0
        let center = layout(&first_node(&ml("center")), &f, 1.0);
        let xs_center = glyphs_x(&center);
        assert!(xs_center[1].abs() < 1e-5, "center lebar: {xs_center:?}");
        assert!(xs_center[0] > 0.05, "center pendek: {xs_center:?}");
        // right: tepi kanan kedua glyph sejajar
        let right = layout(&first_node(&ml("right")), &f, 1.0);
        let xs_right = glyphs_x(&right);
        let w1 = f.advance('1');
        let w3 = f.advance('3') * 3.0;
        assert!(
            ((xs_right[0] + w1) - (xs_right[1] + w3)).abs() < 1e-5,
            "right: {xs_right:?}"
        );
        assert!(xs_right[0] > 0.05, "right pendek: {xs_right:?}");
        // satu nilai berlaku untuk semua kolom berikutnya (repeat last)
        let ml2 = "<math><mtable columnalign=\"right\"><mtr><mtd><mn>1</mn></mtd>\
                   <mtd><mn>2</mn></mtd></mtr><mtr><mtd><mn>333</mn></mtd>\
                   <mtd><mn>44</mn></mtd></mtr></mtable></math>";
        let l2 = layout(&first_node(ml2), &f, 1.0);
        let xs2 = glyphs_x(&l2);
        // 7 glyph urut baris-major: [r0: '1','2'; r1: '3','3','3','4','4']
        // kolom 0: tepi kanan '1' vs '333' sejajar
        assert!(
            ((xs2[0] + f.advance('1')) - (xs2[4] + f.advance('3'))).abs() < 1e-5,
            "kolom 0 right: {xs2:?}"
        );
        // kolom 1 juga right (nilai terakhir diulang): '2' vs '44'
        assert!(
            ((xs2[1] + f.advance('2')) - (xs2[6] + f.advance('4'))).abs() < 1e-5,
            "kolom 1 right (repeat last): {xs2:?}"
        );
    }

    #[test]
    fn table_rowalign_positions() {
        let f = BuiltinStrokeFont;
        // satu baris dua sel: frac 1/2 (tinggi) & digit 9 (pendek)
        let ml = |align: &str| {
            format!(
                "<math><mtable rowalign=\"{align}\"><mtr>\
                 <mtd><mfrac><mn>1</mn><mn>2</mn></mfrac></mtd>\
                 <mtd><mn>9</mn></mtd></mtr></mtable></math>"
            )
        };
        let glyph_y = |l: &Layout, ch: char| -> f32 {
            l.elems
                .iter()
                .find_map(|e| match e {
                    LayoutElem::Glyph { ch: c, y, .. } if *c == ch => Some(*y),
                    _ => None,
                })
                .unwrap()
        };
        // top: baseline digit 9 == baseline num frac (kedua tepi atas di
        // band top, ascent glyph sama-sama font.ascent())
        let top = layout(&first_node(&ml("top")), &f, 1.0);
        assert!(
            (glyph_y(&top, '9') - glyph_y(&top, '1')).abs() < 1e-5,
            "top: tepi atas 9 & frac sejajar"
        );
        // bottom: baseline digit 9 == baseline den frac (tepi bawah
        // sejajar di band bottom, descent glyph sama)
        let bottom = layout(&first_node(&ml("bottom")), &f, 1.0);
        assert!(
            (glyph_y(&bottom, '9') - glyph_y(&bottom, '2')).abs() < 1e-5,
            "bottom: tepi bawah 9 & frac sejajar"
        );
        assert!(
            glyph_y(&top, '9') > glyph_y(&bottom, '9'),
            "top harus lebih tinggi dari bottom"
        );
        // center (default): di antara keduanya
        let center = layout(&first_node(&ml("center")), &f, 1.0);
        let (yt, yc, yb) = (
            glyph_y(&top, '9'),
            glyph_y(&center, '9'),
            glyph_y(&bottom, '9'),
        );
        assert!(yc > yb && yc < yt, "center di antara: {yt} {yc} {yb}");
    }
}
