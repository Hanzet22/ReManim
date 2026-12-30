//! NumberLine & Axes — padanan `manim.mobject.graphing.number_line` dan
//! `manim.mobject.graphing.coordinate_systems.Axes`.
//!
//! Label angka memakai [`BuiltinStrokeFont`] — font geometris seven-segment
//! buatan sendiri berbasis polyline stroke (tanpa file font, tanpa
//! dependensi ke crate lain), sesuai kebutuhan core yang pure-Rust.
//!
//! Konvensi: NumberLine horizontal berpusat di ORIGIN; angka dipetakan
//! linear ke `[-length/2, +length/2]`. [`Axes`] menyilangkan dua
//! NumberLine pada koordinat (0, 0).

use crate::bezier::CubicBezier;
use crate::mobject::VMobject;
use crate::mobjects::{arrow_tip, DEFAULT_ARROW_TIP_LENGTH};
use crate::point::{FRAME_HEIGHT, FRAME_WIDTH, ORIGIN, Point3D, RIGHT, UP};
use crate::shapes::line;

use std::f32::consts::FRAC_PI_2;

// ---------------------------------------------------------------------------
// BuiltinStrokeFont — font digit geometris seven-segment
// ---------------------------------------------------------------------------

/// Font digit stroke geometris bawaan (padanan konsep `BuiltinStrokeFont`
/// di remanim-math, tapi implementasi sendiri gaya seven-segment).
///
/// Sel karakter: lebar [`BuiltinStrokeFont::width`], tinggi
/// [`BuiltinStrokeFont::height`] (default 0.6 x 1.0), baseline di y=0.
/// Mendukung digit `0-9`, `-` (minus), dan `.` (titik desimal).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuiltinStrokeFont {
    pub width: f32,
    pub height: f32,
}

impl Default for BuiltinStrokeFont {
    fn default() -> Self {
        Self {
            width: 0.6,
            height: 1.0,
        }
    }
}

impl BuiltinStrokeFont {
    pub fn new() -> Self {
        Self::default()
    }

    /// Segmen stroke (7-segment): koordinat dalam sel [0,w] x [0,h].
    /// a=atas, b=kanan-atas, c=kanan-bawah, d=bawah, e=kiri-bawah,
    /// f=kiri-atas, g=tengah.
    fn seg(&self, which: u8) -> CubicBezier {
        let (w, h) = (self.width, self.height);
        let hm = h / 2.0;
        let (a, b) = match which {
            b'a' => ((0.0, h), (w, h)),
            b'b' => ((w, h), (w, hm)),
            b'c' => ((w, hm), (w, 0.0)),
            b'd' => ((0.0, 0.0), (w, 0.0)),
            b'e' => ((0.0, hm), (0.0, 0.0)),
            b'f' => ((0.0, h), (0.0, hm)),
            _ => ((0.0, hm), (w, hm)), // g
        };
        let pa = Point3D::new(a.0, a.1, 0.0);
        let pb = Point3D::new(b.0, b.1, 0.0);
        CubicBezier {
            p0: pa,
            p1: pa.lerp(pb, 1.0 / 3.0),
            p2: pa.lerp(pb, 2.0 / 3.0),
            p3: pb,
        }
    }

    /// Kurva stroke karakter (baseline y=0, sel dari x=0).
    /// Karakter lain -> kosong.
    pub fn curves(&self, ch: char) -> Vec<CubicBezier> {
        // set segmen per digit (a..g)
        let sets: &[(char, &[u8])] = &[
            (b'0' as char, b"abcdef"),
            (b'1' as char, b"bc"),
            (b'2' as char, b"abged"),
            (b'3' as char, b"abgcd"),
            (b'4' as char, b"fgbc"),
            (b'5' as char, b"afgcd"),
            (b'6' as char, b"afgedc"),
            (b'7' as char, b"abc"),
            (b'8' as char, b"abcdefg"),
            (b'9' as char, b"abcdfg"),
        ];
        match ch {
            '0'..='9' => {
                let set = sets[ch as usize - '0' as usize].1;
                set.iter().map(|&s| self.seg(s)).collect()
            }
            '-' => vec![self.seg(b'g')],
            '.' => {
                // titik desimal: tick kecil di bawah baseline, sisi kanan
                let w = self.width;
                let dy = -0.08 * self.height;
                let pa = Point3D::new(0.62 * w, dy, 0.0);
                let pb = Point3D::new(0.85 * w, dy, 0.0);
                vec![CubicBezier {
                    p0: pa,
                    p1: pa.lerp(pb, 1.0 / 3.0),
                    p2: pa.lerp(pb, 2.0 / 3.0),
                    p3: pb,
                }]
            }
            _ => Vec::new(),
        }
    }

    /// Lebar maju (advance) karakter dalam satuan sel.
    pub fn advance(&self, ch: char) -> f32 {
        match ch {
            '0'..='9' | '-' => self.width,
            '.' => self.width * 0.5,
            _ => 0.0,
        }
    }

    /// Gap antar karakter dalam satuan sel.
    pub fn gap(&self) -> f32 {
        self.width * 0.25
    }
}

/// Bangun satu baris teks digit sebagai VMobject: satu submobject per
/// karakter, baseline di y=0, tinggi sel di-scale menjadi `height`
/// (0.0 atau teks kosong -> VMobject kosong). Teks dipusatkan di x=0.
pub fn digit_text(text: &str, height: f32) -> VMobject {
    let font = BuiltinStrokeFont::new();
    let mut subs = Vec::new();
    let mut x = 0.0f32;
    for ch in text.chars() {
        let mut sub = VMobject::new();
        sub.set_from_curves(font.curves(ch));
        if sub.num_curves() > 0 {
            sub.shift(Point3D::new(x, 0.0, 0.0));
            subs.push(sub);
        }
        x += font.advance(ch) + font.gap();
    }
    let total = (x - font.gap()).max(0.0);
    let mut group = VMobject::vgroup(subs);
    // pusatkan di x=0 (dalam satuan sel) lalu scale ke tinggi label
    group.shift(Point3D::new(-total / 2.0, 0.0, 0.0));
    if height > 0.0 {
        group.scale_about(height, ORIGIN);
    }
    group
}

/// Jumlah desimal untuk label dari `step` (0.5 -> 1, 0.25 -> 2, 1 -> 0).
fn decimals_for_step(step: f64) -> usize {
    let mut s = step;
    let mut d = 0usize;
    while (s.round() - s).abs() > 1e-6 && d < 8 {
        s *= 10.0;
        d += 1;
    }
    d
}

/// Format angka label: `format_label(2.5, 1) == "2.5"`. Minus nol
/// (`-0.0`) dibersihkan jadi `"0.0"`.
pub fn format_label(value: f32, decimals: usize) -> String {
    let v = value as f64;
    let s = format!("{:.*}", decimals, v);
    // bersihkan "-0" dan "-0.00..." (nol negatif hasil rounding)
    if s.starts_with('-')
        && s[1..]
            .chars()
            .all(|c| c == '0' || c == '.')
    {
        s[1..].to_string()
    } else {
        s
    }
}

// ---------------------------------------------------------------------------
// NumberLine
// ---------------------------------------------------------------------------

/// Garis bilangan horizontal — padanan `NumberLine` Manim.
///
/// Konvensi koordinat: angka `x_min` di `(-length/2, 0)`, `x_max` di
/// `(+length/2, 0)`, linear di antaranya. Ticks, tip, dan label angka
/// (font [`BuiltinStrokeFont`]) opsional lewat field publik / builder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberLine {
    pub x_min: f32,
    pub x_max: f32,
    pub step: f32,
    /// Panjang garis dalam unit scene.
    pub length: f32,
    /// Panjang tick (menembus garis, tersedia dua sisi).
    pub tick_length: f32,
    pub include_ticks: bool,
    pub include_tip: bool,
    pub tip_length: f32,
    /// Tinggi label angka (unit scene); 0.0 = tanpa label.
    pub label_height: f32,
    /// Jarak label dari garis/tick.
    pub label_buff: f32,
}

impl Default for NumberLine {
    fn default() -> Self {
        Self {
            x_min: 0.0,
            x_max: 8.0,
            step: 1.0,
            length: 10.0,
            tick_length: 0.12,
            include_ticks: true,
            include_tip: false,
            tip_length: DEFAULT_ARROW_TIP_LENGTH,
            label_height: 0.0,
            label_buff: 0.25,
        }
    }
}

impl NumberLine {
    pub fn new(x_min: f32, x_max: f32, step: f32) -> Self {
        Self {
            x_min,
            x_max,
            step,
            ..Self::default()
        }
    }

    pub fn with_length(mut self, length: f32) -> Self {
        self.length = length;
        self
    }

    pub fn with_tick_length(mut self, tick_length: f32) -> Self {
        self.tick_length = tick_length;
        self
    }

    pub fn with_tip(mut self, tip_length: f32) -> Self {
        self.include_tip = true;
        self.tip_length = tip_length;
        self
    }

    pub fn without_ticks(mut self) -> Self {
        self.include_ticks = false;
        self
    }

    /// Aktifkan label angka dengan tinggi tertentu (unit scene).
    pub fn with_labels(mut self, height: f32) -> Self {
        self.label_height = height;
        self
    }

    /// Ukuran scene per unit angka.
    pub fn unit_size(&self) -> f32 {
        let span = self.x_max - self.x_min;
        if span.abs() < 1e-9 {
            0.0
        } else {
            self.length / span
        }
    }

    /// Nilai angka -> titik scene (garis berpusat ORIGIN, arah kanan).
    pub fn number_to_point(&self, value: f32) -> Point3D {
        let mid = (self.x_min + self.x_max) / 2.0;
        ORIGIN + RIGHT * ((value - mid) * self.unit_size())
    }

    /// Titik scene -> nilai angka (proyeksi x, padanan `point_to_number`).
    pub fn point_to_number(&self, p: Point3D) -> f32 {
        let mid = (self.x_min + self.x_max) / 2.0;
        p.x / self.unit_size() + mid
    }

    /// Daftar nilai tick: `x_min..=x_max` berjarak `step`.
    pub fn tick_values(&self) -> Vec<f32> {
        if self.step <= 0.0 || self.x_max <= self.x_min {
            return Vec::new();
        }
        let n = ((self.x_max - self.x_min) / self.step).round() as usize;
        let n = n.min(10_000);
        (0..=n)
            .map(|i| self.x_min + i as f32 * self.step)
            .filter(|v| *v <= self.x_max + self.step * 1e-4)
            .collect()
    }

    /// Padanan `get_tick_marks()`: VGroup berisi garis tick saja
    /// (tanpa garis sumbu, tip, atau label) pada posisi
    /// [`NumberLine::tick_values`], menembus garis dua sisi sejauh
    /// `tick_length / 2` seperti pada [`NumberLine::build`].
    pub fn get_tick_marks(&self) -> VMobject {
        let half = UP * (self.tick_length / 2.0);
        let ticks: Vec<VMobject> = self
            .tick_values()
            .iter()
            .map(|v| {
                let p = self.number_to_point(*v);
                line(p - half, p + half)
            })
            .collect();
        VMobject::vgroup(ticks)
    }

    /// Padanan `get_tick_labels()`: VGroup label digit (font
    /// [`BuiltinStrokeFont`]) untuk setiap nilai tick, diletakkan di
    /// bawah garis pada posisi tick — layout sama persis dengan label
    /// pada [`NumberLine::build`]. Kosong bila `label_height == 0`
    /// (label dinonaktifkan).
    pub fn get_tick_labels(&self) -> VMobject {
        if self.label_height <= 0.0 {
            return VMobject::new();
        }
        let decimals = decimals_for_step(self.step as f64);
        let labels: Vec<VMobject> = self
            .tick_values()
            .iter()
            .map(|v| {
                let p = self.number_to_point(*v);
                let mut label = digit_text(&format_label(*v, decimals), self.label_height);
                let baseline_y = p.y - self.tick_length / 2.0 - self.label_buff;
                label.shift(Point3D::new(p.x, baseline_y, 0.0));
                label
            })
            .collect();
        VMobject::vgroup(labels)
    }

    /// Bangun VMobject: VGroup `[garis, tick..., (tip), (label...)]`.
    /// Label berupa [`digit_text`] per tick (di bawah garis).
    pub fn build(&self) -> VMobject {
        let mut subs: Vec<VMobject> = Vec::new();
        let start = self.number_to_point(self.x_min);
        let end = self.number_to_point(self.x_max);
        let axis_dir = (end - start).normalize_or_zero();

        // garis sumbu (menyusut di ujung max bila ada tip)
        let line_end = if self.include_tip {
            end - axis_dir * self.tip_length
        } else {
            end
        };
        subs.push(line(start, line_end));

        if self.include_tip {
            subs.push(arrow_tip(end, axis_dir, self.tip_length));
        }

        // ticks + labels
        let values = self.tick_values();
        for v in &values {
            let p = self.number_to_point(*v);
            if self.include_ticks && self.tick_length > 0.0 {
                let half = UP * (self.tick_length / 2.0);
                subs.push(line(p - half, p + half));
            }
            if self.label_height > 0.0 {
                let decimals = decimals_for_step(self.step as f64);
                let mut label = digit_text(&format_label(*v, decimals), self.label_height);
                // pusatkan di bawah tick: baseline = -(tick/2 + buff)
                let baseline_y = p.y - self.tick_length / 2.0 - self.label_buff;
                label.shift(Point3D::new(p.x, baseline_y, 0.0));
                subs.push(label);
            }
        }
        VMobject::vgroup(subs)
    }
}

// ---------------------------------------------------------------------------
// Axes
// ---------------------------------------------------------------------------

/// Sistem koordinat 2D — padanan `Axes` Manim: dua [`NumberLine`]
/// (x kanan, y atas) menyilang di koordinat (0, 0). Garis sumbu diletakkan
/// pada koordinat nol sumbu lain (di-clamp ke rentang bila 0 di luar).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Axes {
    pub x: NumberLine,
    pub y: NumberLine,
}

impl Default for Axes {
    /// Default ala Manim: x_range (-8, 8, 1), y_range (-4, 4, 1),
    /// panjang mengikuti frame (80% FRAME_WIDTH/HEIGHT).
    fn default() -> Self {
        Self {
            x: NumberLine::new(-8.0, 8.0, 1.0).with_length(FRAME_WIDTH * 0.8),
            y: NumberLine::new(-4.0, 4.0, 1.0).with_length(FRAME_HEIGHT * 0.8),
        }
    }
}

impl Axes {
    pub fn new(x_range: (f32, f32, f32), y_range: (f32, f32, f32)) -> Self {
        Self {
            x: NumberLine::new(x_range.0, x_range.1, x_range.2)
                .with_length(FRAME_WIDTH * 0.8),
            y: NumberLine::new(y_range.0, y_range.1, y_range.2)
                .with_length(FRAME_HEIGHT * 0.8),
        }
    }

    /// Atur panjang kedua sumbu (unit scene).
    pub fn with_dimensions(mut self, width: f32, height: f32) -> Self {
        self.x.length = width;
        self.y.length = height;
        self
    }

    /// Aktifkan label angka di kedua sumbu.
    pub fn with_labels(mut self, height: f32) -> Self {
        self.x.label_height = height;
        self.y.label_height = height;
        self
    }

    /// Aktifkan tip panah di kedua sumbu.
    pub fn with_tips(mut self) -> Self {
        self.x.include_tip = true;
        self.y.include_tip = true;
        self
    }

    /// Ukuran scene per unit angka per sumbu.
    pub fn x_unit_size(&self) -> f32 {
        self.x.unit_size()
    }

    pub fn y_unit_size(&self) -> f32 {
        self.y.unit_size()
    }

    /// Padanan `coords_to_point` / `c2p`.
    pub fn coords_to_point(&self, x: f32, y: f32) -> Point3D {
        let x_mid = (self.x.x_min + self.x.x_max) / 2.0;
        let y_mid = (self.y.x_min + self.y.x_max) / 2.0;
        ORIGIN
            + Point3D::new(
                (x - x_mid) * self.x_unit_size(),
                (y - y_mid) * self.y_unit_size(),
                0.0,
            )
    }

    /// Alias pendek `coords_to_point` (padanan `c2p` Manim).
    pub fn c2p(&self, x: f32, y: f32) -> Point3D {
        self.coords_to_point(x, y)
    }

    /// Padanan `point_to_coords` / `p2c`.
    pub fn point_to_coords(&self, p: Point3D) -> (f32, f32) {
        let x_mid = (self.x.x_min + self.x.x_max) / 2.0;
        let y_mid = (self.y.x_min + self.y.x_max) / 2.0;
        (
            p.x / self.x_unit_size() + x_mid,
            p.y / self.y_unit_size() + y_mid,
        )
    }

    /// Alias pendek `point_to_coords` (padanan `p2c` Manim).
    pub fn p2c(&self, p: Point3D) -> (f32, f32) {
        self.point_to_coords(p)
    }

    /// Padanan `plot_line_graph`-style polyline: garis lurus melalui
    /// deretan titik koordinat `(x, y)` (1 kurva per segmen).
    pub fn plot_lines(&self, pts: &[(f32, f32)]) -> VMobject {
        let mut curves = Vec::with_capacity(pts.len().saturating_sub(1));
        for w in pts.windows(2) {
            let a = self.coords_to_point(w[0].0, w[0].1);
            let b = self.coords_to_point(w[1].0, w[1].1);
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

    /// Padanan `Axes.plot(f, x_range)`: kurva halus (Catmull-Rom ->
    /// bezier) melalui sampel `(x, f(x))` dipetakan ke koordinat axes.
    pub fn plot(
        &self,
        f: impl Fn(f32) -> f32,
        x_range: (f32, f32),
        samples: usize,
    ) -> VMobject {
        let n = samples.max(2);
        let mut pts = Vec::with_capacity(n);
        for i in 0..n {
            let t = i as f32 / (n - 1) as f32;
            let x = x_range.0 + (x_range.1 - x_range.0) * t;
            pts.push(self.coords_to_point(x, f(x)));
        }
        let mut v = VMobject::new();
        v.set_from_curves(crate::graphs::catmull_rom_to_bezier(&pts));
        v
    }

    /// Bangun VMobject: VGroup `[sumbu_x, sumbu_y]`; tiap sumbu adalah
    /// [`NumberLine::build`] yang ditempatkan pada koordinat nol sumbu
    /// satunya (sumbu y dirotasi 90° CCW menjadi vertikal). Label sumbu y
    /// dibangun ulang tegak di sisi kiri (teks tidak ikut dirotasi).
    pub fn build(&self) -> VMobject {
        // sumbu x pada koordinat y = 0 (clamp ke rentang y)
        let y_mid = (self.y.x_min + self.y.x_max) / 2.0;
        let y_zero = 0.0f32.clamp(self.y.x_min, self.y.x_max);
        let mut x_axis = self.x.build();
        x_axis.shift(Point3D::new(0.0, (y_zero - y_mid) * self.y_unit_size(), 0.0));

        // sumbu y pada koordinat x = 0 (clamp ke rentang x):
        // build horizontal tanpa label -> rotasi 90° CCW -> vertikal
        // (RIGHT -> UP) -> label tegak di sisi kiri sumbu
        let x_mid = (self.x.x_min + self.x.x_max) / 2.0;
        let x_zero = 0.0f32.clamp(self.x.x_min, self.x.x_max);
        let y_src = NumberLine {
            label_height: 0.0,
            ..self.y
        };
        let mut y_axis = y_src.build();
        y_axis.rotate_about(FRAC_PI_2, ORIGIN);
        if self.y.label_height > 0.0 {
            let decimals = decimals_for_step(self.y.step as f64);
            let x_edge = -(self.y.tick_length / 2.0 + self.y.label_buff);
            for v in self.y.tick_values() {
                let mut label = digit_text(&format_label(v, decimals), self.y.label_height);
                let width = label.width();
                let tick_y = (v - y_mid) * self.y.unit_size();
                // sisi kanan label menempel di kiri tick; center vertikal di tick
                label.shift(Point3D::new(
                    x_edge - width,
                    tick_y - self.y.label_height / 2.0,
                    0.0,
                ));
                y_axis.add(label);
            }
        }
        y_axis.shift(Point3D::new((x_zero - x_mid) * self.x_unit_size(), 0.0, 0.0));

        VMobject::vgroup(vec![x_axis, y_axis])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    // --- BuiltinStrokeFont -------------------------------------------------

    #[test]
    fn font_digit_segment_counts() {
        let f = BuiltinStrokeFont::new();
        assert_eq!(f.curves('8').len(), 7);
        assert_eq!(f.curves('0').len(), 6);
        assert_eq!(f.curves('1').len(), 2);
        assert_eq!(f.curves('7').len(), 3);
        assert_eq!(f.curves('4').len(), 4);
        assert_eq!(f.curves('-').len(), 1);
        assert_eq!(f.curves('.').len(), 1);
        assert_eq!(f.curves('x').len(), 0);
    }

    #[test]
    fn font_digit_layout_within_cell() {
        let f = BuiltinStrokeFont::new();
        for ch in "0123456789".chars() {
            for c in f.curves(ch) {
                for p in [c.p0, c.p1, c.p2, c.p3] {
                    assert!(p.x >= -1e-5 && p.x <= f.width + 1e-5, "x={} ch={}", p.x, ch);
                    assert!(p.y >= -1e-5 && p.y <= f.height + 1e-5, "y={} ch={}", p.y, ch);
                }
            }
        }
        // titik desimal di bawah baseline
        let dot = f.curves('.')[0];
        assert!(dot.p0.y < 0.0);
    }

    #[test]
    fn digit_text_layout_and_scale() {
        let t = digit_text("12", 0.4);
        // '1' = 2 segmen, '2' = 5 segmen (abged) — kurva di submobject
        assert_eq!(t.family_curve_count(), 2 + 5);
        assert_eq!(t.submobjects.len(), 2, "satu submobject per karakter");
        let (min, max) = t.bounding_box().unwrap();
        assert!(approx(max.y, 0.4), "tinggi = label_height, max.y={}", max.y);
        // baseline di y=0 (kecuali '.' yang menjorok ke bawah)
        assert!(approx(min.y, 0.0) || min.y < 0.0);
        // centering diuji dengan glyph penuh-lebar ("88"); "1" hanya
        // stroke di sisi kanan sel, jadi tintanya memang tak simetris
        let t8 = digit_text("88", 0.4);
        let (min8, max8) = t8.bounding_box().unwrap();
        assert!(approx((min8.x + max8.x) / 2.0, 0.0), "dipusatkan di x=0");
    }

    #[test]
    fn format_label_and_decimals() {
        assert_eq!(format_label(2.5, 1), "2.5");
        assert_eq!(format_label(3.0, 0), "3");
        assert_eq!(format_label(-0.0, 1), "0.0");
        assert_eq!(format_label(-2.5, 1), "-2.5");
        assert_eq!(decimals_for_step(1.0), 0);
        assert_eq!(decimals_for_step(0.5), 1);
        assert_eq!(decimals_for_step(0.25), 2);
        assert_eq!(decimals_for_step(0.3), 1);
        assert_eq!(decimals_for_step(0.05), 2);
    }

    // --- NumberLine ----------------------------------------------------------

    #[test]
    fn number_point_mapping_roundtrip() {
        let nl = NumberLine::new(0.0, 8.0, 1.0).with_length(10.0);
        assert!(approx(nl.number_to_point(0.0).x, -5.0));
        assert!(approx(nl.number_to_point(8.0).x, 5.0));
        assert!(approx(nl.number_to_point(4.0).x, 0.0));
        let p = nl.number_to_point(3.7);
        assert!(approx(nl.point_to_number(p), 3.7));
        assert!(approx(p.y, 0.0));
    }

    #[test]
    fn number_line_build_structure() {
        let nl = NumberLine::new(0.0, 8.0, 1.0).with_length(10.0);
        let v = nl.build();
        // 1 garis + 9 tick
        assert_eq!(v.submobjects.len(), 10, "garis + 9 tick");
        // tick di angka 0: x = -5, menembus garis +/- tick_length/2
        let tick0 = &v.submobjects[1];
        assert!(approx(tick0.points()[0].x, -5.0));
        assert!(approx(tick0.points()[0].y, -0.06) && approx(tick0.points()[3].y, 0.06));
    }

    #[test]
    fn number_line_tip_shortens_axis() {
        let nl = NumberLine::new(0.0, 8.0, 1.0)
            .with_length(10.0)
            .with_tip(0.25);
        let v = nl.build();
        assert_eq!(v.submobjects.len(), 11, "garis + tip + 9 tick");
        let axis = &v.submobjects[0];
        assert!(approx(axis.points()[3].x, 5.0 - 0.25), "garis menyusut");
        // tip tepat setelah garis (subs: [line, tip, tick...])
        let tip = &v.submobjects[1];
        // apex tip tepat di ujung sumbu
        assert!(approx(tip.points()[0].x, 5.0));
        assert!(tip.fill_opacity > 0.9, "tip terisi");
    }

    #[test]
    fn number_line_labels_below_ticks() {
        let nl = NumberLine::new(0.0, 8.0, 1.0)
            .with_length(10.0)
            .with_labels(0.4);
        let v = nl.build();
        assert_eq!(v.submobjects.len(), 19, "garis + 9x(tick + label)");
        assert!(v.family_curve_count() > 20, "label punya kurva stroke");
        // label "0" (subs interleave: [line, tick0, label0, tick1, ...])
        let label0 = &v.submobjects[2];
        let (min, max) = label0.bounding_box().unwrap();
        assert!(approx((min.x + max.x) / 2.0, -5.0));
        let baseline = -(0.12 / 2.0 + 0.25);
        assert!(approx(max.y, baseline + 0.4), "top={}", max.y);
        assert!(approx(min.y, baseline), "baseline={}", min.y);
        // digit "0" = 6 segmen (hitung family: kurva ada di submobject)
        assert_eq!(label0.family_curve_count(), 6);
    }

    #[test]
    fn decimal_step_labels_have_decimal_point() {
        let nl = NumberLine::new(0.0, 2.0, 0.5)
            .with_length(10.0)
            .with_labels(0.3);
        let v = nl.build();
        // subs: [line, tick0, label0, tick1, label1, ...]; label tick
        // ke-1 = "0.5" di index 4 (satu submobject per karakter)
        let l05 = &v.submobjects[4];
        assert_eq!(l05.submobjects.len(), 3, "0 . 5");
        assert_eq!(l05.submobjects[1].num_curves(), 1, "titik desimal");
    }

    #[test]
    fn tick_values_inclusive_and_step() {
        let nl = NumberLine::new(0.0, 8.0, 1.0);
        assert_eq!(nl.tick_values(), vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
        let neg = NumberLine::new(-4.0, 4.0, 2.0);
        assert_eq!(neg.tick_values(), vec![-4.0, -2.0, 0.0, 2.0, 4.0]);
        let bad = NumberLine::new(0.0, 8.0, 0.0);
        assert!(bad.tick_values().is_empty());
    }

    // --- helper tick (get_tick_marks / get_tick_labels) ----------------------

    #[test]
    fn get_tick_marks_only_tick_lines() {
        let nl = NumberLine::new(0.0, 8.0, 1.0).with_length(10.0);
        let marks = nl.get_tick_marks();
        assert_eq!(marks.submobjects.len(), nl.tick_values().len(), "satu garis per tick");
        // tick di angka 0 -> x = -5, menembus garis +- tick_length/2
        let t0 = &marks.submobjects[0];
        assert!(approx(t0.points()[0].x, -5.0));
        assert!(approx(t0.points()[0].y, -0.06) && approx(t0.points()[3].y, 0.06));
        // tanpa tip / label / garis sumbu
        assert_eq!(marks.family_curve_count(), marks.submobjects.len());
        let (min, max) = marks.bounding_box().unwrap();
        assert!(approx(max.y - min.y, 0.12));
    }

    #[test]
    fn get_tick_labels_match_build_layout() {
        let nl = NumberLine::new(0.0, 8.0, 1.0)
            .with_length(10.0)
            .with_labels(0.4);
        let labels = nl.get_tick_labels();
        assert_eq!(labels.submobjects.len(), nl.tick_values().len());
        // posisi label sama dengan label yang dihasilkan build():
        // bandingkan bbox label pertama ("0") dengan build
        let built = nl.build();
        let built_label = &built.submobjects[2]; // [line, tick0, label0, ...]
        let (lmin, lmax) = labels.submobjects[0].bounding_box().unwrap();
        let (bmin, bmax) = built_label.bounding_box().unwrap();
        assert!(approx(lmin.x, bmin.x) && approx(lmax.y, bmax.y));
        assert!(approx((lmin.x + lmax.x) / 2.0, -5.0), "label di bawah tick 0");
        // tanpa label -> kosong
        let bare = NumberLine::new(0.0, 8.0, 1.0);
        assert_eq!(bare.get_tick_labels().num_curves(), 0);
        assert!(bare.get_tick_labels().submobjects.is_empty());
    }

    #[test]
    fn get_tick_labels_decimal_step() {
        let nl = NumberLine::new(0.0, 2.0, 0.5)
            .with_length(10.0)
            .with_labels(0.3);
        let labels = nl.get_tick_labels();
        // label tick kedua = "0.5" (3 karakter termasuk titik desimal)
        let l05 = &labels.submobjects[1];
        assert_eq!(l05.submobjects.len(), 3, "0 . 5");
        assert_eq!(l05.submobjects[1].num_curves(), 1, "titik desimal");
    }

    // --- Axes ----------------------------------------------------------------

    fn test_axes() -> Axes {
        Axes::new((-4.0, 4.0, 1.0), (-2.0, 2.0, 1.0)).with_dimensions(8.0, 4.0)
    }

    #[test]
    fn axes_coords_roundtrip() {
        let ax = test_axes();
        assert!(approx(ax.coords_to_point(0.0, 0.0).x, 0.0));
        assert!(approx(ax.coords_to_point(0.0, 0.0).y, 0.0));
        // unit: 8 unit -> 8 scene => 1 unit scene per angka
        assert!(approx(ax.coords_to_point(3.0, 0.0).x, 3.0));
        assert!(approx(ax.coords_to_point(0.0, 1.5).y, 1.5));
        let p = ax.coords_to_point(2.3, -1.7);
        let (cx, cy) = ax.point_to_coords(p);
        assert!(approx(cx, 2.3) && approx(cy, -1.7));
        // alias
        let q = ax.c2p(1.0, 1.0);
        let (a, b) = ax.p2c(q);
        assert!(approx(a, 1.0) && approx(b, 1.0));
    }

    #[test]
    fn axes_lines_cross_at_zero() {
        let ax = test_axes();
        let v = ax.build();
        assert_eq!(v.submobjects.len(), 2, "sumbu x + sumbu y");
        let x_axis = &v.submobjects[0];
        let y_axis = &v.submobjects[1];
        // sumbu x horizontal di y=0, sumbu y vertikal di x=0
        let (xmin, xmax) = x_axis.bounding_box().unwrap();
        assert!(approx((xmin.y + xmax.y) / 2.0, 0.0));
        assert!(xmax.x - xmin.x > xmax.y - xmin.y, "sumbu x horizontal");
        let (ymin, ymax) = y_axis.bounding_box().unwrap();
        assert!(approx((ymin.x + ymax.x) / 2.0, 0.0));
        assert!(ymax.y - ymin.y > ymax.x - ymin.x, "sumbu y vertikal");
        assert!(approx(ymax.y - ymin.y, 4.0), "panjang sumbu y");
    }

    #[test]
    fn axes_zero_outside_range_clamps_axis_line() {
        // rentang y [1, 5]: sumbu x dipasang di y=1 (tepi terdekat)
        let ax = Axes::new((-4.0, 4.0, 1.0), (1.0, 5.0, 1.0)).with_dimensions(8.0, 4.0);
        let v = ax.build();
        let x_axis = &v.submobjects[0];
        let (min, max) = x_axis.bounding_box().unwrap();
        // y range [1,5], mid 3, unit 1: y=1 -> scene y = -2
        assert!(approx((min.y + max.y) / 2.0, (1.0 - 3.0) * ax.y_unit_size()));
        let _ = max;
    }

    #[test]
    fn axes_plot_lines_polyline() {
        let ax = test_axes();
        let pl = ax.plot_lines(&[
            (0.0, 0.0),
            (1.0, 2.0),
            (2.0, 0.0),
            (3.0, -2.0),
        ]);
        assert_eq!(pl.num_curves(), 3);
        assert!(approx(pl.points()[0].x, ax.coords_to_point(0.0, 0.0).x));
        // anchor akhir = titik koordinat terakhir
        let last = *pl.points().last().unwrap();
        let target = ax.coords_to_point(3.0, -2.0);
        assert!(approx(last.x, target.x) && approx(last.y, target.y));
        // kosong -> VMobject tanpa kurva
        assert_eq!(ax.plot_lines(&[]).num_curves(), 0);
    }

    #[test]
    fn axes_plot_smooth_curve_through_samples() {
        let ax = test_axes();
        let f = |x: f32| x * x;
        let curve = ax.plot(f, (-2.0, 2.0), 5);
        assert_eq!(curve.num_curves(), 4, "samples-1 kurva");
        // anchor pertama = c2p(-2, 4)
        let p0 = curve.points()[0];
        let t0 = ax.coords_to_point(-2.0, 4.0);
        assert!(approx(p0.x, t0.x) && approx(p0.y, t0.y));
        // Catmull-Rom melewati semua sampel: anchor ke-2 = c2p(-1, 1)
        let a1 = curve.points()[4];
        let t1 = ax.coords_to_point(-1.0, 1.0);
        assert!(approx(a1.x, t1.x) && approx(a1.y, t1.y));
    }

    #[test]
    fn axes_with_tips_and_labels() {
        let ax = Axes::new((0.0, 4.0, 1.0), (0.0, 4.0, 1.0))
            .with_dimensions(8.0, 8.0)
            .with_tips()
            .with_labels(0.3);
        let v = ax.build();
        let x_axis = &v.submobjects[0];
        // garis + tip + 5 tick + 5 label
        assert_eq!(x_axis.submobjects.len(), 12, "garis + tip + 5 tick + 5 label");
        // sumbu y (rotasi): label di sisi kiri sumbu
        let y_axis = &v.submobjects[1];
        let (min, _) = y_axis.bounding_box().unwrap();
        assert!(min.x < 0.0, "label y menjorok ke kiri");
    }
}
