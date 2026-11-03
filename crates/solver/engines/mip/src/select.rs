//! 分枝する変数の選び方([`Selector`]、`mip.branching`):添字最小(`first`、ベース)・最も分数的(`most_fractional`)・
//! 擬似費用(`pseudocost`)・信頼度分枝(`reliability`)。
//!
//! 信頼度分枝は、擬似費用の点数の上位 `STRONG_CANDIDATES` 個のうち、記録が `RELIABILITY` 回に満たない変数だけ、
//! 2 つの子の LP を実際に解いて増え幅を測り(強い分枝)、擬似費用に記録する。説明は
//! `docs/book/src/techniques/mip/branching-and-rounding.md`。関連:`pseudocost.rs`、`branch.rs`(使う側)。

use std::time::Instant;

use wingopt_solver_api::StopToken;
use wingopt_solver_lp::{LpBasis, LpConfig, LpData, LpStatus, solve_lp_from};

use crate::node::Origin;
use crate::params::Branching;
use crate::pseudocost::{PseudoCosts, product};
use crate::tolerance::{INFEASIBLE_GAIN, INTEGRALITY, RELIABILITY, STRONG_CANDIDATES};

/// 分枝変数を選ぶ状態(擬似費用と、強い分枝で使う LP の写し)。
pub(crate) struct Selector {
    rule: Branching,
    costs: PseudoCosts,
    scratch: LpData,
}

/// 強い分枝で子の LP を解くための、今のノードの情報。
pub(crate) struct Node<'a> {
    pub(crate) lower: &'a [f64],
    pub(crate) upper: &'a [f64],
    /// 今のノードの緩和の値(最小化の向き)。
    pub(crate) value: f64,
    pub(crate) basis: Option<&'a LpBasis>,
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
            scratch: data.clone(),
        }
    }

    /// 分枝で作った子(`origin`)の緩和の値 `value` を、擬似費用に記録する。
    pub(crate) fn record(&mut self, origin: &Origin, value: f64) {
        let gain = value - origin.parent_value;
        self.costs
            .record(origin.var, origin.up, origin.distance, gain);
    }

    /// 緩和の解 `x` で分枝する変数を選ぶ。
    pub(crate) fn choose(
        &mut self,
        x: &[f64],
        integer: &[bool],
        node: &Node<'_>,
        config: &LpConfig,
        stop: &StopToken,
        deadline: Option<Instant>,
    ) -> Choice {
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
            Branching::PseudoCost => {
                let scores: Vec<(usize, f64)> = candidates
                    .iter()
                    .map(|&j| (j, self.costs.score(j, x[j])))
                    .collect();
                best(&scores)
            }
            Branching::Reliability => {
                let mut scores: Vec<(usize, f64)> = candidates
                    .iter()
                    .map(|&j| (j, self.costs.score(j, x[j])))
                    .collect();
                // 擬似費用の点数の上位のうち、信頼できない変数だけ子の LP を解いて測り直す
                let mut order: Vec<usize> = (0..scores.len()).collect();
                order.sort_by(|&a, &b| scores[b].1.total_cmp(&scores[a].1).then(a.cmp(&b)));
                for &k in order.iter().take(STRONG_CANDIDATES) {
                    let j = scores[k].0;
                    if self.costs.reliable(j, RELIABILITY) {
                        continue;
                    }
                    let (down, up, iterations) = self.strong(j, x[j], node, config, stop, deadline);
                    choice.iterations += iterations;
                    scores[k].1 = product(down, up);
                }
                best(&scores)
            }
        };
        choice
    }

    /// 変数 `j`(値 `v`)の 2 つの子の LP を、今のノードの基底から解き、(下向き, 上向きの増え幅, 反復回数) を返す。
    /// 子が実行不能なら増え幅は `INFEASIBLE_GAIN`。解けたら擬似費用に記録する。
    fn strong(
        &mut self,
        j: usize,
        v: f64,
        node: &Node<'_>,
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
