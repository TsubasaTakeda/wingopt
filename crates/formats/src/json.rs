//! テキスト形式 `.wopt.json`(メモリ上の `Model` をそのまま整形した JSON)の読み書き。デバッグ・差分確認用。
//!
//! 読み込みは `schema_version` を見て、版 1 なら `v1.rs` で変換する。関連:`container.rs`、`v1.rs`。

use std::io::{Read, Write};

use wingopt_ir::Model;

use crate::limits::{ReadLimits, read_all};
use crate::{FormatError, v1};

/// モデルを整形済み JSON で書き出す。
///
/// # Errors
///
/// 書き込みに失敗した場合。
pub fn write_json(model: &Model, mut writer: impl Write) -> Result<(), FormatError> {
    serde_json::to_writer_pretty(&mut writer, model)?;
    writer.write_all(b"\n")?;
    Ok(())
}

/// JSON からモデルを読み、`Model::validate` で検査して返す。IR スキーマ版 1 の JSON も読める。
///
/// # Errors
///
/// サイズ上限超過・JSON の誤り・モデルの不変条件違反の場合。
pub fn read_json(reader: impl Read, limits: ReadLimits) -> Result<Model, FormatError> {
    let bytes = read_all(reader, limits)?;
    let value: serde_json::Value = serde_json::from_slice(&bytes)?;
    let schema = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64);
    let model = if schema == Some(u64::from(v1::SCHEMA_V1)) {
        v1::from_json(value)?
    } else {
        serde_json::from_value(value)?
    };
    model.validate()?;
    Ok(model)
}
