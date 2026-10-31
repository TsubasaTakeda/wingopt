//! ネイティブ形式 `.wopt` のコンテナ(ヘッダ+セクション表+セクション)の読み書き。
//!
//! バイト配置は `docs/book/src/ir/container.md` に図で示す。数値はすべてリトルエンディアン。
//! 関連:`ids.rs`(ID の一覧)、`crc32.rs`(チェックサム)、`limits.rs`(サイズ上限)。

use std::io::{Read, Write};

use wingopt_ir::Model;

use crate::limits::{ReadLimits, read_all};
use crate::{CompressionId, EncodingId, FormatError, SectionKind, crc32};

/// 先頭のマジックナンバー。
pub const MAGIC: [u8; 4] = *b"WOPT";
/// このクレートが書き出すコンテナ版。
pub const CONTAINER_VERSION: u16 = 1;
const HEADER_LEN: usize = 24;
const ENTRY_LEN: usize = 24;

/// コンテナのヘッダ(先頭 24 バイト)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// コンテナ版。
    pub container_version: u16,
    /// 中身の IR スキーマ版。
    pub schema_version: u32,
    /// セクション表の要素数。
    pub section_count: u32,
    /// セクション表の位置(ファイル先頭からのバイト数)。
    pub table_offset: u64,
}

/// セクション表の 1 要素(24 バイト)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionEntry {
    /// セクションの種別。
    pub kind: SectionKind,
    /// 符号化方式。
    pub encoding: EncodingId,
    /// 圧縮方式。
    pub compression: CompressionId,
    /// 格納されたバイト列の CRC32。
    pub checksum: u32,
    /// セクションの位置(ファイル先頭からのバイト数)。
    pub offset: u64,
    /// セクションのバイト数。
    pub size: u64,
}

/// コンテナの構造(`wingopt ir info` が表示する)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerInfo {
    /// ヘッダ。
    pub header: Header,
    /// セクション表。
    pub sections: Vec<SectionEntry>,
}

/// モデルをネイティブ形式で書き出す。モデルは JSON・無圧縮の 1 セクションに入れる。
///
/// # Errors
///
/// 符号化か書き込みに失敗した場合。
pub fn write_native(model: &Model, mut writer: impl Write) -> Result<(), FormatError> {
    let payload = serde_json::to_vec(model)?;
    let table_offset = HEADER_LEN as u64;
    let payload_offset = table_offset + ENTRY_LEN as u64;

    let mut out = Vec::with_capacity(HEADER_LEN + ENTRY_LEN + payload.len());
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&CONTAINER_VERSION.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // 予約
    out.extend_from_slice(&model.schema_version.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&table_offset.to_le_bytes());

    out.extend_from_slice(&(SectionKind::Model as u16).to_le_bytes());
    out.push(EncodingId::Json as u8);
    out.push(CompressionId::None as u8);
    out.extend_from_slice(&crc32(&payload).to_le_bytes());
    out.extend_from_slice(&payload_offset.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u64).to_le_bytes());

    out.extend_from_slice(&payload);
    writer.write_all(&out)?;
    Ok(())
}

/// ヘッダとセクション表だけを読む(チェックサムとモデルは検査しない)。
///
/// # Errors
///
/// サイズ上限超過・マジックナンバー不一致・未対応のコンテナ版・未知の ID・データの欠けの場合。
pub fn inspect_native(reader: impl Read, limits: ReadLimits) -> Result<ContainerInfo, FormatError> {
    parse(&read_all(reader, limits)?)
}

/// ネイティブ形式からモデルを読み、チェックサムと [`Model::validate`] で検査して返す。
///
/// # Errors
///
/// [`inspect_native`] の条件に加え、チェックサム不一致・モデルのセクション数の誤り・
/// スキーマ版の食い違い・JSON の誤り・モデルの不変条件違反の場合。
pub fn read_native(reader: impl Read, limits: ReadLimits) -> Result<Model, FormatError> {
    let bytes = read_all(reader, limits)?;
    let info = parse(&bytes)?;
    let models: Vec<_> = (info.sections.iter().enumerate())
        .filter(|(_, s)| s.kind == SectionKind::Model)
        .collect();
    let [(index, entry)] = models.as_slice() else {
        return Err(FormatError::ModelSectionCount(models.len()));
    };
    let payload = slice(&bytes, entry.offset, entry.size, "セクション")?;
    if crc32(payload) != entry.checksum {
        return Err(FormatError::ChecksumMismatch { section: *index });
    }
    // 符号化 ID と圧縮 ID は parse で既知のものだけに絞られている(今は JSON・無圧縮のみ)
    let model: Model = match (entry.encoding, entry.compression) {
        (EncodingId::Json, CompressionId::None) => serde_json::from_slice(payload)?,
    };
    if model.schema_version != info.header.schema_version {
        return Err(FormatError::SchemaMismatch {
            header: info.header.schema_version,
            model: model.schema_version,
        });
    }
    model.validate()?;
    Ok(model)
}

fn parse(bytes: &[u8]) -> Result<ContainerInfo, FormatError> {
    let h = slice(bytes, 0, HEADER_LEN as u64, "ヘッダ")?;
    if h[0..4] != MAGIC {
        return Err(FormatError::BadMagic);
    }
    let header = Header {
        container_version: u16::from_le_bytes([h[4], h[5]]),
        schema_version: u32::from_le_bytes([h[8], h[9], h[10], h[11]]),
        section_count: u32::from_le_bytes([h[12], h[13], h[14], h[15]]),
        table_offset: u64_at(h, 16),
    };
    if header.container_version != CONTAINER_VERSION {
        return Err(FormatError::UnsupportedContainer(header.container_version));
    }
    let table_len = u64::from(header.section_count) * ENTRY_LEN as u64;
    let table = slice(bytes, header.table_offset, table_len, "セクション表")?;
    let sections = table
        .as_chunks::<ENTRY_LEN>()
        .0
        .iter()
        .map(parse_entry)
        .collect::<Result<_, _>>()?;
    Ok(ContainerInfo { header, sections })
}

fn parse_entry(e: &[u8; ENTRY_LEN]) -> Result<SectionEntry, FormatError> {
    Ok(SectionEntry {
        kind: SectionKind::from_u16(u16::from_le_bytes([e[0], e[1]]))?,
        encoding: EncodingId::from_u8(e[2])?,
        compression: CompressionId::from_u8(e[3])?,
        checksum: u32::from_le_bytes([e[4], e[5], e[6], e[7]]),
        offset: u64_at(e, 8),
        size: u64_at(e, 16),
    })
}

/// `bytes[offset..offset + len]` を返す。範囲外なら `Truncated`。
fn slice<'a>(
    bytes: &'a [u8],
    offset: u64,
    len: u64,
    what: &'static str,
) -> Result<&'a [u8], FormatError> {
    let truncated = FormatError::Truncated { what };
    let Some(end) = offset.checked_add(len) else {
        return Err(truncated);
    };
    let (Ok(start), Ok(end)) = (usize::try_from(offset), usize::try_from(end)) else {
        return Err(truncated);
    };
    bytes.get(start..end).ok_or(truncated)
}

/// 長さが確定したスライスの `at` から 8 バイトを読む。
fn u64_at(b: &[u8], at: usize) -> u64 {
    let mut buf = [0u8; 8];
    buf.copy_from_slice(&b[at..at + 8]);
    u64::from_le_bytes(buf)
}
