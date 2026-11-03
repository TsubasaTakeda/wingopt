//! element の伝播子([`Element`]):`result = array[index]`。
//!
//! 結果の取りうる範囲と交わらない要素の添字を外し、結果を残った要素の範囲の和に詰める。添字が決まれば、
//! その要素と結果の上下限を互いに揃える。関連:`mod.rs`。

use crate::domain::{Conflict, Domains};

/// `result = array[index]`(添字は 0 始まり)。
pub(crate) struct Element {
    pub(crate) index: usize,
    pub(crate) array: Vec<usize>,
    pub(crate) result: usize,
}

impl Element {
    pub(crate) fn propagate(&self, d: &mut Domains) -> Result<(), Conflict> {
        let len = i64::try_from(self.array.len()).unwrap_or(i64::MAX);
        d.set_lower(self.index, 0)?;
        d.set_upper(self.index, len - 1)?;
        let (r_lo, r_hi) = (d.lower(self.result), d.upper(self.result));
        let candidates: Vec<i64> = d.values(self.index).collect();
        let (mut lo, mut hi) = (i64::MAX, i64::MIN);
        for k in candidates {
            let v = self.array[usize::try_from(k).unwrap_or(0)];
            if d.upper(v) < r_lo || d.lower(v) > r_hi {
                d.remove(self.index, k)?;
            } else {
                lo = lo.min(d.lower(v));
                hi = hi.max(d.upper(v));
            }
        }
        if lo > hi {
            return Err(Conflict);
        }
        d.set_lower(self.result, lo)?;
        d.set_upper(self.result, hi)?;
        if d.is_fixed(self.index) {
            let k = usize::try_from(d.lower(self.index)).unwrap_or(0);
            let v = self.array[k];
            d.set_lower(v, d.lower(self.result))?;
            d.set_upper(v, d.upper(self.result))?;
            d.set_lower(self.result, d.lower(v))?;
            d.set_upper(self.result, d.upper(v))?;
        }
        Ok(())
    }
}
