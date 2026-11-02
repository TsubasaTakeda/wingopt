//! LU 分解の密な残り:Markowitz の消去で残った行列が密になったら、密な行列に写して部分ピボットの Gauss の消去で
//! 分解する(dense window)。密な行列で疎な持ち方の消去を続けると、非ゼロを探す手間が埋まりとともに膨らむ。
//! 関連:`lu_markowitz.rs`(切り替える側)、`lu.rs`、`../tolerance.rs`。

use super::lu::Steps;
use crate::tolerance::SINGULAR_PIVOT;

/// 行 `rows`・列 `cols` の残りの行列 `a`(`rows.len()` × `cols.len()` の行優先)を消去し、`steps` に足す。
/// 列は並びの順に枢軸にし、その列で絶対値が最大の行を選ぶ。特異なら `None`。
pub(super) fn eliminate(
    rows: &[usize],
    cols: &[usize],
    mut a: Vec<f64>,
    steps: &mut Steps,
) -> Option<()> {
    let size = cols.len();
    // order[t] は t 番目に置いた(局所の)行
    let mut order: Vec<usize> = (0..size).collect();
    for t in 0..size {
        let (best, value) = (t..size)
            .map(|r| (r, a[order[r] * size + t]))
            .max_by(|x, y| x.1.abs().total_cmp(&y.1.abs()))?;
        if value.abs() <= SINGULAR_PIVOT {
            return None;
        }
        order.swap(t, best);
        let p = order[t];
        let pivot_row = a[p * size + t + 1..(p + 1) * size].to_vec();
        let upper: Vec<(usize, f64)> = pivot_row
            .iter()
            .enumerate()
            .filter(|&(_, &u)| u != 0.0)
            .map(|(j, &u)| (cols[t + 1 + j], u))
            .collect();
        let mut lower = Vec::new();
        for &i in &order[t + 1..] {
            let l = a[i * size + t] / value;
            if l == 0.0 {
                continue;
            }
            lower.push((rows[i], l));
            for (entry, &u) in a[i * size + t + 1..(i + 1) * size]
                .iter_mut()
                .zip(&pivot_row)
            {
                *entry -= l * u;
            }
        }
        steps.pivot((rows[p], cols[t], value), lower, upper);
    }
    Some(())
}
