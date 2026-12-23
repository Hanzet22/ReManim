# ReManim

ReManim is a Rust-first vector animation engine inspired by Manim Community Edition and ManimGL (Grant Sanderson / 3Blue1Brown).

## Registry packages

- npm: [@hg-base-org/remanim](https://www.npmjs.com/package/@hg-base-org/remanim)
- JSR: [@hanzet22/remanim](https://jsr.io/@hanzet22/remanim)
- Rust crates: [crates.io search](https://crates.io/search?q=remanim)

**v1.0.2** ships the expanded, synchronized API across all three registries
(1.0.0/1.0.1 are immutable on npm, so the synchronized expanded release is
numbered 1.0.2). New in 1.0.2 — see [docs/COVERAGE.md](docs/COVERAGE.md) for
the full feature-parity matrix against ManimCE & ManimGL:

- **3D system**: orbit camera (theta/phi/zoom/pan, ortho + perspective),
  `ThreeDAxes`, parametric `Surface`, `Sphere`, `Torus`, `Cube`/`Box`,
  `Prism`, `Dot3D`, `Line3D`/`Arrow3D`, flat shading, painter's depth sort.
- **Morphing**: `TransformMatchingTex`, `TransformMatchingShapes`,
  `ReplacementTransform`, `TransformFromCopy`, `CrossFade`, `MoveToTarget`,
  `Restore` — with a timeline that fixes not-started animations touching state.
- **Animations**: `Write`, `Unwrite`, `DrawBorderThenFill`, `Indicate`,
  `Flash`, `FocusOn`, `Circumscribe`, `ApplyWave`, `Rotate`, `ScaleInPlace`,
  `Shift`, plus `AnimationGroup` / `Succession` / `LaggedStart` (`lag_ratio`).
- **Math stack**: matrix environments (`matrix/pmatrix/bmatrix/Bmatrix/
  vmatrix/cases/array`), `\sqrt[n]`, accents, `\mathbb`, 150+ symbols,
  MathML `mtable/mroot/mover/…`, KaTeX-style structured errors with command
  suggestions, and an optional external LaTeX pipeline (`latex` + `dvipng`).
- **Custom fonts**: `FontSpec` (`font=` name-or-path, weight, slant),
  `FontManager` cache, `FontStack` fallback chain (spec → system default →
  builtin geometric → tofu), `font_size` and `line_spacing` params.
- **Coverage tooling**: `cargo-llvm-cov` CI job + the parity matrix in
  [docs/COVERAGE.md](docs/COVERAGE.md) (including explicit exclusions).

## Rust workspace

- **remanim-core** — vector geometry, mobjects, Bézier utilities, rate functions, 3D system
- **remanim-math** — LaTeX-subset, KaTeX errors, MathML, matrices, text layout, font API, external LaTeX
- **remanim-render** — raster renderer (2D + 3D projection) and FFmpeg-backed video writer
- **remanim-scene** — scene graph, windowed animation timeline, morph engine
- **remanim-cli** — command-line application

```sh
cargo test --workspace
cargo run -p remanim-cli -- version
cargo run -p remanim-cli -- 3d            # render scene 3D (axes + sphere + cube)
cargo run -p remanim-cli -- orbit out.mp4 # kamera orbit mengelilingi sphere
cargo run -p remanim-cli -- morph out.mp4 # morph rectangle -> circle (3s)
cargo run -p remanim-cli -- matrix        # demo matriks/cases/determinan
cargo run -p remanim-cli -- font "DejaVu Sans" "Halo"
```

## JavaScript API

The JavaScript packages expose a portable subset of the Rust core; they are
not advertised as complete renderer bindings. npm uses the native N-API addon
(builds Linux x64 GNU/glibc); JSR is dependency-free TypeScript with the same
portable surface plus pure-TS 3D/structure helpers.

| Capability | npm native addon | JSR TypeScript |
|---|---:|---:|
| 3D line distance | Yes | Yes |
| Point interpolation | — | Yes |
| Cubic Bézier point and tangent | Yes | Yes |
| Bézier split and partial curve | — | Yes |
| Circle / arc curve counts | Circle | Circle + arc |
| Easing / rate functions | Yes | Yes |
| `thereAndBackWithPause` | Yes | Yes |
| `laggedStartTimes` (LaggedStart timing) | Yes | Yes |
| `cameraProject` / `cameraDepth` (3D orbit) | Yes | Yes |
| 3D mobject constants (surface/sphere/torus/cube) | Yes | Yes (+ `spherePoint`/`torusPoint`) |
| `alignCurveCount` (morph helper) | Yes | Yes |
| `latexGlyphCount` / `mathmlGlyphCount` | Yes | `latexGlyphCount` |
| `latexMatrixInfo` / `mathmlMatrixInfo` | `latexMatrixInfo` | Both |
| Rust Scene / MathText / RasterRenderer / VideoWriter / FontStack | No | No |

## Install

```sh
npm install @hg-base-org/remanim
```

```sh
deno add jsr:@hanzet22/remanim
```

## Coverage

Feature parity against ManimCE & ManimGL — including what is ported, what is
partial, and what is deliberately excluded — is tracked in
[docs/COVERAGE.md](docs/COVERAGE.md). CI runs `cargo-llvm-cov` on every PR
(see `.github/workflows/coverage.yml`).

## License

AGPL-3.0-only. See [LICENSE](LICENSE).
