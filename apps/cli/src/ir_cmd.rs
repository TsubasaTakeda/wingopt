//! `wingopt ir info` と `wingopt ir convert` の処理。
//!
//! 関連:`model_file.rs`(拡張子による形式の判定)、`wingopt_formats::inspect_native`。

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use wingopt_formats::{CompressionId, EncodingId, ReadLimits, inspect_native, section_name};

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
    println!("table_crc32:       {:08x}", h.table_checksum);
    println!("sections:");
    for (i, s) in info.sections.iter().enumerate() {
        let encoding = EncodingId::from_u8(s.encoding).map_or("unknown", EncodingId::name);
        let compression =
            CompressionId::from_u8(s.compression).map_or("unknown", CompressionId::name);
        let need = if s.required() { "required" } else { "optional" };
        println!(
            "  [{i}] kind={}({}) {need} encoding={encoding} compression={compression} offset={} stored={} raw={} crc32={:08x}",
            // コンテナ版 1 の種別 1 は「モデル全体」を表す
            if h.container_version == 1 {
                "model_v1"
            } else {
                section_name(s.kind)
            },
            s.kind,
            s.offset,
            s.stored_size,
            s.raw_size,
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
