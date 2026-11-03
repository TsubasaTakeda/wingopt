//! wingopt-solver-ls:局所探索エンジン(`wingopt.ls`)。制約の違反量の重み付きの和を、変数を 1 つずつ動かして減らす。
//!
//! 整数変数・0-1 変数・線形制約と、IR スキーマ版 3 の大域制約・論理制約・スケジューリングを扱う(ADR 0026)。
//! 依存ルール:`wingopt-ir` と `wingopt-solver-api` だけに依存し、他のエンジンには依存しない。I/O は行わない。

mod compile;
mod counts;
mod defined;
mod incremental;
mod num;
mod params;
mod rng;
mod search;
mod solver;
mod state;
mod tolerance;
mod violation;

pub use params::PARAMS;
pub use solver::LsFactory;
