//! LP スタブのテスト:ID・パラメータの宣言・「未実装」の結果。
//!
//! 関連:`src/factory.rs`、`src/solver.rs`、`src/params.rs`。

use wingopt_ir::{Model, Status, Termination};
use wingopt_solver_api::{
    NullObserver, ParamRegistry, SolveOptions, SolverFactory, Stability, StopToken,
};
use wingopt_solver_lp::{LpFactory, PARAMS};

#[test]
fn factory_declares_presolve_param() {
    let factory = LpFactory;
    assert_eq!(factory.id(), "wingopt.lp");
    let ids: Vec<_> = factory.params().iter().map(|p| p.id).collect();
    assert_eq!(ids, ["lp.presolve"]);
    assert_eq!(PARAMS[0].stability, Stability::Planned);
    assert!(ParamRegistry::new(factory.params()).is_ok());
}

#[test]
fn solve_returns_not_implemented_error() {
    let mut solver = LpFactory.create(SolveOptions::default()).unwrap();
    let outcome = solver.solve(&Model::default(), &mut NullObserver, &StopToken::default());
    assert_eq!(outcome.status, Status::Error);
    assert_eq!(outcome.termination, Termination::Failed);
    assert!(outcome.reason.unwrap().contains("未実装"));
    assert!(solver.capabilities().continuous);
}

#[test]
fn create_rejects_invalid_options() {
    let options = SolveOptions {
        threads: 0,
        ..SolveOptions::default()
    };
    assert!(LpFactory.create(options).is_err());
}
