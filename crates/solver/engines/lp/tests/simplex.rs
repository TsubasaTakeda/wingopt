//! 単体法のテスト:手計算できる小さな LP で、最適値・解・ステータス・終了理由・イベントを確かめる。
//!
//! LP は IR の表へ直接追加して作る(solver 層はモデラーに依存しない)。解は上下限と制約を満たすかも確かめる。
//! 関連:`src/simplex.rs`、`src/standard_form.rs`、`src/solver.rs`。

use std::time::Duration;

use wingopt_ir::{
    EventKind, Model, ObjectiveLevel, Sense, Status, TermId, Termination, VarId, VarKind,
};
use wingopt_solver_api::{
    NullObserver, RecordingObserver, SolveOptions, SolveOutcome, SolverFactory, StopToken,
};
use wingopt_solver_lp::LpFactory;

const INF: f64 = f64::INFINITY;
const TOL: f64 = 1e-7;

/// 制約 1 行:(項, 下限, 上限)。
type Row<'a> = (&'a [(u32, f64)], f64, f64);

/// 変数の上下限・制約 `(項, 下限, 上限)`・目的の項と向きから LP を作る。
fn lp(bounds: &[(f64, f64)], rows: &[Row<'_>], objective: &[(u32, f64)], sense: Sense) -> Model {
    let mut m = Model::default();
    for &(lb, ub) in bounds {
        m.vars.push(VarKind::Continuous, lb, ub).unwrap();
    }
    let g = m.groups.push("rows").unwrap();
    for &(terms, lo, up) in rows {
        let terms = terms.iter().map(|&(v, a)| (VarId(v), a));
        m.linear.push(g, terms, 0.0, lo, up).unwrap();
    }
    let terms = objective.iter().map(|&(v, a)| (VarId(v), a));
    m.objective.terms.push("obj", terms, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m.objective.sense = sense;
    m
}

fn solve_with(model: &Model, options: SolveOptions, stop: &StopToken) -> SolveOutcome {
    let mut solver = LpFactory.create(options).unwrap();
    solver.solve(model, &mut NullObserver, stop)
}

fn solve(model: &Model) -> SolveOutcome {
    solve_with(model, SolveOptions::default(), &StopToken::default())
}

/// 最適で、目的値が `expected` で、解が上下限と(有効な)制約を満たすことを確かめ、解を返す。
fn assert_optimal(model: &Model, expected: f64) -> Vec<f64> {
    let out = solve(model);
    assert_eq!(out.status, Status::Optimal, "{out:?}");
    assert_eq!(out.termination, Termination::Completed);
    let x = out.solution.unwrap().values;
    let value = out.levels[0].value.unwrap();
    assert!(
        (value - expected).abs() < TOL,
        "value {value} != {expected}"
    );
    assert_eq!(out.levels[0].bound, Some(value));
    for (j, &v) in x.iter().enumerate() {
        assert!(
            v >= model.vars.lb[j] - TOL && v <= model.vars.ub[j] + TOL,
            "x{j}={v}"
        );
    }
    for i in 0..model.linear.len() {
        let row = model.linear.row(i);
        if model.groups.active[row.group.index()] {
            let ax = model.linear.rows.evaluate(i, &x);
            assert!(
                ax >= row.lower - TOL && ax <= row.upper + TOL,
                "row {i}: {ax}"
            );
        }
    }
    x
}

fn close(a: &[f64], b: &[f64]) -> bool {
    a.iter().zip(b).all(|(p, q)| (p - q).abs() < TOL)
}

#[test]
fn classic_maximization() {
    // max 3x + 5y  s.t. x <= 4, 2y <= 12, 3x + 2y <= 18, x, y >= 0  → (2, 6)、36
    let rows: &[Row<'_>] = &[
        (&[(0, 1.0)], -INF, 4.0),
        (&[(1, 2.0)], -INF, 12.0),
        (&[(0, 3.0), (1, 2.0)], -INF, 18.0),
    ];
    let m = lp(
        &[(0.0, INF); 2],
        rows,
        &[(0, 3.0), (1, 5.0)],
        Sense::Maximize,
    );
    assert!(close(&assert_optimal(&m, 36.0), &[2.0, 6.0]));
}

#[test]
fn minimization_needs_phase_one() {
    // min x + y  s.t. x + 2y >= 4, 3x + y >= 6  → (1.6, 1.2)、2.8
    let rows: &[Row<'_>] = &[
        (&[(0, 1.0), (1, 2.0)], 4.0, INF),
        (&[(0, 3.0), (1, 1.0)], 6.0, INF),
    ];
    let m = lp(
        &[(0.0, INF); 2],
        rows,
        &[(0, 1.0), (1, 1.0)],
        Sense::Minimize,
    );
    assert!(close(&assert_optimal(&m, 2.8), &[1.6, 1.2]));
}

#[test]
fn equality_with_free_variable() {
    // min y  s.t. x + y = 5、x ∈ [0, 10]、y は自由  → x = 10, y = -5
    let rows: &[Row<'_>] = &[(&[(0, 1.0), (1, 1.0)], 5.0, 5.0)];
    let m = lp(
        &[(0.0, 10.0), (-INF, INF)],
        rows,
        &[(1, 1.0)],
        Sense::Minimize,
    );
    assert!(close(&assert_optimal(&m, -5.0), &[10.0, -5.0]));
}

#[test]
fn ranged_row_and_upper_bounds() {
    // max x + 2y  s.t. 1 <= x + y <= 2、x, y ∈ [0, 1.5]  → (0.5, 1.5)、3.5
    let rows: &[Row<'_>] = &[(&[(0, 1.0), (1, 1.0)], 1.0, 2.0)];
    let m = lp(
        &[(0.0, 1.5); 2],
        rows,
        &[(0, 1.0), (1, 2.0)],
        Sense::Maximize,
    );
    assert!(close(&assert_optimal(&m, 3.5), &[0.5, 1.5]));
}

#[test]
fn variable_with_only_upper_bound_starts_at_it() {
    // min -x、x ∈ (-∞, 3]、制約なし  → x = 3
    let m = lp(&[(-INF, 3.0)], &[], &[(0, -1.0)], Sense::Minimize);
    assert!(close(&assert_optimal(&m, -3.0), &[3.0]));
}

#[test]
fn bounds_only_problem_flips_to_better_bound() {
    // max x + y、x, y ∈ [1, 2]、制約なし  → 4
    let m = lp(
        &[(1.0, 2.0); 2],
        &[],
        &[(0, 1.0), (1, 1.0)],
        Sense::Maximize,
    );
    assert!(close(&assert_optimal(&m, 4.0), &[2.0, 2.0]));
}

#[test]
fn infeasible_problem_is_detected() {
    // x + y <= 1 かつ x + y >= 3
    let rows: &[Row<'_>] = &[
        (&[(0, 1.0), (1, 1.0)], -INF, 1.0),
        (&[(0, 1.0), (1, 1.0)], 3.0, INF),
    ];
    let out = solve(&lp(&[(0.0, INF); 2], rows, &[(0, 1.0)], Sense::Minimize));
    assert_eq!(out.status, Status::Infeasible);
    assert_eq!(out.termination, Termination::Completed);
    assert!(out.solution.is_none());
}

#[test]
fn unbounded_problem_is_detected() {
    // max x  s.t. x - y <= 1、x, y >= 0
    let rows: &[Row<'_>] = &[(&[(0, 1.0), (1, -1.0)], -INF, 1.0)];
    let out = solve(&lp(&[(0.0, INF); 2], rows, &[(0, 1.0)], Sense::Maximize));
    assert_eq!(out.status, Status::Unbounded);
}

#[test]
fn beale_cycling_example_terminates() {
    // Beale の例(Dantzig の規則で巡回することで知られる退化した LP)。最適値は -1.25
    let rows: &[Row<'_>] = &[
        (&[(0, 0.25), (1, -8.0), (2, -1.0), (3, 9.0)], -INF, 0.0),
        (&[(0, 0.5), (1, -12.0), (2, -0.5), (3, 3.0)], -INF, 0.0),
        (&[(2, 1.0)], -INF, 1.0),
    ];
    let objective = [(0, -0.75), (1, 20.0), (2, -0.5), (3, 6.0)];
    let m = lp(&[(0.0, INF); 4], rows, &objective, Sense::Minimize);
    assert_optimal(&m, -1.25);
}

#[test]
fn inactive_group_is_ignored_and_constant_is_reported() {
    let mut m = lp(
        &[(0.0, 5.0)],
        &[(&[(0, 1.0)], -INF, 1.0)],
        &[(0, 1.0)],
        Sense::Maximize,
    );
    m.groups.active[0] = false;
    m.objective.terms.constant[0] = 10.0;
    assert!(close(&assert_optimal(&m, 15.0), &[5.0]));
}

#[test]
fn feasibility_problem_without_objective_returns_a_feasible_point() {
    let mut m = lp(
        &[(0.0, 2.0); 2],
        &[(&[(0, 1.0), (1, 1.0)], 3.0, 3.0)],
        &[],
        Sense::Minimize,
    );
    m.objective.levels.clear();
    let out = solve(&m);
    assert_eq!(out.status, Status::Optimal);
    assert_eq!(out.levels, vec![]);
    let x = out.solution.unwrap().values;
    assert!((x[0] + x[1] - 3.0).abs() < TOL);
}

#[test]
fn multiple_levels_are_reported_as_error() {
    let mut m = lp(&[(0.0, 1.0)], &[], &[(0, 1.0)], Sense::Minimize);
    m.objective.levels.push(m.objective.levels[0].clone());
    assert_eq!(solve(&m).status, Status::Error);
}

#[test]
fn stop_token_and_time_limit_stop_the_iterations() {
    let m = lp(
        &[(0.0, INF)],
        &[(&[(0, 1.0)], 1.0, INF)],
        &[(0, 1.0)],
        Sense::Minimize,
    );
    let stop = StopToken::default();
    stop.stop();
    let out = solve_with(&m, SolveOptions::default(), &stop);
    assert_eq!(
        (out.status, out.termination),
        (Status::NotFound, Termination::Interrupted)
    );

    let options = SolveOptions {
        time_limit: Some(Duration::ZERO),
        ..SolveOptions::default()
    };
    let out = solve_with(&m, options, &StopToken::default());
    assert_eq!(out.termination, Termination::TimeLimit);
}

#[test]
fn phases_and_incumbent_are_reported_as_events() {
    let rows: &[Row<'_>] = &[(&[(0, 1.0), (1, 1.0)], 2.0, INF)];
    let m = lp(
        &[(0.0, INF); 2],
        rows,
        &[(0, 1.0), (1, 2.0)],
        Sense::Minimize,
    );
    let mut solver = LpFactory.create(SolveOptions::default()).unwrap();
    let mut observer = RecordingObserver::default();
    let out = solver.solve(&m, &mut observer, &StopToken::default());
    assert_eq!(out.status, Status::Optimal);
    let kinds: Vec<_> = observer.events.iter().map(|e| &e.kind).collect();
    assert!(matches!(kinds[0], EventKind::Phase { name } if name == "phase1"));
    assert!(matches!(kinds[1], EventKind::Phase { name } if name == "phase2"));
    assert!(matches!(kinds.last(), Some(EventKind::Incumbent { .. })));
    assert_eq!(out.stats.work, observer.events.last().unwrap().work);
}
