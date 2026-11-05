//! 伝播子([`Propagator`]):制約 1 本ぶんの、取りうる値を狭める規則。種類ごとの実装を `match` で呼び分ける。
//!
//! 伝播子は状態を持たず(探索で戻す必要が無い)、取りうる値の集合だけを読み書きする。
//! 数式は `docs/book/src/techniques/cp/propagation.md`。関連:`../engine.rs`(呼び出しの順)、`../compile.rs`(作る側)。

mod all_different;
mod budget;
mod clause;
mod cumulative;
mod edge_finding;
mod element;
mod indicator;
mod linear;
mod no_overlap;
mod precedence;
mod table;

pub(crate) use all_different::AllDifferent;
pub(crate) use budget::{Budget, Groups};
pub(crate) use clause::{Clause, Lit};
pub(crate) use cumulative::Cumulative;
pub(crate) use edge_finding::EdgeFinding;
pub(crate) use element::Element;
pub(crate) use indicator::Indicator;
pub(crate) use linear::Linear;
pub(crate) use no_overlap::{NoOverlap, Task};
pub(crate) use precedence::Precedence;
pub(crate) use table::Table;

use crate::domain::{Conflict, Domains};

/// 伝播子の種類。
pub(crate) enum Propagator {
    Linear(Linear),
    AllDifferent(AllDifferent),
    Element(Element),
    Table(Table),
    Clause(Clause),
    Indicator(Indicator),
    NoOverlap(NoOverlap),
    EdgeFinding(EdgeFinding),
    Precedence(Precedence),
    Cumulative(Cumulative),
    Budget(Budget),
}

impl Propagator {
    /// 見張る変数(取りうる値が変わったら呼び直す)。
    pub(crate) fn vars(&self) -> Vec<usize> {
        match self {
            Self::Linear(p) => p.terms.iter().map(|&(v, _)| v).collect(),
            Self::AllDifferent(p) => p.vars.clone(),
            Self::Element(p) => {
                let mut vars = vec![p.index, p.result];
                vars.extend(&p.array);
                vars
            }
            Self::Table(p) => p.vars.clone(),
            Self::Clause(p) => p.literals.iter().map(|l| l.var).collect(),
            Self::Indicator(p) => {
                let mut vars = vec![p.literal.var];
                vars.extend(p.row.terms.iter().map(|&(v, _)| v));
                vars
            }
            Self::NoOverlap(p) => task_vars(&p.tasks),
            Self::EdgeFinding(p) => task_vars(&p.tasks),
            Self::Precedence(p) => vec![p.a.start, p.b.start, p.order],
            Self::Cumulative(p) => task_vars(&p.tasks),
            Self::Budget(p) => p.vars(),
        }
    }

    /// 安い伝播子が不動点に達してから呼ぶ(手間の大きい伝播子)か。
    pub(crate) fn deferred(&self) -> bool {
        matches!(self, Self::EdgeFinding(_))
    }

    /// 取りうる値を狭める。解が無いと分かれば `Conflict`(`&mut` は伝播子が作業用の領域を使い回すため)。
    pub(crate) fn propagate(&mut self, d: &mut Domains) -> Result<(), Conflict> {
        match self {
            Self::Linear(p) => p.propagate(d),
            Self::AllDifferent(p) => p.propagate(d),
            Self::Element(p) => p.propagate(d),
            Self::Table(p) => p.propagate(d),
            Self::Clause(p) => p.propagate(d),
            Self::Indicator(p) => p.propagate(d),
            Self::NoOverlap(p) => p.propagate(d),
            Self::EdgeFinding(p) => p.propagate(d),
            Self::Precedence(p) => p.propagate(d),
            Self::Cumulative(p) => p.propagate(d),
            Self::Budget(p) => p.propagate(d),
        }
    }
}

fn task_vars(tasks: &[Task]) -> Vec<usize> {
    let mut vars: Vec<usize> = tasks.iter().map(|t| t.start).collect();
    vars.extend(tasks.iter().filter_map(|t| t.presence.map(|l| l.var)));
    vars
}
