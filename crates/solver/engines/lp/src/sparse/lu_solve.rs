//! LU 分解を使う解き方:FTRAN `B x = b` と BTRAN `Bᵀ y = c`。右辺と結果は疎なベクトル([`SparseVector`])。
//!
//! 4 つの三角の解き方はどれも「値が 0 の枢軸を飛ばす」散布の形。右辺の非ゼロが少なければ(超疎)、右辺から
//! L・U のグラフをたどって非ゼロになりうる枢軸だけを求め(Gilbert–Peierls)、その枢軸だけを順に解く。多ければ
//! 全ての枢軸を順に回す。説明と数式は `docs/book/src/techniques/lp/basis-factorization.md`。関連:`lu.rs`、`vector.rs`。

use super::lu::{LuFactors, Packed};
use super::vector::SparseVector;
use crate::tolerance::HYPERSPARSE_DIVISOR;

impl LuFactors {
    /// `B x = b` をその場で解く(`x` は行の順の `b` を受け取り、位置の順の `x` になる)。
    pub(crate) fn solve_sparse(&self, x: &mut SparseVector) {
        x.relabel(|i| self.row_order[i]);
        triangular(x, &self.l_cols, None, true);
        triangular(x, &self.u_cols, Some(&self.diag), false);
        x.relabel(|k| self.pos[k]);
    }

    /// `Bᵀ y = c` をその場で解く(`y` は位置の順の `c` を受け取り、行の順の `y` になる)。
    pub(crate) fn solve_transposed_sparse(&self, y: &mut SparseVector) {
        y.relabel(|j| self.pos_order[j]);
        triangular(y, &self.u_rows, Some(&self.diag), true);
        triangular(y, &self.l_rows, None, false);
        y.relabel(|k| self.row[k]);
    }
}

/// 三角の連立方程式を、枢軸の番号の昇順(`ascending`)か降順に解く。枢軸 `k` の値を(`diag` があれば割って)
/// 確定させ、`lists.get(k)` の `(k', a)` に `w[k'] -= a w[k]` と散らす(`k'` は必ず後で解く枢軸)。
fn triangular(w: &mut SparseVector, lists: &Packed, diag: Option<&[f64]>, ascending: bool) {
    let step = |w: &mut SparseVector, k: usize| {
        let mut v = w.values()[k];
        if v == 0.0 {
            return;
        }
        if let Some(d) = diag {
            v /= d[k];
            w.set(k, v);
        }
        for &(j, a) in lists.get(k) {
            w.add(j, -a * v);
        }
    };
    let m = w.len();
    if w.index().len() * HYPERSPARSE_DIVISOR > m {
        if ascending {
            (0..m).for_each(|k| step(w, k));
        } else {
            (0..m).rev().for_each(|k| step(w, k));
        }
        return;
    }
    // 超疎:右辺の非ゼロから散らす先をたどった枢軸だけが非ゼロになりうる。番号の順が解く順になる
    let mut stack = w.index().to_vec();
    while let Some(k) = stack.pop() {
        for &(j, _) in lists.get(k) {
            if w.mark(j) {
                stack.push(j);
            }
        }
    }
    w.sort_index(ascending);
    for t in 0..w.index().len() {
        let k = w.index()[t];
        step(w, k);
    }
}

#[cfg(test)]
mod tests {
    use super::super::lu::LuFactors;
    use super::super::vector::SparseVector;

    /// 下二重対角(在庫のつながりのような鎖)に、スラックを混ぜた m × m の行列(列の並び)。
    fn chain(m: usize) -> Vec<Vec<(usize, f64)>> {
        (0..m)
            .map(|k| {
                if k % 7 == 3 {
                    vec![(k, -1.0)]
                } else if k + 1 < m {
                    vec![(k, 2.0), (k + 1, -1.0)]
                } else {
                    vec![(k, 2.0)]
                }
            })
            .collect()
    }

    /// 単位ベクトルの右辺(超疎の経路)で、FTRAN・BTRAN の答えが式を満たす。
    #[test]
    fn hypersparse_solves_match_dense() {
        let size = 60;
        let cols = chain(size);
        let lu = LuFactors::factor(size, |k, out| out.extend_from_slice(&cols[k])).unwrap();
        for row in [0, 5, 31, size - 1] {
            let unit = |at: usize| if at == row { 1.0 } else { 0.0 };
            // B x = e_row を確かめる
            let mut solution = SparseVector::new(size);
            solution.set(row, 1.0);
            lu.solve_sparse(&mut solution);
            let mut product = vec![0.0; size];
            for (k, col) in cols.iter().enumerate() {
                for &(i, v) in col {
                    product[i] += v * solution.values()[k];
                }
            }
            for (at, got) in product.iter().enumerate() {
                assert!((got - unit(at)).abs() < 1e-12, "row {row}, {at}: {got}");
            }
            // Bᵀ y = e_row を確かめる(列 k と y の内積)
            let mut dual = SparseVector::new(size);
            dual.set(row, 1.0);
            lu.solve_transposed_sparse(&mut dual);
            for (k, col) in cols.iter().enumerate() {
                let dot: f64 = col.iter().map(|&(i, v)| v * dual.values()[i]).sum();
                assert!((dot - unit(k)).abs() < 1e-12, "row {row}, {k}: {dot}");
            }
        }
    }
}
