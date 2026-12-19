//! Error type untuk pipeline math text.

#[derive(Debug, thiserror::Error)]
pub enum MathError {
    #[error("LaTeX compilation failed: {0}")]
    LatexCompile(String),

    #[error("KaTeX rendering failed: {0}")]
    Katex(String),

    #[error("MathML parse error: {0}")]
    MathMLParse(String),

    #[error("unsupported math source")]
    Unsupported,
}
