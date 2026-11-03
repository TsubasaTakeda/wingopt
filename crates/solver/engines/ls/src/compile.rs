//! IR の `Model` を局所探索の形([`Problem`]:変数の上下限・制約・目的)にする。無効グループの制約は無視する。
//!
//! 変数の上下限は整数に丸め、無限の上下限は `UNBOUNDED_LIMIT` で切る。目的は最小化の向きに揃えた 1 本の線形式に
//! まとめる。関連:`violation.rs`(制約)、`search.rs`(使う側)。

use std::collections::BTreeMap;

use wingopt_ir::{GroupId, IntervalId, Literal, Model, Sense, VarId};

use crate::defined::{Definition, find_definitions};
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

/// 最小化の向きに揃えた目的 `Σ c_j x_j + constant`。
pub(crate) struct Objective {
    pub(crate) terms: Vec<(usize, f64)>,
    pub(crate) constant: f64,
    /// 元の向きの値 = `sign` × 最小化の向きの値。
    pub(crate) sign: f64,
    integral: bool,
    /// 目的(定数項を除く)の下界:項ごとに変数の上下限の良い側を取った和。
    lower: f64,
}

impl Objective {
    /// 最小化の向きの目的値。
    pub(crate) fn value(&self, x: &[i64]) -> f64 {
        let sum: f64 = self.terms.iter().map(|&(v, c)| c * to_f64(x[v])).sum();
        sum + self.constant
    }

    /// 暫定値 `value` より良い解が無いと分かるか(改善の上限が目的の下界を下回る)。
    pub(crate) fn cannot_improve(&self, value: f64) -> bool {
        let target = value - self.constant;
        if self.integral {
            target - 1.0 < self.lower
        } else {
            target <= self.lower + IMPROVEMENT * (1.0 + self.lower.abs())
        }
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
    let objective = objective(model, &bounds);
    Ok(Problem {
        bounds,
        constraints: out,
        defined,
        objective,
    })
}

/// 目的のレベル(1 つだけ)を、最小化の向きの 1 本の線形式にまとめる。
fn objective(model: &Model, bounds: &[(i64, i64)]) -> Option<Objective> {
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
    // 項ごとに上下限の良い側を取った和(どの解の目的もこれ以上)
    let lower = terms
        .iter()
        .map(|&(v, c)| (c * to_f64(bounds[v].0)).min(c * to_f64(bounds[v].1)))
        .sum();
    Some(Objective {
        terms,
        constant,
        sign,
        integral,
        lower,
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
