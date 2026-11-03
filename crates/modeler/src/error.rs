//! モデル構築のエラー([`BuildError`])。
//!
//! 関連:`builder.rs`。

use std::fmt;

use wingopt_ir::IrError;

/// モデル構築のエラー。
#[derive(Debug, Clone, PartialEq)]
pub enum BuildError {
    /// 同じ種類の要素に同じ名前が 2 回使われた。
    DuplicateName {
        /// 要素の種類(`変数`・`制約グループ`・`目的項`)。
        what: &'static str,
        /// 重複した名前。
        name: String,
    },
    /// 存在しない名前を参照した。
    UnknownName {
        /// 要素の種類。
        what: &'static str,
        /// 参照された名前。
        name: String,
    },
    /// 辞書式レベルに目的項が 1 つもない。
    EmptyLevel {
        /// レベルの添字(0 が最優先)。
        level: usize,
    },
    /// 要素の数が ID の範囲(`u32`)を超えた。
    TooMany {
        /// 要素の種類。
        what: &'static str,
    },
    /// 大域制約・論理制約の引数が不正(リテラルが 0-1 変数でない、式が整数の変数を使っていないなど)。
    InvalidArgument {
        /// 理由。
        reason: String,
    },
    /// IR の不変条件違反(上下限・係数など)。
    Ir(IrError),
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateName { what, name } => {
                write!(f, "{what} の名前 {name} が重複しています")
            }
            Self::UnknownName { what, name } => write!(f, "{what} {name} は登録されていません"),
            Self::EmptyLevel { level } => write!(f, "レベル {level} に目的項がありません"),
            Self::TooMany { what } => write!(f, "{what} の数が上限を超えました"),
            Self::InvalidArgument { reason } => write!(f, "{reason}"),
            Self::Ir(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for BuildError {}

impl From<IrError> for BuildError {
    fn from(e: IrError) -> Self {
        Self::Ir(e)
    }
}
