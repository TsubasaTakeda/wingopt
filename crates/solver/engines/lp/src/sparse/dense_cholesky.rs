//! 密な Cholesky 分解 `N = L Lᵀ` と、それを使った連立一次方程式 `N v = r` の解法(前進・後退代入)。
//!
//! 内点法の密な正規方程式(`../ipm/normal.rs`)と、疎な分解の最後の密な塊(`cholesky.rs`。塊の更新 `subtract_outer`
//! も)に使う。読み書きするのは下三角だけ。各行の先頭のゼロ(エンベロープの外)は分解しても埋まらないので、内積は
//! そこから始める。内積は 8 本の部分和に分けて足す(足す順の依存が切れ、SIMD の命令に載る)。対角が非常に小さくなったら(終盤に D が極端になると起きる)、その向きを捨てるため対角を大きな値に
//! 置き換える。関連:`../tolerance.rs`。

use crate::tolerance::{CHOLESKY_HUGE_PIVOT, CHOLESKY_TINY_PIVOT};

/// 対称正定値行列 `a`(n × n、行優先。下三角だけを使う)を、下三角 L に上書きして分解する。
pub(crate) fn factor(a: &mut [f64], n: usize) {
    // 行 i の最初の非ゼロの列(L でもこれより左はゼロのまま)
    let first: Vec<usize> = (0..n)
        .map(|i| (0..=i).find(|&k| a[i * n + k] != 0.0).unwrap_or(i))
        .collect();
    for j in 0..n {
        let row_j = &a[j * n + first[j]..j * n + j];
        let d = a[j * n + j] - dot(row_j, row_j);
        let d = if d <= CHOLESKY_TINY_PIVOT {
            CHOLESKY_HUGE_PIVOT
        } else {
            d
        };
        let l_jj = d.sqrt();
        a[j * n + j] = l_jj;
        for i in j + 1..n {
            if first[i] > j {
                continue;
            }
            let from = first[i].max(first[j]);
            let v = a[i * n + j] - dot(&a[i * n + from..i * n + j], &a[j * n + from..j * n + j]);
            a[i * n + j] = v / l_jj;
        }
    }
}

/// 内積。8 本の部分和に分けて足す(足す順の依存を切り、SIMD の命令に載せる)。
fn dot(x: &[f64], y: &[f64]) -> f64 {
    const LANES: usize = 8;
    let mut sums = [0.0; LANES];
    let ((xs, x_rest), (ys, y_rest)) = (x.as_chunks::<LANES>(), y.as_chunks::<LANES>());
    let tail: f64 = x_rest.iter().zip(y_rest).map(|(a, b)| a * b).sum();
    for (cx, cy) in xs.iter().zip(ys) {
        for k in 0..LANES {
            sums[k] += cx[k] * cy[k];
        }
    }
    sums.iter().sum::<f64>() + tail
}

/// 分解済みの L で `L Lᵀ v = r` を解き、`r` を `v` で上書きする。
pub(crate) fn solve(l: &[f64], n: usize, r: &mut [f64]) {
    forward(l, n, r);
    backward(l, n, r);
}

/// 前進代入 `L y = r`(`r` を `y` で上書き)。
pub(crate) fn forward(l: &[f64], n: usize, r: &mut [f64]) {
    for i in 0..n {
        let mut v = r[i];
        for k in 0..i {
            v -= l[i * n + k] * r[k];
        }
        r[i] = v / l[i * n + i];
    }
}

/// 後退代入 `Lᵀ v = y`(`y` を `v` で上書き)。
pub(crate) fn backward(l: &[f64], n: usize, r: &mut [f64]) {
    for i in (0..n).rev() {
        let mut v = r[i];
        for k in i + 1..n {
            v -= l[k * n + i] * r[k];
        }
        r[i] = v / l[i * n + i];
    }
}

/// 密な塊(t × t、行優先。元の行列の行 `dense` から)から `weight · l lᵀ` の下三角を引く。`l` は塊の行の非ゼロ
/// (元の行の番号・値、行の昇順)。疎な Cholesky 分解(`cholesky.rs`)が塊を作るのと更新するのに使う。非ゼロが
/// 行の範囲の半分以上を埋めるなら、`work`(長さは行の数。使った後は 0 に戻す)に広げて行ごとに連続した範囲を引く
/// (添字を引かずに済むので速い)。そうでなければ非ゼロの組だけを引く。
pub(crate) fn subtract_outer(
    block: &mut [f64],
    t: usize,
    dense: usize,
    (rows, values): (&[usize], &[f64]),
    weight: f64,
    work: &mut [f64],
) {
    let (Some(&first), Some(&last)) = (rows.first(), rows.last()) else {
        return;
    };
    if 2 * rows.len() > last - first {
        for (&i, &v) in rows.iter().zip(values) {
            work[i] = v;
        }
        for (&i, &v) in rows.iter().zip(values) {
            let row = (i - dense) * t;
            let scale = weight * v;
            let target = &mut block[row + first - dense..=row + i - dense];
            for (b, &w) in target.iter_mut().zip(&work[first..=i]) {
                *b -= scale * w;
            }
        }
        for &i in rows {
            work[i] = 0.0;
        }
    } else {
        for (p, (&i, &v)) in rows.iter().zip(values).enumerate() {
            let row = (i - dense) * t;
            let scale = weight * v;
            for (&k, &w) in rows[..=p].iter().zip(values) {
                block[row + k - dense] -= scale * w;
            }
        }
    }
}
