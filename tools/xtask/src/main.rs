//! wingopt-xtask:開発用タスクの入口(サブコマンドの振り分け)。
//!
//! justfile から `cargo run -p wingopt-xtask -- <タスク>` で呼ぶ。wingopt の他クレートには依存せず、
//! パラメータ情報は `wingopt params` の出力から得る。各タスクの本体は同じディレクトリの各ファイルにある。

mod arch;
mod docs_check;
mod files;
mod gen_docs;
mod headers;
mod param_table;
mod params;
mod readme;
mod size;

use std::process::ExitCode;

const USAGE: &str = "使い方: xtask <arch-check [--graph] | size-check | gen-docs | docs-check | mdbook-param-table>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["arch-check"] => arch::check(),
        ["arch-check", "--graph"] => arch::graph().map(|g| println!("{g}")),
        ["size-check"] => size::check(),
        ["gen-docs"] => gen_docs::run(),
        ["docs-check"] => docs_check::run(),
        // mdBook はまず `supports <renderer>` で対応を尋ねる。HTML 以外でも表を差し込むだけなので常に対応する
        ["mdbook-param-table", "supports", _] => Ok(()),
        ["mdbook-param-table"] => param_table::run(),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
