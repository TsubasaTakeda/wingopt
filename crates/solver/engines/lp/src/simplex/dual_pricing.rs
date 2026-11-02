//! 双対単体法の出る変数の選択(dual pricing):主実行不能な基底変数から、規則 [`DualPricing`] で 1 つ選ぶための点数。
//!
//! 実行不能量の最大(ベース)と、双対の最急辺(`δ_r² / w_r`。`w_r = ‖(B⁻¹)_r‖²` を Forrest–Goldfarb の式で更新)。
//! 説明と数式は `docs/book/src/techniques/lp/dual-simplex.md`。関連:`dual.rs`(使う側)、`basis/`。

use super::Basis;
use crate::sparse::SparseVector;
use crate::tolerance::STEEPEST_EDGE_MIN_WEIGHT;

/// 双対単体法の出る変数の選び方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DualPricing {
    /// 実行不能量(上下限からのはみ出し)が最大の基底変数。
    LargestInfeasibility,
    /// 実行不能量の 2 乗を、B⁻¹ の行のノルムの 2 乗で割った値が最大の基底変数(双対の最急辺)。
    SteepestEdge,
}

/// 出る変数の点数を付ける状態:最急辺なら位置ごとの重み `w_r = ‖(B⁻¹)_r‖²` と、更新に使う `τ` の作業領域。
pub(crate) struct DualWeights {
    weights: Option<Vec<f64>>,
    tau: SparseVector,
}

impl DualWeights {
    /// 規則 `rule` の状態を作る。最急辺の重みは、同じ基底の重み `warm`(前に解いたときのもの)があればそれを使い、
    /// 無ければ開始の基底の B⁻¹ の行から正確に計算する(スラックの基底なら全て 1。LU では行ごとに BTRAN が要る)。
    pub(crate) fn new(rule: DualPricing, basis: &Basis, warm: Option<Vec<f64>>) -> Self {
        let m = basis.head.len();
        let warm = warm.filter(|w| w.len() == m);
        let weights = (rule == DualPricing::SteepestEdge).then(|| {
            if let Some(w) = warm {
                return w;
            }
            (0..basis.head.len())
                .map(|r| basis.inverse_row(r).iter().map(|v| v * v).sum())
                .collect()
        });
        Self {
            weights,
            tau: SparseVector::new(m),
        }
    }

    /// 最急辺の重み(次に同じ基底から解き直すときに渡す)。
    pub(crate) fn into_weights(self) -> Option<Vec<f64>> {
        self.weights
    }

    /// 位置 `row` の基底変数の実行不能量 `amount` に付ける点数(大きいほど選ばれる)。
    pub(crate) fn score(&self, row: usize, amount: f64) -> f64 {
        match &self.weights {
            Some(w) => amount * amount / w[row],
            None => amount,
        }
    }

    /// 位置 `r` で枢軸を取る前に、重みを新しい基底のものへ更新する。`rho = (B⁻¹)_r`(枢軸行に使った B⁻¹ の行)、
    /// `alpha = B⁻¹ a_q`(入る列)。
    ///
    /// 新しい B⁻¹ の行は `ρ_r' = ρ_r / α_r`、`ρ_i' = ρ_i − (α_i / α_r) ρ_r` なので、`τ = B⁻¹ ρ_rᵀ` を使って
    /// `w_i' = w_i − 2 (α_i / α_r) τ_i + (α_i / α_r)² w_r`、`w_r' = w_r / α_r²`(Forrest–Goldfarb)。
    /// 手間は ρ・α・τ の非ゼロの数に比例する(長さ m のベクトルを回さない)。
    pub(crate) fn update(
        &mut self,
        basis: &Basis,
        rho: &SparseVector,
        r: usize,
        alpha: &SparseVector,
    ) {
        let Some(w) = &mut self.weights else {
            return;
        };
        let tau = &mut self.tau;
        tau.clear();
        for (i, v) in rho.nonzeros() {
            tau.set(i, v);
        }
        basis.solve_into(tau);
        let w_r: f64 = rho.nonzeros().map(|(_, v)| v * v).sum();
        let pivot = alpha.values()[r];
        for (i, a) in alpha.nonzeros().filter(|&(i, _)| i != r) {
            let k = a / pivot;
            w[i] = (w[i] - 2.0 * k * tau.values()[i] + k * k * w_r).max(STEEPEST_EDGE_MIN_WEIGHT);
        }
        w[r] = (w_r / (pivot * pivot)).max(STEEPEST_EDGE_MIN_WEIGHT);
    }
}
