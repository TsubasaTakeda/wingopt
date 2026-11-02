//! 主双対内点法の初期点([`StartingPoint`]):`z = s = w = t = 1, y = 0`(ベース)か、Mehrotra の初期点(発展形)。
//!
//! Mehrotra の初期点は、等式を満たす最小ノルムの点 `z̃ = Mᵀ (M Mᵀ)⁻¹ b`(上限までの余裕 `w̃ = u − z̃`)と、双対の
//! 最小二乗解 `y = (M Mᵀ)⁻¹ M c`、`s̃ = c − Mᵀ y`(`t̃ = 0`)を、正になるよう全成分を同じだけずらしたもの(相補性も揃える)。
//! 説明と数式は `docs/book/src/techniques/lp/ipm.md`。関連:`primal_dual.rs`(使う側)、`normal.rs`。

use super::dot;
use super::form::IpmForm;
use super::normal::Normal;
use super::primal_dual::{Point, sub};

/// 主双対内点法の初期点の選び方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartingPoint {
    /// `z = s = 1`、`y = 0`(ベース)。
    Ones,
    /// Mehrotra の初期点(最小ノルムの解を正の側へずらす)。
    Mehrotra,
}

/// 初期点を作る(正規方程式の分解に `normal` を使う)。Mehrotra の点が作れない(相補性が 0 など)ときは `Ones` と
/// 同じ点にする。
pub(super) fn initial(form: &IpmForm, rule: StartingPoint, normal: &mut Normal) -> Point {
    let bounded = form.bounded.len();
    let ones = || Point {
        primal: vec![1.0; form.cols()],
        dual: vec![0.0; form.rows],
        dual_slack: vec![1.0; form.cols()],
        upper_slack: vec![1.0; bounded],
        upper_dual: vec![1.0; bounded],
    };
    if rule == StartingPoint::Ones || form.rows == 0 {
        return ones();
    }
    // M Mᵀ を一度だけ分解し、主と双対の最小二乗解を求める
    normal.factor(form, &vec![1.0; form.cols()]);
    let mut multiplier = form.b.clone();
    normal.solve(&mut multiplier);
    let primal = form.mul_t(&multiplier);
    let mut dual = form.mul(&form.c);
    normal.solve(&mut dual);
    let slack = sub(&form.c, &form.mul_t(&dual));
    let room: Vec<f64> = form
        .bounded
        .iter()
        .zip(&form.upper)
        .map(|(&j, u)| u - primal[j])
        .collect();
    let upper_dual = vec![0.0; bounded];

    // 正の側へずらす:δ = max(−1.5 min, 0)(主は z と w、双対は s と t をまとめて)
    let shift = |a: &[f64], b: &[f64]| {
        let least = a.iter().chain(b).copied().fold(f64::INFINITY, f64::min);
        (-1.5 * least).max(0.0)
    };
    let (dz, ds) = (shift(&primal, &room), shift(&slack, &upper_dual));
    let moved = |v: &[f64], by: f64| -> Vec<f64> { v.iter().map(|x| x + by).collect() };
    let (primal, room) = (moved(&primal, dz), moved(&room, dz));
    let (slack, upper_dual) = (moved(&slack, ds), moved(&upper_dual, ds));
    // 相補性を揃える:δ̂_z = ½ (zᵀs + wᵀt) / Σ (s, t)、δ̂_s = ½ (zᵀs + wᵀt) / Σ (z, w)
    let product = dot(&primal, &slack) + dot(&room, &upper_dual);
    let sum_z: f64 = primal.iter().chain(&room).sum();
    let sum_s: f64 = slack.iter().chain(&upper_dual).sum();
    if !(product > 0.0 && sum_z > 0.0 && sum_s > 0.0 && product.is_finite()) {
        return ones();
    }
    let (hz, hs) = (0.5 * product / sum_s, 0.5 * product / sum_z);
    Point {
        primal: moved(&primal, hz),
        dual,
        dual_slack: moved(&slack, hs),
        upper_slack: moved(&room, hz),
        upper_dual: moved(&upper_dual, hs),
    }
}
