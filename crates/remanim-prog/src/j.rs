//! Adapter J — jalankan skrip J (`.ijs`) via binary `jconsole`.
//!
//! Strategi:
//! - **detect**: `jconsole` di PATH, probe versi via flag `-v`. Flag itu
//!   tidak selalu didukung semua build J — bila probe gagal, binary tetap
//!   dilaporkan dengan versi kosong (yang penting binary ada). Catatan:
//!   JDK juga punya binary bernama `jconsole` (monitor JMX) — bisa
//!   false-positive; versi kosong/ganjil adalah indikasinya.
//! - **run**: tulis sumber ke `<temp>/prog.ijs`, jalankan
//!   `jconsole prog.ijs` apa adanya (stdin null, timeout direspect via
//!   `run_timeout`). J TIDAK mencetak nilai ekspresi otomatis — sumber
//!   WAJIB memakai `echo` untuk memunculkan hasil, contoh
//!   `echo 6*7` -> baris `42` (J evaluasi kanan-ke-kiri).
//! - **parse**: `ProgOutput::guess` (baris terakhir stdout) — angka,
//!   bool, list `[1, 2, 3]`, atau teks.
//!
//! Error runtime -> `ProgError::Runtime` (stderr ter-truncasi);
//! tanpa tool -> `ProgError::ToolNotFound`.

use std::path::Path;
use std::time::Duration;

use crate::exec::{build_tool, run_timeout, TempProgram};
use crate::runner::{ProgError, ProgOutput, ProgTool, ProgramRunner};

/// Batas panjang stderr yang dibawa dalam error runtime.
const MAX_STDERR: usize = 2000;

/// Truncasi stderr (aman terhadap boundary unicode).
fn truncate(s: &str) -> String {
    if s.chars().count() <= MAX_STDERR {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(MAX_STDERR).collect();
        t.push('…');
        t
    }
}

/// Runner J (`jconsole` di PATH).
#[derive(Debug)]
pub struct JRunner;

impl ProgramRunner for JRunner {
    fn lang(&self) -> &'static str {
        "j"
    }
    fn extension(&self) -> &'static str {
        "ijs"
    }

    fn detect(&self) -> Option<ProgTool> {
        // `jconsole -v` tidak selalu dikenali; bila probe gagal, versi
        // kosong tetap boleh — yang penting binary jconsole ada.
        build_tool("jconsole", "-v")
    }

    fn run_with_timeout(&self, source: &str, timeout: Duration) -> Result<ProgOutput, ProgError> {
        let tool = self
            .detect()
            .ok_or_else(|| ProgError::ToolNotFound("jconsole".into()))?;
        let jconsole = Path::new(&tool.binary);
        let tmp = TempProgram::write("j", "ijs", source)?;
        let (code, stdout, stderr) = run_timeout(jconsole, &["prog.ijs"], &tmp.dir, timeout)?;
        if code != 0 {
            return Err(ProgError::Runtime {
                code,
                stderr: truncate(&stderr),
            });
        }
        Ok(ProgOutput::guess(stdout, stderr, code))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::ProgValue;

    fn runner() -> JRunner {
        JRunner
    }

    #[test]
    fn echo_number() {
        if runner().detect().is_none() {
            eprintln!("skip: jconsole tidak ada di PATH");
            return;
        }
        let out = runner().run("echo 6*7").unwrap();
        assert!(out.success());
        assert_eq!(out.value, ProgValue::Number(42.0));
    }

    #[test]
    fn echo_kanan_ke_kiri() {
        if runner().detect().is_none() {
            eprintln!("skip: jconsole tidak ada di PATH");
            return;
        }
        // J evaluasi kanan-ke-kiri: 2*3 dulu, lalu 1+6.
        let out = runner().run("echo 1+2*3").unwrap();
        assert_eq!(out.value, ProgValue::Number(7.0));
    }

    #[test]
    fn echo_text() {
        if runner().detect().is_none() {
            eprintln!("skip: jconsole tidak ada di PATH");
            return;
        }
        let out = runner().run("echo 'halo'").unwrap();
        assert_eq!(out.value, ProgValue::Text("halo".into()));
    }

    #[test]
    fn no_tool_is_error_not_panic() {
        if runner().detect().is_some() {
            return;
        }
        let err = runner().run("echo 1").unwrap_err();
        assert!(matches!(err, ProgError::ToolNotFound(_)));
    }
}
