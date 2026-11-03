//! 疎な正方行列の LU 分解([`LuFactors`])と、それを使う連立方程式の解法(FTRAN `B x = b`・BTRAN `Bᵀ y = c`)。
//!
//! 枢軸は、先に三角の部分(列か行に非ゼロが 1 つだけ残るもの。埋まりも値の更新も無い)を数え上げで取り
//! (`lu_triangular.rs`)、残りの核を Markowitz の数で選んで消去する(`lu_markowitz.rs`)。L・U は枢軸の順の番号で
//! 平たく持ち、列と行の両方の向きを持つ(解き方は `lu_solve.rs`)。説明と数式は
//! `docs/book/src/techniques/lp/basis-factorization.md`。関連:`../simplex/basis/factored.rs`(使う側)。

use super::{lu_markowitz, lu_triangular};

/// 疎なベクトルの並び。`k` 番目は `entries[start[k]..start[k + 1]]`。
pub(super) struct Packed {
    start: Vec<usize>,
    entries: Vec<(usize, f64)>,
}

impl Packed {
    fn with_capacity(lists: usize) -> Self {
        let mut start = Vec::with_capacity(lists + 1);
        start.push(0);
        Self {
            start,
            entries: Vec::new(),
        }
    }

    /// 並びを 1 つ足す。
    fn push(&mut self, list: impl IntoIterator<Item = (usize, f64)>) {
        self.entries.extend(list);
        self.start.push(self.entries.len());
    }

    /// `fill` が後ろに足した要素のうち、0 でないものを並びとして 1 つ足す。
    fn push_nonzeros(&mut self, fill: impl FnOnce(&mut Vec<(usize, f64)>)) {
        let begin = self.entries.len();
        fill(&mut self.entries);
        let mut kept = begin;
        for at in begin..self.entries.len() {
            if self.entries[at].1 != 0.0 {
                self.entries[kept] = self.entries[at];
                kept += 1;
            }
        }
        self.entries.truncate(kept);
        self.start.push(kept);
    }

    /// `k` 番目の並び。
    pub(super) fn get(&self, k: usize) -> &[(usize, f64)] {
        &self.entries[self.start[k]..self.start[k + 1]]
    }

    /// 並びの数。
    pub(super) fn lists(&self) -> usize {
        self.start.len() - 1
    }

    /// 添字 `j` を `map[j]` に付け替える。
    fn remap(&mut self, map: &[usize]) {
        for entry in &mut self.entries {
            entry.0 = map[entry.0];
        }
    }

    /// 転置:`k` 番目の並びの `(j, v)` を、`j` 番目の並びの `(k, v)` にする(`n` は転置した並びの数)。
    pub(super) fn transpose(&self, n: usize) -> Self {
        let mut start = vec![0; n + 1];
        for &(j, _) in &self.entries {
            start[j + 1] += 1;
        }
        for j in 0..n {
            start[j + 1] += start[j];
        }
        let mut next = start.clone();
        let mut entries = vec![(0, 0.0); self.entries.len()];
        for k in 0..self.lists() {
            for &(j, v) in self.get(k) {
                entries[next[j]] = (k, v);
                next[j] += 1;
            }
        }
        Self { start, entries }
    }
}

/// 消去の手順:`k` 番目の枢軸の行・位置・値と、L の列 `(行, l)`・U の行 `(位置, u)`(元の添字のまま)。
pub(super) struct Steps {
    row: Vec<usize>,
    pos: Vec<usize>,
    diag: Vec<f64>,
    lower: Packed,
    upper: Packed,
}

impl Steps {
    fn with_capacity(m: usize) -> Self {
        Self {
            row: Vec::with_capacity(m),
            pos: Vec::with_capacity(m),
            diag: Vec::with_capacity(m),
            lower: Packed::with_capacity(m),
            upper: Packed::with_capacity(m),
        }
    }

    /// 行 `p`・位置 `q` の枢軸(値 `value`)で消去した。`lower` は行 i から枢軸行の l 倍を引いた `(i, l)`、
    /// `upper` は枢軸行の残りの `(位置, u)`。
    pub(super) fn pivot(
        &mut self,
        (p, q, value): (usize, usize, f64),
        lower: impl IntoIterator<Item = (usize, f64)>,
        upper: impl IntoIterator<Item = (usize, f64)>,
    ) {
        self.row.push(p);
        self.pos.push(q);
        self.diag.push(value);
        self.lower.push(lower);
        self.upper.push(upper);
    }
}

/// LU 分解。添字は枢軸の順の番号 `k`(行 `row[k]`・位置 `pos[k]`)。解き方は `lu_solve.rs`。
pub(crate) struct LuFactors {
    pub(super) row: Vec<usize>,
    pub(super) pos: Vec<usize>,
    /// 行 → 枢軸の番号(`row` の逆)。
    pub(super) row_order: Vec<usize>,
    /// 位置 → 枢軸の番号(`pos` の逆)。
    pub(super) pos_order: Vec<usize>,
    pub(super) diag: Vec<f64>,
    /// L の列:`k` 番目の消去で、番号 `k' > k` の行から `k` 番目の枢軸行の `l` 倍を引いた `(k', l)`。
    pub(super) l_cols: Packed,
    /// L の行(`l_cols` の転置):`(k' < k, l)`。
    pub(super) l_rows: Packed,
    /// U の行:`k` 番目の枢軸行の、枢軸以外の `(k' > k, u)`。
    pub(super) u_rows: Packed,
    /// U の列(`u_rows` の転置):`(k' < k, u)`。
    pub(super) u_cols: Packed,
}

impl LuFactors {
    /// L・U と対角の非ゼロの数(解くときの手間の目安)。
    pub(crate) fn nonzeros(&self) -> usize {
        self.l_cols.entries.len() + self.u_rows.entries.len() + self.diag.len()
    }

    /// 位置 `k` の列を並べた m × m の行列を分解する。`column(k, out)` は列 `k` の `(行, 値)` を `out` の後ろに足す
    /// (列ごとに Vec を作らない)。特異なら `None`。
    pub(crate) fn factor(m: usize, column: impl Fn(usize, &mut Vec<(usize, f64)>)) -> Option<Self> {
        let mut cols = Packed::with_capacity(m);
        for k in 0..m {
            cols.push_nonzeros(|out| column(k, out));
        }
        let mut steps = Steps::with_capacity(m);
        let remaining = lu_triangular::take(&cols, &mut steps);
        lu_markowitz::eliminate(&cols, &remaining, &mut steps)?;
        let (mut row_order, mut pos_order) = (vec![0; m], vec![0; m]);
        for k in 0..m {
            row_order[steps.row[k]] = k;
            pos_order[steps.pos[k]] = k;
        }
        let Steps {
            row,
            pos,
            diag,
            lower: mut l_cols,
            upper: mut u_rows,
        } = steps;
        l_cols.remap(&row_order);
        u_rows.remap(&pos_order);
        Some(Self {
            row,
            pos,
            row_order,
            pos_order,
            diag,
            l_rows: l_cols.transpose(m),
            l_cols,
            u_cols: u_rows.transpose(m),
            u_rows,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::LuFactors;
    use crate::sparse::SparseVector;

    fn solve(lu: &LuFactors, b: Vec<f64>) -> Vec<f64> {
        let mut x = SparseVector::from_dense(b);
        lu.solve_sparse(&mut x);
        x.into_dense()
    }

    fn solve_transposed(lu: &LuFactors, c: Vec<f64>) -> Vec<f64> {
        let mut y = SparseVector::from_dense(c);
        lu.solve_transposed_sparse(&mut y);
        y.into_dense()
    }

    /// 三角の部分(スラックの列と、行に 1 つだけの要素)と、密な 3 × 3 の核を混ぜた 6 × 6 の行列(列の並び)。
    fn columns() -> Vec<Vec<(usize, f64)>> {
        vec![
            vec![(0, 2.0), (3, 1.0)],
            vec![(1, -1.0)],
            vec![(2, 4.0), (3, 1.0), (4, 2.0)],
            vec![(3, 3.0), (4, 1.0), (5, -2.0)],
            vec![(3, 1.0), (4, 5.0), (5, 1.0)],
            vec![(0, 1.0), (3, -1.0), (4, 2.0), (5, 6.0)],
        ]
    }

    fn multiply(cols: &[Vec<(usize, f64)>], x: &[f64]) -> Vec<f64> {
        let mut b = vec![0.0; cols.len()];
        for (k, col) in cols.iter().enumerate() {
            for &(i, v) in col {
                b[i] += v * x[k];
            }
        }
        b
    }

    #[test]
    fn solves_both_directions() {
        let cols = columns();
        let lu = LuFactors::factor(cols.len(), |k, out| out.extend_from_slice(&cols[k])).unwrap();
        let x = [1.0, -2.0, 0.5, 3.0, 0.0, -1.5];
        for (got, want) in solve(&lu, multiply(&cols, &x)).iter().zip(x) {
            assert!((got - want).abs() < 1e-12, "{got} != {want}");
        }
        // Bᵀ y = c:c_k = Σ_i B_ik y_i
        let y = [0.5, 1.0, -1.0, 2.0, -0.5, 0.25];
        let c: Vec<f64> = cols
            .iter()
            .map(|col| col.iter().map(|&(i, v)| v * y[i]).sum())
            .collect();
        for (got, want) in solve_transposed(&lu, c).iter().zip(y) {
            assert!((got - want).abs() < 1e-12, "{got} != {want}");
        }
    }

    /// 三角の部分が無い疎な行列(巡回する 2 本対角)は、Markowitz の消去を通っても正しく解ける。
    #[test]
    fn sparse_nucleus_goes_through_markowitz() {
        let size = 12;
        let cols: Vec<Vec<(usize, f64)>> = (0..size)
            .map(|k| vec![(k, 3.0), ((k + 1) % size, 1.0)])
            .collect();
        let lu = LuFactors::factor(size, |k, out| out.extend_from_slice(&cols[k])).unwrap();
        let x: Vec<f64> = (0..size)
            .map(|k| f64::from(u32::try_from(k).unwrap()) - 4.5)
            .collect();
        for (got, want) in solve(&lu, multiply(&cols, &x)).iter().zip(&x) {
            assert!((got - want).abs() < 1e-12, "{got} != {want}");
        }
    }

    #[test]
    fn singular_matrix_is_rejected() {
        let mut cols = columns();
        cols[4] = cols[3].iter().map(|&(i, v)| (i, 2.0 * v)).collect();
        assert!(LuFactors::factor(cols.len(), |k, out| out.extend_from_slice(&cols[k])).is_none());
    }
}
