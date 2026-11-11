//! [`LpData`] から単体法の標準形を作る:`A x − s = 0`、全変数(構造変数 x とスラック s)に上下限。
//!
//! スラック `s_i = a_i·x` の上下限が行 `i` の上下限になる。費用は最小化の向き(`LpData` のまま)。係数は列ごと(CSC)と
//! 行ごと(CSR)の両方で持ち、枢軸行 `ρᵀ A` は ρ の非ゼロの行だけから作る。関連:`problem.rs`、`simplex/`、`ipm/form.rs`。

use crate::LpData;
use crate::sparse::SparseVector;

/// 単体法の標準形。変数は構造変数 `0..n` とスラック `n..n+m` の順に並ぶ。
pub(crate) struct StandardForm {
    /// 行の数 m。
    pub(crate) rows: usize,
    /// 構造変数の数 n。
    pub(crate) structurals: usize,
    /// 構造変数の列(CSC)。
    col_start: Vec<usize>,
    col_row: Vec<usize>,
    col_val: Vec<f64>,
    /// 構造変数の行(CSR)。
    row_start: Vec<usize>,
    row_col: Vec<usize>,
    row_val: Vec<f64>,
    /// 全変数の下限・上限。
    pub(crate) lower: Vec<f64>,
    pub(crate) upper: Vec<f64>,
    /// 全変数の費用(最小化の向き。スラックは 0)。
    pub(crate) cost: Vec<f64>,
}

impl StandardForm {
    /// LP から標準形を作る(行の CSR を列の CSC に組み替え、スラックを足す)。
    pub(crate) fn from_data(data: &LpData) -> Self {
        let (n, m) = (data.vars(), data.rows_len());
        let mut col_start = vec![0usize; n + 1];
        for v in &data.rows.var {
            col_start[v.index() + 1] += 1;
        }
        for j in 0..n {
            col_start[j + 1] += col_start[j];
        }
        let mut next = col_start.clone();
        let nnz = col_start[n];
        let (mut col_row, mut col_val) = (vec![0; nnz], vec![0.0; nnz]);
        for i in 0..m {
            for (j, a) in data.row_terms(i) {
                (col_row[next[j]], col_val[next[j]]) = (i, a);
                next[j] += 1;
            }
        }
        let mut lower = data.lower.clone();
        lower.extend_from_slice(&data.row_lower);
        let mut upper = data.upper.clone();
        upper.extend_from_slice(&data.row_upper);
        let mut cost = data.cost.clone();
        cost.resize(n + m, 0.0);
        let row_col = data.rows.var.iter().map(|v| v.index()).collect();
        Self {
            rows: m,
            structurals: n,
            col_start,
            col_row,
            col_val,
            row_start: data.rows.start.clone(),
            row_col,
            row_val: data.rows.coef.clone(),
            lower,
            upper,
            cost,
        }
    }

    /// 全変数の数 n + m。
    pub(crate) fn vars(&self) -> usize {
        self.structurals + self.rows
    }

    /// 変数 `j` の列の非ゼロ要素 `(行, 値)` を順に渡す。スラック `n + i` の列は `-e_i`。
    pub(crate) fn for_each_in_column(&self, j: usize, mut f: impl FnMut(usize, f64)) {
        if j < self.structurals {
            for k in self.col_start[j]..self.col_start[j + 1] {
                f(self.col_row[k], self.col_val[k]);
            }
        } else {
            f(j - self.structurals, -1.0);
        }
    }

    /// 制約の行列の非ゼロの数(スラックを除く)。
    pub(crate) fn nonzeros(&self) -> usize {
        self.row_start.last().copied().unwrap_or(0)
    }

    /// `ρᵀ A` を作る手間の見積もり:ρ の非ゼロの行の非ゼロの数(とスラック)の合計。
    pub(crate) fn row_combination_size(&self, rho: &SparseVector) -> usize {
        rho.index()
            .iter()
            .map(|&i| self.row_start[i + 1] - self.row_start[i] + 1)
            .sum()
    }

    /// `ρᵀ A` の項 `(変数 j, ρ_i a_ij)` を、ρ の非ゼロ `(行 i, ρ_i)` について順に渡す(同じ j が何度も来る)。
    pub(crate) fn add_row_combination(
        &self,
        rho: impl Iterator<Item = (usize, f64)>,
        mut add: impl FnMut(usize, f64),
    ) {
        let n = self.structurals;
        for (i, r) in rho {
            for k in self.row_start[i]..self.row_start[i + 1] {
                add(self.row_col[k], r * self.row_val[k]);
            }
            // スラック n + i の列は −e_i
            add(n + i, -r);
        }
    }

    /// 列 `j` と密なベクトル `y` の内積 `y·a_j`。
    pub(crate) fn dot_column(&self, j: usize, y: &[f64]) -> f64 {
        let mut sum = 0.0;
        self.for_each_in_column(j, |i, a| sum += y[i] * a);
        sum
    }
}
