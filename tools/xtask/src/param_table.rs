//! mdBook プリプロセッサ `mdbook-param-table`:印 `<!-- wingopt:param ID -->` の直後に、
//! そのパラメータの型・既定値・範囲などの表を差し込む。
//!
//! mdBook から `[context, book]` の JSON を標準入力で受け取り、書き換えた book を標準出力に返す。
//! 章は `{"Chapter": {"content": ..., "sub_items": [...]}}` の形で入れ子になっている。関連:`docs_check.rs`。

use std::collections::BTreeMap;
use std::io::Read;

use serde_json::Value;

use crate::docs_check::markers;
use crate::params::{self, Param};

/// 標準入力の book を書き換えて標準出力に書く。
pub fn run() -> Result<(), String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())?;
    let parsed: Value = serde_json::from_str(&input).map_err(|e| e.to_string())?;
    let Value::Array(mut pair) = parsed else {
        return Err("mdBook の入力は [context, book] の配列です".to_owned());
    };
    let mut book = pair.pop().ok_or("book がありません")?;
    let params: BTreeMap<String, Param> = params::list()?
        .into_iter()
        .map(|p| (p.id.clone(), p))
        .collect();
    rewrite(&mut book, &params);
    println!("{book}");
    Ok(())
}

/// JSON を辿り、章の本文の印に表を差し込む。
fn rewrite(value: &mut Value, params: &BTreeMap<String, Param>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(content)) = map.get_mut("content") {
                insert_tables(content, params);
            }
            map.values_mut().for_each(|v| rewrite(v, params));
        }
        Value::Array(items) => items.iter_mut().for_each(|v| rewrite(v, params)),
        _ => {}
    }
}

fn insert_tables(content: &mut String, params: &BTreeMap<String, Param>) {
    for id in markers(content) {
        let Some(p) = params.get(&id) else {
            continue;
        };
        let marker = format!("<!-- wingopt:param {id} -->");
        let table = format!(
            "{marker}\n\n| 項目 | 値 |\n| --- | --- |\n| ID | `{}` |\n| 型 | {} |\n| 既定値 | `{}` |\n\
             | 範囲 | `{}` |\n| 安定性 | {} |\n| 追加版 | {} |\n",
            p.id,
            p.kind,
            p.default,
            p.range.replace('|', "\\|"),
            p.stability,
            p.since
        );
        *content = content.replacen(&marker, &table, 1);
    }
}
