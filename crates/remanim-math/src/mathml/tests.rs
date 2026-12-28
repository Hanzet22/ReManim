//! Test parser MathML. (Dipecah dari mathml.rs — verbatim.)

use super::*;

#[test]
fn simple_row() {
    let n = parse("<math><mi>a</mi><mo>+</mo><mn>1</mn></math>").unwrap();
    match n {
        MathNode::Row(items) => {
            assert_eq!(items.len(), 3);
            assert_eq!(
                items[0],
                MathNode::Symbol {
                    ch: 'a',
                    class: SymbolClass::Letter
                }
            );
            assert_eq!(
                items[2],
                MathNode::Symbol {
                    ch: '1',
                    class: SymbolClass::Digit
                }
            );
        }
        _ => panic!("harus Row"),
    }
}

#[test]
fn frac_and_sqrt() {
    let n = parse("<math><mfrac><mn>1</mn><mn>2</mn></mfrac><msqrt><mi>x</mi></msqrt></math>")
        .unwrap();
    match n {
        MathNode::Row(items) => {
            assert!(matches!(items[0], MathNode::Frac { .. }));
            assert!(matches!(items[1], MathNode::Sqrt { .. }));
        }
        _ => panic!("harus Row"),
    }
}

#[test]
fn nested_frac() {
    let n = parse("<math><mfrac><mfrac><mn>1</mn><mn>2</mn></mfrac><mn>3</mn></mfrac></math>")
        .unwrap();
    match n {
        MathNode::Row(items) => match &items[0] {
            MathNode::Frac { num, den } => {
                assert!(matches!(**num, MathNode::Frac { .. }));
                assert!(matches!(**den, MathNode::Symbol { ch: '3', .. }));
            }
            _ => panic!("harus Frac"),
        },
        _ => panic!("harus Row"),
    }
}

#[test]
fn entities() {
    let n = parse("<math><mo>&lt;</mo><mn>3</mn></math>").unwrap();
    match n {
        MathNode::Row(items) => {
            assert_eq!(
                items[0],
                MathNode::Symbol {
                    ch: '<',
                    class: SymbolClass::Relation
                }
            );
        }
        _ => panic!("harus Row"),
    }
}

#[test]
fn xml_attrs_and_selfclosing() {
    let n = parse("<math><mspace width=\"0.5em\"/><mi>x</mi></math>").unwrap();
    match n {
        MathNode::Row(items) => {
            assert_eq!(items[0], MathNode::Space(0.5));
        }
        _ => panic!("harus Row"),
    }
}

#[test]
fn mtable_becomes_matrix() {
    let n = parse(
        "<math><mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr>\n         <mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable></math>",
    )
    .unwrap();
    match n {
        MathNode::Row(items) => match &items[0] {
            MathNode::Matrix { rows, delim } => {
                assert_eq!(rows.len(), 2);
                assert_eq!(rows[0].len(), 2);
                assert_eq!(*delim, crate::node::MatrixDelim::None);
            }
            other => panic!("harus Matrix, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
}

#[test]
fn mroot_and_mover() {
    let n = parse("<math><mroot><mi>x</mi><mn>3</mn></mroot></math>").unwrap();
    match n {
        MathNode::Row(items) => {
            assert!(matches!(items[0], MathNode::Root { .. }));
        }
        _ => panic!("harus Row"),
    }
    let n2 = parse("<math><mover><mi>x</mi><mo>^</mo></mover></math>").unwrap();
    match n2 {
        MathNode::Row(items) => match &items[0] {
            MathNode::Over { mark, .. } => assert_eq!(*mark, '^'),
            other => panic!("harus Over, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
}

#[test]
fn mathvariant_normal_forces_upright() {
    let n = parse("<math><mi mathvariant=\"normal\">x</mi></math>").unwrap();
    match n {
        MathNode::Row(items) => assert_eq!(
            items[0],
            MathNode::Symbol {
                ch: 'x',
                class: SymbolClass::Other
            }
        ),
        _ => panic!("harus Row"),
    }
}

#[test]
fn mphantom_becomes_space() {
    let n = parse("<math><mphantom>abc</mphantom></math>").unwrap();
    match n {
        MathNode::Row(items) => {
            assert!(matches!(items[0], MathNode::Space(w) if w > 0.0));
        }
        _ => panic!("harus Row"),
    }
}

#[test]
fn mtext_becomes_upright_text() {
    let n = parse("<math><mi>x</mi><mtext>halo dunia</mtext></math>").unwrap();
    match n {
        MathNode::Row(items) => {
            assert_eq!(items.len(), 2);
            // multi-char mtext: tiap char symbol class Other (upright)
            match &items[1] {
                MathNode::Row(chars) => {
                    // tiap char jadi symbol, spasi internal dipertahankan
                    assert_eq!(chars.len(), "halo dunia".chars().count());
                    assert!(matches!(
                        &chars[0],
                        MathNode::Symbol { class: SymbolClass::Other, .. }
                    ));
                }
                other => panic!("mtext multi-char harus Row, dapat {other:?}"),
            }
        }
        _ => panic!("harus Row"),
    }
}

#[test]
fn mover_munder_brace_markers() {
    // mover dengan ⏞ → jalur overbrace yang sama dengan LaTeX
    let n = parse("<math><mover><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mo stretchy=\"false\">⏞</mo></mover></math>").unwrap();
    match n {
        MathNode::Row(items) => assert!(matches!(
            &items[0],
            MathNode::Over { mark, label: None, .. } if *mark == crate::node::MARK_OVERBRACE
        )),
        _ => panic!("harus Row"),
    }
    // munder dengan "underbrace" (bentuk teks)
    let n2 = parse("<math><munder><mi>x</mi><mo>underbrace</mo></munder></math>").unwrap();
    match n2 {
        MathNode::Row(items) => assert!(matches!(
            &items[0],
            MathNode::Over { mark, .. } if *mark == crate::node::MARK_UNDERBRACE
        )),
        _ => panic!("harus Row"),
    }
    // accent biasa tetap glyph
    let n3 = parse("<math><mover><mi>x</mi><mo>^</mo></mover></math>").unwrap();
    match n3 {
        MathNode::Row(items) => match &items[0] {
            MathNode::Over { mark, .. } => assert_eq!(*mark, '^'),
            other => panic!("harus Over, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
}

#[test]
fn maction_takes_first_branch() {
    let n = parse("<math><maction actiontype=\"toggle\"><mi>a</mi><mi>b</mi></maction></math>")
        .unwrap();
    match n {
        MathNode::Row(items) => assert_eq!(
            items[0],
            MathNode::Symbol {
                ch: 'a',
                class: SymbolClass::Letter
            }
        ),
        _ => panic!("harus Row"),
    }
}

#[test]
fn error_unclosed() {
    // </math> menutup <mi> yang belum ditutup -> tag mismatch -> error
    assert!(parse("<math><mi>a</math>").is_err());
}
