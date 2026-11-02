//! 被約費用 `d_j = c_j − yᵀ a_j` の求め方([`ReducedCosts`])。
//!
//! 計算し直す(ベース):毎反復で単体乗数 `yᵀ = c_Bᵀ B⁻¹` を作り、必要な `d_j` をその都度計算する。
//! 更新する(発展形):第 2 段階では `d` を全変数について持ち、枢軸行 `α_r·` で `d ← d − (d_q / α_rq) α_r·` と
//! 更新する(単体乗数の計算 O(m²) を省く)。誤差が溜まらないよう、一定の反復ごとに計算し直す。
//! 説明と数式は `docs/book/src/techniques/lp/simplex.md`。関連:`mod.rs`、`basis/`。

use super::basis::Basis;
use crate::standard_form::StandardForm;
use crate::tolerance::REDUCED_COST_REFRESH;

/// 被約費用の求め方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReducedCosts {
    /// 毎反復、単体乗数から計算し直す(ベース)。
    Recompute,
    /// 第 2 段階では前の値を枢軸行で更新する。
    Update,
}

/// 被約費用の状態。
pub(crate) struct Reduced {
    mode: ReducedCosts,
    /// 単体乗数(計算し直したときの値)。
    duals: Vec<f64>,
    /// 全変数の被約費用(`maintained` のときだけ有効)。
    values: Vec<f64>,
    maintained: bool,
    since_refresh: u64,
}

impl Reduced {
    pub(crate) fn new(mode: ReducedCosts, vars: usize) -> Self {
        Self {
            mode,
            duals: Vec::new(),
            values: vec![0.0; vars],
            maintained: false,
            since_refresh: 0,
        }
    }

    /// 反復の初めに呼ぶ。更新を続けられないとき(ベース・第 1 段階・計算し直す時期)は単体乗数から作り直す。
    pub(crate) fn prepare(&mut self, sf: &StandardForm, basis: &Basis, cost: &[f64], phase1: bool) {
        let update = self.mode == ReducedCosts::Update && !phase1;
        if update && self.maintained && self.since_refresh < REDUCED_COST_REFRESH {
            return;
        }
        let c_basic: Vec<f64> = basis.head.iter().map(|&b| cost[b]).collect();
        self.duals = basis.btran(&c_basic);
        self.maintained = update;
        if update {
            for (j, d) in self.values.iter_mut().enumerate() {
                *d = cost[j] - sf.dot_column(j, &self.duals);
            }
            self.since_refresh = 0;
        }
    }

    /// 変数 `j` の被約費用。
    pub(crate) fn get(&self, sf: &StandardForm, cost: &[f64], j: usize) -> f64 {
        if self.maintained {
            self.values[j]
        } else {
            cost[j] - sf.dot_column(j, &self.duals)
        }
    }

    /// 枢軸行 `α_r·` が必要か(更新に使う)。
    pub(crate) fn needs_pivot_row(&self) -> bool {
        self.maintained
    }

    /// 枢軸の後に更新する(枢軸行の非ゼロの位置 `nonzeros` だけを回す。他の位置は `α_rj = 0` で変わらない)。
    pub(crate) fn after_pivot_sparse(&mut self, q: usize, row: &[f64], nonzeros: &[usize]) {
        if !self.maintained {
            return;
        }
        let theta = self.values[q] / row[q];
        for &j in nonzeros {
            self.values[j] -= theta * row[j];
        }
        self.values[q] = 0.0;
        self.since_refresh += 1;
    }

    /// 枢軸の後に更新する。`row[j] = α_rj`、`q` は入った変数。出た変数は `α_r,leaving = 1` なので同じ式で求まる。
    pub(crate) fn after_pivot(&mut self, q: usize, row: &[f64]) {
        if !self.maintained {
            return;
        }
        let theta = self.values[q] / row[q];
        for (d, &a) in self.values.iter_mut().zip(row) {
            *d -= theta * a;
        }
        self.values[q] = 0.0;
        self.since_refresh += 1;
    }
}
