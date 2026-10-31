//! `wingopt params`:全エンジンの登録パラメータを Markdown か JSON で出力する。
//!
//! Markdown の出力は `just gen-docs` が `docs/book/src/reference/parameters.md` に書き込む。
//! JSON の出力は `xtask docs-check` が読む。関連:`engines.rs`。

use serde_json::json;
use wingopt_solver_api::ParamSpec;

use crate::ParamsFormat;
use crate::engines;

/// パラメータの一覧を出力する。
pub fn print(format: ParamsFormat) {
    match format {
        ParamsFormat::Md => print!("{}", markdown()),
        ParamsFormat::Json => println!("{}", json_text()),
    }
}

fn markdown() -> String {
    let mut lines = vec![
        "# パラメータ一覧".to_owned(),
        String::new(),
        "<!-- このファイルは `just gen-docs` が `wingopt params --format md` から生成する。手で編集しない。 -->".to_owned(),
        String::new(),
        "全エンジンの登録パラメータです。安定性が `planned` のものは宣言だけで、まだ効果はありません。".to_owned(),
    ];
    for factory in engines::all() {
        lines.push(String::new());
        lines.push(format!("## {}", factory.id()));
        lines.push(String::new());
        lines.push("| ID | 型 | 既定値 | 範囲 | 安定性 | 追加版 | 説明 |".to_owned());
        lines.push("| --- | --- | --- | --- | --- | --- | --- |".to_owned());
        lines.extend(factory.params().iter().map(row));
    }
    lines.join("\n") + "\n"
}

fn row(p: &ParamSpec) -> String {
    format!(
        "| `{}` | {} | `{}` | `{}` | {} | {} | {} |",
        p.id,
        p.kind.type_name(),
        p.default,
        p.kind.range_text().replace('|', "\\|"),
        p.stability,
        p.since,
        p.summary
    )
}

fn json_text() -> String {
    let params: Vec<_> = engines::all()
        .into_iter()
        .flat_map(|f| f.params().iter().map(move |p| (f.id(), p)))
        .map(|(engine, p)| {
            json!({
                "engine": engine,
                "id": p.id,
                "type": p.kind.type_name(),
                "default": p.default.to_string(),
                "range": p.kind.range_text(),
                "summary": p.summary,
                "doc": p.doc,
                "since": p.since,
                "stability": p.stability.to_string(),
            })
        })
        .collect();
    serde_json::to_string_pretty(&params).unwrap_or_default()
}
