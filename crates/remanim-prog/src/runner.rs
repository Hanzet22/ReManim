//! Kontrak runner program matematika (trait + model nilai). JANGAN diubah
//! oleh subagent — semua adapter mengikuti kontrak ini.

use std::time::Duration;

/// Nilai hasil eksekusi program matematika.
#[derive(Debug, Clone, PartialEq)]
pub enum ProgValue {
    Number(f64),
    Bool(bool),
    Text(String),
    List(Vec<ProgValue>),
    Matrix(Vec<Vec<f64>>),
    /// Program tidak menghasilkan nilai (hanya mencetak dsb.).
    Unit,
}

impl ProgValue {
    /// Format ringkas ala REPL untuk display scene.
    pub fn to_display(&self) -> String {
        match self {
            ProgValue::Number(n) => {
                if n.fract() == 0.0 && n.abs() < 1e15 {
                    format!("{}", *n as i64)
                } else {
                    format!("{n}")
                }
            }
            ProgValue::Bool(b) => format!("{b}"),
            ProgValue::Text(s) => s.clone(),
            ProgValue::List(items) => {
                let inner: Vec<String> = items.iter().map(|v| v.to_display()).collect();
                format!("[{}]", inner.join(", "))
            }
            ProgValue::Matrix(rows) => {
                let inner: Vec<String> = rows
                    .iter()
                    .map(|r| {
                        let cells: Vec<String> = r.iter().map(|c| ProgValue::Number(*c).to_display()).collect();
                        format!("[{}]", cells.join(", "))
                    })
                    .collect();
                format!("[{}]", inner.join("; "))
            }
            ProgValue::Unit => "(no value)".to_string(),
        }
    }

    /// Parse angka dari string stdout (best-effort) -> ProgValue.
    pub fn parse_guess(s: &str) -> ProgValue {
        let t = s.trim();
        if let Ok(n) = t.parse::<f64>() {
            return ProgValue::Number(n);
        }
        if t == "True" || t == "true" {
            return ProgValue::Bool(true);
        }
        if t == "False" || t == "false" {
            return ProgValue::Bool(false);
        }
        // list sederhana "[1, 2, 3]" / "(1;2;3)"
        let cleaned = t
            .trim_start_matches(['[', '('])
            .trim_end_matches([']', ')']);
        let parts: Vec<&str> = cleaned.split([',', ';']).collect();
        if parts.len() > 1 {
            let nums: Option<Vec<f64>> = parts.iter().map(|p| p.trim().parse::<f64>().ok()).collect();
            if let Some(nums) = nums {
                return ProgValue::List(nums.into_iter().map(ProgValue::Number).collect());
            }
        }
        ProgValue::Text(t.to_string())
    }
}

/// Output eksekusi program.
#[derive(Debug, Clone)]
pub struct ProgOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    /// Nilai terstruktur yang berhasil diparse dari stdout (best-effort,
    /// baris terakhir non-kosong).
    pub value: ProgValue,
}

impl ProgOutput {
    pub fn success(&self) -> bool {
        self.exit_code == 0
    }

    /// Bangun output dari stdout/stderr/exit, dengan parse nilai guess.
    pub fn guess(stdout: String, stderr: String, exit_code: i32) -> Self {
        let last = stdout.lines().rev().find(|l| !l.trim().is_empty());
        let value = last.map(ProgValue::parse_guess).unwrap_or(ProgValue::Unit);
        Self {
            stdout,
            stderr,
            exit_code,
            value,
        }
    }
}

/// Error runner.
#[derive(Debug, thiserror::Error)]
pub enum ProgError {
    #[error("tool '{0}' tidak ditemukan di PATH")]
    ToolNotFound(String),
    #[error("program gagal (exit {code}): {stderr}")]
    Runtime { code: i32, stderr: String },
    #[error("timeout setelah {0} detik")]
    Timeout(u64),
    #[error("error parse: {0}")]
    Parse(String),
    #[error("io: {0}")]
    Io(String),
}

/// Tool terdeteksi (interpreter/compiler di PATH atau embedded).
#[derive(Debug, Clone)]
pub struct ProgTool {
    /// Path absolut binary, atau "<embedded>" untuk kmini.
    pub binary: String,
    /// Baris versi pertama (best-effort).
    pub version: String,
}

/// Trait runner per bahasa. Semua runner WAJIB:
/// - bekerja di direktori temp terisolasi (auto-cleanup),
/// - punya timeout (default 10 detik),
/// - tidak pernah panic bila tool tidak ada (return Err).
pub trait ProgramRunner: Send + Sync {
    /// Kode bahasa singkat: "haskell" | "j" | "k" | "lean" | "pascal" | "perl".
    fn lang(&self) -> &'static str;

    /// Ekstensi file sumber: "hs" | "ijs" | "k" | "lean" | "pas" | "pl".
    fn extension(&self) -> &'static str;

    /// Deteksi tool di PATH (binary + versi). kmini: selalu Some(embedded).
    fn detect(&self) -> Option<ProgTool>;

    /// Jalankan kode sumber dengan timeout default.
    fn run(&self, source: &str) -> Result<ProgOutput, ProgError> {
        self.run_with_timeout(source, Duration::from_secs(10))
    }

    /// Jalankan kode sumber dengan timeout eksplisit.
    fn run_with_timeout(&self, source: &str, timeout: Duration)
        -> Result<ProgOutput, ProgError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_formats() {
        assert_eq!(ProgValue::Number(42.0).to_display(), "42");
        assert_eq!(ProgValue::Number(3.5).to_display(), "3.5");
        assert_eq!(ProgValue::Bool(true).to_display(), "true");
        assert_eq!(
            ProgValue::List(vec![
                ProgValue::Number(1.0),
                ProgValue::Number(2.0),
                ProgValue::Number(3.0)
            ])
            .to_display(),
            "[1, 2, 3]"
        );
        assert_eq!(
            ProgValue::Matrix(vec![vec![1.0, 2.0], vec![3.0, 4.0]]).to_display(),
            "[[1, 2]; [3, 4]]"
        );
    }

    #[test]
    fn parse_guess_numbers_and_lists() {
        assert_eq!(ProgValue::parse_guess("42"), ProgValue::Number(42.0));
        assert_eq!(ProgValue::parse_guess("2.75"), ProgValue::Number(2.75));
        assert_eq!(
            ProgValue::parse_guess("[1, 2, 3]"),
            ProgValue::List(vec![
                ProgValue::Number(1.0),
                ProgValue::Number(2.0),
                ProgValue::Number(3.0)
            ])
        );
        assert_eq!(
            ProgValue::parse_guess("(1;2)"),
            ProgValue::List(vec![ProgValue::Number(1.0), ProgValue::Number(2.0)])
        );
        assert_eq!(
            ProgValue::parse_guess("hello world"),
            ProgValue::Text("hello world".into())
        );
    }

    #[test]
    fn guess_takes_last_line() {
        let out = ProgOutput::guess("noise\n42\n".into(), String::new(), 0);
        assert_eq!(out.value, ProgValue::Number(42.0));
        assert!(out.success());
    }
}
