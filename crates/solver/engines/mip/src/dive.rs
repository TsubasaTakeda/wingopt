//! 飛び込み(`mip.diving`):ノードの LP 緩和の解から、分数の整数変数を 1 つずつ切り上げて固定し、上下限を伝播して
//! LP を前の基底から解き直すことを、解が整数になるまで繰り返す。実行不能になったら、その歩で固定した変数を
//! 切り下げに変えて続ける(切り下げも駄目なら諦める)。実行可能解を探すだけの 0-1 の問題(n クイーン・時刻添字型の RCPSP)で、丸めでは届かない
//! 解を見つける(MIP-11)。説明は `docs/book/src/techniques/mip/heuristics.md`。関連:`heuristic.rs`(呼ぶ側)。

use std::time::Instant;

use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{LpBasis, LpConfig, LpData, LpStatus, solve_lp_from};

use crate::node::Solved;
use crate::propagate::Propagator;
use crate::tolerance::{DIVE_DEPTH, INTEGRALITY};

/// 飛び込みの結果:見つけた点と、LP の反復回数の合計。
pub(crate) struct Dived {
    pub(crate) point: Option<Vec<f64>>,
    pub(crate) iterations: u64,
}

/// `start` から飛び込む。LP は `config`(基底を受け渡せるよう presolve を切ったもの)で解く。
pub(crate) fn dive(
    data: &LpData,
    integer: &[bool],
    propagator: &Propagator,
    start: &Solved<'_>,
    config: &LpConfig,
    stop: &StopToken,
    deadline: Option<Instant>,
) -> Dived {
    let mut lp_data = data.clone();
    lp_data.lower.copy_from_slice(start.lower);
    lp_data.upper.copy_from_slice(start.upper);
    let mut x = start.x.to_vec();
    let mut basis = start.basis.cloned();
    let mut result = Dived {
        point: None,
        iterations: 0,
    };
    for _ in 0..DIVE_DEPTH {
        // 切り上げまでの距離が最も小さい分数の整数変数(0-1 なら 1 に最も近いもの)
        let Some(j) = (0..x.len())
            .filter(|&j| integer[j] && (x[j] - x[j].round()).abs() > INTEGRALITY)
            .min_by(|&a, &b| {
                (x[a].ceil() - x[a])
                    .total_cmp(&(x[b].ceil() - x[b]))
                    .then(a.cmp(&b))
            })
        else {
            // 全て整数:この点が実行可能解(整数変数は丸めた値)
            let mut point = x;
            for (v, _) in point.iter_mut().zip(integer).filter(|(_, i)| **i) {
                *v = v.round();
            }
            result.point = Some(point);
            return result;
        };
        let (saved_lower, saved_upper) = (lp_data.lower.clone(), lp_data.upper.clone());
        let mut solved = fix(&mut lp_data, propagator, data, j, x[j].ceil(), true)
            .then(|| {
                resolve(
                    &lp_data,
                    config,
                    basis.as_ref(),
                    stop,
                    deadline,
                    &mut result,
                )
            })
            .flatten();
        if solved.is_none() {
            // 切り上げが駄目なら、切り下げに変えて続ける(それも駄目なら諦める)
            lp_data.lower.clone_from(&saved_lower);
            lp_data.upper.clone_from(&saved_upper);
            solved = fix(&mut lp_data, propagator, data, j, x[j].floor(), false)
                .then(|| {
                    resolve(
                        &lp_data,
                        config,
                        basis.as_ref(),
                        stop,
                        deadline,
                        &mut result,
                    )
                })
                .flatten();
        }
        let Some((next_x, next_basis)) = solved else {
            return result;
        };
        x = next_x;
        basis = next_basis;
    }
    result
}

/// 変数 `j` を `value` に寄せて固定し(`up` なら下限、そうでなければ上限)、上下限を伝播する。空になれば false。
fn fix(
    lp: &mut LpData,
    propagator: &Propagator,
    data: &LpData,
    j: usize,
    value: f64,
    up: bool,
) -> bool {
    if up {
        lp.lower[j] = value;
    } else {
        lp.upper[j] = value;
    }
    if lp.lower[j] > lp.upper[j] {
        return false;
    }
    propagator.propagate(data, &mut lp.lower, &mut lp.upper, Some(&[j]), None)
}

/// LP を `basis` から解き直す。最適なら (解, 基底)。
fn resolve(
    lp: &LpData,
    config: &LpConfig,
    basis: Option<&LpBasis>,
    stop: &StopToken,
    deadline: Option<Instant>,
    result: &mut Dived,
) -> Option<(Vec<f64>, Option<LpBasis>)> {
    let solved = solve_lp_from(lp, config, basis, stop, deadline, |_, _| {});
    result.iterations += solved.iterations;
    matches!(solved.status, LpStatus::Optimal | LpStatus::OptimalInexact)
        .then_some((solved.x, solved.basis))
}
