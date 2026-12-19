//! ReManim math text pipeline.
//!
//! Mendukung tiga format notasi matematis:
//! - **LaTeX**  — kompilasi penuh via engine TeX (tectonic/lualatex) ke SVG
//! - **KaTeX**  — render cepat web-standard (embedded KaTeX WASM/JS)
//! - **MathML** — parse XML semantik, konversi ke glyph paths
//!
//! Semua format dinormalisasi menjadi [`GlyphRun`] yang bisa dirender
//! sebagai VMobject oleh `remanim-render`.

pub mod error;
pub mod mathml;
pub mod pipeline;

pub use error::MathError;
pub use pipeline::{GlyphRun, MathSource, MathTextRenderer};
