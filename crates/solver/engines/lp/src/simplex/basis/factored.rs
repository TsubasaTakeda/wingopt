//! 基底の持ち方の発展形:疎な LU 分解 `B₀ = L U` と、その後の枢軸の積形式の更新(eta 行列)`B = B₀ E₁ ⋯ E_k`。
//!
//! FTRAN は `B₀` を解いてから eta を前から、BTRAN は eta を後ろから当ててから `B₀ᵀ` を解く。eta が
//! `REFACTOR_INTERVAL` 個たまったら分解し直す。説明と数式は `docs/book/src/techniques/lp/basis-factorization.md`。
//! 関連:`mod.rs`(使う側)、`../../sparse/lu.rs`。

use crate::sparse::LuFactors;
use crate::tolerance::REFACTOR_INTERVAL;

/// 1 回の枢軸の eta 行列 E(単位行列の列 `r` を α に置き換えたもの)。
struct Eta {
    r: usize,
    pivot: f64,
    /// α の `r` 以外の非ゼロの (位置, 値)。
    others: Vec<(usize, f64)>,
}

/// LU 分解と eta の並び。
pub(super) struct Factored {
    lu: LuFactors,
    etas: Vec<Eta>,
}

impl Factored {
    /// 位置 `k` の列 `column(k)` を並べた基底を分解する。特異なら `None`。
    pub(super) fn factor(m: usize, column: impl Fn(usize) -> Vec<(usize, f64)>) -> Option<Self> {
        Some(Self {
            lu: LuFactors::factor(m, column)?,
            etas: Vec::new(),
        })
    }

    /// `B⁻¹ b`(`b` は行の順の密なベクトル。返すのは位置の順)。
    pub(super) fn solve(&self, b: Vec<f64>) -> Vec<f64> {
        let mut x = self.lu.solve(b);
        for eta in &self.etas {
            // E⁻¹ x:x_r ← x_r / α_r、x_i ← x_i − α_i x_r
            let xr = x[eta.r] / eta.pivot;
            x[eta.r] = xr;
            if xr != 0.0 {
                for &(i, a) in &eta.others {
                    x[i] -= a * xr;
                }
            }
        }
        x
    }

    /// `yᵀ = cᵀ B⁻¹`(`c` は位置の順。返すのは行の順)。
    pub(super) fn btran(&self, mut c: Vec<f64>) -> Vec<f64> {
        for eta in self.etas.iter().rev() {
            // (E⁻¹)ᵀ c:c_r ← (c_r − Σ α_i c_i) / α_r、他はそのまま
            let s = eta.others.iter().fold(c[eta.r], |s, &(i, a)| s - a * c[i]);
            c[eta.r] = s / eta.pivot;
        }
        self.lu.solve_transposed(c)
    }

    /// 位置 `r` の列を入れ替える(`alpha = B⁻¹ a_entering`)。分解し直す時期なら true を返す(呼ぶ側が分解し直す)。
    pub(super) fn replace(&mut self, r: usize, alpha: &[f64]) -> bool {
        let others = alpha
            .iter()
            .enumerate()
            .filter(|&(i, &a)| i != r && a != 0.0)
            .map(|(i, &a)| (i, a))
            .collect();
        self.etas.push(Eta {
            r,
            pivot: alpha[r],
            others,
        });
        self.etas.len() >= REFACTOR_INTERVAL
    }
}
