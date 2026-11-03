//! 線形以外の制約の検証のテスト。制約ごとに、満たす解と破る解(と違反量)を手計算で確かめる。
//!
//! 関連:`src/global.rs`。

use wingopt_ir::{ConstraintKind, Literal, Model, Solution, VarId, VarKind, ViolationKind};
use wingopt_verify::{Tolerances, check};

/// 整数変数 `n` 個(0..=10)と 0-1 変数 1 個(最後)、グループ group。
fn model(n: usize) -> (Model, Vec<VarId>) {
    let mut model = Model::default();
    let mut vars: Vec<_> = (0..n)
        .map(|_| model.vars.push(VarKind::Integer, 0.0, 10.0).unwrap())
        .collect();
    vars.push(model.vars.push(VarKind::Binary, 0.0, 1.0).unwrap());
    model.groups.push("group").unwrap();
    (model, vars)
}

/// 違反が無いこと。
const NONE: [(ConstraintKind, f64); 0] = [];

/// 違反した制約の種類と違反量。
fn violations(model: &Model, values: &[f64]) -> Vec<(ConstraintKind, f64)> {
    let solution = Solution {
        values: values.to_vec(),
    };
    let report = check(model, &solution, &Tolerances::default()).unwrap();
    report
        .violations
        .iter()
        .filter_map(|v| match v.kind {
            ViolationKind::Constraint { constraint } => Some((constraint.kind, v.amount)),
            _ => None,
        })
        .collect()
}

#[test]
fn all_different_counts_repeated_values() {
    let (mut model, v) = model(3);
    let group = model.groups.find("group").unwrap();
    model
        .global
        .all_different
        .push(group, [v[0], v[1], v[2]])
        .unwrap();
    assert_eq!(violations(&model, &[1.0, 2.0, 3.0, 0.0]), NONE);
    let found = violations(&model, &[1.0, 1.0, 1.0, 0.0]);
    assert_eq!(found, [(ConstraintKind::AllDifferent, 2.0)]);
}

#[test]
fn element_and_table_read_rounded_values() {
    let (mut model, v) = model(3);
    let group = model.groups.find("group").unwrap();
    // v2 = [v0, v1][v0]
    model
        .global
        .element
        .push(group, v[0], [v[0], v[1]], v[2])
        .unwrap();
    model
        .global
        .table
        .push(group, [v[0], v[1]], [[1.0, 4.0], [0.0, 3.0]])
        .unwrap();
    assert_eq!(violations(&model, &[1.0, 4.0, 4.0, 0.0]), NONE);
    let found = violations(&model, &[0.0, 4.0, 2.0, 0.0]);
    assert_eq!(
        found,
        [(ConstraintKind::Element, 2.0), (ConstraintKind::Table, 1.0)]
    );
    // 添字が配列の外
    let found = violations(&model, &[5.0, 3.0, 0.0, 0.0]);
    assert_eq!(found[0], (ConstraintKind::Element, 1.0));
}

#[test]
fn clause_and_indicator_follow_literals() {
    let (mut model, v) = model(1);
    let group = model.groups.find("group").unwrap();
    let flag = Literal::positive(v[1]);
    model.global.clause.push(group, [flag]).unwrap();
    // flag なら v0 <= 3
    model
        .global
        .indicator
        .push(group, flag, [(v[0], 1.0)], 0.0, f64::NEG_INFINITY, 3.0)
        .unwrap();
    assert_eq!(violations(&model, &[3.0, 1.0]), NONE);
    assert_eq!(
        violations(&model, &[5.0, 0.0]),
        [(ConstraintKind::Clause, 1.0)]
    );
    assert_eq!(
        violations(&model, &[5.0, 1.0]),
        [(ConstraintKind::Indicator, 2.0)]
    );
}

#[test]
fn scheduling_measures_overlap_and_peak_load() {
    let (mut model, v) = model(3);
    let group = model.groups.find("group").unwrap();
    let present = Some(Literal::positive(v[3]));
    let first = model.intervals.push(v[0], 3.0, None).unwrap();
    let second = model.intervals.push(v[1], 2.0, None).unwrap();
    let third = model.intervals.push(v[2], 4.0, present).unwrap();
    model
        .global
        .no_overlap
        .push(group, [first, second, third])
        .unwrap();
    model
        .global
        .cumulative
        .push(group, [(first, 2.0), (second, 1.0), (third, 2.0)], 3.0)
        .unwrap();
    // [0,3) [3,5) [5,9):重ならない(終了と開始が同じ時刻は重ならない)
    assert_eq!(violations(&model, &[0.0, 3.0, 5.0, 1.0]), NONE);
    // [0,3) [1,3) [2,6):重なりは 2 + 1 + 0、時刻 2 の需要は 5
    let found = violations(&model, &[0.0, 1.0, 2.0, 1.0]);
    assert_eq!(
        found,
        [
            (ConstraintKind::NoOverlap, 3.0),
            (ConstraintKind::Cumulative, 2.0)
        ]
    );
    // third が存在しなければ、[0,3) と [1,3) の重なり 2 と需要 3 だけ
    let found = violations(&model, &[0.0, 1.0, 2.0, 0.0]);
    assert_eq!(found, [(ConstraintKind::NoOverlap, 2.0)]);
}
