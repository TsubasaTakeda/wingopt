//! wingopt-formats:IR のファイル形式の符号化と復号。
//!
//! ネイティブ形式 `.wopt`(ヘッダ+セクション表+セクションのコンテナ)と、テキスト形式 `.wopt.json`
//! (モデル全体の JSON)を扱う。ファイルシステムには触れず `std::io::Read` / `Write` だけを使う。
//! 依存ルール:`wingopt-ir` だけに依存する。読み込みは必ずサイズ上限と `Model::validate` を通す。
//!
//! ```
//! use wingopt_formats::{ReadLimits, read_native, write_native};
//! use wingopt_ir::Model;
//! let mut bytes = Vec::new();
//! write_native(&Model::default(), &mut bytes).unwrap();
//! let back = read_native(bytes.as_slice(), ReadLimits::default()).unwrap();
//! assert_eq!(back, Model::default());
//! ```

mod container;
mod crc32;
mod error;
mod ids;
mod json;
mod limits;

pub use container::{
    ContainerInfo, Header, SectionEntry, inspect_native, read_native, write_native,
};
pub use crc32::crc32;
pub use error::FormatError;
pub use ids::{CompressionId, EncodingId, SectionKind};
pub use json::{read_json, write_json};
pub use limits::ReadLimits;
