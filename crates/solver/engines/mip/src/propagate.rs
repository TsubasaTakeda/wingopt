//! ノードの上下限の伝播([`Propagator`]、`mip.propagation`):行の取りうる範囲から、変数の上下限を詰める。
//!
//! 行 `lo ≤ Σ a_j x_j ≤ hi` で、他の変数の上下限から決まる取りうる範囲の最小・最大を使い、`x_j` が取れる範囲を求める
//! (整数変数は整数に丸める)。暫定解があれば、目的も「暫定値より良い」という 1 本の行として扱う。範囲が空になれば
//! そのノードは実行不能。「ちょうど 1 つが 1」の組の全ての変数を含む行では、組の寄与を 1 つの変数の係数として扱う
//! (`mip.exactly_one`、`exactly_one.rs`)。説明と数式は `docs/book/src/techniques/mip/propagation.md`。
//! 関連:`branch.rs`(使う側)。

use wingopt_solver_lp::LpData;

use crate::exactly_one::{ExactlyOne, RowGroups, parts};

use crate::tolerance::{INTEGRALITY, PROPAGATION_FEASIBILITY, PROPAGATION_MIN_CHANGE};

/// 伝播に使う行列の向き(列 → 行)と目的の行。
pub(crate) struct Propagator {
    /// 列 `j` を含む行は `col_rows[col_start[j]..col_start[j + 1]]`(目的の行は番号 `rows`)。
    col_start: Vec<usize>,
    col_rows: Vec<usize>,
    /// 目的の行(費用が 0 でない `(変数, 費用)`)。
    objective: Vec<(usize, f64)>,
    integer: Vec<bool>,
    /// 「ちょうど 1 つが 1」の組(`mip.exactly_one` が off なら `None`)。
    groups: Option<ExactlyOne>,
}

/// 調べる行の待ち行列(同じ行は 1 度だけ並ぶ)。
struct RowQueue {
    rows: Vec<usize>,
    queued: Vec<bool>,
    head: usize,
}

impl RowQueue {
    fn push(&mut self, i: usize) {
        if !self.queued[i] {
            self.queued[i] = true;
            self.rows.push(i);
        }
    }

    fn pop(&mut self) -> Option<usize> {
        let i = *self.rows.get(self.head)?;
        self.head += 1;
        self.queued[i] = false;
        Some(i)
    }
}

/// 1 本の行の取りうる範囲:有限な部分の和と、無限の項の数。
struct Activity {
    min: f64,
    min_infinite: usize,
    max: f64,
    max_infinite: usize,
}

impl Propagator {
    /// `data` の行列から作る(根で 1 回)。`groups` なら「ちょうど 1 つが 1」の組も使う。
    pub(crate) fn new(data: &LpData, integer: &[bool], groups: bool) -> Self {
        let (n, m) = (data.vars(), data.rows_len());
        let objective: Vec<(usize, f64)> = (0..n)
            .filter(|&j| data.cost[j] != 0.0)
            .map(|j| (j, data.cost[j]))
            .collect();
        let mut count = vec![0usize; n + 1];
        for i in 0..m {
            for v in data.rows.row(i).0 {
                count[v.index() + 1] += 1;
            }
        }
        for &(j, _) in &objective {
            count[j + 1] += 1;
        }
        for j in 0..n {
            count[j + 1] += count[j];
        }
        let mut next = count.clone();
        let mut col_rows = vec![0; count[n]];
        let rows_with_objective = (0..m)
            .flat_map(|i| data.rows.row(i).0.iter().map(move |v| (i, v.index())))
            .chain(objective.iter().map(|&(j, _)| (m, j)));
        for (i, j) in rows_with_objective {
            col_rows[next[j]] = i;
            next[j] += 1;
        }
        Self {
            col_start: count,
            col_rows,
            objective,
            integer: integer.to_vec(),
            groups: groups.then(|| ExactlyOne::new(data, integer)),
        }
    }

    /// 上下限 `lower`・`upper` を詰める。`changed` は前の伝播のあとに上下限が変わった変数(`None` なら全ての行を
    /// 調べる)、`cutoff` は目的 `cᵀx`(定数項を除く)が満たすべき上限(暫定解より良い解だけを探す)。範囲が空に
    /// なった(ノードが実行不能な)ら false。
    pub(crate) fn propagate(
        &self,
        data: &LpData,
        lower: &mut [f64],
        upper: &mut [f64],
        changed: Option<&[usize]>,
        cutoff: Option<f64>,
    ) -> bool {
        let m = data.rows_len();
        let mut queue = RowQueue {
            rows: Vec::new(),
            queued: vec![false; m + 1],
            head: 0,
        };
        match changed {
            None => (0..m).for_each(|i| queue.push(i)),
            Some(vars) => {
                for &j in vars {
                    for &i in self.rows_of(j) {
                        queue.push(i);
                    }
                }
            }
        }
        if cutoff.is_some() {
            queue.push(m);
        }
        // 連続変数の上下限が少しずつ詰まり続けるのを防ぐため、行を調べる回数に上限を置く
        let mut budget = 10 * (m + 1) + 1_000;
        while budget > 0
            && let Some(i) = queue.pop()
        {
            budget -= 1;
            let (row, lo, hi) = self.row(data, i, cutoff);
            let grouped = self.groups.as_ref().filter(|_| i < m).map(|g| g.row(i));
            let Some(tightened) = self.tighten_row(&row, grouped, lo, hi, lower, upper) else {
                return false;
            };
            for j in tightened {
                for &k in self.rows_of(j) {
                    if k != i && (k < m || cutoff.is_some()) {
                        queue.push(k);
                    }
                }
            }
        }
        true
    }

    fn rows_of(&self, j: usize) -> &[usize] {
        &self.col_rows[self.col_start[j]..self.col_start[j + 1]]
    }

    /// 行 `i` の `(変数, 係数)` と上下限(番号 `rows` は目的の行 `cᵀx ≤ cutoff`)。
    fn row(&self, data: &LpData, i: usize, cutoff: Option<f64>) -> (Vec<(usize, f64)>, f64, f64) {
        if i == data.rows_len() {
            let hi = cutoff.unwrap_or(f64::INFINITY);
            return (self.objective.clone(), f64::NEG_INFINITY, hi);
        }
        let (vars, coefs) = data.rows.row(i);
        let row = vars.iter().map(|v| v.index()).zip(coefs.iter().copied());
        (row.collect(), data.row_lower[i], data.row_upper[i])
    }

    /// 1 本の行で上下限を詰め、変わった変数を返す。行が満たせなければ `None`。`grouped` は項ごとの組の位置と
    /// 組ごとの行に無い変数(組として扱う項は、組の寄与の範囲で数える)。
    fn tighten_row(
        &self,
        row: &[(usize, f64)],
        grouped: Option<RowGroups<'_>>,
        lo: f64,
        hi: f64,
        lower: &mut [f64],
        upper: &mut [f64],
    ) -> Option<Vec<usize>> {
        let (no_slots, no_groups): RowGroups<'_> = (&[], &[]);
        let (slots, missing) = grouped.unwrap_or((no_slots, no_groups));
        let slot = |t: usize| slots.get(t).copied().flatten();
        let mut act = activity(row, slots, lower, upper);
        let groups = parts(row, slots, missing, lower, upper);
        for p in &groups {
            if !p.open {
                return None;
            }
            act.min += p.min;
            act.max += p.max;
        }
        let slack = |v: f64| PROPAGATION_FEASIBILITY * (1.0 + v.abs());
        if (act.min_infinite == 0 && act.min > hi + slack(hi))
            || (act.max_infinite == 0 && act.max < lo - slack(lo))
        {
            return None;
        }
        let mut tightened = Vec::new();
        for (t, &(j, a)) in row.iter().enumerate() {
            if let Some(s) = slot(t) {
                // 組の変数:j を 1 にすると組の寄与が a になる。行を外れるなら j は 0
                let p = groups[s];
                let too_big = act.min_infinite == 0 && act.min - p.min + a > hi + slack(hi);
                let too_small = act.max_infinite == 0 && act.max - p.max + a < lo - slack(lo);
                if too_big || too_small {
                    match self.apply(j, f64::NEG_INFINITY, 0.0, lower, upper) {
                        Some(true) => tightened.push(j),
                        Some(false) => {}
                        None => return None,
                    }
                }
                continue;
            }
            let (min_j, max_j) = if a > 0.0 {
                (a * lower[j], a * upper[j])
            } else {
                (a * upper[j], a * lower[j])
            };
            // j を除いた取りうる範囲の最小・最大(j 以外に無限の項があれば None)
            let rest_min = residual(act.min, act.min_infinite, min_j);
            let rest_max = residual(act.max, act.max_infinite, max_j);
            // a x_j ≤ hi − rest_min、a x_j ≥ lo − rest_max
            let (mut new_lo, mut new_hi) = (f64::NEG_INFINITY, f64::INFINITY);
            if let Some(rest) = rest_min.filter(|_| hi.is_finite()) {
                let bound = (hi - rest) / a;
                if a > 0.0 {
                    new_hi = bound;
                } else {
                    new_lo = bound;
                }
            }
            if let Some(rest) = rest_max.filter(|_| lo.is_finite()) {
                let bound = (lo - rest) / a;
                if a > 0.0 {
                    new_lo = new_lo.max(bound);
                } else {
                    new_hi = new_hi.min(bound);
                }
            }
            match self.apply(j, new_lo, new_hi, lower, upper) {
                Some(true) => tightened.push(j),
                Some(false) => {}
                None => return None,
            }
        }
        // 組の行に無い変数(係数 0 とみなす):1 にすると組の寄与が 0 になる。行を外れるなら 0(時刻添字型の開始時刻 0
        // の変数。これを固定しないと組の寄与の最小が 0 のまま残り、先行が次の仕事へ連鎖しない)
        for (p, absent) in groups.iter().zip(missing) {
            let too_big = act.min_infinite == 0 && act.min - p.min > hi + slack(hi);
            let too_small = act.max_infinite == 0 && act.max - p.max < lo - slack(lo);
            if !(too_big || too_small) {
                continue;
            }
            for &j in absent {
                match self.apply(j, f64::NEG_INFINITY, 0.0, lower, upper) {
                    Some(true) => tightened.push(j),
                    Some(false) => {}
                    None => return None,
                }
            }
        }
        Some(tightened)
    }

    /// 変数 `j` の上下限を `[new_lo, new_hi]` との共通部分に詰める。変われば `Some(true)`、空になれば `None`。
    fn apply(
        &self,
        j: usize,
        new_lo: f64,
        new_hi: f64,
        lower: &mut [f64],
        upper: &mut [f64],
    ) -> Option<bool> {
        let (mut lo, mut hi) = (new_lo, new_hi);
        if self.integer[j] {
            lo = (lo - INTEGRALITY).ceil();
            hi = (hi + INTEGRALITY).floor();
        } else {
            // 連続変数は、はっきり詰まるときだけ詰める(丸めの誤差で解けなくならないよう少し緩める)。無限の上下限から
            // 有限にするのは常に詰める(幅を ∞ にすると ∞ − ∞ = NaN の比較になり、最大の積載量やメイクスパンの上限が
            // 暫定値で詰まらなかった。MIP-3)
            let min_change = |v: f64| {
                if v.is_finite() {
                    PROPAGATION_MIN_CHANGE * (1.0 + v.abs())
                } else {
                    0.0
                }
            };
            lo = if lo > lower[j] + min_change(lower[j]) {
                lo - PROPAGATION_FEASIBILITY * (1.0 + lo.abs())
            } else {
                f64::NEG_INFINITY
            };
            hi = if hi < upper[j] - min_change(upper[j]) {
                hi + PROPAGATION_FEASIBILITY * (1.0 + hi.abs())
            } else {
                f64::INFINITY
            };
        }
        let mut changed = false;
        if lo > lower[j] {
            lower[j] = lo;
            changed = true;
        }
        if hi < upper[j] {
            upper[j] = hi;
            changed = true;
        }
        if lower[j] > upper[j] {
            let gap = lower[j] - upper[j];
            if self.integer[j] || gap > PROPAGATION_FEASIBILITY * (1.0 + upper[j].abs()) {
                return None;
            }
            lower[j] = upper[j];
        }
        Some(changed)
    }
}

/// 行の取りうる範囲 `Σ a_j x_j` のうち、組に入らない項(`slots[t]` が `None` か、`slots` が短い)の分。
fn activity(
    row: &[(usize, f64)],
    slots: &[Option<usize>],
    lower: &[f64],
    upper: &[f64],
) -> Activity {
    let mut act = Activity {
        min: 0.0,
        min_infinite: 0,
        max: 0.0,
        max_infinite: 0,
    };
    for (t, &(j, a)) in row.iter().enumerate() {
        if slots.get(t).copied().flatten().is_some() {
            continue;
        }
        let (lo, hi) = if a > 0.0 {
            (a * lower[j], a * upper[j])
        } else {
            (a * upper[j], a * lower[j])
        };
        if lo.is_finite() {
            act.min += lo;
        } else {
            act.min_infinite += 1;
        }
        if hi.is_finite() {
            act.max += hi;
        } else {
            act.max_infinite += 1;
        }
    }
    act
}

/// 合計(有限な部分 `total` と無限の項 `infinite` 個)から項 `part` を除いた値。無限なら `None`。
fn residual(total: f64, infinite: usize, part: f64) -> Option<f64> {
    match (infinite, part.is_finite()) {
        (0, _) => Some(total - part),
        (1, false) => Some(total),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::Propagator;
    use wingopt_ir::{GroupId, Model, ObjectiveLevel, TermId, VarId, VarKind};
    use wingopt_solver_lp::LpData;

    /// 最大の積載量 L(上限なし)を最小化し、L ≥ 3 x₀ + 5 x₁(x は 0-1)。
    fn max_load() -> LpData {
        let mut m = Model::default();
        for _ in 0..2 {
            m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap();
        }
        m.vars
            .push(VarKind::Continuous, 0.0, f64::INFINITY)
            .unwrap();
        let g = m.groups.push("rows").unwrap();
        m.linear
            .push(
                GroupId(g.0),
                vec![(VarId(0), 3.0), (VarId(1), 5.0), (VarId(2), -1.0)],
                0.0,
                f64::NEG_INFINITY,
                0.0,
            )
            .unwrap();
        m.objective
            .terms
            .push("load", vec![(VarId(2), 1.0)], 0.0)
            .unwrap();
        m.objective.levels.push(ObjectiveLevel {
            weights: vec![(TermId(0), 1.0)],
        });
        LpData::from_model(&m).unwrap()
    }

    #[test]
    fn cutoff_tightens_an_infinite_upper_bound() {
        // 暫定値の上限 L ≤ 4 で、無限だった L の上限が詰まり、5 x₁ ≤ L から x₁ = 0 に決まる(無限の上限からの
        // 詰まりを幅 ∞ − ∞ で比べて捨てていた。MIP-3)
        let data = max_load();
        let p = Propagator::new(&data, &[true, true, false], false);
        let (mut lower, mut upper) = (data.lower.clone(), data.upper.clone());
        assert!(p.propagate(&data, &mut lower, &mut upper, None, Some(4.0)));
        assert!(upper[2] < 4.1, "{upper:?}");
        assert!(upper[1] < 0.5, "{upper:?}");
    }
}
