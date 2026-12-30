//! ReManim math text pipeline.
//!
//! Mendukung tiga format notasi matematis, semua dinormalisasi ke satu
//! tree [`MathNode`] lalu di-layout dan dijadikan VMobject:
//! - **LaTeX** — parser subset LaTeX bawaan (frac, sqrt, sub/sup,
//!   align, overbrace, limits big-op, prime, dsb.)
//! - **KaTeX** — sintaks subset LaTeX, lewat jalur parser yang sama +
//!   error granular & `validate_katex`
//! - **MathML** — parser XML Presentation MathML bawaan (tanpa
//!   dependency) + converter dua arah LaTeX <-> MathML
//!
//! Font: TTF sistem (DejaVu/Arial dll.) via `owned_ttf_parser`, dengan
//! fallback geometric builtin font untuk WASM / sistem tanpa font.
//!
//! Contoh:
//! ```no_run
//! use remanim_math::{MathTextRenderer, ReMathRenderer, MathSource};
//!
//! let r = ReMathRenderer::with_default_font();
//! let rendered = r.render(&MathSource::Latex(r"x^2 + y^2 = z^2".into())).unwrap();
//! let vms = rendered.to_vmobjects(remanim_core::mobject::Rgba::WHITE);
//! ```

pub mod error;
pub mod external;
pub mod font;
pub mod glyphfont;
pub mod katex;
pub mod latex;
pub mod layout;
pub mod mathml;
pub mod mathtex;
pub mod node;
pub mod pipeline;
pub mod table;
pub mod text;

pub use error::MathError;
pub use external::ExternalLatex;
pub use font::{resolve_font_path, FontManager, FontSpec, Slant, Weight};
pub use glyphfont::{BuiltinStrokeFont, GlyphFont, MathFont, TtfGlyphFont};
pub use katex::{validate_katex, KaTeXError, KaTeXErrorKind, KaTeXWarning};
pub use latex::{LatexError, KNOWN_COMMANDS};
pub use layout::{Layout, LayoutElem};
pub use mathml::{latex_to_mathml, mathml_to_latex};
pub use mathtex::{tex, tex_family, MathTex};
pub use node::{EncloseKind, MathNode, MathVariant, MatrixDelim, SymbolClass};
pub use pipeline::{MathSource, MathTextRenderer, ReMathRenderer, RenderedMath, DEFAULT_FONT_SIZE};
pub use table::{CellAlignment, MathTable, Table, TableConfig, DEFAULT_H_BUFF, DEFAULT_V_BUFF};
pub use text::{TextLayout, TextRenderer, DEFAULT_TEXT_SIZE};
