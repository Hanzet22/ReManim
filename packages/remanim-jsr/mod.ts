/** ReManim portable geometry, 3D camera, animation-timing and math-structure primitives.
 * @module
 * This TypeScript surface is dependency-free and mirrors the stable,
 * portable subset of the Rust core (parity with the npm native addon).
 * Full scene orchestration, raster rendering and video encoding remain
 * Rust-only (workspace + CLI).
 *
 * v1.0.3 adds pure-TS mirrors of the new headless GPU + render-quality
 * constants (quality presets, GPU backend list, device summary shape) so
 * TS clients stay in sync with the native addon & CLI. Note: actual GPU
 * rendering and the embedded K evaluator ("kmini") live in the native
 * addon / Rust CLI only — see kEvalNote below.
 */
export const VERSION = "1.0.3";
export function version(): string { return VERSION; }

export type Point3 = readonly [number, number, number];
const finite = (values: readonly number[], label = "values"): void => {
  if (!values.every(Number.isFinite)) throw new TypeError(`${label} must contain only finite numbers`);
};
const clamp01 = (t: number): number => Math.max(0, Math.min(1, t));

export function lineLength(x1: number, y1: number, z1: number, x2: number, y2: number, z2: number): number {
  finite([x1,y1,z1,x2,y2,z2], "coordinates");
  return Math.hypot(x2-x1, y2-y1, z2-z1);
}
export function midpoint(a: Point3, b: Point3): Point3 {
  finite([...a,...b], "points");
  return [(a[0]+b[0])/2,(a[1]+b[1])/2,(a[2]+b[2])/2];
}
export function lerp(a: number, b: number, t: number): number {
  finite([a,b,t]); return a+(b-a)*t;
}
export function lerpPoint(a: Point3, b: Point3, t: number): Point3 {
  finite([...a,...b,t], "points and alpha");
  return [lerp(a[0],b[0],t),lerp(a[1],b[1],t),lerp(a[2],b[2],t)];
}
export function circleCurveCount(radius: number): number {
  if (!Number.isFinite(radius) || radius < 0) throw new RangeError("radius must be a finite, non-negative number");
  return 8;
}
export function arcCurveCount(sweepRadians: number): number {
  if (!Number.isFinite(sweepRadians)) throw new TypeError("sweepRadians must be finite");
  return Math.max(1, Math.ceil(Math.abs(sweepRadians)/(Math.PI/2)));
}

export interface CubicBezier { p0: Point3; p1: Point3; p2: Point3; p3: Point3; }
export function cubicBezierPoint(curve: CubicBezier, t: number): Point3 {
  finite([...curve.p0,...curve.p1,...curve.p2,...curve.p3,t], "curve and t");
  const u=1-t, a=u*u*u, b=3*u*u*t, c=3*u*t*t, d=t*t*t;
  return [0,1,2].map(i=>a*curve.p0[i]+b*curve.p1[i]+c*curve.p2[i]+d*curve.p3[i]) as unknown as Point3;
}
export function cubicBezierTangent(curve: CubicBezier, t: number): Point3 {
  finite([...curve.p0,...curve.p1,...curve.p2,...curve.p3,t], "curve and t");
  const u=1-t;
  return [0,1,2].map(i=>3*u*u*(curve.p1[i]-curve.p0[i])+6*u*t*(curve.p2[i]-curve.p1[i])+3*t*t*(curve.p3[i]-curve.p2[i])) as unknown as Point3;
}
export function splitCubicBezier(curve: CubicBezier, t: number): readonly [CubicBezier,CubicBezier] {
  finite([...curve.p0,...curve.p1,...curve.p2,...curve.p3,t], "curve and t");
  const p01=lerpPoint(curve.p0,curve.p1,t), p12=lerpPoint(curve.p1,curve.p2,t), p23=lerpPoint(curve.p2,curve.p3,t);
  const p012=lerpPoint(p01,p12,t), p123=lerpPoint(p12,p23,t), mid=lerpPoint(p012,p123,t);
  return [{p0:curve.p0,p1:p01,p2:p012,p3:mid},{p0:mid,p1:p123,p2:p23,p3:curve.p3}];
}
export function partialCubicBezier(curve: CubicBezier, start: number, end: number): CubicBezier {
  finite([start,end], "range");
  let a=clamp01(start), b=clamp01(end); if(a>b)[a,b]=[b,a];
  if(a===0 && b===1) return curve;
  const right=splitCubicBezier(curve,a)[1];
  const local=a<1?(b-a)/(1-a):1;
  return splitCubicBezier(right,local)[0];
}
/** Align helper (morph engine): jumlah kurva setelah align = max(a,b). */
export function alignCurveCount(curvesA: number, curvesB: number): number {
  finite([curvesA,curvesB], "curve counts");
  return Math.max(1, Math.max(Math.trunc(curvesA), Math.trunc(curvesB)));
}

export function linear(t:number):number { return clamp01(t); }
export function smooth(t:number):number { const x=clamp01(t); return x*x*(3-2*x); }
export function easeInOut(t:number):number { const x=clamp01(t); return x<.5?2*x*x:1-Math.pow(-2*x+2,2)/2; }
export function easeOutCubic(t:number):number { return 1-Math.pow(1-clamp01(t),3); }
export function thereAndBack(t:number):number { const x=clamp01(t); return smooth(2*Math.min(x,1-x)); }
export function rushInto(t:number):number { return clamp01(t)*clamp01(t); }
export function rushFrom(t:number):number { return 1-Math.pow(1-clamp01(t),2); }
export function wiggle(t:number, wiggles:number):number {
  finite([t,wiggles]); const x=clamp01(t); return thereAndBack(x)*Math.sin(wiggles*Math.PI*x);
}
/** Padanan `there_and_back_with_pause`: pause di puncak selama pauseRatio. */
export function thereAndBackWithPause(t:number, pauseRatio:number):number {
  finite([t,pauseRatio], "t and pauseRatio");
  const x=clamp01(t), pr=Math.min(0.9, Math.max(0, pauseRatio));
  const a=2/(1-pr);
  if (x < 0.5-pr/2) return smooth(a*x);
  if (x < 0.5+pr/2) return 1;
  return smooth(a - a*x);
}
/** Waktu mulai tiap sub-animasi LaggedStart (detik). */
export function laggedStartTimes(count:number, lagRatio:number, runTime:number):number[] {
  finite([count,lagRatio,runTime], "lagged start params");
  const n=Math.trunc(count);
  if (n<0) throw new RangeError("count must be non-negative");
  if (n===0) return [];
  if (n===1) return [0];
  const lag=Math.min(1,Math.max(0,lagRatio));
  const sub=Math.max(0,runTime)/(1+(n-1)*lag);
  return Array.from({length:n},(_,i)=>i*lag*sub);
}

// ---------------------------------------------------------------------------
// 3D camera (padanan Camera3D di Rust core) — lihat camera3d.ts
// ---------------------------------------------------------------------------

export * from "./camera3d.ts";
export * from "./structure.ts";
export * from "./phase8.ts";
