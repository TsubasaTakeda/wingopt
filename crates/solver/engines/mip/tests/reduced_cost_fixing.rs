//! 被約費用による固定(`mip.reduced_cost_fixing`)の効果テスト:多次元ナップサックで、固定しても最適値が変わらず、
//! 探索が小さくなることを確かめる(上下限の詰め方の式は `src/reduced_fix.rs` の単体テスト)。
//! 関連:`src/reduced_fix.rs`、`src/node_steps.rs`(`settle`)、`restart.rs`(同じ作りの効果テスト)。

use std::collections::BTreeMap;

use wingopt_ir::{Model, ObjectiveLevel, Sense, Status, TermId, VarId, VarKind};
use wingopt_solver_api::{
    NullObserver, ParamRegistry, ParamValue, SolveOptions, SolverFactory, StopToken,
};
use wingopt_solver_mip::MipFactory;

/// xorshift64(再現できる擬似乱数)。
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// [lo, hi] の整数を f64 で。
    fn between(&mut self, lo: u64, hi: u64) -> f64 {
        let v = lo + self.next() % (hi - lo + 1);
        f64::from(u32::try_from(v).unwrap())
    }
}

/// 品目 `items` 個・容量の行 `dims` 本(重さ 1〜50、容量は重さの合計の半分)の多次元ナップサック。利益は重さの
/// 平均に比例させた値に揺らぎを足す(利益と重さが相関するほど LP 緩和の差が大きく、難しい)。利益の最大化。
fn knapsack(items: usize, dims: usize, seed: u64) -> Model {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let x: Vec<VarId> = (0..items)
        .map(|_| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap())
        .collect();
    let weights: Vec<Vec<f64>> = (0..dims)
        .map(|_| (0..items).map(|_| rng.between(1, 50)).collect())
        .collect();
    for row in &weights {
        let capacity = (row.iter().sum::<f64>() / 2.0).floor();
        let terms: Vec<(VarId, f64)> = x.iter().copied().zip(row.iter().copied()).collect();
        m.linear
            .push(g, terms, 0.0, f64::NEG_INFINITY, capacity)
            .unwrap();
    }
    let dims_f = f64::from(u32::try_from(dims).unwrap());
    let profit: Vec<(VarId, f64)> = (0..items)
        .map(|i| {
            let mean = weights.iter().map(|row| row[i]).sum::<f64>() / dims_f;
            (x[i], mean.round() + rng.between(0, 10))
        })
        .collect();
    m.objective.sense = Sense::Maximize;
    m.objective.terms.push("profit", profit, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

/// `mip.reduced_cost_fixing` を `fixing` にして解き、(最適値, ノード数) を返す。
fn solve(m: &Model, fixing: bool) -> (f64, u64) {
    // 信頼度分枝は強い分枝の手間で信頼できる回数を変えるので、固定だけを比べるために擬似費用で分ける
    let raw: BTreeMap<String, ParamValue> = [
        (
            "mip.reduced_cost_fixing".to_owned(),
            ParamValue::Feature(fixing),
        ),
        (
            "mip.branching".to_owned(),
            ParamValue::Enum("pseudocost".into()),
        ),
    ]
    .into_iter()
    .collect();
    let params = ParamRegistry::new(MipFactory.params())
        .unwrap()
        .validate(&raw)
        .unwrap();
    let options = SolveOptions {
        params,
        ..SolveOptions::default()
    };
    let out =
        MipFactory
            .create(options)
            .unwrap()
            .solve(m, &mut NullObserver, &StopToken::default());
    assert_eq!(out.status, Status::Optimal, "fixing = {fixing}");
    (out.levels[0].value.unwrap(), out.stats.nodes.unwrap())
}

#[test]
fn reduced_cost_fixing_keeps_the_optimum_and_shrinks_knapsack_searches() {
    let (mut with, mut without) = (0, 0);
    for seed in 0..4 {
        let m = knapsack(30, 3, seed);
        let (value_on, nodes_on) = solve(&m, true);
        let (value_off, nodes_off) = solve(&m, false);
        assert_eq!(value_on, value_off, "seed {seed}");
        with += nodes_on;
        without += nodes_off;
    }
    assert!(with < without, "{with} {without}");
}
