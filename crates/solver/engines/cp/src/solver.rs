//! CP エンジンのファクトリ([`CpFactory`]、ID `wingopt.cp`)とソルバー。
//!
//! IR を `compile.rs` で伝播子にし、`search.rs` の探索で解いて結果を `SolveOutcome` にする。探索の開始を `Phase`、
//! 暫定解の更新を `Incumbent` イベントで通知する。パラメータは `params.rs`。関連:`compile.rs`、`search.rs`。

use std::time::Instant;

use wingopt_ir::{
    ConstraintKind, Event, EventKind, LevelResult, Model, Solution, Status, Termination,
};
use wingopt_solver_api::{
    Capabilities, ConfigError, Observer, ParamSpec, SolveOptions, SolveOutcome, SolveStats, Solver,
    SolverFactory, StopToken,
};

use crate::compile::compile;
use crate::num::to_f64;
use crate::params::{CpConfig, PARAMS};
use crate::search::{End, search};

/// CP エンジンのファクトリ。
#[derive(Debug, Clone, Copy, Default)]
pub struct CpFactory;

impl SolverFactory for CpFactory {
    fn id(&self) -> &'static str {
        "wingopt.cp"
    }

    fn params(&self) -> &'static [ParamSpec] {
        &PARAMS
    }

    fn create(&self, options: SolveOptions) -> Result<Box<dyn Solver>, ConfigError> {
        options.validate()?;
        Ok(Box::new(CpSolver { options }))
    }
}

/// CP ソルバー。
#[derive(Debug, Clone)]
struct CpSolver {
    options: SolveOptions,
}

/// 対応する線形以外の制約(版 3 の全て)。
const CONSTRAINTS: [ConstraintKind; 7] = [
    ConstraintKind::AllDifferent,
    ConstraintKind::Element,
    ConstraintKind::Table,
    ConstraintKind::Clause,
    ConstraintKind::Indicator,
    ConstraintKind::NoOverlap,
    ConstraintKind::Cumulative,
];

impl Solver for CpSolver {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            integer: true,
            binary: true,
            linear_constraints: true,
            constraints: &CONSTRAINTS,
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
        let (config, resolved) = CpConfig::from_params(&self.options.params);
        let has_objective = !model.objective.levels.is_empty();
        let Ok(compiled) = compile(model, config) else {
            return outcome(Status::Infeasible, Termination::Completed, None, resolved);
        };
        let sign = compiled.objective.as_ref().map_or(1.0, |o| o.sign);
        let level = |value: Option<f64>, bound: Option<f64>| {
            if has_objective {
                vec![LevelResult {
                    value: value.map(|v| sign * v),
                    bound: bound.map(|b| sign * b),
                }]
            } else {
                Vec::new()
            }
        };
        let event = |work, nodes, kind| Event {
            elapsed_secs: start.elapsed().as_secs_f64(),
            work,
            nodes: Some(nodes),
            kind,
        };
        let name = "cp.search".to_owned();
        observer.on_event(&event(0, 0, EventKind::Phase { name }));
        let deadline = self.options.time_limit.map(|d| start + d);
        let seed = self.options.seed;
        let found = search(
            compiled,
            config,
            seed,
            stop,
            deadline,
            |inc, work, nodes| {
                let kind = EventKind::Incumbent {
                    solution: Solution {
                        values: inc.values.iter().map(|&x| to_f64(x)).collect(),
                    },
                    levels: level(Some(inc.value), None),
                };
                observer.on_event(&event(work, nodes, kind));
            },
        );
        let value = found.incumbent.as_ref().map(|inc| inc.value);
        let (status, termination, bound) = match (&found.end, value) {
            (End::Completed, Some(v)) => (Status::Optimal, Termination::Completed, Some(v)),
            (End::Completed, None) => (Status::Infeasible, Termination::Completed, None),
            (End::Stopped(t), Some(_)) => (Status::Feasible, *t, found.bound),
            (End::Stopped(t), None) => (Status::NotFound, *t, None),
        };
        let levels = if value.is_some() {
            level(value, bound)
        } else {
            Vec::new()
        };
        SolveOutcome {
            status,
            termination,
            solution: found.incumbent.map(|inc| Solution {
                values: inc.values.into_iter().map(to_f64).collect(),
            }),
            levels,
            stats: SolveStats {
                work: found.work,
                nodes: Some(found.nodes),
            },
            reason: None,
            resolved,
        }
    }
}

/// 解の無い結果。
fn outcome(
    status: Status,
    termination: Termination,
    reason: Option<String>,
    resolved: Vec<(&'static str, wingopt_solver_api::ParamValue)>,
) -> SolveOutcome {
    SolveOutcome {
        status,
        termination,
        solution: None,
        levels: Vec::new(),
        stats: SolveStats::default(),
        reason,
        resolved,
    }
}
