//! wingopt-solver-lp:LP エンジン。単体法(上下限付き変数の改訂単体法)と内点法(アフィンスケーリング法・
//! 主双対パス追跡法・Mehrotra 法)を、パラメータ `lp.algorithm` で切り替えて解く。高速化の工夫(pricing・被約費用の
//! 更新・初期点・scaling・presolve の規則)も 1 つずつパラメータで選べる(`params/`)。
//!
//! ID `wingopt.lp` の [`LpFactory`] と、パラメータの宣言 [`PARAMS`] を公開する。上位のエンジン(MIP など)向けに、
//! IR を経由せず [`LpData`] を直接解く [`solve_lp`] も公開する。依存ルール:`wingopt-ir` と `wingopt-solver-api` だけ。
//!
//! ```
//! use wingopt_solver_api::SolverFactory;
//! assert_eq!(wingopt_solver_lp::LpFactory.id(), "wingopt.lp");
//! ```

mod ipm;
mod params;
mod prepare;
mod problem;
mod run;
mod simplex;
mod solver;
mod sparse;
mod standard_form;
mod tolerance;

pub use ipm::{LinearSolver, Method as IpmMethod, StartingPoint, UpperBounds};
pub use params::{
    IpmOptions, LpAlgorithm, LpConfig, PARAMS, PresolveOptions, PresolveRules, SimplexOptions,
};
pub use prepare::Scaling;
pub use problem::{Infeasibility, LpData};
pub use run::{LpSolution, LpStatus, solve_lp, solve_lp_from};
pub use simplex::{
    DualPricing, DualRatio, Factorization, LpBasis, Pricing, ReducedCosts, SimplexMethod,
};
pub use solver::LpFactory;
