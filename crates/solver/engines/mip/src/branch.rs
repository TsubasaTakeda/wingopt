//! 分枝限定法の探索 [`search`]:各ノードの LP 緩和を解く。`mip.warm_start` なら親の最適基底から双対単体法で
//! 解き直し(`solve_lp_from`。presolve は切る)、そうでなければ最初から解く(ベース)。LP 緩和が数値で失敗したら
//! `relax.rs` で解き直し、それでも解けないノードは未解決として残して探索を続ける。
//!
//! 次に調べるノードは [`NodeSelection`] で選ぶ:深さ優先(最後に作ったノード、ベース)・最良優先(下界が最小の
//! ノード)・hybrid(暫定解が出るまで深さ優先、その後は最良優先)。ノードは変数の上下限だけを持つ。緩和の解で整数でない整数変数 `x_j = v` を `select.rs` の規則で選び、`x_j ≤ ⌊v⌋`(先に探す)と
//! `x_j ≥ ⌈v⌉` の 2 つに分ける。緩和の値が暫定値以上のノードは枝刈りする。値はすべて最小化の向きで扱う。
//! 暫定解があれば、ノードごとに RINS(`rins.rs`)で部分問題を解く。RINS の部分問題もこの探索で解く(ノードの上限と
//! 目的の上限を [`Limits`] で渡す)。説明と数式は `docs/book/src/techniques/mip/branch-and-bound.md`。
//! 関連:`solver.rs`、`tolerance.rs`。

use std::rc::Rc;
use std::time::Instant;

use wingopt_ir::Termination;
use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{LpConfig, LpData};

use crate::bound::BoundRounding;
use crate::heuristic::{Heuristics, rounded};
use crate::node::{Node, Parent, Solved, children, lowest, next, open_bound, root_node};
use crate::params::MipConfig;
use crate::propagate::Propagator;
use crate::relax::{Next, after_lp, solve_node};
use crate::rins::Rins;
use crate::select::Selector;
use crate::tolerance::PRUNE;

/// 探索の終わり方。
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) enum End {
    /// 全ノードを調べ終えた(暫定解があれば最適、無ければ実行不能)。
    #[default]
    Completed,
    /// 根の LP 緩和が非有界か、実行不能か非有界(MIP は実行不能か非有界)。
    InfeasibleOrUnbounded,
    /// 時間制限・中断で止まった。
    Stopped(Termination),
    /// 全ノードを調べたが、LP 緩和が解けず未解決のまま残したノードがある(最適性・実行不能性は示せていない)。
    Incomplete,
    /// LP 緩和が解けなかった(理由を添える)。
    Failed(String),
}

/// 暫定解(これまでに見つけた最良の整数解)。
#[derive(Debug, Clone)]
pub(crate) struct Incumbent {
    /// 変数の値(整数変数は丸めた値)。
    pub(crate) x: Vec<f64>,
    /// 目的値(最小化の向き)。
    pub(crate) value: f64,
}

/// 探索の結果(`Default` は、まだ何も調べていない状態)。
#[derive(Debug, Clone, Default)]
pub(crate) struct Search {
    pub(crate) end: End,
    pub(crate) incumbent: Option<Incumbent>,
    /// 途中で止まったときの、残ったノードの緩和の値の最小(最小化の向きの下界)。
    pub(crate) open_bound: Option<f64>,
    /// 解いた LP 緩和の反復回数の合計(作業量カウンタ)。
    pub(crate) iterations: u64,
    /// LP 緩和を解いたノードの数(根を含む。解かずに枝刈りしたノードは数えない)。
    pub(crate) nodes: u64,
    /// 解き直しても LP 緩和が解けなかったノードの数(未解決のまま残した)。
    pub(crate) unresolved: u64,
    /// 未解決のノードの下界の最小(無ければ `None`)。
    pub(crate) unresolved_bound: Option<f64>,
}

/// 探索の上限(元の問題では無し。RINS の部分問題で使う)。
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Limits {
    /// LP 緩和を解くノードの数の上限(達したら `Termination::IterationLimit` で止める)。
    pub(crate) nodes: Option<u64>,
    /// 目的値(最小化の向き)の上限。これ以上のノードと解は捨てる(暫定値と同じ扱い)。
    pub(crate) cutoff: Option<f64>,
}

/// 探索で使う部品。
struct Tools {
    /// 目的値が整数の刻みなら、緩和の値を切り上げた限界で枝刈りする(`mip.objective_integrality`)。
    rounding: BoundRounding,
    /// LP 緩和の解き方(`lp.*`)。解き直すときは、基底を受け渡せるよう presolve を切る(ADR 0015)。
    config: LpConfig,
    propagator: Option<Propagator>,
    heuristics: Heuristics,
    selector: Selector,
    rins: Option<Rins>,
}

impl Tools {
    fn new(data: &LpData, integer: &[bool], options: &MipConfig) -> Self {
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
        }
    }
}

/// 分枝限定法で解く。`integer[j]` は変数 j が整数(0-1 を含む)か。暫定解が更新されるたびに
/// `on_incumbent(暫定解, LP の反復回数の合計, ノード数)` を呼ぶ。
pub(crate) fn search(
    data: &LpData,
    integer: &[bool],
    options: MipConfig,
    limits: Limits,
    stop: &StopToken,
    deadline: Option<Instant>,
    mut on_incumbent: impl FnMut(&Incumbent, u64, u64),
) -> Search {
    let mut relaxation = data.clone();
    let rule = options.node_selection;
    let mut tools = Tools::new(data, integer, &options);
    let mut result = Search::default();
    let Some(root) = root_node(data, integer) else {
        return result;
    };
    // まだ調べていないノード
    let mut open = vec![root];
    let mut first = true;
    while let Some(mut node) = next(&mut open, rule, result.incumbent.is_some()) {
        if let Some(termination) = halted(&result, limits, stop, deadline) {
            result.open_bound = lowest(open_bound(&open, &node), result.unresolved_bound);
            result.end = End::Stopped(termination);
            return result;
        }
        if pruned(node.bound, best(&result, limits)) {
            continue;
        }
        // 上下限の伝播:暫定解があれば、目的値が暫定値より良いことも行として使う
        if !propagate_node(&tools, data, &mut node, best(&result, limits)) {
            continue;
        }
        relaxation.lower.clone_from(&node.lower);
        relaxation.upper.clone_from(&node.upper);
        let warm = node.basis.as_deref().filter(|_| options.warm_start);
        let solved = solve_node(&relaxation, &tools.config, warm, stop, deadline);
        let lp = solved.lp;
        result.iterations += solved.iterations;
        result.nodes += 1;
        match after_lp(lp.status, std::mem::take(&mut first)) {
            Next::Branch => {}
            Next::Skip => continue,
            // 解き直しても解けないノードは、親の下界のまま未解決として残し、探索は続ける(MIP-5)
            Next::Unresolved => {
                result.unresolved += 1;
                result.unresolved_bound = lowest(Some(node.bound), result.unresolved_bound);
                continue;
            }
            Next::Finish(end) => {
                if matches!(end, End::Stopped(_)) {
                    result.open_bound = lowest(open_bound(&open, &node), result.unresolved_bound);
                }
                result.end = end;
                return result;
            }
        }
        let value = min_objective(data, &lp.x);
        if let Some(origin) = &node.origin {
            tools.selector.record(origin, value);
        }
        let bound = tools.rounding.tighten(value);
        if pruned(bound, best(&result, limits)) {
            continue;
        }
        let at = Solved {
            lower: &node.lower,
            upper: &node.upper,
            x: &lp.x,
            value,
            basis: lp.basis.as_ref(),
        };
        let choice = tools
            .selector
            .choose(&lp.x, integer, &at, &tools.config, stop, deadline);
        result.iterations += choice.iterations;
        match choice.var {
            None => accept(
                &mut result,
                rounded(lp.x, integer),
                value,
                &mut on_incumbent,
            ),
            Some(j) => {
                try_heuristics(
                    &mut tools,
                    data,
                    integer,
                    &at,
                    &mut result,
                    &mut on_incumbent,
                    (limits, stop, deadline),
                );
                // 後に積んだ方を先に探す(最良優先でも下界が同じなら後の方)ので、x_j ≤ ⌊v⌋ を後に積む
                let parent = Parent { value, bound };
                let (up, down) = children(node, j, lp.x[j], &parent, lp.basis.map(Rc::new));
                open.push(up);
                open.push(down);
            }
        }
    }
    // 未解決のノードが、最後の暫定解でも刈れないなら、最適性(実行不能性)は示せていない
    if let Some(bound) = result.unresolved_bound
        && !pruned(bound, best(&result, limits))
    {
        result.open_bound = Some(bound);
        result.end = End::Incomplete;
    }
    result
}

/// ノードの上下限を伝播で詰める(親で分枝した変数を含む行から始める。`mip.propagation` が off なら何もしない)。
/// 暫定値(か目的の上限)`best` があれば、目的値がそれより良いことも行として使う。空になれば false。
fn propagate_node(tools: &Tools, data: &LpData, node: &mut Node, best: Option<f64>) -> bool {
    let Some(p) = &tools.propagator else {
        return true;
    };
    let cutoff = best.map(|value| tools.rounding.improving_limit(value) - data.constant);
    let changed = node.origin.map(|o| [o.var]);
    let changed = changed.as_ref().map(<[usize; 1]>::as_slice);
    p.propagate(data, &mut node.lower, &mut node.upper, changed, cutoff)
}

/// ノードの上限(`limits.nodes`)・中断・時間制限を確かめる。
fn halted(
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
fn stopped(stop: &StopToken, deadline: Option<Instant>) -> Option<Termination> {
    if stop.is_stopped() {
        Some(Termination::Interrupted)
    } else if deadline.is_some_and(|d| Instant::now() >= d) {
        Some(Termination::TimeLimit)
    } else {
        None
    }
}

/// ノード `start` でヒューリスティックを試し、見つけた点が今の暫定解より良ければ暫定解にする。続けて RINS を試す。
fn try_heuristics(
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
        (result.nodes, result.incumbent.is_some()),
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
fn try_rins(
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
    let Some(rinsed) = rins.run(data, integer, x, inc, result.nodes, (stop, deadline)) else {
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
fn accept(
    result: &mut Search,
    x: Vec<f64>,
    value: f64,
    on_incumbent: &mut impl FnMut(&Incumbent, u64, u64),
) {
    let incumbent = Incumbent { x, value };
    on_incumbent(&incumbent, result.iterations, result.nodes);
    result.incumbent = Some(incumbent);
}

/// 枝刈りに使う値:暫定値と目的の上限(`limits.cutoff`)の小さい方。
fn best(result: &Search, limits: Limits) -> Option<f64> {
    let value = result.incumbent.as_ref().map(|inc| inc.value);
    match (value, limits.cutoff) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// 下界 `bound` のノードの先に、`best`(暫定値か目的の上限)より良い解が無いか。
fn pruned(bound: f64, best: Option<f64>) -> bool {
    best.is_some_and(|value| bound >= value - PRUNE * (1.0 + value.abs()))
}

/// 最小化の向きの目的値 `cᵀx + c₀`。
fn min_objective(data: &LpData, x: &[f64]) -> f64 {
    data.constant + data.cost.iter().zip(x).map(|(c, v)| c * v).sum::<f64>()
}
