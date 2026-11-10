//! 被覆の切除平面([`separate`]、`mip.cover_cuts`):0-1 変数だけの行 `Σ a_j x_j ≤ b`(負の係数の変数は `1 − x_j` に
//! 置き換えて係数を正にする。`≥` の側は符号を変える)で、合わせると `b` を超える変数の集まり C(被覆)を選び、
//! 「C の全てを 1 にはできない」`Σ_{j∈C} x_j ≤ |C| − 1` を、LP 緩和の解 `x*` で破られていれば切除平面にする。
//! C の外の変数は、重みに応じた係数で持ち上げる(`mip.cover_lifting`)か、最も重いもの以上だけ係数 1 で足す。
//! 説明は `docs/book/src/techniques/mip/cuts.md`。関連:`cuts.rs`(呼ぶ側と `Cut`)。

use wingopt_solver_lp::LpData;

use crate::cuts::{CoverStyle, Cut};
use crate::tolerance::{CUT_VIOLATION, INTEGRALITY, LIFT_TOLERANCE};

/// ナップサックの形の 1 項:変数、重み(正)、`1 − x_j` に置き換えたか。
struct Item {
    var: usize,
    weight: f64,
    flipped: bool,
}

/// 全ての行の両側から、`x` で破られる被覆の切除平面を探す。`binary(j)` は j が 0-1 変数か。C の外の変数は
/// `style` に従って足す。
pub(crate) fn separate(
    data: &LpData,
    x: &[f64],
    binary: impl Fn(usize) -> bool,
    style: CoverStyle,
) -> Vec<Cut> {
    let mut cuts = Vec::new();
    for i in 0..data.rows_len() {
        let (vars, coefs) = data.rows.row(i);
        if vars.len() < 2 || !vars.iter().all(|v| binary(v.index())) {
            continue;
        }
        let row = vars.iter().map(|v| v.index()).zip(coefs.iter().copied());
        // Σ a x ≤ hi と、−Σ a x ≤ −lo
        for (sign, bound) in [(1.0, data.row_upper[i]), (-1.0, -data.row_lower[i])] {
            if bound.is_finite()
                && let Some(cut) = cover(row.clone().map(|(j, a)| (j, sign * a)), bound, x, style)
            {
                cuts.push(cut);
            }
        }
    }
    cuts
}

/// 1 本の `Σ a_j x_j ≤ bound` から、`x` で破られる被覆の切除平面を作る(無ければ `None`)。
fn cover(
    row: impl Iterator<Item = (usize, f64)>,
    bound: f64,
    x: &[f64],
    style: CoverStyle,
) -> Option<Cut> {
    // 負の係数は 1 − x に置き換える:a x = a − a (1 − x)、右辺は a だけ増える
    let mut b = bound;
    let mut items: Vec<Item> = Vec::new();
    for (var, a) in row {
        if a.abs() <= INTEGRALITY {
            continue;
        }
        if a < 0.0 {
            b -= a;
        }
        items.push(Item {
            var,
            weight: a.abs(),
            flipped: a < 0.0,
        });
    }
    let value = |it: &Item| {
        if it.flipped {
            1.0 - x[it.var]
        } else {
            x[it.var]
        }
    };
    // 被覆:1 − z* の小さい(1 に近い)順に、重みあたりで並べて、b を超えるまで足す
    items.sort_by(|p, q| {
        ((1.0 - value(p)) / p.weight)
            .total_cmp(&((1.0 - value(q)) / q.weight))
            .then(p.var.cmp(&q.var))
    });
    let mut total = 0.0;
    let mut size = 0;
    while total <= b + INTEGRALITY {
        let it = items.get(size)?;
        total += it.weight;
        size += 1;
    }
    let (mut chosen, rest): (Vec<&Item>, Vec<&Item>) = (
        items[..size].iter().collect(),
        items[size..].iter().collect(),
    );
    // 極小にする:被覆のまま外せる変数を z* の小さい順に外す(外すたびに破れの量は 1 − z* だけ増える)
    chosen.sort_by(|p, q| value(p).total_cmp(&value(q)).then(p.var.cmp(&q.var)));
    let mut k = 0;
    while k < chosen.len() {
        if total - chosen[k].weight > b + INTEGRALITY {
            total -= chosen[k].weight;
            chosen.remove(k);
        } else {
            k += 1;
        }
    }
    let lhs: f64 = chosen.iter().map(|it| value(it)).sum();
    let size = chosen.len();
    if lhs <= to_f64(size) - 1.0 + CUT_VIOLATION {
        return None;
    }
    // C の外の変数に係数を付ける(C の中は 1)
    let lift = lifting(&chosen, style);
    let mut weighted: Vec<(&Item, f64)> = chosen.iter().map(|&it| (it, 1.0)).collect();
    weighted.extend(rest.into_iter().filter_map(|it| {
        let h = lift(it.weight);
        (h > 0).then(|| (it, to_f64(h)))
    }));
    // z = x か 1 − x に戻す:α (1 − x) = α − α x なので、置き換えた変数の係数の和だけ右辺が減る
    let mut rhs = to_f64(size) - 1.0;
    let mut terms: Vec<(usize, f64)> = Vec::with_capacity(weighted.len());
    for (it, alpha) in weighted {
        if it.flipped {
            rhs -= alpha;
            terms.push((it.var, -alpha));
        } else {
            terms.push((it.var, alpha));
        }
    }
    terms.sort_by_key(|&(j, _)| j);
    Some(Cut { terms, rhs })
}

/// C の外の重み `w` の変数の係数を返す関数。`Extended`:C で最も重いもの以上なら 1(広げた被覆)。
/// `Lifted`:C の重みを重い順に並べた部分和 `μ_h`(`μ_0 = 0`)で、`μ_h ≤ w` となる最大の `h`(`|C| − 1` まで)。
/// 持ち上げの妥当性:実行可能な点で 1 にした C の外の変数の集まりを S、C の中を T とすると、`μ` は劣加法的
/// (`μ_{p+q} ≤ μ_p + μ_q`)なので S の重みは `μ_{Σ α}` 以上、T の重みは `μ_{|C|} − μ_{|C|−|T|}` 以上。
/// `Σ α + |T| ≥ |C|` なら重みの和が `μ_{|C|} > b` になり実行不能なので、`|T| + Σ α ≤ |C| − 1` が成り立つ。
fn lifting(chosen: &[&Item], style: CoverStyle) -> impl Fn(f64) -> usize {
    let mut weights: Vec<f64> = chosen.iter().map(|it| it.weight).collect();
    weights.sort_by(|p, q| q.total_cmp(p));
    let mut partial = Vec::with_capacity(weights.len());
    let mut sum = 0.0;
    for w in &weights {
        sum += w;
        partial.push(sum);
    }
    // 広げた被覆は μ_1 だけを使う(h は 1 まで)
    let max_h = match style {
        CoverStyle::Lifted => weights.len().saturating_sub(1),
        CoverStyle::Extended => 1.min(weights.len().saturating_sub(1)),
    };
    move |w: f64| {
        partial[..max_h]
            .iter()
            .take_while(|&&mu| w >= mu - LIFT_TOLERANCE * (1.0 + mu))
            .count()
    }
}

/// 変数の数を `f64` にする(行の長さなので小さい)。
fn to_f64(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::cover;
    use crate::cuts::CoverStyle;

    #[test]
    fn violated_cover_is_found_and_minimal() {
        // 3 x0 + 3 x1 + 3 x2 + 1 x3 ≤ 5、x* = (0.9, 0.9, 0.2, 1):{0, 1} は被覆(6 > 5)で、0.9 + 0.9 > 1
        let x = [0.9, 0.9, 0.2, 1.0];
        let cut = cover(
            [(0, 3.0), (1, 3.0), (2, 3.0), (3, 1.0)].into_iter(),
            5.0,
            &x,
            CoverStyle::Extended,
        )
        .unwrap();
        // 極小の被覆 {0, 1} を、同じ重みの x2 まで広げる
        assert_eq!(cut.terms, vec![(0, 1.0), (1, 1.0), (2, 1.0)]);
        assert!((cut.rhs - 1.0).abs() < 1e-12);
    }

    #[test]
    fn negative_coefficients_are_complemented() {
        // 2 x0 − 2 x1 ≤ 1(x0 = 1 なら x1 = 1):1 − x1 に置き換えると 2 x0 + 2 (1 − x1) ≤ 3。x* = (1, 0.4) で破られる
        let x = [1.0, 0.4];
        let cut = cover(
            [(0, 2.0), (1, -2.0)].into_iter(),
            1.0,
            &x,
            CoverStyle::Lifted,
        )
        .unwrap();
        // x0 + (1 − x1) ≤ 1 → x0 − x1 ≤ 0
        assert_eq!(cut.terms, vec![(0, 1.0), (1, -1.0)]);
        assert!(cut.rhs.abs() < 1e-12);
    }

    #[test]
    fn lifting_gives_heavy_items_larger_coefficients() {
        // 2 x0 + 2 x1 + 2 x2 + 4 x3 + 6 x4 ≤ 5。x* = (1, 0.8, 0.8, 0, 0):被覆 {0, 1, 2}(6 > 5)、μ = (2, 4, 6)
        let x = [1.0, 0.8, 0.8, 0.0, 0.0];
        let row = [(0, 2.0), (1, 2.0), (2, 2.0), (3, 4.0), (4, 6.0)];
        let lifted = cover(row.into_iter(), 5.0, &x, CoverStyle::Lifted).unwrap();
        // 重み 4 ≥ μ_2 なので 2、重み 6 は μ_2 以上で h は |C| − 1 = 2 まで
        assert_eq!(
            lifted.terms,
            vec![(0, 1.0), (1, 1.0), (2, 1.0), (3, 2.0), (4, 2.0)]
        );
        assert!((lifted.rhs - 2.0).abs() < 1e-12);
        // 広げた被覆は係数 1 まで
        let extended = cover(row.into_iter(), 5.0, &x, CoverStyle::Extended).unwrap();
        assert_eq!(
            extended.terms,
            vec![(0, 1.0), (1, 1.0), (2, 1.0), (3, 1.0), (4, 1.0)]
        );
        // 全ての 0-1 の点で、持ち上げた切除平面が整数の点を切らないこと
        for mask in 0u32..32 {
            let v: Vec<f64> = (0..5).map(|j| f64::from((mask >> j) & 1)).collect();
            let weight: f64 = row.iter().map(|&(j, a)| a * v[j]).sum();
            let lhs: f64 = lifted.terms.iter().map(|&(j, a)| a * v[j]).sum();
            assert!(weight > 5.0 || lhs <= lifted.rhs + 1e-12, "{v:?}");
        }
    }
}
