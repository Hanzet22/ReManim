//! Helper eksekusi subprocess dengan timeout — dipakai semua adapter.
//! Sudah final (subagent boleh MEMAKAI, tidak mengubah).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::runner::{ProgError, ProgTool};

/// Counter unik global — menjamin nama dir temp tidak tabrakan antar
/// runner paralel dalam proses yang sama (padangan S7: dua test perl
/// paralel pernah tabrakan milidetik sama).
static SEQ: AtomicU64 = AtomicU64::new(0);

/// Program sumber yang ditulis ke direktori temp terisolasi.
/// Drop = hapus direktori (auto-cleanup).
pub struct TempProgram {
    pub dir: PathBuf,
    pub source: PathBuf,
}

impl TempProgram {
    /// Tulis `source` ke `<tmp>/remanim_prog_<pid>_<millis>/<name>.<ext>`.
    pub fn write(lang_tag: &str, extension: &str, source: &str) -> Result<Self, ProgError> {
        let dir = std::env::temp_dir().join(format!(
            "remanim_prog_{}_{}_{}_{}",
            lang_tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).map_err(|e| ProgError::Io(format!("buat dir temp: {e}")))?;
        let source_path = dir.join(format!("prog.{extension}"));
        std::fs::write(&source_path, source.as_bytes())
            .map_err(|e| ProgError::Io(format!("tulis sumber: {e}")))?;
        Ok(Self {
            dir,
            source: source_path,
        })
    }
}

impl Drop for TempProgram {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Cari binary di PATH, return path absolut.
pub fn find_binary(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
        // Windows tidak relevan (repo target linux), tapi tidak merugikan:
        let candidate_exe = dir.join(format!("{name}.exe"));
        if candidate_exe.is_file() {
            return Some(candidate_exe);
        }
    }
    None
}

/// Probe versi: jalankan `<bin> <version_flag>` dan ambil baris pertama
/// stdout (atau stderr bila stdout kosong). None bila gagal.
pub fn probe_version(bin: &Path, version_flag: &str) -> Option<String> {
    let out = Command::new(bin)
        .arg(version_flag)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = if out.stdout.is_empty() {
        String::from_utf8_lossy(&out.stderr).to_string()
    } else {
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    let first = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    Some(first.chars().take(80).collect())
}

/// Bangun ProgTool dari nama binary + flag versi.
pub fn build_tool(name: &str, version_flag: &str) -> Option<ProgTool> {
    let bin = find_binary(name)?;
    let version = probe_version(&bin, version_flag).unwrap_or_default();
    Some(ProgTool {
        binary: bin.to_string_lossy().to_string(),
        version,
    })
}

/// Jalankan perintah dengan timeout. Return (exit_code, stdout, stderr).
/// Timeouts diimplement dengan loop try_wait (tanpa dependency eksternal).
pub fn run_timeout(
    bin: &Path,
    args: &[&str],
    cwd: &Path,
    timeout: Duration,
) -> Result<(i32, String, String), ProgError> {
    let mut child = Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| ProgError::Io(format!("spawn '{}': {e}", bin.display())))?;

    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                // Ambil output — child sudah selesai, wait() instan.
                let out = child.wait_with_output().map_err(|e| ProgError::Io(e.to_string()))?;
                let code = status.code().unwrap_or(-1);
                return Ok((
                    code,
                    String::from_utf8_lossy(&out.stdout).to_string(),
                    String::from_utf8_lossy(&out.stderr).to_string(),
                ));
            }
            Ok(None) => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(ProgError::Timeout(timeout.as_secs().max(1)));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(ProgError::Io(e.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_binary_perl() {
        // perl selalu ada di sandbox CI linux; kalau tidak ada, skip.
        if find_binary("perl").is_none() {
            eprintln!("perl tidak ada, skip");
            return;
        }
        let tool = build_tool("perl", "-v").unwrap();
        assert!(tool.binary.ends_with("perl"));
        assert!(!tool.version.is_empty());
    }

    #[test]
    fn run_timeout_echo() {
        let dir = std::env::temp_dir();
        let (code, out, _err) = run_timeout(Path::new("/bin/sh"), &["-c", "echo 42"], &dir, Duration::from_secs(5)).expect("sh harus ada");
        assert_eq!(code, 0);
        assert_eq!(out.trim(), "42");
    }

    #[test]
    fn temp_program_cleans_up() {
        let dir_copy;
        {
            let tmp = TempProgram::write("test", "pl", "print 42;\n").unwrap();
            dir_copy = tmp.dir.clone();
            assert!(tmp.source.exists());
        }
        assert!(!dir_copy.exists(), "dir temp harus terhapus saat drop");
    }
}
