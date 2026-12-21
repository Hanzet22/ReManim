# @hg-base-org/remanim
ReManim native Node.js binding, version 1.0.0. Initial binary support is Linux x64 GNU/glibc only.
```js
const remanim = require('@hg-base-org/remanim');
console.log(remanim.version());
console.log(remanim.lineLength(0, 0, 0, 3, 4, 0));
console.log(remanim.circleCurveCount(1));
```
The initial API is limited to version and geometry helpers. Full scene, math, and renderer bindings are not yet exposed.
