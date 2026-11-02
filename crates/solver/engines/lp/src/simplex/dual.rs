//! 双対単体法(上下限付き変数)の反復。双対実行可能な基底(全ての非基底変数の被約費用が正しい符号)から始め、
//! 双対実行可能性を保ったまま、主実行不能な基底変数を 1 つずつ上下限へ追い出す。主実行可能になれば最適。
//!
//! 1 反復は「出る変数(`dual_pricing.rs` の規則)→ 枢軸行(行方向の写しから)→ 双対の比の検定で入る変数 →
//! 基底の入れ替え」。被約費用は `reduced.rs`(更新か計算し直し)、基底変数の値は歩幅で更新する。第 1 段階は要らない。説明と数式は `docs/book/src/techniques/lp/dual-simplex.md`。関連:`mod.rs`、`primal.rs`。

use super::dual_pricing::DualWeights;
use super::pivot_row::PivotRow;
use super::reduced::Reduced;
use super::{Start, VarState, recompute_basic};
use crate::SimplexOptions;
use crate::run::{Limits, LpStatus, Run};
use crate::standard_form::StandardForm;
use crate::tolerance::{
    DEGENERATE_BEFORE_BLAND, DUAL_FEASIBILITY, PIVOT, PRIMAL_FEASIBILITY, REDUCED_COST_REFRESH,
    iteration_cap,
};

/// 出る変数:位置 `row`、追い出す先の値 `target`、出たあとの状態、増やす向きか(`increase`)。
struct Leaving {
    row: usize,
    target: f64,
    leaves_as: VarState,
    increase: bool,
}

/// 双対単体法で解く。`start` は双対実行可能であること(`mod.rs` の `dual_feasible` で確かめる)。出る変数の選び方と
/// 被約費用の求め方は `options` に従う。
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
        edge_weights,
    } = start;
    let cap = iteration_cap(sf.rows, n_all);
    let (mut iterations, mut degenerate) = (0u64, 0u32);
    on_phase("simplex.dual", 0);
    let mut weights = DualWeights::new(options.dual_pricing, &basis, edge_weights);
    let mut reduced = Reduced::new(options.reduced_costs, n_all);
    let mut row = PivotRow::new(n_all);
    let outcome = loop {
        if let Some(stop) = limits.check(iterations, cap) {
            break stop;
        }
        let bland = degenerate > DEGENERATE_BEFORE_BLAND;
        let Some(leaving) = choose_leaving(sf, &basis.head, &x, &weights, bland) else {
            break LpStatus::Optimal;
        };
        // 被約費用(`lp.simplex.reduced_costs`:計算し直すか、前の値を更新するか)と枢軸行 α_r· = (B⁻¹)_r A
        reduced.prepare(sf, &basis, &sf.cost, false);
        let rho = basis.inverse_row(leaving.row).into_owned();
        row.fill(sf, &rho);
        let d = |j| reduced.get(sf, &sf.cost, j);
        let Some((entering, step)) = choose_entering(sf, &state, &row, d, &leaving, bland) else {
            // 枢軸行に動かせる変数が無い:この行はどうやっても満たせない(双対が非有界)
            break LpStatus::Infeasible;
        };
        let alpha = basis.ftran(sf, entering);
        if alpha[leaving.row].abs() < PIVOT {
            break LpStatus::Failed("双対単体法の枢軸が小さすぎます(数値的な問題)".to_owned());
        }
        weights.update(&basis, &rho, leaving.row, &alpha);
        // 主の歩幅:入る変数を Δ 動かすと基底変数は −α Δ 動くので、出る変数がちょうど目標に着く Δ を選ぶ
        let out = basis.head[leaving.row];
        let delta = (x[out] - leaving.target) / alpha[leaving.row];
        x[entering] += delta;
        for (&b, &a) in basis.head.iter().zip(&alpha) {
            x[b] -= a * delta;
        }
        (state[out], x[out]) = (leaving.leaves_as, leaving.target);
        state[entering] = VarState::Basic;
        basis.replace(sf, leaving.row, entering, &alpha);
        reduced.after_pivot_sparse(entering, row.values(), row.nonzeros());
        iterations += 1;
        // 歩幅での更新は丸めの誤差が溜まるので、一定の反復ごとに非基底変数の値から計算し直す
        if iterations.is_multiple_of(REDUCED_COST_REFRESH) {
            recompute_basic(sf, &basis, &mut x);
        }
        // 双対の歩幅が 0 の(退化した)枢軸が続いたら、巡回を防ぐため Bland の規則に切り替える
        degenerate = if step <= DUAL_FEASIBILITY {
            degenerate + 1
        } else {
            0
        };
    };
    // 歩幅での更新で溜まった誤差を捨て、非基底変数の値から基底変数の値を計算し直して返す
    recompute_basic(sf, &basis, &mut x);
    Run::with_basis(
        outcome,
        x,
        iterations,
        &basis,
        state,
        weights.into_weights(),
    )
}

/// 実行不能量 `max(l − x, x − u)` に `weights` で点数を付け、最大の基底変数(`bland` なら添字が最小のもの)。
/// 無ければ `None`(主実行可能)。
fn choose_leaving(
    sf: &StandardForm,
    head: &[usize],
    x: &[f64],
    weights: &DualWeights,
    bland: bool,
) -> Option<Leaving> {
    let mut best: Option<(Leaving, f64, usize)> = None;
    for (row, &b) in head.iter().enumerate() {
        let below = sf.lower[b] - x[b];
        let above = x[b] - sf.upper[b];
        let (amount, target, leaves_as, increase) = if below > PRIMAL_FEASIBILITY {
            (below, sf.lower[b], VarState::AtLower, true)
        } else if above > PRIMAL_FEASIBILITY {
            (above, sf.upper[b], VarState::AtUpper, false)
        } else {
            continue;
        };
        let amount = weights.score(row, amount);
        let better = best
            .as_ref()
            .is_none_or(|(_, a, v)| if bland { b < *v } else { amount > *a });
        if better {
            let leaving = Leaving {
                row,
                target,
                leaves_as,
                increase,
            };
            best = Some((leaving, amount, b));
        }
    }
    best.map(|(l, _, _)| l)
}

/// 双対の比の検定:出る変数を目標へ動かせる非基底変数のうち、`|d_j| / |α_rj|` が最小のもの(双対実行可能性を保つ)。
/// 同点は `|α_rj|` が大きい方、それも同じなら添字が小さい方(`bland` なら添字が小さい方)。`row` は枢軸行で、
/// その非ゼロの位置だけを調べる(順に依らない)。`reduced(j) = d_j`。
/// 返すのは (入る変数, 双対の歩幅)。
fn choose_entering(
    sf: &StandardForm,
    state: &[VarState],
    row: &PivotRow,
    reduced: impl Fn(usize) -> f64,
    leaving: &Leaving,
    bland: bool,
) -> Option<(usize, f64)> {
    // 非基底変数 j を Δ 動かすと、出る変数は −α_rj Δ だけ動く。増やしたいなら s = +1
    let s = if leaving.increase { 1.0 } else { -1.0 };
    let mut best: Option<(usize, f64, f64)> = None;
    let values = row.values();
    for &j in row.nonzeros() {
        let st = state[j];
        if st == VarState::Basic || sf.upper[j] <= sf.lower[j] {
            continue;
        }
        let a = values[j];
        if a.abs() < PIVOT {
            continue;
        }
        let movable = match st {
            VarState::AtLower => s * a < 0.0,
            VarState::AtUpper => s * a > 0.0,
            VarState::Free => true,
            VarState::Basic => false,
        };
        if !movable {
            continue;
        }
        let d = reduced(j);
        let ratio = d.abs() / a.abs();
        let better = best.is_none_or(|(k, r, pivot)| {
            if ratio < r - DUAL_FEASIBILITY {
                true
            } else if ratio <= r + DUAL_FEASIBILITY {
                match a.abs().total_cmp(&pivot) {
                    _ if bland => j < k,
                    std::cmp::Ordering::Equal => j < k,
                    order => order == std::cmp::Ordering::Greater,
                }
            } else {
                false
            }
        });
        if better {
            best = Some((j, ratio, a.abs()));
        }
    }
    best.map(|(j, r, _)| (j, r))
}
