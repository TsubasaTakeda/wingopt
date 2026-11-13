//! RINS(`mip.rins`):暫定解があるとき、ノードの LP 緩和の解と暫定解で値が同じ整数変数を暫定解の値に固定し、
//! 残りの部分問題を、ノードの上限つきの分枝限定法(`branch.rs` の `search`。RINS は切る)で解いて暫定値より良い解を
//! 探す。説明は `docs/book/src/techniques/mip/heuristics.md`。関連:`branch.rs`(呼ぶ側と、部分問題を解く側)。

use std::time::Instant;

use wingopt_solver_api::StopToken;
use wingopt_solver_lp::LpData;

use crate::branch::{End, Incumbent, Limits, search};
use crate::config::{Branching, MipConfig};
use crate::cuts::CutKinds;
use crate::rng::Rng;
use crate::tolerance::{
    INTEGRALITY, RINS_FIXED, RINS_FIXED_RANGE, RINS_FIXED_STEP, RINS_INTERVAL,
    RINS_ITERATION_PERCENT, RINS_MAX_BACKOFF, RINS_NODES,
};

/// RINS の設定と、いつ試したか。
pub(crate) struct Rins {
    /// 部分問題の解き方(RINS は切る)。
    options: MipConfig,
    /// 最後に試したノードの番号と、そのときの暫定値。
    last: Option<(u64, f64)>,
    /// 部分問題で使った LP の反復回数の合計。
    spent: u64,
    /// そのうち、良い解が見つからなかった部分問題の分。
    wasted: u64,
    /// 足りない固定を選ぶ乱数。
    rng: Rng,
    /// 固定する整数変数の割合の下限(部分問題が上限で止まれば増やし、解き終えれば減らす)。
    fixed: f64,
    /// 続けて良い解が見つからなかった回数(試す間隔を 2 倍ずつ空ける)。
    stale: u32,
}

/// 部分問題で見つけた点(最小化の向きの目的値つき)と、使った LP の反復回数。
pub(crate) struct Rinsed {
    pub(crate) point: Option<(Vec<f64>, f64)>,
    pub(crate) iterations: u64,
}

impl Rins {
    pub(crate) fn new(options: &MipConfig) -> Self {
        let mut options = *options;
        options.heuristics.improvement.rins = false;
        // 部分問題は暫定解の近くを安く探すだけなので、LP を何度も解く工夫(強い分枝・解き直すヒューリスティック・
        // 根の切除平面)は使わない。1 つの LP は元の問題と同じ大きさで、これらが部分問題の手間の大半になった
        if matches!(options.branching, Branching::Reliability) {
            options.branching = Branching::PseudoCost;
        }
        options.heuristics.fix_and_resolve = false;
        options.heuristics.diving = false;
        options.heuristics.rounding.propagate = false;
        options.cuts = CutKinds::NONE;
        Self {
            options,
            last: None,
            spent: 0,
            wasted: 0,
            rng: Rng::new(options.seed),
            fixed: RINS_FIXED,
            stale: 0,
        }
    }

    /// `nodes` 番目のノードの LP 緩和の解 `x` と暫定解 `incumbent` で試す。暫定値が前に試したときから変わったか、
    /// 間隔(`RINS_INTERVAL` を、続けて良い解が見つからなかった回数だけ 2 倍したもの。最大 `RINS_MAX_BACKOFF` 回)
    /// たったときだけ試す。部分問題の LP の反復回数の合計が、元の探索の反復回数 `iterations`(RINS の分を含む)から
    /// RINS の分を引いたものに対して予算(`RINS_ITERATION_PERCENT`。良い解が見つからなかった分は 10%、全体は 30%)を
    /// 超えたら試さない。試さなければ `None`。
    pub(crate) fn run(
        &mut self,
        data: &LpData,
        integer: &[bool],
        x: &[f64],
        incumbent: &Incumbent,
        (nodes, iterations): (u64, u64),
        (stop, deadline): (&StopToken, Option<Instant>),
    ) -> Option<Rinsed> {
        let due = self
            .last
            .is_none_or(|(node, value)| incumbent.value < value || nodes >= node + self.interval());
        if !due || !self.within_budget(iterations) {
            return None;
        }
        self.last = Some((nodes, incumbent.value));
        let ints: Vec<usize> = (0..x.len()).filter(|&j| integer[j]).collect();
        let (mut agree, mut differ): (Vec<usize>, Vec<usize>) = ints
            .iter()
            .partition(|&&j| (x[j] - incumbent.x[j]).abs() <= INTEGRALITY);
        // 値が同じ変数が少なすぎれば部分問題が元と変わらないので、違う変数からも無作為に選んで割合 fixed まで固定する
        let target = self.fixed * f64::from(u32::try_from(ints.len()).unwrap_or(u32::MAX));
        while f64::from(u32::try_from(agree.len()).unwrap_or(u32::MAX)) < target
            && !differ.is_empty()
        {
            let pick = self.rng.below(differ.len());
            agree.push(differ.swap_remove(pick));
        }
        if differ.is_empty() {
            // 全て固定なら整数変数の探索が無い
            return None;
        }
        let mut sub = data.clone();
        for &j in &agree {
            sub.lower[j] = incumbent.x[j];
            sub.upper[j] = incumbent.x[j];
        }
        let limits = Limits {
            nodes: Some(RINS_NODES),
            cutoff: Some(incumbent.value),
            restart_gain: None,
        };
        let found = search(
            &sub,
            integer,
            self.options,
            limits,
            stop,
            deadline,
            |_, _, _| {},
        );
        self.spent += found.iterations;
        if found.incumbent.is_none() {
            self.wasted += found.iterations;
        }
        // 上限で止まった部分問題は大きすぎたので固定を増やし、解き終えた(より良い解の有無を示せた)なら減らす
        let change = if found.end == End::Completed {
            -RINS_FIXED_STEP
        } else {
            RINS_FIXED_STEP
        };
        let (lo, hi) = RINS_FIXED_RANGE;
        self.fixed = (self.fixed + change).clamp(lo, hi);
        self.stale = if found.incumbent.is_some() {
            0
        } else {
            self.stale + 1
        };
        Some(Rinsed {
            point: found.incumbent.map(|inc| (inc.x, inc.value)),
            iterations: found.iterations,
        })
    }

    /// 部分問題の反復回数の合計が、元の探索の反復回数に対して `RINS_ITERATION_PERCENT` の百分率以内か(良い解が
    /// 見つからなかった部分問題の分と、全ての分)。
    fn within_budget(&self, iterations: u64) -> bool {
        let own = iterations.saturating_sub(self.spent);
        let (wasted, total) = RINS_ITERATION_PERCENT;
        self.wasted.saturating_mul(100) <= own.saturating_mul(wasted)
            && self.spent.saturating_mul(100) <= own.saturating_mul(total)
    }

    /// 次に試すまでのノードの間隔。
    fn interval(&self) -> u64 {
        RINS_INTERVAL << self.stale.min(RINS_MAX_BACKOFF)
    }
}
