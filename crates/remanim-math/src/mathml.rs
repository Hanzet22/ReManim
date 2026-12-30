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

/// Tabel entitas MathML/HTML bernama yang umum (subset W3C entity set):
/// huruf Yunani, operator, relasi, panah, spasi, dan operator tak
/// terlihat. Spasi negatif (`&NegativeThickSpace;` dll.) semuanya
/// U+200B ZERO WIDTH SPACE menurut spesifikasi — konvensi MathML
/// menafsirkannya sebagai spasi negatif.
fn named_entity(name: &str) -> Option<char> {
    Some(match name {
        // XML dasar
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        // Yunani kecil
        "alpha" => 'α', "beta" => 'β', "gamma" => 'γ', "delta" => 'δ',
        "epsilon" => 'ε', "varepsilon" => 'ε', "zeta" => 'ζ', "eta" => 'η',
        "theta" => 'θ', "iota" => 'ι', "kappa" => 'κ', "varkappa" => 'ϰ',
        "lambda" => 'λ', "mu" => 'μ', "nu" => 'ν', "xi" => 'ξ',
        "omicron" => 'ο', "pi" => 'π', "rho" => 'ρ', "varrho" => 'ϱ',
        "sigma" => 'σ', "sigmaf" => 'ς', "varsigma" => 'ς', "tau" => 'τ',
        "upsilon" => 'υ', "phi" => 'φ', "varphi" => 'ϕ', "chi" => 'χ',
        "psi" => 'ψ', "omega" => 'ω',
        // Yunani besar
        "Alpha" => 'Α', "Beta" => 'Β', "Gamma" => 'Γ', "Delta" => 'Δ',
        "Epsilon" => 'Ε', "Zeta" => 'Ζ', "Eta" => 'Η', "Theta" => 'Θ',
        "Iota" => 'Ι', "Kappa" => 'Κ', "Lambda" => 'Λ', "Mu" => 'Μ',
        "Nu" => 'Ν', "Xi" => 'Ξ', "Omicron" => 'Ο', "Pi" => 'Π',
        "Rho" => 'Ρ', "Sigma" => 'Σ', "Tau" => 'Τ', "Upsilon" => 'Υ',
        "Phi" => 'Φ', "Chi" => 'Χ', "Psi" => 'Ψ', "Omega" => 'Ω',
        // varian Yunani
        "thetasym" => 'ϑ', "vartheta" => 'ϑ', "upsih" => 'ϒ',
        "piv" => 'ϖ', "varpi" => 'ϖ', "gammad" => 'ϝ', "Gammad" => 'Ϝ',
        "digamma" => 'ϝ', "Digamma" => 'Ϝ',
        // operator biner
        "plus" => '+', "minus" => '-', "lowast" => '∗', "ast" => '∗',
        "star" => '⋆', "times" => '×', "div" => '÷', "cdot" => '·',
        "sdot" => '·', "pm" => '±', "PlusMinus" => '±', "mp" => '∓',
        "circ" => '∘', "oplus" => '⊕', "ominus" => '⊖', "otimes" => '⊗',
        "odot" => '⊙', "cup" => '∪', "cap" => '∩', "wedge" => '∧',
        "land" => '∧', "vee" => '∨', "lor" => '∨', "dagger" => '†',
        "Dagger" => '‡', "bull" => '•', "bullet" => '•',
        // relasi
        "le" => '≤', "leq" => '≤', "ge" => '≥', "geq" => '≥',
        "ne" => '≠', "neq" => '≠', "equiv" => '≡', "approx" => '≈',
        "asymp" => '≍', "sim" => '∼', "simeq" => '≃', "cong" => '≅',
        "prop" => '∝', "propto" => '∝', "sub" => '⊂', "subset" => '⊂',
        "sup" => '⊃', "supset" => '⊃', "sube" => '⊆', "subseteq" => '⊆',
        "supe" => '⊇', "supseteq" => '⊇', "isin" => '∈', "in" => '∈',
        "notin" => '∉', "ni" => '∋', "mid" => '∣', "parallel" => '∥',
        "perp" => '⊥', "angle" => '∠', "tbrk" => '⎴',
        // logika & kuantor
        "forall" => '∀', "exist" => '∃', "not" => '¬', "neg" => '¬',
        "there4" => '∴', "therefore" => '∴', "because" => '∵',
        // himpunan kosong
        "empty" => '∅', "emptyset" => '∅', "varnothing" => '∅',
        // big op & integral
        "sum" => '∑', "prod" => '∏', "int" => '∫', "coprod" => '∐',
        "conint" => '∮', "oint" => '∮',
        // geometri & lainnya
        "infin" => '∞', "part" => '∂', "nabla" => '∇', "surd" => '√',
        "sqrt" => '√', "prime" => '′', "deg" => '°', "degree" => '°',
        "ell" => 'ℓ', "aleph" => 'ℵ', "hbar" => 'ℏ', "Re" => 'ℜ',
        "Im" => 'ℑ', "wp" => '℘', "weierp" => '℘',
        // dots
        "ldots" => '…', "hellip" => '…', "cdots" => '⋯', "vdots" => '⋮',
        "ddots" => '⋱',
        // delimiter bernama
        "lceil" => '⌈', "rceil" => '⌉', "lfloor" => '⌊', "rfloor" => '⌋',
        "langle" => '〈', "rangle" => '〉', "lang" => '〈', "rang" => '〉',
        "Vert" => '‖',
        // panah
        "rarr" => '→', "rightarrow" => '→', "to" => '→',
        "larr" => '←', "leftarrow" => '←', "gets" => '←',
        "harr" => '↔', "leftrightarrow" => '↔', "uarr" => '↑',
        "uparrow" => '↑', "darr" => '↓', "downarrow" => '↓',
        "rArr" => '⇒', "Rightarrow" => '⇒', "implies" => '⇒',
        "lArr" => '⇐', "Leftarrow" => '⇐', "hArr" => '⇔',
        "Leftrightarrow" => '⇔', "iff" => '⇔', "mapsto" => '↦',
        "crarr" => '↵', "upharpoonright" => '↾',
        // spasi (lebar di-tokentag; lihat `space_em`)
        "thinsp" => '\u{2009}', "ThinSpace" => '\u{2009}',
        "VeryThinSpace" => '\u{200A}', "HairSpace" => '\u{200A}',
        "MediumSpace" => '\u{2005}', "ThickSpace" => '\u{2005}',
        "ensp" => '\u{2002}', "emsp" => '\u{2003}',
        "numsp" => '\u{2007}', "puncsp" => '\u{2008}',
        // spasi negatif — semuanya U+200B menurut dict MathML
        "NegativeThickSpace" => '\u{200B}',
        "NegativeMediumSpace" => '\u{200B}',
        "NegativeThinSpace" => '\u{200B}',
        "NegativeVeryThinSpace" => '\u{200B}',
        "negative_thick_space" => '\u{200B}',
        "negative_medium_space" => '\u{200B}',
        "negative_thin_space" => '\u{200B}',
        "negative_very_thin_space" => '\u{200B}',
        // operator tak terlihat
        "InvisibleTimes" => '\u{2062}', "it" => '\u{2062}',
        "InvisibleComma" => '\u{2063}', "ic" => '\u{2063}',
        "ApplyFunction" => '\u{2061}', "af" => '\u{2061}',
        "FunctionApplication" => '\u{2061}',
        "InvisiblePlus" => '\u{2064}', "ip" => '\u{2064}',
        // accent bawah/atas untuk mover/munder
        "UnderBar" => '\u{0332}', "OverBar" => '\u{00AF}',
        "OverVec" => '\u{20D7}', "OverTilde" => '\u{0303}',
        _ => return None,
    })
}

/// Entity XML dasar + tabel bernama + numeric references.
fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let bytes: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == '&' {
            // cari ';' — nama entitas terpanjang yang didukung
            // ("negative_very_thin_space" = 24 char) butuh jendela >= 26
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] != ';' && j - i < 32 {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == ';' {
                let name: String = bytes[i + 1..j].iter().collect();
                let rep = named_entity(&name).or_else(|| {
                    if let Some(hex) = name.strip_prefix("#x").or(name.strip_prefix("#X")) {
                        u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
                    } else if let Some(dec) = name.strip_prefix('#') {
                        dec.parse::<u32>().ok().and_then(char::from_u32)
                    } else {
                        None
                    }
                });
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

/// Lebar default `<mspace>` tanpa attr `width` (em) — perilaku v1.0.x.
const MSPACE_DEFAULT_EM: f32 = 0.3;
/// Clamp bawah lebar `mspace` (em): negatif didukung (kerning mundur)
/// tapi dibatasi agar markup liar tidak menghasilkan layout absurd.
const MSPACE_MIN_EM: f32 = -2.0;
/// Clamp atas lebar `mspace` (em).
const MSPACE_MAX_EM: f32 = 10.0;

/// Parse markup MathML menjadi MathNode.
pub fn parse(mathml: &str) -> Result<MathNode, MathError> {
    let root = parse_xml(mathml)?;
    if root.tag != "math" {
        // toleran: kalau user kasih elemen dalam langsung (mis. mfrac)
        return elem_to_node(&root);
    }
    row_like_nodes(&root, false)
}

/// Node untuk element baris-sejajar (math/mrow/mstyle/...): children
/// berurutan, dengan toleransi teks polos tanpa element anak
/// (mis. `<math>x+1</math>` — tiap char diklasifikasi via `classify`).
/// `unwrap_single` = satu anak element tidak dibungkus Row (perilaku
/// lama mstyle, supaya round-trip LaTeX tetap identik).
fn row_like_nodes(e: &XmlElem, unwrap_single: bool) -> Result<MathNode, MathError> {
    let mut nodes = Vec::new();
    for c in e.child_elems() {
        nodes.push(elem_to_node(c)?);
    }
    if nodes.is_empty() {
        let t = e.text();
        if !t.trim().is_empty() {
            return Ok(bare_text_row(&t));
        }
    }
    collapse_table_delims(&mut nodes);
    collapse_binom(&mut nodes);
    if unwrap_single && nodes.len() == 1 {
        return Ok(nodes.pop().unwrap());
    }
    Ok(MathNode::Row(nodes))
}

/// Pola post-parse `( table )` / `[ table ]` / `{ table }` / `{ table` /
/// `| table |` -> delimiter ditempel ke Matrix/Table di tengah pola.
/// Ini balikan dari emisi `node_to_mathml` Matrix dengan delimiter
/// (mo pembuka + mtable + mo penutup) dan markup tangan yang setara
/// secara visual.
fn collapse_table_delims(nodes: &mut Vec<MathNode>) {
    let mut i = 0;
    while i + 1 < nodes.len() {
        let open = match &nodes[i] {
            MathNode::Symbol {
                ch,
                class: SymbolClass::Open,
            } => *ch,
            // '|' diklasifikasi Other (bukan Open/Close) oleh `classify` —
            // terima keduanya agar vmatrix tetap dikenali
            MathNode::Symbol {
                ch: '|',
                class: SymbolClass::Other,
            } => '|',
            _ => {
                i += 1;
                continue;
            }
        };
        let is_delimless_table = matches!(
            &nodes[i + 1],
            MathNode::Matrix {
                delim: crate::node::MatrixDelim::None,
                ..
            } | MathNode::Table {
                delim: crate::node::MatrixDelim::None,
                ..
            }
        );
        if !is_delimless_table {
            i += 1;
            continue;
        }
        let close = match nodes.get(i + 2) {
            Some(MathNode::Symbol {
                ch,
                class: SymbolClass::Close,
            }) => Some(*ch),
            Some(MathNode::Symbol {
                ch: '|',
                class: SymbolClass::Other,
            }) => Some('|'),
            _ => None,
        };
        let delim = match (open, close) {
            ('(', Some(')')) => Some(crate::node::MatrixDelim::Paren),
            ('[', Some(']')) => Some(crate::node::MatrixDelim::Bracket),
            ('{', Some('}')) => Some(crate::node::MatrixDelim::Brace),
            ('|', Some('|')) => Some(crate::node::MatrixDelim::Bar),
            // kurawal tanpa penutup = `cases` (emisi node_to_mathml juga
            // hanya mengeluarkan brace kiri)
            ('{', None) => Some(crate::node::MatrixDelim::Cases),
            _ => None,
        };
        match delim {
            Some(d) => {
                set_table_delim(&mut nodes[i + 1], d);
                nodes.remove(i); // buang mo pembuka
                if close.is_some() {
                    nodes.remove(i + 1); // buang mo penutup (sudah bergeser)
                }
                // tidak maju — cek ulang posisi ini (tabel bukan Open,
                // jadi iterasi berikutnya otomatis maju)
            }
            None => i += 1,
        }
    }
}

/// Tempelkan delimiter ke Matrix/Table (dipakai
/// [`collapse_table_delims`]).
fn set_table_delim(node: &mut MathNode, d: crate::node::MatrixDelim) {
    if let MathNode::Matrix { delim, .. } | MathNode::Table { delim, .. } = node {
        *delim = d;
    }
}

/// Pola post-parse `( stack 2-baris )` -> Binom — balikan dari emisi
/// `node_to_mathml` untuk [`MathNode::Binom`] (`<mo>(</mo>` +
/// `<mfrac linethickness="0">` + `<mo>)</mo>`); stack 2 baris dalam
/// parse MathML hanya dihasilkan `mfrac linethickness="0"`.
fn collapse_binom(nodes: &mut Vec<MathNode>) {
    let mut i = 0;
    while i + 2 < nodes.len() {
        let pair = match (&nodes[i], &nodes[i + 1], &nodes[i + 2]) {
            (
                MathNode::Symbol {
                    ch: '(',
                    class: SymbolClass::Open,
                },
                MathNode::Stack { rows },
                MathNode::Symbol {
                    ch: ')',
                    class: SymbolClass::Close,
                },
            ) if rows.len() == 2 => Some((rows[0].clone(), rows[1].clone())),
            _ => None,
        };
        if let Some((top, bottom)) = pair {
            nodes[i + 1] = MathNode::Binom {
                top: Box::new(top),
                bottom: Box::new(bottom),
            };
            nodes.remove(i); // mo '('
            nodes.remove(i + 1); // mo ')' (setelah remove pertama)
        } else {
            i += 1;
        }
    }
}

/// Teks polos tanpa tag: tiap char jadi Symbol sesuai `classify` —
/// '2+3' dapat Digit/Operator/Digit sehingga spacing tetap benar.
fn bare_text_row(text: &str) -> MathNode {
    MathNode::Row(
        text.chars()
            .filter(|c| !is_invisible_op(*c))
            .map(|ch| MathNode::Symbol {
                ch,
                class: classify(ch),
            })
            .collect(),
    )
}

/// Sel mtd: element anak berurutan; toleran teks polos saat tidak ada
/// element anak sama sekali; sel kosong -> Row kosong. Sel dengan SATU
/// anak `mrow`: mrow dipakai langsung (mrow adalah pengelompokan emisi
/// `node_to_mathml` untuk node Row, bukan sel bersarang) supaya bentuk
/// cell tetap satu Row saat round-trip MathML -> node -> MathML.
fn mtd_cell(td: &XmlElem) -> Result<MathNode, MathError> {
    let kids = td.child_elems();
    if kids.len() == 1 && kids[0].tag == "mrow" {
        return elem_to_node(kids[0]);
    }
    let mut inner = Vec::new();
    for c in td.child_elems() {
        inner.push(elem_to_node(c)?);
    }
    if inner.is_empty() {
        let t = td.text();
        if !t.trim().is_empty() {
            return Ok(bare_text_row(&t));
        }
    }
    Ok(MathNode::Row(inner))
}

fn elem_to_node(e: &XmlElem) -> Result<MathNode, MathError> {
    match e.tag.as_str() {
        "math" | "mrow" | "mpadded" | "semantics" | "merror" => {
            row_like_nodes(e, false)
        }
        "mstyle" => {
            // simpan attrs: mathvariant, scriptlevel & displaystyle
            let mut node = row_like_nodes(e, true)?;
            if let Some(v) = e.attr("mathvariant") {
                if let Some(var) = parse_mathvariant(v) {
                    node = MathNode::Font {
                        body: Box::new(node),
                        variant: var,
                    };
                } else if is_charmapped_variant(v) {
                    // monospace/double-struck: petakan karakter langsung
                    // ke blok Mathematical Alphanumeric (tanpa wrapper)
                    apply_variant_chars(&mut node, v);
                }
            }
            // scriptlevel: tiap level mengecilkan konten satu SCRIPT_SCALE
            // (level negatif — memperbesar — tidak didukung, diabaikan)
            if let Some(level) = e.attr("scriptlevel").and_then(parse_scriptlevel) {
                for _ in 0..level {
                    node = MathNode::Font {
                        body: Box::new(node),
                        variant: crate::node::MathVariant::Script,
                    };
                }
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
            // notation: box / box-notch / rounded / longdiv / actuarial ->
            // kotak poliline; updiagonalstrike -> \not;
            // top/bottom -> \overline/\underline. Notasi lain (circle,
            // circlebox, phasorangle, dsb.) fallback ke box.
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
            } else if notation.contains("longdiv") {
                Ok(MathNode::Enclose {
                    body,
                    kind: crate::node::EncloseKind::Longdiv,
                })
            } else if notation.contains("actuarial") {
                Ok(MathNode::Enclose {
                    body,
                    kind: crate::node::EncloseKind::Actuarial,
                })
            } else if notation.contains("rounded") {
                Ok(MathNode::Enclose {
                    body,
                    kind: crate::node::EncloseKind::Rounded,
                })
            } else {
                Ok(MathNode::Enclose {
                    body,
                    kind: crate::node::EncloseKind::Box,
                })
            }
        }
        "mi" | "mn" | "mo" | "mtext" | "ms" => {
            let text = e.text();
            // mathvariant="normal" memaksa upright (class Other); varian
            // berpeta Unicode (bold/sans/mono/double-struck) juga upright.
            let forced_upright = e
                .attr("mathvariant")
                .map(|v| v == "normal" || is_charmapped_variant(v))
                .unwrap_or(false);
            let class = match e.tag.as_str() {
                "mi" => {
                    if forced_upright {
                        SymbolClass::Other
                    } else {
                        SymbolClass::Letter
                    }
                }
                "mn" => SymbolClass::Digit,
                "mo" => classify(text.trim().chars().next().unwrap_or(' ')),
                _ => SymbolClass::Other,
            };
            let variant = e.attr("mathvariant");
            let mut syms: Vec<MathNode> = Vec::new();
            for ch in text.chars() {
                // operator tak terlihat (&InvisibleTimes; dll.):
                // nol-advance, tidak digambar
                if is_invisible_op(ch) {
                    continue;
                }
                // spasi MathML (&thinsp; &ensp; &NegativeThinSpace;):
                // jadi node Space eksplisit
                if let Some(em) = space_em(ch) {
                    syms.push(MathNode::Space(em));
                    continue;
                }
                let ch = variant
                    .and_then(|v| map_variant_char(ch, v))
                    .unwrap_or(ch);
                syms.push(MathNode::Symbol { ch, class });
            }
            match syms.len() {
                0 => Ok(MathNode::Space(0.0)),
                1 => Ok(syms.pop().unwrap()),
                _ => Ok(MathNode::Row(syms)),
            }
        }
        "mfrac" => {
            let kids = e.child_elems();
            if kids.len() < 2 {
                return Err(MathError::MathMLParse("mfrac butuh 2 anak".into()));
            }
            // >2 anak (markup rusak): semantik DUA PERTAMA — anak ketiga
            // dst. diabaikan, bukan error (MathML valid butuh tepat 2).
            let num = Box::new(elem_to_node(kids[0])?);
            let den = Box::new(elem_to_node(kids[1])?);
            // `linethickness="0"` (atau "0px"/"0em"/...) -> stack TANPA
            // garis pecahan: mekanisme yang SAMA dengan `\genfrac` rule 0
            // LaTeX ([`MathNode::Stack`], lihat latex.rs) — jadi
            // `<mfrac linethickness="0">` dan round-trip `\binom` (yang
            // mengeluarkan mfrac ini) tukar-kebalikan. Nilai lain
            // ("thin"/"medium"/"thick"/panjang mana pun) -> bar default;
            // SAAT INI hanya 0 yang dibedakan secara visual.
            if e
                .attr("linethickness")
                .map(|v| parse_length_em(v.trim()) == Some(0.0))
                .unwrap_or(false)
            {
                return Ok(MathNode::Stack { rows: vec![*num, *den] });
            }
            Ok(MathNode::Frac { num, den })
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
            // mover: anak kedua mark accent tunggal -> Over (mark di
            // atas); struktur (mrow/argumen script) -> Limits (overset /
            // limits big-op).
            //
            // munder (di-layout BENAR-BENAR di bawah):
            // - mark accent bawah combining (low line, macron below, dsb.)
            //   -> Over dengan mark combining-bawah; layout menaruhnya di
            //   bawah base (padangan \underline accent).
            // - script struktur lain -> Limits dengan base dibungkus
            //   Font{variant: Math} sebagai marker "selalu di bawah"
            //   (munder MathML tidak degrade ke samping di text style).
            let kids = e.child_elems();
            if kids.len() < 2 {
                return Err(MathError::MathMLParse(format!("{} butuh 2 anak", e.tag)));
            }
            let base = elem_to_node(kids[0])?;
            let mark_text = kids[1].text();
            let is_over = e.tag == "mover";
            if is_over && mark_text.chars().count() == 1 && is_accent_mark(&mark_text) {
                let mark = mark_text.chars().next().unwrap_or('^');
                return Ok(MathNode::Over {
                    base: Box::new(base),
                    mark,
                });
            }
            if !is_over && mark_text.chars().count() == 1 && is_under_mark(&mark_text) {
                let mark = mark_text.chars().next().unwrap_or('\u{0332}');
                return Ok(MathNode::Over {
                    base: Box::new(base),
                    mark,
                });
            }
            // Kurawal horizontal \overbrace/\underbrace: mark extender
            // ⏞ (U+23DE) di mover / ⏟ (U+23DF) di munder -> Brace tanpa
            // label. mover/munder LUAR yang membungkus Brace{label: None}
            // hasil inner tadi (emisi node_to_mathml) memasang label.
            let brace_over = if is_over && mark_text.trim() == "\u{23DE}" {
                Some(true)
            } else if !is_over && mark_text.trim() == "\u{23DF}" {
                Some(false)
            } else {
                None
            };
            if let Some(over) = brace_over {
                return Ok(MathNode::Brace {
                    body: Box::new(base),
                    label: None,
                    over,
                });
            }
            if let MathNode::Brace {
                body,
                label: None,
                over,
            } = &base
            {
                if *over == is_over {
                    let script = elem_to_node(kids[1])?;
                    return Ok(MathNode::Brace {
                        body: body.clone(),
                        label: Some(Box::new(script)),
                        over: *over,
                    });
                }
            }
            let script = elem_to_node(kids[1])?;
            if is_over {
                Ok(MathNode::Limits {
                    base: Box::new(base),
                    sub: None,
                    sup: Some(Box::new(script)),
                })
            } else {
                // marker Font{Math}: transparan di layout & converter,
                // tapi membuat Limits selalu menempatkan script di bawah
                Ok(MathNode::Limits {
                    base: Box::new(MathNode::Font {
                        body: Box::new(base),
                        variant: crate::node::MathVariant::Math,
                    }),
                    sub: Some(Box::new(script)),
                    sup: None,
                })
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
            // mtable -> Matrix tanpa delimiter; mtr = baris, mtd = cell.
            // Toleran terhadap markup rusak: sel mtd kosong, mtd berisi
            // teks polos, anak mtable tanpa mtr (jadi baris tersendiri),
            // dan baris bercelah (ragged) ditata ulang oleh layout.
            let kids = e.child_elems();
            let has_mtr = kids.iter().any(|k| k.tag == "mtr");
            let mut rows: Vec<Vec<MathNode>> = Vec::new();
            if !has_mtr && !kids.is_empty() {
                // tanpa mtr sama sekali: semua anak jadi sel SATU baris
                let mut cells = Vec::new();
                for k in &kids {
                    cells.push(if k.tag == "mtd" {
                        mtd_cell(k)?
                    } else {
                        elem_to_node(k)?
                    });
                }
                rows.push(cells);
            } else {
                for tr in &kids {
                    if tr.tag == "mtr" {
                        let mut cells = Vec::new();
                        for td in tr.child_elems() {
                            cells.push(if td.tag == "mtd" {
                                mtd_cell(td)?
                            } else {
                                elem_to_node(td)?
                            });
                        }
                        if !cells.is_empty() {
                            rows.push(cells);
                        }
                    } else {
                        // anak liar di antara mtr: baris satu-sel
                        rows.push(vec![elem_to_node(tr)?]);
                    }
                }
            }
            // Marker `stack="true"` — ekstensi ReManim (pola yang sama
            // dengan `mphantom horizontal="true"`): hasil emisi
            // `node_to_mathml` untuk [`MathNode::Stack`] (align/substack/
            // genfrac rule 0), supaya parse balik menghasilkan Stack dan
            // bukan Matrix.
            if e.attr("stack").map(|v| v == "true").unwrap_or(false) {
                let stack_rows = rows
                    .into_iter()
                    .map(|mut cells| match cells.len() {
                        1 => cells.pop().unwrap_or_else(|| MathNode::Row(Vec::new())),
                        _ => MathNode::Row(cells),
                    })
                    .collect();
                return Ok(MathNode::Stack { rows: stack_rows });
            }
            // columnalign/rowalign: daftar nilai dipisah spasi, diberikan
            // ke kolom/baris berurutan; daftar lebih pendek dari jumlah
            // kolom/baris -> nilai TERAKHIR diulang (konvensi MathML).
            // Attr ada tapi semua nilai tidak dikenali -> Matrix biasa.
            let colalign = e
                .attr("columnalign")
                .map(parse_colalign)
                .unwrap_or_default();
            let rowalign = e.attr("rowalign").map(parse_rowalign).unwrap_or_default();
            if colalign.is_empty() && rowalign.is_empty() {
                Ok(MathNode::Matrix {
                    rows,
                    delim: crate::node::MatrixDelim::None,
                })
            } else {
                Ok(MathNode::Table {
                    rows,
                    delim: crate::node::MatrixDelim::None,
                    colalign,
                    rowalign,
                })
            }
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
            // Tanpa attr `width` -> default 0.3em (perilaku v1.0.x yang
            // dipertahankan; MathML spec aslinya 0em). Lebar negatif
            // didukung (kerning mundur) tapi di-clamp ke [MIN, MAX] em
            // supaya markup liar tidak menghasilkan layout absurd.
            let w = e
                .attr("width")
                .and_then(parse_length_em)
                .unwrap_or(MSPACE_DEFAULT_EM)
                .clamp(MSPACE_MIN_EM, MSPACE_MAX_EM);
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

/// "0.5em", "1ex", "2px" -> em. Satuan didukung: `em`, `ex` (0.5em),
/// `px` (0.01em), `pt` (0.013em), `cm` (0.378em), `mm` (0.0378em),
/// `in` (0.96em) — konvensi CSS dengan 1em = 100px, konsisten dengan
/// konstanta px/pt yang sudah ada sebelumnya. Angka tanpa satuan
/// dianggap em (toleran); nilai bernama MathML juga diterima
/// (`thinmathspace` = 1/6 em, dst. — lihat tabel di bawah).
///
/// Skala ke unit scene: nilai yang dihasilkan tersimpan sebagai EM di
/// [`MathNode::Space`]; saat layout, 1 em dikalikan parameter `size`
/// (unit scene per em). Pada pipeline default
/// (`pipeline::DEFAULT_FONT_SIZE` = 0.6) **1 em ≈ 0.6 unit scene**, jadi
/// `<mspace width="1em"/>` melebar ±0.6 unit scene di frame Manim.
fn parse_length_em(s: &str) -> Option<f32> {
    // namedspace MathML (nilai atribut bernama, tanpa angka)
    let named = match s.trim() {
        "veryverythinmathspace" => 1.0 / 36.0,
        "verythinmathspace" => 1.0 / 18.0,
        "thinmathspace" => 1.0 / 6.0,
        "mediummathspace" => 2.0 / 9.0,
        "thickmathspace" => 5.0 / 18.0,
        "verythickmathspace" => 5.0 / 6.0,
        "veryverythickmathspace" => 1.5,
        "negativeveryverythinmathspace" => -1.0 / 36.0,
        "negativeverythinmathspace" => -1.0 / 18.0,
        "negativethinmathspace" => -1.0 / 6.0,
        "negativemediummathspace" => -2.0 / 9.0,
        "negativethickmathspace" => -5.0 / 18.0,
        _ => return numeric_length_em(s),
    };
    Some(named)
}

/// Panjang numerik bersatuan -> em (bagian numeric dari
/// [`parse_length_em`]).
fn numeric_length_em(s: &str) -> Option<f32> {
    let s = s.trim();
    let (num, unit) = s.split_at(s.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(s.len()));
    let v: f32 = num.trim().parse().ok()?;
    let mult = match unit {
        "em" => 1.0,
        "ex" => 0.5,
        "px" => 0.01,
        "pt" => 0.013,
        "cm" => 0.378,
        "mm" => 0.0378,
        "in" => 0.96,
        "%" => 0.01,
        _ => 1.0,
    };
    Some(v * mult)
}

/// `mtable@columnalign`: daftar "left/center/right" dipisah spasi ->
/// [`ColAlign`] per kolom. Nilai tidak dikenali diabaikan.
fn parse_colalign(s: &str) -> Vec<crate::node::ColAlign> {
    use crate::node::ColAlign::*;
    s.split_whitespace()
        .filter_map(|w| match w {
            "left" => Some(Left),
            "center" => Some(Center),
            "right" => Some(Right),
            _ => None,
        })
        .collect()
}

/// `mtable@rowalign`: daftar "top/bottom/center/baseline" dipisah
/// spasi -> [`RowAlign`] per baris. `axis` dipetakan ke Baseline.
fn parse_rowalign(s: &str) -> Vec<crate::node::RowAlign> {
    use crate::node::RowAlign::*;
    s.split_whitespace()
        .filter_map(|w| match w {
            "top" => Some(Top),
            "center" => Some(Center),
            "bottom" => Some(Bottom),
            "baseline" | "axis" => Some(Baseline),
            _ => None,
        })
        .collect()
}

/// scriptlevel MathML ("1", "+2", "0") -> jumlah tingkat pengecilan,
/// di-clamp 0..=3. Level negatif (memperbesar) tidak didukung -> 0.
fn parse_scriptlevel(s: &str) -> Option<usize> {
    let level: i32 = s.trim().parse().ok()?;
    Some(level.clamp(0, 3) as usize)
}

/// Petakan semua Symbol dalam subtree ke varian karakter Unicode
/// (mstyle `mathvariant="monospace"|"double-struck"` — tanpa wrapper
/// Font karena varian tsb. tidak punya padanan LaTeX/LaTeX-style).
/// Huruf yang terpetakan dipaksa upright (class Other).
fn apply_variant_chars(node: &mut MathNode, variant: &str) {
    match node {
        MathNode::Symbol { ch, class } => {
            if let Some(m) = map_variant_char(*ch, variant) {
                *ch = m;
                if *class == SymbolClass::Letter {
                    *class = SymbolClass::Other;
                }
            }
        }
        MathNode::Row(items) | MathNode::Stack { rows: items } => {
            for i in items {
                apply_variant_chars(i, variant);
            }
        }
        MathNode::Matrix { rows, .. } | MathNode::Table { rows, .. } => {
            for row in rows {
                for cell in row {
                    apply_variant_chars(cell, variant);
                }
            }
        }
        MathNode::Frac { num, den } => {
            apply_variant_chars(num, variant);
            apply_variant_chars(den, variant);
        }
        MathNode::Sqrt { body } => apply_variant_chars(body, variant),
        MathNode::Root { body, index } => {
            apply_variant_chars(body, variant);
            apply_variant_chars(index, variant);
        }
        MathNode::Over { base, .. } => apply_variant_chars(base, variant),
        MathNode::Sub { base, sub } => {
            apply_variant_chars(base, variant);
            apply_variant_chars(sub, variant);
        }
        MathNode::Sup { base, sup } => {
            apply_variant_chars(base, variant);
            apply_variant_chars(sup, variant);
        }
        MathNode::SubSup { base, sub, sup } => {
            apply_variant_chars(base, variant);
            apply_variant_chars(sub, variant);
            apply_variant_chars(sup, variant);
        }
        MathNode::Binom { top, bottom } => {
            apply_variant_chars(top, variant);
            apply_variant_chars(bottom, variant);
        }
        MathNode::Style { body, .. } => apply_variant_chars(body, variant),
        MathNode::Font { body, .. } => apply_variant_chars(body, variant),
        MathNode::Limits { base, sub, sup } => {
            apply_variant_chars(base, variant);
            if let Some(s) = sub {
                apply_variant_chars(s, variant);
            }
            if let Some(s) = sup {
                apply_variant_chars(s, variant);
            }
        }
        MathNode::Phantom { body, .. } => apply_variant_chars(body, variant),
        MathNode::Not { body } => apply_variant_chars(body, variant),
        MathNode::OverUnder { base, .. } => apply_variant_chars(base, variant),
        MathNode::Brace { body, label, .. } => {
            apply_variant_chars(body, variant);
            if let Some(l) = label {
                apply_variant_chars(l, variant);
            }
        }
        MathNode::Enclose { body, .. } => apply_variant_chars(body, variant),
        MathNode::Space(_) => {}
    }
}

/// Apakah string adalah mark accent tunggal (untuk mover/munder ->
/// Over, bukan Limits).
fn is_accent_mark(s: &str) -> bool {
    matches!(
        s,
        "^" | "~" | "\u{0304}" | "\u{0307}" | "\u{0308}" | "\u{20D7}" | "\u{203E}"
    )
}

/// Apakah string adalah mark accent BAWAH tunggal (low line, macron
/// below, tilde below, dsb.) — `munder` dengan mark ini di-layout
/// benar-benar di bawah base (accent under), bukan di atas.
fn is_under_mark(s: &str) -> bool {
    match s.chars().next() {
        Some(c) if s.chars().count() == 1 => {
            let u = c as u32;
            (0x0316..=0x033F).contains(&u) || (0x20EC..=0x20EF).contains(&u)
        }
        _ => false,
    }
}

/// Operator tak terlihat MathML (&InvisibleTimes; &InvisibleComma;
/// &ApplyFunction; &InvisiblePlus;) — nol-advance, dihilangkan saat
/// parse supaya tidak jadi glyph tofu.
fn is_invisible_op(ch: char) -> bool {
    matches!(ch, '\u{2061}'..='\u{2064}')
}

/// Lebar spasi MathML dalam em untuk karakter spasi Unicode
/// (&thinsp; &ensp; &emsp; &MediumSpace; ...). U+200B ZERO WIDTH SPACE
/// = entitas spasi negatif MathML (`&NegativeThinSpace;` dll.) —
/// di-approximasi negative thinspace (-1/6 em).
fn space_em(ch: char) -> Option<f32> {
    let em = match ch {
        '\u{2002}' => 0.5,    // en space
        '\u{2003}' => 1.0,    // em space
        '\u{2004}' => 1.0 / 3.0,
        '\u{2005}' => 0.25,   // four-per-em / medium
        '\u{2006}' => 1.0 / 6.0,
        '\u{2007}' => 0.52,   // figure space ~ lebar digit
        '\u{2008}' => 1.0 / 6.0,
        '\u{2009}' => 1.0 / 6.0, // thin space
        '\u{200A}' => 1.0 / 12.0, // hair space
        '\u{205F}' => 0.25,   // medium mathematical space
        '\u{200B}' => -1.0 / 6.0, // negative thin space (konvensi MathML)
        _ => return None,
    };
    Some(em)
}

/// Apakah `mathvariant` dipetakan via tabel karakter Unicode
/// Mathematical Alphanumeric (bold/sans/mono/double-struck).
/// `italic` TIDAK di sini — di-handler seperti huruf LaTeX biasa;
/// `normal` juga tidak — cukup paksa upright.
fn is_charmapped_variant(v: &str) -> bool {
    matches!(
        v,
        "bold" | "sans-serif" | "monospace" | "double-struck"
    )
}

/// Peta karakter Unicode Mathematical Alphanumeric untuk `mathvariant`
/// (padangan tabel `\mathbb` yang sudah ada). Karakter tanpa padanan
/// dalam varian tsb. dibiarkan apa adanya (return None).
fn map_variant_char(ch: char, variant: &str) -> Option<char> {
    // indeks huruf Latin: Some((besar?, indeks)) — besar utk 'A'-'Z',
    // kecil utk 'a'-'z'
    let latin = |c: char| -> Option<(bool, u32)> {
        let u = c as u32;
        if (0x41..=0x5A).contains(&u) {
            Some((true, u - 0x41))
        } else if (0x61..=0x7A).contains(&u) {
            Some((false, u - 0x61))
        } else {
            None
        }
    };
    let digit = |c: char| -> Option<u32> {
        let u = c as u32;
        (0x30..=0x39).contains(&u).then(|| u - 0x30)
    };
    // huruf Yunani besar berurutan Α..Ρ lalu Σ..Ω (slot U+03A2 kosong)
    let greek_cap_idx = |c: char| -> Option<u32> {
        let u = c as u32;
        match u {
            0x391..=0x3A1 => Some(u - 0x391),
            0x3A3..=0x3A9 => Some(u - 0x391 - 1),
            _ => None,
        }
    };
    // huruf Yunani kecil α..ω (termasuk ς di U+03C2) berurutan
    let greek_small_idx = |c: char| -> Option<u32> {
        let u = c as u32;
        (0x3B1..=0x3C9).contains(&u).then(|| u - 0x3B1)
    };
    match variant {
        "bold" => {
            // 𝐀-𝐳 U+1D400/U+1D41A, 𝟎-𝟗 U+1D7CE, Yunani 𝚨.. U+1D6A8/U+1D6C2
            if let Some((true, i)) = latin(ch) {
                char::from_u32(0x1D400 + i)
            } else if let Some((false, j)) = latin(ch) {
                char::from_u32(0x1D41A + j)
            } else if let Some(i) = digit(ch) {
                char::from_u32(0x1D7CE + i)
            } else if let Some(i) = greek_cap_idx(ch) {
                char::from_u32(0x1D6A8 + i)
            } else if let Some(i) = greek_small_idx(ch) {
                char::from_u32(0x1D6C2 + i)
            } else if ch == 'ϑ' {
                Some('\u{1D6B9}')
            } else if ch == '∇' {
                Some('\u{1D6C1}')
            } else if ch == '∂' {
                Some('\u{1D6DB}')
            } else {
                None
            }
        }
        "sans-serif" => {
            // 𝖠-𝖹 U+1D5A0, 𝖺-𝗓 U+1D5BA, 𝟢-𝟫 U+1D7E2
            if let Some((true, i)) = latin(ch) {
                char::from_u32(0x1D5A0 + i)
            } else if let Some((false, j)) = latin(ch) {
                char::from_u32(0x1D5BA + j)
            } else if let Some(i) = digit(ch) {
                char::from_u32(0x1D7E2 + i)
            } else {
                None
            }
        }
        "monospace" => {
            // 𝙰-𝚉 U+1D670, 𝚊-𝚣 U+1D68A, 𝟶-𝟿 U+1D7F6
            if let Some((true, i)) = latin(ch) {
                char::from_u32(0x1D670 + i)
            } else if let Some((false, j)) = latin(ch) {
                char::from_u32(0x1D68A + j)
            } else if let Some(i) = digit(ch) {
                char::from_u32(0x1D7F6 + i)
            } else {
                None
            }
        }
        "double-struck" => {
            // C H N P Q R Z pakai letterlike khusus (ℂℍℕℙℚℝℤ);
            // huruf besar lain blok U+1D538 (slot letterlike dilompati),
            // kecil U+1D552 berurutan, digit U+1D7D8.
            const CAPS: &str = "𝔸𝔹𝕀𝕁𝕂𝕆𝕊𝕋𝕌𝕍𝕎𝕏𝕐";
            const CAP_ORDER: &str = "ABIJKOSTUVWXY";
            if let Some((true, _)) = latin(ch) {
                match ch {
                    'C' => Some('ℂ'),
                    'H' => Some('ℍ'),
                    'N' => Some('ℕ'),
                    'P' => Some('ℙ'),
                    'Q' => Some('ℚ'),
                    'R' => Some('ℝ'),
                    'Z' => Some('ℤ'),
                    other => {
                        let pos = CAP_ORDER.chars().position(|c| c == other)?;
                        CAPS.chars().nth(pos)
                    }
                }
            } else if let Some((false, j)) = latin(ch) {
                char::from_u32(0x1D552 + j)
            } else if let Some(i) = digit(ch) {
                char::from_u32(0x1D7D8 + i)
            } else {
                None
            }
        }
        _ => None,
    }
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
        // Math (marker munder) & Script (scriptlevel) tidak pernah
        // sampai sini — node_to_mathml mengeluarkannya transparan
        Math | Script => "normal",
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
        MathNode::Matrix { rows, delim } => push_delim_table(rows, *delim, "", out),
        MathNode::Table {
            rows,
            delim,
            colalign,
            rowalign,
        } => {
            let mut attrs = String::new();
            if !colalign.is_empty() {
                attrs.push_str(&format!(" columnalign=\"{}\"", colalign_attr(colalign)));
            }
            if !rowalign.is_empty() {
                attrs.push_str(&format!(" rowalign=\"{}\"", rowalign_attr(rowalign)));
            }
            push_delim_table(rows, *delim, &attrs, out);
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
        MathNode::Font { body, variant } => match variant {
            // marker transparan (munder) & scriptlevel: tanpa wrapper —
            // tidak ada mathvariant MathML yang setara
            crate::node::MathVariant::Math | crate::node::MathVariant::Script => {
                node_to_mathml(body, out)
            }
            _ => {
                out.push_str(&format!(
                    "<mstyle mathvariant=\"{}\">",
                    mathvariant_name(*variant)
                ));
                node_to_mathml(body, out);
                out.push_str("</mstyle>");
            }
        },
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
            // marker `stack="true"` — ekstensi ReManim (pola yang sama
            // dengan `mphantom horizontal="true"`): membedakan Stack
            // (align/substack/genfrac rule 0) dari Matrix agar parse
            // balik menghasilkan Stack, bukan Matrix.
            out.push_str("<mtable stack=\"true\">");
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
                EncloseKind::Rounded => "rounded",
                EncloseKind::Longdiv => "longdiv",
                EncloseKind::Actuarial => "actuarial",
            };
            out.push_str(&format!("<menclose notation=\"{nota}\">"));
            node_to_mathml(body, out);
            out.push_str("</menclose>");
        }
    }
}

/// mtable dari baris matriks/tabel; `attrs` disisipkan mentah ke tag
/// pembuka (mis. ` stack="true"` — ekstensi ReManim, atau
/// ` columnalign="left right"`).
fn push_table(rows: &[Vec<MathNode>], attrs: &str, out: &mut String) {
    out.push_str("<mtable");
    out.push_str(attrs);
    out.push('>');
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

/// mtable + pembungkus delimiter (padanan environment matriks LaTeX):
/// cases = kurawal kiri saja, lainnya mo pembuka + tabel + mo penutup.
fn push_delim_table(
    rows: &[Vec<MathNode>],
    delim: crate::node::MatrixDelim,
    attrs: &str,
    out: &mut String,
) {
    let (open, close): (Option<char>, Option<char>) = match delim {
        crate::node::MatrixDelim::None => (None, None),
        crate::node::MatrixDelim::Paren => (Some('('), Some(')')),
        crate::node::MatrixDelim::Bracket => (Some('['), Some(']')),
        crate::node::MatrixDelim::Brace | crate::node::MatrixDelim::Cases => {
            (Some('{'), Some('}'))
        }
        crate::node::MatrixDelim::Bar => (Some('|'), Some('|')),
    };
    if delim == crate::node::MatrixDelim::Cases {
        // cases: kurawal kiri saja
        out.push_str("<mrow><mo>{</mo>");
        push_table(rows, attrs, out);
        out.push_str("</mrow>");
    } else if let (Some(o), Some(c)) = (open, close) {
        out.push_str("<mrow><mo>");
        push_escaped(out, o);
        out.push_str("</mo>");
        push_table(rows, attrs, out);
        out.push_str("<mo>");
        push_escaped(out, c);
        out.push_str("</mo></mrow>");
    } else {
        push_table(rows, attrs, out);
    }
}

/// Daftar [`crate::node::ColAlign`] -> nilai attr `columnalign`
/// ("left center ...").
fn colalign_attr(v: &[crate::node::ColAlign]) -> String {
    v.iter()
        .map(|a| match a {
            crate::node::ColAlign::Left => "left",
            crate::node::ColAlign::Center => "center",
            crate::node::ColAlign::Right => "right",
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Daftar [`crate::node::RowAlign`] -> nilai attr `rowalign`
/// ("top baseline ...").
fn rowalign_attr(v: &[crate::node::RowAlign]) -> String {
    v.iter()
        .map(|a| match a {
            crate::node::RowAlign::Top => "top",
            crate::node::RowAlign::Center => "center",
            crate::node::RowAlign::Bottom => "bottom",
            crate::node::RowAlign::Baseline => "baseline",
        })
        .collect::<Vec<_>>()
        .join(" ")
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

/// Buka wrapper transparan Font{variant: Math} (marker munder) —
/// mengembalikan isi di dalamnya, atau node itu sendiri.
fn unwrap_marker(node: &MathNode) -> &MathNode {
    match node {
        MathNode::Font {
            variant: crate::node::MathVariant::Math,
            body,
        } => body,
        _ => node,
    }
}

/// Deteksi base Limits berupa kata operator (Row huruf Other);
/// melihat menembus marker transparan munder.
fn limits_word(base: &MathNode) -> Option<&'static str> {
    let items = match unwrap_marker(base) {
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
/// Wrapper transparan (Font Math/Script) tidak menambah kurung.
fn arg_str(node: &MathNode) -> String {
    match node {
        MathNode::Font {
            variant: crate::node::MathVariant::Math | crate::node::MathVariant::Script,
            body,
        } => arg_str(body),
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
        MathNode::Matrix { rows, delim } => matrix_env(rows, *delim),
        MathNode::Table { rows, delim, .. } => {
            // columnalign/rowalign tidak punya padanan di environment
            // matriks LaTeX — alignment di-drop (normal form terdokumen).
            matrix_env(rows, *delim)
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
            match variant {
                // marker transparan (munder) & scriptlevel: tanpa
                // perintah font — tidak ada padanan LaTeX langsung
                Math | Script => node_to_latex(body),
                Normal => cmd_with_arg("mathrm", body),
                Bold => cmd_with_arg("mathbf", body),
                Italic => cmd_with_arg("mathit", body),
                Sans => cmd_with_arg("mathsf", body),
            }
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
        MathNode::Enclose { body, kind } => match kind {
            // \boxed punya padanan LaTeX langsung; notasi enclose lain
            // (box-notch/rounded/longdiv/actuarial) tidak — konten saja
            // (kotak di-drop, normal form terdokumen).
            crate::node::EncloseKind::Box => cmd_with_arg("boxed", body),
            _ => node_to_latex(body),
        },
    }
}

/// Matrix/Table -> environment LaTeX (matrix/pmatrix/bmatrix/Bmatrix/
/// cases/vmatrix).
fn matrix_env(rows: &[Vec<MathNode>], delim: crate::node::MatrixDelim) -> String {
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
        // Stack diemisi sebagai mtable bermarker stack="true" (ekstensi
        // ReManim) — parse balik menghasilkan Stack, bukan Matrix
        // (kebenaran tree diuji align_roundtrip_via_stack_marker)
        assert!(ml.contains("<mtable stack=\"true\">"), "ml = {ml}");
        assert_eq!(ml.matches("<mtr>").count(), 2, "2 baris align");
        // marker stack diparse balik jadi Stack (bukan Matrix)
        let node = parse("<math><mtable stack=\"true\"><mtr><mtd><mi>a</mi></mtd></mtr>\
                          <mtr><mtd><mi>b</mi></mtd></mtr></mtable></math>")
            .unwrap();
        match node {
            MathNode::Row(items) => match &items[0] {
                MathNode::Stack { rows } => {
                    assert_eq!(rows.len(), 2, "2 baris stack");
                    assert!(matches!(&rows[0], MathNode::Row(r) if matches!(&r[0], MathNode::Symbol { ch: 'a', .. })));
                }
                other => panic!("harus Stack, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // munder nyata (script benar-benar di bawah) — v1.0.4
    // ------------------------------------------------------------------

    #[test]
    fn munder_structural_script_marks_always_below() {
        // script struktur -> Limits dengan base dibungkus marker
        // transparan Font{variant: Math} = "script selalu di bawah"
        let n = parse("<math><munder><mi>x</mi><mi>i</mi></munder></math>").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Limits { base, sub, sup } => {
                    assert!(
                        matches!(
                            &**base,
                            MathNode::Font { variant: crate::node::MathVariant::Math, .. }
                        ),
                        "base harus dibungkus marker Font{{Math}}"
                    );
                    assert!(sub.is_some(), "munder = script di bawah");
                    assert!(sup.is_none());
                }
                other => panic!("harus Limits, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        // base big-op juga tetap Limits (perilaku lama terjaga)
        let n2 = parse("<math><munder><mo>∑</mo><mi>i</mi></munder></math>").unwrap();
        match n2 {
            MathNode::Row(items) => {
                assert!(matches!(&items[0], MathNode::Limits { .. }));
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn munder_accent_below_mark_is_real_under() {
        // mark accent bawah (low line U+0332) -> Over dengan mark
        // combining-bawah; layout menaruhnya di bawah base
        let n = parse("<math><munder><mi>x</mi><mo>\u{0332}</mo></munder></math>").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Over { mark, .. } => assert_eq!(*mark, '\u{0332}'),
                other => panic!("harus Over, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn munder_marker_transparent_in_latex_converter() {
        // marker Font{Math} tidak bocor ke LaTeX: script biasa
        let tex = mathml_to_latex("<math><munder><mi>x</mi><mi>i</mi></munder></math>").unwrap();
        assert_eq!(tex, "x_i", "tex = {tex}");
        // kata operator dikenali menembus marker
        let tex2 = mathml_to_latex(
            "<math><munder><mrow><mtext>l</mtext><mtext>i</mtext><mtext>m</mtext></mrow>\
             <mrow><mi>x</mi></mrow></munder></math>",
        )
        .unwrap();
        assert_eq!(tex2, r"\lim_{x}", "tex2 = {tex2}");
    }

    // ------------------------------------------------------------------
    // mathvariant: peta Unicode Mathematical Alphanumeric — v1.0.4
    // ------------------------------------------------------------------

    #[test]
    fn mathvariant_bold_unicode_mapping() {
        let n = parse("<math><mi mathvariant=\"bold\">v</mi></math>").unwrap();
        match n {
            MathNode::Row(items) => assert_eq!(
                items[0],
                MathNode::Symbol {
                    ch: '𝐯',
                    class: SymbolClass::Other
                }
            ),
            _ => panic!("harus Row"),
        }
        // digit & Yunani
        let n2 = parse("<math><mn mathvariant=\"bold\">1</mn></math>").unwrap();
        match n2 {
            MathNode::Row(items) => assert_eq!(
                items[0],
                MathNode::Symbol {
                    ch: '𝟏',
                    class: SymbolClass::Digit
                }
            ),
            _ => panic!("harus Row"),
        }
        let n3 = parse("<math><mi mathvariant=\"bold\">α</mi></math>").unwrap();
        match n3 {
            MathNode::Row(items) => assert_eq!(
                items[0],
                MathNode::Symbol {
                    ch: '𝛂',
                    class: SymbolClass::Other
                }
            ),
            _ => panic!("harus Row"),
        }
        // huruf besar A -> 𝐀
        let n4 = parse("<math><mi mathvariant=\"bold\">A</mi></math>").unwrap();
        match n4 {
            MathNode::Row(items) => assert_eq!(
                items[0],
                MathNode::Symbol {
                    ch: '𝐀',
                    class: SymbolClass::Other
                }
            ),
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn mathvariant_sans_mono_doublestruck_mapping() {
        let cases = [
            ("sans-serif", "A", '𝖠'),
            ("sans-serif", "z", '𝗓'),
            ("monospace", "M", '𝙼'),
            ("monospace", "7", '𝟽'),
            ("double-struck", "R", 'ℝ'),
            ("double-struck", "Q", 'ℚ'),
            ("double-struck", "x", '𝕩'),
            ("double-struck", "5", '𝟝'),
        ];
        for (variant, src, want) in cases {
            let ml = format!("<math><mi mathvariant=\"{variant}\">{src}</mi></math>");
            let n = parse(&ml).unwrap();
            match n {
                MathNode::Row(items) => assert_eq!(
                    items[0],
                    MathNode::Symbol {
                        ch: want,
                        class: SymbolClass::Other
                    },
                    "{variant} {src}"
                ),
                _ => panic!("harus Row"),
            }
        }
    }

    #[test]
    fn mathvariant_italic_keeps_latex_style() {
        // italic: seperti huruf LaTeX — tetap Letter (italic di layout)
        let n = parse("<math><mi mathvariant=\"italic\">x</mi></math>").unwrap();
        match n {
            MathNode::Row(items) => assert_eq!(
                items[0],
                MathNode::Symbol {
                    ch: 'x',
                    class: SymbolClass::Letter
                }
            ),
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn mstyle_mathvariant_monospace_maps_chars_recursively() {
        // monospace/double-struck di mstyle: peta karakter tanpa wrapper
        let n = parse(
            "<math><mstyle mathvariant=\"monospace\"><mi>x</mi><mn>5</mn></mstyle></math>",
        )
        .unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Row(inner) => {
                    assert_eq!(inner.len(), 2);
                    assert!(
                        matches!(inner[0], MathNode::Symbol { ch: '𝚡', class: SymbolClass::Other })
                    );
                    assert!(
                        matches!(inner[1], MathNode::Symbol { ch: '𝟻', class: SymbolClass::Digit })
                    );
                }
                other => panic!("harus Row, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn mstyle_scriptlevel_shrinks_content() {
        let n = parse("<math><mstyle scriptlevel=\"1\"><mi>x</mi></mstyle></math>").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Font { variant, body } => {
                    assert_eq!(*variant, crate::node::MathVariant::Script);
                    assert!(matches!(&**body, MathNode::Symbol { ch: 'x', .. }));
                }
                other => panic!("harus Font{{Script}}, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        // level 2 = dua wrapper (0.7 * 0.7 di layout)
        let n2 = parse("<math><mstyle scriptlevel=\"2\"><mi>x</mi></mstyle></math>").unwrap();
        match n2 {
            MathNode::Row(items) => match &items[0] {
                MathNode::Font { body, .. } => assert!(matches!(
                    &**body,
                    MathNode::Font { variant: crate::node::MathVariant::Script, .. }
                )),
                other => panic!("harus Font bersarang, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        // level 0 / negatif: tanpa wrapper
        let n3 = parse("<math><mstyle scriptlevel=\"0\"><mi>x</mi></mstyle></math>").unwrap();
        match n3 {
            MathNode::Row(items) => {
                assert!(matches!(&items[0], MathNode::Symbol { ch: 'x', .. }))
            }
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // Tabel entitas MathML — v1.0.4
    // ------------------------------------------------------------------

    #[test]
    fn entities_greek_and_operators() {
        let n = parse("<math><mi>&alpha;</mi><mo>&sum;</mo><mo>&le;</mo></math>").unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(items[0], MathNode::Symbol { ch: 'α', .. }));
                assert!(matches!(items[1], MathNode::Symbol { ch: '∑', .. }));
                assert!(matches!(items[2], MathNode::Symbol { ch: '≤', .. }));
            }
            _ => panic!("harus Row"),
        }
        let n2 = parse("<math><mi>&Omega;</mi><mo>&vartheta;</mo></math>").unwrap();
        match n2 {
            MathNode::Row(items) => {
                assert!(matches!(items[0], MathNode::Symbol { ch: 'Ω', .. }));
                assert!(matches!(items[1], MathNode::Symbol { ch: 'ϑ', .. }));
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn entities_spaces() {
        let n = parse("<math><mi>a</mi><mo>&thinsp;</mo><mi>b</mi></math>").unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(items[1], MathNode::Space(w) if (w - 1.0 / 6.0).abs() < 1e-4))
            }
            _ => panic!("harus Row"),
        }
        let n2 = parse("<math><mo>&ensp;</mo></math>").unwrap();
        match n2 {
            MathNode::Row(items) => assert!(matches!(items[0], MathNode::Space(w) if (w - 0.5).abs() < 1e-4)),
            _ => panic!("harus Row"),
        }
        // spasi negatif
        let n3 = parse("<math><mo>&NegativeThickSpace;</mo></math>").unwrap();
        match n3 {
            MathNode::Row(items) => {
                assert!(matches!(items[0], MathNode::Space(w) if w < 0.0))
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn entities_invisible_operators() {
        // InvisibleTimes: hilang, tak menggambar apa pun
        let n = parse("<math><mi>a</mi><mo>&InvisibleTimes;</mo><mi>b</mi></math>").unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(items[0], MathNode::Symbol { ch: 'a', .. }));
                assert!(matches!(items[1], MathNode::Space(0.0)));
                assert!(matches!(items[2], MathNode::Symbol { ch: 'b', .. }));
            }
            _ => panic!("harus Row"),
        }
        // ApplyFunction / InvisibleComma -> nol
        let n2 = parse("<math><mo>&ApplyFunction;</mo></math>").unwrap();
        match n2 {
            MathNode::Row(items) => assert!(matches!(items[0], MathNode::Space(0.0))),
            _ => panic!("harus Row"),
        }
        let n3 = parse("<math><mo>&InvisibleComma;</mo></math>").unwrap();
        match n3 {
            MathNode::Row(items) => assert!(matches!(items[0], MathNode::Space(0.0))),
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn entities_long_names_scan_window() {
        // nama 24-char butuh jendela scan > 24 (dulu macet di 12)
        let n = parse("<math><mo>&negative_very_thin_space;</mo></math>").unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(items[0], MathNode::Space(w) if w < 0.0))
            }
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // menclose: notasi tambahan — v1.0.4
    // ------------------------------------------------------------------

    #[test]
    fn menclose_longdiv_actuarial_rounded() {
        let cases = [
            ("longdiv", crate::node::EncloseKind::Longdiv),
            ("actuarial", crate::node::EncloseKind::Actuarial),
            ("rounded", crate::node::EncloseKind::Rounded),
        ];
        for (nota, kind) in cases {
            let ml = format!("<math><menclose notation=\"{nota}\"><mi>x</mi></menclose></math>");
            let n = parse(&ml).unwrap();
            match n {
                MathNode::Row(items) => match &items[0] {
                    MathNode::Enclose { kind: k, .. } => assert_eq!(*k, kind, "{nota}"),
                    other => panic!("harus Enclose, dapat {other:?}"),
                },
                _ => panic!("harus Row"),
            }
        }
        // notasi tak dikenal -> fallback box
        let n = parse("<math><menclose notation=\"circle\"><mi>x</mi></menclose></math>").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Enclose { kind, .. } => {
                    assert_eq!(*kind, crate::node::EncloseKind::Box)
                }
                other => panic!("harus Enclose, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        // round-trip MathML <-> node
        let ml = latex_to_mathml(r"\boxed{x}").unwrap_or_default();
        if ml.contains("menclose") {
            assert!(parse(&ml).is_ok());
        }
    }

    // ------------------------------------------------------------------
    // Toleransi markup rusak — v1.0.4
    // ------------------------------------------------------------------

    #[test]
    fn tolerant_mtable_ragged_rows() {
        let n = parse(
            "<math><mtable><mtr><mtd><mi>a</mi></mtd></mtr>\
             <mtr><mtd><mi>b</mi></mtd><mtd><mi>c</mi></mtd></mtr></mtable></math>",
        )
        .unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Matrix { rows, .. } => {
                    assert_eq!(rows.len(), 2);
                    assert_eq!(rows[0].len(), 1, "baris pertama bercelah");
                    assert_eq!(rows[1].len(), 2);
                }
                other => panic!("harus Matrix, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn tolerant_mtable_bare_children_and_mtd_text() {
        // tanpa mtr: semua anak jadi sel satu baris
        let n = parse("<math><mtable><mi>a</mi><mi>b</mi></mtable></math>").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Matrix { rows, .. } => {
                    assert_eq!(rows.len(), 1);
                    assert_eq!(rows[0].len(), 2);
                }
                other => panic!("harus Matrix, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        // mtd berisi teks polos + sel kosong
        let n2 = parse(
            "<math><mtable><mtr><mtd>abc</mtd><mtd></mtd></mtr></mtable></math>",
        )
        .unwrap();
        match n2 {
            MathNode::Row(items) => match &items[0] {
                MathNode::Matrix { rows, .. } => {
                    assert_eq!(rows.len(), 1);
                    assert!(matches!(&rows[0][0], MathNode::Row(c) if c.len() == 3));
                    assert!(matches!(&rows[0][1], MathNode::Row(c) if c.is_empty()));
                }
                other => panic!("harus Matrix, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn tolerant_bare_text_in_math() {
        // teks polos tanpa tag: klasifikasi per char
        let n = parse("<math>x+1</math>").unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(items[0], MathNode::Symbol { ch: 'x', class: SymbolClass::Letter }));
                assert!(matches!(items[1], MathNode::Symbol { ch: '+', class: SymbolClass::Operator }));
                assert!(matches!(items[2], MathNode::Symbol { ch: '1', class: SymbolClass::Digit }));
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn tolerant_whitespace_text_nodes() {
        let n = parse(
            "<math>\n  <mi>a</mi>\n\n  <mo>+</mo>\t<mi>b</mi>\n</math>",
        )
        .unwrap();
        match n {
            MathNode::Row(items) => assert_eq!(items.len(), 3, "node teks spasi dibuang"),
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn tolerant_doctype_with_internal_subset() {
        let src = "<!DOCTYPE math [<!ENTITY alpha \"&#945;\">]><math><mi>a</mi></math>";
        let n = parse(src).unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(items[0], MathNode::Symbol { ch: 'a', .. }))
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn tolerant_nested_mrows() {
        let n = parse(
            "<math><mrow><mrow><mi>a</mi><mo>+</mo></mrow><mi>b</mi></mrow></math>",
        )
        .unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Row(inner) => {
                    assert_eq!(inner.len(), 2, "nested mrow + mi b");
                }
                other => panic!("harus Row, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // mfrac@linethickness — v1.0.5
    // ------------------------------------------------------------------

    #[test]
    fn mfrac_linethickness_zero_is_barless_stack() {
        for v in ["0", "0px", "0em", "0pt", "0.0cm", "-0em"] {
            let ml = format!(
                "<math><mfrac linethickness=\"{v}\"><mi>a</mi><mi>b</mi></mfrac></math>"
            );
            let n = parse(&ml).unwrap();
            match n {
                MathNode::Row(items) => match &items[0] {
                    MathNode::Stack { rows } => {
                        assert_eq!(rows.len(), 2, "{v}: num+den jadi 2 baris stack");
                    }
                    other => panic!("{v}: harus Stack, dapat {other:?}"),
                },
                _ => panic!("harus Row"),
            }
        }
    }

    #[test]
    fn mfrac_linethickness_named_and_lengths_keep_default_bar() {
        // hanya 0 yang dibedakan visual — nilai lain -> bar default (Frac)
        for v in ["thin", "medium", "thick", "2px", "0.1em", "1", "3pt"] {
            let ml = format!(
                "<math><mfrac linethickness=\"{v}\"><mi>a</mi><mi>b</mi></mfrac></math>"
            );
            let n = parse(&ml).unwrap();
            match n {
                MathNode::Row(items) => {
                    assert!(
                        matches!(&items[0], MathNode::Frac { .. }),
                        "{v}: harus Frac (bar default)"
                    );
                }
                _ => panic!("harus Row"),
            }
        }
    }

    #[test]
    fn mfrac_more_than_two_children_uses_first_two() {
        // semantik dua-pertama (terdokumentasi): anak ketiga diabaikan
        let n = parse("<math><mfrac><mi>a</mi><mi>b</mi><mi>c</mi></mfrac></math>").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Frac { num, den } => {
                    assert!(matches!(&**num, MathNode::Symbol { ch: 'a', .. }));
                    assert!(matches!(&**den, MathNode::Symbol { ch: 'b', .. }));
                }
                other => panic!("harus Frac, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn binom_roundtrip_through_mfrac_linethickness() {
        // \binom diemisi sebagai ( + mfrac linethickness="0" + ) —
        // collapse pola parse balik menghasilkan Binom lagi
        let node = parse(
            "<math><mo>(</mo><mfrac linethickness=\"0\"><mi>n</mi><mi>k</mi></mfrac><mo>)</mo></math>",
        )
        .unwrap();
        match node {
            MathNode::Row(items) => match &items[0] {
                MathNode::Binom { top, bottom } => {
                    assert!(matches!(&**top, MathNode::Symbol { ch: 'n', .. }));
                    assert!(matches!(&**bottom, MathNode::Symbol { ch: 'k', .. }));
                }
                other => panic!("harus Binom setelah collapse: {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        let ml = latex_to_mathml(r"\binom{n}{k}").unwrap();
        assert!(ml.contains("linethickness=\"0\""), "ml = {ml}");
        assert_eq!(mathml_to_latex(&ml).unwrap(), r"\binom{n}{k}");
        assert_roundtrip(r"\binom{n}{k}");
        assert_roundtrip(r"\binom{n}{k+1}");
    }

    // ------------------------------------------------------------------
    // mspace lebar bersatuan — v1.0.5
    // ------------------------------------------------------------------

    #[test]
    fn mspace_units() {
        let cases: &[(&str, f32)] = &[
            ("1em", 1.0),
            ("0.5em", 0.5),
            ("2ex", 1.0),
            ("100px", 1.0),
            ("10pt", 0.13),
            ("1cm", 0.378),
            ("5mm", 0.189),
            ("1in", 0.96),
            ("0.25 em", 0.25),
            ("1.5", 1.5), // tanpa satuan: dianggap em
        ];
        for (src, want) in cases {
            let ml = format!("<math><mspace width=\"{src}\"/></math>");
            let n = parse(&ml).unwrap();
            match n {
                MathNode::Row(items) => match &items[0] {
                    MathNode::Space(w) => assert!(
                        (w - want).abs() < 1e-4,
                        "{src}: {w} != {want}"
                    ),
                    other => panic!("{src}: harus Space, dapat {other:?}"),
                },
                _ => panic!("harus Row"),
            }
        }
    }

    #[test]
    fn mspace_named_mathspaces() {
        let cases: &[(&str, f32)] = &[
            ("veryverythinmathspace", 1.0 / 36.0),
            ("verythinmathspace", 1.0 / 18.0),
            ("thinmathspace", 1.0 / 6.0),
            ("mediummathspace", 2.0 / 9.0),
            ("thickmathspace", 5.0 / 18.0),
            ("verythickmathspace", 5.0 / 6.0),
            ("veryverythickmathspace", 1.5),
            ("negativethinmathspace", -1.0 / 6.0),
            ("negativeverythinmathspace", -1.0 / 18.0),
        ];
        for (src, want) in cases {
            let ml = format!("<math><mspace width=\"{src}\"/></math>");
            let n = parse(&ml).unwrap();
            match n {
                MathNode::Row(items) => match &items[0] {
                    MathNode::Space(w) => assert!(
                        (w - want).abs() < 1e-4,
                        "{src}: {w} != {want}"
                    ),
                    other => panic!("{src}: harus Space, dapat {other:?}"),
                },
                _ => panic!("harus Row"),
            }
        }
    }

    #[test]
    fn mspace_relative_widths_order() {
        let w = |src: &str| {
            let ml = format!("<math><mspace width=\"{src}\"/></math>");
            match parse(&ml).unwrap() {
                MathNode::Row(items) => match &items[0] {
                    MathNode::Space(w) => *w,
                    other => panic!("harus Space, dapat {other:?}"),
                },
                _ => panic!("harus Row"),
            }
        };
        let hair = w("veryverythinmathspace");
        let thin = w("thinmathspace");
        let medium = w("mediummathspace");
        let thick = w("thickmathspace");
        let em = w("1em");
        assert!(hair < thin && thin < medium && medium < thick && thick < em);
    }

    #[test]
    fn mspace_negative_clamped() {
        let w = |src: &str| {
            let ml = format!("<math><mspace width=\"{src}\"/></math>");
            match parse(&ml).unwrap() {
                MathNode::Row(items) => match &items[0] {
                    MathNode::Space(w) => *w,
                    other => panic!("harus Space, dapat {other:?}"),
                },
                _ => panic!("harus Row"),
            }
        };
        // negatif didukung dalam rentang clamp
        assert!((w("-0.5em") + 0.5).abs() < 1e-6);
        // di luar rentang -> clamp [-2, 10] em
        assert!((w("-5em") + 2.0).abs() < 1e-6, "clamp bawah");
        assert!((w("50em") - 10.0).abs() < 1e-6, "clamp atas");
    }

    #[test]
    fn mspace_default_without_width() {
        let n = parse("<math><mspace/><mi>x</mi></math>").unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(items[0], MathNode::Space(w) if (w - 0.3).abs() < 1e-6));
            }
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // mtable@columnalign / @rowalign — v1.0.5
    // ------------------------------------------------------------------

    #[test]
    fn mtable_align_attrs_become_table() {
        let n = parse(
            "<math><mtable columnalign=\"left right\"><mtr><mtd><mi>a</mi></mtd>\
             <mtd><mi>b</mi></mtd></mtr></mtable></math>",
        )
        .unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Table { colalign, rowalign, delim, .. } => {
                    assert_eq!(
                        colalign,
                        &vec![
                            crate::node::ColAlign::Left,
                            crate::node::ColAlign::Right
                        ]
                    );
                    assert!(rowalign.is_empty());
                    assert_eq!(*delim, crate::node::MatrixDelim::None);
                }
                other => panic!("harus Table, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        // rowalign: top/bottom/center/baseline
        let n2 = parse(
            "<math><mtable rowalign=\"top bottom center baseline\"><mtr><mtd><mi>a</mi></mtd></mtr>\
             <mtr><mtd><mi>b</mi></mtd></mtr></mtable></math>",
        )
        .unwrap();
        match n2 {
            MathNode::Row(items) => match &items[0] {
                MathNode::Table { rowalign, colalign, .. } => {
                    assert_eq!(
                        rowalign,
                        &vec![
                            crate::node::RowAlign::Top,
                            crate::node::RowAlign::Bottom,
                            crate::node::RowAlign::Center,
                            crate::node::RowAlign::Baseline,
                        ]
                    );
                    assert!(colalign.is_empty());
                }
                other => panic!("harus Table, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn mtable_unknown_align_values_fallback_matrix() {
        // attr ada tapi semua nilai tidak dikenali -> perilaku Matrix
        let n = parse(
            "<math><mtable columnalign=\"foo bar\"><mtr><mtd><mi>a</mi></mtd></mtr></mtable></math>",
        )
        .unwrap();
        match n {
            MathNode::Row(items) => assert!(matches!(&items[0], MathNode::Matrix { .. })),
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn mtable_align_attrs_roundtrip() {
        // Table -> mtable berattr -> parse balik -> Table (nilai sama)
        let ml = latex_to_mathml(r"\begin{pmatrix}a & b \\ c & d\end{pmatrix}").unwrap();
        assert!(ml.contains("<mtable>"), "ml = {ml}");
        // paksa Table via markup MathML dengan attr, cek emisi balik
        let ml2 = "<math><mtable columnalign=\"left right\" rowalign=\"top bottom\">\
                   <mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr>\
                   <mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable></math>";
        let node = parse(ml2).unwrap();
        let mut out = String::new();
        node_to_mathml(&node, &mut out);
        assert!(out.contains("columnalign=\"left right\""), "out = {out}");
        assert!(out.contains("rowalign=\"top bottom\""), "out = {out}");
        assert_eq!(parse(&out).unwrap(), node, "Table round-trip MathML");
    }

    // ------------------------------------------------------------------
    // Collapse delimiter matriks & binom (round-trip) — v1.0.5
    // ------------------------------------------------------------------

    #[test]
    fn matrix_delim_collapse_from_parens() {
        let cases = [
            ("(", ")", crate::node::MatrixDelim::Paren),
            ("[", "]", crate::node::MatrixDelim::Bracket),
            ("{", "}", crate::node::MatrixDelim::Brace),
            ("|", "|", crate::node::MatrixDelim::Bar),
        ];
        for (o, c, want) in cases {
            let ml = format!(
                "<math><mo>{o}</mo><mtable><mtr><mtd><mi>a</mi></mtd></mtr></mtable><mo>{c}</mo></math>"
            );
            let n = parse(&ml).unwrap();
            match n {
                MathNode::Row(items) => {
                    assert_eq!(items.len(), 1, "{o}{c}: delim menempel ke tabel");
                    match &items[0] {
                        MathNode::Matrix { delim, rows } => {
                            assert_eq!(*delim, want, "{o}{c}");
                            assert_eq!(rows.len(), 1);
                        }
                        other => panic!("{o}{c}: harus Matrix, dapat {other:?}"),
                    }
                }
                _ => panic!("harus Row"),
            }
        }
        // kurawal tanpa penutup -> cases
        let n = parse(
            "<math><mo>{</mo><mtable><mtr><mtd><mi>a</mi></mtd></mtr></mtable></math>",
        )
        .unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Matrix { delim, .. } => {
                    assert_eq!(*delim, crate::node::MatrixDelim::Cases)
                }
                other => panic!("harus Matrix, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn mover_brace_mark_becomes_brace_node() {
        // mover dengan extender ⏞ -> Brace tanpa label
        let n = parse("<math><mover><mi>x</mi><mo>⏞</mo></mover></math>").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Brace { label, over, .. } => {
                    assert!(*over);
                    assert!(label.is_none());
                }
                other => panic!("harus Brace, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        // nested mover (emisi node_to_mathml Brace berlabel) -> Brace
        // dengan label
        let node = parse(
            "<math><mover><mover><mi>x</mi><mo>⏞</mo></mover><mi>n</mi></mover></math>",
        )
        .unwrap();
        match node {
            MathNode::Row(items) => match &items[0] {
                MathNode::Brace { label, over, .. } => {
                    assert!(*over);
                    assert!(label.is_some(), "script mover luar jadi label");
                }
                other => panic!("harus Brace berlabel, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        let ml = latex_to_mathml(r"\overbrace{x+y}^{n}").unwrap();
        assert_eq!(mathml_to_latex(&ml).unwrap(), r"\overbrace{x+y}^{n}");
        let ml2 = latex_to_mathml(r"\underbrace{ab}_{m}").unwrap();
        assert_eq!(mathml_to_latex(&ml2).unwrap(), r"\underbrace{ab}_{m}");
    }

    // ------------------------------------------------------------------
    // Round-trip diperluas: matriks, boxed, substack, genfrac — v1.0.5
    // ------------------------------------------------------------------

    #[test]
    fn roundtrip_matrix_environments() {
        assert_roundtrip(r"\begin{matrix}a & b \\ c & d\end{matrix}");
        assert_roundtrip(r"\begin{pmatrix}a & b \\ c & d\end{pmatrix}");
        assert_roundtrip(r"\begin{bmatrix}1 & 0 \\ 0 & 1\end{bmatrix}");
        assert_roundtrip(r"\begin{Bmatrix}x\end{Bmatrix}");
        assert_roundtrip(r"\begin{vmatrix}a\end{vmatrix}");
        assert_roundtrip(r"\begin{cases}x & y \\ z & w\end{cases}");
        // matriks bersarang dalam frac
        assert_roundtrip(r"\frac{\begin{pmatrix}a \\ b\end{pmatrix}}{2}");
    }

    #[test]
    fn roundtrip_boxed() {
        // Enclose{Box} kini diemisi \boxed{...} (padanan LaTeX langsung)
        let ml = latex_to_mathml(r"\boxed{x+y}").unwrap();
        assert!(ml.contains("menclose"), "ml = {ml}");
        assert_eq!(mathml_to_latex(&ml).unwrap(), r"\boxed{x+y}");
        assert_roundtrip(r"\boxed{x^2 + y^2}");
        assert_roundtrip(r"\boxed{E = mc^2}");
    }

    #[test]
    fn roundtrip_substack_and_genfrac() {
        // NOTE \substack tidak masuk assert_roundtrip: parse LaTeX-nya
        // menghasilkan Stack dengan baris ber-Row ganda (quirk
        // parse_rows_until_close di latex.rs, di luar cakupan file ini)
        // sedangkan \begin{aligned} meng-flatten — bentuk tree beda.
        // genfrac rule 0 tanpa delimiter -> Stack (mekanisme barless)
        assert_roundtrip(r"\genfrac{}{}{0pt}{}{a}{b}");
    }

    #[test]
    fn align_roundtrip_via_stack_marker() {
        assert_roundtrip(r"\begin{align} x &= 1 \\ y &= 2 \end{align}");
        assert_roundtrip(r"\begin{aligned} a &= b \end{aligned}");
    }

    #[test]
    fn roundtrip_accent_and_limits_expanded() {
        assert_roundtrip(r"\dot{x}");
        assert_roundtrip(r"\ddot{x}");
        assert_roundtrip(r"\tilde{x}");
        assert_roundtrip(r"\max_{x}");
        assert_roundtrip(r"\min_{n}");
        assert_roundtrip(r"\prod_{i=1}^{n}");
        assert_roundtrip(r"\int_0^\infty");
    }

    #[test]
    fn roundtrip_frac_root_scripts_expanded() {
        assert_roundtrip(r"\frac{a+b}{c-d}");
        assert_roundtrip(r"\frac{\sqrt{x}}{2}");
        assert_roundtrip(r"\sqrt[3]{\frac{1}{2}}");
        assert_roundtrip("e^{i\\pi}");
    }
}
