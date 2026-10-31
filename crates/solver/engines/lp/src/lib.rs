//! wingopt-solver-lp:LP エンジン。単体法(上下限付き変数の改訂単体法)と内点法(アフィンスケーリング法・
//! 主双対パス追跡法)を、パラメータ `lp.algorithm`・`lp.ipm.method` で切り替えて解く。
//!
//! ID `wingopt.lp` の [`LpFactory`] と、パラメータの宣言 [`PARAMS`] を公開する。連続変数・線形制約・
//! 辞書式目的 1 レベルに対応する。依存ルール:`wingopt-ir` と `wingopt-solver-api` だけに依存する。
//!
//! ```
//! use wingopt_solver_api::SolverFactory;
//! assert_eq!(wingopt_solver_lp::LpFactory.id(), "wingopt.lp");
//! ```

mod factory;
mod params;

mod ipm;
mod run;
mod simplex;
mod solver;
mod standard_form;
mod tolerance;

pub use factory::LpFactory;
pub use params::PARAMS;
