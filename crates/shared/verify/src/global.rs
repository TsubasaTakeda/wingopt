//! 線形以外の制約(大域制約・論理制約・スケジューリング)の検証。`check.rs` から呼ぶ。
//!
//! 整数の変数の値は丸めて読む(整数性の違反は変数の検査で別に数える)。違反量は「満たしていない量」の目安で、
//! 表は `docs/book/src/ir/overview.md`。関連:`check.rs`。

use std::collections::HashSet;

use wingopt_ir::{ConstraintKind, ConstraintRef, GroupId, IntervalId, Model, VarId, Violation};

use crate::Tolerances;

/// 全ての線形以外の制約を評価し、違反を `out` に足す。
pub(crate) fn check_global(
    model: &Model,
    values: &[f64],
    tol: &Tolerances,
    out: &mut Vec<Violation>,
) {
    let g = &model.global;
    let int = |v: VarId| values[v.index()].round();
    let mut push = |kind, i: usize, group: GroupId, amount: f64| {
        if amount > tol.feasibility {
            out.push(Violation {
                kind: wingopt_ir::ViolationKind::Constraint {
                    constraint: ConstraintRef::new(kind, u32::try_from(i).unwrap_or(u32::MAX)),
                },
                group: Some(group),
                group_active: model.groups.active[group.index()],
                amount,
            });
        }
    };

    for i in 0..g.all_different.len() {
        let vars = g.all_different.vars.get(i);
        // 丸めた値は整数なので、-0 を 0 に揃えればビット列で比べられる
        let distinct: HashSet<u64> = vars.iter().map(|&v| (int(v) + 0.0).to_bits()).collect();
        let amount = count(vars.len() - distinct.len());
        push(
            ConstraintKind::AllDifferent,
            i,
            g.all_different.group[i],
            amount,
        );
    }

    let el = &g.element;
    for i in 0..el.len() {
        let array = el.array.get(i);
        let index = int(el.index[i]) + 0.0;
        let chosen = (0u32..)
            .zip(array)
            .find(|&(p, _)| f64::from(p).total_cmp(&index).is_eq());
        let amount = chosen.map_or(1.0, |(_, &v)| (int(el.result[i]) - int(v)).abs());
        push(ConstraintKind::Element, i, el.group[i], amount);
    }

    let tb = &g.table;
    for i in 0..tb.len() {
        let row: Vec<f64> = tb.vars.get(i).iter().map(|&v| int(v)).collect();
        let found = tb.tuples_of(i).any(|t| t == row.as_slice());
        push(
            ConstraintKind::Table,
            i,
            tb.group[i],
            if found { 0.0 } else { 1.0 },
        );
    }

    let cl = &g.clause;
    for i in 0..cl.len() {
        let satisfied = cl.literals.get(i).iter().any(|l| l.holds(values));
        push(
            ConstraintKind::Clause,
            i,
            cl.group[i],
            if satisfied { 0.0 } else { 1.0 },
        );
    }

    let ind = &g.indicator;
    for i in 0..ind.len() {
        if ind.literal[i].holds(values) {
            let value = ind.rows.evaluate(i, values);
            let amount = (ind.lower[i] - value).max(value - ind.upper[i]);
            push(ConstraintKind::Indicator, i, ind.group[i], amount);
        }
    }

    let no = &g.no_overlap;
    for i in 0..no.len() {
        let tasks = present_tasks(model, values, no.intervals.get(i).iter().map(|&k| (k, 1.0)));
        push(ConstraintKind::NoOverlap, i, no.group[i], overlap(&tasks));
    }

    let cu = &g.cumulative;
    for i in 0..cu.len() {
        let tasks = present_tasks(model, values, cu.tasks(i));
        let amount = peak_load(&tasks) - cu.capacity[i];
        push(ConstraintKind::Cumulative, i, cu.group[i], amount);
    }
}

/// 個数を違反量にする。
fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// 存在して長さが正の区間の `(開始, 終了, 需要)`。
fn present_tasks(
    model: &Model,
    values: &[f64],
    tasks: impl Iterator<Item = (IntervalId, f64)>,
) -> Vec<(f64, f64, f64)> {
    let iv = &model.intervals;
    tasks
        .filter(|&(k, _)| iv.present(k, values) && iv.size[k.index()] > 0.0)
        .map(|(k, d)| {
            let start = values[iv.start[k.index()].index()].round();
            (start, start + iv.size[k.index()], d)
        })
        .collect()
}

/// 区間どうしの重なりの長さの和(開始の順に並べ、それまでの最も遅い終了と比べる)。
fn overlap(tasks: &[(f64, f64, f64)]) -> f64 {
    let mut sorted = tasks.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut latest_end = f64::NEG_INFINITY;
    let mut total = 0.0;
    for &(start, end, _) in &sorted {
        total += (latest_end.min(end) - start).max(0.0);
        latest_end = latest_end.max(end);
    }
    total
}

/// 需要の和の最大(終了を開始より先に処理する。区間は半開区間)。
fn peak_load(tasks: &[(f64, f64, f64)]) -> f64 {
    let mut events: Vec<(f64, f64)> = tasks
        .iter()
        .flat_map(|&(start, end, d)| [(start, d), (end, -d)])
        .collect();
    events.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let (mut load, mut peak) = (0.0, 0.0f64);
    for (_, delta) in events {
        load += delta;
        peak = peak.max(load);
    }
    peak
}
