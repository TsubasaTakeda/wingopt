//! 線形以外の制約を足すメソッドのテスト:補助の変数への書き換え・定数の element の table への書き換え・引数の検査。
//!
//! 関連:`src/global.rs`。

use wingopt_ir::{ConstraintKind, VarId, VarKind};
use wingopt_modeler::{BuildError, LinearExpr, ModelBuilder};

fn var(v: VarId) -> LinearExpr {
    LinearExpr::from_terms([(v, 1.0)], 0.0)
}

#[test]
fn expressions_get_auxiliary_variables() {
    let mut builder = ModelBuilder::new();
    let x = builder.add_var("x", VarKind::Integer, 0.0, 3.0).unwrap();
    let y = builder.add_var("y", VarKind::Integer, 0.0, 3.0).unwrap();
    let group = builder.add_group("group").unwrap();
    // x と y + 1 が異なる:y + 1 は補助の変数 z ∈ [1, 4]、z − y = 1
    let shifted = LinearExpr::from_terms([(y, 1.0)], 1.0);
    let constraint = builder
        .add_all_different(group, &[var(x), shifted])
        .unwrap();
    assert_eq!(constraint.kind, ConstraintKind::AllDifferent);
    let model = builder.build().unwrap();
    assert_eq!(model.vars.len(), 3);
    assert_eq!((model.vars.lb[2], model.vars.ub[2]), (1.0, 4.0));
    assert_eq!(model.global.all_different.vars.get(0), &[x, VarId(2)]);
    assert_eq!((model.linear.lower[0], model.linear.upper[0]), (1.0, 1.0));
}

#[test]
fn constant_element_becomes_a_table() {
    let mut builder = ModelBuilder::new();
    let index = builder
        .add_var("index", VarKind::Integer, 0.0, 2.0)
        .unwrap();
    let group = builder.add_group("group").unwrap();
    let picked = builder
        .add_element_constants(group, &var(index), [5.0, -1.0, 3.0])
        .unwrap();
    let model = builder.build().unwrap();
    assert_eq!(
        (model.vars.lb[picked.index()], model.vars.ub[picked.index()]),
        (-1.0, 5.0)
    );
    assert_eq!(model.global.table.tuple_count(0), 3);
    assert_eq!(model.global.table.vars.get(0), &[index, picked]);
}

#[test]
fn literals_and_continuous_variables_are_checked() {
    let mut builder = ModelBuilder::new();
    let x = builder.add_var("x", VarKind::Integer, 0.0, 3.0).unwrap();
    let real = builder.add_var("c", VarKind::Continuous, 0.0, 3.0).unwrap();
    let flag = builder.add_var("flag", VarKind::Binary, 0.0, 1.0).unwrap();
    let group = builder.add_group("group").unwrap();
    let bad = builder.add_clause(group, &[(&var(x), false)]);
    assert!(matches!(bad, Err(BuildError::InvalidArgument { .. })));
    let bad = builder.add_all_different(group, &[var(real), var(x)]);
    assert!(matches!(bad, Err(BuildError::InvalidArgument { .. })));
    builder.add_clause(group, &[(&var(flag), true)]).unwrap();
    let start = LinearExpr::from_terms([(x, 2.0)], 0.0);
    let task = builder
        .add_interval(group, &start, 2.0, Some((&var(flag), false)))
        .unwrap();
    builder.add_cumulative(group, &[(task, 1.0)], 1.0).unwrap();
    builder.add_no_overlap(group, &[task]).unwrap();
    let model = builder.build().unwrap();
    // 開始 2x は補助の変数 ∈ [0, 6]
    assert_eq!(model.intervals.start[0], VarId(3));
    assert_eq!(model.vars.ub[3], 6.0);
}
