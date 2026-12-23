//! Custom font API — padanan parameter `font=` ManimCE (`Text`, `MathTex`,
//! `Tex`) plus font fallback chain ala `MathTex`.
//!
//! Komponen:
//! - [`FontSpec`] — deskripsi font: family (nama atau path), weight
//!   (normal/bold), slant (normal/italic/oblique).
//! - [`resolve_font_path`] — cari file TTF/OTF di sistem berdasarkan
//!   spec (path eksplisit langsung dipakai; nama family dicari di
//!   `/usr/share/fonts`, `$REMANIM_FONT_DIRS`, `~/.fonts`, dll).
//! - [`FontManager`] — cache font (Arc<dyn GlyphFont>) per spec.
//! - [`FontStack`] — fallback chain: font utama -> font default sistem
//!   -> builtin geometris -> tofu (padanan `MathFont`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::error::MathError;
use crate::glyphfont::{GlyphFont, MathFont};

/// Berat font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Weight {
    #[default]
    Normal,
    Bold,
}

/// Kemiringan font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Slant {
    #[default]
    Normal,
    Italic,
    Oblique,
}

/// Spesifikasi font — padanan parameter `font`, `weight`, `slant` di
/// `Text(...)` ManimCE.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FontSpec {
    /// Nama family ("DejaVu Sans") atau path file ("fonts/ReManim.ttf").
    pub family: String,
    pub weight: Weight,
    pub slant: Slant,
}

impl FontSpec {
    pub fn new(family: impl Into<String>) -> Self {
        Self {
            family: family.into(),
            ..Default::default()
        }
    }

    pub fn bold(mut self) -> Self {
        self.weight = Weight::Bold;
        self
    }

    pub fn italic(mut self) -> Self {
        self.slant = Slant::Italic;
        self
    }

    pub fn oblique(mut self) -> Self {
        self.slant = Slant::Oblique;
        self
    }

    fn is_path(&self) -> bool {
        self.family.contains('/')
            || self.family.contains('\\')
            || self.family.to_ascii_lowercase().ends_with(".ttf")
            || self.family.to_ascii_lowercase().ends_with(".otf")
            || self.family.to_ascii_lowercase().ends_with(".ttc")
    }
}

/// Direktori pencarian font (env override + path standar per OS).
fn search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(env) = std::env::var("REMANIM_FONT_DIRS") {
        for d in env.split(':') {
            if !d.is_empty() {
                dirs.push(PathBuf::from(d));
            }
        }
    }
    dirs.push(PathBuf::from("/usr/share/fonts"));
    dirs.push(PathBuf::from("/usr/local/share/fonts"));
    if let Ok(home) = std::env::var("HOME") {
        let home = PathBuf::from(home);
        dirs.push(home.join(".fonts"));
        dirs.push(home.join("Library/Fonts"));
    }
    dirs.push(PathBuf::from("C:\\Windows\\Fonts"));
    dirs
}

/// Kumpulkan kandidat file font (bounded walk, ekstensi ttf/otf/ttc).
fn collect_font_files(dir: &std::path::Path, depth: usize, out: &mut Vec<PathBuf>) {
    const MAX_DEPTH: usize = 6;
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_dir() {
            collect_font_files(&path, depth + 1, out);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            let ext = ext.to_ascii_lowercase();
            if matches!(ext.as_str(), "ttf" | "otf" | "ttc") {
                out.push(path);
            }
        }
    }
}

/// Skor kecocokan nama file terhadap spec (makin tinggi makin cocok).
/// `None` = family tidak cocok sama sekali.
fn score_file(path: &std::path::Path, spec: &FontSpec) -> Option<f32> {
    let stem = path.file_stem()?.to_str()?.to_ascii_lowercase();
    let family = spec.family.to_ascii_lowercase();
    // family bisa multi-kata ("dejavu sans"); wajib semuanya ada di stem
    let words: Vec<&str> = family.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    for w in &words {
        if !stem.contains(w) {
            return None;
        }
    }
    let mut score = 1.0;
    // weight
    match spec.weight {
        Weight::Bold => {
            if stem.contains("bold") {
                score += 2.0;
            }
            if stem.contains("light") || stem.contains("thin") {
                score -= 1.5;
            }
        }
        Weight::Normal => {
            if stem.contains("bold") && !stem.contains("semibold") {
                score -= 1.0;
            }
        }
    }
    // slant
    match spec.slant {
        Slant::Italic => {
            if stem.contains("italic") {
                score += 2.0;
            } else if stem.contains("oblique") {
                score += 1.0;
            }
        }
        Slant::Oblique => {
            if stem.contains("oblique") {
                score += 2.0;
            } else if stem.contains("italic") {
                score += 1.0;
            }
        }
        Slant::Normal => {
            if stem.contains("italic") || stem.contains("oblique") {
                score -= 2.0;
            }
        }
    }
    Some(score)
}

/// Resolve spec menjadi path file font.
///
/// - Family berbentuk path (`fonts/ReManim.ttf`) -> divalidasi ada.
/// - Nama family -> dicari di direktori sistem; kandidat terbaik
///   (skor tertinggi, tie: path terpendek) dimenangkan.
pub fn resolve_font_path(spec: &FontSpec) -> Result<PathBuf, MathError> {
    if spec.family.is_empty() {
        return Err(MathError::FontLoad("FontSpec.family kosong".into()));
    }
    if spec.is_path() {
        let p = PathBuf::from(&spec.family);
        if p.exists() {
            return Ok(p);
        }
        return Err(MathError::FontLoad(format!(
            "font file tidak ditemukan: {}",
            spec.family
        )));
    }
    let mut candidates = Vec::new();
    for dir in search_dirs() {
        collect_font_files(&dir, 0, &mut candidates);
    }
    let mut best: Option<(f32, PathBuf)> = None;
    for path in &candidates {
        if let Some(score) = score_file(path, spec) {
            let better = match &best {
                Some((s, bp)) => {
                    score > *s || (score == *s && path.as_os_str().len() < bp.as_os_str().len())
                }
                None => true,
            };
            if better {
                best = Some((score, path.clone()));
            }
        }
    }
    match best {
        Some((_, p)) => Ok(p),
        None => Err(MathError::FontLoad(format!(
            "family '{}' tidak ditemukan di sistem (weight={:?}, slant={:?})",
            spec.family, spec.weight, spec.slant
        ))),
    }
}

/// Cache + loader font per [`FontSpec`].
pub struct FontManager {
    cache: Mutex<HashMap<String, Arc<dyn GlyphFont>>>,
}

impl std::fmt::Debug for FontManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FontManager")
            .field("cached", &self.cached_count())
            .finish()
    }
}

impl Default for FontManager {
    fn default() -> Self {
        Self {
            cache: Mutex::new(HashMap::new()),
        }
    }
}

impl FontManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ambil font sesuai spec (cached). `family` path langsung dimuat;
    /// nama family di-resolve lalu dimuat.
    pub fn get(&self, spec: &FontSpec) -> Result<Arc<dyn GlyphFont>, MathError> {
        let key = format!("{:?}|{:?}|{:?}", spec.family, spec.weight, spec.slant);
        if let Ok(cache) = self.cache.lock() {
            if let Some(f) = cache.get(&key) {
                return Ok(Arc::clone(f));
            }
        }
        let path = resolve_font_path(spec)?;
        let font: Arc<dyn GlyphFont> = Arc::new(MathFont::from_file(&path)?);
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(key, Arc::clone(&font));
        }
        Ok(font)
    }

    /// Jumlah font ter-cache (untuk tests/diagnostik).
    pub fn cached_count(&self) -> usize {
        self.cache.lock().map(|c| c.len()).unwrap_or(0)
    }
}

/// Fallback chain font: font utama -> font default sistem -> builtin
/// (padanan `MathFont` + parameter `fallback` ManimCE).
pub struct FontStack {
    primary: Option<Arc<dyn GlyphFont>>,
    inner: MathFont,
}

impl FontStack {
    /// Chain dari spec: resolve -> TTF utama; gagal -> default sistem.
    pub fn from_spec(spec: &FontSpec) -> Self {
        let primary = resolve_font_path(spec)
            .ok()
            .and_then(|p| MathFont::from_file(&p).ok());
        let primary_dyn: Option<Arc<dyn GlyphFont>> =
            primary.map(|f| Arc::new(f) as Arc<dyn GlyphFont>);
        Self {
            primary: primary_dyn,
            inner: MathFont::with_default_font(),
        }
    }

    /// Chain tanpa font eksternal (builtin saja) — deterministik.
    pub fn builtin_only() -> Self {
        Self {
            primary: None,
            inner: MathFont::builtin_only(),
        }
    }

    /// Chain dari font yang sudah dimuat.
    pub fn from_loaded(font: Arc<dyn GlyphFont>) -> Self {
        Self {
            primary: Some(font),
            inner: MathFont::with_default_font(),
        }
    }

    pub fn has_primary(&self) -> bool {
        self.primary.is_some()
    }
}

impl GlyphFont for FontStack {
    fn advance(&self, ch: char) -> f32 {
        if let Some(p) = &self.primary {
            if p.has_glyph(ch) {
                return p.advance(ch);
            }
        }
        self.inner.advance(ch)
    }

    fn ascent(&self) -> f32 {
        self.primary
            .as_ref()
            .map(|p| p.ascent())
            .unwrap_or_else(|| self.inner.ascent())
    }

    fn descent(&self) -> f32 {
        self.primary
            .as_ref()
            .map(|p| p.descent())
            .unwrap_or_else(|| self.inner.descent())
    }

    fn has_glyph(&self, ch: char) -> bool {
        self.primary
            .as_ref()
            .map(|p| p.has_glyph(ch))
            .unwrap_or_else(|| self.inner.has_glyph(ch))
    }

    fn curves(&self, ch: char) -> Vec<remanim_core::bezier::CubicBezier> {
        if let Some(p) = &self.primary {
            if p.has_glyph(ch) {
                return p.curves(ch);
            }
        }
        self.inner.curves(ch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_spec_resolves_directly() {
        // pakai font sistem yang pasti ada di CI ubuntu + sandbox ini
        let p = std::path::Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf");
        if !p.exists() {
            eprintln!("skip: font dejavu tidak ada di sistem ini");
            return;
        }
        let spec = FontSpec::new(p.to_str().unwrap());
        let resolved = resolve_font_path(&spec).expect("path harus resolve");
        assert_eq!(resolved, p);
    }

    #[test]
    fn family_name_resolves_dejavu() {
        let spec = FontSpec::new("DejaVu Sans");
        match resolve_font_path(&spec) {
            Ok(p) => {
                let s = p.to_string_lossy().to_ascii_lowercase();
                assert!(s.contains("dejavu"), "resolved = {p:?}");
            }
            Err(e) => eprintln!("skip: {e}"),
        }
    }

    #[test]
    fn bold_variant_preferred() {
        let spec = FontSpec::new("DejaVu Sans").bold();
        match resolve_font_path(&spec) {
            Ok(p) => {
                let s = p.to_string_lossy().to_ascii_lowercase();
                assert!(s.contains("bold"), "bold variant harus dipilih: {p:?}");
            }
            Err(e) => eprintln!("skip: {e}"),
        }
    }

    #[test]
    fn italic_variant_preferred() {
        let spec = FontSpec::new("DejaVu Sans").italic();
        match resolve_font_path(&spec) {
            Ok(p) => {
                let s = p.to_string_lossy().to_ascii_lowercase();
                assert!(
                    s.contains("italic") || s.contains("oblique"),
                    "italic variant harus dipilih: {p:?}"
                );
            }
            Err(e) => eprintln!("skip: {e}"),
        }
    }

    #[test]
    fn missing_family_errors() {
        let spec = FontSpec::new("NoSuchFontFamilyXYZ123");
        assert!(resolve_font_path(&spec).is_err());
    }

    #[test]
    fn empty_family_errors() {
        assert!(resolve_font_path(&FontSpec::new("")).is_err());
    }

    #[test]
    fn manager_caches() {
        let mgr = FontManager::new();
        if resolve_font_path(&FontSpec::new("DejaVu Sans")).is_err() {
            eprintln!("skip: tidak ada font sistem");
            return;
        }
        let spec = FontSpec::new("DejaVu Sans");
        let f1 = mgr.get(&spec).expect("load pertama");
        let f2 = mgr.get(&spec).expect("load kedua (cached)");
        assert_eq!(mgr.cached_count(), 1);
        assert!(Arc::ptr_eq(&f1, &f2), "harus instance yang sama");
    }

    #[test]
    fn font_stack_fallback_chain() {
        // primary ada: glyph dari primary
        let stack_builtin = FontStack::builtin_only();
        assert!(!stack_builtin.has_primary());
        assert!(stack_builtin.has_glyph('7'));
        if resolve_font_path(&FontSpec::new("DejaVu Sans")).is_ok() {
            let stack = FontStack::from_spec(&FontSpec::new("DejaVu Sans"));
            assert!(stack.has_primary(), "dejavu harus ketemu");
            assert!(stack.has_glyph('x'));
            let curves = stack.curves('x');
            assert!(!curves.is_empty());
        }
    }
}
