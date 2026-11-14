//! 根の切除平面([`root_cuts`]):根の LP 緩和を解き、破られる切除平面(被覆 `cover_cut.rs`、クリーク
//! `clique_cut.rs`、混合整数丸め `mir_cut.rs`、在庫の経路 `path_cut.rs`)を行として足して、前の基底から解き直すことを繰り返す。足した行は
//! 全てのノードで使う(整数の点を切らない)。説明は `docs/book/src/techniques/mip/cuts.md`。
//! 関連:`node_steps.rs`(探索の前に呼ぶ)。

use std::collections::HashSet;
use std::time::Instant;

use wingopt_ir::VarId;
use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{LpBasis, LpConfig, LpData, LpStatus, solve_lp_from};

use crate::clique_cut::ConflictGraph;
use crate::cover_cut;
use crate::mir_cut::MirSeparator;
use crate::path_cut::PathSeparator;
use crate::probing::Prober;
use crate::tolerance::{CUT_MIN_GAIN, CUT_ROUNDS, CUT_STALL_ROUNDS, CUT_TIGHT, CUTS_PER_ROUND};

/// 切除平面 `Σ a_j x_j ≤ rhs`。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Cut {
    /// `(変数, 係数)`。変数の昇順。
    pub(crate) terms: Vec<(usize, f64)>,
    pub(crate) rhs: f64,
}

/// 被覆の切除平面で、被覆 C の外の変数をどう足すか(`mip.cover_lifting`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CoverStyle {
    /// C で最も重い変数以上に重いものを係数 1 で足す(広げた被覆)。
    Extended,
    /// 重みに応じた係数で持ち上げる。
    Lifted,
}

/// クリークの衝突グラフの作り方(`mip.clique_probing`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConflictSource {
    /// 2 変数の行と、係数のそろった詰め込みの行だけから作る。
    Rows,
    /// 加えて、根の探り(0-1 変数を 1 に固定して伝播)で見つけた衝突も使う。
    RowsAndProbing,
}

/// 足す切除平面の種類。
#[derive(Debug, Clone, Copy)]
pub(crate) struct CutKinds {
    /// 被覆の切除平面(`mip.cover_cuts`。`None` なら足さない)。
    pub(crate) cover: Option<CoverStyle>,
    /// クリークの切除平面(`mip.clique_cuts`。`None` なら足さない)と、衝突グラフの作り方(`mip.clique_probing`)。
    pub(crate) clique: Option<ConflictSource>,
    /// 混合整数丸めの切除平面(`mip.mir_cuts`)。
    pub(crate) mir: bool,
    /// 在庫の経路の切除平面(`mip.path_cuts`)。
    pub(crate) path: bool,
}

impl CutKinds {
    /// どの切除平面も足さない。
    pub(crate) const NONE: Self = Self {
        cover: None,
        clique: None,
        mir: false,
        path: false,
    };

    /// どれか 1 つでも足すか。
    pub(crate) fn any(self) -> bool {
        self.cover.is_some() || self.clique.is_some() || self.mir || self.path
    }
}

/// 根の切除平面の結果(足せる種類が 1 つも無ければ `root_cuts` は `None`):行を足した LP、最後の LP 緩和の最適基底、LP の反復回数。
pub(crate) struct RootCuts {
    pub(crate) data: LpData,
    pub(crate) basis: Option<LpBasis>,
    pub(crate) iterations: u64,
    /// 根の LP 緩和の値の上がり幅を、切除平面を足す前の値の絶対値(1 以上)で割ったもの。
    pub(crate) gain: f64,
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
) -> Option<RootCuts> {
    let binary = |j: usize| integer[j] && lower[j] >= 0.0 && upper[j] <= 1.0;
    let mut graph = kinds.clique.map(|source| {
        let graph = ConflictGraph::new(&data, binary);
        let prober = (source == ConflictSource::RowsAndProbing)
            .then(|| Prober::new(&data, integer, binary, (lower, upper)));
        graph.with_prober(prober)
    });
    let mir = kinds.mir.then(|| MirSeparator::new(&data, integer));
    let paths = kinds
        .path
        .then(|| PathSeparator::new(&data, integer))
        .filter(|p| !p.is_empty());
    // 足せる種類が無ければ根の LP も解かない(解いた基底を渡すと探索の LP の道筋が変わる)
    if kinds.cover.is_none() && graph.is_none() && mir.is_none() && paths.is_none() {
        return None;
    }
    let mut relax = data.clone();
    relax.lower.copy_from_slice(lower);
    relax.upper.copy_from_slice(upper);
    let lp = solve_lp_from(&relax, config, None, stop, deadline, |_, _| {});
    let mut iterations = lp.iterations;
    if !optimal(&lp.status) {
        return Some(RootCuts {
            data,
            basis: None,
            iterations,
            gain: 0.0,
        });
    }
    let (mut x, mut basis) = (lp.x, lp.basis);
    let mut value = objective(&relax, &x);
    let first = value;
    let base = data.clone();
    let mut added: Vec<Cut> = Vec::new();
    let mut seen: HashSet<Vec<(usize, u64)>> = HashSet::new();
    let mut stalls = 0;
    for _ in 0..CUT_ROUNDS {
        let covers = kinds
            .cover
            .map(|style| cover_cut::separate(&data, &x, binary, style));
        let cliques = graph.as_mut().map(|g| g.separate(&x));
        let mirs = mir
            .as_ref()
            .map(|m| m.separate(&data, integer, &x, (lower, upper)));
        let path_cuts = paths.as_ref().map(|p| p.separate(&x));
        // 1 回の上限(`CUTS_PER_ROUND`)で切るときは前から残す:構造から厳密に探す種類(在庫の経路)を先に置く
        let mut cuts: Vec<Cut> = path_cuts
            .into_iter()
            .flatten()
            .chain(covers.into_iter().flatten())
            .chain(cliques.into_iter().flatten())
            .chain(mirs.into_iter().flatten())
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
        // LP が退化していると、切除平面で最適な面の別の点に移るだけで値が動かない回がある。続けて
        // `CUT_STALL_ROUNDS` 回動かなければ止める
        stalls = if gain <= CUT_MIN_GAIN * (1.0 + value.abs()) {
            stalls + 1
        } else {
            0
        };
        if stalls >= CUT_STALL_ROUNDS {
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
    Some(RootCuts {
        data,
        basis,
        iterations,
        gain: (value - first) / first.abs().max(1.0),
    })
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

/// 同じ切除平面を 2 度足さないための形(変数と、係数の最大で割った係数・右辺を 1e-6 で丸めたもの)。
fn signature(cut: &Cut) -> Vec<(usize, u64)> {
    let scale = cut.terms.iter().fold(0.0_f64, |m, t| m.max(t.1.abs()));
    // 丸めた値のビット列を鍵にする(+ 0.0 で −0 を 0 に揃える)
    let key = |a: f64| ((a / scale * 1e6).round() + 0.0).to_bits();
    cut.terms
        .iter()
        .map(|&(j, a)| (j, key(a)))
        .chain(std::iter::once((usize::MAX, key(cut.rhs))))
        .collect()
}
