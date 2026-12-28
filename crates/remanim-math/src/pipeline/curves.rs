//! Helper kurva (map/paren/rect/straight) + trait MathTextRenderer.
//! (Dipecah dari pipeline.rs — verbatim.)

use super::{MathSource, RenderedMath};
use crate::error::MathError;
use remanim_core::bezier::CubicBezier;
use remanim_core::point::Point3D;

pub(super) fn map_curve(c: CubicBezier, glyph_size: f32, dx: f32, dy: f32, shear: f32) -> CubicBezier {
    let s = glyph_size;
    // shear di ruang glyph (baseline y=0): x' = x + shear * y
    let t = |p: Point3D| {
        let x = p.x + shear * p.y;
        Point3D::new(x * s + dx, p.y * s + dy, 0.0)
    };
    CubicBezier {
        p0: t(c.p0),
        p1: t(c.p1),
        p2: t(c.p2),
        p3: t(c.p3),
    }
}

/// Kurung tinggi parameteris sebagai kurva cubic tunggal (stroke).
/// Bulge proporsional dengan tinggi, arah tergantung `left`.
pub(super) fn paren_curve(x: f32, y: f32, h: f32, left: bool) -> CubicBezier {
    let bulge = 0.22 * h;
    let sgn = if left { -1.0 } else { 1.0 };
    CubicBezier {
        p0: Point3D::new(x, y + h, 0.0),
        p1: Point3D::new(x + sgn * bulge, y + h * 0.75, 0.0),
        p2: Point3D::new(x + sgn * bulge, y + h * 0.25, 0.0),
        p3: Point3D::new(x, y, 0.0),
    }
}

/// Kotak tertutup (untuk Rule): 4 kurva garis lurus — pakai pattern
/// penutup EvenOdd fill biar bar pecahan terlihat solid.
pub(super) fn rect_curves(x: f32, y: f32, w: f32, h: f32) -> Vec<CubicBezier> {
    let a = Point3D::new(x, y, 0.0);
    let b = Point3D::new(x + w, y, 0.0);
    let c = Point3D::new(x + w, y + h, 0.0);
    let d = Point3D::new(x, y + h, 0.0);
    vec![
        straight_curve(a, b),
        straight_curve(b, c),
        straight_curve(c, d),
        straight_curve(d, a),
    ]
}

pub(super) fn straight_curve(a: Point3D, b: Point3D) -> CubicBezier {
    CubicBezier {
        p0: a,
        p1: a.lerp(b, 1.0 / 3.0),
        p2: a.lerp(b, 2.0 / 3.0),
        p3: b,
    }
}

/// Trait renderer math text.
pub trait MathTextRenderer {
    fn render(&self, source: &MathSource) -> Result<RenderedMath, MathError>;
}
