//! 全列挙との突き合わせ:シード付きで生成した小さな CP のモデル(整数変数 0〜3 と 0-1 変数、版 3 の全ての制約を混ぜる)を
//! 解き、すべての点を検証器で調べた最適値と一致することを確かめる(全てのパラメータの組で)。正解を手で持てない問題で、
//! 伝播子が解を誤って捨てていないかを見つけるためのテスト。あわせて、パラメータごとの効果テスト(探索のノード数が変わる)を置く。
//!
//! 乱数生成器は依存を増やさないよう xorshift を自作する。関連:`conformance.rs`(手計算の問題集)。

use std::collections::BTreeMap;

use wingopt_ir::{Literal, Model, ObjectiveLevel, Sense, Solution, Status, TermId, VarId, VarKind};
use wingopt_solver_api::{
    NullObserver, ParamRegistry, ParamValue, SolveOptions, SolveOutcome, SolverFactory, StopToken,
};
use wingopt_solver_cp::CpFactory;
use wingopt_verify::{Tolerances, check};

/// 整数変数の数と上限、0-1 変数の数。
const INTS: usize = 5;
const UPPER: u32 = 3;
const BINS: usize = 2;

/// xorshift64(再現できる擬似乱数)。
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// [0, n) の整数。
    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(n).unwrap()).unwrap()
    }

    fn small(&mut self, lo: i32, hi: i32) -> f64 {
        let span = usize::try_from(hi - lo + 1).unwrap();
        f64::from(lo + i32::try_from(self.below(span)).unwrap())
    }

    /// 重ならない `k` 個の整数変数。
    fn distinct(&mut self, ints: &[VarId], k: usize) -> Vec<VarId> {
        let mut pool = ints.to_vec();
        (0..k)
            .map(|_| pool.remove(self.below(pool.len())))
            .collect()
    }
}

/// 版 3 の全ての種類の制約を 1 本ずつ混ぜた、小さなモデル。
fn random_model(seed: u64) -> Model {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let ints: Vec<VarId> = (0..INTS)
        .map(|_| {
            m.vars
                .push(VarKind::Integer, 0.0, f64::from(UPPER))
                .unwrap()
        })
        .collect();
    let bins: Vec<VarId> = (0..BINS)
        .map(|_| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap())
        .collect();
    let lit = |rng: &mut Rng, v: VarId| Literal {
        var: v,
        negated: rng.below(2) == 1,
    };
    m.global
        .all_different
        .push(g, rng.distinct(&ints, 3))
        .unwrap();
    let pair = rng.distinct(&ints, 2);
    let tuples: Vec<[f64; 2]> = (0..6).map(|_| [rng.small(0, 3), rng.small(0, 3)]).collect();
    m.global.table.push(g, pair, tuples).unwrap();
    let el = rng.distinct(&ints, 4);
    m.global
        .element
        .push(g, el[0], [el[1], el[2], el[3]], el[1])
        .unwrap();
    let terms: Vec<(VarId, f64)> = ints.iter().map(|&v| (v, rng.small(-2, 3))).collect();
    m.linear
        .push(g, terms, 0.0, f64::NEG_INFINITY, rng.small(2, 8))
        .unwrap();
    let clause = [lit(&mut rng, bins[0]), lit(&mut rng, bins[1])];
    m.global.clause.push(g, clause).unwrap();
    let target = ints[rng.below(INTS)];
    let cond = lit(&mut rng, bins[0]);
    m.global
        .indicator
        .push(
            g,
            cond,
            [(target, 1.0)],
            0.0,
            rng.small(1, 3),
            f64::INFINITY,
        )
        .unwrap();
    let starts = rng.distinct(&ints, 3);
    let tasks: Vec<_> = starts
        .iter()
        .enumerate()
        .map(|(k, &s)| {
            let presence = (k == 0).then(|| lit(&mut rng, bins[1]));
            m.intervals.push(s, rng.small(1, 2), presence).unwrap()
        })
        .collect();
    m.global.no_overlap.push(g, tasks.iter().copied()).unwrap();
    let demands: Vec<_> = tasks.iter().map(|&k| (k, rng.small(1, 2))).collect();
    m.global
        .cumulative
        .push(g, demands, rng.small(2, 3))
        .unwrap();
    let cost: Vec<(VarId, f64)> = ints
        .iter()
        .chain(&bins)
        .map(|&v| (v, rng.small(-3, 3)))
        .collect();
    m.objective.terms.push("obj", cost, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m.objective.sense = Sense::Minimize;
    m
}

/// 全ての点を調べた最適値(実行不能なら `None`)。
fn enumerate(m: &Model) -> Option<f64> {
    let n = m.vars.len();
    let (vars, coefs) = m.objective.terms.rows.row(0);
    let mut best: Option<f64> = None;
    let mut values = vec![0.0; n];
    loop {
        let solution = Solution {
            values: values.clone(),
        };
        if check(m, &solution, &Tolerances::default())
            .unwrap()
            .is_feasible()
        {
            let v: f64 = vars
                .iter()
                .zip(coefs)
                .map(|(x, c)| c * values[x.index()])
                .sum();
            best = Some(best.map_or(v, |b: f64| b.min(v)));
        }
        // 次の点(各変数の上限で桁上がり)
        let mut i = 0;
        loop {
            if i == n {
                return best;
            }
            values[i] += 1.0;
            if values[i] <= m.vars.ub[i] {
                break;
            }
            values[i] = 0.0;
            i += 1;
        }
    }
}

fn options(params: &[(&str, &str)]) -> SolveOptions {
    let raw: BTreeMap<String, ParamValue> = params
        .iter()
        .map(|&(k, v)| {
            let value = match v {
                "on" => ParamValue::Feature(true),
                "off" => ParamValue::Feature(false),
                other => ParamValue::Enum(other.to_owned().into()),
            };
            (k.to_owned(), value)
        })
        .collect();
    let params = ParamRegistry::new(CpFactory.params())
        .unwrap()
        .validate(&raw)
        .unwrap();
    SolveOptions {
        params,
        ..SolveOptions::default()
    }
}

fn solve(m: &Model, params: &[(&str, &str)]) -> SolveOutcome {
    let mut solver = CpFactory.create(options(params)).unwrap();
    solver.solve(m, &mut NullObserver, &StopToken::default())
}

const SELECTIONS: [&str; 3] = ["input_order", "first_fail", "dom_wdeg"];

#[test]
fn every_parameter_combination_matches_enumeration() {
    let mut feasible = 0;
    for seed in 0..40 {
        let m = random_model(seed);
        let expected = enumerate(&m);
        feasible += usize::from(expected.is_some());
        for selection in SELECTIONS {
            for (restarts, rule) in [
                ("off", "pairwise"),
                ("on", "pairwise"),
                ("off", "edge_finding"),
                ("on", "edge_finding"),
            ] {
                let interval = if seed % 2 == 0 { "luby" } else { "geometric" };
                let params = [
                    ("cp.variable_selection", selection),
                    ("cp.restarts", restarts),
                    ("cp.restart_interval", interval),
                    ("cp.no_overlap", rule),
                ];
                let outcome = solve(&m, &params);
                let label = format!("seed {seed} {selection} restarts={restarts} {rule}");
                match expected {
                    Some(best) => {
                        assert_eq!(outcome.status, Status::Optimal, "{label}");
                        assert_eq!(outcome.levels[0].value, Some(best), "{label}");
                        let solution = outcome.solution.unwrap();
                        let report = check(&m, &solution, &Tolerances::default()).unwrap();
                        assert!(report.is_feasible(), "{label}: {:?}", report.violations);
                    }
                    None => assert_eq!(outcome.status, Status::Infeasible, "{label}"),
                }
            }
        }
    }
    // 実行可能な問題と実行不能な問題の両方を含む
    assert!(feasible > 5 && feasible < 40, "feasible = {feasible}");
}

/// 重み付きの割当:`x_i ∈ {0..n−1+(3i mod 4)}` が全て異なり、`Σ w_i x_i` を最小化(最適は重みの大きい順に小さい値)。
/// 探索木が大きく、変数の選び方と再出発の違いがノードの数に出る。
fn weighted_permutation(n: u32) -> (Model, f64) {
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    // 上限を変数ごとに変える(取りうる値の数が違い、first_fail が番号の順と違う変数を選ぶ)。0..n−1 はどれも取れる
    let x: Vec<VarId> = (0..n)
        .map(|i| {
            m.vars
                .push(VarKind::Integer, 0.0, f64::from(n - 1 + (i * 3) % 4))
                .unwrap()
        })
        .collect();
    m.global.all_different.push(g, x.iter().copied()).unwrap();
    // 重みは番号と逆の順にばらつかせる(input_order が不利になる)
    let weights: Vec<f64> = (0..n).map(|i| f64::from((i * 7) % n + 1)).collect();
    let terms: Vec<(VarId, f64)> = x.iter().copied().zip(weights.iter().copied()).collect();
    m.objective.terms.push("obj", terms, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    let mut sorted = weights;
    sorted.sort_by(|a, b| b.total_cmp(a));
    let best = sorted.iter().zip(0..).map(|(w, k)| w * f64::from(k)).sum();
    (m, best)
}

fn nodes(outcome: &SolveOutcome) -> u64 {
    outcome.stats.nodes.unwrap()
}

#[test]
fn variable_selection_changes_the_search_and_keeps_the_optimum() {
    let (m, best) = weighted_permutation(7);
    let mut counts = Vec::new();
    for selection in SELECTIONS {
        let outcome = solve(
            &m,
            &[("cp.variable_selection", selection), ("cp.restarts", "off")],
        );
        assert_eq!(outcome.status, Status::Optimal, "{selection}");
        assert_eq!(outcome.levels[0].value, Some(best), "{selection}");
        counts.push(nodes(&outcome));
    }
    // input_order と dom_wdeg は違う順で探す
    assert_ne!(counts[0], counts[2], "{counts:?}");
}

#[test]
fn restarts_change_the_search_and_keep_the_optimum() {
    let (m, best) = weighted_permutation(7);
    let mut counts = Vec::new();
    for restarts in ["off", "on"] {
        let outcome = solve(
            &m,
            &[
                ("cp.variable_selection", "dom_wdeg"),
                ("cp.restarts", restarts),
            ],
        );
        assert_eq!(outcome.status, Status::Optimal, "{restarts}");
        assert_eq!(outcome.levels[0].value, Some(best), "{restarts}");
        counts.push(nodes(&outcome));
    }
    assert_ne!(counts[0], counts[1], "{counts:?}");
}

#[test]
fn stopping_stalled_restarts_shrinks_the_proof() {
    // 暫定解はすぐ見つかり、残りは証明。良くならない再出発をやめると、探索木を捨てなくなりノードが減る
    let (m, best) = weighted_permutation(7);
    let run = |stall: &str| {
        let outcome = solve(&m, &[("cp.restart_stall", stall)]);
        assert_eq!(outcome.status, Status::Optimal, "{stall}");
        assert_eq!(outcome.levels[0].value, Some(best), "{stall}");
        nodes(&outcome)
    };
    let (always, stalled) = (run("off"), run("on"));
    assert!(stalled < always, "{always} {stalled}");
}

#[test]
fn geometric_restart_intervals_shrink_the_proof() {
    // 区間が伸びないと、証明の途中の探索木を捨て続ける(n = 7 で luby 93,423・geometric 22,897 ノード)。区間の効果だけを
    // 比べるため、良くならない再出発をやめる工夫(`cp.restart_stall`)は切る
    let (m, best) = weighted_permutation(7);
    let run = |interval: &str| {
        let outcome = solve(
            &m,
            &[
                ("cp.restart_interval", interval),
                ("cp.restart_stall", "off"),
            ],
        );
        assert_eq!(outcome.status, Status::Optimal, "{interval}");
        assert_eq!(outcome.levels[0].value, Some(best), "{interval}");
        nodes(&outcome)
    };
    let (luby, geometric, hybrid) = (run("luby"), run("geometric"), run("hybrid"));
    assert!(2 * geometric < luby, "{luby} {geometric}");
    // 暫定解はすぐ見つかるので、hybrid も証明では等比の間隔になる
    assert!(2 * hybrid < luby, "{luby} {hybrid}");
}
