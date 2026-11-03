//! 局所探索([`search`]):違反している制約を 1 つ選び、その変数を動かす手(値を 1 つ変える・2 つの値を入れ替える)の
//! うち `F(x) = Σ w_c v_c(x)` が最も減るものを打つ。実行可能な解が見つかるたびに目的の行を締めて探し続ける。
//!
//! 局所最小では、`ls.weighting` なら違反している制約の重みを増やし(breakout)、そうでなければ乱数の手を打つ。
//! 関連:`state.rs`(値と違反量)、`violation.rs`、`compile.rs`、`solver.rs`。

use std::time::Instant;

use wingopt_ir::Termination;
use wingopt_solver_api::StopToken;

use crate::compile::Problem;
use crate::params::LsConfig;
use crate::rng::Rng;
use crate::state::{Change, State};
use crate::tolerance::{
    FULL_SCAN_WIDTH, RANDOM_CANDIDATES, STOP_CHECK_INTERVAL, STUCK_LIMIT, SWAP_PAIRS,
};
use crate::violation::Constraint;

/// 探索の終わり方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    /// 目的の無いモデルで実行可能な解が見つかった。
    Completed,
    /// 反復回数・時間制限・停止の合図で止まった。
    Stopped(Termination),
}

/// 暫定解(変数の値と、最小化の向きの目的値)。
pub(crate) struct Incumbent {
    pub(crate) values: Vec<i64>,
    pub(crate) value: f64,
}

/// 探索の結果。
pub(crate) struct Search {
    pub(crate) end: End,
    pub(crate) incumbent: Option<Incumbent>,
    pub(crate) iterations: u64,
}

/// 1 手(変数と値の組の列)と、その変化。
struct Move {
    changes: Vec<(usize, i64)>,
    change: Change,
}

/// `problem` を局所探索する。暫定解が見つかるたびに `on_incumbent(暫定解, 反復回数)` を呼ぶ。
pub(crate) fn search(
    problem: Problem,
    config: LsConfig,
    seed: u64,
    stop: &StopToken,
    deadline: Option<Instant>,
    mut on_incumbent: impl FnMut(&Incumbent, u64),
) -> Search {
    let Problem {
        bounds,
        mut constraints,
        defined,
        objective,
    } = problem;
    // 目的の行(上限は暫定解が見つかるまで +∞)を最後の制約として足す
    let objective_row = objective.as_ref().map(|o| {
        constraints.push(Constraint::Linear {
            terms: o.terms.clone(),
            lower: f64::NEG_INFINITY,
            upper: f64::INFINITY,
        });
        constraints.len() - 1
    });
    let mut s = State::new(bounds, constraints, defined);
    let mut rng = Rng::new(seed);
    let mut incumbent = None;
    let mut it = 0;
    // 手を打たずに重みだけ増やした局所最小が続いた回数
    let mut stuck = 0;
    let end = loop {
        if it % STOP_CHECK_INTERVAL == 0 {
            if stop.is_stopped() {
                break End::Stopped(Termination::Interrupted);
            }
            if deadline.is_some_and(|t| Instant::now() >= t) {
                break End::Stopped(Termination::TimeLimit);
            }
        }
        if it >= config.iterations {
            break End::Stopped(Termination::IterationLimit);
        }
        it += 1;
        if s.violated.is_empty() {
            let found = Incumbent {
                values: s.x.clone(),
                value: objective.as_ref().map_or(0.0, |o| o.value(&s.x)),
            };
            on_incumbent(&found, it);
            // 目的の下界に達していれば、それより良い解は無いので最適として終える
            let limit = objective
                .as_ref()
                .filter(|o| !o.cannot_improve(found.value))
                .map(|o| o.improving_limit(found.value));
            incumbent = Some(found);
            match (objective_row, limit) {
                // 新しい目標では違反の形が変わるので、前の目標で学んだ重みを捨てる
                (Some(row), Some(limit)) => {
                    s.weight.fill(1.0);
                    s.tighten(row, limit);
                }
                _ => break End::Completed,
            }
            continue;
        }
        let c = s.violated[rng.below(s.violated.len())];
        let vars = s.movable(&s.constraints[c].vars());
        if vars.is_empty() {
            // 動かせる変数が無い制約は重みだけ増やす(満たせない)
            s.weight[c] += 1.0;
            continue;
        }
        match best_move(&mut s, &vars, it, &mut rng) {
            Some(m) if m.change.weighted < 0.0 => {
                stuck = 0;
                s.apply(&m.changes, it);
            }
            best if config.weighting => {
                // 局所最小:違反している制約の重みを増やし、横ばいの手(重み付きの和が増えない)なら打つ。
                // 違反している制約が全てなら重みの比は変わらず同じ点に留まるので、留まりが続いたら
                // タブーでない最良の手を、悪くなっても打つ
                for k in 0..s.violated.len() {
                    let v = s.violated[k];
                    s.weight[v] += 1.0;
                }
                stuck += 1;
                if let Some(m) = best.filter(|m| m.change.weighted <= 0.0 || stuck > STUCK_LIMIT) {
                    stuck = 0;
                    s.apply(&m.changes, it);
                }
            }
            _ => {
                let v = vars[rng.below(vars.len())];
                let (lo, hi) = s.bounds[v];
                let value = rng.between(lo, hi);
                s.apply(&[(v, value)], it);
            }
        }
    };
    Search {
        end,
        incumbent,
        iterations: it,
    }
}

/// 変数 `vars` を動かす手のうち、重み付きの和が最も減るもの(タブーの手は、違反量の和の最小を更新するときだけ)。
fn best_move(s: &mut State, vars: &[usize], it: u64, rng: &mut Rng) -> Option<Move> {
    let mut best: Option<Move> = None;
    let mut consider = |s: &mut State, changes: Vec<(usize, i64)>, tabu: bool| {
        let change = s.evaluate(&changes);
        if tabu && !s.aspires(change) {
            return;
        }
        if best
            .as_ref()
            .is_none_or(|b| change.weighted < b.change.weighted)
        {
            best = Some(Move { changes, change });
        }
    };
    for &v in vars {
        let (lo, hi) = s.bounds[v];
        let tabu = s.is_tabu(v, it);
        for value in candidates(s.x[v], lo, hi, rng) {
            if value != s.x[v] {
                consider(s, vec![(v, value)], tabu);
            }
        }
    }
    // 2 つの変数の値の入れ替え(all_different などで、値を 1 つ変える手だけでは改善できないとき)
    for _ in 0..SWAP_PAIRS.min(vars.len() * vars.len().saturating_sub(1) / 2) {
        let (a, b) = (vars[rng.below(vars.len())], vars[rng.below(vars.len())]);
        let (xa, xb) = (s.x[a], s.x[b]);
        if a == b || xa == xb || !in_bounds(s, a, xb) || !in_bounds(s, b, xa) {
            continue;
        }
        let tabu = s.is_tabu(a, it) || s.is_tabu(b, it);
        consider(s, vec![(a, xb), (b, xa)], tabu);
    }
    best
}

fn in_bounds(s: &State, v: usize, value: i64) -> bool {
    let (lo, hi) = s.bounds[v];
    (lo..=hi).contains(&value)
}

/// 変数の候補の値:幅が `FULL_SCAN_WIDTH` 以下なら全て、広ければ端・±1・±歩幅・乱数の値。
fn candidates(x: i64, lo: i64, hi: i64, rng: &mut Rng) -> Vec<i64> {
    if hi - lo < FULL_SCAN_WIDTH {
        return (lo..=hi).collect();
    }
    let step = ((hi - lo) / 8).max(2);
    let mut values = vec![lo, hi, x - 1, x + 1, x - step, x + step];
    values.extend((0..RANDOM_CANDIDATES).map(|_| rng.between(lo, hi)));
    values.retain(|&v| (lo..=hi).contains(&v));
    values.sort_unstable();
    values.dedup();
    values
}
