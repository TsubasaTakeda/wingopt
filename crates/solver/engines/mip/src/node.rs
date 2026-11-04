//! 探索木のノード([`Node`]):根の作り方、2 つの子への分け方、次に調べるノードの選び方(`mip.node_selection`)、
//! 残ったノードの下界。ノードは変数の上下限と、親の緩和の値(下界)・親の最適基底だけを持つ。
//! 関連:`branch.rs`(使う側)、`params.rs` の `NodeSelection`。

use std::rc::Rc;

use wingopt_solver_lp::{LpBasis, LpData};

use crate::params::NodeSelection;
use crate::tolerance::INTEGRALITY;

/// 探索木のノード:変数の上下限と、親の緩和の値(このノードの下界)。
pub(crate) struct Node {
    pub(crate) lower: Vec<f64>,
    pub(crate) upper: Vec<f64>,
    pub(crate) bound: f64,
    /// 親の LP 緩和の最適基底(解き直しの開始点。2 つの子で共有する)。
    pub(crate) basis: Option<Rc<LpBasis>>,
    /// 親での分枝(根は `None`。上下限の伝播はこの変数を含む行から始め、擬似費用はこれで記録する)。
    pub(crate) origin: Option<Origin>,
}

/// 親で分枝した変数・向き・動かした距離と、親の緩和の値(最小化の向き、切り上げる前)。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Origin {
    pub(crate) var: usize,
    pub(crate) up: bool,
    pub(crate) distance: f64,
    pub(crate) parent_value: f64,
}

/// 残ったノードの下界 `open`(`None` は下界が無い)と未解決のノードの下界 `unresolved` の小さい方。
pub(crate) fn lowest(open: Option<f64>, unresolved: Option<f64>) -> Option<f64> {
    match (open, unresolved) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, _) => a,
    }
}

/// LP 緩和を解いたノード:上下限・緩和の解と値(最小化の向き)・最適基底。分枝の選び方とヒューリスティックに渡す。
pub(crate) struct Solved<'a> {
    pub(crate) lower: &'a [f64],
    pub(crate) upper: &'a [f64],
    pub(crate) x: &'a [f64],
    pub(crate) value: f64,
    pub(crate) basis: Option<&'a LpBasis>,
}

/// 親の緩和の値と下界。
pub(crate) struct Parent {
    /// 緩和の値(切り上げる前)。
    pub(crate) value: f64,
    /// 子の下界(目的値の整数性で切り上げた値)。
    pub(crate) bound: f64,
}

/// `node` を `x_j ≥ ⌈v⌉`(上)と `x_j ≤ ⌊v⌋`(下)の 2 つの子に分ける。親の値 `parent` と最適基底 `basis` を渡す。
pub(crate) fn children(
    node: Node,
    j: usize,
    v: f64,
    parent: &Parent,
    basis: Option<Rc<LpBasis>>,
) -> (Node, Node) {
    let origin = |up: bool, distance: f64| {
        Some(Origin {
            var: j,
            up,
            distance,
            parent_value: parent.value,
        })
    };
    let mut up = Node {
        lower: node.lower.clone(),
        upper: node.upper.clone(),
        bound: parent.bound,
        basis: basis.clone(),
        origin: origin(true, v.ceil() - v),
    };
    up.lower[j] = v.ceil();
    let mut down = Node {
        bound: parent.bound,
        basis,
        origin: origin(false, v - v.floor()),
        ..node
    };
    down.upper[j] = v.floor();
    (up, down)
}

/// 根のノード。整数変数の上下限を整数に丸める(0-1 変数は [0, 1] に収める)。空になれば `None`(実行不能)。
pub(crate) fn root_node(data: &LpData, integer: &[bool]) -> Option<Node> {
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
        origin: None,
    })
}

/// 次に調べるノードを取り出す。深さ優先は最後に積んだもの、最良優先は下界が最小のもの(同点は後に積んだ方)。
/// hybrid は暫定解が無い(`has_incumbent` が false の)間は深さ優先、ある間は最良優先。
pub(crate) fn next(open: &mut Vec<Node>, rule: NodeSelection, has_incumbent: bool) -> Option<Node> {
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
pub(crate) fn open_bound(open: &[Node], node: &Node) -> Option<f64> {
    let bounds = open.iter().chain([node]).map(|n| n.bound);
    bounds.reduce(f64::min).filter(|b| b.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unresolved_bounds_lower_the_open_bound() {
        assert_eq!(lowest(Some(3.0), Some(2.0)), Some(2.0));
        assert_eq!(lowest(Some(3.0), None), Some(3.0));
        // 根が残っている(下界が無い)なら、未解決のノードがあっても下界は無い
        assert_eq!(lowest(None, Some(2.0)), None);
    }
}
