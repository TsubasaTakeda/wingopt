//! MIP エンジンのファクトリ([`MipFactory`]、ID `wingopt.mip`)とソルバー。
//!
//! IR を `LpData` と整数変数の印にし、`branch.rs` の探索で解いて結果を `SolveOutcome` にする。探索の開始を `Phase`、
//! 暫定解の更新を `Incumbent` イベントで通知する。パラメータは `params.rs`。関連:`branch.rs`。

use std::time::Instant;

use wingopt_ir::{Event, EventKind, LevelResult, Model, Solution, Status, Termination, VarKind};
use wingopt_solver_api::{
    Capabilities, ConfigError, Observer, ParamSpec, SolveOptions, SolveOutcome, SolveStats, Solver,
    SolverFactory, StopToken,
};
use wingopt_solver_lp::LpData;

use crate::branch::{End, search};
use crate::params::{MipConfig, PARAMS};

/// MIP エンジンのファクトリ。
#[derive(Debug, Clone, Copy, Default)]
pub struct MipFactory;

impl SolverFactory for MipFactory {
    fn id(&self) -> &'static str {
        "wingopt.mip"
    }

    fn params(&self) -> &'static [ParamSpec] {
        &PARAMS
    }

    fn create(&self, options: SolveOptions) -> Result<Box<dyn Solver>, ConfigError> {
        options.validate()?;
        Ok(Box::new(MipSolver { options }))
    }
}

/// MIP ソルバー。
#[derive(Debug, Clone)]
struct MipSolver {
    options: SolveOptions,
}

impl Solver for MipSolver {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            continuous: true,
            integer: true,
            binary: true,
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
            Err(reason) => return SolveOutcome::error(reason.replace("wingopt.lp", "wingopt.mip")),
        };
        let integer: Vec<bool> = model
            .vars
            .kind
            .iter()
            .map(|k| matches!(k, VarKind::Integer | VarKind::Binary))
            .collect();
        let (config, resolved) = MipConfig::from_params(&self.options.params);
        let has_objective = !model.objective.levels.is_empty();
        // 元の向きの値:sense_sign · (最小化の向きの値)
        let original = |v: f64| data.sense_sign * v;
        let level = |value: Option<f64>, bound: Option<f64>| {
            if has_objective {
                vec![LevelResult {
                    value: value.map(original),
                    bound: bound.map(original),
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
        let name = "mip.branch_and_bound".to_owned();
        observer.on_event(&event(0, 0, EventKind::Phase { name }));
        let deadline = self.options.time_limit.map(|d| start + d);
        let found = search(
            &data,
            &integer,
            config.node_selection,
            stop,
            deadline,
            |inc, work, nodes| {
                let kind = EventKind::Incumbent {
                    solution: Solution {
                        values: inc.x.clone(),
                    },
                    levels: level(Some(inc.value), None),
                };
                observer.on_event(&event(work, nodes, kind));
            },
        );
        let value = found.incumbent.as_ref().map(|inc| inc.value);
        let (status, termination, bound, reason) = match found.end {
            End::Completed if value.is_some() => {
                (Status::Optimal, Termination::Completed, value, None)
            }
            End::Completed => (Status::Infeasible, Termination::Completed, None, None),
            End::InfeasibleOrUnbounded => (
                Status::InfeasibleOrUnbounded,
                Termination::Completed,
                None,
                None,
            ),
            End::Stopped(termination) => {
                let status = if value.is_some() {
                    Status::Feasible
                } else {
                    Status::NotFound
                };
                // 残ったノードの下界と暫定値の小さい方が、全体の下界
                let bound = match (found.open_bound, value) {
                    (Some(b), Some(v)) => Some(b.min(v)),
                    (b, _) => b,
                };
                (status, termination, bound, None)
            }
            End::Failed(reason) => (Status::Error, Termination::Failed, None, Some(reason)),
        };
        let levels = if value.is_some() || bound.is_some() {
            level(value, bound)
        } else {
            Vec::new()
        };
        SolveOutcome {
            status,
            termination,
            solution: found.incumbent.map(|inc| Solution { values: inc.x }),
            levels,
            stats: SolveStats {
                work: found.iterations,
                nodes: Some(found.nodes),
            },
            reason,
            resolved,
        }
    }
}
