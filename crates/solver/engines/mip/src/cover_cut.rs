//! 被覆の切除平面([`separate`]、`mip.cover_cuts`):0-1 変数だけの行 `Σ a_j x_j ≤ b`(負の係数の変数は `1 − x_j` に
//! 置き換えて係数を正にする。`≥` の側は符号を変える)で、合わせると `b` を超える変数の集まり C(被覆)を選び、
//! 「C の全てを 1 にはできない」`Σ_{j∈C} x_j ≤ |C| − 1` を、LP 緩和の解 `x*` で破られていれば切除平面にする。
//! 説明は `docs/book/src/techniques/mip/cuts.md`。関連:`cuts.rs`(呼ぶ側)。

use wingopt_solver_lp::LpData;

use crate::tolerance::{CUT_VIOLATION, INTEGRALITY};

/// 切除平面 `Σ a_j x_j ≤ rhs`(係数は ±1)。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Cut {
    /// `(変数, 係数)`。変数の昇順。
    pub(crate) terms: Vec<(usize, f64)>,
    pub(crate) rhs: f64,
}

/// ナップサックの形の 1 項:変数、重み(正)、`1 − x_j` に置き換えたか。
struct Item {
    var: usize,
    weight: f64,
    flipped: bool,
}

/// 全ての行の両側から、`x` で破られる被覆の切除平面を探す。`binary(j)` は j が 0-1 変数か。
pub(crate) fn separate(data: &LpData, x: &[f64], binary: impl Fn(usize) -> bool) -> Vec<Cut> {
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
                && let Some(cut) = cover(row.clone().map(|(j, a)| (j, sign * a)), bound, x)
            {
                cuts.push(cut);
            }
        }
    }
    cuts
}

/// 1 本の `Σ a_j x_j ≤ bound` から、`x` で破られる被覆の切除平面を作る(無ければ `None`)。
fn cover(row: impl Iterator<Item = (usize, f64)>, bound: f64, x: &[f64]) -> Option<Cut> {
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
    // 広げる:被覆で最も重い変数以上に重い変数も、同じ切除平面に入れてよい
    let heaviest = chosen.iter().map(|it| it.weight).fold(0.0, f64::max);
    chosen.extend(rest.into_iter().filter(|it| it.weight >= heaviest));
    // z = x か 1 − x に戻す:Σ_{x} x − Σ_{1−x} x ≤ |C| − 1 − (置き換えた数)
    let flipped = chosen.iter().filter(|it| it.flipped).count();
    let mut terms: Vec<(usize, f64)> = chosen
        .iter()
        .map(|it| (it.var, if it.flipped { -1.0 } else { 1.0 }))
        .collect();
    terms.sort_by_key(|&(j, _)| j);
    Some(Cut {
        terms,
        rhs: to_f64(size) - 1.0 - to_f64(flipped),
    })
}

/// 変数の数を `f64` にする(行の長さなので小さい)。
fn to_f64(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::cover;

    #[test]
    fn violated_cover_is_found_and_minimal() {
        // 3 x0 + 3 x1 + 3 x2 + 1 x3 ≤ 5、x* = (0.9, 0.9, 0.2, 1):{0, 1} は被覆(6 > 5)で、0.9 + 0.9 > 1
        let x = [0.9, 0.9, 0.2, 1.0];
        let cut = cover(
            [(0, 3.0), (1, 3.0), (2, 3.0), (3, 1.0)].into_iter(),
            5.0,
            &x,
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
        let cut = cover([(0, 2.0), (1, -2.0)].into_iter(), 1.0, &x).unwrap();
        // x0 + (1 − x1) ≤ 1 → x0 − x1 ≤ 0
        assert_eq!(cut.terms, vec![(0, 1.0), (1, -1.0)]);
        assert!(cut.rhs.abs() < 1e-12);
    }
}
