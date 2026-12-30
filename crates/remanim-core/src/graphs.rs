//! Kurva parametrik & util numerik — padanan
//! `manim.mobject.graphing.functions.ParametricFunction` plus helper
//! integrasi/diferensiasi/pencarian akar (f64, deterministik).

use crate::bezier::CubicBezier;
use crate::mobject::VMobject;
use crate::point::Point3D;

// ---------------------------------------------------------------------------
// Catmull-Rom -> Bezier
// ---------------------------------------------------------------------------

/// Konversi deretan titik sampel menjadi kurva bezier cubic halus via
/// interpolasi Catmull-Rom uniform (tangent = (p[i+1] - p[i-1]) / 2,
/// handle = +- tangent/6). Kurva hasil MELEWATI semua titik sampel;
/// ujung dirapatkan dengan duplikasi titik pertama/terakhir (standar CR).
/// Input < 2 titik -> kosong.
pub fn catmull_rom_to_bezier(points: &[Point3D]) -> Vec<CubicBezier> {
    let n = points.len();
    if n < 2 {
        return Vec::new();
    }
    let mut curves = Vec::with_capacity(n - 1);
    for i in 0..n - 1 {
        let p1 = points[i];
        let p2 = points[i + 1];
        let p0 = if i == 0 { points[0] } else { points[i - 1] };
        let p3 = if i + 2 < n { points[i + 2] } else { points[n - 1] };
        let h1 = p1 + (p2 - p0) / 6.0;
        let h2 = p2 - (p3 - p1) / 6.0;
        curves.push(CubicBezier { p0: p1, p1: h1, p2: h2, p3: p2 });
    }
    curves
}

// ---------------------------------------------------------------------------
// ParametricFunction / plot
// ---------------------------------------------------------------------------

/// Padanan `ParametricFunction(f, t_range, samples?)`: sampel `f(t)`
/// seragam pada `t_range = (t_min, t_max)` sebanyak `samples` titik,
/// lalu dihaluskan Catmull-Rom menjadi VMobject (kurva melewati semua
/// sampel; jumlah kurva = samples - 1).
pub fn parametric_function(
    f: impl Fn(f32) -> Point3D,
    t_range: (f32, f32),
    samples: usize,
) -> VMobject {
    let n = samples.max(2);
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let t = t_range.0 + (t_range.1 - t_range.0) * (i as f32 / (n - 1) as f32);
        pts.push(f(t));
    }
    let mut v = VMobject::new();
    v.set_from_curves(catmull_rom_to_bezier(&pts));
    v
}

/// Padanan `Axes.plot(f, x_range)`: plot `y = f(x)` pada `x_range`
/// dengan `samples` titik (tanpa scaling axes — koordinat dunia; untuk
/// versi ter-mapping lihat [`crate::axes::Axes::plot`]).
pub fn plot_function(f: impl Fn(f32) -> f32, x_range: (f32, f32), samples: usize) -> VMobject {
    parametric_function(
        |x| Point3D::new(x, f(x), 0.0),
        x_range,
        samples,
    )
}

// ---------------------------------------------------------------------------
// Util numerik (f64)
// ---------------------------------------------------------------------------

/// Integral tentu `f` dari `a` sampai `b` dengan metode Simpson komposit
/// (`n` = jumlah interval; otomatis dibulatkan ke atas jadi genap).
/// Akurat O(h^4) — cukup untuk toleransi 1e-6 pada fungsi mulus.
pub fn simpson_integral(f: impl Fn(f64) -> f64, a: f64, b: f64, n: usize) -> f64 {
    let n = n.max(1);
    let n = if n % 2 == 0 { n } else { n + 1 };
    if (b - a).abs() < 1e-15 {
        return 0.0;
    }
    let h = (b - a) / n as f64;
    let mut sum = f(a) + f(b);
    for i in 1..n {
        let x = a + i as f64 * h;
        let w = if i % 2 == 1 { 4.0 } else { 2.0 };
        sum += w * f(x);
    }
    sum * h / 3.0
}

/// Turunan numerik pusat: `(f(x+h) - f(x-h)) / (2h)` — akurasi O(h^2).
pub fn central_difference(f: impl Fn(f64) -> f64, x: f64, h: f64) -> f64 {
    (f(x + h) - f(x - h)) / (2.0 * h)
}

/// Pencarian akar bisection pada `[a, b]` (butuh tanda f(a) dan f(b)
/// berlawanan; selain itu `None`). Iterasi sampai lebar interval < `tol`
/// atau `max_iter` habis. Hasil: titik tengah terakhir.
pub fn root_find_bisection(
    f: impl Fn(f64) -> f64,
    a: f64,
    b: f64,
    tol: f64,
    max_iter: usize,
) -> Option<f64> {
    let (mut lo, mut hi) = (a, b);
    let f_lo = f(lo);
    let f_hi = f(hi);
    if f_lo == 0.0 {
        return Some(lo);
    }
    if f_hi == 0.0 {
        return Some(hi);
    }
    if f_lo * f_hi > 0.0 {
        return None;
    }
    let mut mid = lo;
    for _ in 0..max_iter {
        mid = (lo + hi) / 2.0;
        let f_mid = f(mid);
        if f_mid == 0.0 || (hi - lo) / 2.0 < tol {
            return Some(mid);
        }
        if f_lo * f_mid < 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Some(mid)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() < tol
    }

    // --- Catmull-Rom -------------------------------------------------------

    #[test]
    fn catmull_rom_passes_through_samples() {
        let pts: Vec<Point3D> = (0..=10)
            .map(|i| {
                let t = i as f32 / 10.0;
                Point3D::new(t, (t * std::f32::consts::PI).sin(), 0.0)
            })
            .collect();
        let curves = catmull_rom_to_bezier(&pts);
        assert_eq!(curves.len(), 10);
        for (i, c) in curves.iter().enumerate() {
            assert!(approx(c.p0.x as f64, pts[i].x as f64, 1e-6));
            assert!(approx(c.p3.x as f64, pts[i + 1].x as f64, 1e-6));
        }
    }

    #[test]
    fn catmull_rom_reproduces_straight_lines() {
        // titik segaris: seluruh kurva harus segaris (parametrisasi CR
        // uniform-index boleh tak-seragam, tapi geometrynya garis lurus)
        let pts = vec![
            Point3D::new(0.0, 0.0, 0.0),
            Point3D::new(1.0, 2.0, 0.0),
            Point3D::new(2.0, 4.0, 0.0),
            Point3D::new(3.0, 6.0, 0.0),
        ];
        let curves = catmull_rom_to_bezier(&pts);
        for c in &curves {
            for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let p = c.point_at(t);
                // di garis y = 2x: cross((p - p0), arah) ~ 0
                let d = p - curves[0].p0;
                let cross = d.x * 2.0 - d.y;
                assert!(cross.abs() < 1e-4, "deviasi={cross}");
            }
        }
    }

    #[test]
    fn catmull_rom_edge_cases() {
        assert!(catmull_rom_to_bezier(&[]).is_empty());
        assert!(catmull_rom_to_bezier(&[Point3D::ONE]).is_empty());
        let two = catmull_rom_to_bezier(&[Point3D::ZERO, Point3D::new(2.0, 0.0, 0.0)]);
        assert_eq!(two.len(), 1);
        // 2 titik = garis lurus (ujung diduplikasi, tangent nol)
        let mid = two[0].point_at(0.5);
        assert!((mid - Point3D::new(1.0, 0.0, 0.0)).length() < 1e-5);
    }

    // --- ParametricFunction ------------------------------------------------

    #[test]
    fn parametric_function_structure_and_endpoints() {
        // garis parametrik: (t, 2t + 1)
        let v = parametric_function(
            |t| Point3D::new(t, 2.0 * t + 1.0, 0.0),
            (0.0, 3.0),
            40,
        );
        assert_eq!(v.num_curves(), 39, "samples - 1");
        let pts = v.points();
        assert!(approx(pts[0].x as f64, 0.0, 1e-6) && approx(pts[0].y as f64, 1.0, 1e-6));
        let last = *pts.last().unwrap();
        assert!(approx(last.x as f64, 3.0, 1e-6) && approx(last.y as f64, 7.0, 1e-6));
        // semua anchor di garis y = 2x + 1
        for i in (0..pts.len()).step_by(4) {
            let p = pts[i];
            assert!((p.y - (2.0 * p.x + 1.0)).abs() < 1e-4);
        }
    }

    #[test]
    fn parametric_circle_accuracy() {
        let (cx, cy, r) = (1.0f32, 2.0f32, 1.5f32);
        let v = parametric_function(
            |t| {
                Point3D::new(
                    cx + r * t.cos(),
                    cy + r * t.sin(),
                    0.0,
                )
            },
            (0.0, std::f32::consts::TAU),
            200,
        );
        // semua anchor dekat lingkaran
        for p in v.points() {
            let d = ((p.x - cx).powi(2) + (p.y - cy).powi(2)).sqrt();
            assert!((d - r).abs() < 5e-3, "dev={}", (d - r).abs());
        }
        // titik tengah kurva juga dekat lingkaran
        let c = &v.curves()[50];
        let mid = c.point_at(0.5);
        let d = ((mid.x - cx).powi(2) + (mid.y - cy).powi(2)).sqrt();
        assert!((d - r).abs() < 1e-3, "mid dev={}", (d - r).abs());
    }

    #[test]
    fn plot_function_quadratic() {
        // f(x) = x^2, 3 sampel di (0, 2): (0,0), (1,1), (2,4)
        let v = plot_function(|x| x * x, (0.0, 2.0), 3);
        assert_eq!(v.num_curves(), 2);
        let pts = v.points();
        // anchor ke-2 (p3 kurva 1) = (1, 1)
        assert!(approx(pts[3].x as f64, 1.0, 1e-6));
        assert!(approx(pts[3].y as f64, 1.0, 1e-6));
        // samples minimum 2
        let one = plot_function(|x| x, (0.0, 1.0), 1);
        assert_eq!(one.num_curves(), 1);
    }

    // --- simpson -----------------------------------------------------------

    #[test]
    fn simpson_sin_zero_to_pi() {
        let result = simpson_integral(|x| x.sin(), 0.0, std::f64::consts::PI, 1000);
        assert!(approx(result, 2.0, 1e-6), "got={result}");
    }

    #[test]
    fn simpson_x2_exact_for_cubic() {
        // Simpson eksak untuk polinomial <= derajat 3
        let result = simpson_integral(|x| x * x, 0.0, 2.0, 100);
        assert!(approx(result, 8.0 / 3.0, 1e-9), "got={result}");
    }

    #[test]
    fn simpson_odd_n_normalized_and_degenerate() {
        let even = simpson_integral(|x| x.sin(), 0.0, std::f64::consts::PI, 500);
        let odd = simpson_integral(|x| x.sin(), 0.0, std::f64::consts::PI, 501);
        assert!(approx(odd, even, 1e-5), "n ganjil dinaikkan ke genap");
        // a == b -> 0
        assert!(approx(simpson_integral(|x| x, 1.0, 1.0, 10), 0.0, 1e-15));
        // arah terbalik: integral negatif
        let neg = simpson_integral(|_x| 1.0, 0.0, -2.0, 10);
        assert!(approx(neg, -2.0, 1e-9));
    }

    // --- central difference ------------------------------------------------

    #[test]
    fn central_difference_quadratic_and_sin() {
        // f = x^2 di 1.5 -> 3.0
        let d = central_difference(|x| x * x, 1.5, 1e-4);
        assert!(approx(d, 3.0, 1e-6), "got={d}");
        // f = sin di pi/4 -> sqrt(2)/2
        let ds = central_difference(
            |x| x.sin(),
            std::f64::consts::FRAC_PI_4,
            1e-4,
        );
        assert!(approx(ds, std::f64::consts::FRAC_1_SQRT_2, 1e-6), "got={ds}");
    }

    // --- bisection ---------------------------------------------------------

    #[test]
    fn bisection_finds_sqrt2() {
        let root = root_find_bisection(|x| x * x - 2.0, 0.0, 2.0, 1e-10, 200).unwrap();
        assert!(
            approx(root, std::f64::consts::SQRT_2, 1e-9),
            "root={root}"
        );
    }

    #[test]
    fn bisection_no_sign_change_and_exact_root() {
        // x^2 + 1 tidak pernah negatif di [-1, 1]
        assert!(root_find_bisection(|x| x * x + 1.0, -1.0, 1.0, 1e-9, 100).is_none());
        // akar tepat di ujung interval
        let r = root_find_bisection(|x| x - 0.5, 0.5, 2.0, 1e-9, 10).unwrap();
        assert!(approx(r, 0.5, 1e-12));
    }
}
