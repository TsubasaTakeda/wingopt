//! 疎な正方行列の LU 分解([`LuFactors`])と、それを使う連立方程式の解法(FTRAN `B x = b`・BTRAN `Bᵀ y = c`)。
//!
//! 右から見た(right-looking)消去で、枢軸は Markowitz の数 (行の非ゼロ − 1)(列の非ゼロ − 1) が最小のものを、
//! 列の最大の `LU_PIVOT_THRESHOLD` 倍以上の大きさから選ぶ(閾値つきの部分ピボット)。説明と数式は
//! `docs/book/src/techniques/lp/basis-factorization.md`。関連:`../simplex/basis/factored.rs`(使う側)、`../tolerance.rs`。

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::tolerance::{LU_PIVOT_THRESHOLD, SINGULAR_PIVOT};

/// 疎なベクトルの非ゼロの (添字, 値) の並び。
type Entries = Vec<(usize, f64)>;

/// LU 分解。`k` 番目の枢軸は行 `pivot_row[k]`・列(位置)`pivot_pos[k]`。
pub(crate) struct LuFactors {
    m: usize,
    pivot_row: Vec<usize>,
    pivot_pos: Vec<usize>,
    /// `k` 番目の消去で、行 `i` から枢軸行の `l` 倍を引いた (行 i, l)。
    lower: Vec<Vec<(usize, f64)>>,
    /// `k` 番目の枢軸行の、枢軸以外の (位置, 値)。位置は後で枢軸になる列だけ。
    upper: Vec<Vec<(usize, f64)>>,
    /// `k` 番目の枢軸の値。
    diag: Vec<f64>,
}

/// 消去の途中の行列(まだ枢軸になっていない行と列だけ)。
struct Active {
    /// 列ごとの (行, 値)。
    cols: Vec<Vec<(usize, f64)>>,
    /// 行ごとの列(位置)の並び。
    rows: Vec<Vec<usize>>,
    row_done: Vec<bool>,
    col_done: Vec<bool>,
    /// 非ゼロの数が最小の列・行を取り出すための山(古い値は取り出すときに捨てる)。
    col_heap: BinaryHeap<Reverse<(usize, usize)>>,
    row_heap: BinaryHeap<Reverse<(usize, usize)>>,
}

impl LuFactors {
    /// 位置 `k` の列 `column(k)`(非ゼロの `(行, 値)`)を並べた m × m の行列を分解する。特異なら `None`。
    pub(crate) fn factor(m: usize, column: impl Fn(usize) -> Vec<(usize, f64)>) -> Option<Self> {
        let mut active = Active::new(m, column);
        let mut lu = Self {
            m,
            pivot_row: Vec::with_capacity(m),
            pivot_pos: Vec::with_capacity(m),
            lower: Vec::with_capacity(m),
            upper: Vec::with_capacity(m),
            diag: Vec::with_capacity(m),
        };
        for _ in 0..m {
            let (p, q) = active.choose_pivot()?;
            let (pivot, lower, upper) = active.eliminate(p, q);
            lu.pivot_row.push(p);
            lu.pivot_pos.push(q);
            lu.diag.push(pivot);
            lu.lower.push(lower);
            lu.upper.push(upper);
        }
        Some(lu)
    }

    /// `B x = b` を解く。`b` は行の順、返す `x` は位置の順。
    pub(crate) fn solve(&self, mut b: Vec<f64>) -> Vec<f64> {
        for k in 0..self.m {
            let v = b[self.pivot_row[k]];
            if v != 0.0 {
                for &(i, l) in &self.lower[k] {
                    b[i] -= l * v;
                }
            }
        }
        let mut x = vec![0.0; self.m];
        for k in (0..self.m).rev() {
            let mut s = b[self.pivot_row[k]];
            for &(j, u) in &self.upper[k] {
                s -= u * x[j];
            }
            x[self.pivot_pos[k]] = s / self.diag[k];
        }
        x
    }

    /// `Bᵀ y = c` を解く。`c` は位置の順、返す `y` は行の順。
    pub(crate) fn solve_transposed(&self, mut c: Vec<f64>) -> Vec<f64> {
        // Uᵀ z = c(枢軸の順に前から)
        let mut z = vec![0.0; self.m];
        for k in 0..self.m {
            let v = c[self.pivot_pos[k]] / self.diag[k];
            z[k] = v;
            if v != 0.0 {
                for &(j, u) in &self.upper[k] {
                    c[j] -= u * v;
                }
            }
        }
        // Lᵀ y = z(枢軸の順に後ろから)
        let mut y = vec![0.0; self.m];
        for k in (0..self.m).rev() {
            let mut s = z[k];
            for &(i, l) in &self.lower[k] {
                s -= l * y[i];
            }
            y[self.pivot_row[k]] = s;
        }
        y
    }
}

impl Active {
    fn new(m: usize, column: impl Fn(usize) -> Vec<(usize, f64)>) -> Self {
        let cols: Vec<Vec<(usize, f64)>> = (0..m)
            .map(|k| column(k).into_iter().filter(|&(_, v)| v != 0.0).collect())
            .collect();
        let mut rows = vec![Vec::new(); m];
        for (k, col) in cols.iter().enumerate() {
            for &(i, _) in col {
                rows[i].push(k);
            }
        }
        let col_heap = cols
            .iter()
            .enumerate()
            .map(|(k, c)| Reverse((c.len(), k)))
            .collect();
        let row_heap = rows
            .iter()
            .enumerate()
            .map(|(i, r)| Reverse((r.len(), i)))
            .collect();
        Self {
            cols,
            rows,
            row_done: vec![false; m],
            col_done: vec![false; m],
            col_heap,
            row_heap,
        }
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
