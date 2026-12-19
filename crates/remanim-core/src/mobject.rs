//! Mobject — "mathematical object", padanan `manim.mobject.mobject.Mobject`.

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

    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn into_vec4(self) -> Vec4 {
        Vec4::new(self.r, self.g, self.b, self.a)
    }
}

/// Status render mobject (padanan perbedaan CE: Cairo vs OpenGL).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderBackend {
    /// Raster offline (ala ManimCE Cairo).
    Raster,
    /// GPU real-time (ala ManimGL).
    Gpu,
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

    pub fn shift(&mut self, delta: Point3D) -> &mut Self {
        for p in &mut self.points {
            *p += delta;
        }
        for sub in &mut self.submobjects {
            sub.shift(delta);
        }
        self
    }

    pub fn scale(&mut self, factor: f32) -> &mut Self {
        let center = self.center();
        self.scale_about(factor, center)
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
    pub base: Mobject,
    pub stroke_color: Rgba,
    pub stroke_width: f32,
    pub fill_color: Rgba,
    pub fill_opacity: f32,
}

impl VMobject {
    pub fn new() -> Self {
        Self {
            base: Mobject::new(),
            stroke_color: Rgba::WHITE,
            stroke_width: 4.0,
            fill_color: Rgba::WHITE,
            fill_opacity: 0.0,
        }
    }
}

impl Default for VMobject {
    fn default() -> Self {
        Self::new()
    }
}
