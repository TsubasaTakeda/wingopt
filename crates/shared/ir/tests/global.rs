//! 線形以外の制約と区間の表(IR スキーマ版 3)の追加と `Model::validate` の検査のテスト。
//!
//! 関連:`src/discrete.rs`、`src/logic.rs`、`src/scheduling.rs`、`src/validate_global.rs`。

use wingopt_ir::{ConstraintKind, IrError, Literal, Model, VarId, VarKind};

/// x, y ∈ {0..3}(整数)、flag ∈ {0,1}、real ∈ [0, 1](連続)、グループ group。
fn base() -> (Model, [VarId; 4]) {
    let mut model = Model::default();
    let x = model.vars.push(VarKind::Integer, 0.0, 3.0).unwrap();
    let y = model.vars.push(VarKind::Integer, 0.0, 3.0).unwrap();
    let flag = model.vars.push(VarKind::Binary, 0.0, 1.0).unwrap();
    let real = model.vars.push(VarKind::Continuous, 0.0, 1.0).unwrap();
    model.groups.push("group").unwrap();
    (model, [x, y, flag, real])
}

fn malformed(model: &Model) -> bool {
    matches!(model.validate(), Err(IrError::Malformed { .. }))
}

#[test]
fn valid_tables_pass_and_kinds_are_listed() {
    let (mut model, [x, y, flag, _]) = base();
    let group = model.groups.find("group").unwrap();
    model.global.all_different.push(group, [x, y]).unwrap();
    model
        .global
        .clause
        .push(group, [Literal::negative(flag)])
        .unwrap();
    let task = model
        .intervals
        .push(x, 2.0, Some(Literal::positive(flag)))
        .unwrap();
    model
        .global
        .cumulative
        .push(group, [(task, 1.0)], 1.0)
        .unwrap();
    assert!(model.validate().is_ok());
    assert_eq!(
        model.global.kinds(),
        [
            ConstraintKind::AllDifferent,
            ConstraintKind::Clause,
            ConstraintKind::Cumulative
        ]
    );
    assert!(Model::default().global.is_empty());
}

#[test]
fn global_constraints_need_integer_variables_and_binary_literals() {
    let (mut model, [x, _, _, real]) = base();
    let group = model.groups.find("group").unwrap();
    model.global.all_different.push(group, [x, real]).unwrap();
    assert!(malformed(&model));

    let (mut model, [x, ..]) = base();
    model
        .global
        .clause
        .push(group, [Literal::positive(x)])
        .unwrap();
    assert!(malformed(&model));

    let (mut model, [_, _, _, real]) = base();
    model.intervals.push(real, 1.0, None).unwrap();
    assert!(malformed(&model));
}

#[test]
fn references_out_of_range_are_rejected() {
    let (mut model, [x, y, ..]) = base();
    let group = model.groups.find("group").unwrap();
    model.global.element.push(group, x, [VarId(9)], y).unwrap();
    assert!(matches!(model.validate(), Err(IrError::UnknownId { .. })));

    let (mut model, [x, ..]) = base();
    let task = model.intervals.push(x, 1.0, None).unwrap();
    model
        .global
        .no_overlap
        .push(group, [task, wingopt_ir::IntervalId(5)])
        .unwrap();
    assert!(matches!(model.validate(), Err(IrError::UnknownId { .. })));

    let (mut model, [x, y, ..]) = base();
    model
        .global
        .all_different
        .push(wingopt_ir::GroupId(3), [x, y])
        .unwrap();
    assert!(matches!(model.validate(), Err(IrError::UnknownId { .. })));
}

#[test]
fn constants_must_be_nonnegative_integers() {
    let (mut model, [x, y, ..]) = base();
    let group = model.groups.find("group").unwrap();
    assert!(model.intervals.push(x, 1.5, None).is_err());
    let task = model.intervals.push(x, 1.0, None).unwrap();
    assert!(
        model
            .global
            .cumulative
            .push(group, [(task, -1.0)], 1.0)
            .is_err()
    );
    assert!(
        model
            .global
            .cumulative
            .push(group, [(task, 1.0)], 0.5)
            .is_err()
    );
    assert!(
        model
            .global
            .table
            .push(group, [x, y], [[0.0, 0.5]])
            .is_err()
    );
    assert!(model.global.table.push(group, [x, y], [vec![0.0]]).is_err());
    assert!(
        model
            .global
            .table
            .push(group, Vec::<VarId>::new(), Vec::<Vec<f64>>::new())
            .is_err()
    );
    assert_eq!(model.global.table.len(), 0);
}

#[test]
fn indicator_moves_constant_to_bounds() {
    let (mut model, [x, y, flag, _]) = base();
    let group = model.groups.find("group").unwrap();
    let lit = Literal::positive(flag);
    model
        .global
        .indicator
        .push(
            group,
            lit,
            [(x, 1.0), (y, 1.0)],
            1.0,
            f64::NEG_INFINITY,
            3.0,
        )
        .unwrap();
    assert_eq!(model.global.indicator.upper, [2.0]);
    assert!(!lit.holds(&[0.0, 0.0, 0.0, 0.0]));
    assert!((!lit).holds(&[0.0, 0.0, 0.0, 0.0]));
    assert!(model.validate().is_ok());
}
