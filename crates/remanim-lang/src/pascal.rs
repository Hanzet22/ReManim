//! Interpreter **Pascal** (subset Turbo Pascal) untuk ReManim.
//!
//! Subset yang didukung:
//! - Header `program Nama;` (opsional), `const`, `var` (integer/real/
//!   boolean/string), blok `begin ... end.`
//! - Statement: assignment `:=`, `if/then/else` (nested), `while/do`,
//!   `repeat/until`, `for ... to/downto ... do`, `case ... of` (label
//!   konstanta, daftar label, rentang `lo..hi`, `else` opsional),
//!   `begin/end` compound, `write`/`writeln` (multi-argumen + format
//!   `:w:d`), pemanggilan prosedur.
//! - Prosedur & fungsi (rekursi wajib jalan; return via assignment ke
//!   nama fungsi), parameter nilai dan parameter `var` (by-reference).
//! - Ekspresi: `+ - * /` (real; `div`/`mod` integer), `and or not xor
//!   shl shr` (boolean & bitwise int), perbandingan, unary minus.
//! - Builtin: `abs sqr sqrt sin cos ln exp trunc round ord chr odd succ
//!   pred upcase`. `random` sengaja tidak ada (deterministik).
//!
//! Output semua `write`/`writeln` dikumpulkan; [`eval`] mengembalikan
//! [`LangValue::Str`] bila program punya output, selain itu
//! [`LangValue::Unit`]. Semua error menyertakan nomor baris.

use crate::{LangError, LangValue};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

// ---------------------------------------------------------------------------
// Lexer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    /// Identifier (dinormalisasi ke lowercase — Pascal case-insensitive).
    Ident(String),
    Int(i64),
    Real(f64),
    Str(String),
    Sym(String),
    Kw(&'static str),
}

#[derive(Debug, Clone)]
struct Token {
    tok: Tok,
    line: usize,
    pos: usize,
}

const KEYWORDS: &[&str] = &[
    "program", "var", "const", "begin", "end", "if", "then", "else", "while", "do", "repeat",
    "until", "for", "to", "downto", "div", "mod", "and", "or", "not", "xor", "shl", "shr",
    "procedure", "function", "true", "false", "case", "of",
];

fn lex(src: &str) -> Result<Vec<Token>, LangError> {
    let b = src.as_bytes();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut out = Vec::new();

    while i < b.len() {
        let c = b[i] as char;
        // whitespace
        if c == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // comments: { } | (* *) | //
        if c == '{' {
            let start_line = line;
            i += 1;
            while i < b.len() && b[i] != b'}' {
                if b[i] == b'\n' {
                    line += 1;
                }
                i += 1;
            }
            if i >= b.len() {
                return Err(err("komentar '{' tidak ditutup", start_line, i));
            }
            i += 1;
            continue;
        }
        if c == '(' && i + 1 < b.len() && b[i + 1] == b'*' {
            let start_line = line;
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b')') {
                if b[i] == b'\n' {
                    line += 1;
                }
                i += 1;
            }
            if i + 1 >= b.len() {
                return Err(err("komentar '(*' tidak ditutup", start_line, i));
            }
            i += 2;
            continue;
        }
        if c == '/' && i + 1 < b.len() && b[i + 1] == b'/' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let start = i;
        // karakter literal #65 / #10
        if c == '#' {
            i += 1;
            let ds = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if ds == i {
                return Err(err("karakter '#' harus diikuti kode angka", line, start));
            }
            let s: String = src[ds..i].to_string();
            let code: u32 = s.parse().unwrap_or(0);
            let ch = char::from_u32(code)
                .ok_or_else(|| err(format!("kode karakter tidak valid: {code}"), line, start))?;
            out.push(Token {
                tok: Tok::Str(ch.to_string()),
                line,
                pos: start,
            });
            continue;
        }
        // string literal ' ... ' dengan escape ''
        if c == '\'' {
            i += 1;
            let mut s = String::new();
            loop {
                if i >= b.len() {
                    return Err(err("string tidak ditutup", line, start));
                }
                if b[i] == b'\n' {
                    line += 1;
                    i += 1;
                    continue;
                }
                if b[i] == b'\'' {
                    if i + 1 < b.len() && b[i + 1] == b'\'' {
                        s.push('\'');
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                // aman: hanya ASCII dalam byte-scan, non-ASCII diperlakukan per byte UTF-8
                let ch_len = utf8_len(b[i]);
                s.push_str(&src[i..i + ch_len]);
                i += ch_len;
            }
            out.push(Token {
                tok: Tok::Str(s),
                line,
                pos: start,
            });
            continue;
        }
        // angka
        if c.is_ascii_digit() {
            let mut is_real = false;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i < b.len() && b[i] == b'.' && i + 1 < b.len() && b[i + 1].is_ascii_digit() {
                is_real = true;
                i += 1;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                let mut j = i + 1;
                if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
                    j += 1;
                }
                if j < b.len() && b[j].is_ascii_digit() {
                    is_real = true;
                    i = j;
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            let text = &src[start..i];
            let tok = if is_real {
                Tok::Real(text.parse::<f64>().unwrap_or(0.0))
            } else {
                match text.parse::<i64>() {
                    Ok(v) => Tok::Int(v),
                    Err(_) => {
                        return Err(err(format!("literal integer overflow: {text}"), line, start))
                    }
                }
            };
            out.push(Token { tok, line, pos: start });
            continue;
        }
        // identifier / keyword
        if c.is_ascii_alphabetic() || c == '_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let word = src[start..i].to_ascii_lowercase();
            if KEYWORDS.contains(&word.as_str()) {
                // "keyword" aman: selalu ada di KEYWORDS
                let kw = KEYWORDS.iter().find(|k| **k == word.as_str()).copied().unwrap();
                out.push(Token {
                    tok: Tok::Kw(kw),
                    line,
                    pos: start,
                });
            } else {
                out.push(Token {
                    tok: Tok::Ident(word),
                    line,
                    pos: start,
                });
            }
            continue;
        }
        // operator & simbol
        let two = if i + 1 < b.len() {
            Some(&src[i..i + 2])
        } else {
            None
        };
        if let Some(t) = two {
            if matches!(t, ":=" | "<=" | ">=" | "<>" | "..") {
                out.push(Token {
                    tok: Tok::Sym(t.to_string()),
                    line,
                    pos: start,
                });
                i += 2;
                continue;
            }
        }
        if "+-*/=<>()[],;:.".contains(c) {
            out.push(Token {
                tok: Tok::Sym(c.to_string()),
                line,
                pos: start,
            });
            i += 1;
            continue;
        }
        return Err(err(format!("karakter tidak dikenal: '{c}'"), line, start));
    }
    Ok(out)
}

fn utf8_len(byte: u8) -> usize {
    if byte < 0x80 {
        1
    } else if byte >> 5 == 0b110 {
        2
    } else if byte >> 4 == 0b1110 {
        3
    } else {
        4
    }
}

fn err(msg: impl Into<String>, line: usize, pos: usize) -> LangError {
    LangError {
        message: msg.into(),
        position: pos,
        line,
    }
}

// ---------------------------------------------------------------------------
// AST
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
enum Type {
    Integer,
    Real,
    Boolean,
    Str,
}

impl Type {
    fn name(self) -> &'static str {
        match self {
            Type::Integer => "integer",
            Type::Real => "real",
            Type::Boolean => "boolean",
            Type::Str => "string",
        }
    }
    fn default(self) -> PValue {
        match self {
            Type::Integer => PValue::Int(0),
            Type::Real => PValue::Real(0.0),
            Type::Boolean => PValue::Bool(false),
            Type::Str => PValue::Str(String::new()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum BinOp {
    Add,
    Sub,
    Mul,
    RealDiv,
    IntDiv,
    Mod,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl BinOp {
    fn name(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::RealDiv => "/",
            BinOp::IntDiv => "div",
            BinOp::Mod => "mod",
            BinOp::And => "and",
            BinOp::Or => "or",
            BinOp::Xor => "xor",
            BinOp::Shl => "shl",
            BinOp::Shr => "shr",
            BinOp::Eq => "=",
            BinOp::Ne => "<>",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum UnOp {
    Neg,
    Not,
}

#[derive(Debug, Clone)]
enum Expr {
    IntLit(i64, usize),
    RealLit(f64, usize),
    BoolLit(bool, usize),
    StrLit(String, usize),
    Var(String, usize),
    Call(String, Vec<Expr>, usize),
    Bin(BinOp, Box<Expr>, Box<Expr>, usize),
    Un(UnOp, Box<Expr>, usize),
}

impl Expr {
    fn line(&self) -> usize {
        match self {
            Expr::IntLit(_, l)
            | Expr::RealLit(_, l)
            | Expr::BoolLit(_, l)
            | Expr::StrLit(_, l)
            | Expr::Var(_, l)
            | Expr::Call(_, _, l)
            | Expr::Bin(_, _, _, l)
            | Expr::Un(_, _, l) => *l,
        }
    }
}

#[derive(Debug, Clone)]
struct WriteArg {
    expr: Expr,
    width: Option<Expr>,
    prec: Option<Expr>,
}

/// Label `case`: konstanta tunggal atau rentang `lo..hi`.
#[derive(Debug, Clone)]
enum CaseLabel {
    Val(Expr),
    Range(Expr, Expr),
}

#[derive(Debug, Clone)]
enum Stmt {
    Assign {
        line: usize,
        name: String,
        expr: Expr,
    },
    If {
        line: usize,
        cond: Expr,
        then_branch: Box<Stmt>,
        else_branch: Option<Box<Stmt>>,
    },
    While {
        line: usize,
        cond: Expr,
        body: Box<Stmt>,
    },
    Repeat {
        line: usize,
        body: Vec<Stmt>,
        cond: Expr,
    },
    For {
        line: usize,
        var: String,
        from: Expr,
        to: Expr,
        down: bool,
        body: Box<Stmt>,
    },
    Compound(Vec<Stmt>),
    /// `case E of L1: stmt; L2, L3: stmt; else stmts end`
    Case {
        line: usize,
        subject: Expr,
        arms: Vec<(Vec<CaseLabel>, Stmt)>,
        else_branch: Option<Vec<Stmt>>,
    },
    Call {
        line: usize,
        name: String,
        args: Vec<Expr>,
    },
    Write {
        newline: bool,
        args: Vec<WriteArg>,
    },
}

#[derive(Debug, Clone)]
struct Param {
    name: String,
    ty: Type,
    by_ref: bool,
}

#[derive(Debug, Clone)]
struct LocalDecl {
    name: String,
    ty: Type,
    init: Option<PValue>,
    readonly: bool,
}

#[derive(Debug, Clone)]
struct Routine {
    name: String,
    params: Vec<Param>,
    ret: Option<Type>,
    locals: Vec<LocalDecl>,
    body: Vec<Stmt>,
    line: usize,
}

struct Program {
    routines: Vec<Routine>,
    globals: Vec<LocalDecl>,
    main: Vec<Stmt>,
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

struct Parser {
    toks: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.toks.get(self.pos)
    }
    fn line(&self) -> usize {
        self.peek().map(|t| t.line).unwrap_or(0)
    }
    fn pos(&self) -> usize {
        self.peek().map(|t| t.pos).unwrap_or(0)
    }
    fn next(&mut self) -> Option<Token> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }
    fn err(&self, msg: impl Into<String>) -> LangError {
        err(msg, self.line(), self.pos())
    }
    fn eat_sym(&mut self, s: &str) -> bool {
        if let Some(t) = self.peek() {
            if t.tok == Tok::Sym(s.to_string()) {
                self.pos += 1;
                return true;
            }
        }
        false
    }
    fn eat_kw(&mut self, s: &'static str) -> bool {
        if let Some(t) = self.peek() {
            if t.tok == Tok::Kw(s) {
                self.pos += 1;
                return true;
            }
        }
        false
    }
    fn expect_sym(&mut self, s: &str, ctx: &str) -> Result<(), LangError> {
        if self.eat_sym(s) {
            Ok(())
        } else {
            Err(self.err(format!("expected '{s}' {ctx}")))
        }
    }
    fn expect_ident(&mut self, ctx: &str) -> Result<String, LangError> {
        match self.peek() {
            Some(Token {
                tok: Tok::Ident(name),
                ..
            }) => {
                let n = name.clone();
                self.pos += 1;
                Ok(n)
            }
            _ => Err(self.err(format!("expected identifier {ctx}"))),
        }
    }

    // ---- program ----
    fn parse_program(&mut self) -> Result<Program, LangError> {
        // header opsional: program Nama [(input, output)];
        if self.eat_kw("program") {
            self.expect_ident("setelah 'program'")?;
            if self.eat_sym("(") {
                loop {
                    self.expect_ident("dalam daftar file")?;
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                self.expect_sym(")", "setelah daftar file")?;
            }
            self.expect_sym(";", "setelah header program")?;
        }

        let mut globals = Vec::new();
        let mut routines = Vec::new();
        loop {
            if self.eat_kw("const") {
                self.parse_const_block(&mut globals, true)?;
            } else if self.eat_kw("var") {
                self.parse_var_block(&mut globals)?;
            } else if self.eat_kw("procedure") || self.eat_kw("function") {
                let is_func = self.toks[self.pos - 1].tok == Tok::Kw("function");
                routines.push(self.parse_routine(is_func)?);
            } else {
                break;
            }
        }
        let main = self.parse_compound()?;
        self.expect_sym(".", "setelah 'end' blok utama")?;
        if let Some(t) = self.peek() {
            return Err(err(
                format!("token tidak terduga setelah 'end.': {:?}", t.tok),
                t.line,
                t.pos,
            ));
        }
        Ok(Program {
            routines,
            globals,
            main,
        })
    }

    fn parse_const_block(
        &mut self,
        out: &mut Vec<LocalDecl>,
        _top: bool,
    ) -> Result<(), LangError> {
        // minimal satu entri
        loop {
            let line = self.line();
            let name = self.expect_ident("setelah 'const'")?;
            self.expect_sym("=", "setelah nama konstanta")?;
            let value = self.parse_const_value()?;
            out.push(LocalDecl {
                name,
                ty: value.ty(),
                init: Some(value),
                readonly: true,
            });
            let _ = line;
            if !self.eat_sym(";") {
                break;
            }
            // konstanta berakhir bila token berikut bukan identifier
            match self.peek() {
                Some(Token {
                    tok: Tok::Ident(_), ..
                }) => continue,
                _ => break,
            }
        }
        Ok(())
    }

    fn parse_const_value(&mut self) -> Result<PValue, LangError> {
        let mut neg = false;
        while let Some(t) = self.peek() {
            if t.tok == Tok::Sym("-".to_string()) {
                neg = !neg;
                self.pos += 1;
            } else {
                break;
            }
        }
        let t = match self.next() {
            Some(t) => t,
            None => return Err(self.err("expected konstanta")),
        };
        let v = match t.tok {
            Tok::Int(i) => PValue::Int(if neg { -i } else { i }),
            Tok::Real(r) => PValue::Real(if neg { -r } else { r }),
            Tok::Str(s) => {
                if neg {
                    return Err(self.err("konstanta string tidak bisa negatif"));
                }
                PValue::Str(s)
            }
            Tok::Kw("true") => PValue::Bool(true),
            Tok::Kw("false") => PValue::Bool(false),
            _ => {
                return Err(err(
                    "konstanta harus literal angka/string/boolean",
                    t.line,
                    t.pos,
                ))
            }
        };
        Ok(v)
    }

    fn parse_var_block(&mut self, out: &mut Vec<LocalDecl>) -> Result<(), LangError> {
        loop {
            let mut names = vec![self.expect_ident("setelah 'var'")?];
            while self.eat_sym(",") {
                names.push(self.expect_ident("dalam daftar variabel")?);
            }
            self.expect_sym(":", "setelah nama variabel")?;
            let ty = self.parse_type()?;
            self.expect_sym(";", "setelah deklarasi variabel")?;
            for n in names {
                out.push(LocalDecl {
                    name: n,
                    ty,
                    init: None,
                    readonly: false,
                });
            }
            // blok var berakhir bila token berikut bukan identifier
            match self.peek() {
                Some(Token {
                    tok: Tok::Ident(_), ..
                }) => continue,
                _ => break,
            }
        }
        Ok(())
    }

    fn parse_type(&mut self) -> Result<Type, LangError> {
        let t = match self.next() {
            Some(t) => t,
            None => return Err(self.err("expected tipe")),
        };
        match t.tok {
            Tok::Ident(w) if w == "integer" || w == "int" || w == "longint" => Ok(Type::Integer),
            Tok::Ident(w) if w == "real" || w == "double" || w == "single" => Ok(Type::Real),
            Tok::Ident(w) if w == "boolean" || w == "bool" => Ok(Type::Boolean),
            Tok::Ident(w) if w == "string" || w == "char" || w == "ansistring" => Ok(Type::Str),
            _ => Err(err(
                format!("tipe tidak dikenal (pakai integer/real/boolean/string)"),
                t.line,
                t.pos,
            )),
        }
    }

    fn parse_routine(&mut self, is_func: bool) -> Result<Routine, LangError> {
        let line = self.line();
        let name = self.expect_ident(if is_func {
            "setelah 'function'"
        } else {
            "setelah 'procedure'"
        })?;
        let mut params = Vec::new();
        if self.eat_sym("(") {
            if self.eat_sym(")") {
                // tanpa parameter
            } else {
                loop {
                    let by_ref = self.eat_kw("var");
                    let mut names = vec![self.expect_ident("dalam daftar parameter")?];
                    while self.eat_sym(",") {
                        names.push(self.expect_ident("dalam daftar parameter")?);
                    }
                    self.expect_sym(":", "setelah nama parameter")?;
                    let ty = self.parse_type()?;
                    for n in names {
                        params.push(Param {
                            name: n,
                            ty,
                            by_ref,
                        });
                    }
                    if self.eat_sym(";") {
                        continue;
                    }
                    self.expect_sym(")", "setelah daftar parameter")?;
                    break;
                }
            }
        }
        let ret = if is_func {
            self.expect_sym(":", "setelah nama fungsi")?;
            Some(self.parse_type()?)
        }
        else {
            None
        };
        self.expect_sym(";", "setelah header routine")?;

        let mut locals = Vec::new();
        loop {
            if self.eat_kw("const") {
                self.parse_const_block(&mut locals, false)?;
            } else if self.eat_kw("var") {
                self.parse_var_block(&mut locals)?;
            } else {
                break;
            }
        }
        let body = self.parse_compound()?;
        self.expect_sym(";", "setelah 'end' routine")?;
        Ok(Routine {
            name,
            params,
            ret,
            locals,
            body,
            line,
        })
    }

    fn parse_compound(&mut self) -> Result<Vec<Stmt>, LangError> {
        self.expect_kw_tok("begin", "expected 'begin'")?;
        let stmts = self.parse_stmt_list(&["end"])?;
        self.expect_kw_tok("end", "expected 'end'")?;
        Ok(stmts)
    }

    fn expect_kw_tok(&mut self, kw: &'static str, msg: &str) -> Result<(), LangError> {
        if self.eat_kw(kw) {
            Ok(())
        } else {
            Err(self.err(msg))
        }
    }

    /// Statement list sampai terminator keyword (`end` / `until`).
    fn parse_stmt_list(&mut self, terminators: &[&'static str]) -> Result<Vec<Stmt>, LangError> {
        let mut out = Vec::new();
        loop {
            // terminator / ';' sebelum terminator -> statement kosong
            match self.peek() {
                Some(Token { tok: Tok::Kw(k), .. }) if terminators.contains(k) => break,
                Some(Token {
                    tok: Tok::Sym(s), ..
                }) if s == "." => break,
                Some(Token {
                    tok: Tok::Sym(s), ..
                }) if s == ";" => {
                    self.pos += 1; // statement kosong
                    continue;
                }
                None => return Err(self.err(format!("expected '{}'", terminators[0]))),
                _ => {}
            }
            out.push(self.parse_stmt()?);
            match self.peek() {
                Some(Token {
                    tok: Tok::Sym(s), ..
                }) if s == ";" => {
                    self.pos += 1;
                }
                Some(Token { tok: Tok::Kw(k), .. }) if terminators.contains(k) => break,
                Some(Token {
                    tok: Tok::Sym(s), ..
                }) if s == "." => break,
                Some(Token {
                    tok: Tok::Sym(s), ..
                }) if s == ":" || s == ")" => {
                    return Err(self.err(format!("unexpected '{s}' (missing ';'?)")));
                }
                None => return Err(self.err(format!("expected '{}'", terminators[0]))),
                Some(t) => {
                    return Err(err(
                        format!("expected ';' atau '{}' sebelum token ini", terminators[0]),
                        t.line,
                        t.pos,
                    ))
                }
            }
        }
        Ok(out)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, LangError> {
        let line = self.line();
        match self.peek() {
            Some(Token { tok: Tok::Kw(k), .. }) => match *k {
                "begin" => Ok(Stmt::Compound(self.parse_compound()?)),
                "if" => {
                    self.pos += 1;
                    let cond = self.parse_expr()?;
                    self.expect_kw_tok("then", "expected 'then' setelah kondisi if")?;
                    let then_branch = Box::new(self.parse_stmt()?);
                    let else_branch = if self.eat_kw("else") {
                        Some(Box::new(self.parse_stmt()?))
                    } else {
                        None
                    };
                    Ok(Stmt::If {
                        line,
                        cond,
                        then_branch,
                        else_branch,
                    })
                }
                "while" => {
                    self.pos += 1;
                    let cond = self.parse_expr()?;
                    self.expect_kw_tok("do", "expected 'do' setelah kondisi while")?;
                    let body = Box::new(self.parse_stmt()?);
                    Ok(Stmt::While {
                        line,
                        cond,
                        body,
                    })
                }
                "repeat" => {
                    self.pos += 1;
                    let body = self.parse_stmt_list(&["until"])?;
                    self.expect_kw_tok("until", "expected 'until'")?;
                    let cond = self.parse_expr()?;
                    Ok(Stmt::Repeat { line, body, cond })
                }
                "case" => {
                    self.pos += 1;
                    let subject = self.parse_expr()?;
                    self.expect_kw_tok("of", "expected 'of' setelah ekspresi case")?;
                    let mut arms = Vec::new();
                    let mut else_branch = None;
                    loop {
                        match self.peek() {
                            Some(Token { tok: Tok::Kw(k), .. }) if *k == "end" || *k == "else" => {
                                break;
                            }
                            None => return Err(self.err("expected 'end' menutup 'case'")),
                            _ => {}
                        }
                        // daftar label: `1`, `2, 3`, atau `4..6`
                        let mut labels = Vec::new();
                        loop {
                            let lo = self.parse_expr()?;
                            if self.eat_sym("..") {
                                let hi = self.parse_expr()?;
                                labels.push(CaseLabel::Range(lo, hi));
                            } else {
                                labels.push(CaseLabel::Val(lo));
                            }
                            if !self.eat_sym(",") {
                                break;
                            }
                        }
                        self.expect_sym(":", "setelah label case")?;
                        let body = self.parse_stmt()?;
                        arms.push((labels, body));
                        self.eat_sym(";");
                    }
                    if self.eat_kw("else") {
                        else_branch = Some(self.parse_stmt_list(&["end"])?);
                    }
                    self.expect_kw_tok("end", "expected 'end' menutup 'case'")?;
                    Ok(Stmt::Case {
                        line,
                        subject,
                        arms,
                        else_branch,
                    })
                }
                "for" => {
                    self.pos += 1;
                    let var = self.expect_ident("setelah 'for'")?;
                    self.expect_sym(":=", "setelah variabel for")?;
                    let from = self.parse_expr()?;
                    let down = if self.eat_kw("to") {
                        false
                    } else if self.eat_kw("downto") {
                        true
                    } else {
                        return Err(self.err("expected 'to' atau 'downto'"));
                    };
                    let to = self.parse_expr()?;
                    self.expect_kw_tok("do", "expected 'do' setelah batas for")?;
                    let body = Box::new(self.parse_stmt()?);
                    Ok(Stmt::For {
                        line,
                        var,
                        from,
                        to,
                        down,
                        body,
                    })
                }
                k => Err(err(
                    format!("keyword '{k}' tidak bisa memulai statement"),
                    line,
                    self.pos(),
                )),
            },
            Some(Token {
                tok: Tok::Ident(name),
                ..
            }) => {
                let name = name.clone();
                if name == "write" || name == "writeln" {
                    self.pos += 1;
                    let newline = name == "writeln";
                    let mut args = Vec::new();
                    if self.eat_sym("(") {
                        loop {
                            let expr = self.parse_expr()?;
                            let mut width = None;
                            let mut prec = None;
                            if self.eat_sym(":") {
                                width = Some(self.parse_expr()?);
                                if self.eat_sym(":") {
                                    prec = Some(self.parse_expr()?);
                                }
                            }
                            args.push(WriteArg { expr, width, prec });
                            if self.eat_sym(",") {
                                continue;
                            }
                            self.expect_sym(")", "setelah argumen write")?;
                            break;
                        }
                    }
                    Ok(Stmt::Write {
                        newline,
                        args,
                    })
                } else {
                    self.pos += 1;
                    if self.eat_sym(":=") {
                        let expr = self.parse_expr()?;
                        Ok(Stmt::Assign { line, name, expr })
                    } else {
                        let args = if self.eat_sym("(") {
                            let a = self.parse_arglist()?;
                            a
                        } else {
                            Vec::new()
                        };
                        Ok(Stmt::Call { line, name, args })
                    }
                }
            }
            _ => Err(self.err("statement tidak valid")),
        }
    }

    fn parse_arglist(&mut self) -> Result<Vec<Expr>, LangError> {
        let mut out = Vec::new();
        if self.eat_sym(")") {
            return Ok(out);
        }
        loop {
            out.push(self.parse_expr()?);
            if self.eat_sym(",") {
                continue;
            }
            self.expect_sym(")", "setelah argumen")?;
            break;
        }
        Ok(out)
    }

    // ---- ekspresi ----
    fn parse_expr(&mut self) -> Result<Expr, LangError> {
        let mut lhs = self.parse_simple()?;
        loop {
            let op = match self.peek() {
                Some(Token {
                    tok: Tok::Sym(s), ..
                }) => match s.as_str() {
                    "=" => BinOp::Eq,
                    "<>" => BinOp::Ne,
                    "<" => BinOp::Lt,
                    "<=" => BinOp::Le,
                    ">" => BinOp::Gt,
                    ">=" => BinOp::Ge,
                    _ => break,
                },
                _ => break,
            };
            let line = self.line();
            self.pos += 1;
            let rhs = self.parse_simple()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs), line);
        }
        Ok(lhs)
    }

    fn parse_simple(&mut self) -> Result<Expr, LangError> {
        // unary +/- di awal simple-expression (gaya Pascal)
        let mut sign = 0i8; // 1 = +, -1 = -, 0 = none
        let line0 = self.line();
        loop {
            match self.peek() {
                Some(Token {
                    tok: Tok::Sym(s), ..
                }) if s == "+" => {
                    if sign == 0 {
                        sign = 1;
                    }
                    self.pos += 1;
                }
                Some(Token {
                    tok: Tok::Sym(s), ..
                }) if s == "-" => {
                    sign = -sign;
                    if sign == 0 {
                        sign = -1;
                    }
                    self.pos += 1;
                }
                _ => break,
            }
        }
        let mut lhs = self.parse_term()?;
        if sign < 0 {
            lhs = Expr::Un(UnOp::Neg, Box::new(lhs), line0);
        }
        loop {
            let op = match self.peek() {
                Some(Token {
                    tok: Tok::Sym(s), ..
                }) => match s.as_str() {
                    "+" => BinOp::Add,
                    "-" => BinOp::Sub,
                    _ => break,
                },
                Some(Token { tok: Tok::Kw(k), .. }) => match *k {
                    "or" => BinOp::Or,
                    "xor" => BinOp::Xor,
                    _ => break,
                },
                _ => break,
            };
            let line = self.line();
            self.pos += 1;
            let rhs = self.parse_term()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs), line);
        }
        Ok(lhs)
    }

    fn parse_term(&mut self) -> Result<Expr, LangError> {
        let mut lhs = self.parse_factor()?;
        loop {
            let op = match self.peek() {
                Some(Token {
                    tok: Tok::Sym(s), ..
                }) => match s.as_str() {
                    "*" => BinOp::Mul,
                    "/" => BinOp::RealDiv,
                    _ => break,
                },
                Some(Token { tok: Tok::Kw(k), .. }) => match *k {
                    "div" => BinOp::IntDiv,
                    "mod" => BinOp::Mod,
                    "and" => BinOp::And,
                    "shl" => BinOp::Shl,
                    "shr" => BinOp::Shr,
                    _ => break,
                },
                _ => break,
            };
            let line = self.line();
            self.pos += 1;
            let rhs = self.parse_factor()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs), line);
        }
        Ok(lhs)
    }

    fn parse_factor(&mut self) -> Result<Expr, LangError> {
        let t = match self.next() {
            Some(t) => t,
            None => return Err(self.err("expected ekspresi")),
        };
        match t.tok {
            Tok::Int(i) => Ok(Expr::IntLit(i, t.line)),
            Tok::Real(r) => Ok(Expr::RealLit(r, t.line)),
            Tok::Str(s) => Ok(Expr::StrLit(s, t.line)),
            Tok::Kw("true") => Ok(Expr::BoolLit(true, t.line)),
            Tok::Kw("false") => Ok(Expr::BoolLit(false, t.line)),
            Tok::Kw("not") => {
                let inner = self.parse_factor()?;
                Ok(Expr::Un(UnOp::Not, Box::new(inner), t.line))
            }
            Tok::Sym(s) if s == "(" => {
                let e = self.parse_expr()?;
                self.expect_sym(")", "setelah ekspresi")?;
                Ok(e)
            }
            Tok::Ident(name) => {
                if self.eat_sym("(") {
                    let args = self.parse_arglist()?;
                    Ok(Expr::Call(name, args, t.line))
                } else {
                    Ok(Expr::Var(name, t.line))
                }
            }
            other => Err(err(
                format!("ekspresi tidak valid (token {other:?})"),
                t.line,
                t.pos,
            )),
        }
    }
}

// ---------------------------------------------------------------------------
// Runtime
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum PValue {
    Int(i64),
    Real(f64),
    Bool(bool),
    Str(String),
}

impl PValue {
    fn ty(&self) -> Type {
        match self {
            PValue::Int(_) => Type::Integer,
            PValue::Real(_) => Type::Real,
            PValue::Bool(_) => Type::Boolean,
            PValue::Str(_) => Type::Str,
        }
    }
    fn as_f64(&self) -> Option<f64> {
        match self {
            PValue::Int(i) => Some(*i as f64),
            PValue::Real(r) => Some(*r),
            _ => None,
        }
    }
    fn plain(&self) -> String {
        match self {
            PValue::Int(i) => i.to_string(),
            PValue::Real(r) => format!("{r}"),
            PValue::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
            PValue::Str(s) => s.clone(),
        }
    }
}

struct Frame {
    vars: HashMap<String, PValue>,
    types: HashMap<String, Type>,
    ro: HashSet<String>,
    refs: HashMap<String, (usize, String)>,
    ret: Option<PValue>,
    func_name: Option<String>,
    func_ty: Option<Type>,
}

impl Frame {
    fn new() -> Self {
        Frame {
            vars: HashMap::new(),
            types: HashMap::new(),
            ro: HashSet::new(),
            refs: HashMap::new(),
            ret: None,
            func_name: None,
            func_ty: None,
        }
    }
}

/// Batas kedalaman rekursi (frame) untuk guard stack overflow.
const MAX_FRAMES: usize = 10_000;

struct Interp {
    routines: HashMap<String, Rc<Routine>>,
    frames: Vec<Frame>,
    out: String,
}

impl Interp {
    fn err(&self, msg: impl Into<String>, line: usize, pos: usize) -> LangError {
        err(msg, line, pos)
    }

    fn push_global(&mut self, decls: &[LocalDecl]) -> Result<(), LangError> {
        let mut f = Frame::new();
        for d in decls {
            if f.vars.contains_key(&d.name) {
                return Err(err(
                    format!("deklarasi ganda: '{}'", d.name),
                    0,
                    0,
                ));
            }
            let v = d.init.clone().unwrap_or_else(|| d.ty.default());
            f.vars.insert(d.name.clone(), v);
            f.types.insert(d.name.clone(), d.ty);
            if d.readonly {
                f.ro.insert(d.name.clone());
            }
        }
        self.frames.push(f);
        Ok(())
    }

    /// Baca variabel (current frame -> global). Mengikuti param `var` ref.
    fn read_var(&self, name: &str, line: usize, pos: usize) -> Result<PValue, LangError> {
        let top = self.frames.len() - 1;
        // read ke nama fungsi = nilai return saat ini (default bila belum)
        if self.frames[top].func_name.as_deref() == Some(name) {
            return Ok(self.frames[top]
                .ret
                .clone()
                .unwrap_or_else(|| {
                    self.frames[top]
                        .func_ty
                        .map(|t| t.default())
                        .unwrap_or(PValue::Int(0))
                }));
        }
        if let Some((idx, nm)) = self.frames[top].refs.get(name).cloned() {
            return self
                .frames
                .get(idx)
                .and_then(|f| f.vars.get(nm.as_str()))
                .cloned()
                .ok_or_else(|| self.err("referensi var tidak valid", line, pos));
        }
        if let Some(v) = self.frames[top].vars.get(name) {
            return Ok(v.clone());
        }
        if let Some(v) = self.frames[0].vars.get(name) {
            return Ok(v.clone());
        }
        Err(self.err(format!("variabel tidak dideklarasikan: '{name}'"), line, pos))
    }

    /// Tipe deklarasi sebuah variabel (untuk for-loop check).
    fn var_type(&self, name: &str) -> Option<Type> {
        let top = self.frames.len() - 1;
        if let Some((idx, nm)) = self.frames[top].refs.get(name).cloned() {
            return self.frames.get(idx)?.types.get(nm.as_str()).copied();
        }
        if let Some(t) = self.frames[top].types.get(name) {
            return Some(*t);
        }
        self.frames[0].types.get(name).copied()
    }

    fn is_readonly(&self, name: &str) -> bool {
        let top = self.frames.len() - 1;
        if let Some((idx, nm)) = self.frames[top].refs.get(name) {
            return self.frames[*idx].ro.contains(nm);
        }
        self.frames[top].ro.contains(name) || self.frames[0].ro.contains(name)
    }

    /// Assign ke variabel / nama fungsi (return slot) / ref `var`.
    fn set_var(
        &mut self,
        name: &str,
        value: PValue,
        line: usize,
        pos: usize,
    ) -> Result<(), LangError> {
        let top = self.frames.len() - 1;
        // assignment ke nama fungsi -> return slot
        if self.frames[top].func_name.as_deref() == Some(name) {
            let ty = self.frames[top].func_ty.unwrap_or(Type::Integer);
            let v = self.coerce(value, ty).map_err(|m| self.err(m, line, pos))?;
            self.frames[top].ret = Some(v);
            return Ok(());
        }
        if self.is_readonly(name) {
            return Err(self.err(
                format!("tidak bisa meng-assign konstanta '{name}'"),
                line,
                pos,
            ));
        }
        if let Some((idx, nm)) = self.frames[top].refs.get(name).cloned() {
            let ty = self.frames[idx].types.get(nm.as_str()).copied();
            let v = match ty {
                Some(t) => self.coerce(value, t).map_err(|m| self.err(m, line, pos))?,
                None => value,
            };
            self.frames[idx].vars.insert(nm, v);
            return Ok(());
        }
        // current frame
        if let Some(t) = self.frames[top].types.get(name).copied() {
            let v = self.coerce(value, t).map_err(|m| self.err(m, line, pos))?;
            self.frames[top].vars.insert(name.to_string(), v);
            return Ok(());
        }
        // global
        if let Some(t) = self.frames[0].types.get(name).copied() {
            let v = self.coerce(value, t).map_err(|m| self.err(m, line, pos))?;
            self.frames[0].vars.insert(name.to_string(), v);
            return Ok(());
        }
        Err(self.err(format!("variabel tidak dideklarasikan: '{name}'"), line, pos))
    }

    fn coerce(&self, v: PValue, ty: Type) -> Result<PValue, String> {
        let mismatch = |got: &PValue| {
            format!(
                "tipe tidak cocok (type mismatch): {} vs {}",
                got.ty().name(),
                ty.name()
            )
        };
        match (v, ty) {
            (v, t) if v.ty() == t => Ok(v),
            (PValue::Int(i), Type::Real) => Ok(PValue::Real(i as f64)),
            (v, _) => Err(mismatch(&v)),
        }
    }

    fn exec_block(&mut self, stmts: &[Stmt]) -> Result<(), LangError> {
        for s in stmts {
            self.exec_stmt(s)?;
        }
        Ok(())
    }

    fn truthy(&self, v: PValue, ctx: &str, line: usize, pos: usize) -> Result<bool, LangError> {
        match v {
            PValue::Bool(b) => Ok(b),
            other => Err(self.err(
                format!("kondisi {ctx} harus boolean, dapat {}", other.ty().name()),
                line,
                pos,
            )),
        }
    }

    fn exec_stmt(&mut self, s: &Stmt) -> Result<(), LangError> {
        match s {
            Stmt::Compound(stmts) => self.exec_block(stmts),
            Stmt::Assign { line, name, expr } => {
                let v = self.eval_expr(expr)?;
                let pos = expr.line();
                self.set_var(name, v, *line, pos)
            }
            Stmt::If {
                line,
                cond,
                then_branch,
                else_branch,
            } => {
                let pos = cond.line();
                let c = self.eval_expr(cond)?;
                if self.truthy(c, "if", *line, pos)? {
                    self.exec_stmt(then_branch)
                } else if let Some(e) = else_branch {
                    self.exec_stmt(e)
                } else {
                    Ok(())
                }
            }
            Stmt::While {
                line,
                cond,
                body,
            } => {
                let pos = cond.line();
                loop {
                    let c = self.eval_expr(cond)?;
                    if !self.truthy(c, "while", *line, pos)? {
                        break;
                    }
                    self.exec_stmt(body)?;
                }
                Ok(())
            }
            Stmt::Repeat { line, body, cond } => {
                let pos = cond.line();
                loop {
                    self.exec_block(body)?;
                    let c = self.eval_expr(cond)?;
                    if self.truthy(c, "until", *line, pos)? {
                        break;
                    }
                }
                Ok(())
            }
            Stmt::Case {
                line,
                subject,
                arms,
                else_branch,
            } => {
                let pos = subject.line();
                let v = self.eval_expr(subject)?;
                let mut matched = false;
                'arms: for (labels, body) in arms {
                    for label in labels {
                        let hit = match label {
                            CaseLabel::Val(e) => {
                                let lv = self.eval_expr(e)?;
                                binop(BinOp::Eq, v.clone(), lv, *line)
                                    .map_err(|m| self.err(m, *line, pos))?
                            }
                            CaseLabel::Range(lo, hi) => {
                                let a = self.eval_expr(lo)?;
                                let b = self.eval_expr(hi)?;
                                let ok = case_in_range(&v, &a, &b)
                                    .map_err(|m| self.err(m, *line, pos))?;
                                PValue::Bool(ok)
                            }
                        };
                        match hit {
                            PValue::Bool(true) => {
                                self.exec_stmt(body)?;
                                matched = true;
                                break 'arms;
                            }
                            PValue::Bool(false) => continue,
                            other => {
                                return Err(self.err(
                                    format!(
                                        "label case harus boolean perbandingan, dapat {}",
                                        other.ty().name()
                                    ),
                                    *line,
                                    pos,
                                ))
                            }
                        }
                    }
                }
                if !matched {
                    if let Some(stmts) = else_branch {
                        self.exec_block(stmts)?;
                    }
                }
                Ok(())
            }
            Stmt::For {
                line,
                var,
                from,
                to,
                down,
                body,
            } => {
                let pos = from.line();
                let a = self.eval_expr(from)?;
                let b = self.eval_expr(to)?;
                let (a, b) = match (a, b) {
                    (PValue::Int(a), PValue::Int(b)) => (a, b),
                    (x, _) => {
                        return Err(self.err(
                            format!("batas for harus integer, dapat {}", x.ty().name()),
                            *line,
                            pos,
                        ))
                    }
                };
                if self.var_type(var) != Some(Type::Integer) {
                    return Err(self.err(
                        format!("variabel for '{var}' harus dideklarasikan integer"),
                        *line,
                        pos,
                    ));
                }
                let mut i = a;
                loop {
                    let cont = if *down { i >= b } else { i <= b };
                    if !cont {
                        break;
                    }
                    self.set_var(var, PValue::Int(i), *line, pos)?;
                    self.exec_stmt(body)?;
                    // overflow-safe increment
                    let next = if *down {
                        i.checked_sub(1)
                    } else {
                        i.checked_add(1)
                    };
                    match next {
                        Some(n) => i = n,
                        None => break,
                    }
                }
                Ok(())
            }
            Stmt::Call { line, name, args } => self.call_stmt(name, args, *line),
            Stmt::Write {
                newline,
                args,
                ..
            } => {
                for a in args {
                    let v = self.eval_expr(&a.expr)?;
                    let w = match &a.width {
                        Some(e) => match self.eval_expr(e)? {
                            PValue::Int(i) if i >= 0 => Some(i as usize),
                            PValue::Int(_) => None,
                            other => {
                                return Err(self.err(
                                    format!("lebar format harus integer, dapat {}", other.ty().name()),
                                    0,
                                    0,
                                ))
                            }
                        },
                        None => None,
                    };
                    let p = match &a.prec {
                        Some(e) => match self.eval_expr(e)? {
                            PValue::Int(i) if i >= 0 => Some(i as usize),
                            _ => None,
                        },
                        None => None,
                    };
                    self.out.push_str(&format_write(&v, w, p));
                }
                if *newline {
                    self.out.push('\n');
                }
                Ok(())
            }
        }
    }

    fn eval_args(&mut self, args: &[Expr]) -> Result<Vec<PValue>, LangError> {
        args.iter().map(|a| self.eval_expr(a)).collect()
    }

    fn eval_expr(&mut self, e: &Expr) -> Result<PValue, LangError> {
        match e {
            Expr::IntLit(i, _) => Ok(PValue::Int(*i)),
            Expr::RealLit(r, _) => Ok(PValue::Real(*r)),
            Expr::BoolLit(b, _) => Ok(PValue::Bool(*b)),
            Expr::StrLit(s, _) => Ok(PValue::Str(s.clone())),
            Expr::Var(name, line) => self.read_var(name, *line, 0),
            Expr::Call(name, args, line) => {
                let vals = self.eval_args(args)?;
                if let Some(r) = self.routines.get(name).cloned() {
                    return self.call_routine(&r, vals, *line);
                }
                if let Some(res) = call_builtin(name, vals, *line)? {
                    return Ok(res);
                }
                Err(self.err(format!("fungsi tidak dikenal: '{name}'"), *line, 0))
            }
            Expr::Bin(op, l, r, line) => {
                let a = self.eval_expr(l)?;
                let b = self.eval_expr(r)?;
                binop(*op, a, b, *line)
                    .map_err(|m| self.err(m, *line, l.line()))
            }
            Expr::Un(op, inner, line) => {
                let v = self.eval_expr(inner)?;
                unop(*op, v, *line).map_err(|m| self.err(m, *line, inner.line()))
            }
        }
    }

    fn call_routine(
        &mut self,
        r: &Routine,
        vals: Vec<PValue>,
        line: usize,
    ) -> Result<PValue, LangError> {
        if self.frames.len() >= MAX_FRAMES {
            return Err(self.err(
                format!(
                    "stack overflow: kedalaman rekursi melebihi {} frame (fungsi '{}')",
                    MAX_FRAMES, r.name
                ),
                line,
                0,
            ));
        }
        if vals.len() != r.params.len() {
            return Err(self.err(
                format!(
                    "'{}' butuh {} argumen, dapat {}",
                    r.name,
                    r.params.len(),
                    vals.len()
                ),
                line,
                0,
            ));
        }
        if r.ret.is_none() {
            return Err(self.err(
                format!("'{}' adalah prosedur, tidak bisa dipakai dalam ekspresi", r.name),
                line,
                0,
            ));
        }
        let mut frame = Frame::new();
        // bind parameter by-value (param `var` hanya lewat statement-call)
        for (p, v) in r.params.iter().zip(vals.into_iter()) {
            let cv = match self.coerce(v, p.ty) {
                Ok(cv) => cv,
                Err(m) => return Err(self.err(format!("argumen '{}': {m}", p.name), line, 0)),
            };
            frame.vars.insert(p.name.clone(), cv);
            frame.types.insert(p.name.clone(), p.ty);
        }
        for d in &r.locals {
            let v = d.init.clone().unwrap_or_else(|| d.ty.default());
            frame.vars.insert(d.name.clone(), v);
            frame.types.insert(d.name.clone(), d.ty);
            if d.readonly {
                frame.ro.insert(d.name.clone());
            }
        }
        frame.func_name = Some(r.name.clone());
        frame.func_ty = r.ret;
        self.frames.push(frame);
        let result = self.exec_block(&r.body);
        let top = self.frames.pop().expect("frame pasti ada");
        result?;
        match top.ret {
            Some(v) => Ok(v),
            None => Err(self.err(
                format!(
                    "fungsi '{}' tidak mengembalikan nilai (assign ke nama fungsi)",
                    r.name
                ),
                r.line,
                0,
            )),
        }
    }
}

/// Penanganan khusus statement-call dengan parameter `var`:
/// pemanggilan prosedur dengan argumen lvalue.
impl Interp {
    fn call_stmt(&mut self, name: &str, args: &[Expr], line: usize) -> Result<(), LangError> {
        let r = self
            .routines
            .get(name)
            .cloned()
            .ok_or_else(|| self.err(format!("prosedur tidak dikenal: '{name}'"), line, 0))?;
        if args.len() != r.params.len() {
            return Err(self.err(
                format!(
                    "'{}' butuh {} argumen, dapat {}",
                    r.name,
                    r.params.len(),
                    args.len()
                ),
                line,
                0,
            ));
        }
        if self.frames.len() >= MAX_FRAMES {
            return Err(self.err(
                format!(
                    "stack overflow: kedalaman rekursi melebihi {} frame (prosedur '{}')",
                    MAX_FRAMES, r.name
                ),
                line,
                0,
            ));
        }
        // Evaluasi argumen by-value; by-ref butuh lvalue dari caller.
        let mut frame = Frame::new();
        let mut refs = Vec::new();
        for (i, p) in r.params.iter().enumerate() {
            let arg = &args[i];
            if p.by_ref {
                match arg {
                    Expr::Var(vn, vline) => {
                        let target = self.resolve_lvalue(vn, *vline)?;
                        refs.push((p.name.clone(), target));
                    }
                    _ => {
                        return Err(self.err(
                            format!("argumen '{}' (var) harus variabel", p.name),
                            line,
                            0,
                        ))
                    }
                }
            } else {
                let v = self.eval_expr(arg)?;
                let cv = match self.coerce(v, p.ty) {
                    Ok(cv) => cv,
                    Err(m) => {
                        return Err(self.err(format!("argumen '{}': {m}", p.name), line, 0))
                    }
                };
                frame.vars.insert(p.name.clone(), cv);
                frame.types.insert(p.name.clone(), p.ty);
            }
        }
        for d in &r.locals {
            let v = d.init.clone().unwrap_or_else(|| d.ty.default());
            frame.vars.insert(d.name.clone(), v);
            frame.types.insert(d.name.clone(), d.ty);
            if d.readonly {
                frame.ro.insert(d.name.clone());
            }
        }
        if let Some(t) = r.ret {
            frame.func_name = Some(r.name.clone());
            frame.func_ty = Some(t);
        }
        self.frames.push(frame);
        for (pname, (idx, nm)) in refs {
            self.frames
                .last_mut()
                .unwrap()
                .refs
                .insert(pname, (idx, nm));
        }
        let result = self.exec_block(&r.body);
        let top = self.frames.pop().expect("frame pasti ada");
        result?;
        if r.ret.is_some() && top.ret.is_none() {
            return Err(self.err(
                format!("fungsi '{}' tidak mengembalikan nilai", r.name),
                r.line,
                0,
            ));
        }
        Ok(())
    }

    /// Temukan lokasi fisik variabel (frame index, nama) di caller scope.
    fn resolve_lvalue(&self, name: &str, line: usize) -> Result<(usize, String), LangError> {
        let top = self.frames.len() - 1;
        if let Some((idx, nm)) = self.frames[top].refs.get(name).cloned() {
            return Ok((idx, nm));
        }
        if self.frames[top].vars.contains_key(name) {
            return Ok((top, name.to_string()));
        }
        if self.frames[0].vars.contains_key(name) {
            return Ok((0, name.to_string()));
        }
        Err(self.err(format!("variabel tidak dideklarasikan: '{name}'"), line, 0))
    }
}

fn mismatch_msg(a: &PValue, op: BinOp, b: &PValue) -> String {
    format!(
        "tipe tidak cocok (type mismatch): {} {} {}",
        a.ty().name(),
        op.name(),
        b.ty().name()
    )
}

/// Cek rentang label `case` (`lo..hi`): numerik (Int/Real campur) atau
/// string/char leksikografis.
fn case_in_range(v: &PValue, lo: &PValue, hi: &PValue) -> Result<bool, String> {
    if let (Some(x), Some(a), Some(b)) = (v.as_f64(), lo.as_f64(), hi.as_f64()) {
        return Ok(x >= a && x <= b);
    }
    if let (PValue::Str(x), PValue::Str(a), PValue::Str(b)) = (v, lo, hi) {
        return Ok(x >= a && x <= b);
    }
    Err(format!(
        "range case: tipe tidak cocok (type mismatch): {} vs {}..{}",
        v.ty().name(),
        lo.ty().name(),
        hi.ty().name()
    ))
}

fn binop(op: BinOp, a: PValue, b: PValue, _line: usize) -> Result<PValue, String> {
    use PValue::*;
    let mismatch = || mismatch_msg(&a, op, &b);
    match op {
        BinOp::Add => match (&a, &b) {
            (Int(x), Int(y)) => x
                .checked_add(*y)
                .map(Int)
                .ok_or_else(|| "integer overflow pada '+'".to_string()),
            (Int(x), Real(y)) => Ok(Real(*x as f64 + y)),
            (Real(x), Int(y)) => Ok(Real(x + *y as f64)),
            (Real(x), Real(y)) => Ok(Real(x + y)),
            (Str(x), Str(y)) => Ok(Str(x.clone() + y)),
            _ => Err(mismatch()),
        },
        BinOp::Sub => match (&a, &b) {
            (Int(x), Int(y)) => x
                .checked_sub(*y)
                .map(Int)
                .ok_or_else(|| "integer overflow pada '-'".to_string()),
            (Int(x), Real(y)) => Ok(Real(*x as f64 - y)),
            (Real(x), Int(y)) => Ok(Real(x - *y as f64)),
            (Real(x), Real(y)) => Ok(Real(x - y)),
            _ => Err(mismatch()),
        },
        BinOp::Mul => match (&a, &b) {
            (Int(x), Int(y)) => x
                .checked_mul(*y)
                .map(Int)
                .ok_or_else(|| "integer overflow pada '*'".to_string()),
            (Int(x), Real(y)) => Ok(Real(*x as f64 * y)),
            (Real(x), Int(y)) => Ok(Real(x * *y as f64)),
            (Real(x), Real(y)) => Ok(Real(x * y)),
            _ => Err(mismatch()),
        },
        BinOp::RealDiv => match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => {
                if y == 0.0 {
                    Err("pembagian dengan nol".to_string())
                } else {
                    Ok(Real(x / y))
                }
            }
            _ => Err(mismatch()),
        },
        BinOp::IntDiv => match (&a, &b) {
            (Int(x), Int(y)) => {
                if *y == 0 {
                    Err("pembagian dengan nol (div)".to_string())
                } else {
                    x.checked_div(*y)
                        .map(Int)
                        .ok_or_else(|| "integer overflow pada div".to_string())
                }
            }
            _ => Err(mismatch()),
        },
        BinOp::Mod => match (&a, &b) {
            (Int(x), Int(y)) => {
                if *y == 0 {
                    Err("pembagian dengan nol (mod)".to_string())
                } else {
                    x.checked_rem(*y)
                        .map(Int)
                        .ok_or_else(|| "integer overflow pada mod".to_string())
                }
            }
            _ => Err(mismatch()),
        },
        BinOp::And => match (&a, &b) {
            (Bool(x), Bool(y)) => Ok(Bool(*x && *y)),
            (Int(x), Int(y)) => Ok(Int(x & y)),
            _ => Err(mismatch()),
        },
        BinOp::Or => match (&a, &b) {
            (Bool(x), Bool(y)) => Ok(Bool(*x || *y)),
            (Int(x), Int(y)) => Ok(Int(x | y)),
            _ => Err(mismatch()),
        },
        BinOp::Xor => match (&a, &b) {
            (Bool(x), Bool(y)) => Ok(Bool(*x ^ *y)),
            (Int(x), Int(y)) => Ok(Int(x ^ y)),
            _ => Err(mismatch()),
        },
        BinOp::Shl => match (&a, &b) {
            (Int(x), Int(y)) => Ok(Int(if (0..64).contains(y) { x << y } else { 0 })),
            _ => Err(mismatch()),
        },
        BinOp::Shr => match (&a, &b) {
            (Int(x), Int(y)) => Ok(Int(if (0..64).contains(y) { x >> y } else { 0 })),
            _ => Err(mismatch()),
        },
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
            let ord = match (&a, &b) {
                (Int(x), Int(y)) => x.cmp(y),
                (Int(x), Real(y)) => (*x as f64)
                    .partial_cmp(y)
                    .unwrap_or(std::cmp::Ordering::Equal),
                (Real(x), Int(y)) => x
                    .partial_cmp(&(*y as f64))
                    .unwrap_or(std::cmp::Ordering::Equal),
                (Real(x), Real(y)) => x
                    .partial_cmp(y)
                    .unwrap_or(std::cmp::Ordering::Equal),
                (Str(x), Str(y)) => x.cmp(y),
                (Bool(x), Bool(y)) => x.cmp(y),
                _ => return Err(mismatch()),
            };
            let res = match op {
                BinOp::Eq => ord == std::cmp::Ordering::Equal,
                BinOp::Ne => ord != std::cmp::Ordering::Equal,
                BinOp::Lt => ord == std::cmp::Ordering::Less,
                BinOp::Le => ord != std::cmp::Ordering::Greater,
                BinOp::Gt => ord == std::cmp::Ordering::Greater,
                BinOp::Ge => ord != std::cmp::Ordering::Less,
                _ => unreachable!(),
            };
            Ok(Bool(res))
        }
    }
}

fn unop(op: UnOp, v: PValue, _line: usize) -> Result<PValue, String> {
    match (op, v) {
        (UnOp::Neg, PValue::Int(i)) => i
            .checked_neg()
            .map(PValue::Int)
            .ok_or_else(|| "integer overflow pada unary '-'".to_string()),
        (UnOp::Neg, PValue::Real(r)) => Ok(PValue::Real(-r)),
        (UnOp::Not, PValue::Bool(b)) => Ok(PValue::Bool(!b)),
        (UnOp::Not, PValue::Int(i)) => Ok(PValue::Int(!i)),
        (op, v) => Err(format!(
            "tipe tidak cocok (type mismatch): {} untuk {}",
            v.ty().name(),
            match op {
                UnOp::Neg => "-",
                UnOp::Not => "not",
            }
        )),
    }
}

/// Builtin Pascal. `None` = nama tidak dikenal; `Some(Err)` = error runtime.
fn call_builtin(
    name: &str,
    args: Vec<PValue>,
    line: usize,
) -> Result<Option<PValue>, LangError> {
    let e = |m: String| err(m, line, 0);
    let arity = |n: usize| -> Result<(), LangError> {
        if args.len() != n {
            Err(e(format!("{name}: butuh {n} argumen, dapat {}", args.len())))
        } else {
            Ok(())
        }
    };
    match name {
        "abs" => {
            arity(1)?;
            Ok(Some(match args[0].clone() {
                PValue::Int(i) => PValue::Int(
                    i.checked_abs()
                        .ok_or_else(|| e("integer overflow pada abs".to_string()))?,
                ),
                PValue::Real(r) => PValue::Real(r.abs()),
                other => {
                    return Err(e(format!(
                        "abs: argumen harus numerik, dapat {}",
                        other.ty().name()
                    )))
                }
            }))
        }
        "sqr" => {
            arity(1)?;
            Ok(Some(match args[0].clone() {
                PValue::Int(i) => PValue::Int(
                    i.checked_mul(i)
                        .ok_or_else(|| e("integer overflow pada sqr".to_string()))?,
                ),
                PValue::Real(r) => PValue::Real(r * r),
                other => {
                    return Err(e(format!(
                        "sqr: argumen harus numerik, dapat {}",
                        other.ty().name()
                    )))
                }
            }))
        }
        "sqrt" => {
            arity(1)?;
            let x = num_arg(&args, name, line)?;
            if x < 0.0 {
                return Err(e("sqrt: domain negatif".to_string()));
            }
            Ok(Some(PValue::Real(x.sqrt())))
        }
        "sin" => {
            arity(1)?;
            Ok(Some(PValue::Real(num_arg(&args, name, line)?.sin())))
        }
        "cos" => {
            arity(1)?;
            Ok(Some(PValue::Real(num_arg(&args, name, line)?.cos())))
        }
        "ln" => {
            arity(1)?;
            let x = num_arg(&args, name, line)?;
            if x <= 0.0 {
                return Err(e("ln: domain harus > 0".to_string()));
            }
            Ok(Some(PValue::Real(x.ln())))
        }
        "exp" => {
            arity(1)?;
            Ok(Some(PValue::Real(num_arg(&args, name, line)?.exp())))
        }
        "trunc" => {
            arity(1)?;
            let x = num_arg(&args, name, line)?;
            Ok(Some(PValue::Int(saturating_trunc(x))))
        }
        "round" => {
            arity(1)?;
            let x = num_arg(&args, name, line)?;
            Ok(Some(PValue::Int(saturating_trunc(x.round()))))
        }
        "ord" => {
            arity(1)?;
            Ok(Some(match args[0].clone() {
                PValue::Int(i) => PValue::Int(i),
                PValue::Bool(b) => PValue::Int(if b { 1 } else { 0 }),
                PValue::Str(s) => {
                    let ch = s
                        .chars()
                        .next()
                        .ok_or_else(|| e("ord: string kosong".to_string()))?;
                    PValue::Int(ch as i64)
                }
                other => {
                    return Err(e(format!("ord: tipe tidak didukung {}", other.ty().name())))
                }
            }))
        }
        "chr" => {
            arity(1)?;
            match &args[0] {
                PValue::Int(i) => {
                    let ch = char::from_u32(*i as u32)
                        .ok_or_else(|| e(format!("chr: kode tidak valid: {i}")))?;
                    Ok(Some(PValue::Str(ch.to_string())))
                }
                other => Err(e(format!(
                    "chr: argumen harus integer, dapat {}",
                    other.ty().name()
                ))),
            }
        }
        "odd" => {
            arity(1)?;
            match &args[0] {
                PValue::Int(i) => Ok(Some(PValue::Bool(i & 1 == 1))),
                other => Err(e(format!(
                    "odd: argumen harus integer, dapat {}",
                    other.ty().name()
                ))),
            }
        }
        "succ" | "pred" => {
            arity(1)?;
            let dir: i64 = if name == "succ" { 1 } else { -1 };
            match &args[0] {
                PValue::Int(i) => i
                    .checked_add(dir)
                    .map(|v| Some(PValue::Int(v)))
                    .ok_or_else(|| e(format!("integer overflow pada {name}"))),
                PValue::Str(s) => {
                    let mut chs = s.chars();
                    let ch = chs
                        .next()
                        .ok_or_else(|| e(format!("{name}: string kosong")))?;
                    if chs.next().is_some() {
                        return Err(e(format!(
                            "{name}: argumen harus integer atau char tunggal"
                        )));
                    }
                    let code = (u32::from(ch) as i64) + dir;
                    let c = u32::try_from(code)
                        .ok()
                        .and_then(char::from_u32)
                        .ok_or_else(|| e(format!("{name}: kode karakter di luar jangkauan")))?;
                    Ok(Some(PValue::Str(c.to_string())))
                }
                other => Err(e(format!(
                    "{name}: argumen harus integer atau char, dapat {}",
                    other.ty().name()
                ))),
            }
        }
        "upcase" => {
            arity(1)?;
            match &args[0] {
                PValue::Str(s) => Ok(Some(PValue::Str(
                    s.chars().map(|c| c.to_ascii_uppercase()).collect(),
                ))),
                other => Err(e(format!(
                    "upcase: argumen harus string/char, dapat {}",
                    other.ty().name()
                ))),
            }
        }
        _ => Ok(None),
    }
}

fn num_arg(args: &[PValue], name: &str, line: usize) -> Result<f64, LangError> {
    match &args[0] {
        PValue::Int(i) => Ok(*i as f64),
        PValue::Real(r) => Ok(*r),
        other => Err(err(
            format!("{name}: argumen harus numerik, dapat {}", other.ty().name()),
            line,
            0,
        )),
    }
}

fn saturating_trunc(x: f64) -> i64 {
    if x.is_nan() {
        0
    } else if x >= i64::MAX as f64 {
        i64::MAX
    } else if x <= i64::MIN as f64 {
        i64::MIN
    } else {
        x as i64
    }
}

/// Format argumen write/writeln Pascal dengan dukungan `:w:d`.
fn format_write(v: &PValue, width: Option<usize>, prec: Option<usize>) -> String {
    let mut s = match (v, prec) {
        (PValue::Int(i), Some(p)) => format!("{:.*}", p, *i as f64),
        (PValue::Real(r), Some(p)) => format!("{:.*}", p, r),
        (other, _) => other.plain(),
    };
    if let Some(w) = width {
        if s.chars().count() < w {
            s = format!("{s:>w$}");
        }
    }
    s
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

/// Evaluasi satu unit sumber Pascal.
///
/// Mengembalikan [`LangValue::Str`] berisi gabungan seluruh output
/// `write`/`writeln`, atau [`LangValue::Unit`] bila program tidak
/// menghasilkan output.
///
/// Dijalankan di thread dengan stack besar (128 MB) supaya guard rekursi
/// 10.000 frame tercapai sebelum stack native habis.
pub fn eval(source: &str) -> Result<LangValue, LangError> {
    std::thread::scope(|s| {
        let handle = std::thread::Builder::new()
            .stack_size(128 * 1024 * 1024)
            .spawn_scoped(s, move || eval_inner(source))
            .expect("spawn thread interpreter pascal");
        handle
            .join()
            .unwrap_or_else(|p| std::panic::resume_unwind(p))
    })
}

fn eval_inner(source: &str) -> Result<LangValue, LangError> {
    let toks = lex(source)?;
    let mut parser = Parser { toks, pos: 0 };
    let prog = parser.parse_program()?;

    let mut interp = Interp {
        routines: HashMap::new(),
        frames: Vec::new(),
        out: String::new(),
    };
    for r in &prog.routines {
        if interp.routines.contains_key(&r.name) {
            return Err(err(format!("deklarasi ganda: '{}'", r.name), r.line, 0));
        }
        interp.routines.insert(r.name.clone(), Rc::new(r.clone()));
    }
    interp.push_global(&prog.globals)?;
    interp.exec_block(&prog.main)?;

    if interp.out.is_empty() {
        Ok(LangValue::Unit)
    } else {
        Ok(LangValue::Str(interp.out))
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str) -> Result<LangValue, LangError> {
        eval(src)
    }

    fn out(src: &str) -> String {
        match run(src) {
            Ok(LangValue::Str(s)) => s,
            other => panic!("expected Str output, got {other:?}"),
        }
    }

    fn err_of(src: &str) -> LangError {
        run(src).expect_err("expected error")
    }

    #[test]
    fn faktorial_rekursif() {
        let src = r#"
program Faktorial;
var n: integer;
function fact(n: integer): integer;
begin
  if n <= 1 then fact := 1
  else fact := n * fact(n - 1);
end;
begin
  writeln(fact(5));
  writeln(fact(10));
end."#;
        assert_eq!(out(src), "120\n3628800\n");
    }

    #[test]
    fn gcd_while_mod() {
        let src = r#"
function gcd(a, b: integer): integer;
begin
  while b <> 0 do
  begin
    a := a mod b;
    a := a + b;
    b := a - b;
    a := a - b;
  end;
  gcd := a;
end;
begin
  writeln(gcd(48, 18));
end."#;
        assert_eq!(out(src), "6\n");
    }

    #[test]
    fn gcd_variant_swap_during_loop() {
        // versi gcd klasik dengan temp
        let src = r#"
function gcd(a, b: integer): integer;
var t: integer;
begin
  while b > 0 do
  begin
    t := b;
    b := a mod b;
    a := t;
  end;
  gcd := a;
end;
begin
  writeln(gcd(1071, 462));
end."#;
        assert_eq!(out(src), "21\n");
    }

    #[test]
    fn for_loop_sum() {
        let src = r#"
var i, s: integer;
begin
  s := 0;
  for i := 1 to 100 do
    s := s + i;
  writeln(s);
end."#;
        assert_eq!(out(src), "5050\n");
    }

    #[test]
    fn downto_and_empty_range() {
        let src = r#"
var i, s: integer;
begin
  s := 0;
  for i := 5 downto 1 do
    s := s * 10 + i;
  writeln(s);
  s := 0;
  for i := 3 to 1 do
    s := s + 1;
  writeln(s);
end."#;
        assert_eq!(out(src), "54321\n0\n");
    }

    #[test]
    fn while_loop() {
        let src = r#"
var n, p: integer;
begin
  n := 1;
  p := 1;
  while n < 8 do
  begin
    p := p * n;
    n := n + 1;
  end;
  writeln(p);
end."#;
        assert_eq!(out(src), "5040\n");
    }

    #[test]
    fn repeat_until() {
        let src = r#"
var n, sum: integer;
begin
  n := 1;
  sum := 0;
  repeat
    sum := sum + n;
    n := n + 1;
  until n > 10;
  writeln(sum);
end."#;
        assert_eq!(out(src), "55\n");
    }

    #[test]
    fn nested_if_else() {
        let src = r#"
var x: integer;
begin
  x := 7;
  if x > 10 then
    writeln('besar')
  else if x > 5 then
  begin
    if x mod 2 = 0 then writeln('genap sedang')
    else writeln('ganjil sedang');
  end
  else
    writeln('kecil');
end."#;
        assert_eq!(out(src), "ganjil sedang\n");
    }

    #[test]
    fn dangling_else_binds_inner() {
        let src = r#"
var a, b: integer;
begin
  a := 1;
  b := 0;
  if a = 1 then
    if b = 1 then writeln('x')
    else writeln('y');
end."#;
        assert_eq!(out(src), "y\n");
    }

    #[test]
    fn div_mod_arithmetic() {
        let src = r#"
begin
  writeln(17 div 5);
  writeln(17 mod 5);
  writeln(-17 mod 5);
  writeln(-17 div 5);
end."#;
        assert_eq!(out(src), "3\n2\n-2\n-3\n");
    }

    #[test]
    fn real_math_format_width_decimals() {
        let src = r#"
var x: real;
begin
  x := 10 / 4;
  writeln(x:0:2);
  writeln(x:8:3);
  writeln(7 / 2);
end."#;
        assert_eq!(out(src), "2.50\n   2.500\n3.5\n");
    }

    #[test]
    fn string_output_and_concat() {
        let src = r#"
var nama: string;
begin
  nama := 'Dunia';
  writeln('Halo, ' + nama + '!');
  write('a');
  write('b');
  writeln('c');
end."#;
        assert_eq!(out(src), "Halo, Dunia!\nabc\n");
    }

    #[test]
    fn fungsi_real() {
        let src = r#"
function rata2(a, b: real): real;
begin
  rata2 := (a + b) / 2;
end;
begin
  writeln(rata2(3, 8):0:1);
end."#;
        assert_eq!(out(src), "5.5\n");
    }

    #[test]
    fn prosedur_side_effect_global() {
        let src = r#"
var counter: integer;
procedure increment;
begin
  counter := counter + 1;
end;
begin
  counter := 0;
  increment;
  increment;
  increment;
  writeln(counter);
end."#;
        assert_eq!(out(src), "3\n");
    }

    #[test]
    fn prosedur_var_param() {
        let src = r#"
var a, b: integer;
procedure tukar(var x, y: integer);
var t: integer;
begin
  t := x;
  x := y;
  y := t;
end;
begin
  a := 1;
  b := 2;
  tukar(a, b);
  writeln(a);
  writeln(b);
end."#;
        assert_eq!(out(src), "2\n1\n");
    }

    #[test]
    fn konstanta() {
        let src = r#"
const PI = 3.14;
const GREETING = 'hai';
var luas: real;
begin
  luas := PI * 2 * 2;
  writeln(luas:0:2);
  writeln(GREETING);
end."#;
        assert_eq!(out(src), "12.56\nhai\n");
    }

    #[test]
    fn boolean_ops() {
        let src = r#"
var a, b: boolean;
begin
  a := true;
  b := false;
  writeln(a and b);
  writeln(a or b);
  writeln(not a);
  writeln(a xor b);
  if (1 < 2) and not (2 < 1) then writeln('ok');
end."#;
        assert_eq!(out(src), "FALSE\nTRUE\nFALSE\nTRUE\nok\n");
    }

    #[test]
    fn bitwise_int_ops() {
        let src = r#"
begin
  writeln(6 and 3);
  writeln(6 or 3);
  writeln(6 xor 3);
  writeln(1 shl 4);
  writeln(64 shr 3);
  writeln(not 0);
end."#;
        assert_eq!(out(src), "2\n7\n5\n16\n8\n-1\n");
    }

    #[test]
    fn parse_error_missing_semicolon() {
        let e = err_of("begin writeln(1) writeln(2); end.");
        assert!(e.message.contains("';'"), "got: {}", e.message);
        assert!(e.line >= 1);
    }

    #[test]
    fn parse_error_missing_end_dot() {
        let e = err_of("begin writeln(1); end");
        assert!(e.message.contains("'.'"), "got: {}", e.message);
    }

    #[test]
    fn undeclared_var_error() {
        let e = err_of("begin x := 1; end.");
        assert!(e.message.contains("tidak dideklarasikan"), "got: {}", e.message);
        assert!(e.message.contains('x'));
        assert_eq!(e.line, 1);
    }

    #[test]
    fn type_mismatch_int_vs_bool() {
        let e = err_of(r#"
var x: integer;
begin
  x := true;
end."#);
        assert!(e.message.contains("tidak cocok"), "got: {}", e.message);
        assert!(e.message.contains("boolean"));
    }

    #[test]
    fn type_mismatch_bool_in_arith() {
        let e = err_of("begin writeln(1 + true); end.");
        assert!(e.message.contains("tidak cocok"), "got: {}", e.message);
    }

    #[test]
    fn type_mismatch_int_condition() {
        let e = err_of("begin if 1 then writeln('x'); end.");
        assert!(e.message.contains("kondisi if harus boolean"), "got: {}", e.message);
    }

    #[test]
    fn div_by_zero_runtime() {
        let e = err_of("begin writeln(1 div 0); end.");
        assert!(e.message.contains("pembagian dengan nol"), "got: {}", e.message);
        let e2 = err_of("begin writeln(1 mod 0); end.");
        assert!(e2.message.contains("pembagian dengan nol"), "got: {}", e2.message);
        let e3 = err_of("begin writeln(1.0 / 0); end.");
        assert!(e3.message.contains("pembagian dengan nol"), "got: {}", e3.message);
    }

    #[test]
    fn recursion_stack_guard() {
        let src = r#"
function deep(n: integer): integer;
begin
  deep := deep(n + 1);
end;
begin
  writeln(deep(0));
end."#;
        let e = err_of(src);
        assert!(e.message.contains("stack overflow"), "got: {}", e.message);
        assert!(e.message.contains("10000"));
    }

    #[test]
    fn recursion_fib() {
        let src = r#"
function fib(n: integer): integer;
begin
  if n < 2 then fib := n
  else fib := fib(n - 1) + fib(n - 2);
end;
begin
  writeln(fib(20));
end."#;
        assert_eq!(out(src), "6765\n");
    }

    #[test]
    fn case_insensitive() {
        let src = r#"
VAR X: INTEGER;
BEGIN
  X := 41;
  WriteLn(X + 1);
END."#;
        assert_eq!(out(src), "42\n");
    }

    #[test]
    fn comments_ignored() {
        let src = r#"
{ komentar blok }
(* komentar lama *)
// komentar baris
var i: integer; { deklarasi }
begin
  i := 1; // increment
  writeln(i); { selesai }
end."#;
        assert_eq!(out(src), "1\n");
    }

    #[test]
    fn unary_minus_and_precedence() {
        let src = r#"
var x: integer;
begin
  x := -2 + 3;
  writeln(x);
  writeln(2 + 3 * 4);
  writeln((2 + 3) * 4);
  writeln(10 - 4 - 3);
  writeln(-(3 - 5));
end."#;
        assert_eq!(out(src), "1\n14\n20\n3\n2\n");
    }

    #[test]
    fn comparisons_and_logic_precedence() {
        let src = r#"
begin
  writeln(1 < 2);
  writeln(2 <= 1);
  writeln(3 <> 4);
  writeln('abc' < 'abd');
  writeln(not 1 = 2);
end."#;
        // not 1 = 2 -> (not 1) = 2 -> -1 = 2 -> FALSE (presedensi Pascal)
        assert_eq!(out(src), "TRUE\nFALSE\nTRUE\nTRUE\nFALSE\n");
    }

    #[test]
    fn builtin_math_fns() {
        let src = r#"
var x: real;
begin
  writeln(abs(-5));
  writeln(abs(-2.5):0:1);
  writeln(sqr(7));
  writeln(sqrt(16):0:1);
  writeln(sin(0):0:1);
  writeln(cos(0):0:1);
  writeln(ln(exp(1)):0:4);
  writeln(trunc(3.99));
  writeln(trunc(-3.99));
  writeln(round(3.5));
  writeln(round(3.4));
  writeln(ord('A'));
  writeln(chr(66));
end."#;
        assert_eq!(
            out(src),
            "5\n2.5\n49\n4.0\n0.0\n1.0\n1.0000\n3\n-3\n4\n3\n65\nB\n"
        );
    }

    #[test]
    fn sqrt_ln_domain_error() {
        let e = err_of("begin writeln(sqrt(-1)); end.");
        assert!(e.message.contains("sqrt"), "got: {}", e.message);
        let e2 = err_of("begin writeln(ln(0)); end.");
        assert!(e2.message.contains("ln"), "got: {}", e2.message);
    }

    #[test]
    fn header_program_optional_and_present() {
        let with_header = r#"
program Demo(input, output);
begin
  writeln('dengan header');
end."#;
        assert_eq!(out(with_header), "dengan header\n");
        let no_header = "begin writeln('tanpa header'); end.";
        assert_eq!(out(no_header), "tanpa header\n");
    }

    #[test]
    fn no_output_returns_unit() {
        let src = "var x: integer; begin x := 1 + 1; end.";
        assert_eq!(run(src).unwrap(), LangValue::Unit);
        assert_eq!(run("begin end.").unwrap(), LangValue::Unit);
    }

    #[test]
    fn for_var_must_be_integer() {
        let e = err_of(r#"
var s: real;
begin
  for s := 1 to 3 do writeln('x');
end."#);
        assert!(e.message.contains("integer"), "got: {}", e.message);
    }

    #[test]
    fn int_format_width() {
        let src = r#"
var n: integer;
var s: string;
begin
  n := 42;
  s := 'hi';
  writeln(n:5);
  writeln(s:5);
  writeln(n:1);
end."#;
        assert_eq!(out(src), "   42\n   hi\n42\n");
    }

    #[test]
    fn real_var_widening_from_int() {
        let src = r#"
var x: real;
begin
  x := 3;
  writeln(x:0:1);
end."#;
        assert_eq!(out(src), "3.0\n");
    }

    #[test]
    fn assign_real_to_int_is_mismatch() {
        let e = err_of(r#"
var x: integer;
begin
  x := 3.5;
end."#);
        assert!(e.message.contains("tidak cocok"), "got: {}", e.message);
    }

    #[test]
    fn assignment_to_const_error() {
        let e = err_of(r#"
const N = 5;
begin
  N := 6;
end."#);
        assert!(e.message.contains("konstanta"), "got: {}", e.message);
    }

    #[test]
    fn function_without_return_is_error() {
        let e = err_of(r#"
function f(x: integer): integer;
begin
  x := x + 1;
end;
begin
  writeln(f(1));
end."#);
        assert!(e.message.contains("tidak mengembalikan nilai"), "got: {}", e.message);
    }

    #[test]
    fn func_result_read_in_body() {
        let src = r#"
function sum_to(n: integer): integer;
begin
  sum_to := 0;
  if n > 0 then sum_to := sum_to + n + sum_to(n - 1);
end;
begin
  writeln(sum_to(4));
end."#;
        // 4 + 3 + 2 + 1 = 10 (dibaca berurutan: sum_to(3) dieval sebelum +
        // ... hati-hati: evaluasi kiri-ke-kanan)
        assert_eq!(out(src), "10\n");
    }

    #[test]
    fn unknown_function_error() {
        let e = err_of("begin writeln(bar(1)); end.");
        assert!(e.message.contains("tidak dikenal"), "got: {}", e.message);
    }

    #[test]
    fn wrong_arg_count() {
        let e = err_of(r#"
function add(a, b: integer): integer;
begin
  add := a + b;
end;
begin
  writeln(add(1));
end."#);
        assert!(e.message.contains("argumen"), "got: {}", e.message);
    }

    #[test]
    fn procedure_call_in_expression_is_error() {
        let e = err_of(r#"
procedure p;
begin
end;
begin
  writeln(p);
end."#);
        // p tanpa tanda kurung dibaca variabel -> undeclared
        assert!(
            e.message.contains("tidak dideklarasikan") || e.message.contains("prosedur"),
            "got: {}",
            e.message
        );
    }

    #[test]
    fn procedure_call_with_parens_in_expr_is_error() {
        let e = err_of(r#"
procedure p;
begin
end;
begin
  writeln(p());
end."#);
        assert!(e.message.contains("prosedur") || e.message.contains("tidak dikenal"),
            "got: {}", e.message);
    }

    #[test]
    fn string_comparison_and_eq_bool() {
        let src = r#"
var b: boolean;
begin
  b := 'abc' = 'abc';
  writeln(b);
  writeln(true = true);
  writeln(false <> true);
end."#;
        assert_eq!(out(src), "TRUE\nTRUE\nTRUE\n");
    }

    #[test]
    fn line_numbers_on_runtime_error() {
        let src = r#"var x: integer;
begin
  x := 1;
  writeln(x
end."#;
        let e = err_of(src);
        // parse error: missing ')' atau ';'
        assert!(e.line >= 3, "line = {}", e.line);
    }

    #[test]
    fn nested_loops() {
        let src = r#"
var i, j, c: integer;
begin
  c := 0;
  for i := 1 to 3 do
    for j := 1 to 4 do
      c := c + 1;
  writeln(c);
end."#;
        assert_eq!(out(src), "12\n");
    }

    #[test]
    fn var_param_of_var_param() {
        let src = r#"
var a: integer;
procedure inner(var x: integer);
begin
  x := x + 100;
end;
procedure outer(var y: integer);
begin
  inner(y);
end;
begin
  a := 1;
  outer(a);
  writeln(a);
end."#;
        assert_eq!(out(src), "101\n");
    }

    #[test]
    fn char_literal_hash() {
        let src = "begin writeln(chr(72) + #101 + 'llo'); end.";
        assert_eq!(out(src), "Hello\n");
    }

    // ---- case ... of ----------------------------------------------------

    #[test]
    fn case_of_basic() {
        let src = r#"
var x: integer;
begin
  x := 2;
  case x of
    1: writeln('satu');
    2: writeln('dua');
    3: writeln('tiga');
  end;
end."#;
        assert_eq!(out(src), "dua\n");
    }

    #[test]
    fn case_of_multiple_labels_and_range() {
        let src = r#"
var n, i: integer;
begin
  for i := 0 to 5 do
  begin
    n := i * 2;
    case n of
      0: writeln('nol');
      2, 4: writeln('genap kecil');
      6..8: writeln('genap sedang');
    else
      writeln('lain');
    end;
  end;
end."#;
        assert_eq!(
            out(src),
            "nol\ngenap kecil\ngenap kecil\ngenap sedang\ngenap sedang\nlain\n"
        );
    }

    #[test]
    fn case_of_no_match_no_else() {
        let src = r#"
var x: integer;
begin
  x := 9;
  case x of
    1: writeln('a');
    2: writeln('b');
  end;
  writeln('selesai');
end."#;
        assert_eq!(out(src), "selesai\n");
    }

    #[test]
    fn case_of_downto_range_and_string_labels() {
        let src = r#"
var c: string;
begin
  c := 'b';
  case c of
    'a': writeln('A');
    'b', 'c': writeln('BC');
  else
    writeln('lain');
  end;
  case 'm' of
    'a'..'l': writeln('awal');
    'm'..'z': writeln('akhir');
  end;
end."#;
        assert_eq!(out(src), "BC\nakhir\n");
    }

    #[test]
    fn case_of_with_begin_end_block_and_nested() {
        let src = r#"
var x: integer;
begin
  x := 5;
  case x of
    5:
    begin
      case x mod 2 of
        0: writeln('genap');
        1: writeln('ganjil');
      end;
      writeln('lima');
    end;
  end;
end."#;
        assert_eq!(out(src), "ganjil\nlima\n");
    }

    #[test]
    fn case_of_constant_ident_labels() {
        let src = r#"
const LIMIT = 10;
var x: integer;
begin
  x := 10;
  case x of
    1: writeln('kecil');
    LIMIT: writeln('batas');
  end;
end."#;
        assert_eq!(out(src), "batas\n");
    }

    #[test]
    fn case_of_type_mismatch_label() {
        let e = err_of(r#"
var x: integer;
begin
  x := 1;
  case x of
    'a': writeln('huruf');
  end;
end."#);
        assert!(e.message.contains("tidak cocok"), "got: {}", e.message);
    }

    // ---- odd / succ / pred / upcase -------------------------------------

    #[test]
    fn odd_intrinsic() {
        let src = r#"
begin
  writeln(odd(3));
  writeln(odd(4));
  writeln(odd(0));
  writeln(odd(-7));
end."#;
        assert_eq!(out(src), "TRUE\nFALSE\nFALSE\nTRUE\n");
    }

    #[test]
    fn succ_pred_intrinsics() {
        let src = r#"
var i: integer;
begin
  writeln(succ(41));
  writeln(pred(0));
  writeln(succ('a'));
  writeln(pred('z'));
  i := 5;
  writeln(succ(pred(i)));
end."#;
        assert_eq!(out(src), "42\n-1\nb\ny\n5\n");
    }

    #[test]
    fn upcase_intrinsic() {
        let src = r#"
var s: string;
begin
  writeln(upcase('a'));
  writeln(upcase('halo Dunia'));
  s := upcase('xyz');
  writeln(s);
end."#;
        assert_eq!(out(src), "A\nHALO DUNIA\nXYZ\n");
    }

    #[test]
    fn odd_wrong_type_is_error() {
        let e = err_of("begin writeln(odd(2.5)); end.");
        assert!(e.message.contains("odd"), "got: {}", e.message);
        let e2 = err_of("begin writeln(succ(true)); end.");
        assert!(e2.message.contains("succ"), "got: {}", e2.message);
    }
}
