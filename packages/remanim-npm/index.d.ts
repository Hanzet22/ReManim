/** ReManim native Node.js API. Linux x64 GNU/glibc binary.
 * v1.0.2: kamera 3D, timing LaggedStart, counter struktur LaTeX/MathML.
 * v1.0.3: probe backend GPU headless (OpenGL/Vulkan) + evaluator K
 * embedded ("kmini") + status bahasa program matematika. */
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

/** v1.0.3 — GPU headless & program matematika.
 * gpuBackendNames: satu entri per device GPU terdeteksi ("OpenGL"/"Vulkan",
 * urutan probe sama seperti CLI `gpu-probe`); array kosong bila tanpa GPU
 * (pipeline render otomatis fallback CPU raster).
 * gpuProbeCount: jumlah device GPU (0 = tanpa GPU).
 * kEvalStr: evaluasi ekspresi K via evaluator embedded "kmini" (murni Rust,
 * kanan-ke-kiri ala K asli, tanpa binary eksternal) — hasil teks ala REPL;
 * error evaluasi melempar Exception.
 * progLangs: status semua bahasa program matematika "lang:available"
 * ("k:true" selalu; haskell/j/lean/pascal/perl tergantung binary di PATH). */
export declare function gpuBackendNames():string[];
export declare function gpuProbeCount():number;
export declare function kEvalStr(code:string):string;
export declare function progLangs():string[];
