//! Helper spacing/attach/mark (post-parse).

use crate::node::{classify, MathNode, SymbolClass};

pub(super) fn collect_chars(node: &MathNode, out: &mut String) {
    match node {
        MathNode::Symbol { ch, .. } => out.push(*ch),
        MathNode::Row(items) => {
            for i in items {
                collect_chars(i, out);
            }
        }
        _ => {}
    }
}

pub(super) fn thin_space(cmd: &str) -> f32 {
    match cmd {
        "," => 0.17,
        ":" => 0.22,
        ";" => 0.28,
        "!" => -0.17,
        _ => 0.20,
    }
}

pub(super) fn classify_delim(c: char) -> SymbolClass {
    match c {
        '(' | '[' | '{' | '<' => SymbolClass::Open,
        ')' | ']' | '}' | '>' => SymbolClass::Close,
        '|' | '/' => SymbolClass::Other,
        _ => classify(c),
    }
}

/// Pasang arg ke base sebagai Sup/Sub/SubSup. Double-superscript /
/// double-subscript menghasilkan warning (gaya KaTeX) lalu menimpa.
pub(super) fn attach(base: &MathNode, arg: MathNode, is_sup: bool, warnings: &mut Vec<String>) -> MathNode {
    let arg = Box::new(arg);
    match base {
        MathNode::Sub { base, sub } => {
            if is_sup {
                MathNode::SubSup {
                    base: base.clone(),
                    sub: sub.clone(),
                    sup: arg,
                }
            } else {
                warnings.push("Double subscript: subscript baru menimpa yang lama".into());
                MathNode::Sub {
                    base: base.clone(),
                    sub: arg,
                }
            }
        }
        MathNode::Sup { base, sup } => {
            if !is_sup {
                MathNode::SubSup {
                    base: base.clone(),
                    sub: arg,
                    sup: sup.clone(),
                }
            } else {
                warnings.push("Double superscript: superscript baru menimpa yang lama".into());
                MathNode::Sup {
                    base: base.clone(),
                    sup: arg,
                }
            }
        }
        _ => {
            let b = Box::new(base.clone());
            if is_sup {
                MathNode::Sup { base: b, sup: arg }
            } else {
                MathNode::Sub { base: b, sub: arg }
            }
        }
    }
}

/// Tandai semua Symbol di subtree sebagai class Other (untuk \text).
pub(super) fn mark_text(node: MathNode) -> MathNode {
    match node {
        MathNode::Symbol { ch, .. } => MathNode::Symbol {
            ch,
            class: SymbolClass::Other,
        },
        MathNode::Row(items) => MathNode::Row(items.into_iter().map(mark_text).collect()),
        other => other,
    }
}

/// Map ke class italic (`\mathit` / `\mathcal`): huruf ASCII → Letter
/// (italic math), lainnya dipertahankan.
///
/// Catatan `\mathcal`: glyph script Unicode (𝒜…) tidak tersedia di font
/// builtin — best-effort dirender sebagai huruf math italic biasa
/// (approximasi terdokumentasi).
pub(super) fn mark_italic(node: MathNode) -> MathNode {
    match node {
        MathNode::Symbol { ch, class } => MathNode::Symbol {
            ch,
            class: if ch.is_ascii_alphabetic() {
                SymbolClass::Letter
            } else {
                class
            },
        },
        MathNode::Row(items) => MathNode::Row(items.into_iter().map(mark_italic).collect()),
        other => other,
    }
}

/// Map ke class tebal upright (`\mathbf`): huruf ASCII → BoldLetter,
/// angka → BoldDigit, lainnya dipertahankan. Bold dirender sebagai
/// double-strike tipis (fake bold) di pipeline.
pub(super) fn mark_bold(node: MathNode) -> MathNode {
    match node {
        MathNode::Symbol { ch, class } => MathNode::Symbol {
            ch,
            class: if ch.is_ascii_alphabetic() {
                SymbolClass::BoldLetter
            } else if ch.is_ascii_digit() {
                SymbolClass::BoldDigit
            } else {
                class
            },
        },
        MathNode::Row(items) => MathNode::Row(items.into_iter().map(mark_bold).collect()),
        other => other,
    }
}

/// `\operatorname{abc}`: konten upright + spasi operator tipis 0.17em
/// di kiri-kanan (ala \operatorname TeX yang diberi muskip).
pub(super) fn mark_operator(node: MathNode) -> MathNode {
    MathNode::Row(vec![
        MathNode::Space(0.17),
        mark_text(node),
        MathNode::Space(0.17),
    ])
}

/// `\mathbb{R}` -> huruf double-struck Unicode (subset umum).
pub(super) fn map_blackboard(node: MathNode) -> MathNode {
    fn map_char(ch: char) -> Option<char> {
        Some(match ch {
            'R' => 'ℝ',
            'N' => 'ℕ',
            'Z' => 'ℤ',
            'Q' => 'ℚ',
            'C' => 'ℂ',
            'P' => 'ℙ',
            'E' => '𝔼',
            _ => return None,
        })
    }
    match node {
        MathNode::Symbol { ch, class } => match map_char(ch) {
            Some(m) => MathNode::Symbol {
                ch: m,
                class: SymbolClass::Letter,
            },
            None => MathNode::Symbol { ch, class },
        },
        MathNode::Row(items) => MathNode::Row(items.into_iter().map(map_blackboard).collect()),
        other => other,
    }
}
