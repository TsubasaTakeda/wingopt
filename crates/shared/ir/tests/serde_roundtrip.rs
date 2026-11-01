//! IR の serde 往復(JSON に書いて読むと一致する)のテスト。
//!
//! ±∞ の上下限の列が `"inf"` / `"-inf"` で往復すること、ステータスの名前も確認する。関連:`src/serde_float.rs`。

use wingopt_ir::{
    ConstraintRef, Event, EventKind, LevelResult, Model, Solution, Status, VarKind, VarTable,
    Violation, ViolationKind,
};

#[test]
fn model_roundtrips_through_json_with_infinite_bounds() {
    let mut model = Model::default();
    let x = model
        .vars
        .push(VarKind::Integer, f64::NEG_INFINITY, f64::INFINITY)
        .unwrap();
    let g = model.groups.push("g").unwrap();
    model.groups.active[0] = false;
    model
        .linear
        .push(g, [(x, 2.5)], -1.0, f64::NEG_INFINITY, 4.0)
        .unwrap();

    let json = serde_json::to_string(&model).unwrap();
    assert!(json.contains("\"-inf\""));
    let back: Model = serde_json::from_str(&json).unwrap();
    assert_eq!(back, model);
}

#[test]
fn event_and_violation_roundtrip_through_json() {
    let event = Event {
        elapsed_secs: 0.5,
        work: 42,
        nodes: Some(7),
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
    assert_eq!(serde_json::from_str::<Event>(&json).unwrap(), event);

    let violation = Violation {
        kind: ViolationKind::Constraint {
            constraint: ConstraintRef::linear(2),
        },
        group: None,
        group_active: true,
        amount: 1.0,
    };
    let json = serde_json::to_string(&violation).unwrap();
    assert!(json.contains(r#""kind":"linear""#), "{json}");
    assert_eq!(serde_json::from_str::<Violation>(&json).unwrap(), violation);
}

#[test]
fn unknown_bound_text_is_rejected() {
    let json = r#"{"kind":["continuous"],"lb":["minus"],"ub":[1.0]}"#;
    assert!(serde_json::from_str::<VarTable>(json).is_err());
}

/// ステータスの JSON の値は、CLI・Python(`wingopt.log.Status`)と共有する契約。値は足すだけにする。
#[test]
fn statuses_serialize_to_the_shared_names() {
    let names = [
        (Status::Optimal, "optimal"),
        (Status::OptimalInexact, "optimal_inexact"),
        (Status::Feasible, "feasible"),
        (Status::Infeasible, "infeasible"),
        (Status::Unbounded, "unbounded"),
        (Status::InfeasibleOrUnbounded, "infeasible_or_unbounded"),
        (Status::NotFound, "not_found"),
        (Status::Error, "error"),
    ];
    for (status, name) in names {
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(json, format!("\"{name}\""));
        assert_eq!(serde_json::from_str::<Status>(&json).unwrap(), status);
    }
}
