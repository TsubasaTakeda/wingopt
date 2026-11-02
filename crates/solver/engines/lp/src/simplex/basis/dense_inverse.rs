//! 基底の持ち方のベース:密な基底逆行列 B⁻¹ を m × m で持ち、枢軸ごとに行演算で更新する(積形式と同じ)。
//!
//! スラックだけの基底(B = −I)から始めるか、渡された基底の B を Gauss–Jordan 法で逆行列にする。メモリと
//! 1 回の更新が m² なので、行の多い問題では `factored.rs`(疎な LU)を使う。関連:`mod.rs`(使う側)。

use crate::tolerance::SINGULAR_PIVOT;

/// 密な B⁻¹(行優先、m × m)。
pub(super) struct DenseInverse {
    m: usize,
    inv: Vec<f64>,
}

impl DenseInverse {
    /// スラックだけの基底。B = −I なので B⁻¹ = −I。
    pub(super) fn slack(m: usize) -> Self {
        let mut inv = vec![0.0; m * m];
        for i in 0..m {
            inv[i * m + i] = -1.0;
        }
        Self { m, inv }
    }

    /// 列 `column(k)` を並べた B の逆行列(Gauss–Jordan 法、部分ピボット選択)。B が特異なら `None`。
    pub(super) fn from_columns(
        m: usize,
        column: impl Fn(usize) -> Vec<(usize, f64)>,
    ) -> Option<Self> {
        // [B | I] を行基本変形して [I | B⁻¹] にする
        let mut b = vec![0.0; m * m];
        for k in 0..m {
            for (i, a) in column(k) {
                b[i * m + k] = a;
            }
        }
        let mut inv = vec![0.0; m * m];
        for i in 0..m {
            inv[i * m + i] = 1.0;
        }
        for col in 0..m {
            let pivot_row =
                (col..m).max_by(|&p, &q| b[p * m + col].abs().total_cmp(&b[q * m + col].abs()))?;
            let pivot = b[pivot_row * m + col];
            if pivot.abs() < SINGULAR_PIVOT {
                return None;
            }
            for k in 0..m {
                b.swap(col * m + k, pivot_row * m + k);
                inv.swap(col * m + k, pivot_row * m + k);
            }
            for k in 0..m {
                b[col * m + k] /= pivot;
                inv[col * m + k] /= pivot;
            }
            for r in (0..m).filter(|&r| r != col) {
                let f = b[r * m + col];
                if f != 0.0 {
                    for k in 0..m {
                        b[r * m + k] -= f * b[col * m + k];
                        inv[r * m + k] -= f * inv[col * m + k];
                    }
                }
            }
        }
        Some(Self { m, inv })
    }

    /// `B⁻¹ a`(`a` は非ゼロの `(行, 値)` の並び)。
    pub(super) fn ftran(&self, a: &[(usize, f64)]) -> Vec<f64> {
        let m = self.m;
        let mut out = vec![0.0; m];
        for &(k, v) in a {
            for (i, o) in out.iter_mut().enumerate() {
                *o += self.inv[i * m + k] * v;
            }
        }
        out
    }

    /// `yᵀ = cᵀ B⁻¹`。
    pub(super) fn btran(&self, c: &[f64]) -> Vec<f64> {
        let m = self.m;
        let mut y = vec![0.0; m];
        for (i, &ci) in c.iter().enumerate().filter(|(_, ci)| **ci != 0.0) {
            for (k, yk) in y.iter_mut().enumerate() {
                *yk += ci * self.inv[i * m + k];
            }
        }
        y
    }

    /// B⁻¹ の行 `r`。
    pub(super) fn row(&self, r: usize) -> &[f64] {
        &self.inv[r * self.m..(r + 1) * self.m]
    }

    /// `B⁻¹ b`(密なベクトル `b`)。
    pub(super) fn solve(&self, b: &[f64]) -> Vec<f64> {
        let m = self.m;
        (0..m)
            .map(|i| (0..m).map(|k| self.inv[i * m + k] * b[k]).sum())
            .collect()
    }

    /// 位置 `r` の列を入れ替えた基底の B⁻¹ に更新する。`alpha = B⁻¹ a_entering`。
    pub(super) fn replace(&mut self, r: usize, alpha: &[f64]) {
        let m = self.m;
        let pivot = alpha[r];
        for k in 0..m {
            self.inv[r * m + k] /= pivot;
        }
        for (i, &a) in alpha.iter().enumerate() {
            if i != r && a != 0.0 {
                for k in 0..m {
                    self.inv[i * m + k] -= a * self.inv[r * m + k];
                }
            }
        }
    }
}
