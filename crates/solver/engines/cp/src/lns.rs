//! 大近傍探索(LNS、`cp.lns`)の近傍の選び方([`Neighbourhood`]):暫定解に固定せずに緩めるモデルの変数を選ぶ。
//! 緩める数は、近傍を探し尽くしたら増やし、失敗の上限で打ち切ったら減らす。説明は
//! `docs/book/src/techniques/cp/lns.md`。関連:`search.rs`(近傍を探す側)、`engine.rs`(制約でたどる)、`rng.rs`。

use std::collections::VecDeque;

use crate::engine::Engine;
use crate::num::{to_f64, to_i64};
use crate::params::Lns;
use crate::rng::Rng;
use crate::tolerance::{LNS_FRACTION, LNS_FRACTION_RANGE, LNS_FRACTION_STEP};

/// 緩める変数の選び方と、緩める割合。
pub(crate) struct Neighbourhood {
    kind: Lns,
    rng: Rng,
    /// 根で値が決まっていない変数のうち、緩める割合(無作為・制約でたどるの順。選び方ごとに調整する)。
    fraction: [f64; 2],
    /// 直前の近傍を制約でたどって選んだか(`mixed` では 1 回ごとに入れ替える)。
    by_graph: bool,
}

impl Neighbourhood {
    pub(crate) fn new(kind: Lns, seed: u64) -> Self {
        Self {
            kind,
            rng: Rng::new(seed),
            fraction: [LNS_FRACTION; 2],
            by_graph: true,
        }
    }

    /// 緩めるモデルの変数の印(長さ `n`)。`free` は根で値が決まっていないモデルの変数。
    pub(crate) fn relax(&mut self, free: &[usize], n: usize, engine: &Engine) -> Vec<bool> {
        self.by_graph = match self.kind {
            Lns::Graph => true,
            Lns::Mixed => !self.by_graph,
            Lns::Random | Lns::Off => false,
        };
        let mut relaxed = vec![false; n];
        if free.is_empty() {
            return relaxed;
        }
        let size = to_f64(i64::try_from(free.len()).unwrap_or(i64::MAX));
        let fraction = self.fraction[usize::from(self.by_graph)];
        let target = usize::try_from(to_i64((fraction * size).round()))
            .unwrap_or(1)
            .clamp(1, free.len());
        if self.by_graph {
            self.graph(free, target, engine, &mut relaxed);
        } else {
            self.random(free, target, &mut relaxed);
        }
        relaxed
    }

    /// 直前の近傍を探し尽くした(`exhausted`)なら、その選び方で緩める割合を増やし、失敗の上限で打ち切ったなら減らす。
    pub(crate) fn adapt(&mut self, exhausted: bool) {
        let step = if exhausted {
            LNS_FRACTION_STEP
        } else {
            -LNS_FRACTION_STEP
        };
        let (lo, hi) = LNS_FRACTION_RANGE;
        let fraction = &mut self.fraction[usize::from(self.by_graph)];
        *fraction = (*fraction + step).clamp(lo, hi);
    }

    /// 無作為に `target` 個を選ぶ。
    fn random(&mut self, free: &[usize], target: usize, relaxed: &mut [bool]) {
        let mut pool = free.to_vec();
        for k in 0..target {
            let pick = k + self.rng.below(pool.len() - k);
            pool.swap(k, pick);
            relaxed[pool[k]] = true;
        }
    }

    /// 無作為に選んだ変数から、同じ制約に入る変数を幅優先でたどって `target` 個を選ぶ。`target` より多くの変数を
    /// 持つ制約(目的や、全体にかかる行)はたどらない。たどり尽くしたら、別の変数から始め直す。
    fn graph(&mut self, free: &[usize], target: usize, engine: &Engine, relaxed: &mut [bool]) {
        let mut open = vec![false; relaxed.len()];
        for &v in free {
            open[v] = true;
        }
        let (mut count, mut queue) = (0, VecDeque::new());
        while count < target {
            if queue.is_empty() {
                let start = free[self.rng.below(free.len())];
                if relaxed[start] {
                    // 選び済みの変数に当たったら、選んでいない変数を前から探す
                    let Some(&next) = free.iter().find(|&&v| !relaxed[v]) else {
                        return;
                    };
                    queue.push_back(next);
                } else {
                    queue.push_back(start);
                }
                let v = queue[0];
                relaxed[v] = true;
                count += 1;
            }
            let Some(v) = queue.pop_front() else {
                continue;
            };
            for members in engine.related(v) {
                if members.len() > target {
                    continue;
                }
                for &u in members {
                    if count < target && u < relaxed.len() && open[u] && !relaxed[u] {
                        relaxed[u] = true;
                        count += 1;
                        queue.push_back(u);
                    }
                }
            }
        }
    }
}
