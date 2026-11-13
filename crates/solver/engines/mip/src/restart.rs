//! 暫定解が十分良くなったら、問題を締め直して探索をやり直す([`search_with_restarts`]、`mip.restart`)。
//!
//! 探索が `End::Restart` で止まるたびに、暫定値より良い解だけを残す形で問題を締める:暫定値を目的の上限にして根の
//! 上下限を伝播で詰め、0-1 変数を 1 つだけ含む片側の行で、その変数の係数を詰めた上下限から決まる値まで締める
//! (選言型の大きな M など)。締めた問題を、前の暫定解を引き継いで根から解き直す。探索の途中で LP の係数は変えない。
//! 説明は `docs/book/src/techniques/mip/restarts.md`。関連:`branch.rs`(`search_from`)、`solver.rs`。

use std::borrow::Cow;
use std::time::Instant;

use wingopt_solver_api::StopToken;
use wingopt_solver_lp::LpData;

use crate::bound::BoundRounding;
use crate::branch::{End, Incumbent, Limits, Search, search_from};
use crate::config::MipConfig;
use crate::node::root_node;
use crate::propagate::Propagator;
use crate::tolerance::{COEFFICIENT_MIN_ROOM, INTEGRALITY, RESTART_GAIN, RESTART_LIMIT};

/// 分枝限定法で解き、`mip.restart` が on で、締める係数の候補(0-1 変数を 1 つだけ含む片側の行)があれば、暫定解が
/// 良くなるたびに締め直してやり直す。`on_incumbent` に渡す作業量と
/// ノード数は、やり直す前の探索の分を含めた合計。
pub(crate) fn search_with_restarts(
    data: &LpData,
    integer: &[bool],
    options: MipConfig,
    (stop, deadline): (&StopToken, Option<Instant>),
    mut on_incumbent: impl FnMut(&Incumbent, u64, u64),
) -> Search {
    let mut current = Cow::Borrowed(data);
    let mut seed = None;
    let (mut iterations, mut nodes, mut restarts) = (0, 0, 0);
    let mut mir_kept = None;
    let restart = options.tightening.restart && has_single_binary_rows(data, integer);
    loop {
        let limits = Limits {
            restart_gain: (restart && restarts < RESTART_LIMIT).then_some(RESTART_GAIN),
            ..Limits::default()
        };
        let (spent, visited) = (iterations, nodes);
        let mut found = search_from(
            &current,
            integer,
            options,
            (limits, seed.take()),
            (stop, deadline),
            |inc, work, count| on_incumbent(inc, spent + work, visited + count),
        );
        iterations += found.iterations;
        nodes += found.nodes;
        mir_kept = mir_kept.or(found.mir_kept);
        (found.iterations, found.nodes, found.mir_kept) = (iterations, nodes, mir_kept);
        let (End::Restart, Some(incumbent)) = (&found.end, &found.incumbent) else {
            return found;
        };
        restarts += 1;
        let Some(tighter) = tighten(&current, integer, options, incumbent.value) else {
            // 暫定値より良い解は無い(伝播で範囲が空になった):暫定解が最適
            found.end = End::Completed;
            return found;
        };
        current = Cow::Owned(tighter);
        seed = found.incumbent;
    }
}

/// 目的値が `value` より良い解だけを残す形で `data` を締めた問題を返す(そのような解が無いと分かれば `None`)。
fn tighten(data: &LpData, integer: &[bool], options: MipConfig, value: f64) -> Option<LpData> {
    let rounding = BoundRounding::new(data, integer, options.pruning.objective_integrality);
    let cutoff = rounding.improving_limit(value) - data.constant;
    let root = root_node(data, integer)?;
    let (mut lower, mut upper) = (root.lower, root.upper);
    let propagator = Propagator::new(data, integer, options.pruning.exactly_one);
    if !propagator.propagate(data, &mut lower, &mut upper, None, Some(cutoff)) {
        return None;
    }
    let mut tighter = data.clone();
    tighter.lower = lower;
    tighter.upper = upper;
    tighten_coefficients(&mut tighter, integer);
    Some(tighter)
}

/// 0-1 変数(上下限が [0, 1] の整数変数)を 1 つだけ含む片側の行 `A(x) + m y ≤ b`(`≥` は向きを変えて同じ)で、
/// y が行を緩める側の余裕 d(m > 0 なら y = 0 のとき `b − max A(x)`、m < 0 なら y = 1 のとき `b − m − max A(x)`)
/// だけ m を 0 に近づける(m > 0 なら右辺も d 下げる)。整数の点の可否は変わらず、LP 緩和が締まる。
fn tighten_coefficients(data: &mut LpData, integer: &[bool]) {
    for i in 0..data.rows_len() {
        let Some((at, side)) = single_binary_row(data, integer, i) else {
            continue;
        };
        let (lo, hi) = (data.row_lower[i], data.row_upper[i]);
        let (start, end) = (data.rows.start[i], data.rows.start[i + 1]);
        let max_rest: f64 = (start..end)
            .filter(|&p| p != at)
            .map(|p| {
                let (j, a) = (data.rows.var[p].index(), side * data.rows.coef[p]);
                if a > 0.0 {
                    a * data.upper[j]
                } else {
                    a * data.lower[j]
                }
            })
            .sum();
        if !max_rest.is_finite() {
            continue;
        }
        let m = side * data.rows.coef[at];
        let b = side * if side > 0.0 { hi } else { lo };
        let room = if m > 0.0 {
            b - max_rest
        } else {
            b - m - max_rest
        };
        // 余裕が |m| 以上なら y の側に関わらず行は効かないので、そのままにする
        if room <= COEFFICIENT_MIN_ROOM * (1.0 + m.abs()) || room >= m.abs() {
            continue;
        }
        let (m, b) = if m > 0.0 {
            (m - room, b - room)
        } else {
            (m + room, b)
        };
        data.rows.coef[at] = side * m;
        if side > 0.0 {
            data.row_upper[i] = b;
        } else {
            data.row_lower[i] = -b;
        }
    }
}

/// 行 `i` が、0-1 変数(上下限が [0, 1] の整数変数)をちょうど 1 つと、固定されていないほかの変数を 1 つ以上含む片側の行なら、
/// (0-1 変数の項の位置, 向き)を返す。向きは `≤` の行なら 1、`≥` の行なら −1(向き × 行 ≤ 向き × 右辺 の形になる)。
fn single_binary_row(data: &LpData, integer: &[bool], i: usize) -> Option<(usize, f64)> {
    let side = match (data.row_lower[i].is_finite(), data.row_upper[i].is_finite()) {
        (false, true) => 1.0,
        (true, false) => -1.0,
        _ => return None,
    };
    let (start, end) = (data.rows.start[i], data.rows.start[i + 1]);
    let is_binary = |j: usize| {
        integer[j] && data.lower[j].abs() < INTEGRALITY && (data.upper[j] - 1.0).abs() < INTEGRALITY
    };
    let mut binaries = (start..end).filter(|&p| is_binary(data.rows.var[p].index()));
    // 固定された変数(対称性の固定で 0 にした 0-1 変数など)は数えない
    let general = (start..end).any(|p| {
        let j = data.rows.var[p].index();
        !is_binary(j) && data.upper[j] - data.lower[j] > INTEGRALITY
    });
    match (binaries.next(), binaries.next()) {
        (Some(at), None) if general => Some((at, side)),
        _ => None,
    }
}

/// 締める係数の候補(0-1 変数を 1 つだけ含む片側の行)があるか。無ければ、やり直しても問題は上下限しか変わらず、
/// 探索木を捨てるだけになる(グラフ彩色・一般化割当・時刻添字型など)。
fn has_single_binary_rows(data: &LpData, integer: &[bool]) -> bool {
    (0..data.rows_len()).any(|i| single_binary_row(data, integer, i).is_some())
}

#[cfg(test)]
mod tests {
    use wingopt_ir::{SparseRows, VarId};
    use wingopt_solver_lp::LpData;

    use super::tighten_coefficients;

    /// 選言型の行 `s_a − s_b + 100 y ≤ 100 − 3`(s は [0, 10])の大きな M が、窓から決まる 13 まで締まる。
    #[test]
    fn big_m_shrinks_to_the_window() {
        let mut rows = SparseRows::default();
        rows.push_row([(VarId(0), 1.0), (VarId(1), -1.0), (VarId(2), 100.0)]);
        // 同じ行を ≥ の向きで書いたもの:−s_a + s_b − 100 y ≥ −97
        rows.push_row([(VarId(0), -1.0), (VarId(1), 1.0), (VarId(2), -100.0)]);
        let mut data = LpData {
            lower: vec![0.0, 0.0, 0.0],
            upper: vec![10.0, 10.0, 1.0],
            cost: vec![0.0; 3],
            constant: 0.0,
            sense_sign: 1.0,
            rows,
            row_lower: vec![f64::NEG_INFINITY, -97.0],
            row_upper: vec![97.0, f64::INFINITY],
        };
        tighten_coefficients(&mut data, &[true, true, true]);
        // y = 0 のとき s_a − s_b ≤ 10 で足りる:m = 100 − 87 = 13、右辺 97 − 87 = 10
        assert_eq!(data.rows.row(0).1, &[1.0, -1.0, 13.0]);
        assert_eq!(data.row_upper[0], 10.0);
        assert_eq!(data.rows.row(1).1, &[-1.0, 1.0, -13.0]);
        assert_eq!(data.row_lower[1], -10.0);
    }
}
