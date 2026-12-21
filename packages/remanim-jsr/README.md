# @hanzet22/remanim
Portable TypeScript geometry helpers for ReManim v1.0.0.
```ts
import { version, lineLength, circleCurveCount } from "@hanzet22/remanim";
console.log(version());
console.log(lineLength(0, 0, 0, 3, 4, 0));
console.log(circleCurveCount(1));
```
This initial JSR surface mirrors the small geometry API in the native Node.js binding. It is TypeScript, not wasm-bindgen, and does not expose the full Rust scene, math, or renderer APIs.
