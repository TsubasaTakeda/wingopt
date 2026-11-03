//! 局所探索エンジンのテスト:クイーン(目的なし)・重み付きの割当・1 機械のスケジューリングで実行可能な解を見つけ、
//! 検証器で違反が無いことを確かめる。あわせて、同じ種なら同じ結果・反復回数の上限・Capability・パラメータの効果
//! (重みを増やすと実行可能な解までの反復が減る)を確かめる。関連:`src/search.rs`。

use std::collections::BTreeMap;

use wingopt_ir::{
    EventKind, Model, ObjectiveLevel, Sense, Status, TermId, Termination, VarId, VarKind,
};
use wingopt_solver_api::{
    NullObserver, ParamRegistry, ParamValue, RecordingObserver, SolveOptions, SolveOutcome,
    SolverFactory, StopToken,
};
use wingopt_solver_ls::LsFactory;
use wingopt_verify::{Tolerances, check};

fn options(params: &[(&str, ParamValue)], seed: u64) -> SolveOptions {
    let raw: BTreeMap<String, ParamValue> = params
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect();
    let params = ParamRegistry::new(LsFactory.params())
        .unwrap()
        .validate(&raw)
        .unwrap();
    SolveOptions {
        params,
        seed,
        ..SolveOptions::default()
    }
}

fn solve(model: &Model, params: &[(&str, ParamValue)], seed: u64) -> (SolveOutcome, Vec<u64>) {
    let mut solver = LsFactory.create(options(params, seed)).unwrap();
    assert!(solver.capabilities().check(model).is_ok());
    let mut observer = RecordingObserver::default();
    let outcome = solver.solve(model, &mut observer, &StopToken::default());
    if let Some(solution) = &outcome.solution {
        let report = check(model, solution, &Tolerances::default()).unwrap();
        assert!(report.is_feasible(), "{:?}", report.violations);
    }
    // 暫定解が見つかった反復
    let found = observer
        .events
        .iter()
        .filter(|e| matches!(e.kind, EventKind::Incumbent { .. }))
        .map(|e| e.work)
        .collect();
    (outcome, found)
}

/// n クイーン:`q_i ∈ {0..n−1}`、`q_i`・`q_i + i`・`q_i − i` がそれぞれ全て異なる(補助変数を線形の等式で定める)。
fn queens(n: u32) -> Model {
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let top = f64::from(n - 1);
    let q: Vec<VarId> = (0..n)
        .map(|_| m.vars.push(VarKind::Integer, 0.0, top).unwrap())
        .collect();
    m.global.all_different.push(g, q.iter().copied()).unwrap();
    for sign in [1.0, -1.0] {
        let diag: Vec<VarId> = (0..n)
            .map(|_| m.vars.push(VarKind::Integer, -top, 2.0 * top).unwrap())
            .collect();
        for ((&qi, &di), i) in q.iter().zip(&diag).zip(0..) {
            let shift = sign * f64::from(i);
            m.linear
                .push(g, [(di, 1.0), (qi, -1.0)], 0.0, shift, shift)
                .unwrap();
        }
        m.global.all_different.push(g, diag).unwrap();
    }
    m
}

#[test]
fn queens_are_found_without_an_objective() {
    let (outcome, _) = solve(&queens(8), &[], 0);
    assert_eq!(outcome.status, Status::Optimal);
    assert_eq!(outcome.termination, Termination::Completed);
}

#[test]
fn weighted_assignment_reaches_a_good_feasible_solution() {
    // x_i ∈ {0..5} が全て異なり、Σ w_i x_i を最小化。最適は重みの大きい順に 0, 1, …(= 35)
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let x: Vec<VarId> = (0..6)
        .map(|_| m.vars.push(VarKind::Integer, 0.0, 5.0).unwrap())
        .collect();
    m.global.all_different.push(g, x.iter().copied()).unwrap();
    let terms: Vec<(VarId, f64)> = x.iter().zip(1..).map(|(&v, w)| (v, f64::from(w))).collect();
    m.objective.terms.push("obj", terms, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m.objective.sense = Sense::Minimize;
    let (outcome, found) = solve(&m, &[("ls.iterations", ParamValue::Int(20_000))], 0);
    assert_eq!(outcome.status, Status::Feasible);
    assert_eq!(outcome.termination, Termination::IterationLimit);
    assert_eq!(outcome.levels[0].value, Some(35.0));
    assert!(found.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn single_machine_schedule_is_feasible() {
    // 長さ 3, 2, 4, 1 の仕事を [0, 10) の中で重ねずに置く(合計 10 なので隙間は無い)
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let mut tasks = Vec::new();
    for size in [3.0, 2.0, 4.0, 1.0] {
        let s = m.vars.push(VarKind::Integer, 0.0, 10.0 - size).unwrap();
        tasks.push(m.intervals.push(s, size, None).unwrap());
    }
    m.global.no_overlap.push(g, tasks).unwrap();
    let (outcome, _) = solve(&m, &[], 3);
    assert_eq!(outcome.status, Status::Optimal);
}

#[test]
fn same_seed_gives_the_same_search_and_limits_are_respected() {
    let m = queens(10);
    let (a, _) = solve(&m, &[], 7);
    let (b, _) = solve(&m, &[], 7);
    assert_eq!(a.solution, b.solution);
    assert_eq!(a.stats.work, b.stats.work);

    let few = [("ls.iterations", ParamValue::Int(3))];
    let (outcome, _) = solve(&m, &few, 7);
    assert_eq!(outcome.termination, Termination::IterationLimit);
    assert_eq!(outcome.status, Status::NotFound);
    assert_eq!(outcome.stats.work, 3);
}

#[test]
fn weighting_reaches_feasibility_in_fewer_iterations() {
    // 重みを増やさない(乱数の手だけ)と、局所最小から抜けるのに時間がかかる
    let m = queens(12);
    let total = |weighting: bool| -> u64 {
        (0..5)
            .map(|seed| {
                let params = [("ls.weighting", ParamValue::Feature(weighting))];
                let (outcome, _) = solve(&m, &params, seed);
                outcome.stats.work
            })
            .sum()
    };
    let (on, off) = (total(true), total(false));
    assert!(on < off, "weighting on: {on}, off: {off}");
}

#[test]
fn continuous_variables_are_rejected_and_parameters_are_declared() {
    let mut m = Model::default();
    m.vars.push(VarKind::Continuous, 0.0, 1.0).unwrap();
    let solver = LsFactory.create(SolveOptions::default()).unwrap();
    assert!(solver.capabilities().check(&m).is_err());
    let ids: Vec<&str> = LsFactory.params().iter().map(|p| p.id).collect();
    assert_eq!(ids, ["ls.iterations", "ls.weighting"]);
    assert_eq!(LsFactory.id(), "wingopt.ls");
    let stop = StopToken::default();
    stop.stop();
    let mut solver = LsFactory.create(SolveOptions::default()).unwrap();
    let outcome = solver.solve(&queens(4), &mut NullObserver, &stop);
    assert_eq!(outcome.termination, Termination::Interrupted);
}

#[test]
fn every_constraint_kind_is_satisfied_by_the_returned_solution() {
    // 版 3 の全ての種類を混ぜたモデル。返した解は検証器で違反が無い(solve の中で確かめる)
    use wingopt_ir::Literal;
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let int = |m: &mut Model, hi: f64| m.vars.push(VarKind::Integer, 0.0, hi).unwrap();
    let x: Vec<VarId> = (0..4).map(|_| int(&mut m, 5.0)).collect();
    let flags: Vec<VarId> = (0..2)
        .map(|_| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap())
        .collect();
    let picked = int(&mut m, 5.0);
    m.global.all_different.push(g, x.iter().copied()).unwrap();
    m.global
        .element
        .push(g, x[0], [x[1], x[2], x[3]], picked)
        .unwrap();
    m.global
        .table
        .push(g, [x[1], x[2]], [[1.0, 4.0], [3.0, 0.0], [5.0, 2.0]])
        .unwrap();
    let literals = [Literal::positive(flags[0]), Literal::positive(flags[1])];
    m.global.clause.push(g, literals).unwrap();
    m.global
        .indicator
        .push(
            g,
            Literal::positive(flags[0]),
            [(x[3], 1.0)],
            0.0,
            4.0,
            f64::INFINITY,
        )
        .unwrap();
    let starts: Vec<VarId> = (0..3).map(|_| int(&mut m, 8.0)).collect();
    let presence = Some(Literal::negative(flags[1]));
    let tasks: Vec<_> = starts
        .iter()
        .zip([3.0, 2.0, 2.0])
        .enumerate()
        .map(|(k, (&s, size))| {
            let p = if k == 2 { presence } else { None };
            m.intervals.push(s, size, p).unwrap()
        })
        .collect();
    m.global
        .no_overlap
        .push(g, tasks[..2].iter().copied())
        .unwrap();
    let demands = tasks.iter().map(|&k| (k, 1.0));
    m.global.cumulative.push(g, demands, 1.0).unwrap();
    for seed in 0..5 {
        let (outcome, _) = solve(&m, &[], seed);
        assert_eq!(outcome.status, Status::Optimal, "seed {seed}");
    }
}

#[test]
fn constant_objective_stops_at_its_lower_bound() {
    // 費用が全て 0 の目的は、最初の解で下界(0)に達するので、反復の上限を待たずに最適で終える
    let mut m = queens(8);
    m.objective.terms.push("obj", [], 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    let (outcome, _) = solve(&m, &[], 0);
    assert_eq!(outcome.status, Status::Optimal);
    assert_eq!(outcome.termination, Termination::Completed);
    assert!(outcome.stats.work < 100_000);
    assert_eq!(outcome.levels[0].bound, Some(0.0));
}

#[test]
fn costs_looked_up_from_tables_reach_feasible_placements() {
    // 費用付きの 6 クイーン:行 i の費用 c_i は table [q_i, c_i](モデラーが定数の配列の element から作る形)。
    // c_i は q_i から表引きで決まるので、q_i を動かしても table は崩れない
    let n = 6;
    let mut m = queens(n);
    let g = m.groups.push("cost").unwrap();
    let mut terms = Vec::new();
    for i in 0..n {
        let cost = m.vars.push(VarKind::Integer, 0.0, 9.0).unwrap();
        let row = VarId(i);
        let tuples: Vec<[f64; 2]> = (0..n)
            .map(|j| [f64::from(j), f64::from((i * 7 + j * 3) % 10)])
            .collect();
        m.global.table.push(g, [row, cost], tuples).unwrap();
        terms.push((cost, 1.0));
    }
    m.objective.terms.push("cost", terms, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    for weighting in [true, false] {
        for seed in 0..4 {
            let params = [
                ("ls.weighting", ParamValue::Feature(weighting)),
                ("ls.iterations", ParamValue::Int(5_000)),
            ];
            let (outcome, _) = solve(&m, &params, seed);
            assert_eq!(outcome.status, Status::Feasible, "{weighting} {seed}");
        }
    }
}
