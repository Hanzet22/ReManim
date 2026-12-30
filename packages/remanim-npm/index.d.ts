/** ReManim native Node.js API. Linux x64 GNU/glibc binary.
 * v1.0.2: tambah kamera 3D, timing LaggedStart, dan counter struktur
 * LaTeX/MathML (parity subset dengan JSR).
 * v1.0.3: tambah evaluator bahasa matematika (Haskell/J/K/Lean/Pascal/Perl,
 * native remanim-lang) + introspeksi bytecode K (kvm). */
export type Point3 = readonly [number, number, number];
export declare function version(): string;
export declare function lineLength(x1:number,y1:number,z1:number,x2:number,y2:number,z2:number):number;
export declare function circleCurveCount(radius:number):number;
export declare function cubicBezierPoint(p0x:number,p0y:number,p0z:number,p1x:number,p1y:number,p1z:number,p2x:number,p2y:number,p2z:number,p3x:number,p3y:number,p3z:number,t:number):Point3;
export declare function cubicBezierTangent(p0x:number,p0y:number,p0z:number,p1x:number,p1y:number,p1z:number,p2x:number,p2y:number,p2z:number,p3x:number,p3y:number,p3z:number,t:number):Point3;
export declare function linear(t:number):number;
export declare function smooth(t:number):number;
export declare function easeInOut(t:number):number;
export declare function easeOutCubic(t:number):number;
export declare function thereAndBack(t:number):number;
export declare function rushInto(t:number):number;
export declare function rushFrom(t:number):number;
export declare function wiggle(t:number,wiggles:number):number;

/** v1.0.2 — timing LaggedStart & kamera 3D */
export declare function thereAndBackWithPause(t:number,pauseRatio:number):number;
export declare function laggedStartTimes(count:number,lagRatio:number,runTime:number):number[];
export declare function cameraProject(
  theta:number,phi:number,distance:number,focalDistance:number,
  zoom:number,perspective:boolean,x:number,y:number,z:number,
):Point3;
export declare function cameraDepth(theta:number,phi:number,distance:number,x:number,y:number,z:number):number;

/** v1.0.2 — konstanta 3D mobject & morph helper */
export declare function surfaceQuadCount(resU:number,resV:number):number;
export declare function sphereQuadCount(resTheta:number,resPhi:number):number;
export declare function torusQuadCount(resU:number,resV:number):number;
export declare function cubeFaceCount():number;
export declare function alignCurveCount(curvesA:number,curvesB:number):number;

/** v1.0.2 — counter struktur math (parser bawaan, deterministik) */
export declare function latexGlyphCount(tex:string):number;
export declare function mathmlGlyphCount(mathml:string):number;
export declare function latexMatrixInfo(tex:string):number[]|null;

/** v1.0.3 — evaluator bahasa matematika (native remanim-lang).
 * Hasil = `Display` `LangValue` (Int/Real/Bool/Str/List/Matrix/Unit/Func).
 * Bahasa tidak dikenal / error evaluasi -> Error dengan pesan interpreter. */
export declare function langLanguages():string[];
export declare function langEval(language:string, source:string):string;
export declare function langEvalLatex(language:string, source:string):string;
export declare function langEvalSummary(language:string, source:string):string;
export declare function haskellEval(source:string):string;
export declare function jEval(source:string):string;
export declare function kEval(source:string):string;
export declare function leanEval(source:string):string;
export declare function pascalEval(source:string):string;
export declare function perlEval(source:string):string;

/** v1.0.3 — introspeksi bytecode K (kompiler + disassembler kvm) */
export declare function kvmDisassemble(source:string):string;
export declare function kvmOpCount(source:string):number;

/** v1.0.4 — konverter LaTeX <-> MathML (remanim-math, native).
 * Error parse -> Error. */
export declare function latexToMathml(tex:string):string;
export declare function mathmlToLatex(mathml:string):string;

/** v1.0.4 — validasi gaya-KaTeX: resolve tanpa error, else Error dengan
 * kind/posisi + saran Levenshtein. */
export declare function validateKatex(src:string):void;
