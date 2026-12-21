# ReManim JavaScript packages

ReManim is a Rust-first vector animation engine inspired by Manim Community Edition and ManimGL.

## Published packages

- npm: [@hg-base-org/remanim](https://www.npmjs.com/package/@hg-base-org/remanim)
- JSR: [@hanzet22/remanim](https://jsr.io/@hanzet22/remanim)
- Rust: [crates.io workspace crates](https://crates.io/search?q=remanim)

## JavaScript API scope

The v1.0.0 JavaScript packages expose portable geometry and animation primitives: 3D distance, interpolation, cubic Bézier evaluation/tangent/splitting, circle/arc curve counts, and easing/rate functions. The npm package uses a native N-API addon; the JSR package is dependency-free TypeScript.

**Important:** JavaScript packages do not yet expose Rust Scene, MathText, RasterRenderer, VideoWriter, or FFmpeg rendering. Use the Rust crates and CLI for those capabilities. The npm 1.0.0 native binary is Linux x64 GNU/glibc only; other platforms are not currently shipped.

## Install

```sh
npm install @hg-base-org/remanim
```

```sh
deno add jsr:@hanzet22/remanim
```

## npm example

```js
const r = require("@hg-base-org/remanim");
const p = r.cubicBezierPoint(
  0,0,0, 1,0,0, 1,1,0, 2,1,0, 0.5
);
console.log(p, r.smooth(0.5), r.wiggle(0.25, 2));
```

## JSR example

```ts
import { lineLength, cubicBezierPoint, smooth } from "@hanzet22/remanim";
const length = lineLength(0,0,0,3,4,0);
const point = cubicBezierPoint({
  p0:[0,0,0], p1:[1,0,0], p2:[1,1,0], p3:[2,1,0]
}, 0.5);
console.log(length, point, smooth(0.5));
```

## Rust workspace

- `remanim-core`: vector geometry, mobjects, Bézier utilities, rate functions
- `remanim-math`: LaTeX-subset, MathML, and text layout
- `remanim-render`: raster renderer and FFmpeg-backed video writer
- `remanim-scene`: scene graph and animation timeline
- `remanim-cli`: command-line application

## License

AGPL-3.0-only. See [LICENSE](LICENSE).
