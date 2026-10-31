//! 検証器のテスト。手計算できる 2 変数・2 グループのモデルで違反の検出を確かめる。
//!
//! 関連:`src/check.rs`。

use wingopt_ir::{
    Constraint, ConstraintGroup, ConstraintId, GroupId, LinearConstraint, LinearExpr, Model,
    Solution, VarId, VarKind, Variable, ViolationKind,
};
use wingopt_verify::{Tolerances, VerificationReport, VerifyError, check};

/// x ∈ [0, 4](整数)、y ∈ [0, 1]。
/// グループ cap(有効):x + y <= 3。グループ soft(無効):x - y >= 2。
fn model() -> Model {
    let mut m = Model::default();
    m.variables
        .push(Variable::new("x", VarKind::Integer, 0.0, 4.0).unwrap());
    m.variables
        .push(Variable::new("y", VarKind::Continuous, 0.0, 1.0).unwrap());
    for (name, active) in [("cap", true), ("soft", false)] {
        m.groups.push(ConstraintGroup {
            name: name.into(),
            active,
        });
    }
    let sum = LinearExpr::from_terms([(VarId(0), 1.0), (VarId(1), 1.0)], 0.0);
    let diff = LinearExpr::from_terms([(VarId(0), 1.0), (VarId(1), -1.0)], 0.0);
    let cap = LinearConstraint::new(GroupId(0), sum, f64::NEG_INFINITY, 3.0).unwrap();
    let soft = LinearConstraint::new(GroupId(1), diff, 2.0, f64::INFINITY).unwrap();
    m.constraints.push(Constraint::Linear(cap));
    m.constraints.push(Constraint::Linear(soft));
    m
}

fn verify_at(values: Vec<f64>) -> VerificationReport {
    check(&model(), &Solution { values }, &Tolerances::default()).unwrap()
}

#[test]
fn feasible_solution_has_no_violations() {
    // x=2, y=0: cap は 2 <= 3、soft は 2 >= 2
    let report = verify_at(vec![2.0, 0.0]);
    assert_eq!(report.violations, vec![]);
    assert!(report.is_feasible());
    assert!(report.elapsed_secs >= 0.0);
}

#[test]
fn reports_bound_and_integrality_violations() {
    // x=4.5 は上限 4 を 0.5 超え、整数から 0.5 離れる。y=-1 は下限を 1 下回る
    let report = verify_at(vec![4.5, -1.0]);
    let kinds: Vec<_> = report.violations.iter().map(|v| v.kind).collect();
    assert!(kinds.contains(&ViolationKind::UpperBound { var: VarId(0) }));
    assert!(kinds.contains(&ViolationKind::Integrality { var: VarId(0) }));
    assert!(kinds.contains(&ViolationKind::LowerBound { var: VarId(1) }));
    assert!(!report.is_feasible());
}

#[test]
fn inactive_group_violation_is_reported_but_distinguished() {
    // x=1, y=1: cap は 2 <= 3 で満たす。soft は 0 >= 2 に 2 だけ違反(無効グループ)
    let report = verify_at(vec![1.0, 1.0]);
    assert_eq!(report.violations.len(), 1);
    let v = &report.violations[0];
    assert_eq!(
        v.kind,
        ViolationKind::Constraint {
            constraint: ConstraintId(1)
        }
    );
    assert_eq!(v.group, Some(GroupId(1)));
    assert!(!v.group_active);
    assert!((v.amount - 2.0).abs() < 1e-12);
    assert!(report.is_feasible());
}

#[test]
fn active_group_violation_makes_solution_infeasible() {
    // x=3, y=1: cap は 4 <= 3 に 1 だけ違反
    let report = verify_at(vec![3.0, 1.0]);
    assert_eq!(report.violations.len(), 1);
    assert!(report.violations[0].group_active);
    assert!(!report.is_feasible());
}

#[test]
fn length_mismatch_is_an_error() {
    let err = check(
        &model(),
        &Solution { values: vec![1.0] },
        &Tolerances::default(),
    );
    assert_eq!(
        err,
        Err(VerifyError::LengthMismatch {
            variables: 2,
            values: 1
        })
    );
}
