//! MathML parser (rewrite penuh).
//!
//! XML tokenizer ditulis tangan (tanpa dependency) supaya crate tetap
//! ringan dan aman untuk build WASM. Element yang didukung:
//! `math mrow mi mn mo mtext ms mfrac msqrt msub msup msubsup mspace
//! mstyle mpadded semantics`.

use crate::error::MathError;
use crate::latex::LatexError;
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

    let flush_text =
        |text: &mut String, stack: &mut Vec<(XmlElem, usize)>, _roots: &mut Vec<XmlElem>| {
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
        "math" | "mrow" | "mpadded" | "semantics" | "merror" => {
            let mut nodes = Vec::new();
            for c in e.child_elems() {
                nodes.push(elem_to_node(c)?);
            }
            Ok(MathNode::Row(nodes))
        }
        "mstyle" => {
            // simpan attrs minimal: displaystyle & mathvariant
            let mut nodes = Vec::new();
            for c in e.child_elems() {
                nodes.push(elem_to_node(c)?);
            }
            // satu anak -> langsung (hindari double-wrap Row)
            let mut node = match nodes.len() {
                1 => nodes.pop().unwrap(),
                _ => MathNode::Row(nodes),
            };
            if let Some(v) = e.attr("mathvariant").and_then(parse_mathvariant) {
                node = MathNode::Font {
                    body: Box::new(node),
                    variant: v,
                };
            }
            if let Some(ds) = e.attr("displaystyle") {
                node = MathNode::Style {
                    body: Box::new(node),
                    display: ds == "true",
                };
            }
            Ok(node)
        }
        "menclose" => {
            // notation: box / box-notch -> kotak poliline,
            // updiagonalstrike -> \not, top/bottom -> \overline/\underline
            let notation = e.attr("notation").unwrap_or("box").to_string();
            let mut nodes = Vec::new();
            for c in e.child_elems() {
                nodes.push(elem_to_node(c)?);
            }
            let body = Box::new(match nodes.len() {
                1 => nodes.pop().unwrap(),
                _ => MathNode::Row(nodes),
            });
            if notation.contains("updiagonalstrike") || notation.contains("slash") {
                Ok(MathNode::Not { body })
            } else if notation.contains("notch") {
                Ok(MathNode::Enclose {
                    body,
                    kind: crate::node::EncloseKind::BoxNotch,
                })
            } else if notation.contains("top") {
                Ok(MathNode::OverUnder { base: body, over: true })
            } else if notation.contains("bottom") {
                Ok(MathNode::OverUnder { base: body, over: false })
            } else {
                Ok(MathNode::Enclose {
                    body,
                    kind: crate::node::EncloseKind::Box,
                })
            }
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
            // satu anak Row -> langsung (hindari double-wrap pada
            // round-trip latex -> mathml -> node)
            let body = match nodes.len() {
                1 => nodes.pop().unwrap(),
                _ => MathNode::Row(nodes),
            };
            Ok(MathNode::Sqrt { body: Box::new(body) })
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
            // anak kedua berupa mark accent tunggal -> Over (perilaku lama);
            // kalau struktur (mrow/argumen script) -> Limits (overset /
            // limits big-op).
            let kids = e.child_elems();
            if kids.len() < 2 {
                return Err(MathError::MathMLParse(format!("{} butuh 2 anak", e.tag)));
            }
            let base = elem_to_node(kids[0])?;
            let mark_text = kids[1].text();
            let is_over = e.tag == "mover";
            if mark_text.chars().count() == 1 && is_accent_mark(&mark_text) {
                let mark = mark_text.chars().next().unwrap_or('^');
                Ok(MathNode::Over {
                    base: Box::new(base),
                    mark,
                })
            } else {
                let script = elem_to_node(kids[1])?;
                if is_over {
                    Ok(MathNode::Limits {
                        base: Box::new(base),
                        sub: None,
                        sup: Some(Box::new(script)),
                    })
                } else {
                    Ok(MathNode::Limits {
                        base: Box::new(base),
                        sub: Some(Box::new(script)),
                        sup: None,
                    })
                }
            }
        }
        "munderover" => {
            // base dengan sub di bawah + sup di atas -> Limits
            let kids = e.child_elems();
            if kids.len() < 3 {
                return Err(MathError::MathMLParse("munderover butuh 3 anak".into()));
            }
            Ok(MathNode::Limits {
                base: Box::new(elem_to_node(kids[0])?),
                sub: Some(Box::new(elem_to_node(kids[1])?)),
                sup: Some(Box::new(elem_to_node(kids[2])?)),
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
            if e.child_elems().is_empty() {
                // perilaku lama: teks polos -> approximasi 0.5em/karakter
                let n = e.text().chars().count().max(1) as f32;
                Ok(MathNode::Space(0.5 * n))
            } else {
                // konten terstruktur (dari round-trip LaTeX) -> Phantom
                let mut nodes = Vec::new();
                for c in e.child_elems() {
                    nodes.push(elem_to_node(c)?);
                }
                let body = match nodes.len() {
                    1 => nodes.pop().unwrap(),
                    _ => MathNode::Row(nodes),
                };
                Ok(MathNode::Phantom {
                    body: Box::new(body),
                    horizontal: e.attr("horizontal").map(|v| v == "true").unwrap_or(false),
                })
            }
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

/// Apakah string adalah mark accent tunggal (untuk mover/munder ->
/// Over, bukan Limits).
fn is_accent_mark(s: &str) -> bool {
    matches!(
        s,
        "^" | "~" | "\u{0304}" | "\u{0307}" | "\u{0308}" | "\u{20D7}" | "\u{203E}"
    )
}

/// mathvariant -> MathVariant (yang dikenali; lainnya diabaikan).
fn parse_mathvariant(v: &str) -> Option<crate::node::MathVariant> {
    use crate::node::MathVariant::*;
    match v {
        "normal" => Some(Normal),
        "bold" => Some(Bold),
        "italic" => Some(Italic),
        "sans-serif" => Some(Sans),
        _ => None,
    }
}

fn mathvariant_name(v: crate::node::MathVariant) -> &'static str {
    use crate::node::MathVariant::*;
    match v {
        Normal => "normal",
        Bold => "bold",
        Italic => "italic",
        Sans => "sans-serif",
        Math => "normal",
    }
}

// ---------------------------------------------------------------------------
// Converter dua arah: LaTeX <-> MathML
// ---------------------------------------------------------------------------

/// Escape karakter XML dalam text content.
fn push_escaped(out: &mut String, ch: char) {
    match ch {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        c => out.push(c),
    }
}

/// Tag token untuk Symbol sesuai class-nya.
fn token_tag(class: crate::node::SymbolClass) -> &'static str {
    use crate::node::SymbolClass::*;
    match class {
        Digit => "mn",
        Letter => "mi",
        Operator | Relation | Open | Close | Punct => "mo",
        Other => "mtext",
    }
}

/// Serialize MathNode -> markup MathML (tanpa wrapper `<math>`).
fn node_to_mathml(node: &MathNode, out: &mut String) {
    use crate::node::EncloseKind;
    match node {
        MathNode::Row(items) => {
            out.push_str("<mrow>");
            for i in items {
                node_to_mathml(i, out);
            }
            out.push_str("</mrow>");
        }
        MathNode::Symbol { ch, class } => {
            let tag = token_tag(*class);
            out.push('<');
            out.push_str(tag);
            out.push('>');
            push_escaped(out, *ch);
            out.push_str("</");
            out.push_str(tag);
            out.push('>');
        }
        MathNode::Frac { num, den } => {
            out.push_str("<mfrac>");
            node_to_mathml(num, out);
            node_to_mathml(den, out);
            out.push_str("</mfrac>");
        }
        MathNode::Sqrt { body } => {
            out.push_str("<msqrt>");
            node_to_mathml(body, out);
            out.push_str("</msqrt>");
        }
        MathNode::Root { body, index } => {
            out.push_str("<mroot>");
            node_to_mathml(body, out);
            node_to_mathml(index, out);
            out.push_str("</mroot>");
        }
        MathNode::Over { base, mark } => {
            out.push_str("<mover>");
            node_to_mathml(base, out);
            out.push_str("<mo>");
            push_escaped(out, *mark);
            out.push_str("</mo></mover>");
        }
        MathNode::Sub { base, sub } => {
            out.push_str("<msub>");
            node_to_mathml(base, out);
            node_to_mathml(sub, out);
            out.push_str("</msub>");
        }
        MathNode::Sup { base, sup } => {
            out.push_str("<msup>");
            node_to_mathml(base, out);
            node_to_mathml(sup, out);
            out.push_str("</msup>");
        }
        MathNode::SubSup { base, sub, sup } => {
            out.push_str("<msubsup>");
            node_to_mathml(base, out);
            node_to_mathml(sub, out);
            node_to_mathml(sup, out);
            out.push_str("</msubsup>");
        }
        MathNode::Binom { top, bottom } => {
            // binomial = mfrac tanpa garis + kurung
            out.push_str("<mrow><mo>(</mo><mfrac linethickness=\"0\">");
            node_to_mathml(top, out);
            node_to_mathml(bottom, out);
            out.push_str("</mfrac><mo>)</mo></mrow>");
        }
        MathNode::Matrix { rows, delim } => {
            let (open, close): (Option<char>, Option<char>) = match delim {
                crate::node::MatrixDelim::None => (None, None),
                crate::node::MatrixDelim::Paren => (Some('('), Some(')')),
                crate::node::MatrixDelim::Bracket => (Some('['), Some(']')),
                crate::node::MatrixDelim::Brace | crate::node::MatrixDelim::Cases => {
                    (Some('{'), Some('}'))
                }
                crate::node::MatrixDelim::Bar => (Some('|'), Some('|')),
            };
            if delim == &crate::node::MatrixDelim::Cases {
                // cases: kurawal kiri saja
                out.push_str("<mrow><mo>{</mo>");
                push_table(rows, out);
                out.push_str("</mrow>");
            } else if open.is_some() {
                out.push_str("<mrow><mo>");
                push_escaped(out, open.unwrap());
                out.push_str("</mo>");
                push_table(rows, out);
                out.push_str("<mo>");
                push_escaped(out, close.unwrap());
                out.push_str("</mo></mrow>");
            } else {
                push_table(rows, out);
            }
        }
        MathNode::Space(em) => {
            out.push_str(&format!("<mspace width=\"{em}em\"/>"));
        }
        MathNode::Style { body, display } => {
            out.push_str(&format!(
                "<mstyle displaystyle=\"{}\">",
                if *display { "true" } else { "false" }
            ));
            node_to_mathml(body, out);
            out.push_str("</mstyle>");
        }
        MathNode::Font { body, variant } => {
            out.push_str(&format!(
                "<mstyle mathvariant=\"{}\">",
                mathvariant_name(*variant)
            ));
            node_to_mathml(body, out);
            out.push_str("</mstyle>");
        }
        MathNode::Limits { base, sub, sup } => match (sub, sup) {
            (Some(s), Some(p)) => {
                out.push_str("<munderover>");
                node_to_mathml(base, out);
                node_to_mathml(s, out);
                node_to_mathml(p, out);
                out.push_str("</munderover>");
            }
            (Some(s), None) => {
                out.push_str("<munder>");
                node_to_mathml(base, out);
                node_to_mathml(s, out);
                out.push_str("</munder>");
            }
            (None, Some(p)) => {
                out.push_str("<mover>");
                node_to_mathml(base, out);
                node_to_mathml(p, out);
                out.push_str("</mover>");
            }
            (None, None) => node_to_mathml(base, out),
        },
        MathNode::Stack { rows } => {
            out.push_str("<mtable>");
            for r in rows {
                out.push_str("<mtr><mtd>");
                node_to_mathml(r, out);
                out.push_str("</mtd></mtr>");
            }
            out.push_str("</mtable>");
        }
        MathNode::Phantom { body, horizontal } => {
            // attr horizontal = ekstensi ReManim (MathML mphantom asli
            // mempertahankan tinggi+lebar)
            if *horizontal {
                out.push_str("<mphantom horizontal=\"true\">");
            } else {
                out.push_str("<mphantom>");
            }
            node_to_mathml(body, out);
            out.push_str("</mphantom>");
        }
        MathNode::Not { body } => {
            out.push_str("<menclose notation=\"updiagonalstrike\">");
            node_to_mathml(body, out);
            out.push_str("</menclose>");
        }
        MathNode::OverUnder { base, over } => {
            out.push_str(&format!(
                "<menclose notation=\"{}\">",
                if *over { "top" } else { "bottom" }
            ));
            node_to_mathml(base, out);
            out.push_str("</menclose>");
        }
        MathNode::Brace { body, label, over } => {
            // kurawal horizontal via mover/munder dengan glyph bracket;
            // label = anak kedua dari mover/munder luar (nested)
            let (tag, mark) = if *over {
                ("mover", '\u{23DE}')
            } else {
                ("munder", '\u{23DF}')
            };
            if let Some(label) = label {
                out.push_str(&format!("<{tag}>"));
                out.push_str(&format!("<{tag}>"));
                node_to_mathml(body, out);
                out.push_str(&format!("<mo>{mark}</mo></{tag}>"));
                node_to_mathml(label, out);
                out.push_str(&format!("</{tag}>"));
            } else {
                out.push_str(&format!("<{tag}>"));
                node_to_mathml(body, out);
                out.push_str(&format!("<mo>{mark}</mo></{tag}>"));
            }
        }
        MathNode::Enclose { body, kind } => {
            let nota = match kind {
                EncloseKind::Box => "box",
                EncloseKind::BoxNotch => "box-notch",
            };
            out.push_str(&format!("<menclose notation=\"{nota}\">"));
            node_to_mathml(body, out);
            out.push_str("</menclose>");
        }
    }
}

/// mtable dari baris matriks.
fn push_table(rows: &[Vec<MathNode>], out: &mut String) {
    out.push_str("<mtable>");
    for r in rows {
        out.push_str("<mtr>");
        for cell in r {
            out.push_str("<mtd>");
            node_to_mathml(cell, out);
            out.push_str("</mtd>");
        }
        out.push_str("</mtr>");
    }
    out.push_str("</mtable>");
}

/// Char Unicode -> perintah LaTeX (peta balik dari `symbol_map`).
fn char_to_command(ch: char) -> Option<&'static str> {
    Some(match ch {
        // greek
        'α' => "alpha", 'β' => "beta", 'γ' => "gamma", 'δ' => "delta",
        'ε' => "epsilon", 'ζ' => "zeta", 'η' => "eta", 'θ' => "theta",
        'ϑ' => "vartheta", 'ι' => "iota", 'κ' => "kappa", 'λ' => "lambda",
        'μ' => "mu", 'ν' => "nu", 'ξ' => "xi", 'ο' => "omicron", 'π' => "pi",
        'ϖ' => "varpi", 'ρ' => "rho", 'ϱ' => "varrho", 'σ' => "sigma",
        'ς' => "varsigma", 'τ' => "tau", 'υ' => "upsilon", 'φ' => "phi",
        'ϕ' => "varphi", 'χ' => "chi", 'ψ' => "psi", 'ω' => "omega",
        'Γ' => "Gamma", 'Δ' => "Delta", 'Θ' => "Theta", 'Λ' => "Lambda",
        'Ξ' => "Xi", 'Π' => "Pi", 'Σ' => "Sigma", 'Υ' => "Upsilon",
        'Φ' => "Phi", 'Ψ' => "Psi", 'Ω' => "Omega",
        // operator biner
        '±' => "pm", '∓' => "mp", '×' => "times", '·' => "cdot", '÷' => "div",
        '⋆' => "star", '∗' => "ast", '⊕' => "oplus", '⊖' => "ominus",
        '⊗' => "otimes", '⊙' => "odot", '∪' => "cup", '∩' => "cap",
        '⋃' => "bigcup", '⋂' => "bigcap", '⊔' => "sqcup", '⊓' => "sqcap",
        '⊎' => "uplus", '∧' => "wedge", '∨' => "vee", '†' => "dagger",
        '‡' => "ddagger", '•' => "bullet", '◇' => "diamond", '○' => "bigcirc",
        // relasi
        '≤' => "leq", '≥' => "geq", '≠' => "neq", '≈' => "approx",
        '≡' => "equiv", '∼' => "sim", '≃' => "simeq", '≅' => "cong",
        '∝' => "propto", '≺' => "prec", '≻' => "succ", '≼' => "preceq",
        '≽' => "succeq", '⊂' => "subset", '⊃' => "supset",
        '⊆' => "subseteq", '⊇' => "supseteq", '∈' => "in", '∉' => "notin",
        '∋' => "ni", '≪' => "ll", '≫' => "gg", '⊨' => "models",
        '⊢' => "vdash", '⊣' => "dashv", '∥' => "parallel", '⊥' => "perp",
        '∣' => "mid", '∤' => "nmid", '≰' => "nleq", '≱' => "ngeq",
        // big ops & integral
        '∞' => "infty", '∑' => "sum", '∏' => "prod", '∐' => "coprod",
        // escape literal (padanan bridge::escape_latex)
        '%' => "\\%", '&' => "\\&", '_' => "\\_", '#' => "\\#",
        '\\' => "textbackslash", '~' => "textasciitilde", '^' => "textasciicircum",
        '∫' => "int", '∬' => "iint", '∭' => "iiint", '∮' => "oint",
        '⨁' => "bigoplus", '⨂' => "bigotimes",
        // geometri & lainnya
        '∂' => "partial", '∇' => "nabla", '∠' => "angle", '△' => "triangle",
        '√' => "surd", '∘' => "circ", '°' => "degree", '′' => "prime",
        // panah
        '→' => "to", '←' => "gets", '↔' => "leftrightarrow", '⇒' => "implies",
        '⇐' => "Leftarrow", '⇔' => "iff", '⟶' => "longrightarrow",
        '↦' => "mapsto", '↑' => "uparrow", '↓' => "downarrow",
        '↕' => "updownarrow", '↗' => "nearrow", '↘' => "searrow",
        '↙' => "swarrow", '↖' => "nwarrow", '↪' => "hookrightarrow",
        '↩' => "hookleftarrow", '⇌' => "rightleftharpoons",
        // logika
        '∀' => "forall", '∃' => "exists", '∄' => "nexists", '¬' => "neg",
        '∴' => "therefore", '∵' => "because",
        // himpunan & huruf khusus
        '∅' => "varnothing", 'ℏ' => "hbar", 'ℓ' => "ell", '℘' => "wp",
        'ℜ' => "Re", 'ℑ' => "Im", 'ℵ' => "aleph",
        // dots
        '…' => "ldots", '⋯' => "cdots", '⋮' => "vdots", '⋱' => "ddots",
        // delimiter bernama
        '〈' => "langle", '〉' => "rangle", '⌊' => "lfloor", '⌋' => "rfloor",
        '⌈' => "lceil", '⌉' => "rceil", '‖' => "Vert",
        _ => return None,
    })
}

/// Symbol -> LaTeX (dengan escape bracket & mathbb).
fn symbol_to_latex(ch: char) -> String {
    match ch {
        'ℝ' => "\\mathbb{R}".into(),
        'ℕ' => "\\mathbb{N}".into(),
        'ℤ' => "\\mathbb{Z}".into(),
        'ℚ' => "\\mathbb{Q}".into(),
        'ℂ' => "\\mathbb{C}".into(),
        'ℙ' => "\\mathbb{P}".into(),
        '𝔼' => "\\mathbb{E}".into(),
        '{' => "\\{".into(),
        '}' => "\\}".into(),
        c => match char_to_command(c) {
            Some(cmd) => format!("\\{cmd}"),
            None => c.to_string(),
        },
    }
}

/// Mark accent -> perintah LaTeX.
fn accent_command(mark: char) -> &'static str {
    match mark {
        '^' => "hat",
        '\u{0304}' => "bar",
        '\u{0307}' => "dot",
        '\u{0308}' => "ddot",
        '~' => "tilde",
        '\u{20D7}' => "vec",
        _ => "hat",
    }
}

/// Nama operator Limits yang dikenal (lim, max, ...) -> perintah.
const LIMIT_WORDS: &[&str] = &["lim", "limsup", "liminf", "max", "min", "sup", "inf"];

/// Deteksi base Limits berupa kata operator (Row huruf Other).
fn limits_word(base: &MathNode) -> Option<&'static str> {
    let items = match base {
        MathNode::Row(items) => items,
        _ => return None,
    };
    let mut s = String::new();
    for i in items {
        match i {
            MathNode::Symbol {
                ch,
                class: crate::node::SymbolClass::Other,
            } => s.push(*ch),
            _ => return None,
        }
    }
    LIMIT_WORDS.iter().find(|w| **w == s).copied()
}

/// Argumen script/opsional: Symbol -> tanpa kurung, lainnya -> {...}.
fn arg_str(node: &MathNode) -> String {
    match node {
        MathNode::Symbol { ch, .. } => symbol_to_latex(*ch),
        MathNode::Row(items) if items.is_empty() => "{}".to_string(),
        other => format!("{{{}}}", node_to_latex(other)),
    }
}

/// Gabungkan `\cmd` dengan argumennya — sisipkan spasi bila argumen
/// diawali huruf ASCII (mencegah `\mathbfv` ikut terbaca satu command).
fn cmd_with_arg(cmd: &str, arg: &MathNode) -> String {
    let s = arg_str(arg);
    if s.chars().next().map(|c| c.is_ascii_alphabetic()).unwrap_or(false) {
        format!("\\{cmd} {s}")
    } else {
        format!("\\{cmd}{s}")
    }
}

/// Serialize MathNode -> kode LaTeX subset.
fn node_to_latex(node: &MathNode) -> String {
    match node {
        MathNode::Row(items) => items
            .iter()
            .map(node_to_latex)
            .collect::<Vec<_>>()
            .join(""),
        MathNode::Symbol { ch, .. } => symbol_to_latex(*ch),
        MathNode::Frac { num, den } => {
            format!("\\frac{{{}}}{{{}}}", node_to_latex(num), node_to_latex(den))
        }
        MathNode::Sqrt { body } => format!("\\sqrt{{{}}}", node_to_latex(body)),
        MathNode::Root { body, index } => format!(
            "\\sqrt[{}]{{{}}}",
            node_to_latex(index),
            node_to_latex(body)
        ),
        MathNode::Over { base, mark } => cmd_with_arg(accent_command(*mark), base),
        MathNode::Sub { base, sub } => {
            format!("{}_{}", arg_str(base), arg_str(sub))
        }
        MathNode::Sup { base, sup } => {
            format!("{}^{}", arg_str(base), arg_str(sup))
        }
        MathNode::SubSup { base, sub, sup } => format!(
            "{}_{}^{}",
            arg_str(base),
            arg_str(sub),
            arg_str(sup)
        ),
        MathNode::Binom { top, bottom } => format!(
            "\\binom{{{}}}{{{}}}",
            node_to_latex(top),
            node_to_latex(bottom)
        ),
        MathNode::Matrix { rows, delim } => {
            let env = match delim {
                crate::node::MatrixDelim::None => "matrix",
                crate::node::MatrixDelim::Paren => "pmatrix",
                crate::node::MatrixDelim::Bracket => "bmatrix",
                crate::node::MatrixDelim::Brace => "Bmatrix",
                crate::node::MatrixDelim::Cases => "cases",
                crate::node::MatrixDelim::Bar => "vmatrix",
            };
            let body = rows
                .iter()
                .map(|r| {
                    r.iter()
                        .map(node_to_latex)
                        .collect::<Vec<_>>()
                        .join(" & ")
                })
                .collect::<Vec<_>>()
                .join(" \\\\ ");
            format!("\\begin{{{env}}}{body}\\end{{{env}}}")
        }
        MathNode::Space(em) => match em {
            e if *e <= 0.0 => String::new(),
            1.0 => "\\quad".into(),
            2.0 => "\\qquad".into(),
            0.17 => "\\,".into(),
            0.22 => "\\:".into(),
            0.28 => "\\;".into(),
            _ => "\\quad".into(),
        },
        MathNode::Style { body, display } => {
            // dfrac/tfrac khusus frac; lainnya dibungkus grup
            if let MathNode::Frac { num, den } = &**body {
                let cmd = if *display { "dfrac" } else { "tfrac" };
                return format!(
                    "\\{cmd}{{{}}}{{{}}}",
                    node_to_latex(num),
                    node_to_latex(den)
                );
            }
            let cmd = if *display { "displaystyle" } else { "textstyle" };
            format!("{{\\{cmd} {}}}", node_to_latex(body))
        }
        MathNode::Limits { base, sub, sup } => {
            let base_str = match limits_word(base) {
                Some(w) => format!("\\{w}"),
                None => arg_str(base),
            };
            let mut s = base_str;
            if let Some(sub) = sub {
                s.push('_');
                s.push_str(&arg_str(sub));
            }
            if let Some(sup) = sup {
                s.push('^');
                s.push_str(&arg_str(sup));
            }
            s
        }
        MathNode::Stack { rows } => {
            let body = rows
                .iter()
                .map(node_to_latex)
                .collect::<Vec<_>>()
                .join(" \\\\ ");
            format!("\\begin{{aligned}}{body}\\end{{aligned}}")
        }
        MathNode::Phantom { body, horizontal } => {
            let cmd = if *horizontal { "hphantom" } else { "phantom" };
            cmd_with_arg(cmd, body)
        }
        MathNode::Font { body, variant } => {
            use crate::node::MathVariant::*;
            let cmd = match variant {
                Normal => "mathrm",
                Bold => "mathbf",
                Italic => "mathit",
                Sans => "mathsf",
                Math => "mathrm",
            };
            cmd_with_arg(cmd, body)
        }
        MathNode::Not { body } => cmd_with_arg("not", body),
        MathNode::OverUnder { base, over } => {
            let cmd = if *over { "overline" } else { "underline" };
            cmd_with_arg(cmd, base)
        }
        MathNode::Brace { body, label, over } => {
            let cmd = if *over { "overbrace" } else { "underbrace" };
            let mut s = cmd_with_arg(cmd, body);
            if let Some(label) = label {
                let hook = if *over { "^" } else { "_" };
                s.push_str(hook);
                s.push_str(&arg_str(label));
            }
            s
        }
        MathNode::Enclose { body, .. } => node_to_latex(body),
    }
}

/// Konversi markup MathML -> kode LaTeX subset.
/// Error parse MathML dibungkus sebagai [`LatexError`].
pub fn mathml_to_latex(ml: &str) -> Result<String, LatexError> {
    let node = parse(ml).map_err(|e| LatexError {
        message: format!("MathML tidak valid: {e}"),
        position: None,
        command: None,
    })?;
    Ok(node_to_latex(&node))
}

/// Konversi kode LaTeX subset -> markup MathML Presentation
/// (`<math><mrow>...</mrow></math>`).
pub fn latex_to_mathml(tex: &str) -> Result<String, LatexError> {
    let node = crate::latex::parse(tex)?;
    let mut out = String::from("<math>");
    node_to_mathml(&node, &mut out);
    out.push_str("</math>");
    Ok(out)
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

    // ------------------------------------------------------------------
    // mstyle / merror / menclose / mtext (v1.0.3)
    // ------------------------------------------------------------------

    #[test]
    fn mstyle_displaystyle_attr() {
        let n = parse("<math><mstyle displaystyle=\"true\"><mi>x</mi></mstyle></math>").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Style { display, .. } => assert!(*display),
                other => panic!("harus Style, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        let n2 = parse("<math><mstyle displaystyle=\"false\"><mi>x</mi></mstyle></math>").unwrap();
        match n2 {
            MathNode::Row(items) => match &items[0] {
                MathNode::Style { display, .. } => assert!(!*display),
                other => panic!("harus Style, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn mstyle_mathvariant_attr() {
        let n = parse("<math><mstyle mathvariant=\"bold\"><mi>v</mi></mstyle></math>").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Font { variant, .. } => {
                    assert_eq!(*variant, crate::node::MathVariant::Bold)
                }
                other => panic!("harus Font, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn merror_becomes_row() {
        let n = parse("<math><merror><mi>a</mi><mo>+</mo><mi>b</mi></merror></math>").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Row(inner) => assert_eq!(inner.len(), 3),
                other => panic!("harus Row, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn menclose_box_and_notch() {
        let n = parse("<math><menclose notation=\"box\"><mi>x</mi></menclose></math>").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Enclose { kind, .. } => {
                    assert_eq!(*kind, crate::node::EncloseKind::Box)
                }
                other => panic!("harus Enclose, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        let n2 =
            parse("<math><menclose notation=\"box-notch\"><mi>x</mi></menclose></math>").unwrap();
        match n2 {
            MathNode::Row(items) => match &items[0] {
                MathNode::Enclose { kind, .. } => {
                    assert_eq!(*kind, crate::node::EncloseKind::BoxNotch)
                }
                other => panic!("harus Enclose, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn menclose_strike_and_top_bottom() {
        let n =
            parse("<math><menclose notation=\"updiagonalstrike\"><mo>=</mo></menclose></math>")
                .unwrap();
        match n {
            MathNode::Row(items) => assert!(matches!(&items[0], MathNode::Not { .. })),
            _ => panic!("harus Row"),
        }
        let n2 = parse("<math><menclose notation=\"top\"><mi>x</mi></menclose></math>").unwrap();
        match n2 {
            MathNode::Row(items) => match &items[0] {
                MathNode::OverUnder { over, .. } => assert!(*over),
                other => panic!("harus OverUnder, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        let n3 = parse("<math><menclose notation=\"bottom\"><mi>x</mi></menclose></math>").unwrap();
        match n3 {
            MathNode::Row(items) => match &items[0] {
                MathNode::OverUnder { over, .. } => assert!(!*over),
                other => panic!("harus OverUnder, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn mtext_upright_in_math() {
        let n = parse("<math><mi>a</mi><mtext>halo</mtext></math>").unwrap();
        match n {
            MathNode::Row(items) => {
                // mtext multi-char -> tiap char upright (Other)
                match &items[1] {
                    MathNode::Row(inner) => assert!(
                        matches!(inner[0], MathNode::Symbol { class: SymbolClass::Other, .. })
                    ),
                    other => panic!("harus Row, dapat {other:?}"),
                }
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn mover_structural_child_becomes_limits() {
        // anak kedua struktur (bukan accent tunggal) -> Limits
        let n = parse(
            "<math><mover><mo>∑</mo><mrow><mi>n</mi></mrow></mover></math>",
        )
        .unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Limits { sub, sup, .. } => {
                    assert!(sub.is_none());
                    assert!(sup.is_some(), "mover = sup di atas");
                }
                other => panic!("harus Limits, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        // munder -> Limits sub di bawah
        let n2 = parse("<math><munder><mo>∑</mo><mi>i</mi></munder></math>").unwrap();
        match n2 {
            MathNode::Row(items) => match &items[0] {
                MathNode::Limits { sub, sup, .. } => {
                    assert!(sub.is_some());
                    assert!(sup.is_none());
                }
                other => panic!("harus Limits, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn munderover_becomes_limits() {
        let n = parse(
            "<math><munderover><mo>∑</mo><mi>i</mi><mi>n</mi></munderover></math>",
        )
        .unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Limits { sub, sup, .. } => {
                    assert!(sub.is_some() && sup.is_some());
                }
                other => panic!("harus Limits, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // Converter dua arah LaTeX <-> MathML (v1.0.3)
    // ------------------------------------------------------------------

    #[test]
    fn latex_to_mathml_basic_structure() {
        let ml = latex_to_mathml(r"\frac{1}{2}").unwrap();
        assert!(ml.starts_with("<math>"), "ml = {ml}");
        assert!(ml.ends_with("</math>"));
        assert!(ml.contains("<mfrac>"));
        assert!(ml.contains("<mn>1</mn>"));
        assert!(ml.contains("<mn>2</mn>"));
        // hasil parse MathML-nya valid
        assert!(parse(&ml).is_ok());
    }

    #[test]
    fn mathml_to_latex_frac() {
        let tex = mathml_to_latex("<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>").unwrap();
        assert_eq!(tex, r"\frac{1}{2}", "tex = {tex}");
    }

    #[test]
    fn mathml_to_latex_symbolling() {
        let tex = mathml_to_latex(
            "<math><mi>a</mi><mo>+</mo><mn>1</mn><mo>&lt;</mo><mi>b</mi></math>",
        )
        .unwrap();
        assert_eq!(tex, "a+1<b", "tex = {tex}");
    }

    #[test]
    fn mathml_to_latex_subsup() {
        let tex = mathml_to_latex(
            "<math><msubsup><mi>x</mi><mn>1</mn><mn>2</mn></msubsup></math>",
        )
        .unwrap();
        assert_eq!(tex, "x_1^2", "tex = {tex}");
    }

    #[test]
    fn mathml_to_latex_greek_symbol() {
        let tex = mathml_to_latex("<math><mi>π</mi><mo>∑</mo></math>").unwrap();
        assert_eq!(tex, r"\pi\sum", "tex = {tex}");
    }

    #[test]
    fn mathml_to_latex_error_on_garbage() {
        let err = mathml_to_latex("<math><mi>a").unwrap_err();
        assert!(err.message.contains("MathML"), "err = {err}");
        let err2 = latex_to_mathml(r"\unknowncmdxy").unwrap_err();
        assert!(err2.message.contains("perintah"), "err2 = {err2}");
    }

    #[test]
    fn mathml_to_latex_mtable_and_mstyle() {
        let tex = mathml_to_latex(
            "<math><mstyle mathvariant=\"bold\"><mrow><mi>v</mi></mrow></mstyle></math>",
        )
        .unwrap();
        assert_eq!(tex, r"\mathbf{v}", "tex = {tex}");
        // anak tunggal tanpa mrow -> argumen tanpa kurung (dengan spasi)
        let tex_b = mathml_to_latex(
            "<math><mstyle mathvariant=\"bold\"><mi>v</mi></mstyle></math>",
        )
        .unwrap();
        assert_eq!(tex_b, r"\mathbf v", "tex_b = {tex_b}");
        let tex2 = mathml_to_latex(
            "<math><mtable><mtr><mtd><mi>a</mi></mtd></mtr><mtr><mtd><mi>b</mi></mtd></mtr></mtable></math>",
        )
        .unwrap();
        assert!(tex2.contains("matrix"), "tex2 = {tex2}");
    }

    /// Round-trip: tex -> mathml -> tex, hasil parse harus identik.
    fn assert_roundtrip(tex: &str) {
        let ml = latex_to_mathml(tex).unwrap_or_else(|e| panic!("to_mathml {tex}: {e}"));
        let back = mathml_to_latex(&ml).unwrap_or_else(|e| panic!("to_latex {ml}: {e}"));
        let a = crate::latex::parse(tex).unwrap_or_else(|e| panic!("parse {tex}: {e}"));
        let b = crate::latex::parse(&back)
            .unwrap_or_else(|e| panic!("parse back \"{back}\" dari {ml}: {e}"));
        assert_eq!(a, b, "roundtrip {tex} -> {ml} -> {back}");
    }

    #[test]
    fn roundtrip_basic_formulas() {
        assert_roundtrip("x");
        assert_roundtrip("x_i");
        assert_roundtrip("x^2");
        assert_roundtrip("x_i^2");
        assert_roundtrip(r"\frac{1}{2}");
        assert_roundtrip(r"\sqrt{x}");
        assert_roundtrip(r"\sqrt[3]{x}");
        assert_roundtrip("a+b=c");
    }

    #[test]
    fn roundtrip_symbols() {
        assert_roundtrip(r"\pi + \infty");
        assert_roundtrip(r"\alpha \cdot \Omega");
        assert_roundtrip(r"\sum_{i=0}^{n}");
        assert_roundtrip(r"\lim_{x \to 0}");
        assert_roundtrip(r"\int_0^1");
        assert_roundtrip(r"\mathbb{R}");
    }

    #[test]
    fn roundtrip_accents_and_styles() {
        assert_roundtrip(r"\hat{x}");
        assert_roundtrip(r"\bar{y}");
        assert_roundtrip(r"\vec{v}");
        assert_roundtrip(r"\dfrac{1}{2}");
        assert_roundtrip(r"\tfrac{a}{b}");
    }

    #[test]
    fn roundtrip_font_and_modes() {
        assert_roundtrip(r"\mathbf{v}");
        assert_roundtrip(r"\mathrm{d}x");
        assert_roundtrip(r"\mathit{x}");
        assert_roundtrip(r"\mathsf{s}");
        assert_roundtrip(r"\phantom{ab}");
        assert_roundtrip(r"\hphantom{cd}");
        assert_roundtrip(r"\not=");
        assert_roundtrip(r"\overline{x}");
        assert_roundtrip(r"\underline{y}");
        assert_roundtrip(r"{\displaystyle x}");
        assert_roundtrip(r"{\textstyle \frac{1}{2}}");
    }

    #[test]
    fn align_stack_emits_mtable() {
        let ml = latex_to_mathml(r"\begin{align} x &= 1 \\ y &= 2 \end{align}").unwrap();
        assert!(ml.contains("<mtable>"), "ml = {ml}");
        assert_eq!(ml.matches("<mtr>").count(), 2, "2 baris align");
    }
}
