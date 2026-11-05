//! 被覆の行を使う費用の上限の伝播(`cp.cost_bound`)と、それに沿う値の選び方(`cp.value_selection = objective`)のテスト。
//! 被覆・詰め込み・費用の上限の行を持つ小さな 0-1 のモデルで全列挙と突き合わせ、シフト計画の形のモデルで探索の
//! ノード数が減ることを確かめる(効果テスト)。関連:`src/prop/budget.rs`、`src/cover.rs`、`random.rs`(同じ作りの全列挙)。

use std::collections::BTreeMap;

use wingopt_ir::{Model, ObjectiveLevel, Solution, Status, TermId, VarId, VarKind};
use wingopt_solver_api::{
    NullObserver, ParamRegistry, ParamValue, SolveOptions, SolveOutcome, SolverFactory, StopToken,
};
use wingopt_solver_cp::CpFactory;
use wingopt_verify::{Tolerances, check};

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
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn small(&mut self, lo: i32, hi: i32) -> f64 {
        let span = u64::try_from(hi - lo + 1).unwrap();
        f64::from(lo + i32::try_from(self.below(span)).unwrap())
    }
}

/// 0-1 変数の数(全列挙は 2^BINS 点)。
const BINS: usize = 10;

/// 被覆の行(k 個以上)・詰め込みの行(高々 1 つ)・割当の等式・係数の違う費用の上限の行と、負の費用を含む目的を持つ
/// 0-1 のモデル。
fn random_model(seed: u64) -> Model {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let x: Vec<VarId> = (0..BINS)
        .map(|_| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap())
        .collect();
    let subset =
        |rng: &mut Rng| -> Vec<VarId> { x.iter().copied().filter(|_| rng.below(3) == 0).collect() };
    for _ in 0..3 {
        let vars = subset(&mut rng);
        if vars.len() >= 2 {
            let k = rng.small(1, 2);
            let row: Vec<_> = vars.iter().map(|&v| (v, 1.0)).collect();
            m.linear.push(g, row, 0.0, k, f64::INFINITY).unwrap();
        }
        let vars = subset(&mut rng);
        if vars.len() >= 2 {
            let row: Vec<_> = vars.iter().map(|&v| (v, 1.0)).collect();
            m.linear.push(g, row, 0.0, f64::NEG_INFINITY, 1.0).unwrap();
        }
    }
    // 割当の等式(ちょうど 1 つが 1。負の費用があれば cp.shift_costs がずらす)
    let vars = subset(&mut rng);
    if vars.len() >= 2 {
        let row: Vec<_> = vars.iter().map(|&v| (v, 1.0)).collect();
        m.linear.push(g, row, 0.0, 1.0, 1.0).unwrap();
    }
    let weights: Vec<_> = x.iter().map(|&v| (v, rng.small(0, 4))).collect();
    let cap = rng.small(4, 10);
    m.linear
        .push(g, weights, 0.0, f64::NEG_INFINITY, cap)
        .unwrap();
    let cost: Vec<_> = x.iter().map(|&v| (v, rng.small(-1, 6))).collect();
    m.objective.terms.push("obj", cost, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

/// 全ての点を調べた最適値(実行不能なら `None`)。
fn enumerate(m: &Model) -> Option<f64> {
    let (vars, coefs) = m.objective.terms.rows.row(0);
    let mut best: Option<f64> = None;
    for bits in 0..1u32 << BINS {
        let values: Vec<f64> = (0..BINS).map(|i| f64::from((bits >> i) & 1)).collect();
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
    }
    best
}

fn solve(m: &Model, params: &[(&str, &str)]) -> SolveOutcome {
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
    let options = SolveOptions {
        params,
        ..SolveOptions::default()
    };
    let mut solver = CpFactory.create(options).unwrap();
    solver.solve(m, &mut NullObserver, &StopToken::default())
}

#[test]
fn cost_bound_matches_enumeration() {
    let mut feasible = 0;
    for seed in 0..60 {
        let m = random_model(seed);
        let expected = enumerate(&m);
        feasible += usize::from(expected.is_some());
        for (bound, shift) in [
            ("linear", "on"),
            ("cardinality", "off"),
            ("cardinality", "on"),
            ("shared", "on"),
        ] {
            for value in ["lower", "objective"] {
                for restarts in ["off", "on"] {
                    let params = [
                        ("cp.cost_bound", bound),
                        ("cp.shift_costs", shift),
                        ("cp.value_selection", value),
                        ("cp.restarts", restarts),
                    ];
                    let outcome = solve(&m, &params);
                    let label =
                        format!("seed {seed} {bound} shift={shift} {value} restarts={restarts}");
                    match expected {
                        Some(best) => {
                            assert_eq!(outcome.status, Status::Optimal, "{label}");
                            assert_eq!(outcome.levels[0].value, Some(best), "{label}");
                        }
                        None => assert_eq!(outcome.status, Status::Infeasible, "{label}"),
                    }
                }
            }
        }
    }
    assert!(feasible > 10 && feasible < 60, "feasible = {feasible}");
}

/// シフト計画の形:人 `people` × 日 `days` × シフト 3 種(0 は休み)の 0-1 の割当。日ごとに `need` 人以上が出勤し、
/// 連続 3 日は出勤できない。人ごとに `min_days` 日以上出勤する(0 なら行を足さない。日ごとの行と変数を共有する)。
/// 目的は時給 × 勤務時間の和。(4 人 × 4 日で、ノードは linear 44.8 万・cardinality 72・objective 50)
fn shifts(people: u32, days: u32, need: f64, min_days: f64) -> Model {
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let x: Vec<Vec<[VarId; 3]>> = (0..people)
        .map(|_| {
            (0..days)
                .map(|_| [(); 3].map(|()| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap()))
                .collect()
        })
        .collect();
    for person in &x {
        for cell in person {
            let row: Vec<_> = cell.iter().map(|&v| (v, 1.0)).collect();
            m.linear.push(g, row, 0.0, 1.0, 1.0).unwrap();
        }
        for window in person.windows(3) {
            let row: Vec<_> = window
                .iter()
                .flat_map(|c| [(c[1], 1.0), (c[2], 1.0)])
                .collect();
            m.linear.push(g, row, 0.0, f64::NEG_INFINITY, 2.0).unwrap();
        }
        if min_days > 0.0 {
            let row: Vec<_> = person
                .iter()
                .flat_map(|c| [(c[1], 1.0), (c[2], 1.0)])
                .collect();
            m.linear.push(g, row, 0.0, min_days, f64::INFINITY).unwrap();
        }
    }
    for d in 0..days as usize {
        let row: Vec<_> = x
            .iter()
            .flat_map(|p| [(p[d][1], 1.0), (p[d][2], 1.0)])
            .collect();
        m.linear.push(g, row, 0.0, need, f64::INFINITY).unwrap();
    }
    let cost: Vec<_> = x
        .iter()
        .zip(0..)
        .flat_map(|(p, i)| {
            let wage = f64::from(10 + (i * 7) % 6);
            p.iter()
                .flat_map(move |c| [(c[1], wage * 6.0), (c[2], wage * 8.0)])
        })
        .collect();
    m.objective.terms.push("labor", cost, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

#[test]
fn cost_bound_shrinks_the_search_on_shift_scheduling() {
    let m = shifts(4, 4, 2.0, 0.0);
    let run = |params: &[(&str, &str)]| {
        let out = solve(&m, params);
        assert_eq!(out.status, Status::Optimal, "{params:?}");
        (out.levels[0].value.unwrap(), out.stats.nodes.unwrap())
    };
    let linear = run(&[("cp.cost_bound", "linear"), ("cp.value_selection", "lower")]);
    let cardinality = run(&[
        ("cp.cost_bound", "cardinality"),
        ("cp.value_selection", "lower"),
    ]);
    let guided = run(&[
        ("cp.cost_bound", "cardinality"),
        ("cp.value_selection", "objective"),
    ]);
    assert_eq!(linear.0, cardinality.0);
    assert_eq!(linear.0, guided.0);
    // 下限が強いほど早く刈れ、下限が選ぶ変数から試すと最初の解が良い
    assert!(10 * cardinality.1 < linear.1, "{linear:?} {cardinality:?}");
    assert!(guided.1 < cardinality.1, "{cardinality:?} {guided:?}");
}

#[test]
fn shared_costs_use_overlapping_cover_rows() {
    // 人ごとの最少勤務日数の行は日ごとの必要人数の行と変数を共有するので、cardinality は片方の行しか使えない
    // (ノードは cardinality 8.9 万・shared 48)
    let m = shifts(2, 8, 1.0, 2.0);
    let run = |bound: &str| {
        let out = solve(&m, &[("cp.cost_bound", bound)]);
        assert_eq!(out.status, Status::Optimal, "{bound}");
        (out.levels[0].value.unwrap(), out.stats.nodes.unwrap())
    };
    let cardinality = run("cardinality");
    let shared = run("shared");
    assert_eq!(cardinality.0, shared.0);
    assert!(100 * shared.1 < cardinality.1, "{cardinality:?} {shared:?}");
}

/// `shifts` の目的に、休みの変数ごとに費用 −`bonus` を足す(確定済みの休みとの違い `bonus` × (1 − x) の形)。
fn with_rest_bonus(mut m: Model, bonus: f64) -> Model {
    let n = m.vars.kind.len();
    // shifts の変数は 1 マスごとに (休み, シフト 1, シフト 2) の順
    let rest: Vec<_> = (0..n)
        .step_by(3)
        .map(|v| (VarId::from_index(v).unwrap(), -bonus))
        .collect();
    m.objective.terms.push("rest", rest, 0.0).unwrap();
    m.objective.levels[0].weights.push((TermId(1), 1.0));
    m
}

#[test]
fn shifted_costs_count_negative_rest_costs() {
    // 休みの費用が負だと必要人数の行が使えない。割当の等式で費用をずらすと使える(ノードは off 3.8 万・on 50)
    let m = with_rest_bonus(shifts(4, 4, 2.0, 0.0), 20.0);
    let run = |shift: &str| {
        let out = solve(&m, &[("cp.shift_costs", shift)]);
        assert_eq!(out.status, Status::Optimal, "{shift}");
        (out.levels[0].value.unwrap(), out.stats.nodes.unwrap())
    };
    let off = run("off");
    let on = run("on");
    assert_eq!(off.0, on.0);
    assert!(100 * on.1 < off.1, "{off:?} {on:?}");
}
