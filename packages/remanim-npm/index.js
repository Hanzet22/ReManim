'use strict';
const native = require('./remanim.node');
module.exports = {
  version: native.version,
  lineLength: native.lineLength,
  circleCurveCount: native.circleCurveCount,
  cubicBezierPoint: native.cubicBezierPoint,
  cubicBezierTangent: native.cubicBezierTangent,
  linear: native.linear,
  smooth: native.smooth,
  easeInOut: native.easeInOut,
  easeOutCubic: native.easeOutCubic,
  thereAndBack: native.thereAndBack,
  rushInto: native.rushInto,
  rushFrom: native.rushFrom,
  wiggle: native.wiggle,
};
