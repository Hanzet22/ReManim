import { assertEquals, assertAlmostEquals, assertThrows } from "jsr:@std/assert";
import {
  VERSION, version, lineLength, midpoint, lerp, lerpPoint,
  circleCurveCount, arcCurveCount, cubicBezierPoint, cubicBezierTangent,
  splitCubicBezier, partialCubicBezier, smooth, easeInOut, thereAndBack, wiggle,
} from "../mod.ts";

Deno.test("package version and geometry", () => {
  assertEquals(VERSION, "1.0.1");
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
  const pointAtHalf = cubicBezierPoint(curve, 0.5);\n  const zeroLength = partialCubicBezier(curve,0.5,0.5);\n  assertEquals(zeroLength.p0, pointAtHalf);\n  assertEquals(zeroLength.p3, pointAtHalf);
});
Deno.test("curve counts and rate functions", () => {
  assertEquals(circleCurveCount(1),8);
  assertEquals(arcCurveCount(Math.PI),2);
  assertEquals(smooth(0.5),0.5);
  assertEquals(easeInOut(0.5),0.5);
  assertEquals(thereAndBack(1),0);
  assertAlmostEquals(wiggle(0.25,2),0.5);
});
Deno.test("invalid geometry inputs are rejected", () => {
  assertThrows(() => lineLength(0,0,0,Number.NaN,0,0),TypeError);
  assertThrows(() => circleCurveCount(-1),RangeError);
});
