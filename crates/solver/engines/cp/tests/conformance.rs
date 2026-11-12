//! 手計算できる CP の問題集:8 クイーン・割当(table)・1 機械のスケジューリング・cumulative・任意の区間・指示制約・
//! element・実行不能を解いて確かめる。どの解も検証器で違反が無いことを確かめる。
//!
//! あわせて、暫定解のイベント・中断・Capability・パラメータの一覧を確かめる。関連:`random.rs`(全列挙との突き合わせ)。

use wingopt_ir::{
    EventKind, GroupId, Literal, Model, ObjectiveLevel, Sense, Status, TermId, Termination, VarId,
    VarKind,
};
use wingopt_solver_api::{
    NullObserver, RecordingObserver, SolveOptions, SolveOutcome, SolverFactory, StopToken,
};
use wingopt_solver_cp::CpFactory;
use wingopt_verify::{Tolerances, check};

fn solve(model: &Model) -> SolveOutcome {
    let mut solver = CpFactory.create(SolveOptions::default()).unwrap();
    assert!(solver.capabilities().check(model).is_ok());
    let outcome = solver.solve(model, &mut NullObserver, &StopToken::default());
    if let Some(solution) = &outcome.solution {
        let report = check(model, solution, &Tolerances::default()).unwrap();
        assert!(report.is_feasible(), "{:?}", report.violations);
    }
    outcome
}

fn int(m: &mut Model, lo: f64, hi: f64) -> VarId {
    m.vars.push(VarKind::Integer, lo, hi).unwrap()
}

fn minimize(m: &mut Model, terms: &[(VarId, f64)]) {
    m.objective
        .terms
        .push("obj", terms.iter().copied(), 0.0)
        .unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m.objective.sense = Sense::Minimize;
}

fn value(outcome: &SolveOutcome) -> f64 {
    outcome.levels[0].value.unwrap()
}

/// 1 つのグループ "g" を持つモデル。
fn model() -> (Model, GroupId) {
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    (m, g)
}

#[test]
fn eight_queens_has_a_solution() {
    // q_i ∈ {0..7}、q_i・q_i + i・q_i − i がそれぞれ全て異なる(補助変数を線形の等式で定める)
    let (mut m, g) = model();
    let q: Vec<VarId> = (0..8).map(|_| int(&mut m, 0.0, 7.0)).collect();
    m.global.all_different.push(g, q.iter().copied()).unwrap();
    for sign in [1.0, -1.0] {
        let diag: Vec<VarId> = (0..8).map(|_| int(&mut m, -7.0, 14.0)).collect();
        for (i, (&qi, &di)) in q.iter().zip(&diag).enumerate() {
            let shift = sign * f64::from(u32::try_from(i).unwrap());
            m.linear
                .push(g, [(di, 1.0), (qi, -1.0)], 0.0, shift, shift)
                .unwrap();
        }
        m.global.all_different.push(g, diag).unwrap();
    }
    let outcome = solve(&m);
    assert_eq!(outcome.status, Status::Optimal);
}

#[test]
fn assignment_with_cost_tables_finds_the_cheapest_permutation() {
    // 3 人を 3 つの仕事に割り当てる。費用 cost[i][x_i] を table で c_i に結ぶ。最適は 0→1, 1→0, 2→2 で 1 + 2 + 3 = 6
    let cost = [[4.0, 1.0, 3.0], [2.0, 0.0, 5.0], [3.0, 2.0, 3.0]];
    let (mut m, g) = model();
    let x: Vec<VarId> = (0..3).map(|_| int(&mut m, 0.0, 2.0)).collect();
    let c: Vec<VarId> = (0..3).map(|_| int(&mut m, 0.0, 10.0)).collect();
    m.global.all_different.push(g, x.iter().copied()).unwrap();
    for i in 0..3 {
        let tuples = (0..3).map(|j| [f64::from(u32::try_from(j).unwrap()), cost[i][j]]);
        m.global.table.push(g, [x[i], c[i]], tuples).unwrap();
    }
    minimize(&mut m, &[(c[0], 1.0), (c[1], 1.0), (c[2], 1.0)]);
    let outcome = solve(&m);
    assert_eq!(outcome.status, Status::Optimal);
    // 全ての順列:012→7、021→9、102→7(=2+1+... ) を手で数えず、最小は 6 未満にならないことと一致を確かめる
    let best = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ]
    .iter()
    .map(|p| (0..3).map(|i| cost[i][p[i]]).sum::<f64>())
    .fold(f64::INFINITY, f64::min);
    assert_eq!(value(&outcome), best);
}

#[test]
fn single_machine_minimizes_the_makespan() {
    // 長さ 3, 2, 4 の仕事を 1 機械で重ねずに行う。仕事 2 は時刻 1 より前に始められない。最短の終了は 9
    let (mut m, g) = model();
    let sizes = [3.0, 2.0, 4.0];
    let starts = [
        int(&mut m, 0.0, 20.0),
        int(&mut m, 0.0, 20.0),
        int(&mut m, 1.0, 20.0),
    ];
    let makespan = int(&mut m, 0.0, 30.0);
    let mut tasks = Vec::new();
    for (&s, &size) in starts.iter().zip(&sizes) {
        tasks.push(m.intervals.push(s, size, None).unwrap());
        m.linear
            .push(g, [(makespan, 1.0), (s, -1.0)], 0.0, size, f64::INFINITY)
            .unwrap();
    }
    m.global.no_overlap.push(g, tasks).unwrap();
    minimize(&mut m, &[(makespan, 1.0)]);
    let outcome = solve(&m);
    assert_eq!(outcome.status, Status::Optimal);
    assert_eq!(value(&outcome), 9.0);
}

#[test]
fn cumulative_packs_tasks_under_the_capacity() {
    // 容量 2。需要 2 の仕事(長さ 2)と、需要 1 の仕事 3 つ(長さ 2, 2, 4)。最短の終了は 6
    let (mut m, g) = model();
    let spec = [(2.0, 2.0), (2.0, 1.0), (2.0, 1.0), (4.0, 1.0)];
    let makespan = int(&mut m, 0.0, 30.0);
    let mut tasks = Vec::new();
    for &(size, demand) in &spec {
        let s = int(&mut m, 0.0, 20.0);
        tasks.push((m.intervals.push(s, size, None).unwrap(), demand));
        m.linear
            .push(g, [(makespan, 1.0), (s, -1.0)], 0.0, size, f64::INFINITY)
            .unwrap();
    }
    m.global.cumulative.push(g, tasks, 2.0).unwrap();
    minimize(&mut m, &[(makespan, 1.0)]);
    let outcome = solve(&m);
    assert_eq!(outcome.status, Status::Optimal);
    assert_eq!(value(&outcome), 6.0);
}

#[test]
fn optional_intervals_choose_one_alternative() {
    // 仕事を機械 A(長さ 5)か機械 B(長さ 3、ただし時刻 4 から)のどちらかで行う。終了の最小は A の 5
    let (mut m, g) = model();
    let (on_a, on_b) = (
        m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap(),
        m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap(),
    );
    let (sa, sb) = (int(&mut m, 0.0, 20.0), int(&mut m, 4.0, 20.0));
    let ia = m
        .intervals
        .push(sa, 5.0, Some(Literal::positive(on_a)))
        .unwrap();
    let ib = m
        .intervals
        .push(sb, 3.0, Some(Literal::positive(on_b)))
        .unwrap();
    m.global.no_overlap.push(g, [ia, ib]).unwrap();
    m.global
        .clause
        .push(g, [Literal::positive(on_a), Literal::positive(on_b)])
        .unwrap();
    // a + b ≤ 1
    m.linear
        .push(g, [(on_a, 1.0), (on_b, 1.0)], 0.0, f64::NEG_INFINITY, 1.0)
        .unwrap();
    // 終了 e:a なら e ≥ sa + 5、b なら e ≥ sb + 3
    let end = int(&mut m, 0.0, 30.0);
    let ind = &mut m.global.indicator;
    ind.push(
        g,
        Literal::positive(on_a),
        [(end, 1.0), (sa, -1.0)],
        0.0,
        5.0,
        f64::INFINITY,
    )
    .unwrap();
    ind.push(
        g,
        Literal::positive(on_b),
        [(end, 1.0), (sb, -1.0)],
        0.0,
        3.0,
        f64::INFINITY,
    )
    .unwrap();
    minimize(&mut m, &[(end, 1.0)]);
    let outcome = solve(&m);
    assert_eq!(outcome.status, Status::Optimal);
    assert_eq!(value(&outcome), 5.0);
    assert_eq!(outcome.solution.unwrap().values[on_a.index()], 1.0);
}

#[test]
fn element_picks_the_array_entry() {
    // y = [x0, x1, x2][i]、x = (4, 7, 2) に固定。y を最大化すると i = 1、y = 7
    let (mut m, g) = model();
    let x: Vec<VarId> = [4.0, 7.0, 2.0].iter().map(|&v| int(&mut m, v, v)).collect();
    let index = int(&mut m, 0.0, 5.0);
    let picked = int(&mut m, -10.0, 10.0);
    m.global.element.push(g, index, x, picked).unwrap();
    minimize(&mut m, &[(picked, -1.0)]);
    let outcome = solve(&m);
    assert_eq!(value(&outcome), -7.0);
    assert_eq!(outcome.solution.unwrap().values[index.index()], 1.0);
}

#[test]
fn maximize_reports_values_in_the_original_sense() {
    let (mut m, g) = model();
    let x = int(&mut m, 0.0, 9.0);
    let y = int(&mut m, 0.0, 9.0);
    m.linear
        .push(g, [(x, 2.0), (y, 3.0)], 0.0, f64::NEG_INFINITY, 12.0)
        .unwrap();
    minimize(&mut m, &[(x, 1.0), (y, 1.0)]);
    m.objective.sense = Sense::Maximize;
    let outcome = solve(&m);
    assert_eq!(outcome.status, Status::Optimal);
    assert_eq!(value(&outcome), 6.0);
    assert_eq!(outcome.levels[0].bound, Some(6.0));
}

#[test]
fn infeasible_models_are_proven() {
    let (mut m, g) = model();
    let x: Vec<VarId> = (0..3).map(|_| int(&mut m, 0.0, 1.0)).collect();
    m.global.all_different.push(g, x).unwrap();
    assert_eq!(solve(&m).status, Status::Infeasible);

    // 整数に丸めると空の上下限
    let mut m = Model::default();
    int(&mut m, 0.2, 0.8);
    assert_eq!(solve(&m).status, Status::Infeasible);
}

#[test]
fn inactive_groups_are_ignored() {
    let (mut m, g) = model();
    let x: Vec<VarId> = (0..3).map(|_| int(&mut m, 0.0, 1.0)).collect();
    m.global.all_different.push(g, x).unwrap();
    m.groups.active[g.index()] = false;
    assert_eq!(solve(&m).status, Status::Optimal);
}

#[test]
fn incumbents_improve_and_interrupt_stops_early() {
    let (mut m, g) = model();
    let x: Vec<VarId> = (0..6).map(|_| int(&mut m, 0.0, 5.0)).collect();
    m.global.all_different.push(g, x.iter().copied()).unwrap();
    let weights: Vec<(VarId, f64)> = x.iter().zip(1..).map(|(&v, w)| (v, f64::from(w))).collect();
    minimize(&mut m, &weights);
    let mut solver = CpFactory.create(SolveOptions::default()).unwrap();
    let mut observer = RecordingObserver::default();
    let outcome = solver.solve(&m, &mut observer, &StopToken::default());
    assert_eq!(outcome.status, Status::Optimal);
    // 重みの大きい変数に小さい値:6·0 + 5·1 + … + 1·5 = 35
    assert_eq!(value(&outcome), 35.0);
    let values: Vec<f64> = observer
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Incumbent { levels, .. } => levels[0].value,
            _ => None,
        })
        .collect();
    assert!(values.windows(2).all(|w| w[1] < w[0]), "{values:?}");

    let stop = StopToken::default();
    stop.stop();
    let outcome = solver.solve(&m, &mut NullObserver, &stop);
    assert_eq!(outcome.termination, Termination::Interrupted);
    assert_eq!(outcome.status, Status::NotFound);
}

#[test]
fn continuous_variables_and_parameters_are_declared() {
    let mut m = Model::default();
    m.vars.push(VarKind::Continuous, 0.0, 1.0).unwrap();
    let solver = CpFactory.create(SolveOptions::default()).unwrap();
    assert!(solver.capabilities().check(&m).is_err());
    let ids: Vec<&str> = CpFactory.params().iter().map(|p| p.id).collect();
    assert_eq!(
        ids,
        [
            "cp.cost_bound",
            "cp.lns",
            "cp.shift_costs",
            "cp.value_selection",
            "cp.all_different",
            "cp.variable_selection",
            "cp.restart_interval",
            "cp.restart_stall",
            "cp.restarts",
            "cp.no_overlap",
            "cp.precedence_branching"
        ]
    );
    assert_eq!(CpFactory.id(), "wingopt.cp");
}

#[test]
fn auto_resolves_to_the_value_named_in_the_summary() {
    // パラメータの説明の「auto は X」と、エンジンが解決して返す値が一致する(説明と実装の食い違いを防ぐ。CP-1 では
    // 説明が forward_checking なのに hall_intervals を選んでいた)
    let mut m = Model::default();
    m.vars.push(VarKind::Integer, 0.0, 1.0).unwrap();
    let mut solver = CpFactory.create(SolveOptions::default()).unwrap();
    let out = solver.solve(&m, &mut NullObserver, &StopToken::default());
    let resolved: Vec<(&str, String)> = out
        .resolved
        .iter()
        .map(|(k, v)| (*k, v.to_string()))
        .collect();
    let mut named = 0;
    for spec in CpFactory.params() {
        let Some(rest) = spec.summary.split("auto は ").nth(1) else {
            continue;
        };
        let value: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        assert!(
            resolved.contains(&(spec.id, value.clone())),
            "{}: 説明は {value}、解決は {resolved:?}",
            spec.id
        );
        named += 1;
    }
    assert!(named > 0);
}
