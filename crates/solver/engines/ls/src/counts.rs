//! `all_different` の値の数え上げ([`ValueCounts`]):値ごとに、それを取る変数の数を持ち、変数の値を 1 つ変えたときの
//! 違反量(重複した値の個数 `Σ_a max(0, n_a − 1)`)の変化を O(1) で求める。毎回数え直す手間(O(n))を省く。
//! 関連:`state.rs`(使う側)、`violation.rs`(同じ違反量を数え直す式)。

use std::collections::{HashMap, HashSet};

/// `all_different` の値ごとの数。
#[derive(Debug, Clone)]
pub(crate) struct ValueCounts {
    counts: HashMap<i64, u32>,
    members: HashSet<usize>,
}

impl ValueCounts {
    /// 変数 `vars` の今の値 `x` から作る。
    pub(crate) fn new(vars: &[usize], x: &[i64]) -> Self {
        let mut counts = HashMap::with_capacity(vars.len());
        for &v in vars {
            *counts.entry(x[v]).or_insert(0) += 1;
        }
        Self {
            counts,
            members: vars.iter().copied().collect(),
        }
    }

    /// 変数 `v` がこの制約の変数なら、その値を `old` から `new` に変えて違反量の変化を返す(違えば 0)。
    pub(crate) fn shift_member(&mut self, v: usize, old: i64, new: i64) -> f64 {
        if self.members.contains(&v) {
            self.shift(old, new)
        } else {
            0.0
        }
    }

    /// 1 つの変数の値を `old` から `new` に変え、違反量の変化を返す。
    pub(crate) fn shift(&mut self, old: i64, new: i64) -> f64 {
        if old == new {
            return 0.0;
        }
        let mut change = 0.0;
        if let Some(n) = self.counts.get_mut(&old) {
            if *n >= 2 {
                change -= 1.0;
            }
            *n -= 1;
            if *n == 0 {
                self.counts.remove(&old);
            }
        }
        let n = self.counts.entry(new).or_insert(0);
        if *n >= 1 {
            change += 1.0;
        }
        *n += 1;
        change
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::violation::Constraint;

    #[test]
    fn shifts_match_recounting() {
        let vars: Vec<usize> = (0..6).collect();
        let mut x: Vec<i64> = vec![0, 1, 1, 2, 2, 2];
        let constraint = Constraint::AllDifferent { vars: vars.clone() };
        let mut counts = ValueCounts::new(&vars, &x);
        let mut violation = constraint.violation(&x);
        // 決まった列で値を変え、数えた変化が数え直しと一致することを確かめる
        for step in 0..40_i64 {
            let v = usize::try_from(step * 7 % 6).unwrap();
            let new = (step * 5 + 3) % 4;
            violation += counts.shift(x[v], new);
            x[v] = new;
            assert_eq!(violation, constraint.violation(&x), "step {step}");
        }
    }
}
