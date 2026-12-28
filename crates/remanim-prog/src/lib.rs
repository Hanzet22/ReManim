//! ReManim prog — jalankan program matematika eksternal dan tampilkan
//! hasilnya sebagai mobject scene.
//!
//! Bahasa yang didukung (roadmap Fase 8):
//! - **Haskell** (`runghc`/`ghc -e`) — [`HaskellRunner`]
//! - **J** (`jconsole`) — [`JRunner`]
//! - **K** — *embedded*: interpreter + compiler mini (`kmini`) murni Rust,
//!   tidak butuh binary eksternal — [`KRunner`]
//! - **Lean** (`lean --run`) — [`LeanRunner`]
//! - **Pascal** (`fpc` compile & run) — [`PascalRunner`]
//! - **Perl** (`perl`) — [`PerlRunner`]
//!
//! ```no_run
//! use remanim_prog::{k_eval, ProgValue};
//! let v = k_eval("2+2*3").unwrap(); // kanan-ke-kiri seperti K asli
//! assert_eq!(v, ProgValue::Number(8.0));
//! ```

pub mod display;
pub mod exec;
pub mod haskell;
pub mod j;
pub mod kmini;
pub mod lean;
pub mod pascal;
pub mod perl;
pub mod registry;
pub mod runner;

pub use display::{result_to_vmobject, value_to_vmobject, ProgDisplayError};
pub use exec::{find_binary, probe_version};
pub use haskell::HaskellRunner;
pub use j::JRunner;
pub use kmini::{eval as k_eval, KRunner};
pub use lean::LeanRunner;
pub use pascal::PascalRunner;
pub use perl::PerlRunner;
pub use registry::{all_runners, detect_all, runner_by_lang, LangStatus};
pub use runner::{ProgError, ProgOutput, ProgTool, ProgValue, ProgramRunner};
