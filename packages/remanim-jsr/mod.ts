/** Portable TypeScript geometry helpers for ReManim. @module */
export const VERSION = "1.0.0";
export function version(): string { return VERSION; }
export function lineLength(x1: number, y1: number, z1: number, x2: number, y2: number, z2: number): number {
  if (![x1, y1, z1, x2, y2, z2].every(Number.isFinite)) throw new TypeError("All coordinates must be finite numbers");
  return Math.hypot(x2 - x1, y2 - y1, z2 - z1);
}
export function circleCurveCount(radius: number): number {
  if (!Number.isFinite(radius) || radius < 0) throw new RangeError("radius must be a finite, non-negative number");
  return 8;
}
