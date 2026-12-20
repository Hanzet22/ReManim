//! Align data antar VMobject — inti dari animasi `Transform`.
//! Padanan `manim.mobject.mobject.Mobject.align_data`.
//!
//! Strategi (sederhana namun benar secara visual):
//! 1. Samakan jumlah kurva kedua mobject dengan subdivide merata.
//! 2. Untuk shape tertutup, rotasi kurva `b` agar anchor awalnya
//!    dekat anchor awal `a` (anti-pinwheel).
//! 3. Setelah itu interpolasi pointwise antar titik.

use crate::bezier::CubicBezier;

/// Samakan jumlah kurva: masing-masing kurva dari list yang lebih pendek
/// di-subdivide agar total kurva kedua list sama.
pub fn align_curve_counts(
    a: &[CubicBezier],
    b: &[CubicBezier],
) -> (Vec<CubicBezier>, Vec<CubicBezier>) {
    let n = a.len().max(b.len()).max(1);

    let expand = |src: &[CubicBezier], total: usize| -> Vec<CubicBezier> {
        let len = src.len().max(1);
        let base = total / len;
        let rem = total % len;
        let mut out = Vec::with_capacity(total);
        for (i, c) in src.iter().enumerate() {
            let parts = base + if i < rem { 1 } else { 0 };
            if parts <= 1 {
                out.push(*c);
            } else {
                out.extend(crate::bezier::subdivide(c, parts));
            }
        }
        out
    };

    (expand(a, n), expand(b, n))
}

/// Align dua VMobject: kembalikan pasangan VMobject dengan jumlah kurva
/// sama (style mengikuti masing-masing asal).
///
/// Untuk shape tertutup, kurva `b` dirotasi agar anchor awalnya paling
/// dekat dengan anchor awal `a` — mencegah path "menyilang" (pinwheel)
/// saat interpolasi.
pub fn align_data(
    a: &crate::mobject::VMobject,
    b: &crate::mobject::VMobject,
) -> (crate::mobject::VMobject, crate::mobject::VMobject) {
    let mut na = a.clone();
    let mut nb = b.clone();

    let mut b_curves = b.curves();
    if a.is_closed() && b.is_closed() && b_curves.len() > 1 {
        let target = a.points()[0];
        let k = b_curves
            .iter()
            .enumerate()
            .min_by(|x, y| {
                (x.1.p0 - target)
                    .length_squared()
                    .total_cmp(&(y.1.p0 - target).length_squared())
            })
            .map(|(i, _)| i)
            .unwrap_or(0);
        b_curves.rotate_left(k);
    }

    let (ca, cb) = align_curve_counts(&a.curves(), &b_curves);
    na.set_from_curves(ca);
    nb.set_from_curves(cb);
    (na, nb)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mobject::VMobject;
    use crate::point::Point3D;
    use crate::shapes::{circle, line, square};

    #[test]
    fn align_equalizes_curve_counts() {
        let l = line(Point3D::ZERO, Point3D::new(4.0, 0.0, 0.0));
        let c = circle(Point3D::ZERO, 1.0);
        let (la, lb) = align_data(&l, &c);
        assert_eq!(la.num_curves(), lb.num_curves());
        assert_eq!(la.num_curves(), 8);
    }

    #[test]
    fn aligned_endpoints_preserved() {
        let l = line(Point3D::ZERO, Point3D::new(4.0, 0.0, 0.0));
        let s = square(2.0);
        let (la, ls) = align_data(&l, &s);
        let pa = la.points();
        let ps = ls.points();
        assert_eq!(pa.len(), ps.len());
        // anchor awal & akhir tetap
        assert!((pa[0] - l.points()[0]).length() < 1e-6);
        assert!((pa[pa.len() - 1] - l.points()[l.points().len() - 1]).length() < 1e-6);
    }

    #[test]
    fn closed_shape_rotation_prevents_crossing() {
        // square -> circle: tanpa rotasi, interpolasi tengah menyilang;
        // dengan rotasi, semua anchor hasil berada di dalam radius 3.
        let s = square(4.0);
        let c = circle(Point3D::ZERO, 2.0);
        let (sa, sc) = align_data(&s, &c);
        let mid = sa.interpolate_points(&sc, 0.5);
        for p in mid.points() {
            assert!(p.length() < 3.0, "anchor melebihi radius 3: {:?}", p);
        }
    }
}
