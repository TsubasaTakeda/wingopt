//! 破損データ・未知 ID・サイズ超過がエラーになる(panic しない)ことのテスト。
//!
//! 正しいコンテナを書き出してから 1 か所だけ壊して読む。関連:`src/container.rs`、`src/ids.rs`。

use wingopt_formats::{FormatError, ReadLimits, read_json, read_native, write_native};
use wingopt_ir::Model;

fn encoded() -> Vec<u8> {
    let mut bytes = Vec::new();
    write_native(&Model::default(), &mut bytes).unwrap();
    bytes
}

fn read(bytes: &[u8]) -> Result<Model, FormatError> {
    read_native(bytes, ReadLimits::default())
}

#[test]
fn bad_magic_is_rejected() {
    let mut bytes = encoded();
    bytes[0] = b'X';
    assert!(matches!(read(&bytes), Err(FormatError::BadMagic)));
}

#[test]
fn unsupported_container_version_is_rejected() {
    let mut bytes = encoded();
    bytes[4] = 9;
    assert!(matches!(
        read(&bytes),
        Err(FormatError::UnsupportedContainer(9))
    ));
}

#[test]
fn unknown_ids_are_rejected() {
    // セクション表はヘッダ(24 バイト)の直後:種別 2 バイト、符号化 1 バイト、圧縮 1 バイト
    let mut bytes = encoded();
    bytes[24] = 77;
    assert!(matches!(
        read(&bytes),
        Err(FormatError::UnknownSectionKind(77))
    ));

    let mut bytes = encoded();
    bytes[26] = 200;
    assert!(matches!(
        read(&bytes),
        Err(FormatError::UnknownEncoding(200))
    ));

    let mut bytes = encoded();
    bytes[27] = 5;
    assert!(matches!(
        read(&bytes),
        Err(FormatError::UnknownCompression(5))
    ));
}

#[test]
fn corrupted_payload_fails_checksum() {
    let mut bytes = encoded();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xFF;
    assert!(matches!(
        read(&bytes),
        Err(FormatError::ChecksumMismatch { section: 0 })
    ));
}

#[test]
fn truncated_input_is_rejected() {
    let bytes = encoded();
    for len in [0, 10, 30, bytes.len() - 1] {
        assert!(matches!(
            read(&bytes[..len]),
            Err(FormatError::Truncated { .. })
        ));
    }
}

#[test]
fn input_over_size_limit_is_rejected() {
    let bytes = encoded();
    let limits = ReadLimits { max_bytes: 16 };
    assert!(matches!(
        read_native(bytes.as_slice(), limits),
        Err(FormatError::TooLarge { limit: 16 })
    ));
    assert!(matches!(
        read_json(b"{}".as_slice(), ReadLimits { max_bytes: 1 }),
        Err(FormatError::TooLarge { limit: 1 })
    ));
}

#[test]
fn json_with_invalid_model_is_rejected() {
    // スキーマ版 99 は未対応なので、JSON として正しくても IR の検査で拒否される
    let json = r#"{"schema_version":99,"variables":[],"groups":[],"constraints":[],
        "objective":{"sense":"minimize","terms":[],"levels":[]}}"#;
    assert!(matches!(
        read_json(json.as_bytes(), ReadLimits::default()),
        Err(FormatError::Ir(_))
    ));
}
