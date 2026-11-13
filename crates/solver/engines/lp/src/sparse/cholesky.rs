//! 正規方程式の行列 `N = M diag(d) Mᵀ` の疎な Cholesky 分解 `P N Pᵀ = L Lᵀ`([`SparseCholesky`])と、その解法。
//!
//! 並べ替え(最小次数、`ordering.rs`)と L の非ゼロの位置(記号分解)は作るときに 1 回だけ求め、`d` が変わるたびに値だけを
//! 左から見た(left-looking)列ごとの消去で計算し直す。N は作らず、M の列から直接足し込む。最後の全てつながった節点は
//! 密な塊にして `dense_cholesky.rs` で分解する。説明と数式は `docs/book/src/techniques/lp/normal-equations.md`。
//! 関連:`../ipm/normal.rs`(使う側)、`../tolerance.rs`。

use super::outer_batch::OuterBatch;
use super::{dense_cholesky, ordering};
use crate::tolerance::{CHOLESKY_HUGE_PIVOT, CHOLESKY_TINY_PIVOT};

/// M の列を、並べ替えた行の番号で持ったもの(列 `c` は `start[c]..start[c + 1]` の行 `row` と値 `value`。行の昇順)。
struct Columns {
    start: Vec<usize>,
    row: Vec<usize>,
    value: Vec<f64>,
}

impl Columns {
    /// 列 `c` の (行, 値) の並び。
    fn entries(&self, c: usize) -> (&[usize], &[f64]) {
        let range = self.start[c]..self.start[c + 1];
        (&self.row[range.clone()], &self.value[range])
    }
}

/// 疎な Cholesky 分解。添字は並べ替えた後の番号(段 `k` = 元の行 `order[k]`)。段 `dense` より前の列は疎に、
/// 後ろの塊(t × t、t = 行の数 − `dense`)は密に持つ。
pub(crate) struct SparseCholesky {
    /// 段 `k` で消す元の行。
    order: Vec<usize>,
    /// 密な塊が始まる段。
    dense: usize,
    /// M の列(並べ替えた行の昇順)。
    cols: Columns,
    /// 並べ替えた行ごとの (M の列, 値)。
    rows: Vec<Vec<(usize, f64)>>,
    /// 疎な列 `k` の対角より下の非ゼロ:`start[k]..start[k + 1]` の行 `index` と値 `value`(行の昇順)。
    start: Vec<usize>,
    index: Vec<usize>,
    value: Vec<f64>,
    /// 疎な列の対角。
    diag: Vec<f64>,
    /// 密な塊の L(t × t、行優先の下三角)。
    block: Vec<f64>,
}

impl SparseCholesky {
    /// 行が `rows` 本の M(列ごとの非ゼロの `(行, 値)`)について、並べ替えと記号分解をする。値は `factor` で入れる。
    pub(crate) fn analyze(rows: usize, cols: &[&[(usize, f64)]]) -> Self {
        let mut by_row: Vec<Vec<usize>> = vec![Vec::new(); rows];
        for (c, col) in cols.iter().enumerate() {
            for &(i, _) in *col {
                by_row[i].push(c);
            }
        }
        let elimination = ordering::minimum_degree(adjacency(rows, cols, &by_row));
        let mut position = vec![0; rows];
        for (k, &i) in elimination.order.iter().enumerate() {
            position[i] = k;
        }
        let mut start = vec![0];
        let mut index = Vec::new();
        for pattern in &elimination.pattern {
            let mut column: Vec<usize> = pattern.iter().map(|&i| position[i]).collect();
            column.sort_unstable();
            index.extend(column);
            start.push(index.len());
        }
        let mut permuted = Columns {
            start: vec![0],
            row: Vec::new(),
            value: Vec::new(),
        };
        let mut by_position: Vec<Vec<(usize, f64)>> = vec![Vec::new(); rows];
        for (c, col) in cols.iter().enumerate() {
            let mut col: Vec<(usize, f64)> = col.iter().map(|&(i, a)| (position[i], a)).collect();
            col.sort_unstable_by_key(|&(k, _)| k);
            for (k, a) in col {
                by_position[k].push((c, a));
                permuted.row.push(k);
                permuted.value.push(a);
            }
            permuted.start.push(permuted.row.len());
        }
        let (dense, nonzeros) = (elimination.dense_from, index.len());
        let t = rows - dense;
        Self {
            order: elimination.order,
            dense,
            cols: permuted,
            rows: by_position,
            start,
            index,
            value: vec![0.0; nonzeros],
            diag: vec![0.0; dense],
            block: vec![0.0; t * t],
        }
    }

    /// `N = M diag(d) Mᵀ` を分解する(`d` は M の列ごと)。対角が非常に小さくなったら、その向きを捨てるため対角を
    /// 大きな値に置き換える(密な分解と同じ扱い)。
    pub(crate) fn factor(&mut self, d: &[f64]) {
        let (n, dense) = (self.order.len(), self.dense);
        let t = n - dense;
        let mut work = vec![0.0; n];
        // 密な塊:M の列ごとに d_c a aᵀ を足し、疎な列を消すたびに L(塊, j) L(塊, j)ᵀ を引き、最後に密に分解する
        self.block.fill(0.0);
        let mut batch = OuterBatch::new(t);
        for (c, &dc) in d.iter().enumerate() {
            let (rows, values) = self.cols.entries(c);
            let tail = rows.partition_point(|&i| i < dense);
            let l = (&rows[tail..], &values[tail..]);
            subtract(&mut self.block, (t, dense), &mut batch, l, -dc, &mut work);
        }
        // 段 j で、L(j, k) ≠ 0 の疎な列 k の一覧。next[k] は列 k の、次に使う非ゼロの位置
        let mut pending: Vec<Vec<usize>> = vec![Vec::new(); dense];
        let mut next = self.start[..dense].to_vec();
        for j in 0..dense {
            scatter_column(&self.rows, &self.cols, j, d, |i, v| work[i] += v);
            // 前の列 k の寄与 L(j:, k) L(j, k) を引く
            for k in std::mem::take(&mut pending[j]) {
                let p = next[k];
                let l_jk = self.value[p];
                work[j] -= l_jk * l_jk;
                for q in p + 1..self.start[k + 1] {
                    work[self.index[q]] -= self.value[q] * l_jk;
                }
                next[k] = p + 1;
                if p + 1 < self.start[k + 1] && self.index[p + 1] < dense {
                    pending[self.index[p + 1]].push(k);
                }
            }
            let pivot = if work[j] <= CHOLESKY_TINY_PIVOT {
                CHOLESKY_HUGE_PIVOT
            } else {
                work[j]
            };
            let l_jj = pivot.sqrt();
            self.diag[j] = l_jj;
            work[j] = 0.0;
            let (begin, end) = (self.start[j], self.start[j + 1]);
            for q in begin..end {
                let i = self.index[q];
                self.value[q] = work[i] / l_jj;
                work[i] = 0.0;
            }
            if begin < end && self.index[begin] < dense {
                pending[self.index[begin]].push(j);
            }
            // 塊の行の非ゼロ(列の末尾)で、塊を更新する
            let tail = begin + self.index[begin..end].partition_point(|&i| i < dense);
            let l = (&self.index[tail..end], &self.value[tail..end]);
            subtract(&mut self.block, (t, dense), &mut batch, l, 1.0, &mut work);
        }
        batch.flush(&mut self.block);
        dense_cholesky::factor(&mut self.block, t);
    }

    /// 分解済みの L で `N v = r` を解き、`r` を `v` で上書きする。
    pub(crate) fn solve(&self, r: &mut [f64]) {
        let (n, dense) = (self.order.len(), self.dense);
        let mut y: Vec<f64> = self.order.iter().map(|&i| r[i]).collect();
        // L y' = y(前進):疎な列 → 密な塊
        for j in 0..dense {
            y[j] /= self.diag[j];
            let v = y[j];
            for q in self.start[j]..self.start[j + 1] {
                y[self.index[q]] -= self.value[q] * v;
            }
        }
        dense_cholesky::forward(&self.block, n - dense, &mut y[dense..]);
        // Lᵀ v = y'(後退):密な塊 → 疎な列
        dense_cholesky::backward(&self.block, n - dense, &mut y[dense..]);
        for j in (0..dense).rev() {
            let mut v = y[j];
            for q in self.start[j]..self.start[j + 1] {
                v -= self.value[q] * y[self.index[q]];
            }
            y[j] = v / self.diag[j];
        }
        for (&i, v) in self.order.iter().zip(y) {
            r[i] = v;
        }
    }
}

/// 密な塊(t × t、元の行 `dense` から)から `weight · l lᵀ` を引く。`l` が塊の行の半分以上を埋めるなら束に
/// 溜め(まとめて引く。`outer_batch.rs`)、そうでなければすぐに引く。
fn subtract(
    block: &mut [f64],
    (t, dense): (usize, usize),
    batch: &mut OuterBatch,
    (rows, values): (&[usize], &[f64]),
    weight: f64,
    work: &mut [f64],
) {
    if 2 * rows.len() > t {
        batch.push(block, dense, (rows, values), weight);
    } else {
        dense_cholesky::subtract_outer(block, t, dense, (rows, values), weight, work);
    }
}

/// N の列 `j` の対角とその下の値を `add(行, 値)` で渡す:M の列 c が行 j を含むなら `d_c a_jc a_ic`
/// (`rows` は並べ替えた行ごとの M の列。列の行は昇順なので、後ろから j まで)。
fn scatter_column(
    rows: &[Vec<(usize, f64)>],
    cols: &Columns,
    j: usize,
    d: &[f64],
    mut add: impl FnMut(usize, f64),
) {
    for &(c, a_jc) in &rows[j] {
        let scale = d[c] * a_jc;
        let (col_rows, col_values) = cols.entries(c);
        let below = col_rows.partition_point(|&i| i < j);
        for (&i, &a_ic) in col_rows[below..].iter().zip(&col_values[below..]) {
            add(i, scale * a_ic);
        }
    }
}

/// N の非ゼロのグラフ:行 p と q は、同じ M の列に現れるならつながる。節点ごとに昇順の隣(自分を除く)。
fn adjacency(rows: usize, cols: &[&[(usize, f64)]], by_row: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut mark = vec![usize::MAX; rows];
    (0..rows)
        .map(|p| {
            mark[p] = p;
            let mut adj = Vec::new();
            for &c in &by_row[p] {
                for &(q, _) in cols[c] {
                    if mark[q] != p {
                        mark[q] = p;
                        adj.push(q);
                    }
                }
                // 全ての行とつながったら、残りの列を見ても変わらない(密な M で O(m² n) にしない)
                if adj.len() + 1 == rows {
                    break;
                }
            }
            adj.sort_unstable();
            adj
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::SparseCholesky;

    /// 小さな M で、疎な分解の解が `M D Mᵀ v = r` を満たす(疎な列と密な塊の両方を通る)。
    #[test]
    fn solves_normal_equations() {
        let cols = [
            vec![(0, 1.0), (2, 2.0)],
            vec![(1, -1.0)],
            vec![(0, 3.0), (1, 1.0), (3, 1.0)],
            vec![(2, 1.0), (3, -2.0)],
            vec![(3, 1.0)],
            vec![(4, 2.0), (5, 1.0)],
            vec![(5, 1.0)],
        ];
        let d = [1.0, 2.0, 0.5, 3.0, 1.5, 0.7, 2.0];
        let slices: Vec<&[(usize, f64)]> = cols.iter().map(Vec::as_slice).collect();
        let mut chol = SparseCholesky::analyze(6, &slices);
        chol.factor(&d);
        let r = [1.0, -2.0, 0.5, 3.0, 0.25, -1.0];
        let mut v = r;
        chol.solve(&mut v);
        // N v を列から計算して r と比べる
        let mut nv = [0.0; 6];
        for (col, dc) in cols.iter().zip(d) {
            let t: f64 = col.iter().map(|&(i, a)| a * v[i]).sum();
            for &(i, a) in col {
                nv[i] += dc * a * t;
            }
        }
        for (a, b) in nv.iter().zip(r) {
            assert!((a - b).abs() < 1e-12, "{nv:?} != {r:?}");
        }
    }
}
