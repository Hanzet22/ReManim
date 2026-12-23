//! MathML parser (rewrite penuh).
//!
//! XML tokenizer ditulis tangan (tanpa dependency) supaya crate tetap
//! ringan dan aman untuk build WASM. Element yang didukung:
//! `math mrow mi mn mo mtext ms mfrac msqrt msub msup msubsup mspace
//! mstyle mpadded semantics` + `mroot mover munder mtable mtr mtd
//! mphantom maction` + `mathvariant`.

use crate::error::MathError;
use crate::node::{classify, MathNode, SymbolClass};

// ---------------------------------------------------------------------------
// Mini XML tree
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct XmlElem {
    tag: String,
    attrs: Vec<(String, String)>,
    children: Vec<XmlNode>,
}

#[derive(Debug, Clone)]
enum XmlNode {
    Elem(XmlElem),
    Text(String),
}

/// Entity XML dasar + numeric references.
fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let bytes: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == '&' {
            // cari ';'
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] != ';' && j - i < 12 {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == ';' {
                let name: String = bytes[i + 1..j].iter().collect();
                let rep = match name.as_str() {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ => {
                        if let Some(hex) = name.strip_prefix("#x").or(name.strip_prefix("#X")) {
                            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
                        } else if let Some(dec) = name.strip_prefix('#') {
                            dec.parse::<u32>().ok().and_then(char::from_u32)
                        } else {
                            None
                        }
                    }
                };
                if let Some(c) = rep {
                    out.push(c);
                    i = j + 1;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn parse_xml(src: &str) -> Result<XmlElem, MathError> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut stack: Vec<(XmlElem, usize)> = Vec::new(); // (elem belum selesai, posisi mulai children)
    let mut roots: Vec<XmlElem> = Vec::new();

    let flush_text = |text: &mut String,
                      stack: &mut Vec<(XmlElem, usize)>,
                      _roots: &mut Vec<XmlElem>| {
        let t = text.trim();
        if !t.is_empty() {
            let node = XmlNode::Text(decode_entities(t));
            if let Some((elem, _)) = stack.last_mut() {
                elem.children.push(node);
            }
        }
        text.clear();
    };

    let mut text = String::new();
    while i < chars.len() {
        if chars[i] == '<' {
            // cari '>'
            let mut j = i + 1;
            let mut in_quote: Option<char> = None;
            while j < chars.len() {
                let c = chars[j];
                if let Some(q) = in_quote {
                    if c == q {
                        in_quote = None;
                    }
                } else if c == '"' || c == '\'' {
                    in_quote = Some(c);
                } else if c == '>' {
                    break;
                }
                j += 1;
            }
            if j >= chars.len() {
                return Err(MathError::MathMLParse(
                    "tag tidak ditutup dengan '>'".into(),
                ));
            }
            let tag_src: String = chars[i + 1..j].iter().collect();
            i = j + 1;
            flush_text(&mut text, &mut stack, &mut roots);

            let tag_src = tag_src.trim().to_string();
            if tag_src.starts_with('?') || tag_src.starts_with('!') {
                continue; // <?xml?> / <!DOCTYPE> / komentar <!---->
            }
            if let Some(close) = tag_src.strip_prefix('/') {
                // </tag>
                let close = close.trim().to_string();
                let (elem, _) = stack.pop().ok_or_else(|| {
                    MathError::MathMLParse(format!("</{close}> tanpa tag pembuka"))
                })?;
                if elem.tag != close {
                    return Err(MathError::MathMLParse(format!(
                        "tag tidak cocok: <{}> ditutup </{close}>",
                        elem.tag
                    )));
                }
                if let Some((parent, _)) = stack.last_mut() {
                    parent.children.push(XmlNode::Elem(elem));
                } else {
                    roots.push(elem);
                }
            } else {
                let self_closing = tag_src.ends_with('/');
                let tag_src = tag_src.trim_end_matches('/').trim().to_string();
                let elem = parse_tag(&tag_src)?;
                if !self_closing {
                    stack.push((elem, 0));
                } else if let Some((parent, _)) = stack.last_mut() {
                    parent.children.push(XmlNode::Elem(elem));
                } else {
                    roots.push(elem);
                }
            }
        } else {
            text.push(chars[i]);
            i += 1;
        }
    }
    if !stack.is_empty() {
        return Err(MathError::MathMLParse(format!(
            "tag <{}> tidak pernah ditutup",
            stack.last().unwrap().0.tag
        )));
    }
    roots
        .into_iter()
        .next()
        .ok_or_else(|| MathError::MathMLParse("tidak ada element ditemukan".into()))
}

fn parse_tag(src: &str) -> Result<XmlElem, MathError> {
    let mut parts = src.splitn(2, char::is_whitespace);
    let tag = parts.next().unwrap_or("").to_string();
    let mut elem = XmlElem {
        tag: tag.clone(),
        attrs: Vec::new(),
        children: Vec::new(),
    };
    if let Some(rest) = parts.next() {
        let rest: Vec<char> = rest.chars().collect();
        let mut i = 0;
        while i < rest.len() {
            while i < rest.len() && rest[i].is_whitespace() {
                i += 1;
            }
            let start = i;
            while i < rest.len() && rest[i] != '=' {
                i += 1;
            }
            let name: String = rest[start..i].iter().collect();
            let name = name.trim().to_string();
            while i < rest.len() && rest[i] != '"' && rest[i] != '\'' {
                i += 1;
            }
            if i >= rest.len() {
                break;
            }
            let quote = rest[i];
            i += 1;
            let vstart = i;
            while i < rest.len() && rest[i] != quote {
                i += 1;
            }
            let value: String = rest[vstart..i.min(rest.len())].iter().collect();
            i += 1;
            elem.attrs.push((name, decode_entities(&value)));
        }
    }
    Ok(elem)
}

impl XmlElem {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    fn child_elems(&self) -> Vec<&XmlElem> {
        self.children
            .iter()
            .filter_map(|c| match c {
                XmlNode::Elem(e) => Some(e),
                XmlNode::Text(_) => None,
            })
            .collect()
    }

    fn text(&self) -> String {
        let mut out = String::new();
        for c in &self.children {
            if let XmlNode::Text(t) = c {
                out.push_str(t);
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// MathML -> MathNode
// ---------------------------------------------------------------------------

/// Parse markup MathML menjadi MathNode.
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

fn elem_to_node(e: &XmlElem) -> Result<MathNode, MathError> {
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
            // accent di atas (mover) — munder di-approximate sama
            // (documented partial: underrscript digambar di atas).
            let kids = e.child_elems();
            if kids.len() < 2 {
                return Err(MathError::MathMLParse(format!("{} butuh 2 anak", e.tag)));
            }
            let base = elem_to_node(kids[0])?;
            let mark_text = kids[1].text();
            let mark = mark_text.chars().next().unwrap_or('^');
            Ok(MathNode::Over {
                base: Box::new(base),
                mark,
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

fn two_children(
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
fn parse_length_em(s: &str) -> Option<f32> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_row() {
        let n = parse("<math><mi>a</mi><mo>+</mo><mn>1</mn></math>").unwrap();
        match n {
            MathNode::Row(items) => {
                assert_eq!(items.len(), 3);
                assert_eq!(
                    items[0],
                    MathNode::Symbol {
                        ch: 'a',
                        class: SymbolClass::Letter
                    }
                );
                assert_eq!(
                    items[2],
                    MathNode::Symbol {
                        ch: '1',
                        class: SymbolClass::Digit
                    }
                );
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn frac_and_sqrt() {
        let n = parse("<math><mfrac><mn>1</mn><mn>2</mn></mfrac><msqrt><mi>x</mi></msqrt></math>")
            .unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(items[0], MathNode::Frac { .. }));
                assert!(matches!(items[1], MathNode::Sqrt { .. }));
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn nested_frac() {
        let n = parse("<math><mfrac><mfrac><mn>1</mn><mn>2</mn></mfrac><mn>3</mn></mfrac></math>")
            .unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Frac { num, den } => {
                    assert!(matches!(**num, MathNode::Frac { .. }));
                    assert!(matches!(**den, MathNode::Symbol { ch: '3', .. }));
                }
                _ => panic!("harus Frac"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn entities() {
        let n = parse("<math><mo>&lt;</mo><mn>3</mn></math>").unwrap();
        match n {
            MathNode::Row(items) => {
                assert_eq!(
                    items[0],
                    MathNode::Symbol {
                        ch: '<',
                        class: SymbolClass::Relation
                    }
                );
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn xml_attrs_and_selfclosing() {
        let n = parse("<math><mspace width=\"0.5em\"/><mi>x</mi></math>").unwrap();
        match n {
            MathNode::Row(items) => {
                assert_eq!(items[0], MathNode::Space(0.5));
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn mtable_becomes_matrix() {
        let n = parse(
            "<math><mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr>
             <mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable></math>",
        )
        .unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Matrix { rows, delim } => {
                    assert_eq!(rows.len(), 2);
                    assert_eq!(rows[0].len(), 2);
                    assert_eq!(*delim, crate::node::MatrixDelim::None);
                }
                other => panic!("harus Matrix, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn mroot_and_mover() {
        let n = parse("<math><mroot><mi>x</mi><mn>3</mn></mroot></math>").unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(items[0], MathNode::Root { .. }));
            }
            _ => panic!("harus Row"),
        }
        let n2 = parse("<math><mover><mi>x</mi><mo>^</mo></mover></math>").unwrap();
        match n2 {
            MathNode::Row(items) => match &items[0] {
                MathNode::Over { mark, .. } => assert_eq!(*mark, '^'),
                other => panic!("harus Over, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn mathvariant_normal_forces_upright() {
        let n = parse("<math><mi mathvariant=\"normal\">x</mi></math>").unwrap();
        match n {
            MathNode::Row(items) => assert_eq!(
                items[0],
                MathNode::Symbol {
                    ch: 'x',
                    class: SymbolClass::Other
                }
            ),
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn mphantom_becomes_space() {
        let n = parse("<math><mphantom>abc</mphantom></math>").unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(items[0], MathNode::Space(w) if w > 0.0));
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn maction_takes_first_branch() {
        let n = parse("<math><maction actiontype=\"toggle\"><mi>a</mi><mi>b</mi></maction></math>")
            .unwrap();
        match n {
            MathNode::Row(items) => assert_eq!(
                items[0],
                MathNode::Symbol {
                    ch: 'a',
                    class: SymbolClass::Letter
                }
            ),
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn error_unclosed() {
        // </math> menutup <mi> yang belum ditutup -> tag mismatch -> error
        assert!(parse("<math><mi>a</math>").is_err());
    }
}
