//! Operasi primitif kmini: vektorisasi, monadik, dyadik, dan adverb
//! (each/fold/scan). (Dipecah dari vm.rs — perilaku verbatim.)

use super::{num, kind, int, to_items, ENUM_LIMIT, RtError};
use crate::kmini::lexer::Prim;
use crate::runner::ProgValue as Val;


// ---------------------------------------------------------------------------
// Operasi numerik vektor (dyadik & monadik, rekursif ke list bersarang)
// ---------------------------------------------------------------------------

/// Terapkan operasi skalar-per-elemen dengan vektorisasi otomatis:
/// kedua list → pairwise (panjang wajib sama), satu list → broadcast.
pub(super) fn numwise(a: &Val, b: &Val, leaf: &dyn Fn(f64, f64) -> Result<f64, RtError>) -> Result<Val, RtError> {
    match (a, b) {
        (Val::List(xs), Val::List(ys)) => {
            if xs.len() != ys.len() {
                return Err(format!("panjang list beda: {} vs {}", xs.len(), ys.len()));
            }
            let mut out = Vec::with_capacity(xs.len());
            for (x, y) in xs.iter().zip(ys.iter()) {
                out.push(numwise(x, y, leaf)?);
            }
            Ok(Val::List(out))
        }
        (Val::List(xs), _) => {
            let mut out = Vec::with_capacity(xs.len());
            for x in xs {
                out.push(numwise(x, b, leaf)?);
            }
            Ok(Val::List(out))
        }
        (_, Val::List(ys)) => {
            let mut out = Vec::with_capacity(ys.len());
            for y in ys {
                out.push(numwise(a, y, leaf)?);
            }
            Ok(Val::List(out))
        }
        _ => {
            let x = num(a)?;
            let y = num(b)?;
            Ok(Val::Number(leaf(x, y)?))
        }
    }
}

/// Sama seperti numwise tapi leaf mengembalikan Bool (perbandingan).
/// Aturan jenis: angka vs bool → koersi; teks vs teks hanya boleh di
/// `=`/`!=` (perbandingan urutan teks → error); teks vs angka → error.
pub(super) fn cmpwise(a: &Val, b: &Val, p: Prim, leaf: &dyn Fn(f64, f64) -> bool) -> Result<Val, RtError> {
    match (a, b) {
        (Val::List(xs), Val::List(ys)) => {
            if xs.len() != ys.len() {
                return Err(format!("panjang list beda: {} vs {}", xs.len(), ys.len()));
            }
            let mut out = Vec::with_capacity(xs.len());
            for (x, y) in xs.iter().zip(ys.iter()) {
                out.push(cmpwise(x, y, p, leaf)?);
            }
            Ok(Val::List(out))
        }
        (Val::List(xs), _) => {
            let mut out = Vec::with_capacity(xs.len());
            for x in xs {
                out.push(cmpwise(x, b, p, leaf)?);
            }
            Ok(Val::List(out))
        }
        (_, Val::List(ys)) => {
            let mut out = Vec::with_capacity(ys.len());
            for y in ys {
                out.push(cmpwise(a, y, p, leaf)?);
            }
            Ok(Val::List(out))
        }
        (Val::Text(x), Val::Text(y)) => match p {
            Prim::Eq => Ok(Val::Bool(x == y)),
            Prim::NotEq => Ok(Val::Bool(x != y)),
            _ => Err("perbandingan urutan (< > <= >=) tidak berlaku untuk teks".into()),
        },
        (Val::Text(_), _) | (_, Val::Text(_)) => Err(format!(
            "perbandingan antara teks dan {} tidak didukung",
            kind(if matches!(a, Val::Text(_)) { b } else { a })
        )),
        _ => {
            let x = num(a)?;
            let y = num(b)?;
            Ok(Val::Bool(leaf(x, y)))
        }
    }
}

/// Vektorisasi monadik numerik.
pub(super) fn mon_num(a: &Val, leaf: &dyn Fn(f64) -> Result<f64, RtError>) -> Result<Val, RtError> {
    match a {
        Val::List(xs) => {
            let mut out = Vec::with_capacity(xs.len());
            for x in xs {
                out.push(mon_num(x, leaf)?);
            }
            Ok(Val::List(out))
        }
        _ => Ok(Val::Number(leaf(num(a)?)?)),
    }
}


// ---------------------------------------------------------------------------
// Primitif monadik
// ---------------------------------------------------------------------------

pub(super) fn monad(p: Prim, a: &Val) -> Result<Val, RtError> {
    match p {
        Prim::Sub => mon_num(a, &|x| Ok(-x)), // negasi
        Prim::Div => mon_num(a, &|x| {
            if x == 0.0 {
                Err("reciproke: pembagian dengan nol".into())
            } else {
                Ok(1.0 / x)
            }
        }),
        Prim::Abs => mon_num(a, &|x| Ok(x.abs())),
        Prim::Not => mon_not(a),
        Prim::Max => Ok(match a {
            // monadik `|` = reverse; atom dikembalikan apa adanya (ala K)
            Val::List(xs) => Val::List(xs.iter().rev().cloned().collect()),
            other => other.clone(),
        }),
        Prim::Count => Ok(Val::Number(match a {
            Val::List(xs) => xs.len() as f64,
            Val::Text(s) => s.chars().count() as f64,
            _ => 1.0, // count atom = 1 (ala K)
        })),
        Prim::Mod => match a {
            // monadik `!` = enumerate 0..n-1
            Val::Number(n) if n.fract() == 0.0 && *n >= 0.0 => {
                let n = *n as usize;
                if n > ENUM_LIMIT {
                    return Err(format!("enumerate: n terlalu besar (maks {ENUM_LIMIT})"));
                }
                Ok(Val::List((0..n).map(|i| Val::Number(i as f64)).collect()))
            }
            other => Err(format!("enumerate: butuh bilangan bulat >= 0, dapat {}", kind(other))),
        },
        Prim::Mul => match a {
            // monadik `*` = first
            Val::List(xs) => xs
                .first()
                .cloned()
                .ok_or_else(|| "first: list kosong".to_string()),
            Val::Text(s) => match s.chars().next() {
                Some(c) => Ok(Val::Text(c.to_string())),
                None => Err("first: teks kosong".into()),
            },
            other => Ok(other.clone()), // first atom = atom
        },
        Prim::Cat => Ok(Val::List(vec![a.clone()])), // monadik `,` = enlist
        other => Err(format!("primitif '{}' tidak punya bentuk monadik", other.symbol())),
    }
}

/// Monadik `~` = not: Bool → negasi; angka → `x == 0`.
pub(super) fn mon_not(a: &Val) -> Result<Val, RtError> {
    match a {
        Val::Bool(b) => Ok(Val::Bool(!b)),
        Val::Number(n) => Ok(Val::Bool(*n == 0.0)),
        Val::List(xs) => {
            let mut out = Vec::with_capacity(xs.len());
            for x in xs {
                out.push(mon_not(x)?);
            }
            Ok(Val::List(out))
        }
        other => Err(format!("not: butuh angka/bool, dapat {}", kind(other))),
    }
}

// ---------------------------------------------------------------------------
// Primitif dyadik
// ---------------------------------------------------------------------------

pub(super) fn dyad(p: Prim, a: &Val, b: &Val) -> Result<Val, RtError> {
    match p {
        Prim::Add => numwise(a, b, &|x, y| Ok(x + y)),
        Prim::Sub => numwise(a, b, &|x, y| Ok(x - y)),
        Prim::Mul => numwise(a, b, &|x, y| Ok(x * y)),
        Prim::Div => numwise(a, b, &|x, y| {
            if y == 0.0 {
                Err("pembagian dengan nol".into())
            } else {
                Ok(x / y)
            }
        }),
        Prim::Max => numwise(a, b, &|x, y| Ok(x.max(y))),
        Prim::Min => numwise(a, b, &|x, y| Ok(x.min(y))),
        Prim::Mod => numwise(a, b, &|x, y| {
            // `x!y` = y mod x (ala K); sisa mengikuti tanda y (Rust rem).
            if x == 0.0 {
                Err("modulo dengan nol".into())
            } else {
                Ok(y % x)
            }
        }),
        Prim::Less => cmpwise(a, b, p, &|x, y| x < y),
        Prim::More => cmpwise(a, b, p, &|x, y| x > y),
        Prim::LEq => cmpwise(a, b, p, &|x, y| x <= y),
        Prim::GEq => cmpwise(a, b, p, &|x, y| x >= y),
        Prim::Eq => cmpwise(a, b, p, &|x, y| x == y),
        Prim::NotEq => cmpwise(a, b, p, &|x, y| x != y),
        Prim::Cat => {
            // Concat: atom di-enlist dulu (ala K: `1,(2;3)` = (1;2;3)).
            let mut items = to_items(a);
            items.extend(to_items(b));
            Ok(Val::List(items))
        }
        Prim::Count => {
            // Dyadik `#` = take: n#y.
            let n = int(a, "take")?;
            if n < 0 {
                return Err("take: n tidak boleh negatif".into());
            }
            let n = n as usize;
            match b {
                Val::List(xs) => {
                    if n > xs.len() {
                        return Err(format!("take: n ({n}) melebihi panjang list ({})", xs.len()));
                    }
                    Ok(Val::List(xs[..n].to_vec()))
                }
                _ => {
                    if n > 10_000_000 {
                        return Err("take: n terlalu besar".into());
                    }
                    Ok(Val::List(vec![b.clone(); n])) // replicate atom
                }
            }
        }
        other => Err(format!("primitif '{}' tidak punya bentuk dyadik", other.symbol())),
    }
}


// ---------------------------------------------------------------------------
// Adverb (each / fold kiri / scan)
// ---------------------------------------------------------------------------

/// `p'` monadik: map monad(p) per elemen list; atom langsung di-apply.
pub(super) fn each_mon(p: Prim, a: &Val) -> Result<Val, RtError> {
    match a {
        Val::List(xs) => {
            let mut out = Vec::with_capacity(xs.len());
            for x in xs {
                out.push(monad(p, x)?);
            }
            Ok(Val::List(out))
        }
        _ => monad(p, a),
    }
}

/// `p'` dyadik: pairwise bila kedua sisi list (panjang wajib sama),
/// broadcast bila satu sisi atom, langsung bila kedua sisi atom.
pub(super) fn each_dyad(p: Prim, a: &Val, b: &Val) -> Result<Val, RtError> {
    match (a, b) {
        (Val::List(xs), Val::List(ys)) => {
            if xs.len() != ys.len() {
                return Err(format!(
                    "each: panjang list beda: {} vs {}",
                    xs.len(),
                    ys.len()
                ));
            }
            let mut out = Vec::with_capacity(xs.len());
            for (x, y) in xs.iter().zip(ys.iter()) {
                out.push(dyad(p, x, y)?);
            }
            Ok(Val::List(out))
        }
        (Val::List(xs), _) => {
            let mut out = Vec::with_capacity(xs.len());
            for x in xs {
                out.push(dyad(p, x, b)?);
            }
            Ok(Val::List(out))
        }
        (_, Val::List(ys)) => {
            let mut out = Vec::with_capacity(ys.len());
            for y in ys {
                out.push(dyad(p, a, y)?);
            }
            Ok(Val::List(out))
        }
        _ => dyad(p, a, b),
    }
}

/// `p/` monadik: fold kiri tanpa nilai awal — list tidak kosong wajib.
/// Contoh: `+/!5` = ((((0+1)+2)+3)+4) = 10; `, /` menggabung satu level.
pub(super) fn fold_mon(p: Prim, a: &Val) -> Result<Val, RtError> {
    let xs = match a {
        Val::List(xs) => xs,
        other => return Err(format!("fold: butuh list, dapat {}", kind(other))),
    };
    let first = match xs.first() {
        Some(x) => x.clone(),
        None => return Err("fold: list kosong (fold butuh >= 1 elemen)".into()),
    };
    let mut acc = first;
    for x in &xs[1..] {
        acc = dyad(p, &acc, x)?;
    }
    Ok(acc)
}

/// `x p/ y`: fold kiri dengan nilai awal x (list kosong diperbolehkan).
pub(super) fn fold_dyad(p: Prim, a: &Val, b: &Val) -> Result<Val, RtError> {
    let xs = match b {
        Val::List(xs) => xs.clone(),
        other => vec![other.clone()], // atom diperlakukan sebagai list 1 elemen
    };
    let mut acc = a.clone();
    for x in &xs {
        acc = dyad(p, &acc, x)?;
    }
    Ok(acc)
}

/// `p\` monadik: prefix-scan fold kiri — hasil[i] = fold elemen 0..=i.
/// `+\!5` = (0;1;3;6;10). List kosong → list kosong.
pub(super) fn scan_mon(p: Prim, a: &Val) -> Result<Val, RtError> {
    let xs = match a {
        Val::List(xs) => xs,
        other => return Err(format!("scan: butuh list, dapat {}", kind(other))),
    };
    let mut out: Vec<Val> = Vec::with_capacity(xs.len());
    let mut acc: Option<Val> = None;
    for x in xs {
        acc = Some(match acc {
            None => x.clone(),
            Some(acc) => dyad(p, &acc, x)?,
        });
        out.push(acc.clone().unwrap());
    }
    Ok(Val::List(out))
}

/// `x p\ y`: prefix-scan dengan nilai awal x (tanpa memasukkan x ke hasil).
pub(super) fn scan_dyad(p: Prim, a: &Val, b: &Val) -> Result<Val, RtError> {
    let xs = match b {
        Val::List(xs) => xs.clone(),
        other => vec![other.clone()],
    };
    let mut acc = a.clone();
    let mut out = Vec::with_capacity(xs.len());
    for x in &xs {
        acc = dyad(p, &acc, x)?;
        out.push(acc.clone());
    }
    Ok(Val::List(out))
}
