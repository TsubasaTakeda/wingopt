//! ソースファイルの先頭に役割の説明があるかを検査する(`size-check` の一部)。
//!
//! Rust は `//!`、Python は モジュール docstring、JavaScript は `//`、シェルはシバンの次の `#` 行。
//! 関連:`size.rs`。

use crate::files;

/// ソースファイルの先頭の説明を検査する。
pub fn check(files: &[String], errors: &mut Vec<String>) -> Result<(), String> {
    for rel in files {
        if files::is_generated(rel) {
            continue;
        }
        let Some(rule) = rule_for(rel) else {
            continue;
        };
        let text = files::read(rel)?;
        let mut lines = text.lines();
        let ok = match rule {
            Rule::Rust => lines.next().is_some_and(|l| l.starts_with("//!")),
            Rule::Python => lines.next().is_some_and(|l| l.starts_with("\"\"\"")),
            Rule::Js => lines.next().is_some_and(|l| l.starts_with("//")),
            Rule::Shell => lines.nth(1).is_some_and(|l| l.starts_with('#')),
        };
        if !ok {
            errors.push(format!(
                "{rel}: 先頭にファイルの役割の説明がありません({})",
                rule.hint()
            ));
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Rule {
    Rust,
    Python,
    Js,
    Shell,
}

impl Rule {
    fn hint(self) -> &'static str {
        match self {
            Self::Rust => "1 行目を //! で始める",
            Self::Python => "1 行目をモジュール docstring にする",
            Self::Js => "1 行目を // コメントにする",
            Self::Shell => "2 行目を # コメントにする",
        }
    }
}

fn rule_for(rel: &str) -> Option<Rule> {
    let ext = files::extension(rel);
    match ext {
        "rs" => Some(Rule::Rust),
        "py" | "pyi" => Some(Rule::Python),
        "js" | "mjs" => Some(Rule::Js),
        "sh" => Some(Rule::Shell),
        _ => None,
    }
}
