//! Mobjects pola Manim yang belum ada di [`crate::shapes`] — padanan
//! `manim.mobject.geometry.*` (Arrow, Brace, Star, Angle, ...).
//!
//! Semua fungsi mengembalikan [`VMobject`] (VGroup berisi submobjects
//! bila shape tersusun dari beberapa bagian), mengikuti gaya
//! [`crate::shapes`]. Seluruh geometri pure-Rust deterministik.

use crate::bezier::CubicBezier;
use crate::mobject::{Rgba, VMobject};
use crate::point::Point3D;
use crate::shapes::{arc, circle, line, polygon};

use std::f32::consts::{FRAC_PI_2, TAU};

// ---------------------------------------------------------------------------
// Style helper keluarga (padanan `set_stroke` / `set_fill` rekursif)
// ---------------------------------------------------------------------------

/// Set stroke pada self + seluruh family (padanan `set_stroke(..., recurse)`).
pub fn set_family_stroke(v: &mut VMobject, color: Rgba, width: f32) {
    v.stroke_color = color;
    v.stroke_width = width;
    for sub in &mut v.submobjects {
        set_family_stroke(sub, color, width);
    }
}

/// Set fill pada self + seluruh family (padanan `set_fill(..., recurse)`).
pub fn set_family_fill(v: &mut VMobject, color: Rgba, opacity: f32) {
    v.fill_color = color;
    v.fill_opacity = opacity;
    for sub in &mut v.submobjects {
        set_family_fill(sub, color, opacity);
    }
}

// ---------------------------------------------------------------------------
// Arrow / DoubleArrow — padanan `manim.mobject.geometry.line.Arrow`
// ---------------------------------------------------------------------------

/// Panjang tip panah default (unit scene; padanan `DEFAULT_ARROW_TIP_LENGTH`).
pub const DEFAULT_ARROW_TIP_LENGTH: f32 = 0.25;
/// Tip tidak boleh lebih dari proporsi ini dari panjang garis
/// (padanan `max_tip_length_to_length_ratio = 0.5` Manim).
pub const MAX_TIP_RATIO: f32 = 0.5;
/// Perbandingan lebar tip terhadap panjang tip (setengah-lebar basis).
const TIP_HALF_WIDTH_RATIO: f32 = 0.55;

/// Segitiga tip panah terisi: apex di `apex`, menghadap ke arah `dir`
/// (unit). Dipakai [`arrow`], [`double_arrow`] dan [`crate::axes`].
pub fn arrow_tip(apex: Point3D, dir: Point3D, tip_length: f32) -> VMobject {
    let d = dir.normalize_or_zero();
    let base = apex - d * tip_length;
    let perp = Point3D::new(-d.y, d.x, 0.0);
    let hw = tip_length * TIP_HALF_WIDTH_RATIO;
    let mut tip = polygon(&[apex, base + perp * hw, base - perp * hw]);
    tip.fill_color = Rgba::WHITE;
    tip.fill_opacity = 1.0;
    tip.stroke_width = 0.0;
    tip
}

/// Panah: garis shaft + tip segitiga di ujung `end`. Panjang tip
/// proporsional: di-clamp ke `MAX_TIP_RATIO * panjang_garis`.
///
/// Struktur hasil: VGroup `[shaft, tip]`.
pub fn arrow(start: Point3D, end: Point3D, tip_length: f32) -> VMobject {
    let delta = end - start;
    let len = delta.length();
    if len < 1e-6 {
        // degenerate: hanya shaft nol-panjang, tanpa tip
        return VMobject::vgroup(vec![line(start, end)]);
    }
    let dir = delta / len;
    let tip = tip_length.min(len * MAX_TIP_RATIO).max(1e-4);
    let base = end - dir * tip;
    let mut shaft = line(start, base);
    shaft.stroke_color = Rgba::WHITE;
    shaft.stroke_width = 4.0;
    let tip_v = arrow_tip(end, dir, tip);
    VMobject::vgroup(vec![shaft, tip_v])
}

/// Panah dua arah: tip di kedua ujung. Struktur: VGroup `[tip_start, shaft, tip_end]`.
pub fn double_arrow(start: Point3D, end: Point3D, tip_length: f32) -> VMobject {
    let delta = end - start;
    let len = delta.length();
    if len < 1e-6 {
        return VMobject::vgroup(vec![line(start, end)]);
    }
    let dir = delta / len;
    let tip = tip_length.min(len * 0.4).max(1e-4);
    let mut shaft = line(start + dir * tip, end - dir * tip);
    shaft.stroke_color = Rgba::WHITE;
    shaft.stroke_width = 4.0;
    let tip_s = arrow_tip(start, -dir, tip);
    let tip_e = arrow_tip(end, dir, tip);
    VMobject::vgroup(vec![tip_s, shaft, tip_e])
}

// ---------------------------------------------------------------------------
// ArcBetweenPoints / CurvedArrow / CurvedDoubleArrow — padanan
// `manim.mobject.geometry.arc.ArcBetweenPoints` & `CurvedArrow`
// ---------------------------------------------------------------------------

/// Data geometri busur lingkaran yang menghubungkan dua titik.
struct ArcSpan {
    center: Point3D,
    radius: f32,
    start_angle: f32,
    sweep: f32,
}

/// Busur lingkaran yang melewati `start` dan `end` dengan sweep `angle`
/// (radian; positif = CCW). Radius dari tali busur:
/// `r = |chord| / (2 sin(|angle|/2))`; untuk busur mayor (|angle| > PI)
/// pusat jatuh di sisi tali busur yang berlawanan.
/// `angle` ~ 0 -> garis lurus; start ~ end -> `None`.
fn arc_span(start: Point3D, end: Point3D, angle: f32) -> Option<ArcSpan> {
    let chord = end - start;
    let c = chord.length();
    if c < 1e-6 {
        return None;
    }
    let theta = angle;
    if theta.abs() < 1e-5 {
        return None;
    }
    let r = c / (2.0 * (theta.abs() / 2.0).sin());
    let mid = (start + end) / 2.0;
    // tegak lurus 90° CCW dari arah chord (ternormalisasi)
    let perp = Point3D::new(-chord.y, chord.x, 0.0) / c;
    let center = mid + perp * (r * (theta.abs() / 2.0).cos() * theta.signum());
    let start_angle = (start.y - center.y).atan2(start.x - center.x);
    Some(ArcSpan {
        center,
        radius: r,
        start_angle,
        sweep: theta,
    })
}

/// Padanan `ArcBetweenPoints(start, end, angle)`: busur lingkaran yang
/// menghubungkan `start` -> `end` dengan sweep `angle` radian (positif =
/// CCW, negatif = CW). Anchor awal = `start`, anchor akhir = `end`.
/// `angle` ~ 0 -> garis lurus; `start` ~ `end` -> VMobject kosong.
pub fn arc_between_points(start: Point3D, end: Point3D, angle: f32) -> VMobject {
    match arc_span(start, end, angle) {
        Some(s) => arc(s.center, s.radius, s.start_angle, s.sweep),
        None => {
            if (end - start).length() < 1e-6 {
                VMobject::new()
            } else {
                line(start, end)
            }
        }
    }
}

/// Tangent busur pada sudut `a` dengan arah sweep `sign` (+1 CCW,
/// -1 CW): turunan `(cos a, sin a)` terhadap sudut = rotasi 90° CCW.
fn arc_tangent(a: f32, sign: f32) -> Point3D {
    Point3D::new(-a.sin(), a.cos(), 0.0) * sign
}

/// Padanan `CurvedArrow(start_point, end_point, angle, tip_length)`:
/// busur dari `start` ke `end` (sweep `angle`) dengan tip panah di
/// ujung. Bagian akhir busur sepanjang `tip_length` (diukur sepanjang
/// busur) dipotong dan diganti tip segitiga; apex tip tepat di `end`,
/// arah tip = tangent busur di `end`. `angle` ~ 0 -> degradasi ke
/// [`arrow`] lurus. Struktur hasil: VGroup `[busur, tip]`.
pub fn curved_arrow(start: Point3D, end: Point3D, angle: f32, tip_length: f32) -> VMobject {
    let Some(s) = arc_span(start, end, angle) else {
        if (end - start).length() < 1e-6 {
            return VMobject::new();
        }
        return arrow(start, end, tip_length);
    };
    let sign = s.sweep.signum();
    let a1 = s.start_angle + s.sweep;
    // potongan busur yang dibuang = tip_length sepanjang busur
    let delta = (tip_length / s.radius).min(s.sweep.abs());
    let mut parts: Vec<VMobject> = Vec::new();
    if s.sweep.abs() - delta > 1e-6 {
        parts.push(arc(
            s.center,
            s.radius,
            s.start_angle,
            s.sweep - sign * delta,
        ));
    }
    parts.push(arrow_tip(end, arc_tangent(a1, sign), tip_length));
    VMobject::vgroup(parts)
}

/// Padanan `CurvedDoubleArrow(start_point, end_point, angle, tip_length)`:
/// busur `start` -> `end` dengan tip di KEDUA ujung (kedua ujung busur
/// dipotong sepanjang `tip_length`). Apex tip_start tepat di `start`
/// (menghadap keluar path), apex tip_end tepat di `end`.
/// Struktur hasil: VGroup `[tip_start, busur, tip_end]`.
pub fn curved_double_arrow(start: Point3D, end: Point3D, angle: f32, tip_length: f32) -> VMobject {
    let Some(s) = arc_span(start, end, angle) else {
        if (end - start).length() < 1e-6 {
            return VMobject::new();
        }
        return double_arrow(start, end, tip_length);
    };
    let sign = s.sweep.signum();
    let a1 = s.start_angle + s.sweep;
    let delta = (tip_length / s.radius).min(s.sweep.abs() / 2.0);
    let arc_v = if s.sweep.abs() - 2.0 * delta > 1e-6 {
        Some(arc(
            s.center,
            s.radius,
            s.start_angle + sign * delta,
            s.sweep - sign * 2.0 * delta,
        ))
    } else {
        None
    };
    let tip_s = arrow_tip(start, -arc_tangent(s.start_angle, sign), tip_length);
    let tip_e = arrow_tip(end, arc_tangent(a1, sign), tip_length);
    // susun ala double_arrow: [tip_start, badan, tip_end]
    let mut parts: Vec<VMobject> = Vec::new();
    parts.push(tip_s);
    if let Some(a) = arc_v {
        parts.push(a);
    }
    parts.push(tip_e);
    VMobject::vgroup(parts)
}

// ---------------------------------------------------------------------------
// Dot — padanan `manim.mobject.geometry.arc.Dot`
// ---------------------------------------------------------------------------

/// Radius dot default Manim (`DEFAULT_DOT_RADIUS`).
pub const DEFAULT_DOT_RADIUS: f32 = 0.08;

/// Padanan `Dot(point, radius)`: lingkaran kecil terisi penuh
/// (fill_opacity 1.0, stroke 0 — default Manim), berpusat di `center`.
pub fn dot(center: Point3D, radius: f32) -> VMobject {
    let mut v = circle(center, radius);
    v.fill_color = Rgba::WHITE;
    v.fill_opacity = 1.0;
    v.stroke_width = 0.0;
    v
}

/// Padanan `Dot(point, radius, stroke_width=w)`: dot terisi dengan
/// border stroke selebar `border_width` (warna stroke default putih,
/// seperti Manim).
pub fn dot_with_border(center: Point3D, radius: f32, border_width: f32) -> VMobject {
    let mut v = dot(center, radius);
    v.stroke_width = border_width;
    v
}

// ---------------------------------------------------------------------------
// DashedLine / DashedVMobject — padanan
// `manim.mobject.geometry.line.DashedLine` & `DashedVMobject`
// ---------------------------------------------------------------------------

/// Panjang dash default Manim (`DEFAULT_DASH_LENGTH`).
pub const DEFAULT_DASH_LENGTH: f32 = 0.05;

/// Jumlah sampel per kurva untuk aproksimasi panjang busur (padanan
/// `sample_points=10` Manim pada `get_nth_curve_length_pieces`).
const DASH_SAMPLES_PER_CURVE: usize = 10;

/// Tabel panjang busur kumulatif: `cum[j]` = panjang dari awal path ke
/// sampel `j`, `samples[j]` = `(indeks kurva, parameter t)` sampel itu.
fn arc_length_table(v: &VMobject) -> (Vec<f32>, Vec<(usize, f32)>) {
    let curves = v.curves();
    let n = curves.len() * DASH_SAMPLES_PER_CURVE + 1;
    let mut cum = Vec::with_capacity(n);
    let mut samples = Vec::with_capacity(n);
    cum.push(0.0);
    samples.push((0usize, 0.0f32));
    let mut acc = 0.0f32;
    for (i, c) in curves.iter().enumerate() {
        let mut prev = c.p0;
        for k in 1..=DASH_SAMPLES_PER_CURVE {
            let t = k as f32 / DASH_SAMPLES_PER_CURVE as f32;
            let p = c.point_at(t);
            acc += (p - prev).length();
            prev = p;
            cum.push(acc);
            samples.push((i, t));
        }
    }
    (cum, samples)
}

/// Petakan panjang busur absolut `target` -> `(indeks kurva, t)` via
/// interpolasi linier antar sampel tabel (padanan `np.interp` Manim).
fn locate_on_path(cum: &[f32], samples: &[(usize, f32)], target: f32) -> (usize, f32) {
    let last = cum.len() - 1;
    let target = target.clamp(0.0, cum[last]);
    let k = cum.partition_point(|&c| c < target);
    if k == 0 {
        return samples[0];
    }
    if k > last {
        return samples[last];
    }
    let seg = cum[k] - cum[k - 1];
    let frac = if seg > 1e-12 {
        (target - cum[k - 1]) / seg
    } else {
        0.0
    };
    let (ci, ti) = samples[k - 1];
    let (cj, tj) = samples[k];
    if ci == cj {
        (ci, ti + (tj - ti) * frac)
    } else {
        // sampel melintasi batas kurva: snap ke tepi terdekat
        if frac < 1.0 {
            (ci, ti)
        } else {
            (cj, tj)
        }
    }
}

/// Potongan path antara dua posisi `(indeks kurva, t)` — padanan
/// `get_subcurve(a, b)`: partial kurva pertama + kurva utuh di tengah +
/// partial kurva terakhir. Potongan lebih pendek dari `min_len` (rambut
/// akibat pembulatan float di batas kurva) dibuang.
fn subcurves_between(
    curves: &[CubicBezier],
    a: (usize, f32),
    b: (usize, f32),
    min_len: f32,
) -> Vec<CubicBezier> {
    let (ai, at) = a;
    let (bi, bt) = b;
    if ai == bi {
        return vec![curves[ai].partial(at, bt)];
    }
    let mut out = Vec::new();
    let first = curves[ai].partial(at, 1.0);
    if (first.p3 - first.p0).length() > min_len {
        out.push(first);
    }
    for c in &curves[(ai + 1)..bi] {
        out.push(*c);
    }
    let last = curves[bi].partial(0.0, bt);
    if (last.p3 - last.p0).length() > min_len {
        out.push(last);
    }
    out
}

/// Padanan `DashedVMobject(vmobject, num_dashes, dashed_ratio, dash_offset)`:
/// path `v` (kurva own, bukan family) dipotong menjadi segmen dash —
/// submobject per potongan. Posisi dash dihitung dari panjang busur
/// (dash panjangnya seragam); path terbuka diawali & diakhiri dash,
/// path tertutup membagi rata dash & gap. `dashed_ratio` = proporsi
/// dash terhadap gap (0..1); `dash_offset` menggeser pola (1.0 = satu
/// periode). Tiap dash mewarisi style stroke & fill `v`.
pub fn dashed_vmobject(v: &VMobject, num_dashes: usize, dashed_ratio: f32, dash_offset: f32) -> VMobject {
    let curves = v.curves();
    let mut out = VMobject::new();
    if curves.is_empty() || num_dashes == 0 {
        return out;
    }
    let r = dashed_ratio.clamp(0.0, 1.0);
    let n = num_dashes;
    // panjang dash & gap dalam satuan panjang path ternormalisasi
    let dash_len = r / n as f32;
    let void_len = if v.is_closed() {
        (1.0 - r) / n as f32
    } else if n == 1 {
        1.0 - r
    } else {
        (1.0 - r) / (n - 1) as f32
    };
    let period = dash_len + void_len;
    let pattern_len = if v.is_closed() { 1.0 } else { 1.0 + void_len };
    let phase = (dash_offset.rem_euclid(1.0)) * period;

    let mut dash_starts: Vec<f32> = (0..n)
        .map(|i| (i as f32 * period + phase) % pattern_len)
        .collect();
    let mut dash_ends: Vec<f32> = (0..n)
        .map(|i| (i as f32 * period + dash_len + phase) % pattern_len)
        .collect();

    if !v.is_closed() && !dash_starts.is_empty() {
        // perbaiki dash terakhir yang overflow keluar ujung path
        let m = dash_starts.len() - 1;
        if dash_ends[m] > 1.0 && dash_starts[m] > 1.0 {
            dash_ends.pop();
            dash_starts.pop();
        } else if dash_ends[m] < dash_len {
            if dash_starts[m] < 1.0 {
                dash_starts.push(0.0);
                let last_end = dash_ends[m];
                dash_ends.push(last_end);
                dash_ends[m] = 1.0;
            } else {
                dash_starts[m] = 0.0;
            }
        } else if dash_starts[m] > 1.0 - dash_len {
            dash_ends[m] = 1.0;
        }
    }

    let (cum, samples) = arc_length_table(v);
    let total = cum[cum.len() - 1];

    for k in 0..dash_starts.len() {
        let (s, e) = (dash_starts[k], dash_ends[k]);
        if s >= e {
            continue; // dash yang wrap melintasi pola -> dilewati
        }
        let pa = locate_on_path(&cum, &samples, s * total);
        let pb = locate_on_path(&cum, &samples, e * total);
        // potongan lebih pendek dari 0.1% panjang dash = rambut float
        let min_len = (e - s) * total * 1e-3;
        for c in subcurves_between(&curves, pa, pb, min_len) {
            let mut piece = VMobject::new();
            piece.set_from_curves(vec![c]);
            piece.stroke_color = v.stroke_color;
            piece.stroke_width = v.stroke_width;
            piece.stroke_opacity = v.stroke_opacity;
            piece.fill_color = v.fill_color;
            piece.fill_opacity = v.fill_opacity;
            out.submobjects.push(piece);
        }
    }
    out
}

/// Padanan `DashedLine(start, end, dash_length, dashed_ratio)`: garis
/// lurus `start` -> `end` dipotong jadi segmen dash. `dash_length` =
/// panjang tiap dash (bagian tergambar); `dashed_ratio` = proporsi dash
/// terhadap gap (0..1). Jumlah dash = `max(2, ceil(len/dash_length * ratio))`
/// (padanan `_calculate_num_dashes` Manim) — hasil selalu >= 2 segmen.
/// Struktur hasil: VGroup `[dash, dash, ...]` masing-masing satu kurva.
pub fn dashed_line(start: Point3D, end: Point3D, dash_length: f32, dashed_ratio: f32) -> VMobject {
    let base = line(start, end);
    let len = (end - start).length();
    let r = dashed_ratio.clamp(0.0, 1.0);
    let n = ((len / dash_length.max(1e-6)) * r)
        .ceil()
        .max(2.0) as usize;
    dashed_vmobject(&base, n, r, 0.0)
}

// ---------------------------------------------------------------------------
// Brace — padanan `manim.mobject.svg.brace.Brace`
// ---------------------------------------------------------------------------

/// Tinggi brace (jarak baseline ke ujung cusp), meniru tinggi template
/// brace Manim yang tetap (tidak ikut memanjang).
const BRACE_HEIGHT: f32 = 0.5;
/// Tinggi bagian lengan brace (baseline ke puncak lengan).
const BRACE_ARM_HEIGHT: f32 = 0.3;
/// Panjang maksimum bagian ujung (curl) per sisi, meniru ujung tetap
/// template SVG Manim (~setengah `default_min_width` 0.90552).
const BRACE_END_MAX: f32 = 0.45;
/// Panjang maksimum bagian pendekatan cusp per sisi.
const BRACE_CUSP_MAX: f32 = 0.35;

/// Bangun kurva brace pada kerangka lokal: sumbu `u` (di `p.x`) dari
/// `-length/2` (tip kiri) sampai `+length/2` (tip kanan), `v` (di `p.y`)
/// dari baseline 0 ke cusp `BRACE_HEIGHT`. Simetris terhadap u=0,
/// cusp tajam di (0, BRACE_HEIGHT).
fn brace_curves_local(length: f32) -> Vec<CubicBezier> {
    let lh = length / 2.0;
    let a = BRACE_ARM_HEIGHT;
    let h = BRACE_HEIGHT;
    // lebar ujung curl & span pendekatan cusp (mengecil untuk brace pendek)
    let c = BRACE_END_MAX.min(lh * 0.7);
    let k = BRACE_CUSP_MAX.min((lh - c).max(0.0));
    let m = (lh - c - k).max(0.0);

    let mut curves = Vec::new();
    // Setengah kiri: tip (-lh, 0) -> cusp (0, h)
    // 1. curl ujung
    curves.push(CubicBezier {
        p0: Point3D::new(-lh, 0.0, 0.0),
        p1: Point3D::new(-lh, 0.55 * a, 0.0),
        p2: Point3D::new(-lh + c * 0.5, a, 0.0),
        p3: Point3D::new(-lh + c, a, 0.0),
    });
    // 2. lurus tengah (bila ada ruang)
    if m > 1e-4 {
        curves.push(CubicBezier {
            p0: Point3D::new(-lh + c, a, 0.0),
            p1: Point3D::new(-lh + c + m * 0.33, a, 0.0),
            p2: Point3D::new(-k - m * 0.33, a, 0.0),
            p3: Point3D::new(-k, a, 0.0),
        });
    }
    // 3. pendekatan cusp (handle2 di-clamp agar tidak menyalip p0
    //    untuk brace yang sangat pendek)
    curves.push(CubicBezier {
        p0: Point3D::new(-k, a, 0.0),
        p1: Point3D::new(-k * 0.45, a + 0.03, 0.0),
        p2: Point3D::new((-0.10f32).min(k), h - 0.14, 0.0),
        p3: Point3D::new(0.0, h, 0.0),
    });
    // Setengah kanan: mirror (u -> -u), dibalik urutannya agar kontinu
    // dari cusp kembali ke tip kanan.
    let mirrored: Vec<CubicBezier> = curves
        .iter()
        .rev()
        .map(|cu| CubicBezier {
            p0: Point3D::new(-cu.p3.x, cu.p3.y, 0.0),
            p1: Point3D::new(-cu.p2.x, cu.p2.y, 0.0),
            p2: Point3D::new(-cu.p1.x, cu.p1.y, 0.0),
            p3: Point3D::new(-cu.p0.x, cu.p0.y, 0.0),
        })
        .collect();
    curves.extend(mirrored);
    curves
}

/// Terapkan kerangka dunia: `world = base + along*u + out*v`.
fn place_curves(curves: &[CubicBezier], base: Point3D, along: Point3D, out: Point3D) -> Vec<CubicBezier> {
    let map = |p: Point3D| base + along * p.x + out * p.y;
    curves
        .iter()
        .map(|c| CubicBezier {
            p0: map(c.p0),
            p1: map(c.p1),
            p2: map(c.p2),
            p3: map(c.p3),
        })
        .collect()
}

/// Brace memanjang di origin: baseline melewati ORIGIN, panjang
/// `length` sepanjang arah tegak lurus `direction`, cusp menghadap
/// `direction`. Padanan template `Brace` sebelum ditempelkan ke mobject.
pub fn brace_of_length(length: f32, direction: Point3D) -> VMobject {
    let out = direction.normalize_or_zero();
    // tegak lurus out (rotasi 90° CCW): DOWN -> RIGHT, UP -> LEFT
    let along = Point3D::new(-out.y, out.x, 0.0);
    let curves = place_curves(&brace_curves_local(length), Point3D::ZERO, along, out);
    let mut v = VMobject::new();
    v.set_from_curves(curves);
    // gaya ala Manim: fill penuh, stroke 0
    v.fill_color = Rgba::WHITE;
    v.fill_opacity = 1.0;
    v.stroke_width = 0.0;
    v
}

/// Padanan `Brace(mobject, direction, buff)`: brace melingkupi sisi
/// `direction` dari `around` (bbox family), memanjang selebar objek
/// (proyeksi bbox tegak lurus `direction`), cusp menghadap `direction`
/// dengan jarak `buff` dari tepi objek.
pub fn brace(around: &VMobject, direction: Point3D, buff: f32) -> VMobject {
    let out = direction.normalize_or_zero();
    let along = Point3D::new(-out.y, out.x, 0.0);
    let Some((min, max)) = around.bounding_box() else {
        return VMobject::new();
    };
    let size = max - min;
    // lebar proyeksi bbox pada along (untuk bbox axis-aligned)
    let span = along.x.abs() * size.x + along.y.abs() * size.y;
    // titik tepi bbox paling jauh ke arah out
    let edge = Point3D::new(
        if out.x >= 0.0 { max.x } else { min.x },
        if out.y >= 0.0 { max.y } else { min.y },
        0.0,
    );
    let edge_dist = edge.dot(out);
    let center_along = around.center().dot(along);
    // baseline midpoint = proyeksi center bbox pada along, pada jarak
    // edge + buff sepanjang out
    let base = out * (edge_dist + buff) + along * center_along;
    let curves = place_curves(&brace_curves_local(span), base, along, out);
    let mut v = VMobject::new();
    v.set_from_curves(curves);
    v.fill_color = Rgba::WHITE;
    v.fill_opacity = 1.0;
    v.stroke_width = 0.0;
    v
}

/// Padanan `BraceBetweenPoints(p1, p2, direction)`: brace di sepanjang
/// segmen `p1 -> p2`; `direction == ZERO` berarti otomatis tegak lurus
/// (mirip "di bawah" untuk garis kiri->kanan).
pub fn brace_between(p1: Point3D, p2: Point3D, direction: Point3D) -> VMobject {
    let lv = p2 - p1;
    let length = lv.length();
    if length < 1e-6 {
        return VMobject::new();
    }
    let along = lv / length;
    let out = if direction.length_squared() < 1e-12 {
        Point3D::new(along.y, -along.x, 0.0)
    } else {
        direction.normalize_or_zero()
    };
    let mid = (p1 + p2) / 2.0;
    let curves = place_curves(&brace_curves_local(length), mid, along, out);
    let mut v = VMobject::new();
    v.set_from_curves(curves);
    v.fill_color = Rgba::WHITE;
    v.fill_opacity = 1.0;
    v.stroke_width = 0.0;
    v
}

/// Padanan `get_tip()` / `brace_direction`: titik brace paling jauh ke
/// arah `direction` (yaitu ujung cusp) dari seluruh family.
pub fn brace_tip(brace: &VMobject, direction: Point3D) -> Point3D {
    let d = direction.normalize_or_zero();
    let mut best = Point3D::ZERO;
    let mut best_dot = f32::NEG_INFINITY;
    fn walk(v: &VMobject, d: Point3D, best: &mut Point3D, best_dot: &mut f32) {
        for p in v.points() {
            let dot = p.dot(d);
            if dot > *best_dot {
                *best_dot = dot;
                *best = *p;
            }
        }
        for sub in &v.submobjects {
            walk(sub, d, best, best_dot);
        }
    }
    walk(brace, d, &mut best, &mut best_dot);
    best
}

// ---------------------------------------------------------------------------
// Ellipse / Annulus / Sector
// ---------------------------------------------------------------------------

/// Busur bezier ellipse (padanan `arc_curve` lingkaran tapi tangent
/// elliptical): titik `center + (rx cos a, ry sin a)`, handle sepanjang
/// tangent `(−rx sin a, ry cos a) * l`.
fn ellipse_curve(center: Point3D, rx: f32, ry: f32, start: f32, sweep: f32) -> CubicBezier {
    let l = 4.0 / 3.0 * (sweep / 4.0).tan();
    let pt = |a: f32| center + Point3D::new(rx * a.cos(), ry * a.sin(), 0.0);
    let tang = |a: f32| Point3D::new(-rx * a.sin(), ry * a.cos(), 0.0);
    let p0 = pt(start);
    let p3 = pt(start + sweep);
    CubicBezier {
        p0,
        p1: p0 + tang(start) * l,
        p2: p3 - tang(start + sweep) * l,
        p3,
    }
}

/// Padanan `Ellipse(width, height)`: 8 segmen bezier, berpusat di `center`.
pub fn ellipse(center: Point3D, width: f32, height: f32) -> VMobject {
    let rx = width / 2.0;
    let ry = height / 2.0;
    let segs = 8;
    let sweep = TAU / segs as f32;
    let mut curves = Vec::with_capacity(segs);
    for i in 0..segs {
        curves.push(ellipse_curve(center, rx, ry, i as f32 * sweep, sweep));
    }
    let mut v = VMobject::new();
    v.set_from_curves(curves);
    v
}

/// Padanan `Annulus(inner_radius, outer_radius)`: cincin dengan dua
/// kontur lingkaran (VGroup `[kontur_luar, kontur_dalam]`).
pub fn annulus(center: Point3D, inner_radius: f32, outer_radius: f32) -> VMobject {
    assert!(
        outer_radius > inner_radius && inner_radius >= 0.0,
        "annulus butuh 0 <= inner < outer"
    );
    VMobject::vgroup(vec![
        circle(center, outer_radius),
        circle(center, inner_radius),
    ])
}

/// Padanan `Sector(outer_radius, angle, start_angle)`: juring lingkaran
/// — busur + dua garis radius. VGroup `[arc, radius_awal, radius_akhir]`.
pub fn sector(center: Point3D, radius: f32, start_angle: f32, sweep_angle: f32) -> VMobject {
    assert!(
        sweep_angle.abs() > 1e-9 && radius > 0.0,
        "sector butuh radius > 0 dan sweep != 0"
    );
    let arc_v = arc(center, radius, start_angle, sweep_angle);
    let dir = |a: f32| Point3D::new(a.cos(), a.sin(), 0.0);
    let p_start = center + dir(start_angle) * radius;
    let p_end = center + dir(start_angle + sweep_angle) * radius;
    VMobject::vgroup(vec![
        arc_v,
        line(p_start, center),
        line(center, p_end),
    ])
}

// ---------------------------------------------------------------------------
// Star / RegularPolygon / Triangle
// ---------------------------------------------------------------------------

/// Radius default vertex dalam untuk [`star`] bila formula Manim
/// (butuh n >= 5) tidak berlaku (n = 3 atau 4).
const STAR_INNER_FALLBACK_RATIO: f32 = 0.45;

/// Vertex dalam star ala Manim (density 2, Math StackExchange formula):
/// `inner = outer / (cos(inner_angle) * inverse_x)` dengan
/// `inner_angle = TAU/(2n)`, `outer_angle = TAU*2/n`.
fn star_inner_radius(n: usize, outer: f32) -> f32 {
    if n >= 5 {
        let inner_angle = TAU / (2.0 * n as f32);
        let outer_angle = TAU * 2.0 / n as f32;
        let inverse_x =
            1.0 - inner_angle.tan() * ((outer_angle.cos() - 1.0) / outer_angle.sin());
        if inverse_x.abs() > 1e-9 {
            return outer / (inner_angle.cos() * inverse_x);
        }
    }
    outer * STAR_INNER_FALLBACK_RATIO
}

/// Padanan `Star(n, outer_radius, inner_radius, start_angle)`: star
/// n-titik. `inner_radius == None` memakai formula Manim (butuh n >= 5;
/// untuk n < 5 dipakai rasio fallback 0.45). Vertex luar pertama di
/// `start_angle` (default Manim `TAU/4` = menghadap atas).
/// Hasil poligon 2n vertex (luar-dalam berselang-seling), tertutup.
pub fn star(n: usize, outer_radius: f32, inner_radius: Option<f32>, start_angle: f32) -> VMobject {
    assert!(n >= 3, "star butuh minimal 3 titik");
    let inner = inner_radius.unwrap_or_else(|| star_inner_radius(n, outer_radius));
    let outer_step = TAU / n as f32;
    let inner_angle = outer_step / 2.0;
    let mut pts = Vec::with_capacity(2 * n);
    for k in 0..n {
        let ao = start_angle + k as f32 * outer_step;
        let ai = start_angle + inner_angle + k as f32 * outer_step;
        pts.push(Point3D::new(
            outer_radius * ao.cos(),
            outer_radius * ao.sin(),
            0.0,
        ));
        pts.push(Point3D::new(inner * ai.cos(), inner * ai.sin(), 0.0));
    }
    polygon(&pts)
}

/// Padanan `RegularPolygon(n, radius, start_angle)`: poligon beraturan
/// dengan circumradius `radius`, vertex pertama di `start_angle`.
pub fn regular_polygon(n: usize, radius: f32, start_angle: f32) -> VMobject {
    assert!(n >= 3, "regular_polygon butuh minimal 3 sisi");
    let step = TAU / n as f32;
    let pts: Vec<Point3D> = (0..n)
        .map(|k| {
            let a = start_angle + k as f32 * step;
            Point3D::new(radius * a.cos(), radius * a.sin(), 0.0)
        })
        .collect();
    polygon(&pts)
}

/// Padanan `Triangle(side_length)`: segitiga sama sisi menghadap atas
/// (vertex pertama di TAU/4), circumradius = `side_length / sqrt(3)`.
pub fn triangle(side_length: f32) -> VMobject {
    regular_polygon(3, side_length / 3.0f32.sqrt(), FRAC_PI_2)
}

// ---------------------------------------------------------------------------
// Cross / Elbow
// ---------------------------------------------------------------------------

/// Padanan `Cross()`: dua garis diagonal silang ("X") menyisi kotak
/// `size x size` berpusat di origin. `cross(2.0)` sama dengan default
/// Manim (`Line(UP+LEFT, DOWN+RIGHT)` dsb). Warna default merah Manim.
pub fn cross(size: f32) -> VMobject {
    let h = size / 2.0;
    let l1 = line(
        Point3D::new(-h, h, 0.0),
        Point3D::new(h, -h, 0.0),
    );
    let l2 = line(
        Point3D::new(h, h, 0.0),
        Point3D::new(-h, -h, 0.0),
    );
    let mut g = VMobject::vgroup(vec![l1, l2]);
    set_family_stroke(&mut g, crate::colors::RED_C, 6.0);
    g
}

/// Padanan `Elbow(width, angle)`: L-shape dua segmen. Meniru Manim:
/// corner di `(w, w)` dengan kaki ke `(0, w)` dan `(w, 0)`, lalu dirotasi
/// `angle` (radian) sekitar ORIGIN.
pub fn elbow(width: f32, angle: f32) -> VMobject {
    let rot = |p: Point3D| {
        let (s, c) = angle.sin_cos();
        Point3D::new(p.x * c - p.y * s, p.x * s + p.y * c, 0.0)
    };
    let corners = [
        rot(Point3D::new(0.0, width, 0.0)),
        rot(Point3D::new(width, width, 0.0)),
        rot(Point3D::new(width, 0.0, 0.0)),
    ];
    let mut curves = Vec::with_capacity(2);
    for w in corners.windows(2) {
        let (a, b) = (w[0], w[1]);
        curves.push(CubicBezier {
            p0: a,
            p1: a.lerp(b, 1.0 / 3.0),
            p2: a.lerp(b, 2.0 / 3.0),
            p3: b,
        });
    }
    let mut v = VMobject::new();
    v.set_from_curves(curves);
    v
}

// ---------------------------------------------------------------------------
// Angle
// ---------------------------------------------------------------------------

/// Irisan dua garis tak-terhingga (p0 -> p3 tiap VMobject), proyeksi 2D.
/// `None` bila hampir sejajar.
fn line_intersection(a: &VMobject, b: &VMobject) -> Option<Point3D> {
    let pa = a.points();
    let pb = b.points();
    if pa.len() < 2 || pb.len() < 2 {
        return None;
    }
    let (p0, p1) = (pa[0], pa[pa.len() - 1]);
    let (q0, q1) = (pb[0], pb[pb.len() - 1]);
    let d1 = p1 - p0;
    let d2 = q1 - q0;
    let denom = d1.x * d2.y - d1.y * d2.x;
    if denom.abs() < 1e-9 {
        return None;
    }
    let diff = q0 - p0;
    let t = (diff.x * d2.y - diff.y * d2.x) / denom;
    Some(p0 + d1 * t)
}

/// Sudut antara dua garis (dari arah `p0 -> p3` masing-masing), CCW dari
/// `line1` ke `line2`, dalam radian (padanan `Angle.get_value()`).
pub fn angle_value(line1: &VMobject, line2: &VMobject) -> f32 {
    let dirs = (line1.points(), line2.points());
    if dirs.0.len() < 2 || dirs.1.len() < 2 {
        return 0.0;
    }
    let d1 = dirs.0[dirs.0.len() - 1] - dirs.0[0];
    let d2 = dirs.1[dirs.1.len() - 1] - dirs.1[0];
    let a1 = d1.y.atan2(d1.x);
    let a2 = d2.y.atan2(d2.x);
    let mut sweep = a2 - a1;
    while sweep <= 0.0 {
        sweep += TAU;
    }
    sweep
}

/// Padanan `Angle(line1, line2, radius, other_angle=False)`: busur antara
/// dua garis + segmen radius (garis dari vertex ke tengah busur —
/// pengganti "label radius" tanpa font). Kedua garis diasumsikan start
/// di vertex (padanan quadrant `(1, 1)` Manim). Garis sejajar
/// menghasilkan VMobject kosong (degradasi ala Manim).
///
/// Struktur hasil: VGroup `[busur, radius_line]`.
pub fn angle(line1: &VMobject, line2: &VMobject, radius: f32, other_angle: bool) -> VMobject {
    let Some(vertex) = line_intersection(line1, line2) else {
        // padanan Manim: garis sejajar di bidang xy -> Angle kosong
        return VMobject::new();
    };
    let dirs = (line1.points(), line2.points());
    let d1 = dirs.0[dirs.0.len() - 1] - dirs.0[0];
    let d2 = dirs.1[dirs.1.len() - 1] - dirs.1[0];
    let (a1, a2) = (d1.y.atan2(d1.x), d2.y.atan2(d2.x));
    let (start, sweep) = if other_angle {
        let mut s = a1 - a2;
        while s <= 0.0 {
            s += TAU;
        }
        (a2, s)
    } else {
        let mut s = a2 - a1;
        while s <= 0.0 {
            s += TAU;
        }
        (a1, s)
    };
    let arc_v = arc(vertex, radius, start, sweep);
    let mid = start + sweep / 2.0;
    let radius_end = vertex + Point3D::new(mid.cos(), mid.sin(), 0.0) * radius;
    VMobject::vgroup(vec![arc_v, line(vertex, radius_end)])
}

/// Padanan `Angle.from_three_points(A, B, C)`: sudut `∠ABC` di vertex B,
/// antara sinar B->A dan B->C. Sama seperti [`angle`] hasilnya VGroup
/// `[busur, radius_line]`.
pub fn angle_from_three_points(a: Point3D, b: Point3D, c: Point3D, radius: f32) -> VMobject {
    let l1 = line(b, a);
    let l2 = line(b, c);
    angle(&l1, &l2, radius, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::point::DOWN;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    // --- Arrow ------------------------------------------------------------

    #[test]
    fn arrow_structure_and_tip_proportion_long_line() {
        // garis panjang: tip = permintaan penuh
        let a = arrow(
            Point3D::new(-4.0, 0.0, 0.0),
            Point3D::new(4.0, 0.0, 0.0),
            DEFAULT_ARROW_TIP_LENGTH,
        );
        assert_eq!(a.submobjects.len(), 2, "shaft + tip");
        let shaft = &a.submobjects[0];
        let tip = &a.submobjects[1];
        // ujung shaft = pangkal tip (end - tip_len)
        assert!(approx(shaft.points()[3].x, 4.0 - DEFAULT_ARROW_TIP_LENGTH));
        // apex tip tepat di `end`
        assert!(approx(tip.points()[0].x, 4.0) && approx(tip.points()[0].y, 0.0));
        // tip terisi
        assert!(tip.fill_opacity > 0.9);
    }

    #[test]
    fn arrow_tip_clamped_for_short_line() {
        // garis 0.2 unit: tip dibatasi 50% panjang = 0.1
        let a = arrow(Point3D::ZERO, Point3D::new(0.2, 0.0, 0.0), 0.5);
        let shaft = &a.submobjects[0];
        assert!(approx(shaft.points()[3].x, 0.2 - 0.1), "shaft={:?}", shaft.points()[3]);
        let tip = &a.submobjects[1];
        assert!(approx(tip.points()[0].x, 0.2));
    }

    #[test]
    fn arrow_diagonal_direction() {
        let a = arrow(
            Point3D::ZERO,
            Point3D::new(3.0, 4.0, 0.0),
            DEFAULT_ARROW_TIP_LENGTH,
        );
        // panjang 5, tip 0.25 -> pangkal shaft di jarak 4.75 dari start
        let shaft_end = a.submobjects[0].points()[3];
        assert!(approx(shaft_end.length(), 4.75), "len={}", shaft_end.length());
    }

    #[test]
    fn double_arrow_has_two_tips() {
        let a = double_arrow(
            Point3D::new(-3.0, 0.0, 0.0),
            Point3D::new(3.0, 0.0, 0.0),
            0.3,
        );
        assert_eq!(a.submobjects.len(), 3, "tip_start + shaft + tip_end");
        assert!(approx(a.submobjects[0].points()[0].x, -3.0));
        assert!(approx(a.submobjects[2].points()[0].x, 3.0));
        // shaft menyusut di kedua ujung
        let shaft = &a.submobjects[1];
        assert!(approx(shaft.points()[0].x, -3.0 + 0.3));
        assert!(approx(shaft.points()[3].x, 3.0 - 0.3));
    }

    // --- ArcBetweenPoints / CurvedArrow / CurvedDoubleArrow -----------------

    #[test]
    fn arc_between_points_quarter_circle() {
        // chord (2,0)->(0,2), sweep 90°: pusat di origin, radius 2
        let a = arc_between_points(
            Point3D::new(2.0, 0.0, 0.0),
            Point3D::new(0.0, 2.0, 0.0),
            FRAC_PI_2,
        );
        assert_eq!(a.num_curves(), 1, "sweep <= 90° jadi satu segmen");
        // melewati kedua ujung
        assert!(approx(a.points()[0].x, 2.0) && approx(a.points()[0].y, 0.0));
        let last = *a.points().last().unwrap();
        assert!(approx(last.x, 0.0) && approx(last.y, 2.0));
        // titik tengah busur tepat di (sqrt(2), sqrt(2))
        let mid = a.curves()[0].point_at(0.5);
        assert!(approx(mid.x, 2.0f32.sqrt()) && approx(mid.y, 2.0f32.sqrt()));
    }

    #[test]
    fn arc_between_points_negative_sweep_bows_outward() {
        // sweep -90° dari (2,0) ke (0,-2): pusat (0,0), busur menonjol keluar
        let a = arc_between_points(
            Point3D::new(2.0, 0.0, 0.0),
            Point3D::new(0.0, -2.0, 0.0),
            -FRAC_PI_2,
        );
        assert!(approx(a.points()[0].x, 2.0));
        let last = *a.points().last().unwrap();
        assert!(approx(last.x, 0.0) && approx(last.y, -2.0));
        // tengah busur di (sqrt(2), -sqrt(2)) — menjauhi pusat
        let mid = a.curves()[0].point_at(0.5);
        assert!(approx(mid.x, 2.0f32.sqrt()) && approx(mid.y, -2.0f32.sqrt()));
    }

    #[test]
    fn arc_between_points_major_sweep_center_flips() {
        // sweep 270° CCW dari (1,0) ke (0,-1): tetap pusat origin radius 1
        let a = arc_between_points(
            Point3D::new(1.0, 0.0, 0.0),
            Point3D::new(0.0, -1.0, 0.0),
            3.0 * FRAC_PI_2,
        );
        // semua anchor di radius 1
        let pts = a.points();
        for i in (0..pts.len()).step_by(4) {
            assert!((pts[i].length() - 1.0).abs() < 1e-4, "dist={}", pts[i].length());
        }
        assert!((pts.last().unwrap().length() - 1.0).abs() < 1e-4);
        // melewati (0, 1): busur CCW lewat atas
        let passes_top = a
            .points()
            .iter()
            .any(|p| approx(p.y, 1.0) && approx(p.x, 0.0));
        assert!(passes_top, "busur mayor lewat (0,1)");
    }

    #[test]
    fn arc_between_points_zero_angle_is_straight_line() {
        let a = arc_between_points(
            Point3D::new(0.0, 0.0, 0.0),
            Point3D::new(4.0, 2.0, 0.0),
            0.0,
        );
        assert_eq!(a.num_curves(), 1);
        let mid = a.curves()[0].point_at(0.5);
        assert!(approx(mid.x, 2.0) && approx(mid.y, 1.0), "tengah = tengah chord");
        // titik sama -> kosong
        assert_eq!(
            arc_between_points(Point3D::ZERO, Point3D::ZERO, 1.0).num_curves(),
            0
        );
    }

    #[test]
    fn curved_arrow_tip_replaces_arc_end() {
        // chord (3,0)->(0,3), sweep 90°: pusat origin, r=3, panjang busur
        // = 3*pi/2. tip 0.3 -> delta = 0.1 rad dibuang dari ujung.
        let tip_len = 0.3;
        let ca = curved_arrow(
            Point3D::new(3.0, 0.0, 0.0),
            Point3D::new(0.0, 3.0, 0.0),
            FRAC_PI_2,
            tip_len,
        );
        assert_eq!(ca.submobjects.len(), 2, "busur + tip");
        let arc_v = &ca.submobjects[0];
        let tip = &ca.submobjects[1];
        // anchor awal busur tetap tepat di start
        assert!(approx(arc_v.points()[0].x, 3.0) && approx(arc_v.points()[0].y, 0.0));
        // apex tip tepat di end
        assert!(approx(tip.points()[0].x, 0.0) && approx(tip.points()[0].y, 3.0));
        assert!(tip.fill_opacity > 0.9, "tip terisi");
        // arah tip = tangent busur di end (sweep CCW): di (0,3) tangent (-1, 0)
        // -> pangkal tip (tengah sisi alas) = end - dir*tip = (0.3, 3.0)
        // (dua anchor sudut alas segitiga = index 3 dan 7 dari polygon tip)
        let base_mid = (tip.points()[3] + tip.points()[7]) / 2.0;
        assert!(
            approx(base_mid.x, 0.3) && approx(base_mid.y, 3.0),
            "base={base_mid:?}"
        );
        // panjang sumbu tip = tip_length
        assert!(approx((tip.points()[0] - base_mid).length(), tip_len));
        // anchor akhir busur dekat pangkal tip (selisih O(delta^2 * r))
        let arc_end = *arc_v.points().last().unwrap();
        assert!(
            (arc_end - base_mid).length() < 0.03,
            "seam={}",
            (arc_end - base_mid).length()
        );
        // busur terpotong: anchor akhir bukan lagi di end
        assert!((arc_end.y - 3.0).abs() > 1e-3, "ujung busur sudah dipotong");
    }

    #[test]
    fn curved_arrow_degenerate_angle_falls_back_to_straight() {
        // angle ~ 0 -> arrow lurus biasa: apex di end, shaft menyusut
        let ca = curved_arrow(
            Point3D::ZERO,
            Point3D::new(4.0, 0.0, 0.0),
            0.0,
            0.5,
        );
        assert_eq!(ca.submobjects.len(), 2, "shaft + tip");
        assert!(approx(ca.submobjects[0].points()[3].x, 3.5));
        assert!(approx(ca.submobjects[1].points()[0].x, 4.0));
        // start == end -> kosong
        assert_eq!(curved_arrow(Point3D::ZERO, Point3D::ZERO, 1.0, 0.3).num_curves(), 0);
    }

    #[test]
    fn curved_double_arrow_trims_both_ends() {
        let tip_len = 0.3;
        let cd = curved_double_arrow(
            Point3D::new(3.0, 0.0, 0.0),
            Point3D::new(0.0, 3.0, 0.0),
            FRAC_PI_2,
            tip_len,
        );
        assert_eq!(cd.submobjects.len(), 3, "tip_start + busur + tip_end");
        let tip_s = &cd.submobjects[0];
        let arc_v = &cd.submobjects[1];
        let tip_e = &cd.submobjects[2];
        // apex tip_start tepat di start (menghadap keluar path)
        assert!(approx(tip_s.points()[0].x, 3.0) && approx(tip_s.points()[0].y, 0.0));
        // apex tip_end tepat di end
        assert!(approx(tip_e.points()[0].x, 0.0) && approx(tip_e.points()[0].y, 3.0));
        // kedua ujung busur terpotong (tidak lagi tepat di start/end)
        let a0 = arc_v.points()[0];
        let a_last = *arc_v.points().last().unwrap();
        assert!((a0.x - 3.0).abs() > 1e-3, "ujung awal busur dipotong");
        assert!((a_last.y - 3.0).abs() > 1e-3, "ujung akhir busur dipotong");
        // semua anchor busur tetap di radius 3 dari pusat (0,0)
        let pts = arc_v.points();
        for i in (0..pts.len()).step_by(4) {
            assert!((pts[i].length() - 3.0).abs() < 1e-4);
        }
    }

    // --- Dot ------------------------------------------------------------------

    #[test]
    fn dot_defaults_filled_no_stroke() {
        let d = dot(Point3D::ZERO, DEFAULT_DOT_RADIUS);
        assert_eq!(d.num_curves(), 8, "lingkaran 8 segmen");
        assert!(d.is_closed());
        assert!(approx(d.fill_opacity, 1.0), "fill penuh");
        assert!(approx(d.stroke_width, 0.0), "tanpa stroke (default Manim)");
        // bbox = diameter
        let (min, max) = d.bounding_box().unwrap();
        assert!(approx(max.x - min.x, 2.0 * DEFAULT_DOT_RADIUS));
        // berpusat di titik yang diminta
        assert!(approx((min.x + max.x) / 2.0, 0.0));
        let d2 = dot(Point3D::new(2.0, -1.0, 0.0), 0.2);
        let (min2, max2) = d2.bounding_box().unwrap();
        assert!(approx((min2.x + max2.x) / 2.0, 2.0));
        assert!(approx((min2.y + max2.y) / 2.0, -1.0));
    }

    #[test]
    fn dot_with_border_keeps_fill_adds_stroke() {
        let d = dot_with_border(Point3D::ZERO, 0.1, 3.0);
        assert!(approx(d.fill_opacity, 1.0));
        assert!(approx(d.stroke_width, 3.0));
        assert!(d.is_closed());
    }

    // --- DashedLine / DashedVMobject ------------------------------------------

    #[test]
    fn dashed_line_segment_count_and_geometry() {
        // len = 6, ratio 0.5, dash_length 0.5 ->
        // n = max(2, ceil(6/0.5 * 0.5)) = 6; dash_len = 0.5, gap = 0.6
        let dl = dashed_line(
            Point3D::new(-3.0, 0.0, 0.0),
            Point3D::new(3.0, 0.0, 0.0),
            0.5,
            0.5,
        );
        assert_eq!(dl.submobjects.len(), 6, "6 dash");
        for sub in &dl.submobjects {
            assert_eq!(sub.num_curves(), 1, "dash = satu kurva");
            // semua dash di y = 0
            for p in sub.points() {
                assert!(approx(p.y, 0.0));
            }
        }
        // dash pertama mulai tepat di start, selesai 0.5 kemudian
        let first = &dl.submobjects[0];
        assert!(approx(first.points()[0].x, -3.0));
        assert!(approx(first.points()[3].x, -2.5));
        // dash terakhir berakhir tepat di end (path terbuka diakhiri dash)
        let last = &dl.submobjects[5];
        assert!(approx(last.points()[3].x, 3.0));
        // bbox sama dengan garis penuh
        let (min, max) = dl.bounding_box().unwrap();
        assert!(approx(max.x - min.x, 6.0) && approx(max.y - min.y, 0.0));
    }

    #[test]
    fn dashed_line_min_two_dashes_for_long_dash_request() {
        // dash_length 10 > panjang 1: n di-clamp ke 2, dash di awal & akhir
        let dl = dashed_line(Point3D::ZERO, Point3D::new(1.0, 0.0, 0.0), 10.0, 0.5);
        assert_eq!(dl.submobjects.len(), 2);
        let (min, max) = dl.bounding_box().unwrap();
        assert!(approx(max.x - min.x, 1.0));
        // dash pertama mulai di start, dash kedua berakhir di end
        assert!(approx(dl.submobjects[0].points()[0].x, 0.0));
        assert!(approx(dl.submobjects[1].points()[3].x, 1.0));
    }

    #[test]
    fn dashed_line_diagonal_and_ratio() {
        // garis diagonal (3,4) -> len 5, ratio 0.25, dash_length 1:
        // n = max(2, ceil(5/1 * 0.25)) = 2; tiap dash = r*len/n = 0.625
        // -> total tergambar 1.25
        let dl = dashed_line(
            Point3D::ZERO,
            Point3D::new(3.0, 4.0, 0.0),
            1.0,
            0.25,
        );
        assert_eq!(dl.submobjects.len(), 2);
        let drawn: f32 = dl
            .submobjects
            .iter()
            .map(|s| {
                let c = &s.curves()[0];
                (c.p3 - c.p0).length()
            })
            .sum();
        assert!((drawn - 1.25).abs() < 1e-3, "drawn={}", drawn);
        // dash pertama mulai tepat di start (path terbuka diawali dash)
        assert!(approx(dl.submobjects[0].points()[0].length(), 0.0));
    }

    #[test]
    fn dashed_vmobject_on_closed_circle() {
        let circ = crate::shapes::circle(Point3D::ZERO, 1.0);
        let dashed = dashed_vmobject(&circ, 8, 0.5, 0.0);
        assert_eq!(dashed.submobjects.len(), 8, "closed: n dash");
        // semua anchor dash tepat di radius 1
        for sub in &dashed.submobjects {
            for i in (0..sub.points().len()).step_by(4) {
                assert!((sub.points()[i].length() - 1.0).abs() < 1e-4);
            }
        }
        // dash pertama mulai tepat di titik awal lingkaran
        assert!(approx(dashed.submobjects[0].points()[0].x, 1.0));
    }

    #[test]
    fn dashed_pieces_inherit_source_style() {
        let mut l = crate::shapes::line(Point3D::ZERO, Point3D::new(4.0, 0.0, 0.0));
        l.stroke_color = crate::colors::BLUE_C;
        l.stroke_width = 7.5;
        let dl = dashed_vmobject(&l, 4, 0.5, 0.0);
        assert!(dl.submobjects.len() >= 2);
        for sub in &dl.submobjects {
            assert!(approx(sub.stroke_width, 7.5));
            assert!(approx(sub.stroke_color.r, crate::colors::BLUE_C.r));
            assert!(approx(sub.stroke_color.b, crate::colors::BLUE_C.b));
        }
    }

    #[test]
    fn dash_offset_shifts_pattern() {
        let l = crate::shapes::line(
            Point3D::new(-2.0, 0.0, 0.0),
            Point3D::new(2.0, 0.0, 0.0),
        );
        let base = dashed_vmobject(&l, 4, 0.5, 0.0);
        let shifted = dashed_vmobject(&l, 4, 0.5, 0.5);
        // tanpa offset: dash pertama mulai tepat di awal path
        assert!(approx(base.submobjects[0].points()[0].x, -2.0));
        // offset setengah periode: dash pertama mulai bergeser
        let x0 = shifted.submobjects[0].points()[0].x;
        assert!(x0 > -2.0 + 1e-3, "x0={x0}");
        // offset penuh (1.0) menggeser pola satu periode: himpunan posisi
        // dash sama (pola periodik), hanya urutan submobject yang berputar
        let full = dashed_vmobject(&l, 4, 0.5, 1.0);
        let mut bxs: Vec<f32> = base
            .submobjects
            .iter()
            .map(|s| s.points()[0].x)
            .collect();
        bxs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut fxs: Vec<f32> = full
            .submobjects
            .iter()
            .map(|s| s.points()[0].x)
            .collect();
        fxs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(bxs.len(), fxs.len());
        for (a, b) in bxs.iter().zip(fxs.iter()) {
            assert!(approx(*a, *b), "bx={a} fx={b}");
        }
    }

    #[test]
    fn dashed_degenerate_inputs() {
        // rasio 0 -> tidak ada dash tergambar
        let l = crate::shapes::line(Point3D::ZERO, Point3D::new(2.0, 0.0, 0.0));
        assert_eq!(dashed_vmobject(&l, 4, 0.0, 0.0).num_curves(), 0);
        // num_dashes 0 atau path kosong -> VMobject kosong
        assert_eq!(dashed_vmobject(&l, 0, 0.5, 0.0).num_curves(), 0);
        assert_eq!(dashed_vmobject(&VMobject::new(), 4, 0.5, 0.0).num_curves(), 0);
    }

    // --- Brace ------------------------------------------------------------

    #[test]
    fn brace_of_length_geometry() {
        let b = brace_of_length(4.0, DOWN);
        let (min, max) = b.bounding_box().unwrap();
        // baseline di y=0, cusp turun ke -BRACE_HEIGHT, lebar = length
        assert!(approx(max.x - min.x, 4.0), "width={}", max.x - min.x);
        assert!(approx(max.y, 0.0) && approx(min.y, -BRACE_HEIGHT));
        // path brace terbuka (tip ke tip), seperti "{" — fill Manim yang menutup
        assert!(!b.is_closed());
        // kedua tip tepat di baseline pada ujung panjang
        assert!(approx(b.points()[0].x, -2.0) && approx(b.points()[0].y, 0.0));
        let last = *b.points().last().unwrap();
        assert!(approx(last.x, 2.0) && approx(last.y, 0.0));
        assert!(b.fill_opacity > 0.9);
    }

    #[test]
    fn brace_cusp_is_farthest_in_direction() {
        let b = brace_of_length(4.0, DOWN);
        let tip = brace_tip(&b, DOWN);
        assert!(approx(tip.y, -BRACE_HEIGHT) && approx(tip.x, 0.0));
        // cusp tajam: dua kurva bertemu di situ (anchor cusp muncul 2x)
        let cusps = b
            .points()
            .iter()
            .filter(|p| approx(p.x, 0.0) && approx(p.y, -BRACE_HEIGHT))
            .count();
        assert!(cusps >= 2, "cusp harus anchor bersama dua kurva");
    }

    #[test]
    fn brace_wraps_mobject_with_buff() {
        let sq = crate::shapes::square(2.0);
        let b = brace(&sq, DOWN, 0.2);
        let (min, max) = b.bounding_box().unwrap();
        // lebar mengikuti objek, baseline di bawah objek + buff
        assert!(approx(max.x - min.x, 2.0));
        assert!(approx(max.y, -1.0 - 0.2), "max.y={}", max.y);
        assert!(approx(min.y, -1.0 - 0.2 - BRACE_HEIGHT));
        // brace ke atas: baseline di atas objek, cusp menghadap UP
        let bu = brace(&sq, crate::point::UP, 0.1);
        let (min, _) = bu.bounding_box().unwrap();
        assert!(approx(min.y, 1.0 + 0.1));
        let tip = brace_tip(&bu, crate::point::UP);
        assert!(approx(tip.y, 1.0 + 0.1 + BRACE_HEIGHT));
    }

    #[test]
    fn brace_between_points_auto_direction() {
        // garis horizontal kiri -> kanan: brace otomatis "di bawah"
        let b = brace_between(
            Point3D::new(-2.0, 1.0, 0.0),
            Point3D::new(2.0, 1.0, 0.0),
            Point3D::ZERO,
        );
        let (min, max) = b.bounding_box().unwrap();
        assert!(approx(max.y, 1.0) && approx(min.y, 1.0 - BRACE_HEIGHT));
        assert!(approx(max.x - min.x, 4.0));
        // arah eksplisit UP: cusp di atas
        let bu = brace_between(
            Point3D::new(-2.0, 0.0, 0.0),
            Point3D::new(2.0, 0.0, 0.0),
            crate::point::UP,
        );
        assert!(approx(bu.bounding_box().unwrap().1.y, BRACE_HEIGHT));
    }

    // --- Ellipse / Annulus / Sector ----------------------------------------

    #[test]
    fn ellipse_bbox_and_curves() {
        let e = ellipse(Point3D::new(1.0, 2.0, 0.0), 6.0, 3.0);
        assert_eq!(e.num_curves(), 8);
        assert!(e.is_closed());
        let (min, max) = e.bounding_box().unwrap();
        assert!(approx(max.x - min.x, 6.0), "w={}", max.x - min.x);
        assert!(approx(max.y - min.y, 3.0), "h={}", max.y - min.y);
        assert!(approx((min.x + max.x) / 2.0, 1.0));
        assert!(approx((min.y + max.y) / 2.0, 2.0));
    }

    #[test]
    fn annulus_two_contours() {
        let an = annulus(Point3D::ZERO, 0.5, 1.5);
        assert_eq!(an.submobjects.len(), 2);
        assert_eq!(an.family_curve_count(), 16, "8 + 8 segmen");
        let (min, max) = an.bounding_box().unwrap();
        assert!(approx(max.x - min.x, 3.0));
        // kontur dalam: anchor pada radius 0.5
        let inner = &an.submobjects[1];
        for cu in inner.curves() {
            assert!(approx(cu.p0.length(), 0.5));
        }
    }

    #[test]
    fn sector_arc_plus_radii() {
        let s = sector(Point3D::ZERO, 2.0, 0.0, FRAC_PI_2);
        assert_eq!(s.submobjects.len(), 3, "arc + 2 radius");
        let arc0 = &s.submobjects[0];
        assert_eq!(arc0.num_curves(), 1);
        // titik awal busur = ujung radius pertama
        assert!(approx(arc0.points()[0].x, 2.0) && approx(arc0.points()[0].y, 0.0));
        let r1 = &s.submobjects[1];
        assert!(approx(r1.points()[0].x, 2.0) && approx(r1.points()[0].y, 0.0));
        assert!(approx(r1.points()[3].x, 0.0) && approx(r1.points()[3].y, 0.0));
        let r2 = &s.submobjects[2];
        assert!(approx(r2.points()[3].x, 0.0) && approx(r2.points()[3].y, 2.0));
    }

    // --- Star / RegularPolygon / Triangle ----------------------------------

    #[test]
    fn star_structure_and_radii() {
        let s = star(5, 1.0, None, FRAC_PI_2);
        assert_eq!(s.num_curves(), 10, "2n vertex");
        assert!(s.is_closed());
        // vertex luar atas tepat di (0, 1) (anchor pertama, start TAU/4)
        assert!(approx(s.points()[0].x, 0.0) && approx(s.points()[0].y, 1.0));
        // radius dalam formula Manim (density 2) ~ 0.382
        let has_inner = s
            .points()
            .iter()
            .any(|p| (p.length() - 0.382).abs() < 5e-3);
        assert!(has_inner, "ada vertex dalam di radius ~0.382");
    }

    #[test]
    fn star_explicit_inner_radius() {
        let s = star(7, 2.0, Some(1.0), 0.0);
        assert_eq!(s.num_curves(), 14);
        let (min, max) = s.bounding_box().unwrap();
        // seluruh titik di antara inner dan outer radius
        for p in s.points() {
            assert!(p.length() <= 2.0 + 1e-4 && p.length() >= 1.0 - 1e-4);
        }
        assert!(max.x - min.x > 0.0);
    }

    #[test]
    fn regular_polygon_vertices_on_circumradius() {
        let p = regular_polygon(6, 1.5, FRAC_PI_2);
        assert_eq!(p.num_curves(), 6);
        assert!(p.is_closed());
        for cu in p.curves() {
            assert!(approx(cu.p0.length(), 1.5), "vertex di circumradius");
        }
        // vertex pertama di start_angle = atas
        assert!(approx(p.points()[0].x, 0.0) && approx(p.points()[0].y, 1.5));
    }

    #[test]
    fn triangle_points_up_with_side_length() {
        let t = triangle(3.0);
        assert_eq!(t.num_curves(), 3);
        let r = 3.0 / 3.0f32.sqrt();
        // vertex atas di (0, r) — anchor pertama poligon
        assert!(approx(t.points()[0].x, 0.0) && approx(t.points()[0].y, r), "circumradius={}", r);
        // vertex bawah: p3 kurva-1 (idx 3) dan p3 kurva-2 (idx 7), simetris
        let v1 = t.points()[3];
        let v2 = t.points()[7];
        assert!(approx(v1.x, -v2.x), "v1={v1:?} v2={v2:?}");
        assert!(approx(v1.y, v2.y) && v1.y < 0.0);
        // panjang sisi bawah = side_length
        let side = (v1 - v2).length();
        assert!(approx(side, 3.0), "side={}", side);
    }

    // --- Cross / Elbow ------------------------------------------------------

    #[test]
    fn cross_two_diagonal_lines() {
        let c = cross(2.0);
        assert_eq!(c.submobjects.len(), 2);
        assert_eq!(c.family_curve_count(), 2);
        let (min, max) = c.bounding_box().unwrap();
        assert!(approx(max.x - min.x, 2.0) && approx(max.y - min.y, 2.0));
        // gaya Manim: stroke merah width 6
        assert!(approx(c.submobjects[0].stroke_width, 6.0));
        assert!(approx(c.submobjects[0].stroke_color.r, crate::colors::RED_C.r));
        // garis pertama dari UL ke DR
        assert!(approx(c.submobjects[0].points()[0].x, -1.0));
        assert!(approx(c.submobjects[0].points()[3].x, 1.0));
    }

    #[test]
    fn elbow_two_segments_not_closed() {
        let e = elbow(1.0, 0.0);
        assert_eq!(e.num_curves(), 2);
        assert!(!e.is_closed());
        let (min, max) = e.bounding_box().unwrap();
        assert!(approx(max.x - min.x, 1.0) && approx(max.y - min.y, 1.0));
        // corner di (w, w): anchor p3 kurva-1 (idx 3) == p0 kurva-2 (idx 4);
        // kaki ke (0, w) (idx 0) dan (w, 0) (idx 7)
        assert!(approx(e.points()[0].x, 0.0) && approx(e.points()[0].y, 1.0));
        assert!(approx(e.points()[3].x, 1.0) && approx(e.points()[3].y, 1.0));
        assert!(approx(e.points()[4].x, 1.0) && approx(e.points()[4].y, 1.0));
        assert!(approx(e.points()[7].x, 1.0) && approx(e.points()[7].y, 0.0));
    }

    #[test]
    fn elbow_rotates_about_origin() {
        let e = elbow(1.0, FRAC_PI_2);
        // rotasi 90° CCW: corner (1,1) -> (-1,1)
        assert!(approx(e.points()[4].x, -1.0) && approx(e.points()[4].y, 1.0));
    }

    // --- Angle --------------------------------------------------------------

    fn seg(a: Point3D, b: Point3D) -> VMobject {
        line(a, b)
    }

    #[test]
    fn angle_value_right_angle() {
        let l1 = seg(Point3D::ZERO, Point3D::new(2.0, 0.0, 0.0));
        let l2 = seg(Point3D::ZERO, Point3D::new(0.0, 2.0, 0.0));
        let v = angle_value(&l1, &l2);
        assert!((v - FRAC_PI_2).abs() < 1e-5, "v={}", v);
    }

    #[test]
    fn angle_arc_at_radius_with_radius_line() {
        let l1 = seg(Point3D::ZERO, Point3D::new(2.0, 0.0, 0.0));
        let l2 = seg(Point3D::ZERO, Point3D::new(0.0, 2.0, 0.0));
        let a = angle(&l1, &l2, 0.5, false);
        assert_eq!(a.submobjects.len(), 2, "busur + radius");
        let arc_v = &a.submobjects[0];
        // semua ANCHOR busur (bukan handle) berjarak radius dari vertex
        let pts = arc_v.points();
        for i in (0..pts.len()).step_by(4) {
            assert!((pts[i].length() - 0.5).abs() < 1e-4, "dist={}", pts[i].length());
        }
        assert!((pts.last().unwrap().length() - 0.5).abs() < 1e-4);
        // busur dari 0 ke 90°: anchor awal (0.5, 0), akhir (0, 0.5)
        assert!(approx(pts[0].x, 0.5));
        assert!(approx(pts.last().unwrap().y, 0.5));
        // radius line: dari vertex ke bisector 45°
        let rl = &a.submobjects[1];
        assert!(approx(rl.points()[0].x, 0.0) && approx(rl.points()[0].y, 0.0));
        let bis = 0.5 * (FRAC_PI_2 / 2.0).cos();
        assert!(approx(rl.points()[3].x, bis) && approx(rl.points()[3].y, bis));
    }

    #[test]
    fn angle_other_direction_and_parallel() {
        let l1 = seg(Point3D::ZERO, Point3D::new(2.0, 0.0, 0.0));
        let l2 = seg(Point3D::ZERO, Point3D::new(0.0, 2.0, 0.0));
        // other_angle: busur 270° (sisa dari 90°)
        let a = angle(&l1, &l2, 0.5, true);
        let arc_v = &a.submobjects[0];
        assert_eq!(arc_v.num_curves(), 3, "270° dibagi segmen <= 90°");
        // garis sejajar -> VMobject kosong (degradasi Manim)
        let p1 = seg(Point3D::ZERO, Point3D::new(1.0, 0.0, 0.0));
        let p2 = seg(Point3D::new(0.0, 1.0, 0.0), Point3D::new(1.0, 1.0, 0.0));
        let empty = angle(&p1, &p2, 0.5, false);
        assert_eq!(empty.num_curves(), 0);
        assert!(empty.submobjects.is_empty());
    }

    #[test]
    fn angle_from_three_points_at_vertex_b() {
        // ∠ABC dengan vertex B di origin
        let a = super::angle_from_three_points(
            Point3D::new(2.0, 0.0, 0.0),
            Point3D::ZERO,
            Point3D::new(0.0, 2.0, 0.0),
            0.5,
        );
        let arc_v = &a.submobjects[0];
        assert!(approx(arc_v.points()[0].x, 0.5) && approx(arc_v.points()[0].y, 0.0));
    }

    // --- family style helpers ----------------------------------------------

    #[test]
    fn set_family_style_recurses() {
        let mut g = VMobject::vgroup(vec![
            line(Point3D::ZERO, Point3D::new(1.0, 0.0, 0.0)),
            line(Point3D::ZERO, Point3D::new(0.0, 1.0, 0.0)),
        ]);
        set_family_stroke(&mut g, crate::colors::TEAL_C, 2.5);
        set_family_fill(&mut g, crate::colors::YELLOW_C, 0.4);
        assert!(approx(g.stroke_width, 2.5));
        assert!(approx(g.submobjects[1].stroke_width, 2.5));
        assert!(approx(g.submobjects[1].stroke_color.g, crate::colors::TEAL_C.g));
        assert!(approx(g.submobjects[0].fill_opacity, 0.4));
    }
}
