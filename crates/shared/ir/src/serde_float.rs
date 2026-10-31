//! 上下限の `f64` を、±∞ を含めて JSON で往復できるように符号化する serde 補助。
//!
//! 有限値は数値のまま、+∞ は文字列 `"inf"`、-∞ は `"-inf"` で表す(JSON は無限大を表せないため)。
//! 関連:`variable.rs`、`constraint.rs` の `#[serde(with = "crate::serde_float")]`。

use serde::{Deserialize, Deserializer, Serializer, de::Error};

/// JSON 上の表現。
#[derive(Deserialize)]
#[serde(untagged)]
enum Repr {
    Number(f64),
    Text(String),
}

/// `f64` を書き出す。
#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde の `with` 属性が `&T` を受け取るシグネチャを要求するため"
)]
pub fn serialize<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    if *value == f64::INFINITY {
        serializer.serialize_str("inf")
    } else if *value == f64::NEG_INFINITY {
        serializer.serialize_str("-inf")
    } else {
        serializer.serialize_f64(*value)
    }
}

/// `f64` を読み込む。
pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    match Repr::deserialize(deserializer)? {
        Repr::Number(v) => Ok(v),
        Repr::Text(s) if s == "inf" => Ok(f64::INFINITY),
        Repr::Text(s) if s == "-inf" => Ok(f64::NEG_INFINITY),
        Repr::Text(s) => Err(D::Error::custom(format!(
            "上下限は数値か \"inf\" / \"-inf\" です: {s}"
        ))),
    }
}
