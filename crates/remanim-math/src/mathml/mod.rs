//! MathML parser (rewrite penuh).
//!
//! XML tokenizer ditulis tangan (tanpa dependency) supaya crate tetap
//! ringan dan aman untuk build WASM. Element yang didukung:
//! `math mrow mi mn mo mtext ms mfrac msqrt msub msup msubsup mspace
//! mstyle mpadded semantics`.

use crate::error::MathError;
use crate::node::{classify, MathNode, SymbolClass};

// ---------------------------------------------------------------------------
// Mini XML tree
// ---------------------------------------------------------------------------

mod elem;
mod xml;

pub use elem::parse;

#[cfg(test)]
mod tests;
