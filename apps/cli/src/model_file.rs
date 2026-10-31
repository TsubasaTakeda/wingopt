//! モデルファイルの読み書き。拡張子で形式を選ぶ(`.wopt.json` はテキスト、`.wopt` はネイティブ)。
//!
//! ファイルを開くのは CLI の責務で、符号化は `wingopt-formats` に任せる。関連:`ir_cmd.rs`、`solve_cmd.rs`。

use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

use wingopt_formats::{ReadLimits, read_json, read_native, write_json, write_native};
use wingopt_ir::Model;

/// ファイルの形式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileFormat {
    /// ネイティブ形式 `.wopt`。
    Native,
    /// テキスト形式 `.wopt.json`。
    Json,
}

/// 拡張子から形式を決める。
pub fn format_of(path: &Path) -> Result<FileFormat, String> {
    let name = path.to_string_lossy();
    if name.ends_with(".wopt.json") {
        Ok(FileFormat::Json)
    } else if name.ends_with(".wopt") {
        Ok(FileFormat::Native)
    } else {
        Err(format!(
            "{name}: 拡張子は .wopt か .wopt.json にしてください"
        ))
    }
}

/// モデルを読む。
pub fn read(path: &Path) -> Result<Model, String> {
    let format = format_of(path)?;
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let reader = BufReader::new(file);
    let model = match format {
        FileFormat::Native => read_native(reader, ReadLimits::default()),
        FileFormat::Json => read_json(reader, ReadLimits::default()),
    };
    model.map_err(|e| format!("{}: {e}", path.display()))
}

/// モデルを書く。
pub fn write(path: &Path, model: &Model) -> Result<(), String> {
    let format = format_of(path)?;
    let file = File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut writer = BufWriter::new(file);
    let written = match format {
        FileFormat::Native => write_native(model, &mut writer),
        FileFormat::Json => write_json(model, &mut writer),
    };
    written.map_err(|e| format!("{}: {e}", path.display()))?;
    writer
        .flush()
        .map_err(|e| format!("{}: {e}", path.display()))
}
