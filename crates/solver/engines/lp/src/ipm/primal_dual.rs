//! 主双対内点法に共通の部品:点 (z, y, s)、残差、停止の判定、Newton 方向、歩幅、更新。
//!
//! Newton 方程式 `M Δz = r_p`、`Mᵀ Δy + Δs = r_d`、`S Δz + Z Δs = r_c` を、正規方程式
//! `(M D Mᵀ) Δy = r_p + M (D r_d − S⁻¹ r_c)`(`D = Z S⁻¹`)に縮めて解く。`r_c` の選び方だけが方式で違う
//! (パス追跡法は `path.rs`、Mehrotra 法は `mehrotra.rs`)。説明と数式は `docs/book/src/techniques/lp/ipm.md`。

use super::form::IpmForm;
use super::normal::Normal;
use super::start::{self, StartingPoint};
use super::{axpy, dot, max_step, mean, norm_inf};
use crate::run::{Limits, LpStatus};
use crate::tolerance::{IPM_DIVERGENCE, IPM_ITERATION_CAP, IPM_TOLERANCE, PATH_STEP_FRACTION};

/// 主双対の点。記号との対応:`primal` = z、`dual` = y、`dual_slack` = s。
pub(super) struct Point {
    pub(super) primal: Vec<f64>,
    pub(super) dual: Vec<f64>,
    pub(super) dual_slack: Vec<f64>,
}

/// 現在の点の残差と相補性。
pub(super) struct Residuals {
    /// 主残差 `r_p = b − Mz`。
    pub(super) rp: Vec<f64>,
    /// 双対残差 `r_d = c − Mᵀy − s`。
    pub(super) rd: Vec<f64>,
    /// 相補性の積 `z_j s_j`。
    pub(super) products: Vec<f64>,
    /// 相補性の平均 μ = zᵀs / n。
    pub(super) mu: f64,
}

/// Newton 方向 (Δz, Δy, Δs)。
pub(super) struct Direction {
    pub(super) primal: Vec<f64>,
    pub(super) dual: Vec<f64>,
    pub(super) dual_slack: Vec<f64>,
}

/// 正規方程式の分解(同じ点で何度でも解ける)と、その `D` の対角。
pub(super) struct Factor<'a> {
    normal: &'a Normal,
    scaling: Vec<f64>,
}

impl Point {
    /// 初期点(主・双対とも実行不能でよい)。選び方は `start.rs`(正規方程式の分解に `normal` を使う)。
    pub(super) fn initial(form: &IpmForm, rule: StartingPoint, normal: &mut Normal) -> Self {
        let (primal, dual, dual_slack) = start::initial(form, rule, normal);
        Self {
            primal,
            dual,
            dual_slack,
        }
    }

    /// 残差と相補性を計算する。
    pub(super) fn residuals(&self, form: &IpmForm) -> Residuals {
        let rp = sub(&form.b, &form.mul(&self.primal));
        let rd = sub(&sub(&form.c, &form.mul_t(&self.dual)), &self.dual_slack);
        let products: Vec<f64> = self
            .primal
            .iter()
            .zip(&self.dual_slack)
            .map(|(z, s)| z * s)
            .collect();
        let mu = mean(&products);
        Residuals {
            rp,
            rd,
            products,
            mu,
        }
    }

    /// 停止の判定:最適(残差と双対ギャップが許容内)・発散・時間制限など。続けるなら `None`。
    pub(super) fn stop(
        &self,
        form: &IpmForm,
        res: &Residuals,
        limits: &Limits<'_>,
        iterations: u64,
    ) -> Option<LpStatus> {
        let primal_obj = dot(&form.c, &self.primal);
        let gap = (primal_obj - dot(&form.b, &self.dual)).abs() / (1.0 + primal_obj.abs());
        if norm_inf(&res.rp) <= IPM_TOLERANCE * (1.0 + norm_inf(&form.b))
            && norm_inf(&res.rd) <= IPM_TOLERANCE * (1.0 + norm_inf(&form.c))
            && gap <= IPM_TOLERANCE
        {
            return Some(LpStatus::Optimal);
        }
        let diverged = [&self.primal, &self.dual_slack, &self.dual]
            .iter()
            .any(|v| norm_inf(v) > IPM_DIVERGENCE);
        if diverged {
            return Some(LpStatus::Failed(
                "反復が発散しました(実行不能か非有界の可能性)".to_owned(),
            ));
        }
        limits.check(iterations, IPM_ITERATION_CAP)
    }

    /// 正規方程式 `M D Mᵀ` を作って分解する(`D = Z S⁻¹`)。
    pub(super) fn factor<'a>(&self, form: &IpmForm, normal: &'a mut Normal) -> Factor<'a> {
        let scaling: Vec<f64> = self
            .primal
            .iter()
            .zip(&self.dual_slack)
            .map(|(z, s)| z / s)
            .collect();
        normal.factor(form, &scaling);
        Factor { normal, scaling }
    }

    /// 相補性の目標 `r_c` に対する Newton 方向を、分解 `factor` を使って解く。
    pub(super) fn direction(
        &self,
        form: &IpmForm,
        factor: &Factor<'_>,
        res: &Residuals,
        rc: &[f64],
    ) -> Direction {
        let cols = form.cols();
        let inner: Vec<f64> = (0..cols)
            .map(|j| factor.scaling[j] * res.rd[j] - rc[j] / self.dual_slack[j])
            .collect();
        let mut dual: Vec<f64> = res
            .rp
            .iter()
            .zip(form.mul(&inner))
            .map(|(p, q)| p + q)
            .collect();
        factor.normal.solve(&mut dual);
        // Δs = r_d − Mᵀ Δy、 Δz = S⁻¹ (r_c − Z Δs)
        let dual_slack = sub(&res.rd, &form.mul_t(&dual));
        let primal = (0..cols)
            .map(|j| (rc[j] - self.primal[j] * dual_slack[j]) / self.dual_slack[j])
            .collect();
        Direction {
            primal,
            dual,
            dual_slack,
        }
    }

    /// 内点に留まる最大の歩幅(主・双対、どちらも 1 まで)。`fraction` は境界までの距離に掛ける割合。
    pub(super) fn step_lengths(&self, dir: &Direction, fraction: f64) -> (f64, f64) {
        let alpha_p = (fraction * max_step(&self.primal, &dir.primal)).min(1.0);
        let alpha_d = (fraction * max_step(&self.dual_slack, &dir.dual_slack)).min(1.0);
        (alpha_p, alpha_d)
    }

    /// 境界までの距離の一定割合だけ進む。
    pub(super) fn advance(&mut self, dir: &Direction) {
        let (alpha_p, alpha_d) = self.step_lengths(dir, PATH_STEP_FRACTION);
        axpy(&mut self.primal, alpha_p, &dir.primal);
        axpy(&mut self.dual_slack, alpha_d, &dir.dual_slack);
        axpy(&mut self.dual, alpha_d, &dir.dual);
    }
}

/// `a − b`。
pub(super) fn sub(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x - y).collect()
}
