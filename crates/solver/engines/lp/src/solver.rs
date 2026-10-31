//! LP ソルバー([`LpSolver`]):標準形を作り、単体法で解き、結果を `SolveOutcome` にする。
//!
//! 段階の切り替えを `Phase` イベント、最適解を `Incumbent` イベントで通知する。作業量カウンタは反復回数。
//! 関連:`standard_form.rs`、`simplex.rs`、`factory.rs`。

use std::time::Instant;

use std::borrow::Cow;
use wingopt_ir::{Event, EventKind, LevelResult, Model, Solution, Status, Termination};

use wingopt_solver_api::{
    Capabilities, Observer, ParamKind, ParamValue, ParamValues, SolveOptions, SolveOutcome,
    SolveStats, Solver, StopToken,
};

use crate::ipm::{self, Method};
use crate::params::{ALGORITHM, IPM_METHOD, PARAMS};
use crate::run::{Limits, Outcome};
use crate::simplex;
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
        let (algorithm, resolved) = select(&self.options.params);
        let on_phase = |name: &str, work| {
            let name = name.to_owned();
            observer.on_event(&event(work, EventKind::Phase { name }));
        };
        let run = match algorithm {
            Algorithm::Simplex => simplex::solve(&sf, &limits, on_phase),
            Algorithm::Ipm(method) => ipm::solve(&sf, method, &limits, on_phase),
        };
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
            resolved: resolved.clone(),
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
            Outcome::IterationLimit(reason) => SolveOutcome {
                reason: Some(reason),
                ..finished(Status::NotFound, Termination::IterationLimit)
            },
            Outcome::Failed(reason) => SolveOutcome {
                stats,
                resolved: resolved.clone(),
                ..SolveOutcome::error(reason)
            },
        }
    }
}

/// 使うアルゴリズム。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Algorithm {
    Simplex,
    Ipm(Method),
}

/// パラメータからアルゴリズムを選び、`auto` を解決した値を返す。
fn select(params: &ParamValues) -> (Algorithm, Vec<(&'static str, ParamValue)>) {
    let mut resolved = Vec::new();
    let mut resolve = |id: &'static str, auto: &'static str| -> &'static str {
        match params.choice(id) {
            Some("auto") | None => {
                resolved.push((id, ParamValue::Enum(Cow::Borrowed(auto))));
                auto
            }
            Some(other) => PARAMS
                .iter()
                .find(|p| p.id == id)
                .and_then(|p| match p.kind {
                    ParamKind::Enum { choices } => choices.iter().copied().find(|c| *c == other),
                    _ => None,
                })
                .unwrap_or(auto),
        }
    };
    let algorithm = match resolve(ALGORITHM, "simplex") {
        "ipm" => Algorithm::Ipm(match resolve(IPM_METHOD, "path_following") {
            "affine_scaling" => Method::AffineScaling,
            _ => Method::PathFollowing,
        }),
        _ => Algorithm::Simplex,
    };
    (algorithm, resolved)
}
