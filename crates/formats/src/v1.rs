//! 旧版(コンテナ版 1・IR スキーマ版 1)の読み込みと、現在の IR(版 3)の `Model` への変換。書き出しはしない。
//!
//! v1 の IR は制約を 1 本ずつのオブジェクトで持つ JSON で、ここに読み込み専用の型を置く。
//! 変換では定数項を上下限へ移し、各行を正規形にする。関連:`container.rs`、`json.rs`、ADR 0009。

use serde::{Deserialize, Deserializer, de::Error};
use wingopt_ir::{GroupId, Model, NameTable, ObjectiveLevel, Sense, TermId, VarId, VarKind};

use crate::columnar::Reader;
use crate::container::slice;
use crate::{ContainerInfo, FLAG_REQUIRED, FormatError, Header, ReadLimits, SectionEntry, crc32};

/// v1 の IR スキーマ版。
pub(crate) const SCHEMA_V1: u32 = 1;
const HEADER_LEN: u64 = 24;
const ENTRY_LEN: u64 = 24;

#[derive(Deserialize)]
struct ModelV1 {
    variables: Vec<VarV1>,
    groups: Vec<GroupV1>,
    constraints: Vec<ConstraintV1>,
    objective: ObjectiveV1,
}

#[derive(Deserialize)]
struct VarV1 {
    name: String,
    kind: VarKind,
    #[serde(deserialize_with = "bound")]
    lb: f64,
    #[serde(deserialize_with = "bound")]
    ub: f64,
}

#[derive(Deserialize)]
struct GroupV1 {
    name: String,
    active: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum ConstraintV1 {
    Linear(LinearV1),
}

#[derive(Deserialize)]
struct LinearV1 {
    group: u32,
    expr: ExprV1,
    #[serde(deserialize_with = "bound")]
    lower: f64,
    #[serde(deserialize_with = "bound")]
    upper: f64,
}

#[derive(Deserialize)]
struct ExprV1 {
    terms: Vec<(u32, f64)>,
    constant: f64,
}

#[derive(Deserialize)]
struct ObjectiveV1 {
    sense: Sense,
    terms: Vec<TermV1>,
    levels: Vec<LevelV1>,
}

#[derive(Deserialize)]
struct TermV1 {
    name: String,
    expr: ExprV1,
}

#[derive(Deserialize)]
struct LevelV1 {
    weights: Vec<(u32, f64)>,
}

/// v1 の上下限(数値か `"inf"` / `"-inf"`)。
fn bound<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Repr {
        Number(f64),
        Text(String),
    }
    match Repr::deserialize(d)? {
        Repr::Number(v) => Ok(v),
        Repr::Text(s) if s == "inf" => Ok(f64::INFINITY),
        Repr::Text(s) if s == "-inf" => Ok(f64::NEG_INFINITY),
        Repr::Text(s) => Err(D::Error::custom(format!("上下限が不正です: {s}"))),
    }
}

/// v1 のモデル JSON(`schema_version` が 1)を v2 に変換する。検査は呼び出し側で行う。
pub(crate) fn from_json(value: serde_json::Value) -> Result<Model, FormatError> {
    let v1: ModelV1 = serde_json::from_value(value)?;
    let mut model = Model::default();
    "IR スキーマ版 1 から変換".clone_into(&mut model.meta.producer);
    let mut names = Vec::with_capacity(v1.variables.len());
    for var in v1.variables {
        model.vars.push(var.kind, var.lb, var.ub)?;
        names.push(var.name);
    }
    for group in v1.groups {
        let id = model.groups.push(group.name)?;
        model.groups.active[id.index()] = group.active;
    }
    for ConstraintV1::Linear(c) in v1.constraints {
        let terms = c.expr.terms.into_iter().map(|(v, a)| (VarId(v), a));
        let group = GroupId(c.group);
        model
            .linear
            .push(group, terms, c.expr.constant, c.lower, c.upper)?;
    }
    let obj = &mut model.objective;
    obj.sense = v1.objective.sense;
    for term in v1.objective.terms {
        let terms = term.expr.terms.into_iter().map(|(v, a)| (VarId(v), a));
        obj.terms.push(term.name, terms, term.expr.constant)?;
    }
    obj.levels = v1
        .objective
        .levels
        .into_iter()
        .map(|l| ObjectiveLevel {
            weights: l.weights.into_iter().map(|(t, w)| (TermId(t), w)).collect(),
        })
        .collect();
    model.names = Some(NameTable {
        var: names,
        linear: Vec::new(),
    });
    Ok(model)
}

/// コンテナ版 1 のヘッダとセクション表を、v2 の形に写して返す。
pub(crate) fn inspect(bytes: &[u8]) -> Result<ContainerInfo, FormatError> {
    let mut r = Reader::new(slice(bytes, 0, HEADER_LEN, "ヘッダ")?, "ヘッダ");
    r.take(4)?;
    let container_version = r.u16()?;
    r.u16()?;
    let header = Header {
        container_version,
        schema_version: r.u32()?,
        section_count: r.u32()?,
        table_offset: r.u64()?,
        table_checksum: 0,
    };
    let len = u64::from(header.section_count) * ENTRY_LEN;
    let mut r = Reader::new(
        slice(bytes, header.table_offset, len, "セクション表")?,
        "セクション表",
    );
    let mut sections = Vec::new();
    for _ in 0..header.section_count {
        let (kind, encoding, compression, checksum) = (r.u16()?, r.u8()?, r.u8()?, r.u32()?);
        let (offset, size) = (r.u64()?, r.u64()?);
        sections.push(SectionEntry {
            kind,
            encoding,
            compression,
            flags: FLAG_REQUIRED,
            offset,
            stored_size: size,
            raw_size: size,
            checksum,
        });
    }
    Ok(ContainerInfo { header, sections })
}

/// コンテナ版 1(モデル全体の JSON を 1 セクションに持つ)を読み、v2 に変換する。
pub(crate) fn read(bytes: &[u8], limits: ReadLimits) -> Result<Model, FormatError> {
    let info = inspect(bytes)?;
    // v1 の種別 1・符号化 1・圧縮 0 は「モデル全体・JSON・無圧縮」を表す
    let models: Vec<_> = info
        .sections
        .iter()
        .enumerate()
        .filter(|(_, s)| s.kind == 1)
        .collect();
    let [(index, entry)] = models.as_slice() else {
        return Err(FormatError::MissingSection("model(v1)"));
    };
    if (entry.encoding, entry.compression) != (1, 0) {
        return Err(FormatError::UnknownEncoding(entry.encoding));
    }
    limits.check_section("セクション", entry.raw_size)?;
    let payload = slice(bytes, entry.offset, entry.stored_size, "セクション")?;
    if crc32(payload) != entry.checksum {
        return Err(FormatError::ChecksumMismatch { section: *index });
    }
    let value: serde_json::Value = serde_json::from_slice(payload)?;
    let schema = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64);
    if schema != Some(u64::from(SCHEMA_V1)) || info.header.schema_version != SCHEMA_V1 {
        return Err(FormatError::SchemaMismatch {
            header: info.header.schema_version,
            model: schema.and_then(|s| u32::try_from(s).ok()).unwrap_or(0),
        });
    }
    from_json(value)
}
