//! Scanner LaTeX inti (SYMBOL_COMMANDS + countAtom + parseMatrixBody).
//! (Dipecah dari structure.ts — verbatim.)

//! Scanner struktur LaTeX/MathML (port parser subset — deterministik).
//! (Dipecah dari mod.ts — verbatim.)

const finite = (values: readonly number[], label = "values"): void => {
  if (!values.every(Number.isFinite)) throw new TypeError(`${label} must contain only finite numbers`);
};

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

export interface TexCursor { src: string; i: number; }

export function skipWs(c: TexCursor): void { while (c.i < c.src.length && /\s/.test(c.src[c.i])) c.i++; }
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
export function countAtom(c: TexCursor): number {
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
        throw new SyntaxError(`\\end tidak cocok dengan \\begin{\${env}}`);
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
