//! Adapter Perl — jalankan skrip Perl via binary `perl` di PATH.
//!
//! Strategi:
//! - **detect**: `perl -v` (banner versi "This is perl 5, ..." — modern
//!   di stdout, lama di stderr; `probe_version` menangani keduanya).
//! - **run**: tulis sumber ke `<temp>/prog.pl`, jalankan `perl prog.pl`
//!   di direktori temp dengan stdin null. Timeout direspect via
//!   `run_timeout`.
//! - **parse**: `ProgOutput::guess` — baris terakhir non-kosong stdout
//!   ditebak sebagai angka, bool, list `[1, 2, 3]`, atau teks.
//!
//! Contoh yang ter-parse bersih:
//! - `print 6*7;`                -> `ProgValue::Number(42.0)`
//! - interpolasi array @r        -> `ProgValue::List([2, 4, 6, 8, 10])`
//! - `print "halo";`             -> `ProgValue::Text("halo")`
//!
//! Error runtime (`die`, syntax error) -> `ProgError::Runtime`
//! dengan stderr ter-truncasi. Program tanpa tool -> `ToolNotFound`.

use std::path::Path;
use std::time::Duration;

use crate::exec::{build_tool, run_timeout, TempProgram};
use crate::runner::{ProgError, ProgOutput, ProgTool, ProgramRunner};

/// Batas panjang stderr yang dibawa dalam error runtime (truncasi agar
/// pesan scene tidak membengkak).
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

/// Runner Perl (`perl` di PATH).
#[derive(Debug)]
pub struct PerlRunner;

impl ProgramRunner for PerlRunner {
    fn lang(&self) -> &'static str {
        "perl"
    }
    fn extension(&self) -> &'static str {
        "pl"
    }

    fn detect(&self) -> Option<ProgTool> {
        build_tool("perl", "-v")
    }

    fn run_with_timeout(&self, source: &str, timeout: Duration) -> Result<ProgOutput, ProgError> {
        let tool = self
            .detect()
            .ok_or_else(|| ProgError::ToolNotFound("perl".into()))?;
        let perl = Path::new(&tool.binary);
        let tmp = TempProgram::write("perl", "pl", source)?;
        let (code, stdout, stderr) = run_timeout(perl, &["prog.pl"], &tmp.dir, timeout)?;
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

    fn runner() -> PerlRunner {
        PerlRunner
    }

    #[test]
    fn perl_number() {
        if runner().detect().is_none() {
            eprintln!("skip: perl tidak ada di PATH");
            return;
        }
        let out = runner().run("print 6*7;").unwrap();
        assert!(out.success());
        assert_eq!(out.value, ProgValue::Number(42.0));
    }

    #[test]
    fn perl_list() {
        if runner().detect().is_none() {
            eprintln!("skip: perl tidak ada di PATH");
            return;
        }
        // interpolasi array @r (dengan $" = ", ") — hindari escape berkali-kali
        let out = runner().run("my @r = map { $_ * 2 } 1..5; local $\" = \", \\"; print \\"[@r]\\";").unwrap();
        assert_eq!(
            out.value,
            ProgValue::List(vec![
                ProgValue::Number(2.0),
                ProgValue::Number(4.0),
                ProgValue::Number(6.0),
                ProgValue::Number(8.0),
                ProgValue::Number(10.0),
            ])
        );
    }

    #[test]
    fn perl_text_and_float() {
        if runner().detect().is_none() {
            eprintln!("skip: perl tidak ada di PATH");
            return;
        }
        let out = runner().run("print \\"halo\\";").unwrap();
        assert_eq!(out.value, ProgValue::Text("halo".into()));
        let out = runner().run("print 10/4;").unwrap();
        assert_eq!(out.value, ProgValue::Number(2.5));
    }

    #[test]
    fn perl_runtime_error() {
        if runner().detect().is_none() {
            eprintln!("skip: perl tidak ada di PATH");
            return;
        }
        // die keluar dengan exit 255 di Perl.
        let err = runner().run("die \\"boom\\n\\";").unwrap_err();
        assert!(
            matches!(err, ProgError::Runtime { code: 255, .. }),
            "dapat {err:?}"
        );
    }

    #[test]
    fn perl_timeout_respected() {
        if runner().detect().is_none() {
            eprintln!("skip: perl tidak ada di PATH");
            return;
        }
        let err = runner()
            .run_with_timeout("sleep 5;", Duration::from_secs(1))
            .unwrap_err();
        assert!(matches!(err, ProgError::Timeout(1)), "dapat {err:?}");
    }

    #[test]
    fn no_tool_is_error_not_panic() {
        if runner().detect().is_some() {
            return;
        }
        let err = runner().run("print 1;").unwrap_err();
        assert!(matches!(err, ProgError::ToolNotFound(_)));
    }
}
