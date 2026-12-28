'use strict';
const assert = require('node:assert/strict');
const r = require('../index.js');
assert.equal(r.version(), '1.0.3');
assert.equal(r.lineLength(0,0,0,3,4,0), 5);
assert.equal(r.circleCurveCount(1), 8);
assert.deepEqual(r.cubicBezierPoint(0,0,0, 1,0,0, 1,1,0, 2,1,0, 0.5), [1,0.5,0]);
assert.deepEqual(r.cubicBezierTangent(0,0,0, 1,0,0, 1,1,0, 2,1,0, 0.5), [1.5,1.5,0]);
assert.equal(r.linear(0.25), 0.25);
assert.equal(r.smooth(0.5), 0.5);
assert.equal(r.easeInOut(0.5), 0.5);
assert.equal(r.easeOutCubic(1), 1);
assert.equal(r.thereAndBack(1), 0);
assert.equal(r.rushInto(1), 1);
assert.equal(r.rushFrom(0), 0);
assert.ok(Math.abs(r.wiggle(0.25,2)-0.5)<1e-9);

// v1.0.2 — API baru (guarded: binary lama tetap lolos test dasar)
if (typeof r.thereAndBackWithPause === 'function') {
  assert.equal(r.thereAndBackWithPause(0.5, 1/3), 1);
  assert.equal(r.thereAndBackWithPause(1, 1/3), 0);
  assert.deepEqual(r.laggedStartTimes(2, 0.5, 1.5), [0, 0.5]);
}
if (typeof r.cameraProject === 'function') {
  const p = r.cameraProject(0, 0, 20, 50, 1, false, 2, 1, 0);
  assert.deepEqual(p, [2, 1, 0]);
  const near = r.cameraProject(0, 0, 20, 50, 1, true, 5, 0, 4);
  const far = r.cameraProject(0, 0, 20, 50, 1, true, 5, 0, -4);
  assert.ok(Math.abs(far[0]) < Math.abs(near[0]), 'objek jauh lebih kecil');
}
if (typeof r.surfaceQuadCount === 'function') {
  assert.equal(r.surfaceQuadCount(4, 5), 20);
  assert.equal(r.sphereQuadCount(8, 16), 128);
  assert.equal(r.torusQuadCount(6, 8), 48);
  assert.equal(r.cubeFaceCount(), 6);
  assert.equal(r.alignCurveCount(4, 8), 8);
}
if (typeof r.latexGlyphCount === 'function') {
  assert.equal(r.latexGlyphCount('1+2'), 3);
  assert.equal(r.latexGlyphCount('\\frac{1}{2}'), 3);
  assert.equal(r.latexGlyphCount('\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}'), 6);
  assert.equal(r.mathmlGlyphCount('<math><mi>x</mi><mo>+</mo><mn>1</mn></math>'), 3);
  const info = r.latexMatrixInfo('\\begin{bmatrix} a & b \\\\ c & d \\end{bmatrix}');
  assert.deepEqual(info, [2, 2, 2]);
  assert.throws(() => r.latexGlyphCount('\\boguscmd'));
}
// v1.0.3 — GPU headless & program matematika (guarded: binary lama tetap lolos)
if (typeof r.kEvalStr === 'function') {
  assert.equal(r.kEvalStr('2+2*3'), '8');
  assert.equal(r.kEvalStr('8-4-2'), '6'); // kanan-ke-kiri ala K: 8-(4-2)
  assert.equal(r.kEvalStr('"hello"'), 'hello');
  assert.throws(() => r.kEvalStr('2+'));
}
if (typeof r.progLangs === 'function') {
  const langs = r.progLangs();
  assert.ok(Array.isArray(langs) && langs.length === 6, 'enam bahasa');
  assert.ok(langs.includes('k:true'), 'kmini embedded selalu tersedia');
  assert.ok(langs.every((s) => /^(haskell|j|k|lean|pascal|perl):(true|false)$/.test(s)));
}
if (typeof r.gpuBackendNames === 'function' && typeof r.gpuProbeCount === 'function') {
  const names = r.gpuBackendNames();
  const count = r.gpuProbeCount();
  assert.ok(Array.isArray(names));
  assert.ok(typeof count === 'number' && count === names.length);
  assert.ok(names.every((n) => n === 'OpenGL' || n === 'Vulkan'));
}
