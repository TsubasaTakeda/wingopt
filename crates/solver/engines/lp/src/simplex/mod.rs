//! 上下限付き変数の改訂単体法:主単体法(`primal.rs`)と双対単体法(`dual.rs`)、共通の部品と開始の基底。
//!
//! 開始の基底は、渡された基底([`LpBasis`]。MIP の子ノードの再最適化など)か、スラックだけの基底。双対単体法は
//! 開始の基底が双対実行可能なときだけ使い、そうでなければ主単体法に切り替える。
//! 関連:`basis/`(基底の持ち方)、`pricing.rs`・`dual_pricing.rs`、`ratio.rs`・`dual_ratio.rs`、`reduced.rs`、
//! `../standard_form.rs`。

mod basis;
mod dual;
mod dual_pricing;
mod dual_ratio;
mod infeasible_rows;
mod perturbation;
mod pivot_row;
mod pricing;
mod primal;
mod ratio;
mod reduced;

pub use basis::Factorization;
pub use dual_pricing::DualPricing;
pub use dual_ratio::DualRatio;
pub use pricing::Pricing;
pub use reduced::ReducedCosts;
pub(crate) use reduced::structural_reduced_costs;

use crate::SimplexOptions;
use crate::run::{Limits, LpStatus, Run};
use crate::standard_form::StandardForm;
use crate::tolerance::DUAL_FEASIBILITY;
pub(crate) use basis::Basis;

/// 単体法の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimplexMethod {
    /// 主単体法(第 1 段階 → 第 2 段階)。
    Primal,
    /// 双対単体法(開始の基底が双対実行可能なとき。そうでなければ主単体法)。
    Dual,
}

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

/// 単体法の基底(標準形の全変数の状態と、位置ごとの基底変数)。別の上下限で解き直すときの開始点に使う。
///
/// 中身は標準形の添字に結びつくので、同じ係数の LP(上下限だけ違う)にしか使えない。presolve を使う設定では
/// 縮小のされ方が変わるため、`solve_lp` は presolve を切ったときだけ基底を返し、受け取る。双対単体法の最急辺の重み
/// も一緒に持つ(B は上下限によらないので、解き直しでも正しい。開始のたびに計算し直す手間を省く)。
#[derive(Debug, Clone, PartialEq)]
pub struct LpBasis {
    pub(crate) head: Vec<usize>,
    pub(crate) state: Vec<VarState>,
    pub(crate) edge_weights: Option<Vec<f64>>,
}

impl LpBasis {
    /// 行を末尾に `added` 本足した LP の基底:足した行のスラックを基底に入れる(MIP の切除平面)。スラックは
    /// 構造変数のあとに行の順に並ぶので、元の変数の添字は変わらない。足した行の双対変数は 0 なので、被約費用は
    /// 変わらず双対実行可能のまま。足した行が今の解で破られていれば、双対単体法がそこから解き直す。最急辺の重みは
    /// 足した行を 1 から始める。
    #[must_use]
    pub fn with_added_rows(&self, added: usize) -> Self {
        let n_all = self.state.len();
        let mut basis = self.clone();
        basis.head.extend(n_all..n_all + added);
        basis
            .state
            .extend(std::iter::repeat_n(VarState::Basic, added));
        if let Some(weights) = basis.edge_weights.as_mut() {
            weights.extend(std::iter::repeat_n(1.0, added));
        }
        basis
    }
}

/// 反復を始める状態:変数の状態・値と基底(渡された基底から始めるなら、その最急辺の重みも)。
pub(crate) struct Start {
    pub(crate) state: Vec<VarState>,
    pub(crate) x: Vec<f64>,
    pub(crate) basis: Basis,
    pub(crate) edge_weights: Option<Vec<f64>>,
}

/// 標準形を設定 `options` で解く。`warm` があればその基底から始める。段階が切り替わるたびに `on_phase` を呼ぶ。
pub(crate) fn solve(
    sf: &StandardForm,
    options: SimplexOptions,
    warm: Option<&LpBasis>,
    limits: &Limits<'_>,
    mut on_phase: impl FnMut(&str, u64),
) -> Run {
    // 費用が全て 0 なら、どの基底も双対実行可能で双対の目的は動かない(双対単体法は進み具合を測れない)
    let zero_cost = options.primal_if_zero_cost && sf.cost.iter().all(|&c| c == 0.0);
    let dual = options.method == SimplexMethod::Dual && !zero_cost;
    if zero_cost && options.method == SimplexMethod::Dual {
        on_phase("simplex.dual.zero_cost", 0);
    }
    let start = warm
        .and_then(|w| Start::from_basis(sf, w, options.factorization))
        .unwrap_or_else(|| Start::slack(sf, dual, options.factorization));
    // 渡された基底(MIP の子ノード・切除平面を足した LP)が、尺度の調整のやり直しなどで双対実行可能性をわずかに
    // 破るなら、費用を補正して双対単体法で解き、元の費用で仕上げる(`lp.simplex.dual_perturbation`。主単体法で
    // 解き直すと何倍も遅い)
    let mut cost = sf.cost.clone();
    let feasible = dual && dual_feasible(sf, &start);
    let shifted = dual
        && !feasible
        && warm.is_some()
        && options.dual_perturbation
        && perturbation::shift(sf, &start, &mut cost);
    if shifted {
        on_phase("simplex.dual.cost_shifted", 0);
    }
    if feasible || shifted {
        let (run, perturbed) = dual::solve(sf, start, cost, options, limits, &mut on_phase);
        return if perturbed || shifted {
            finish_unperturbed(sf, run, options, limits, on_phase)
        } else {
            run
        };
    }
    if dual {
        // 双対実行可能に始められない(費用の符号に合う側の上下限が無いなど)ので、主単体法で解く
        on_phase("simplex.dual.not_dual_feasible", 0);
    }
    primal::solve(sf, start, options, limits, on_phase)
}

/// 費用を摂動・補正した双対単体法の結果を、元の費用で仕上げる。最適で終わった基底は主実行可能なので、元の費用で双対実行
/// 可能でなければ、その基底から主単体法(第 2 段階だけ)で解き直す。最適以外の結末は費用によらないので、そのまま返す。
fn finish_unperturbed(
    sf: &StandardForm,
    run: Run,
    options: SimplexOptions,
    limits: &Limits<'_>,
    mut on_phase: impl FnMut(&str, u64),
) -> Run {
    let start = match (&run.outcome, &run.basis) {
        (LpStatus::Optimal, Some(basis)) => Start::from_basis(sf, basis, options.factorization),
        _ => None,
    };
    let Some(start) = start.filter(|s| !dual_feasible(sf, s)) else {
        return run;
    };
    on_phase("simplex.dual.cleanup", run.iterations);
    let mut cleaned = primal::solve(sf, start, options, limits, |_, _| {});
    cleaned.iterations += run.iterations;
    cleaned
}

impl Start {
    /// スラックだけの基底。構造変数は非基底で、`dual` なら費用の符号に合う側の上下限(双対実行可能になる側)に、
    /// そうでなければ下限(無ければ上限、どちらも無ければ 0)に置く。
    fn slack(sf: &StandardForm, dual: bool, kind: Factorization) -> Self {
        let n_all = sf.vars();
        let mut state = vec![VarState::Basic; n_all];
        let mut x = vec![0.0; n_all];
        for j in 0..sf.structurals {
            let (lb, ub, c) = (sf.lower[j], sf.upper[j], sf.cost[j]);
            (state[j], x[j]) = if dual && c < 0.0 && ub.is_finite() {
                (VarState::AtUpper, ub)
            } else {
                initial_nonbasic(lb, ub)
            };
        }
        let basis = Basis::slack(sf, kind);
        recompute_basic(sf, &basis, &mut x);
        Self {
            state,
            x,
            basis,
            edge_weights: None,
        }
    }

    /// 渡された基底から始める。大きさが合わない・B が特異なら `None`(スラックの基底で始める)。
    fn from_basis(sf: &StandardForm, warm: &LpBasis, kind: Factorization) -> Option<Self> {
        if warm.state.len() != sf.vars() || warm.head.len() != sf.rows {
            return None;
        }
        let basis = Basis::from_head(sf, warm.head.clone(), kind)?;
        let mut state = warm.state.clone();
        let mut x = vec![0.0; sf.vars()];
        for (j, s) in state.iter_mut().enumerate() {
            let (lb, ub) = (sf.lower[j], sf.upper[j]);
            // 上下限が変わっていれば、新しい上下限に置き直す(置けなければ初期の置き方に戻す)
            (*s, x[j]) = match *s {
                VarState::Basic => (VarState::Basic, 0.0),
                VarState::AtLower if lb.is_finite() => (VarState::AtLower, lb),
                VarState::AtUpper if ub.is_finite() => (VarState::AtUpper, ub),
                VarState::Free if lb.is_infinite() && ub.is_infinite() => (VarState::Free, 0.0),
                _ => initial_nonbasic(lb, ub),
            };
        }
        recompute_basic(sf, &basis, &mut x);
        Some(Self {
            state,
            x,
            basis,
            edge_weights: warm.edge_weights.clone(),
        })
    }
}

/// 基底が双対実行可能か:下限にある非基底変数は `d_j ≥ 0`、上限にあるものは `d_j ≤ 0`、自由なものは `d_j = 0`。
fn dual_feasible(sf: &StandardForm, start: &Start) -> bool {
    let c_basic: Vec<f64> = start.basis.head.iter().map(|&b| sf.cost[b]).collect();
    let duals = start.basis.btran(&c_basic);
    start.state.iter().enumerate().all(|(j, &s)| {
        let d = sf.cost[j] - sf.dot_column(j, &duals);
        let fixed = sf.upper[j] <= sf.lower[j];
        match s {
            VarState::Basic => true,
            _ if fixed => true,
            VarState::AtLower => d >= -DUAL_FEASIBILITY,
            VarState::AtUpper => d <= DUAL_FEASIBILITY,
            VarState::Free => d.abs() <= DUAL_FEASIBILITY,
        }
    })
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
