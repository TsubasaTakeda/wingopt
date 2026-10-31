//! IR の要素を指す ID 型(`u32` の newtype)。
//!
//! ID は各要素の配列の添字そのもので、[`VarId::index`] で配列の添字に変換する。
//! 関連:`model.rs`(ID が指す配列を持つ)。

/// ID 型を 1 つ定義する。4 種類の ID は振る舞いが同じなのでマクロで揃える。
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
    /// 変数の ID。`Model::variables` の添字。
    VarId
);
define_id!(
    /// 制約の ID。`Model::constraints` の添字。
    ConstraintId
);
define_id!(
    /// 制約グループの ID。`Model::groups` の添字。
    GroupId
);
define_id!(
    /// 目的項の ID。`Objective::terms` の添字。
    TermId
);
