//! セクションのチェックサムに使う CRC32(IEEE 802.3、反転多項式 `0xEDB88320`)の自前実装。
//!
//! 表はコンパイル時に作る。関連:`container.rs`。

/// 1 バイトごとの CRC 値の表。
const TABLE: [u32; 256] = build_table();

const fn build_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i: u32 = 0;
    while i < 256 {
        let mut crc = i;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[i as usize] = crc;
        i += 1;
    }
    table
}

/// `data` の CRC32 を計算する。
///
/// ```
/// assert_eq!(wingopt_formats::crc32(b"123456789"), 0xCBF4_3926);
/// ```
#[must_use]
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        let index = (crc ^ u32::from(byte)) & 0xFF;
        crc = (crc >> 8) ^ TABLE[index as usize];
    }
    !crc
}
