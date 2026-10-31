//! 比の検定(ratio test):入る変数をどこまで動かせるか(歩幅 t)と、出る変数を決める。
//!
//! 実行可能な基底変数は上下限で止め、第 1 段階で実行不能な基底変数は実行可能側の上下限に届いたところで止める
//! (最初の折れ点で止める規則で、実行不能量が増えない)。入る変数自身の上下限の幅も候補にする。
//! 最小の比が同点なら添字の小さい変数を出す(Bland の規則)。関連:`simplex.rs`、`pricing.rs`。

use std::cmp::Ordering;

use super::pricing::Entering;
use crate::simplex::VarState;
use crate::standard_form::StandardForm;
use crate::tolerance::{PIVOT, PRIMAL_FEASIBILITY};

/// 歩幅 t だけ動かしたあとの基底の変化。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Step {
    /// 入る変数が反対側の上下限に着く(基底は変わらない)。
    Flip,
    /// 位置 `row` の基底変数が値 `value` で出て、状態 `leaves_as` になる。
    Pivot {
        row: usize,
        value: f64,
        leaves_as: VarState,
    },
}

/// 比の検定の結果。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ratio {
    pub(crate) t: f64,
    pub(crate) step: Step,
}

/// 入る変数 `e` について比の検定を行う。`alpha = B⁻¹ a_e`、`head` は基底変数の並び。
/// どこまでも動かせる(止める上下限が無い)なら `None`。
pub(crate) fn test(
    sf: &StandardForm,
    x: &[f64],
    head: &[usize],
    alpha: &[f64],
    e: Entering,
) -> Option<Ratio> {
    let range = sf.upper[e.var] - sf.lower[e.var];
    let mut best: Option<Ratio> = range.is_finite().then_some(Ratio {
        t: range,
        step: Step::Flip,
    });
    let mut best_var = usize::MAX;
    for (row, (&b, &a)) in head.iter().zip(alpha).enumerate() {
        if a.abs() < PIVOT {
            continue;
        }
        // 歩幅 1 あたりの基底変数の変化
        let delta = -e.dir * a;
        let Some((target, leaves_as)) = target_bound(sf, b, x[b], delta) else {
            continue;
        };
        let t = ((x[b] - target) / -delta).max(0.0);
        // 入る変数の上下限の幅と同点なら、基底を変えない Flip を優先する
        let better = best.is_none_or(|r| match t.total_cmp(&r.t) {
            Ordering::Less => true,
            Ordering::Equal => r.step != Step::Flip && b < best_var,
            Ordering::Greater => false,
        });
        if better {
            best = Some(Ratio {
                t,
                step: Step::Pivot {
                    row,
                    value: target,
                    leaves_as,
                },
            });
            best_var = b;
        }
    }
    best
}

/// 基底変数 `b`(値 `xb`)が変化率 `delta` で動くとき、止まる上下限と、出たあとの状態。止まらなければ `None`。
fn target_bound(sf: &StandardForm, b: usize, xb: f64, delta: f64) -> Option<(f64, VarState)> {
    let (lb, ub) = (sf.lower[b], sf.upper[b]);
    let tol = PRIMAL_FEASIBILITY;
    let (target, leaves_as) = if delta < 0.0 {
        if xb > ub + tol {
            (ub, VarState::AtUpper)
        } else if xb >= lb - tol {
            (lb, VarState::AtLower)
        } else {
            return None;
        }
    } else if xb < lb - tol {
        (lb, VarState::AtLower)
    } else if xb <= ub + tol {
        (ub, VarState::AtUpper)
    } else {
        return None;
    };
    target.is_finite().then_some((target, leaves_as))
}
