//! IR スキーマ版 3 で足したセクション(指示制約・大域制約・スケジューリング)の JSON の符号化と復号。
//!
//! 大域制約のセクションは 4 つの表を、スケジューリングのセクションは区間と 2 つの表を 1 つの JSON にまとめる。
//! 関連:`global.rs`(列指向の側)、`mod.rs`。

use serde::{Deserialize, Serialize};
use wingopt_ir::{
    AllDifferentTable, ClauseTable, CumulativeTable, ElementTable, IntervalTable, Model,
    NoOverlapTable, TupleTable,
};

use crate::{FormatError, SectionKind};

/// JSON の大域制約のセクション。
#[derive(Serialize, Deserialize)]
struct GlobalJson {
    all_different: AllDifferentTable,
    element: ElementTable,
    table: TupleTable,
    clause: ClauseTable,
}

/// JSON のスケジューリングのセクション。
#[derive(Serialize, Deserialize)]
struct SchedulingJson {
    intervals: IntervalTable,
    no_overlap: NoOverlapTable,
    cumulative: CumulativeTable,
}

/// 版 3 のセクション `kind` を JSON で書く。
pub(super) fn encode_json(model: &Model, kind: SectionKind) -> Result<Vec<u8>, FormatError> {
    let g = &model.global;
    Ok(match kind {
        SectionKind::Indicator => serde_json::to_vec(&g.indicator)?,
        SectionKind::Global => serde_json::to_vec(&GlobalJson {
            all_different: g.all_different.clone(),
            element: g.element.clone(),
            table: g.table.clone(),
            clause: g.clause.clone(),
        })?,
        SectionKind::Scheduling => serde_json::to_vec(&SchedulingJson {
            intervals: model.intervals.clone(),
            no_overlap: g.no_overlap.clone(),
            cumulative: g.cumulative.clone(),
        })?,
        _ => Vec::new(),
    })
}

/// 版 3 のセクション `kind` を JSON から読み、`model` に入れる。
pub(super) fn decode_json(
    model: &mut Model,
    kind: SectionKind,
    body: &[u8],
) -> Result<(), FormatError> {
    let g = &mut model.global;
    match kind {
        SectionKind::Indicator => g.indicator = serde_json::from_slice(body)?,
        SectionKind::Global => {
            let s: GlobalJson = serde_json::from_slice(body)?;
            (g.all_different, g.element, g.table, g.clause) =
                (s.all_different, s.element, s.table, s.clause);
        }
        SectionKind::Scheduling => {
            let s: SchedulingJson = serde_json::from_slice(body)?;
            model.intervals = s.intervals;
            (g.no_overlap, g.cumulative) = (s.no_overlap, s.cumulative);
        }
        _ => {}
    }
    Ok(())
}
