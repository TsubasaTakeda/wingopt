//! 決まる変数([`Definition`]):他の変数の値から計算できる変数を探し、探索で直接は動かさない。
//!
//! 線形の等式 `y = Σ a x + c` は y を決め、その等式は制約から外す。2 列の table で、1 列目の値ごとに 2 列目の値が
//! 1 つに決まるもの(モデラーが定数の配列の element から作る `[添字, 値]`)は、2 列目を表引きで決める。表に無い値の
//! ために table は制約に残す。関連:`compile.rs`(呼ぶ側)、`state.rs`(計算し直す側)。

use crate::num::{to_f64, to_i64};
use crate::tolerance::LOOKUP_MAX_WIDTH;
use crate::violation::Constraint;

/// 決まる変数の定義。入力は決まる変数でない。
#[derive(Debug, Clone)]
pub(crate) enum Definition {
    /// `y = Σ a_j x_j + constant`(係数と定数項は整数)。
    Linear {
        terms: Vec<(usize, f64)>,
        constant: f64,
    },
    /// `y = values[x − offset]`(表に無い x では `fallback`。そのとき残した table が違反する)。
    Lookup {
        input: usize,
        offset: i64,
        values: Vec<Option<i64>>,
        fallback: i64,
    },
}

impl Definition {
    /// 入力の変数。
    pub(crate) fn inputs(&self) -> Vec<usize> {
        match self {
            Self::Linear { terms, .. } => terms.iter().map(|&(v, _)| v).collect(),
            Self::Lookup { input, .. } => vec![*input],
        }
    }

    /// 入力の値から決まる値。
    pub(crate) fn value(&self, x: &[i64]) -> i64 {
        match self {
            Self::Linear { terms, constant } => {
                let sum: f64 = terms.iter().map(|&(v, a)| a * to_f64(x[v])).sum();
                to_i64((sum + constant).round())
            }
            Self::Lookup {
                input,
                offset,
                values,
                fallback,
            } => usize::try_from(x[*input] - offset)
                .ok()
                .and_then(|k| values.get(k).copied().flatten())
                .unwrap_or(*fallback),
        }
    }
}

/// 決まる変数を探す。線形の等式で決めたものは、その等式を `constraints` から外す。
///
/// y は他の定義の入力でなく、入力は決まる変数でないこと。線形の等式は y の係数が ±1(番号の大きい方を優先。
/// モデラーの補助の変数は後から作られる)で、入力の範囲から決まる y の範囲が y の上下限に収まること。
pub(crate) fn find_definitions(
    bounds: &[(i64, i64)],
    constraints: &mut Vec<Constraint>,
) -> Vec<Option<Definition>> {
    let mut defined: Vec<Option<Definition>> = vec![None; bounds.len()];
    let mut is_input = vec![false; bounds.len()];
    let mut keep = Vec::with_capacity(constraints.len());
    for c in constraints.drain(..) {
        match linear(&c, bounds, &defined, &is_input) {
            Some((y, def)) => {
                mark(&def, &mut is_input);
                defined[y] = Some(def);
            }
            None => keep.push(c),
        }
    }
    for c in &keep {
        if let Some((y, def)) = lookup(c, bounds, &defined, &is_input) {
            mark(&def, &mut is_input);
            defined[y] = Some(def);
        }
    }
    *constraints = keep;
    defined
}

fn mark(def: &Definition, is_input: &mut [bool]) {
    for v in def.inputs() {
        is_input[v] = true;
    }
}

/// 線形の等式 `y − Σ a_j x_j = c` から y の定義を作る。
fn linear(
    c: &Constraint,
    bounds: &[(i64, i64)],
    defined: &[Option<Definition>],
    is_input: &[bool],
) -> Option<(usize, Definition)> {
    let Constraint::Linear {
        terms,
        lower,
        upper,
    } = c
    else {
        return None;
    };
    if lower.total_cmp(upper).is_ne() || !lower.is_finite() || lower.fract() != 0.0 {
        return None;
    }
    for &(y, a) in terms.iter().rev() {
        if a.abs().total_cmp(&1.0).is_ne() || defined[y].is_some() || is_input[y] {
            continue;
        }
        let inputs: Vec<(usize, f64)> = terms
            .iter()
            .filter(|&&(v, _)| v != y)
            .map(|&(v, b)| (v, -b / a))
            .collect();
        if inputs
            .iter()
            .any(|&(v, b)| defined[v].is_some() || b.fract() != 0.0)
        {
            continue;
        }
        let constant = lower / a;
        let (mut lo, mut hi) = (constant, constant);
        for &(v, b) in &inputs {
            let (l, u) = (b * to_f64(bounds[v].0), b * to_f64(bounds[v].1));
            lo += l.min(u);
            hi += l.max(u);
        }
        if lo >= to_f64(bounds[y].0) && hi <= to_f64(bounds[y].1) {
            let def = Definition::Linear {
                terms: inputs,
                constant,
            };
            return Some((y, def));
        }
    }
    None
}

/// 2 列の table `[x, y]` で、x の値ごとに y が 1 つに決まり、y の値が y の上下限に収まるなら、y を表引きで決める。
fn lookup(
    c: &Constraint,
    bounds: &[(i64, i64)],
    defined: &[Option<Definition>],
    is_input: &[bool],
) -> Option<(usize, Definition)> {
    let Constraint::Table { vars, tuples } = c else {
        return None;
    };
    let &[input, output] = vars.as_slice() else {
        return None;
    };
    let free = |v: usize| defined[v].is_none();
    if input == output || !free(input) || !free(output) || is_input[output] {
        return None;
    }
    let (lo, hi) = bounds[input];
    let width = usize::try_from(hi - lo).ok()?.checked_add(1)?;
    if width > LOOKUP_MAX_WIDTH {
        return None;
    }
    let mut values = vec![None; width];
    for &[a, b] in tuples.as_chunks::<2>().0 {
        if !(bounds[output].0..=bounds[output].1).contains(&b) {
            return None;
        }
        let Some(slot) = usize::try_from(a - lo).ok().and_then(|k| values.get_mut(k)) else {
            continue; // x の上下限の外の組は使われない
        };
        match *slot {
            Some(old) if old != b => return None,
            _ => *slot = Some(b),
        }
    }
    let def = Definition::Lookup {
        input,
        offset: lo,
        values,
        fallback: bounds[output].0,
    };
    Some((output, def))
}
