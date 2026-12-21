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

/// Padanan `wiggle` Manim: `there_and_back(t) * sin(wiggles * pi * t)`.
/// Osilasi di sekitar path yang naik-lalu-turun — dipakai animasi
/// `Wiggle` untuk getaran.
pub fn wiggle(t: f32, wiggles: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let val = (wiggles * std::f32::consts::PI * t).sin();
    there_and_back(t) * val
}

/// Padanan `there_and_back_with_pause`: naik ke 1, berhenti (pause)
/// sebentar di puncak, lalu turun lagi. `pause_ratio` = porsi durasi
/// yang dipakai untuk pause.
pub fn there_and_back_with_pause(t: f32, pause_ratio: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let a = 2.0 / (1.0 - pause_ratio);
    if t < 0.5 - pause_ratio / 2.0 {
        smooth(a * t)
    } else if t < 0.5 + pause_ratio / 2.0 {
        1.0
    } else {
        smooth(a - a * t)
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
    fn wiggle_oscillates_and_returns_to_zero() {
        // padanan manim: wiggle(t) = there_and_back(t) * sin(wiggles*pi*t)
        assert!((wiggle(0.0, 2.0)).abs() < 1e-6);
        assert!((wiggle(1.0, 2.0)).abs() < 1e-6);
        // puncak positif pertama: t=0.25 -> smooth(0.5)=0.5 * sin(pi/2)=1
        let peak = wiggle(0.25, 2.0);
        assert!((peak - 0.5).abs() < 1e-4, "wiggle(0.25) = {peak}");
        // lembah: t=0.75 -> smooth(0.5)=0.5 * sin(3pi/2)=-1
        let valley = wiggle(0.75, 2.0);
        assert!((valley + 0.5).abs() < 1e-4, "wiggle(0.75) = {valley}");
        // semua nilai dalam [-1, 1]
        for i in 0..=100 {
            let t = i as f32 / 100.0;
            let v = wiggle(t, 3.0);
            assert!(v >= -1.0 && v <= 1.0, "wiggle({t}) = {v} di luar [-1,1]");
        }
    }

    #[test]
    fn there_and_back_with_pause_holds_peak() {
        // pause_ratio 1/3: puncak dipegang dari t=1/3 sampai 2/3
        assert!((there_and_back_with_pause(0.0, 1.0 / 3.0)).abs() < 1e-4);
        assert!((there_and_back_with_pause(1.0, 1.0 / 3.0)).abs() < 1e-4);
        assert!((there_and_back_with_pause(0.5, 1.0 / 3.0) - 1.0).abs() < 1e-4);
        assert!((there_and_back_with_pause(0.4, 1.0 / 3.0) - 1.0).abs() < 1e-4);
        assert!((there_and_back_with_pause(0.6, 1.0 / 3.0) - 1.0).abs() < 1e-4);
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
