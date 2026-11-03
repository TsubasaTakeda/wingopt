//! IR の表とセクションの対応:`Model` をセクションに分けて符号化する(復号は `decode.rs`)。
//!
//! 列 ID と、列ごとの前処理の選び方はここで決める(設計は `docs/book/src/ir/container.md`)。
//! 関連:`../columnar/mod.rs`(列の符号化)、`../container.rs`(コンテナ)。

mod decode;
mod global;
mod global_json;

pub(crate) use decode::decode;

use wingopt_ir::{Model, Sense, SparseRows, VarId, VarKind};

use crate::columnar::{self, Column};
use crate::{ColumnCodec, EncodingId, FormatError, SectionKind};

use ColumnCodec::{ByteShuffle as Shuffle, DeltaVarint as Delta, Raw, RunLength as Rle};

/// モデルを、書き出すセクションの並び(種別・本体)にする。名前の表が無ければ names は書かない。
pub(crate) fn encode(
    model: &Model,
    encoding: EncodingId,
) -> Result<Vec<(SectionKind, Vec<u8>)>, FormatError> {
    let mut out = Vec::new();
    for kind in SectionKind::ALL {
        if kind == SectionKind::Names && model.names.is_none() {
            continue;
        }
        let body = match encoding {
            EncodingId::Json => encode_json(model, kind)?,
            EncodingId::Columnar => columnar::encode(&columns(model, kind)),
        };
        out.push((kind, body));
    }
    Ok(out)
}

fn encode_json(model: &Model, kind: SectionKind) -> Result<Vec<u8>, FormatError> {
    Ok(match kind {
        SectionKind::Meta => serde_json::to_vec(&model.meta)?,
        SectionKind::Variables => serde_json::to_vec(&model.vars)?,
        SectionKind::Groups => serde_json::to_vec(&model.groups)?,
        SectionKind::Linear => serde_json::to_vec(&model.linear)?,
        SectionKind::Objective => serde_json::to_vec(&model.objective)?,
        SectionKind::Names => serde_json::to_vec(&model.names)?,
        SectionKind::Indicator | SectionKind::Global | SectionKind::Scheduling => {
            global_json::encode_json(model, kind)?
        }
    })
}

fn columns(model: &Model, kind: SectionKind) -> Vec<(u16, Column, ColumnCodec)> {
    let ids = |v: &[VarId]| v.iter().map(|x| x.0).collect();
    let starts = |s: &SparseRows| s.start.iter().map(|&x| x as u64).collect();
    match kind {
        SectionKind::Meta => vec![
            (
                1,
                Column::Str(model.meta.name.iter().cloned().collect()),
                Raw,
            ),
            (2, Column::Str(vec![model.meta.producer.clone()]), Raw),
        ],
        SectionKind::Variables => vec![
            (
                1,
                Column::U8(model.vars.kind.iter().map(|&k| kind_code(k)).collect()),
                Rle,
            ),
            (2, Column::F64(model.vars.lb.clone()), Shuffle),
            (3, Column::F64(model.vars.ub.clone()), Shuffle),
        ],
        SectionKind::Groups => vec![
            (1, Column::Str(model.groups.name.clone()), Raw),
            (
                2,
                Column::U8(model.groups.active.iter().map(|&a| u8::from(a)).collect()),
                Rle,
            ),
        ],
        SectionKind::Linear => {
            let lin = &model.linear;
            vec![
                (1, Column::U64(starts(&lin.rows)), Delta),
                (2, Column::U32(ids(&lin.rows.var)), Delta),
                (3, Column::F64(lin.rows.coef.clone()), Shuffle),
                (4, Column::F64(lin.lower.clone()), Shuffle),
                (5, Column::F64(lin.upper.clone()), Shuffle),
                (6, Column::U32(lin.group.iter().map(|g| g.0).collect()), Rle),
            ]
        }
        SectionKind::Objective => {
            let obj = &model.objective;
            let levels = &obj.levels;
            let mut level_start = vec![0u64];
            level_start.extend(levels.iter().scan(0u64, |n, l| {
                *n += l.weights.len() as u64;
                Some(*n)
            }));
            let weights = levels.iter().flat_map(|l| &l.weights);
            vec![
                (
                    1,
                    Column::U8(vec![u8::from(obj.sense == Sense::Maximize)]),
                    Raw,
                ),
                (2, Column::Str(obj.terms.name.clone()), Raw),
                (3, Column::U64(starts(&obj.terms.rows)), Delta),
                (4, Column::U32(ids(&obj.terms.rows.var)), Delta),
                (5, Column::F64(obj.terms.rows.coef.clone()), Shuffle),
                (6, Column::F64(obj.terms.constant.clone()), Shuffle),
                (7, Column::U64(level_start), Delta),
                (
                    8,
                    Column::U32(weights.clone().map(|(t, _)| t.0).collect()),
                    Raw,
                ),
                (9, Column::F64(weights.map(|&(_, w)| w).collect()), Raw),
            ]
        }
        SectionKind::Names => {
            let names = model.names.clone().unwrap_or_default();
            vec![
                (1, Column::Str(names.var), Raw),
                (2, Column::Str(names.linear), Raw),
            ]
        }
        SectionKind::Indicator | SectionKind::Global | SectionKind::Scheduling => {
            global::columns(model, kind)
        }
    }
}

fn kind_code(kind: VarKind) -> u8 {
    match kind {
        VarKind::Continuous => 0,
        VarKind::Integer => 1,
        VarKind::Binary => 2,
    }
}
