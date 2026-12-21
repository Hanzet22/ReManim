//! Error type untuk pipeline math text.

#[derive(Debug, thiserror::Error)]
pub enum MathError {
    #[error("LaTeX parse failed: {0}")]
    LatexCompile(String),

    #[error("KaTeX parse failed: {0}")]
    Katex(String),

    #[error("MathML parse error: {0}")]
    MathMLParse(String),

    #[error("font load error: {0}")]
    FontLoad(String),

    #[error("unsupported math source")]
    Unsupported,
}
