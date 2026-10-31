//! バイト列を先頭から読む [`Reader`]。範囲外は `Truncated` にし、panic させない。
//!
//! 可変長整数と文字列(長さ+UTF-8)の読み取りも持つ。`container.rs`・`v1.rs` もヘッダとセクション表の読み取りに使う。

use super::{malformed, truncated};
use crate::FormatError;

/// バイト列を先頭から読む。範囲外は `Truncated` にする。
pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
    what: &'static str,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8], what: &'static str) -> Self {
        Self {
            bytes,
            pos: 0,
            what,
        }
    }

    pub(super) fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    pub(super) fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8], FormatError> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.bytes.len());
        let end = end.ok_or(FormatError::Truncated { what: self.what })?;
        let slice = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], FormatError> {
        let mut buf = [0u8; N];
        buf.copy_from_slice(self.take(N)?);
        Ok(buf)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, FormatError> {
        Ok(self.array::<1>()?[0])
    }

    pub(crate) fn u16(&mut self) -> Result<u16, FormatError> {
        self.array().map(u16::from_le_bytes)
    }

    pub(crate) fn u32(&mut self) -> Result<u32, FormatError> {
        self.array().map(u32::from_le_bytes)
    }

    pub(crate) fn u64(&mut self) -> Result<u64, FormatError> {
        self.array().map(u64::from_le_bytes)
    }

    pub(super) fn varint(&mut self) -> Result<u64, FormatError> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let byte = self.u8()?;
            value |= u64::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(malformed("可変長整数が長すぎます".to_owned()))
    }

    pub(super) fn string(&mut self) -> Result<String, FormatError> {
        let len = usize::try_from(self.varint()?).map_err(|_| truncated())?;
        let bytes = self.take(len)?.to_vec();
        String::from_utf8(bytes).map_err(|_| malformed("文字列が UTF-8 ではありません".to_owned()))
    }

    pub(super) fn skip_padding(&mut self) -> Result<(), FormatError> {
        let pad = self.pos.next_multiple_of(8) - self.pos;
        self.take(pad.min(self.remaining())).map(|_| ())
    }
}
