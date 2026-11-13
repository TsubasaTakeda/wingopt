//! 暫定解を探すヒューリスティック([`Heuristics`]):ノードの LP 緩和の解から、元の問題の実行可能解を作る。
//!
//! 毎ノード試す丸め(O(非ゼロの数))は 2 つ:最も近い整数に丸める(`mip.rounding`)と、ロックの無い向きに丸める
//! (`mip.lock_rounding`、`locks.rs`)。根と `FIX_AND_RESOLVE_INTERVAL` ノードごとに、整数変数を固定して連続変数の
//! LP を解き直す(`mip.fix_and_resolve`、`fix_resolve.rs`)。見つけた点は 1-opt で改善する(`mip.one_opt`、`one_opt.rs`)。説明は `docs/book/src/techniques/mip/heuristics.md`。
//! 関連:`branch.rs`(使う側)、`tolerance.rs`。

use std::cell::Cell;
use std::time::Instant;

use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{LpConfig, LpData};

use crate::config::{HeuristicOptions, MipConfig};
use crate::dive::dive;
use crate::fix_propagate::fix_and_propagate;
use crate::fix_resolve::fix_and_resolve;
use crate::locks::Locks;
use crate::node::Solved;
use crate::one_opt::Columns;
use crate::propagate::Propagator;
use crate::tolerance::{
    DIVE_BACKTRACKS, DIVE_INTERVAL, DIVE_INTERVAL_FIRST, FIX_AND_RESOLVE_INTERVAL,
    FIX_PROPAGATE_MAX_INTERVAL, INTEGRALITY, ROUNDING_FEASIBILITY,
};

/// 整数変数の値を最も近い整数に丸める。
pub(crate) fn rounded(mut x: Vec<f64>, integer: &[bool]) -> Vec<f64> {
    for (v, _) in x.iter_mut().zip(integer).filter(|(_, is_int)| **is_int) {
        *v = v.round();
    }
    x
}

/// 点 `point` が元の問題(`data` の上下限と制約)で実行可能ならその点を返す。
pub(crate) fn feasible(data: &LpData, point: Vec<f64>) -> Option<Vec<f64>> {
    let within = |v: f64, lo: f64, up: f64| {
        v >= lo - ROUNDING_FEASIBILITY * (1.0 + lo.abs())
            && v <= up + ROUNDING_FEASIBILITY * (1.0 + up.abs())
    };
    let bounds_ok = point
        .iter()
        .zip(data.lower.iter().zip(&data.upper))
        .all(|(&v, (&lo, &up))| within(v, lo, up));
    let rows_ok = (0..data.rows.len()).all(|i| {
        within(
            data.rows.evaluate(i, &point),
            data.row_lower[i],
            data.row_upper[i],
        )
    });
    (bounds_ok && rows_ok).then_some(point)
}

/// ヒューリスティックの設定と、前もって数えたロック。
pub(crate) struct Heuristics {
    options: HeuristicOptions,
    locks: Locks,
    /// 1-opt の列の表(`mip.one_opt` のときだけ)。
    columns: Option<Columns>,
    /// 解き直しの LP の解き方(presolve あり。基底は受け渡さない)。
    lp: LpConfig,
    /// 飛び込みと固定と伝播の伝播(`mip.diving` か `mip.fix_propagate` のときだけ)。
    propagator: Option<Propagator>,
    /// 飛び込みの LP の解き方(presolve を切り、基底を受け渡す。`mip.diving` のときだけ)。
    diving: Option<LpConfig>,
    /// 固定と伝播を次に試すノードと、その間隔(良い解が見つからなければ倍にし、見つかれば戻す)。
    fix_propagate_at: Cell<(u64, u64)>,
}

/// 見つけた点(最小化の向きの目的値が最小のもの)と、使った LP の反復回数。
pub(crate) struct Found {
    pub(crate) point: Option<(Vec<f64>, f64)>,
    pub(crate) iterations: u64,
}

impl Heuristics {
    pub(crate) fn new(data: &LpData, integer: &[bool], options: &MipConfig) -> Self {
        Self {
            options: options.heuristics,
            locks: Locks::new(data),
            columns: options
                .heuristics
                .improvement
                .one_opt
                .then(|| Columns::new(data, integer)),
            lp: options.lp,
            propagator: (options.heuristics.diving || options.heuristics.rounding.propagate)
                .then(|| Propagator::new(data, integer, options.pruning.exactly_one)),
            diving: options.heuristics.diving.then(|| {
                let mut config = options.lp;
                config.presolve.enabled = false;
                config
            }),
            fix_propagate_at: Cell::new((1, DIVE_INTERVAL_FIRST)),
        }
    }

    /// ノード `at`(`nodes` 番目のノード。1 が根)の緩和の解から実行可能解を探す。`has_incumbent` は暫定解が
    /// あるか(`mip.dive_backtracking` なら、無い間は飛び込みを `DIVE_INTERVAL_FIRST` ノードごとに試す)。
    pub(crate) fn run(
        &self,
        data: &LpData,
        integer: &[bool],
        (nodes, has_incumbent, cutoff): (u64, bool, Option<f64>),
        at: &Solved<'_>,
        stop: &StopToken,
        deadline: Option<Instant>,
    ) -> Found {
        let x = at.x;
        let mut found = Found {
            point: None,
            iterations: 0,
        };
        let mut offer = |point: Option<Vec<f64>>| {
            if let Some(mut point) = point {
                // 1-opt で改善し、改善した点も元の問題で確かめる(駄目なら改善前の点)
                if let Some(columns) = &self.columns {
                    let mut better = point.clone();
                    columns.improve(data, &mut better);
                    if let Some(better) = feasible(data, better) {
                        point = better;
                    }
                }
                let value = data.constant
                    + data
                        .cost
                        .iter()
                        .zip(&point)
                        .map(|(c, v)| c * v)
                        .sum::<f64>();
                if found.point.as_ref().is_none_or(|(_, best)| value < *best) {
                    found.point = Some((point, value));
                }
            }
        };
        if self.options.rounding.nearest {
            offer(feasible(data, rounded(x.to_vec(), integer)));
        }
        if self.options.rounding.locks {
            offer(feasible(data, self.lock_rounded(x, integer)));
        }
        if self.options.fix_and_resolve
            && (nodes == 1 || nodes.is_multiple_of(FIX_AND_RESOLVE_INTERVAL))
        {
            let resolved = fix_and_resolve(data, x, integer, &self.locks, &self.lp, stop, deadline);
            found.iterations += resolved.iterations;
            offer(resolved.point);
        }
        // 固定と伝播は 10 ノードごとから始め、暫定解より良い点が見つからなければ間隔を倍にする
        // (`FIX_PROPAGATE_MAX_INTERVAL` まで)。暫定解より良いことを伝播に使う
        let (next, interval) = self.fix_propagate_at.get();
        if self.options.rounding.propagate
            && let Some(propagator) = &self.propagator
            && nodes >= next
        {
            let fixed = fix_and_propagate(
                data,
                integer,
                propagator,
                (at, cutoff),
                &self.lp,
                (stop, deadline),
            );
            found.iterations += fixed.iterations;
            // 伝播で暫定値より良いことを使っても、連続変数の LP で暫定値より悪くなることがある(施設配置など、費用が
            // 連続変数にある問題)。良くなったときだけ間隔を戻す
            let improved = fixed.point.as_ref().is_some_and(|p| {
                let value: f64 = data.cost.iter().zip(p).map(|(c, v)| c * v).sum();
                cutoff.is_none_or(|limit| value <= limit)
            });
            let interval = if improved {
                DIVE_INTERVAL_FIRST
            } else {
                (interval * 2).min(FIX_PROPAGATE_MAX_INTERVAL)
            };
            self.fix_propagate_at.set((nodes + interval, interval));
            offer(fixed.point);
        }
        if let (Some(propagator), Some(config)) = (&self.propagator, &self.diving)
            && (nodes == 1
                || nodes.is_multiple_of(if has_incumbent || !self.options.dive_backtracking {
                    DIVE_INTERVAL
                } else {
                    DIVE_INTERVAL_FIRST
                }))
        {
            let dived = dive(
                data,
                integer,
                propagator,
                at,
                config,
                if self.options.dive_backtracking {
                    DIVE_BACKTRACKS
                } else {
                    0
                },
                (stop, deadline),
            );
            found.iterations += dived.iterations;
            offer(dived.point.and_then(|p| feasible(data, p)));
        }
        found
    }

    /// 整数でない整数変数を、ロックの無い向きに丸めた点(連続変数はそのまま)。
    fn lock_rounded(&self, x: &[f64], integer: &[bool]) -> Vec<f64> {
        round_fractional(x, integer, |j, v| self.locks.round(j, v))
    }
}

/// 整数でない整数変数を `round(j, v)` で丸めた点。整数の値(誤差の内)の整数変数は丸め、連続変数はそのまま。
pub(crate) fn round_fractional(
    x: &[f64],
    integer: &[bool],
    round: impl Fn(usize, f64) -> f64,
) -> Vec<f64> {
    x.iter()
        .enumerate()
        .map(|(j, &v)| {
            if !integer[j] {
                v
            } else if (v - v.round()).abs() <= INTEGRALITY {
                v.round()
            } else {
                round(j, v)
            }
        })
        .collect()
}
