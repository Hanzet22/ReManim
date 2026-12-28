//! Fase 8 bindings: probe GPU headless + evaluator K embedded (kmini)
//! + status bahasa program matematika. (Dipecah dari lib.rs — verbatim.)

use napi::bindgen_prelude::Result;
use napi_derive::napi;
use super::napi_err;

/// Nama backend GPU yang terdeteksi — satu entri ringkas per device
/// (`backend.name()`, urutan probe: OpenGL dulu, lalu Vulkan). Kosong
/// bila tidak ada GPU — pipeline render otomatis fallback ke CPU raster
/// (lihat `remanim_gpu::dispatch::resolve(BackendChoice::Auto)`).
#[napi]
pub fn gpu_backend_names() -> Vec<String> {
    remanim_gpu::probe_all()
        .into_iter()
        .map(|device| device.backend.name().to_string())
        .collect()
}

/// Jumlah device GPU terdeteksi (0 = tanpa GPU; pipeline tetap jalan
/// lewat fallback CPU raster).
#[napi]
pub fn gpu_probe_count() -> u32 {
    remanim_gpu::probe_all().len() as u32
}

/// Evaluasi ekspresi K dengan evaluator embedded "kmini" (lexer → parser →
/// compiler bytecode → VM stack, murni Rust, evaluasi kanan-ke-kiri ala K
/// asli) dan kembalikan hasilnya sebagai teks ala REPL. Tidak butuh binary
/// eksternal. Error → `napi::Error` (Status::GenericFailure).
#[napi]
pub fn k_eval_str(code: String) -> Result<String> {
    match remanim_prog::k_eval(&code) {
        Ok(value) => Ok(value.to_display()),
        Err(e) => Err(napi_err(format!("K eval: {e}"))),
    }
}

/// Status semua bahasa program matematika, format `"lang:available"`
/// (mis. `"k:true"`, `"perl:true"`, `"haskell:false"`). K embedded
/// ("kmini") selalu `true`; bahasa lain tergantung binary di PATH
/// (ghc/runghc, jconsole, lean, fpc, perl).
#[napi]
pub fn prog_langs() -> Vec<String> {
    remanim_prog::detect_all()
        .into_iter()
        .map(|status| format!("{}:{}", status.lang, status.available()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn k_eval_is_right_to_left() {
        // 2 + (2*3) dievaluasi kanan-ke-kiri ala K asli; contoh murni:
        // 8-4-2 = 8-(4-2) = 6, bukan 2.
        assert_eq!(k_eval_str("2+2*3".into()).unwrap(), "8");
        assert_eq!(k_eval_str("8-4-2".into()).unwrap(), "6");
    }

    #[test]
    fn k_eval_error_maps_to_napi_error() {
        let err = k_eval_str("2+".into()).unwrap_err();
        assert_eq!(err.status, napi::Status::GenericFailure);
        assert!(err.reason.contains("K eval"));
    }

    #[test]
    fn prog_langs_lists_six_languages_with_k_available() {
        let langs = prog_langs();
        assert_eq!(langs.len(), 6);
        assert!(langs.contains(&"k:true".to_string()), "kmini embedded");
        assert!(langs.iter().all(|s| s.ends_with(":true") || s.ends_with(":false")));
    }

    #[test]
    fn gpu_probe_never_panics() {
        // Di mesin tanpa GPU hasilnya kosong / 0 — tetap tidak boleh panic.
        let names = gpu_backend_names();
        assert!(names.iter().all(|n| n == "OpenGL" || n == "Vulkan"));
        let count = gpu_probe_count();
        assert_eq!(count as usize, names.len());
    }
}
