//! 線形式 [`LinearExpr`](疎な係数列+定数項)。
//!
//! 制約の左辺と目的項の両方で使う。関連:`constraint.rs`、`objective.rs`。

use crate::VarId;

/// 線形式 `Σ coef · x[var] + constant`。係数列は疎で、同じ変数が複数回現れてもよい(和として扱う)。
///
/// ```
/// use wingopt_ir::{LinearExpr, VarId};
/// let e = LinearExpr::from_terms([(VarId(0), 2.0), (VarId(1), -1.0)], 3.0);
/// assert_eq!(e.evaluate(&[1.0, 4.0]), 1.0);
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LinearExpr {
    /// `(変数, 係数)` の列。
    pub terms: Vec<(VarId, f64)>,
    /// 定数項。
    pub constant: f64,
}

impl LinearExpr {
    /// 係数列と定数項から作る。
    pub fn from_terms(terms: impl IntoIterator<Item = (VarId, f64)>, constant: f64) -> Self {
        Self {
            terms: terms.into_iter().collect(),
            constant,
        }
    }

    /// 項 `coef · x[var]` を追加する。
    pub fn add_term(&mut self, var: VarId, coef: f64) {
        self.terms.push((var, coef));
    }

    /// 変数の値 `values`(`VarId` の添字順)を代入して評価する。
    ///
    /// # Panics
    ///
    /// `values` が式中の変数より短い場合。呼び出し側で [`crate::Model::validate`] 済みであること。
    #[must_use]
    pub fn evaluate(&self, values: &[f64]) -> f64 {
        self.terms
            .iter()
            .map(|&(var, coef)| coef * values[var.index()])
            .sum::<f64>()
            + self.constant
    }
}
