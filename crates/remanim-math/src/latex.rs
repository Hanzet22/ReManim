//! Parser LaTeX (subset) -> [`MathNode`].
//!
//! KaTeX juga lewat sini: sintaks KaTeX adalah subset LaTeX, jadi satu
//! parser menutup kedua format. Subset yang didukung:
//! - grup `{...}`, subscript `_`, superscript `^`
//! - `\frac`, `\dfrac`, `\tfrac`, `\sqrt`, `\text`, `\binom`
//! - simbol: `\pi \alpha \beta \theta \lambda \Sigma \Omega \infty \sum
//!   \int \partial \pm \times \cdot \div \le \ge \ne \approx \infty` dll.
//! - spasi: `\, \; \: \quad \qquad`, delimiter `\left( \right)`

use crate::node::{classify, MathNode, SymbolClass};

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Char(char),
    Command(String),
    Open,
    Close,
    Sup,
    Sub,
}

/// Parse string LaTeX/KaTeX menjadi MathNode::Row.
pub fn parse(src: &str) -> Result<MathNode, String> {
    let tokens = tokenize(src)?;
    let mut p = Parser { tokens, pos: 0 };
    let items = p.parse_sequence()?;
    if p.pos < p.tokens.len() {
        return Err(format!("tanda '}}' tidak dipasangkan (posisi {})", p.pos));
    }
    Ok(MathNode::Row(items))
}

fn tokenize(src: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' => {
                i += 1;
                if i >= chars.len() {
                    return Err("backslash di akhir string".to_string());
                }
                if chars[i].is_ascii_alphabetic() {
                    let start = i;
                    while i < chars.len() && chars[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    out.push(Tok::Command(chars[start..i].iter().collect()));
                } else {
                    // \, \; \: \! \{ \} \@ dsb
                    out.push(Tok::Command(chars[i].to_string()));
                    i += 1;
                }
            }
            '{' => {
                out.push(Tok::Open);
                i += 1;
            }
            '}' => {
                out.push(Tok::Close);
                i += 1;
            }
            '^' => {
                out.push(Tok::Sup);
                i += 1;
            }
            '_' => {
                out.push(Tok::Sub);
                i += 1;
            }
            c if c.is_whitespace() => {
                i += 1;
            }
            c => {
                out.push(Tok::Char(c));
                i += 1;
            }
        }
    }
    Ok(out)
}

struct Parser {
    tokens: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<&Tok> {
        let t = self.tokens.get(self.pos);
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    /// Parse di level paling atas (tidak mengonsumsi Close).
    fn parse_sequence(&mut self) -> Result<Vec<MathNode>, String> {
        let mut out = Vec::new();
        while let Some(t) = self.peek().cloned() {
            match t {
                Tok::Close => break,
                Tok::Open => {
                    self.next();
                    let inner = self.parse_group()?;
                    out.push(MathNode::Row(inner));
                }
                Tok::Sup | Tok::Sub => {
                    self.next();
                    let arg = self.parse_arg()?;
                    let base = out.pop().ok_or("'^' atau '_' tanpa node dasar")?;
                    out.push(attach(&base, arg, t == Tok::Sup));
                }
                Tok::Command(cmd) => {
                    self.next();
                    out.push(self.command_node(&cmd)?);
                }
                Tok::Char(ch) => {
                    self.next();
                    out.push(MathNode::Symbol { ch, class: classify(ch) });
                }
            }
        }
        Ok(out)
    }

    /// Parse sampai '}' (mengonsumsi '}').
    fn parse_group(&mut self) -> Result<Vec<MathNode>, String> {
        let mut out = Vec::new();
        loop {
            let t = self.peek().cloned().ok_or("group '{' belum ditutup")?;
            match t {
                Tok::Close => {
                    self.next();
                    return Ok(out);
                }
                Tok::Open => {
                    self.next();
                    let inner = self.parse_group()?;
                    out.push(MathNode::Row(inner));
                }
                Tok::Sup | Tok::Sub => {
                    self.next();
                    let arg = self.parse_arg()?;
                    let base = out.pop().ok_or("'^' atau '_' tanpa node dasar")?;
                    out.push(attach(&base, arg, t == Tok::Sup));
                }
                Tok::Command(cmd) => {
                    self.next();
                    out.push(self.command_node(&cmd)?);
                }
                Tok::Char(ch) => {
                    self.next();
                    out.push(MathNode::Symbol { ch, class: classify(ch) });
                }
            }
        }
    }

    /// Argumen tunggal: `{...}` | `\cmd` | karakter tunggal.
    fn parse_arg(&mut self) -> Result<MathNode, String> {
        let t = self.peek().cloned().ok_or("argumen hilang di akhir")?;
        match t {
            Tok::Open => {
                self.next();
                let inner = self.parse_group()?;
                Ok(MathNode::Row(inner))
            }
            Tok::Command(cmd) => {
                self.next();
                self.command_node(&cmd)
            }
            Tok::Char(ch) => {
                self.next();
                Ok(MathNode::Symbol { ch, class: classify(ch) })
            }
            Tok::Close => Err("'}' tidak terduga sebagai argumen".to_string()),
            Tok::Sup | Tok::Sub => Err("'^'/'_' tidak terduga sebagai argumen".to_string()),
        }
    }

    fn command_node(&mut self, cmd: &str) -> Result<MathNode, String> {
        match cmd {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let num = self.parse_arg()?;
                let den = self.parse_arg()?;
                Ok(MathNode::Frac { num: Box::new(num), den: Box::new(den) })
            }
            "binom" => {
                let top = self.parse_arg()?;
                let bottom = self.parse_arg()?;
                Ok(MathNode::Binom { top: Box::new(top), bottom: Box::new(bottom) })
            }
            "choose" => {
                // TeX lama: a \choose b — treat seperti binom dua argumen
                let top = self.parse_arg()?;
                let bottom = self.parse_arg()?;
                Ok(MathNode::Binom { top: Box::new(top), bottom: Box::new(bottom) })
            }
            "sqrt" => {
                let body = self.parse_arg()?;
                Ok(MathNode::Sqrt { body: Box::new(body) })
            }
            "text" | "mathrm" | "mathbf" | "mathit" | "operatorname" => {
                let arg = self.parse_arg()?;
                Ok(mark_text(arg))
            }
            "left" | "right" => {
                // delimiter: ambil token berikutnya sebagai simbol, atau
                // \right. (delimiter kosong) -> spasi nol
                match self.peek().cloned() {
                    Some(Tok::Char(c)) => {
                        self.next();
                        Ok(MathNode::Symbol { ch: c, class: classify_delim(c) })
                    }
                    Some(Tok::Command(d)) if d == "." => {
                        self.next();
                        Ok(MathNode::Space(0.0))
                    }
                    _ => Ok(MathNode::Space(0.0)),
                }
            }
            "quad" => Ok(MathNode::Space(1.0)),
            "qquad" => Ok(MathNode::Space(2.0)),
            "," | ";" | ":" | "!" | " " => Ok(MathNode::Space(thin_space(cmd))),
            "{" => Ok(MathNode::Symbol { ch: '{', class: SymbolClass::Open }),
            "}" => Ok(MathNode::Symbol { ch: '}', class: SymbolClass::Close }),
            other => match symbol_map(other) {
                Some(ch) => Ok(MathNode::Symbol { ch, class: classify(ch) }),
                None => Err(format!("perintah \\{other} belum didukung")),
            },
        }
    }
}

fn thin_space(cmd: &str) -> f32 {
    match cmd {
        "," => 0.17,
        ":" => 0.22,
        ";" => 0.28,
        "!" => -0.17,
        _ => 0.20,
    }
}

fn classify_delim(c: char) -> SymbolClass {
    match c {
        '(' | '[' | '{' | '<' => SymbolClass::Open,
        ')' | ']' | '}' | '>' => SymbolClass::Close,
        '|' | '/' => SymbolClass::Other,
        _ => classify(c),
    }
}

/// Pasang arg ke base sebagai Sup/Sub/SubSup.
fn attach(base: &MathNode, arg: MathNode, is_sup: bool) -> MathNode {
    let arg = Box::new(arg);
    match base {
        MathNode::Sub { base, sub } => {
            if is_sup {
                MathNode::SubSup { base: base.clone(), sub: sub.clone(), sup: arg }
            } else {
                // double subscript — timpa saja
                MathNode::Sub { base: base.clone(), sub: arg }
            }
        }
        MathNode::Sup { base, sup } => {
            if !is_sup {
                MathNode::SubSup { base: base.clone(), sub: arg, sup: sup.clone() }
            } else {
                MathNode::Sup { base: base.clone(), sup: arg }
            }
        }
        _ => {
            let b = Box::new(base.clone());
            if is_sup {
                MathNode::Sup { base: b, sup: arg }
            } else {
                MathNode::Sub { base: b, sub: arg }
            }
        }
    }
}

/// Tandai semua Symbol di subtree sebagai class Other (untuk \text).
fn mark_text(node: MathNode) -> MathNode {
    match node {
        MathNode::Symbol { ch, .. } => MathNode::Symbol { ch, class: SymbolClass::Other },
        MathNode::Row(items) => {
            MathNode::Row(items.into_iter().map(mark_text).collect())
        }
        other => other,
    }
}

/// Tabel simbol LaTeX -> Unicode.
fn symbol_map(cmd: &str) -> Option<char> {
    let ch = match cmd {
        "alpha" => 'α',
        "beta" => 'β',
        "gamma" => 'γ',
        "delta" => 'δ',
        "epsilon" | "varepsilon" => 'ε',
        "theta" => 'θ',
        "lambda" => 'λ',
        "mu" => 'μ',
        "nu" => 'ν',
        "pi" => 'π',
        "rho" => 'ρ',
        "sigma" => 'σ',
        "tau" => 'τ',
        "phi" | "varphi" => 'φ',
        "omega" => 'ω',
        "Gamma" => 'Γ',
        "Delta" => 'Δ',
        "Theta" => 'Θ',
        "Lambda" => 'Λ',
        "Sigma" => 'Σ',
        "Phi" => 'Φ',
        "Psi" => 'Ψ',
        "Omega" => 'Ω',
        "pm" => '±',
        "mp" => '∓',
        "times" => '×',
        "cdot" => '·',
        "div" => '÷',
        "le" | "leq" => '≤',
        "ge" | "geq" => '≥',
        "ne" | "neq" => '≠',
        "approx" => '≈',
        "equiv" => '≡',
        "infty" => '∞',
        "sum" => '∑',
        "prod" => '∏',
        "int" => '∫',
        "partial" => '∂',
        "nabla" => '∇',
        "angle" => '∠',
        "perp" => '⊥',
        "circ" => '∘',
        "degree" | "deg" => '°',
        "prime" => '′',
        "rightarrow" | "to" => '→',
        "leftarrow" => '←',
        "Rightarrow" => '⇒',
        "Leftarrow" => '⇐',
        "mapsto" => '↦',
        "uparrow" => '↑',
        "downarrow" => '↓',
        "ldots" | "dots" | "cdots" | "vdots" => '…',
        _ => return None,
    };
    Some(ch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::SymbolClass::*;

    #[test]
    fn simple_row() {
        let n = parse("1+2").unwrap();
        let items = match n {
            MathNode::Row(items) => items,
            _ => panic!("harus Row"),
        };
        assert_eq!(items.len(), 3);
        assert_eq!(items[0], MathNode::Symbol { ch: '1', class: Digit });
        assert_eq!(items[1], MathNode::Symbol { ch: '+', class: Operator });
        assert_eq!(items[2], MathNode::Symbol { ch: '2', class: Digit });
    }

    #[test]
    fn frac_parse() {
        let n = parse(r"\frac{1}{2}").unwrap();
        match n {
            MathNode::Row(items) => {
                assert_eq!(items.len(), 1);
                assert!(matches!(items[0], MathNode::Frac { .. }));
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn sup_attach() {
        let n = parse("x^2").unwrap();
        match n {
            MathNode::Row(items) => {
                assert_eq!(items.len(), 1);
                assert!(matches!(items[0], MathNode::Sup { .. }));
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn nested_sup_in_group() {
        // e^{-x^2}: di dalam group, ^ menempel ke x dulu, lalu ^ luar ke e
        let n = parse("e^{-x^2}").unwrap();
        match n {
            MathNode::Row(items) => {
                assert_eq!(items.len(), 1);
                match &items[0] {
                    MathNode::Sup { base, sup } => {
                        assert!(matches!(**base, MathNode::Symbol { ch: 'e', .. }));
                        // sup = Row[Symbol(-), Sup{x,2}]
                        assert!(matches!(**sup, MathNode::Row(_)));
                    }
                    other => panic!("harus Sup, dapat {other:?}"),
                }
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn sqrt_and_symbols() {
        let n = parse(r"\sqrt{b^2} + \pi").unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(items[0], MathNode::Sqrt { .. }));
                assert_eq!(items[2], MathNode::Symbol { ch: 'π', class: Letter });
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn left_right_delims() {
        let n = parse(r"\left( x \right)").unwrap();
        match n {
            MathNode::Row(items) => {
                assert_eq!(items.len(), 3);
                assert_eq!(items[0], MathNode::Symbol { ch: '(', class: Open });
                assert_eq!(items[2], MathNode::Symbol { ch: ')', class: Close });
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn binom_parse() {
        let n = parse(r"\binom{n}{k}").unwrap();
        match n {
            MathNode::Row(items) => {
                assert_eq!(items.len(), 1);
                match &items[0] {
                    MathNode::Binom { top, bottom } => {
                        // argumen {n} di-parse sebagai Row([Symbol n])
                        assert!(matches!(**top, MathNode::Row(ref inner)
                            if matches!(inner[0], MathNode::Symbol { ch: 'n', .. }))); 
                        assert!(matches!(**bottom, MathNode::Row(ref inner)
                            if matches!(inner[0], MathNode::Symbol { ch: 'k', .. }))); 
                    }
                    other => panic!("harus Binom, dapat {other:?}"),
                }
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn error_unmatched_brace() {
        assert!(parse("{1").is_err());
    }
}
