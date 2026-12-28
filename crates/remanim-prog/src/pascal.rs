//! Adapter Pascal — compile sekali via `fpc`, lalu jalankan binary hasil.
//!
//! Strategi:
//! - **detect**: `fpc -h` (baris pertama berisi banner
//!   "Free Pascal Compiler version ..."; flag `-v` butuh argumen nilai
//!   verbose, jadi tidak dipakai untuk probe).
//! - **run** dua tahap di direktori temp terisolasi:
//!   1. tulis sumber ke `<temp>/prog.pas`, compile
//!      `fpc -oprog prog.pas` dengan SETENGAH timeout — gagal compile
//!      -> `ProgError::Runtime` dengan stderr compiler.
//!   2. sukses -> jalankan binary `<temp>/prog` (nama sesuai flag
//!      `-oprog`) dengan sisa setengah timeout — exit != 0
//!      -> `ProgError::Runtime` dengan stderr program.
//! - **stdout gabungan**: log compile (baris non-kosong, di-trim)
//!      diprepend ke stdout program, sesuai kontrak. Karena
//!      `ProgOutput::guess` mengambil baris terakhir, nilai di-parse
//!      HANYA dari stdout program agar log compile tidak mengganggu
//!      (program yang tidak mencetak apa pun -> `ProgValue::Unit`).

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

/// Runner Pascal (`fpc` di PATH).
#[derive(Debug)]
pub struct PascalRunner;

impl ProgramRunner for PascalRunner {
    fn lang(&self) -> &'static str {
        "pascal"
    }
    fn extension(&self) -> &'static str {
        "pas"
    }

    fn detect(&self) -> Option<ProgTool> {
        // fpc -h mencetak banner versi + help langsung ke stdout dan keluar.
        build_tool("fpc", "-h")
    }

    fn run_with_timeout(&self, source: &str, timeout: Duration) -> Result<ProgOutput, ProgError> {
        let tool = self
            .detect()
            .ok_or_else(|| ProgError::ToolNotFound("fpc".into()))?;
        let fpc = Path::new(&tool.binary);
        let tmp = TempProgram::write("pascal", "pas", source)?;
        let half = timeout / 2;

        // Tahap 1: compile. .o dan binary muncul di dir temp (auto-cleanup).
        let (ccode, cstdout, cstderr) =
            run_timeout(fpc, &["-oprog", "prog.pas"], &tmp.dir, half)?;
        if ccode != 0 {
            return Err(ProgError::Runtime {
                code: ccode,
                stderr: truncate(&cstderr),
            });
        }

        // Tahap 2: jalankan binary hasil compile.
        let bin = tmp.dir.join("prog");
        let (code, pstdout, pstderr) = run_timeout(&bin, &[], &tmp.dir, half)?;
        if code != 0 {
            return Err(ProgError::Runtime {
                code,
                stderr: truncate(&pstderr),
            });
        }

        // stdout gabungan: log compile (ringkas) + stdout program.
        let mut stdout = String::new();
        for line in cstdout.lines().filter(|l| !l.trim().is_empty()) {
            stdout.push_str(line.trim());
            stdout.push('\n');
        }
        stdout.push_str(&pstdout);

        // Nilai HANYA dari stdout program — guess di sumber terpisah lalu
        // stdout-nya ditimpa versi gabungan.
        let mut out = ProgOutput::guess(pstdout, pstderr, code);
        out.stdout = stdout;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::ProgValue;

    const GOOD: &str = "program Prog;\nbegin\n  writeln(6*7);\nend.\n";
    const BAD: &str = "program Bad;\nbegin\n  writeln(undefinedvar);\nend.\n";

    fn runner() -> PascalRunner {
        PascalRunner
    }

    #[test]
    fn compile_and_run_number() {
        if runner().detect().is_none() {
            eprintln!("skip: fpc tidak ada di PATH");
            return;
        }
        let out = runner().run(GOOD).unwrap();
        assert!(out.success());
        assert_eq!(out.value, ProgValue::Number(42.0));
        // stdout gabungan harus berakhir dengan output program.
        assert!(out.stdout.trim_end().ends_with("42"));
    }

    #[test]
    fn compile_error_is_runtime() {
        if runner().detect().is_none() {
            eprintln!("skip: fpc tidak ada di PATH");
            return;
        }
        let err = runner().run(BAD).unwrap_err();
        assert!(
            matches!(err, ProgError::Runtime { .. }),
            "gagal compile harus Runtime, dapat {err:?}"
        );
    }

    #[test]
    fn silent_program_is_unit() {
        if runner().detect().is_none() {
            eprintln!("skip: fpc tidak ada di PATH");
            return;
        }
        let src = "program Silent;\nbegin\nend.\n";
        let out = runner().run(src).unwrap();
        assert_eq!(out.value, ProgValue::Unit);
    }

    #[test]
    fn no_tool_is_error_not_panic() {
        if runner().detect().is_some() {
            return;
        }
        let err = runner().run(GOOD).unwrap_err();
        assert!(matches!(err, ProgError::ToolNotFound(_)));
    }
}
