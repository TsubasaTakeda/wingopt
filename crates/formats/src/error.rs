//! ファイル形式の読み書きで起きるエラー([`FormatError`])。
//!
//! 破損データ・未知 ID・サイズ超過はすべてここで表し、panic させない。

use std::fmt;

use wingopt_ir::IrError;

/// 読み書きのエラー。
#[derive(Debug)]
pub enum FormatError {
    /// 入出力のエラー。
    Io(std::io::Error),
    /// 入力、またはセクション・列の展開後のサイズが上限を超えた。
    TooLarge {
        /// 超えた対象。
        what: &'static str,
        /// 上限のバイト数。
        limit: u64,
    },
    /// 必要なデータが途中で切れている。
    Truncated {
        /// 切れていた部分。
        what: &'static str,
    },
    /// 先頭がマジックナンバー `WOPT` ではない。
    BadMagic,
    /// 対応していないコンテナ版。
    UnsupportedContainer(u16),
    /// 理解できない必須のセクション種別。
    UnknownSectionKind(u16),
    /// 未知の符号化 ID。
    UnknownEncoding(u8),
    /// 未知の圧縮 ID。
    UnknownCompression(u8),
    /// 未知の列の前処理 ID。
    UnknownColumnCodec(u8),
    /// セクション表のチェックサムが一致しない。
    TableChecksumMismatch,
    /// セクションのチェックサムが一致しない。
    ChecksumMismatch {
        /// セクション表での添字。
        section: usize,
    },
    /// 必須のセクションが無い。
    MissingSection(&'static str),
    /// 同じ種別のセクションが 2 つある。
    DuplicateSection(u16),
    /// セクションの中身(列・値)が不正。
    Malformed {
        /// セクション名。
        section: &'static str,
        /// 理由。
        reason: String,
    },
    /// ヘッダとモデルでスキーマ版が食い違う。
    SchemaMismatch {
        /// ヘッダの版。
        header: u32,
        /// モデルの版。
        model: u32,
    },
    /// JSON の符号化・復号のエラー。
    Json(serde_json::Error),
    /// 復号したモデルが IR の不変条件を満たさない。
    Ir(IrError),
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "入出力エラー: {e}"),
            Self::TooLarge { what, limit } => {
                write!(f, "{what}がサイズ上限 {limit} バイトを超えています")
            }
            Self::Truncated { what } => write!(f, "{what} が途中で切れています"),
            Self::BadMagic => {
                f.write_str("wingopt のファイルではありません(マジックナンバー不一致)")
            }
            Self::UnsupportedContainer(v) => write!(f, "コンテナ版 {v} には対応していません"),
            Self::UnknownSectionKind(id) => write!(f, "理解できない必須のセクション種別 {id}"),
            Self::UnknownEncoding(id) => write!(f, "未知の符号化 ID {id}"),
            Self::UnknownCompression(id) => write!(f, "未知の圧縮 ID {id}"),
            Self::UnknownColumnCodec(id) => write!(f, "未知の列の前処理 ID {id}"),
            Self::TableChecksumMismatch => f.write_str("セクション表のチェックサムが一致しません"),
            Self::ChecksumMismatch { section } => {
                write!(f, "セクション {section} のチェックサムが一致しません")
            }
            Self::MissingSection(name) => write!(f, "必須のセクション {name} がありません"),
            Self::DuplicateSection(id) => write!(f, "セクション種別 {id} が重複しています"),
            Self::Malformed { section, reason } => {
                write!(f, "セクション {section} が不正です: {reason}")
            }
            Self::SchemaMismatch { header, model } => write!(
                f,
                "ヘッダのスキーマ版 {header} とモデルのスキーマ版 {model} が一致しません"
            ),
            Self::Json(e) => write!(f, "JSON エラー: {e}"),
            Self::Ir(e) => write!(f, "モデルが不正です: {e}"),
        }
    }
}

impl std::error::Error for FormatError {}

impl From<std::io::Error> for FormatError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<serde_json::Error> for FormatError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

impl From<IrError> for FormatError {
    fn from(e: IrError) -> Self {
        Self::Ir(e)
    }
}
