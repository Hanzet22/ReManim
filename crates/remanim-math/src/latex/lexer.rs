//! Tokenizer LaTeX-subset.

use super::error::LatexError;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Tok {
    Char(char),
    Command(String),
    Open,
    Close,
    Sup,
    Sub,
}

/// Error parse LaTeX terstruktur (posisi = index karakter sumber).

pub(super) fn tokenize(src: &str) -> Result<(Vec<Tok>, Vec<usize>), LatexError> {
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
