//! 主単体法(2 段階)の反復。開始の基底(`Start`)から、主実行可能になるまで第 1 段階、その後に第 2 段階を行う。
//!
//! 第 1 段階は基底変数の実行不能量の和を最小化し(費用は外れた向きに ±1)、0 になったら第 2 段階で本来の費用を
//! 最小化する。1 反復は「被約費用(`lp.simplex.reduced_costs`)→ 入る変数(`lp.simplex.pricing`)→ 比の検定 → 更新」。
//! Devex と被約費用の更新は、枢軸行 `α_r·` を共有する。関連:`mod.rs`、`pricing.rs`、`reduced.rs`、`ratio.rs`。

use std::borrow::Cow;

use super::pricing::Pricer;
use super::ratio::{self, Step};
use super::reduced::Reduced;
use super::{Start, VarState, pivot_row, recompute_basic};
use crate::SimplexOptions;
use crate::run::{Limits, LpStatus, Run};
use crate::standard_form::StandardForm;
use crate::tolerance::{DEGENERATE_BEFORE_BLAND, PRIMAL_FEASIBILITY, iteration_cap};

/// 主単体法で解く。段階が切り替わるたびに `on_phase(名前, 反復回数)` を呼ぶ。
pub(super) fn solve(
    sf: &StandardForm,
    start: Start,
    options: SimplexOptions,
    limits: &Limits<'_>,
    mut on_phase: impl FnMut(&str, u64),
) -> Run {
    let n_all = sf.vars();
    let Start {
        mut state,
        mut x,
        mut basis,
        ..
    } = start;
    let mut pricer = Pricer::new(options.pricing, &state);
    let mut reduced = Reduced::new(options.reduced_costs, n_all);

    let cap = iteration_cap(sf.rows, n_all);
    let (mut iterations, mut degenerate) = (0u64, 0u32);
    let mut in_phase2 = false;
    on_phase("simplex.phase1", 0);
    let outcome = loop {
        if let Some(stop) = limits.check(iterations, cap) {
            break stop;
        }

        let phase1 = infeasibility(sf, &basis.head, &x) > PRIMAL_FEASIBILITY;
        if !phase1 && !in_phase2 {
            in_phase2 = true;
            on_phase("simplex.phase2", iterations);
        }
        let cost = if phase1 {
            Cow::Owned(phase1_cost(sf, &basis.head, &x))
        } else {
            Cow::Borrowed(sf.cost.as_slice())
        };
        reduced.prepare(sf, &basis, &cost, phase1);
        let bland = degenerate > DEGENERATE_BEFORE_BLAND;
        let Some(entering) = pricer.choose(sf, &state, |j| reduced.get(sf, &cost, j), bland) else {
            break if phase1 {
                LpStatus::Infeasible
            } else {
                LpStatus::Optimal
            };
        };

        let alpha = basis.ftran(sf, entering.var);
        let Some(step) = ratio::test(sf, &x, &basis.head, &alpha, entering) else {
            break if phase1 {
                LpStatus::Failed(
                    "第 1 段階で歩幅が無限になりました(数値的な問題の可能性)".to_owned(),
                )
            } else {
                LpStatus::Unbounded
            };
        };

        let entering_var = entering.var;
        x[entering_var] += entering.dir * step.t;
        for (&b, &a) in basis.head.iter().zip(&alpha) {
            x[b] -= entering.dir * a * step.t;
        }
        match step.step {
            Step::Flip => {
                let (s, v) = if entering.dir > 0.0 {
                    (VarState::AtUpper, sf.upper[entering_var])
                } else {
                    (VarState::AtLower, sf.lower[entering_var])
                };
                (state[entering_var], x[entering_var]) = (s, v);
            }
            Step::Pivot {
                row,
                value,
                leaves_as,
            } => {
                let leaving = basis.head[row];
                pricer.before_pivot(&state, &basis.head, entering_var, &alpha);
                // 枢軸行は基底を入れ替える前の B⁻¹ で作る
                let pivot_row = (pricer.needs_pivot_row() || reduced.needs_pivot_row())
                    .then(|| pivot_row(sf, &basis, row));
                (state[leaving], x[leaving]) = (leaves_as, value);
                state[entering_var] = VarState::Basic;
                basis.replace(sf, row, entering_var, &alpha);
                if let Some(pivot_row) = pivot_row {
                    pricer.after_pivot(&state, entering_var, leaving, &pivot_row);
                    reduced.after_pivot(entering_var, &pivot_row);
                }
            }
        }
        iterations += 1;
        // 進まない(退化した)枢軸が続いたら、巡回を防ぐため Bland の規則に切り替える(進んだら戻す)
        degenerate = if step.t <= PRIMAL_FEASIBILITY {
            degenerate + 1
        } else {
            0
        };
    };
    // 枢軸ごとの更新で溜まった誤差を減らすため、非基底変数の値から基底変数の値を計算し直して返す
    recompute_basic(sf, &basis, &mut x);
    Run::with_basis(outcome, x, iterations, &basis, state, None)
}

/// 基底変数が上下限を外れている量の和(第 1 段階の目的値)。
fn infeasibility(sf: &StandardForm, head: &[usize], x: &[f64]) -> f64 {
    head.iter()
        .map(|&b| (sf.lower[b] - x[b]).max(x[b] - sf.upper[b]).max(0.0))
        .sum()
}

/// 第 1 段階の費用:下限を下回る基底変数は −1、上限を上回る基底変数は +1、他は 0。
fn phase1_cost(sf: &StandardForm, head: &[usize], x: &[f64]) -> Vec<f64> {
    let mut cost = vec![0.0; sf.vars()];
    for &b in head {
        if x[b] < sf.lower[b] - PRIMAL_FEASIBILITY {
            cost[b] = -1.0;
        } else if x[b] > sf.upper[b] + PRIMAL_FEASIBILITY {
            cost[b] = 1.0;
        }
    }
    cost
}
