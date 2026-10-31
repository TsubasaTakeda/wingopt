//! `wingopt solve`:引数を求解の依頼に変換し、結果を JSON で標準出力に書く。
//!
//! パラメータ `--param ID=値` の値はパラメータの型に合わせて解釈する。
//! 関連:`run.rs`、`report.rs`、`model_file.rs`。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use clap::Args;
use wingopt_ir::VerifyMode;
use wingopt_solver_api::{ParamKind, ParamSpec, ParamValue};

use crate::run::{RunRequest, run as run_solve};
use crate::{engines, model_file, report};

/// `wingopt solve` の引数。
#[derive(Debug, Args)]
pub struct SolveArgs {
    /// モデルファイル(.wopt / .wopt.json)。
    file: PathBuf,
    /// エンジン ID。
    #[arg(long, default_value = engines::DEFAULT_ENGINE)]
    engine: String,
    /// 検証のモード(off / final / all)。
    #[arg(long, default_value = "final")]
    verify: VerifyMode,
    /// スレッド数。
    #[arg(long, default_value_t = 1)]
    threads: u32,
    /// 時間制限(秒)。
    #[arg(long)]
    time_limit: Option<f64>,
    /// 乱数のシード。
    #[arg(long, default_value_t = 0)]
    seed: u64,
    /// パラメータ(`ID=値`、複数指定可)。
    #[arg(long = "param", value_name = "ID=VALUE")]
    params: Vec<String>,
}

/// 求解して結果を出力する。
pub fn run(args: &SolveArgs) -> Result<(), String> {
    let engine = engines::find(&args.engine)?;
    let mut params = BTreeMap::new();
    for text in &args.params {
        let (id, value) = parse_param(engine.params(), text)?;
        params.insert(id, value);
    }
    let time_limit = match args.time_limit {
        Some(secs) => {
            Some(Duration::try_from_secs_f64(secs).map_err(|e| format!("--time-limit: {e}"))?)
        }
        None => None,
    };
    let model = model_file::read(&args.file)?;
    let request = RunRequest {
        engine,
        threads: args.threads,
        time_limit,
        seed: args.seed,
        params,
        verify: args.verify,
    };
    let result = run_solve(&model, &request)?;
    let text =
        serde_json::to_string_pretty(&report::to_json(&result)).map_err(|e| e.to_string())?;
    println!("{text}");
    Ok(())
}

/// `ID=値` を解釈する。未知の ID は文字列のまま渡し、レジストリの検証でエラーにする。
fn parse_param(specs: &[ParamSpec], text: &str) -> Result<(String, ParamValue), String> {
    let (id, raw) = text
        .split_once('=')
        .ok_or_else(|| format!("--param は ID=値 の形式です: {text}"))?;
    let bad = |expected: &str| format!("パラメータ {id} は {expected} です: {raw}");
    let kind = specs.iter().find(|s| s.id == id).map(|s| s.kind);
    let value = match kind {
        Some(ParamKind::Feature) => match raw {
            "on" | "true" => ParamValue::Feature(true),
            "off" | "false" => ParamValue::Feature(false),
            _ => return Err(bad("on / off")),
        },
        Some(ParamKind::Int { .. }) => ParamValue::Int(raw.parse().map_err(|_| bad("整数"))?),
        Some(ParamKind::Float { .. }) => ParamValue::Float(raw.parse().map_err(|_| bad("実数"))?),
        Some(ParamKind::Enum { .. }) | None => ParamValue::Enum(raw.to_owned().into()),
    };
    Ok((id.to_owned(), value))
}
