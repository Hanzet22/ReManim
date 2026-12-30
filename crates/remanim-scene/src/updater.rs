//! Sistem updater — padanan `Mobject.add_updater` / `always_redraw`
//! (ManimCE) di level scene.
//!
//! Model eksekusi:
//! - [`ValueTracker`] menyimpan satu angka `f64` (padanan
//!   `ValueTracker` Manim) yang bisa diinterpolasi menuju target.
//! - [`Updater`] dipanggil tiap frame: [`Updater::update`] untuk tick
//!   logika internal (kembalikan `false` = updater berhenti, padanan
//!   self-removal), [`Updater::update_mobjects`] untuk menggeser /
//!   mengganti mobjects scene sebelum frame dirender.
//! - Registry updaters disimpan di [`crate::scene::Scene`] dan
//!   dijalankan oleh `Scene::update_updaters` / `Scene::frame_at_time`.

use remanim_core::mobject::VMobject;

/// Padanan `ValueTracker` Manim: tracker satu nilai (dipakai updater
/// untuk menyimpan state numerik antar frame).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ValueTracker {
    pub value: f64,
}

impl ValueTracker {
    pub fn new(value: f64) -> Self {
        Self { value }
    }

    pub fn get(&self) -> f64 {
        self.value
    }

    pub fn set(&mut self, value: f64) {
        self.value = value;
    }

    /// Interpolasi linier menuju `target` dengan faktor `alpha`
    /// (padanan `interpolate_value`): `value += (target - value) * alpha`.
    /// `alpha = 1.0` melompat langsung ke target.
    pub fn interpolate_to(&mut self, target: f64, alpha: f64) {
        self.value += (target - self.value) * alpha;
    }
}

/// Trait updater ala ManimCE. Dipanggil tiap frame oleh registry di
/// [`crate::scene::Scene`].
pub trait Updater {
    /// Tick logika internal (padanan `update(dt)` Manim). `dt` = delta
    /// waktu frame (detik), `alpha` = progress frame ternormalisasi
    /// (0..1 sepanjang timeline queue). Kembalikan `false` untuk
    /// menghentikan updater (dihapus otomatis dari registry).
    fn update(&mut self, dt: f64, alpha: f64) -> bool;

    /// Ubah mobjects scene sebelum frame dirender (padanan updater yang
    /// memodifikasi mobject). Default: tidak menyentuh apa pun.
    fn update_mobjects(&mut self, _mobjects: &mut [VMobject], _dt: f64, _alpha: f64) {}
}

/// Updater yang regenerate satu mobject scene setiap frame dari
/// closure — padanan `always_redraw(func)` Manim. Target slot ditentukan
/// lewat [`RedrawUpdater::at`]; tanpa `.at(index)` updater tidak
/// menyentuh mobjects apa pun.
pub struct RedrawUpdater {
    index: Option<usize>,
    f: Box<dyn FnMut(f64) -> VMobject>,
}

impl RedrawUpdater {
    /// Ikat updater ke slot mobject `index` di scene.
    pub fn at(mut self, index: usize) -> Self {
        self.index = Some(index);
        self
    }
}

/// Padanan `always_redraw(func)`: builder updater yang membangun ulang
/// mobject tiap frame dari `f(alpha)`.
pub fn always_redraw(f: impl Fn(f64) -> VMobject + 'static) -> RedrawUpdater {
    RedrawUpdater {
        index: None,
        f: Box::new(f),
    }
}

impl Updater for RedrawUpdater {
    fn update(&mut self, _dt: f64, _alpha: f64) -> bool {
        true
    }

    fn update_mobjects(&mut self, mobjects: &mut [VMobject], _dt: f64, alpha: f64) {
        if let Some(i) = self.index {
            if i < mobjects.len() {
                mobjects[i] = (self.f)(alpha);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use remanim_core::point::Point3D;
    use remanim_core::shapes::{circle, square};

    #[test]
    fn tracker_get_set() {
        let mut t = ValueTracker::new(1.5);
        assert!((t.get() - 1.5).abs() < 1e-9);
        t.set(4.0);
        assert!((t.get() - 4.0).abs() < 1e-9);
    }

    #[test]
    fn tracker_interpolate_to() {
        let mut t = ValueTracker::new(0.0);
        t.interpolate_to(10.0, 0.5);
        assert!((t.get() - 5.0).abs() < 1e-9);
        t.interpolate_to(10.0, 0.5);
        assert!((t.get() - 7.5).abs() < 1e-9);
        t.interpolate_to(10.0, 1.0);
        assert!((t.get() - 10.0).abs() < 1e-9);
    }

    /// Updater yang menggeser mobject pertama ke kanan.
    struct Mover {
        speed: f64,
    }
    impl Updater for Mover {
        fn update(&mut self, _dt: f64, _alpha: f64) -> bool {
            true
        }
        fn update_mobjects(&mut self, mobjects: &mut [VMobject], dt: f64, _alpha: f64) {
            if let Some(m) = mobjects.first_mut() {
                let d = (dt * self.speed) as f32;
                m.shift(Point3D::new(d, 0.0, 0.0));
            }
        }
    }

    /// Updater yang berhenti setelah `n` panggilan.
    struct Countdown {
        remaining: usize,
    }
    impl Updater for Countdown {
        fn update(&mut self, _dt: f64, _alpha: f64) -> bool {
            if self.remaining == 0 {
                return false;
            }
            self.remaining -= 1;
            true
        }
    }

    #[test]
    fn updater_called_each_frame_with_correct_args() {
        // Scene::update_updaters memanggil update(dt, alpha) tiap tick;
        // verifikasi lewat side effect updater yang menggeser mobject
        // sebesar dt * speed setiap panggilan.
        let mut scene = crate::scene::Scene::new();
        scene.add(square(1.0));
        scene.add_updater(Mover { speed: 10.0 });
        scene.update_updaters(0.016, 0.75);
        scene.update_updaters(0.032, 0.9);
        // dua panggilan: total shift = (0.016 + 0.032) * 10 = 0.48
        let x = scene.mobjects[0].center().x;
        assert!((x - 0.48).abs() < 1e-4, "total shift = {x}");
    }

    #[test]
    fn updater_false_stops_itself() {
        let mut scene = crate::scene::Scene::new();
        scene.add(square(1.0));
        scene.add_updater(Countdown { remaining: 2 });
        assert_eq!(scene.num_updaters(), 1);
        scene.update_updaters(0.1, 0.0); // remaining 1
        assert_eq!(scene.num_updaters(), 1);
        scene.update_updaters(0.1, 0.0); // remaining 0
        assert_eq!(scene.num_updaters(), 1);
        scene.update_updaters(0.1, 0.0); // update -> false -> dihapus
        assert_eq!(scene.num_updaters(), 0, "updater berhenti sendiri");
    }

    #[test]
    fn remove_updater_stops() {
        let mut scene = crate::scene::Scene::new();
        scene.add(square(1.0));
        scene.add_updater(Mover { speed: 100.0 });
        assert!(scene.remove_updater(0), "remove sukses");
        assert!(!scene.remove_updater(0), "index habis");
        let before = scene.mobjects[0].center().x;
        scene.update_updaters(0.5, 0.0);
        let after = scene.mobjects[0].center().x;
        assert!((before - after).abs() < 1e-9, "mobject tak digeser lagi");
    }

    #[test]
    fn clear_updaters_empties_registry() {
        let mut scene = crate::scene::Scene::new();
        scene.add_updater(Mover { speed: 1.0 });
        scene.add_updater(Countdown { remaining: 5 });
        scene.clear_updaters();
        assert_eq!(scene.num_updaters(), 0);
    }

    #[test]
    fn always_redraw_replaces_target_slot() {
        let mut scene = crate::scene::Scene::new();
        scene.add(square(1.0)); // slot 0
        scene.add(square(1.0)); // slot 1 tak tersentuh
        scene.add_updater(always_redraw(|alpha| {
            let mut c = circle(Point3D::ZERO, 1.0 + alpha as f32);
            c.move_to(Point3D::new(alpha as f32, 0.0, 0.0));
            c
        })
        .at(0));
        scene.update_updaters(0.0, 0.5);
        assert_eq!(scene.mobjects[0].num_curves(), 8, "slot 0 jadi circle");
        assert!((scene.mobjects[0].center().x - 0.5).abs() < 1e-4);
        assert_eq!(scene.mobjects[1].num_curves(), 4, "slot 1 tetap square");
    }

    #[test]
    fn always_redraw_without_index_is_noop() {
        let mut scene = crate::scene::Scene::new();
        scene.add(square(1.0));
        scene.add_updater(always_redraw(|_| circle(Point3D::ZERO, 1.0)));
        scene.update_updaters(0.0, 1.0);
        assert_eq!(scene.mobjects[0].num_curves(), 4, "tanpa .at() tak mengubah");
    }

    #[test]
    fn frame_at_time_runs_updaters_before_frame() {
        // updater menggeser mobject per frame; frame yang dibangun
        // sesudahnya harus sudah memuat pergeseran itu.
        let mut scene = crate::scene::Scene::new();
        scene.add(square(1.0));
        scene.add_updater(Mover { speed: 10.0 });
        let frame = scene.frame_at_time(0.5, 0.033);
        let shifted = scene.mobjects[0].center().x;
        assert!((shifted - 0.33).abs() < 1e-4, "scene digeser: {shifted}");
        assert!(
            (frame.mobjects[0].center().x - shifted).abs() < 1e-4,
            "frame pakai state sesudah updater"
        );
    }
}
