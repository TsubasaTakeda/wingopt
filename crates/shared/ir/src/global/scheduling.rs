//! スケジューリング:区間の表([`IntervalTable`])と、`no_overlap`([`NoOverlapTable`])・cumulative([`CumulativeTable`])。
//!
//! 区間は「開始の変数 + 長さ(整数の定数)」で、存在のリテラルが偽なら制約から外れる。終了は `開始 + 長さ`。
//! 長さ・需要・容量を変数にする形は今後の段(ADR 0024)。関連:`logic.rs`(`Literal`)、`mod.rs`。

use super::discrete::next_index;
use super::{Lists, Literal};
use crate::{GroupId, IntervalId, IrError, VarId};

/// 区間の表。添字が `IntervalId`。区間 `k` は `[start[k], start[k] + size[k])`。
///
/// ```
/// use wingopt_ir::{IntervalTable, VarId};
/// let mut t = IntervalTable::default();
/// assert!(t.push(VarId(0), -1.0, None).is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct IntervalTable {
    /// 開始の変数(整数)。
    pub start: Vec<VarId>,
    /// 長さ(0 以上の整数)。
    pub size: Vec<f64>,
    /// 存在のリテラル(`None` なら常に存在する)。
    pub presence: Vec<Option<Literal>>,
}

impl IntervalTable {
    /// 区間の数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.start.len()
    }

    /// 区間が無ければ `true`。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.start.is_empty()
    }

    /// 区間を追加する。
    ///
    /// # Errors
    ///
    /// 長さが 0 以上の整数でない、または区間の数が `u32` を超える場合。
    pub fn push(
        &mut self,
        start: VarId,
        size: f64,
        presence: Option<Literal>,
    ) -> Result<IntervalId, IrError> {
        let id = IntervalId::from_index(self.len()).ok_or(IrError::TooMany { what: "区間" })?;
        check_nonnegative_integer(size, || format!("区間 {} の長さ", id.0))?;
        self.start.push(start);
        self.size.push(size);
        self.presence.push(presence);
        Ok(id)
    }

    /// 区間 `k` が、変数の値 `values` で存在するか。
    ///
    /// # Panics
    ///
    /// `k` や変数が範囲外の場合。
    #[must_use]
    pub fn present(&self, k: IntervalId, values: &[f64]) -> bool {
        self.presence[k.index()].is_none_or(|l| l.holds(values))
    }
}

/// `no_overlap` の表。制約 `i` は「`intervals.get(i)` の存在する区間どうしが重ならない」(長さ 0 の区間はどれとも重ならない)。
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NoOverlapTable {
    /// 区間の並び。
    pub intervals: Lists<IntervalId>,
    /// 属する制約グループ。
    pub group: Vec<GroupId>,
}

impl NoOverlapTable {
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
        intervals: impl IntoIterator<Item = IntervalId>,
    ) -> Result<u32, IrError> {
        let index = next_index(self.len(), "no_overlap")?;
        self.intervals.push(intervals);
        self.group.push(group);
        Ok(index)
    }
}

/// cumulative の表。制約 `i` は「各時刻で、その時刻を含む存在する区間の需要の和が `capacity[i]` 以下」。
///
/// 需要は `demand` に `intervals.items` と同じ並びで置く(0 以上の整数)。
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CumulativeTable {
    /// 区間の並び。
    pub intervals: Lists<IntervalId>,
    /// 区間ごとの需要。
    pub demand: Vec<f64>,
    /// 容量(0 以上の整数)。
    pub capacity: Vec<f64>,
    /// 属する制約グループ。
    pub group: Vec<GroupId>,
}

impl CumulativeTable {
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

    /// 制約 `i` の `(区間, 需要)` の並び。
    ///
    /// # Panics
    ///
    /// `i` が制約の数以上の場合。
    pub fn tasks(&self, i: usize) -> impl Iterator<Item = (IntervalId, f64)> + '_ {
        let range = self.intervals.start[i]..self.intervals.start[i + 1];
        let ids = self.intervals.items[range.clone()].iter().copied();
        ids.zip(self.demand[range].iter().copied())
    }

    /// 制約を追加し、添字を返す。
    ///
    /// # Errors
    ///
    /// 需要か容量が 0 以上の整数でない、または制約の数が `u32` を超える場合。
    pub fn push(
        &mut self,
        group: GroupId,
        tasks: impl IntoIterator<Item = (IntervalId, f64)>,
        capacity: f64,
    ) -> Result<u32, IrError> {
        let index = next_index(self.len(), "cumulative")?;
        let tasks: Vec<_> = tasks.into_iter().collect();
        for &(_, d) in &tasks {
            check_nonnegative_integer(d, || format!("cumulative {index} の需要"))?;
        }
        check_nonnegative_integer(capacity, || format!("cumulative {index} の容量"))?;
        self.intervals.push(tasks.iter().map(|&(k, _)| k));
        self.demand.extend(tasks.iter().map(|&(_, d)| d));
        self.capacity.push(capacity);
        self.group.push(group);
        Ok(index)
    }
}

/// 0 以上の有限な整数か。
pub(crate) fn check_nonnegative_integer(
    value: f64,
    what: impl FnOnce() -> String,
) -> Result<(), IrError> {
    if value.is_finite() && value >= 0.0 && value.fract() == 0.0 {
        Ok(())
    } else {
        Err(IrError::Malformed {
            what: format!("{} が 0 以上の整数ではありません: {value}", what()),
        })
    }
}
