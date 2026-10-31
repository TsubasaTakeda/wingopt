//! `size-check`:ファイルの行数・ディレクトリの要素数・役割の曖昧な名前を検査し、
//! 続けて先頭の説明(`headers.rs`)と README の表(`readme.rs`)を検査する。
//!
//! 上限:500 行超は失敗、300 行超と 1 ディレクトリ 10 要素超は警告。テストと生成ファイルは行数の、
//! ルート直下と docs/adr は要素数の対象外。

use std::collections::{BTreeMap, BTreeSet};

use crate::{files, headers, readme};

const LINE_WARN: usize = 300;
const LINE_FAIL: usize = 500;
const DIR_WARN: usize = 10;
/// 要素数を数えないディレクトリ。ADR は連番で増え続ける記録で、整理のための入れ子を作らないため。
const DIR_COUNT_EXEMPT: [&str; 1] = ["docs/adr"];
/// 役割の曖昧な名前(ディレクトリ名またはファイル名の拡張子を除いた部分)。
const VAGUE_NAMES: [&str; 6] = ["utils", "util", "common", "helpers", "helper", "misc"];
/// 行数を数える拡張子。
const TEXT_EXTS: [&str; 10] = [
    "rs", "py", "pyi", "toml", "md", "mjs", "js", "json", "yml", "yaml",
];

/// すべての検査を行い、失敗があればまとめて返す。
pub fn check() -> Result<(), String> {
    let files = files::repo_files()?;
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    check_lines(&files, &mut errors, &mut warnings)?;
    check_dirs(&files, &mut warnings);
    check_names(&files, &mut errors);
    headers::check(&files, &mut errors)?;
    readme::check(&files, &mut errors)?;

    for w in &warnings {
        println!("警告: {w}");
    }
    if errors.is_empty() {
        println!(
            "size-check: {} ファイルを検査しました(警告 {} 件)",
            files.len(),
            warnings.len()
        );
        Ok(())
    } else {
        Err(format!(
            "size-check に失敗しました:\n  {}",
            errors.join("\n  ")
        ))
    }
}

fn check_lines(
    files: &[String],
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    for rel in files {
        let ext = files::extension(rel);
        let is_test = rel.contains("/tests/");
        if !TEXT_EXTS.contains(&ext) || is_test || files::is_generated(rel) {
            continue;
        }
        let lines = files::read(rel)?.lines().count();
        if lines > LINE_FAIL {
            errors.push(format!(
                "{rel}: {lines} 行({LINE_FAIL} 行を超えたら責務で分割する)"
            ));
        } else if lines > LINE_WARN {
            warnings.push(format!("{rel}: {lines} 行(目安は {LINE_WARN} 行以内)"));
        }
    }
    Ok(())
}

fn check_dirs(files: &[String], warnings: &mut Vec<String>) {
    let mut children: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for rel in files {
        let mut path = rel.as_str();
        while !path.is_empty() {
            let dir = files::parent(path);
            let name = path
                .strip_prefix(dir)
                .unwrap_or(path)
                .trim_start_matches('/');
            children.entry(dir).or_default().insert(name);
            path = dir;
        }
    }
    for (dir, names) in children {
        // ルート直下の構成は指示書(README.md の表)で固定しているため数えない
        let exempt =
            dir.is_empty() || DIR_COUNT_EXEMPT.contains(&dir) || dir.contains("/tests/golden");
        if names.len() > DIR_WARN && !exempt {
            warnings.push(format!(
                "{dir}: 要素が {} 個(目安は {DIR_WARN} 個まで)",
                names.len()
            ));
        }
    }
}

fn check_names(files: &[String], errors: &mut Vec<String>) {
    for rel in files {
        for part in rel.split('/') {
            let stem = part.split('.').next().unwrap_or(part);
            if VAGUE_NAMES.contains(&stem) {
                errors.push(format!("{rel}: 役割の曖昧な名前 {part} を使わない"));
            }
        }
    }
}
