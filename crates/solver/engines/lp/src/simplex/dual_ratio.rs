//! 双対単体法の比の検定(入る変数の選び方):最初の折れ点で止める教科書どおりの規則(ベース)、許容の幅の内で枢軸の
//! 大きい変数を選ぶ Harris の 2 段の規則、上下限を跨ぐ長い歩幅(bound flipping)。長い歩幅は、折れ点を越えても
//! 双対の目的が増え続ける間、両側に上下限のある変数を反対の上下限へ移す。
//! 説明と数式は `docs/book/src/techniques/lp/dual-simplex.md`。関連:`dual.rs`(使う側)、`pivot_row.rs`。

use std::cmp::Ordering;

use super::VarState;
use super::pivot_row::PivotRow;
use crate::standard_form::StandardForm;
use crate::tolerance::{DUAL_FEASIBILITY, PIVOT, PRIMAL_FEASIBILITY};

/// 双対単体法の比の検定の規則。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DualRatio {
    /// 双対の歩幅が最小の折れ点(最初に被約費用の符号が変わる変数)で止める。
    Textbook,
    /// 比に許容の幅を足した上限の内で、枢軸 `|α_rj|` が最大の変数を選ぶ(小さすぎる枢軸を避ける)。
    Harris,
    /// 双対の目的の傾きが正の間は折れ点を越え、越えた変数を反対の上下限へ移す(bound flipping)。
    BoundFlipping,
}

/// 比の検定の結果:入る変数、双対の歩幅、反対の上下限へ移す変数(越えた折れ点。教科書どおりなら空)。
pub(super) struct Entering {
    pub(super) var: usize,
    pub(super) step: f64,
    pub(super) flips: Vec<usize>,
}

/// 折れ点の候補:変数、比 `|d_j| / |α_rj|`、枢軸の大きさ `|α_rj|`。
struct Candidate {
    var: usize,
    ratio: f64,
    pivot: f64,
}

/// 出る変数を目標へ動かす向き(`increase` なら増やす)と、その量(実行不能量。正)。
pub(super) struct Push {
    pub(super) increase: bool,
    pub(super) amount: f64,
}

/// 入る変数を選ぶ。`bland` なら教科書どおりに添字の小さい方を選ぶ(退化が続いたとき。折れ点は越えない)。
/// `reduced(j) = d_j`。無ければ `None`(枢軸行に動かせる変数が無い:双対が非有界)。
pub(super) fn choose(
    rule: DualRatio,
    sf: &StandardForm,
    state: &[VarState],
    row: &PivotRow,
    reduced: impl Fn(usize) -> f64,
    push: &Push,
    bland: bool,
) -> Option<Entering> {
    let candidates = candidates(sf, state, row, reduced, push.increase);
    if rule == DualRatio::Harris && !bland {
        return harris(&candidates);
    }
    let first = first_breakpoint(&candidates, bland)?;
    // 最初の折れ点を越えられなければ、長い歩幅でも教科書どおりと同じ(並べ替えを省く)
    if rule == DualRatio::Textbook || bland || !can_flip(sf, first, push.amount) {
        return Some(Entering {
            var: first.var,
            step: first.ratio,
            flips: Vec::new(),
        });
    }
    bound_flipping(sf, candidates, push.amount)
}

/// 折れ点 `c` を越えても双対の目的の傾き `slope` が正のまま残るか(上下限の幅が無限なら越えられない)。
fn can_flip(sf: &StandardForm, c: &Candidate, slope: f64) -> bool {
    slope - c.pivot * (sf.upper[c.var] - sf.lower[c.var]) > PRIMAL_FEASIBILITY
}

/// 出る変数を目標へ動かせる非基底変数(非基底変数 j を Δ 動かすと、出る変数は `−α_rj Δ` だけ動く)。
fn candidates(
    sf: &StandardForm,
    state: &[VarState],
    row: &PivotRow,
    reduced: impl Fn(usize) -> f64,
    increase: bool,
) -> Vec<Candidate> {
    let s = if increase { 1.0 } else { -1.0 };
    let values = row.values();
    row.nonzeros()
        .iter()
        .filter_map(|&j| {
            let a = values[j];
            if sf.upper[j] <= sf.lower[j] || a.abs() < PIVOT {
                return None;
            }
            let movable = match state[j] {
                VarState::AtLower => s * a < 0.0,
                VarState::AtUpper => s * a > 0.0,
                VarState::Free => true,
                VarState::Basic => false,
            };
            movable.then(|| Candidate {
                var: j,
                ratio: reduced(j).abs() / a.abs(),
                pivot: a.abs(),
            })
        })
        .collect()
}

/// 比が最小の候補。同点(差が許容内)は `|α_rj|` が大きい方、それも同じなら添字が小さい方(`bland` なら添字が
/// 小さい方)。候補の順には依らない。
fn first_breakpoint(candidates: &[Candidate], bland: bool) -> Option<&Candidate> {
    let mut best: Option<&Candidate> = None;
    for c in candidates {
        let better = best.is_none_or(|b| {
            if c.ratio < b.ratio - DUAL_FEASIBILITY {
                true
            } else if c.ratio <= b.ratio + DUAL_FEASIBILITY {
                match c.pivot.total_cmp(&b.pivot) {
                    _ if bland => c.var < b.var,
                    Ordering::Equal => c.var < b.var,
                    order => order == Ordering::Greater,
                }
            } else {
                false
            }
        });
        if better {
            best = Some(c);
        }
    }
    best
}

/// Harris の 2 段の規則。1 段目で、被約費用の符号が許容 `DUAL_FEASIBILITY` を超えて破れない双対の歩幅の上限
/// `θ_max = min_j (|d_j| + δ) / |α_rj|` を求め、2 段目で比が `θ_max` 以下の候補から `|α_rj|` が最大のもの(同じなら
/// 添字が小さい方)を選ぶ。枢軸の小さい候補は上限を大きくするだけなので、選ばれにくい。
fn harris(candidates: &[Candidate]) -> Option<Entering> {
    let limit = candidates
        .iter()
        .map(|c| c.ratio + DUAL_FEASIBILITY / c.pivot)
        .min_by(f64::total_cmp)?;
    let c = candidates
        .iter()
        .filter(|c| c.ratio <= limit)
        .max_by(|a, b| a.pivot.total_cmp(&b.pivot).then(b.var.cmp(&a.var)))?;
    Some(Entering {
        var: c.var,
        step: c.ratio,
        flips: Vec::new(),
    })
}

/// 長い歩幅の比の検定。双対の目的の傾きは出る変数の実行不能量から始まり、折れ点 j を越えるたびに
/// `|α_rj| (u_j − l_j)` だけ減る。越えても傾きが正のまま残り、かつ j の両側に上下限があれば、j を反対の上下限へ移して
/// 先へ進む。そうでない最初の折れ点で止め、そこから許容内の同点の中で `|α_rj|` が最大の変数を入れる。
fn bound_flipping(
    sf: &StandardForm,
    mut candidates: Vec<Candidate>,
    infeasibility: f64,
) -> Option<Entering> {
    candidates.sort_by(|a, b| a.ratio.total_cmp(&b.ratio).then(a.var.cmp(&b.var)));
    let mut slope = infeasibility;
    let mut stop = None;
    for (k, c) in candidates.iter().enumerate() {
        if !can_flip(sf, c, slope) {
            stop = Some(k);
            break;
        }
        slope -= c.pivot * (sf.upper[c.var] - sf.lower[c.var]);
    }
    // 全てを越えても傾きが残るなら、最後の折れ点で止める(行が満たせないことは次の反復で分かる)
    let stop = stop.unwrap_or(candidates.len().checked_sub(1)?);
    let limit = candidates[stop].ratio + DUAL_FEASIBILITY;
    let chosen = (stop..candidates.len())
        .take_while(|&k| candidates[k].ratio <= limit)
        .max_by(|&a, &b| {
            let (a, b) = (&candidates[a], &candidates[b]);
            a.pivot.total_cmp(&b.pivot).then(b.var.cmp(&a.var))
        })?;
    let flips = candidates[..stop].iter().map(|c| c.var).collect();
    let c = &candidates[chosen];
    Some(Entering {
        var: c.var,
        step: c.ratio,
        flips,
    })
}
