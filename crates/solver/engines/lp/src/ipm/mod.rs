//! 内点法:標準形を `M z = b, z ≥ 0` の形に変換し、選んだ方式で解いて標準形の値に戻す。
//!
//! 方式はアフィンスケーリング法(`affine.rs`、ベース。上限は常に行で足す)・主双対パス追跡法(`path.rs`)・Mehrotra の予測子・修正子法
//! (`mehrotra.rs`。主双対の部品は `primal_dual.rs`、初期点は `start.rs`)。どれも正規方程式
//! `M D Mᵀ Δy = r` を解く。解き方(密・疎な Cholesky 分解)は `normal.rs`。関連:`form.rs`、`../run.rs`。

mod affine;
mod form;
mod mehrotra;
mod normal;
mod path;
mod primal_dual;
mod start;

use form::IpmForm;
pub use form::UpperBounds;
pub use normal::LinearSolver;
pub use start::StartingPoint;

use crate::IpmOptions;
use crate::run::{Limits, Run};
use crate::standard_form::StandardForm;

/// 内点法の方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// 主問題のアフィンスケーリング法(2 段階)。
    AffineScaling,
    /// 主双対パス追跡法(中心化の係数は固定)。
    PathFollowing,
    /// Mehrotra の予測子・修正子法(σ を自動で決め、2 次の補正項を足す)。
    Mehrotra,
}

/// 標準形を内点法で解く。段階が切り替わるたびに `on_phase(名前, 反復回数)` を呼ぶ。
pub(crate) fn solve(
    sf: &StandardForm,
    options: IpmOptions,
    limits: &Limits<'_>,
    on_phase: impl FnMut(&str, u64),
) -> Run {
    // アフィンスケーリング法は主問題だけを扱うので、上限は行で足す(対角の項で扱うのは主双対法)
    let upper_bounds = match options.method {
        Method::AffineScaling => UpperBounds::Rows,
        Method::PathFollowing | Method::Mehrotra => options.upper_bounds,
    };
    let form = IpmForm::from_standard(sf, upper_bounds);
    let (start, solver) = (options.starting_point, options.linear_solver);
    let (outcome, z, iterations) = match options.method {
        Method::AffineScaling => affine::solve(&form, solver, limits, on_phase),
        Method::PathFollowing => path::solve(&form, start, solver, limits, on_phase),
        Method::Mehrotra => mehrotra::solve(&form, start, solver, limits, on_phase),
    };
    Run {
        outcome,
        x: form.recover(&z),
        iterations,
        basis: None,
        reduced: None,
    }
}

/// 最大値ノルム。
fn norm_inf(v: &[f64]) -> f64 {
    v.iter().fold(0.0, |m, x| m.max(x.abs()))
}

/// 内積。
fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// `x + α dx ≥ 0` を保つ最大の α(`dx` に負の成分が無ければ +∞)。
fn max_step(x: &[f64], dx: &[f64]) -> f64 {
    x.iter()
        .zip(dx)
        .filter(|(_, d)| **d < 0.0)
        .map(|(x, d)| x / -d)
        .fold(f64::INFINITY, f64::min)
}

/// `v ← v + α d`。
fn axpy(v: &mut [f64], alpha: f64, d: &[f64]) {
    for (x, dx) in v.iter_mut().zip(d) {
        *x += alpha * dx;
    }
}
