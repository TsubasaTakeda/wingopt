//! IR の不変条件(コンストラクタと `Model::validate`)のテスト。
//!
//! 関連:`src/variable.rs`、`src/constraint.rs`、`src/model.rs`。

use wingopt_ir::{
    Constraint, ConstraintGroup, GroupId, IrError, LinearConstraint, LinearExpr, Model,
    ObjectiveLevel, ObjectiveTerm, TermId, VarId, VarKind, Variable, gap,
};

#[test]
fn variable_rejects_invalid_bounds() {
    assert!(Variable::new("x", VarKind::Continuous, 2.0, 1.0).is_err());
    assert!(Variable::new("x", VarKind::Continuous, f64::NAN, 1.0).is_err());
    assert!(Variable::new("x", VarKind::Continuous, f64::INFINITY, f64::INFINITY).is_err());
    assert!(Variable::new("b", VarKind::Binary, 0.0, 2.0).is_err());
    assert!(Variable::new("x", VarKind::Continuous, f64::NEG_INFINITY, f64::INFINITY).is_ok());
}

#[test]
fn constraint_rejects_invalid_bounds_and_coefficients() {
    let expr = LinearExpr::from_terms([(VarId(0), 1.0)], 0.0);
    assert!(LinearConstraint::new(GroupId(0), expr.clone(), 3.0, 1.0).is_err());
    let nan = LinearExpr::from_terms([(VarId(0), f64::NAN)], 0.0);
    assert!(LinearConstraint::new(GroupId(0), nan, 0.0, 1.0).is_err());
    assert!(LinearConstraint::new(GroupId(0), expr, 1.0, 1.0).is_ok());
}

fn small_model() -> Model {
    let mut model = Model::default();
    model
        .variables
        .push(Variable::new("x", VarKind::Continuous, 0.0, 1.0).unwrap());
    model.groups.push(ConstraintGroup {
        name: "g".into(),
        active: true,
    });
    let expr = LinearExpr::from_terms([(VarId(0), 1.0)], 0.0);
    let c = LinearConstraint::new(GroupId(0), expr.clone(), 0.0, 1.0).unwrap();
    model.constraints.push(Constraint::Linear(c));
    model.objective.terms.push(ObjectiveTerm {
        name: "cost".into(),
        expr,
    });
    model.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    model
}

#[test]
fn model_validate_accepts_consistent_model() {
    assert_eq!(small_model().validate(), Ok(()));
}

#[test]
fn model_validate_rejects_dangling_ids() {
    let mut model = small_model();
    model.objective.levels[0].weights[0].0 = TermId(5);
    assert!(matches!(
        model.validate(),
        Err(IrError::UnknownId { index: 5, .. })
    ));
}

#[test]
fn model_validate_rejects_empty_level_and_wrong_schema() {
    let mut model = small_model();
    model.objective.levels[0].weights.clear();
    assert_eq!(model.validate(), Err(IrError::EmptyLevel { level: 0 }));

    let mut model = small_model();
    model.schema_version = 999;
    assert_eq!(
        model.validate(),
        Err(IrError::UnsupportedSchema { found: 999 })
    );
}

#[test]
fn gap_follows_documented_formula() {
    assert_eq!(gap(100.0, 90.0), Some(0.1));
    assert_eq!(gap(-50.0, -50.0), Some(0.0));
    assert_eq!(gap(0.0, 1.0), None);
    assert_eq!(gap(1.0, f64::NEG_INFINITY), None);
}
