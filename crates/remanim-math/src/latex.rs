//! Parser LaTeX (subset) -> [`MathNode`].
//!
//! KaTeX juga lewat sini: sintaks KaTeX adalah subset LaTeX, jadi satu
//! parser menutup kedua format (modul [`crate::katex`] membungkus
//! error-nya jadi gaya KaTeX dengan saran perintah).
//!
//! Subset yang didukung:
//! - grup `{...}`, subscript `_`, superscript `^`, prime `'` dan `\prime`
//! - `\frac \dfrac \tfrac \cfrac \sqrt \binom \choose \sqrt[n]{}`
//! - environment matriks: `\begin{matrix|pmatrix|bmatrix|Bmatrix|
//!   vmatrix|cases|array} ... \end{...}` dengan `&` dan `\\`
//! - environment align: `\begin{align|align*|aligned|equation|gather}`
//!   (baris `\\` dikumpulkan jadi [`MathNode::Stack`], `&` diabaikan)
//! - `\displaystyle` / `\textstyle` (per grup, sisanya group)
//! - `\overbrace{..}^{..}` / `\underbrace{..}_{..}`
//! - `\overline \underline \phantom \hphantom \not`
//! - `\operatorname \mathrm \mathbf \mathit \mathsf` (varian font)
//! - `\overset \underset \stackrel \substack`
//! - big-ops dengan limits: `\lim \sum \prod \max ...` (under/over saat
//!   display style, di samping saat inline)
//! - `\left( \right) \middle| \bigl \Bigl \biggr ...`
//! - accent: `\hat \bar \dot \ddot \tilde \vec`
//! - `\text \mathbb \mathcal \Bbb \boldsymbol`
//! - `\boxed{..}` (kotak keliling via [`MathNode::Enclose`])
//! - `\pmod{}` / `\bmod` (operator modulo)
//! - `\genfrac{ldelim}{rdelim}{rule}{style}{num}{den}` (KaTeX): delim
//!   kosong = tanpa delimiter, rule 0 = stack tanpa bar, style 0-3
//! - `\xrightarrow[below]{above}` / `\xleftarrow[below]{above}`
//!   (amsmath/KaTeX) — panah dengan script atas/bawah
//! - `\smash[tb]{..}` — argumen opsional ditoleransi, body dilewati
//!   apa adanya (pass-through)
//! - 330+ simbol (`\pi \sum \int \oplus \subseteq \Rightarrow
//!   \top \bot \oslash \boxplus \dashrightarrow ...`)

use crate::node::{classify, MathNode, MatrixDelim, SymbolClass};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Tok {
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
    "texttt",
    "textbackslash",
    "textasciitilde",
    "textasciicircum",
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
    // --- perintah baru v1.0.3 ---
    "displaystyle",
    "textstyle",
    "overbrace",
    "underbrace",
    "phantom",
    "hphantom",
    "overset",
    "underset",
    "stackrel",
    "substack",
    "not",
    "middle",
    "mathsf",
    "lim",
    "liminf",
    "limsup",
    "max",
    "min",
    "sup",
    "inf",
    "sin",
    "cos",
    "tan",
    "log",
    "ln",
    "exp",
    "gcd",
    "det",
    "big",
    "Big",
    "bigg",
    "Bigg",
    "bigl",
    "bigr",
    "Bigl",
    "Bigr",
    "biggl",
    "biggr",
    "Biggl",
    "Biggr",
    "bigm",
    "Bigm",
    "biggm",
    "Biggm",
    "langle",
    "rangle",
    "lfloor",
    "rfloor",
    "lceil",
    "rceil",
    "vert",
    "Vert",
    // --- perintah baru v1.0.4 ---
    "boxed",
    "mathcal",
    "Bbb",
    "boldsymbol",
    "bmod",
    "pmod",
    "lt",
    "gt",
    "dashrightarrow",
    "dashleftarrow",
    "longmapsto",
    "Longrightarrow",
    "Longleftarrow",
    "Longleftrightarrow",
    "Downarrow",
    "Uparrow",
    "Updownarrow",
    "upuparrows",
    "downdownarrows",
    "leftleftarrows",
    "rightrightarrows",
    "Rrightarrow",
    "Lleftarrow",
    "twoheadrightarrow",
    "twoheadleftarrow",
    "looparrowright",
    "looparrowleft",
    "rightarrowtail",
    "leftarrowtail",
    "rightsquigarrow",
    "leftrightsquigarrow",
    "circlearrowright",
    "circlearrowleft",
    "curvearrowright",
    "curvearrowleft",
    "rightharpoonup",
    "rightharpoondown",
    "leftharpoonup",
    "leftharpoondown",
    "upharpoonright",
    "restriction",
    "upharpoonleft",
    "downharpoonright",
    "downharpoonleft",
    "multimap",
    "nrightarrow",
    "nleftarrow",
    "nRightarrow",
    "nLeftarrow",
    "nLeftrightarrow",
    "nleftrightarrow",
    "asymp",
    "doteq",
    "coloneqq",
    "eqqcolon",
    "subsetneq",
    "supsetneq",
    "nsubseteq",
    "nsupseteq",
    "lneq",
    "gneq",
    "lneqq",
    "gneqq",
    "leqslant",
    "geqslant",
    "lll",
    "ggg",
    "lesssim",
    "gtrsim",
    "lnsim",
    "gnsim",
    "Bumpeq",
    "bumpeq",
    "risingdotseq",
    "fallingdotseq",
    "between",
    "pitchfork",
    "smile",
    "frown",
    "triangleq",
    "triangleleft",
    "triangleright",
    "blacktriangleleft",
    "blacktriangleright",
    "ncong",
    "napprox",
    "nsim",
    "nparallel",
    "nvdash",
    "nvDash",
    "vDash",
    "Vdash",
    "Vvdash",
    "eqsim",
    "approxeq",
    "precsim",
    "succsim",
    "curlyeqprec",
    "curlyeqsucc",
    "lessgtr",
    "gtrless",
    "oslash",
    "circledast",
    "circleddash",
    "boxplus",
    "boxminus",
    "boxtimes",
    "boxdot",
    "dotplus",
    "barwedge",
    "veebar",
    "curlywedge",
    "curlyvee",
    "divideontimes",
    "ltimes",
    "rtimes",
    "leftthreetimes",
    "rightthreetimes",
    "intercal",
    "top",
    "bot",
    "bigvee",
    "bigwedge",
    "bigodot",
    "biguplus",
    "bigsqcup",
    "iiiint",
    "beth",
    "gimel",
    "daleth",
    "mho",
    "Finv",
    "Game",
    "complement",
    "flat",
    "natural",
    "sharp",
    "clubsuit",
    "diamondsuit",
    "heartsuit",
    "spadesuit",
    "checkmark",
    "maltese",
    "circledR",
    "circledS",
    "bigstar",
    "blacktriangle",
    "blacksquare",
    "square",
    "Box",
    "lozenge",
    "blacklozenge",
    "bigtriangleup",
    "bigtriangledown",
    "vartriangle",
    "triangledown",
    "Angle",
    "measuredangle",
    "sphericalangle",
    "diagup",
    "diagdown",
    // --- perintah struktural baru v1.0.5 ---
    "genfrac",
    "xrightarrow",
    "xleftarrow",
    "smash",
];

/// Daftar environment yang dikenali [`Parser::parse_env`] (untuk saran
/// nama environment di lapisan KaTeX).
pub const KNOWN_ENVIRONMENTS: &[&str] = &[
    "matrix",
    "array",
    "smallmatrix",
    "matrix*",
    "pmatrix",
    "bmatrix",
    "Bmatrix",
    "vmatrix",
    "Vmatrix",
    "cases",
    "align",
    "align*",
    "aligned",
    "equation",
    "equation*",
    "gather",
    "gather*",
    "multline",
    "multline*",
    "split",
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

/// Tokenize + posisi karakter tiap token (dipakai juga oleh lapisan
/// KaTeX untuk scan mode/delimiter).
pub(crate) fn tokenize(src: &str) -> Result<(Vec<Tok>, Vec<usize>), LatexError> {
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
                Tok::Command(cmd) if cmd == "displaystyle" || cmd == "textstyle" => {
                    self.next();
                    // \displaystyle berlaku untuk SISA grup ini
                    let inner = self.parse_sequence()?;
                    out.push(style_node(&cmd, inner));
                }
                Tok::Command(cmd) => {
                    self.next();
                    out.push(self.command_node(&cmd)?);
                }
                Tok::Char('\'') => {
                    self.next();
                    let base = match out.pop() {
                        Some(b) => b,
                        None => return Err(self.err("' tanpa node dasar")),
                    };
                    out.push(attach_prime(base));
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
                Tok::Command(cmd) if cmd == "displaystyle" || cmd == "textstyle" => {
                    self.next();
                    // \displaystyle berlaku untuk SISA grup ini, lalu
                    // loop lanjut -> '}' dikonsumsi oleh parse_group
                    let inner = self.parse_sequence()?;
                    out.push(style_node(&cmd, inner));
                }
                Tok::Command(cmd) => {
                    self.next();
                    out.push(self.command_node(&cmd)?);
                }
                Tok::Char('\'') => {
                    self.next();
                    let base = match out.pop() {
                        Some(b) => b,
                        None => return Err(self.err("' tanpa node dasar")),
                    };
                    out.push(attach_prime(base));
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

    /// Isi argumen opsional `[...]` — diparse PENUH dengan grammar math
    /// (sub-parser pada slice token, jadi posisi error tetap absolut).
    /// Mengembalikan `None` bila token berikutnya bukan `[`. Dipakai
    /// `\xrightarrow[below]{..}` dan `\smash[tb]{..}` (v1.0.5).
    fn parse_bracket_arg(&mut self, cmd: &str) -> Result<Option<MathNode>, LatexError> {
        if !matches!(self.peek(), Some(Tok::Char('['))) {
            return Ok(None);
        }
        self.next(); // konsumsi '['
        // cari ']' penutup di level brace-depth 0 (perilaku sama dengan
        // pemindaian argumen opsional LaTeX)
        let mut depth = 0usize;
        let mut close_off = None;
        for (off, t) in self.tokens[self.pos..].iter().enumerate() {
            match t {
                Tok::Open => depth += 1,
                Tok::Close => depth = depth.saturating_sub(1),
                Tok::Char(']') if depth == 0 => {
                    close_off = Some(off);
                    break;
                }
                _ => {}
            }
        }
        let off = match close_off {
            Some(o) => o,
            None => return Err(self.err(format!("']' tidak ditemukan untuk \\{cmd}["))),
        };
        let mut sub = Parser {
            tokens: self.tokens[self.pos..self.pos + off].to_vec(),
            positions: self.positions[self.pos..self.pos + off].to_vec(),
            pos: 0,
            warnings: std::mem::take(&mut self.warnings),
        };
        let items = sub.parse_sequence()?;
        if sub.pos < sub.tokens.len() {
            // sisa token = '}' liar sebelum ']' — sama seperti top-level
            return Err(LatexError {
                message: "tanda '}' tidak dipasangkan".into(),
                position: Some(sub.positions.get(sub.pos).copied().unwrap_or(0)),
                command: None,
            });
        }
        self.warnings.append(&mut sub.warnings);
        self.pos += off + 1; // +1 = konsumsi ']'
        Ok(Some(MathNode::Row(items)))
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

    /// Parse satu cell environment (berhenti — tanpa mengonsumsi — di
    /// `&`, `\\`, `\end`, `}` atau akhir input).
    fn parse_cell(&mut self) -> Result<Vec<MathNode>, LatexError> {
        let mut cell: Vec<MathNode> = Vec::new();
        loop {
            match self.peek().cloned() {
                None => break,
                Some(Tok::Close) => break,
                Some(Tok::Command(ref c)) if c == "end" || c == "\\" || c == "&" => break,
                Some(Tok::Char('&')) => break,
                Some(Tok::Command(c)) if c == "displaystyle" || c == "textstyle" => {
                    self.next();
                    // \displaystyle berlaku untuk sisa cell ini
                    let inner = self.parse_cell()?;
                    cell.push(style_node(&c, inner));
                    break;
                }
                Some(Tok::Command(c)) => {
                    self.next();
                    cell.push(self.command_node(&c)?);
                }
                Some(Tok::Char('\'')) => {
                    self.next();
                    let base = match cell.pop() {
                        Some(b) => b,
                        None => return Err(self.err("' tanpa node dasar")),
                    };
                    cell.push(attach_prime(base));
                }
                Some(Tok::Char(ch)) => {
                    self.next();
                    cell.push(MathNode::Symbol {
                        ch,
                        class: classify(ch),
                    });
                }
                Some(Tok::Open) => {
                    self.next();
                    let inner = self.parse_group()?;
                    cell.push(MathNode::Row(inner));
                }
                Some(Tok::Sup | Tok::Sub) => {
                    let is_sup = matches!(self.peek(), Some(Tok::Sup));
                    self.next();
                    let arg = self.parse_arg()?;
                    let base = match cell.pop() {
                        Some(b) => b,
                        None => return Err(self.err("'^' atau '_' tanpa node dasar")),
                    };
                    cell.push(attach(&base, arg, is_sup, &mut self.warnings));
                }
            }
        }
        Ok(cell)
    }

    /// Parse environment (matriks ATAU align-family) sampai `\end{name}`.
    /// Cell dipisah `&`, baris dipisah `\\`. Environment align/aligned/
    /// equation/gather menghasilkan [`MathNode::Stack`] — `&` diabaikan
    /// posisinya (cell di-flatten per baris) tapi tidak error.
    fn parse_env(&mut self, name: &str) -> Result<MathNode, LatexError> {
        // Some(delim) = matriks, None = align-family (Stack)
        let delim = match name {
            "matrix" | "array" | "smallmatrix" => Some(MatrixDelim::None),
            "pmatrix" => Some(MatrixDelim::Paren),
            "bmatrix" => Some(MatrixDelim::Bracket),
            "Bmatrix" => Some(MatrixDelim::Brace),
            "cases" => Some(MatrixDelim::Cases),
            "vmatrix" | "Vmatrix" | "matrix*" => Some(MatrixDelim::Bar),
            "align" | "align*" | "aligned" | "equation" | "equation*" | "gather"
            | "gather*" | "multline" | "multline*" | "split" => None,
            other => {
                // command = nama environment (dipakai lapisan KaTeX untuk
                // saran "mungkin maksudmu: matrix?")
                return Err(self.err_cmd(
                    format!("environment \\begin{{{other}}} belum didukung"),
                    other,
                ));
            }
        };
        let mut rows: Vec<Vec<MathNode>> = vec![Vec::new()];
        loop {
            match self.peek().cloned() {
                None | Some(Tok::Close) => {
                    return Err(self.err("environment tidak ditutup \\end"));
                }
                Some(Tok::Command(c)) if c == "end" => {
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
                    rows.push(Vec::new());
                }
                Some(Tok::Command(c)) if c == "&" => {
                    self.next();
                }
                Some(Tok::Char('&')) => {
                    self.next();
                }
                _ => {
                    let cell = self.parse_cell()?;
                    if !cell.is_empty() {
                        rows.last_mut().unwrap().push(MathNode::Row(cell));
                    }
                }
            }
        }
        // buang cell/baris trailing kosong
        rows.retain(|r| !r.is_empty());
        if rows.is_empty() {
            return Err(self.err_cmd("environment matriks kosong", "begin"));
        }
        match delim {
            Some(d) => Ok(MathNode::Matrix { rows, delim: d }),
            None => Ok(MathNode::Stack {
                // align-family: cell di-flatten jadi satu Row per baris
                // (posisi `&` diabaikan)
                rows: rows
                    .into_iter()
                    .map(|cells| {
                        let mut items = Vec::new();
                        for c in cells {
                            match c {
                                MathNode::Row(inner) => items.extend(inner),
                                other => items.push(other),
                            }
                        }
                        MathNode::Row(items)
                    })
                    .collect(),
            }),
        }
    }

    /// Kumpulkan baris dipisah `\\` sampai '}' — untuk `\substack{..}`.
    /// `&` diabaikan (tidak error).
    fn parse_rows_until_close(&mut self) -> Result<Vec<Vec<MathNode>>, LatexError> {
        let mut rows: Vec<Vec<MathNode>> = vec![Vec::new()];
        loop {
            match self.peek().cloned() {
                None => return Err(self.err("group '{' belum ditutup untuk \\substack")),
                Some(Tok::Close) => {
                    self.next();
                    break;
                }
                Some(Tok::Command(c)) if c == "\\" => {
                    self.next();
                    rows.push(Vec::new());
                }
                Some(Tok::Command(c)) if c == "end" => {
                    // \end di dalam substack: serahkan ke konteks luar
                    break;
                }
                Some(Tok::Command(c)) if c == "&" => {
                    self.next();
                }
                Some(Tok::Char('&')) => {
                    self.next();
                }
                _ => {
                    let cell = self.parse_cell()?;
                    if !cell.is_empty() {
                        rows.last_mut().unwrap().push(MathNode::Row(cell));
                    }
                }
            }
        }
        Ok(rows)
    }

    fn command_node(&mut self, cmd: &str) -> Result<MathNode, LatexError> {
        match cmd {
            "frac" | "cfrac" => {
                let num = self.parse_arg()?;
                let den = self.parse_arg()?;
                Ok(MathNode::Frac {
                    num: Box::new(num),
                    den: Box::new(den),
                })
            }
            "dfrac" => {
                // display-style frac: ukuran penuh di konteks apa pun
                let num = self.parse_arg()?;
                let den = self.parse_arg()?;
                Ok(MathNode::Style {
                    body: Box::new(MathNode::Frac {
                        num: Box::new(num),
                        den: Box::new(den),
                    }),
                    display: true,
                })
            }
            "tfrac" => {
                // text-style frac: num/den dikecilkan (scriptstyle)
                let num = self.parse_arg()?;
                let den = self.parse_arg()?;
                Ok(MathNode::Style {
                    body: Box::new(MathNode::Frac {
                        num: Box::new(num),
                        den: Box::new(den),
                    }),
                    display: false,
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
            "bar" => self.accent_arg('\u{0304}'),
            "dot" => self.accent_arg('\u{0307}'),
            "ddot" => self.accent_arg('\u{0308}'),
            "tilde" | "widetilde" => self.accent_arg('~'),
            "vec" => self.accent_arg('\u{20D7}'),
            "widehat" => self.accent_arg('^'),
            "overline" => {
                let base = self.parse_arg()?;
                Ok(MathNode::OverUnder {
                    base: Box::new(base),
                    over: true,
                })
            }
            "underline" => {
                let base = self.parse_arg()?;
                Ok(MathNode::OverUnder {
                    base: Box::new(base),
                    over: false,
                })
            }
            "text" => {
                let arg = self.parse_arg()?;
                Ok(mark_text(arg))
            }
            "mathrm" | "operatorname" => {
                let arg = self.parse_arg()?;
                Ok(font_node(arg, crate::node::MathVariant::Normal))
            }
            "mathbf" => {
                let arg = self.parse_arg()?;
                Ok(font_node(arg, crate::node::MathVariant::Bold))
            }
            "mathit" => {
                let arg = self.parse_arg()?;
                Ok(font_node(arg, crate::node::MathVariant::Italic))
            }
            "mathsf" => {
                let arg = self.parse_arg()?;
                Ok(font_node(arg, crate::node::MathVariant::Sans))
            }
            "texttt" => {
                // monospace belum punya varian font sendiri — fallback upright
                // (kontrak bridge::escape_latex tetap valid)
                let arg = self.parse_arg()?;
                Ok(font_node(arg, crate::node::MathVariant::Normal))
            }
            "mathbb" => {
                let arg = self.parse_arg()?;
                Ok(map_blackboard(arg))
            }
            "Bbb" => {
                // alias klasik \Bbb == \mathbb
                let arg = self.parse_arg()?;
                Ok(map_blackboard(arg))
            }
            "mathcal" => {
                // calligraphic: pemetaan huruf ke blok Mathematical Script
                let arg = self.parse_arg()?;
                Ok(map_script(arg))
            }
            "boldsymbol" => {
                let arg = self.parse_arg()?;
                Ok(font_node(arg, crate::node::MathVariant::Bold))
            }
            "boxed" => {
                // kotak keliling — pakai node Enclose(Box) yang sudah ada
                // (sama seperti \menclose notation="box" MathML)
                let body = self.parse_arg()?;
                Ok(MathNode::Enclose {
                    body: Box::new(body),
                    kind: crate::node::EncloseKind::Box,
                })
            }
            "bmod" => {
                // operator modulo biner tanpa tanda kurung: "a mod b"
                Ok(word_row("mod"))
            }
            "pmod" => {
                // "(mod n)" — modulo berkurung
                let arg = self.parse_arg()?;
                Ok(MathNode::Row(vec![
                    MathNode::Symbol {
                        ch: '(',
                        class: SymbolClass::Open,
                    },
                    MathNode::Space(0.17),
                    word_row("mod"),
                    MathNode::Space(0.17),
                    arg,
                    MathNode::Symbol {
                        ch: ')',
                        class: SymbolClass::Close,
                    },
                ]))
            }
            "begin" => {
                let name = self.parse_env_name()?;
                self.parse_env(&name)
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
                    Some(Tok::Open) => {
                        self.next();
                        Ok(MathNode::Symbol {
                            ch: '{',
                            class: SymbolClass::Open,
                        })
                    }
                    Some(Tok::Close) => {
                        self.next();
                        Ok(MathNode::Symbol {
                            ch: '}',
                            class: SymbolClass::Close,
                        })
                    }
                    Some(Tok::Command(d)) if d == "." => {
                        self.next();
                        Ok(MathNode::Space(0.0))
                    }
                    _ => Ok(MathNode::Space(0.0)),
                }
            }
            "middle" => {
                // \middle| — delimiter tengah untuk \left..\right cases
                match self.peek().cloned() {
                    Some(Tok::Char(c)) => {
                        self.next();
                        Ok(MathNode::Symbol {
                            ch: c,
                            class: classify_delim(c),
                        })
                    }
                    Some(Tok::Open) => {
                        self.next();
                        Ok(MathNode::Symbol {
                            ch: '{',
                            class: SymbolClass::Open,
                        })
                    }
                    Some(Tok::Close) => {
                        self.next();
                        Ok(MathNode::Symbol {
                            ch: '}',
                            class: SymbolClass::Close,
                        })
                    }
                    Some(Tok::Command(d)) if d == "." => {
                        self.next();
                        Ok(MathNode::Space(0.0))
                    }
                    Some(Tok::Command(d)) => {
                        self.next();
                        match symbol_map(&d) {
                            Some(ch) => Ok(MathNode::Symbol {
                                ch,
                                class: classify_delim(ch),
                            }),
                            None => Ok(MathNode::Space(0.0)),
                        }
                    }
                    _ => Ok(MathNode::Space(0.0)),
                }
            }
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl"
            | "biggr" | "Biggl" | "Biggr" | "bigm" | "Bigm" | "biggm" | "Biggm" => {
                // ukuran delimiter besar: ambil delimiter berikutnya.
                // Ukuran (big/Big/...) diabaikan — simbol tetap satu glyph.
                match self.peek().cloned() {
                    Some(Tok::Char(c)) => {
                        self.next();
                        Ok(MathNode::Symbol {
                            ch: c,
                            class: classify_delim(c),
                        })
                    }
                    Some(Tok::Open) => {
                        self.next();
                        Ok(MathNode::Symbol {
                            ch: '{',
                            class: SymbolClass::Open,
                        })
                    }
                    Some(Tok::Close) => {
                        self.next();
                        Ok(MathNode::Symbol {
                            ch: '}',
                            class: SymbolClass::Close,
                        })
                    }
                    Some(Tok::Command(d)) if d == "." => {
                        self.next();
                        Ok(MathNode::Space(0.0))
                    }
                    Some(Tok::Command(d)) => {
                        self.next();
                        match symbol_map(&d) {
                            Some(ch) => Ok(MathNode::Symbol {
                                ch,
                                class: classify_delim(ch),
                            }),
                            None => Ok(MathNode::Space(0.0)),
                        }
                    }
                    _ => Ok(MathNode::Space(0.0)),
                }
            }
            "overbrace" => {
                let body = self.parse_arg()?;
                let label = if matches!(self.peek(), Some(Tok::Sup)) {
                    self.next();
                    Some(Box::new(self.parse_arg()?))
                } else {
                    None
                };
                Ok(MathNode::Brace {
                    body: Box::new(body),
                    label,
                    over: true,
                })
            }
            "underbrace" => {
                let body = self.parse_arg()?;
                let label = if matches!(self.peek(), Some(Tok::Sub)) {
                    self.next();
                    Some(Box::new(self.parse_arg()?))
                } else {
                    None
                };
                Ok(MathNode::Brace {
                    body: Box::new(body),
                    label,
                    over: false,
                })
            }
            "phantom" => {
                let body = self.parse_arg()?;
                Ok(MathNode::Phantom {
                    body: Box::new(body),
                    horizontal: false,
                })
            }
            "hphantom" => {
                let body = self.parse_arg()?;
                Ok(MathNode::Phantom {
                    body: Box::new(body),
                    horizontal: true,
                })
            }
            "overset" | "stackrel" => {
                let over = self.parse_arg()?;
                let base = self.parse_arg()?;
                Ok(MathNode::Style {
                    body: Box::new(MathNode::Limits {
                        base: Box::new(base),
                        sub: None,
                        sup: Some(Box::new(over)),
                    }),
                    display: true,
                })
            }
            "underset" => {
                let under = self.parse_arg()?;
                let base = self.parse_arg()?;
                Ok(MathNode::Style {
                    body: Box::new(MathNode::Limits {
                        base: Box::new(base),
                        sub: Some(Box::new(under)),
                        sup: None,
                    }),
                    display: true,
                })
            }
            // --- perintah struktural v1.0.5 ---
            "genfrac" => {
                // \genfrac{ldelim}{rdelim}{rulethickness}{style}{num}{den}
                // (KaTeX, 6 argumen). Pemetaan:
                // - delim kosong -> tanpa delimiter; 1 karakter -> Symbol
                //   di Row pembungkus (tinggi delim tidak mengikuti frac —
                //   penyederhanaan, karena tidak ada node delimiter
                //   tinggi-variabel di luar Matrix);
                // - rule thickness bernilai 0 ("0pt", "0", "0.0em", ...)
                //   -> Stack dua baris TANPA bar (padanan {num \atop den});
                //   selain itu Frac dengan bar standar (tebal argumen
                //   diabaikan — Frac selalu menggambar bar tetap);
                // - style: 0 = \displaystyle, 1-3 = \textstyle (Style);
                //   kosong/tak dikenal = warisi konteks.
                let ldelim = arg_text(&self.parse_arg()?);
                let rdelim = arg_text(&self.parse_arg()?);
                let rule = arg_text(&self.parse_arg()?);
                let style = arg_text(&self.parse_arg()?);
                let num = self.parse_arg()?;
                let den = self.parse_arg()?;
                let ldel = self.genfrac_delim(&ldelim, "kiri")?;
                let rdel = self.genfrac_delim(&rdelim, "kanan")?;
                let inner = if matches!(parse_size_value(&rule), Some(v) if v == 0.0) {
                    // num/den dipakai langsung sebagai baris stack — argumen
                    // grup sudah berupa Row (Stack[Row[num], Row[den]])
                    MathNode::Stack { rows: vec![num, den] }
                } else {
                    MathNode::Frac {
                        num: Box::new(num),
                        den: Box::new(den),
                    }
                };
                let styled = match genfrac_style(&style) {
                    Some(display) => MathNode::Style {
                        body: Box::new(inner),
                        display,
                    },
                    None => inner,
                };
                let mut items = Vec::new();
                if let Some((ch, class)) = ldel {
                    items.push(MathNode::Symbol { ch, class });
                }
                items.push(styled);
                if let Some((ch, class)) = rdel {
                    items.push(MathNode::Symbol { ch, class });
                }
                if items.len() == 1 {
                    Ok(items.pop().unwrap())
                } else {
                    Ok(MathNode::Row(items))
                }
            }
            "xrightarrow" | "xleftarrow" => {
                // Panah extensible \xrightarrow[below]{above} /
                // \xleftarrow[below]{above} (amsmath/KaTeX): argumen
                // opsional [below] + argumen wajib {above} (boleh kosong).
                // Pemetaan: Style{display:true} + Limits{base: panah,
                // sub: below, sup: above} — pola yang sama dengan
                // \overset/\underset, supaya script tetap di bawah/atas
                // panah di konteks apa pun (Limits polos akan degrade ke
                // samping saat text style). Panah digambar satu glyph
                // (tidak extensible — penyederhanaan).
                let below = self.parse_bracket_arg(cmd)?;
                let above = self.parse_arg()?;
                let ch = if cmd == "xrightarrow" { '→' } else { '←' };
                let sub = match below {
                    Some(b) if !is_empty_row(&b) => Some(Box::new(b)),
                    _ => None,
                };
                let sup = if is_empty_row(&above) {
                    None
                } else {
                    Some(Box::new(above))
                };
                Ok(MathNode::Style {
                    body: Box::new(MathNode::Limits {
                        base: Box::new(MathNode::Symbol {
                            ch,
                            class: SymbolClass::Relation,
                        }),
                        sub,
                        sup,
                    }),
                    display: true,
                })
            }
            "smash" => {
                // \smash[tb]{body}: body dirender natural tanpa
                // kontribusi tinggi/kedalaman. Node MathNode yang ada
                // tidak membawa flag metrik (Phantom = tak terlihat),
                // jadi: argumen opsional [tb] ditoleransi (diabaikan),
                // body dilewati apa adanya — pass-through. Visual smash
                // penuh butuh dukungan layout (Partial, v1.0.5).
                let _flags = self.parse_bracket_arg(cmd)?;
                let body = self.parse_arg()?;
                Ok(body)
            }
            "substack" => match self.peek().cloned() {
                Some(Tok::Open) => {
                    self.next();
                    let rows = self.parse_rows_until_close()?;
                    Ok(MathNode::Stack {
                        rows: rows.into_iter().map(MathNode::Row).collect(),
                    })
                }
                Some(_) => {
                    let arg = self.parse_arg()?;
                    Ok(MathNode::Stack { rows: vec![arg] })
                }
                None => Err(self.err("argumen hilang di akhir")),
            },
            // --- operator dengan limits (under/over saat display style) ---
            "lim" | "limsup" | "liminf" | "max" | "min" | "sup" | "inf" => Ok(MathNode::Limits {
                base: Box::new(word_row(cmd)),
                sub: None,
                sup: None,
            }),
            // --- operator nama (script selalu di samping) ---
            "sin" | "cos" | "tan" | "log" | "ln" | "exp" | "gcd" | "det" | "arg" => {
                Ok(word_row(cmd))
            }
            // --- big ops (script jadi limits saat display style) ---
            "sum" | "prod" | "coprod" | "bigcup" | "bigcap" | "bigoplus" | "bigotimes"
            | "bigvee" | "bigwedge" | "bigodot" | "biguplus" | "bigsqcup" => {
                let ch = symbol_map(cmd).unwrap_or('∑');
                let base = MathNode::Symbol {
                    ch,
                    class: classify(ch),
                };
                if matches!(self.peek(), Some(Tok::Sub) | Some(Tok::Sup)) {
                    Ok(MathNode::Limits {
                        base: Box::new(base),
                        sub: None,
                        sup: None,
                    })
                } else {
                    Ok(base)
                }
            }
            "not" => {
                let body = self.parse_arg()?;
                Ok(MathNode::Not {
                    body: Box::new(body),
                })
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

    /// Delimiter `\genfrac` dari teks argumen: kosong -> None, satu
    /// karakter -> Some((char, class)); lebih dari satu -> error.
    fn genfrac_delim(
        &self,
        text: &str,
        sisi: &str,
    ) -> Result<Option<(char, SymbolClass)>, LatexError> {
        let mut chars = text.chars();
        let first = match chars.next() {
            None => return Ok(None),
            Some(c) => c,
        };
        if chars.next().is_some() {
            return Err(self.err(format!(
                "delimiter {sisi} \\genfrac harus satu karakter atau kosong"
            )));
        }
        Ok(Some((first, classify_delim(first))))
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

/// Kumpulkan teks mentah dari argumen terparse — dipakai argumen
/// `\genfrac` yang berupa spesifikasi (delim/rule/style), bukan konten.
fn arg_text(node: &MathNode) -> String {
    let mut s = String::new();
    collect_chars(node, &mut s);
    s
}

/// Parse nilai dimensi ("0pt", "0.4em", "1.2", ...) -> f32. Unit (huruf
/// setelah angka) diabaikan — `\genfrac` hanya membedakan 0 vs bukan 0.
/// `None` = kosong atau tidak terparse.
fn parse_size_value(s: &str) -> Option<f32> {
    let s = s.trim();
    let mut chars = s.chars().peekable();
    let mut neg = false;
    match chars.peek() {
        Some('-') => {
            neg = true;
            chars.next();
        }
        Some('+') => {
            chars.next();
        }
        _ => {}
    }
    let mut int_part = String::new();
    while matches!(chars.peek(), Some(c) if c.is_ascii_digit()) {
        int_part.push(chars.next().unwrap());
    }
    let mut frac_part = String::new();
    if chars.peek() == Some(&'.') {
        chars.next();
        while matches!(chars.peek(), Some(c) if c.is_ascii_digit()) {
            frac_part.push(chars.next().unwrap());
        }
    }
    if int_part.is_empty() && frac_part.is_empty() {
        return None;
    }
    // sisanya harus unit huruf (pt, em, ex, mu, ...) — kalau ada karakter
    // lain, anggap tidak terparse
    if !chars.all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let mut num: f32 = 0.0;
    for c in int_part.chars() {
        num = num * 10.0 + (c as u8 - b'0') as f32;
    }
    let mut scale = 0.1;
    for c in frac_part.chars() {
        num += (c as u8 - b'0') as f32 * scale;
        scale *= 0.1;
    }
    if neg {
        num = -num;
    }
    Some(num)
}

/// Style argumen `\genfrac` ("0".."3" / kosong) -> flag display untuk
/// [`MathNode::Style`]: 0 = \displaystyle, 1-3 = \textstyle/\scriptstyle/
/// \scriptscriptstyle (semuanya text). Kosong/tak dikenal -> None
/// (warisi konteks).
fn genfrac_style(s: &str) -> Option<bool> {
    match s {
        "0" => Some(true),
        "1" | "2" | "3" => Some(false),
        _ => None,
    }
}

/// Row kosong (hasil grup `{}`) — dipakai `\xrightarrow` untuk membedakan
/// argumen kosong (tanpa script) dari argumen berisi.
fn is_empty_row(node: &MathNode) -> bool {
    matches!(node, MathNode::Row(items) if items.is_empty())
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
/// Base [`MathNode::Limits`] (dari `\lim \sum \overset` dsb.) menerima
/// script sebagai limits (sub di bawah, sup di atas).
fn attach(base: &MathNode, arg: MathNode, is_sup: bool, warnings: &mut Vec<String>) -> MathNode {
    let arg = Box::new(arg);
    match base {
        MathNode::Limits { base, sub, sup } => {
            let mut sub = sub.clone();
            let mut sup = sup.clone();
            if is_sup {
                if sup.is_some() {
                    warnings.push("Double superscript: superscript baru menimpa yang lama".into());
                }
                sup = Some(arg);
            } else {
                if sub.is_some() {
                    warnings.push("Double subscript: subscript baru menimpa yang lama".into());
                }
                sub = Some(arg);
            }
            MathNode::Limits {
                base: base.clone(),
                sub,
                sup,
            }
        }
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

/// Bungkus argumen dengan varian font (`\mathrm \mathbf \mathit \mathsf`).
fn font_node(body: MathNode, variant: crate::node::MathVariant) -> MathNode {
    MathNode::Font {
        body: Box::new(body),
        variant,
    }
}

/// Node style dari perintah `\displaystyle` / `\textstyle` — berlaku
/// untuk sisa grup/cell tempat perintah itu muncul.
fn style_node(cmd: &str, inner: Vec<MathNode>) -> MathNode {
    MathNode::Style {
        body: Box::new(MathNode::Row(inner)),
        display: cmd == "displaystyle",
    }
}

/// Pasang prime `'` ke base: `x'` -> Sup('′'), `x''` -> Sup('″'),
/// `x'''` -> Sup('‴').
fn attach_prime(base: MathNode) -> MathNode {
    let mk = |ch: char| MathNode::Symbol {
        ch,
        class: SymbolClass::Other,
    };
    match base {
        MathNode::Sup { base, sup } => {
            let next = match &*sup {
                MathNode::Symbol { ch: '′', .. } => Some('″'),
                MathNode::Symbol { ch: '″', .. } => Some('‴'),
                _ => None,
            };
            match next {
                Some(d) => MathNode::Sup { base, sup: Box::new(mk(d)) },
                None => MathNode::Sup {
                    base: Box::new(MathNode::Sup { base, sup }),
                    sup: Box::new(mk('′')),
                },
            }
        }
        other => MathNode::Sup {
            base: Box::new(other),
            sup: Box::new(mk('′')),
        },
    }
}

/// Nama operator (lim, sin, max, ...) -> Row huruf upright (class Other),
/// meniru `\operatorname{word}`.
fn word_row(word: &str) -> MathNode {
    MathNode::Row(
        word.chars()
            .map(|ch| MathNode::Symbol {
                ch,
                class: SymbolClass::Other,
            })
            .collect(),
    )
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

/// `\mathcal{A}` -> huruf script/calligraphic Unicode. Huruf dengan
/// versi letterlike yang umum ada di font sistem (ℬ ℰ ℱ ℋ ℐ ℒ ℳ ℛ,
/// ℯ ℊ ℴ, ℓ) memakai itu; lainnya blok Mathematical Script U+1D49C+.
fn map_script(node: MathNode) -> MathNode {
    fn map_char(ch: char) -> Option<char> {
        Some(match ch {
            'A' => '\u{1D49C}',
            'B' => '\u{212C}',
            'C' => '\u{1D49E}',
            'D' => '\u{1D49F}',
            'E' => '\u{2130}',
            'F' => '\u{2131}',
            'G' => '\u{1D4A2}',
            'H' => '\u{210B}',
            'I' => '\u{2110}',
            'J' => '\u{1D4A5}',
            'K' => '\u{1D4A6}',
            'L' => '\u{2112}',
            'M' => '\u{2133}',
            'N' => '\u{1D4A9}',
            'O' => '\u{1D4AA}',
            'P' => '\u{1D4AB}',
            'Q' => '\u{1D4AC}',
            'R' => '\u{211B}',
            'S' => '\u{1D4AE}',
            'T' => '\u{1D4AF}',
            'U' => '\u{1D4B0}',
            'V' => '\u{1D4B1}',
            'W' => '\u{1D4B2}',
            'X' => '\u{1D4B3}',
            'Y' => '\u{1D4B4}',
            'Z' => '\u{1D4B5}',
            'a' => '\u{1D4B6}',
            'b' => '\u{1D4B7}',
            'c' => '\u{1D4B8}',
            'd' => '\u{1D4B9}',
            'e' => '\u{212F}',
            'f' => '\u{1D4BB}',
            'g' => '\u{210A}',
            'h' => '\u{210E}',
            'i' => '\u{1D4BE}',
            'j' => '\u{1D4BF}',
            'k' => '\u{1D4C0}',
            'l' => '\u{2113}',
            'm' => '\u{1D4C2}',
            'n' => '\u{1D4C3}',
            'o' => '\u{2134}',
            'p' => '\u{1D4C5}',
            'q' => '\u{1D4C6}',
            'r' => '\u{1D4C7}',
            's' => '\u{1D4C8}',
            't' => '\u{1D4C9}',
            'u' => '\u{1D4CA}',
            'v' => '\u{1D4CB}',
            'w' => '\u{1D4CC}',
            'x' => '\u{1D4CD}',
            'y' => '\u{1D4CE}',
            'z' => '\u{1D4CF}',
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
        MathNode::Row(items) => MathNode::Row(items.into_iter().map(map_script).collect()),
        other => other,
    }
}

/// Tabel simbol LaTeX -> Unicode (330+ entri).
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
        // --- perintah simbol baru v1.0.4 ---
        // perintah yang tadinya terdaftar di KNOWN_COMMANDS tapi belum
        // punya pemetaan (error "belum didukung") — kini dipetakan:
        "nleqslant" => '⪇',
        "ngeqslant" => '⪈',
        "lhd" => '◁',
        "rhd" => '▷',
        "AA" => 'Å',
        "copyright" => '©',
        // --- panah tambahan ---
        "dashrightarrow" => '⇢',
        "dashleftarrow" => '⇠',
        "longmapsto" => '⟼',
        "Longrightarrow" => '⟹',
        "Longleftarrow" => '⟸',
        "Longleftrightarrow" => '⟺',
        "Downarrow" => '⇓',
        "Uparrow" => '⇑',
        "Updownarrow" => '⇕',
        "upuparrows" => '⇈',
        "downdownarrows" => '⇊',
        "leftleftarrows" => '⇇',
        "rightrightarrows" => '⇉',
        "Rrightarrow" => '⇛',
        "Lleftarrow" => '⇚',
        "twoheadrightarrow" => '↠',
        "twoheadleftarrow" => '↞',
        "looparrowright" => '↬',
        "looparrowleft" => '↫',
        "rightarrowtail" => '↣',
        "leftarrowtail" => '↢',
        "rightsquigarrow" => '⇝',
        "leftrightsquigarrow" => '↭',
        "circlearrowright" => '↻',
        "circlearrowleft" => '↺',
        "curvearrowright" => '↷',
        "curvearrowleft" => '↶',
        "rightharpoonup" => '⇀',
        "rightharpoondown" => '⇁',
        "leftharpoonup" => '↼',
        "leftharpoondown" => '↽',
        "upharpoonright" | "restriction" => '↾',
        "upharpoonleft" => '↿',
        "downharpoonright" => '⇂',
        "downharpoonleft" => '⇃',
        "multimap" => '⊸',
        "nrightarrow" => '↛',
        "nleftarrow" => '↚',
        "nRightarrow" => '⇏',
        "nLeftarrow" => '⇍',
        "nLeftrightarrow" => '⇎',
        "nleftrightarrow" => '↮',
        // --- relasi tambahan ---
        "asymp" => '≍',
        "doteq" => '≐',
        "coloneqq" => '≔',
        "eqqcolon" => '≕',
        "subsetneq" => '⊊',
        "supsetneq" => '⊋',
        "nsubseteq" => '⊈',
        "nsupseteq" => '⊉',
        "lneq" => '⪇',
        "gneq" => '⪈',
        "lneqq" => '⪋',
        "gneqq" => '⪌',
        "leqslant" => '⩽',
        "geqslant" => '⩾',
        "lll" => '⋘',
        "ggg" => '⋙',
        "lesssim" => '≲',
        "gtrsim" => '≳',
        "lnsim" => '⋦',
        "gnsim" => '⋧',
        "Bumpeq" => '≎',
        "bumpeq" => '≏',
        "risingdotseq" => '≓',
        "fallingdotseq" => '≒',
        "between" => '≬',
        "pitchfork" => '⋔',
        "smile" => '⌣',
        "frown" => '⌢',
        "triangleq" => '≜',
        "triangleleft" => '◁',
        "triangleright" => '▷',
        "blacktriangleleft" => '◀',
        "blacktriangleright" => '▶',
        "ncong" => '≇',
        "napprox" => '≉',
        "nsim" => '≁',
        "nparallel" => '∦',
        "nvdash" => '⊬',
        "nvDash" => '⊭',
        "vDash" => '⊨',
        "Vdash" => '⊩',
        "Vvdash" => '⊪',
        "eqsim" => '≂',
        "approxeq" => '≊',
        "precsim" => '≾',
        "succsim" => '⋩',
        "curlyeqprec" => '⋞',
        "curlyeqsucc" => '⋟',
        "lessgtr" => '≶',
        "gtrless" => '≷',
        "lt" => '<',
        "gt" => '>',
        // --- operator biner & operasi himpunan tambahan ---
        "oslash" => '⊘',
        "circledast" => '⊛',
        "circleddash" => '⊝',
        "boxplus" => '⊞',
        "boxminus" => '⊟',
        "boxtimes" => '⊠',
        "boxdot" => '⊡',
        "dotplus" => '∔',
        "barwedge" => '⊼',
        "veebar" => '⊻',
        "curlywedge" => '⋏',
        "curlyvee" => '⋎',
        "divideontimes" => '⋇',
        "ltimes" => '⋉',
        "rtimes" => '⋊',
        "leftthreetimes" => '⋋',
        "rightthreetimes" => '⋌',
        "intercal" => '⊺',
        // --- logika tambahan ---
        "top" => '⊤',
        "bot" => '⊥',
        // --- big ops & integral tambahan ---
        "bigvee" => '⋁',
        "bigwedge" => '⋀',
        "bigodot" => '⨀',
        "biguplus" => '⨄',
        "bigsqcup" => '⨆',
        "iiiint" => '⨌',
        // --- huruf khusus & lainnya ---
        "beth" => 'ℶ',
        "gimel" => 'ℷ',
        "daleth" => 'ℸ',
        "mho" => '℧',
        "Finv" => 'Ⅎ',
        "Game" => '⅁',
        "complement" => '∁',
        "flat" => '♭',
        "natural" => '♮',
        "sharp" => '♯',
        "clubsuit" => '♣',
        "diamondsuit" => '♦',
        "heartsuit" => '♥',
        "spadesuit" => '♠',
        "checkmark" => '✓',
        "maltese" => '✠',
        "circledR" => 'Ⓡ',
        "circledS" => 'Ⓢ',
        "bigstar" => '★',
        "blacktriangle" => '▲',
        "blacksquare" => '■',
        "square" | "Box" => '□',
        "lozenge" => '◊',
        "blacklozenge" => '⧫',
        "bigtriangleup" => '△',
        "bigtriangledown" | "triangledown" => '▽',
        "vartriangle" => '▵',
        "Angle" => '⦜',
        "measuredangle" => '∡',
        "sphericalangle" => '∢',
        "diagup" => '╱',
        "diagdown" => '╲',
        // --- delimiter berdasar nama (untuk \bigl \middle dll.) ---
        "langle" => '〈',
        "rangle" => '〉',
        "lfloor" => '⌊',
        "rfloor" => '⌋',
        "lceil" => '⌈',
        "rceil" => '⌉',
        "vert" => '|',
        "Vert" => '‖',
        // --- escape literal (dipakai bridge::escape_latex, KaTeX, MathML) ---
        "%" => '%',
        "&" => '&',
        "_" => '_',
        "#" => '#',
        "textbackslash" => '\\',
        "textasciitilde" => '~',
        "textasciicircum" => '^',
        _ => return None,
    };
    Some(ch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::SymbolClass::*;

    #[test]
    fn escape_percent_symbol() {
        // dipakai bridge::escape_latex untuk output `--latex` CLI
        let n = parse("50\\%").unwrap();
        let items = match n {
            MathNode::Row(items) => items,
            other => panic!("harus Row: {other:?}"),
        };
        assert!(items
            .iter()
            .any(|i| matches!(i, MathNode::Symbol { ch: '%', .. })));
    }

    #[test]
    fn escape_ampersand_underscore_hash() {
        for (src, ch) in [("a \\& b", '&'), ("x\\_y", '_'), ("\\#1", '#')] {
            let n = parse(src).unwrap();
            let found = crate::node::MathNode::Row(vec![]) == MathNode::Row(vec![])
                && contains_symbol(&n, ch);
            assert!(found, "\\{ch} tidak ditemukan di sumber: {src}");
        }
    }

    #[test]
    fn escape_braces_and_text_commands() {
        assert!(contains_symbol(&parse("\\{x\\}").unwrap(), '{'));
        assert!(contains_symbol(&parse("\\{x\\}").unwrap(), '}'));
        assert!(contains_symbol(&parse("\\textbackslash").unwrap(), '\\'));
        assert!(contains_symbol(&parse("a\\textasciitilde{}b").unwrap(), '~'));
        assert!(contains_symbol(&parse("x\\textasciicircum{}2").unwrap(), '^'));
    }

    #[test]
    fn texttt_becomes_font_normal() {
        let n = parse("\\texttt{map}").unwrap();
        let has_font = match &n {
            MathNode::Font {
                variant: crate::node::MathVariant::Normal,
                ..
            } => true,
            MathNode::Row(items) => items.iter().any(|i| {
                matches!(
                    i,
                    MathNode::Font {
                        variant: crate::node::MathVariant::Normal,
                        ..
                    }
                )
            }),
            _ => false,
        };
        assert!(has_font, "Font(Normal) tidak ditemukan: {n:?}");
    }

    #[test]
    fn escape_layout_produces_glyphs() {
        // sanity pipeline: formula dengan escape harus ter-layout (glyph > 0)
        let font = crate::glyphfont::MathFont::builtin_only();
        for tex in ["50\\%", "a \\& b", "n\\_1", "\\{1,2\\}"] {
            let node = parse(tex).unwrap();
            let layout = crate::layout::layout(&node, &font, crate::DEFAULT_FONT_SIZE);
            assert!(layout.width > 0.0, "layout kosong untuk {tex}");
        }
    }

    /// Cari Symbol dengan karakter `ch` di subtree (helper test).
    fn contains_symbol(node: &MathNode, ch: char) -> bool {
        match node {
            MathNode::Symbol { ch: c, .. } => *c == ch,
            MathNode::Row(items) => items.iter().any(|i| contains_symbol(i, ch)),
            MathNode::Frac { num, den } => {
                contains_symbol(num, ch) || contains_symbol(den, ch)
            }
            MathNode::Sqrt { body } | MathNode::Not { body } => contains_symbol(body, ch),
            MathNode::Style { body, .. }
            | MathNode::Font { body, .. }
            | MathNode::Phantom { body, .. }
            | MathNode::Brace { body, .. }
            | MathNode::Enclose { body, .. } => contains_symbol(body, ch),
            MathNode::Over { base, .. }
            | MathNode::OverUnder { base, .. }
            | MathNode::Limits { base, .. } => contains_symbol(base, ch),
            MathNode::Sub { base, sub } | MathNode::Sup { base, sup: sub } => {
                contains_symbol(base, ch) || contains_symbol(sub, ch)
            }
            _ => false,
        }
    }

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
        for (src, _mark) in [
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

    // ------------------------------------------------------------------
    // Environment align / equation (v1.0.3)
    // ------------------------------------------------------------------

    fn stack_of(src: &str) -> Vec<MathNode> {
        let n = parse(src).unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Stack { rows } => rows.clone(),
                other => panic!("harus Stack, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn align_env_collects_rows() {
        let rows = stack_of(r"\begin{align} x &= 1 \\ y &= 2 \end{align}");
        assert_eq!(rows.len(), 2, "2 baris align");
        // baris = Row berisi cell yang di-flatten: x, =, 1
        match &rows[0] {
            MathNode::Row(cells) => {
                assert!(matches!(cells[0], MathNode::Symbol { ch: 'x', .. }));
                assert!(matches!(cells[1], MathNode::Symbol { ch: '=', .. }));
            }
            other => panic!("baris harus Row, dapat {other:?}"),
        }
    }

    #[test]
    fn align_amp_ignored_no_error() {
        // '&' hanya dipakai posisi — diabaikan tapi TIDAK error
        let rows = stack_of(r"\begin{align*} a &=& b \end{align*}");
        assert_eq!(rows.len(), 1);
        match &rows[0] {
            MathNode::Row(cells) => {
                let syms: Vec<char> = cells
                    .iter()
                    .filter_map(|c| match c {
                        MathNode::Symbol { ch, .. } => Some(*ch),
                        _ => None,
                    })
                    .collect();
                assert_eq!(syms, vec!['a', '=', 'b'], "cell di-flatten");
            }
            other => panic!("harus Row, dapat {other:?}"),
        }
    }

    #[test]
    fn aligned_and_gather_envs() {
        let rows = stack_of(r"\begin{aligned} a \\ b \\ c \end{aligned}");
        assert_eq!(rows.len(), 3);
        let rows2 = stack_of(r"\begin{gather} x \end{gather}");
        assert_eq!(rows2.len(), 1);
    }

    #[test]
    fn equation_env_single_row() {
        let rows = stack_of(r"\begin{equation} e = mc^2 \end{equation}");
        assert_eq!(rows.len(), 1);
        match &rows[0] {
            MathNode::Row(cells) => assert!(cells.len() >= 4),
            other => panic!("harus Row, dapat {other:?}"),
        }
    }

    #[test]
    fn align_env_with_frac_cell() {
        let rows = stack_of(r"\begin{align} \frac{1}{2} &+ 1 \end{align}");
        match &rows[0] {
            MathNode::Row(cells) => assert!(matches!(cells[0], MathNode::Frac { .. })),
            other => panic!("harus Row, dapat {other:?}"),
        }
    }

    // ------------------------------------------------------------------
    // dfrac / tfrac / displaystyle (v1.0.3)
    // ------------------------------------------------------------------

    #[test]
    fn dfrac_wraps_display_style() {
        let n = parse(r"\dfrac{1}{2}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Style { body, display } => {
                    assert!(*display, "dfrac = display style");
                    assert!(matches!(**body, MathNode::Frac { .. }));
                }
                other => panic!("harus Style, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn tfrac_wraps_text_style() {
        let n = parse(r"\tfrac{a}{b}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Style { body, display } => {
                    assert!(!*display, "tfrac = text style");
                    assert!(matches!(**body, MathNode::Frac { .. }));
                }
                other => panic!("harus Style, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn displaystyle_wraps_rest_of_group() {
        let n = parse(r"{\displaystyle \sum_{i=0}^{n} x_i}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Row(inner) => match &inner[0] {
                    MathNode::Style { display, body } => {
                        assert!(*display);
                        match &**body {
                            MathNode::Row(rest) => {
                                assert!(matches!(rest[0], MathNode::Limits { .. }));
                            }
                            other => panic!("body harus Row, dapat {other:?}"),
                        }
                    }
                    other => panic!("harus Style, dapat {other:?}"),
                },
                other => panic!("harus Row, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn textstyle_wraps_rest() {
        let n = parse(r"\textstyle \frac{1}{2}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Style { display, .. } => assert!(!*display),
                other => panic!("harus Style, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // overbrace / underbrace (v1.0.3)
    // ------------------------------------------------------------------

    #[test]
    fn overbrace_with_label() {
        let n = parse(r"\overbrace{a+b}^{n}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Brace { body, label, over } => {
                    assert!(*over);
                    assert!(matches!(**body, MathNode::Row(_)));
                    match label {
                        Some(l) => assert!(matches!(**l, MathNode::Row(ref r)
                            if matches!(r[0], MathNode::Symbol { ch: 'n', .. }))),
                        None => panic!("label harus ada"),
                    }
                }
                other => panic!("harus Brace, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn overbrace_without_label() {
        let n = parse(r"\overbrace{x+y}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Brace { label, over, .. } => {
                    assert!(*over);
                    assert!(label.is_none(), "tanpa ^ label = None");
                }
                other => panic!("harus Brace, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn underbrace_with_label() {
        let n = parse(r"\underbrace{x}_{\text{bawah}}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Brace { over, label, .. } => {
                    assert!(!*over);
                    assert!(label.is_some());
                }
                other => panic!("harus Brace, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // overline / underline / phantom (v1.0.3)
    // ------------------------------------------------------------------

    #[test]
    fn overline_underline_nodes() {
        for (src, over) in [(r"\overline{x+1}", true), (r"\underline{y}", false)] {
            let n = parse(src).unwrap();
            match n {
                MathNode::Row(items) => match &items[0] {
                    MathNode::OverUnder { base, over: o } => {
                        assert_eq!(*o, over, "{src}");
                        assert!(!matches!(**base, MathNode::Row(ref r) if r.is_empty()));
                    }
                    other => panic!("{src} -> {other:?}"),
                },
                _ => panic!("harus Row"),
            }
        }
    }

    #[test]
    fn phantom_hphantom_nodes() {
        let n = parse(r"a\phantom{bc}d").unwrap();
        match n {
            MathNode::Row(items) => {
                assert_eq!(items.len(), 3);
                match &items[1] {
                    MathNode::Phantom { horizontal, .. } => assert!(!*horizontal),
                    other => panic!("harus Phantom, dapat {other:?}"),
                }
            }
            _ => panic!("harus Row"),
        }
        let n2 = parse(r"a\hphantom{xy}b").unwrap();
        match n2 {
            MathNode::Row(items) => match &items[1] {
                MathNode::Phantom { horizontal, .. } => assert!(*horizontal),
                other => panic!("harus Phantom, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // Font variants (v1.0.3)
    // ------------------------------------------------------------------

    fn font_variant_of(src: &str) -> crate::node::MathVariant {
        let n = parse(src).unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Font { variant, .. } => *variant,
                other => panic!("{src} -> {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn font_variant_commands() {
        use crate::node::MathVariant::*;
        assert_eq!(font_variant_of(r"\mathrm{ab}"), Normal);
        assert_eq!(font_variant_of(r"\operatorname{sgn}"), Normal);
        assert_eq!(font_variant_of(r"\mathbf{v}"), Bold);
        assert_eq!(font_variant_of(r"\mathit{x}"), Italic);
        assert_eq!(font_variant_of(r"\mathsf{s}"), Sans);
    }

    #[test]
    fn text_still_marks_other_class() {
        // \text TIDAK berubah perilaku (mark_text)
        let n = parse(r"\text{halo}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Row(inner) => {
                    assert!(matches!(inner[0], MathNode::Symbol { class: Other, .. }));
                }
                other => panic!("harus Row, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // overset / underset / stackrel / substack (v1.0.3)
    // ------------------------------------------------------------------

    #[test]
    fn overset_puts_over() {
        let n = parse(r"\overset{\wedge}{=}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Style { display, body } => {
                    assert!(*display);
                    match &**body {
                        MathNode::Limits { base, sub, sup } => {
                            assert!(
                                matches!(**base, MathNode::Row(ref r)
                                    if matches!(r[0], MathNode::Symbol { ch: '=', .. }))
                            );
                            assert!(sub.is_none());
                            assert!(sup.is_some(), "overset = di atas");
                        }
                        other => panic!("harus Limits, dapat {other:?}"),
                    }
                }
                other => panic!("harus Style, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn underset_puts_under() {
        let n = parse(r"\underset{\text{def}}{=}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Style { body, .. } => match &**body {
                    MathNode::Limits { sub, sup, .. } => {
                        assert!(sub.is_some());
                        assert!(sup.is_none());
                    }
                    other => panic!("harus Limits, dapat {other:?}"),
                },
                other => panic!("harus Style, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn stackrel_same_as_overset() {
        let n = parse(r"\stackrel{a}{\to}").unwrap();
        match n {
            MathNode::Row(items) => assert!(matches!(&items[0], MathNode::Style { .. })),
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn substack_rows() {
        let n = parse(r"\substack{i<j \\ k>0}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Stack { rows } => assert_eq!(rows.len(), 2),
                other => panic!("harus Stack, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn substack_inside_sum_limits() {
        let n = parse(r"\sum_{\substack{i<j \\ k>0}} x_{ij}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Limits { sub, .. } => match sub {
                    // argumen grup dibungkus Row, Stack di dalamnya
                    Some(s) => assert!(
                        matches!(**s, MathNode::Row(ref r)
                            if matches!(r[0], MathNode::Stack { .. }))
                    ),
                    None => panic!("sub harus ada"),
                },
                other => panic!("harus Limits, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // lim / sum dengan limits (v1.0.3)
    // ------------------------------------------------------------------

    #[test]
    fn lim_becomes_limits_node() {
        let n = parse(r"\lim_{x \to 0} f(x)").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Limits { base, sub, sup } => {
                    assert!(sup.is_none());
                    match sub {
                        Some(s) => assert!(matches!(**s, MathNode::Row(_))),
                        None => panic!("sub harus ada"),
                    }
                    match &**base {
                        MathNode::Row(letters) => {
                            // l-i-m upright (class Other)
                            assert!(matches!(letters[0], MathNode::Symbol { ch: 'l', .. }));
                        }
                        other => panic!("base harus Row huruf, dapat {other:?}"),
                    }
                }
                other => panic!("harus Limits, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn sum_with_limits_node() {
        let n = parse(r"\sum_{i=0}^{n}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Limits { base, sub, sup } => {
                    assert!(matches!(**base, MathNode::Symbol { ch: '∑', .. }));
                    assert!(sub.is_some());
                    assert!(sup.is_some());
                }
                other => panic!("harus Limits, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn sum_without_scripts_stays_symbol() {
        // \sum tanpa script = simbol biasa (perilaku lama terjaga)
        let n = parse(r"\sum x_i").unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(&items[0], MathNode::Symbol { ch: '∑', .. }));
                assert!(matches!(&items[1], MathNode::Sub { .. }));
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn prod_and_max_limits() {
        for src in [r"\prod_{i}^{n}", r"\max_{x}", r"\min_{x}", r"\limsup_{n}"] {
            let n = parse(src).unwrap();
            match n {
                MathNode::Row(items) => assert!(matches!(&items[0], MathNode::Limits { .. }), "{src}"),
                _ => panic!("harus Row"),
            }
        }
    }

    #[test]
    fn int_keeps_side_scripts() {
        // integral TIDAK pakai limits — subscript tetap Sub biasa
        let n = parse(r"\int_0^1 f(x)\,dx").unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(&items[0], MathNode::SubSup { .. }), "int = SubSup");
                assert!(matches!(&items[1], MathNode::Symbol { ch: 'f', .. }));
                // \, tetap spasi (index 5: setelah f ( x ) )
                assert!(matches!(&items[5], MathNode::Space(_)));
            }
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // prime & not (v1.0.3)
    // ------------------------------------------------------------------

    #[test]
    fn prime_attach() {
        let n = parse("f'(x)").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Sup { base, sup } => {
                    assert!(matches!(**base, MathNode::Symbol { ch: 'f', .. }));
                    match &**sup {
                        MathNode::Symbol { ch, .. } => assert_eq!(*ch, '′'),
                        other => panic!("sup harus ′, dapat {other:?}"),
                    }
                }
                other => panic!("harus Sup, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn double_prime() {
        let n = parse("f''").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Sup { sup, .. } => match &**sup {
                    MathNode::Symbol { ch, .. } => assert_eq!(*ch, '″'),
                    other => panic!("harus ″, dapat {other:?}"),
                },
                other => panic!("harus Sup, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn prime_command_char() {
        // \prime tetap dipetakan ke '′'
        let n = parse(r"x^\prime").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Sup { sup, .. } => assert!(matches!(**sup, MathNode::Symbol { ch: '′', .. })),
                other => panic!("harus Sup, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn not_slash_overlay_node() {
        let n = parse(r"a \not= b").unwrap();
        match n {
            MathNode::Row(items) => match &items[1] {
                MathNode::Not { body } => {
                    assert!(matches!(**body, MathNode::Symbol { ch: '=', .. }));
                }
                other => panic!("harus Not, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        // \not\in juga
        let n2 = parse(r"\not\in").unwrap();
        match n2 {
            MathNode::Row(items) => match &items[0] {
                MathNode::Not { body } => {
                    assert!(matches!(**body, MathNode::Symbol { ch: '∈', .. }));
                }
                other => panic!("harus Not, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // \middle & ukuran delimiter (v1.0.3)
    // ------------------------------------------------------------------

    #[test]
    fn middle_delim_in_cases() {
        let n = parse(r"\begin{cases} x>0 & a \\ \middle| & b \end{cases}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Matrix { rows, .. } => {
                    // baris kedua cell pertama = Symbol |
                    match &rows[1][0] {
                        MathNode::Row(cells) => {
                            assert!(matches!(cells[0], MathNode::Symbol { ch: '|', .. }));
                        }
                        other => panic!("cell harus Row, dapat {other:?}"),
                    }
                }
                other => panic!("harus Matrix, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn middle_delim_standalone() {
        let n = parse(r"a \middle| b").unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(items[1], MathNode::Symbol { ch: '|', .. }));
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn big_delim_sizes() {
        for src in [
            r"\bigl(",
            r"\bigr)",
            r"\Bigl[",
            r"\biggr]",
            r"\biggl{",
            r"\biggr}",
            r"\big(",
        ] {
            let n = parse(src).unwrap();
            match n {
                MathNode::Row(items) => match &items[0] {
                    MathNode::Symbol { ch, .. } => {
                        assert!(ch != &'\0', "{src} harus menghasilkan delimiter");
                    }
                    other => panic!("{src} -> {other:?}"),
                },
                _ => panic!("harus Row"),
            }
        }
    }

    #[test]
    fn big_delim_named() {
        let n = parse(r"\bigl\langle x \bigr\rangle").unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(items[0], MathNode::Symbol { ch: '〈', .. }));
                assert!(matches!(items[2], MathNode::Symbol { ch: '〉', .. }));
            }
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // Operator nama biasa
    // ------------------------------------------------------------------

    #[test]
    fn word_operators_upright() {
        for src in [r"\sin", r"\cos", r"\tan", r"\exp"] {
            let n = parse(src).unwrap();
            match n {
                MathNode::Row(items) => match &items[0] {
                    MathNode::Row(letters) => {
                        assert!(matches!(letters[0], MathNode::Symbol { class: Other, .. }));
                    }
                    other => panic!("{src} -> {other:?}"),
                },
                _ => panic!("harus Row"),
            }
        }
        // \log dengan subscript: base tetap Row huruf upright
        let n = parse(r"\log_2 x").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Sub { base, sub } => {
                    assert!(matches!(**base, MathNode::Row(ref r)
                        if matches!(r[0], MathNode::Symbol { ch: 'l', class: Other, .. })));
                    assert!(matches!(**sub, MathNode::Symbol { ch: '2', .. }));
                }
                other => panic!("harus Sub, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    // ------------------------------------------------------------------
    // Simbol baru v1.0.4
    // ------------------------------------------------------------------

    /// Semua nama simbol baru — masing-masing harus parse jadi Symbol.
    const NEW_SYMBOLS: &[&str] = &[
        // panah
        "dashrightarrow",
        "dashleftarrow",
        "longmapsto",
        "Longrightarrow",
        "Longleftarrow",
        "Longleftrightarrow",
        "Downarrow",
        "Uparrow",
        "Updownarrow",
        "upuparrows",
        "downdownarrows",
        "leftleftarrows",
        "rightrightarrows",
        "Rrightarrow",
        "Lleftarrow",
        "twoheadrightarrow",
        "twoheadleftarrow",
        "looparrowright",
        "looparrowleft",
        "rightarrowtail",
        "leftarrowtail",
        "rightsquigarrow",
        "leftrightsquigarrow",
        "circlearrowright",
        "circlearrowleft",
        "curvearrowright",
        "curvearrowleft",
        "rightharpoonup",
        "rightharpoondown",
        "leftharpoonup",
        "leftharpoondown",
        "upharpoonright",
        "restriction",
        "upharpoonleft",
        "downharpoonright",
        "downharpoonleft",
        "multimap",
        "nrightarrow",
        "nleftarrow",
        "nRightarrow",
        "nLeftarrow",
        "nLeftrightarrow",
        "nleftrightarrow",
        // relasi
        "asymp",
        "doteq",
        "coloneqq",
        "eqqcolon",
        "subsetneq",
        "supsetneq",
        "nsubseteq",
        "nsupseteq",
        "lneq",
        "gneq",
        "lneqq",
        "gneqq",
        "leqslant",
        "geqslant",
        "nleqslant",
        "ngeqslant",
        "lll",
        "ggg",
        "lesssim",
        "gtrsim",
        "lnsim",
        "gnsim",
        "Bumpeq",
        "bumpeq",
        "risingdotseq",
        "fallingdotseq",
        "between",
        "pitchfork",
        "smile",
        "frown",
        "triangleq",
        "triangleleft",
        "triangleright",
        "lhd",
        "rhd",
        "blacktriangleleft",
        "blacktriangleright",
        "ncong",
        "napprox",
        "nsim",
        "nparallel",
        "nvdash",
        "nvDash",
        "vDash",
        "Vdash",
        "Vvdash",
        "eqsim",
        "approxeq",
        "precsim",
        "succsim",
        "curlyeqprec",
        "curlyeqsucc",
        "lessgtr",
        "gtrless",
        "lt",
        "gt",
        // operator biner
        "oslash",
        "circledast",
        "circleddash",
        "boxplus",
        "boxminus",
        "boxtimes",
        "boxdot",
        "dotplus",
        "barwedge",
        "veebar",
        "curlywedge",
        "curlyvee",
        "divideontimes",
        "ltimes",
        "rtimes",
        "leftthreetimes",
        "rightthreetimes",
        "intercal",
        // logika
        "top",
        "bot",
        // big ops & integral
        "bigvee",
        "bigwedge",
        "bigodot",
        "biguplus",
        "bigsqcup",
        "iiiint",
        // huruf khusus & lainnya
        "beth",
        "gimel",
        "daleth",
        "mho",
        "Finv",
        "Game",
        "complement",
        "AA",
        "copyright",
        "flat",
        "natural",
        "sharp",
        "clubsuit",
        "diamondsuit",
        "heartsuit",
        "spadesuit",
        "checkmark",
        "maltese",
        "circledR",
        "circledS",
        "bigstar",
        "blacktriangle",
        "blacksquare",
        "square",
        "Box",
        "lozenge",
        "blacklozenge",
        "bigtriangleup",
        "bigtriangledown",
        "triangledown",
        "vartriangle",
        "Angle",
        "measuredangle",
        "sphericalangle",
        "diagup",
        "diagdown",
    ];

    #[test]
    fn new_symbols_parse_and_map() {
        for name in NEW_SYMBOLS {
            let src = format!("\\{name}");
            let n = parse(&src).unwrap_or_else(|e| panic!("\\{name} gagal parse: {e}"));
            match n {
                MathNode::Row(items) => match &items[0] {
                    MathNode::Symbol { .. } => {}
                    other => panic!("\\{name} -> {other:?}"),
                },
                _ => panic!("\\{name} harus Row"),
            }
        }
    }

    #[test]
    fn new_symbols_map_to_expected_chars() {
        let cases: &[(&str, char)] = &[
            (r"\dashrightarrow", '⇢'),
            (r"\dashleftarrow", '⇠'),
            (r"\Longrightarrow", '⟹'),
            (r"\longmapsto", '⟼'),
            (r"\Downarrow", '⇓'),
            (r"\twoheadrightarrow", '↠'),
            (r"\rightsquigarrow", '⇝'),
            (r"\leftharpoonup", '↼'),
            (r"\rightharpoondown", '⇁'),
            (r"\upharpoonright", '↾'),
            (r"\restriction", '↾'),
            (r"\downharpoonleft", '⇃'),
            (r"\multimap", '⊸'),
            (r"\nrightarrow", '↛'),
            (r"\nRightarrow", '⇏'),
            (r"\nleftrightarrow", '↮'),
            (r"\asymp", '≍'),
            (r"\doteq", '≐'),
            (r"\coloneqq", '≔'),
            (r"\eqqcolon", '≕'),
            (r"\subsetneq", '⊊'),
            (r"\nsubseteq", '⊈'),
            (r"\leqslant", '⩽'),
            (r"\lneq", '⪇'),
            (r"\nleqslant", '⪇'),
            (r"\lneqq", '⪋'),
            (r"\lll", '⋘'),
            (r"\lesssim", '≲'),
            (r"\gnsim", '⋧'),
            (r"\Bumpeq", '≎'),
            (r"\risingdotseq", '≓'),
            (r"\between", '≬'),
            (r"\pitchfork", '⋔'),
            (r"\triangleq", '≜'),
            (r"\triangleleft", '◁'),
            (r"\lhd", '◁'),
            (r"\rhd", '▷'),
            (r"\blacktriangleleft", '◀'),
            (r"\blacktriangleright", '▶'),
            (r"\ncong", '≇'),
            (r"\napprox", '≉'),
            (r"\nsim", '≁'),
            (r"\nparallel", '∦'),
            (r"\nvdash", '⊬'),
            (r"\nvDash", '⊭'),
            (r"\vDash", '⊨'),
            (r"\Vdash", '⊩'),
            (r"\Vvdash", '⊪'),
            (r"\eqsim", '≂'),
            (r"\approxeq", '≊'),
            (r"\precsim", '≾'),
            (r"\succsim", '⋩'),
            (r"\curlyeqprec", '⋞'),
            (r"\curlyeqsucc", '⋟'),
            (r"\lessgtr", '≶'),
            (r"\lt", '<'),
            (r"\gt", '>'),
            (r"\oslash", '⊘'),
            (r"\circledast", '⊛'),
            (r"\circleddash", '⊝'),
            (r"\boxplus", '⊞'),
            (r"\boxminus", '⊟'),
            (r"\boxtimes", '⊠'),
            (r"\boxdot", '⊡'),
            (r"\dotplus", '∔'),
            (r"\barwedge", '⊼'),
            (r"\veebar", '⊻'),
            (r"\curlywedge", '⋏'),
            (r"\curlyvee", '⋎'),
            (r"\divideontimes", '⋇'),
            (r"\ltimes", '⋉'),
            (r"\rtimes", '⋊'),
            (r"\leftthreetimes", '⋋'),
            (r"\rightthreetimes", '⋌'),
            (r"\intercal", '⊺'),
            (r"\top", '⊤'),
            (r"\bot", '⊥'),
            (r"\bigvee", '⋁'),
            (r"\bigwedge", '⋀'),
            (r"\bigodot", '⨀'),
            (r"\biguplus", '⨄'),
            (r"\bigsqcup", '⨆'),
            (r"\iiiint", '⨌'),
            (r"\beth", 'ℶ'),
            (r"\gimel", 'ℷ'),
            (r"\daleth", 'ℸ'),
            (r"\mho", '℧'),
            (r"\Finv", 'Ⅎ'),
            (r"\Game", '⅁'),
            (r"\complement", '∁'),
            (r"\AA", 'Å'),
            (r"\copyright", '©'),
            (r"\flat", '♭'),
            (r"\natural", '♮'),
            (r"\sharp", '♯'),
            (r"\clubsuit", '♣'),
            (r"\diamondsuit", '♦'),
            (r"\heartsuit", '♥'),
            (r"\spadesuit", '♠'),
            (r"\checkmark", '✓'),
            (r"\maltese", '✠'),
            (r"\circledR", 'Ⓡ'),
            (r"\circledS", 'Ⓢ'),
            (r"\bigstar", '★'),
            (r"\blacktriangle", '▲'),
            (r"\blacksquare", '■'),
            (r"\square", '□'),
            (r"\Box", '□'),
            (r"\lozenge", '◊'),
            (r"\blacklozenge", '⧫'),
            (r"\bigtriangleup", '△'),
            (r"\bigtriangledown", '▽'),
            (r"\vartriangle", '▵'),
            (r"\Angle", '⦜'),
            (r"\measuredangle", '∡'),
            (r"\sphericalangle", '∢'),
            (r"\diagup", '╱'),
            (r"\diagdown", '╲'),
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
    // Perintah struktural baru v1.0.4
    // ------------------------------------------------------------------

    #[test]
    fn boxed_maps_to_enclose() {
        let n = parse(r"\boxed{E = mc^2}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Enclose { body, kind } => {
                    assert_eq!(*kind, crate::node::EncloseKind::Box);
                    assert!(
                        matches!(**body, MathNode::Row(ref r)
                            if matches!(r[0], MathNode::Symbol { ch: 'E', .. }))
                    );
                }
                other => panic!("harus Enclose, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn bmod_pmod_parse() {
        // \bmod -> kata "mod" upright
        let n = parse(r"a \bmod b").unwrap();
        match n {
            MathNode::Row(items) => match &items[1] {
                MathNode::Row(letters) => {
                    assert!(matches!(letters[0], MathNode::Symbol { ch: 'm', class: Other, .. }));
                    assert_eq!(letters.len(), 3);
                }
                other => panic!("\\bmod -> {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        // \pmod{n} -> ( mod n )
        let n2 = parse(r"a \pmod{n}").unwrap();
        match n2 {
            MathNode::Row(items) => match &items[1] {
                MathNode::Row(inner) => {
                    assert!(
                        matches!(inner[0], MathNode::Symbol { ch: '(', class: Open })
                    );
                    assert!(
                        matches!(inner[2], MathNode::Row(ref m) if m.len() == 3),
                        "kata mod = 3 huruf"
                    );
                    assert!(matches!(inner[4], MathNode::Row(ref r)
                        if matches!(r[0], MathNode::Symbol { ch: 'n', .. })));
                    assert!(matches!(inner[5], MathNode::Symbol { ch: ')', class: Close }));
                }
                other => panic!("\\pmod -> {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn mathcal_maps_script_letters() {
        // huruf dengan versi letterlike
        let n = parse(r"\mathcal{L}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Row(inner) => assert_eq!(
                    inner[0],
                    MathNode::Symbol {
                        ch: '\u{2112}',
                        class: Letter
                    }
                ),
                other => panic!("harus Row, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        // huruf blok Mathematical Script
        let n2 = parse(r"\mathcal{A}").unwrap();
        match n2 {
            MathNode::Row(items) => match &items[0] {
                MathNode::Row(inner) => assert_eq!(
                    inner[0],
                    MathNode::Symbol {
                        ch: '\u{1D49C}',
                        class: Letter
                    }
                ),
                other => panic!("harus Row, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn bbb_alias_and_boldsymbol() {
        // \Bbb == \mathbb
        let n = parse(r"\Bbb{R}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Row(inner) => assert!(
                    matches!(inner[0], MathNode::Symbol { ch: 'ℝ', class: Letter })
                ),
                other => panic!("harus Row, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        // \boldsymbol -> Font(Bold)
        let n2 = parse(r"\boldsymbol{v}").unwrap();
        match n2 {
            MathNode::Row(items) => match &items[0] {
                MathNode::Font {
                    variant: crate::node::MathVariant::Bold,
                    ..
                } => {}
                other => panic!("harus Font(Bold), dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn new_bigops_take_limits() {
        for src in [
            r"\bigvee_{i=1}^{n}",
            r"\bigwedge_{i}",
            r"\bigodot_{i}^{n}",
            r"\biguplus_{i}",
            r"\bigsqcup_{i}",
        ] {
            let n = parse(src).unwrap_or_else(|e| panic!("{src}: {e}"));
            match n {
                MathNode::Row(items) => match &items[0] {
                    MathNode::Limits { base, .. } => match &**base {
                        MathNode::Symbol { .. } => {}
                        other => panic!("{src} base -> {other:?}"),
                    },
                    other => panic!("{src} -> {other:?}"),
                },
                _ => panic!("harus Row"),
            }
        }
    }

    #[test]
    fn new_symbols_layout_smoke() {
        // pipeline penuh: parse -> layout (font builtin) — glyph > 0
        let font = crate::glyphfont::MathFont::builtin_only();
        for tex_src in [
            r"\top \bot \therefore \because",
            r"\bigvee_{i=1}^{n} \bigwedge_{j} a_j",
            r"\dashrightarrow \looparrowright \multimap \leftrightsquigarrow",
            r"\boxed{x^2 + y^2}",
            r"a \pmod{n} = a \bmod m",
            r"\mathcal{P}(X) \cap \mathcal{L}",
            r"\leqslant \subsetneq \varnothing \blacklozenge \bigstar",
            r"f(x) \coloneqq \int_0^x \cos t \, dt \pmod{\pi}",
        ] {
            let node = parse(tex_src).unwrap();
            let layout = crate::layout::layout(&node, &font, crate::DEFAULT_FONT_SIZE);
            assert!(layout.width > 0.0, "layout kosong untuk {tex_src}");
            assert!(
                layout.glyph_count() > 0,
                "glyph kosong untuk {tex_src}"
            );
        }
    }

    // ------------------------------------------------------------------
    // \genfrac (v1.0.5)
    // ------------------------------------------------------------------

    #[test]
    fn genfrac_default_rule_plain_frac() {
        // rule kosong (default) -> Frac dengan bar; style kosong -> warisi
        let n = parse(r"\genfrac{}{}{}{}{a}{b}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Frac { num, den } => {
                    assert!(matches!(**num, MathNode::Row(ref r)
                        if matches!(r[0], MathNode::Symbol { ch: 'a', .. })));
                    assert!(matches!(**den, MathNode::Row(ref r)
                        if matches!(r[0], MathNode::Symbol { ch: 'b', .. })));
                }
                other => panic!("harus Frac, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn genfrac_zero_rule_barless_stack() {
        // rule bernilai 0 (unit apa pun) -> Stack dua baris tanpa bar
        for rule in ["0pt", "0", "0.0em", "0ex"] {
            let src = format!(r"\genfrac{{}}{{}}{{{rule}}}{{}}{{a}}{{b}}");
            let n = parse(&src).unwrap_or_else(|e| panic!("{src}: {e}"));
            match n {
                MathNode::Row(items) => match &items[0] {
                    MathNode::Stack { rows } => {
                        assert_eq!(rows.len(), 2, "{src}");
                        assert!(matches!(rows[0], MathNode::Row(ref r)
                            if matches!(r[0], MathNode::Symbol { ch: 'a', .. })));
                        assert!(matches!(rows[1], MathNode::Row(ref r)
                            if matches!(r[0], MathNode::Symbol { ch: 'b', .. })));
                    }
                    other => panic!("rule {rule} -> {other:?}"),
                },
                _ => panic!("harus Row"),
            }
        }
    }

    #[test]
    fn genfrac_delims_wrap_in_row() {
        // delim [ ] + style 0 (displaystyle) -> Row[Symbol, Style{Frac}, Symbol]
        let n = parse(r"\genfrac{[}{]}{0.4pt}{0}{a}{b}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Row(inner) => {
                    assert_eq!(inner.len(), 3);
                    assert_eq!(inner[0], MathNode::Symbol { ch: '[', class: Open });
                    assert_eq!(inner[2], MathNode::Symbol { ch: ']', class: Close });
                    match &inner[1] {
                        MathNode::Style { display, body } => {
                            assert!(display, "style 0 = displaystyle");
                            assert!(matches!(**body, MathNode::Frac { .. }));
                        }
                        other => panic!("tengah harus Style{{Frac}}, dapat {other:?}"),
                    }
                }
                other => panic!("harus Row pembungkus, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        // style 1-3 = text style
        let n2 = parse(r"\genfrac{(}{)}{1pt}{2}{a}{b}").unwrap();
        match n2 {
            MathNode::Row(items) => match &items[0] {
                MathNode::Row(inner) => match &inner[1] {
                    MathNode::Style { display, .. } => assert!(!display, "style 2 = textstyle"),
                    other => panic!("harus Style, dapat {other:?}"),
                },
                other => panic!("harus Row pembungkus, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn genfrac_curly_delims_and_single_token_args() {
        // \{ \} sebagai delim + argumen delim satu token tanpa kurung
        let n = parse(r"\genfrac{\{}{\}}{0pt}{}{n}{k}").unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Row(inner) => {
                    assert!(matches!(inner[0], MathNode::Symbol { ch: '{', class: Open }));
                    assert!(matches!(inner[1], MathNode::Stack { .. }));
                    assert!(matches!(inner[2], MathNode::Symbol { ch: '}', class: Close }));
                }
                other => panic!("harus Row pembungkus, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
        let n2 = parse(r"\genfrac(){0pt}{}{a}{b}").unwrap();
        match n2 {
            MathNode::Row(items) => match &items[0] {
                MathNode::Row(inner) => {
                    assert!(matches!(inner[0], MathNode::Symbol { ch: '(', class: Open }));
                    assert!(matches!(inner[1], MathNode::Stack { .. }));
                    assert!(matches!(inner[2], MathNode::Symbol { ch: ')', class: Close }));
                }
                other => panic!("harus Row pembungkus, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn genfrac_missing_args_error() {
        for src in [r"\genfrac{[}{]}", r"\genfrac{[}{]}{0pt}", r"\genfrac{[}{]}{0pt}{0}{a}"] {
            let err = parse(src).unwrap_err();
            assert!(err.message.contains("argumen hilang"), "{src}: {err}");
            assert!(err.position.is_some());
        }
    }

    #[test]
    fn genfrac_multichar_delim_error() {
        let err = parse(r"\genfrac{ab}{)}{0pt}{}{a}{b}").unwrap_err();
        assert!(err.message.contains("satu karakter"), "err = {err}");
    }

    // ------------------------------------------------------------------
    // \xrightarrow / \xleftarrow (v1.0.5)
    // ------------------------------------------------------------------

    /// Bongkar node panah extensible -> (char panah, sub, sup).
    fn xarrow_of(src: &str) -> (char, Option<Box<MathNode>>, Option<Box<MathNode>>) {
        let n = parse(src).unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Style { display, body } => {
                    assert!(display, "{src} harus paksa display (limits)");
                    match &**body {
                        MathNode::Limits { base, sub, sup } => match &**base {
                            MathNode::Symbol { ch, class } => {
                                assert_eq!(*class, SymbolClass::Relation, "{src}");
                                (*ch, sub.clone(), sup.clone())
                            }
                            other => panic!("{src} base -> {other:?}"),
                        },
                        other => panic!("{src} -> {other:?}"),
                    }
                }
                other => panic!("{src} -> {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn xrightarrow_above_only() {
        let (ch, sub, sup) = xarrow_of(r"\xrightarrow{f}");
        assert_eq!(ch, '→');
        assert!(sub.is_none(), "tanpa [..] = tanpa below");
        let sup = sup.expect("above harus ada");
        assert!(matches!(*sup, MathNode::Row(ref r)
            if matches!(r[0], MathNode::Symbol { ch: 'f', .. })));
    }

    #[test]
    fn xleftarrow_base() {
        let (ch, sub, sup) = xarrow_of(r"\xleftarrow{f}");
        assert_eq!(ch, '←');
        assert!(sub.is_none() && sup.is_some());
    }

    #[test]
    fn xarrow_both_args() {
        let (ch, sub, sup) = xarrow_of(r"\xrightarrow[g]{f}");
        assert_eq!(ch, '→');
        let sub = sub.expect("below harus ada");
        let sup = sup.expect("above harus ada");
        assert!(matches!(*sub, MathNode::Row(ref r)
            if matches!(r[0], MathNode::Symbol { ch: 'g', .. })));
        assert!(matches!(*sup, MathNode::Row(ref r)
            if matches!(r[0], MathNode::Symbol { ch: 'f', .. })));
    }

    #[test]
    fn xarrow_empty_args() {
        // [] kosong & {} kosong — tanpa script sama sekali
        let (_, sub, sup) = xarrow_of(r"\xrightarrow[]{f}");
        assert!(sub.is_none(), "[] kosong = tanpa below");
        assert!(sup.is_some());
        let (_, sub, sup) = xarrow_of(r"\xrightarrow[]{}");
        assert!(sub.is_none() && sup.is_none(), "kedua argumen kosong");
    }

    #[test]
    fn xarrow_bracket_arg_full_grammar() {
        // isi [..] diparse penuh (bukan char mentah): frac dikenali
        let (ch, sub, _) = xarrow_of(r"\xrightarrow[\frac{1}{2}]{x}");
        assert_eq!(ch, '→');
        let sub = sub.expect("below harus ada");
        assert!(matches!(*sub, MathNode::Row(ref r)
            if matches!(r[0], MathNode::Frac { .. })));
    }

    #[test]
    fn xarrow_missing_required_arg_error() {
        let err = parse(r"\xrightarrow").unwrap_err();
        assert!(err.message.contains("argumen hilang"), "err = {err}");
        let err2 = parse(r"\xrightarrow[f]").unwrap_err();
        assert!(err2.message.contains("argumen hilang"), "err2 = {err2}");
        // [ tanpa penutup
        let err3 = parse(r"\xrightarrow[f").unwrap_err();
        assert!(err3.message.contains("']' tidak ditemukan"), "err3 = {err3}");
    }

    // ------------------------------------------------------------------
    // \smash (v1.0.5) — pass-through
    // ------------------------------------------------------------------

    #[test]
    fn smash_passthrough_body() {
        // body dari grup {} dibungkus Row oleh parse_arg — identik dengan
        // parse grup polos "{x^2}"
        let body = parse("{x^2}").unwrap();
        for src in [
            r"\smash{x^2}",
            r"\smash[t]{x^2}",
            r"\smash[b]{x^2}",
            r"\smash[tb]{x^2}",
            r"\smash[]{x^2}",
        ] {
            let n = parse(src).unwrap_or_else(|e| panic!("{src}: {e}"));
            assert_eq!(n, body, "{src} harus pass-through body");
        }
    }

    // ------------------------------------------------------------------
    // Layout smoke v1.0.5: genfrac / xarrow / smash lewat pipeline penuh
    // ------------------------------------------------------------------

    #[test]
    fn genfrac_layout_bar_and_barless() {
        let font = crate::glyphfont::MathFont::builtin_only();
        // rule default -> 1 bar; delim [ ]
        let with_bar = parse(r"\genfrac{[}{]}{}{}{a}{b}").unwrap();
        let lw = crate::layout::layout(&with_bar, &font, crate::DEFAULT_FONT_SIZE);
        assert!(lw.glyph_count() >= 3, "a b + delim = >= 3 glyph");
        let rules = lw
            .elems
            .iter()
            .filter(|e| matches!(e, crate::layout::LayoutElem::Rule { .. }))
            .count();
        assert_eq!(rules, 1, "genfrac default = 1 bar");
        // rule 0 -> tanpa bar sama sekali
        let barless = parse(r"\genfrac{}{}{0pt}{}{a}{b}").unwrap();
        let lb = crate::layout::layout(&barless, &font, crate::DEFAULT_FONT_SIZE);
        let rules2 = lb
            .elems
            .iter()
            .filter(|e| matches!(e, crate::layout::LayoutElem::Rule { .. }))
            .count();
        assert_eq!(rules2, 0, "genfrac rule 0 = tanpa bar");
        assert_eq!(lb.glyph_count(), 2);
    }

    #[test]
    fn xarrow_layout_scripts_above_below() {
        let font = crate::glyphfont::MathFont::builtin_only();
        let node = parse(r"\xrightarrow[g]{f}").unwrap();
        let l = crate::layout::layout(&node, &font, crate::DEFAULT_FONT_SIZE);
        let glyphs: Vec<(char, f32)> = l
            .elems
            .iter()
            .filter_map(|e| match e {
                crate::layout::LayoutElem::Glyph { ch, y, .. } => Some((*ch, *y)),
                _ => None,
            })
            .collect();
        let arrow_y = glyphs.iter().find(|g| g.0 == '→').expect("panah ada").1;
        let f_y = glyphs.iter().find(|g| g.0 == 'f').expect("above ada").1;
        let g_y = glyphs.iter().find(|g| g.0 == 'g').expect("below ada").1;
        assert!(f_y > arrow_y, "above di atas panah: {glyphs:?}");
        assert!(g_y < arrow_y, "below di bawah panah: {glyphs:?}");
        // di text style tetap atas/bawah (Style{display:true} paksa limits)
        let n2 = parse(r"\textstyle \xrightarrow[g]{f}").unwrap();
        let l2 = crate::layout::layout(&n2, &font, crate::DEFAULT_FONT_SIZE);
        let glyphs2: Vec<(char, f32)> = l2
            .elems
            .iter()
            .filter_map(|e| match e {
                crate::layout::LayoutElem::Glyph { ch, y, .. } => Some((*ch, *y)),
                _ => None,
            })
            .collect();
        let arrow_y2 = glyphs2.iter().find(|g| g.0 == '→').expect("panah ada").1;
        let f_y2 = glyphs2.iter().find(|g| g.0 == 'f').expect("above ada").1;
        let g_y2 = glyphs2.iter().find(|g| g.0 == 'g').expect("below ada").1;
        assert!(f_y2 > arrow_y2 && g_y2 < arrow_y2, "{glyphs2:?}");
        // \xleftarrow juga ter-layout
        let l3 = crate::layout::layout(
            &parse(r"\xleftarrow[g]{f}").unwrap(),
            &font,
            crate::DEFAULT_FONT_SIZE,
        );
        assert!(l3.glyph_count() == 3 && l3.width > 0.0);
    }

    #[test]
    fn smash_layout_renders_body() {
        let font = crate::glyphfont::MathFont::builtin_only();
        let n = parse(r"\smash{ab}").unwrap();
        let l = crate::layout::layout(&n, &font, crate::DEFAULT_FONT_SIZE);
        let plain =
            crate::layout::layout(&parse("{ab}").unwrap(), &font, crate::DEFAULT_FONT_SIZE);
        assert_eq!(l, plain, "smash pass-through = layout identik dengan body");
        assert_eq!(l.glyph_count(), 2);
    }
}
