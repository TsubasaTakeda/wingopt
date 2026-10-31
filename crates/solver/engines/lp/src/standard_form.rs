//! IR の `Model` から単体法の標準形を作る:`A x − s = 0`、全変数(構造変数 x とスラック s)に上下限。
//!
//! スラック `s_i = a_i·x` の上下限が行 `i` の上下限になる。無効グループの行と上下限が両方 ±∞ の行は使わない。
//! 費用は最小化の向きに揃えて持つ(最大化は符号を反転)。関連:`solver.rs`、`simplex.rs`。

use wingopt_ir::{Model, Sense};

/// 単体法の標準形。変数は構造変数 `0..n` とスラック `n..n+m` の順に並ぶ。
pub(crate) struct StandardForm {
    /// 行の数 m(使う行だけ)。
    pub(crate) rows: usize,
    /// 構造変数の数 n。
    pub(crate) structurals: usize,
    /// 構造変数の列(CSC)。
    col_start: Vec<usize>,
    col_row: Vec<usize>,
    col_val: Vec<f64>,
    /// 全変数の下限・上限。
    pub(crate) lower: Vec<f64>,
    pub(crate) upper: Vec<f64>,
    /// 全変数の費用(最小化の向き。スラックは 0)。
    pub(crate) cost: Vec<f64>,
    /// 目的の定数項(元の向き)。
    constant: f64,
    /// 元の向きへの符号(最小化は +1、最大化は -1)。
    sense_sign: f64,
}

impl StandardForm {
    /// モデルから標準形を作る。辞書式目的が 2 レベル以上ならエラー(このエンジンは 1 レベルだけ扱う)。
    pub(crate) fn from_model(model: &Model) -> Result<Self, String> {
        let n = model.vars.len();
        let lin = &model.linear;
        let used: Vec<usize> = (0..lin.len())
            .filter(|&i| {
                let row = lin.row(i);
                let active = model.groups.active[row.group.index()];
                active && (row.lower.is_finite() || row.upper.is_finite())
            })
            .collect();

        let mut counts = vec![0usize; n + 1];
        for &i in &used {
            for v in lin.row(i).vars {
                counts[v.index() + 1] += 1;
            }
        }
        let mut col_start = counts;
        for j in 0..n {
            col_start[j + 1] += col_start[j];
        }
        let mut next = col_start.clone();
        let nnz = col_start[n];
        let (mut col_row, mut col_val) = (vec![0; nnz], vec![0.0; nnz]);
        let (mut lower, mut upper) = (model.vars.lb.clone(), model.vars.ub.clone());
        for (r, &i) in used.iter().enumerate() {
            let row = lin.row(i);
            for (v, &a) in row.vars.iter().zip(row.coefs) {
                let k = next[v.index()];
                (col_row[k], col_val[k]) = (r, a);
                next[v.index()] += 1;
            }
            lower.push(row.lower);
            upper.push(row.upper);
        }

        let obj = &model.objective;
        let sense_sign = if obj.sense == Sense::Maximize {
            -1.0
        } else {
            1.0
        };
        let mut cost = vec![0.0; n + used.len()];
        let mut constant = 0.0;
        match obj.levels.as_slice() {
            [] => {}
            [level] => {
                for &(term, w) in &level.weights {
                    let (vars, coefs) = obj.terms.rows.row(term.index());
                    for (v, &a) in vars.iter().zip(coefs) {
                        cost[v.index()] += sense_sign * w * a;
                    }
                    constant += w * obj.terms.constant[term.index()];
                }
            }
            _ => return Err("wingopt.lp は辞書式目的の 1 レベルだけを扱います".to_owned()),
        }
        Ok(Self {
            rows: used.len(),
            structurals: n,
            col_start,
            col_row,
            col_val,
            lower,
            upper,
            cost,
            constant,
            sense_sign,
        })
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

    /// 列 `j` と密なベクトル `y` の内積 `y·a_j`。
    pub(crate) fn dot_column(&self, j: usize, y: &[f64]) -> f64 {
        let mut sum = 0.0;
        self.for_each_in_column(j, |i, a| sum += y[i] * a);
        sum
    }

    /// 構造変数の値 `x[..n]` での目的値(元の向き、定数項込み)。
    pub(crate) fn objective_value(&self, x: &[f64]) -> f64 {
        let c_x: f64 = (0..self.structurals).map(|j| self.cost[j] * x[j]).sum();
        self.sense_sign * c_x + self.constant
    }
}
