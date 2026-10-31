//! テキスト形式 `.wopt.json`(モデル全体の整形済み JSON)の読み書き。デバッグ・差分確認用。
//!
//! 関連:`container.rs`(ネイティブ形式も中身は同じ JSON を使う)。

use std::io::{Read, Write};

use wingopt_ir::Model;

use crate::FormatError;
use crate::limits::{ReadLimits, read_all};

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

/// JSON からモデルを読み、[`Model::validate`] で検査して返す。
///
/// # Errors
///
/// サイズ上限超過・JSON の誤り・モデルの不変条件違反の場合。
pub fn read_json(reader: impl Read, limits: ReadLimits) -> Result<Model, FormatError> {
    let bytes = read_all(reader, limits)?;
    let model: Model = serde_json::from_slice(&bytes)?;
    model.validate()?;
    Ok(model)
}
