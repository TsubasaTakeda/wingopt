//! LP のメモリ上の形 [`LpData`]:`min cᵀx + c₀  s.t. l_r ≤ A x ≤ u_r, l ≤ x ≤ u`(最小化の向き)。
//!
//! IR の `Model` から作り(有効な行だけ、辞書式目的は 1 レベル)、presolve・標準形・MIP の分枝が直接使う。
//! IR を経由せずに上下限を書き換えて解き直せるよう公開する(ADR 0010・0011)。関連:`standard_form.rs`、`prepare/`。

use wingopt_ir::{Model, Sense, SparseRows};

use crate::tolerance::{INEXACT_FEASIBILITY, OPTIMAL_FEASIBILITY};

/// 上下限と制約の違反の最大([`LpData::infeasibility`])。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Infeasibility {
    /// 違反の量の最大(絶対値)。
    pub absolute: f64,
    /// 違反の量を `1 + |破った側の上下限|` で割った値の最大(相対値)。
    pub relative: f64,
}

impl Infeasibility {
    /// 違反が無いとみなせる(最適と申告してよい):絶対値の最大が `OPTIMAL_FEASIBILITY` 以下。
    #[must_use]
    pub fn is_negligible(&self) -> bool {
        self.absolute <= OPTIMAL_FEASIBILITY
    }

    /// 違反が丸め誤差程度(「最適だが微小な違反あり」と申告してよい):相対値の最大が `INEXACT_FEASIBILITY` 以下。
    #[must_use]
    pub fn is_rounding_level(&self) -> bool {
        self.relative <= INEXACT_FEASIBILITY
    }

    /// 理由に書く文(例:「解が上下限か制約を最大 9.7e-7(相対 1.2e-8)破ります」)。
    #[must_use]
    pub fn describe(&self) -> String {
        format!(
            "解が上下限か制約を最大 {:.1e}(相対 {:.1e})破ります",
            self.absolute, self.relative
        )
    }
}

/// 値 `v` が `[lo, up]` を外れる量の (絶対値, 相対値)。外れていなければ (0, 0)。
fn outside(v: f64, lo: f64, up: f64) -> (f64, f64) {
    if v < lo {
        (lo - v, (lo - v) / (1.0 + lo.abs()))
    } else if v > up {
        (v - up, (v - up) / (1.0 + up.abs()))
    } else {
        (0.0, 0.0)
    }
}

/// LP のメモリ上の形。費用と定数項は最小化の向きで持つ。
#[derive(Debug, Clone, PartialEq)]
pub struct LpData {
    /// 変数の下限(-∞ を含む)。
    pub lower: Vec<f64>,
    /// 変数の上限(+∞ を含む)。
    pub upper: Vec<f64>,
    /// 費用(最小化の向き)。
    pub cost: Vec<f64>,
    /// 目的の定数項(最小化の向き)。
    pub constant: f64,
    /// 元の向きへの符号(最小化は +1、最大化は -1)。元の目的値は `sense_sign · (cᵀx + c₀)`。
    pub sense_sign: f64,
    /// 制約の係数(CSR、行は正規形)。
    pub rows: SparseRows,
    /// 行の下限。
    pub row_lower: Vec<f64>,
    /// 行の上限。
    pub row_upper: Vec<f64>,
}

impl LpData {
    /// モデルから作る。無効グループの行と、上下限が両方 ±∞ の行は使わない。
    ///
    /// # Errors
    ///
    /// 辞書式目的が 2 レベル以上の場合(LP は 1 レベルだけを扱う)。
    pub fn from_model(model: &Model) -> Result<Self, String> {
        let n = model.vars.len();
        let lin = &model.linear;
        let mut rows = SparseRows::default();
        let (mut row_lower, mut row_upper) = (Vec::new(), Vec::new());
        for i in 0..lin.len() {
            let row = lin.row(i);
            let active = model.groups.active[row.group.index()];
            if active && (row.lower.is_finite() || row.upper.is_finite()) {
                rows.push_row(row.vars.iter().copied().zip(row.coefs.iter().copied()));
                row_lower.push(row.lower);
                row_upper.push(row.upper);
            }
        }
        let obj = &model.objective;
        let sense_sign = if obj.sense == Sense::Maximize {
            -1.0
        } else {
            1.0
        };
        let mut cost = vec![0.0; n];
        let mut constant = 0.0;
        match obj.levels.as_slice() {
            [] => {}
            [level] => {
                for &(term, w) in &level.weights {
                    let (vars, coefs) = obj.terms.rows.row(term.index());
                    for (v, &a) in vars.iter().zip(coefs) {
                        cost[v.index()] += sense_sign * w * a;
                    }
                    constant += sense_sign * w * obj.terms.constant[term.index()];
                }
            }
            _ => return Err("wingopt.lp は辞書式目的の 1 レベルだけを扱います".to_owned()),
        }
        Ok(Self {
            lower: model.vars.lb.clone(),
            upper: model.vars.ub.clone(),
            cost,
            constant,
            sense_sign,
            rows,
            row_lower,
            row_upper,
        })
    }

    /// 変数の数。
    #[must_use]
    pub fn vars(&self) -> usize {
        self.lower.len()
    }

    /// 行の数。
    #[must_use]
    pub fn rows_len(&self) -> usize {
        self.row_lower.len()
    }

    /// 変数の値 `x` での元の向きの目的値。
    #[must_use]
    pub fn objective_value(&self, x: &[f64]) -> f64 {
        let c_x: f64 = self.cost.iter().zip(x).map(|(c, v)| c * v).sum();
        self.sense_sign * (c_x + self.constant)
    }

    /// 変数の値 `x` が上下限と制約を破る量の最大(破っていなければ 0)。
    #[must_use]
    pub fn infeasibility(&self, x: &[f64]) -> Infeasibility {
        let bounds = x
            .iter()
            .zip(self.lower.iter().zip(&self.upper))
            .map(|(&v, (&lo, &up))| outside(v, lo, up));
        let rows = (0..self.rows_len()).map(|i| {
            outside(
                self.rows.evaluate(i, x),
                self.row_lower[i],
                self.row_upper[i],
            )
        });
        bounds
            .chain(rows)
            .fold(Infeasibility::default(), |m, (absolute, relative)| {
                Infeasibility {
                    absolute: m.absolute.max(absolute),
                    relative: m.relative.max(relative),
                }
            })
    }
    /// 行 `i` の項を `(変数の添字, 係数)` で返す。
    pub(crate) fn row_terms(&self, i: usize) -> impl Iterator<Item = (usize, f64)> + '_ {
        let (vars, coefs) = self.rows.row(i);
        vars.iter().map(|v| v.index()).zip(coefs.iter().copied())
    }
}
