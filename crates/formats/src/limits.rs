//! 読み込み時の上限([`ReadLimits`])と、上限付きで全体を読む補助関数。
//!
//! 壊れた・悪意のある入力で大量のメモリを確保しないために使う。関連:`container.rs`、`json.rs`。

use std::io::Read;

use crate::FormatError;

/// 読み込み時の上限。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadLimits {
    /// 入力全体の最大バイト数。既定は 256 MiB。
    pub max_bytes: u64,
}

impl Default for ReadLimits {
    fn default() -> Self {
        Self {
            max_bytes: 256 * 1024 * 1024,
        }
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
            limit: limits.max_bytes,
        });
    }
    Ok(bytes)
}
