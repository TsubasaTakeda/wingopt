//! wingopt-solver-mip:MIP エンジン(ID `wingopt.mip`)。整数・0-1 変数を含む線形の問題を分枝限定法で解く。
//!
//! LP 緩和は wingopt-solver-lp の `LpData`・`solve_lp` を IR を経由せずに直接呼んで解く(ADR 0011)。
//! 依存してよい先は wingopt-ir・wingopt-solver-api・wingopt-solver-lp だけ。I/O は行わない。
//! 説明と数式は `docs/book/src/techniques/mip/branch-and-bound.md`。関連:`solver.rs`、`branch.rs`。

mod bound;
mod branch;
mod clique_cut;
mod col_swap;
mod config;
mod cover_cut;
mod cuts;
mod dive;
mod exactly_one;
mod fix_propagate;
mod fix_resolve;
mod heuristic;
mod implied;
mod locks;
mod mir_cut;
mod mir_round;
mod node;
mod node_steps;
mod one_opt;
mod orbitope;
mod params;
mod path_cut;
mod probing;
mod propagate;
mod pseudocost;
mod reduced_fix;
mod relax;
mod restart;
mod rins;
mod rng;
mod select;
mod solver;
mod sym_compat;
mod tolerance;
mod var_bound;

pub use params::PARAMS;
pub use solver::MipFactory;
