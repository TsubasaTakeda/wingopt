//! 混合整数丸めの切除平面([`MirSeparator`]、`mip.mir_cuts`):行を基の不等式にし、破られる切除平面が出なければ、
//! 上下限から最も遠い連続変数を消すように別の行を足し合わせる(`MIR_AGGREGATIONS` 本まで)。丸めは `mir_round.rs`。
//! ロットサイジングの (l, S) 不等式や、段取りと生産量の流れの被覆の切除平面はこの形で出る。
//! 説明は `docs/book/src/techniques/mip/cuts.md`。関連:`cuts.rs`(呼ぶ側)。

use std::collections::BTreeMap;

use wingopt_solver_lp::LpData;

use crate::cuts::Cut;
use crate::mir_round::{Point, round};
use crate::tolerance::{MIR_AGGREGATIONS, MIR_ROW_LIMIT, MIR_SAFETY};

/// 変数の上下限 `x ≤ d + e y`(か `x ≥ d + e y`)。`y` は整数変数。
#[derive(Debug, Clone, Copy)]
pub(crate) struct VarBound {
    pub(crate) y: usize,
    pub(crate) e: f64,
    pub(crate) d: f64,
}

/// 根で 1 回作る:変数 → 現れる行(列の向きの索引)と、連続変数の変数の上下限。
pub(crate) struct MirSeparator {
    columns: Vec<Vec<(usize, f64)>>,
    var_upper: Vec<Option<VarBound>>,
    var_lower: Vec<Option<VarBound>>,
}

/// 足し合わせた不等式 `Σ a_j x_j ≤ rhs` と、使った行。
struct Aggregate {
    row: BTreeMap<usize, f64>,
    rhs: f64,
    used: Vec<usize>,
}

/// 変数の上下限の行(連続変数 1 つと整数変数 1 つで、どちらかの側が有限な行)があるか(`mip.mir_cuts = auto`)。
pub(crate) fn has_var_bounds(data: &LpData, integer: &[bool]) -> bool {
    (0..data.rows_len()).any(|i| {
        let (vars, _) = data.rows.row(i);
        let bounded = data.row_lower[i].is_finite() || data.row_upper[i].is_finite();
        bounded && vars.len() == 2 && integer[vars[0].index()] != integer[vars[1].index()]
    })
}

impl MirSeparator {
    /// `data` から作る。連続変数 1 つと整数変数 1 つの行から、変数の上下限を読む(変数ごとに最初のもの)。
    pub(crate) fn new(data: &LpData, integer: &[bool]) -> Self {
        let vars_len = data.vars();
        let mut columns: Vec<Vec<(usize, f64)>> = vec![Vec::new(); vars_len];
        let mut var_upper: Vec<Option<VarBound>> = vec![None; vars_len];
        let mut var_lower: Vec<Option<VarBound>> = vec![None; vars_len];
        for i in 0..data.rows_len() {
            let (vars, coefs) = data.rows.row(i);
            for (v, &a) in vars.iter().zip(coefs) {
                columns[v.index()].push((i, a));
            }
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
                    &mut var_upper[cont]
                } else {
                    &mut var_lower[cont]
                };
                slot.get_or_insert(vb);
            }
        }
        Self {
            columns,
            var_upper,
            var_lower,
        }
    }

    /// 全ての行の両側を基にして、`x` で破られる MIR の切除平面を探す。`lower`・`upper` は根の上下限。
    pub(crate) fn separate(
        &self,
        data: &LpData,
        integer: &[bool],
        x: &[f64],
        (lower, upper): (&[f64], &[f64]),
    ) -> Vec<Cut> {
        let point = Point {
            integer,
            x,
            lower,
            upper,
            var_upper: &self.var_upper,
            var_lower: &self.var_lower,
        };
        let mut cuts = Vec::new();
        for i in 0..data.rows_len() {
            if data.rows.row(i).0.len() > MIR_ROW_LIMIT {
                continue;
            }
            for side in [1.0, -1.0] {
                let Some(mut agg) = Aggregate::start(data, i, side) else {
                    continue;
                };
                for step in 0..=MIR_AGGREGATIONS {
                    if let Some(cut) = round(&agg.row, agg.rhs, &point) {
                        cuts.push(cut);
                        break;
                    }
                    if step == MIR_AGGREGATIONS || !self.eliminate(data, &mut agg, &point) {
                        break;
                    }
                }
            }
        }
        cuts
    }

    /// 上下限から最も遠い連続変数を、それを含む別の行を足し合わせて消す。消せる変数が無ければ `false`。
    fn eliminate(&self, data: &LpData, agg: &mut Aggregate, point: &Point<'_>) -> bool {
        let mut best: Option<(usize, usize, f64, f64)> = None;
        for (&j, &a) in &agg.row {
            if point.integer[j] || a.abs() <= MIR_SAFETY {
                continue;
            }
            let distance = point.distance(j);
            if distance <= MIR_SAFETY || best.is_some_and(|(_, _, _, d)| d >= distance) {
                continue;
            }
            if let Some((r, lambda)) = self.partner(data, agg, j, a) {
                best = Some((j, r, lambda, distance));
            }
        }
        let Some((_, r, lambda, _)) = best else {
            return false;
        };
        agg.add(data, r, lambda);
        true
    }

    /// 足し合わせて変数 `j`(足し合わせた行での係数 `a`)を消せる行と倍率。等式の行、短い行を先に選ぶ。
    fn partner(&self, data: &LpData, agg: &Aggregate, j: usize, a: f64) -> Option<(usize, f64)> {
        self.columns[j]
            .iter()
            .filter(|&&(r, c)| !agg.used.contains(&r) && c.abs() > MIR_SAFETY)
            .filter_map(|&(r, c)| {
                let lambda = -a / c;
                // λ > 0 なら行の上側、λ < 0 なら下側を使う
                let side = if lambda > 0.0 {
                    data.row_upper[r]
                } else {
                    data.row_lower[r]
                };
                let len = data.rows.row(r).0.len();
                (side.is_finite() && len <= MIR_ROW_LIMIT).then(|| {
                    let (lo, hi) = (data.row_lower[r], data.row_upper[r]);
                    let equality = hi - lo <= MIR_SAFETY * (1.0 + hi.abs());
                    ((!equality, len, r), lambda)
                })
            })
            .min_by(|p, q| p.0.cmp(&q.0))
            .map(|((_, _, r), lambda)| (r, lambda))
    }
}

impl Aggregate {
    /// 行 `i` の `side` の側(`1` なら `Σ a x ≤ 上限`、`−1` なら `−Σ a x ≤ −下限`)。その側が無限なら `None`。
    fn start(data: &LpData, i: usize, side: f64) -> Option<Self> {
        let bound = if side > 0.0 {
            data.row_upper[i]
        } else {
            data.row_lower[i]
        };
        if !bound.is_finite() {
            return None;
        }
        let (vars, coefs) = data.rows.row(i);
        let row = vars
            .iter()
            .zip(coefs)
            .map(|(v, &a)| (v.index(), side * a))
            .collect();
        Some(Self {
            row,
            rhs: side * bound,
            used: vec![i],
        })
    }

    /// 行 `r` を `lambda` 倍して足す(`lambda > 0` なら上側、`< 0` なら下側の不等式を使う)。消えた項は外す。
    fn add(&mut self, data: &LpData, r: usize, lambda: f64) {
        let bound = if lambda > 0.0 {
            data.row_upper[r]
        } else {
            data.row_lower[r]
        };
        let (vars, coefs) = data.rows.row(r);
        for (v, &a) in vars.iter().zip(coefs) {
            *self.row.entry(v.index()).or_default() += lambda * a;
        }
        self.row.retain(|_, a| a.abs() > MIR_SAFETY);
        self.rhs += lambda * bound;
        self.used.push(r);
    }
}
