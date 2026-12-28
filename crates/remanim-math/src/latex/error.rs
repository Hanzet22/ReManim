//! Error parse LaTeX terstruktur.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatexError {
    pub message: String,
    pub position: Option<usize>,
    /// Perintah yang bermasalah (untuk saran KaTeX), bila relevan.
    pub command: Option<String>,
}

impl std::fmt::Display for LatexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.position {
            Some(pos) => write!(f, "{} (posisi {})", self.message, pos),
            None => write!(f, "{}", self.message),
        }
    }
}

impl LatexError {
    pub(super) fn new(message: impl Into<String>, position: Option<usize>) -> Self {
        Self {
            message: message.into(),
            position,
            command: None,
        }
    }
}
