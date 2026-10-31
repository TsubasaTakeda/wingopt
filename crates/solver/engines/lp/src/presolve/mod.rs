//! presolve:LP を、解が対応する小さな LP に変換する。規則は固定変数・空の行・単一要素の行・空の列の 4 つで、
//! 変化が無くなるまで繰り返す。
//!
//! どの規則も等価な変換で、縮小した LP の最適解から元の最適解を `postsolve.rs` で戻せる。実行不能・非有界は
//! その場で判定する。説明と数式は `docs/book/src/techniques/lp/presolve.md`。関連:`../problem.rs`。

mod postsolve;

pub(crate) use postsolve::Postsolve;
use wingopt_ir::{SparseRows, VarId};

use crate::LpData;
use crate::tolerance::PRESOLVE_TOLERANCE;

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
    constant: f64,
    /// 固定した変数の値(固定していなければ `None`)。
    fixed: Vec<Option<f64>>,
    row_alive: Vec<bool>,
    /// 列ごとの (行, 係数)。
    columns: Vec<Vec<(usize, f64)>>,
}

/// LP を縮小する。
pub(crate) fn presolve(data: &LpData) -> Presolved {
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
        constant: data.constant,
        fixed: vec![None; var_count],
        row_alive: vec![true; row_count],
        columns,
    };
    loop {
        let mut changed = false;
        for j in 0..var_count {
            if state.fixed[j].is_none() && state.upper[j] - state.lower[j] <= PRESOLVE_TOLERANCE {
                state.fix(j, state.lower[j], &data.cost);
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
                _ => continue,
            }
            state.row_alive[i] = false;
            changed = true;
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
            state.fix(j, value, &data.cost);
            changed = true;
        }
        if !changed {
            break;
        }
    }
    state.finish(data)
}

impl Work {
    /// 変数 `j` を値 `value` に固定し、行の上下限と目的の定数項へ移す。
    fn fix(&mut self, j: usize, value: f64, cost: &[f64]) {
        self.fixed[j] = Some(value);
        self.constant += cost[j] * value;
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
