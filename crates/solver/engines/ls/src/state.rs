//! 局所探索の状態([`State`]):変数の値・制約ごとの違反量と重み・違反している制約の集まり・タブー。
//!
//! 手は「変数と値の組の列」で表し、[`State::evaluate`] で重み付きの和の変化を測り、[`State::apply`] で打つ。
//! 決まる変数(`y = Σ a x + c`)は入力が変わるたびに計算し直す。関連:`search.rs`(手を選ぶ側)、`compile.rs`。

use crate::defined::Definition;
use crate::incremental::Incremental;
use crate::tolerance::TABU_TENURE;
use crate::violation::Constraint;

/// 局所探索の状態。
pub(crate) struct State {
    pub(crate) bounds: Vec<(i64, i64)>,
    pub(crate) constraints: Vec<Constraint>,
    /// 決まる変数の定義(探索で直接は動かさない)。
    pub(crate) defined: Vec<Option<Definition>>,
    /// 変数 → その変数を入力に持つ決まる変数。
    dependents: Vec<Vec<usize>>,
    /// 変数 → その変数を含む制約。
    watch: Vec<Vec<usize>>,
    pub(crate) x: Vec<i64>,
    violation: Vec<f64>,
    /// 違反量の差分の計算(`all_different` と線形制約)。他の制約は `None`(毎回数え直す)。
    incremental: Vec<Option<Incremental>>,
    pub(crate) weight: Vec<f64>,
    /// 違反している制約(順不同)と、制約 → その中の位置。
    pub(crate) violated: Vec<usize>,
    position: Vec<Option<usize>>,
    /// 変数を動かしてよくなる反復。
    tabu_until: Vec<u64>,
    /// 今の違反量の和と、これまでで最小の違反量の和(タブーを破ってよい手の基準)。
    total: f64,
    best_total: f64,
    /// 1 手で調べる制約の重複を除く印。
    stamp: Vec<u64>,
    clock: u64,
}

/// 手を打ったときの変化:重み付きの和と、違反量の和。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Change {
    pub(crate) weighted: f64,
    pub(crate) raw: f64,
}

impl State {
    pub(crate) fn new(
        bounds: Vec<(i64, i64)>,
        constraints: Vec<Constraint>,
        defined: Vec<Option<Definition>>,
    ) -> Self {
        let n = bounds.len();
        let mut watch = vec![Vec::new(); n];
        for (c, con) in constraints.iter().enumerate() {
            let mut vars = con.vars();
            vars.sort_unstable();
            vars.dedup();
            for v in vars {
                watch[v].push(c);
            }
        }
        let mut dependents = vec![Vec::new(); n];
        for (y, def) in defined.iter().enumerate() {
            for v in def.iter().flat_map(Definition::inputs) {
                dependents[v].push(y);
            }
        }
        // 初めの値:0 に最も近い値(決まる変数は計算する)
        let mut x: Vec<i64> = bounds.iter().map(|&(lo, hi)| 0.clamp(lo, hi)).collect();
        for (y, def) in defined.iter().enumerate() {
            if let Some(d) = def {
                x[y] = d.value(&x);
            }
        }
        let violation: Vec<f64> = constraints.iter().map(|c| c.violation(&x)).collect();
        let incremental = constraints
            .iter()
            .map(|c| Incremental::new(c, &x))
            .collect();
        let m = constraints.len();
        let mut s = Self {
            bounds,
            constraints,
            defined,
            dependents,
            watch,
            x,
            violation,
            incremental,
            weight: vec![1.0; m],
            violated: Vec::new(),
            position: vec![None; m],
            tabu_until: vec![0; n],
            total: 0.0,
            best_total: 0.0,
            stamp: vec![0; m],
            clock: 0,
        };
        for c in 0..m {
            s.mark(c);
        }
        s.total = s.violation.iter().sum();
        s.best_total = s.total;
        s
    }

    /// 探索で動かせる変数(決まる変数は、その入力に置き換える)。
    pub(crate) fn movable(&self, vars: &[usize]) -> Vec<usize> {
        let mut out = Vec::with_capacity(vars.len());
        for &v in vars {
            match &self.defined[v] {
                Some(d) => out.extend(d.inputs()),
                None => out.push(v),
            }
        }
        out.sort_unstable();
        out.dedup();
        out.retain(|&v| self.bounds[v].0 < self.bounds[v].1);
        out
    }

    /// 変数 `v` がタブーか(反復 `it` で)。
    pub(crate) fn is_tabu(&self, v: usize, it: u64) -> bool {
        self.tabu_until[v] > it
    }

    /// 手がタブーを破ってよいか(違反量の和の最小を更新する)。
    pub(crate) fn aspires(&self, change: Change) -> bool {
        self.total + change.raw < self.best_total
    }

    /// 手 `moves`(変数と値の組)を打ったときの変化。状態は元に戻す。
    pub(crate) fn evaluate(&mut self, moves: &[(usize, i64)]) -> Change {
        let touched = self.touched(moves);
        let saved: Vec<(usize, i64)> = touched.iter().map(|&v| (v, self.x[v])).collect();
        self.set(moves);
        let affected = self.affected(&touched);
        let mut change = Change {
            weighted: 0.0,
            raw: 0.0,
        };
        for c in affected {
            let diff = match self.incremental[c].as_mut() {
                Some(inc) => {
                    let diff = inc.change(&self.constraints[c], &saved, &self.x, self.violation[c]);
                    inc.undo(&saved, &self.x);
                    diff
                }
                None => self.constraints[c].violation(&self.x) - self.violation[c],
            };
            change.weighted += self.weight[c] * diff;
            change.raw += diff;
        }
        for (v, old) in saved {
            self.x[v] = old;
        }
        change
    }

    /// 手 `moves` を打つ。動かした変数は反復 `it` から `TABU_TENURE` の間タブーにする。
    pub(crate) fn apply(&mut self, moves: &[(usize, i64)], it: u64) {
        let touched = self.touched(moves);
        let saved: Vec<(usize, i64)> = touched.iter().map(|&v| (v, self.x[v])).collect();
        self.set(moves);
        for c in self.affected(&touched) {
            match self.incremental[c].as_mut() {
                // 値ごとの数は差分で動かし、線形制約は値を計算し直す
                Some(inc) if inc.is_counting() => {
                    let diff = inc.change(&self.constraints[c], &saved, &self.x, self.violation[c]);
                    self.total += diff;
                    self.violation[c] += diff;
                    self.mark(c);
                }
                Some(inc) => {
                    inc.settle(&self.constraints[c], &self.x);
                    self.refresh(c);
                }
                None => self.refresh(c),
            }
        }
        for &(v, _) in moves {
            self.tabu_until[v] = it + TABU_TENURE;
        }
        self.best_total = self.best_total.min(self.total);
    }

    /// 制約 `row`(目的の行)の上限を `limit` にする。
    pub(crate) fn tighten(&mut self, row: usize, limit: f64) {
        if let Constraint::Linear { upper, .. } = &mut self.constraints[row] {
            *upper = limit;
        }
        self.refresh(row);
        self.best_total = self.total;
    }

    /// 動かす変数と、それで値が変わる決まる変数。
    fn touched(&self, moves: &[(usize, i64)]) -> Vec<usize> {
        let mut vars: Vec<usize> = moves.iter().map(|&(v, _)| v).collect();
        for &(v, _) in moves {
            vars.extend(&self.dependents[v]);
        }
        vars.sort_unstable();
        vars.dedup();
        vars
    }

    /// 値を変え、決まる変数を計算し直す。
    fn set(&mut self, moves: &[(usize, i64)]) {
        for &(v, value) in moves {
            self.x[v] = value;
        }
        for &(v, _) in moves {
            for k in 0..self.dependents[v].len() {
                let y = self.dependents[v][k];
                if let Some(d) = &self.defined[y] {
                    self.x[y] = d.value(&self.x);
                }
            }
        }
    }

    /// 変数 `vars` を含む制約(重複なし)。
    fn affected(&mut self, vars: &[usize]) -> Vec<usize> {
        self.clock += 1;
        let mut out = Vec::new();
        for &v in vars {
            for &c in &self.watch[v] {
                if self.stamp[c] != self.clock {
                    self.stamp[c] = self.clock;
                    out.push(c);
                }
            }
        }
        out
    }

    fn refresh(&mut self, c: usize) {
        let new = self.constraints[c].violation(&self.x);
        self.total += new - self.violation[c];
        self.violation[c] = new;
        self.mark(c);
    }

    /// 制約 `c` の違反量に合わせて、違反している制約の集まりを直す。
    fn mark(&mut self, c: usize) {
        match (self.violation[c] > 0.0, self.position[c]) {
            (true, None) => {
                self.position[c] = Some(self.violated.len());
                self.violated.push(c);
            }
            (false, Some(p)) => {
                self.violated.swap_remove(p);
                if let Some(&moved) = self.violated.get(p) {
                    self.position[moved] = Some(p);
                }
                self.position[c] = None;
            }
            _ => {}
        }
    }
}
