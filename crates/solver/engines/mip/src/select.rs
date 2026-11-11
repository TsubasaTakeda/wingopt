//! 分枝する変数の選び方([`Selector`]、`mip.branching`):添字最小(`first`、ベース)・最も分数的(`most_fractional`)・
//! 擬似費用(`pseudocost`)・信頼度分枝(`reliability`)。
//!
//! 信頼度分枝は、擬似費用の点数の上位 `STRONG_CANDIDATES` 個のうち、記録が信頼できる回数に満たない変数だけ、
//! 2 つの子の LP を実際に解いて増え幅を測り(強い分枝)、擬似費用に記録する。信頼できる回数は `RELIABILITY` から、
//! 強い分枝の反復回数がほかの反復回数に比べて多いほど 1 まで減らす(強い分枝の手間を探索の手間の一定の割合に抑える)。説明は
//! `docs/book/src/techniques/mip/branching-and-rounding.md`。関連:`pseudocost.rs`、`branch.rs`(使う側)。

use std::time::Instant;

use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{LpConfig, LpData, LpStatus, solve_lp_from};

use crate::node::{Origin, Solved};
use crate::params::Branching;
use crate::pseudocost::{PseudoCosts, product};
use crate::tolerance::{
    INFEASIBLE_GAIN, INTEGRALITY, RELIABILITY, STRONG_CANDIDATES, STRONG_ITERATION_OFFSET,
    STRONG_ITERATION_PERCENT,
};

/// 分枝変数を選ぶ状態(擬似費用と、強い分枝で使う LP の写し)。
pub(crate) struct Selector {
    rule: Branching,
    costs: PseudoCosts,
    /// 目的が定数(費用が全て 0)か。そのときは子の下界が上がらないので、信頼度分枝でも強い分枝をしない。
    flat: bool,
    scratch: LpData,
    /// 強い分枝で使った LP の反復回数の合計。
    strong_iterations: u64,
}

/// 選んだ変数(全て整数なら `None`)と、強い分枝で使った LP の反復回数。
pub(crate) struct Choice {
    pub(crate) var: Option<usize>,
    pub(crate) iterations: u64,
}

impl Selector {
    pub(crate) fn new(data: &LpData, rule: Branching) -> Self {
        Self {
            rule,
            costs: PseudoCosts::new(data.lower.len()),
            flat: data.cost.iter().all(|&c| c == 0.0),
            scratch: data.clone(),
            strong_iterations: 0,
        }
    }

    /// 分枝で作った子(`origin`)の緩和の値 `value` を、擬似費用に記録する。
    pub(crate) fn record(&mut self, origin: &Origin, value: f64) {
        let gain = value - origin.parent_value;
        self.costs
            .record(origin.var, origin.up, origin.distance, gain);
    }

    /// ノード `node` の緩和の解で分枝する変数を選ぶ。`iterations` は探索でここまでに使った LP の反復回数(強い分枝の
    /// 分を含む)。
    pub(crate) fn choose(
        &mut self,
        integer: &[bool],
        node: &Solved<'_>,
        config: &LpConfig,
        (iterations, stop, deadline): (u64, &StopToken, Option<Instant>),
    ) -> Choice {
        let x = node.x;
        let distance = |j: usize| (x[j] - x[j].round()).abs();
        let candidates: Vec<usize> = (0..x.len())
            .filter(|&j| integer[j] && distance(j) > INTEGRALITY)
            .collect();
        let mut choice = Choice {
            var: None,
            iterations: 0,
        };
        // 点数が最大の変数(同点は添字の小さい方)
        let best = |scores: &[(usize, f64)]| {
            scores
                .iter()
                .fold(None, |best: Option<(usize, f64)>, &(j, s)| match best {
                    Some((_, b)) if b >= s => best,
                    _ => Some((j, s)),
                })
                .map(|(j, _)| j)
        };
        choice.var = match self.rule {
            Branching::First => candidates.first().copied(),
            Branching::MostFractional => {
                let scores: Vec<(usize, f64)> =
                    candidates.iter().map(|&j| (j, distance(j))).collect();
                best(&scores)
            }
            Branching::PseudoCost | Branching::Reliability => {
                let mut scores: Vec<(usize, f64)> = candidates
                    .iter()
                    .map(|&j| (j, self.costs.score(j, x[j])))
                    .collect();
                // 信頼度分枝:擬似費用の点数の上位のうち、信頼できない変数だけ子の LP を解いて測り直す。
                // 目的が定数なら子の下界は上がらず、測っても点数が変わらないので行わない
                if self.rule == Branching::Reliability && !self.flat {
                    let mut order: Vec<usize> = (0..scores.len()).collect();
                    order.sort_by(|&a, &b| scores[b].1.total_cmp(&scores[a].1).then(a.cmp(&b)));
                    let threshold = self.reliability(iterations);
                    for &k in order.iter().take(STRONG_CANDIDATES) {
                        let j = scores[k].0;
                        if self.costs.reliable(j, threshold) {
                            continue;
                        }
                        let (down, up, iterations) =
                            self.strong(j, x[j], node, config, stop, deadline);
                        choice.iterations += iterations;
                        self.strong_iterations += iterations;
                        scores[k].1 = product(down, up);
                    }
                }
                best(&scores)
            }
        };
        choice
    }

    /// 信頼できるとみなす記録の回数。強い分枝の反復回数が、ほかの反復回数の `STRONG_ITERATION_PERCENT` % に
    /// `STRONG_ITERATION_OFFSET` を足した予算に近づくほど、`RELIABILITY` から 1 まで線形に減らす。
    fn reliability(&self, iterations: u64) -> u32 {
        let strong = self.strong_iterations;
        let others = iterations.saturating_sub(strong);
        let budget =
            others.saturating_mul(STRONG_ITERATION_PERCENT) / 100 + STRONG_ITERATION_OFFSET;
        let left = budget.saturating_sub(strong);
        let extra = u64::from(RELIABILITY - 1).saturating_mul(left) / budget;
        1 + u32::try_from(extra).unwrap_or(RELIABILITY - 1)
    }

    /// 変数 `j`(値 `v`)の 2 つの子の LP を、今のノードの基底から解き、(下向き, 上向きの増え幅, 反復回数) を返す。
    /// 子が実行不能なら増え幅は `INFEASIBLE_GAIN`。解けたら擬似費用に記録する。
    fn strong(
        &mut self,
        j: usize,
        v: f64,
        node: &Solved<'_>,
        config: &LpConfig,
        stop: &StopToken,
        deadline: Option<Instant>,
    ) -> (f64, f64, u64) {
        let mut gains = [0.0; 2];
        let mut iterations = 0;
        for (d, up) in [false, true].into_iter().enumerate() {
            self.scratch.lower.copy_from_slice(node.lower);
            self.scratch.upper.copy_from_slice(node.upper);
            let distance = if up {
                self.scratch.lower[j] = v.ceil();
                v.ceil() - v
            } else {
                self.scratch.upper[j] = v.floor();
                v - v.floor()
            };
            let lp = solve_lp_from(&self.scratch, config, node.basis, stop, deadline, |_, _| {});
            iterations += lp.iterations;
            gains[d] = match lp.status {
                LpStatus::Optimal | LpStatus::OptimalInexact => {
                    let value = self.scratch.constant
                        + self
                            .scratch
                            .cost
                            .iter()
                            .zip(&lp.x)
                            .map(|(c, x)| c * x)
                            .sum::<f64>();
                    let gain = (value - node.value).max(0.0);
                    self.costs.record(j, up, distance, gain);
                    gain
                }
                LpStatus::Infeasible | LpStatus::InfeasibleOrUnbounded => INFEASIBLE_GAIN,
                _ => 0.0,
            };
        }
        (gains[0], gains[1], iterations)
    }
}
