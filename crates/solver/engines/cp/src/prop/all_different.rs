//! `all_different` の伝播子([`AllDifferent`]):決まった値を他の変数から外し、Hall 区間で上下限を詰める。
//!
//! Hall 区間 `[a, b]` は、取りうる値がその中に収まる変数がちょうど `b − a + 1` 個ある区間。その値は他の変数が取れない。
//! 収まる変数が多すぎれば解は無い。1 回の手間は変数の数 n に対して O(n² log n)。関連:`mod.rs`。

use crate::domain::{Conflict, Domains};
use crate::tolerance::BITSET_WIDTH;

/// 変数が全て異なる値を取る。
pub(crate) struct AllDifferent {
    pub(crate) vars: Vec<usize>,
}

impl AllDifferent {
    pub(crate) fn propagate(&self, d: &mut Domains) -> Result<(), Conflict> {
        self.remove_fixed(d)?;
        self.hall_intervals(d)
    }

    /// 値が決まった変数の値を、他の変数から外す(外した結果決まった変数も続けて扱う)。
    fn remove_fixed(&self, d: &mut Domains) -> Result<(), Conflict> {
        let mut done = vec![false; self.vars.len()];
        loop {
            let next = (0..self.vars.len()).find(|&i| !done[i] && d.is_fixed(self.vars[i]));
            let Some(i) = next else {
                return Ok(());
            };
            done[i] = true;
            let x = d.lower(self.vars[i]);
            for (j, &w) in self.vars.iter().enumerate() {
                if j != i {
                    if w == self.vars[i] {
                        // 同じ変数が 2 度現れれば、同じ値を取るので満たせない
                        return Err(Conflict);
                    }
                    d.remove(w, x)?;
                }
            }
        }
    }

    /// Hall 区間を探し、その値を区間に収まらない変数から外す。
    fn hall_intervals(&self, d: &mut Domains) -> Result<(), Conflict> {
        let mut lows: Vec<i64> = self.vars.iter().map(|&v| d.lower(v)).collect();
        lows.sort_unstable();
        lows.dedup();
        for a in lows {
            let mut highs: Vec<i64> = self
                .vars
                .iter()
                .filter(|&&v| d.lower(v) >= a)
                .map(|&v| d.upper(v))
                .collect();
            highs.sort_unstable();
            for (k, &b) in highs.iter().enumerate() {
                let inside = i64::try_from(k + 1).unwrap_or(i64::MAX);
                let room = b - a + 1;
                if inside > room {
                    return Err(Conflict);
                }
                if inside == room && (k + 1 == highs.len() || highs[k + 1] > b) {
                    self.exclude(d, a, b)?;
                }
            }
        }
        Ok(())
    }

    /// 区間 `[a, b]` に収まらない変数から、区間の値を外す。
    fn exclude(&self, d: &mut Domains, a: i64, b: i64) -> Result<(), Conflict> {
        for &v in &self.vars {
            let (lo, hi) = (d.lower(v), d.upper(v));
            if lo >= a && hi <= b {
                continue;
            }
            if (a..=b).contains(&lo) {
                d.set_lower(v, b + 1)?;
            } else if (a..=b).contains(&hi) {
                d.set_upper(v, a - 1)?;
            } else if lo < a && hi > b && (b - a) < BITSET_WIDTH.cast_signed() {
                for x in a..=b {
                    d.remove(v, x)?;
                }
            }
        }
        Ok(())
    }
}
