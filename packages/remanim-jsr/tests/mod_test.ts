import { assertEquals, assertAlmostEquals, assertThrows } from "jsr:@std/assert";
import {
  VERSION, version, lineLength, midpoint, lerp, lerpPoint,
  circleCurveCount, arcCurveCount, cubicBezierPoint, cubicBezierTangent,
  splitCubicBezier, partialCubicBezier, smooth, easeInOut, thereAndBack, wiggle,
  thereAndBackWithPause, laggedStartTimes,
  cameraProject, cameraDepth,
  surfaceQuadCount, sphereQuadCount, torusQuadCount, cubeFaceCount,
  spherePoint, torusPoint, alignCurveCount,
  latexGlyphCount, latexMatrixInfo, mathmlMatrixInfo,
  qualityPresetFrameSize, qualityPresetFps,
  GPU_BACKENDS, gpuDeviceSummaryLine, K_EVAL_NOTE,
  type QualityPreset, type GpuDeviceSummary,
} from "../mod.ts";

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

Deno.test("quality presets mirror remanim-render (v1.0.3)", () => {
  const presets: QualityPreset[] = ["low", "medium", "high", "ultra"];
  const sizes: readonly (readonly [number, number])[] =
    [[854, 480], [1280, 720], [1920, 1080], [3840, 2160]];
  const fps = [15, 30, 60, 60];
  presets.forEach((p, i) => {
    assertEquals(qualityPresetFrameSize(p), { width: sizes[i][0], height: sizes[i][1] });
    assertEquals(qualityPresetFps(p), fps[i]);
  });
});

Deno.test("gpu mirrors: backends, summary line, kEvalNote (v1.0.3)", () => {
  assertEquals([...GPU_BACKENDS], ["OpenGL", "Vulkan"]);
  const device: GpuDeviceSummary = {
    backend: "OpenGL",
    apiVersion: "OpenGL 4.6 (EGL surfaceless)",
    vendor: "Mesa",
    deviceName: "llvmpipe",
    driverVersion: "",
  };
  assertEquals(gpuDeviceSummaryLine(device), "OpenGL | OpenGL 4.6 (EGL surfaceless) | Mesa / llvmpipe");
  assertEquals(gpuDeviceSummaryLine({ ...device, driverVersion: "24.0.1" }),
    "OpenGL | OpenGL 4.6 (EGL surfaceless) | Mesa / llvmpipe driver=24.0.1");
  assertEquals(K_EVAL_NOTE.includes("kEvalStr"), true);
  assertEquals(K_EVAL_NOTE.includes("remanim prog k"), true);
});
