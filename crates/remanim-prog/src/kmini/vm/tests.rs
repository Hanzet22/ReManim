//! Test VM kmini. (Dipecah dari vm.rs — perilaku verbatim.)

use super::*;

/// Helper: eval source lengkap → ProgValue (atau panic dengan pesan).
fn ev(src: &str) -> Val {
    let prog = super::super::compiler::compile(&super::super::parser::parse_src(src).unwrap());
    run(&prog).unwrap_or_else(|e| panic!("runtime error pada {src:?}: {e}"))
}

/// Helper: eval yang diharapkan error runtime → kembalikan pesannya.
fn try_ev(src: &str) -> Result<Val, RtError> {
    let prog = super::super::compiler::compile(&super::super::parser::parse_src(src).unwrap());
    run(&prog)
}

// --- arah evaluasi kanan-ke-kiri ---------------------------------------

/// `2+2*3` = 2+(2*3) = 8 (kanan-ke-kiri).
#[test]
fn right_to_left_plus_times() {
    assert_eq!(ev("2+2*3"), Val::Number(8.0));
}

/// `2*3+2` = 2*(3+2) = 10 — verifikasi arah dari sisi lain.
#[test]
fn right_to_left_times_plus() {
    assert_eq!(ev("2*3+2"), Val::Number(10.0));
}

/// `1-2-3` = 1-(2-3) = 2 (subtraksi juga kanan-asosiatif).
#[test]
fn subtraction_right_assoc() {
    assert_eq!(ev("1-2-3"), Val::Number(2.0));
}

/// Monadik lebih kuat dari dyadik:
/// - `!5+2` = (!5)+2 → vektor: (2;3;4;5;6) — bukan !(5+2) = !7.
/// - `-2+5` = (-2)+5 = 3 — bukan -(2+5) = -7.
#[test]
fn monadic_tighter() {
    assert_eq!(
        ev("!5+2"),
        Val::List((2..7).map(|i| Val::Number(i as f64)).collect())
    );
    assert_eq!(ev("-2+5"), Val::Number(3.0));
}

// --- aritmetika dasar ---------------------------------------------------

/// Grouping `(3-1)` menimpa presedensi.
#[test]
fn grouping() {
    assert_eq!(ev("(3-1)*2"), Val::Number(4.0));
}

/// Unary negasi `-5` (termasuk di dalam ekspresi).
#[test]
fn unary_minus() {
    assert_eq!(ev("-5"), Val::Number(-5.0));
    assert_eq!(ev("2*-5"), Val::Number(-10.0));
    assert_eq!(ev("_-5"), Val::Number(5.0)); // abs(-5)
}

/// Divisi float `2%4` = 0.5.
#[test]
fn float_division() {
    assert_eq!(ev("2%4"), Val::Number(0.5));
    assert_eq!(ev("7%2"), Val::Number(3.5));
}

/// Div-by-0 → error runtime (dyadik dan monadik recip).
#[test]
fn division_by_zero_errors() {
    let e = try_ev("1%0").unwrap_err();
    assert!(e.contains("pembagian dengan nol"), "{e}");
    let e2 = try_ev("%0").unwrap_err();
    assert!(e2.contains("nol"), "{e2}");
}

/// Modulo ala K: `x!y` = y mod x.
#[test]
fn modulo_k_order() {
    assert_eq!(ev("2!5"), Val::Number(1.0));
    assert_eq!(ev("5!2"), Val::Number(2.0));
}

// --- enumerate, fold, scan ----------------------------------------------

/// `!5` = list 0..4.
#[test]
fn enumerate() {
    assert_eq!(
        ev("!5"),
        Val::List((0..5).map(|i| Val::Number(i as f64)).collect())
    );
}

/// `+/!5` = 10 (fold kiri).
#[test]
fn fold_sum() {
    assert_eq!(ev("+/!5"), Val::Number(10.0));
}

/// Fold kali: `*/(1;2;3;4)` = 24. Catatan: `*/!5` = 0 karena enumerate
/// K diawali 0 (`!5` = (0;1;2;3;4)) — pakai list literal untuk produk.
#[test]
fn fold_product() {
    assert_eq!(ev("*/(1;2;3;4)"), Val::Number(24.0));
    assert_eq!(ev("*/!5"), Val::Number(0.0));
}

/// Fold kiri tanpa nilai awal: `-/!5` = ((0-1)-2)-3)-4 = -10.
#[test]
fn fold_left_direction() {
    assert_eq!(ev("-/!5"), Val::Number(-10.0));
}

/// Fold dyadik dengan nilai awal: `0+/!5` = 10, dan list kosong via `0#/...`?
/// (list kosong diperoleh dari take 0). `0+/(0#1)` = 0.
#[test]
fn fold_with_initial() {
    assert_eq!(ev("100+/!3"), Val::Number(103.0));
    assert_eq!(ev("42+/(0#1)"), Val::Number(42.0));
}

/// Scan: `+\!5` = (0;1;3;6;10).
#[test]
fn scan_prefix_sums() {
    assert_eq!(
        ev("+\\!5"),
        Val::List((0..5).map(|i| Val::Number((i * (i + 1) / 2) as f64)).collect())
    );
}

/// Scan dyadik dengan nilai awal: `1+\!3` = (1;2;4) — nilai awal TIDAK
/// dimasukkan ke hasil (tiap langkah: acc_{i+1} = acc_i + e_i).
#[test]
fn scan_with_initial() {
    assert_eq!(
        ev("1+\\!3"),
        Val::List(vec![Val::Number(1.0), Val::Number(2.0), Val::Number(4.0)])
    );
}

/// Fold pada list kosong → error.
#[test]
fn fold_empty_list_errors() {
    let e = try_ev("+/(0#1)").unwrap_err();
    assert!(e.contains("kosong"), "{e}");
}

// --- list & primitif list -----------------------------------------------

/// List literal `(1;2;3)` lolos utuh.
#[test]
fn list_literal() {
    assert_eq!(
        ev("(1;2;3)"),
        Val::List(vec![Val::Number(1.0), Val::Number(2.0), Val::Number(3.0)])
    );
}

/// `,/(1;(2;3))` menggabung satu level → (1;2;3) (flatten-ish: concat
/// kiri berulang; atom kiri di-enlist).
#[test]
fn fold_concat_flatten() {
    assert_eq!(
        ev(",/(1;(2;3))"),
        Val::List(vec![Val::Number(1.0), Val::Number(2.0), Val::Number(3.0)])
    );
    assert_eq!(
        ev(",/(1;2;(3;4))"),
        Val::List(vec![
            Val::Number(1.0),
            Val::Number(2.0),
            Val::Number(3.0),
            Val::Number(4.0)
        ])
    );
}

/// `#` count list & atom; `*` first.
#[test]
fn count_and_first() {
    assert_eq!(ev("#(1;2;3)"), Val::Number(3.0));
    assert_eq!(ev("#7"), Val::Number(1.0));
    assert_eq!(ev("#\"abc\""), Val::Number(3.0));
    assert_eq!(ev("*(2;5;7)"), Val::Number(2.0));
}

/// Monadik `,` enlist & dyadik `,` concat dengan broadcast atom.
#[test]
fn enlist_and_concat() {
    assert_eq!(ev(",5"), Val::List(vec![Val::Number(5.0)]));
    assert_eq!(
        ev("1,(2;3)"),
        Val::List(vec![Val::Number(1.0), Val::Number(2.0), Val::Number(3.0)])
    );
    assert_eq!(ev("1,2"), Val::List(vec![Val::Number(1.0), Val::Number(2.0)]));
}

/// Monadik `|` reverse; atom tak berubah.
#[test]
fn reverse() {
    assert_eq!(
        ev("|(1;2;3)"),
        Val::List(vec![Val::Number(3.0), Val::Number(2.0), Val::Number(1.0)])
    );
    assert_eq!(ev("|7"), Val::Number(7.0));
}

/// Dyadik `#` take: `2#(7;8;9)` = (7;8); `3#5` = (5;5;5); `0#(1)` kosong.
#[test]
fn take() {
    assert_eq!(ev("2#(7;8;9)"), Val::List(vec![Val::Number(7.0), Val::Number(8.0)]));
    assert_eq!(ev("3#5"), Val::List(vec![Val::Number(5.0), Val::Number(5.0), Val::Number(5.0)]));
    assert_eq!(ev("0#(1)"), Val::List(vec![]));
}

// --- each (3 test) -------------------------------------------------------

/// Each monadik: `-'(1;2;3)` = (-1;-2;-3).
#[test]
fn each_monadic_neg() {
    assert_eq!(
        ev("-'(1;2;3)"),
        Val::List(vec![Val::Number(-1.0), Val::Number(-2.0), Val::Number(-3.0)])
    );
}

/// Count-each `#'`: count fungsi `#` di-each ke list bersarang.
#[test]
fn each_count() {
    assert_eq!(
        ev("#'((1;2);(3;4;5))"),
        Val::List(vec![Val::Number(2.0), Val::Number(3.0)])
    );
}

/// Each dyadik broadcast kiri-scalar: `10+'(1;2;3)` = (11;12;13).
#[test]
fn each_dyadic_scalar_left() {
    assert_eq!(
        ev("10+'(1;2;3)"),
        Val::List(vec![Val::Number(11.0), Val::Number(12.0), Val::Number(13.0)])
    );
}

/// Each dyadik pairwise: `(1;2;3)+'(10;20;30)` = (11;22;33).
#[test]
fn each_dyadic_pairwise() {
    assert_eq!(
        ev("(1;2;3)+'(10;20;30)"),
        Val::List(vec![Val::Number(11.0), Val::Number(22.0), Val::Number(33.0)])
    );
}

// --- assignment & environment -------------------------------------------

/// `a:5` lalu `a+a` = 10; nilai assignment = nilai yang di-assign.
#[test]
fn assignment_and_use() {
    assert_eq!(ev("a:5\na+a"), Val::Number(10.0));
    assert_eq!(ev("a:5"), Val::Number(5.0));
}

/// Shadowing antar-baris: nilai terakhir menang.
#[test]
fn shadowing_between_lines() {
    assert_eq!(ev("a:5\na:7\na"), Val::Number(7.0));
}

/// Assignment dari ekspresi: `b:a+2` dengan `a:3`.
#[test]
fn assignment_from_expr() {
    assert_eq!(ev("a:3\nb:a+2\nb*10"), Val::Number(50.0));
}

/// Variabel tak terdefinisi → error runtime.
#[test]
fn undefined_variable() {
    let e = try_ev("x+1").unwrap_err();
    assert!(e.contains("tidak terdefinisi"), "{e}");
}

// --- perbandingan & boolean ----------------------------------------------

/// Perbandingan skalar → Bool.
#[test]
fn comparisons_scalar() {
    assert_eq!(ev("2<3"), Val::Bool(true));
    assert_eq!(ev("3<2"), Val::Bool(false));
    assert_eq!(ev("2<=2"), Val::Bool(true));
    assert_eq!(ev("2>=3"), Val::Bool(false));
    assert_eq!(ev("2=2"), Val::Bool(true));
    assert_eq!(ev("2!=3"), Val::Bool(true));
}

/// Perbandingan vektor (kiri list): `(1;5)<(2;3)` = (true;false).
#[test]
fn comparisons_vectorized() {
    assert_eq!(
        ev("(1;5)<(2;3)"),
        Val::List(vec![Val::Bool(true), Val::Bool(false)])
    );
}

/// Max/min dyadik: `|` max, `&` min; plus vektor.
#[test]
fn max_min() {
    assert_eq!(ev("2|5"), Val::Number(5.0));
    assert_eq!(ev("2&5"), Val::Number(2.0));
    assert_eq!(
        ev("(1;9)&(3;4)"),
        Val::List(vec![Val::Number(1.0), Val::Number(4.0)])
    );
}

/// Monadik `~` not: `~0` = true, `~true` = false; bool dipakai di aritmetika.
#[test]
fn not_and_bool_arith() {
    assert_eq!(ev("~0"), Val::Bool(true));
    assert_eq!(ev("~true"), Val::Bool(false));
    assert_eq!(ev("(2<3)+5"), Val::Number(6.0)); // true → 1
}

// --- teks ----------------------------------------------------------------

/// String literal dan eq teks; perbandingan urutan teks ditolak.
#[test]
fn text_values() {
    assert_eq!(ev("\"abc\""), Val::Text("abc".into()));
    assert_eq!(ev("\"abc\"=\"abc\""), Val::Bool(true));
    let e = try_ev("\"a\"<\"b\"").unwrap_err();
    assert!(e.contains("teks"), "{e}");
}

// --- error runtime lain ---------------------------------------------------

/// Panjang list beda pada operasi vektor → error.
#[test]
fn mismatched_list_lengths() {
    let e = try_ev("(1;2)+(1;2;3)").unwrap_err();
    assert!(e.contains("beda"), "{e}");
}

/// Program kosong → Unit.
#[test]
fn empty_program_is_unit() {
    assert_eq!(ev(""), Val::Unit);
}
