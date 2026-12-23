//! Jalur LaTeX eksternal — padanan `TexTemplate` ManimCE yang
//! mencompile via `latex` + `dvipng` (fallback presisi penuh ketika
//! subset parser bawaan tidak cukup).
//!
//! Pipeline: `.tex` -> `latex` (DVI) -> `dvipng` (PNG transparan).
//! Semua dipanggil sebagai subprocess — tanpa dependency Rust baru,
//! sama seperti [`crate::VideoWriter`](remanim_render) yang memanggil
//! ffmpeg. Jika TeX tidak terpasang, error jelas dengan petunjuk.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::MathError;

/// Compiler LaTeX eksternal.
#[derive(Debug, Clone)]
pub struct ExternalLatex {
    /// Binary `latex` (default "latex", bisa path absolut).
    pub latex_bin: String,
    /// Binary `dvipng`.
    pub dvipng_bin: String,
    /// DPI output (default 300, mirip ManimCE `-D 300`).
    pub dpi: u32,
}

impl Default for ExternalLatex {
    fn default() -> Self {
        Self {
            latex_bin: "latex".into(),
            dvipng_bin: "dvipng".into(),
            dpi: 300,
        }
    }
}

impl ExternalLatex {
    pub fn new() -> Self {
        Self::default()
    }

    fn which(bin: &str) -> bool {
        Command::new(bin)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// Cek ketersediaan `latex` + `dvipng` di sistem.
    pub fn available(&self) -> bool {
        Self::which(&self.latex_bin) && Self::which(&self.dvipng_bin)
    }

    /// Template dokumen ala ManimCE (preview standalone).
    fn document(tex: &str) -> String {
        format!(
            "\\documentclass[preview,border=2pt]{{standalone}}\n\
             \\usepackage{{amsmath,amssymb}}\n\
             \\begin{{document}}\n\
             $\\displaystyle {tex}$\n\
             \\end{{document}}\n"
        )
    }

    /// Compile formula jadi PNG transparan. Mengembalikan path PNG.
    pub fn compile_png(&self, tex: &str, out_path: &Path) -> Result<PathBuf, MathError> {
        if tex.is_empty() {
            return Err(MathError::LatexCompile("formula kosong".into()));
        }
        let tmp = std::env::temp_dir().join(format!(
            "remanim_tex_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&tmp)
            .map_err(|e| MathError::LatexCompile(format!("gagal buat dir temporer: {e}")))?;
        let tex_file = tmp.join("remanim.tex");
        std::fs::write(&tex_file, Self::document(tex))
            .map_err(|e| MathError::LatexCompile(format!("gagal tulis .tex: {e}")))?;

        let result = (|| -> Result<PathBuf, MathError> {
            let run = Command::new(&self.latex_bin)
                .args(["-interaction=batchmode", "-halt-on-error"])
                .arg("remanim.tex")
                .current_dir(&tmp)
                .output()
                .map_err(|e| {
                    MathError::LatexCompile(format!("gagal jalankan {}: {e}", self.latex_bin))
                })?;
            if !run.status.success() {
                let log = std::fs::read_to_string(tmp.join("remanim.log")).unwrap_or_default();
                let tail: String = log
                    .lines()
                    .rev()
                    .take(15)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join("\n");
                return Err(MathError::LatexCompile(format!(
                    "latex exit {:?}\n--- log (tail) ---\n{}",
                    run.status.code(),
                    tail
                )));
            }
            let dvi = tmp.join("remanim.dvi");
            if !dvi.exists() {
                return Err(MathError::LatexCompile(
                    "remanim.dvi tidak dihasilkan".into(),
                ));
            }
            let run2 = Command::new(&self.dvipng_bin)
                .args([
                    "-T",
                    "tight",
                    "-D",
                    &self.dpi.to_string(),
                    "-bg",
                    "Transparent",
                ])
                .arg("-o")
                .arg(out_path.to_string_lossy().as_ref())
                .arg("remanim.dvi")
                .current_dir(&tmp)
                .output()
                .map_err(|e| MathError::LatexCompile(format!("gagal jalankan dvipng: {e}")))?;
            if !run2.status.success() {
                return Err(MathError::LatexCompile(format!(
                    "dvipng exit {:?}: {}",
                    run2.status.code(),
                    String::from_utf8_lossy(&run2.stderr)
                )));
            }
            if !out_path.exists() {
                return Err(MathError::LatexCompile(
                    "PNG output tidak dihasilkan".into(),
                ));
            }
            Ok(out_path.to_path_buf())
        })();

        let _ = std::fs::remove_dir_all(&tmp);
        result
    }

    /// Compile + baca bytes PNG.
    pub fn compile_png_bytes(&self, tex: &str) -> Result<Vec<u8>, MathError> {
        let out = std::env::temp_dir().join(format!(
            "remanim_tex_out_{}.png",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let path = self.compile_png(tex, &out)?;
        let bytes = std::fs::read(&path)
            .map_err(|e| MathError::LatexCompile(format!("gagal baca PNG: {e}")))?;
        let _ = std::fs::remove_file(&path);
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compile_when_tex_available() {
        let ext = ExternalLatex::new();
        if !ext.available() {
            eprintln!("skip: latex/dvipng tidak terpasang di sistem ini");
            return;
        }
        let png = ext
            .compile_png_bytes(r"\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}")
            .expect("compile gagal");
        assert!(png.len() > 500, "PNG terlalu kecil: {} bytes", png.len());
        assert_eq!(&png[..4], &[0x89, b'P', b'N', b'G']);
    }

    #[test]
    fn empty_formula_errors() {
        let ext = ExternalLatex::new();
        assert!(ext.compile_png_bytes("").is_err());
    }
}
