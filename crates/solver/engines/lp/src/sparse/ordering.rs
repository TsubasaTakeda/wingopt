//! 対称な疎行列の消去の順([`Elimination`]):最小次数の規則で、Cholesky 分解の埋まり(fill-in)を減らす並べ替え。
//!
//! 消去のグラフを明示的に持ち、次数(隣の数)が最小の節点を消して、その隣どうしをつなぐ。消したときの隣が、そのまま
//! L の列の非ゼロの行になる(記号分解を兼ねる)。残りが全てつながった(密な)ら、残りは番号順に並べ、密な塊として扱う。
//! 説明は `docs/book/src/techniques/lp/normal-equations.md`。関連:`cholesky.rs`(使う側)。

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// 消去の順と、各段の L の列の非ゼロの行(元の番号。段 `k` の列は、段 `k` より後に消す節点だけ)。
pub(crate) struct Elimination {
    /// 段 `k` で消す節点(元の番号)。
    pub(crate) order: Vec<usize>,
    /// 段 `k`(`dense_from` より前)で消したときの隣(L の列 `k` の対角より下の非ゼロ)。
    pub(crate) pattern: Vec<Vec<usize>>,
    /// この段から後の節点は全てつながっている(L の密な塊)。密にならなければ節点の数。
    pub(crate) dense_from: usize,
}

/// 隣の一覧 `adjacency`(節点ごとに、自分を含まない隣の番号。昇順で重複なし)から、最小次数の消去の順を作る。
/// 次数が同じなら番号の小さい方を先に消す(結果は決定的)。
pub(crate) fn minimum_degree(mut adjacency: Vec<Vec<usize>>) -> Elimination {
    let n = adjacency.len();
    let mut done = vec![false; n];
    let mut heap: BinaryHeap<Reverse<(usize, usize)>> = adjacency
        .iter()
        .enumerate()
        .map(|(v, adj)| Reverse((adj.len(), v)))
        .collect();
    let mut order = Vec::with_capacity(n);
    let mut pattern = Vec::with_capacity(n);
    while let Some(Reverse((degree, v))) = heap.pop() {
        // 古い次数の項は捨てる(次数が変わるたびに新しい項を積む)
        if done[v] || degree != adjacency[v].len() {
            continue;
        }
        let remaining = n - order.len();
        if degree + 1 == remaining {
            // 最小の次数が「残り − 1」なら、残りは全てつながっている:番号順に並べ、密な塊にする
            order.extend((0..n).filter(|&u| !done[u]));
            break;
        }
        done[v] = true;
        let neighbors = std::mem::take(&mut adjacency[v]);
        for &u in &neighbors {
            adjacency[u] = merge_without(&adjacency[u], &neighbors, u, v);
            heap.push(Reverse((adjacency[u].len(), u)));
        }
        order.push(v);
        pattern.push(neighbors);
    }
    let dense_from = pattern.len();
    Elimination {
        order,
        pattern,
        dense_from,
    }
}

/// 昇順の `own ∪ added` から `node`(自分)と `removed`(消した節点)を除いた昇順の並び。
fn merge_without(own: &[usize], added: &[usize], node: usize, removed: usize) -> Vec<usize> {
    let mut out = Vec::with_capacity(own.len() + added.len());
    let (mut at_own, mut at_added) = (0, 0);
    loop {
        let next = match (own.get(at_own), added.get(at_added)) {
            (None, None) => break,
            (Some(&mine), Some(&theirs)) if mine == theirs => {
                (at_own, at_added) = (at_own + 1, at_added + 1);
                mine
            }
            (Some(&mine), Some(&theirs)) if mine < theirs => {
                at_own += 1;
                mine
            }
            (Some(&mine), None) => {
                at_own += 1;
                mine
            }
            (_, Some(&theirs)) => {
                at_added += 1;
                theirs
            }
        };
        if next != node && next != removed {
            out.push(next);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::minimum_degree;

    /// 星形のグラフ(中心 0 と葉 1〜4):葉を先に消せば埋まりが無い。
    #[test]
    fn star_eliminates_leaves_first() {
        let adjacency = vec![vec![1, 2, 3, 4], vec![0], vec![0], vec![0], vec![0]];
        let e = minimum_degree(adjacency);
        assert!(!e.order[..3].contains(&0));
        assert!(e.pattern.iter().all(|p| p.len() <= 1));
    }

    /// 全てつながったグラフは、最初から密な塊になる。
    #[test]
    fn clique_becomes_dense_block() {
        let adjacency = vec![vec![1, 2], vec![0, 2], vec![0, 1]];
        let e = minimum_degree(adjacency);
        assert_eq!((e.order, e.dense_from), (vec![0, 1, 2], 0));
    }

    /// 道のグラフ 0−1−2−3:端から消すと、各列の非ゼロは 1 つだけ。
    #[test]
    fn path_has_no_fill() {
        let adjacency = vec![vec![1], vec![0, 2], vec![1, 3], vec![2]];
        let e = minimum_degree(adjacency);
        assert_eq!(e.order.len(), 4);
        assert!(e.pattern.iter().all(|p| p.len() <= 1));
    }
}
