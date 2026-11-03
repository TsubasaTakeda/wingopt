//! 局所探索エンジンのファクトリ([`LsFactory`]、ID `wingopt.ls`)とソルバー。
//!
//! IR を `compile.rs` で制約にし、`search.rs` の局所探索で解いて結果を `SolveOutcome` にする。探索の開始を `Phase`、
//! 暫定解の更新を `Incumbent` イベントで通知する。最適性は証明しない。関連:`compile.rs`、`search.rs`。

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
use crate::params::{LsConfig, PARAMS};
use crate::search::{End, search};

/// 局所探索エンジンのファクトリ。
#[derive(Debug, Clone, Copy, Default)]
pub struct LsFactory;

impl SolverFactory for LsFactory {
    fn id(&self) -> &'static str {
        "wingopt.ls"
    }

    fn params(&self) -> &'static [ParamSpec] {
        &PARAMS
    }

    fn create(&self, options: SolveOptions) -> Result<Box<dyn Solver>, ConfigError> {
        options.validate()?;
        Ok(Box::new(LsSolver { options }))
    }
}

/// 局所探索ソルバー。
#[derive(Debug, Clone)]
struct LsSolver {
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

impl Solver for LsSolver {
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
        let config = LsConfig::from_params(&self.options.params);
        let has_objective = !model.objective.levels.is_empty();
        let Ok(problem) = compile(model) else {
            return SolveOutcome {
                status: Status::Infeasible,
                termination: Termination::Completed,
                solution: None,
                levels: Vec::new(),
                stats: SolveStats::default(),
                reason: Some("整数に丸めると空の上下限を持つ変数があります".to_owned()),
                resolved: Vec::new(),
            };
        };
        let sign = problem.objective.as_ref().map_or(1.0, |o| o.sign);
        let level = |value: Option<f64>| {
            if has_objective {
                vec![LevelResult {
                    value: value.map(|v| sign * v),
                    bound: None,
                }]
            } else {
                Vec::new()
            }
        };
        let event = |work, kind| Event {
            elapsed_secs: start.elapsed().as_secs_f64(),
            work,
            nodes: None,
            kind,
        };
        let name = "ls.search".to_owned();
        observer.on_event(&event(0, EventKind::Phase { name }));
        let deadline = self.options.time_limit.map(|d| start + d);
        let seed = self.options.seed;
        let found = search(problem, config, seed, stop, deadline, |inc, it| {
            let kind = EventKind::Incumbent {
                solution: Solution {
                    values: inc.values.iter().map(|&x| to_f64(x)).collect(),
                },
                levels: level(Some(inc.value)),
            };
            observer.on_event(&event(it, kind));
        });
        let value = found.incumbent.as_ref().map(|inc| inc.value);
        let (status, termination) = match (found.end, value) {
            (End::Completed, _) => (Status::Optimal, Termination::Completed),
            (End::Stopped(t), Some(_)) => (Status::Feasible, t),
            (End::Stopped(t), None) => (Status::NotFound, t),
        };
        SolveOutcome {
            status,
            termination,
            solution: found.incumbent.map(|inc| Solution {
                values: inc.values.into_iter().map(to_f64).collect(),
            }),
            // 最適で終えたとき(目的の下界に達した)は、暫定値が限界でもある
            levels: match (value, status) {
                (Some(_), Status::Optimal) => {
                    let mut levels = level(value);
                    for l in &mut levels {
                        l.bound = l.value;
                    }
                    levels
                }
                (Some(_), _) => level(value),
                (None, _) => Vec::new(),
            },
            stats: SolveStats {
                work: found.iterations,
                nodes: None,
            },
            reason: None,
            resolved: Vec::new(),
        }
    }
}
