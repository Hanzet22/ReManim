# ReManim — Coverage: ManimCE × ManimGL × ReManim

Dokumen ini adalah **matriks paritas fitur** antara dua versi hulu —
[Manim Community Edition](https://github.com/ManimCommunity/manim) (MIT) dan
[ManimGL / 3Blue1Brown edition](https://github.com/3b1b/manim) (MIT) — dengan
status implementasinya di ReManim. Matriks inilah acuan "apa yang di-cover
untuk diisi ke ReManim": yang berstatus **Ported** diimplementasikan penuh
dengan test, **Partial** berarti subset dengan batasan yang dijelaskan,
**Excluded** sengaja tidak diporting (lihat [Exclusions](#exclusions)).

> Terakhir diperbarui: rilis **1.0.4** (branch `dev/v1.0.4-maturity`).
> Status diperiksa otomatis lewat `cargo test --workspace`; setiap baris
> "Ported" punya minimal satu unit test yang memetanya.

## Ringkasan

| Wilayah | Ported | Partial | Excluded |
|---|---:|---:|---:|
| Koordinat & geometri 2D | 10 | 0 | 0 |
| Sistem 3D | 10 | 1 | 1 |
| Kamera | 6 | 0 | 2 |
| Animation | 14 | 1 | 0 |
| Morphing / Transform | 6 | 0 | 0 |
| Math text (LaTeX/KaTeX/MathML) | 16 | 2 | 0 |
| Font | 5 | 1 | 0 |
| Rendering & output | 9 | 0 | 2 |
| Scene & timeline | 6 | 0 | 0 |
| Distribusi 3 registry (crates.io/NPM/JSR) | 3 | 0 | 0 |
| GPU offscreen (OpenGL/Vulkan, feature-gated) | 3 | 3 | 1 |
| Bahasa matematika (`remanim-lang`) | 4 | 2 | 0 |

Status legenda: **Ported** = ada + test hijau · **Partial** = ada, batasan
terdokumentasi · **Excluded** = tidak diporting (bukan bagian target).

---

## 1. Koordinat & geometri 2D (`remanim-core`)

| Fitur | ManimCE | ManimGL | ReManim | Status | Catatan / test |
|---|---|---|---|---|---|
| Tipe titik 3D (`Point3D`) | `np.ndarray` | `np.ndarray` | `glam::Vec3` | Ported | `point.rs` |
| Konstanta frame `FRAME_WIDTH/HEIGHT` | ✓ | ✓ | ✓ (14.2222×8.0) | Ported | `point.rs` |
| Konstanta arah `UP DOWN LEFT RIGHT UL UR DL DR` | ✓ | ✓ | ✓ | Ported | test `direction_consts_point_right_way` |
| `Mobject` + hierarki submobject | ✓ | ✓ | ✓ | Ported | `mobject.rs` |
| `VMobject` (anchor/handle grup 4) | ✓ | ✓ | ✓ | Ported | format data identik Manim |
| Kurva bezier cubic: point/tangent/partial/split/subdivide | ✓ | ✓ | ✓ | Ported | `bezier.rs` + 5 test |
| `pointwise` / `interpolate` | `interpolate(v1,v2,α)` | ✓ | `bezier::pointwise` | Ported | overshoot tidak di-clamp (padanan) |
| Shapes: Line, Polygon, Square, Rectangle, Circle (8 arc), Arc | ✓ | ✓ | ✓ | Ported | `shapes.rs` + test tangensial |
| Align data antar VMobject (subdivide + anti-pinwheel + align_family) | `align_data` | ✓ | `align::align_data` | Ported | 5 test |
| Rate functions (linear…running_start, wiggle, squish, there_and_back_with_pause) | ✓ | ✓ | ✓ 15 fungsi | Ported | `rate_functions.rs` |
| `rotate_about_center` / `apply_points_family` | `Rotate`/`apply_points_function` | ✓ | ✓ | Ported | dipakai Rotate/ApplyWave |
| `VectorField` / `ArrowVectorField` | ✓ | — | `vectorfield::VectorField` + `vector_field()` | Ported | 1.0.5: grid sampling, length_func clamp, warna per-panah via gradient; zero/non-finite di-skip |

## 2. Sistem 3D (`remanim-core::three`)

| Fitur | ManimCE | ManimGL | ReManim | Status | Catatan |
|---|---|---|---|---|---|
| `ThreeDAxes` | ✓ | ✓ | `three_d_axes` | Ported | 3 Arrow3D tegak lurus |
| `Surface` / `ParametricSurface` | ✓ | ✓ | `surface(f, u/v range, res)` | Ported | grid quad + flat shading |
| `Sphere` | ✓ | ✓ | `sphere(center, r, resθ, resφ)` | Ported | test titik di radius |
| `Torus` | — | ✓ | `torus(R, r, res)` | Ported | port dari GL |
| `Cube` / `Box` | `Cube` | `Cube`/`Box` | `cube` / `box3d` | Ported | 6 muka shaded |
| `Prism` | — | ✓ | `prism(side, depth)` | Ported | 2 cap + 3 sisi |
| `Dot3D` | ✓ | ✓ | `dot3d` (bola kecil) | Ported | |
| `Line3D` / `Arrow3D` | ✓ | ✓ | `line3d` / `arrow3d` | Ported | tip proporsional panjang garis |
| Flat shading (lambert) | shader GPU | shader GPU | `shade()` CPU per-quad | Ported | pendekatan raster non-GPU |
| Depth sorting painter's algorithm | z-buffer | ✓ | `sort_by_depth` | Ported | mean depth seluruh family |
| `Surface` dengan kolom warna (`fill_color` callable) | ✓ | ✓ | — | Partial | satu warna dasar + shading; kolom warna per-u/v menyusul |
| Shader/GPU pipeline (wgpu, interactive drag) | — | ✓ | — | Excluded | lihat Exclusions |

## 3. Kamera

| Fitur | ManimCE | ManimGL | ReManim | Status | Catatan |
|---|---|---|---|---|---|
| `Camera` 2D frame mapping | ✓ | ✓ | implisit `RasterRenderer::map_point` | Ported | |
| `ThreeDCamera` orbit (theta/phi/distance) | ✓ | ✓ | `Camera3D` | Ported | konvensi: phi = elevasi (CE: polar dari +z; mapping `phi_ce = 90° − phi_remanim`) |
| Proyeksi orthographic | ✓ (`perspective=False`) | ✓ | `Camera3D::orthographic()` | Ported | |
| Proyeksi perspektif (focal distance) | ✓ | ✓ | `perspective=true` + `focal_distance` | Ported | clamp denominator anti-div-0 |
| `rotate_camera(theta, phi)` | ✓ | ✓ | `rotate_camera` | Ported | phi di-clamp ±89° |
| `zoom` | ✓ | ✓ | `zoom_by` | Ported | |
| `pan` / geser focal point | ✓ | ✓ | `pan` | Ported | |
| Camera tween / `animate_camera` (3D) | `MoveCamera` (CE) | `ThreeDScene.animate_camera` | `CameraAnimation` + `CameraParams::tween` + `turntable_spin` + `CameraTracker` | Ported | 1.0.5: theta shortest-arc / delta-sweep full-spin, phi clamp ±89°, `core_camera_at(t)` untuk driver render |
| Fixed-in-frame / `add_fixed_in_frame_mobjects` | ✓ | ✓ | — | Excluded | butuh layer UI 2D overlay |
| Interactive camera drag real-time | — | ✓ | — | Excluded | mode interaktif GL |

## 4. Animation (`remanim-scene`)

| Fitur | ManimCE | ManimGL | ReManim | Status | Builder / test |
|---|---|---|---|---|---|
| `Create` / `ShowCreation` | ✓ | `ShowCreation` | `Animation::Create` | Ported | `builders::create` |
| `Write` (per-glyph family) | ✓ | ✓ | `Animation::Write` | Ported | `builders::write` |
| `Unwrite` | ✓ | — | `Animation::Unwrite` | Ported | reverse partial |
| `DrawBorderThenFill` | ✓ | ✓ | `Animation::DrawBorderThenFill` | Ported | urutan border→fill |
| `FadeIn` / `FadeOut` (recurse family) | ✓ | ✓ | ✓ | Ported | |
| `Indicate` (scale + flash warna) | ✓ | ✓ | `Animation::Indicate` | Ported | envelope sin(πp) |
| `Flash` (overlay line burst) | ✓ | ✓ | `Animation::Flash` | Ported | overlay-only |
| `FocusOn` | ✓ | ✓ | `Animation::FocusOn` | Ported | overlay ring |
| `Circumscribe` | ✓ | — | `Animation::Circumscribe` | Ported | overlay frame, draw+fade |
| `Wiggle` / `ApplyWave` | ✓ | ✓ | `Animation::ApplyWave` | Ported | envelope sin, kembali ke bentuk asli |
| `Rotate` | ✓ | ✓ | `Animation::Rotate` | Ported | |
| `ScaleInPlace` / `Shift` | ✓ | ✓ | ✓ | Ported | |
| `MoveToTarget` / `Restore` | ✓ | ✓ | `MoveToTarget` / `Restore` | Ported | gerak tanpa reshape / snapshot |
| `Succession`, `AnimationGroup`, `LaggedStart`, `lag_ratio` | ✓ | ✓ | `Animation::Group` + `compile_timeline` | Ported | jendela waktu absolut |
| Rate function per animasi (`rate_fn`) | ✓ | ✓ | field `rate_fn` | Ported | |
| `ChangingDecimal` / `ChangeDecimalToValue` | ✓ | — | `Animation::ChangingDecimal` + `ContentFn` provider | Ported | 1.0.5: re-center + copy_style_family per frame (semantik `DecimalNumber.set_value`); target exact di p=1 |
| `LaggedStartMap` | ✓ | — | `lagged_start_map(base, family, lag_ratio)` | Ported | 1.0.5: expand ke LaggedStart per-child, nested expansion |
| `Wait` | ✓ | ✓ | `Animation::Wait` | Ported | |

Perbaikan perilaku penting di rilis ini: **animasi yang belum mulai tidak
lagi menyentuh state mobject** (bug lama: `Transform` di p=0 mengganti jumlah
kurva) — diregresikan oleh `not_started_animation_does_not_touch_state`.

## 5. Morphing / Transform (`remanim-scene::morph`)

| Fitur | ManimCE | ManimGL | ReManim | Status | Catatan |
|---|---|---|---|---|---|
| `Transform` | ✓ | ✓ | `Animation::Transform` | Ported | align_data + interpolate |
| `ReplacementTransform` | ✓ | ✓ | `Animation::ReplacementTransform` | Ported | visual identik di pipeline raster |
| `TransformFromCopy` | ✓ | — | `Animation::TransformFromCopy` | Ported | fade-in sambil morph |
| `CrossFade` | ✓ | — | `Animation::CrossFade` | Ported | dua layer opacity |
| `TransformMatchingTex` | ✓ | — | `Animation::TransformMatchingTex` | Ported | pairing berurutan per-glyph |
| `TransformMatchingShapes` | ✓ | — | `Animation::TransformMatchingShapes` | Ported | greedy geometric matching (closedness + kurva + aspek) vs subpath matching asli — pendekatan berbeda, semantik sama |
| `TransformMatchingParts` (framework umum) | ✓ | — | `morph::MorphMatch` + `morph_frame` | Ported | API dasar tersedia |
| Morph 3 detik rectangle→circle | — | demo | `remanim morph` (MP4 4.5s) | Ported | lanjutan branch `test/three-second-rectangle-circle-morph` |

## 6. Math text (`remanim-math`) — LaTeX · KaTeX · MathML

| Fitur | ManimCE | ManimGL | ReManim | Status | Catatan |
|---|---|---|---|---|---|
| `MathTex` / `Tex` / `Text` mobject | ✓ | ✓ | `MathTex` / `tex` / `TextRenderer` | Ported | tanpa engine eksternal |
| Parser LaTeX subset | TeX eksternal | TeX eksternal | parser bawaan | Ported | frac/sqrt/binom/sub/sup/left/right |
| Environment matriks `matrix/pmatrix/bmatrix/Bmatrix/vmatrix/cases/array` | TeX | TeX | `MathNode::Matrix` + layout delim | Ported | 6 jenis delimiter |
| `\sqrt[n]{}` (`Root`) | TeX | TeX | `MathNode::Root` | Ported | index kecil kiri-atas |
| Accent `\hat \bar \dot \ddot \tilde \vec` | TeX | TeX | `MathNode::Over` | Ported | ASCII + combining glyphs |
| `\mathbb{R}` dll | TeX | TeX | map double-struck ℝℕℤℚℂℙ𝔼 | Ported | subset umum |
| Simbol math (337 command) | ribuan (TeX) | ribuan | 337 mapping | Partial | subset paling sering dipakai; +161 command di 1.0.4 (panah/relasi/big-ops/letterlike) |
| Parser MathML Presentation | — | — | tokenizer XML tangan | Ported | mi/mn/mo/mfrac/msqrt/msub/msup/msubsup/mspace |
| MathML `mtable/mtr/mtd` | — | — | → `Matrix` | Ported | |
| MathML `mroot`, `mover`, `munder`, `mphantom`, `maction`, `mathvariant` | — | — | ✓ (munder layout nyata di bawah base) | Ported | 1.0.4: munder ter-center di bawah (skala 0.7) + accent-below; mathvariant bold/sans/mono/double-struck (tabel Unicode) + italic |
| KaTeX error gaya KaTeX (`UnsupportedCommand` + saran + warning) | — | ✓ (JS lib) | `katex::KaTeXError` + saran Levenshtein | Ported | padanan log KaTeX |
| Jalur KaTeX (sintaks = subset LaTeX) | — | ✓ | `MathSource::Katex` | Ported | |
| Layout engine ala TeX (spacing kelas, script scale, bar pecahan) | TeX | TeX | `layout::layout` | Ported | |
| LaTeX eksternal (latex+dvipng subprocess) | `TexTemplate` | — | `external::ExternalLatex` | Ported | fallback presisi penuh; skip otomatis bila TeX tak terpasang |
| `MathTex` per-glyph family untuk Write | ✓ | ✓ | `to_vmobject_family` | Ported | |
| `Table` / `MathTable` mobject | `Table`/`MathTable` (CE) | — | `table::Table` + `MathTable` | Ported | 1.0.5: grid h/v-buff, per-column alignment, garis grid + outer optional, aksesor highlight |
| `\genfrac` / `\xrightarrow` / `\xleftarrow` | TeX/KaTeX | KaTeX | mapping Frac/Stack/Limits | Ported | 1.0.5: rule 0 → stack barless; grammar argumen opsional penuh; `\smash` passthrough (Partial) |
| MathML `mfrac@linethickness`, `mspace` unit, `mtable@columnalign/rowalign` | — | — | Stack barless + `Space` unit + `MathNode::Table` | Ported | 1.0.5: em/ex/px/pt/cm/mm/in + named spaces (clamp ±[−2,10]em); round-trip LaTeX↔MathML sistematis (binom/delim/brace/boxed collapse) |

## 7. Font (custom font — assets sudah ada di MAIN)

| Fitur | ManimCE | ManimGL | ReManim | Status | Catatan |
|---|---|---|---|---|---|
| Load TTF/OTF (`TtfGlyphFont`) | Pango | Pango | `owned_ttf_parser` | Ported | outline → cubic bezier |
| Builtin geometric font fallback (WASM-safe) | — | — | `BuiltinStrokeFont` | Ported | digit/operator/greek/accent/tofu |
| Fallback chain TTF→builtin→tofu | fontconfig | fontconfig | `MathFont` | Ported | |
| Parameter `font=` (nama family / path) | ✓ | ✓ | `FontSpec` + `resolve_font_path` | Ported | pencarian di `/usr/share/fonts`, `$REMANIM_FONT_DIRS`, `~/.fonts` |
| `weight` / `slant` (bold, italic, oblique) | ✓ | ✓ | scoring nama file variant | Ported | pilih `DejaVuSans-Bold.ttf` dll |
| `FontManager` cache + `FontStack` chain | — | — | ✓ | Ported | Arc<dyn GlyphFont> per spec |
| `font_size` / `line_spacing` param | ✓ | ✓ | `MathTex::with_font_size`, `TextRenderer::with_line_spacing` | Ported | |
| Koleksi font opsional (assets/fonts, rilis terpisah) | — | — | workflow `fonts-release.yml` | Partial | tidak di-bundle ke crates/npm/jsr (immutable, besar) |
| Kerning table + variable font + glyph cache | Pango | Pango | — | Excluded | kerja besar, nilai visual marginal untuk fase ini |

## 8. Rendering & output (`remanim-render`)

| Fitur | ManimCE | ManimGL | ReManim | Status | Catatan |
|---|---|---|---|---|---|
| Raster PNG offline | Cairo | OpenGL | tiny-skia | Ported | 1.0.4: supersampling AA (`ssaa` 1..=8, box-filter premultiplied, default byte-identik) |
| Photo: PNG transparan + JPEG (quality/scale) | ✓ | ✓ | `PhotoExporter` + config | Ported | 1.0.4: `jpeg_quality` 1..=100, `scale`, `background_option()`, **APNG** (`apng_bytes`/`save_apng`, validasi frame) |
| Fill + stroke (urutan Manim, subpath break benar) | ✓ | ✓ | ✓ | Ported | |
| Render frame 3D (proyeksi + painter sort) | ✓ | ✓ | `render_pixmap_3d` | Ported | |
| Video MP4 H.264 via ffmpeg subprocess | ✓ | ✓ | `VideoWriter` | Ported | yuv420p + faststart, verifikasi ffprobe |
| `RenderConfig` — quality & container | ✓ (`-q`) | ✓ | `Quality{Low/Medium/High/Ultra}` → CRF + preset, `Container{Mp4/WebM/Gif/PngSeq}`, `gop_size` | Ported | 1.0.4: `Quality::preset()` (veryfast/medium/slow), `-g` GOP, `container_from_path`; two-pass GIF palettegen/paletteuse |
| Pipeline frame→PNG bytes (untuk writer) | ✓ | ✓ | `render_png_bytes(_3d)` | Ported | |
| Demo orbit kamera (video) | — | ✓ | `remanim orbit` | Ported | 60 frame 2.0s |
| GPU real-time (wgpu) / interactive | — | ✓ | headless offscreen saja (OpenGL/Vulkan, lihat §11) | Partial | jendela interaktif tetap Excluded |
| Live preview window | — | ✓ | — | Excluded | |

## 9. Scene & timeline (`remanim-scene`)

| Fitur | ManimCE | ManimGL | ReManim | Status | Catatan |
|---|---|---|---|---|---|
| `Scene.add / remove` | ✓ | ✓ | ✓ | Ported | |
| `Scene.play` queue | ✓ | ✓ | `scene.play` | Ported | |
| Timeline absolut (state terkunci setelah animasi lewat) | ✓ | ✓ | `compile_timeline` + `build_frame` | Ported | fix bug p=0 |
| Frame state + overlays (Flash/FocusOn/Circumscribe) | ✓ | ✓ | `FrameState { mobjects, overlays }` | Ported | |
| `mobjects_at_time` / `total_duration` | ✓ | ✓ | ✓ | Ported | |
| Group expansion (nested Succession/LaggedStart) | ✓ | ✓ | `expand()` rekursif | Ported | |

## 10. Distribusi — 3 registry sinkron

| Package | Registry | v1.0.3 API | Status |
|---|---|---|---|
| `remanim-core/-math/-render/-scene/-lang/-cli` | crates.io (workspace) | penuh (Rust) | Ported |
| `@hg-base-org/remanim` (napi-rs native) | npm | subset portable: bezier, rate fns, `thereAndBackWithPause`, `laggedStartTimes`, `cameraProject/Depth`, konstanta 3D, `latexGlyphCount/mathmlGlyphCount/latexMatrixInfo`, `alignCurveCount`, **evaluator bahasa** (`langEval`, `jEval`, `kEval`, …, `kvmDisassemble`, `kvmOpCount`), **konverter** (`latexToMathml`, `mathmlToLatex`, `validateKatex`) | Ported |
| `@hanzet22/remanim` (pure TS) | JSR | subset portable identik + `spherePoint/torusPoint`, `mathmlMatrixInfo`, **subset bahasa** (`LANGUAGES`, `LangValue`, `escapeLatex`, `langValueToLatex` — formatting; interpreter tetap native), **konverter TS murni** (`latexToMathml`, `mathmlToLatex`, `LATEX_SYMBOLS` 341 command), **palet Manim** (`MANIM_COLORS`, `interpolateColor`, `colorGradient`), `dashedSegments`, `squish`/`runningStart` | Ported |

Skema penomoran: 1.0.0–1.0.4 sudah immutable di npm; sehingga rilis ini
memakai **1.0.5** di ketiga registry secara serentak. Sejak 1.0.5 CI juga
membangun **artifact binary lintas platform** (macOS aarch64/x64, Windows
x64, Linux musl) per tag — publish tetap satu paket linux-gnu (staged).

## 11. GPU offscreen (`remanim-render::gpu`) — v1.0.3

| Fitur | ManimCE | ManimGL | ReManim | Status | Catatan |
|---|---|---|---|---|---|
| Backend OpenGL headless offscreen | — | ✓ (GL real-time) | `GlRenderer` (`glow`, feature `opengl`) | Partial | offscreen FBO saja; 1.0.4: `GlConfig` (MSAA clamp, alpha mode, batching), `glBlendFuncSeparate` (fix alpha), `MeshBatch` single-draw, `render_meshes_slice` |
| Backend Vulkan headless offscreen | — | — | `VkRenderer` (`ash`, feature `vulkan`; SPIR-V via `naga`) | Partial | idem; 1.0.4: device ranking prefer-discrete, validation opt-in (`REMANIM_VK_VALIDATION`), MSAA dua-attachment, `VkBlendMode`, frame API split, SPIR-V cache |
| Probe kemampuan runtime | — | ✓ (driver) | `probe_vulkan()` / `probe_opengl()` / `probe_all()` / `probe_with_error()` | Partial | info driver + limit + pesan error actionable; fallback di level aplikasi |
| Konversi mobject → mesh GPU | — | ✓ | `mesh_from_vmobject(_target/_camera)` (triangulasi ear-clip + fan) | Ported | stroke polyline + fill triangulated; batch → `MeshBatch` |
| `SoftwareGpuFallback` | — | — | raster CPU fallback | Ported | jalur tanpa GPU tetap utama (default) |
| `GpuFrame` → PNG bytes | — | ✓ | `GpuFrame::to_png_bytes` | Ported | baca FBO → tiny-skia PNG |
| Jendela interaktif real-time (winit + wgpu, drag orbit) | — | ✓ | — | Excluded | lihat Exclusions |

Catatan: kedua backend **feature-gated non-default** (dependency native
`glow`/`ash` besar); renderer raster CPU tetap default dan deterministik.

## 12. Bahasa matematika (`remanim-lang`) — v1.0.3

Port bahasa pemrograman matematis (keluarga APL/J/K, Haskell, Pascal, Perl,
Lean) sebagai evaluator ekspresi — subset, bukan compiler penuh:

| Fitur | Bahasa hulu | ReManim | Status | Catatan |
|---|---|---|---|---|
| Interpreter Haskell subset | GHC (penuh) | `haskell::eval` — ekspresi/fungsi murni | Ported | 1.0.4: list comprehension (generator/guard/let/pattern), `where` bindings fix, 16 builtin baru |
| Evaluator J (notasi array tacit) | jqt/j90x | `jlang::eval` | Ported | 1.0.4: rank-2 Matrix (aritmetika/rotate/take/drop), `$. #. #: |: ;`, adverb `\\` scan+infix |
| K: parser + evaluator | k4/kdb+ | `klang::eval` | Ported | 1.0.4: rute via `kvm::compile_ast` — paritas eval↔VM struktural (tabel 50 program) |
| **K: kompiler bytecode + VM** | — | `kvm::{compile, KBytecode, Kvm::run, disassemble}` (stack VM, step limit, lambda/each/over/scan/cond) | Ported | 1.0.4: +6 opcode (Take/Drop/Reshape/Decode/Bits/Not) + EachLeft/EachRight + backtick symbols |
| Lean subset (aritmetika Nat) | Lean 4 | `lean::eval` (`#eval`, theorem check kernel-lite) | Ported | 1.0.4: +aritmetika Int, `decEq/decLe/decLt`, `decide`, `rfl` symbolic |
| Interpreter Pascal subset | FPC/Turbo | `pascal::eval` (program klasik, writeln) | Ported | 1.0.4: `case..of` (label/range/else/nested) + `odd/succ/pred/upcase` |
| Perl subset | perl 5 | `perl::eval` (skrip matematika) | Ported | 1.0.4: ternary `?:`, `substr`/`index`/`defined` |
| Kontrak umum `LangEval` + `LangValue`/`LangError` | — | trait + enum universal (Int/Real/Bool/Str/List/Matrix/Unit/Func) | Ported | `evaluator(name)`, `LANGUAGES` |
| Bridge nilai → LaTeX/teks | — | `lang_value_to_latex`, `lang_summary`, `lang_eval_to_latex`, `escape_latex` | Ported | pmatrix untuk List/Matrix, escape LaTeX |
| CLI `lang` / `kdis` / `langdemo` | — | ✓ | Ported | `lang <lang> <src>\|--file [—latex]` |
| Ekspos napi (npm addon) | — | `lang_eval(_latex/_summary)`, wrapper per bahasa, `kvm_disassemble`, `kvm_op_count` | Ported | binary native tetap portable |
| Interpeter penuh (I/O, modul, closure nyata) | penuh | — | Partial | subset matematika untuk scene; bukan runtime bahasa lengkap |
| JSR: formatting subset TS | — | `LANGUAGES`, `LangValue`, `escapeLatex`, `langValueToLatex` | Partial | interpreter tetap di Rust native/CLI |

---

## Exclusions

Fitur berikut sengaja **tidak** diporting pada rilis ini — bukan karena
lupa, melainkan di luar target arsitektur ReManim (offline-first, zero-GPU,
pure-Rust). Baris ini menjaga batas coverage tetap jujur:

1. **Interactive GL mode** — window winit + renderer real-time (drag orbit,
   kamera mouse) ala ManimGL. Sejak 1.0.3 ReManim punya jalur GPU
   **headless offscreen** (OpenGL `glow` / Vulkan `ash`, feature-gated,
   lihat §11) untuk render deterministik, tapi jendela interaktif tetap
   Excluded — ReManim tetap menargetkan render offline.
2. **Shader pipeline real-time** — fragmen shader per-mobject GL dengan
   swapchain/window. Flat shading CPU per-quad + offscreen GPU tetap
   deterministik dan setara visual untuk permukaan low-poly.
3. **`add_fixed_in_frame_mobjects`** — layer 2D fixed di atas scene 3D;
   butuh sistem layer/frame komposit yang belum ada.
4. **Kerning + variable font + glyph cache** — presisi tipografi penuh
   ala Pango; ukuran kerja besar, dampak visual kecil untuk fase ini.
5. **Koleksi font di-bundle ke package** — 937 MB `assets/fonts` tetap
   opsional via GitHub Release (`fonts-v*`), tidak masuk crates/npm/jsr.
6. **Seluruh command TeX (ribuan)** — parser bawaan menutup subset yang
   dipakai animasi math; sisanya lewat `ExternalLatex` (latex+dvipng).

## Pemetaan test (fitness function)

Coverage fitur ini dijaga oleh test yang memetakan tiap baris "Ported":

- `cargo test --workspace` — **1032 unit & doc test** (core 153, math 307,
  lang 398, scene 82, render 71, cli 9 termasuk `lang_cli` + morph e2e,
  bindings 8, doc-test 4+).
- Smoke test package: `npm test` (packages/remanim-npm, native addon) dan
  `deno test` / `node --experimental-strip-types tests/mod_test.ts`
  (packages/remanim-jsr).
- CI `.github/workflows/coverage.yml` — `cargo-llvm-cov --workspace`
  (line/region per crate, artifact HTML + guard informatif ≥50%).
- CI `.github/workflows/morph-verification.yml` — verifikasi morph
  rectangle→circle lintas 3 package (dipertahankan).
- Demo end-to-end tervalidasi manual + ffprobe:
  `remanim demo|render|formula|matrix|3d|orbit|morph|font|latex-external|lang|kdis|langdemo`.

Menambah fitur baru berarti menambah baris di matriks ini + testnya dalam
PR yang sama — matriks dan kode tidak boleh berbeda.
