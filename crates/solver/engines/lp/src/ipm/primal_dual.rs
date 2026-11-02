//! 主双対内点法に共通の部品:点 (z, y, s, w, t)、残差、停止の判定、Newton 方向、歩幅、更新。
//!
//! 上限を対角で扱う列 j ∈ U には、上限までの余裕 `w = u − z` と、その双対 `t` を持つ。Newton 方程式を、正規方程式
//! `(M D Mᵀ) Δy = r_p − M D g`(`D = (S Z⁻¹ + T W⁻¹)⁻¹`。U の外の列は `D = Z S⁻¹`)に縮めて解く。相補性の目標
//! `r_c`(z と s)・`r_cu`(w と t)の選び方だけが方式で違う(パス追跡法は `path.rs`、Mehrotra 法は `mehrotra.rs`)。
//! 説明と数式は `docs/book/src/techniques/lp/ipm.md`(上限は `ipm-upper-bounds.md`)。

use super::form::IpmForm;
use super::normal::Normal;
use super::{axpy, dot, max_step, norm_inf};
use crate::run::{Limits, LpStatus};
use crate::tolerance::{IPM_DIVERGENCE, IPM_ITERATION_CAP, IPM_TOLERANCE, PATH_STEP_FRACTION};

/// 主双対の点。記号との対応:`primal` = z、`dual` = y、`dual_slack` = s、`upper_slack` = w、`upper_dual` = t
/// (w と t は `form.bounded` の順。上限を行で足す形では空)。
pub(super) struct Point {
    pub(super) primal: Vec<f64>,
    pub(super) dual: Vec<f64>,
    pub(super) dual_slack: Vec<f64>,
    pub(super) upper_slack: Vec<f64>,
    pub(super) upper_dual: Vec<f64>,
}

/// 現在の点の残差と相補性。
pub(super) struct Residuals {
    /// 主残差 `r_p = b − Mz`。
    pub(super) rp: Vec<f64>,
    /// 双対残差 `r_d = c − Mᵀy − s + t`。
    pub(super) rd: Vec<f64>,
    /// 上限の残差 `r_u = u − z − w`(U の列ごと)。
    pub(super) ru: Vec<f64>,
    /// 相補性の積 `z_j s_j`。
    pub(super) products: Vec<f64>,
    /// 上限の相補性の積 `w_k t_k`。
    pub(super) upper_products: Vec<f64>,
    /// 相補性の平均 μ = (zᵀs + wᵀt) / (n + |U|)。
    pub(super) mu: f64,
}

/// Newton 方向 (Δz, Δy, Δs, Δw, Δt)。
pub(super) struct Direction {
    pub(super) primal: Vec<f64>,
    pub(super) dual: Vec<f64>,
    pub(super) dual_slack: Vec<f64>,
    pub(super) upper_slack: Vec<f64>,
    pub(super) upper_dual: Vec<f64>,
}

/// 正規方程式の分解(同じ点で何度でも解ける)と、その `D` の対角。
pub(super) struct Factor<'a> {
    normal: &'a Normal,
    scaling: Vec<f64>,
}

impl Point {
    /// 残差と相補性を計算する。
    pub(super) fn residuals(&self, form: &IpmForm) -> Residuals {
        let rp = sub(&form.b, &form.mul(&self.primal));
        let mut rd = sub(&sub(&form.c, &form.mul_t(&self.dual)), &self.dual_slack);
        let mut ru = Vec::with_capacity(form.bounded.len());
        for (k, &j) in form.bounded.iter().enumerate() {
            rd[j] += self.upper_dual[k];
            ru.push(form.upper[k] - self.primal[j] - self.upper_slack[k]);
        }
        let products = mul(&self.primal, &self.dual_slack);
        let upper_products = mul(&self.upper_slack, &self.upper_dual);
        let pairs = products.len() + upper_products.len();
        let total: f64 = products.iter().chain(&upper_products).sum();
        #[expect(
            clippy::cast_precision_loss,
            reason = "変数の数は 2^52 を大きく下回る(正規方程式を作れる規模)"
        )]
        let mu = if pairs == 0 {
            0.0
        } else {
            total / pairs as f64
        };
        Residuals {
            rp,
            rd,
            ru,
            products,
            upper_products,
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
        let dual_obj = dot(&form.b, &self.dual) - dot(&form.upper, &self.upper_dual);
        let gap = (primal_obj - dual_obj).abs() / (1.0 + primal_obj.abs());
        if norm_inf(&res.rp) <= IPM_TOLERANCE * (1.0 + norm_inf(&form.b))
            && norm_inf(&res.rd) <= IPM_TOLERANCE * (1.0 + norm_inf(&form.c))
            && norm_inf(&res.ru) <= IPM_TOLERANCE * (1.0 + norm_inf(&form.upper))
            && gap <= IPM_TOLERANCE
        {
            return Some(LpStatus::Optimal);
        }
        let diverged = [
            &self.primal,
            &self.dual_slack,
            &self.dual,
            &self.upper_slack,
            &self.upper_dual,
        ]
        .iter()
        .any(|v| norm_inf(v) > IPM_DIVERGENCE);
        if diverged {
            return Some(LpStatus::Failed(
                "反復が発散しました(実行不能か非有界の可能性)".to_owned(),
            ));
        }
        limits.check(iterations, IPM_ITERATION_CAP)
    }

    /// 正規方程式 `M D Mᵀ` を作って分解する(`D = Z S⁻¹`、U の列は `(S Z⁻¹ + T W⁻¹)⁻¹`)。
    pub(super) fn factor<'a>(&self, form: &IpmForm, normal: &'a mut Normal) -> Factor<'a> {
        let mut scaling: Vec<f64> = self
            .primal
            .iter()
            .zip(&self.dual_slack)
            .map(|(z, s)| z / s)
            .collect();
        for (k, &j) in form.bounded.iter().enumerate() {
            let inverse =
                self.dual_slack[j] / self.primal[j] + self.upper_dual[k] / self.upper_slack[k];
            scaling[j] = 1.0 / inverse;
        }
        normal.factor(form, &scaling);
        Factor { normal, scaling }
    }

    /// 相補性の目標 `target`(z と s の積)・`upper_target`(w と t の積)に対する Newton 方向を、分解 `factor` を
    /// 使って解く。
    pub(super) fn direction(
        &self,
        form: &IpmForm,
        factor: &Factor<'_>,
        res: &Residuals,
        target: &[f64],
        upper_target: &[f64],
    ) -> Direction {
        let (primal_now, slack_now, scale) = (&self.primal, &self.dual_slack, &factor.scaling);
        // Δz = D (Mᵀ Δy + g) の g(U の外は g = Z⁻¹ r_c − r_d。U の列は上限の項 −W⁻¹ (r_cu − T r_u) が加わる)
        let mut inner: Vec<f64> = (0..form.cols())
            .map(|j| scale[j] * res.rd[j] - target[j] / slack_now[j])
            .collect();
        let mut extra = vec![0.0; form.bounded.len()];
        for (k, &j) in form.bounded.iter().enumerate() {
            let (room, price) = (self.upper_slack[k], self.upper_dual[k]);
            extra[k] = target[j] / primal_now[j]
                - res.rd[j]
                - (upper_target[k] - price * res.ru[k]) / room;
            inner[j] = -scale[j] * extra[k];
        }
        let mut dual: Vec<f64> = res
            .rp
            .iter()
            .zip(form.mul(&inner))
            .map(|(p, q)| p + q)
            .collect();
        factor.normal.solve(&mut dual);
        let mty = form.mul_t(&dual);
        // U の外:Δs = r_d − Mᵀ Δy、Δz = S⁻¹ (r_c − Z Δs)
        let mut dual_slack = sub(&res.rd, &mty);
        let mut primal: Vec<f64> = (0..form.cols())
            .map(|j| (target[j] - primal_now[j] * dual_slack[j]) / slack_now[j])
            .collect();
        // U の列:Δz = D (Mᵀ Δy + g)、Δw = r_u − Δz、Δt = W⁻¹ (r_cu − T Δw)、Δs = r_d − Mᵀ Δy + Δt
        let mut upper_slack = Vec::with_capacity(extra.len());
        let mut upper_dual = Vec::with_capacity(extra.len());
        for (k, &j) in form.bounded.iter().enumerate() {
            let (room, price) = (self.upper_slack[k], self.upper_dual[k]);
            primal[j] = scale[j] * (mty[j] + extra[k]);
            let room_step = res.ru[k] - primal[j];
            let price_step = (upper_target[k] - price * room_step) / room;
            dual_slack[j] += price_step;
            upper_slack.push(room_step);
            upper_dual.push(price_step);
        }
        Direction {
            primal,
            dual,
            dual_slack,
            upper_slack,
            upper_dual,
        }
    }

    /// 内点に留まる最大の歩幅(主・双対、どちらも 1 まで)。`fraction` は境界までの距離に掛ける割合。
    pub(super) fn step_lengths(&self, dir: &Direction, fraction: f64) -> (f64, f64) {
        let primal =
            max_step(&self.primal, &dir.primal).min(max_step(&self.upper_slack, &dir.upper_slack));
        let dual = max_step(&self.dual_slack, &dir.dual_slack)
            .min(max_step(&self.upper_dual, &dir.upper_dual));
        ((fraction * primal).min(1.0), (fraction * dual).min(1.0))
    }

    /// 境界までの距離の一定割合だけ進む。
    pub(super) fn advance(&mut self, dir: &Direction) {
        let (alpha_p, alpha_d) = self.step_lengths(dir, PATH_STEP_FRACTION);
        axpy(&mut self.primal, alpha_p, &dir.primal);
        axpy(&mut self.upper_slack, alpha_p, &dir.upper_slack);
        axpy(&mut self.dual_slack, alpha_d, &dir.dual_slack);
        axpy(&mut self.upper_dual, alpha_d, &dir.upper_dual);
        axpy(&mut self.dual, alpha_d, &dir.dual);
    }

    /// 歩幅 `(α_p, α_d)` で方向 `dir` に進んだときの相補性の平均(Mehrotra 法の予測子に使う)。
    pub(super) fn mean_complementarity_after(
        &self,
        dir: &Direction,
        alpha_p: f64,
        alpha_d: f64,
    ) -> f64 {
        let pair = |x: &[f64], dx: &[f64], y: &[f64], dy: &[f64]| -> f64 {
            (0..x.len())
                .map(|j| (x[j] + alpha_p * dx[j]) * (y[j] + alpha_d * dy[j]))
                .sum()
        };
        let total = pair(&self.primal, &dir.primal, &self.dual_slack, &dir.dual_slack)
            + pair(
                &self.upper_slack,
                &dir.upper_slack,
                &self.upper_dual,
                &dir.upper_dual,
            );
        let pairs = self.primal.len() + self.upper_slack.len();
        #[expect(
            clippy::cast_precision_loss,
            reason = "変数の数は 2^52 を大きく下回る(正規方程式を作れる規模)"
        )]
        let pairs = pairs as f64;
        if pairs == 0.0 { 0.0 } else { total / pairs }
    }
}

/// `a − b`。
pub(super) fn sub(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x - y).collect()
}

/// 成分ごとの積。
fn mul(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x * y).collect()
}
