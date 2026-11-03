//! 節の伝播子([`Clause`]):リテラルのどれか 1 つ以上が真。真になりうるリテラルが 1 つだけなら、それを真にする(単位伝播)。
//!
//! リテラル([`Lit`])は 0-1 変数か、その否定。指示制約と区間の存在でも使う。関連:`indicator.rs`、`no_overlap.rs`。

use crate::domain::{Conflict, Domains};

/// 0-1 変数 `var` が `!negated as i64` のとき真のリテラル。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Lit {
    pub(crate) var: usize,
    pub(crate) negated: bool,
}

impl Lit {
    /// 真にする値。
    fn value(self) -> i64 {
        i64::from(!self.negated)
    }

    /// 真に決まっているか。
    pub(crate) fn is_true(self, d: &Domains) -> bool {
        d.is_fixed(self.var) && d.lower(self.var) == self.value()
    }

    /// 偽に決まっているか。
    pub(crate) fn is_false(self, d: &Domains) -> bool {
        !d.contains(self.var, self.value())
    }

    /// 真にする。
    pub(crate) fn set_true(self, d: &mut Domains) -> Result<(), Conflict> {
        d.fix(self.var, self.value()).map(|_| ())
    }

    /// 偽にする。
    pub(crate) fn set_false(self, d: &mut Domains) -> Result<(), Conflict> {
        d.remove(self.var, self.value()).map(|_| ())
    }
}

/// リテラルのどれか 1 つ以上が真。
pub(crate) struct Clause {
    pub(crate) literals: Vec<Lit>,
}

impl Clause {
    pub(crate) fn propagate(&self, d: &mut Domains) -> Result<(), Conflict> {
        let mut open = None;
        for &l in &self.literals {
            if l.is_true(d) {
                return Ok(());
            }
            if !l.is_false(d) {
                if open.is_some() {
                    // 決まっていないリテラルが 2 つ以上あれば、まだ何も言えない
                    return Ok(());
                }
                open = Some(l);
            }
        }
        match open {
            Some(l) => l.set_true(d),
            None => Err(Conflict),
        }
    }
}
