//! XML tokenizer MathML (XmlElem + parse_xml + parse_tag).
//! (Dipecah dari mathml.rs — perilaku verbatim.)

use crate::error::MathError;
#[derive(Debug, Clone)]
pub(super) struct XmlElem {
    pub(super) tag: String,
    pub(super) attrs: Vec<(String, String)>,
    pub(super) children: Vec<XmlNode>,
}

#[derive(Debug, Clone)]
enum XmlNode {
    Elem(XmlElem),
    Text(String),
}

/// Entity XML dasar + numeric references.
pub(super) fn decode_entities(s: &str) -> String {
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

pub(super) fn parse_xml(src: &str) -> Result<XmlElem, MathError> {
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

pub(super) fn parse_tag(src: &str) -> Result<XmlElem, MathError> {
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
    pub(super) fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    pub(super) fn child_elems(&self) -> Vec<&XmlElem> {
        self.children
            .iter()
            .filter_map(|c| match c {
                XmlNode::Elem(e) => Some(e),
                XmlNode::Text(_) => None,
            })
            .collect()
    }

    pub(super) fn text(&self) -> String {
        let mut out = String::new();
        for c in &self.children {
            if let XmlNode::Text(t) = c {
                out.push_str(t);
            }
        }
        out
    }
}
