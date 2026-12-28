//! Bindings kamera 3D, timing LaggedStart, dan counter mobject 3D.
//! (Dipecah dari lib.rs — verbatim.)

use napi::bindgen_prelude::Result;
use napi_derive::napi;
use super::napi_err;
use remanim_core::point::Point3D;
use remanim_core::three::Camera3D;

fn smooth_f64(t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Padanan `there_and_back_with_pause` Manim: naik ke 1, pause di
/// puncak selama `pause_ratio` durasi, lalu turun.
#[napi]
pub fn there_and_back_with_pause(t: f64, pause_ratio: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let pr = pause_ratio.clamp(0.0, 0.9);
    let a = 2.0 / (1.0 - pr);
    if t < 0.5 - pr / 2.0 {
        smooth_f64(a * t)
    } else if t < 0.5 + pr / 2.0 {
        1.0
    } else {
        smooth_f64(a - a * t)
    }
}

/// Waktu mulai (detik) tiap sub-animasi `LaggedStart`: entry i mulai di
/// `i * lag_ratio * sub_duration`. Total = `sub * (1 + (n-1) * lag)`.
#[napi]
pub fn lagged_start_times(count: i32, lag_ratio: f64, run_time: f64) -> Result<Vec<f64>> {
    if count < 0 {
        return Err(napi_err("count tidak boleh negatif"));
    }
    let n = count as usize;
    let lag = lag_ratio.clamp(0.0, 1.0);
    if n == 0 {
        return Ok(vec![]);
    }
    if n == 1 {
        return Ok(vec![0.0]);
    }
    let sub = run_time.max(0.0) / (1.0 + (n as f64 - 1.0) * lag);
    Ok((0..n).map(|i| i as f64 * lag * sub).collect())
}

/// Proyeksikan satu titik 3D lewat kamera orbit (padanan
/// `Camera3D.project`). Mengembalikan `[sx, sy, depth]` — sx/sy unit
/// scene siap render, depth = jarak ke dalam layar.
#[napi]
pub fn camera_project(
    theta: f64,
    phi: f64,
    distance: f64,
    focal_distance: f64,
    zoom: f64,
    perspective: bool,
    x: f64,
    y: f64,
    z: f64,
) -> Vec<f64> {
    let cam = Camera3D {
        theta: theta as f32,
        phi: phi as f32,
        distance: distance.max(1e-3) as f32,
        focal_distance: focal_distance.max(1e-3) as f32,
        zoom: zoom.max(1e-3) as f32,
        focal_point: Point3D::ZERO,
        perspective,
    };
    let q = cam.project(Point3D::new(x as f32, y as f32, z as f32));
    vec![q.x as f64, q.y as f64, q.z as f64]
}

/// Kedalaman rata-rata untuk depth sorting painter's algorithm —
/// urutkan mobjects dari depth TERBESAR (paling jauh) ke terkecil.
#[napi]
pub fn camera_depth(theta: f64, phi: f64, distance: f64, x: f64, y: f64, z: f64) -> f64 {
    let cam = Camera3D {
        theta: theta as f32,
        phi: phi as f32,
        distance: distance.max(1e-3) as f32,
        ..Camera3D::default()
    };
    cam.depth_of_point(Point3D::new(x as f32, y as f32, z as f32)) as f64
}

/// Jumlah quad permukaan parametrik (Surface): res_u * res_v.
#[napi]
pub fn surface_quad_count(res_u: i32, res_v: i32) -> u32 {
    ((res_u.max(1) as u64) * (res_v.max(1) as u64)) as u32
}

/// Jumlah quad bola: res_theta * res_phi.
#[napi]
pub fn sphere_quad_count(res_theta: i32, res_phi: i32) -> u32 {
    ((res_theta.max(2) as u64) * (res_phi.max(3) as u64)) as u32
}

/// Jumlah quad torus: res_u * res_v.
#[napi]
pub fn torus_quad_count(res_u: i32, res_v: i32) -> u32 {
    ((res_u.max(3) as u64) * (res_v.max(3) as u64)) as u32
}

/// Jumlah muka kubus: selalu 6.
#[napi]
pub fn cube_face_count() -> u32 {
    6
}

/// Jumlah kurva setelah align (morph helper): max(a, b).
#[napi]
pub fn align_curve_count(curves_a: i32, curves_b: i32) -> u32 {
    (curves_a.max(curves_b).max(1)) as u32
}
