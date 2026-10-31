//! 目的関数:目的項の表([`TermTable`]、CSR)と辞書式のレベル([`ObjectiveLevel`])。
//!
//! 各レベルは目的項の重み付き和で、`levels` の並びが辞書式順序(先頭が最優先)を表す。
//! 関連:`linear.rs`(`SparseRows`)、`result.rs`(レベルごとの結果 `LevelResult`)。

use crate::{IrError, SparseRows, TermId, VarId};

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

/// 目的項の表。目的項 `t` は `Σ coef·x + constant[t]` で、名前 `name[t]` を持つ(名前は必須)。
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TermTable {
    /// 目的項名(モデル内で一意)。
    pub name: Vec<String>,
    /// 係数(CSR)。
    pub rows: SparseRows,
    /// 定数項。
    pub constant: Vec<f64>,
}

impl TermTable {
    /// 目的項の数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.name.len()
    }

    /// 目的項が無ければ `true`。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.name.is_empty()
    }

    /// 目的項を追加する。項は正規形にする。
    ///
    /// # Errors
    ///
    /// 係数・定数項が有限でない場合、または目的項の数が `u32` を超える場合。
    pub fn push(
        &mut self,
        name: impl Into<String>,
        terms: impl IntoIterator<Item = (VarId, f64)>,
        constant: f64,
    ) -> Result<TermId, IrError> {
        let id = TermId::from_index(self.len()).ok_or(IrError::TooMany { what: "目的項" })?;
        let name = name.into();
        let terms: Vec<_> = terms.into_iter().collect();
        if !constant.is_finite() || terms.iter().any(|(_, c)| !c.is_finite()) {
            return Err(IrError::NonFinite {
                what: format!("目的項 {name}"),
            });
        }
        self.name.push(name);
        self.rows.push_row(terms);
        self.constant.push(constant);
        Ok(id)
    }

    /// 目的項 `t` の値。
    ///
    /// # Panics
    ///
    /// 範囲外の場合。呼び出し側で `Model::validate` 済みであること。
    #[must_use]
    pub fn evaluate(&self, t: TermId, values: &[f64]) -> f64 {
        self.rows.evaluate(t.index(), values) + self.constant[t.index()]
    }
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
    /// 目的項の表。
    pub terms: TermTable,
    /// 辞書式のレベル。先頭が最優先。
    pub levels: Vec<ObjectiveLevel>,
}

impl Objective {
    /// レベル `level` の値を、変数の値 `values` から計算する。
    ///
    /// # Panics
    ///
    /// `level` や参照先が範囲外の場合。呼び出し側で `Model::validate` 済みであること。
    #[must_use]
    pub fn level_value(&self, level: usize, values: &[f64]) -> f64 {
        self.levels[level]
            .weights
            .iter()
            .map(|&(term, w)| w * self.terms.evaluate(term, values))
            .sum()
    }
}
