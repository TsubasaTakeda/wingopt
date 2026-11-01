//! 基底からの解き直し([`solve_lp_from`])のテスト:上下限を変えた LP を、前の最適基底から解き直すと、最初から
//! 解いたときと同じ最適値になり、双対単体法なら反復が少なくて済むことを確かめる(MIP の子ノードと同じ使い方)。
//!
//! 関連:`src/run.rs`、`src/simplex/mod.rs`(開始の基底)、`src/simplex/dual.rs`。

use wingopt_ir::{Model, ObjectiveLevel, Sense, TermId, VarId, VarKind};
use wingopt_solver_api::{ParamRegistry, ParamValue, SolverFactory, StopToken};
use wingopt_solver_lp::{LpConfig, LpData, LpFactory, LpStatus, solve_lp, solve_lp_from};

/// 輸送問題(供給 3 か所 × 需要 4 か所)。費用は 0 以上なので、スラック基底から双対単体法で始められる。
fn transport() -> LpData {
    let (supply, demand) = ([30.0, 40.0, 35.0], [20.0, 25.0, 30.0, 15.0]);
    let cost = [
        [4.0, 6.0, 9.0, 3.0],
        [5.0, 2.0, 7.0, 8.0],
        [6.0, 5.0, 3.0, 4.0],
    ];
    let mut m = Model::default();
    for _ in 0..12 {
        m.vars
            .push(VarKind::Continuous, 0.0, f64::INFINITY)
            .unwrap();
    }
    let g = m.groups.push("rows").unwrap();
    let var = |i: u32, j: u32| VarId(i * 4 + j);
    for (i, &s) in (0u32..).zip(&supply) {
        let terms = (0..4).map(|j| (var(i, j), 1.0));
        m.linear.push(g, terms, 0.0, f64::NEG_INFINITY, s).unwrap();
    }
    for (j, &d) in (0u32..).zip(&demand) {
        let terms = (0..3).map(|i| (var(i, j), 1.0));
        m.linear.push(g, terms, 0.0, d, f64::INFINITY).unwrap();
    }
    let terms =
        (0..3u32).flat_map(|i| (0..4u32).map(move |j| (var(i, j), cost[i as usize][j as usize])));
    m.objective.terms.push("cost", terms, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m.objective.sense = Sense::Minimize;
    LpData::from_model(&m).unwrap()
}

/// presolve を切った単体法の設定(`method` は primal / dual)。
fn config(method: &str) -> LpConfig {
    let raw = [
        ("lp.presolve".to_owned(), ParamValue::Feature(false)),
        (
            "lp.simplex.method".to_owned(),
            ParamValue::Enum(method.to_owned().into()),
        ),
    ]
    .into_iter()
    .collect();
    let params = ParamRegistry::new(LpFactory.params())
        .unwrap()
        .validate(&raw)
        .unwrap();
    LpConfig::from_params(&params).0
}

#[test]
fn resolving_from_the_optimal_basis_after_a_bound_change() {
    let stop = StopToken::default();
    for method in ["primal", "dual"] {
        let mut data = transport();
        let first = solve_lp(&data, &config(method), &stop, None, |_, _| {});
        assert_eq!(first.status, LpStatus::Optimal, "{method}");
        let basis = first
            .basis
            .clone()
            .expect("presolve を切った単体法は基底を返す");
        // 最適解で正の量を運ぶ経路の上限を下げる(MIP の分枝と同じ:上下限だけを変える)
        let route = first.x.iter().position(|&v| v > 1.0).unwrap();
        data.upper[route] = (first.x[route] - 1.0).floor();
        let cold = solve_lp(&data, &config(method), &stop, None, |_, _| {});
        let warm = solve_lp_from(&data, &config(method), Some(&basis), &stop, None, |_, _| {});
        assert_eq!(warm.status, LpStatus::Optimal, "{method}");
        let (c, w) = (cold.objective.unwrap(), warm.objective.unwrap());
        assert!(
            (c - w).abs() <= 1e-7 * (1.0 + c.abs()),
            "{method}: {c} != {w}"
        );
        assert!(
            warm.iterations < cold.iterations,
            "{method}: 基底から解き直すと反復が少ない({} < {})",
            warm.iterations,
            cold.iterations
        );
    }
}

#[test]
fn basis_is_returned_only_without_presolve() {
    let data = transport();
    let stop = StopToken::default();
    let with_presolve = solve_lp(&data, &LpConfig::default(), &stop, None, |_, _| {});
    assert_eq!(with_presolve.status, LpStatus::Optimal);
    assert!(with_presolve.basis.is_none());
    let without = solve_lp(&data, &config("dual"), &stop, None, |_, _| {});
    assert!(without.basis.is_some());
}
