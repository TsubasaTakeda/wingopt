//! 基底の持ち方の発展形:疎な LU 分解 `B₀ = L U` と、その後の枢軸の積形式の更新(eta 行列)`B = B₀ E₁ ⋯ E_k`。
//!
//! FTRAN は `B₀` を解いてから eta を前から、BTRAN は eta を後ろから当ててから `B₀ᵀ` を解く。右辺と結果は疎なベクトル
//! で持てる(超疎の解き方は `../../sparse/lu_solve.rs`)。eta の非ゼロの合計が LU の非ゼロを超えるか、eta が
//! `REFACTOR_INTERVAL` 個たまったら分解し直す(ADR 0022)。説明と数式は `docs/book/src/techniques/lp/basis-factorization.md`。関連:`mod.rs`(使う側)、`../../sparse/lu.rs`。

use crate::sparse::{LuFactors, SparseVector};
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
    /// eta の非ゼロの合計(枢軸を含む)。
    eta_nonzeros: usize,
}

impl Factored {
    /// 位置 `k` の列を並べた基底を分解する(`column(k, out)` は列 `k` の `(行, 値)` を `out` に足す)。特異なら `None`。
    pub(super) fn factor(m: usize, column: impl Fn(usize, &mut Vec<(usize, f64)>)) -> Option<Self> {
        Some(Self {
            lu: LuFactors::factor(m, column)?,
            etas: Vec::new(),
            eta_nonzeros: 0,
        })
    }

    /// `B⁻¹ b`(`b` は行の順の密なベクトル。返すのは位置の順)。
    pub(super) fn solve(&self, b: Vec<f64>) -> Vec<f64> {
        let mut x = SparseVector::from_dense(b);
        self.solve_sparse(&mut x);
        x.into_dense()
    }

    /// `x ← B⁻¹ x`(行の順で受け取り、位置の順にする)。
    pub(super) fn solve_sparse(&self, x: &mut SparseVector) {
        self.lu.solve_sparse(x);
        for eta in &self.etas {
            // E⁻¹ x:x_r ← x_r / α_r、x_i ← x_i − α_i x_r
            let xr = x.values()[eta.r];
            if xr != 0.0 {
                let xr = xr / eta.pivot;
                x.set(eta.r, xr);
                for &(i, a) in &eta.others {
                    x.add(i, -a * xr);
                }
            }
        }
    }

    /// `yᵀ = cᵀ B⁻¹`(`c` は位置の順。返すのは行の順)。
    pub(super) fn btran(&self, c: Vec<f64>) -> Vec<f64> {
        let mut y = SparseVector::from_dense(c);
        self.btran_sparse(&mut y);
        y.into_dense()
    }

    /// `y ← B⁻ᵀ y`(位置の順で受け取り、行の順にする)。
    pub(super) fn btran_sparse(&self, y: &mut SparseVector) {
        for eta in self.etas.iter().rev() {
            // (E⁻¹)ᵀ c:c_r ← (c_r − Σ α_i c_i) / α_r、他はそのまま
            let c = y.values();
            let s = eta.others.iter().fold(c[eta.r], |s, &(i, a)| s - a * c[i]);
            if s != 0.0 || c[eta.r] != 0.0 {
                y.set(eta.r, s / eta.pivot);
            }
        }
        self.lu.solve_transposed_sparse(y);
    }

    /// 位置 `r` の列を入れ替える(`alpha = B⁻¹ a_entering` の非ゼロ)。分解し直す時期なら true を返す
    /// (呼ぶ側が分解し直す)。eta が疎なら長く、密なら短い間隔で分解し直すことになる。
    pub(super) fn replace(
        &mut self,
        r: usize,
        pivot: f64,
        alpha: impl Iterator<Item = (usize, f64)>,
    ) -> bool {
        let others: Vec<_> = alpha.filter(|&(i, a)| i != r && a != 0.0).collect();
        self.eta_nonzeros += 1 + others.len();
        self.etas.push(Eta { r, pivot, others });
        self.etas.len() >= REFACTOR_INTERVAL || self.eta_nonzeros > self.lu.nonzeros()
    }
}
