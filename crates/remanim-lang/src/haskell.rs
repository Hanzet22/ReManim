//! Interpreter **Haskell** subset murni untuk ReManim.
//!
//! Subset yang didukung (pure, eager, dinamis tiped):
//! - Literal: `Int`, `Double`, `True`/`False`, string `"..."` (karakter tidak
//!   didukung)
//! - Operator: `+ - * / ^ ** ++ : == /= < <= > >= && || not`, unary minus.
//!   `/` selalu `Fractional` -> Real; `div`/`mod`/`quot`/`rem` -> Int.
//!   Komposisi `.` (infixr 9), aplikasi `$` (infixr 0) dan `&` (infixl 1,
//!   flipped) mengikuti fixity Haskell: aplikasi > `.` > `^` > `*`/`/` >
//!   `+`/`-` > `:`/`++` > perbandingan > `&&` > `||` > `&` > `$`.
//! - Definisi `f x y = expr` (pola var/literal/wildcard), guards
//!   `| cond = e` berantai + `otherwise`, `where` (binding lokal, nilai &
//!   fungsi multi-klausa), `let ... in`, lambda `\x y -> e`, `if-then-else`
//! - List: `[1,2,3]`, range `[a..b]` dan `[a,b..c]`, comprehension
//!   `[x*y | x <- xs, y <- ys, odd x]` (generator/guard/`let`), plus
//!   builtins standar (`head`, `map`, `foldl`, `takeWhile`, `span`,
//!   `words`, `lines`, `error "msg"`, ...) termasuk kombinator fungsi
//!   `id`, `flip`, `const`, `curry`, `uncurry`, `until`, `zipWith`,
//!   `zipWith3` untuk gaya point-free.
//! - Aplikasi kiri-asosiatif; operator sections `(^2)`, `(2^)`, `(+)`,
//!   `($ 5)`, `(negate $)`, `(.)`. Catatan ala GHC: `(-2)` adalah literal
//!   negatif (bukan section) sedangkan `(-)` adalah fungsi pengurangan.
//! - `main = print <expr>` -> hasil `Str` dari tampilannya
//!
//! Evaluasi eager (lazy tidak wajib) dengan step/depth budget; semua error
//! parse maupun runtime memuat posisi byte & nomor baris sumber.
//!
//! Deviasi dari Haskell asli:
//! - `iterate f x` dimaterialisasi dengan batas `ITER_CAP` elemen (eager).
//! - `error "msg"` mengembalikan `LangError` berisi `msg`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::{LangError, LangValue};

// ============================= Lexer =============================

/// Token leksikal Haskell subset.
#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Int(i64),
    Double(f64),
    Str(String),
    Ident(String),
    Sym(&'static str),
}

/// Token beserta posisi byte dalam sumber.
#[derive(Debug, Clone)]
struct Tok2 {
    t: Tok,
    pos: usize,
}

/// Kata kunci yang tidak boleh dipakai sebagai variabel/atom.
const RESERVED: &[&str] = &["let", "in", "where", "if", "then", "else"];

/// Simbol dua-karakter dicek sebelum satu-karakter.
/// `<-` dikenali agar generator comprehension `[x | x <- xs]` jelas;
/// `x < -1` (dengan spasi) tetap terbaca perbandingan `<` + unary minus.
const SYMS2: &[&str] = &["**", "==", "/=", "<=", ">=", "&&", "||", "++", "->", "..", "<-"];
const SYMS1: &[&str] = &[
    "+", "-", "*", "/", "^", "<", ">", "=", "(", ")", "[", "]", ",", "|",
    "\\", ".", ";", ":", "$", "&",
];

/// Bangun `LangError` dengan nomor baris dihitung dari posisi byte.
fn lerr(src: &str, pos: usize, msg: impl Into<String>) -> LangError {
    let pos = pos.min(src.len());
    let line = 1 + src.as_bytes()[..pos]
        .iter()
        .filter(|&&b| b == b'\n')
        .count();
    LangError {
        message: msg.into(),
        position: pos,
        line,
    }
}

/// Lex satu baris sumber (byte offset absolut dipertahankan di token).
fn lex_line(src: &str, start: usize, end: usize) -> Result<Vec<Tok2>, LangError> {
    let b = src.as_bytes();
    let mut i = start;
    let mut out = Vec::new();
    while i < end {
        let c = b[i];
        match c {
            b' ' | b'\t' | b'\r' => {
                i += 1;
            }
            b'-' if i + 1 < end && b[i + 1] == b'-' => {
                // Komentar baris: sisa baris diabaikan.
                i = end;
            }
            b'0'..=b'9' => {
                let s0 = i;
                while i < end && b[i].is_ascii_digit() {
                    i += 1;
                }
                let mut is_d = false;
                if i + 1 < end && b[i] == b'.' && b[i + 1].is_ascii_digit() {
                    is_d = true;
                    i += 1;
                    while i < end && b[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                if i < end && (b[i] == b'e' || b[i] == b'E') {
                    let mut j = i + 1;
                    if j < end && (b[j] == b'+' || b[j] == b'-') {
                        j += 1;
                    }
                    if j < end && b[j].is_ascii_digit() {
                        is_d = true;
                        i = j;
                        while i < end && b[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                }
                let text = &src[s0..i];
                if is_d {
                    let v: f64 = text
                        .parse()
                        .map_err(|_| lerr(src, s0, "parse error: literal double tidak valid"))?;
                    out.push(Tok2 { t: Tok::Double(v), pos: s0 });
                } else {
                    let v: i64 = text.parse().map_err(|_| {
                        lerr(src, s0, "parse error: literal integer di luar jangkauan i64")
                    })?;
                    out.push(Tok2 { t: Tok::Int(v), pos: s0 });
                }
            }
            b'"' => {
                let s0 = i;
                i += 1;
                let mut s = String::new();
                let mut closed = false;
                while i < end {
                    match b[i] {
                        b'"' => {
                            i += 1;
                            closed = true;
                            break;
                        }
                        b'\\' if i + 1 < end => {
                            let esc = b[i + 1];
                            s.push(match esc {
                                b'n' => '\n',
                                b't' => '\t',
                                b'"' => '"',
                                b'\\' => '\\',
                                other => other as char,
                            });
                            i += 2;
                        }
                        _ => {
                            // Aman: batas karakter UTF-8 di dalam string.
                            let ch_len = src[i..].chars().next().map(char::len_utf8).unwrap_or(1);
                            s.push_str(&src[i..i + ch_len]);
                            i += ch_len;
                        }
                    }
                }
                if !closed {
                    return Err(lerr(src, s0, "parse error: string literal tidak ditutup"));
                }
                out.push(Tok2 { t: Tok::Str(s), pos: s0 });
            }
            _ if c.is_ascii_alphabetic() || c == b'_' => {
                let s0 = i;
                while i < end {
                    let ch = b[i];
                    if ch.is_ascii_alphanumeric() || ch == b'_' || ch == b'\'' {
                        i += 1;
                    } else {
                        break;
                    }
                }
                out.push(Tok2 { t: Tok::Ident(src[s0..i].to_string()), pos: s0 });
            }
            _ => {
                let mut matched = false;
                for s in SYMS2 {
                    if src[i..].starts_with(s) {
                        out.push(Tok2 { t: Tok::Sym(s), pos: i });
                        i += s.len();
                        matched = true;
                        break;
                    }
                }
                if matched {
                    continue;
                }
                for s in SYMS1 {
                    if src[i..].starts_with(s) {
                        out.push(Tok2 { t: Tok::Sym(s), pos: i });
                        i += s.len();
                        matched = true;
                        break;
                    }
                }
                if matched {
                    continue;
                }
                let ch = src[i..].chars().next().unwrap_or('?');
                return Err(lerr(
                    src,
                    i,
                    format!("lexical error: karakter tidak dikenal '{ch}'"),
                ));
            }
        }
    }
    Ok(out)
}

// ============================= AST =============================

/// Literal Haskell subset.
#[derive(Debug, Clone)]
enum Lit {
    I(i64),
    D(f64),
    B(bool),
    S(String),
}

/// Pola parameter definisi/lambda.
#[derive(Debug, Clone)]
enum Pat {
    Var(String),
    Wild,
    PInt(i64),
    PBool(bool),
}

/// Jenis node ekspresi.
#[derive(Debug, Clone)]
enum EK {
    Lit(Lit),
    Var(String),
    Neg(Box<Expr>),
    /// Operator biner (simbol atau `div`/`mod`/`quot`/`rem`).
    Bin(String, Box<Expr>, Box<Expr>),
    App(Box<Expr>, Box<Expr>),
    /// Lambda `\p1 p2 -> body` (pola var/wildcard).
    Lam(Vec<Pat>, Box<Expr>),
    /// `let b1 = e1; b2 = e2 in body`
    Let(Vec<(String, Expr)>, Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    List(Vec<Expr>),
    /// `[a..b]`, `[a,b..c]`; `to == None` berarti range tanpa batas (error).
    Range(Box<Expr>, Option<Box<Expr>>, Option<Box<Expr>>),
    /// `(+)` sebagai nilai fungsi.
    OpFun(String),
    /// List comprehension `[body | qual1, qual2, ...]`.
    Comp(Box<Expr>, Vec<Qual>),
}

/// Satu kualifier list comprehension.
/// (posisi error per bagian kualifier diambil dari ekspresinya sendiri.)
#[derive(Debug, Clone)]
struct Qual(QualK);

/// Jenis kualifier comprehension.
#[derive(Debug, Clone)]
enum QualK {
    /// `pat <- expr` (generator; pola var/wildcard).
    Gen(Pat, Box<Expr>),
    /// `let b1 = e1; b2 = e2` (binding lokal, rekursif).
    Let(Vec<(String, Expr)>),
    /// Guard boolean.
    Guard(Box<Expr>),
}

/// Ekspresi dengan posisi byte untuk pesan error runtime.
#[derive(Debug, Clone)]
struct Expr {
    k: EK,
    pos: usize,
}

// ============================= Parser =============================

/// Parser ekspresi over satu grup token (satu baris statement).
struct P<'a> {
    toks: &'a [Tok2],
    i: usize,
    src: &'a str,
}

/// Operator biner yang boleh muncul di dalam sections `(op e)` / `(e op)`.
/// `.`/`$`/`&` disertakan sehingga `(. g)`, `(f .)`, `($ x)`, `(f $)`,
/// `(& f)`, `(x &)` juga valid.
const SEC_OPS: &[&str] = &[
    "+", "-", "*", "/", "^", "**", "++", "==", "/=", "<", "<=", ">", ">=",
    "&&", "||", ":", ".", "$", "&",
];

impl<'a> P<'a> {
    fn new(toks: &'a [Tok2], src: &'a str) -> Self {
        P { toks, i: 0, src }
    }

    fn peek(&self) -> Option<&'a Tok2> {
        self.toks.get(self.i)
    }

    fn bump(&mut self) {
        if self.i < self.toks.len() {
            self.i += 1;
        }
    }

    fn pos_here(&self) -> usize {
        match self.toks.get(self.i) {
            Some(t) => t.pos,
            None => self.toks.last().map(|t| t.pos).unwrap_or(0),
        }
    }

    fn err(&self, pos: usize, msg: impl Into<String>) -> LangError {
        lerr(self.src, pos, msg)
    }

    fn at_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok2 { t: Tok::Sym(x), .. }) if *x == s)
    }

    fn eat_sym(&mut self, s: &str) -> bool {
        if self.at_sym(s) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn expect_sym(&mut self, s: &str) -> Result<(), LangError> {
        if self.eat_sym(s) {
            Ok(())
        } else {
            let got = match self.peek() {
                Some(Tok2 { t, .. }) => format!("{t:?}"),
                None => "akhir baris".to_string(),
            };
            Err(self.err(
                self.pos_here(),
                format!("parse error: expected '{s}', menemukan {got}"),
            ))
        }
    }

    fn at_ident(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok2 { t: Tok::Ident(x), .. }) if x == s)
    }

    fn eat_ident(&mut self, s: &str) -> bool {
        if self.at_ident(s) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn expect_ident(&mut self, what: &str) -> Result<(String, usize), LangError> {
        match self.peek() {
            Some(Tok2 { t: Tok::Ident(x), pos }) => {
                let r = (x.clone(), *pos);
                self.i += 1;
                Ok(r)
            }
            _ => Err(self.err(
                self.pos_here(),
                format!("parse error: expected {what} (identifier)"),
            )),
        }
    }

    fn at_end(&self) -> bool {
        self.i >= self.toks.len()
    }

    /// Apakah token saat ini bisa memulai sebuah atom (argumen aplikasi)?
    fn starts_atom(&self) -> bool {
        match self.peek() {
            Some(Tok2 { t, .. }) => match t {
                Tok::Int(_) | Tok::Double(_) | Tok::Str(_) => true,
                Tok::Ident(x) => !RESERVED.contains(&x.as_str()),
                Tok::Sym(s) => matches!(*s, "(" | "[" | "\\"),
            },
            None => false,
        }
    }

    fn is_sec_op(&self) -> Option<&'static str> {
        match self.peek() {
            Some(Tok2 { t: Tok::Sym(x), .. }) if SEC_OPS.contains(x) => Some(x),
            _ => None,
        }
    }

    // ---- precedence ladder (Haskell fixity) ----

    fn parse_expr(&mut self) -> Result<Expr, LangError> {
        self.parse_dollar()
    }

    /// `$` (infixr 0): `f $ x` = `f x` — aplikasi dengan precedence
    /// terendah, kanan-asosiatif (`f $ g $ h` = `f (g h)`).
    fn parse_dollar(&mut self) -> Result<Expr, LangError> {
        let l = self.parse_amp()?;
        if self.at_sym("$") {
            let pos = self.pos_here();
            self.bump();
            let r = self.parse_dollar()?;
            return Ok(Expr { k: EK::App(Box::new(l), Box::new(r)), pos });
        }
        Ok(l)
    }

    /// `&` (infixl 1): `x & f` = `f x` — aplikasi terbalik (`flip ($)`),
    /// kiri-asosiatif (`x & f & g` = `g (f x)`).
    fn parse_amp(&mut self) -> Result<Expr, LangError> {
        let mut l = self.parse_or()?;
        while self.at_sym("&") {
            let pos = self.pos_here();
            self.bump();
            let r = self.parse_or()?;
            l = Expr { k: EK::App(Box::new(r), Box::new(l)), pos };
        }
        Ok(l)
    }

    fn parse_or(&mut self) -> Result<Expr, LangError> {
        let l = self.parse_and()?;
        if self.at_sym("||") {
            let pos = self.pos_here();
            self.bump();
            let r = self.parse_or()?;
            return Ok(Expr { k: EK::Bin("||".into(), Box::new(l), Box::new(r)), pos });
        }
        Ok(l)
    }

    fn parse_and(&mut self) -> Result<Expr, LangError> {
        let l = self.parse_cmp()?;
        if self.at_sym("&&") {
            let pos = self.pos_here();
            self.bump();
            let r = self.parse_and()?;
            return Ok(Expr { k: EK::Bin("&&".into(), Box::new(l), Box::new(r)), pos });
        }
        Ok(l)
    }

    fn parse_cmp(&mut self) -> Result<Expr, LangError> {
        let l = self.parse_cons()?;
        let op = match self.peek() {
            Some(Tok2 { t: Tok::Sym(x), .. })
                if matches!(*x, "==" | "/=" | "<" | "<=" | ">" | ">=") =>
            {
                Some(*x)
            }
            _ => None,
        };
        if let Some(op) = op {
            let pos = self.pos_here();
            self.bump();
            let r = self.parse_cons()?;
            return Ok(Expr { k: EK::Bin(op.into(), Box::new(l), Box::new(r)), pos });
        }
        Ok(l)
    }

    fn parse_cons(&mut self) -> Result<Expr, LangError> {
        let l = self.parse_add()?;
        for op in [":", "++"] {
            if self.at_sym(op) {
                let pos = self.pos_here();
                self.bump();
                let r = self.parse_cons()?;
                return Ok(Expr { k: EK::Bin(op.into(), Box::new(l), Box::new(r)), pos });
            }
        }
        Ok(l)
    }

    fn parse_add(&mut self) -> Result<Expr, LangError> {
        let mut l = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Some(Tok2 { t: Tok::Sym(x), .. }) if matches!(*x, "+" | "-") => *x,
                _ => break,
            };
            let pos = self.pos_here();
            self.bump();
            let r = self.parse_mul()?;
            l = Expr { k: EK::Bin(op.into(), Box::new(l), Box::new(r)), pos };
        }
        Ok(l)
    }

    fn parse_mul(&mut self) -> Result<Expr, LangError> {
        let mut l = self.parse_unary()?;
        loop {
            let op: String = match self.peek() {
                Some(Tok2 { t: Tok::Sym(x), .. }) if matches!(*x, "*" | "/") => (*x).to_string(),
                Some(Tok2 { t: Tok::Ident(x), .. })
                    if matches!(x.as_str(), "div" | "mod" | "quot" | "rem") =>
                {
                    x.clone()
                }
                _ => break,
            };
            let pos = self.pos_here();
            self.bump();
            let r = self.parse_unary()?;
            l = Expr { k: EK::Bin(op, Box::new(l), Box::new(r)), pos };
        }
        Ok(l)
    }

    fn parse_unary(&mut self) -> Result<Expr, LangError> {
        if self.at_sym("-") {
            let pos = self.pos_here();
            self.bump();
            let e = self.parse_unary()?;
            return Ok(Expr { k: EK::Neg(Box::new(e)), pos });
        }
        self.parse_pow()
    }

    fn parse_pow(&mut self) -> Result<Expr, LangError> {
        let base = self.parse_dot()?;
        let op = match self.peek() {
            Some(Tok2 { t: Tok::Sym(x), .. }) if matches!(*x, "^" | "**") => *x,
            _ => return Ok(base),
        };
        let pos = self.pos_here();
        self.bump();
        // Right-assoc: eksponen di-parse pada level unary agar `2^3^2`
        // menjadi 2^(3^2) dan `2 ^ -1` tetap bisa ditulis.
        let e = self.parse_unary()?;
        Ok(Expr { k: EK::Bin(op.into(), Box::new(base), Box::new(e)), pos })
    }

    /// `.` (infixr 9): komposisi fungsi `f . g`. Mengikat lebih ketat
    /// daripada `^` (infixr 8) dan lebih longgar daripada aplikasi (10),
    /// sehingga `f . g x` = `f . (g x)` dan `f . g ^ 2` = `(f . g) ^ 2`.
    /// Kanan-asosiatif: `f . g . h` = `f . (g . h)`.
    fn parse_dot(&mut self) -> Result<Expr, LangError> {
        let l = self.parse_app()?;
        if self.at_sym(".") {
            let pos = self.pos_here();
            self.bump();
            let r = self.parse_dot()?;
            return Ok(Expr { k: EK::Bin(".".into(), Box::new(l), Box::new(r)), pos });
        }
        Ok(l)
    }

    fn parse_app(&mut self) -> Result<Expr, LangError> {
        let mut e = self.parse_atom()?;
        while self.starts_atom() {
            let a = self.parse_atom()?;
            let pos = e.pos;
            e = Expr { k: EK::App(Box::new(e), Box::new(a)), pos };
        }
        Ok(e)
    }

    fn mk_var(name: &str, pos: usize) -> Expr {
        Expr { k: EK::Var(name.to_string()), pos }
    }

    fn parse_atom(&mut self) -> Result<Expr, LangError> {
        let tok = match self.peek() {
            Some(t) => t.clone(),
            None => return Err(self.err(self.pos_here(), "parse error: ekspresi tidak lengkap")),
        };
        let pos = tok.pos;
        match &tok.t {
            Tok::Int(v) => {
                self.bump();
                Ok(Expr { k: EK::Lit(Lit::I(*v)), pos })
            }
            Tok::Double(v) => {
                self.bump();
                Ok(Expr { k: EK::Lit(Lit::D(*v)), pos })
            }
            Tok::Str(s) => {
                let s = s.clone();
                self.bump();
                Ok(Expr { k: EK::Lit(Lit::S(s)), pos })
            }
            Tok::Ident(name) => {
                let name = name.clone();
                match name.as_str() {
                    "True" => {
                        self.bump();
                        Ok(Expr { k: EK::Lit(Lit::B(true)), pos })
                    }
                    "False" => {
                        self.bump();
                        Ok(Expr { k: EK::Lit(Lit::B(false)), pos })
                    }
                    "let" => self.parse_let(),
                    "if" => {
                        self.bump();
                        let c = self.parse_expr()?;
                        self.expect_keyword("then")?;
                        let t = self.parse_expr()?;
                        self.expect_keyword("else")?;
                        let e = self.parse_expr()?;
                        Ok(Expr { k: EK::If(Box::new(c), Box::new(t), Box::new(e)), pos })
                    }
                    _ if RESERVED.contains(&name.as_str()) => Err(self.err(
                        pos,
                        format!("parse error: kata kunci '{name}' tidak boleh di sini"),
                    )),
                    _ => {
                        self.bump();
                        Ok(Self::mk_var(&name, pos))
                    }
                }
            }
            Tok::Sym("(") => self.parse_paren(),
            Tok::Sym("[") => self.parse_list(),
            Tok::Sym("\\") => self.parse_lambda(),
            _ => Err(self.err(
                pos,
                format!("parse error: token tidak terduga {tok:?}"),
            )),
        }
    }

    fn expect_keyword(&mut self, kw: &str) -> Result<(), LangError> {
        if self.eat_ident(kw) {
            Ok(())
        } else {
            Err(self.err(
                self.pos_here(),
                format!("parse error: expected '{kw}'"),
            ))
        }
    }

    /// `(...)`: grup, operator `(+)`, negasi `(-e)`, atau section
    /// `(^2)` / `(2^)`.
    fn parse_paren(&mut self) -> Result<Expr, LangError> {
        let open_pos = self.pos_here();
        self.bump(); // '('
        const SEC_VAR: &str = " ghc#sec ";
        // 1. Op di awal: `(+)`, `(^2)`, `(-e)` (negasi ala Haskell).
        if let Some(op) = self.is_sec_op() {
            let op = op.to_string();
            self.bump();
            if self.at_sym(")") {
                self.bump();
                return Ok(Expr { k: EK::OpFun(op), pos: open_pos });
            }
            let e = self.parse_expr()?;
            self.expect_sym(")")?;
            if op == "-" {
                return Ok(Expr { k: EK::Neg(Box::new(e)), pos: open_pos });
            }
            // kiri section: \x -> x op e
            return Ok(Expr {
                k: EK::Lam(
                    vec![Pat::Var(SEC_VAR.to_string())],
                    Box::new(Expr {
                        k: EK::Bin(op, Box::new(Self::mk_var(SEC_VAR, open_pos)), Box::new(e)),
                        pos: open_pos,
                    }),
                ),
                pos: open_pos,
            });
        }
        // 2. Kanan-section `(e op)`: dicek via lookahead SEBELUM parse_expr
        //    agar operator (mis. `^` pada `(2^)`) tidak dilahap greedy.
        if let Some((close_j, sec_op)) = self.peek_right_section() {
            let sub_toks = &self.toks[self.i..close_j - 1];
            let mut sub = P::new(sub_toks, self.src);
            let e1 = sub.parse_expr()?;
            self.i = close_j + 1; // lewati op dan ')'
            return Ok(Expr {
                k: EK::Lam(
                    vec![Pat::Var(SEC_VAR.to_string())],
                    Box::new(Expr {
                        k: EK::Bin(
                            sec_op.to_string(),
                            Box::new(e1),
                            Box::new(Self::mk_var(SEC_VAR, open_pos)),
                        ),
                        pos: open_pos,
                    }),
                ),
                pos: open_pos,
            });
        }
        // 3. Grup biasa `(e)` atau biner dalam kurung `(a - b)`.
        let e1 = self.parse_expr()?;
        if let Some(op) = self.is_sec_op() {
            let op = op.to_string();
            self.bump();
            let r = self.parse_expr()?;
            self.expect_sym(")")?;
            return Ok(Expr { k: EK::Bin(op, Box::new(e1), Box::new(r)), pos: open_pos });
        }
        self.expect_sym(")")?;
        Ok(e1)
    }

    /// Deteksi pola kanan-section `(expr op)`: op tepat sebelum ')' penutup.
    /// Kembalikan (indeks ')', operator).
    fn peek_right_section(&self) -> Option<(usize, &'static str)> {
        let mut depth = 0usize;
        let mut j = self.i;
        while j < self.toks.len() {
            match &self.toks[j].t {
                Tok::Sym("(") | Tok::Sym("[") => depth += 1,
                Tok::Sym(")") | Tok::Sym("]") => {
                    if depth == 0 {
                        if j == self.i {
                            return None;
                        }
                        if let Tok2 { t: Tok::Sym(op), .. } = &self.toks[j - 1] {
                            if SEC_OPS.contains(op) && j >= self.i + 2 {
                                let op: &'static str = op;
                                return Some((j, op));
                            }
                        }
                        return None;
                    }
                    depth -= 1;
                }
                _ => {}
            }
            j += 1;
        }
        None
    }

    /// `[...]`: list literal `[]`/`[1,2]`, range `[a..b]`/`[a,b..c]`, atau
    /// comprehension `[body | qual, ...]` (generator `pat <- list`, `let`,
    /// guard boolean).
    fn parse_list(&mut self) -> Result<Expr, LangError> {
        let open_pos = self.pos_here();
        self.bump(); // '['
        if self.eat_sym("]") {
            return Ok(Expr { k: EK::List(Vec::new()), pos: open_pos });
        }
        let e1 = self.parse_expr()?;
        if self.at_sym("|") {
            return self.parse_comprehension(open_pos, e1);
        }
        if self.eat_sym(",") {
            let e2 = self.parse_expr()?;
            if self.eat_sym("..") {
                let to = self.parse_range_tail()?;
                return Ok(Expr {
                    k: EK::Range(Box::new(e1), Some(Box::new(e2)), to.map(Box::new)),
                    pos: open_pos,
                });
            }
            let mut items = vec![e1, e2];
            while self.eat_sym(",") {
                items.push(self.parse_expr()?);
            }
            self.expect_sym("]")?;
            return Ok(Expr { k: EK::List(items), pos: open_pos });
        }
        if self.eat_sym("..") {
            let to = self.parse_range_tail()?;
            return Ok(Expr {
                k: EK::Range(Box::new(e1), None, to.map(Box::new)),
                pos: open_pos,
            });
        }
        self.expect_sym("]")?;
        Ok(Expr { k: EK::List(vec![e1]), pos: open_pos })
    }

    /// Setelah `..`: batas atas opsional hingga `]`.
    fn parse_range_tail(&mut self) -> Result<Option<Expr>, LangError> {
        if self.at_sym("]") {
            Err(self.err(
                self.pos_here(),
                "parse error: range tak hingga tidak didukung subset ini",
            ))
        } else {
            let e = self.parse_expr()?;
            self.expect_sym("]")?;
            Ok(Some(e))
        }
    }

    /// `[body | quals...]` — setelah `|` dipastikan ada.
    fn parse_comprehension(&mut self, open_pos: usize, body: Expr) -> Result<Expr, LangError> {
        self.bump(); // '|'
        let mut quals = Vec::new();
        loop {
            if self.eat_ident("let") {
                let mut binds = Vec::new();
                loop {
                    let (n, e) = parse_binding(self)?;
                    binds.push((n, e));
                    if self.eat_sym(";") {
                        continue;
                    }
                    break;
                }
                quals.push(Qual(QualK::Let(binds)));
            } else if self.qual_is_gen() {
                let pat = parse_pat(self)?;
                self.expect_sym("<-")?;
                let le = self.parse_expr()?;
                quals.push(Qual(QualK::Gen(pat, Box::new(le))));
            } else {
                let g = self.parse_expr()?;
                quals.push(Qual(QualK::Guard(Box::new(g))));
            }
            if self.eat_sym(",") {
                continue;
            }
            break;
        }
        self.expect_sym("]")?;
        Ok(Expr { k: EK::Comp(Box::new(body), quals), pos: open_pos })
    }

    /// Kualifier berikut berbentuk generator `pat <- expr`? (ident/nilai
    /// literal lalu `<-`).
    fn qual_is_gen(&self) -> bool {
        match self.peek().map(|t| &t.t) {
            Some(Tok::Ident(x)) if !RESERVED.contains(&x.as_str()) => {}
            Some(Tok::Int(_)) => {}
            _ => return false,
        }
        matches!(
            self.toks.get(self.i + 1).map(|t| &t.t),
            Some(Tok::Sym("<-"))
        )
    }

    /// `\x y -> body` (pola var/wildcard).
    fn parse_lambda(&mut self) -> Result<Expr, LangError> {
        let pos = self.pos_here();
        self.bump(); // '\'
        let mut pats = Vec::new();
        while self.starts_pat() {
            pats.push(parse_pat(self)?);
        }
        if pats.is_empty() {
            return Err(self.err(pos, "parse error: lambda tanpa parameter"));
        }
        if !self.eat_sym("->") {
            return Err(self.err(
                self.pos_here(),
                "parse error: expected '->' dalam lambda",
            ));
        }
        let body = self.parse_expr()?;
        Ok(Expr { k: EK::Lam(pats, Box::new(body)), pos })
    }

    /// `let b1 = e1; b2 = e2 in body`.
    fn parse_let(&mut self) -> Result<Expr, LangError> {
        let pos = self.pos_here();
        self.bump(); // 'let'
        let mut binds = Vec::new();
        loop {
            let (n, e) = parse_binding(self)?;
            binds.push((n, e));
            if self.eat_sym(";") {
                continue;
            }
            break;
        }
        if !self.eat_ident("in") {
            return Err(self.err(
                self.pos_here(),
                "parse error: expected 'in' setelah binding let",
            ));
        }
        let body = self.parse_expr()?;
        Ok(Expr { k: EK::Let(binds, Box::new(body)), pos })
    }

    /// Apakah token saat ini bisa menjadi pola parameter definisi?
    fn starts_pat(&self) -> bool {
        matches!(
            self.peek().map(|t| &t.t),
            Some(Tok::Int(_)) | Some(Tok::Ident(_))
        )
    }
}

// ============================= Program =============================

/// Satu klausa persamaan definisi (mendukung guards & `where`).
#[derive(Debug, Clone)]
struct Clause {
    pats: Vec<Pat>,
    guards: Vec<(Expr, Expr)>,
    /// `None` bila klausa hanya guards.
    body: Option<Expr>,
    wheres: Vec<(String, Expr)>,
    /// Fungsi multi-klausa di `where` (dijadikan Def lokal).
    wdefs: Vec<Rc<Def>>,
    pos: usize,
}

/// Definisi fungsi/konstanta top-level (multi-klausa).
#[derive(Debug, Clone)]
struct Def {
    name: String,
    clauses: Vec<Clause>,
    pos: usize,
}

/// Program hasil parse: definisi + statement ekspresi.
#[derive(Debug, Clone)]
struct Program {
    defs: Vec<Def>,
    exprs: Vec<Expr>,
}

/// Satu baris sumber yang sudah di-lex (indentasi dipakai untuk layout `where`).
struct LLine {
    indent: usize,
    toks: Vec<Tok2>,
}

/// Token bisa menjadi pola parameter?
fn is_pat_tok(t: &Tok) -> bool {
    match t {
        Tok::Int(_) => true,
        Tok::Ident(x) => !RESERVED.contains(&x.as_str()),
        _ => false,
    }
}

/// Bentuk `name params... = ...` atau `name params... | ...`?
fn is_def_form(toks: &[Tok2]) -> bool {
    match &toks[0].t {
        Tok::Ident(x) => {
            if RESERVED.contains(&x.as_str()) {
                return false;
            }
            let mut i = 1;
            while i < toks.len() && is_pat_tok(&toks[i].t) {
                i += 1;
            }
            matches!(
                toks.get(i).map(|t| &t.t),
                Some(Tok::Sym("=")) | Some(Tok::Sym("|"))
            )
        }
        _ => false,
    }
}

fn parse_pat(p: &mut P) -> Result<Pat, LangError> {
    let (tok, pos) = match p.peek() {
        Some(t) => (t.t.clone(), t.pos),
        None => return Err(p.err(p.pos_here(), "parse error: pola tidak lengkap")),
    };
    match tok {
        Tok::Ident(x) => {
            p.bump();
            match x.as_str() {
                "_" => Ok(Pat::Wild),
                "True" => Ok(Pat::PBool(true)),
                "False" => Ok(Pat::PBool(false)),
                s if RESERVED.contains(&s) => Err(p.err(
                    pos,
                    "parse error: kata kunci tidak bisa menjadi pola",
                )),
                _ => Ok(Pat::Var(x)),
            }
        }
        Tok::Int(v) => {
            p.bump();
            Ok(Pat::PInt(v))
        }
        _ => Err(p.err(pos, "parse error: pola parameter tidak valid")),
    }
}

/// Rantai guard `| c1 = e1 | c2 = e2 ...`.
fn parse_guard_chain(p: &mut P, guards: &mut Vec<(Expr, Expr)>) -> Result<(), LangError> {
    while p.at_sym("|") {
        p.bump();
        let c = p.parse_expr()?;
        p.expect_sym("=")?;
        let b = p.parse_expr()?;
        guards.push((c, b));
    }
    Ok(())
}

/// `where` di akhir baris + bindings inline `a = 1; b = 2`.
fn parse_inline_where(p: &mut P, wheres: &mut Vec<(String, Expr)>) -> Result<(), LangError> {
    if p.eat_ident("where") && !p.at_end() {
        loop {
            let (n, e) = parse_binding(p)?;
            wheres.push((n, e));
            if p.eat_sym(";") {
                continue;
            }
            break;
        }
    }
    Ok(())
}

/// Binding mentah `name pats... = expr` (tanpa desugar lambda).
fn parse_binding_raw(p: &mut P) -> Result<(String, usize, Vec<Pat>, Expr), LangError> {
    let (name, pos) = p.expect_ident("binding")?;
    let mut pats = Vec::new();
    while p.starts_pat() {
        pats.push(parse_pat(p)?);
    }
    p.expect_sym("=")?;
    let body = p.parse_expr()?;
    Ok((name, pos, pats, body))
}

/// Binding `name params... = expr` (dengan params -> lambda).
fn parse_binding(p: &mut P) -> Result<(String, Expr), LangError> {
    let (name, pos, pats, body) = parse_binding_raw(p)?;
    let e = if pats.is_empty() {
        body
    } else {
        Expr { k: EK::Lam(pats, Box::new(body)), pos }
    };
    Ok((name, e))
}

/// Parse seluruh sumber menjadi program (statement per baris; definisi
/// top-level mulai di kolom 0, binding `where` boleh menjorok).
fn parse_program(source: &str) -> Result<Program, LangError> {
    let mut lines: Vec<LLine> = Vec::new();
    let mut off = 0usize;
    for raw in source.split('\n') {
        let trimmed = raw.trim_start();
        let indent = raw.len() - trimmed.len();
        let skip = trimmed.is_empty() || trimmed.starts_with("--");
        if !skip {
            let toks = lex_line(source, off, off + raw.len())?;
            if !toks.is_empty() {
                lines.push(LLine { indent, toks });
            }
        }
        off += raw.len() + 1;
    }

    let mut defs: Vec<Def> = Vec::new();
    let mut exprs: Vec<Expr> = Vec::new();
    let mut li = 0usize;
    while li < lines.len() {
        let toks = lines[li].toks.clone();

        // Lanjutan guard `| ...` untuk klausa terakhir.
        if matches!(toks[0].t, Tok::Sym("|")) {
            let pos0 = toks[0].pos;
            let clause = last_clause_mut(&mut defs, pos0, source)?;
            let mut p = P::new(&toks, source);
            parse_guard_chain(&mut p, &mut clause.guards)?;
            parse_inline_where(&mut p, &mut clause.wheres)?;
            if !p.at_end() {
                return Err(p.err(p.pos_here(), "parse error: token berlebih setelah guard"));
            }
            li += 1;
            continue;
        }

        // Blok `where` untuk klausa terakhir.
        if matches!(&toks[0].t, Tok::Ident(x) if x == "where") {
            let pos0 = toks[0].pos;
            let clause = last_clause_mut(&mut defs, pos0, source)?;
            {
                let mut p = P::new(&toks, source);
                // parse_inline_where memakan 'where' + binding inline
                // (`where lim = 5` atau `where` berdiri sendiri)
                parse_inline_where(&mut p, &mut clause.wheres)?;
            }
            li += 1;
            // Baris menjorok berikutnya: binding `where` (nilai atau fungsi
            // multi-klausa; baris dengan nama sama digabung jadi satu Def).
            let mut pend: Option<Def> = None;
            while li < lines.len() && lines[li].indent > 0 && is_def_form(&lines[li].toks) {
                let bt = lines[li].toks.clone();
                let mut p = P::new(&bt, source);
                let (n, bpos, pats, e) = parse_binding_raw(&mut p)?;
                if !p.at_end() {
                    return Err(p.err(p.pos_here(), "parse error: token berlebih di binding where"));
                }
                if pats.is_empty() {
                    if let Some(d) = pend.take() {
                        clause.wdefs.push(Rc::new(d));
                    }
                    clause.wheres.push((n, e));
                } else {
                    let clause_b = Clause {
                        pats,
                        guards: Vec::new(),
                        body: Some(e),
                        wheres: Vec::new(),
                        wdefs: Vec::new(),
                        pos: bpos,
                    };
                    match &mut pend {
                        Some(d) if d.name == n && d.clauses[0].pats.len() == clause_b.pats.len() => {
                            d.clauses.push(clause_b);
                        }
                        _ => {
                            if let Some(d) = pend.take() {
                                clause.wdefs.push(Rc::new(d));
                            }
                            pend = Some(Def { name: n, clauses: vec![clause_b], pos: 0 });
                        }
                    }
                }
                li += 1;
            }
            if let Some(d) = pend.take() {
                clause.wdefs.push(Rc::new(d));
            }
            continue;
        }

        // Definisi top-level `f x y = ...` / `f x | guard = ...`.
        if is_def_form(&toks) {
            let (name, name_pos) = match &toks[0].t {
                Tok::Ident(x) => (x.clone(), toks[0].pos),
                _ => unreachable!(),
            };
            let mut p = P::new(&toks, source);
            p.bump(); // nama
            let mut pats = Vec::new();
            while p.starts_pat() {
                pats.push(parse_pat(&mut p)?);
            }
            let mut clause = Clause {
                pats,
                guards: Vec::new(),
                body: None,
                wheres: Vec::new(),
                wdefs: Vec::new(),
                pos: name_pos,
            };
            if p.eat_sym("=") {
                clause.body = Some(p.parse_expr()?);
            } else if p.at_sym("|") {
                parse_guard_chain(&mut p, &mut clause.guards)?;
            } else {
                return Err(p.err(p.pos_here(), "parse error: expected '=' atau '|'"));
            }
            parse_inline_where(&mut p, &mut clause.wheres)?;
            if !p.at_end() {
                return Err(p.err(p.pos_here(), "parse error: token berlebih setelah definisi"));
            }
            if clause.body.is_none() && clause.guards.is_empty() {
                return Err(lerr(
                    source,
                    name_pos,
                    format!("parse error: definisi '{name}' tanpa body"),
                ));
            }
            if let Some(prev) = defs.last_mut() {
                if prev.name == name {
                    if prev.clauses[0].pats.len() != clause.pats.len() {
                        return Err(lerr(
                            source,
                            name_pos,
                            format!(
                                "parse error: fungsi '{name}' didefinisikan dengan jumlah pola berbeda"
                            ),
                        ));
                    }
                    prev.clauses.push(clause);
                } else {
                    defs.push(Def { name, clauses: vec![clause], pos: name_pos });
                }
            } else {
                defs.push(Def { name, clauses: vec![clause], pos: name_pos });
            }
            li += 1;
            continue;
        }

        // Statement ekspresi biasa.
        let mut p = P::new(&toks, source);
        let e = p.parse_expr()?;
        if !p.at_end() {
            return Err(p.err(p.pos_here(), "parse error: token berlebih setelah ekspresi"));
        }
        exprs.push(e);
        li += 1;
    }
    Ok(Program { defs, exprs })
}

/// Ambil klausa terakhir dari definisi terakhir (untuk `|` lanjutan & `where`).
fn last_clause_mut<'d>(
    defs: &'d mut [Def],
    pos: usize,
    src: &str,
) -> Result<&'d mut Clause, LangError> {
    match defs.last_mut().and_then(|d| d.clauses.last_mut()) {
        Some(c) => Ok(c),
        None => Err(lerr(src, pos, "parse error: klausa di luar definisi")),
    }
}

// ============================= Nilai & Environment =============================

type REnv = Rc<Env>;

/// Environment imutabel dengan interior mutability untuk thunks rekursif.
struct Env {
    map: RefCell<HashMap<String, Bnd>>,
    parent: Option<REnv>,
}

/// Binding di environment.
#[derive(Clone)]
enum Bnd {
    Val(HVal),
    /// Ekspresi yang dievaluasi on-demand (binding `let`/`where`).
    Thunk(Expr, REnv),
    /// Referensi ke definisi top-level.
    Fn(Rc<Def>),
}

/// Closure lambda (menangkap environment definisinya).
struct Closure {
    pats: Vec<Pat>,
    body: Expr,
    env: REnv,
}

/// Fungsi first-class.
#[derive(Clone)]
enum HFn {
    Builtin(&'static str),
    PartialBuiltin(&'static str, Vec<HVal>),
    /// Operator sebagai nilai, mis. `(+)`.
    Op(String),
    /// Operator biner dengan operand kiri terkumpul.
    OpPend(String, Box<HVal>),
    /// Komposisi `f . g` — diterapkan ke `x` sebagai `f (g x)`.
    Comp(Box<HVal>, Box<HVal>),
    Closure(Rc<Closure>),
    /// Referensi definisi + environment asalnya (untuk scoping `where`).
    Def(Rc<Def>, REnv),
    PartialDef(Rc<Def>, Vec<HVal>, REnv),
}

/// Nilai dinamis Haskell subset.
#[derive(Clone)]
enum HVal {
    I(i64),
    D(f64),
    B(bool),
    S(String),
    L(Vec<HVal>),
    F(HFn),
}

/// Tabel definisi global program.
struct ProgMap {
    defs: HashMap<String, Rc<Def>>,
    order: Vec<String>,
}

/// Konteks evaluasi: budget langkah & kedalaman rekursi.
struct Cx<'a> {
    prog: &'a ProgMap,
    src: &'a str,
    steps: u64,
    depth: u32,
}

const STEP_BUDGET: u64 = 2_000_000;
const DEPTH_LIMIT: u32 = 100;
const RANGE_CAP: usize = 1_000_000;
/// Batas materialisasi `iterate f x` (evaluasi subset ini eager; `iterate`
/// tidak bisa benar-benar tak hingga — deviation terdokumentasi).
const ITER_CAP: usize = 10_000;

fn hv_type(v: &HVal) -> &'static str {
    match v {
        HVal::I(_) => "Int",
        HVal::D(_) => "Double",
        HVal::B(_) => "Bool",
        HVal::S(_) => "String",
        HVal::L(_) => "list",
        HVal::F(_) => "fungsi",
    }
}

fn type_err(cx: &Cx, pos: usize, what: &str, expected: &str, got: &HVal) -> LangError {
    lerr(
        cx.src,
        pos,
        format!("type mismatch: {what} mengharapkan {expected}, mendapat {}", hv_type(got)),
    )
}

// ============================= Evaluator =============================

fn eval_expr(e: &Expr, env: &REnv, cx: &mut Cx) -> Result<HVal, LangError> {
    cx.steps += 1;
    if cx.steps > STEP_BUDGET {
        return Err(lerr(
            cx.src,
            e.pos,
            "runtime error: budget evaluasi terlampaui (kemungkinan rekursi tak hingga)",
        ));
    }
    match &e.k {
        EK::Lit(l) => Ok(match l {
            Lit::I(v) => HVal::I(*v),
            Lit::D(v) => HVal::D(*v),
            Lit::B(b) => HVal::B(*b),
            Lit::S(s) => HVal::S(s.clone()),
        }),
        EK::Var(name) => lookup(name, e.pos, env, cx),
        EK::Neg(x) => {
            let v = eval_expr(x, env, cx)?;
            match v {
                HVal::I(i) => Ok(HVal::I(i.checked_neg().ok_or_else(|| {
                    lerr(cx.src, e.pos, "runtime error: arithmetic overflow")
                })?)),
                HVal::D(d) => Ok(HVal::D(-d)),
                other => Err(type_err(cx, e.pos, "negasi", "angka", &other)),
            }
        }
        EK::Bin(op, l, r) => eval_bin(op, l, r, e.pos, env, cx),
        EK::App(f, a) => {
            let fv = eval_expr(f, env, cx)?;
            let av = eval_expr(a, env, cx)?;
            apply_fn(fv, av, e.pos, cx)
        }
        EK::Lam(pats, body) => Ok(HVal::F(HFn::Closure(Rc::new(Closure {
            pats: pats.clone(),
            body: (**body).clone(),
            env: env.clone(),
        })))),
        EK::Let(binds, body) => {
            let env2: REnv =
                Rc::new(Env { map: RefCell::new(HashMap::new()), parent: Some(env.clone()) });
            for (n, be) in binds {
                env2
                    .map
                    .borrow_mut()
                    .insert(n.clone(), Bnd::Thunk(be.clone(), env2.clone()));
            }
            eval_expr(body, &env2, cx)
        }
        EK::If(c, t, els) => {
            let cv = eval_expr(c, env, cx)?;
            match cv {
                HVal::B(true) => eval_expr(t, env, cx),
                HVal::B(false) => eval_expr(els, env, cx),
                other => Err(type_err(cx, c.pos, "kondisi if", "Bool", &other)),
            }
        }
        EK::List(items) => {
            let mut out = Vec::with_capacity(items.len());
            for it in items {
                out.push(eval_expr(it, env, cx)?);
            }
            Ok(HVal::L(out))
        }
        EK::Range(from, next, to) => {
            eval_range(from, next.as_deref(), to.as_deref(), e.pos, env, cx)
        }
        EK::OpFun(op) => Ok(HVal::F(HFn::Op(op.clone()))),
        EK::Comp(body, quals) => {
            let mut out = Vec::new();
            eval_comp(body, quals, 0, env, &mut out, cx)?;
            Ok(HVal::L(out))
        }
    }
}

/// Evaluasi list comprehension `[body | quals...]` (rekursi per kualifier;
/// generator berikutnya nested di dalam generator sebelumnya, urutan J-style
/// ala Haskell: kualifier terakhir berputar tercepat).
fn eval_comp(
    body: &Expr,
    quals: &[Qual],
    qi: usize,
    env: &REnv,
    out: &mut Vec<HVal>,
    cx: &mut Cx,
) -> Result<(), LangError> {
    let Some(q) = quals.get(qi) else {
        out.push(eval_expr(body, env, cx)?);
        return Ok(());
    };
    match &q.0 {
        QualK::Gen(pat, le) => {
            let lv = eval_expr(le, env, cx)?;
            let xs = match &lv {
                HVal::L(xs) => xs,
                other => {
                    return Err(type_err(cx, le.pos, "generator '<-'", "list", other));
                }
            };
            for x in xs {
                if let Some(binds) = match_pat(pat, x) {
                    let env2 = bind_env(binds, env);
                    eval_comp(body, quals, qi + 1, &env2, out, cx)?;
                }
            }
            Ok(())
        }
        QualK::Let(binds) => {
            // Binding `let` rekursif (thunk yang merujuk env-nya sendiri).
            let env2: REnv =
                Rc::new(Env { map: RefCell::new(HashMap::new()), parent: Some(env.clone()) });
            for (n, be) in binds {
                env2
                    .map
                    .borrow_mut()
                    .insert(n.clone(), Bnd::Thunk(be.clone(), env2.clone()));
            }
            eval_comp(body, quals, qi + 1, &env2, out, cx)
        }
        QualK::Guard(g) => match eval_expr(g, env, cx)? {
            HVal::B(true) => eval_comp(body, quals, qi + 1, env, out, cx),
            HVal::B(false) => Ok(()),
            other => Err(type_err(cx, g.pos, "kondisi comprehension", "Bool", &other)),
        },
    }
}

fn lookup(name: &str, pos: usize, env: &REnv, cx: &mut Cx) -> Result<HVal, LangError> {
    let mut cur = Some(env.clone());
    while let Some(e) = cur {
        let hit = e.map.borrow_mut().get(name).cloned();
        if let Some(b) = hit {
            return match b {
                Bnd::Val(v) => Ok(v),
                Bnd::Thunk(ex, e2) => eval_expr(&ex, &e2, cx),
                // Definisi nullary langsung dievaluasi (bukan nilai fungsi).
                Bnd::Fn(d) => {
                    if d.clauses[0].pats.is_empty() {
                        apply_def(&d, Vec::new(), pos, cx, &e)
                    } else {
                        Ok(HVal::F(HFn::Def(d, e.clone())))
                    }
                }
            };
        }
        cur = e.parent.clone();
    }
    // Definisi top-level: environment asal = env global kosong.
    if let Some(d) = cx.prog.defs.get(name) {
        let g: REnv = Rc::new(Env { map: RefCell::new(HashMap::new()), parent: None });
        if d.clauses[0].pats.is_empty() {
            return apply_def(d, Vec::new(), pos, cx, &g);
        }
        return Ok(HVal::F(HFn::Def(d.clone(), g)));
    }
    match name {
        "pi" => return Ok(HVal::D(std::f64::consts::PI)),
        "otherwise" => return Ok(HVal::B(true)),
        _ => {}
    }
    if let Some(bn) = builtin_static(name) {
        return Ok(HVal::F(HFn::Builtin(bn)));
    }
    Err(lerr(
        cx.src,
        pos,
        format!("runtime error: variabel '{name}' tidak terdefinisi (not in scope)"),
    ))
}

fn bind_env(binds: Vec<(String, HVal)>, parent: &REnv) -> REnv {
    let mut m = HashMap::new();
    for (n, v) in binds {
        m.insert(n, Bnd::Val(v));
    }
    Rc::new(Env { map: RefCell::new(m), parent: Some(parent.clone()) })
}

fn match_pat(p: &Pat, v: &HVal) -> Option<Vec<(String, HVal)>> {
    match p {
        Pat::Wild => Some(Vec::new()),
        Pat::Var(n) => Some(vec![(n.clone(), v.clone())]),
        Pat::PInt(n) => (matches!(v, HVal::I(x) if *x == *n)).then(Vec::new),
        Pat::PBool(b) => (matches!(v, HVal::B(x) if *x == *b)).then(Vec::new),
    }
}

fn apply_fn(f: HVal, arg: HVal, pos: usize, cx: &mut Cx) -> Result<HVal, LangError> {
    cx.depth += 1;
    if cx.depth > DEPTH_LIMIT {
        cx.depth -= 1;
        return Err(lerr(cx.src, pos, "runtime error: kedalaman rekursi terlampaui"));
    }
    let r = apply_inner(f, arg, pos, cx);
    cx.depth -= 1;
    r
}

fn apply_inner(f: HVal, arg: HVal, pos: usize, cx: &mut Cx) -> Result<HVal, LangError> {
    match f {
        HVal::F(HFn::Def(d, home)) => apply_def(&d, vec![arg], pos, cx, &home),
        HVal::F(HFn::PartialDef(d, mut args, home)) => {
            args.push(arg);
            apply_def(&d, args, pos, cx, &home)
        }
        HVal::F(HFn::Closure(c)) => {
            let mut binds = Vec::new();
            match match_pat(&c.pats[0], &arg) {
                Some(b) => binds.extend(b),
                None => {
                    return Err(lerr(
                        cx.src,
                        pos,
                        "runtime error: pola lambda tidak cocok (non-exhaustive patterns)",
                    ))
                }
            }
            let env2 = bind_env(binds, &c.env);
            if c.pats.len() == 1 {
                eval_expr(&c.body, &env2, cx)
            } else {
                Ok(HVal::F(HFn::Closure(Rc::new(Closure {
                    pats: c.pats[1..].to_vec(),
                    body: c.body.clone(),
                    env: env2,
                }))))
            }
        }
        HVal::F(HFn::Builtin(n)) => builtin_apply(n, vec![arg], pos, cx),
        HVal::F(HFn::PartialBuiltin(n, mut args)) => {
            args.push(arg);
            builtin_apply(n, args, pos, cx)
        }
        HVal::F(HFn::Op(op)) => Ok(HVal::F(HFn::OpPend(op, Box::new(arg)))),
        HVal::F(HFn::OpPend(op, left)) => {
            // `($)`/`(&)` sebagai nilai: aplikasi langsung (binop_val tidak
            // punya akses ke &mut Cx untuk menjalankan fungsi).
            if op == "$" {
                return apply_fn(*left, arg, pos, cx);
            }
            if op == "&" {
                return apply_fn(arg, *left, pos, cx);
            }
            binop_val(&op, &left, &arg, pos, cx)
        }
        HVal::F(HFn::Comp(f, g)) => {
            // `(f . g) x` = `f (g x)`.
            let mid = apply_fn((*g).clone(), arg, pos, cx)?;
            apply_fn((*f).clone(), mid, pos, cx)
        }
        other => Err(lerr(
            cx.src,
            pos,
            format!("runtime error: nilai '{}' dipakai sebagai fungsi", hv_type(&other)),
        )),
    }
}

fn apply_def(
    def: &Rc<Def>,
    args: Vec<HVal>,
    pos: usize,
    cx: &mut Cx,
    home: &REnv,
) -> Result<HVal, LangError> {
    let arity = def.clauses[0].pats.len();
    if args.len() < arity {
        return Ok(HVal::F(HFn::PartialDef(def.clone(), args, home.clone())));
    }
    let call: Vec<HVal> = args[..arity].to_vec();
    // Environment klausa berantai ke environment asal definisi (agar fungsi
    // `where` bisa saling melihat & memanggil diri sendiri).
    let base: REnv = Rc::new(Env { map: RefCell::new(HashMap::new()), parent: Some(home.clone()) });
    let mut fail_pos = pos;
    for clause in &def.clauses {
        let mut binds = Vec::new();
        let mut ok = true;
        for (p, v) in clause.pats.iter().zip(call.iter()) {
            match match_pat(p, v) {
                Some(b) => binds.extend(b),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            continue;
        }
        // Pola cocok; bila nanti semua guard gagal, error menunjuk ke sini.
        fail_pos = clause.pos;
        let env = bind_env(binds, &base);
        // `where` -> thunk & Def lokal yang bisa saling merujuk (rekursif).
        if !clause.wheres.is_empty() {
            for (n, we) in &clause.wheres {
                env.map
                    .borrow_mut()
                    .insert(n.clone(), Bnd::Thunk(we.clone(), env.clone()));
            }
        }
        for d in &clause.wdefs {
            env.map.borrow_mut().insert(d.name.clone(), Bnd::Fn(d.clone()));
        }
        if clause.guards.is_empty() {
            if let Some(b) = &clause.body {
                return eval_expr(b, &env, cx);
            }
        } else {
            // Guard dievaluasi berurutan; gagal semua -> lanjut ke klausa
            // berikut (fall-through ala Haskell).
            for (c, b) in &clause.guards {
                let cv = eval_expr(c, &env, cx)?;
                match cv {
                    HVal::B(true) => return eval_expr(b, &env, cx),
                    HVal::B(false) => {}
                    other => return Err(type_err(cx, c.pos, "kondisi guard", "Bool", &other)),
                }
            }
        }
    }
    Err(lerr(
        cx.src,
        fail_pos,
        format!(
            "runtime error: non-exhaustive patterns in function '{}'",
            def.name
        ),
    ))
}

fn eval_bin(
    op: &str,
    l: &Expr,
    r: &Expr,
    pos: usize,
    env: &REnv,
    cx: &mut Cx,
) -> Result<HVal, LangError> {
    // `&&`/`||` short-circuit (efek lazy ala Haskell).
    if op == "&&" {
        let lv = eval_expr(l, env, cx)?;
        return match lv {
            HVal::B(false) => Ok(HVal::B(false)),
            HVal::B(true) => {
                let rv = eval_expr(r, env, cx)?;
                match rv {
                    HVal::B(b) => Ok(HVal::B(b)),
                    other => Err(type_err(cx, r.pos, "'&&'", "Bool", &other)),
                }
            }
            other => Err(type_err(cx, l.pos, "'&&'", "Bool", &other)),
        };
    }
    if op == "||" {
        let lv = eval_expr(l, env, cx)?;
        return match lv {
            HVal::B(true) => Ok(HVal::B(true)),
            HVal::B(false) => {
                let rv = eval_expr(r, env, cx)?;
                match rv {
                    HVal::B(b) => Ok(HVal::B(b)),
                    other => Err(type_err(cx, r.pos, "'||'", "Bool", &other)),
                }
            }
            other => Err(type_err(cx, l.pos, "'||'", "Bool", &other)),
        };
    }
    // `$`/`&` adalah aplikasi (butuh &mut Cx) — ditangani di sini, bukan di
    // binop_val yang murni memproses nilai.
    if op == "$" {
        let fv = eval_expr(l, env, cx)?;
        let av = eval_expr(r, env, cx)?;
        return apply_fn(fv, av, pos, cx);
    }
    if op == "&" {
        // `x & f` = `f x`.
        let xv = eval_expr(l, env, cx)?;
        let fv = eval_expr(r, env, cx)?;
        return apply_fn(fv, xv, pos, cx);
    }
    let lv = eval_expr(l, env, cx)?;
    let rv = eval_expr(r, env, cx)?;
    binop_val(op, &lv, &rv, pos, cx)
}

fn num1(v: &HVal, op: &str, pos: usize, cx: &Cx) -> Result<f64, LangError> {
    match v {
        HVal::I(i) => Ok(*i as f64),
        HVal::D(d) => Ok(*d),
        _ => Err(lerr(
            cx.src,
            pos,
            format!(
                "type mismatch: operator '{op}' mengharapkan angka, mendapat {}",
                hv_type(v)
            ),
        )),
    }
}

fn num2(op: &str, a: &HVal, b: &HVal, pos: usize, cx: &Cx) -> Result<(f64, f64), LangError> {
    Ok((num1(a, op, pos, cx)?, num1(b, op, pos, cx)?))
}

/// Pembagian floor ala Haskell `div`.
fn hdiv(a: i64, b: i64) -> i64 {
    let q = a / b;
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        q - 1
    } else {
        q
    }
}

/// Modulo floor ala Haskell `mod`.
fn hmod(a: i64, b: i64) -> i64 {
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        r + b
    } else {
        r
    }
}

/// Round banker's ala Haskell (`round 0.5 = 0`, `round 1.5 = 2`).
fn round_half_even(x: f64) -> f64 {
    let f = x.floor();
    let diff = x - f;
    // Naik bila frac > 0.5, atau frac == 0.5 dengan floor ganjil (banker's).
    let bump = diff > 0.5 || ((f as i64) % 2 != 0 && diff == 0.5);
    if bump { f + 1.0 } else { f }
}

fn eq_val(a: &HVal, b: &HVal) -> bool {
    match (a, b) {
        (HVal::I(x), HVal::I(y)) => x == y,
        (HVal::I(x), HVal::D(y)) | (HVal::D(y), HVal::I(x)) => (*x as f64) == *y,
        (HVal::D(x), HVal::D(y)) => x == y,
        (HVal::B(x), HVal::B(y)) => x == y,
        (HVal::S(x), HVal::S(y)) => x == y,
        (HVal::L(x), HVal::L(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| eq_val(p, q))
        }
        _ => false,
    }
}

fn binop_val(op: &str, a: &HVal, b: &HVal, pos: usize, cx: &Cx) -> Result<HVal, LangError> {
    match op {
        "==" => Ok(HVal::B(eq_val(a, b))),
        "/=" => Ok(HVal::B(!eq_val(a, b))),
        "<" | "<=" | ">" | ">=" => {
            let (x, y) = num2(op, a, b, pos, cx)?;
            Ok(HVal::B(match op {
                "<" => x < y,
                "<=" => x <= y,
                ">" => x > y,
                _ => x >= y,
            }))
        }
        "+" | "-" | "*" => match (a, b) {
            (HVal::I(x), HVal::I(y)) => {
                let r = match op {
                    "+" => x.checked_add(*y),
                    "-" => x.checked_sub(*y),
                    _ => x.checked_mul(*y),
                };
                r.map(HVal::I)
                    .ok_or_else(|| lerr(cx.src, pos, "runtime error: arithmetic overflow"))
            }
            _ => {
                let (x, y) = num2(op, a, b, pos, cx)?;
                Ok(HVal::D(match op {
                    "+" => x + y,
                    "-" => x - y,
                    _ => x * y,
                }))
            }
        },
        "/" => {
            let (x, y) = num2(op, a, b, pos, cx)?;
            if y == 0.0 {
                return Err(lerr(cx.src, pos, "runtime error: division by zero"));
            }
            Ok(HVal::D(x / y))
        }
        "^" => match (a, b) {
            (HVal::I(x), HVal::I(y)) => {
                if *y < 0 {
                    return Err(lerr(
                        cx.src,
                        pos,
                        "runtime error: eksponen negatif pada '^' (gunakan '**')",
                    ));
                }
                let e = u32::try_from(*y).map_err(|_| {
                    lerr(cx.src, pos, "runtime error: eksponen '^' terlalu besar")
                })?;
                x.checked_pow(e)
                    .map(HVal::I)
                    .ok_or_else(|| lerr(cx.src, pos, "runtime error: arithmetic overflow"))
            }
            (HVal::D(x), HVal::I(y)) => Ok(HVal::D(x.powi(*y as i32))),
            _ => Err(type_err(cx, pos, "'^'", "Int eksponen", if matches!(b, HVal::I(_)) { a } else { b })),
        },
        "**" => {
            let (x, y) = num2(op, a, b, pos, cx)?;
            Ok(HVal::D(x.powf(y)))
        }
        "++" => match (a, b) {
            (HVal::L(x), HVal::L(y)) => {
                let mut v = x.clone();
                v.extend(y.iter().cloned());
                Ok(HVal::L(v))
            }
            (HVal::S(x), HVal::S(y)) => Ok(HVal::S(format!("{x}{y}"))),
            _ => Err(lerr(
                cx.src,
                pos,
                format!(
                    "type mismatch: '++' mengharapkan dua list, mendapat {} dan {}",
                    hv_type(a),
                    hv_type(b)
                ),
            )),
        },
        ":" => match b {
            HVal::L(xs) => {
                let mut v = Vec::with_capacity(xs.len() + 1);
                v.push(a.clone());
                v.extend(xs.iter().cloned());
                Ok(HVal::L(v))
            }
            _ => Err(lerr(
                cx.src,
                pos,
                format!(
                    "type mismatch: ':' mengharapkan list di kanan, mendapat {}",
                    hv_type(b)
                ),
            )),
        },
        "." => match (a, b) {
            (HVal::F(f), HVal::F(g)) => Ok(HVal::F(HFn::Comp(
                Box::new(HVal::F(f.clone())),
                Box::new(HVal::F(g.clone())),
            ))),
            _ => Err(lerr(
                cx.src,
                pos,
                format!(
                    "type mismatch: operator '.' mengharapkan fungsi, mendapat {} dan {}",
                    hv_type(a),
                    hv_type(b)
                ),
            )),
        },
        "div" | "mod" | "quot" | "rem" => match (a, b) {
            (HVal::I(x), HVal::I(y)) => {
                if *y == 0 {
                    return Err(lerr(cx.src, pos, "runtime error: division by zero"));
                }
                let r = match op {
                    "div" => Some(hdiv(*x, *y)),
                    "mod" => Some(hmod(*x, *y)),
                    "quot" => x.checked_div(*y),
                    _ => x.checked_rem(*y),
                };
                r.map(HVal::I)
                    .ok_or_else(|| lerr(cx.src, pos, "runtime error: arithmetic overflow"))
            }
            _ => Err(lerr(
                cx.src,
                pos,
                format!(
                    "type mismatch: '{op}' mengharapkan Int, mendapat {} dan {}",
                    hv_type(a),
                    hv_type(b)
                ),
            )),
        },
        _ => Err(lerr(cx.src, pos, format!("runtime error: operator '{op}' tidak dikenal"))),
    }
}

fn eval_range(
    from: &Expr,
    next: Option<&Expr>,
    to: Option<&Expr>,
    pos: usize,
    env: &REnv,
    cx: &mut Cx,
) -> Result<HVal, LangError> {
    let as_int = |v: &HVal| -> Result<i64, LangError> {
        match v {
            HVal::I(i) => Ok(*i),
            _ => Err(lerr(
                cx.src,
                pos,
                format!("type mismatch: range mengharapkan Int, mendapat {}", hv_type(v)),
            )),
        }
    };
    let a = as_int(&eval_expr(from, env, cx)?)?;
    let hi = match to {
        Some(t) => Some(as_int(&eval_expr(t, env, cx)?)?),
        None => None,
    };
    let step = match next {
        Some(n) => as_int(&eval_expr(n, env, cx)?)? - a,
        None => 1,
    };
    let Some(hi) = hi else {
        return Err(lerr(cx.src, pos, "runtime error: range tak hingga tidak didukung"));
    };
    let mut out = Vec::new();
    let mut v = a;
    let ascending = step >= 0;
    while (ascending && v <= hi) || (!ascending && v >= hi) {
        out.push(HVal::I(v));
        if out.len() > RANGE_CAP {
            return Err(lerr(cx.src, pos, "runtime error: range terlalu besar"));
        }
        match v.checked_add(step) {
            Some(w) => v = w,
            None => break,
        }
    }
    Ok(HVal::L(out))
}

// ============================= Builtins =============================

/// Daftar nama builtin (untuk resolve `&'static` tanpa leak).
const BUILTIN_NAMES: &[&str] = &[
    "not", "negate", "abs", "sqrt", "exp", "log", "sin", "cos", "tan",
    "floor", "ceiling", "round", "fromIntegral", "head", "tail", "last", "init",
    "null", "length", "reverse", "sum", "product", "maximum", "minimum", "show",
    "print", "even", "odd", "id", "div", "mod", "quot", "rem", "map", "filter",
    "zip", "take", "drop", "elem", "replicate", "zipWith", "foldl", "foldr",
    "unzip", "takeWhile", "dropWhile", "notElem", "concat", "concatMap",
    "any", "all", "iterate", "span", "break", "splitAt", "words", "unwords",
    "lines", "error", "flip", "const", "curry", "uncurry", "until",
    "zipWith3",
];

/// Resolve nama builtin menjadi referensi 'static (None = bukan builtin).
fn builtin_static(name: &str) -> Option<&'static str> {
    BUILTIN_NAMES.iter().find(|n| **n == name).copied()
}

/// Arity builtin (None = bukan builtin).
fn builtin_arity(n: &str) -> Option<usize> {
    Some(match n {
        "not" | "negate" | "abs" | "sqrt" | "exp" | "log" | "sin" | "cos" | "tan"
        | "floor" | "ceiling" | "round" | "fromIntegral" | "head" | "tail" | "last"
        | "init" | "null" | "length" | "reverse" | "sum" | "product" | "maximum"
        | "minimum" | "show" | "print" | "even" | "odd" | "id" | "unzip"
        | "concat" | "words" | "unwords" | "lines" | "error" => 1,
        "div" | "mod" | "quot" | "rem" | "map" | "filter" | "zip" | "take" | "drop"
        | "elem" | "replicate" | "takeWhile" | "dropWhile" | "notElem"
        | "concatMap" | "any" | "all" | "iterate" | "span" | "break" | "splitAt"
        | "const" | "uncurry" => 2,
        // `zipWith` butuh 3 argumen (f, xs, ys) — sebelumnya terdaftar sebagai
        // arity 2 sehingga `zipWith f xs` memicu panic indeks di luar batas.
        "foldl" | "foldr" | "zipWith" | "flip" | "curry" | "until" => 3,
        "zipWith3" => 4,
        _ => return None,
    })
}

fn as_list<'v>(v: &'v HVal, fname: &str, pos: usize, cx: &Cx) -> Result<&'v Vec<HVal>, LangError> {
    match v {
        HVal::L(xs) => Ok(xs),
        _ => Err(lerr(
            cx.src,
            pos,
            format!("type mismatch: '{fname}' mengharapkan list, mendapat {}", hv_type(v)),
        )),
    }
}

fn as_int_arg(v: &HVal, fname: &str, pos: usize, cx: &Cx) -> Result<i64, LangError> {
    match v {
        HVal::I(i) => Ok(*i),
        _ => Err(lerr(
            cx.src,
            pos,
            format!("type mismatch: '{fname}' mengharapkan Int, mendapat {}", hv_type(v)),
        )),
    }
}

fn want_fn(v: &HVal, fname: &str, pos: usize, cx: &Cx) -> Result<(), LangError> {
    if matches!(v, HVal::F(_)) {
        Ok(())
    } else {
        Err(lerr(
            cx.src,
            pos,
            format!(
                "type mismatch: argumen '{fname}' harus fungsi, mendapat {}",
                hv_type(v)
            ),
        ))
    }
}

fn builtin_apply(
    name: &'static str,
    args: Vec<HVal>,
    pos: usize,
    cx: &mut Cx,
) -> Result<HVal, LangError> {
    let ar = builtin_arity(name).unwrap_or(0);
    if args.len() < ar {
        return Ok(HVal::F(HFn::PartialBuiltin(name, args)));
    }
    match name {
        "id" => Ok(args.into_iter().next().unwrap()),
        "const" => Ok(args.into_iter().next().unwrap()),
        "flip" => {
            let (f, x, y) = (&args[0], &args[1], &args[2]);
            want_fn(f, name, pos, cx)?;
            // flip f x y = f y x
            let mid = apply_fn(f.clone(), y.clone(), pos, cx)?;
            apply_fn(mid, x.clone(), pos, cx)
        }
        "curry" => {
            let (f, x, y) = (&args[0], &args[1], &args[2]);
            want_fn(f, name, pos, cx)?;
            // curry f x y = f (x, y); pasangan = list 2 elemen di subset ini.
            apply_fn(f.clone(), HVal::L(vec![x.clone(), y.clone()]), pos, cx)
        }
        "uncurry" => {
            let (f, pair) = (&args[0], &args[1]);
            want_fn(f, name, pos, cx)?;
            // uncurry f (x, y) = f x y.
            let (x, y) = match pair {
                HVal::L(p) if p.len() == 2 => (p[0].clone(), p[1].clone()),
                other => {
                    return Err(type_err(cx, pos, "'uncurry'", "pair (list 2 elemen)", other))
                }
            };
            let step = apply_fn(f.clone(), x, pos, cx)?;
            apply_fn(step, y, pos, cx)
        }
        "until" => {
            let (p, f) = (args[0].clone(), args[1].clone());
            want_fn(&p, name, pos, cx)?;
            want_fn(&f, name, pos, cx)?;
            // Iteratif: depth tetap rendah; langkah dihitung oleh apply_fn,
            // jadi loop tanpa henti tersentak oleh STEP_BUDGET.
            let mut v = args[2].clone();
            loop {
                match apply_fn(p.clone(), v.clone(), pos, cx)? {
                    HVal::B(true) => return Ok(v),
                    HVal::B(false) => {}
                    other => return Err(type_err(cx, pos, "'until' predikat", "Bool", &other)),
                }
                v = apply_fn(f.clone(), v, pos, cx)?;
            }
        }
        "zipWith3" => {
            let (f, xs, ys, zs) = (&args[0], &args[1], &args[2], &args[3]);
            want_fn(f, name, pos, cx)?;
            let a = as_list(xs, name, pos, cx)?;
            let b = as_list(ys, name, pos, cx)?;
            let c = as_list(zs, name, pos, cx)?;
            let n = a.len().min(b.len()).min(c.len());
            let mut out = Vec::with_capacity(n);
            for i in 0..n {
                let step = apply_fn(f.clone(), a[i].clone(), pos, cx)?;
                let step = apply_fn(step, b[i].clone(), pos, cx)?;
                out.push(apply_fn(step, c[i].clone(), pos, cx)?);
            }
            Ok(HVal::L(out))
        }
        "not" => match &args[0] {
            HVal::B(b) => Ok(HVal::B(!b)),
            other => Err(type_err(cx, pos, "'not'", "Bool", other)),
        },
        "even" | "odd" => {
            let x = as_int_arg(&args[0], name, pos, cx)?;
            Ok(HVal::B(if name == "even" { x % 2 == 0 } else { x % 2 != 0 }))
        }
        "negate" => match &args[0] {
            HVal::I(i) => Ok(HVal::I(
                i.checked_neg()
                    .ok_or_else(|| lerr(cx.src, pos, "runtime error: arithmetic overflow"))?,
            )),
            HVal::D(d) => Ok(HVal::D(-d)),
            other => Err(type_err(cx, pos, "'negate'", "angka", other)),
        },
        "abs" => match &args[0] {
            HVal::I(i) => Ok(HVal::I(i.abs())),
            HVal::D(d) => Ok(HVal::D(d.abs())),
            other => Err(type_err(cx, pos, "'abs'", "angka", other)),
        },
        "sqrt" | "exp" | "log" | "sin" | "cos" | "tan" => {
            let x = num1(&args[0], name, pos, cx)?;
            Ok(HVal::D(match name {
                "sqrt" => x.sqrt(),
                "exp" => x.exp(),
                "log" => x.ln(),
                "sin" => x.sin(),
                "cos" => x.cos(),
                _ => x.tan(),
            }))
        }
        "floor" | "ceiling" | "round" => match &args[0] {
            HVal::I(i) => Ok(HVal::I(*i)),
            HVal::D(d) => {
                let r = match name {
                    "floor" => d.floor(),
                    "ceiling" => d.ceil(),
                    _ => round_half_even(*d),
                };
                Ok(HVal::I(r as i64))
            }
            other => Err(type_err(cx, pos, name, "angka", other)),
        },
        "fromIntegral" => match &args[0] {
            HVal::I(i) => Ok(HVal::D(*i as f64)),
            HVal::D(d) => Ok(HVal::D(*d)),
            other => Err(type_err(cx, pos, "'fromIntegral'", "angka", other)),
        },
        "show" | "print" => Ok(HVal::S(show_hv(&args[0]))),
        "null" => Ok(HVal::B(as_list(&args[0], name, pos, cx)?.is_empty())),
        "length" => Ok(HVal::I(as_list(&args[0], name, pos, cx)?.len() as i64)),
        "head" => match as_list(&args[0], name, pos, cx)?.first() {
            Some(v) => Ok(v.clone()),
            None => Err(lerr(cx.src, pos, "runtime error: head: empty list")),
        },
        "last" => match as_list(&args[0], name, pos, cx)?.last() {
            Some(v) => Ok(v.clone()),
            None => Err(lerr(cx.src, pos, "runtime error: last: empty list")),
        },
        "tail" => {
            let xs = as_list(&args[0], name, pos, cx)?;
            if xs.is_empty() {
                return Err(lerr(cx.src, pos, "runtime error: tail: empty list"));
            }
            Ok(HVal::L(xs[1..].to_vec()))
        }
        "init" => {
            let xs = as_list(&args[0], name, pos, cx)?;
            if xs.is_empty() {
                return Err(lerr(cx.src, pos, "runtime error: init: empty list"));
            }
            Ok(HVal::L(xs[..xs.len() - 1].to_vec()))
        }
        "reverse" => {
            let mut xs = as_list(&args[0], name, pos, cx)?.clone();
            xs.reverse();
            Ok(HVal::L(xs))
        }
        "sum" => fold_num(&args[0], 0, 1.0, true, pos, cx),
        "product" => fold_num(&args[0], 1, 1.0, false, pos, cx),
        "maximum" | "minimum" => {
            let xs = as_list(&args[0], name, pos, cx)?;
            if xs.is_empty() {
                return Err(lerr(
                    cx.src,
                    pos,
                    format!("runtime error: {name}: empty list"),
                ));
            }
            let mut all_i = true;
            let mut best_i: Option<i64> = None;
            let mut best_d: Option<f64> = None;
            for v in xs {
                match v {
                    HVal::I(i) => {
                        best_i = Some(match best_i {
                            Some(b) => {
                                if name == "maximum" {
                                    b.max(*i)
                                } else {
                                    b.min(*i)
                                }
                            }
                            None => *i,
                        });
                        best_d = Some(match best_d {
                            Some(b) => {
                                if name == "maximum" {
                                    b.max(*i as f64)
                                } else {
                                    b.min(*i as f64)
                                }
                            }
                            None => *i as f64,
                        });
                    }
                    HVal::D(d) => {
                        all_i = false;
                        best_d = Some(match best_d {
                            Some(b) => {
                                if name == "maximum" {
                                    b.max(*d)
                                } else {
                                    b.min(*d)
                                }
                            }
                            None => *d,
                        });
                    }
                    other => return Err(type_err(cx, pos, name, "angka", other)),
                }
            }
            if all_i {
                Ok(HVal::I(best_i.unwrap()))
            } else {
                Ok(HVal::D(best_d.unwrap()))
            }
        }
        "map" => {
            let (f, xs) = (&args[0], &args[1]);
            want_fn(f, name, pos, cx)?;
            let mut out = Vec::new();
            for x in as_list(xs, name, pos, cx)? {
                out.push(apply_fn(f.clone(), x.clone(), pos, cx)?);
            }
            Ok(HVal::L(out))
        }
        "filter" => {
            let (p, xs) = (&args[0], &args[1]);
            want_fn(p, name, pos, cx)?;
            let mut out = Vec::new();
            for x in as_list(xs, name, pos, cx)? {
                match apply_fn(p.clone(), x.clone(), pos, cx)? {
                    HVal::B(true) => out.push(x.clone()),
                    HVal::B(false) => {}
                    other => return Err(type_err(cx, pos, "'filter' predikat", "Bool", &other)),
                }
            }
            Ok(HVal::L(out))
        }
        "zip" => {
            let xs = as_list(&args[0], name, pos, cx)?;
            let ys = as_list(&args[1], name, pos, cx)?;
            let n = xs.len().min(ys.len());
            let mut out = Vec::with_capacity(n);
            for i in 0..n {
                out.push(HVal::L(vec![xs[i].clone(), ys[i].clone()]));
            }
            Ok(HVal::L(out))
        }
        "zipWith" => {
            let (f, xs, ys) = (&args[0], &args[1], &args[2]);
            want_fn(f, name, pos, cx)?;
            let a = as_list(xs, name, pos, cx)?;
            let b = as_list(ys, name, pos, cx)?;
            let n = a.len().min(b.len());
            let mut out = Vec::with_capacity(n);
            for i in 0..n {
                let step = apply_fn(f.clone(), a[i].clone(), pos, cx)?;
                out.push(apply_fn(step, b[i].clone(), pos, cx)?);
            }
            Ok(HVal::L(out))
        }
        "take" | "drop" => {
            let n = as_int_arg(&args[0], name, pos, cx)?;
            let xs = as_list(&args[1], name, pos, cx)?;
            if n <= 0 {
                return Ok(if name == "take" {
                    HVal::L(Vec::new())
                } else {
                    HVal::L(xs.clone())
                });
            }
            let k = (n as usize).min(xs.len());
            Ok(if name == "take" {
                HVal::L(xs[..k].to_vec())
            } else {
                HVal::L(xs[k..].to_vec())
            })
        }
        "elem" => {
            let (x, xs) = (&args[0], &args[1]);
            Ok(HVal::B(as_list(xs, name, pos, cx)?.iter().any(|y| eq_val(x, y))))
        }
        "replicate" => {
            let n = as_int_arg(&args[0], name, pos, cx)?;
            if n < 0 {
                return Ok(HVal::L(Vec::new()));
            }
            if n as usize > RANGE_CAP {
                return Err(lerr(cx.src, pos, "runtime error: replicate terlalu besar"));
            }
            Ok(HVal::L(vec![args[1].clone(); n as usize]))
        }
        "div" | "mod" | "quot" | "rem" => {
            let x = as_int_arg(&args[0], name, pos, cx)?;
            let y = as_int_arg(&args[1], name, pos, cx)?;
            if y == 0 {
                return Err(lerr(cx.src, pos, "runtime error: division by zero"));
            }
            Ok(HVal::I(match name {
                "div" => hdiv(x, y),
                "mod" => hmod(x, y),
                "quot" => x
                    .checked_div(y)
                    .ok_or_else(|| lerr(cx.src, pos, "runtime error: arithmetic overflow"))?,
                _ => x
                    .checked_rem(y)
                    .ok_or_else(|| lerr(cx.src, pos, "runtime error: arithmetic overflow"))?,
            }))
        }
        "unzip" => {
            let xs = as_list(&args[0], name, pos, cx)?;
            let mut firsts = Vec::with_capacity(xs.len());
            let mut seconds = Vec::with_capacity(xs.len());
            for p in xs {
                match p {
                    HVal::L(pair) if pair.len() == 2 => {
                        firsts.push(pair[0].clone());
                        seconds.push(pair[1].clone());
                    }
                    other => {
                        return Err(type_err(cx, pos, "'unzip'", "list pasangan (pair)", other));
                    }
                }
            }
            Ok(HVal::L(vec![HVal::L(firsts), HVal::L(seconds)]))
        }
        "takeWhile" | "dropWhile" => {
            let (p, xs) = (&args[0], &args[1]);
            want_fn(p, name, pos, cx)?;
            let list = as_list(xs, name, pos, cx)?;
            let mut cut = 0usize;
            while cut < list.len() {
                match apply_fn(p.clone(), list[cut].clone(), pos, cx)? {
                    HVal::B(true) => cut += 1,
                    HVal::B(false) => break,
                    other => {
                        return Err(type_err(cx, pos, &format!("'{name}' predikat"), "Bool", &other))
                    }
                }
            }
            Ok(if name == "takeWhile" {
                HVal::L(list[..cut].to_vec())
            } else {
                HVal::L(list[cut..].to_vec())
            })
        }
        "notElem" => {
            let (x, xs) = (&args[0], &args[1]);
            Ok(HVal::B(!as_list(xs, name, pos, cx)?.iter().any(|y| eq_val(x, y))))
        }
        "concat" => {
            let mut out = Vec::new();
            for part in as_list(&args[0], name, pos, cx)? {
                match part {
                    HVal::L(items) => out.extend(items.iter().cloned()),
                    other => {
                        return Err(type_err(cx, pos, "'concat'", "list of list", other));
                    }
                }
            }
            Ok(HVal::L(out))
        }
        "concatMap" => {
            let (f, xs) = (&args[0], &args[1]);
            want_fn(f, name, pos, cx)?;
            let mut out = Vec::new();
            for x in as_list(xs, name, pos, cx)? {
                match apply_fn(f.clone(), x.clone(), pos, cx)? {
                    HVal::L(items) => out.extend(items),
                    other => {
                        return Err(type_err(cx, pos, "'concatMap'", "list of list", &other));
                    }
                }
            }
            Ok(HVal::L(out))
        }
        "any" | "all" => {
            let (p, xs) = (&args[0], &args[1]);
            want_fn(p, name, pos, cx)?;
            let mut hit = name == "all";
            for x in as_list(xs, name, pos, cx)? {
                match apply_fn(p.clone(), x.clone(), pos, cx)? {
                    HVal::B(true) => {
                        if name == "any" {
                            hit = true;
                            break;
                        }
                    }
                    HVal::B(false) => {
                        if name == "all" {
                            hit = false;
                            break;
                        }
                    }
                    other => {
                        return Err(type_err(cx, pos, &format!("'{name}' predikat"), "Bool", &other))
                    }
                }
            }
            Ok(HVal::B(hit))
        }
        "iterate" => {
            // Evaluasi subset ini eager: `iterate` dimaterialisasi dengan batas
            // ITER_CAP; bila langkah generator gagal (mis. overflow), list
            // dipotong di situ — mendekati semantik lazy untuk pola
            // `take n (iterate f x)`.
            let (f, x0) = (args[0].clone(), args[1].clone());
            want_fn(&f, name, pos, cx)?;
            let mut out = Vec::new();
            let mut cur = x0;
            out.push(cur.clone());
            for _ in 1..ITER_CAP {
                match apply_fn(f.clone(), cur, pos, cx) {
                    Ok(next) => {
                        cur = next;
                        out.push(cur.clone());
                    }
                    Err(_) => break,
                }
            }
            Ok(HVal::L(out))
        }
        "span" | "break" => {
            let (p, xs) = (&args[0], &args[1]);
            want_fn(p, name, pos, cx)?;
            let list = as_list(xs, name, pos, cx)?;
            let mut cut = 0usize;
            while cut < list.len() {
                match apply_fn(p.clone(), list[cut].clone(), pos, cx)? {
                    HVal::B(true) => {
                        if name == "break" {
                            break;
                        }
                        cut += 1;
                    }
                    HVal::B(false) => {
                        if name == "span" {
                            break;
                        }
                        cut += 1;
                    }
                    other => {
                        return Err(type_err(cx, pos, &format!("'{name}' predikat"), "Bool", &other))
                    }
                }
            }
            Ok(HVal::L(vec![
                HVal::L(list[..cut].to_vec()),
                HVal::L(list[cut..].to_vec()),
            ]))
        }
        "splitAt" => {
            let n = as_int_arg(&args[0], name, pos, cx)?;
            let xs = as_list(&args[1], name, pos, cx)?;
            let k = n.clamp(0, xs.len() as i64) as usize;
            Ok(HVal::L(vec![
                HVal::L(xs[..k].to_vec()),
                HVal::L(xs[k..].to_vec()),
            ]))
        }
        "words" | "lines" => {
            let s = match &args[0] {
                HVal::S(s) => s.clone(),
                other => return Err(type_err(cx, pos, name, "String", other)),
            };
            let parts: Vec<HVal> = if name == "words" {
                s.split_whitespace().map(|w| HVal::S(w.to_string())).collect()
            } else {
                hlines(&s)
            };
            Ok(HVal::L(parts))
        }
        "unwords" => {
            let xs = as_list(&args[0], name, pos, cx)?;
            let mut parts = Vec::with_capacity(xs.len());
            for v in xs {
                match v {
                    HVal::S(s) => parts.push(s.clone()),
                    other => return Err(type_err(cx, pos, "'unwords'", "String", other)),
                }
            }
            Ok(HVal::S(parts.join(" ")))
        }
        "error" => {
            let msg = match &args[0] {
                HVal::S(s) => s.clone(),
                other => show_hv(other),
            };
            Err(lerr(cx.src, pos, msg))
        }
        "foldl" => {
            let (f, z, xs) = (&args[0], &args[1], &args[2]);
            want_fn(f, name, pos, cx)?;
            let mut acc = z.clone();
            for x in as_list(xs, name, pos, cx)? {
                let step = apply_fn(f.clone(), acc, pos, cx)?;
                acc = apply_fn(step, x.clone(), pos, cx)?;
            }
            Ok(acc)
        }
        "foldr" => {
            let (f, z, xs) = (&args[0], &args[1], &args[2]);
            want_fn(f, name, pos, cx)?;
            let mut acc = z.clone();
            for x in as_list(xs, name, pos, cx)?.iter().rev() {
                let step = apply_fn(f.clone(), x.clone(), pos, cx)?;
                acc = apply_fn(step, acc, pos, cx)?;
            }
            Ok(acc)
        }
        _ => Err(lerr(
            cx.src,
            pos,
            format!("runtime error: builtin '{name}' tidak dikenal"),
        )),
    }
}

/// `lines` ala Haskell: split `'\n'`, buang satu string kosong di akhir bila
/// sumber berakhir newline; `\r` trailing (CRLF) di-strip per baris.
fn hlines(s: &str) -> Vec<HVal> {
    if s.is_empty() {
        return Vec::new();
    }
    let mut parts: Vec<&str> = s.split('\n').collect();
    if let Some(last) = parts.last() {
        if last.is_empty() {
            parts.pop();
        }
    }
    parts
        .into_iter()
        .map(|p| HVal::S(p.trim_end_matches('\r').to_string()))
        .collect()
}

/// Akumulator numerik untuk `sum`/`product` (Int murni tetap Int).
fn fold_num(
    list: &HVal,
    init_i: i64,
    init_d: f64,
    is_sum: bool,
    pos: usize,
    cx: &Cx,
) -> Result<HVal, LangError> {
    let xs = as_list(list, if is_sum { "sum" } else { "product" }, pos, cx)?;
    let mut all_i = true;
    let mut ai = init_i;
    let mut ad = init_d;
    for v in xs {
        match v {
            HVal::I(i) => {
                if is_sum {
                    ai = ai
                        .checked_add(*i)
                        .ok_or_else(|| lerr(cx.src, pos, "runtime error: arithmetic overflow"))?;
                    ad += *i as f64;
                } else {
                    ai = ai
                        .checked_mul(*i)
                        .ok_or_else(|| lerr(cx.src, pos, "runtime error: arithmetic overflow"))?;
                    ad *= *i as f64;
                }
            }
            HVal::D(d) => {
                all_i = false;
                if is_sum {
                    ad += *d;
                } else {
                    ad *= *d;
                }
            }
            other => {
                return Err(type_err(
                    cx,
                    pos,
                    if is_sum { "'sum'" } else { "'product'" },
                    "angka",
                    other,
                ))
            }
        }
    }
    Ok(if all_i { HVal::I(ai) } else { HVal::D(ad) })
}

// ============================= Konversi & tampilan =============================

fn fmt_double(d: f64) -> String {
    if d.is_nan() {
        "NaN".to_string()
    } else if d.is_infinite() {
        if d > 0.0 { "Infinity".to_string() } else { "-Infinity".to_string() }
    } else if d.fract() == 0.0 && d.abs() < 1e16 {
        format!("{d:.1}")
    } else {
        format!("{d}")
    }
}

/// Tampilan ala Haskell `show` (True/False, list `[1,2,3]`, Double `5.0`).
fn show_hv(v: &HVal) -> String {
    match v {
        HVal::I(i) => i.to_string(),
        HVal::D(d) => fmt_double(*d),
        HVal::B(true) => "True".to_string(),
        HVal::B(false) => "False".to_string(),
        HVal::S(s) => s.clone(),
        HVal::L(xs) => {
            let parts: Vec<String> = xs.iter().map(show_hv).collect();
            format!("[{}]", parts.join(","))
        }
        HVal::F(f) => format!("<function {}>", hfn_desc(f)),
    }
}

fn hfn_desc(f: &HFn) -> String {
    match f {
        HFn::Builtin(n) => (*n).to_string(),
        HFn::PartialBuiltin(n, a) => format!("{} ({} arg)", n, a.len()),
        HFn::Op(op) => format!("operator ({op})"),
        HFn::OpPend(op, _) => format!("operator ({op} _)"),
    HFn::Comp(f, g) => {
        let side = |v: &HVal| match v {
            HVal::F(inner) => hfn_desc(inner),
            other => hv_type(other).to_string(),
        };
        format!("({} . {})", side(f), side(g))
    }
        HFn::Closure(_) => "<lambda>".to_string(),
        HFn::Def(d, _) => d.name.clone(),
        HFn::PartialDef(d, a, _) => {
            format!("{} ({}/{} arg)", d.name, a.len(), d.clauses[0].pats.len())
        }
    }
}

fn to_lang(v: &HVal) -> LangValue {
    match v {
        HVal::I(i) => LangValue::Int(*i),
        HVal::D(d) => LangValue::Real(*d),
        HVal::B(b) => LangValue::Bool(*b),
        HVal::S(s) => LangValue::Str(s.clone()),
        HVal::L(xs) => LangValue::List(xs.iter().map(to_lang).collect()),
        HVal::F(f) => LangValue::Func(hfn_desc(f)),
    }
}

// ============================= Entry point =============================

/// Evaluasi satu unit sumber **Haskell** subset.
///
/// Hasil: nilai statement ekspresi terakhir; bila ada `main` (mis.
/// `main = print (fact 5)`) maka nilai `main` yang dikembalikan.
pub fn eval(source: &str) -> Result<LangValue, LangError> {
    let program = parse_program(source)?;
    let Program { defs, exprs } = program;
    let mut map = HashMap::new();
    let mut order = Vec::new();
    for d in defs {
        order.push(d.name.clone());
        map.insert(d.name.clone(), Rc::new(d));
    }
    let prog = ProgMap { defs: map, order };
    let mut cx = Cx { prog: &prog, src: source, steps: 0, depth: 0 };
    let env: REnv = Rc::new(Env { map: RefCell::new(HashMap::new()), parent: None });

    // Statement ekspresi dievaluasi berurutan; nilai terakhir disimpan.
    let mut last: Option<LangValue> = None;
    for e in &exprs {
        let v = eval_expr(e, &env, &mut cx)?;
        last = Some(to_lang(&v));
    }

    // `main` menang bila ada (mis. hasil `print` berupa Str).
    if let Some(m) = prog.defs.get("main").cloned() {
        let v = apply_def(&m, Vec::new(), m.pos, &mut cx, &env)?;
        return Ok(to_lang(&v));
    }
    if let Some(v) = last {
        return Ok(v);
    }
    if let Some(name) = prog.order.last() {
        return Ok(LangValue::Func(name.clone()));
    }
    Ok(LangValue::Unit)
}

// ============================= Tests =============================

#[cfg(test)]
mod tests {
    use super::*;

    fn hev(src: &str) -> LangValue {
        eval(src).unwrap_or_else(|e| panic!("eval gagal: {e} | src: {src:?}"))
    }
    fn herr(src: &str) -> LangError {
        eval(src).expect_err(src)
    }
    fn lst(items: &[i64]) -> LangValue {
        LangValue::List(items.iter().map(|&i| LangValue::Int(i)).collect())
    }
    fn near(v: &LangValue, expected: f64) -> bool {
        v.as_f64().map(|x| (x - expected).abs() < 1e-9).unwrap_or(false)
    }

    // ---- rekursi & definisi ----

    #[test]
    fn factorial_guards() {
        let v = hev("fact n | n == 0 = 1\n      | otherwise = n * fact (n - 1)\n\nfact 5");
        assert_eq!(v, LangValue::Int(120));
    }

    #[test]
    fn factorial_multi_clause() {
        let v = hev("fact 0 = 1\nfact n = n * fact (n - 1)\n\nfact 6");
        assert_eq!(v, LangValue::Int(720));
    }

    #[test]
    fn fib_guards() {
        let v = hev("fib n | n < 2 = n | otherwise = fib (n - 1) + fib (n - 2)\nfib 10");
        assert_eq!(v, LangValue::Int(55));
    }

    #[test]
    fn ackermann() {
        let v = hev(
            "ack 0 n = n + 1\nack m 0 = ack (m - 1) 1\nack m n = ack (m - 1) (ack m (n - 1))\nack 2 3",
        );
        assert_eq!(v, LangValue::Int(9));
    }

    #[test]
    fn sign_guards_zero_and_negative() {
        let v = hev("sign x | x > 0 = 1 | x == 0 = 0 | otherwise = -1\nsign 0");
        assert_eq!(v, LangValue::Int(0));
        let v = hev("sign x | x > 0 = 1 | x == 0 = 0 | otherwise = -1\nsign (-5)");
        assert_eq!(v, LangValue::Int(-1));
    }

    #[test]
    fn where_inline_bindings() {
        let v = hev("hyp a b = sqrt (a2 + b2) where a2 = a * a; b2 = b * b\nhyp 3 4");
        assert!(near(&v, 5.0), "got {v:?}");
    }

    #[test]
    fn where_multiline_function() {
        let v = hev(
            "tri n = tri_helper n 0\n  where\n    tri_helper 0 acc = acc\n    tri_helper n acc = tri_helper (n - 1) (acc + n)\ntri 4",
        );
        assert_eq!(v, LangValue::Int(10));
    }

    #[test]
    fn let_in_simple() {
        let v = hev("let x = 3; y = 4 in x * y");
        assert_eq!(v, LangValue::Int(12));
    }

    #[test]
    fn let_in_function() {
        let v = hev("let f = \\n -> n + 1 in f 41");
        assert_eq!(v, LangValue::Int(42));
    }

    #[test]
    fn lambda_two_params() {
        let v = hev("(\\x y -> x * y) 6 7");
        assert_eq!(v, LangValue::Int(42));
    }

    #[test]
    fn compose_via_lambda() {
        let v = hev(
            "compose f g = \\x -> f (g x)\ninc x = x + 1\ndbl x = x * 2\n(compose inc dbl) 5",
        );
        assert_eq!(v, LangValue::Int(11));
    }

    #[test]
    fn if_then_else() {
        let v = hev("if 2 > 1 then 10 else 20");
        assert_eq!(v, LangValue::Int(10));
    }

    // ---- list & higher-order ----

    #[test]
    fn map_section_power() {
        let v = hev("map (^2) [1..5]");
        assert_eq!(v, lst(&[1, 4, 9, 16, 25]));
    }

    #[test]
    fn map_named_fn() {
        let v = hev("dbl x = x * 2\nmap dbl [1,2,3]");
        assert_eq!(v, lst(&[2, 4, 6]));
    }

    #[test]
    fn foldl_plus() {
        let v = hev("foldl (+) 0 [1..10]");
        assert_eq!(v, LangValue::Int(55));
    }

    #[test]
    fn foldr_sub() {
        let v = hev("foldr (-) 0 [1,2,3]");
        assert_eq!(v, LangValue::Int(2));
    }

    #[test]
    fn filter_even() {
        let v = hev("filter even [1..10]");
        assert_eq!(v, lst(&[2, 4, 6, 8, 10]));
    }

    #[test]
    fn zip_pairs() {
        let v = hev("zip [1,2,3] [10,20]");
        assert_eq!(
            v,
            LangValue::List(vec![lst(&[1, 10]), lst(&[2, 20])])
        );
    }

    #[test]
    fn take_and_drop() {
        assert_eq!(hev("take 3 [1..10]"), lst(&[1, 2, 3]));
        assert_eq!(hev("drop 7 [1..10]"), lst(&[8, 9, 10]));
    }

    #[test]
    fn head_tail_last_init() {
        assert_eq!(hev("head [5,6,7]"), LangValue::Int(5));
        assert_eq!(hev("tail [5,6,7]"), lst(&[6, 7]));
        assert_eq!(hev("last [5,6,7]"), LangValue::Int(7));
        assert_eq!(hev("init [5,6,7]"), lst(&[5, 6]));
    }

    #[test]
    fn length_reverse_null() {
        assert_eq!(hev("length [1..5]"), LangValue::Int(5));
        assert_eq!(hev("reverse [1,2,3]"), lst(&[3, 2, 1]));
        assert_eq!(hev("null []"), LangValue::Bool(true));
    }

    #[test]
    fn sum_product_max_min() {
        assert_eq!(hev("sum [1..5]"), LangValue::Int(15));
        assert_eq!(hev("product [1..5]"), LangValue::Int(120));
        assert_eq!(hev("maximum [3,9,2]"), LangValue::Int(9));
        assert_eq!(hev("minimum [3,9,2]"), LangValue::Int(2));
    }

    #[test]
    fn elem_replicate_concat() {
        assert_eq!(hev("elem 3 [1..5]"), LangValue::Bool(true));
        assert_eq!(hev("replicate 3 7"), lst(&[7, 7, 7]));
        assert_eq!(hev("[1,2] ++ [3]"), lst(&[1, 2, 3]));
    }

    #[test]
    fn section_apply() {
        assert_eq!(hev("(+1) 5"), LangValue::Int(6));
        assert_eq!(hev("(2^) 3"), LangValue::Int(8));
    }

    #[test]
    fn step_range() {
        let v = hev("[1,3..10]");
        assert_eq!(v, lst(&[1, 3, 5, 7, 9]));
    }

    // ---- aritmetika & semantik operator ----

    #[test]
    fn div_mod_floor_semantics() {
        assert_eq!(hev("div (-7) 2"), LangValue::Int(-4));
        assert_eq!(hev("mod (-7) 2"), LangValue::Int(1));
        assert_eq!(hev("quot (-7) 2"), LangValue::Int(-3));
        assert_eq!(hev("rem (-7) 2"), LangValue::Int(-1));
    }

    #[test]
    fn slash_is_real() {
        assert!(near(&hev("7 / 2"), 3.5), "got {v:?}", v = hev("7 / 2"));
        let v = hev("4 / 2");
        assert_eq!(v, LangValue::Real(2.0));
    }

    #[test]
    fn pow_right_assoc() {
        // 2^3^2 = 2^(3^2) = 512
        assert_eq!(hev("2^3^2"), LangValue::Int(512));
    }

    #[test]
    fn double_star_real() {
        assert!(near(&hev("2 ** 10"), 1024.0));
    }

    #[test]
    fn unary_minus_precedence() {
        // -2^2 = -(2^2) = -4
        assert_eq!(hev("-2^2"), LangValue::Int(-4));
        assert_eq!(hev("2 - -3"), LangValue::Int(5));
    }

    #[test]
    fn floor_ceiling_round() {
        assert_eq!(hev("floor 3.7"), LangValue::Int(3));
        assert_eq!(hev("ceiling 3.2"), LangValue::Int(4));
        // Banker's rounding ala Haskell
        assert_eq!(hev("round 2.5"), LangValue::Int(2));
        assert_eq!(hev("round 3.5"), LangValue::Int(4));
        assert!(near(&hev("fromIntegral 5 + 0.5"), 5.5));
    }

    #[test]
    fn trig_and_pi() {
        assert!(near(&hev("sin (pi / 2)"), 1.0));
        assert!(near(&hev("sqrt 16"), 4.0));
        assert!(near(&hev("abs (-3) + abs (-2.5)"), 5.5));
    }

    #[test]
    fn not_boolean() {
        assert_eq!(hev("not True"), LangValue::Bool(false));
        assert_eq!(hev("True && False || True"), LangValue::Bool(true));
    }

    // ---- main & hasil program ----

    #[test]
    fn main_print_captures_str() {
        let v = hev("fact 0 = 1\nfact n = n * fact (n - 1)\nmain = print (fact 5)");
        assert_eq!(v, LangValue::Str("120".to_string()));
    }

    #[test]
    fn main_wins_over_last_expr() {
        let v = hev("x = 5\nmain = print (x + 1)\nx * 2");
        assert_eq!(v, LangValue::Str("6".to_string()));
    }

    #[test]
    fn last_expr_is_result() {
        assert_eq!(hev("x = 5\nx + 1"), LangValue::Int(6));
    }

    #[test]
    fn only_defs_yield_func() {
        let v = eval("f x = x + 1").unwrap();
        assert_eq!(v, LangValue::Func("f".to_string()));
    }

    #[test]
    fn comments_ignored() {
        let v = hev("-- komentar pembuka\nx = 5 -- trailing\nx * 2");
        assert_eq!(v, LangValue::Int(10));
    }

    // ---- error handling ----

    #[test]
    fn err_unbound_variable() {
        let e = herr("foo 1");
        assert!(e.message.contains("tidak terdefinisi"), "msg: {}", e.message);
        assert_eq!(e.line, 1);
        let e = herr("x = 1\nfoo 2");
        assert_eq!(e.line, 2);
        assert!(e.position > 0);
    }

    #[test]
    fn err_div_by_zero() {
        let e = herr("1 / 0");
        assert!(e.message.contains("division by zero"), "msg: {}", e.message);
        let e = herr("div 5 0");
        assert!(e.message.contains("division by zero"));
    }

    #[test]
    fn err_parse_position() {
        let e = herr("f x = (1 +");
        assert!(e.message.contains("parse error"), "msg: {}", e.message);
        assert!(e.position > 0);
        let e = herr("x = 1\nf = + ");
        assert_eq!(e.line, 2);
        assert!(e.position > 0);
    }

    #[test]
    fn err_incomplete_pattern() {
        let e = herr("f 0 = 1\nf 2");
        assert!(e.message.contains("non-exhaustive"), "msg: {}", e.message);
    }

    #[test]
    fn err_guard_no_match() {
        let e = herr("g x | x > 0 = 1\ng (-1)");
        assert!(e.message.contains("non-exhaustive"), "msg: {}", e.message);
    }

    #[test]
    fn err_type_mismatch() {
        let e = herr("1 + True");
        assert!(e.message.contains("type mismatch"), "msg: {}", e.message);
        let e = herr("head 5");
        assert!(e.message.contains("type mismatch"));
    }

    #[test]
    fn err_infinite_recursion_budget() {
        let e = herr("loop x = loop x\nloop 1");
        assert!(
            e.message.contains("budget") || e.message.contains("kedalaman"),
            "msg: {}",
            e.message
        );
    }

    #[test]
    fn err_infinite_range_rejected() {
        let e = herr("[1..]");
        assert!(e.message.contains("tak hingga"), "msg: {}", e.message);
    }

    #[test]
    fn partial_application_works() {
        let v = hev("add x y = x + y\ninc = add 1\ninc 41");
        assert_eq!(v, LangValue::Int(42));
    }

    // ---- list comprehension ----

    #[test]
    fn comp_single_generator() {
        let v = hev("[x * x | x <- [1..5]]");
        assert_eq!(v, lst(&[1, 4, 9, 16, 25]));
    }

    #[test]
    fn comp_two_generators_order() {
        // kualifier terakhir berputar tercepat (ala Haskell)
        let v = hev("[x * y | x <- [1..3], y <- [4, 5]]");
        assert_eq!(v, lst(&[4, 5, 8, 10, 12, 15]));
    }

    #[test]
    fn comp_dependent_generator() {
        let v = hev("[x * y | x <- [1..3], y <- [1..x]]");
        assert_eq!(v, lst(&[1, 2, 4, 3, 6, 9]));
    }

    #[test]
    fn comp_guard() {
        let v = hev("[x | x <- [1..10], odd x]");
        assert_eq!(v, lst(&[1, 3, 5, 7, 9]));
    }

    #[test]
    fn comp_multiple_guards() {
        let v = hev("[x | x <- [1..20], even x, x > 6]");
        assert_eq!(v, lst(&[8, 10, 12, 14, 16, 18, 20]));
    }

    #[test]
    fn comp_let_binding() {
        // y = x^2 -> x * y = x^3
        let v = hev("[x * y | x <- [1..3], let y = x * x]");
        assert_eq!(v, lst(&[1, 8, 27]));
        let v = hev("[x + k | x <- [1..3], let k = 10]");
        assert_eq!(v, lst(&[11, 12, 13]));
    }

    #[test]
    fn comp_wildcard_pattern() {
        let v = hev("[0 | _ <- [1..3]]");
        assert_eq!(v, lst(&[0, 0, 0]));
    }

    #[test]
    fn comp_int_pattern_skips() {
        // pola literal: elemen tak cocok dilewati (ala Haskell)
        let v = hev("[x | 1 <- [1, 2, 1, 3], x <- [10]]");
        assert_eq!(v, lst(&[10, 10]));
    }

    #[test]
    fn comp_nested_inside_call() {
        let v = hev("sum [x | x <- [1..10], even x]");
        assert_eq!(v, LangValue::Int(30));
    }

    #[test]
    fn comp_guard_uses_where_bound() {
        let v = hev("pick xs = [x | x <- xs, x > lim]\n  where lim = 5\npick [1..10]");
        assert_eq!(v, lst(&[6, 7, 8, 9, 10]));
    }

    // ---- where tambahan ----

    #[test]
    fn where_binding_in_guard_condition() {
        let v = hev("f n | n > lim = 1 | otherwise = 0\n  where lim = 5\nf 7");
        assert_eq!(v, LangValue::Int(1));
        let v = hev("f n | n > lim = 1 | otherwise = 0\n  where lim = 5\nf 3");
        assert_eq!(v, LangValue::Int(0));
    }

    #[test]
    fn where_bindings_reference_each_other() {
        let v = hev("area r = pi * r2 where r2 = r * r\narea 2");
        assert!(near(&v, 12.566370614359172), "got {v:?}");
    }

    #[test]
    fn where_recursive_helper_multi_clause() {
        let v = hev(
            "countdown n = go n\n  where\n    go 0 = \"done\"\n    go k = go (k - 1)\ncountdown 5",
        );
        assert_eq!(v, LangValue::Str("done".to_string()));
    }

    // ---- builtins tambahan ----

    #[test]
    fn unzip_pairs() {
        let v = hev("unzip (zip [1,2,3] [10,20,30])");
        assert_eq!(
            v,
            LangValue::List(vec![lst(&[1, 2, 3]), lst(&[10, 20, 30])])
        );
    }

    #[test]
    fn take_while_drop_while() {
        assert_eq!(hev("takeWhile (< 5) [1..10]"), lst(&[1, 2, 3, 4]));
        assert_eq!(hev("dropWhile (< 5) [1..10]"), lst(&[5, 6, 7, 8, 9, 10]));
        assert_eq!(hev("takeWhile even [2, 4, 5, 6]"), lst(&[2, 4]));
    }

    #[test]
    fn not_elem_works() {
        assert_eq!(hev("notElem 9 [1..5]"), LangValue::Bool(true));
        assert_eq!(hev("notElem 3 [1..5]"), LangValue::Bool(false));
    }

    #[test]
    fn concat_and_concat_map() {
        assert_eq!(hev("concat [[1, 2], [], [3]]"), lst(&[1, 2, 3]));
        let v = hev("concatMap (\\x -> [x, -x]) [1, 2]");
        assert_eq!(v, lst(&[1, -1, 2, -2]));
    }

    #[test]
    fn any_all_predicates() {
        assert_eq!(hev("any even [1, 3, 4]"), LangValue::Bool(true));
        assert_eq!(hev("any even [1, 3, 5]"), LangValue::Bool(false));
        assert_eq!(hev("all even [2, 4]"), LangValue::Bool(true));
        assert_eq!(hev("all even [2, 5]"), LangValue::Bool(false));
        assert_eq!(hev("any even []"), LangValue::Bool(false));
        assert_eq!(hev("all even []"), LangValue::Bool(true));
    }

    #[test]
    fn iterate_with_take() {
        let v = hev("take 5 (iterate (* 2) 1)");
        assert_eq!(v, lst(&[1, 2, 4, 8, 16]));
        let v = hev("sum (take 10 (iterate (+ 1) 0))");
        assert_eq!(v, LangValue::Int(45));
    }

    #[test]
    fn span_break_split_at() {
        assert_eq!(
            hev("span (< 3) [1, 2, 3, 4]"),
            LangValue::List(vec![lst(&[1, 2]), lst(&[3, 4])])
        );
        assert_eq!(
            hev("break (== 3) [1, 2, 3, 4]"),
            LangValue::List(vec![lst(&[1, 2]), lst(&[3, 4])])
        );
        assert_eq!(
            hev("splitAt 2 [1, 2, 3, 4]"),
            LangValue::List(vec![lst(&[1, 2]), lst(&[3, 4])])
        );
    }

    #[test]
    fn words_unwords_lines() {
        assert_eq!(hev("words \"a  b c\""), LangValue::List(vec![
            LangValue::Str("a".into()),
            LangValue::Str("b".into()),
            LangValue::Str("c".into()),
        ]));
        assert_eq!(
            hev("unwords (words \"a b c\")"),
            LangValue::Str("a b c".into())
        );
        assert_eq!(hev("lines \"x\\ny\\nz\""), LangValue::List(vec![
            LangValue::Str("x".into()),
            LangValue::Str("y".into()),
            LangValue::Str("z".into()),
        ]));
        assert_eq!(hev("length (words \"\")"), LangValue::Int(0));
        assert_eq!(hev("length (lines \"a\\n\")"), LangValue::Int(1));
    }

    #[test]
    fn error_raises_lang_error() {
        let e = herr("error \"pembagian gagal\"");
        assert!(e.message.contains("pembagian gagal"), "msg: {}", e.message);
        assert_eq!(e.line, 1);
        // error di dalam guard/definisi juga memicu LangError
        let e = herr("f x | x < 0 = error \"negatif\" | otherwise = x\nf (-1)");
        assert!(e.message.contains("negatif"), "msg: {}", e.message);
    }

    // ---- literal negatif ----

    #[test]
    fn negative_literals_in_lists_and_ranges() {
        assert_eq!(hev("[1, -2, 3]"), lst(&[1, -2, 3]));
        assert_eq!(hev("[-1, -2..-5]"), lst(&[-1, -2, -3, -4, -5]));
        assert_eq!(hev("abs (-3)"), LangValue::Int(3));
        assert_eq!(hev("take 2 [1, -1..-10]"), lst(&[1, -1]));
    }

    // ---- komposisi, `$`/`&`, sections lanjutan, kombinator (v1.0.5) ----

    #[test]
    fn sections_arithmetic_and_cons() {
        assert_eq!(hev("(*2) 5"), LangValue::Int(10));
        assert_eq!(hev("(2*) 5"), LangValue::Int(10));
        assert_eq!(hev("(+2) 3"), LangValue::Int(5));
        assert_eq!(hev("(2+) 3"), LangValue::Int(5));
        assert_eq!(hev("(^2) 3"), LangValue::Int(9));
        assert_eq!(hev("(2^) 3"), LangValue::Int(8));
        assert_eq!(hev("(4-) 6"), LangValue::Int(-2));
        assert_eq!(hev("(2:) [3,4]"), lst(&[2, 3, 4]));
        assert_eq!(hev("(:) 1 [2,3]"), lst(&[1, 2, 3]));
        let v = hev("(10/) 4");
        assert_eq!(v, LangValue::Real(2.5));
    }

    #[test]
    fn minus_is_negation_or_function_not_section() {
        // Ala GHC: `(-2)` literal negatif (bukan section), `(-)` fungsi.
        assert_eq!(hev("(-2) + 5"), LangValue::Int(3));
        assert_eq!(hev("foldl (-) 0 [1,2,3]"), LangValue::Int(-6));
        // foldr (-) 10 [1,2] = 1 - (2 - 10) = 9
        assert_eq!(hev("foldr (-) 10 [1,2]"), LangValue::Int(9));
    }

    #[test]
    fn compose_dot_right_assoc() {
        assert_eq!(hev("negate . abs $ (-5)"), LangValue::Int(-5));
        assert_eq!(hev("(sum . map (*2)) [1,2,3]"), LangValue::Int(12));
        assert_eq!(hev("(map (*2) . reverse) [1,2,3]"), lst(&[6, 4, 2]));
        // tiga lapis: inc (abs (negate (-7))) = inc 7 = 8
        let v = hev("inc x = x + 1\nf = inc . abs . negate\nf (-7)");
        assert_eq!(v, LangValue::Int(8));
        let v = hev("map (negate . abs) [1, -2]");
        assert_eq!(v, lst(&[-1, -2]));
        // `(.)` sebagai nilai fungsi (aplikasi dua tahap).
        assert_eq!(hev("(.) negate abs 5"), LangValue::Int(-5));
    }

    #[test]
    fn dollar_application() {
        assert_eq!(hev("sum $ map (*2) [1..3]"), LangValue::Int(12));
        // kanan-asosiatif: dbl (dbl (3 + 4)) = 28
        let v = hev("dbl x = x * 2\ndbl $ dbl $ 3 + 4");
        assert_eq!(v, LangValue::Int(28));
        assert_eq!(hev("head $ reverse [1,2,3]"), LangValue::Int(3));
    }

    #[test]
    fn amp_flipped_application() {
        assert_eq!(hev("5 & (+1)"), LangValue::Int(6));
        // kiri-asosiatif: (*2) (sum [1..3]) = 12
        assert_eq!(hev("[1..3] & sum & (*2)"), LangValue::Int(12));
    }

    #[test]
    fn dollar_amp_sections() {
        assert_eq!(hev("($ 5) negate"), LangValue::Int(-5));
        assert_eq!(hev("(negate $) 5"), LangValue::Int(-5));
        assert_eq!(hev("(& (*2)) 3"), LangValue::Int(6));
        assert_eq!(hev("(3 &) (*2)"), LangValue::Int(6));
        // `($)`/`(&)` sebagai nilai operator murni.
        assert_eq!(hev("($) negate 5"), LangValue::Int(-5));
        assert_eq!(hev("(&) 3 (*2)"), LangValue::Int(6));
    }

    #[test]
    fn flip_const_id() {
        assert_eq!(hev("flip (-) 3 10"), LangValue::Int(7));
        assert_eq!(hev("flip const 1 2"), LangValue::Int(2));
        assert_eq!(hev("map (flip (-) 1) [5, 6]"), lst(&[4, 5]));
        assert_eq!(hev("(const 5) 99"), LangValue::Int(5));
        assert_eq!(hev("map (const 0) [1,2,3]"), lst(&[0, 0, 0]));
        assert_eq!(hev("id 5"), LangValue::Int(5));
        assert_eq!(hev("map id [1,2]"), lst(&[1, 2]));
    }

    #[test]
    fn curry_uncurry() {
        assert_eq!(hev("curry (\\p -> sum p) 3 4"), LangValue::Int(7));
        assert_eq!(hev("uncurry (*) [3, 4]"), LangValue::Int(12));
        let v = hev("map (uncurry (*)) (zip [1,2,3] [4,5,6])");
        assert_eq!(v, lst(&[4, 10, 18]));
        // parsial: uncurry (+) menunggu pasangan.
        let v = hev("addp = uncurry (+)\naddp [10, 5]");
        assert_eq!(v, LangValue::Int(15));
    }

    #[test]
    fn until_iterates() {
        assert_eq!(hev("until (> 100) (*2) 1"), LangValue::Int(128));
        assert_eq!(hev("until (\\n -> mod n 6 == 0) (+1) 4"), LangValue::Int(6));
    }

    #[test]
    fn zip_with_curried_and_zip_with3() {
        assert_eq!(hev("zipWith (+) [1,2,3] [10,20,30]"), lst(&[11, 22, 33]));
        // list lebih pendek menang (ala Haskell).
        assert_eq!(hev("zipWith (*) [1,2] [10,20,30]"), lst(&[10, 40]));
        // parsial: zipWith (+) menunggu dua list.
        let v = hev("addL = zipWith (+)\naddL [1,2] [10,20]");
        assert_eq!(v, lst(&[11, 22]));
        let v = hev("zipWith3 (\\x y z -> x*100 + y*10 + z) [1,2] [3,4] [5,6]");
        assert_eq!(v, lst(&[135, 246]));
    }

    #[test]
    fn point_free_defs() {
        let v = hev("total = sum . map (* 2)\ntotal [1,2,3]");
        assert_eq!(v, LangValue::Int(12));
        // rantai tiga hop: sum (filter even (map (+1) [1..4])) = 6
        let v = hev("process = sum . filter even . map (+ 1)\nprocess [1,2,3,4]");
        assert_eq!(v, LangValue::Int(6));
        // komposisi + `$` + where saling bekerja.
        let v = hev("scale xs = sum . map (* k) $ xs\n  where k = 3\nscale [1,2,3]");
        assert_eq!(v, LangValue::Int(18));
    }

    #[test]
    fn err_compose_non_function() {
        let e = herr("1 . 2");
        assert!(e.message.contains("type mismatch"), "msg: {}", e.message);
        assert!(e.message.contains("'.'"), "msg: {}", e.message);
        assert_eq!(e.line, 1);
        assert!(e.position > 0);
        let e = herr("negate . 5");
        assert!(e.message.contains("type mismatch"), "msg: {}", e.message);
        let e = herr("flip 5 1 2");
        assert!(e.message.contains("harus fungsi"), "msg: {}", e.message);
        let e = herr("uncurry (*) 7");
        assert!(e.message.contains("uncurry"), "msg: {}", e.message);
        // `(: 2)` valid secara parse; error runtime saat dipakai (ala GHC).
        let e = herr("(:2) 1");
        assert!(e.message.contains("':'"), "msg: {}", e.message);
        let e = herr("until id (*2) 1");
        assert!(e.message.contains("predikat"), "msg: {}", e.message);
    }
}
