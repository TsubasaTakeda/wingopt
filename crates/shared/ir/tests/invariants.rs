//! IR の不変条件(表への追加、CSR の正規化、`Model::validate`)と Gap のテスト。
//!
//! 関連:`src/variable.rs`、`src/linear.rs`、`src/validate.rs`。

use wingopt_ir::{
    GroupId, IrError, Model, ObjectiveLevel, SparseRows, TermId, VarId, VarKind, gap,
};

#[test]
fn var_table_rejects_invalid_bounds() {
    let mut model = Model::default();
    let vars = &mut model.vars;
    assert!(vars.push(VarKind::Continuous, 2.0, 1.0).is_err());
    assert!(vars.push(VarKind::Continuous, f64::NAN, 1.0).is_err());
    assert!(
        vars.push(VarKind::Continuous, f64::INFINITY, f64::INFINITY)
            .is_err()
    );
    assert!(vars.push(VarKind::Binary, 0.0, 2.0).is_err());
    assert!(
        vars.push(VarKind::Continuous, f64::NEG_INFINITY, f64::INFINITY)
            .is_ok()
    );
    assert_eq!(vars.len(), 1);
}

#[test]
fn push_row_canonicalizes_terms() {
    // 順不同・重複・打ち消し合う項は、変数順に並べて足し、0 を落とす
    let mut rows = SparseRows::default();
    rows.push_row([
        (VarId(3), 1.0),
        (VarId(1), 2.0),
        (VarId(3), -1.0),
        (VarId(1), 0.5),
    ]);
    rows.push_row([]);
    assert_eq!(rows.row(0), (&[VarId(1)][..], &[2.5][..]));
    assert_eq!(rows.row(1), (&[][..], &[][..]));
    assert_eq!(rows.start, vec![0, 1, 1]);
}

#[test]
fn linear_push_moves_constant_into_bounds() {
    let mut model = Model::default();
    let x = model.vars.push(VarKind::Continuous, 0.0, 1.0).unwrap();
    let g = model.groups.push("g").unwrap();
    // x + 2 <= 5  →  x <= 3
    model
        .linear
        .push(g, [(x, 1.0)], 2.0, f64::NEG_INFINITY, 5.0)
        .unwrap();
    let row = model.linear.row(0);
    assert_eq!((row.lower, row.upper), (f64::NEG_INFINITY, 3.0));
    assert!(model.linear.push(g, [(x, 1.0)], 0.0, 3.0, 1.0).is_err());
    assert!(
        model
            .linear
            .push(g, [(x, f64::NAN)], 0.0, 0.0, 1.0)
            .is_err()
    );
}

fn small_model() -> Model {
    let mut model = Model::default();
    let x = model.vars.push(VarKind::Continuous, 0.0, 1.0).unwrap();
    let g = model.groups.push("g").unwrap();
    model.linear.push(g, [(x, 1.0)], 0.0, 0.0, 1.0).unwrap();
    model.objective.terms.push("cost", [(x, 1.0)], 0.0).unwrap();
    model.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    model
}

#[test]
fn validate_accepts_consistent_model() {
    assert_eq!(small_model().validate(), Ok(()));
}

#[test]
fn validate_rejects_dangling_ids() {
    let mut model = small_model();
    model.objective.levels[0].weights[0].0 = TermId(5);
    assert!(matches!(
        model.validate(),
        Err(IrError::UnknownId { index: 5, .. })
    ));

    let mut model = small_model();
    model.linear.group[0] = GroupId(9);
    assert!(matches!(
        model.validate(),
        Err(IrError::UnknownId { index: 9, .. })
    ));
}

#[test]
fn validate_rejects_malformed_columns() {
    let mut model = small_model();
    model.vars.lb.push(0.0);
    assert!(matches!(model.validate(), Err(IrError::Malformed { .. })));

    let mut model = small_model();
    model.linear.rows.start = vec![0, 2];
    assert!(matches!(model.validate(), Err(IrError::Malformed { .. })));

    // 行の変数が単調増加でない(正規形でない)
    let mut model = small_model();
    model.vars.push(VarKind::Continuous, 0.0, 1.0).unwrap();
    model.linear.rows.var = vec![VarId(1), VarId(0)];
    model.linear.rows.coef = vec![1.0, 1.0];
    model.linear.rows.start = vec![0, 2];
    assert!(matches!(model.validate(), Err(IrError::Malformed { .. })));
}

#[test]
fn validate_rejects_duplicate_names_empty_level_and_schema() {
    let mut model = small_model();
    model.groups.push("g").unwrap();
    assert!(matches!(
        model.validate(),
        Err(IrError::DuplicateName { .. })
    ));

    let mut model = small_model();
    model.objective.levels[0].weights.clear();
    assert_eq!(model.validate(), Err(IrError::EmptyLevel { level: 0 }));

    let mut model = small_model();
    model.schema_version = 1;
    assert_eq!(
        model.validate(),
        Err(IrError::UnsupportedSchema { found: 1 })
    );
}

#[test]
fn names_are_optional_but_must_match_lengths() {
    let mut model = small_model();
    model.names = Some(wingopt_ir::NameTable {
        var: vec!["x".into()],
        linear: Vec::new(),
    });
    assert_eq!(model.validate(), Ok(()));
    model.names.as_mut().unwrap().linear = vec!["a".into(), "b".into()];
    assert!(matches!(model.validate(), Err(IrError::Malformed { .. })));
}

#[test]
fn gap_follows_documented_formula() {
    assert_eq!(gap(100.0, 90.0), Some(0.1));
    assert_eq!(gap(-50.0, -50.0), Some(0.0));
    assert_eq!(gap(0.0, 1.0), None);
    assert_eq!(gap(1.0, f64::NEG_INFINITY), None);
}
