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
  "alpha","beta","gamma","delta","epsilon","varepsilon","zeta","eta","theta","vartheta",
  "iota","kappa","lambda","mu","nu","xi","omicron","pi","varpi","rho","varrho","sigma",
  "varsigma","tau","upsilon","phi","varphi","chi","psi","omega","Gamma","Delta","Theta",
  "Lambda","Xi","Pi","Sigma","Upsilon","Phi","Psi","Omega","pm","mp","times","cdot","div",
  "star","ast","oplus","ominus","otimes","odot","cup","cap","bigcup","bigcap","sqcup",
  "sqcap","uplus","wedge","vee","dagger","ddagger","bullet","diamond","bigcirc","le","leq",
  "ge","geq","ne","neq","approx","equiv","sim","simeq","cong","propto","prec","succ",
  "preceq","succeq","subset","supset","subseteq","supseteq","in","notin","ni","ll","gg",
  "models","vdash","dashv","parallel","perp","mid","nmid","nleq","ngeq","infty","sum",
  "prod","coprod","int","iint","iiint","oint","bigoplus","bigotimes","partial","nabla",
  "angle","triangle","surd","circ","degree","deg","prime","rightarrow","to","leftarrow",
  "gets","leftrightarrow","Rightarrow","Leftarrow","Leftrightarrow","iff","implies",
  "longrightarrow","mapsto","uparrow","downarrow","updownarrow","nearrow","searrow",
  "swarrow","nwarrow","hookrightarrow","hookleftarrow","rightleftharpoons","ldots","dots",
  "dotsc","dotsb","cdots","vdots","ddots","forall","exists","nexists","neg","lnot","land",
  "lor","therefore","because","emptyset","varnothing","hbar","ell","wp","Re","Im","aleph",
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
