//! ReManim native Node.js bindings (napi-rs).
//!
//! Ekspos subset portable API Rust: geometri bezier, rate functions,
//! kamera 3D, struktur parser math (LaTeX/MathML/matriks), konstanta
//! 3D mobject, probe backend GPU headless (OpenGL/Vulkan), dan evaluator
//! K embedded ("kmini") dari crate program matematika. Scene penuh +
//! raster render + video + foto tetap lewat Rust workspace/CLI (lihat
//! README).

use napi::bindgen_prelude::Result;
use napi::{Error, Status};
use napi_derive::napi;
use remanim_core::{point::Point3D, shapes::circle, three::Camera3D, Vec3};

#[napi]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[napi]
pub fn line_length(x1: f64, y1: f64, z1: f64, x2: f64, y2: f64, z2: f64) -> f64 {
    Vec3::new(x1 as f32, y1 as f32, z1 as f32).distance(Vec3::new(x2 as f32, y2 as f32, z2 as f32))
        as f64
}

#[napi]
pub fn circle_curve_count(radius: f64) -> u32 {
    circle(Point3D::ZERO, radius as f32).num_curves() as u32
}

fn bezier_point(p: [[f64; 3]; 4], t: f64) -> Vec<f64> {
    let u = 1.0 - t;
    let a = u * u * u;
    let b = 3.0 * u * u * t;
    let c = 3.0 * u * t * t;
    let d = t * t * t;
    (0..3)
        .map(|i| a * p[0][i] + b * p[1][i] + c * p[2][i] + d * p[3][i])
        .collect()
}
#[napi]
pub fn cubic_bezier_point(
    p0x: f64,
    p0y: f64,
    p0z: f64,
    p1x: f64,
    p1y: f64,
    p1z: f64,
    p2x: f64,
    p2y: f64,
    p2z: f64,
    p3x: f64,
    p3y: f64,
    p3z: f64,
    t: f64,
) -> Vec<f64> {
    bezier_point(
        [
            [p0x, p0y, p0z],
            [p1x, p1y, p1z],
            [p2x, p2y, p2z],
            [p3x, p3y, p3z],
        ],
        t,
    )
}
#[napi]
pub fn cubic_bezier_tangent(
    p0x: f64,
    p0y: f64,
    p0z: f64,
    p1x: f64,
    p1y: f64,
    p1z: f64,
    p2x: f64,
    p2y: f64,
    p2z: f64,
    p3x: f64,
    p3y: f64,
    p3z: f64,
    t: f64,
) -> Vec<f64> {
    let p = [
        [p0x, p0y, p0z],
        [p1x, p1y, p1z],
        [p2x, p2y, p2z],
        [p3x, p3y, p3z],
    ];
    let u = 1.0 - t;
    (0..3)
        .map(|i| {
            3.0 * u * u * (p[1][i] - p[0][i])
                + 6.0 * u * t * (p[2][i] - p[1][i])
                + 3.0 * t * t * (p[3][i] - p[2][i])
        })
        .collect()
}

mod rate_fn;
mod camera;
mod glyph;
mod gpu_prog;

pub fn napi_err(msg: impl Into<String>) -> Error {
    Error::new(Status::GenericFailure, msg.into())
}

pub use rate_fn::*;
pub use camera::*;
pub use glyph::*;
pub use gpu_prog::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_counts_deterministic() {
        assert_eq!(latex_glyph_count("1+2".into()).unwrap(), 3);
        assert_eq!(latex_glyph_count(r"\frac{1}{2}".into()).unwrap(), 3); // 2 glyph + bar
        assert_eq!(
            latex_glyph_count(r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}".into()).unwrap(),
            6, // 4 cell + 2 paren
        );
        assert!(latex_glyph_count("\\bogus".into()).is_err());
        assert_eq!(
            mathml_glyph_count("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>".into()).unwrap(),
            3
        );
    }

    #[test]
    fn matrix_info_shape() {
        let info = latex_matrix_info(r"\begin{bmatrix} a & b \\ c & d \end{bmatrix}".into())
            .unwrap()
            .unwrap();
        assert_eq!(info, vec![2, 2, 2]); // 2x2 bracket
        assert!(latex_matrix_info("x+1".into()).unwrap().is_none());
    }

    #[test]
    fn lagged_times_match_rust() {
        let times = lagged_start_times(2, 0.5, 1.5).unwrap();
        assert_eq!(times, vec![0.0, 0.5]);
    }
}
