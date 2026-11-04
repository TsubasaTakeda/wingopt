//! スケジューリングの効果テスト:小さなジョブショップ(機械ごとに `no_overlap`、仕事ごとに工程の順序)で、
//! edge finding(`cp.no_overlap = edge_finding`)と順序で分ける探索(`cp.precedence_branching`)が、ベースと同じ最適値を
//! 少ないノードで出す。
//! 関連:`src/prop/edge_finding.rs`、`src/prop/no_overlap.rs`。

use std::collections::BTreeMap;
use std::time::Duration;

use wingopt_ir::{Model, ObjectiveLevel, Status, TermId, VarId, VarKind};
use wingopt_solver_api::{
    NullObserver, ParamRegistry, ParamValue, SolveOptions, SolveOutcome, SolverFactory, StopToken,
};
use wingopt_solver_cp::CpFactory;
use wingopt_verify::{Tolerances, check};

/// 仕事 `jobs` × 機械 `machines` のジョブショップ。工程の機械の順と長さ(1〜`longest`)は `seed` から決める。
/// 目的は全ての終了の最大。
fn job_shop(jobs: usize, machines: usize, longest: u64, seed: u64) -> Model {
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let mut state = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    let mut next = |below: u64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) % below
    };
    // 時刻の上限:全ての作業の時間の和は、最長の時間 × 作業の数を超えない
    let horizon =
        f64::from(u32::try_from(longest * u64::try_from(jobs * machines).unwrap()).unwrap());
    let makespan = m.vars.push(VarKind::Integer, 0.0, horizon).unwrap();
    let mut on_machine = vec![Vec::new(); machines];
    for _ in 0..jobs {
        // 機械の順:0..machines を乱数で並べ替える
        let mut order: Vec<usize> = (0..machines).collect();
        for k in (1..machines).rev() {
            let r = usize::try_from(next(u64::try_from(k + 1).unwrap())).unwrap();
            order.swap(k, r);
        }
        let mut previous: Option<(VarId, f64)> = None;
        for &machine in &order {
            let size = f64::from(u32::try_from(1 + next(longest)).unwrap());
            let start = m.vars.push(VarKind::Integer, 0.0, horizon - size).unwrap();
            on_machine[machine].push(m.intervals.push(start, size, None).unwrap());
            // 前の工程が終わってから始める:s − s_prev ≥ size_prev
            if let Some((prev, prev_size)) = previous {
                m.linear
                    .push(
                        g,
                        [(start, 1.0), (prev, -1.0)],
                        0.0,
                        prev_size,
                        f64::INFINITY,
                    )
                    .unwrap();
            }
            previous = Some((start, size));
        }
        // 最後の工程の終了 ≤ 目的:makespan − s_last ≥ size_last
        let (last, last_size) = previous.unwrap();
        m.linear
            .push(
                g,
                [(makespan, 1.0), (last, -1.0)],
                0.0,
                last_size,
                f64::INFINITY,
            )
            .unwrap();
    }
    for tasks in on_machine {
        m.global.no_overlap.push(g, tasks).unwrap();
    }
    m.objective
        .terms
        .push("makespan", [(makespan, 1.0)], 0.0)
        .unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

fn solve(m: &Model, rule: &str, order: bool) -> SolveOutcome {
    solve_within(m, rule, order, None)
}

fn solve_within(m: &Model, rule: &str, order: bool, limit: Option<Duration>) -> SolveOutcome {
    let raw = BTreeMap::from([
        (
            "cp.no_overlap".to_owned(),
            ParamValue::Enum(rule.to_owned().into()),
        ),
        ("cp.restarts".to_owned(), ParamValue::Feature(false)),
        (
            "cp.precedence_branching".to_owned(),
            ParamValue::Feature(order),
        ),
    ]);
    let params = ParamRegistry::new(CpFactory.params())
        .unwrap()
        .validate(&raw)
        .unwrap();
    let options = SolveOptions {
        params,
        time_limit: limit,
        ..SolveOptions::default()
    };
    let mut solver = CpFactory.create(options).unwrap();
    let outcome = solver.solve(m, &mut NullObserver, &StopToken::default());
    let report = check(
        m,
        outcome.solution.as_ref().unwrap(),
        &Tolerances::default(),
    )
    .unwrap();
    assert!(report.is_feasible(), "{rule}: {:?}", report.violations);
    outcome
}

#[test]
fn edge_finding_proves_the_same_makespan_with_fewer_nodes() {
    let (mut pairwise, mut edge) = (0, 0);
    for seed in 0..3 {
        let m = job_shop(4, 4, 9, seed);
        let a = solve(&m, "pairwise", false);
        let b = solve(&m, "edge_finding", false);
        assert_eq!(a.status, Status::Optimal, "seed {seed}");
        assert_eq!(b.status, Status::Optimal, "seed {seed}");
        assert_eq!(a.levels[0].value, b.levels[0].value, "seed {seed}");
        pairwise += a.stats.nodes.unwrap();
        edge += b.stats.nodes.unwrap();
    }
    assert!(
        edge < pairwise,
        "edge finding: {edge}, pairwise: {pairwise}"
    );
}

#[test]
fn precedence_branching_proves_the_same_makespan_with_fewer_nodes() {
    // 8×8(作業の時間 1〜99):区間の組の順序で分けると、開始時刻の値で分けるより少ないノードで同じ最適値を示す。
    // 6×6 以下では順序の変数の分だけノードが増えることがある(scheduling.md の表)
    let m = job_shop(8, 8, 99, 0);
    let by_order = solve_within(&m, "edge_finding", true, Some(Duration::from_secs(60)));
    let by_time = solve_within(&m, "edge_finding", false, Some(Duration::from_secs(60)));
    assert_eq!(by_order.status, Status::Optimal);
    assert_eq!(by_time.status, Status::Optimal);
    assert_eq!(by_order.levels[0].value, by_time.levels[0].value);
    let (order, time) = (by_order.stats.nodes.unwrap(), by_time.stats.nodes.unwrap());
    assert!(order < time, "order: {order}, time: {time}");
}
