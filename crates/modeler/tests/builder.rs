//! `ModelBuilder` のテスト:小さなモデルの構築と、名前・レベルのエラー。
//!
//! 関連:`src/builder.rs`。

use wingopt_ir::{IrError, Sense, TermId, VarId, VarKind};
use wingopt_modeler::{BuildError, LinearExpr, ModelBuilder};

fn expr(terms: &[(VarId, f64)]) -> LinearExpr {
    LinearExpr::from_terms(terms.iter().copied(), 0.0)
}

#[test]
fn builds_small_lexicographic_model() {
    let mut b = ModelBuilder::new();
    let x = b.add_var("x", VarKind::Integer, 0.0, 5.0).unwrap();
    let y = b.add_var("y", VarKind::Continuous, 0.0, 1.0).unwrap();
    let cap = b.add_group("cap").unwrap();
    b.add_linear(cap, &expr(&[(x, 1.0), (y, 1.0)]), f64::NEG_INFINITY, 4.0)
        .unwrap();
    b.add_term("cost", &expr(&[(x, 2.0)])).unwrap();
    b.add_term("risk", &expr(&[(y, 1.0)])).unwrap();
    b.add_level([("cost", 1.0)]);
    b.add_level([("risk", 1.0), ("cost", 0.1)]);
    b.set_sense(Sense::Maximize);
    b.set_group_active("cap", false).unwrap();

    let model = b.build().unwrap();
    assert_eq!(model.vars.len(), 2);
    assert_eq!(model.linear.len(), 1);
    assert_eq!(model.names.as_ref().unwrap().var, ["x", "y"]);
    assert!(!model.groups.active[0]);
    assert_eq!(model.objective.sense, Sense::Maximize);
    assert_eq!(
        model.objective.levels[1].weights,
        vec![(TermId(1), 1.0), (TermId(0), 0.1)]
    );
}

#[test]
fn duplicate_names_are_rejected() {
    let mut b = ModelBuilder::new();
    b.add_var("x", VarKind::Continuous, 0.0, 1.0).unwrap();
    b.add_var("x", VarKind::Continuous, 0.0, 1.0).unwrap();
    assert_eq!(
        b.build(),
        Err(BuildError::DuplicateName {
            what: "変数",
            name: "x".into()
        })
    );

    let mut b = ModelBuilder::new();
    b.add_group("g").unwrap();
    b.add_group("g").unwrap();
    assert!(matches!(
        b.build(),
        Err(BuildError::Ir(IrError::DuplicateName {
            what: "制約グループ",
            ..
        }))
    ));
}

#[test]
fn unknown_term_name_in_level_is_rejected() {
    let mut b = ModelBuilder::new();
    b.add_level([("missing", 1.0)]);
    assert_eq!(
        b.build(),
        Err(BuildError::UnknownName {
            what: "目的項",
            name: "missing".into()
        })
    );
}

#[test]
fn empty_level_is_rejected() {
    let mut b = ModelBuilder::new();
    b.add_level(Vec::<(&str, f64)>::new());
    assert_eq!(b.build(), Err(BuildError::EmptyLevel { level: 0 }));
}

#[test]
fn unknown_group_and_invalid_bounds_are_rejected() {
    let mut b = ModelBuilder::new();
    assert!(matches!(
        b.set_group_active("nope", true),
        Err(BuildError::UnknownName { .. })
    ));
    assert!(matches!(
        b.add_var("x", VarKind::Continuous, 1.0, 0.0),
        Err(BuildError::Ir(_))
    ));
}
