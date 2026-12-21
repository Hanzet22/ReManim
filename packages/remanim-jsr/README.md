# @hanzet22/remanim

Dependency-free TypeScript geometry and animation primitives for ReManim **v1.0.1**.

## Install

```sh
deno add jsr:@hanzet22/remanim
```

## Quick start

```ts
import { cubicBezierPoint, lineLength, smooth, wiggle } from "@hanzet22/remanim";
const distance = lineLength(0,0,0,3,4,0);
const point = cubicBezierPoint({
  p0:[0,0,0], p1:[1,0,0], p2:[1,1,0], p3:[2,1,0]
}, 0.5);
console.log(distance, point, smooth(0.5), wiggle(0.25,2));
```

## API

- Geometry: `lineLength`, `midpoint`, `lerp`, `lerpPoint`, `circleCurveCount`, `arcCurveCount`
- Cubic Bézier: `cubicBezierPoint`, `cubicBezierTangent`, `splitCubicBezier`, `partialCubicBezier`
- Rate functions: `linear`, `smooth`, `easeInOut`, `easeOutCubic`, `thereAndBack`, `rushInto`, `rushFrom`, `wiggle`
- Types: `Point3`, `CubicBezier`
- Metadata: `VERSION`, `version`

Rust scene orchestration, MathText, raster rendering, and video encoding remain Rust APIs.

License: AGPL-3.0-only.
