//! 論理制約:リテラル([`Literal`])・節([`ClauseTable`])・指示制約([`IndicatorBlock`])。
//!
//! リテラルの変数は 0-1 変数だけ(検査は `validate.rs`)。b ⇔ 制約は、指示制約 2 本(b ⇒ 制約、¬b ⇒ 否定)で書く。
//! 関連:`lists.rs`、`linear.rs`(指示制約の行も `SparseRows` で持つ)、`mod.rs`。

use super::Lists;
use super::discrete::next_index;
use crate::linear::check_range;
use crate::{GroupId, IrError, SparseRows, VarId};

/// 0-1 変数か、その否定。`negated` なら `var = 0` のとき真。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Literal {
    /// 0-1 変数。
    pub var: VarId,
    /// 否定か。
    pub negated: bool,
}

impl Literal {
    /// `var = 1` のとき真のリテラル。
    #[must_use]
    pub fn positive(var: VarId) -> Self {
        Self {
            var,
            negated: false,
        }
    }

    /// `var = 0` のとき真のリテラル。
    #[must_use]
    pub fn negative(var: VarId) -> Self {
        Self { var, negated: true }
    }

    /// 変数の値 `values`(`VarId` の添字順)で真か(0-1 変数の値は 0.5 を境に読む)。
    ///
    /// # Panics
    ///
    /// 変数が範囲外の場合。
    #[must_use]
    pub fn holds(self, values: &[f64]) -> bool {
        (values[self.var.index()] > 0.5) != self.negated
    }
}

impl std::ops::Not for Literal {
    type Output = Self;

    /// 否定したリテラル。
    fn not(self) -> Self {
        Self {
            var: self.var,
            negated: !self.negated,
        }
    }
}

/// 節の表。制約 `i` は「`literals.get(i)` のどれか 1 つ以上が真」(空の節は満たせない)。
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ClauseTable {
    /// リテラルの並び。
    pub literals: Lists<Literal>,
    /// 属する制約グループ。
    pub group: Vec<GroupId>,
}

impl ClauseTable {
    /// 制約の数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.group.len()
    }

    /// 制約が無ければ `true`。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.group.is_empty()
    }

    /// 節を追加し、添字を返す。
    ///
    /// # Errors
    ///
    /// 制約の数が `u32` を超える場合。
    pub fn push(
        &mut self,
        group: GroupId,
        literals: impl IntoIterator<Item = Literal>,
    ) -> Result<u32, IrError> {
        let index = next_index(self.len(), "節")?;
        self.literals.push(literals);
        self.group.push(group);
        Ok(index)
    }
}

/// 指示制約の表。行 `i` は「`literal[i]` が真なら `lower[i] <= Σ coef·x <= upper[i]`」。
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct IndicatorBlock {
    /// 条件のリテラル。
    pub literal: Vec<Literal>,
    /// 左辺の係数(CSR)。定数項は持たない。
    pub rows: SparseRows,
    /// 下限(-∞ を含む)。
    #[cfg_attr(feature = "serde", serde(with = "crate::serde_float"))]
    pub lower: Vec<f64>,
    /// 上限(+∞ を含む)。
    #[cfg_attr(feature = "serde", serde(with = "crate::serde_float"))]
    pub upper: Vec<f64>,
    /// 属する制約グループ。
    pub group: Vec<GroupId>,
}

impl IndicatorBlock {
    /// 行の数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.group.len()
    }

    /// 行が無ければ `true`。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.group.is_empty()
    }

    /// 「`literal` が真なら `lower <= Σ terms + constant <= upper`」を追加し、行の添字を返す。
    /// 定数項は上下限へ移し、項は正規形にする。
    ///
    /// # Errors
    ///
    /// 上下限・係数・定数項が NaN、`lower > upper`、または行の数が `u32` を超える場合。
    pub fn push(
        &mut self,
        group: GroupId,
        literal: Literal,
        terms: impl IntoIterator<Item = (VarId, f64)>,
        constant: f64,
        lower: f64,
        upper: f64,
    ) -> Result<u32, IrError> {
        let index = next_index(self.len(), "指示制約")?;
        let what = || format!("指示制約 {index}");
        let terms: Vec<_> = terms.into_iter().collect();
        if !constant.is_finite() || terms.iter().any(|(_, c)| !c.is_finite()) {
            return Err(IrError::NonFinite { what: what() });
        }
        check_range(lower, upper, what)?;
        self.literal.push(literal);
        self.rows.push_row(terms);
        self.lower.push(lower - constant);
        self.upper.push(upper - constant);
        self.group.push(group);
        Ok(index)
    }
}
