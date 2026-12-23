//! Tree notasi matematis — hasil parse LaTeX/KaTeX/MathML.
//!
//! Semua format dinormalisasi ke [`MathNode`] supaya layout engine
//! cukup ditulis satu kali (padangan `manim` yang pakai TeX tree).

/// Kelas simbol — menentukan spasi & metrik (padanan TeX math class).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolClass {
    /// Huruf/identifier (a, b, x, π, α).
    Letter,
    /// Angka.
    Digit,
    /// Operator biner (+, -, ×, ±).
    Operator,
    /// Relasi (=, <, ≤, ≈).
    Relation,
    /// Pembuka (, [.
    Open,
    /// Penutup ), ].
    Close,
    /// Tanda baca . , ;
    Punct,
    /// Lainnya (termasuk teks).
    Other,
}

/// Node tree notasi matematis.
#[derive(Debug, Clone, PartialEq)]
pub enum MathNode {
    /// Deretan node sejajar (padanan mrow / group `{...}`).
    Row(Vec<MathNode>),
    /// Satu simbol/glyph.
    Symbol { ch: char, class: SymbolClass },
    /// Pecahan (padanan `\frac{}{}` / `mfrac`).
    Frac {
        num: Box<MathNode>,
        den: Box<MathNode>,
    },
    /// Akar kuadrat (padanan `\sqrt{}` / `msqrt`).
    Sqrt { body: Box<MathNode> },
    /// Akar pangkat-n (padanan `\sqrt[n]{}` / `mroot`).
    Root {
        body: Box<MathNode>,
        index: Box<MathNode>,
    },
    /// Accent di atas base (padanan `\hat \bar \dot \vec` / `mover`).
    Over { base: Box<MathNode>, mark: char },
    /// Subscript (padanan `x_i` / `msub`).
    Sub {
        base: Box<MathNode>,
        sub: Box<MathNode>,
    },
    /// Superscript (padanan `x^2` / `msup`).
    Sup {
        base: Box<MathNode>,
        sup: Box<MathNode>,
    },
    /// Sub + superscript sekaligus (`x_i^2` / `msubsup`).
    SubSup {
        base: Box<MathNode>,
        sub: Box<MathNode>,
        sup: Box<MathNode>,
    },
    /// Koefisien binomial (padanan `\binom{n}{k}`): stack dengan
    /// kurung tinggi, tanpa garis.
    Binom {
        top: Box<MathNode>,
        bottom: Box<MathNode>,
    },
    /// Matriks / kasus — padanan `\begin{matrix}...\end{matrix}` /
    /// `mtable`. `rows[i][j]` = cell baris i kolom j.
    Matrix {
        rows: Vec<Vec<MathNode>>,
        delim: MatrixDelim,
    },
    /// Spasi horizontal dalam em.
    Space(f32),
}

/// Delimiter matriks (padanan environment LaTeX).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixDelim {
    /// `matrix` / `mtable` — tanpa delimiter.
    None,
    /// `pmatrix` — kurung bulat `( )`.
    Paren,
    /// `bmatrix` — kurung siku `[ ]`.
    Bracket,
    /// `Bmatrix` — kurung kurawal `{ }` (stylized garis + nub).
    Brace,
    /// `cases` — kurawal kiri saja.
    Cases,
    /// `vmatrix` — bar vertikal `| |` (determinan).
    Bar,
}

impl MathNode {
    /// Kelas simbol kalau node ini Symbol (untuk spacing).
    pub fn class(&self) -> Option<SymbolClass> {
        match self {
            MathNode::Symbol { class, .. } => Some(*class),
            _ => None,
        }
    }

    /// Kelas simbol PERTAMA dari subtree — dipakai untuk spacing
    /// antar node dalam Row.
    pub fn class_first(&self) -> Option<SymbolClass> {
        match self {
            MathNode::Row(items) => items.first().and_then(|n| n.class_first()),
            other => other.class(),
        }
    }

    /// Kelas simbol TERAKHIR dari subtree — dipakai untuk spacing
    /// antar node dalam Row.
    pub fn class_last(&self) -> Option<SymbolClass> {
        match self {
            MathNode::Row(items) => items.last().and_then(|n| n.class_last()),
            other => other.class(),
        }
    }
}

/// Klasifikasi karakter ke SymbolClass.
pub fn classify(ch: char) -> SymbolClass {
    match ch {
        '0'..='9' => SymbolClass::Digit,
        'a'..='z' | 'A'..='Z' => SymbolClass::Letter,
        // greek lowercase + uppercase lengkap + varian
        'α' | 'β' | 'γ' | 'δ' | 'ε' | 'ζ' | 'η' | 'θ' | 'ι' | 'κ' | 'λ' | 'μ' | 'ν' | 'ξ' | 'ο'
        | 'π' | 'ρ' | 'ς' | 'σ' | 'τ' | 'υ' | 'φ' | 'χ' | 'ψ' | 'ω' | 'ϑ' | 'ϖ' | 'ϱ' | 'ϕ'
        | 'Α' | 'Β' | 'Γ' | 'Δ' | 'Ε' | 'Ζ' | 'Η' | 'Θ' | 'Ι' | 'Κ' | 'Λ' | 'Μ' | 'Ν' | 'Ξ'
        | 'Ο' | 'Π' | 'Ρ' | 'Σ' | 'Τ' | 'Υ' | 'Φ' | 'Χ' | 'Ψ' | 'Ω' => {
            SymbolClass::Letter
        }
        // double-struck & script huruf (mathbb/mathcal)
        'ℝ' | 'ℕ' | 'ℤ' | 'ℚ' | 'ℂ' | 'ℙ' | '𝔼' | 'ℓ' | 'ℏ' | '℘' | 'ℜ' | 'ℑ' | 'ℵ' => {
            SymbolClass::Letter
        }
        '+' | '-' | '±' | '∓' | '×' | '÷' | '·' | '*' | '∘' | '⊕' | '⊖' | '⊗' | '⊙' | '⋃' | '⋂'
        | '∪' | '∩' | '⊎' | '⊔' | '⊓' | '†' | '‡' | '•' | '⋆' => {
            SymbolClass::Operator
        }
        '=' | '<' | '>' | '≤' | '≥' | '≠' | '≈' | '≡' | '∼' | '≃' | '≅' | '∝' | '≺' | '≻' | '≼'
        | '≽' | '⊂' | '⊃' | '⊆' | '⊇' | '∈' | '∉' | '∋' | '≪' | '≫' | '⊨' | '⊢' | '⊣' | '⇔'
        | '→' | '←' | '↔' | '⇒' | '⇐' | '↦' | '∥' | '≍' | '≔' | '≞' => {
            SymbolClass::Relation
        }
        '(' | '[' | '{' => SymbolClass::Open,
        ')' | ']' | '}' => SymbolClass::Close,
        '.' | ',' | ';' | '!' => SymbolClass::Punct,
        _ => SymbolClass::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_basics() {
        assert_eq!(classify('7'), SymbolClass::Digit);
        assert_eq!(classify('x'), SymbolClass::Letter);
        assert_eq!(classify('+'), SymbolClass::Operator);
        assert_eq!(classify('='), SymbolClass::Relation);
        assert_eq!(classify('('), SymbolClass::Open);
        assert_eq!(classify('π'), SymbolClass::Letter);
        assert_eq!(classify('ζ'), SymbolClass::Letter);
        assert_eq!(classify('Π'), SymbolClass::Letter);
        assert_eq!(classify('ℝ'), SymbolClass::Letter);
        assert_eq!(classify('∈'), SymbolClass::Relation);
        assert_eq!(classify('∪'), SymbolClass::Operator);
    }

    #[test]
    fn class_last_traverses_row() {
        let n = MathNode::Row(vec![
            MathNode::Symbol {
                ch: 'a',
                class: SymbolClass::Letter,
            },
            MathNode::Symbol {
                ch: '+',
                class: SymbolClass::Operator,
            },
        ]);
        assert_eq!(n.class_last(), Some(SymbolClass::Operator));
    }

    #[test]
    fn matrix_node_construction() {
        let cell = || MathNode::Symbol {
            ch: '1',
            class: SymbolClass::Digit,
        };
        let m = MathNode::Matrix {
            rows: vec![vec![cell(), cell()], vec![cell(), cell()]],
            delim: crate::node::MatrixDelim::Paren,
        };
        match m {
            MathNode::Matrix { rows, delim } => {
                assert_eq!(rows.len(), 2);
                assert_eq!(rows[0].len(), 2);
                assert_eq!(delim, crate::node::MatrixDelim::Paren);
            }
            other => panic!("harus Matrix, dapat {other:?}"),
        }
    }
}
