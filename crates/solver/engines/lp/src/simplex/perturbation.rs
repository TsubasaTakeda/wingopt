//! 双対単体法の費用の摂動(`lp.simplex.dual_perturbation`):退化した枢軸が続いたら、非基底変数の費用を
//! 双対実行可能性を保つ向きに少しずつ違う量だけずらし、被約費用の同点(双対の退化)を崩す。
//! 渡された基底が双対実行可能性をわずかに破るときは、合わない費用を補正してから双対単体法を始める(`shift`)。
//! 摂動・補正した費用で最適になったら、元の費用に戻して主単体法で仕上げる(`mod.rs`)。
//! 説明と数式は `docs/book/src/techniques/lp/dual-simplex.md`。関連:`dual.rs`、`../tolerance.rs`。

use super::{Start, VarState};
use crate::standard_form::StandardForm;
use crate::tolerance::{DUAL_FEASIBILITY, DUAL_PERTURBATION};

/// 開始の基底 `start` で被約費用の符号が置き場所に合わない非基底変数の費用 `cost[j]` を、ちょうど合う分と
/// `DUAL_PERTURBATION · (1 + |c_j|)` だけ補正し、双対実行可能にする(費用の補正)。基底変数の費用は変えないので、
/// 単体乗数は変わらない。自由な非基底変数の被約費用が 0 でなければ、補正できないので false。
pub(super) fn shift(sf: &StandardForm, start: &Start, cost: &mut [f64]) -> bool {
    let c_basic: Vec<f64> = start.basis.head.iter().map(|&b| cost[b]).collect();
    let duals = start.basis.btran(&c_basic);
    for (j, &s) in start.state.iter().enumerate() {
        if sf.upper[j] <= sf.lower[j] {
            continue;
        }
        let d = cost[j] - sf.dot_column(j, &duals);
        let margin = DUAL_PERTURBATION * (1.0 + cost[j].abs());
        match s {
            VarState::AtLower if d < -DUAL_FEASIBILITY => cost[j] += margin - d,
            VarState::AtUpper if d > DUAL_FEASIBILITY => cost[j] -= margin + d,
            VarState::Free if d.abs() > DUAL_FEASIBILITY => return false,
            _ => {}
        }
    }
    true
}

/// 非基底変数 j の費用 `cost[j]` を、下限にあれば `+ε_j`、上限にあれば `−ε_j` だけずらす
/// (`ε_j = DUAL_PERTURBATION · (1 + |c_j|) · (1 + u_j)`、`u_j ∈ [0, 1)` は j から決まる擬似乱数)。
/// 基底変数・固定された変数・自由な変数はずらさない(単体乗数と、自由な変数の `d_j = 0` が変わらない)。
pub(super) fn perturb(sf: &StandardForm, state: &[VarState], cost: &mut [f64]) {
    for (j, (c, s)) in cost.iter_mut().zip(state).enumerate() {
        if sf.upper[j] <= sf.lower[j] {
            continue;
        }
        let sign = match s {
            VarState::AtLower => 1.0,
            VarState::AtUpper => -1.0,
            VarState::Basic | VarState::Free => continue,
        };
        *c += sign * DUAL_PERTURBATION * (1.0 + c.abs()) * (1.0 + spread(j));
    }
}

/// 添字 j から決まる `[0, 1)` の値(乗算ハッシュの上位 32 ビット)。同じ問題なら毎回同じ摂動になる。
fn spread(j: usize) -> f64 {
    let h = u64::try_from(j)
        .unwrap_or(u64::MAX)
        .wrapping_add(1)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15);
    f64::from(u32::try_from(h >> 32).unwrap_or(u32::MAX)) / 4_294_967_296.0
}

#[cfg(test)]
mod tests {
    use wingopt_ir::{SparseRows, VarId};

    use super::super::{Factorization, Start};
    use super::shift;
    use crate::LpData;
    use crate::standard_form::StandardForm;

    /// スラックの基底で下限に置いた変数のうち、被約費用(= 費用)が負のものだけが、正の側へ補正される。
    #[test]
    fn shift_makes_only_wrong_signs_dual_feasible() {
        let mut rows = SparseRows::default();
        rows.push_row([(VarId(0), 1.0), (VarId(1), 1.0)]);
        let data = LpData {
            lower: vec![0.0, 0.0],
            upper: vec![1.0, 1.0],
            cost: vec![-2.0, 3.0],
            constant: 0.0,
            sense_sign: 1.0,
            rows,
            row_lower: vec![f64::NEG_INFINITY],
            row_upper: vec![1.5],
        };
        let sf = StandardForm::from_data(&data);
        let start = Start::slack(&sf, false, Factorization::Lu);
        let mut cost = sf.cost.clone();
        assert!(shift(&sf, &start, &mut cost));
        assert!(cost[0] > 0.0 && cost[0] < 1e-5, "{cost:?}");
        assert_eq!(&cost[1..], &sf.cost[1..]);
    }
}
