//! 基底([`Basis`]):基底変数の並びと、B を解くための持ち方([`Factorization`]、`lp.simplex.factorization`)。
//!
//! 持ち方は密な B⁻¹(`dense_inverse.rs`、ベース)か、疎な LU 分解と積形式の更新(`factored.rs`)。単体法はどちらでも
//! 同じ操作(FTRAN・BTRAN・B⁻¹ の行・入れ替え)だけを使う。関連:`../../standard_form.rs`(列)、`../dual.rs`・`../primal.rs`。

use std::borrow::Cow;

mod dense_inverse;
mod factored;

use crate::standard_form::StandardForm;
use dense_inverse::DenseInverse;
use factored::Factored;

/// 基底の持ち方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Factorization {
    /// 密な基底逆行列 B⁻¹ を m × m で持ち、枢軸ごとに行演算で更新する。
    DenseInverse,
    /// 疎な LU 分解(Markowitz の枢軸選択)と、積形式の更新(一定の枢軸ごとに分解し直す)。
    Lu,
}

/// 持ち方ごとの中身。
enum Repr {
    Dense(DenseInverse),
    Factored(Factored),
}

/// 基底。`head[r]` が位置 `r` の基底変数。
pub(crate) struct Basis {
    /// 位置 → 基底変数。
    pub(crate) head: Vec<usize>,
    repr: Repr,
}

impl Basis {
    /// スラックだけの基底(B = −I)。
    pub(crate) fn slack(sf: &StandardForm, kind: Factorization) -> Self {
        let head: Vec<usize> = (sf.structurals..sf.vars()).collect();
        let repr = match kind {
            Factorization::DenseInverse => Repr::Dense(DenseInverse::slack(sf.rows)),
            Factorization::Lu => match Factored::factor(sf.rows, |k| vec![(k, -1.0)]) {
                Some(f) => Repr::Factored(f),
                // −I は特異にならないが、念のため密な形に戻す
                None => Repr::Dense(DenseInverse::slack(sf.rows)),
            },
        };
        Self { head, repr }
    }

    /// 基底変数の並び `head` から作る。B が特異なら `None`。
    pub(crate) fn from_head(
        sf: &StandardForm,
        head: Vec<usize>,
        kind: Factorization,
    ) -> Option<Self> {
        let repr = factor(sf, &head, kind)?;
        Some(Self { head, repr })
    }

    /// `B⁻¹ a_j`(列 `j` を基底で表した係数)。
    pub(crate) fn ftran(&self, sf: &StandardForm, j: usize) -> Vec<f64> {
        let mut a = Vec::new();
        sf.for_each_in_column(j, |i, v| a.push((i, v)));
        match &self.repr {
            Repr::Dense(d) => d.ftran(&a),
            Repr::Factored(f) => {
                let mut b = vec![0.0; self.head.len()];
                for (i, v) in a {
                    b[i] += v;
                }
                f.solve(b)
            }
        }
    }

    /// `yᵀ = cᵀ B⁻¹`(基底変数の費用 `c` から単体乗数 `y` を作る)。
    pub(crate) fn btran(&self, c: &[f64]) -> Vec<f64> {
        match &self.repr {
            Repr::Dense(d) => d.btran(c),
            Repr::Factored(f) => f.btran(c.to_vec()),
        }
    }

    /// B⁻¹ の行 `r`(枢軸行 `α_r· = (B⁻¹)_r A` を作るのに使う)。LU では `e_rᵀ B⁻¹` を BTRAN で作る。
    pub(crate) fn inverse_row(&self, r: usize) -> Cow<'_, [f64]> {
        match &self.repr {
            Repr::Dense(d) => Cow::Borrowed(d.row(r)),
            Repr::Factored(f) => {
                let mut e = vec![0.0; self.head.len()];
                e[r] = 1.0;
                Cow::Owned(f.btran(e))
            }
        }
    }

    /// `B⁻¹ b`(密なベクトル `b` を基底で表す)。
    pub(crate) fn solve(&self, b: &[f64]) -> Vec<f64> {
        match &self.repr {
            Repr::Dense(d) => d.solve(b),
            Repr::Factored(f) => f.solve(b.to_vec()),
        }
    }

    /// 位置 `r` の基底変数を `entering` に入れ替える。`alpha = B⁻¹ a_entering`。LU では、更新が一定の数たまったら
    /// 新しい基底を分解し直す(丸めの誤差と eta の手間を捨てる。分解できなければ更新のまま続ける)。
    pub(crate) fn replace(&mut self, sf: &StandardForm, r: usize, entering: usize, alpha: &[f64]) {
        self.head[r] = entering;
        let refactor = match &mut self.repr {
            Repr::Dense(d) => {
                d.replace(r, alpha);
                false
            }
            Repr::Factored(f) => f.replace(r, alpha),
        };
        if refactor && let Some(repr) = factor(sf, &self.head, Factorization::Lu) {
            self.repr = repr;
        }
    }
}

/// 基底変数の並び `head` の B を、持ち方 `kind` で分解する。特異なら `None`。
fn factor(sf: &StandardForm, head: &[usize], kind: Factorization) -> Option<Repr> {
    let column = |k: usize| {
        let mut col = Vec::new();
        sf.for_each_in_column(head[k], |i, v| col.push((i, v)));
        col
    };
    match kind {
        Factorization::DenseInverse => DenseInverse::from_columns(sf.rows, column).map(Repr::Dense),
        Factorization::Lu => Factored::factor(sf.rows, column).map(Repr::Factored),
    }
}
