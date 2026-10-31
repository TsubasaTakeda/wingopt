//! 読み込み時の上限([`ReadLimits`])と、上限付きで全体を読む補助関数。
//!
//! 壊れた・悪意のある入力で大量のメモリを確保しないために使う。展開後のサイズは展開の前に
//! 検査する(圧縮爆弾の対策)。関連:`container.rs`、`columnar/`、`json.rs`。

use std::io::Read;

use crate::FormatError;

/// 読み込み時の上限。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadLimits {
    /// 入力全体の最大バイト数。既定は 256 MiB。
    pub max_bytes: u64,
    /// 1 つのセクション・列の、展開・復号後の最大バイト数。既定は 1 GiB。
    pub max_section_bytes: u64,
}

impl Default for ReadLimits {
    fn default() -> Self {
        Self {
            max_bytes: 256 * 1024 * 1024,
            max_section_bytes: 1024 * 1024 * 1024,
        }
    }
}

impl ReadLimits {
    /// 展開・復号後のサイズ `bytes` が上限内かを検査する。
    pub(crate) fn check_section(self, what: &'static str, bytes: u64) -> Result<(), FormatError> {
        if bytes > self.max_section_bytes {
            return Err(FormatError::TooLarge {
                what,
                limit: self.max_section_bytes,
            });
        }
        Ok(())
    }
}

/// `reader` を最後まで読む。`limits.max_bytes` を超えたらエラーにする。
pub(crate) fn read_all(reader: impl Read, limits: ReadLimits) -> Result<Vec<u8>, FormatError> {
    let mut bytes = Vec::new();
    reader
        .take(limits.max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limits.max_bytes {
        return Err(FormatError::TooLarge {
            what: "入力",
            limit: limits.max_bytes,
        });
    }
    Ok(bytes)
}
