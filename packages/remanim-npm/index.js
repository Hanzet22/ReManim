'use strict';
const native = require('./remanim.node');
module.exports = { version: native.version, lineLength: native.lineLength, circleCurveCount: native.circleCurveCount };
