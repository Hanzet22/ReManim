//! Mobject — "mathematical object", padanan `manim.mobject.mobject.Mobject`.

use crate::bezier::CubicBezier;
use crate::point::{Point3D, FRAME_HEIGHT, FRAME_WIDTH};
use glam::Vec4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const WHITE: Rgba = Rgba {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    pub const BLACK: Rgba = Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    pub const YELLOW: Rgba = Rgba {
        r: 1.0,
        g: 0.9,
        b: 0.2,
        a: 1.0,
    };
    pub const BLUE: Rgba = Rgba {
        r: 0.3,
        g: 0.6,
        b: 1.0,
        a: 1.0,
    };
    pub const RED: Rgba = Rgba {
        r: 0.9,
        g: 0.3,
        b: 0.3,
        a: 1.0,
    };
    pub const GREEN: Rgba = Rgba {
        r: 0.4,
        g: 0.9,
        b: 0.5,
        a: 1.0,
    };

    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn into_vec4(self) -> Vec4 {
        Vec4::new(self.r, self.g, self.b, self.a)
    }

    /// Lerp warna (untuk animasi FadeIn/Out dsb).
    pub fn lerp(self, other: Rgba, t: f32) -> Rgba {
        Rgba::new(
            self.r + (other.r - self.r) * t,
            self.g + (other.g - self.g) * t,
            self.b + (other.b - self.b) * t,
            self.a + (other.a - self.a) * t,
        )
    }
}

/// Base class semua objek yang bisa dirender.
#[derive(Debug, Clone)]
pub struct Mobject {
    /// Titik-titik pembentuk mobject.
    points: Vec<Point3D>,
    pub color: Rgba,
    pub opacity: f32,
    pub visible: bool,
    /// Sub-mobject (hierarki, padanan `submobjects`).
    pub submobjects: Vec<Mobject>,
}

impl Mobject {
    pub fn new() -> Self {
        Self {
            points: Vec::new(),
            color: Rgba::WHITE,
            opacity: 1.0,
            visible: true,
            submobjects: Vec::new(),
        }
    }

    pub fn points(&self) -> &[Point3D] {
        &self.points
    }

    pub fn set_points(&mut self, points: Vec<Point3D>) {
        self.points = points;
    }

    pub fn shift(&mut self, delta: Point3D) -> &mut Self {
        for p in &mut self.points {
            *p += delta;
        }
        for sub in &mut self.submobjects {
            sub.shift(delta);
        }
        self
    }

    pub fn scale_about(&mut self, factor: f32, origin: Point3D) -> &mut Self {
        for p in &mut self.points {
            *p = origin + (*p - origin) * factor;
        }
        for sub in &mut self.submobjects {
            sub.scale_about(factor, origin);
        }
        self
    }

    pub fn center(&self) -> Point3D {
        if self.points.is_empty() {
            return Point3D::ZERO;
        }
        let sum: Point3D = self.points.iter().copied().sum();
        sum / self.points.len() as f32
    }

    /// Padanan `add()` Manim: tambah submobject.
    pub fn add(&mut self, m: Mobject) -> &mut Self {
        self.submobjects.push(m);
        self
    }
}

impl Default for Mobject {
    fn default() -> Self {
        Self::new()
    }
}

/// VMobject — vectorized mobject: deretan kurva bezier cubic.
/// Padanan `manim.mobject.types.vectorized_mobject.VMobject`.
///
/// Format data mengikuti Manim: `points` berisi grup 4 titik
/// (anchor, handle1, handle2, anchor). VMobject punya hierarki
/// `submobjects` — padanan VGroup/Group di Manim.
#[derive(Debug, Clone)]
pub struct VMobject {
    points: Vec<Point3D>,
    pub submobjects: Vec<VMobject>,
    pub stroke_color: Rgba,
    pub stroke_width: f32,
    pub fill_color: Rgba,
    pub fill_opacity: f32,
    pub stroke_opacity: f32,
}

impl VMobject {
    pub const POINTS_PER_CURVE: usize = 4;

    pub fn new() -> Self {
        Self {
            points: Vec::new(),
            submobjects: Vec::new(),
            stroke_color: Rgba::WHITE,
            stroke_width: 4.0,
            fill_color: Rgba::WHITE,
            fill_opacity: 0.0,
            stroke_opacity: 1.0,
        }
    }

    /// Padanan `VGroup(*vms)`: VMobject kosong yang berisi children.
    pub fn vgroup(items: Vec<VMobject>) -> Self {
        let mut v = Self::new();
        v.submobjects = items;
        v
    }

    pub fn points(&self) -> &[Point3D] {
        &self.points
    }

    /// Ubah daftar kurva menjadi data titik internal.
    pub fn set_from_curves(&mut self, curves: Vec<CubicBezier>) {
        self.points.clear();
        for c in curves {
            self.points.extend_from_slice(&[c.p0, c.p1, c.p2, c.p3]);
        }
    }

    /// Ambil daftar kurva bezier dari data titik.
    pub fn curves(&self) -> Vec<CubicBezier> {
        self.points
            .as_chunks::<{ Self::POINTS_PER_CURVE }>()
            .0
            .iter()
            .map(|c| CubicBezier {
                p0: c[0],
                p1: c[1],
                p2: c[2],
                p3: c[3],
            })
            .collect()
    }

    pub fn num_curves(&self) -> usize {
        self.points.len() / Self::POINTS_PER_CURVE
    }

    /// Jumlah kurva seluruh family (self + descendants, DFS).
    pub fn family_curve_count(&self) -> usize {
        self.num_curves()
            + self
                .submobjects
                .iter()
                .map(|s| s.family_curve_count())
                .sum::<usize>()
    }

    /// Apakah path tertutup (anchor awal == anchor akhir).
    pub fn is_closed(&self) -> bool {
        if self.points.len() < 4 {
            return false;
        }
        let first = self.points[0];
        let last = self.points[self.points.len() - 1];
        (first - last).length_squared() < 1e-8
    }

    /// Bounding box seluruh family: (min_corner, max_corner).
    /// None kalau family kosong (tidak punya titik sama sekali).
    pub fn bounding_box(&self) -> Option<(Point3D, Point3D)> {
        let mut min = Point3D::new(f32::MAX, f32::MAX, f32::MAX);
        let mut max = Point3D::new(f32::MIN, f32::MIN, f32::MIN);
        let mut any = false;
        for p in &self.points {
            min = min.min(*p);
            max = max.max(*p);
            any = true;
        }
        for sub in &self.submobjects {
            if let Some((smin, smax)) = sub.bounding_box() {
                min = min.min(smin);
                max = max.max(smax);
                any = true;
            }
        }
        if any {
            Some((min, max))
        } else {
            None
        }
    }

    /// Center = titik tengah bounding box family (padanan Manim
    /// `get_center()`). ZERO kalau kosong.
    pub fn center(&self) -> Point3D {
        match self.bounding_box() {
            Some((min, max)) => (min + max) / 2.0,
            None => Point3D::ZERO,
        }
    }

    /// Lebar bounding box family.
    pub fn width(&self) -> f32 {
        match self.bounding_box() {
            Some((min, max)) => max.x - min.x,
            None => 0.0,
        }
    }

    /// Tinggi bounding box family.
    pub fn height(&self) -> f32 {
        match self.bounding_box() {
            Some((min, max)) => max.y - min.y,
            None => 0.0,
        }
    }

    /// Geser self + seluruh family.
    pub fn shift(&mut self, delta: Point3D) -> &mut Self {
        for p in &mut self.points {
            *p += delta;
        }
        for sub in &mut self.submobjects {
            sub.shift(delta);
        }
        self
    }

    /// Skala self + seluruh family terhadap `origin`.
    pub fn scale_about(&mut self, factor: f32, origin: Point3D) -> &mut Self {
        for p in &mut self.points {
            *p = origin + (*p - origin) * factor;
        }
        for sub in &mut self.submobjects {
            sub.scale_about(factor, origin);
        }
        self
    }

    /// Padanan `move_to()`: pindahkan center family ke `target`.
    pub fn move_to(&mut self, target: Point3D) -> &mut Self {
        let delta = target - self.center();
        self.shift(delta)
    }

    /// Padanan `next_to()`: letakkan self berdampingan dengan `other`
    /// ke arah `direction` dengan jarak `buff`. Koordinat tegak lurus
    /// di-align ke center `other`.
    pub fn next_to(&mut self, other: &VMobject, direction: Point3D, buff: f32) -> &mut Self {
        let sb = self.bounding_box();
        let ob = other.bounding_box();
        let (Some((smin, smax)), Some((omin, omax))) = (sb, ob) else {
            return self;
        };
        let mut delta = Point3D::ZERO;
        let s_center = (smin + smax) / 2.0;
        let o_center = (omin + omax) / 2.0;
        if direction.x > 0.0 {
            delta.x = omax.x + buff - smin.x;
            delta.y = o_center.y - s_center.y;
        } else if direction.x < 0.0 {
            delta.x = omin.x - buff - smax.x;
            delta.y = o_center.y - s_center.y;
        }
        if direction.y > 0.0 {
            delta.y = omax.y + buff - smin.y;
            delta.x = o_center.x - s_center.x;
        } else if direction.y < 0.0 {
            delta.y = omin.y - buff - smax.y;
            delta.x = o_center.x - s_center.x;
        }
        self.shift(delta)
    }

    /// Padanan `to_edge()`: tempelkan self ke tepi frame ke arah
    /// `direction` dengan buff; koordinat tegak lurus ke center frame.
    pub fn to_edge(&mut self, direction: Point3D, buff: f32) -> &mut Self {
        let sb = self.bounding_box();
        let Some((smin, smax)) = sb else {
            return self;
        };
        let mut delta = Point3D::ZERO;
        if direction.x > 0.0 {
            delta.x = FRAME_WIDTH / 2.0 - buff - smax.x;
            delta.y = -s_center_y(&smin, &smax);
        } else if direction.x < 0.0 {
            delta.x = -FRAME_WIDTH / 2.0 + buff - smin.x;
            delta.y = -s_center_y(&smin, &smax);
        }
        if direction.y > 0.0 {
            delta.y = FRAME_HEIGHT / 2.0 - buff - smax.y;
            delta.x = -s_center_x(&smin, &smax);
        } else if direction.y < 0.0 {
            delta.y = -FRAME_HEIGHT / 2.0 + buff - smin.y;
            delta.x = -s_center_x(&smin, &smax);
        }
        self.shift(delta)
    }

    /// Padanan `align_to()`: selaskan tepi family ke tepi `other` ke
    /// arah `direction` (tanpa buff).
    pub fn align_to(&mut self, other: &VMobject, direction: Point3D) -> &mut Self {
        let sb = self.bounding_box();
        let ob = other.bounding_box();
        let (Some((smin, smax)), Some((omin, omax))) = (sb, ob) else {
            return self;
        };
        let mut delta = Point3D::ZERO;
        if direction.x > 0.0 {
            delta.x = omax.x - smax.x;
        } else if direction.x < 0.0 {
            delta.x = omin.x - smin.x;
        }
        if direction.y > 0.0 {
            delta.y = omax.y - smax.y;
        } else if direction.y < 0.0 {
            delta.y = omin.y - smin.y;
        }
        self.shift(delta)
    }

    /// Padanan `add()`: tambah submobject.
    pub fn add(&mut self, m: VMobject) -> &mut Self {
        self.submobjects.push(m);
        self
    }

    /// Ambil sebagian path berdasarkan progress `p` (0.0..1.0).
    /// Dipakai oleh animasi `Create` (padanan `ShowPartial`).
    /// Hanya curves milik self (bukan family).
    pub fn partial(&self, p: f32) -> VMobject {
        let curves = self.curves();
        let mut out = self.clone();
        out.submobjects.clear();
        if curves.is_empty() {
            out.points.clear();
            return out;
        }
        let p = p.clamp(0.0, 1.0);
        let total = curves.len() as f32;
        let f = p * total;
        let mut new_curves = Vec::new();
        for (i, c) in curves.iter().enumerate() {
            let i_f = i as f32;
            if f >= i_f + 1.0 {
                new_curves.push(*c);
            } else if f > i_f {
                let local = f - i_f;
                if local < 1.0 {
                    new_curves.push(c.partial(0.0, local));
                } else {
                    new_curves.push(*c);
                }
            }
        }
        out.set_from_curves(new_curves);
        out
    }

    /// Padanan `pointwise_become_partial` atas SELURUH family: kurva
    /// semua submobject (urutan DFS: self dulu, lalu children) diambil
    /// sebagian dari 0 sampai `p`. Dipakai `Create`/`Write` pada
    /// MathTex/VGroup — glyph tergambar berurutan seperti Manim.
    pub fn partial_family(&self, p: f32) -> VMobject {
        let total = self.family_curve_count();
        if total == 0 {
            return VMobject::new();
        }
        let f = p.clamp(0.0, 1.0) * total as f32;
        let full = f.floor() as usize;
        let frac = f - full as f32;

        let mut collected = Vec::with_capacity(total);
        self.collect_family_curves(&mut collected);
        let mut taken: Vec<CubicBezier> = collected[..full.min(total)].to_vec();
        if frac > 0.0 && full < total {
            taken.push(collected[full].partial(0.0, frac));
        }
        let mut idx = 0usize;
        self.build_partial(&mut idx, &taken)
    }

    fn collect_family_curves(&self, out: &mut Vec<CubicBezier>) {
        out.extend(self.curves());
        for sub in &self.submobjects {
            sub.collect_family_curves(out);
        }
    }

    /// Bangun salinan tree dengan kurva terambil sebagian: jumlah kurva
    /// per node diambil dari tree SUMBER (bukan hasil), style ikut
    /// sumber, urutan DFS sama dengan collect_family_curves.
    fn build_partial(&self, idx: &mut usize, taken: &[CubicBezier]) -> VMobject {
        let own = self.num_curves();
        let end = (*idx + own).min(taken.len());
        let mut out = VMobject::new();
        out.set_from_curves(taken[*idx..end].to_vec());
        out.stroke_color = self.stroke_color;
        out.stroke_width = self.stroke_width;
        out.fill_color = self.fill_color;
        out.fill_opacity = self.fill_opacity;
        out.stroke_opacity = self.stroke_opacity;
        *idx = end;
        out.submobjects = self
            .submobjects
            .iter()
            .map(|s| s.build_partial(idx, taken))
            .collect();
        out
    }

    /// Interpolasi linier antara titik-titik self dan `other`
    /// (keduanya harus sudah di-align). Dipakai `Transform`.
    /// Delegasi ke [`crate::bezier::pointwise`].
    pub fn interpolate_points(&self, other: &VMobject, t: f32) -> VMobject {
        let mut out = self.clone();
        out.points = crate::bezier::pointwise(&self.points, &other.points, t);
        out
    }

    /// Padanan `interpolate` + `interpolate_color` Manim atas SELURUH
    /// family: titik, warna, opacity, dan stroke width diinterpolasi;
    /// children diproses pairwise secara rekursif (struktur family
    /// harus sudah disamakan oleh [`crate::align::align_data`]).
    pub fn interpolate(&self, other: &VMobject, t: f32) -> VMobject {
        let mut out = self.interpolate_points(other, t);
        out.stroke_color = self.stroke_color.lerp(other.stroke_color, t);
        out.fill_color = self.fill_color.lerp(other.fill_color, t);
        out.fill_opacity = self.fill_opacity + (other.fill_opacity - self.fill_opacity) * t;
        out.stroke_opacity = self.stroke_opacity + (other.stroke_opacity - self.stroke_opacity) * t;
        out.stroke_width = self.stroke_width + (other.stroke_width - self.stroke_width) * t;
        let n = self.submobjects.len().min(other.submobjects.len());
        for i in 0..n {
            // tiap pasangan child di-align dulu (jumlah kurva bisa beda)
            let (ca, cb) = crate::align::align_data(&self.submobjects[i], &other.submobjects[i]);
            out.submobjects[i] = ca.interpolate(&cb, t);
        }
        out
    }

    /// Kalikan opacity (stroke & fill) seluruh family dengan `f`.
    pub fn scale_opacity(&mut self, f: f32) {
        self.stroke_opacity *= f;
        self.fill_opacity *= f;
        for sub in &mut self.submobjects {
            sub.scale_opacity(f);
        }
    }

    /// Rotasi seluruh family di bidang layar (sumbu z) terhadap
    /// center family — padanan `Rotate(mobj, angle)` (untuk 2D).
    pub fn rotate_about_center(&mut self, angle: f32) -> &mut Self {
        let c = self.center();
        self.rotate_about(angle, c)
    }

    /// Rotasi di bidang layar terhadap titik sembarang.
    pub fn rotate_about(&mut self, angle: f32, origin: Point3D) -> &mut Self {
        self.apply_points_family(&mut |p: Point3D| {
            let d = p - origin;
            let (s, c) = angle.sin_cos();
            Point3D::new(
                origin.x + d.x * c - d.y * s,
                origin.y + d.x * s + d.y * c,
                p.z,
            )
        })
    }

    /// Terapkan fungsi ke semua titik seluruh family (padanan
    /// `apply_points_function` Manim).
    pub fn apply_points_family(&mut self, f: &mut impl FnMut(Point3D) -> Point3D) -> &mut Self {
        for p in &mut self.points {
            *p = f(*p);
        }
        for sub in &mut self.submobjects {
            sub.apply_points_family(f);
        }
        self
    }

    /// Salinan dengan semua titik family dimetakan (tanpa mengubah self).
    pub fn mapped(&self, f: impl Fn(Point3D) -> Point3D) -> VMobject {
        fn map_rec(v: &mut VMobject, f: &mut impl FnMut(Point3D) -> Point3D) {
            for p in &mut v.points {
                *p = f(*p);
            }
            for sub in &mut v.submobjects {
                map_rec(sub, f);
            }
        }
        let mut out = self.clone();
        let mut fm = f;
        map_rec(&mut out, &mut fm);
        out
    }
}

fn s_center_x(smin: &Point3D, smax: &Point3D) -> f32 {
    (smin.x + smax.x) / 2.0
}

fn s_center_y(smin: &Point3D, smax: &Point3D) -> f32 {
    (smin.y + smax.y) / 2.0
}

impl Default for VMobject {
    fn default() -> Self {
        Self::new()
    }
}

impl From<&VMobject> for Mobject {
    fn from(v: &VMobject) -> Mobject {
        let mut m = Mobject::new();
        m.set_points(v.points().to_vec());
        m.color = v.stroke_color;
        m.opacity = v.stroke_opacity;
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::point::{DOWN, LEFT, RIGHT, UP};

    fn square_at(cx: f32, cy: f32, side: f32) -> VMobject {
        let h = side / 2.0;
        let mut v = VMobject::new();
        v.set_from_curves(vec![CubicBezier {
            p0: Point3D::new(cx - h, cy - h, 0.0),
            p1: Point3D::new(cx + h, cy - h, 0.0),
            p2: Point3D::new(cx + h, cy + h, 0.0),
            p3: Point3D::new(cx - h, cy + h, 0.0),
        }]);
        v
    }

    #[test]
    fn bounding_box_and_center() {
        let v = square_at(1.0, 2.0, 2.0);
        let (min, max) = v.bounding_box().unwrap();
        assert!((min.x - 0.0).abs() < 1e-6 && (max.x - 2.0).abs() < 1e-6);
        assert!((min.y - 1.0).abs() < 1e-6 && (max.y - 3.0).abs() < 1e-6);
        let c = v.center();
        assert!((c.x - 1.0).abs() < 1e-6 && (c.y - 2.0).abs() < 1e-6);
        assert!((v.width() - 2.0).abs() < 1e-6);
        assert!((v.height() - 2.0).abs() < 1e-6);
    }

    #[test]
    fn family_bbox_includes_children() {
        let mut group = VMobject::vgroup(vec![square_at(0.0, 0.0, 2.0), square_at(5.0, 0.0, 2.0)]);
        let (min, max) = group.bounding_box().unwrap();
        assert!((min.x - (-1.0)).abs() < 1e-6 && (max.x - 6.0).abs() < 1e-6);
        assert!((group.width() - 7.0).abs() < 1e-6);
        // shift rekursif
        group.shift(Point3D::new(0.0, 10.0, 0.0));
        let c = group.center();
        assert!((c.y - 10.0).abs() < 1e-6, "center y = {}", c.y);
    }

    #[test]
    fn move_to_and_next_to() {
        let mut a = square_at(0.0, 0.0, 2.0);
        let mut b = square_at(0.0, 0.0, 2.0);
        a.move_to(Point3D::new(10.0, 0.0, 0.0));
        assert!((a.center().x - 10.0).abs() < 1e-6);
        // b di kanan a dengan buff 1.0
        b.next_to(&a, RIGHT, 1.0);
        let (bmin, _) = b.bounding_box().unwrap();
        let (_, amax) = a.bounding_box().unwrap();
        assert!((bmin.x - (amax.x + 1.0)).abs() < 1e-6);
        // dan y-nya sejajar dengan a
        let bc = b.center();
        assert!((bc.y - a.center().y).abs() < 1e-6);
    }

    #[test]
    fn to_edge_pins_to_frame() {
        let mut v = square_at(0.0, 0.0, 1.0);
        v.to_edge(UP, 0.5);
        let (_, max) = v.bounding_box().unwrap();
        assert!((max.y - (FRAME_HEIGHT / 2.0 - 0.5)).abs() < 1e-6);
        // x kembali ke center frame
        let c = v.center();
        assert!(c.x.abs() < 1e-6);
        let mut w = square_at(3.0, 3.0, 1.0);
        w.to_edge(LEFT, 0.5);
        let (min, _) = w.bounding_box().unwrap();
        assert!((min.x - (-FRAME_WIDTH / 2.0 + 0.5)).abs() < 1e-6);
        assert!((w.center().y.abs()) < 1e-6);
    }

    #[test]
    fn align_to_matches_edge() {
        let mut a = square_at(0.0, 0.0, 2.0);
        let b = square_at(5.0, 5.0, 2.0);
        a.align_to(&b, UP);
        assert!((a.bounding_box().unwrap().1.y - b.bounding_box().unwrap().1.y).abs() < 1e-6);
    }

    #[test]
    fn partial_family_covers_children_in_order() {
        // parent 2 kurva sendiri + 2 child (masing2 1 kurva) = 4 total
        let mut parent = square_at(0.0, 0.0, 2.0);
        parent.set_from_curves({
            let mut cs = parent.curves();
            cs.push(cs[0]); // 2 kurva own
            cs
        });
        parent.add(square_at(5.0, 0.0, 2.0));
        parent.add(square_at(10.0, 0.0, 2.0));
        assert_eq!(parent.family_curve_count(), 4);

        let half = parent.partial_family(0.5);
        assert_eq!(half.family_curve_count(), 2);
        // 2 kurva pertama = kurva own parent; child belum ada yang tergambar
        assert_eq!(half.num_curves(), 2);
        assert!(half.submobjects.iter().all(|s| s.num_curves() == 0));

        let all = parent.partial_family(1.0);
        assert_eq!(all.family_curve_count(), 4);
        assert_eq!(all.submobjects[0].num_curves(), 1);
        assert_eq!(all.submobjects[1].num_curves(), 1);

        // p = 0.75: 3 dari 4 kurva — parent 2 + child pertama 1
        let q = parent.partial_family(0.75);
        assert_eq!(q.num_curves(), 2);
        assert_eq!(q.submobjects[0].num_curves(), 1);
        assert_eq!(q.submobjects[1].num_curves(), 0);
    }

    #[test]
    fn scale_opacity_recurse() {
        let mut g = VMobject::vgroup(vec![square_at(0.0, 0.0, 1.0), square_at(2.0, 0.0, 1.0)]);
        g.scale_opacity(0.5);
        assert!((g.stroke_opacity - 0.5).abs() < 1e-6);
        // default children: stroke 1.0, fill 0.0 -> setelah scale:
        assert!((g.submobjects[0].stroke_opacity - 0.5).abs() < 1e-6);
        assert!((g.submobjects[0].fill_opacity).abs() < 1e-6);
    }

    #[test]
    fn direction_consts_point_right_way() {
        assert!(RIGHT.x > 0.0 && LEFT.x < 0.0);
        assert!(UP.y > 0.0 && DOWN.y < 0.0);
    }
}
