//! 設定エラー([`ConfigError`])と非対応エラー([`Unsupported`])。
//!
//! どちらも求解を始める前に返す。関連:`registry.rs`、`capability.rs`。

use std::fmt;

/// 設定(パラメータ・求解オプション)の誤り。
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigError {
    /// レジストリに無いパラメータ。
    UnknownParam(String),
    /// 同じ ID のパラメータが 2 回宣言された。
    DuplicateParam(&'static str),
    /// 値の型がパラメータの型と合わない。
    TypeMismatch {
        /// パラメータ ID。
        id: String,
        /// 期待する型。
        expected: &'static str,
        /// 渡された型。
        found: &'static str,
    },
    /// 値が範囲外、または選択肢に無い。
    OutOfRange {
        /// パラメータ ID。
        id: String,
        /// 渡された値。
        value: String,
        /// 許される範囲。
        range: String,
    },
    /// 求解オプションの誤り(例:スレッド数 0)。
    InvalidOption(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownParam(id) => write!(f, "未知のパラメータ {id}"),
            Self::DuplicateParam(id) => write!(f, "パラメータ {id} が重複して宣言されています"),
            Self::TypeMismatch {
                id,
                expected,
                found,
            } => write!(
                f,
                "パラメータ {id} は {expected} 型です({found} が渡されました)"
            ),
            Self::OutOfRange { id, value, range } => {
                write!(f, "パラメータ {id} の値 {value} は範囲 {range} の外です")
            }
            Self::InvalidOption(msg) => write!(f, "求解オプションの誤り: {msg}"),
        }
    }
}

impl std::error::Error for ConfigError {}

/// エンジンがモデルの要素に対応していない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsupported {
    /// 対応していない要素(例:`整数変数`)。
    pub feature: &'static str,
}

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "このエンジンは {} に対応していません", self.feature)
    }
}

impl std::error::Error for Unsupported {}
