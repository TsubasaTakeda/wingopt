//! 整数の値どうしの関係を表す大域制約の表:`all_different`([`AllDifferentTable`])・element([`ElementTable`])・
//! table([`TupleTable`])。
//!
//! 変数は整数(`integer` か `binary`)だけで、その検査は `validate.rs` が行う。関連:`lists.rs`、`mod.rs`。

use super::Lists;
use crate::{GroupId, IrError, VarId};

/// `all_different` の表。制約 `i` は「`vars.get(i)` の変数が全て異なる値を取る」。
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct AllDifferentTable {
    /// 変数の並び。
    pub vars: Lists<VarId>,
    /// 属する制約グループ。
    pub group: Vec<GroupId>,
}

impl AllDifferentTable {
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

    /// 制約を追加し、添字を返す。
    ///
    /// # Errors
    ///
    /// 制約の数が `u32` を超える場合。
    pub fn push(
        &mut self,
        group: GroupId,
        vars: impl IntoIterator<Item = VarId>,
    ) -> Result<u32, IrError> {
        let index = next_index(self.len(), "all_different")?;
        self.vars.push(vars);
        self.group.push(group);
        Ok(index)
    }
}

/// element の表。制約 `i` は `result[i] = array.get(i)[index[i]]`(添字は 0 始まり)。
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ElementTable {
    /// 添字の変数。
    pub index: Vec<VarId>,
    /// 結果の変数。
    pub result: Vec<VarId>,
    /// 配列(変数の並び)。
    pub array: Lists<VarId>,
    /// 属する制約グループ。
    pub group: Vec<GroupId>,
}

impl ElementTable {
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

    /// 制約 `result = array[index]` を追加し、添字を返す。
    ///
    /// # Errors
    ///
    /// 制約の数が `u32` を超える場合。
    pub fn push(
        &mut self,
        group: GroupId,
        index: VarId,
        array: impl IntoIterator<Item = VarId>,
        result: VarId,
    ) -> Result<u32, IrError> {
        let i = next_index(self.len(), "element")?;
        self.index.push(index);
        self.result.push(result);
        self.array.push(array);
        self.group.push(group);
        Ok(i)
    }
}

/// table の表。制約 `i` は「`vars.get(i)` の値の組が、許す組のどれかに一致する」。
///
/// 許す組は `tuples.get(i)` に行優先で平らに並べる(長さは変数の数の倍数)。値は整数の `f64`。
///
/// ```
/// use wingopt_ir::{GroupId, TupleTable, VarId};
/// let mut t = TupleTable::default();
/// t.push(GroupId(0), [VarId(0), VarId(1)], [[0.0, 1.0], [1.0, 0.0]]).unwrap();
/// assert_eq!(t.tuple_count(0), 2);
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TupleTable {
    /// 変数の並び。
    pub vars: Lists<VarId>,
    /// 許す組(平らに並べた値)。
    pub tuples: Lists<f64>,
    /// 属する制約グループ。
    pub group: Vec<GroupId>,
}

impl TupleTable {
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

    /// 制約 `i` の許す組の数。
    ///
    /// # Panics
    ///
    /// `i` が制約の数以上の場合。
    #[must_use]
    pub fn tuple_count(&self, i: usize) -> usize {
        let arity = self.vars.get(i).len();
        self.tuples.get(i).len().checked_div(arity).unwrap_or(0)
    }

    /// 制約 `i` の許す組(1 つ 1 つが変数の数の長さ)。
    ///
    /// # Panics
    ///
    /// `i` が制約の数以上の場合。
    pub fn tuples_of(&self, i: usize) -> impl Iterator<Item = &[f64]> {
        let arity = self.vars.get(i).len().max(1);
        self.tuples.get(i).chunks_exact(arity)
    }

    /// 制約を追加し、添字を返す。
    ///
    /// # Errors
    ///
    /// 変数が無い、組の長さが変数の数と違う、値が整数でない、または制約の数が `u32` を超える場合。
    pub fn push<T: AsRef<[f64]>>(
        &mut self,
        group: GroupId,
        vars: impl IntoIterator<Item = VarId>,
        tuples: impl IntoIterator<Item = T>,
    ) -> Result<u32, IrError> {
        let index = next_index(self.len(), "table")?;
        let vars: Vec<_> = vars.into_iter().collect();
        let mut flat = Vec::new();
        for tuple in tuples {
            flat.extend_from_slice(tuple.as_ref());
            if tuple.as_ref().len() != vars.len() {
                return Err(IrError::Malformed {
                    what: format!(
                        "table {index} の組の長さが変数の数 {} と違います",
                        vars.len()
                    ),
                });
            }
        }
        check_tuples(index as usize, vars.len(), &flat)?;
        self.vars.push(vars);
        self.tuples.push(flat);
        self.group.push(group);
        Ok(index)
    }
}

/// table 1 本の組の検査:変数がある・長さが変数の数の倍数・値が整数。
pub(crate) fn check_tuples(index: usize, arity: usize, flat: &[f64]) -> Result<(), IrError> {
    if arity == 0 {
        return Err(IrError::Malformed {
            what: format!("table {index} に変数がありません"),
        });
    }
    if !flat.len().is_multiple_of(arity) {
        return Err(IrError::Malformed {
            what: format!("table {index} の組の値の数が変数の数 {arity} の倍数ではありません"),
        });
    }
    if flat.iter().any(|v| !v.is_finite() || v.fract() != 0.0) {
        return Err(IrError::Malformed {
            what: format!("table {index} の組に整数でない値があります"),
        });
    }
    Ok(())
}

/// 表に 1 本足すときの添字(`u32` に収まらなければエラー)。
pub(crate) fn next_index(len: usize, what: &'static str) -> Result<u32, IrError> {
    u32::try_from(len).map_err(|_| IrError::TooMany { what })
}
