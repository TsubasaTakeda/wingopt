//! 分枝限定法の探索 [`search`]:各ノードの LP 緩和を解く。`mip.warm_start` なら親の最適基底から双対単体法で
//! 解き直し(`solve_lp_from`。presolve は切る)、そうでなければ最初から解く(ベース)。LP 緩和が数値で失敗したら
//! `relax.rs` で解き直し、それでも解けないノードは未解決として残して探索を続ける。
//!
//! 次に調べるノードは [`NodeSelection`] で選ぶ:深さ優先(最後に作ったノード、ベース)・最良優先(下界が最小の
//! ノード)・hybrid(暫定解が出るまで深さ優先、その後は最良優先)。ノードは変数の上下限だけを持つ。緩和の解で最初に整数でない整数変数 `x_j = v` を選び、`x_j ≤ ⌊v⌋`(先に探す)と
//! `x_j ≥ ⌈v⌉` の 2 つに分ける。緩和の値が暫定値以上のノードは枝刈りする。値はすべて最小化の向きで扱う。
//! 説明と数式は `docs/book/src/techniques/mip/branch-and-bound.md`。関連:`solver.rs`、`tolerance.rs`。

use std::rc::Rc;
use std::time::Instant;

use wingopt_ir::Termination;
use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{LpData, LpStatus};

use crate::bound::BoundRounding;
use crate::heuristic::{Heuristics, rounded};
use crate::node::{Node, children, lowest, next, open_bound, root_node};
use crate::params::{Branching, MipConfig};
use crate::propagate::Propagator;
use crate::relax::solve_node;
use crate::tolerance::{INTEGRALITY, PRUNE};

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

/// 分枝限定法で解く。`integer[j]` は変数 j が整数(0-1 を含む)か。暫定解が更新されるたびに
/// `on_incumbent(暫定解, LP の反復回数の合計, ノード数)` を呼ぶ。
pub(crate) fn search(
    data: &LpData,
    integer: &[bool],
    options: MipConfig,
    stop: &StopToken,
    deadline: Option<Instant>,
    mut on_incumbent: impl FnMut(&Incumbent, u64, u64),
) -> Search {
    let mut relaxation = data.clone();
    let rule = options.node_selection;
    // 目的値が整数の刻みなら、緩和の値を切り上げた限界で枝刈りする(`mip.objective_integrality`)
    let rounding = BoundRounding::new(data, integer, options.pruning.objective_integrality);
    // LP 緩和は `lp.*` のパラメータで解く。解き直すときは、基底を受け渡せるよう presolve を切る(ADR 0015)
    let mut config = options.lp;
    config.presolve.enabled = !options.warm_start;
    let propagator = options
        .pruning
        .propagation
        .then(|| Propagator::new(data, integer));
    let heuristics = Heuristics::new(data, integer, &options);
    let mut result = Search::default();
    let Some(root) = root_node(data, integer) else {
        return result;
    };
    // まだ調べていないノード
    let mut open = vec![root];
    let mut first = true;
    while let Some(mut node) = next(&mut open, rule, result.incumbent.is_some()) {
        if let Some(termination) = stopped(stop, deadline) {
            result.open_bound = lowest(open_bound(&open, &node), result.unresolved_bound);
            result.end = End::Stopped(termination);
            return result;
        }
        if pruned(node.bound, result.incumbent.as_ref()) {
            continue;
        }
        // 上下限の伝播:暫定解があれば、目的値が暫定値より良いことも行として使う
        if let Some(p) = &propagator {
            let cutoff = result
                .incumbent
                .as_ref()
                .map(|inc| rounding.improving_limit(inc.value) - data.constant);
            if !propagate_node(p, data, &mut node, cutoff) {
                continue;
            }
        }
        relaxation.lower.clone_from(&node.lower);
        relaxation.upper.clone_from(&node.upper);
        let warm = node.basis.as_deref().filter(|_| options.warm_start);
        let solved = solve_node(&relaxation, &config, warm, stop, deadline);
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
        let bound = rounding.tighten(value);
        if pruned(bound, result.incumbent.as_ref()) {
            continue;
        }
        match fractional(&lp.x, integer, options.branching) {
            None => {
                let incumbent = Incumbent {
                    x: rounded(lp.x, integer),
                    value,
                };
                on_incumbent(&incumbent, result.iterations, result.nodes);
                result.incumbent = Some(incumbent);
            }
            Some(j) => {
                // ヒューリスティック:見つけた点が今の暫定解より良ければ採る
                let found = heuristics.run(data, &lp.x, integer, result.nodes, stop, deadline);
                result.iterations += found.iterations;
                if let Some((x, value)) = found.point
                    && !pruned(value, result.incumbent.as_ref())
                {
                    let incumbent = Incumbent { x, value };
                    on_incumbent(&incumbent, result.iterations, result.nodes);
                    result.incumbent = Some(incumbent);
                }
                // 後に積んだ方を先に探す(最良優先でも下界が同じなら後の方)ので、x_j ≤ ⌊v⌋ を後に積む
                let (up, down) = children(node, j, lp.x[j], bound, lp.basis.map(Rc::new));
                open.push(up);
                open.push(down);
            }
        }
    }
    // 未解決のノードが、最後の暫定解でも刈れないなら、最適性(実行不能性)は示せていない
    if let Some(bound) = result.unresolved_bound
        && !pruned(bound, result.incumbent.as_ref())
    {
        result.open_bound = Some(bound);
        result.end = End::Incomplete;
    }
    result
}

/// LP 緩和を解いたあとの探索の動き。
enum Next {
    /// 緩和の解で枝刈り・暫定解・分枝を行う。
    Branch,
    /// このノードは実行不能なので捨てる。
    Skip,
    /// 解き直しても解けなかった(未解決として残す)。
    Unresolved,
    /// 探索を終える。
    Finish(End),
}

/// LP 緩和の結末 `status` から、次の動きを決める。`is_root` は根のノードか。
fn after_lp(status: LpStatus, is_root: bool) -> Next {
    match status {
        // 丸め誤差程度の違反は緩和の値と分枝には効かないので、最適と同じに扱う
        LpStatus::Optimal | LpStatus::OptimalInexact => Next::Branch,
        LpStatus::InfeasibleOrUnbounded | LpStatus::Unbounded if is_root => {
            Next::Finish(End::InfeasibleOrUnbounded)
        }
        // 部分問題の実行可能領域は根の部分集合なので、根が有界なら「実行不能か非有界」は実行不能を意味する
        LpStatus::Infeasible | LpStatus::InfeasibleOrUnbounded => Next::Skip,
        LpStatus::Unbounded => Next::Finish(End::Failed(
            "根が有界なのに部分問題が非有界になりました".to_owned(),
        )),
        LpStatus::Stopped(termination) => Next::Finish(End::Stopped(termination)),
        LpStatus::IterationLimit(reason) | LpStatus::Failed(reason) if is_root => {
            Next::Finish(End::Failed(format!("LP 緩和を解けませんでした:{reason}")))
        }
        LpStatus::IterationLimit(_) | LpStatus::Failed(_) => Next::Unresolved,
    }
}

/// ノードの上下限を伝播で詰める(親で分枝した変数を含む行から始める)。空になれば false。
fn propagate_node(p: &Propagator, data: &LpData, node: &mut Node, cutoff: Option<f64>) -> bool {
    let changed = node.branched.map(|j| [j]);
    let changed = changed.as_ref().map(<[usize; 1]>::as_slice);
    p.propagate(data, &mut node.lower, &mut node.upper, changed, cutoff)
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

/// 下界 `bound` のノードの先に、暫定解より良い解が無いか。
fn pruned(bound: f64, incumbent: Option<&Incumbent>) -> bool {
    incumbent.is_some_and(|inc| bound >= inc.value - PRUNE * (1.0 + inc.value.abs()))
}

/// 最小化の向きの目的値 `cᵀx + c₀`。
fn min_objective(data: &LpData, x: &[f64]) -> f64 {
    data.constant + data.cost.iter().zip(x).map(|(c, v)| c * v).sum::<f64>()
}

/// 分枝する変数:整数でない整数変数のうち、`first` は添字が最小のもの、`most_fractional` は分数部分
/// `min(x − ⌊x⌋, ⌈x⌉ − x)` が最大(0.5 に最も近い)もの(同点は添字の小さい方)。全て整数なら `None`。
fn fractional(x: &[f64], integer: &[bool], rule: Branching) -> Option<usize> {
    let distance = |j: usize| (x[j] - x[j].round()).abs();
    let mut candidates = (0..x.len()).filter(|&j| integer[j] && distance(j) > INTEGRALITY);
    match rule {
        Branching::First => candidates.next(),
        Branching::MostFractional => candidates.fold(None, |best: Option<usize>, j| match best {
            Some(b) if distance(b) >= distance(j) => Some(b),
            _ => Some(j),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_relaxations_are_unresolved_except_at_the_root() {
        let failed = || LpStatus::Failed("枢軸が小さすぎます".to_owned());
        assert!(matches!(after_lp(failed(), false), Next::Unresolved));
        assert!(matches!(
            after_lp(LpStatus::IterationLimit(String::new()), false),
            Next::Unresolved
        ));
        assert!(matches!(
            after_lp(failed(), true),
            Next::Finish(End::Failed(_))
        ));
        assert!(matches!(after_lp(LpStatus::Infeasible, false), Next::Skip));
    }

    #[test]
    fn unresolved_bounds_lower_the_open_bound() {
        assert_eq!(lowest(Some(3.0), Some(2.0)), Some(2.0));
        assert_eq!(lowest(Some(3.0), None), Some(3.0));
        // 根が残っている(下界が無い)なら、未解決のノードがあっても下界は無い
        assert_eq!(lowest(None, Some(2.0)), None);
    }
}
