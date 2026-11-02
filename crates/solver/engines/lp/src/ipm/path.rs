//! 主双対パス追跡法(実行不能な点から始める形、中心化の係数 σ は固定)。
//!
//! 相補性 `z_j s_j` を一斉に `σμ` へ近づける Newton 方向(`r_c = σμe − ZSe`)に、内点に留まる範囲で進む。
//! 実行不能・非有界の判定はしない(発散か反復の上限で止まる)。共通の部品は `primal_dual.rs`。
//! 説明と数式は `docs/book/src/techniques/lp/ipm.md`。関連:`mehrotra.rs`(σ を自動で決める発展形)。

use super::form::IpmForm;
use super::normal::{LinearSolver, Normal};
use super::start::{self, StartingPoint};
use crate::run::{Limits, LpStatus};
use crate::tolerance::PATH_CENTERING;

/// 主双対パス追跡法で解き、(結末, z, 反復回数) を返す。
pub(super) fn solve(
    form: &IpmForm,
    start: StartingPoint,
    solver: LinearSolver,
    limits: &Limits<'_>,
    mut on_phase: impl FnMut(&str, u64),
) -> (LpStatus, Vec<f64>, u64) {
    let mut normal = Normal::new(form, solver);
    let mut point = start::initial(form, start, &mut normal);
    on_phase("ipm.path_following", 0);
    let mut iterations = 0;
    loop {
        let res = point.residuals(form);
        if let Some(status) = point.stop(form, &res, limits, iterations) {
            return (status, point.primal, iterations);
        }
        iterations += 1;
        let factor = point.factor(form, &mut normal);
        let centered = |p: &f64| PATH_CENTERING * res.mu - p;
        let target: Vec<f64> = res.products.iter().map(centered).collect();
        let upper_target: Vec<f64> = res.upper_products.iter().map(centered).collect();
        let dir = point.direction(form, &factor, &res, &target, &upper_target);
        point.advance(&dir);
    }
}
