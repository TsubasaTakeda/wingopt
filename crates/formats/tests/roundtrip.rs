//! 往復(書いて読んで一致)と golden ファイル(`tests/golden/v1/`)のテスト。
//!
//! golden ファイルはコンパイル時に `include_bytes!` で読む(このクレートはファイルシステムに触れない)。
//! 関連:`src/container.rs`、`src/json.rs`、`tests/golden/README.md`。

use wingopt_formats::{
    ReadLimits, crc32, inspect_native, read_json, read_native, write_json, write_native,
};
use wingopt_ir::{
    Constraint, ConstraintGroup, GroupId, LinearConstraint, LinearExpr, Model, ObjectiveLevel,
    ObjectiveTerm, Sense, TermId, VarId, VarKind, Variable,
};

/// golden ファイル `small` と同じ内容のモデル。
/// x, y ∈ {0,1}、z ∈ [0, ∞)。cap(有効):x + y + z <= 2。pick(無効):x + y = 1。
/// 目的:最大化 [value(3x + 2y + z)] の 1 レベル。
fn small_model() -> Model {
    let mut m = Model::default();
    m.variables
        .push(Variable::new("x", VarKind::Binary, 0.0, 1.0).unwrap());
    m.variables
        .push(Variable::new("y", VarKind::Binary, 0.0, 1.0).unwrap());
    m.variables
        .push(Variable::new("z", VarKind::Continuous, 0.0, f64::INFINITY).unwrap());
    for (name, active) in [("cap", true), ("pick", false)] {
        m.groups.push(ConstraintGroup {
            name: name.into(),
            active,
        });
    }
    let all = LinearExpr::from_terms([(VarId(0), 1.0), (VarId(1), 1.0), (VarId(2), 1.0)], 0.0);
    let xy = LinearExpr::from_terms([(VarId(0), 1.0), (VarId(1), 1.0)], 0.0);
    let cap = LinearConstraint::new(GroupId(0), all, f64::NEG_INFINITY, 2.0).unwrap();
    let pick = LinearConstraint::new(GroupId(1), xy, 1.0, 1.0).unwrap();
    m.constraints.push(Constraint::Linear(cap));
    m.constraints.push(Constraint::Linear(pick));
    m.objective.sense = Sense::Maximize;
    m.objective.terms.push(ObjectiveTerm {
        name: "value".into(),
        expr: LinearExpr::from_terms([(VarId(0), 3.0), (VarId(1), 2.0), (VarId(2), 1.0)], 0.0),
    });
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

#[test]
fn native_roundtrip_preserves_model() {
    let model = small_model();
    let mut bytes = Vec::new();
    write_native(&model, &mut bytes).unwrap();
    let back = read_native(bytes.as_slice(), ReadLimits::default()).unwrap();
    assert_eq!(back, model);
}

#[test]
fn json_roundtrip_preserves_model() {
    let model = small_model();
    let mut text = Vec::new();
    write_json(&model, &mut text).unwrap();
    let back = read_json(text.as_slice(), ReadLimits::default()).unwrap();
    assert_eq!(back, model);
}

#[test]
fn inspect_reports_header_and_sections() {
    let mut bytes = Vec::new();
    write_native(&small_model(), &mut bytes).unwrap();
    let info = inspect_native(bytes.as_slice(), ReadLimits::default()).unwrap();
    assert_eq!(info.header.schema_version, wingopt_ir::SCHEMA_VERSION);
    assert_eq!(info.sections.len(), 1);
    let section = info.sections[0];
    assert_eq!(section.offset + section.size, bytes.len() as u64);
}

#[test]
fn crc32_matches_known_vectors() {
    assert_eq!(crc32(b""), 0);
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(
        crc32(b"The quick brown fox jumps over the lazy dog"),
        0x414F_A339
    );
}

#[test]
fn golden_v1_files_decode_to_expected_model() {
    let native = include_bytes!("golden/v1/small.wopt");
    let text = include_bytes!("golden/v1/small.wopt.json");
    let from_native = read_native(native.as_slice(), ReadLimits::default()).unwrap();
    let from_text = read_json(text.as_slice(), ReadLimits::default()).unwrap();
    assert_eq!(from_native, small_model());
    assert_eq!(from_text, small_model());
}

#[test]
fn golden_v1_native_matches_current_encoder() {
    // 同じモデルを書き出すと golden と同じバイト列になる(符号化が決定的で、形式が変わっていない)
    let mut bytes = Vec::new();
    write_native(&small_model(), &mut bytes).unwrap();
    assert_eq!(bytes.as_slice(), include_bytes!("golden/v1/small.wopt"));
}
