//! LU 分解の核(三角の部分を取った残り)の消去:右から見た(right-looking)消去で、枢軸は Markowitz の数
//! (行の非ゼロ − 1)(列の非ゼロ − 1) が最小のものを、列の最大の `LU_PIVOT_THRESHOLD` 倍以上の大きさから選ぶ
//! (閾値つきの部分ピボット)。残りの行列の非ゼロが `LU_DENSE_PERCENT` % を超えたら、密な消去(`lu_dense.rs`)に
//! 切り替える。関連:`lu.rs`(使う側)、`lu_triangular.rs`(前の段)、`../tolerance.rs`。

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::lu::{Packed, Steps};
use super::lu_dense;
use super::lu_triangular::Remaining;
use crate::tolerance::{LU_DENSE_PERCENT, LU_PIVOT_THRESHOLD, SINGULAR_PIVOT};

/// 疎なベクトルの非ゼロの (添字, 値) の並び。
type Entries = Vec<(usize, f64)>;

/// 消去の途中の行列(まだ枢軸になっていない行と列だけ)。
struct Active {
    /// 列ごとの (行, 値)。
    cols: Vec<Entries>,
    /// 行ごとの列(位置)の並び。
    rows: Vec<Vec<usize>>,
    row_done: Vec<bool>,
    col_done: Vec<bool>,
    /// 非ゼロの数が最小の列・行を取り出すための山(古い値は取り出すときに捨てる)。
    col_heap: BinaryHeap<Reverse<(usize, usize)>>,
    row_heap: BinaryHeap<Reverse<(usize, usize)>>,
    /// 残りの行列の非ゼロの数。
    nonzeros: usize,
}

/// 列 `cols` のうち `remaining` に残った行と列を消去し、`steps` に足す。特異なら `None`。
pub(super) fn eliminate(cols: &Packed, remaining: &Remaining, steps: &mut Steps) -> Option<()> {
    let left = remaining.col_done.iter().filter(|&&d| !d).count();
    if left == 0 {
        return Some(());
    }
    let mut active = Active::new(cols, remaining);
    for done in 0..left {
        let size = left - done;
        if active.nonzeros * 100 > LU_DENSE_PERCENT * size * size {
            let (rows, cols, dense) = active.into_dense();
            return lu_dense::eliminate(&rows, &cols, dense, steps);
        }
        let (p, q) = active.choose_pivot()?;
        let (pivot, lower, upper) = active.eliminate(p, q);
        steps.pivot((p, q, pivot), lower, upper);
    }
    Some(())
}

impl Active {
    fn new(all: &Packed, remaining: &Remaining) -> Self {
        let m = all.lists();
        let mut cols = vec![Vec::new(); m];
        let mut rows = vec![Vec::new(); m];
        for (k, col) in cols.iter_mut().enumerate() {
            if remaining.col_done[k] {
                continue;
            }
            *col = all
                .get(k)
                .iter()
                .filter(|&&(i, _)| !remaining.row_done[i])
                .copied()
                .collect();
            for &(i, _) in col.iter() {
                rows[i].push(k);
            }
        }
        let col_heap = (0..m)
            .filter(|&k| !remaining.col_done[k])
            .map(|k| Reverse((cols[k].len(), k)))
            .collect();
        let row_heap = (0..m)
            .filter(|&i| !remaining.row_done[i])
            .map(|i| Reverse((rows[i].len(), i)))
            .collect();
        let nonzeros = cols.iter().map(Vec::len).sum();
        Self {
            cols,
            rows,
            nonzeros,
            row_done: remaining.row_done.clone(),
            col_done: remaining.col_done.clone(),
            col_heap,
            row_heap,
        }
    }

    /// 残りの (行, 列, 行優先の密な行列)。
    fn into_dense(self) -> (Vec<usize>, Vec<usize>, Vec<f64>) {
        let rows: Vec<usize> = (0..self.row_done.len())
            .filter(|&i| !self.row_done[i])
            .collect();
        let cols: Vec<usize> = (0..self.col_done.len())
            .filter(|&k| !self.col_done[k])
            .collect();
        let mut local = vec![0; self.row_done.len()];
        for (at, &i) in rows.iter().enumerate() {
            local[i] = at;
        }
        let size = cols.len();
        let mut dense = vec![0.0; rows.len() * size];
        for (at, &k) in cols.iter().enumerate() {
            for &(i, v) in &self.cols[k] {
                dense[local[i] * size + at] = v;
            }
        }
        (rows, cols, dense)
    }

    /// 非ゼロの数が最小のまだ使っていない列(山の古い値を捨てながら)。
    fn min_col(&mut self) -> Option<usize> {
        while let Some(&Reverse((len, k))) = self.col_heap.peek() {
            if !self.col_done[k] && self.cols[k].len() == len {
                return Some(k);
            }
            self.col_heap.pop();
        }
        None
    }

    /// 非ゼロの数が最小のまだ使っていない行。
    fn min_row(&mut self) -> Option<usize> {
        while let Some(&Reverse((len, i))) = self.row_heap.peek() {
            if !self.row_done[i] && self.rows[i].len() == len {
                return Some(i);
            }
            self.row_heap.pop();
        }
        None
    }

    /// 枢軸 (行, 列)。非ゼロの数が最小の列と最小の行を候補にし、閾値を満たす中で Markowitz の数が最小のもの。
    /// 列が空(残りの行列が特異)なら `None`。
    fn choose_pivot(&mut self) -> Option<(usize, usize)> {
        let mut best: Option<(usize, usize, usize)> = None;
        let mut consider = |cost: usize, i: usize, k: usize| {
            if best.is_none_or(|(c, _, _)| cost < c) {
                best = Some((cost, i, k));
            }
        };
        if let Some(k) = self.min_col() {
            let col = &self.cols[k];
            let largest = col.iter().fold(0.0f64, |m, &(_, v)| m.max(v.abs()));
            for &(i, v) in col {
                if v.abs() >= LU_PIVOT_THRESHOLD * largest && v.abs() > SINGULAR_PIVOT {
                    consider((self.rows[i].len() - 1) * (col.len() - 1), i, k);
                }
            }
        }
        if let Some(i) = self.min_row() {
            for &k in &self.rows[i] {
                let col = &self.cols[k];
                let largest = col.iter().fold(0.0f64, |m, &(_, v)| m.max(v.abs()));
                let v = col.iter().find(|&&(r, _)| r == i).map_or(0.0, |&(_, v)| v);
                if v.abs() >= LU_PIVOT_THRESHOLD * largest && v.abs() > SINGULAR_PIVOT {
                    consider((self.rows[i].len() - 1) * (col.len() - 1), i, k);
                }
            }
        }
        best.map(|(_, i, k)| (i, k))
    }

    /// 枢軸 (p, q) で消去し、(枢軸の値, L の列, U の行) を返す。
    fn eliminate(&mut self, p: usize, q: usize) -> (f64, Entries, Entries) {
        let col_q = std::mem::take(&mut self.cols[q]);
        self.nonzeros -= col_q.len();
        let pivot = col_q
            .iter()
            .find(|&&(i, _)| i == p)
            .map_or(0.0, |&(_, v)| v);
        // 枢軸行の残り(U の行)。その列から行 p を外す
        let row_p = std::mem::take(&mut self.rows[p]);
        let mut upper = Vec::with_capacity(row_p.len());
        for &k in row_p.iter().filter(|&&k| k != q) {
            let col = &mut self.cols[k];
            if let Some(at) = col.iter().position(|&(i, _)| i == p) {
                upper.push((k, col.swap_remove(at).1));
                self.nonzeros -= 1;
            }
        }
        // 枢軸列の他の行を消去する(L の列)。埋まる(fill-in)ところは新しい非ゼロになる
        let mut lower = Vec::with_capacity(col_q.len());
        for &(i, v) in col_q.iter().filter(|&&(i, _)| i != p) {
            let l = v / pivot;
            lower.push((i, l));
            self.rows[i].retain(|&k| k != q);
            for &(k, u) in &upper {
                let col = &mut self.cols[k];
                if let Some(entry) = col.iter_mut().find(|(r, _)| *r == i) {
                    entry.1 -= l * u;
                } else {
                    col.push((i, -l * u));
                    self.nonzeros += 1;
                    self.rows[i].push(k);
                }
            }
            self.row_heap.push(Reverse((self.rows[i].len(), i)));
        }
        for &(k, _) in &upper {
            self.col_heap.push(Reverse((self.cols[k].len(), k)));
        }
        self.row_done[p] = true;
        self.col_done[q] = true;
        (pivot, lower, upper)
    }
}
