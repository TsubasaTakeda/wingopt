//! wingopt-solver-lp:LP エンジン。現在はアルゴリズムを持たず「未実装」を返すスタブ。
//!
//! ID `wingopt.lp` の [`LpFactory`] と、パラメータの宣言 [`PARAMS`] を公開する。
//! 依存ルール:`wingopt-ir` と `wingopt-solver-api` だけに依存する。
//!
//! ```
//! use wingopt_solver_api::SolverFactory;
//! assert_eq!(wingopt_solver_lp::LpFactory.id(), "wingopt.lp");
//! ```

mod factory;
mod params;
mod solver;

pub use factory::LpFactory;
pub use params::PARAMS;
