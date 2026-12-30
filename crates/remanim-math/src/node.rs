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
    /// Tabel dengan alignment sel eksplisit — padanan
    /// `mtable@columnalign` / `mtable@rowalign` MathML. Layout seperti
    /// [`MathNode::Matrix`] dengan perataan per-kolom (horizontal) dan
    /// per-baris (vertikal); tanpa attr ini parser menghasilkan
    /// [`MathNode::Matrix`] biasa.
    Table {
        rows: Vec<Vec<MathNode>>,
        delim: MatrixDelim,
        /// Perataan horizontal per kolom (daftar lebih pendek dari
        /// jumlah kolom: nilai TERAKHIR diulang untuk kolom sisanya).
        colalign: Vec<ColAlign>,
        /// Perataan vertikal per baris (daftar lebih pendek dari jumlah
        /// baris: nilai TERAKHIR diulang untuk baris sisanya).
        rowalign: Vec<RowAlign>,
    },
    /// Spasi horizontal dalam em.
    Space(f32),
    /// Mode math/text style — padanan `\displaystyle` / `\textstyle`.
    /// `display = true` -> limits big-op di bawah/atas, frac ukuran penuh.
    Style {
        body: Box<MathNode>,
        display: bool,
    },
    /// Operator dengan limits (padanan `\lim`, `\sum_{..}^{..}`,
    /// `\overset`/`\underset`). Saat display style: sub di bawah, sup di
    /// atas; saat inline: sub/sup di samping (degrade ke msub/msup).
    Limits {
        base: Box<MathNode>,
        sub: Option<Box<MathNode>>,
        sup: Option<Box<MathNode>>,
    },
    /// Tumpukan baris ter-center — padanan `\begin{align}` /
    /// `\begin{aligned}` (dengan `&` di-flatten) dan `\substack`.
    Stack { rows: Vec<MathNode> },
    /// Ruang selebar konten tanpa menggambar glyph — `\phantom` /
    /// `\hphantom`. `horizontal = true` -> hanya lebar dipertahankan.
    Phantom {
        body: Box<MathNode>,
        horizontal: bool,
    },
    /// Grup dengan varian font (`\mathrm \mathbf \mathit \mathsf`).
    Font {
        body: Box<MathNode>,
        variant: MathVariant,
    },
    /// Coretan diagonal (slash overlay) di atas base — padanan `\not=`.
    Not { body: Box<MathNode> },
    /// Garis di atas/bawah base — padanan `\overline` / `\underline`.
    OverUnder { base: Box<MathNode>, over: bool },
    /// Kurung kurawal horizontal dengan label — padanan
    /// `\overbrace{..}^{..}` / `\underbrace{..}_{..}`.
    Brace {
        body: Box<MathNode>,
        label: Option<Box<MathNode>>,
        over: bool,
    },
    /// Kotak/garis keliling — padanan `\menclose` MathML.
    Enclose {
        body: Box<MathNode>,
        kind: EncloseKind,
    },
}

/// Varian font untuk grup `\mathrm \mathbf \mathit \mathsf` /
/// `mathvariant` MathML.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MathVariant {
    /// Matematika biasa (default): huruf italic.
    ///
    /// Dipakai parser MathML sebagai **marker transparan** untuk
    /// `<munder>`: layout [`MathNode::Limits`] dengan base
    /// `Font { variant: Math }` menempatkan script SELALU di bawah
    /// (MathML munder tidak degrade ke samping di text style), dan
    /// wrapper ini tidak mengubah varian/konteks apa pun.
    Math,
    /// `\mathrm` / `\operatorname` — semua upright.
    Normal,
    /// `\mathbf` — upright + tebal (di-layout double-draw offset kecil).
    Bold,
    /// `\mathit` — huruf italic eksplisit.
    Italic,
    /// `\mathsf` — upright (approximasi: tanpa font sans terpisah).
    Sans,
    /// Style skrip (`<mstyle scriptlevel="1">` MathML): konten digambar
    /// 30% lebih kecil (padanan `\scriptstyle`).
    Script,
}

/// Jenis garis kotak `\menclose`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncloseKind {
    /// `notation="box"` — kotak tertutup.
    Box,
    /// `notation="box-notch"` — kotak dengan sudut kanan-atas terpotong.
    BoxNotch,
    /// `notation="rounded"` — kotak sudut membulat. Polyline tidak bisa
    /// melengkung, jadi di-approximasi kotak bersudut terpotong (chamfer).
    Rounded,
    /// `notation="longdiv"` — pembagian panjang: bar atas + dinding kanan
    /// + kait kecil di kiri atas.
    Longdiv,
    /// `notation="actuarial"` — bar atas + dinding kanan saja (seperti ¬).
    Actuarial,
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

/// Perataan horizontal sel per kolom — padanan `mtable@columnalign`
/// MathML (nilai `left` / `center` / `right`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColAlign {
    /// Sel rata kiri pada kolomnya.
    Left,
    /// Sel ter-center pada kolomnya (default).
    Center,
    /// Sel rata kanan pada kolomnya.
    Right,
}

/// Perataan vertikal sel per baris — padanan `mtable@rowalign` MathML
/// (nilai `top` / `bottom` / `center` / `baseline`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowAlign {
    /// Tepi atas sel sejajar dengan tepi atas band baris.
    Top,
    /// Sel ter-center vertikal pada band baris (default layout).
    Center,
    /// Tepi bawah sel sejajar dengan tepi bawah band baris.
    Bottom,
    /// Baseline sel sejajar — di-layout fallback ke [`RowAlign::Center`]
    /// (band layout tidak menyimpan info baseline antar cell; fallback
    /// terdokumentasi sebagai approximasi).
    Baseline,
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
            MathNode::Style { body: inner, .. }
            | MathNode::Font { body: inner, .. }
            | MathNode::Not { body: inner }
            | MathNode::OverUnder { base: inner, .. }
            | MathNode::Brace { body: inner, .. }
            | MathNode::Enclose { body: inner, .. }
            | MathNode::Limits { base: inner, .. } => inner.class_first(),
            MathNode::Stack { rows } => rows.first().and_then(|n| n.class_first()),
            other => other.class(),
        }
    }

    /// Kelas simbol TERAKHIR dari subtree — dipakai untuk spacing
    /// antar node dalam Row.
    pub fn class_last(&self) -> Option<SymbolClass> {
        match self {
            MathNode::Row(items) => items.last().and_then(|n| n.class_last()),
            MathNode::Style { body: inner, .. }
            | MathNode::Font { body: inner, .. }
            | MathNode::Not { body: inner }
            | MathNode::OverUnder { base: inner, .. }
            | MathNode::Brace { body: inner, .. }
            | MathNode::Enclose { body: inner, .. }
            | MathNode::Limits { base: inner, .. } => inner.class_last(),
            MathNode::Stack { rows } => rows.last().and_then(|n| n.class_last()),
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

    // ------------------------------------------------------------------
    // Node baru v1.0.3
    // ------------------------------------------------------------------

    fn letter(ch: char) -> MathNode {
        MathNode::Symbol {
            ch,
            class: SymbolClass::Letter,
        }
    }

    #[test]
    fn limits_class_first_delegates_to_base() {
        // \sum punya class Operator — Limits harus mewarisi untuk spacing
        let n = MathNode::Limits {
            base: Box::new(MathNode::Symbol {
                ch: '∑',
                class: SymbolClass::Operator,
            }),
            sub: Some(Box::new(letter('i'))),
            sup: None,
        };
        assert_eq!(n.class_first(), Some(SymbolClass::Operator));
        assert_eq!(n.class_last(), Some(SymbolClass::Operator));
    }

    #[test]
    fn style_font_not_delegate_class() {
        let sty = MathNode::Style {
            body: Box::new(letter('x')),
            display: true,
        };
        assert_eq!(sty.class_first(), Some(SymbolClass::Letter));

        let f = MathNode::Font {
            body: Box::new(letter('b')),
            variant: MathVariant::Bold,
        };
        assert_eq!(f.class_last(), Some(SymbolClass::Letter));

        let not = MathNode::Not {
            body: Box::new(MathNode::Symbol {
                ch: '=',
                class: SymbolClass::Relation,
            }),
        };
        assert_eq!(not.class_first(), Some(SymbolClass::Relation));
    }

    #[test]
    fn stack_class_first_last_rows() {
        let s = MathNode::Stack {
            rows: vec![MathNode::Row(vec![letter('a')]), MathNode::Row(vec![letter('b')])],
        };
        assert_eq!(s.class_first(), Some(SymbolClass::Letter));
        assert_eq!(s.class_last(), Some(SymbolClass::Letter));
    }

    #[test]
    fn phantom_has_no_class() {
        // phantom tidak terlihat — tidak boleh memicu spacing operator
        let p = MathNode::Phantom {
            body: Box::new(MathNode::Symbol {
                ch: '+',
                class: SymbolClass::Operator,
            }),
            horizontal: true,
        };
        assert_eq!(p.class_first(), None);
        assert_eq!(p.class_last(), None);
    }

    #[test]
    fn brace_enclose_delegate_class() {
        let br = MathNode::Brace {
            body: Box::new(letter('x')),
            label: Some(Box::new(letter('n'))),
            over: true,
        };
        assert_eq!(br.class_first(), Some(SymbolClass::Letter));
        let en = MathNode::Enclose {
            body: Box::new(MathNode::Symbol {
                ch: '1',
                class: SymbolClass::Digit,
            }),
            kind: crate::node::EncloseKind::Box,
        };
        assert_eq!(en.class_last(), Some(SymbolClass::Digit));
    }
}
