//! 入る変数の選択(pricing):被約費用 `d_j = c_j − y·a_j` が改善を示す非基底変数を選ぶ。
//!
//! 規則は [`Pricing`] で選ぶ:Bland(改善する変数のうち添字が最小。巡回しない、ベース)と Dantzig(`|d_j|` が最大。
//! 1 歩の改善が大きい、発展形)。Dantzig は退化が続くと巡回しうるので、`simplex/mod.rs` が一時的に Bland へ切り替える。
//! 関連:`mod.rs`、`../tolerance.rs`。

use crate::simplex::VarState;
use crate::standard_form::StandardForm;
use crate::tolerance::DUAL_FEASIBILITY;

/// 入る変数の選び方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pricing {
    /// 改善する変数のうち添字が最小のもの(Bland の規則)。
    Bland,
    /// 被約費用の絶対値が最大のもの(Dantzig の規則)。同点は添字の小さい方。
    Dantzig,
}

/// 入る変数と動かす向き(+1 で増やす、-1 で減らす)。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Entering {
    pub(crate) var: usize,
    pub(crate) dir: f64,
}

/// 規則 `rule` で、改善する非基底変数を 1 つ選ぶ。無ければ `None`(現在の費用のもとで最適)。
pub(crate) fn choose(
    sf: &StandardForm,
    state: &[VarState],
    cost: &[f64],
    y: &[f64],
    rule: Pricing,
) -> Option<Entering> {
    let mut best: Option<(Entering, f64)> = None;
    for (j, &s) in state.iter().enumerate() {
        // 固定変数(下限 = 上限)は動かせないので選ばない
        if s == VarState::Basic || sf.upper[j] <= sf.lower[j] {
            continue;
        }
        let d = cost[j] - sf.dot_column(j, y);
        let dir = match s {
            VarState::AtLower if d < -DUAL_FEASIBILITY => 1.0,
            VarState::AtUpper if d > DUAL_FEASIBILITY => -1.0,
            VarState::Free if d.abs() > DUAL_FEASIBILITY => -d.signum(),
            _ => continue,
        };
        let candidate = Entering { var: j, dir };
        match rule {
            Pricing::Bland => return Some(candidate),
            Pricing::Dantzig => {
                if best.is_none_or(|(_, b)| d.abs() > b) {
                    best = Some((candidate, d.abs()));
                }
            }
        }
    }
    best.map(|(e, _)| e)
}
