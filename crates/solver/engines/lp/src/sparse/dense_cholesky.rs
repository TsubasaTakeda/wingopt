//! 密な Cholesky 分解 `N = L Lᵀ` と、それを使った連立一次方程式 `N v = r` の解法(前進・後退代入)。
//!
//! 内点法の密な正規方程式(`../ipm/normal.rs`)と、疎な分解の最後の密な塊(`cholesky.rs`)に使う。読み書きするのは
//! 下三角だけ。各行の先頭のゼロ(エンベロープの外)は分解しても埋まらないので、内積はそこから始める。対角が非常に
//! 小さくなったら(終盤に D が極端になると起きる)、その向きを捨てるため対角を大きな値に置き換える。関連:`../tolerance.rs`。

use crate::tolerance::{CHOLESKY_HUGE_PIVOT, CHOLESKY_TINY_PIVOT};

/// 対称正定値行列 `a`(n × n、行優先。下三角だけを使う)を、下三角 L に上書きして分解する。
pub(crate) fn factor(a: &mut [f64], n: usize) {
    // 行 i の最初の非ゼロの列(L でもこれより左はゼロのまま)
    let first: Vec<usize> = (0..n)
        .map(|i| (0..=i).find(|&k| a[i * n + k] != 0.0).unwrap_or(i))
        .collect();
    for j in 0..n {
        let mut d = a[j * n + j];
        for k in first[j]..j {
            d -= a[j * n + k] * a[j * n + k];
        }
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
            let mut v = a[i * n + j];
            for k in first[i].max(first[j])..j {
                v -= a[i * n + k] * a[j * n + k];
            }
            a[i * n + j] = v / l_jj;
        }
    }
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
