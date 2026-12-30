/**
 * Test suite JSR package — dependency-free dan berjalan di dua runtime:
 * - Deno: `deno test` (Deno.test asli)
 * - Node: `node --experimental-strip-types tests/mod_test.ts`
 *   (helper asersi inline menggantikan jsr:@std/assert; `Deno.test`
 *   di-shim lalu test dijalankan sekuensial di akhir file)
 */
import {
  VERSION, version, lineLength, midpoint, lerp, lerpPoint,
  circleCurveCount, arcCurveCount, cubicBezierPoint, cubicBezierTangent,
  splitCubicBezier, partialCubicBezier, smooth, easeInOut, thereAndBack, wiggle,
  thereAndBackWithPause, laggedStartTimes,
  cameraProject, cameraDepth,
  surfaceQuadCount, sphereQuadCount, torusQuadCount, cubeFaceCount,
  spherePoint, torusPoint, alignCurveCount,
  latexGlyphCount, latexMatrixInfo, mathmlMatrixInfo,
  LANGUAGES, escapeLatex, langValueToLatex,
  squish, runningStart, dashedSegments, latexToMathml, mathmlToLatex, LATEX_SYMBOLS,
  MANIM_COLORS, hexToRgb, rgbToHex, interpolateColor, colorGradient, colorByName,
} from "../mod.ts";

// ---- helper asersi minimal (paritas jsr:@std/assert yang dipakai di sini) ----
function deepEq(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a === "number" && typeof b === "number") {
    return Number.isNaN(a) && Number.isNaN(b);
  }
  if (Array.isArray(a) && Array.isArray(b)) {
    return a.length === b.length && a.every((v, i) => deepEq(v, b[i]));
  }
  if (a !== null && b !== null && typeof a === "object" && typeof b === "object") {
    const ka = Object.keys(a as Record<string, unknown>);
    const kb = Object.keys(b as Record<string, unknown>);
    return ka.length === kb.length &&
      ka.every((k) => deepEq((a as Record<string, unknown>)[k], (b as Record<string, unknown>)[k]));
  }
  return false;
}
function assertEquals(actual: unknown, expected: unknown, msg = ""): void {
  if (!deepEq(actual, expected)) {
    throw new Error(
      `${msg || "assertEquals gagal"}: actual=${JSON.stringify(actual)} expected=${JSON.stringify(expected)}`,
    );
  }
}
function assertAlmostEquals(actual: number, expected: number, tolerance = 1e-7): void {
  if (!(Math.abs(actual - expected) <= tolerance)) {
    throw new Error(`assertAlmostEquals gagal: actual=${actual} expected=${expected} tol=${tolerance}`);
  }
}
function assertThrows(fn: () => unknown, ErrorClass?: new (...args: any[]) => Error): void {
  let threw = false;
  let caught: unknown;
  try {
    fn();
  } catch (e) {
    threw = true;
    caught = e;
  }
  if (!threw) throw new Error("assertThrows gagal: fungsi tidak melempar error");
  if (ErrorClass && !(caught instanceof ErrorClass)) {
    throw new Error(`assertThrows gagal: error bukan ${ErrorClass.name}`);
  }
}

// ---- shim Deno.test untuk Node (di Deno asli, registry bawaan dipakai) ----
const shimmed: Array<[string, () => void]> = [];
const g = globalThis as { Deno?: { test: (name: string, fn: () => void) => void } };
if (!g.Deno) {
  g.Deno = { test: (name, fn) => shimmed.push([name, fn]) };
}

Deno.test("package version and geometry", () => {
  assertEquals(VERSION, "1.0.4");
  assertEquals(version(), VERSION);
  assertEquals(lineLength(0,0,0,3,4,0), 5);
  assertEquals(midpoint([0,0,0],[2,4,6]), [1,2,3]);
  assertEquals(lerp(2,6,0.5), 4);
  assertEquals(lerpPoint([0,0,0],[2,4,6],0.5), [1,2,3]);
});
const curve = {p0:[0,0,0] as const,p1:[1,0,0] as const,p2:[1,1,0] as const,p3:[2,1,0] as const};
Deno.test("Bezier evaluation and subdivision", () => {
  assertEquals(cubicBezierPoint(curve,0), curve.p0);
  assertEquals(cubicBezierPoint(curve,1), curve.p3);
  assertEquals(cubicBezierPoint(curve,0.5), [1,0.5,0]);
  assertEquals(cubicBezierTangent(curve,0.5), [1.5,1.5,0]);
  const [left,right] = splitCubicBezier(curve,0.5);
  assertEquals(left.p3,right.p0);
  assertEquals(partialCubicBezier(curve,0,1),curve);
  const pointAtHalf = cubicBezierPoint(curve, 0.5);
  const zeroLength = partialCubicBezier(curve,0.5,0.5);
  assertEquals(zeroLength.p0, pointAtHalf);
  assertEquals(zeroLength.p3, pointAtHalf);
});
Deno.test("curve counts and rate functions", () => {
  assertEquals(circleCurveCount(2.5), 8);
  assertEquals(arcCurveCount(Math.PI/2), 1);
  assertEquals(arcCurveCount(Math.PI), 2);
  assertEquals(smooth(0.5), 0.5);
  assertEquals(easeInOut(0.5), 0.5);
  assertEquals(thereAndBack(0.5), 1);
  assertEquals(thereAndBack(1), 0);
  assertAlmostEquals(wiggle(0.25, 2), 0.5, 1e-9);
});
Deno.test("animation timing (v1.0.2)", () => {
  assertEquals(thereAndBackWithPause(0, 1/3), 0);
  assertEquals(thereAndBackWithPause(0.5, 1/3), 1);
  assertEquals(thereAndBackWithPause(0.4, 1/3), 1);
  assertEquals(thereAndBackWithPause(1, 1/3), 0);
  assertEquals(laggedStartTimes(2, 0.5, 1.5), [0, 0.5]);
  assertEquals(laggedStartTimes(0, 0.5, 1.0), []);
  assertEquals(laggedStartTimes(1, 0.5, 2.0), [0]);
  // lag 1.0 = succession
  assertEquals(laggedStartTimes(3, 1.0, 3.0), [0, 1, 2]);
});
Deno.test("camera projection (v1.0.2)", () => {
  const front = { theta: 0, phi: 0, distance: 20, focalDistance: 50, zoom: 1, perspective: false };
  // ortho front view: x,y lurus, z diabaikan
  assertEquals(cameraProject(front, 2, 1, 0), [2, 1, 0]);
  // titik jauh (z negatif) depth positif
  assertEquals(cameraProject(front, 0, 0, -5)[2], 5);
  const persp = { ...front, perspective: true };
  const near = cameraProject(persp, 5, 0, 4);
  const far = cameraProject(persp, 5, 0, -4);
  assertEquals(Math.abs(far[0]) < Math.abs(near[0]), true, "objek jauh lebih kecil");
  // theta 90°: titik di sumbu x jatuh ke tengah layar
  const side = { ...front, theta: Math.PI / 2 };
  assertEquals(Math.abs(cameraProject(side, 3, 0, 0)[0]) < 0.2, true);
  assertEquals(cameraDepth({ theta: 0, phi: 0, distance: 20 }, 0, 0, -5), 5);
  // phi menembus kutub tetap finite
  const q = cameraProject({ ...front, phi: 100 }, 1, 2, 3);
  assertEquals(q.every(Number.isFinite), true);
});
Deno.test("3D mobject constants (v1.0.2)", () => {
  assertEquals(surfaceQuadCount(4, 5), 20);
  assertEquals(sphereQuadCount(8, 16), 128);
  assertEquals(torusQuadCount(6, 8), 48);
  assertEquals(cubeFaceCount(), 6);
  // titik bola di radius
  const p = spherePoint([0,0,0], 2, Math.PI/2, 0);
  assertAlmostEquals(Math.hypot(p[0],p[1],p[2]), 2, 1e-9);
  const t = torusPoint([0,0,0], 2, 0.5, 0, 0);
  assertAlmostEquals(Math.hypot(t[0], t[2]), 2.5, 1e-9);
  assertEquals(alignCurveCount(4, 8), 8);
});
Deno.test("latex structure scanner (v1.0.2)", () => {
  assertEquals(latexGlyphCount("1+2"), 3);
  assertEquals(latexGlyphCount("\\frac{1}{2}"), 3);
  assertEquals(latexGlyphCount("\\sqrt{b^2}"), 3);
  assertEquals(latexGlyphCount("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}"), 6);
  assertEquals(latexGlyphCount("\\hat{x}"), 2);
  assertEquals(latexGlyphCount("\\pi + \\infty"), 3);
  assertThrows(() => latexGlyphCount("\\boguscmd"), SyntaxError);
  assertThrows(() => latexGlyphCount("{1"), SyntaxError);
  const info = latexMatrixInfo("\\begin{bmatrix} a & b \\\\ c & d \\end{bmatrix}");
  assertEquals(info, [2, 2, 2]);
  assertEquals(latexMatrixInfo("x+1"), null);
  assertEquals(latexMatrixInfo("\\begin{matrix} 1 & 2 & 3 \\end{matrix}"), [1, 3, 0]);
});
Deno.test("mathml structure scanner (v1.0.2)", () => {
  const info = mathmlMatrixInfo(
    "<math><mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr>" +
    "<mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable></math>",
  );
  assertEquals(info, [2, 2]);
  assertEquals(mathmlMatrixInfo("<math><mi>x</mi></math>"), null);
});
Deno.test("input validation stays strict", () => {
  assertThrows(() => lineLength(1,2,3, NaN,0,0), TypeError);
  assertThrows(() => circleCurveCount(-1), RangeError);
  assertThrows(() => laggedStartTimes(-1, 0, 1), RangeError);
});
Deno.test("math-language bridge formatting (v1.0.3)", () => {
  // daftar bahasa mirror remanim_lang::LANGUAGES
  assertEquals(LANGUAGES.includes("k"), true);
  assertEquals(LANGUAGES.length, 6);
  // escapeLatex — mirror bridge::escape_latex
  assertEquals(escapeLatex("100%"), "100\\%");
  assertEquals(escapeLatex("a & b"), "a \\& b");
  assertEquals(escapeLatex("x_y"), "x\\_y");
  assertEquals(escapeLatex("#hash"), "\\#hash");
  assertEquals(escapeLatex("{braced}"), "\\{braced\\}");
  assertEquals(escapeLatex("a~b"), "a\\textasciitilde{}b");
  assertEquals(escapeLatex("x^2"), "x\\textasciicircum{}2");
  assertEquals(escapeLatex("a\\b"), "a\\textbackslash{}b");
  assertEquals(escapeLatex(""), "");
  assertEquals(escapeLatex("tanpa special"), "tanpa special");
  // langValueToLatex — mirror bridge::lang_value_to_latex
  assertEquals(langValueToLatex({ kind: "int", value: 42 }), "42");
  assertEquals(langValueToLatex({ kind: "int", value: -7 }), "-7");
  assertEquals(langValueToLatex({ kind: "real", value: 3.5 }), "3.5");
  assertEquals(langValueToLatex({ kind: "real", value: 3.0 }), "3");
  assertEquals(langValueToLatex({ kind: "real", value: Number.NaN }), "\\mathrm{NaN}");
  assertEquals(langValueToLatex({ kind: "real", value: Number.POSITIVE_INFINITY }), "\\infty");
  assertEquals(langValueToLatex({ kind: "bool", value: false }), "\\text{false}");
  assertEquals(langValueToLatex({ kind: "str", value: "Hai dunia" }), "\\text{Hai dunia}");
  assertEquals(langValueToLatex({ kind: "str", value: "50% off" }), "\\text{50\\% off}");
  // List numerik -> pmatrix
  assertEquals(
    langValueToLatex({ kind: "list", value: [
      { kind: "int", value: 1 }, { kind: "int", value: 2 }, { kind: "int", value: 3 },
    ] }),
    "\\begin{pmatrix} 1 & 2 & 3 \\end{pmatrix}",
  );
  assertEquals(langValueToLatex({ kind: "list", value: [] }), "\\text{[]}");
  // List non-numerik -> \text dengan Display join ", " + escape
  assertEquals(
    langValueToLatex({ kind: "list", value: [
      { kind: "str", value: "a" }, { kind: "bool", value: true },
    ] }),
    "\\text{a, true}",
  );
  // Matrix -> pmatrix multi-baris
  assertEquals(
    langValueToLatex({ kind: "matrix", value: [
      [{ kind: "int", value: 1 }, { kind: "int", value: 2 }],
      [{ kind: "int", value: 3 }, { kind: "int", value: 4 }],
    ] }),
    "\\begin{pmatrix} 1 & 2 \\\\ 3 & 4 \\end{pmatrix}",
  );
  assertEquals(langValueToLatex({ kind: "unit" }), "\\mathrm{unit}");
  assertEquals(langValueToLatex({ kind: "func", value: "map" }), "\\texttt{map}");
});

Deno.test("extended rate functions and dashed geometry (v1.0.4)", () => {
  // squish — mirror rate_functions::squish
  const sq = squish(smooth, 0.3, 0.7);
  assertEquals(sq(0), 0);
  assertEquals(sq(0.3), 0);
  assertAlmostEquals(sq(0.5), 0.5);
  assertEquals(sq(0.7), 1);
  assertEquals(sq(1), 1);
  // runningStart — mirror running_start
  assertAlmostEquals(runningStart(0), 0, 1e-9);
  assertAlmostEquals(runningStart(1), 1, 1e-9);
  assertEquals(runningStart(0.5) > 0, true);
  // dashedSegments — pasangan dash sepanjang garis
  const segs = dashedSegments([0, 0, 0], [10, 0, 0], 2, 1);
  assertEquals(segs.length, 4); // 10/(2+1) = 3.33 -> dash 0-2,3-5,6-8,9-10
  assertEquals(segs[0], [[0, 0, 0], [2, 0, 0]]);
  assertEquals(segs[3], [[9, 0, 0], [10, 0, 0]]);
  const diag = dashedSegments([0, 0, 0], [3, 4, 0], 5, 0);
  assertEquals(diag.length, 1); // panjang 5, dash 5 -> satu segmen penuh
  assertEquals(diag[0], [[0, 0, 0], [3, 4, 0]]);
  assertEquals(dashedSegments([1, 1, 1], [1, 1, 1]), []);
  assertThrows(() => dashedSegments([0, 0, 0], [1, 0, 0], 0, 0.1), RangeError);
  assertThrows(() => dashedSegments([0, 0, 0], [1, 0, 0], 0.1, -1), RangeError);
});
Deno.test("latex -> mathml converter (v1.0.4)", () => {
  assertEquals(latexToMathml("x"), "<math><mrow><mi>x</mi></mrow></math>");
  assertEquals(latexToMathml("1+2"), "<math><mrow><mn>1</mn><mo>+</mo><mn>2</mn></mrow></math>");
  assertEquals(
    latexToMathml("\\frac{1}{2}"),
    "<math><mrow><mfrac><mrow><mn>1</mn></mrow><mrow><mn>2</mn></mrow></mfrac></mrow></math>",
  );
  assertEquals(
    latexToMathml("\\pi"),
    "<math><mrow><mi>π</mi></mrow></math>",
  );
  assertEquals(
    latexToMathml("x^2"),
    "<math><mrow><msup><mrow><mi>x</mi></mrow><mrow><mn>2</mn></mrow></msup></mrow></math>",
  );
  assertEquals(
    latexToMathml("\\sqrt[3]{x}"),
    "<math><mrow><mroot><mrow><mi>x</mi></mrow><mrow>3</mrow></mroot></mrow></math>",
  );
  assertEquals(
    latexToMathml("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}"),
    "<math><mrow><mrow><mo>(</mo><mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr>" +
    "<mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable><mo>)</mo></mrow></mrow></math>",
  );
  assertThrows(() => latexToMathml("\\boguscmd"), SyntaxError);
  assertThrows(() => latexToMathml("{1"), SyntaxError);
});
Deno.test("mathml -> latex converter (v1.0.4)", () => {
  assertEquals(mathmlToLatex("<math><mi>a</mi><mo>+</mo><mn>1</mn></math>"), "a+1");
  assertEquals(mathmlToLatex("<math><mfrac><mn>1</mn><mn>2</mn></mfrac></math>"), "\\frac{1}{2}");
  assertEquals(mathmlToLatex("<math><msqrt><mi>x</mi></msqrt></math>"), "\\sqrt{x}");
  assertEquals(mathmlToLatex("<math><msub><mi>a</mi><mn>1</mn></msub></math>"), "a_{1}");
  assertEquals(
    mathmlToLatex("<math><msubsup><mi>x</mi><mn>1</mn><mn>2</mn></msubsup></math>"),
    "x_{1}^{2}",
  );
  assertEquals(mathmlToLatex("<math><mo>&lt;</mo><mn>3</mn></math>"), "<3");
  assertEquals(mathmlToLatex("<math><mi>&#x3B1;</mi></math>"), "α");
  // munder -> subscript di bawah base (paritas munder Rust)
  assertEquals(
    mathmlToLatex("<math><munder><mi>x</mi><mi>i</mi></munder></math>"),
    "x_{i}",
  );
  // menclose box -> isi saja ( enclosure digambar di layout Rust)
  assertEquals(
    mathmlToLatex('<math><menclose notation="box"><mi>a</mi></menclose></math>'),
    "a",
  );
  assertEquals(
    mathmlToLatex("<math><mtable><mtr><mtd><mi>a</mi></mtd></mtr><mtr><mtd><mi>b</mi></mtd></mtr></mtable></math>"),
    "\\begin{matrix}a\\\\b\\end{matrix}",
  );
  assertThrows(() => mathmlToLatex("<math><mfrac><mn>1</mn></mfrac></math>"), SyntaxError);
  assertThrows(() => mathmlToLatex("<math><mi>x</mi></mrow></math>"), SyntaxError);
});
Deno.test("round-trip converter sanity (v1.0.4)", () => {
  // LaTeX -> MathML -> LaTeX tetap semantik sama untuk subset umum
  // (simbol LaTeX ter-normalisasi ke karakter Unicode — perilaku sama
  // dengan node_to_latex Rust)
  const cases: Array<[string, string]> = [
    ["x", "x"],
    ["1+2", "1+2"],
    ["\\frac{a}{b}", "\\frac{a}{b}"],
    ["\\sqrt{x}", "\\sqrt{x}"],
    ["x^{2}", "x^{2}"],
    ["\\pi", "π"],
  ];
  for (const [tex, expected] of cases) {
    const back = mathmlToLatex(latexToMathml(tex));
    assertEquals(back, expected);
  }
  // tabel simbol: greek + operator + relasi tersedia
  assertEquals(LATEX_SYMBOLS["alpha"].ch, "α");
  assertEquals(LATEX_SYMBOLS["pm"].cls, "operator");
  assertEquals(LATEX_SYMBOLS["le"].cls, "relation");
  assertEquals(Object.keys(LATEX_SYMBOLS).length >= 120, true);
});

Deno.test("Manim color palette and interpolation (v1.0.4)", () => {
  // palet lengkap mirror colors.rs (ekstraksi otomatis)
  assertEquals(Object.keys(MANIM_COLORS).length >= 85, true);
  assertEquals(MANIM_COLORS["BLUE_C"], "#58C4DD");
  assertEquals(MANIM_COLORS["BLUE"], "#58C4DD"); // alias BLUE == BLUE_C
  assertEquals(MANIM_COLORS["RED_C"], "#FC6255");
  assertEquals(MANIM_COLORS["GREY_C"], "#888888");
  assertEquals(MANIM_COLORS["GRAY_C"], "#888888"); // GRAY/GREY alias
  assertEquals(MANIM_COLORS["WHITE"], "#FFFFFF");
  // hex <-> rgb
  assertEquals(hexToRgb("#58C4DD"), [0x58 / 255, 0xC4 / 255, 0xDD / 255, 1]);
  assertEquals(rgbToHex([0x58 / 255, 0xC4 / 255, 0xDD / 255]), "#58C4DD");
  assertThrows(() => hexToRgb("#12345"), TypeError);
  assertThrows(() => hexToRgb("#GGGGGG"), TypeError);
  // interpolate — mirror interpolate_color (linier per komponen)
  assertEquals(interpolateColor("#000000", "#FFFFFF", 0), "#000000");
  assertEquals(interpolateColor("#000000", "#FFFFFF", 1), "#FFFFFF");
  assertEquals(interpolateColor("#000000", "#FFFFFF", 0.5), "#808080");
  // gradient — stop merata, lewat tengah
  const grad = colorGradient(["#000000", "#FFFFFF"], 5);
  assertEquals(grad.length, 5);
  assertEquals(grad[0], "#000000");
  assertEquals(grad[4], "#FFFFFF");
  assertEquals(grad[2], "#808080");
  assertEquals(colorGradient(["#FF0000"], 3).length, 3); // satu stop diulang
  assertEquals(colorGradient(["#FF0000"], 0), []);
  assertEquals(colorGradient([], 4), []);
  // lookup nama
  assertEquals(colorByName("blue_c"), "#58C4DD");
  assertEquals(colorByName("TIDAKADA"), undefined);
});

// ---- runner Node: jalankan test ter-shim sekuensial (di Deno: no-op) ----
if (shimmed.length > 0) {
  let failed = 0;
  for (const [name, fn] of shimmed) {
    try {
      fn();
      console.log(`ok   ${name}`);
    } catch (e) {
      failed++;
      console.error(`ERR  ${name}: ${e instanceof Error ? e.message : e}`);
    }
  }
  if (failed > 0) {
    throw new Error(`${failed} test gagal dari ${shimmed.length}`);
  }
  console.log(`ReManim JSR tests passed: ${shimmed.length}`);
}
