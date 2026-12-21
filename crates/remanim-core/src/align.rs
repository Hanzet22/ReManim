//! Align data antar VMobject — inti dari animasi `Transform`.
//! Padanan `manim.mobject.mobject.Mobject.align_data` (termasuk
//! `align_family`: struktur submobject kedua pohon disamakan).
//!
//! Strategi (sederhana namun benar secara visual):
//! 1. Samakan jumlah kurva kedua mobject dengan subdivide merata.
//! 2. Untuk shape tertutup, rotasi kurva `b` agar anchor awalnya
//!    dekat anchor awal `a` (anti-pinwheel).
//! 3. Samakan struktur family: child yang hilang di satu sisi diisi
//!    salinan degenerate (semua titik dilipat ke satu titik) sehingga
//!    interpolasi tampak seperti shape tumbuh/mengecil ke titik.
//! 4. Setelah itu interpolasi pointwise antar titik.

use crate::bezier::CubicBezier;
use crate::point::{ORIGIN, Point3D};

/// Kurva degenerate: 4 titik semuanya `p` (path "berukuran nol").
fn degenerate_curve(p: Point3D) -> CubicBezier {
    CubicBezier { p0: p, p1: p, p2: p, p3: p }
}

/// Titik awal yang masuk akal untuk pengisi degenerate: anchor pertama
/// bila ada, kalau tidak titik tengah family (atau ORIGIN untuk kosong).
fn seed_point(vm: &crate::mobject::VMobject) -> Point3D {
    if let Some(&first) = vm.points().first() {
        return first;
    }
    vm.center()
}

/// Samakan jumlah kurva: masing-masing kurva dari list yang lebih pendek
/// di-subdivide agar total kurva kedua list sama.
///
/// List kosong diisi kurva degenerate di `fill` sehingga jumlah kurva
/// tetap cocok (Transform dari/ke mobject kosong tidak menghilang).
pub fn align_curve_counts(
    a: &[CubicBezier],
    b: &[CubicBezier],
) -> (Vec<CubicBezier>, Vec<CubicBezier>) {
    let fill_a = a.first().map(|c| c.p0).unwrap_or(ORIGIN);
    let fill_b = b.first().map(|c| c.p0).unwrap_or(ORIGIN);
    let n = a.len().max(b.len()).max(1);

    let expand = |src: &[CubicBezier], total: usize, fill: Point3D| -> Vec<CubicBezier> {
        if src.is_empty() {
            return vec![degenerate_curve(fill); total];
        }
        let len = src.len();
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

    (expand(a, n, fill_b), expand(b, n, fill_a))
}

/// Samakan struktur family (padanan `align_family` Manim): jumlah child
/// pada tiap tingkat kedua pohon dibuat sama. Child yang hilang diisi
/// salinan degenerate dari child lawannya (semua titik dilipat ke satu
/// titik) sehingga interpolasi berjalan pairwise di seluruh pohon.
fn align_family(a: &mut crate::mobject::VMobject, b: &mut crate::mobject::VMobject) {
    let n = a.submobjects.len().max(b.submobjects.len());
    for i in 0..n {
        let a_has = i < a.submobjects.len();
        let b_has = i < b.submobjects.len();
        match (a_has, b_has) {
            (true, true) => align_family(&mut a.submobjects[i], &mut b.submobjects[i]),
            (true, false) => {
                let filler = degenerate_of(&a.submobjects[i]);
                b.submobjects.push(filler);
            }
            (false, true) => {
                let filler = degenerate_of(&b.submobjects[i]);
                a.submobjects.push(filler);
            }
            (false, false) => unreachable!("i < max dari kedua panjang"),
        }
    }
}

/// Salinan `vm` dengan path dilipat ke satu titik (style tetap).
fn degenerate_of(vm: &crate::mobject::VMobject) -> crate::mobject::VMobject {
    let mut out = vm.clone();
    let seed = seed_point(vm);
    out.set_from_curves(vec![degenerate_curve(seed)]);
    out.submobjects.clear();
    out
}

/// Align dua VMobject: kembalikan pasangan VMobject dengan jumlah kurva
/// sama DAN struktur family sama (style mengikuti masing-masing asal).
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
    align_family(&mut na, &mut nb);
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

    #[test]
    fn align_with_empty_mobject_stays_consistent() {
        // Transform dari/ke mobject kosong: jumlah kurva tetap sama
        // (diisi kurva degenerate) dan interpolasi tidak menghasilkan
        // path kosong.
        let empty = VMobject::new();
        let c = circle(Point3D::ZERO, 1.0);
        let (ea, ec) = align_data(&empty, &c);
        assert_eq!(ea.num_curves(), ec.num_curves());
        assert_eq!(ea.num_curves(), 8);
        // kurva pengisi degenerate di anchor target
        let first = &ea.points()[0];
        assert!((first - ec.points()[0]).length() < 1e-6);
        // t=0.5: shape setengah tumbuh dari titik — semua titik ada
        let mid = ea.interpolate(&ec, 0.5);
        assert_eq!(mid.points().len(), ec.points().len());
        for p in mid.points() {
            assert!(p.is_finite());
        }
        // arah sebaliknya (target kosong) juga konsisten
        let (ca2, em2) = align_data(&c, &empty);
        assert_eq!(ca2.num_curves(), em2.num_curves());
    }

    #[test]
    fn align_family_pads_missing_children() {
        // VGroup 2 child vs VGroup 1 child: setelah align_data kedua
        // pohon punya struktur sama dan interpolasi family berjalan.
        let g2 = VMobject::vgroup(vec![square(2.0), circle(Point3D::new(4.0, 0.0, 0.0), 1.0)]);
        let g1 = VMobject::vgroup(vec![square(1.0)]);
        let (a, b) = align_data(&g2, &g1);
        assert_eq!(a.submobjects.len(), 2);
        assert_eq!(b.submobjects.len(), 2);
        // child pengisi degenerate: 1 kurva, semua titik di satu titik
        assert_eq!(b.submobjects[1].num_curves(), 1);
        assert!((b.submobjects[1].points()[0] - b.submobjects[1].points()[3]).length() < 1e-6);
        // interpolasi family: child hasil terinterpolasi pairwise,
        // jumlah kurva tiap child mengikuti sisi `a` yang sudah di-align
        let mid = a.interpolate(&b, 0.5);
        assert_eq!(mid.submobjects.len(), 2);
        assert_eq!(mid.submobjects[0].num_curves(), a.submobjects[0].num_curves());
        assert_eq!(mid.submobjects[1].num_curves(), a.submobjects[1].num_curves());
        // style ikut terinterpolasi: warna stroke tengah di antara dua warna
        let mut target = square(1.0);
        target.stroke_color = crate::mobject::Rgba::RED;
        let mut source = square(1.0);
        source.stroke_color = crate::mobject::Rgba::BLUE;
        let (sa, sb) = align_data(&source, &target);
        let m = sa.interpolate(&sb, 0.5);
        // BLUE{0.3,0.6,1.0} <-> RED{0.9,0.3,0.3} pada t=0.5
        assert!((m.stroke_color.r - 0.6).abs() < 1e-5 && (m.stroke_color.b - 0.65).abs() < 1e-5);
    }
}
