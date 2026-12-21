//! Animation system. Padanan `manim.animation`.
//!
//! Animasi memodifikasi VMobject secara temporal: diberikan waktu `t`
//! (progress 0.0..1.0 setelah rate function), animasi menghasilkan
//! kondisi mobject pada momen itu.

use remanim_core::align::align_data;
use remanim_core::mobject::VMobject;
use remanim_core::rate_functions;

/// Fungsi easing animasi.
pub type RateFn = fn(f32) -> f32;

/// Target animasi: merujuk mobject berdasarkan index di scene.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    Index(usize),
    /// Semua mobjects.
    All,
}

/// Animasi dasar.
#[derive(Debug, Clone)]
pub enum Animation {
    /// Padanan `Create` (CE) / `ShowCreation` (GL): gambar path dari 0.
    /// Pada family (MathTex/VGroup), glyph tergambar berurutan.
    Create {
        target: Target,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `Transform(source, target)`: interpolasi antar VMobject.
    Transform {
        /// Index mobject yang berubah di scene.
        target: Target,
        /// VMobject tujuan.
        to: VMobject,
        duration: f32,
        rate_fn: RateFn,
    },
    FadeIn {
        target: Target,
        duration: f32,
        rate_fn: RateFn,
    },
    FadeOut {
        target: Target,
        duration: f32,
        rate_fn: RateFn,
    },
    Wait {
        duration: f32,
    },
}

impl Animation {
    pub fn duration(&self) -> f32 {
        match self {
            Animation::Wait { duration }
            | Animation::Create { duration, .. }
            | Animation::Transform { duration, .. }
            | Animation::FadeIn { duration, .. }
            | Animation::FadeOut { duration, .. } => *duration,
        }
    }

    /// Terapkan animasi ke satu mobject pada progress `p` (0..1).
    /// Mengembalikan kondisi mobject pada momen itu.
    fn apply_to(&self, m: &VMobject, p: f32) -> VMobject {
        match self {
            // Create di family (MathTex/VGroup): glyph tergambar
            // berurutan mengikuti urutan DFS — padanan Write Manim.
            Animation::Create { .. } => {
                if m.submobjects.is_empty() {
                    m.partial(p)
                } else {
                    m.partial_family(p)
                }
            }
            Animation::Transform { to, .. } => {
                let (a, b) = align_data(m, to);
                let mut out = a.interpolate_points(&b, p);
                // interpolasi style
                out.stroke_color = m.stroke_color.lerp(to.stroke_color, p);
                out.fill_color = m.fill_color.lerp(to.fill_color, p);
                out.fill_opacity = m.fill_opacity + (to.fill_opacity - m.fill_opacity) * p;
                out.stroke_width = m.stroke_width + (to.stroke_width - m.stroke_width) * p;
                // children: pairwise kalau jumlahnya sama; kalau beda,
                // children target fade-in pada posisi akhirnya
                if !m.submobjects.is_empty() && m.submobjects.len() == to.submobjects.len() {
                    out.submobjects = m
                        .submobjects
                        .iter()
                        .zip(&to.submobjects)
                        .map(|(cm, ct)| {
                            let (ca, cb) = align_data(cm, ct);
                            let mut r = ca.interpolate_points(&cb, p);
                            r.stroke_color = cm.stroke_color.lerp(ct.stroke_color, p);
                            r.fill_color = cm.fill_color.lerp(ct.fill_color, p);
                            r.fill_opacity =
                                cm.fill_opacity + (ct.fill_opacity - cm.fill_opacity) * p;
                            r.stroke_width =
                                cm.stroke_width + (ct.stroke_width - cm.stroke_width) * p;
                            r
                        })
                        .collect();
                } else if !to.submobjects.is_empty() {
                    out.submobjects = to
                        .submobjects
                        .iter()
                        .map(|ct| {
                            let mut r = ct.clone();
                            r.stroke_opacity *= p;
                            r.fill_opacity *= p;
                            r
                        })
                        .collect();
                } else if !m.submobjects.is_empty() {
                    out.submobjects = m
                        .submobjects
                        .iter()
                        .map(|cm| {
                            let mut r = cm.clone();
                            r.stroke_opacity *= 1.0 - p;
                            r.fill_opacity *= 1.0 - p;
                            r
                        })
                        .collect();
                }
                out
            }
            Animation::FadeIn { .. } => {
                let mut out = m.clone();
                out.stroke_opacity *= p;
                out.fill_opacity *= p;
                for sub in &mut out.submobjects {
                    sub.scale_opacity(p);
                }
                out
            }
            Animation::FadeOut { .. } => {
                let mut out = m.clone();
                out.stroke_opacity *= 1.0 - p;
                out.fill_opacity *= 1.0 - p;
                for sub in &mut out.submobjects {
                    sub.scale_opacity(1.0 - p);
                }
                out
            }
            Animation::Wait { .. } => m.clone(),
        }
    }
}

/// Helper konstruksi dengan rate function default Manim (`smooth`).
pub mod builders {
    use super::*;

    pub fn create(target: usize) -> Animation {
        Animation::Create { target: Target::Index(target), duration: 1.0, rate_fn: rate_functions::smooth }
    }

    pub fn create_with(target: usize, duration: f32) -> Animation {
        Animation::Create { target: Target::Index(target), duration, rate_fn: rate_functions::smooth }
    }

    pub fn transform(target: usize, to: VMobject) -> Animation {
        Animation::Transform { target: Target::Index(target), to, duration: 1.0, rate_fn: rate_functions::smooth }
    }

    pub fn transform_with(target: usize, to: VMobject, duration: f32) -> Animation {
        Animation::Transform { target: Target::Index(target), to, duration, rate_fn: rate_functions::smooth }
    }

    pub fn fade_in(target: usize) -> Animation {
        Animation::FadeIn { target: Target::Index(target), duration: 1.0, rate_fn: rate_functions::smooth }
    }

    pub fn fade_out(target: usize) -> Animation {
        Animation::FadeOut { target: Target::Index(target), duration: 1.0, rate_fn: rate_functions::smooth }
    }

    pub fn wait(duration: f32) -> Animation {
        Animation::Wait { duration }
    }
}

/// Hitung kondisi mobjects pada waktu `t` (detik) sepanjang queue
/// animasi. Animasi dieksekusi berurutan; mobjects berubah secara
/// kumulatif (state akhir satu animasi = state awal animasi berikut).
pub fn build_frame_mobjects(
    initial: &[VMobject],
    animations: &[Animation],
    t: f32,
) -> Vec<VMobject> {
    let mut current: Vec<VMobject> = initial.to_vec();
    let mut elapsed = 0.0;

    // Timeline absolut: tiap animasi SELALU di-apply dengan p yang
    // di-clamp ke [0,1] berdasarkan waktu mulainya. Efeknya:
    // - animasi yang belum mulai (p=0): FadeIn invisible, Create
    //   kosong, Transform di state awal — sama seperti Manim;
    // - animasi yang sudah lewat (p=1): state finalnya terkunci.
    for anim in animations {
        let dur = anim.duration().max(1e-6);
        let p = ((t - elapsed) / dur).clamp(0.0, 1.0);
        let eased = match anim {
            Animation::Wait { .. } => p,
            _ => (anim_rate(anim))(p),
        };
        apply_animation(&mut current, anim, eased);
        elapsed += dur;
    }

    current
}

fn anim_rate(a: &Animation) -> RateFn {
    match a {
        Animation::Create { rate_fn, .. }
        | Animation::Transform { rate_fn, .. }
        | Animation::FadeIn { rate_fn, .. }
        | Animation::FadeOut { rate_fn, .. } => *rate_fn,
        Animation::Wait { .. } => rate_functions::linear,
    }
}

fn apply_animation(mobjects: &mut [VMobject], anim: &Animation, p: f32) {
    if let Some(indices) = anim.target_indices(mobjects.len()) {
        for i in indices {
            if i < mobjects.len() {
                mobjects[i] = anim.apply_to(&mobjects[i], p);
            }
        }
    }
}

impl Animation {
    /// Daftar index mobject yang jadi target animasi.
    fn target_indices(&self, count: usize) -> Option<Vec<usize>> {
        match self {
            Animation::Wait { .. } => None,
            Animation::Transform { target, .. } => Some(indices_of(*target, count)),
            Animation::Create { target, .. } => Some(indices_of(*target, count)),
            Animation::FadeIn { target, .. } => Some(indices_of(*target, count)),
            Animation::FadeOut { target, .. } => Some(indices_of(*target, count)),
        }
    }
}

fn indices_of(t: Target, count: usize) -> Vec<usize> {
    match t {
        Target::All => (0..count).collect(),
        Target::Index(i) => vec![i.min(count.saturating_sub(1))],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use remanim_core::point::Point3D;
    use remanim_core::shapes::{circle, line, square};

    #[test]
    fn create_grows() {
        let c = circle(Point3D::ZERO, 2.0);
        let anim = builders::create(0);
        let at_half = anim.apply_to(&c, 0.5);
        let at_full = anim.apply_to(&c, 1.0);
        assert!(at_half.num_curves() <= at_full.num_curves());
        assert_eq!(at_full.num_curves(), c.num_curves());
    }

    #[test]
    fn transform_interpolates() {
        let s = square(4.0);
        let c = circle(Point3D::ZERO, 2.0);
        let anim = Animation::Transform {
            target: Target::Index(0),
            to: c.clone(),
            duration: 1.0,
            rate_fn: rate_functions::linear,
        };
        let at_half = anim.apply_to(&s, 0.5);
        // tengah transform harus dekat origin (square & circle sama-sama centered)
        let mid_anchor = at_half.points()[0];
        assert!(mid_anchor.length() < 3.0);
    }

    #[test]
    fn create_on_group_draws_sequentially() {
        // group: 2 glyph masing2 1 kurva -> 2 kurva total
        let g = remanim_core::mobject::VMobject::vgroup(vec![
            remanim_core::shapes::line(Point3D::ZERO, Point3D::new(1.0, 0.0, 0.0)),
            remanim_core::shapes::line(Point3D::new(2.0, 0.0, 0.0), Point3D::new(3.0, 0.0, 0.0)),
        ]);
        let anim = builders::create(0);
        let at_half = anim.apply_to(&g, 0.5);
        // p=0.5 dari 2 kurva: glyph pertama penuh, kedua kosong
        assert_eq!(at_half.submobjects[0].num_curves(), 1);
        assert_eq!(at_half.submobjects[1].num_curves(), 0);
        let at_full = anim.apply_to(&g, 1.0);
        assert_eq!(at_full.submobjects[0].num_curves(), 1);
        assert_eq!(at_full.submobjects[1].num_curves(), 1);
    }

    #[test]
    fn fade_in_recurses_to_children() {
        let g = remanim_core::mobject::VMobject::vgroup(vec![
            remanim_core::shapes::line(Point3D::ZERO, Point3D::new(1.0, 0.0, 0.0)),
        ]);
        let anim = builders::fade_in(0);
        let at_half = anim.apply_to(&g, 0.5);
        assert!((at_half.stroke_opacity - 0.5).abs() < 1e-6);
        assert!((at_half.submobjects[0].stroke_opacity - 0.5).abs() < 1e-6);
    }

    #[test]
    fn timeline_order() {
        let l = line(Point3D::ZERO, Point3D::new(4.0, 0.0, 0.0));
        let c = circle(Point3D::ZERO, 2.0);
        let anims = vec![
            builders::create(0),
            builders::transform(0, c),
            builders::fade_out(0),
        ];
        // t=0: Create baru mulai -> path kosong (kayak Manim frame pertama)
        let at0 = build_frame_mobjects(&[l.clone()], &anims, 0.0);
        assert_eq!(at0[0].num_curves(), 0);
        // t=0.5: Create setengah jalan -> sebagian path muncul
        let at_half = build_frame_mobjects(&[l.clone()], &anims, 0.5);
        assert!(at_half[0].num_curves() >= 1);
        // t setelah semua: fade_out penuh -> opacity 0
        let atend = build_frame_mobjects(&[l.clone()], &anims, 10.0);
        assert!(atend[0].stroke_opacity < 0.01);
    }
}
