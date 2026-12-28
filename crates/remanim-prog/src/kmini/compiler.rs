//! Compiler kmini — AST (`Program`) → bytecode stack-machine.
//!
//! Desain: adverb TIDAK di-compile menjadi jump/loop; melainkan DIEKSPANSI
//! menjadi opcode khusus (`EachMon`, `EachDy`, `Fold`, `Scan`, `DyFold`,
//! `DyScan`) yang semantiknya diimplement VM (vm.rs). Ini membuat bytecode
//! tetap linear dan mudah didisassemble.
//!
//! Konvensi stack:
//! - `Dy(p)`: push kiri dulu, lalu kanan; `Dy` pop kanan (top), pop kiri.
//! - `List(n)`: n nilai teratas (urutan push: item pertama paling bawah)
//!   digabung menjadi satu `ProgValue::List`.
//! - `Store(name)`: pop nilai, simpan ke environment, lalu PUSH KEMBALI —
//!   sehingga nilai ekspresi assignment = nilai yang di-assign (ala K,
//!   `a:5` bernilai 5).
//! - Peephole kecil: `Mon(Sub)` tepat setelah `Const(Number(n))` dilipat
//!   menjadi `Const(-n)` supaya literal negatif `-5` efisien.

use super::lexer::Prim;
use super::parser::{Expr, Program, Verb};
use crate::runner::ProgValue as Val;
use std::fmt;

/// Satu instruksi bytecode kmini.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// Push konstanta (angka/string).
    Const(Val),
    /// Push nilai variabel dari environment.
    Load(String),
    /// Pop nilai, simpan ke environment, push kembali.
    Store(String),
    /// Pop n nilai → push satu List (urutan item sesuai urutan push).
    List(usize),
    /// Aplikasi monadik primitif: pop 1 → push hasil.
    Mon(Prim),
    /// Aplikasi dyadik primitif: pop 2 (kanan dulu) → push hasil.
    Dy(Prim),
    /// Each monadik `p'`: pop arg; bila list → map monadik per elemen.
    EachMon(Prim),
    /// Each dyadik `p'`: pop kanan & kiri; pairwise/broadcast per elemen.
    EachDy(Prim),
    /// Fold kiri monadik `p/`: pop list → lipat (tanpa nilai awal).
    Fold(Prim),
    /// Prefix-scan monadik `p\`: pop list → daftar hasil prefix.
    Scan(Prim),
    /// Fold kiri dyadik `x p/ y`: pop list y & nilai awal x → lipat.
    DyFold(Prim),
    /// Prefix-scan dyadik `x p\ y`: pop list y & nilai awal x → daftar prefix.
    DyScan(Prim),
    /// Akhir program; nilai teratas stack = hasil eksekusi.
    Halt,
}

/// Bytecode program kmini.
#[derive(Debug, Clone, PartialEq)]
pub struct Bytecode {
    pub ops: Vec<Op>,
}

/// Compile Program → Bytecode (infallible: semua nama/verb lolos compile,
/// validasi semantik dilakukan VM saat runtime).
pub fn compile(prog: &Program) -> Bytecode {
    let mut ops = Vec::new();
    for e in &prog.exprs {
        compile_expr(e, &mut ops);
    }
    ops.push(Op::Halt);
    Bytecode { ops }
}

fn compile_expr(e: &Expr, ops: &mut Vec<Op>) {
    match e {
        Expr::Const(v) => ops.push(Op::Const(v.clone())),
        Expr::Var(name) => ops.push(Op::Load(name.clone())),
        Expr::List(items) => {
            for it in items {
                compile_expr(it, ops);
            }
            ops.push(Op::List(items.len()));
        }
        Expr::Assign(name, val) => {
            compile_expr(val, ops);
            ops.push(Op::Store(name.clone()));
        }
        Expr::Mon(verb, arg) => compile_mon(verb, arg, ops),
        Expr::Dyad(verb, l, r) => {
            compile_expr(l, ops);
            compile_expr(r, ops);
            ops.push(match verb {
                Verb::Prim(p) => Op::Dy(*p),
                Verb::Each(p) => Op::EachDy(*p),
                Verb::Fold(p) => Op::DyFold(*p),
                Verb::Scan(p) => Op::DyScan(*p),
            });
        }
    }
}

fn compile_mon(verb: &Verb, arg: &Expr, ops: &mut Vec<Op>) {
    // Peephole: lipat negasi konstanta menjadi konstanta negatif.
    if let (Verb::Prim(Prim::Sub), Expr::Const(Val::Number(n))) = (verb, arg) {
        ops.push(Op::Const(Val::Number(-n)));
        return;
    }
    compile_expr(arg, ops);
    ops.push(match verb {
        Verb::Prim(p) => Op::Mon(*p),
        Verb::Each(p) => Op::EachMon(*p),
        Verb::Fold(p) => Op::Fold(*p),
        Verb::Scan(p) => Op::Scan(*p),
    });
}

/// Disassemble bytecode menjadi teks multi-baris (untuk debugging & test).
/// Tidak pernah panic.
pub fn disassemble(prog: &Bytecode) -> String {
    let mut s = format!("kmini bytecode ({} op):\n", prog.ops.len());
    for (i, op) in prog.ops.iter().enumerate() {
        s.push_str(&format!("  {i:04}  {}\n", fmt_op(op)));
    }
    s
}

/// Format satu opcode secara ringkas (bukan derive Debug penuh).
fn fmt_op(op: &Op) -> String {
    match op {
        Op::Const(v) => format!("Const({v:?})"),
        Op::Load(name) => format!("Load({name})"),
        Op::Store(name) => format!("Store({name})"),
        Op::List(n) => format!("List({n})"),
        Op::Mon(p) => format!("Mon({})", p.symbol()),
        Op::Dy(p) => format!("Dy({})", p.symbol()),
        Op::EachMon(p) => format!("EachMon({}{})", p.symbol(), super::lexer::Adverb::Each.symbol()),
        Op::EachDy(p) => format!("EachDy({}{})", p.symbol(), super::lexer::Adverb::Each.symbol()),
        Op::Fold(p) => format!("Fold({}{})", p.symbol(), super::lexer::Adverb::Fold.symbol()),
        Op::Scan(p) => format!("Scan({}{})", p.symbol(), super::lexer::Adverb::Scan.symbol()),
        Op::DyFold(p) => format!("DyFold({}{})", p.symbol(), super::lexer::Adverb::Fold.symbol()),
        Op::DyScan(p) => format!("DyScan({}{})", p.symbol(), super::lexer::Adverb::Scan.symbol()),
        Op::Halt => "Halt".to_string(),
    }
}

impl fmt::Display for Bytecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&disassemble(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::ProgValue as V;

    /// Urutan opcode `2+2*3`: Const 2, Const 2, Const 3, Dy(*), Dy(+) —
    /// Dy(*) di-compile lebih dulu (kanan diproses setelah kiri di stack).
    #[test]
    fn compiles_right_to_left_shape() {
        let b = compile(&super::super::parser::parse_src("2+2*3").unwrap());
        assert_eq!(
            b.ops,
            vec![
                Op::Const(V::Number(2.0)),
                Op::Const(V::Number(2.0)),
                Op::Const(V::Number(3.0)),
                Op::Dy(Prim::Mul),
                Op::Dy(Prim::Add),
                Op::Halt
            ]
        );
    }

    /// Assignment menghasilkan Store yang mempertahankan nilai di stack.
    #[test]
    fn compiles_store() {
        let b = compile(&super::super::parser::parse_src("a:5").unwrap());
        assert_eq!(b.ops[0], Op::Const(V::Number(5.0)));
        assert_eq!(b.ops[1], Op::Store("a".into()));
        assert_eq!(b.ops[2], Op::Halt);
    }

    /// Adverb diekspansi jadi opcode khusus (bukan jump/loop).
    #[test]
    fn compiles_adverbs_to_special_ops() {
        let b = compile(&super::super::parser::parse_src("+/!5").unwrap());
        assert_eq!(b.ops[0], Op::Const(V::Number(5.0)));
        assert_eq!(b.ops[1], Op::Mon(Prim::Mod));
        assert_eq!(b.ops[2], Op::Fold(Prim::Add));

        let b2 = compile(&super::super::parser::parse_src("10+'(1;2)").unwrap());
        assert!(b2.ops.contains(&Op::EachDy(Prim::Add)));

        let b3 = compile(&super::super::parser::parse_src("+\\!5").unwrap());
        assert!(b3.ops.contains(&Op::Scan(Prim::Add)));
    }

    /// Peephole: `-5` menjadi satu Const negatif.
    #[test]
    fn folds_negative_const() {
        let b = compile(&super::super::parser::parse_src("-5").unwrap());
        assert_eq!(b.ops, vec![Op::Const(V::Number(-5.0)), Op::Halt]);
    }

    /// List literal: Const tiap item lalu List(n).
    #[test]
    fn compiles_list_literal() {
        let b = compile(&super::super::parser::parse_src("(1;2;3)").unwrap());
        assert_eq!(
            b.ops,
            vec![
                Op::Const(V::Number(1.0)),
                Op::Const(V::Number(2.0)),
                Op::Const(V::Number(3.0)),
                Op::List(3),
                Op::Halt
            ]
        );
    }

    /// disassemble tidak panic, berisi nama opcode, dan Halt ada di output.
    #[test]
    fn disassemble_contains_opcodes() {
        let b = compile(&super::super::parser::parse_src("a:5\na+'(1;2)").unwrap());
        let d = disassemble(&b);
        assert!(d.contains("Const"));
        assert!(d.contains("Store(a)"));
        assert!(d.contains("Load(a)"));
        assert!(d.contains("EachDy"));
        assert!(d.contains("EachDy(+')"));
        assert!(d.contains("Halt"));
    }

    /// DyFold untuk fold dengan nilai awal `10+/!5`... (dyadik fold)
    #[test]
    fn compiles_dyadic_fold() {
        let b = compile(&super::super::parser::parse_src("0+/!5").unwrap());
        assert!(b.ops.contains(&Op::DyFold(Prim::Add)));
    }
}
