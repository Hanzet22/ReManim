# ReManim — Notes
## Tentang Project
**ReManim** adalah Port dari Manim Community Edition (ManimCE) dan ManimGL (Grant Sanderson / 3Blue1Brown)
menjadi satu library Rust, dengan distribusi tambahan ke NPM dan JSR.

## Struktur
- `README.md` — dokumentasi utama project
- `LICENSE` — lisensi project
- `NOTES.md` — catatan pengembangan (file ini)
- `Cargo.toml` — workspace Cargo (multi-crate)
- `crates/remanim-core` — Mobject, VMobject, bezier, rate functions
- `crates/remanim-math` — Math text pipeline: LaTeX, KaTeX, MathML
- `crates/remanim-render` — renderer (tessellation + raster) dan video writer
- `crates/remanim-scene` — Scene + Animation system
- `crates/remanim-cli` — binary CLI `remanim`

## Keputusan Desain
- **Rust dulu**: core 100% Rust murni, binding JS (napi-rs / wasm-bindgen) menyusul setelah core stabil.
- **Math text mendukung LaTeX, KaTeX, dan MathML** via crate `remanim-math` dengan trait `MathTextRenderer`:
  - LaTeX  -> kompilasi via tectonic/lualatex ke SVG
  - KaTeX  -> render via embedded KaTeX (JS/WASM) ke HTML/SVG
  - MathML -> parse XML -> konversi ke glyph path
- Gabungan CE + GL: API mobject & animation mengikuti ManimCE, renderer berbasis GPU ala ManimGL.

## TODO
- [x] Setup workspace Cargo multi-crate
- [x] Skeleton remanim-core (Point3D, Mobject, VMobject, bezier, rate functions)
- [x] Skeleton remanim-math (LaTeX / KaTeX / MathML)
- [ ] Implementasi bezier penuh (subdivide, pointwise function)
- [ ] Align data antar VMobject untuk Transform
- [ ] Renderer PNG offline
- [ ] Animation system (Create, Transform, FadeIn/Out)
- [ ] Video writer (MP4 via ffmpeg)
- [ ] Mode interaktif ala ManimGL
- [ ] Binding NPM (napi-rs)
- [ ] Binding JSR (wasm-bindgen)

## Catatan Pengembangan
- Branch utama: `main`
- Branch pengembangan aktif: `dev/rust-core`
- Update terakhir: 2026-12-19
