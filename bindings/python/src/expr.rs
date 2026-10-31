//! 線形式の配列 `ExprArray`(スカラー・ベクトル・行列)。和・定数倍・行列積・転置・総和・取り出しを Rust で計算する。
//!
//! 各要素は疎な線形式で、要素を行優先に並べた CSR(開始位置・変数・係数)と要素ごとの定数項で持つ。
//! Python 側の `wingopt/expr.py` が演算子を受け持つ。関連:`model.rs`(制約・目的項への追加)。

use pyo3::prelude::*;
use wingopt_ir::VarId;

use crate::errors;
use crate::model::LinearExpr;

/// 線形式の配列。`shape` は `[]`(スカラー)・`[n]`・`[m, n]`。
#[pyclass(module = "wingopt._core", frozen)]
#[derive(Clone)]
pub struct ExprArray {
    shape: Vec<usize>,
    start: Vec<usize>,
    var: Vec<u32>,
    coef: Vec<f64>,
    constant: Vec<f64>,
}

impl ExprArray {
    /// 要素 `i` の定数項。
    pub(crate) fn constant_at(&self, i: usize) -> f64 {
        self.constant[i]
    }

    pub(crate) fn size(&self) -> usize {
        self.constant.len()
    }

    pub(crate) fn terms(&self, i: usize) -> impl Iterator<Item = (u32, f64)> + '_ {
        let range = self.start[i]..self.start[i + 1];
        self.var[range.clone()]
            .iter()
            .copied()
            .zip(self.coef[range].iter().copied())
    }

    /// 要素ごとに (項, 定数項) を作る関数から配列を作る。
    fn build(
        shape: Vec<usize>,
        size: usize,
        mut element: impl FnMut(usize, &mut Vec<(u32, f64)>) -> f64,
    ) -> Self {
        let mut out = Self {
            shape,
            start: vec![0],
            var: Vec::new(),
            coef: Vec::new(),
            constant: Vec::with_capacity(size),
        };
        let mut terms = Vec::new();
        for i in 0..size {
            terms.clear();
            let c = element(i, &mut terms);
            for &(v, a) in terms.iter().filter(|(_, a)| *a != 0.0) {
                out.var.push(v);
                out.coef.push(a);
            }
            out.start.push(out.var.len());
            out.constant.push(c);
        }
        out
    }

    /// 2 次元として見たときの (行数, 列数)。ベクトルは列ベクトル (n, 1) とみなす。
    fn as_matrix(&self) -> (usize, usize) {
        match self.shape.as_slice() {
            [] => (1, 1),
            [n] => (*n, 1),
            [m, n, ..] => (*m, *n),
        }
    }
}

/// 行列 `values`(行優先、`rows × cols`)の形を確かめる。
fn check_matrix(values: &[f64], rows: usize, cols: usize) -> PyResult<()> {
    if values.len() == rows * cols {
        Ok(())
    } else {
        Err(errors::build(format!(
            "行列の要素数 {} が {rows}×{cols} と合いません",
            values.len()
        )))
    }
}

#[pymethods]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 は Python のリストを所有した Vec でしか受け取れない"
)]
impl ExprArray {
    /// 変数 ID の並び(行優先)から、各要素が 1 つの変数である配列を作る。
    #[staticmethod]
    fn from_vars(ids: Vec<u32>, shape: Vec<usize>) -> PyResult<Self> {
        if shape.iter().product::<usize>() != ids.len() {
            return Err(errors::build("変数の数が形と合いません"));
        }
        let size = ids.len();
        Ok(Self::build(shape, size, |i, t| {
            t.push((ids[i], 1.0));
            0.0
        }))
    }

    /// 定数の配列を作る。
    #[staticmethod]
    fn constant(values: Vec<f64>, shape: Vec<usize>) -> PyResult<Self> {
        if shape.iter().product::<usize>() != values.len() {
            return Err(errors::build("定数の数が形と合いません"));
        }
        let size = values.len();
        Ok(Self::build(shape, size, |i, _| values[i]))
    }

    #[getter]
    fn shape(&self) -> Vec<usize> {
        self.shape.clone()
    }

    /// 要素ごとの和 `self + other`。形が同じか、どちらかがスカラーなら足せる。
    fn add(&self, other: &ExprArray) -> PyResult<Self> {
        let (a, b) = (self, other);
        let shape = if a.shape == b.shape || b.size() == 1 {
            a.shape.clone()
        } else if a.size() == 1 {
            b.shape.clone()
        } else {
            return Err(errors::build(format!(
                "形 {:?} と {:?} は足せません",
                a.shape, b.shape
            )));
        };
        let size = shape.iter().product();
        let pick = |x: &ExprArray, i: usize| if x.size() == 1 { 0 } else { i };
        Ok(Self::build(shape, size, |i, t| {
            let (ia, ib) = (pick(a, i), pick(b, i));
            t.extend(a.terms(ia));
            t.extend(b.terms(ib));
            a.constant[ia] + b.constant[ib]
        }))
    }

    /// 要素ごとの定数倍。`factors` は 1 個(全体)か、要素と同じ数。
    fn scale(&self, factors: Vec<f64>) -> PyResult<Self> {
        if factors.len() != 1 && factors.len() != self.size() {
            return Err(errors::build("掛ける定数の数が形と合いません"));
        }
        let f = |i: usize| {
            if factors.len() == 1 {
                factors[0]
            } else {
                factors[i]
            }
        };
        Ok(Self::build(self.shape.clone(), self.size(), |i, t| {
            t.extend(self.terms(i).map(|(v, a)| (v, a * f(i))));
            self.constant[i] * f(i)
        }))
    }

    /// 行列積 `A @ self`(`A` は `rows × cols` の定数行列、`self` は `cols` 行)。
    /// 結果の要素 `(r, j)` は `Σ_k A[r, k] · self[k, j]`。
    fn matmul_left(&self, matrix: Vec<f64>, rows: usize, cols: usize) -> PyResult<Self> {
        check_matrix(&matrix, rows, cols)?;
        let (inner, width) = self.as_matrix();
        if inner != cols {
            return Err(errors::build(format!(
                "行列積の形が合いません: {rows}×{cols} @ {:?}",
                self.shape
            )));
        }
        let shape = if self.shape.len() <= 1 {
            vec![rows]
        } else {
            vec![rows, width]
        };
        Ok(Self::build(shape, rows * width, |index, terms| {
            let (row, col) = (index / width, index % width);
            let mut constant = 0.0;
            for k in (0..cols).filter(|&k| matrix[row * cols + k] != 0.0) {
                let factor = matrix[row * cols + k];
                let source = k * width + col;
                terms.extend(self.terms(source).map(|(v, x)| (v, factor * x)));
                constant += factor * self.constant[source];
            }
            constant
        }))
    }

    /// 行列積 `self @ A`(`self` は `rows` 列、`A` は `rows × cols` の定数行列)。ベクトルは行ベクトルとみなす。
    /// 結果の要素 `(r, j)` は `Σ_k self[r, k] · A[k, j]`。
    fn matmul_right(&self, matrix: Vec<f64>, rows: usize, cols: usize) -> PyResult<Self> {
        check_matrix(&matrix, rows, cols)?;
        let (height, inner) = match self.shape.as_slice() {
            [len] => (1, *len),
            _ => self.as_matrix(),
        };
        if inner != rows {
            return Err(errors::build(format!(
                "行列積の形が合いません: {:?} @ {rows}×{cols}",
                self.shape
            )));
        }
        let shape = if self.shape.len() <= 1 {
            vec![cols]
        } else {
            vec![height, cols]
        };
        Ok(Self::build(shape, height * cols, |index, terms| {
            let (row, col) = (index / cols, index % cols);
            let mut constant = 0.0;
            for k in (0..rows).filter(|&k| matrix[k * cols + col] != 0.0) {
                let factor = matrix[k * cols + col];
                let source = row * inner + k;
                terms.extend(self.terms(source).map(|(v, x)| (v, factor * x)));
                constant += factor * self.constant[source];
            }
            constant
        }))
    }

    /// 転置。ベクトルとスカラーはそのまま。
    fn transpose(&self) -> Self {
        let [m, n] = self.shape[..] else {
            return self.clone();
        };
        Self::build(vec![n, m], m * n, |i, t| {
            let (j, p) = (i / m, i % m);
            t.extend(self.terms(p * n + j));
            self.constant[p * n + j]
        })
    }

    /// 全要素の和(スカラー)。
    fn sum(&self) -> Self {
        Self::build(Vec::new(), 1, |_, t| {
            (0..self.size()).for_each(|i| t.extend(self.terms(i)));
            self.constant.iter().sum()
        })
    }

    /// 行優先の添字 `indices` の要素を取り出し、形 `shape` の配列にする。
    fn select(&self, indices: Vec<usize>, shape: Vec<usize>) -> PyResult<Self> {
        if indices.iter().any(|&i| i >= self.size()) {
            return Err(errors::build("添字が範囲外です"));
        }
        let count = indices.len();
        Ok(Self::build(shape, count, |i, t| {
            t.extend(self.terms(indices[i]));
            self.constant[indices[i]]
        }))
    }

    /// 変数の値 `values`(`VarId` の添字順)を代入した各要素の値(行優先)。
    fn evaluate(&self, values: Vec<f64>) -> PyResult<Vec<f64>> {
        (0..self.size())
            .map(|i| {
                self.terms(i).try_fold(self.constant[i], |acc, (v, a)| {
                    let x = values
                        .get(v as usize)
                        .ok_or_else(|| errors::build("値の数が足りません"))?;
                    Ok(acc + a * x)
                })
            })
            .collect()
    }

    /// 要素 `i` の線形式(制約・目的項への追加に使う)。
    fn element(&self, i: usize) -> PyResult<LinearExpr> {
        if i >= self.size() {
            return Err(errors::build("添字が範囲外です"));
        }
        let terms = self.terms(i).map(|(v, a)| (VarId(v), a));
        Ok(LinearExpr::from_inner(
            wingopt_modeler::LinearExpr::from_terms(terms, self.constant[i]),
        ))
    }

    fn __len__(&self) -> usize {
        self.shape.first().copied().unwrap_or(1)
    }
}
