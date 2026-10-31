//! 破損データ・未知 ID・サイズ超過・展開後サイズの不一致がエラーになる(panic しない)ことのテスト。
//!
//! 正しいコンテナを書き出し、1 か所だけ壊して読む。セクション表を書き換えるときは表の CRC32 も
//! 付け直す(表の破損ではなく、中身の検査に届かせるため)。関連:`src/container.rs`、`src/ids.rs`。

use wingopt_formats::{FormatError, ReadLimits, crc32, read_json, read_native, write_native};
use wingopt_ir::{Model, VarKind};

const HEADER_LEN: usize = 32;
const ENTRY_LEN: usize = 40;

fn encoded() -> Vec<u8> {
    let mut model = Model::default();
    model.vars.push(VarKind::Continuous, 0.0, 1.0).unwrap();
    let mut bytes = Vec::new();
    write_native(&model, &mut bytes).unwrap();
    bytes
}

fn read(bytes: &[u8]) -> Result<Model, FormatError> {
    read_native(bytes, ReadLimits::default())
}

fn table_offset(bytes: &[u8]) -> usize {
    usize::try_from(u64::from_le_bytes(bytes[16..24].try_into().unwrap())).unwrap()
}

/// セクション表の要素 `entry` の `at` バイト目から `value` を書き込み、表の CRC32 を付け直す。
fn patch_entry(bytes: &mut [u8], entry: usize, at: usize, value: &[u8]) {
    let table = table_offset(bytes);
    let pos = table + entry * ENTRY_LEN + at;
    bytes[pos..pos + value.len()].copy_from_slice(value);
    let crc = crc32(&bytes[table..]);
    bytes[24..28].copy_from_slice(&crc.to_le_bytes());
}

#[test]
fn bad_magic_and_unsupported_version_are_rejected() {
    let mut bytes = encoded();
    bytes[0] = b'X';
    assert!(matches!(read(&bytes), Err(FormatError::BadMagic)));
    let mut bytes = encoded();
    bytes[4] = 9;
    assert!(matches!(
        read(&bytes),
        Err(FormatError::UnsupportedContainer(9))
    ));
}

#[test]
fn corrupted_table_and_section_fail_checksums() {
    let mut bytes = encoded();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xFF;
    assert!(matches!(
        read(&bytes),
        Err(FormatError::TableChecksumMismatch)
    ));

    let mut bytes = encoded();
    bytes[HEADER_LEN + 1] ^= 0xFF;
    assert!(matches!(
        read(&bytes),
        Err(FormatError::ChecksumMismatch { section: 0 })
    ));
}

#[test]
fn unknown_ids_are_rejected() {
    let mut bytes = encoded();
    patch_entry(&mut bytes, 1, 2, &[200]);
    assert!(matches!(
        read(&bytes),
        Err(FormatError::UnknownEncoding(200))
    ));

    let mut bytes = encoded();
    patch_entry(&mut bytes, 1, 3, &[7]);
    assert!(matches!(
        read(&bytes),
        Err(FormatError::UnknownCompression(7))
    ));
}

#[test]
fn unknown_required_section_is_rejected_but_optional_is_skipped() {
    // 予約番号 18(indicator)は未実装:必須なら理解できずエラー
    let mut bytes = encoded();
    patch_entry(&mut bytes, 0, 0, &18u16.to_le_bytes());
    assert!(matches!(
        read(&bytes),
        Err(FormatError::UnknownSectionKind(18))
    ));

    // 任意(フラグ 0)の未知セクションは読み飛ばす。meta を未知の任意セクションに変えると meta が欠ける
    let mut bytes = encoded();
    patch_entry(&mut bytes, 0, 0, &32u16.to_le_bytes());
    patch_entry(&mut bytes, 0, 4, &0u32.to_le_bytes());
    assert!(matches!(
        read(&bytes),
        Err(FormatError::MissingSection("meta"))
    ));
}

#[test]
fn duplicate_section_is_rejected() {
    let mut bytes = encoded();
    patch_entry(&mut bytes, 1, 0, &1u16.to_le_bytes());
    assert!(matches!(
        read(&bytes),
        Err(FormatError::DuplicateSection(1))
    ));
}

#[test]
fn raw_size_is_checked_before_and_after_decompression() {
    // 展開後のサイズが上限を超えると、展開する前にエラーにする(圧縮爆弾の対策)
    let mut bytes = encoded();
    patch_entry(&mut bytes, 1, 24, &u64::MAX.to_le_bytes());
    assert!(matches!(
        read(&bytes),
        Err(FormatError::TooLarge {
            what: "セクション",
            ..
        })
    ));

    // 展開後のサイズが表の値と違えばエラー
    let mut bytes = encoded();
    patch_entry(&mut bytes, 1, 24, &1u64.to_le_bytes());
    assert!(matches!(read(&bytes), Err(FormatError::Malformed { .. })));
}

#[test]
fn truncated_input_is_rejected() {
    let bytes = encoded();
    for len in [0, 10, 40, bytes.len() - 1] {
        assert!(read(&bytes[..len]).is_err(), "len {len}");
    }
}

#[test]
fn input_over_size_limit_is_rejected() {
    let bytes = encoded();
    let limits = ReadLimits {
        max_bytes: 16,
        ..ReadLimits::default()
    };
    assert!(matches!(
        read_native(bytes.as_slice(), limits),
        Err(FormatError::TooLarge { what: "入力", .. })
    ));
}

#[test]
fn json_with_invalid_model_is_rejected() {
    // スキーマ版 99 は未対応なので、JSON として正しくても IR の検査で拒否される
    let json = r#"{"schema_version":99,"meta":{"name":null,"producer":""},
        "vars":{"kind":[],"lb":[],"ub":[]},"groups":{"name":[],"active":[]},
        "linear":{"rows":{"start":[0],"var":[],"coef":[]},"lower":[],"upper":[],"group":[]},
        "objective":{"sense":"minimize","terms":{"name":[],"rows":{"start":[0],"var":[],"coef":[]},"constant":[]},"levels":[]},
        "names":null}"#;
    assert!(matches!(
        read_json(json.as_bytes(), ReadLimits::default()),
        Err(FormatError::Ir(_))
    ));
}
