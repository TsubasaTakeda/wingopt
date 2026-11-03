//! 指示制約の伝播子([`Indicator`]):リテラルが真なら線形の 1 行が成り立つ。
//!
//! リテラルが真に決まれば行を伝播し、行が成り立ちえないと分かればリテラルを偽にする。関連:`linear.rs`、`clause.rs`(`Lit`)。

use super::{Linear, Lit};
use crate::domain::{Conflict, Domains};

/// `literal` が真なら `row` が成り立つ。
pub(crate) struct Indicator {
    pub(crate) literal: Lit,
    pub(crate) row: Linear,
}

impl Indicator {
    pub(crate) fn propagate(&self, d: &mut Domains) -> Result<(), Conflict> {
        if self.literal.is_true(d) {
            return self.row.propagate(d);
        }
        if !self.literal.is_false(d) && self.row.violated(d) {
            return self.literal.set_false(d);
        }
        Ok(())
    }
}
