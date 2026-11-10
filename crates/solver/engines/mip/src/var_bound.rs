//! 変数の上下限([`VarBounds`]):連続変数 1 つと整数変数 1 つの行から、`x ≤ d + e y`(か `x ≥ d + e y`)を読む。
//! ロットサイジングの段取りと生産量の行 `x_t ≤ M y_t` など。混合整数丸めの置き換え(`mir_round.rs`)と、在庫の経路の
//! 切除平面(`path_cut.rs`)で使う。関連:`mir_cut.rs`(`mip.mir_cuts = auto` の判定)。

use wingopt_solver_lp::LpData;

use crate::tolerance::MIR_SAFETY;

/// 変数の上下限 `x ≤ d + e y`(か `x ≥ d + e y`)。`y` は整数変数。
#[derive(Debug, Clone, Copy)]
pub(crate) struct VarBound {
    pub(crate) y: usize,
    pub(crate) e: f64,
    pub(crate) d: f64,
}

/// 連続変数ごとの変数の上下限(変数ごとに最初に見つけたもの)。
pub(crate) struct VarBounds {
    /// `x ≤ d + e y`。
    pub(crate) upper: Vec<Option<VarBound>>,
    /// `x ≥ d + e y`。
    pub(crate) lower: Vec<Option<VarBound>>,
}

impl VarBounds {
    /// `data` の 2 変数の行から読む。
    pub(crate) fn read(data: &LpData, integer: &[bool]) -> Self {
        let vars_len = data.vars();
        let mut upper: Vec<Option<VarBound>> = vec![None; vars_len];
        let mut lower: Vec<Option<VarBound>> = vec![None; vars_len];
        for i in 0..data.rows_len() {
            let (vars, coefs) = data.rows.row(i);
            if vars.len() != 2 {
                continue;
            }
            let (first, second) = (vars[0].index(), vars[1].index());
            let (cont, int, cont_coef, int_coef) = match (integer[first], integer[second]) {
                (false, true) => (first, second, coefs[0], coefs[1]),
                (true, false) => (second, first, coefs[1], coefs[0]),
                _ => continue,
            };
            // side · (cont_coef x + int_coef y) ≤ bound
            for (side, bound) in [(1.0, data.row_upper[i]), (-1.0, -data.row_lower[i])] {
                let scaled = side * cont_coef;
                if !bound.is_finite() || scaled.abs() <= MIR_SAFETY {
                    continue;
                }
                let vb = VarBound {
                    y: int,
                    e: -side * int_coef / scaled,
                    d: bound / scaled,
                };
                // 係数が正なら x ≤ d + e y、負なら x ≥ d + e y
                let slot = if scaled > 0.0 {
                    &mut upper[cont]
                } else {
                    &mut lower[cont]
                };
                slot.get_or_insert(vb);
            }
        }
        Self { upper, lower }
    }
}

/// 変数の上下限の行(連続変数 1 つと整数変数 1 つで、どちらかの側が有限な行)があるか(`mip.mir_cuts = auto`)。
pub(crate) fn has_var_bounds(data: &LpData, integer: &[bool]) -> bool {
    (0..data.rows_len()).any(|i| {
        let (vars, _) = data.rows.row(i);
        let bounded = data.row_lower[i].is_finite() || data.row_upper[i].is_finite();
        bounded && vars.len() == 2 && integer[vars[0].index()] != integer[vars[1].index()]
    })
}
