//! 分枝限定法の探索 [`search`]:各ノードの LP 緩和を解く。`mip.warm_start` なら親の最適基底から双対単体法で
//! 解き直し(`solve_lp_from`。presolve は切る)、そうでなければ最初から解く(ベース)。
//!
//! 次に調べるノードは [`NodeSelection`] で選ぶ:深さ優先(最後に作ったノード、ベース)・最良優先(下界が最小の
//! ノード)・hybrid(暫定解が出るまで深さ優先、その後は最良優先)。ノードは変数の上下限だけを持つ。緩和の解で最初に整数でない整数変数 `x_j = v` を選び、`x_j ≤ ⌊v⌋`(先に探す)と
//! `x_j ≥ ⌈v⌉` の 2 つに分ける。緩和の値が暫定値以上のノードは枝刈りする。値はすべて最小化の向きで扱う。
//! 説明と数式は `docs/book/src/techniques/mip/branch-and-bound.md`。関連:`solver.rs`、`tolerance.rs`。

use std::rc::Rc;
use std::time::Instant;

use wingopt_ir::Termination;
use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{LpBasis, LpData, LpStatus, solve_lp_from};

use crate::bound::BoundRounding;
use crate::heuristic::{round_to_feasible, rounded};
use crate::params::{Branching, MipConfig, NodeSelection};
use crate::propagate::Propagator;
use crate::tolerance::{INTEGRALITY, PRUNE};

/// 探索の終わり方。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum End {
    /// 全ノードを調べ終えた(暫定解があれば最適、無ければ実行不能)。
    Completed,
    /// 根の LP 緩和が非有界か、実行不能か非有界(MIP は実行不能か非有界)。
    InfeasibleOrUnbounded,
    /// 時間制限・中断で止まった。
    Stopped(Termination),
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

/// 探索の結果。
#[derive(Debug, Clone)]
pub(crate) struct Search {
    pub(crate) end: End,
    pub(crate) incumbent: Option<Incumbent>,
    /// 途中で止まったときの、残ったノードの緩和の値の最小(最小化の向きの下界)。
    pub(crate) open_bound: Option<f64>,
    /// 解いた LP 緩和の反復回数の合計(作業量カウンタ)。
    pub(crate) iterations: u64,
    /// LP 緩和を解いたノードの数(根を含む。解かずに枝刈りしたノードは数えない)。
    pub(crate) nodes: u64,
}

/// 探索木のノード:変数の上下限と、親の緩和の値(このノードの下界)。
struct Node {
    lower: Vec<f64>,
    upper: Vec<f64>,
    bound: f64,
    /// 親の LP 緩和の最適基底(解き直しの開始点。2 つの子で共有する)。
    basis: Option<Rc<LpBasis>>,
    /// 親で分枝した変数(根は `None`。上下限の伝播はこの変数を含む行から始める)。
    branched: Option<usize>,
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
    let mut result = Search {
        end: End::Completed,
        incumbent: None,
        open_bound: None,
        iterations: 0,
        nodes: 0,
    };
    let Some(root) = root_node(data, integer) else {
        return result;
    };
    // まだ調べていないノード
    let mut open = vec![root];
    let mut first = true;
    while let Some(mut node) = next(&mut open, rule, result.incumbent.is_some()) {
        if let Some(termination) = stopped(stop, deadline) {
            result.open_bound = open_bound(&open, &node);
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
        let lp = solve_lp_from(&relaxation, &config, warm, stop, deadline, |_, _| {});
        result.iterations += lp.iterations;
        result.nodes += 1;
        let is_root = std::mem::take(&mut first);
        match lp.status {
            // 丸め誤差程度の違反は緩和の値と分枝には効かないので、最適と同じに扱う
            LpStatus::Optimal | LpStatus::OptimalInexact => {}
            LpStatus::InfeasibleOrUnbounded | LpStatus::Unbounded if is_root => {
                result.end = End::InfeasibleOrUnbounded;
                return result;
            }
            // 部分問題の実行可能領域は根の部分集合なので、根が有界なら「実行不能か非有界」は実行不能を意味する
            LpStatus::Infeasible | LpStatus::InfeasibleOrUnbounded => continue,
            LpStatus::Unbounded => {
                result.end = End::Failed("根が有界なのに部分問題が非有界になりました".to_owned());
                return result;
            }
            LpStatus::Stopped(termination) => {
                result.open_bound = open_bound(&open, &node);
                result.end = End::Stopped(termination);
                return result;
            }
            LpStatus::IterationLimit(reason) | LpStatus::Failed(reason) => {
                result.end = End::Failed(format!("LP 緩和を解けませんでした:{reason}"));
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
                // 丸めのヒューリスティック:丸めた点が実行可能で、今の暫定解より良ければ採る
                if options.rounding
                    && let Some(x) = round_to_feasible(data, &lp.x, integer)
                {
                    let found = min_objective(data, &x);
                    if !pruned(found, result.incumbent.as_ref()) {
                        let incumbent = Incumbent { x, value: found };
                        on_incumbent(&incumbent, result.iterations, result.nodes);
                        result.incumbent = Some(incumbent);
                    }
                }
                // 後に積んだ方を先に探す(最良優先でも下界が同じなら後の方)ので、x_j ≤ ⌊v⌋ を後に積む
                let (up, down) = children(node, j, lp.x[j], bound, lp.basis.map(Rc::new));
                open.push(up);
                open.push(down);
            }
        }
    }
    result
}

/// `node` を `x_j ≥ ⌈v⌉`(上)と `x_j ≤ ⌊v⌋`(下)の 2 つの子に分ける。下界 `bound` と親の最適基底 `basis` を渡す。
fn children(node: Node, j: usize, v: f64, bound: f64, basis: Option<Rc<LpBasis>>) -> (Node, Node) {
    let mut up = Node {
        lower: node.lower.clone(),
        upper: node.upper.clone(),
        bound,
        basis: basis.clone(),
        branched: Some(j),
    };
    up.lower[j] = v.ceil();
    let mut down = Node {
        bound,
        basis,
        branched: Some(j),
        ..node
    };
    down.upper[j] = v.floor();
    (up, down)
}

/// ノードの上下限を伝播で詰める(親で分枝した変数を含む行から始める)。空になれば false。
fn propagate_node(p: &Propagator, data: &LpData, node: &mut Node, cutoff: Option<f64>) -> bool {
    let changed = node.branched.map(|j| [j]);
    let changed = changed.as_ref().map(<[usize; 1]>::as_slice);
    p.propagate(data, &mut node.lower, &mut node.upper, changed, cutoff)
}

/// 根のノード。整数変数の上下限を整数に丸める(0-1 変数は [0, 1] に収める)。空になれば `None`(実行不能)。
fn root_node(data: &LpData, integer: &[bool]) -> Option<Node> {
    let mut lower = data.lower.clone();
    let mut upper = data.upper.clone();
    for (j, _) in integer.iter().enumerate().filter(|(_, is_int)| **is_int) {
        lower[j] = (lower[j] - INTEGRALITY).ceil();
        upper[j] = (upper[j] + INTEGRALITY).floor();
        if lower[j] > upper[j] {
            return None;
        }
    }
    Some(Node {
        lower,
        upper,
        bound: f64::NEG_INFINITY,
        basis: None,
        branched: None,
    })
}

/// 次に調べるノードを取り出す。深さ優先は最後に積んだもの、最良優先は下界が最小のもの(同点は後に積んだ方)。
/// hybrid は暫定解が無い(`has_incumbent` が false の)間は深さ優先、ある間は最良優先。
fn next(open: &mut Vec<Node>, rule: NodeSelection, has_incumbent: bool) -> Option<Node> {
    let best_first = match rule {
        NodeSelection::DepthFirst => false,
        NodeSelection::BestFirst => true,
        NodeSelection::Hybrid => has_incumbent,
    };
    if !best_first {
        return open.pop();
    }
    let best = (0..open.len())
        .rev()
        .min_by(|&a, &b| open[a].bound.total_cmp(&open[b].bound))?;
    Some(open.remove(best))
}

/// 残ったノード(`open` と調べかけの `node`)の下界の最小。根が残っていれば下界は無い(`None`)。
fn open_bound(open: &[Node], node: &Node) -> Option<f64> {
    let bounds = open.iter().chain([node]).map(|n| n.bound);
    bounds.reduce(f64::min).filter(|b| b.is_finite())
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
