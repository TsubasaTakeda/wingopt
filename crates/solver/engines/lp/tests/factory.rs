//! ファクトリのテスト:ID・パラメータの宣言・オプションの検証・Capability。
//!
//! 関連:`src/solver.rs`、`src/params/`。

use wingopt_solver_api::{ParamRegistry, SolveOptions, SolverFactory, Stability};
use wingopt_solver_lp::{LpFactory, PARAMS};

#[test]
fn factory_declares_algorithm_and_presolve_params() {
    let factory = LpFactory;
    assert_eq!(factory.id(), "wingopt.lp");
    let ids: Vec<_> = factory.params().iter().map(|p| p.id).collect();
    assert_eq!(
        ids,
        [
            "lp.algorithm",
            "lp.ipm.method",
            "lp.ipm.starting_point",
            "lp.ipm.linear_solver",
            "lp.ipm.upper_bounds",
            "lp.simplex.method",
            "lp.simplex.pricing",
            "lp.simplex.dual_pricing",
            "lp.simplex.dual_ratio",
            "lp.simplex.candidate_list",
            "lp.simplex.dual_perturbation",
            "lp.simplex.factorization",
            "lp.simplex.reduced_costs",
            "lp.scaling",
            "lp.presolve",
            "lp.presolve.redundant_rows",
            "lp.presolve.forcing_rows",
            "lp.presolve.parallel_rows",
        ]
    );
    assert!(
        PARAMS
            .iter()
            .all(|p| p.stability == Stability::Experimental)
    );
    assert!(ParamRegistry::new(factory.params()).is_ok());
}

#[test]
fn create_rejects_invalid_options() {
    let options = SolveOptions {
        threads: 0,
        ..SolveOptions::default()
    };
    assert!(LpFactory.create(options).is_err());
}

#[test]
fn capabilities_are_continuous_linear_single_level() {
    let solver = LpFactory.create(SolveOptions::default()).unwrap();
    let caps = solver.capabilities();
    assert!(caps.continuous && caps.linear_constraints);
    assert!(!caps.integer && !caps.binary && !caps.native_lexicographic);
}
