//! wingopt-formats:IR のファイル形式の符号化と復号。
//!
//! ネイティブ形式 `.wopt`(コンテナ v2:表ごとのセクション、列指向の符号化、圧縮 ID の枠)と、テキスト形式
//! `.wopt.json` を扱う。旧版(コンテナ版 1・IR スキーマ版 1・2)も読める。ファイルシステムには触れず
//! `std::io::Read` / `Write` だけを使う。依存ルール:`wingopt-ir` だけに依存する。
//!
//! ```
//! use wingopt_formats::{ReadLimits, read_native, write_native};
//! use wingopt_ir::Model;
//! let mut bytes = Vec::new();
//! write_native(&Model::default(), &mut bytes).unwrap();
//! let back = read_native(bytes.as_slice(), ReadLimits::default()).unwrap();
//! assert_eq!(back, Model::default());
//! ```

mod columnar;
mod container;
mod crc32;
mod error;
mod ids;
mod json;
mod limits;
mod sections;
mod v1;

pub use container::{
    CONTAINER_VERSION, ContainerInfo, Header, SectionEntry, WriteOptions, inspect_native,
    read_native, write_native, write_native_with,
};
pub use crc32::crc32;
pub use error::FormatError;
pub use ids::{
    ColumnCodec, CompressionId, EncodingId, FLAG_REQUIRED, RESERVED_SECTIONS, SectionKind,
    section_name,
};
pub use json::{read_json, write_json};
pub use limits::ReadLimits;
