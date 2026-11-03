//! 目的値の整数性による限界の切り上げ([`BoundRounding`])。目的値が「定数項 + 整数」にしかならない問題(暗黙の
//! 整数変数も数える。`implied.rs`)で、LP 緩和の限界 `z` を `c₀ + ⌈z − c₀⌉` に強める(`mip.objective_integrality`)。
//!
//! 説明と数式は `docs/book/src/techniques/mip/branch-and-bound.md`。関連:`branch.rs`(使う側)、`tolerance.rs`。

use wingopt_solver_lp::LpData;

use crate::implied::implied_integer;
use crate::tolerance::{BOUND_ROUNDING, OBJECTIVE_INTEGRALITY};

/// 限界の切り上げ。目的値が `offset + 整数` に限られるときだけ `offset` を持つ。
#[derive(Debug, Clone, Copy)]
pub(crate) struct BoundRounding {
    offset: Option<f64>,
}

impl BoundRounding {
    /// `enabled` で、かつ目的値が整数の刻みになる(整数変数と暗黙の整数変数(`implied.rs`)の費用が全て整数、
    /// 残りの連続変数の費用が全て 0)ときに有効。
    pub(crate) fn new(data: &LpData, integer: &[bool], enabled: bool) -> Self {
        let integral = |c: f64| (c - c.round()).abs() <= OBJECTIVE_INTEGRALITY;
        let lattice = enabled
            && data
                .cost
                .iter()
                .zip(implied_integer(data, integer))
                .all(|(&c, is_int)| if is_int { integral(c) } else { c == 0.0 });
        Self {
            offset: lattice.then_some(data.constant),
        }
    }

    /// 暫定値 `incumbent` より良い解の目的値(最小化の向き)が取りうる最大。目的値が整数の刻みなら 1 つ下の刻み。
    pub(crate) fn improving_limit(self, incumbent: f64) -> f64 {
        match self.offset {
            Some(_) => incumbent - 1.0 + BOUND_ROUNDING,
            None => incumbent,
        }
    }

    /// 限界 `bound`(最小化の向き)を強めた値。無効なら、そのまま返す。
    pub(crate) fn tighten(self, bound: f64) -> f64 {
        match self.offset {
            // LP 緩和の丸めの誤差で 5.0000001 が 6 にならないよう、少しだけ引いてから切り上げる
            Some(c0) if bound.is_finite() => c0 + (bound - c0 - BOUND_ROUNDING).ceil(),
            _ => bound,
        }
    }
}
