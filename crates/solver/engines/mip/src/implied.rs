//! 暗黙の整数変数の検出([`implied_integer`]):連続変数のうち、どのノードでも整数の値を取る最適解があるもの。
//!
//! 費用で片側へ押される連続変数が、整数の係数・整数の変数・整数の上下限だけでできた行から ±1 の係数で上下限を
//! 受けるなら、最適解ではその上下限のどれかに張り付くので整数になる(箱詰めの最大の積載量など)。目的値の整数性
//! (`bound.rs`)の判定に含める。分枝には使わない。説明は `docs/book/src/techniques/mip/branch-and-bound.md`。
//! 関連:`bound.rs`(使う側)、`tolerance.rs`。

use wingopt_solver_lp::LpData;

use crate::tolerance::OBJECTIVE_INTEGRALITY;

/// 変数ごとに、整数(`integer`)か暗黙の整数なら true。
///
/// 連続変数 j を暗黙の整数とするのは、費用 `c_j` が 0 でなく、次を全て満たすとき:費用が押す側の変数の上下限
/// (`c_j > 0` なら下限)が整数か無限、j を含む全ての行で j の係数が ±1、他の項は整数変数と整数の係数、行の有限な
/// 上下限は整数。このとき j の最適値は「押す側の上下限」と「行から決まる整数の上下限」の最も締まったものになる。
pub(crate) fn implied_integer(data: &LpData, integer: &[bool]) -> Vec<bool> {
    let integral = |v: f64| v.is_infinite() || (v - v.round()).abs() <= OBJECTIVE_INTEGRALITY;
    let mut implied = integer.to_vec();
    for j in 0..data.vars() {
        let c = data.cost[j];
        if integer[j] || c == 0.0 {
            continue;
        }
        let pushed_to = if c > 0.0 {
            data.lower[j]
        } else {
            data.upper[j]
        };
        implied[j] = integral(pushed_to);
    }
    for i in 0..data.rows_len() {
        let (vars, coefs) = data.rows.row(i);
        let bounds_integral = integral(data.row_lower[i]) && integral(data.row_upper[i]);
        let continuous: Vec<usize> = vars
            .iter()
            .map(|v| v.index())
            .filter(|&j| !integer[j])
            .collect();
        for (v, &a) in vars.iter().zip(coefs) {
            let j = v.index();
            if integer[j] || !implied[j] {
                continue;
            }
            // 行の他の項が全て整数変数と整数の係数で、j の係数が ±1、行の上下限が整数か
            let others_integral = continuous.len() == 1
                && vars
                    .iter()
                    .zip(coefs)
                    .all(|(w, &b)| w.index() == j || integral(b));
            if !(bounds_integral
                && others_integral
                && (a.abs() - 1.0).abs() <= OBJECTIVE_INTEGRALITY)
            {
                implied[j] = false;
            }
        }
    }
    implied
}

#[cfg(test)]
mod tests {
    use super::implied_integer;
    use wingopt_ir::{GroupId, Model, ObjectiveLevel, Sense, TermId, VarId, VarKind};
    use wingopt_solver_lp::LpData;

    /// 箱詰めの最大の積載量:L ≥ 3 x₀ + 5 x₁(x は 0-1)を最小化する L は暗黙の整数。
    /// 係数が整数でない行(L ≥ 2.5 x₀)があれば、暗黙の整数にはしない。
    fn model(coef: f64) -> (LpData, Vec<bool>) {
        let mut m = Model::default();
        for _ in 0..2 {
            m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap();
        }
        m.vars
            .push(VarKind::Continuous, 0.0, f64::INFINITY)
            .unwrap();
        let g = m.groups.push("rows").unwrap();
        let (x0, x1, load) = (VarId(0), VarId(1), VarId(2));
        m.linear
            .push(
                GroupId(g.0),
                vec![(load, 1.0), (x0, -coef), (x1, -5.0)],
                0.0,
                0.0,
                f64::INFINITY,
            )
            .unwrap();
        m.objective
            .terms
            .push("load", vec![(load, 1.0)], 0.0)
            .unwrap();
        m.objective.levels.push(ObjectiveLevel {
            weights: vec![(TermId(0), 1.0)],
        });
        m.objective.sense = Sense::Minimize;
        (LpData::from_model(&m).unwrap(), vec![true, true, false])
    }

    #[test]
    fn max_load_is_implied_integer() {
        let (data, integer) = model(3.0);
        assert_eq!(implied_integer(&data, &integer), vec![true, true, true]);
        let (data, integer) = model(2.5);
        assert_eq!(implied_integer(&data, &integer), vec![true, true, false]);
    }
}
