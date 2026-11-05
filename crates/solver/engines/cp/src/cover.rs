//! 費用の上限の伝播子 [`Budget`] に使う被覆の行を、モデルの線形の行から選ぶ([`Covers`])。
//!
//! 係数が全て等しい 0-1 変数の行を、「k 個以上を 1 にする」被覆の行と「高々 1 つを 1 にする」詰め込みの行に分け、
//! 被覆の行の変数を詰め込みの行で組にまとめる。説明は `docs/book/src/techniques/cp/cost-bound.md`。
//! 関連:`prop/budget.rs`(伝播子)、`compile.rs`(呼ぶ側)。

use std::collections::{HashMap, HashSet};

use crate::num::to_i64;
use crate::prop::{Budget, Cover, Linear};
use crate::tolerance::LINEAR_SLACK;

/// 係数が全て等しい 0-1 変数の行が言う、1 にする数の下限 k と上限 m。
pub(crate) struct Cardinality {
    vars: Vec<usize>,
    /// 1 にする数の下限 k(片側が無限なら 0)。
    at_least: i64,
    /// 1 にする数の上限 m(片側が無限なら `None`)。
    at_most: Option<i64>,
}

/// モデルの被覆の行と詰め込みの行の索引。
pub(crate) struct Covers {
    rows: Vec<Cardinality>,
    /// 変数 → その変数を含む詰め込みの行(高々 1 つが 1)。
    packing: Vec<Vec<usize>>,
    /// 変数 → その変数を含む被覆の行(k ≥ 1)。
    covering: Vec<Vec<usize>>,
}

impl Covers {
    /// 制約の行 `rows` と変数の初めの上下限 `bounds` から作る。
    pub(crate) fn new(rows: &[&Linear], bounds: &[(i64, i64)]) -> Self {
        let rows: Vec<Cardinality> = rows
            .iter()
            .filter_map(|row| cardinality(row, |v| bounds[v] == (0, 1)))
            .collect();
        let (mut packing, mut covering) = (
            vec![Vec::new(); bounds.len()],
            vec![Vec::new(); bounds.len()],
        );
        for (r, row) in rows.iter().enumerate() {
            for &v in &row.vars {
                if row.at_most.is_some_and(|m| m <= 1) {
                    packing[v].push(r);
                }
                if row.at_least >= 1 {
                    covering[v].push(r);
                }
            }
        }
        Self {
            rows,
            packing,
            covering,
        }
    }

    /// 行 `Σ c_j x_j ≤ upper`(`terms` は `(変数, 係数)`)の伝播子を作る。被覆の行は、全ての変数の費用が 0 以上で、
    /// 安い順に k 個の費用の和(下限への寄与)が大きいものから、変数を他の選んだ行と共有しないものを選ぶ。1 本も
    /// 選べなければ `None`(線形の行だけで足りる)。
    pub(crate) fn budget(&self, terms: &[(usize, f64)], upper: f64) -> Option<Budget> {
        let cost: HashMap<usize, f64> = terms.iter().copied().collect();
        let of = |v: usize| cost.get(&v).copied().unwrap_or(0.0);
        let mut touched: Vec<usize> = terms
            .iter()
            .flat_map(|&(v, _)| self.covering[v].iter().copied())
            .collect();
        touched.sort_unstable();
        touched.dedup();
        let mut candidates: Vec<(f64, &Cardinality)> = touched
            .iter()
            .map(|&r| &self.rows[r])
            .filter(|row| row.vars.iter().all(|&v| of(v) >= 0.0))
            .map(|row| {
                let mut costs: Vec<f64> = row.vars.iter().map(|&v| of(v)).collect();
                costs.sort_by(f64::total_cmp);
                (costs.iter().take(need(row)).sum::<f64>(), row)
            })
            .filter(|(gain, _)| *gain > 0.0)
            .collect();
        candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut claimed = HashSet::new();
        let mut chosen = Vec::new();
        for (_, row) in candidates {
            if row.vars.iter().any(|v| claimed.contains(v)) {
                continue;
            }
            claimed.extend(row.vars.iter().copied());
            chosen.push(Cover {
                groups: self.groups(&row.vars, &of),
                need: need(row),
            });
        }
        if chosen.is_empty() {
            return None;
        }
        let mut place = HashMap::new();
        for (r, row) in chosen.iter().enumerate() {
            for (g, group) in row.groups.iter().enumerate() {
                place.extend(group.iter().map(|&(v, _)| (v, (r, g))));
            }
        }
        Some(Budget {
            loose: terms
                .iter()
                .copied()
                .filter(|(v, _)| !claimed.contains(v))
                .collect(),
            rows: chosen,
            place,
            upper,
        })
    }

    /// 被覆の行の変数 `vars` を、同じ詰め込みの行に入る変数ごとの組にまとめる(組の中は費用の昇順)。
    fn groups(&self, vars: &[usize], cost: &impl Fn(usize) -> f64) -> Vec<Vec<(usize, f64)>> {
        let mut left: HashSet<usize> = vars.iter().copied().collect();
        let mut groups = Vec::new();
        for &v in vars {
            if !left.remove(&v) {
                continue;
            }
            let mut group = vec![(v, cost(v))];
            // 最初の詰め込みの行に入る、まだ組に入れていない変数をまとめる(その行で高々 1 つが 1)
            if let Some(&p) = self.packing[v].first() {
                for &u in &self.rows[p].vars {
                    if left.remove(&u) {
                        group.push((u, cost(u)));
                    }
                }
            }
            group.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
            groups.push(group);
        }
        groups
    }
}

/// 被覆の行の k。
fn need(row: &Cardinality) -> usize {
    usize::try_from(row.at_least).unwrap_or(usize::MAX)
}

/// 係数が全て等しい `a` の 0-1 変数の行なら、1 にする数の下限と上限。`a < 0` なら向きを入れ替える。
pub(crate) fn cardinality(row: &Linear, binary: impl Fn(usize) -> bool) -> Option<Cardinality> {
    let &(_, a) = row.terms.first()?;
    if row
        .terms
        .iter()
        .any(|&(v, c)| (c - a).abs() > slack(a) || !binary(v))
    {
        return None;
    }
    let (low, high) = if a > 0.0 {
        (row.lower / a, row.upper / a)
    } else {
        (row.upper / a, row.lower / a)
    };
    let at_least = if low.is_finite() {
        to_i64((low - slack(low)).ceil()).max(0)
    } else {
        0
    };
    let at_most = high
        .is_finite()
        .then(|| to_i64((high + slack(high)).floor()));
    Some(Cardinality {
        vars: row.terms.iter().map(|&(v, _)| v).collect(),
        at_least,
        at_most,
    })
}

fn slack(v: f64) -> f64 {
    LINEAR_SLACK * (1.0 + v.abs())
}
