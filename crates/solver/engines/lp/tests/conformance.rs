//! 共通の問題集:手計算できる LP を、全方式(アルゴリズム × 高速化の工夫。`variants/mod.rs`)で解いて確かめる。
//!
//! 最適な問題は目的値と解を、実行不能・非有界は方式ごとの判定を確かめる(主双対法は判定しないので「最適と言わない」
//! ことだけを確かめる)。LP は IR の表へ直接追加して作る。関連:`src/solver.rs`、`src/simplex/`、`src/ipm/`。

mod variants;

use std::time::Duration;

use variants::{VARIANTS, options, with_presolve};

use wingopt_ir::{
    EventKind, Model, ObjectiveLevel, Sense, Status, TermId, Termination, VarId, VarKind,
};
use wingopt_solver_api::{
    NullObserver, RecordingObserver, SolveOptions, SolveOutcome, SolverFactory, StopToken,
};
use wingopt_solver_lp::LpFactory;

const INF: f64 = f64::INFINITY;
/// 内点法の解は境界の近くの内点なので、比べる誤差は検証器の既定(1e-6)に合わせる。
const TOL: f64 = 1e-6;

/// 制約 1 行:(項, 下限, 上限)。
type Row<'a> = (&'a [(u32, f64)], f64, f64);

/// 方式のパラメータの値(無ければ `None`。後に書いたものが優先)。
fn param<'a>(params: &[(&str, &'a str)], id: &str) -> Option<&'a str> {
    params.iter().rev().find(|(k, _)| *k == id).map(|(_, v)| *v)
}

/// 実行不能・非有界を判定できる方式か(主双対法は判定しない)。
fn detects(params: &[(&str, &str)]) -> bool {
    !matches!(
        param(params, "lp.ipm.method"),
        Some("path_following" | "mehrotra")
    )
}

/// presolve を切ったとき、最初に通知される段の名前(この問題集の LP は費用が 0 以上で、双対単体法から始められる)。
fn first_phase(params: &[(&str, &str)]) -> &'static str {
    match (
        param(params, "lp.ipm.method"),
        param(params, "lp.simplex.method"),
    ) {
        (Some("affine_scaling"), _) => "ipm.affine_scaling.phase1",
        (Some("path_following"), _) => "ipm.path_following",
        (Some("mehrotra"), _) => "ipm.mehrotra",
        (_, Some("primal")) => "simplex.phase1",
        _ => "simplex.dual",
    }
}

fn solve_with(model: &Model, options: SolveOptions, stop: &StopToken) -> SolveOutcome {
    let mut solver = LpFactory.create(options).unwrap();
    solver.solve(model, &mut NullObserver, stop)
}

/// 変数の上下限・制約・目的の項と向きから LP を作る。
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

/// 期待する結果。
enum Expect {
    /// 最適値と、(一意なら)解。
    Optimal(f64, Option<Vec<f64>>),
    Infeasible,
    Unbounded,
}

/// 問題集:(名前, モデル, 期待)。最適になる問題と、判定の問題を合わせたもの。
fn cases() -> Vec<(&'static str, Model, Expect)> {
    let mut all = optimal_cases();
    all.extend(detection_cases());
    all
}

/// 最適になる問題。
fn optimal_cases() -> Vec<(&'static str, Model, Expect)> {
    let pos = (0.0, INF);
    let beale_rows: &[Row<'_>] = &[
        (&[(0, 0.25), (1, -8.0), (2, -1.0), (3, 9.0)], -INF, 0.0),
        (&[(0, 0.5), (1, -12.0), (2, -0.5), (3, 3.0)], -INF, 0.0),
        (&[(2, 1.0)], -INF, 1.0),
    ];
    let beale_obj = [(0, -0.75), (1, 20.0), (2, -0.5), (3, 6.0)];
    let mut inactive = lp(
        &[(0.0, 5.0)],
        &[(&[(0, 1.0)], -INF, 1.0)],
        &[(0, 1.0)],
        Sense::Maximize,
    );
    inactive.groups.active[0] = false;
    inactive.objective.terms.constant[0] = 10.0;
    vec![
        (
            // max 3x + 5y  s.t. x <= 4, 2y <= 12, 3x + 2y <= 18  → (2, 6)、36
            "classic_max",
            lp(
                &[pos; 2],
                &[
                    (&[(0, 1.0)], -INF, 4.0),
                    (&[(1, 2.0)], -INF, 12.0),
                    (&[(0, 3.0), (1, 2.0)], -INF, 18.0),
                ],
                &[(0, 3.0), (1, 5.0)],
                Sense::Maximize,
            ),
            Expect::Optimal(36.0, Some(vec![2.0, 6.0])),
        ),
        (
            // min x + y  s.t. x + 2y >= 4, 3x + y >= 6  → (1.6, 1.2)、2.8
            "phase_one_min",
            lp(
                &[pos; 2],
                &[
                    (&[(0, 1.0), (1, 2.0)], 4.0, INF),
                    (&[(0, 3.0), (1, 1.0)], 6.0, INF),
                ],
                &[(0, 1.0), (1, 1.0)],
                Sense::Minimize,
            ),
            Expect::Optimal(2.8, Some(vec![1.6, 1.2])),
        ),
        (
            // min y  s.t. x + y = 5、x ∈ [0, 10]、y は自由  → (10, -5)
            "equality_free",
            lp(
                &[(0.0, 10.0), (-INF, INF)],
                &[(&[(0, 1.0), (1, 1.0)], 5.0, 5.0)],
                &[(1, 1.0)],
                Sense::Minimize,
            ),
            Expect::Optimal(-5.0, Some(vec![10.0, -5.0])),
        ),
        (
            // max x + 2y  s.t. 1 <= x + y <= 2、x, y ∈ [0, 1.5]  → (0.5, 1.5)、3.5
            "ranged_row",
            lp(
                &[(0.0, 1.5); 2],
                &[(&[(0, 1.0), (1, 1.0)], 1.0, 2.0)],
                &[(0, 1.0), (1, 2.0)],
                Sense::Maximize,
            ),
            Expect::Optimal(3.5, Some(vec![0.5, 1.5])),
        ),
        (
            "upper_bound_only",
            lp(&[(-INF, 3.0)], &[], &[(0, -1.0)], Sense::Minimize),
            Expect::Optimal(-3.0, Some(vec![3.0])),
        ),
        (
            "bounds_only",
            lp(
                &[(1.0, 2.0); 2],
                &[],
                &[(0, 1.0), (1, 1.0)],
                Sense::Maximize,
            ),
            Expect::Optimal(4.0, Some(vec![2.0, 2.0])),
        ),
        (
            "beale_degenerate",
            lp(&[pos; 4], beale_rows, &beale_obj, Sense::Minimize),
            Expect::Optimal(-1.25, None),
        ),
        (
            "inactive_group_and_constant",
            inactive,
            Expect::Optimal(15.0, Some(vec![5.0])),
        ),
    ]
}

/// 判定の問題:実行不能・非有界。
fn detection_cases() -> Vec<(&'static str, Model, Expect)> {
    let pos = (0.0, INF);
    vec![
        (
            "infeasible",
            lp(
                &[pos; 2],
                &[
                    (&[(0, 1.0), (1, 1.0)], -INF, 1.0),
                    (&[(0, 1.0), (1, 1.0)], 3.0, INF),
                ],
                &[(0, 1.0)],
                Sense::Minimize,
            ),
            Expect::Infeasible,
        ),
        (
            "unbounded",
            lp(
                &[pos; 2],
                &[(&[(0, 1.0), (1, -1.0)], -INF, 1.0)],
                &[(0, 1.0)],
                Sense::Maximize,
            ),
            Expect::Unbounded,
        ),
    ]
}

/// 解が上下限と有効な制約を満たすかを確かめる。
fn assert_feasible(model: &Model, x: &[f64], label: &str) {
    for (j, &v) in x.iter().enumerate() {
        assert!(
            v >= model.vars.lb[j] - TOL && v <= model.vars.ub[j] + TOL,
            "{label}: x{j}={v}"
        );
    }
    for i in 0..model.linear.len() {
        let row = model.linear.row(i);
        if model.groups.active[row.group.index()] {
            let ax = model.linear.rows.evaluate(i, x);
            assert!(
                ax >= row.lower - TOL && ax <= row.upper + TOL,
                "{label}: row {i} = {ax}"
            );
        }
    }
}

#[test]
fn every_algorithm_solves_the_case_set() {
    for (variant, presolve) in VARIANTS.iter().flat_map(|v| [(v, "on"), (v, "off")]) {
        for (name, model, expect) in cases() {
            let label = format!("{}/presolve={presolve}/{name}", variant.name);
            let all = with_presolve(variant.params, presolve);
            let out = solve_with(&model, options(&all), &StopToken::default());
            match expect {
                Expect::Optimal(value, x) => {
                    assert_eq!(out.status, Status::Optimal, "{label}: {out:?}");
                    let got = out.levels[0].value.unwrap();
                    assert!(
                        (got - value).abs() <= TOL * (1.0 + value.abs()),
                        "{label}: {got} != {value}"
                    );
                    let values = out.solution.unwrap().values;
                    assert_feasible(&model, &values, &label);
                    if let Some(x) = x {
                        let close = values.iter().zip(&x).all(|(a, b)| (a - b).abs() <= 1e-5);
                        assert!(close, "{label}: {values:?} != {x:?}");
                    }
                }
                // 主双対法は実行不能・非有界を判定しない(発散か反復の上限で止まる)。最適と言わないことだけを確かめる
                _ if !detects(variant.params) => {
                    assert_ne!(out.status, Status::Optimal, "{label}");
                    assert!(out.solution.is_none(), "{label}");
                }
                Expect::Infeasible => {
                    assert_eq!(out.status, Status::Infeasible, "{label}: {out:?}");
                }
                // presolve は残りの実行可能性を確かめないので「実行不能か非有界」と答えることがある
                Expect::Unbounded => assert!(
                    matches!(
                        out.status,
                        Status::Unbounded | Status::InfeasibleOrUnbounded
                    ),
                    "{label}: {out:?}"
                ),
            }
        }
    }
}

#[test]
fn feasibility_problem_without_objective_returns_a_feasible_point() {
    for variant in &VARIANTS {
        let (variant, params) = (variant.name, variant.params);
        let mut m = lp(
            &[(0.0, 2.0); 2],
            &[(&[(0, 1.0), (1, 1.0)], 3.0, 3.0)],
            &[],
            Sense::Minimize,
        );
        m.objective.levels.clear();
        let out = solve_with(&m, options(params), &StopToken::default());
        assert_eq!(out.status, Status::Optimal, "{variant}");
        assert_eq!(out.levels, vec![]);
        assert_feasible(&m, &out.solution.unwrap().values, variant);
    }
}

#[test]
fn multiple_levels_are_reported_as_error() {
    let mut m = lp(&[(0.0, 1.0)], &[], &[(0, 1.0)], Sense::Minimize);
    m.objective.levels.push(m.objective.levels[0].clone());
    let out = solve_with(&m, options(&[]), &StopToken::default());
    assert_eq!(out.status, Status::Error);
}

#[test]
fn stop_token_and_time_limit_stop_every_algorithm() {
    let m = lp(
        &[(0.0, INF)],
        &[(&[(0, 1.0)], 1.0, INF)],
        &[(0, 1.0)],
        Sense::Minimize,
    );
    for variant in &VARIANTS {
        let (variant, params) = (variant.name, variant.params);
        // presolve を切る(この問題は presolve だけで解き終えるため、反復の中の中断の判定に届かない)
        let params = &with_presolve(params, "off");
        let stop = StopToken::default();
        stop.stop();
        let out = solve_with(&m, options(params), &stop);
        assert_eq!(
            (out.status, out.termination),
            (Status::NotFound, Termination::Interrupted),
            "{variant}"
        );

        let timed = SolveOptions {
            time_limit: Some(Duration::ZERO),
            ..options(params)
        };
        let out = solve_with(&m, timed, &StopToken::default());
        assert_eq!(out.termination, Termination::TimeLimit, "{variant}");
    }
}

#[test]
fn events_name_the_algorithm_and_auto_is_resolved() {
    let rows: &[Row<'_>] = &[(&[(0, 1.0), (1, 1.0)], 2.0, INF)];
    let m = lp(
        &[(0.0, INF); 2],
        rows,
        &[(0, 1.0), (1, 2.0)],
        Sense::Minimize,
    );
    for variant in &VARIANTS {
        let (first, params) = (first_phase(variant.params), variant.params);
        let variant = variant.name;
        // presolve を切ると、最初のイベントがアルゴリズムの段になる
        let mut solver = LpFactory
            .create(options(&with_presolve(params, "off")))
            .unwrap();
        let mut observer = RecordingObserver::default();
        let out = solver.solve(&m, &mut observer, &StopToken::default());
        assert_eq!(out.status, Status::Optimal, "{variant}");
        assert!(
            matches!(&observer.events[0].kind, EventKind::Phase { name } if name == first),
            "{variant}"
        );
        assert!(matches!(
            observer.events.last().map(|e| &e.kind),
            Some(EventKind::Incumbent { .. })
        ));
        assert_eq!(out.stats.work, observer.events.last().unwrap().work);
    }
    // 既定(auto)は単体法を選び、その選択を resolved で返す
    let out = solve_with(&m, options(&[]), &StopToken::default());
    let resolved: Vec<_> = out
        .resolved
        .iter()
        .map(|(k, v)| (*k, v.to_string()))
        .collect();
    assert_eq!(
        resolved,
        [
            ("lp.algorithm", "simplex".to_owned()),
            ("lp.simplex.method", "dual".to_owned()),
            ("lp.simplex.pricing", "partial".to_owned()),
            ("lp.simplex.dual_pricing", "steepest_edge".to_owned()),
            ("lp.simplex.dual_ratio", "textbook".to_owned()),
            ("lp.simplex.factorization", "lu".to_owned()),
            ("lp.simplex.reduced_costs", "update".to_owned()),
            ("lp.scaling", "geometric".to_owned()),
        ]
    );
    let out = solve_with(
        &m,
        options(&[("lp.algorithm", "ipm")]),
        &StopToken::default(),
    );
    let resolved: Vec<_> = out
        .resolved
        .iter()
        .map(|(k, v)| (*k, v.to_string()))
        .collect();
    assert_eq!(
        resolved,
        [
            ("lp.ipm.method", "mehrotra".to_owned()),
            ("lp.ipm.starting_point", "mehrotra".to_owned()),
            ("lp.ipm.linear_solver", "sparse".to_owned()),
            ("lp.ipm.upper_bounds", "implicit".to_owned()),
            ("lp.scaling", "geometric".to_owned()),
        ]
    );
}

#[test]
fn presolve_reduces_the_problem_and_can_be_turned_off() {
    // 単一要素の行だけの LP:presolve が上下限に移して空の列を固定し、反復なしで解き終える
    let rows: &[Row<'_>] = &[(&[(0, 2.0)], -INF, 6.0), (&[(1, 1.0)], 1.0, INF)];
    let m = lp(
        &[(0.0, INF); 2],
        rows,
        &[(0, -1.0), (1, 1.0)],
        Sense::Minimize,
    );
    for variant in &VARIANTS {
        let (variant, params) = (variant.name, variant.params);
        let on = solve_with(
            &m,
            options(&with_presolve(params, "on")),
            &StopToken::default(),
        );
        let off = solve_with(
            &m,
            options(&with_presolve(params, "off")),
            &StopToken::default(),
        );
        for out in [&on, &off] {
            assert_eq!(out.status, Status::Optimal, "{variant}");
            assert!(
                (out.levels[0].value.unwrap() - (-2.0)).abs() <= TOL,
                "{variant}"
            );
        }
        assert!(
            on.stats.work <= 1,
            "{variant}: presolve でほぼ解き終える({})",
            on.stats.work
        );
        assert!(
            off.stats.work > on.stats.work,
            "{variant}: presolve なしでは反復が多い"
        );
    }
    // presolve が実行不能を見つける(空の行が 0 を許さない:固定変数を移すと 0 <= -1 になる)
    let mut fixed = lp(
        &[(1.0, 1.0)],
        &[(&[(0, 1.0)], -INF, 0.0)],
        &[(0, 1.0)],
        Sense::Minimize,
    );
    fixed.vars.ub[0] = 1.0;
    let out = solve_with(&fixed, options(&[]), &StopToken::default());
    assert_eq!(out.status, Status::Infeasible);
    assert!(out.reason.is_some());
}

#[test]
fn activity_presolve_rules_remove_and_force_rows() {
    // 冗長な行:x, y ∈ [0, 1] なら x + y ≤ 5 は常に満たされる。消すと残りは空の列になり、反復なしで解ける
    let redundant = lp(
        &[(0.0, 1.0); 2],
        &[(&[(0, 1.0), (1, 1.0)], -INF, 5.0)],
        &[(0, -1.0), (1, 2.0)],
        Sense::Minimize,
    );
    // 強制される行:x, y ∈ [0, 1] で x + y ≥ 2 なら x = y = 1 しかない
    let forcing = lp(
        &[(0.0, 1.0); 2],
        &[(&[(0, 1.0), (1, 1.0)], 2.0, INF)],
        &[(0, 1.0), (1, 1.0)],
        Sense::Minimize,
    );
    let base = VARIANTS[0].params;
    for (name, model, rule, value) in [
        ("redundant", &redundant, "lp.presolve.redundant_rows", -1.0),
        ("forcing", &forcing, "lp.presolve.forcing_rows", 2.0),
    ] {
        let mut params = with_presolve(base, "on");
        params.push(("lp.presolve.redundant_rows", "off"));
        params.push(("lp.presolve.forcing_rows", "off"));
        let off = solve_with(model, options(&params), &StopToken::default());
        params.push((rule, "on"));
        let on = solve_with(model, options(&params), &StopToken::default());
        for out in [&on, &off] {
            assert_eq!(out.status, Status::Optimal, "{name}");
            assert!(
                (out.levels[0].value.unwrap() - value).abs() <= TOL,
                "{name}"
            );
        }
        assert_eq!(
            on.stats.work, 0,
            "{name}: 規則を使うと presolve だけで解き終える"
        );
        assert!(off.stats.work > 0, "{name}: 規則なしでは反復が要る");
    }
    // 強制される行で実行不能が分かる:x, y ∈ [0, 1] で x + y ≥ 3
    let infeasible = lp(
        &[(0.0, 1.0); 2],
        &[(&[(0, 1.0), (1, 1.0)], 3.0, INF)],
        &[(0, 1.0)],
        Sense::Minimize,
    );
    let out = solve_with(&infeasible, options(&[]), &StopToken::default());
    assert_eq!(out.status, Status::Infeasible);
    assert!(out.reason.is_some());
}

/// 効果テスト:平行な行(項が定数倍の 2 行)を 1 行にまとめる。範囲が重ならなければ presolve だけで実行不能と分かり、
/// 重なれば同じ最適値になる(下限の行と、係数を −2 倍した上限の行)。
#[test]
fn parallel_rows_are_merged() {
    let model = |upper: f64| {
        lp(
            &[(0.0, 5.0); 2],
            &[
                (&[(0, 1.0), (1, 1.0)], 3.0, INF),
                (&[(0, -2.0), (1, -2.0)], -2.0 * upper, INF),
            ],
            &[(0, 1.0), (1, 2.0)],
            Sense::Minimize,
        )
    };
    let mut params = with_presolve(VARIANTS[0].params, "on");
    params.push(("lp.presolve.redundant_rows", "off"));
    params.push(("lp.presolve.forcing_rows", "off"));
    params.push(("lp.presolve.parallel_rows", "off"));
    let off = solve_with(&model(2.0), options(&params), &StopToken::default());
    params.push(("lp.presolve.parallel_rows", "on"));
    let on = solve_with(&model(2.0), options(&params), &StopToken::default());
    assert_eq!(on.status, Status::Infeasible);
    assert_eq!(on.stats.work, 0, "presolve だけで実行不能と分かる");
    assert!(on.reason.unwrap().contains("平行"));
    assert_eq!(off.status, Status::Infeasible);
    assert!(off.stats.work > 0, "規則なしでは反復が要る");
    // 範囲が重なる(3 ≤ x + y ≤ 4)なら、どちらも最適値 3(x = 3, y = 0)
    for setting in ["on", "off"] {
        params.push(("lp.presolve.parallel_rows", setting));
        let out = solve_with(&model(4.0), options(&params), &StopToken::default());
        assert_eq!(out.status, Status::Optimal, "{setting}");
        assert!(
            (out.levels[0].value.unwrap() - 3.0).abs() <= TOL,
            "{setting}"
        );
    }
}
