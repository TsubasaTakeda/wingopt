//! 疎な行列の部品:LU 分解とその解法(`lu.rs`。枢軸は `lu_triangular.rs`・`lu_markowitz.rs` で選ぶ。単体法の基底の
//! 分解 `../simplex/basis/factored.rs` が使う)と、正規方程式の Cholesky 分解(疎な `cholesky.rs`、並べ替えは
//! `ordering.rs`・`neighbor_set.rs`、密な `dense_cholesky.rs`、塊の更新の束 `outer_batch.rs`。内点法の `../ipm/normal.rs` が使う)。
//!
//! LP クレートの中だけで使う(2 つ目の使い手が出たら、クレートに分けるかを決める。ADR 0018)。

mod cholesky;
pub(crate) mod dense_cholesky;
mod lu;
mod lu_dense;
mod lu_markowitz;
mod lu_solve;
mod lu_triangular;
mod neighbor_set;
mod ordering;
mod outer_batch;
mod vector;

pub(crate) use cholesky::SparseCholesky;
pub(crate) use lu::LuFactors;
pub(crate) use vector::SparseVector;
