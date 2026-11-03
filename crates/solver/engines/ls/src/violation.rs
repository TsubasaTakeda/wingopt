//! 制約([`Constraint`])と、その違反量 `v_c(x) ≥ 0`(0 なら満たす)。局所探索はこの重み付きの和を減らす。
//!
//! 違反量は満たすまでの距離が段階的に減るように選ぶ(table は最も近い組との違う成分の数、cumulative は
//! 容量を超えた面積など)。表は `docs/book/src/techniques/ls/local-search.md`。関連:`compile.rs`、`search.rs`。

use std::collections::HashSet;

use crate::num::to_f64;
use crate::tolerance::LINEAR_SLACK;

/// 区間 `[s, s + size)`。`presence` が偽なら制約から外れる。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Task {
    pub(crate) start: usize,
    pub(crate) size: i64,
    pub(crate) presence: Option<Lit>,
}

/// 0-1 変数 `var` のリテラル(`negated` なら 0 のとき真)。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Lit {
    pub(crate) var: usize,
    pub(crate) negated: bool,
}

impl Lit {
    fn holds(self, x: &[i64]) -> bool {
        (x[self.var] == 1) != self.negated
    }
}

/// 局所探索で扱う制約。
pub(crate) enum Constraint {
    /// `lower ≤ Σ a_j x_j ≤ upper`(目的の行にも使う)。
    Linear {
        terms: Vec<(usize, f64)>,
        lower: f64,
        upper: f64,
    },
    AllDifferent {
        vars: Vec<usize>,
    },
    /// `result = array[index]`。
    Element {
        index: usize,
        array: Vec<usize>,
        result: usize,
    },
    /// 値の組が `tuples`(平らに並べた組)のどれかに一致する。
    Table {
        vars: Vec<usize>,
        tuples: Vec<i64>,
    },
    Clause {
        literals: Vec<Lit>,
    },
    Indicator {
        literal: Lit,
        terms: Vec<(usize, f64)>,
        lower: f64,
        upper: f64,
    },
    NoOverlap {
        tasks: Vec<Task>,
    },
    Cumulative {
        tasks: Vec<Task>,
        demand: Vec<i64>,
        capacity: i64,
    },
}

impl Constraint {
    /// 違反量が変わりうる変数。
    pub(crate) fn vars(&self) -> Vec<usize> {
        let tasks = |tasks: &[Task]| {
            let mut v: Vec<usize> = tasks.iter().map(|t| t.start).collect();
            v.extend(tasks.iter().filter_map(|t| t.presence.map(|l| l.var)));
            v
        };
        match self {
            Self::Linear { terms, .. } => terms.iter().map(|&(v, _)| v).collect(),
            Self::AllDifferent { vars } | Self::Table { vars, .. } => vars.clone(),
            Self::Element {
                index,
                array,
                result,
            } => {
                let mut v = vec![*index, *result];
                v.extend(array);
                v
            }
            Self::Clause { literals } => literals.iter().map(|l| l.var).collect(),
            Self::Indicator { literal, terms, .. } => {
                let mut v = vec![literal.var];
                v.extend(terms.iter().map(|&(v, _)| v));
                v
            }
            Self::NoOverlap { tasks: t } | Self::Cumulative { tasks: t, .. } => tasks(t),
        }
    }

    /// 違反量(0 なら満たす)。
    pub(crate) fn violation(&self, x: &[i64]) -> f64 {
        match self {
            Self::Linear {
                terms,
                lower,
                upper,
            } => linear(terms, *lower, *upper, x),
            Self::AllDifferent { vars } => {
                let mut seen: HashSet<i64> = HashSet::with_capacity(vars.len());
                let repeated = vars.iter().filter(|&&v| !seen.insert(x[v]));
                count(repeated.count())
            }
            Self::Element {
                index,
                array,
                result,
            } => {
                if let Some(&v) = usize::try_from(x[*index]).ok().and_then(|k| array.get(k)) {
                    to_f64((x[*result] - x[v]).abs())
                } else {
                    // 添字が範囲外:範囲までの距離 + 1
                    let len = i64::try_from(array.len()).unwrap_or(i64::MAX);
                    to_f64((-x[*index]).max(x[*index] - len + 1)) + 1.0
                }
            }
            Self::Table { vars, tuples } => {
                let nearest = tuples
                    .chunks_exact(vars.len().max(1))
                    .map(|t| vars.iter().zip(t).filter(|&(&v, &a)| x[v] != a).count())
                    .min();
                // 許す組が無ければ、満たせないので変数の数を違反量にする
                count(nearest.unwrap_or(vars.len()))
            }
            Self::Clause { literals } => {
                if literals.iter().any(|l| l.holds(x)) {
                    0.0
                } else {
                    1.0
                }
            }
            Self::Indicator {
                literal,
                terms,
                lower,
                upper,
            } => {
                if literal.holds(x) {
                    linear(terms, *lower, *upper, x)
                } else {
                    0.0
                }
            }
            Self::NoOverlap { tasks } => overlap(&present(tasks, None, x)),
            Self::Cumulative {
                tasks,
                demand,
                capacity,
            } => excess_area(&present(tasks, Some(demand), x), *capacity),
        }
    }
}

fn linear(terms: &[(usize, f64)], lower: f64, upper: f64, x: &[i64]) -> f64 {
    let value: f64 = terms.iter().map(|&(v, a)| a * to_f64(x[v])).sum();
    linear_amount(value, lower, upper)
}

/// `Σ a x = value` の線形制約 `[lower, upper]` の違反量(丸め程度のはみ出しは 0)。
pub(crate) fn linear_amount(value: f64, lower: f64, upper: f64) -> f64 {
    let amount = (lower - value).max(value - upper).max(0.0);
    if amount <= LINEAR_SLACK * (1.0 + value.abs()) {
        0.0
    } else {
        amount
    }
}

fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// 存在して長さが正の区間の `(開始, 終了, 需要)`。
fn present(tasks: &[Task], demand: Option<&[i64]>, x: &[i64]) -> Vec<(i64, i64, i64)> {
    tasks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.size > 0 && t.presence.is_none_or(|l| l.holds(x)))
        .map(|(k, t)| {
            let s = x[t.start];
            (s, s + t.size, demand.map_or(1, |d| d[k]))
        })
        .filter(|&(_, _, d)| d > 0)
        .collect()
}

/// 区間どうしの重なりの長さの和(開始の順に並べ、それまでの最も遅い終了と比べる)。
fn overlap(tasks: &[(i64, i64, i64)]) -> f64 {
    let mut sorted = tasks.to_vec();
    sorted.sort_unstable();
    let mut latest_end = i64::MIN;
    let mut total = 0;
    for &(start, end, _) in &sorted {
        total += latest_end.min(end).saturating_sub(start).max(0);
        latest_end = latest_end.max(end);
    }
    to_f64(total)
}

/// 需要の和が容量を超えた面積 `Σ_t max(0, 需要の和(t) − 容量)`。
fn excess_area(tasks: &[(i64, i64, i64)], capacity: i64) -> f64 {
    let mut events: Vec<(i64, i64)> = tasks
        .iter()
        .flat_map(|&(s, e, d)| [(s, d), (e, -d)])
        .collect();
    events.sort_unstable();
    let (mut load, mut area) = (0, 0);
    for w in events.windows(2) {
        load += w[0].1;
        area += (load - capacity).max(0) * (w[1].0 - w[0].0);
    }
    to_f64(area)
}
