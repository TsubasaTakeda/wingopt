//! `wingopt ir info` と `wingopt ir convert` の処理。
//!
//! 関連:`model_file.rs`(拡張子による形式の判定)、`wingopt_formats::inspect_native`。

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use wingopt_formats::{ReadLimits, inspect_native};

use crate::model_file;

/// コンテナのヘッダとセクション表を表示する。
pub fn info(path: &Path) -> Result<(), String> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let info = inspect_native(BufReader::new(file), ReadLimits::default())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let h = info.header;
    println!("container_version: {}", h.container_version);
    println!("schema_version:    {}", h.schema_version);
    println!("section_count:     {}", h.section_count);
    println!("table_offset:      {}", h.table_offset);
    println!("sections:");
    for (i, s) in info.sections.iter().enumerate() {
        println!(
            "  [{i}] kind={} encoding={} compression={} offset={} size={} crc32={:08x}",
            s.kind.name(),
            s.encoding.name(),
            s.compression.name(),
            s.offset,
            s.size,
            s.checksum
        );
    }
    Ok(())
}

/// 形式を変換する。入力と出力の形式は拡張子で決まる。
pub fn convert(input: &Path, output: &Path) -> Result<(), String> {
    let model = model_file::read(input)?;
    model_file::write(output, &model)
}
