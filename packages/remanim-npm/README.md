# @hg-base-org/remanim

Native N-API geometry, animation, and math-language primitives for ReManim **v1.0.4**.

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

## Math-language interpreters

Baru di v1.0.3: addon membawa interpreter bahasa matematika dari crate Rust
`remanim-lang` (native, tanpa dependency eksternal). Hasil evaluasi berupa
`Display` `LangValue` (Int/Real/Bool/Str/List/Matrix/Unit/Func); bahasa tidak
dikenal / error evaluasi melempar `Error` dengan pesan interpreter.

```js
r.langLanguages();            // ["haskell", "j", "k", "lean", "pascal", "perl"]
r.langEval("j", "+/ 1 2 3");  // "6"
r.langEval("j", "1 2 3");     // "[1 2 3]"  (Display List)
r.jEval("+/ 1 2 3");          // "6"   (wrapper tipis per bahasa)
r.kEval("{x*y}[3;4]");        // "12"  (K dievaluasi lewat kompiler bytecode + VM)
r.haskellEval("1 + 2");       // "3"
r.leanEval("#eval 2 + 2");    // "4"
r.pascalEval("begin write(2 + 3); end."); // "5"
r.perlEval("1.5 + 1");        // "2.5"

// Bridge ke LaTeX untuk MathTex:
r.langEvalLatex("j", "1 2 3");   // "\\begin{pmatrix} 1 & 2 & 3 \\end{pmatrix}"
r.langEvalSummary("pascal", "begin write(2 + 3); end."); // "pascal: 5"

// Introspeksi bytecode K (kompilator + disassembler kvm):
r.kvmDisassemble("a: 5\nf: {x*a}\nf 3"); // listing per-op (PushConst/StoreName/...)
r.kvmOpCount("1+2*3");                   // jumlah instruksi bytecode
```

## LaTeX ↔ MathML converters + KaTeX validation

Baru di v1.0.4: konverter dua arah LaTeX ↔ MathML dan validasi gaya-KaTeX
langsung dari addon (native `remanim-math`):

```js
r.latexToMathml("\\frac{a}{b}");
// "<math><mrow><mfrac>...</mfrac></mrow></math>"
r.mathmlToLatex("<math><msqrt><mi>x</mi></msqrt></math>"); // "\\sqrt{x}"
r.validateKatex("x^2 + 1");        // ok
r.validateKatex("\\bogus");        // throws Error (saran Levenshtein disertakan)
```

## API

- Geometry: `lineLength`, `circleCurveCount`
- Cubic Bézier: `cubicBezierPoint`, `cubicBezierTangent`
- Rate functions: `linear`, `smooth`, `easeInOut`, `easeOutCubic`, `thereAndBack`, `rushInto`, `rushFrom`, `wiggle`
- Timing LaggedStart & kamera 3D: `thereAndBackWithPause`, `laggedStartTimes`, `cameraProject`, `cameraDepth`
- Konstanta 3D mobject: `surfaceQuadCount`, `sphereQuadCount`, `torusQuadCount`, `cubeFaceCount`, `alignCurveCount`
- Struktur math: `latexGlyphCount`, `mathmlGlyphCount`, `latexMatrixInfo`
- Math-language interpreters: `langLanguages`, `langEval`, `langEvalLatex`, `langEvalSummary`, `haskellEval`, `jEval`, `kEval`, `leanEval`, `pascalEval`, `perlEval`, `kvmDisassemble`, `kvmOpCount`
- Konverter math & validasi (v1.0.4): `latexToMathml`, `mathmlToLatex`, `validateKatex`
- Metadata: `version`

Bézier functions accept four control points as twelve numeric coordinates followed by parameter `t`; they return a three-element `[x, y, z]` array.

## Platform support

The published package ships a Linux x64 GNU/glibc native binary. Since
v1.0.5, CI additionally builds **binary artifacts** for macOS (aarch64 +
x64), Windows x64, and Linux x64 musl on every tag/workflow-dispatch (see
the `build-artifacts` matrix in `.github/workflows/publish-npm.yml`) —
grab them from the workflow run artifacts. Publishing those platforms as
installable optionalDependencies is planned for a later release; until
then, macOS/Windows users can build from source (`cargo build --release
-p remanim-node`) or download the matching artifact.

## Scope

Rust `Scene`, MathText, raster renderer, video writer (`RenderConfig`/`Container`), `PhotoExporter`, GPU backends (`remanim-render::gpu`, feature-gated), and FFmpeg orchestration remain Rust APIs. They are not exposed through this npm package yet — the addon ships the portable subset only.

License: AGPL-3.0-only.
