//! Display hasil program sebagai VMobject scene (teks gaya REPL).
//!
//! Nilai [`ProgValue`] diformat ringkas via `ProgValue::to_display()`
//! lalu dirender dengan [`TextRenderer`] remanim-math (font sistem TTF
//! + fallback builtin geometris — glyph selalu ada, tidak butuh TTF).
//! Hasil render di-shift agar ter-center di origin, siap `scene.add()`
//! atau positioning lanjutan (`next_to`, `move_to`, dst.).

use remanim_core::mobject::{Rgba, VMobject};
use remanim_core::point::Point3D;
use remanim_math::TextRenderer;

use crate::runner::{ProgOutput, ProgValue};

/// Error display.
#[derive(Debug, thiserror::Error)]
pub enum ProgDisplayError {
    #[error("gagal render text: {0}")]
    Render(String),
}

/// Konversi nilai program -> VMobject teks, ter-center di origin.
///
/// Contoh: `ProgValue::Number(42.0)` -> glyph "42" (warna `color`).
pub fn value_to_vmobject(value: &ProgValue, color: Rgba) -> Result<VMobject, ProgDisplayError> {
    render_centered(&value.to_display(), color)
}

/// Konversi output program -> VMobject `= <nilai>` (gaya REPL),
/// ter-center di origin.
pub fn result_to_vmobject(output: &ProgOutput, color: Rgba) -> Result<VMobject, ProgDisplayError> {
    render_centered(&format!("= {}", output.value.to_display()), color)
}

/// Render string dengan TextRenderer default lalu shift supaya
/// center-nya di origin (offset dari `TextRenderer::center_offset`).
fn render_centered(s: &str, color: Rgba) -> Result<VMobject, ProgDisplayError> {
    if s.is_empty() {
        return Err(ProgDisplayError::Render("string kosong".into()));
    }
    let tr = TextRenderer::with_default_font();
    let mut vm = tr.render(s, color);
    let (dx, dy) = tr.center_offset(s);
    vm.shift(Point3D::new(dx, dy, 0.0));
    Ok(vm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_renders_curves() {
        let vm = value_to_vmobject(&ProgValue::Number(42.0), Rgba::WHITE).unwrap();
        assert!(
            vm.family_curve_count() > 0,
            "font builtin selalu ada, glyph tidak boleh kosong"
        );
    }

    #[test]
    fn result_prefix_eq() {
        let out = ProgOutput::guess("42\n".into(), String::new(), 0);
        let vm = result_to_vmobject(&out, Rgba::YELLOW).unwrap();
        assert!(vm.family_curve_count() > 0);
    }

    #[test]
    fn centered_at_origin() {
        let vm = value_to_vmobject(&ProgValue::Number(42.0), Rgba::WHITE).unwrap();
        let c = vm.center();
        assert!(
            c.x.abs() < 0.05 && c.y.abs() < 0.2,
            "harus ter-center di origin, dapat ({}, {})",
            c.x,
            c.y
        );
        assert!(vm.width() > 0.0);
    }

    #[test]
    fn all_value_kinds_render() {
        let values = [
            ProgValue::Bool(true),
            ProgValue::Text("halo".into()),
            ProgValue::List(vec![ProgValue::Number(1.0), ProgValue::Number(2.5)]),
            ProgValue::Matrix(vec![vec![1.0, 2.0], vec![3.0, 4.0]]),
            ProgValue::Unit,
        ];
        for v in &values {
            let vm = value_to_vmobject(v, Rgba::GREEN).unwrap();
            assert!(vm.family_curve_count() > 0, "{v:?} harus merender glyph");
        }
    }
}
