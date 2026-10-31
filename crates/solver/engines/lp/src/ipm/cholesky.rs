//! 密な Cholesky 分解 `N = L Lᵀ` と、それを使った連立一次方程式 `N v = r` の解法。
//!
//! 内点法の正規方程式 `M D Mᵀ Δy = r` に使う。対角が非常に小さくなったら(終盤に D が極端になると起きる)、
//! その向きを捨てるため対角を大きな値に置き換える。関連:`form.rs`(N を作る)、`../tolerance.rs`。

use crate::tolerance::{CHOLESKY_HUGE_PIVOT, CHOLESKY_TINY_PIVOT};

/// 対称正定値行列 `a`(n × n、行優先)を、下三角 L に上書きして分解する。
pub(super) fn factor(a: &mut [f64], n: usize) {
    for j in 0..n {
        let mut d = a[j * n + j];
        for k in 0..j {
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
            let mut v = a[i * n + j];
            for k in 0..j {
                v -= a[i * n + k] * a[j * n + k];
            }
            a[i * n + j] = v / l_jj;
        }
    }
}

/// 分解済みの L で `L Lᵀ v = r` を解き、`r` を `v` で上書きする。
pub(super) fn solve(l: &[f64], n: usize, r: &mut [f64]) {
    for i in 0..n {
        let mut v = r[i];
        for k in 0..i {
            v -= l[i * n + k] * r[k];
        }
        r[i] = v / l[i * n + i];
    }
    for i in (0..n).rev() {
        let mut v = r[i];
        for k in i + 1..n {
            v -= l[k * n + i] * r[k];
        }
        r[i] = v / l[i * n + i];
    }
}
