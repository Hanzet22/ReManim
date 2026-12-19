//! Rate functions — padanan `manim.utils.rate_functions`.
//!
//! Semua fungsi menerima `t` (0.0..1.0) dan mengembalikan progress.
//! Konvensi Manim: pada t=1 hasilnya 1.0.

/// Linear.
pub fn linear(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

/// Default Manim: `smooth` (smoothstep higer-order).
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    // Padanan: (1 - cos(pi*t)) / 2 dipadankan dengan polynomial Manim
    // s = 1 - t; return s*s*(3 - 2*s) versi cubic hermite
    let s = 1.0 - t;
    1.0 - s * s * (3.0 - 2.0 * s)
}

/// Ease-in-out quadratic.
pub fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 2.0 * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(2) / 2.0 }
}

/// Ease-out cubic (padanan `ease_out_cubic`).
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Padanan `there_and_back`: naik lalu kembali ke 0.
pub fn there_and_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c = (t * 2.0).min(1.0);
    let back = if t > 0.5 { (2.0 - 2.0 * t).abs() } else { 0.0 };
    smooth(c) * (1.0 - back * back)
}

/// Padanan `rush_into`: cepat di awal, lambat di akhir.
pub fn rush_into(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    2.0 * t * t
}

/// Padanan `rush_from`: lambat di awal, cepat di akhir.
pub fn rush_from(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(2)
}

/// Padanan `double_smooth`.
pub fn wiggle(_t: f32) -> f32 {
    // placeholder — implementasi penuh menyusul
    0.0
}
