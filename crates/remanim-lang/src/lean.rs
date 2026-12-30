//! Checker/evaluator **Lean 4** subset aritmetika `Nat`/`Int` untuk ReManim.
//!
//! Subset yang didukung:
//! - `def name (x : Nat) ... : Nat := expr` (rekursi via `if-then-else`),
//!   konstanta nullary `def x : Nat := 5`; tipe param/return `Nat` **atau**
//!   `Int` (aritmetika Int tidak truncated pada subtraksi)
//! - `#eval expr` — evaluasi dan laporkan nilai
//! - `theorem name (n : Nat) : lhs = rhs := by simp` / `:= by native_decide` /
//!   `:= rfl` dan `example` — isi tactic `by` diabaikan (perlakukan sebagai
//!   "cek kernel-lite")
//! - Evaluator: literal, unary minus (`-1` -> Int), `+ - * / % ^`,
//!   `Nat.succ`, `Nat.pred`, `Nat.sub` (truncated di 0),
//!   `Nat.add/mul/min/max/div/modulo`, `Nat.zero`/`Nat.one`, `Nat.decEq`/
//!   `Nat.decLe`/`Nat.decLt` (Bool), `decide (prop)`, `min`/`max`,
//!   `if-then-else`
//!
//! **Kernel-lite verifikasi** untuk `theorem t : lhs = rhs`:
//! - bila kedua sisi konkret: bandingkan hasil evaluasi;
//! - bila ada variabel bebas: cek kesetaraan sintaktik, lalu normalisasi
//!   kanonik (polinomial) untuk identitas terkenal: `x + 0`, `0 + x`,
//!   `x * 1`, `1 * x`, `x - 0`, `x * 0`, `0 * x`, `x + x = 2 * x`,
//!   komutativitas & asosiativitas `+`/`*`. Bukan solver umum: hanya klaim
//!   `Verified` bila rule cocok; selain itu `Failed (<alasan>)`.
//!
//! Error parse memuat posisi byte & nomor baris sumber.

use std::collections::{HashMap, HashSet};

use crate::{LangError, LangValue};

// ============================= Lexer =============================

/// Token leksikal Lean subset.
#[derive(Debug, Clone, PartialEq)]
enum LTok {
    Num(i64),
    Ident(String),
    Sym(&'static str),
}

/// Token beserta posisi byte dalam sumber.
#[derive(Debug, Clone)]
struct LT2 {
    t: LTok,
    pos: usize,
}

const L_SYMS2: &[&str] = &[":=", "<=", ">=", "==", "!=", "&&", "||"];
const L_SYMS1: &[&str] = &["(", ")", ":", "+", "-", "*", "/", "%", "^", "<", ">", "=", ",", "#"];

/// Kata kunci subset.
const L_RESERVED: &[&str] = &["def", "theorem", "example", "by", "rfl", "if", "then", "else"];

/// Bangun `LangError` dengan nomor baris dari posisi byte.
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

/// Lex satu baris (offset byte absolut dipertahankan).
fn lex_lean_line(src: &str, start: usize, end: usize) -> Result<Vec<LT2>, LangError> {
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
                i = end; // komentar baris
            }
            b'0'..=b'9' => {
                let s0 = i;
                while i < end && b[i].is_ascii_digit() {
                    i += 1;
                }
                let v: i64 = src[s0..i].parse().map_err(|_| {
                    lerr(src, s0, "parse error: literal Nat di luar jangkauan i64")
                })?;
                out.push(LT2 { t: LTok::Num(v), pos: s0 });
            }
            _ if c.is_ascii_alphabetic() || c == b'_' => {
                let s0 = i;
                while i < end {
                    let ch = b[i];
                    if ch.is_ascii_alphanumeric() || ch == b'_' || ch == b'.' || ch == b'\'' {
                        i += 1;
                    } else {
                        break;
                    }
                }
                out.push(LT2 { t: LTok::Ident(src[s0..i].to_string()), pos: s0 });
            }
            _ => {
                let mut matched = false;
                for s in L_SYMS2 {
                    if src[i..].starts_with(s) {
                        out.push(LT2 { t: LTok::Sym(s), pos: i });
                        i += s.len();
                        matched = true;
                        break;
                    }
                }
                if matched {
                    continue;
                }
                for s in L_SYMS1 {
                    if src[i..].starts_with(s) {
                        out.push(LT2 { t: LTok::Sym(s), pos: i });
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

/// Tipe numerik subset: Nat (>= 0, sub truncated) atau Int (bebas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NumTy {
    Nat,
    Int,
}

/// Jenis node ekspresi Nat/Int.
#[derive(Debug, Clone, PartialEq)]
enum LK {
    Num(i64),
    Var(String),
    /// Operator biner: `+ - * / % ^ = == != < > <= >= && ||`.
    Bin(String, Box<LN>, Box<LN>),
    /// Unary minus: `-e` (menghasilkan Int).
    Neg(Box<LN>),
    /// Pemanggilan fungsi bernama (`Nat.succ x`, `fact (n - 1)`, `min a b`).
    Call(String, Vec<LN>),
    If(Box<LN>, Box<LN>, Box<LN>),
}

/// Ekspresi dengan posisi byte.
#[derive(Debug, Clone, PartialEq)]
struct LN {
    k: LK,
    pos: usize,
}

/// Definisi `def`.
#[derive(Debug, Clone)]
struct LDef {
    name: String,
    /// Parameter dengan tipe deklarasinya.
    params: Vec<(String, NumTy)>,
    body: LN,
    pos: usize,
}

/// Satu statement top-level.
#[derive(Debug, Clone)]
enum LStmt {
    Def(LDef),
    Eval(LN),
    Thm {
        name: String,
        /// Bila true -> `example` (bukan `theorem`).
        is_example: bool,
        params: Vec<(String, NumTy)>,
        lhs: LN,
        rhs: LN,
    },
}

// ============================= Parser =============================

struct LP<'a> {
    toks: &'a [LT2],
    i: usize,
    src: &'a str,
}

impl<'a> LP<'a> {
    fn new(toks: &'a [LT2], src: &'a str) -> Self {
        LP { toks, i: 0, src }
    }

    fn peek(&self) -> Option<&'a LT2> {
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
        matches!(self.peek(), Some(LT2 { t: LTok::Sym(x), .. }) if *x == s)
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
            Err(self.err(
                self.pos_here(),
                format!("parse error: expected '{s}'"),
            ))
        }
    }

    fn at_ident(&self, s: &str) -> bool {
        matches!(self.peek(), Some(LT2 { t: LTok::Ident(x), .. }) if x == s)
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
            Some(LT2 { t: LTok::Ident(x), pos }) => {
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

    /// Token bisa menjadi atom aplikasi?
    fn starts_atom(&self) -> bool {
        match self.peek() {
            Some(LT2 { t, .. }) => match t {
                LTok::Num(_) => true,
                LTok::Ident(x) => !L_RESERVED.contains(&x.as_str()),
                LTok::Sym(s) => matches!(*s, "("),
            },
            None => false,
        }
    }

    /// Parse anotasi tipe numerik: `Nat` atau `Int`.
    fn expect_num_type(&mut self) -> Result<NumTy, LangError> {
        let (ty, pos) = self.expect_ident("tipe (Nat/Int)")?;
        match ty.as_str() {
            "Nat" => Ok(NumTy::Nat),
            "Int" => Ok(NumTy::Int),
            _ => Err(self.err(pos, format!("type '{ty}' not supported in this subset"))),
        }
    }

    /// Parse parameter `(x : Nat)` / `(x : Int)`.
    fn parse_params(&mut self) -> Result<Vec<(String, NumTy)>, LangError> {
        let mut params = Vec::new();
        while self.at_sym("(") {
            self.bump();
            let (name, npos) = self.expect_ident("nama parameter")?;
            if L_RESERVED.contains(&name.as_str()) {
                return Err(self.err(npos, "parse error: kata kunci tidak bisa menjadi parameter"));
            }
            self.expect_sym(":")?;
            let ty = self.expect_num_type()?;
            self.expect_sym(")")?;
            params.push((name, ty));
        }
        Ok(params)
    }

    // ---- precedence ladder ----

    fn parse_expr(&mut self) -> Result<LN, LangError> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<LN, LangError> {
        let l = self.parse_and()?;
        if self.at_sym("||") {
            let pos = self.pos_here();
            self.bump();
            let r = self.parse_or()?;
            return Ok(LN { k: LK::Bin("||".into(), Box::new(l), Box::new(r)), pos });
        }
        Ok(l)
    }

    fn parse_and(&mut self) -> Result<LN, LangError> {
        let l = self.parse_cmp()?;
        if self.at_sym("&&") {
            let pos = self.pos_here();
            self.bump();
            let r = self.parse_and()?;
            return Ok(LN { k: LK::Bin("&&".into(), Box::new(l), Box::new(r)), pos });
        }
        Ok(l)
    }

    fn parse_cmp(&mut self) -> Result<LN, LangError> {
        let l = self.parse_add()?;
        let op = match self.peek() {
            Some(LT2 { t: LTok::Sym(x), .. })
                if matches!(*x, "=" | "==" | "!=" | "<" | "<=" | ">" | ">=") =>
            {
                Some(*x)
            }
            _ => None,
        };
        if let Some(op) = op {
            let pos = self.pos_here();
            self.bump();
            let r = self.parse_add()?;
            return Ok(LN { k: LK::Bin(op.into(), Box::new(l), Box::new(r)), pos });
        }
        Ok(l)
    }

    fn parse_add(&mut self) -> Result<LN, LangError> {
        let mut l = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Some(LT2 { t: LTok::Sym(x), .. }) if matches!(*x, "+" | "-") => *x,
                _ => break,
            };
            let pos = self.pos_here();
            self.bump();
            let r = self.parse_mul()?;
            l = LN { k: LK::Bin(op.into(), Box::new(l), Box::new(r)), pos };
        }
        Ok(l)
    }

    fn parse_mul(&mut self) -> Result<LN, LangError> {
        let mut l = self.parse_pow()?;
        loop {
            let op = match self.peek() {
                Some(LT2 { t: LTok::Sym(x), .. }) if matches!(*x, "*" | "/" | "%") => *x,
                _ => break,
            };
            let pos = self.pos_here();
            self.bump();
            let r = self.parse_pow()?;
            l = LN { k: LK::Bin(op.into(), Box::new(l), Box::new(r)), pos };
        }
        Ok(l)
    }

    fn parse_pow(&mut self) -> Result<LN, LangError> {
        let base = self.parse_app()?;
        if self.at_sym("^") {
            let pos = self.pos_here();
            self.bump();
            let e = self.parse_pow()?; // right-assoc
            return Ok(LN { k: LK::Bin("^".into(), Box::new(base), Box::new(e)), pos });
        }
        Ok(base)
    }

    fn parse_app(&mut self) -> Result<LN, LangError> {
        let head = self.parse_atom()?;
        if !self.starts_atom() {
            return Ok(head);
        }
        // Hanya fungsi bernama yang bisa diaplikasikan (subset Lean Nat).
        match &head.k {
            LK::Var(name) => {
                let mut args = Vec::new();
                while self.starts_atom() {
                    args.push(self.parse_atom()?);
                }
                let name = name.clone();
                Ok(LN { k: LK::Call(name, args), pos: head.pos })
            }
            _ => Err(self.err(
                head.pos,
                "parse error: nilai non-fungsi tidak bisa diaplikasikan",
            )),
        }
    }

    fn parse_atom(&mut self) -> Result<LN, LangError> {
        let (tok, pos) = match self.peek() {
            Some(t) => (t.t.clone(), t.pos),
            None => return Err(self.err(self.pos_here(), "parse error: ekspresi tidak lengkap")),
        };
        match tok {
            LTok::Num(v) => {
                self.bump();
                Ok(LN { k: LK::Num(v), pos })
            }
            LTok::Ident(name) => match name.as_str() {
                "if" => {
                    self.bump();
                    let c = self.parse_expr()?;
                    if !self.eat_ident("then") {
                        return Err(self.err(self.pos_here(), "parse error: expected 'then'"));
                    }
                    let t = self.parse_expr()?;
                    if !self.eat_ident("else") {
                        return Err(self.err(self.pos_here(), "parse error: expected 'else'"));
                    }
                    let e = self.parse_expr()?;
                    Ok(LN { k: LK::If(Box::new(c), Box::new(t), Box::new(e)), pos })
                }
                s if L_RESERVED.contains(&s) => Err(self.err(
                    pos,
                    format!("parse error: kata kunci '{s}' tidak boleh di sini"),
                )),
                _ => {
                    self.bump();
                    Ok(LN { k: LK::Var(name), pos })
                }
            },
            LTok::Sym("(") => {
                self.bump();
                let e = self.parse_expr()?;
                self.expect_sym(")")?;
                Ok(e)
            }
            // Unary minus: `-e` -> Int (aplikasi fungsi mengikat lebih kuat,
            // gaya Lean: `-fact 3` = `-(fact 3)`).
            LTok::Sym("-") => {
                self.bump();
                let inner = self.parse_app()?;
                Ok(LN { k: LK::Neg(Box::new(inner)), pos })
            }
            _ => Err(self.err(pos, format!("parse error: token tidak terduga {tok:?}"))),
        }
    }
}

// ============================= Parser statement =============================

/// Parse satu statement dari token satu baris.
fn parse_stmt(toks: &[LT2], src: &str) -> Result<LStmt, LangError> {
    let mut p = LP::new(toks, src);
    match p.peek() {
        Some(LT2 { t: LTok::Ident(x), .. }) if x == "def" => {
            p.bump();
            let (name, pos) = p.expect_ident("nama definisi")?;
            if L_RESERVED.contains(&name.as_str()) {
                return Err(p.err(pos, "parse error: kata kunci tidak bisa menjadi nama def"));
            }
            let params = p.parse_params()?;
            if p.eat_sym(":") {
                p.expect_num_type()?;
            }
            p.expect_sym(":=")?;
            let body = p.parse_expr()?;
            if !p.at_end() {
                return Err(p.err(p.pos_here(), "parse error: token berlebih setelah def"));
            }
            Ok(LStmt::Def(LDef { name, params, body, pos }))
        }
        Some(LT2 { t: LTok::Ident(x), .. }) if x == "theorem" || x == "example" => {
            let is_thm = x == "theorem";
            p.bump();
            let (name, pos) = if is_thm {
                p.expect_ident("nama theorem")?
            } else {
                ("example".to_string(), p.pos_here())
            };
            if is_thm && L_RESERVED.contains(&name.as_str()) {
                return Err(p.err(pos, "parse error: kata kunci tidak bisa menjadi nama theorem"));
            }
            let params = p.parse_params()?;
            p.expect_sym(":")?;
            let lhs = p.parse_expr()?;
            // Proposisi harus kesamaan `lhs = rhs` (atau `==`).
            let (op, rhs) = match &lhs.k {
                LK::Bin(op, _, r) if op == "=" || op == "==" => {
                    let rhs = (**r).clone();
                    (op.clone(), rhs)
                }
                _ => {
                    return Err(p.err(
                        lhs.pos,
                        "parse error: proposisi theorem harus berupa kesamaan 'lhs = rhs'",
                    ))
                }
            };
            let lop = match &lhs.k {
                LK::Bin(_, l, _) => (**l).clone(),
                _ => unreachable!(),
            };
            let _ = op;
            p.expect_sym(":=")?;
            // Proof term: `by <tactics>` (isi diabaikan) atau `rfl`.
            if p.eat_ident("by") {
                // Sisa baris = tactic block; diabaikan sepenuhnya (cek
                // kernel-lite yang menentukan verdict).
                while !p.at_end() {
                    p.bump();
                }
            } else if p.eat_ident("rfl") {
                // reflexivity — tetap lewat kernel-lite.
            } else {
                return Err(p.err(
                    p.pos_here(),
                    "parse error: unsupported proof term (expected 'by <tactics>' atau 'rfl')",
                ));
            }
            if !p.at_end() {
                return Err(p.err(p.pos_here(), "parse error: token berlebih setelah proof"));
            }
            Ok(LStmt::Thm { name, is_example: !is_thm, params, lhs: lop, rhs })
        }
        Some(LT2 { t: LTok::Sym("#"), .. }) => {
            p.bump();
            let (kw, pos) = p.expect_ident("perintah #eval")?;
            if kw != "eval" {
                return Err(p.err(pos, format!("parse error: perintah '#{kw}' tidak dikenal")));
            }
            let e = p.parse_expr()?;
            if !p.at_end() {
                return Err(p.err(p.pos_here(), "parse error: token berlebih setelah #eval"));
            }
            Ok(LStmt::Eval(e))
        }
        _ => Err(p.err(
            p.pos_here(),
            "parse error: expected 'def', 'theorem', 'example', atau '#eval'",
        )),
    }
}

/// Parse seluruh sumber (statement per baris).
fn parse_program(source: &str) -> Result<Vec<LStmt>, LangError> {
    let mut stmts = Vec::new();
    let mut off = 0usize;
    for raw in source.split('\n') {
        let trimmed = raw.trim_start();
        let skip = trimmed.is_empty() || trimmed.starts_with("--");
        if !skip {
            let toks = lex_lean_line(source, off, off + raw.len())?;
            if !toks.is_empty() {
                stmts.push(parse_stmt(&toks, source)?);
            }
        }
        off += raw.len() + 1;
    }
    Ok(stmts)
}

// ============================= Kernel-lite =============================

/// Bentuk kanonik polinomial Nat: `c + sum(k * prod(vars))`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Canon {
    /// Konstanta.
    c: i64,
    /// Koefisien per produk variabel (nama variabel terurut).
    terms: HashMap<Vec<String>, i64>,
}

impl Canon {
    fn constant(v: i64) -> Self {
        Canon { c: v, terms: HashMap::new() }
    }

    fn var(v: &str) -> Self {
        let mut terms = HashMap::new();
        terms.insert(vec![v.to_string()], 1);
        Canon { c: 0, terms }
    }

    fn add(mut self, other: &Canon) -> Canon {
        self.c += other.c;
        for (k, v) in &other.terms {
            let e = self.terms.entry(k.clone()).or_insert(0);
            *e += v;
            if *e == 0 {
                self.terms.remove(k);
            }
        }
        self
    }

    fn mul(self, other: &Canon) -> Canon {
        let mut out = Canon::constant(self.c * other.c);
        // distribusi term × term dan term × konstanta
        for (ka, va) in &self.terms {
            for (kb, vb) in &other.terms {
                let mut vars = ka.clone();
                vars.extend(kb.iter().cloned());
                vars.sort();
                *out.terms.entry(vars).or_insert(0) += va * vb;
            }
        }
        for (kb, vb) in &other.terms {
            if self.c != 0 {
                *out.terms.entry(kb.clone()).or_insert(0) += vb * self.c;
            }
        }
        for (ka, va) in &self.terms {
            if other.c != 0 {
                *out.terms.entry(ka.clone()).or_insert(0) += va * other.c;
            }
        }
        out.terms.retain(|_, v| *v != 0);
        out
    }

    /// Semua koefisien nol (konstanta murni)?
    fn is_const(&self) -> Option<i64> {
        if self.terms.is_empty() {
            Some(self.c)
        } else {
            None
        }
    }

    fn display(&self) -> String {
        let mut keys: Vec<&Vec<String>> = self.terms.keys().collect();
        keys.sort();
        let mut parts: Vec<String> = Vec::new();
        for k in keys {
            let coef = self.terms[k];
            let prod = match k.len() {
                0 => continue,
                1 => k[0].clone(),
                _ => k.join(" * "),
            };
            parts.push(if coef == 1 { prod } else { format!("{coef} * {prod}") });
        }
        if self.c != 0 || parts.is_empty() {
            parts.push(self.c.to_string());
        }
        parts.join(" + ")
    }
}

/// Kumpulkan nama variabel bebas dalam ekspresi.
fn collect_vars(e: &LN, out: &mut HashSet<String>) {
    match &e.k {
        LK::Num(_) => {}
        LK::Var(v) => {
            out.insert(v.clone());
        }
        LK::Bin(_, a, b) => {
            collect_vars(a, out);
            collect_vars(b, out);
        }
        LK::Neg(a) => collect_vars(a, out),
        LK::Call(_, args) => {
            for a in args {
                collect_vars(a, out);
            }
        }
        LK::If(c, t, e2) => {
            collect_vars(c, out);
            collect_vars(t, out);
            collect_vars(e2, out);
        }
    }
}

/// Normalisasi kanonik untuk kernel-lite. `Err(reason)` = di luar set
/// identitas yang didukung (jangan klaim Verified).
fn canon(e: &LN, defs: &HashMap<String, LDef>) -> Result<Canon, String> {
    match &e.k {
        LK::Num(v) => Ok(Canon::constant(*v)),
        LK::Var(v) => Ok(Canon::var(v)),
        LK::Bin(op, a, b) => {
            let ca = canon(a, defs)?;
            let cb = canon(b, defs)?;
            match op.as_str() {
                "+" => Ok(ca.add(&cb)),
                "-" => {
                    // Hanya subtrahend 0 yang aman (Nat.sub truncated di 0).
                    if cb.is_const() == Some(0) {
                        Ok(ca)
                    } else {
                        Err("subtraksi dengan pengurang non-nol di luar set identitas \
                            (Nat.sub truncated di 0, tidak bisa dinormalisasi)"
                            .to_string())
                    }
                }
                "*" => Ok(ca.mul(&cb)),
                "/" => match cb.is_const() {
                    Some(1) => Ok(ca),
                    Some(0) => Ok(Canon::constant(0)), // Nat div-by-zero = 0
                    Some(_) => {
                        Err("pembagian dengan pembagi selain 0/1 di luar set identitas".to_string())
                    }
                    None => Err("pembagian simbolik di luar set identitas".to_string()),
                },
                "%" => Err("modulo simbolik di luar set identitas".to_string()),
                "^" => match cb.is_const() {
                    Some(k) if (0..=32).contains(&k) => {
                        let mut acc = Canon::constant(1);
                        for _ in 0..k {
                            acc = acc.mul(&ca);
                        }
                        Ok(acc)
                    }
                    Some(_) => Err("eksponen '^' terlalu besar untuk kernel-lite".to_string()),
                    None => Err("eksponen simbolik di luar set identitas".to_string()),
                },
                _ => Err(format!("operator '{op}' bukan kesamaan aritmetika")),
            }
        }
        LK::Neg(a) => {
            let _ = canon(a, defs)?;
            Err("negasi simbolik (Int) di luar set identitas kernel-lite".to_string())
        }
        LK::Call(name, args) => {
            let mut cs: Vec<Option<i64>> = Vec::with_capacity(args.len());
            let mut cans: Vec<Canon> = Vec::with_capacity(args.len());
            for a in args {
                let c = canon(a, defs)?;
                cs.push(c.is_const());
                cans.push(c);
            }
            match name.as_str() {
                "Nat.succ" if args.len() == 1 => match cs[0] {
                    Some(k) => Ok(Canon::constant(k + 1)),
                    None => Ok(cans[0].clone().add(&Canon::constant(1))),
                },
                "Nat.pred" if args.len() == 1 => {
                    let k = cs[0].ok_or("Nat.pred simbolik di luar set identitas")?;
                    Ok(Canon::constant((k - 1).max(0)))
                }
                "Nat.sub" if args.len() == 2 => {
                    if let (Some(a), Some(b)) = (cs[0], cs[1]) {
                        return Ok(Canon::constant((a - b).max(0)));
                    }
                    if cs[1] == Some(0) {
                        return Ok(cans[0].clone());
                    }
                    Err("Nat.sub simbolik di luar set identitas (truncated)".to_string())
                }
                "Nat.add" if args.len() == 2 => {
                    Ok(canon(&args[0], defs)?.add(&canon(&args[1], defs)?))
                }
                "Nat.mul" if args.len() == 2 => {
                    Ok(canon(&args[0], defs)?.mul(&canon(&args[1], defs)?))
                }
                "Nat.min" | "min" if args.len() == 2 => {
                    let a = cs[0].ok_or("min simbolik di luar set identitas")?;
                    let b = cs[1].ok_or("min simbolik di luar set identitas")?;
                    Ok(Canon::constant(a.min(b)))
                }
                "Nat.max" | "max" if args.len() == 2 => {
                    let a = cs[0].ok_or("max simbolik di luar set identitas")?;
                    let b = cs[1].ok_or("max simbolik di luar set identitas")?;
                    Ok(Canon::constant(a.max(b)))
                }
                "Nat.div" if args.len() == 2 => {
                    let cb = canon(&args[1], defs)?;
                    match cb.is_const() {
                        Some(1) => canon(&args[0], defs),
                        Some(0) => Ok(Canon::constant(0)),
                        _ => Err("Nat.div simbolik di luar set identitas".to_string()),
                    }
                }
                "Nat.modulo" if args.len() == 2 => {
                    Err("Nat.modulo simbolik di luar set identitas".to_string())
                }
                other => {
                    if !args.is_empty() || !defs.contains_key(other) {
                        Err(format!(
                            "kernel-lite: '{other}' bukan builtin Nat yang didukung \
                            dalam identitas simbolik"
                        ))
                    } else {
                        // Definisi nullary: kembangkan body-nya.
                        match defs.get(other) {
                            Some(d) => canon(&d.body, defs),
                            None => Err(format!("unknown identifier '{other}'")),
                        }
                    }
                }
            }
        }
        LK::If(c, t, f) => {
            let mut vars = HashSet::new();
            collect_vars(c, &mut vars);
            if !vars.is_empty() {
                return Err("kondisi 'if' simbolik di luar set identitas".to_string());
            }
            let mut r = Runner::new(defs, "");
            match leval(c, &HashMap::new(), &mut r) {
                Ok(LV::B(true)) => canon(t, defs),
                Ok(LV::B(false)) => canon(f, defs),
                Ok(v) => Err(format!("kondisi 'if' bukan Bool ({:?})", v)),
                Err(_) => Err("kondisi 'if' gagal dievaluasi".to_string()),
            }
        }
    }
}

// ============================= Evaluator Nat =============================

/// Nilai dinamis Lean subset: Nat, Int, atau Bool (untuk kondisi `if`).
#[derive(Debug, Clone, PartialEq)]
enum LV {
    N(i64),
    I(i64),
    B(bool),
}

impl LV {
    /// Tampilan ringkas untuk pesan verdict.
    fn show(&self) -> String {
        match self {
            LV::N(n) | LV::I(n) => n.to_string(),
            LV::B(b) => b.to_string(),
        }
    }
    fn is_int(&self) -> bool {
        matches!(self, LV::I(_))
    }
}

/// Konteks evaluasi (budget langkah).
struct Runner<'a> {
    defs: &'a HashMap<String, LDef>,
    src: &'a str,
    steps: u64,
}

const L_STEP_BUDGET: u64 = 1_000_000;

impl<'a> Runner<'a> {
    fn new(defs: &'a HashMap<String, LDef>, src: &'a str) -> Self {
        Runner { defs, src, steps: 0 }
    }

    fn tick(&mut self, pos: usize) -> Result<(), LangError> {
        self.steps += 1;
        if self.steps > L_STEP_BUDGET {
            Err(lerr(
                self.src,
                pos,
                "runtime error: budget evaluasi terlampaui (kemungkinan rekursi tak hingga)",
            ))
        } else {
            Ok(())
        }
    }
}

fn nat_of(v: &LV, what: &str, pos: usize, src: &str) -> Result<i64, LangError> {
    match v {
        LV::N(n) => Ok(*n),
        LV::I(_) => Err(lerr(
            src,
            pos,
            format!("type mismatch: {what} mengharapkan Nat, mendapat Int"),
        )),
        _ => Err(lerr(
            src,
            pos,
            format!("type mismatch: {what} mengharapkan Nat, mendapat Bool"),
        )),
    }
}

/// Angka Nat/Int apa pun (untuk operator polimorfik).
fn num_of(v: &LV, what: &str, pos: usize, src: &str) -> Result<i64, LangError> {
    match v {
        LV::N(n) | LV::I(n) => Ok(*n),
        _ => Err(lerr(
            src,
            pos,
            format!("type mismatch: {what} mengharapkan numerik, mendapat Bool"),
        )),
    }
}

/// Bangun nilai hasil: Int bila salah satu operand Int, selain itu Nat.
fn mk_num(v: i64, int_result: bool) -> LV {
    if int_result {
        LV::I(v)
    } else {
        LV::N(v)
    }
}

/// Kesetaraan numerik lintas Nat/Int (subset ini tidak mengetik ekspresi,
/// jadi `(-1 + 1 : Int) = (0 : Nat)` dinilai benar secara numerik).
fn lv_eq(a: &LV, b: &LV) -> bool {
    match (a, b) {
        (LV::B(x), LV::B(y)) => x == y,
        (LV::N(x) | LV::I(x), LV::N(y) | LV::I(y)) => x == y,
        _ => false,
    }
}

/// Konversi nilai ke tipe parameter deklarasi (Nat coerces ke Int; Int ke
/// Nat hanya bila >= 0).
fn coerce_to(ty: NumTy, v: LV) -> Result<LV, String> {
    match (ty, v) {
        (NumTy::Nat, n @ LV::N(_)) => Ok(n),
        (NumTy::Nat, LV::I(n)) if n >= 0 => Ok(LV::N(n)),
        (NumTy::Nat, LV::I(n)) => Err(format!(
            "type mismatch: parameter Nat menerima Int negatif ({n})"
        )),
        (NumTy::Nat, LV::B(_)) => Err("type mismatch: mengharapkan Nat, mendapat Bool".into()),
        (NumTy::Int, LV::N(n)) => Ok(LV::I(n)),
        (NumTy::Int, i @ LV::I(_)) => Ok(i),
        (NumTy::Int, LV::B(_)) => Err("type mismatch: mengharapkan Int, mendapat Bool".into()),
    }
}

/// Evaluasi ekspresi Nat/Int subset Lean.
fn leval(
    e: &LN,
    env: &HashMap<String, LV>,
    r: &mut Runner,
) -> Result<LV, LangError> {
    r.tick(e.pos)?;
    match &e.k {
        LK::Num(v) => Ok(LV::N(*v)),
        LK::Neg(a) => {
            let v = leval(a, env, r)?;
            let n = num_of(&v, "unary '-'", a.pos, r.src)?;
            n.checked_neg().map(LV::I).ok_or_else(|| {
                lerr(r.src, e.pos, "runtime error: Nat arithmetic overflow")
            })
        }
        LK::Var(name) => {
            if let Some(v) = env.get(name) {
                return Ok(v.clone());
            }
            if let Some(d) = r.defs.get(name) {
                // Definisi nullary dievaluasi langsung.
                if d.params.is_empty() {
                    let empty = HashMap::new();
                    return leval(&d.body, &empty, r);
                }
                return Err(lerr(
                    r.src,
                    e.pos,
                    format!(
                        "runtime error: fungsi '{}' dipanggil tanpa argumen (butuh {} parameter)",
                        d.name,
                        d.params.len()
                    ),
                ));
            }
            match name.as_str() {
                "Nat.zero" => Ok(LV::N(0)),
                "Nat.one" => Ok(LV::N(1)),
                _ => Err(lerr(
                    r.src,
                    e.pos,
                    format!("runtime error: unknown identifier '{name}'"),
                )),
            }
        }
        LK::Bin(op, a, b) => {
            let va = leval(a, env, r)?;
            let vb = leval(b, env, r)?;
            match op.as_str() {
                "+" | "*" | "/" | "%" | "-" | "^" => {
                    let x = num_of(&va, &format!("'{op}'"), a.pos, r.src)?;
                    let y = num_of(&vb, &format!("'{op}'"), b.pos, r.src)?;
                    let int_result = va.is_int() || vb.is_int();
                    let overflow = || {
                        lerr(r.src, e.pos, "runtime error: Nat arithmetic overflow")
                    };
                    match op.as_str() {
                        "+" => x.checked_add(y).map(|v| mk_num(v, int_result)).ok_or_else(overflow),
                        "*" => x.checked_mul(y).map(|v| mk_num(v, int_result)).ok_or_else(overflow),
                        // Nat-Nat: Lean Nat.sub truncated di 0; libatkan Int
                        // -> subtraksi penuh.
                        "-" => {
                            if int_result {
                                x.checked_sub(y).map(|v| mk_num(v, true)).ok_or_else(overflow)
                            } else {
                                Ok(LV::N((x - y).max(0)))
                            }
                        }
                        // Lean: div/mod by zero terdefinisi (0 dan x).
                        "/" => Ok(mk_num(if y == 0 { 0 } else { x / y }, int_result)),
                        "%" => Ok(mk_num(if y == 0 { x } else { x % y }, int_result)),
                        _ => {
                            // Eksponen harus Nat (bila Int -> error tipe).
                            let k = nat_of(&vb, "eksponen '^'", b.pos, r.src)?;
                            let ku = u32::try_from(k).map_err(|_| {
                                lerr(r.src, e.pos, "runtime error: eksponen '^' terlalu besar")
                            })?;
                            x.checked_pow(ku)
                                .map(|v| mk_num(v, int_result))
                                .ok_or_else(overflow)
                        }
                    }
                }
                "=" | "==" => Ok(LV::B(lv_eq(&va, &vb))),
                "!=" => Ok(LV::B(!lv_eq(&va, &vb))),
                "<" | "<=" | ">" | ">=" => {
                    let x = num_of(&va, &format!("'{op}'"), a.pos, r.src)?;
                    let y = num_of(&vb, &format!("'{op}'"), b.pos, r.src)?;
                    Ok(LV::B(match op.as_str() {
                        "<" => x < y,
                        "<=" => x <= y,
                        ">" => x > y,
                        _ => x >= y,
                    }))
                }
                "&&" | "||" => match (va, vb) {
                    (LV::B(x), LV::B(y)) => {
                        Ok(LV::B(if *op == "&&" { x && y } else { x || y }))
                    }
                    _ => Err(lerr(
                        r.src,
                        e.pos,
                        format!("type mismatch: '{op}' mengharapkan Bool"),
                    )),
                },
                _ => Err(lerr(
                    r.src,
                    e.pos,
                    format!("runtime error: operator '{op}' tidak dikenal"),
                )),
            }
        }
        LK::Call(name, args) => call_fn(name, args, e.pos, env, r),
        LK::If(c, t, f) => {
            let cv = leval(c, env, r)?;
            match cv {
                LV::B(true) => leval(t, env, r),
                LV::B(false) => leval(f, env, r),
                _ => Err(lerr(
                    r.src,
                    c.pos,
                    "type mismatch: kondisi 'if' mengharapkan Bool",
                )),
            }
        }
    }
}

/// Pemanggilan fungsi builtin Nat & definisi user.
fn call_fn(
    name: &str,
    args: &[LN],
    pos: usize,
    env: &HashMap<String, LV>,
    r: &mut Runner,
) -> Result<LV, LangError> {
    // Evaluasi argumen dulu (eager).
    let mut vals = Vec::with_capacity(args.len());
    for a in args {
        vals.push(leval(a, env, r)?);
    }
    let want = |n: usize| -> Result<(), LangError> {
        if vals.len() == n {
            Ok(())
        } else {
            Err(lerr(
                r.src,
                pos,
                format!(
                    "runtime error: '{name}' dipanggil dengan {} argumen, butuh {n}",
                    vals.len()
                ),
            ))
        }
    };
    let nat = |i: usize| -> Result<i64, LangError> { nat_of(&vals[i], name, pos, r.src) };
    match name {
        "Nat.succ" => {
            want(1)?;
            nat(0)?
                .checked_add(1)
                .map(LV::N)
                .ok_or_else(|| lerr(r.src, pos, "runtime error: Nat arithmetic overflow"))
        }
        "Nat.pred" => {
            want(1)?;
            Ok(LV::N((nat(0)? - 1).max(0)))
        }
        "Nat.sub" => {
            want(2)?;
            Ok(LV::N((nat(0)? - nat(1)?).max(0)))
        }
        "Nat.add" => {
            want(2)?;
            nat(0)?
                .checked_add(nat(1)?)
                .map(LV::N)
                .ok_or_else(|| lerr(r.src, pos, "runtime error: Nat arithmetic overflow"))
        }
        "Nat.mul" => {
            want(2)?;
            nat(0)?
                .checked_mul(nat(1)?)
                .map(LV::N)
                .ok_or_else(|| lerr(r.src, pos, "runtime error: Nat arithmetic overflow"))
        }
        "Nat.div" => {
            want(2)?;
            let y = nat(1)?;
            Ok(LV::N(if y == 0 { 0 } else { nat(0)? / y }))
        }
        "Nat.modulo" => {
            want(2)?;
            let y = nat(1)?;
            Ok(LV::N(if y == 0 { nat(0)? } else { nat(0)? % y }))
        }
        "Nat.min" | "min" => {
            want(2)?;
            Ok(LV::N(nat(0)?.min(nat(1)?)))
        }
        "Nat.max" | "max" => {
            want(2)?;
            Ok(LV::N(nat(0)?.max(nat(1)?)))
        }
        // decidability-style checks (Bool)
        "decide" => {
            want(1)?;
            match &vals[0] {
                LV::B(b) => Ok(LV::B(*b)),
                other => Err(lerr(
                    r.src,
                    pos,
                    format!(
                        "type mismatch: decide mengharapkan Prop (Bool), mendapat {:?}",
                        other
                    ),
                )),
            }
        }
        "Nat.decEq" => {
            want(2)?;
            Ok(LV::B(nat(0)? == nat(1)?))
        }
        "Nat.decLe" => {
            want(2)?;
            Ok(LV::B(nat(0)? <= nat(1)?))
        }
        "Nat.decLt" => {
            want(2)?;
            Ok(LV::B(nat(0)? < nat(1)?))
        }
        _ => {
            if let Some(d) = r.defs.get(name) {
                if d.params.len() != vals.len() {
                    return Err(lerr(
                        r.src,
                        pos,
                        format!(
                            "runtime error: '{}' dipanggil dengan {} argumen, butuh {}",
                            name,
                            vals.len(),
                            d.params.len()
                        ),
                    ));
                }
                let mut env2 = HashMap::new();
                for ((p, pty), v) in d.params.iter().zip(vals.into_iter()) {
                    let cv = coerce_to(*pty, v)
                        .map_err(|m| lerr(r.src, pos, format!("argumen '{p}': {m}")))?;
                    env2.insert(p.clone(), cv);
                }
                return leval(&d.body, &env2, r);
            }
            Err(lerr(
                r.src,
                pos,
                format!("runtime error: unknown identifier '{name}'"),
            ))
        }
    }
}

// ============================= Kernel-lite verdict =============================

/// Verifikasi proposisi `lhs = rhs` (kernel-lite) -> teks verdict.
fn check_prop(
    name: &str,
    is_example: bool,
    params: &[(String, NumTy)],
    lhs: &LN,
    rhs: &LN,
    defs: &HashMap<String, LDef>,
    src: &str,
) -> Result<LangValue, LangError> {
    let mut vars = HashSet::new();
    collect_vars(lhs, &mut vars);
    collect_vars(rhs, &mut vars);
    let pset: HashSet<&String> = params.iter().map(|(p, _)| p).collect();
    let has_free = vars.iter().any(|v| pset.contains(v));
    let verdict = if !has_free {
        // Kedua sisi konkret: bandingkan evaluasi (semantik Nat/Int penuh).
        let mut r = Runner::new(defs, src);
        let empty = HashMap::new();
        let a = leval(lhs, &empty, &mut r)?;
        let b = leval(rhs, &empty, &mut r)?;
        if lv_eq(&a, &b) {
            "Verified".to_string()
        } else {
            format!(
                "Failed (lhs mengevaluasi ke {}, rhs ke {})",
                a.show(),
                b.show()
            )
        }
    } else {
        // Variabel bebas: semua identifier harus parameter theorem.
        if let Some(v) = vars.iter().find(|v| !pset.contains(*v)) {
            return Err(lerr(src, lhs.pos, format!("runtime error: unknown identifier '{v}'")));
        }
        if lhs == rhs {
            // Kesetaraan sintaktik: reflexivity selalu benar.
            "Verified".to_string()
        } else {
            match (canon(lhs, defs), canon(rhs, defs)) {
                (Ok(cl), Ok(cr)) if cl == cr => "Verified".to_string(),
                (Ok(cl), Ok(cr)) => format!(
                    "Failed (sisi normalisasi berbeda: '{}' vs '{}')",
                    cl.display(),
                    cr.display()
                ),
                (Err(reason), _) | (_, Err(reason)) => format!("Failed ({reason})"),
            }
        }
    };
    let prefix = if is_example {
        name.to_string()
    } else {
        format!("theorem {name}")
    };
    Ok(LangValue::Str(format!("{prefix}: {verdict}")))
}

// ============================= Entry point =============================

/// Jalankan seluruh statement; hasil per statement dengan label.
fn run(source: &str) -> Result<Vec<(String, LangValue)>, LangError> {
    let stmts = parse_program(source)?;
    let mut defs: HashMap<String, LDef> = HashMap::new();
    let mut out = Vec::new();
    let mut steps = 0u64;
    for s in &stmts {
        match s {
            LStmt::Def(d) => {
                if defs.contains_key(&d.name) {
                    return Err(lerr(
                        source,
                        d.pos,
                        format!("runtime error: def '{}' didefinisikan dua kali", d.name),
                    ));
                }
                out.push((format!("def {}", d.name), LangValue::Func(d.name.clone())));
                defs.insert(d.name.clone(), d.clone());
            }
            LStmt::Eval(e) => {
                let mut rr = Runner::new(&defs, source);
                rr.steps = steps;
                let v = leval(e, &HashMap::new(), &mut rr)?;
                steps = rr.steps;
                out.push(("#eval".to_string(), to_lang(&v)));
            }
            LStmt::Thm { name, is_example, params, lhs, rhs, .. } => {
                let v = check_prop(name, *is_example, params, lhs, rhs, &defs, source)?;
                let label = if *is_example {
                    "example".to_string()
                } else {
                    format!("theorem {name}")
                };
                out.push((label, v));
            }
        }
    }
    Ok(out)
}

fn to_lang(v: &LV) -> LangValue {
    match v {
        LV::N(n) | LV::I(n) => LangValue::Int(*n),
        LV::B(b) => LangValue::Bool(*b),
    }
}

/// Evaluasi satu unit sumber **Lean** subset.
///
/// Mengembalikan nilai statement TERAKHIR (hasil `#eval`, verdict theorem
/// berupa `Str`, atau `Func(name)` untuk `def`); program kosong -> `Unit`.
pub fn eval(source: &str) -> Result<LangValue, LangError> {
    let items = run(source)?;
    Ok(items
        .into_iter()
        .next_back()
        .map(|(_, v)| v)
        .unwrap_or(LangValue::Unit))
}

/// Versi multi-statement untuk CLI/demo: `(label, nilai)` per statement.
///
/// Bila terjadi error, entry terakhir berisi pesan error sebagai `Str`
/// (kontrak fungsi tidak memakai `Result`).
pub fn eval_all(source: &str) -> Vec<(String, LangValue)> {
    match run(source) {
        Ok(v) => v,
        Err(e) => vec![(
            "error".to_string(),
            LangValue::Str(format!("error: {e}")),
        )],
    }
}

// ============================= Tests =============================

#[cfg(test)]
mod tests {
    use super::*;

    fn lev(src: &str) -> LangValue {
        eval(src).unwrap_or_else(|e| panic!("eval gagal: {e} | src: {src:?}"))
    }
    fn lerr_of(src: &str) -> LangError {
        eval(src).expect_err(src)
    }
    fn thm(src: &str) -> String {
        match lev(src) {
            LangValue::Str(s) => s,
            v => panic!("verdict theorem bukan Str: {v:?}"),
        }
    }

    // ---- def & #eval ----

    #[test]
    fn def_factorial_recursive() {
        let v = lev(
            "def fact (n : Nat) : Nat := if n = 0 then 1 else n * fact (n - 1)\n#eval fact 5",
        );
        assert_eq!(v, LangValue::Int(120));
    }

    #[test]
    fn def_fib_recursive() {
        let v = lev(
            "def fib (n : Nat) : Nat := if n < 2 then n else fib (n - 1) + fib (n - 2)\n#eval fib 10",
        );
        assert_eq!(v, LangValue::Int(55));
    }

    #[test]
    fn eval_arithmetic_precedence() {
        assert_eq!(lev("#eval 2 + 2 * 3"), LangValue::Int(8));
    }

    #[test]
    fn eval_succ_pred() {
        assert_eq!(lev("#eval Nat.succ 5"), LangValue::Int(6));
        assert_eq!(lev("#eval Nat.pred 7"), LangValue::Int(6));
        assert_eq!(lev("#eval Nat.pred 0"), LangValue::Int(0));
    }

    #[test]
    fn eval_truncated_sub() {
        assert_eq!(lev("#eval 3 - 5"), LangValue::Int(0));
        assert_eq!(lev("#eval Nat.sub 3 5"), LangValue::Int(0));
        assert_eq!(lev("#eval 10 - 4"), LangValue::Int(6));
    }

    #[test]
    fn eval_div_mod() {
        assert_eq!(lev("#eval 7 / 2"), LangValue::Int(3));
        assert_eq!(lev("#eval 7 % 2"), LangValue::Int(1));
        // Semantik Lean: div/mod dengan nol terdefinisi.
        assert_eq!(lev("#eval 5 / 0"), LangValue::Int(0));
        assert_eq!(lev("#eval 5 % 0"), LangValue::Int(5));
    }

    #[test]
    fn eval_min_max() {
        assert_eq!(lev("#eval Nat.min 3 5"), LangValue::Int(3));
        assert_eq!(lev("#eval Nat.max 3 5"), LangValue::Int(5));
        assert_eq!(lev("#eval min 3 5"), LangValue::Int(3));
    }

    #[test]
    fn eval_zero_one_constants() {
        assert_eq!(lev("#eval Nat.zero"), LangValue::Int(0));
        assert_eq!(lev("#eval Nat.one + Nat.one"), LangValue::Int(2));
    }

    #[test]
    fn eval_power() {
        assert_eq!(lev("#eval 2 ^ 10"), LangValue::Int(1024));
    }

    #[test]
    fn eval_if_then_else() {
        assert_eq!(lev("#eval if 2 < 3 then 10 else 20"), LangValue::Int(10));
        assert_eq!(lev("#eval if 1 = 2 then 1 else 0"), LangValue::Int(0));
    }

    #[test]
    fn def_two_params() {
        let v = lev("def add (a : Nat) (b : Nat) : Nat := a + b\n#eval add 2 3");
        assert_eq!(v, LangValue::Int(5));
    }

    #[test]
    fn def_nullary_constant() {
        let v = lev("def x : Nat := 5\n#eval x");
        assert_eq!(v, LangValue::Int(5));
    }

    #[test]
    fn def_used_in_eval() {
        let v = lev("def double (n : Nat) : Nat := n * 2\n#eval double 21");
        assert_eq!(v, LangValue::Int(42));
    }

    #[test]
    fn eval_last_statement_wins() {
        assert_eq!(lev("#eval 1 + 1\n#eval 2 * 2"), LangValue::Int(4));
    }

    // ---- theorem: konkret ----

    #[test]
    fn theorem_concrete_by_simp() {
        let s = thm("theorem h : 2 + 2 = 4 := by simp");
        assert_eq!(s, "theorem h: Verified");
    }

    #[test]
    fn theorem_concrete_by_rfl() {
        let s = thm("theorem h2 : 3 * 3 = 9 := rfl");
        assert_eq!(s, "theorem h2: Verified");
    }

    #[test]
    fn theorem_concrete_by_native_decide() {
        let s = thm("theorem t : 6 * 7 = 42 := by native_decide");
        assert_eq!(s, "theorem t: Verified");
    }

    #[test]
    fn theorem_concrete_false_fails() {
        let s = thm("theorem bad : 2 + 2 = 5 := by simp");
        assert!(s.starts_with("theorem bad: Failed"), "got: {s}");
    }

    #[test]
    fn example_verified() {
        let s = thm("example : 1 + 1 = 2 := by simp");
        assert_eq!(s, "example: Verified");
    }

    // ---- theorem: identitas simbolik (kernel-lite) ----

    #[test]
    fn thm_n_plus_zero() {
        assert_eq!(thm("theorem t (n : Nat) : n + 0 = n := by simp"), "theorem t: Verified");
    }

    #[test]
    fn thm_zero_plus_n() {
        assert_eq!(thm("theorem t (n : Nat) : 0 + n = n := by simp"), "theorem t: Verified");
    }

    #[test]
    fn thm_n_mul_one() {
        assert_eq!(thm("theorem t (n : Nat) : n * 1 = n := by simp"), "theorem t: Verified");
        assert_eq!(thm("theorem t (n : Nat) : 1 * n = n := by simp"), "theorem t: Verified");
    }

    #[test]
    fn thm_n_sub_zero() {
        assert_eq!(thm("theorem t (n : Nat) : n - 0 = n := by simp"), "theorem t: Verified");
    }

    #[test]
    fn thm_n_plus_n_is_2n() {
        assert_eq!(thm("theorem t (n : Nat) : n + n = 2 * n := by simp"), "theorem t: Verified");
    }

    #[test]
    fn thm_commutativity() {
        assert_eq!(
            thm("theorem t (n : Nat) (m : Nat) : n + m = m + n := by simp"),
            "theorem t: Verified"
        );
        assert_eq!(
            thm("theorem t (n : Nat) (m : Nat) : n * m = m * n := by simp"),
            "theorem t: Verified"
        );
    }

    #[test]
    fn thm_associativity_add() {
        let s = thm("theorem t (n : Nat) (m : Nat) (k : Nat) : (n + m) + k = n + (m + k) := by simp");
        assert_eq!(s, "theorem t: Verified");
    }

    #[test]
    fn thm_n_div_one() {
        assert_eq!(thm("theorem t (n : Nat) : n / 1 = n := by simp"), "theorem t: Verified");
    }

    #[test]
    fn thm_sub_one_fails_with_reason() {
        let s = thm("theorem t (n : Nat) : n - 1 = n + 1 := by simp");
        assert!(s.starts_with("theorem t: Failed"), "got: {s}");
        // Ada alasan setelah "Failed (".
        let reason = s.strip_prefix("theorem t: Failed (").expect("harus ada alasan");
        assert!(!reason.trim_end_matches(')').trim().is_empty());
    }

    #[test]
    fn thm_unsupported_identity_fails() {
        // Bukan identitas yang dikenali kernel-lite -> Failed, bukan Verified.
        let s = thm("theorem t (n : Nat) : n * n = n + n := by simp");
        assert!(s.starts_with("theorem t: Failed"), "got: {s}");
    }

    // ---- error handling ----

    #[test]
    fn err_parse_position() {
        let e = lerr_of("def f (x : Nat) : Nat := x +");
        assert!(e.message.contains("parse error"), "msg: {}", e.message);
        assert!(e.position > 0);
        assert_eq!(e.line, 1);
        let e = lerr_of("#eval 1 +\n#eval 2");
        assert_eq!(e.line, 1);
        let e = lerr_of("def x : Nat := 5\n#eval (2 + ");
        assert_eq!(e.line, 2);
        assert!(e.position > 0);
    }

    #[test]
    fn err_bool_type_not_supported() {
        let e = lerr_of("def f (x : Bool) : Nat := x");
        assert!(e.message.contains("not supported in this subset"), "msg: {}", e.message);
    }

    #[test]
    fn err_other_type_not_supported() {
        let e = lerr_of("def f (x : Nat) : String := x");
        assert!(e.message.contains("not supported in this subset"), "msg: {}", e.message);
    }

    #[test]
    fn err_unknown_identifier() {
        let e = lerr_of("#eval foo");
        assert!(e.message.contains("unknown identifier 'foo'"), "msg: {}", e.message);
        let e = lerr_of("def g (n : Nat) : Nat := n + missing\n#eval g 1");
        assert!(e.message.contains("unknown identifier 'missing'"));
    }

    #[test]
    fn negative_literal_is_int() {
        // `-1` kini literal Int via unary minus (bukan error).
        assert_eq!(lev("#eval -1"), LangValue::Int(-1));
        // negasi ganda; `3 - 5` (Nat) tetap truncated -> `-(3 - 5)` = 0.
        assert_eq!(lev("#eval -(-5)"), LangValue::Int(5));
        assert_eq!(lev("#eval - (3 - 5)"), LangValue::Int(0));
    }

    // ---- Int arithmetic ----

    #[test]
    fn int_unary_minus_and_mixed_arith() {
        assert_eq!(lev("#eval -3 + 3"), LangValue::Int(0));
        assert_eq!(lev("#eval -3 * -2"), LangValue::Int(6));
        assert_eq!(lev("#eval -2 - 3"), LangValue::Int(-5));
    }

    #[test]
    fn int_param_no_truncation() {
        let v = lev("def decr (x : Int) : Int := x - 10\n#eval decr 3");
        assert_eq!(v, LangValue::Int(-7));
        // Nat-Nat tetap truncated di 0
        assert_eq!(lev("#eval 3 - 10"), LangValue::Int(0));
    }

    #[test]
    fn int_param_coercion() {
        // Nat literal coerces ke Int param.
        let v = lev("def sq (x : Int) : Int := x * x\n#eval sq 4");
        assert_eq!(v, LangValue::Int(16));
        // Int negatif ke param Nat -> type error.
        let e = lerr_of("def f (x : Nat) : Nat := x\n#eval f (-3)");
        assert!(e.message.contains("negatif"), "msg: {}", e.message);
    }

    #[test]
    fn int_if_and_comparisons() {
        let v = lev("def clamp (x : Int) : Int := if x < 0 then 0 else x\n#eval clamp (-5)");
        assert_eq!(v, LangValue::Int(0));
        assert_eq!(lev("#eval if -3 < 0 then 1 else 2"), LangValue::Int(1));
    }

    #[test]
    fn int_theorem_concrete() {
        assert_eq!(thm("theorem t : -2 * 3 = -6 := by simp"), "theorem t: Verified");
        assert_eq!(thm("theorem t : -1 + 1 = 0 := rfl"), "theorem t: Verified");
    }

    // ---- Nat.decEq / decide / Nat.add qualified ----

    #[test]
    fn nat_dec_eq_le_lt() {
        assert_eq!(lev("#eval Nat.decEq 2 2"), LangValue::Bool(true));
        assert_eq!(lev("#eval Nat.decEq 2 3"), LangValue::Bool(false));
        assert_eq!(lev("#eval Nat.decLe 2 2"), LangValue::Bool(true));
        assert_eq!(lev("#eval Nat.decLt 2 3"), LangValue::Bool(true));
        assert_eq!(lev("#eval Nat.decLt 3 2"), LangValue::Bool(false));
    }

    #[test]
    fn decide_prop() {
        assert_eq!(lev("#eval decide (2 + 2 = 4)"), LangValue::Bool(true));
        assert_eq!(lev("#eval decide (3 < 2)"), LangValue::Bool(false));
    }

    #[test]
    fn nat_qualified_add_mul() {
        assert_eq!(lev("#eval Nat.add 2 3"), LangValue::Int(5));
        assert_eq!(lev("#eval Nat.mul 3 4"), LangValue::Int(12));
        assert_eq!(lev("#eval Nat.add 2 (Nat.mul 3 4)"), LangValue::Int(14));
    }

    #[test]
    fn rfl_symbolic_reflexivity() {
        assert_eq!(thm("theorem t (n : Nat) : n = n := rfl"), "theorem t: Verified");
        assert_eq!(
            thm("theorem t (a : Nat) (b : Nat) : a + b = a + b := rfl"),
            "theorem t: Verified"
        );
    }

    #[test]
    fn err_unsupported_proof_term() {
        let e = lerr_of("theorem t : 2 = 2 := sorry");
        assert!(e.message.contains("unsupported proof term"), "msg: {}", e.message);
    }

    #[test]
    fn err_overflow() {
        let e = lerr_of("#eval 9223372036854775807 + 1");
        assert!(e.message.contains("overflow"), "msg: {}", e.message);
    }

    // ---- eval_all multi-statement ----

    #[test]
    fn eval_all_labels_and_values() {
        let items = eval_all(
            "def double (n : Nat) : Nat := n * 2\n#eval double 21\ntheorem h : 2 + 2 = 4 := by simp",
        );
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].0, "def double");
        assert_eq!(items[0].1, LangValue::Func("double".to_string()));
        assert_eq!(items[1].0, "#eval");
        assert_eq!(items[1].1, LangValue::Int(42));
        assert_eq!(items[2].0, "theorem h");
        assert_eq!(
            items[2].1,
            LangValue::Str("theorem h: Verified".to_string())
        );
    }

    #[test]
    fn eval_all_reports_error_as_str() {
        let items = eval_all("#eval 1 +\n#eval 2");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].0, "error");
        match &items[0].1 {
            LangValue::Str(s) => assert!(s.contains("parse error"), "got: {s}"),
            v => panic!("bukan Str: {v:?}"),
        }
    }

    #[test]
    fn eval_empty_program_is_unit() {
        assert_eq!(lev(""), LangValue::Unit);
        assert_eq!(lev("-- hanya komentar\n"), LangValue::Unit);
    }
}
