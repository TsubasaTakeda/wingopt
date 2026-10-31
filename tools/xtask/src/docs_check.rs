//! `docs-check`:生成ファイルが最新か、パラメータ参照の印が実在するか、
//! 安定性が `planned` 以外のパラメータに解説ページがあるかを検査する。
//!
//! 印は行全体が `<!-- wingopt:param ID -->` の行。Mermaid 図と外部 URL の検査は `docs/slides/*.mjs` が行う。
//! 関連:`gen_docs.rs`、`params.rs`、`param_table.rs`。

use std::collections::BTreeSet;

use crate::{files, gen_docs, params};

/// パラメータ参照の印の書き出し部分。
pub const MARKER_PREFIX: &str = "<!-- wingopt:param ";

/// 検査を行う。
pub fn run() -> Result<(), String> {
    let mut errors = Vec::new();
    for (rel, content) in gen_docs::expected()? {
        if gen_docs::read_lf(rel)? != content {
            errors.push(format!(
                "{rel} が最新ではありません(just gen-docs を実行する)"
            ));
        }
    }

    let params = params::list()?;
    let known: BTreeSet<&str> = params.iter().map(|p| p.id.as_str()).collect();
    let mut referenced = BTreeSet::new();
    for rel in files::repo_files()? {
        if !(rel.starts_with("docs/book/src/") && files::extension(&rel) == "md") {
            continue;
        }
        for id in markers(&files::read(&rel)?) {
            if !known.contains(id.as_str()) {
                errors.push(format!("{rel}: 存在しないパラメータ {id} を参照しています"));
            }
            referenced.insert(id);
        }
    }
    for p in &params {
        if p.stability != "planned" && !referenced.contains(&p.id) {
            errors.push(format!(
                "{} ({}) の解説ページがありません(ページに {MARKER_PREFIX}{} --> を書く)",
                p.id, p.stability, p.id
            ));
        }
    }

    if errors.is_empty() {
        println!(
            "docs-check: 生成ファイルとパラメータ参照({} 件)は正しい状態です",
            referenced.len()
        );
        Ok(())
    } else {
        Err(format!(
            "docs-check に失敗しました:\n  {}",
            errors.join("\n  ")
        ))
    }
}

/// 印からパラメータ ID を取り出す。印は行全体が `<!-- wingopt:param ID -->` の行だけとする
/// (説明文中にコードとして書いた印は数えない)。
pub fn markers(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix(MARKER_PREFIX)?.strip_suffix("-->"))
        .map(|id| id.trim().to_owned())
        .collect()
}
