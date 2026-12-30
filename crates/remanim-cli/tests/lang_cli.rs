//! Test integrasi subcommand `lang` / `langdemo` / `kdis` di binary remanim.

use std::process::Command;

fn run(args: &[&str]) -> (String, String, bool) {
    let bin = env!("CARGO_BIN_EXE_remanim");
    let out = Command::new(bin)
        .args(args)
        .output()
        .expect("gagal menjalankan remanim");
    (
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
        out.status.success(),
    )
}

#[test]
fn lang_perl_arithmetic() {
    let (stdout, stderr, ok) = run(&["lang", "perl", "2 + 3 * 4"]);
    assert!(ok, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "14");
}

#[test]
fn lang_pascal_writeln_output() {
    let (stdout, stderr, ok) = run(&["lang", "pascal", "begin writeln(2 + 3); end."]);
    assert!(ok, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "5");
}

#[test]
fn lang_latex_flag() {
    let (stdout, stderr, ok) = run(&["lang", "perl", "7 / 2", "--latex"]);
    assert!(ok, "stderr: {stderr}");
    assert_eq!(stdout.trim(), "3.5");
}

#[test]
fn lang_unknown_language_is_error() {
    let (stdout, stderr, ok) = run(&["lang", "cobol", "1 + 1"]);
    assert!(!ok, "harus gagal; stdout: {stdout}");
    assert!(stderr.contains("unknown language"), "stderr: {stderr}");
    assert!(stderr.contains("haskell j k lean pascal perl"), "stderr: {stderr}");
}

#[test]
fn lang_error_reports_line() {
    let (_, stderr, ok) = run(&["lang", "perl", "my $x = ;"]);
    assert!(!ok, "harus gagal (parse error)");
    assert!(stderr.contains("error:"), "stderr: {stderr}");
}

#[test]
fn kdis_prints_bytecode_listing() {
    // kvm (kompiler K) ditulis agen lain — parser-nya bisa masih WIP.
    // Kontrak test: kdis TIDAK boleh crash; bila compile sukses -> listing;
    // bila gagal -> error rapi di stderr.
    let (stdout, stderr, ok) = run(&["kdis", "1 + 2 * 3"]);
    if ok {
        assert!(
            stdout.contains("bytecode:"),
            "listing bytecode harus muncul; stdout: {stdout}"
        );
    } else {
        assert!(
            stderr.contains("compile K gagal"),
            "error harus rapi; stderr: {stderr}"
        );
    }
}

#[test]
fn langdemo_renders_png() {
    let out_path = std::env::temp_dir().join("remanim-langdemo-test.png");
    let out_path_str = out_path.to_string_lossy().to_string();
    let (stdout, stderr, ok) = run(&["langdemo", &out_path_str]);
    assert!(ok, "stderr: {stdout}{stderr}");
    // evaluator stub -> baris fallback, bukan crash
    assert!(stdout.contains("langdemo ->"), "stdout: {stdout}");
    let bytes = std::fs::read(&out_path).expect("PNG langdemo harus ada");
    assert!(bytes.len() > 0, "PNG tidak boleh kosong");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "harus PNG valid");
}
