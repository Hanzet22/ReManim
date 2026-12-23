//! Sistem 3D — port gabungan `manim.camera.three_d_camera` (CE) dan
//! `manim.mobject.three_dimensions` / `manimGL mobject.three_dimensions` (GL).
//!
//! Konvensi koordinat mengikuti Manim: **x kanan, y atas layar, z ke arah
//! penonton**. Kamera mengorbit `focal_point` secara bola:
//! - [`Camera3D::theta`] — azimuth dalam bidang x-y (0 = kamera di depan,
//!   dari +z); rotasi positif berlawanan jarum jam dilihat dari atas.
//! - [`Camera3D::phi`] — elevasi dari bidang x-z (0 = sejajar layar,
//!   90° = melihat dari atas). Catatan: ManimCE memakai polar angle dari
//!   sumbu z (`phi_ce = 90° - phi_remanim`); konversi diberikan di docs.
//! - Proyeksi bisa **orthographic** atau **perspective** (focal distance).

use crate::bezier::CubicBezier;
use crate::mobject::{Rgba, VMobject};
use crate::point::Point3D;

use std::f32::consts::{FRAC_PI_2, PI};

/// Arah cahaya default (dari arah kamera-atas-kiri) untuk flat shading.
pub const DEFAULT_LIGHT_DIR: Point3D = Point3D::new(-0.5, 0.8, 0.8);

// ---------------------------------------------------------------------------
// Camera3D — padanan ThreeDCamera (CE) / ThreeDCamera (GL)
// ---------------------------------------------------------------------------

/// Kamera 3D orbit dengan proyeksi ortho/perspektif.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera3D {
    /// Azimuth (radian) — 0 = kamera dari depan (+z).
    pub theta: f32,
    /// Elevasi (radian) — 0 = sejajar layar, PI/2 = dari atas.
    pub phi: f32,
    /// Jarak kamera ke focal point (unit scene).
    pub distance: f32,
    /// Focal distance untuk proyeksi perspektif (unit scene).
    pub focal_distance: f32,
    /// Faktor zoom layar.
    pub zoom: f32,
    /// Titik yang dipandang kamera.
    pub focal_point: Point3D,
    /// `true` = proyeksi perspektif; `false` = orthographic.
    pub perspective: bool,
}

impl Default for Camera3D {
    /// Default ala ManimGL 3D scene: azimuth -45°, elevasi 25°.
    fn default() -> Self {
        Self {
            theta: -PI / 4.0,
            phi: 25.0f32.to_radians(),
            distance: 20.0,
            focal_distance: 50.0,
            zoom: 1.0,
            focal_point: Point3D::ZERO,
            perspective: true,
        }
    }
}

impl Camera3D {
    pub fn new() -> Self {
        Self::default()
    }

    /// Kamera orthographic (tanpa distorsi perspektif) — padanan
    /// `ThreeDCamera(perspective=False)`-style tampilan.
    pub fn orthographic() -> Self {
        Self {
            perspective: false,
            ..Self::default()
        }
    }

    /// Posisi kamera di ruang dunia.
    pub fn eye(&self) -> Point3D {
        let (st, ct) = self.theta.sin_cos();
        let (sp, cp) = self.phi.sin_cos();
        self.focal_point + Point3D::new(st * cp, sp, ct * cp) * self.distance
    }

    /// Basis kamera: `(right, up, forward)`.
    /// `forward` = arah pandang (eye -> focal); depth positif = masuk layar.
    fn basis(&self) -> (Point3D, Point3D, Point3D) {
        // Clamp elevasi supaya cross product dengan world-up tidak nol.
        let phi = self.phi.clamp(-1.5533, 1.5533); // ~±89°
        let (st, ct) = self.theta.sin_cos();
        let (sp, cp) = phi.sin_cos();
        let eye = self.focal_point + Point3D::new(st * cp, sp, ct * cp) * self.distance;
        let forward = (self.focal_point - eye).normalize_or_zero();
        let world_up = Point3D::new(0.0, 1.0, 0.0);
        let right = forward.cross(world_up).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        (right, up, forward)
    }

    /// Proyeksikan titik 3D ke layar. Hasil: `(sx, sy, depth)` dengan
    /// `sx, sy` dalam unit scene siap render 2D, `depth` = jarak ke
    /// dalam layar (makin besar makin jauh dari kamera) — dipakai untuk
    /// depth sorting painter's algorithm.
    pub fn project(&self, p: Point3D) -> Point3D {
        let (right, up, forward) = self.basis();
        let d = p - self.focal_point;
        let x_c = d.dot(right);
        let y_c = d.dot(up);
        let depth = d.dot(forward);
        if self.perspective {
            // scale = f / (f + depth): titik jauh mengecil.
            let denom = (self.focal_distance + depth).max(0.05 * self.focal_distance.max(1.0));
            let s = self.focal_distance / denom;
            Point3D::new(x_c * self.zoom * s, y_c * self.zoom * s, depth)
        } else {
            Point3D::new(x_c * self.zoom, y_c * self.zoom, depth)
        }
    }

    /// Padanan `camera.rotate(theta, phi)` — putar kamera.
    pub fn rotate_camera(&mut self, d_theta: f32, d_phi: f32) {
        self.theta += d_theta;
        // batasi elevasi supaya tidak menembus kutub (flip).
        self.phi = (self.phi + d_phi).clamp(-1.5533, 1.5533);
    }

    /// Padanan `zoom(factor)`.
    pub fn zoom_by(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).max(0.01);
    }

    /// Padanan `pan(delta)` — geser titik pandang.
    pub fn pan(&mut self, delta: Point3D) {
        self.focal_point += delta;
    }

    /// Kedalaman satu titik (positif = masuk ke dalam layar) — untuk
    /// depth sorting per mobject / binding.
    pub fn depth_of_point(&self, p: Point3D) -> f32 {
        let (_right, _up, forward) = self.basis();
        (p - self.focal_point).dot(forward)
    }

    /// Kedalaman rata-rata satu VMobject SELURUH FAMILY (parent +
    /// descendants, DFS) — untuk sorting jauh->dekat.
    pub fn mean_depth(&self, v: &VMobject) -> f32 {
        let forward = self.basis().2;
        let mut sum = 0.0f32;
        let mut n = 0usize;
        fn walk(v: &VMobject, focal: Point3D, forward: Point3D, sum: &mut f32, n: &mut usize) {
            for p in v.points() {
                *sum += (p - focal).dot(forward);
                *n += 1;
            }
            for sub in &v.submobjects {
                walk(sub, focal, forward, sum, n);
            }
        }
        walk(v, self.focal_point, forward, &mut sum, &mut n);
        if n == 0 {
            0.0
        } else {
            sum / n as f32
        }
    }
}

// ---------------------------------------------------------------------------
// Depth sorting — painter's algorithm
// ---------------------------------------------------------------------------

/// Urutkan mobjects jauh -> dekat (dipakai sebelum render 3D).
/// Padanan pengurutan z ManimGL; elemen tanpa titik tetap di depan.
pub fn sort_by_depth(vmobjects: &[VMobject], camera: &Camera3D) -> Vec<VMobject> {
    let mut items: Vec<(f32, VMobject)> = vmobjects
        .iter()
        .map(|v| (camera.mean_depth(v), v.clone()))
        .collect();
    // depth besar = jauh = digambar duluan.
    items.sort_by(|a, b| b.0.total_cmp(&a.0));
    items.into_iter().map(|(_, v)| v).collect()
}

// ---------------------------------------------------------------------------
// Flat shading — padanan `Surface` shading CE/GL (versi raster non-GPU)
// ---------------------------------------------------------------------------

/// Warna ter-shading lambert: `ambient + diffuse * max(0, n·l)`.
pub fn shade(base: Rgba, normal: Point3D, light_dir: Point3D, ambient: f32, diffuse: f32) -> Rgba {
    let n = normal.normalize_or_zero();
    let l = light_dir.normalize_or_zero();
    let lam = (n.dot(l)).max(0.0);
    let k = (ambient + diffuse * lam).clamp(0.0, 1.0);
    Rgba::new(base.r * k, base.g * k, base.b * k, base.a)
}

// ---------------------------------------------------------------------------
// Mobjects 3D
// ---------------------------------------------------------------------------

fn quad_vmobject(corners: [Point3D; 4], color: Rgba, stroke_width: f32) -> VMobject {
    let pts = [corners[0], corners[1], corners[2], corners[3], corners[0]];
    let curves: Vec<CubicBezier> = (0..4)
        .map(|i| {
            let a = pts[i];
            let b = pts[i + 1];
            CubicBezier {
                p0: a,
                p1: a.lerp(b, 1.0 / 3.0),
                p2: a.lerp(b, 2.0 / 3.0),
                p3: b,
            }
        })
        .collect();
    let mut v = VMobject::new();
    v.set_from_curves(curves);
    v.fill_color = color;
    v.fill_opacity = 1.0;
    v.stroke_color = color;
    v.stroke_opacity = 1.0;
    v.stroke_width = stroke_width;
    v
}

/// Normal quad dari dua sisi (cross product), guard titik degenerate.
fn quad_normal(corners: [Point3D; 4]) -> Point3D {
    let n = (corners[1] - corners[0]).cross(corners[3] - corners[0]);
    if n.length_squared() < 1e-12 {
        Point3D::ZERO
    } else {
        n.normalize_or_zero()
    }
}

/// Permukaan parametrik — padanan `Surface` (CE) / `ParametricSurface` (GL).
///
/// `f(u, v)` memetakan parameter ke titik 3D. Hasilnya VGroup berisi
/// `res_u * res_v` quad masing-masing dengan warna flat-shaded dari
/// normal permukaan.
pub fn surface(
    f: impl Fn(f32, f32) -> Point3D,
    u_range: (f32, f32),
    v_range: (f32, f32),
    res_u: usize,
    res_v: usize,
    base_color: Rgba,
) -> VMobject {
    let res_u = res_u.max(1);
    let res_v = res_v.max(1);
    let du = (u_range.1 - u_range.0) / res_u as f32;
    let dv = (v_range.1 - v_range.0) / res_v as f32;
    let mut quads = Vec::with_capacity(res_u * res_v);
    for i in 0..res_u {
        for j in 0..res_v {
            let u0 = u_range.0 + i as f32 * du;
            let v0 = v_range.0 + j as f32 * dv;
            let corners = [
                f(u0, v0),
                f(u0 + du, v0),
                f(u0 + du, v0 + dv),
                f(u0, v0 + dv),
            ];
            let n = quad_normal(corners);
            let color = shade(base_color, n, DEFAULT_LIGHT_DIR, 0.35, 0.65);
            quads.push(quad_vmobject(corners, color, 2.0));
        }
    }
    VMobject::vgroup(quads)
}

/// Bola — padanan `Sphere` (CE/GL): permukaan parametrik bola penuh.
pub fn sphere(
    center: Point3D,
    radius: f32,
    res_theta: usize,
    res_phi: usize,
    color: Rgba,
) -> VMobject {
    surface(
        |theta, phi| {
            center
                + Point3D::new(
                    radius * theta.sin() * phi.cos(),
                    radius * theta.cos(),
                    radius * theta.sin() * phi.sin(),
                )
        },
        (0.0, PI),
        (0.0, 2.0 * PI),
        res_theta.max(2),
        res_phi.max(3),
        color,
    )
}

/// Torus — padanan `Torus` (GL): R = radius ring, r = radius tabung.
pub fn torus(
    center: Point3D,
    big_r: f32,
    small_r: f32,
    res_u: usize,
    res_v: usize,
    color: Rgba,
) -> VMobject {
    surface(
        |u, v| {
            center
                + Point3D::new(
                    (big_r + small_r * v.cos()) * u.cos(),
                    small_r * v.sin(),
                    (big_r + small_r * v.cos()) * u.sin(),
                )
        },
        (0.0, 2.0 * PI),
        (0.0, 2.0 * PI),
        res_u.max(3),
        res_v.max(3),
        color,
    )
}

/// Kotak 3D — padanan `Cube`/`Box` (GL) & `Cube` (CE):
/// 6 muka flat-shaded, berpusat di `center`.
pub fn box3d(center: Point3D, w: f32, h: f32, d: f32, color: Rgba) -> VMobject {
    let (hx, hy, hz) = (w / 2.0, h / 2.0, d / 2.0);
    let p = |x: f32, y: f32, z: f32| center + Point3D::new(x, y, z);
    let faces: Vec<([Point3D; 4], Point3D)> = vec![
        // muka +x, -x, +y, -y, +z (depan), -z (belakang)
        (
            [
                p(hx, -hy, -hz),
                p(hx, hy, -hz),
                p(hx, hy, hz),
                p(hx, -hy, hz),
            ],
            Point3D::new(1.0, 0.0, 0.0),
        ),
        (
            [
                p(-hx, -hy, hz),
                p(-hx, hy, hz),
                p(-hx, hy, -hz),
                p(-hx, -hy, -hz),
            ],
            Point3D::new(-1.0, 0.0, 0.0),
        ),
        (
            [
                p(-hx, hy, -hz),
                p(-hx, hy, hz),
                p(hx, hy, hz),
                p(hx, hy, -hz),
            ],
            Point3D::new(0.0, 1.0, 0.0),
        ),
        (
            [
                p(-hx, -hy, hz),
                p(-hx, -hy, -hz),
                p(hx, -hy, -hz),
                p(hx, -hy, hz),
            ],
            Point3D::new(0.0, -1.0, 0.0),
        ),
        (
            [
                p(-hx, -hy, hz),
                p(hx, -hy, hz),
                p(hx, hy, hz),
                p(-hx, hy, hz),
            ],
            Point3D::new(0.0, 0.0, 1.0),
        ),
        (
            [
                p(hx, -hy, -hz),
                p(-hx, -hy, -hz),
                p(-hx, hy, -hz),
                p(hx, hy, -hz),
            ],
            Point3D::new(0.0, 0.0, -1.0),
        ),
    ];
    let faces_v: Vec<VMobject> = faces
        .into_iter()
        .map(|(corners, n)| {
            let c = shade(color, n, DEFAULT_LIGHT_DIR, 0.4, 0.6);
            quad_vmobject(corners, c, 2.0)
        })
        .collect();
    VMobject::vgroup(faces_v)
}

/// Kubus unit (`Cube(side_length)`) = box3d kubik.
pub fn cube(center: Point3D, side: f32, color: Rgba) -> VMobject {
    box3d(center, side, side, side, color)
}

/// Prisma segitiga — padanan `Prism` (GL): segitiga alas & puncak
/// dengan 3 muka samping, berpusat di `center`.
pub fn prism(center: Point3D, side: f32, depth: f32, color: Rgba) -> VMobject {
    let h = side * 0.8660254; // tinggi segitiga sama sisi
    let apex_a = center + Point3D::new(0.0, h * 2.0 / 3.0, depth / 2.0);
    let base_a = center + Point3D::new(-side / 2.0, -h / 3.0, depth / 2.0);
    let base_b = center + Point3D::new(side / 2.0, -h / 3.0, depth / 2.0);
    let (za, zb, zc) = (-depth / 2.0, -depth / 2.0, -depth / 2.0);
    let apex_b = center + Point3D::new(0.0, h * 2.0 / 3.0, zc);
    let base_c = center + Point3D::new(-side / 2.0, -h / 3.0, za);
    let base_d = center + Point3D::new(side / 2.0, -h / 3.0, zb);

    let mut faces = Vec::new();
    // muka depan & belakang (segitiga)
    for tri in [[apex_a, base_a, base_b], [apex_b, base_d, base_c]] {
        let n = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize_or_zero();
        let c = shade(color, n, DEFAULT_LIGHT_DIR, 0.4, 0.6);
        let mut v = VMobject::new();
        v.set_from_curves(vec![
            seg_c(tri[0], tri[1]),
            seg_c(tri[1], tri[2]),
            seg_c(tri[2], tri[0]),
        ]);
        v.fill_color = c;
        v.fill_opacity = 1.0;
        v.stroke_color = c;
        v.stroke_width = 2.0;
        faces.push(v);
    }
    // 3 muka samping (persegi panjang)
    for quad in [
        [apex_a, base_a, base_c, apex_b],
        [base_a, base_b, base_d, base_c],
        [base_b, apex_a, apex_b, base_d],
    ] {
        let c = shade(color, quad_normal(quad), DEFAULT_LIGHT_DIR, 0.4, 0.6);
        faces.push(quad_vmobject(quad, c, 2.0));
    }
    VMobject::vgroup(faces)
}

fn seg_c(a: Point3D, b: Point3D) -> CubicBezier {
    CubicBezier {
        p0: a,
        p1: a.lerp(b, 1.0 / 3.0),
        p2: a.lerp(b, 2.0 / 3.0),
        p3: b,
    }
}

/// Garis 3D — padanan `Line3D` (CE/GL).
pub fn line3d(start: Point3D, end: Point3D, thickness: f32, color: Rgba) -> VMobject {
    let mut v = VMobject::new();
    v.set_from_curves(vec![seg_c(start, end)]);
    v.stroke_color = color;
    v.stroke_width = thickness;
    v.fill_opacity = 0.0;
    v
}

/// Panah 3D — padanan `Arrow3D` (CE/GL): garis + kerucut ujung
/// (4 segitiga flat-shaded). Ukuran kerucut proporsional dengan
/// panjang garis (bukan thickness pixel).
pub fn arrow3d(start: Point3D, end: Point3D, thickness: f32, color: Rgba) -> VMobject {
    let dir = (end - start).normalize_or_zero();
    let tip = end;
    // tip ~8% panjang garis, di-clamp agar tetap terlihat di frame
    let line_len = (end - start).length();
    let tip_len = (line_len * 0.08 + 0.1).clamp(0.15, 0.6);
    let base = end - dir * tip_len;
    // basis kerucut tegak lurus dir
    let any = if dir.x.abs() < 0.9 {
        Point3D::X
    } else {
        Point3D::Y
    };
    let u = dir.cross(any).normalize_or_zero();
    let w = dir.cross(u).normalize_or_zero();
    let rb = tip_len * 0.4;
    let mut group = vec![line3d(start, base, thickness, color)];
    for k in 0..4 {
        let a = (k as f32) * FRAC_PI_2;
        let b = ((k + 1) as f32) * FRAC_PI_2;
        let p1 = base + u * (a.cos() * rb) + w * (a.sin() * rb);
        let p2 = base + u * (b.cos() * rb) + w * (b.sin() * rb);
        let mut tri = VMobject::new();
        tri.set_from_curves(vec![seg_c(p1, tip), seg_c(tip, p2), seg_c(p2, p1)]);
        let n = (tip - p1).cross(p2 - p1).normalize_or_zero();
        let c = shade(color, n, DEFAULT_LIGHT_DIR, 0.45, 0.55);
        tri.fill_color = c;
        tri.fill_opacity = 1.0;
        tri.stroke_color = c;
        tri.stroke_width = 1.5;
        group.push(tri);
    }
    VMobject::vgroup(group)
}

/// Titik 3D — padanan `Dot3D` (CE/GL): bola kecil.
pub fn dot3d(point: Point3D, radius: f32, color: Rgba) -> VMobject {
    sphere(point, radius, 4, 8, color)
}

/// Sumbu 3D — padanan `ThreeDAxes` (CE/GL): 3 panah tegak lurus
/// (x kanan, y atas, z ke penonton) berpusat di origin.
pub fn three_d_axes(x_len: f32, y_len: f32, z_len: f32, thickness: f32) -> VMobject {
    VMobject::vgroup(vec![
        arrow3d(
            Point3D::new(-x_len / 2.0, 0.0, 0.0),
            Point3D::new(x_len / 2.0, 0.0, 0.0),
            thickness,
            Rgba::WHITE,
        ),
        arrow3d(
            Point3D::new(0.0, -y_len / 2.0, 0.0),
            Point3D::new(0.0, y_len / 2.0, 0.0),
            thickness,
            Rgba::WHITE,
        ),
        arrow3d(
            Point3D::new(0.0, 0.0, -z_len / 2.0),
            Point3D::new(0.0, 0.0, z_len / 2.0),
            thickness,
            Rgba::WHITE,
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::point::{FRAME_HEIGHT, FRAME_WIDTH};

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn camera_front_view_identity() {
        // theta=0, phi=0: kamera di +z melihat -z; ortho 1:1
        let mut cam = Camera3D::orthographic();
        cam.theta = 0.0;
        cam.phi = 0.0;
        let p = cam.project(Point3D::new(2.0, 1.0, 0.0));
        assert!(approx(p.x, 2.0) && approx(p.y, 1.0));
        // titik lebih dalam layar -> depth positif
        let deep = cam.project(Point3D::new(0.0, 0.0, -5.0));
        assert!(deep.z > 0.0, "depth jauh harus positif: {}", deep.z);
        let near = cam.project(Point3D::new(0.0, 0.0, 3.0));
        assert!(near.z < 0.0);
    }

    #[test]
    fn perspective_far_objects_smaller() {
        let mut cam = Camera3D::new();
        cam.theta = 0.0;
        cam.phi = 0.0;
        let near = cam.project(Point3D::new(5.0, 0.0, 4.0));
        let far = cam.project(Point3D::new(5.0, 0.0, -4.0));
        assert!(far.x.abs() < near.x.abs(), "objek jauh harus lebih kecil");
        assert!(far.z > near.z);
    }

    #[test]
    fn ortho_ignores_depth_for_size() {
        let mut cam = Camera3D::orthographic();
        cam.theta = 0.0;
        cam.phi = 0.0;
        let a = cam.project(Point3D::new(5.0, 0.0, 0.0));
        let b = cam.project(Point3D::new(5.0, 0.0, -4.0));
        assert!(approx(a.x, b.x));
        assert!(approx(a.y, b.y));
    }

    #[test]
    fn rotate_camera_moves_projection() {
        let mut cam = Camera3D::orthographic();
        cam.phi = 0.0;
        cam.theta = 0.0;
        let before = cam.project(Point3D::new(3.0, 0.0, 0.0));
        cam.rotate_camera(PI / 2.0, 0.0);
        let after = cam.project(Point3D::new(3.0, 0.0, 0.0));
        // rotasi 90°: titik di sumbu x sekarang di tepi layar (dekat 0)
        assert!(after.x.abs() < 0.2, "after = {:?}", after);
        assert!(before.x > 2.0);
    }

    #[test]
    fn zoom_scales_screen() {
        let mut cam = Camera3D::orthographic();
        cam.theta = 0.0;
        cam.phi = 0.0;
        let a = cam.project(Point3D::new(1.0, 0.0, 0.0));
        cam.zoom_by(2.0);
        let b = cam.project(Point3D::new(1.0, 0.0, 0.0));
        assert!(approx(b.x, a.x * 2.0));
        assert!(cam.zoom > 0.0);
    }

    #[test]
    fn elevation_clamped_no_nan() {
        let mut cam = Camera3D::new();
        cam.rotate_camera(0.0, 100.0); // menembus kutub
        let p = cam.project(Point3D::new(1.0, 2.0, 3.0));
        assert!(p.x.is_finite() && p.y.is_finite() && p.z.is_finite());
    }

    #[test]
    fn projected_points_fit_frame() {
        // kamera default harus memproyeksikan adegan skala ~5 ke frame
        let cam = Camera3D::default();
        for p in [
            Point3D::new(-4.0, -3.0, 0.0),
            Point3D::new(4.0, 3.0, 2.0),
            Point3D::new(0.0, 0.0, -8.0),
        ] {
            let q = cam.project(p);
            assert!(q.x.abs() < FRAME_WIDTH / 2.0 + 1.0, "x={}", q.x);
            assert!(q.y.abs() < FRAME_HEIGHT / 2.0 + 1.0, "y={}", q.y);
        }
    }

    #[test]
    fn surface_quad_topology() {
        let s = surface(
            |u, v| Point3D::new(u, v, (u + v).abs() * 0.1),
            (0.0, 1.0),
            (0.0, 1.0),
            4,
            5,
            Rgba::BLUE,
        );
        assert_eq!(s.submobjects.len(), 20, "4x5 = 20 quad");
        for q in &s.submobjects {
            assert_eq!(q.num_curves(), 4);
            assert!(q.fill_opacity > 0.0);
        }
    }

    #[test]
    fn sphere_points_on_radius() {
        let r = 2.0;
        let s = sphere(Point3D::ZERO, r, 8, 16, Rgba::BLUE);
        assert_eq!(s.submobjects.len(), 8 * 16);
        let c0 = &s.submobjects[0];
        for p in c0.points() {
            assert!(
                (p.length() - r).abs() < 0.35,
                "titik quad bola harus dekat radius: len={}",
                p.length()
            );
        }
    }

    #[test]
    fn cube_faces_and_bbox() {
        let side = 3.0;
        let c = cube(Point3D::ZERO, side, Rgba::RED);
        assert_eq!(c.submobjects.len(), 6, "6 muka kubus");
        let (min, max) = c.bounding_box().unwrap();
        assert!(approx(max.x - min.x, side));
        assert!(approx(max.y - min.y, side));
        // ada muka yang lebih terang dari yang lain (shading berbeda)
        let colors: Vec<f32> = c.submobjects.iter().map(|f| f.fill_color.r).collect();
        let mn = colors.iter().cloned().fold(f32::MAX, f32::min);
        let mx = colors.iter().cloned().fold(f32::MIN, f32::max);
        assert!(mx > mn, "shading antar muka harus berbeda");
    }

    #[test]
    fn prism_has_side_and_caps() {
        let pr = prism(Point3D::ZERO, 2.0, 3.0, Rgba::GREEN);
        assert_eq!(pr.submobjects.len(), 5, "2 cap + 3 muka samping");
    }

    #[test]
    fn torus_closed_ring() {
        let t = torus(Point3D::ZERO, 2.0, 0.5, 6, 8, Rgba::BLUE);
        assert_eq!(t.submobjects.len(), 6 * 8);
        // titik torus: jarak dari sumbu ring (y) sekitar big_r ± small_r
        let p = t.submobjects[0].points()[0];
        let ring_dist = (p.x * p.x + p.z * p.z).sqrt();
        assert!(
            (ring_dist - 2.0).abs() < 0.6 && (p.y.abs() - 0.5).abs() < 0.6,
            "torus geometry off: ring={ring_dist} y={}",
            p.y
        );
    }

    #[test]
    fn line3d_and_arrow3d_structure() {
        let l = line3d(
            Point3D::ZERO,
            Point3D::new(0.0, 0.0, 5.0),
            4.0,
            Rgba::YELLOW,
        );
        assert_eq!(l.num_curves(), 1);
        assert_eq!(l.points()[0], Point3D::ZERO);
        assert_eq!(*l.points().last().unwrap(), Point3D::new(0.0, 0.0, 5.0));

        let a = arrow3d(
            Point3D::ZERO,
            Point3D::new(0.0, 0.0, 5.0),
            3.0,
            Rgba::YELLOW,
        );
        assert!(a.submobjects.len() >= 5, "garis + 4 segitiga kerucut");
    }

    #[test]
    fn axes_three_arrows() {
        let ax = three_d_axes(8.0, 6.0, 4.0, 3.0);
        assert_eq!(ax.submobjects.len(), 3);
        for arrow in &ax.submobjects {
            assert!(arrow.submobjects.len() >= 5);
        }
    }

    #[test]
    fn depth_sort_far_first() {
        let cam = Camera3D::orthographic();
        let near = box3d(Point3D::new(0.0, 0.0, 5.0), 1.0, 1.0, 1.0, Rgba::RED);
        let far = box3d(Point3D::new(0.0, 0.0, -5.0), 1.0, 1.0, 1.0, Rgba::BLUE);
        let sorted = sort_by_depth(&[near, far], &cam);
        // yang digambar duluan = jauh (depth besar)
        let first_center = sorted[0].center();
        assert!(first_center.z < 0.0, "far harus di depan urutan gambar");
    }

    #[test]
    fn shade_darkens_when_facing_away() {
        let base = Rgba::WHITE;
        let toward = shade(
            base,
            Point3D::new(0.0, 0.8, 0.8),
            DEFAULT_LIGHT_DIR,
            0.3,
            0.7,
        );
        let away = shade(
            base,
            Point3D::new(0.0, -0.8, -0.8),
            DEFAULT_LIGHT_DIR,
            0.3,
            0.7,
        );
        assert!(toward.r > away.r, "muka ke arah cahaya lebih terang");
        assert!((away.r - 0.3).abs() < 1e-5, "muka menjauh = ambient saja");
    }

    #[test]
    fn dot3d_is_small_sphere() {
        let d = dot3d(Point3D::new(1.0, 2.0, 3.0), 0.15, Rgba::RED);
        assert!(d.submobjects.len() > 10);
        let c = d.center();
        assert!((c - Point3D::new(1.0, 2.0, 3.0)).length() < 0.2);
    }
}
