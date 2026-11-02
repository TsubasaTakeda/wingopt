//! アフィンスケーリング法(主問題だけの、最も単純な内点法)。2 段階で解く。
//!
//! 現在の内点 x で変数を X = diag(x) により尺度変換し、変換後の空間で費用の最急降下方向を {M d = 0} へ射影して進む。
//! 第 1 段階は人工変数 1 本で実行可能な内点を作り、第 2 段階で本来の目的を最小化する。
//! 説明と数式は `docs/book/src/techniques/lp/ipm.md`。関連:`mod.rs`、`form.rs`、`normal.rs`。

use super::form::IpmForm;
use super::normal::{LinearSolver, Normal};
use super::{axpy, dot, max_step, norm_inf};
use crate::run::{Limits, LpStatus};
use crate::tolerance::{
    AFFINE_CORRECTION_ROUNDS, AFFINE_PROGRESS, AFFINE_STEP_FRACTION, AFFINE_UNBALANCED_LIMIT,
    IPM_ITERATION_CAP, IPM_TOLERANCE,
};

/// 1 反復の結果。
enum Step {
    /// 進んだ。
    Moved,
    /// 収束した(射影した方向が十分小さく、等式のずれも許容内)。
    Converged,
    /// 射影した方向は十分小さいが、等式のずれ(値)が許容を超えて残っている。
    Unbalanced(f64),
    /// 費用が下がり続ける向きに、どこまでも進める。
    Unbounded,
}

/// アフィンスケーリング法で解き、(結末, z, 反復回数) を返す。
pub(super) fn solve(
    form: &IpmForm,
    solver: LinearSolver,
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
        let mut normal = Normal::new(&aug, solver);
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
            match step(&aug, &mut normal, &cost, &mut x) {
                Step::Moved => {}
                // 収束したとき、人工変数が許容内まで下がっていれば実行可能な内点が得られている
                Step::Converged | Step::Unbalanced(_)
                    if x[n] * norm_inf(&residual) <= feasible_enough =>
                {
                    break;
                }
                // 人工変数を 0 にできないまま止まった:実行可能な点が無い
                Step::Converged | Step::Unbalanced(_) | Step::Unbounded => {
                    return (LpStatus::Infeasible, x[..n].to_vec(), iterations);
                }
            }
        }
        x.truncate(n);
        z = x;
    }
    on_phase("ipm.affine_scaling.phase2", iterations);
    let mut normal = Normal::new(form, solver);
    // 目的は収束したが等式のずれが残るとき:これまでの最小のずれと、ずれが十分に減らなかった反復の数
    let (mut best, mut stalled) = (f64::INFINITY, 0);
    loop {
        if let Some(stop) = limits.check(iterations, IPM_ITERATION_CAP) {
            return (stop, z, iterations);
        }
        iterations += 1;
        match step(form, &mut normal, &form.c, &mut z) {
            Step::Moved => {}
            Step::Converged => return (LpStatus::Optimal, z, iterations),
            // 目的は収束したのに等式のずれが残る:ずれが減り続ける間は補正を続け、十分に減らない反復が続いたら
            // 止める。ずれが最適と申告してよい範囲かは、`run.rs` が元の問題で確かめる(収束の近くでは正規方程式の
            // 条件が悪く、丸めの誤差より小さくはできない)
            Step::Unbalanced(residual) => {
                if residual < AFFINE_PROGRESS * best {
                    (best, stalled) = (residual, 0);
                } else {
                    stalled += 1;
                    if stalled > AFFINE_UNBALANCED_LIMIT {
                        return (LpStatus::Optimal, z, iterations);
                    }
                }
            }
            Step::Unbounded => return (LpStatus::Unbounded, z, iterations),
        }
    }
}

/// 1 反復:等式のずれを直す補正の一歩(必要なときだけ)と、アフィンスケーリングの一歩。
///
/// 補正:`r_p = b − Mz` が許容を超えたら `δ = X² Mᵀ (M X² Mᵀ)⁻¹ r_p` だけ戻す(`M δ = r_p`、内点に留まる範囲)。
/// 移動:`w = (M X² Mᵀ)⁻¹ M X² c`、被約費用 `r = c − Mᵀ w`、方向 `dz = −X² r`(`M dz = 0`)に、境界までの
/// 一定割合だけ進む。2 つは同じ分解(`normal`)を使う。
fn step(form: &IpmForm, normal: &mut Normal, cost: &[f64], z: &mut [f64]) -> Step {
    let d2: Vec<f64> = z.iter().map(|v| v * v).collect();
    normal.factor(form, &d2);

    let mut rp = primal_residual(form, z);
    let feasible_enough = IPM_TOLERANCE * (1.0 + norm_inf(&form.b));
    let mut residual = norm_inf(&rp);
    // 補正は同じ分解で数回まで繰り返す(反復改良)。内点に留まるため β < 1 のときや、収束の近くで正規方程式の
    // 条件が悪く M δ = r_p が丸めの誤差で成り立たないときは、1 回ではずれが残る
    for _ in 0..AFFINE_CORRECTION_ROUNDS {
        if residual <= feasible_enough {
            break;
        }
        normal.solve(&mut rp);
        let back = form.mul_t(&rp);
        let delta: Vec<f64> = d2.iter().zip(&back).map(|(d, a)| d * a).collect();
        let beta = (AFFINE_STEP_FRACTION * max_step(z, &delta)).min(1.0);
        axpy(z, beta, &delta);
        rp = primal_residual(form, z);
        residual = norm_inf(&rp);
    }

    let weighted: Vec<f64> = d2.iter().zip(cost).map(|(d, c)| d * c).collect();
    let mut w = form.mul(&weighted);
    normal.solve(&mut w);
    let mtw = form.mul_t(&w);
    let reduced: Vec<f64> = cost.iter().zip(&mtw).map(|(c, a)| c - a).collect();
    // 尺度変換した空間での方向の長さ ‖X r‖₁ が目的値に比べて十分小さければ収束。ただし等式のずれが残るうちは
    // 収束としない(ずれたまま最適と申告しない)。そのまま進んで、次の反復の補正で直す
    let scaled: f64 = z.iter().zip(&reduced).map(|(z, r)| (z * r).abs()).sum();
    if scaled <= IPM_TOLERANCE * (1.0 + dot(cost, z).abs()) {
        return if residual <= feasible_enough {
            Step::Converged
        } else {
            Step::Unbalanced(residual)
        };
    }
    let dz: Vec<f64> = d2.iter().zip(&reduced).map(|(d, r)| -d * r).collect();
    let alpha = max_step(z, &dz);
    if alpha.is_infinite() {
        return Step::Unbounded;
    }
    axpy(z, AFFINE_STEP_FRACTION * alpha, &dz);
    Step::Moved
}

/// 等式のずれ `r_p = b − M z`。
fn primal_residual(form: &IpmForm, z: &[f64]) -> Vec<f64> {
    form.b
        .iter()
        .zip(form.mul(z))
        .map(|(b, mz)| b - mz)
        .collect()
}
