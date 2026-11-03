//! 線形以外の制約の表をまとめた [`GlobalConstraints`](大域制約・論理制約・スケジューリング)。
//!
//! エンジンは [`GlobalConstraints::kinds`] で、使われている制約の種類を調べて対応を照合する。
//! 表の型は種類ごとのファイルに置く。関連:`discrete.rs`、`logic.rs`、`scheduling.rs`、`lists.rs`、`validate.rs`(検査)。

mod discrete;
mod lists;
mod logic;
mod scheduling;
mod validate;

pub use discrete::{AllDifferentTable, ElementTable, TupleTable};
pub use lists::Lists;
pub use logic::{ClauseTable, IndicatorBlock, Literal};
pub use scheduling::{CumulativeTable, IntervalTable, NoOverlapTable};
pub(crate) use validate::validate_global;

use crate::{ConstraintKind, GroupId};

/// 線形以外の制約の表。どの表も空でよい。
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GlobalConstraints {
    /// `all_different`。
    pub all_different: AllDifferentTable,
    /// element。
    pub element: ElementTable,
    /// table。
    pub table: TupleTable,
    /// 節。
    pub clause: ClauseTable,
    /// 指示制約。
    pub indicator: IndicatorBlock,
    /// `no_overlap`。
    pub no_overlap: NoOverlapTable,
    /// cumulative。
    pub cumulative: CumulativeTable,
}

impl GlobalConstraints {
    /// 制約が 1 本も無ければ `true`。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.kinds().is_empty()
    }

    /// 1 本以上ある制約の種類(`ConstraintKind` の順)。
    #[must_use]
    pub fn kinds(&self) -> Vec<ConstraintKind> {
        self.groups()
            .into_iter()
            .filter(|(_, g)| !g.is_empty())
            .map(|(k, _)| k)
            .collect()
    }

    /// 種類ごとの `group[]` 列。
    #[must_use]
    pub fn groups(&self) -> [(ConstraintKind, &[GroupId]); 7] {
        [
            (ConstraintKind::AllDifferent, &self.all_different.group),
            (ConstraintKind::Element, &self.element.group),
            (ConstraintKind::Table, &self.table.group),
            (ConstraintKind::Clause, &self.clause.group),
            (ConstraintKind::Indicator, &self.indicator.group),
            (ConstraintKind::NoOverlap, &self.no_overlap.group),
            (ConstraintKind::Cumulative, &self.cumulative.group),
        ]
    }
}
