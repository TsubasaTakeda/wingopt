//! Mehrotra の予測子・修正子法(パス追跡法の発展形)。1 反復で正規方程式を 1 回分解し、2 回解く。
//!
//! 予測子:中心化なし(`r_c = −ZSe`)の方向で、どこまで相補性を減らせるかを測る。その結果から σ を
//! `(μ_aff / μ)³` と自動で決め、修正子:`r_c = σμe − ZSe − ΔZ_aff ΔS_aff e`(2 次の補正項つき)で進む。
//! 共通の部品は `primal_dual.rs`。説明と数式は `docs/book/src/techniques/lp/ipm.md`。関連:`path.rs`。

use super::form::IpmForm;
use super::normal::{LinearSolver, Normal};
use super::start::{self, StartingPoint};
use crate::run::{Limits, LpStatus};

/// 予測子の歩幅を測るときに、境界までの距離に掛ける割合(1 で境界まで)。
const PREDICTOR_FRACTION: f64 = 1.0;

/// Mehrotra の予測子・修正子法で解き、(結末, z, 反復回数) を返す。
pub(super) fn solve(
    form: &IpmForm,
    start: StartingPoint,
    solver: LinearSolver,
    limits: &Limits<'_>,
    mut on_phase: impl FnMut(&str, u64),
) -> (LpStatus, Vec<f64>, u64) {
    let mut normal = Normal::new(form, solver);
    let mut point = start::initial(form, start, &mut normal);
    on_phase("ipm.mehrotra", 0);
    let mut iterations = 0;
    loop {
        let res = point.residuals(form);
        if let Some(status) = point.stop(form, &res, limits, iterations) {
            return (status, point.primal, iterations);
        }
        iterations += 1;
        let factor = point.factor(form, &mut normal);

        // 予測子:中心化しない方向と、その歩幅で到達する相補性の平均 μ_aff
        let target_aff: Vec<f64> = res.products.iter().map(|p| -p).collect();
        let upper_target_aff: Vec<f64> = res.upper_products.iter().map(|p| -p).collect();
        let aff = point.direction(form, &factor, &res, &target_aff, &upper_target_aff);
        let (alpha_p, alpha_d) = point.step_lengths(&aff, PREDICTOR_FRACTION);
        let mu_aff = point.mean_complementarity_after(&aff, alpha_p, alpha_d);
        let sigma = if res.mu > 0.0 {
            (mu_aff / res.mu).powi(3)
        } else {
            0.0
        };

        // 修正子:中心化と 2 次の補正項 ΔZ_aff ΔS_aff(上限は ΔW_aff ΔT_aff)を目標に入れる
        let target: Vec<f64> = (0..form.cols())
            .map(|j| sigma * res.mu - res.products[j] - aff.primal[j] * aff.dual_slack[j])
            .collect();
        let upper_target: Vec<f64> = (0..res.upper_products.len())
            .map(|k| {
                sigma * res.mu - res.upper_products[k] - aff.upper_slack[k] * aff.upper_dual[k]
            })
            .collect();
        let dir = point.direction(form, &factor, &res, &target, &upper_target);
        point.advance(&dir);
    }
}
