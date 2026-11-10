//! 固定して解き直すヒューリスティック(`mip.fix_and_resolve`):LP 緩和の解の整数変数を丸めて固定し、残りの連続変数
//! だけの LP を解く。解ければ、その点は整数変数が整数で全ての行を満たす(実行可能解)。
//!
//! 丸め方は 2 通り試す:ロックの無い向き(無ければ最も近い整数。`locks.rs`)と、全て切り上げ(固定費の 0-1 変数を
//! 1 にすれば連続変数が動ける、ロットサイジングの段取りなど)。整数になった LP 緩和の解を丸めると行を破るときの
//! 仕上げ([`polish`])にも使う。説明は `docs/book/src/techniques/mip/heuristics.md`。関連:`heuristic.rs`(呼ぶ側)。

use std::time::Instant;

use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{LpConfig, LpData, LpStatus, solve_lp};

use crate::heuristic::{feasible, round_fractional, rounded};
use crate::locks::Locks;

/// 解き直しの結果:見つけた点(最小化の向きの目的値が最小のもの)と、LP の反復回数の合計。
pub(crate) struct Resolved {
    pub(crate) point: Option<Vec<f64>>,
    pub(crate) iterations: u64,
}

/// 緩和の解 `x` の整数変数を丸めて固定し、連続変数の LP を `config` で解く。
pub(crate) fn fix_and_resolve(
    data: &LpData,
    x: &[f64],
    integer: &[bool],
    locks: &Locks,
    config: &LpConfig,
    stop: &StopToken,
    deadline: Option<Instant>,
) -> Resolved {
    let mut result = Resolved {
        point: None,
        iterations: 0,
    };
    let mut candidates = vec![round_fractional(x, integer, |j, v| locks.round(j, v))];
    let upward = round_fractional(x, integer, |_, v| v.ceil());
    if upward != candidates[0] {
        candidates.push(upward);
    }
    let mut best = f64::INFINITY;
    for fixed in candidates {
        let Some(point) = resolve(data, &fixed, integer, config, stop, deadline, &mut result)
        else {
            continue;
        };
        let value: f64 = data.cost.iter().zip(&point).map(|(c, v)| c * v).sum();
        if value < best {
            best = value;
            result.point = Some(point);
        }
    }
    result
}

/// 整数になった LP 緩和の解 `x` の整数変数を丸めて固定し、連続変数を解き直す(丸めると LP の誤差で行を僅かに
/// 破るとき。整数変数が 1e-9 だけ 0 から外れ、`x ≤ M y` の連続変数がその分だけ正のままになるなど)。
pub(crate) fn polish(
    data: &LpData,
    x: &[f64],
    integer: &[bool],
    config: &LpConfig,
    stop: &StopToken,
    deadline: Option<Instant>,
) -> Resolved {
    let mut result = Resolved {
        point: None,
        iterations: 0,
    };
    let fixed = rounded(x.to_vec(), integer);
    // 最適と申告するときと同じ基準で確かめる(LP の誤差程度は許す)
    result.point = solve_fixed(data, &fixed, integer, config, (stop, deadline), &mut result)
        .filter(|point| data.infeasibility(point).is_negligible());
    result
}

/// 整数変数を `fixed` に固定して連続変数を解き、元の問題で実行可能な点を返す(固定と伝播 `fix_propagate.rs` が使う)。
pub(crate) fn resolve_fixed(
    data: &LpData,
    fixed: &[f64],
    integer: &[bool],
    config: &LpConfig,
    (stop, deadline): (&StopToken, Option<Instant>),
) -> Resolved {
    let mut result = Resolved {
        point: None,
        iterations: 0,
    };
    result.point = resolve(data, fixed, integer, config, stop, deadline, &mut result);
    result
}

/// 整数変数を `fixed` に固定して解く。連続変数が無ければ、`fixed` が実行可能か確かめるだけ。
fn resolve(
    data: &LpData,
    fixed: &[f64],
    integer: &[bool],
    config: &LpConfig,
    stop: &StopToken,
    deadline: Option<Instant>,
    result: &mut Resolved,
) -> Option<Vec<f64>> {
    let point = solve_fixed(data, fixed, integer, config, (stop, deadline), result)?;
    feasible(data, point)
}

/// 整数変数を `fixed` に固定した LP を解いた点(整数変数は固定した値そのもの)。連続変数が無ければ `fixed` を
/// 上下限に収めた点。解けなければ `None`。
fn solve_fixed(
    data: &LpData,
    fixed: &[f64],
    integer: &[bool],
    config: &LpConfig,
    (stop, deadline): (&StopToken, Option<Instant>),
    result: &mut Resolved,
) -> Option<Vec<f64>> {
    let mut lp = data.clone();
    for (j, &v) in fixed.iter().enumerate().filter(|&(j, _)| integer[j]) {
        let v = v.clamp(data.lower[j], data.upper[j]);
        (lp.lower[j], lp.upper[j]) = (v, v);
    }
    if integer.iter().all(|&i| i) {
        return Some(lp.lower);
    }
    let solved = solve_lp(&lp, config, stop, deadline, |_, _| {});
    result.iterations += solved.iterations;
    if !matches!(solved.status, LpStatus::Optimal | LpStatus::OptimalInexact) {
        return None;
    }
    // 整数変数は固定した値そのものにする(LP の丸め誤差を残さない)
    let mut point = solved.x;
    for (j, v) in point.iter_mut().enumerate().filter(|&(j, _)| integer[j]) {
        *v = lp.lower[j];
    }
    Some(point)
}
