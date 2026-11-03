//! `no_overlap` の伝播子([`NoOverlap`]):区間([`Task`])どうしが重ならない。2 つずつ、取りうる順序から開始を詰める。
//!
//! 区間 a が b より前に置けない(`est_a + ℓ_a > lst_b`)なら b が a より前で、`s_a ≥ est_b + ℓ_b`・`s_b ≤ lst_a − ℓ_b`。
//! どちらの順も置けなければ、両方が存在する限り解は無い。1 回の手間は区間の数 n に対して O(n²)。`cp.no_overlap` が
//! `edge_finding` なら、別の伝播子(`edge_finding.rs`)が区間の集まりと 1 つの区間の順序も詰める。関連:`cumulative.rs`。

use super::Lit;
use crate::domain::{Conflict, Domains};

/// 区間 `[s, s + size)`。`presence` が偽なら制約から外れる。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Task {
    pub(crate) start: usize,
    pub(crate) size: i64,
    pub(crate) presence: Option<Lit>,
}

/// 区間の存在。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Presence {
    Present,
    Absent,
    Unknown,
}

impl Task {
    pub(crate) fn presence(&self, d: &Domains) -> Presence {
        match self.presence {
            None => Presence::Present,
            Some(l) if l.is_true(d) => Presence::Present,
            Some(l) if l.is_false(d) => Presence::Absent,
            Some(_) => Presence::Unknown,
        }
    }

    /// 区間を外す(存在のリテラルを偽にする。常に存在する区間なら解は無い)。
    pub(crate) fn set_absent(&self, d: &mut Domains) -> Result<(), Conflict> {
        match self.presence {
            Some(l) => l.set_false(d),
            None => Err(Conflict),
        }
    }
}

/// 区間どうしが重ならない。
pub(crate) struct NoOverlap {
    pub(crate) tasks: Vec<Task>,
}

impl NoOverlap {
    pub(crate) fn propagate(&self, d: &mut Domains) -> Result<(), Conflict> {
        let tasks: Vec<&Task> = self.tasks.iter().filter(|t| t.size > 0).collect();
        for (i, a) in tasks.iter().enumerate() {
            for b in &tasks[i + 1..] {
                order(a, b, d)?;
            }
        }
        Ok(())
    }
}

/// 2 つの区間の順序から開始を詰める。
fn order(a: &Task, b: &Task, d: &mut Domains) -> Result<(), Conflict> {
    let (pa, pb) = (a.presence(d), b.presence(d));
    if pa == Presence::Absent || pb == Presence::Absent {
        return Ok(());
    }
    let a_first = d.lower(a.start) + a.size <= d.upper(b.start);
    let b_first = d.lower(b.start) + b.size <= d.upper(a.start);
    match (a_first, b_first) {
        (false, false) => match (pa, pb) {
            (Presence::Present, Presence::Present) => Err(Conflict),
            (Presence::Present, _) => b.set_absent(d),
            (_, Presence::Present) => a.set_absent(d),
            _ => Ok(()),
        },
        // 両方が存在するときだけ、順序で開始を詰められる
        (true, false) if pa == Presence::Present && pb == Presence::Present => precede(a, b, d),
        (false, true) if pa == Presence::Present && pb == Presence::Present => precede(b, a, d),
        _ => Ok(()),
    }
}

/// `first` が `second` より前:`s_second ≥ est_first + ℓ_first`、`s_first ≤ lst_second − ℓ_first`。
fn precede(first: &Task, second: &Task, d: &mut Domains) -> Result<(), Conflict> {
    d.set_lower(second.start, d.lower(first.start) + first.size)?;
    d.set_upper(first.start, d.upper(second.start) - first.size)?;
    Ok(())
}
