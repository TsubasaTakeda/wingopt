//! 主双対パス追跡法(実行不能な点から始める形、中心化の係数 σ は固定)。
//!
//! 主問題 `min cᵀz, Mz = b, z ≥ 0` と双対問題 `max bᵀy, Mᵀy + s = c, s ≥ 0` を同時に扱い、相補性 `z_j s_j` を
//! 一斉に `σμ` へ近づける Newton 方向に、内点に留まる範囲で進む。実行不能・非有界の判定はしない(発散か反復の
//! 上限で止まる)。変数名と記号の対応:`primal` = z、`dual` = y、`dual_slack` = s、`scaling` = D = Z S⁻¹。
//! 説明と数式は `docs/book/src/techniques/lp/ipm.md`。関連:`mod.rs`、`form.rs`、`cholesky.rs`。

use super::form::IpmForm;
use super::{axpy, cholesky, dot, max_step, mean, norm_inf};
use crate::run::{Limits, LpStatus};
use crate::tolerance::{
    IPM_DIVERGENCE, IPM_ITERATION_CAP, IPM_TOLERANCE, PATH_CENTERING, PATH_STEP_FRACTION,
};

/// 主双対パス追跡法で解き、(結末, z, 反復回数) を返す。
pub(super) fn solve(
    form: &IpmForm,
    limits: &Limits<'_>,
    mut on_phase: impl FnMut(&str, u64),
) -> (LpStatus, Vec<f64>, u64) {
    let (rows, cols) = (form.rows, form.cols());
    // 初期点:z = 1、s = 1、y = 0(主・双対とも実行不能でよい)
    let mut primal = vec![1.0; cols];
    let mut dual_slack = vec![1.0; cols];
    let mut dual = vec![0.0; rows];
    let (b_scale, c_scale) = (1.0 + norm_inf(&form.b), 1.0 + norm_inf(&form.c));
    on_phase("ipm.path_following", 0);
    let mut iterations = 0;
    loop {
        // 残差:主 r_p = b − Mz、双対 r_d = c − Mᵀy − s、相補性の平均 μ = zᵀs / n
        let rp: Vec<f64> = sub(&form.b, &form.mul(&primal));
        let rd: Vec<f64> = sub(&sub(&form.c, &form.mul_t(&dual)), &dual_slack);
        let products: Vec<f64> = primal.iter().zip(&dual_slack).map(|(z, s)| z * s).collect();
        let mu = mean(&products);
        let primal_obj = dot(&form.c, &primal);
        let gap = (primal_obj - dot(&form.b, &dual)).abs() / (1.0 + primal_obj.abs());
        if norm_inf(&rp) <= IPM_TOLERANCE * b_scale
            && norm_inf(&rd) <= IPM_TOLERANCE * c_scale
            && gap <= IPM_TOLERANCE
        {
            return (LpStatus::Optimal, primal, iterations);
        }
        if [&primal, &dual_slack, &dual]
            .iter()
            .any(|v| norm_inf(v) > IPM_DIVERGENCE)
        {
            let reason = "反復が発散しました(実行不能か非有界の可能性)".to_owned();
            return (LpStatus::Failed(reason), primal, iterations);
        }
        if let Some(stop) = limits.check(iterations, IPM_ITERATION_CAP) {
            return (stop, primal, iterations);
        }
        iterations += 1;

        // Newton 方程式  M Δz = r_p、 Mᵀ Δy + Δs = r_d、 S Δz + Z Δs = r_c(r_c = σμe − ZSe)を
        // 正規方程式  (M D Mᵀ) Δy = r_p + M (D r_d − S⁻¹ r_c)(D = Z S⁻¹)に縮めて解く
        let rc: Vec<f64> = products.iter().map(|p| PATH_CENTERING * mu - p).collect();
        let scaling: Vec<f64> = primal.iter().zip(&dual_slack).map(|(z, s)| z / s).collect();
        let inner: Vec<f64> = (0..cols)
            .map(|j| scaling[j] * rd[j] - rc[j] / dual_slack[j])
            .collect();
        let mut step_dual: Vec<f64> = rp
            .iter()
            .zip(form.mul(&inner))
            .map(|(p, q)| p + q)
            .collect();
        let mut normal = form.normal_matrix(&scaling);
        cholesky::factor(&mut normal, rows);
        cholesky::solve(&normal, rows, &mut step_dual);
        // Δs = r_d − Mᵀ Δy、 Δz = S⁻¹ (r_c − Z Δs)
        let step_slack = sub(&rd, &form.mul_t(&step_dual));
        let step_primal: Vec<f64> = (0..cols)
            .map(|j| (rc[j] - primal[j] * step_slack[j]) / dual_slack[j])
            .collect();

        // 主と双対で別々に、境界までの一定割合(ただし 1 まで)進む
        let alpha_p = (PATH_STEP_FRACTION * max_step(&primal, &step_primal)).min(1.0);
        let alpha_d = (PATH_STEP_FRACTION * max_step(&dual_slack, &step_slack)).min(1.0);
        axpy(&mut primal, alpha_p, &step_primal);
        axpy(&mut dual_slack, alpha_d, &step_slack);
        axpy(&mut dual, alpha_d, &step_dual);
    }
}

/// `a − b`。
fn sub(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x - y).collect()
}
