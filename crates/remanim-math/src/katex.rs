//! KaTeX error & warning gaya KaTeX.
//!
//! Sintaks KaTeX = subset LaTeX (parser [`crate::latex`] yang sama),
//! tetapi lapisan ini menambahkan:
//! - error terstruktur dengan `kind`, `command`, `position`
//! - saran perintah (edit distance kecil) — padanan pesan
//!   `UnsupportedCommand: ... Did you mean ...?`
//! - warning (double superscript dsb) — padanan log warning KaTeX.

use crate::latex::{parse_diagnostics, KNOWN_COMMANDS};
use crate::node::MathNode;

/// Jenis error gaya KaTeX.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KaTeXErrorKind {
    /// Perintah tidak dikenal.
    UnsupportedCommand,
    /// Kurung kurawal tidak seimbang.
    UnbalancedBrace,
    /// Argumen hilang / tidak terduga.
    InvalidArgument,
    /// Input berakhir di tengah struktur.
    UnexpectedEOF,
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
    /// Saran perintah mirip (padanan "Did you mean ...").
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

fn classify(e: &crate::latex::LatexError) -> (KaTeXErrorKind, Vec<String>) {
    let msg = &e.message;
    if let Some(cmd) = &e.command {
        if msg.contains("belum didukung") {
            return (KaTeXErrorKind::UnsupportedCommand, suggest(cmd));
        }
    }
    if msg.contains("belum ditutup") || msg.contains("tidak dipasangkan") {
        return (KaTeXErrorKind::UnbalancedBrace, Vec::new());
    }
    if msg.contains("argumen hilang")
        || msg.contains("tanpa node dasar")
        || msg.contains("tidak terduga sebagai argumen")
    {
        return (KaTeXErrorKind::InvalidArgument, Vec::new());
    }
    if msg.contains("di akhir string") || msg.contains("environment tidak ditutup") {
        return (KaTeXErrorKind::UnexpectedEOF, Vec::new());
    }
    (KaTeXErrorKind::ParseError, Vec::new())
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
        Err(e) => {
            let (kind, suggestions) = classify(&e);
            Err(KaTeXError {
                kind,
                command: e.command,
                message: match kind {
                    KaTeXErrorKind::UnsupportedCommand => {
                        format!("UnsupportedCommand: {}", e.message)
                    }
                    _ => e.message,
                },
                position: e.position,
                suggestions,
            })
        }
    }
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
    fn suggestions_cover_new_commands() {
        // salah ketik command baru tetap dapat saran
        for (bad, want) in [
            ("overbracee", "overbrace"),
            ("underbrac", "underbrace"),
            ("operatornamee", "operatorname"),
            ("boxd", "boxed"),
            ("phantomm", "phantom"),
            ("mathcall", "mathcal"),
        ] {
            let err = parse(&format!("\\{bad}")).unwrap_err();
            assert_eq!(err.kind, KaTeXErrorKind::UnsupportedCommand, "{bad}");
            assert!(
                err.suggestions.iter().any(|s| s == want),
                "\\{bad} harus menyarankan {want}: {:?}",
                err.suggestions
            );
        }
        // command baru dikenali parser
        assert!(parse(r"\overbrace{a+b}^{c}").is_ok());
        assert!(parse(r"\boxed{x}").is_ok());
    }

    #[test]
    fn edit_distance_sanity() {
        assert_eq!(edit_distance("frac", "frac", 3), 0);
        assert!(edit_distance("frca", "frac", 3) <= 2);
        assert!(edit_distance("xyz", "frac", 3) > 2);
    }
}
