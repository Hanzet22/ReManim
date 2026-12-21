'use strict';
const assert = require('node:assert/strict');
const remanim = require('../index.js');
assert.equal(remanim.version(), '1.0.0');
assert.equal(remanim.lineLength(0, 0, 0, 3, 4, 0), 5);
assert.equal(remanim.circleCurveCount(1), 8);
console.log('ReManim npm smoke test passed');
