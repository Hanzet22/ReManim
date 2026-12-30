/** ReManim portable geometry, 3D camera, animation-timing, math-structure
 * and math-language formatting primitives.
 * @module
 * This TypeScript surface is dependency-free and mirrors the stable,
 * portable subset of the Rust core (parity with the npm native addon).
 * Full scene orchestration, raster rendering, video encoding and the GPU
 * backends remain Rust-only (workspace + CLI). The v1.0.3 math-language
 * interpreters (Haskell/J/K/Lean/Pascal/Perl) run in Rust native — di
 * addon npm atau CLI `remanim lang`; JSR menyediakan tipe `LangValue`,
 * formatting LaTeX (`escapeLatex`, `langValueToLatex`) dan daftar bahasa.
 * v1.0.4 menambah konverter LaTeX <-> MathML murni-TS, geometri dashed
 * line, rate functions lanjutan (`squish`, `runningStart`) dan palet
 * warna Manim lengkap (`MANIM_COLORS`, `interpolateColor`, `colorGradient`).
 */
export const VERSION = "1.0.4";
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
export function easeOutCubic(t:number):number { const x=clamp01(t); return 1-Math.pow(1-x,3); }
export function thereAndBack(t:number):number { const x=clamp01(t); return smooth(2*Math.min(x,1-x)); }
export function rushInto(t:number):number { const x=clamp01(t); return x*x; }
export function rushFrom(t:number):number { const x=clamp01(t); return 1-Math.pow(1-x,2); }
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
// 3D camera (padanan Camera3D di Rust core)
// ---------------------------------------------------------------------------

export interface Camera3DOptions {
  theta: number;      // azimuth (rad), 0 = kamera dari depan (+z)
  phi: number;        // elevasi (rad), 0 = sejajar layar, PI/2 = dari atas
  distance: number;
  focalDistance: number;
  zoom: number;
  perspective: boolean;
}
const EPS = 1e-3;
/** Proyeksikan titik 3D -> [sx, sy, depth] (unit scene, painter's depth). */
export function cameraProject(cam: Camera3DOptions, x:number, y:number, z:number): Point3 {
  finite([cam.theta,cam.phi,cam.distance,cam.focalDistance,cam.zoom,x,y,z], "camera and point");
  const phi=Math.max(-1.5533, Math.min(1.5533, cam.phi));
  const st=Math.sin(cam.theta), ct=Math.cos(cam.theta);
  const sp=Math.sin(phi), cp=Math.cos(phi);
  const eye=[st*cp*cam.distance, sp*cam.distance, ct*cp*cam.distance];
  const fl=Math.hypot(eye[0],eye[1],eye[2]);
  const fwd=[-eye[0]/fl,-eye[1]/fl,-eye[2]/fl]; // eye -> origin (focal point)
  // right = fwd x worldUp(0,1,0); up = right x fwd
  const right=[-fwd[2],0,fwd[0]];
  const rl=Math.hypot(right[0],right[1],right[2])||1;
  right[0]/=rl; right[2]/=rl;
  const up=[
    right[1]*fwd[2]-right[2]*fwd[1],
    right[2]*fwd[0]-right[0]*fwd[2],
    right[0]*fwd[1]-right[1]*fwd[0],
  ];
  const d=[x,y,z]; // focal point = origin
  const xc=d[0]*right[0]+d[1]*right[1]+d[2]*right[2];
  const yc=d[0]*up[0]+d[1]*up[1]+d[2]*up[2];
  const depth=d[0]*fwd[0]+d[1]*fwd[1]+d[2]*fwd[2];
  if (cam.perspective) {
    const denom=Math.max(cam.focalDistance+depth, EPS*cam.focalDistance);
    const s=cam.focalDistance/denom;
    return [xc*cam.zoom*s, yc*cam.zoom*s, depth+0];
  }
  return [xc*cam.zoom, yc*cam.zoom, depth+0];
}
/** Depth satu titik (positif = masuk layar) untuk sorting painter. */
export function cameraDepth(cam: Pick<Camera3DOptions,"theta"|"phi"|"distance">, x:number, y:number, z:number):number {
  finite([cam.theta,cam.phi,cam.distance,x,y,z], "camera and point");
  const p=cameraProject({...cam, focalDistance:50, zoom:1, perspective:true}, x, y, z);
  return p[2];
}

// ---------------------------------------------------------------------------
// Konstanta 3D mobjects (padanan builder Rust)
// ---------------------------------------------------------------------------

export function surfaceQuadCount(resU:number, resV:number):number {
  finite([resU,resV], "resolution");
  return Math.max(1,Math.trunc(resU))*Math.max(1,Math.trunc(resV));
}
export function sphereQuadCount(resTheta:number, resPhi:number):number {
  finite([resTheta,resPhi], "resolution");
  return Math.max(2,Math.trunc(resTheta))*Math.max(3,Math.trunc(resPhi));
}
export function torusQuadCount(resU:number, resV:number):number {
  finite([resU,resV], "resolution");
  return Math.max(3,Math.trunc(resU))*Math.max(3,Math.trunc(resV));
}
export function cubeFaceCount():number { return 6; }
/** Titik permukaan bola (theta polar dari +y, phi azimuth). */
export function spherePoint(center:Point3, radius:number, theta:number, phi:number):Point3 {
  finite([...center,radius,theta,phi], "sphere params");
  return [
    center[0]+radius*Math.sin(theta)*Math.cos(phi),
    center[1]+radius*Math.cos(theta),
    center[2]+radius*Math.sin(theta)*Math.sin(phi),
  ];
}
/** Titik permukaan torus (u/v sudut, R ring, r tabung). */
export function torusPoint(center:Point3, bigR:number, smallR:number, u:number, v:number):Point3 {
  finite([...center,bigR,smallR,u,v], "torus params");
  return [
    center[0]+(bigR+smallR*Math.cos(v))*Math.cos(u),
    center[1]+smallR*Math.sin(v),
    center[2]+(bigR+smallR*Math.cos(v))*Math.sin(u),
  ];
}

// ---------------------------------------------------------------------------
// Struktur math (LaTeX / MathML) — scanner struktur portabel
// ---------------------------------------------------------------------------

/** Simbol satu-glyph yang dikenali scanner (subset sama dengan Rust). */
const SYMBOL_COMMANDS = new Set([
  "#", "%", "&", "AA", "Angle", "Box", "Bumpeq", "Delta", "Downarrow", "Finv", "Game", "Gamma", 
  "Im", "Lambda", "Leftarrow", "Leftrightarrow", "Lleftarrow", "Longleftarrow", 
  "Longleftrightarrow", "Longrightarrow", "Omega", "Phi", "Pi", "Psi", "Re", "Rightarrow", 
  "Rrightarrow", "Sigma", "Theta", "Uparrow", "Updownarrow", "Upsilon", "Vdash", "Vert", "Vvdash", 
  "Xi", "_", "aleph", "alpha", "angle", "approx", "approxeq", "ast", "asymp", "barwedge", "because", 
  "beta", "beth", "between", "bigcap", "bigcirc", "bigcup", "bigodot", "bigoplus", "bigotimes", 
  "bigsqcup", "bigstar", "bigtriangledown", "bigtriangleup", "biguplus", "bigvee", "bigwedge", 
  "blacklozenge", "blacksquare", "blacktriangle", "blacktriangleleft", "blacktriangleright", "bot", 
  "boxdot", "boxminus", "boxplus", "boxtimes", "bullet", "bumpeq", "cap", "cdot", "cdots", 
  "checkmark", "chi", "circ", "circlearrowleft", "circlearrowright", "circledR", "circledS", 
  "circledast", "circleddash", "clubsuit", "coloneqq", "complement", "cong", "coprod", "copyright", 
  "cup", "curlyeqprec", "curlyeqsucc", "curlyvee", "curlywedge", "curvearrowleft", 
  "curvearrowright", "dagger", "daleth", "dashleftarrow", "dashrightarrow", "dashv", "ddagger", 
  "ddots", "deg", "degree", "delta", "diagdown", "diagup", "diamond", "diamondsuit", "div", 
  "divideontimes", "doteq", "dotplus", "dots", "dotsb", "dotsc", "downarrow", "downdownarrows", 
  "downharpoonleft", "downharpoonright", "ell", "emptyset", "epsilon", "eqqcolon", "eqsim", "equiv", 
  "eta", "exists", "fallingdotseq", "flat", "forall", "frown", "gamma", "ge", "geq", "geqslant", 
  "gets", "gg", "ggg", "gimel", "gneq", "gneqq", "gnsim", "gt", "gtrless", "gtrsim", "hbar", 
  "heartsuit", "hookleftarrow", "hookrightarrow", "iff", "iiiint", "iiint", "iint", "implies", "in", 
  "infty", "int", "intercal", "iota", "kappa", "lambda", "land", "langle", "lceil", "ldots", "le", 
  "leftarrow", "leftarrowtail", "leftharpoondown", "leftharpoonup", "leftleftarrows", 
  "leftrightarrow", "leftrightsquigarrow", "leftthreetimes", "leq", "leqslant", "lessgtr", 
  "lesssim", "lfloor", "lhd", "ll", "lll", "lneq", "lneqq", "lnot", "lnsim", "longmapsto", 
  "longrightarrow", "looparrowleft", "looparrowright", "lor", "lozenge", "lt", "ltimes", "maltese", 
  "mapsto", "measuredangle", "mho", "mid", "models", "mp", "mu", "multimap", "nLeftarrow", 
  "nLeftrightarrow", "nRightarrow", "nabla", "napprox", "natural", "ncong", "ne", "nearrow", "neg", 
  "neq", "nexists", "ngeq", "ngeqslant", "ni", "nleftarrow", "nleftrightarrow", "nleq", "nleqslant", 
  "nmid", "notin", "nparallel", "nrightarrow", "nsim", "nsubseteq", "nsupseteq", "nu", "nvDash", 
  "nvdash", "nwarrow", "odot", "oint", "omega", "omicron", "ominus", "oplus", "oslash", "otimes", 
  "parallel", "partial", "perp", "phi", "pi", "pitchfork", "pm", "prec", "preceq", "precsim", 
  "prime", "prod", "propto", "psi", "rangle", "rceil", "restriction", "rfloor", "rhd", "rho", 
  "rightarrow", "rightarrowtail", "rightharpoondown", "rightharpoonup", "rightleftharpoons", 
  "rightrightarrows", "rightsquigarrow", "rightthreetimes", "risingdotseq", "rtimes", "searrow", 
  "sharp", "sigma", "sim", "simeq", "smile", "spadesuit", "sphericalangle", "sqcap", "sqcup", 
  "square", "star", "subset", "subseteq", "subsetneq", "succ", "succeq", "succsim", "sum", "supset", 
  "supseteq", "supsetneq", "surd", "swarrow", "tau", "textasciicircum", "textasciitilde", 
  "textbackslash", "therefore", "theta", "times", "to", "top", "triangle", "triangledown", 
  "triangleleft", "triangleq", "triangleright", "twoheadleftarrow", "twoheadrightarrow", "uparrow", 
  "updownarrow", "upharpoonleft", "upharpoonright", "uplus", "upsilon", "upuparrows", "vDash", 
  "varepsilon", "varnothing", "varphi", "varpi", "varrho", "varsigma", "vartheta", "vartriangle", 
  "vdash", "vdots", "vee", "veebar", "vert", "wedge", "wp", "xi", "zeta",
]);

interface TexCursor { src: string; i: number; }

function skipWs(c: TexCursor): void { while (c.i < c.src.length && /\s/.test(c.src[c.i])) c.i++; }
function readCommand(c: TexCursor): string {
  // posisi di backslash
  c.i++;
  if (c.i >= c.src.length) throw new SyntaxError("backslash di akhir string");
  const ch = c.src[c.i];
  if (/[a-zA-Z]/.test(ch)) {
    const start = c.i;
    while (c.i < c.src.length && /[a-zA-Z]/.test(c.src[c.i])) c.i++;
    return c.src.slice(start, c.i);
  }
  c.i++;
  return ch;
}
function readGroup(c: TexCursor): number {
  // '{' sudah di c.i; kembalikan jumlah glyph dalam group
  if (c.src[c.i] !== "{") throw new SyntaxError("group '{' diharapkan");
  c.i++;
  let n = 0;
  while (c.i < c.src.length && c.src[c.i] !== "}") n += countAtom(c);
  if (c.i >= c.src.length) throw new SyntaxError("group '{' belum ditutup");
  c.i++; // consume '}'
  return n;
}
function countAtom(c: TexCursor): number {
  skipWs(c);
  const ch = c.src[c.i];
  if (ch === undefined) throw new SyntaxError("input berakhir mendadak");
  if (ch === "{") return readGroup(c);
  if (ch === "}") throw new SyntaxError("'}' tidak terduga");
  if (ch === "^" || ch === "_") {
    c.i++;
    return countAtom(c);
  }
  if (ch === "\\") {
    const cmd = readCommand(c);
    if (cmd === "frac" || cmd === "dfrac" || cmd === "tfrac" || cmd === "cfrac") {
      return countAtom(c) + countAtom(c) + 1;
    }
    if (cmd === "binom" || cmd === "dbinom" || cmd === "tbinom" || cmd === "choose") {
      return countAtom(c) + countAtom(c) + 2;
    }
    if (cmd === "sqrt") {
      let extra = 1;
      skipWs(c);
      if (c.src[c.i] === "[") {
        while (c.i < c.src.length && c.src[c.i] !== "]") c.i++;
        c.i++;
      }
      return extra + countAtom(c);
    }
    if (cmd === "hat" || cmd === "bar" || cmd === "dot" || cmd === "ddot" ||
        cmd === "tilde" || cmd === "vec" || cmd === "widehat" || cmd === "widetilde" ||
        cmd === "overline" || cmd === "underline") {
      return 1 + countAtom(c);
    }
    if (cmd === "mathbb") { return countAtom(c); }
    if (cmd === "text" || cmd === "mathrm" || cmd === "mathbf" || cmd === "mathit" || cmd === "operatorname") {
      return countAtom(c);
    }
    if (cmd === "begin") return parseMatrixBody(c);
    if (cmd === "end") throw new SyntaxError("\\end tanpa \\begin");
    if (cmd === "quad" || cmd === "qquad" || [",",";",":","!"," "].includes(cmd)) return 0;
    if (cmd === "{" || cmd === "}") return 1;
    if (SYMBOL_COMMANDS.has(cmd)) return 1;
    throw new SyntaxError(`UnsupportedCommand: \\${cmd}`);
  }
  c.i++;
  return 1;
}
function parseMatrixBody(c: TexCursor): number {
  skipWs(c);
  if (c.src[c.i] !== "{") throw new SyntaxError("nama environment hilang");
  const nameEnd = c.src.indexOf("}", c.i);
  if (nameEnd < 0) throw new SyntaxError("nama environment tidak ditutup");
  const env = c.src.slice(c.i + 1, nameEnd);
  c.i = nameEnd + 1;
  const delims: Record<string, number> = {
    pmatrix: 2, bmatrix: 2, Bmatrix: 2, vmatrix: 2, Vmatrix: 2, cases: 1,
  };
  let glyphs = 0;
  let rows = 0, cols = 0, col = 0;
  let ended = false;
  while (c.i < c.src.length) {
    skipWs(c);
    if (c.src.startsWith("\\end", c.i)) {
      c.i += 4;
      skipWs(c);
      if (c.src[c.i] !== "{") throw new SyntaxError("\\end tanpa nama");
      const endName = c.src.indexOf("}", c.i);
      if (c.src.slice(c.i + 1, endName) !== env) {
        throw new SyntaxError(`\\end tidak cocok dengan \\begin{${env}}`);
      }
      c.i = endName + 1;
      ended = true;
      break;
    }
    const ch = c.src[c.i];
    if (ch === "&") { c.i++; col++; continue; }
    if (ch === "}") { throw new SyntaxError("environment tidak ditutup \\end"); }
    if (ch === "\\") {
      // bisa \\ (baris baru) atau command cell
      const cmd = readCommand(c);
      if (cmd === "\\") { rows++; cols = Math.max(cols, col + 1); col = 0; continue; }
      if (SYMBOL_COMMANDS.has(cmd)) { glyphs++; continue; }
      throw new SyntaxError(`UnsupportedCommand: \\${cmd} dalam matriks`);
    }
    if (ch === "{") { glyphs += readGroup(c); continue; }
    c.i++;
    glyphs++;
  }
  if (!ended) throw new SyntaxError("environment tidak ditutup \\end");
  rows++; cols = Math.max(cols, col + 1);
  if (rows === 0 || cols === 0) throw new SyntaxError("environment matriks kosong");
  return glyphs + (delims[env] ?? 0);
}

/** Hitung glyph/elemen formula LaTeX — mirror `latex_glyph_count` di npm. */
export function latexGlyphCount(tex: string): number {
  finite([0], "noop");
  const c: TexCursor = { src: tex, i: 0 };
  let n = 0;
  while (true) {
    skipWs(c);
    if (c.i >= c.src.length) break;
    n += countAtom(c);
  }
  return n;
}

/** Info matriks LaTeX: [rows, cols, delim] atau null.
 * delim: 0 none, 1 paren, 2 bracket, 3 brace, 4 cases, 5 bar. */
export function latexMatrixInfo(tex: string): readonly [number, number, number] | null {
  const delimOf = (env: string): number | null => {
    switch (env) {
      case "matrix": case "array": case "smallmatrix": return 0;
      case "pmatrix": return 1;
      case "bmatrix": return 2;
      case "Bmatrix": return 3;
      case "cases": return 4;
      case "vmatrix": case "Vmatrix": return 5;
      default: return null;
    }
  };
  let i = 0;
  while ((i = tex.indexOf("\\begin", i)) >= 0) {
    const brace = tex.indexOf("{", i);
    const close = tex.indexOf("}", brace);
    const env = tex.slice(brace + 1, close);
    const delim = delimOf(env);
    if (delim === null) { i = close; continue; }
    const endIdx = tex.indexOf(`\\end{${env}}`, close);
    if (endIdx < 0) throw new SyntaxError(`\\end{${env}} tidak ditemukan`);
    const body = tex.slice(close + 1, endIdx);
    const rows = body.split("\\\\");
    const nRows = rows.length;
    const nCols = Math.max(...rows.map((r) => r.split("&").length));
    return [nRows, nCols, delim];
  }
  return null;
}

/** Info mtable MathML: [rows, cols] atau null. */
export function mathmlMatrixInfo(mathml: string): readonly [number, number] | null {
  const tableStart = mathml.indexOf("<mtable");
  if (tableStart < 0) return null;
  const tableEnd = mathml.indexOf("</mtable>", tableStart);
  if (tableEnd < 0) throw new SyntaxError("<mtable> tidak ditutup");
  const body = mathml.slice(tableStart, tableEnd);
  const rows = body.split("<mtr").length - 1;
  if (rows === 0) throw new SyntaxError("mtable tanpa mtr");
  const cols = Math.max(...body.split("<mtr").slice(1)
    .map((r) => r.split("<mtd").length - 1));
  return [rows, Math.max(cols, 1)];
}

// ---------------------------------------------------------------------------
// Math-language bridge (v1.0.3) — formatting subset hasil evaluator bahasa
// ---------------------------------------------------------------------------
//
// Interpreter bahasa matematika (Haskell/J/K/Lean/Pascal/Perl + kompiler
// bytecode K) berjalan di Rust native — di addon npm (`langEval`, `jEval`,
// `kEval`, `kvmDisassemble`, ...) atau via CLI `remanim lang|kdis|langdemo`.
// JSR menyediakan portabel subset-nya: daftar bahasa, tipe `LangValue`, dan
// formatter LaTeX murni-TS yang mirror `remanim_lang::bridge` — berguna
// untuk menformat hasil evaluasi yang dikirim Rust ke scene MathTex.

/** Bahasa yang didukung interpreter Rust (nama kanonik). */
export const LANGUAGES = ["haskell", "j", "k", "lean", "pascal", "perl"] as const;
export type LangName = typeof LANGUAGES[number];

/** Nilai universal hasil evaluasi bahasa (mirror `remanim_lang::LangValue`). */
export type LangValue =
  | { kind: "int"; value: number }
  | { kind: "real"; value: number }
  | { kind: "bool"; value: boolean }
  | { kind: "str"; value: string }
  | { kind: "list"; value: LangValue[] }
  | { kind: "matrix"; value: LangValue[][] }
  | { kind: "unit" }
  | { kind: "func"; value: string };

/** Escape karakter khusus LaTeX (mirror `bridge::escape_latex`):
 * `\ % & _ # { } ~ ^`. Backslash di-escape paling penting agar tidak
 * membentuk perintah baru. */
export function escapeLatex(s: string): string {
  let out = "";
  for (const c of s) {
    switch (c) {
      case "\\": out += "\\textbackslash{}"; break;
      case "~": out += "\\textasciitilde{}"; break;
      case "^": out += "\\textasciicircum{}"; break;
      case "%": out += "\\%"; break;
      case "&": out += "\\&"; break;
      case "_": out += "\\_"; break;
      case "#": out += "\\#"; break;
      case "{": out += "\\{"; break;
      case "}": out += "\\}"; break;
      default: out += c;
    }
  }
  return out;
}

/** Format real tanpa trailing zero (mirror `bridge::format_real`):
 * `3.0 -> "3"`, `3.5 -> "3.5"`. inf/nan ditangani pemanggil. */
function formatReal(r: number): string {
  return String(r);
}

/** Tampilan `LangValue` gaya Rust `Display` (dipakai list non-numerik):
 * Real 3.0 -> "3.0", List -> "[1 2 3]", Func -> "<func map>". */
function langValueDisplay(v: LangValue): string {
  switch (v.kind) {
    case "int": return String(v.value);
    case "real":
      return Number.isFinite(v.value) && Number.isInteger(v.value)
        ? v.value.toFixed(1)
        : String(v.value);
    case "bool": return v.value ? "true" : "false";
    case "str": return v.value;
    case "list": return `[${v.value.map(langValueDisplay).join(" ")}]`;
    case "matrix":
      return "[\n" + v.value.map((row) => `  [${row.map(langValueDisplay).join(" ")}]\n`).join("") + "]";
    case "unit": return "()";
    case "func": return `<func ${v.value}>`;
  }
}

/** Konversi satu `LangValue` menjadi string LaTeX siap untuk MathTex
 * (mirror `bridge::lang_value_to_latex`):
 * - Int/Real -> angka (inf/nan -> `\infty` / `\mathrm{NaN}`)
 * - Bool -> `\text{true}` / `\text{false}`
 * - Str -> di-escape lalu dibungkus `\text{...}`
 * - List numerik -> `pmatrix` satu baris; non-numerik -> `\text{a, b}`;
 *   List kosong -> `\text{[]}`
 * - Matrix -> `pmatrix` multi-baris dengan `\\` antar baris
 * - Unit -> `\mathrm{unit}`; Func -> `\texttt{name}` */
export function langValueToLatex(v: LangValue): string {
  switch (v.kind) {
    case "int": return String(v.value);
    case "real":
      if (Number.isNaN(v.value)) return "\\mathrm{NaN}";
      if (!Number.isFinite(v.value)) return v.value > 0 ? "\\infty" : "-\\infty";
      return formatReal(v.value);
    case "bool": return `\\text{${v.value ? "true" : "false"}}`;
    case "str": return `\\text{${escapeLatex(v.value)}}`;
    case "list": {
      if (v.value.length === 0) return "\\text{[]}";
      if (v.value.every((x) => x.kind === "int" || x.kind === "real")) {
        const cells = v.value.map(langValueToLatex).join(" & ");
        return `\\begin{pmatrix} ${cells} \\end{pmatrix}`;
      }
      const parts = v.value.map(langValueDisplay).join(", ");
      return `\\text{${escapeLatex(parts)}}`;
    }
    case "matrix": {
      const lines = v.value
        .map((row) => row.map(langValueToLatex).join(" & "))
        .join(" \\\\ ");
      return `\\begin{pmatrix} ${lines} \\end{pmatrix}`;
    }
    case "unit": return "\\mathrm{unit}";
    case "func": return `\\texttt{${escapeLatex(v.value)}}`;
  }
}

// ---------------------------------------------------------------------------
// v1.0.4 — ekspansi portabel: rate functions lanjutan, geometri dashed line,
// dan konverter LaTeX <-> MathML murni-TS (mirror `remanim_math`)
// ---------------------------------------------------------------------------

/** Padanan `squish_rate_func`: bungkus rate function `f` pada rentang
 * [a, b] dari durasi (di luar rentang: 0 sebelum, 1 sesudah — konvensi
 * Rust `rate_functions::squish`). */
export function squish(f: (t: number) => number, a: number, b: number): (t: number) => number {
  return (t: number): number => {
    const x = clamp01(t);
    if (x < a) return 0;
    if (x > b) return 1;
    return f((x - a) / (b - a));
  };
}

/** Padanan `running_start` (versi simplified Rust): ease-in dengan
 * overshoot sinus kecil di awal. */
export function runningStart(t: number): number {
  const x = clamp01(t);
  return rushFrom(x) + 0.1 * Math.sin(Math.PI * x) * (1 - x);
}

/** Segmen garis putus-putus (padanan `DashedLine`): kembalikan pasangan
 * [start, end] unit scene untuk tiap dash sepanjang garis a->b. */
export function dashedSegments(
  a: Point3,
  b: Point3,
  dashLength = 0.15,
  gapLength = 0.1,
): readonly [Point3, Point3][] {
  finite([...a, ...b, dashLength, gapLength], "points and lengths");
  if (dashLength <= 0) throw new RangeError("dashLength must be positive");
  if (gapLength < 0) throw new RangeError("gapLength must be non-negative");
  const dx = b[0] - a[0], dy = b[1] - a[1], dz = b[2] - a[2];
  const total = Math.hypot(dx, dy, dz);
  if (total === 0) return [];
  const ux = dx / total, uy = dy / total, uz = dz / total;
  const step = dashLength + gapLength;
  const out: [Point3, Point3][] = [];
  for (let s = 0; s < total; s += step) {
    const e = Math.min(s + dashLength, total);
    out.push([
      [a[0] + ux * s, a[1] + uy * s, a[2] + uz * s],
      [a[0] + ux * e, a[1] + uy * e, a[2] + uz * e],
    ]);
  }
  return out;
}

// --- konverter LaTeX -> MathML (mirror `remanim_math::mathml::latex_to_mathml`) ---

type MathClass = "letter" | "digit" | "operator" | "relation" | "open" | "close" | "punct";
interface SymbolEntry { ch: string; cls: MathClass; }

/** Tabel simbol LaTeX -> Unicode (subset sama semantiknya dengan tabel
 * simbol Rust; kelas elemen menentukan tag MathML: mi/mo/mn). */
export const LATEX_SYMBOLS: Readonly<Record<string, SymbolEntry>> = Object.freeze({
  "#":{ch:"#",cls:"operator"},
  "%":{ch:"%",cls:"operator"},
  "&":{ch:"&",cls:"operator"},
  AA:{ch:"Å",cls:"operator"},
  Angle:{ch:"⦜",cls:"operator"},
  Box:{ch:"□",cls:"operator"},
  Bumpeq:{ch:"≎",cls:"operator"},
  Delta:{ch:"Δ",cls:"letter"},
  Downarrow:{ch:"⇓",cls:"operator"},
  Finv:{ch:"Ⅎ",cls:"letter"},
  Game:{ch:"⅁",cls:"letter"},
  Gamma:{ch:"Γ",cls:"letter"},
  Im:{ch:"ℑ",cls:"letter"},
  Lambda:{ch:"Λ",cls:"letter"},
  Leftarrow:{ch:"⇐",cls:"relation"},
  Leftrightarrow:{ch:"⇔",cls:"relation"},
  Lleftarrow:{ch:"⇚",cls:"operator"},
  Longleftarrow:{ch:"⟸",cls:"operator"},
  Longleftrightarrow:{ch:"⟺",cls:"operator"},
  Longrightarrow:{ch:"⟹",cls:"operator"},
  Omega:{ch:"Ω",cls:"letter"},
  Phi:{ch:"Φ",cls:"letter"},
  Pi:{ch:"Π",cls:"letter"},
  Psi:{ch:"Ψ",cls:"letter"},
  Re:{ch:"ℜ",cls:"letter"},
  Rightarrow:{ch:"⇒",cls:"relation"},
  Rrightarrow:{ch:"⇛",cls:"operator"},
  Sigma:{ch:"Σ",cls:"letter"},
  Theta:{ch:"Θ",cls:"letter"},
  Uparrow:{ch:"⇑",cls:"operator"},
  Updownarrow:{ch:"⇕",cls:"operator"},
  Upsilon:{ch:"Υ",cls:"letter"},
  Vdash:{ch:"⊩",cls:"operator"},
  Vert:{ch:"‖",cls:"operator"},
  Vvdash:{ch:"⊪",cls:"operator"},
  Xi:{ch:"Ξ",cls:"letter"},
  _:{ch:"_",cls:"operator"},
  aleph:{ch:"ℵ",cls:"letter"},
  alpha:{ch:"α",cls:"letter"},
  angle:{ch:"∠",cls:"operator"},
  approx:{ch:"≈",cls:"relation"},
  approxeq:{ch:"≊",cls:"operator"},
  ast:{ch:"∗",cls:"operator"},
  asymp:{ch:"≍",cls:"operator"},
  barwedge:{ch:"⊼",cls:"operator"},
  because:{ch:"∵",cls:"operator"},
  beta:{ch:"β",cls:"letter"},
  beth:{ch:"ℶ",cls:"letter"},
  between:{ch:"≬",cls:"operator"},
  bigcap:{ch:"⋂",cls:"operator"},
  bigcirc:{ch:"○",cls:"operator"},
  bigcup:{ch:"⋃",cls:"operator"},
  bigodot:{ch:"⨀",cls:"operator"},
  bigoplus:{ch:"⨁",cls:"operator"},
  bigotimes:{ch:"⨂",cls:"operator"},
  bigsqcup:{ch:"⨆",cls:"operator"},
  bigstar:{ch:"★",cls:"operator"},
  bigtriangledown:{ch:"▽",cls:"operator"},
  bigtriangleup:{ch:"△",cls:"operator"},
  biguplus:{ch:"⨄",cls:"operator"},
  bigvee:{ch:"⋁",cls:"operator"},
  bigwedge:{ch:"⋀",cls:"operator"},
  blacklozenge:{ch:"⧫",cls:"operator"},
  blacksquare:{ch:"■",cls:"operator"},
  blacktriangle:{ch:"▲",cls:"operator"},
  blacktriangleleft:{ch:"◀",cls:"operator"},
  blacktriangleright:{ch:"▶",cls:"operator"},
  bot:{ch:"⊥",cls:"operator"},
  boxdot:{ch:"⊡",cls:"operator"},
  boxminus:{ch:"⊟",cls:"operator"},
  boxplus:{ch:"⊞",cls:"operator"},
  boxtimes:{ch:"⊠",cls:"operator"},
  bullet:{ch:"•",cls:"operator"},
  bumpeq:{ch:"≏",cls:"operator"},
  cap:{ch:"∩",cls:"operator"},
  cdot:{ch:"·",cls:"operator"},
  cdots:{ch:"⋯",cls:"operator"},
  checkmark:{ch:"✓",cls:"operator"},
  chi:{ch:"χ",cls:"letter"},
  circ:{ch:"∘",cls:"operator"},
  circlearrowleft:{ch:"↺",cls:"operator"},
  circlearrowright:{ch:"↻",cls:"operator"},
  circledR:{ch:"Ⓡ",cls:"operator"},
  circledS:{ch:"Ⓢ",cls:"operator"},
  circledast:{ch:"⊛",cls:"operator"},
  circleddash:{ch:"⊝",cls:"operator"},
  clubsuit:{ch:"♣",cls:"operator"},
  coloneqq:{ch:"≔",cls:"operator"},
  complement:{ch:"∁",cls:"operator"},
  cong:{ch:"≅",cls:"relation"},
  coprod:{ch:"∐",cls:"operator"},
  copyright:{ch:"©",cls:"operator"},
  cup:{ch:"∪",cls:"operator"},
  curlyeqprec:{ch:"⋞",cls:"operator"},
  curlyeqsucc:{ch:"⋟",cls:"operator"},
  curlyvee:{ch:"⋎",cls:"operator"},
  curlywedge:{ch:"⋏",cls:"operator"},
  curvearrowleft:{ch:"↶",cls:"operator"},
  curvearrowright:{ch:"↷",cls:"operator"},
  dagger:{ch:"†",cls:"operator"},
  daleth:{ch:"ℸ",cls:"letter"},
  dashleftarrow:{ch:"⇠",cls:"operator"},
  dashrightarrow:{ch:"⇢",cls:"operator"},
  dashv:{ch:"⊣",cls:"relation"},
  ddagger:{ch:"‡",cls:"operator"},
  ddots:{ch:"⋱",cls:"operator"},
  deg:{ch:"°",cls:"operator"},
  degree:{ch:"°",cls:"operator"},
  delta:{ch:"δ",cls:"letter"},
  diagdown:{ch:"╲",cls:"operator"},
  diagup:{ch:"╱",cls:"operator"},
  diamond:{ch:"◇",cls:"operator"},
  diamondsuit:{ch:"♦",cls:"operator"},
  div:{ch:"÷",cls:"operator"},
  divideontimes:{ch:"⋇",cls:"operator"},
  doteq:{ch:"≐",cls:"operator"},
  dotplus:{ch:"∔",cls:"operator"},
  dots:{ch:"…",cls:"operator"},
  dotsb:{ch:"…",cls:"operator"},
  dotsc:{ch:"…",cls:"operator"},
  downarrow:{ch:"↓",cls:"relation"},
  downdownarrows:{ch:"⇊",cls:"operator"},
  downharpoonleft:{ch:"⇃",cls:"operator"},
  downharpoonright:{ch:"⇂",cls:"operator"},
  ell:{ch:"ℓ",cls:"letter"},
  emptyset:{ch:"∅",cls:"letter"},
  epsilon:{ch:"ε",cls:"letter"},
  eqqcolon:{ch:"≕",cls:"operator"},
  eqsim:{ch:"≂",cls:"operator"},
  equiv:{ch:"≡",cls:"relation"},
  eta:{ch:"η",cls:"letter"},
  exists:{ch:"∃",cls:"operator"},
  fallingdotseq:{ch:"≒",cls:"operator"},
  flat:{ch:"♭",cls:"operator"},
  forall:{ch:"∀",cls:"operator"},
  frown:{ch:"⌢",cls:"operator"},
  gamma:{ch:"γ",cls:"letter"},
  ge:{ch:"≥",cls:"relation"},
  geq:{ch:"≥",cls:"relation"},
  geqslant:{ch:"⩾",cls:"operator"},
  gets:{ch:"←",cls:"relation"},
  gg:{ch:"≫",cls:"relation"},
  ggg:{ch:"⋙",cls:"operator"},
  gimel:{ch:"ℷ",cls:"letter"},
  gneq:{ch:"⪈",cls:"operator"},
  gneqq:{ch:"⪌",cls:"operator"},
  gnsim:{ch:"⋧",cls:"operator"},
  gt:{ch:">",cls:"operator"},
  gtrless:{ch:"≷",cls:"operator"},
  gtrsim:{ch:"≳",cls:"operator"},
  hbar:{ch:"ℏ",cls:"letter"},
  heartsuit:{ch:"♥",cls:"operator"},
  hookleftarrow:{ch:"↩",cls:"relation"},
  hookrightarrow:{ch:"↪",cls:"relation"},
  iff:{ch:"⇔",cls:"relation"},
  iiiint:{ch:"⨌",cls:"operator"},
  iiint:{ch:"∭",cls:"operator"},
  iint:{ch:"∬",cls:"operator"},
  implies:{ch:"⇒",cls:"relation"},
  in:{ch:"∈",cls:"relation"},
  infty:{ch:"∞",cls:"operator"},
  int:{ch:"∫",cls:"operator"},
  intercal:{ch:"⊺",cls:"operator"},
  iota:{ch:"ι",cls:"letter"},
  kappa:{ch:"κ",cls:"letter"},
  lambda:{ch:"λ",cls:"letter"},
  land:{ch:"∧",cls:"operator"},
  langle:{ch:"〈",cls:"operator"},
  lceil:{ch:"⌈",cls:"operator"},
  ldots:{ch:"…",cls:"operator"},
  le:{ch:"≤",cls:"relation"},
  leftarrow:{ch:"←",cls:"relation"},
  leftarrowtail:{ch:"↢",cls:"operator"},
  leftharpoondown:{ch:"↽",cls:"operator"},
  leftharpoonup:{ch:"↼",cls:"operator"},
  leftleftarrows:{ch:"⇇",cls:"operator"},
  leftrightarrow:{ch:"↔",cls:"relation"},
  leftrightsquigarrow:{ch:"↭",cls:"operator"},
  leftthreetimes:{ch:"⋋",cls:"operator"},
  leq:{ch:"≤",cls:"relation"},
  leqslant:{ch:"⩽",cls:"operator"},
  lessgtr:{ch:"≶",cls:"operator"},
  lesssim:{ch:"≲",cls:"operator"},
  lfloor:{ch:"⌊",cls:"operator"},
  lhd:{ch:"◁",cls:"operator"},
  ll:{ch:"≪",cls:"relation"},
  lll:{ch:"⋘",cls:"operator"},
  lneq:{ch:"⪇",cls:"operator"},
  lneqq:{ch:"⪋",cls:"operator"},
  lnot:{ch:"¬",cls:"operator"},
  lnsim:{ch:"⋦",cls:"operator"},
  longmapsto:{ch:"⟼",cls:"operator"},
  longrightarrow:{ch:"⟶",cls:"operator"},
  looparrowleft:{ch:"↫",cls:"operator"},
  looparrowright:{ch:"↬",cls:"operator"},
  lor:{ch:"∨",cls:"operator"},
  lozenge:{ch:"◊",cls:"operator"},
  lt:{ch:"<",cls:"operator"},
  ltimes:{ch:"⋉",cls:"operator"},
  maltese:{ch:"✠",cls:"operator"},
  mapsto:{ch:"↦",cls:"relation"},
  measuredangle:{ch:"∡",cls:"operator"},
  mho:{ch:"℧",cls:"letter"},
  mid:{ch:"∣",cls:"relation"},
  models:{ch:"⊨",cls:"relation"},
  mp:{ch:"∓",cls:"operator"},
  mu:{ch:"μ",cls:"letter"},
  multimap:{ch:"⊸",cls:"operator"},
  nLeftarrow:{ch:"⇍",cls:"operator"},
  nLeftrightarrow:{ch:"⇎",cls:"operator"},
  nRightarrow:{ch:"⇏",cls:"operator"},
  nabla:{ch:"∇",cls:"operator"},
  napprox:{ch:"≉",cls:"operator"},
  natural:{ch:"♮",cls:"operator"},
  ncong:{ch:"≇",cls:"operator"},
  ne:{ch:"≠",cls:"relation"},
  nearrow:{ch:"↗",cls:"relation"},
  neg:{ch:"¬",cls:"operator"},
  neq:{ch:"≠",cls:"relation"},
  nexists:{ch:"∄",cls:"operator"},
  ngeq:{ch:"≱",cls:"operator"},
  ngeqslant:{ch:"⪈",cls:"operator"},
  ni:{ch:"∋",cls:"relation"},
  nleftarrow:{ch:"↚",cls:"operator"},
  nleftrightarrow:{ch:"↮",cls:"operator"},
  nleq:{ch:"≰",cls:"operator"},
  nleqslant:{ch:"⪇",cls:"operator"},
  nmid:{ch:"∤",cls:"relation"},
  notin:{ch:"∉",cls:"relation"},
  nparallel:{ch:"∦",cls:"operator"},
  nrightarrow:{ch:"↛",cls:"operator"},
  nsim:{ch:"≁",cls:"operator"},
  nsubseteq:{ch:"⊈",cls:"operator"},
  nsupseteq:{ch:"⊉",cls:"operator"},
  nu:{ch:"ν",cls:"letter"},
  nvDash:{ch:"⊭",cls:"operator"},
  nvdash:{ch:"⊬",cls:"operator"},
  nwarrow:{ch:"↖",cls:"relation"},
  odot:{ch:"⊙",cls:"operator"},
  oint:{ch:"∮",cls:"operator"},
  omega:{ch:"ω",cls:"letter"},
  omicron:{ch:"ο",cls:"letter"},
  ominus:{ch:"⊖",cls:"operator"},
  oplus:{ch:"⊕",cls:"operator"},
  oslash:{ch:"⊘",cls:"operator"},
  otimes:{ch:"⊗",cls:"operator"},
  parallel:{ch:"∥",cls:"relation"},
  partial:{ch:"∂",cls:"operator"},
  perp:{ch:"⊥",cls:"relation"},
  phi:{ch:"φ",cls:"letter"},
  pi:{ch:"π",cls:"letter"},
  pitchfork:{ch:"⋔",cls:"operator"},
  pm:{ch:"±",cls:"operator"},
  prec:{ch:"≺",cls:"relation"},
  preceq:{ch:"≼",cls:"relation"},
  precsim:{ch:"≾",cls:"operator"},
  prime:{ch:"′",cls:"operator"},
  prod:{ch:"∏",cls:"operator"},
  propto:{ch:"∝",cls:"relation"},
  psi:{ch:"ψ",cls:"letter"},
  rangle:{ch:"〉",cls:"operator"},
  rceil:{ch:"⌉",cls:"operator"},
  restriction:{ch:"↾",cls:"operator"},
  rfloor:{ch:"⌋",cls:"operator"},
  rhd:{ch:"▷",cls:"operator"},
  rho:{ch:"ρ",cls:"letter"},
  rightarrow:{ch:"→",cls:"relation"},
  rightarrowtail:{ch:"↣",cls:"operator"},
  rightharpoondown:{ch:"⇁",cls:"operator"},
  rightharpoonup:{ch:"⇀",cls:"operator"},
  rightleftharpoons:{ch:"⇌",cls:"relation"},
  rightrightarrows:{ch:"⇉",cls:"operator"},
  rightsquigarrow:{ch:"⇝",cls:"operator"},
  rightthreetimes:{ch:"⋌",cls:"operator"},
  risingdotseq:{ch:"≓",cls:"operator"},
  rtimes:{ch:"⋊",cls:"operator"},
  searrow:{ch:"↘",cls:"relation"},
  sharp:{ch:"♯",cls:"operator"},
  sigma:{ch:"σ",cls:"letter"},
  sim:{ch:"∼",cls:"relation"},
  simeq:{ch:"≃",cls:"relation"},
  smile:{ch:"⌣",cls:"operator"},
  spadesuit:{ch:"♠",cls:"operator"},
  sphericalangle:{ch:"∢",cls:"operator"},
  sqcap:{ch:"⊓",cls:"operator"},
  sqcup:{ch:"⊔",cls:"operator"},
  square:{ch:"□",cls:"operator"},
  star:{ch:"⋆",cls:"operator"},
  subset:{ch:"⊂",cls:"relation"},
  subseteq:{ch:"⊆",cls:"relation"},
  subsetneq:{ch:"⊊",cls:"operator"},
  succ:{ch:"≻",cls:"relation"},
  succeq:{ch:"≽",cls:"relation"},
  succsim:{ch:"⋩",cls:"operator"},
  sum:{ch:"∑",cls:"operator"},
  supset:{ch:"⊃",cls:"relation"},
  supseteq:{ch:"⊇",cls:"relation"},
  supsetneq:{ch:"⊋",cls:"operator"},
  surd:{ch:"√",cls:"operator"},
  swarrow:{ch:"↙",cls:"relation"},
  tau:{ch:"τ",cls:"letter"},
  textasciicircum:{ch:"^",cls:"operator"},
  textasciitilde:{ch:"~",cls:"operator"},
  textbackslash:{ch:"\\",cls:"operator"},
  therefore:{ch:"∴",cls:"operator"},
  theta:{ch:"θ",cls:"letter"},
  times:{ch:"×",cls:"operator"},
  to:{ch:"→",cls:"relation"},
  top:{ch:"⊤",cls:"operator"},
  triangle:{ch:"△",cls:"operator"},
  triangledown:{ch:"▽",cls:"operator"},
  triangleleft:{ch:"◁",cls:"operator"},
  triangleq:{ch:"≜",cls:"operator"},
  triangleright:{ch:"▷",cls:"operator"},
  twoheadleftarrow:{ch:"↞",cls:"operator"},
  twoheadrightarrow:{ch:"↠",cls:"operator"},
  uparrow:{ch:"↑",cls:"relation"},
  updownarrow:{ch:"↕",cls:"relation"},
  upharpoonleft:{ch:"↿",cls:"operator"},
  upharpoonright:{ch:"↾",cls:"operator"},
  uplus:{ch:"⊎",cls:"operator"},
  upsilon:{ch:"υ",cls:"letter"},
  upuparrows:{ch:"⇈",cls:"operator"},
  vDash:{ch:"⊨",cls:"operator"},
  varepsilon:{ch:"ε",cls:"letter"},
  varnothing:{ch:"∅",cls:"letter"},
  varphi:{ch:"ϕ",cls:"letter"},
  varpi:{ch:"ϖ",cls:"letter"},
  varrho:{ch:"ϱ",cls:"letter"},
  varsigma:{ch:"ς",cls:"letter"},
  vartheta:{ch:"ϑ",cls:"letter"},
  vartriangle:{ch:"▵",cls:"operator"},
  vdash:{ch:"⊢",cls:"relation"},
  vdots:{ch:"⋮",cls:"operator"},
  vee:{ch:"∨",cls:"operator"},
  veebar:{ch:"⊻",cls:"operator"},
  vert:{ch:"|",cls:"operator"},
  wedge:{ch:"∧",cls:"operator"},
  wp:{ch:"℘",cls:"letter"},
  xi:{ch:"ξ",cls:"letter"},
  zeta:{ch:"ζ",cls:"letter"},
});

function tagFor(cls: MathClass): string {
  switch (cls) {
    case "letter": return "mi";
    case "digit": return "mn";
    case "open":
    case "close":
    case "punct":
    case "operator":
    case "relation": return "mo";
  }
}

function symbolMathml(cmd: string): string | null {
  const e = LATEX_SYMBOLS[cmd];
  if (!e) return null;
  return `<${tagFor(e.cls)}>${e.ch}</${tagFor(e.cls)}>`;
}

interface TexCursor2 { src: string; i: number; }

function skipWs2(c: TexCursor2): void { while (c.i < c.src.length && /\s/.test(c.src[c.i])) c.i++; }

/** Bungkus atom tunggal jadi mrow hanya bila bukan sudah mrow utuh. */
function wrapBase(base: string): string {
  return base.startsWith("<mrow>") && base.endsWith("</mrow>") ? base : `<mrow>${base}</mrow>`;
}

function buildGroup(c: TexCursor2): string {
  if (c.src[c.i] !== "{") throw new SyntaxError("group '{' diharapkan");
  c.i++;
  const out: string[] = [];
  while (c.i < c.src.length && c.src[c.i] !== "}") pushAtom(c, out);
  if (c.i >= c.src.length) throw new SyntaxError("group '{' belum ditutup");
  c.i++;
  return `<mrow>${out.join("")}</mrow>`;
}

function symbolClassOf(ch: string): MathClass {
  if (/[0-9]/.test(ch)) return "digit";
  if (/[a-zA-Z]/.test(ch)) return "letter";
  switch (ch) {
    case "+": case "-": case "*": case "/": case "·": case "±": return "operator";
    case "<": case ">": case "=": case "≤": case "≥": case "≠": return "relation";
    case "(": case "[": case "{": return "open";
    case ")": case "]": case "}": return "close";
    case ",": case ";": case ":": case "!": return "punct";
    default: return "operator";
  }
}

function scriptTarget(c: TexCursor2): string {
  const out: string[] = [];
  pushAtom(c, out);
  return out.length === 1 ? wrapBase(out[0]) : `<mrow>${out.join("")}</mrow>`;
}

function pushAtom(c: TexCursor2, out: string[]): void {
  skipWs2(c);
  const ch = c.src[c.i];
  if (ch === undefined) throw new SyntaxError("input berakhir mendadak");
  if (ch === "{") { out.push(buildGroup(c)); return; }
  if (ch === "}") throw new SyntaxError("'}' tidak terduga");
  if (ch === "^" || ch === "_") {
    c.i++;
    const script = scriptTarget(c);
    const base = out.pop() ?? "<mi>□</mi>";
    out.push(ch === "^" ? `<msup>${wrapBase(base)}${script}</msup>` : `<msub>${wrapBase(base)}${script}</msub>`);
    return;
  }
  if (ch === "\\") { out.push(buildCommand(c)); return; }
  c.i++;
  const cls = symbolClassOf(ch);
  out.push(`<${tagFor(cls)}>${ch}</${tagFor(cls)}>`);
}

function buildCommand(c: TexCursor2): string {
  const cmd = readCommand(c);
  if (cmd === "frac" || cmd === "dfrac" || cmd === "tfrac" || cmd === "cfrac") {
    return `<mfrac>${scriptTarget(c)}${scriptTarget(c)}</mfrac>`;
  }
  if (cmd === "binom") {
    return `<mrow><mo>(</mo><mfrac linethickness="0">${scriptTarget(c)}${scriptTarget(c)}</mfrac><mo>)</mo></mrow>`;
  }
  if (cmd === "sqrt") {
    skipWs2(c);
    if (c.src[c.i] === "[") {
      const close = c.src.indexOf("]", c.i);
      if (close < 0) throw new SyntaxError("opsi '] ' akar tidak ditutup");
      const index = c.src.slice(c.i + 1, close).trim();
      c.i = close + 1;
      return `<mroot>${scriptTarget(c)}<mrow>${index}</mrow></mroot>`;
    }
    return `<msqrt>${scriptTarget(c)}</msqrt>`;
  }
  if (cmd === "hat" || cmd === "widehat" || cmd === "bar" || cmd === "dot" ||
      cmd === "ddot" || cmd === "tilde" || cmd === "widetilde" || cmd === "vec" ||
      cmd === "overline" || cmd === "underline") {
    const accent: Record<string, string> = {
      hat: "^", widehat: "^", bar: "‾", dot: "˙", ddot: "¨", tilde: "~",
      widetilde: "~", vec: "→", overline: "‾", underline: "_",
    };
    return `<mover>${scriptTarget(c)}<mo>${accent[cmd]}</mo></mover>`;
  }
  if (cmd === "mathbb") return `<mi mathvariant="double-struck">${plainArg(c)}</mi>`;
  if (cmd === "text" || cmd === "mathrm") return `<mtext>${plainArg(c)}</mtext>`;
  if (cmd === "mathbf") return `<mi mathvariant="bold">${plainArg(c)}</mi>`;
  if (cmd === "mathit") return `<mi mathvariant="italic">${plainArg(c)}</mi>`;
  if (cmd === "mathsf") return `<mi mathvariant="sans-serif">${plainArg(c)}</mi>`;
  if (cmd === "operatorname") return `<mi mathvariant="normal">${plainArg(c)}</mi>`;
  if (cmd === "begin") return buildMatrix(c);
  if (cmd === "end") throw new SyntaxError("\\end tanpa \\begin");
  if (cmd === "quad" || cmd === "qquad") {
    return `<mspace width="${cmd === "quad" ? "1em" : "2em"}"/>`;
  }
  if ([",", ";", ":", "!", " "].includes(cmd)) return `<mspace width="0.2em"/>`;
  if (cmd === "{" || cmd === "}") return `<mo>${cmd}</mo>`;
  if (cmd === "left" || cmd === "right") {
    skipWs2(c);
    const d = c.src[c.i];
    if (d === undefined) throw new SyntaxError("delimiter hilang setelah \\left/\\right");
    c.i++;
    if (d === "\\") return `<mo>${readCommand(c)}</mo>`;
    return d === "." ? "" : `<mo>${d}</mo>`;
  }
  const sym = symbolMathml(cmd);
  if (sym) return sym;
  throw new SyntaxError(`UnsupportedCommand: \\${cmd}`);
}

function plainArg(c: TexCursor2): string {
  skipWs2(c);
  let out = "";
  if (c.src[c.i] === "{") {
    c.i++;
    while (c.i < c.src.length && c.src[c.i] !== "}") {
      out += c.src[c.i];
      c.i++;
    }
    if (c.i >= c.src.length) throw new SyntaxError("group '{' belum ditutup");
    c.i++;
    return out;
  }
  if (c.src[c.i] === "\\") {
    const cmd = readCommand(c);
    const e = LATEX_SYMBOLS[cmd];
    return e ? e.ch : cmd;
  }
  const ch = c.src[c.i];
  if (ch === undefined) throw new SyntaxError("argumen hilang");
  c.i++;
  return ch;
}

function buildMatrix(c: TexCursor2): string {
  skipWs2(c);
  if (c.src[c.i] !== "{") throw new SyntaxError("nama environment hilang");
  const nameEnd = c.src.indexOf("}", c.i);
  if (nameEnd < 0) throw new SyntaxError("nama environment tidak ditutup");
  const env = c.src.slice(c.i + 1, nameEnd);
  const known = ["matrix", "pmatrix", "bmatrix", "Bmatrix", "vmatrix", "Vmatrix", "cases", "array", "smallmatrix"];
  if (!known.includes(env)) throw new SyntaxError(`UnknownEnvironment: ${env}`);
  c.i = nameEnd + 1;
  const openD: Record<string, string> = { pmatrix: "(", bmatrix: "[", Bmatrix: "{" };
  const closeD: Record<string, string> = { pmatrix: ")", bmatrix: "]", Bmatrix: "}" };
  const barD: Record<string, boolean> = { vmatrix: true, Vmatrix: true };
  let body = "";
  let cellArr: string[] = [];
  let row = "";
  const flushCell = (): void => {
    row += `<mtd>${cellArr.join("")}</mtd>`;
    cellArr = [];
  };
  const flushRow = (): void => {
    flushCell();
    body += `<mtr>${row}</mtr>`;
    row = "";
  };
  let ended = false;
  while (c.i < c.src.length) {
    skipWs2(c);
    if (c.src.startsWith("\\end", c.i)) {
      c.i += 4;
      skipWs2(c);
      if (c.src[c.i] !== "{") throw new SyntaxError("\\end tanpa nama");
      const endName = c.src.indexOf("}", c.i);
      if (c.src.slice(c.i + 1, endName) !== env) {
        throw new SyntaxError(`\\end tidak cocok dengan \\begin{${env}}`);
      }
      c.i = endName + 1;
      ended = true;
      break;
    }
    const ch = c.src[c.i];
    if (ch === "&") { c.i++; flushCell(); continue; }
    if (ch === "\\") {
      const save = c.i;
      const cmd = readCommand(c);
      if (cmd === "\\") { flushRow(); continue; }
      c.i = save;
      pushAtom(c, cellArr);
      continue;
    }
    if (ch === "}") throw new SyntaxError("environment tidak ditutup \\end");
    pushAtom(c, cellArr);
  }
  if (!ended) throw new SyntaxError("environment tidak ditutup \\end");
  flushRow();
  let table = `<mtable>${body}</mtable>`;
  if (env in openD) table = `<mo>${openD[env]}</mo>${table}<mo>${closeD[env]}</mo>`;
  if (barD[env]) table = `<mo>∣</mo>${table}<mo>∣</mo>`;
  return `<mrow>${table}</mrow>`;
}

/** Konversi kode LaTeX subset -> markup MathML Presentation
 * (mirror `latex_to_mathml` Rust; output `<math><mrow>...</mrow></math>`). */
export function latexToMathml(tex: string): string {
  const c: TexCursor2 = { src: tex, i: 0 };
  const out: string[] = [];
  while (true) {
    skipWs2(c);
    if (c.i >= c.src.length) break;
    pushAtom(c, out);
  }
  return `<math><mrow>${out.join("")}</mrow></math>`;
}

// --- konverter MathML -> LaTeX (mirror `remanim_math::mathml::mathml_to_latex`) ---

function decodeEntities(s: string): string {
  const named: Record<string, string> = {
    lt: "<", gt: ">", amp: "&", quot: "\"", apos: "'",
    InvisibleTimes: "⁢", ApplyFunction: "⁡", thinsp: " ",
  };
  return s.replace(/&(#x?[0-9a-fA-F]+|[a-zA-Z]+);/g, (_m, body: string) => {
    if (body[0] === "#") {
      const code = body[1] === "x" || body[1] === "X"
        ? parseInt(body.slice(2), 16)
        : parseInt(body.slice(1), 10);
      return Number.isFinite(code) ? String.fromCodePoint(code) : _m;
    }
    return named[body] ?? _m;
  });
}

function mathmlNodeToLatex(tag: string, text: string, children: string[]): string {
  switch (tag) {
    case "mi": case "mn": case "mo": case "mtext": case "ms":
      return children[0] ?? text;
    case "mfrac": {
      if (children.length < 2) throw new SyntaxError("mfrac butuh 2 anak");
      return `\\frac{${children[0]}}{${children[1]}}`;
    }
    case "msqrt": return `\\sqrt{${children.join("")}}`;
    case "mroot": {
      if (children.length < 2) throw new SyntaxError("mroot butuh 2 anak");
      return `\\sqrt[${children[1]}]{${children[0]}}`;
    }
    case "msub": {
      if (children.length < 2) throw new SyntaxError("msub butuh 2 anak");
      return `${children[0]}_{${children[1]}}`;
    }
    case "msup": {
      if (children.length < 2) throw new SyntaxError("msup butuh 2 anak");
      return `${children[0]}^{${children[1]}}`;
    }
    case "msubsup": {
      if (children.length < 3) throw new SyntaxError("msubsup butuh 3 anak");
      return `${children[0]}_{${children[1]}}^{${children[2]}}`;
    }
    case "munder": {
      if (children.length < 2) throw new SyntaxError("munder butuh 2 anak");
      return `${children[0]}_{${children[1]}}`;
    }
    case "mover": {
      if (children.length < 2) throw new SyntaxError("mover butuh 2 anak");
      return `${children[0]}^{${children[1]}}`;
    }
    case "mrow": case "math": case "mstyle": case "mphantom":
      return children.join("");
    case "mspace": return "\\,";
    case "mtable": {
      const rows = children.map((r) => r.replace(/^<mtr>/, "").replace(/<\/mtr>$/, ""));
      return `\\begin{matrix}${rows.join("\\\\")}\\end{matrix}`;
    }
    default: return children.join("") + text;
  }
}

/** Konversi markup MathML Presentation -> kode LaTeX subset
 * (mirror `mathml_to_latex` Rust; support mi/mn/mo/mtext/mfrac/msqrt/mroot/
 * msub/msup/msubsup/munder/mover/mrow/mstyle/mphantom/mtable/mspace). */
export function mathmlToLatex(ml: string): string {
  const stack: Array<{ tag: string; children: string[]; text: string }> = [
    { tag: "#doc", children: [], text: "" },
  ];
  let i = 0;
  const isTag = /[a-zA-Z]/;
  while (i < ml.length) {
    const lt = ml.indexOf("<", i);
    if (lt < 0) {
      stack[stack.length - 1].text += decodeEntities(ml.slice(i));
      break;
    }
    if (lt > i) stack[stack.length - 1].text += decodeEntities(ml.slice(i, lt));
    if (ml.startsWith("<!--", lt)) {
      const end = ml.indexOf("-->", lt);
      if (end < 0) throw new SyntaxError("komentar tidak ditutup");
      i = end + 3;
      continue;
    }
    const gt = ml.indexOf(">", lt);
    if (gt < 0) throw new SyntaxError("tag tidak ditutup");
    const raw = ml.slice(lt + 1, gt);
    if (raw.startsWith("/")) {
      // closing tag — elemen teks (mi/mn/mo/mtext/ms) memakai isi teksnya,
      // kontainer memakai daftar anak yang sudah terkonversi ke LaTeX.
      const name = raw.slice(1).trim();
      let top = stack.pop();
      while (top && top.tag !== name && stack.length > 0) top = stack.pop();
      if (!top || top.tag !== name) throw new SyntaxError(`</${name}> tanpa pembuka`);
      let value: string;
      if (top.tag === "mtext") value = top.text.trim();
      else if (top.tag === "mi" || top.tag === "mn" || top.tag === "mo" || top.tag === "ms") {
        value = top.text;
      } else {
        value = mathmlNodeToLatex(top.tag, top.text.trim(), top.children);
      }
      stack[stack.length - 1].children.push(value);
      i = gt + 1;
      continue;
    }
    const name = raw.split(/[\s/]/)[0];
    if (!isTag.test(name)) throw new SyntaxError(`tag tidak valid: ${name}`);
    if (raw.endsWith("/")) {
      // self-closing (mspace, misalnya)
      stack[stack.length - 1].children.push(mathmlNodeToLatex(name, "", []));
      i = gt + 1;
      continue;
    }
    stack.push({ tag: name, children: [], text: "" });
    i = gt + 1;
  }
  if (stack.length !== 1) throw new SyntaxError("markup MathML tidak seimbang");
  return stack[0].children.join("") + stack[0].text;
}

// ---------------------------------------------------------------------------
// Warna Manim (v1.0.4) — mirror `remanim_core::colors` (palet ManimCE penuh,
// hex diekstraksi otomatis dari sumber Rust — jangan edit manual per warna)
// ---------------------------------------------------------------------------

/** Warna hex `#RRGGBB` (padanan `Rgba` Rust dengan alpha penuh). */
export type ManimColor = string;

/** Palet warna Manim lengkap — nama persis namespace Manim (alias
 * `GREY`/`GRAY`, `LIGHT_*`, `DARK_*`, `PURE_*` ikut terdaftar). */
export const MANIM_COLORS: Readonly<Record<string, ManimColor>> = Object.freeze({
// 85 warna (hex) — hasil ekstraksi otomatis dari colors.rs
  BLACK: "#000000",
  BLUE: "#58C4DD",
  BLUE_A: "#C7E9F1",
  BLUE_B: "#9CDCEB",
  BLUE_C: "#58C4DD",
  BLUE_D: "#29ABCA",
  BLUE_E: "#236B8E",
  DARKER_GRAY: "#222222",
  DARKER_GREY: "#222222",
  DARK_BLUE: "#236B8E",
  DARK_BROWN: "#8B4513",
  DARK_GRAY: "#444444",
  DARK_GREY: "#444444",
  GOLD: "#F0AC5F",
  GOLD_A: "#F7C797",
  GOLD_B: "#F9B775",
  GOLD_C: "#F0AC5F",
  GOLD_D: "#E1A158",
  GOLD_E: "#C78D46",
  GRAY: "#888888",
  GRAY_A: "#DDDDDD",
  GRAY_B: "#BBBBBB",
  GRAY_BROWN: "#736357",
  GRAY_C: "#888888",
  GRAY_D: "#444444",
  GRAY_E: "#222222",
  GREEN: "#83C167",
  GREEN_A: "#C9E2AE",
  GREEN_B: "#A6CF8C",
  GREEN_C: "#83C167",
  GREEN_D: "#77B05D",
  GREEN_E: "#699C52",
  GREY: "#888888",
  GREY_A: "#DDDDDD",
  GREY_B: "#BBBBBB",
  GREY_BROWN: "#736357",
  GREY_C: "#888888",
  GREY_D: "#444444",
  GREY_E: "#222222",
  LIGHTER_GRAY: "#DDDDDD",
  LIGHTER_GREY: "#DDDDDD",
  LIGHT_BROWN: "#CD853F",
  LIGHT_GRAY: "#BBBBBB",
  LIGHT_GREY: "#BBBBBB",
  LIGHT_PINK: "#DC75CD",
  MAROON: "#C55F73",
  MAROON_A: "#ECABC1",
  MAROON_B: "#EC92AB",
  MAROON_C: "#C55F73",
  MAROON_D: "#A24D61",
  MAROON_E: "#94424F",
  MAROON_X: "#C55F73",
  ORANGE: "#FF862F",
  PINK: "#D147BD",
  PURE_BLUE: "#0000FF",
  PURE_CYAN: "#00FFFF",
  PURE_GREEN: "#00FF00",
  PURE_MAGENTA: "#FF00FF",
  PURE_RED: "#FF0000",
  PURE_YELLOW: "#FFFF00",
  PURPLE: "#9A72AC",
  PURPLE_A: "#CAA3E8",
  PURPLE_B: "#B189C6",
  PURPLE_C: "#9A72AC",
  PURPLE_D: "#715582",
  PURPLE_E: "#644172",
  RED: "#FC6255",
  RED_A: "#F7A1A3",
  RED_B: "#FF8080",
  RED_C: "#FC6255",
  RED_D: "#E65A4C",
  RED_E: "#CF5044",
  TEAL: "#5CD0B3",
  TEAL_A: "#ACEAD7",
  TEAL_B: "#76DDC0",
  TEAL_C: "#5CD0B3",
  TEAL_D: "#55C1A7",
  TEAL_E: "#49A88F",
  WHITE: "#FFFFFF",
  YELLOW: "#F7D96F",
  YELLOW_A: "#FFF1B6",
  YELLOW_B: "#FFEA94",
  YELLOW_C: "#F7D96F",
  YELLOW_D: "#F4D345",
  YELLOW_E: "#E8C11C",
});

/** Parse hex `#RRGGBB` / `RRGGBB` / `#RRGGBBAA` / `RRGGBBAA` (case-insensitive)
 * menjadi tuple [r, g, b, a] 0..1 — mirror `hex_to_rgb` (versi throwing). */
export function hexToRgb(hex: string): [number, number, number, number] {
  const h = hex.startsWith("#") ? hex.slice(1) : hex;
  if (h.length !== 6 && h.length !== 8) {
    throw new TypeError(`hex tidak valid: ${hex} (harus #RRGGBB atau #RRGGBBAA)`);
  }
  if (!/^[0-9a-fA-F]+$/.test(h)) {
    throw new TypeError(`hex tidak valid: ${hex} (karakter bukan hex)`);
  }
  const v = parseInt(h, 16);
  if (h.length === 6) {
    return [((v >> 16) & 0xFF) / 255, ((v >> 8) & 0xFF) / 255, (v & 0xFF) / 255, 1];
  }
  return [((v >> 24) & 0xFF) / 255, ((v >> 16) & 0xFF) / 255, ((v >> 8) & 0xFF) / 255, (v & 0xFF) / 255];
}

function rgbaByte(v: number): number {
  return Math.max(0, Math.min(255, Math.round(v * 255)));
}

/** Tuple RGBA 0..1 -> hex `#RRGGBB` (alpha diabaikan — mirror `rgb_to_hex`). */
export function rgbToHex(
  rgb: readonly [number, number, number] | readonly [number, number, number, number],
): ManimColor {
  const [r, g, b] = rgb;
  const byte = (x: number): string => rgbaByte(x).toString(16).toUpperCase().padStart(2, "0");
  return `#${byte(r)}${byte(g)}${byte(b)}`;
}

/** Interpolasi linier per komponen RGB (mirror `interpolate_color`). */
export function interpolateColor(a: ManimColor, b: ManimColor, alpha: number): ManimColor {
  finite([alpha], "alpha");
  const ca = hexToRgb(a), cb = hexToRgb(b);
  const t = alpha;
  return rgbToHex([
    ca[0] + (cb[0] - ca[0]) * t,
    ca[1] + (cb[1] - ca[1]) * t,
    ca[2] + (cb[2] - ca[2]) * t,
  ]);
}

/** Gradient linier antar beberapa warna "stop" (mirror `color_gradient`):
 * `n` warna dengan stop tersebar merata pada alpha 0..1; tiap segmen
 * diinterpolasi linier per komponen RGB. n=0 / colors kosong -> [];
 * satu warna -> diulang n kali. */
export function colorGradient(colors: readonly ManimColor[], n: number): ManimColor[] {
  if (!Number.isFinite(n) || n < 0 || !Number.isInteger(n)) {
    throw new RangeError("n harus integer non-negatif");
  }
  if (n === 0 || colors.length === 0) return [];
  if (colors.length === 1) return new Array<ManimColor>(n).fill(colors[0]);
  const m = colors.length;
  const out: ManimColor[] = [];
  for (let i = 0; i < n; i++) {
    const alpha = n === 1 ? 0 : i / (n - 1);
    const pos = alpha * (m - 1);
    const seg = Math.min(Math.floor(pos), m - 2);
    const t = pos - seg;
    out.push(interpolateColor(colors[seg], colors[seg + 1], t));
  }
  return out;
}

/** Lookup nama warna case-insensitive (padanan `color_by_name`).
 * Nama tidak dikenal -> undefined. */
export function colorByName(name: string): ManimColor | undefined {
  return MANIM_COLORS[name] ?? MANIM_COLORS[name.toUpperCase()];
}
