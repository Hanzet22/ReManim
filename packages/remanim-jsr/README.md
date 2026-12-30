# @hanzet22/remanim

Dependency-free TypeScript geometry, animation, and math-language formatting primitives for ReManim **v1.0.4**.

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

## Konverter LaTeX ↔ MathML + utilitas baru (v1.0.4)

```ts
import { latexToMathml, mathmlToLatex, dashedSegments, squish, runningStart } from "@hanzet22/remanim";

// LaTeX subset -> MathML Presentation (murni TS, mirror remanim_math)
latexToMathml("\\frac{a}{b}");
// "<math><mrow><mfrac><mrow><mi>a</mi></mrow><mrow><mi>b</mi></mrow></mfrac></mrow></math>"

// MathML Presentation -> LaTeX subset
mathmlToLatex("<math><msqrt><mi>x</mi></msqrt></math>"); // "\\sqrt{x}"

// geometri garis putus-putus (padanan DashedLine)
dashedSegments([0,0,0], [10,0,0], 2, 1); // pasangan [start,end] tiap dash

// rate functions lanjutan (padanan squish_rate_func / running_start)
squish(smooth, 0.3, 0.7)(0.5); // smooth pada rentang [0.3, 0.7]
runningStart(0.5);

// warna Manim (palet CE penuh + interpolasi)
import { MANIM_COLORS, interpolateColor, colorGradient } from "@hanzet22/remanim";
interpolateColor("#000000", "#FFFFFF", 0.5); // "#808080"
colorGradient(["#3B82F6", "#EF4444"], 5);    // 5 warna merata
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
- Konverter math (v1.0.4): `latexToMathml`, `mathmlToLatex`, `LATEX_SYMBOLS`
- Geometri dashed & rate lanjutan (v1.0.4): `dashedSegments`, `squish`, `runningStart`
- Warna Manim (v1.0.4): `MANIM_COLORS`, `hexToRgb`, `rgbToHex`, `interpolateColor`, `colorGradient`, `colorByName`, `ManimColor`
- Math-language bridge: `LANGUAGES`, `LangValue`, `escapeLatex`, `langValueToLatex`
- Types: `Point3`, `CubicBezier`, `LangValue`, `LangName`
- Metadata: `VERSION`, `version`

Rust scene orchestration, MathText, raster rendering, video encoding, GPU backends, dan interpreter bahasa matematika tetap Rust APIs.

License: AGPL-3.0-only.
