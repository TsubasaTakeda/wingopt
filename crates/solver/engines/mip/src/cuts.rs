//! 根の切除平面([`root_cuts`]):根の LP 緩和を解き、破られる切除平面(被覆の切除平面 `cover_cut.rs`、クリークの
//! 切除平面 `clique_cut.rs`)を行として足して、前の基底から解き直すことを繰り返す。足した行は全てのノードで使う(整数の点を切らない)。説明は
//! `docs/book/src/techniques/mip/cuts.md`。関連:`branch.rs`(探索の前に呼ぶ)、`cover_cut.rs`。

use std::collections::HashSet;
use std::time::Instant;

use wingopt_ir::VarId;
use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{LpBasis, LpConfig, LpData, LpStatus, solve_lp_from};

use crate::clique_cut::ConflictGraph;
use crate::cover_cut::{Cut, separate};
use crate::tolerance::{CUT_MIN_GAIN, CUT_ROUNDS, CUT_TIGHT, CUTS_PER_ROUND};

/// 足す切除平面の種類。
#[derive(Debug, Clone, Copy)]
pub(crate) struct CutKinds {
    /// 被覆の切除平面(`mip.cover_cuts`)。
    pub(crate) cover: bool,
    /// クリークの切除平面(`mip.clique_cuts`)。
    pub(crate) clique: bool,
}

/// 根の切除平面の結果:行を足した LP、最後の LP 緩和の最適基底、LP の反復回数。
pub(crate) struct RootCuts {
    pub(crate) data: LpData,
    pub(crate) basis: Option<LpBasis>,
    pub(crate) iterations: u64,
}

/// `data` の根(上下限 `lower`・`upper`)で、切除平面を足しては解き直す(`CUT_ROUNDS` 回まで。緩和の値の伸びが
/// `CUT_MIN_GAIN` を下回るか、破られる切除平面が無くなれば止める)。LP は `config`(基底を受け渡すもの)で解く。
pub(crate) fn root_cuts(
    mut data: LpData,
    integer: &[bool],
    (lower, upper): (&[f64], &[f64]),
    config: &LpConfig,
    kinds: CutKinds,
    (stop, deadline): (&StopToken, Option<Instant>),
) -> RootCuts {
    let mut relax = data.clone();
    relax.lower.copy_from_slice(lower);
    relax.upper.copy_from_slice(upper);
    let binary = |j: usize| integer[j] && lower[j] >= 0.0 && upper[j] <= 1.0;
    let lp = solve_lp_from(&relax, config, None, stop, deadline, |_, _| {});
    let mut iterations = lp.iterations;
    if !optimal(&lp.status) {
        return RootCuts {
            data,
            basis: None,
            iterations,
        };
    }
    let (mut x, mut basis) = (lp.x, lp.basis);
    let mut value = objective(&relax, &x);
    let graph = kinds.clique.then(|| ConflictGraph::new(&data, binary));
    let base = data.clone();
    let mut added: Vec<Cut> = Vec::new();
    let mut seen: HashSet<Vec<(usize, i8)>> = HashSet::new();
    for _ in 0..CUT_ROUNDS {
        let covers = kinds.cover.then(|| separate(&data, &x, binary));
        let cliques = graph.as_ref().map(|g| g.separate(&x));
        let mut cuts: Vec<Cut> = covers
            .into_iter()
            .flatten()
            .chain(cliques.into_iter().flatten())
            .filter(|c| seen.insert(signature(c)))
            .collect();
        if cuts.is_empty() {
            break;
        }
        cuts.truncate(CUTS_PER_ROUND);
        for cut in &cuts {
            push(&mut data, cut);
            push(&mut relax, cut);
        }
        added.extend(cuts.iter().cloned());
        let warm = basis.as_ref().map(|b| b.with_added_rows(cuts.len()));
        let lp = solve_lp_from(&relax, config, warm.as_ref(), stop, deadline, |_, _| {});
        iterations += lp.iterations;
        if !optimal(&lp.status) {
            // 切除平面は整数の点を切らないので行は残す。基底は捨てる(探索の根で最初から解き直す)
            basis = None;
            break;
        }
        let next = objective(&relax, &lp.x);
        let gain = next - value;
        (x, basis, value) = (lp.x, lp.basis, next);
        if gain <= CUT_MIN_GAIN * (1.0 + value.abs()) {
            break;
        }
    }
    // 最後の解で効いていない(余裕のある)切除平面は捨てる:行が多いと全てのノードの LP が重くなる
    let tight: Vec<&Cut> = added
        .iter()
        .filter(|c| activity(c, &x) >= c.rhs - CUT_TIGHT)
        .collect();
    if tight.len() < added.len() {
        data = base;
        for cut in tight {
            push(&mut data, cut);
        }
        // 行が変わったので基底は使えない(探索の根で解き直す)
        basis = None;
    }
    RootCuts {
        data,
        basis,
        iterations,
    }
}

fn optimal(status: &LpStatus) -> bool {
    matches!(status, LpStatus::Optimal | LpStatus::OptimalInexact)
}

/// 最小化の向きの目的値 `cᵀx + c₀`。
fn objective(data: &LpData, x: &[f64]) -> f64 {
    data.constant + data.cost.iter().zip(x).map(|(c, v)| c * v).sum::<f64>()
}

/// 切除平面を行として `data` の末尾に足す。
fn push(data: &mut LpData, cut: &Cut) {
    let terms = cut
        .terms
        .iter()
        .filter_map(|&(j, a)| VarId::from_index(j).map(|v| (v, a)));
    data.rows.push_row(terms);
    data.row_lower.push(f64::NEG_INFINITY);
    data.row_upper.push(cut.rhs);
}

/// 切除平面の左辺の値。
fn activity(cut: &Cut, x: &[f64]) -> f64 {
    cut.terms.iter().map(|&(j, a)| a * x[j]).sum()
}

/// 同じ切除平面を 2 度足さないための形(変数と係数の符号)。
fn signature(cut: &Cut) -> Vec<(usize, i8)> {
    cut.terms
        .iter()
        .map(|&(j, a)| (j, if a > 0.0 { 1 } else { -1 }))
        .collect()
}
