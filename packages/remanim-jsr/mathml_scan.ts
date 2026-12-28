//! Scanner mtable MathML (mirror `mathml_matrix_info` Rust).
//! (Dipecah dari structure.ts — verbatim.)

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
