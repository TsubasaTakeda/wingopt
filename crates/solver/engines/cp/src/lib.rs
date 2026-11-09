//! wingopt-solver-cp:CP エンジン(`wingopt.cp`)。取りうる値の集合を伝播し、深さ優先で探索する。
//!
//! 整数変数・0-1 変数・線形制約と、IR スキーマ版 3 の大域制約・論理制約・スケジューリングを解く(ADR 0025)。
//! 依存ルール:`wingopt-ir` と `wingopt-solver-api` だけに依存し、他のエンジンには依存しない。I/O は行わない。

mod compile;
mod cover;
mod domain;
mod engine;
mod lns;
mod num;
mod params;
mod prop;
mod restart;
mod rng;
mod search;
mod solver;
mod tolerance;

pub use params::PARAMS;
pub use solver::CpFactory;
