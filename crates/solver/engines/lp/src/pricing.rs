//! 入る変数の選択(pricing):被約費用 `d_j = c_j − y·a_j` が改善を示す非基底変数を選ぶ。
//!
//! Bland の規則(改善する変数のうち添字が最小のもの)だけを実装する。巡回せず必ず止まる、最も単純な規則。
//! 他の規則(Dantzig など)はパラメータで選べる形で後から足す。関連:`simplex.rs`、`tolerance.rs`。

use crate::simplex::VarState;
use crate::standard_form::StandardForm;
use crate::tolerance::DUAL_FEASIBILITY;

/// 入る変数と動かす向き(+1 で増やす、-1 で減らす)。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Entering {
    pub(crate) var: usize,
    pub(crate) dir: f64,
}

/// 改善する非基底変数のうち添字が最小のものを選ぶ。無ければ `None`(現在の費用のもとで最適)。
pub(crate) fn choose(
    sf: &StandardForm,
    state: &[VarState],
    cost: &[f64],
    y: &[f64],
) -> Option<Entering> {
    state.iter().enumerate().find_map(|(j, &s)| {
        // 固定変数(下限 = 上限)は動かせないので選ばない
        if s == VarState::Basic || sf.upper[j] <= sf.lower[j] {
            return None;
        }
        let d = cost[j] - sf.dot_column(j, y);
        let dir = match s {
            VarState::AtLower if d < -DUAL_FEASIBILITY => 1.0,
            VarState::AtUpper if d > DUAL_FEASIBILITY => -1.0,
            VarState::Free if d.abs() > DUAL_FEASIBILITY => -d.signum(),
            _ => return None,
        };
        Some(Entering { var: j, dir })
    })
}
