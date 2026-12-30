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

    /// Alias panjang [`ValueTracker::get`] — nama persis Manim
    /// (`get_value()`).
    pub fn get_value(&self) -> f32 {
        self.value
    }

    /// Set nilai langsung (padanan `set_value()`).
    pub fn set(&mut self, value: f32) -> &mut Self {
        self.value = value;
        self
    }

    /// Alias [`ValueTracker::set`] — nama persis Manim (`set_value()`).
    pub fn set_value(&mut self, value: f32) -> &mut Self {
        self.set(value)
    }

    /// Tambah nilai sebesar `delta` (padanan `increment_value()`).
    /// Chainable.
    pub fn increment(&mut self, delta: f32) -> &mut Self {
        self.value += delta;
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

    /// Interpolasi menuju nilai tracker `other` sebesar `alpha` —
    /// padanan `interpolate(mobject1, mobject2, alpha)` Manim pada
    /// ValueTracker: satu-satunya state (nilai) di-blend linier.
    /// `alpha` tidak di-clamp. Chainable.
    pub fn interpolate(&mut self, other: &ValueTracker, alpha: f32) -> &mut Self {
        self.value += (other.value - self.value) * alpha;
        self
    }

    /// Tracker baru berisi hasil lerp nilai `a` -> `b` sebesar `alpha`
    /// (padanan `interpolate(a, b, alpha)` Manim). `alpha` tidak
    /// di-clamp; tracker `a` dan `b` tidak berubah.
    pub fn lerp_between(a: &ValueTracker, b: &ValueTracker, alpha: f32) -> ValueTracker {
        ValueTracker::new(a.value + (b.value - a.value) * alpha)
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

    #[test]
    fn get_value_and_set_value_aliases() {
        let mut t = ValueTracker::new(1.5);
        assert!(approx(t.get_value(), 1.5));
        t.set_value(-3.0);
        assert!(approx(t.get_value(), -3.0) && approx(t.get(), -3.0));
    }

    #[test]
    fn increment_adds_delta() {
        let mut t = ValueTracker::new(5.0);
        t.increment(2.5).increment(-1.0);
        assert!(approx(t.get(), 6.5));
    }

    #[test]
    fn interpolate_blends_toward_other_tracker() {
        let mut a = ValueTracker::new(0.0);
        let b = ValueTracker::new(100.0);
        a.interpolate(&b, 0.5);
        assert!(approx(a.get(), 50.0));
        // alpha 1: tepat nilai other
        a.interpolate(&b, 1.0);
        assert!(approx(a.get(), 100.0));
        // alpha 0: tidak berubah
        a.interpolate(&ValueTracker::new(-50.0), 0.0);
        assert!(approx(a.get(), 100.0));
        // setara animate_to(other.get(), alpha)
        let mut c = ValueTracker::new(10.0);
        let d = ValueTracker::new(20.0);
        c.interpolate(&d, 0.25);
        assert!(approx(c.get(), 12.5));
    }

    #[test]
    fn lerp_between_leaves_sources_untouched() {
        let a = ValueTracker::new(2.0);
        let b = ValueTracker::new(6.0);
        let m = ValueTracker::lerp_between(&a, &b, 0.5);
        assert!(approx(m.get(), 4.0));
        assert!(approx(a.get(), 2.0) && approx(b.get(), 6.0));
        // ekstrapolasi di luar [0, 1] (padanan Manim, tanpa clamp)
        let over = ValueTracker::lerp_between(&a, &b, 2.0);
        assert!(approx(over.get(), 10.0));
        let under = ValueTracker::lerp_between(&a, &b, -1.0);
        assert!(approx(under.get(), -2.0));
    }
}
