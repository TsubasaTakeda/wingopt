//! IR の要素を指す ID 型(`u32` の newtype)と、制約の参照 [`ConstraintRef`]。
//!
//! ID は各要素の配列の添字そのもので、[`VarId::index`] で配列の添字に変換する。
//! 関連:`model.rs`(ID が指す表を持つ)。

/// ID 型を 1 つ定義する。ID は振る舞いが同じなのでマクロで揃える。
macro_rules! define_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[cfg_attr(
            feature = "serde",
            derive(serde::Serialize, serde::Deserialize),
            serde(transparent)
        )]
        pub struct $name(pub u32);

        impl $name {
            /// 配列の添字に変換する。
            #[must_use]
            pub fn index(self) -> usize {
                self.0 as usize
            }

            /// 配列の添字から ID を作る。`u32` に収まらない場合は `None`。
            #[must_use]
            pub fn from_index(index: usize) -> Option<Self> {
                u32::try_from(index).ok().map(Self)
            }
        }
    };
}

define_id!(
    /// 変数の ID。`VarTable` の添字。
    VarId
);
define_id!(
    /// 制約グループの ID。`GroupTable` の添字。
    GroupId
);
define_id!(
    /// 目的項の ID。`TermTable` の添字。
    TermId
);
define_id!(
    /// 区間の ID。`IntervalTable` の添字。
    IntervalId
);

/// 制約の種類。種類ごとに表があり、添字はその表の中で振る。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
#[non_exhaustive]
pub enum ConstraintKind {
    /// 線形制約(`LinearBlock`)。
    Linear,
    /// 全て異なる値(`AllDifferentTable`)。
    AllDifferent,
    /// 配列の要素(`ElementTable`)。
    Element,
    /// 許す値の組(`TupleTable`)。
    Table,
    /// 節(`ClauseTable`)。
    Clause,
    /// 指示制約(`IndicatorBlock`)。
    Indicator,
    /// 区間が重ならない(`NoOverlapTable`)。
    NoOverlap,
    /// 区間の需要の和が容量以下(`CumulativeTable`)。
    Cumulative,
}

/// 制約の参照(種類と、その種類の表の中の添字)。
///
/// ```
/// use wingopt_ir::{ConstraintKind, ConstraintRef};
/// let c = ConstraintRef::linear(3);
/// assert_eq!(c.kind, ConstraintKind::Linear);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ConstraintRef {
    /// 制約の種類。
    pub kind: ConstraintKind,
    /// その種類の表の中の添字。
    pub index: u32,
}

impl ConstraintRef {
    /// 線形制約 `index` 行目への参照。
    #[must_use]
    pub fn linear(index: u32) -> Self {
        Self {
            kind: ConstraintKind::Linear,
            index,
        }
    }

    /// 種類 `kind` の表の `index` 行目への参照。
    #[must_use]
    pub fn new(kind: ConstraintKind, index: u32) -> Self {
        Self { kind, index }
    }
}
