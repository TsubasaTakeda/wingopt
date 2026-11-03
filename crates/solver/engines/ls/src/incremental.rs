//! 違反量の差分の計算([`Incremental`]):手で動いた変数だけから、制約の違反量の変化を求める。毎回数え直す手間
//! (制約の変数の数に比例)を省く。`all_different` は値ごとの数(`counts.rs`)、線形制約は `Σ a x` の今の値を持つ。
//! 他の制約は持たない(`state.rs` が数え直す)。関連:`state.rs`(使う側)、`violation.rs`(同じ違反量の式)。

use std::collections::HashMap;

use crate::counts::ValueCounts;
use crate::num::to_f64;
use crate::violation::{Constraint, linear_amount};

/// 制約ごとの差分の計算の状態。
pub(crate) enum Incremental {
    /// `all_different`(同じ変数を 2 度含まないもの)の値ごとの数。
    Values(ValueCounts),
    /// 線形制約の `Σ a x` の今の値と、変数 → 係数。
    Linear {
        value: f64,
        coef: HashMap<usize, f64>,
    },
}

impl Incremental {
    /// 制約 `c` の差分の計算を、今の値 `x` から作る。持たない制約なら `None`。
    pub(crate) fn new(c: &Constraint, x: &[i64]) -> Option<Self> {
        match c {
            Constraint::AllDifferent { vars } => {
                let mut sorted = vars.clone();
                sorted.sort_unstable();
                sorted.dedup();
                (sorted.len() == vars.len()).then(|| Self::Values(ValueCounts::new(vars, x)))
            }
            Constraint::Linear { terms, .. } => {
                let mut coef: HashMap<usize, f64> = HashMap::with_capacity(terms.len());
                for &(v, a) in terms {
                    *coef.entry(v).or_default() += a;
                }
                let value = sum(terms, x);
                Some(Self::Linear { value, coef })
            }
            _ => None,
        }
    }

    /// 変数が `saved`(変数と古い値)から今の値 `x` へ動いたときの、制約 `c` の違反量(今は `current`)の変化。
    /// 値ごとの数は動かしたままにする(打たない手なら [`Self::undo`] で戻す)。
    pub(crate) fn change(
        &mut self,
        c: &Constraint,
        saved: &[(usize, i64)],
        x: &[i64],
        current: f64,
    ) -> f64 {
        match self {
            Self::Values(counts) => saved
                .iter()
                .map(|&(v, old)| counts.shift_member(v, old, x[v]))
                .sum(),
            Self::Linear { value, coef } => {
                let moved: f64 = saved
                    .iter()
                    .filter_map(|&(v, old)| coef.get(&v).map(|a| a * to_f64(x[v] - old)))
                    .sum();
                let Constraint::Linear { lower, upper, .. } = c else {
                    return 0.0;
                };
                linear_amount(*value + moved, *lower, *upper) - current
            }
        }
    }

    /// 値ごとの数(手を打つときも差分で動かす)か。
    pub(crate) fn is_counting(&self) -> bool {
        matches!(self, Self::Values(_))
    }

    /// 打たなかった手の [`Self::change`] を元に戻す(`x` は手を打った後の値)。
    pub(crate) fn undo(&mut self, saved: &[(usize, i64)], x: &[i64]) {
        if let Self::Values(counts) = self {
            for &(v, old) in saved.iter().rev() {
                counts.shift_member(v, x[v], old);
            }
        }
    }

    /// 手を打った後、線形制約 `c` の値を項の順に計算し直す(差分の丸めの誤差を溜めず、結果を決定的にする)。
    pub(crate) fn settle(&mut self, c: &Constraint, x: &[i64]) {
        if let (Self::Linear { value, .. }, Constraint::Linear { terms, .. }) = (self, c) {
            *value = sum(terms, x);
        }
    }
}

fn sum(terms: &[(usize, f64)], x: &[i64]) -> f64 {
    terms.iter().map(|&(v, a)| a * to_f64(x[v])).sum()
}
