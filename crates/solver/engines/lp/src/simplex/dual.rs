//! 双対単体法(上下限付き変数)の反復。双対実行可能な基底(全ての非基底変数の被約費用が正しい符号)から始め、
//! 双対実行可能性を保ったまま、主実行不能な基底変数を 1 つずつ上下限へ追い出す。主実行可能になれば最適。
//!
//! 1 反復は「出る変数(`dual_pricing.rs` の規則)→ 枢軸行(行方向の写しから)→ 双対の比の検定(`dual_ratio.rs`)で
//! 入る変数と上下限を移す変数 → 基底の入れ替え」。ρ・α は疎なベクトルで持ち、基底変数の値と行ごとの実行不能量は
//! 変わった位置だけを更新する。出る変数は、点数の大きい順に並べた実行不能な行の集まり(`infeasible_rows.rs`)から
//! 取り出す(1 反復の手間が行の数 m に比例しない)。被約費用は `reduced.rs`。第 1 段階は要らない。
//! 退化した枢軸が続いたら、`lp.simplex.dual_perturbation` なら費用を摂動し(`perturbation.rs`)、そうでなければ
//! Bland の規則に切り替える。
//! 説明と数式は `docs/book/src/techniques/lp/dual-simplex.md`。関連:`mod.rs`、`primal.rs`。

use super::dual_pricing::DualWeights;
use super::dual_ratio::{self, Push};
use super::infeasible_rows::InfeasibleRows;
use super::perturbation;
use super::pivot_row::PivotRow;
use super::reduced::Reduced;
use super::{Basis, Start, VarState, recompute_basic};
use crate::SimplexOptions;
use crate::run::{Limits, LpStatus, Run};
use crate::sparse::SparseVector;
use crate::standard_form::StandardForm;
use crate::tolerance::{
    DEGENERATE_BEFORE_BLAND, DUAL_FEASIBILITY, PIVOT, PRIMAL_FEASIBILITY, REDUCED_COST_REFRESH,
    iteration_cap,
};

/// 出る変数:位置 `row`、追い出す先の値 `target`、出たあとの状態、目標へ動かす向きと量(`push`)。
struct Leaving {
    row: usize,
    target: f64,
    leaves_as: VarState,
    push: Push,
}

/// 双対単体法で解く。`start` は費用 `cost`(元の費用か、`perturbation::shift` で補正した費用)で双対実行可能で
/// あること(`mod.rs` の `dual_feasible` で確かめる)。出る変数の選び方・
/// 比の検定・被約費用の求め方は `options` に従う。費用を摂動したら 2 つ目の値が true(最後の基底は摂動した費用での
/// 最適で、元の費用では双対実行可能とは限らない)。
pub(super) fn solve(
    sf: &StandardForm,
    start: Start,
    mut cost: Vec<f64>,
    options: SimplexOptions,
    limits: &Limits<'_>,
    mut on_phase: impl FnMut(&str, u64),
) -> (Run, bool) {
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
    let mut reduced = Reduced::new(options.reduced_costs.resolve(false), n_all, false);
    let mut row = PivotRow::new(n_all);
    let (mut rho, mut alpha, mut moved) = (
        SparseVector::new(sf.rows),
        SparseVector::new(sf.rows),
        SparseVector::new(sf.rows),
    );
    let mut infeasible = InfeasibleRows::new(sf.rows);
    refresh(sf, &basis.head, &x, &weights, &mut infeasible, 0..sf.rows);
    let mut perturbed = false;
    let outcome = loop {
        if let Some(stop) = limits.check(iterations, cap) {
            break stop;
        }
        // 退化が続いたら、1 度だけ費用を摂動して同点を崩す(被約費用は計算し直す)。それでも続けば Bland の規則
        if options.dual_perturbation && !perturbed && degenerate > DEGENERATE_BEFORE_BLAND {
            perturbation::perturb(sf, &state, &mut cost);
            reduced = Reduced::new(options.reduced_costs.resolve(false), n_all, false);
            on_phase("simplex.dual.perturbed", iterations);
            (perturbed, degenerate) = (true, 0);
        }
        let bland = degenerate > DEGENERATE_BEFORE_BLAND;
        let Some(leaving) = choose_leaving(sf, &basis.head, &x, &infeasible, bland) else {
            break LpStatus::Optimal;
        };
        // 被約費用(`lp.simplex.reduced_costs`:計算し直すか、前の値を更新するか)と枢軸行 α_r· = (B⁻¹)_r A
        reduced.prepare(sf, &basis, &cost, false);
        basis.inverse_row_into(leaving.row, &mut rho);
        row.fill(sf, &rho);
        let d = |j| reduced.get(sf, &cost, j);
        let choice = dual_ratio::choose(
            options.dual_ratio,
            sf,
            &state,
            &row,
            d,
            &leaving.push,
            bland,
        );
        let Some(choice) = choice else {
            // 枢軸行に動かせる変数が無い:この行はどうやっても満たせない(双対が非有界)
            break LpStatus::Infeasible;
        };
        let (entering, step) = (choice.var, choice.step);
        basis.ftran_into(sf, entering, &mut alpha);
        let pivot = alpha.values()[leaving.row];
        if pivot.abs() < PIVOT {
            break LpStatus::Failed("双対単体法の枢軸が小さすぎます(数値的な問題)".to_owned());
        }
        weights.update(&basis, &rho, leaving.row, &alpha);
        flip_bounds(sf, &basis, &choice.flips, &mut state, &mut x, &mut moved);
        // 主の歩幅:入る変数を Δ 動かすと基底変数は −α Δ 動くので、出る変数がちょうど目標に着く Δ を選ぶ
        let out = basis.head[leaving.row];
        let delta = (x[out] - leaving.target) / pivot;
        x[entering] += delta;
        for (i, a) in alpha.nonzeros() {
            x[basis.head[i]] -= a * delta;
        }
        (state[out], x[out]) = (leaving.leaves_as, leaving.target);
        state[entering] = VarState::Basic;
        basis.replace_sparse(sf, leaving.row, entering, &alpha);
        // 値か重みが変わったのは、上下限を移して動いた行と α の非ゼロの行(出た行を含む)だけ
        let changed = moved.index().iter().chain(alpha.index()).copied();
        refresh(sf, &basis.head, &x, &weights, &mut infeasible, changed);
        reduced.after_pivot_sparse(entering, row.values(), row.nonzeros());
        iterations += 1;
        // 歩幅での更新は丸めの誤差が溜まるので、一定の反復ごとに非基底変数の値から計算し直す
        if iterations.is_multiple_of(REDUCED_COST_REFRESH) {
            recompute_basic(sf, &basis, &mut x);
            refresh(sf, &basis.head, &x, &weights, &mut infeasible, 0..sf.rows);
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
    let run = Run::with_basis(
        sf,
        outcome,
        x,
        iterations,
        &basis,
        state,
        weights.into_weights(),
    );
    (run, perturbed)
}

/// 基底変数 `b` の実行不能量 `max(l − x, x − u)`(`PRIMAL_FEASIBILITY` 以下なら 0)。
fn infeasibility(sf: &StandardForm, b: usize, x: &[f64]) -> f64 {
    let amount = (sf.lower[b] - x[b]).max(x[b] - sf.upper[b]);
    if amount > PRIMAL_FEASIBILITY {
        amount
    } else {
        0.0
    }
}

/// 位置 `rows` の実行不能量と、`weights` で付けた点数を入れ直す。
fn refresh(
    sf: &StandardForm,
    head: &[usize],
    x: &[f64],
    weights: &DualWeights,
    infeasible: &mut InfeasibleRows,
    rows: impl Iterator<Item = usize>,
) {
    for r in rows {
        let amount = infeasibility(sf, head[r], x);
        infeasible.set(r, amount, weights.score(r, amount));
    }
}

/// 点数が最大の実行不能な基底変数(`bland` なら添字が最小のもの)。無ければ `None`(主実行可能)。
fn choose_leaving(
    sf: &StandardForm,
    head: &[usize],
    x: &[f64],
    infeasible: &InfeasibleRows,
    bland: bool,
) -> Option<Leaving> {
    let row = if bland {
        infeasible.rows().iter().copied().min_by_key(|&r| head[r])?
    } else {
        infeasible.best()?
    };
    debug_assert!(infeasible.amount(row) > 0.0);
    let b = head[row];
    let below = sf.lower[b] - x[b];
    let (amount, target, leaves_as, increase) = if below > 0.0 {
        (below, sf.lower[b], VarState::AtLower, true)
    } else {
        (x[b] - sf.upper[b], sf.upper[b], VarState::AtUpper, false)
    };
    Some(Leaving {
        row,
        target,
        leaves_as,
        push: Push { increase, amount },
    })
}

/// 比の検定で越えた折れ点の変数 `flips` を反対の上下限へ移し、基底変数の値を合わせる
/// (`Δx_B = −B⁻¹ Σ a_j Δx_j`。FTRAN 1 回)。動いた基底変数の位置は `moved` の一覧に残る。被約費用は入れ替えの
/// 更新で符号が変わり、移った先の上下限と合う。
fn flip_bounds(
    sf: &StandardForm,
    basis: &Basis,
    flips: &[usize],
    state: &mut [VarState],
    x: &mut [f64],
    moved: &mut SparseVector,
) {
    moved.clear();
    if flips.is_empty() {
        return;
    }
    for &j in flips {
        let (to, now) = if state[j] == VarState::AtLower {
            (sf.upper[j], VarState::AtUpper)
        } else {
            (sf.lower[j], VarState::AtLower)
        };
        let dx = to - x[j];
        sf.for_each_in_column(j, |i, a| moved.add(i, a * dx));
        (x[j], state[j]) = (to, now);
    }
    basis.solve_into(moved);
    for (i, d) in moved.nonzeros() {
        x[basis.head[i]] -= d;
    }
}
