//! Bindings rate functions (linear..wiggle).
//! (Dipecah dari lib.rs — verbatim.)

use napi_derive::napi;

fn unit(t: f64) -> f64 {
    t.clamp(0.0, 1.0)
}

#[napi]
pub fn linear(t: f64) -> f64 {
    unit(t)
}
#[napi]
pub fn smooth(t: f64) -> f64 {
    let x = unit(t);
    x * x * (3.0 - 2.0 * x)
}
#[napi]
pub fn ease_in_out(t: f64) -> f64 {
    let x = unit(t);
    if x < 0.5 {
        2.0 * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(2) / 2.0
    }
}
#[napi]
pub fn ease_out_cubic(t: f64) -> f64 {
    let x = unit(t);
    1.0 - (1.0 - x).powi(3)
}
#[napi]
pub fn there_and_back(t: f64) -> f64 {
    let x = unit(t);
    smooth(2.0 * x.min(1.0 - x))
}
#[napi]
pub fn rush_into(t: f64) -> f64 {
    let x = unit(t);
    x * x
}
#[napi]
pub fn rush_from(t: f64) -> f64 {
    let x = unit(t);
    1.0 - (1.0 - x).powi(2)
}
#[napi]
pub fn wiggle(t: f64, wiggles: f64) -> f64 {
    let x = unit(t);
    there_and_back(x) * (wiggles * std::f64::consts::PI * x).sin()
}
