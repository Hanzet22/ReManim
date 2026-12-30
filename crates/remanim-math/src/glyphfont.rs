//! Glyph font: outline & metrik per karakter.
//!
//! Dua penyedia:
//! - [`TtfGlyphFont`] — load file TTF dari sistem (DejaVu Sans, Arial, dll)
//!   via `owned_ttf_parser`, konversi outline TrueType/CFF -> kurva bezier
//!   cubic dalam satuan em (baseline di y=0, y-up).
//! - [`BuiltinStrokeFont`] — font geometris bawaan (digit seven-segment,
//!   operator, π, ∞, ∑) untuk fallback ketika tidak ada font sistem
//!   (mis. build WASM tanpa akses filesystem).
//!
//! [`MathFont`] menggabungkan keduanya: char dicoba di TTF dulu, kalau
//! tidak ada jatuh ke builtin, terakhir tofu-box.

use crate::error::MathError;
use owned_ttf_parser as ttp;
use owned_ttf_parser::{AsFaceRef, OwnedFace};
use remanim_core::bezier::CubicBezier;
use remanim_core::point::Point3D;

/// Satuan layout: 1.0 = satu em. Baseline di y=0, y-up.
pub trait GlyphFont: Send + Sync {
    /// Lebar maju (advance) karakter dalam em.
    fn advance(&self, ch: char) -> f32;
    /// Tinggi di atas baseline (em), positif.
    fn ascent(&self) -> f32;
    /// Kedalaman di bawah baseline (em), positif.
    fn descent(&self) -> f32;
    /// Outline karakter sebagai deretan kurva cubic (em units).
    fn curves(&self, ch: char) -> Vec<CubicBezier>;
    /// Apakah glyph tersedia (untuk fallback).
    fn has_glyph(&self, ch: char) -> bool {
        !self.curves(ch).is_empty()
    }
}

// ---------------------------------------------------------------------------
// TTF
// ---------------------------------------------------------------------------

/// Kumpulkan outline dari ttf-parser, konversi ke kurva cubic.
struct OutlineCollector {
    subpaths: Vec<(Point3D, Vec<OutSeg>)>, // (titik awal, segmen)
    current: Vec<OutSeg>,
    move_pt: Point3D,
    last: Point3D,
}

#[derive(Debug, Clone, Copy)]
enum OutSeg {
    Line(Point3D),
    Quad {
        ctrl: Point3D,
        to: Point3D,
    },
    Cubic {
        c1: Point3D,
        c2: Point3D,
        to: Point3D,
    },
}

impl ttp::OutlineBuilder for OutlineCollector {
    fn move_to(&mut self, x: f32, y: f32) {
        if !self.current.is_empty() {
            self.subpaths
                .push((self.move_pt, std::mem::take(&mut self.current)));
        }
        self.move_pt = Point3D::new(x, y, 0.0);
        self.last = self.move_pt;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = Point3D::new(x, y, 0.0);
        self.current.push(OutSeg::Line(to));
        self.last = to;
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let to = Point3D::new(x, y, 0.0);
        self.current.push(OutSeg::Quad {
            ctrl: Point3D::new(x1, y1, 0.0),
            to,
        });
        self.last = to;
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let to = Point3D::new(x, y, 0.0);
        self.current.push(OutSeg::Cubic {
            c1: Point3D::new(x1, y1, 0.0),
            c2: Point3D::new(x2, y2, 0.0),
            to,
        });
        self.last = to;
    }

    fn close(&mut self) {
        if self.last != self.move_pt {
            self.current.push(OutSeg::Line(self.move_pt));
        }
        if !self.current.is_empty() {
            self.subpaths
                .push((self.move_pt, std::mem::take(&mut self.current)));
        }
        self.last = self.move_pt;
    }
}

/// Font TTF (outline vector asli — letters, digits, simbol Unicode).
pub struct TtfGlyphFont {
    face: OwnedFace,
    upem: f32,
}

impl TtfGlyphFont {
    pub fn from_bytes(data: Vec<u8>) -> Result<Self, MathError> {
        let face = OwnedFace::from_vec(data, 0)
            .map_err(|e| MathError::FontLoad(format!("TTF tidak valid: {e}")))?;
        let upem = face.as_face_ref().units_per_em() as f32;
        if upem <= 0.0 {
            return Err(MathError::FontLoad("units_per_em tidak valid".into()));
        }
        Ok(Self { face, upem })
    }

    pub fn from_file(path: &std::path::Path) -> Result<Self, MathError> {
        let data = std::fs::read(path)
            .map_err(|e| MathError::FontLoad(format!("gagal baca {}: {e}", path.display())))?;
        Self::from_bytes(data)
    }

    fn glyph_id(&self, ch: char) -> Option<ttp::GlyphId> {
        // GlyphId(0) = .notdef — anggap tidak ada supaya fallback jalan
        match self.face.as_face_ref().glyph_index(ch) {
            Some(ttp::GlyphId(0)) | None => None,
            gid => gid,
        }
    }

    /// Konversi subpath segmen menjadi kurva bezier flat (grup 4 titik).
    fn collect_curves(&self, ch: char) -> Vec<CubicBezier> {
        let Some(gid) = self.glyph_id(ch) else {
            return Vec::new();
        };
        let mut col = OutlineCollector {
            subpaths: Vec::new(),
            current: Vec::new(),
            move_pt: Point3D::ZERO,
            last: Point3D::ZERO,
        };
        if self
            .face
            .as_face_ref()
            .outline_glyph(gid, &mut col)
            .is_none()
        {
            return Vec::new();
        }
        if !col.current.is_empty() {
            col.subpaths
                .push((col.move_pt, std::mem::take(&mut col.current)));
        }

        let s = 1.0 / self.upem;
        let mut curves = Vec::new();
        for (start_pt, segs) in &col.subpaths {
            let mut prev = *start_pt * s;
            for seg in segs {
                match *seg {
                    OutSeg::Line(to) => {
                        let to = to * s;
                        curves.push(straight(prev, to));
                        prev = to;
                    }
                    OutSeg::Quad { ctrl, to } => {
                        let to = to * s;
                        let ctrl = ctrl * s;
                        let c1 = prev + (ctrl - prev) * (2.0 / 3.0);
                        let c2 = to + (ctrl - to) * (2.0 / 3.0);
                        curves.push(CubicBezier {
                            p0: prev,
                            p1: c1,
                            p2: c2,
                            p3: to,
                        });
                        prev = to;
                    }
                    OutSeg::Cubic { c1, c2, to } => {
                        let to = to * s;
                        let c1 = c1 * s;
                        let c2 = c2 * s;
                        curves.push(CubicBezier {
                            p0: prev,
                            p1: c1,
                            p2: c2,
                            p3: to,
                        });
                        prev = to;
                    }
                }
            }
        }
        curves
    }
}

fn straight(a: Point3D, b: Point3D) -> CubicBezier {
    CubicBezier {
        p0: a,
        p1: a.lerp(b, 1.0 / 3.0),
        p2: a.lerp(b, 2.0 / 3.0),
        p3: b,
    }
}

impl GlyphFont for TtfGlyphFont {
    fn advance(&self, ch: char) -> f32 {
        match self
            .glyph_id(ch)
            .and_then(|gid| self.face.as_face_ref().glyph_hor_advance(gid))
        {
            Some(adv) => adv as f32 / self.upem,
            None => 0.0,
        }
    }

    fn ascent(&self) -> f32 {
        (self.face.as_face_ref().ascender() as f32 / self.upem).abs()
    }

    fn descent(&self) -> f32 {
        (self.face.as_face_ref().descender() as f32 / self.upem).abs()
    }

    fn has_glyph(&self, ch: char) -> bool {
        self.glyph_id(ch)
            .and_then(|gid| self.face.as_face_ref().glyph_hor_advance(gid))
            .is_some()
    }

    fn curves(&self, ch: char) -> Vec<CubicBezier> {
        self.collect_curves(ch)
    }
}

/// Cari font TTF default di sistem (path umum + env REMANIM_FONT_FILE).
pub fn default_font_path() -> Option<std::path::PathBuf> {
    if let Ok(p) = std::env::var("REMANIM_FONT_FILE") {
        let p = std::path::PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    let candidates = [
        "fonts/DejaVuSans.ttf",
        "fonts/ReManim.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
        "/usr/share/fonts/dejavu/DejaVuSans.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
    ];
    candidates
        .iter()
        .map(std::path::PathBuf::from)
        .find(|p| p.exists())
}

// ---------------------------------------------------------------------------
// Builtin geometric font (fallback)
// ---------------------------------------------------------------------------

/// Font geometris bawaan: digit gaya seven-segment + operator & simbol
/// math yang bisa dikonstruksi. Untuk char lain menghasilkan tofu-box.
#[derive(Debug, Clone, Copy, Default)]
pub struct BuiltinStrokeFont;

fn seg(a: (f32, f32), b: (f32, f32)) -> CubicBezier {
    let (a, b) = (Point3D::new(a.0, a.1, 0.0), Point3D::new(b.0, b.1, 0.0));
    straight(a, b)
}

fn circle_curves(cx: f32, cy: f32, r: f32) -> Vec<CubicBezier> {
    // 4 busur cubic (kappa = 4/3 tan(π/8))
    let k = 4.0 / 3.0 * (std::f32::consts::FRAC_PI_8).tan() * r;
    let mut out = Vec::new();
    let dirs = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
    for i in 0..4 {
        let (x0, y0) = dirs[i];
        let (x1, y1) = dirs[(i + 1) % 4];
        let p0 = Point3D::new(cx + x0 * r, cy + y0 * r, 0.0);
        let p3 = Point3D::new(cx + x1 * r, cy + y1 * r, 0.0);
        let p1 = Point3D::new(cx + x0 * r - y0 * k, cy + y0 * r + x0 * k, 0.0);
        let p2 = Point3D::new(cx + x1 * r + y1 * k, cy + y1 * r - x1 * k, 0.0);
        out.push(CubicBezier { p0, p1, p2, p3 });
    }
    out
}

fn dot_curves(cx: f32, cy: f32, r: f32) -> Vec<CubicBezier> {
    circle_curves(cx, cy, r)
}

/// Seven-segment: [top, tr, br, bottom, bl, tl, mid]
fn digit_segments(d: u32) -> [bool; 7] {
    match d {
        0 => [true, true, true, true, true, true, false],
        1 => [false, true, true, false, false, false, false],
        2 => [true, true, false, true, true, false, true],
        3 => [true, true, true, true, false, false, true],
        4 => [false, true, true, false, false, true, true],
        5 => [true, false, true, true, false, true, true],
        6 => [true, false, true, true, true, true, true],
        7 => [true, true, true, false, false, false, false],
        8 => [true, true, true, true, true, true, true],
        9 => [true, true, true, true, false, true, true],
        _ => [false; 7],
    }
}

fn hline(y: f32, x0: f32, x1: f32) -> CubicBezier {
    seg((x0, y), (x1, y))
}

fn vline(x: f32, y0: f32, y1: f32) -> CubicBezier {
    seg((x, y0), (x, y1))
}

fn builtin_curves(ch: char) -> Vec<CubicBezier> {
    let mut out = Vec::new();
    match ch {
        '0'..='9' => {
            let s = digit_segments(ch as u32 - '0' as u32);
            let (l, r, t, m, b) = (0.08, 0.44, 0.66, 0.33, 0.0);
            if s[0] {
                out.push(hline(t, l + 0.04, r - 0.04));
            }
            if s[1] {
                out.push(vline(r, m + 0.03, t - 0.04));
            }
            if s[2] {
                out.push(vline(r, b + 0.04, m - 0.03));
            }
            if s[3] {
                out.push(hline(b, l + 0.04, r - 0.04));
            }
            if s[4] {
                out.push(vline(l, b + 0.04, m - 0.03));
            }
            if s[5] {
                out.push(vline(l, m + 0.03, t - 0.04));
            }
            if s[6] {
                out.push(hline(m, l + 0.04, r - 0.04));
            }
        }
        '+' => {
            out.push(hline(0.34, 0.10, 0.52));
            out.push(vline(0.31, 0.05, 0.63));
        }
        '-' => out.push(hline(0.36, 0.10, 0.52)),
        '=' => {
            out.push(hline(0.46, 0.08, 0.54));
            out.push(hline(0.18, 0.08, 0.54));
        }
        '<' => {
            out.push(seg((0.52, 0.60), (0.14, 0.34)));
            out.push(seg((0.14, 0.34), (0.52, 0.08)));
        }
        '>' => {
            out.push(seg((0.10, 0.60), (0.48, 0.34)));
            out.push(seg((0.48, 0.34), (0.10, 0.08)));
        }
        '(' => {
            let p0 = Point3D::new(0.40, 0.62, 0.0);
            let p3 = Point3D::new(0.40, 0.02, 0.0);
            out.push(CubicBezier {
                p0,
                p1: Point3D::new(0.18, 0.48, 0.0),
                p2: Point3D::new(0.18, 0.16, 0.0),
                p3,
            });
        }
        ')' => {
            let p0 = Point3D::new(0.14, 0.62, 0.0);
            let p3 = Point3D::new(0.14, 0.02, 0.0);
            out.push(CubicBezier {
                p0,
                p1: Point3D::new(0.36, 0.48, 0.0),
                p2: Point3D::new(0.36, 0.16, 0.0),
                p3,
            });
        }
        '[' => {
            out.push(vline(0.18, 0.0, 0.66));
            out.push(hline(0.66, 0.18, 0.34));
            out.push(hline(0.0, 0.18, 0.34));
        }
        ']' => {
            out.push(vline(0.34, 0.0, 0.66));
            out.push(hline(0.66, 0.18, 0.34));
            out.push(hline(0.0, 0.18, 0.34));
        }
        '/' => out.push(seg((0.10, 0.0), (0.42, 0.66))),
        '|' => out.push(vline(0.24, 0.0, 0.66)),
        '.' => out.extend(dot_curves(0.26, 0.05, 0.05)),
        ',' => out.extend(dot_curves(0.26, 0.02, 0.05)),
        '×' => {
            out.push(seg((0.10, 0.10), (0.52, 0.58)));
            out.push(seg((0.52, 0.10), (0.10, 0.58)));
        }
        '÷' => {
            out.push(hline(0.36, 0.06, 0.56));
            out.extend(dot_curves(0.31, 0.60, 0.05));
            out.extend(dot_curves(0.31, 0.12, 0.05));
        }
        '±' => {
            out.push(hline(0.50, 0.10, 0.52));
            out.push(vline(0.31, 0.28, 0.72));
            out.extend(dot_curves(0.31, 0.10, 0.05));
        }
        '≈' => {
            out.push(hline(0.44, 0.08, 0.54));
            out.push(hline(0.22, 0.08, 0.54));
        }
        '≠' => {
            out.push(hline(0.46, 0.08, 0.54));
            out.push(hline(0.18, 0.08, 0.54));
            out.push(seg((0.08, 0.0), (0.54, 0.66)));
        }
        '≤' => {
            out.push(seg((0.50, 0.52), (0.14, 0.36)));
            out.push(seg((0.14, 0.36), (0.50, 0.20)));
            out.push(hline(0.02, 0.10, 0.52));
        }
        '≥' => {
            out.push(seg((0.12, 0.52), (0.48, 0.36)));
            out.push(seg((0.48, 0.36), (0.12, 0.20)));
            out.push(hline(0.02, 0.10, 0.52));
        }
        'π' => {
            let p0 = Point3D::new(0.04, 0.58, 0.0);
            let p3 = Point3D::new(0.58, 0.58, 0.0);
            out.push(CubicBezier {
                p0,
                p1: Point3D::new(0.22, 0.66, 0.0),
                p2: Point3D::new(0.40, 0.66, 0.0),
                p3,
            });
            out.push(seg((0.14, 0.58), (0.11, 0.0)));
            out.push(seg((0.44, 0.58), (0.50, 0.0)));
        }
        '∞' => {
            out.extend(circle_curves(0.16, 0.34, 0.13));
            out.extend(circle_curves(0.46, 0.34, 0.13));
        }
        '∑' => {
            out.push(seg((0.02, 0.66), (0.48, 0.66)));
            out.push(seg((0.48, 0.66), (0.22, 0.33)));
            out.push(seg((0.22, 0.33), (0.48, 0.0)));
            out.push(seg((0.48, 0.0), (0.02, 0.0)));
        }
        '√' => {
            out.push(seg((0.04, 0.28), (0.16, 0.28)));
            out.push(seg((0.16, 0.28), (0.32, 0.0)));
            out.push(seg((0.32, 0.0), (0.50, 0.66)));
            out.push(seg((0.50, 0.66), (0.58, 0.66)));
        }
        '·' => out.extend(dot_curves(0.31, 0.34, 0.05)),
        '∫' => {
            let p0 = Point3D::new(0.34, 0.66, 0.0);
            let p3 = Point3D::new(0.18, 0.0, 0.0);
            out.push(CubicBezier {
                p0,
                p1: Point3D::new(0.40, 0.40, 0.0),
                p2: Point3D::new(0.12, 0.28, 0.0),
                p3,
            });
        }
        '→' => {
            out.push(hline(0.34, 0.04, 0.52));
            out.push(seg((0.52, 0.34), (0.42, 0.44)));
            out.push(seg((0.52, 0.34), (0.42, 0.24)));
        }
        '←' => {
            out.push(hline(0.34, 0.10, 0.58));
            out.push(seg((0.10, 0.34), (0.20, 0.44)));
            out.push(seg((0.10, 0.34), (0.20, 0.24)));
        }
        // --- accent marks (untuk \hat \tilde \bar \dot \ddot \vec) ---
        '^' => {
            out.push(seg((0.12, 0.10), (0.31, 0.34)));
            out.push(seg((0.31, 0.34), (0.50, 0.10)));
        }
        '~' => {
            let p0 = Point3D::new(0.10, 0.16, 0.0);
            let p3 = Point3D::new(0.52, 0.26, 0.0);
            out.push(CubicBezier {
                p0,
                p1: Point3D::new(0.20, 0.36, 0.0),
                p2: Point3D::new(0.42, 0.06, 0.0),
                p3,
            });
        }
        '_' => out.push(hline(0.06, 0.10, 0.52)),
        '\u{0304}' => out.push(hline(0.34, 0.14, 0.50)), // macron
        '\u{0307}' => out.extend(dot_curves(0.31, 0.60, 0.05)), // dot above
        '\u{0308}' => {
            out.extend(dot_curves(0.22, 0.60, 0.045)); // dieresis
            out.extend(dot_curves(0.42, 0.60, 0.045));
        }
        '\u{20D7}' => {
            out.push(hline(0.62, 0.06, 0.44)); // combining right arrow
            out.push(seg((0.44, 0.62), (0.36, 0.70)));
            out.push(seg((0.44, 0.62), (0.36, 0.54)));
        }
        '…' => {
            for i in 0..3 {
                out.extend(dot_curves(0.12 + i as f32 * 0.18, 0.04, 0.045));
            }
        }
        // --- prime marks (untuk x' \prime) ---
        '′' => out.push(seg((0.18, 0.10), (0.30, 0.62))),
        '″' => {
            out.push(seg((0.10, 0.10), (0.22, 0.62)));
            out.push(seg((0.30, 0.10), (0.42, 0.62)));
        }
        '‴' => {
            out.push(seg((0.06, 0.10), (0.18, 0.62)));
            out.push(seg((0.24, 0.10), (0.36, 0.62)));
            out.push(seg((0.42, 0.10), (0.54, 0.62)));
        }
        // tofu: kotak dengan lubang (EvenOdd)
        _ => {
            let (x0, y0, x1, y1) = (0.06, 0.0, 0.46, 0.66);
            let inner = 0.10;
            out.push(seg((x0, y0), (x1, y0)));
            out.push(seg((x1, y0), (x1, y1)));
            out.push(seg((x1, y1), (x0, y1)));
            out.push(seg((x0, y1), (x0, y0)));
            out.push(seg((x0 + inner, y0 + inner), (x1 - inner, y0 + inner)));
            out.push(seg((x1 - inner, y0 + inner), (x1 - inner, y1 - inner)));
            out.push(seg((x1 - inner, y1 - inner), (x0 + inner, y1 - inner)));
            out.push(seg((x0 + inner, y1 - inner), (x0 + inner, y0 + inner)));
        }
    }
    out
}

impl GlyphFont for BuiltinStrokeFont {
    fn advance(&self, ch: char) -> f32 {
        match ch {
            '0'..='9' => 0.52,
            '+' | '-' | '=' | '×' | '÷' | '±' | '≈' | '≠' | '≤' | '≥' => 0.62,
            '<' | '>' => 0.62,
            '(' | ')' | '[' | ']' | '/' | '|' | '√' => 0.44,
            '.' | ',' | '·' => 0.32,
            'π' => 0.62,
            '∞' => 0.92,
            '∑' => 0.52,
            '∫' => 0.44,
            '→' | '←' => 0.62,
            '…' => 0.62,
            '^' | '~' | '_' | '\u{0304}' | '\u{0308}' | '\u{20D7}' => 0.62,
            '\u{0307}' => 0.30,
            '′' => 0.30,
            '″' => 0.50,
            '‴' => 0.66,
            _ => 0.55,
        }
    }

    fn ascent(&self) -> f32 {
        0.70
    }

    fn descent(&self) -> f32 {
        0.20
    }

    fn has_glyph(&self, ch: char) -> bool {
        matches!(
            ch,
            '0'..='9'
                | '+'
                | '-'
                | '='
                | '<'
                | '>'
                | '('
                | ')'
                | '['
                | ']'
                | '/'
                | '|'
                | '.'
                | ','
                | '×'
                | '÷'
                | '±'
                | '≈'
                | '≠'
                | '≤'
                | '≥'
                | 'π'
                | '∞'
                | '∑'
                | '√'
                | '·'
                | '∫'
                | '→'
                | '←'
                | '…'
                | '^'
                | '~'
                | '_'
                | '\u{0304}'
                | '\u{0307}'
                | '\u{0308}'
                | '\u{20D7}'
                | '′'
                | '″'
                | '‴'
        )
    }

    fn curves(&self, ch: char) -> Vec<CubicBezier> {
        builtin_curves(ch)
    }
}

// ---------------------------------------------------------------------------
// MathFont: TTF -> builtin -> tofu
// ---------------------------------------------------------------------------

/// Font gabungan: coba TTF sistem dulu, kalau char tidak ada jatuh ke
/// [`BuiltinStrokeFont`], terakhir tofu-box.
pub struct MathFont {
    ttf: Option<TtfGlyphFont>,
    pub builtin: BuiltinStrokeFont,
}

impl MathFont {
    /// Load font default dari sistem. Kalau tidak ketemu, pakai builtin.
    pub fn with_default_font() -> Self {
        Self {
            ttf: default_font_path().and_then(|p| TtfGlyphFont::from_file(&p).ok()),
            builtin: BuiltinStrokeFont,
        }
    }

    /// Font builtin saja (deterministik — untuk tests & WASM).
    pub fn builtin_only() -> Self {
        Self {
            ttf: None,
            builtin: BuiltinStrokeFont,
        }
    }

    /// Load font dari path eksplisit.
    pub fn from_file(path: &std::path::Path) -> Result<Self, MathError> {
        Ok(Self {
            ttf: Some(TtfGlyphFont::from_file(path)?),
            builtin: BuiltinStrokeFont,
        })
    }

    /// Apakah font TTF sistem berhasil dimuat.
    pub fn has_ttf(&self) -> bool {
        self.ttf.is_some()
    }
}

impl GlyphFont for MathFont {
    fn advance(&self, ch: char) -> f32 {
        if let Some(f) = &self.ttf {
            if f.has_glyph(ch) {
                return f.advance(ch);
            }
        }
        self.builtin.advance(ch)
    }

    fn ascent(&self) -> f32 {
        if let Some(f) = &self.ttf {
            f.ascent()
        } else {
            self.builtin.ascent()
        }
    }

    fn descent(&self) -> f32 {
        if let Some(f) = &self.ttf {
            f.descent()
        } else {
            self.builtin.descent()
        }
    }

    fn has_glyph(&self, ch: char) -> bool {
        self.ttf
            .as_ref()
            .map(|f| f.has_glyph(ch))
            .unwrap_or_else(|| self.builtin.has_glyph(ch))
    }

    fn curves(&self, ch: char) -> Vec<CubicBezier> {
        if let Some(f) = &self.ttf {
            if f.has_glyph(ch) {
                return f.curves(ch);
            }
        }
        self.builtin.curves(ch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_digit_curves() {
        let f = BuiltinStrokeFont;
        assert!(f.has_glyph('5'));
        let c = f.curves('5');
        assert!(c.len() >= 5, "digit 5 butuh >= 5 segmen");
        assert!(f.advance('5') > 0.0);
    }

    #[test]
    fn builtin_fallback_tofu() {
        let f = BuiltinStrokeFont;
        assert!(!f.has_glyph('Z'));
        let c = f.curves('Z'); // tofu box tetap tergambar
        assert!(!c.is_empty());
    }

    #[test]
    fn builtin_infinity_two_circles() {
        let f = BuiltinStrokeFont;
        let c = f.curves('∞');
        assert_eq!(c.len(), 8, "∞ = 2 lingkaran x 4 busur");
    }

    #[test]
    fn builtin_accent_glyphs() {
        let f = BuiltinStrokeFont;
        for ch in [
            '^', '~', '_', '\u{0304}', '\u{0307}', '\u{0308}', '\u{20D7}',
        ] {
            assert!(f.has_glyph(ch), "accent {ch:?} harus ada");
            assert!(!f.curves(ch).is_empty(), "accent {ch:?} harus tergambar");
        }
    }

    #[test]
    fn mathfont_builtin_only_deterministic() {
        let f = MathFont::builtin_only();
        assert!(!f.has_ttf());
        assert!(f.has_glyph('7'));
        assert!(!f.curves('7').is_empty());
    }

    #[test]
    fn ttf_load_if_available() {
        if let Some(path) = default_font_path() {
            let f = TtfGlyphFont::from_file(&path).expect("load TTF gagal");
            assert!(f.has_glyph('x'));
            assert!(f.advance('x') > 0.0);
            let curves = f.curves('x');
            assert!(!curves.is_empty(), "glyph 'x' harus punya outline");
            // baseline: semua titik dalam range masuk akal
            for c in &curves {
                for p in [c.p0, c.p3] {
                    assert!(p.y > -1.0 && p.y < 2.0);
                }
            }
        } else {
            eprintln!("skip: tidak ada font sistem");
        }
    }
}
