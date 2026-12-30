//! **Kompiler bytecode + VM** untuk bahasa K (`crate::klang`).
//!
//! Pipeline: sumber K -> AST (`klang::parse_program`) -> [`KBytecode`]
//! ([`compile`] / [`compile_ast`]) -> [`Kvm::run`] (mesin stack).
//!
//! ## Desain
//! - [`Op`] — instruksi stack-based: PushConst/PushFunc, LoadName/StoreName,
//!   aritmetika & perbandingan scalar-with-extension, monad K, Take/Drop/
//!   Reshape/Decode (diad array), Not/Stringify/Bits (monad tambahan),
//!   MakeList, CallFunc/CallValue (lambda + primitive-as-callable),
//!   Each/Over/Scan/EachLeft/EachRight, Jmp/JmpIfFalse (untuk `$[c;t;f]`),
//!   Return.
//! - [`KBytecode`] — { ops, consts: Vec<LangValue>, names, funcs (lambda
//!   terkompilasi), params }. Konstanta `Func("lambda:i")` / `Func("prim:v")`
//!   merepresentasikan callable.
//! - [`Kvm`] — stack VM iteratif (frame call stack eksplisit, bukan rekursi
//!   Rust) dengan **step budget** (default 1.000.000 ops → error
//!   "step limit exceeded") untuk mencegah infinite loop.
//! - [`disassemble`] — listing readable per-op.

use crate::{LangError, LangValue};
use crate::klang::{parse_program, KExpr};

/// Satu instruksi VM K (stack-based).
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// Push konstanta `consts[idx]`.
    PushConst(usize),
    /// Load nilai nama `names[idx]`.
    LoadName(usize),
    /// Store top-of-stack ke `names[idx]` (nilai tetap di stack).
    StoreName(usize),
    // dyadic scalar (dengan extension list):
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Max,
    Min,
    Eq,
    /// `~` match (deep equality).
    Match,
    Lt,
    Gt,
    Le,
    Ge,
    Join,
    /// `#` / `{.` dyadic — take (siklus bila n > panjang; negatif = dari akhir).
    Take,
    /// `_` / `}.` dyadic — drop.
    Drop,
    /// `$` dyadic — reshape (1-D -> List, 2-D -> Matrix).
    Reshape,
    /// `#.` dyadic — decode basis: `2 #. 1 0 1` = 5.
    Decode,
    // monadic:
    Neg,
    Sqrt,
    Abs,
    Floor,
    Ceil,
    Log,
    Exp,
    Count,
    Reverse,
    /// `*` monadic — first item.
    First,
    /// `,` monadic — enlist.
    Enlist,
    /// `&` monadic — where (indeks nonzero).
    Where,
    /// `!` monadic — enum `0..n-1`.
    Enum,
    /// `~` monadic — not (0/1).
    Not,
    /// `$` monadic — stringisasi nilai.
    Stringify,
    /// `#:` monadic — bits antibase-2: `#: 5` = `1 0 1`.
    Bits,
    /// Pop n nilai -> List.
    MakeList(usize),
    /// Pop callable + argc argumen, panggil (lambda/primitive).
    CallValue(usize),
    /// Panggil lambda `funcs[fidx]` dengan argc argumen (call statis).
    CallFunc(usize, usize),
    /// Each `'`: pop argc list + callable -> list hasil.
    Each(usize),
    /// Each-left `\:`: pop y, x, callable; hasil_i = f(x_i, y).
    EachLeft,
    /// Each-right `/:`: pop y, x, callable; hasil_j = f(x, y_j).
    EachRight,
    /// Over `/`: fold kiri tanpa seed (elemen pertama = seed).
    Over,
    /// Over dengan seed.
    OverSeed,
    /// Scan `\`: prefix hasil fold tanpa seed.
    Scan,
    /// Scan dengan seed.
    ScanSeed,
    /// Lompat absolut ke `usize` target.
    Jmp(usize),
    /// Pop kondisi; lompat bila falsy (Bool false / Int 0).
    JmpIfFalse(usize),
    /// Kembalikan dari frame lambda.
    Return,
}

/// Program bytecode K.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KBytecode {
    /// Instruksi utama.
    pub ops: Vec<Op>,
    /// Tabel konstanta (LangValue, termasuk Func callable).
    pub consts: Vec<LangValue>,
    /// Tabel nama terintern.
    pub names: Vec<String>,
    /// Lambda terkompilasi (nested juga di sini).
    pub funcs: Vec<KBytecode>,
    /// Nama parameter fungsi ini (implisit x y z bila lambda tanpa `[..]`).
    pub params: Vec<String>,
}

impl KBytecode {
    fn intern_const(&mut self, v: LangValue) -> usize {
        if let Some(i) = self.consts.iter().position(|c| c == &v) {
            return i;
        }
        self.consts.push(v);
        self.consts.len() - 1
    }
    fn intern_name(&mut self, s: &str) -> usize {
        if let Some(i) = self.names.iter().position(|n| n == s) {
            return i;
        }
        self.names.push(s.to_string());
        self.names.len() - 1
    }
}

fn kerr(msg: impl Into<String>, pos: usize, line: usize) -> LangError {
    LangError {
        message: msg.into(),
        position: pos,
        line,
    }
}

/// Kompilasi sumber K lengkap: parse -> bytecode.
pub fn compile(source: &str) -> Result<KBytecode, LangError> {
    let stmts = parse_program(source)?;
    compile_ast(&stmts)
}

/// Kompilasi AST K (daftar statement) menjadi bytecode.
pub fn compile_ast(stmts: &[KExpr]) -> Result<KBytecode, LangError> {
    let mut cb = Compiler::default();
    if stmts.is_empty() {
        let unit = cb.intern_const(LangValue::Unit);
        cb.push(Op::PushConst(unit));
    } else {
        for s in stmts {
            cb.expr(s)?;
        }
    }
    cb.push(Op::Return);
    Ok(cb.finish())
}

#[derive(Default)]
struct Compiler {
    bc: KBytecode,
    /// path dari root (indeks funcs berantai) untuk id lambda absolut.
    path: Vec<usize>,
}

impl Compiler {
    fn push(&mut self, op: Op) {
        self.bc.ops.push(op);
    }
    fn intern_const(&mut self, v: LangValue) -> usize {
        self.bc.intern_const(v)
    }
    fn intern_name(&mut self, s: &str) -> usize {
        self.bc.intern_name(s)
    }
    fn finish(self) -> KBytecode {
        self.bc
    }

    /// Kompilasi body lambda ke funcs[], kembalikan id absolut ("lambda:0:2").
    fn push_lambda(
        &mut self,
        params: &Option<Vec<String>>,
        body: &[KExpr],
    ) -> Result<String, LangError> {
        let fidx = self.bc.funcs.len();
        let mut sub = Compiler {
            path: {
                let mut p = self.path.clone();
                p.push(fidx);
                p
            },
            ..Compiler::default()
        };
        for s in body {
            sub.expr(s)?;
        }
        sub.push(Op::Return);
        let mut f = sub.finish();
        f.params = match params {
            Some(ns) => ns.clone(),
            None => vec!["x".into(), "y".into(), "z".into()],
        };
        self.bc.funcs.push(f);
        Ok(format!(
            "lambda:{}",
            self.path
                .iter()
                .chain(std::iter::once(&fidx))
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(":")
        ))
    }

    fn expr(&mut self, e: &KExpr) -> Result<(), LangError> {
        match e {
            KExpr::Lit(v) => {
                let i = self.intern_const(v.clone());
                self.push(Op::PushConst(i));
            }
            KExpr::List(items) => {
                for it in items {
                    self.expr(it)?;
                }
                self.push(Op::MakeList(items.len()));
            }
            KExpr::Name(n) => {
                let i = self.intern_name(n);
                self.push(Op::LoadName(i));
            }
            KExpr::PrimF(v) => {
                let i = self.intern_const(LangValue::Func(format!("prim:{v}")));
                self.push(Op::PushConst(i));
            }
            KExpr::Lambda { params, body } => {
                let id = self.push_lambda(params, body)?;
                let i = self.intern_const(LangValue::Func(id));
                self.push(Op::PushConst(i));
            }
            KExpr::Call { callee, args } => {
                // call statis bila callee adalah lambda literal
                if let KExpr::Lambda { params, body } = callee.as_ref() {
                    let fidx = self.bc.funcs.len();
                    let _ = self.push_lambda(params, body)?;
                    for a in args {
                        self.expr(a)?;
                    }
                    self.push(Op::CallFunc(fidx, args.len()));
                    return Ok(());
                }
                self.expr(callee)?;
                for a in args {
                    self.expr(a)?;
                }
                self.push(Op::CallValue(args.len()));
            }
            KExpr::Juxt { callee, arg } => {
                self.expr(callee)?;
                self.expr(arg)?;
                self.push(Op::CallValue(1));
            }
            KExpr::Monop { verb, x } => {
                self.expr(x)?;
                let op = match *verb {
                    "-" => Op::Neg,
                    "_sqrt" => Op::Sqrt,
                    "_abs" => Op::Abs,
                    "_floor" | "_" => Op::Floor,
                    "_ceil" => Op::Ceil,
                    "_log" => Op::Log,
                    "_exp" => Op::Exp,
                    "#" => Op::Count,
                    "|" => Op::Reverse,
                    "*" => Op::First,
                    "," => Op::Enlist,
                    "&" => Op::Where,
                    "!" => Op::Enum,
                    "~" => Op::Not,
                    "$" => Op::Stringify,
                    "#:" => Op::Bits,
                    other => {
                        return Err(kerr(
                            format!("unsupported monadic verb {other}"),
                            0,
                            0,
                        ))
                    }
                };
                self.push(op);
            }
            KExpr::Binop { verb, l, r } => {
                self.expr(l)?;
                self.expr(r)?;
                let op = match *verb {
                    "+" => Op::Add,
                    "-" => Op::Sub,
                    "*" => Op::Mul,
                    "%" => Op::Div,
                    "!" => Op::Mod,
                    "^" => Op::Pow,
                    "|" => Op::Max,
                    "&" => Op::Min,
                    "=" => Op::Eq,
                    "~" => Op::Match,
                    "<" => Op::Lt,
                    ">" => Op::Gt,
                    "<=" => Op::Le,
                    ">=" => Op::Ge,
                    "," => Op::Join,
                    "#" | "{." => Op::Take,
                    "_" | "}." => Op::Drop,
                    "$" => Op::Reshape,
                    "#." => Op::Decode,
                    other => {
                        return Err(kerr(
                            format!("unsupported dyadic verb {other}"),
                            0,
                            0,
                        ))
                    }
                };
                self.push(op);
            }
            KExpr::Each { f, x, y } => {
                self.expr(f)?;
                self.expr(x)?;
                if let Some(y) = y {
                    self.expr(y)?;
                }
                self.push(Op::Each(if y.is_some() { 2 } else { 1 }));
            }
            KExpr::EachLR { f, x, y, left } => {
                self.expr(f)?;
                self.expr(x)?;
                self.expr(y)?;
                self.push(if *left { Op::EachLeft } else { Op::EachRight });
            }
            KExpr::Fold { seed, f, x } => {
                self.expr(f)?;
                if let Some(s) = seed {
                    self.expr(s)?;
                }
                self.expr(x)?;
                self.push(if seed.is_some() { Op::OverSeed } else { Op::Over });
            }
            KExpr::Scan { seed, f, x } => {
                self.expr(f)?;
                if let Some(s) = seed {
                    self.expr(s)?;
                }
                self.expr(x)?;
                self.push(if seed.is_some() { Op::ScanSeed } else { Op::Scan });
            }
            KExpr::Cond { c, t, e } => {
                self.expr(c)?;
                let j1 = self.bc.ops.len();
                self.push(Op::JmpIfFalse(0));
                self.expr(t)?;
                let j2 = self.bc.ops.len();
                self.push(Op::Jmp(0));
                self.bc.ops[j1] = Op::JmpIfFalse(self.bc.ops.len());
                self.expr(e)?;
                self.bc.ops[j2] = Op::Jmp(self.bc.ops.len());
            }
            KExpr::Assign { name, e } => {
                self.expr(e)?;
                let i = self.intern_name(name);
                self.push(Op::StoreName(i));
            }
        }
        Ok(())
    }
}

// ------------------------------------------------------------------- VM

/// VM stack-based untuk bytecode K.
pub struct Kvm {
    /// Batas jumlah instruksi (anti infinite-loop).
    pub step_limit: usize,
}

impl Default for Kvm {
    fn default() -> Self {
        Self::new()
    }
}

impl Kvm {
    /// VM dengan step limit bawaan 1_000_000.
    pub fn new() -> Self {
        Kvm {
            step_limit: 1_000_000,
        }
    }

    /// VM dengan step limit kustom.
    pub fn with_step_limit(limit: usize) -> Self {
        Kvm { step_limit: limit }
    }

    /// Jalankan program; nilai hasil = nilai statement terakhir.
    pub fn run(&self, prog: &KBytecode) -> Result<LangValue, LangError> {
        let global = std::collections::HashMap::new();
        let mut steps = 0usize;
        let path: Vec<usize> = Vec::new();
        self.exec(prog, &path, Vec::new(), &global, &mut steps)
    }

    fn bc_at<'a>(&self, prog: &'a KBytecode, path: &[usize]) -> &'a KBytecode {
        let mut bc = prog;
        for &i in path {
            bc = &bc.funcs[i];
        }
        bc
    }

    /// Eksekusi satu unit bytecode (iteratif; frames eksplisit).
    #[allow(clippy::too_many_lines)]
    fn exec(
        &self,
        prog: &KBytecode,
        path: &[usize],
        args: Vec<LangValue>,
        global: &std::collections::HashMap<String, LangValue>,
        steps: &mut usize,
    ) -> Result<LangValue, LangError> {
        let mut scopes: Vec<std::collections::HashMap<String, LangValue>> =
            vec![global.clone()];
        {
            let top = scopes.last_mut().unwrap();
            let params = &self.bc_at(prog, path).params;
            for (p, a) in params.iter().zip(args.into_iter()) {
                top.insert(p.clone(), a);
            }
        }
        let mut stack: Vec<LangValue> = Vec::new();
        struct Fr {
            path: Vec<usize>,
            ret_pc: usize,
            scopes_len: usize,
            stack_base: usize,
        }
        let mut frames: Vec<Fr> = Vec::new();
        let mut cur_path: Vec<usize> = path.to_vec();
        let mut pc = 0usize;

        macro_rules! limit {
            () => {
                *steps += 1;
                if *steps > self.step_limit {
                    return Err(LangError {
                        message: "step limit exceeded".into(),
                        position: 0,
                        line: 0,
                    });
                }
            };
        }

        loop {
            let bc = self.bc_at(prog, &cur_path);
            let Some(op) = bc.ops.get(pc) else {
                break;
            };
            limit!();
            let next = pc + 1;
            match op {
                Op::PushConst(i) => stack.push(bc.consts[*i].clone()),
                Op::LoadName(i) => {
                    let name = &bc.names[*i];
                    let v = scopes
                        .iter()
                        .rev()
                        .find_map(|s| s.get(name).cloned())
                        .ok_or_else(|| kerr(format!("{name}: unbound name"), 0, 0))?;
                    stack.push(v);
                }
                Op::StoreName(i) => {
                    let name = bc.names[*i].clone();
                    let v = stack
                        .last()
                        .cloned()
                        .ok_or_else(|| kerr("stack underflow (store)", 0, 0))?;
                    *scopes.last_mut().unwrap() = {
                        let mut m = scopes.last().unwrap().clone();
                        m.insert(name, v);
                        m
                    };
                }
                Op::Add | Op::Sub | Op::Mul | Op::Div | Op::Mod | Op::Pow | Op::Max
                | Op::Min | Op::Eq | Op::Match | Op::Lt | Op::Gt | Op::Le | Op::Ge
                | Op::Join | Op::Take | Op::Drop | Op::Reshape | Op::Decode => {
                    let y = stack
                        .pop()
                        .ok_or_else(|| kerr("stack underflow (dyad)", 0, 0))?;
                    let x = stack
                        .pop()
                        .ok_or_else(|| kerr("stack underflow (dyad)", 0, 0))?;
                    stack.push(dyop(prog, &cur_path, op.clone(), x, y, self, steps, global)?);
                }
                Op::Neg | Op::Sqrt | Op::Abs | Op::Floor | Op::Ceil | Op::Log | Op::Exp
                | Op::Count | Op::Reverse | Op::First | Op::Enlist | Op::Where
                | Op::Enum | Op::Not | Op::Stringify | Op::Bits => {
                    let x = stack
                        .pop()
                        .ok_or_else(|| kerr("stack underflow (monad)", 0, 0))?;
                    stack.push(monop(prog, &cur_path, op.clone(), x)?);
                }
                Op::MakeList(n) => {
                    if stack.len() < *n {
                        return Err(kerr("stack underflow (make-list)", 0, 0));
                    }
                    let items = stack.split_off(stack.len() - *n);
                    stack.push(LangValue::List(items));
                }
                Op::CallFunc(fidx, argc) => {
                    let f = self.bc_at(prog, &cur_path).funcs[*fidx].clone();
                    let sub_args = split_args(&mut stack, *argc)?;
                    frames.push(Fr {
                        path: cur_path.clone(),
                        ret_pc: next,
                        scopes_len: scopes.len(),
                        stack_base: stack.len(),
                    });
                    cur_path.push(*fidx);
                    let _ = f;
                    pc = 0;
                    // bind params
                    let fparams = self.bc_at(prog, &cur_path).params.clone();
                    let mut local = std::collections::HashMap::new();
                    for (p, a) in fparams.iter().zip(sub_args.into_iter()) {
                        local.insert(p.clone(), a);
                    }
                    scopes.push(local);
                    continue;
                }
                Op::CallValue(argc) => {
                    let args_v = split_args(&mut stack, *argc)?;
                    let callable = stack.pop().ok_or_else(|| {
                        kerr("stack underflow (call)", 0, 0)
                    })?;
                    match callable {
                        LangValue::Func(s) if s.starts_with("lambda:") => {
                            let fpath = parse_lambda_path(&s)?;
                            if bc_at_path(prog, &fpath).is_none() {
                                return Err(kerr("bad lambda index", 0, 0));
                            }
                            if frames.len() >= MAX_CALL_DEPTH {
                                return Err(LangError {
                                    message: format!(
                                        "step limit exceeded: recursion depth > {MAX_CALL_DEPTH}"
                                    ),
                                    position: 0,
                                    line: 0,
                                });
                            }
                            frames.push(Fr {
                                path: cur_path.clone(),
                                ret_pc: next,
                                scopes_len: scopes.len(),
                                stack_base: stack.len(),
                            });
                            cur_path = fpath;
                            pc = 0;
                            let fparams =
                                self.bc_at(prog, &cur_path).params.clone();
                            let mut local = std::collections::HashMap::new();
                            for (p, a) in fparams.iter().zip(args_v.into_iter()) {
                                local.insert(p.clone(), a);
                            }
                            scopes.push(local);
                            continue;
                        }
                        LangValue::Func(s) if s.starts_with("prim:") => {
                            let v = prim_apply(&s["prim:".len()..], args_v)?;
                            stack.push(v);
                        }
                        _ => {
                            return Err(kerr(
                                "domain error: value is not callable",
                                0,
                                0,
                            ))
                        }
                    }
                }
                Op::Each(argc) => {
                    let args_v = split_args(&mut stack, *argc)?;
                    let callable = stack.pop().ok_or_else(|| {
                        kerr("stack underflow (each)", 0, 0)
                    })?;
                    let n = match argc {
                        1 => {
                            let xs = as_list(&args_v[0])?;
                            let mut out = Vec::with_capacity(xs.len());
                            for e in xs {
                                out.push(self.call_callable(
                                    prog, &cur_path, &callable, vec![e], global, steps,
                                )?);
                            }
                            out
                        }
                        _ => {
                            let xs = as_list(&args_v[0])?;
                            let ys = as_list(&args_v[1])?;
                            if xs.len() != ys.len() {
                                return Err(kerr("length error: each", 0, 0));
                            }
                            let mut out = Vec::with_capacity(xs.len());
                            for (a, b) in xs.into_iter().zip(ys.into_iter()) {
                                out.push(self.call_callable(
                                    prog, &cur_path, &callable, vec![a, b], global, steps,
                                )?);
                            }
                            out
                        }
                    };
                    stack.push(LangValue::List(n));
                }
                Op::EachLeft | Op::EachRight => {
                    let y = stack
                        .pop()
                        .ok_or_else(|| kerr("stack underflow (each-left/right)", 0, 0))?;
                    let x = stack
                        .pop()
                        .ok_or_else(|| kerr("stack underflow (each-left/right)", 0, 0))?;
                    let callable = stack.pop().ok_or_else(|| {
                        kerr("stack underflow (each-left/right)", 0, 0)
                    })?;
                    let left = matches!(op, Op::EachLeft);
                    // each-left: iterasi item x, y tetap; each-right: x tetap, iterasi y.
                    let (items, fixed) = if left {
                        (as_list(&x)?, y.clone())
                    } else {
                        (as_list(&y)?, x.clone())
                    };
                    let mut out = Vec::with_capacity(items.len());
                    for item in items {
                        let res = if left {
                            self.call_callable(
                                prog, &cur_path, &callable, vec![item, fixed.clone()],
                                global, steps,
                            )?
                        } else {
                            self.call_callable(
                                prog, &cur_path, &callable, vec![fixed.clone(), item],
                                global, steps,
                            )?
                        };
                        out.push(res);
                    }
                    stack.push(LangValue::List(out));
                }
                Op::Over | Op::OverSeed => {
                    let xs = as_list(&stack.pop().ok_or_else(|| {
                        kerr("stack underflow (over)", 0, 0)
                    })?)?;
                    let seed = if matches!(op, Op::OverSeed) {
                        Some(stack.pop().ok_or_else(|| {
                            kerr("stack underflow (over-seed)", 0, 0)
                        })?)
                    } else {
                        None
                    };
                    let callable = stack.pop().ok_or_else(|| {
                        kerr("stack underflow (over)", 0, 0)
                    })?;
                    if xs.is_empty() {
                        return Err(kerr("domain error: over empty list", 0, 0));
                    }
                    let mut it = xs.into_iter();
                    let mut acc = match seed {
                        Some(s) => s,
                        None => it.next().unwrap(),
                    };
                    for e in it {
                        acc = self.call_callable(
                            prog,
                            &cur_path,
                            &callable,
                            vec![acc, e],
                            global,
                            steps,
                        )?;
                    }
                    stack.push(acc);
                }
                Op::Scan | Op::ScanSeed => {
                    let xs = as_list(&stack.pop().ok_or_else(|| {
                        kerr("stack underflow (scan)", 0, 0)
                    })?)?;
                    let seed = if matches!(op, Op::ScanSeed) {
                        Some(stack.pop().ok_or_else(|| {
                            kerr("stack underflow (scan-seed)", 0, 0)
                        })?)
                    } else {
                        None
                    };
                    let callable = stack.pop().ok_or_else(|| {
                        kerr("stack underflow (scan)", 0, 0)
                    })?;
                    let mut out = Vec::new();
                    let mut acc = seed;
                    for e in xs {
                        acc = Some(match acc {
                            Some(a) => self.call_callable(
                                prog, &cur_path, &callable, vec![a, e], global, steps,
                            )?,
                            None => e,
                        });
                        out.push(acc.clone().unwrap());
                    }
                    stack.push(LangValue::List(out));
                }
                Op::Jmp(t) => {
                    pc = *t;
                    continue;
                }
                Op::JmpIfFalse(t) => {
                    let c = stack.pop().ok_or_else(|| {
                        kerr("stack underflow (jmp)", 0, 0)
                    })?;
                    let falsy = match c {
                        LangValue::Bool(b) => !b,
                        LangValue::Int(i) => i == 0,
                        LangValue::Real(r) => r == 0.0,
                        _ => false,
                    };
                    if falsy {
                        pc = *t;
                        continue;
                    }
                }
                Op::Return => {
                    if let Some(fr) = frames.pop() {
                        let v = stack.pop().ok_or_else(|| {
                            kerr("stack underflow (return)", 0, 0)
                        })?;
                        stack.truncate(fr.stack_base);
                        stack.push(v);
                        scopes.truncate(fr.scopes_len);
                        cur_path = fr.path;
                        pc = fr.ret_pc;
                        continue;
                    } else {
                        // akhir program utama
                        break;
                    }
                }
            }
            pc = next;
        }
        Ok(stack.pop().unwrap_or(LangValue::Unit))
    }

    /// Panggil callable (lambda/primitive) dari lalu exec loop.
    fn call_callable(
        &self,
        prog: &KBytecode,
        _path: &[usize],
        callable: &LangValue,
        args: Vec<LangValue>,
        global: &std::collections::HashMap<String, LangValue>,
        steps: &mut usize,
    ) -> Result<LangValue, LangError> {
        match callable {
            LangValue::Func(s) if s.starts_with("lambda:") => {
                let fpath = parse_lambda_path(&s)?;
                self.exec(prog, &fpath, args, global, steps)
            }
            LangValue::Func(s) if s.starts_with("prim:") => {
                prim_apply(&s["prim:".len()..], args)
            }
            _ => Err(kerr("domain error: value is not callable", 0, 0)),
        }
    }
}

/// Parse id lambda absolut "lambda:0:2" -> path [0, 2] dari root.
fn parse_lambda_path(s: &str) -> Result<Vec<usize>, LangError> {
    s["lambda:".len()..]
        .split(':')
        .map(|seg| seg.parse::<usize>().map_err(|_| kerr("bad func ref", 0, 0)))
        .collect()
}

/// Validasi path funcs dari root; None bila invalid.
fn bc_at_path<'a>(prog: &'a KBytecode, path: &[usize]) -> Option<&'a KBytecode> {
    let mut bc = prog;
    for &i in path {
        bc = bc.funcs.get(i)?;
    }
    Some(bc)
}

/// Batas kedalaman call (anti stack/frame bloat pada rekursi tak hingga).
const MAX_CALL_DEPTH: usize = 10_000;

fn split_args(stack: &mut Vec<LangValue>, argc: usize) -> Result<Vec<LangValue>, LangError> {
    if stack.len() < argc {
        return Err(kerr("stack underflow (args)", 0, 0));
    }
    Ok(stack.split_off(stack.len() - argc))
}

fn as_list(v: &LangValue) -> Result<Vec<LangValue>, LangError> {
    match v {
        LangValue::List(l) => Ok(l.clone()),
        LangValue::Matrix(m) => Ok(m.iter().map(|r| LangValue::List(r.clone())).collect()),
        other => Ok(vec![other.clone()]),
    }
}

/// Aplikasi primitive verb (dipakai CallValue & Each/Over/Scan).
fn prim_apply(spelling: &str, args: Vec<LangValue>) -> Result<LangValue, LangError> {
    let args: Vec<LangValue> = args;
    match (spelling, args.len()) {
        ("+", 2) => zip_num(spelling, &args[0], &args[1]),
        ("-", 2) => zip_num(spelling, &args[0], &args[1]),
        ("*", 2) => zip_num(spelling, &args[0], &args[1]),
        ("%", 2) => zip_num(spelling, &args[0], &args[1]),
        ("!", 2) => zip_num(spelling, &args[0], &args[1]),
        ("^", 2) => zip_num(spelling, &args[0], &args[1]),
        ("|", 2) => zip_num(spelling, &args[0], &args[1]),
        ("&", 2) => zip_num(spelling, &args[0], &args[1]),
        ("<", 2) | (">", 2) | ("<=", 2) | (">=", 2) | ("=", 2) => {
            zip_num(spelling, &args[0], &args[1])
        }
        ("~", 2) => Ok(LangValue::Bool(args[0] == args[1])),
        (",", 2) => {
            let mut l = match &args[0] {
                LangValue::List(l) => l.clone(),
                other => vec![other.clone()],
            };
            match &args[1] {
                LangValue::List(r) => l.extend(r.clone()),
                other => l.push(other.clone()),
            }
            Ok(LangValue::List(l))
        }
        ("-", 1) => mon_map(&args[0], |v| match v {
            LangValue::Int(a) => LangValue::Int(-a),
            LangValue::Real(r) => LangValue::Real(-r),
            other => other,
        }),
        ("_sqrt", 1) => mon_map(&args[0], |v| match v {
            LangValue::Int(a) => LangValue::Real((a as f64).sqrt()),
            LangValue::Real(r) => LangValue::Real(r.sqrt()),
            other => other,
        }),
        ("_abs", 1) => mon_map(&args[0], |v| match v {
            LangValue::Int(a) => LangValue::Int(a.abs()),
            LangValue::Real(r) => LangValue::Real(r.abs()),
            other => other,
        }),
        ("_floor", 1) => mon_map(&args[0], |v| match v {
            LangValue::Int(_) => v,
            LangValue::Real(r) => LangValue::Int(r.floor() as i64),
            other => other,
        }),
        ("_ceil", 1) => mon_map(&args[0], |v| match v {
            LangValue::Int(_) => v,
            LangValue::Real(r) => LangValue::Int(r.ceil() as i64),
            other => other,
        }),
        ("_log", 1) => mon_map(&args[0], |v| match v {
            LangValue::Int(a) => LangValue::Real((a as f64).ln()),
            LangValue::Real(r) => LangValue::Real(r.ln()),
            other => other,
        }),
        ("_exp", 1) => mon_map(&args[0], |v| match v {
            LangValue::Int(a) => LangValue::Real((a as f64).exp()),
            LangValue::Real(r) => LangValue::Real(r.exp()),
            other => other,
        }),
        ("#", 1) => match &args[0] {
            LangValue::List(l) => Ok(LangValue::Int(l.len() as i64)),
            LangValue::Matrix(m) => Ok(LangValue::Int(m.len() as i64)),
            _ => Err(kerr("domain error: # needs a list", 0, 0)),
        },
        ("*", 1) => match &args[0] {
            LangValue::List(l) => l
                .first()
                .cloned()
                .ok_or_else(|| kerr("index error: first of empty list", 0, 0)),
            other => Ok(other.clone()),
        },
        (",", 1) => Ok(LangValue::List(vec![args[0].clone()])),
        ("|", 1) => match &args[0] {
            LangValue::List(l) => {
                let mut l = l.clone();
                l.reverse();
                Ok(LangValue::List(l))
            }
            other => Ok(other.clone()),
        },
        ("&", 1) => match &args[0] {
            LangValue::Int(n) => Ok(LangValue::List(
                (0..(*n).max(0)).map(LangValue::Int).collect(),
            )),
            LangValue::List(l) => {
                let mut out = Vec::new();
                for (i, e) in l.iter().enumerate() {
                    let truthy = match e {
                        LangValue::Int(n) => *n != 0,
                        LangValue::Real(r) => *r != 0.0,
                        LangValue::Bool(b) => *b,
                        _ => false,
                    };
                    if truthy {
                        out.push(LangValue::Int(i as i64));
                    }
                }
                Ok(LangValue::List(out))
            }
            _ => Err(kerr("domain error: & needs int/list", 0, 0)),
        },
        ("!", 1) => match &args[0] {
            LangValue::Int(n) => Ok(LangValue::List(
                (0..(*n).max(0)).map(LangValue::Int).collect(),
            )),
            _ => Err(kerr("domain error: ! needs an int", 0, 0)),
        },
        // ---- primitif baru (paritas dengan dyop/monop) ----
        ("~", 1) => Ok(k_not(&args[0])),
        ("$", 1) => Ok(k_stringify(&args[0])),
        ("#:", 1) => k_bits(&args[0]),
        ("#", 2) | ("{.", 2) => {
            let n = as_int(&args[0], "#")?;
            k_take(n, &args[1])
        }
        ("_", 2) | ("}.", 2) => {
            let n = as_int(&args[0], "_")?;
            k_drop(n, &args[1])
        }
        ("$", 2) => k_reshape(&args[0], &args[1]),
        ("#.", 2) => k_decode(&args[0], &args[1]),
        _ => Err(kerr(
            format!("unsupported primitive {spelling} with {} arg(s)", args.len()),
            0,
            0,
        )),
    }
}

fn mon_map(v: &LangValue, f: impl Fn(LangValue) -> LangValue) -> Result<LangValue, LangError> {
    Ok(match v {
        LangValue::List(l) => LangValue::List(l.iter().map(|e| f(e.clone())).collect()),
        other => f(other.clone()),
    })
}

/// Sumber item untuk take/drop/reshape: List/Matrix di-flatten, atom = 1-item.
fn k_src_list(v: &LangValue) -> Vec<LangValue> {
    match v {
        LangValue::List(l) => l.clone(),
        LangValue::Matrix(m) => m.iter().flatten().cloned().collect(),
        other => vec![other.clone()],
    }
}

fn as_int(v: &LangValue, what: &str) -> Result<i64, LangError> {
    match v {
        LangValue::Int(i) => Ok(*i),
        _ => Err(kerr(
            format!("domain error: {what} butuh integer, dapat {}", v.type_name()),
            0,
            0,
        )),
    }
}

/// Take gaya k4 (`n # x` / `n {. x`): positif = n item pertama (siklus bila
/// n melebihi panjang); negatif = |n| item terakhir (pad 0 di depan bila
/// kekurangan); atom kanan diperlakukan 1-item.
fn k_take(n: i64, data: &LangValue) -> Result<LangValue, LangError> {
    let src = k_src_list(data);
    let len = src.len() as i64;
    let out: Vec<LangValue> = if n == 0 {
        Vec::new()
    } else if n > 0 {
        if len == 0 {
            return Err(kerr("length error: take dari argumen kanan kosong", 0, 0));
        }
        (0..n).map(|i| src[(i % len) as usize].clone()).collect()
    } else {
        let k = (-n) as usize;
        if k <= len as usize {
            src[(len as usize - k)..].to_vec()
        } else {
            let mut v: Vec<LangValue> = std::iter::repeat(LangValue::Int(0))
                .take(k - len as usize)
                .collect();
            v.extend(src);
            v
        }
    };
    Ok(LangValue::List(out))
}

/// Drop gaya k4 (`n _ x` / `n }. x`): positif = buang n pertama; negatif =
/// buang |n| terakhir; kelebihan -> kosong.
fn k_drop(n: i64, data: &LangValue) -> Result<LangValue, LangError> {
    let src = k_src_list(data);
    let len = src.len() as i64;
    let out: Vec<LangValue> = if n >= 0 {
        if n >= len {
            Vec::new()
        } else {
            src[n as usize..].to_vec()
        }
    } else {
        let k = (-n) as usize;
        if k >= src.len() {
            Vec::new()
        } else {
            src[..src.len() - k].to_vec()
        }
    };
    Ok(LangValue::List(out))
}

/// Reshape gaya k3/k4 (`s $ x`): s Int -> List; s berisi 2 Int -> Matrix.
/// Isi diputar (cycle) dari elemen x yang di-flatten.
fn k_reshape(shape: &LangValue, data: &LangValue) -> Result<LangValue, LangError> {
    let dims: Vec<i64> = match shape {
        LangValue::Int(n) => vec![*n],
        LangValue::List(l) if !l.is_empty() && l.len() <= 2 => {
            l.iter().map(|v| as_int(v, "reshape")).collect::<Result<_, _>>()?
        }
        _ => {
            return Err(kerr(
                "domain error: reshape butuh Int atau list 1-2 Int sebagai bentuk",
                0,
                0,
            ))
        }
    };
    let total: i64 = dims.iter().product();
    let src = k_src_list(data);
    if total < 0 {
        return Err(kerr("domain error: reshape dimensi negatif", 0, 0));
    }
    if total > 0 && src.is_empty() {
        return Err(kerr("length error: reshape dari argumen kanan kosong", 0, 0));
    }
    let fill = |i: i64| -> LangValue {
        if src.is_empty() {
            LangValue::Int(0)
        } else {
            src[(i % src.len() as i64) as usize].clone()
        }
    };
    if dims.len() == 2 {
        let (a, b) = (dims[0], dims[1]);
        let mut rows = Vec::with_capacity(a.max(0) as usize);
        let mut k = 0i64;
        for _ in 0..a {
            let mut row = Vec::with_capacity(b.max(0) as usize);
            for _ in 0..b {
                row.push(fill(k));
                k += 1;
            }
            rows.push(row);
        }
        Ok(LangValue::Matrix(rows))
    } else {
        Ok(LangValue::List((0..total).map(fill).collect()))
    }
}

/// Decode (`b #. digits`): nilai = sum(d_i * b^(n-1-i)).
fn k_decode(base: &LangValue, digits: &LangValue) -> Result<LangValue, LangError> {
    let b = as_int(base, "decode")?;
    if b < 0 {
        return Err(kerr("domain error: decode basis negatif", 0, 0));
    }
    let ds = k_src_list(digits);
    let mut acc: i64 = 0;
    for d in &ds {
        let d = as_int(d, "decode")?;
        acc = acc
            .checked_mul(b)
            .and_then(|v| v.checked_add(d))
            .ok_or_else(|| kerr("overflow: decode", 0, 0))?;
    }
    Ok(LangValue::Int(acc))
}

/// Not (`~ x`): truthiness di-negasi, hasil Int 0/1.
fn k_not(x: &LangValue) -> LangValue {
    let truthy = |v: &LangValue| -> bool {
        match v {
            LangValue::Int(i) => *i != 0,
            LangValue::Real(r) => *r != 0.0,
            LangValue::Bool(b) => *b,
            LangValue::Str(s) => !s.is_empty(),
            _ => false,
        }
    };
    let one = |v: LangValue| -> LangValue { LangValue::Int(if truthy(&v) { 0 } else { 1 }) };
    match x {
        LangValue::List(l) => LangValue::List(l.iter().map(|e| one(e.clone())).collect()),
        other => one(other.clone()),
    }
}

/// Stringify (`$ x`): nilai -> Str; List/Matrix -> per elemen.
fn k_stringify(x: &LangValue) -> LangValue {
    let one = |v: &LangValue| -> LangValue {
        LangValue::Str(match v {
            LangValue::Str(s) => s.clone(),
            other => other.to_string(),
        })
    };
    match x {
        LangValue::List(l) => LangValue::List(l.iter().map(one).collect()),
        LangValue::Matrix(m) => LangValue::Matrix(
            m.iter()
                .map(|row| row.iter().map(one).collect())
                .collect(),
        ),
        other => one(other),
    }
}

/// Bits (`#: n`): representasi biner MSB-first tanpa leading zero.
fn k_bits(x: &LangValue) -> Result<LangValue, LangError> {
    let n = as_int(x, "#:")?;
    if n < 0 {
        return Err(kerr("domain error: #: butuh Nat", 0, 0));
    }
    if n == 0 {
        return Ok(LangValue::List(vec![LangValue::Int(0)]));
    }
    let mut bits = Vec::new();
    let mut v = n;
    while v > 0 {
        bits.push(LangValue::Int(v % 2));
        v /= 2;
    }
    bits.reverse();
    Ok(LangValue::List(bits))
}

/// Monad VM: eksekusi `Op` monadik atas nilai.
fn monop(prog: &KBytecode, path: &[usize], op: Op, x: LangValue) -> Result<LangValue, LangError> {
    let _ = (prog, path);
    match op {
        Op::Count => match x {
            LangValue::List(l) => Ok(LangValue::Int(l.len() as i64)),
            LangValue::Matrix(m) => Ok(LangValue::Int(m.len() as i64)),
            _ => Err(kerr("domain error: # needs a list", 0, 0)),
        },
        Op::Reverse => match x {
            LangValue::List(mut l) => {
                l.reverse();
                Ok(LangValue::List(l))
            }
            other => Ok(other),
        },
        Op::First => match x {
            LangValue::List(l) => l
                .first()
                .cloned()
                .ok_or_else(|| kerr("index error: first of empty list", 0, 0)),
            other => Ok(other),
        },
        Op::Enlist => Ok(LangValue::List(vec![x])),
        Op::Where => match x {
            LangValue::Int(n) => Ok(LangValue::List(
                (0..n.max(0)).map(LangValue::Int).collect(),
            )),
            LangValue::List(l) => {
                let mut out = Vec::new();
                for (i, e) in l.iter().enumerate() {
                    let truthy = match e {
                        LangValue::Int(n) => *n != 0,
                        LangValue::Real(r) => *r != 0.0,
                        LangValue::Bool(b) => *b,
                        _ => false,
                    };
                    if truthy {
                        out.push(LangValue::Int(i as i64));
                    }
                }
                Ok(LangValue::List(out))
            }
            _ => Err(kerr("domain error: & needs int/list", 0, 0)),
        },
        Op::Enum => match x {
            LangValue::Int(n) => Ok(LangValue::List(
                (0..n.max(0)).map(LangValue::Int).collect(),
            )),
            _ => Err(kerr("domain error: ! needs an int", 0, 0)),
        },
        Op::Neg => mon_map(&x, |v| match v {
            LangValue::Int(a) => LangValue::Int(-a),
            LangValue::Real(r) => LangValue::Real(-r),
            other => other,
        }),
        Op::Sqrt => mon_map(&x, |v| match v {
            LangValue::Int(a) => LangValue::Real((a as f64).sqrt()),
            LangValue::Real(r) => LangValue::Real(r.sqrt()),
            other => other,
        }),
        Op::Abs => mon_map(&x, |v| match v {
            LangValue::Int(a) => LangValue::Int(a.abs()),
            LangValue::Real(r) => LangValue::Real(r.abs()),
            other => other,
        }),
        Op::Floor => mon_map(&x, |v| match v {
            LangValue::Int(_) => v,
            LangValue::Real(r) => LangValue::Int(r.floor() as i64),
            other => other,
        }),
        Op::Ceil => mon_map(&x, |v| match v {
            LangValue::Int(_) => v,
            LangValue::Real(r) => LangValue::Int(r.ceil() as i64),
            other => other,
        }),
        Op::Log => mon_map(&x, |v| match v {
            LangValue::Int(a) => LangValue::Real((a as f64).ln()),
            LangValue::Real(r) => LangValue::Real(r.ln()),
            other => other,
        }),
        Op::Exp => mon_map(&x, |v| match v {
            LangValue::Int(a) => LangValue::Real((a as f64).exp()),
            LangValue::Real(r) => LangValue::Real(r.exp()),
            other => other,
        }),
        Op::Not => Ok(k_not(&x)),
        Op::Stringify => Ok(k_stringify(&x)),
        Op::Bits => k_bits(&x),
        _ => Err(kerr("internal: not a monadic op", 0, 0)),
    }
}

fn dyop(
    prog: &KBytecode,
    path: &[usize],
    op: Op,
    x: LangValue,
    y: LangValue,
    kvm: &Kvm,
    steps: &mut usize,
    global: &std::collections::HashMap<String, LangValue>,
) -> Result<LangValue, LangError> {
    let _ = (prog, path, kvm, steps, global);
    match op {
        Op::Join => {
            let mut l = match &x {
                LangValue::List(l) => l.clone(),
                other => vec![other.clone()],
            };
            match &y {
                LangValue::List(r) => l.extend(r.clone()),
                other => l.push(other.clone()),
            }
            Ok(LangValue::List(l))
        }
        Op::Match => Ok(LangValue::Bool(x == y)),
        Op::Take => {
            let n = as_int(&x, "#")?;
            k_take(n, &y)
        }
        Op::Drop => {
            let n = as_int(&x, "_")?;
            k_drop(n, &y)
        }
        Op::Reshape => k_reshape(&x, &y),
        Op::Decode => k_decode(&x, &y),
        _ => zip_num(op_spelling(&op), &x, &y),
    }
}

fn op_spelling(op: &Op) -> &'static str {
    match op {
        Op::Add => "+",
        Op::Sub => "-",
        Op::Mul => "*",
        Op::Div => "%",
        Op::Mod => "!",
        Op::Pow => "^",
        Op::Max => "|",
        Op::Min => "&",
        Op::Eq => "=",
        Op::Lt => "<",
        Op::Gt => ">",
        Op::Le => "<=",
        Op::Ge => ">=",
        _ => "?",
    }
}

/// Scalar extension untuk operasi numerik/perbandingan.
fn zip_num(spelling: &str, x: &LangValue, y: &LangValue) -> Result<LangValue, LangError> {
    let scalar2 = |a: &LangValue, b: &LangValue| -> Result<LangValue, LangError> {
        // perbandingan non-numerik: Str (leksikografis) & Bool
        if matches!(spelling, "=" | "~" | "<" | ">" | "<=" | ">=") {
            let ordable = match (a, b) {
                (LangValue::Str(p), LangValue::Str(q)) => Some(p.cmp(q)),
                (LangValue::Bool(p), LangValue::Bool(q)) => Some(p.cmp(q)),
                _ => None,
            };
            if let Some(ord) = ordable {
                use std::cmp::Ordering::*;
                return Ok(match spelling {
                    "=" | "~" => LangValue::Bool(ord == Equal),
                    "<" => LangValue::Bool(ord == Less),
                    ">" => LangValue::Bool(ord == Greater),
                    "<=" => LangValue::Bool(ord != Greater),
                    _ => LangValue::Bool(ord != Less),
                });
            }
        }
        let (p, q) = match (a.as_f64(), b.as_f64()) {
            (Some(p), Some(q)) => (p, q),
            _ => {
                return Err(kerr(
                    format!("domain error: {spelling} on non-numeric"),
                    0,
                    0,
                ))
            }
        };
        match spelling {
            "=" | "~" => Ok(LangValue::Bool(p == q)),
            "<" => Ok(LangValue::Bool(p < q)),
            ">" => Ok(LangValue::Bool(p > q)),
            "<=" => Ok(LangValue::Bool(p <= q)),
            ">=" => Ok(LangValue::Bool(p >= q)),
            "%" => {
                if q == 0.0 {
                    Err(kerr("divide: domain error (x % 0)", 0, 0))
                } else {
                    Ok(LangValue::Real(p / q))
                }
            }
            "^" => Ok(LangValue::Real(p.powf(q))),
            "!" => {
                // K: x ! y = y mod x
                if p == 0.0 {
                    Ok(LangValue::Real(q))
                } else if p > 0.0 {
                    Ok(real_or_int(q.rem_euclid(p)))
                } else {
                    let m = q.rem_euclid(-p);
                    Ok(real_or_int(if m != 0.0 { m + p } else { m }))
                }
            }
            "|" => Ok(real_or_int(p.max(q))),
            "&" => Ok(real_or_int(p.min(q))),
            "+" => Ok(real_or_int(p + q)),
            "-" => Ok(real_or_int(p - q)),
            "*" => Ok(real_or_int(p * q)),
            _ => Err(kerr(format!("unsupported verb {spelling}"), 0, 0)),
        }
    };
    match (x, y) {
        (LangValue::List(a), LangValue::List(b)) => {
            if a.len() != b.len() {
                return Err(kerr("length error", 0, 0));
            }
            let mut out = Vec::with_capacity(a.len());
            for (p, q) in a.iter().zip(b.iter()) {
                out.push(scalar2(p, q)?);
            }
            Ok(LangValue::List(out))
        }
        (LangValue::List(a), s) => {
            let mut out = Vec::with_capacity(a.len());
            for p in a.iter() {
                out.push(scalar2(p, s)?);
            }
            Ok(LangValue::List(out))
        }
        (s, LangValue::List(b)) => {
            let mut out = Vec::with_capacity(b.len());
            for q in b.iter() {
                out.push(scalar2(s, q)?);
            }
            Ok(LangValue::List(out))
        }
        (a, b) => scalar2(a, b),
    }
}

fn real_or_int(v: f64) -> LangValue {
    if v.fract() == 0.0 && v.abs() < 9.0e15 {
        LangValue::Int(v as i64)
    } else {
        LangValue::Real(v)
    }
}

/// Listing readable per-op (dengan konstanta dan nama).
pub fn disassemble(prog: &KBytecode) -> String {
    let mut out = String::new();
    fn emit(bc: &KBytecode, label: &str, out: &mut String) {
        if !label.is_empty() {
            out.push_str(&format!("== {label} ==\n"));
        }
        for (i, op) in bc.ops.iter().enumerate() {
            let extra = match op {
                Op::PushConst(c) => match bc.consts.get(*c) {
                    Some(v) => format!("; {v}"),
                    None => String::new(),
                },
                Op::LoadName(n) | Op::StoreName(n) => bc
                    .names
                    .get(*n)
                    .map(|s| format!("; {s}"))
                    .unwrap_or_default(),
                _ => String::new(),
            };
            out.push_str(&format!("  {i:04} {op:?} {extra}\n").trim_end().to_string());
            out.push('\n');
        }
        for (i, f) in bc.funcs.iter().enumerate() {
            emit(f, &format!("lambda[{i}]"), out);
        }
    }
    emit(prog, "", &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str) -> LangValue {
        let prog = compile(src).unwrap_or_else(|e| panic!("compile `{src}`: {e}"));
        Kvm::new()
            .run(&prog)
            .unwrap_or_else(|e| panic!("run `{src}`: {e}"))
    }

    // ---- pipeline: eval == Kvm::run(compile(src)) --------------------
    #[test]
    fn round_trip_eval_equals_compile_run() {
        let progs = [
            "1+2*3",
            "a: 5\na * 3",
            "{x+y}[10;20]",
            "{x*x}' 1 2 3 4",
            "+/ 1 2 3 4",
            "-/ 1 2 3",
            "+\\ 1 2 3 4",
            "_sqrt 16",
            "| 1 2 3",
            "$[0; 1; 99]",
            "f: {$[x<2; 1; x * f[x-1]]}\nf 6",
        ];
        for src in progs {
            let a = crate::klang::eval(src)
                .unwrap_or_else(|e| panic!("eval `{src}`: {e}"));
            let prog = compile(src).unwrap_or_else(|e| panic!("compile `{src}`: {e}"));
            let b = Kvm::new()
                .run(&prog)
                .unwrap_or_else(|e| panic!("run `{src}`: {e}"));
            assert_eq!(a, b, "round-trip mismatch for `{src}`");
        }
    }

    // ---- struktur bytecode -------------------------------------------
    #[test]
    fn bytecode_fields() {
        let prog = compile("a: 5\na + 1").unwrap();
        assert!(prog.ops.contains(&Op::StoreName(0)));
        assert!(prog.ops.contains(&Op::LoadName(0)));
        assert!(prog.ops.contains(&Op::PushConst(0)));
        assert_eq!(prog.names, vec!["a".to_string()]);
        assert_eq!(prog.consts[0], LangValue::Int(5));
        assert!(prog.ops.last() == Some(&Op::Return));
    }
    #[test]
    fn make_list_emitted() {
        let prog = compile("1 2 3").unwrap();
        assert!(prog.ops.contains(&Op::MakeList(3)));
    }
    #[test]
    fn callfunc_for_direct_lambda_call() {
        let prog = compile("{x+y}[3;4]").unwrap();
        assert!(prog.ops.iter().any(|op| matches!(op, Op::CallFunc(_, 2))));
    }
    #[test]
    fn each_over_ops_emitted() {
        let prog = compile("{x*x}' 1 2 3").unwrap();
        assert!(prog.ops.contains(&Op::Each(1)));
        let prog2 = compile("0 +/ 1 2 3").unwrap();
        assert!(prog2.ops.contains(&Op::OverSeed));
        let prog3 = compile("+\\ 1 2 3").unwrap();
        assert!(prog3.ops.contains(&Op::Scan));
    }
    #[test]
    fn cond_uses_jumps() {
        let prog = compile("$[1; 2; 3]").unwrap();
        assert!(prog.ops.contains(&Op::JmpIfFalse(0)) || prog.ops.iter().any(|op| matches!(op, Op::JmpIfFalse(_))));
        assert!(prog.ops.iter().any(|op| matches!(op, Op::Jmp(_))));
    }
    #[test]
    fn compile_is_deterministic() {
        let a = compile("+/ 1 2 3").unwrap();
        let b = compile("+/ 1 2 3").unwrap();
        assert_eq!(a, b);
    }

    // ---- disassemble --------------------------------------------------
    #[test]
    fn disassemble_lists_opcodes() {
        let prog = compile("a: 5\nf: {x*a}\nf 3").unwrap();
        let txt = disassemble(&prog);
        for name in ["PushConst", "StoreName", "LoadName", "Return", "lambda"] {
            assert!(txt.contains(name), "missing {name} in:\n{txt}");
        }
        assert!(txt.contains(';')); // komentar konstanta/nama
    }

    // ---- step limit & runtime errors -----------------------------------
    #[test]
    fn step_limit_stops_infinite_recursion() {
        let prog = compile("g: {g 1}\ng 1").unwrap();
        let e = Kvm::new()
            .run(&prog)
            .expect_err("infinite recursion must fail");
        assert!(
            e.message.contains("step limit exceeded"),
            "{}",
            e.message
        );
    }
    #[test]
    fn custom_step_limit() {
        let prog = compile("f: {$[x<2; 1; x * f[x-1]]}\nf 10").unwrap();
        let e = Kvm::with_step_limit(100)
            .run(&prog)
            .expect_err("tiny limit must trip");
        assert_eq!(e.message, "step limit exceeded");
        // dan dengan limit cukup besar berjalan normal
        let v = Kvm::with_step_limit(10_000).run(&prog).unwrap();
        assert_eq!(v, LangValue::Int(3628800));
    }
    #[test]
    fn unbound_name_at_runtime() {
        let prog = compile("nope + 1").unwrap();
        let e = Kvm::new().run(&prog).expect_err("unbound name");
        assert!(e.message.contains("unbound"), "{}", e.message);
    }
    #[test]
    fn vm_matches_eval_for_each_and_scan() {
        for src in ["{x-x}' 1 2 3", "-\\ 1 2 3 4", "10 %/ 1 2 3"] {
            let a = crate::klang::eval(src).unwrap();
            let b = run(src);
            assert_eq!(a, b, "mismatch for `{src}`");
        }
    }

    // ---- primitif baru: bytecode -> run == eval, op muncul di listing ----
    #[test]
    fn new_array_ops_emit_and_run() {
        // (sumber, nama op yang harus muncul di disassembly)
        let cases: &[(&str, &str)] = &[
            ("3 # 1 2 3 4", "Take"),
            ("-2 # 1 2 3 4", "Take"),
            ("2 {. 1 2 3", "Take"),
            ("2 _ 1 2 3 4", "Drop"),
            ("1 }. 1 2 3", "Drop"),
            ("2 3 $ 1 2 3 4 5 6", "Reshape"),
            ("2 #. 1 0 1", "Decode"),
            ("#: 5", "Bits"),
            ("~ 0", "Not"),
            ("$ 42", "Stringify"),
        ];
        for (src, opname) in cases {
            let prog = compile(src).unwrap_or_else(|e| panic!("compile `{src}`: {e}"));
            let via_eval = crate::klang::eval(src)
                .unwrap_or_else(|e| panic!("eval `{src}`: {e}"));
            let via_vm = Kvm::new()
                .run(&prog)
                .unwrap_or_else(|e| panic!("run `{src}`: {e}"));
            assert_eq!(via_eval, via_vm, "parity mismatch for `{src}`");
            let listing = disassemble(&prog);
            assert!(
                listing.contains(opname),
                "op {opname} tidak ada di listing `{src}`:\n{listing}"
            );
        }
    }
    #[test]
    fn each_lr_emit_and_run() {
        for (src, opname) in [
            ("1 2 3 +/: 10", "EachRight"),
            ("10 20 +\\: 1 2 3", "EachLeft"),
            ("{x, y}\\:[1;2 3]", "EachLeft"),
            ("{y, x}/:[1;2 3]", "EachRight"),
        ] {
            let prog = compile(src).unwrap_or_else(|e| panic!("compile `{src}`: {e}"));
            assert!(
                prog.ops.iter().any(|op| match (opname, op) {
                    ("EachRight", Op::EachRight) | ("EachLeft", Op::EachLeft) => true,
                    _ => false,
                }),
                "op {opname} tidak di-compile untuk `{src}`"
            );
            let a = crate::klang::eval(src).unwrap();
            let b = Kvm::new().run(&prog).unwrap();
            assert_eq!(a, b, "parity mismatch for `{src}`");
            assert!(disassemble(&prog).contains(opname));
        }
    }
    #[test]
    fn vm_matches_eval_parity_table() {
        // Tabel parity: klang::eval == Kvm::run(compile(src)) untuk beragam
        // konstruksi (lama + baru).
        let progs = [
            "1+2*3",
            "a: 5\na * 3",
            "{x+y}[10;20]",
            "f: {x*x}\nf 3",
            "$[1; 5; 6]",
            "$[0; $[1; 2; 3]; 4]",
            "| 1 2 3",
            "* 4 5",
            "# 1 2 3",
            "! 5",
            "& 1 0 1",
            "3 ! 10",
            "1 2 , 3",
            ", 5",
            "1 2 ~ 1 2",
            "_sqrt 16",
            "_floor 3.7",
            "+/ 1 2 3",
            "0 +/ 1 2 3",
            "+\\ 1 2 3",
            "{x*x}' 1 2 3",
            "1 2 +' 10 20",
            "3 # 1 2 3 4",
            "-2 # 1 2 3 4",
            "5 # 1 2 3",
            "3 # 5",
            "2 _ 1 2 3 4",
            "-1 _ 1 2 3",
            "2 {. 1 2 3 4",
            "1 }. 1 2 3",
            "3 $ 5",
            "2 2 $ 1 2 3",
            "2 #. 1 0 1",
            "#: 5",
            "~ 0",
            "~' 1 0 1",
            "$ 42",
            "$ 1 2",
            "`abc",
            "`a ~ \"a\"",
            "\"abc\" < \"abd\"",
            "1 2 < 3 1",
            "1 2 3 +/: 10",
            "10 20 +\\: 1 2 3",
            "{x, y}\\:[1;2 3]",
            ",\\ 1 2 3",
            "|/ 1 2 3 4",
            "&/ 3 1 2",
            "g: {$[x<2; 1; x * g[x-1]]}\ng 6",
        ];
        for src in progs {
            let a = crate::klang::eval(src).unwrap_or_else(|e| panic!("eval `{src}`: {e}"));
            let prog = compile(src).unwrap_or_else(|e| panic!("compile `{src}`: {e}"));
            let b = Kvm::new()
                .run(&prog)
                .unwrap_or_else(|e| panic!("run `{src}`: {e}"));
            assert_eq!(a, b, "parity mismatch for `{src}`");
        }
    }
}

