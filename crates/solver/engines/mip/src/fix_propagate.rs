//! 固定と伝播のヒューリスティック([`fix_and_propagate`]、`mip.fix_propagate`):LP を解き直さずに、ノードの LP 緩和の
//! 解を手がかりに整数変数を固定しては上下限を伝播する。まず「ちょうど 1 つが 1」の組(係数 1・右辺 1 の 0-1 変数の
//! 等式)を、LP の重心(組の中の位置を値で平均したもの)の小さい順に、組の中で添字の小さい変数から伝播が通るものを
//! 1 にする(時刻添字型の RCPSP では、LP で早く始まる仕事から、入る最も早い時刻に置く)。暫定解があれば、それより
//! 良いことも伝播に使う。残りの整数変数は値の
//! 大きい順に、0-1 変数は値が正なら 1 から、ほかは近い整数から試す。整数変数が全て決まれば連続変数の LP を解く。
//! 1 ノードの LP が重い問題で、飛び込みより多く試せる(LP-15)。説明は `docs/book/src/techniques/mip/heuristics.md`。
//! 関連:`heuristic.rs`(呼ぶ側)、`propagate.rs`。

use std::time::Instant;

use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{LpConfig, LpData};

use crate::fix_resolve::resolve_fixed;
use crate::node::Solved;
use crate::propagate::Propagator;
use crate::tolerance::INTEGRALITY;

/// 固定と伝播の結果:見つけた点と、最後の LP の反復回数。
pub(crate) struct Propagated {
    pub(crate) point: Option<Vec<f64>>,
    pub(crate) iterations: u64,
}

/// 固定していく上下限と、伝播・止める確かめの道具。
struct Fixer<'a> {
    data: &'a LpData,
    propagator: &'a Propagator,
    /// 目的 `cᵀx`(定数項を除く)の上限(暫定解より良い解だけを探す)。
    cutoff: Option<f64>,
    lower: Vec<f64>,
    upper: Vec<f64>,
}

impl Fixer<'_> {
    /// 変数 `j` を `value` に固定して伝播する。範囲が空になれば元に戻して false。
    fn try_fix(&mut self, j: usize, value: f64) -> bool {
        let (mut lo, mut up) = (self.lower.clone(), self.upper.clone());
        (lo[j], up[j]) = (value, value);
        if self
            .propagator
            .propagate(self.data, &mut lo, &mut up, Some(&[j]), self.cutoff)
        {
            (self.lower, self.upper) = (lo, up);
            true
        } else {
            false
        }
    }

    fn is_fixed(&self, j: usize) -> bool {
        self.upper[j] - self.lower[j] <= INTEGRALITY
    }
}

/// ノード `at` の上下限と LP 緩和の解から、固定と伝播で整数変数を全て決め、連続変数の LP を `config` で解く。
/// `cutoff` は目的 `cᵀx`(定数項を除く)の上限で、伝播に使う(暫定解より良い解だけを探す)。
pub(crate) fn fix_and_propagate(
    data: &LpData,
    integer: &[bool],
    propagator: &Propagator,
    (at, cutoff): (&Solved<'_>, Option<f64>),
    config: &LpConfig,
    (stop, deadline): (&StopToken, Option<Instant>),
) -> Propagated {
    let mut result = Propagated {
        point: None,
        iterations: 0,
    };
    let mut fixer = Fixer {
        data,
        propagator,
        cutoff,
        lower: at.lower.to_vec(),
        upper: at.upper.to_vec(),
    };
    if !propagator.propagate(data, &mut fixer.lower, &mut fixer.upper, None, cutoff) {
        return result;
    }
    let halted = || stop.is_stopped() || deadline.is_some_and(|d| Instant::now() >= d);
    let x = at.x;
    for group in groups_by_center(data, integer, x) {
        if halted() {
            return result;
        }
        if group.iter().any(|&j| fixer.lower[j] > 0.5) {
            continue;
        }
        let mut options: Vec<usize> = group
            .iter()
            .copied()
            .filter(|&j| fixer.upper[j] > 0.5)
            .collect();
        // 組の中は添字の順(時刻添字型では早い時刻)から:LP の重みの大きい時刻に置くと、期間に余裕の無い問題で
        // 後の仕事の入る時刻が無くなった(RCPSP 60 タスク seed 1)
        options.sort_unstable();
        if !options.into_iter().any(|j| fixer.try_fix(j, 1.0)) {
            return result;
        }
    }
    let mut rest: Vec<usize> = (0..x.len()).filter(|&j| integer[j]).collect();
    rest.sort_by(|&p, &q| x[q].total_cmp(&x[p]).then(p.cmp(&q)));
    for (step, &j) in rest.iter().enumerate() {
        if fixer.is_fixed(j) {
            continue;
        }
        if step % 64 == 0 && halted() {
            return result;
        }
        let (lo, up) = (fixer.lower[j], fixer.upper[j]);
        if !candidates(x[j], lo, up)
            .into_iter()
            .any(|v| fixer.try_fix(j, v))
        {
            return result;
        }
    }
    let solved = resolve_fixed(data, &fixer.lower, integer, config, (stop, deadline));
    result.iterations = solved.iterations;
    result.point = solved.point;
    result
}

/// 「ちょうど 1 つが 1」の組(変数は添字の順)を、LP の重心 `Σ_k k x_k`(k は組の中の位置)の小さい順に並べる。
fn groups_by_center(data: &LpData, integer: &[bool], x: &[f64]) -> Vec<Vec<usize>> {
    let near = |a: f64, b: f64| (a - b).abs() <= INTEGRALITY;
    let mut groups: Vec<(f64, Vec<usize>)> = Vec::new();
    for i in 0..data.rows_len() {
        let (vars, coefs) = data.rows.row(i);
        let exactly_one = near(data.row_lower[i], 1.0)
            && near(data.row_upper[i], 1.0)
            && vars.len() >= 2
            && coefs.iter().all(|&a| near(a, 1.0))
            && vars.iter().all(|v| {
                let j = v.index();
                integer[j] && data.lower[j] >= 0.0 && data.upper[j] <= 1.0
            });
        if exactly_one {
            let mut group: Vec<usize> = vars.iter().map(|v| v.index()).collect();
            group.sort_unstable();
            let center: f64 = group
                .iter()
                .zip(0u32..)
                .map(|(&j, k)| f64::from(k) * x[j])
                .sum();
            groups.push((center, group));
        }
    }
    groups.sort_by(|p, q| p.0.total_cmp(&q.0));
    groups.into_iter().map(|(_, g)| g).collect()
}

/// 変数を固定する値の試す順:LP の値 `v` が正の 0-1 変数は 1 → 0、ほかは近い整数 → もう一方(上下限に収める)。
fn candidates(v: f64, lo: f64, up: f64) -> Vec<f64> {
    let first = if lo >= 0.0 && up <= 1.0 && v > INTEGRALITY {
        1.0
    } else {
        v.round()
    };
    let second = if v >= first { first + 1.0 } else { first - 1.0 };
    let mut values = Vec::with_capacity(2);
    for value in [first, second] {
        let value = value.clamp(lo, up);
        if !values.contains(&value) {
            values.push(value);
        }
    }
    values
}
