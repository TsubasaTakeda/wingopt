//! IR の `Model` を局所探索の形([`Problem`]:変数の上下限・制約・目的)にする。無効グループの制約は無視する。
//!
//! 変数の上下限は整数に丸め、無限の上下限は `UNBOUNDED_LIMIT` で切る。目的は最小化の向きに揃えた 1 本の線形式に
//! まとめる。関連:`violation.rs`(制約)、`search.rs`(使う側)。

use std::collections::BTreeMap;

use wingopt_ir::{GroupId, IntervalId, Literal, Model, Sense, VarId};

use crate::num::{to_f64, to_i64};
use crate::tolerance::{IMPROVEMENT, UNBOUNDED_LIMIT};
use crate::violation::{Constraint, Lit, Task};

/// 局所探索の形のモデル。
pub(crate) struct Problem {
    /// 変数ごとの `[下限, 上限]`。
    pub(crate) bounds: Vec<(i64, i64)>,
    pub(crate) constraints: Vec<Constraint>,
    /// 決まる変数の定義(線形の等式から見つけ、その等式は制約から外す)。
    pub(crate) defined: Vec<Option<Definition>>,
    pub(crate) objective: Option<Objective>,
}

/// 決まる変数の定義 `y = Σ a_j x_j + constant`(係数と定数項は整数、入力は決まる変数でない)。
#[derive(Debug, Clone)]
pub(crate) struct Definition {
    pub(crate) terms: Vec<(usize, f64)>,
    constant: f64,
}

impl Definition {
    /// 入力の値から決まる値。
    pub(crate) fn value(&self, x: &[i64]) -> i64 {
        let sum: f64 = self.terms.iter().map(|&(v, a)| a * to_f64(x[v])).sum();
        to_i64((sum + self.constant).round())
    }
}

/// 最小化の向きに揃えた目的 `Σ c_j x_j + constant`。
pub(crate) struct Objective {
    pub(crate) terms: Vec<(usize, f64)>,
    pub(crate) constant: f64,
    /// 元の向きの値 = `sign` × 最小化の向きの値。
    pub(crate) sign: f64,
    integral: bool,
}

impl Objective {
    /// 最小化の向きの目的値。
    pub(crate) fn value(&self, x: &[i64]) -> f64 {
        let sum: f64 = self.terms.iter().map(|&(v, c)| c * to_f64(x[v])).sum();
        sum + self.constant
    }

    /// 暫定値 `value` より良い解の目的(定数項を除く)の上限。係数が全て整数なら 1 刻み。
    pub(crate) fn improving_limit(&self, value: f64) -> f64 {
        let target = value - self.constant;
        if self.integral {
            target - 1.0
        } else {
            target - IMPROVEMENT * (1.0 + target.abs())
        }
    }
}

/// 変数の上下限を整数に丸めると空になった(モデルが実行不能)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EmptyDomain;

/// `model` を局所探索の形にする。
pub(crate) fn compile(model: &Model) -> Result<Problem, EmptyDomain> {
    let vars = &model.vars;
    let mut bounds = Vec::with_capacity(vars.len());
    for i in 0..vars.len() {
        let lo = to_i64(vars.lb[i].max(-UNBOUNDED_LIMIT).ceil());
        let hi = to_i64(vars.ub[i].min(UNBOUNDED_LIMIT).floor());
        if lo > hi {
            return Err(EmptyDomain);
        }
        bounds.push((lo, hi));
    }
    let active = |g: GroupId| model.groups.active[g.index()];
    let mut out = Vec::new();
    let lin = &model.linear;
    for i in (0..lin.len()).filter(|&i| active(lin.group[i])) {
        out.push(Constraint::Linear {
            terms: terms(lin.rows.row(i)),
            lower: lin.lower[i],
            upper: lin.upper[i],
        });
    }
    let g = &model.global;
    for i in (0..g.all_different.len()).filter(|&i| active(g.all_different.group[i])) {
        let vars = indices(g.all_different.vars.get(i));
        out.push(Constraint::AllDifferent { vars });
    }
    let el = &g.element;
    for i in (0..el.len()).filter(|&i| active(el.group[i])) {
        out.push(Constraint::Element {
            index: el.index[i].index(),
            array: indices(el.array.get(i)),
            result: el.result[i].index(),
        });
    }
    let tb = &g.table;
    for i in (0..tb.len()).filter(|&i| active(tb.group[i])) {
        out.push(Constraint::Table {
            vars: indices(tb.vars.get(i)),
            tuples: tb.tuples.get(i).iter().map(|&x| to_i64(x)).collect(),
        });
    }
    let cl = &g.clause;
    for i in (0..cl.len()).filter(|&i| active(cl.group[i])) {
        let literals = cl.literals.get(i).iter().map(|&l| lit(l)).collect();
        out.push(Constraint::Clause { literals });
    }
    let ind = &g.indicator;
    for i in (0..ind.len()).filter(|&i| active(ind.group[i])) {
        out.push(Constraint::Indicator {
            literal: lit(ind.literal[i]),
            terms: terms(ind.rows.row(i)),
            lower: ind.lower[i],
            upper: ind.upper[i],
        });
    }
    let iv = &model.intervals;
    let task = |k: IntervalId| Task {
        start: iv.start[k.index()].index(),
        size: to_i64(iv.size[k.index()]),
        presence: iv.presence[k.index()].map(lit),
    };
    let no = &g.no_overlap;
    for i in (0..no.len()).filter(|&i| active(no.group[i])) {
        let tasks = no.intervals.get(i).iter().map(|&k| task(k)).collect();
        out.push(Constraint::NoOverlap { tasks });
    }
    let cu = &g.cumulative;
    for i in (0..cu.len()).filter(|&i| active(cu.group[i])) {
        let (tasks, demand) = cu.tasks(i).map(|(k, d)| (task(k), to_i64(d))).unzip();
        out.push(Constraint::Cumulative {
            tasks,
            demand,
            capacity: to_i64(cu.capacity[i]),
        });
    }
    let defined = find_definitions(&bounds, &mut out);
    Ok(Problem {
        bounds,
        constraints: out,
        defined,
        objective: objective(model),
    })
}

/// 線形の等式 `y − Σ a_j x_j = c` のうち、y が決まる変数にできるものを探し、その等式を `constraints` から外す。
///
/// y は係数 ±1(番号の大きい方を優先。モデラーの補助の変数は後から作られる)、入力は決まる変数でなく、
/// y は他の定義の入力でなく、入力の範囲から決まる y の範囲が y の上下限に収まること。
fn find_definitions(
    bounds: &[(i64, i64)],
    constraints: &mut Vec<Constraint>,
) -> Vec<Option<Definition>> {
    let mut defined: Vec<Option<Definition>> = vec![None; bounds.len()];
    let mut is_input = vec![false; bounds.len()];
    let mut keep = Vec::with_capacity(constraints.len());
    for c in constraints.drain(..) {
        match definition(&c, bounds, &defined, &is_input) {
            Some((y, def)) => {
                for &(v, _) in &def.terms {
                    is_input[v] = true;
                }
                defined[y] = Some(def);
            }
            None => keep.push(c),
        }
    }
    *constraints = keep;
    defined
}

fn definition(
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
            return Some((
                y,
                Definition {
                    terms: inputs,
                    constant,
                },
            ));
        }
    }
    None
}

/// 目的のレベル(1 つだけ)を、最小化の向きの 1 本の線形式にまとめる。
fn objective(model: &Model) -> Option<Objective> {
    let obj = &model.objective;
    let level = obj.levels.first()?;
    let sign = if obj.sense == Sense::Maximize {
        -1.0
    } else {
        1.0
    };
    let mut coef: BTreeMap<usize, f64> = BTreeMap::new();
    let mut constant = 0.0;
    for &(t, w) in &level.weights {
        let (vars, coefs) = obj.terms.rows.row(t.index());
        for (v, c) in vars.iter().zip(coefs) {
            *coef.entry(v.index()).or_default() += sign * w * c;
        }
        constant += sign * w * obj.terms.constant[t.index()];
    }
    let terms: Vec<(usize, f64)> = coef.into_iter().filter(|&(_, c)| c != 0.0).collect();
    let integral = terms.iter().all(|&(_, c)| c.fract() == 0.0);
    Some(Objective {
        terms,
        constant,
        sign,
        integral,
    })
}

fn terms((vars, coefs): (&[VarId], &[f64])) -> Vec<(usize, f64)> {
    vars.iter()
        .map(|v| v.index())
        .zip(coefs.iter().copied())
        .collect()
}

fn indices(vars: &[VarId]) -> Vec<usize> {
    vars.iter().map(|v| v.index()).collect()
}

fn lit(l: Literal) -> Lit {
    Lit {
        var: l.var.index(),
        negated: l.negated,
    }
}
