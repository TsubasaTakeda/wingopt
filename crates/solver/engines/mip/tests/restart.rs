//! 締め直して解き直す再出発(`mip.restart`)の効果テスト:選言型のジョブショップで、再出発しても最適値が変わらず、
//! 大きな M が締まって探索が小さくなることを確かめる(係数の締めの式は `src/restart.rs` の単体テスト)。
//! 関連:`src/restart.rs`、`time_indexed.rs`(同じ作りの効果テスト)。

use std::collections::BTreeMap;

use wingopt_ir::{Model, ObjectiveLevel, Status, TermId, VarId, VarKind};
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

    /// [0, n) の整数。
    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(n).unwrap()).unwrap()
    }
}

/// 仕事 `jobs` 個・機械 `machines` 台(処理時間 1〜9、機械を回る順は無作為)の選言型のジョブショップ。`s` は工程の
/// 開始時刻、機械ごとの工程の組 (a, b) に「a が先なら 1」の 0-1 変数 y を置き、
/// `s_a − s_b + M y ≤ M − p_a`・`s_b − s_a − M y ≤ −p_b`(M は処理時間の合計)。目的はメイクスパンの最小化。
fn job_shop(jobs: usize, machines: usize, seed: u64) -> Model {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    // 工程 (仕事, 機械, 処理時間)
    let mut ops: Vec<Vec<(usize, f64)>> = Vec::new();
    for _ in 0..jobs {
        let mut order: Vec<usize> = (0..machines).collect();
        for i in (1..machines).rev() {
            order.swap(i, rng.below(i + 1));
        }
        ops.push(
            order
                .into_iter()
                .map(|k| (k, f64::from(u8::try_from(1 + rng.below(9)).unwrap())))
                .collect(),
        );
    }
    let big: f64 = ops.iter().flatten().map(|&(_, p)| p).sum();
    let start: Vec<Vec<VarId>> = ops
        .iter()
        .map(|job| {
            job.iter()
                .map(|_| m.vars.push(VarKind::Integer, 0.0, big).unwrap())
                .collect()
        })
        .collect();
    let makespan = m.vars.push(VarKind::Integer, 0.0, big).unwrap();
    for (j, job) in ops.iter().enumerate() {
        for k in 1..job.len() {
            let row = vec![(start[j][k], 1.0), (start[j][k - 1], -1.0)];
            m.linear
                .push(g, row, 0.0, job[k - 1].1, f64::INFINITY)
                .unwrap();
        }
        let last = job.len() - 1;
        let row = vec![(makespan, 1.0), (start[j][last], -1.0)];
        m.linear
            .push(g, row, 0.0, job[last].1, f64::INFINITY)
            .unwrap();
    }
    let start = &start;
    let on_machine = |k: usize| -> Vec<(VarId, f64)> {
        let mut here = Vec::new();
        for (j, job) in ops.iter().enumerate() {
            for (o, &(machine, p)) in job.iter().enumerate() {
                if machine == k {
                    here.push((start[j][o], p));
                }
            }
        }
        here
    };
    for k in 0..machines {
        let here = on_machine(k);
        for (i, &(a, pa)) in here.iter().enumerate() {
            for &(b, pb) in &here[i + 1..] {
                let y = m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap();
                let first = vec![(a, 1.0), (b, -1.0), (y, big)];
                m.linear
                    .push(g, first, 0.0, f64::NEG_INFINITY, big - pa)
                    .unwrap();
                let second = vec![(b, 1.0), (a, -1.0), (y, -big)];
                m.linear
                    .push(g, second, 0.0, f64::NEG_INFINITY, -pb)
                    .unwrap();
            }
        }
    }
    m.objective
        .terms
        .push("makespan", vec![(makespan, 1.0)], 0.0)
        .unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

/// `mip.restart` を `restart` にして解き、(最適値, ノード数) を返す。
fn solve(m: &Model, restart: bool) -> (f64, u64) {
    // 信頼度分枝は強い分枝の手間で信頼できる回数を変えるので、再出発だけを比べるために擬似費用で分ける
    let raw: BTreeMap<String, ParamValue> = [
        ("mip.restart".to_owned(), ParamValue::Feature(restart)),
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
    assert_eq!(out.status, Status::Optimal, "restart = {restart}");
    (out.levels[0].value.unwrap(), out.stats.nodes.unwrap())
}

#[test]
fn restarts_keep_the_optimum_and_shrink_job_shop_searches() {
    let (mut with, mut without) = (0, 0);
    // 小さな問題では木を捨てる分だけ増えることもある(6 問中 2 問)ので、合計で比べる
    for seed in 0..6 {
        let m = job_shop(6, 5, seed);
        let (value_on, nodes_on) = solve(&m, true);
        let (value_off, nodes_off) = solve(&m, false);
        assert_eq!(value_on, value_off, "seed {seed}");
        with += nodes_on;
        without += nodes_off;
    }
    assert!(with < without, "{with} {without}");
}
