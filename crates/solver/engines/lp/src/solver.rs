//! LP エンジンのファクトリ([`LpFactory`]、ID `wingopt.lp`)とソルバー([`LpSolver`])。
//!
//! IR を `LpData` にし、パラメータを `LpConfig` に解釈して `solve_lp` で解き、結果を `SolveOutcome` にする。
//! 段階の切り替えを `Phase` イベント、最適解を `Incumbent` イベントで通知する。関連:`run.rs`、`params.rs`。

use std::time::Instant;

use wingopt_ir::{Event, EventKind, LevelResult, Model, Solution, Status, Termination};
use wingopt_solver_api::{
    Capabilities, ConfigError, Observer, ParamSpec, SolveOptions, SolveOutcome, SolveStats, Solver,
    SolverFactory, StopToken,
};

use crate::params::LpConfig;
use crate::{LpData, LpStatus, PARAMS, solve_lp};

/// LP エンジンのファクトリ。
#[derive(Debug, Clone, Copy, Default)]
pub struct LpFactory;

impl SolverFactory for LpFactory {
    fn id(&self) -> &'static str {
        "wingopt.lp"
    }

    fn params(&self) -> &'static [ParamSpec] {
        &PARAMS
    }

    fn create(&self, options: SolveOptions) -> Result<Box<dyn Solver>, ConfigError> {
        options.validate()?;
        Ok(Box::new(LpSolver { options }))
    }
}

/// LP ソルバー。
#[derive(Debug, Clone)]
struct LpSolver {
    options: SolveOptions,
}

impl Solver for LpSolver {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            continuous: true,
            linear_constraints: true,
            ..Capabilities::default()
        }
    }

    fn solve(
        &mut self,
        model: &Model,
        observer: &mut dyn Observer,
        stop: &StopToken,
    ) -> SolveOutcome {
        let start = Instant::now();
        let data = match LpData::from_model(model) {
            Ok(data) => data,
            Err(reason) => return SolveOutcome::error(reason),
        };
        let (config, resolved) = LpConfig::from_params(&self.options.params);
        let event = |work, kind| Event {
            elapsed_secs: start.elapsed().as_secs_f64(),
            work,
            nodes: None,
            kind,
        };
        let deadline = self.options.time_limit.map(|d| start + d);
        let lp = solve_lp(&data, &config, stop, deadline, |name, work| {
            let name = name.to_owned();
            observer.on_event(&event(work, EventKind::Phase { name }));
        });
        let finished = |status, termination| SolveOutcome {
            status,
            termination,
            solution: None,
            levels: Vec::new(),
            stats: SolveStats {
                work: lp.iterations,
                nodes: None,
            },
            reason: lp.reason.clone(),
            resolved: resolved.clone(),
        };
        match lp.status {
            LpStatus::Optimal | LpStatus::OptimalInexact => {
                let status = if lp.status == LpStatus::Optimal {
                    Status::Optimal
                } else {
                    Status::OptimalInexact
                };
                let solution = Solution {
                    values: lp.x.clone(),
                };
                let levels = match lp.objective {
                    Some(value) if !model.objective.levels.is_empty() => vec![LevelResult {
                        value: Some(value),
                        bound: Some(value),
                    }],
                    _ => Vec::new(),
                };
                let kind = EventKind::Incumbent {
                    solution: solution.clone(),
                    levels: levels.clone(),
                };
                observer.on_event(&event(lp.iterations, kind));
                SolveOutcome {
                    solution: Some(solution),
                    levels,
                    ..finished(status, Termination::Completed)
                }
            }
            LpStatus::Infeasible => finished(Status::Infeasible, Termination::Completed),
            LpStatus::Unbounded => finished(Status::Unbounded, Termination::Completed),
            LpStatus::InfeasibleOrUnbounded => {
                finished(Status::InfeasibleOrUnbounded, Termination::Completed)
            }
            LpStatus::Stopped(termination) => finished(Status::NotFound, termination),
            LpStatus::IterationLimit(reason) => SolveOutcome {
                reason: Some(reason),
                ..finished(Status::NotFound, Termination::IterationLimit)
            },
            LpStatus::Failed(reason) => SolveOutcome {
                reason: Some(reason),
                ..finished(Status::Error, Termination::Failed)
            },
        }
    }
}
