//! Publik API scanner struktur LaTeX (mirror `latex_glyph_count` /
//! `latex_matrix_info` di npm native addon).
//! (Dipecah dari structure.ts — verbatim.)

import { countAtom, skipWs } from "./tex_scan.ts";
import type { TexCursor } from "./tex_scan.ts";

const finite = (values: readonly number[], label = "values"): void => {
  if (!values.every(Number.isFinite)) throw new TypeError(`${label} must contain only finite numbers`);
};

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
    const endIdx = tex.indexOf(`\\end{\${env}}`, close);
    if (endIdx < 0) throw new SyntaxError(`\\end{\${env}} tidak ditemukan`);
    const body = tex.slice(close + 1, endIdx);
    const rows = body.split("\\\\");
    const nRows = rows.length;
    const nCols = Math.max(...rows.map((r) => r.split("&").length));
    return [nRows, nCols, delim];
  }
  return null;
}
