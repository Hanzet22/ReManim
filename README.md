# ReManim

ReManim is a Rust-first vector animation engine inspired by Manim Community Edition and ManimGL (Grant Sanderson / 3Blue1Brown).

## Registry packages

- npm: [@hg-base-org/remanim](https://www.npmjs.com/package/@hg-base-org/remanim)
- JSR: [@hanzet22/remanim](https://jsr.io/@hanzet22/remanim)
- Rust crates: [crates.io search](https://crates.io/search?q=remanim)

**v1.0.3** ships the expanded, synchronized API across all three registries
(1.0.0/1.0.1 are immutable on npm, so the synchronized expanded releases are
numbered 1.0.2 and 1.0.3). New in 1.0.3 — see [docs/COVERAGE.md](docs/COVERAGE.md)
for the full feature-parity matrix against ManimCE & ManimGL:

- **GPU rendering, headless** (`remanim-gpu`): OpenGL (EGL + glow) and Vulkan
  (ash, runtime-loaded) offscreen backends with device probe, FBO render and
  RGBA readback — automatic CPU fallback when no GPU is present (CI stays green).
- **Math programs** (`remanim-prog`): run Haskell, J, Lean, Pascal, Perl and
  **K** — the K evaluator ("kmini": lexer → parser → bytecode compiler → stack
  VM) is embedded pure Rust and needs no external binary.
- **Photo & video**: quality presets `-ql/-qm/-qh/-qk` (up to 4K UHD),
  transparent-background PNG (2D + 3D), JPEG, GIF (palettegen/paletteuse),
  single-frame `photo` and raw `frames` output.
- Still from 1.0.2 — see below and the 1.0.2 notes in
  [docs/COVERAGE.md](docs/COVERAGE.md): 3D system, morphing, advanced
  animations, math stack, custom fonts, coverage tooling.

## Rust workspace

- **remanim-core** — vector geometry, mobjects, Bézier utilities, rate functions, 3D system
- **remanim-math** — LaTeX-subset, KaTeX errors, MathML, matrices, align environments, text layout, font API, external LaTeX
- **remanim-render** — raster renderer (2D + 3D projection), quality presets, photo (PNG/JPEG), GIF, FFmpeg-backed video writer
- **remanim-scene** — scene graph, windowed animation timeline, morph engine
- **remanim-gpu** — headless GPU backends (OpenGL via EGL+glow, Vulkan via ash), device probe, auto CPU fallback (`dispatch::resolve`)
- **remanim-prog** — math-program bridges: Haskell, J, K (embedded "kmini"), Lean, Pascal, Perl; results as VMobject scenes
- **remanim-cli** — command-line application

```sh
cargo test --workspace
cargo run -p remanim-cli -- version
cargo run -p remanim-cli -- 3d            # render scene 3D (axes + sphere + cube)
cargo run -p remanim-cli -- orbit out.mp4 # kamera orbit mengelilingi sphere
cargo run -p remanim-cli -- morph out.mp4 # morph rectangle -> circle (3s)
cargo run -p remanim-cli -- matrix        # demo matriks/cases/determinan
cargo run -p remanim-cli -- font "DejaVu Sans" "Halo"
cargo run -p remanim-cli -- gpu-probe     # deteksi backend GPU (OpenGL/Vulkan)
cargo run -p remanim-cli -- demo-gpu out.png  # render lewat GPU (fallback CPU otomatis)
cargo run -p remanim-cli -- photo out.png     # foto 1 frame (PNG/JPEG)
cargo run -p remanim-cli -- frames out-dir    # urutan frame PNG mentah
cargo run -p remanim-cli -- gif out.gif       # animasi -> GIF
cargo run -p remanim-cli -- prog --list       # status 6 bahasa program matematika
cargo run -p remanim-cli -- prog k '@progs/demo.k' out.png  # evaluasi K -> scene
cargo run -p remanim-cli -- align             # demo environment align/aligned LaTeX
```

## GPU rendering (OpenGL & Vulkan, headless)

`remanim-gpu` brings ManimGL-style GPU rasterization to ReManim **without a
window**: both backends render offscreen (EGL surfaceless for OpenGL, headless
instance + device for Vulkan), fill polygons as triangle fans and strokes as
line strips, then read the framebuffer back as RGBA8 (`GpuFrame`) which drops
straight into the existing PNG/MP4 pipeline via `GpuFrame::to_pixmap()`.

- `dispatch::resolve(BackendChoice::Auto)` picks OpenGL first, then Vulkan,
  and silently falls back to the CPU rasterizer (tiny-skia) when no GPU is
  available — the same code path runs on CI runners and laptop CPUs.
- `probe_all()` (CLI `gpu-probe`) lists detected devices (vendor, device
  name, driver version) without panicking on machines without ICD/EGL.
- The Vulkan graphics pipeline is scaffolded (embedded SPIR-V, clear +
  readback verified); full geometry `render_frame` on Vulkan lands in the
  next phase (see docs/COVERAGE.md, "Vulkan pipeline geometri penuh").
- Interactive real-time windows remain out of scope (see Exclusions).

## Program matematika

`remanim-prog` runs small math programs in 6 languages and turns the result
into a VMobject scene (CLI `prog <lang> <src|@file> [out.png]`, sample files
in `progs/`):

| Bahasa | Tool | Catatan |
|---|---|---|
| Haskell | `runghc` / `ghc -e` | skip-able bila GHC tak terpasang |
| J | `jconsole` | skip-able |
| **K** | embedded **kmini** | murni Rust — lexer → parser → compiler bytecode → VM stack, evaluasi kanan-ke-kiri, adverb each/fold/scan, tanpa binary eksternal |
| Lean | `lean --run` | skip-able |
| Pascal | `fpc` | compile + run |
| Perl | `perl` | eksekusi langsung |

`remanim prog --list` reports `lang:available` for all six; the embedded K
evaluator is also exposed to JavaScript via the npm addon (`kEvalStr`):

```sh
cargo run -p remanim-cli -- prog k '@progs/demo.k' out.png
cargo run -p remanim-cli -- prog perl 'print 2+2*3' out.png
```

## Photo & video

`remanim-render` now covers the ManimCE quality presets and more output
formats:

- **Quality presets**: `QualityPreset{Low,Medium,High,Ultra}` — CLI alias
  `-ql` (854×480@15), `-qm` (1280×720@30), `-qh` (1920×1080@60, default),
  `-qk` (3840×2160@60, `FrameSize::uhd()`).
- **Photo**: `PhotoRenderer`/`PhotoOptions` renders one frame to PNG or JPEG
  (CLI `photo`).
- **Transparent background**: `RasterRenderer::without_background()` for both
  2D and 3D — PNG with alpha for compositing.
- **GIF**: `VideoFormat::{Mp4,Gif}` + `encode_png_frames_format` — two-pass
  palettegen/paletteuse (better colors than single-palette GIFs).
- **Frame sequence**: `write_frame_sequence` for raw PNG frames (CLI `frames`).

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
| `gpuBackendNames` / `gpuProbeCount` (GPU headless probe) | Yes | `GPU_BACKENDS` list + `GpuDeviceSummary` shape (no real probe) |
| `kEvalStr` (K embedded "kmini") | Yes | No (see `K_EVAL_NOTE` — native/CLI only) |
| `progLangs` (math-program availability) | Yes | No |
| `qualityPresetFrameSize` / `qualityPresetFps` (`-ql..-qk`) | — | Yes |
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
