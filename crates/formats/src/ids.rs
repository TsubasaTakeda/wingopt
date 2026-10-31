//! コンテナで使う ID の一覧(セクション種別・符号化 ID・圧縮 ID)。ID の定義はここだけに置く。
//!
//! 未知の ID は [`FormatError`] で明示的に拒否する。ID を追加したら
//! `docs/book/src/ir/container.md` の ID 一覧も更新する。関連:`container.rs`。

use crate::FormatError;

/// セクションの種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionKind {
    /// モデル本体(`wingopt_ir::Model`)。
    Model = 1,
}

/// セクションの符号化方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodingId {
    /// JSON(UTF-8)。
    Json = 1,
}

/// セクションの圧縮方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionId {
    /// 無圧縮。
    None = 0,
}

impl SectionKind {
    /// 数値からの変換。
    ///
    /// # Errors
    ///
    /// 未知の ID の場合。
    pub fn from_u16(id: u16) -> Result<Self, FormatError> {
        match id {
            1 => Ok(Self::Model),
            _ => Err(FormatError::UnknownSectionKind(id)),
        }
    }

    /// 表示用の名前。
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Model => "model",
        }
    }
}

impl EncodingId {
    /// 数値からの変換。
    ///
    /// # Errors
    ///
    /// 未知の ID の場合。
    pub fn from_u8(id: u8) -> Result<Self, FormatError> {
        match id {
            1 => Ok(Self::Json),
            _ => Err(FormatError::UnknownEncoding(id)),
        }
    }

    /// 表示用の名前。
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Json => "json",
        }
    }
}

impl CompressionId {
    /// 数値からの変換。
    ///
    /// # Errors
    ///
    /// 未知の ID の場合。
    pub fn from_u8(id: u8) -> Result<Self, FormatError> {
        match id {
            0 => Ok(Self::None),
            _ => Err(FormatError::UnknownCompression(id)),
        }
    }

    /// 表示用の名前。
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
        }
    }
}
