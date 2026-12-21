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

fn bezier_point(p: [[f64; 3]; 4], t: f64) -> Vec<f64> {
    let u=1.0-t; let a=u*u*u; let b=3.0*u*u*t; let c=3.0*u*t*t; let d=t*t*t;
    (0..3).map(|i| a*p[0][i]+b*p[1][i]+c*p[2][i]+d*p[3][i]).collect()
}
#[napi]
pub fn cubic_bezier_point(
    p0x:f64,p0y:f64,p0z:f64,p1x:f64,p1y:f64,p1z:f64,
    p2x:f64,p2y:f64,p2z:f64,p3x:f64,p3y:f64,p3z:f64,t:f64
) -> Vec<f64> {
    bezier_point([[p0x,p0y,p0z],[p1x,p1y,p1z],[p2x,p2y,p2z],[p3x,p3y,p3z]],t)
}
#[napi]
pub fn cubic_bezier_tangent(
    p0x:f64,p0y:f64,p0z:f64,p1x:f64,p1y:f64,p1z:f64,
    p2x:f64,p2y:f64,p2z:f64,p3x:f64,p3y:f64,p3z:f64,t:f64
) -> Vec<f64> {
    let p=[[p0x,p0y,p0z],[p1x,p1y,p1z],[p2x,p2y,p2z],[p3x,p3y,p3z]];
    let u=1.0-t;
    (0..3).map(|i| 3.0*u*u*(p[1][i]-p[0][i])+6.0*u*t*(p[2][i]-p[1][i])+3.0*t*t*(p[3][i]-p[2][i])).collect()
}
fn unit(t:f64)->f64 { t.clamp(0.0,1.0) }
#[napi] pub fn linear(t:f64)->f64 { unit(t) }
#[napi] pub fn smooth(t:f64)->f64 { let x=unit(t); x*x*(3.0-2.0*x) }
#[napi] pub fn ease_in_out(t:f64)->f64 { let x=unit(t); if x<0.5 {2.0*x*x} else {1.0-(-2.0*x+2.0).powi(2)/2.0} }
#[napi] pub fn ease_out_cubic(t:f64)->f64 { let x=unit(t); 1.0-(1.0-x).powi(3) }
#[napi] pub fn there_and_back(t:f64)->f64 { let x=unit(t); smooth(2.0*x.min(1.0-x)) }
#[napi] pub fn rush_into(t:f64)->f64 { let x=unit(t); x*x }
#[napi] pub fn rush_from(t:f64)->f64 { let x=unit(t); 1.0-(1.0-x).powi(2) }
#[napi] pub fn wiggle(t:f64, wiggles:f64)->f64 {
    let x=unit(t); there_and_back(x)*(wiggles*std::f64::consts::PI*x).sin()
}
