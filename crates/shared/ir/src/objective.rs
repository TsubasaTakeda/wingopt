//! 目的関数:目的項([`ObjectiveTerm`])と辞書式のレベル([`ObjectiveLevel`])。
//!
//! 各レベルは目的項の重み付き和で、`levels` の並びが辞書式順序(先頭が最優先)を表す。
//! 関連:`expr.rs`、`result.rs`(レベルごとの結果 `LevelResult`)。

use crate::{LinearExpr, TermId};

/// 最適化の向き。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum Sense {
    /// 最小化。
    #[default]
    Minimize,
    /// 最大化。
    Maximize,
}

/// 目的項。名前の付いた線形式で、レベルから重み付きで参照される。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ObjectiveTerm {
    /// 目的項名(モデル内で一意)。
    pub name: String,
    /// 目的項の線形式。
    pub expr: LinearExpr,
}

/// 辞書式目的の 1 レベル。値は `Σ weight · term` で定まる。
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ObjectiveLevel {
    /// `(目的項, 重み)` の列。空であってはならない。
    pub weights: Vec<(TermId, f64)>,
}

/// 目的関数。`levels` が空なら実行可能解を求めるだけの問題。
///
/// ```
/// use wingopt_ir::{Objective, Sense};
/// let obj = Objective::default();
/// assert_eq!(obj.sense, Sense::Minimize);
/// assert!(obj.levels.is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Objective {
    /// 最適化の向き(全レベル共通)。
    pub sense: Sense,
    /// 目的項の一覧。
    pub terms: Vec<ObjectiveTerm>,
    /// 辞書式のレベル。先頭が最優先。
    pub levels: Vec<ObjectiveLevel>,
}

impl Objective {
    /// レベル `level` の値を、変数の値 `values` から計算する。
    ///
    /// # Panics
    ///
    /// `level` や参照先が範囲外の場合。呼び出し側で [`crate::Model::validate`] 済みであること。
    #[must_use]
    pub fn level_value(&self, level: usize, values: &[f64]) -> f64 {
        self.levels[level]
            .weights
            .iter()
            .map(|&(term, w)| w * self.terms[term.index()].expr.evaluate(values))
            .sum()
    }
}
