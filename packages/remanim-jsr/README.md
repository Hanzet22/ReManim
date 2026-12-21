# @hanzet22/remanim

Dependency-free TypeScript geometry and animation primitives for ReManim. See the repository [API overview](https://github.com/Hanzet22/ReManim#javascript-api-scope).

```ts
import { cubicBezierPoint, smooth, wiggle } from "@hanzet22/remanim";
const point = cubicBezierPoint({p0:[0,0,0],p1:[1,0,0],p2:[1,1,0],p3:[2,1,0]}, 0.5);
console.log(point, smooth(0.5), wiggle(0.25, 2));
```

The JSR surface does not currently include Rust scene orchestration, MathText, raster rendering, or video encoding.
