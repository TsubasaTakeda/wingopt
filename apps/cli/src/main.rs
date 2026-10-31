//! wingopt-cli:コマンドラインツール `wingopt` の入口(引数解析と各コマンドへの振り分け)。
//!
//! 合成ルートとして全クレートを組み合わせる。各コマンドの処理は `solve_cmd.rs`・`ir_cmd.rs`・
//! `params_cmd.rs` にあり、求解の手順は `run.rs`、ファイルの読み書きは `model_file.rs` にある。

mod engines;
mod ir_cmd;
mod model_file;
mod params_cmd;
mod report;
mod run;
mod solve_cmd;
mod verifying_observer;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};

/// wingopt:最適化モデラー・ソルバー。
#[derive(Debug, Parser)]
#[command(name = "wingopt", disable_version_flag = true)]
struct Cli {
    /// バージョンと IR スキーマ版を表示する。
    #[arg(short = 'V', long)]
    version: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// モデル(.wopt / .wopt.json)を読み、解いて結果を JSON で出力する。
    Solve(solve_cmd::SolveArgs),
    /// IR ファイルを調べる・変換する。
    #[command(subcommand)]
    Ir(IrCommand),
    /// 全エンジンの登録パラメータを一覧表示する。
    Params {
        /// 出力形式。
        #[arg(long, value_enum, default_value_t = ParamsFormat::Md)]
        format: ParamsFormat,
    },
}

#[derive(Debug, Subcommand)]
enum IrCommand {
    /// コンテナのヘッダとセクション表を表示する。
    Info {
        /// .wopt ファイル。
        file: PathBuf,
    },
    /// .wopt と .wopt.json を相互に変換する(形式は拡張子で決まる)。
    Convert {
        /// 入力ファイル。
        input: PathBuf,
        /// 出力ファイル。
        output: PathBuf,
    },
}

/// `wingopt params` の出力形式。
#[derive(Debug, Clone, Copy, ValueEnum)]
enum ParamsFormat {
    /// Markdown の表(ドキュメントのパラメータ一覧の生成元)。
    Md,
    /// JSON(xtask docs-check が読む)。
    Json,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        _ if cli.version => {
            println!(
                "wingopt {} (IR schema {})",
                env!("CARGO_PKG_VERSION"),
                wingopt_ir::SCHEMA_VERSION
            );
            Ok(())
        }
        Some(Command::Solve(args)) => solve_cmd::run(&args),
        Some(Command::Ir(IrCommand::Info { file })) => ir_cmd::info(&file),
        Some(Command::Ir(IrCommand::Convert { input, output })) => ir_cmd::convert(&input, &output),
        Some(Command::Params { format }) => {
            params_cmd::print(format);
            Ok(())
        }
        None => {
            eprintln!("サブコマンドを指定してください(wingopt --help で一覧)");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("エラー: {message}");
            ExitCode::FAILURE
        }
    }
}
