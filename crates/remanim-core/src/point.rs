//! Tipe koordinat. Padanan dari `manim.utils.space_ops` / NumPy arrays,
//! plus konstanta frame & arah (padanan `manim.constants`).

use glam::Vec3;

/// Titik 3D. Secara internal disimpan sebagai `glam::Vec3` (f32,
/// presisi cukup untuk animasi; naikkan ke `DVec3` bila perlu f64).
pub type Point3D = Vec3;

// ---------------------------------------------------------------------------
// Konstanta frame & arah — padanan `manim.constants`
// ---------------------------------------------------------------------------

/// Lebar frame scene (padanan Manim `FRAME_WIDTH`).
pub const FRAME_WIDTH: f32 = 14.2222;
/// Tinggi frame scene (padanan Manim `FRAME_HEIGHT`).
pub const FRAME_HEIGHT: f32 = 8.0;

/// Titik tengah frame.
pub const ORIGIN: Point3D = Vec3::new(0.0, 0.0, 0.0);
/// Arah atas.
pub const UP: Point3D = Vec3::new(0.0, 1.0, 0.0);
/// Arah bawah.
pub const DOWN: Point3D = Vec3::new(0.0, -1.0, 0.0);
/// Arah kiri.
pub const LEFT: Point3D = Vec3::new(-1.0, 0.0, 0.0);
/// Arah kanan.
pub const RIGHT: Point3D = Vec3::new(1.0, 0.0, 0.0);
/// Atas-kiri.
pub const UL: Point3D = Vec3::new(-1.0, 1.0, 0.0);
/// Atas-kanan.
pub const UR: Point3D = Vec3::new(1.0, 1.0, 0.0);
/// Bawah-kiri.
pub const DL: Point3D = Vec3::new(-1.0, -1.0, 0.0);
/// Bawah-kanan.
pub const DR: Point3D = Vec3::new(1.0, -1.0, 0.0);

/// Buff default untuk next_to/to_edge (padanan Manim `DEFAULT_MOBJECT_TO_MOBJECT_BUFFER`).
pub const DEFAULT_BUFF: f32 = 0.25;
/// Buff default ke tepi frame (padanan `DEFAULT_EDGE_TO_EDGE_BUFFER`).
pub const DEFAULT_EDGE_BUFF: f32 = 0.5;

// ---------------------------------------------------------------------------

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
