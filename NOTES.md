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
- [x] Binding NPM (napi-rs) — subset portable diperluas 1.0.2
- [x] Binding JSR — subset portable diperluas 1.0.2
- [ ] Mode interaktif ala ManimGL (winit + wgpu) — Excluded, lihat docs/COVERAGE.md

## Catatan Pengembangan
- Branch utama: `main`
- Branch pengembangan aktif: `dev/rust-core`
- Update terakhir: 2026-12-23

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
