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
function assertThrows(fn: () => unknown, ErrorClass?: new (...a: unknown[]) => Error): void {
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
  assertEquals(VERSION, "1.0.3");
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
