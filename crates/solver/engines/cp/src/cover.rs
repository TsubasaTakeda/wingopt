//! 費用の上限の伝播子 [`Budget`] に使う被覆の行を、モデルの線形の行から選ぶ([`Covers`])。
//!
//! 係数が全て等しい 0-1 変数の行を、「k 個以上を 1 にする」被覆の行と「高々 1 つを 1 にする」詰め込みの行に分け、
//! 被覆の行の変数を詰め込みの行で組にまとめ、変数の費用を行に持たせる。説明は `docs/book/src/techniques/cp/cost-bound.md`。
//! 関連:`prop/budget.rs`(伝播子)、`compile.rs`(呼ぶ側)。

use std::collections::{HashMap, HashSet};

use crate::num::to_i64;
use crate::prop::{Budget, Groups, Linear};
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
    /// 「ちょうど 1 つが 1」の行(割当の等式)の番号。
    exactly_one: Vec<usize>,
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
        let exactly_one = (0..rows.len())
            .filter(|&r| rows[r].at_least == 1 && rows[r].at_most == Some(1))
            .collect();
        Self {
            rows,
            packing,
            covering,
            exactly_one,
        }
    }

    /// 行 `Σ c_j x_j ≤ upper`(`terms` は `(変数, 係数)`)の伝播子を作る。使う被覆の行は、全ての変数の費用が 0 以上で、
    /// 安い順に k 個の費用の和(下限への寄与)が正のもの。`shared` なら費用を行に分けて持たせ([`Covers::split`])、
    /// そうでなければ寄与の大きい行から、変数を他の選んだ行と共有しないものを選ぶ([`Covers::disjoint`])。1 本も
    /// 選べなければ `None`(線形の行だけで足りる)。`shift` なら先に費用をずらす([`Covers::shifted`])。
    pub(crate) fn budget(
        &self,
        terms: &[(usize, f64)],
        upper: f64,
        shared: bool,
        shift: bool,
    ) -> Option<Budget> {
        let (shifted, constant) = if shift {
            self.shifted(terms)
        } else {
            (terms.to_vec(), 0.0)
        };
        let terms = &shifted[..];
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
        let order: Vec<&Cardinality> = candidates.into_iter().map(|(_, row)| row).collect();
        let mut rows = self.grouped(disjoint(order.iter().copied(), &of));
        if shared {
            // 根の下限(行の下限の和)の大きい方を使う。同じなら、費用をそのまま持たせる互いに素な方
            let split = self.grouped(self.split(order.iter().copied(), &of));
            if strength(&split) > strength(&rows) {
                rows = split;
            }
        }
        if rows.is_empty() {
            return None;
        }
        let claimed: HashSet<usize> = rows
            .iter()
            .flat_map(|(groups, _)| groups.iter().flatten().map(|&(v, _)| v))
            .collect();
        let loose = terms
            .iter()
            .copied()
            .filter(|(v, _)| !claimed.contains(v))
            .collect();
        Some(Budget::new(loose, rows, constant, upper))
    }

    /// 割当の等式ごとに、行の変数の費用から行の最小の費用 m を引き、m を定数に足す(`cp.shift_costs`)。行の中で
    /// ちょうど 1 つが 1 なので、どの解でも左辺は変わらない。費用が負の変数(確定済みのシフトとの違い 1 − x など)を
    /// 0 以上にして、被覆の行で数えられるようにする。変数を共有しない行を前から使い、m ≥ 0 の行は使わない(費用は
    /// 既に 0 以上で、ずらすと行への持たせ方だけが変わる)。
    /// 返すのは、ずらした項(`terms` に無かった変数は後ろに足す)と定数。
    fn shifted(&self, terms: &[(usize, f64)]) -> (Vec<(usize, f64)>, f64) {
        let mut cost: HashMap<usize, f64> = terms.iter().copied().collect();
        let (mut added, mut used, mut constant) = (Vec::new(), HashSet::new(), 0.0);
        for &r in &self.exactly_one {
            let row = &self.rows[r];
            if row.vars.iter().any(|v| used.contains(v)) {
                continue;
            }
            let m = row
                .vars
                .iter()
                .map(|v| cost.get(v).copied().unwrap_or(0.0))
                .fold(f64::INFINITY, f64::min);
            if m >= -slack(0.0) {
                continue;
            }
            used.extend(row.vars.iter().copied());
            constant += m;
            for &v in &row.vars {
                *cost.entry(v).or_insert_with(|| {
                    added.push(v);
                    0.0
                }) -= m;
            }
        }
        let shifted = terms
            .iter()
            .map(|&(v, _)| v)
            .chain(added)
            .map(|v| (v, cost[&v]))
            .collect();
        (shifted, constant)
    }

    /// 費用を行に分けて持たせる(`cp.cost_bound = shared`)。k の小さい行から順に、各変数の残りの費用のうち、行の
    /// k 番目に安い組の残りの費用 θ までをその行に持たせる(行の下限は全ての費用を持たせたときと同じ)。最後に残った
    /// 費用は、その変数を含む最初の行に戻す(どの行も変数を共有しなければ、cardinality と同じ費用になる)。
    fn split<'a>(
        &self,
        rows: impl Iterator<Item = &'a Cardinality>,
        cost: &impl Fn(usize) -> f64,
    ) -> Vec<(&'a Cardinality, HashMap<usize, f64>)> {
        let mut rows: Vec<(usize, &Cardinality)> = rows.enumerate().collect();
        // 寄与の大きい順に並んだものを、k の小さい順に並べ直す(同じ k の中は寄与の大きい順のまま)
        rows.sort_by_key(|&(_, row)| need(row));
        let mut left: HashMap<usize, f64> = HashMap::new();
        // 変数 → (その変数を含む最初の行、後の行に持たせた費用の和)
        let mut owner: HashMap<usize, (usize, f64)> = HashMap::new();
        let mut chosen: Vec<(usize, &Cardinality, HashMap<usize, f64>)> = Vec::new();
        for (rank, row) in rows {
            let groups = self.groups(&row.vars, &|v| {
                left.get(&v).copied().unwrap_or_else(|| cost(v))
            });
            let mut cheapest: Vec<f64> = groups.iter().map(|g| g[0].1).collect();
            cheapest.sort_by(f64::total_cmp);
            let Some(&theta) = need(row).checked_sub(1).and_then(|k| cheapest.get(k)) else {
                continue;
            };
            if theta <= 0.0 {
                continue;
            }
            let r = chosen.len();
            let share = row
                .vars
                .iter()
                .map(|&v| {
                    let rest = left.entry(v).or_insert_with(|| cost(v));
                    let s = rest.min(theta);
                    *rest -= s;
                    let (first, later) = owner.entry(v).or_insert((r, 0.0));
                    if *first != r {
                        *later += s;
                    }
                    (v, s)
                })
                .collect();
            chosen.push((rank, row, share));
        }
        // 最初の行には、後の行に持たせなかった残りを全て持たせる(共有しない変数は費用がそのまま。丸めで揺れない)
        for (v, (first, later)) in owner {
            chosen[first].2.insert(v, cost(v) - later);
        }
        // 寄与の大きい順に戻す(伝播で変数を固定する順が cardinality と揃う)
        chosen.sort_by_key(|&(rank, _, _)| rank);
        chosen
            .into_iter()
            .map(|(_, row, share)| (row, share))
            .collect()
    }

    /// 選んだ行と、行に持たせた費用を、組と k の組にする。
    fn grouped(&self, chosen: Vec<(&Cardinality, HashMap<usize, f64>)>) -> Vec<(Groups, usize)> {
        chosen
            .into_iter()
            .map(|(row, share)| (self.groups(&row.vars, &|v| share[&v]), need(row)))
            .collect()
    }

    /// 被覆の行の変数 `vars` を、同じ詰め込みの行に入る変数ごとの組にまとめる(組の中は費用の昇順)。
    fn groups(&self, vars: &[usize], cost: &impl Fn(usize) -> f64) -> Groups {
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

/// 寄与の大きい順に並んだ行 `rows` から、変数を他の選んだ行と共有しないものを選び、費用をそのまま持たせる
/// (`cp.cost_bound = cardinality`)。
fn disjoint<'a>(
    rows: impl Iterator<Item = &'a Cardinality>,
    cost: &impl Fn(usize) -> f64,
) -> Vec<(&'a Cardinality, HashMap<usize, f64>)> {
    let mut claimed = HashSet::new();
    let mut chosen = Vec::new();
    for row in rows {
        if row.vars.iter().any(|v| claimed.contains(v)) {
            continue;
        }
        claimed.extend(row.vars.iter().copied());
        chosen.push((row, row.vars.iter().map(|&v| (v, cost(v))).collect()));
    }
    chosen
}

/// 全ての変数が未定のときの、行の下限の和(行ごとに、組の最も安い費用の安い方から k 個)。
fn strength(rows: &[(Groups, usize)]) -> f64 {
    rows.iter()
        .map(|(groups, k)| {
            let mut cheapest: Vec<f64> = groups.iter().map(|g| g[0].1).collect();
            cheapest.sort_by(f64::total_cmp);
            cheapest.iter().take(*k).sum::<f64>()
        })
        .sum()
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
