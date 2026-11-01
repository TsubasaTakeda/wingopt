//! ファクトリのテスト:ID・パラメータの宣言・オプションの検証・Capability。
//!
//! 関連:`src/factory.rs`、`src/params.rs`、`src/solver.rs`。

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
            "lp.simplex.pricing",
            "lp.presolve"
        ]
    );
    assert_eq!(PARAMS[0].stability, Stability::Experimental);
    assert_eq!(PARAMS[2].stability, Stability::Experimental);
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
