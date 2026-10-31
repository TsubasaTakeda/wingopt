//! LP エンジンの許容誤差と反復の上限。数値のリテラルはここにだけ置く(`crates/solver/CLAUDE.md`)。
//!
//! 値はすべて絶対誤差。検証器の既定(1e-6)より十分小さくし、最適解が検証を通るようにする。
//! 関連:`simplex.rs`、`ratio.rs`、`pricing.rs`。

/// 基底変数が上下限をこれ以上外れたら実行不能とみなす量。
pub(crate) const PRIMAL_FEASIBILITY: f64 = 1e-9;
/// 被約費用がこれより小さければ改善しないとみなす量。
pub(crate) const DUAL_FEASIBILITY: f64 = 1e-9;
/// 枢軸の成分がこれより小さければ枢軸に選ばない。
pub(crate) const PIVOT: f64 = 1e-9;

/// 反復回数の安全上限(数値的な問題で止まらない場合の歯止め)。
pub(crate) fn iteration_cap(rows: usize, vars: usize) -> u64 {
    100 * (rows + vars) as u64 + 10_000
}
