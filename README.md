# ReManim

ReManim is a Rust-first vector animation engine inspired by Manim Community Edition and ManimGL (Grant Sanderson / 3Blue1Brown).

## Registry packages

- npm: [@hg-base-org/remanim](https://www.npmjs.com/package/@hg-base-org/remanim)
- JSR: [@hanzet22/remanim](https://jsr.io/@hanzet22/remanim)
- Rust crates: [crates.io search](https://crates.io/search?q=remanim)

**v1.0.5** ships the synchronized API across all three registries
(1.0.0–1.0.4 are immutable on npm). New in 1.0.5 — see
[docs/COVERAGE.md](docs/COVERAGE.md) for the full feature-parity matrix
against ManimCE & ManimGL:

- **Core**: `VectorField` (port of ManimCE `ArrowVectorField` — grid
  sampling, clamped `length_func`, per-arrow color gradient, builder API).
- **Math mobjects**: `Table` / `MathTable` (TextRenderer/MathTex cells,
  column alignment, internal + optional outer grid lines, highlight
  accessors) and `\genfrac` (incl. barless rule-0 stacks), extensible
  arrows `\xrightarrow`/`\xleftarrow` (full optional-argument grammar).
- **MathML fidelity**: `mfrac@linethickness` (barless stacks),
  `mspace` dimensional widths (em/ex/px/pt/cm/mm/in + named spaces),
  `mtable@columnalign/rowalign`, plus a systematic LaTeX↔MathML
  round-trip suite (binom/delimiter/brace/boxed collapse — matrices,
  binom, aligned, over/underbrace now round-trip exactly).
- **Scene**: `ChangingDecimal` / `ChangeDecimalToValue` (tracker-driven
  number animations with pluggable content providers),
  `lagged_start_map`, and 3D camera animation — `animate_camera`,
  `turntable_spin`, `CameraParams::tween` (shortest-arc theta, phi
  clamp), `CameraTracker`.
- **Languages**: Haskell full fixity ladder + operator sections +
  composition (`(.)`/`($)`/`(&)`, `flip`/`const`/`curry`/`uncurry`/
  `until`/`zipWith3`); J appose `&:` atop `@:`, identity verbs `[ ]`
  inside trains.
- **npm**: CI now builds binary artifacts for macOS (aarch64/x64),
  Windows x64 and Linux musl on every tag (the published package stays
  Linux x64 glibc via staged publishing).

New in 1.0.4 (previous release):

- **GPU backends matured (feature-gated)**: `GlConfig` (MSAA with
  sample clamping, straight/premultiplied alpha, mesh batching) and the
  alpha-blending fix (`glBlendFuncSeparate` — identical semantics on both
  backends); Vulkan device ranking (discrete-first), opt-in validation
  layers (`REMANIM_VK_VALIDATION=1`), two-attachment MSAA, frame API split
  (`begin_frame/draw_meshes/end_frame`), process-global SPIR-V cache.
- **Rendering/export**: supersampling AA (`RasterRenderer::with_ssaa`),
  **APNG** output (`apng_bytes`/`save_apng`), `jpeg_quality` + photo
  `scale`, `Quality::preset()` → x264/x265 preset, `RenderConfig.gop_size`,
  `container_from_path`.
- **Math-language interpreters matured**: Haskell list comprehensions +
  `where` + 16 new builtins; J rank-2 matrices + `$. #. #: |: ;` + `\`
  scan/infix; K six new opcodes (`Take/Drop/Reshape/Decode/Bits/Not`) +
  EachLeft/EachRight + eval↔VM parity table (50 programs); Lean `Int`
  arithmetic + `decide`/`rfl`; Pascal `case..of`; Perl ternary + `substr`.
- **Math stack**: LaTeX symbol table 184 → **337 commands** (+`\boxed`,
  `\mathcal`, `\pmod`, KaTeX `UnknownEnvironment`/`UnmatchedLeftRight`
  error kinds, `MathTex::from_lines`), real MathML `munder` below-layout,
  full `mathvariant` Unicode tables, 225 named entities, `scriptlevel`/
  `displaystyle`, five `menclose` notations.
- **Core**: full ManimCE palette (A–E families + aliases) with
  `color_gradient`/`color_by_name`, `dashed_line`/`dashed_vmobject`,
  `dot`, `arc_between_points`, `curved_arrow`/`curved_double_arrow`,
  `NumberLine::get_tick_marks/get_tick_labels`, `ValueTracker` aliases.
- **JS packages**: npm addon +`latexToMathml`/`mathmlToLatex`/`validateKatex`;
  JSR pure-TS **LaTeX↔MathML converters** (`LATEX_SYMBOLS` — 341 commands,
  auto-synced from the Rust table), full **Manim color palette**
  (`MANIM_COLORS`, `interpolateColor`, `colorGradient`), `dashedSegments`,
  `squish`/`runningStart`.

New in 1.0.3 (previous release):

- **GPU render (feature-gated)**: `remanim-render::gpu` — headless offscreen
  OpenGL (`glow`, feature `opengl`) and Vulkan (`ash` + SPIR-V via `naga`,
  feature `vulkan`) backends, `probe_vulkan()/probe_opengl()` runtime
  capability probing, `mesh_from_vmobject`, `SoftwareGpuFallback`, and
  `GpuFrame::to_png_bytes`. Non-default features; CPU raster stays default.
- **Photo / video export**: `PhotoExporter` (transparent PNG + JPEG),
  `RenderConfig{width, height, fps, quality, container}` with
  `Quality{Low..Ultra}` and `Container{Mp4, WebM, Gif, PngSeq}`,
  `VideoWriter::with_config`, `encode_with_callback`, `encode_png_sequence`,
  `probe_ffmpeg`.
- **Math-language interpreters** (crate `remanim-lang`): Haskell, J, K,
  Lean, Pascal, Perl evaluators behind the `LangEval` contract, a K bytecode
  compiler + stack VM (`kvm::{compile, KBytecode, Kvm::run, disassemble}`),
  and a LaTeX bridge (`lang_value_to_latex`, `lang_summary`,
  `lang_eval_to_latex`). Exposed natively in the npm addon
  (`langEval`, `jEval`, `kEval`, `kvmDisassemble`, …); JSR ships the
  formatting subset (`escapeLatex`, `langValueToLatex`, `LangValue`).
- **Math stack**: `align`/`equation` environments, `\dfrac`/`\tfrac`,
  `\overbrace`/`\underbrace`, `\operatorname` + font variants,
  `\overset`/`\underset`/`\substack`, limits (`\lim`, `\sum`), primes,
  `\neq`, new KaTeX error kinds + `validate_katex`, MathML
  `mstyle/merror/menclose/munderover` and the **`latex_to_mathml()` /
  `mathml_to_latex()`** converters, escape commands (`\% \& \_ \# \{ \}`
  `\texttt` `\textbackslash` …).
- **Core / scene**: Manim color constants (`BLUE_C` …, `interpolate_color`),
  new mobjects (arrow, brace, ellipse, annulus, sector, star, regular
  polygon, angle), `NumberLine`/`Axes` (c2p/p2c/plot), `parametric_function`,
  `simpson_integral`, `ValueTracker` + updater system, new animations
  (`GrowFromCenter`, `SpinInFromNothing`, `FadeTransform`, `ApplyMatrix`,
  `MoveAlongPath`, `WiggleOutThenIn`, `MoveCamera`), `SceneCamera`,
  `play_with`/`wait`/`clear`.

## Rust workspace

- **remanim-core** — vector geometry, mobjects, Bézier utilities, rate functions, 3D system
- **remanim-math** — LaTeX-subset, KaTeX errors, MathML, matrices, text layout, font API, external LaTeX, MathML↔LaTeX converters
- **remanim-render** — raster renderer (2D + 3D projection), FFmpeg-backed video writer, photo exporter, GPU backends (feature-gated)
- **remanim-scene** — scene graph, windowed animation timeline, morph engine, updaters
- **remanim-lang** — math-language interpreters (Haskell/J/K/Lean/Pascal/Perl) + K compiler/VM
- **remanim-cli** — command-line application

```sh
cargo test --workspace
cargo run -p remanim-cli -- version
cargo run -p remanim-cli -- 3d            # render scene 3D (axes + sphere + cube)
cargo run -p remanim-cli -- orbit out.mp4 # kamera orbit mengelilingi sphere
cargo run -p remanim-cli -- morph out.mp4 # morph rectangle -> circle (3s)
cargo run -p remanim-cli -- matrix        # demo matriks/cases/determinan
cargo run -p remanim-cli -- font "DejaVu Sans" "Halo"
cargo run -p remanim-cli -- lang j "+/ 1 2 3"    # evaluator bahasa matematika
cargo run -p remanim-cli -- lang k --latex "{x*x}' 1 2 3"  # hasil -> LaTeX
cargo run -p remanim-cli -- kdis "{x+y}[3;4]"    # listing bytecode K
cargo run -p remanim-cli -- langdemo out.png     # demo visual hasil beberapa bahasa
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
| LaTeX ↔ MathML converters | Yes (`latexToMathml`/`mathmlToLatex`, native) | Yes (pure TS, `LATEX_SYMBOLS` 341 commands) |
| KaTeX validation (`validateKatex`) | Yes | — |
| Manim color palette | — | Yes (`MANIM_COLORS`, `interpolateColor`, `colorGradient`) |
| Dashed-line segments / `squish` / `runningStart` | — | Yes |
| Math-language evaluators (`langEval`, `jEval`, `kEval`, …) | Yes (native `remanim-lang`) | Formatting only (`escapeLatex`, `langValueToLatex`, `LANGUAGES`, `LangValue`) |
| K bytecode introspection (`kvmDisassemble`, `kvmOpCount`) | Yes | — |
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
