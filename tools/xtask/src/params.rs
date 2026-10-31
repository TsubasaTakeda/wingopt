//! パラメータ情報の取得。xtask は他クレートに依存しないため、`wingopt params` を実行して読む。
//!
//! 関連:`apps/cli/src/params_cmd.rs`(出力側)、`gen_docs.rs`・`docs_check.rs`・`param_table.rs`(使う側)。

use std::process::Command;

use serde::Deserialize;

use crate::files;

/// `wingopt params --format json` の 1 要素。
#[derive(Debug, Deserialize)]
pub struct Param {
    /// パラメータ ID。
    pub id: String,
    /// 型の名前。
    #[serde(rename = "type")]
    pub kind: String,
    /// 既定値。
    pub default: String,
    /// 範囲。
    pub range: String,
    /// 追加された版。
    pub since: String,
    /// 安定性。
    pub stability: String,
}

/// `wingopt params --format md` の出力(パラメータ一覧ページの内容)。
pub fn markdown() -> Result<String, String> {
    wingopt(&["params", "--format", "md"])
}

/// 全パラメータ。
pub fn list() -> Result<Vec<Param>, String> {
    let text = wingopt(&["params", "--format", "json"])?;
    serde_json::from_str(&text).map_err(|e| format!("wingopt params の出力を読めません: {e}"))
}

/// CLI を `cargo run` で実行して標準出力を返す。
fn wingopt(args: &[&str]) -> Result<String, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = Command::new(cargo)
        .args(["run", "--quiet", "--locked", "-p", "wingopt-cli", "--"])
        .args(args)
        .current_dir(files::root())
        .output()
        .map_err(|e| format!("wingopt を実行できません: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    String::from_utf8(output.stdout).map_err(|e| e.to_string())
}
