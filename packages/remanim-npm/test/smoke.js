'use strict';
const assert = require('node:assert/strict');
const r = require('../index.js');
assert.equal(r.version(), '1.0.4');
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
// v1.0.3 — evaluator bahasa matematika + introspeksi bytecode K (guarded)
if (typeof r.langEval === 'function') {
  assert.ok(Array.isArray(r.langLanguages()));
  assert.ok(r.langLanguages().includes('k'), 'daftar bahasa berisi k');
  assert.equal(r.langLanguages().length, 6);
  assert.equal(r.jEval('+/ 1 2 3'), '6');           // Int(6)
  assert.equal(r.kEval('{x*y}[3;4]'), '12');        // jalur kompilator + VM
  assert.equal(r.haskellEval('1 + 2'), '3');
  assert.equal(r.pascalEval('begin write(2 + 3); end.'), '5');
  assert.equal(r.perlEval('1.5 + 1'), '2.5');
  assert.equal(r.leanEval('#eval 2 + 2'), '4');     // Nat arithmetic ala Lean
  assert.equal(r.langEval('j', '1 2 3'), '[1 2 3]'); // Display List
  assert.equal(r.langEvalSummary('pascal', 'begin write(2 + 3); end.'), 'pascal: 5');
  assert.equal(r.langEvalLatex('haskell', '1 + 2'), '3');
  assert.equal(r.langEvalLatex('j', '1 2 3'), '\\begin{pmatrix} 1 & 2 & 3 \\end{pmatrix}');
  // bahasa tidak dikenal -> Error napi dengan daftar pilihan
  assert.throws(() => r.langEval('cobol', '1'), /unknown language/);
  assert.throws(() => r.haskellEval('1 +'), /haskell/);
}
if (typeof r.kvmDisassemble === 'function') {
  const listing = r.kvmDisassemble('a: 5\nf: {x*a}\nf 3');
  assert.ok(listing.includes('PushConst'), 'listing berisi PushConst');
  assert.ok(listing.includes('Return'), 'listing berisi Return');
  assert.ok(r.kvmOpCount('1+2*3') > 3);
  assert.throws(() => r.kvmDisassemble('(+'), /K compile/);
}
// v1.0.4 — konverter LaTeX <-> MathML + validasi KaTeX (guarded)
if (typeof r.latexToMathml === 'function') {
  const ml = r.latexToMathml('\\frac{1}{2}');
  assert.ok(ml.startsWith('<math>'), 'output MathML dibungkus <math>');
  assert.ok(ml.includes('<mfrac>'), 'frac -> mfrac');
  const back = r.mathmlToLatex(ml);
  assert.ok(back.includes('\\frac'), 'round-trip balik ke \\frac');
  assert.throws(() => r.latexToMathml('\\bogus'), /LaTeX/);
  assert.throws(() => r.mathmlToLatex('<math><mfrac><mn>1</mn></mfrac></math>'), /MathML/);
}
if (typeof r.validateKatex === 'function') {
  assert.doesNotThrow(() => r.validateKatex('x^2 + 1'));
  assert.throws(() => r.validateKatex('\\bogus'), /KaTeX/);
}
console.log('ReManim npm API smoke tests passed');
