//! VM kmini — stack machine yang mengeksekusi `Bytecode`.
//!
//! Environment: `HashMap<String, ProgValue>` lokal per evaluasi (frisk per
//! `run`; tidak ada closure/scope global antar-evaluasi).
//!
//! Semantik primitif kmini (ringkasan — dokumen penuh di kmini/mod.rs):
//! - Dyadik: `+ - * %` aritmetika float (vektor bila salah satu sisi list;
//!   `%` div-by-0 → error), `!` modulo (`x!y` = y mod x, ala K), `|` max,
//!   `&` min, `< > <= >= = !=` perbandingan (→ Bool, vektor di list),
//!   `,` concat (atom otomatis di-enlist), `#` take (`n#y`).
//! - Monadik: `-` negasi, `%` reciproke, `_` abs, `~` not, `|` reverse,
//!   `#` count, `!` enumerate (`!n` = 0..n-1), `*` first, `,` enlist.
//! - Adverb (diekspansi compiler jadi opcode khusus):
//!   `p'` each (monadik: map per elemen; dyadik: pairwise/broadcast),
//!   `p/` fold KIRI (monadik tanpa nilai awal; dyadik `x p/ y` pakai nilai
//!   awal x), `p\` prefix-scan fold kiri (dyadik `x p\ y` mulai dari x).
//!
//! Error runtime dikembalikan sebagai `String` (pemanggil di kmini/mod.rs
//! memetakannya ke `ProgError::Runtime { code: -1, stderr }`).

use std::collections::HashMap;

use super::compiler::{Bytecode, Op};
use super::lexer::Prim;
use crate::runner::ProgValue as Val;

mod ops;
use ops::*;

/// Nilai internal VM = `ProgValue` langsung (varian Matrix/Unit tidak
/// dihasilkan kmini; Matrix hanya muncul bila pemanggil mengonversi list
/// of list yang rektangular — kmini mengembalikan list of list apa adanya).
pub type RtError = String;

/// Jalankan bytecode; hasil = nilai teratas stack saat Halt (atau Unit bila
/// program kosong). Tidak pernah panic.
pub fn run(prog: &Bytecode) -> Result<Val, RtError> {
    let mut env: HashMap<String, Val> = HashMap::new();
    let mut stack: Vec<Val> = Vec::new();

    for op in &prog.ops {
        match op {
            Op::Const(v) => stack.push(v.clone()),
            Op::Load(name) => {
                let v = env
                    .get(name)
                    .cloned()
                    .ok_or_else(|| format!("variabel '{name}' tidak terdefinisi"))?;
                stack.push(v);
            }
            Op::Store(name) => {
                let v = pop(&mut stack)?;
                env.insert(name.clone(), v.clone());
                stack.push(v);
            }
            Op::List(n) => {
                if stack.len() < *n {
                    return Err("stack underflow saat menyusun list".into());
                }
                let items = stack.split_off(stack.len() - n);
                stack.push(Val::List(items));
            }
            Op::Mon(p) => {
                let a = pop(&mut stack)?;
                stack.push(monad(*p, &a)?);
            }
            Op::Dy(p) => {
                let b = pop(&mut stack)?;
                let a = pop(&mut stack)?;
                stack.push(dyad(*p, &a, &b)?);
            }
            Op::EachMon(p) => {
                let a = pop(&mut stack)?;
                stack.push(each_mon(*p, &a)?);
            }
            Op::EachDy(p) => {
                let b = pop(&mut stack)?;
                let a = pop(&mut stack)?;
                stack.push(each_dyad(*p, &a, &b)?);
            }
            Op::Fold(p) => {
                let a = pop(&mut stack)?;
                stack.push(fold_mon(*p, &a)?);
            }
            Op::Scan(p) => {
                let a = pop(&mut stack)?;
                stack.push(scan_mon(*p, &a)?);
            }
            Op::DyFold(p) => {
                let b = pop(&mut stack)?;
                let a = pop(&mut stack)?;
                stack.push(fold_dyad(*p, &a, &b)?);
            }
            Op::DyScan(p) => {
                let b = pop(&mut stack)?;
                let a = pop(&mut stack)?;
                stack.push(scan_dyad(*p, &a, &b)?);
            }
            Op::Halt => break,
        }
    }

    Ok(stack.pop().unwrap_or(Val::Unit))
}

fn pop(stack: &mut Vec<Val>) -> Result<Val, RtError> {
    stack.pop().ok_or_else(|| "stack underflow".to_string())
}

// ---------------------------------------------------------------------------
// Koersi & utilitas nilai
// ---------------------------------------------------------------------------

/// Koersi ke f64: Bool → 0/1; selain itu error.
pub(super) fn num(v: &Val) -> Result<f64, RtError> {
    match v {
        Val::Number(n) => Ok(*n),
        Val::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        other => Err(format!("butuh angka, dapat {}", kind(other))),
    }
}

/// Nama jenis nilai untuk pesan error.
pub(super) fn kind(v: &Val) -> &'static str {
    match v {
        Val::Number(_) => "angka",
        Val::Bool(_) => "bool",
        Val::Text(_) => "teks",
        Val::List(_) => "list",
        Val::Matrix(_) => "matrix",
        Val::Unit => "unit",
    }
}

/// Angka bulat ber-tanda (untuk take negatif ditolak di pemanggil).
pub(super) fn int(v: &Val, what: &str) -> Result<i64, RtError> {
    let n = num(v)?;
    if n.fract() != 0.0 || n.abs() >= 9e15 {
        return Err(format!("{what}: butuh bilangan bulat, dapat {n}"));
    }
    Ok(n as i64)
}

/// Batas aman enumerate (hindari OOM pada `!999999999`).
pub(super) const ENUM_LIMIT: usize = 1_000_000;

/// Angka/list → Vec<Val>: atom di-enlist (dipakai concat).
pub(super) fn to_items(v: &Val) -> Vec<Val> {
    match v {
        Val::List(xs) => xs.clone(),
        other => vec![other.clone()],
    }
}

#[cfg(test)]
mod tests;
