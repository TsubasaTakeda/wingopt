//! 深さ優先の探索([`search`]):変数を 1 つ選び「x = 下限」と「x ≥ 下限 + 1」に分ける。解が見つかるたびに
//! 目的の上限を締めて探し続け(暫定値より良い解だけを探す)、探し尽くせば最適。
//!
//! 変数の選び方は `cp.variable_selection`、再出発は `cp.restarts`(Luby 列)。再出発のたびに、暫定解の近くを探す
//! (大近傍探索、`cp.lns`)。関連:`engine.rs`、`domain.rs`、`lns.rs`、`solver.rs`。

use std::time::Instant;

use wingopt_ir::Termination;
use wingopt_solver_api::StopToken;

use crate::compile::{Compiled, Objective};
use crate::domain::Domains;
use crate::engine::Engine;
use crate::lns::Neighbourhood;
use crate::params::{CpConfig, Lns, ValueSelection, VariableSelection};
use crate::tolerance::{LNS_FAILURES, LNS_MAX_HALVINGS, RESTART_BASE, STOP_CHECK_INTERVAL};

/// 探索の終わり方。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum End {
    /// 探し尽くした(暫定解があれば最適、無ければ実行不能)。
    Completed,
    /// 時間制限や停止の合図で止まった。
    Stopped(Termination),
}

/// 暫定解(変数の値と、最小化の向きの目的値)。
#[derive(Debug, Clone)]
pub(crate) struct Incumbent {
    pub(crate) values: Vec<i64>,
    pub(crate) value: f64,
}

/// 探索の結果。
pub(crate) struct Search {
    pub(crate) end: End,
    pub(crate) incumbent: Option<Incumbent>,
    pub(crate) nodes: u64,
    pub(crate) work: u64,
    /// 根の伝播のあとの目的の下限(最小化の向き。全ての解はこれ以上)。
    pub(crate) bound: Option<f64>,
}

/// 深さ優先の探索を止めた理由。
enum Pause {
    /// 探し尽くした(目的が無ければ、最初の解で止めたときも)。
    Exhausted,
    /// 失敗の数が上限に達した。
    Limit,
    /// 時間制限や停止の合図。
    Stopped(Termination),
}

/// 停止の合図と時間制限。
struct Clock<'a> {
    stop: &'a StopToken,
    deadline: Option<Instant>,
}

impl Clock<'_> {
    fn check(&self) -> Option<Termination> {
        if self.stop.is_stopped() {
            return Some(Termination::Interrupted);
        }
        self.deadline
            .is_some_and(|t| Instant::now() >= t)
            .then_some(Termination::TimeLimit)
    }
}

/// 探索の 1 段:分けた変数と値、右の枝(x ≠ 値)を試したか。
struct Frame {
    var: usize,
    value: i64,
    right: bool,
}

/// 探索の状態。
struct State {
    objective: Option<Objective>,
    config: CpConfig,
    domains: Domains,
    engine: Engine,
    stack: Vec<Frame>,
    nodes: u64,
    /// モデルの変数の数(解はこれだけを返す。後ろはエンジンが足した順序の変数)。
    model_vars: usize,
    /// 先に決める変数(順序の変数)。
    first: Vec<bool>,
    /// 探索の段より下にある段の数(大近傍探索で暫定解に固定した段があれば 1)。
    floor: usize,
    best: Option<Incumbent>,
    /// 次に停止の合図と時間制限を確かめる、伝播子を呼んだ回数。
    next_check: u64,
}

/// `compiled` を探索する。暫定解が見つかるたびに `on_incumbent(暫定解, 作業量, ノード数)` を呼ぶ。`seed` は大近傍探索の
/// 近傍の選び方に使う。
pub(crate) fn search(
    compiled: Compiled,
    config: CpConfig,
    seed: u64,
    stop: &StopToken,
    deadline: Option<Instant>,
    mut on_incumbent: impl FnMut(&Incumbent, u64, u64),
) -> Search {
    let Compiled {
        bounds,
        props,
        objective,
        cutoff,
        model_vars,
        orders,
    } = compiled;
    let mut first = vec![false; bounds.len()];
    for v in orders {
        first[v] = true;
    }
    let mut s = State {
        objective,
        config,
        domains: Domains::new(&bounds),
        engine: Engine::new(bounds.len(), props, cutoff),
        stack: Vec::new(),
        nodes: 0,
        model_vars,
        first,
        floor: 0,
        best: None,
        next_check: 0,
    };
    let clock = Clock { stop, deadline };
    let mut restart = Luby::default();
    let mut neighbourhood = Neighbourhood::new(config.lns, seed);
    // 続けて近傍で暫定解が良くならなかった回数
    let mut stale = 0u32;
    let mut ok = s.engine.propagate(&mut s.domains, true).is_ok();
    let constant = s.objective.as_ref().map_or(0.0, |o| o.constant);
    let bound = if ok {
        s.engine.objective_bound(&s.domains).map(|b| b + constant)
    } else {
        None
    };
    let end = loop {
        let limit = if config.restarts {
            restart.next() * RESTART_BASE
        } else {
            u64::MAX
        };
        match s.dive(ok, limit, &clock, &mut on_incumbent).0 {
            Pause::Limit => {}
            Pause::Exhausted => break End::Completed,
            Pause::Stopped(t) => break End::Stopped(t),
        }
        s.unwind();
        let lns = config.lns != Lns::Off && s.objective.is_some();
        if let Some(before) = s.best.as_ref().map(|b| b.value).filter(|_| lns) {
            // 近傍で良くならなかった回数だけ、次の近傍の失敗の数を半分にする(証明を遅くしすぎない)
            let budget = limit >> stale.min(LNS_MAX_HALVINGS);
            if let Some(t) = s.neighbourhoods(budget, &mut neighbourhood, &clock, &mut on_incumbent)
            {
                break End::Stopped(t);
            }
            let improved = s.best.as_ref().is_some_and(|b| b.value < before);
            stale = if improved { 0 } else { stale + 1 };
        }
        ok = s.engine.propagate(&mut s.domains, true).is_ok();
        if !ok {
            break End::Completed;
        }
    };
    Search {
        end,
        incumbent: s.best,
        nodes: s.nodes,
        work: s.engine.calls,
        bound,
    }
}

impl State {
    /// 今の状態から深さ優先で探す。失敗が `limit` 回に達したら(根に戻っていなければ)止める。暫定解が見つかるたびに
    /// 目的の上限を締めて探し続ける。返すのは止めた理由と失敗の数。
    fn dive(
        &mut self,
        mut ok: bool,
        limit: u64,
        clock: &Clock,
        on_incumbent: &mut impl FnMut(&Incumbent, u64, u64),
    ) -> (Pause, u64) {
        let mut failures = 0u64;
        loop {
            if self.engine.calls >= self.next_check {
                self.next_check = self.engine.calls + STOP_CHECK_INTERVAL;
                if let Some(t) = clock.check() {
                    return (Pause::Stopped(t), failures);
                }
            }
            if ok {
                if let Some(var) = self.choose() {
                    let value = self.value(var);
                    self.stack.push(Frame {
                        var,
                        value,
                        right: false,
                    });
                    self.domains.push_level();
                    self.nodes += 1;
                    ok = self.domains.fix(var, value).is_ok()
                        && self.engine.propagate(&mut self.domains, false).is_ok();
                    continue;
                }
                let found = self.solution();
                if let Some(objective) = &self.objective {
                    self.engine
                        .set_cutoff(objective.improving_limit(found.value));
                }
                on_incumbent(&found, self.engine.calls, self.nodes);
                self.best = Some(found);
                if self.objective.is_none() {
                    return (Pause::Exhausted, failures);
                }
            }
            failures += 1;
            if failures >= limit && !self.stack.is_empty() {
                return (Pause::Limit, failures);
            }
            match self.backtrack() {
                Some(result) => ok = result,
                None => return (Pause::Exhausted, failures),
            }
        }
    }

    /// 大近傍探索:失敗の数が `budget` に達するまで、暫定解のうち緩める変数以外を固定した近傍を探す(1 回の近傍は
    /// 失敗 `LNS_FAILURES` 回まで)。近傍で見つけた解は暫定解になり、目的の上限も締まる。止まれば `Some`。
    fn neighbourhoods(
        &mut self,
        budget: u64,
        neighbourhood: &mut Neighbourhood,
        clock: &Clock,
        on_incumbent: &mut impl FnMut(&Incumbent, u64, u64),
    ) -> Option<Termination> {
        // 根(暫定値の上限を含めて伝播したもの)で値が決まっていない変数だけを緩める候補にする
        if self.engine.propagate(&mut self.domains, true).is_err() {
            return None;
        }
        let free: Vec<usize> = (0..self.model_vars)
            .filter(|&v| !self.domains.is_fixed(v))
            .collect();
        let mut spent = 0u64;
        while spent < budget {
            let values = self.best.as_ref()?.values.clone();
            let relaxed = neighbourhood.relax(&free, self.model_vars, &self.engine);
            self.domains.push_level();
            self.floor = 1;
            let ok = free
                .iter()
                .all(|&v| relaxed[v] || self.domains.fix(v, values[v]).is_ok())
                && self.engine.propagate(&mut self.domains, false).is_ok();
            let (pause, failures) = self.dive(ok, LNS_FAILURES, clock, on_incumbent);
            spent += failures.max(1);
            self.unwind();
            match pause {
                Pause::Stopped(t) => return Some(t),
                Pause::Exhausted => neighbourhood.adapt(true),
                Pause::Limit => neighbourhood.adapt(false),
            }
        }
        None
    }

    /// 根に戻る(探索の段と、大近傍探索で固定した段を捨てる)。
    fn unwind(&mut self) {
        self.stack.clear();
        self.domains.backtrack(0);
        self.floor = 0;
    }

    /// 次に分ける変数(値が決まっていない変数が無ければ `None`)。
    fn choose(&self) -> Option<usize> {
        // 順序の変数が残っていれば、それを先に決める
        self.choose_among(true).or_else(|| self.choose_among(false))
    }

    /// 値が決まっていない変数のうち、`first` の印が `first` のものから選ぶ。
    fn choose_among(&self, first: bool) -> Option<usize> {
        let d = &self.domains;
        let open = (0..d.len()).filter(|&v| !d.is_fixed(v) && self.first[v] == first);
        match self.config.variable_selection {
            VariableSelection::InputOrder => open.min(),
            VariableSelection::FirstFail => open.min_by_key(|&v| (d.size(v), v)),
            VariableSelection::DomWdeg => open.min_by(|&a, &b| {
                // size_a / w_a < size_b / w_b を、割り算をせずに比べる
                let left = u128::from(d.size(a)) * u128::from(self.engine.var_weight(b));
                let right = u128::from(d.size(b)) * u128::from(self.engine.var_weight(a));
                left.cmp(&right).then(a.cmp(&b))
            }),
        }
    }

    /// 分けた変数 `var` で最初に試す値(`cp.value_selection`)。右の枝はこの値を外すので、端でない値は値ごとの印を
    /// 持つ変数だけで選ぶ。
    fn value(&self, var: usize) -> i64 {
        let d = &self.domains;
        let (lo, hi) = (d.lower(var), d.upper(var));
        match self.config.value_selection {
            ValueSelection::Middle if d.has_holes(var) => {
                let middle = lo + (hi - lo) / 2;
                d.values(var)
                    .min_by_key(|&x| ((x - middle).abs(), x))
                    .unwrap_or(lo)
            }
            ValueSelection::Objective if self.engine.chosen_by_bound(var, d) => hi,
            _ => lo,
        }
    }

    /// 失敗した枝から戻り、まだ試していない右の枝を試す。試す枝が無ければ `None`(探し尽くした)。
    fn backtrack(&mut self) -> Option<bool> {
        while let Some(frame) = self.stack.pop() {
            self.domains.backtrack(self.floor + self.stack.len());
            if frame.right {
                continue;
            }
            self.stack.push(Frame {
                right: true,
                ..frame
            });
            self.domains.push_level();
            self.nodes += 1;
            let ok = self.domains.remove(frame.var, frame.value).is_ok()
                && self.engine.propagate(&mut self.domains, false).is_ok();
            return Some(ok);
        }
        None
    }

    /// 全ての変数の値が決まった状態を、暫定解にする。
    fn solution(&self) -> Incumbent {
        let values: Vec<i64> = (0..self.model_vars)
            .map(|v| self.domains.lower(v))
            .collect();
        Incumbent {
            value: self.objective.as_ref().map_or(0.0, |o| o.value(&values)),
            values,
        }
    }
}

/// Luby 列 1, 1, 2, 1, 1, 2, 4, 1, …(再出発の間隔の倍数)。
#[derive(Default)]
struct Luby {
    index: u64,
}

impl Luby {
    fn next(&mut self) -> u64 {
        self.index += 1;
        luby(self.index)
    }
}

/// Luby 列の `i` 番目(1 始まり)。
fn luby(mut i: u64) -> u64 {
    loop {
        // i = 2^k − 1 なら 2^(k−1)、そうでなければ 2^(k−1) − 1 を引いた位置の値
        let k = 64 - i.leading_zeros();
        if i == (1u64 << k) - 1 {
            return 1u64 << (k - 1);
        }
        i -= (1u64 << (k - 1)) - 1;
    }
}

#[cfg(test)]
mod tests {
    use super::luby;

    #[test]
    fn luby_sequence_starts_as_expected() {
        let seq: Vec<u64> = (1..=15).map(luby).collect();
        assert_eq!(seq, [1, 1, 2, 1, 1, 2, 4, 1, 1, 2, 1, 1, 2, 4, 8]);
    }
}
