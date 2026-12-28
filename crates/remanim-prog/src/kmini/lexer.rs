//! Lexer (tokenizer) kmini — mengubah source K-subset menjadi deretan token.
//!
//! Aturan leksikal:
//! - Angka: `123`, `1.5`, `.5` (tanpa notasi ilmiah; bilangan negatif ditulis
//!   lewat monadik `-`, mis. `-5`).
//! - Nama: huruf lalu alnum (`a`, `sum2`). Case-sensitive. Nama TIDAK boleh
//!   diawali `_` (karakter itu adalah primitif abs).
//! - String literal: `"abc"` dengan escape `\"`, `\\`, `\n`, `\t`.
//! - Primitif simbol: `+ - * % | & < > = , ~ _ # !` plus gabungan dua karakter
//!   `<= >= !=` (dicek lebih dulu sebelum simbol tunggal).
//! - Adverb: `'` (each), `/` (fold), `\` (scan).
//! - `:` assignment, `(` `)` grouping/list, `;` pemisah, newline pemisah
//!   statement.
//! - **Komentar tidak didukung** (disengaja): `/` sudah dipakai sebagai adverb
//!   fold, jadi `/toko` bukan komentar — ini menghindari ambiguitas.
//!
//! Posisi error dilaporkan sebagai indeks karakter (0-based) dalam source.

use std::fmt;

/// Kode primitif (verb) — makna monadik/diadiknya ditentukan VM (lihat vm.rs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prim {
    /// `+` dyadik tambah (monadik tidak didukung di kmini).
    Add,
    /// `-` dyadik kurang / monadik negasi.
    Sub,
    /// `*` dyadik kali / monadik first (ambil elemen pertama).
    Mul,
    /// `%` dyadik bagi float / monadik reciproke (1/x).
    Div,
    /// `!` dyadik modulo (x!y = y mod x, ala K) / monadik enumerate (!n = 0..n-1).
    Mod,
    /// `|` dyadik max / monadik reverse list.
    Max,
    /// `&` dyadik min (monadik tidak didukung di kmini).
    Min,
    /// `<` dyadik kurang-dari.
    Less,
    /// `>` dyadik lebih-dari.
    More,
    /// `=` dyadik sama-dengan.
    Eq,
    /// `!=` dyadik tidak-sama-dengan.
    NotEq,
    /// `<=` dyadik kurang-sama-dengan.
    LEq,
    /// `>=` dyadik lebih-sama-dengan.
    GEq,
    /// `,` dyadik concat / monadik enlist.
    Cat,
    /// `~` monadik not (dyadik tidak didukung).
    Not,
    /// `_` monadik abs (dyadik tidak didukung).
    Abs,
    /// `#` monadik count / dyadik take (n#y).
    Count,
}

impl Prim {
    /// Simbol sumber primitif ini (untuk pesan error & disassembler).
    pub fn symbol(&self) -> &'static str {
        match self {
            Prim::Add => "+",
            Prim::Sub => "-",
            Prim::Mul => "*",
            Prim::Div => "%",
            Prim::Mod => "!",
            Prim::Max => "|",
            Prim::Min => "&",
            Prim::Less => "<",
            Prim::More => ">",
            Prim::Eq => "=",
            Prim::NotEq => "!=",
            Prim::LEq => "<=",
            Prim::GEq => ">=",
            Prim::Cat => ",",
            Prim::Not => "~",
            Prim::Abs => "_",
            Prim::Count => "#",
        }
    }
}

/// Adverb yang memodifikasi verb di kirinya.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adverb {
    /// `'` each — terapkan verb ke tiap elemen.
    Each,
    /// `/` fold KIRI (bukan fold kanan; didokumentasikan di mod.rs).
    Fold,
    /// `\` prefix-scan fold kiri.
    Scan,
}

impl Adverb {
    /// Simbol sumber adverb ini.
    pub fn symbol(&self) -> &'static str {
        match self {
            Adverb::Each => "'",
            Adverb::Fold => "/",
            Adverb::Scan => "\\",
        }
    }
}

/// Satu token leksikal.
#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    /// Literal angka (disimpan sebagai f64).
    Num(f64),
    /// Identifier.
    Name(String),
    /// String literal `"..."` (isi sudah di-unescape).
    Str(String),
    /// Primitif simbol.
    Prim(Prim),
    /// Adverb.
    Adverb(Adverb),
    /// `:` assignment.
    Colon,
    /// `(` pembuka grouping/list.
    LParen,
    /// `)` penutup.
    RParen,
    /// `;` pemisah statement / item list.
    Semi,
    /// Newline — pemisah statement (ekspresi harus satu baris).
    Newline,
}

/// Token beserta posisi karakter awalnya dalam source.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub pos: usize,
}

/// Error leksikal: pesan + posisi karakter.
#[derive(Debug, Clone, PartialEq)]
pub struct LexError {
    pub pos: usize,
    pub msg: String,
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "di posisi {}: {}", self.pos, self.msg)
    }
}

/// Tokenize seluruh source. Newline di-emit sebagai token `Tok::Newline`
/// (pemisah statement); spasi/tab/CR diabaikan.
pub fn lex(src: &str) -> Result<Vec<Token>, LexError> {
    let mut out = Vec::new();
    // Posisi token = indeks karakter (0-based) dalam source, bukan byte offset.
    let char_list: Vec<char> = src.chars().collect();
    let n = char_list.len();
    let mut i = 0usize;
    while i < n {
        let c = char_list[i];
        let pos = i;
        match c {
            ' ' | '\t' | '\r' => {
                i += 1;
            }
            '\n' => {
                out.push(Token { tok: Tok::Newline, pos });
                i += 1;
            }
            '0'..='9' | '.' => {
                let (v, ni) = lex_number(&char_list, i)?;
                out.push(Token { tok: Tok::Num(v), pos });
                i = ni;
            }
            '"' => {
                let (s, ni) = lex_string(&char_list, i)?;
                out.push(Token { tok: Tok::Str(s), pos });
                i = ni;
            }
            c if c.is_ascii_alphabetic() => {
                let start = i;
                let mut j = i + 1;
                while j < n && (char_list[j].is_ascii_alphanumeric()) {
                    j += 1;
                }
                let name: String = char_list[start..j].iter().collect();
                out.push(Token { tok: Tok::Name(name), pos });
                i = j;
            }
            _ => {
                // Simbol dua karakter dulu (<=, >=, !=), baru satu karakter.
                let two: String = char_list[i..(i + 2).min(n)].iter().collect();
                if let Some(p) = match two.as_str() {
                    "<=" => Some(Prim::LEq),
                    ">=" => Some(Prim::GEq),
                    "!=" => Some(Prim::NotEq),
                    _ => None,
                } {
                    out.push(Token { tok: Tok::Prim(p), pos });
                    i += 2;
                    continue;
                }
                if let Some(p) = match c {
                    '+' => Some(Prim::Add),
                    '-' => Some(Prim::Sub),
                    '*' => Some(Prim::Mul),
                    '%' => Some(Prim::Div),
                    '!' => Some(Prim::Mod),
                    '|' => Some(Prim::Max),
                    '&' => Some(Prim::Min),
                    '<' => Some(Prim::Less),
                    '>' => Some(Prim::More),
                    '=' => Some(Prim::Eq),
                    ',' => Some(Prim::Cat),
                    '~' => Some(Prim::Not),
                    '_' => Some(Prim::Abs),
                    '#' => Some(Prim::Count),
                    _ => None,
                } {
                    out.push(Token { tok: Tok::Prim(p), pos });
                    i += 1;
                    continue;
                }
                if let Some(a) = match c {
                    '\'' => Some(Adverb::Each),
                    '/' => Some(Adverb::Fold),
                    '\\' => Some(Adverb::Scan),
                    _ => None,
                } {
                    out.push(Token { tok: Tok::Adverb(a), pos });
                    i += 1;
                    continue;
                }
                match c {
                    ':' => out.push(Token { tok: Tok::Colon, pos }),
                    '(' => out.push(Token { tok: Tok::LParen, pos }),
                    ')' => out.push(Token { tok: Tok::RParen, pos }),
                    ';' => out.push(Token { tok: Tok::Semi, pos }),
                    _ => {
                        return Err(LexError {
                            pos,
                            msg: format!("karakter tak dikenal '{c}'"),
                        })
                    }
                }
                i += 1;
            }
        }
    }
    Ok(out)
}

/// Baca literal angka di `i` (sudah dipastikan digit atau `.`) → (nilai, indeks lanjut).
/// Format didukung: `123`, `1.5`, `.5`, `1.` (tanpa eksponen).
fn lex_number(chars: &[char], i: usize) -> Result<(f64, usize), LexError> {
    let n = chars.len();
    let mut j = i;
    let mut s = String::new();
    // Bagian integer (boleh kosong bila dimulai '.').
    while j < n && chars[j].is_ascii_digit() {
        s.push(chars[j]);
        j += 1;
    }
    // Bagian pecahan opsional.
    if j < n && chars[j] == '.' {
        s.push('.');
        j += 1;
        while j < n && chars[j].is_ascii_digit() {
            s.push(chars[j]);
            j += 1;
        }
    }
    s.parse::<f64>().map(|v| (v, j)).map_err(|_| LexError {
        pos: i,
        msg: "angka tidak valid".into(),
    })
}

/// Baca string literal di `i` (karakter `"` sudah dicek) → (isi, indeks lanjut).
fn lex_string(chars: &[char], i: usize) -> Result<(String, usize), LexError> {
    let n = chars.len();
    let mut j = i + 1;
    let mut s = String::new();
    while j < n {
        match chars[j] {
            '"' => return Ok((s, j + 1)),
            '\\' => {
                j += 1;
                if j >= n {
                    break;
                }
                match chars[j] {
                    '"' => s.push('"'),
                    '\\' => s.push('\\'),
                    'n' => s.push('\n'),
                    't' => s.push('\t'),
                    other => {
                        return Err(LexError {
                            pos: j,
                            msg: format!("escape tak dikenal '\\{other}'"),
                        })
                    }
                }
                j += 1;
            }
            '\n' => {
                return Err(LexError {
                    pos: j,
                    msg: "string tidak boleh mengandung newline".into(),
                })
            }
            c => {
                s.push(c);
                j += 1;
            }
        }
    }
    Err(LexError {
        pos: i,
        msg: "string tidak ditutup (kurang \" )".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uji leksikal dasar: angka, nama, primitif, adverb.
    #[test]
    fn lexes_basic_tokens() {
        let toks = lex("a: 2+3.5#'x").unwrap();
        let kinds: Vec<Tok> = toks.iter().map(|t| t.tok.clone()).collect();
        assert_eq!(
            kinds,
            vec![
                Tok::Name("a".into()),
                Tok::Colon,
                Tok::Num(2.0),
                Tok::Prim(Prim::Add),
                Tok::Num(3.5),
                Tok::Prim(Prim::Count),
                Tok::Adverb(Adverb::Each),
                Tok::Name("x".into())
            ]
        );
    }

    /// Simbol dua karakter (`<=`, `!=`) harus menang atas simbol tunggal.
    #[test]
    fn lexes_two_char_prims() {
        let toks = lex("1<=2 3!=4 >=5").unwrap();
        let prims: Vec<Prim> = toks
            .iter()
            .filter_map(|t| match t.tok {
                Tok::Prim(p) => Some(p),
                _ => None,
            })
            .collect();
        assert_eq!(prims, vec![Prim::LEq, Prim::NotEq, Prim::GEq]);
    }

    /// Error leksikal membawa posisi karakter.
    #[test]
    fn unknown_char_reports_position() {
        let err = lex("2 @ 3").unwrap_err();
        assert_eq!(err.pos, 2);
        assert!(err.to_string().contains("posisi 2"));
    }

    /// String literal dengan escape.
    #[test]
    fn string_escapes() {
        let toks = lex("\"a\\\"b\\n\"").unwrap();
        assert_eq!(toks.len(), 1);
        assert_eq!(toks[0].tok, Tok::Str("a\"b\n".into()));
    }
}
