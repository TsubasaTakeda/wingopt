//! 上下限の列(`Vec<f64>`)を、±∞ を含めて JSON で往復できるように符号化する serde 補助。
//!
//! 有限値は数値のまま、+∞ は文字列 `"inf"`、-∞ は `"-inf"` で表す(JSON は無限大を表せないため)。
//! 関連:`variable.rs`、`linear.rs` の `#[serde(with = "crate::serde_float")]`。

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

/// JSON 上の 1 要素の表現。
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Repr {
    Number(f64),
    Text(String),
}

/// 列を書き出す。
#[expect(
    clippy::ptr_arg,
    reason = "serde の `with` 属性が `&Vec<f64>` を受け取るシグネチャを要求するため"
)]
pub fn serialize<S: Serializer>(values: &Vec<f64>, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(values.iter().map(|&v| {
        if v == f64::INFINITY {
            Repr::Text("inf".to_owned())
        } else if v == f64::NEG_INFINITY {
            Repr::Text("-inf".to_owned())
        } else {
            Repr::Number(v)
        }
    }))
}

/// 列を読み込む。
pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<f64>, D::Error> {
    Vec::<Repr>::deserialize(deserializer)?
        .into_iter()
        .map(|r| match r {
            Repr::Number(v) => Ok(v),
            Repr::Text(s) if s == "inf" => Ok(f64::INFINITY),
            Repr::Text(s) if s == "-inf" => Ok(f64::NEG_INFINITY),
            Repr::Text(s) => Err(D::Error::custom(format!(
                "上下限は数値か \"inf\" / \"-inf\" です: {s}"
            ))),
        })
        .collect()
}
