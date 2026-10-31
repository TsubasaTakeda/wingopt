//! LP を解く入口 [`solve_lp`]:presolve(任意)→ 標準形 → 選んだアルゴリズム → postsolve。
//!
//! IR を経由せずに [`LpData`] を直接解くので、MIP の分枝などからも使える(ADR 0011)。各アルゴリズムに共通の
//! 結末([`LpStatus`])・止める条件([`Limits`])・反復の結果([`Run`])もここに置く。関連:`params.rs`、`solver.rs`。

use std::borrow::Cow;
use std::time::Instant;

use wingopt_ir::Termination;
use wingopt_solver_api::StopToken;

use crate::params::{LpAlgorithm, LpConfig};
use crate::presolve::{Presolved, presolve};
use crate::standard_form::StandardForm;
use crate::{LpData, ipm, simplex};

/// 解いた結末。
#[derive(Debug, Clone, PartialEq)]
pub enum LpStatus {
    /// 最適解に達した。
    Optimal,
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
    /// 最適なら変数の値(元の LP の添字順)。それ以外は空。
    pub x: Vec<f64>,
    /// 最適なら元の向きの目的値。
    pub objective: Option<f64>,
    /// 反復回数(作業量カウンタ)。
    pub iterations: u64,
    /// 判定の理由(presolve が判定したときなど)。
    pub reason: Option<String>,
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
}

/// LP を解く。段階が切り替わるたびに `on_phase(名前, 反復回数)` を呼ぶ。
pub fn solve_lp(
    data: &LpData,
    config: &LpConfig,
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
    };
    let (target, postsolve) = if config.presolve {
        on_phase("presolve", 0);
        match presolve(data) {
            Presolved::Reduced(reduced, post) => (Cow::Owned(*reduced), Some(post)),
            Presolved::Infeasible(r) => return finished(LpStatus::Infeasible, Some(r)),
            Presolved::InfeasibleOrUnbounded(r) => {
                return finished(LpStatus::InfeasibleOrUnbounded, Some(r));
            }
        }
    } else {
        (Cow::Borrowed(data), None)
    };
    let sf = StandardForm::from_data(&target);
    let limits = Limits { deadline, stop };
    let run = match config.algorithm {
        LpAlgorithm::Simplex(pricing) => simplex::solve(&sf, pricing, &limits, &mut on_phase),
        LpAlgorithm::Ipm(method) => ipm::solve(&sf, method, &limits, &mut on_phase),
    };
    if run.outcome != LpStatus::Optimal {
        return LpSolution {
            iterations: run.iterations,
            ..finished(run.outcome, None)
        };
    }
    let reduced = &run.x[..sf.structurals];
    let x = postsolve.map_or_else(|| reduced.to_vec(), |p| p.restore(reduced));
    LpSolution {
        status: LpStatus::Optimal,
        objective: Some(data.objective_value(&x)),
        x,
        iterations: run.iterations,
        reason: None,
    }
}
