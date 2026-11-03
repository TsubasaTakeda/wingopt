//! 1-opt(`mip.one_opt`):実行可能な点の整数変数を 1 つずつ、目的が良くなる向きへ、全ての行と上下限を満たす限り
//! 動かす。集合被覆で全て切り上げた点から、余分な列を外す(MIP-6)。手間は O(非ゼロの数 + 整数変数の数 log)。
//! 説明は `docs/book/src/techniques/mip/heuristics.md`。関連:`heuristic.rs`(呼ぶ側)。

use wingopt_solver_lp::LpData;

use crate::tolerance::ROUNDING_FEASIBILITY;

/// 列ごとの (行, 係数)。
pub(crate) struct Columns {
    entries: Vec<Vec<(usize, f64)>>,
    /// 費用が 0 でない整数変数を、|費用| の大きい順に並べたもの。
    order: Vec<usize>,
}

impl Columns {
    pub(crate) fn new(data: &LpData, integer: &[bool]) -> Self {
        let mut entries = vec![Vec::new(); data.lower.len()];
        for i in 0..data.rows.len() {
            let (vars, coefs) = data.rows.row(i);
            for (v, &a) in vars.iter().zip(coefs) {
                entries[v.index()].push((i, a));
            }
        }
        let mut order: Vec<usize> = (0..data.cost.len())
            .filter(|&j| integer[j] && data.cost[j] != 0.0)
            .collect();
        order.sort_by(|&a, &b| {
            data.cost[b]
                .abs()
                .total_cmp(&data.cost[a].abs())
                .then(a.cmp(&b))
        });
        Self { entries, order }
    }

    /// 実行可能な点 `point` を、整数変数を 1 つずつ目的が良くなる向きに動かして改善する。
    pub(crate) fn improve(&self, data: &LpData, point: &mut [f64]) {
        let mut activity: Vec<f64> = (0..data.rows.len())
            .map(|i| data.rows.evaluate(i, point))
            .collect();
        let slack = |bound: f64| ROUNDING_FEASIBILITY * (1.0 + bound.abs());
        for &j in &self.order {
            // 最小化なので、費用が正なら下げ、負なら上げる
            let dir = if data.cost[j] > 0.0 { -1.0 } else { 1.0 };
            let bound = if dir < 0.0 {
                data.lower[j]
            } else {
                data.upper[j]
            };
            let mut room = (bound - point[j]).abs();
            for &(i, a) in &self.entries[j] {
                let delta = a * dir;
                let (lo, up) = (data.row_lower[i], data.row_upper[i]);
                if delta > 0.0 {
                    room = room.min((up + slack(up) - activity[i]) / delta);
                } else if delta < 0.0 {
                    room = room.min((activity[i] - lo + slack(lo)) / -delta);
                }
            }
            let step = room.floor();
            if step.is_finite() && step >= 1.0 {
                point[j] += dir * step;
                for &(i, a) in &self.entries[j] {
                    activity[i] += a * dir * step;
                }
            }
        }
    }
}
