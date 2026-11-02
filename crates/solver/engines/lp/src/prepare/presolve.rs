//! presolve:LP を、解が対応する小さな LP に変換する。基本の規則は固定変数・空の行・単一要素の行・空の列の 4 つで、
//! 選べる規則として冗長な行・強制される行(行の取りうる値の範囲を使う)・平行な行(`parallel.rs`)がある。変化が
//! 無くなるまで繰り返す。
//!
//! どの規則も等価な変換で、縮小した LP の最適解から元の最適解を `postsolve.rs` で戻せる。実行不能・非有界は
//! その場で判定する。説明と数式は `docs/book/src/techniques/lp/presolve.md`。関連:`mod.rs`、`../problem.rs`。

use wingopt_ir::{SparseRows, VarId};

use super::parallel::{self, RowBounds};
use super::postsolve::Postsolve;
use crate::tolerance::PRESOLVE_TOLERANCE;
use crate::{LpData, PresolveRules};

/// presolve の結果。
pub(crate) enum Presolved {
    /// 縮小した LP と、元へ戻す情報。
    Reduced(Box<LpData>, Postsolve),
    /// 実行不能(理由を添える)。
    Infeasible(String),
    /// 費用が下がり続ける空の列がある(残りが実行可能なら非有界)。
    InfeasibleOrUnbounded(String),
}

/// 縮小の途中の状態。
struct Work {
    lower: Vec<f64>,
    upper: Vec<f64>,
    row_lower: Vec<f64>,
    row_upper: Vec<f64>,
    /// 費用(固定した変数の分を定数項へ移すため)。
    cost: Vec<f64>,
    constant: f64,
    /// 固定した変数の値(固定していなければ `None`)。
    fixed: Vec<Option<f64>>,
    row_alive: Vec<bool>,
    /// 列ごとの (行, 係数)。
    columns: Vec<Vec<(usize, f64)>>,
}

/// LP を縮小する。`options` の選べる規則(冗長な行・強制される行・平行な行)も使う。
pub(crate) fn presolve(data: &LpData, options: PresolveRules) -> Presolved {
    let (var_count, row_count) = (data.vars(), data.rows_len());
    let mut columns = vec![Vec::new(); var_count];
    for i in 0..row_count {
        for (j, a) in data.row_terms(i) {
            columns[j].push((i, a));
        }
    }
    let mut state = Work {
        lower: data.lower.clone(),
        upper: data.upper.clone(),
        row_lower: data.row_lower.clone(),
        row_upper: data.row_upper.clone(),
        cost: data.cost.clone(),
        constant: data.constant,
        fixed: vec![None; var_count],
        row_alive: vec![true; row_count],
        columns,
    };
    loop {
        let mut changed = false;
        for j in 0..var_count {
            if state.fixed[j].is_none() && state.upper[j] - state.lower[j] <= PRESOLVE_TOLERANCE {
                state.fix(j, state.lower[j]);
                changed = true;
            }
        }
        for i in 0..row_count {
            if !state.row_alive[i] {
                continue;
            }
            let live: Vec<(usize, f64)> = data
                .row_terms(i)
                .filter(|&(j, _)| state.fixed[j].is_none())
                .collect();
            match live.as_slice() {
                [] => {
                    if state.row_lower[i] > PRESOLVE_TOLERANCE
                        || state.row_upper[i] < -PRESOLVE_TOLERANCE
                    {
                        return Presolved::Infeasible(format!(
                            "行 {i} は項が無いのに 0 を許しません"
                        ));
                    }
                }
                &[(j, a)] => {
                    if let Err(reason) = state.tighten(j, a, i) {
                        return Presolved::Infeasible(reason);
                    }
                }
                _ => match state.activity_rules(i, &live, options) {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(reason) => return Presolved::Infeasible(reason),
                },
            }
            state.row_alive[i] = false;
            changed = true;
        }
        if options.parallel_rows {
            match state.merge_parallel_rows(data) {
                Ok(merged) => changed |= merged,
                Err(reason) => return Presolved::Infeasible(reason),
            }
        }
        for j in 0..var_count {
            if state.fixed[j].is_some() || state.columns[j].iter().any(|&(i, _)| state.row_alive[i])
            {
                continue;
            }
            // どの行にも現れない変数は、費用が下がる側の上下限に置けば最適
            let c = data.cost[j];
            let value = if c > 0.0 {
                state.lower[j]
            } else if c < 0.0 {
                state.upper[j]
            } else {
                [state.lower[j], state.upper[j], 0.0]
                    .into_iter()
                    .find(|v| v.is_finite())
                    .unwrap_or(0.0)
            };
            if !value.is_finite() {
                return Presolved::InfeasibleOrUnbounded(format!(
                    "変数 {j} はどの制約にも現れず、費用が下がり続けます"
                ));
            }
            state.fix(j, value);
            changed = true;
        }
        if !changed {
            break;
        }
    }
    state.finish(data)
}

impl Work {
    /// 平行な行をまとめる(`parallel.rs`)。生きている行のうち、固定していない変数の項が 2 つ以上のものを比べる。
    fn merge_parallel_rows(&mut self, data: &LpData) -> Result<bool, String> {
        let rows = (0..data.rows_len())
            .filter(|&i| self.row_alive[i])
            .map(|i| {
                let live = data.row_terms(i).filter(|&(j, _)| self.fixed[j].is_none());
                (i, live.collect::<Vec<_>>())
            })
            .filter(|(_, live)| live.len() >= 2)
            .collect();
        parallel::merge(
            rows,
            &mut RowBounds {
                lower: &mut self.row_lower,
                upper: &mut self.row_upper,
                alive: &mut self.row_alive,
            },
        )
    }

    /// 変数 `j` を値 `value` に固定し、行の上下限と目的の定数項へ移す。
    fn fix(&mut self, j: usize, value: f64) {
        self.fixed[j] = Some(value);
        self.constant += self.cost[j] * value;
        for &(i, a) in &self.columns[j] {
            self.row_lower[i] -= a * value;
            self.row_upper[i] -= a * value;
        }
    }

    /// 単一要素の行 `l_i ≤ a x_j ≤ u_i` を、変数 `j` の上下限に移す。
    fn tighten(&mut self, j: usize, a: f64, i: usize) -> Result<(), String> {
        let (lo, up) = (self.row_lower[i] / a, self.row_upper[i] / a);
        let (lo, up) = if a > 0.0 { (lo, up) } else { (up, lo) };
        let new_lower = self.lower[j].max(lo);
        let new_upper = self.upper[j].min(up);
        if new_lower > new_upper + PRESOLVE_TOLERANCE {
            return Err(format!("行 {i} が変数 {j} の範囲を空にします"));
        }
        // 丸めでわずかに逆転したら同じ値にそろえる
        self.lower[j] = new_lower;
        self.upper[j] = new_upper.max(new_lower);
        Ok(())
    }

    /// 行 `i`(項 `live`)の取りうる値の範囲 `[L, U]` を使う規則。行を消したら `Ok(true)`。
    ///
    /// 冗長な行:`l_i ≤ L` かつ `U ≤ u_i` なら常に満たされるので消す。強制される行:`U = l_i` なら全変数を
    /// `U` を作る側の上下限に、`L = u_i` なら `L` を作る側に固定する(`U < l_i` か `L > u_i` なら実行不能)。
    fn activity_rules(
        &mut self,
        i: usize,
        live: &[(usize, f64)],
        options: PresolveRules,
    ) -> Result<bool, String> {
        let (low, high) = self.activity(live);
        let (lo_i, up_i) = (self.row_lower[i], self.row_upper[i]);
        if options.redundant_rows
            && low >= lo_i - PRESOLVE_TOLERANCE
            && high <= up_i + PRESOLVE_TOLERANCE
        {
            return Ok(true);
        }
        if !options.forcing_rows {
            return Ok(false);
        }
        if high < lo_i - PRESOLVE_TOLERANCE || low > up_i + PRESOLVE_TOLERANCE {
            return Err(format!("行 {i} は変数の上下限の範囲では満たせません"));
        }
        // 最大で下限ぎりぎり(at_max)か、最小で上限ぎりぎり(!at_max)なら、各変数の値が決まる
        let at_max = high.is_finite() && high <= lo_i + PRESOLVE_TOLERANCE;
        let at_min = low.is_finite() && low >= up_i - PRESOLVE_TOLERANCE;
        if !at_max && !at_min {
            return Ok(false);
        }
        for &(j, a) in live {
            let upper_side = (a > 0.0) == at_max;
            let value = if upper_side {
                self.upper[j]
            } else {
                self.lower[j]
            };
            self.fix(j, value);
        }
        Ok(true)
    }

    /// 項 `live` の行が、変数の上下限の範囲で取りうる値の (最小 L, 最大 U)。±∞ を含みうる。
    fn activity(&self, live: &[(usize, f64)]) -> (f64, f64) {
        live.iter().fold((0.0, 0.0), |(low, high), &(j, a)| {
            let (at_lower, at_upper) = (a * self.lower[j], a * self.upper[j]);
            (low + at_lower.min(at_upper), high + at_lower.max(at_upper))
        })
    }

    /// 残った変数と行で縮小した LP を作る。
    fn finish(self, data: &LpData) -> Presolved {
        let kept: Vec<usize> = (0..data.vars())
            .filter(|&j| self.fixed[j].is_none())
            .collect();
        let mut new_index = vec![usize::MAX; data.vars()];
        for (k, &j) in kept.iter().enumerate() {
            new_index[j] = k;
        }
        let mut rows = SparseRows::default();
        let (mut row_lower, mut row_upper) = (Vec::new(), Vec::new());
        for i in (0..data.rows_len()).filter(|&i| self.row_alive[i]) {
            let terms = data.row_terms(i).filter(|&(j, _)| self.fixed[j].is_none());
            rows.push_row(terms.map(|(j, a)| {
                (
                    VarId::from_index(new_index[j]).unwrap_or(VarId(u32::MAX)),
                    a,
                )
            }));
            row_lower.push(self.row_lower[i]);
            row_upper.push(self.row_upper[i]);
        }
        let reduced = LpData {
            lower: kept.iter().map(|&j| self.lower[j]).collect(),
            upper: kept.iter().map(|&j| self.upper[j]).collect(),
            cost: kept.iter().map(|&j| data.cost[j]).collect(),
            constant: self.constant,
            sense_sign: data.sense_sign,
            rows,
            row_lower,
            row_upper,
        };
        Presolved::Reduced(Box::new(reduced), Postsolve::new(self.fixed, kept))
    }
}
