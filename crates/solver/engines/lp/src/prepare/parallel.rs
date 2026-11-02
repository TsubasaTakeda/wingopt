//! presolve の規則:平行な行(項が定数倍の 2 行)を 1 行にまとめる(`lp.presolve.parallel_rows`)。
//!
//! 行 k の項が行 i の λ 倍(`a_k = λ a_i`)なら、`l_k ≤ λ a_i x ≤ u_k` は `a_i x ∈ [l_k / λ, u_k / λ]`(λ < 0 なら端が
//! 入れ替わる)と同じなので、行 i の範囲との共通部分を行 i に移して行 k を消す。x は変わらないので postsolve は要らない。
//! 変数の集合で行を組に分け、組の中だけで係数の比を比べる。関連:`presolve.rs`(呼ぶ側)、`../tolerance.rs`。

use std::collections::HashMap;

use crate::tolerance::PRESOLVE_TOLERANCE;

/// 行の範囲(行ごとの下限・上限)と、生きている行の印。
pub(super) struct RowBounds<'a> {
    pub(super) lower: &'a mut [f64],
    pub(super) upper: &'a mut [f64],
    pub(super) alive: &'a mut [bool],
}

/// 行 `(i, 項)`(固定していない変数の項。2 項以上)のうち平行なものをまとめる。まとめたら `Ok(true)`、範囲が
/// 重ならなければ実行不能として `Err`。先に現れた行を残す。
pub(super) fn merge(
    rows: Vec<(usize, Vec<(usize, f64)>)>,
    bounds: &mut RowBounds<'_>,
) -> Result<bool, String> {
    // 変数の集合 → その集合を持つ残した行 (行, 係数)。探すだけで、組の並びは使わない(結果は行の順で決まる)
    let mut groups: HashMap<Vec<usize>, Vec<(usize, Vec<f64>)>> = HashMap::new();
    let mut merged = false;
    for (k, mut terms) in rows {
        terms.sort_unstable_by_key(|&(j, _)| j);
        let (vars, coefs): (Vec<usize>, Vec<f64>) = terms.into_iter().unzip();
        let group = groups.entry(vars).or_default();
        let found = group
            .iter()
            .find_map(|(i, base)| ratio(base, &coefs).map(|lambda| (*i, lambda)));
        let Some((i, lambda)) = found else {
            group.push((k, coefs));
            continue;
        };
        let (lo, up) = (bounds.lower[k] / lambda, bounds.upper[k] / lambda);
        let (lo, up) = if lambda > 0.0 { (lo, up) } else { (up, lo) };
        let new_lower = bounds.lower[i].max(lo);
        let new_upper = bounds.upper[i].min(up);
        if new_lower > new_upper + PRESOLVE_TOLERANCE {
            return Err(format!("行 {i} と行 {k} は平行で、範囲が重なりません"));
        }
        // 丸めでわずかに逆転したら同じ値にそろえる
        bounds.lower[i] = new_lower;
        bounds.upper[i] = new_upper.max(new_lower);
        bounds.alive[k] = false;
        merged = true;
    }
    Ok(merged)
}

/// `coefs` が `base` の λ 倍なら λ(係数ごとに `PRESOLVE_TOLERANCE` の相対誤差まで許す)。
fn ratio(base: &[f64], coefs: &[f64]) -> Option<f64> {
    let lambda = coefs[0] / base[0];
    base.iter()
        .zip(coefs)
        .all(|(&b, &c)| (c - lambda * b).abs() <= PRESOLVE_TOLERANCE * c.abs().max(1.0))
        .then_some(lambda)
}
