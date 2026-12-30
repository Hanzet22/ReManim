//! VectorField — padanan `manim.mobject.vector_field.ArrowVectorField`
//! (ManimCE), disederhanakan untuk pipeline raster 2D.
//!
//! Grid titik sampel dibangun di atas `x_range`/`y_range` (inklusif di
//! kedua ujung bila span kelipatan `step_length`), tiap sampel
//! dievaluasi lewat `func(x, y) -> [vx, vy]`, lalu digambar sebagai
//! [`crate::mobjects::arrow`] dengan ekor di titik sampel dan ujung
//! mengarah ke vektor. Panjang panah = magnitude (di-clamp ke
//! `magnitude_range`) yang diumpankan ke `length_func`; warna panah
//! dipetakan dari magnitude melalui gradient stop (semantik sama dengan
//! [`crate::colors::color_gradient`], diinterpolasi kontinu).
//!
//! Keputusan desain yang menyimpang dari ManimCE (disengaja):
//! - Vektor nol / non-finite (NaN/inf) **dilewati** (tanpa panah).
//!   Hasil visual sama dengan ManimCE yang menggambar panah degenerate
//!   tak terlihat, tapi grid tetap bersih.
//! - `magnitude_range` otomatis = min..max magnitude seluruh sampel
//!   (termasuk vektor nol) bila tidak diberikan — padanan
//!   `get_magnitude_range` ManimCE. Rentang degenerate (min == max,
//!   mis. bidang seragam) memetakan semua panah ke warna pertama
//!   gradient (padanan `inverse_interpolate` Manim yang menghasilkan
//!   NaN -> alpha 0).
//! - Jumlah sampel dibatasi `MAX_SAMPLES_PER_AXIS` per sumbu (guard
//!   untuk `step_length` sangat kecil); grid terpotong lebih awal bila
//!   tercapai.
//! - `length_func` default **linier** (padanan `lambda norm: norm`
//!   ManimCE); [`sqrt_length_func`] disediakan sebagai alternatif
//!   "sqrt-ish" untuk menekan bidang bermagnitude besar.

use crate::colors::{BLUE_C, GREEN_C, RED_C};
use crate::mobject::{Rgba, VMobject};
use crate::mobjects::{arrow, DEFAULT_ARROW_TIP_LENGTH};
use crate::point::Point3D;

// ---------------------------------------------------------------------------
// Konstanta & length function bawaan
// ---------------------------------------------------------------------------

/// Langkah grid default (ManimCE memakai 0.5 pada rentang default).
pub const DEFAULT_STEP_LENGTH: f64 = 0.5;

/// Gradient warna default: biru (magnitude kecil) -> hijau -> merah
/// (magnitude besar). Penyederhanaan gradient default ManimCE
/// `[BLUE_E, GREEN, YELLOW, ORANGE, RED]`.
pub const DEFAULT_COLOR_GRADIENT: [Rgba; 3] = [BLUE_C, GREEN_C, RED_C];

/// Lebar stroke panah default (default `Arrow` ManimCE).
pub const DEFAULT_VECTOR_FIELD_STROKE_WIDTH: f32 = 6.0;

/// Vektor dengan magnitude di bawah epsilon ini dianggap nol -> dilewati.
const ZERO_NORM_EPS: f64 = 1e-12;

/// Batas jumlah sampel per sumbu (guard `step_length` sangat kecil).
const MAX_SAMPLES_PER_AXIS: usize = 2048;

/// Length function linier (default ManimCE `lambda norm: norm`): panjang
/// panah = magnitude setelah di-clamp ke `magnitude_range`.
pub fn linear_length_func(norm: f64) -> f64 {
    norm
}

/// Length function akar kuadrat: panjang panah = `sqrt(magnitude)` —
/// menekan rentang panjang pada bidang bermagnitude besar.
pub fn sqrt_length_func(norm: f64) -> f64 {
    norm.sqrt()
}

// ---------------------------------------------------------------------------
// VectorField
// ---------------------------------------------------------------------------

/// Bidang vektor panah 2D — padanan `ArrowVectorField` ManimCE.
///
/// Konfigurasi disimpan sebagai field pub (gaya [`crate::axes::NumberLine`]);
/// gunakan [`VectorField::new`] + setter `with_*` (builder) lalu
/// [`VectorField::build`] untuk menghasilkan [`VMobject`] berisi satu
/// panah per sampel grid.
///
/// Catatan: struct ini sengaja tidak `Clone`/`Debug` karena menyimpan
/// `Box<dyn Fn>` (fungsi bidang & length function).
pub struct VectorField {
    /// Fungsi bidang: `f(x, y) -> [vx, vy]` (f64, deterministik).
    pub func: Box<dyn Fn(f64, f64) -> [f64; 2]>,
    /// Rentang grid x `(min, max)` — inklusif bila span kelipatan step.
    pub x_range: (f64, f64),
    /// Rentang grid y `(min, max)` — inklusif bila span kelipatan step.
    pub y_range: (f64, f64),
    /// Langkah grid kedua sumbu (unit scene).
    pub step_length: f64,
    /// Rentang magnitude `(min, max)` untuk clamp panjang & pemetaan
    /// warna; `None` = otomatis dari sampel grid. Terbalik dinormalisasi.
    pub magnitude_range: Option<(f64, f64)>,
    /// Pemetaan magnitude (ter-clamp) -> panjang panah (unit scene).
    /// Default [`linear_length_func`].
    pub length_func: Box<dyn Fn(f64) -> f64>,
    /// Stop warna gradient (interpolasi kontinu per magnitude).
    /// Default [`DEFAULT_COLOR_GRADIENT`].
    pub color_gradient: Vec<Rgba>,
    /// Opacity panah (stroke shaft & fill tip).
    pub opacity: f32,
    /// Lebar stroke shaft panah.
    pub stroke_width: f32,
    /// Panjang tip tiap panah (di-clamp oleh [`crate::mobjects::arrow`]
    /// untuk panah pendek).
    pub tip_length: f32,
}

impl VectorField {
    /// Konstruktor default: `step_length` [`DEFAULT_STEP_LENGTH`],
    /// `magnitude_range` otomatis, `length_func` linier, gradient
    /// [`DEFAULT_COLOR_GRADIENT`], opacity 1.0, stroke
    /// [`DEFAULT_VECTOR_FIELD_STROKE_WIDTH`], tip
    /// [`DEFAULT_ARROW_TIP_LENGTH`].
    pub fn new(
        func: impl Fn(f64, f64) -> [f64; 2] + 'static,
        x_range: (f64, f64),
        y_range: (f64, f64),
    ) -> Self {
        Self {
            func: Box::new(func),
            x_range,
            y_range,
            step_length: DEFAULT_STEP_LENGTH,
            magnitude_range: None,
            length_func: Box::new(linear_length_func),
            color_gradient: DEFAULT_COLOR_GRADIENT.to_vec(),
            opacity: 1.0,
            stroke_width: DEFAULT_VECTOR_FIELD_STROKE_WIDTH,
            tip_length: DEFAULT_ARROW_TIP_LENGTH,
        }
    }

    /// Atur langkah grid kedua sumbu.
    pub fn with_step_length(mut self, step_length: f64) -> Self {
        self.step_length = step_length;
        self
    }

    /// Atur rentang magnitude eksplisit `(min, max)`; magnitude di luar
    /// rentang di-clamp (menentukan panjang & warna panah). Bila tidak
    /// dipanggil, rentang otomatis dari min/max magnitude sampel grid.
    /// Rentang terbalik dinormalisasi otomatis.
    pub fn with_magnitude_range(mut self, magnitude_range: (f64, f64)) -> Self {
        self.magnitude_range = Some(magnitude_range);
        self
    }

    /// Atur length function (magnitude ter-clamp -> panjang panah).
    /// Lihat [`linear_length_func`] / [`sqrt_length_func`].
    pub fn with_length_func(mut self, f: impl Fn(f64) -> f64 + 'static) -> Self {
        self.length_func = Box::new(f);
        self
    }

    /// Atur stop warna gradient (slice kosong -> panah putih).
    pub fn with_color_gradient(mut self, stops: &[Rgba]) -> Self {
        self.color_gradient = stops.to_vec();
        self
    }

    /// Atur opacity panah (stroke shaft & fill tip).
    pub fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }

    /// Atur lebar stroke shaft panah.
    pub fn with_stroke_width(mut self, stroke_width: f32) -> Self {
        self.stroke_width = stroke_width;
        self
    }

    /// Atur panjang tip tiap panah.
    pub fn with_tip_length(mut self, tip_length: f32) -> Self {
        self.tip_length = tip_length;
        self
    }

    /// Bangun [`VMobject`]: VGroup berisi satu panah per sampel grid
    /// (urutan iterasi: x luar, y dalam). Vektor nol / non-finite
    /// dilewati; ekor panah tepat di titik grid (ujung panah boleh
    /// keluar dari rentang — sifat fisik bidang).
    pub fn build(&self) -> VMobject {
        let xs = axis_samples(self.x_range, self.step_length);
        let ys = axis_samples(self.y_range, self.step_length);
        if xs.is_empty() || ys.is_empty() {
            return VMobject::new();
        }
        // evaluasi seluruh sampel sekali (satu pemanggilan func per titik)
        let mut vectors = Vec::with_capacity(xs.len() * ys.len());
        for &x in &xs {
            for &y in &ys {
                let [vx, vy] = (self.func)(x, y);
                vectors.push((x, y, vx, vy));
            }
        }
        let (m_min, m_max) = self.effective_magnitude_range(&vectors);
        let mut arrows = Vec::with_capacity(vectors.len());
        for &(x, y, vx, vy) in &vectors {
            let norm = (vx * vx + vy * vy).sqrt();
            if !norm.is_finite() || norm < ZERO_NORM_EPS {
                continue; // vektor nol / NaN / inf -> tanpa panah
            }
            let clamped = norm.clamp(m_min, m_max);
            let t = if m_max > m_min {
                ((clamped - m_min) / (m_max - m_min)).clamp(0.0, 1.0)
            } else {
                // rentang degenerate (min == max) -> alpha 0,
                // padanan inverse_interpolate Manim yang NaN
                0.0
            };
            let length = ((self.length_func)(clamped)).max(0.0) as f32;
            let tail = Point3D::new(x as f32, y as f32, 0.0);
            let dir = Point3D::new((vx / norm) as f32, (vy / norm) as f32, 0.0);
            let mut a = arrow(tail, tail + dir * length, self.tip_length);
            let c = gradient_color_at(&self.color_gradient, t as f32);
            if let Some(shaft) = a.submobjects.first_mut() {
                shaft.stroke_color = c;
                shaft.stroke_width = self.stroke_width;
                shaft.stroke_opacity = self.opacity;
            }
            if let Some(tip) = a.submobjects.get_mut(1) {
                tip.fill_color = c;
                tip.fill_opacity = self.opacity;
            }
            arrows.push(a);
        }
        VMobject::vgroup(arrows)
    }

    /// Rentang magnitude efektif: `magnitude_range` eksplisit (bila
    /// terbalik ditukar) atau otomatis min..max magnitude seluruh
    /// sampel (termasuk vektor nol; padanan `get_magnitude_range`
    /// ManimCE).
    fn effective_magnitude_range(&self, vectors: &[(f64, f64, f64, f64)]) -> (f64, f64) {
        if let Some(r) = self.magnitude_range {
            return if r.0 <= r.1 { r } else { (r.1, r.0) };
        }
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for &(_x, _y, vx, vy) in vectors {
            let m = (vx * vx + vy * vy).sqrt();
            if m.is_finite() {
                lo = lo.min(m);
                hi = hi.max(m);
            }
        }
        if hi > lo {
            (lo, hi)
        } else if lo.is_finite() {
            (lo, lo) // semua magnitude sama (mis. bidang seragam)
        } else {
            (0.0, 1.0) // tidak ada sampel finite; tidak terpakai
        }
    }
}

// ---------------------------------------------------------------------------
// Helper
// ---------------------------------------------------------------------------

/// Sampel grid satu sumbu: `min..=max` berjarak `step` — pola sama dengan
/// [`crate::axes::NumberLine::tick_values`]: jumlah interval = round(span /
/// step) sehingga ujung maksimum ikut bila span kelipatan step (robust
/// terhadap noise float), titik di luar `max` dibuang. Rentang terbalik
/// atau step non-positif -> kosong. Dibatasi `MAX_SAMPLES_PER_AXIS`.
fn axis_samples(range: (f64, f64), step: f64) -> Vec<f64> {
    let (min, max) = range;
    if !min.is_finite() || !max.is_finite() || !step.is_finite() || max <= min || step <= 0.0 {
        return Vec::new();
    }
    let n = ((max - min) / step).round() as usize;
    let n = n.min(MAX_SAMPLES_PER_AXIS);
    (0..=n)
        .map(|i| min + i as f64 * step)
        .filter(|v| *v <= max + step * 1e-4)
        .collect()
}

/// Interpolasi kontinu pada gradient stop — semantik sama dengan
/// [`crate::colors::color_gradient`]: `t` 0..1 dipetakan merata dari stop
/// pertama ke terakhir, tiap segmen di-lerp linier per komponen.
fn gradient_color_at(stops: &[Rgba], t: f32) -> Rgba {
    match stops.len() {
        0 => Rgba::WHITE,
        1 => stops[0],
        _ => {
            let t = t.clamp(0.0, 1.0);
            let pos = t * (stops.len() - 1) as f32;
            let seg = (pos as usize).min(stops.len() - 2);
            stops[seg].lerp(stops[seg + 1], pos - seg as f32)
        }
    }
}

/// Padanan `ArrowVectorField(func, x_range, y_range, ...)` ManimCE —
/// kenyamanan [`VectorField`] dengan opsi default:
/// `vector_field(func, x_range, y_range, step_length)`.
pub fn vector_field(
    func: impl Fn(f64, f64) -> [f64; 2] + 'static,
    x_range: (f64, f64),
    y_range: (f64, f64),
    step_length: f64,
) -> VMobject {
    VectorField::new(func, x_range, y_range)
        .with_step_length(step_length)
        .build()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    /// Ekor (p0 shaft) dan apex tip (p0 tip) satu panah.
    fn arrow_tail_apex(a: &VMobject) -> (Point3D, Point3D) {
        (a.submobjects[0].points()[0], a.submobjects[1].points()[0])
    }

    fn arrow_length(a: &VMobject) -> f32 {
        let (tail, apex) = arrow_tail_apex(a);
        (apex - tail).length()
    }

    fn arrow_with_tail(v: &VMobject, tx: f64, ty: f64) -> &VMobject {
        v.submobjects
            .iter()
            .find(|a| {
                let (t, _) = arrow_tail_apex(a);
                approx(t.x, tx as f32) && approx(t.y, ty as f32)
            })
            .unwrap_or_else(|| panic!("tidak ada panah dengan ekor ({tx},{ty})"))
    }

    // --- axis_samples -------------------------------------------------------

    #[test]
    fn axis_samples_inclusive_endpoints_and_submultiple_span() {
        // span kelipatan step: kedua ujung inklusif
        assert_eq!(
            axis_samples((-2.0, 2.0), 1.0),
            vec![-2.0, -1.0, 0.0, 1.0, 2.0]
        );
        // span bukan kelipatan: titik terakhir di bawah max (pola np.arange)
        assert_eq!(
            axis_samples((-2.0, 2.3), 1.0),
            vec![-2.0, -1.0, 0.0, 1.0, 2.0]
        );
        assert!(axis_samples((2.0, -2.0), 1.0).is_empty());
        assert!(axis_samples((0.0, 2.0), 0.0).is_empty());
        assert!(axis_samples((0.0, 2.0), -1.0).is_empty());
        assert!(axis_samples((0.0, f64::NAN), 1.0).is_empty());
    }

    #[test]
    fn axis_samples_capped_per_axis() {
        // step sangat kecil: jumlah sampel dibatasi
        let capped = axis_samples((0.0, 1.0), 1e-7);
        assert_eq!(capped.len(), MAX_SAMPLES_PER_AXIS + 1);
        assert!(capped.first().unwrap() == &0.0);
        assert!(capped.last().unwrap() <= &1.0);
    }

    // --- grid & geometri ------------------------------------------------------

    #[test]
    fn uniform_field_arrow_count_and_geometry() {
        // f = (1, 0): semua panah mengarah +x, panjang sama
        let v = VectorField::new(|_x, _y| [1.0, 0.0], (-2.0, 2.0), (-1.0, 1.0))
            .with_step_length(1.0)
            .build();
        // grid 5 x 3, semua norm 1 (tidak ada yang dilewati)
        assert_eq!(v.submobjects.len(), 15);
        let xs = [-2.0f32, -1.0, 0.0, 1.0, 2.0];
        let ys = [-1.0f32, 0.0, 1.0];
        for a in &v.submobjects {
            assert_eq!(a.submobjects.len(), 2, "shaft + tip");
            let (tail, apex) = arrow_tail_apex(a);
            assert!(
                xs.iter().any(|g| approx(*g, tail.x)) && ys.iter().any(|g| approx(*g, tail.y)),
                "ekor ({},{}) di luar grid",
                tail.x,
                tail.y
            );
            assert!(approx(tail.z, 0.0));
            // ujung mengarah +x sepanjang 1
            assert!(approx(apex.x - tail.x, 1.0), "dx={}", apex.x - tail.x);
            assert!(approx(apex.y - tail.y, 0.0), "dy={}", apex.y - tail.y);
        }
        // panjang seragam
        let lengths: Vec<f32> = v.submobjects.iter().map(arrow_length).collect();
        assert!(lengths.iter().all(|l| approx(*l, 1.0)), "{lengths:?}");
    }

    #[test]
    fn radial_field_magnitude_grows_with_radius() {
        // f = (x, y): magnitude = radius, arah radial
        let v = VectorField::new(|x, y| [x, y], (-2.0, 2.0), (-2.0, 2.0))
            .with_step_length(1.0)
            .build();
        // 25 sampel, pusat (0,0) norm 0 -> dilewati
        assert_eq!(v.submobjects.len(), 24);
        let l1 = arrow_length(arrow_with_tail(&v, 1.0, 0.0));
        let l2 = arrow_length(arrow_with_tail(&v, 2.0, 0.0));
        assert!(approx(l1, 1.0), "len(1,0)={l1}");
        assert!(approx(l2, 2.0), "len(2,0)={l2}");
        assert!(l2 > l1, "magnitude tumbuh dengan radius");
        // arah radial pada diagonal: ekor (1,1) -> apex (2,2)
        let d = arrow_with_tail(&v, 1.0, 1.0);
        let (_, apex) = arrow_tail_apex(d);
        assert!(approx(apex.x, 2.0) && approx(apex.y, 2.0), "apex={apex:?}");
        // tidak ada panah di pusat
        assert!(v.submobjects.iter().all(|a| {
            let (t, _) = arrow_tail_apex(a);
            !(approx(t.x, 0.0) && approx(t.y, 0.0))
        }));
    }

    // --- clamp & warna --------------------------------------------------------

    #[test]
    fn magnitude_clamping_respected() {
        // magnitude_range (0, 1): semua panah ter-clamp ke panjang 1
        let v = VectorField::new(|x, y| [x, y], (-2.0, 2.0), (-2.0, 2.0))
            .with_step_length(1.0)
            .with_magnitude_range((0.0, 1.0))
            .build();
        assert_eq!(v.submobjects.len(), 24);
        for a in &v.submobjects {
            let len = arrow_length(a);
            assert!(approx(len, 1.0), "len={len}");
            // semua magnitude >= 1 -> t = 1 -> warna ujung gradient
            assert_eq!(a.submobjects[0].stroke_color, RED_C);
        }
        // magnitude_range terbalik dinormalisasi (tidak panic)
        let rev = VectorField::new(|_x, _y| [1.0, 0.0], (0.0, 1.0), (0.0, 1.0))
            .with_step_length(1.0)
            .with_magnitude_range((2.0, 1.0))
            .build();
        assert_eq!(rev.submobjects.len(), 4);
        assert_eq!(rev.submobjects[0].submobjects[0].stroke_color, BLUE_C);
    }

    #[test]
    fn color_mapping_endpoints() {
        // norm 1, magnitude_range (0, 2) -> t = 0.5 -> stop tengah (hijau)
        let mid = VectorField::new(|_x, _y| [1.0, 0.0], (0.0, 1.0), (0.0, 1.0))
            .with_step_length(1.0)
            .with_magnitude_range((0.0, 2.0))
            .build();
        assert_eq!(mid.submobjects.len(), 4);
        for a in &mid.submobjects {
            assert_eq!(a.submobjects[0].stroke_color, GREEN_C, "shaft");
            assert_eq!(a.submobjects[1].fill_color, GREEN_C, "tip");
        }
        // magnitude_range (1, 2): norm 1 = batas bawah -> t = 0 (biru)
        let low = VectorField::new(|_x, _y| [1.0, 0.0], (0.0, 1.0), (0.0, 1.0))
            .with_step_length(1.0)
            .with_magnitude_range((1.0, 2.0))
            .build();
        assert_eq!(low.submobjects[0].submobjects[0].stroke_color, BLUE_C);
        // magnitude_range (0, 1): norm 1 = batas atas -> t = 1 (merah)
        let high = VectorField::new(|_x, _y| [1.0, 0.0], (0.0, 1.0), (0.0, 1.0))
            .with_step_length(1.0)
            .with_magnitude_range((0.0, 1.0))
            .build();
        assert_eq!(high.submobjects[0].submobjects[0].stroke_color, RED_C);
    }

    #[test]
    fn style_options_applied() {
        let v = VectorField::new(|_x, _y| [1.0, 0.0], (0.0, 1.0), (0.0, 1.0))
            .with_step_length(1.0)
            .with_opacity(0.4)
            .with_stroke_width(2.5)
            .with_tip_length(0.1)
            .build();
        let a = &v.submobjects[0];
        assert!(approx(a.submobjects[0].stroke_width, 2.5));
        assert!(approx(a.submobjects[0].stroke_opacity, 0.4));
        assert!(approx(a.submobjects[1].fill_opacity, 0.4));
        // default tanpa opsi: stroke 6 (default Arrow ManimCE), opacity 1
        let d = VectorField::new(|_x, _y| [1.0, 0.0], (0.0, 1.0), (0.0, 1.0))
            .with_step_length(1.0)
            .build();
        assert!(approx(d.submobjects[0].submobjects[0].stroke_width, 6.0));
        assert!(approx(d.submobjects[0].submobjects[1].fill_opacity, 1.0));
    }

    #[test]
    fn length_func_sqrt_helper() {
        let build = |lf: Option<fn(f64) -> f64>| {
            let vf = VectorField::new(|_x, _y| [4.0, 0.0], (0.0, 1.0), (0.0, 1.0))
                .with_step_length(1.0)
                .with_magnitude_range((0.0, 4.0));
            match lf {
                Some(f) => vf.with_length_func(f).build(),
                None => vf.build(),
            }
        };
        // linear: panjang = 4; sqrt: panjang = 2
        let lin = build(None);
        let sq = build(Some(sqrt_length_func));
        assert!(approx(arrow_length(&lin.submobjects[0]), 4.0));
        assert!(approx(arrow_length(&sq.submobjects[0]), 2.0));
    }

    // --- degenerate & determinisme --------------------------------------------

    #[test]
    fn zero_field_produces_no_arrows() {
        let v = VectorField::new(|_x, _y| [0.0, 0.0], (-1.0, 1.0), (-1.0, 1.0))
            .with_step_length(1.0)
            .build();
        assert_eq!(v.submobjects.len(), 0);
        assert_eq!(v.family_curve_count(), 0);
        assert!(v.bounding_box().is_none());
    }

    #[test]
    fn nan_vectors_skipped() {
        let v = VectorField::new(
            |x, _y| {
                if x == 0.0 {
                    [f64::NAN, 0.0]
                } else {
                    [1.0, 0.0]
                }
            },
            (-1.0, 1.0),
            (-1.0, 1.0),
        )
        .with_step_length(1.0)
        .build();
        // kolom x = 0 (3 sampel) dilewati
        assert_eq!(v.submobjects.len(), 6);
        for a in &v.submobjects {
            let (tail, apex) = arrow_tail_apex(a);
            assert!(!approx(tail.x, 0.0));
            assert!(tail.x.is_finite() && apex.x.is_finite());
        }
    }

    #[test]
    fn invalid_step_or_range_yields_empty() {
        for step in [0.0, -0.5] {
            let v = VectorField::new(|_x, _y| [1.0, 0.0], (-1.0, 1.0), (-1.0, 1.0))
                .with_step_length(step)
                .build();
            assert_eq!(v.submobjects.len(), 0, "step={step}");
        }
        let xr = VectorField::new(|_x, _y| [1.0, 0.0], (1.0, -1.0), (-1.0, 1.0))
            .with_step_length(1.0)
            .build();
        assert_eq!(xr.submobjects.len(), 0);
        let yr = VectorField::new(|_x, _y| [1.0, 0.0], (-1.0, 1.0), (1.0, -1.0))
            .with_step_length(1.0)
            .build();
        assert_eq!(yr.submobjects.len(), 0);
    }

    #[test]
    fn grid_bounds_respected_and_inclusive_endpoints() {
        // endpoint inklusif bila span kelipatan step
        let v = VectorField::new(|_x, _y| [1.0, 0.0], (-2.0, 2.0), (-1.0, 1.0))
            .with_step_length(1.0)
            .build();
        let tails: Vec<Point3D> = v.submobjects.iter().map(|a| arrow_tail_apex(a).0).collect();
        assert!(tails.iter().any(|t| approx(t.x, 2.0)), "max x ikut");
        assert!(tails.iter().any(|t| approx(t.x, -2.0)), "min x ikut");
        for t in &tails {
            assert!(t.x >= -2.0 - 1e-6 && t.x <= 2.0 + 1e-6);
            assert!(t.y >= -1.0 - 1e-6 && t.y <= 1.0 + 1e-6);
        }
        // span bukan kelipatan: tidak ada ekor di luar rentang
        let v2 = VectorField::new(|_x, _y| [1.0, 0.0], (-2.0, 2.3), (-1.0, 1.2))
            .with_step_length(1.0)
            .build();
        for a in &v2.submobjects {
            let (t, _) = arrow_tail_apex(a);
            assert!(t.x >= -2.0 - 1e-6 && t.x <= 2.3 + 1e-6, "x={}", t.x);
            assert!(t.y >= -1.0 - 1e-6 && t.y <= 1.2 + 1e-6, "y={}", t.y);
        }
    }

    #[test]
    fn deterministic_output_identical() {
        let build = || {
            VectorField::new(|x, y| [y, -x], (-2.0, 2.0), (-2.0, 2.0))
                .with_step_length(1.0)
                .build()
        };
        let a = build();
        let b = build();
        assert_eq!(a.submobjects.len(), b.submobjects.len());
        for (a1, b1) in a.submobjects.iter().zip(&b.submobjects) {
            let (ta, pa) = arrow_tail_apex(a1);
            let (tb, pb) = arrow_tail_apex(b1);
            assert_eq!(ta, tb);
            assert_eq!(pa, pb);
            assert_eq!(
                a1.submobjects[0].stroke_color,
                b1.submobjects[0].stroke_color
            );
        }
    }

    #[test]
    fn vector_field_free_function_matches_builder() {
        let v = vector_field(|_x, _y| [1.0, 0.0], (-1.0, 1.0), (-1.0, 1.0), 1.0);
        // grid 3 x 3, semua norm 1
        assert_eq!(v.submobjects.len(), 9);
        // urutan iterasi x luar, y dalam: panah pertama di (x_min, y_min)
        let (tail, apex) = arrow_tail_apex(&v.submobjects[0]);
        assert!(approx(tail.x, -1.0) && approx(tail.y, -1.0));
        assert!(approx(apex.x - tail.x, 1.0));
    }
}
