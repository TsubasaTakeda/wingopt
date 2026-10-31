//! `arch-check`:`.config/architecture.toml` の依存ルールと cargo metadata を照合する。
//!
//! `--graph` では内部クレートの依存グラフを Mermaid で出力する(`gen-docs` も使う)。
//! 関連:`.config/architecture.toml`、`gen_docs.rs`。

use std::collections::{BTreeMap, BTreeSet};

use cargo_metadata::{DependencyKind, Metadata, MetadataCommand};
use serde::Deserialize;

use crate::files;

#[derive(Debug, Deserialize)]
struct Architecture {
    crates: BTreeMap<String, CrateRule>,
}

#[derive(Debug, Deserialize)]
struct CrateRule {
    layer: String,
    allow: Vec<String>,
}

/// 内部依存の 1 本(依存元、依存先、種類)。
struct Edge {
    from: String,
    to: String,
    kind: DependencyKind,
}

fn load() -> Result<(Architecture, Metadata), String> {
    let text = files::read(".config/architecture.toml")?;
    let arch = toml::from_str(&text).map_err(|e| format!("architecture.toml: {e}"))?;
    let metadata = MetadataCommand::new()
        .manifest_path(files::root().join("Cargo.toml"))
        .no_deps()
        .exec()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    Ok((arch, metadata))
}

/// ワークスペース内クレート間の依存をすべて列挙する(自分自身への依存は除く)。
fn internal_edges(metadata: &Metadata) -> Vec<Edge> {
    let members: BTreeSet<&str> = metadata
        .workspace_packages()
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    let mut edges = Vec::new();
    for package in metadata.workspace_packages() {
        for dep in &package.dependencies {
            if members.contains(dep.name.as_str()) && dep.name != package.name.as_str() {
                edges.push(Edge {
                    from: package.name.to_string(),
                    to: dep.name.clone(),
                    kind: dep.kind,
                });
            }
        }
    }
    edges
}

/// 依存ルールを検査し、違反をすべて列挙して失敗する。
pub fn check() -> Result<(), String> {
    let (arch, metadata) = load()?;
    let mut errors = Vec::new();
    let members: BTreeSet<String> = (metadata.workspace_packages().iter())
        .map(|p| p.name.to_string())
        .collect();
    for name in &members {
        if !arch.crates.contains_key(name) {
            errors.push(format!(
                "{name} が .config/architecture.toml に登録されていません"
            ));
        }
    }
    for name in arch.crates.keys() {
        if !members.contains(name) {
            errors.push(format!(
                "{name} は architecture.toml にあるがワークスペースに存在しません"
            ));
        }
    }
    for edge in internal_edges(&metadata) {
        let Some(rule) = arch.crates.get(&edge.from) else {
            continue;
        };
        let allowed = rule.allow.iter().any(|a| a == "*" || *a == edge.to);
        if !allowed {
            errors.push(format!(
                "{} ({}) → {} ({:?} 依存) は許可されていません",
                edge.from, rule.layer, edge.to, edge.kind
            ));
        }
    }
    if errors.is_empty() {
        println!(
            "arch-check: {} クレートの依存ルールを満たしています",
            members.len()
        );
        Ok(())
    } else {
        Err(format!(
            "arch-check に失敗しました:\n  {}",
            errors.join("\n  ")
        ))
    }
}

/// 通常依存のグラフを Mermaid の flowchart で返す(開発ツール層は除く)。
pub fn graph() -> Result<String, String> {
    let (arch, metadata) = load()?;
    let is_tool = |name: &str| arch.crates.get(name).is_some_and(|r| r.layer == "tool");
    let id = |name: &str| name.replace('-', "_");
    let mut lines = vec!["flowchart TD".to_owned()];
    for package in metadata.workspace_packages() {
        let name = package.name.as_str();
        if !is_tool(name) {
            lines.push(format!("    {}[\"{name}\"]", id(name)));
        }
    }
    let mut edges: Vec<_> = internal_edges(&metadata)
        .into_iter()
        .filter(|e| e.kind == DependencyKind::Normal && !is_tool(&e.from))
        .map(|e| format!("    {} --> {}", id(&e.from), id(&e.to)))
        .collect();
    edges.sort();
    lines.extend(edges);
    Ok(lines.join("\n"))
}
