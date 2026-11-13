//! 係数の尺度の調整(scaling):行 i に `r_i`、列 j に `c_j` を掛けて `Ã = R A C` とし、係数の大きさを 1 の近くに揃える。
//!
//! 変数は `x = C x̃`、費用は `c̃ = C c`、変数の上下限は `l / c_j`、行の上下限は `r_i ·` 倍にする。目的値は変わらない。
//! 倍率は 2 のべきに丸め、掛け算で丸め誤差が入らないようにする。説明と数式は `docs/book/src/techniques/lp/scaling.md`。
//! 関連:`mod.rs`(前処理の順序)。

use crate::LpData;
use crate::tolerance::GEOMETRIC_SCALING_PASSES;

/// 尺度の調整の方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scaling {
    /// 調整しない(ベース)。
    Off,
    /// 行と列を、係数の絶対値の最大と最小の幾何平均で割る(数回繰り返す)。
    Geometric,
    /// 行を係数の絶対値の最大で割り、続けて列を最大で割る。
    Equilibration,
}

/// 解を元の尺度に戻すための列の倍率。
pub(crate) struct Unscale {
    column: Vec<f64>,
}

impl Unscale {
    /// 尺度を調整した LP の解 `x̃` を、元の変数 `x = C x̃` に戻す。
    pub(crate) fn restore(&self, scaled: &[f64]) -> Vec<f64> {
        scaled
            .iter()
            .zip(&self.column)
            .map(|(v, c)| v * c)
            .collect()
    }

    /// 尺度を調整した LP の被約費用 `d̃` を元の変数のものに戻す(`x = C x̃` なので `d_j = d̃_j / c_j`)。
    pub(crate) fn restore_reduced(&self, scaled: &[f64]) -> Vec<f64> {
        scaled
            .iter()
            .zip(&self.column)
            .map(|(d, c)| d / c)
            .collect()
    }
}

/// LP の尺度を調整する。`Scaling::Off` なら `None`(元の LP をそのまま使う)。
pub(crate) fn scale(data: &LpData, method: Scaling) -> Option<(LpData, Unscale)> {
    let (row, column) = match method {
        Scaling::Off => return None,
        Scaling::Geometric => geometric(data),
        Scaling::Equilibration => equilibration(data),
    };
    let (row, column): (Vec<f64>, Vec<f64>) = (
        row.into_iter().map(power_of_two).collect(),
        column.into_iter().map(power_of_two).collect(),
    );
    let mut scaled = data.clone();
    for (i, &r) in row.iter().enumerate() {
        for k in scaled.rows.start[i]..scaled.rows.start[i + 1] {
            scaled.rows.coef[k] *= r * column[scaled.rows.var[k].index()];
        }
        scaled.row_lower[i] *= r;
        scaled.row_upper[i] *= r;
    }
    for (j, &c) in column.iter().enumerate() {
        scaled.lower[j] /= c;
        scaled.upper[j] /= c;
        scaled.cost[j] *= c;
    }
    Some((scaled, Unscale { column }))
}

/// 幾何平均による倍率:行・列の順に `1 / sqrt(max |ã| · min |ã|)` を掛けることを繰り返す。
fn geometric(data: &LpData) -> (Vec<f64>, Vec<f64>) {
    let mut row = vec![1.0; data.rows_len()];
    let mut column = vec![1.0; data.vars()];
    for _ in 0..GEOMETRIC_SCALING_PASSES {
        let (row_max, row_min) = extremes(data, &row, &column, Axis::Row);
        for (r, (hi, lo)) in row.iter_mut().zip(row_max.iter().zip(&row_min)) {
            if *hi > 0.0 {
                *r /= (hi * lo).sqrt();
            }
        }
        let (col_max, col_min) = extremes(data, &row, &column, Axis::Column);
        for (c, (hi, lo)) in column.iter_mut().zip(col_max.iter().zip(&col_min)) {
            if *hi > 0.0 {
                *c /= (hi * lo).sqrt();
            }
        }
    }
    (row, column)
}

/// 最大値による倍率:行を `1 / max |a|`、続けて列を `1 / max |r a|` にする。
fn equilibration(data: &LpData) -> (Vec<f64>, Vec<f64>) {
    let mut row = vec![1.0; data.rows_len()];
    let mut column = vec![1.0; data.vars()];
    let (row_max, _) = extremes(data, &row, &column, Axis::Row);
    for (r, hi) in row.iter_mut().zip(&row_max) {
        if *hi > 0.0 {
            *r = 1.0 / hi;
        }
    }
    let (col_max, _) = extremes(data, &row, &column, Axis::Column);
    for (c, hi) in column.iter_mut().zip(&col_max) {
        if *hi > 0.0 {
            *c = 1.0 / hi;
        }
    }
    (row, column)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Row,
    Column,
}

/// 倍率を掛けた係数の絶対値の、行ごと(または列ごと)の (最大, 最小)。項の無い行・列は (0, 0)。
fn extremes(data: &LpData, row: &[f64], column: &[f64], axis: Axis) -> (Vec<f64>, Vec<f64>) {
    let len = if axis == Axis::Row {
        row.len()
    } else {
        column.len()
    };
    let (mut hi, mut lo) = (vec![0.0_f64; len], vec![f64::INFINITY; len]);
    for (i, &r) in row.iter().enumerate() {
        for (j, a) in data.row_terms(i) {
            let v = (a * r * column[j]).abs();
            if v == 0.0 {
                continue;
            }
            let k = if axis == Axis::Row { i } else { j };
            hi[k] = hi[k].max(v);
            lo[k] = lo[k].min(v);
        }
    }
    for l in &mut lo {
        if l.is_infinite() {
            *l = 0.0;
        }
    }
    (hi, lo)
}

/// 最も近い 2 のべき(掛けても仮数部が変わらない)。
fn power_of_two(v: f64) -> f64 {
    v.log2().round().exp2()
}
