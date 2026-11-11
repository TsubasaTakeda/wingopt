//! 入る変数の選択(pricing):被約費用 `d_j` が改善を示す非基底変数から、規則 [`Pricing`] で 1 つ選ぶ。
//!
//! 規則は Bland(添字最小、ベース)・Dantzig(`|d_j|` 最大)・部分 pricing(列を区間に分け、改善する変数が見つかった
//! 区間の中で Dantzig)・Devex(辺の長さの近似 `w_j` で割った `d_j² / w_j` 最大)。退化が続くと `mod.rs` が一時的に
//! Bland へ切り替える。Dantzig・Devex は、候補の一覧(`lp.simplex.candidate_list`)があれば、全ての列を調べたときの
//! 上位 `CANDIDATES_KEPT` 個を残し、次の反復からは一覧の中だけを今の値で比べ直す(1 反復の手間が列の数に比例しない)。説明と数式は `docs/book/src/techniques/lp/simplex.md`。関連:`mod.rs`、`reduced.rs`。

use crate::simplex::VarState;
use crate::standard_form::StandardForm;
use crate::tolerance::{
    CANDIDATES_KEPT, CANDIDATES_REFRESH, DEVEX_RESET_RATIO, DUAL_FEASIBILITY,
    PARTIAL_PRICING_SEGMENTS,
};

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
    /// 候補の一覧を使うか(Dantzig・Devex)。
    use_list: bool,
    /// 候補の一覧と、全ての列を調べてからの反復回数。
    list: Vec<usize>,
    since_scan: u32,
}

impl Pricer {
    /// 変数の状態 `state` から pricing を用意する(Devex はその時点の非基底変数を基準の枠組みとし、重みを 1 にする)。
    /// `candidate_list` なら Dantzig・Devex で候補の一覧を使う。
    pub(crate) fn new(rule: Pricing, state: &[VarState], candidate_list: bool) -> Self {
        let mut pricer = Self {
            rule,
            weights: Vec::new(),
            reference: Vec::new(),
            cursor: 0,
            use_list: candidate_list && matches!(rule, Pricing::Dantzig | Pricing::Devex),
            list: Vec::new(),
            since_scan: 0,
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

    /// 候補の一覧を使うか。
    pub(crate) fn uses_list(&self) -> bool {
        self.use_list
    }

    /// 入る変数を毎回全ての列から選ぶか(候補の一覧の無い Dantzig・Devex)。
    pub(crate) fn scans_all(&self) -> bool {
        matches!(self.rule, Pricing::Dantzig | Pricing::Devex) && !self.use_list
    }

    /// 枢軸行 `α_r·`(全変数について)が必要か(候補の一覧の無い Devex の重みの更新に使う)。
    pub(crate) fn needs_pivot_row(&self) -> bool {
        self.rule == Pricing::Devex && !self.use_list
    }

    /// 一覧の変数の `α_rj` だけが必要か(候補の一覧の Devex)。
    pub(crate) fn needs_listed_row(&self) -> bool {
        self.rule == Pricing::Devex && self.use_list
    }

    /// 枢軸の後に、候補の一覧の変数だけ Devex の重みを更新する(枢軸行が高くつくとき)。`pivot` は `α_rq`、
    /// `entry(j)` は `α_rj`。一覧の外の重みは古いまま(重みは増えるだけなので、古い重みは辺の長さを小さめに見積もる)。
    pub(crate) fn after_pivot_listed(
        &mut self,
        state: &[VarState],
        (q, leaving): (usize, usize),
        pivot: f64,
        entry: impl Fn(usize) -> f64,
    ) {
        let wq = self.weights[q];
        for &j in &self.list {
            if state[j] != VarState::Basic && j != leaving {
                let ratio = entry(j) / pivot;
                self.weights[j] = self.weights[j].max(ratio * ratio * wq);
            }
        }
        self.weights[leaving] = (wq / (pivot * pivot)).max(1.0);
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
        let weights = &self.weights;
        let score = |e: Entering, d: f64| match rule {
            Pricing::Devex => d * d / weights[e.var],
            _ => d.abs(),
        };
        match rule {
            Pricing::Bland => candidates(0..state.len()).next().map(|(e, _)| e),
            Pricing::Dantzig | Pricing::Devex if self.use_list => {
                // 一覧の中で今も改善するものから選ぶ。空になったか、間隔がたったら一覧を作り直す
                if self.since_scan < CANDIDATES_REFRESH {
                    let listed = self
                        .list
                        .iter()
                        .filter_map(|&j| improving(sf, state, j, reduced(j)))
                        .map(|(e, d)| (e, score(e, d)));
                    if let Some(e) = best(listed, |s| s) {
                        self.since_scan += 1;
                        return Some(e);
                    }
                }
                // 作り直しも区間ごとに進める:前回の続きの区間から調べ、改善する変数が `CANDIDATES_KEPT` 個以上集まった
                // 区間で止める(全ての列を毎回調べると、一覧がすぐ空になる問題で 1 反復が列の数に比例した。LP-14)
                let n = state.len();
                let segment = n.div_ceil(PARTIAL_PRICING_SEGMENTS).max(1);
                let mut start = self.cursor % n.max(1);
                let mut scored: Vec<(Entering, f64)> = Vec::new();
                for _ in 0..n.div_ceil(segment) {
                    let end = (start + segment).min(n);
                    scored.extend(candidates(start..end).map(|(e, d)| (e, score(e, d))));
                    start = if end == n { 0 } else { end };
                    if scored.len() >= CANDIDATES_KEPT {
                        break;
                    }
                }
                self.cursor = start;
                if scored.len() > CANDIDATES_KEPT {
                    scored.select_nth_unstable_by(CANDIDATES_KEPT, |p, q| q.1.total_cmp(&p.1));
                    scored.truncate(CANDIDATES_KEPT);
                }
                self.list = scored.iter().map(|(e, _)| e.var).collect();
                self.since_scan = 0;
                best(scored.into_iter(), |s| s)
            }
            Pricing::Dantzig | Pricing::Devex => best(
                candidates(0..state.len()).map(|(e, d)| (e, score(e, d))),
                |s| s,
            ),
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

    /// 枢軸の後に Devex の重みを更新する。`row[j] = α_rj`(枢軸行。非ゼロの位置は `nonzeros`)、`q` は入った変数、
    /// `leaving` は出た変数。
    ///
    /// `w_j ← max(w_j, (α_rj / α_rq)² w_q)`(非基底の j。`α_rj = 0` の位置は変わらないので非ゼロの位置だけ回す)、
    /// `w_leaving ← max(w_q / α_rq², 1)`。
    pub(crate) fn after_pivot(
        &mut self,
        state: &[VarState],
        (q, leaving): (usize, usize),
        row: &[f64],
        nonzeros: &[usize],
    ) {
        if self.rule != Pricing::Devex {
            return;
        }
        let (pivot, wq) = (row[q], self.weights[q]);
        for &j in nonzeros {
            if state[j] != VarState::Basic && j != leaving {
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
