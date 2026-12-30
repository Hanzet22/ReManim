//! Interpreter **J** — notasi array tacit ala APL (subset terdokumentasi).
//!
//! Kontrak: [`eval`](`jlang::eval`) sesuai `crate::LangEval`.
//!
//! ## Subset yang didukung (tabel ringkas)
//!
//! | Kelas   | Simbol | Monad                    | Diad                        |
//! |---------|--------|--------------------------|-----------------------------|
//! | aritmet | `+`    | conjugate (identitas)    | add                         |
//! |         | `-`    | negate                   | subtract                    |
//! |         | `*`    | (hanya via `*:`)         | multiply                    |
//! |         | `%`    | reciprocal (via `%:`)    | divide (selalu Real)        |
//! |         | `^`    | —                        | power                       |
//! |         | `\|`   | magnitude                | residue (`x\|y = y mod x`)  |
//! |         | `\|.`  | reverse                  | rotate                      |
//! |         | `#`    | tally (error utk skalar) | copy (`x # y`)              |
//! |         | `$`    | shape (List Int)         | —                           |
//! |         | `,`    | —                        | append                      |
//! |         | `i.`   | ints `0..n-1` (`i. 2 3` tabel) | index-of             |
//! |         | `{.`   | head                     | take (pad 0)                |
//! |         | `}.`   | behead                   | drop                        |
//! |         | `<.`   | floor                    | min                         |
//! |         | `>.`   | ceiling                  | max                         |
//! |         | `+:`   | double                   | —                           |
//! |         | `-:`   | halve                    | —                           |
//! |         | `*:`   | square                   | —                           |
//! |         | `%:`   | sqrt                     | —                           |
//! |         | `<:`   | decrement                | less-or-equal               |
//! |         | `>:`   | increment                | greater-or-equal            |
//! |         | `#.`   | base-2 decode            | base-`x` decode (big-endian)|
//! |         | `#:`   | antibase biner           | antibase base-`x`           |
//! |         | `\|:`  | transpose rank-2         | —                           |
//! |         | `;`    | raze (buka 1 nesting)    | —                           |
//! | banding | `= ~= < <= > >=` | —             | → `Bool` (0/1 di J asli)    |
//! | adverb  | `/` insert (fold kanan), `\` prefix scan (`+/\`) & infix `n v\ y`, `~` reflexive (`v~ y = y v y`, diad `x v~ y = y v x`) |
//! | konj    | `@` atop (monad `f(g y)`, diad `f(x g y)`), `@:` alias `@`; `&` bond (`n&f` / `f&n`) & compose `u&v`; `&:` appose (monad `f(g y)`, diad `(g x) f (g y)`; bond noun tetap) |
//! | ident   | `[` same (monad identitas; diad → `x`), `]` same (monad identitas; diad → `y`) |
//! | train   | hook `(f g)` = `y f (g y)` / `x f (g y)`; fork `(f g h)` = `(f y) g (h y)` / `(x f y) g (x h y)`; train ≥4 dilipat gaya J; elemen boleh verb turunan adverb (`+/`), train kurung bersarang, atau `[`/`]` |
//!
//! ## Array rank-2
//! Dyadic `$` reshape dengan shape 2 dimensi (`2 3 $ i. 6`) dan `i. 2 3`
//! menghasilkan `LangValue::Matrix`. Verb umum diperluas per baris/sel:
//! `+ - * %` dsb. elementwise, `$` -> `[baris,kolom]`, `#` -> jumlah baris,
//! `|.` reverse/rotate baris, `{.` `}.` take/drop baris, `|:` transpose,
//! `;`/`,` ravel meratakan ke list 1-D.
//!
//! Deviasi kecil tambahan: rank > 2 tidak didukung (domain error); `n v\ y`
//! hanya dengan noun kiri; `x |:` (permutasi sumbu) tidak ada; `#:` dengan
//! base campuran tidak didukung; `$` matrix kosong kehilangan dim kolom;
//! `[:` (cap) tidak didukung — pakai kurung atau `[`/`]`; `@:` identik `@`
//! (rank tidak dimodelkan); `&:` diadik = appose `(g x) f (g y)`, bukan
//! compose `x f (g y)` seperti `&`. |
//!
//! ## Semantik evaluasi
//! - Tanpa precedence: semua verb *right-binding* — `3 * 4 + 5` = `3 * (4+5)` = 27.
//! - `name =: expr` assignment (noun atau verb/tacit); lingkup per `eval` call.
//! - Skalar↔array extension; `NB.` komentar; literal negatif `-5`.
//! - Deviasi kecil: perbandingan → `Bool`; `%/` daftar kosong → domain error
//!   (J asli memberi ±∞); hasil verb telanjang → `LangValue::Func`.

use crate::{LangError, LangValue};
use std::collections::HashMap;

/// Primitive verb J (semantik monad/diad lihat tabel doc-comment modul).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JV {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Residue,
    Max,
    Min,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Neg,
    Conj,
    Square,
    Double,
    Halve,
    Sqrt,
    Mag,
    Tally,
    Floor,
    Ceil,
    Ints,
    Shape,
    Reverse,
    Append,
    Take,
    Drop,
    Copy,
    Rotate,
    IndexOf,
    Inc,
    Dec,
    /// `#.` base decode (monad = base 2, diad = base `x`).
    BaseDecode,
    /// `#:` antibase (representasi digit base 2 / base `x`).
    AntiBase,
    /// `|:` transpose (array rank-2 / list-of-lists).
    Transpose,
    /// `;` raze (buka satu tingkat nesting list).
    Raze,
    /// `[` same: monad = identitas; diad = arg kiri.
    Left,
    /// `]` same: monad = identitas; diad = arg kanan.
    Right,
}

impl JV {
    fn spelling(self) -> &'static str {
        match self {
            JV::Add => "+",
            JV::Sub => "-",
            JV::Mul => "*",
            JV::Div => "%",
            JV::Pow => "^",
            JV::Residue => "|",
            JV::Max => ">.",
            JV::Min => "<.",
            JV::Eq => "=",
            JV::Ne => "~=",
            JV::Lt => "<",
            JV::Le => "<=",
            JV::Gt => ">",
            JV::Ge => ">=",
            JV::Neg => "-",
            JV::Conj => "+",
            JV::Square => "*:",
            JV::Double => "+:",
            JV::Halve => "-:",
            JV::Sqrt => "%:",
            JV::Mag => "|",
            JV::Tally => "#",
            JV::Floor => "<.",
            JV::Ceil => ">.",
            JV::Ints => "i.",
            JV::Shape => "$",
            JV::Reverse => "|.",
            JV::Append => ",",
            JV::Take => "{.",
            JV::Drop => "}.",
            JV::Copy => "#",
            JV::Rotate => "|.",
            JV::IndexOf => "i.",
            JV::Inc => ">:",
            JV::Dec => "<:",
            JV::BaseDecode => "#.",
            JV::AntiBase => "#:",
            JV::Transpose => "|:",
            JV::Raze => ";",
            JV::Left => "[",
            JV::Right => "]",
        }
    }
}

/// Verb turunan: primitive, adverb-derived, konjungsi, train, nama.
#[derive(Clone, Debug)]
pub enum JVerb {
    Prim(JV),
    /// `v/` insert (fold kanan atas list).
    Insert(Box<JVerb>),
    /// `v\` prefix (monad: scan; diad dengan noun kiri `n v\ y`: infix
    /// ber-geser, tiap window di-insert-fold).
    Prefix(Box<JVerb>),
    /// `v~` reflexive.
    Reflex(Box<JVerb>),
    /// `f @ g` atop.
    Atop(Box<JVerb>, Box<JVerb>),
    /// `f & g` compose (monad `f(g y)`, diad `x f (g y)`).
    Compose(Box<JVerb>, Box<JVerb>),
    /// `f &: g` appose (monad `f(g y)`, diad `(g x) f (g y)`).
    Appose(Box<JVerb>, Box<JVerb>),
    /// `n & f` bond arg kiri.
    BondL(LangValue, Box<JVerb>),
    /// `f & n` bond arg kanan.
    BondR(Box<JVerb>, LangValue),
    /// `(f g)` hook.
    Hook(Box<JVerb>, Box<JVerb>),
    /// `(f g h)` fork.
    Fork(Box<JVerb>, Box<JVerb>, Box<JVerb>),
    /// Nama yang menunjuk verb di environment.
    Named(String),
}

impl JVerb {
    /// Deskripsi singkat untuk `LangValue::Func`.
    pub fn describe(&self) -> String {
        match self {
            JVerb::Prim(v) => v.spelling().to_string(),
            JVerb::Insert(f) => format!("{}/", f.describe()),
            JVerb::Prefix(f) => format!("{}\\", f.describe()),
            JVerb::Reflex(f) => format!("{}~", f.describe()),
            JVerb::Atop(f, g) => format!("{} @ {}", f.describe(), g.describe()),
            JVerb::Compose(f, g) => format!("{} & {}", f.describe(), g.describe()),
            JVerb::Appose(f, g) => format!("{} &: {}", f.describe(), g.describe()),
            JVerb::BondL(n, f) => format!("({} & {})", n, f.describe()),
            JVerb::BondR(f, n) => format!("({} & {})", f.describe(), n),
            JVerb::Hook(f, g) => format!("({} {})", f.describe(), g.describe()),
            JVerb::Fork(f, g, h) => {
                format!("({} {} {})", f.describe(), g.describe(), h.describe())
            }
            JVerb::Named(s) => s.clone(),
        }
    }
}

#[derive(Clone, Debug)]
enum Tok {
    Num(LangValue),
    Name(String),
    Assign,
    Verb(JV),
    Slash,
    /// `\` adverb prefix/oblique (monad: scan; diad dengan noun kiri: infix).
    Backslash,
    Tilde,
    At,
    Amp,
    /// `&:` appose (monad `f(g y)`; diad `f(x g y)`); bond noun tetap didukung.
    AmpDot,
    LP,
    RP,
}

struct Tokw {
    t: Tok,
    pos: usize,
    line: usize,
}

fn jerr(msg: impl Into<String>, pos: usize, line: usize) -> LangError {
    LangError {
        message: msg.into(),
        position: pos,
        line,
    }
}

/// Lexer satu baris J.
fn lex_line(src: &str, line: usize) -> Result<Vec<Tokw>, LangError> {
    let b = src.as_bytes();
    let mut toks = Vec::new();
    let mut i = 0usize;
    let mut prev_noun = false; // token sebelumnya noun-ish (untuk literal `-5`)
    while i < b.len() {
        let c = b[i] as char;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        let pos = i;
        if src[i..].starts_with("NB.") {
            break; // komentar sampai akhir baris
        }
        // angka, dengan literal negatif `-5` bila tidak mengikuti noun
        let neg = c == '-' && i + 1 < b.len() && b[i + 1].is_ascii_digit() && !prev_noun;
        if c.is_ascii_digit() || neg {
            let mut j = if neg { i + 1 } else { i };
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let mut real = false;
            if j < b.len() && b[j] == b'.' {
                if j + 1 < b.len() && b[j + 1].is_ascii_digit() {
                    real = true;
                    j += 1;
                    while j < b.len() && b[j].is_ascii_digit() {
                        j += 1;
                    }
                } else {
                    return Err(jerr("syntax error: dangling '.' in number", pos, line));
                }
            }
            let txt = &src[i..j];
            let v = if real {
                LangValue::Real(txt.parse().map_err(|_| jerr("bad number", pos, line))?)
            } else {
                LangValue::Int(txt.parse().map_err(|_| jerr("bad number", pos, line))?)
            };
            toks.push(Tokw {
                t: Tok::Num(v),
                pos,
                line,
            });
            i = j;
            prev_noun = true;
            continue;
        }
        // nama (bisa noun atau verb di env); `i.` = primitive
        if c.is_ascii_alphabetic() {
            let mut j = i;
            while j < b.len() && b[j].is_ascii_alphanumeric() {
                j += 1;
            }
            let name = &src[i..j];
            if name == "i" && j < b.len() && b[j] == b'.' {
                toks.push(Tokw {
                    t: Tok::Verb(JV::Ints),
                    pos,
                    line,
                });
                i = j + 1;
            } else {
                toks.push(Tokw {
                    t: Tok::Name(name.to_string()),
                    pos,
                    line,
                });
                i = j;
            }
            prev_noun = true;
            continue;
        }
        // verb dua karakter
        if i + 1 < b.len() {
            let two = &src[i..i + 2];
            let v = match two {
                "+:" => Some(JV::Double),
                "-:" => Some(JV::Halve),
                "*:" => Some(JV::Square),
                "%:" => Some(JV::Sqrt),
                "|." => Some(JV::Reverse),
                "|:" => Some(JV::Transpose),
                "#." => Some(JV::BaseDecode),
                "#:" => Some(JV::AntiBase),
                "<." => Some(JV::Floor),
                ">." => Some(JV::Ceil),
                "{." => Some(JV::Take),
                "}." => Some(JV::Drop),
                "<=" => Some(JV::Le),
                "<:" => Some(JV::Dec),
                ">=" => Some(JV::Ge),
                ">:" => Some(JV::Inc),
                "~=" => Some(JV::Ne),
                "@:" => {
                    // rank-free subset: `@:` identik `@`
                    toks.push(Tokw {
                        t: Tok::At,
                        pos,
                        line,
                    });
                    i += 2;
                    prev_noun = false;
                    continue;
                }
                "&:" => {
                    toks.push(Tokw {
                        t: Tok::AmpDot,
                        pos,
                        line,
                    });
                    i += 2;
                    prev_noun = false;
                    continue;
                }
                "=:" => {
                    toks.push(Tokw {
                        t: Tok::Assign,
                        pos,
                        line,
                    });
                    i += 2;
                    prev_noun = false;
                    continue;
                }
                _ => None,
            };
            if let Some(v) = v {
                toks.push(Tokw {
                    t: Tok::Verb(v),
                    pos,
                    line,
                });
                i += 2;
                prev_noun = false;
                continue;
            }
        }
        // verb/karakter tunggal
        let t = match c {
            '+' => Tok::Verb(JV::Add),
            '-' => Tok::Verb(JV::Neg),
            '*' => Tok::Verb(JV::Mul),
            '%' => Tok::Verb(JV::Div),
            '^' => Tok::Verb(JV::Pow),
            '|' => Tok::Verb(JV::Mag),
            '#' => Tok::Verb(JV::Tally),
            '$' => Tok::Verb(JV::Shape),
            ',' => Tok::Verb(JV::Append),
            ';' => Tok::Verb(JV::Raze),
            '<' => Tok::Verb(JV::Lt),
            '>' => Tok::Verb(JV::Gt),
            '=' => Tok::Verb(JV::Eq),
            '~' => Tok::Tilde,
            '/' => Tok::Slash,
            '\\' => Tok::Backslash,
            '@' => Tok::At,
            '&' => Tok::Amp,
            '[' => Tok::Verb(JV::Left),
            ']' => Tok::Verb(JV::Right),
            '(' => Tok::LP,
            ')' => Tok::RP,
            _ => {
                return Err(jerr(
                    format!("syntax error: unexpected '{c}'"),
                    pos,
                    line,
                ))
            }
        };
        toks.push(Tokw { t, pos, line });
        i += 1;
        prev_noun = false;
    }
    Ok(toks)
}

/// Nilai yang disimpan di environment.
#[derive(Clone, Debug)]
pub enum EnvV {
    N(LangValue),
    V(JVerb),
}

/// Item di stack parser: noun atau verb (train tertunda).
#[derive(Clone, Debug)]
enum Item {
    N(LangValue),
    V(JVerb),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cls {
    Noun,
    Verb,
    End,
}

fn cls_of(t: &Tok, env: &HashMap<String, EnvV>) -> Cls {
    match t {
        Tok::Num(_) => Cls::Noun,
        Tok::Name(s) => match env.get(s) {
            Some(EnvV::V(_)) => Cls::Verb,
            _ => Cls::Noun,
        },
        _ => Cls::Verb,
    }
}

/// Evaluasi satu ekspresi J (mesin stack gaya tabel parsing J).
///
/// Pola reduksi (nx = kelas token berikutnya):
/// 1. lipat run verb trailing (train) bila nx bukan verb dan run berada di
///    posisi argumen (di bawah noun atau di dasar stack);
/// 2. diad `N V N` bila nx bukan verb;
/// 3. monad `V N` bila nx bukan verb.
///
/// Ini menghasilkan right-binding tanpa precedence (`3 * 4 + 5` = 27).
fn eval_tokens(toks: &[Tokw], env: &HashMap<String, EnvV>) -> Result<Item, LangError> {
    let mut pend: Vec<Item> = Vec::new();
    let mut i = 0usize;
    while i < toks.len() {
        let nx = if i + 1 < toks.len() {
            cls_of(&toks[i + 1].t, env)
        } else {
            Cls::End
        };
        let tk = &toks[i];
        let (pos, line) = (tk.pos, tk.line);
        match &tk.t {
            Tok::Num(v) => {
                // J stranding: `1 2 3` = satu noun list
                let mut items = vec![v.clone()];
                let mut j = i + 1;
                while j < toks.len() {
                    match &toks[j].t {
                        Tok::Num(v2) => {
                            items.push(v2.clone());
                            j += 1;
                        }
                        _ => break,
                    }
                }
                let noun = if items.len() == 1 {
                    items.pop().unwrap()
                } else {
                    LangValue::List(items)
                };
                pend.push(Item::N(noun));
                let nx2 = if j < toks.len() {
                    cls_of(&toks[j].t, env)
                } else {
                    Cls::End
                };
                reduce(&mut pend, nx2, env, pos, line)?;
                i = j - 1; // loop utama melakukan i += 1
            }
            Tok::Name(s) => match env.get(s) {
                Some(EnvV::N(v)) => {
                    let v = v.clone();
                    pend.push(Item::N(v));
                    reduce(&mut pend, nx, env, pos, line)?;
                }
                Some(EnvV::V(d)) => pend.push(Item::V(d.clone())),
                None => return Err(jerr(format!("value error: {s} not defined"), pos, line)),
            },
            Tok::Verb(jv) => pend.push(Item::V(JVerb::Prim(*jv))),
            Tok::Slash => match pend.pop() {
                Some(Item::V(v)) => pend.push(Item::V(JVerb::Insert(Box::new(v)))),
                _ => return Err(jerr("syntax error: / needs a verb", pos, line)),
            },
            Tok::Backslash => match pend.pop() {
                Some(Item::V(v)) => pend.push(Item::V(JVerb::Prefix(Box::new(v)))),
                _ => return Err(jerr("syntax error: \\ needs a verb", pos, line)),
            },
            Tok::Tilde => match pend.pop() {
                Some(Item::V(v)) => pend.push(Item::V(JVerb::Reflex(Box::new(v)))),
                _ => return Err(jerr("syntax error: ~ needs a verb", pos, line)),
            },
            Tok::At => {
                // konjungsi: kiri dari stack, kanan dari token berikut
                let left = match pend.pop() {
                    Some(Item::V(v)) => v,
                    _ => return Err(jerr("syntax error: @ needs a verb on the left", pos, line)),
                };
                let right = toks.get(i + 1).ok_or_else(|| {
                    jerr("syntax error: @ needs a right operand", pos, line)
                })?;
                let g = match &right.t {
                    Tok::Verb(jv) => JVerb::Prim(*jv),
                    Tok::Name(s) => match env.get(s) {
                        Some(EnvV::V(d)) => d.clone(),
                        _ => {
                            return Err(jerr(
                                format!("syntax error: @ right operand must be a verb ({s})"),
                                right.pos,
                                right.line,
                            ))
                        }
                    },
                    _ => {
                        return Err(jerr(
                            "syntax error: verb @ noun is not supported",
                            right.pos,
                            right.line,
                        ))
                    }
                };
                pend.push(Item::V(JVerb::Atop(Box::new(left), Box::new(g))));
                i += 1;
            }
            Tok::Amp => {
                let left = pend.pop().ok_or_else(|| {
                    jerr("syntax error: & needs a left operand", pos, line)
                })?;
                let right = toks.get(i + 1).ok_or_else(|| {
                    jerr("syntax error: & needs a right operand", pos, line)
                })?;
                let rpos = right.pos;
                let rline = right.line;
                let pair = match (&left, &right.t) {
                    (Item::N(n), Tok::Verb(jv)) => {
                        JVerb::BondL(n.clone(), Box::new(JVerb::Prim(*jv)))
                    }
                    (Item::N(n), Tok::Name(s)) => match env.get(s) {
                        Some(EnvV::V(d)) => JVerb::BondL(n.clone(), Box::new(d.clone())),
                        _ => {
                            return Err(jerr(
                                format!("syntax error: & right operand must be a verb ({s})"),
                                rpos,
                                rline,
                            ))
                        }
                    },
                    (Item::V(f), Tok::Num(n)) => {
                        JVerb::BondR(Box::new(f.clone()), n.clone())
                    }
                    (Item::V(f), Tok::Verb(jv)) => {
                        JVerb::Compose(Box::new(f.clone()), Box::new(JVerb::Prim(*jv)))
                    }
                    (Item::V(f), Tok::Name(s)) => match env.get(s) {
                        Some(EnvV::V(d)) => JVerb::Compose(Box::new(f.clone()), Box::new(d.clone())),
                        Some(EnvV::N(n)) => JVerb::BondR(Box::new(f.clone()), n.clone()),
                        None => {
                            return Err(jerr(
                                format!("value error: {s} not defined"),
                                rpos,
                                rline,
                            ))
                        }
                    },
                    _ => {
                        return Err(jerr(
                            "syntax error: bad operands for &",
                            rpos,
                            rline,
                        ))
                    }
                };
                pend.push(Item::V(pair));
                i += 1;
            }
            Tok::AmpDot => {
                // `&:` appose: verb-verb (monad `f(g y)`, diad `(g x) f (g y)`),
                // bond noun kiri/kanan tetap didukung.
                let left = pend.pop().ok_or_else(|| {
                    jerr("syntax error: &: needs a left operand", pos, line)
                })?;
                let right = toks.get(i + 1).ok_or_else(|| {
                    jerr("syntax error: &: needs a right operand", pos, line)
                })?;
                let rpos = right.pos;
                let rline = right.line;
                let pair = match (&left, &right.t) {
                    (Item::V(f), Tok::Verb(jv)) => {
                        JVerb::Appose(Box::new(f.clone()), Box::new(JVerb::Prim(*jv)))
                    }
                    (Item::V(f), Tok::Name(s)) => match env.get(s) {
                        Some(EnvV::V(d)) => JVerb::Appose(Box::new(f.clone()), Box::new(d.clone())),
                        Some(EnvV::N(n)) => JVerb::BondR(Box::new(f.clone()), n.clone()),
                        None => {
                            return Err(jerr(
                                format!("value error: {s} not defined"),
                                rpos,
                                rline,
                            ))
                        }
                    },
                    (Item::V(f), Tok::Num(n)) => {
                        JVerb::BondR(Box::new(f.clone()), n.clone())
                    }
                    (Item::N(n), Tok::Verb(jv)) => {
                        JVerb::BondL(n.clone(), Box::new(JVerb::Prim(*jv)))
                    }
                    (Item::N(n), Tok::Name(s)) => match env.get(s) {
                        Some(EnvV::V(d)) => JVerb::BondL(n.clone(), Box::new(d.clone())),
                        _ => {
                            return Err(jerr(
                                format!("syntax error: &: right operand must be a verb ({s})"),
                                rpos,
                                rline,
                            ))
                        }
                    },
                    _ => {
                        return Err(jerr(
                            "syntax error: bad operands for &:",
                            rpos,
                            rline,
                        ))
                    }
                };
                pend.push(Item::V(pair));
                i += 1;
            }
            Tok::LP => {
                let mut depth = 1usize;
                let mut j = i + 1;
                while j < toks.len() {
                    match toks[j].t {
                        Tok::LP => depth += 1,
                        Tok::RP => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    j += 1;
                }
                if j >= toks.len() {
                    return Err(jerr("syntax error: missing ')'", pos, line));
                }
                let item = eval_tokens(&toks[i + 1..j], env)?;
                pend.push(item);
                let nx2 = if j + 1 < toks.len() {
                    cls_of(&toks[j + 1].t, env)
                } else {
                    Cls::End
                };
                reduce(&mut pend, nx2, env, pos, line)?;
                i = j;
            }
            Tok::RP => return Err(jerr("syntax error: unexpected ')'", pos, line)),
            Tok::Assign => return Err(jerr("syntax error: misplaced '=:'", pos, line)),
        }
        i += 1;
    }
    let (epos, eline) = toks
        .last()
        .map(|t| (t.pos, t.line))
        .unwrap_or((0, 1));
    reduce(&mut pend, Cls::End, env, epos, eline)?;
    match pend.pop() {
        Some(it) if pend.is_empty() => Ok(it),
        _ => Err(jerr("syntax error: incomplete sentence", epos, eline)),
    }
}

/// Lipat run verb trailing menjadi satu train (aturan train J):
/// 2 verb = hook, ≥3 = fork dengan dua verb terdepan + lipatan sisanya.
fn fold_run(vs: &[JVerb]) -> JVerb {
    debug_assert!(vs.len() >= 2);
    if vs.len() == 2 {
        return JVerb::Hook(Box::new(vs[0].clone()), Box::new(vs[1].clone()));
    }
    if vs.len() == 3 {
        return JVerb::Fork(
            Box::new(vs[0].clone()),
            Box::new(vs[1].clone()),
            Box::new(vs[2].clone()),
        );
    }
    JVerb::Fork(
        Box::new(vs[0].clone()),
        Box::new(vs[1].clone()),
        Box::new(fold_run(&vs[2..])),
    )
}

fn reduce(
    pend: &mut Vec<Item>,
    nx: Cls,
    env: &HashMap<String, EnvV>,
    pos: usize,
    line: usize,
) -> Result<(), LangError> {
    loop {
        let n = pend.len();
        // 1a. lipat train yang mendahului noun (aturan 3/4 tabel J):
        //     `f g h y` -> Fork dulu, baru monad/dyad apply.
        if n >= 3 && matches!(pend[n - 1], Item::N(_)) && nx != Cls::Verb {
            let mut kr = 0usize;
            while kr < n - 1 && matches!(pend[n - 2 - kr], Item::V(_)) {
                kr += 1;
            }
            if kr >= 2 {
                let vs: Vec<JVerb> = pend.drain(n - 1 - kr..n - 1).map(|it| match it {
                    Item::V(v) => v,
                    _ => unreachable!(),
                }).collect();
                pend.insert(n - 1 - kr, Item::V(fold_run(&vs)));
                continue;
            }
        }
        // 1b. lipat run verb trailing
        let mut k = 0usize;
        while k < n && matches!(pend[n - 1 - k], Item::V(_)) {
            k += 1;
        }
        if k >= 2 && (k == n || matches!(pend[n - k - 1], Item::N(_))) && nx != Cls::Verb {
            let vs: Vec<JVerb> = pend.drain(n - k..).map(|it| match it {
                Item::V(v) => v,
                _ => unreachable!(),
            }).collect();
            pend.push(Item::V(fold_run(&vs)));
            continue;
        }
        // 2. diad
        if n >= 3 {
            if let (Item::N(a), Item::V(v), Item::N(b)) =
                (&pend[n - 3], &pend[n - 2], &pend[n - 1])
            {
                if nx != Cls::Verb {
                    let (a, v, b) = (a.clone(), v.clone(), b.clone());
                    let r = apply_dyad(&a, &v, &b, env, pos, line)?;
                    pend.truncate(n - 3);
                    pend.push(Item::N(r));
                    continue;
                }
            }
        }
        // 3. monad
        if n >= 2 {
            if let (Item::V(v), Item::N(b)) = (&pend[n - 2], &pend[n - 1]) {
                if nx != Cls::Verb {
                    let (v, b) = (v.clone(), b.clone());
                    let r = apply_monad(&v, b, env, pos, line)?;
                    pend.truncate(n - 2);
                    pend.push(Item::N(r));
                    continue;
                }
            }
        }
        break;
    }
    Ok(())
}

// ---------------------------------------------------------------- applying

fn apply_monad(
    v: &JVerb,
    y: LangValue,
    env: &HashMap<String, EnvV>,
    pos: usize,
    line: usize,
) -> Result<LangValue, LangError> {
    match v {
        JVerb::Prim(jv) => mon1(*jv, y, pos, line),
        JVerb::Insert(f) => insert_fold(f, y, env, pos, line),
        JVerb::Prefix(f) => prefix_scan(f, y, env, pos, line),
        JVerb::Reflex(f) => apply_dyad(&y, f, &y, env, pos, line),
        JVerb::Atop(f, g) | JVerb::Compose(f, g) | JVerb::Appose(f, g) => {
            let gy = apply_monad(g, y, env, pos, line)?;
            apply_monad(f, gy, env, pos, line)
        }
        JVerb::BondL(n, f) => apply_dyad(n, f, &y, env, pos, line),
        JVerb::BondR(f, n) => apply_dyad(&y, f, n, env, pos, line),
        JVerb::Hook(f, g) => {
            let gy = apply_monad(g, y.clone(), env, pos, line)?;
            apply_dyad(&y, f, &gy, env, pos, line)
        }
        JVerb::Fork(f, g, h) => {
            let a = apply_monad(f, y.clone(), env, pos, line)?;
            let b = apply_monad(h, y, env, pos, line)?;
            apply_dyad(&a, g, &b, env, pos, line)
        }
        JVerb::Named(s) => match env.get(s) {
            Some(EnvV::V(d)) => apply_monad(d, y, env, pos, line),
            Some(EnvV::N(_)) => Err(jerr(format!("domain error: {s} is a noun"), pos, line)),
            None => Err(jerr(format!("value error: {s} not defined"), pos, line)),
        },
    }
}

fn apply_dyad(
    x: &LangValue,
    v: &JVerb,
    y: &LangValue,
    env: &HashMap<String, EnvV>,
    pos: usize,
    line: usize,
) -> Result<LangValue, LangError> {
    match v {
        JVerb::Prim(jv) => dy2(*jv, x, y, pos, line),
        JVerb::Insert(f) => insert_seed(f, x.clone(), y.clone(), env, pos, line),
        JVerb::Prefix(f) => prefix_infix(f, x, y, env, pos, line),
        JVerb::Reflex(f) => apply_dyad(y, f, x, env, pos, line), // commute
        JVerb::Atop(f, g) => {
            let gy = apply_dyad(x, g, y, env, pos, line)?;
            apply_monad(f, gy, env, pos, line)
        }
        JVerb::Compose(f, g) => {
            let gy = apply_monad(g, y.clone(), env, pos, line)?;
            apply_dyad(x, f, &gy, env, pos, line)
        }
        JVerb::Appose(f, g) => {
            let gx = apply_monad(g, x.clone(), env, pos, line)?;
            let gy = apply_monad(g, y.clone(), env, pos, line)?;
            apply_dyad(&gx, f, &gy, env, pos, line)
        }
        JVerb::BondL(n, f) => apply_dyad(n, f, y, env, pos, line),
        JVerb::BondR(f, n) => apply_dyad(x, f, n, env, pos, line),
        JVerb::Hook(f, g) => {
            let gy = apply_monad(g, y.clone(), env, pos, line)?;
            apply_dyad(x, f, &gy, env, pos, line)
        }
        JVerb::Fork(f, g, h) => {
            let a = apply_dyad(x, f, y, env, pos, line)?;
            let b = apply_dyad(x, h, y, env, pos, line)?;
            apply_dyad(&a, g, &b, env, pos, line)
        }
        JVerb::Named(s) => match env.get(s) {
            Some(EnvV::V(d)) => apply_dyad(x, d, y, env, pos, line),
            Some(EnvV::N(_)) => Err(jerr(format!("domain error: {s} is a noun"), pos, line)),
            None => Err(jerr(format!("value error: {s} not defined"), pos, line)),
        },
    }
}

/// Insert monadic `v/ y`: fold kanan-ke-kiri atas list.
fn insert_fold(
    f: &JVerb,
    y: LangValue,
    env: &HashMap<String, EnvV>,
    pos: usize,
    line: usize,
) -> Result<LangValue, LangError> {
    let items = match y {
        LangValue::List(l) => l,
        other => return Ok(other), // skalar = singleton
    };
    match items.len() {
        0 => Err(jerr("domain error: insert on empty list", pos, line)),
        1 => Ok(items.into_iter().next().unwrap()),
        _ => {
            let mut it = items.into_iter().rev();
            let mut acc = it.next().unwrap();
            for e in it {
                acc = apply_dyad(&e, f, &acc, env, pos, line)?;
            }
            Ok(acc)
        }
    }
}

/// Insert dyadic `x v/ y`: fold kanan dengan seed `x`.
fn insert_seed(
    f: &JVerb,
    x: LangValue,
    y: LangValue,
    env: &HashMap<String, EnvV>,
    pos: usize,
    line: usize,
) -> Result<LangValue, LangError> {
    let items = match y {
        LangValue::List(l) => l,
        other => return apply_dyad(&x, f, &other, env, pos, line),
    };
    if items.is_empty() {
        return Ok(x);
    }
    let mut it = items.into_iter().rev();
    let mut acc = it.next().unwrap();
    for e in it {
        acc = apply_dyad(&e, f, &acc, env, pos, line)?;
    }
    apply_dyad(&x, f, &acc, env, pos, line)
}

/// `v\ y` monadik: prefix scan (tiap prefiks di-insert-fold), gaya `+/\`.
/// Skalar -> skalar (J: prefix dari rank-0 adalah dirinya sendiri).
fn prefix_scan(
    f: &JVerb,
    y: LangValue,
    env: &HashMap<String, EnvV>,
    pos: usize,
    line: usize,
) -> Result<LangValue, LangError> {
    let items = match y {
        LangValue::List(l) => l,
        other => return Ok(other),
    };
    let mut out = Vec::with_capacity(items.len());
    for k in 1..=items.len() {
        out.push(insert_fold(f, LangValue::List(items[..k].to_vec()), env, pos, line)?);
    }
    Ok(LangValue::List(out))
}

/// `n v\ y` diadik (noun kiri): infix ber-geser sepanjang `n`; tiap window
/// di-insert-fold (contoh J: `2 +\ 1 2 3` = 3 5).
fn prefix_infix(
    f: &JVerb,
    x: &LangValue,
    y: &LangValue,
    env: &HashMap<String, EnvV>,
    pos: usize,
    line: usize,
) -> Result<LangValue, LangError> {
    let n = as_int(x, pos, line, "infix \\")?;
    if n <= 0 {
        return Err(jerr("domain error: infix length must be positive", pos, line));
    }
    let n = n as usize;
    let items = as_items(y);
    if items.len() < n {
        return Ok(LangValue::List(Vec::new()));
    }
    let mut out = Vec::with_capacity(items.len() - n + 1);
    for k in 0..=(items.len() - n) {
        out.push(insert_fold(f, LangValue::List(items[k..k + n].to_vec()), env, pos, line)?);
    }
    Ok(LangValue::List(out))
}

// ------------------------------------------------------------- primitives

fn mon1(jv: JV, y: LangValue, pos: usize, line: usize) -> Result<LangValue, LangError> {
    match jv {
        // `[` / `]` monadik = identitas pada seluruh nilai (bukan per elemen)
        JV::Left | JV::Right => Ok(y),
        JV::Tally => match y {
            LangValue::List(l) => Ok(LangValue::Int(l.len() as i64)),
            LangValue::Matrix(m) => Ok(LangValue::Int(m.len() as i64)),
            _ => Err(jerr("domain error: tally needs a list", pos, line)),
        },
        JV::Shape => match y {
            LangValue::List(l) => Ok(LangValue::List(vec![LangValue::Int(l.len() as i64)])),
            LangValue::Matrix(m) => {
                let cols = m.first().map(|r| r.len()).unwrap_or(0);
                Ok(LangValue::List(vec![
                    LangValue::Int(m.len() as i64),
                    LangValue::Int(cols as i64),
                ]))
            }
            _ => Ok(LangValue::List(vec![])),
        },
        JV::Reverse => match y {
            LangValue::List(mut l) => {
                l.reverse();
                Ok(LangValue::List(l))
            }
            LangValue::Matrix(mut m) => {
                m.reverse();
                Ok(LangValue::Matrix(m))
            }
            other => Ok(other),
        },
        JV::Ints => match y {
            LangValue::Int(n) => Ok(LangValue::List(
                (0..n.max(0)).map(LangValue::Int).collect(),
            )),
            LangValue::List(sh) => ints_table(&sh, pos, line),
            _ => Err(jerr("domain error: i. needs an int or shape list", pos, line)),
        },
        JV::Take => match y {
            LangValue::List(l) => l
                .first()
                .cloned()
                .ok_or_else(|| jerr("index error: head of empty list", pos, line)),
            LangValue::Matrix(m) => match m.first() {
                Some(row) => Ok(LangValue::List(row.clone())),
                None => Err(jerr("index error: head of empty list", pos, line)),
            },
            other => Ok(other),
        },
        JV::Drop => match y {
            LangValue::List(l) => Ok(LangValue::List(if l.is_empty() { l } else { l[1..].to_vec() })),
            LangValue::Matrix(m) => Ok(LangValue::Matrix(m.into_iter().skip(1).collect())),
            _ => Ok(LangValue::List(vec![])),
        },
        JV::Append => match y {
            // monadik `,` = ravel (J): skalar -> singleton, list -> dirinya,
            // matrix -> diratakan jadi list 1-D
            LangValue::List(l) => Ok(LangValue::List(l)),
            LangValue::Matrix(m) => Ok(LangValue::List(m.into_iter().flatten().collect())),
            s => Ok(LangValue::List(vec![s])),
        },
        JV::Raze => match y {
            // monadik `;` = raze: buka satu tingkat nesting
            LangValue::List(l) => {
                let mut out = Vec::new();
                for e in l {
                    match e {
                        LangValue::List(inner) => out.extend(inner),
                        LangValue::Matrix(m) => out.extend(m.into_iter().flatten()),
                        s => out.push(s),
                    }
                }
                Ok(LangValue::List(out))
            }
            LangValue::Matrix(m) => Ok(LangValue::List(m.into_iter().flatten().collect())),
            s => Ok(s),
        },
        JV::BaseDecode => match y {
            LangValue::List(digits) => base_decode(2, &digits, pos, line),
            s => Ok(s), // 1 digit: nilainya sendiri
        },
        JV::AntiBase => match y {
            LangValue::Int(n) => {
                let ds = antibase_digits(2, n, pos, line)?;
                Ok(LangValue::List(ds))
            }
            _ => Err(jerr("domain error: #: needs an int", pos, line)),
        },
        JV::Transpose => match y {
            LangValue::Matrix(m) => Ok(LangValue::Matrix(transpose_rows(m, pos, line)?)),
            LangValue::List(l) => {
                // list-of-lists persegi -> transpose; selain itu identitas
                // (J: `|:` pada rank-1 tidak mengubah apa pun)
                let all_rows = l.iter().all(|e| matches!(e, LangValue::List(_)));
                if all_rows && !l.is_empty() {
                    let rows: Vec<Vec<LangValue>> = l
                        .into_iter()
                        .map(|e| match e {
                            LangValue::List(r) => r,
                            _ => unreachable!(),
                        })
                        .collect();
                    Ok(LangValue::List(
                        transpose_rows(rows, pos, line)?
                            .into_iter()
                            .map(LangValue::List)
                            .collect(),
                    ))
                } else {
                    Ok(LangValue::List(l))
                }
            }
            other => Ok(other),
        },
        _ => match y {
            LangValue::List(l) => {
                let mut out = Vec::with_capacity(l.len());
                for e in l {
                    out.push(mon1_scalar(jv, e, pos, line)?);
                }
                Ok(LangValue::List(out))
            }
            LangValue::Matrix(m) => {
                let mut out = Vec::with_capacity(m.len());
                for row in m {
                    let mut r2 = Vec::with_capacity(row.len());
                    for e in row {
                        r2.push(mon1_scalar(jv, e, pos, line)?);
                    }
                    out.push(r2);
                }
                Ok(LangValue::Matrix(out))
            }
            other => mon1_scalar(jv, other, pos, line),
        },
    }
}

fn mon1_scalar(jv: JV, y: LangValue, pos: usize, line: usize) -> Result<LangValue, LangError> {
    let derr = |what: &str| jerr(format!("domain error: {what}"), pos, line);
    match (jv, &y) {
        (JV::Conj, _) => Ok(y),
        (JV::Neg, LangValue::Int(a)) => Ok(LangValue::Int(-a)),
        (JV::Neg, LangValue::Real(r)) => Ok(LangValue::Real(-r)),
        (JV::Square, LangValue::Int(a)) => a
            .checked_mul(*a)
            .map(LangValue::Int)
            .ok_or_else(|| derr("overflow")),
        (JV::Square, LangValue::Real(r)) => Ok(LangValue::Real(r * r)),
        (JV::Double, LangValue::Int(a)) => a
            .checked_mul(2)
            .map(LangValue::Int)
            .ok_or_else(|| derr("overflow")),
        (JV::Double, LangValue::Real(r)) => Ok(LangValue::Real(r * 2.0)),
        (JV::Halve, LangValue::Int(a)) => Ok(if a % 2 == 0 {
            LangValue::Int(a / 2)
        } else {
            LangValue::Real(*a as f64 / 2.0)
        }),
        (JV::Halve, LangValue::Real(r)) => Ok(LangValue::Real(r / 2.0)),
        (JV::Sqrt, LangValue::Int(a)) if *a >= 0 => Ok(LangValue::Real((*a as f64).sqrt())),
        (JV::Sqrt, LangValue::Real(r)) if *r >= 0.0 => Ok(LangValue::Real(r.sqrt())),
        (JV::Sqrt, _) => Err(derr("sqrt of negative")),
        (JV::Div, LangValue::Int(a)) => Ok(if *a == 0 {
            LangValue::Real(f64::INFINITY)
        } else {
            LangValue::Real(1.0 / *a as f64)
        }),
        (JV::Div, LangValue::Real(r)) => Ok(if *r == 0.0 {
            LangValue::Real(f64::INFINITY)
        } else {
            LangValue::Real(1.0 / r)
        }),
        (JV::Mag, LangValue::Int(a)) => Ok(LangValue::Int(a.abs())),
        (JV::Mag, LangValue::Real(r)) => Ok(LangValue::Real(r.abs())),
        (JV::Floor, LangValue::Int(_)) => Ok(y),
        (JV::Floor, LangValue::Real(r)) => Ok(LangValue::Int(r.floor() as i64)),
        (JV::Ceil, LangValue::Int(_)) => Ok(y),
        (JV::Ceil, LangValue::Real(r)) => Ok(LangValue::Int(r.ceil() as i64)),
        (JV::Inc, LangValue::Int(a)) => a
            .checked_add(1)
            .map(LangValue::Int)
            .ok_or_else(|| derr("overflow")),
        (JV::Inc, LangValue::Real(r)) => Ok(LangValue::Real(r + 1.0)),
        (JV::Dec, LangValue::Int(a)) => a
            .checked_sub(1)
            .map(LangValue::Int)
            .ok_or_else(|| derr("overflow")),
        (JV::Dec, LangValue::Real(r)) => Ok(LangValue::Real(r - 1.0)),
        _ => Err(derr(&format!("monadic {}", jv.spelling()))),
    }
}

fn dy2(jv: JV, x: &LangValue, y: &LangValue, pos: usize, line: usize) -> Result<LangValue, LangError> {
    match jv {
        // `[` → arg kiri, `]` → arg kanan (seluruh nilai)
        JV::Left => Ok(x.clone()),
        JV::Right => Ok(y.clone()),
        JV::Shape => {
            // dyadik `$` = reshape: bentuk `x` (skalar/list Int), isi `y`
            // diisi siklik (semantik J)
            let shape = match x {
                LangValue::Int(n) => vec![*n],
                LangValue::List(items) => {
                    let mut sh = Vec::with_capacity(items.len());
                    for it in items {
                        sh.push(as_int(it, pos, line, "reshape")?);
                    }
                    sh
                }
                _ => return Err(jerr("domain error: shape must be ints", pos, line)),
            };
            reshape(&shape, &as_items(y), pos, line)
        }
        JV::BaseDecode => {
            let digits = as_items(y);
            match x {
                LangValue::Int(b) => base_decode(*b, &digits, pos, line),
                LangValue::List(bs) => {
                    if bs.len() != digits.len() {
                        return Err(jerr("length error: #. bases vs digits", pos, line));
                    }
                    let mut acc: i64 = 0;
                    for (b, d) in bs.iter().zip(digits.iter()) {
                        let b = as_int(b, pos, line, "#. base")?;
                        let d = as_int(d, pos, line, "#. digit")?;
                        acc = acc
                            .checked_mul(b)
                            .and_then(|a| a.checked_add(d))
                            .ok_or_else(|| jerr("domain error: overflow", pos, line))?;
                    }
                    Ok(LangValue::Int(acc))
                }
                _ => Err(jerr("domain error: #. needs int base", pos, line)),
            }
        }
        JV::AntiBase => {
            let b = match x {
                LangValue::Int(n) => *n,
                _ => return Err(jerr("domain error: #: needs int base", pos, line)),
            };
            match y {
                LangValue::Int(n) => {
                    let ds = antibase_digits(b, *n, pos, line)?;
                    Ok(LangValue::List(ds))
                }
                LangValue::List(ys) => {
                    let mut rows: Vec<Vec<LangValue>> = Vec::with_capacity(ys.len());
                    let mut maxlen = 1usize;
                    for e in ys {
                        let n = as_int(e, pos, line, "#: value")?;
                        let ds = antibase_digits(b, n, pos, line)?;
                        maxlen = maxlen.max(ds.len());
                        rows.push(ds);
                    }
                    // pad nol di depan agar semua baris sama panjang (gaya J)
                    for r in rows.iter_mut() {
                        while r.len() < maxlen {
                            r.insert(0, LangValue::Int(0));
                        }
                    }
                    Ok(LangValue::List(
                        rows.into_iter().map(LangValue::List).collect(),
                    ))
                }
                _ => Err(jerr("domain error: #: needs ints", pos, line)),
            }
        }
        JV::Raze => {
            // dyadik `;` = link (aproksimasi tanpa box): List [x, y]
            Ok(LangValue::List(vec![x.clone(), y.clone()]))
        }
        JV::Append => {
            let (a, b) = (x.clone(), y.clone());
            Ok(match (a, b) {
                (LangValue::List(mut l), r) => {
                    match r {
                        LangValue::List(r2) => l.extend(r2),
                        other => l.push(other),
                    }
                    LangValue::List(l)
                }
                (s, LangValue::List(mut l)) => {
                    l.insert(0, s);
                    LangValue::List(l)
                }
                (s, r) => LangValue::List(vec![s, r]),
            })
        }
        JV::Take => {
            if let LangValue::Matrix(m) = y {
                return matrix_take(m, as_int(x, pos, line, "take")?, pos, line);
            }
            let n = as_int(x, pos, line, "take")?;
            let items = as_items(y);
            let len = items.len() as i64;
            let mut out: Vec<LangValue> = if n >= 0 {
                let take = n.min(len) as usize;
                let mut v: Vec<LangValue> = items.into_iter().take(take).collect();
                while (v.len() as i64) < n {
                    v.push(LangValue::Int(0));
                }
                v
            } else {
                let take = (-n).min(len) as usize;
                let start = len as usize - take;
                let mut v: Vec<LangValue> = vec![LangValue::Int(0); (-n).max(0) as usize - take];
                v.extend(items.into_iter().skip(start));
                v
            };
            if n == 0 {
                out.clear();
            }
            Ok(LangValue::List(out))
        }
        JV::Drop => {
            if let LangValue::Matrix(m) = y {
                let n = as_int(x, pos, line, "drop")?;
                let len = m.len() as i64;
                let out = if n >= 0 {
                    m.iter().skip(n.min(len) as usize).cloned().collect()
                } else {
                    let keep = (len + n).max(0) as usize;
                    m.iter().take(keep).cloned().collect()
                };
                return Ok(LangValue::Matrix(out));
            }
            let n = as_int(x, pos, line, "drop")?;
            let items = as_items(y);
            let len = items.len() as i64;
            let out = if n >= 0 {
                items.into_iter().skip(n.min(len) as usize).collect()
            } else {
                let keep = (len + n).max(0) as usize;
                items.into_iter().take(keep).collect()
            };
            Ok(LangValue::List(out))
        }
        JV::Copy | JV::Tally => {
            if let LangValue::Matrix(m) = y {
                return matrix_copy(m, x, pos, line);
            }
            match (x, y) {
                (LangValue::Int(n), LangValue::List(l)) => {
                    let n = *n;
                    let mut out = Vec::new();
                    for e in l {
                        for _ in 0..n.max(0) {
                            out.push(e.clone());
                        }
                    }
                    Ok(LangValue::List(out))
                }
                (LangValue::Int(n), s) => {
                    Ok(LangValue::List(vec![s.clone(); (*n).max(0) as usize]))
                }
                (LangValue::List(ns), LangValue::List(l)) => {
                    if ns.len() != l.len() {
                        return Err(jerr("length error: copy", pos, line));
                    }
                    let mut out = Vec::new();
                    for (n, e) in ns.iter().zip(l.iter()) {
                        let n = as_int(n, pos, line, "copy")?;
                        for _ in 0..n.max(0) {
                            out.push(e.clone());
                        }
                    }
                    Ok(LangValue::List(out))
                }
                (LangValue::List(_), _) => {
                    Err(jerr("length error: copy", pos, line))
                }
                _ => Err(jerr("domain error: copy", pos, line)),
            }
        }
        JV::Rotate | JV::Reverse => {
            if let LangValue::Matrix(m) = y {
                let n = as_int(x, pos, line, "rotate")?;
                let len = m.len();
                if len == 0 {
                    return Ok(LangValue::Matrix(m.clone()));
                }
                let s = ((n % len as i64) + len as i64) as usize % len;
                let mut rows: Vec<Vec<LangValue>> = m[s..].to_vec();
                rows.extend_from_slice(&m[..s]);
                return Ok(LangValue::Matrix(rows));
            }
            let n = as_int(x, pos, line, "rotate")?;
            match y {
                LangValue::List(l) if !l.is_empty() => {
                    let len = l.len();
                    let s = ((n % len as i64) + len as i64) as usize % len;
                    let mut out = l[s..].to_vec();
                    out.extend_from_slice(&l[..s]);
                    Ok(LangValue::List(out))
                }
                other => Ok(other.clone()),
            }
        }
        JV::IndexOf | JV::Ints => {
            let items = as_items(x);
            match y {
                LangValue::List(ys) => Ok(LangValue::List(
                    ys.iter()
                        .map(|q| LangValue::Int(index_of(&items, q) as i64))
                        .collect(),
                )),
                q => Ok(LangValue::Int(index_of(&items, q) as i64)),
            }
        }
        JV::Neg => zip2(JV::Sub, x, y, pos, line),
        JV::Mag | JV::Residue => zip2(JV::Residue, x, y, pos, line),
        JV::Floor | JV::Min => zip2(JV::Min, x, y, pos, line),
        JV::Ceil | JV::Max => zip2(JV::Max, x, y, pos, line),
        JV::Dec | JV::Le => zip2(JV::Le, x, y, pos, line),
        JV::Inc | JV::Ge => zip2(JV::Ge, x, y, pos, line),
        _ => zip2(jv, x, y, pos, line),
    }
}

fn index_of(items: &[LangValue], q: &LangValue) -> usize {
    items.iter().position(|e| e == q).unwrap_or(items.len())
}

fn as_int(v: &LangValue, pos: usize, line: usize, what: &str) -> Result<i64, LangError> {
    match v {
        LangValue::Int(i) => Ok(*i),
        _ => Err(jerr(format!("domain error: {what} needs an int"), pos, line)),
    }
}

fn as_items(v: &LangValue) -> Vec<LangValue> {
    match v {
        LangValue::List(l) => l.clone(),
        other => vec![other.clone()],
    }
}

/// Batas jumlah elemen hasil reshape / tabel `i.` (hindari OOM).
const SHAPE_CAP: usize = 1_000_000;

/// Dyadic `$` = reshape: isi siklik (semantik J); shape 2 dimensi ->
/// [`LangValue::Matrix`], 1 dimensi -> list, 0 dimensi -> skalar.
fn reshape(
    shape: &[i64],
    items: &[LangValue],
    pos: usize,
    line: usize,
) -> Result<LangValue, LangError> {
    if shape.iter().any(|&d| d < 0) {
        return Err(jerr("domain error: negative shape", pos, line));
    }
    let mut total: i64 = 1;
    for &d in shape {
        total = match total.checked_mul(d) {
            Some(t) => t,
            None => return Err(jerr("domain error: shape too large", pos, line)),
        };
    }
    if total > SHAPE_CAP as i64 {
        return Err(jerr("domain error: shape too large", pos, line));
    }
    let fill = |k: usize| -> LangValue {
        if items.is_empty() {
            LangValue::Int(0)
        } else {
            items[k % items.len()].clone()
        }
    };
    match shape.len() {
        0 => Ok(items.first().cloned().unwrap_or(LangValue::Int(0))),
        1 => {
            let n = shape[0] as usize;
            Ok(LangValue::List((0..n).map(fill).collect()))
        }
        2 => {
            let (r, c) = (shape[0] as usize, shape[1] as usize);
            let mut rows = Vec::with_capacity(r);
            let mut k = 0usize;
            for _ in 0..r {
                let mut row = Vec::with_capacity(c);
                for _ in 0..c {
                    row.push(fill(k));
                    k += 1;
                }
                rows.push(row);
            }
            Ok(LangValue::Matrix(rows))
        }
        _ => Err(jerr("domain error: rank > 2 not supported", pos, line)),
    }
}

/// Monadik `i.` dengan shape list: tabel odometer `i. 2 3` (rank <= 2).
fn ints_table(shape: &[LangValue], pos: usize, line: usize) -> Result<LangValue, LangError> {
    let mut dims = Vec::with_capacity(shape.len());
    for s in shape {
        let d = as_int(s, pos, line, "i. shape")?;
        if d < 0 {
            return Err(jerr("domain error: i. shape negative", pos, line));
        }
        dims.push(d);
    }
    match dims.len() {
        1 => Ok(LangValue::List((0..dims[0]).map(LangValue::Int).collect())),
        2 => {
            let (r, c) = (dims[0] as usize, dims[1] as usize);
            if r.checked_mul(c).map(|n| n > SHAPE_CAP).unwrap_or(true) {
                return Err(jerr("domain error: shape too large", pos, line));
            }
            let mut rows = Vec::with_capacity(r);
            let mut k = 0i64;
            for _ in 0..r {
                let mut row = Vec::with_capacity(c);
                for _ in 0..c {
                    row.push(LangValue::Int(k));
                    k += 1;
                }
                rows.push(row);
            }
            Ok(LangValue::Matrix(rows))
        }
        _ => Err(jerr("domain error: i. rank > 2 not supported", pos, line)),
    }
}

/// `b #. digits` — decode big-endian dengan formula J: `acc = acc*b + digit`.
fn base_decode(
    b: i64,
    digits: &[LangValue],
    pos: usize,
    line: usize,
) -> Result<LangValue, LangError> {
    let mut acc: i64 = 0;
    for d in digits {
        let dv = as_int(d, pos, line, "#. digit")?;
        acc = acc
            .checked_mul(b)
            .and_then(|a| a.checked_add(dv))
            .ok_or_else(|| jerr("domain error: overflow", pos, line))?;
    }
    Ok(LangValue::Int(acc))
}

/// `b #: y` — digit minimal (big-endian) dengan radix `b >= 2`, sehingga
/// `b #. (b #: y) == y`; `y == 0` -> satu digit 0.
fn antibase_digits(b: i64, y: i64, pos: usize, line: usize) -> Result<Vec<LangValue>, LangError> {
    if b < 2 {
        return Err(jerr("domain error: #: base must be >= 2", pos, line));
    }
    if y < 0 {
        return Err(jerr("domain error: #: of negative", pos, line));
    }
    let mut lsb: Vec<i64> = Vec::new();
    let mut v = y;
    if v == 0 {
        lsb.push(0);
    }
    while v > 0 {
        lsb.push(v % b);
        v /= b;
    }
    lsb.reverse();
    Ok(lsb.into_iter().map(LangValue::Int).collect())
}

/// Transpose baris array rank-2 (harus persegi, else length error).
fn transpose_rows(
    m: Vec<Vec<LangValue>>,
    pos: usize,
    line: usize,
) -> Result<Vec<Vec<LangValue>>, LangError> {
    let cols = m.first().map(|r| r.len()).unwrap_or(0);
    if m.iter().any(|r| r.len() != cols) {
        return Err(jerr("length error: |: rows must be rectangular", pos, line));
    }
    let mut out: Vec<Vec<LangValue>> = vec![Vec::with_capacity(m.len()); cols];
    for row in &m {
        for (j, v) in row.iter().enumerate() {
            out[j].push(v.clone());
        }
    }
    Ok(out)
}

/// Dyadic `{.` pada matrix: ambil `n` baris (negatif: dari akhir) dengan
/// pad baris nol gaya J.
fn matrix_take(
    m: &[Vec<LangValue>],
    n: i64,
    pos: usize,
    line: usize,
) -> Result<LangValue, LangError> {
    let _ = (pos, line);
    let len = m.len() as i64;
    let cols = m.first().map(|r| r.len()).unwrap_or(0);
    let zero_row = || vec![LangValue::Int(0); cols];
    let mut rows: Vec<Vec<LangValue>> = if n >= 0 {
        let take = n.min(len) as usize;
        let mut v: Vec<Vec<LangValue>> = m[..take].to_vec();
        while (v.len() as i64) < n {
            v.push(zero_row());
        }
        v
    } else {
        let take = (-n).min(len) as usize;
        let start = len as usize - take;
        let pad = (-n).max(0) as usize - take;
        let mut v: Vec<Vec<LangValue>> = (0..pad).map(|_| zero_row()).collect();
        v.extend(m[start..].iter().cloned());
        v
    };
    if n == 0 {
        rows.clear();
    }
    Ok(LangValue::Matrix(rows))
}

/// Dyadic `#` pada matrix: duplikasi baris (count skalar atau per-baris).
fn matrix_copy(
    m: &[Vec<LangValue>],
    x: &LangValue,
    pos: usize,
    line: usize,
) -> Result<LangValue, LangError> {
    let counts: Vec<i64> = match x {
        LangValue::Int(n) => vec![*n; m.len()],
        LangValue::List(ns) => {
            if ns.len() != m.len() {
                return Err(jerr("length error: copy", pos, line));
            }
            let mut cs = Vec::with_capacity(ns.len());
            for n in ns {
                cs.push(as_int(n, pos, line, "copy")?);
            }
            cs
        }
        _ => return Err(jerr("domain error: copy", pos, line)),
    };
    let mut rows = Vec::new();
    for (row, &n) in m.iter().zip(counts.iter()) {
        for _ in 0..n.max(0) {
            rows.push(row.clone());
        }
    }
    Ok(LangValue::Matrix(rows))
}

/// Scalar extension untuk verb numerik/perbandingan.
fn zip2(jv: JV, x: &LangValue, y: &LangValue, pos: usize, line: usize) -> Result<LangValue, LangError> {
    match (x, y) {
        (LangValue::Matrix(a), LangValue::Matrix(b)) => {
            if a.len() != b.len()
                || a.iter().zip(b.iter()).any(|(p, q)| p.len() != q.len())
            {
                return Err(jerr("length error", pos, line));
            }
            let mut out = Vec::with_capacity(a.len());
            for (p, q) in a.iter().zip(b.iter()) {
                let mut row = Vec::with_capacity(p.len());
                for (u, v) in p.iter().zip(q.iter()) {
                    row.push(scalar2(jv, u, v, pos, line)?);
                }
                out.push(row);
            }
            Ok(LangValue::Matrix(out))
        }
        (LangValue::Matrix(a), s) => {
            let mut out = Vec::with_capacity(a.len());
            for p in a {
                let mut row = Vec::with_capacity(p.len());
                for u in p {
                    row.push(scalar2(jv, u, s, pos, line)?);
                }
                out.push(row);
            }
            Ok(LangValue::Matrix(out))
        }
        (s, LangValue::Matrix(b)) => {
            let mut out = Vec::with_capacity(b.len());
            for p in b {
                let mut row = Vec::with_capacity(p.len());
                for v in p {
                    row.push(scalar2(jv, s, v, pos, line)?);
                }
                out.push(row);
            }
            Ok(LangValue::Matrix(out))
        }
        (LangValue::List(a), LangValue::List(b)) => {
            if a.len() != b.len() {
                return Err(jerr("length error", pos, line));
            }
            let mut out = Vec::with_capacity(a.len());
            for (p, q) in a.iter().zip(b.iter()) {
                out.push(scalar2(jv, p, q, pos, line)?);
            }
            Ok(LangValue::List(out))
        }
        (LangValue::List(a), s) => {
            let mut out = Vec::with_capacity(a.len());
            for p in a.iter() {
                out.push(scalar2(jv, p, s, pos, line)?);
            }
            Ok(LangValue::List(out))
        }
        (s, LangValue::List(b)) => {
            let mut out = Vec::with_capacity(b.len());
            for q in b.iter() {
                out.push(scalar2(jv, s, q, pos, line)?);
            }
            Ok(LangValue::List(out))
        }
        (a, b) => scalar2(jv, a, b, pos, line),
    }
}

fn scalar2(jv: JV, a: &LangValue, b: &LangValue, pos: usize, line: usize) -> Result<LangValue, LangError> {
    let derr = |what: String| jerr(format!("domain error: {what}"), pos, line);
    let pair_f = |a: &LangValue, b: &LangValue| -> Option<(f64, f64)> {
        Some((a.as_f64()?, b.as_f64()?))
    };
    match jv {
        JV::Eq | JV::Ne | JV::Lt | JV::Le | JV::Gt | JV::Ge => {
            let (p, q) = pair_f(a, b).ok_or_else(|| derr(format!("{} on non-numeric", jv.spelling())))?;
            let r = match jv {
                JV::Eq => p == q,
                JV::Ne => p != q,
                JV::Lt => p < q,
                JV::Le => p <= q,
                JV::Gt => p > q,
                _ => p >= q,
            };
            Ok(LangValue::Bool(r))
        }
        JV::Add | JV::Sub | JV::Mul | JV::Pow | JV::Residue | JV::Max | JV::Min => {
            match (a, b) {
                (LangValue::Int(p), LangValue::Int(q)) => {
                    let r = match jv {
                        JV::Add => p.checked_add(*q),
                        JV::Sub => p.checked_sub(*q),
                        JV::Mul => p.checked_mul(*q),
                        JV::Pow => {
                            if *q >= 0 && *q <= 63 {
                                p.checked_pow(*q as u32)
                            } else {
                                None
                            }
                        }
                        JV::Residue => {
                            if *p == 0 {
                                Some(*q)
                            } else {
                                let m = q.rem_euclid(p.abs());
                                Some(if *p < 0 && m != 0 { m + *p } else { m })
                            }
                        }
                        JV::Max => Some((*p).max(*q)),
                        _ => Some((*p).min(*q)),
                    };
                    r.map(LangValue::Int).ok_or_else(|| derr("overflow".into()))
                }
                _ => {
                    let (p, q) = pair_f(a, b).ok_or_else(|| derr(format!("{} on non-numeric", jv.spelling())))?;
                    let r = match jv {
                        JV::Add => p + q,
                        JV::Sub => p - q,
                        JV::Mul => p * q,
                        JV::Pow => p.powf(q),
                        JV::Residue => {
                            if q == 0.0 {
                                p
                            } else if q > 0.0 {
                                p.rem_euclid(q)
                            } else {
                                let m = p.rem_euclid(-q);
                                if m != 0.0 { m + q } else { m }
                            }
                        }
                        JV::Max => p.max(q),
                        _ => p.min(q),
                    };
                    Ok(LangValue::Real(r))
                }
            }
        }
        JV::Div => {
            let (p, q) = pair_f(a, b).ok_or_else(|| derr("% on non-numeric".into()))?;
            if q == 0.0 {
                // gaya J: 0 % 0 = 1, x % 0 = ∞
                if p == 0.0 {
                    Ok(LangValue::Real(1.0))
                } else {
                    Ok(LangValue::Real(f64::INFINITY * p.signum()))
                }
            } else {
                Ok(LangValue::Real(p / q))
            }
        }
        _ => Err(derr(format!("dyadic {}", jv.spelling()))),
    }
}

// ------------------------------------------------------------------ top

/// Evaluasi satu baris (kalimat) J; dukung `name =: expr`.
fn eval_line(toks: &[Tokw], env: &mut HashMap<String, EnvV>) -> Result<LangValue, LangError> {
    if toks.len() >= 2 {
        if let (Tok::Name(name), Tok::Assign) = (&toks[0].t, &toks[1].t) {
            let item = eval_tokens(&toks[2..], env)?;
            let val = match item {
                Item::N(v) => {
                    env.insert(name.clone(), EnvV::N(v.clone()));
                    v
                }
                Item::V(d) => {
                    let desc = d.describe();
                    env.insert(name.clone(), EnvV::V(d));
                    LangValue::Func(desc)
                }
            };
            return Ok(val);
        }
    }
    match eval_tokens(toks, env)? {
        Item::N(v) => Ok(v),
        Item::V(d) => Ok(LangValue::Func(d.describe())),
    }
}

/// Evaluasi sumber J (bisa multi-baris; nilai = kalimat terakhir).
pub fn eval(source: &str) -> Result<LangValue, LangError> {
    let mut env: HashMap<String, EnvV> = HashMap::new();
    let mut last: Option<LangValue> = None;
    for (idx, raw) in source.lines().enumerate() {
        let toks = lex_line(raw, idx + 1)?;
        if toks.is_empty() {
            continue;
        }
        last = Some(eval_line(&toks, &mut env)?);
    }
    Ok(last.unwrap_or(LangValue::Unit))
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

    #[test]
    fn insert_add_and_mul() {
        assert_eq!(ev("+/ 1 2 3"), LangValue::Int(6));
        assert_eq!(ev("*/ 1 2 3 4"), LangValue::Int(24));
    }
    #[test]
    fn no_precedence_right_binding() {
        assert_eq!(ev("3 * 4 + 5"), LangValue::Int(27));
        assert_eq!(ev("2 + 3 * 4"), LangValue::Int(14));
        assert_eq!(ev("10 - 2 + 3"), LangValue::Int(5)); // 10-(2+3), kanan-binding
    }
    #[test]
    fn ints_and_shape_and_tally() {
        assert_eq!(ev("i. 5"), ints(&[0, 1, 2, 3, 4]));
        assert_eq!(ev("$ 1 2 3"), ints(&[3]));
        assert_eq!(ev("$ 5"), ints(&[]));
        assert_eq!(ev("# 2 4 6"), LangValue::Int(3));
    }
    #[test]
    fn fork_monadic_mean() {
        assert_eq!(ev("(+/ % #) 1 2 3"), LangValue::Real(2.0));
        assert_eq!(ev("(+/ % #) 1 2 3 4"), LangValue::Real(2.5));
    }
    #[test]
    fn assigned_verb_reuse() {
        let src = "mean =: +/ % #\nmean 2 4 6";
        assert_eq!(ev(src), LangValue::Real(4.0));
        let src2 = "sum =: +/\nsum 1 2 3";
        assert_eq!(ev(src2), LangValue::Int(6));
    }
    #[test]
    fn bond_left_and_right() {
        assert_eq!(ev("(2 & *) 3"), LangValue::Int(6));
        assert_eq!(ev("(5 & -) 3"), LangValue::Int(2));
    }
    #[test]
    fn atop_monadic_and_dyadic() {
        assert_eq!(ev("(- @ *:) 5"), LangValue::Int(-25));
        assert_eq!(ev("5 (- @ +) 2"), LangValue::Int(-7));
    }
    #[test]
    fn hook_monadic_and_dyadic() {
        assert_eq!(ev("(+ *:) 3"), LangValue::Int(12));
        assert_eq!(ev("2 (+ *:) 3"), LangValue::Int(11));
    }
    #[test]
    fn fork_dyadic() {
        assert_eq!(ev("1 (+ , *) 2"), ints(&[3, 2]));
    }
    #[test]
    fn real_division_and_sqrt() {
        assert_eq!(ev("3 % 2"), LangValue::Real(1.5));
        assert_eq!(ev("%: 16"), LangValue::Real(4.0));
        assert_eq!(ev("-: 5"), LangValue::Real(2.5));
        assert_eq!(ev("-: 8"), LangValue::Int(4));
    }
    #[test]
    fn residue() {
        assert_eq!(ev("7 | 3"), LangValue::Int(3));
        assert_eq!(ev("3 | 7"), LangValue::Int(1));
        assert_eq!(ev("5 | 10"), LangValue::Int(0));
    }
    #[test]
    fn min_max_insert() {
        assert_eq!(ev("<./ 4 1 9"), LangValue::Int(1));
        assert_eq!(ev(">./ 4 1 9"), LangValue::Int(9));
    }
    #[test]
    fn reverse_append() {
        assert_eq!(ev("|. 1 2 3"), ints(&[3, 2, 1]));
        assert_eq!(ev("1 , 2"), ints(&[1, 2]));
        assert_eq!(ev("1 2 , 3 4"), ints(&[1, 2, 3, 4]));
    }
    #[test]
    fn take_drop() {
        assert_eq!(ev("2 {. 1 2 3"), ints(&[1, 2]));
        assert_eq!(ev("2 }. 1 2 3"), ints(&[3]));
        assert_eq!(ev("(0 - 2) }. 1 2 3"), ints(&[1]));
    }
    #[test]
    fn copy_and_rotate() {
        assert_eq!(ev("2 # 1 2 3"), ints(&[1, 1, 2, 2, 3, 3]));
        assert_eq!(ev("1 |. 1 2 3"), ints(&[2, 3, 1]));
    }
    #[test]
    fn reflexive_adverb() {
        assert_eq!(ev("+~ 5"), LangValue::Int(10));
        assert_eq!(ev("(- ~) 5"), LangValue::Int(0));
        assert_eq!(ev("7 (- ~) 3"), LangValue::Int(-4)); // y - x
    }
    #[test]
    fn noun_assignment_reuse() {
        let src = "a =: 5\na + a";
        assert_eq!(ev(src), LangValue::Int(10));
        let src2 = "a =: 5\nb =: a + 1\na =: 10\nb + a";
        assert_eq!(ev(src2), LangValue::Int(16));
    }
    #[test]
    fn floor_ceil_power() {
        assert_eq!(ev("<. 3.7"), LangValue::Int(3));
        assert_eq!(ev(">. 3.2"), LangValue::Int(4));
        assert_eq!(ev("2 ^ 10"), LangValue::Int(1024));
    }
    #[test]
    fn comparisons_and_inc() {
        assert_eq!(ev("2 < 3"), LangValue::Bool(true));
        assert_eq!(ev("2 >= 3"), LangValue::Bool(false));
        assert_eq!(ev("1 2 <= 2 2"), LangValue::List(vec![
            LangValue::Bool(true),
            LangValue::Bool(true)
        ]));
        assert_eq!(ev(">: 4"), LangValue::Int(5));
    }
    #[test]
    fn insert_is_right_folding() {
        assert_eq!(ev("-/ 1 2 3"), LangValue::Int(2)); // 1-(2-3)
        assert_eq!(ev("10 -/ 1 2 3"), LangValue::Int(8)); // 10-(1-(2-3))
    }
    #[test]
    fn scalar_extension_both_ways() {
        assert_eq!(ev("1 2 + 10"), ints(&[11, 12]));
        assert_eq!(ev("10 + 1 2"), ints(&[11, 12]));
        assert_eq!(ev("1 2 + 3 4"), ints(&[4, 6]));
    }
    #[test]
    fn length_error() {
        let e = is_err("1 2 + 1 2 3");
        assert!(e.message.contains("length error"), "{}", e.message);
    }
    #[test]
    fn tally_domain_error() {
        let e = is_err("# 3");
        assert!(e.message.contains("domain error"), "{}", e.message);
    }
    #[test]
    fn parse_error_has_position() {
        let e = is_err("3 +");
        assert!(e.message.contains("syntax error"), "{}", e.message);
        assert!(e.line >= 1);
    }
    #[test]
    fn unbound_name_is_value_error() {
        let e = is_err("1 + foo");
        assert!(e.message.contains("value error"), "{}", e.message);
        assert!(e.position > 0);
    }
    #[test]
    fn comments_ignored() {
        assert_eq!(ev("NB. hanya komentar"), LangValue::Unit);
        assert_eq!(ev("2 + 2 NB. jumlah"), LangValue::Int(4));
    }
    #[test]
    fn negative_literals() {
        assert_eq!(ev("-5 + 3"), LangValue::Int(-2));
        assert_eq!(ev("3 - 5"), LangValue::Int(-2));
        assert_eq!(ev("2 * -3"), LangValue::Int(-6));
    }
    #[test]
    fn index_of() {
        assert_eq!(ev("2 3 i. 3"), LangValue::Int(1));
        assert_eq!(ev("2 3 i. 9"), LangValue::Int(2));
    }
    #[test]
    fn monadic_neg_map_over_list() {
        assert_eq!(ev("- 1 2 3"), ints(&[-1, -2, -3]));
        assert_eq!(ev("|. -3"), LangValue::Int(-3));
    }
    #[test]
    fn square_and_mag() {
        assert_eq!(ev("*: 7"), LangValue::Int(49));
        assert_eq!(ev("| -8"), LangValue::Int(8));
    }
    #[test]
    fn paren_noun_expression() {
        assert_eq!(ev("(2 + 3) * 2"), LangValue::Int(10));
        assert_eq!(ev("3 * (4 + 5)"), LangValue::Int(27));
    }
    #[test]
    fn train_of_three_unparenthesized() {
        assert_eq!(ev("+/ % # 1 2 3"), LangValue::Real(2.0));
    }
    #[test]
    fn bare_verb_sentence_returns_func() {
        match ev("sum =: +/") {
            LangValue::Func(s) => assert!(s.contains('+'), "{s}"),
            other => panic!("expected Func, got {other:?}"),
        }
    }
    #[test]
    fn empty_source_is_unit() {
        assert_eq!(ev(""), LangValue::Unit);
        assert_eq!(ev("   "), LangValue::Unit);
    }

    // ---- dyadic i. (index-of) lanjutan ----

    #[test]
    fn index_of_multi_and_missing() {
        assert_eq!(ev("2 3 4 i. 2 9"), ints(&[0, 3])); // tidak ketemu = panjang
        assert_eq!(ev("2 3 i. 2 3"), ints(&[0, 1]));
    }

    // ---- #. base decode ----

    #[test]
    fn base_decode_monadic() {
        assert_eq!(ev("#. 1 0 1"), LangValue::Int(5));
        assert_eq!(ev("#. 1 1 1 1"), LangValue::Int(15));
        assert_eq!(ev("#. 0"), LangValue::Int(0));
        assert_eq!(ev("#. 1"), LangValue::Int(1));
    }

    #[test]
    fn base_decode_dyadic() {
        assert_eq!(ev("2 #. 1 0 1"), LangValue::Int(5));
        assert_eq!(ev("8 #. 7 7"), LangValue::Int(63));
        assert_eq!(ev("10 #. 2 5"), LangValue::Int(25));
        assert_eq!(ev("2 #. 3"), LangValue::Int(3)); // 1 digit
        // mixed radix: 24 60 60 #. 1 2 3 = 1*3600 + 2*60 + 3
        assert_eq!(ev("24 60 60 #. 1 2 3"), LangValue::Int(3723));
    }

    #[test]
    fn base_decode_length_error() {
        let e = is_err("2 3 #. 1 2 3 4");
        assert!(e.message.contains("length error"), "{}", e.message);
    }

    // ---- #: antibase ----

    #[test]
    fn antibase_monadic() {
        assert_eq!(ev("#: 5"), ints(&[1, 0, 1]));
        assert_eq!(ev("#: 11"), ints(&[1, 0, 1, 1]));
        assert_eq!(ev("#: 0"), ints(&[0]));
        // roundtrip: 2 #. (#: y) == y
        assert_eq!(ev("2 #. #: 11"), LangValue::Int(11));
    }

    #[test]
    fn antibase_dyadic() {
        assert_eq!(ev("2 #: 11"), ints(&[1, 0, 1, 1]));
        assert_eq!(ev("3 #: 7"), ints(&[2, 1]));
        assert_eq!(ev("3 #. 3 #: 7"), LangValue::Int(7));
        // tabel: tiap elemen y di-antibase
        assert_eq!(
            ev("2 #: 1 2 3"),
            LangValue::List(vec![ints(&[0, 1]), ints(&[1, 0]), ints(&[1, 1])])
        );
    }

    #[test]
    fn antibase_domain_errors() {
        let e = is_err("#: -1");
        assert!(e.message.contains("domain error"), "{}", e.message);
        let e = is_err("1 #: 5");
        assert!(e.message.contains("domain error"), "{}", e.message);
    }

    // ---- $ reshape dyadik ----

    fn mat(rows: &[&[i64]]) -> LangValue {
        LangValue::Matrix(
            rows.iter()
                .map(|r| r.iter().map(|&v| LangValue::Int(v)).collect())
                .collect(),
        )
    }

    #[test]
    fn reshape_dyadic() {
        assert_eq!(ev("2 3 $ i. 6"), mat(&[&[0, 1, 2], &[3, 4, 5]]));
        // isi siklik
        assert_eq!(ev("2 2 $ 1 2 3"), mat(&[&[1, 2], &[3, 1]]));
        assert_eq!(ev("2 3 $ 5"), mat(&[&[5, 5, 5], &[5, 5, 5]]));
        // 1 dimensi tetap list
        assert_eq!(ev("3 $ 4"), ints(&[4, 4, 4]));
        assert_eq!(ev("4 $ 1 2"), ints(&[1, 2, 1, 2]));
    }

    #[test]
    fn shape_tally_matrix() {
        assert_eq!(ev("$ 2 3 $ i. 6"), ints(&[2, 3]));
        assert_eq!(ev("# 2 3 $ i. 6"), LangValue::Int(2));
    }

    #[test]
    fn reshape_rank_error() {
        let e = is_err("2 2 2 $ 1");
        assert!(e.message.contains("rank"), "{}", e.message);
        let e = is_err("i. 2 2 2");
        assert!(e.message.contains("rank"), "{}", e.message);
    }

    // ---- |: transpose ----

    #[test]
    fn transpose_matrix() {
        assert_eq!(ev("|: 2 3 $ i. 6"), LangValue::Matrix(vec![
            vec![LangValue::Int(0), LangValue::Int(3)],
            vec![LangValue::Int(1), LangValue::Int(4)],
            vec![LangValue::Int(2), LangValue::Int(5)],
        ]));
        // double transpose = identitas (pakai kurung; tanpa kurung `|: |:`
        // membentuk hook, gaya J)
        assert_eq!(ev("|: (|: 2 3 $ i. 6)"), mat(&[&[0, 1, 2], &[3, 4, 5]]));
        // rank-1: identitas
        assert_eq!(ev("|: 1 2 3"), ints(&[1, 2, 3]));
    }

    // ---- ; raze & , ravel ----

    #[test]
    fn raze_and_ravel() {
        // raze dengan kurung (tanpa kurung `; i. 2 2` membentuk hook -> link)
        assert_eq!(ev("; (i. 2 2)"), ints(&[0, 1, 2, 3]));
        assert_eq!(ev(", 2 3 $ i. 6"), ints(&[0, 1, 2, 3, 4, 5]));
        assert_eq!(ev(", 5"), ints(&[5]));
        assert_eq!(ev(", 1 2"), ints(&[1, 2]));
    }

    #[test]
    fn dyadic_link_and_raze_roundtrip() {
        // link `x ; y` = List [x, y] (aproksimasi box: elemen list tetap nested)
        assert_eq!(
            ev("1 ; 2 3"),
            LangValue::List(vec![LangValue::Int(1), ints(&[2, 3])])
        );
        // raze membuka satu tingkat nesting
        assert_eq!(ev("; (1 ; 2 3)"), ints(&[1, 2, 3]));
        // hook `; i. 3` = 3 ; (i. 3)
        assert_eq!(
            ev("; i. 3"),
            LangValue::List(vec![LangValue::Int(3), ints(&[0, 1, 2])])
        );
    }

    // ---- aritmetika matrix ----

    #[test]
    fn matrix_arithmetic() {
        assert_eq!(ev("(2 2 $ i. 4) + 10"), mat(&[&[10, 11], &[12, 13]]));
        assert_eq!(ev("- 2 2 $ i. 4"), mat(&[&[0, -1], &[-2, -3]]));
        assert_eq!(ev("(2 2 $ i. 4) + 2 2 $ i. 4"), mat(&[&[0, 2], &[4, 6]]));
        assert_eq!(ev("(2 2 $ i. 4) < 2"), LangValue::Matrix(vec![
            vec![LangValue::Bool(true), LangValue::Bool(true)],
            vec![LangValue::Bool(false), LangValue::Bool(false)],
        ]));
        let e = is_err("(2 2 $ i. 4) + 3 3 $ 1");
        assert!(e.message.contains("length error"), "{}", e.message);
    }

    #[test]
    fn matrix_row_verbs() {
        // monadik {. } }. |. bekerja per baris
        assert_eq!(ev("{. 2 3 $ i. 6"), ints(&[0, 1, 2]));
        assert_eq!(ev("}. 2 3 $ i. 6"), mat(&[&[3, 4, 5]]));
        assert_eq!(ev("|. 2 3 $ i. 6"), mat(&[&[3, 4, 5], &[0, 1, 2]]));
        assert_eq!(ev("1 |. i. 3 2"), mat(&[&[2, 3], &[4, 5], &[0, 1]]));
        // dyadik take/drop per baris dengan pad baris nol
        assert_eq!(ev("3 {. 2 3 $ i. 6"), mat(&[&[0, 1, 2], &[3, 4, 5], &[0, 0, 0]]));
        assert_eq!(ev("1 }. i. 3 2"), mat(&[&[2, 3], &[4, 5]]));
        // copy per baris
        assert_eq!(ev("2 # 2 2 $ 1 2"), LangValue::Matrix(vec![
            vec![LangValue::Int(1), LangValue::Int(2)],
            vec![LangValue::Int(1), LangValue::Int(2)],
            vec![LangValue::Int(1), LangValue::Int(2)],
            vec![LangValue::Int(1), LangValue::Int(2)],
        ]));
    }

    // ---- adverb \ (prefix scan & infix) ----

    #[test]
    fn prefix_scan_adverb() {
        assert_eq!(ev("+/\\ 1 2 3"), ints(&[1, 3, 6]));
        assert_eq!(ev("*/\\ 1 2 3"), ints(&[1, 2, 6]));
        assert_eq!(ev("-/\\ 10 3 1"), ints(&[10, 7, 8])); // fold kanan: 10-(3-1)
        assert_eq!(ev("<./\\ 3 1 2"), ints(&[3, 1, 1]));
        assert_eq!(ev(">./\\ 3 1 2"), ints(&[3, 3, 3]));
        assert_eq!(ev("+/\\ 5"), LangValue::Int(5));
    }

    #[test]
    fn infix_windows_adverb() {
        assert_eq!(ev("2 +\\ 1 2 3"), ints(&[3, 5]));
        assert_eq!(ev("2 */\\ 1 2 3 4"), ints(&[2, 6, 12]));
        assert_eq!(ev("1 +\\ 1 2 3"), ints(&[1, 2, 3]));
        let e = is_err("0 +\\ 1 2 3");
        assert!(e.message.contains("domain error"), "{}", e.message);
    }

    #[test]
    fn assigned_prefix_adverb_verb() {
        let src = "msum =: +/\\\nmsum 1 2 3";
        assert_eq!(ev(src), ints(&[1, 3, 6]));
    }

    // ---- trains lanjutan: parity, sarang, elemen verb turunan ----

    #[test]
    fn train_parity_with_explicit_form() {
        let tacit = ev("(+/ % #) 1 2 3");
        assert_eq!(tacit, LangValue::Real(2.0));
        // bentuk eksplisit (monad diaplikasi dulu) harus memberi hasil sama
        assert_eq!(tacit, ev("(+/ 1 2 3) % (# 1 2 3)"));
        assert_eq!(tacit, ev("(+/ 1 2 3) % # 1 2 3"));
        assert_eq!(ev("(+/ % #) 2 4 9"), LangValue::Real(5.0));
    }

    #[test]
    fn monadic_hook_spelling() {
        // (f g) y = y f (g y)
        assert_eq!(ev("(- %) 4"), LangValue::Real(3.75)); // 4 - (% 4)
        assert_eq!(ev("(- %:) 9"), LangValue::Real(6.0)); // 9 - %:9
        assert_eq!(ev("(% +:) 5"), LangValue::Real(0.5)); // 5 % (+: 5)
        assert_eq!(ev("2 (- %:) 9"), LangValue::Real(-1.0)); // 2 - %:9
    }

    #[test]
    fn dyadic_fork_applies_both_args() {
        // (f g h) x y = (x f y) g (x h y)
        assert_eq!(ev("5 (+ * -) 2"), LangValue::Int(21)); // (5+2) * (5-2)
    }

    #[test]
    fn train_of_bonded_verbs() {
        // elemen train boleh verb hasil bond: 5 %&2 (+&1 5) = 5 % 2
        assert_eq!(ev("(%&2 +&1) 5"), LangValue::Real(2.5));
    }

    #[test]
    fn four_verb_train_folds_like_j() {
        // f g h i = f g (h i): (1+2) , (1 - (| 2))
        assert_eq!(ev("1 (+ , - |) 2"), ints(&[3, -1]));
    }

    #[test]
    fn nested_train_with_inner_hook() {
        // ((+ *:) - |) 4 = ((4 + *:4) - (| 4)) = 20 - 4
        assert_eq!(ev("((+ *:) - |) 4"), LangValue::Int(16));
    }

    #[test]
    fn nested_train_with_inner_fork() {
        // ((+/ % #) , #) 1 2 3 = (rata-rata , jumlah-elemen)
        assert_eq!(
            ev("((+/ % #) , #) 1 2 3"),
            LangValue::List(vec![LangValue::Real(2.0), LangValue::Int(3)])
        );
    }

    #[test]
    fn parenthesized_right_element_of_hook() {
        // `- (|.)` : operand kanan hook berupa frasa dalam kurung
        assert_eq!(ev("(- (|.)) 1 2 3"), ints(&[-2, 0, 2]));
    }

    #[test]
    fn train_elements_from_adverbs_and_identity() {
        // `]` dan `+/` sebagai elemen fork: tiap elemen dibagi jumlahnya
        assert_eq!(
            ev("(] % +/) 2 3"),
            LangValue::List(vec![LangValue::Real(0.4), LangValue::Real(0.6)])
        );
    }

    #[test]
    fn identity_verbs_left_right() {
        assert_eq!(ev("[ 7"), LangValue::Int(7));
        assert_eq!(ev("] 7"), LangValue::Int(7));
        assert_eq!(ev("4 [ 9"), LangValue::Int(4));
        assert_eq!(ev("4 ] 9"), LangValue::Int(9));
    }

    // ---- konjungsi @: dan &: ----

    #[test]
    fn atop_at_colon() {
        assert_eq!(ev("(- @: *:) 5"), LangValue::Int(-25));
        assert_eq!(ev("5 (- @: +) 2"), LangValue::Int(-7)); // -(5+2)
    }

    #[test]
    fn appose_amp_colon() {
        // f &: g = appose: monad f(g y), diad (g x) f (g y)
        assert_eq!(ev("(- &: *:) 4"), LangValue::Int(-16));
        assert_eq!(ev("5 (- &: *:) 2"), LangValue::Int(21)); // (5*:) - (2*:)
        assert_eq!(ev("2 (+ &: >:) 3"), LangValue::Int(7)); // (2+1) + (3+1)
        // bond noun tetap didukung
        assert_eq!(ev("(2 &: *) 3"), LangValue::Int(6));
        assert_eq!(ev("(* &: 2) 3"), LangValue::Int(6));
    }

    // ---- frasa train rumpang ----

    #[test]
    fn single_verb_in_parens_is_func() {
        match ev("(+)") {
            LangValue::Func(s) => assert_eq!(s, "+"),
            other => panic!("expected Func, got {other:?}"),
        }
        match ev("(+/)") {
            LangValue::Func(s) => assert_eq!(s, "+/"),
            other => panic!("expected Func, got {other:?}"),
        }
    }

    #[test]
    fn noun_leading_phrase_is_clean_error() {
        // frasa kurung yang tak bisa direduksi -> syntax error berposisi
        let e = is_err("(1 +) 2");
        assert!(e.message.contains("syntax error"), "{}", e.message);
        assert!(e.position > 0);
        let e = is_err("(1 2 +)");
        assert!(e.message.contains("syntax error"), "{}", e.message);
        assert!(e.position > 0);
    }
}

