//! 大近傍探索(`cp.lns`)のテスト。集合被覆で、最適を示すまでのノード数が減ること(効果テスト)と、再出発して
//! 近傍を探すモデルで最適値が変わらないことを確かめる。関連:`src/lns.rs`、`src/search.rs`、`cost_bound.rs`(全列挙)。

use std::collections::BTreeMap;
use std::time::Duration;

use wingopt_ir::{Model, ObjectiveLevel, Status, TermId, VarId, VarKind};
use wingopt_solver_api::{
    NullObserver, ParamRegistry, ParamValue, SolveOptions, SolveOutcome, SolverFactory, StopToken,
};
use wingopt_solver_cp::CpFactory;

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
}

/// 要素 `elements` 個を、集合 `sets` 個(各集合は要素を確率 `1 / density` で含む)で被覆する。費用は 1〜20。
fn set_cover(elements: usize, sets: usize, density: u64, seed: u64) -> Model {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let x: Vec<VarId> = (0..sets)
        .map(|_| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap())
        .collect();
    let mut members = vec![Vec::new(); elements];
    for &s in &x {
        for row in &mut members {
            if rng.below(density) == 0 {
                row.push(s);
            }
        }
    }
    for (e, row) in members.iter_mut().enumerate() {
        if row.is_empty() {
            row.push(x[e % sets]);
        }
        let terms: Vec<_> = row.iter().map(|&s| (s, 1.0)).collect();
        m.linear.push(g, terms, 0.0, 1.0, f64::INFINITY).unwrap();
    }
    let cost: Vec<_> = x
        .iter()
        .map(|&s| (s, f64::from(u32::try_from(1 + rng.below(20)).unwrap())))
        .collect();
    m.objective.terms.push("cost", cost, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

fn solve(m: &Model, lns: &str, limit: Duration) -> SolveOutcome {
    let raw: BTreeMap<String, ParamValue> =
        [("cp.lns".to_owned(), ParamValue::Enum(lns.to_owned().into()))]
            .into_iter()
            .collect();
    let params = ParamRegistry::new(CpFactory.params())
        .unwrap()
        .validate(&raw)
        .unwrap();
    let options = SolveOptions {
        params,
        time_limit: Some(limit),
        ..SolveOptions::default()
    };
    CpFactory
        .create(options)
        .unwrap()
        .solve(m, &mut NullObserver, &StopToken::default())
}

#[test]
fn lns_keeps_the_optimum() {
    // 探し尽くす探索(off)の最適値と、近傍を探す探索の最適値が同じ(近傍を探しても、探し尽くす探索は残る)
    for seed in 0..6 {
        let m = set_cover(40, 90, 14, seed);
        let best = |lns: &str| {
            let out = solve(&m, lns, Duration::from_secs(60));
            assert_eq!(out.status, Status::Optimal, "seed {seed} {lns}");
            out.levels[0].value.unwrap()
        };
        let expected = best("off");
        assert_eq!(best("random"), expected, "seed {seed}");
        assert_eq!(best("graph"), expected, "seed {seed}");
    }
}

#[test]
fn lns_shrinks_the_search_on_set_cover() {
    // 60 要素 × 150 集合:最適を示すまでのノードは off 17,145・random 1,772・graph 1,038
    let m = set_cover(60, 150, 20, 0);
    let run = |lns: &str| {
        let out = solve(&m, lns, Duration::from_secs(120));
        assert_eq!(out.status, Status::Optimal, "{lns}");
        (out.levels[0].value.unwrap(), out.stats.nodes.unwrap())
    };
    let off = run("off");
    let random = run("random");
    let graph = run("graph");
    assert_eq!(off.0, random.0);
    assert_eq!(off.0, graph.0);
    assert!(5 * random.1 < off.1, "{off:?} {random:?}");
    assert!(5 * graph.1 < off.1, "{off:?} {graph:?}");
}
