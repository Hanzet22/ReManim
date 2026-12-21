# @hg-base-org/remanim

Native N-API geometry and animation primitives for ReManim **v1.0.1**.

## Install

```sh
npm install @hg-base-org/remanim
```

## Quick start

```js
const r = require("@hg-base-org/remanim");
console.log(r.version());
console.log(r.lineLength(0,0,0,3,4,0)); // 5
const point = r.cubicBezierPoint(0,0,0, 1,0,0, 1,1,0, 2,1,0, 0.5);
console.log(point, r.smooth(0.5), r.wiggle(0.25, 2));
```

## API

- Geometry: `lineLength`, `circleCurveCount`
- Cubic Bézier: `cubicBezierPoint`, `cubicBezierTangent`
- Rate functions: `linear`, `smooth`, `easeInOut`, `easeOutCubic`, `thereAndBack`, `rushInto`, `rushFrom`, `wiggle`
- Metadata: `version`

Bézier functions accept four control points as twelve numeric coordinates followed by parameter `t`; they return a three-element `[x, y, z]` array.

## Platform support

v1.0.1 currently builds a Linux x64 GNU/glibc native binary. Other operating systems and architectures are not shipped in this version.

## Scope

Rust `Scene`, MathText, raster renderer, video writer, and FFmpeg orchestration remain Rust APIs. They are not exposed through this npm package yet.

License: AGPL-3.0-only.
