//! MIR の丸め([`round`]):足し合わせた不等式 `Σ a_j x_j ≤ β` の変数を 0 以上に測り直し(連続変数は最も近い
//! 上下限か変数の上下限 `x ≤ d + e y` から、整数変数は近い方の上下限から)、δ を選んで
//! `Σ F(a'_j/δ) x'_j − s/(δ(1−f)) ≤ ⌊β'/δ⌋` を作り、元の変数に戻す。説明は `docs/book/src/techniques/mip/cuts.md`。
//! 関連:`mir_cut.rs`(足し合わせと呼ぶ側)、`cuts.rs`(`Cut`)。

use std::collections::BTreeMap;

use crate::cuts::Cut;
use crate::tolerance::{
    MIR_DELTAS, MIR_MAX_DYNAMISM, MIR_MAX_FRAC, MIR_MIN_EFFICACY, MIR_MIN_FRAC, MIR_SAFETY,
};
use crate::var_bound::VarBound;

/// 丸めに使う根の状態:整数変数か、LP 緩和の解、上下限、変数の上下限。
pub(crate) struct Point<'a> {
    pub(crate) integer: &'a [bool],
    pub(crate) x: &'a [f64],
    pub(crate) lower: &'a [f64],
    pub(crate) upper: &'a [f64],
    /// 連続変数ごとの `x ≤ d + e y`。
    pub(crate) var_upper: &'a [Option<VarBound>],
    /// 連続変数ごとの `x ≥ d + e y`。
    pub(crate) var_lower: &'a [Option<VarBound>],
}

/// 連続変数の測り直し方。`x'` は 0 以上。
#[derive(Clone, Copy)]
enum Shift {
    /// `x = l + x'`。
    Lower,
    /// `x = u − x'`。
    Upper,
    /// `x = d + e y − x'`。
    VarUpper(VarBound),
    /// `x = d + e y + x'`。
    VarLower(VarBound),
}

/// 0 以上に測り直した整数変数の項:係数、上下限のどちらから測ったか(上限なら `x' = u − x`)、`x'` の値と上限。
struct IntTerm {
    var: usize,
    coef: f64,
    from_upper: bool,
    value: f64,
    range: f64,
}

/// 0 以上に測り直した連続変数の項(係数が負のものだけが切除平面に残る)。
struct ContTerm {
    var: usize,
    coef: f64,
    shift: Shift,
    value: f64,
}

impl Point<'_> {
    /// 連続変数 `j` を最も近い上下限で測り直す(同じ近さなら変数の上下限を選ぶ)。上下限が無ければ `None`。
    fn closest(&self, j: usize) -> Option<(Shift, f64)> {
        let x = self.x[j];
        let at = |vb: &VarBound| vb.d + vb.e * self.x[vb.y];
        let mut best: Option<(Shift, f64)> = None;
        let mut consider = |shift: Shift, distance: f64, prefer: bool| {
            let better = match best {
                None => true,
                Some((_, d)) if prefer => distance <= d + MIR_SAFETY,
                Some((_, d)) => distance < d,
            };
            if better {
                best = Some((shift, distance.max(0.0)));
            }
        };
        if self.lower[j].is_finite() {
            consider(Shift::Lower, x - self.lower[j], false);
        }
        if self.upper[j].is_finite() {
            consider(Shift::Upper, self.upper[j] - x, false);
        }
        if let Some(vb) = self.var_upper[j] {
            consider(Shift::VarUpper(vb), at(&vb) - x, true);
        }
        if let Some(vb) = self.var_lower[j] {
            consider(Shift::VarLower(vb), x - at(&vb), true);
        }
        best
    }

    /// 連続変数 `j` の、最も近い上下限までの距離(上下限が無ければ +∞)。
    pub(crate) fn distance(&self, j: usize) -> f64 {
        self.closest(j).map_or(f64::INFINITY, |(_, d)| d)
    }
}

/// `Σ_{(j,a)∈row} a x_j ≤ rhs` から、`x` で最も効率よく破られる MIR の切除平面を作る(無ければ `None`)。
pub(crate) fn round(row: &BTreeMap<usize, f64>, rhs: f64, p: &Point<'_>) -> Option<Cut> {
    let (ints, conts, beta) = transform(row, rhs, p)?;
    let mut deltas: Vec<f64> = Vec::new();
    for t in ints
        .iter()
        .filter(|t| t.value > MIR_SAFETY && t.value < t.range - MIR_SAFETY)
    {
        let d = t.coef.abs();
        if d > MIR_SAFETY && !deltas.iter().any(|&e| (e - d).abs() <= MIR_SAFETY * d) {
            deltas.push(d);
        }
    }
    deltas.truncate(MIR_DELTAS);
    let mut best: Option<(f64, f64)> = None;
    let try_delta = |delta: f64, best: &mut Option<(f64, f64)>| {
        if let Some(eff) = efficacy(&ints, &conts, beta, delta)
            && best.is_none_or(|(_, e)| eff > e)
        {
            *best = Some((delta, eff));
        }
    };
    for &d in &deltas {
        try_delta(d, &mut best);
    }
    // 良かった δ を 2・4・8 で割ったものも試す
    if let Some((d, _)) = best {
        for k in [2.0, 4.0, 8.0] {
            try_delta(d / k, &mut best);
        }
    }
    let (delta, _) = best?;
    back_transform(&ints, &conts, beta, delta, p)
}

/// 変数を 0 以上に測り直す:連続変数を置き換え(変数の上下限の `e y` は整数変数の係数に足す)、整数変数を近い方の
/// 上下限から測る。返すのは整数の項、連続の項、右辺。上下限の無い変数があれば `None`。
fn transform(
    row: &BTreeMap<usize, f64>,
    rhs: f64,
    p: &Point<'_>,
) -> Option<(Vec<IntTerm>, Vec<ContTerm>, f64)> {
    let mut beta = rhs;
    let mut int_coef: BTreeMap<usize, f64> = BTreeMap::new();
    let mut conts = Vec::new();
    for (&j, &a) in row {
        if p.integer[j] {
            *int_coef.entry(j).or_default() += a;
            continue;
        }
        let (shift, value) = p.closest(j)?;
        let coef = match shift {
            Shift::Lower => {
                beta -= a * p.lower[j];
                a
            }
            Shift::Upper => {
                beta -= a * p.upper[j];
                -a
            }
            Shift::VarUpper(vb) | Shift::VarLower(vb) => {
                beta -= a * vb.d;
                *int_coef.entry(vb.y).or_default() += a * vb.e;
                if matches!(shift, Shift::VarUpper(_)) {
                    -a
                } else {
                    a
                }
            }
        };
        conts.push(ContTerm {
            var: j,
            coef,
            shift,
            value,
        });
    }
    let mut ints = Vec::new();
    for (j, a) in int_coef {
        if a.abs() <= MIR_SAFETY {
            continue;
        }
        let (l, u, x) = (p.lower[j], p.upper[j], p.x[j]);
        let from_upper = match (l.is_finite(), u.is_finite()) {
            (true, true) => u - x < x - l,
            (false, true) => true,
            (true, false) => false,
            (false, false) => return None,
        };
        let (coef, value) = if from_upper {
            beta -= a * u;
            (-a, u - x)
        } else {
            beta -= a * l;
            (a, x - l)
        };
        ints.push(IntTerm {
            var: j,
            coef,
            from_upper,
            value: value.max(0.0),
            range: u - l,
        });
    }
    Some((ints, conts, beta))
}

/// MIR の丸めの関数 `F(a) = ⌊a⌋ + max(0, frac(a) − f) / (1 − f)`。
fn mir_function(a: f64, f: f64) -> f64 {
    let floor = a.floor();
    floor + ((a - floor) - f).max(0.0) / (1.0 - f)
}

/// δ で丸めた切除平面の、測り直した変数での効率(破れの量 / 係数の長さ)。端数 f が範囲外なら `None`。
fn efficacy(ints: &[IntTerm], conts: &[ContTerm], beta: f64, delta: f64) -> Option<f64> {
    let scaled = beta / delta;
    let f = scaled - scaled.floor();
    if !(MIR_MIN_FRAC..=MIR_MAX_FRAC).contains(&f) {
        return None;
    }
    let mut lhs = 0.0;
    let mut norm = 0.0;
    for t in ints {
        let g = mir_function(t.coef / delta, f);
        lhs += g * t.value;
        norm += g * g;
    }
    for t in conts.iter().filter(|t| t.coef < 0.0) {
        let g = t.coef / (delta * (1.0 - f));
        lhs += g * t.value;
        norm += g * g;
    }
    let violation = lhs - scaled.floor();
    (norm > 0.0 && violation > 0.0).then(|| violation / norm.sqrt())
}

/// δ で丸めた切除平面を元の変数に戻し、小さな係数を上下限で外し、係数の最大が 1 になるように割る。係数の幅が
/// 大きすぎるか、`x` での効率が足りなければ `None`。
fn back_transform(
    ints: &[IntTerm],
    conts: &[ContTerm],
    beta: f64,
    delta: f64,
    p: &Point<'_>,
) -> Option<Cut> {
    let scaled = beta / delta;
    let f = scaled - scaled.floor();
    let mut coef: BTreeMap<usize, f64> = BTreeMap::new();
    let mut rhs = scaled.floor();
    for t in ints {
        let g = mir_function(t.coef / delta, f);
        if t.from_upper {
            *coef.entry(t.var).or_default() -= g;
            rhs -= g * p.upper[t.var];
        } else {
            *coef.entry(t.var).or_default() += g;
            rhs += g * p.lower[t.var];
        }
    }
    for t in conts.iter().filter(|t| t.coef < 0.0) {
        let g = t.coef / (delta * (1.0 - f));
        let j = t.var;
        match t.shift {
            Shift::Lower => {
                *coef.entry(j).or_default() += g;
                rhs += g * p.lower[j];
            }
            Shift::Upper => {
                *coef.entry(j).or_default() -= g;
                rhs -= g * p.upper[j];
            }
            Shift::VarUpper(vb) => {
                *coef.entry(j).or_default() -= g;
                *coef.entry(vb.y).or_default() += g * vb.e;
                rhs -= g * vb.d;
            }
            Shift::VarLower(vb) => {
                *coef.entry(j).or_default() += g;
                *coef.entry(vb.y).or_default() -= g * vb.e;
                rhs += g * vb.d;
            }
        }
    }
    finish(coef, rhs, p)
}

/// 係数を整える:最大の係数で割り、小さな係数は上下限で外す(外せなければ `None`)。効率を確かめる。
fn finish(coef: BTreeMap<usize, f64>, rhs: f64, p: &Point<'_>) -> Option<Cut> {
    let scale = coef.values().fold(0.0_f64, |m, a| m.max(a.abs()));
    if scale <= 0.0 || !scale.is_finite() {
        return None;
    }
    let mut rhs = rhs / scale;
    let mut terms = Vec::with_capacity(coef.len());
    for (j, a) in coef {
        let a = a / scale;
        if a.abs() * MIR_MAX_DYNAMISM >= 1.0 {
            terms.push((j, a));
            continue;
        }
        // a x を、a > 0 なら下限、a < 0 なら上限で置き換えて外す(左辺が小さくなる側なので妥当)
        let bound = if a > 0.0 { p.lower[j] } else { p.upper[j] };
        if !bound.is_finite() {
            return None;
        }
        rhs -= a * bound;
    }
    rhs += MIR_SAFETY * (1.0 + rhs.abs());
    let activity: f64 = terms.iter().map(|&(j, a)| a * p.x[j]).sum();
    let norm = terms.iter().map(|&(_, a)| a * a).sum::<f64>().sqrt();
    let efficient = norm > 0.0 && (activity - rhs) / norm >= MIR_MIN_EFFICACY;
    efficient.then_some(Cut { terms, rhs })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{Point, round};
    use crate::var_bound::VarBound;

    #[test]
    fn single_node_flow_gives_the_flow_cover_inequality() {
        // 需要 3 を、x ≤ 5 y(段取り y)か、段取りの要らない z ≤ 10 で満たす:x + z ≥ 3。x* = 3、y* = 0.6、z* = 0 を
        // 切る流れの被覆 z ≥ 3 (1 − y)(y = 0 なら z だけで満たす)が出る
        let integer = [false, true, false];
        let (lower, upper) = ([0.0, 0.0, 0.0], [5.0, 1.0, 10.0]);
        let x = [3.0, 0.6, 0.0];
        let var_upper = [
            Some(VarBound {
                y: 1,
                e: 5.0,
                d: 0.0,
            }),
            None,
            None,
        ];
        let var_lower = [None, None, None];
        let p = Point {
            integer: &integer,
            x: &x,
            lower: &lower,
            upper: &upper,
            var_upper: &var_upper,
            var_lower: &var_lower,
        };
        let row = BTreeMap::from([(0, -1.0), (2, -1.0)]);
        let cut = round(&row, -3.0, &p).unwrap();
        // −y − z/3 ≤ −1(係数の最大が 1)
        assert_eq!(cut.terms.len(), 2, "{cut:?}");
        assert_eq!((cut.terms[0].0, cut.terms[1].0), (1, 2));
        assert!((cut.terms[0].1 + 1.0).abs() < 1e-9, "{cut:?}");
        assert!((cut.terms[1].1 + 1.0 / 3.0).abs() < 1e-9, "{cut:?}");
        assert!((cut.rhs + 1.0).abs() < 1e-6, "{cut:?}");
        // 実行可能な整数の点を切らない:y = 0 なら z ≥ 3、y = 1 なら z ≥ 0
        for (y, z) in [(0.0, 3.0), (1.0, 0.0), (0.0, 10.0)] {
            assert!(-y - z / 3.0 <= cut.rhs + 1e-9);
        }
    }
}
