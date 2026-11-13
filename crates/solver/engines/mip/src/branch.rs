//! 分枝限定法の探索 [`search`]:各ノードの LP 緩和を解く。`mip.warm_start` なら親の最適基底から双対単体法で
//! 解き直し(`solve_lp_from`。presolve は切る)、そうでなければ最初から解く(ベース)。LP 緩和が数値で失敗したら
//! `relax.rs` で解き直し、それでも解けないノードは未解決として残して探索を続ける。
//!
//! 次に調べるノードは [`NodeSelection`] で選ぶ:深さ優先(最後に作ったノード、ベース)・最良優先(下界が最小の
//! ノード)・hybrid(暫定解が出るまで深さ優先、その後は最良優先)。ノードは変数の上下限だけを持つ。緩和の解で整数でない整数変数 `x_j = v` を `select.rs` の規則で選び、`x_j ≤ ⌊v⌋`(先に探す)と
//! `x_j ≥ ⌈v⌉` の 2 つに分ける。緩和の値が暫定値以上のノードは枝刈りする。値はすべて最小化の向きで扱う。
//! 暫定解があれば、ノードごとに RINS(`rins.rs`)で部分問題を解く。RINS の部分問題もこの探索で解く(ノードの上限と
//! 目的の上限を [`Limits`] で渡す)。切除平面の種類が on なら探索の前に根で切除平面を足す(`cuts.rs`)。ノードごとの
//! 手続きは `node_steps.rs`。説明と数式は `docs/book/src/techniques/mip/branch-and-bound.md`。
//! 関連:`solver.rs`、`tolerance.rs`。

use std::rc::Rc;
use std::time::Instant;

use wingopt_ir::Termination;
use wingopt_solver_api::StopToken;
use wingopt_solver_lp::LpData;

use crate::node::{Node, Parent, Solved, children, lowest, next, open_bound, root_node};
use crate::node_steps::{
    Tools, accept_integral, add_root_cuts, best, halted, min_objective, propagate_node, pruned,
    relax_node, try_heuristics,
};
use crate::params::MipConfig;
use crate::relax::{Next, after_lp};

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
    /// 暫定解が出発時より十分良くなったので、締め直して探索をやり直す(`limits.restart_gain`。`restart.rs` の輪の中で
    /// 扱い、外には出ない)。
    Restart,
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
    /// `mip.mir_cuts = auto` で、根で試した混合整数丸めの切除平面を残したか(試さなければ `None`)。
    pub(crate) mir_kept: Option<bool>,
}

/// 探索の上限(元の問題では無し。RINS の部分問題で使う)。
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Limits {
    /// LP 緩和を解くノードの数の上限(達したら `Termination::IterationLimit` で止める)。
    pub(crate) nodes: Option<u64>,
    /// 目的値(最小化の向き)の上限。これ以上のノードと解は捨てる(暫定値と同じ扱い)。
    pub(crate) cutoff: Option<f64>,
    /// 暫定解が出発時の値(引き継いだ暫定解か、この探索で最初の暫定解)から、この割合(× (1 + |値|))以上良くなったら
    /// `End::Restart` で止める(`mip.restart`)。
    pub(crate) restart_gain: Option<f64>,
}

/// 暫定解が出発時の値 `anchor`(引き継いだ暫定解か、この探索で最初に見つけた暫定解の値。無ければ今の暫定値を置く)
/// から `limits.restart_gain` 以上良くなったか。良くなったら `result.end` を `End::Restart` にする。
fn restart_due(result: &mut Search, limits: Limits, anchor: &mut Option<f64>) -> bool {
    let (Some(gain), Some(inc)) = (limits.restart_gain, &result.incumbent) else {
        return false;
    };
    let from = *anchor.get_or_insert(inc.value);
    let due = inc.value <= from - gain * (1.0 + from.abs());
    if due {
        result.end = End::Restart;
    }
    due
}

/// LP の結末で探索を終える。止められたなら、残ったノードの下界の最小を限界にする。
fn finished(mut result: Search, end: End, open: &[Node], node: &Node) -> Search {
    if matches!(end, End::Stopped(_)) {
        result.open_bound = lowest(open_bound(open, node), result.unresolved_bound);
    }
    result.end = end;
    result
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
    on_incumbent: impl FnMut(&Incumbent, u64, u64),
) -> Search {
    let run = (limits, None);
    search_from(data, integer, options, run, (stop, deadline), on_incumbent)
}

/// [`search`] と同じく解く。`seed` があれば、それを最初の暫定解にする(再出発の前の暫定解。`restart.rs`)。
pub(crate) fn search_from(
    data: &LpData,
    integer: &[bool],
    options: MipConfig,
    (limits, seed): (Limits, Option<Incumbent>),
    (stop, deadline): (&StopToken, Option<Instant>),
    mut on_incumbent: impl FnMut(&Incumbent, u64, u64),
) -> Search {
    let mut result = Search::default();
    let mut anchor = seed.as_ref().map(|inc| inc.value);
    result.incumbent = seed;
    let Some(mut root) = root_node(data, integer) else {
        return result;
    };
    // 根の切除平面:足した行を含む LP を、以後の全てのノードで使う
    let with_cuts = add_root_cuts(
        data,
        integer,
        &options,
        &mut root,
        &mut result,
        (stop, deadline),
    );
    let data = with_cuts.as_ref().unwrap_or(data);
    let mut relaxation = data.clone();
    let rule = options.node_selection;
    let mut tools = Tools::new(data, integer, &options);
    // まだ調べていないノードと、根の LP 緩和をまだ解いていないか
    let (mut open, mut first) = (vec![root], true);
    while let Some(mut node) = next(&mut open, rule, result.incumbent.is_some()) {
        if let Some(termination) = halted(&result, limits, stop, deadline) {
            result.open_bound = lowest(open_bound(&open, &node), result.unresolved_bound);
            result.end = End::Stopped(termination);
            return result;
        }
        if restart_due(&mut result, limits, &mut anchor) {
            return result;
        }
        if pruned(node.bound, best(&result, limits)) {
            continue;
        }
        // 上下限の伝播:暫定解があれば、目的値が暫定値より良いことも行として使う
        if !propagate_node(&tools, data, &mut node, best(&result, limits)) {
            continue;
        }
        let solved = relax_node(&mut relaxation, &node, &tools, &options, (stop, deadline));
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
            Next::Finish(end) => return finished(result, end, &open, &node),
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
        let spent = (result.iterations, stop, deadline);
        let choice = tools.selector.choose(integer, &at, &tools.config, spent);
        result.iterations += choice.iterations;
        match choice.var {
            None => accept_integral(
                &tools,
                data,
                integer,
                (lp.x, value),
                &mut result,
                &mut on_incumbent,
                (stop, deadline),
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
