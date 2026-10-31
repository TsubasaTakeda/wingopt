//! LP ソルバー([`LpSolver`]):標準形を作り、単体法で解き、結果を `SolveOutcome` にする。
//!
//! 段階の切り替えを `Phase` イベント、最適解を `Incumbent` イベントで通知する。作業量カウンタは反復回数。
//! 関連:`standard_form.rs`、`simplex.rs`、`factory.rs`。

use std::time::Instant;

use wingopt_ir::{Event, EventKind, LevelResult, Model, Solution, Status, Termination};
use wingopt_solver_api::{
    Capabilities, Observer, SolveOptions, SolveOutcome, SolveStats, Solver, StopToken,
};

use crate::simplex::{self, Limits, Outcome};
use crate::standard_form::StandardForm;

/// LP ソルバー。
#[derive(Debug, Clone)]
pub(crate) struct LpSolver {
    options: SolveOptions,
}

impl LpSolver {
    pub(crate) fn new(options: SolveOptions) -> Self {
        Self { options }
    }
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
        let sf = match StandardForm::from_model(model) {
            Ok(sf) => sf,
            Err(reason) => return SolveOutcome::error(reason),
        };
        let limits = Limits {
            deadline: self.options.time_limit.map(|d| start + d),
            stop,
        };
        let event = |work, kind| Event {
            elapsed_secs: start.elapsed().as_secs_f64(),
            work,
            kind,
        };
        let run = simplex::solve(&sf, &limits, |name, work| {
            let name = name.to_owned();
            observer.on_event(&event(work, EventKind::Phase { name }));
        });
        let stats = SolveStats {
            work: run.iterations,
        };
        let finished = |status, termination| SolveOutcome {
            status,
            termination,
            solution: None,
            levels: Vec::new(),
            stats,
            reason: None,
        };
        match run.outcome {
            Outcome::Optimal => {
                let solution = Solution {
                    values: run.x[..sf.structurals].to_vec(),
                };
                let value = sf.objective_value(&run.x);
                let levels = if model.objective.levels.is_empty() {
                    Vec::new()
                } else {
                    vec![LevelResult {
                        value: Some(value),
                        bound: Some(value),
                    }]
                };
                let kind = EventKind::Incumbent {
                    solution: solution.clone(),
                    levels: levels.clone(),
                };
                observer.on_event(&event(run.iterations, kind));
                SolveOutcome {
                    solution: Some(solution),
                    levels,
                    ..finished(Status::Optimal, Termination::Completed)
                }
            }
            Outcome::Infeasible => finished(Status::Infeasible, Termination::Completed),
            Outcome::Unbounded => finished(Status::Unbounded, Termination::Completed),
            Outcome::Stopped(termination) => finished(Status::NotFound, termination),
            Outcome::Failed(reason) => SolveOutcome {
                stats,
                ..SolveOutcome::error(reason)
            },
        }
    }
}
