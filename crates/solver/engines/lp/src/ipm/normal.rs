//! 正規方程式 `M D Mᵀ v = r` を解く部品 [`Normal`]。解き方は [`LinearSolver`] で選ぶ:密な Cholesky 分解
//! (`../sparse/dense_cholesky.rs`、ベース)か、疎な Cholesky 分解(`../sparse/cholesky.rs`。並べ替えと記号分解は作るときに 1 回だけ)。
//! 説明は `docs/book/src/techniques/lp/normal-equations.md`。関連:`form.rs`、`primal_dual.rs`、`affine.rs`、`start.rs`。

use super::form::IpmForm;
use crate::sparse::{SparseCholesky, dense_cholesky};

/// 内点法の正規方程式の解き方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinearSolver {
    /// 密な行列(m × m)を作って Cholesky 分解する。
    Dense,
    /// 疎な Cholesky 分解(最小次数の並べ替え)。
    Sparse,
}

/// 正規方程式の分解(同じ `D` で何度でも解ける)。
pub(super) enum Normal {
    /// 密な L(行優先の下三角)と次数。
    Dense { l: Vec<f64>, rows: usize },
    /// 疎な L。
    Sparse(Box<SparseCholesky>),
}

impl Normal {
    /// 形 `form` の正規方程式を `kind` で解く準備をする(疎なら並べ替えと記号分解)。値は `factor` で入れる。
    pub(super) fn new(form: &IpmForm, kind: LinearSolver) -> Self {
        match kind {
            LinearSolver::Dense => Self::Dense {
                l: Vec::new(),
                rows: form.rows,
            },
            LinearSolver::Sparse => Self::Sparse(Box::new(SparseCholesky::analyze(
                form.rows,
                &form.columns(),
            ))),
        }
    }

    /// `M diag(d) Mᵀ` を分解する。
    pub(super) fn factor(&mut self, form: &IpmForm, d: &[f64]) {
        match self {
            Self::Dense { l, rows } => {
                *l = form.normal_matrix(d);
                dense_cholesky::factor(l, *rows);
            }
            Self::Sparse(chol) => chol.factor(d),
        }
    }

    /// 分解済みの行列で `M D Mᵀ v = r` を解き、`r` を `v` で上書きする。
    pub(super) fn solve(&self, r: &mut [f64]) {
        match self {
            Self::Dense { l, rows } => dense_cholesky::solve(l, *rows, r),
            Self::Sparse(chol) => chol.solve(r),
        }
    }
}
