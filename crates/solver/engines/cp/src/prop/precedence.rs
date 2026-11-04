//! 2 つの区間の順序の伝播子([`Precedence`]、`cp.precedence_branching`):エンジンが足した 0-1 の順序の変数 o と、
//! 常に存在する区間 a・b を結ぶ。o = 0 なら a が先(`s_b ≥ s_a + ℓ_a`)、o = 1 なら b が先(`s_a ≥ s_b + ℓ_b`)。
//!
//! o が決まっていなければ、時間窓から置けない順を見つけて o を決める(a を先に置けないなら o = 1)。探索はこの o を
//! 開始時刻より先に決める(選言型のモデルの順序の変数を、`no_overlap` の中で暗に持つ形)。説明は
//! `docs/book/src/techniques/cp/scheduling.md`。関連:`no_overlap.rs`、`../compile.rs`(作る側)。

use crate::domain::{Conflict, Domains};

use super::no_overlap::Task;

/// 区間 `a`・`b` の順序。`order` は順序の変数(0 なら a が先)。
pub(crate) struct Precedence {
    pub(crate) a: Task,
    pub(crate) b: Task,
    pub(crate) order: usize,
}

impl Precedence {
    pub(crate) fn propagate(&self, d: &mut Domains) -> Result<(), Conflict> {
        let (a, b) = (&self.a, &self.b);
        if !d.is_fixed(self.order) {
            let a_first = d.lower(a.start) + a.size <= d.upper(b.start);
            let b_first = d.lower(b.start) + b.size <= d.upper(a.start);
            match (a_first, b_first) {
                (false, false) => return Err(Conflict),
                (true, false) => {
                    d.fix(self.order, 0)?;
                }
                (false, true) => {
                    d.fix(self.order, 1)?;
                }
                (true, true) => return Ok(()),
            }
        }
        let (first, second) = if d.lower(self.order) == 0 {
            (a, b)
        } else {
            (b, a)
        };
        d.set_lower(second.start, d.lower(first.start) + first.size)?;
        d.set_upper(first.start, d.upper(second.start) - first.size)?;
        Ok(())
    }
}
