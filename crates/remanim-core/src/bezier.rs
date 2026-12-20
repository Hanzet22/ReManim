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
    ///
    /// Defensif: a & b di-clamp ke [0, 1], urutan otomatis dibalik
    /// kalau a > b, dan a >= 1.0 tidak menimbulkan pembagian nol.
    pub fn partial(&self, a: f32, b: f32) -> CubicBezier {
        let mut a = a.clamp(0.0, 1.0);
        let mut b = b.clamp(0.0, 1.0);
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        if a <= 0.0 && b >= 1.0 {
            return *self;
        }
        // Split di a, ambil bagian KANAN; lalu split bagian kanan itu
        // di (b-a)/(1-a), ambil bagian KIRI.
        let (_, _, right) = self.split_at(a);
        let b_rel = if a < 1.0 { (b - a) / (1.0 - a) } else { 1.0 };
        let (seg, _, _) = right.split_at(b_rel);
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
            CubicBezier { p0: mid, p1: p123, p2: p23, p3: self.p3 },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::point::Point3D;

    fn straight(a: Point3D, b: Point3D) -> CubicBezier {
        CubicBezier {
            p0: a,
            p1: a.lerp(b, 1.0 / 3.0),
            p2: a.lerp(b, 2.0 / 3.0),
            p3: b,
        }
    }

    fn approx(a: Point3D, b: Point3D) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn point_at_endpoints() {
        let c = straight(Point3D::ZERO, Point3D::new(2.0, 4.0, 0.0));
        assert!(approx(c.point_at(0.0), Point3D::ZERO));
        assert!(approx(c.point_at(1.0), Point3D::new(2.0, 4.0, 0.0)));
    }

    #[test]
    fn partial_covers_full_when_0_1() {
        let c = straight(Point3D::ZERO, Point3D::new(2.0, 4.0, 0.0));
        let p = c.partial(0.0, 1.0);
        assert!(approx(p.p0, c.p0) && approx(p.p3, c.p3));
    }

    #[test]
    fn partial_defensive_edges() {
        let c = straight(Point3D::ZERO, Point3D::new(2.0, 4.0, 0.0));
        // a >= 1.0: tidak boleh NaN / panic (pembagian 1-a = 0)
        let p = c.partial(1.0, 1.0);
        assert!(p.p0.x.is_finite() && p.p3.x.is_finite());
        assert!(approx(p.p0, c.p3) && approx(p.p3, c.p3));
        // clamp: a=1.2, b=2.0 -> setara partial(1,1)
        let p2 = c.partial(1.2, 2.0);
        assert!(approx(p2.p0, c.p3));
        // a > b -> otomatis dibalik: partial(0.8, 0.2) == partial(0.2, 0.8)
        let rev = c.partial(0.8, 0.2);
        let ord = c.partial(0.2, 0.8);
        assert!(approx(rev.p0, ord.p0) && approx(rev.p3, ord.p3));
        // nilai di luar [0,1] di-clamp
        let cl = c.partial(-0.5, 1.5);
        assert!(approx(cl.p0, c.p0) && approx(cl.p3, c.p3));
        // ujung partial benar: partial(0.25, 0.75) mulai di titik t=0.25
        let seg = c.partial(0.25, 0.75);
        assert!(approx(seg.p0, c.point_at(0.25)));
        assert!(approx(seg.p3, c.point_at(0.75)));
    }

    #[test]
    fn split_continuity() {
        // split pada t: ujung kiri == ujung kanan == titik di t
        let c = straight(Point3D::ZERO, Point3D::new(3.0, 0.0, 0.0));
        let (l, _, r) = c.split_at(0.5);
        assert!(approx(l.p3, r.p0));
        assert!(approx(l.p3, c.point_at(0.5)));
    }

    #[test]
    fn pointwise_lerp_endpoints() {
        let a = [Point3D::ZERO, Point3D::new(2.0, 0.0, 0.0)];
        let b = [Point3D::new(4.0, 4.0, 0.0), Point3D::new(2.0, 4.0, 0.0)];
        let at0 = pointwise(&a, &b, 0.0);
        let at1 = pointwise(&a, &b, 1.0);
        assert!(approx(at0[0], Point3D::ZERO) && approx(at0[1], Point3D::new(2.0, 0.0, 0.0)));
        assert!(approx(at1[0], Point3D::new(4.0, 4.0, 0.0)));
        // alpha > 1 TIDAK di-clamp: ekstrapolasi linier (padanan Manim,
        // dipakai rate function yang overshoot seperti running_start)
        let over = pointwise(&a, &b, 2.0);
        assert!(approx(over[0], Point3D::new(8.0, 8.0, 0.0)));
        // panjang beda -> ikut yang terpendek
        let short = pointwise(&a, &[Point3D::ONE], 0.5);
        assert_eq!(short.len(), 1);
    }

    #[test]
    fn subdivide_chain_equals_original() {
        let c = straight(Point3D::new(0.0, 0.0, 0.0), Point3D::new(1.0, 2.0, 0.0));
        let segs = subdivide(&c, 4);
        assert_eq!(segs.len(), 4);
        // sambungan antar segmen kontinu
        for w in segs.windows(2) {
            assert!(approx(w[0].p3, w[1].p0));
        }
        assert!(approx(segs[0].p0, c.p0));
        assert!(approx(segs[3].p3, c.p3));
    }
}

/// Interpolasi pointwise dua deretan titik (padanan
/// `interpolate(v1, v2, alpha)` Manim): hasil[i] = a[i] + (b[i]-a[i])*alpha.
/// Alpha TIDAK di-clamp — rate function boleh overshoot (>1) di luar
/// fungsi ini (padanan Manim, mis. `running_start`).
/// Panjang hasil mengikuti yang terpendek (aman untuk buffer tak rata).
pub fn pointwise(a: &[Point3D], b: &[Point3D], alpha: f32) -> Vec<Point3D> {
    let n = a.len().min(b.len());
    (0..n).map(|i| a[i].lerp(b[i], alpha)).collect()
}

/// Konversi deretan titik flat (grup 4) menjadi daftar kurva.
pub fn points_to_curves(points: &[Point3D]) -> Vec<CubicBezier> {
    points
        .as_chunks::<{ CubicBezier::POINTS_PER_CURVE }>()
        .0
        .iter()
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
