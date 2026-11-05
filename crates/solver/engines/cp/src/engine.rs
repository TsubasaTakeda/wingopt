//! 伝播の待ち行列([`Engine`]):取りうる値が変わった変数を見張る伝播子を並べ、不動点まで呼ぶ。手間の大きい伝播子
//! (edge finding)は後回しの待ち行列に入れ、安い伝播子が不動点に達してから呼ぶ(不動点は同じで、呼ぶ回数が減る)。
//!
//! 失敗した伝播子の重み(dom/wdeg の wdeg)を数え、目的の上限(暫定値より良い解)をここで持つ。
//! 関連:`prop/`(伝播子)、`domain.rs`(変わった変数)、`search.rs`(使う側)。

use std::collections::VecDeque;

use crate::domain::{Conflict, Domains};
use crate::prop::Propagator;

/// 伝播子と、変数 → 伝播子の見張りの表、待ち行列。
pub(crate) struct Engine {
    props: Vec<Propagator>,
    watch: Vec<Vec<usize>>,
    /// 伝播子 → 見張る変数(重なりを除いたもの)。
    members: Vec<Vec<usize>>,
    queue: VecDeque<usize>,
    /// 後回しの待ち行列(手間の大きい伝播子。`queue` が空になってから呼ぶ)。
    deferred: VecDeque<usize>,
    queued: Vec<bool>,
    /// 伝播子ごとの失敗の数(dom/wdeg の重み。初めは 1)。
    weight: Vec<u64>,
    /// 目的 `Σ c_j x_j ≤ cutoff` の伝播子(線形の行か、被覆の行を使うもの)の番号(目的が無ければ `None`)。
    objective: Option<usize>,
    /// 伝播子を呼んだ回数(作業量)。
    pub(crate) calls: u64,
}

impl Engine {
    /// 伝播子 `props` と、目的の伝播子(上限は暫定解が見つかるまで +∞)から作る。
    pub(crate) fn new(
        n_vars: usize,
        mut props: Vec<Propagator>,
        objective: Option<Propagator>,
    ) -> Self {
        let objective = objective.map(|prop| {
            props.push(prop);
            props.len() - 1
        });
        let mut watch = vec![Vec::new(); n_vars];
        let mut members = Vec::with_capacity(props.len());
        for (p, prop) in props.iter().enumerate() {
            let mut vars = prop.vars();
            vars.sort_unstable();
            vars.dedup();
            for &v in &vars {
                watch[v].push(p);
            }
            members.push(vars);
        }
        let n = props.len();
        Self {
            props,
            watch,
            members,
            queue: VecDeque::new(),
            deferred: VecDeque::new(),
            queued: vec![false; n],
            weight: vec![1; n],
            objective,
            calls: 0,
        }
    }

    /// 目的の上限を `cutoff` にする(暫定解より良い解だけを探す)。
    pub(crate) fn set_cutoff(&mut self, cutoff: f64) {
        match self.objective.map(|p| &mut self.props[p]) {
            Some(Propagator::Linear(row)) => row.upper = cutoff,
            Some(Propagator::Budget(bound)) => bound.upper = cutoff,
            _ => {}
        }
    }

    /// 今の取りうる値での目的(定数項を除く)の下限。目的が無いか、目的の行が満たせなければ `None`。
    pub(crate) fn objective_bound(&self, d: &Domains) -> Option<f64> {
        match self.objective.map(|p| &self.props[p]) {
            Some(Propagator::Linear(row)) => Some(row.min_activity(d)),
            Some(Propagator::Budget(bound)) => bound.bound(d).ok(),
            _ => None,
        }
    }

    /// 不動点まで伝播する。`all` なら全ての伝播子から、そうでなければ変わった変数の伝播子(と目的)から始める。
    pub(crate) fn propagate(&mut self, d: &mut Domains, all: bool) -> Result<(), Conflict> {
        if all {
            (0..self.props.len()).for_each(|p| self.enqueue(p));
        }
        // 探索で戻ったあとは目的の上限が前より厳しいことがあるので、目的は毎回呼ぶ
        if let Some(p) = self.objective {
            self.enqueue(p);
        }
        self.enqueue_changed(d);
        while let Some(p) = self.queue.pop_front().or_else(|| self.deferred.pop_front()) {
            self.queued[p] = false;
            self.calls += 1;
            if let Err(conflict) = self.props[p].propagate(d) {
                self.weight[p] += 1;
                for q in self.queue.drain(..).chain(self.deferred.drain(..)) {
                    self.queued[q] = false;
                }
                d.take_changed();
                return Err(conflict);
            }
            self.enqueue_changed(d);
        }
        Ok(())
    }

    /// `v` を見張る費用の上限の伝播子(目的を含む)のどれかが、左辺の下限で 1 に選ぶ 0-1 変数か
    /// (`cp.cost_bound` が cardinality・shared のときだけ true になりうる)。
    pub(crate) fn chosen_by_bound(&self, v: usize, d: &Domains) -> bool {
        self.watch[v].iter().any(|&p| match &self.props[p] {
            Propagator::Budget(budget) => budget.chosen(v, d),
            _ => false,
        })
    }

    /// 変数 `v` を見張る伝播子ごとの、その伝播子が見張る変数(大近傍探索の近傍を制約でたどるのに使う)。
    pub(crate) fn related(&self, v: usize) -> impl Iterator<Item = &[usize]> {
        self.watch[v].iter().map(|&p| self.members[p].as_slice())
    }

    /// 変数 `v` を見張る伝播子の重みの和(dom/wdeg の分母)。
    pub(crate) fn var_weight(&self, v: usize) -> u64 {
        self.watch[v]
            .iter()
            .map(|&p| self.weight[p])
            .sum::<u64>()
            .max(1)
    }

    fn enqueue_changed(&mut self, d: &mut Domains) {
        for v in d.take_changed() {
            for k in 0..self.watch[v].len() {
                self.enqueue(self.watch[v][k]);
            }
        }
    }

    fn enqueue(&mut self, p: usize) {
        if !self.queued[p] {
            self.queued[p] = true;
            if self.props[p].deferred() {
                self.deferred.push_back(p);
            } else {
                self.queue.push_back(p);
            }
        }
    }
}
