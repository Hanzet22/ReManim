//! Parser LaTeX (subset) -> [`MathNode`] — KaTeX juga lewat sini.
//! Dokumen lengkap subset: lihat `docs/COVERAGE.md`; struktur modul
//! (dipecah dari satu file — perilaku tidak berubah): `error`, `commands`
//! (KNOWN_COMMANDS), `lexer` (Tok+tokenize), `parser` (Parser core),
//! `envs` (parse_matrix/align), `command` (command_node/accent_arg),
//! `helpers` (mark_*/attach/spacing), `symbols` (symbol_map 150+), `tests`.

mod command;
mod commands;
mod envs;
mod error;
mod helpers;
mod lexer;
mod parser;
mod symbols;

#[cfg(test)]
mod tests;

pub use commands::KNOWN_COMMANDS;
pub use error::LatexError;
use crate::node::MathNode;
use lexer::tokenize;
use parser::Parser;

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
