//! Utilitas bezier cubic. Padanan `manim.utils.bezier`.
//!
//! Manim menyimpan kurva sebagai 4 titik: anchor, handle1, handle2, anchor.

use crate::point::Point3D;

/// Kurva bezier cubic tunggal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezier {
    pub p0: Point3D,
    pub p1: Point3D,
    pub p2: Point3D,
    pub p3: Point3D,
}

impl CubicBezier {
    pub const POINTS_PER_CURVE: usize = 4;

    /// Evaluasi kurva pada parameter t (padanan `bezier(...)` Manim).
    pub fn point_at(&self, t: f32) -> Point3D {
        let u = 1.0 - t;
        let a = u * u * u;
        let b = 3.0 * u * u * t;
        let c = 3.0 * u * t * t;
        let d = t * t * t;
        a * self.p0 + b * self.p1 + c * self.p2 + d * self.p3
    }

    /// Turunan kurva pada t (padanan `partial_bezier_points`).
    pub fn tangent_at(&self, t: f32) -> Point3D {
        let u = 1.0 - t;
        3.0 * u * u * (self.p1 - self.p0)
            + 6.0 * u * t * (self.p2 - self.p1)
            + 3.0 * t * t * (self.p3 - self.p2)
    }

    /// Ambil sub-kurva pada rentang [a, b] (padanan
    /// `partial_bezier_points(points, a, b)`).
    pub fn partial(&self, a: f32, b: f32) -> CubicBezier {
        // De Casteljau split dua kali.
        let (a1, _, _) = self.split_at(a);
        let b_rel = if a < 1.0 { (b - a) / (1.0 - a) } else { 1.0 };
        let (seg, _, _) = a1.split_at(b_rel);
        seg
    }

    /// Split kurva pada t, mengembalikan (kiri, kurva_asli, kanan).
    pub fn split_at(&self, t: f32) -> (CubicBezier, CubicBezier, CubicBezier) {
        let p01 = self.p0.lerp(self.p1, t);
        let p12 = self.p1.lerp(self.p2, t);
        let p23 = self.p2.lerp(self.p3, t);
        let p012 = p01.lerp(p12, t);
        let p123 = p12.lerp(p23, t);
        let mid = p012.lerp(p123, t);
        (
            CubicBezier { p0: self.p0, p1: p01, p2: p012, p3: mid },
            *self,
            CubicBezier { p0: mid, p1: p123, p2: p123, p3: self.p3 },
        )
    }
}

/// Konversi deretan titik flat (grup 4) menjadi daftar kurva.
pub fn points_to_curves(points: &[Point3D]) -> Vec<CubicBezier> {
    points
        .chunks_exact(CubicBezier::POINTS_PER_CURVE)
        .map(|c| CubicBezier { p0: c[0], p1: c[1], p2: c[2], p3: c[3] })
        .collect()
}

/// Subdivide kurva menjadi `n` segmen (padanan `subdivide_bezier`).
pub fn subdivide(curve: &CubicBezier, n: usize) -> Vec<CubicBezier> {
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32;
            let b = (i + 1) as f32 / n as f32;
            curve.partial(a, b)
        })
        .collect()
}
