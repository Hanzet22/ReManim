//! Interpreter **Perl** (subset matematika/skrip) untuk ReManim.
//!
//! Subset yang didukung:
//! - `my $x = expr;` (strict-ish: variabel tidak dideklarasikan -> error),
//!   angka & string, interpolasi `"$x"` (hanya `$var` sederhana),
//!   konkatenasi `.`, repetisi `x`, konteks numerik (`"3x" + 0` -> 3).
//! - Aritmetika & perbandingan (`== eq != ne < <= > >= <=> cmp`), `**`,
//!   `++/--`, `and/or/not/&&/||`, `..` (range list).
//! - Array `@a = (1,2,3);`, `push/pop/shift/unshift`, `$a[0]` (sigil
//!   switch), `scalar(@a)`, `join`, `split` (separator literal), `sort
//!   { $a <=> $b } @a`, `reverse`, `map { ... }`, `grep { ... }` (dengan
//!   `$_`).
//! - Ternary `cond ? a : b`, string `substr`/`index`, `defined` — konteks
//!   skalar/list untuk `sort`/`reverse` sudah tertangani.
//! - Sub: `sub add { my ($x, $y) = @_; return $x + $y; }` + rekursi,
//!   `@_`, return implisit (nilai ekspresi terakhir).
//! - Kontrol: `if/elsif/else`, `unless`, `while/until`, `for` C-style,
//!   `foreach my $v (@a) {}`, `last/next`, blok `{ }`.
//! - Builtin: `sqrt abs int sprintf length lc uc substr index defined join
//!   split push pop shift unshift scalar sort reverse map grep print printf`.
//!   `rand` sengaja tidak ada (deterministik).
//! - `use strict;` / `use warnings;` diterima dan diabaikan (perilaku
//!   strict sudah selalu aktif).
//!
//! `print`/`printf` dikumpulkan: bila program punya output ->
//! [`LangValue::Str`]; selain itu nilai ekspresi terakhir.
//!
//! Dokumentasi deviasi dari Perl asli:
//! - `1 / 0` -> Real `inf` (Perl memberi warning + inf); `1 % 0` -> error.
//! - Stringifikasi float memakai format terpendek Rust (bukan `%.15g`).
//! - `++` pada string non-numerik ("a") melakukan increment numerik (0->1),
//!   bukan magic increment "a"->"b".
//! - `@array` tidak diinterpolasi di dalam string (hanya `$var` sederhana).

use crate::{LangError, LangValue};
use std::collections::HashMap;
use std::rc::Rc;

// ---------------------------------------------------------------------------
// Lexer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Int(i64),
    Float(f64),
    /// String literal; `interp` = interpolasi aktif (double-quote).
    Str { raw: String, interp: bool },
    /// Variabel skalar `$name` (nama tanpa `$`).
    Var(String),
    /// Array `@name`.
    Array(String),
    Ident(String),
    Kw(&'static str),
    Sym(String),
}

#[derive(Debug, Clone)]
struct Token {
    tok: Tok,
    line: usize,
}

const KEYWORDS: &[&str] = &[
    "my", "our", "sub", "if", "elsif", "else", "unless", "while", "until", "for", "foreach",
    "return", "last", "next", "use", "and", "or", "not", "xor", "eq", "ne", "lt", "gt", "le",
    "ge", "cmp", "x",
];

fn err(msg: impl Into<String>, line: usize) -> LangError {
    LangError {
        message: msg.into(),
        position: 0,
        line,
    }
}

fn lex(src: &str) -> Result<Vec<Token>, LangError> {
    let b = src.as_bytes();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut out = Vec::new();

    while i < b.len() {
        let c = b[i] as char;
        if c == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // komentar / shebang
        if c == '#' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // __END__ / __DATA__
        if src[i..].starts_with("__END__") || src[i..].starts_with("__DATA__") {
            break;
        }
        // string double-quote (interpolasi) / single-quote
        if c == '"' || c == '\'' {
            let interp = c == '"';
            let quote = b[i];
            i += 1;
            let start = i;
            while i < b.len() {
                if b[i] == b'\\' && i + 1 < b.len() {
                    i += 2;
                    continue;
                }
                if b[i] == quote {
                    break;
                }
                if b[i] == b'\n' {
                    line += 1;
                }
                i += 1;
            }
            if i >= b.len() {
                return Err(err("string tidak ditutup", line));
            }
            let raw = src[start..i].to_string();
            i += 1;
            out.push(Token {
                tok: Tok::Str { raw, interp },
                line,
            });
            continue;
        }
        // angka
        if c.is_ascii_digit() || (c == '.' && i + 1 < b.len() && b[i + 1].is_ascii_digit()) {
            let start = i;
            let mut is_float = false;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i < b.len() && b[i] == b'.' && i + 1 < b.len() && b[i + 1].is_ascii_digit() {
                is_float = true;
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
                    is_float = true;
                    i = j;
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            let text = &src[start..i];
            let tok = if is_float {
                Tok::Float(text.parse::<f64>().unwrap_or(0.0))
            } else {
                match text.parse::<i64>() {
                    Ok(v) => Tok::Int(v),
                    Err(_) => Tok::Float(text.parse::<f64>().unwrap_or(0.0)),
                }
            };
            out.push(Token { tok, line });
            continue;
        }
        // sigil variabel
        if c == '$' || c == '@' {
            i += 1;
            // $${ ... skip; dukung hanya $name / @name / $#? tidak
            if i < b.len() && (b[i].is_ascii_alphabetic() || b[i] == b'_') {
                let ns = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                let name = src[ns..i].to_string();
                let tok = if c == '$' { Tok::Var(name) } else { Tok::Array(name) };
                out.push(Token { tok, line });
            } else {
                return Err(err(
                    format!("'{c}' harus diikuti nama variabel"),
                    line,
                ));
            }
            continue;
        }
        // identifier / keyword
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let word = &src[start..i];
            if let Some(kw) = KEYWORDS.iter().find(|k| **k == word).copied() {
                out.push(Token {
                    tok: Tok::Kw(kw),
                    line,
                });
            } else {
                out.push(Token {
                    tok: Tok::Ident(word.to_string()),
                    line,
                });
            }
            continue;
        }
        // operator multi-char lalu single-char
        let rest = &src[i..];
        let multi: &[&str] = &[
            "<=>", "**", "==", "!=", "<=", ">=", "++", "--", "+=", "-=", "*=", "/=", ".=",
            "%=", "&&", "||", "..", "->",
        ];
        let mut matched = None;
        for m in multi {
            if rest.starts_with(m) {
                matched = Some(*m);
                break;
            }
        }
        if let Some(m) = matched {
            out.push(Token {
                tok: Tok::Sym(m.to_string()),
                line,
            });
            i += m.len();
            continue;
        }
        if "+-*/%.<>=!,;:(){}[]&|?\\".contains(c) {
            out.push(Token {
                tok: Tok::Sym(c.to_string()),
                line,
            });
            i += 1;
            continue;
        }
        return Err(err(format!("karakter tidak dikenal: '{c}'"), line));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// AST
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
enum Num {
    I(i64),
    F(f64),
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Undef,
    Num(Num),
    Str(String),
    List(Vec<Value>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Repeat,
    Concat,
    NumEq,
    NumNe,
    NumLt,
    NumLe,
    NumGt,
    NumGe,
    Spaceship,
    StrEq,
    StrNe,
    StrLt,
    StrLe,
    StrGt,
    StrGe,
    StrCmp,
    And,
    Or,
    NumOr,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Concat,
}

#[derive(Debug, Clone)]
enum Target {
    Var(String),
    Elem(String, Box<Expr>),
    Array(String),
    List(Vec<Target>),
}

#[derive(Debug, Clone)]
enum Expr {
    Num(Num, usize),
    Str { raw: String, interp: bool, line: usize },
    Undef(usize),
    Var(String, usize),
    Array(String, usize),
    Elem(String, Box<Expr>, usize),
    Call(String, Vec<Expr>, usize),
    Block(Vec<Stmt>, usize),
    List(Vec<Expr>, usize),
    Range(Box<Expr>, Box<Expr>, usize),
    Bin(BinOp, Box<Expr>, Box<Expr>, usize),
    Neg(Box<Expr>, usize),
    Not(Box<Expr>, usize),
    /// Ternary `cond ? a : b` (binder lebih rendah dari `||`, lebih tinggi
    /// dari assignment; kanan-asosiatif).
    Ternary(Box<Expr>, Box<Expr>, Box<Expr>, usize),
    PreInc(Box<Expr>, bool, usize), // plus = true (++) / false (--)
    PostInc(Box<Expr>, bool, usize),
    Assign(Target, AssignOp, Box<Expr>, usize),
}

impl Expr {
    fn line(&self) -> usize {
        match self {
            Expr::Num(_, l)
            | Expr::Str { line: l, .. }
            | Expr::Undef(l)
            | Expr::Var(_, l)
            | Expr::Array(_, l)
            | Expr::Elem(_, _, l)
            | Expr::Call(_, _, l)
            | Expr::Block(_, l)
            | Expr::List(_, l)
            | Expr::Range(_, _, l)
            | Expr::Bin(_, _, _, l)
            | Expr::Neg(_, l)
            | Expr::Not(_, l)
            | Expr::Ternary(_, _, _, l)
            | Expr::PreInc(_, _, l)
            | Expr::PostInc(_, _, l)
            | Expr::Assign(_, _, _, l) => *l,
        }
    }
}

#[derive(Debug, Clone)]
struct MyDecl {
    line: usize,
    scalars: Vec<String>,
    arrays: Vec<String>,
    /// Deklarasi memakai kurung `my (...)` = konteks list.
    paren: bool,
    init: Option<Expr>,
}

#[derive(Debug, Clone)]
enum ForInit {
    Expr(Expr),
    My(MyDecl),
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
enum Stmt {
    Expr(Expr),
    My(MyDecl),
    If {
        line: usize,
        cond: Expr,
        then: Vec<Stmt>,
        elifs: Vec<(Expr, Vec<Stmt>)>,
        else_: Option<Vec<Stmt>>,
    },
    While {
        line: usize,
        cond: Expr,
        body: Vec<Stmt>,
        negate: bool, // until
    },
    ForC {
        line: usize,
        init: Option<ForInit>,
        cond: Option<Expr>,
        step: Option<Expr>,
        body: Vec<Stmt>,
    },
    Foreach {
        line: usize,
        var: Option<String>,
        list: Expr,
        body: Vec<Stmt>,
    },
    Return(Option<Expr>, usize),
    Last(usize),
    Next(usize),
    Block(Vec<Stmt>, usize),
}

#[derive(Clone)]
struct Sub {
    name: String,
    body: Vec<Stmt>,
    /// Baris deklarasi (disimpan untuk diagnosa).
    _line: usize,
}

struct Program {
    subs: HashMap<String, Sub>,
    body: Vec<Stmt>,
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

struct Parser {
    toks: Vec<Token>,
    pos: usize,
    /// Statement terakhir berakhiran blok `}` — tidak butuh ';' setelahnya.
    last_block_form: bool,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.toks.get(self.pos)
    }
    fn line(&self) -> usize {
        self.peek().map(|t| t.line).unwrap_or(0)
    }
    fn next(&mut self) -> Option<Token> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }
    fn err(&self, msg: impl Into<String>) -> LangError {
        err(msg, self.line())
    }
    fn at_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Token { tok: Tok::Sym(x), .. }) if x == s)
    }
    fn at_kw(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Token { tok: Tok::Kw(k), .. }) if *k == s)
    }
    fn eat_sym(&mut self, s: &str) -> bool {
        if self.at_sym(s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn eat_kw(&mut self, s: &str) -> bool {
        if self.at_kw(s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn expect_sym(&mut self, s: &str, ctx: &str) -> Result<(), LangError> {
        if self.eat_sym(s) {
            Ok(())
        } else {
            Err(self.err(format!("expected '{s}' {ctx}")))
        }
    }

    fn parse_program(&mut self) -> Result<Program, LangError> {
        let mut subs = HashMap::new();
        let mut body = Vec::new();
        loop {
            match self.peek() {
                None => break,
                Some(Token { tok: Tok::Kw(k), .. }) if *k == "use" || *k == "our" => {
                    self.parse_use()?;
                }
                Some(Token { tok: Tok::Kw(k), .. }) if *k == "sub" => {
                    let (name, s) = self.parse_sub()?;
                    subs.insert(name, s);
                }
                Some(Token {
                    tok: Tok::Sym(s), ..
                }) if s == ";" => {
                    self.pos += 1; // statement kosong
                }
                _ => {
                    body.push(self.parse_stmt()?);
                    // ';' wajib, kecuali statement berakhiran blok `}` /
                    // sebelum '}' / di akhir program (aturan Perl)
                    if !self.eat_sym(";")
                        && !self.last_block_form
                        && !self.at_sym("}")
                        && self.peek().is_some()
                    {
                        return Err(self.err("expected ';' setelah statement"));
                    }
                }
            }
        }
        Ok(Program { subs, body })
    }

    /// `use strict;` / `use warnings;` / `use List::Util qw(...)` — diabaikan.
    fn parse_use(&mut self) -> Result<(), LangError> {
        self.pos += 1; // use
        while !self.eat_sym(";") {
            if self.next().is_none() {
                return Err(self.err("expected ';' setelah 'use'"));
            }
        }
        Ok(())
    }

    fn parse_sub(&mut self) -> Result<(String, Sub), LangError> {
        let line = self.line();
        self.pos += 1; // sub
        let name = match self.next() {
            Some(Token {
                tok: Tok::Ident(n), ..
            }) => n,
            _ => return Err(self.err("expected nama sub setelah 'sub'")),
        };
        if self.at_sym("(") {
            // signature eksperimen: sub f($x, $y) { } -> abaikan params
            return Err(self.err("signature parameter sub tidak didukung (pakai @_)"));
        }
        let body = self.parse_block()?;
        // opsional ';' setelah deklarasi sub
        self.eat_sym(";");
        Ok((
            name.clone(),
            Sub {
                name,
                body,
                _line: line,
            },
        ))
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, LangError> {
        let line = self.line();
        if !self.eat_sym("{") {
            return Err(self.err("expected '{'"));
        }
        let mut stmts = Vec::new();
        loop {
            match self.peek() {
                None => return Err(self.err("expected '}' (block tidak ditutup)")),
                Some(Token { tok: Tok::Sym(s), .. }) if s == "}" => {
                    self.pos += 1;
                    break;
                }
                _ => {}
            }
            if self.eat_sym(";") {
                continue;
            }
            stmts.push(self.parse_stmt()?);
            if !self.eat_sym(";") && !self.last_block_form && !self.at_sym("}") {
                return Err(self.err("expected ';' setelah statement dalam block"));
            }
        }
        let _ = line;
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, LangError> {
        let line = self.line();
        self.last_block_form = false;
        if self.eat_kw("my") {
            return self.parse_my(line);
        }
        if self.at_kw("our") {
            self.pos += 1;
            // `our $x;` -> dianggap deklarasi
            return self.parse_my(line);
        }
        if self.eat_kw("if") {
            let s = self.parse_if(line);
            self.last_block_form = true;
            return s;
        }
        if self.eat_kw("unless") {
            let s = self.parse_unless(line);
            self.last_block_form = true;
            return s;
        }
        if self.eat_kw("while") {
            let cond = self.parse_paren_cond()?;
            let body = self.parse_block()?;
            self.last_block_form = true;
            return Ok(Stmt::While {
                line,
                cond,
                body,
                negate: false,
            });
        }
        if self.eat_kw("until") {
            let cond = self.parse_paren_cond()?;
            let body = self.parse_block()?;
            self.last_block_form = true;
            return Ok(Stmt::While {
                line,
                cond,
                body,
                negate: true,
            });
        }
        if self.at_kw("for") || self.at_kw("foreach") {
            let s = self.parse_for(line);
            self.last_block_form = true;
            return s;
        }
        if self.eat_kw("return") {
            let expr = if self.at_sym(";") || self.at_sym("}") {
                None
            } else {
                Some(self.parse_or()?)
            };
            return Ok(Stmt::Return(expr, line));
        }
        if self.eat_kw("last") {
            return Ok(Stmt::Last(line));
        }
        if self.eat_kw("next") {
            return Ok(Stmt::Next(line));
        }
        if self.at_sym("{") {
            let body = self.parse_block()?;
            self.last_block_form = true;
            return Ok(Stmt::Block(body, line));
        }
        // statement-level call tanpa kurung: `push @a, 1;`,
        // `printf "%d", $x;`, `print "hi";`, `sort { } @a;`, `f;`
        if let Some(Token {
            tok: Tok::Ident(name),
            ..
        }) = self.peek()
        {
            let name = name.clone();
            self.pos += 1;
            let args = if self.at_sym("(") {
                self.pos += 1;
                self.parse_call_args()?
            } else if matches!(name.as_str(), "sort" | "map" | "grep") && self.at_sym("{") {
                let block = self.parse_block()?;
                let rest = self.parse_or()?;
                vec![Expr::Block(block, line), rest]
            } else {
                self.parse_print_list()?
            };
            let call = Expr::Call(name, args, line);
            // lanjutkan operator tail: join(",", @a) . "x", dll.
            let e = self
                .parse_mul_rest(call)
                .and_then(|e| self.parse_add_rest(e))
                .and_then(|e| self.parse_cmp_rest(e))
                .and_then(|e| self.parse_range_rest(e))
                .and_then(|e| self.parse_and_rest(e))
                .and_then(|e| self.parse_or_rest(e))?;
            return Ok(Stmt::Expr(e));
        }
        let expr = self.parse_or()?;
        Ok(Stmt::Expr(expr))
    }

    /// Daftar argumen dipisah koma sampai `;` / `}` (untuk statement-call).
    fn parse_print_list(&mut self) -> Result<Vec<Expr>, LangError> {
        let mut out = Vec::new();
        if self.at_sym(";") || self.at_sym("}") {
            return Ok(out);
        }
        loop {
            out.push(self.parse_or()?);
            if self.eat_sym(",") {
                if self.at_sym(";") || self.at_sym("}") {
                    break;
                }
                continue;
            }
            break;
        }
        Ok(out)
    }

    fn parse_my(&mut self, line: usize) -> Result<Stmt, LangError> {
        Ok(Stmt::My(self.parse_my_decl(line)?))
    }

    fn parse_my_decl(&mut self, line: usize) -> Result<MyDecl, LangError> {
        let mut scalars = Vec::new();
        let mut arrays = Vec::new();
        let mut paren = false;
        if self.eat_sym("(") {
            paren = true;
            loop {
                match self.next() {
                    Some(Token { tok: Tok::Var(n), .. }) => scalars.push(n),
                    Some(Token { tok: Tok::Array(n), .. }) => arrays.push(n),
                    Some(Token { tok: Tok::Sym(s), .. }) if s == ")" => break,
                    _ => return Err(self.err("expected '$var' atau '@arr' dalam my (...)")),
                }
                if self.eat_sym(",") {
                    continue;
                }
                self.expect_sym(")", "setelah daftar my")?;
                break;
            }
        } else {
            match self.next() {
                Some(Token { tok: Tok::Var(n), .. }) => scalars.push(n),
                Some(Token { tok: Tok::Array(n), .. }) => arrays.push(n),
                _ => return Err(self.err("expected '$var' atau '@arr' setelah 'my'")),
            }
        }
        let init = if self.eat_sym("=") {
            Some(self.parse_or()?)
        } else {
            None
        };
        Ok(MyDecl {
            line,
            scalars,
            arrays,
            paren,
            init,
        })
    }

    fn parse_paren_cond(&mut self) -> Result<Expr, LangError> {
        self.expect_sym("(", "setelah kondisi")?;
        let cond = self.parse_or()?;
        self.expect_sym(")", "setelah kondisi")?;
        Ok(cond)
    }

    fn parse_if(&mut self, line: usize) -> Result<Stmt, LangError> {
        let cond = self.parse_paren_cond()?;
        let then = self.parse_block()?;
        let mut elifs = Vec::new();
        let mut else_ = None;
        loop {
            if self.eat_kw("elsif") {
                let c = self.parse_paren_cond()?;
                let b = self.parse_block()?;
                elifs.push((c, b));
                continue;
            }
            if self.eat_kw("else") {
                else_ = Some(self.parse_block()?);
            }
            break;
        }
        Ok(Stmt::If {
            line,
            cond,
            then,
            elifs,
            else_,
        })
    }

    fn parse_unless(&mut self, line: usize) -> Result<Stmt, LangError> {
        let cond = self.parse_paren_cond()?;
        let then = self.parse_block()?;
        let mut else_ = None;
        if self.eat_kw("else") {
            else_ = Some(self.parse_block()?);
        }
        Ok(Stmt::If {
            line,
            cond: Expr::Not(Box::new(cond), line),
            then,
            elifs: Vec::new(),
            else_,
        })
    }

    fn parse_for(&mut self, line: usize) -> Result<Stmt, LangError> {
        self.pos += 1; // for / foreach
        // `foreach my $v ( LIST )` — `my` di luar kurung
        if self.at_kw("my") {
            self.pos += 1;
            let var = match self.next() {
                Some(Token { tok: Tok::Var(n), .. }) => n,
                _ => return Err(self.err("expected '$var' setelah 'my' dalam foreach")),
            };
            self.expect_sym("(", "setelah variabel foreach")?;
            let list = self.parse_or()?;
            self.expect_sym(")", "setelah daftar foreach")?;
            let body = self.parse_block()?;
            return Ok(Stmt::Foreach {
                line,
                var: Some(var),
                list,
                body,
            });
        }
        // `for $v ( LIST )`
        if let Some(Token {
            tok: Tok::Var(n), ..
        }) = self.peek()
        {
            let var = n.clone();
            self.pos += 1;
            self.expect_sym("(", "setelah variabel foreach")?;
            let list = self.parse_or()?;
            self.expect_sym(")", "setelah daftar foreach")?;
            let body = self.parse_block()?;
            return Ok(Stmt::Foreach {
                line,
                var: Some(var),
                list,
                body,
            });
        }
        self.expect_sym("(", "setelah 'for'")?;
        // C-style: `(init; cond; step)` — init bisa `my $i = 0`
        if self.at_sym(";") || self.at_kw("my") {
            let init = if self.eat_sym(";") {
                None
            } else if self.eat_kw("my") {
                let my_line = self.line();
                let decl = self.parse_my_decl(my_line)?;
                self.expect_sym(";", "setelah init for")?;
                Some(ForInit::My(decl))
            } else {
                let e = self.parse_or()?;
                self.expect_sym(";", "setelah init for")?;
                Some(ForInit::Expr(e))
            };
            let cond = if self.at_sym(";") {
                self.pos += 1;
                None
            } else {
                let c = self.parse_or()?;
                self.expect_sym(";", "setelah kondisi for")?;
                Some(c)
            };
            let step = if self.at_sym(")") {
                None
            } else {
                Some(self.parse_or()?)
            };
            self.expect_sym(")", "setelah for")?;
            let body = self.parse_block()?;
            return Ok(Stmt::ForC {
                line,
                init,
                cond,
                step,
                body,
            });
        }
        // list-form tanpa var: `for ( LIST ) block` — pakai $_
        let list = self.parse_or()?;
        self.expect_sym(")", "setelah daftar foreach")?;
        let body = self.parse_block()?;
        Ok(Stmt::Foreach {
            line,
            var: Some("_".to_string()),
            list,
            body,
        })
    }

    // ---- ekspresi (precedence climbing) ----

    fn parse_or(&mut self) -> Result<Expr, LangError> {
        let lhs = self.parse_and()?;
        self.parse_or_rest(lhs)
    }

    fn parse_or_rest(&mut self, mut lhs: Expr) -> Result<Expr, LangError> {
        loop {
            let line = self.line();
            let op = if self.eat_kw("or") {
                BinOp::Or
            } else if self.eat_sym("||") {
                BinOp::NumOr
            } else {
                break;
            };
            let rhs = self.parse_and()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs), line);
        }
        // ternary `?:` — lebih rendah dari `||`, lebih tinggi dari assignment
        if self.at_sym("?") {
            let line = self.line();
            self.pos += 1;
            let mid = self.parse_or()?;
            self.expect_sym(":", "setelah '?' (ternary)")?;
            let els = self.parse_or()?;
            lhs = Expr::Ternary(Box::new(lhs), Box::new(mid), Box::new(els), line);
        }
        self.parse_assign_tail(lhs)
    }

    /// Assignment (terendah, kanan-asosiatif): `x = expr`, `x += expr`, ...
    fn parse_assign_tail(&mut self, lhs: Expr) -> Result<Expr, LangError> {
        let line = self.line();
        let op = if self.at_sym("=") {
            AssignOp::Set
        } else if self.at_sym("+=") {
            AssignOp::Add
        } else if self.at_sym("-=") {
            AssignOp::Sub
        } else if self.at_sym("*=") {
            AssignOp::Mul
        } else if self.at_sym("/=") {
            AssignOp::Div
        } else if self.at_sym("%=") {
            AssignOp::Mod
        } else if self.at_sym(".=") {
            AssignOp::Concat
        } else {
            return Ok(lhs);
        };
        let target = self.expr_to_target(&lhs, line)?;
        self.pos += 1; // konsumsi operator
        let rhs = self.parse_or()?;
        Ok(Expr::Assign(target, op, Box::new(rhs), line))
    }

    fn expr_to_target(&self, e: &Expr, line: usize) -> Result<Target, LangError> {
        match e {
            Expr::Var(n, _) => Ok(Target::Var(n.clone())),
            Expr::Array(n, _) => Ok(Target::Array(n.clone())),
            Expr::Elem(a, idx, _) => Ok(Target::Elem(a.clone(), idx.clone())),
            Expr::List(items, _) => {
                let mut ts = Vec::new();
                for it in items {
                    ts.push(self.expr_to_target(it, line)?);
                }
                Ok(Target::List(ts))
            }
            _ => Err(err("target assignment harus lvalue ($var, $a[i], @arr)", line)),
        }
    }

    fn parse_and(&mut self) -> Result<Expr, LangError> {
        let lhs = self.parse_not()?;
        self.parse_and_rest(lhs)
    }

    fn parse_and_rest(&mut self, mut lhs: Expr) -> Result<Expr, LangError> {
        loop {
            let line = self.line();
            let op = if self.eat_kw("and") {
                BinOp::And
            } else if self.eat_sym("&&") {
                BinOp::And
            } else {
                break;
            };
            let rhs = self.parse_not()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs), line);
        }
        Ok(lhs)
    }

    fn parse_not(&mut self) -> Result<Expr, LangError> {
        let line = self.line();
        if self.eat_kw("not") {
            let inner = self.parse_not()?;
            return Ok(Expr::Not(Box::new(inner), line));
        }
        self.parse_cmp()
    }

    fn parse_cmp(&mut self) -> Result<Expr, LangError> {
        let lhs = self.parse_range()?;
        self.parse_cmp_rest(lhs)
    }

    fn parse_cmp_rest(&mut self, lhs: Expr) -> Result<Expr, LangError> {
        let line = self.line();
        let op = match self.peek() {
            Some(Token { tok: Tok::Sym(s), .. }) => match s.as_str() {
                "==" => Some(BinOp::NumEq),
                "!=" => Some(BinOp::NumNe),
                "<" => Some(BinOp::NumLt),
                "<=" => Some(BinOp::NumLe),
                ">" => Some(BinOp::NumGt),
                ">=" => Some(BinOp::NumGe),
                "<=>" => Some(BinOp::Spaceship),
                _ => None,
            },
            Some(Token { tok: Tok::Kw(k), .. }) => match *k {
                "eq" => Some(BinOp::StrEq),
                "ne" => Some(BinOp::StrNe),
                "lt" => Some(BinOp::StrLt),
                "le" => Some(BinOp::StrLe),
                "gt" => Some(BinOp::StrGt),
                "ge" => Some(BinOp::StrGe),
                "cmp" => Some(BinOp::StrCmp),
                _ => None,
            },
            _ => None,
        };
        match op {
            Some(op) => {
                self.pos += 1;
                let rhs = self.parse_range()?;
                Ok(Expr::Bin(op, Box::new(lhs), Box::new(rhs), line))
            }
            None => Ok(lhs),
        }
    }


    fn parse_range(&mut self) -> Result<Expr, LangError> {
        let lhs = self.parse_add()?;
        self.parse_range_rest(lhs)
    }

    fn parse_range_rest(&mut self, lhs: Expr) -> Result<Expr, LangError> {
        if self.at_sym("..") {
            let line = self.line();
            self.pos += 1;
            let rhs = self.parse_add()?;
            return Ok(Expr::Range(Box::new(lhs), Box::new(rhs), line));
        }
        Ok(lhs)
    }

    fn parse_add(&mut self) -> Result<Expr, LangError> {
        let lhs = self.parse_mul()?;
        self.parse_add_rest(lhs)
    }

    fn parse_add_rest(&mut self, mut lhs: Expr) -> Result<Expr, LangError> {
        loop {
            let line = self.line();
            let op = match self.peek() {
                Some(Token { tok: Tok::Sym(s), .. }) => match s.as_str() {
                    "+" => BinOp::Add,
                    "-" => BinOp::Sub,
                    "." => BinOp::Concat,
                    _ => break,
                },
                _ => break,
            };
            self.pos += 1;
            let rhs = self.parse_mul()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs), line);
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self) -> Result<Expr, LangError> {
        let lhs = self.parse_unary()?;
        self.parse_mul_rest(lhs)
    }

    fn parse_mul_rest(&mut self, mut lhs: Expr) -> Result<Expr, LangError> {
        loop {
            let line = self.line();
            let op = match self.peek() {
                Some(Token { tok: Tok::Sym(s), .. }) => match s.as_str() {
                    "*" => BinOp::Mul,
                    "/" => BinOp::Div,
                    "%" => BinOp::Mod,
                    _ => break,
                },
                Some(Token { tok: Tok::Kw(k), .. }) if *k == "x" => BinOp::Repeat,
                _ => break,
            };
            self.pos += 1;
            let rhs = self.parse_unary()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs), line);
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Expr, LangError> {
        let line = self.line();
        if self.eat_sym("-") {
            let inner = self.parse_unary()?;
            return Ok(Expr::Neg(Box::new(inner), line));
        }
        if self.eat_sym("!") {
            let inner = self.parse_unary()?;
            return Ok(Expr::Not(Box::new(inner), line));
        }
        if self.eat_sym("+") {
            return self.parse_unary();
        }
        if self.at_sym("++") || self.at_sym("--") {
            let plus = self.at_sym("++");
            self.pos += 1;
            let target = self.parse_unary()?;
            return Ok(Expr::PreInc(Box::new(target), plus, line));
        }
        self.parse_pow()
    }

    fn parse_pow(&mut self) -> Result<Expr, LangError> {
        let base = self.parse_postfix()?;
        if self.at_sym("**") {
            let line = self.line();
            self.pos += 1;
            let exp = self.parse_unary()?; // kanan-asosiatif
            return Ok(Expr::Bin(BinOp::Pow, Box::new(base), Box::new(exp), line));
        }
        Ok(base)
    }

    fn parse_postfix(&mut self) -> Result<Expr, LangError> {
        let line = self.line();
        let mut e = self.parse_primary()?;
        loop {
            // sigil switch: $a[i] -> elemen array
            if self.at_sym("[") {
                if let Expr::Var(n, _) = e {
                    self.pos += 1;
                    let idx = self.parse_or()?;
                    self.expect_sym("]", "setelah indeks array")?;
                    e = Expr::Elem(n, Box::new(idx), line);
                    continue;
                }
                break;
            }
            if self.at_sym("++") || self.at_sym("--") {
                let line = self.line();
                let plus = self.at_sym("++");
                // hanya lvalue
                let is_lvalue = matches!(
                    e,
                    Expr::Var(..) | Expr::Elem(..) | Expr::Array(..)
                );
                if !is_lvalue {
                    break;
                }
                self.pos += 1;
                e = Expr::PostInc(Box::new(e), plus, line);
                continue;
            }
            break;
        }
        Ok(e)
    }

    fn parse_primary(&mut self) -> Result<Expr, LangError> {
        let t = match self.next() {
            Some(t) => t,
            None => return Err(self.err("expected ekspresi")),
        };
        match t.tok {
            Tok::Int(i) => Ok(Expr::Num(Num::I(i), t.line)),
            Tok::Float(f) => Ok(Expr::Num(Num::F(f), t.line)),
            Tok::Str { raw, interp } => Ok(Expr::Str { raw, interp, line: t.line }),
            Tok::Var(n) => Ok(Expr::Var(n, t.line)),
            Tok::Array(n) => Ok(Expr::Array(n, t.line)),
            Tok::Kw("undef") => Ok(Expr::Undef(t.line)),
            Tok::Sym(s) if s == "(" => {
                if self.eat_sym(")") {
                    return Ok(Expr::List(Vec::new(), t.line));
                }
                let mut items = vec![self.parse_or()?];
                let mut is_list = false;
                while self.eat_sym(",") {
                    is_list = true;
                    if self.at_sym(")") {
                        break;
                    }
                    items.push(self.parse_or()?);
                }
                self.expect_sym(")", "setelah ekspresi dalam kurung")?;
                if is_list {
                    Ok(Expr::List(items, t.line))
                } else {
                    Ok(items.pop().expect("items >= 1"))
                }
            }
            Tok::Sym(s) if s == "[" => {
                // array literal [ ... ] -> list (tanpa reference semantics)
                if self.eat_sym("]") {
                    return Ok(Expr::List(Vec::new(), t.line));
                }
                let mut items = vec![self.parse_or()?];
                while self.eat_sym(",") {
                    if self.at_sym("]") {
                        break;
                    }
                    items.push(self.parse_or()?);
                }
                self.expect_sym("]", "setelah list dalam [ ]")?;
                Ok(Expr::List(items, t.line))
            }
            Tok::Ident(name) => {
                // builtin dengan block: sort/map/grep
                if matches!(name.as_str(), "sort" | "map" | "grep") && self.at_sym("{") {
                    let block = self.parse_block()?;
                    let rest = self.parse_or()?;
                    return Ok(Expr::Call(name, vec![Expr::Block(block, t.line), rest], t.line));
                }
                if self.at_sym("(") {
                    self.pos += 1;
                    let args = self.parse_call_args()?;
                    return Ok(Expr::Call(name, args, t.line));
                }
                // named-unary / zero-arg tanpa kurung: sqrt 2, scalar @a,
                // shift, pop ...
                let can_start_expr = match self.peek().map(|t| &t.tok) {
                    Some(Tok::Int(_) | Tok::Float(_) | Tok::Str { .. } | Tok::Var(_) | Tok::Array(_) | Tok::Ident(_)) => true,
                    Some(Tok::Sym(s)) => s == "(" || s == "[" || s == "-",
                    Some(Tok::Kw("undef")) => true,
                    _ => false,
                };
                if can_start_expr {
                    let arg = self.parse_unary()?;
                    return Ok(Expr::Call(name, vec![arg], t.line));
                }
                Ok(Expr::Call(name, Vec::new(), t.line))
            }
            other => Err(err(
                format!("ekspresi tidak valid (token {other:?})"),
                t.line,
            )),
        }
    }

    fn parse_call_args(&mut self) -> Result<Vec<Expr>, LangError> {
        let mut out = Vec::new();
        if self.eat_sym(")") {
            return Ok(out);
        }
        loop {
            out.push(self.parse_or()?);
            if self.eat_sym(",") {
                if self.at_sym(")") {
                    break;
                }
                continue;
            }
            self.expect_sym(")", "setelah argumen")?;
            break;
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------------------
// Runtime
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct Scope {
    scalars: HashMap<String, Value>,
    arrays: HashMap<String, Vec<Value>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Signal {
    Normal,
    Return,
    Last,
    Next,
}

struct Interp {
    subs: HashMap<String, Rc<Sub>>,
    scopes: Vec<Scope>,
    /// Batas bawah scope untuk sub saat ini (isolasi leksikal sub).
    base: usize,
    out: String,
    depth: usize,
    /// Kedalaman loop aktif (untuk validasi last/next).
    loop_depth: usize,
}

const MAX_DEPTH: usize = 10_000;

impl Interp {
    fn err(&self, msg: impl Into<String>, line: usize) -> LangError {
        err(msg, line)
    }

    fn push_scope(&mut self) {
        self.scopes.push(Scope::default());
    }
    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    // ---- lookup scalar (scope sub sendiri + global) ----
    fn scalar_get(&self, name: &str, line: usize) -> Result<Value, LangError> {
        for s in self.scopes[self.base..].iter().rev() {
            if let Some(v) = s.scalars.get(name) {
                return Ok(v.clone());
            }
        }
        // global scope selalu terlihat (scoping leksikal Pascal/Perl subset)
        if let Some(v) = self.scopes[0].scalars.get(name) {
            return Ok(v.clone());
        }
        Err(self.err(
            format!(
                "Global symbol \"${}\" requires explicit package name (variabel tidak dideklarasikan dengan 'my')",
                name
            ),
            line,
        ))
    }
    fn scalar_set(&mut self, name: &str, v: Value, line: usize) -> Result<(), LangError> {
        for s in self.scopes[self.base..].iter_mut().rev() {
            if s.scalars.contains_key(name) {
                s.scalars.insert(name.to_string(), v);
                return Ok(());
            }
        }
        if let Some(slot) = self.scopes[0].scalars.get_mut(name) {
            *slot = v;
            return Ok(());
        }
        Err(self.err(
            format!("variabel '${name}' tidak dideklarasikan dengan 'my' (strict)"),
            line,
        ))
    }
    fn array_get(&self, name: &str, line: usize) -> Result<Vec<Value>, LangError> {
        for s in self.scopes[self.base..].iter().rev() {
            if let Some(v) = s.arrays.get(name) {
                return Ok(v.clone());
            }
        }
        if let Some(v) = self.scopes[0].arrays.get(name) {
            return Ok(v.clone());
        }
        Err(self.err(
            format!("variabel '@{name}' tidak dideklarasikan dengan 'my' (strict)"),
            line,
        ))
    }
    fn array_get_mut(&mut self, name: &str, line: usize) -> Result<&mut Vec<Value>, LangError> {
        for idx in (self.base..self.scopes.len()).rev() {
            if self.scopes[idx].arrays.contains_key(name) {
                return Ok(self.scopes[idx].arrays.get_mut(name).unwrap());
            }
        }
        if self.scopes[0].arrays.contains_key(name) {
            return Ok(self.scopes[0].arrays.get_mut(name).unwrap());
        }
        Err(self.err(
            format!("variabel '@{name}' tidak dideklarasikan dengan 'my' (strict)"),
            line,
        ))
    }

    // ---- konversi konteks ----
    fn numify(&self, v: &Value, line: usize) -> Result<f64, LangError> {
        Ok(match v {
            Value::Undef => 0.0,
            Value::Num(Num::I(i)) => *i as f64,
            Value::Num(Num::F(f)) => *f,
            Value::Str(s) => leading_num(s),
            Value::List(_) => {
                return Err(self.err("list tidak punya nilai numerik langsung", line))
            }
        })
    }
    fn to_int(&self, v: &Value, line: usize) -> Result<i64, LangError> {
        let f = self.numify(v, line)?;
        Ok(f.trunc() as i64)
    }
    fn to_str(&self, v: &Value) -> String {
        match v {
            Value::Undef => String::new(),
            Value::Num(Num::I(i)) => i.to_string(),
            Value::Num(Num::F(f)) => num_to_string(*f),
            Value::Str(s) => s.clone(),
            Value::List(items) => {
                let parts: Vec<String> = items.iter().map(|v| self.to_str(v)).collect();
                parts.join(" ")
            }
        }
    }
    fn truthy(&self, v: &Value) -> bool {
        match v {
            Value::Undef => false,
            Value::Num(Num::I(i)) => *i != 0,
            Value::Num(Num::F(f)) => *f != 0.0,
            Value::Str(s) => !(s.is_empty() || s == "0"),
            Value::List(items) => !items.is_empty(),
        }
    }

    // ---- evaluasi ----
    fn eval(&mut self, e: &Expr) -> Result<Value, LangError> {
        let line = e.line();
        match e {
            Expr::Num(n, _) => Ok(Value::Num(*n)),
            Expr::Str { raw, interp, .. } => {
                if *interp {
                    self.interpolate(raw, line)
                } else {
                    Ok(Value::Str(unescape_single(raw)))
                }
            }
            Expr::Undef(_) => Ok(Value::Undef),
            Expr::Var(name, _) => self.scalar_get(name, line),
            Expr::Array(name, _) => {
                let items = self.array_get(name, line)?;
                Ok(Value::Num(Num::I(items.len() as i64)))
            }
            Expr::Elem(name, idx, _) => {
                let iv = self.eval(idx)?;
                let i = self.to_int(&iv, line)?;
                let items = self.array_get(name, line)?;
                let n = items.len() as i64;
                let real = if i < 0 { n + i } else { i };
                if real < 0 || real >= n {
                    Ok(Value::Undef)
                } else {
                    Ok(items[real as usize].clone())
                }
            }
            Expr::List(items, _) => {
                // scalar context dari list = nilai terakhir (comma operator)
                let mut last = Value::Undef;
                for it in items {
                    last = self.eval(it)?;
                }
                Ok(last)
            }
            Expr::Range(a, b, _) => {
                let va = self.eval(a)?;
                let vb = self.eval(b)?;
                let _ = self.to_int(&va, line)?;
                let hi = self.to_int(&vb, line)?;
                Ok(Value::Num(Num::I(hi))) // scalar context: nilai akhir
            }
            Expr::Bin(op, a, b, _) => {
                match op {
                    BinOp::And => {
                        let va = self.eval(a)?;
                        if !self.truthy(&va) {
                            return Ok(va);
                        }
                        self.eval(b)
                    }
                    BinOp::Or | BinOp::NumOr => {
                        let va = self.eval(a)?;
                        if self.truthy(&va) {
                            return Ok(va);
                        }
                        self.eval(b)
                    }
                    _ => {
                        let va = self.eval(a)?;
                        let vb = self.eval(b)?;
                        self.binop(*op, va, vb, line)
                    }
                }
            }
            Expr::Neg(inner, _) => {
                let v = self.eval(inner)?;
                match v {
                    Value::Num(Num::I(i)) => Ok(Value::Num(Num::I(
                        i.checked_neg()
                            .ok_or_else(|| self.err("integer overflow pada unary '-'", line))?,
                    ))),
                    other => {
                        let f = self.numify(&other, line)?;
                        Ok(Value::Num(Num::F(-f)))
                    }
                }
            }
            Expr::Not(inner, _) => {
                let v = self.eval(inner)?;
                Ok(Value::Num(Num::I(if self.truthy(&v) { 0 } else { 1 })))
            }
            Expr::Ternary(cond, mid, els, _) => {
                let c = self.eval(cond)?;
                if self.truthy(&c) {
                    self.eval(mid)
                } else {
                    self.eval(els)
                }
            }
            Expr::PreInc(target, plus, _) => {
                let t = self.expr_to_target_rt(target)?;
                let cur = self.eval_target_read(&t)?;
                let one = Value::Num(Num::I(if *plus { 1 } else { -1 }));
                let newv = self.binop(BinOp::Add, cur.clone(), one, line)?;
                self.eval_target_write(&t, newv.clone(), line)?;
                Ok(newv)
            }
            Expr::PostInc(target, plus, _) => {
                let t = self.expr_to_target_rt(target)?;
                let cur = self.eval_target_read(&t)?;
                let one = Value::Num(Num::I(if *plus { 1 } else { -1 }));
                let newv = self.binop(BinOp::Add, cur.clone(), one, line)?;
                self.eval_target_write(&t, newv, line)?;
                Ok(cur)
            }
            Expr::Assign(target, op, rhs, _) => {
                // target array/list membutuhkan konteks list di RHS
                if *op == AssignOp::Set
                    && matches!(target, Target::Array(_) | Target::List(_))
                {
                    let items = self.eval_list(rhs)?;
                    self.do_assign(target, *op, Value::List(items), line)
                } else {
                    let val = self.eval(rhs)?;
                    self.do_assign(target, *op, val, line)
                }
            }
            Expr::Call(name, args, _) => self.call(name, args, line),
            Expr::Block(stmts, _) => {
                let depth = self.scopes.len();
                self.push_scope();
                let r = self.exec_block(stmts);
                while self.scopes.len() > depth {
                    self.pop_scope();
                }
                r.map(|(s, v)| {
                    let _ = s;
                    v.unwrap_or(Value::Undef)
                })
            }
        }
    }

    /// Evaluasi ekspresi dalam konteks list (flattening).
    fn eval_list(&mut self, e: &Expr) -> Result<Vec<Value>, LangError> {
        let line = e.line();
        match e {
            Expr::Array(name, _) => self.array_get(name, line),
            Expr::List(items, _) => {
                let mut out = Vec::new();
                for it in items {
                    out.extend(self.eval_list(it)?);
                }
                Ok(out)
            }
            Expr::Range(a, b, _) => {
                let va = self.eval(a)?;
                let vb = self.eval(b)?;
                let lo = self.to_int(&va, line)?;
                let hi = self.to_int(&vb, line)?;
                let mut out = Vec::new();
                let mut i = lo;
                while i <= hi {
                    out.push(Value::Num(Num::I(i)));
                    i = match i.checked_add(1) {
                        Some(n) => n,
                        None => break,
                    };
                }
                Ok(out)
            }
            Expr::Call(name, args, _) if matches!(name.as_str(), "map" | "grep" | "sort" | "reverse" | "split") => {
                let v = self.call(name, args, line)?;
                match v {
                    Value::List(items) => Ok(items),
                    other => Ok(vec![other]),
                }
            }
            other => {
                let v = self.eval(other)?;
                Ok(vec![v])
            }
        }
    }

    fn binop(&mut self, op: BinOp, a: Value, b: Value, line: usize) -> Result<Value, LangError> {
        use BinOp::*;
        let num_pair = |s: &Interp, a: &Value, b: &Value| -> Result<(f64, f64), LangError> {
            Ok((s.numify(a, line)?, s.numify(b, line)?))
        };
        let str_pair = |s: &Interp, a: &Value, b: &Value| -> (String, String) {
            (s.to_str(a), s.to_str(b))
        };
        match op {
            Add | Sub | Mul | Div => {
                // integer bila kedua sisi integer & operasi aman
                match (&a, &b, op) {
                    (Value::Num(Num::I(x)), Value::Num(Num::I(y)), BinOp::Add) => {
                        let n = x
                            .checked_add(*y)
                            .map(Num::I)
                            .unwrap_or(Num::F(*x as f64 + *y as f64));
                        return Ok(Value::Num(n));
                    }
                    (Value::Num(Num::I(x)), Value::Num(Num::I(y)), BinOp::Sub) => {
                        let n = x
                            .checked_sub(*y)
                            .map(Num::I)
                            .unwrap_or(Num::F(*x as f64 - *y as f64));
                        return Ok(Value::Num(n));
                    }
                    (Value::Num(Num::I(x)), Value::Num(Num::I(y)), BinOp::Mul) => {
                        let n = x
                            .checked_mul(*y)
                            .map(Num::I)
                            .unwrap_or(Num::F(*x as f64 * *y as f64));
                        return Ok(Value::Num(n));
                    }
                    _ => {}
                }
                let (x, y) = num_pair(self, &a, &b)?;
                Ok(Value::Num(Num::F(match op {
                    Add => x + y,
                    Sub => x - y,
                    Mul => x * y,
                    Div => x / y, // 1/0 -> inf (dokumentasi di header)
                    _ => unreachable!(),
                })))
            }
            Mod => {
                let x = self.to_int(&a, line)?;
                let y = self.to_int(&b, line)?;
                if y == 0 {
                    return Err(self.err("modulus dengan nol (x % 0)", line));
                }
                let mut r = x % y;
                if r != 0 && (r < 0) != (y < 0) {
                    r += y;
                }
                Ok(Value::Num(Num::I(r)))
            }
            Pow => match (&a, &b) {
                (Value::Num(Num::I(x)), Value::Num(Num::I(y))) => {
                    if *y >= 0 && *y <= 62 {
                        if let Some(p) = x.checked_pow(*y as u32) {
                            return Ok(Value::Num(Num::I(p)));
                        }
                    }
                    let f = (self.numify(&a, line)?).powf(self.numify(&b, line)?);
                    Ok(Value::Num(Num::F(f)))
                }
                _ => {
                    let f = (self.numify(&a, line)?).powf(self.numify(&b, line)?);
                    Ok(Value::Num(Num::F(f)))
                }
            },
            Repeat => {
                let s = self.to_str(&a);
                let n = self.to_int(&b, line)?;
                if n < 0 {
                    return Err(self.err("repetisi 'x' dengan hitungan negatif", line));
                }
                Ok(Value::Str(s.repeat(n as usize)))
            }
            Concat => {
                let (x, y) = str_pair(self, &a, &b);
                Ok(Value::Str(x + &y))
            }
            NumEq | NumNe | NumLt | NumLe | NumGt | NumGe => {
                let (x, y) = num_pair(self, &a, &b)?;
                let res = match op {
                    NumEq => x == y,
                    NumNe => x != y,
                    NumLt => x < y,
                    NumLe => x <= y,
                    NumGt => x > y,
                    NumGe => x >= y,
                    _ => unreachable!(),
                };
                Ok(Value::Num(Num::I(if res { 1 } else { 0 })))
            }
            Spaceship | StrCmp => {
                let ord = if op == Spaceship {
                    let (x, y) = num_pair(self, &a, &b)?;
                    x.partial_cmp(&y)
                        .unwrap_or(std::cmp::Ordering::Equal)
                } else {
                    let (x, y) = str_pair(self, &a, &b);
                    x.cmp(&y)
                };
                Ok(Value::Num(Num::I(match ord {
                    std::cmp::Ordering::Less => -1,
                    std::cmp::Ordering::Equal => 0,
                    std::cmp::Ordering::Greater => 1,
                })))
            }
            StrEq | StrNe | StrLt | StrLe | StrGt | StrGe => {
                let (x, y) = str_pair(self, &a, &b);
                let res = match op {
                    StrEq => x == y,
                    StrNe => x != y,
                    StrLt => x < y,
                    StrLe => x <= y,
                    StrGt => x > y,
                    StrGe => x >= y,
                    _ => unreachable!(),
                };
                Ok(Value::Num(Num::I(if res { 1 } else { 0 })))
            }
            And | Or | NumOr => unreachable!("short-circuit ditangani di eval"),
        }
    }

    // ---- assignment & inc/dec ----
    /// Konversi ekspresi menjadi lvalue target (runtime).
    fn expr_to_target_rt(&self, e: &Expr) -> Result<Target, LangError> {
        match e {
            Expr::Var(n, _) => Ok(Target::Var(n.clone())),
            Expr::Elem(a, idx, _) => Ok(Target::Elem(a.clone(), idx.clone())),
            Expr::Array(n, _) => Ok(Target::Array(n.clone())),
            other => Err(self.err("operand harus lvalue ($var, $a[i], @arr)", other.line())),
        }
    }

    fn eval_target_read(&mut self, t: &Target) -> Result<Value, LangError> {
        match t {
            Target::Var(n) => self.scalar_get(n, 0),
            Target::Elem(a, idx) => {
                let iv = self.eval(idx)?;
                let i = self.to_int(&iv, 0)?;
                let items = self.array_get(a, 0)?;
                let n = items.len() as i64;
                let real = if i < 0 { n + i } else { i };
                if real < 0 || real >= n {
                    Ok(Value::Undef)
                } else {
                    Ok(items[real as usize].clone())
                }
            }
            Target::Array(n) => {
                let items = self.array_get(n, 0)?;
                Ok(Value::Num(Num::I(items.len() as i64)))
            }
            Target::List(_) => Err(self.err("target list tidak bisa dibaca langsung", 0)),
        }
    }
    fn eval_target_write(&mut self, t: &Target, v: Value, line: usize) -> Result<(), LangError> {
        match t {
            Target::Var(n) => self.scalar_set(n, v, line),
            Target::Elem(a, idx) => {
                let iv = self.eval(idx)?;
                let i = self.to_int(&iv, line)?;
                let items = self.array_get_mut(a, line)?;
                let n = items.len() as i64;
                let real = if i < 0 { n + i } else { i };
                if real < 0 {
                    return Err(self.err("indeks array negatif di luar jangkauan", line));
                }
                let real = real as usize;
                while items.len() <= real {
                    items.push(Value::Undef);
                }
                items[real] = v;
                Ok(())
            }
            Target::Array(n) => {
                let elems = match v {
                    Value::List(items) => items,
                    other => vec![other],
                };
                // replace isi array
                for s in self.scopes[self.base..].iter_mut().rev() {
                    if s.arrays.contains_key(n) {
                        s.arrays.insert(n.to_string(), elems);
                        return Ok(());
                    }
                }
                if self.scopes[0].arrays.contains_key(n) {
                    self.scopes[0].arrays.insert(n.to_string(), elems);
                    return Ok(());
                }
                Err(self.err(
                    format!("variabel '@{n}' tidak dideklarasikan dengan 'my' (strict)"),
                    line,
                ))
            }
            Target::List(_) => Err(self.err("target list tidak bisa ditulis langsung", line)),
        }
    }

    fn do_assign(
        &mut self,
        target: &Target,
        op: AssignOp,
        val: Value,
        line: usize,
    ) -> Result<Value, LangError> {
        match (target, op) {
            (Target::List(targets), _) => {
                let mut elems = match val {
                    Value::List(items) => items,
                    other => vec![other],
                };
                elems.reverse();
                for t in targets {
                    match t {
                        Target::Array(n) => {
                            let mut rest = Vec::new();
                            while let Some(e) = elems.pop() {
                                rest.push(e);
                            }
                            self.eval_target_write(&Target::Array(n.clone()), Value::List(rest), line)?;
                        }
                        t => {
                            let v = elems.pop().unwrap_or(Value::Undef);
                            self.eval_target_write(t, v, line)?;
                        }
                    }
                }
                Ok(Value::Undef)
            }
            (Target::Array(n), AssignOp::Set) => {
                self.eval_target_write(target, val, line)?;
                let items = self.array_get(n, line)?;
                Ok(Value::Num(Num::I(items.len() as i64)))
            }
            (Target::Var(n), AssignOp::Set) => {
                let v = match val {
                    Value::List(items) => items.into_iter().last().unwrap_or(Value::Undef),
                    other => other,
                };
                self.scalar_set(n, v.clone(), line)?;
                Ok(v)
            }
            (t, AssignOp::Set) => {
                self.eval_target_write(t, val, line)?;
                Ok(Value::Undef)
            }
            (t, compound) => {
                let cur = self.eval_target_read(t)?;
                let binop = match compound {
                    AssignOp::Add => BinOp::Add,
                    AssignOp::Sub => BinOp::Sub,
                    AssignOp::Mul => BinOp::Mul,
                    AssignOp::Div => BinOp::Div,
                    AssignOp::Mod => BinOp::Mod,
                    AssignOp::Concat => BinOp::Concat,
                    AssignOp::Set => unreachable!(),
                };
                let newv = self.binop(binop, cur, val, line)?;
                self.eval_target_write(t, newv.clone(), line)?;
                Ok(newv)
            }
        }
    }

    // ---- string ----
    fn interpolate(&self, raw: &str, line: usize) -> Result<Value, LangError> {
        let chars: Vec<char> = raw.chars().collect();
        let mut out = String::new();
        let mut i = 0usize;
        while i < chars.len() {
            let c = chars[i];
            if c == '\\' && i + 1 < chars.len() {
                let n = chars[i + 1];
                let rep = match n {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    '0' => '\0',
                    '\\' => '\\',
                    '"' => '"',
                    '$' => '$',
                    '@' => '@',
                    other => {
                        out.push('\\');
                        other
                    }
                };
                out.push(rep);
                i += 2;
                continue;
            }
            if c == '$' {
                // interpolasi $var sederhana
                let mut j = i + 1;
                let mut name = String::new();
                if j < chars.len() && (chars[j].is_ascii_alphabetic() || chars[j] == '_') {
                    while j < chars.len()
                        && (chars[j].is_ascii_alphanumeric() || chars[j] == '_')
                    {
                        name.push(chars[j]);
                        j += 1;
                    }
                }
                if !name.is_empty() {
                    let v = self.scalar_get(&name, line)?;
                    out.push_str(&self.to_str(&v));
                    i = j;
                    continue;
                }
            }
            out.push(c);
            i += 1;
        }
        Ok(Value::Str(out))
    }

    // ---- statement ----
    fn exec_block(&mut self, stmts: &[Stmt]) -> Result<(Signal, Option<Value>), LangError> {
        let mut last: Option<Value> = None;
        for s in stmts {
            match self.exec_stmt(s)? {
                (Signal::Normal, v) => {
                    if v.is_some() {
                        last = v;
                    }
                }
                (sig, v) => return Ok((sig, v.or(last))),
            }
        }
        Ok((Signal::Normal, last))
    }

    fn exec_stmt(&mut self, s: &Stmt) -> Result<(Signal, Option<Value>), LangError> {
        match s {
            Stmt::Expr(e) => {
                let v = self.eval(e)?;
                Ok((Signal::Normal, Some(v)))
            }
            Stmt::My(d) => {
                // Di level milik sendiri (program/sub, tanpa blok) `my`
                // mendeklarasikan langsung ke scope teratas supaya terlihat
                // oleh sub lain (global). Di dalam blok -> scope baru.
                let at_own_level = self.scopes.len() == self.base + 1;
                if !at_own_level {
                    self.push_scope();
                }
                {
                    let scope = self.scopes.last_mut().expect("scope baru saja di-push");
                    for n in &d.scalars {
                        scope.scalars.insert(n.clone(), Value::Undef);
                    }
                    for n in &d.arrays {
                        scope.arrays.insert(n.clone(), Vec::new());
                    }
                }
                if let Some(e) = &d.init {
                    if !d.paren && d.arrays.is_empty() && d.scalars.len() == 1 {
                        // `my $n = @a;` -> konteks skalar (count)
                        let v = self.eval(e)?;
                        self.do_assign(
                            &Target::Var(d.scalars[0].clone()),
                            AssignOp::Set,
                            v,
                            d.line,
                        )?;
                    } else {
                        // konteks list (destructuring / @a)
                        let items = self.eval_list(e)?;
                        let targets: Vec<Target> = d
                            .scalars
                            .iter()
                            .map(|n| Target::Var(n.clone()))
                            .chain(d.arrays.iter().map(|n| Target::Array(n.clone())))
                            .collect();
                        self.do_assign(
                            &Target::List(targets),
                            AssignOp::Set,
                            Value::List(items),
                            d.line,
                        )?;
                    }
                }
                // scope `my` hidup sampai blok berakhir (di-pop exec_scoped)
                Ok((Signal::Normal, None))
            }
            Stmt::If {
                cond,
                then,
                elifs,
                else_,
                ..
            } => {
                let c = self.eval(cond)?;
                if self.truthy(&c) {
                    return self.exec_scoped(then);
                }
                for (ec, eb) in elifs {
                    let v = self.eval(ec)?;
                    if self.truthy(&v) {
                        return self.exec_scoped(eb);
                    }
                }
                if let Some(eb) = else_ {
                    return self.exec_scoped(eb);
                }
                Ok((Signal::Normal, None))
            }
            Stmt::While {
                cond,
                body,
                negate,
                ..
            } => {
                self.loop_depth += 1;
                loop {
                    let c = self.eval(cond)?;
                    let t = self.truthy(&c);
                    let go = if *negate { !t } else { t };
                    if !go {
                        break;
                    }
                    let (sig, _) = self.exec_scoped(body)?;
                    match sig {
                        Signal::Last => break,
                        Signal::Return => return Ok((Signal::Return, None)),
                        _ => {}
                    }
                }
                self.loop_depth -= 1;
                Ok((Signal::Normal, None))
            }
            Stmt::ForC {
                init,
                cond,
                step,
                body,
                ..
            } => {
                let depth0 = self.scopes.len();
                // scope khusus loop: `my` pada init tidak bocor ke luar
                self.push_scope();
                match init {
                    Some(ForInit::My(d)) => {
                        self.exec_stmt(&Stmt::My(d.clone()))?;
                    }
                    Some(ForInit::Expr(e)) => {
                        self.eval(e)?;
                    }
                    None => {}
                }
                let mut sig_out = Signal::Normal;
                self.loop_depth += 1;
                loop {
                    let go = match cond {
                        Some(c) => {
                            let cv = self.eval(c)?;
                            self.truthy(&cv)
                        }
                        None => true,
                    };
                    if !go {
                        break;
                    }
                    let (sig, _) = self.exec_block(body)?;
                    match sig {
                        Signal::Last => break,
                        Signal::Return => {
                            sig_out = Signal::Return;
                            break;
                        }
                        _ => {}
                    }
                    if let Some(st) = step {
                        self.eval(st)?;
                    }
                }
                self.loop_depth -= 1;
                while self.scopes.len() > depth0 {
                    self.pop_scope();
                }
                Ok((sig_out, None))
            }
            Stmt::Foreach { var, list, body, .. } => {
                let items = self.eval_list(list)?;
                self.push_scope();
                if let Some(v) = var {
                    if let Some(scope) = self.scopes.last_mut() {
                        scope.scalars.insert(v.clone(), Value::Undef);
                    }
                }
                let mut sig_out = Signal::Normal;
                self.loop_depth += 1;
                for it in items {
                    if let Some(v) = var {
                        if let Some(scope) = self.scopes.last_mut() {
                            scope.scalars.insert(v.clone(), it.clone());
                        }
                    }
                    let (sig, _) = self.exec_block(body)?;
                    match sig {
                        Signal::Last => break,
                        Signal::Return => {
                            sig_out = Signal::Return;
                            break;
                        }
                        Signal::Next => continue,
                        _ => {}
                    }
                }
                self.loop_depth -= 1;
                self.pop_scope();
                Ok((sig_out, None))
            }
            Stmt::Return(e, _) => {
                let v = match e {
                    Some(e) => Some(self.eval(e)?),
                    None => None,
                };
                Ok((Signal::Return, v))
            }
            Stmt::Last(line) => {
                if self.loop_depth == 0 {
                    Err(self.err("'last' di luar loop", *line))
                } else {
                    Ok((Signal::Last, None))
                }
            }
            Stmt::Next(line) => {
                if self.loop_depth == 0 {
                    Err(self.err("'next' di luar loop", *line))
                } else {
                    Ok((Signal::Next, None))
                }
            }
            Stmt::Block(body, _) => self.exec_scoped(body),
        }
    }

    /// Eksekusi blok dengan scope baru; meneruskan signal Last/Next/Return.
    /// Semua scope yang dibuat di dalam blok (termasuk `my`) di-pop.
    fn exec_scoped(&mut self, stmts: &[Stmt]) -> Result<(Signal, Option<Value>), LangError> {
        let depth = self.scopes.len();
        self.push_scope();
        let r = self.exec_block(stmts);
        while self.scopes.len() > depth {
            self.pop_scope();
        }
        r
    }

    // ---- pemanggilan sub / builtin ----
    fn call(&mut self, name: &str, args: &[Expr], line: usize) -> Result<Value, LangError> {
        // sub user lebih dulu (bisa menimpa nama builtin)
        if let Some(sub) = self.subs.get(name).cloned() {
            return self.call_sub(&sub, args, line);
        }
        self.call_builtin(name, args, line)
    }

    fn call_sub(&mut self, sub: &Sub, args: &[Expr], line: usize) -> Result<Value, LangError> {
        if self.depth >= MAX_DEPTH {
            return Err(self.err(
                format!(
                    "kedalaman rekursi melebihi {} frame (sub '{}')",
                    MAX_DEPTH, sub.name
                ),
                line,
            ));
        }
        // evaluasi argumen (flatten)
        let mut vals = Vec::new();
        for a in args {
            match a {
                Expr::Block(..) => {
                    return Err(self.err(format!("sub '{}' tidak menerima block", sub.name), line))
                }
                _ => vals.extend(self.eval_list(a)?),
            }
        }
        let saved_base = self.base;
        self.base = self.scopes.len();
        self.push_scope();
        let mut scope = Scope::default();
        scope.arrays.insert("_".to_string(), vals);
        scope.scalars.insert("_".to_string(), Value::Undef);
        scope.scalars.insert("a".to_string(), Value::Undef);
        scope.scalars.insert("b".to_string(), Value::Undef);
        self.scopes.push(scope);
        self.depth += 1;
        let result = self.exec_block(&sub.body);
        self.depth -= 1;
        // pop semua scope milik sub ini
        while self.scopes.len() > self.base {
            self.pop_scope();
        }
        self.base = saved_base;
        let (sig, v) = result?;
        match sig {
            Signal::Return => Ok(v.unwrap_or(Value::Undef)),
            _ => Ok(v.unwrap_or(Value::Undef)),
        }
    }

    fn call_builtin(&mut self, name: &str, args: &[Expr], line: usize) -> Result<Value, LangError> {
        // builtins dengan block pertama: sort/map/grep { ... } LIST
        if matches!(name, "sort" | "map" | "grep") && !args.is_empty() {
            if let Expr::Block(body, _) = &args[0] {
                return self.block_builtin(name, body, &args[1], line);
            }
        }
        match name {
            "sort" => {
                let items = self.eval_args_flat(args, line)?;
                let mut items = items;
                items.sort_by(|x, y| self.to_str(x).cmp(&self.to_str(y)));
                Ok(Value::List(items))
            }
            "map" | "grep" => Err(self.err(
                format!("{name} butuh block: {name} {{ ... }} list"),
                line,
            )),
            "print" | "printf" => {
                let mut vals = Vec::new();
                for a in args {
                    if matches!(a, Expr::Block(..)) {
                        return Err(self.err(format!("{name} tidak menerima block"), line));
                    }
                    vals.extend(self.eval_list(a)?);
                }
                let mut s = String::new();
                if name == "printf" {
                    if vals.is_empty() {
                        return Err(self.err("printf butuh format", line));
                    }
                    let fmt = self.to_str(&vals.remove(0));
                    s.push_str(&self.sprintf(&fmt, &vals, line)?);
                } else {
                    for v in &vals {
                        s.push_str(&self.to_str(v));
                    }
                }
                self.out.push_str(&s);
                Ok(Value::Num(Num::I(1)))
            }
            "sprintf" => {
                let mut vals = self.eval_args_flat(args, line)?;
                if vals.is_empty() {
                    return Err(self.err("sprintf butuh format", line));
                }
                let fmt = self.to_str(&vals.remove(0));
                Ok(Value::Str(self.sprintf(&fmt, &vals, line)?))
            }
            "sqrt" => {
                let x = self.num_arg1(args, line)?;
                Ok(Value::Num(Num::F(x.sqrt())))
            }
            "abs" => {
                let v = self.single_arg(args, line)?;
                match v {
                    Value::Num(Num::I(i)) => Ok(Value::Num(Num::I(
                        i.checked_abs()
                            .ok_or_else(|| self.err("integer overflow pada abs", line))?,
                    ))),
                    other => {
                        let f = self.numify(&other, line)?;
                        Ok(Value::Num(Num::F(f.abs())))
                    }
                }
            }
            "int" => {
                let x = self.num_arg1(args, line)?;
                Ok(Value::Num(Num::I(x.trunc() as i64)))
            }
            "length" => {
                let v = self.single_arg(args, line)?;
                Ok(Value::Num(Num::I(self.to_str(&v).chars().count() as i64)))
            }
            "lc" => {
                let v = self.single_arg(args, line)?;
                Ok(Value::Str(self.to_str(&v).to_lowercase()))
            }
            "uc" => {
                let v = self.single_arg(args, line)?;
                Ok(Value::Str(self.to_str(&v).to_uppercase()))
            }
            "substr" => {
                // substr(s, offset[, len]) — per karakter; offset negatif
                // dihitung dari akhir; di luar jangkauan -> undef (gaya Perl)
                let mut vals = self.eval_args_flat(args, line)?;
                if vals.len() < 2 || vals.len() > 3 {
                    return Err(self.err("substr butuh (string, offset[, panjang])", line));
                }
                let s: Vec<char> = self.to_str(&vals.remove(0)).chars().collect();
                let off = self.to_int(&vals.remove(0), line)?;
                let n = s.len() as i64;
                let start = if off < 0 { n + off } else { off };
                if start < 0 || start > n {
                    return Ok(Value::Undef);
                }
                let start = start as usize;
                let end = match vals.first() {
                    None => n as usize,
                    Some(v) => {
                        let len = self.to_int(v, line)?;
                        // len negatif: buang sebanyak itu dari akhir string
                        let end = if len < 0 {
                            (n + len).max(start as i64)
                        } else {
                            start as i64 + len
                        };
                        end.min(n).max(start as i64) as usize
                    }
                };
                Ok(Value::Str(s[start..end].iter().collect()))
            }
            "index" => {
                // index(haystack, needle[, pos]) — posisi kemunculan pertama,
                // -1 bila tidak ketemu; posisi negatif diperlakukan 0
                let mut vals = self.eval_args_flat(args, line)?;
                if vals.len() < 2 || vals.len() > 3 {
                    return Err(self.err("index butuh (string, substring[, posisi])", line));
                }
                let hay: Vec<char> = self.to_str(&vals.remove(0)).chars().collect();
                let needle: Vec<char> = self.to_str(&vals.remove(0)).chars().collect();
                let start = match vals.first() {
                    Some(v) => self.to_int(v, line)?.max(0) as usize,
                    None => 0,
                };
                let mut found = -1i64;
                if start <= hay.len() && needle.len() <= hay.len() {
                    for i in start..=(hay.len() - needle.len()) {
                        if hay[i..i + needle.len()] == needle[..] {
                            found = i as i64;
                            break;
                        }
                    }
                }
                Ok(Value::Num(Num::I(found)))
            }
            "defined" => {
                if args.len() != 1 {
                    return Err(self.err("defined butuh 1 argumen", line));
                }
                let v = self.eval(&args[0])?;
                Ok(Value::Num(Num::I(if matches!(v, Value::Undef) { 0 } else { 1 })))
            }
            "join" => {
                let mut vals = self.eval_args_flat(args, line)?;
                if vals.is_empty() {
                    return Ok(Value::Str(String::new()));
                }
                let sep = self.to_str(&vals.remove(0));
                let parts: Vec<String> = vals.iter().map(|v| self.to_str(v)).collect();
                Ok(Value::Str(parts.join(&sep)))
            }
            "split" => {
                let mut vals = self.eval_args_flat(args, line)?;
                if vals.len() < 2 {
                    return Err(self.err("split butuh (pola, string)", line));
                }
                let pat = self.to_str(&vals.remove(0));
                let s = self.to_str(&vals.remove(0));
                // separator literal; " " = whitespace (kasus khusus Perl),
                // "" = per karakter
                let parts: Vec<Value> = if pat == " " {
                    s.split_whitespace()
                        .map(|p| Value::Str(p.to_string()))
                        .collect()
                } else if pat.is_empty() {
                    s.chars().map(|c| Value::Str(c.to_string())).collect()
                } else {
                    s.split(pat.as_str())
                        .map(|p| Value::Str(p.to_string()))
                        .collect()
                };
                Ok(Value::List(parts))
            }
            "push" | "unshift" => {
                if args.is_empty() {
                    return Err(self.err(format!("{name} butuh array"), line));
                }
                let arr_name = match &args[0] {
                    Expr::Array(n, _) => n.clone(),
                    _ => {
                        return Err(self.err(
                            format!("argumen pertama {name} harus @array"),
                            line,
                        ))
                    }
                };
                let mut vals = Vec::new();
                for a in &args[1..] {
                    vals.extend(self.eval_list(a)?);
                }
                let items = self.array_get_mut(&arr_name, line)?;
                if name == "push" {
                    items.extend(vals);
                } else {
                    for (k, v) in vals.into_iter().enumerate() {
                        items.insert(k, v);
                    }
                }
                let n = items.len() as i64;
                Ok(Value::Num(Num::I(n)))
            }
            "pop" | "shift" => {
                if args.is_empty() {
                    return Err(self.err(format!("{name} butuh array"), line));
                }
                let arr_name = match &args[0] {
                    Expr::Array(n, _) => n.clone(),
                    _ => {
                        return Err(self.err(
                            format!("argumen {name} harus @array"),
                            line,
                        ))
                    }
                };
                let items = self.array_get_mut(&arr_name, line)?;
                if items.is_empty() {
                    Ok(Value::Undef)
                } else if name == "pop" {
                    Ok(items.pop().expect("tidak kosong"))
                } else {
                    Ok(items.remove(0))
                }
            }
            "scalar" => {
                if args.len() != 1 {
                    return Err(self.err("scalar butuh 1 argumen", line));
                }
                self.eval(&args[0])
            }
            "reverse" => {
                if args.len() == 1 && !matches!(args[0], Expr::Array(..) | Expr::List(..) | Expr::Range(..)) {
                    let v = self.eval(&args[0])?;
                    match v {
                        Value::Str(s) => Ok(Value::Str(s.chars().rev().collect())),
                        Value::List(items) => {
                            let mut items = items;
                            items.reverse();
                            Ok(Value::List(items))
                        }
                        other => Ok(other),
                    }
                } else {
                    let mut items = self.eval_args_flat(args, line)?;
                    items.reverse();
                    Ok(Value::List(items))
                }
            }
            "undef" => Ok(Value::Undef),
            _ => Err(self.err(
                format!("fungsi builtin tidak dikenal: '{name}'"),
                line,
            )),
        }
    }

    fn eval_args_flat(&mut self, args: &[Expr], line: usize) -> Result<Vec<Value>, LangError> {
        let mut out = Vec::new();
        for a in args {
            match a {
                Expr::Block(..) => {
                    return Err(self.err("builtin tidak menerima block di sini", line))
                }
                _ => out.extend(self.eval_list(a)?),
            }
        }
        Ok(out)
    }

    fn single_arg(&mut self, args: &[Expr], line: usize) -> Result<Value, LangError> {
        if args.len() != 1 {
            return Err(self.err("butuh tepat 1 argumen", line));
        }
        self.eval(&args[0])
    }
    fn num_arg1(&mut self, args: &[Expr], line: usize) -> Result<f64, LangError> {
        let v = self.single_arg(args, line)?;
        self.numify(&v, line)
    }

    /// sort/map/grep dengan block.
    fn block_builtin(
        &mut self,
        name: &str,
        body: &[Stmt],
        list: &Expr,
        line: usize,
    ) -> Result<Value, LangError> {
        let items = self.eval_list(list)?;
        match name {
            "sort" => {
                // comparator: bind $a / $b; sort stabil
                let mut keyed = items;
                let mut result_err: Option<LangError> = None;
                keyed.sort_by(|x, y| {
                    if result_err.is_some() {
                        return std::cmp::Ordering::Equal;
                    }
                    match self.with_ab(x, y, body, line) {
                        Ok(v) => {
                            let f = match &v {
                                Value::Num(Num::I(i)) => *i as f64,
                                Value::Num(Num::F(f)) => *f,
                                other => match self.numify(other, line) {
                                    Ok(f) => f,
                                    Err(e) => {
                                        result_err = Some(e);
                                        0.0
                                    }
                                },
                            };
                            f.partial_cmp(&0.0)
                                .unwrap_or(std::cmp::Ordering::Equal)
                        }
                        Err(e) => {
                            result_err = Some(e);
                            std::cmp::Ordering::Equal
                        }
                    }
                });
                if let Some(e) = result_err {
                    return Err(e);
                }
                Ok(Value::List(keyed))
            }
            "map" | "grep" => {
                let mut out = Vec::new();
                for it in items {
                    let v = self.with_dollar(&it, body, line)?;
                    if name == "map" {
                        match v {
                            Value::List(vs) => out.extend(vs),
                            Value::Undef => {}
                            other => out.push(other),
                        }
                    } else if self.truthy(&v) {
                        out.push(it);
                    }
                }
                Ok(Value::List(out))
            }
            _ => unreachable!(),
        }
    }

    /// Jalankan block body dengan $_ = it (untuk map/grep).
    fn with_dollar(&mut self, it: &Value, body: &[Stmt], _line: usize) -> Result<Value, LangError> {
        let saved_base = self.base;
        self.base = self.scopes.len();
        self.push_scope();
        let mut scope = Scope::default();
        scope.scalars.insert("_".to_string(), it.clone());
        scope.scalars.insert("a".to_string(), Value::Undef);
        scope.scalars.insert("b".to_string(), Value::Undef);
        scope.arrays.insert("_".to_string(), Vec::new());
        self.scopes.push(scope);
        let r = self.exec_block(body);
        while self.scopes.len() > self.base {
            self.pop_scope();
        }
        self.base = saved_base;
        let (sig, v) = r?;
        match sig {
            Signal::Return => Ok(v.unwrap_or(Value::Undef)),
            _ => Ok(v.unwrap_or(Value::Undef)),
        }
    }

    /// Jalankan block comparator dengan $a / $b ter-bind (untuk sort).
    fn with_ab(
        &mut self,
        a: &Value,
        b: &Value,
        body: &[Stmt],
        line: usize,
    ) -> Result<Value, LangError> {
        let saved_base = self.base;
        self.base = self.scopes.len();
        self.push_scope();
        let mut scope = Scope::default();
        scope.scalars.insert("_".to_string(), Value::Undef);
        scope.scalars.insert("a".to_string(), a.clone());
        scope.scalars.insert("b".to_string(), b.clone());
        scope.arrays.insert("_".to_string(), Vec::new());
        self.scopes.push(scope);
        let r = self.exec_block(body);
        while self.scopes.len() > self.base {
            self.pop_scope();
        }
        self.base = saved_base;
        let _ = line;
        let (sig, v) = r?;
        match sig {
            Signal::Return => Ok(v.unwrap_or(Value::Undef)),
            _ => Ok(v.unwrap_or(Value::Undef)),
        }
    }

    // ---- sprintf ----
    fn sprintf(&mut self, fmt: &str, args: &[Value], line: usize) -> Result<String, LangError> {
        let mut out = String::new();
        let chars: Vec<char> = fmt.chars().collect();
        let mut i = 0usize;
        let mut argi = 0usize;
        while i < chars.len() {
            let c = chars[i];
            if c != '%' {
                out.push(c);
                i += 1;
                continue;
            }
            i += 1;
            if i < chars.len() && chars[i] == '%' {
                out.push('%');
                i += 1;
                continue;
            }
            // flags
            let mut left = false;
            let mut zero = false;
            let mut plus = false;
            let mut space = false;
            while i < chars.len()
                && matches!(chars[i], '-' | '0' | '+' | ' ')
            {
                match chars[i] {
                    '-' => left = true,
                    '0' => zero = true,
                    '+' => plus = true,
                    ' ' => space = true,
                    _ => {}
                }
                i += 1;
            }
            // width
            let mut width: Option<usize> = None;
            if i < chars.len() && chars[i] == '*' {
                if argi >= args.len() {
                    return Err(self.err("sprintf: '*' butuh argumen lebar", line));
                }
                let w = self.to_int(&args[argi], line)?;
                argi += 1;
                i += 1;
                if w < 0 {
                    left = true;
                }
                width = Some(w.unsigned_abs() as usize);
            } else {
                let mut w = 0usize;
                let mut has = false;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    w = w * 10 + (chars[i] as usize - '0' as usize);
                    has = true;
                    i += 1;
                }
                if has {
                    width = Some(w);
                }
            }
            // precision
            let mut prec: Option<usize> = None;
            if i < chars.len() && chars[i] == '.' {
                i += 1;
                let mut p = 0usize;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    p = p * 10 + (chars[i] as usize - '0' as usize);
                    i += 1;
                }
                prec = Some(p);
            }
            if i >= chars.len() {
                return Err(self.err("sprintf: format menggantung di akhir", line));
            }
            let conv = chars[i];
            i += 1;
            if argi >= args.len() {
                return Err(self.err(
                    format!("sprintf: kekurangan argumen untuk '%{conv}'"),
                    line,
                ));
            }
            let arg = &args[argi];
            argi += 1;
            let piece = match conv {
                'd' | 'i' | 'u' => {
                    let n = self.to_int(arg, line)?;
                    let neg = n < 0;
                    let mut digits = n.unsigned_abs().to_string();
                    if let Some(p) = prec {
                        if digits.len() < p {
                            digits = format!("{}{}", "0".repeat(p - digits.len()), digits);
                        }
                    }
                    let sign = if neg {
                        "-"
                    } else if plus {
                        "+"
                    } else if space {
                        " "
                    } else {
                        ""
                    };
                    let body = format!("{sign}{digits}");
                    if let Some(w) = width {
                        if body.chars().count() < w {
                            if left {
                                format!("{body}{}", " ".repeat(w - body.chars().count()))
                            } else if zero && prec.is_none() {
                                let pad = "0".repeat(w - body.chars().count());
                                if neg {
                                    format!("-{pad}{digits}")
                                } else {
                                    format!("{sign}{pad}{digits}")
                                }
                            } else {
                                format!("{}{body}", " ".repeat(w - body.chars().count()))
                            }
                        } else {
                            body
                        }
                    } else {
                        body
                    }
                }
                'f' => {
                    let p = prec.unwrap_or(6);
                    let x = self.numify(arg, line)?;
                    let s = format!("{:.*}", p, x);
                    pad_str(&s, width, left, zero, plus, space)
                }
                'e' | 'E' => {
                    let p = prec.unwrap_or(6);
                    let x = self.numify(arg, line)?;
                    let s = format!("{x:.p$e}", p = p);
                    let s = if conv == 'E' { s.to_uppercase() } else { s };
                    pad_str(&s, width, left, false, false, false)
                }
                'g' | 'G' => {
                    let x = self.numify(arg, line)?;
                    let s = format!("{x}");
                    pad_str(&s, width, left, false, false, false)
                }
                's' => {
                    let s = self.to_str(arg);
                    let s = match prec {
                        Some(p) => s.chars().take(p).collect::<String>(),
                        None => s,
                    };
                    pad_str(&s, width, left, false, false, false)
                }
                'x' => {
                    let n = self.to_int(arg, line)?;
                    pad_str(&format!("{n:x}"), width, left, zero, false, false)
                }
                'o' => {
                    let n = self.to_int(arg, line)?;
                    pad_str(&format!("{n:o}"), width, left, zero, false, false)
                }
                'c' => {
                    let n = self.to_int(arg, line)?;
                    let ch = char::from_u32(n as u32)
                        .ok_or_else(|| self.err("sprintf: kode %c tidak valid", line))?;
                    ch.to_string()
                }
                other => {
                    return Err(self.err(
                        format!("sprintf: format tidak valid '%{other}'"),
                        line,
                    ))
                }
            };
            out.push_str(&piece);
        }
        Ok(out)
    }
}

fn pad_str(
    s: &str,
    width: Option<usize>,
    left: bool,
    zero: bool,
    plus: bool,
    space: bool,
) -> String {
    let mut s = s.to_string();
    if plus && !s.starts_with('-') && !s.starts_with('+') {
        s = format!("+{s}");
    } else if space && !s.starts_with('-') && !s.starts_with('+') {
        s = format!(" {s}");
    }
    if let Some(w) = width {
        let len = s.chars().count();
        if len < w {
            if left {
                s.push_str(&" ".repeat(w - len));
            } else if zero {
                // zero pad setelah tanda
                let (sign, rest) = if s.starts_with('-') || s.starts_with('+') {
                    s.split_at(1)
                } else {
                    ("", s.as_str())
                };
                s = format!("{sign}{}{rest}", "0".repeat(w - len));
            } else {
                s = format!("{}{s}", " ".repeat(w - len));
            }
        }
    }
    s
}

fn num_to_string(f: f64) -> String {
    if f.is_nan() {
        "NaN".to_string()
    } else if f.is_infinite() {
        if f > 0.0 {
            "Inf".to_string()
        } else {
            "-Inf".to_string()
        }
    } else if f.fract() == 0.0 && f.abs() < 1e15 {
        format!("{}", f as i64)
    } else {
        format!("{f}")
    }
}

/// Parse angka di awal string (konteks numerik Perl): "3x" -> 3, "abc" -> 0.
fn leading_num(s: &str) -> f64 {
    let t = s.trim_start();
    let b: Vec<char> = t.chars().collect();
    let mut i = 0usize;
    let mut out = String::new();
    if i < b.len() && (b[i] == '+' || b[i] == '-') {
        out.push(b[i]);
        i += 1;
    }
    let mut saw_digit = false;
    while i < b.len() && b[i].is_ascii_digit() {
        out.push(b[i]);
        i += 1;
        saw_digit = true;
    }
    if i < b.len() && b[i] == '.' {
        // '.5' atau '3.14'
        if saw_digit || (i + 1 < b.len() && b[i + 1].is_ascii_digit()) {
            out.push('.');
            i += 1;
            while i < b.len() && b[i].is_ascii_digit() {
                out.push(b[i]);
                i += 1;
                saw_digit = true;
            }
        }
    }
    if saw_digit && i < b.len() && (b[i] == 'e' || b[i] == 'E') {
        let mut j = i + 1;
        let mut exp = String::new();
        if j < b.len() && (b[j] == '+' || b[j] == '-') {
            exp.push(b[j]);
            j += 1;
        }
        let mut ed = false;
        while j < b.len() && b[j].is_ascii_digit() {
            exp.push(b[j]);
            j += 1;
            ed = true;
        }
        if ed {
            out.push('e');
            out.push_str(&exp);
        }
    }
    if !saw_digit {
        return 0.0;
    }
    out.parse::<f64>().unwrap_or(0.0)
}

fn unescape_single(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() && (chars[i + 1] == '\\' || chars[i + 1] == '\'')
        {
            out.push(chars[i + 1]);
            i += 2;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

fn to_lang_value(v: Value) -> LangValue {
    match v {
        Value::Undef => LangValue::Unit,
        Value::Num(Num::I(i)) => LangValue::Int(i),
        Value::Num(Num::F(f)) => {
            if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 {
                LangValue::Int(f as i64)
            } else {
                LangValue::Real(f)
            }
        }
        Value::Str(s) => LangValue::Str(s),
        Value::List(items) => LangValue::List(items.into_iter().map(to_lang_value).collect()),
    }
}

/// Evaluasi satu unit sumber Perl.
pub fn eval(source: &str) -> Result<LangValue, LangError> {
    // thread stack besar agar rekursi dalam tidak menghabiskan stack native
    std::thread::scope(|s| {
        let handle = std::thread::Builder::new()
            .stack_size(128 * 1024 * 1024)
            .spawn_scoped(s, move || eval_inner(source))
            .expect("spawn thread interpreter perl");
        handle
            .join()
            .unwrap_or_else(|p| std::panic::resume_unwind(p))
    })
}

fn eval_inner(source: &str) -> Result<LangValue, LangError> {
    let toks = lex(source)?;
    let mut parser = Parser {
        toks,
        pos: 0,
        last_block_form: false,
    };
    let prog = parser.parse_program()?;

    let mut interp = Interp {
        subs: prog.subs.into_iter().map(|(k, v)| (k, Rc::new(v))).collect(),
        scopes: Vec::new(),
        base: 0,
        out: String::new(),
        depth: 0,
        loop_depth: 0,
    };
    // global: $_ / $a / $b selalu tersedia, @_ kosong
    let mut g = Scope::default();
    g.scalars.insert("_".to_string(), Value::Undef);
    g.scalars.insert("a".to_string(), Value::Undef);
    g.scalars.insert("b".to_string(), Value::Undef);
    g.arrays.insert("_".to_string(), Vec::new());
    interp.scopes.push(g);

    let (sig, last) = interp.exec_block(&prog.body)?;
    let final_v = match sig {
        Signal::Return => last.unwrap_or(Value::Undef),
        _ => last.unwrap_or(Value::Undef),
    };
    if !interp.out.is_empty() {
        Ok(LangValue::Str(interp.out))
    } else {
        Ok(to_lang_value(final_v))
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

    fn v(src: &str) -> LangValue {
        run(src).unwrap_or_else(|e| panic!("eval gagal: {e} — src: {src}"))
    }

    fn s(src: &str) -> String {
        match v(src) {
            LangValue::Str(x) => x,
            other => panic!("expected Str, got {other:?} (src: {src})"),
        }
    }

    fn err_of(src: &str) -> LangError {
        run(src).expect_err("expected error")
    }

    #[test]
    fn basic_arith_int() {
        assert_eq!(v("2 + 3 * 4"), LangValue::Int(14));
        assert_eq!(v("(2 + 3) * 4"), LangValue::Int(20));
        assert_eq!(v("-2 + 3"), LangValue::Int(1));
        assert_eq!(v("10 - 4 - 3"), LangValue::Int(3));
    }

    #[test]
    fn div_real_and_int() {
        assert_eq!(v("10 / 4"), LangValue::Real(2.5));
        assert_eq!(v("10 / 5"), LangValue::Int(2));
        assert_eq!(v("7 / 2"), LangValue::Real(3.5));
    }

    #[test]
    fn sum_squares_via_map() {
        let r = s("my @sq = map { $_ * $_ } (1..5); join(\",\", @sq)");
        assert_eq!(r, "1,4,9,16,25");
    }

    #[test]
    fn grep_filter() {
        assert_eq!(v("my @f = grep { $_ > 1 } (1, 2, 3); scalar(@f)"), LangValue::Int(2));
        assert_eq!(s("join(\",\", grep { $_ > 1 } (1, 2, 3))"), "2,3");
    }

    #[test]
    fn sprintf_width_precision() {
        assert_eq!(s("sprintf(\"%5.2f\", 3.14159)"), " 3.14");
        assert_eq!(s("sprintf(\"%.2f\", 2.5)"), "2.50");
        assert_eq!(s("sprintf(\"%d\", 3.7)"), "3");
        assert_eq!(s("sprintf(\"%s!\", \"hi\")"), "hi!");
        assert_eq!(s("sprintf(\"%05d\", 42)"), "00042");
        assert_eq!(s("sprintf(\"%-5d|\", 7)"), "7    |");
        assert_eq!(s("sprintf(\"%05.1f\", 3.14)"), "003.1");
        assert_eq!(s("sprintf(\"100%%\")"), "100%");
        assert_eq!(s("sprintf(\"%x\", 255)"), "ff");
    }

    #[test]
    fn sprintf_bad_format() {
        let e = err_of("sprintf(\"%q\", 1)");
        assert!(e.message.contains("tidak valid"), "got: {}", e.message);
    }

    #[test]
    fn sprintf_missing_arg() {
        let e = err_of("sprintf(\"%d %d\", 1)");
        assert!(e.message.contains("kekurangan"), "got: {}", e.message);
    }

    #[test]
    fn interpolation() {
        let r = s("my $x = 2; my $y = 3; \"$x + $y\"");
        assert_eq!(r, "2 + 3");
        assert_eq!(s("my $nama = \"dunia\"; \"halo $nama!\""), "halo dunia!");
        // escaped dollar tidak interpolasi
        assert_eq!(s("\"harga: \\$100\""), "harga: $100");
        // declared tapi undef -> string kosong
        assert_eq!(s("my $u; \"u=$u\""), "u=");
    }

    #[test]
    fn concat_and_repeat() {
        assert_eq!(s("\"ab\" . \"cd\""), "abcd");
        assert_eq!(s("\"ab\" x 3"), "ababab");
        assert_eq!(s("\"ab\" x 0"), "");
        assert_eq!(s("5 . 6"), "56");
    }

    #[test]
    fn numeric_context() {
        assert_eq!(v("\"3x\" + 0"), LangValue::Int(3));
        assert_eq!(v("\"  12.5e1\" + 0"), LangValue::Int(125));
        assert_eq!(v("\"abc\" + 0"), LangValue::Int(0));
        assert_eq!(v("2 + \"3.5\""), LangValue::Real(5.5));
    }

    #[test]
    fn sort_numeric_and_default() {
        assert_eq!(s("join(\",\", sort { $a <=> $b } (3, 1, 2))"), "1,2,3");
        assert_eq!(s("join(\",\", sort { $b <=> $a } (3, 1, 2))"), "3,2,1");
        assert_eq!(s("join(\",\", sort (\"banana\", \"apple\"))"), "apple,banana");
        assert_eq!(s("join(\",\", sort (\"b\", \"a\", \"c\"))"), "a,b,c");
    }

    #[test]
    fn sub_recursive_fib() {
        let src = r#"
sub fib {
  my ($n) = @_;
  if ($n < 2) { return $n; }
  return fib($n - 1) + fib($n - 2);
}
fib(10)"#;
        assert_eq!(v(src), LangValue::Int(55));
    }

    #[test]
    fn sub_add_call() {
        let src = r#"
sub add { my ($x, $y) = @_; return $x + $y; }
add(2, 3)"#;
        assert_eq!(v(src), LangValue::Int(5));
    }

    #[test]
    fn sub_implicit_return() {
        let src = r#"
sub double { my ($n) = @_; $n * 2; }
double(21)"#;
        assert_eq!(v(src), LangValue::Int(42));
    }

    #[test]
    fn foreach_sum() {
        let src = "my $t = 0; foreach my $i (1..5) { $t += $i; } $t";
        assert_eq!(v(src), LangValue::Int(15));
    }

    #[test]
    fn foreach_over_array_var() {
        let src = "my @a = (10, 20, 30); my $t = 0; foreach my $v (@a) { $t += $v; } $t";
        assert_eq!(v(src), LangValue::Int(60));
    }

    #[test]
    fn while_with_last() {
        let src = "my $i = 0; while (1) { $i += 1; if ($i >= 4) { last; } } $i";
        assert_eq!(v(src), LangValue::Int(4));
    }

    #[test]
    fn next_in_loop() {
        let src = "my $t = 0; foreach my $i (1..10) { if ($i % 2 == 0) { next; } $t += $i; } $t";
        assert_eq!(v(src), LangValue::Int(25));
    }

    #[test]
    fn last_outside_loop_is_error() {
        let e = err_of("last;");
        assert!(e.message.contains("di luar loop"), "got: {}", e.message);
    }

    #[test]
    fn join_split_roundtrip() {
        let src = "my $csv = \"a,b,c\"; my @p = split(\",\", $csv); join(\"|\", @p)";
        assert_eq!(s(src), "a|b|c");
        assert_eq!(s("join(\" \", split(\" \", \"hello  world\"))"), "hello world");
        // split per karakter
        assert_eq!(
            v("my @chars = split(\"\", \"abc\"); scalar(@chars)"),
            LangValue::Int(3)
        );
    }

    #[test]
    fn sigil_switch_array_to_scalar() {
        assert_eq!(v("my @a = (1, 2, 3); my $n = @a; $n"), LangValue::Int(3));
        assert_eq!(v("my @a = (1, 2, 3); scalar(@a)"), LangValue::Int(3));
        // konteks list: elemen pertama
        assert_eq!(v("my @a = (7, 8); my ($f) = @a; $f"), LangValue::Int(7));
    }

    #[test]
    fn push_pop_shift_unshift() {
        let src = r##"
my @a = (2, 3);
push(@a, 4);
unshift(@a, 1);
my $last = pop(@a);
my $first = shift(@a);
join(",", @a) . " last=$last first=$first""##;
        assert_eq!(s(src), "2,3 last=4 first=1");
    }

    #[test]
    fn unless_elsif_else() {
        let src = r#"
my $x = 5;
my $r = "";
if ($x > 10) { $r = "besar"; }
elsif ($x > 3) { $r = "sedang"; }
else { $r = "kecil"; }
unless ($x > 100) { $r .= "!"; }
$r"#;
        assert_eq!(s(src), "sedang!");
    }

    #[test]
    fn spaceship_and_cmp() {
        assert_eq!(v("2 <=> 5"), LangValue::Int(-1));
        assert_eq!(v("5 <=> 5"), LangValue::Int(0));
        assert_eq!(v("9 <=> 5"), LangValue::Int(1));
        assert_eq!(v("\"a\" cmp \"b\""), LangValue::Int(-1));
    }

    #[test]
    fn eq_ne_str() {
        assert_eq!(v("\"abc\" eq \"abc\""), LangValue::Int(1));
        assert_eq!(v("\"abc\" ne \"abd\""), LangValue::Int(1));
        assert_eq!(v("\"abc\" eq \"abd\""), LangValue::Int(0));
        assert_eq!(v("\"b\" gt \"a\""), LangValue::Int(1));
    }

    #[test]
    fn logical_and_or_values() {
        assert_eq!(v("0 || 5"), LangValue::Int(5));
        assert_eq!(v("5 && 7"), LangValue::Int(7));
        assert_eq!(v("0 && 7"), LangValue::Int(0));
        assert_eq!(v("!0"), LangValue::Int(1));
        assert_eq!(v("!5"), LangValue::Int(0));
        assert_eq!(v("not 0"), LangValue::Int(1));
        assert_eq!(v("2 and 3"), LangValue::Int(3));
    }

    #[test]
    fn pow_operator() {
        assert_eq!(v("2 ** 10"), LangValue::Int(1024));
        match v("2 ** 0.5") {
            LangValue::Real(r) => assert!((r - 2.0f64.sqrt()).abs() < 1e-12),
            other => panic!("expected Real, got {other:?}"),
        }
        assert_eq!(v("-2 ** 2"), LangValue::Int(-4)); // -(2**2) gaya Perl
    }

    #[test]
    fn modulo_semantics() {
        assert_eq!(v("7 % 3"), LangValue::Int(1));
        assert_eq!(v("-7 % 3"), LangValue::Int(2)); // ikut tanda kanan
        assert_eq!(v("7 % -3"), LangValue::Int(-2));
        let e = err_of("1 % 0");
        assert!(e.message.contains("modulus"), "got: {}", e.message);
    }

    #[test]
    fn div_by_zero_is_inf() {
        // dokumentasi: 1/0 -> Real inf (seperti Perl), bukan error
        match v("1 / 0") {
            LangValue::Real(r) => assert!(r.is_infinite() && r > 0.0),
            other => panic!("expected Real inf, got {other:?}"),
        }
        match v("-1 / 0") {
            LangValue::Real(r) => assert!(r.is_infinite() && r < 0.0),
            other => panic!("expected Real -inf, got {other:?}"),
        }
    }

    #[test]
    fn undefined_var_error() {
        let e = err_of("my $y = $x;");
        assert!(
            e.message.contains("requires explicit package name"),
            "got: {}",
            e.message
        );
        let e2 = err_of("$x = 5;");
        assert!(e2.message.contains("$x"), "got: {}", e2.message);
        assert!(e2.line >= 1);
    }

    #[test]
    fn parse_error_missing_semicolon() {
        let e = err_of("my $x = 1 my $y = 2;");
        assert!(e.message.contains(';'), "got: {}", e.message);
    }

    #[test]
    fn lc_uc_length() {
        assert_eq!(s("lc(\"HeLLo\")"), "hello");
        assert_eq!(s("uc(\"hello\")"), "HELLO");
        assert_eq!(v("length(\"hello\")"), LangValue::Int(5));
        assert_eq!(v("length(12345)"), LangValue::Int(5));
    }

    #[test]
    fn int_sqrt_abs() {
        assert_eq!(v("int(3.99)"), LangValue::Int(3));
        assert_eq!(v("int(-3.99)"), LangValue::Int(-3));
        assert_eq!(v("sqrt(16)"), LangValue::Int(4));
        match v("sqrt(2)") {
            LangValue::Real(r) => assert!((r - 2.0f64.sqrt()).abs() < 1e-12),
            other => panic!("expected Real, got {other:?}"),
        }
        assert_eq!(v("abs(-7)"), LangValue::Int(7));
        match v("abs(-2.5)") {
            LangValue::Real(r) => assert!((r - 2.5).abs() < 1e-12),
            other => panic!("expected Real, got {other:?}"),
        }
    }

    #[test]
    fn reverse_array_and_string() {
        assert_eq!(s("join(\",\", reverse(1, 2, 3))"), "3,2,1");
        assert_eq!(s("join(\",\", reverse \"abc\")"), "cba");
        let src = "my @a = (1, 2, 3); join(\",\", reverse @a)";
        assert_eq!(s(src), "3,2,1");
    }

    #[test]
    fn my_list_destructuring() {
        let src = "my ($x, $y) = (1, 2); $x + $y";
        assert_eq!(v(src), LangValue::Int(3));
        let src2 = "my ($a, @rest) = (1, 2, 3); join(\",\", @rest)";
        assert_eq!(s(src2), "2,3");
    }

    #[test]
    fn increment_pre_post() {
        let src2 = "my $i = 5; my $a = $i++; my $b = ++$i; join(\",\", $i, $a, $b)";
        assert_eq!(s(src2), "7,5,7");
        let src3 = "my $j = 5; my $a = $j--; my $b = --$j; join(\",\", $j, $a, $b)";
        assert_eq!(s(src3), "3,5,3");
    }

    #[test]
    fn compound_assign() {
        assert_eq!(v("my $x = 10; $x += 5; $x"), LangValue::Int(15));
        assert_eq!(v("my $x = 10; $x -= 3; $x"), LangValue::Int(7));
        assert_eq!(v("my $x = 10; $x *= 2; $x"), LangValue::Int(20));
        assert_eq!(v("my $x = 7; $x %= 4; $x"), LangValue::Int(3));
        assert_eq!(s("my $s = \"a\"; $s .= \"bc\"; $s"), "abc");
        assert_eq!(v("my $x = 10; $x /= 4; $x"), LangValue::Real(2.5));
    }

    #[test]
    fn print_collected_as_str() {
        assert_eq!(s("print \"halo\\n\";"), "halo\n");
        let src = "print \"a\", \"b\", \"\\n\"; print 1 + 2; print \"\\n\";";
        assert_eq!(s(src), "ab\n3\n");
        // print menang atas nilai ekspresi terakhir
        let src2 = "print \"x\"; 42;";
        assert_eq!(v(src2), LangValue::Str("x".to_string()));
        // printf
        let src3 = "printf(\"%d-%s\\n\", 7, \"ok\");";
        assert_eq!(s(src3), "7-ok\n");
    }

    #[test]
    fn expr_only_returns_value() {
        assert_eq!(v("2 + 3"), LangValue::Int(5));
        assert_eq!(v(""), LangValue::Unit);
        assert_eq!(v("; ;"), LangValue::Unit);
        assert_eq!(v("\"hanya string\""), LangValue::Str("hanya string".to_string()));
    }

    #[test]
    fn use_strict_accepted() {
        let src = "use strict;\nuse warnings;\nmy $x = 40; $x + 2;";
        assert_eq!(v(src), LangValue::Int(42));
    }

    #[test]
    fn c_style_for() {
        let src = "my $s = 0; for (my $i = 0; $i < 4; $i++) { $s += $i; } $s";
        assert_eq!(v(src), LangValue::Int(6));
        // loop var my ter-scope di dalam for
        let e = err_of("for (my $i = 0; $i < 2; $i++) { } $i;");
        assert!(e.message.contains("$i"), "got: {}", e.message);
    }

    #[test]
    fn until_loop() {
        let src = "my $n = 0; until ($n >= 3) { $n += 1; } $n";
        assert_eq!(v(src), LangValue::Int(3));
    }

    #[test]
    fn negative_index_and_autovivify() {
        let src = "my @a = (1, 2, 3); $a[-1]";
        assert_eq!(v(src), LangValue::Int(3));
        let src2 = "my @a; $a[2] = 5; join(\",\", @a)";
        assert_eq!(s(src2), ",,5");
        let src3 = "my @a; $a[0] += 10; $a[0]";
        assert_eq!(v(src3), LangValue::Int(10));
    }

    #[test]
    fn range_in_list_context() {
        assert_eq!(v("scalar(1..5)"), LangValue::Int(5));
        assert_eq!(s("join(\",\", (3..5))"), "3,4,5");
    }

    #[test]
    fn map_grep_with_array_var() {
        let src = "my @a = (1, 2, 3, 4); join(\",\", map { $_ * 2 } @a)";
        assert_eq!(s(src), "2,4,6,8");
        let src2 = "my @a = (1, 2, 3, 4); join(\",\", grep { $_ % 2 == 0 } @a)";
        assert_eq!(s(src2), "2,4");
    }

    #[test]
    fn nested_subs_and_globals() {
        let src = r#"
my $count = 0;
sub inc { $count += 1; return $count; }
inc(); inc();
$count"#;
        assert_eq!(v(src), LangValue::Int(2));
    }

    #[test]
    fn unknown_sub_error() {
        let e = err_of("tidak_ada(1)");
        assert!(e.message.contains("tidak dikenal"), "got: {}", e.message);
    }

    #[test]
    fn error_line_numbers() {
        let src = "my $a = 1;\nmy $b = 2;\nmy $c = $nope;";
        let e = err_of(src);
        assert_eq!(e.line, 3, "got line {} ({})", e.line, e.message);
    }

    #[test]
    fn stringification_of_floats() {
        assert_eq!(s("\"v\" . 3.0"), "v3");
        assert_eq!(s("\"v\" . 3.5"), "v3.5");
        assert_eq!(s("my $x = 2.0; \"x=$x\""), "x=2");
    }

    #[test]
    fn strict_uses_specials_without_decl() {
        // $_ / $a / $b tersedia sebagai special vars
        let src = "join(\",\", map { $_ + 1 } (1, 2))";
        assert_eq!(s(src), "2,3");
    }

    #[test]
    fn interpolation_of_array_not_supported() {
        // @a tidak diinterpolasi (dokumentasi deviasi)
        let src = "my @a = (1, 2); \"len=@a\"";
        assert_eq!(s(src), "len=@a");
    }

    #[test]
    fn truthiness() {
        assert_eq!(v("0 || \"fallback\""), LangValue::Str("fallback".to_string()));
        assert_eq!(v("\"0\" || \"x\""), LangValue::Str("x".to_string()));
        assert_eq!(v("\"0.0\" || \"x\""), LangValue::Str("0.0".to_string()));
    }

    #[test]
    fn bare_block_with_last() {
        // bare block sebagai statement
        let src = "my $r = 0; { $r = 1; } $r";
        assert_eq!(v(src), LangValue::Int(1));
    }

    #[test]
    fn sub_shadowing_call_order() {
        // user sub menang atas nama builtin yang sama
        let src = "sub helper { 99; } helper()";
        assert_eq!(v(src), LangValue::Int(99));
    }

    // ---- ternary ?: ----

    #[test]
    fn ternary_operator() {
        assert_eq!(v("1 ? \"ya\" : \"tidak\""), LangValue::Str("ya".into()));
        assert_eq!(v("0 ? 1 : 2"), LangValue::Int(2));
        assert_eq!(
            v("my $x = 5; $x > 3 ? \"besar\" : \"kecil\""),
            LangValue::Str("besar".into())
        );
        // kanan-asosiatif: else berisi ternary lain
        assert_eq!(v("0 ? 1 : 0 ? 2 : 3"), LangValue::Int(3));
        assert_eq!(v("0 ? 1 : 1 ? 2 : 3"), LangValue::Int(2));
        // kondisi di level `||`
        assert_eq!(v("0 || 1 ? \"a\" : \"b\""), LangValue::Str("a".into()));
        assert_eq!(v("0 && 1 ? \"a\" : \"b\""), LangValue::Str("b".into()));
        // assignment ke hasil ternary
        assert_eq!(v("my $r = 1 ? 10 : 20; $r"), LangValue::Int(10));
        assert_eq!(
            v("my $n = 7; my $s = $n % 2 == 0 ? \"genap\" : \"ganjil\"; $s"),
            LangValue::Str("ganjil".into())
        );
    }

    #[test]
    fn substr_offsets() {
        assert_eq!(s("substr(\"hello world\", 6)"), "world");
        assert_eq!(s("substr(\"hello world\", 0, 5)"), "hello");
        assert_eq!(s("substr(\"hello\", -3)"), "llo");
        assert_eq!(s("substr(\"hello\", 1, 3)"), "ell");
        // len negatif: buang karakter dari akhir
        assert_eq!(s("substr(\"hello\", 0, -2)"), "hel");
        // di luar jangkauan -> undef
        assert_eq!(v("substr(\"hi\", 5)"), LangValue::Unit);
        assert_eq!(v("substr(\"hi\", -5)"), LangValue::Unit);
        assert_eq!(s("substr(\"abc\", 1, 99)"), "bc");
        // per karakter (bukan byte): h-á-é-l-o -> [1..3) = áé
        assert_eq!(s("substr(\"háélo\", 1, 2)"), "áé");
    }

    #[test]
    fn index_positions() {
        assert_eq!(v("index(\"hello world\", \"world\")"), LangValue::Int(6));
        assert_eq!(v("index(\"hello\", \"ll\")"), LangValue::Int(2));
        assert_eq!(v("index(\"hello\", \"z\")"), LangValue::Int(-1));
        assert_eq!(v("index(\"a-b-a\", \"a\", 1)"), LangValue::Int(4));
        assert_eq!(v("index(\"hello\", \"l\", 4)"), LangValue::Int(-1));
        assert_eq!(v("index(\"abc\", \"\")"), LangValue::Int(0));
        // per karakter (bukan byte)
        assert_eq!(v("index(\"háélo\", \"é\")"), LangValue::Int(2));
    }

    #[test]
    fn defined_checks() {
        assert_eq!(v("my $x = 5; defined($x)"), LangValue::Int(1));
        assert_eq!(v("my $x; defined($x)"), LangValue::Int(0));
        assert_eq!(v("defined(\"abc\")"), LangValue::Int(1));
        assert_eq!(v("defined(0)"), LangValue::Int(1));
        // named-unary tanpa kurung
        assert_eq!(v("my $x = 3; defined $x"), LangValue::Int(1));
    }

    #[test]
    fn ternary_in_sub_and_context() {
        let src = r#"
sub classify {
  my ($n) = @_;
  return $n < 0 ? "neg" : $n == 0 ? "nol" : "pos";
}
join(",", classify(-3), classify(0), classify(9))"#;
        assert_eq!(s(src), "neg,nol,pos");
    }
}
