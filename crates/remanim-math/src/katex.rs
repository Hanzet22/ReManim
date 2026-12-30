//! KaTeX error & warning gaya KaTeX.
//!
//! Sintaks KaTeX = subset LaTeX (parser [`crate::latex`] yang sama),
//! tetapi lapisan ini menambahkan:
//! - error terstruktur dengan `kind`, `command`, `position`
//! - saran perintah (edit distance kecil) — padanan pesan
//!   `UnsupportedCommand: ... Did you mean ...?`
//! - saran nama environment tidak dikenal (`UnknownEnvironment`)
//! - warning (double superscript / subscript dsb) — padanan log warning
//!   KaTeX.
//! - `validate_katex` — mode ketat: error granular
//!   (UnknownCommand, UnknownEnvironment, UnmatchedLeftRight,
//!   DoubleSuperscript, UnterminatedGroup, InvalidDelimSize,
//!   MathModeOnly, TextModeOnly).

use crate::latex::{parse_diagnostics, KNOWN_COMMANDS};
use crate::node::MathNode;

/// Jenis error gaya KaTeX.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KaTeXErrorKind {
    /// Perintah dikenal tapi belum didukung (dengan saran).
    UnsupportedCommand,
    /// Perintah tidak ada di kamus sama sekali.
    UnknownCommand,
    /// Environment `\begin{...}` tidak dikenal (dengan saran nama mirip).
    UnknownEnvironment,
    /// `\left` tanpa `\right` (atau `\right` tanpa `\left`).
    UnmatchedLeftRight,
    /// Kurung kurawal tidak seimbang.
    UnbalancedBrace,
    /// Grup/environment dibuka tapi tidak pernah ditutup.
    UnterminatedGroup,
    /// Argumen hilang / tidak terduga.
    InvalidArgument,
    /// Input berakhir di tengah struktur.
    UnexpectedEOF,
    /// Dua superscript/subscript beruntun pada base yang sama.
    DoubleSuperscript,
    /// Ukuran delimiter tidak valid (`\big 2`, `\left` tanpa delimiter).
    InvalidDelimSize,
    /// Perintah math dipakai di dalam `\text{}`.
    MathModeOnly,
    /// Perintah text dipakai di dalam `\text{}` (nested).
    TextModeOnly,
    /// Lainnya.
    ParseError,
}

/// Error parse gaya KaTeX.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KaTeXError {
    pub kind: KaTeXErrorKind,
    /// Perintah yang bermasalah, bila ada.
    pub command: Option<String>,
    pub message: String,
    /// Posisi karakter dalam sumber, bila diketahui.
    pub position: Option<usize>,
    /// Saran perintah mirip (padanan "Did you mean ...?").
    pub suggestions: Vec<String>,
}

impl std::fmt::Display for KaTeXError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)?;
        if let Some(cmd) = &self.command {
            write!(f, " at \\{cmd}")?;
        }
        if let Some(pos) = self.position {
            write!(f, " (posisi {pos})")?;
        }
        if !self.suggestions.is_empty() {
            write!(f, "; mungkin maksudmu: {}?", self.suggestions.join(", "))?;
        }
        Ok(())
    }
}

/// Warning parse (gaya log KaTeX).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KaTeXWarning {
    pub message: String,
    pub position: Option<usize>,
}

/// Jarak edit Levenshtein dengan batas cepat (untuk saran perintah).
fn edit_distance(a: &str, b: &str, cap: usize) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > cap {
        return cap + 1;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// Saran perintah untuk input yang tidak dikenal.
fn suggest(bad: &str) -> Vec<String> {
    let mut scored: Vec<(usize, &str)> = KNOWN_COMMANDS
        .iter()
        .map(|c| (edit_distance(bad, c, 3), *c))
        .filter(|(d, _)| *d <= 2)
        .collect();
    scored.sort_by_key(|(d, _)| *d);
    scored
        .into_iter()
        .take(3)
        .map(|(_, c)| c.to_string())
        .collect()
}

/// Saran nama environment untuk `\begin{...}` yang tidak dikenal
/// (padanan KaTeX "Unknown environment: ... Did you mean ...?").
fn suggest_env(bad: &str) -> Vec<String> {
    let mut scored: Vec<(usize, &str)> = crate::latex::KNOWN_ENVIRONMENTS
        .iter()
        .map(|c| (edit_distance(bad, c, 3), *c))
        .filter(|(d, _)| *d <= 2)
        .collect();
    scored.sort_by_key(|(d, _)| *d);
    scored
        .into_iter()
        .take(3)
        .map(|(_, c)| c.to_string())
        .collect()
}

fn classify(e: &crate::latex::LatexError) -> (KaTeXErrorKind, Vec<String>) {
    let msg = &e.message;
    // environment tidak dikenal -> UnknownEnvironment + saran nama env.
    // Cek ini sebelum cabang perintah umum di bawah.
    if msg.contains("environment") && msg.contains("belum didukung") {
        let suggestions = e
            .command
            .as_deref()
            .map(suggest_env)
            .unwrap_or_default();
        return (KaTeXErrorKind::UnknownEnvironment, suggestions);
    }
    if let Some(cmd) = &e.command {
        if msg.contains("belum didukung") {
            let suggestions = suggest(cmd);
            // typo dengan saran -> UnsupportedCommand; tanpa saran ->
            // benar-benar tidak dikenal -> UnknownCommand
            if suggestions.is_empty() {
                return (KaTeXErrorKind::UnknownCommand, Vec::new());
            }
            return (KaTeXErrorKind::UnsupportedCommand, suggestions);
        }
    }
    if msg.contains("group '{' belum ditutup") || msg.contains("tidak dipasangkan") {
        return (KaTeXErrorKind::UnbalancedBrace, Vec::new());
    }
    if msg.contains("environment tidak ditutup") {
        return (KaTeXErrorKind::UnterminatedGroup, Vec::new());
    }
    if msg.contains("argumen hilang")
        || msg.contains("tanpa node dasar")
        || msg.contains("tidak terduga sebagai argumen")
    {
        return (KaTeXErrorKind::InvalidArgument, Vec::new());
    }
    if msg.contains("di akhir string") {
        return (KaTeXErrorKind::UnexpectedEOF, Vec::new());
    }
    (KaTeXErrorKind::ParseError, Vec::new())
}

/// LatexError -> KaTeXError dengan awalan pesan sesuai kind.
fn to_katex_error(e: crate::latex::LatexError) -> KaTeXError {
    let (kind, suggestions) = classify(&e);
    let message = match kind {
        KaTeXErrorKind::UnsupportedCommand | KaTeXErrorKind::UnknownCommand => {
            format!("UnsupportedCommand: {}", e.message)
        }
        KaTeXErrorKind::UnknownEnvironment => format!("UnknownEnvironment: {}", e.message),
        _ => e.message,
    };
    KaTeXError {
        kind,
        command: e.command,
        message,
        position: e.position,
        suggestions,
    }
}

/// Parse KaTeX -> MathNode dengan error terstruktur.
pub fn parse(src: &str) -> Result<MathNode, KaTeXError> {
    parse_with_warnings(src).map(|(n, _)| n)
}

/// Parse KaTeX + warning (padanan KaTeX `throwOnError: false` + log).
pub fn parse_with_warnings(src: &str) -> Result<(MathNode, Vec<KaTeXWarning>), KaTeXError> {
    match parse_diagnostics(src) {
        Ok((node, warns)) => Ok((
            node,
            warns
                .into_iter()
                .map(|w| KaTeXWarning {
                    message: w,
                    position: None,
                })
                .collect(),
        )),
        Err(e) => Err(to_katex_error(e)),
    }
}

/// Perintah delimiter untuk pengecekan `\big`-family / `\left` /
/// `\right` / `\middle` di [`validate_katex`].
const DELIM_COMMANDS: &[&str] = &[
    ".", "|", "{", "}", "/", "langle", "rangle", "lfloor", "rfloor", "lceil", "rceil", "vert",
    "Vert",
];

fn is_delim_char(c: char) -> bool {
    // '.' = delimiter kosong (\left. .. \right.)
    matches!(c, '(' | ')' | '[' | ']' | '{' | '}' | '|' | '/' | '<' | '>' | '.' | '〈' | '〉' | '⌊' | '⌋' | '⌈' | '⌉')
}

/// Perintah yang hanya valid di math mode (tidak boleh di dalam
/// `\text{}`) — pengecekan [`validate_katex`].
const MATH_ONLY_COMMANDS: &[&str] = &[
    "frac", "dfrac", "tfrac", "cfrac", "binom", "dbinom", "tbinom", "choose", "sqrt", "begin",
    "end", "overbrace", "underbrace", "overline", "underline", "overset", "underset", "stackrel",
    "substack", "displaystyle", "textstyle", "phantom", "hphantom", "not", "middle", "left",
    "right", "sum", "prod", "coprod", "int", "iint", "iiint", "oint", "bigcup", "bigcap",
    "bigoplus", "bigotimes", "bigvee", "bigwedge", "bigodot", "biguplus", "bigsqcup", "lim",
    "max", "min", "sup", "inf", "boxed", "pmod", "bmod",
    // --- perintah struktural baru v1.0.5 ---
    "genfrac", "xrightarrow", "xleftarrow", "smash",
];

/// Validasi ketat gaya KaTeX: source harus parse bersih TANPA warning
/// dan tanpa pelanggaran mode/delimiter. Padanan KaTeX dengan
/// `throwOnError: true`.
pub fn validate_katex(src: &str) -> Result<(), KaTeXError> {
    // 1. parse dasar
    let (_, warns) = parse_diagnostics(src).map_err(to_katex_error)?;
    // 2. warning double script -> error ketat
    for w in &warns {
        if w.contains("superscript") || w.contains("subscript") {
            return Err(KaTeXError {
                kind: KaTeXErrorKind::DoubleSuperscript,
                command: None,
                message: w.clone(),
                position: None,
                suggestions: Vec::new(),
            });
        }
    }
    // 3. scan token: delimiter & mode
    let (tokens, positions) = crate::latex::tokenize(src)
        .expect("tokenize tidak mungkin gagal setelah parse sukses");
    for (i, t) in tokens.iter().enumerate() {
        let pos = positions.get(i).copied();
        match t {
            // delimiter size: \big-family / left / right / middle harus
            // diikuti delimiter valid
            crate::latex::Tok::Command(cmd)
                if matches!(
                    cmd.as_str(),
                    "big"
                        | "Big"
                        | "bigg"
                        | "Bigg"
                        | "bigl"
                        | "bigr"
                        | "Bigl"
                        | "Bigr"
                        | "biggl"
                        | "biggr"
                        | "Biggl"
                        | "Biggr"
                        | "bigm"
                        | "Bigm"
                        | "biggm"
                        | "Biggm"
                        | "left"
                        | "right"
                        | "middle"
                ) =>
            {
                let ok = match tokens.get(i + 1) {
                    None => false,
                    Some(crate::latex::Tok::Char(c)) => is_delim_char(*c),
                    Some(crate::latex::Tok::Command(d)) => DELIM_COMMANDS.contains(&d.as_str()),
                    _ => false,
                };
                if !ok {
                    return Err(KaTeXError {
                        kind: KaTeXErrorKind::InvalidDelimSize,
                        command: Some(cmd.clone()),
                        message: format!(
                            "InvalidDelimSize: delimiter tidak valid setelah \\{cmd}"
                        ),
                        position: pos,
                        suggestions: Vec::new(),
                    });
                }
            }
            _ => {}
        }
    }
    // 4. mode check: math-only / nested \text di dalam \text{}
    let mut text_depth = 0usize;
    for (i, t) in tokens.iter().enumerate() {
        let pos = positions.get(i).copied();
        match t {
            crate::latex::Tok::Command(cmd) if cmd == "text" => {
                if text_depth > 0 {
                    return Err(KaTeXError {
                        kind: KaTeXErrorKind::TextModeOnly,
                        command: Some("text".into()),
                        message: "TextModeOnly: \\text tidak boleh di dalam \\text".into(),
                        position: pos,
                        suggestions: Vec::new(),
                    });
                }
                // \text{...} — depth naik hanya bila argumennya grup
                if matches!(tokens.get(i + 1), Some(crate::latex::Tok::Open)) {
                    text_depth += 1;
                }
            }
            crate::latex::Tok::Command(cmd)
                if text_depth > 0 && MATH_ONLY_COMMANDS.contains(&cmd.as_str()) =>
            {
                return Err(KaTeXError {
                    kind: KaTeXErrorKind::MathModeOnly,
                    command: Some(cmd.clone()),
                    message: format!(
                        "MathModeOnly: \\{cmd} hanya valid di math mode (di dalam \\text)"
                    ),
                    position: pos,
                    suggestions: Vec::new(),
                });
            }
            crate::latex::Tok::Sup | crate::latex::Tok::Sub if text_depth > 0 => {
                return Err(KaTeXError {
                    kind: KaTeXErrorKind::MathModeOnly,
                    command: None,
                    message: "MathModeOnly: '^'/'_' hanya valid di math mode (di dalam \\text)"
                        .into(),
                    position: pos,
                    suggestions: Vec::new(),
                });
            }
            crate::latex::Tok::Close if text_depth > 0 => {
                text_depth -= 1;
            }
            _ => {}
        }
    }
    // 5. keseimbangan \left..\right — \right tanpa \left, atau \left
    //    yang tidak pernah ditutup \right
    let mut lr_depth = 0usize;
    for (i, t) in tokens.iter().enumerate() {
        let pos = positions.get(i).copied();
        match t {
            crate::latex::Tok::Command(c) if c == "left" => lr_depth += 1,
            crate::latex::Tok::Command(c) if c == "right" => {
                if lr_depth == 0 {
                    return Err(KaTeXError {
                        kind: KaTeXErrorKind::UnmatchedLeftRight,
                        command: Some("right".into()),
                        message: "UnmatchedLeftRight: \\right tanpa \\left".into(),
                        position: pos,
                        suggestions: Vec::new(),
                    });
                }
                lr_depth -= 1;
            }
            _ => {}
        }
    }
    if lr_depth > 0 {
        return Err(KaTeXError {
            kind: KaTeXErrorKind::UnmatchedLeftRight,
            command: Some("left".into()),
            message: "UnmatchedLeftRight: \\left tanpa \\right".into(),
            position: None,
            suggestions: Vec::new(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_subset_parses() {
        let n = parse(r"\frac{1}{2} + \sqrt{x}").unwrap();
        assert!(matches!(n, MathNode::Row(_)));
    }

    #[test]
    fn unsupported_command_with_suggestion() {
        let err = parse(r"\frca{1}{2}").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::UnsupportedCommand);
        assert_eq!(err.command.as_deref(), Some("frca"));
        assert!(
            err.suggestions.contains(&"frac".to_string()),
            "saran harus memuat frac: {:?}",
            err.suggestions
        );
        let msg = err.to_string();
        assert!(msg.contains("mungkin maksudmu"), "msg = {msg}");
    }

    #[test]
    fn unbalanced_brace_kind() {
        let err = parse("{1").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::UnbalancedBrace, "err = {err}");
    }

    #[test]
    fn missing_argument_kind() {
        let err = parse(r"\frac{1}").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::InvalidArgument, "err = {err}");
    }

    #[test]
    fn double_superscript_warning() {
        let (node, warns) = parse_with_warnings("x^2^3").unwrap();
        assert!(matches!(node, MathNode::Row(_)));
        assert_eq!(warns.len(), 1, "warning double superscript");
        assert!(warns[0].message.contains("superscript"));
    }

    #[test]
    fn matrix_env_via_katex() {
        let n = parse(r"\begin{bmatrix} a & b \\ c & d \end{bmatrix}").unwrap();
        match n {
            MathNode::Row(items) => {
                assert!(matches!(items[0], MathNode::Matrix { .. }));
            }
            _ => panic!("harus Row"),
        }
    }

    #[test]
    fn edit_distance_sanity() {
        assert_eq!(edit_distance("frac", "frac", 3), 0);
        assert!(edit_distance("frca", "frac", 3) <= 2);
        assert!(edit_distance("xyz", "frac", 3) > 2);
    }

    // ------------------------------------------------------------------
    // validate_katex — error granular gaya KaTeX (v1.0.3)
    // ------------------------------------------------------------------

    #[test]
    fn validate_ok_for_valid_source() {
        for src in [
            r"x^2 + y^2 = z^2",
            r"\frac{1}{2} + \sqrt{b^2 - 4ac}",
            r"\begin{align} x &= 1 \\ y &= 2 \end{align}",
            r"\text{Halo dunia}",
            r"\sum_{i=0}^{n} x_i",
            r"\left(\frac{a}{b}\right)^2",
            r"\bigl|x\bigr|",
        ] {
            assert!(validate_katex(src).is_ok(), "harus valid: {src}");
        }
    }

    #[test]
    fn validate_unknown_command() {
        // typo dengan saran -> UnsupportedCommand
        let err = validate_katex(r"\frca{1}{2}").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::UnsupportedCommand);
        // perintah yang sama sekali tidak dikenal -> UnknownCommand
        let err2 = validate_katex(r"\zzzzqqq").unwrap_err();
        assert_eq!(err2.kind, KaTeXErrorKind::UnknownCommand, "err2 = {err2}");
        assert!(err2.suggestions.is_empty());
    }

    #[test]
    fn validate_double_superscript_is_error() {
        let err = validate_katex("x^2^3").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::DoubleSuperscript, "err = {err}");
        // parse biasa tetap lenient (warning saja)
        assert!(parse("x^2^3").is_ok());
    }

    #[test]
    fn validate_unterminated_group_env() {
        // environment dibuka tapi tidak ditutup
        let err = validate_katex(r"\begin{matrix} a & b").unwrap_err();
        assert_eq!(
            err.kind, KaTeXErrorKind::UnterminatedGroup,
            "err = {err}"
        );
    }

    #[test]
    fn validate_invalid_delim_size() {
        // \big diikuti angka — bukan delimiter
        let err = validate_katex(r"\big2").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::InvalidDelimSize, "err = {err}");
        assert_eq!(err.command.as_deref(), Some("big"));
        // \left tanpa delimiter sama sekali
        let err2 = validate_katex(r"\left x \right)").unwrap_err();
        assert_eq!(err2.kind, KaTeXErrorKind::InvalidDelimSize);
        // delimiter valid tetap OK
        assert!(validate_katex(r"\bigl( x \bigr)").is_ok());
        assert!(validate_katex(r"\left|x\right|").is_ok());
    }

    #[test]
    fn validate_math_mode_only() {
        // \frac di dalam \text
        let err = validate_katex(r"\text{\frac{1}{2}}").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::MathModeOnly, "err = {err}");
        assert_eq!(err.command.as_deref(), Some("frac"));
        // superscript di dalam \text
        let err2 = validate_katex(r"\text{a^2}").unwrap_err();
        assert_eq!(err2.kind, KaTeXErrorKind::MathModeOnly);
    }

    #[test]
    fn validate_text_mode_only() {
        // \text nested di dalam \text
        let err = validate_katex(r"\text{halo \text{dunia}}").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::TextModeOnly, "err = {err}");
    }

    #[test]
    fn validate_still_allows_font_cmds_in_text() {
        // \mathrm/\mathbf dsb. valid di dalam \text (KaTeX allowedInText)
        assert!(validate_katex(r"\text{\mathrm{ab}}").is_ok());
    }

    #[test]
    fn katex_parse_new_syntax_lenient() {
        // parse biasa (lenient) menerima sintaks baru
        assert!(parse(r"\dfrac{1}{2} + \overbrace{ab}^{n}").is_ok());
        assert!(parse(r"\lim_{x \to 0} \frac{\sin x}{x}").is_ok());
    }

    // ------------------------------------------------------------------
    // UnknownEnvironment — saran nama environment (v1.0.4)
    // ------------------------------------------------------------------

    #[test]
    fn unknown_env_suggests_similar() {
        // typo "matirx" -> saran "matrix"
        let err = parse(r"\begin{matirx} a \end{matirx}").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::UnknownEnvironment, "err = {err}");
        assert!(
            err.suggestions.contains(&"matrix".to_string()),
            "saran = {:?}",
            err.suggestions
        );
        assert!(err.message.contains("UnknownEnvironment"), "msg = {err}");
        // saran tampil di Display, bukan di field message
        assert!(err.to_string().contains("mungkin maksudmu"), "msg = {err}");
    }

    #[test]
    fn unknown_env_no_suggestion() {
        // nama sama sekali tidak mirip -> UnknownEnvironment tanpa saran
        let err = parse(r"\begin{zzzzzz} a \end{zzzzzz}").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::UnknownEnvironment, "err = {err}");
        assert!(err.suggestions.is_empty());
        // command = nama environment, bukan "begin"
        assert_eq!(err.command.as_deref(), Some("zzzzzz"));
    }

    // ------------------------------------------------------------------
    // UnmatchedLeftRight — \left / \right tidak berpasangan (v1.0.4)
    // ------------------------------------------------------------------

    #[test]
    fn unmatched_right_errors() {
        // \right tanpa \left (parse lenient lolos, validate ketat error)
        assert!(parse(r"x \right)").is_ok());
        let err = validate_katex(r"x \right)").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::UnmatchedLeftRight, "err = {err}");
        assert!(err.message.contains("right"));
    }

    #[test]
    fn unmatched_left_errors() {
        // \left yang tidak pernah ditutup \right
        let err = validate_katex(r"\left( x + y").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::UnmatchedLeftRight, "err = {err}");
        assert!(err.message.contains("left"));
    }

    #[test]
    fn matched_left_right_ok() {
        assert!(validate_katex(r"\left( \frac{a}{b} \right)").is_ok());
        // \left. / \right. tetap berpasangan
        assert!(validate_katex(r"\left. x \middle| y \right.").is_ok());
    }

    // ------------------------------------------------------------------
    // Warning double-subscript (v1.0.4)
    // ------------------------------------------------------------------

    #[test]
    fn double_subscript_warning() {
        let (_, warns) = parse_with_warnings("x_1_2").unwrap();
        assert!(
            warns.iter().any(|w| w.message.contains("subscript")),
            "warnings = {warns:?}"
        );
        // mode ketat: warning jadi error
        let err = validate_katex("x_1_2").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::DoubleSuperscript, "err = {err}");
        assert!(err.message.contains("subscript"));
    }

    // ------------------------------------------------------------------
    // Sintaks & simbol baru v1.0.4 lewat jalur KaTeX
    // ------------------------------------------------------------------

    #[test]
    fn validate_accepts_new_symbols_and_commands() {
        for src in [
            r"\top \bot \therefore \because",
            r"\bigvee_{i=1}^{n} x_i \bigwedge_{j=1}^{m} y_j",
            r"\boxed{E = mc^2}",
            r"a \equiv b \pmod{p}",
            r"\begin{pmatrix} \oslash & \boxplus \\ \circledast & \intercal \end{pmatrix}",
            r"\left\{ x \mid x > 0 \right\}",
            r"\leqslant \subsetneq \varnothing \dashrightarrow",
        ] {
            assert!(validate_katex(src).is_ok(), "harus valid: {src}");
        }
    }

    #[test]
    fn validate_boxed_and_pmod_are_math_only() {
        let err = validate_katex(r"\text{a \boxed{b}}").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::MathModeOnly, "err = {err}");
        assert_eq!(err.command.as_deref(), Some("boxed"));
        let err2 = validate_katex(r"\text{a \pmod{2}}").unwrap_err();
        assert_eq!(err2.kind, KaTeXErrorKind::MathModeOnly, "err2 = {err2}");
    }

    // ------------------------------------------------------------------
    // Perintah struktural v1.0.5: genfrac / xrightarrow / xleftarrow /
    // smash lewat jalur KaTeX
    // ------------------------------------------------------------------

    #[test]
    fn validate_accepts_genfrac_xarrow_smash() {
        for src in [
            r"\genfrac{(}{)}{0pt}{0}{a}{b}",
            r"\genfrac{}{}{}{}{1}{2}",
            r"A \xrightarrow{f} B",
            r"A \xrightarrow[k]{f} B",
            r"\xleftarrow[g]{f}",
            r"\xrightarrow[]{}",
            r"\smash{x^2}",
            r"\smash[tb]{a + b}",
        ] {
            assert!(validate_katex(src).is_ok(), "harus valid: {src}");
            let (_, warns) = parse_with_warnings(src).unwrap();
            assert!(warns.is_empty(), "tanpa warning: {src}");
        }
    }

    #[test]
    fn validate_genfrac_xarrow_smash_math_only() {
        for (src, cmd) in [
            (r"\text{a \genfrac{}{}{0pt}{}{b}{c}}", "genfrac"),
            (r"\text{a \xrightarrow{f}}", "xrightarrow"),
            (r"\text{a \xleftarrow{f}}", "xleftarrow"),
            (r"\text{a \smash{b}}", "smash"),
        ] {
            let err = validate_katex(src).unwrap_err();
            assert_eq!(err.kind, KaTeXErrorKind::MathModeOnly, "{src}: {err}");
            assert_eq!(err.command.as_deref(), Some(cmd));
        }
    }

    #[test]
    fn xarrow_optional_arg_grammar_not_misclassified() {
        // grammar [..]{..} tidak boleh tersangkut pengecekan delimiter /
        // unterminated group — argumen hilang = InvalidArgument
        let err = validate_katex(r"\xrightarrow").unwrap_err();
        assert_eq!(err.kind, KaTeXErrorKind::InvalidArgument, "err = {err}");
        let err2 = validate_katex(r"\genfrac{[}{]}{0pt}").unwrap_err();
        assert_eq!(err2.kind, KaTeXErrorKind::InvalidArgument, "err2 = {err2}");
    }
}
