//! IR の不変条件違反を表すエラー型。
//!
//! 各型のコンストラクタと [`crate::Model::validate`] が返す。

use std::fmt;

/// IR の不変条件違反。
#[derive(Debug, Clone, PartialEq)]
pub enum IrError {
    /// 数値が NaN、または有限であるべき場所で無限大だった。
    NonFinite {
        /// 問題のある値の場所(例:`variable x の係数`)。
        what: String,
    },
    /// 下限が上限を超えている。
    InvalidBounds {
        /// 問題のある要素の名前。
        what: String,
        /// 下限。
        lower: f64,
        /// 上限。
        upper: f64,
    },
    /// 存在しない ID を参照している。
    UnknownId {
        /// 参照している場所。
        what: String,
        /// 参照された添字。
        index: u32,
    },
    /// 辞書式目的のレベルに目的項が 1 つもない。
    EmptyLevel {
        /// レベルの添字(0 が最優先)。
        level: usize,
    },
    /// スキーマ版が対応外。
    UnsupportedSchema {
        /// ファイル等に記録されていた版。
        found: u32,
    },
}

impl fmt::Display for IrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite { what } => write!(f, "{what} が有限の数ではありません"),
            Self::InvalidBounds { what, lower, upper } => {
                write!(f, "{what} の下限 {lower} が上限 {upper} を超えています")
            }
            Self::UnknownId { what, index } => {
                write!(f, "{what} が存在しない ID {index} を参照しています")
            }
            Self::EmptyLevel { level } => write!(f, "レベル {level} に目的項がありません"),
            Self::UnsupportedSchema { found } => write!(
                f,
                "IR スキーマ版 {found} には対応していません(対応版: {})",
                crate::SCHEMA_VERSION
            ),
        }
    }
}

impl std::error::Error for IrError {}
