//! ReManim math-language interpreters.
//!
//! Interpreter/evaluator untuk bahasa pemrograman matematis sebagai bagian
//! dari port ReManim (ManimCE + ManimGL -> Rust):
//!
//! - **Haskell** (`haskell`) — subset ekspresi/fungsi murni
//! - **J** (`jlang`) — notasi array tacit ala APL
//! - **K** (`klang`) — bahasa array k4-style + **kompiler bytecode + VM** (`kvm`)
//! - **Lean** (`lean`) — checker aritmetika Nat gaya theorem proving
//! - **Pascal** (`pascal`) — interpreter program klasik (Turbo-Pascal subset)
//! - **Perl** (`perl`) — subset skrip matematika
//!
//! Semua interpreter mengikuti kontrak [`LangEval`] dan mengembalikan
//! [`LangValue`], sehingga hasil bisa diformat ke LaTeX/teks untuk dirender
//! oleh `remanim-math` (lihat modul `bridge`).
//!
//! K dievaluasi lewat jalur kompiler: sumber K -> bytecode -> VM.

pub mod bridge;
pub mod haskell;
pub mod jlang;
pub mod klang;
pub mod kvm;
pub mod lean;
pub mod pascal;
pub mod perl;

use std::fmt;

/// Nilai universal hasil evaluasi bahasa matematika.
#[derive(Debug, Clone, PartialEq)]
pub enum LangValue {
    /// Bilangan bulat (mis. hasil `2+3` di Haskell/J/K/Lean/Pascal).
    Int(i64),
    /// Bilangan real (mis. `3 % 2` di J, `1.5` di Perl).
    Real(f64),
    /// Boolean (mis. `2 > 1`).
    Bool(bool),
    /// String (mis. hasil `sprintf` Perl, output `writeln` Pascal).
    Str(String),
    /// List 1-D (list Haskell, array J/K, array Perl).
    List(Vec<LangValue>),
    /// Matriks 2-D (array boxed J, tabel K).
    Matrix(Vec<Vec<LangValue>>),
    /// Unit / tidak ada nilai (mis. prosedur Pascal).
    Unit,
    /// Deskripsi fungsi (interpreter ini tidak mengekspos closure nyata).
    Func(String),
}

impl LangValue {
    /// Angka sebagai f64 (untuk plotting di scene).
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            LangValue::Int(i) => Some(*i as f64),
            LangValue::Real(r) => Some(*r),
            _ => None,
        }
    }

    /// Nama tipe singkat untuk pesan error.
    pub fn type_name(&self) -> &'static str {
        match self {
            LangValue::Int(_) => "int",
            LangValue::Real(_) => "real",
            LangValue::Bool(_) => "bool",
            LangValue::Str(_) => "str",
            LangValue::List(_) => "list",
            LangValue::Matrix(_) => "matrix",
            LangValue::Unit => "unit",
            LangValue::Func(_) => "func",
        }
    }
}

impl fmt::Display for LangValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LangValue::Int(i) => write!(f, "{i}"),
            LangValue::Real(r) => {
                if r.fract() == 0.0 && r.is_finite() {
                    write!(f, "{r:.1}")
                } else {
                    write!(f, "{r}")
                }
            }
            LangValue::Bool(b) => write!(f, "{}", if *b { "true" } else { "false" }),
            LangValue::Str(s) => write!(f, "{s}"),
            LangValue::List(items) => {
                write!(f, "[")?;
                for (i, v) in items.iter().enumerate() {
                    if i > 0 {
                        write!(f, " ")?;
                    }
                    write!(f, "{v}")?;
                }
                write!(f, "]")
            }
            LangValue::Matrix(rows) => {
                writeln!(f, "[")?;
                for row in rows {
                    write!(f, "  [")?;
                    for (i, v) in row.iter().enumerate() {
                        if i > 0 {
                            write!(f, " ")?;
                        }
                        write!(f, "{v}")?;
                    }
                    writeln!(f, "]")?;
                }
                write!(f, "]")
            }
            LangValue::Unit => write!(f, "()"),
            LangValue::Func(name) => write!(f, "<func {name}>"),
        }
    }
}

/// Error evaluasi bahasa dengan posisi sumber.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LangError {
    /// Pesan error gaya interpreter asli.
    pub message: String,
    /// Offset byte dalam sumber (0 bila tidak diketahui).
    pub position: usize,
    /// Nomor baris 1-based (0 bila tidak diketahui).
    pub line: usize,
}

impl fmt::Display for LangError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line > 0 {
            write!(f, "{} (line {})", self.message, self.line)
        } else {
            write!(f, "{}", self.message)
        }
    }
}

impl std::error::Error for LangError {}

/// Kontrak evaluator bahasa matematika.
///
/// Setiap modul bahasa mengekspos fungsi `eval(source) -> Result<LangValue,
/// LangError>`; struct di bawah adalah wrapper tipis yang mengimplementasikan
/// trait ini dengan mendelegasikan ke modul masing-masing. K dievaluasi lewat
/// jalur kompiler + VM (`kvm`).
pub trait LangEval {
    /// Nama bahasa (mis. "haskell", "j", "k").
    fn name(&self) -> &'static str;

    /// Evaluasi satu unit sumber dan kembalikan nilai terakhir / hasil cetak.
    fn eval(&self, source: &str) -> Result<LangValue, LangError>;

    /// Daftar contoh program singkat untuk demo/test.
    fn samples(&self) -> Vec<&'static str> {
        Vec::new()
    }
}

/// Evaluator Haskell subset.
pub struct Haskell;
/// Evaluator J (notasi array tacit).
pub struct J;
/// Evaluator K (dievaluasi lewat kompiler bytecode + VM).
pub struct K;
/// Checker/evaluator Lean subset (aritmetika Nat).
pub struct Lean;
/// Interpreter Pascal subset.
pub struct Pascal;
/// Evaluator Perl subset.
pub struct Perl;

impl LangEval for Haskell {
    fn name(&self) -> &'static str {
        "haskell"
    }
    fn eval(&self, source: &str) -> Result<LangValue, LangError> {
        haskell::eval(source)
    }
}
impl LangEval for J {
    fn name(&self) -> &'static str {
        "j"
    }
    fn eval(&self, source: &str) -> Result<LangValue, LangError> {
        jlang::eval(source)
    }
}
impl LangEval for K {
    fn name(&self) -> &'static str {
        "k"
    }
    fn eval(&self, source: &str) -> Result<LangValue, LangError> {
        klang::eval(source)
    }
}
impl LangEval for Lean {
    fn name(&self) -> &'static str {
        "lean"
    }
    fn eval(&self, source: &str) -> Result<LangValue, LangError> {
        lean::eval(source)
    }
}
impl LangEval for Pascal {
    fn name(&self) -> &'static str {
        "pascal"
    }
    fn eval(&self, source: &str) -> Result<LangValue, LangError> {
        pascal::eval(source)
    }
}
impl LangEval for Perl {
    fn name(&self) -> &'static str {
        "perl"
    }
    fn eval(&self, source: &str) -> Result<LangValue, LangError> {
        perl::eval(source)
    }
}

/// Daftar bahasa yang didukung beserta nama kanoniknya.
pub const LANGUAGES: &[&str] = &["haskell", "j", "k", "lean", "pascal", "perl"];

/// Ambil evaluator berdasarkan nama kanonik ("haskell", "j", "k",
/// "lean", "pascal", "perl").
pub fn evaluator(name: &str) -> Option<Box<dyn LangEval>> {
    match name {
        "haskell" => Some(Box::new(Haskell)),
        "j" => Some(Box::new(J)),
        "k" => Some(Box::new(K)),
        "lean" => Some(Box::new(Lean)),
        "pascal" => Some(Box::new(Pascal)),
        "perl" => Some(Box::new(Perl)),
        _ => None,
    }
}
