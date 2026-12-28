//! Adapter Lean 4 — jalankan file `.lean` via `lean --run`.
//!
//! Strategi:
//! - **detect**: `lean --version` (baris pertama, mis.
//!   "Lean (version 4.x.y, ...)").
//! - **run**: tulis sumber ke `<temp>/prog.lean`, jalankan
//!   `lean --run prog.lean` di direktori temp (stdin null, timeout
//!   direspect via `run_timeout`). Di Lean 4, `#eval` mencetak langsung
//!   ke stdout — contoh `#eval 6*7` -> baris `42`.
//! - **parse**: `ProgOutput::guess` (baris terakhir stdout) — angka,
//!   bool, list `[1, 2, 3]`, atau teks.
//!
//! Error compile/runtime Lean (stderr) -> `ProgError::Runtime`;
//! tanpa tool -> `ProgError::ToolNotFound`. Perhatikan: `lean --run`
//! meng-compile file dulu, jadi sumber besar bisa memakan sebagian
//! timeout — pesan error stderr dibawa utuh (ter-truncasi).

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

/// Runner Lean 4 (`lean` di PATH).
#[derive(Debug)]
pub struct LeanRunner;

impl ProgramRunner for LeanRunner {
    fn lang(&self) -> &'static str {
        "lean"
    }
    fn extension(&self) -> &'static str {
        "lean"
    }

    fn detect(&self) -> Option<ProgTool> {
        build_tool("lean", "--version")
    }

    fn run_with_timeout(&self, source: &str, timeout: Duration) -> Result<ProgOutput, ProgError> {
        let tool = self
            .detect()
            .ok_or_else(|| ProgError::ToolNotFound("lean".into()))?;
        let lean = Path::new(&tool.binary);
        let tmp = TempProgram::write("lean", "lean", source)?;
        let (code, stdout, stderr) =
            run_timeout(lean, &["--run", "prog.lean"], &tmp.dir, timeout)?;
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

    fn runner() -> LeanRunner {
        LeanRunner
    }

    #[test]
    fn eval_number() {
        if runner().detect().is_none() {
            eprintln!("skip: lean tidak ada di PATH");
            return;
        }
        let out = runner().run("#eval 6*7").unwrap();
        assert!(out.success());
        assert_eq!(out.value, ProgValue::Number(42.0));
    }

    #[test]
    fn eval_pow() {
        if runner().detect().is_none() {
            eprintln!("skip: lean tidak ada di PATH");
            return;
        }
        let out = runner().run("#eval 2 ^ 10").unwrap();
        assert_eq!(out.value, ProgValue::Number(1024.0));
    }

    #[test]
    fn compile_error_is_runtime() {
        if runner().detect().is_none() {
            eprintln!("skip: lean tidak ada di PATH");
            return;
        }
        let err = runner().run("#eval undefinedvar").unwrap_err();
        assert!(matches!(err, ProgError::Runtime { .. }), "dapat {err:?}");
    }

    #[test]
    fn no_tool_is_error_not_panic() {
        if runner().detect().is_some() {
            return;
        }
        let err = runner().run("#eval 1").unwrap_err();
        assert!(matches!(err, ProgError::ToolNotFound(_)));
    }
}
