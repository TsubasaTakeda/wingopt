//! 丸めのヒューリスティック:ノードの LP 緩和の解の整数変数を最も近い整数に丸め(連続変数はそのまま)、
//! 元の問題の全ての上下限と制約を満たせば、その点を暫定解の候補にする。
//!
//! 計算は O(非ゼロの数) で、暫定解を早く見つけて枝刈りを効かせるのが狙い。説明は
//! `docs/book/src/techniques/mip/branch-and-bound.md`。関連:`branch.rs`(使う側)、`tolerance.rs`。

use wingopt_solver_lp::LpData;

use crate::tolerance::ROUNDING_FEASIBILITY;

/// 整数変数の値を最も近い整数に丸める。
pub(crate) fn rounded(mut x: Vec<f64>, integer: &[bool]) -> Vec<f64> {
    for (v, _) in x.iter_mut().zip(integer).filter(|(_, is_int)| **is_int) {
        *v = v.round();
    }
    x
}

/// 緩和の解 `x` を丸めた点が、元の問題(`data` の上下限と制約)で実行可能ならその点を返す。
pub(crate) fn round_to_feasible(data: &LpData, x: &[f64], integer: &[bool]) -> Option<Vec<f64>> {
    let point = rounded(x.to_vec(), integer);
    let within = |v: f64, lo: f64, up: f64| {
        v >= lo - ROUNDING_FEASIBILITY * (1.0 + lo.abs())
            && v <= up + ROUNDING_FEASIBILITY * (1.0 + up.abs())
    };
    let bounds_ok = point
        .iter()
        .zip(data.lower.iter().zip(&data.upper))
        .all(|(&v, (&lo, &up))| within(v, lo, up));
    let rows_ok = (0..data.rows.len()).all(|i| {
        within(
            data.rows.evaluate(i, &point),
            data.row_lower[i],
            data.row_upper[i],
        )
    });
    (bounds_ok && rows_ok).then_some(point)
}
