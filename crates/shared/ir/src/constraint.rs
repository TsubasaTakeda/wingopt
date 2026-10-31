//! 制約([`Constraint`]、[`LinearConstraint`])と制約グループ([`ConstraintGroup`])。
//!
//! 全制約はいずれかのグループに属する。無効グループ(`active = false`)も IR に残し、
//! ソルバーは無視し、検証器は評価する。関連:`expr.rs`、`model.rs`。

use crate::{GroupId, IrError, LinearExpr};

/// 制約。将来の高水準制約のために `#[non_exhaustive]` とする。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
#[non_exhaustive]
pub enum Constraint {
    /// 線形の範囲制約。
    Linear(LinearConstraint),
}

impl Constraint {
    /// 属する制約グループ。
    #[must_use]
    pub fn group(&self) -> GroupId {
        match self {
            Self::Linear(c) => c.group(),
        }
    }
}

/// 線形の範囲制約 `lower <= expr <= upper`。等式は `lower == upper` で表す。
///
/// ```
/// use wingopt_ir::{GroupId, LinearConstraint, LinearExpr, VarId};
/// let expr = LinearExpr::from_terms([(VarId(0), 1.0)], 0.0);
/// assert!(LinearConstraint::new(GroupId(0), expr, f64::NEG_INFINITY, 5.0).is_ok());
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LinearConstraint {
    group: GroupId,
    expr: LinearExpr,
    #[cfg_attr(feature = "serde", serde(with = "crate::serde_float"))]
    lower: f64,
    #[cfg_attr(feature = "serde", serde(with = "crate::serde_float"))]
    upper: f64,
}

impl LinearConstraint {
    /// 範囲制約を作る。上下限は ±∞ を許す。
    ///
    /// # Errors
    ///
    /// 上下限が NaN、`lower > upper`、または係数・定数項が有限でない場合。
    pub fn new(group: GroupId, expr: LinearExpr, lower: f64, upper: f64) -> Result<Self, IrError> {
        let c = Self {
            group,
            expr,
            lower,
            upper,
        };
        c.validate()?;
        Ok(c)
    }

    /// 不変条件を検査する。デシリアライズした値の検査にも使う。
    ///
    /// # Errors
    ///
    /// [`LinearConstraint::new`] と同じ条件で失敗する。
    pub fn validate(&self) -> Result<(), IrError> {
        let what = format!("グループ {} の線形制約", self.group.0);
        let coefs_finite = self.expr.terms.iter().all(|(_, c)| c.is_finite());
        if self.lower.is_nan()
            || self.upper.is_nan()
            || !coefs_finite
            || !self.expr.constant.is_finite()
        {
            return Err(IrError::NonFinite { what });
        }
        if self.lower > self.upper {
            return Err(IrError::InvalidBounds {
                what,
                lower: self.lower,
                upper: self.upper,
            });
        }
        Ok(())
    }

    /// 属する制約グループ。
    #[must_use]
    pub fn group(&self) -> GroupId {
        self.group
    }

    /// 左辺の線形式。
    #[must_use]
    pub fn expr(&self) -> &LinearExpr {
        &self.expr
    }

    /// 下限(-∞ を含む)。
    #[must_use]
    pub fn lower(&self) -> f64 {
        self.lower
    }

    /// 上限(+∞ を含む)。
    #[must_use]
    pub fn upper(&self) -> f64 {
        self.upper
    }
}

/// 制約グループ。定式化の `@constraint` 1 つに対応し、グループ単位で有効・無効を切り替える。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ConstraintGroup {
    /// グループ名(モデル内で一意)。
    pub name: String,
    /// `false` ならソルバーは無視する(検証器は評価する)。
    pub active: bool,
}
