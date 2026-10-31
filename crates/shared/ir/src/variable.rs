//! 決定変数([`Variable`])と変数の種別([`VarKind`])。
//!
//! 上下限は ±∞ を許し、NaN と `lb > ub` はコンストラクタで拒否する。
//! 関連:`serde_float.rs`(±∞ の JSON 表現)。

use crate::IrError;

/// 変数の種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
pub enum VarKind {
    /// 連続変数。
    Continuous,
    /// 整数変数。
    Integer,
    /// 0-1 変数。上下限は `[0, 1]` の範囲に収める。
    Binary,
}

/// 決定変数。名前・種別・上下限を持つ。
///
/// ```
/// use wingopt_ir::{Variable, VarKind};
/// assert!(Variable::new("y", VarKind::Integer, 3.0, 1.0).is_err());
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Variable {
    name: String,
    kind: VarKind,
    #[cfg_attr(feature = "serde", serde(with = "crate::serde_float"))]
    lb: f64,
    #[cfg_attr(feature = "serde", serde(with = "crate::serde_float"))]
    ub: f64,
}

impl Variable {
    /// 変数を作る。上下限は ±∞ を許す。
    ///
    /// # Errors
    ///
    /// 上下限が NaN、`lb > ub`、`lb = +∞`、`ub = -∞`、または 0-1 変数で `[0, 1]` を外れる場合。
    pub fn new(name: impl Into<String>, kind: VarKind, lb: f64, ub: f64) -> Result<Self, IrError> {
        let var = Self {
            name: name.into(),
            kind,
            lb,
            ub,
        };
        var.validate()?;
        Ok(var)
    }

    /// 不変条件を検査する。デシリアライズした値の検査にも使う。
    ///
    /// # Errors
    ///
    /// [`Variable::new`] と同じ条件で失敗する。
    pub fn validate(&self) -> Result<(), IrError> {
        let what = format!("変数 {}", self.name);
        if self.lb.is_nan() || self.ub.is_nan() {
            return Err(IrError::NonFinite { what });
        }
        let binary_out = self.kind == VarKind::Binary && (self.lb < 0.0 || self.ub > 1.0);
        if self.lb > self.ub
            || self.lb == f64::INFINITY
            || self.ub == f64::NEG_INFINITY
            || binary_out
        {
            return Err(IrError::InvalidBounds {
                what,
                lower: self.lb,
                upper: self.ub,
            });
        }
        Ok(())
    }

    /// 変数名。
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 変数の種別。
    #[must_use]
    pub fn kind(&self) -> VarKind {
        self.kind
    }

    /// 下限(-∞ を含む)。
    #[must_use]
    pub fn lb(&self) -> f64 {
        self.lb
    }

    /// 上限(+∞ を含む)。
    #[must_use]
    pub fn ub(&self) -> f64 {
        self.ub
    }
}
