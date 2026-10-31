//! LP エンジンのファクトリ([`LpFactory`]、ID `wingopt.lp`)。
//!
//! 関連:`params.rs`(パラメータの宣言)、`solver.rs`(スタブのソルバー)。

use wingopt_solver_api::{ConfigError, ParamSpec, SolveOptions, Solver, SolverFactory};

use crate::PARAMS;
use crate::solver::LpSolver;

/// LP エンジンのファクトリ。
#[derive(Debug, Clone, Copy, Default)]
pub struct LpFactory;

impl SolverFactory for LpFactory {
    fn id(&self) -> &'static str {
        "wingopt.lp"
    }

    fn params(&self) -> &'static [ParamSpec] {
        &PARAMS
    }

    fn create(&self, options: SolveOptions) -> Result<Box<dyn Solver>, ConfigError> {
        options.validate()?;
        Ok(Box::new(LpSolver::new(options)))
    }
}
