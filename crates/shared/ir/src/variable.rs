//! 変数の表([`VarTable`])と変数の種別([`VarKind`])。列ごとの配列で持つ。
//!
//! 上下限は ±∞ を許し、NaN と `lb > ub` は [`VarTable::push`] と `Model::validate` で拒否する。
//! 変数名は任意で、`NameTable` に置く。関連:`model.rs`、`validate.rs`。

use crate::{IrError, VarId};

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

/// 変数の表。添字が `VarId`。3 つの列の長さは常に等しい。
///
/// ```
/// use wingopt_ir::{VarKind, VarTable};
/// let mut vars = VarTable::default();
/// assert!(vars.push(VarKind::Integer, 3.0, 1.0).is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct VarTable {
    /// 種別。
    pub kind: Vec<VarKind>,
    /// 下限(-∞ を含む)。
    #[cfg_attr(feature = "serde", serde(with = "crate::serde_float"))]
    pub lb: Vec<f64>,
    /// 上限(+∞ を含む)。
    #[cfg_attr(feature = "serde", serde(with = "crate::serde_float"))]
    pub ub: Vec<f64>,
}

impl VarTable {
    /// 変数の数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.kind.len()
    }

    /// 変数が無ければ `true`。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.kind.is_empty()
    }

    /// 変数を 1 つ追加する。
    ///
    /// # Errors
    ///
    /// 上下限が不正な場合(`check_bounds` を参照)、または変数の数が `u32` を超える場合。
    pub fn push(&mut self, kind: VarKind, lb: f64, ub: f64) -> Result<VarId, IrError> {
        let id = VarId::from_index(self.len()).ok_or(IrError::TooMany { what: "変数" })?;
        check_bounds(kind, lb, ub, || format!("変数 {}", id.0))?;
        self.kind.push(kind);
        self.lb.push(lb);
        self.ub.push(ub);
        Ok(id)
    }
}

/// 変数の上下限を検査する。NaN、`lb > ub`、`lb = +∞`、`ub = -∞`、0-1 変数の `[0, 1]` 外を拒否する。
///
/// # Errors
///
/// 上の条件に当てはまる場合。`what` はエラーメッセージに使う要素の名前。
pub(crate) fn check_bounds(
    kind: VarKind,
    lb: f64,
    ub: f64,
    what: impl FnOnce() -> String,
) -> Result<(), IrError> {
    if lb.is_nan() || ub.is_nan() {
        return Err(IrError::NonFinite { what: what() });
    }
    let binary_out = kind == VarKind::Binary && (lb < 0.0 || ub > 1.0);
    if lb > ub || lb == f64::INFINITY || ub == f64::NEG_INFINITY || binary_out {
        return Err(IrError::InvalidBounds {
            what: what(),
            lower: lb,
            upper: ub,
        });
    }
    Ok(())
}
