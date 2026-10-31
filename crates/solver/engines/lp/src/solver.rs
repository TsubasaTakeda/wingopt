//! LP ソルバーのスタブ([`LpSolver`])。`solve` は常に `Status::Error` と「未実装」を返す。
//!
//! 関連:`factory.rs`。単体法を実装するときはこのファイルを置き換える。

use wingopt_solver_api::{Capabilities, Observer, SolveOptions, SolveOutcome, Solver, StopToken};

/// LP ソルバー(スタブ)。
#[derive(Debug, Clone)]
pub(crate) struct LpSolver {
    /// 実装時に使う設定。スタブでは保持するだけ。
    _options: SolveOptions,
}

impl LpSolver {
    pub(crate) fn new(options: SolveOptions) -> Self {
        Self { _options: options }
    }
}

impl Solver for LpSolver {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            continuous: true,
            linear_constraints: true,
            ..Capabilities::default()
        }
    }

    fn solve(
        &mut self,
        _model: &wingopt_ir::Model,
        _observer: &mut dyn Observer,
        _stop: &StopToken,
    ) -> SolveOutcome {
        SolveOutcome::error("wingopt.lp は未実装です(スタブ)")
    }
}
