//! 主単体法(2 段階)の反復。開始の基底(`Start`)から、主実行可能になるまで第 1 段階、その後に第 2 段階を行う。
//!
//! 第 1 段階は基底変数の実行不能量の和を最小化し(費用は外れた向きに ±1)、0 になったら第 2 段階で本来の費用を
//! 最小化する。1 反復は「被約費用(`lp.simplex.reduced_costs`)→ 入る変数(`lp.simplex.pricing`)→ 比の検定 → 更新」。
//! Devex と被約費用の更新は、枢軸行 `α_r·` を共有する。関連:`mod.rs`、`pricing.rs`、`reduced.rs`、`ratio.rs`。

use std::borrow::Cow;

use super::basis::Basis;
use super::pivot_row::PivotRow;
use super::pricing::Pricer;
use super::ratio::{self, Step};
use super::reduced::Reduced;
use super::{Start, VarState, recompute_basic};
use crate::SimplexOptions;
use crate::run::{Limits, LpStatus, Run};
use crate::sparse::SparseVector;
use crate::standard_form::StandardForm;
use crate::tolerance::{
    CANDIDATE_LIST_ROW_NONZEROS, CHEAP_PIVOT_ROW, DEGENERATE_BEFORE_BLAND, PRIMAL_FEASIBILITY,
    iteration_cap,
};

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
    let (mut pricer, mut reduced) = pricing_tools(sf, options, &state);
    // 枢軸行の作業領域:B⁻¹ の行 ρ_r と枢軸行 α_r·
    let mut work = (SparseVector::new(sf.rows), PivotRow::new(n_all));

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
                let kind = pivot_row(sf, &basis, row, (&pricer, &reduced), &mut work);
                (state[leaving], x[leaving]) = (leaves_as, value);
                state[entering_var] = VarState::Basic;
                basis.replace(sf, row, entering_var, &alpha);
                let moved = (entering_var, leaving);
                match kind {
                    RowKind::Full => {
                        let (values, nonzeros) = (work.1.values(), work.1.nonzeros());
                        pricer.after_pivot(&state, moved, values, nonzeros);
                        reduced.after_pivot_sparse(entering_var, values, nonzeros);
                    }
                    RowKind::Listed => {
                        let entry = |j: usize| sf.dot_column(j, work.0.values());
                        pricer.after_pivot_listed(&state, moved, alpha[row], entry);
                    }
                    RowKind::None => {}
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
    Run::with_basis(sf, outcome, x, iterations, &basis, state, None)
}

/// 入る変数の選び方と被約費用の状態を用意する。候補の一覧の auto は、行が密(全ての列を調べる手間が大きい)なら使う。
fn pricing_tools(
    sf: &StandardForm,
    options: SimplexOptions,
    state: &[VarState],
) -> (Pricer, Reduced) {
    let listed = options
        .candidate_list
        .unwrap_or_else(|| sf.nonzeros() >= CANDIDATE_LIST_ROW_NONZEROS.saturating_mul(sf.rows));
    let pricer = Pricer::new(options.pricing, state, listed);
    let mode = options.reduced_costs.resolve(pricer.uses_list());
    let reduced = Reduced::new(mode, sf.vars(), pricer.scans_all());
    (pricer, reduced)
}

/// 枢軸の後の更新に使う枢軸行の形。
enum RowKind {
    /// 要らない。
    None,
    /// 枢軸行 `α_r·` を全変数について作った(非ゼロの位置だけ)。
    Full,
    /// B⁻¹ の行 `ρ_r` だけ作った(候補の一覧の変数の `α_rj` を内積で求める)。
    Listed,
}

/// 位置 `row` の枢軸行を、Devex の重みと被約費用の更新に要る形で作る。候補の一覧の Devex は、触れる行の非ゼロの
/// 合計が列の数の `1 / CHEAP_PIVOT_ROW` 以下なら枢軸行を作って全ての重みを更新し、それより重ければ `ρ_r` だけ作る
/// (輸送問題では `ρ_r` がほぼ密で、枢軸行が 1 反復の手間の大半になった。LP-14)。
fn pivot_row(
    sf: &StandardForm,
    basis: &Basis,
    row: usize,
    (pricer, reduced): (&Pricer, &Reduced),
    (rho, row_work): &mut (SparseVector, PivotRow),
) -> RowKind {
    let full = pricer.needs_pivot_row() || reduced.needs_pivot_row();
    if !full && !pricer.needs_listed_row() {
        return RowKind::None;
    }
    basis.inverse_row_into(row, rho);
    if full || sf.row_combination_size(rho).saturating_mul(CHEAP_PIVOT_ROW) <= sf.vars() {
        row_work.fill(sf, rho);
        RowKind::Full
    } else {
        RowKind::Listed
    }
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
