//! wingopt-solver-lp:LP エンジン。上下限付き変数の改訂単体法(主単体法・2 段階)で解く。
//!
//! ID `wingopt.lp` の [`LpFactory`] と、パラメータの宣言 [`PARAMS`] を公開する。連続変数・線形制約・
//! 辞書式目的 1 レベルに対応する。依存ルール:`wingopt-ir` と `wingopt-solver-api` だけに依存する。
//!
//! ```
//! use wingopt_solver_api::SolverFactory;
//! assert_eq!(wingopt_solver_lp::LpFactory.id(), "wingopt.lp");
//! ```

mod basis;
mod factory;
mod params;
mod pricing;
mod ratio;
mod simplex;
mod solver;
mod standard_form;
mod tolerance;

pub use factory::LpFactory;
pub use params::PARAMS;
