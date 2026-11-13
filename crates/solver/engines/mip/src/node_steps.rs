//! 分枝限定法のノードごとの手続き:探索で使う部品([`Tools`])、ノードの LP 緩和を解く・上下限を伝播する・
//! ヒューリスティックと RINS を試す・暫定解を受け入れる・枝刈りと停止を判定する・根の切除平面を足す。
//! 探索の流れは `branch.rs`。関連:`relax.rs`、`heuristic.rs`、`rins.rs`、`cuts.rs`。

use std::rc::Rc;
use std::time::Instant;

use wingopt_ir::Termination;
use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{LpConfig, LpData, LpSolution};

use crate::bound::BoundRounding;
use crate::branch::{Incumbent, Limits, Search};
use crate::config::MipConfig;
use crate::cuts::{CutKinds, root_cuts};
use crate::fix_resolve::polish;
use crate::heuristic::{Heuristics, rounded};
use crate::node::{Node, Solved};
use crate::propagate::Propagator;
use crate::reduced_fix::fix_by_reduced_costs;
use crate::relax::{NodeLp, solve_node};
use crate::rins::Rins;
use crate::select::Selector;
use crate::tolerance::{MIR_AUTO_MIN_GAIN, PRUNE};

/// 探索で使う部品。
pub(crate) struct Tools {
    /// 目的値が整数の刻みなら、緩和の値を切り上げた限界で枝刈りする(`mip.objective_integrality`)。
    pub(crate) rounding: BoundRounding,
    /// LP 緩和の解き方(`lp.*`)。解き直すときは、基底を受け渡せるよう presolve を切る(ADR 0015)。
    pub(crate) config: LpConfig,
    pub(crate) propagator: Option<Propagator>,
    pub(crate) heuristics: Heuristics,
    pub(crate) selector: Selector,
    pub(crate) rins: Option<Rins>,
    /// 暫定解があれば、ノードの被約費用で整数変数の幅を詰める(`mip.reduced_cost_fixing`)。
    pub(crate) reduced_cost_fixing: bool,
}

impl Tools {
    pub(crate) fn new(data: &LpData, integer: &[bool], options: &MipConfig) -> Self {
        let mut config = options.lp;
        config.presolve.enabled = !options.warm_start;
        Self {
            rounding: BoundRounding::new(data, integer, options.pruning.objective_integrality),
            config,
            propagator: options
                .pruning
                .propagation
                .then(|| Propagator::new(data, integer, options.pruning.exactly_one)),
            heuristics: Heuristics::new(data, integer, options),
            selector: Selector::new(data, options.branching),
            rins: options
                .heuristics
                .improvement
                .rins
                .then(|| Rins::new(options)),
            reduced_cost_fixing: options.tightening.reduced_cost_fixing,
        }
    }
}

/// ノードの上下限で LP 緩和を解く(`mip.warm_start` なら親の基底から)。
pub(crate) fn relax_node(
    relaxation: &mut LpData,
    node: &Node,
    tools: &Tools,
    options: &MipConfig,
    (stop, deadline): (&StopToken, Option<Instant>),
) -> NodeLp {
    relaxation.lower.clone_from(&node.lower);
    relaxation.upper.clone_from(&node.upper);
    let warm = node.basis.as_deref().filter(|_| options.warm_start);
    solve_node(relaxation, &tools.config, warm, stop, deadline)
}

/// 切除平面の種類(`mip.cover_cuts` など)のどれかが使えるなら根で切除平面を足し、行を足した LP を返す(根の基底も合わせる)。
/// 使える種類が無ければ(経路の無い問題の `mip.path_cuts` だけなど)`None`。
pub(crate) fn add_root_cuts(
    data: &LpData,
    integer: &[bool],
    options: &MipConfig,
    root: &mut Node,
    result: &mut Search,
    limits: (&StopToken, Option<Instant>),
) -> Option<LpData> {
    if !options.cuts.any() {
        return None;
    }
    let mut config = options.lp;
    config.presolve.enabled = !options.warm_start;
    let cuts = |kinds| {
        root_cuts(
            data.clone(),
            integer,
            (&root.lower, &root.upper),
            &config,
            kinds,
            limits,
        )
    };
    let mut cut = cuts(options.cuts)?;
    if options.mir_auto && options.cuts.mir {
        // auto:混合整数丸めを試し、根の限界が `MIR_AUTO_MIN_GAIN` 以上上がらなければ、混合整数丸めなしで足し直す
        // (行が増えて全てのノードの LP が重くなるだけなので)。試した分の反復回数も数える
        let kept = cut.gain >= MIR_AUTO_MIN_GAIN;
        result.mir_kept = Some(kept);
        if !kept {
            result.iterations += cut.iterations;
            let without = CutKinds {
                mir: false,
                ..options.cuts
            };
            cut = cuts(without)?;
        }
    }
    result.iterations += cut.iterations;
    root.basis = cut.basis.map(Rc::new);
    Some(cut.data)
}

/// ノードの上下限を伝播で詰める(親で分枝した変数を含む行から始める。`mip.propagation` が off なら何もしない)。
/// 暫定値(か目的の上限)`best` があれば、目的値がそれより良いことも行として使う。空になれば false。
pub(crate) fn propagate_node(
    tools: &Tools,
    data: &LpData,
    node: &mut Node,
    best: Option<f64>,
) -> bool {
    let Some(p) = &tools.propagator else {
        return true;
    };
    let cutoff = best.map(|value| tools.rounding.improving_limit(value) - data.constant);
    let changed = node.origin.map(|o| [o.var]);
    let changed = changed.as_ref().map(<[usize; 1]>::as_slice);
    p.propagate(data, &mut node.lower, &mut node.upper, changed, cutoff)
}

/// LP 緩和を解いたノード `node`(緩和 `lp`、最小化の向きの値 `value`)の後始末:分枝で作った子なら擬似費用に記録し、
/// 目的値の整数性で切り上げた下界を返す。暫定値(か目的の上限)`best` で刈れるなら `None`。刈れなければ、被約費用で
/// 整数変数の上下限を詰める(`mip.reduced_cost_fixing`。詰めた上下限は子に引き継がれる)。
pub(crate) fn settle(
    tools: &mut Tools,
    node: &mut Node,
    integer: &[bool],
    (lp, value): (&LpSolution, f64),
    best: Option<f64>,
) -> Option<f64> {
    if let Some(origin) = &node.origin {
        tools.selector.record(origin, value);
    }
    let bound = tools.rounding.tighten(value);
    if pruned(bound, best) {
        return None;
    }
    if let Some(b) = best.filter(|_| tools.reduced_cost_fixing) {
        let room = tools.rounding.improving_limit(b) - value;
        let bounds = (node.lower.as_mut_slice(), node.upper.as_mut_slice());
        fix_by_reduced_costs(bounds, integer, (&lp.x, &lp.reduced_costs), room);
    }
    Some(bound)
}

/// ノードの上限(`limits.nodes`)・中断・時間制限を確かめる。
pub(crate) fn halted(
    result: &Search,
    limits: Limits,
    stop: &StopToken,
    deadline: Option<Instant>,
) -> Option<Termination> {
    if limits.nodes.is_some_and(|n| result.nodes >= n) {
        return Some(Termination::IterationLimit);
    }
    stopped(stop, deadline)
}

/// 中断・時間制限を確かめる。
pub(crate) fn stopped(stop: &StopToken, deadline: Option<Instant>) -> Option<Termination> {
    if stop.is_stopped() {
        Some(Termination::Interrupted)
    } else if deadline.is_some_and(|d| Instant::now() >= d) {
        Some(Termination::TimeLimit)
    } else {
        None
    }
}

/// ノード `start` でヒューリスティックを試し、見つけた点が今の暫定解より良ければ暫定解にする。続けて RINS を試す。
pub(crate) fn try_heuristics(
    tools: &mut Tools,
    data: &LpData,
    integer: &[bool],
    start: &Solved<'_>,
    result: &mut Search,
    on_incumbent: &mut impl FnMut(&Incumbent, u64, u64),
    (limits, stop, deadline): (Limits, &StopToken, Option<Instant>),
) {
    let found = tools.heuristics.run(
        data,
        integer,
        (
            result.nodes,
            result.incumbent.is_some(),
            best(result, limits).map(|v| tools.rounding.improving_limit(v) - data.constant),
        ),
        start,
        stop,
        deadline,
    );
    result.iterations += found.iterations;
    if let Some((x, value)) = found.point
        && !pruned(value, best(result, limits))
    {
        accept(result, x, value, on_incumbent);
    }
    try_rins(
        &mut tools.rins,
        data,
        integer,
        start.x,
        result,
        on_incumbent,
        (limits, stop, deadline),
    );
}

/// 暫定解があれば、ノードの緩和の解 `x` で RINS を試し、見つけた点が暫定解より良ければ暫定解にする。
pub(crate) fn try_rins(
    rins: &mut Option<Rins>,
    data: &LpData,
    integer: &[bool],
    x: &[f64],
    result: &mut Search,
    on_incumbent: &mut impl FnMut(&Incumbent, u64, u64),
    (limits, stop, deadline): (Limits, &StopToken, Option<Instant>),
) {
    let (Some(rins), Some(inc)) = (rins.as_mut(), result.incumbent.as_ref()) else {
        return;
    };
    let Some(rinsed) = rins.run(
        data,
        integer,
        x,
        inc,
        (result.nodes, result.iterations),
        (stop, deadline),
    ) else {
        return;
    };
    result.iterations += rinsed.iterations;
    if let Some((x, value)) = rinsed.point
        && !pruned(value, best(result, limits))
    {
        accept(result, x, value, on_incumbent);
    }
}

/// 点 `x`(目的値 `value`)を暫定解にし、`on_incumbent` に知らせる。
pub(crate) fn accept(
    result: &mut Search,
    x: Vec<f64>,
    value: f64,
    on_incumbent: &mut impl FnMut(&Incumbent, u64, u64),
) {
    let incumbent = Incumbent { x, value };
    on_incumbent(&incumbent, result.iterations, result.nodes);
    result.incumbent = Some(incumbent);
}

/// 整数になった LP 緩和の解 `x`(目的値 `value`)を暫定解にする。整数変数を丸めた点が行を破れば、整数変数を固定して
/// 連続変数を解き直した点にする(解き直せなければ丸めた点のまま)。
pub(crate) fn accept_integral(
    tools: &Tools,
    data: &LpData,
    integer: &[bool],
    (x, value): (Vec<f64>, f64),
    result: &mut Search,
    on_incumbent: &mut impl FnMut(&Incumbent, u64, u64),
    (stop, deadline): (&StopToken, Option<Instant>),
) {
    let point = rounded(x, integer);
    if data.infeasibility(&point).is_negligible() {
        accept(result, point, value, on_incumbent);
        return;
    }
    let polished = polish(data, &point, integer, &tools.config, stop, deadline);
    result.iterations += polished.iterations;
    match polished.point {
        Some(better) => {
            let polished_value = min_objective(data, &better);
            accept(result, better, polished_value, on_incumbent);
        }
        None => accept(result, point, value, on_incumbent),
    }
}

/// 枝刈りに使う値:暫定値と目的の上限(`limits.cutoff`)の小さい方。
pub(crate) fn best(result: &Search, limits: Limits) -> Option<f64> {
    let value = result.incumbent.as_ref().map(|inc| inc.value);
    match (value, limits.cutoff) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// 下界 `bound` のノードの先に、`best`(暫定値か目的の上限)より良い解が無いか。
pub(crate) fn pruned(bound: f64, best: Option<f64>) -> bool {
    best.is_some_and(|value| bound >= value - PRUNE * (1.0 + value.abs()))
}

/// 最小化の向きの目的値 `cᵀx + c₀`。
pub(crate) fn min_objective(data: &LpData, x: &[f64]) -> f64 {
    data.constant + data.cost.iter().zip(x).map(|(c, v)| c * v).sum::<f64>()
}
