//! Parser LaTeX (subset) -> [`MathNode`].
//!
//! KaTeX juga lewat sini: sintaks KaTeX adalah subset LaTeX, jadi satu
//! parser menutup kedua format (modul [`crate::katex`] membungkus
//! error-nya jadi gaya KaTeX dengan saran perintah).
//!
//! Subset yang didukung:
//! - grup `{...}`, subscript `_`, superscript `^`
//! - `\frac \dfrac \tfrac \cfrac \sqrt \binom \choose \sqrt[n]{}`
//! - environment matriks: `\begin{matrix|pmatrix|bmatrix|Bmatrix|
//!   vmatrix|cases|array} ... \end{...}` dengan `&` dan `\\`
//! - accent: `\hat \bar \dot \ddot \tilde \vec`
//! - `\text \mathrm \mathbf \mathit \operatorname \mathbb`
//! - `\left( \right)` + spasi `\, \; \: \! \quad \qquad`
//! - 150+ simbol (`\pi \sum \int \oplus \subseteq \Rightarrow ...`)

use crate::node::{classify, MathNode, MatrixDelim, SymbolClass};

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Char(char),
    Command(String),
    Open,
    Close,
    Sup,
    Sub,
}

/// Error parse LaTeX terstruktur (posisi = index karakter sumber).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatexError {
    pub message: String,
    pub position: Option<usize>,
    /// Perintah yang bermasalah (untuk saran KaTeX), bila relevan.
    pub command: Option<String>,
}

impl std::fmt::Display for LatexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.position {
            Some(pos) => write!(f, "{} (posisi {})", self.message, pos),
            None => write!(f, "{}", self.message),
        }
    }
}

impl LatexError {
    fn new(message: impl Into<String>, position: Option<usize>) -> Self {
        Self {
            message: message.into(),
            position,
            command: None,
        }
    }
}

/// Daftar semua perintah yang dikenal (untuk saran KaTeX).
pub const KNOWN_COMMANDS: &[&str] = &[
    "frac",
    "dfrac",
    "tfrac",
    "cfrac",
    "binom",
    "choose",
    "sqrt",
    "text",
    "mathrm",
    "mathbf",
    "mathit",
    "mathbb",
    "operatorname",
    "left",
    "right",
    "quad",
    "qquad",
    "hat",
    "bar",
    "dot",
    "ddot",
    "tilde",
    "vec",
    "begin",
    "end",
    "alpha",
    "beta",
    "gamma",
    "delta",
    "epsilon",
    "varepsilon",
    "zeta",
    "eta",
    "theta",
    "vartheta",
    "iota",
    "kappa",
    "lambda",
    "mu",
    "nu",
    "xi",
    "omicron",
    "pi",
    "varpi",
    "rho",
    "varrho",
    "sigma",
    "varsigma",
    "tau",
    "upsilon",
    "phi",
    "varphi",
    "chi",
    "psi",
    "omega",
    "Gamma",
    "Delta",
    "Theta",
    "Lambda",
    "Xi",
    "Pi",
    "Sigma",
    "Upsilon",
    "Phi",
    "Psi",
    "Omega",
    "pm",
    "mp",
    "times",
    "cdot",
    "div",
    "star",
    "ast",
    "oplus",
    "ominus",
    "otimes",
    "odot",
    "cup",
    "cap",
    "sqcup",
    "sqcap",
    "uplus",
    "wedge",
    "vee",
    "dagger",
    "ddagger",
    "le",
    "leq",
    "ge",
    "geq",
    "ne",
    "neq",
    "approx",
    "equiv",
    "sim",
    "simeq",
    "cong",
    "propto",
    "prec",
    "succ",
    "preceq",
    "succeq",
    "subset",
    "supset",
    "subseteq",
    "supseteq",
    "in",
    "notin",
    "ni",
    "ll",
    "gg",
    "models",
    "vdash",
    "dashv",
    "parallel",
    "perp",
    "mid",
    "nmid",
    "infty",
    "sum",
    "prod",
    "coprod",
    "int",
    "iint",
    "iiint",
    "oint",
    "bigcup",
    "bigcap",
    "bigoplus",
    "bigotimes",
    "partial",
    "nabla",
    "nabla",
    "angle",
    "triangle",
    "surd",
    "nleq",
    "circ",
    "bullet",
    "diamond",
    "bigcirc",
    "degree",
    "deg",
    "prime",
    "rightarrow",
    "to",
    "leftarrow",
    "gets",
    "leftrightarrow",
    "Rightarrow",
    "Leftarrow",
    "Leftrightarrow",
    "longrightarrow",
    "implies",
    "iff",
    "mapsto",
    "uparrow",
    "downarrow",
    "updownarrow",
    "nearrow",
    "searrow",
    "swarrow",
    "nwarrow",
    "hookrightarrow",
    "hookleftarrow",
    "rightleftharpoons",
    "ldots",
    "dots",
    "cdots",
    "vdots",
    "ddots",
    "forall",
    "exists",
    "nexists",
    "neg",
    "lnot",
    "land",
    "lor",
    "therefore",
    "because",
    "emptyset",
    "varnothing",
    "hbar",
    "ell",
    "wp",
    "Re",
    "Im",
    "aleph",
    "AA",
    "copyright",
    "nleqslant",
    "ngeqslant",
    "nleq",
    "ngeq",
    "lhd",
    "rhd",
    "dotsc",
    "bmod",
    "pmod",
    "overline",
    "underline",
    "widehat",
    "widetilde",
];

/// Parse string LaTeX/KaTeX menjadi MathNode::Row.
pub fn parse(src: &str) -> Result<MathNode, LatexError> {
    parse_diagnostics(src).map(|(node, _)| node)
}

/// Parse + kumpulkan warning (dipakai jalur KaTeX).
pub fn parse_diagnostics(src: &str) -> Result<(MathNode, Vec<String>), LatexError> {
    let (tokens, positions) = tokenize(src)?;
    let mut p = Parser {
        tokens,
        positions,
        pos: 0,
        warnings: Vec::new(),
    };
    let items = p.parse_sequence()?;
    if p.pos < p.tokens.len() {
        return Err(LatexError {
            message: "tanda '}' tidak dipasangkan".into(),
            position: Some(p.positions.get(p.pos).copied().unwrap_or(0)),
            command: None,
        });
    }
    let warnings = std::mem::take(&mut p.warnings);
    Ok((MathNode::Row(items), warnings))
}

/// Tokenize + posisi karakter tiap token.
fn tokenize(src: &str) -> Result<(Vec<Tok>, Vec<usize>), LatexError> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut positions = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' => {
                positions.push(i);
                i += 1;
                if i >= chars.len() {
                    return Err(LatexError::new("backslash di akhir string", Some(i)));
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
                positions.push(i);
                i += 1;
            }
            '}' => {
                out.push(Tok::Close);
                positions.push(i);
                i += 1;
            }
            '^' => {
                out.push(Tok::Sup);
                positions.push(i);
                i += 1;
            }
            '_' => {
                out.push(Tok::Sub);
                positions.push(i);
                i += 1;
            }
            c if c.is_whitespace() => {
                i += 1;
            }
            c => {
                out.push(Tok::Char(c));
                positions.push(i);
                i += 1;
            }
        }
    }
    Ok((out, positions))
}

struct Parser {
    tokens: Vec<Tok>,
    positions: Vec<usize>,
    pos: usize,
    warnings: Vec<String>,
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

    /// Posisi token yang BARUSAN dikonsumsi (untuk error perintah).
    fn consumed(&self) -> usize {
        if self.pos == 0 {
            return 0;
        }
        self.positions
            .get(self.pos - 1)
            .or_else(|| self.positions.last())
            .copied()
            .unwrap_or(0)
    }

    /// Posisi token saat ini, mundur ke token terakhir bila sudah di ujung.
    fn here_or_last(&self) -> usize {
        self.positions
            .get(self.pos)
            .or_else(|| self.positions.last())
            .copied()
            .unwrap_or(0)
    }

    fn err(&self, msg: impl Into<String>) -> LatexError {
        LatexError::new(msg, Some(self.here_or_last()))
    }

    fn err_cmd(&self, msg: impl Into<String>, cmd: impl Into<String>) -> LatexError {
        LatexError {
            message: msg.into(),
            position: Some(self.consumed()),
            command: Some(cmd.into()),
        }
    }

    /// Parse di level paling atas (tidak mengonsumsi Close).
    fn parse_sequence(&mut self) -> Result<Vec<MathNode>, LatexError> {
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
                    let base = match out.pop() {
                        Some(b) => b,
                        None => return Err(self.err("'^' atau '_' tanpa node dasar")),
                    };
                    out.push(attach(&base, arg, t == Tok::Sup, &mut self.warnings));
                }
                Tok::Command(cmd) => {
                    self.next();
                    out.push(self.command_node(&cmd)?);
                }
                Tok::Char(ch) => {
                    self.next();
                    out.push(MathNode::Symbol {
                        ch,
                        class: classify(ch),
                    });
                }
            }
        }
        Ok(out)
    }

    /// Parse sampai '}' (mengonsumsi '}').
    fn parse_group(&mut self) -> Result<Vec<MathNode>, LatexError> {
        let mut out = Vec::new();
        loop {
            let t = match self.peek().cloned() {
                Some(t) => t,
                None => return Err(self.err("group '{' belum ditutup")),
            };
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
                    let base = match out.pop() {
                        Some(b) => b,
                        None => return Err(self.err("'^' atau '_' tanpa node dasar")),
                    };
                    out.push(attach(&base, arg, t == Tok::Sup, &mut self.warnings));
                }
                Tok::Command(cmd) => {
                    self.next();
                    out.push(self.command_node(&cmd)?);
                }
                Tok::Char(ch) => {
                    self.next();
                    out.push(MathNode::Symbol {
                        ch,
                        class: classify(ch),
                    });
                }
            }
        }
    }

    /// Argumen tunggal: `{...}` | `\cmd` | karakter tunggal.
    fn parse_arg(&mut self) -> Result<MathNode, LatexError> {
        let t = match self.peek().cloned() {
            Some(t) => t,
            None => return Err(self.err("argumen hilang di akhir")),
        };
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
                Ok(MathNode::Symbol {
                    ch,
                    class: classify(ch),
                })
            }
            Tok::Close => Err(self.err("'}' tidak terduga sebagai argumen")),
            Tok::Sup | Tok::Sub => Err(self.err("'^'/'_' tidak terduga sebagai argumen")),
        }
    }

    /// Ambil nama environment dari argumen `{matrix}` dst.
    fn parse_env_name(&mut self) -> Result<String, LatexError> {
        let arg = self.parse_arg()?;
        let mut name = String::new();
        collect_chars(&arg, &mut name);
        if name.is_empty() {
            return Err(self.err("nama environment kosong"));
        }
        Ok(name)
    }

    /// Parse environment matriks sampai `\end{name}`.
    /// Cell dipisah `&`, baris dipisah `\\`.
    fn parse_matrix(&mut self, name: &str) -> Result<MathNode, LatexError> {
        let delim = match name {
            "matrix" | "array" | "smallmatrix" => MatrixDelim::None,
            "pmatrix" => MatrixDelim::Paren,
            "bmatrix" => MatrixDelim::Bracket,
            "Bmatrix" => MatrixDelim::Brace,
            "cases" => MatrixDelim::Cases,
            "vmatrix" | "Vmatrix" | "matrix*" => MatrixDelim::Bar,
            other => {
                return Err(self.err_cmd(
                    format!("environment \\begin{{{other}}} belum didukung"),
                    "begin",
                ));
            }
        };
        let mut rows: Vec<Vec<MathNode>> = vec![Vec::new()];
        let mut current_cell: Vec<MathNode> = Vec::new();
        macro_rules! close_cell {
            ($rows:expr, $cell:expr) => {{
                if !$cell.is_empty() {
                    $rows
                        .last_mut()
                        .unwrap()
                        .push(MathNode::Row(std::mem::take(&mut $cell)));
                }
            }};
        }
        loop {
            // parse satu "atom" cell berjalan
            match self.peek().cloned() {
                None => return Err(self.err("environment tidak ditutup \\end")),
                Some(Tok::Close) => return Err(self.err("environment tidak ditutup \\end")),
                Some(Tok::Command(c)) if c == "end" => {
                    close_cell!(rows, current_cell);
                    self.next();
                    let close_name = self.parse_env_name()?;
                    if close_name != name {
                        return Err(self.err_cmd(
                            format!("\\end{{{close_name}}} tidak cocok dengan \\begin{{{name}}}"),
                            "end",
                        ));
                    }
                    break;
                }
                Some(Tok::Command(c)) if c == "\\" => {
                    self.next();
                    close_cell!(rows, current_cell);
                    rows.push(Vec::new());
                }
                Some(Tok::Command(c)) if c == "&" => {
                    self.next();
                    close_cell!(rows, current_cell);
                }
                Some(Tok::Char('&')) => {
                    self.next();
                    close_cell!(rows, current_cell);
                }
                Some(Tok::Command(c)) => {
                    self.next();
                    current_cell.push(self.command_node(&c)?);
                }
                Some(Tok::Char(ch)) => {
                    self.next();
                    current_cell.push(MathNode::Symbol {
                        ch,
                        class: classify(ch),
                    });
                }
                Some(Tok::Open) => {
                    self.next();
                    let inner = self.parse_group()?;
                    current_cell.push(MathNode::Row(inner));
                }
                Some(Tok::Sup | Tok::Sub) => {
                    let is_sup = matches!(self.peek(), Some(Tok::Sup));
                    self.next();
                    let arg = self.parse_arg()?;
                    let base = match current_cell.pop() {
                        Some(b) => b,
                        None => return Err(self.err("'^' atau '_' tanpa node dasar")),
                    };
                    current_cell.push(attach(&base, arg, is_sup, &mut self.warnings));
                }
            }
        }
        // buang cell trailing kosong
        rows.retain(|r| !r.is_empty());
        if rows.is_empty() {
            return Err(self.err_cmd("environment matriks kosong", "begin"));
        }
        Ok(MathNode::Matrix { rows, delim })
    }

    fn command_node(&mut self, cmd: &str) -> Result<MathNode, LatexError> {
        match cmd {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let num = self.parse_arg()?;
                let den = self.parse_arg()?;
                Ok(MathNode::Frac {
                    num: Box::new(num),
                    den: Box::new(den),
                })
            }
            "binom" | "dbinom" | "tbinom" => {
                let top = self.parse_arg()?;
                let bottom = self.parse_arg()?;
                Ok(MathNode::Binom {
                    top: Box::new(top),
                    bottom: Box::new(bottom),
                })
            }
            "choose" => {
                let top = self.parse_arg()?;
                let bottom = self.parse_arg()?;
                Ok(MathNode::Binom {
                    top: Box::new(top),
                    bottom: Box::new(bottom),
                })
            }
            "sqrt" => {
                // \sqrt[n]{body} — index opsional dalam [...]
                let index = if matches!(self.peek(), Some(Tok::Char('['))) {
                    self.next();
                    let mut idx_chars = Vec::new();
                    while let Some(Tok::Char(c)) = self.peek().cloned() {
                        if c == ']' {
                            break;
                        }
                        idx_chars.push(MathNode::Symbol {
                            ch: c,
                            class: classify(c),
                        });
                        self.next();
                    }
                    if self.peek().is_none() {
                        return Err(self.err("']' tidak ditemukan untuk \\sqrt["));
                    }
                    self.next(); // consume ']'
                    Some(MathNode::Row(idx_chars))
                } else {
                    None
                };
                let body = self.parse_arg()?;
                match index {
                    Some(idx) => Ok(MathNode::Root {
                        body: Box::new(body),
                        index: Box::new(idx),
                    }),
                    None => Ok(MathNode::Sqrt {
                        body: Box::new(body),
                    }),
                }
            }
            "hat" => self.accent_arg('^'),
            "bar" | "overline" => self.accent_arg('\u{0304}'),
            "dot" => self.accent_arg('\u{0307}'),
            "ddot" => self.accent_arg('\u{0308}'),
            "tilde" | "widetilde" => self.accent_arg('~'),
            "vec" => self.accent_arg('\u{20D7}'),
            "widehat" => self.accent_arg('^'),
            "underline" => self.accent_arg('_'),
            "text" | "mathrm" | "mathbf" | "mathit" | "operatorname" => {
                let arg = self.parse_arg()?;
                Ok(mark_text(arg))
            }
            "mathbb" => {
                let arg = self.parse_arg()?;
                Ok(map_blackboard(arg))
            }
            "begin" => {
                let name = self.parse_env_name()?;
                self.parse_matrix(&name)
            }
            "end" => Err(self.err_cmd("\\end tanpa \\begin", "end")),
            "left" | "right" => {
                // delimiter: ambil token berikutnya sebagai simbol, atau
                // \right. (delimiter kosong) -> spasi nol
                match self.peek().cloned() {
                    Some(Tok::Char(c)) => {
                        self.next();
                        Ok(MathNode::Symbol {
                            ch: c,
                            class: classify_delim(c),
                        })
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
            "{" => Ok(MathNode::Symbol {
                ch: '{',
                class: SymbolClass::Open,
            }),
            "}" => Ok(MathNode::Symbol {
                ch: '}',
                class: SymbolClass::Close,
            }),
            other => match symbol_map(other) {
                Some(ch) => Ok(MathNode::Symbol {
                    ch,
                    class: classify(ch),
                }),
                None => Err(self.err_cmd(format!("perintah \\{other} belum didukung"), other)),
            },
        }
    }

    /// Accent: `mark` di atas argumen.
    fn accent_arg(&mut self, mark: char) -> Result<MathNode, LatexError> {
        let base = self.parse_arg()?;
        Ok(MathNode::Over {
            base: Box::new(base),
            mark,
        })
    }
}

/// Kumpulkan semua char dari node (untuk nama environment).
fn collect_chars(node: &MathNode, out: &mut String) {
    match node {
        MathNode::Symbol { ch, .. } => out.push(*ch),
        MathNode::Row(items) => {
            for i in items {
                collect_chars(i, out);
            }
        }
        _ => {}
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

/// Pasang arg ke base sebagai Sup/Sub/SubSup. Double-superscript /
/// double-subscript menghasilkan warning (gaya KaTeX) lalu menimpa.
fn attach(base: &MathNode, arg: MathNode, is_sup: bool, warnings: &mut Vec<String>) -> MathNode {
    let arg = Box::new(arg);
    match base {
        MathNode::Sub { base, sub } => {
            if is_sup {
                MathNode::SubSup {
                    base: base.clone(),
                    sub: sub.clone(),
                    sup: arg,
                }
            } else {
                warnings.push("Double subscript: subscript baru menimpa yang lama".into());
                MathNode::Sub {
                    base: base.clone(),
                    sub: arg,
                }
            }
        }
        MathNode::Sup { base, sup } => {
            if !is_sup {
                MathNode::SubSup {
                    base: base.clone(),
                    sub: arg,
                    sup: sup.clone(),
                }
            } else {
                warnings.push("Double superscript: superscript baru menimpa yang lama".into());
                MathNode::Sup {
                    base: base.clone(),
                    sup: arg,
                }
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
        MathNode::Symbol { ch, .. } => MathNode::Symbol {
            ch,
            class: SymbolClass::Other,
        },
        MathNode::Row(items) => MathNode::Row(items.into_iter().map(mark_text).collect()),
        other => other,
    }
}

/// `\mathbb{R}` -> huruf double-struck Unicode (subset umum).
fn map_blackboard(node: MathNode) -> MathNode {
    fn map_char(ch: char) -> Option<char> {
        Some(match ch {
            'R' => 'ℝ',
            'N' => 'ℕ',
            'Z' => 'ℤ',
            'Q' => 'ℚ',
            'C' => 'ℂ',
            'P' => 'ℙ',
            'E' => '𝔼',
            _ => return None,
        })
    }
    match node {
        MathNode::Symbol { ch, class } => match map_char(ch) {
            Some(m) => MathNode::Symbol {
                ch: m,
                class: SymbolClass::Letter,
            },
            None => MathNode::Symbol { ch, class },
        },
        MathNode::Row(items) => MathNode::Row(items.into_iter().map(map_blackboard).collect()),
        other => other,
    }
}

/// Tabel simbol LaTeX -> Unicode (150+ entri).
fn symbol_map(cmd: &str) -> Option<char> {
    let ch = match cmd {
        // --- greek lowercase ---
        "alpha" => 'α',
        "beta" => 'β',
        "gamma" => 'γ',
        "delta" => 'δ',
        "epsilon" | "varepsilon" => 'ε',
        "zeta" => 'ζ',
        "eta" => 'η',
        "theta" => 'θ',
        "vartheta" => 'ϑ',
        "iota" => 'ι',
        "kappa" => 'κ',
        "lambda" => 'λ',
        "mu" => 'μ',
        "nu" => 'ν',
        "xi" => 'ξ',
        "omicron" => 'ο',
        "pi" => 'π',
        "varpi" => 'ϖ',
        "rho" => 'ρ',
        "varrho" => 'ϱ',
        "sigma" => 'σ',
        "varsigma" => 'ς',
        "tau" => 'τ',
        "upsilon" => 'υ',
        "phi" => 'φ',
        "varphi" => 'ϕ',
        "chi" => 'χ',
        "psi" => 'ψ',
        "omega" => 'ω',
        // --- greek uppercase ---
        "Gamma" => 'Γ',
        "Delta" => 'Δ',
        "Theta" => 'Θ',
        "Lambda" => 'Λ',
        "Xi" => 'Ξ',
        "Pi" => 'Π',
        "Sigma" => 'Σ',
        "Upsilon" => 'Υ',
        "Phi" => 'Φ',
        "Psi" => 'Ψ',
        "Omega" => 'Ω',
        // --- operator biner ---
        "pm" => '±',
        "mp" => '∓',
        "times" => '×',
        "cdot" => '·',
        "div" => '÷',
        "star" => '⋆',
        "ast" => '∗',
        "oplus" => '⊕',
        "ominus" => '⊖',
        "otimes" => '⊗',
        "odot" => '⊙',
        "cup" => '∪',
        "cap" => '∩',
        "bigcup" => '⋃',
        "bigcap" => '⋂',
        "sqcup" => '⊔',
        "sqcap" => '⊓',
        "uplus" => '⊎',
        "wedge" => '∧',
        "vee" => '∨',
        "dagger" => '†',
        "ddagger" => '‡',
        "bullet" => '•',
        "diamond" => '◇',
        "bigcirc" => '○',
        // --- relasi ---
        "le" | "leq" => '≤',
        "ge" | "geq" => '≥',
        "ne" | "neq" => '≠',
        "approx" => '≈',
        "equiv" => '≡',
        "sim" => '∼',
        "simeq" => '≃',
        "cong" => '≅',
        "propto" => '∝',
        "prec" => '≺',
        "succ" => '≻',
        "preceq" => '≼',
        "succeq" => '≽',
        "subset" => '⊂',
        "supset" => '⊃',
        "subseteq" => '⊆',
        "supseteq" => '⊇',
        "in" => '∈',
        "notin" => '∉',
        "ni" => '∋',
        "ll" => '≪',
        "gg" => '≫',
        "models" => '⊨',
        "vdash" => '⊢',
        "dashv" => '⊣',
        "parallel" => '∥',
        "perp" => '⊥',
        "mid" => '∣',
        "nmid" => '∤',
        "nleq" => '≰',
        "ngeq" => '≱',
        // --- big ops & integrals ---
        "infty" => '∞',
        "sum" => '∑',
        "prod" => '∏',
        "coprod" => '∐',
        "int" => '∫',
        "iint" => '∬',
        "iiint" => '∭',
        "oint" => '∮',
        "bigoplus" => '⨁',
        "bigotimes" => '⨂',
        // --- geometri & lainnya ---
        "partial" => '∂',
        "nabla" => '∇',
        "angle" => '∠',
        "triangle" => '△',
        "surd" => '√',
        "circ" => '∘',
        "degree" | "deg" => '°',
        "prime" => '′',
        // --- panah ---
        "rightarrow" | "to" => '→',
        "leftarrow" | "gets" => '←',
        "leftrightarrow" => '↔',
        "Rightarrow" | "implies" => '⇒',
        "Leftarrow" => '⇐',
        "Leftrightarrow" | "iff" => '⇔',
        "longrightarrow" => '⟶',
        "mapsto" => '↦',
        "uparrow" => '↑',
        "downarrow" => '↓',
        "updownarrow" => '↕',
        "nearrow" => '↗',
        "searrow" => '↘',
        "swarrow" => '↙',
        "nwarrow" => '↖',
        "hookrightarrow" => '↪',
        "hookleftarrow" => '↩',
        "rightleftharpoons" => '⇌',
        // --- logika ---
        "forall" => '∀',
        "exists" => '∃',
        "nexists" => '∄',
        "neg" | "lnot" => '¬',
        "land" => '∧',
        "lor" => '∨',
        "therefore" => '∴',
        "because" => '∵',
        // --- himpunan & huruf khusus ---
        "emptyset" | "varnothing" => '∅',
        "hbar" => 'ℏ',
        "ell" => 'ℓ',
        "wp" => '℘',
        "Re" => 'ℜ',
        "Im" => 'ℑ',
        "aleph" => 'ℵ',
        // --- dots ---
        "ldots" | "dots" | "dotsc" | "dotsb" => '…',
        "cdots" => '⋯',
        "vdots" => '⋮',
        "ddots" => '⋱',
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
        assert_eq!(
            items[0],
            MathNode::Symbol {
                ch: '1',
                class: Digit
            }
        );
        assert_eq!(
            items[1],
            MathNode::Symbol {
                ch: '+',
                class: Operator
            }
        );
        assert_eq!(
            items[2],
            MathNode::Symbol {
                ch: '2',
                class: Digit
            }
        );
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
                assert_eq!(
                    items[2],
                    MathNode::Symbol {
                        ch: 'π',
                        class: Letter
                    }
                );
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn root_with_index() {
        let n = parse(r"\sqrt[3]{x}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Root { body, index } => {
                    assert!(
                        matches!(**body, MathNode::Row(ref r) if matches!(r[0], MathNode::Symbol { ch: 'x', .. }))
                    );
                    match &**index {
                        MathNode::Row(r) => {
                            assert!(matches!(r[0], MathNode::Symbol { ch: '3', .. }))
                        }
                        other => panic!("index harus Row, dapat {other:?}"),
                    }
                }
                other => panic!("harus Root, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn left_right_delims() {
        let n = parse(r"\left( x \right)").unwrap();
        match n {
            MathNode::Row(items) => {
                assert_eq!(items.len(), 3);
                assert_eq!(
                    items[0],
                    MathNode::Symbol {
                        ch: '(',
                        class: Open
                    }
                );
                assert_eq!(
                    items[2],
                    MathNode::Symbol {
                        ch: ')',
                        class: Close
                    }
                );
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

    // ------------------------------------------------------------------
    // Matrix environment
    // ------------------------------------------------------------------

    fn matrix_of(src: &str) -> (Vec<Vec<MathNode>>, MatrixDelim) {
        let n = parse(src).unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Matrix { rows, delim } => (rows.clone(), *delim),
                other => panic!("harus Matrix, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn matrix_2x2_plain() {
        let (rows, delim) = matrix_of(r"\begin{matrix} a & b \\ c & d \end{matrix}");
        assert_eq!(delim, MatrixDelim::None);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].len(), 2, "2 cell per baris");
        assert_eq!(rows[1].len(), 2);
        // cell pertama = Row berisi Symbol a
        match &rows[0][0] {
            MathNode::Row(inner) => assert!(matches!(inner[0], MathNode::Symbol { ch: 'a', .. })),
            other => panic!("cell harus Row, dapat {other:?}"),
        }
    }

    #[test]
    fn pmatrix_delim() {
        let (rows, delim) = matrix_of(r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}");
        assert_eq!(delim, MatrixDelim::Paren);
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn bmatrix_and_cases() {
        let (_, d1) = matrix_of(r"\begin{bmatrix} x \end{bmatrix}");
        let (_, d2) = matrix_of(r"\begin{cases} x \\ y \end{cases}");
        let (_, d3) = matrix_of(r"\begin{vmatrix} a \\ b \end{vmatrix}");
        assert_eq!(d1, MatrixDelim::Bracket);
        assert_eq!(d2, MatrixDelim::Cases);
        assert_eq!(d3, MatrixDelim::Bar);
    }

    #[test]
    fn matrix_single_row_no_backslash() {
        let (rows, _) = matrix_of(r"\begin{matrix} 1 & 2 & 3 \end{matrix}");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].len(), 3, "3 cell");
    }

    #[test]
    fn matrix_with_frac_cells() {
        let (rows, _) = matrix_of(r"\begin{pmatrix} \frac{1}{2} & b \\ \sqrt{c} & d \end{pmatrix}");
        assert_eq!(rows.len(), 2);
        // cell = Row berisi node cell — frac di dalam Row
        match &rows[0][0] {
            MathNode::Row(inner) => assert!(matches!(inner[0], MathNode::Frac { .. })),
            other => panic!("cell harus Row, dapat {other:?}"),
        }
        match &rows[1][0] {
            MathNode::Row(inner) => assert!(matches!(inner[0], MathNode::Sqrt { .. })),
            other => panic!("cell harus Row, dapat {other:?}"),
        }
    }

    #[test]
    fn matrix_unmatched_end_errors() {
        let err = parse(r"\begin{matrix} a \end{pmatrix}").unwrap_err();
        assert!(err.message.contains("tidak cocok"), "err = {err}");
        let err2 = parse(r"\begin{matrix} a").unwrap_err();
        assert!(err2.message.contains("\\end"), "err2 = {err2}");
    }

    #[test]
    fn unknown_env_errors() {
        let err = parse(r"\begin{tabular} a \end{tabular}").unwrap_err();
        assert!(err.message.contains("belum didukung"), "err = {err}");
    }

    // ------------------------------------------------------------------
    // Accents & mathbb
    // ------------------------------------------------------------------

    #[test]
    fn accent_parse() {
        let n = parse(r"\hat{x}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Over { base, mark } => {
                    assert_eq!(*mark, '^');
                    assert!(
                        matches!(**base, MathNode::Row(ref r) if matches!(r[0], MathNode::Symbol { ch: 'x', .. }))
                    );
                }
                other => panic!("harus Over, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn accents_variants() {
        for (src, mark) in [
            (r"\bar{x}", '\u{0304}'),
            (r"\dot{x}", '\u{0307}'),
            (r"\ddot{x}", '\u{0308}'),
            (r"\tilde{x}", '~'),
        ] {
            let n = parse(src).unwrap();
            match n {
                MathNode::Row(items) => match &items[0] {
                    MathNode::Over { mark, .. } => assert_eq!(*mark, mark_marker(src)),
                    other => panic!("harus Over untuk {src}, dapat {other:?}"),
                },
                _ => panic!("harus Row"),
            }
        }
    }

    fn mark_marker(src: &str) -> char {
        match src {
            r"\bar{x}" => '\u{0304}',
            r"\dot{x}" => '\u{0307}',
            r"\ddot{x}" => '\u{0308}',
            _ => '~',
        }
    }

    #[test]
    fn mathbb_maps_letters() {
        let n = parse(r"\mathbb{R}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Row(inner) => assert_eq!(
                    inner[0],
                    MathNode::Symbol {
                        ch: 'ℝ',
                        class: Letter
                    }
                ),
                other => panic!("harus Row, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // Simbol baru
    // ------------------------------------------------------------------

    #[test]
    fn expanded_symbols_parse() {
        let cases: &[(&str, char)] = &[
            (r"\zeta", 'ζ'),
            (r"\eta", 'η'),
            (r"\iota", 'ι'),
            (r"\kappa", 'κ'),
            (r"\xi", 'ξ'),
            (r"\chi", 'χ'),
            (r"\psi", 'ψ'),
            (r"\upsilon", 'υ'),
            (r"\Xi", 'Ξ'),
            (r"\Pi", 'Π'),
            (r"\Upsilon", 'Υ'),
            (r"\oplus", '⊕'),
            (r"\otimes", '⊗'),
            (r"\cup", '∪'),
            (r"\cap", '∩'),
            (r"\subseteq", '⊆'),
            (r"\supseteq", '⊇'),
            (r"\in", '∈'),
            (r"\notin", '∉'),
            (r"\prec", '≺'),
            (r"\succ", '≻'),
            (r"\sim", '∼'),
            (r"\cong", '≅'),
            (r"\propto", '∝'),
            (r"\ll", '≪'),
            (r"\gg", '≫'),
            (r"\vdash", '⊢'),
            (r"\iint", '∬'),
            (r"\oint", '∮'),
            (r"\coprod", '∐'),
            (r"\Leftrightarrow", '⇔'),
            (r"\nearrow", '↗'),
            (r"\hookrightarrow", '↪'),
            (r"\forall", '∀'),
            (r"\exists", '∃'),
            (r"\neg", '¬'),
            (r"\therefore", '∴'),
            (r"\emptyset", '∅'),
            (r"\hbar", 'ℏ'),
            (r"\ell", 'ℓ'),
            (r"\Re", 'ℜ'),
            (r"\cdots", '⋯'),
            (r"\vdots", '⋮'),
            (r"\ddots", '⋱'),
            (r"\wedge", '∧'),
            (r"\vee", '∨'),
            (r"\star", '⋆'),
            (r"\dagger", '†'),
        ];
        for (src, want) in cases {
            let n = parse(src).expect(src);
            match n {
                MathNode::Row(items) => match &items[0] {
                    MathNode::Symbol { ch, .. } => assert_eq!(ch, want, "simbol {src}"),
                    other => panic!("{src} -> {other:?}"),
                },
                _ => panic!("harus Row"),
            }
        }
    }

    // ------------------------------------------------------------------
    // Error berposisi
    // ------------------------------------------------------------------

    #[test]
    fn error_unmatched_brace() {
        let err = parse("{1").unwrap_err();
        assert!(err.message.contains("belum ditutup"), "err = {err}");
        assert!(err.position.is_some());
    }

    #[test]
    fn error_unknown_command_has_position_and_command() {
        let src = "x + \\boguscmd";
        let err = parse(src).unwrap_err();
        assert_eq!(err.command.as_deref(), Some("boguscmd"));
        // posisi harus menunjuk area command (bukan 0)
        assert!(err.position.unwrap_or(0) >= 4, "pos = {:?}", err.position);
    }

    #[test]
    fn double_superscript_warns() {
        let (node, warnings) = parse_diagnostics("x^2^3").unwrap();
        assert!(matches!(node, MathNode::Row(_)));
        assert!(
            warnings.iter().any(|w| w.contains("superscript")),
            "warnings = {warnings:?}"
        );
    }

    #[test]
    fn diagnostics_clean_input_no_warnings() {
        let (_, warnings) = parse_diagnostics(r"\frac{a}{b} + \sqrt{c}").unwrap();
        assert!(warnings.is_empty());
    }
}
