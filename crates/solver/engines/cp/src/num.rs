//! 整数の値と `f64` の変換。取りうる値は ±10⁹(`UNBOUNDED_LIMIT`)に収めてあるので、どちらの向きも誤差なく変換できる。
//!
//! 関連:`tolerance.rs`、`prop/linear.rs`(実数の係数の計算)。

/// 取りうる値を `f64` にする(±10⁹ の整数は `f64` で正確に表せる)。
#[expect(
    clippy::cast_precision_loss,
    reason = "取りうる値は UNBOUNDED_LIMIT(±10⁹)に収めてあり、2⁵³ より十分小さい"
)]
pub(crate) fn to_f64(x: i64) -> f64 {
    x as f64
}

/// 整数に丸めた `f64` を `i64` にする(範囲外は飽和させる。上下限は ±10⁹ に切ってある)。
#[expect(
    clippy::cast_possible_truncation,
    reason = "丸め済みの整数の値で、`as` は範囲外を飽和させる(上下限は UNBOUNDED_LIMIT で切ってある)"
)]
pub(crate) fn to_i64(x: f64) -> i64 {
    x as i64
}
