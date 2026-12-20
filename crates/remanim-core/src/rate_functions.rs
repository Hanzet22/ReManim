//! Rate functions — padanan `manim.utils.rate_functions`.
//!
//! Semua fungsi menerima `t` (0.0..1.0) dan mengembalikan progress.
//! Konvensi Manim: pada t=1 hasilnya 1.0.

/// Linear.
pub fn linear(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

/// Default Manim: `smooth` (polynomial smoothstep).
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let s = 1.0 - t;
    1.0 - s * s * (3.0 - 2.0 * s)
}

/// Ease-in-out quadratic.
pub fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

/// Ease-out cubic.
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Padanan `there_and_back`: naik ke 1 lalu kembali ke 0.
pub fn there_and_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c = 2.0 * t.min(1.0 - t);
    smooth(c)
}

/// Padanan `rush_into`: cepat di awal, lambat di akhir
/// (manim: `rush_into(t) = 1 - rush_from(1-t) = t*t`).
pub fn rush_into(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t
}

/// Padanan `rush_from`: lambat di awal, cepat di akhir.
pub fn rush_from(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(2)
}

/// Padanan `squish_rate_func`: bungkus rate function lain pada
/// rentang [a, b] dari durasi.
pub fn squish(f: fn(f32) -> f32, a: f32, b: f32) -> impl Fn(f32) -> f32 {
    move |t| {
        let t = t.clamp(0.0, 1.0);
        if t < a || t > b {
            return if t < a { 0.0 } else { 1.0 };
        }
        let local = (t - a) / (b - a);
        f(local)
    }
}

/// Padanan `running_start` (simplified).
pub fn running_start(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    // kurva ease-in yang melewati sedikit overshoot di awal
    let base = rush_from(t);
    base + 0.1 * (std::f32::consts::PI * t).sin() * (1.0 - t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn endpoints() {
        // catatan: there_and_back TIDAK masuk loop ini karena
        // padanan manim mengembalikan 0 di t=1.
        for f in [linear, smooth, ease_in_out, ease_out_cubic, rush_into, rush_from] {
            assert!(approx(f(0.0), 0.0), "{:?}", f as usize);
            assert!(approx(f(1.0), 1.0), "f(1) harus 1");
        }
        // there_and_back: 0 -> 1 (di t=0.5) -> 0
        assert!(approx(there_and_back(0.0), 0.0));
        assert!(approx(there_and_back(0.5), 1.0));
        assert!(approx(there_and_back(1.0), 0.0));
    }

    #[test]
    fn squish_works() {
        let sq = squish(smooth, 0.3, 0.7);
        assert!(approx(sq(0.0), 0.0));
        assert!(approx(sq(0.3), 0.0));
        assert!(approx(sq(0.7), 1.0));
        assert!(approx(sq(1.0), 1.0));
    }
}
