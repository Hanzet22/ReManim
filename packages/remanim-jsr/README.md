# @hanzet22/remanim

Dependency-free TypeScript geometry, animation, and math-language formatting primitives for ReManim **v1.0.3**.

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

## Math-language bridge (v1.0.3)

Interpreter bahasa matematika (Haskell/J/K/Lean/Pascal/Perl + kompiler
bytecode K/VM) berjalan di **Rust native** — di addon npm (`langEval`,
`jEval`, `kEval`, `kvmDisassemble`, …) atau via CLI `remanim lang|kdis|
langdemo`. JSR menyediakan portabel subset-nya (murni TypeScript):

```ts
import { LANGUAGES, escapeLatex, langValueToLatex, type LangValue } from "@hanzet22/remanim";

LANGUAGES; // ["haskell", "j", "k", "lean", "pascal", "perl"]

// escape karakter khusus LaTeX (mirror bridge::escape_latex)
escapeLatex("50% off"); // "50\\% off"

// format nilai hasil evaluator (mirror bridge::lang_value_to_latex)
const v: LangValue = { kind: "list", value: [
  { kind: "int", value: 1 }, { kind: "int", value: 2 }, { kind: "int", value: 3 },
] };
langValueToLatex(v); // "\\begin{pmatrix} 1 & 2 & 3 \\end{pmatrix}"
```

## API

- Geometry: `lineLength`, `midpoint`, `lerp`, `lerpPoint`, `circleCurveCount`, `arcCurveCount`
- Cubic Bézier: `cubicBezierPoint`, `cubicBezierTangent`, `splitCubicBezier`, `partialCubicBezier`
- Rate functions: `linear`, `smooth`, `easeInOut`, `easeOutCubic`, `thereAndBack`, `rushInto`, `rushFrom`, `wiggle`
- Timing LaggedStart & kamera 3D: `thereAndBackWithPause`, `laggedStartTimes`, `cameraProject`, `cameraDepth`
- Konstanta 3D mobject: `surfaceQuadCount`, `sphereQuadCount`, `torusQuadCount`, `cubeFaceCount`, `spherePoint`, `torusPoint`, `alignCurveCount`
- Struktur math: `latexGlyphCount`, `latexMatrixInfo`, `mathmlMatrixInfo`
- Math-language bridge: `LANGUAGES`, `LangValue`, `escapeLatex`, `langValueToLatex`
- Types: `Point3`, `CubicBezier`, `LangValue`, `LangName`
- Metadata: `VERSION`, `version`

Rust scene orchestration, MathText, raster rendering, video encoding, GPU backends, dan interpreter bahasa matematika tetap Rust APIs.

License: AGPL-3.0-only.
