# @hg-base-org/remanim

Native N-API geometry and animation primitives for ReManim. Version 1.0.0 ships a Linux x64 GNU/glibc binary.

```js
const r = require("@hg-base-org/remanim");
console.log(r.version());
console.log(r.lineLength(0,0,0,3,4,0));
console.log(r.smooth(0.5));
console.log(r.cubicBezierPoint(0,0,0, 1,0,0, 1,1,0, 2,1,0, 0.5));
```

Exports: version, lineLength, circleCurveCount, cubicBezierPoint, cubicBezierTangent, linear, smooth, easeInOut, easeOutCubic, thereAndBack, rushInto, rushFrom, wiggle.

This package does not yet expose Rust scene, math-text, raster-rendering, or video-writing APIs. Other platforms are not included in v1.0.0.
