//! Animation system. Padanan `manim.animation` (CE) + `manim.animation`
//! (GL), diperluas dengan timeline berbasis jendela waktu (window).
//!
//! Model eksekusi:
//! - [`Animation`] mendeskripsikan satu perubahan pada mobject target.
//! - [`compile_timeline`] mengekspansi animasi (termasuk kelompok
//!   [`GroupKind::Parallel`], [`GroupKind::Succession`],
//!   [`GroupKind::LaggedStart`]) menjadi deretan [`TimelineEntry`] dengan
//!   jendela `[start, start+duration]` absolut.
//! - [`build_frame`] menghitung state mobjects + overlays pada waktu `t`:
//!   animasi yang belum mulai TIDAK menyentuh state (fix bug timeline),
//!   animasi yang lewat terkunci di state finalnya (padanan Manim).
//! - Animasi overlay ([`Animation::Flash`], [`Animation::FocusOn`],
//!   [`Animation::Circumscribe`]) menghasilkan mobjects sementara yang
//!   digambar di atas scene tanpa mengubah mobjects persisten.

use remanim_core::align::align_data;
use remanim_core::bezier::CubicBezier;
use remanim_core::mobject::{Rgba, VMobject};
use remanim_core::point::{Point3D, UP};
use remanim_core::rate_functions;
use remanim_core::shapes::{circle, line, rectangle};

use crate::camera::SceneCamera;

/// Fungsi easing animasi.
pub type RateFn = fn(f32) -> f32;

/// Target animasi: merujuk mobject berdasarkan index di scene.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    Index(usize),
    /// Semua mobjects.
    All,
}

/// Jenis kelompok animasi (padanan `AnimationGroup`, `Succession`,
/// `LaggedStart` di ManimCE).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    /// Semua item berjalan bersamaan pada jendela yang sama.
    Parallel,
    /// Item berjalan berurutan (dibagi proporsional durasi masing-masing).
    Succession,
    /// Item mulai bertahap dengan `lag_ratio` (0 = parallel, 1 = succession).
    LaggedStart,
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
    /// Padanan `Write`: sama dengan Create tapi semantik menulis
    /// (untuk MathTex/Tex family per-glyph).
    Write {
        target: Target,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `Unwrite`: kebalikan Write — path menghilang dari akhir.
    Unwrite {
        target: Target,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `DrawBorderThenFill`: border (stroke) digambar dulu,
    /// fill menyusul di paruh kedua.
    DrawBorderThenFill {
        target: Target,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `Transform(source, target)`: interpolasi antar VMobject.
    Transform {
        target: Target,
        to: VMobject,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `ReplacementTransform`: transform dengan semantik
    /// penggantian (identitas baru). Secara visual identik dengan
    /// `Transform` pada pipeline raster ReManim.
    ReplacementTransform {
        target: Target,
        to: VMobject,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `TransformMatchingTex` (3b1b): morph antar formula
    /// per-part (submobject per-glyph) berurutan; sisanya fade.
    TransformMatchingTex {
        target: Target,
        to: VMobject,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `TransformMatchingShapes` (3b1b): morph antar shape
    /// bebas dengan pematchanan geometri greedy.
    TransformMatchingShapes {
        target: Target,
        to: VMobject,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `TransformFromCopy(source, target)`: mobject target
    /// muncul dengan morphing dari salinan mobject sumber (sumber tetap).
    TransformFromCopy {
        target: Target,
        from: VMobject,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `CrossFade`: source fade-out sementara target fade-in
    /// pada slot yang sama (tanpa morphing titik).
    CrossFade {
        target: Target,
        to: VMobject,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `MoveToTarget`: mobject bergerak (posisi) ke center
    /// mobject target tanpa mengubah bentuknya.
    MoveToTarget {
        target: Target,
        to: VMobject,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `Restore`: kembali ke snapshot state yang disimpan.
    Restore {
        target: Target,
        saved: VMobject,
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
    /// Padanan `Indicate`: scale singkat + kilat warna lalu kembali.
    Indicate {
        target: Target,
        scale_factor: f32,
        flash_color: Rgba,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `ApplyWave`: gelombang sinus menyapu mobject dari kiri
    /// ke kanan, kembali ke bentuk asli di akhir.
    ApplyWave {
        target: Target,
        amplitude: f32,
        wiggles: f32,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `Rotate`: rotasi di bidang layar terhadap center.
    Rotate {
        target: Target,
        angle: f32,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `ScaleInPlace`: skala proporsional terhadap center.
    ScaleInPlace {
        target: Target,
        factor: f32,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `Shift`: translasi vektor.
    Shift {
        target: Target,
        vector: Point3D,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `GrowFromCenter`: mobject tumbuh dari 0 di center
    /// (skala 0 -> 1 tentang center).
    GrowFromCenter {
        target: Target,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `GrowFromEdge(direction)`: tumbuh dari titik bounding
    /// box paling `edge` — skala 0 -> 1 tentang titik kritis itu.
    GrowFromEdge {
        target: Target,
        edge: Point3D,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `SpinInFromNothing`: tumbuh dari 0 sambil berputar
    /// `angle` (default PI = 180°) dan fade-in.
    SpinInFromNothing {
        target: Target,
        angle: f32,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `FadeTransform(a, b)`: source fade-out sementara target
    /// fade-in sambil bergeser dari posisi source ke posisinya sendiri
    /// (crossfade + shift antar posisi).
    FadeTransform {
        target: Target,
        to: VMobject,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `ApplyMatrix(matrix)`: transform affine per titik,
    /// interpolasi linier entri dari matriks identitas ke `matrix`.
    ApplyMatrix {
        target: Target,
        matrix: [[f32; 2]; 2],
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `MoveAlongPath(path)`: posisi mobject terikat ke path —
    /// offset = `path.point_at(p) - path.point_at(0)`.
    MoveAlongPath {
        target: Target,
        path: MovePath,
        duration: f32,
        rate_fn: RateFn,
    },
    /// Padanan `WiggleOutThenIn`: getar scale + rotate mengikuti rate
    /// function `wiggle` (env 0 di kedua ujung, bentuk asli kembali).
    WiggleOutThenIn {
        target: Target,
        scale_factor: f32,
        rotation_angle: f32,
        wiggles: f32,
        duration: f32,
        rate_fn: RateFn,
    },
    // ---- camera ----
    /// Padanan `MoveCamera(scene, camera)` / `self.camera.animate`:
    /// interpolasi zoom/pan/theta/phi kamera scene selama run_time.
    /// Tidak menyentuh mobjects; kamera efektif dihitung
    /// [`crate::camera::camera_at_time`].
    MoveCamera {
        target: SceneCamera,
        duration: f32,
        rate_fn: RateFn,
    },
    // ---- overlay-only: menghasilkan mobjects sementara di atas scene ----
    /// Padanan `Flash`: letupan garis dari sebuah titik.
    Flash {
        point: Point3D,
        color: Rgba,
        line_length: f32,
        num_lines: usize,
        duration: f32,
    },
    /// Padanan `FocusOn`: ring kecil mengecil dan menghilang di titik.
    FocusOn {
        point: Point3D,
        color: Rgba,
        duration: f32,
    },
    /// Padanan `Circumscribe`: bingkai mengelilingi target, digambar
    /// lalu memudar.
    Circumscribe {
        target: Target,
        color: Rgba,
        buff: f32,
        duration: f32,
    },
    /// Kelompok animasi (padanan `AnimationGroup`/`Succession`/
    /// `LaggedStart`). `duration <= 0` berarti dihitung otomatis.
    Group {
        kind: GroupKind,
        items: Vec<Animation>,
        lag_ratio: f32,
        duration: f32,
    },
    Wait {
        duration: f32,
    },
}

/// Path untuk [`Animation::MoveAlongPath`]: kurva bezier cubic atau
/// deretan titik (poliline).
#[derive(Debug, Clone)]
pub enum MovePath {
    /// Kurva bezier cubic — posisi = [`CubicBezier::point_at`].
    Curve(CubicBezier),
    /// Poliline — posisi terikat proporsional segmen (lerp antar titik).
    Points(Vec<Point3D>),
}

impl MovePath {
    /// Posisi pada progress `t` (0..1; overshoot diekstrapolasi linier
    /// untuk poliline, bezier mengikuti ekstrapolasi alaminya).
    pub fn point_at(&self, t: f32) -> Point3D {
        match self {
            MovePath::Curve(c) => c.point_at(t),
            MovePath::Points(pts) => {
                if pts.is_empty() {
                    return Point3D::ZERO;
                }
                if pts.len() == 1 {
                    return pts[0];
                }
                let f = t * (pts.len() - 1) as f32;
                let i = (f.floor() as usize).min(pts.len() - 2);
                let local = f - i as f32;
                pts[i].lerp(pts[i + 1], local)
            }
        }
    }
}

impl Animation {
    pub fn duration(&self) -> f32 {
        match self {
            Animation::Wait { duration }
            | Animation::Create { duration, .. }
            | Animation::Write { duration, .. }
            | Animation::Unwrite { duration, .. }
            | Animation::DrawBorderThenFill { duration, .. }
            | Animation::Transform { duration, .. }
            | Animation::ReplacementTransform { duration, .. }
            | Animation::TransformMatchingTex { duration, .. }
            | Animation::TransformMatchingShapes { duration, .. }
            | Animation::TransformFromCopy { duration, .. }
            | Animation::CrossFade { duration, .. }
            | Animation::MoveToTarget { duration, .. }
            | Animation::Restore { duration, .. }
            | Animation::FadeIn { duration, .. }
            | Animation::FadeOut { duration, .. }
            | Animation::Indicate { duration, .. }
            | Animation::ApplyWave { duration, .. }
            | Animation::Rotate { duration, .. }
            | Animation::ScaleInPlace { duration, .. }
            | Animation::Shift { duration, .. }
            | Animation::GrowFromCenter { duration, .. }
            | Animation::GrowFromEdge { duration, .. }
            | Animation::SpinInFromNothing { duration, .. }
            | Animation::FadeTransform { duration, .. }
            | Animation::ApplyMatrix { duration, .. }
            | Animation::MoveAlongPath { duration, .. }
            | Animation::WiggleOutThenIn { duration, .. }
            | Animation::MoveCamera { duration, .. }
            | Animation::Flash { duration, .. }
            | Animation::FocusOn { duration, .. }
            | Animation::Circumscribe { duration, .. }
            | Animation::Group { duration, .. } => *duration,
        }
    }

    /// Total durasi efektif, termasuk perhitungan otomatis kelompok.
    pub fn total_duration(&self) -> f32 {
        if let Animation::Group {
            kind,
            items,
            lag_ratio,
            duration,
        } = self
        {
            let n = items.len();
            if n == 0 {
                return 0.0;
            }
            if *duration > 0.0 {
                return *duration;
            }
            return match kind {
                GroupKind::Parallel => items
                    .iter()
                    .map(|a| a.total_duration())
                    .fold(0.0f32, f32::max),
                GroupKind::Succession => items.iter().map(|a| a.total_duration()).sum(),
                GroupKind::LaggedStart => {
                    let sub = items
                        .iter()
                        .map(|a| a.total_duration())
                        .fold(0.0f32, f32::max);
                    sub * (1.0 + (n as f32 - 1.0) * lag_ratio.max(0.0))
                }
            };
        }
        self.duration()
    }

    /// Padanan `self.play(anim, run_time=..., rate_func=...)`: salin
    /// animasi dengan durasi & rate function baru. Varian tanpa rate
    /// function (Wait/Flash/FocusOn/Circumscribe) dan [`Animation::Group`]
    /// hanya durasinya yang di-set.
    pub fn with_timing(mut self, duration: f32, rate_fn: RateFn) -> Animation {
        match &mut self {
            Animation::Create { duration: d, rate_fn: r, .. }
            | Animation::Write { duration: d, rate_fn: r, .. }
            | Animation::Unwrite { duration: d, rate_fn: r, .. }
            | Animation::DrawBorderThenFill { duration: d, rate_fn: r, .. }
            | Animation::Transform { duration: d, rate_fn: r, .. }
            | Animation::ReplacementTransform { duration: d, rate_fn: r, .. }
            | Animation::TransformMatchingTex { duration: d, rate_fn: r, .. }
            | Animation::TransformMatchingShapes { duration: d, rate_fn: r, .. }
            | Animation::TransformFromCopy { duration: d, rate_fn: r, .. }
            | Animation::CrossFade { duration: d, rate_fn: r, .. }
            | Animation::MoveToTarget { duration: d, rate_fn: r, .. }
            | Animation::Restore { duration: d, rate_fn: r, .. }
            | Animation::FadeIn { duration: d, rate_fn: r, .. }
            | Animation::FadeOut { duration: d, rate_fn: r, .. }
            | Animation::Indicate { duration: d, rate_fn: r, .. }
            | Animation::ApplyWave { duration: d, rate_fn: r, .. }
            | Animation::Rotate { duration: d, rate_fn: r, .. }
            | Animation::ScaleInPlace { duration: d, rate_fn: r, .. }
            | Animation::Shift { duration: d, rate_fn: r, .. }
            | Animation::GrowFromCenter { duration: d, rate_fn: r, .. }
            | Animation::GrowFromEdge { duration: d, rate_fn: r, .. }
            | Animation::SpinInFromNothing { duration: d, rate_fn: r, .. }
            | Animation::FadeTransform { duration: d, rate_fn: r, .. }
            | Animation::ApplyMatrix { duration: d, rate_fn: r, .. }
            | Animation::MoveAlongPath { duration: d, rate_fn: r, .. }
            | Animation::WiggleOutThenIn { duration: d, rate_fn: r, .. }
            | Animation::MoveCamera { duration: d, rate_fn: r, .. } => {
                *d = duration;
                *r = rate_fn;
            }
            Animation::Wait { duration: d, .. }
            | Animation::Flash { duration: d, .. }
            | Animation::FocusOn { duration: d, .. }
            | Animation::Circumscribe { duration: d, .. }
            | Animation::Group { duration: d, .. } => {
                *d = duration;
            }
        }
        self
    }

    /// Daftar index mobject yang jadi target animasi. `None` = tidak
    /// memodifikasi mobjects persisten (overlay / Wait / kamera).
    fn target_indices(&self, count: usize) -> Option<Vec<usize>> {
        match self {
            Animation::Wait { .. }
            | Animation::Flash { .. }
            | Animation::FocusOn { .. }
            | Animation::MoveCamera { .. } => None,
            Animation::Circumscribe { target, .. } => Some(indices_of(*target, count)),
            Animation::Transform { target, .. }
            | Animation::ReplacementTransform { target, .. }
            | Animation::TransformMatchingTex { target, .. }
            | Animation::TransformMatchingShapes { target, .. }
            | Animation::TransformFromCopy { target, .. }
            | Animation::CrossFade { target, .. }
            | Animation::MoveToTarget { target, .. }
            | Animation::Restore { target, .. }
            | Animation::Create { target, .. }
            | Animation::Write { target, .. }
            | Animation::Unwrite { target, .. }
            | Animation::DrawBorderThenFill { target, .. }
            | Animation::FadeIn { target, .. }
            | Animation::FadeOut { target, .. }
            | Animation::Indicate { target, .. }
            | Animation::ApplyWave { target, .. }
            | Animation::Rotate { target, .. }
            | Animation::ScaleInPlace { target, .. }
            | Animation::Shift { target, .. }
            | Animation::GrowFromCenter { target, .. }
            | Animation::GrowFromEdge { target, .. }
            | Animation::SpinInFromNothing { target, .. }
            | Animation::FadeTransform { target, .. }
            | Animation::ApplyMatrix { target, .. }
            | Animation::MoveAlongPath { target, .. }
            | Animation::WiggleOutThenIn { target, .. } => Some(indices_of(*target, count)),
            Animation::Group { .. } => None, // diekspansi di compile_timeline
        }
    }
}

fn indices_of(t: Target, count: usize) -> Vec<usize> {
    match t {
        Target::All => (0..count).collect(),
        Target::Index(i) => vec![i.min(count.saturating_sub(1))],
    }
}

// ---------------------------------------------------------------------------
// Timeline
// ---------------------------------------------------------------------------

/// Satu entri timeline: animasi leaf dengan jendela waktu absolut.
#[derive(Debug, Clone)]
pub struct TimelineEntry {
    pub anim: Animation,
    pub start: f32,
    pub duration: f32,
}

/// Ekspansi animasi (termasuk nested group) menjadi entries berjendela.
fn expand(anim: &Animation, start: f32, avail: f32, out: &mut Vec<TimelineEntry>) {
    let avail = avail.max(1e-6);
    match anim {
        Animation::Group {
            kind,
            items,
            lag_ratio,
            ..
        } => {
            let n = items.len();
            if n == 0 {
                return;
            }
            match kind {
                GroupKind::Parallel => {
                    for item in items {
                        expand(item, start, avail, out);
                    }
                }
                GroupKind::Succession => {
                    let total: f32 = items.iter().map(|a| a.total_duration()).sum();
                    let mut cursor = start;
                    for item in items {
                        let slice = if total > 0.0 {
                            avail * (item.total_duration() / total)
                        } else {
                            avail / n as f32
                        };
                        expand(item, cursor, slice, out);
                        cursor += slice;
                    }
                }
                GroupKind::LaggedStart => {
                    let lag = lag_ratio.clamp(0.0, 1.0);
                    let sub = avail / (1.0 + (n as f32 - 1.0) * lag);
                    for (i, item) in items.iter().enumerate() {
                        expand(item, start + i as f32 * lag * sub, sub, out);
                    }
                }
            }
        }
        leaf => out.push(TimelineEntry {
            anim: leaf.clone(),
            start,
            duration: avail,
        }),
    }
}

/// Kompilasi queue animasi menjadi timeline berjendela (urut mulai).
pub fn compile_timeline(initial: &[VMobject], animations: &[Animation]) -> Vec<TimelineEntry> {
    let _ = initial;
    let mut entries = Vec::new();
    let mut cursor = 0.0f32;
    for anim in animations {
        let total = anim.total_duration().max(1e-6);
        expand(anim, cursor, total, &mut entries);
        cursor += total;
    }
    // stabil: urut berdasarkan start; urutan input dipertahankan saat seri
    entries.sort_by(|a, b| a.start.total_cmp(&b.start));
    entries
}

/// State frame: mobjects persisten + overlays sementara + kamera
/// efektif (identitas bila tidak ada MoveCamera).
#[derive(Debug, Clone, Default)]
pub struct FrameState {
    pub mobjects: Vec<VMobject>,
    pub overlays: Vec<VMobject>,
    /// Kamera efektif pada waktu frame (interpolasi MoveCamera) —
    /// default identitas = tanpa efek proyeksi.
    pub camera: SceneCamera,
}

/// Hitung state mobjects + overlays pada waktu `t` (detik) sepanjang
/// timeline. Aturan:
/// - `t` sebelum jendela animasi -> state tidak diubah (bug fix: animasi
///   yang belum mulai tidak lagi mengganti mobject di p=0);
/// - `t` di dalam jendela -> apply dengan progress ter-clamp;
/// - `t` setelah jendela -> state final terkunci.
pub fn build_frame(initial: &[VMobject], entries: &[TimelineEntry], t: f32) -> FrameState {
    let mut current: Vec<VMobject> = initial.to_vec();
    let mut overlays: Vec<VMobject> = Vec::new();

    for entry in entries {
        if t < entry.start - 1e-9 {
            continue;
        }
        let dur = entry.duration.max(1e-6);
        let p = ((t - entry.start) / dur).clamp(0.0, 1.0);
        let anim = &entry.anim;

        // overlay-only animations
        match anim {
            Animation::Flash {
                point,
                color,
                line_length,
                num_lines,
                ..
            } => {
                overlays.push(flash_overlay(*point, *color, *line_length, *num_lines, p));
                continue;
            }
            Animation::FocusOn { point, color, .. } => {
                overlays.push(focus_overlay(*point, *color, p));
                continue;
            }
            Animation::Circumscribe {
                target: _,
                color,
                buff,
                ..
            } => {
                let idxs = anim.target_indices(current.len()).unwrap_or_default();
                if let Some(&i) = idxs.first() {
                    overlays.push(circumscribe_overlay(&current[i], *color, *buff, p));
                }
                continue;
            }
            Animation::Wait { .. } => continue,
            // MoveCamera: kamera dihitung oleh Scene (camera_at_time),
            // frame ini tidak menyentuh mobjects.
            Animation::MoveCamera { .. } => continue,
            Animation::Group { .. } => continue, // tidak pernah sampai sini
            _ => {}
        }

        let eased = (animation_rate(anim))(p);
        let indices = anim.target_indices(current.len());
        if let Some(list) = indices {
            for i in list {
                if i < current.len() {
                    current[i] = anim.apply_to(&current[i], eased);
                }
            }
        }
    }

    FrameState {
        mobjects: current,
        overlays,
        camera: crate::camera::camera_at_time(&SceneCamera::default(), entries, t),
    }
}

/// Kompatibilitas API lama: hanya mobjects (tanpa overlays).
pub fn build_frame_mobjects(
    initial: &[VMobject],
    animations: &[Animation],
    t: f32,
) -> Vec<VMobject> {
    let entries = compile_timeline(initial, animations);
    build_frame(initial, &entries, t).mobjects
}

/// Rate function suatu animasi (linear untuk overlay/Wait/kamera).
pub fn animation_rate(a: &Animation) -> RateFn {
    match a {
        Animation::Create { rate_fn, .. }
        | Animation::Write { rate_fn, .. }
        | Animation::Unwrite { rate_fn, .. }
        | Animation::DrawBorderThenFill { rate_fn, .. }
        | Animation::Transform { rate_fn, .. }
        | Animation::ReplacementTransform { rate_fn, .. }
        | Animation::TransformMatchingTex { rate_fn, .. }
        | Animation::TransformMatchingShapes { rate_fn, .. }
        | Animation::TransformFromCopy { rate_fn, .. }
        | Animation::CrossFade { rate_fn, .. }
        | Animation::MoveToTarget { rate_fn, .. }
        | Animation::Restore { rate_fn, .. }
        | Animation::FadeIn { rate_fn, .. }
        | Animation::FadeOut { rate_fn, .. }
        | Animation::Indicate { rate_fn, .. }
        | Animation::ApplyWave { rate_fn, .. }
        | Animation::Rotate { rate_fn, .. }
        | Animation::ScaleInPlace { rate_fn, .. }
        | Animation::Shift { rate_fn, .. }
        | Animation::GrowFromCenter { rate_fn, .. }
        | Animation::GrowFromEdge { rate_fn, .. }
        | Animation::SpinInFromNothing { rate_fn, .. }
        | Animation::FadeTransform { rate_fn, .. }
        | Animation::ApplyMatrix { rate_fn, .. }
        | Animation::MoveAlongPath { rate_fn, .. }
        | Animation::WiggleOutThenIn { rate_fn, .. }
        | Animation::MoveCamera { rate_fn, .. } => *rate_fn,
        Animation::Flash { .. } | Animation::FocusOn { .. } | Animation::Circumscribe { .. } => {
            rate_functions::linear
        }
        Animation::Wait { .. } | Animation::Group { .. } => rate_functions::linear,
    }
}

fn lerp_style(out: &mut VMobject, from: &VMobject, to: &VMobject, t: f32) {
    out.stroke_color = from.stroke_color.lerp(to.stroke_color, t);
    out.fill_color = from.fill_color.lerp(to.fill_color, t);
    out.fill_opacity = from.fill_opacity + (to.fill_opacity - from.fill_opacity) * t;
    out.stroke_opacity = from.stroke_opacity + (to.stroke_opacity - from.stroke_opacity) * t;
    out.stroke_width = from.stroke_width + (to.stroke_width - from.stroke_width) * t;
}

impl Animation {
    /// Terapkan animasi ke satu mobject pada progress `p` (0..1, sudah
    /// melalui rate function).
    fn apply_to(&self, m: &VMobject, p: f32) -> VMobject {
        match self {
            // Create/Write di family (MathTex/VGroup): glyph tergambar
            // berurutan mengikuti urutan DFS — padanan Write Manim.
            Animation::Create { .. } | Animation::Write { .. } => {
                if m.submobjects.is_empty() {
                    m.partial(p)
                } else {
                    m.partial_family(p)
                }
            }
            Animation::Unwrite { .. } => {
                // kebalikan create: ambil partial dari (1-p) ke 1.
                let un = m.partial_family(1.0 - p);
                if m.submobjects.is_empty() {
                    m.partial(1.0 - p)
                } else {
                    un
                }
            }
            Animation::DrawBorderThenFill { .. } => {
                let mut out = m.clone();
                if p < 0.5 {
                    // border digambar: stroke penuh, fill kosong
                    let pp = p / 0.5;
                    let mut border = if m.submobjects.is_empty() {
                        m.partial(pp)
                    } else {
                        m.partial_family(pp)
                    };
                    border.fill_opacity = 0.0;
                    border.stroke_opacity = m.stroke_opacity.max(1.0);
                    out = border;
                } else {
                    // fill menyusul
                    let fp = (p - 0.5) / 0.5;
                    out.fill_opacity = m.fill_opacity * fp;
                }
                out
            }
            Animation::Transform { to, .. } | Animation::ReplacementTransform { to, .. } => {
                let (a, b) = align_data(m, to);
                let mut out = a.interpolate_points(&b, p);
                lerp_style(&mut out, m, to, p);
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
                            lerp_style(&mut r, cm, ct, p);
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
            Animation::TransformMatchingTex { to, .. } => {
                let matched = crate::morph::MorphMatch::sequential(
                    if m.submobjects.is_empty() {
                        1
                    } else {
                        m.submobjects.len()
                    },
                    if to.submobjects.is_empty() {
                        1
                    } else {
                        to.submobjects.len()
                    },
                );
                crate::morph::morph_frame(m, to, &matched, p)
            }
            Animation::TransformMatchingShapes { to, .. } => {
                let matched = crate::morph::MorphMatch::geometric(m, to);
                crate::morph::morph_frame(m, to, &matched, p)
            }
            Animation::TransformFromCopy { from, .. } => {
                // target morphing dari salinan sumber + fade-in
                let (a, b) = align_data(from, m);
                let mut out = a.interpolate_points(&b, p);
                lerp_style(&mut out, from, m, p);
                out.scale_opacity(p);
                out
            }
            Animation::CrossFade { to, .. } => {
                // source fade-out & target fade-in tanpa morphing
                let mut src = m.clone();
                src.scale_opacity(1.0 - p);
                let mut dst = to.clone();
                dst.scale_opacity(p);
                VMobject::vgroup(vec![src, dst])
            }
            Animation::MoveToTarget { to, .. } => {
                // hanya bergerak: shift menuju center target
                let delta = to.center() - m.center();
                let mut out = m.clone();
                out.shift(delta * p);
                out
            }
            Animation::Restore { saved, .. } => {
                let (a, b) = align_data(m, saved);
                let mut out = a.interpolate_points(&b, p);
                lerp_style(&mut out, m, saved, p);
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
            Animation::Indicate {
                scale_factor,
                flash_color,
                ..
            } => {
                // envelope sin(pi*p): kembali ke state asli di ujung
                let env = (std::f32::consts::PI * p).sin();
                let factor = 1.0 + (scale_factor - 1.0) * env;
                let c = m.center();
                let mut out = m.mapped(|pt| c + (pt - c) * factor);
                out.stroke_color = m.stroke_color.lerp(*flash_color, env * 0.85);
                out
            }
            Animation::ApplyWave {
                amplitude, wiggles, ..
            } => {
                let env = (std::f32::consts::PI * p).sin();
                let (min, max) = match m.bounding_box() {
                    Some(b) => b,
                    None => return m.clone(),
                };
                let span = (max.x - min.x).max(1e-4);
                let phase = std::f32::consts::TAU * p;
                m.mapped(|pt| {
                    let xn = (pt.x - min.x) / span;
                    let disp =
                        amplitude * env * (std::f32::consts::TAU * wiggles * xn + phase).sin();
                    pt + UP * disp
                })
            }
            Animation::Rotate { angle, .. } => {
                let mut out = m.clone();
                out.rotate_about_center(angle * p);
                out
            }
            Animation::ScaleInPlace { factor, .. } => {
                let f = 1.0 + (factor - 1.0) * p;
                let c = m.center();
                m.mapped(|pt| c + (pt - c) * f)
            }
            Animation::Shift { vector, .. } => {
                let mut out = m.clone();
                out.shift(*vector * p);
                out
            }
            Animation::GrowFromCenter { .. } => {
                let c = m.center();
                m.mapped(|pt| c + (pt - c) * p)
            }
            Animation::GrowFromEdge { edge, .. } => {
                // titik kritis bounding box ke arah `edge` (padanan
                // `get_bounding_box_point(direction)` Manim)
                let (min, max) = match m.bounding_box() {
                    Some(b) => b,
                    None => return m.clone(),
                };
                let about = Point3D::new(
                    if edge.x > 0.0 {
                        max.x
                    } else if edge.x < 0.0 {
                        min.x
                    } else {
                        (min.x + max.x) / 2.0
                    },
                    if edge.y > 0.0 {
                        max.y
                    } else if edge.y < 0.0 {
                        min.y
                    } else {
                        (min.y + max.y) / 2.0
                    },
                    if edge.z > 0.0 {
                        max.z
                    } else if edge.z < 0.0 {
                        min.z
                    } else {
                        (min.z + max.z) / 2.0
                    },
                );
                m.mapped(|pt| about + (pt - about) * p)
            }
            Animation::SpinInFromNothing { angle, .. } => {
                let mut out = m.clone();
                let c = m.center();
                out.rotate_about_center(*angle * p);
                out.scale_about(p, c);
                out.stroke_opacity *= p;
                out.fill_opacity *= p;
                for sub in &mut out.submobjects {
                    sub.scale_opacity(p);
                }
                out
            }
            Animation::FadeTransform { to, .. } => {
                // source fade-out di posisinya; target fade-in sambil
                // bergeser dari posisi source ke posisinya sendiri
                let mut src = m.clone();
                src.scale_opacity(1.0 - p);
                let mut dst = to.clone();
                let delta = m.center() - to.center();
                dst.shift(delta * (1.0 - p));
                dst.scale_opacity(p);
                VMobject::vgroup(vec![src, dst])
            }
            Animation::ApplyMatrix { matrix, .. } => {
                // interpolasi linier entri: identitas -> matrix
                let m00 = 1.0 + (matrix[0][0] - 1.0) * p;
                let m01 = matrix[0][1] * p;
                let m10 = matrix[1][0] * p;
                let m11 = 1.0 + (matrix[1][1] - 1.0) * p;
                m.mapped(|pt| {
                    Point3D::new(
                        m00 * pt.x + m01 * pt.y,
                        m10 * pt.x + m11 * pt.y,
                        pt.z,
                    )
                })
            }
            Animation::MoveAlongPath { path, .. } => {
                // posisi terikat ke progress path
                let delta = path.point_at(p) - path.point_at(0.0);
                let mut out = m.clone();
                out.shift(delta);
                out
            }
            Animation::WiggleOutThenIn {
                scale_factor,
                rotation_angle,
                wiggles,
                ..
            } => {
                // env wiggle = 0 di kedua ujung -> bentuk asli kembali
                let w = rate_functions::wiggle(p, *wiggles);
                let f = 1.0 + scale_factor * w;
                let c = m.center();
                let mut out = m.mapped(|pt| c + (pt - c) * f);
                out.rotate_about_center(*rotation_angle * w);
                out
            }
            Animation::MoveCamera { .. } => m.clone(),
            Animation::Flash { .. }
            | Animation::FocusOn { .. }
            | Animation::Circumscribe { .. } => m.clone(),
            Animation::Wait { .. } | Animation::Group { .. } => m.clone(),
        }
    }
}

// ---------------------------------------------------------------------------
// Overlay builders
// ---------------------------------------------------------------------------

fn flash_overlay(
    point: Point3D,
    color: Rgba,
    line_length: f32,
    num_lines: usize,
    p: f32,
) -> VMobject {
    let n = num_lines.max(4);
    let opacity = (1.0 - p).max(0.0);
    let inner = line_length * 0.35;
    let outer = line_length * (0.35 + 0.65 * p);
    let mut lines = Vec::new();
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        let dir = Point3D::new(a.cos(), a.sin(), 0.0);
        let mut l = line(point + dir * inner, point + dir * outer);
        l.stroke_color = color;
        l.stroke_opacity = opacity;
        l.stroke_width = 3.0;
        lines.push(l);
    }
    VMobject::vgroup(lines)
}

fn focus_overlay(point: Point3D, color: Rgba, p: f32) -> VMobject {
    let radius = 0.08 + 0.6 * (1.0 - p);
    let mut c = circle(point, radius);
    c.stroke_color = color;
    c.stroke_width = 3.0;
    c.fill_opacity = 0.0;
    c.stroke_opacity = (std::f32::consts::PI * p).sin();
    c
}

fn circumscribe_overlay(target: &VMobject, color: Rgba, buff: f32, p: f32) -> VMobject {
    let (min, max) = match target.bounding_box() {
        Some(b) => b,
        None => return VMobject::new(),
    };
    let w = max.x - min.x + 2.0 * buff;
    let h = max.y - min.y + 2.0 * buff;
    let mut rect = rectangle(w, h);
    let center = (min + max) / 2.0;
    rect.move_to(center);
    rect.stroke_color = color;
    rect.stroke_width = 3.0;
    rect.fill_opacity = 0.0;
    // paruh pertama: digambar; paruh kedua: memudar
    if p < 0.6 {
        rect.stroke_opacity = 1.0;
        rect.partial(p / 0.6)
    } else {
        rect.stroke_opacity = 1.0 - (p - 0.6) / 0.4;
        rect
    }
}

// ---------------------------------------------------------------------------
// Builders — padanan pemanggilan `self.play(...)` dengan default Manim
// ---------------------------------------------------------------------------

/// Helper konstruksi dengan rate function default Manim (`smooth`).
pub mod builders {
    use super::*;

    const T: f32 = 1.0;

    pub fn create(target: usize) -> Animation {
        Animation::Create {
            target: Target::Index(target),
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn create_with(target: usize, duration: f32) -> Animation {
        Animation::Create {
            target: Target::Index(target),
            duration,
            rate_fn: rate_functions::smooth,
        }
    }

    /// Padanan `Write(...)` — duration 1.0.
    pub fn write(target: usize) -> Animation {
        Animation::Write {
            target: Target::Index(target),
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn write_with(target: usize, duration: f32) -> Animation {
        Animation::Write {
            target: Target::Index(target),
            duration,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn unwrite(target: usize) -> Animation {
        Animation::Unwrite {
            target: Target::Index(target),
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn draw_border_then_fill(target: usize) -> Animation {
        Animation::DrawBorderThenFill {
            target: Target::Index(target),
            duration: 1.5,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn transform(target: usize, to: VMobject) -> Animation {
        Animation::Transform {
            target: Target::Index(target),
            to,
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn transform_with(target: usize, to: VMobject, duration: f32) -> Animation {
        Animation::Transform {
            target: Target::Index(target),
            to,
            duration,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn replacement_transform(target: usize, to: VMobject) -> Animation {
        Animation::ReplacementTransform {
            target: Target::Index(target),
            to,
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    /// Padanan `TransformMatchingTex(a, b)` — duration 1.5.
    pub fn transform_matching_tex(target: usize, to: VMobject) -> Animation {
        Animation::TransformMatchingTex {
            target: Target::Index(target),
            to,
            duration: 1.5,
            rate_fn: rate_functions::smooth,
        }
    }

    /// Padanan `TransformMatchingShapes(a, b)` — duration 1.5.
    pub fn transform_matching_shapes(target: usize, to: VMobject) -> Animation {
        Animation::TransformMatchingShapes {
            target: Target::Index(target),
            to,
            duration: 1.5,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn transform_from_copy(source_index: usize, target: usize, source: VMobject) -> Animation {
        // `source` = salinan mobject sumber; diposisikan ke center target
        // oleh pemanggil bila perlu (state target dipakai apa adanya).
        let _ = source_index;
        Animation::TransformFromCopy {
            target: Target::Index(target),
            from: source,
            duration: 1.5,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn cross_fade(target: usize, to: VMobject) -> Animation {
        Animation::CrossFade {
            target: Target::Index(target),
            to,
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn move_to_target(target: usize, to: VMobject) -> Animation {
        Animation::MoveToTarget {
            target: Target::Index(target),
            to,
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn restore(target: usize, saved: VMobject) -> Animation {
        Animation::Restore {
            target: Target::Index(target),
            saved,
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn fade_in(target: usize) -> Animation {
        Animation::FadeIn {
            target: Target::Index(target),
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn fade_out(target: usize) -> Animation {
        Animation::FadeOut {
            target: Target::Index(target),
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn indicate(target: usize) -> Animation {
        Animation::Indicate {
            target: Target::Index(target),
            scale_factor: 1.2,
            flash_color: Rgba::YELLOW,
            duration: 2.0,
            rate_fn: rate_functions::there_and_back,
        }
    }

    pub fn apply_wave(target: usize) -> Animation {
        Animation::ApplyWave {
            target: Target::Index(target),
            amplitude: 0.6,
            wiggles: 2.0,
            duration: T,
            rate_fn: rate_functions::linear,
        }
    }

    pub fn rotate(target: usize, angle: f32) -> Animation {
        Animation::Rotate {
            target: Target::Index(target),
            angle,
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn scale_in_place(target: usize, factor: f32) -> Animation {
        Animation::ScaleInPlace {
            target: Target::Index(target),
            factor,
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn shift(target: usize, vector: Point3D) -> Animation {
        Animation::Shift {
            target: Target::Index(target),
            vector,
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    /// Padanan `GrowFromCenter(mobj)` — duration 0.5.
    pub fn grow_from_center(target: usize) -> Animation {
        Animation::GrowFromCenter {
            target: Target::Index(target),
            duration: 0.5,
            rate_fn: rate_functions::smooth,
        }
    }

    /// Padanan `GrowFromEdge(mobj, direction)` — duration 0.5.
    pub fn grow_from_edge(target: usize, edge: Point3D) -> Animation {
        Animation::GrowFromEdge {
            target: Target::Index(target),
            edge,
            duration: 0.5,
            rate_fn: rate_functions::smooth,
        }
    }

    /// Padanan `SpinInFromNothing(mobj)` — putar 180° + fade-in,
    /// duration 1.0.
    pub fn spin_in_from_nothing(target: usize) -> Animation {
        Animation::SpinInFromNothing {
            target: Target::Index(target),
            angle: std::f32::consts::PI,
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    /// Padanan `FadeTransform(a, b)` — duration 1.5.
    pub fn fade_transform(target: usize, to: VMobject) -> Animation {
        Animation::FadeTransform {
            target: Target::Index(target),
            to,
            duration: 1.5,
            rate_fn: rate_functions::smooth,
        }
    }

    /// Padanan `ApplyMatrix(mobj, matrix)` — duration 1.0.
    pub fn apply_matrix(target: usize, matrix: [[f32; 2]; 2]) -> Animation {
        Animation::ApplyMatrix {
            target: Target::Index(target),
            matrix,
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    /// Padanan `MoveAlongPath(mobj, path)` — duration 1.0.
    pub fn move_along_path(target: usize, path: MovePath) -> Animation {
        Animation::MoveAlongPath {
            target: Target::Index(target),
            path,
            duration: T,
            rate_fn: rate_functions::smooth,
        }
    }

    /// Padanan `WiggleOutThenIn(mobj)` — duration 2.0, rate linear
    /// (envelope `wiggle` yang menangani naik-turun).
    pub fn wiggle_out_then_in(target: usize) -> Animation {
        Animation::WiggleOutThenIn {
            target: Target::Index(target),
            scale_factor: 1.1,
            rotation_angle: 0.1 * std::f32::consts::TAU,
            wiggles: 2.0,
            duration: 2.0,
            rate_fn: rate_functions::linear,
        }
    }

    /// Padanan `MoveCamera(scene, camera)` — interpolasi kamera scene.
    pub fn move_camera(target: SceneCamera, duration: f32) -> Animation {
        Animation::MoveCamera {
            target,
            duration,
            rate_fn: rate_functions::smooth,
        }
    }

    pub fn flash(point: Point3D) -> Animation {
        Animation::Flash {
            point,
            color: Rgba::YELLOW,
            line_length: 0.6,
            num_lines: 12,
            duration: T,
        }
    }

    pub fn focus_on(point: Point3D) -> Animation {
        Animation::FocusOn {
            point,
            color: Rgba::YELLOW,
            duration: T,
        }
    }

    pub fn circumscribe(target: usize) -> Animation {
        Animation::Circumscribe {
            target: Target::Index(target),
            color: Rgba::YELLOW,
            buff: 0.2,
            duration: 1.5,
        }
    }

    pub fn wait(duration: f32) -> Animation {
        Animation::Wait { duration }
    }

    /// Padanan `AnimationGroup(*anims, run_time)`.
    pub fn animation_group(items: Vec<Animation>) -> Animation {
        Animation::Group {
            kind: GroupKind::Parallel,
            items,
            lag_ratio: 0.0,
            duration: 0.0,
        }
    }

    /// Padanan `Succession(*anims)`.
    pub fn succession(items: Vec<Animation>) -> Animation {
        Animation::Group {
            kind: GroupKind::Succession,
            items,
            lag_ratio: 0.0,
            duration: 0.0,
        }
    }

    /// Padanan `LaggedStart(*anims, lag_ratio)`.
    pub fn lagged_start(items: Vec<Animation>, lag_ratio: f32) -> Animation {
        Animation::Group {
            kind: GroupKind::LaggedStart,
            items,
            lag_ratio,
            duration: 0.0,
        }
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
    fn write_alias_same_as_create() {
        let m = remanim_core::mobject::VMobject::vgroup(vec![
            line(Point3D::ZERO, Point3D::new(1.0, 0.0, 0.0)),
            line(Point3D::new(2.0, 0.0, 0.0), Point3D::new(3.0, 0.0, 0.0)),
        ]);
        let w = builders::write(0);
        let at_half = w.apply_to(&m, 0.5);
        assert_eq!(at_half.submobjects[0].num_curves(), 1);
        assert_eq!(at_half.submobjects[1].num_curves(), 0);
    }

    #[test]
    fn unwrite_shrinks_from_end() {
        let g = remanim_core::mobject::VMobject::vgroup(vec![
            line(Point3D::ZERO, Point3D::new(1.0, 0.0, 0.0)),
            line(Point3D::new(2.0, 0.0, 0.0), Point3D::new(3.0, 0.0, 0.0)),
        ]);
        let u = builders::unwrite(0);
        let at_half = u.apply_to(&g, 0.5);
        // paruh pertama tergambar penuh, yang kedua mulai menghilang
        assert_eq!(at_half.submobjects[0].num_curves(), 1);
        assert!(at_half.submobjects[1].num_curves() < 1);
        let at_full = u.apply_to(&g, 1.0);
        assert_eq!(at_full.family_curve_count(), 0);
    }

    #[test]
    fn draw_border_then_fill_order() {
        let mut s = square(2.0);
        s.fill_opacity = 1.0;
        let a = builders::draw_border_then_fill(0);
        let mid = a.apply_to(&s, 0.25);
        assert!(
            mid.fill_opacity < 0.01,
            "fill harus kosong saat border digambar"
        );
        assert!(
            mid.num_curves() >= 1 && mid.num_curves() < 4,
            "border baru tergambar sebagian: {}",
            mid.num_curves()
        );
        let late = a.apply_to(&s, 0.9);
        assert!(late.fill_opacity > 0.5, "fill muncul di paruh kedua");
        let end = a.apply_to(&s, 1.0);
        assert!((end.fill_opacity - 1.0).abs() < 1e-6);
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
        let mid_anchor = at_half.points()[0];
        assert!(mid_anchor.length() < 3.0);
    }

    #[test]
    fn transform_from_copy_ends_at_target() {
        let target = circle(Point3D::new(4.0, 0.0, 0.0), 1.0);
        let from = square(2.0);
        let a = Animation::TransformFromCopy {
            target: Target::Index(0),
            from,
            duration: 1.0,
            rate_fn: rate_functions::linear,
        };
        let start = a.apply_to(&target, 0.0);
        assert!(
            start.stroke_opacity < 0.01 && start.fill_opacity < 0.01,
            "mulai invisible"
        );
        let end = a.apply_to(&target, 1.0);
        assert!((end.center() - target.center()).length() < 1e-4);
        assert!(end.stroke_opacity > 0.99);
    }

    #[test]
    fn cross_fade_blends_opacity() {
        let mut a_src = square(2.0);
        a_src.stroke_color = Rgba::BLUE;
        let mut b = circle(Point3D::ZERO, 1.0);
        b.stroke_color = Rgba::RED;
        let a = Animation::CrossFade {
            target: Target::Index(0),
            to: b.clone(),
            duration: 1.0,
            rate_fn: rate_functions::linear,
        };
        let mid = a.apply_to(&a_src, 0.5);
        // dua layer: source 0.5 + target 0.5
        assert_eq!(mid.submobjects.len(), 2);
        assert!((mid.submobjects[0].stroke_opacity - 0.5).abs() < 1e-6);
        assert!((mid.submobjects[1].stroke_opacity - 0.5).abs() < 1e-6);
        let end = a.apply_to(&a_src, 1.0);
        assert!(end.submobjects[0].stroke_opacity < 0.01);
        assert!(end.submobjects[1].stroke_opacity > 0.99);
    }

    #[test]
    fn indicate_restores_original() {
        let s = square(2.0);
        let a = builders::indicate(0);
        let peak = a.apply_to(&s, 0.5);
        let peak_max = peak.bounding_box().unwrap().1.y;
        assert!(
            peak_max > s.bounding_box().unwrap().1.y,
            "indicate membesar di tengah"
        );
        let end = a.apply_to(&s, 1.0);
        let (smin, smax) = s.bounding_box().unwrap();
        let (emin, emax) = end.bounding_box().unwrap();
        assert!(
            (smin.y - emin.y).abs() < 1e-4 && (smax.y - emax.y).abs() < 1e-4,
            "indicate harus kembali ke ukuran asli"
        );
    }

    #[test]
    fn apply_wave_displaces_and_returns() {
        let s = square(4.0);
        let a = Animation::ApplyWave {
            target: Target::Index(0),
            amplitude: 1.0,
            wiggles: 2.0,
            duration: 1.0,
            rate_fn: rate_functions::linear,
        };
        let mid = a.apply_to(&s, 0.25);
        let (smin, _) = s.bounding_box().unwrap();
        let (mmin, mmax) = mid.bounding_box().unwrap();
        let base_h = 4.0;
        assert!(mmax.y - mmin.y > base_h * 0.9, "gelombang mengubah bentuk");
        let end = a.apply_to(&s, 1.0);
        let (emin, _) = end.bounding_box().unwrap();
        assert!((emin.y - smin.y).abs() < 1e-4, "akhir = bentuk asli");
        let start = a.apply_to(&s, 0.0);
        let (tmin, _) = start.bounding_box().unwrap();
        assert!((tmin.y - smin.y).abs() < 1e-4, "awal = bentuk asli");
    }

    #[test]
    fn rotate_and_scale() {
        let l = line(Point3D::ZERO, Point3D::new(3.0, 0.0, 0.0));
        let a = Animation::Rotate {
            target: Target::Index(0),
            angle: std::f32::consts::FRAC_PI_2,
            duration: 1.0,
            rate_fn: rate_functions::linear,
        };
        let end = a.apply_to(&l, 1.0);
        let end_pts = end.points();
        // garis (0,0)->(3,0) dirotasi 90° terhadap center (1.5,0):
        // ujungnya sekarang di (1.5, 1.5)
        assert!(
            (end_pts[3].x - 1.5).abs() < 1e-4,
            "x akhir 1.5: {:?}",
            end_pts[3]
        );
        assert!(
            (end_pts[3].y - 1.5).abs() < 1e-4,
            "y akhir 1.5: {:?}",
            end_pts[3]
        );

        let mut s = square(2.0);
        s.move_to(Point3D::new(2.0, 0.0, 0.0));
        let sc = Animation::ScaleInPlace {
            target: Target::Index(0),
            factor: 2.0,
            duration: 1.0,
            rate_fn: rate_functions::linear,
        };
        let big = sc.apply_to(&s, 1.0);
        assert!((big.width() - 4.0).abs() < 1e-4);
        assert!((big.center().x - 2.0).abs() < 1e-4, "center tetap");
    }

    #[test]
    fn shift_and_move_to_target() {
        let s = square(2.0);
        let sh = Animation::Shift {
            target: Target::Index(0),
            vector: Point3D::new(3.0, 0.0, 0.0),
            duration: 1.0,
            rate_fn: rate_functions::linear,
        };
        let half = sh.apply_to(&s, 0.5);
        assert!((half.center().x - 1.5).abs() < 1e-4);

        let mut far = square(2.0);
        far.move_to(Point3D::new(8.0, 4.0, 0.0));
        let mv = Animation::MoveToTarget {
            target: Target::Index(0),
            to: far,
            duration: 1.0,
            rate_fn: rate_functions::linear,
        };
        let end = mv.apply_to(&s, 1.0);
        assert!((end.center().x - 8.0).abs() < 1e-4);
        assert!((end.width() - 2.0).abs() < 1e-4, "bentuk tidak berubah");
    }

    #[test]
    fn restore_returns_to_snapshot() {
        let orig = circle(Point3D::ZERO, 1.5);
        let mut moved = square(2.0);
        moved.move_to(Point3D::new(3.0, 2.0, 0.0));
        let r = Animation::Restore {
            target: Target::Index(0),
            saved: orig.clone(),
            duration: 1.0,
            rate_fn: rate_functions::linear,
        };
        let end = r.apply_to(&moved, 1.0);
        assert!((end.center() - orig.center()).length() < 1e-3);
        assert!(
            (end.width() - 3.0).abs() < 0.3,
            "bentuk kembali ke lingkaran"
        );
    }

    #[test]
    fn overlays_appear_only_when_active() {
        let s = square(2.0);
        let entries = vec![TimelineEntry {
            anim: Animation::Flash {
                point: Point3D::new(2.0, 2.0, 0.0),
                color: Rgba::YELLOW,
                line_length: 0.5,
                num_lines: 8,
                duration: 1.0,
            },
            start: 1.0,
            duration: 1.0,
        }];
        let f0 = build_frame(&[s.clone()], &entries, 0.0);
        assert!(f0.overlays.is_empty(), "belum mulai -> tanpa overlay");
        assert_eq!(f0.mobjects[0].num_curves(), 4, "mobject tak tersentuh");
        let fmid = build_frame(&[s.clone()], &entries, 1.5);
        assert_eq!(fmid.overlays.len(), 1);
        assert_eq!(fmid.overlays[0].submobjects.len(), 8, "12 -> 8 garis flash");
        let f0_ = build_frame(&[s.clone()], &entries, 1.0);
        assert_eq!(f0_.overlays.len(), 1);
    }

    #[test]
    fn circumscribe_overlay_draws_and_fades() {
        let s = square(2.0);
        let entries = vec![TimelineEntry {
            anim: Animation::Circumscribe {
                target: Target::Index(0),
                color: Rgba::YELLOW,
                buff: 0.3,
                duration: 1.0,
            },
            start: 0.0,
            duration: 1.0,
        }];
        let early = build_frame(&[s.clone()], &entries, 0.2);
        assert_eq!(early.overlays.len(), 1);
        // bingkai lebih besar dari target
        let (omin, omax) = early.overlays[0].bounding_box().unwrap();
        assert!((omax.x - omin.x) > 2.3);
        let late = build_frame(&[s.clone()], &entries, 0.95);
        assert!(late.overlays[0].stroke_opacity < 0.3, "memudar di akhir");
    }

    #[test]
    fn timeline_order_fixed() {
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

    #[test]
    fn not_started_animation_does_not_touch_state() {
        // regresi bug lama: Transform yang belum mulai mengganti jumlah
        // kurva mobject di p=0.
        let l = line(Point3D::ZERO, Point3D::new(4.0, 0.0, 0.0));
        let c = circle(Point3D::ZERO, 2.0);
        let anims = vec![builders::create(0), builders::transform(0, c)];
        let entries = compile_timeline(&[l.clone()], &anims);
        assert_eq!(entries.len(), 2, "kelompok leaf tetap leaf");
        assert!(
            (entries[1].start - 1.0).abs() < 1e-5,
            "transform mulai di t=1"
        );
        let f = build_frame(&[l.clone()], &entries, 0.999);
        assert_eq!(
            f.mobjects[0].num_curves(),
            1,
            "sebelum transform, line utuh"
        );
    }

    #[test]
    fn lagged_start_staggers_windows() {
        // dua mobject terpisah di scene, masing-masing fade_in
        let l1 = line(Point3D::ZERO, Point3D::new(1.0, 0.0, 0.0));
        let l2 = line(Point3D::new(2.0, 0.0, 0.0), Point3D::new(3.0, 0.0, 0.0));
        let group = builders::lagged_start(vec![builders::fade_in(0), builders::fade_in(1)], 0.5);
        assert!(
            (group.total_duration() - 1.5).abs() < 1e-5,
            "sub=1, lag=0.5 -> total 1.5"
        );
        let entries = compile_timeline(&[l1.clone(), l2.clone()], &[group]);
        assert_eq!(entries.len(), 2);
        assert!((entries[0].start - 0.0).abs() < 1e-5);
        assert!((entries[1].start - 0.5).abs() < 1e-5);
        // t=1.25: mobject0 penuh (selesai di t=1), mobject1 di p=0.75
        let f = build_frame(&[l1, l2], &entries, 1.25);
        assert!(
            (f.mobjects[0].stroke_opacity - 1.0).abs() < 1e-4,
            "mobject0 selesai"
        );
        assert!(
            f.mobjects[1].stroke_opacity > 0.2 && f.mobjects[1].stroke_opacity < 0.95,
            "mobject1 sedang fade: {}",
            f.mobjects[1].stroke_opacity
        );
    }

    #[test]
    fn succession_runs_sequentially() {
        let l = line(Point3D::ZERO, Point3D::new(2.0, 0.0, 0.0));
        let c = circle(Point3D::ZERO, 1.0);
        let sq = square(2.0);
        let group = builders::succession(vec![
            builders::transform(0, c),
            builders::transform_with(0, sq, 1.0),
        ]);
        assert!((group.total_duration() - 2.0).abs() < 1e-5);
        let entries = compile_timeline(&[l.clone()], &[group]);
        assert!((entries[0].start - 0.0).abs() < 1e-5);
        assert!((entries[1].start - 1.0).abs() < 1e-5);
        let mid = build_frame(&[l], &entries, 1.5);
        assert!(
            mid.mobjects[0].num_curves() >= 4,
            "di t=1.5 sudah morphing ke square"
        );
    }

    #[test]
    fn animation_group_parallel_same_window() {
        let l = line(Point3D::ZERO, Point3D::new(2.0, 0.0, 0.0));
        let c = circle(Point3D::ZERO, 1.0);
        let group =
            builders::animation_group(vec![builders::fade_in(0), builders::transform(0, c)]);
        let entries = compile_timeline(&[l.clone()], &[group]);
        assert_eq!(entries.len(), 2);
        assert!(
            (entries[0].start - entries[1].start).abs() < 1e-6,
            "paralel: jendela sama"
        );
        let f = build_frame(&[l], &entries, 0.5);
        assert!(f.mobjects[0].stroke_opacity > 0.3);
    }

    #[test]
    fn create_on_group_draws_sequentially() {
        let g = remanim_core::mobject::VMobject::vgroup(vec![
            line(Point3D::ZERO, Point3D::new(1.0, 0.0, 0.0)),
            line(Point3D::new(2.0, 0.0, 0.0), Point3D::new(3.0, 0.0, 0.0)),
        ]);
        let anim = builders::create(0);
        let at_half = anim.apply_to(&g, 0.5);
        assert_eq!(at_half.submobjects[0].num_curves(), 1);
        assert_eq!(at_half.submobjects[1].num_curves(), 0);
        let at_full = anim.apply_to(&g, 1.0);
        assert_eq!(at_full.submobjects[0].num_curves(), 1);
        assert_eq!(at_full.submobjects[1].num_curves(), 1);
    }

    #[test]
    fn fade_in_recurses_to_children() {
        let g = remanim_core::mobject::VMobject::vgroup(vec![line(
            Point3D::ZERO,
            Point3D::new(1.0, 0.0, 0.0),
        )]);
        let anim = builders::fade_in(0);
        let at_half = anim.apply_to(&g, 0.5);
        assert!((at_half.stroke_opacity - 0.5).abs() < 1e-6);
        assert!((at_half.submobjects[0].stroke_opacity - 0.5).abs() < 1e-6);
    }

    #[test]
    fn replacement_transform_matches_transform_visual() {
        let s = square(4.0);
        let c = circle(Point3D::ZERO, 2.0);
        let rt = builders::replacement_transform(0, c.clone());
        let tr = builders::transform(0, c.clone());
        let m1 = rt.apply_to(&s, 0.5);
        let m2 = tr.apply_to(&s, 0.5);
        assert_eq!(m1.num_curves(), m2.num_curves());
    }

    // ------------------------------------------------------------------
    // Animasi baru
    // ------------------------------------------------------------------

    fn approx_pt(a: Point3D, b: Point3D) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn grow_from_center_scales_from_dot_to_full() {
        let s = square(2.0);
        let a = builders::grow_from_center(0);
        let p0 = a.apply_to(&s, 0.0);
        let (mn, mx) = p0.bounding_box().unwrap();
        assert!(
            (mx - mn).length() < 1e-4,
            "p=0: seluruh titik di center (dot)"
        );
        let mid = a.apply_to(&s, 0.5);
        let (mn, mx) = mid.bounding_box().unwrap();
        assert!((mx.x - mn.x - 1.0).abs() < 1e-4, "p=0.5: separuh ukuran");
        let p1 = a.apply_to(&s, 1.0);
        assert!((p1.width() - 2.0).abs() < 1e-4, "p=1: ukuran penuh");
        assert!(
            approx_pt(p1.center(), s.center()),
            "center tetap di tempatnya"
        );
    }

    #[test]
    fn grow_from_edge_scales_about_edge_point() {
        let s = square(2.0); // bbox (-1,-1)..(1,1)
        let a = builders::grow_from_edge(0, Point3D::new(1.0, 0.0, 0.0)); // kanan
        let p0 = a.apply_to(&s, 0.0);
        // seluruh titik runtuh ke titik kritis kanan (1, 0)
        assert!(approx_pt(p0.center(), Point3D::new(1.0, 0.0, 0.0)));
        let p1 = a.apply_to(&s, 1.0);
        let (mn, _) = p1.bounding_box().unwrap();
        assert!(
            (mn.x - (-1.0)).abs() < 1e-4,
            "p=1: tepi kanan tetap menempel, kembali ke bentuk asli"
        );
        let mid = a.apply_to(&s, 0.5);
        let (mn, mx) = mid.bounding_box().unwrap();
        assert!(
            (mx.x - 1.0).abs() < 1e-4 && (mx.x - mn.x - 1.0).abs() < 1e-4,
            "p=0.5: tumbuh dari tepi kanan"
        );
    }

    #[test]
    fn spin_in_from_nothing_rotates_and_fades() {
        let l = line(Point3D::ZERO, Point3D::new(2.0, 0.0, 0.0));
        let a = builders::spin_in_from_nothing(0);
        let p0 = a.apply_to(&l, 0.0);
        assert!(
            p0.stroke_opacity < 0.01 && p0.fill_opacity < 0.01,
            "p=0: invisible"
        );
        let (mn0, mx0) = p0.bounding_box().unwrap();
        assert!(
            (mx0 - mn0).length() < 1e-4,
            "p=0: runtuh di center (bbox degenerate)"
        );
        let mid = a.apply_to(&l, 0.5);
        assert!(
            mid.stroke_opacity > 0.4 && mid.stroke_opacity < 0.6,
            "p=0.5: setengah terlihat"
        );
        let p1 = a.apply_to(&l, 1.0);
        assert!(p1.stroke_opacity > 0.99, "p=1: opacity penuh");
        // diputar PI tentang center (1,0): anchor awal (0,0) -> (2,0)
        let pts = p1.points();
        assert!(
            approx_pt(pts[0], Point3D::new(2.0, 0.0, 0.0)),
            "rotasi 180°: {pts:?}"
        );
        assert!(approx_pt(pts[3], Point3D::ZERO));
    }

    #[test]
    fn fade_transform_crossfades_with_shift() {
        let src = square(2.0); // center (0,0)
        let mut dst = circle(Point3D::ZERO, 1.0);
        dst.move_to(Point3D::new(4.0, 0.0, 0.0));
        let a = Animation::FadeTransform {
            target: Target::Index(0),
            to: dst,
            duration: 1.0,
            rate_fn: rate_functions::linear,
        };
        let p0 = a.apply_to(&src, 0.0);
        assert_eq!(p0.submobjects.len(), 2);
        assert!(p0.submobjects[0].stroke_opacity > 0.99, "source terlihat");
        assert!(p0.submobjects[1].stroke_opacity < 0.01, "target invisible");
        assert!(
            approx_pt(p0.submobjects[1].center(), src.center()),
            "p=0: target masih di posisi source"
        );
        let mid = a.apply_to(&src, 0.5);
        assert!(
            (mid.submobjects[0].stroke_opacity - 0.5).abs() < 1e-6
                && (mid.submobjects[1].stroke_opacity - 0.5).abs() < 1e-6,
            "p=0.5: crossfade setengah"
        );
        // target setengah jalan menuju posisinya sendiri
        assert!(
            (mid.submobjects[1].center().x - 2.0).abs() < 1e-4,
            "p=0.5: target di x=2"
        );
        let p1 = a.apply_to(&src, 1.0);
        assert!(p1.submobjects[0].stroke_opacity < 0.01, "source hilang");
        assert!(p1.submobjects[1].stroke_opacity > 0.99, "target muncul");
        assert!(
            approx_pt(p1.submobjects[1].center(), Point3D::new(4.0, 0.0, 0.0)),
            "p=1: target di posisi sendiri"
        );
    }

    #[test]
    fn apply_matrix_transforms_points_progressively() {
        // garis dengan anchor jelas: (-1,-1) -> (1,-1) (anchor di
        // points[0] dan points[3])
        let s = line(Point3D::new(-1.0, -1.0, 0.0), Point3D::new(1.0, -1.0, 0.0));
        // matriks swap: (x, y) -> (y, x)
        let matrix = [[0.0f32, 1.0], [1.0, 0.0]];
        let a = builders::apply_matrix(0, matrix);
        let p0 = a.apply_to(&s, 0.0);
        assert!(
            approx_pt(p0.points()[0], s.points()[0]),
            "p=0: identitas (tak berubah)"
        );
        let mid = a.apply_to(&s, 0.5);
        // entri di t=0.5: [[0.5, 0.5], [0.5, 0.5]] -> titik (1,-1) -> (0,0)
        let q = mid.points()[3];
        assert!(approx_pt(q, Point3D::ZERO), "p=0.5 entri setengah: {q:?}");
        let p1 = a.apply_to(&s, 1.0);
        // (x, y) -> (y, x): anchor awal (-1,-1) tetap; anchor akhir
        // (1,-1) -> (-1,1)
        let pts = p1.points();
        assert!(approx_pt(pts[0], Point3D::new(-1.0, -1.0, 0.0)));
        assert!(approx_pt(pts[3], Point3D::new(-1.0, 1.0, 0.0)));
    }

    #[test]
    fn move_along_path_curve_binds_position_to_t() {
        let s = square(2.0);
        let path = remanim_core::bezier::CubicBezier {
            p0: Point3D::ZERO,
            p1: Point3D::new(1.0, 0.0, 0.0),
            p2: Point3D::new(2.0, 0.0, 0.0),
            p3: Point3D::new(3.0, 0.0, 0.0),
        };
        let a = Animation::MoveAlongPath {
            target: Target::Index(0),
            path: MovePath::Curve(path),
            duration: 1.0,
            rate_fn: rate_functions::linear,
        };
        let p0 = a.apply_to(&s, 0.0);
        assert!(
            approx_pt(p0.center(), s.center()),
            "p=0: offset nol (di tempat)"
        );
        let mid = a.apply_to(&s, 0.5);
        // path(0.5) = 1.5, path(0) = 0 -> shift x +1.5
        assert!((mid.center().x - 1.5).abs() < 1e-4, "p=0.5: x = 1.5");
        assert!(
            (mid.width() - 2.0).abs() < 1e-4,
            "bentuk tidak berubah"
        );
        let p1 = a.apply_to(&s, 1.0);
        assert!((p1.center().x - 3.0).abs() < 1e-4, "p=1: ujung path");
    }

    #[test]
    fn move_along_path_points_polyline() {
        let s = square(2.0);
        let a = Animation::MoveAlongPath {
            target: Target::Index(0),
            path: MovePath::Points(vec![
                Point3D::ZERO,
                Point3D::new(2.0, 0.0, 0.0),
                Point3D::new(2.0, 2.0, 0.0),
            ]),
            duration: 1.0,
            rate_fn: rate_functions::linear,
        };
        let mid = a.apply_to(&s, 0.5);
        // t=0.5 -> tepat titik tengah poliline (2, 0)
        assert!(
            approx_pt(mid.center(), Point3D::new(2.0, 0.0, 0.0)),
            "p=0.5: {mid:?}"
        );
        let p1 = a.apply_to(&s, 1.0);
        assert!(
            approx_pt(p1.center(), Point3D::new(2.0, 2.0, 0.0)),
            "p=1: ujung poliline"
        );
    }

    #[test]
    fn move_path_point_at_helpers() {
        let curve = MovePath::Curve(remanim_core::bezier::CubicBezier {
            p0: Point3D::ZERO,
            p1: Point3D::new(1.0, 0.0, 0.0),
            p2: Point3D::new(2.0, 0.0, 0.0),
            p3: Point3D::new(3.0, 0.0, 0.0),
        });
        assert!(approx_pt(curve.point_at(0.0), Point3D::ZERO));
        assert!(approx_pt(curve.point_at(1.0), Point3D::new(3.0, 0.0, 0.0)));
        let pts = MovePath::Points(vec![Point3D::ZERO, Point3D::new(4.0, 0.0, 0.0)]);
        assert!(approx_pt(pts.point_at(0.25), Point3D::new(1.0, 0.0, 0.0)));
        assert!(approx_pt(pts.point_at(0.0), Point3D::ZERO));
        // path kosong -> origin (aman)
        assert!(approx_pt(MovePath::Points(vec![]).point_at(0.5), Point3D::ZERO));
    }

    #[test]
    fn wiggle_out_then_in_shakes_and_returns() {
        let s = square(2.0);
        let a = builders::wiggle_out_then_in(0);
        let p0 = a.apply_to(&s, 0.0);
        assert!(
            approx_pt(p0.points()[0], s.points()[0]),
            "p=0: bentuk asli"
        );
        let mid = a.apply_to(&s, 0.25);
        // t=0.25: wiggle = 0.5 -> scale 1 + 1.1*0.5 = 1.55; rotasi
        // 0.1*TAU*0.5 rad. Diagonal bbox persegi ter-rotasi: s(|cos|+|sin|)*sqrt2
        let (mn, mx) = mid.bounding_box().unwrap();
        let diag = (mx - mn).length();
        let th = 0.1 * std::f32::consts::TAU * 0.5;
        let expected = 3.1 * (th.cos() + th.sin()) * (2.0f32).sqrt();
        assert!(
            (diag - expected).abs() < 1e-2,
            "p=0.25: diagonal ter-scale saat getar (diag = {diag}, want {expected})"
        );
        // dirotasi sedikit: anchor pertama tak lagi di (-1,-1)
        assert!(!approx_pt(mid.points()[0], s.points()[0]));
        let p1 = a.apply_to(&s, 1.0);
        assert!(
            approx_pt(p1.points()[0], s.points()[0]),
            "p=1: kembali persis bentuk asli"
        );
    }

    #[test]
    fn new_anims_not_started_do_not_touch_state() {
        // animasi yang belum mulai tidak mengubah mobjects (regresi
        // bug timeline) — cek untuk varian baru.
        let s = square(2.0);
        let target = circle(Point3D::ZERO, 1.5);
        let anims = vec![
            builders::wait(1.0),
            builders::grow_from_center(0),
            builders::grow_from_edge(0, Point3D::new(0.0, -1.0, 0.0)),
            builders::spin_in_from_nothing(0),
            builders::fade_transform(0, target.clone()),
            builders::apply_matrix(0, [[2.0, 0.0], [0.0, 2.0]]),
            Animation::MoveAlongPath {
                target: Target::Index(0),
                path: MovePath::Points(vec![Point3D::new(5.0, 5.0, 0.0)]),
                duration: 1.0,
                rate_fn: rate_functions::linear,
            },
            builders::wiggle_out_then_in(0),
        ];
        let entries = compile_timeline(&[s.clone()], &anims);
        let f = build_frame(&[s.clone()], &entries, 0.5); // semua belum mulai
        assert_eq!(
            f.mobjects[0].family_curve_count(),
            s.family_curve_count(),
            "jumlah kurva utuh"
        );
        let (mn, mx) = f.mobjects[0].bounding_box().unwrap();
        let (sn, sx) = s.bounding_box().unwrap();
        assert!(
            approx_pt(mn, sn) && approx_pt(mx, sx),
            "posisi & ukuran asli saat belum mulai"
        );
        assert!((f.mobjects[0].stroke_opacity - 1.0).abs() < 1e-6);
    }

    #[test]
    fn new_anims_complete_to_stable_end_states() {
        // setelah semua animasi selesai, mobject kembali utuh & terlihat
        // (matriks dipilih rotasi 90° — persegi invarian, ukuran tetap).
        let s = square(2.0);
        let anims = vec![
            builders::grow_from_center(0),
            builders::spin_in_from_nothing(0),
            builders::apply_matrix(0, [[0.0, -1.0], [1.0, 0.0]]),
            builders::wiggle_out_then_in(0),
        ];
        let entries = compile_timeline(&[s.clone()], &anims);
        let f = build_frame(&[s.clone()], &entries, 100.0);
        assert!(
            (f.mobjects[0].width() - 2.0).abs() < 1e-4,
            "grow+wiggle kembali ke ukuran asli (width {})",
            f.mobjects[0].width()
        );
        assert!(
            (f.mobjects[0].stroke_opacity - 1.0).abs() < 1e-6,
            "spin-in selesai: opacity penuh"
        );
    }

    #[test]
    fn move_camera_animation_does_not_touch_mobjects() {
        // MoveCamera di timeline tidak mengubah mobjects & kamera
        // tersedia di FrameState.
        let s = square(2.0);
        let cam_target = SceneCamera {
            zoom: 3.0,
            pan: Point3D::new(1.0, 1.0, 0.0),
            theta: 0.0,
            phi: 0.0,
        };
        let anims = vec![builders::move_camera(cam_target, 2.0)];
        let entries = compile_timeline(&[s.clone()], &anims);
        let f = build_frame(&[s.clone()], &entries, 1.0);
        assert_eq!(
            f.mobjects[0].family_curve_count(),
            s.family_curve_count(),
            "mobjects tak tersentuh"
        );
        assert!(
            (f.camera.zoom - 2.0).abs() < 1e-4,
            "camera di FrameState diinterpolasi (zoom {})",
            f.camera.zoom
        );
        let _ = cam_target;
    }

    #[test]
    fn with_timing_overrides_leaf_and_group() {
        let leaf = builders::grow_from_center(0).with_timing(2.5, rate_functions::linear);
        assert!((leaf.duration() - 2.5).abs() < 1e-6);
        match leaf {
            Animation::GrowFromCenter { rate_fn, .. } => {
                assert!(rate_fn as *const () as usize == rate_functions::linear as *const () as usize);
            }
            other => panic!("varian salah: {other:?}"),
        }
        let group = builders::lagged_start(vec![builders::fade_in(0)], 0.5)
            .with_timing(5.0, rate_functions::smooth);
        assert!(
            (group.total_duration() - 5.0).abs() < 1e-6,
            "group: duration override menang"
        );
        let wait = Animation::Wait { duration: 1.0 }.with_timing(7.0, rate_functions::smooth);
        assert!((wait.duration() - 7.0).abs() < 1e-6);
    }
}
