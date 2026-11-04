//! n クイーンの効果テスト:`all_different` の伝播(`cp.all_different`)と値の選び方(`cp.value_selection`)を変えても
//! 置き方が見つかり(検証器で違反が無い)、作業量が変わる。関連:`src/prop/all_different.rs`、`src/search.rs`。

use std::collections::BTreeMap;

use wingopt_ir::{Model, Status, VarId, VarKind};
use wingopt_solver_api::{
    NullObserver, ParamRegistry, ParamValue, SolveOptions, SolveOutcome, SolverFactory, StopToken,
};
use wingopt_solver_cp::CpFactory;
use wingopt_verify::{Tolerances, check};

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

fn solve(m: &Model, alldiff: &str, value: &str) -> SolveOutcome {
    let raw = BTreeMap::from([
        (
            "cp.all_different".to_owned(),
            ParamValue::Enum(alldiff.to_owned().into()),
        ),
        (
            "cp.value_selection".to_owned(),
            ParamValue::Enum(value.to_owned().into()),
        ),
    ]);
    let params = ParamRegistry::new(CpFactory.params())
        .unwrap()
        .validate(&raw)
        .unwrap();
    let options = SolveOptions {
        params,
        ..SolveOptions::default()
    };
    let mut solver = CpFactory.create(options).unwrap();
    let outcome = solver.solve(m, &mut NullObserver, &StopToken::default());
    assert_eq!(outcome.status, Status::Optimal, "{alldiff} {value}");
    let report = check(
        m,
        outcome.solution.as_ref().unwrap(),
        &Tolerances::default(),
    )
    .unwrap();
    assert!(
        report.is_feasible(),
        "{alldiff} {value}: {:?}",
        report.violations
    );
    outcome
}

#[test]
fn all_different_rules_and_value_selection_find_placements_with_different_work() {
    let m = queens(20);
    let hall = solve(&m, "hall_intervals", "lower");
    let forward = solve(&m, "forward_checking", "lower");
    let middle = solve(&m, "forward_checking", "middle");
    // Hall 区間は 1 回の伝播が重い分、詰める量が多い:同じ探索の順でも作業量(伝播子を呼んだ回数)が違う
    assert_ne!(hall.stats.work, forward.stats.work);
    // 真ん中の値から試すと、違う置き方を違うノード数で見つける
    assert_ne!(forward.stats.nodes, middle.stats.nodes);
}
