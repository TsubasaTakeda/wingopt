//! IR の serde 往復(JSON に書いて読むと一致する)のテスト。
//!
//! ±∞ の上下限が `"inf"` / `"-inf"` で往復することも確認する。関連:`src/serde_float.rs`。

use wingopt_ir::{
    Constraint, ConstraintGroup, Event, EventKind, GroupId, LevelResult, LinearConstraint,
    LinearExpr, Model, Solution, VarId, VarKind, Variable,
};

#[test]
fn model_roundtrips_through_json_with_infinite_bounds() {
    let mut model = Model::default();
    model
        .variables
        .push(Variable::new("x", VarKind::Integer, f64::NEG_INFINITY, f64::INFINITY).unwrap());
    model.groups.push(ConstraintGroup {
        name: "g".into(),
        active: false,
    });
    let expr = LinearExpr::from_terms([(VarId(0), 2.5)], -1.0);
    let c = LinearConstraint::new(GroupId(0), expr, f64::NEG_INFINITY, 4.0).unwrap();
    model.constraints.push(Constraint::Linear(c));

    let json = serde_json::to_string(&model).unwrap();
    assert!(json.contains("\"-inf\""));
    let back: Model = serde_json::from_str(&json).unwrap();
    assert_eq!(back, model);
}

#[test]
fn event_roundtrips_through_json() {
    let event = Event {
        elapsed_secs: 0.5,
        work: 42,
        kind: EventKind::Incumbent {
            solution: Solution {
                values: vec![1.0, 0.0],
            },
            levels: vec![LevelResult {
                value: Some(3.0),
                bound: None,
            }],
        },
    };
    let json = serde_json::to_string(&event).unwrap();
    let back: Event = serde_json::from_str(&json).unwrap();
    assert_eq!(back, event);
}

#[test]
fn unknown_bound_text_is_rejected() {
    let json = r#"{"name":"x","kind":"continuous","lb":"minus","ub":1.0}"#;
    assert!(serde_json::from_str::<Variable>(json).is_err());
}
