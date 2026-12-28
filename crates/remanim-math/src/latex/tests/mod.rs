//! Test parser LaTeX (dasar + helper bersama).

use super::*;
use crate::node::{MathNode, MatrixDelim, SymbolClass::*};

#[test]
fn simple_row() {
    let n = parse("1+2").unwrap();
    let items = match n {
        MathNode::Row(items) => items,
        _ => panic!("harus Row"),
    };
    assert_eq!(items.len(), 3);
    assert_eq!(
        items[0],
        MathNode::Symbol {
            ch: '1',
            class: Digit
        }
    );
    assert_eq!(
        items[1],
        MathNode::Symbol {
            ch: '+',
            class: Operator
        }
    );
    assert_eq!(
        items[2],
        MathNode::Symbol {
            ch: '2',
            class: Digit
        }
    );
}

#[test]
fn frac_parse() {
    let n = parse(r"\frac{1}{2}").unwrap();
    match n {
        MathNode::Row(items) => {
            assert_eq!(items.len(), 1);
            assert!(matches!(items[0], MathNode::Frac { .. }));
        }
        _ => panic!("harus Row"),
    }
}

#[test]
fn sup_attach() {
    let n = parse("x^2").unwrap();
    match n {
        MathNode::Row(items) => {
            assert_eq!(items.len(), 1);
            assert!(matches!(items[0], MathNode::Sup { .. }));
        }
        _ => panic!("harus Row"),
    }
}

#[test]
fn nested_sup_in_group() {
    // e^{-x^2}: di dalam group, ^ menempel ke x dulu, lalu ^ luar ke e
    let n = parse("e^{-x^2}").unwrap();
    match n {
        MathNode::Row(items) => {
            assert_eq!(items.len(), 1);
            match &items[0] {
                MathNode::Sup { base, sup } => {
                    assert!(matches!(**base, MathNode::Symbol { ch: 'e', .. }));
                    assert!(matches!(**sup, MathNode::Row(_)));
                }
                other => panic!("harus Sup, dapat {other:?}"),
            }
        }
        _ => panic!("harus Row"),
    }
}

#[test]
fn sqrt_and_symbols() {
    let n = parse(r"\sqrt{b^2} + \pi").unwrap();
    match n {
        MathNode::Row(items) => {
            assert!(matches!(items[0], MathNode::Sqrt { .. }));
            assert_eq!(
                items[2],
                MathNode::Symbol {
                    ch: 'π',
                    class: Letter
                }
            );
        }
        _ => panic!("harus Row"),
    }
}

#[test]
fn root_with_index() {
    let n = parse(r"\sqrt[3]{x}").unwrap();
    match n {
        MathNode::Row(items) => match &items[0] {
            MathNode::Root { body, index } => {
                assert!(
                    matches!(**body, MathNode::Row(ref r) if matches!(r[0], MathNode::Symbol { ch: 'x', .. }))
                );
                match &**index {
                    MathNode::Row(r) => {
                        assert!(matches!(r[0], MathNode::Symbol { ch: '3', .. }))
                    }
                    other => panic!("index harus Row, dapat {other:?}"),
                }
            }
            other => panic!("harus Root, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
}

#[test]
fn left_right_delims() {
    let n = parse(r"\left( x \right)").unwrap();
    match n {
        MathNode::Row(items) => {
            assert_eq!(items.len(), 3);
            assert_eq!(
                items[0],
                MathNode::Symbol {
                    ch: '(',
                    class: Open
                }
            );
            assert_eq!(
                items[2],
                MathNode::Symbol {
                    ch: ')',
                    class: Close
                }
            );
        }
        _ => panic!("harus Row"),
    }
}

#[test]
fn binom_parse() {
    let n = parse(r"\binom{n}{k}").unwrap();
    match n {
        MathNode::Row(items) => {
            assert_eq!(items.len(), 1);
            match &items[0] {
                MathNode::Binom { top, bottom } => {
                    assert!(matches!(**top, MathNode::Row(ref inner)
                        if matches!(inner[0], MathNode::Symbol { ch: 'n', .. })));
                    assert!(matches!(**bottom, MathNode::Row(ref inner)
                        if matches!(inner[0], MathNode::Symbol { ch: 'k', .. })));
                }
                other => panic!("harus Binom, dapat {other:?}"),
            }
        }
        _ => panic!("harus Row"),
    }
}

// ------------------------------------------------------------------
// Matrix environment

// ------------------------------------------------------------------

fn matrix_of(src: &str) -> (Vec<Vec<MathNode>>, MatrixDelim) {
    let n = parse(src).unwrap();
    match n {
        MathNode::Row(items) => match &items[0] {
            MathNode::Matrix { rows, delim } => (rows.clone(), *delim),
            other => panic!("harus Matrix, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
}

#[cfg(test)]
mod deco;
mod envs;
