//! Konversi XmlElem -> MathNode. (Dipecah dari mathml.rs — verbatim.)

use super::xml::{parse_xml, XmlElem};
use crate::error::MathError;
use crate::node::{classify, MathNode, SymbolClass};
pub fn parse(mathml: &str) -> Result<MathNode, MathError> {
    let root = parse_xml(mathml)?;
    if root.tag != "math" {
        // toleran: kalau user kasih elemen dalam langsung (mis. mfrac)
        return elem_to_node(&root);
    }
    let children = root.child_elems();
    let mut nodes = Vec::new();
    for e in children {
        nodes.push(elem_to_node(e)?);
    }
    Ok(MathNode::Row(nodes))
}

pub(super) fn elem_to_node(e: &XmlElem) -> Result<MathNode, MathError> {
    match e.tag.as_str() {
        "math" | "mrow" | "mstyle" | "mpadded" | "semantics" => {
            let mut nodes = Vec::new();
            for c in e.child_elems() {
                nodes.push(elem_to_node(c)?);
            }
            Ok(MathNode::Row(nodes))
        }
        "mi" | "mn" | "mo" | "mtext" | "ms" => {
            let text = e.text();
            if text.is_empty() {
                return Ok(MathNode::Space(0.0));
            }
            // mathvariant="normal" memaksa upright (class Other)
            let forced_normal = e
                .attr("mathvariant")
                .map(|v| v == "normal")
                .unwrap_or(false);
            let class = match e.tag.as_str() {
                "mi" => {
                    if forced_normal {
                        SymbolClass::Other
                    } else {
                        SymbolClass::Letter
                    }
                }
                "mn" => SymbolClass::Digit,
                "mo" => classify(text.chars().next().unwrap_or(' ')),
                _ => SymbolClass::Other,
            };
            let chars: Vec<char> = text.chars().collect();
            if chars.len() == 1 {
                Ok(MathNode::Symbol {
                    ch: chars[0],
                    class,
                })
            } else {
                // multi-char: tiap char jadi symbol dengan class sama
                Ok(MathNode::Row(
                    chars
                        .into_iter()
                        .map(|ch| MathNode::Symbol { ch, class })
                        .collect(),
                ))
            }
        }
        "mfrac" => {
            let kids = e.child_elems();
            if kids.len() < 2 {
                return Err(MathError::MathMLParse("mfrac butuh 2 anak".into()));
            }
            Ok(MathNode::Frac {
                num: Box::new(elem_to_node(kids[0])?),
                den: Box::new(elem_to_node(kids[1])?),
            })
        }
        "msqrt" => {
            let mut nodes = Vec::new();
            for c in e.child_elems() {
                nodes.push(elem_to_node(c)?);
            }
            Ok(MathNode::Sqrt {
                body: Box::new(MathNode::Row(nodes)),
            })
        }
        "mroot" => {
            let kids = e.child_elems();
            if kids.len() < 2 {
                return Err(MathError::MathMLParse("mroot butuh 2 anak".into()));
            }
            Ok(MathNode::Root {
                body: Box::new(elem_to_node(kids[0])?),
                index: Box::new(elem_to_node(kids[1])?),
            })
        }
        "mover" | "munder" => {
            // accent di atas (mover). Brace (⏞/⏟ atau "overbrace"/
            // "underbrace", biasanya <mo stretchy="false">) diarahkan ke
            // jalur brace yang sama dengan LaTeX (`\overbrace`).
            // Documented partial: munder non-brace di-approximate
            // digambar di atas base.
            let kids = e.child_elems();
            if kids.len() < 2 {
                return Err(MathError::MathMLParse(format!("{} butuh 2 anak", e.tag)));
            }
            let base = elem_to_node(kids[0])?;
            let mark_str = kids[1].text();
            match mark_str.trim() {
                "⏞" | "overbrace" => {
                    return Ok(MathNode::Over {
                        base: Box::new(base),
                        mark: crate::node::MARK_OVERBRACE,
                        label: None,
                    });
                }
                "⏟" | "underbrace" => {
                    return Ok(MathNode::Over {
                        base: Box::new(base),
                        mark: crate::node::MARK_UNDERBRACE,
                        label: None,
                    });
                }
                _ => {}
            }
            let mark = mark_str.chars().next().unwrap_or('^');
            Ok(MathNode::Over {
                base: Box::new(base),
                mark,
                label: None,
            })
        }
        "mtable" => {
            // mtable -> Matrix tanpa delimiter; mtr = baris, mtd = cell
            let mut rows = Vec::new();
            for tr in e.child_elems() {
                if tr.tag == "mtr" {
                    let mut cells = Vec::new();
                    for td in tr.child_elems() {
                        let cell = if td.tag == "mtd" {
                            let mut inner = Vec::new();
                            for c in td.child_elems() {
                                inner.push(elem_to_node(c)?);
                            }
                            MathNode::Row(inner)
                        } else {
                            elem_to_node(td)?
                        };
                        cells.push(cell);
                    }
                    if !cells.is_empty() {
                        rows.push(cells);
                    }
                }
            }
            if rows.is_empty() {
                return Err(MathError::MathMLParse("mtable tanpa mtr".into()));
            }
            Ok(MathNode::Matrix {
                rows,
                delim: crate::node::MatrixDelim::None,
            })
        }
        "mphantom" => {
            // approximasi lebar konten: 0.5em per karakter
            let n = e.text().chars().count().max(1) as f32;
            Ok(MathNode::Space(0.5 * n))
        }
        "maction" => {
            // padanan KaTeX/Manim: ambil cabang aktif pertama
            let kids = e.child_elems();
            if kids.is_empty() {
                return Ok(MathNode::Space(0.0));
            }
            elem_to_node(kids[0])
        }
        "msub" => two_children(e, |base, sub| MathNode::Sub { base, sub }),
        "msup" => two_children(e, |base, sup| MathNode::Sup { base, sup }),
        "msubsup" => {
            let kids = e.child_elems();
            if kids.len() < 3 {
                return Err(MathError::MathMLParse("msubsup butuh 3 anak".into()));
            }
            Ok(MathNode::SubSup {
                base: Box::new(elem_to_node(kids[0])?),
                sub: Box::new(elem_to_node(kids[1])?),
                sup: Box::new(elem_to_node(kids[2])?),
            })
        }
        "mspace" => {
            let w = e.attr("width").and_then(parse_length_em).unwrap_or(0.3);
            Ok(MathNode::Space(w))
        }
        // element yang tidak dikenal: perlakukan sebagai row (lenient)
        other => {
            let _ = other;
            let mut nodes = Vec::new();
            for c in e.child_elems() {
                nodes.push(elem_to_node(c)?);
            }
            Ok(MathNode::Row(nodes))
        }
    }
}

pub(super) fn two_children(
    e: &XmlElem,
    f: impl Fn(Box<MathNode>, Box<MathNode>) -> MathNode,
) -> Result<MathNode, MathError> {
    let kids = e.child_elems();
    if kids.len() < 2 {
        return Err(MathError::MathMLParse(format!("{} butuh 2 anak", e.tag)));
    }
    Ok(f(
        Box::new(elem_to_node(kids[0])?),
        Box::new(elem_to_node(kids[1])?),
    ))
}

/// "0.5em", "1ex", "2px" -> em (approx: 1ex=0.5em, 1px=0.01em).
pub(super) fn parse_length_em(s: &str) -> Option<f32> {
    let s = s.trim();
    let (num, unit) = s.split_at(s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len()));
    let v: f32 = num.trim().parse().ok()?;
    let mult = match unit {
        "em" => 1.0,
        "ex" => 0.5,
        "px" => 0.01,
        "pt" => 0.013,
        "%" => 0.01,
        _ => 1.0,
    };
    Some(v * mult)
}
