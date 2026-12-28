//! Test parser kmini. (Dipecah dari parser.rs — perilaku verbatim.)

use super::*;
use crate::runner::ProgValue as V;

/// Bentuk AST `2+2*3` harus `2+(2*3)` — kanan-ke-kiri.
#[test]
fn parses_right_to_left_plus() {
    let ast = parse_src("2+2*3").unwrap();
    assert_eq!(
        ast.exprs[0],
        Expr::Dyad(
            Verb::Prim(Prim::Add),
            Box::new(Expr::Const(V::Number(2.0))),
            Box::new(Expr::Dyad(
                Verb::Prim(Prim::Mul),
                Box::new(Expr::Const(V::Number(2.0))),
                Box::new(Expr::Const(V::Number(3.0)))
            ))
        )
    );
}

/// Bentuk AST `2*3+2` harus `2*(3+2)` — verifikasi arah dari sisi lain.
#[test]
fn parses_right_to_left_times() {
    let ast = parse_src("2*3+2").unwrap();
    assert_eq!(
        ast.exprs[0],
        Expr::Dyad(
            Verb::Prim(Prim::Mul),
            Box::new(Expr::Const(V::Number(2.0))),
            Box::new(Expr::Dyad(
                Verb::Prim(Prim::Add),
                Box::new(Expr::Const(V::Number(3.0))),
                Box::new(Expr::Const(V::Number(2.0)))
            ))
        )
    );
}

/// Monadik mengikat lebih kuat: `!5+2` = `(!5)+2`.
#[test]
fn monadic_binds_tighter_than_dyadic() {
    let ast = parse_src("!5+2").unwrap();
    assert_eq!(
        ast.exprs[0],
        Expr::Dyad(
            Verb::Prim(Prim::Add),
            Box::new(Expr::Mon(Verb::Prim(Prim::Mod), Box::new(Expr::Const(V::Number(5.0))))),
            Box::new(Expr::Const(V::Number(2.0)))
        )
    );
}

/// Grouping `(3-1)` menimpa asosiasi kanan.
#[test]
fn paren_grouping() {
    let ast = parse_src("(3-1)*2").unwrap();
    // (3-1) dyadik dengan 2: Dyad(Mul, Dyad(Sub,3,1), 2)
    match &ast.exprs[0] {
        Expr::Dyad(Verb::Prim(Prim::Mul), l, r) => {
            assert_eq!(**r, Expr::Const(V::Number(2.0)));
            assert_eq!(**l, Expr::Dyad(Verb::Prim(Prim::Sub), Box::new(Expr::Const(V::Number(3.0))), Box::new(Expr::Const(V::Number(1.0)))));
        }
        other => panic!("bentuk tak terduga: {other:?}"),
    }
}

/// List literal `(1;2;3)`; tepat satu expr = grouping, bukan list.
#[test]
fn list_literal_vs_grouping() {
    let ast = parse_src("(1;2;3)").unwrap();
    assert_eq!(
        ast.exprs[0],
        Expr::List(vec![
            Expr::Const(V::Number(1.0)),
            Expr::Const(V::Number(2.0)),
            Expr::Const(V::Number(3.0))
        ])
    );
    let ast2 = parse_src("(5)").unwrap();
    assert_eq!(ast2.exprs[0], Expr::Const(V::Number(5.0)));
}

/// List bersarang `(1;(2;3))`.
#[test]
fn nested_list() {
    let ast = parse_src("(1;(2;3))").unwrap();
    assert_eq!(
        ast.exprs[0],
        Expr::List(vec![
            Expr::Const(V::Number(1.0)),
            Expr::List(vec![Expr::Const(V::Number(2.0)), Expr::Const(V::Number(3.0))])
        ])
    );
}

/// Assignment `a:5` — dan berantai `a:b:5`.
#[test]
fn assignment_parse() {
    let ast = parse_src("a:5").unwrap();
    assert_eq!(ast.exprs[0], Expr::Assign("a".into(), Box::new(Expr::Const(V::Number(5.0)))));
    let ast2 = parse_src("a:b:5").unwrap();
    assert_eq!(
        ast2.exprs[0],
        Expr::Assign(
            "a".into(),
            Box::new(Expr::Assign("b".into(), Box::new(Expr::Const(V::Number(5.0)))))
        )
    );
}

/// Adverb melekat pada verb: `+/!5` = fold(enumerate 5).
#[test]
fn adverb_attaches_to_verb() {
    let ast = parse_src("+/!5").unwrap();
    assert_eq!(
        ast.exprs[0],
        Expr::Mon(
            Verb::Fold(Prim::Add),
            Box::new(Expr::Mon(Verb::Prim(Prim::Mod), Box::new(Expr::Const(V::Number(5.0)))))
        )
    );
}

/// Multi-statement dipisah newline dan ';'.
#[test]
fn statements_by_newline_and_semi() {
    let ast = parse_src("a:1\nb:2;a+b").unwrap();
    assert_eq!(ast.exprs.len(), 3);
    assert_eq!(
        ast.exprs[2],
        Expr::Dyad(
            Verb::Prim(Prim::Add),
            Box::new(Expr::Var("a".into())),
            Box::new(Expr::Var("b".into()))
        )
    );
}

/// Error parse membawa posisi: `2+` kekurangan operand kanan.
#[test]
fn parse_error_has_position() {
    let err = parse_src("2+").unwrap_err();
    assert!(err.to_string().contains("posisi"), "pesan: {err}");
    assert!(err.to_string().contains("akhir input"), "pesan: {err}");
}

/// `()` ditolak (list butuh >= 1 elemen) dengan posisi error.
#[test]
fn empty_list_rejected() {
    let err = parse_src("()").unwrap_err();
    assert!(err.to_string().contains("posisi"), "pesan: {err}");
}

/// Dua adverb berturut-turut ditolak.
#[test]
fn double_adverb_rejected() {
    assert!(parse_src("+/'!5").is_err());
}
