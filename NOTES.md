# ReManim — Notes
## Tentang Project
**ReManim** adalah Port dari Manim Community Edition (ManimCE) dan ManimGL (Grant Sanderson / 3Blue1Brown)
menjadi satu library Rust, dengan distribusi tambahan ke NPM dan JSR.

## Struktur
- `README.md` — dokumentasi utama project
- `LICENSE` — lisensi project
- `NOTES.md` — catatan pengembangan (file ini)
- `Cargo.toml` — workspace Cargo (multi-crate)
- `NOTICE.md` — notice legal project (AGPL-3.0, basis port, kontak)
- `ATTRIBUTIONS.md` — kredit proyek hulu & ekosistem Rust
- `THIRD-PARTY-NOTICE.md` — notice lisensi pihak ketiga + teks lisensi
- `crates/remanim-core` — Mobject, VMobject, bezier, shapes, align, rate functions
- `crates/remanim-math` — Math text pipeline: LaTeX, KaTeX, MathML + Text
- `crates/remanim-render` — renderer raster (tiny-skia) dan video writer
- `crates/remanim-scene` — Scene + Animation system
- `crates/remanim-cli` — binary CLI `remanim` + contoh

## Keputusan Desain
- **Rust dulu**: core 100% Rust murni, binding JS (napi-rs / wasm-bindgen) menyusul setelah core stabil.
- **Math text mendukung LaTeX, KaTeX, dan MathML** via crate `remanim-math` dengan trait `MathTextRenderer`.
- Gabungan CE + GL: API mobject & animation mengikuti ManimCE, renderer GPU ala ManimGL menyusul.
- **stroke_width dalam pixel layar** (konvensi ManimCE), tidak diskalakan dengan resolusi.
- Koordinat scene: FRAME_WIDTH=14.2222, FRAME_HEIGHT=8.0 (konvensi Manim).

## Progress Fase 2 (2026-12-20)
- Bezier penuh: `CubicBezier` (point_at, tangent_at, partial De Casteljau, split_at, subdivide) + tests
- Align data antar VMobject: subdivide merata + rotasi anchor closed shape (anti-pinwheel) + tests
- Shapes: `line`, `polygon`, `square`, `rectangle`, `circle` (8 arc bezier handle tangensial), `arc` + tests
- Rate functions: linear, smooth, ease_in_out, ease_out_cubic, there_and_back, rush_into, rush_from, squish, running_start + tests
- Renderer PNG offline: tiny-skia, mapping scene->pixel manual (y flip), fill + stroke, background hitam
- Animation system: `Create`, `Transform`, `FadeIn`, `FadeOut`, `Wait` + timeline `build_frame_mobjects`
- Contoh: `cargo run -p remanim-cli --example render_shapes` -> 3 PNG (t=0, 0.5, 1)
- 15 unit test hijau (`cargo test`)

## Progress Fase 3 (2026-12-20)
- Video writer: `VideoWriter` (frame PNG -> MP4 H.264 via ffmpeg subprocess,
  `libx264 -pix_fmt yuv420p -movflags +faststart`, temp dir auto-cleanup)
- `RasterRenderer::render_png_bytes` untuk pipeline frame -> PNG bytes
- Fix semantik timeline: `t=0` sekarang = awal animasi pertama (Create frame 0 kosong, kayak Manim)
- CLI subcommands: `demo` (3 frame PNG), `render [out.mp4]` (seluruh timeline -> MP4), `version`
- End-to-end verified: 103 frame 1920x1080 @ 30fps -> MP4 3.43s (h264, diverifikasi ffprobe)
- 18 unit test hijau (`cargo test`), termasuk test encode MP4
- Zero dependency baru: ffmpeg dipanggil sebagai subprocess

## Progress Fase 4 (2026-12-20) — Math text pipeline nyata
- `MathNode` tree: Row/Symbol/Frac/Sqrt/Sub/Sup/SubSup/Space + SymbolClass (Letter, Digit, Operator, Relation, Open, Close, Punct)
- Parser **LaTeX subset** bawaan: `{}`, `^ _`, `\frac \sqrt \text \left \right`, 40+ simbol (`\pi \pm \infty \sum \int ...`), spasi `\, \quad`
- Parser **MathML** bawaan: XML tokenizer tangan (tanpa dependency), support `mi mn mo mfrac msqrt msub msup msubsup mspace mrow`, entity & numeric refs
- **KaTeX lewat jalur LaTeX** (sintaks KaTeX = subset LaTeX)
- Layout engine ala TeX: spacing operator/relasi, pecahan dengan bar, sqrt dengan radical, script 30% lebih kecil, vertical extents
- Font engine: `TtfGlyphFont` (outline TTF -> cubic bezier, quad->cubic conversion) + `BuiltinStrokeFont` geometris (digit seven-segment, π, ∞, ∑, ±, dll) + tofu fallback; `MathFont` = TTF -> builtin -> tofu
- Dependency baru: `owned_ttf_parser 0.25` (satu-satunya; XML parser ditulis tangan)
- CLI: `remanim math [formula] [out.png]` — auto-deteksi MathML (diawali '<')
- End-to-end verified: rumus kuadrat `x = \frac{-b \pm \sqrt{b^2-4ac}}{2a}` dan `∫_0^∞ e^{-x^2} dx` dirender benar dengan font DejaVu
- 50 unit test hijau (`cargo test`)

## Progress Fase 5 (2026-12-20) — Italic, binom, Text mobject
- **Italic math letters**: `LayoutElem::Glyph` dapat flag `italic` (class Letter);
  render pakai shear `x' = x + tan(13deg) * y` di ruang glyph — huruf math miring
  seperti math italic sungguhan, `\text{}` tetap upright
- **`\binom{n}{k}`**: parser (`\binom` + `\choose`) + `MathNode::Binom` +
  layout stack tanpa bar + `LayoutElem::Paren` (kurung tinggi parameteris
  sebagai kurva cubic, bulge = 0.22 * h)
- **Text mobject** (`remanim-math/src/text.rs`): `TextRenderer` — string biasa
  multi-baris (`\n`, tab = 4 spasi) -> `TextLayout` (posisi unit scene, size
  tersimpan) -> `VMobject` fill solid; `center_offset()` untuk centering
- **BUG FIX raster.rs (push ulang)**: fix subpath break ternyata belum pernah
  masuk remote — glyph multi-kontour & text multi-glyph masih menghasilkan
  garis penghubung palsu (wedge). Sekarang: anchor break -> move_to.
  Ini penyebab artefak blob pada debug sebelumnya
- **Hardening bezier `partial`**: clamp [0,1], swap otomatis a>b, guard
  a >= 1.0 (tanpa NaN) + test edge case (partial(1,1), partial(0.8,0.2),
  clamp di luar rentang)
- CLI: `remanim text [string] [out.png]`
- End-to-end verified: "ReManim / Pure-Rust vector animation engine" (2 baris
  DejaVu bersih) dan `E = \binom{n}{k} · mc²` (italic + paren tinggi + superscript)
- 61 unit test hijau (`cargo test`)

## Progress Fase 6 (2026-12-20) — Submobjects, VGroup, positioning, MathTex
- **VMobject submobjects**: hierarki family ala Manim — `VMobject::vgroup()`,
  shift/scale/opacity rekursif, `bounding_box()` family, `center()` =
  bbox center (padanan `get_center()`), `width()`/`height()`
- **Positioning API**: `move_to`, `next_to(other, dir, buff)`,
  `to_edge(dir, buff)`, `align_to` + konstanta `UP DOWN LEFT RIGHT UL UR DL DR
  ORIGIN FRAME_WIDTH FRAME_HEIGHT DEFAULT_BUFF` di `core::point`
  (render crate re-export dari core)
- **MathTex & Tex** (`math/mathtex.rs`): `MathTex::new(r"...")` -> VMobject
  ber-submobject per-glyph (fill), `tex()` teks biasa, `tex_family()` /
  `TextRenderer::render_family()` per-huruf — semua tanpa LaTeX engine eksternal
- **`to_vmobject_family()`**: layout -> satu VMobject per elemen (glyph/rule/
  paren/radical) urutan baca — fondasi animasi per-glyph
- **`partial_family()`**: Create/Write atas SELURUH family (kurva DFS
  di-bagikan balik per node + style ikut sumber) — formula tergambar
  berurutan seperti Write Manim sungguhan
- **Animation family-aware**: Create pakai partial_family; FadeIn/FadeOut
  recurse ke children; Transform children pairwise (jumlah sama) atau
  fade-in dari target
- **Fix timeline**: `build_frame_mobjects` pakai timeline absolut dengan
  p clamped per animasi — animasi yang belum mulai tampil di state
  awalnya (FadeIn invisible, Create kosong), yang lewat terkunci di final
- **Fix frac draw order**: bar pecahan digambar sebelum num/den
- **Fix center_offset**: hapus double-scaling font_size (width layout sudah
  unit scene); MathTex centering via bbox family
- **pointwise helper**: `bezier::pointwise(a, b, alpha)` — padanan
  `interpolate(v1, v2, alpha)` Manim; `VMobject::interpolate_points`
  mendelegasikan ke sini
- **wiggle & there_and_back_with_pause**: rate functions padanan Manim
  (`wiggle(t) = there_and_back(t) * sin(wiggles*pi*t)`)
- CLI: `remanim formula` — demo Write(MathTex integral Gaussian) + FadeIn label,
  3 frame PNG terverifikasi visual
- 79 unit test hijau (`cargo test`)

## Compliance (2026-12-20)
- Tambah `NOTICE.md`, `ATTRIBUTIONS.md`, `THIRD-PARTY-NOTICE.md` — notice legal & atribusi
- Basis port diakui: ManimCE & ManimGL (MIT, notice direproduksi verbatim di THIRD-PARTY-NOTICE.md)
- Crate Rust: glam (MIT OR Apache-2.0), thiserror (MIT OR Apache-2.0), tiny-skia (BSD-3-Clause), owned_ttf_parser (Apache-2.0)
- Runtime (tidak di-bundle): FFmpeg sebagai subprocess, font sistem (DejaVu Sans dkk.) dimuat saat runtime
- Fix metadata: `license = "MIT"` -> `"AGPL-3.0-only"` di Cargo.toml workspace (selaras file LICENSE AGPL-3.0)

## TODO
- [x] Setup workspace Cargo multi-crate
- [x] Skeleton remanim-core (Point3D, Mobject, VMobject, bezier, rate functions)
- [x] Skeleton remanim-math (LaTeX / KaTeX / MathML)
- [x] Implementasi bezier penuh (subdivide, pointwise function)
- [x] Align data antar VMobject untuk Transform
- [x] Renderer PNG offline (tiny-skia)
- [x] Animation system (Create, Transform, FadeIn/Out)
- [x] Video writer (MP4 H.264 via ffmpeg subprocess)
- [x] Math text render nyata (LaTeX/KaTeX/MathML -> glyph paths)
- [x] Math lanjutan: italic letters + \binom (matrix/mtable menyusul)
- [x] Text mobject (multi-baris, font TTF/builtin)
- [x] Submobjects + VGroup + positioning (move_to/next_to/to_edge/align_to)
- [x] MathTex/Tex mobject + Write per-glyph animation
- [x] pointwise interpolation + wiggle/there_and_back_with_pause rate functions
- [x] NOTICE / ATTRIBUTIONS / THIRD-PARTY-NOTICE + selaraskan license metadata Cargo
- [x] Sistem 3D (kamera orbit, surface/sphere/cube/prism/axes + shading) — Fase 7
- [x] Morphing engine (TransformMatchingTex/Shapes, keluarga Transform) — Fase 7
- [x] Animation lanjutan + timeline berjendela (LaggedStart/Succession/Group) — Fase 7
- [x] Ekspansi math (matrix envs, 150+ simbol, KaTeX errors, mtable) — Fase 7
- [x] Custom font API (FontSpec/FontManager/FontStack, font=, weight/slant) — Fase 7
- [x] Coverage: docs/COVERAGE.md + CI cargo-llvm-cov — Fase 7
- [x] Binding NPM (napi-rs) — subset portable diperluas 1.0.2, + lang evaluators 1.0.3
- [x] Binding JSR — subset portable diperluas 1.0.2, + formatting subset bahasa 1.0.3
- [x] GPU offscreen OpenGL + Vulkan (feature-gated, headless) — Fase 8
- [x] PhotoExporter (PNG transparan + JPEG) + RenderConfig (WebM/GIF/PngSeq) — Fase 8
- [x] Interpreter bahasa (Haskell/J/K/Lean/Pascal/Perl) + K compiler/VM — Fase 8
- [ ] Mode interaktif ala ManimGL (winit + wgpu) — Excluded, lihat docs/COVERAGE.md

## Catatan Pengembangan
- Branch utama: `main`
- Branch pengembangan aktif: `dev/v1.0.4-maturity`
- Update terakhir: 2026-12-30

## Progress Fase 7 (2026-12-23) — Port 3D + Morphing + Animation lanjutan + Coverage (v1.0.2)

### Sistem 3D (core::three) — port ManimGL/CE
- `Camera3D`: orbit theta/phi/distance/focal_point/zoom, proyeksi
  orthographic + perspective (clamp anti-pole & anti-div-0),
  `rotate_camera/zoom_by/pan`, `depth_of_point`, `mean_depth` family
- 3D mobjects: `three_d_axes` (ThreeDAxes), `surface` (parametric),
  `sphere`, `torus`, `box3d`/`cube`, `prism`, `dot3d`, `line3d`,
  `arrow3d` (tip proporsional panjang garis)
- Flat shading lambert CPU per-quad + depth sorting painter's algorithm
- Renderer 3D: `render_pixmap_3d` / `render_png_bytes_3d` / `save_png_3d`
- CLI: `3d` (PNG), `orbit` (MP4 2.0s, diverifikasi ffprobe)

### Timeline & animation lanjutan (scene)
- **Bug fix timeline**: animasi yang belum mulai TIDAK lagi mengganti
  state (regresi: `not_started_animation_does_not_touch_state`); lama
  `animation::tests::timeline_order` gagal di MAIN karena ini
- Timeline berjendela: `compile_timeline` -> `TimelineEntry{start,dur}`
  + `build_frame`/`FrameState{mobjects, overlays}`
- Group: `AnimationGroup` (paralel), `Succession`, `LaggedStart`
  (`lag_ratio`, durasi auto), nested expansion rekursif
- Animasi baru: Write, Unwrite, DrawBorderThenFill, Indicate, Flash
  (overlay), FocusOn (overlay), Circumscribe (overlay), ApplyWave,
  Rotate, ScaleInPlace, Shift, MoveToTarget, Restore, ReplacementTransform,
  TransformFromCopy, CrossFade

### Morphing engine (scene::morph) — port transform_matching_parts 3b1b
- `MorphMatch::sequential` (tex: pairing per-glyph) & `::geometric`
  (shapes: greedy skor kemiripan closedness+jumlah kurva+aspek − jarak)
- `morph_frame`: pasangan morph, only_a fade-out, only_b fade-in;
  endpoint p=0/p=1 = sumber/target utuh
- `TransformMatchingTex` & `TransformMatchingShapes` di enum Animation
- CLI: `morph` — rectangle->circle 3 detik + Indicate + Unwrite (MP4 4.5s)

### Math stack (math)
- Parser LaTeX: error terstruktur berposisi (`LatexError{message,position,command}`)
- Environment matriks matrix/pmatrix/bmatrix/Bmatrix/vmatrix/cases/array
  (parser cell & \\) + layout grid rata kolom + delimiter paren/bracket/
  brace/cases/bar (poliline stylized)
- `MathNode::Root` (\sqrt[n]) + `MathNode::Over` (accent \hat \bar \dot
  \ddot \tilde \vec; ASCII + combining) + `\mathbb` double-struck
- Simbol: 150+ mapping baru (greek lengkap, operator biner, relasi,
  big-ops, panah, logika, himpunan, huruf khusus)
- MathML: mtable/mtr/mtd -> Matrix, mroot, mover (munder partial),
  mphantom, maction, mathvariant="normal"
- KaTeX error gaya KaTeX: `KaTeXError{kind,command,position,suggestions}`
  + saran Levenshtein atas KNOWN_COMMANDS + warning double-superscript
- External LaTeX: `ExternalLatex` (latex+dvipng subprocess, template
  standalone, log tail pada error) — fallback presisi penuh
- Font API: `FontSpec{family,weight,slant}`, `resolve_font_path`
  (path langsung atau pencarian /usr/share/fonts + $REMANIM_FONT_DIRS +
  ~/.fonts, scoring variant bold/italic/oblique), `FontManager` cache
  (Mutex<HashMap>), `FontStack` chain (spec -> default -> builtin -> tofu)
- `MathTex::with_font_spec/with_font_size`, `TextRenderer::with_font/
  with_line_spacing` (TextLayout menyimpan line_spacing)
- Builtin font: glyph accent baru (^ ~ _ macron dot dieresis arrow)
- CLI: `matrix` (pmatrix+cases+vmatrix), `font` (custom font demo),
  `latex-external` (compile via TeX eksternal)

### Distribusi 3 registry — sinkron 1.0.2
- Versi workspace + bindings/node + npm + jsr -> 1.0.2 (1.0.0/1.0.1
  immutable di npm; rilis expanded API sinkron bernomor 1.0.2)
- bindings/node (napi): +14 fungsi baru — there_and_back_with_pause,
  lagged_start_times, camera_project, camera_depth, surface/sphere/torus/
  cube counts, align_curve_count, latex_glyph_count, mathml_glyph_count,
  latex_matrix_info (+ test di Rust side)
- JSR (pure TS, dependency-free): +17 fungsi baru — timing lagged,
  cameraProject/cameraDepth (port math kamera), konstanta 3D,
  spherePoint/torusPoint, scanner struktur LaTeX (parser subset lengkap
  dengan matriks) & MathML — diverifikasi via Node type-stripping
- npm: index.d.ts + index.js + smoke test guarded (binary lama tetap lolos)

### Coverage
- `docs/COVERAGE.md`: matriks paritas ManimCE vs ManimGL vs ReManim
  (Ported/Partial/Excluded) per 10 wilayah + exclusions eksplisit +
  pemetaan test per fitur
- CI baru `.github/workflows/coverage.yml`: cargo-llvm-cov --workspace
  (HTML artifact + summary + guard informatif >= 50%)
- README: tabel kemampuan JS diperbarui + section Coverage + contoh CLI baru

### Verifikasi end-to-end
- 179+ unit test hijau (`cargo test --workspace`)
- MP4: demo 3.4s, orbit 2.0s, morph 4.5s (ffprobe verified)
- PNG demo: 3d.png (sphere/cube/axes shaded), matrix.png (paren/brace/bar),
  font.png (DejaVu via FontSpec)

## Progress Fase 8 (2026-12-29) — GPU, Photo/Video, Bahasa, Registry (v1.0.3)

### GPU render (remanim-render::gpu) — feature-gated, non-default
- Backend `GlRenderer` (OpenGL via `glow`, feature `opengl`) dan
  `VkRenderer` (Vulkan via `ash`, feature `vulkan`; shader GLSL ->
  SPIR-V lewat `naga`) — keduanya **headless offscreen** (FBO), bukan
  jendela interaktif; dependency native besar jadi tidak default
- Probe runtime: `probe_vulkan()` / `probe_opengl()` / `probe_all()`
  (`GpuCapabilities`), `SoftwareGpuFallback` (raster CPU) untuk jalur
  tanpa GPU, `GpuFrame::to_png_bytes`
- Konversi mobject: `mesh_from_vmobject(_target/_camera)` — stroke
  polyline + fill triangulated (ear-clip/fan), matriks kamera/2D
- Renderer raster CPU tetap default dan deterministik; jendela interaktif
  winit/wgpu tetap Excluded (docs/COVERAGE.md §11)

### Photo & video export (remanim-render)
- `PhotoExporter` + `PhotoConfig`: PNG transparan (alpha) + JPEG baru
  (via `jpeg-encoder`), tanpa ffmpeg — `png_bytes`, `jpeg_bytes`,
  `save_png`, `save_jpeg`
- `RenderConfig{width, height, fps, quality, container}`: `Quality`
  (Low/Medium/High/Ultra -> CRF 28/23/18/12) dan `Container`
  (Mp4/WebM/Gif/PngSeq) — `VideoWriter::with_config`,
  `encode_with_callback` (progres per frame), `encode_png_sequence`,
  `probe_ffmpeg()`

### Math stack & scene (fase lanjutan dari agent lain)
- Math: env `align`/`equation`, `dfrac/tfrac`, `overbrace/underbrace`,
  `phantom`, `operatorname` + font variants, `overset/underset/substack`,
  limits `lim/sum`, prime, `not=`, KaTeX error kinds baru +
  `validate_katex`, MathML `mstyle/merror/menclose/munderover` +
  konverter `latex_to_mathml()`/`mathml_to_latex()`, escape
  `\% \& \_ \# \{ \} \texttt \textbackslash …`
- Core: warna Manim (`BLUE_C` dll, `interpolate_color`), mobjects baru
  (arrow, brace, ellipse, annulus, sector, star, regular_polygon, angle),
  `NumberLine`/`Axes` (c2p/p2c/plot), `parametric_function`,
  `simpson_integral`, `ValueTracker`
- Scene: updater system + ValueTracker scene, animasi baru
  (GrowFromCenter/Edge, SpinInFromNothing, FadeTransform, ApplyMatrix,
  MoveAlongPath, WiggleOutThenIn, MoveCamera), `SceneCamera`,
  `play_with/wait/clear`

### Bahasa matematika (crate baru `remanim-lang`)
- Interpreter/evaluator: Haskell (subset ekspresi murni), J (array tacit
  ala APL), K, Lean (aritmetika Nat `#eval`), Pascal (program klasik),
  Perl — kontrak `LangEval{ name(), eval() }` + `LangValue` universal
  (Int/Real/Bool/Str/List/Matrix/Unit/Func) + `LangError` berposisi
- **K via kompiler**: `kvm::{compile, compile_ast, KBytecode, Kvm::run,
  disassemble}` — stack VM iteratif (frame eksplisit), lambda + each/
  over/scan, `$[c;t;f]` via Jmp, step limit 1jt ops anti-infinite-loop
- Bridge ke math: `lang_value_to_latex` (List/Matrix -> pmatrix),
  `lang_summary`, `lang_eval_to_latex`, `escape_latex`
- CLI: `lang <lang> <source|--file> [--latex]`, `kdis <source>`,
  `langdemo [out.png]` (demo visual multi-bahasa)

### Distribusi 3 registry — sinkron 1.0.3
- bindings/node (napi): +12 fungsi baru — lang_languages, lang_eval,
  lang_eval_latex, lang_eval_summary, wrapper per bahasa (haskell/j/k/
  lean/pascal/perl _eval), kvm_disassemble, kvm_op_count (+3 test Rust)
- npm: index.js/index.d.ts + smoke test v1.0.3 (assert j_eval/k_eval/
  kvm_disassemble); README tabel + section "Math-language interpreters"
- JSR: `LANGUAGES`, tipe `LangValue`, port TS murni `escapeLatex` +
  `langValueToLatex` (mirror bridge); interpreter tetap Rust native —
  test suite kini dual-runtime (Deno `deno test` + Node
  `node --experimental-strip-types tests/mod_test.ts`, helper asersi
  inline dependency-free); `npm pack --dry-run` + `jsr publish
  --dry-run` hijau
- Docs: README (What's new 1.0.3 + tabel kemampuan + contoh CLI),
  docs/COVERAGE.md (GPU §11, Bahasa §12, photo/video §8, exclusions),
  workflows (validate: cargo check feature GPU; publish-npm: artifact 1.0.3)

### Verifikasi end-to-end
- 718 unit test hijau (`cargo test --workspace`): core 110, math 191,
  lang 285, scene 66, render 50, cli 9, bindings 6, doc-test 1
- npm smoke test hijau (addon native 1.0.3); JSR test hijau (10 test,
  Node + Deno); `jsr publish --dry-run` sukses (no slow types)

## Progress Fase 9 (2026-12-30) — Pematangan menyeluruh (v1.0.4)

Fase ini dijalankan sebagai **swarm 8 subagent paralel** (2 gelombang × 4),
masing-masing memegang cakupan file terpisah, ditambah pematangan NPM/JSR di
sesi utama. Semua angka test diverifikasi `cargo test --workspace` di akhir
fase.

### Core — parity mobjects & warna (agent 1)
- Mobjects baru: `dashed_line` (port `DashedLine`, kalkulasi num_dashes ala
  CE), `dashed_vmobject` (port `DashedVMobject`: posisi dash di ruang arc-length,
  `dash_offset`, pewarisan style), `dot`/`dot_with_border`, `arc_between_points`
  (`ArcBetweenPoints`: CCW/CW + major arc, center flip), `curved_arrow` /
  `curved_double_arrow` (tip menggantikan ujung arc, fallback garis lurus);
  konstanta `DEFAULT_DASH_LENGTH`, `DEFAULT_DOT_RADIUS`
- Warna: palet ManimCE penuh (keluarga A–E untuk GRAY/GREY, RED, YELLOW,
  GREEN, TEAL, BLUE, PURPLE, GOLD, MAROON + singles & alias `LIGHT_*/DARK_/
  PURE_*`), `color_gradient` (interpolasi RGB multi-stop), `MANIM_COLORS`
  (peta nama→warna) + `color_by_name`
- `ValueTracker`: `get_value/set_value`, `increment`, `interpolate`,
  `lerp_between`; `NumberLine`: `get_tick_marks`, `get_tick_labels`
- core: 110 → 139 test

### Math — LaTeX/KaTeX (agent 2)
- Tabel simbol 184 → **337 command** (+161): panah (43, termasuk negated),
  relasi (54), binary/set ops (18), big ops `\bigvee` dkk + `\iiiint`,
  huruf/misc (36), fix 6 command yang diiklankan tapi error saat parse
  (`\AA \copyright \lhd \rhd \nleqslant \ngeqslant`) + `\bmod`/`\pmod`
- Struktural: `\boxed` (→ Enclose Box), `\mathcal` (letterlike + U+1D49C),
  `\Bbb`, `\boldsymbol`
- KaTeX: error kind baru `UnknownEnvironment` (saran Levenshtein atas
  `KNOWN_ENVIRONMENTS`) & `UnmatchedLeftRight` (`\left`/`\right` tak seimbang);
  `\left.`/`\right.` dihitung delimiter valid
- `MathTex::from_lines(&[&str], warna)` — stack multi-baris ter-center
- math: 191 → 240 test

### Math — MathML & layout (agent 3)
- `munder` layout nyata: script ter-center di bawah base (skala 0.7) via
  marker `Font{variant: Math}` transparan; accent-below (combining U+0330–
  U+033F, U+20EC–U+20EF) turun di bawah base
- `mathvariant` penuh: tabel Unicode Mathematical Alphanumeric (bold,
  sans-serif, monospace, double-struck; italic via mekanisme LaTeX)
- Entity: 225 nama + spasi/negative-space/invisible-operator; scan window
  12→32 karakter
- `mstyle`: `displaystyle` dihormati di spacing (0.165em vs 0.22em),
  `scriptlevel` nyata (0.7^level, clamp 0..=3)
- `menclose`: notasi `box`/`box-notch`/`rounded`/`longdiv`/`actuarial` + 
  `updiagonalstrike`→Not; toleransi mtable ragged, bare children, DOCTYPE subset
- (test math gabungan dengan agent 2: total math 240)

### Lang — Haskell/J/Perl (agent 4)
- Haskell: list comprehension (multi-generator, guard, `let`, pattern),
  `where` bindings (fix bug double-bump yang mendiamkan where standalone),
  16 builtin baru, `error "msg"` → LangError
- J: monad `#.` `#:` `|:` `;` `,` ravel + `i.` odometer 2-D; dyad `$`
  reshape (1-D/2-D), `#.`/`#:` base campuran, link `;`; adverb `\` (scan +
  infix window); jalur Matrix rank-2 (aritmetika elementwise, rotate, take/drop)
- Perl: ternary `?:`, `substr` (offset/len negatif), `index`, `defined`
- lang: 285 → 331 test

### Lang — K/KVM/Lean/Pascal (agent 5)
- K: 6 opcode baru — `Take` (`#` dyad k4 + alias `{.`), `Drop` (`_` + `}.`),
  `Reshape` (`$` 1-D/2-D), `Decode` (`#.`), `Bits` (`#:`), `Not` (`~`),
  `Stringify`, `EachLeft`/`EachRight` (`\:` `/:`, node `KExpr::EachLR`);
  backtick symbols; `= < > <= >=` untuk Str/Bool; tabel paritas eval↔VM
  50 program (eval K rute ke `kvm::compile_ast` — paritas struktural)
- Lean: aritmetika `Int` (minus unary, pengurangan penuh), `Nat.decEq/
  decLe/decLt`, `decide`, `rfl` symbolic, koersi param bertipe
- Pascal: `case ... of` (label multi/range/string, else, nested), intrinsics
  `odd succ pred upcase`
- lang: 331 → 372 test

### GPU OpenGL (agent 6)
- `GlConfig{msaa_samples, alpha_mode, batched, background}` + `GlAlphaMode`
  (Straight/Premultiplied), `GlRenderer::with_config/config/set_config`
- **Fix bug blending alpha**: `glBlendFunc` lama merusak channel alpha —
  sekarang `glBlendFuncSeparate(SRC_ALPHA, ONE_MINUS_SRC_ALPHA, ONE,
  ONE_MINUS_SRC_ALPHA)`, identik dengan backend Vulkan; mode premultiplied
  mengkalikan RGB×A di vertex & unpremultiply saat readback
- Batching: `MeshBatch` + `build_mesh_batch` (satu `draw_elements`, hasil
  pixel-identik vs N draw); `render_meshes_slice` multi-mobject
- Robustness: `gl_check()` (error menyebut call GL), validasi framebuffer
  zero-size/overflow sebelum alokasi, clamp MSAA ke `GL_MAX_SAMPLES`,
  RAII `OffscreenGuard`, host-state dipulihkan, penolakan konteks < 3.3
- render: 14 test OpenGL baru, headless-safe

### GPU Vulkan (agent 7)
- `select_physical_device`/`rank_devices` (discrete > integrated > virtual >
  CPU, queue GRAPHICS wajib, filter `REMANIM_VK_DEVICE`), validation layer
  opt-in `REMANIM_VK_VALIDATION=1` + debug-utils callback bila tersedia
- MSAA dua-attachment (color+resolve), `clamp_msaa_samples`, rollback config
  bila rebuild gagal; `VkBlendMode{StraightAlpha, Premultiplied, Disabled}`
  (alpha asli tersimpan, bukan dibuang)
- Frame API split: `begin_frame/draw_meshes/end_frame/abort_frame`;
  SPIR-V cache global (`OnceLock<Mutex<HashMap>>`, poison-tolerant);
  `probe_with_error()` + pesan loader hilang yang actionable
- render: 15 test Vulkan baru, semua headless-safe

### Photo/video/raster (agent 8)
- Supersampling AA: `downsample_pixmap` (box filter premultiplied) +
  `RasterRenderer::with_ssaa(size, ssaa)` (clamp 1..=8, stroke width ikut
  skala); jalur default byte-identik
- PhotoExporter: `scale`, `jpeg_quality` (1..=100), `background_option()`,
  `png_bytes_with_config`/`jpeg_bytes_with_config`, **APNG**: `apng_bytes`/
  `save_apng` (png 0.17 `set_animated`, delay metadata, validasi frame) +
  `pixmap_to_straight_rgba`
- Video: `Quality::preset()` (veryfast/medium/slow), `RenderConfig.gop_size`
  (`-g`), `container_from_path` (ekstensi → Container); WebM VP9 args
  diverifikasi; GIF two-pass palettegen/paletteuse dipertahankan
- ffmpeg 7.1.6 tersedia di sandbox — semua test encode jalan nyata (MP4
  dengan GOP diverifikasi)
- render: 50 → 71 test default

### Distribusi — pematangan NPM & JSR (sesi utama)
- bindings/node (napi): +3 fungsi — `latex_to_mathml`, `mathml_to_latex`,
  `validate_katex` (+2 test Rust: konverter & validasi; test saran
  Levenshtein memakai `\alphar`→`alpha`); versi crate 1.0.4
- npm: index.js/index.d.ts + smoke test v1.0.4 (konverter + validateKatex,
  guarded), keywords, artifact CI `remanim-npm-1.0.4`; **smoke test dijalankan
  nyata** terhadap addon 1.0.4 yang dibangun di sandbox — hijau
- JSR (TS murni): konverter **LaTeX↔MathML portabel** (`latexToMathml` —
  mfrac/msqrt/mroot/msub/msup/msubsup/mover/mtable + `\left(\right`,
  `mathmlToLatex` — mi/mn/mo/mtext/mfrac/msqrt/mroot/msub/msup/msubsup/
  munder/mover/mtable/mspace), `LATEX_SYMBOLS` **341 command** (diekstraksi
  otomatis dari `symbol_map` Rust — sinkron sempurna), `dashedSegments`,
  `squish`/`runningStart`, **palet Manim penuh** `MANIM_COLORS` (85 warna,
  ekstraksi otomatis `colors.rs`) + `hexToRgb`/`rgbToHex`/`interpolateColor`/
  `colorGradient`/`colorByName`; 10 → 15 test, hijau di Node & Deno;
  `jsr publish --dry-run` + `npm pack --dry-run` sukses
- Skrip generator mirror TS (gen_color_map.py, append_colors.py,
  sync_symbols.py) disimpan di luar repo (tooling sesi); jalankan ulang
  saat tabel warna/simbol Rust berubah agar `LATEX_SYMBOLS`/`MANIM_COLORS`
  tetap sinkron
- Versi 1.0.4 di semua manifest (workspace, 6 crate + bindings, npm, JSR)

### Verifikasi end-to-end
- `cargo test --workspace`: **905+ test hijau** (core 139, math 240, lang
  372, render 71 default / 86 feature vulkan / 85 feature opengl, scene 66,
  cli 16, bindings/node 8, doc-test)
- `cargo check -p remanim-render --features opengl,vulkan` bersih
- npm smoke test nyata (addon 1.0.4); JSR dual-runtime hijau

## Progress Fase 10 (2026-12-30) — Ekspansi fitur (v1.0.5)

Fase kedua dengan **swarm 8 subagent** (2 gelombang × 4) + pematangan
npm/JSR/CI di sesi utama. Basis: v1.0.4 (906 test). Target rilis
v1.0.5 di branch `dev/v1.0.5-maturity`.

### Core — VectorField (agent 1)
- `VectorField` + `vector_field()` (port ManimCE `ArrowVectorField`,
  simplified untuk pipeline raster): grid sampling (miror
  `NumberLine::tick_values`, cap 2048/axis), panah per titik dengan
  panjang `length_func` (linear/sqrt) di-clamp ke `magnitude_range`,
  warna per-panah via `color_gradient` (default BLUE→GREEN→RED ala CE)
- Builder: `with_step_length/with_magnitude_range/with_length_func/
  with_color_gradient/with_opacity/with_stroke_width/with_tip_length`
- Zero/non-finite vector di-skip; auto magnitude_range ala
  `get_magnitude_range` CE; deterministik
- core: 139 → 153 test

### Math — Table & MathTable (agent 2)
- `Table` (TextRenderer) & `MathTable` (MathTex per cell): grid
  h_buff/v_buff (0.4 ala CE), per-column `CellAlignment`
  (Left/Center/Right), garis grid internal selalu + `include_outer_lines`
  (garis memanjang half-buff agar menyambung di sudut), aksesor
  `get_entries/get_cell/get_rows/get_columns/get_horizontal_lines/
  get_vertical_lines`, garis digambar di bawah entri (urutan Manim)
- LaTeX cell invalid → error dipropagasi (tidak pernah di-skip);
  cell kosong = entri zero-size; ragged/degenerate input panic jelas
- math: +20 test + 3 doctest

### Scene — animasi angka & kelompok (agent 3)
- `Animation::ChangingDecimal` (content-provider per frame via
  `ContentFn = fn(&str) -> VMobject`, re-center + `copy_style_family`
  — semantik `DecimalNumber.set_value`), `Animation::ChangeDecimalToValue`
  (tween angka, target exact di p=1 dengan guard drift float)
- `lagged_start_map(base, family, lag_ratio)` — expand ke `LaggedStart`
  per-child (nested expansion gratis); arsitektur fn-pointer mempertahankan
  `Debug/Clone` Animation
- scene: +7 test

### Scene — kamera 3D (agent 4)
- `CameraParams{theta,phi,distance,zoom}` + `tween` (theta shortest-arc,
  phi clamp ±89°), `CameraAnimation` (delta-based sweep — full spin ±2π
  benar) + `animate_camera`, `turntable_spin` (demo orbit MP4),
  `to_move_camera()` untuk scene player, `core_camera_at(t)` untuk driver
  render PNG3D per-frame
- `CameraTracker` (updater.rs) bind ValueTracker→kamera (pola manual
  drive; wiring penuh butuh scene.rs — didokumentasikan)
- scene: +9 test

### Math — LaTeX genfrac/xarrows/smash (agent 5)
- `\genfrac{ldelim}{rdelim}{rule}{style}{num}{den}` — delim → Row[paren],
  rule 0 → Stack barless, style 0/1-3 → Style display flag
- `\xrightarrow[below]{above}`/`\xleftarrow` — grammar argumen opsional
  penuh (sub-parser untuk `[...]`), mapping `Style{display} → Limits`
  (script tetap atas/bawah di text style)
- `\smash` — pass-through (terdokumentasi Partial; butuh node/layout baru)
- math: +22 test

### Math — MathML fidelity (agent 6)
- `mfrac@linethickness` ("0" → stack tanpa bar), `mspace` unit lengkap
  (em/ex/px/pt/cm/mm/in + named spaces, clamp ±[−2,10]em), 
  `mtable@columnalign/rowalign` (MathNode::Table + ColAlign/RowAlign,
  shared `lay_grid()`, baseline/axis fallback Center)
- Round-trip hardening: binom collapse, delimiter collapse (5 jenis),
  `Stack` marker `mtable stack="true"` (aligned round-trip persis),
  brace recognition (over/underbrace), `\boxed` emit, mtd single-mrow fix
- math: +25 test

### Lang — J & Haskell (agent 7 & 8)
- J: `&:` appose (monad `f(g y)`, dyad `(g x) f (g y)`), `@:` alias `@`,
  identitas `[`/`]` (building block trains: `(] % +/) 2 3` = 0.4 0.6)
- Haskell: fixity ladder lengkap (`.` 9 … `$` 0, `&` 1), operator sections
  (`(*2)`, `(2^)`, `(-2)` tetap literal negatif ala GHC), komposisi
  `HFn::Comp` + `($)`/`(&)`, builtins flip/const/curry/uncurry/until/
  zipWith3, **bug fix arity `zipWith`** (partial application panic)
- lang: 372 → 398 test

### Distribusi — CI & pematangan (sesi utama)
- `publish-npm.yml`: job `build-artifacts` matrix — macOS aarch64/x64,
  Windows x64, Linux x64 musl (artifact per platform, tidak mengubah
  jalur stage linux-gnu)
- npm/JSR README platform section jujur (artifact CI vs optionalDependencies
  menyusul); versi 1.0.5 di semua manifest + `VERSION` JSR
- Hygiene: **semua warning clippy workspace = 0** (16 lint lang lama +
  11 render + doc lints dibersihkan, termasuk fix structur `while let`
  pascal & collapse if perl — perilaku dipertahankan)
- Binding napi: `glyph_count_of` + arm `MathNode::Table`; smoke test
  addon 1.0.5 dijalankan nyata — hijau

### Verifikasi end-to-end
- `cargo test --workspace`: **1032 test & doctest hijau, 0 gagal**
  (core 153, math 307, lang 398, scene 82, render 71, cli 9,
  bindings 8, doc-test 4+)
- `cargo clippy --workspace`: 0 warning/error
- `cargo check -p remanim-render --features opengl,vulkan` bersih
- npm smoke (addon 1.0.5) + `jsr publish --dry-run` + `npm pack --dry-run`
  hijau
