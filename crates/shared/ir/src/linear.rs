//! 疎な行の並び([`SparseRows`]、CSR)と、線形制約の表([`LinearBlock`])。
//!
//! 各行は正規形(変数 ID が狭義単調増加、係数は有限かつ 0 でない)で持つ。
//! `SparseRows` は目的項の表(`objective.rs`)でも使う。関連:`validate.rs`。

use crate::{GroupId, IrError, VarId};

/// 疎な行の並び(CSR)。行 `i` の項は `var[start[i]..start[i + 1]]` と `coef[...]`。
///
/// ```
/// use wingopt_ir::{SparseRows, VarId};
/// let mut rows = SparseRows::default();
/// rows.push_row([(VarId(2), 1.0), (VarId(0), 3.0), (VarId(2), 1.0)]);
/// assert_eq!(rows.row(0), (&[VarId(0), VarId(2)][..], &[3.0, 2.0][..]));
/// ```
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SparseRows {
    /// 各行の開始位置。長さは行数 + 1 で、先頭は 0、末尾は項の総数。
    pub start: Vec<usize>,
    /// 項の変数。
    pub var: Vec<VarId>,
    /// 項の係数。
    pub coef: Vec<f64>,
}

impl Default for SparseRows {
    fn default() -> Self {
        Self {
            start: vec![0],
            var: Vec::new(),
            coef: Vec::new(),
        }
    }
}

impl SparseRows {
    /// 行の数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.start.len().saturating_sub(1)
    }

    /// 行が無ければ `true`。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 項の総数(非ゼロ要素の数)。
    #[must_use]
    pub fn nnz(&self) -> usize {
        self.var.len()
    }

    /// 行 `i` の変数と係数。
    ///
    /// # Panics
    ///
    /// `i` が行の数以上の場合。
    #[must_use]
    pub fn row(&self, i: usize) -> (&[VarId], &[f64]) {
        let range = self.start[i]..self.start[i + 1];
        (&self.var[range.clone()], &self.coef[range])
    }

    /// 行 `i` に変数の値 `values`(`VarId` の添字順)を代入した値。
    ///
    /// # Panics
    ///
    /// `i` や変数が範囲外の場合。呼び出し側で `Model::validate` 済みであること。
    #[must_use]
    pub fn evaluate(&self, i: usize, values: &[f64]) -> f64 {
        let (vars, coefs) = self.row(i);
        vars.iter()
            .zip(coefs)
            .map(|(v, c)| c * values[v.index()])
            .sum()
    }

    /// 項の列を正規形(変数順に並べ、同じ変数の係数を足し、0 を落とす)にして行を追加する。
    pub fn push_row(&mut self, terms: impl IntoIterator<Item = (VarId, f64)>) {
        let mut terms: Vec<_> = terms.into_iter().collect();
        terms.sort_by_key(|&(v, _)| v);
        let mut merged: Vec<(VarId, f64)> = Vec::with_capacity(terms.len());
        for (var, coef) in terms {
            match merged.last_mut() {
                Some(last) if last.0 == var => last.1 += coef,
                _ => merged.push((var, coef)),
            }
        }
        for (var, coef) in merged.into_iter().filter(|&(_, c)| c != 0.0) {
            self.var.push(var);
            self.coef.push(coef);
        }
        self.start.push(self.var.len());
    }
}

/// 線形制約の表。行 `i` は `lower[i] <= Σ coef·x <= upper[i]` で、グループ `group[i]` に属する。
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LinearBlock {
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

/// 線形制約 1 行の見え方。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearRow<'a> {
    /// 項の変数。
    pub vars: &'a [VarId],
    /// 項の係数。
    pub coefs: &'a [f64],
    /// 下限。
    pub lower: f64,
    /// 上限。
    pub upper: f64,
    /// 属する制約グループ。
    pub group: GroupId,
}

impl LinearBlock {
    /// 行の数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// 行が無ければ `true`。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// 行 `i`。
    ///
    /// # Panics
    ///
    /// `i` が行の数以上の場合。
    #[must_use]
    pub fn row(&self, i: usize) -> LinearRow<'_> {
        let (vars, coefs) = self.rows.row(i);
        LinearRow {
            vars,
            coefs,
            lower: self.lower[i],
            upper: self.upper[i],
            group: self.group[i],
        }
    }

    /// 制約 `lower <= Σ terms + constant <= upper` を追加し、行の添字を返す。
    /// 定数項は上下限へ移し、項は正規形にする。
    ///
    /// # Errors
    ///
    /// 上下限・係数・定数項が NaN、`lower > upper`、または行の数が `u32` を超える場合。
    pub fn push(
        &mut self,
        group: GroupId,
        terms: impl IntoIterator<Item = (VarId, f64)>,
        constant: f64,
        lower: f64,
        upper: f64,
    ) -> Result<u32, IrError> {
        let index = u32::try_from(self.len()).map_err(|_| IrError::TooMany {
            what: "線形制約"
        })?;
        let what = || format!("線形制約 {index}");
        let terms: Vec<_> = terms.into_iter().collect();
        if !constant.is_finite() || terms.iter().any(|(_, c)| !c.is_finite()) {
            return Err(IrError::NonFinite { what: what() });
        }
        check_range(lower, upper, what)?;
        self.rows.push_row(terms);
        self.lower.push(lower - constant);
        self.upper.push(upper - constant);
        self.group.push(group);
        Ok(index)
    }
}

/// 範囲 `lower <= upper` を検査する(±∞ 可、NaN 不可)。
pub(crate) fn check_range(
    lower: f64,
    upper: f64,
    what: impl FnOnce() -> String,
) -> Result<(), IrError> {
    if lower.is_nan() || upper.is_nan() {
        return Err(IrError::NonFinite { what: what() });
    }
    if lower > upper {
        return Err(IrError::InvalidBounds {
            what: what(),
            lower,
            upper,
        });
    }
    Ok(())
}
