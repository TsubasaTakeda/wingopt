//! 入る変数の選択(pricing):被約費用 `d_j` が改善を示す非基底変数から、規則 [`Pricing`] で 1 つ選ぶ。
//!
//! 規則は Bland(添字最小、ベース)・Dantzig(`|d_j|` 最大)・部分 pricing(列を区間に分け、改善する変数が見つかった
//! 区間の中で Dantzig)・Devex(辺の長さの近似 `w_j` で割った `d_j² / w_j` 最大)。退化が続くと `mod.rs` が一時的に
//! Bland へ切り替える。説明と数式は `docs/book/src/techniques/lp/simplex.md`。関連:`mod.rs`、`reduced.rs`。

use crate::simplex::VarState;
use crate::standard_form::StandardForm;
use crate::tolerance::{DEVEX_RESET_RATIO, DUAL_FEASIBILITY, PARTIAL_PRICING_SEGMENTS};

/// 入る変数の選び方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pricing {
    /// 改善する変数のうち添字が最小のもの(Bland の規則)。
    Bland,
    /// 被約費用の絶対値が最大のもの(Dantzig の規則)。同点は添字の小さい方。
    Dantzig,
    /// 列を区間に分け、前回の続きの区間から調べて、改善する変数がある最初の区間の中で Dantzig。
    Partial,
    /// 辺の長さの近似(Devex の重み)で正規化した `d_j² / w_j` が最大のもの。
    Devex,
}

/// 入る変数と動かす向き(+1 で増やす、-1 で減らす)。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Entering {
    pub(crate) var: usize,
    pub(crate) dir: f64,
}

/// pricing の状態:Devex の重みと基準の枠組み、部分 pricing で次に調べる位置。
pub(crate) struct Pricer {
    rule: Pricing,
    weights: Vec<f64>,
    /// Devex の基準の枠組み(張ったときの非基底変数)。
    reference: Vec<bool>,
    cursor: usize,
}

impl Pricer {
    /// 変数の状態 `state` から pricing を用意する(Devex はその時点の非基底変数を基準の枠組みとし、重みを 1 にする)。
    pub(crate) fn new(rule: Pricing, state: &[VarState]) -> Self {
        let mut pricer = Self {
            rule,
            weights: Vec::new(),
            reference: Vec::new(),
            cursor: 0,
        };
        if rule == Pricing::Devex {
            pricer.reset_reference(state);
        }
        pricer
    }

    fn reset_reference(&mut self, state: &[VarState]) {
        self.weights = vec![1.0; state.len()];
        self.reference = state.iter().map(|&s| s != VarState::Basic).collect();
    }

    /// 枢軸の前に、入る変数 `q` の重みを入る列 `alpha = B⁻¹ a_q` から正確に求める。
    ///
    /// `w_q = [q ∈ R] + Σ_{i: B_i ∈ R} α_iq²`(R は基準の枠組み)。持っていた重みが大きく外れていれば枠組みを張り直す。
    pub(crate) fn before_pivot(
        &mut self,
        state: &[VarState],
        head: &[usize],
        q: usize,
        alpha: &[f64],
    ) {
        if self.rule != Pricing::Devex {
            return;
        }
        let exact = head
            .iter()
            .zip(alpha)
            .filter(|&(&b, _)| self.reference[b])
            .map(|(_, a)| a * a)
            .sum::<f64>()
            + if self.reference[q] { 1.0 } else { 0.0 };
        if self.weights[q] > DEVEX_RESET_RATIO * exact {
            self.reset_reference(state);
        } else {
            self.weights[q] = exact.max(1.0);
        }
    }

    /// 枢軸行 `α_r·`(全変数について)が必要か(Devex の重みの更新に使う)。
    pub(crate) fn needs_pivot_row(&self) -> bool {
        self.rule == Pricing::Devex
    }

    /// 改善する非基底変数を 1 つ選ぶ。`bland` なら規則によらず Bland。無ければ `None`(現在の費用のもとで最適)。
    pub(crate) fn choose(
        &mut self,
        sf: &StandardForm,
        state: &[VarState],
        reduced: impl Fn(usize) -> f64,
        bland: bool,
    ) -> Option<Entering> {
        let rule = if bland { Pricing::Bland } else { self.rule };
        let candidates = |range: std::ops::Range<usize>| {
            range.filter_map(|j| improving(sf, state, j, reduced(j)))
        };
        match rule {
            Pricing::Bland => candidates(0..state.len()).next().map(|(e, _)| e),
            Pricing::Dantzig => best(candidates(0..state.len()), f64::abs),
            Pricing::Devex => {
                let weights = &self.weights;
                let scored = candidates(0..state.len()).map(|(e, d)| (e, d * d / weights[e.var]));
                best(scored, |s| s)
            }
            Pricing::Partial => {
                let n = state.len();
                let segment = n.div_ceil(PARTIAL_PRICING_SEGMENTS).max(1);
                let mut start = self.cursor % n.max(1);
                for _ in 0..n.div_ceil(segment) {
                    let end = (start + segment).min(n);
                    let found = best(candidates(start..end), f64::abs);
                    start = if end == n { 0 } else { end };
                    if found.is_some() {
                        self.cursor = start;
                        return found;
                    }
                }
                None
            }
        }
    }

    /// 枢軸の後に Devex の重みを更新する。`row[j] = α_rj`(枢軸行)、`q` は入った変数、`leaving` は出た変数。
    ///
    /// `w_j ← max(w_j, (α_rj / α_rq)² w_q)`(非基底の j)、`w_leaving ← max(w_q / α_rq², 1)`。
    pub(crate) fn after_pivot(
        &mut self,
        state: &[VarState],
        q: usize,
        leaving: usize,
        row: &[f64],
    ) {
        if self.rule != Pricing::Devex {
            return;
        }
        let (pivot, wq) = (row[q], self.weights[q]);
        for (j, &s) in state.iter().enumerate() {
            if s != VarState::Basic && j != leaving {
                let ratio = row[j] / pivot;
                self.weights[j] = self.weights[j].max(ratio * ratio * wq);
            }
        }
        self.weights[leaving] = (wq / (pivot * pivot)).max(1.0);
    }
}

/// 変数 `j` が改善するなら (入る変数, 被約費用)。固定変数(下限 = 上限)と基底変数は選ばない。
fn improving(sf: &StandardForm, state: &[VarState], j: usize, d: f64) -> Option<(Entering, f64)> {
    let s = state[j];
    if s == VarState::Basic || sf.upper[j] <= sf.lower[j] {
        return None;
    }
    let dir = match s {
        VarState::AtLower if d < -DUAL_FEASIBILITY => 1.0,
        VarState::AtUpper if d > DUAL_FEASIBILITY => -1.0,
        VarState::Free if d.abs() > DUAL_FEASIBILITY => -d.signum(),
        _ => return None,
    };
    Some((Entering { var: j, dir }, d))
}

/// 候補 `(入る変数, 値)` のうち `score(値)` が最大のもの(同点は先の方)。
fn best(
    candidates: impl Iterator<Item = (Entering, f64)>,
    score: impl Fn(f64) -> f64,
) -> Option<Entering> {
    let mut top: Option<(Entering, f64)> = None;
    for (e, v) in candidates {
        let s = score(v);
        if top.is_none_or(|(_, t)| s > t) {
            top = Some((e, s));
        }
    }
    top.map(|(e, _)| e)
}
