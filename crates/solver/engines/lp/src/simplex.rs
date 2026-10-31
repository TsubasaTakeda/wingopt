//! 上下限付き変数の改訂単体法(主単体法・2 段階)の反復。
//!
//! 第 1 段階は基底変数の実行不能量の和を最小化し(費用は外れた向きに ±1)、0 になったら第 2 段階で本来の費用を
//! 最小化する。1 反復は「単体乗数 → 入る変数 → 比の検定 → 更新」。工夫(規則の切り替え・再分解など)は
//! 入れていない最も単純な形。関連:`pricing.rs`、`ratio.rs`、`basis.rs`。

use std::time::Instant;

use wingopt_ir::Termination;
use wingopt_solver_api::StopToken;

use crate::basis::Basis;
use crate::pricing;
use crate::ratio::{self, Step};
use crate::standard_form::StandardForm;
use crate::tolerance::{PRIMAL_FEASIBILITY, iteration_cap};

/// 変数の状態。非基底変数は上下限のどちらか(自由変数は 0)に置く。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VarState {
    /// 基底変数。
    Basic,
    /// 下限にある非基底変数。
    AtLower,
    /// 上限にある非基底変数。
    AtUpper,
    /// 上下限の無い非基底変数(値は 0)。
    Free,
}

/// 反復の結末。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Outcome {
    Optimal,
    Infeasible,
    Unbounded,
    /// 時間制限・中断で止まった。
    Stopped(Termination),
    /// 数値的な問題などで続けられない。
    Failed(String),
}

/// 反復を止める条件。
pub(crate) struct Limits<'a> {
    pub(crate) deadline: Option<Instant>,
    pub(crate) stop: &'a StopToken,
}

/// 反復の結果。`x` は全変数(構造変数とスラック)の最後の値。
pub(crate) struct Run {
    pub(crate) outcome: Outcome,
    pub(crate) x: Vec<f64>,
    pub(crate) iterations: u64,
}

/// 標準形を解く。段階が切り替わるたびに `on_phase(名前, 反復回数)` を呼ぶ。
pub(crate) fn solve(
    sf: &StandardForm,
    limits: &Limits<'_>,
    mut on_phase: impl FnMut(&str, u64),
) -> Run {
    let n_all = sf.vars();
    let mut state = vec![VarState::Basic; n_all];
    let mut x = vec![0.0; n_all];
    for j in 0..sf.structurals {
        (state[j], x[j]) = initial_nonbasic(sf.lower[j], sf.upper[j]);
    }
    let mut basis = Basis::slack(sf);
    recompute_basic(sf, &basis, &mut x);

    let cap = iteration_cap(sf.rows, n_all);
    let mut iterations = 0u64;
    let mut in_phase2 = false;
    on_phase("phase1", 0);
    let outcome = loop {
        if limits.stop.is_stopped() {
            break Outcome::Stopped(Termination::Interrupted);
        }
        if limits.deadline.is_some_and(|d| Instant::now() >= d) {
            break Outcome::Stopped(Termination::TimeLimit);
        }
        if iterations >= cap {
            break Outcome::Failed(
                "反復回数が安全上限に達しました(数値的な問題の可能性)".to_owned(),
            );
        }

        let phase1 = infeasibility(sf, &basis, &x) > PRIMAL_FEASIBILITY;
        if !phase1 && !in_phase2 {
            in_phase2 = true;
            on_phase("phase2", iterations);
        }
        let cost = if phase1 {
            phase1_cost(sf, &basis, &x)
        } else {
            sf.cost.clone()
        };
        let c_basic: Vec<f64> = basis.head.iter().map(|&b| cost[b]).collect();
        let duals = basis.btran(&c_basic);
        let Some(entering) = pricing::choose(sf, &state, &cost, &duals) else {
            break if phase1 {
                Outcome::Infeasible
            } else {
                Outcome::Optimal
            };
        };

        let alpha = basis.ftran(sf, entering.var);
        let Some(step) = ratio::test(sf, &x, &basis.head, &alpha, entering) else {
            break if phase1 {
                Outcome::Failed(
                    "第 1 段階で歩幅が無限になりました(数値的な問題の可能性)".to_owned(),
                )
            } else {
                Outcome::Unbounded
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
                (state[leaving], x[leaving]) = (leaves_as, value);
                state[entering_var] = VarState::Basic;
                basis.replace(row, entering_var, &alpha);
            }
        }
        iterations += 1;
    };
    // 枢軸ごとの更新で溜まった誤差を減らすため、非基底変数の値から基底変数の値を計算し直して返す
    recompute_basic(sf, &basis, &mut x);
    Run {
        outcome,
        x,
        iterations,
    }
}

/// 非基底変数の初期状態と値:下限が有限なら下限、なければ上限、どちらも無ければ 0(自由)。
fn initial_nonbasic(lb: f64, ub: f64) -> (VarState, f64) {
    if lb.is_finite() {
        (VarState::AtLower, lb)
    } else if ub.is_finite() {
        (VarState::AtUpper, ub)
    } else {
        (VarState::Free, 0.0)
    }
}

/// 非基底変数の値から基底変数の値を計算し直す:`x_B = B⁻¹ (−N x_N)`。
fn recompute_basic(sf: &StandardForm, basis: &Basis, x: &mut [f64]) {
    let mut is_basic = vec![false; sf.vars()];
    for &b in &basis.head {
        is_basic[b] = true;
    }
    let mut rhs = vec![0.0; sf.rows];
    for j in (0..sf.vars()).filter(|&j| !is_basic[j] && x[j] != 0.0) {
        sf.for_each_in_column(j, |i, a| rhs[i] -= a * x[j]);
    }
    for (&b, v) in basis.head.iter().zip(basis.solve(&rhs)) {
        x[b] = v;
    }
}

/// 基底変数が上下限を外れている量の和(第 1 段階の目的値)。
fn infeasibility(sf: &StandardForm, basis: &Basis, x: &[f64]) -> f64 {
    basis
        .head
        .iter()
        .map(|&b| (sf.lower[b] - x[b]).max(x[b] - sf.upper[b]).max(0.0))
        .sum()
}

/// 第 1 段階の費用:下限を下回る基底変数は −1、上限を上回る基底変数は +1、他は 0。
fn phase1_cost(sf: &StandardForm, basis: &Basis, x: &[f64]) -> Vec<f64> {
    let mut cost = vec![0.0; sf.vars()];
    for &b in &basis.head {
        if x[b] < sf.lower[b] - PRIMAL_FEASIBILITY {
            cost[b] = -1.0;
        } else if x[b] > sf.upper[b] + PRIMAL_FEASIBILITY {
            cost[b] = 1.0;
        }
    }
    cost
}
