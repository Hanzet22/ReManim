//! kmini — mini-K embedded: interpreter + compiler murni Rust (tanpa
//! binary eksternal). Pipeline: **token → parse → compile → VM stack**.
//!
//! # Subset K yang didukung kmini 0.1.0
//!
//! ## Semantik evaluasi
//! - **Kanan-ke-kiri** seperti K/q asli: semua dyadik satu level presedensi,
//!   kanan-asosiatif. `2+2*3` = `2+(2*3)` = 8; `2*3+2` = `2*(3+2)` = 10;
//!   `1-2-3` = `1-(2-3)` = 2.
//! - **Monadik mengikat lebih kuat** dari dyadik: `!5+2` = `(!5)+2` = 7.
//! - Grouping `( ... )` menimpa presedensi; bila berisi beberapa ekspresi
//!   dipisah `;` menjadi **list literal** `(1;2;3)` (minimal 1 elemen).
//! - Nilai `eval` = nilai ekspresi TERAKHIR (statement dipisah `;` atau
//!   newline; satu ekspresi harus satu baris).
//! - Assignment `nama: expr` (boleh berantai `a:b:5`); nilai ekspresi
//!   assignment = nilai yang di-assign. Environment frisk per evaluasi.
//!
//! ## Nilai
//! - `Number(f64)` (integer & float), `Bool` (literal `true`/`false` dan hasil
//!   perbandingan; dikonversi 0/1 otomatis dalam aritmetika), `Text` (string
//!   literal `"abc"` dengan escape `\" \\ \n \t`), `List` rekursif (`(1;(2;3))`).
//! - `Matrix` TIDAK dihasilkan kmini — list of list cukup.
//!
//! ## Primitif monadik
//! | Simbol | Makna | Contoh |
//! |--------|-------|--------|
//! | `-` | negasi | `-5` = -5 |
//! | `%` | reciproke (1/x) | `%4` = 0.25 |
//! | `_` | abs | `_-3` = 3 |
//! | `~` | not (angka: x==0) | `~0` = true |
//! | `|` | reverse list | `|(1;2)` = (2;1) |
//! | `#` | count | `#(1;2;3)` = 3 |
//! | `!` | enumerate 0..n-1 (maks 1e6) | `!3` = (0;1;2) |
//! | `*` | first | `*(2;5)` = 2 |
//! | `,` | enlist | `,5` = (5;) |
//!
//! ## Primitif dyadik (semua vektor otomatis ke list, pairwise/broadcast,
//! kecuali `,` dan `#`)
//! | Simbol | Makna | Contoh |
//! |--------|-------|--------|
//! | `+ - * %` | tambah/kurang/kali/bagi float | `2%4` = 0.5 |
//! | `!` | modulo ala K: `x!y` = y mod x | `2!5` = 1 |
//! | `|` | max | `2|5` = 5 |
//! | `&` | min | `2&5` = 2 |
//! | `< > <= >=` | perbandingan → Bool | `2<3` = true |
//! | `= !=` | sama/tidak-sama | `2!=3` = true |
//! | `,` | concat (atom di-enlist) | `1,(2;3)` = (1;2;3) |
//! | `#` | take: `n#y` (atom y → replicate) | `2#(7;8;9)` = (7;8) |
//!
//! Error aritmetika: pembagian/modulo dengan nol → `ProgError::Runtime`.
//!
//! ## Adverb (melekat pada verb; maksimal satu per verb)
//! | Adverb | Monadic | Dyadic |
//! |--------|---------|--------|
//! | `'` each | map verb per elemen: `-'(1;2;3)`, `#'((1;2);(3;4;5))` | pairwise/broadcast: `10+'(1;2)` = (11;12) |
//! | `/` **fold KIRI** (bukan fold kanan) | tanpa nilai awal: `+/!5` = 10, `*/!5` = 0 (enumerate diawali 0) | nilai awal x: `100+/!3` = 103 |
//! | `\` prefix-scan fold kiri | `+\!5` = (0;1;3;6;10) | nilai awal x: `1+\!3` = (2;4;7) |
//!
//! `,/(1;(2;3))` menggabung satu level → (1;2;3) (concat kiri berulang;
//! atom kiri di-enlist tiap langkah).
//!
//! ## Keterbatasan (roadmap lanjutan)
//! - **Komentar tidak didukung** (disengaja): `/` sudah dipakai adverb fold,
//!   jadi tidak ada ambiguitas komentar-baris.
//! - Tidak ada dyadik `&`/`~`/`_`, tak ada verbatim/lambda `(+/)'`,
//!   indexing `x[i]`, projection, string formatting, I/O.
//! - Satu ekspresi harus satu baris (newline = pemisah statement).
//! - Angka tanpa notasi ilmiah; float presisi f64 biasa.
//! - Roadmap: `&` monadik (where), dyadik `!` reshape, indexing, lambda
//!   `{...}`, `if/else` ala K (`$[...]`), dan konversi list-of-list rektanguler
//!   ke `ProgValue::Matrix` di level display.
//!
//! # Contoh
//! ```
//! use remanim_prog::{k_eval, ProgValue};
//! let v = k_eval("2+2*3").unwrap(); // kanan-ke-kiri seperti K asli
//! assert_eq!(v, ProgValue::Number(8.0));
//! assert_eq!(k_eval("+/!5").unwrap(), ProgValue::Number(10.0));
//! assert_eq!(k_eval("a:5\na+a").unwrap(), ProgValue::Number(10.0));
//! ```

pub mod compiler;
pub mod lexer;
pub mod parser;
pub mod vm;

use std::time::Duration;

use crate::runner::{ProgError, ProgOutput, ProgTool, ProgramRunner};

/// Evaluasi kode K-subset langsung di Rust (tanpa subprocess).
///
/// Pipeline: lex → parse → compile → VM. Pemetaan error:
/// - leksikal/parse → [`ProgError::Parse`] (berisi posisi karakter),
/// - runtime → `ProgError::Runtime { code: -1, stderr: pesan }`.
///
/// Nilai kembali = nilai ekspresi terakhir (atau [`crate::runner::ProgValue::Unit`]
/// bila program kosong / hanya assignment... assignment tetap bernilai).
pub fn eval(code: &str) -> Result<crate::runner::ProgValue, ProgError> {
    let prog = parser::parse_src(code).map_err(|e| ProgError::Parse(format!("kmini: {e}")))?;
    let bytecode = compiler::compile(&prog);
    vm::run(&bytecode).map_err(|msg| ProgError::Runtime { code: -1, stderr: format!("kmini: {msg}") })
}

/// Runner K: selalu tersedia (embedded, tanpa binary eksternal).
///
/// `run_with_timeout` mengeksekusi **seluruh isi file** sebagai deretan
/// statement (dipisah `;` / newline) dan mengembalikan `ProgOutput::guess`
/// dari `ProgValue::to_display()` nilai akhir. Karena eksekusi in-process
/// dan murni komputasi (tanpa I/O), argumen timeout diabaikan — runtime error
/// tetap dikembalikan sebagai `Err(ProgError::Runtime)`.
#[derive(Debug)]
pub struct KRunner;

impl ProgramRunner for KRunner {
    fn lang(&self) -> &'static str {
        "k"
    }
    fn extension(&self) -> &'static str {
        "k"
    }
    fn detect(&self) -> Option<ProgTool> {
        Some(ProgTool {
            binary: "<embedded>".into(),
            version: "kmini 0.1.0".into(),
        })
    }
    fn run_with_timeout(&self, source: &str, _timeout: Duration) -> Result<ProgOutput, ProgError> {
        let value = eval(source)?;
        Ok(ProgOutput::guess(value.to_display(), String::new(), 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::{ProgError, ProgValue};

    /// Kontrak: detect() selalu Some (registry bergantung pada ini).
    #[test]
    fn krunner_detect_is_always_some() {
        let r = KRunner;
        let t = r.detect().unwrap();
        assert_eq!(t.binary, "<embedded>");
        assert_eq!(t.version, "kmini 0.1.0");
        assert_eq!(r.lang(), "k");
        assert_eq!(r.extension(), "k");
    }

    /// run_with_timeout: multi-ekspresi, output = display nilai akhir.
    #[test]
    fn krunner_runs_multi_expression_file() {
        let r = KRunner;
        let out = r.run_with_timeout("a:2\nb:3\na*b", Duration::from_secs(1)).unwrap();
        assert!(out.success());
        assert_eq!(out.stdout, "6");
        assert_eq!(out.value, ProgValue::Number(6.0));
    }

    /// eval() memetakan parse error dengan posisi & runtime error.
    #[test]
    fn eval_maps_errors() {
        match eval("2+") {
            Err(ProgError::Parse(msg)) => assert!(msg.contains("posisi"), "{msg}"),
            other => panic!("harus Parse, dapat {other:?}"),
        }
        match eval("1%0") {
            Err(ProgError::Runtime { code, stderr }) => {
                assert_eq!(code, -1);
                assert!(stderr.contains("nol"), "{stderr}");
            }
            other => panic!("harus Runtime, dapat {other:?}"),
        }
    }

    /// eval(): beberapa fitur inti lewat API publik.
    #[test]
    fn eval_end_to_end() {
        assert_eq!(eval("2*3+2").unwrap(), ProgValue::Number(10.0));
        assert_eq!(eval("+\\!5").unwrap(), ProgValue::List(vec![
            ProgValue::Number(0.0),
            ProgValue::Number(1.0),
            ProgValue::Number(3.0),
            ProgValue::Number(6.0),
            ProgValue::Number(10.0)
        ]));
        assert_eq!(eval("#(1;2;3)").unwrap(), ProgValue::Number(3.0));
        assert_eq!(eval(",/(1;(2;3))").unwrap(), ProgValue::List(vec![
            ProgValue::Number(1.0),
            ProgValue::Number(2.0),
            ProgValue::Number(3.0)
        ]));
    }
}
