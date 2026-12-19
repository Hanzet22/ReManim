//! Tipe koordinat. Padanan dari `manim.utils.space_ops` / NumPy arrays.

use glam::Vec3;

/// Titik 3D. Secara internal disimpan sebagai `glam::Vec3` (f32,
/// presisi cukup untuk animasi; naikkan ke `DVec3` bila perlu f64).
pub type Point3D = Vec3;

/// Padanan `np.ndarray` berisi banyak titik — tiap VMobject menyimpan
/// deretan anchor & handle bezier sebagai buffer flat.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PointCloud {
    pub points: Vec<Point3D>,
}

impl PointCloud {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, p: Point3D) {
        self.points.push(p);
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Terapkan fungsi ke semua titik (padanan `apply_points_function`).
    pub fn map<F: Fn(Point3D) -> Point3D>(&mut self, f: F) {
        for p in &mut self.points {
            *p = f(*p);
        }
    }

    /// Titik tengah bounding box.
    pub fn center(&self) -> Point3D {
        if self.points.is_empty() {
            return Point3D::ZERO;
        }
        let sum: Point3D = self.points.iter().copied().sum();
        sum / self.points.len() as f32
    }
}

/// Rate helpers konversi warna koordinat tidak diperlukan di sini.
/// Skala berdasarkan origin.
pub fn scale_about(p: Point3D, factor: f32, origin: Point3D) -> Point3D {
    origin + (p - origin) * factor
}
