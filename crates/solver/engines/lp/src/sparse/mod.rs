//! 疎な行列の部品:LU 分解とその解法(`lu.rs`)。単体法の基底の分解(`../simplex/basis/factored.rs`)が使う。
//!
//! LP クレートの中だけで使う(2 つ目の使い手が出たら、クレートに分けるかを決める。ADR 0018)。

mod lu;

pub(crate) use lu::LuFactors;
