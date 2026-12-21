use napi_derive::napi;
use remanim_core::{point::Point3D, shapes::circle, Vec3};
#[napi]
pub fn version() -> String { env!("CARGO_PKG_VERSION").to_string() }
#[napi]
pub fn line_length(x1: f64, y1: f64, z1: f64, x2: f64, y2: f64, z2: f64) -> f64 {
    Vec3::new(x1 as f32, y1 as f32, z1 as f32).distance(Vec3::new(x2 as f32, y2 as f32, z2 as f32)) as f64
}
#[napi]
pub fn circle_curve_count(radius: f64) -> u32 {
    circle(Point3D::ZERO, radius as f32).num_curves() as u32
}
