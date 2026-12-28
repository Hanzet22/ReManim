//! Test dekorasi & gaya teks (overbrace/underline/boxed/phantom/mathbf).

use super::*;

// ------------------------------------------------------------------

#[test]
fn overbrace_with_label_parse() {
    let n = parse(r"\overbrace{a+b}^{c}").unwrap();
    match n {
        MathNode::Row(items) => match &items[0] {
            MathNode::Over { mark, label, .. } => {
                assert_eq!(*mark, crate::node::MARK_OVERBRACE);
                let lbl = label.as_ref().expect("label ^{c} ada");
                assert!(
                    matches!(**lbl, MathNode::Row(ref r) if matches!(r[0], MathNode::Symbol { ch: 'c', .. }))
                );
            }
            other => panic!("harus Over, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
    // underbrace dengan label _
    let n2 = parse(r"\underbrace{a}_{b}").unwrap();
    match n2 {
        MathNode::Row(items) => match &items[0] {
            MathNode::Over { mark, label, .. } => {
                assert_eq!(*mark, crate::node::MARK_UNDERBRACE);
                assert!(label.is_some());
            }
            other => panic!("harus Over, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
    // tanpa label
    let n3 = parse(r"\overbrace{x}").unwrap();
    match n3 {
        MathNode::Row(items) => match &items[0] {
            MathNode::Over { label, .. } => assert!(label.is_none()),
            other => panic!("harus Over, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
}

#[test]
fn overline_underline_use_rule_markers() {
    for (src, mark) in [
        (r"\overline{x}", crate::node::MARK_OVERLINE_RULE),
        (r"\underline{x}", crate::node::MARK_UNDERLINE_RULE),
    ] {
        let n = parse(src).unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Over { mark: m, .. } => assert_eq!(*m, mark, "{src}"),
                other => panic!("harus Over untuk {src}, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }
    // \bar tetap glyph accent combining (perilaku lama)
    let n = parse(r"\bar{x}").unwrap();
    match n {
        MathNode::Row(items) => match &items[0] {
            MathNode::Over { mark, .. } => assert_eq!(*mark, '\u{0304}'),
            other => panic!("harus Over, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
}

#[test]
fn boxed_and_phantom_parse() {
    let n = parse(r"\boxed{x+1}").unwrap();
    match n {
        MathNode::Row(items) => assert!(matches!(
            &items[0],
            MathNode::Over { mark, .. } if *mark == crate::node::MARK_BOXED
        )),
        _ => panic!("harus Row"),
    }
    for (src, mark) in [
        (r"\phantom{abc}", crate::node::MARK_PHANTOM),
        (r"\hphantom{abc}", crate::node::MARK_HPHANTOM),
        (r"\vphantom{ab}", crate::node::MARK_VPHANTOM),
    ] {
        let n = parse(src).unwrap();
        match n {
            MathNode::Row(items) => assert!(
                matches!(&items[0], MathNode::Over { mark: m, .. } if *m == mark),
                "{src}"
            ),
            _ => panic!("harus Row"),
        }
    }
}

// ------------------------------------------------------------------
// Gaya teks: mathrm / mathbf / mathit / mathcal / operatorname
// ------------------------------------------------------------------

#[test]
fn text_style_commands() {
    // \mathrm / \text: upright (Other)
    let n = parse(r"\mathrm{x1}").unwrap();
    match n {
        MathNode::Row(items) => match &items[0] {
            MathNode::Row(inner) => {
                assert!(matches!(&inner[0], MathNode::Symbol { class: Other, .. }));
                assert!(matches!(&inner[1], MathNode::Symbol { class: Other, .. }));
            }
            other => panic!("harus Row, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
    // \mathbf: BoldLetter / BoldDigit
    let n = parse(r"\mathbf{x1}").unwrap();
    match n {
        MathNode::Row(items) => match &items[0] {
            MathNode::Row(inner) => {
                assert!(matches!(&inner[0], MathNode::Symbol { class: BoldLetter, .. }));
                assert!(matches!(&inner[1], MathNode::Symbol { class: BoldDigit, .. }));
            }
            other => panic!("harus Row, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
    // \mathit / \mathcal: Letter (italic)
    for src in [r"\mathit{x}", r"\mathcal{X}"] {
        let n = parse(src).unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Row(inner) => assert!(
                    matches!(&inner[0], MathNode::Symbol { class: Letter, .. }),
                    "{src}"
                ),
                other => panic!("harus Row untuk {src}, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }
    // \operatorname: upright + spasi operator di kiri-kanan
    let n = parse(r"\operatorname{sin}").unwrap();
    match n {
        MathNode::Row(items) => match &items[0] {
            MathNode::Row(inner) => {
                assert!(matches!(inner[0], MathNode::Space(w) if w > 0.0), "spasi kiri");
                // konten upright (Row berisi symbol class Other)
                match &inner[1] {
                    MathNode::Row(content) => assert!(
                        matches!(&content[0], MathNode::Symbol { class: Other, .. }),
                        "huruf operator upright"
                    ),
                    other => panic!("konten harus Row, dapat {other:?}"),
                }
                assert!(matches!(inner.last(), Some(MathNode::Space(w)) if *w > 0.0));
            }
            other => panic!("harus Row, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
}

// ------------------------------------------------------------------
// Accents & mathbb
// ------------------------------------------------------------------

#[test]
fn accent_parse() {
    let n = parse(r"\hat{x}").unwrap();
    match n {
        MathNode::Row(items) => match &items[0] {
            MathNode::Over { base, mark, .. } => {
                assert_eq!(*mark, '^');
                assert!(
                    matches!(**base, MathNode::Row(ref r) if matches!(r[0], MathNode::Symbol { ch: 'x', .. }))
                );
            }
            other => panic!("harus Over, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
}

#[test]
fn accents_variants() {
    for (src, _mark) in [
        (r"\bar{x}", '\u{0304}'),
        (r"\dot{x}", '\u{0307}'),
        (r"\ddot{x}", '\u{0308}'),
        (r"\tilde{x}", '~'),
    ] {
        let n = parse(src).unwrap();
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Over { mark, .. } => assert_eq!(*mark, mark_marker(src)),
                other => panic!("harus Over untuk {src}, dapat {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }
}

fn mark_marker(src: &str) -> char {
    match src {
        r"\bar{x}" => '\u{0304}',
        r"\dot{x}" => '\u{0307}',
        r"\ddot{x}" => '\u{0308}',
        _ => '~',
    }
}

#[test]
fn mathbb_maps_letters() {
    let n = parse(r"\mathbb{R}").unwrap();
    match n {
        MathNode::Row(items) => match &items[0] {
            MathNode::Row(inner) => assert_eq!(
                inner[0],
                MathNode::Symbol {
                    ch: 'ℝ',
                    class: Letter
                }
            ),
            other => panic!("harus Row, dapat {other:?}"),
        },
        _ => panic!("harus Row"),
    }
}

// ------------------------------------------------------------------
// Simbol baru
// ------------------------------------------------------------------

#[test]
fn expanded_symbols_parse() {
    let cases: &[(&str, char)] = &[
        (r"\zeta", 'ζ'),
        (r"\eta", 'η'),
        (r"\iota", 'ι'),
        (r"\kappa", 'κ'),
        (r"\xi", 'ξ'),
        (r"\chi", 'χ'),
        (r"\psi", 'ψ'),
        (r"\upsilon", 'υ'),
        (r"\Xi", 'Ξ'),
        (r"\Pi", 'Π'),
        (r"\Upsilon", 'Υ'),
        (r"\oplus", '⊕'),
        (r"\otimes", '⊗'),
        (r"\cup", '∪'),
        (r"\cap", '∩'),
        (r"\subseteq", '⊆'),
        (r"\supseteq", '⊇'),
        (r"\in", '∈'),
        (r"\notin", '∉'),
        (r"\prec", '≺'),
        (r"\succ", '≻'),
        (r"\sim", '∼'),
        (r"\cong", '≅'),
        (r"\propto", '∝'),
        (r"\ll", '≪'),
        (r"\gg", '≫'),
        (r"\vdash", '⊢'),
        (r"\iint", '∬'),
        (r"\oint", '∮'),
        (r"\coprod", '∐'),
        (r"\Leftrightarrow", '⇔'),
        (r"\nearrow", '↗'),
        (r"\hookrightarrow", '↪'),
        (r"\forall", '∀'),
        (r"\exists", '∃'),
        (r"\neg", '¬'),
        (r"\therefore", '∴'),
        (r"\emptyset", '∅'),
        (r"\hbar", 'ℏ'),
        (r"\ell", 'ℓ'),
        (r"\Re", 'ℜ'),
        (r"\cdots", '⋯'),
        (r"\vdots", '⋮'),
        (r"\ddots", '⋱'),
        (r"\wedge", '∧'),
        (r"\vee", '∨'),
        (r"\star", '⋆'),
        (r"\dagger", '†'),
    ];
    for (src, want) in cases {
        let n = parse(src).expect(src);
        match n {
            MathNode::Row(items) => match &items[0] {
                MathNode::Symbol { ch, .. } => assert_eq!(ch, want, "simbol {src}"),
                other => panic!("{src} -> {other:?}"),
            },
            _ => panic!("harus Row"),
        }
    }
}

// ------------------------------------------------------------------
// Error berposisi
// ------------------------------------------------------------------

#[test]
fn error_unmatched_brace() {
    let err = parse("{1").unwrap_err();
    assert!(err.message.contains("belum ditutup"), "err = {err}");
    assert!(err.position.is_some());
}

#[test]
fn error_unknown_command_has_position_and_command() {
    let src = "x + \\boguscmd";
    let err = parse(src).unwrap_err();
    assert_eq!(err.command.as_deref(), Some("boguscmd"));
    // posisi harus menunjuk area command (bukan 0)
    assert!(err.position.unwrap_or(0) >= 4, "pos = {:?}", err.position);
}

#[test]
fn double_superscript_warns() {
    let (node, warnings) = parse_diagnostics("x^2^3").unwrap();
    assert!(matches!(node, MathNode::Row(_)));
    assert!(
        warnings.iter().any(|w| w.contains("superscript")),
        "warnings = {warnings:?}"
    );
}

#[test]
fn diagnostics_clean_input_no_warnings() {
    let (_, warnings) = parse_diagnostics(r"\frac{a}{b} + \sqrt{c}").unwrap();
    assert!(warnings.is_empty());
}
