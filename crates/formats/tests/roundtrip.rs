//! 往復(書いて読んで一致)と golden ファイル(`tests/golden/v1/`・`v2/`・`v3/`)のテスト。
//!
//! golden ファイルはコンパイル時に `include_bytes!` で読む(このクレートはファイルシステムに触れない)。
//! 関連:`src/container.rs`、`src/sections.rs`、`src/columnar.rs`、`src/v1.rs`、`tests/golden/`。

use wingopt_formats::{
    EncodingId, ReadLimits, SectionKind, WriteOptions, crc32, inspect_native, read_json,
    read_native, write_json, write_native, write_native_with,
};
use wingopt_ir::{Literal, Model, NameTable, ObjectiveLevel, Sense, TermId, VarKind};

/// golden ファイル `small` と同じ内容のモデル(v1 から変換したもの)。
/// x, y ∈ {0,1}、z ∈ [0, ∞)。cap(有効):x + y + z <= 2。pick(無効):x + y = 1。
/// 目的:最大化 [value(3x + 2y + z)] の 1 レベル。
fn small_model() -> Model {
    let mut m = Model::default();
    "IR スキーマ版 1 から変換".clone_into(&mut m.meta.producer);
    let x = m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap();
    let y = m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap();
    let z = m
        .vars
        .push(VarKind::Continuous, 0.0, f64::INFINITY)
        .unwrap();
    let cap = m.groups.push("cap").unwrap();
    let pick = m.groups.push("pick").unwrap();
    m.groups.active[pick.index()] = false;
    let all = [(x, 1.0), (y, 1.0), (z, 1.0)];
    m.linear
        .push(cap, all, 0.0, f64::NEG_INFINITY, 2.0)
        .unwrap();
    m.linear
        .push(pick, [(x, 1.0), (y, 1.0)], 0.0, 1.0, 1.0)
        .unwrap();
    m.objective.sense = Sense::Maximize;
    let value = [(x, 3.0), (y, 2.0), (z, 1.0)];
    m.objective.terms.push("value", value, 0.0).unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m.names = Some(NameTable {
        var: vec!["x".into(), "y".into(), "z".into()],
        linear: Vec::new(),
    });
    m
}

/// 前処理の難所を含むモデル:行の境目で減少する変数 ID、長い同値の連続、±∞、名前なし。
fn tricky_model() -> Model {
    let mut m = Model::default();
    m.meta.name = Some("tricky".into());
    let vars: Vec<_> = (0..50)
        .map(|i| {
            let kind = if i < 40 {
                VarKind::Continuous
            } else {
                VarKind::Integer
            };
            m.vars.push(kind, f64::NEG_INFINITY, f64::from(i)).unwrap()
        })
        .collect();
    let g = m.groups.push("g").unwrap();
    for row in 0..30 {
        let terms = (0u32..5).map(|k| (vars[(row * 7 + k as usize * 11) % 50], f64::from(k) - 2.5));
        m.linear.push(g, terms, 1.0, -1e300, f64::INFINITY).unwrap();
    }
    m.objective
        .terms
        .push("t", [(vars[49], -1.0)], 7.0)
        .unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 2.0)],
    });
    m
}

/// IR スキーマ版 3 の表を全て使うモデル(golden ファイル `v3/cp`)。
/// x, y, z ∈ {0..2}、b ∈ {0,1}、開始 s, t ∈ {0..10}。区間 A = [s, s+3)、B = [t, t+2)(B は b のときだけ存在)。
fn cp_model() -> Model {
    let mut m = Model::default();
    m.meta.name = Some("cp".into());
    let int = |m: &mut Model, ub| m.vars.push(VarKind::Integer, 0.0, ub).unwrap();
    let (x, y, z) = (int(&mut m, 2.0), int(&mut m, 2.0), int(&mut m, 2.0));
    let flag = m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap();
    let (start_a, start_b) = (int(&mut m, 10.0), int(&mut m, 10.0));
    let cp = m.groups.push("cp").unwrap();
    let off = m.groups.push("off").unwrap();
    m.groups.active[off.index()] = false;
    let global = &mut m.global;
    global.all_different.push(cp, [x, y, z]).unwrap();
    global.element.push(off, x, [y, z, y], z).unwrap();
    let tuples = [[0.0, 1.0], [1.0, 2.0], [2.0, 0.0]];
    global.table.push(cp, [x, y], tuples).unwrap();
    let literals = [Literal::positive(flag), Literal::negative(flag)];
    global.clause.push(cp, literals).unwrap();
    let terms = [(start_a, 1.0), (start_b, -1.0)];
    global
        .indicator
        .push(
            cp,
            Literal::negative(flag),
            terms,
            0.0,
            f64::NEG_INFINITY,
            -2.0,
        )
        .unwrap();
    let first = m.intervals.push(start_a, 3.0, None).unwrap();
    let second = m
        .intervals
        .push(start_b, 2.0, Some(Literal::positive(flag)))
        .unwrap();
    m.global.no_overlap.push(cp, [first, second]).unwrap();
    m.global
        .cumulative
        .push(cp, [(first, 2.0), (second, 1.0)], 2.0)
        .unwrap();
    m.objective
        .terms
        .push("end", [(start_a, 1.0), (start_b, 1.0)], 0.0)
        .unwrap();
    m.objective.levels.push(ObjectiveLevel {
        weights: vec![(TermId(0), 1.0)],
    });
    m
}

fn native(model: &Model, encoding: EncodingId) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_native_with(model, &mut bytes, WriteOptions { encoding }).unwrap();
    bytes
}

#[test]
fn native_roundtrip_preserves_model_in_both_encodings() {
    for model in [small_model(), tricky_model(), cp_model(), Model::default()] {
        for encoding in [EncodingId::Columnar, EncodingId::Json] {
            let bytes = native(&model, encoding);
            let back = read_native(bytes.as_slice(), ReadLimits::default()).unwrap();
            assert_eq!(back, model, "{encoding:?}");
        }
    }
}

#[test]
fn json_roundtrip_preserves_model() {
    for model in [small_model(), tricky_model(), cp_model()] {
        let mut text = Vec::new();
        write_json(&model, &mut text).unwrap();
        assert_eq!(
            read_json(text.as_slice(), ReadLimits::default()).unwrap(),
            model
        );
    }
}

#[test]
fn sections_are_aligned_and_names_are_optional() {
    let bytes = native(&tricky_model(), EncodingId::Columnar);
    let info = inspect_native(bytes.as_slice(), ReadLimits::default()).unwrap();
    assert_eq!(info.header.container_version, 2);
    assert_eq!(info.header.schema_version, wingopt_ir::SCHEMA_VERSION);
    // tricky には名前の表が無いので names セクションは書かれない
    let kinds: Vec<_> = info.sections.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, [1, 2, 3, 4, 5, 18, 20, 22]);
    for s in &info.sections {
        assert_eq!(s.offset % 8, 0);
        assert_eq!(s.stored_size, s.raw_size);
        assert!(s.required());
    }
    let with_names = native(&small_model(), EncodingId::Columnar);
    let info = inspect_native(with_names.as_slice(), ReadLimits::default()).unwrap();
    let names = info
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Names as u16)
        .unwrap();
    assert!(!names.required());
}

#[test]
fn encoding_is_deterministic() {
    // 無圧縮の列指向は JSON より小さいとは限らない(実数は常に 8 バイト)。サイズは圧縮方式の選定時に測る
    let model = tricky_model();
    assert_eq!(
        native(&model, EncodingId::Columnar),
        native(&model.clone(), EncodingId::Columnar)
    );
}

#[test]
fn crc32_matches_known_vectors() {
    assert_eq!(crc32(b""), 0);
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
}

#[test]
fn golden_v1_files_are_converted_to_current_model() {
    let limits = ReadLimits::default();
    let from_native = read_native(include_bytes!("golden/v1/small.wopt").as_slice(), limits);
    let from_text = read_json(
        include_bytes!("golden/v1/small.wopt.json").as_slice(),
        limits,
    );
    assert_eq!(from_native.unwrap(), small_model());
    assert_eq!(from_text.unwrap(), small_model());
    let info = inspect_native(include_bytes!("golden/v1/small.wopt").as_slice(), limits).unwrap();
    assert_eq!(info.header.container_version, 1);
}

#[test]
fn golden_v2_files_are_read_as_v3_model() {
    // 版 2 のファイルは、区間と線形以外の制約の表を空にして版 3 として読む
    let limits = ReadLimits::default();
    let golden = include_bytes!("golden/v2/small.wopt");
    assert_eq!(
        read_native(golden.as_slice(), limits).unwrap(),
        small_model()
    );
    let text = include_bytes!("golden/v2/small.wopt.json");
    assert_eq!(read_json(text.as_slice(), limits).unwrap(), small_model());
}

#[test]
fn golden_v3_files_decode_and_match_current_encoder() {
    let limits = ReadLimits::default();
    for (model, golden, text) in [
        (
            small_model(),
            include_bytes!("golden/v3/small.wopt").as_slice(),
            include_bytes!("golden/v3/small.wopt.json").as_slice(),
        ),
        (
            cp_model(),
            include_bytes!("golden/v3/cp.wopt").as_slice(),
            include_bytes!("golden/v3/cp.wopt.json").as_slice(),
        ),
    ] {
        assert_eq!(read_native(golden, limits).unwrap(), model);
        assert_eq!(read_json(text, limits).unwrap(), model);
        // 同じモデルを書き出すと golden と同じバイト列になる(符号化が決定的で、形式が変わっていない)
        let mut bytes = Vec::new();
        write_native(&model, &mut bytes).unwrap();
        assert_eq!(bytes.as_slice(), golden);
    }
}
