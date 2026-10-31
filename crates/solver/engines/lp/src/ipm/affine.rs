//! アフィンスケーリング法(主問題だけの、最も単純な内点法)。2 段階で解く。
//!
//! 現在の内点 x で変数を X = diag(x) により尺度変換し、変換後の空間で費用の最急降下方向を {M d = 0} へ射影して進む。
//! 第 1 段階は人工変数 1 本で実行可能な内点を作り、第 2 段階で本来の目的を最小化する。
//! 説明と数式は `docs/book/src/techniques/lp/ipm.md`。関連:`mod.rs`、`form.rs`、`cholesky.rs`。

use super::form::IpmForm;
use super::{axpy, cholesky, dot, max_step, norm_inf};
use crate::run::{Limits, LpStatus};
use crate::tolerance::{AFFINE_STEP_FRACTION, IPM_ITERATION_CAP, IPM_TOLERANCE};

/// 1 反復の結果。
enum Step {
    /// 進んだ。
    Moved,
    /// 収束した(射影した方向が十分小さい)。
    Converged,
    /// 費用が下がり続ける向きに、どこまでも進める。
    Unbounded,
}

/// アフィンスケーリング法で解き、(結末, z, 反復回数) を返す。
pub(super) fn solve(
    form: &IpmForm,
    limits: &Limits<'_>,
    mut on_phase: impl FnMut(&str, u64),
) -> (LpStatus, Vec<f64>, u64) {
    let n = form.cols();
    let mut iterations = 0;
    // 第 1 段階:z = 1 から始め、残差 r = b − M·1 の列を持つ人工変数 a(初期値 1)を足して a を最小化する
    let ones = vec![1.0; n];
    let residual: Vec<f64> = form
        .b
        .iter()
        .zip(form.mul(&ones))
        .map(|(b, m)| b - m)
        .collect();
    let mut z = ones;
    let feasible_enough = IPM_TOLERANCE * (1.0 + norm_inf(&form.b));
    if norm_inf(&residual) > feasible_enough {
        on_phase("ipm.affine_scaling.phase1", iterations);
        let aug = form.with_column(&residual);
        let mut x = z.clone();
        x.push(1.0);
        let mut cost = vec![0.0; n + 1];
        cost[n] = 1.0;
        loop {
            // 第 2 段階の補正の閾値より 1 桁小さいずれまで下げてから抜ける
            if x[n] * norm_inf(&residual) <= 0.1 * feasible_enough {
                break;
            }
            if let Some(stop) = limits.check(iterations, IPM_ITERATION_CAP) {
                return (stop, x[..n].to_vec(), iterations);
            }
            iterations += 1;
            match step(&aug, &cost, &mut x) {
                Step::Moved => {}
                // 収束したとき、人工変数が許容内まで下がっていれば実行可能な内点が得られている
                Step::Converged if x[n] * norm_inf(&residual) <= feasible_enough => break,
                // 人工変数を 0 にできないまま止まった:実行可能な点が無い
                Step::Converged | Step::Unbounded => {
                    return (LpStatus::Infeasible, x[..n].to_vec(), iterations);
                }
            }
        }
        x.truncate(n);
        z = x;
    }
    on_phase("ipm.affine_scaling.phase2", iterations);
    loop {
        if let Some(stop) = limits.check(iterations, IPM_ITERATION_CAP) {
            return (stop, z, iterations);
        }
        iterations += 1;
        match step(form, &form.c, &mut z) {
            Step::Moved => {}
            Step::Converged => return (LpStatus::Optimal, z, iterations),
            Step::Unbounded => return (LpStatus::Unbounded, z, iterations),
        }
    }
}

/// 1 反復:等式のずれを直す補正の一歩(必要なときだけ)と、アフィンスケーリングの一歩。
///
/// 補正:`r_p = b − Mz` が許容を超えたら `δ = X² Mᵀ (M X² Mᵀ)⁻¹ r_p` だけ戻す(`M δ = r_p`、内点に留まる範囲)。
/// 移動:`w = (M X² Mᵀ)⁻¹ M X² c`、被約費用 `r = c − Mᵀ w`、方向 `dz = −X² r`(`M dz = 0`)に、境界までの
/// 一定割合だけ進む。2 つは同じ分解を使う。
fn step(form: &IpmForm, cost: &[f64], z: &mut [f64]) -> Step {
    let d2: Vec<f64> = z.iter().map(|v| v * v).collect();
    let mut normal = form.normal_matrix(&d2);
    cholesky::factor(&mut normal, form.rows);

    let mut rp: Vec<f64> = form
        .b
        .iter()
        .zip(form.mul(z))
        .map(|(b, mz)| b - mz)
        .collect();
    if norm_inf(&rp) > IPM_TOLERANCE * (1.0 + norm_inf(&form.b)) {
        cholesky::solve(&normal, form.rows, &mut rp);
        let back = form.mul_t(&rp);
        let delta: Vec<f64> = d2.iter().zip(&back).map(|(d, a)| d * a).collect();
        let beta = (AFFINE_STEP_FRACTION * max_step(z, &delta)).min(1.0);
        axpy(z, beta, &delta);
    }

    let weighted: Vec<f64> = d2.iter().zip(cost).map(|(d, c)| d * c).collect();
    let mut w = form.mul(&weighted);
    cholesky::solve(&normal, form.rows, &mut w);
    let mtw = form.mul_t(&w);
    let reduced: Vec<f64> = cost.iter().zip(&mtw).map(|(c, a)| c - a).collect();
    // 尺度変換した空間での方向の長さ ‖X r‖₁ が目的値に比べて十分小さければ収束
    let scaled: f64 = z.iter().zip(&reduced).map(|(z, r)| (z * r).abs()).sum();
    if scaled <= IPM_TOLERANCE * (1.0 + dot(cost, z).abs()) {
        return Step::Converged;
    }
    let dz: Vec<f64> = d2.iter().zip(&reduced).map(|(d, r)| -d * r).collect();
    let alpha = max_step(z, &dz);
    if alpha.is_infinite() {
        return Step::Unbounded;
    }
    axpy(z, AFFINE_STEP_FRACTION * alpha, &dz);
    Step::Moved
}
