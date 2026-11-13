//! 被約費用による固定([`fix_by_reduced_costs`]、`mip.reduced_cost_fixing`):ノードの LP 緩和の値 z と暫定値から決まる
//! 余裕 g(暫定値より良い解の目的値の上限 − z)で、非基底の整数変数を動かせる幅を `g / |d_j|` に詰める。
//! 説明は `docs/book/src/techniques/mip/reduced-cost-fixing.md`。関連:`branch.rs`(使う側)、wingopt-solver-lp の
//! `LpSolution::reduced_costs`。

use crate::tolerance::{INTEGRALITY, REDUCED_COST_MIN};

/// ノードの上下限 `lower`・`upper` を、LP 緩和の解 `x` と被約費用 `reduced`、余裕 `room` で詰める。詰めた変数の数を返す。
///
/// 下限にある変数(`d_j > 0`)は上限を `l_j + ⌊g / d_j⌋` に、上限にある変数(`d_j < 0`)は下限を `u_j − ⌊g / |d_j|⌋` にする。
/// 双対実行可能な基底では、上下限の中の全ての点 x' で `cᵀx' ≥ z + d_j (x'_j − x_j)` なので、それを超えて動かすと
/// 目的値が暫定値より良くならない。
pub(crate) fn fix_by_reduced_costs(
    (lower, upper): (&mut [f64], &mut [f64]),
    integer: &[bool],
    (x, reduced): (&[f64], &[f64]),
    room: f64,
) -> usize {
    if reduced.len() != x.len() || room.is_nan() || room < 0.0 {
        return 0;
    }
    let mut fixed = 0;
    for j in 0..x.len() {
        let d = reduced[j];
        if !integer[j] || d.abs() <= REDUCED_COST_MIN || upper[j] <= lower[j] {
            continue;
        }
        let steps = (room / d.abs() + INTEGRALITY).floor();
        if d > 0.0 && (x[j] - lower[j]).abs() <= INTEGRALITY && lower[j] + steps < upper[j] {
            upper[j] = lower[j] + steps;
            fixed += 1;
        } else if d < 0.0 && (upper[j] - x[j]).abs() <= INTEGRALITY && upper[j] - steps > lower[j] {
            lower[j] = upper[j] - steps;
            fixed += 1;
        }
    }
    fixed
}

#[cfg(test)]
mod tests {
    use super::fix_by_reduced_costs;

    /// 余裕 3 で、被約費用 2 の下限にある変数は 1 歩まで、被約費用 4 のものは 0 歩(固定)になる。
    #[test]
    fn moves_are_limited_by_the_room() {
        let (mut lower, mut upper) = (vec![0.0, 0.0, 5.0, 0.0], vec![9.0, 1.0, 9.0, 9.0]);
        let x = [0.0, 0.0, 9.0, 4.5];
        let reduced = [2.0, 4.0, -1.0, 0.0];
        let fixed = fix_by_reduced_costs(
            (&mut lower, &mut upper),
            &[true, true, true, true],
            (&x, &reduced),
            3.0,
        );
        assert_eq!(fixed, 3);
        assert_eq!(upper, [1.0, 0.0, 9.0, 9.0]);
        assert_eq!(lower, [0.0, 0.0, 6.0, 0.0]);
    }
}
