//! Parser + interpreter **K** (subset k4-style) — dievaluasi lewat jalur
//! **kompiler bytecode + VM** (`crate::kvm`): sumber K -> AST (modul ini)
//! -> bytecode ([`kvm::compile`]) -> [`kvm::Kvm::run`].
//!
//! Kontrak: [`eval`] sesuai `crate::LangEval`.
//!
//! ## Subset yang didukung (tabel ringkas — BEDA dari J!)
//!
//! | Aspek        | K (modul ini)                              | J (jlang)              |
//! |--------------|--------------------------------------------|------------------------|
//! | urutan eval  | **kiri-ke-kanan**: `1+2*3` = `(1+2)*3` = 9 | kanan-ke-kiri: `3*4+5` = 27 |
//! | `/`          | adverb **over** (fold KIRI), bukan komentar| adverb insert (fold kanan) |
//! | `\|` monad   | reverse                                    | magnitude              |
//! | `\|` diad    | max                                        | residue (mod)          |
//! | `&` monad    | where (indeks nonzero)                     | —                      |
//! | `&` diad     | min                                        | bond                   |
//! | `!`          | monad enum `!n` = `0..n-1`; diad mod       | —                      |
//! | koment       | `/ teks` setelah whitespace                | `NB.`                  |
//! | lambda       | `{x+y}` params implisit `x y z` (atau `{[a;b] ...}`) | tacit train |
//!
//! | Kelas | Simbol | Monad                        | Diad            |
//! |-------|--------|------------------------------|-----------------|
//! | arit  | `+ - * %` | `-` neg                   | add/sub/mul/div (Real) |
//! |       | `^` `!`   | `!` enum                  | power / mod (`x!y = y mod x`) |
//! |       | `\| &`    | `\|` reverse, `&` where   | max / min       |
//! |       | `# * ,`   | `#` count, `*` first, `,` enlist | `,` join |
//! |       | `#` `{.`  | —                         | take `n # l` / `n {. l` (siklus, negatif = ambil akhir) |
//! |       | `_` `}.`  | `_` floor                 | drop `n _ l` / `n }. l` |
//! |       | `$`       | `$` stringisasi           | reshape `2 3 $ l` (2-D via Matrix) |
//! |       | `#.` `#:` | `#:` bits (antibase-2)    | `#.` decode basis |
//! |       | `~`       | `~` not (0/1)             | match (deep)    |
//! | band  | `< > <= >= = ~` | —                   | less/great/le/ge/eq/match(deep); juga Str (leksikografis) & Bool |
//! | k4    | `_abs _sqrt _floor _ceil _log _exp` (monad) | — |
//! | adv   | `'` each (monad map, diad pairwise), `/` over (fold kiri; seed `x f/ y`), `\` scan (prefix; seed `x f\ y`), `/:` each-right (`x f/: y` atau `f/:[x;y]`), `\:` each-left (`x f\: y` atau `f\:[x;y]`) |
//! | lain  | `$[c;t;f]` kondisional (nestable), `name: expr` assignment (kanan-asosiatif, `a: b: 3`), string `"abc"`, symbol backtick `` `sym `` |
//!
//! Eksekusi: statement dipisah baris/`;`; hasil `eval` = nilai statement
//! terakhir (assignment bernilai nilai yang di-assign). Scalar extension
//! otomatis untuk verb numerik. **Excluded**: `/:'` `\:'`, projection,
//! closure nested lambda (hanya globals + params sendiri), list literal
//! negatif (`1 -3` di-parse sebagai binop).
//!
//! Komentar: `/` setelah whitespace → komentar sampai akhir baris.

use crate::{LangError, LangValue};
use crate::kvm;

// ------------------------------------------------------------------- AST

/// Ekspresi K hasil parsing.
#[derive(Clone, Debug)]
pub enum KExpr {
    /// Literal skalar (Int/Real/Str).
    Lit(LangValue),
    /// List literal `1 2 3` (noun literal berurutan).
    List(Vec<KExpr>),
    /// Referensi nama.
    Name(String),
    /// Verb primitive sebagai nilai callable (`+/`, `f'` dll).
    PrimF(&'static str),
    /// Lambda `{x+y}` / `{[a;b] ...}`; body = statement berurutan.
    Lambda {
        params: Option<Vec<String>>,
        body: Vec<KExpr>,
    },
    /// `f[a;b]` call bracket (termasuk `$[c;t;f]` via parser Cond).
    Call {
        callee: Box<KExpr>,
        args: Vec<KExpr>,
    },
    /// `f x` aplikasi monadik by juxtaposition (callable: lambda/name/paren).
    Juxt {
        callee: Box<KExpr>,
        arg: Box<KExpr>,
    },
    /// Verb monadik symbol/`_word` diaplikasikan: `-x`, `#x`, `_sqrt x`.
    Monop {
        verb: &'static str,
        x: Box<KExpr>,
    },
    /// Verb diadik antara dua operand: `x + y` (kiri-ke-kanan).
    Binop {
        verb: &'static str,
        l: Box<KExpr>,
        r: Box<KExpr>,
    },
    /// Each `'` — monadic map atau dyadic pairwise.
    Each {
        f: Box<KExpr>,
        x: Box<KExpr>,
        y: Option<Box<KExpr>>,
    },
    /// Each-left `\:` / each-right `/:` — `x f\: y` = f(x_i, y) per item x;
    /// `x f/: y` = f(x, y_j) per item y. `left=true` berarti each-left.
    EachLR {
        f: Box<KExpr>,
        x: Box<KExpr>,
        y: Box<KExpr>,
        left: bool,
    },
    /// Over `/` — fold kiri (dengan atau tanpa seed).
    Fold {
        seed: Option<Box<KExpr>>,
        f: Box<KExpr>,
        x: Box<KExpr>,
    },
    /// Scan `\` — prefix hasil fold (dengan atau tanpa seed).
    Scan {
        seed: Option<Box<KExpr>>,
        f: Box<KExpr>,
        x: Box<KExpr>,
    },
    /// `$[c;t;f]` kondisional.
    Cond {
        c: Box<KExpr>,
        t: Box<KExpr>,
        e: Box<KExpr>,
    },
    /// `name: expr` (kanan-asosiatif).
    Assign {
        name: String,
        e: Box<KExpr>,
    },
}

// ----------------------------------------------------------------- lexer

#[derive(Clone, Debug, PartialEq)]
enum KT {
    Int(i64),
    Real(f64),
    Strk(String),
    Name(String),
    Verb(&'static str),
    Adverb(char), // '\'' each, '/' over, '\' scan
    /// Adverb dua-karakter: "/:" each-right, "\\:" each-left.
    Adverb2(&'static str),
    Colon,
    Semi,
    LBrack,
    RBrack,
    LBrace,
    RBrace,
    LParen,
    RParen,
    NL,
}

struct KTok {
    t: KT,
    pos: usize,
    line: usize,
}

fn kerr(msg: impl Into<String>, pos: usize, line: usize) -> LangError {
    LangError {
        message: msg.into(),
        position: pos,
        line,
    }
}

/// Lexer satu baris K. `/` atau `\` setelah whitespace = komentar.
fn lex_line(src: &str, line: usize) -> Result<Vec<KTok>, LangError> {
    let b = src.as_bytes();
    let mut toks = Vec::new();
    let mut i = 0usize;
    let mut after_ws = true;
    while i < b.len() {
        let c = b[i] as char;
        if c.is_whitespace() {
            i += 1;
            after_ws = true;
            continue;
        }
        let pos = i;
        if (c == '/' || c == '\\') && after_ws {
            break; // komentar sampai akhir baris
        }
        // string
        if c == '"' {
            let mut j = i + 1;
            while j < b.len() && b[j] != b'"' {
                j += 1;
            }
            if j >= b.len() {
                return Err(kerr("syntax error: unterminated string", pos, line));
            }
            toks.push(KTok {
                t: KT::Strk(src[i + 1..j].to_string()),
                pos,
                line,
            });
            i = j + 1;
            after_ws = false;
            continue;
        }
        // angka
        if c.is_ascii_digit() {
            let mut j = i;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let mut real = false;
            if j < b.len() && b[j] == b'.' && j + 1 < b.len() && b[j + 1].is_ascii_digit() {
                real = true;
                j += 1;
                while j < b.len() && b[j].is_ascii_digit() {
                    j += 1;
                }
            }
            let txt = &src[i..j];
            let t = if real {
                KT::Real(txt.parse().map_err(|_| kerr("bad number", pos, line))?)
            } else {
                KT::Int(txt.parse().map_err(|_| kerr("bad number", pos, line))?)
            };
            toks.push(KTok { t, pos, line });
            i = j;
            after_ws = false;
            continue;
        }
        // nama / kata k4 underscore
        if c.is_ascii_alphabetic() || c == '_' {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                j += 1;
            }
            let word = &src[i..j];
            let t = if c == '_' {
                match word {
                    "_abs" | "_sqrt" | "_floor" | "_ceil" | "_log" | "_exp" => {
                        KT::Verb(verb_static(word))
                    }
                    // `_` tunggal: floor (monad) / drop (diad) gaya k4
                    "_" => KT::Verb("_"),
                    _ => {
                        return Err(kerr(
                            format!("unknown builtin {word}"),
                            pos,
                            line,
                        ))
                    }
                }
            } else {
                KT::Name(word.to_string())
            };
            toks.push(KTok { t, pos, line });
            i = j;
            after_ws = false;
            continue;
        }
        // symbol backtick: `sym -> Str (k4 symbol)
        if c == '`' {
            let mut j = i + 1;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                j += 1;
            }
            if j == i + 1 {
                return Err(kerr("syntax error: backtick tanpa nama symbol", pos, line));
            }
            toks.push(KTok {
                t: KT::Strk(src[i + 1..j].to_string()),
                pos,
                line,
            });
            i = j;
            after_ws = false;
            continue;
        }
        // adverb (dengan varian excluded)
        if c == '\'' || c == '/' || c == '\\' {
            if c != '\'' && i + 1 < b.len() && src[i + 1..].starts_with(":'") {
                return Err(kerr(
                    format!("{c}:' (each-right/left) excluded from this subset"),
                    pos,
                    line,
                ));
            }
            // `/:` each-right / `\:` each-left (dua karakter, tanpa `'`)
            if c != '\'' && i + 1 < b.len() && b[i + 1] == b':' {
                let sp: &'static str = if c == '/' { "/:" } else { "\\:" };
                toks.push(KTok {
                    t: KT::Adverb2(sp),
                    pos,
                    line,
                });
                i += 2;
                after_ws = false;
                continue;
            }
            toks.push(KTok {
                t: KT::Adverb(c),
                pos,
                line,
            });
            i += 1;
            after_ws = false;
            continue;
        }
        // verb dua-karakter: {. }.
        if (c == '{' || c == '}') && i + 1 < b.len() && b[i + 1] == b'.' {
            let sp: &'static str = if c == '{' { "{." } else { "}." };
            toks.push(KTok {
                t: KT::Verb(sp),
                pos,
                line,
            });
            i += 2;
            after_ws = false;
            continue;
        }
        // verb dua-karakter: #. decode, #: bits
        if c == '#' && i + 1 < b.len() && (b[i + 1] == b'.' || b[i + 1] == b':') {
            let sp: &'static str = if b[i + 1] == b'.' { "#." } else { "#:" };
            toks.push(KTok {
                t: KT::Verb(sp),
                pos,
                line,
            });
            i += 2;
            after_ws = false;
            continue;
        }
        // verb & tanda baca
        let two_char = (c == '<' || c == '>')
            && i + 1 < b.len()
            && b[i + 1] == b'=';
        let t = match c {
            '+' => KT::Verb("+"),
            '-' => KT::Verb("-"),
            '*' => KT::Verb("*"),
            '%' => KT::Verb("%"),
            '^' => KT::Verb("^"),
            '!' => KT::Verb("!"),
            '|' => KT::Verb("|"),
            '&' => KT::Verb("&"),
            '<' => {
                if two_char {
                    KT::Verb("<=")
                } else {
                    KT::Verb("<")
                }
            }
            '>' => {
                if two_char {
                    KT::Verb(">=")
                } else {
                    KT::Verb(">")
                }
            }
            '=' => KT::Verb("="),
            '~' => KT::Verb("~"),
            ',' => KT::Verb(","),
            '#' => KT::Verb("#"),
            '$' => KT::Verb("$"),
            ':' => KT::Colon,
            ';' => KT::Semi,
            '[' => KT::LBrack,
            ']' => KT::RBrack,
            '{' => KT::LBrace,
            '}' => KT::RBrace,
            '(' => KT::LParen,
            ')' => KT::RParen,
            _ => return Err(kerr(format!("syntax error: unexpected '{c}'"), pos, line)),
        };
        toks.push(KTok { t, pos, line });
        i += if two_char { 2 } else { 1 };
        after_ws = false;
    }
    Ok(toks)
}

/// Petakan kata k4 ke spelling statis.
fn verb_static(w: &str) -> &'static str {
    match w {
        "_abs" => "_abs",
        "_sqrt" => "_sqrt",
        "_floor" => "_floor",
        "_ceil" => "_ceil",
        "_log" => "_log",
        "_exp" => "_exp",
        _ => unreachable!(),
    }
}

// ---------------------------------------------------------------- parser

struct P {
    toks: Vec<KTok>,
    i: usize,
}

impl P {
    fn peek(&self) -> Option<&KT> {
        self.toks.get(self.i).map(|t| &t.t)
    }
    fn peek2(&self) -> Option<&KT> {
        self.toks.get(self.i + 1).map(|t| &t.t)
    }
    fn cur(&self) -> (usize, usize) {
        self.toks
            .get(self.i)
            .map(|t| (t.pos, t.line))
            .unwrap_or_else(|| {
                self.toks
                    .last()
                    .map(|t| (t.pos + 1, t.line))
                    .unwrap_or((0, 1))
            })
        // posisi "sekarang" untuk error eof
    }
    fn bump(&mut self) {
        self.i += 1;
    }
    fn skip_nl(&mut self) {
        while matches!(self.peek(), Some(KT::NL) | Some(KT::Semi)) {
            self.bump();
        }
    }

    fn expect(&mut self, what: KT, msg: &str) -> Result<(), LangError> {
        if self.peek() == Some(&what) {
            self.bump();
            Ok(())
        } else {
            let (pos, line) = self.cur();
            Err(kerr(format!("syntax error: {msg}"), pos, line))
        }
    }

    /// statement := assignment | expr
    fn stmt(&mut self) -> Result<KExpr, LangError> {
        if let Some(KT::Name(n)) = self.peek().cloned() {
            if self.peek2() == Some(&KT::Colon) {
                self.bump();
                self.bump();
                let e = self.stmt()?;
                return Ok(KExpr::Assign {
                    name: n,
                    e: Box::new(e),
                });
            }
        }
        self.expr()
    }

    /// expr := prefix (binop-with-adverb prefix)*  — KIRI-KE-KANAN.
    fn expr(&mut self) -> Result<KExpr, LangError> {
        let (mut lhs, mut lhs_callee) = self.prefix()?;
        loop {
            match self.peek() {
                Some(KT::Verb(v)) => {
                    let v = *v;
                    // adverb menempel pada verb?
                    let adv = self.peek2().and_then(|t| match t {
                        KT::Adverb(c) => Some(*c),
                        _ => None,
                    });
                    let adv2 = self.peek2().and_then(|t| match t {
                        KT::Adverb2(s) => Some(*s),
                        _ => None,
                    });
                    match adv {
                        Some('\'') => {
                            self.bump();
                            self.bump();
                            let rhs = self.prefix()?.0;
                            lhs = KExpr::Each {
                                f: Box::new(KExpr::PrimF(v)),
                                x: Box::new(lhs),
                                y: Some(Box::new(rhs)),
                            };
                            lhs_callee = false;
                        }
                        Some('/') => {
                            self.bump();
                            self.bump();
                            let rhs = self.prefix()?.0;
                            lhs = KExpr::Fold {
                                seed: Some(Box::new(lhs)),
                                f: Box::new(KExpr::PrimF(v)),
                                x: Box::new(rhs),
                            };
                            lhs_callee = false;
                        }
                        Some('\\') => {
                            self.bump();
                            self.bump();
                            let rhs = self.prefix()?.0;
                            lhs = KExpr::Scan {
                                seed: Some(Box::new(lhs)),
                                f: Box::new(KExpr::PrimF(v)),
                                x: Box::new(rhs),
                            };
                            lhs_callee = false;
                        }
                        _ => {
                            if let Some(s) = adv2 {
                                // `x f/: y` each-right / `x f\: y` each-left
                                self.bump();
                                self.bump();
                                let rhs = self.prefix()?.0;
                                lhs = KExpr::EachLR {
                                    f: Box::new(KExpr::PrimF(v)),
                                    x: Box::new(lhs),
                                    y: Box::new(rhs),
                                    left: s == "\\:",
                                };
                                lhs_callee = false;
                            } else {
                                self.bump();
                                let (rhs, _) = self.prefix()?;
                                lhs = KExpr::Binop {
                                    verb: v,
                                    l: Box::new(lhs),
                                    r: Box::new(rhs),
                                };
                                lhs_callee = false;
                            }
                        }
                    }
                }
                Some(KT::Adverb(c)) => {
                    // lhs callable + adverb: f' x, f/ x, f\ x (tanpa seed)
                    let c = *c;
                    self.bump();
                    let (rhs, _) = self.prefix()?;
                    if !lhs_callee {
                        let (pos, line) = self.cur();
                        return Err(kerr(
                            "syntax error: adverb needs a callable on its left",
                            pos,
                            line,
                        ));
                    }
                    lhs = match c {
                        '\'' => KExpr::Each {
                            f: Box::new(lhs),
                            x: Box::new(rhs),
                            y: None,
                        },
                        '/' => KExpr::Fold {
                            seed: None,
                            f: Box::new(lhs),
                            x: Box::new(rhs),
                        },
                        _ => KExpr::Scan {
                            seed: None,
                            f: Box::new(lhs),
                            x: Box::new(rhs),
                        },
                    };
                    lhs_callee = false;
                }
                Some(KT::Adverb2(s)) => {
                    // lhs callable + each-left/right: f\:[x;y] / f/:[x;y]
                    let sp = *s;
                    self.bump();
                    if !lhs_callee {
                        let (pos, line) = self.cur();
                        return Err(kerr(
                            "syntax error: each-left/right needs a callable on its left",
                            pos,
                            line,
                        ));
                    }
                    if self.peek() != Some(&KT::LBrack) {
                        let (pos, line) = self.cur();
                        return Err(kerr(
                            "syntax error: callable each-left/right memakai bentuk f\\:[x;y]",
                            pos,
                            line,
                        ));
                    }
                    let args = self.bracket_args()?;
                    if args.len() != 2 {
                        let (pos, line) = self.cur();
                        return Err(kerr(
                            format!(
                                "syntax error: {} butuh [x;y] (2 argumen), got {}",
                                sp,
                                args.len()
                            ),
                            pos,
                            line,
                        ));
                    }
                    let mut it = args.into_iter();
                    lhs = KExpr::EachLR {
                        f: Box::new(lhs),
                        x: Box::new(it.next().unwrap()),
                        y: Box::new(it.next().unwrap()),
                        left: sp == "\\:",
                    };
                    lhs_callee = false;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    /// prefix := monad/juxt-application | primary
    /// Mengembalikan (expr, is_callable_candidate).
    fn prefix(&mut self) -> Result<(KExpr, bool), LangError> {
        match self.peek() {
            Some(KT::Verb(v)) if *v == "$" && self.peek2() == Some(&KT::LBrack) => {
                self.primary()
            }
            Some(KT::Verb(v)) => {
                let v = *v;
                let adv = self.peek2().and_then(|t| match t {
                    KT::Adverb(c) => Some(*c),
                    _ => None,
                });
                if let Some(c) = adv {
                    self.bump();
                    self.bump();
                    let (operand, _) = self.primary()?;
                    return Ok((
                        match c {
                            '\'' => KExpr::Each {
                                f: Box::new(KExpr::PrimF(v)),
                                x: Box::new(operand),
                                y: None,
                            },
                            '/' => KExpr::Fold {
                                seed: None,
                                f: Box::new(KExpr::PrimF(v)),
                                x: Box::new(operand),
                            },
                            _ => KExpr::Scan {
                                seed: None,
                                f: Box::new(KExpr::PrimF(v)),
                                x: Box::new(operand),
                            },
                        },
                        false,
                    ));
                }
                self.bump();
                // operand boleh verb-headed (`_abs (0-5)`, `- -5`)
                let (operand, _) = if matches!(self.peek(), Some(KT::Verb(_))) {
                    self.prefix()?
                } else {
                    self.primary()?
                };
                Ok((KExpr::Monop { verb: v, x: Box::new(operand) }, false))
            }
            _ => self.primary(),
        }
    }

    /// primary := noun-list | name/lambda/paren (+ call/juxt) | cond | group
    fn primary(&mut self) -> Result<(KExpr, bool), LangError> {
        match self.peek() {
            Some(KT::Int(_) | KT::Real(_) | KT::Strk(_)) => {
                let mut items = Vec::new();
                while matches!(
                    self.peek(),
                    Some(KT::Int(_)) | Some(KT::Real(_)) | Some(KT::Strk(_))
                ) {
                    let t = self.toks[self.i].t.clone();
                    self.bump();
                    items.push(match t {
                        KT::Int(n) => KExpr::Lit(LangValue::Int(n)),
                        KT::Real(r) => KExpr::Lit(LangValue::Real(r)),
                        KT::Strk(s) => KExpr::Lit(LangValue::Str(s)),
                        _ => unreachable!(),
                    });
                }
                let e = if items.len() == 1 {
                    items.pop().unwrap()
                } else {
                    KExpr::List(items)
                };
                Ok((e, false))
            }
            Some(KT::Name(_)) => {
                let n = match self.toks[self.i].t.clone() {
                    KT::Name(n) => n,
                    _ => unreachable!(),
                };
                self.bump();
                if self.peek() == Some(&KT::LBrack) {
                    let args = self.bracket_args()?;
                    Ok((KExpr::Call {
                        callee: Box::new(KExpr::Name(n)),
                        args,
                    }, false))
                } else if matches!(self.peek(), Some(KT::Int(_)) | Some(KT::Real(_)) | Some(KT::Strk(_)) | Some(KT::LBrace) | Some(KT::LParen)) {
                    let (arg, _) = self.primary()?;
                    Ok((KExpr::Juxt {
                        callee: Box::new(KExpr::Name(n)),
                        arg: Box::new(arg),
                    }, false))
                } else {
                    Ok((KExpr::Name(n), true))
                }
            }
            Some(KT::LBrace) => {
                let lam = self.lambda()?;
                self.postfix_callable(KExpr::Lambda {
                    params: lam.0,
                    body: lam.1,
                })
            }
            Some(KT::LParen) => {
                self.bump();
                let e = self.stmt()?;
                self.expect(KT::RParen, "missing ')'")?;
                self.postfix_callable(e)
            }
            Some(KT::Verb("$")) => {
                self.bump();
                let args = self.bracket_args()?;
                if args.len() != 3 {
                    let (pos, line) = self.cur();
                    return Err(kerr(
                        format!("syntax error: $[c;t;f] needs 3 args, got {}", args.len()),
                        pos,
                        line,
                    ));
                }
                let mut it = args.into_iter();
                Ok((KExpr::Cond {
                    c: Box::new(it.next().unwrap()),
                    t: Box::new(it.next().unwrap()),
                    e: Box::new(it.next().unwrap()),
                }, false))
            }
            Some(t) => {
                let (pos, line) = self.cur();
                Err(kerr(
                    format!("syntax error: unexpected {t:?}"),
                    pos,
                    line,
                ))
            }
            None => {
                let (pos, line) = self.cur();
                Err(kerr("syntax error: unexpected end of input", pos, line))
            }
        }
    }

    /// setelah lambda/paren: `[args]` call atau juxtaposition noun.
    fn postfix_callable(&mut self, callee: KExpr) -> Result<(KExpr, bool), LangError> {
        if self.peek() == Some(&KT::LBrack) {
            let args = self.bracket_args()?;
            return Ok((KExpr::Call {
                callee: Box::new(callee),
                args,
            }, false));
        }
        if matches!(
            self.peek(),
            Some(KT::Int(_)) | Some(KT::Real(_)) | Some(KT::Strk(_))
        ) {
            let (arg, _) = self.primary()?;
            return Ok((KExpr::Juxt {
                callee: Box::new(callee),
                arg: Box::new(arg),
            }, false));
        }
        Ok((callee, true))
    }

    fn bracket_args(&mut self) -> Result<Vec<KExpr>, LangError> {
        self.expect(KT::LBrack, "missing '['")?;
        let mut args = Vec::new();
        self.skip_nl();
        if self.peek() == Some(&KT::RBrack) {
            self.bump();
            return Ok(args);
        }
        loop {
            self.skip_nl();
            args.push(self.stmt()?);
            while matches!(self.peek(), Some(KT::Semi) | Some(KT::NL)) {
                self.bump();
            }
            match self.peek() {
                Some(KT::RBrack) => {
                    self.bump();
                    break;
                }
                _ => {} // argumen berikutnya
            }
        }
        Ok(args)
    }

    fn lambda(&mut self) -> Result<(Option<Vec<String>>, Vec<KExpr>), LangError> {
        self.expect(KT::LBrace, "missing '{'")?;
        let mut params = None;
        if self.peek() == Some(&KT::LBrack) {
            self.bump();
            let mut names = Vec::new();
            loop {
                match self.peek().cloned() {
                    Some(KT::Name(n)) => {
                        names.push(n);
                        self.bump();
                    }
                    Some(KT::Semi) => {
                        self.bump();
                    }
                    Some(KT::RBrack) => {
                        self.bump();
                        break;
                    }
                    _ => {
                        let (pos, line) = self.cur();
                        return Err(kerr("syntax error: bad lambda params", pos, line));
                    }
                }
            }
            params = Some(names);
        }
        let mut body = Vec::new();
        loop {
            self.skip_nl();
            match self.peek() {
                Some(KT::RBrace) => {
                    self.bump();
                    break;
                }
                None => {
                    let (pos, line) = self.cur();
                    return Err(kerr("syntax error: missing '}'", pos, line));
                }
                _ => body.push(self.stmt()?),
            }
        }
        Ok((params, body))
    }
}

/// Parse sumber K menjadi daftar statement.
pub fn parse_program(source: &str) -> Result<Vec<KExpr>, LangError> {
    let mut toks = Vec::new();
    for (idx, raw) in source.lines().enumerate() {
        let mut lt = lex_line(raw, idx + 1)?;
        lt.push(KTok {
            t: KT::NL,
            pos: raw.len(),
            line: idx + 1,
        });
        toks.extend(lt);
    }
    let mut p = P { toks, i: 0 };
    let mut stmts = Vec::new();
    loop {
        p.skip_nl();
        if p.peek().is_none() {
            break;
        }
        stmts.push(p.stmt()?);
        p.skip_nl();
        if matches!(p.peek(), Some(KT::RBrace)) {
            let (pos, line) = p.cur();
            return Err(kerr("syntax error: unexpected '}'", pos, line));
        }
    }
    Ok(stmts)
}

/// Evaluasi sumber K: parse -> compile -> VM.
/// Seluruh evaluasi lewat jalur kompiler bytecode (`crate::kvm`).
pub fn eval(source: &str) -> Result<LangValue, LangError> {
    let stmts = parse_program(source)?;
    let prog = kvm::compile_ast(&stmts)?;
    kvm::Kvm::new().run(&prog)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(src: &str) -> LangValue {
        eval(src).unwrap_or_else(|e| panic!("eval `{src}` failed: {e}"))
    }
    fn ints(v: &[i64]) -> LangValue {
        LangValue::List(v.iter().map(|i| LangValue::Int(*i)).collect())
    }
    fn is_err(src: &str) -> LangError {
        eval(src).expect_err(src)
    }

    // ---- aritmetika & evaluasi kiri-ke-kanan -------------------------
    #[test]
    fn left_to_right_no_precedence() {
        assert_eq!(ev("1+2*3"), LangValue::Int(9)); // (1+2)*3, beda dari J!
        assert_eq!(ev("10-4-3"), LangValue::Int(3));
        assert_eq!(ev("2+3"), LangValue::Int(5));
    }
    #[test]
    fn real_division() {
        assert_eq!(ev("1 % 2"), LangValue::Real(0.5));
        assert_eq!(ev("10 % 4"), LangValue::Real(2.5));
    }
    #[test]
    fn monadic_neg() {
        assert_eq!(ev("- 5"), LangValue::Int(-5));
        assert_eq!(ev("5 - 3"), LangValue::Int(2));
        assert_eq!(ev("- - 5"), LangValue::Int(5));
    }
    #[test]
    fn zip_extension() {
        assert_eq!(ev("1 2 + 10"), ints(&[11, 12]));
        assert_eq!(ev("1 2 + 3 4"), ints(&[4, 6]));
    }

    // ---- assignment --------------------------------------------------
    #[test]
    fn assignment_and_reuse() {
        assert_eq!(ev("a: 5\na + a"), LangValue::Int(10));
        assert_eq!(ev("a: 5"), LangValue::Int(5)); // assignment bernilai
    }
    #[test]
    fn right_assoc_assignment() {
        assert_eq!(ev("a: b: 3\na + b"), LangValue::Int(6));
    }

    // ---- lambda ------------------------------------------------------
    #[test]
    fn lambda_bracket_call() {
        assert_eq!(ev("{x*y}[3;4]"), LangValue::Int(12));
        assert_eq!(ev("{x + y}[10;20]"), LangValue::Int(30));
    }
    #[test]
    fn lambda_juxtapose() {
        assert_eq!(ev("{x*x} 5"), LangValue::Int(25));
    }
    #[test]
    fn named_function() {
        assert_eq!(ev("f: {x*x}\nf 3"), LangValue::Int(9));
        assert_eq!(ev("f: {x+y}\nf[10;20]"), LangValue::Int(30));
    }
    #[test]
    fn explicit_params_lambda() {
        assert_eq!(ev("{[a;b] a * b}[6;7]"), LangValue::Int(42));
    }
    #[test]
    fn recursion_factorial() {
        let src = "f: {$[x<2; 1; x * f[x-1]]}\nf 5";
        assert_eq!(ev(src), LangValue::Int(120));
    }
    #[test]
    fn not_callable_value() {
        let e = is_err("x: 5\nx 3");
        assert!(e.message.contains("not callable"), "{}", e.message);
    }

    // ---- adverb each/over/scan ---------------------------------------
    #[test]
    fn each_monadic_lambda() {
        assert_eq!(ev("{x*x}' 1 2 3"), ints(&[1, 4, 9]));
    }
    #[test]
    fn each_named_function() {
        assert_eq!(ev("f: {x+x}\nf' 1 2 3"), ints(&[2, 4, 6]));
    }
    #[test]
    fn each_dyadic() {
        assert_eq!(ev("1 2 +' 10 20"), ints(&[11, 22]));
    }
    #[test]
    fn over_fold() {
        assert_eq!(ev("+/ 1 2 3"), LangValue::Int(6));
        assert_eq!(ev("-/ 1 2 3"), LangValue::Int(-4)); // fold KIRI: (1-2)-3
        assert_eq!(ev("*/ 2 3 4"), LangValue::Int(24));
    }
    #[test]
    fn fold_with_seed() {
        assert_eq!(ev("0 +/ 1 2 3"), LangValue::Int(6));
        assert_eq!(ev("100 -/ 1 2 3"), LangValue::Int(94));
    }
    #[test]
    fn scan_prefix() {
        assert_eq!(ev("+\\ 1 2 3"), ints(&[1, 3, 6]));
        assert_eq!(ev("-\\ 1 2 3"), ints(&[1, -1, -4]));
    }

    // ---- built-in k4 & verba -----------------------------------------
    #[test]
    fn k4_words() {
        assert_eq!(ev("_sqrt 4"), LangValue::Real(2.0));
        assert_eq!(ev("_floor 3.7"), LangValue::Int(3));
        assert_eq!(ev("_ceil 3.2"), LangValue::Int(4));
        assert_eq!(ev("_abs (0 - 5)"), LangValue::Int(5));
        assert_eq!(ev("_log 1"), LangValue::Real(0.0));
        assert_eq!(ev("_exp 0"), LangValue::Real(1.0));
    }
    #[test]
    fn reverse_and_first() {
        assert_eq!(ev("| 1 2 3"), ints(&[3, 2, 1]));
        assert_eq!(ev("* 4 5"), LangValue::Int(4));
    }
    #[test]
    fn max_min_dyadic() {
        assert_eq!(ev("7 | 3"), LangValue::Int(7));
        assert_eq!(ev("7 & 3"), LangValue::Int(3));
    }
    #[test]
    fn count_enum_where() {
        assert_eq!(ev("# 1 2 3"), LangValue::Int(3));
        assert_eq!(ev("! 5"), ints(&[0, 1, 2, 3, 4]));
        assert_eq!(ev("& 1 0 1"), ints(&[0, 2]));
    }
    #[test]
    fn mod_k_semantics() {
        assert_eq!(ev("3 ! 10"), LangValue::Int(1)); // 10 mod 3
        assert_eq!(ev("10 ! 3"), LangValue::Int(3)); // 3 mod 10
    }
    #[test]
    fn join_and_enlist() {
        assert_eq!(ev("1 2 , 3"), ints(&[1, 2, 3]));
        assert_eq!(ev(", 5"), ints(&[5]));
    }
    #[test]
    fn match_deep() {
        assert_eq!(ev("1 2 ~ 1 2"), LangValue::Bool(true));
        assert_eq!(ev("1 2 ~ 1 3"), LangValue::Bool(false));
        assert_eq!(ev("3 = 3"), LangValue::Bool(true));
    }

    // ---- kontrol & lainnya --------------------------------------------
    #[test]
    fn conditional() {
        assert_eq!(ev("$[1; 5; 6]"), LangValue::Int(5));
        assert_eq!(ev("$[0; 5; 6]"), LangValue::Int(6));
    }
    #[test]
    fn statements_last_wins() {
        assert_eq!(ev("1\n2\n3"), LangValue::Int(3));
        assert_eq!(ev("1; 2; 3"), LangValue::Int(3));
    }
    #[test]
    fn string_literal() {
        assert_eq!(ev("\"abc\""), LangValue::Str("abc".into()));
    }
    #[test]
    fn power_and_comparisons() {
        assert_eq!(ev("2 ^ 10"), LangValue::Real(1024.0));
        assert_eq!(ev("2 < 3"), LangValue::Bool(true));
        assert_eq!(ev("2 >= 3"), LangValue::Bool(false));
    }
    #[test]
    fn comments_after_slash() {
        assert_eq!(ev("5 / jumlah\n3"), LangValue::Int(3));
        assert_eq!(ev("/ hanya komentar"), LangValue::Unit);
    }
    #[test]
    fn unbound_name_error() {
        let e = is_err("q + 1");
        assert!(e.message.contains("unbound"), "{}", e.message);
    }
    #[test]
    fn parse_error_position() {
        let e = is_err("1 +");
        assert!(e.message.contains("syntax error"), "{}", e.message);
        assert!(e.line >= 1);
    }
    #[test]
    fn each_right_excluded() {
        let e = is_err("+/:' 1 2 3");
        assert!(e.message.contains("excluded"), "{}", e.message);
    }
    #[test]
    fn empty_program_is_unit() {
        assert_eq!(ev(""), LangValue::Unit);
    }

    // ---- take/drop (dyadic # / _ / {. / }.) --------------------------
    #[test]
    fn take_dyadic() {
        assert_eq!(ev("3 # 1 2 3 4"), ints(&[1, 2, 3]));
        assert_eq!(ev("-2 # 1 2 3 4"), ints(&[3, 4]));
        assert_eq!(ev("5 # 1 2 3"), ints(&[1, 2, 3, 1, 2])); // siklus k4
        assert_eq!(ev("3 # 5"), ints(&[5, 5, 5])); // atom -> enlist-cycle
        assert_eq!(ev("0 # 1 2 3"), ints(&[] as &[i64]));
    }
    #[test]
    fn take_dot_alias() {
        assert_eq!(ev("2 {. 1 2 3 4"), ints(&[1, 2]));
        assert_eq!(ev("-1 {. 1 2 3"), ints(&[3]));
    }
    #[test]
    fn drop_dyadic() {
        assert_eq!(ev("2 _ 1 2 3 4"), ints(&[3, 4]));
        assert_eq!(ev("-1 _ 1 2 3"), ints(&[1, 2]));
        assert_eq!(ev("5 _ 1 2"), ints(&[] as &[i64]));
    }
    #[test]
    fn drop_dot_alias() {
        assert_eq!(ev("1 }. 1 2 3"), ints(&[2, 3]));
        assert_eq!(ev("-2 }. 1 2 3 4"), ints(&[1, 2]));
    }
    #[test]
    fn monadic_underscore_is_floor() {
        assert_eq!(ev("_ 3.7"), LangValue::Int(3));
    }

    // ---- reshape & decode & bits --------------------------------------
    #[test]
    fn reshape_dyadic() {
        assert_eq!(ev("3 $ 5"), ints(&[5, 5, 5]));
        assert_eq!(
            ev("2 3 $ 1 2 3 4 5 6"),
            LangValue::Matrix(vec![
                vec![LangValue::Int(1), LangValue::Int(2), LangValue::Int(3)],
                vec![LangValue::Int(4), LangValue::Int(5), LangValue::Int(6)],
            ])
        );
        assert_eq!(
            ev("2 2 $ 1 2 3"),
            LangValue::Matrix(vec![
                vec![LangValue::Int(1), LangValue::Int(2)],
                vec![LangValue::Int(3), LangValue::Int(1)],
            ])
        );
        assert_eq!(ev("0 $ 5"), ints(&[] as &[i64]));
    }
    #[test]
    fn decode_base() {
        assert_eq!(ev("2 #. 1 0 1"), LangValue::Int(5));
        assert_eq!(ev("10 #. 2 3"), LangValue::Int(23));
        assert_eq!(ev("1 #. 1 1 1"), LangValue::Int(3));
    }
    #[test]
    fn bits_antibase() {
        assert_eq!(ev("#: 5"), ints(&[1, 0, 1]));
        assert_eq!(ev("#: 0"), ints(&[0]));
        assert_eq!(ev("2 #. #: 9"), LangValue::Int(9)); // decode(antibase) idempoten
    }

    // ---- not & stringify & symbols ------------------------------------
    #[test]
    fn monadic_not() {
        assert_eq!(ev("~ 0"), LangValue::Int(1));
        assert_eq!(ev("~ 3"), LangValue::Int(0));
        assert_eq!(ev("~' 1 0 1"), ints(&[0, 1, 0]));
    }
    #[test]
    fn monadic_stringify() {
        assert_eq!(ev("$ 42"), LangValue::Str("42".into()));
        assert_eq!(
            ev("$ 1 2"),
            LangValue::List(vec![LangValue::Str("1".into()), LangValue::Str("2".into())])
        );
    }
    #[test]
    fn backtick_symbols() {
        assert_eq!(ev("`abc"), LangValue::Str("abc".into()));
        assert_eq!(ev("`a ~ \"a\""), LangValue::Bool(true));
        assert_eq!(ev("`x , `y"), LangValue::List(vec![
            LangValue::Str("x".into()),
            LangValue::Str("y".into())
        ]));
    }

    // ---- comparison coverage pada list/str -----------------------------
    #[test]
    fn comparisons_on_lists() {
        assert_eq!(
            ev("1 2 = 1 2"),
            LangValue::List(vec![LangValue::Bool(true), LangValue::Bool(true)])
        );
        assert_eq!(
            ev("1 2 < 3 1"),
            LangValue::List(vec![LangValue::Bool(true), LangValue::Bool(false)])
        );
        assert_eq!(
            ev("5 > 1 2 3"),
            LangValue::List(vec![
                LangValue::Bool(true),
                LangValue::Bool(true),
                LangValue::Bool(true)
            ])
        );
    }
    #[test]
    fn comparisons_on_strings() {
        assert_eq!(ev("\"abc\" < \"abd\""), LangValue::Bool(true));
        assert_eq!(ev("\"a\" = \"a\""), LangValue::Bool(true));
        assert_eq!(ev("\"b\" > \"a\""), LangValue::Bool(true));
    }

    // ---- each-left / each-right ----------------------------------------
    #[test]
    fn each_right_prims() {
        assert_eq!(ev("10 +/: 1 2 3"), ints(&[11, 12, 13]));
        assert_eq!(
            ev("1 ,/: 2 3"),
            LangValue::List(vec![ints(&[1, 2]), ints(&[1, 3])])
        );
    }
    #[test]
    fn each_left_prims() {
        assert_eq!(
            ev("10 20 +\\: 1 2 3"),
            LangValue::List(vec![ints(&[11, 12, 13]), ints(&[21, 22, 23])])
        );
    }
    #[test]
    fn each_lr_with_lambda_bracket() {
        assert_eq!(
            ev("{x, y}\\:[1 2 3;10]"),
            LangValue::List(vec![ints(&[1, 10]), ints(&[2, 10]), ints(&[3, 10])])
        );
        assert_eq!(
            ev("{y, x}/:[10;1 2 3]"),
            LangValue::List(vec![ints(&[1, 10]), ints(&[2, 10]), ints(&[3, 10])])
        );
    }

    // ---- nested cond ---------------------------------------------------
    #[test]
    fn nested_conditional() {
        assert_eq!(ev("$[1;$[0;2;3];4]"), LangValue::Int(3));
        assert_eq!(ev("$[0;5;$[$[0;1;0];7;8]]"), LangValue::Int(8));
        assert_eq!(
            ev("n: 2\n$[n=1; 10; $[n=2; 20; 30]]"),
            LangValue::Int(20)
        );
    }

    // ---- over/scan dengan callable lain ---------------------------------
    #[test]
    fn over_scan_more_verbs() {
        assert_eq!(ev("|/ 1 2 3 4"), LangValue::Int(4)); // max via fold kiri
        assert_eq!(ev("&/ 3 1 2"), LangValue::Int(1)); // min
        assert_eq!(
            ev(",\\ 1 2 3"),
            LangValue::List(vec![
                LangValue::Int(1),
                ints(&[1, 2]),
                ints(&[1, 2, 3])
            ])
        ); // scan join -> daftar prefix
        assert_eq!(ev("f: {x*x}\nf\\ 1 2 3"), LangValue::List(vec![
            LangValue::Int(1), LangValue::Int(1), LangValue::Int(1)
        ])); // scan lambda
        assert_eq!(ev("m: {x*x}\nm/ 3 3"), LangValue::Int(9)); // over lambda
    }
}

