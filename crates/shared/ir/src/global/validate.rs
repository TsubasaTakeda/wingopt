//! 線形以外の制約と区間の検査(`Model::validate` から呼ぶ):列の長さ・並びの形・参照・変数の種類・定数。
//!
//! 大域制約と区間の変数は整数(`integer` か `binary`)、リテラルの変数は `binary` だけを許す。
//! 関連:`../validate.rs`(本体と共通の補助)、`mod.rs`、`scheduling.rs`。

use super::discrete::check_tuples;
use super::scheduling::check_nonnegative_integer;
use super::{Lists, Literal};
use crate::linear::check_range;
use crate::validate::{check_index, check_rows, same_len};
use crate::{IntervalId, IrError, Model, VarId, VarKind};

/// 区間の表と、線形以外の制約の表を検査する。
pub(crate) fn validate_global(model: &Model) -> Result<(), IrError> {
    let ctx = Context { model };
    let iv = &model.intervals;
    same_len(
        "区間の表",
        &[iv.start.len(), iv.size.len(), iv.presence.len()],
    )?;
    for k in 0..iv.len() {
        ctx.integer_var(|| format!("区間 {k} の開始"), iv.start[k])?;
        check_nonnegative_integer(iv.size[k], || format!("区間 {k} の長さ"))?;
        if let Some(l) = iv.presence[k] {
            ctx.literal(|| format!("区間 {k} の存在"), l)?;
        }
    }

    let g = &model.global;
    for (kind, groups) in g.groups() {
        for (i, group) in groups.iter().enumerate() {
            check_index(
                || format!("{kind:?} {i} のグループ"),
                group.0,
                model.groups.len(),
            )?;
        }
    }

    let ad = &g.all_different;
    ctx.var_lists("all_different", &ad.vars, ad.len())?;

    let el = &g.element;
    same_len("element の表", &[el.len(), el.index.len(), el.result.len()])?;
    ctx.var_lists("element の配列", &el.array, el.len())?;
    for i in 0..el.len() {
        ctx.integer_var(|| format!("element {i} の添字"), el.index[i])?;
        ctx.integer_var(|| format!("element {i} の結果"), el.result[i])?;
    }

    let tb = &g.table;
    ctx.var_lists("table", &tb.vars, tb.len())?;
    lists_shape("table の組", &tb.tuples, tb.len())?;
    for i in 0..tb.len() {
        check_tuples(i, tb.vars.get(i).len(), tb.tuples.get(i))?;
    }

    let cl = &g.clause;
    lists_shape("節", &cl.literals, cl.len())?;
    for (i, &l) in cl.literals.items.iter().enumerate() {
        ctx.literal(|| format!("節のリテラル {i}"), l)?;
    }

    let ind = &g.indicator;
    check_rows("指示制約", &ind.rows, model.vars.len())?;
    same_len(
        "指示制約の表",
        &[
            ind.len(),
            ind.literal.len(),
            ind.rows.len(),
            ind.lower.len(),
            ind.upper.len(),
        ],
    )?;
    for i in 0..ind.len() {
        ctx.literal(|| format!("指示制約 {i} の条件"), ind.literal[i])?;
        check_range(ind.lower[i], ind.upper[i], || format!("指示制約 {i}"))?;
    }

    let no = &g.no_overlap;
    lists_shape("no_overlap", &no.intervals, no.len())?;
    ctx.intervals("no_overlap", &no.intervals.items)?;

    let cu = &g.cumulative;
    lists_shape("cumulative", &cu.intervals, cu.len())?;
    same_len("cumulative の表", &[cu.len(), cu.capacity.len()])?;
    same_len(
        "cumulative の需要",
        &[cu.intervals.items.len(), cu.demand.len()],
    )?;
    ctx.intervals("cumulative", &cu.intervals.items)?;
    for (i, &d) in cu.demand.iter().enumerate() {
        check_nonnegative_integer(d, || format!("cumulative の需要 {i}"))?;
    }
    for (i, &c) in cu.capacity.iter().enumerate() {
        check_nonnegative_integer(c, || format!("cumulative {i} の容量"))?;
    }
    Ok(())
}

/// 並びの数が制約の数と一致し、CSR の形が正しいか。
fn lists_shape<T>(what: &str, lists: &Lists<T>, expected: usize) -> Result<(), IrError> {
    if !lists.well_formed() {
        return Err(IrError::Malformed {
            what: format!("{what}の並びの開始位置が不正です"),
        });
    }
    same_len(&format!("{what}の表"), &[lists.len(), expected])
}

struct Context<'a> {
    model: &'a Model,
}

impl Context<'_> {
    fn var_lists(&self, what: &str, lists: &Lists<VarId>, expected: usize) -> Result<(), IrError> {
        lists_shape(what, lists, expected)?;
        for (i, &v) in lists.items.iter().enumerate() {
            self.integer_var(|| format!("{what}の変数 {i}"), v)?;
        }
        Ok(())
    }

    /// 存在して整数(`integer` か `binary`)の変数か。
    fn integer_var(&self, what: impl Fn() -> String, var: VarId) -> Result<(), IrError> {
        check_index(&what, var.0, self.model.vars.len())?;
        if self.model.vars.kind[var.index()] == VarKind::Continuous {
            return Err(IrError::Malformed {
                what: format!("{} は整数の変数でなければなりません", what()),
            });
        }
        Ok(())
    }

    /// リテラルの変数が存在する 0-1 変数か。
    fn literal(&self, what: impl Fn() -> String, literal: Literal) -> Result<(), IrError> {
        check_index(&what, literal.var.0, self.model.vars.len())?;
        if self.model.vars.kind[literal.var.index()] != VarKind::Binary {
            return Err(IrError::Malformed {
                what: format!("{} のリテラルは 0-1 変数でなければなりません", what()),
            });
        }
        Ok(())
    }

    fn intervals(&self, what: &str, ids: &[IntervalId]) -> Result<(), IrError> {
        for (i, k) in ids.iter().enumerate() {
            check_index(
                || format!("{what}の区間 {i}"),
                k.0,
                self.model.intervals.len(),
            )?;
        }
        Ok(())
    }
}
