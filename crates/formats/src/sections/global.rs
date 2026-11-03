//! IR スキーマ版 3 で足したセクション(指示制約・大域制約・スケジューリング)の列 ID と、列指向の符号化・復号。
//!
//! 列 ID は表ごとに 10 刻みで分ける(例:大域制約のセクションは `all_different` が 1〜、element が 10〜)。
//! 存在のリテラルが無い区間は、変数の列に `u32::MAX` を書く。関連:`mod.rs`、`decode.rs`(`Columns`)。

use serde::{Deserialize, Serialize};
use wingopt_ir::{
    AllDifferentTable, ClauseTable, CumulativeTable, ElementTable, GlobalConstraints, GroupId,
    IndicatorBlock, IntervalId, IntervalTable, Lists, Literal, Model, NoOverlapTable, TupleTable,
    VarId,
};

use super::decode::Columns;
use crate::columnar::Column;
use crate::{ColumnCodec, FormatError, SectionKind};

use ColumnCodec::{ByteShuffle as Shuffle, DeltaVarint as Delta, Raw, RunLength as Rle};

/// 存在のリテラルが無いことを表す変数の値。
const NO_LITERAL: u32 = u32::MAX;

type Columns3 = Vec<(u16, Column, ColumnCodec)>;

/// 版 3 のセクション `kind` の列。
pub(super) fn columns(model: &Model, kind: SectionKind) -> Columns3 {
    let g = &model.global;
    match kind {
        SectionKind::Indicator => {
            let ind = &g.indicator;
            let mut out = literals(1, &ind.literal);
            out.extend([
                (3, starts(&ind.rows.start), Delta),
                (4, ids(ind.rows.var.iter().map(|v| v.0)), Delta),
                (5, Column::F64(ind.rows.coef.clone()), Shuffle),
                (6, Column::F64(ind.lower.clone()), Shuffle),
                (7, Column::F64(ind.upper.clone()), Shuffle),
                (8, groups(&ind.group), Rle),
            ]);
            out
        }
        SectionKind::Global => {
            let mut out = var_lists(1, &g.all_different.vars);
            out.push((3, groups(&g.all_different.group), Rle));
            let el = &g.element;
            out.push((10, ids(el.index.iter().map(|v| v.0)), Delta));
            out.push((11, ids(el.result.iter().map(|v| v.0)), Delta));
            out.extend(var_lists(12, &el.array));
            out.push((14, groups(&el.group), Rle));
            let tb = &g.table;
            out.extend(var_lists(20, &tb.vars));
            out.push((22, starts(&tb.tuples.start), Delta));
            out.push((23, Column::F64(tb.tuples.items.clone()), Shuffle));
            out.push((24, groups(&tb.group), Rle));
            let cl = &g.clause;
            out.push((30, starts(&cl.literals.start), Delta));
            out.extend(literals(31, &cl.literals.items));
            out.push((33, groups(&cl.group), Rle));
            out
        }
        SectionKind::Scheduling => {
            let iv = &model.intervals;
            let mut out = vec![
                (1, ids(iv.start.iter().map(|v| v.0)), Delta),
                (2, Column::F64(iv.size.clone()), Shuffle),
            ];
            let presence = iv
                .presence
                .iter()
                .map(|p| p.map_or(NO_LITERAL, |l| l.var.0));
            out.push((3, ids(presence), Raw));
            let negated = iv.presence.iter().map(|p| p.is_some_and(|l| l.negated));
            out.push((4, Column::U8(negated.map(u8::from).collect()), Rle));
            let no = &g.no_overlap;
            out.push((10, starts(&no.intervals.start), Delta));
            out.push((11, ids(no.intervals.items.iter().map(|k| k.0)), Delta));
            out.push((12, groups(&no.group), Rle));
            let cu = &g.cumulative;
            out.push((20, starts(&cu.intervals.start), Delta));
            out.push((21, ids(cu.intervals.items.iter().map(|k| k.0)), Delta));
            out.push((22, Column::F64(cu.demand.clone()), Shuffle));
            out.push((23, Column::F64(cu.capacity.clone()), Shuffle));
            out.push((24, groups(&cu.group), Rle));
            out
        }
        _ => Vec::new(),
    }
}

/// 版 3 のセクション `kind` を列から読み、`model` に入れる。
pub(super) fn decode(
    model: &mut Model,
    kind: SectionKind,
    c: &mut Columns,
) -> Result<(), FormatError> {
    let g: &mut GlobalConstraints = &mut model.global;
    match kind {
        SectionKind::Indicator => {
            g.indicator = IndicatorBlock {
                literal: read_literals(c, 1)?,
                rows: c.sparse(3, 4, 5)?,
                lower: c.f64s(6)?,
                upper: c.f64s(7)?,
                group: read_groups(c, 8)?,
            };
        }
        SectionKind::Global => {
            g.all_different = AllDifferentTable {
                vars: read_var_lists(c, 1)?,
                group: read_groups(c, 3)?,
            };
            g.element = ElementTable {
                index: read_vars(c, 10)?,
                result: read_vars(c, 11)?,
                array: read_var_lists(c, 12)?,
                group: read_groups(c, 14)?,
            };
            g.table = TupleTable {
                vars: read_var_lists(c, 20)?,
                tuples: Lists {
                    start: c.usizes(22)?,
                    items: c.f64s(23)?,
                },
                group: read_groups(c, 24)?,
            };
            g.clause = ClauseTable {
                literals: Lists {
                    start: c.usizes(30)?,
                    items: read_literals(c, 31)?,
                },
                group: read_groups(c, 33)?,
            };
        }
        SectionKind::Scheduling => {
            let start = read_vars(c, 1)?;
            let size = c.f64s(2)?;
            let (vars, negated) = (c.u32s(3)?, c.u8s(4)?);
            if vars.len() != negated.len() {
                return Err(c.malformed("区間の存在の列の長さが揃っていません"));
            }
            let presence = vars
                .into_iter()
                .zip(negated)
                .map(|(v, n)| match (v, n) {
                    (NO_LITERAL, 0) => Ok(None),
                    (NO_LITERAL, _) => Err(c.malformed("存在の無い区間に否定の印があります")),
                    (v, n) => literal(c, v, n).map(Some),
                })
                .collect::<Result<_, _>>()?;
            model.intervals = IntervalTable {
                start,
                size,
                presence,
            };
            let g = &mut model.global;
            g.no_overlap = NoOverlapTable {
                intervals: read_interval_lists(c, 10)?,
                group: read_groups(c, 12)?,
            };
            g.cumulative = CumulativeTable {
                intervals: read_interval_lists(c, 20)?,
                demand: c.f64s(22)?,
                capacity: c.f64s(23)?,
                group: read_groups(c, 24)?,
            };
        }
        _ => {}
    }
    Ok(())
}

fn starts(start: &[usize]) -> Column {
    Column::U64(start.iter().map(|&x| x as u64).collect())
}

fn ids(values: impl Iterator<Item = u32>) -> Column {
    Column::U32(values.collect())
}

fn groups(group: &[GroupId]) -> Column {
    ids(group.iter().map(|g| g.0))
}

/// 変数の並び:開始位置(`id`)と変数(`id + 1`)。
fn var_lists(id: u16, lists: &Lists<VarId>) -> Columns3 {
    vec![
        (id, starts(&lists.start), Delta),
        (id + 1, ids(lists.items.iter().map(|v| v.0)), Delta),
    ]
}

/// リテラルの列:変数(`id`)と否定の印(`id + 1`)。
fn literals(id: u16, literals: &[Literal]) -> Columns3 {
    vec![
        (id, ids(literals.iter().map(|l| l.var.0)), Delta),
        (
            id + 1,
            Column::U8(literals.iter().map(|l| u8::from(l.negated)).collect()),
            Rle,
        ),
    ]
}

fn read_vars(c: &mut Columns, id: u16) -> Result<Vec<VarId>, FormatError> {
    Ok(c.u32s(id)?.into_iter().map(VarId).collect())
}

fn read_groups(c: &mut Columns, id: u16) -> Result<Vec<GroupId>, FormatError> {
    Ok(c.u32s(id)?.into_iter().map(GroupId).collect())
}

fn read_var_lists(c: &mut Columns, id: u16) -> Result<Lists<VarId>, FormatError> {
    Ok(Lists {
        start: c.usizes(id)?,
        items: read_vars(c, id + 1)?,
    })
}

fn read_interval_lists(c: &mut Columns, id: u16) -> Result<Lists<IntervalId>, FormatError> {
    Ok(Lists {
        start: c.usizes(id)?,
        items: c.u32s(id + 1)?.into_iter().map(IntervalId).collect(),
    })
}

fn read_literals(c: &mut Columns, id: u16) -> Result<Vec<Literal>, FormatError> {
    let (vars, negated) = (c.u32s(id)?, c.u8s(id + 1)?);
    if vars.len() != negated.len() {
        return Err(c.malformed("リテラルの列の長さが揃っていません"));
    }
    vars.into_iter()
        .zip(negated)
        .map(|(v, n)| literal(c, v, n))
        .collect()
}

fn literal(c: &Columns, var: u32, negated: u8) -> Result<Literal, FormatError> {
    match negated {
        0 | 1 => Ok(Literal {
            var: VarId(var),
            negated: negated == 1,
        }),
        _ => Err(c.malformed(&format!("否定の印が 0 / 1 ではありません: {negated}"))),
    }
}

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
