//! Morphing engine — padanan `manim.animation.transform_matching_parts`
//! (CE, karya 3Blue1Brown): `TransformMatchingTex` dan
//! `TransformMatchingShapes`.
//!
//! Strategi port:
//! - **Tex matching**: bagian formula (submobject per-glyph dari
//!   [`MathTex`](remanim_math::MathTex)) dipasangkan berurutan
//!   (index-by-index) — bagian yang berpasangan di-morph, kelebihan di
//!   sumber fade-out, kelebihan di target fade-in.
//! - **Shape matching**: bagian dipasangkan secara greedy berdasarkan
//!   kemiripan geometri (jarak center + ukuran bounding box) — bagian
//!   "sama" berpindah/morph ke posisi barunya, sisanya fade.
//!
//! Endpoint aman: pada `p = 0` mengembalikan state sumber utuh, pada
//! `p = 1` mengembalikan target utuh (tanpa sisa part invisible).

use remanim_core::align::align_data;
use remanim_core::mobject::VMobject;
use remanim_core::point::Point3D;

/// Hasil pematchanan part antara mobject sumber (a) dan target (b).
#[derive(Debug, Clone, PartialEq)]
pub struct MorphMatch {
    /// Pasangan (index_a, index_b) yang saling berkorespondensi.
    pub pairs: Vec<(usize, usize)>,
    /// Part sumber tanpa pasangan (akan fade-out).
    pub only_a: Vec<usize>,
    /// Part target tanpa pasangan (akan fade-in).
    pub only_b: Vec<usize>,
}

impl MorphMatch {
    /// Pematchanan berurutan (untuk tex): pair index i <-> i selama
    /// kedua sisi punya part; sisanya only_a / only_b.
    pub fn sequential(a_parts: usize, b_parts: usize) -> Self {
        let n = a_parts.min(b_parts);
        let mut pairs = Vec::with_capacity(n);
        for i in 0..n {
            pairs.push((i, i));
        }
        Self {
            pairs,
            only_a: (n..a_parts).collect(),
            only_b: (n..b_parts).collect(),
        }
    }

    /// Pematchanan geometris greedy (untuk shapes): tiap part b
    /// memilih part a paling mirip yang belum dipakai.
    pub fn geometric(a: &VMobject, b: &VMobject) -> Self {
        let a_parts: Vec<&VMobject> = if a.submobjects.is_empty() {
            vec![a]
        } else {
            a.submobjects.iter().collect()
        };
        let b_parts: Vec<&VMobject> = if b.submobjects.is_empty() {
            vec![b]
        } else {
            b.submobjects.iter().collect()
        };
        let mut pairs = Vec::new();
        let mut used_a = vec![false; a_parts.len()];
        let mut only_b = Vec::new();
        for (bi, pb) in b_parts.iter().enumerate() {
            let (cb, db) = part_metrics(pb);
            let mut best: Option<(usize, f32)> = None;
            for (ai, pa) in a_parts.iter().enumerate() {
                if used_a[ai] {
                    continue;
                }
                let (ca, da) = part_metrics(pa);
                let denom = (da + db).max(1e-4);
                let dist = (cb - ca).length();
                // skor: kemiripan BENTUK (dominan, ala 3b1b) minus jarak
                let score = shape_score(pa, pb) * 2.0
                    - dist / (denom * 4.0)
                    - (da - db).abs() / denom * 0.5;
                if score > 0.0 && best.map(|(_, s)| score > s).unwrap_or(true) {
                    best = Some((ai, score));
                }
            }
            match best {
                Some((ai, _)) => {
                    used_a[ai] = true;
                    pairs.push((ai, bi));
                }
                None => only_b.push(bi),
            }
        }
        let only_a = (0..a_parts.len()).filter(|i| !used_a[*i]).collect();
        Self {
            pairs,
            only_a,
            only_b,
        }
    }
}

fn part_metrics(p: &VMobject) -> (Point3D, f32) {
    let (min, max) = match p.bounding_box() {
        Some(b) => b,
        None => return (Point3D::ZERO, 0.0),
    };
    let center = (min + max) / 2.0;
    let diag = (max - min).length();
    (center, diag)
}

/// Skor kemiripan bentuk dua part [0..1]: closedness, jumlah kurva,
/// dan rasio aspek bounding box — pengganti murah dari pematchanan
/// subpath bezier ala ManimGL.
fn shape_score(pa: &VMobject, pb: &VMobject) -> f32 {
    let closed = if pa.is_closed() == pb.is_closed() {
        0.6
    } else {
        0.0
    };
    let na = pa.num_curves().max(1) as f32;
    let nb = pb.num_curves().max(1) as f32;
    let ccnt = 1.0 - (1.0 - na.min(nb) / na.max(nb)).abs();
    let aspect = |v: &VMobject| -> f32 {
        match v.bounding_box() {
            Some((mn, mx)) => {
                let h = (mx.y - mn.y).max(1e-4);
                ((mx.x - mn.x) / h).max(1e-4)
            }
            None => 1.0,
        }
    };
    let (ra, rb) = (aspect(pa), aspect(pb));
    let asp = 1.0 - (1.0 - ra.min(rb) / ra.max(rb)).abs();
    (closed + 0.8 * ccnt + 0.5 * asp) / 1.9
}

/// Bangun kondisi antara (morph) pada progress `p` dari match.
///
/// - Pasangan: interpolasi pointwise (align_data per pasangan) + lerp style.
/// - `only_a`: fade-out dengan (1-p).
/// - `only_b`: fade-in dengan p.
pub fn morph_frame(a: &VMobject, b: &VMobject, m: &MorphMatch, p: f32) -> VMobject {
    if p <= 0.0 {
        return a.clone();
    }
    if p >= 1.0 {
        return b.clone();
    }
    let a_parts: Vec<&VMobject> = if a.submobjects.is_empty() {
        vec![a]
    } else {
        a.submobjects.iter().collect()
    };
    let b_parts: Vec<&VMobject> = if b.submobjects.is_empty() {
        vec![b]
    } else {
        b.submobjects.iter().collect()
    };

    let mut children = Vec::new();
    for (ai, bi) in &m.pairs {
        let (pa, pb) = (a_parts[*ai], b_parts[*bi]);
        let (ca, cb) = align_data(pa, pb);
        let mut r = ca.interpolate_points(&cb, p);
        r.stroke_color = pa.stroke_color.lerp(pb.stroke_color, p);
        r.fill_color = pa.fill_color.lerp(pb.fill_color, p);
        r.fill_opacity = pa.fill_opacity + (pb.fill_opacity - pa.fill_opacity) * p;
        r.stroke_opacity = pa.stroke_opacity + (pb.stroke_opacity - pa.stroke_opacity) * p;
        r.stroke_width = pa.stroke_width + (pb.stroke_width - pa.stroke_width) * p;
        children.push(r);
    }
    for ai in &m.only_a {
        let mut r = a_parts[*ai].clone();
        r.scale_opacity(1.0 - p);
        children.push(r);
    }
    for bi in &m.only_b {
        let mut r = b_parts[*bi].clone();
        r.scale_opacity(p);
        children.push(r);
    }
    VMobject::vgroup(children)
}

#[cfg(test)]
mod tests {
    use super::*;
    use remanim_core::mobject::Rgba;
    use remanim_core::point::Point3D;
    use remanim_core::shapes::{circle, line, square};

    fn group2(a: VMobject, b: VMobject) -> VMobject {
        VMobject::vgroup(vec![a, b])
    }

    #[test]
    fn sequential_match_pairs_indices() {
        let m = MorphMatch::sequential(3, 3);
        assert_eq!(m.pairs, vec![(0, 0), (1, 1), (2, 2)]);
        assert!(m.only_a.is_empty() && m.only_b.is_empty());
        let m2 = MorphMatch::sequential(2, 4);
        assert_eq!(m2.pairs.len(), 2);
        assert_eq!(m2.only_a.len(), 0);
        assert_eq!(m2.only_b, vec![2, 3]);
    }

    #[test]
    fn geometric_match_pairs_similar_shapes() {
        // sumber: square di (0,0) + circle besar di (5,0)
        // target: square di (5,0) + circle besar di (0,0)
        let a = group2(square(2.0), circle(Point3D::new(5.0, 0.0, 0.0), 1.5));
        let mut b1 = square(2.0);
        b1.move_to(Point3D::new(5.0, 0.0, 0.0));
        let b = group2(circle(Point3D::ZERO, 1.5), b1);
        let m = MorphMatch::geometric(&a, &b);
        assert_eq!(m.pairs.len(), 2, "kedua part harus ketemu: {:?}", m);
        // square sumber (part 0) harus ke square target (part 1)
        assert!(m.pairs.contains(&(0, 1)), "square ke square: {:?}", m.pairs);
        assert!(m.pairs.contains(&(1, 0)), "circle ke circle: {:?}", m.pairs);
    }

    #[test]
    fn geometric_match_unmatched_parts() {
        // sumber 2 part, target 1 part kecil di tempat jauh
        let a = group2(
            square(2.0),
            square(2.0).mapped(|p| p + Point3D::new(4.0, 0.0, 0.0)),
        );
        let b = square(0.5).mapped(|p| p + Point3D::new(-6.0, 0.0, 0.0));
        let m = MorphMatch::geometric(&a, &b);
        assert_eq!(m.pairs.len(), 1);
        assert_eq!(m.only_a.len(), 1, "satu part sumber tak bersanding");
        assert!(m.only_b.is_empty());
    }

    #[test]
    fn morph_frame_endpoints_and_mid() {
        let a = group2(
            line(Point3D::ZERO, Point3D::new(1.0, 0.0, 0.0)),
            square(1.0),
        );
        let b = group2(
            circle(Point3D::ZERO, 0.5),
            line(Point3D::new(2.0, 0.0, 0.0), Point3D::new(3.0, 0.0, 0.0)),
        );
        let m = MorphMatch::sequential(2, 2);
        let p0 = morph_frame(&a, &b, &m, 0.0);
        assert_eq!(
            p0.family_curve_count(),
            a.family_curve_count(),
            "p=0 = sumber"
        );
        let p1 = morph_frame(&a, &b, &m, 1.0);
        assert_eq!(
            p1.family_curve_count(),
            b.family_curve_count(),
            "p=1 = target"
        );
        let mid = morph_frame(&a, &b, &m, 0.5);
        assert_eq!(mid.submobjects.len(), 2);
        for c in mid.submobjects[0].points() {
            assert!(c.x.is_finite());
        }
    }

    #[test]
    fn morph_frame_single_part_mobjects() {
        // mobject tanpa submobject: morph langsung antar path
        let a = square(2.0);
        let b = circle(Point3D::ZERO, 1.0);
        let m = MorphMatch::geometric(&a, &b);
        assert_eq!(m.pairs.len(), 1);
        let mid = morph_frame(&a, &b, &m, 0.5);
        assert!(mid.family_curve_count() >= 8);
        let p1 = morph_frame(&a, &b, &m, 1.0);
        assert_eq!(p1.family_curve_count(), b.num_curves());
    }

    #[test]
    fn morph_frame_keeps_styles() {
        let mut a = square(2.0);
        a.stroke_color = Rgba::BLUE;
        a.stroke_opacity = 1.0;
        let mut b = square(2.0);
        b.stroke_color = Rgba::RED;
        b.stroke_opacity = 1.0;
        let m = MorphMatch::sequential(1, 1);
        let mid = morph_frame(&a, &b, &m, 0.5);
        // BLUE{0.3,0.6,1.0} -> RED{0.9,0.3,0.3} di t=0.5
        assert!((mid.submobjects[0].stroke_color.r - 0.6).abs() < 1e-5);
    }
}
