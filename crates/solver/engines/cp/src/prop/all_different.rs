//! `all_different` の伝播子([`AllDifferent`]):決まった値を他の変数から外し、Hall 区間で上下限を詰める。
//!
//! 決まった値を外すのは、前の呼び出しのあとに新しく決まった変数の分だけ(外したときの段が残っていれば、外した結果も
//! 残っている)。Hall 区間 `[a, b]` は、取りうる値がその中に収まる変数がちょうど `b − a + 1` 個ある区間で、その値は
//! 他の変数が取れない。収まる変数が多すぎれば解は無い。1 回の手間は変数の数 n に対して O(n²)。関連:`mod.rs`、
//! `../domain.rs`(段の印)。

use crate::domain::{Conflict, Domains, Stamp};
use crate::tolerance::BITSET_WIDTH;

/// 変数が全て異なる値を取る。
pub(crate) struct AllDifferent {
    vars: Vec<usize>,
    /// Hall 区間でも詰めるか(`cp.all_different = hall_intervals`。false なら決まった値を外すだけ)。
    hall: bool,
    /// 同じ変数が 2 度現れる(同じ値を取るので、決して満たせない)。
    repeated: bool,
    /// 位置 → 他の変数から外し終えた決まった値と、外したときの段の印。
    done: Vec<Option<(i64, Stamp)>>,
    /// 作業用:上限の昇順に並べた位置。
    order: Vec<usize>,
}

impl AllDifferent {
    pub(crate) fn new(vars: Vec<usize>, hall: bool) -> Self {
        let mut sorted = vars.clone();
        sorted.sort_unstable();
        let repeated = sorted.windows(2).any(|w| w[0] == w[1]);
        let n = vars.len();
        Self {
            vars,
            hall,
            repeated,
            done: vec![None; n],
            order: (0..n).collect(),
        }
    }

    pub(crate) fn vars(&self) -> Vec<usize> {
        self.vars.clone()
    }

    pub(crate) fn propagate(&mut self, d: &mut Domains) -> Result<(), Conflict> {
        if self.repeated {
            return Err(Conflict);
        }
        self.remove_fixed(d)?;
        if self.hall {
            self.hall_intervals(d)?;
        }
        Ok(())
    }

    /// 位置 `i` の変数の決まった値を、今も外し終えているか(同じ値に決まったままで、外したときの段が残っている)。
    fn handled(&self, i: usize, d: &Domains) -> bool {
        let v = self.vars[i];
        self.done[i].is_some_and(|(x, stamp)| d.is_fixed(v) && d.lower(v) == x && d.alive(stamp))
    }

    /// 新しく決まった変数の値を、他の変数から外す(外した結果決まった変数も続けて扱う)。
    fn remove_fixed(&mut self, d: &mut Domains) -> Result<(), Conflict> {
        let n = self.vars.len();
        let mut fixed: Vec<usize> = (0..n)
            .filter(|&i| d.is_fixed(self.vars[i]) && !self.handled(i, d))
            .collect();
        while let Some(i) = fixed.pop() {
            if self.handled(i, d) {
                continue;
            }
            let x = d.lower(self.vars[i]);
            for j in (0..n).filter(|&j| j != i) {
                let w = self.vars[j];
                if d.remove(w, x)? && d.is_fixed(w) {
                    fixed.push(j);
                }
            }
            self.done[i] = Some((x, d.stamp()));
        }
        Ok(())
    }

    /// Hall 区間を探し、その値を区間に収まらない変数から外す。区間の左端 `a`(変数の下限)ごとに、下限が `a` 以上の
    /// 変数を上限の昇順に数える。重なるか隣り合う Hall 区間の和も Hall 区間なので、見つけた区間をまとめてから 1 回ずつ
    /// 外す(入れ子の区間ごとに外すと、決まった値が並ぶとき O(n · 幅²) になる)。
    fn hall_intervals(&mut self, d: &mut Domains) -> Result<(), Conflict> {
        let vars = &self.vars;
        self.order.sort_unstable_by_key(|&i| d.upper(vars[i]));
        let mut lows: Vec<i64> = vars.iter().map(|&v| d.lower(v)).collect();
        lows.sort_unstable();
        lows.dedup();
        let mut found: Vec<(i64, i64)> = Vec::new();
        for a in lows {
            let mut inside = 0i64;
            for &i in &self.order {
                let v = self.vars[i];
                if d.lower(v) < a {
                    continue;
                }
                inside += 1;
                let b = d.upper(v);
                let room = b - a + 1;
                if inside > room {
                    return Err(Conflict);
                }
                if inside == room {
                    found.push((a, b));
                }
            }
        }
        found.sort_unstable();
        let mut merged: Vec<(i64, i64)> = Vec::new();
        for (a, b) in found {
            match merged.last_mut() {
                Some(last) if a <= last.1 + 1 => last.1 = last.1.max(b),
                _ => merged.push((a, b)),
            }
        }
        for (a, b) in merged {
            self.exclude(d, a, b)?;
        }
        Ok(())
    }

    /// 区間 `[a, b]` に収まらない変数から、区間の値を外す。何かを外したら true。
    fn exclude(&self, d: &mut Domains, a: i64, b: i64) -> Result<bool, Conflict> {
        let mut changed = false;
        for &v in &self.vars {
            let (lo, hi) = (d.lower(v), d.upper(v));
            if lo >= a && hi <= b {
                continue;
            }
            if (a..=b).contains(&lo) {
                changed |= d.set_lower(v, b + 1)?;
            } else if (a..=b).contains(&hi) {
                changed |= d.set_upper(v, a - 1)?;
            } else if lo < a && hi > b && (b - a) < BITSET_WIDTH.cast_signed() {
                for x in a..=b {
                    changed |= d.remove(v, x)?;
                }
            }
        }
        Ok(changed)
    }
}
