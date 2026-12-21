# ReManim

ReManim is a Rust-first vector animation engine inspired by Manim Community Edition and ManimGL.

## Registry packages

- npm: [@hg-base-org/remanim](https://www.npmjs.com/package/@hg-base-org/remanim)
- JSR: [@hanzet22/remanim](https://jsr.io/@hanzet22/remanim)
- Rust crates: [crates.io search](https://crates.io/search?q=remanim)

The 1.0.0 packages remain published. This branch prepares the expanded, synchronized **1.0.1** API release; it does not overwrite or republish immutable 1.0.0 artifacts.

## Rust workspace

- **remanim-core** — vector geometry, mobjects, Bézier utilities, rate functions
- **remanim-math** — LaTeX-subset, MathML, and text layout
- **remanim-render** — raster renderer and FFmpeg-backed video writer
- **remanim-scene** — scene graph and animation timeline
- **remanim-cli** — command-line application

```sh
cargo test --workspace
cargo run -p remanim-cli -- version
```

## JavaScript API

The JavaScript packages expose a portable subset of the Rust core; they are not advertised as complete renderer bindings.

| Capability | npm native addon | JSR TypeScript |
|---|---:|---:|
| 3D line distance | Yes | Yes |
| Point interpolation | — | Yes |
| Cubic Bézier point and tangent | Yes | Yes |
| Bézier split and partial curve | — | Yes |
| Circle / arc curve counts | Circle | Circle + arc |
| Easing / rate functions | Yes | Yes |
| Rust Scene / MathText / RasterRenderer / VideoWriter | No | No |

The npm package uses N-API and currently builds Linux x64 GNU/glibc only. JSR is dependency-free TypeScript. Scene orchestration, math text, raster rendering, and video output remain available through the Rust workspace and CLI.

## Install

```sh
npm install @hg-base-org/remanim
```

```sh
deno add jsr:@hanzet22/remanim
```

## License

AGPL-3.0-only. See [LICENSE](LICENSE).
