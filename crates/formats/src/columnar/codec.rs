//! 列の前処理の本体:差分+可変長整数(zigzag)・ランレングス・可変長整数の書き出し・整数の型の絞り込み。
//!
//! バイトの並べ替えは `f64` の列だけなので `mod.rs` の符号化・復号の中にある。関連:`reader.rs`(読み取り)。

use super::reader::Reader;
use super::{malformed, truncated};
use crate::FormatError;

pub(super) fn narrow<T: TryFrom<u64>>(values: Vec<u64>) -> Result<Vec<T>, FormatError> {
    values
        .into_iter()
        .map(|v| T::try_from(v).map_err(|_| malformed(format!("値 {v} が列の型に収まりません"))))
        .collect()
}

pub(super) fn delta_encode(values: impl Iterator<Item = u64>, out: &mut Vec<u8>) {
    let mut prev = 0u64;
    for x in values {
        // 差分を符号付きとみなし zigzag で非負にする(行の境目で減少しても短く書ける)
        let d = x.wrapping_sub(prev).cast_signed();
        write_varint(((d << 1) ^ (d >> 63)).cast_unsigned(), out);
        prev = x;
    }
}

pub(super) fn delta_decode(r: &mut Reader<'_>, n: usize) -> Result<Vec<u64>, FormatError> {
    let mut prev = 0u64;
    let mut out = Vec::with_capacity(n.min(r.remaining()));
    for _ in 0..n {
        let z = r.varint()?;
        let d = (z >> 1).cast_signed() ^ -(z & 1).cast_signed();
        prev = prev.wrapping_add(d.cast_unsigned());
        out.push(prev);
    }
    Ok(out)
}

pub(super) fn rle_encode(values: impl Iterator<Item = u64>, out: &mut Vec<u8>) {
    let mut values = values.peekable();
    while let Some(v) = values.next() {
        let mut count = 1u64;
        while values.next_if_eq(&v).is_some() {
            count += 1;
        }
        write_varint(v, out);
        write_varint(count, out);
    }
}

pub(super) fn rle_decode(r: &mut Reader<'_>, n: usize) -> Result<Vec<u64>, FormatError> {
    let mut out = Vec::new();
    while out.len() < n {
        let value = r.varint()?;
        let count = usize::try_from(r.varint()?).map_err(|_| truncated())?;
        if count == 0 || count > n - out.len() {
            return Err(malformed(
                "ランレングスの個数が要素数と合いません".to_owned(),
            ));
        }
        out.resize(out.len() + count, value);
    }
    Ok(out)
}

pub(super) fn write_varint(mut v: u64, out: &mut Vec<u8>) {
    while v >= 0x80 {
        out.push(v.to_le_bytes()[0] | 0x80);
        v >>= 7;
    }
    out.push(v.to_le_bytes()[0]);
}
