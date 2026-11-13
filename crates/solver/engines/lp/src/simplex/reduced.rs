//! 被約費用 `d_j = c_j − yᵀ a_j` の求め方([`ReducedCosts`])。
//!
//! 計算し直す(ベース):毎反復で単体乗数 `yᵀ = c_Bᵀ B⁻¹` を作り、必要な `d_j` をその都度計算する。
//! 更新する(発展形):`d` を全変数について持ち、枢軸行 `α_r·` で `d ← d − (d_q / α_rq) α_r·` と更新する(単体乗数の
//! 計算 O(m²) と、全ての列の内積を省く)。主単体法の第 1 段階では、入る変数を全ての列から選ぶ規則(Devex・Dantzig)の
//! ときだけ、費用(外れた基底変数に ±1)が前の反復と同じ間は更新する(部分 pricing は一部の列しか調べないので、全ての
//! 列を作り直す方が重い)。誤差が溜まらないよう、一定の反復ごとに計算し直す。
//! 最後の基底での構造変数の被約費用([`structural_reduced_costs`])は `LpSolution::reduced_costs` として返す(MIP の被約費用による固定)。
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
    /// 主単体法の dantzig・devex で、候補の一覧を使えば計算し直し、使わなければ更新する(解くときに決める)。
    Auto,
}

impl ReducedCosts {
    /// `Auto` を、候補の一覧を使うか `listed` で決めた方式にする。
    pub(crate) fn resolve(self, listed: bool) -> Self {
        match self {
            Self::Auto if listed => Self::Recompute,
            Self::Auto => Self::Update,
            other => other,
        }
    }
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
    /// 第 1 段階でも更新するか(入る変数を全ての列から選ぶ規則)。
    phase1_update: bool,
    /// 第 1 段階で最後に計算し直したときの費用(同じ費用の間だけ更新を続ける)。
    phase1_cost: Vec<f64>,
}

impl Reduced {
    /// `phase1_update` なら主単体法の第 1 段階でも更新する。
    pub(crate) fn new(mode: ReducedCosts, vars: usize, phase1_update: bool) -> Self {
        Self {
            mode,
            duals: Vec::new(),
            values: vec![0.0; vars],
            maintained: false,
            since_refresh: 0,
            phase1_update,
            phase1_cost: Vec::new(),
        }
    }

    /// 反復の初めに呼ぶ。更新を続けられないとき(ベース・計算し直す時期・第 1 段階で費用が変わった)は単体乗数から
    /// 作り直す。
    pub(crate) fn prepare(&mut self, sf: &StandardForm, basis: &Basis, cost: &[f64], phase1: bool) {
        let update = self.mode == ReducedCosts::Update && (!phase1 || self.phase1_update);
        // 第 1 段階は前と同じ費用のとき、第 2 段階は前も第 2 段階だったとき(段階が変われば費用が変わる)だけ続けられる
        let same_cost = if phase1 {
            self.phase1_cost.as_slice() == cost
        } else {
            self.phase1_cost.is_empty()
        };
        if update && self.maintained && same_cost && self.since_refresh < REDUCED_COST_REFRESH {
            return;
        }
        if phase1 {
            self.phase1_cost.clear();
            self.phase1_cost.extend_from_slice(cost);
        } else {
            self.phase1_cost.clear();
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
}

/// 最後の基底での構造変数の被約費用 `d_j = c_j − yᵀ a_j`(`yᵀ = c_Bᵀ B⁻¹`、元の費用)。MIP の被約費用による固定に返す。
pub(crate) fn structural_reduced_costs(sf: &StandardForm, basis: &Basis) -> Vec<f64> {
    let c_basic: Vec<f64> = basis.head.iter().map(|&b| sf.cost[b]).collect();
    let duals = basis.btran(&c_basic);
    (0..sf.structurals)
        .map(|j| sf.cost[j] - sf.dot_column(j, &duals))
        .collect()
}
