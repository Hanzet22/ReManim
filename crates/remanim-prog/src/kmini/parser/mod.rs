//! Parser kmini — deretan token → AST (`Program`).
//!
//! Tata bahasa (precedence K-style):
//!
//! ```text
//! program  := (expr ( ';' | newline )?)*        // nilai program = expr TERAKHIR
//! expr     := name ':' expr                     // assignment (kanan rekursif)
//!           |  dyad
//! dyad     := unary ( verb dyad )?              // dyadik kanan-ke-kiri (kanan asosiatif)
//! unary    := verb unary | atom                 // monadik mengikat lebih kuat dari dyadik
//! atom     := angka | string | nama
//!           |  '(' expr (';' expr)* ')'         // list literal (>= 1 elemen)
//!           |  '(' expr ')'                     // grouping (tepat 1 expr)
//! ```
//!
//! Konsekuensi penting (sesuai spesifikasi):
//! - `2+2*3` di-parse `2+(2*3)` = 8 — semua dyad kanan-asosiatif tanpa beda level.
//! - `2*3+2` di-parse `2*(3+2)` = 10 — arah kanan-ke-kiri.
//! - `!5+2` di-parse `(!5)+2` — monadik lebih kuat dari dyadik.
//! - Adverb melekat pada verb yang langsung di kirinya: `+/`, `'\`, `#'`.
//!   Hanya SATU adverb per verb (verb dengan adverb di dalam grouping seperti
//!   `(+/)'` tidak didukung).
//!
//! Pemisah statement: `;` dan newline. Di dalam `(...)`, `;` menjadi pemisah
//! item list; expr tunggal di dalam `(...)` adalah grouping.

use super::lexer::{lex, Prim, Tok, Token};
use crate::runner::ProgValue;
use std::fmt;

/// Verb: primitif polos atau primitif dengan satu adverb.
#[derive(Debug, Clone, PartialEq)]
pub enum Verb {
    /// Verb polos, makna monadik/diadik ditentukan posisi.
    Prim(Prim),
    /// `p'` — each.
    Each(Prim),
    /// `p/` — fold kiri (monadik) atau fold dengan nilai awal (dyadik).
    Fold(Prim),
    /// `p\` — prefix-scan (monadik) atau scan dengan nilai awal (dyadik).
    Scan(Prim),
}

/// Ekspresi AST.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// Literal angka atau string.
    Const(ProgValue),
    /// Referensi variabel.
    Var(String),
    /// List literal `(e1;e2;...)`, minimal satu elemen.
    List(Vec<Expr>),
    /// `nama: expr` (nilai expr = nilai yang di-assign).
    Assign(String, Box<Expr>),
    /// Aplikasi monadik: `verb arg`.
    Mon(Verb, Box<Expr>),
    /// Aplikasi dyadik: `kiri verb kanan`.
    Dyad(Verb, Box<Expr>, Box<Expr>),
}

/// Program = deretan ekspresi yang dijalankan berurutan.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub exprs: Vec<Expr>,
}

/// Error parse: pesan + posisi karakter (0-based).
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub pos: usize,
    pub msg: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "di posisi {}: {}", self.pos, self.msg)
    }
}

/// Kemudahan untuk test & mod.rs: lex lalu parse dalam satu panggilan.
pub fn parse_src(src: &str) -> Result<Program, ParseError> {
    let toks = lex(src).map_err(|e| ParseError { pos: e.pos, msg: format!("leksikal: {}", e.msg) })?;
    parse_program(toks)
}

/// Parse deretan token menjadi Program.
pub fn parse_program(toks: Vec<Token>) -> Result<Program, ParseError> {
    let end = toks.last().map(|t| t.pos + 1).unwrap_or(0);
    let mut p = P { toks, i: 0, end };
    let mut exprs = Vec::new();
    loop {
        p.skip_separators();
        if p.at_end() {
            break;
        }
        let e = p.parse_expr()?;
        exprs.push(e);
        // Setelah satu ekspresi wajib ada pemisah atau EOF.
        match p.peek() {
            None => break,
            Some(Tok::Semi) | Some(Tok::Newline) => {}
            Some(t) => {
                return Err(ParseError {
                    pos: p.cur_pos(),
                    msg: format!("token tak terduga setelah ekspresi (diharapkan ';' atau baris baru): {t:?}"),
                })
            }
        }
    }
    Ok(Program { exprs })
}

struct P {
    toks: Vec<Token>,
    i: usize,
    end: usize,
}

impl P {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i).map(|t| &t.tok)
    }

    fn peek2(&self) -> Option<&Tok> {
        self.toks.get(self.i + 1).map(|t| &t.tok)
    }

    fn at_end(&self) -> bool {
        self.i >= self.toks.len()
    }

    /// Posisi token saat ini; bila sudah EOF pakai posisi akhir aproksimasi.
    fn cur_pos(&self) -> usize {
        self.toks.get(self.i).map(|t| t.pos).unwrap_or(self.end)
    }

    fn skip_separators(&mut self) {
        while matches!(self.peek(), Some(Tok::Semi) | Some(Tok::Newline)) {
            self.i += 1;
        }
    }

    /// Lewatkan newline saja (dipakai di dalam list agar literal list boleh
    /// multi-baris, tapi `;` tetap wajib sebagai pemisah item).
    fn skip_newlines(&mut self) {
        while matches!(self.peek(), Some(Tok::Newline)) {
            self.i += 1;
        }
    }

    /// expr := name ':' expr | dyad
    fn parse_expr(&mut self) -> Result<Expr, ParseError> {
        if let (Some(Tok::Name(name)), Some(Tok::Colon)) = (self.peek(), self.peek2()) {
            let name = name.clone();
            self.i += 2; // konsumsi nama + ':'
            let val = self.parse_expr()?;
            return Ok(Expr::Assign(name, Box::new(val)));
        }
        self.parse_dyad()
    }

    /// dyad := unary ( verb dyad )?  — kanan-asosiatif (evaluasi kanan-ke-kiri).
    fn parse_dyad(&mut self) -> Result<Expr, ParseError> {
        let left = self.parse_unary()?;
        if let Some(verb) = self.try_verb()? {
            let right = self.parse_dyad()?;
            return Ok(Expr::Dyad(verb, Box::new(left), Box::new(right)));
        }
        Ok(left)
    }

    /// unary := verb unary | atom — monadik mengikat lebih kuat.
    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        if let Some(verb) = self.try_verb()? {
            let arg = self.parse_unary()?;
            return Ok(Expr::Mon(verb, Box::new(arg)));
        }
        self.parse_atom()
    }

    /// Coba konsumsi verb (primitif + paling banyak satu adverb).
    /// Tidak konsumsi apa pun bila token saat ini bukan primitif.
    fn try_verb(&mut self) -> Result<Option<Verb>, ParseError> {
        let prim = match self.peek() {
            Some(Tok::Prim(p)) => *p,
            _ => return Ok(None),
        };
        let pos = self.cur_pos();
        self.i += 1;
        let mut advs = Vec::new();
        while let Some(Tok::Adverb(a)) = self.peek() {
            advs.push(*a);
            self.i += 1;
        }
        let verb = match advs.len() {
            0 => Verb::Prim(prim),
            1 => match advs[0] {
                super::lexer::Adverb::Each => Verb::Each(prim),
                super::lexer::Adverb::Fold => Verb::Fold(prim),
                super::lexer::Adverb::Scan => Verb::Scan(prim),
            },
            _ => {
                return Err(ParseError {
                    pos,
                    msg: "maksimal satu adverb per verb".into(),
                })
            }
        };
        Ok(Some(verb))
    }

    /// atom := angka | string | nama | '(' ... ')'
    fn parse_atom(&mut self) -> Result<Expr, ParseError> {
        let pos = self.cur_pos();
        match self.peek() {
            Some(Tok::Num(v)) => {
                let v = *v;
                self.i += 1;
                Ok(Expr::Const(ProgValue::Number(v)))
            }
            Some(Tok::Str(s)) => {
                let s = s.clone();
                self.i += 1;
                Ok(Expr::Const(ProgValue::Text(s)))
            }
            Some(Tok::Name(name)) => {
                let name = name.clone();
                self.i += 1;
                // Literal boolean `true`/`false` (nama reserved; tidak bisa
                // di-assign karena parser langsung menganggapnya konstanta).
                match name.as_str() {
                    "true" => Ok(Expr::Const(ProgValue::Bool(true))),
                    "false" => Ok(Expr::Const(ProgValue::Bool(false))),
                    _ => Ok(Expr::Var(name)),
                }
            }
            Some(Tok::LParen) => {
                self.i += 1;
                let first = self.parse_expr()?;
                self.skip_newlines();
                if matches!(self.peek(), Some(Tok::Semi)) {
                    // List literal: '(e1;e2;...)' — minimal 2 token ';'.
                    let mut items = vec![first];
                    while matches!(self.peek(), Some(Tok::Semi)) {
                        self.i += 1;
                        self.skip_newlines();
                        if matches!(self.peek(), Some(Tok::RParen)) {
                            return Err(ParseError {
                                pos: self.cur_pos(),
                                msg: "elemen list tidak boleh kosong (setelah ';')".into(),
                            });
                        }
                        items.push(self.parse_expr()?);
                        self.skip_newlines();
                    }
                    self.expect_rparen()?;
                    Ok(Expr::List(items))
                } else {
                    // Grouping biasa: '(expr)'.
                    self.expect_rparen()?;
                    Ok(first)
                }
            }
            other => Err(ParseError {
                pos,
                msg: format!(
                    "diharapkan angka, string, nama, atau '(' — dapat {}",
                    match other {
                        Some(t) => format!("{t:?}"),
                        None => "akhir input".to_string(),
                    }
                ),
            }),
        }
    }

    fn expect_rparen(&mut self) -> Result<(), ParseError> {
        if matches!(self.peek(), Some(Tok::RParen)) {
            self.i += 1;
            Ok(())
        } else {
            Err(ParseError {
                pos: self.cur_pos(),
                msg: "diharapkan ')'".into(),
            })
        }
    }
}

#[cfg(test)]
mod tests;
