//! table の伝播子([`Table`]):値の組が許す組のどれかに一致する。全ての取りうる値に支え(一致しうる組)があるようにする。
//!
//! 今の取りうる値で一致しうる組だけを残し、どの組にも現れない値を外す(一般化弧整合)。1 回の手間は
//! 組の数 × 変数の数。関連:`mod.rs`。

use crate::domain::{Conflict, Domains};

/// `vars` の値の組が `tuples`(行優先で平らに並べた組)のどれかに一致する。
pub(crate) struct Table {
    pub(crate) vars: Vec<usize>,
    pub(crate) tuples: Vec<i64>,
}

impl Table {
    pub(crate) fn propagate(&self, d: &mut Domains) -> Result<(), Conflict> {
        let arity = self.vars.len();
        let mut supported: Vec<Vec<i64>> = vec![Vec::new(); arity];
        for tuple in self.tuples.chunks_exact(arity) {
            let alive = self.vars.iter().zip(tuple).all(|(&v, &x)| d.contains(v, x));
            if alive {
                for (s, &x) in supported.iter_mut().zip(tuple) {
                    s.push(x);
                }
            }
        }
        for (&v, mut values) in self.vars.iter().zip(supported) {
            values.sort_unstable();
            values.dedup();
            let (Some(&lo), Some(&hi)) = (values.first(), values.last()) else {
                return Err(Conflict);
            };
            d.set_lower(v, lo)?;
            d.set_upper(v, hi)?;
            let missing: Vec<i64> = d
                .values(v)
                .filter(|x| values.binary_search(x).is_err())
                .collect();
            for x in missing {
                d.remove(v, x)?;
            }
        }
        Ok(())
    }
}
