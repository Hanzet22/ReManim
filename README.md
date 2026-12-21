# ReManim

Sebuah Port dari Manim (Community Edition) dan ManimGL (Grant Sanderson) menjadi satu kesatuan Untuk Library Rust, NPM, dan JSR.

## Status

Sedang dalam pengembangan awal (skeleton workspace). Lihat `NOTES.md` untuk roadmap.

## Arsitektur

- `remanim-core` — Mobject, VMobject, bezier, rate functions
- `remanim-math` — Math text: LaTeX, KaTeX, MathML
- `remanim-render` — renderer + video writer
- `remanim-scene` — Scene, Animation, self.play()
- `remanim-cli` — binary `remanim`

## Target distribusi

| Target | Mekanisme |
|---|---|
| Rust (crates.io) | core + semua crate |
| NPM | napi-rs binding |
| JSR / Deno | wasm-bindgen binding |
