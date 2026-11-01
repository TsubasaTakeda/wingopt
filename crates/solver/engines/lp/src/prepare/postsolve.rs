//! postsolve:縮小した LP の解から、元の LP の変数の値を戻す([`Postsolve`])。
//!
//! presolve は変数を固定するか上下限を締めるだけなので、固定した値と、残した変数の元の添字を持てば戻せる。
//! 関連:`presolve.rs`、`mod.rs`。

/// 元へ戻す情報。
pub(crate) struct Postsolve {
    /// 元の変数ごとの固定値(固定していなければ `None`)。
    fixed: Vec<Option<f64>>,
    /// 縮小した LP の変数 `k` の、元の添字。
    kept: Vec<usize>,
}

impl Postsolve {
    pub(super) fn new(fixed: Vec<Option<f64>>, kept: Vec<usize>) -> Self {
        Self { fixed, kept }
    }

    /// 縮小した LP の解 `reduced` から、元の LP の全変数の値を作る。
    pub(crate) fn restore(&self, reduced: &[f64]) -> Vec<f64> {
        let mut x: Vec<f64> = self.fixed.iter().map(|v| v.unwrap_or(0.0)).collect();
        for (&j, &v) in self.kept.iter().zip(reduced) {
            x[j] = v;
        }
        x
    }
}
