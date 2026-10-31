//! 求解の手順:パラメータ検証 → ソルバー作成 → Capability 照合 → 求解 → 検証 → 実行情報。
//!
//! `apps/cli/src/run.rs` と同じ手順で、将来の orchestrator クレートで 1 つにまとめる予定。
//! 関連:`verifying_observer.rs`、`solve.rs`。

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use pyo3::PyResult;
use pyo3::exceptions::PyRuntimeError;
use wingopt_ir::{Event, Model, RunInfo, VerifyMode, Violation};
use wingopt_solver_api::{
    Observer, ParamRegistry, ParamValue, RecordingObserver, SolveOptions, SolveOutcome,
    SolverFactory, StopToken,
};
use wingopt_verify::{Tolerances, check};

use crate::errors::{self, UnsupportedError};
use crate::verifying_observer::{CheckSummary, VerifyingObserver};

/// 求解の依頼。
pub struct RunRequest<'a> {
    /// 使うエンジン。
    pub engine: &'a dyn SolverFactory,
    /// スレッド数。
    pub threads: u32,
    /// 時間制限。
    pub time_limit: Option<Duration>,
    /// 乱数のシード。
    pub seed: u64,
    /// 利用者が指定したパラメータ(未検証)。
    pub params: BTreeMap<String, ParamValue>,
    /// 検証のモード。
    pub verify: VerifyMode,
}

/// 求解の結果一式。
pub struct RunResult {
    /// エンジンが返した結果。
    pub outcome: SolveOutcome,
    /// 最終解の違反。`None` は未検証(`off`、または解が無い)。
    pub violations: Option<Vec<Violation>>,
    /// 求解中のイベント。
    pub events: Vec<Event>,
    /// 実行情報。
    pub info: RunInfo,
}

/// 依頼どおりにモデルを解く。設定の誤りは `ConfigError`、非対応は `UnsupportedError` として求解前に送出する。
pub fn run(model: &Model, req: &RunRequest<'_>) -> PyResult<RunResult> {
    let registry = ParamRegistry::new(req.engine.params()).map_err(errors::config)?;
    let params = registry.validate(&req.params).map_err(errors::config)?;
    let options = SolveOptions {
        threads: req.threads,
        time_limit: req.time_limit,
        seed: req.seed,
        params: params.clone(),
    };
    let mut solver = req.engine.create(options).map_err(errors::config)?;
    solver
        .capabilities()
        .check(model)
        .map_err(|e| UnsupportedError::new_err(e.to_string()))?;

    let tol = Tolerances::default();
    let stop = StopToken::default();
    let mut recorder = RecordingObserver::default();
    let start = Instant::now();
    let (outcome, mut checks) = if req.verify == VerifyMode::All {
        let mut observer = VerifyingObserver::new(model, tol, &mut recorder);
        let outcome = solver.solve(model, &mut observer, &stop);
        (outcome, observer.summary)
    } else {
        let observer: &mut dyn Observer = &mut recorder;
        (
            solver.solve(model, observer, &stop),
            CheckSummary::default(),
        )
    };
    let solve_secs = (start.elapsed().as_secs_f64() - checks.secs).max(0.0);

    let violations = match (&outcome.solution, req.verify) {
        (Some(solution), VerifyMode::Final | VerifyMode::All) => {
            let report =
                check(model, solution, &tol).map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
            checks.secs += report.elapsed_secs;
            checks.count += 1;
            Some(report.violations)
        }
        _ => None,
    };
    // 実際に使ったパラメータ:既定値で埋めた値に、エンジンが auto などを解決した値を上書きする
    let mut used_params: BTreeMap<String, String> = params
        .iter()
        .map(|(id, v)| (id.to_owned(), v.to_string()))
        .collect();
    for (id, v) in &outcome.resolved {
        used_params.insert((*id).to_owned(), v.to_string());
    }
    let info = RunInfo {
        solver_id: req.engine.id().to_owned(),
        solve_secs,
        verify_mode: req.verify,
        verify_secs: checks.secs,
        verified_solutions: checks.count,
        invalid_solutions: checks.invalid,
        params: used_params,
    };
    Ok(RunResult {
        outcome,
        violations,
        events: recorder.events,
        info,
    })
}
