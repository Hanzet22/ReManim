//! ReManim native Node.js bindings (napi-rs).
//!
//! Ekspos subset portable API Rust: geometri bezier, rate functions,
//! kamera 3D, struktur parser math (LaTeX/MathML/matriks), konstanta 3D
//! mobject, dan (v1.0.3) evaluator bahasa matematika + introspeksi
//! bytecode K dari `remanim-lang`. Scene penuh + raster render + video +
//! GPU (OpenGL/Vulkan, feature-gated) + PhotoExporter tetap lewat Rust
//! workspace/CLI — tidak diekspos native agar binary tetap portable
//! (subset portable, lihat README).

use napi::bindgen_prelude::Result;
use napi::{Error, Status};
use napi_derive::napi;
use remanim_core::{point::Point3D, shapes::circle, three::Camera3D, Vec3};

#[napi]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[napi]
pub fn line_length(x1: f64, y1: f64, z1: f64, x2: f64, y2: f64, z2: f64) -> f64 {
    Vec3::new(x1 as f32, y1 as f32, z1 as f32).distance(Vec3::new(x2 as f32, y2 as f32, z2 as f32))
        as f64
}

#[napi]
pub fn circle_curve_count(radius: f64) -> u32 {
    circle(Point3D::ZERO, radius as f32).num_curves() as u32
}

fn bezier_point(p: [[f64; 3]; 4], t: f64) -> Vec<f64> {
    let u = 1.0 - t;
    let a = u * u * u;
    let b = 3.0 * u * u * t;
    let c = 3.0 * u * t * t;
    let d = t * t * t;
    (0..3)
        .map(|i| a * p[0][i] + b * p[1][i] + c * p[2][i] + d * p[3][i])
        .collect()
}
#[napi]
#[allow(clippy::too_many_arguments)] // API JS: 12 koordinat flat
pub fn cubic_bezier_point(
    p0x: f64,
    p0y: f64,
    p0z: f64,
    p1x: f64,
    p1y: f64,
    p1z: f64,
    p2x: f64,
    p2y: f64,
    p2z: f64,
    p3x: f64,
    p3y: f64,
    p3z: f64,
    t: f64,
) -> Vec<f64> {
    bezier_point(
        [
            [p0x, p0y, p0z],
            [p1x, p1y, p1z],
            [p2x, p2y, p2z],
            [p3x, p3y, p3z],
        ],
        t,
    )
}
#[napi]
#[allow(clippy::too_many_arguments)] // API JS: 12 koordinat flat
pub fn cubic_bezier_tangent(
    p0x: f64,
    p0y: f64,
    p0z: f64,
    p1x: f64,
    p1y: f64,
    p1z: f64,
    p2x: f64,
    p2y: f64,
    p2z: f64,
    p3x: f64,
    p3y: f64,
    p3z: f64,
    t: f64,
) -> Vec<f64> {
    let p = [
        [p0x, p0y, p0z],
        [p1x, p1y, p1z],
        [p2x, p2y, p2z],
        [p3x, p3y, p3z],
    ];
    let u = 1.0 - t;
    (0..3)
        .map(|i| {
            3.0 * u * u * (p[1][i] - p[0][i])
                + 6.0 * u * t * (p[2][i] - p[1][i])
                + 3.0 * t * t * (p[3][i] - p[2][i])
        })
        .collect()
}
fn unit(t: f64) -> f64 {
    t.clamp(0.0, 1.0)
}
#[napi]
pub fn linear(t: f64) -> f64 {
    unit(t)
}
#[napi]
pub fn smooth(t: f64) -> f64 {
    let x = unit(t);
    x * x * (3.0 - 2.0 * x)
}
#[napi]
pub fn ease_in_out(t: f64) -> f64 {
    let x = unit(t);
    if x < 0.5 {
        2.0 * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(2) / 2.0
    }
}
#[napi]
pub fn ease_out_cubic(t: f64) -> f64 {
    let x = unit(t);
    1.0 - (1.0 - x).powi(3)
}
#[napi]
pub fn there_and_back(t: f64) -> f64 {
    let x = unit(t);
    smooth(2.0 * x.min(1.0 - x))
}
#[napi]
pub fn rush_into(t: f64) -> f64 {
    let x = unit(t);
    x * x
}
#[napi]
pub fn rush_from(t: f64) -> f64 {
    let x = unit(t);
    1.0 - (1.0 - x).powi(2)
}
#[napi]
pub fn wiggle(t: f64, wiggles: f64) -> f64 {
    let x = unit(t);
    there_and_back(x) * (wiggles * std::f64::consts::PI * x).sin()
}

// ---------------------------------------------------------------------------
// v1.0.2 — 3D camera, timeline & morph helpers, math structure counters
// ---------------------------------------------------------------------------

fn napi_err(msg: impl Into<String>) -> Error {
    Error::new(Status::GenericFailure, msg.into())
}

fn smooth_f64(t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Padanan `there_and_back_with_pause` Manim: naik ke 1, pause di
/// puncak selama `pause_ratio` durasi, lalu turun.
#[napi]
pub fn there_and_back_with_pause(t: f64, pause_ratio: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let pr = pause_ratio.clamp(0.0, 0.9);
    let a = 2.0 / (1.0 - pr);
    if t < 0.5 - pr / 2.0 {
        smooth_f64(a * t)
    } else if t < 0.5 + pr / 2.0 {
        1.0
    } else {
        smooth_f64(a - a * t)
    }
}

/// Waktu mulai (detik) tiap sub-animasi `LaggedStart`: entry i mulai di
/// `i * lag_ratio * sub_duration`. Total = `sub * (1 + (n-1) * lag)`.
#[napi]
pub fn lagged_start_times(count: i32, lag_ratio: f64, run_time: f64) -> Result<Vec<f64>> {
    if count < 0 {
        return Err(napi_err("count tidak boleh negatif"));
    }
    let n = count as usize;
    let lag = lag_ratio.clamp(0.0, 1.0);
    if n == 0 {
        return Ok(vec![]);
    }
    if n == 1 {
        return Ok(vec![0.0]);
    }
    let sub = run_time.max(0.0) / (1.0 + (n as f64 - 1.0) * lag);
    Ok((0..n).map(|i| i as f64 * lag * sub).collect())
}

/// Proyeksikan satu titik 3D lewat kamera orbit (padanan
/// `Camera3D.project`). Mengembalikan `[sx, sy, depth]` — sx/sy unit
/// scene siap render, depth = jarak ke dalam layar.
#[napi]
#[allow(clippy::too_many_arguments)] // API JS: 12 koordinat flat
pub fn camera_project(
    theta: f64,
    phi: f64,
    distance: f64,
    focal_distance: f64,
    zoom: f64,
    perspective: bool,
    x: f64,
    y: f64,
    z: f64,
) -> Vec<f64> {
    let cam = Camera3D {
        theta: theta as f32,
        phi: phi as f32,
        distance: distance.max(1e-3) as f32,
        focal_distance: focal_distance.max(1e-3) as f32,
        zoom: zoom.max(1e-3) as f32,
        focal_point: Point3D::ZERO,
        perspective,
    };
    let q = cam.project(Point3D::new(x as f32, y as f32, z as f32));
    vec![q.x as f64, q.y as f64, q.z as f64]
}

/// Kedalaman rata-rata untuk depth sorting painter's algorithm —
/// urutkan mobjects dari depth TERBESAR (paling jauh) ke terkecil.
#[napi]
pub fn camera_depth(theta: f64, phi: f64, distance: f64, x: f64, y: f64, z: f64) -> f64 {
    let cam = Camera3D {
        theta: theta as f32,
        phi: phi as f32,
        distance: distance.max(1e-3) as f32,
        ..Camera3D::default()
    };
    cam.depth_of_point(Point3D::new(x as f32, y as f32, z as f32)) as f64
}

/// Jumlah quad permukaan parametrik (Surface): res_u * res_v.
#[napi]
pub fn surface_quad_count(res_u: i32, res_v: i32) -> u32 {
    ((res_u.max(1) as u64) * (res_v.max(1) as u64)) as u32
}

/// Jumlah quad bola: res_theta * res_phi.
#[napi]
pub fn sphere_quad_count(res_theta: i32, res_phi: i32) -> u32 {
    ((res_theta.max(2) as u64) * (res_phi.max(3) as u64)) as u32
}

/// Jumlah quad torus: res_u * res_v.
#[napi]
pub fn torus_quad_count(res_u: i32, res_v: i32) -> u32 {
    ((res_u.max(3) as u64) * (res_v.max(3) as u64)) as u32
}

/// Jumlah muka kubus: selalu 6.
#[napi]
pub fn cube_face_count() -> u32 {
    6
}

/// Jumlah kurva setelah align (morph helper): max(a, b).
#[napi]
pub fn align_curve_count(curves_a: i32, curves_b: i32) -> u32 {
    (curves_a.max(curves_b).max(1)) as u32
}

fn glyph_count_of(node: &remanim_math::MathNode) -> u32 {
    use remanim_math::MathNode;
    match node {
        MathNode::Row(items) => items.iter().map(glyph_count_of).sum(),
        MathNode::Symbol { .. } => 1,
        MathNode::Frac { num, den } => glyph_count_of(num) + glyph_count_of(den) + 1, // +1 bar
        MathNode::Sqrt { body } => glyph_count_of(body) + 1,                          // +1 radical
        MathNode::Root { body, index } => glyph_count_of(body) + glyph_count_of(index) + 1,
        MathNode::Over { base, .. } => glyph_count_of(base) + 1,
        MathNode::Sub { base, sub } => glyph_count_of(base) + glyph_count_of(sub),
        MathNode::Sup { base, sup } => glyph_count_of(base) + glyph_count_of(sup),
        MathNode::SubSup { base, sub, sup } => {
            glyph_count_of(base) + glyph_count_of(sub) + glyph_count_of(sup)
        }
        MathNode::Binom { top, bottom } => {
            glyph_count_of(top) + glyph_count_of(bottom) + 2 // 2 paren
        }
        MathNode::Matrix { rows, delim } => {
            let cells: u32 = rows
                .iter()
                .map(|r| r.iter().map(glyph_count_of).sum::<u32>())
                .sum();
            let parens = match delim {
                remanim_math::MatrixDelim::None => 0,
                remanim_math::MatrixDelim::Cases => 1,
                _ => 2,
            };
            cells + parens
        }
        MathNode::Style { body, .. } => glyph_count_of(body),
        MathNode::Limits { base, sub, sup } => {
            glyph_count_of(base)
                + sub.as_ref().map(|n| glyph_count_of(n)).unwrap_or(0)
                + sup.as_ref().map(|n| glyph_count_of(n)).unwrap_or(0)
        }
        MathNode::Stack { rows } => rows.iter().map(glyph_count_of).sum(),
        MathNode::Table { rows, delim, .. } => {
            let cells: u32 = rows
                .iter()
                .map(|r| r.iter().map(glyph_count_of).sum::<u32>())
                .sum();
            let parens = match delim {
                remanim_math::MatrixDelim::None => 0,
                remanim_math::MatrixDelim::Cases => 1,
                _ => 2,
            };
            cells + parens
        }
        MathNode::Phantom { body, .. } => glyph_count_of(body),
        MathNode::Font { body, .. } => glyph_count_of(body),
        MathNode::Not { body } => glyph_count_of(body) + 1, // +1 slash
        MathNode::OverUnder { base, .. } => glyph_count_of(base) + 1, // +1 rule
        MathNode::Brace { body, label, .. } => {
            glyph_count_of(body) + 1
                + label.as_ref().map(|n| glyph_count_of(n)).unwrap_or(0)
        }
        MathNode::Enclose { body, .. } => glyph_count_of(body) + 1, // +1 box
        MathNode::Space(_) => 0,
    }
}

/// Hitung glyph/elemen layout formula LaTeX (pakai subset parser bawaan,
/// deterministik tanpa font sistem). Error bila parse gagal.
#[napi]
pub fn latex_glyph_count(tex: String) -> Result<u32> {
    let node = remanim_math::latex::parse(&tex).map_err(|e| napi_err(format!("LaTeX: {e}")))?;
    Ok(glyph_count_of(&node))
}

/// Hitung glyph/elemen markup MathML.
#[napi]
pub fn mathml_glyph_count(mathml: String) -> Result<u32> {
    let node =
        remanim_math::mathml::parse(&mathml).map_err(|e| napi_err(format!("MathML: {e}")))?;
    Ok(glyph_count_of(&node))
}

/// Info struktur matriks LaTeX pertama: `[rows, cols, delim]`.
/// delim: 0 = none, 1 = paren, 2 = bracket, 3 = brace, 4 = cases, 5 = bar.
/// `null` bila tidak ada environment matriks.
#[napi]
pub fn latex_matrix_info(tex: String) -> Result<Option<Vec<i32>>> {
    let node = remanim_math::latex::parse(&tex).map_err(|e| napi_err(format!("LaTeX: {e}")))?;
    fn find_matrix(node: &remanim_math::MathNode) -> Option<&remanim_math::MathNode> {
        use remanim_math::MathNode;
        match node {
            MathNode::Matrix { .. } => Some(node),
            MathNode::Row(items) => items.iter().find_map(find_matrix),
            _ => None,
        }
    }
    let m = find_matrix(&node);
    Ok(m.map(|node| {
        if let remanim_math::MathNode::Matrix { rows, delim } = node {
            let d = match delim {
                remanim_math::MatrixDelim::None => 0,
                remanim_math::MatrixDelim::Paren => 1,
                remanim_math::MatrixDelim::Bracket => 2,
                remanim_math::MatrixDelim::Brace => 3,
                remanim_math::MatrixDelim::Cases => 4,
                remanim_math::MatrixDelim::Bar => 5,
            };
            vec![
                rows.len() as i32,
                rows.iter().map(|r| r.len()).max().unwrap_or(0) as i32,
                d,
            ]
        } else {
            unreachable!()
        }
    }))
}

// ---------------------------------------------------------------------------
// v1.0.3 — evaluator bahasa matematika (remanim-lang) + introspeksi bytecode K
// ---------------------------------------------------------------------------

use remanim_lang::LangEval;

/// Daftar bahasa yang didukung `lang_eval` (nama kanonik).
#[napi]
pub fn lang_languages() -> Vec<String> {
    remanim_lang::LANGUAGES
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

fn eval_with(lang_name: &str, source: &str) -> Result<String> {
    let ev = remanim_lang::evaluator(lang_name).ok_or_else(|| {
        napi_err(format!(
            "unknown language `{lang_name}` (pilih: {})",
            remanim_lang::LANGUAGES.join(" ")
        ))
    })?;
    let value = ev
        .eval(source)
        .map_err(|e| napi_err(format!("{}: {e}", ev.name())))?;
    Ok(value.to_string())
}

fn eval_with_bridge(
    lang_name: &str,
    source: &str,
    f: impl Fn(&dyn LangEval, &str) -> std::result::Result<String, remanim_lang::LangError>,
) -> Result<String> {
    let ev = remanim_lang::evaluator(lang_name).ok_or_else(|| {
        napi_err(format!(
            "unknown language `{lang_name}` (pilih: {})",
            remanim_lang::LANGUAGES.join(" ")
        ))
    })?;
    f(ev.as_ref(), source).map_err(|e| napi_err(format!("{}: {e}", ev.name())))
}

/// Evaluasi sumber lewat evaluator bahasa tertentu; hasil = `Display`
/// `LangValue` (Int/Real/Bool/Str/List/Matrix/Unit/Func).
#[napi]
pub fn lang_eval(language: String, source: String) -> Result<String> {
    eval_with(&language, &source)
}

/// Evaluasi + konversi hasil ke LaTeX (via `bridge::lang_eval_to_latex`) —
/// siap untuk MathTex.
#[napi]
pub fn lang_eval_latex(language: String, source: String) -> Result<String> {
    eval_with_bridge(&language, &source, remanim_lang::bridge::lang_eval_to_latex)
}

/// Evaluasi + ringkasan `nama_lang: hasil` (via `bridge::lang_summary`).
#[napi]
pub fn lang_eval_summary(language: String, source: String) -> Result<String> {
    eval_with_bridge(&language, &source, remanim_lang::bridge::lang_summary)
}

/// Wrapper tipis evaluator Haskell (subset ekspresi/fungsi murni).
#[napi]
pub fn haskell_eval(source: String) -> Result<String> {
    eval_with("haskell", &source)
}

/// Wrapper tipis evaluator J (notasi array tacit ala APL).
#[napi]
pub fn j_eval(source: String) -> Result<String> {
    eval_with("j", &source)
}

/// Wrapper tipis evaluator K (jalur kompiler bytecode + VM).
#[napi]
pub fn k_eval(source: String) -> Result<String> {
    eval_with("k", &source)
}

/// Wrapper tipis evaluator Lean (checker aritmetika Nat).
#[napi]
pub fn lean_eval(source: String) -> Result<String> {
    eval_with("lean", &source)
}

/// Wrapper tipis interpreter Pascal (subset Turbo-Pascal klasik).
#[napi]
pub fn pascal_eval(source: String) -> Result<String> {
    eval_with("pascal", &source)
}

/// Wrapper tipis evaluator Perl (subset skrip matematika).
#[napi]
pub fn perl_eval(source: String) -> Result<String> {
    eval_with("perl", &source)
}

/// Kompilasi sumber K -> listing bytecode readable (`kvm::compile` +
/// `kvm::disassemble`), lengkap dengan konstanta dan nama terintern.
#[napi]
pub fn kvm_disassemble(source: String) -> Result<String> {
    let prog = remanim_lang::kvm::compile(&source)
        .map_err(|e| napi_err(format!("K compile: {e}")))?;
    Ok(remanim_lang::kvm::disassemble(&prog))
}

/// Jumlah instruksi bytecode hasil kompilasi sumber K.
#[napi]
pub fn kvm_op_count(source: String) -> Result<u32> {
    let prog = remanim_lang::kvm::compile(&source)
        .map_err(|e| napi_err(format!("K compile: {e}")))?;
    Ok(prog.ops.len() as u32)
}

// ---------------------------------------------------------------------------
// v1.0.4 — konverter LaTeX <-> MathML + validasi KaTeX (remanim-math)
// ---------------------------------------------------------------------------

/// Konversi kode LaTeX subset -> markup MathML Presentation
/// (`<math><mrow>...</mrow></math>`). Error parse -> Error.
#[napi]
pub fn latex_to_mathml(tex: String) -> Result<String> {
    remanim_math::mathml::latex_to_mathml(&tex).map_err(|e| napi_err(format!("LaTeX: {e}")))
}

/// Konversi markup MathML Presentation -> kode LaTeX subset.
/// Error parse -> Error.
#[napi]
pub fn mathml_to_latex(mathml: String) -> Result<String> {
    remanim_math::mathml::mathml_to_latex(&mathml).map_err(|e| napi_err(format!("MathML: {e}")))
}

/// Validasi sumber gaya-KaTeX (sintaks = subset LaTeX): `Ok` bila valid;
/// error gaya KaTeX (kind/command/posisi + saran Levenshtein) -> Error.
#[napi]
pub fn validate_katex(src: String) -> Result<()> {
    remanim_math::katex::validate_katex(&src)
        .map(|_| ())
        .map_err(|e| napi_err(format!("KaTeX: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_counts_deterministic() {
        assert_eq!(latex_glyph_count("1+2".into()).unwrap(), 3);
        assert_eq!(latex_glyph_count(r"\frac{1}{2}".into()).unwrap(), 3); // 2 glyph + bar
        assert_eq!(
            latex_glyph_count(r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}".into()).unwrap(),
            6, // 4 cell + 2 paren
        );
        assert!(latex_glyph_count("\\bogus".into()).is_err());
        assert_eq!(
            mathml_glyph_count("<math><mi>x</mi><mo>+</mo><mn>1</mn></math>".into()).unwrap(),
            3
        );
    }

    #[test]
    fn matrix_info_shape() {
        let info = latex_matrix_info(r"\begin{bmatrix} a & b \\ c & d \end{bmatrix}".into())
            .unwrap()
            .unwrap();
        assert_eq!(info, vec![2, 2, 2]); // 2x2 bracket
        assert!(latex_matrix_info("x+1".into()).unwrap().is_none());
    }

    #[test]
    fn lagged_times_match_rust() {
        let times = lagged_start_times(2, 0.5, 1.5).unwrap();
        assert_eq!(times, vec![0.0, 0.5]);
    }

    #[test]
    fn lang_evaluations_display_and_bridge() {
        assert!(lang_languages().contains(&"k".to_string()));
        assert_eq!(lang_languages().len(), 6);
        assert_eq!(lang_eval("j".into(), "+/ 1 2 3".into()).unwrap(), "6");
        assert_eq!(k_eval("{x*y}[3;4]".into()).unwrap(), "12");
        assert_eq!(haskell_eval("1 + 2".into()).unwrap(), "3");
        assert_eq!(pascal_eval("begin write(2 + 3); end.".into()).unwrap(), "5");
        assert_eq!(perl_eval("1.5 + 1".into()).unwrap(), "2.5");
        assert_eq!(
            lang_eval_summary("pascal".into(), "begin write(2 + 3); end.".into()).unwrap(),
            "pascal: 5"
        );
        assert_eq!(lang_eval_latex("haskell".into(), "1 + 2".into()).unwrap(), "3");
        assert_eq!(
            lang_eval_latex("j".into(), "1 2 3".into()).unwrap(),
            "\\begin{pmatrix} 1 & 2 & 3 \\end{pmatrix}"
        );
    }

    #[test]
    fn lang_unknown_language_lists_options() {
        let err = lang_eval("cobol".into(), "1".into()).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("unknown language"), "{msg}");
        assert!(msg.contains("haskell"), "{msg}");
        // error evaluasi juga napi Error dengan pesan interpreter
        let err = haskell_eval("1 +".into()).unwrap_err();
        assert!(!format!("{err}").is_empty());
    }

    #[test]
    fn kvm_introspection() {
        let listing = kvm_disassemble("a: 5\nf: {x*a}\nf 3".into()).unwrap();
        assert!(listing.contains("PushConst"), "{listing}");
        assert!(listing.contains("Return"), "{listing}");
        assert!(kvm_op_count("1+2*3".into()).unwrap() > 3);
        // sumber invalid -> napi Error
        assert!(kvm_disassemble("(+".into()).is_err());
        assert!(kvm_op_count("1 2".into()).is_ok());
    }

    #[test]
    fn latex_mathml_converters() {
        let ml = latex_to_mathml("\\frac{1}{2}".into()).unwrap();
        assert!(ml.starts_with("<math>"), "{ml}");
        assert!(ml.contains("<mfrac>"), "{ml}");
        let back = mathml_to_latex(ml).unwrap();
        assert!(back.contains("\\frac"), "{back}");
        // error -> napi Error
        assert!(latex_to_mathml("\\bogus".into()).is_err());
        assert!(mathml_to_latex("<math><mfrac><mn>1</mn></mfrac></math>".into()).is_err());
    }

    #[test]
    fn katex_validation() {
        assert!(validate_katex("x^2 + 1".into()).is_ok());
        // perintah tak dikenal -> error gaya KaTeX
        let err = validate_katex("\\bogus".into()).unwrap_err();
        assert!(format!("{err}").contains("KaTeX"));
        // salah ketik yang mirip perintah dikenal -> ikut saran Levenshtein
        let err = validate_katex("\\alphar".into()).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains("maksudmu"), "harus ada saran Levenshtein: {msg}");
    }
}
