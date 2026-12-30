//! Bridge: hasil evaluasi bahasa -> string LaTeX/teks siap render.
//!
//! Modul ini menghubungkan [`LangValue`] dari interpreter bahasa
//! (Haskell/J/K/Lean/Pascal/Perl) dengan pipeline render `remanim-math`:
//!
//! - [`lang_value_to_latex`] — konversi satu nilai ke LaTeX (Int/Real jadi
//!   angka, List/Matrix jadi `pmatrix`, Str di-escape dan dibungkus
//!   `\text{}`).
//! - [`lang_summary`] — `nama_lang: hasil` siap ditampilkan di scene.
//! - [`lang_eval_to_latex`] — eval + konversi LaTeX sekali jalan.
//!
//! Catatan escape: [`escape_latex`] memakai escape LaTeX standar
//! (`\%`, `\&`, `\_`, `\#`, `\{`, `\}`, `\textasciitilde{}`,
//! `\textasciicircum{}`, `\textbackslash{}`).

use crate::{LangError, LangEval, LangValue};

/// Escape karakter khusus LaTeX dari sebuah string.
///
/// Karakter yang di-escape: `\`, `%`, `&`, `_`, `#`, `{`, `}`, `~`, `^`.
/// Backslash di-escape paling penting agar tidak membentuk perintah baru.
pub fn escape_latex(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            '%' => out.push_str("\\%"),
            '&' => out.push_str("\\&"),
            '_' => out.push_str("\\_"),
            '#' => out.push_str("\\#"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            c => out.push(c),
        }
    }
    out
}

/// Format `f64` tanpa trailing zero: `3.0 -> "3"`, `3.50 -> "3.5"`.
/// inf/nan ditangani pemanggil (`\infty` / `\mathrm{NaN}`).
fn format_real(r: f64) -> String {
    if r.fract() == 0.0 && r.abs() < 1e15 {
        // hindari notasi sains untuk angka besar: format langsung
        format!("{r}")
    } else {
        let s = format!("{r}");
        s
    }
}

/// Konversi satu [`LangValue`] menjadi string LaTeX siap untuk MathTex.
///
/// - Int/Real -> angka (Real: trailing zero dihapus; inf/nan ->
///   `\infty` / `\mathrm{NaN}`)
/// - Bool -> `\text{true}` / `\text{false}`
/// - Str -> [`escape_latex`] lalu dibungkus `\text{...}`
/// - List numerik -> `\begin{pmatrix} a & b & c \end{pmatrix}` satu baris;
///   List non-numerik -> `\text{a, b, c}`; List kosong -> `\text{[]}`
/// - Matrix -> environment `pmatrix` multi-baris dengan `\\` antar baris
/// - Unit -> `\mathrm{unit}`
/// - Func(name) -> `\texttt{name}`
pub fn lang_value_to_latex(v: &LangValue) -> String {
    match v {
        LangValue::Int(i) => i.to_string(),
        LangValue::Real(r) => {
            if r.is_nan() {
                "\\mathrm{NaN}".to_string()
            } else if r.is_infinite() {
                if *r > 0.0 {
                    "\\infty".to_string()
                } else {
                    "-\\infty".to_string()
                }
            } else {
                format_real(*r)
            }
        }
        LangValue::Bool(b) => format!("\\text{{{}}}", if *b { "true" } else { "false" }),
        LangValue::Str(s) => format!("\\text{{{}}}", escape_latex(s)),
        LangValue::List(items) => {
            if items.is_empty() {
                return "\\text{[]}".to_string();
            }
            if items.iter().all(|v| matches!(v, LangValue::Int(_) | LangValue::Real(_))) {
                let cells: Vec<String> = items.iter().map(lang_value_to_latex).collect();
                format!("\\begin{{pmatrix}} {} \\end{{pmatrix}}", cells.join(" & "))
            } else {
                // non-numerik: pakai bentuk Display tiap item, join ", ",
                // lalu escape sekali (hindari double-escape)
                let parts: Vec<String> = items.iter().map(|v| v.to_string()).collect();
                format!("\\text{{{}}}", escape_latex(&parts.join(", ")))
            }
        }
        LangValue::Matrix(rows) => {
            let lines: Vec<String> = rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(lang_value_to_latex)
                        .collect::<Vec<_>>()
                        .join(" & ")
                })
                .collect();
            format!("\\begin{{pmatrix}} {} \\end{{pmatrix}}", lines.join(" \\\\ "))
        }
        LangValue::Unit => "\\mathrm{unit}".to_string(),
        LangValue::Func(name) => format!("\\texttt{{{}}}", escape_latex(name)),
    }
}

/// Evaluasi sumber lewat evaluator tertentu dan kembalikan ringkasan
/// `nama_lang: hasil` siap ditampilkan di scene.
pub fn lang_summary(lang: &dyn LangEval, source: &str) -> Result<String, LangError> {
    let v = lang.eval(source)?;
    Ok(format!("{}: {}", lang.name(), v))
}

/// Versi LaTeX dari hasil evaluasi (nyaman untuk MathTex::new).
pub fn lang_eval_to_latex(lang: &dyn LangEval, source: &str) -> Result<String, LangError> {
    let v = lang.eval(source)?;
    Ok(lang_value_to_latex(&v))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lx(v: LangValue) -> String {
        lang_value_to_latex(&v)
    }

    #[test]
    fn int_to_latex() {
        assert_eq!(lx(LangValue::Int(42)), "42");
        assert_eq!(lx(LangValue::Int(-7)), "-7");
        assert_eq!(lx(LangValue::Int(0)), "0");
    }

    #[test]
    fn real_trailing_zero_removed() {
        assert_eq!(lx(LangValue::Real(3.0)), "3");
        assert_eq!(lx(LangValue::Real(3.5)), "3.5");
        assert_eq!(lx(LangValue::Real(0.25)), "0.25");
        assert_eq!(lx(LangValue::Real(-2.0)), "-2");
    }

    #[test]
    fn real_inf_nan() {
        assert_eq!(lx(LangValue::Real(f64::INFINITY)), "\\infty");
        assert_eq!(lx(LangValue::Real(f64::NEG_INFINITY)), "-\\infty");
        assert_eq!(lx(LangValue::Real(f64::NAN)), "\\mathrm{NaN}");
    }

    #[test]
    fn bool_to_latex() {
        assert_eq!(lx(LangValue::Bool(true)), "\\text{true}");
        assert_eq!(lx(LangValue::Bool(false)), "\\text{false}");
    }

    #[test]
    fn unit_and_func() {
        assert_eq!(lx(LangValue::Unit), "\\mathrm{unit}");
        assert_eq!(lx(LangValue::Func("map".into())), "\\texttt{map}");
    }

    #[test]
    fn escape_basic_specials() {
        assert_eq!(escape_latex("100%"), "100\\%");
        assert_eq!(escape_latex("a & b"), "a \\& b");
        assert_eq!(escape_latex("x_y"), "x\\_y");
        assert_eq!(escape_latex("#hash"), "\\#hash");
        assert_eq!(escape_latex("{braced}"), "\\{braced\\}");
    }

    #[test]
    fn escape_tilde_caret_backslash() {
        assert_eq!(escape_latex("a~b"), "a\\textasciitilde{}b");
        assert_eq!(escape_latex("x^2"), "x\\textasciicircum{}2");
        assert_eq!(escape_latex("a\\b"), "a\\textbackslash{}b");
        assert_eq!(escape_latex(""), "");
        assert_eq!(escape_latex("tanpa special"), "tanpa special");
    }

    #[test]
    fn str_wrapped_in_text() {
        assert_eq!(lx(LangValue::Str("Hai dunia".into())), "\\text{Hai dunia}");
        assert_eq!(
            lx(LangValue::Str("50% off".into())),
            "\\text{50\\% off}"
        );
    }

    #[test]
    fn numeric_list_to_pmatrix() {
        let v = LangValue::List(vec![LangValue::Int(1), LangValue::Int(2), LangValue::Int(3)]);
        assert_eq!(lx(v), "\\begin{pmatrix} 1 & 2 & 3 \\end{pmatrix}");
        let mixed = LangValue::List(vec![
            LangValue::Real(1.5),
            LangValue::Int(2),
        ]);
        assert_eq!(lx(mixed), "\\begin{pmatrix} 1.5 & 2 \\end{pmatrix}");
    }

    #[test]
    fn empty_list() {
        assert_eq!(lx(LangValue::List(vec![])), "\\text{[]}");
    }

    #[test]
    fn non_numeric_list_to_text() {
        let v = LangValue::List(vec![
            LangValue::Str("a".into()),
            LangValue::Bool(true),
        ]);
        assert_eq!(lx(v), "\\text{a, true}");
    }

    #[test]
    fn matrix_2x3_to_pmatrix() {
        let v = LangValue::Matrix(vec![
            vec![LangValue::Int(1), LangValue::Int(2), LangValue::Int(3)],
            vec![LangValue::Int(4), LangValue::Int(5), LangValue::Int(6)],
        ]);
        assert_eq!(
            lx(v),
            "\\begin{pmatrix} 1 & 2 & 3 \\\\ 4 & 5 & 6 \\end{pmatrix}"
        );
    }

    #[test]
    fn empty_matrix() {
        assert_eq!(lx(LangValue::Matrix(vec![])), "\\begin{pmatrix}  \\end{pmatrix}");
    }

    #[test]
    fn summary_and_latex_eval() {
        use crate::Pascal;
        let prog = "begin write(2 + 3); end.";
        let sum = lang_summary(&Pascal, prog).unwrap();
        assert_eq!(sum, "pascal: 5");
        let tex = lang_eval_to_latex(&Pascal, prog).unwrap();
        assert_eq!(tex, "\\text{5}");
    }
}
