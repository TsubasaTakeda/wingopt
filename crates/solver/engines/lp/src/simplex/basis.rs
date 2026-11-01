//! 基底([`Basis`]):基底変数の並びと、密な基底逆行列 B⁻¹。
//!
//! 初期基底はスラックだけ(B = −I)で、枢軸ごとに B⁻¹ を行演算で更新する(積形式と同じ)。作り直し(再分解)は
//! まだ行わない。メモリは m² なので中規模までを想定する(疎な LU は将来の `solver/linalg`)。
//! 関連:`standard_form.rs`(列)、`simplex.rs`(使う側)。

use crate::standard_form::StandardForm;

/// 基底。`head[r]` が位置 `r` の基底変数。
pub(crate) struct Basis {
    m: usize,
    /// 位置 → 基底変数。
    pub(crate) head: Vec<usize>,
    /// B⁻¹(行優先、m × m)。
    inv: Vec<f64>,
}

impl Basis {
    /// スラックだけの初期基底。B = −I なので B⁻¹ = −I。
    pub(crate) fn slack(sf: &StandardForm) -> Self {
        let m = sf.rows;
        let mut inv = vec![0.0; m * m];
        for i in 0..m {
            inv[i * m + i] = -1.0;
        }
        Self {
            m,
            head: (sf.structurals..sf.vars()).collect(),
            inv,
        }
    }

    /// `B⁻¹ a_j`(列 `j` を基底で表した係数)。
    pub(crate) fn ftran(&self, sf: &StandardForm, j: usize) -> Vec<f64> {
        let m = self.m;
        let mut out = vec![0.0; m];
        sf.for_each_in_column(j, |k, a| {
            for (i, o) in out.iter_mut().enumerate() {
                *o += self.inv[i * m + k] * a;
            }
        });
        out
    }

    /// `yᵀ = cᵀ B⁻¹`(基底変数の費用 `c` から単体乗数 `y` を作る)。
    pub(crate) fn btran(&self, c: &[f64]) -> Vec<f64> {
        let m = self.m;
        let mut y = vec![0.0; m];
        for (i, &ci) in c.iter().enumerate().filter(|(_, ci)| **ci != 0.0) {
            for (k, yk) in y.iter_mut().enumerate() {
                *yk += ci * self.inv[i * m + k];
            }
        }
        y
    }

    /// B⁻¹ の行 `r`(枢軸行 `α_r· = (B⁻¹)_r A` を作るのに使う)。
    pub(crate) fn inverse_row(&self, r: usize) -> &[f64] {
        &self.inv[r * self.m..(r + 1) * self.m]
    }

    /// `B⁻¹ b`(密なベクトル `b` を基底で表す)。
    pub(crate) fn solve(&self, b: &[f64]) -> Vec<f64> {
        let m = self.m;
        (0..m)
            .map(|i| (0..m).map(|k| self.inv[i * m + k] * b[k]).sum())
            .collect()
    }

    /// 位置 `r` の基底変数を `entering` に入れ替える。`alpha = B⁻¹ a_entering`。
    pub(crate) fn replace(&mut self, r: usize, entering: usize, alpha: &[f64]) {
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
        self.head[r] = entering;
    }
}
