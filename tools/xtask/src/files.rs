//! リポジトリのルートと、検査対象のファイル一覧(`git ls-files` で .gitignore を尊重する)。
//!
//! 関連:`size.rs`・`headers.rs`・`readme.rs`(一覧を使う側)。

use std::path::{Path, PathBuf};
use std::process::Command;

/// リポジトリのルート(このクレートは `tools/xtask` にある)。
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from("."))
}

/// 追跡中と未追跡(.gitignore で除外されないもの)のファイルを、ルートからの `/` 区切りの相対パスで返す。
pub fn repo_files() -> Result<Vec<String>, String> {
    let root = root();
    let output = Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard"])
        .current_dir(&root)
        .output()
        .map_err(|e| format!("git ls-files を実行できません: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut files: Vec<String> = text
        .lines()
        .filter(|p| root.join(p).is_file())
        .map(str::to_owned)
        .collect();
    files.sort();
    files.dedup();
    Ok(files)
}

/// ファイルを文字列で読む。
pub fn read(rel: &str) -> Result<String, String> {
    std::fs::read_to_string(root().join(rel)).map_err(|e| format!("{rel}: {e}"))
}

/// `rel` の親ディレクトリ(ルート直下なら空文字列)。
pub fn parent(rel: &str) -> &str {
    rel.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// 自動生成・第三者・ロックファイルなど、人が書かないファイルなら `true`。
pub fn is_generated(rel: &str) -> bool {
    const GENERATED: [&str; 2] = [
        "docs/book/src/reference/parameters.md",
        "docs/book/assets/mermaid.min.js",
    ];
    GENERATED.contains(&rel)
        || extension(rel) == "lock"
        || rel.ends_with("package-lock.json")
        || rel.contains("/tests/golden/")
}

/// 拡張子(最後の `.` より後ろ)。リポジトリ内のファイル名は小文字の拡張子に揃えている。
pub fn extension(rel: &str) -> &str {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name.rsplit_once('.').map_or("", |(_, ext)| ext)
}
