//! ネイティブ形式 `.wopt` のコンテナ v2(ヘッダ+セクション群+末尾のセクション表)の読み書き。
//!
//! バイト配置は `docs/book/src/ir/container.md`。数値はリトルエンディアン、セクションは 8 バイト境界。
//! コンテナ版 1 のファイルは `v1.rs` で読む。関連:`sections/`、`ids.rs`、`crc32.rs`、`limits.rs`。

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::io::{Read, Write};

use wingopt_ir::Model;

use crate::columnar::Reader;
use crate::limits::read_all;
use crate::{
    CompressionId, EncodingId, FLAG_REQUIRED, FormatError, ReadLimits, SectionKind, crc32,
    sections, v1,
};

/// 先頭のマジックナンバー。
pub const MAGIC: [u8; 4] = *b"WOPT";
/// このクレートが書き出すコンテナ版。
pub const CONTAINER_VERSION: u16 = 2;
const HEADER_LEN: usize = 32;
const ENTRY_LEN: usize = 40;

/// コンテナのヘッダ。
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
    /// セクション表の CRC32(コンテナ版 1 では 0)。
    pub table_checksum: u32,
}

/// セクション表の 1 要素。未知の種別も読み飛ばせるよう、ID は数値のまま持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionEntry {
    /// セクション種別の番号。
    pub kind: u16,
    /// 符号化 ID。
    pub encoding: u8,
    /// 圧縮 ID。
    pub compression: u8,
    /// フラグ(`FLAG_REQUIRED` など)。
    pub flags: u32,
    /// 位置(ファイル先頭からのバイト数)。
    pub offset: u64,
    /// 格納サイズ(圧縮後)。
    pub stored_size: u64,
    /// 展開後のサイズ。
    pub raw_size: u64,
    /// 格納されたバイト列の CRC32。
    pub checksum: u32,
}

impl SectionEntry {
    /// 理解できない読み手はエラーにすべきセクションなら `true`。
    #[must_use]
    pub fn required(&self) -> bool {
        self.flags & FLAG_REQUIRED != 0
    }
}

/// コンテナの構造(`wingopt ir info` が表示する)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerInfo {
    /// ヘッダ。
    pub header: Header,
    /// セクション表。
    pub sections: Vec<SectionEntry>,
}

/// 書き出しの設定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteOptions {
    /// セクションの符号化(既定は `Columnar`。`Json` はデバッグ用)。
    pub encoding: EncodingId,
}

impl Default for WriteOptions {
    fn default() -> Self {
        Self {
            encoding: EncodingId::Columnar,
        }
    }
}

/// モデルを既定の設定(列指向・無圧縮)で書き出す。
///
/// # Errors
///
/// 符号化か書き込みに失敗した場合。
pub fn write_native(model: &Model, writer: impl Write) -> Result<(), FormatError> {
    write_native_with(model, writer, WriteOptions::default())
}

/// モデルを設定 `options` で書き出す。セクションを先頭から順に書き、最後にセクション表を書く。
///
/// # Errors
///
/// 符号化か書き込みに失敗した場合。
pub fn write_native_with(
    model: &Model,
    mut writer: impl Write,
    options: WriteOptions,
) -> Result<(), FormatError> {
    let mut out = vec![0u8; HEADER_LEN];
    let mut table = Vec::new();
    let encoded = sections::encode(model, options.encoding)?;
    for (kind, raw) in &encoded {
        // 圧縮は今は無圧縮だけ。方式を足したらここで選ぶ(ADR 0009)
        let stored = raw;
        let offset = out.len() as u64;
        table.extend_from_slice(&(*kind as u16).to_le_bytes());
        table.push(options.encoding as u8);
        table.push(CompressionId::None as u8);
        table.extend_from_slice(&kind.flags().to_le_bytes());
        table.extend_from_slice(&offset.to_le_bytes());
        table.extend_from_slice(&(stored.len() as u64).to_le_bytes());
        table.extend_from_slice(&(raw.len() as u64).to_le_bytes());
        table.extend_from_slice(&crc32(stored).to_le_bytes());
        table.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(stored);
        out.resize(out.len().next_multiple_of(8), 0);
    }
    let table_offset = out.len() as u64;
    let count = u32::try_from(encoded.len()).unwrap_or(u32::MAX);
    let mut header = Vec::with_capacity(HEADER_LEN);
    header.extend_from_slice(&MAGIC);
    header.extend_from_slice(&CONTAINER_VERSION.to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes());
    header.extend_from_slice(&model.schema_version.to_le_bytes());
    header.extend_from_slice(&count.to_le_bytes());
    header.extend_from_slice(&table_offset.to_le_bytes());
    header.extend_from_slice(&crc32(&table).to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    out[..HEADER_LEN].copy_from_slice(&header);
    out.extend_from_slice(&table);
    writer.write_all(&out)?;
    Ok(())
}

/// ヘッダとセクション表だけを読む(セクションの中身は検査しない)。コンテナ版 1 も読める。
///
/// # Errors
///
/// サイズ上限超過・マジックナンバー不一致・未対応のコンテナ版・表の破損・データの欠けの場合。
pub fn inspect_native(reader: impl Read, limits: ReadLimits) -> Result<ContainerInfo, FormatError> {
    let bytes = read_all(reader, limits)?;
    match version(&bytes)? {
        1 => v1::inspect(&bytes),
        _ => parse(&bytes),
    }
}

/// ネイティブ形式からモデルを読み、各検査と `Model::validate` を通して返す。コンテナ版 1 も読める。
///
/// # Errors
///
/// [`inspect_native`] の条件に加え、チェックサム不一致・理解できない必須セクション・必須セクションの欠け・
/// 重複・展開後のサイズの超過や不一致・列の破損・モデルの不変条件違反の場合。
pub fn read_native(reader: impl Read, limits: ReadLimits) -> Result<Model, FormatError> {
    let bytes = read_all(reader, limits)?;
    let model = match version(&bytes)? {
        1 => v1::read(&bytes, limits)?,
        _ => read_v2(&bytes, limits)?,
    };
    model.validate()?;
    Ok(model)
}

fn read_v2(bytes: &[u8], limits: ReadLimits) -> Result<Model, FormatError> {
    let info = parse(bytes)?;
    let mut found: BTreeMap<SectionKind, (EncodingId, Cow<'_, [u8]>)> = BTreeMap::new();
    for (index, e) in info.sections.iter().enumerate() {
        let Some(kind) = SectionKind::from_u16(e.kind) else {
            if e.required() {
                return Err(FormatError::UnknownSectionKind(e.kind));
            }
            continue;
        };
        let encoding = EncodingId::from_u8(e.encoding)?;
        let compression = CompressionId::from_u8(e.compression)?;
        limits.check_section("セクション", e.raw_size)?;
        let stored = slice(bytes, e.offset, e.stored_size, "セクション")?;
        if crc32(stored) != e.checksum {
            return Err(FormatError::ChecksumMismatch { section: index });
        }
        let raw = decompress(compression, stored, e.raw_size, kind)?;
        if found.insert(kind, (encoding, raw)).is_some() {
            return Err(FormatError::DuplicateSection(e.kind));
        }
    }
    let borrowed = found
        .iter()
        .map(|(k, (enc, raw))| (*k, (*enc, raw.as_ref())))
        .collect();
    sections::decode(info.header.schema_version, &borrowed, limits)
}

/// 格納されたバイト列を展開する。展開後のサイズが表の値と一致しなければエラーにする。
fn decompress(
    compression: CompressionId,
    stored: &[u8],
    raw_size: u64,
    kind: SectionKind,
) -> Result<Cow<'_, [u8]>, FormatError> {
    let raw = match compression {
        CompressionId::None => Cow::Borrowed(stored),
    };
    if raw.len() as u64 != raw_size {
        return Err(FormatError::Malformed {
            section: kind.name(),
            reason: format!(
                "展開後のサイズ {} が表の値 {raw_size} と一致しません",
                raw.len()
            ),
        });
    }
    Ok(raw)
}

/// マジックナンバーを確かめ、コンテナ版を返す。
fn version(bytes: &[u8]) -> Result<u16, FormatError> {
    let mut r = Reader::new(bytes, "ヘッダ");
    if r.take(4)? != MAGIC {
        return Err(FormatError::BadMagic);
    }
    match r.u16()? {
        v @ (1 | CONTAINER_VERSION) => Ok(v),
        v => Err(FormatError::UnsupportedContainer(v)),
    }
}

fn parse(bytes: &[u8]) -> Result<ContainerInfo, FormatError> {
    let mut r = Reader::new(slice(bytes, 0, HEADER_LEN as u64, "ヘッダ")?, "ヘッダ");
    r.take(4)?;
    let container_version = r.u16()?;
    r.u16()?;
    let header = Header {
        container_version,
        schema_version: r.u32()?,
        section_count: r.u32()?,
        table_offset: r.u64()?,
        table_checksum: r.u32()?,
    };
    let table_len = u64::from(header.section_count) * ENTRY_LEN as u64;
    let table = slice(bytes, header.table_offset, table_len, "セクション表")?;
    if crc32(table) != header.table_checksum {
        return Err(FormatError::TableChecksumMismatch);
    }
    let mut r = Reader::new(table, "セクション表");
    let mut sections = Vec::with_capacity(header.section_count as usize);
    for _ in 0..header.section_count {
        let entry = SectionEntry {
            kind: r.u16()?,
            encoding: r.u8()?,
            compression: r.u8()?,
            flags: r.u32()?,
            offset: r.u64()?,
            stored_size: r.u64()?,
            raw_size: r.u64()?,
            checksum: r.u32()?,
        };
        r.u32()?;
        sections.push(entry);
    }
    Ok(ContainerInfo { header, sections })
}

/// `bytes[offset..offset + len]` を返す。範囲外なら `Truncated`。
pub(crate) fn slice<'a>(
    bytes: &'a [u8],
    offset: u64,
    len: u64,
    what: &'static str,
) -> Result<&'a [u8], FormatError> {
    let truncated = FormatError::Truncated { what };
    let end = offset
        .checked_add(len)
        .ok_or(FormatError::Truncated { what })?;
    let (Ok(start), Ok(end)) = (usize::try_from(offset), usize::try_from(end)) else {
        return Err(truncated);
    };
    bytes.get(start..end).ok_or(truncated)
}
