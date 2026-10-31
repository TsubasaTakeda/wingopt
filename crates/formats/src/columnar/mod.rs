//! 符号化 `columnar`:セクションを列の並びとして書き、列ごとに前処理(差分+可変長整数・
//! バイトの並べ替え・ランレングス)を選ぶ。読み手はすべての前処理に対応する。
//!
//! 配置:列の数(u32)・予約(u32)、各列は「列 ID(u16)・前処理 ID(u8)・型(u8)・予約(u32)・
//! 要素数(u64)・バイト数(u64)・本体(8 バイト境界まで 0 で埋める)」。前処理の本体は `codec.rs`、
//! バイト列の読み取りは `reader.rs`。関連:`../sections/mod.rs`、`../ids.rs`。

use std::collections::BTreeMap;

mod codec;
mod reader;

pub(crate) use reader::Reader;

use codec::{delta_decode, delta_encode, narrow, rle_decode, rle_encode, write_varint};

use crate::{ColumnCodec, FormatError, ReadLimits};

/// 1 列分の値。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Column {
    U8(Vec<u8>),
    U32(Vec<u32>),
    U64(Vec<u64>),
    F64(Vec<f64>),
    Str(Vec<String>),
}

impl Column {
    fn type_id(&self) -> u8 {
        match self {
            Self::U8(_) => 1,
            Self::U32(_) => 2,
            Self::U64(_) => 3,
            Self::F64(_) => 4,
            Self::Str(_) => 5,
        }
    }

    fn len(&self) -> usize {
        match self {
            Self::U8(v) => v.len(),
            Self::U32(v) => v.len(),
            Self::U64(v) => v.len(),
            Self::F64(v) => v.len(),
            Self::Str(v) => v.len(),
        }
    }
}

/// 列を並べてセクションの本体にする。前処理が列の型に合わなければ `Raw` で書く。
pub(crate) fn encode(columns: &[(u16, Column, ColumnCodec)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(
        &u32::try_from(columns.len())
            .unwrap_or(u32::MAX)
            .to_le_bytes(),
    );
    out.extend_from_slice(&0u32.to_le_bytes());
    for (id, column, codec) in columns {
        let (codec, body) = encode_body(column, *codec);
        out.extend_from_slice(&id.to_le_bytes());
        out.push(codec as u8);
        out.push(column.type_id());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(column.len() as u64).to_le_bytes());
        out.extend_from_slice(&(body.len() as u64).to_le_bytes());
        out.extend_from_slice(&body);
        out.resize(out.len().next_multiple_of(8), 0);
    }
    out
}

/// セクションの本体を列 ID → 列 に復号する。
pub(crate) fn decode(
    bytes: &[u8],
    limits: ReadLimits,
) -> Result<BTreeMap<u16, Column>, FormatError> {
    let mut r = Reader::new(bytes, "列");
    let count = r.u32()?;
    r.u32()?;
    let mut columns = BTreeMap::new();
    for _ in 0..count {
        let id = r.u16()?;
        let codec = ColumnCodec::from_u8(r.u8()?)?;
        let type_id = r.u8()?;
        r.u32()?;
        let len = r.u64()?;
        let body_len = usize::try_from(r.u64()?).map_err(|_| truncated())?;
        let body = r.take(body_len)?;
        r.skip_padding()?;
        let column = decode_body(type_id, codec, len, body, limits)?;
        if columns.insert(id, column).is_some() {
            return Err(malformed(format!("列 {id} が重複しています")));
        }
    }
    Ok(columns)
}

fn encode_body(column: &Column, codec: ColumnCodec) -> (ColumnCodec, Vec<u8>) {
    let mut out = Vec::new();
    match (column, codec) {
        (Column::U32(v), ColumnCodec::DeltaVarint) => {
            delta_encode(v.iter().map(|&x| u64::from(x)), &mut out);
        }
        (Column::U64(v), ColumnCodec::DeltaVarint) => delta_encode(v.iter().copied(), &mut out),
        (Column::U8(v), ColumnCodec::RunLength) => {
            rle_encode(v.iter().map(|&x| u64::from(x)), &mut out);
        }
        (Column::U32(v), ColumnCodec::RunLength) => {
            rle_encode(v.iter().map(|&x| u64::from(x)), &mut out);
        }
        (Column::F64(v), ColumnCodec::ByteShuffle) => {
            out.resize(v.len() * 8, 0);
            for (i, x) in v.iter().enumerate() {
                for (b, byte) in x.to_le_bytes().into_iter().enumerate() {
                    out[b * v.len() + i] = byte;
                }
            }
        }
        _ => return (ColumnCodec::Raw, raw_encode(column)),
    }
    (codec, out)
}

fn raw_encode(column: &Column) -> Vec<u8> {
    let mut out = Vec::new();
    match column {
        Column::U8(v) => out.extend_from_slice(v),
        Column::U32(v) => v
            .iter()
            .for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
        Column::U64(v) => v
            .iter()
            .for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
        Column::F64(v) => v
            .iter()
            .for_each(|x| out.extend_from_slice(&x.to_le_bytes())),
        Column::Str(v) => v.iter().for_each(|s| {
            write_varint(s.len() as u64, &mut out);
            out.extend_from_slice(s.as_bytes());
        }),
    }
    out
}

fn decode_body(
    type_id: u8,
    codec: ColumnCodec,
    len: u64,
    body: &[u8],
    limits: ReadLimits,
) -> Result<Column, FormatError> {
    // 復号後の大きさ(要素数 × 8 バイトで見積もる)を、確保する前に上限と照らす
    limits.check_section("列", len.saturating_mul(8))?;
    let n = usize::try_from(len).map_err(|_| truncated())?;
    let mut r = Reader::new(body, "列の本体");
    let ints = |r: &mut Reader<'_>| -> Result<Vec<u64>, FormatError> {
        match codec {
            ColumnCodec::DeltaVarint => delta_decode(r, n),
            ColumnCodec::RunLength => rle_decode(r, n),
            _ => Err(malformed(format!(
                "整数の列に前処理 {codec:?} は使えません"
            ))),
        }
    };
    let column = match (type_id, codec) {
        (1, ColumnCodec::Raw) => Column::U8(r.take(n)?.to_vec()),
        (2, ColumnCodec::Raw) => Column::U32((0..n).map(|_| r.u32()).collect::<Result<_, _>>()?),
        (3, ColumnCodec::Raw) => Column::U64((0..n).map(|_| r.u64()).collect::<Result<_, _>>()?),
        (4, ColumnCodec::Raw) => Column::F64(
            (0..n)
                .map(|_| r.u64().map(f64::from_bits))
                .collect::<Result<_, _>>()?,
        ),
        (4, ColumnCodec::ByteShuffle) => {
            let planes = r.take(n.checked_mul(8).ok_or_else(truncated)?)?;
            Column::F64(
                (0..n)
                    .map(|i| f64::from_le_bytes(std::array::from_fn(|b| planes[b * n + i])))
                    .collect(),
            )
        }
        (5, ColumnCodec::Raw) => Column::Str((0..n).map(|_| r.string()).collect::<Result<_, _>>()?),
        (1, _) => Column::U8(narrow(ints(&mut r)?)?),
        (2, _) => Column::U32(narrow(ints(&mut r)?)?),
        (3, _) => Column::U64(ints(&mut r)?),
        _ => {
            return Err(malformed(format!(
                "型 {type_id} の列に前処理 {codec:?} は使えません"
            )));
        }
    };
    if !r.is_empty() {
        return Err(malformed("列の本体に余分なバイトがあります".to_owned()));
    }
    Ok(column)
}

pub(super) fn truncated() -> FormatError {
    FormatError::Truncated { what: "列" }
}

pub(super) fn malformed(reason: String) -> FormatError {
    FormatError::Malformed {
        section: "列",
        reason,
    }
}
