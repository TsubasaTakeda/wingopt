//! IR の `Model` を CP エンジンの形([`Compiled`]:変数の上下限・伝播子・目的)にする。無効グループの制約は無視する。
//!
//! 変数の上下限は整数に丸め、無限の上下限は `UNBOUNDED_LIMIT` で切る。目的は最小化の向きに揃えた 1 本の線形式
//! ([`Objective`])にまとめる。関連:`prop/`(伝播子)、`solver.rs`(呼び出す側)。

use std::collections::BTreeMap;

use wingopt_ir::{GroupId, Literal, Model, Sense};

use crate::cover::{Covers, cardinality};
use crate::num::to_i64;
use crate::params::{AllDifferentRule, CostBound, CpConfig, NoOverlapRule};
use crate::prop::{
    AllDifferent, Clause, Cumulative, EdgeFinding, Element, Indicator, Linear, Lit, NoOverlap,
    Precedence, Propagator, Table, Task,
};
use crate::tolerance::{IMPROVEMENT, UNBOUNDED_LIMIT};

/// CP エンジンの形のモデル。
pub(crate) struct Compiled {
    /// 変数ごとの `[下限, 上限]`。
    pub(crate) bounds: Vec<(i64, i64)>,
    pub(crate) props: Vec<Propagator>,
    /// 目的(目的が無ければ `None`。最初の解で止める)。
    pub(crate) objective: Option<Objective>,
    /// 目的の上限の伝播子(`cp.cost_bound`。上限は暫定解が見つかるまで +∞)。
    pub(crate) cutoff: Option<Propagator>,
    /// モデルの変数の数(`bounds` のこれより後ろは、エンジンが足した順序の変数)。
    pub(crate) model_vars: usize,
    /// 探索で開始時刻より先に決める順序の変数(`cp.precedence_branching`)。
    pub(crate) orders: Vec<usize>,
}

/// 最小化の向きに揃えた目的 `Σ c_j x_j + constant`。
#[derive(Debug, Clone)]
pub(crate) struct Objective {
    pub(crate) terms: Vec<(usize, f64)>,
    pub(crate) constant: f64,
    /// 元の向きの値 = `sign` × 最小化の向きの値。
    pub(crate) sign: f64,
    /// 係数が全て整数(目的値が 1 刻み)。
    pub(crate) integral: bool,
}

impl Objective {
    /// 最小化の向きの目的値。
    pub(crate) fn value(&self, values: &[i64]) -> f64 {
        let sum: f64 = self
            .terms
            .iter()
            .map(|&(v, c)| c * crate::num::to_f64(values[v]))
            .sum();
        sum + self.constant
    }

    /// 目的の行(上限は暫定解が見つかるまで +∞)。
    pub(crate) fn row(&self) -> Linear {
        Linear {
            terms: self.terms.clone(),
            lower: f64::NEG_INFINITY,
            upper: f64::INFINITY,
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

/// `model` を CP エンジンの形にする。
pub(crate) fn compile(model: &Model, config: CpConfig) -> Result<Compiled, EmptyDomain> {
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
    let mut props = Vec::new();
    let lin = &model.linear;
    for i in (0..lin.len()).filter(|&i| active(lin.group[i])) {
        props.push(Propagator::Linear(row(
            lin.rows.row(i),
            lin.lower[i],
            lin.upper[i],
        )));
    }
    let g = &model.global;
    for i in (0..g.all_different.len()).filter(|&i| active(g.all_different.group[i])) {
        let vars = indices(g.all_different.vars.get(i));
        let hall = config.all_different == AllDifferentRule::HallIntervals;
        props.push(Propagator::AllDifferent(AllDifferent::new(vars, hall)));
    }
    let el = &g.element;
    for i in (0..el.len()).filter(|&i| active(el.group[i])) {
        props.push(Propagator::Element(Element {
            index: el.index[i].index(),
            array: indices(el.array.get(i)),
            result: el.result[i].index(),
        }));
    }
    let tb = &g.table;
    for i in (0..tb.len()).filter(|&i| active(tb.group[i])) {
        props.push(Propagator::Table(Table {
            vars: indices(tb.vars.get(i)),
            tuples: tb.tuples.get(i).iter().map(|&x| to_i64(x)).collect(),
        }));
    }
    let cl = &g.clause;
    for i in (0..cl.len()).filter(|&i| active(cl.group[i])) {
        let literals = cl.literals.get(i).iter().map(|&l| lit(l)).collect();
        props.push(Propagator::Clause(Clause { literals }));
    }
    let ind = &g.indicator;
    for i in (0..ind.len()).filter(|&i| active(ind.group[i])) {
        props.push(Propagator::Indicator(Indicator {
            literal: lit(ind.literal[i]),
            row: row(ind.rows.row(i), ind.lower[i], ind.upper[i]),
        }));
    }
    let iv = &model.intervals;
    let task = |k: wingopt_ir::IntervalId| Task {
        start: iv.start[k.index()].index(),
        size: to_i64(iv.size[k.index()]),
        presence: iv.presence[k.index()].map(lit),
    };
    let no = &g.no_overlap;
    let mut orders = Vec::new();
    for i in (0..no.len()).filter(|&i| active(no.group[i])) {
        let tasks: Vec<Task> = no.intervals.get(i).iter().map(|&k| task(k)).collect();
        if config.no_overlap == NoOverlapRule::EdgeFinding {
            let tasks = tasks.clone();
            props.push(Propagator::EdgeFinding(EdgeFinding { tasks }));
        }
        if config.precedence_branching {
            orders.extend(precedences(&tasks, &mut bounds, &mut props));
        }
        props.push(Propagator::NoOverlap(NoOverlap { tasks }));
    }
    let cu = &g.cumulative;
    for i in (0..cu.len()).filter(|&i| active(cu.group[i])) {
        let (tasks, demand) = cu.tasks(i).map(|(k, d)| (task(k), to_i64(d))).unzip();
        props.push(Propagator::Cumulative(Cumulative {
            tasks,
            demand,
            capacity: to_i64(cu.capacity[i]),
        }));
    }
    let objective = objective(model);
    let cutoff = cutoff(objective.as_ref(), &mut props, &bounds, config);
    Ok(Compiled {
        bounds,
        props,
        objective,
        cutoff,
        model_vars: vars.len(),
        orders,
    })
}

/// 常に存在する区間の組ごとに 0-1 の順序の変数を足し(`bounds` の末尾)、[`Precedence`] で結ぶ。足した変数を返す。
fn precedences(
    tasks: &[Task],
    bounds: &mut Vec<(i64, i64)>,
    props: &mut Vec<Propagator>,
) -> Vec<usize> {
    let fixed: Vec<&Task> = tasks
        .iter()
        .filter(|t| t.size > 0 && t.presence.is_none())
        .collect();
    let mut orders = Vec::new();
    for (k, &a) in fixed.iter().enumerate() {
        for &b in &fixed[k + 1..] {
            let order = bounds.len();
            bounds.push((0, 1));
            props.push(Propagator::Precedence(Precedence {
                a: *a,
                b: *b,
                order,
            }));
            orders.push(order);
        }
    }
    orders
}

/// 目的の上限の伝播子を返し、費用の上限の行の伝播子を `props` に足す(`cp.cost_bound` の cardinality・shared)。被覆の行が
/// 選べれば [`Budget`]、そうでなければ目的の行(費用の上限の行は、線形の行の伝播子だけ)。
fn cutoff(
    objective: Option<&Objective>,
    props: &mut Vec<Propagator>,
    bounds: &[(i64, i64)],
    config: CpConfig,
) -> Option<Propagator> {
    let shared = match config.cost_bound {
        CostBound::Linear => return objective.map(|o| Propagator::Linear(o.row())),
        CostBound::Cardinality => false,
        CostBound::Shared => true,
    };
    let rows: Vec<&Linear> = props
        .iter()
        .filter_map(|p| match p {
            Propagator::Linear(row) => Some(row),
            _ => None,
        })
        .collect();
    let covers = Covers::new(&rows, bounds);
    // 係数が等しくない(被覆・詰め込みの行でない)、上限のある行
    let budgets: Vec<Propagator> = rows
        .iter()
        .filter(|row| row.upper.is_finite() && cardinality(row, |v| bounds[v] == (0, 1)).is_none())
        .filter_map(|row| covers.budget(&row.terms, row.upper, shared, config.shift_costs))
        .map(Propagator::Budget)
        .collect();
    let cutoff = objective.map(|o| {
        covers
            .budget(&o.terms, f64::INFINITY, shared, config.shift_costs)
            .map_or_else(|| Propagator::Linear(o.row()), Propagator::Budget)
    });
    props.extend(budgets);
    cutoff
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

fn row((vars, coefs): (&[wingopt_ir::VarId], &[f64]), lower: f64, upper: f64) -> Linear {
    Linear {
        terms: vars
            .iter()
            .map(|v| v.index())
            .zip(coefs.iter().copied())
            .collect(),
        lower,
        upper,
    }
}

fn indices(vars: &[wingopt_ir::VarId]) -> Vec<usize> {
    vars.iter().map(|v| v.index()).collect()
}

fn lit(l: Literal) -> Lit {
    Lit {
        var: l.var.index(),
        negated: l.negated,
    }
}
