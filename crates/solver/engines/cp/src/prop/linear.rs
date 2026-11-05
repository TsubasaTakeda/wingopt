//! 線形の伝播子([`Linear`]):`lower ≤ Σ a_j x_j ≤ upper` の上下限の整合。目的の上限(暫定値より良い解)にも使う。
//!
//! 他の変数の取りうる範囲から `a_k x_k` の範囲を求め、整数に丸めて `x_k` の上下限を詰める。係数は実数で、
//! 丸めの誤差は `LINEAR_SLACK` だけ許す。関連:`indicator.rs`(条件つきで使う)、`../engine.rs`(目的の上限を変える)。

use crate::domain::{Conflict, Domains};
use crate::num::{to_f64, to_i64};
use crate::tolerance::LINEAR_SLACK;

/// `lower ≤ Σ a_j x_j ≤ upper`(`terms` は `(変数, 係数)`、係数は 0 でない)。
pub(crate) struct Linear {
    pub(crate) terms: Vec<(usize, f64)>,
    pub(crate) lower: f64,
    pub(crate) upper: f64,
}

/// 行の取りうる範囲の最小と最大。
struct Activity {
    min: f64,
    max: f64,
}

impl Linear {
    pub(crate) fn propagate(&self, d: &mut Domains) -> Result<(), Conflict> {
        let act = self.activity(d);
        if act.min > self.upper + slack(self.upper) || act.max < self.lower - slack(self.lower) {
            return Err(Conflict);
        }
        for &(v, a) in &self.terms {
            let (lo, hi) = (to_f64(d.lower(v)), to_f64(d.upper(v)));
            let (min_v, max_v) = if a > 0.0 {
                (a * lo, a * hi)
            } else {
                (a * hi, a * lo)
            };
            // a x_v ≤ upper − (他の項の最小)、a x_v ≥ lower − (他の項の最大)
            let cap = self.upper - (act.min - min_v);
            let floor = self.lower - (act.max - max_v);
            let (mut new_lo, mut new_hi) = (f64::NEG_INFINITY, f64::INFINITY);
            if cap.is_finite() {
                let bound = cap / a;
                if a > 0.0 {
                    new_hi = bound;
                } else {
                    new_lo = bound;
                }
            }
            if floor.is_finite() {
                let bound = floor / a;
                if a > 0.0 {
                    new_lo = new_lo.max(bound);
                } else {
                    new_hi = new_hi.min(bound);
                }
            }
            if new_lo.is_finite() {
                d.set_lower(v, round_up(new_lo))?;
            }
            if new_hi.is_finite() {
                d.set_upper(v, round_down(new_hi))?;
            }
        }
        Ok(())
    }

    /// 今の取りうる値では、この行が成り立ちえないか。
    pub(crate) fn violated(&self, d: &Domains) -> bool {
        let act = self.activity(d);
        act.min > self.upper + slack(self.upper) || act.max < self.lower - slack(self.lower)
    }

    /// 行の値の最小(各項の最小の和)。
    pub(crate) fn min_activity(&self, d: &Domains) -> f64 {
        self.activity(d).min
    }

    fn activity(&self, d: &Domains) -> Activity {
        let mut act = Activity { min: 0.0, max: 0.0 };
        for &(v, a) in &self.terms {
            let (lo, hi) = (a * to_f64(d.lower(v)), a * to_f64(d.upper(v)));
            act.min += lo.min(hi);
            act.max += lo.max(hi);
        }
        act
    }
}

fn slack(v: f64) -> f64 {
    LINEAR_SLACK * (1.0 + v.abs())
}

/// `x` 以上の最小の整数(丸めの誤差で整数のすぐ上に出た値は、その整数にする)。
fn round_up(x: f64) -> i64 {
    to_i64((x - slack(x)).ceil())
}

/// `x` 以下の最大の整数。
fn round_down(x: f64) -> i64 {
    to_i64((x + slack(x)).floor())
}
