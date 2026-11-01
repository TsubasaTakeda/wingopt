//! 主双対内点法の初期点([`StartingPoint`]):`z = s = 1, y = 0`(ベース)か、Mehrotra の初期点(発展形)。
//!
//! Mehrotra の初期点は、等式を満たす最小ノルムの点 `z̃ = Mᵀ (M Mᵀ)⁻¹ b` と、双対の最小二乗解
//! `y = (M Mᵀ)⁻¹ M c`、`s̃ = c − Mᵀ y` を、正になるよう全成分を同じだけずらしたもの(相補性も揃える)。
//! 説明と数式は `docs/book/src/techniques/lp/ipm.md`。関連:`primal_dual.rs`(使う側)、`cholesky.rs`。

use super::form::IpmForm;
use super::primal_dual::sub;
use super::{cholesky, dot};

/// 主双対内点法の初期点の選び方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartingPoint {
    /// `z = s = 1`、`y = 0`(ベース)。
    Ones,
    /// Mehrotra の初期点(最小ノルムの解を正の側へずらす)。
    Mehrotra,
}

/// 初期点 (z, y, s) を作る。Mehrotra の点が作れない(相補性が 0 など)ときは `Ones` と同じ点にする。
pub(super) fn initial(form: &IpmForm, rule: StartingPoint) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let ones = || {
        (
            vec![1.0; form.cols()],
            vec![0.0; form.rows],
            vec![1.0; form.cols()],
        )
    };
    if rule == StartingPoint::Ones || form.rows == 0 {
        return ones();
    }
    // M Mᵀ を一度だけ分解し、主と双対の最小二乗解を求める
    let mut factor = form.normal_matrix(&vec![1.0; form.cols()]);
    cholesky::factor(&mut factor, form.rows);
    let mut multiplier = form.b.clone();
    cholesky::solve(&factor, form.rows, &mut multiplier);
    let primal = form.mul_t(&multiplier);
    let mut dual = form.mul(&form.c);
    cholesky::solve(&factor, form.rows, &mut dual);
    let slack = sub(&form.c, &form.mul_t(&dual));

    // 正の側へずらす:δ = max(−1.5 min, 0)
    let shift = |v: &[f64]| (-1.5 * v.iter().copied().fold(f64::INFINITY, f64::min)).max(0.0);
    let (dz, ds) = (shift(&primal), shift(&slack));
    let primal: Vec<f64> = primal.iter().map(|v| v + dz).collect();
    let slack: Vec<f64> = slack.iter().map(|v| v + ds).collect();
    // 相補性を揃える:δ̂_z = ½ zᵀs / Σ s、δ̂_s = ½ zᵀs / Σ z
    let product = dot(&primal, &slack);
    let (sum_z, sum_s): (f64, f64) = (primal.iter().sum(), slack.iter().sum());
    if !(product > 0.0 && sum_z > 0.0 && sum_s > 0.0 && product.is_finite()) {
        return ones();
    }
    let (hz, hs) = (0.5 * product / sum_s, 0.5 * product / sum_z);
    (
        primal.iter().map(|v| v + hz).collect(),
        dual,
        slack.iter().map(|v| v + hs).collect(),
    )
}
