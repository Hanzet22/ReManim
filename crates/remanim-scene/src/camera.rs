//! Kamera scene — padanan `MovingCameraScene` / `self.camera.animate`
//! (ManimCE). [`SceneCamera`] menyimpan state kamera viewport (zoom,
//! pan, theta, phi) dan membungkus proyeksi [`Camera3D`] dari
//! `remanim_core::three`.
//!
//! Konvensi sama dengan [`Camera3D`]: x kanan, y atas, z ke penonton.
//! Untuk scene 2D proyeksi memakai mode orthographic sehingga zoom/pan
//! bekerja di ruang scene (bukan ruang layar).

use remanim_core::rate_functions;
use remanim_core::three::Camera3D;

use crate::animation::{Animation, FrameState, RateFn, TimelineEntry};
use remanim_core::mobject::VMobject;
use remanim_core::point::Point3D;

use std::f32::consts::PI;
use std::f32::consts::TAU;

/// Batas elevasi kamera (radian) — ~±89°, sama dengan clamp proyeksi
/// [`Camera3D`] core (lihat `Camera3D::rotate_camera`). Nilai phi di luar
/// rentang ini dinormalisasi agar proyeksi tidak terbalik di kutub.
pub const PHI_LIMIT: f32 = 1.5533;

/// Jarak kamera default (unit scene) — sama dengan `Camera3D::default`.
const DEFAULT_DISTANCE: f32 = 20.0;

/// Focal distance perspektif default (unit scene) — sama dengan
/// `Camera3D::default`.
const DEFAULT_FOCAL_DISTANCE: f32 = 50.0;

/// State kamera aktif scene. Default = identitas (tanpa MoveCamera,
/// perilaku render lama identik).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneCamera {
    /// Faktor zoom viewport (1.0 = tanpa zoom).
    pub zoom: f32,
    /// Titik scene yang berada di tengah viewport (padanan `pan`).
    pub pan: Point3D,
    /// Azimuth kamera (radian) — 0 = dari depan (+z).
    pub theta: f32,
    /// Elevasi kamera (radian) — 0 = sejajar layar.
    pub phi: f32,
}

impl Default for SceneCamera {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan: Point3D::ZERO,
            theta: 0.0,
            phi: 0.0,
        }
    }
}

impl SceneCamera {
    pub fn new() -> Self {
        Self::default()
    }

    /// Apakah state ini identitas (tanpa efek pada proyeksi)?
    pub fn is_identity(&self) -> bool {
        (self.zoom - 1.0).abs() < 1e-6
            && self.pan.length_squared() < 1e-12
            && self.theta.abs() < 1e-6
            && self.phi.abs() < 1e-6
    }

    /// Bangun [`Camera3D`] core (orthographic) dari state ini —
    /// `focal_point` = pan, sehingga titik `pan` proyeksinya di tengah
    /// viewport.
    pub fn to_core_camera(&self) -> Camera3D {
        let mut cam = Camera3D::orthographic();
        cam.theta = self.theta;
        cam.phi = self.phi;
        cam.zoom = self.zoom;
        cam.focal_point = self.pan;
        cam
    }

    /// Proyeksikan titik scene ke koordinat layar 2D (unit scene).
    pub fn project(&self, p: Point3D) -> Point3D {
        self.to_core_camera().project(p)
    }

    /// Interpolasi linier state kamera (zoom, pan, theta, phi).
    pub fn lerp(&self, other: &SceneCamera, t: f32) -> SceneCamera {
        SceneCamera {
            zoom: self.zoom + (other.zoom - self.zoom) * t,
            pan: self.pan + (other.pan - self.pan) * t,
            theta: self.theta + (other.theta - self.theta) * t,
            phi: self.phi + (other.phi - self.phi) * t,
        }
    }

    /// Tween state kamera `from` -> `to` pada progres mentah `p` (0..1)
    /// dengan rate function — padanan per-frame sampling
    /// `ThreeDScene.animate_camera` (ManimGL/CE).
    ///
    /// Aturan interpolasi:
    /// - **theta** memakai lintasan sudut terpendek: 350° -> 10° berputar
    ///   maju melewati 0°/360°, bukan mundur 340°. Nilai hasil bisa
    ///   keluar dari [0, 2π) (kontinu antar-frame; sin/cos kamera siklik).
    /// - **phi** di-clamp ±[`PHI_LIMIT`] (±89°) seperti
    ///   `Camera3D::rotate_camera` — target di luar batas berhenti di
    ///   batas.
    /// - **zoom/pan** linier biasa; ujung p=0/p=1 persis `from`/`to`
    ///   (rate function dievaluasi dulu; `eased <= 0` -> `from`,
    ///   `eased >= 1` -> target).
    ///
    /// Bedakan dengan [`CameraAnimation::params_at`] yang menggerakkan
    /// theta secara **delta** (sweep — spin penuh ±2π tetap berputar).
    pub fn tween(from: &SceneCamera, to: &SceneCamera, p: f32, rate_fn: RateFn) -> SceneCamera {
        let eased = rate_fn(p.clamp(0.0, 1.0));
        let d_theta = shortest_theta_delta(from.theta, to.theta);
        SceneCamera {
            zoom: lerp_eased(from.zoom, to.zoom, eased),
            pan: lerp_point(from.pan, to.pan, eased),
            // theta: lintasan terpendek di tengah, tapi ujung persis
            // from/to (bukan lanjutan from + d_theta yang terkena
            // rounding float di dekat batas 2π)
            theta: lerp_theta(from.theta, to.theta, d_theta, eased),
            phi: lerp_eased(from.phi, to.phi, eased).clamp(-PHI_LIMIT, PHI_LIMIT),
        }
    }

    /// Proyeksikan seluruh titik mobjects + overlays frame (in-place).
    /// Tidak melakukan apa pun bila kamera identitas (kompat lama).
    pub fn apply_to_frame(&self, state: &mut FrameState) {
        if self.is_identity() {
            return;
        }
        let cam = self.to_core_camera();
        for m in &mut state.mobjects {
            project_mobject(m, &cam);
        }
        for m in &mut state.overlays {
            project_mobject(m, &cam);
        }
    }
}

fn project_mobject(m: &mut VMobject, cam: &Camera3D) {
    m.apply_points_family(&mut |p| cam.project(p));
}

/// Hitung kamera efektif pada waktu `t` sepanjang timeline:
/// animasi [`Animation::MoveCamera`] yang sudah lewat terkunci di state
/// finalnya, yang berjalan diinterpolasi dari kamera saat itu, yang
/// belum mulai diabaikan (padanan aturan timeline mobjects).
pub fn camera_at_time(base: &SceneCamera, entries: &[TimelineEntry], t: f32) -> SceneCamera {
    let mut cam = *base;
    for entry in entries {
        if let Animation::MoveCamera { target, .. } = &entry.anim {
            let end = entry.start + entry.duration;
            if t >= end - 1e-9 {
                cam = *target;
            } else if t >= entry.start - 1e-9 {
                let dur = entry.duration.max(1e-6);
                let p = ((t - entry.start) / dur).clamp(0.0, 1.0);
                let eased = crate::animation::animation_rate(&entry.anim)(p);
                cam = cam.lerp(target, eased);
            }
        }
    }
    cam
}

/// Parameter kamera 3D lengkap — padanan field [`Camera3D`] core
/// (theta, phi, distance, zoom) dalam bentuk polos, untuk driver render
/// per-frame (CLI/orbit demo) yang tidak memakai timeline
/// [`crate::scene::Scene`].
///
/// Berbeda dengan [`SceneCamera`] (state viewport scene orthographic,
/// tanpa distance), struct ini membawa `distance` sehingga bisa jadi
/// kamera perspektif penuh lewat [`CameraParams::to_core_camera`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraParams {
    /// Azimuth kamera (radian) — 0 = dari depan (+z).
    pub theta: f32,
    /// Elevasi kamera (radian) — 0 = sejajar layar.
    pub phi: f32,
    /// Jarak kamera ke focal point (unit scene; hanya berpengaruh pada
    /// proyeksi perspektif).
    pub distance: f32,
    /// Faktor zoom viewport (1.0 = tanpa zoom).
    pub zoom: f32,
}

impl Default for CameraParams {
    /// Kamera depan identitas: theta/phi 0, jarak 20 (default core),
    /// zoom 1.
    fn default() -> Self {
        Self {
            theta: 0.0,
            phi: 0.0,
            distance: DEFAULT_DISTANCE,
            zoom: 1.0,
        }
    }
}

impl CameraParams {
    /// Bangun [`Camera3D`] core perspektif dari params ini — focal point
    /// di ORIGIN, focal distance default 50 (padanan `Camera3D::default`
    /// untuk driver render 3D seperti CLI `remanim orbit`).
    pub fn to_core_camera(&self) -> Camera3D {
        Camera3D {
            theta: self.theta,
            phi: self.phi,
            distance: self.distance,
            focal_distance: DEFAULT_FOCAL_DISTANCE,
            zoom: self.zoom,
            focal_point: Point3D::ZERO,
            perspective: true,
        }
    }

    /// Konversi ke [`SceneCamera`] untuk dipakai pemutar timeline
    /// [`crate::scene::Scene`] (set_camera / target `MoveCamera`). `distance` gugur
    /// karena scene memakai proyeksi orthographic; pan jadi ORIGIN.
    pub fn to_scene_camera(&self) -> SceneCamera {
        SceneCamera {
            zoom: self.zoom,
            pan: Point3D::ZERO,
            theta: self.theta,
            phi: self.phi,
        }
    }

    /// Konversi dari [`SceneCamera`]. SceneCamera tidak menyimpan
    /// `distance`, jadi field itu diisi default (20 unit).
    pub fn from_scene_camera(cam: &SceneCamera) -> Self {
        Self {
            theta: cam.theta,
            phi: cam.phi,
            distance: DEFAULT_DISTANCE,
            zoom: cam.zoom,
        }
    }

    /// Tween state kamera `from` -> `to` pada progres mentah `p` (0..1)
    /// — versi [`CameraParams`] dari [`SceneCamera::tween`]: theta
    /// lintasan terpendek, phi di-clamp ±[`PHI_LIMIT`],
    /// distance/zoom linier dengan ujung persis.
    pub fn tween(from: &CameraParams, to: &CameraParams, p: f32, rate_fn: RateFn) -> CameraParams {
        let eased = rate_fn(p.clamp(0.0, 1.0));
        let d_theta = shortest_theta_delta(from.theta, to.theta);
        CameraParams {
            theta: lerp_theta(from.theta, to.theta, d_theta, eased),
            phi: lerp_eased(from.phi, to.phi, eased).clamp(-PHI_LIMIT, PHI_LIMIT),
            distance: lerp_eased(from.distance, to.distance, eased),
            zoom: lerp_eased(from.zoom, to.zoom, eased),
        }
    }
}

/// Animasi kamera — padanan `ThreeDScene.animate_camera` / `MoveCamera`:
/// tween kamera dari [`CameraAnimation::from`] ke [`CameraAnimation::to`]
/// selama `run_time` detik dengan rate function.
///
/// Semantik theta: **sweep delta** (linier ala value tracker Manim) —
/// `to.theta - from.theta` diputar utuh, sehingga spin penuh ±2π tetap
/// berputar (lihat [`turntable_spin`]). Untuk interpolasi antar *state*
/// dengan lintasan sudut terpendek, pakai [`SceneCamera::tween`].
///
/// Tiga titik konsumsi:
/// 1. Pemutar timeline [`crate::scene::Scene`] —
///    [`CameraAnimation::to_move_camera`]
///    menghasilkan [`Animation::MoveCamera`] untuk `Scene::play`.
/// 2. Driver render per-frame (CLI/MP4) — [`CameraAnimation::camera_at`]
///    (SceneCamera) atau [`CameraAnimation::core_camera_at`] (Camera3D
///    perspektif, padanan pola CLI `remanim orbit`).
/// 3. Sampling progress mentah — [`CameraAnimation::params_at`].
// Tanpa PartialEq: rate_fn adalah fn pointer (perbandingan alamat
// tidak bermakna — clippy::unpredictable_function_pointer_comparisons).
#[derive(Debug, Clone, Copy)]
pub struct CameraAnimation {
    /// Kamera awal (progress 0).
    pub from: CameraParams,
    /// Kamera target (progress 1).
    pub to: CameraParams,
    /// Durasi animasi (detik, selalu > 0).
    pub run_time: f32,
    /// Rate function progress (0..1 -> 0..1).
    pub rate_fn: RateFn,
}

impl CameraAnimation {
    /// Animasi kamera dengan rate function default `smooth` (Manim).
    pub fn new(from: CameraParams, to: CameraParams, run_time: f32) -> Self {
        Self {
            from,
            to,
            run_time: run_time.max(1e-6),
            rate_fn: rate_functions::smooth,
        }
    }

    /// Ganti rate function (builder, padanan `Animation::with_timing`).
    pub fn with_rate_fn(mut self, rate_fn: RateFn) -> Self {
        self.rate_fn = rate_fn;
        self
    }

    /// Durasi animasi (detik).
    pub fn duration(&self) -> f32 {
        self.run_time
    }

    /// Kamera pada progres mentah `p` (0..1, di-clamp): theta sweep
    /// delta + phi di-clamp ±[`PHI_LIMIT`], distance/zoom linier.
    pub fn params_at(&self, p: f32) -> CameraParams {
        let eased = (self.rate_fn)(p.clamp(0.0, 1.0));
        CameraParams {
            theta: lerp_eased(self.from.theta, self.to.theta, eased),
            phi: lerp_eased(self.from.phi, self.to.phi, eased).clamp(-PHI_LIMIT, PHI_LIMIT),
            distance: lerp_eased(self.from.distance, self.to.distance, eased),
            zoom: lerp_eased(self.from.zoom, self.to.zoom, eased),
        }
    }

    /// Kamera scene pada waktu `t` detik sejak animasi mulai
    /// (di-clamp ke [0, run_time]) — bentuk [`SceneCamera`] untuk
    /// `Scene::set_camera`.
    pub fn camera_at(&self, t: f32) -> SceneCamera {
        self.params_at(t / self.run_time).to_scene_camera()
    }

    /// Kamera [`Camera3D`] core (perspektif) pada waktu `t` detik —
    /// langsung bisa dipakai renderer 3D per-frame seperti
    /// `RasterRenderer::render_png_bytes_3d` di CLI orbit.
    pub fn core_camera_at(&self, t: f32) -> Camera3D {
        self.params_at(t / self.run_time).to_core_camera()
    }

    /// Konversi ke [`Animation::MoveCamera`] untuk pemutar timeline
    /// [`crate::scene::Scene`] (`scene.play(anim.to_move_camera())`). Target = state
    /// akhir; interpolasi timeline memakai kamera dasar scene sebagai
    /// titik awal (bukan [`CameraAnimation::from`]), sehingga hasilnya
    /// identik dengan [`CameraAnimation::camera_at`] bila kamera dasar
    /// scene sama dengan `from.to_scene_camera()`.
    pub fn to_move_camera(&self) -> Animation {
        Animation::MoveCamera {
            target: self.to.to_scene_camera(),
            duration: self.run_time,
            rate_fn: self.rate_fn,
        }
    }
}

/// Padanan `ThreeDScene.animate_camera(start, end, run_time)`: tween
/// kamera dari `from` ke `to` selama `run_time` detik dengan `rate_fn`.
pub fn animate_camera(
    from: CameraParams,
    to: CameraParams,
    run_time: f32,
    rate_fn: RateFn,
) -> CameraAnimation {
    CameraAnimation::new(from, to, run_time).with_rate_fn(rate_fn)
}

/// Helper turntable — padanan demo orbit CLI: sweep theta kamera dari
/// posisi depan (default) sebesar `total_angle` radian selama
/// `run_time` detik; phi/distance/zoom tetap. Sudut boleh lebih dari
/// satu putaran (±2π, 4π, ...) karena theta digerakkan secara delta.
///
/// Pola pemakaian render MP4 per-frame:
/// `anim.core_camera_at(i as f32 / fps)` -> `render_png_bytes_3d`.
pub fn turntable_spin(total_angle: f32, run_time: f32, rate_fn: RateFn) -> CameraAnimation {
    animate_camera(
        CameraParams::default(),
        CameraParams {
            theta: total_angle,
            ..CameraParams::default()
        },
        run_time,
        rate_fn,
    )
}

/// Delta sudut terpendek dari `from` ke `to` (radian, hasil di [-π, π]):
/// 350° -> 10° menghasilkan +20° (maju lewat 0°), bukan -340°.
fn shortest_theta_delta(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// Lerp skalar dengan ujung persis: `eased <= 0` -> `a`,
/// `eased >= 1` -> `b` (menjamin endpoint tween identik, apa pun
/// rounding float di tengah).
fn lerp_eased(a: f32, b: f32, eased: f32) -> f32 {
    if eased <= 0.0 {
        a
    } else if eased >= 1.0 {
        b
    } else {
        a + (b - a) * eased
    }
}

/// Lerp theta wrap-aware: di tengah memakai delta terpendek `d_theta`,
/// di ujung persis `from`/`to` (bukan lanjutan sudut yang terkena
/// rounding float di dekat batas ±2π).
fn lerp_theta(from: f32, to: f32, d_theta: f32, eased: f32) -> f32 {
    if eased <= 0.0 {
        from
    } else if eased >= 1.0 {
        to
    } else {
        from + d_theta * eased
    }
}

/// Lerp [`Point3D`] dengan ujung persis (padanan [`lerp_eased`]).
fn lerp_point(a: Point3D, b: Point3D, eased: f32) -> Point3D {
    if eased <= 0.0 {
        a
    } else if eased >= 1.0 {
        b
    } else {
        a + (b - a) * eased
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Scene;
    use remanim_core::point::ORIGIN;
    use remanim_core::shapes::square;
    use std::f32::consts::FRAC_PI_2;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn default_camera_is_identity() {
        let cam = SceneCamera::default();
        assert!(cam.is_identity());
        let p = Point3D::new(2.0, -1.5, 0.3);
        let q = cam.project(p);
        assert!(approx(q.x, p.x) && approx(q.y, p.y), "identitas: {q:?}");
    }

    #[test]
    fn zoom_about_origin_keeps_origin_centered() {
        // zoom 1 -> 2: titik di ORIGIN tetap di tengah viewport,
        // titik lain menjauh dari center sejauh 2x.
        let mut cam = SceneCamera::default();
        cam.zoom = 2.0;
        let o = cam.project(ORIGIN);
        assert!(approx(o.x, 0.0) && approx(o.y, 0.0), "origin di center: {o:?}");
        let p = cam.project(Point3D::new(2.0, 1.0, 0.0));
        assert!(approx(p.x, 4.0) && approx(p.y, 2.0), "zoom melipatgandakan");
    }

    #[test]
    fn pan_shifts_viewport() {
        // pan (3,0): titik (3,0) pindah ke tengah viewport.
        let mut cam = SceneCamera::default();
        cam.pan = Point3D::new(3.0, 0.0, 0.0);
        let p = cam.project(Point3D::new(3.0, 0.0, 0.0));
        assert!(approx(p.x, 0.0) && approx(p.y, 0.0), "pan: {p:?}");
        let q = cam.project(Point3D::new(0.0, 0.0, 0.0));
        assert!(approx(q.x, -3.0), "origin bergeser ke kiri");
    }

    #[test]
    fn theta_rotates_point() {
        // theta = 90°: kamera di samping; titik (3,0,0) (kanan frame)
        // kini tampak di tengah (depth saja).
        let mut cam = SceneCamera::default();
        cam.theta = FRAC_PI_2;
        let p = cam.project(Point3D::new(3.0, 0.0, 0.0));
        assert!(p.x.abs() < 0.2 && p.y.abs() < 0.2, "rotasi ke center: {p:?}");
        // dan titik di sumbu z kini menempati sumbu-x layar
        let z = cam.project(Point3D::new(0.0, 0.0, 3.0));
        assert!(z.x.abs() > 2.0, "sumbu z jadi sumbu x layar: {z:?}");
    }

    #[test]
    fn phi_elevates_view() {
        // phi = 90°: kamera dari atas; titik di bidang xz terlihat
        // menyebar di sumbu y layar.
        let mut cam = SceneCamera::default();
        cam.phi = FRAC_PI_2 - 0.05;
        let p = cam.project(Point3D::new(0.0, 0.0, 3.0));
        assert!(p.y.abs() > 2.0, "dari atas, sumbu z = sumbu y layar: {p:?}");
        let q = cam.project(Point3D::new(0.0, 2.0, 0.0));
        assert!(q.y.abs() < 0.2, "sumbu y dunia jadi depth: {q:?}");
    }

    #[test]
    fn lerp_endpoints_and_mid() {
        let a = SceneCamera::default();
        let b = SceneCamera {
            zoom: 2.0,
            pan: Point3D::new(4.0, 2.0, 0.0),
            theta: 1.0,
            phi: -0.5,
        };
        let l0 = a.lerp(&b, 0.0);
        assert_eq!(l0, a, "p=0 = kamera dasar");
        let l1 = a.lerp(&b, 1.0);
        assert_eq!(l1, b, "p=1 = target");
        let mid = a.lerp(&b, 0.5);
        assert!(approx(mid.zoom, 1.5) && approx(mid.pan.x, 2.0));
    }

    #[test]
    fn move_camera_interpolates_over_window() {
        let target = SceneCamera {
            zoom: 2.0,
            pan: Point3D::ZERO,
            theta: 0.0,
            phi: 0.0,
        };
        let entries = vec![TimelineEntry {
            anim: crate::animation::builders::move_camera(target, 2.0),
            start: 1.0,
            duration: 2.0,
        }];
        let base = SceneCamera::default();
        // sebelum jendela: kamera dasar
        let before = camera_at_time(&base, &entries, 0.5);
        assert_eq!(before, base, "belum mulai -> kamera dasar");
        // tengah jendela: zoom 1.5
        let mid = camera_at_time(&base, &entries, 2.0);
        assert!(approx(mid.zoom, 1.5), "zoom di tengah = {mid:?}");
        // setelah jendela: terkunci di target
        let after = camera_at_time(&base, &entries, 5.0);
        assert_eq!(after, target);
    }

    #[test]
    fn move_camera_chains_sequential_targets() {
        let t1 = SceneCamera {
            zoom: 2.0,
            ..SceneCamera::default()
        };
        let t2 = SceneCamera {
            zoom: 4.0,
            ..SceneCamera::default()
        };
        let entries = vec![
            TimelineEntry {
                anim: crate::animation::builders::move_camera(t1, 1.0),
                start: 0.0,
                duration: 1.0,
            },
            TimelineEntry {
                anim: crate::animation::builders::move_camera(t2, 1.0),
                start: 1.0,
                duration: 1.0,
            },
        ];
        let base = SceneCamera::default();
        let mid1 = camera_at_time(&base, &entries, 0.5);
        assert!(approx(mid1.zoom, 1.5));
        let mid2 = camera_at_time(&base, &entries, 1.5);
        // dari t1 (zoom 2) menuju t2 (zoom 4) -> 3.0
        assert!(approx(mid2.zoom, 3.0), "chain: {mid2:?}");
        let end = camera_at_time(&base, &entries, 3.0);
        assert_eq!(end, t2);
    }

    #[test]
    fn render_frame_applies_projection_but_identity_is_noop() {
        let mut scene = Scene::new();
        scene.add(square(2.0));
        // tanpa MoveCamera: hasil identik mobjects_at_time
        let rendered = scene.render_frame(0.0, 0.0);
        let plain = scene.mobjects_at_time(0.0);
        for (a, b) in rendered.mobjects.iter().zip(&plain) {
            assert_eq!(a.points(), b.points(), "identitas = no-op");
        }
        // dengan kamera zoom 2: titik melipatgandakan
        scene.set_camera(SceneCamera { zoom: 2.0, ..SceneCamera::default() });
        let rendered = scene.render_frame(0.0, 0.0);
        let pts = rendered.mobjects[0].points();
        assert!(approx(pts[0].x, -2.0), "zoom 2: {pts:?}");
    }

    #[test]
    fn move_camera_in_scene_animates_render() {
        let mut scene = Scene::new();
        scene.add(square(2.0).mapped(|p| p + Point3D::new(2.0, 0.0, 0.0)));
        scene.play(crate::animation::builders::move_camera(
            SceneCamera {
                zoom: 2.0,
                ..SceneCamera::default()
            },
            1.0,
        ));
        // awal: tanpa zoom, anchor pertama square di (1, -1)
        let at0 = scene.render_frame(0.0, 0.0);
        assert!(approx(at0.mobjects[0].points()[0].x, 1.0), "p=0 tanpa zoom: {:?}", at0.mobjects[0].points()[0]);
        // akhir: zoom 2 -> titik melipatgandakan dari origin
        let at1 = scene.render_frame(1.0, 0.0);
        assert!(approx(at1.mobjects[0].points()[0].x, 2.0), "p=1 zoom penuh");
    }

    #[test]
    fn tween_theta_wraps_shortest_path() {
        let from = SceneCamera {
            theta: 350.0f32.to_radians(),
            ..SceneCamera::default()
        };
        let to = SceneCamera {
            theta: 10.0f32.to_radians(),
            ..SceneCamera::default()
        };
        // tengah jalan (p=0.5, linear): lintasan terpendek melewati
        // 0°/360°, bukan mundur lewat 180°
        let mid = SceneCamera::tween(&from, &to, 0.5, rate_functions::linear);
        let norm = mid.theta.rem_euclid(std::f32::consts::TAU);
        // jarak sudut siklik ke 0° — aman di dekat batas 2π
        let dist_to_zero = norm.min(std::f32::consts::TAU - norm);
        assert!(approx(dist_to_zero, 0.0), "midpoint lewat 0°: {norm} rad");
        // kuarter pertama: 350° -> 355° (maju, bukan mundur)
        let q = SceneCamera::tween(&from, &to, 0.25, rate_functions::linear);
        let q_norm = q.theta.rem_euclid(std::f32::consts::TAU);
        assert!(
            approx(q_norm, 355.0f32.to_radians()),
            "p=0.25: {} rad",
            q.theta
        );
        // ujung: tepat target (dinormalisasi 10°)
        let end = SceneCamera::tween(&from, &to, 1.0, rate_functions::linear);
        let end_norm = end.theta.rem_euclid(std::f32::consts::TAU);
        assert!(
            approx(end_norm, 10.0f32.to_radians()),
            "p=1: {} rad",
            end.theta
        );
    }

    #[test]
    fn tween_phi_clamped_at_limit() {
        let from = SceneCamera::default();
        // target 114.6° > 89° -> berhenti di batas
        let to = SceneCamera {
            phi: 2.0,
            ..SceneCamera::default()
        };
        let end = SceneCamera::tween(&from, &to, 1.0, rate_functions::linear);
        assert!(approx(end.phi, PHI_LIMIT), "phi di-clamp: {}", end.phi);
        let mid = SceneCamera::tween(&from, &to, 0.5, rate_functions::linear);
        assert!(mid.phi <= PHI_LIMIT, "phi tengah <= batas: {}", mid.phi);
        // sisi negatif
        let to_neg = SceneCamera {
            phi: -2.0,
            ..SceneCamera::default()
        };
        let end_neg = SceneCamera::tween(&from, &to_neg, 1.0, rate_functions::linear);
        assert!(
            approx(end_neg.phi, -PHI_LIMIT),
            "phi negatif: {}",
            end_neg.phi
        );
    }

    #[test]
    fn tween_linear_matches_manual_lerp() {
        // |Δtheta| < π sehingga lintasan terpendek = lerp biasa
        let from = SceneCamera {
            theta: 0.5,
            phi: 0.25,
            zoom: 1.0,
            pan: Point3D::new(2.0, -1.0, 0.0),
        };
        let to = SceneCamera {
            theta: 1.0,
            phi: 0.75,
            zoom: 3.0,
            pan: Point3D::new(4.0, 1.0, 2.0),
        };
        let got = SceneCamera::tween(&from, &to, 0.3, rate_functions::linear);
        let manual_theta = from.theta + (to.theta - from.theta) * 0.3;
        let manual_phi = from.phi + (to.phi - from.phi) * 0.3;
        let manual_zoom = from.zoom + (to.zoom - from.zoom) * 0.3;
        let manual_pan = from.pan + (to.pan - from.pan) * 0.3;
        assert!(approx(got.theta, manual_theta), "theta: {}", got.theta);
        assert!(approx(got.phi, manual_phi), "phi: {}", got.phi);
        assert!(approx(got.zoom, manual_zoom), "zoom: {}", got.zoom);
        assert!(approx(got.pan.x, manual_pan.x), "pan.x: {}", got.pan.x);
        assert!(approx(got.pan.z, manual_pan.z), "pan.z: {}", got.pan.z);
    }

    #[test]
    fn camera_params_tween_endpoints_exact() {
        let from = CameraParams {
            theta: 1.0,
            phi: 0.25,
            distance: 30.0,
            zoom: 1.0,
        };
        let to = CameraParams {
            theta: 2.0,
            phi: 0.75,
            distance: 10.0,
            zoom: 4.0,
        };
        assert_eq!(
            CameraParams::tween(&from, &to, 0.0, rate_functions::linear),
            from,
            "p=0 persis from"
        );
        assert_eq!(
            CameraParams::tween(&from, &to, 1.0, rate_functions::linear),
            to,
            "p=1 persis to"
        );
        // di luar rentang di-clamp ke ujung
        assert_eq!(
            CameraParams::tween(&from, &to, -0.5, rate_functions::linear),
            from
        );
        assert_eq!(
            CameraParams::tween(&from, &to, 1.5, rate_functions::linear),
            to
        );
        let mid = CameraParams::tween(&from, &to, 0.5, rate_functions::linear);
        assert!(approx(mid.distance, 20.0), "distance: {}", mid.distance);
        assert!(approx(mid.zoom, 2.5), "zoom: {}", mid.zoom);
        assert!(approx(mid.theta, 1.5), "theta: {}", mid.theta);
    }

    #[test]
    fn turntable_spin_progress_angles() {
        // satu putaran penuh: hanya mungkin karena theta sweep delta
        let anim = turntable_spin(std::f32::consts::TAU, 4.0, rate_functions::smooth);
        assert!(approx(anim.duration(), 4.0));
        let p0 = anim.params_at(0.0);
        assert!(approx(p0.theta, 0.0), "p=0 theta 0: {}", p0.theta);
        // smooth(0.5) = 0.5 -> theta = PI
        let mid = anim.params_at(0.5);
        assert!(
            approx(mid.theta, std::f32::consts::PI),
            "p=0.5 theta PI: {}",
            mid.theta
        );
        let p1 = anim.params_at(1.0);
        assert!(
            approx(p1.theta, std::f32::consts::TAU),
            "p=1 satu putaran penuh: {}",
            p1.theta
        );
        assert!(approx(p1.phi, 0.0) && approx(p1.zoom, 1.0) && approx(p1.distance, 20.0));
        // camera_at memetakan detik -> SceneCamera (t=2 dari 4 = p=0.5)
        let cam = anim.camera_at(2.0);
        assert!(
            approx(cam.theta, std::f32::consts::PI),
            "t=2s: {}",
            cam.theta
        );
    }

    #[test]
    fn animate_camera_matches_timeline_move_camera() {
        // Titik integrasi pemutar timeline: to_move_camera dimainkan
        // lewat Scene::play -> camera_at_time menghasilkan kamera yang
        // sama dengan sampling langsung CameraAnimation::camera_at.
        let anim = animate_camera(
            CameraParams::default(),
            CameraParams {
                theta: 0.5,
                zoom: 2.0,
                ..CameraParams::default()
            },
            2.0,
            rate_functions::linear,
        );
        let entries = vec![TimelineEntry {
            anim: anim.to_move_camera(),
            start: 0.0,
            duration: 2.0,
        }];
        let base = SceneCamera::default();
        for t in [0.5, 1.0, 1.75] {
            let via_timeline = camera_at_time(&base, &entries, t);
            let direct = anim.camera_at(t);
            assert_eq!(via_timeline, direct, "t={t}");
        }
    }

    #[test]
    fn core_camera_at_gives_camera3d_for_renderers() {
        // Pola driver CLI/orbit: per frame, ambil Camera3D dari params.
        let anim = turntable_spin(std::f32::consts::PI, 2.0, rate_functions::linear);
        let cam = anim.core_camera_at(1.0);
        assert!(
            approx(cam.theta, std::f32::consts::FRAC_PI_2),
            "t=1s: {}",
            cam.theta
        );
        assert!(approx(cam.distance, 20.0), "distance: {}", cam.distance);
        assert!(cam.perspective, "driver 3D pakai perspektif");
        // proyeksi focal ORIGIN tetap di tengah viewport
        let c = cam.project(Point3D::ZERO);
        assert!(approx(c.x, 0.0) && approx(c.y, 0.0), "center: {c:?}");
    }

    #[test]
    fn camera_params_scene_camera_roundtrip() {
        let p = CameraParams {
            theta: 0.7,
            phi: 0.3,
            distance: 15.0,
            zoom: 2.0,
        };
        let s = p.to_scene_camera();
        assert_eq!(s.theta, 0.7);
        assert_eq!(s.zoom, 2.0);
        assert_eq!(s.pan, Point3D::ZERO);
        let back = CameraParams::from_scene_camera(&s);
        assert_eq!(back.theta, 0.7);
        assert_eq!(back.zoom, 2.0);
        // distance tak tersimpan di SceneCamera -> kembali ke default
        assert!(
            approx(back.distance, 20.0),
            "distance default: {}",
            back.distance
        );
    }
}
