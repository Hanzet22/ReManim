//! Shapes dasar. Padanan `manim.mobject.geometry`.
//!
//! Semua shape mengembalikan [`VMobject`] yang datanya berupa deretan
//! kurva bezier cubic (grup 4 titik: anchor, handle1, handle2, anchor).

use crate::bezier::CubicBezier;
use crate::mobject::{Rgba, VMobject};
use crate::point::Point3D;

/// Buat kurva garis lurus dari `a` ke `b` (handles segaris).
pub fn line(a: Point3D, b: Point3D) -> VMobject {
    let mut v = VMobject::new();
    v.set_from_curves(vec![CubicBezier {
        p0: a,
        p1: a.lerp(b, 1.0 / 3.0),
        p2: a.lerp(b, 2.0 / 3.0),
        p3: b,
    }]);
    v
}

/// Bangun VMobject tertutup dari deretan titik poligon
/// (padanan `Polygon` Manim).
pub fn polygon(points: &[Point3D]) -> VMobject {
    assert!(points.len() >= 3, "polygon butuh minimal 3 titik");
    let mut curves = Vec::with_capacity(points.len());
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        curves.push(CubicBezier {
            p0: a,
            p1: a.lerp(b, 1.0 / 3.0),
            p2: a.lerp(b, 2.0 / 3.0),
            p3: b,
        });
    }
    let mut v = VMobject::new();
    v.set_from_curves(curves);
    v
}

/// Persegi berpusat di origin dengan lebar/tinggi tertentu
/// (padanan `Square(side_length)`).
pub fn square(side_length: f32) -> VMobject {
    let h = side_length / 2.0;
    polygon(&[
        Point3D::new(-h, -h, 0.0),
        Point3D::new(h, -h, 0.0),
        Point3D::new(h, h, 0.0),
        Point3D::new(-h, h, 0.0),
    ])
}

/// Persegi panjang (padanan `Rectangle(width, height)`).
pub fn rectangle(width: f32, height: f32) -> VMobject {
    let w = width / 2.0;
    let h = height / 2.0;
    polygon(&[
        Point3D::new(-w, -h, 0.0),
        Point3D::new(w, -h, 0.0),
        Point3D::new(w, h, 0.0),
        Point3D::new(-w, h, 0.0),
    ])
}

/// Busur bezier cubic dari lingkaran sudut `angle_rad`.
/// Formula handle: L = r * 4/3 * tan(theta/4), arah handle = TANGENT
/// lingkaran (tegak lurus radius), bukan radial.
fn arc_curve(center: Point3D, radius: f32, start: f32, sweep: f32) -> CubicBezier {
    let l = radius * 4.0 / 3.0 * (sweep / 4.0).tan();
    let dir = |a: f32| Point3D::new(a.cos(), a.sin(), 0.0);
    let tang = |a: f32| Point3D::new(-a.sin(), a.cos(), 0.0);
    let p0 = center + dir(start) * radius;
    let p3 = center + dir(start + sweep) * radius;
    let t1 = tang(start) * l;
    let t2 = tang(start + sweep) * l;
    CubicBezier { p0, p1: p0 + t1, p2: p3 - t2, p3 }
}

/// Lingkaran berpusat di `center` dengan `radius`.
/// Mengikuti Manim: diaproksimasi 8 busur bezier (masing-masing 45°).
pub fn circle(center: Point3D, radius: f32) -> VMobject {
    let segs = 8;
    let sweep = std::f32::consts::TAU / segs as f32;
    let mut curves = Vec::with_capacity(segs);
    for i in 0..segs {
        let start = i as f32 * sweep;
        curves.push(arc_curve(center, radius, start, sweep));
    }
    let mut v = VMobject::new();
    v.set_from_curves(curves);
    v
}

/// Busur lingkaran dari sudut `start` sampai `start + sweep`
/// (padanan `Arc(radius, start_angle, angle)`).
pub fn arc(center: Point3D, radius: f32, start: f32, sweep: f32) -> VMobject {
    // Bagi sweep besar menjadi busur <= 90 derajat agar presisi.
    let max_seg = std::f32::consts::FRAC_PI_2;
    let n = ((sweep.abs() / max_seg).ceil() as usize).max(1);
    let seg = sweep / n as f32;
    let mut curves = Vec::with_capacity(n);
    for i in 0..n {
        curves.push(arc_curve(center, radius, start + i as f32 * seg, seg));
    }
    let mut v = VMobject::new();
    v.set_from_curves(curves);
    v
}

/// Titik tengah path VMobject (untuk positioning).
pub fn center_of(v: &VMobject) -> Point3D {
    v.center()
}

/// Style helper: warna stroke.
pub fn with_stroke(mut v: VMobject, color: Rgba, width: f32) -> VMobject {
    v.stroke_color = color;
    v.stroke_width = width;
    v
}

/// Style helper: warna fill.
pub fn with_fill(mut v: VMobject, color: Rgba, opacity: f32) -> VMobject {
    v.fill_color = color;
    v.fill_opacity = opacity;
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn circle_is_closed_and_on_radius() {
        let c = circle(Point3D::ZERO, 1.0);
        let curves = c.curves();
        assert_eq!(curves.len(), 8);
        assert!(c.is_closed());
        for cu in &curves {
            let d0 = approx(cu.p0.length(), 1.0);
            let d3 = approx(cu.p3.length(), 1.0);
            assert!(d0 && d3, "anchor harus tepat di radius");
        }
    }

    #[test]
    fn circle_handles_are_tangential() {
        // handle harus tegak lurus radius: (p1 - p0) . p0 == 0 untuk
        // lingkaran berpusat di origin
        let c = circle(Point3D::ZERO, 2.0);
        for cu in c.curves() {
            let h1 = cu.p1 - cu.p0;
            let h2 = cu.p3 - cu.p2;
            assert!((h1.dot(cu.p0)).abs() < 1e-4, "handle1 tidak tangensial");
            assert!((h2.dot(cu.p3)).abs() < 1e-4, "handle2 tidak tangensial");
        }
    }

    #[test]
    fn line_is_straight() {
        let l = line(Point3D::ZERO, Point3D::new(3.0, 0.0, 0.0));
        let cu = &l.curves()[0];
        // Titik tengah bezier garis lurus = midpoint
        let mid = cu.point_at(0.5);
        assert!(approx(mid.x, 1.5) && approx(mid.y, 0.0));
    }

    #[test]
    fn polygon_closed() {
        let s = square(2.0);
        assert!(s.is_closed());
        assert_eq!(s.num_curves(), 4);
    }

    #[test]
    fn arc_sweep_wraps() {
        let a = arc(Point3D::ZERO, 1.0, 0.0, std::f32::consts::FRAC_PI_2);
        let curves = a.curves();
        assert_eq!(curves.len(), 1);
        let last = curves.last().unwrap().p3;
        // ujung arc 90° sekitar (0,1)
        assert!(approx(last.y, 1.0) && approx(last.x, 0.0));
    }
}
