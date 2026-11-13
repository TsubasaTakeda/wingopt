//! LP を解く入口 [`solve_lp`]:前処理(presolve・scaling。どちらも任意)→ 標準形 → 選んだアルゴリズム → 解の戻し。
//!
//! IR を経由せずに [`LpData`] を直接解くので、MIP の分枝などからも使える(ADR 0011)。最適と申告する前に、元の問題で
//! 違反を測る(ADR 0016)。共通の結末([`LpStatus`])・止める条件([`Limits`])・反復の結果([`Run`])もここに置く。
//! 関連:`params/`、`prepare/`、`solver.rs`。

use std::time::Instant;

use wingopt_ir::Termination;
use wingopt_solver_api::StopToken;

use crate::params::{LpAlgorithm, LpConfig};
use crate::prepare::{Preparation, prepare};
use crate::simplex::{Basis, LpBasis, VarState};
use crate::standard_form::StandardForm;
use crate::tolerance::INEXACT_FEASIBILITY;
use crate::{LpData, ipm, simplex};

/// 解いた結末。
#[derive(Debug, Clone, PartialEq)]
pub enum LpStatus {
    /// 最適解に達した。
    Optimal,
    /// 最適解に達したが、解が上下限か制約を丸め誤差程度破る(違反の量は [`LpSolution::reason`])。
    OptimalInexact,
    /// 実行不能と判定した。
    Infeasible,
    /// 非有界と判定した。
    Unbounded,
    /// 実行不能か非有界のどちらか(presolve が費用の下がり続ける空の列を見つけた)。
    InfeasibleOrUnbounded,
    /// 時間制限・中断で止まった。
    Stopped(Termination),
    /// 反復回数の上限に達した(理由を添える)。
    IterationLimit(String),
    /// 数値的な問題などで続けられない(理由を添える)。
    Failed(String),
}

/// [`solve_lp`] の結果。
#[derive(Debug, Clone)]
pub struct LpSolution {
    /// 結末。
    pub status: LpStatus,
    /// 最適(`OptimalInexact` を含む)なら変数の値(元の LP の添字順)。それ以外は空。
    pub x: Vec<f64>,
    /// 最適なら元の向きの目的値。
    pub objective: Option<f64>,
    /// 反復回数(作業量カウンタ)。
    pub iterations: u64,
    /// 判定の理由(presolve が判定したときなど)。
    pub reason: Option<String>,
    /// 最後の基底(単体法で、presolve を切ったときだけ)。同じ係数の LP を解き直す [`solve_lp_from`] に渡せる。
    pub basis: Option<LpBasis>,
    /// 最適なら、最後の基底での変数の被約費用 `d_j = c_j − yᵀ a_j`(元の LP の添字順、最小化の向きの費用 `cost`)。
    /// 単体法で presolve を切ったときだけ。それ以外は空。MIP の被約費用による固定に使う。
    pub reduced_costs: Vec<f64>,
}

/// 反復を止める条件。
pub(crate) struct Limits<'a> {
    pub(crate) deadline: Option<Instant>,
    pub(crate) stop: &'a StopToken,
}

impl Limits<'_> {
    /// 反復を続けてよいかを確かめる。止めるべきなら、その結末を返す。
    pub(crate) fn check(&self, iterations: u64, cap: u64) -> Option<LpStatus> {
        if self.stop.is_stopped() {
            Some(LpStatus::Stopped(Termination::Interrupted))
        } else if self.deadline.is_some_and(|d| Instant::now() >= d) {
            Some(LpStatus::Stopped(Termination::TimeLimit))
        } else if iterations >= cap {
            Some(LpStatus::IterationLimit(format!(
                "反復回数の上限 {cap} に達しました"
            )))
        } else {
            None
        }
    }
}

/// アルゴリズムの反復の結果。`x` は標準形の全変数(構造変数とスラック)の最後の値。
pub(crate) struct Run {
    pub(crate) outcome: LpStatus,
    pub(crate) x: Vec<f64>,
    pub(crate) iterations: u64,
    /// 最後の基底(単体法だけ)。
    pub(crate) basis: Option<LpBasis>,
    /// 最適なら、最後の基底での構造変数の被約費用(単体法だけ)。
    pub(crate) reduced: Option<Vec<f64>>,
}

impl Run {
    /// 単体法の結果(最後の基底つき)。
    pub(crate) fn with_basis(
        sf: &StandardForm,
        outcome: LpStatus,
        x: Vec<f64>,
        iterations: u64,
        basis: &Basis,
        state: Vec<VarState>,
        edge_weights: Option<Vec<f64>>,
    ) -> Self {
        let reduced =
            (outcome == LpStatus::Optimal).then(|| simplex::structural_reduced_costs(sf, basis));
        Self {
            outcome,
            x,
            iterations,
            reduced,
            basis: Some(LpBasis {
                head: basis.head.clone(),
                state,
                edge_weights,
            }),
        }
    }
}

/// LP を解く。段階が切り替わるたびに `on_phase(名前, 反復回数)` を呼ぶ。
pub fn solve_lp(
    data: &LpData,
    config: &LpConfig,
    stop: &StopToken,
    deadline: Option<Instant>,
    on_phase: impl FnMut(&str, u64),
) -> LpSolution {
    solve_lp_from(data, config, None, stop, deadline, on_phase)
}

/// LP を、基底 `warm`(同じ係数で上下限だけ違う LP を解いたときの [`LpSolution::basis`])から解き直す。
///
/// 基底を使うのは単体法で presolve を切ったときだけ(presolve は縮小のされ方が上下限で変わり、添字が対応しない)。
/// 双対単体法なら、上下限を変えた後でも双対実行可能性が保たれるので、数回の反復で解き直せる(MIP の子ノード)。
pub fn solve_lp_from(
    data: &LpData,
    config: &LpConfig,
    warm: Option<&LpBasis>,
    stop: &StopToken,
    deadline: Option<Instant>,
    mut on_phase: impl FnMut(&str, u64),
) -> LpSolution {
    let finished = |status, reason| LpSolution {
        status,
        x: Vec::new(),
        objective: None,
        iterations: 0,
        reason,
        basis: None,
        reduced_costs: Vec::new(),
    };
    let keeps_basis = !config.presolve.enabled;
    let prepared = match prepare(data, config.presolve, config.scaling, &mut on_phase) {
        Preparation::Ready(prepared) => prepared,
        Preparation::Decided(status, reason) => return finished(status, Some(reason)),
    };
    let sf = StandardForm::from_data(&prepared.data);
    let limits = Limits { deadline, stop };
    let run = match config.algorithm {
        LpAlgorithm::Simplex(options) => {
            let warm = warm.filter(|_| keeps_basis);
            simplex::solve(&sf, options, warm, &limits, &mut on_phase)
        }
        LpAlgorithm::Ipm(options) => ipm::solve(&sf, options, &limits, &mut on_phase),
    };
    let basis = run.basis.filter(|_| keeps_basis);
    if run.outcome != LpStatus::Optimal {
        return LpSolution {
            iterations: run.iterations,
            basis,
            ..finished(run.outcome, None)
        };
    }
    let x = prepared.restore(&run.x[..sf.structurals]);
    let reduced_costs = run
        .reduced
        .and_then(|d| prepared.restore_reduced(&d))
        .unwrap_or_default();
    // 最適と申告する前に、元の問題で上下限と制約を確かめる(どのアルゴリズムでも、検証を通らない解を黙って
    // 最適と言わない)。丸め誤差程度の違反なら OptimalInexact、それを超えればエラー(ADR 0016・0017)
    let violation = data.infeasibility(&x);
    let (status, reason) = if violation.is_negligible() {
        (LpStatus::Optimal, None)
    } else if violation.is_rounding_level() {
        let reason = format!("{}(丸め誤差程度)", violation.describe());
        (LpStatus::OptimalInexact, Some(reason))
    } else {
        let reason = format!(
            "{}。最適とは申告しません(許容は相対 {INEXACT_FEASIBILITY:.0e})",
            violation.describe()
        );
        return LpSolution {
            iterations: run.iterations,
            basis,
            ..finished(LpStatus::Failed(reason), None)
        };
    };
    LpSolution {
        status,
        objective: Some(data.objective_value(&x)),
        x,
        iterations: run.iterations,
        reason,
        basis,
        reduced_costs,
    }
}
