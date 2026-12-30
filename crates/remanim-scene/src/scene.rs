//! Scene — padanan `manim.scene.scene.Scene` (CE) dan
//! `InteractiveScene` (GL), plus registry updater ala ManimCE.

use remanim_core::mobject::VMobject;

use crate::animation::{
    build_frame, build_frame_mobjects, compile_timeline, Animation, FrameState, RateFn,
};
use crate::camera::SceneCamera;
use crate::updater::Updater;

/// Scene berisi mobjects yang tampil + urutan animasi.
#[derive(Default)]
pub struct Scene {
    /// Padanan `self.mobjects`.
    pub mobjects: Vec<VMobject>,
    /// Queue animasi dari `play()`.
    animations: Vec<Animation>,
    /// Registry updater (dipanggil tiap frame build).
    updaters: Vec<Box<dyn Updater>>,
    /// Kamera dasar (sebelum interpolasi `MoveCamera`).
    camera: SceneCamera,
}

impl Clone for Scene {
    fn clone(&self) -> Self {
        // updaters tidak ikut di-clone (closure stateful).
        Self {
            mobjects: self.mobjects.clone(),
            animations: self.animations.clone(),
            updaters: Vec::new(),
            camera: self.camera,
        }
    }
}

impl std::fmt::Debug for Scene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scene")
            .field("mobjects", &self.mobjects)
            .field("animations", &self.animations)
            .field("num_updaters", &self.updaters.len())
            .field("camera", &self.camera)
            .finish()
    }
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    /// Padanan `self.add(mobject)`.
    pub fn add(&mut self, m: VMobject) {
        self.mobjects.push(m);
    }

    /// Padanan `self.remove(mobject)`.
    pub fn remove(&mut self, index: usize) -> Option<VMobject> {
        if index < self.mobjects.len() {
            Some(self.mobjects.remove(index))
        } else {
            None
        }
    }

    /// Padanan `self.play(anim)` — masukkan animasi ke queue.
    pub fn play(&mut self, anim: Animation) {
        self.animations.push(anim);
    }

    /// Padanan `self.play(anim, run_time=..., rate_func=...)`: play
    /// dengan durasi & rate function eksplisit (dari
    /// [`remanim_core::rate_functions`]).
    pub fn play_with(&mut self, anim: Animation, run_time: f32, rate_fn: RateFn) {
        self.animations.push(anim.with_timing(run_time, rate_fn));
    }

    /// Padanan `self.wait(seconds)` — jeda di timeline.
    pub fn wait(&mut self, seconds: f32) {
        self.animations.push(Animation::Wait { duration: seconds });
    }

    /// Padanan `self.clear()` — hapus semua mobjects (updaters tetap).
    pub fn clear(&mut self) {
        self.mobjects.clear();
    }

    /// Total durasi seluruh animasi di queue (detik).
    pub fn total_duration(&self) -> f32 {
        self.animations.iter().map(|a| a.duration()).sum()
    }

    /// Ambil queue animasi (untuk renderer).
    pub fn animations(&self) -> &[Animation] {
        &self.animations
    }

    /// Kamera dasar scene (sebelum interpolasi [`Animation::MoveCamera`]).
    pub fn camera(&self) -> &SceneCamera {
        &self.camera
    }

    /// Set kamera dasar scene.
    pub fn set_camera(&mut self, camera: SceneCamera) {
        self.camera = camera;
    }

    /// Ambil state mobjects pada waktu `t` (detik) relatif ke awal
    /// queue animasi. Dipakai renderer untuk render frame-by-frame.
    ///
    /// Jika `t` berada di dalam durasi suatu animasi, mobjects
    /// dikembalikan pada kondisi interpolasi animasi tersebut.
    /// Fungsi ini MURNI: tidak menjalankan updaters (lihat
    /// [`Scene::frame_at_time`]).
    pub fn mobjects_at_time(&self, t: f32) -> Vec<VMobject> {
        build_frame_mobjects(&self.mobjects, &self.animations, t)
    }

    // ------------------------------------------------------------------
    // Updater registry — padanan `add_updater/remove_updater`
    // ------------------------------------------------------------------

    /// Daftarkan updater (padanan `mobject.add_updater`); dipanggil
    /// tiap frame oleh [`Scene::update_updaters`] /
    /// [`Scene::frame_at_time`].
    pub fn add_updater(&mut self, updater: impl Updater + 'static) {
        self.updaters.push(Box::new(updater));
    }

    /// Hapus updater pada `index`. `true` bila ada yang dihapus.
    pub fn remove_updater(&mut self, index: usize) -> bool {
        if index < self.updaters.len() {
            self.updaters.remove(index);
            true
        } else {
            false
        }
    }

    /// Hapus semua updaters.
    pub fn clear_updaters(&mut self) {
        self.updaters.clear();
    }

    /// Jumlah updater aktif.
    pub fn num_updaters(&self) -> usize {
        self.updaters.len()
    }

    /// Jalankan semua updaters satu tick: `update(dt, alpha)` untuk
    /// logika internal lalu `update_mobjects(&mut mobjects, dt, alpha)`
    /// untuk menggeser mobjects SEBELUM frame dirender. Updater yang
    /// mengembalikan `false` dihapus otomatis.
    pub fn update_updaters(&mut self, dt: f64, alpha: f64) {
        let mut i = 0;
        while i < self.updaters.len() {
            let alive = {
                let u = &mut self.updaters[i];
                if u.update(dt, alpha) {
                    u.update_mobjects(&mut self.mobjects, dt, alpha);
                    true
                } else {
                    false
                }
            };
            if alive {
                i += 1;
            } else {
                self.updaters.remove(i);
            }
        }
    }

    /// Bangun frame pada waktu `t` (detik) sepanjang queue animasi:
    /// 1. jalankan updaters dengan `dt` dan alpha = progress ternormalisasi
    ///    `t / total_duration` (updaters bisa menggeser mobjects dulu);
    /// 2. bangun timeline frame dari state mobjects hasil updater;
    /// 3. hitung kamera efektif (interpolasi [`Animation::MoveCamera`]).
    ///
    /// Tanpa proyeksi titik — lihat [`Scene::render_frame`].
    pub fn frame_at_time(&mut self, t: f32, dt: f32) -> FrameState {
        let total = self.total_duration() as f64;
        let alpha = if total > 0.0 {
            (t as f64 / total).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.update_updaters(dt as f64, alpha);
        let base = self.camera;
        let entries = compile_timeline(&self.mobjects, &self.animations);
        let mut state = build_frame(&self.mobjects, &entries, t);
        state.camera = crate::camera::camera_at_time(&base, &entries, t);
        state
    }

    /// [`Scene::frame_at_time`] + terapkan proyeksi kamera efektif ke
    /// seluruh titik mobjects & overlays. Tanpa MoveCamera dan dengan
    /// kamera default hasilnya identik dengan `mobjects_at_time`
    /// (proyeksi identitas = no-op, kompat lama).
    pub fn render_frame(&mut self, t: f32, dt: f32) -> FrameState {
        let mut state = self.frame_at_time(t, dt);
        let cam = state.camera;
        cam.apply_to_frame(&mut state);
        state
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use remanim_core::point::Point3D;
    use remanim_core::shapes::{circle, line, square};
    use remanim_core::rate_functions;

    #[test]
    fn play_with_overrides_duration_and_rate() {
        let mut scene = Scene::new();
        scene.add(line(Point3D::ZERO, Point3D::new(2.0, 0.0, 0.0)));
        scene.play_with(builders_help(), 3.5, rate_functions::linear);
        let anim = scene.animations().first().unwrap();
        assert!((anim.duration() - 3.5).abs() < 1e-6, "run_time di-set");
        match anim {
            Animation::Shift { rate_fn, .. } => {
                // rate_fn pointer sama dengan linear dari core
                assert!(*rate_fn as *const () as usize == rate_functions::linear as *const () as usize);
            }
            other => panic!("varian salah: {other:?}"),
        }
        // durasi total scene ikut
        assert!((scene.total_duration() - 3.5).abs() < 1e-6);
    }

    fn builders_help() -> Animation {
        crate::animation::builders::shift(0, Point3D::new(1.0, 0.0, 0.0))
    }

    #[test]
    fn wait_appends_pause_to_timeline() {
        let mut scene = Scene::new();
        scene.add(square(1.0));
        scene.play(crate::animation::builders::fade_in(0));
        scene.wait(2.0);
        assert!(
            (scene.total_duration() - 3.0).abs() < 1e-6,
            "1.0 fade + 2.0 wait"
        );
        // selama wait, mobjects tak berubah
        let frame = scene.mobjects_at_time(2.5);
        assert!((frame[0].stroke_opacity - 1.0).abs() < 1e-6);
    }

    #[test]
    fn clear_empties_mobjects() {
        let mut scene = Scene::new();
        scene.add(square(1.0));
        scene.add(circle(Point3D::ZERO, 1.0));
        scene.clear();
        assert!(scene.mobjects.is_empty());
        assert!(scene.mobjects_at_time(0.0).is_empty());
    }

    #[test]
    fn clone_scene_starts_without_updaters() {
        let mut scene = Scene::new();
        scene.add(square(1.0));
        scene.add_updater(crate::updater::always_redraw(|_| {
            square(2.0)
        }));
        let cloned = scene.clone();
        assert_eq!(cloned.num_updaters(), 0, "updaters tak ikut clone");
        assert_eq!(cloned.mobjects.len(), 1);
    }

    #[test]
    fn updater_shifts_mobject_before_frame_render() {
        // updater menggerakkan mobject sepanjang frame; frame yang
        // dibangun harus memuat pergeseran sebelum timeline dijalankan.
        struct Advance;
        impl Updater for Advance {
            fn update(&mut self, _dt: f64, _alpha: f64) -> bool {
                true
            }
            fn update_mobjects(&mut self, mobjects: &mut [VMobject], _dt: f64, alpha: f64) {
                if let Some(m) = mobjects.first_mut() {
                    m.shift(Point3D::new(alpha as f32, 0.0, 0.0));
                }
            }
        }
        let mut scene = Scene::new();
        scene.add(line(Point3D::ZERO, Point3D::new(1.0, 0.0, 0.0)));
        scene.add_updater(Advance);
        // total_duration 0 -> alpha 0; panggil update_updaters manual dulu
        scene.update_updaters(0.0, 0.5);
        let frame = scene.frame_at_time(0.0, 0.0);
        assert!(
            (frame.mobjects[0].points()[0].x - 0.5).abs() < 1e-4,
            "updater bergeser sebelum frame: {:?}",
            frame.mobjects[0].points()[0]
        );
        // mobjects persisten juga sudah bergeser (state terakumulasi)
        assert!((scene.mobjects[0].points()[0].x - 0.5).abs() < 1e-4);
    }

    #[test]
    fn frame_at_time_alpha_is_normalized_progress() {
        // updater yang menulis alpha ke posisi mobject
        struct WriteAlpha;
        impl Updater for WriteAlpha {
            fn update(&mut self, _dt: f64, _alpha: f64) -> bool {
                true
            }
            fn update_mobjects(&mut self, mobjects: &mut [VMobject], _dt: f64, alpha: f64) {
                if let Some(m) = mobjects.first_mut() {
                    m.shift(Point3D::new(alpha as f32, 0.0, 0.0));
                }
            }
        }
        let mut scene = Scene::new();
        scene.add(square(1.0));
        scene.play(crate::animation::builders::fade_in(0)); // 1.0s
        scene.wait(1.0); // total 2.0s
        scene.add_updater(WriteAlpha);
        // frame_at_time(0.5): alpha = 0.5/2.0 = 0.25 -> shift 0.25
        scene.frame_at_time(0.5, 0.0);
        let x = scene.mobjects[0].center().x;
        assert!((x - 0.25).abs() < 1e-4, "alpha = t/total: {x}");
        // frame_at_time(1.5): alpha = 1.5/2.0 = 0.75 -> akumulasi 1.0
        scene.frame_at_time(1.5, 0.0);
        let x = scene.mobjects[0].center().x;
        assert!((x - 1.0).abs() < 1e-4, "akumulasi dua frame: {x}");
    }
}
