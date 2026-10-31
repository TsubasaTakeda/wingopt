//! 単体法と内点法に共通の、反復の結末([`Outcome`])・止める条件([`Limits`])・結果([`Run`])。
//!
//! どちらのアルゴリズムも標準形の全変数の値と反復回数を返し、`solver.rs` が `SolveOutcome` にする。
//! 関連:`simplex/mod.rs`、`ipm/mod.rs`、`solver.rs`。

use std::time::Instant;

use wingopt_ir::Termination;
use wingopt_solver_api::StopToken;

/// 反復の結末。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Outcome {
    /// 最適解に達した。
    Optimal,
    /// 実行不能と判定した。
    Infeasible,
    /// 非有界と判定した。
    Unbounded,
    /// 時間制限・中断で止まった。
    Stopped(Termination),
    /// 反復回数の上限に達した(理由を添える)。
    IterationLimit(String),
    /// 数値的な問題などで続けられない。
    Failed(String),
}

/// 反復を止める条件。
pub(crate) struct Limits<'a> {
    pub(crate) deadline: Option<Instant>,
    pub(crate) stop: &'a StopToken,
}

impl Limits<'_> {
    /// 反復を続けてよいかを確かめる。止めるべきなら、その結末を返す。
    pub(crate) fn check(&self, iterations: u64, cap: u64) -> Option<Outcome> {
        if self.stop.is_stopped() {
            Some(Outcome::Stopped(Termination::Interrupted))
        } else if self.deadline.is_some_and(|d| Instant::now() >= d) {
            Some(Outcome::Stopped(Termination::TimeLimit))
        } else if iterations >= cap {
            Some(Outcome::IterationLimit(format!(
                "反復回数の上限 {cap} に達しました"
            )))
        } else {
            None
        }
    }
}

/// 反復の結果。`x` は標準形の全変数(構造変数とスラック)の最後の値。
pub(crate) struct Run {
    pub(crate) outcome: Outcome,
    pub(crate) x: Vec<f64>,
    pub(crate) iterations: u64,
}
