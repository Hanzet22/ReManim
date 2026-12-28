//! Adapter Haskell — ekspresi murni via `ghc -e`, program via `runghc`.
//!
//! Strategi:
//! - **detect**: `ghc --numeric-version` (fallback `runghc --version`).
//! - **heuristik program vs ekspresi**: sumber yang mengandung
//!   `main =` / `main=` atau punya baris berawalan `do ` dianggap
//!   program (modul/IO); selain itu ekspresi murni.
//! - **program**: tulis `<temp>/prog.hs`, jalankan `runghc prog.hs`;
//!   bila runghc tidak ada di PATH, compile `ghc -v0 prog.hs` (setengah
//!   timeout) lalu jalankan binary `prog` (sisa setengah timeout).
//! - **ekspresi**: `ghc -e "<sumber>"`; bila ghc tidak ada (hanya
//!   runghc terdeteksi), ekspresi dibungkus `main = print (<sumber>)`
//!   dan dijalankan via runghc.
//! - **parse**: `ProgOutput::guess` (baris terakhir). String Haskell
//!   dicetak berkutip (`"halo\n"`): sebelum dianggap `Text`, kutip dan
//!   escape `\n \t \" \\` dibersihkan oleh [`unquote_haskell_stdout`].
//!
//! Contoh:
//! - `"6*7"`                    -> `ProgValue::Number(42.0)`
//! - `"[1..5]"`                 -> `ProgValue::List([1,2,3,4,5])`
//! - `"main = print (sum [1..10])"` -> `ProgValue::Number(55.0)`

use std::path::Path;
use std::time::Duration;

use crate::exec::{build_tool, find_binary, run_timeout, TempProgram};
use crate::runner::{ProgError, ProgOutput, ProgTool, ProgramRunner, ProgValue};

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

/// Heuristik program vs ekspresi: `main =`/`main=` di mana pun, atau
/// baris yang (setelah trim) berupa blok `do` (`do ...` / `do`).
fn is_program(source: &str) -> bool {
    source.contains("main =")
        || source.contains("main=")
        || source
            .lines()
            .any(|l| l.trim_start().starts_with("do ") || l.trim_start() == "do")
}

/// Terjemahkan escape string Haskell (setelah kutip luar dibuang).
fn unescape_haskell(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Bangun ProgOutput dari hasil eksekusi; bila baris terakhir stdout
/// berbentuk string Haskell berkutip (`"..."`), kutip & escape dibuka
/// supaya guess menghasilkan `ProgValue::Text` bersih.
fn unquote_haskell_stdout(stdout: String, stderr: String, code: i32) -> ProgOutput {
    let mut out = ProgOutput::guess(stdout, stderr, code);
    if let ProgValue::Text(t) = &mut out.value {
        if let Some(inner) = t.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
            *t = unescape_haskell(inner);
        }
    }
    out
}

/// Runner Haskell (`ghc`/`runghc` di PATH).
#[derive(Debug)]
pub struct HaskellRunner;

impl ProgramRunner for HaskellRunner {
    fn lang(&self) -> &'static str {
        "haskell"
    }
    fn extension(&self) -> &'static str {
        "hs"
    }

    fn detect(&self) -> Option<ProgTool> {
        // ghc dipilih utama (bisa compile & -e); runghc fallback
        // (hanya bisa interpretasi program).
        build_tool("ghc", "--numeric-version").or_else(|| build_tool("runghc", "--version"))
    }

    fn run_with_timeout(&self, source: &str, timeout: Duration) -> Result<ProgOutput, ProgError> {
        let tool = self
            .detect()
            .ok_or_else(|| ProgError::ToolNotFound("ghc/runghc".into()))?;
        if is_program(source) {
            self.run_program(&tool, source, timeout)
        } else {
            self.run_expression(source, timeout)
        }
    }
}

impl HaskellRunner {
    /// Jalankan sumber ber-`main`: `runghc prog.hs`, atau compile+run
    /// bila runghc tidak ada.
    fn run_program(&self, tool: &ProgTool, source: &str, timeout: Duration) -> Result<ProgOutput, ProgError> {
        let tmp = TempProgram::write("haskell", "hs", source)?;
        if let Some(runghc) = find_binary("runghc") {
            let (code, stdout, stderr) = run_timeout(&runghc, &["prog.hs"], &tmp.dir, timeout)?;
            if code != 0 {
                return Err(ProgError::Runtime {
                    code,
                    stderr: truncate(&stderr),
                });
            }
            Ok(unquote_haskell_stdout(stdout, stderr, code))
        } else {
            // Tanpa runghc: detect() hanya bisa menemukan ghc di jalur ini.
            let ghc = Path::new(&tool.binary);
            let half = timeout / 2;
            let (ccode, _, cstderr) = run_timeout(ghc, &["-v0", "prog.hs"], &tmp.dir, half)?;
            if ccode != 0 {
                return Err(ProgError::Runtime {
                    code: ccode,
                    stderr: truncate(&cstderr),
                });
            }
            // ghc menamai binary sesuai basename sumber: prog.hs -> prog.
            let bin = tmp.dir.join("prog");
            let (code, stdout, stderr) = run_timeout(&bin, &[], &tmp.dir, half)?;
            if code != 0 {
                return Err(ProgError::Runtime {
                    code,
                    stderr: truncate(&stderr),
                });
            }
            Ok(unquote_haskell_stdout(stdout, stderr, code))
        }
    }

    /// Evaluasi ekspresi murni: `ghc -e "<sumber>"`; fallback bungkus
    /// `main = print (<sumber>)` bila hanya runghc yang tersedia.
    fn run_expression(&self, source: &str, timeout: Duration) -> Result<ProgOutput, ProgError> {
        let tmp = TempProgram::write("haskell", "hs", source)?;
        if let Some(ghc) = find_binary("ghc") {
            let (code, stdout, stderr) = run_timeout(&ghc, &["-e", source], &tmp.dir, timeout)?;
            if code != 0 {
                return Err(ProgError::Runtime {
                    code,
                    stderr: truncate(&stderr),
                });
            }
            Ok(unquote_haskell_stdout(stdout, stderr, code))
        } else {
            let runghc = find_binary("runghc")
                .ok_or_else(|| ProgError::ToolNotFound("ghc/runghc".into()))?;
            let wrapped = format!("main = print ({source})");
            std::fs::write(&tmp.source, wrapped.as_bytes())
                .map_err(|e| ProgError::Io(format!("tulis bungkus ekspresi: {e}")))?;
            let (code, stdout, stderr) = run_timeout(&runghc, &["prog.hs"], &tmp.dir, timeout)?;
            if code != 0 {
                return Err(ProgError::Runtime {
                    code,
                    stderr: truncate(&stderr),
                });
            }
            Ok(unquote_haskell_stdout(stdout, stderr, code))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runner() -> HaskellRunner {
        HaskellRunner
    }

    #[test]
    fn expression_number() {
        if runner().detect().is_none() {
            eprintln!("skip: ghc/runghc tidak ada di PATH");
            return;
        }
        let out = runner().run("6*7").unwrap();
        assert!(out.success());
        assert_eq!(out.value, ProgValue::Number(42.0));
    }

    #[test]
    fn expression_list() {
        if runner().detect().is_none() {
            eprintln!("skip: ghc/runghc tidak ada di PATH");
            return;
        }
        let out = runner().run("[1..5]").unwrap();
        assert_eq!(
            out.value,
            ProgValue::List(vec![
                ProgValue::Number(1.0),
                ProgValue::Number(2.0),
                ProgValue::Number(3.0),
                ProgValue::Number(4.0),
                ProgValue::Number(5.0),
            ])
        );
    }

    #[test]
    fn expression_string_unquoted() {
        if runner().detect().is_none() {
            eprintln!("skip: ghc/runghc tidak ada di PATH");
            return;
        }
        // ghc -e "\"halo\\n\"" mencetak `"halo\n"` — kutip & escape
        // harus dibuka menjadi Text("halo\n").
        let out = runner().run("\"halo\\n\"").unwrap();
        assert_eq!(out.value, ProgValue::Text("halo\n".into()));
    }

    #[test]
    fn program_main_sum() {
        if runner().detect().is_none() {
            eprintln!("skip: ghc/runghc tidak ada di PATH");
            return;
        }
        let src = "main :: IO ()\nmain = print (sum [1..10])";
        let out = runner().run(src).unwrap();
        assert!(out.success());
        assert_eq!(out.value, ProgValue::Number(55.0));
    }

    #[test]
    fn program_do_block() {
        if runner().detect().is_none() {
            eprintln!("skip: ghc/runghc tidak ada di PATH");
            return;
        }
        let src = "main = do\n  print (2 ^ 10)";
        let out = runner().run(src).unwrap();
        assert_eq!(out.value, ProgValue::Number(1024.0));
    }

    #[test]
    fn compile_error_is_runtime() {
        if runner().detect().is_none() {
            eprintln!("skip: ghc/runghc tidak ada di PATH");
            return;
        }
        let err = runner().run("main = undefinedvar").unwrap_err();
        assert!(matches!(err, ProgError::Runtime { .. }), "dapat {err:?}");
    }

    #[test]
    fn no_tool_is_error_not_panic() {
        if runner().detect().is_some() {
            return;
        }
        let err = runner().run("6*7").unwrap_err();
        assert!(matches!(err, ProgError::ToolNotFound(_)));
    }

    #[test]
    fn unescape_basics() {
        assert_eq!(unescape_haskell("a\\nb"), "a\nb");
        assert_eq!(unescape_haskell("t\\tq"), "t\tq");
        assert_eq!(unescape_haskell("q\\\"x"), "q\"x");
        assert_eq!(unescape_haskell("b\\\\c"), "b\\c");
    }

    #[test]
    fn heuristic_program_vs_expression() {
        assert!(is_program("main = print 1"));
        assert!(is_program("main=print 1"));
        assert!(is_program("x = 1\nmain = do\n  print x"));
        assert!(is_program("do\n  print 5"));
        assert!(is_program("do { print 5 }"));
        assert!(!is_program("6*7"));
        assert!(!is_program("[1..5]"));
        assert!(!is_program("doSomeThing 3")); // "do " harus di awal baris
    }
}
