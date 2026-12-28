//! Registry runner semua bahasa — sudah final (subagent boleh MEMAKAI).

use crate::haskell::HaskellRunner;
use crate::j::JRunner;
use crate::kmini::KRunner;
use crate::lean::LeanRunner;
use crate::pascal::PascalRunner;
use crate::perl::PerlRunner;
use crate::runner::{ProgTool, ProgramRunner};

/// Status satu bahasa.
#[derive(Debug, Clone)]
pub struct LangStatus {
    pub lang: &'static str,
    pub tool: Option<ProgTool>,
}

impl LangStatus {
    pub fn available(&self) -> bool {
        self.tool.is_some()
    }
}

/// Semua runner (urutan roadmap: Haskell, J, K, Lean, Pascal, Perl).
pub fn all_runners() -> Vec<Box<dyn ProgramRunner>> {
    vec![
        Box::new(HaskellRunner),
        Box::new(JRunner),
        Box::new(KRunner),
        Box::new(LeanRunner),
        Box::new(PascalRunner),
        Box::new(PerlRunner),
    ]
}

/// Deteksi semua bahasa (binary di PATH / embedded).
pub fn detect_all() -> Vec<LangStatus> {
    all_runners()
        .into_iter()
        .map(|r| {
            let lang = r.lang();
            LangStatus { lang, tool: r.detect() }
        })
        .collect()
}

/// Ambil runner berdasarkan kode bahasa (case-insensitive).
pub fn runner_by_lang(lang: &str) -> Option<Box<dyn ProgramRunner>> {
    let lower = lang.to_ascii_lowercase();
    all_runners().into_iter().find(|r| r.lang() == lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_has_six_languages() {
        let runners = all_runners();
        let langs: Vec<&str> = runners.iter().map(|r| r.lang()).collect();
        assert_eq!(langs, vec!["haskell", "j", "k", "lean", "pascal", "perl"]);
    }

    #[test]
    fn k_is_always_available() {
        let status = detect_all().into_iter().find(|s| s.lang == "k").unwrap();
        assert!(status.available(), "kmini embedded harus selalu tersedia");
    }

    #[test]
    fn runner_by_lang_lookup() {
        assert!(runner_by_lang("PERL").is_some());
        assert!(runner_by_lang("rust").is_none());
    }
}
