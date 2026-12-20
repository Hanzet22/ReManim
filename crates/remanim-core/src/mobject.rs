//! Mobject — "mathematical object", padanan `manim.mobject.mobject.Mobject`.

use crate::bezier::CubicBezier;
use crate::point::Point3D;
use glam::Vec4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const WHITE: Rgba = Rgba { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const BLACK: Rgba = Rgba { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const YELLOW: Rgba = Rgba { r: 1.0, g: 0.9, b: 0.2, a: 1.0 };
    pub const BLUE: Rgba = Rgba { r: 0.3, g: 0.6, b: 1.0, a: 1.0 };
    pub const RED: Rgba = Rgba { r: 0.9, g: 0.3, b: 0.3, a: 1.0 };
    pub const GREEN: Rgba = Rgba { r: 0.4, g: 0.9, b: 0.5, a: 1.0 };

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
/// (anchor, handle1, handle2, anchor).
#[derive(Debug, Clone)]
pub struct VMobject {
    points: Vec<Point3D>,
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
            stroke_color: Rgba::WHITE,
            stroke_width: 4.0,
            fill_color: Rgba::WHITE,
            fill_opacity: 0.0,
            stroke_opacity: 1.0,
        }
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
            .chunks_exact(Self::POINTS_PER_CURVE)
            .map(|c| CubicBezier { p0: c[0], p1: c[1], p2: c[2], p3: c[3] })
            .collect()
    }

    pub fn num_curves(&self) -> usize {
        self.points.len() / Self::POINTS_PER_CURVE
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

    pub fn center(&self) -> Point3D {
        if self.points.is_empty() {
            return Point3D::ZERO;
        }
        let sum: Point3D = self.points.iter().copied().sum();
        sum / self.points.len() as f32
    }

    pub fn shift(&mut self, delta: Point3D) -> &mut Self {
        for p in &mut self.points {
            *p += delta;
        }
        self
    }

    pub fn scale_about(&mut self, factor: f32, origin: Point3D) -> &mut Self {
        for p in &mut self.points {
            *p = origin + (*p - origin) * factor;
        }
        self
    }

    /// Ambil sebagian path berdasarkan progress `p` (0.0..1.0).
    /// Dipakai oleh animasi `Create` (padanan `ShowPartial`).
    pub fn partial(&self, p: f32) -> VMobject {
        let curves = self.curves();
        let mut out = self.clone();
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

    /// Interpolasi linier antara titik-titik self dan `other`
    /// (keduanya harus sudah di-align). Dipakai `Transform`.
    pub fn interpolate_points(&self, other: &VMobject, t: f32) -> VMobject {
        let mut out = self.clone();
        let n = self.points.len().min(other.points.len());
        for i in 0..n {
            out.points[i] = self.points[i].lerp(other.points[i], t);
        }
        out
    }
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
