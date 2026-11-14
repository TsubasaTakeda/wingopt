//! MIP エンジンのファクトリ([`MipFactory`]、ID `wingopt.mip`)とソルバー。
//!
//! IR を `LpData` と整数変数の印にし、`branch.rs` の探索で解いて結果を `SolveOutcome` にする。探索の開始を `Phase`、
//! 暫定解の更新を `Incumbent` イベントで通知する。最適で終われば、LP と同じ基準で暫定解の違反を測って
//! `optimal` か `optimal_inexact` を決める(ADR 0017)。パラメータは `params.rs`。関連:`branch.rs`。

use std::borrow::Cow;
use std::time::Instant;

use wingopt_ir::{Event, EventKind, LevelResult, Model, Solution, Status, Termination, VarKind};
use wingopt_solver_api::{
    Capabilities, ConfigError, Observer, ParamSpec, ParamValue, SolveOptions, SolveOutcome,
    SolveStats, Solver, SolverFactory, StopToken,
};
use wingopt_solver_lp::LpData;

use crate::branch::{End, Search};
use crate::config::{MipConfig, Symmetry};
use crate::exactly_one::ExactlyOne;
use crate::orbitope::break_symmetry;
use crate::params::{ACCEPTED, CLIQUE_CUTS, MIR_CUTS};
use crate::path_cut::PathSeparator;
use crate::restart::search_with_restarts;

/// MIP エンジンのファクトリ。
#[derive(Debug, Clone, Copy, Default)]
pub struct MipFactory;

impl SolverFactory for MipFactory {
    fn id(&self) -> &'static str {
        "wingopt.mip"
    }

    fn params(&self) -> &'static [ParamSpec] {
        &ACCEPTED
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
        let mut data = match LpData::from_model(model) {
            Ok(data) => data,
            Err(reason) => return SolveOutcome::error(reason.replace("wingopt.lp", "wingopt.mip")),
        };
        let integer: Vec<bool> = model
            .vars
            .kind
            .iter()
            .map(|k| matches!(k, VarKind::Integer | VarKind::Binary))
            .collect();
        let (mut config, mut resolved) = MipConfig::from_params(&self.options.params);
        config.seed = self.options.seed;
        if config.symmetry != Symmetry::Off {
            // 列を入れ替えても変わらない割り当て型なら、列の並べ方を固定する(最適解は残る)
            break_symmetry(&mut data, &integer, config.symmetry == Symmetry::FixAndRows);
        }
        if config.mir_auto {
            // 在庫の経路があれば (l, S) 不等式(`mip.path_cuts`)の方が強く、混合整数丸めは密な行で LP を重くするだけ
            // なので試さない。ほかは根で試し、限界の上がり幅で残すかを決める(`add_root_cuts`)
            let paths = config.cuts.path && !PathSeparator::new(&data, &integer).is_empty();
            config.cuts.mir = !paths;
        }
        if config.clique_auto {
            // 時刻添字型(組を 2 つ丸ごと含む先行の行がある)だけで足す。彩色・箱詰め・ジョブショップでは、締めた LP が
            // 退化して重くなるだけだった
            let on = ExactlyOne::new(&data, &integer).links_groups();
            if !on {
                config.cuts.clique = None;
            } else if config.mir_auto {
                // 時刻添字型では混合整数丸めは根の限界を上げず、試すと根の切除平面の輪を 2 回やり直すことになる
                config.cuts.mir = false;
            }
            let chosen = if on { "on" } else { "off" };
            resolved.push((CLIQUE_CUTS, ParamValue::Enum(Cow::Borrowed(chosen))));
        }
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
        let found = search_with_restarts(
            &data,
            &integer,
            config,
            (stop, deadline),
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
        if config.mir_auto {
            let chosen = if found.mir_kept == Some(true) {
                "on"
            } else {
                "off"
            };
            resolved.push((MIR_CUTS, ParamValue::Enum(Cow::Borrowed(chosen))));
        }
        let value = found.incumbent.as_ref().map(|inc| inc.value);
        let (status, termination, bound, reason) = conclusion(&found, &data);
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

/// 探索の結果から (ステータス, 終了理由, 限界, 理由) を決める。最適で終わったときは、LP と同じく元の問題で
/// 暫定解の違反を測る(LP 緩和の微小な違反や整数への丸めが残りうる)。
fn conclusion(found: &Search, data: &LpData) -> (Status, Termination, Option<f64>, Option<String>) {
    let value = found.incumbent.as_ref().map(|inc| inc.value);
    match &found.end {
        // LP と同じく、最適と申告する前に元の問題で違反を測る(LP 緩和の微小な違反や整数への丸めが残りうる)
        End::Completed if let Some(inc) = &found.incumbent => {
            let violation = data.infeasibility(&inc.x);
            if violation.is_negligible() {
                (Status::Optimal, Termination::Completed, value, None)
            } else if violation.is_rounding_level() {
                let reason = format!("{}(丸め誤差程度)", violation.describe());
                (
                    Status::OptimalInexact,
                    Termination::Completed,
                    value,
                    Some(reason),
                )
            } else {
                let reason = format!("暫定解が許容を超えて違反します:{}", violation.describe());
                (Status::Error, Termination::Failed, None, Some(reason))
            }
        }
        End::Completed => (Status::Infeasible, Termination::Completed, None, None),
        End::InfeasibleOrUnbounded => (
            Status::InfeasibleOrUnbounded,
            Termination::Completed,
            None,
            None,
        ),
        End::Stopped(termination) => {
            let (status, bound) = partial(found, value);
            (status, *termination, bound, unresolved_reason(found))
        }
        // 未解決のノードが残った:暫定解と限界は返すが、結論には達していない
        // 再出発(Restart)は `restart.rs` の輪の中で扱うので、ここには来ない
        End::Incomplete | End::Restart => {
            let (status, bound) = partial(found, value);
            (status, Termination::Failed, bound, unresolved_reason(found))
        }
        End::Failed(reason) => (
            Status::Error,
            Termination::Failed,
            None,
            Some(reason.clone()),
        ),
    }
}

/// 途中で終わったときのステータスと限界(残ったノードの下界と暫定値の小さい方が、全体の下界)。
fn partial(found: &Search, value: Option<f64>) -> (Status, Option<f64>) {
    let status = if value.is_some() {
        Status::Feasible
    } else {
        Status::NotFound
    };
    let bound = match (found.open_bound, value) {
        (Some(b), Some(v)) => Some(b.min(v)),
        (b, _) => b,
    };
    (status, bound)
}

/// 未解決のノードがあれば、その数を理由に書く。
fn unresolved_reason(found: &Search) -> Option<String> {
    (found.unresolved > 0).then(|| {
        format!(
            "LP 緩和が数値の問題で解けなかったノードが {} 個あります(未解決として残しました)",
            found.unresolved
        )
    })
}
