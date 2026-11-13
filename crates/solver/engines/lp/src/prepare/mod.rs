//! 求解前の変換と、解の戻し:presolve(`presolve.rs`)→ 尺度の調整(`scaling.rs`)の順に LP を変換し、
//! 解は逆の順(尺度を戻す → postsolve)で元の変数へ戻す。
//!
//! どの変換もパラメータで on / off でき、off なら元の LP をそのまま使う。関連:`../run.rs`(使う側)、`postsolve.rs`。

mod parallel;
mod postsolve;
mod presolve;
mod scaling;

use std::borrow::Cow;

pub(crate) use presolve::Presolved;
pub use scaling::Scaling;

use crate::{LpData, LpStatus, PresolveOptions};
use postsolve::Postsolve;
use scaling::Unscale;

/// 変換した LP と、解を元へ戻す情報。
pub(crate) struct Prepared<'a> {
    /// アルゴリズムに渡す LP。
    pub(crate) data: Cow<'a, LpData>,
    postsolve: Option<Postsolve>,
    unscale: Option<Unscale>,
}

/// 変換の結果:解く LP か、変換の途中で分かった結末(理由つき)。
pub(crate) enum Preparation<'a> {
    Ready(Box<Prepared<'a>>),
    Decided(LpStatus, String),
}

/// LP を変換する。presolve を使うときは `on_phase("presolve", 0)` を呼ぶ。
pub(crate) fn prepare(
    data: &LpData,
    presolve_options: PresolveOptions,
    scaling: Scaling,
    mut on_phase: impl FnMut(&str, u64),
) -> Preparation<'_> {
    let (reduced, postsolve) = if presolve_options.enabled {
        on_phase("presolve", 0);
        match presolve::presolve(data, presolve_options.rules) {
            Presolved::Reduced(reduced, post) => (Cow::Owned(*reduced), Some(post)),
            Presolved::Infeasible(r) => return Preparation::Decided(LpStatus::Infeasible, r),
            Presolved::InfeasibleOrUnbounded(r) => {
                return Preparation::Decided(LpStatus::InfeasibleOrUnbounded, r);
            }
        }
    } else {
        (Cow::Borrowed(data), None)
    };
    let (data, unscale) = match scaling::scale(&reduced, scaling) {
        Some((scaled, unscale)) => (Cow::Owned(scaled), Some(unscale)),
        None => (reduced, None),
    };
    Preparation::Ready(Box::new(Prepared {
        data,
        postsolve,
        unscale,
    }))
}

impl Prepared<'_> {
    /// 変換した LP の解(構造変数)から、元の LP の全変数の値を作る。
    pub(crate) fn restore(&self, x: &[f64]) -> Vec<f64> {
        let unscaled = self
            .unscale
            .as_ref()
            .map_or_else(|| x.to_vec(), |u| u.restore(x));
        self.postsolve
            .as_ref()
            .map_or(unscaled.clone(), |p| p.restore(&unscaled))
    }

    /// 変換した LP の構造変数の被約費用から、元の LP の被約費用を作る。presolve で縮めたときは `None`
    /// (消した列の被約費用は戻せない)。
    pub(crate) fn restore_reduced(&self, reduced: &[f64]) -> Option<Vec<f64>> {
        if self.postsolve.is_some() {
            return None;
        }
        Some(
            self.unscale
                .as_ref()
                .map_or_else(|| reduced.to_vec(), |u| u.restore_reduced(reduced)),
        )
    }
}
