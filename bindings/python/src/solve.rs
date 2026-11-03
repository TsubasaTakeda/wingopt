//! 求解と検証の Python 関数(`engine_ids`・`engine_param_ids`・`validate_params`・`solve`・`verify`)。
//!
//! 結果は JSON 文字列で返し、Python 側(`wingopt/log.py`)が Log に変換する。形式は CLI の
//! `wingopt solve` と同じ。関連:`run.rs`、`params.rs`、`wingopt/_core.pyi`。

use std::time::Duration;

use pyo3::prelude::*;
use pyo3::types::PyDict;
use serde_json::json;
use wingopt_ir::{Solution, VerifyMode};
use wingopt_solver_api::{ParamRegistry, SolverFactory};
use wingopt_solver_cp::CpFactory;
use wingopt_solver_lp::LpFactory;
use wingopt_solver_ls::LsFactory;
use wingopt_solver_mip::MipFactory;
use wingopt_verify::{Tolerances, check};

use crate::model::IrModel;
use crate::run::{RunRequest, run};
use crate::{errors, params};

/// 登録済みのエンジン。エンジンを追加したらここに登録する。
fn engines() -> [&'static dyn SolverFactory; 4] {
    [&LpFactory, &MipFactory, &CpFactory, &LsFactory]
}

fn find(id: &str) -> PyResult<&'static dyn SolverFactory> {
    engines()
        .into_iter()
        .find(|f| f.id() == id)
        .ok_or_else(|| errors::config(format!("未知のエンジン {id}")))
}

/// 登録済みのエンジン ID。
#[pyfunction]
pub fn engine_ids() -> Vec<&'static str> {
    engines().iter().map(|f| f.id()).collect()
}

/// エンジンのパラメータ ID。
#[pyfunction]
pub fn engine_param_ids(engine: &str) -> PyResult<Vec<&'static str>> {
    Ok(find(engine)?.params().iter().map(|p| p.id).collect())
}

/// パラメータを検証する(未知のキー・型違い・範囲外で `ConfigError`)。
#[pyfunction]
#[pyo3(signature = (engine, params = None))]
pub fn validate_params(engine: &str, params: Option<&Bound<'_, PyDict>>) -> PyResult<()> {
    let registry = ParamRegistry::new(find(engine)?.params()).map_err(errors::config)?;
    registry
        .validate(&params::from_dict(params)?)
        .map_err(errors::config)?;
    Ok(())
}

/// モデルを解き、結果を JSON 文字列で返す。求解中は GIL を手放す。
#[pyfunction]
#[pyo3(signature = (model, engine, *, threads = 1, time_limit = None, seed = 0, params = None, verify = "final"))]
#[expect(
    clippy::too_many_arguments,
    reason = "Python のキーワード引数をそのまま受け取る入口のため"
)]
pub fn solve(
    py: Python<'_>,
    model: &IrModel,
    engine: &str,
    threads: u32,
    time_limit: Option<f64>,
    seed: u64,
    params: Option<&Bound<'_, PyDict>>,
    verify: &str,
) -> PyResult<String> {
    let time_limit = match time_limit {
        Some(secs) => Some(Duration::try_from_secs_f64(secs).map_err(errors::config)?),
        None => None,
    };
    let request = RunRequest {
        engine: find(engine)?,
        threads,
        time_limit,
        seed,
        params: params::from_dict(params)?,
        verify: verify.parse::<VerifyMode>().map_err(errors::config)?,
    };
    let result = py.detach(|| run(&model.inner, &request))?;
    let o = &result.outcome;
    let value = json!({
        "status": o.status,
        "termination": o.termination,
        "reason": o.reason,
        "solution": o.solution,
        "levels": o.levels,
        "work": o.stats.work,
        "nodes": o.stats.nodes,
        "violations": result.violations,
        "events": result.events,
        "run_info": result.info,
    });
    Ok(value.to_string())
}

/// 任意の解を検証し、`{"violations": [...], "elapsed_secs": 秒}` の JSON 文字列を返す。
#[pyfunction]
pub fn verify(model: &IrModel, values: Vec<f64>) -> PyResult<String> {
    let report = check(&model.inner, &Solution { values }, &Tolerances::default())
        .map_err(errors::config)?;
    let value = json!({
        "violations": report.violations,
        "elapsed_secs": report.elapsed_secs,
    });
    Ok(value.to_string())
}
