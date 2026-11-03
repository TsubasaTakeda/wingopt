//! セクションの復号:符号化(JSON・列指向)ごとに表を読み、`Model` を組み立て直す。
//!
//! IR スキーマ版 2 のファイルは、版 3 で足した表を空にして読む。列は型・有無・余りを検査し、変数種別や
//! 真偽値の未知の値はエラーにする。検査の残り(参照・正規形)は呼び出し側の `Model::validate` が行う。関連:`mod.rs`(列 ID の定義側)、`../columnar/mod.rs`。

use std::collections::BTreeMap;

use wingopt_ir::{
    GroupId, GroupTable, LinearBlock, Meta, Model, NameTable, Objective, ObjectiveLevel,
    SCHEMA_VERSION, Sense, SparseRows, TermId, TermTable, VarId, VarKind, VarTable,
};

use super::{global, global_json};
use crate::columnar::{self, Column};
use crate::{EncodingId, FormatError, ReadLimits, SectionKind};

/// IR スキーマ版 2(版 3 の表を持たない)。
const V2: u32 = 2;

/// 復号済みのセクション(種別 → 符号化と本体)からモデルを組み立てる。検査は呼び出し側で行う。
pub(crate) fn decode(
    schema_version: u32,
    sections: &BTreeMap<SectionKind, (EncodingId, &[u8])>,
    limits: ReadLimits,
) -> Result<Model, FormatError> {
    let get = |kind: SectionKind| {
        sections
            .get(&kind)
            .ok_or(FormatError::MissingSection(kind.name()))
    };
    // IR スキーマ版 2 のファイルには版 3 の表が無いので、空の表として読み、版を 3 に上げる
    let v2 = schema_version == V2;
    let mut model = Model {
        schema_version: if v2 { SCHEMA_VERSION } else { schema_version },
        ..Model::default()
    };
    for kind in SectionKind::ALL {
        let optional = kind == SectionKind::Names || (v2 && SectionKind::SINCE_V3.contains(&kind));
        let (encoding, body) = match (optional, get(kind)) {
            (true, Err(_)) => continue,
            (_, found) => *found?,
        };
        match encoding {
            EncodingId::Json => decode_json(&mut model, kind, body)?,
            EncodingId::Columnar => {
                let mut cols = Columns {
                    section: kind.name(),
                    map: columnar::decode(body, limits)?,
                };
                decode_columns(&mut model, kind, &mut cols)?;
            }
        }
    }
    Ok(model)
}

fn decode_json(model: &mut Model, kind: SectionKind, body: &[u8]) -> Result<(), FormatError> {
    match kind {
        SectionKind::Meta => model.meta = serde_json::from_slice(body)?,
        SectionKind::Variables => model.vars = serde_json::from_slice(body)?,
        SectionKind::Groups => model.groups = serde_json::from_slice(body)?,
        SectionKind::Linear => model.linear = serde_json::from_slice(body)?,
        SectionKind::Objective => model.objective = serde_json::from_slice(body)?,
        SectionKind::Names => model.names = serde_json::from_slice(body)?,
        SectionKind::Indicator | SectionKind::Global | SectionKind::Scheduling => {
            global_json::decode_json(model, kind, body)?;
        }
    }
    Ok(())
}

fn decode_columns(
    model: &mut Model,
    kind: SectionKind,
    c: &mut Columns,
) -> Result<(), FormatError> {
    match kind {
        SectionKind::Meta => {
            let mut name = c.strs(1)?;
            let producer = c.strs(2)?;
            model.meta = Meta {
                name: name.pop(),
                producer: producer.into_iter().next().unwrap_or_default(),
            };
        }
        SectionKind::Variables => {
            let kind = c
                .u8s(1)?
                .into_iter()
                .map(|k| kind_from(k, c.section))
                .collect::<Result<_, _>>()?;
            model.vars = VarTable {
                kind,
                lb: c.f64s(2)?,
                ub: c.f64s(3)?,
            };
        }
        SectionKind::Groups => {
            let active = c
                .u8s(2)?
                .into_iter()
                .map(|a| bool_from(a, c.section))
                .collect::<Result<_, _>>()?;
            model.groups = GroupTable {
                name: c.strs(1)?,
                active,
            };
        }
        SectionKind::Linear => {
            let rows = c.sparse(1, 2, 3)?;
            let group = c.u32s(6)?.into_iter().map(GroupId).collect();
            model.linear = LinearBlock {
                rows,
                lower: c.f64s(4)?,
                upper: c.f64s(5)?,
                group,
            };
        }
        SectionKind::Objective => {
            let sense = match c.u8s(1)?.as_slice() {
                [0] => Sense::Minimize,
                [1] => Sense::Maximize,
                _ => return Err(c.malformed("目的の向きが不正です")),
            };
            let terms = TermTable {
                name: c.strs(2)?,
                rows: c.sparse(3, 4, 5)?,
                constant: c.f64s(6)?,
            };
            let starts = c.usizes(7)?;
            let (term, weight) = (c.u32s(8)?, c.f64s(9)?);
            if starts.first() != Some(&0)
                || starts.last() != Some(&term.len())
                || term.len() != weight.len()
            {
                return Err(c.malformed("レベルの開始位置が不正です"));
            }
            let mut levels = Vec::with_capacity(starts.len().saturating_sub(1));
            for w in starts.windows(2) {
                let range = w[0]..w[1];
                let pairs = term.get(range.clone()).zip(weight.get(range));
                let (ts, ws) =
                    pairs.ok_or_else(|| c.malformed("レベルの開始位置が減少しています"))?;
                levels.push(ObjectiveLevel {
                    weights: ts
                        .iter()
                        .map(|&t| TermId(t))
                        .zip(ws.iter().copied())
                        .collect(),
                });
            }
            model.objective = Objective {
                sense,
                terms,
                levels,
            };
        }
        SectionKind::Names => {
            model.names = Some(NameTable {
                var: c.strs(1)?,
                linear: c.strs(2)?,
            });
        }
        SectionKind::Indicator | SectionKind::Global | SectionKind::Scheduling => {
            global::decode(model, kind, c)?;
        }
    }
    c.finish()
}

/// 復号した列の取り出し役。型が違う・足りない・余る列はエラーにする。
pub(super) struct Columns {
    section: &'static str,
    map: BTreeMap<u16, Column>,
}

impl Columns {
    pub(super) fn malformed(&self, reason: &str) -> FormatError {
        FormatError::Malformed {
            section: self.section,
            reason: reason.to_owned(),
        }
    }

    fn take(&mut self, id: u16) -> Result<Column, FormatError> {
        self.map
            .remove(&id)
            .ok_or_else(|| self.malformed(&format!("列 {id} がありません")))
    }

    pub(super) fn u8s(&mut self, id: u16) -> Result<Vec<u8>, FormatError> {
        match self.take(id)? {
            Column::U8(v) => Ok(v),
            _ => Err(self.malformed(&format!("列 {id} の型が違います"))),
        }
    }

    pub(super) fn u32s(&mut self, id: u16) -> Result<Vec<u32>, FormatError> {
        match self.take(id)? {
            Column::U32(v) => Ok(v),
            _ => Err(self.malformed(&format!("列 {id} の型が違います"))),
        }
    }

    pub(super) fn usizes(&mut self, id: u16) -> Result<Vec<usize>, FormatError> {
        let Column::U64(values) = self.take(id)? else {
            return Err(self.malformed(&format!("列 {id} の型が違います")));
        };
        let converted = values
            .into_iter()
            .map(usize::try_from)
            .collect::<Result<_, _>>();
        converted.map_err(|_| self.malformed("開始位置がこの環境の usize に収まりません"))
    }

    pub(super) fn f64s(&mut self, id: u16) -> Result<Vec<f64>, FormatError> {
        match self.take(id)? {
            Column::F64(v) => Ok(v),
            _ => Err(self.malformed(&format!("列 {id} の型が違います"))),
        }
    }

    fn strs(&mut self, id: u16) -> Result<Vec<String>, FormatError> {
        match self.take(id)? {
            Column::Str(v) => Ok(v),
            _ => Err(self.malformed(&format!("列 {id} の型が違います"))),
        }
    }

    pub(super) fn sparse(
        &mut self,
        start: u16,
        var: u16,
        coef: u16,
    ) -> Result<SparseRows, FormatError> {
        Ok(SparseRows {
            start: self.usizes(start)?,
            var: self.u32s(var)?.into_iter().map(VarId).collect(),
            coef: self.f64s(coef)?,
        })
    }

    fn finish(&self) -> Result<(), FormatError> {
        match self.map.keys().next() {
            Some(id) => Err(self.malformed(&format!("未知の列 {id} があります"))),
            None => Ok(()),
        }
    }
}

fn kind_from(code: u8, section: &'static str) -> Result<VarKind, FormatError> {
    match code {
        0 => Ok(VarKind::Continuous),
        1 => Ok(VarKind::Integer),
        2 => Ok(VarKind::Binary),
        _ => Err(FormatError::Malformed {
            section,
            reason: format!("未知の変数種別 {code}"),
        }),
    }
}

fn bool_from(code: u8, section: &'static str) -> Result<bool, FormatError> {
    match code {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(FormatError::Malformed {
            section,
            reason: format!("真偽値が 0 / 1 ではありません: {code}"),
        }),
    }
}
