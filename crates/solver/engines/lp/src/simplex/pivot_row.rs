//! 枢軸行 `α_r· = ρ_r A` の作業領域([`PivotRow`]):値と、非ゼロの位置の一覧を持つ。
//!
//! 列の多い問題では、枢軸行の非ゼロは全ての変数のごく一部なので、比の検定と被約費用の更新は非ゼロの位置だけを回す。
//! 前の反復で触れた位置だけを 0 に戻し、長さ n + m のベクトルを毎回 0 で埋めない。関連:`dual.rs`、`../standard_form.rs`。

use crate::sparse::SparseVector;
use crate::standard_form::StandardForm;

/// 枢軸行の値(全変数の長さ)と、非ゼロになりうる位置。
pub(super) struct PivotRow {
    values: Vec<f64>,
    touched: Vec<usize>,
    marked: Vec<bool>,
}

impl PivotRow {
    /// 全変数 `vars` 個の作業領域。
    pub(super) fn new(vars: usize) -> Self {
        Self {
            values: vec![0.0; vars],
            touched: Vec::new(),
            marked: vec![false; vars],
        }
    }

    /// `α_r· = ρ_r A` を作る(前の値は消す)。ρ の非ゼロの行だけを足し合わせる。
    pub(super) fn fill(&mut self, sf: &StandardForm, rho: &SparseVector) {
        for &j in &self.touched {
            self.values[j] = 0.0;
            self.marked[j] = false;
        }
        self.touched.clear();
        let (values, touched, marked) = (&mut self.values, &mut self.touched, &mut self.marked);
        sf.add_row_combination(rho.nonzeros(), |j, v| {
            if !marked[j] {
                marked[j] = true;
                touched.push(j);
            }
            values[j] += v;
        });
    }

    /// 値(全変数の長さ。非ゼロでない位置は 0)。
    pub(super) fn values(&self) -> &[f64] {
        &self.values
    }

    /// 非ゼロになりうる位置(順不同)。
    pub(super) fn nonzeros(&self) -> &[usize] {
        &self.touched
    }
}
