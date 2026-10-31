//! README の表の検査(`size-check` の一部)。
//!
//! 規則:各ファイルは、最も近い祖先ディレクトリの README.md に、そこからの相対パスを `` `path` ``
//! の形で載せる。README を持つディレクトリは、親側の README に `` `dir/` `` の形で載せる。
//! 加えて、マニフェストを持つディレクトリ(クレートなどのまとまり)とルート直下のディレクトリには
//! README.md が必須。関連:`size.rs`。

use std::collections::BTreeSet;

use crate::files;

/// README.md が無くてもよいディレクトリ(配下は親の README.md で説明する)。
/// `docs/book/src` は SUMMARY.md が目次を兼ね、`.github` は README.md を置くと GitHub のトップ表示が置き換わる。
const EXEMPT_DIRS: [&str; 2] = ["docs/book/src", ".github"];
/// これらのファイルを持つディレクトリには README.md が必須。
const MANIFESTS: [&str; 4] = ["Cargo.toml", "pyproject.toml", "package.json", "book.toml"];

/// README の表を検査する。
pub fn check(files: &[String], errors: &mut Vec<String>) -> Result<(), String> {
    let readme_dirs: BTreeSet<&str> = files
        .iter()
        .filter_map(|f| f.strip_suffix("README.md"))
        .map(|d| d.trim_end_matches('/'))
        .collect();

    let mut required = BTreeSet::new();
    for rel in files {
        let dir = files::parent(rel);
        let name = rel.rsplit('/').next().unwrap_or(rel);
        if MANIFESTS.contains(&name) && !dir.is_empty() {
            required.insert(dir);
        }
        if let Some((top, _)) = rel.split_once('/') {
            required.insert(top);
        }
    }
    for dir in required {
        if !readme_dirs.contains(dir) && !is_exempt(dir) {
            errors.push(format!("{dir}/README.md がありません"));
        }
    }

    for rel in files {
        if rel == "README.md" || is_exempt(rel) {
            continue;
        }
        // README.md 自体は「そのディレクトリ」を表し、親側の README に `dir/` で載せる
        let (subject, start) = match rel.strip_suffix("/README.md") {
            Some(dir) => (format!("{dir}/"), files::parent(dir)),
            None => (rel.clone(), files::parent(rel)),
        };
        let owner = nearest_readme(start, &readme_dirs);
        let listed = relative(&subject, owner);
        let readme_path = if owner.is_empty() {
            "README.md".to_owned()
        } else {
            format!("{owner}/README.md")
        };
        if !files::read(&readme_path)?.contains(&format!("`{listed}`")) {
            errors.push(format!("{readme_path} の表に `{listed}` がありません"));
        }
    }
    Ok(())
}

fn is_exempt(path: &str) -> bool {
    EXEMPT_DIRS
        .iter()
        .any(|d| path == *d || path.starts_with(&format!("{d}/")))
}

/// `dir` 自身か最も近い祖先で README.md を持つディレクトリ(ルートは空文字列)。
fn nearest_readme<'a>(mut dir: &'a str, readme_dirs: &BTreeSet<&str>) -> &'a str {
    while !dir.is_empty() && !readme_dirs.contains(dir) {
        dir = files::parent(dir);
    }
    dir
}

fn relative<'a>(path: &'a str, base: &str) -> &'a str {
    if base.is_empty() {
        path
    } else {
        path.strip_prefix(base)
            .unwrap_or(path)
            .trim_start_matches('/')
    }
}
