//! `gen-docs`:生成ファイル(パラメータ一覧ページと、アーキテクチャページ内の依存グラフ)を更新する。
//!
//! [`expected`] は `docs-check` でも使い、再生成して差分が出ないかを確かめる。
//! 関連:`params.rs`、`arch.rs`。

use crate::{arch, files, params};

/// パラメータ一覧ページ(全体が生成ファイル)。
pub const PARAMS_PAGE: &str = "docs/book/src/reference/parameters.md";
/// 依存グラフを埋め込むページ(印の間だけが生成される)。
pub const ARCH_PAGE: &str = "docs/book/src/architecture.md";
const GRAPH_BEGIN: &str = "<!-- wingopt:generated dependency-graph begin -->";
const GRAPH_END: &str = "<!-- wingopt:generated dependency-graph end -->";

/// 生成ファイルのあるべき内容(パス、内容)。
pub fn expected() -> Result<Vec<(&'static str, String)>, String> {
    let graph = format!("```mermaid\n{}\n```", arch::graph()?);
    let arch_page = replace_between(&read_lf(ARCH_PAGE)?, &graph)?;
    Ok(vec![
        (PARAMS_PAGE, params::markdown()?),
        (ARCH_PAGE, arch_page),
    ])
}

/// 生成ファイルを書き込む。
pub fn run() -> Result<(), String> {
    for (rel, content) in expected()? {
        if read_lf(rel).ok().as_deref() == Some(content.as_str()) {
            println!("gen-docs: {rel} は最新です");
        } else {
            std::fs::write(files::root().join(rel), content).map_err(|e| format!("{rel}: {e}"))?;
            println!("gen-docs: {rel} を更新しました");
        }
    }
    Ok(())
}

/// ファイルを読み、改行を LF に揃える。
pub fn read_lf(rel: &str) -> Result<String, String> {
    Ok(files::read(rel)?.replace("\r\n", "\n"))
}

fn replace_between(page: &str, body: &str) -> Result<String, String> {
    let missing = || format!("{ARCH_PAGE} に {GRAPH_BEGIN} と {GRAPH_END} の印がありません");
    let (head, rest) = page.split_once(GRAPH_BEGIN).ok_or_else(missing)?;
    let (_, tail) = rest.split_once(GRAPH_END).ok_or_else(missing)?;
    Ok(format!(
        "{head}{GRAPH_BEGIN}\n\n{body}\n\n{GRAPH_END}{tail}"
    ))
}
