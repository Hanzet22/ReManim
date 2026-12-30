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
use remanim_core::point::Point3D;

use crate::camera::{SceneCamera, PHI_LIMIT};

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

/// Padanan pemakaian [`ValueTracker`] untuk menggerakkan kamera (Manim:
/// `tracker = ValueTracker(theta)` + updater yang mengubah
/// `self.camera` tiap frame).
///
/// Catatan integrasi: trait [`Updater`] hanya menerima `&mut [VMobject]`
/// (`update_mobjects`) — state kamera scene tidak dilewatkan registry —
/// sehingga tracker ini **tidak** diimplementasikan sebagai `Updater`
/// dan tidak bisa dipasang lewat `Scene::add_updater`; integrasi otomatis
/// ke pipeline frame `Scene` butuh perubahan scene.rs (di luar cakupan).
/// Pemakaian manual per-frame oleh driver render:
///
/// ```ignore
/// tracker.interpolate_to(target, alpha);   // atau set_theta
/// scene.set_camera(tracker.camera());      // sebelum render_frame
/// ```
pub struct CameraTracker {
    /// Tracker theta (radian) — sumber nilai animasi kamera.
    pub theta: ValueTracker,
    /// Elevasi kamera (radian); hasil [`CameraTracker::camera`] selalu
    /// di-clamp ±[`crate::camera::PHI_LIMIT`] (±89°).
    pub phi: f32,
    /// Faktor zoom viewport.
    pub zoom: f32,
    /// Titik scene di tengah viewport (padanan pan kamera scene).
    pub pan: Point3D,
}

impl CameraTracker {
    /// Tracker kamera depan dengan theta awal `theta` (radian).
    pub fn new(theta: f64) -> Self {
        Self {
            theta: ValueTracker::new(theta),
            phi: 0.0,
            zoom: 1.0,
            pan: Point3D::ZERO,
        }
    }

    /// Nilai theta tracker (radian).
    pub fn get_theta(&self) -> f64 {
        self.theta.get()
    }

    /// Set theta langsung (radian).
    pub fn set_theta(&mut self, theta: f64) {
        self.theta.set(theta);
    }

    /// Interpolasi theta menuju `target` dengan faktor `alpha`
    /// (delegasi [`ValueTracker::interpolate_to`]).
    pub fn interpolate_to(&mut self, target: f64, alpha: f64) {
        self.theta.interpolate_to(target, alpha);
    }

    /// State kamera scene dari nilai tracker saat ini — theta dari
    /// tracker, phi di-clamp ±89°, zoom/pan apa adanya.
    pub fn camera(&self) -> SceneCamera {
        SceneCamera {
            zoom: self.zoom,
            pan: self.pan,
            theta: self.theta.get() as f32,
            phi: self.phi.clamp(-PHI_LIMIT, PHI_LIMIT),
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
    fn camera_tracker_binds_theta_to_camera() {
        let mut tr = CameraTracker::new(0.5);
        assert!((tr.camera().theta - 0.5).abs() < 1e-6, "theta awal");
        tr.set_theta(1.5);
        assert!((tr.get_theta() - 1.5).abs() < 1e-9, "set_theta");
        tr.interpolate_to(std::f64::consts::TAU, 0.5);
        let expected = 1.5 + (std::f64::consts::TAU - 1.5) * 0.5;
        assert!((tr.get_theta() - expected).abs() < 1e-9, "interpolate_to");
        assert!(
            (tr.camera().theta as f64 - expected).abs() < 1e-6,
            "camera pakai tracker"
        );
        // phi di-clamp ke ±89° pada hasil camera()
        tr.phi = 2.0;
        assert!(
            (tr.camera().phi - crate::camera::PHI_LIMIT).abs() < 1e-6,
            "phi clamp"
        );
        // zoom/pan diteruskan apa adanya
        tr.phi = 0.2;
        tr.zoom = 3.0;
        tr.pan = Point3D::new(1.0, -2.0, 0.0);
        let cam = tr.camera();
        assert!((cam.zoom - 3.0).abs() < 1e-6, "zoom");
        assert!(
            (cam.pan.x - 1.0).abs() < 1e-6 && (cam.pan.y + 2.0).abs() < 1e-6,
            "pan"
        );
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
