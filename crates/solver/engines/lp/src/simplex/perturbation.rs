//! 双対単体法の費用の摂動(`lp.simplex.dual_perturbation`):退化した枢軸が続いたら、非基底変数の費用を
//! 双対実行可能性を保つ向きに少しずつ違う量だけずらし、被約費用の同点(双対の退化)を崩す。
//! 摂動した費用で最適になったら、元の費用に戻して主単体法で仕上げる(`mod.rs`)。
//! 説明と数式は `docs/book/src/techniques/lp/dual-simplex.md`。関連:`dual.rs`、`../tolerance.rs`。

use super::VarState;
use crate::standard_form::StandardForm;
use crate::tolerance::DUAL_PERTURBATION;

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
