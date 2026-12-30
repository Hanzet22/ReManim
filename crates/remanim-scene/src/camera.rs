//! Kamera scene — padanan `MovingCameraScene` / `self.camera.animate`
//! (ManimCE). [`SceneCamera`] menyimpan state kamera viewport (zoom,
//! pan, theta, phi) dan membungkus proyeksi [`Camera3D`] dari
//! `remanim_core::three`.
//!
//! Konvensi sama dengan [`Camera3D`]: x kanan, y atas, z ke penonton.
//! Untuk scene 2D proyeksi memakai mode orthographic sehingga zoom/pan
//! bekerja di ruang scene (bukan ruang layar).

use remanim_core::three::Camera3D;

use crate::animation::{Animation, FrameState, TimelineEntry};
use remanim_core::mobject::VMobject;
use remanim_core::point::Point3D;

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
}
