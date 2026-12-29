//! ValueTracker — padanan `manim.mobject.value_tracker.ValueTracker`.
//!
//! Penyimpan nilai numerik untuk menganimasikan parameter (mis. sudut,
//! faktor skala) secara imperatif: scene membaca [`ValueTracker::get`]
//! tiap frame dan mendorong interpolasi via [`ValueTracker::animate_to`].

/// Pelacak nilai skalar. Padanan `ValueTracker` Manim: nilai bisa
/// di-set langsung atau dianimasikan menuju target dengan alpha
/// interpolasi (linier, tidak di-clamp — alpha 0 = tetap, 1 = tepat
/// target, > 1 = ekstrapolasi).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueTracker {
    value: f32,
}

impl ValueTracker {
    /// Tracker baru dengan nilai awal.
    pub fn new(initial: f32) -> Self {
        Self { value: initial }
    }

    /// Nilai saat ini (padanan `get_value()`).
    pub fn get(&self) -> f32 {
        self.value
    }

    /// Set nilai langsung (padanan `set_value()`).
    pub fn set(&mut self, value: f32) -> &mut Self {
        self.value = value;
        self
    }

    /// Interpolasi menuju `target` sebesar `alpha`:
    /// `value <- value + (target - value) * alpha`.
    /// `alpha` tidak di-clamp (konsisten dengan `interpolate` Manim).
    /// Mengembalikan `&mut self` agar bisa di-chain.
    pub fn animate_to(&mut self, target: f32, alpha: f32) -> &mut Self {
        self.value += (target - self.value) * alpha;
        self
    }
}

impl Default for ValueTracker {
    fn default() -> Self {
        Self { value: 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn get_set_roundtrip() {
        let mut t = ValueTracker::new(5.0);
        assert!(approx(t.get(), 5.0));
        t.set(-2.5);
        assert!(approx(t.get(), -2.5));
        // chainable
        t.set(1.0).set(2.0);
        assert!(approx(t.get(), 2.0));
    }

    #[test]
    fn default_is_zero() {
        let t = ValueTracker::default();
        assert!(approx(t.get(), 0.0));
    }

    #[test]
    fn animate_to_halfway() {
        let mut t = ValueTracker::new(100.0);
        t.animate_to(200.0, 0.5);
        assert!(approx(t.get(), 150.0));
    }

    #[test]
    fn animate_to_exact_at_alpha_one() {
        let mut t = ValueTracker::new(3.0);
        t.animate_to(9.0, 1.0);
        assert!(approx(t.get(), 9.0));
        // alpha 0: tidak berubah
        t.animate_to(-100.0, 0.0);
        assert!(approx(t.get(), 9.0));
    }

    #[test]
    fn animate_to_accumulates_over_frames() {
        // 10 frame alpha 0.1 mendekati target (konvergen, belum tepat)
        let mut t = ValueTracker::new(0.0);
        for _ in 0..10 {
            t.animate_to(1.0, 0.1);
        }
        let v = t.get();
        assert!(v > 0.6 && v < 1.0, "v={v}");
        // konvergen eksponensial: 100 frame -> sisa 0.9^100 ~ 2.7e-5
        for _ in 0..90 {
            t.animate_to(1.0, 0.1);
        }
        assert!((t.get() - 1.0).abs() < 1e-3);
    }

    #[test]
    fn animate_to_extrapolates_beyond_target() {
        // alpha > 1: ekstrapolasi (konsisten dengan interpolate Manim)
        let mut t = ValueTracker::new(100.0);
        t.animate_to(200.0, 2.0);
        assert!(approx(t.get(), 300.0));
    }

    #[test]
    fn animate_to_downward_and_negative() {
        let mut t = ValueTracker::new(10.0);
        t.animate_to(-10.0, 0.25);
        assert!(approx(t.get(), 5.0));
    }
}
