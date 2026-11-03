//! 双対の退化のテスト:目的が無い(費用が全て 0 の)n クイーンの LP 緩和は、どの基底でも被約費用が全て 0 になる。
//! 費用の摂動(`lp.simplex.dual_perturbation`)を切ると双対単体法が停滞し、入れると数十反復で解ける(効果テスト)。
//! 関連:`src/simplex/perturbation.rs`。

use std::collections::BTreeMap;

use wingopt_ir::{Model, Status, VarId, VarKind};
use wingopt_solver_api::{
    NullObserver, ParamRegistry, ParamValue, SolveOptions, SolverFactory, StopToken,
};
use wingopt_solver_lp::LpFactory;

/// n クイーンの LP 緩和:`x_ij ∈ [0, 1]`、行と列の和は 1、斜めの和は 1 以下。目的は無い。
fn queens_relaxation(n: usize) -> Model {
    let mut m = Model::default();
    let g = m.groups.push("g").unwrap();
    let x: Vec<Vec<VarId>> = (0..n)
        .map(|_| {
            (0..n)
                .map(|_| m.vars.push(VarKind::Continuous, 0.0, 1.0).unwrap())
                .collect()
        })
        .collect();
    for (i, row) in x.iter().enumerate() {
        m.linear
            .push(g, row.iter().map(|&v| (v, 1.0)), 0.0, 1.0, 1.0)
            .unwrap();
        let column = x.iter().map(|r| (r[i], 1.0));
        m.linear.push(g, column, 0.0, 1.0, 1.0).unwrap();
    }
    for s in 1..2 * n - 2 {
        // 和 i + j = s と、差 i − j = s − (n − 1) の斜め
        let anti: Vec<_> = (0..n)
            .filter(|&i| s >= i && s - i < n)
            .map(|i| (x[i][s - i], 1.0))
            .collect();
        m.linear.push(g, anti, 0.0, f64::NEG_INFINITY, 1.0).unwrap();
        let diagonal: Vec<_> = (0..n)
            .filter(|&i| i + n > s && i + n - 1 - s < n)
            .map(|i| (x[i][i + n - 1 - s], 1.0))
            .collect();
        m.linear
            .push(g, diagonal, 0.0, f64::NEG_INFINITY, 1.0)
            .unwrap();
    }
    m
}

fn work(model: &Model, perturbation: bool) -> u64 {
    let raw = BTreeMap::from([
        (
            "lp.simplex.method".to_owned(),
            ParamValue::Enum("dual".into()),
        ),
        (
            "lp.simplex.dual_perturbation".to_owned(),
            ParamValue::Feature(perturbation),
        ),
    ]);
    let params = ParamRegistry::new(LpFactory.params())
        .unwrap()
        .validate(&raw)
        .unwrap();
    let options = SolveOptions {
        params,
        ..SolveOptions::default()
    };
    let mut solver = LpFactory.create(options).unwrap();
    let out = solver.solve(model, &mut NullObserver, &StopToken::default());
    assert_eq!(out.status, Status::Optimal, "perturbation {perturbation}");
    out.stats.work
}

#[test]
fn perturbation_breaks_dual_degeneracy_of_zero_costs() {
    let model = queens_relaxation(14);
    let (on, off) = (work(&model, true), work(&model, false));
    assert!(10 * on < off, "perturbation on: {on}, off: {off}");
}
