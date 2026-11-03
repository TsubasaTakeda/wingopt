//! テキスト形式 `.wopt.json`(メモリ上の `Model` をそのまま整形した JSON)の読み書き。デバッグ・差分確認用。
//!
//! 読み込みは `schema_version` を見て、版 1 なら `v1.rs` で変換し、版 2 なら空の表を足す。関連:`container.rs`、`v1.rs`。

use std::io::{Read, Write};

use wingopt_ir::{Model, SCHEMA_VERSION};

use crate::limits::{ReadLimits, read_all};
use crate::{FormatError, v1};

/// IR スキーマ版 2 の JSON(区間と線形以外の制約の表が無い)を、空の表を足して版 3 として読む。
fn from_v2_json(mut value: serde_json::Value) -> Result<Model, FormatError> {
    let empty = Model::default();
    if let Some(object) = value.as_object_mut() {
        object.insert("schema_version".into(), SCHEMA_VERSION.into());
        object.insert("intervals".into(), serde_json::to_value(&empty.intervals)?);
        object.insert("global".into(), serde_json::to_value(&empty.global)?);
    }
    Ok(serde_json::from_value(value)?)
}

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

/// JSON からモデルを読み、`Model::validate` で検査して返す。IR スキーマ版 1・2 の JSON も読める。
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
    let model = match schema {
        Some(1) => v1::from_json(value)?,
        Some(2) => from_v2_json(value)?,
        _ => serde_json::from_value(value)?,
    };
    model.validate()?;
    Ok(model)
}
