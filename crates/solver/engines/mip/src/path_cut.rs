//! 在庫の経路の切除平面([`PathSeparator`]、`mip.path_cuts`):在庫の行 `s_{t−1} + x_t − s_t = d_t`(生産量に変数の
//! 上限 `x_t ≤ M y_t`)が在庫の変数でつながった経路を根で 1 回見つけ、期 l ごとに (l, S) 不等式
//! `Σ_{t∈S} x_t ≤ Σ_{t∈S} d_{tl} y_t + s_l`(`d_{tl}` は t〜l 期の需要の和)を、最も破られる S で切除平面にする。
//! 説明は `docs/book/src/techniques/mip/cuts.md`。関連:`var_bound.rs`、`cuts.rs`(呼ぶ側)。

use std::collections::HashMap;

use wingopt_solver_lp::LpData;

use crate::cuts::Cut;
use crate::tolerance::{MIR_SAFETY, PATH_VIOLATION};
use crate::var_bound::VarBounds;

/// 経路の 1 期:生産量 `x`、段取り `y`(`x ≤ M y`)、次の期への在庫 `out`(最後の期には無いこともある)、需要。
#[derive(Debug, Clone, Copy)]
struct Period {
    x: usize,
    y: usize,
    out: Option<usize>,
    demand: f64,
}

/// 在庫の行の経路(期の順)。
pub(crate) struct PathSeparator {
    paths: Vec<Vec<Period>>,
}

impl PathSeparator {
    /// `data` から経路を見つける。在庫の行は、係数を `a` にそろえると `a·x + a·s_in − a·s_out = a·d` の等式
    /// (`s_in`・`s_out` は無くてもよい)で、変数は全て連続かつ下限 0 以上、`x` には `x ≤ M y`(M > 0)がある。
    pub(crate) fn new(data: &LpData, integer: &[bool]) -> Self {
        let bounds = VarBounds::read(data, integer);
        let mut periods: Vec<(Period, Option<usize>)> = Vec::new();
        for i in 0..data.rows_len() {
            if let Some(found) = period(data, integer, &bounds, i) {
                periods.push(found);
            }
        }
        // 在庫の入りの変数 → その期(同じ変数が 2 つの期の入りなら、経路にしない)
        let mut by_in: HashMap<usize, Option<usize>> = HashMap::new();
        for (k, (_, s_in)) in periods.iter().enumerate() {
            if let Some(v) = s_in {
                by_in.entry(*v).and_modify(|e| *e = None).or_insert(Some(k));
            }
        }
        let outs: Vec<usize> = periods.iter().filter_map(|(p, _)| p.out).collect();
        let mut used = vec![false; periods.len()];
        let mut paths = Vec::new();
        for start in 0..periods.len() {
            // 経路の頭:入りが無いか、どの期の出でもない
            let head = periods[start].1.is_none_or(|v| !outs.contains(&v));
            if !head || used[start] {
                continue;
            }
            let mut path = Vec::new();
            let mut k = start;
            loop {
                used[k] = true;
                path.push(periods[k].0);
                let next = periods[k]
                    .0
                    .out
                    .and_then(|v| by_in.get(&v).copied().flatten());
                match next {
                    Some(n) if !used[n] => k = n,
                    _ => break,
                }
            }
            if path.len() >= 2 {
                paths.push(path);
            }
        }
        Self { paths }
    }

    /// 見つけた経路があるか。
    pub(crate) fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// 経路ごと・期 l ごとに、`x` で最も破られる (l, S) 不等式を探す。S は `x*_t > d_{tl} y*_t` の期 t ≤ l。
    pub(crate) fn separate(&self, x: &[f64]) -> Vec<Cut> {
        let mut cuts = Vec::new();
        for path in &self.paths {
            // prefix[t] = 0〜t−1 期の需要の和。d_{tl} = prefix[l + 1] − prefix[t]
            let mut prefix = vec![0.0];
            for p in path {
                prefix.push(prefix[prefix.len() - 1] + p.demand);
            }
            for (l, last) in path.iter().enumerate() {
                let stock = last.out.map_or(0.0, |s| x[s]);
                let mut lhs = -stock;
                let mut terms: Vec<(usize, f64)> = Vec::new();
                for (t, p) in path[..=l].iter().enumerate() {
                    let d = prefix[l + 1] - prefix[t];
                    let gain = x[p.x] - d * x[p.y];
                    if gain > MIR_SAFETY {
                        lhs += gain;
                        terms.push((p.x, 1.0));
                        terms.push((p.y, -d));
                    }
                }
                if terms.is_empty() || lhs <= PATH_VIOLATION * (1.0 + prefix[l + 1]) {
                    continue;
                }
                if let Some(s) = last.out {
                    terms.push((s, -1.0));
                }
                terms.sort_by_key(|&(j, _)| j);
                cuts.push(Cut { terms, rhs: 0.0 });
            }
        }
        cuts
    }
}

/// 行 `row` が在庫の行なら、その期と在庫の入りの変数を返す。
fn period(
    data: &LpData,
    integer: &[bool],
    bounds: &VarBounds,
    row: usize,
) -> Option<(Period, Option<usize>)> {
    let (lo, hi) = (data.row_lower[row], data.row_upper[row]);
    let (vars, coefs) = data.rows.row(row);
    if !hi.is_finite() || hi - lo > MIR_SAFETY * (1.0 + hi.abs()) || vars.len() > 3 {
        return None;
    }
    let ok = |j: usize| !integer[j] && data.lower[j] >= 0.0;
    if !vars.iter().all(|v| ok(v.index())) {
        return None;
    }
    // 生産量:x ≤ M y(d = 0、M > 0、y は下限 0 以上の整数)で、係数が正の変数がちょうど 1 つ
    let produced = |j: usize| {
        bounds.upper[j]
            .filter(|vb| vb.d.abs() <= MIR_SAFETY && vb.e > MIR_SAFETY && data.lower[vb.y] >= 0.0)
    };
    let mut found = None;
    for (v, &c) in vars.iter().zip(coefs) {
        if c > 0.0
            && let Some(vb) = produced(v.index())
        {
            if found.is_some() {
                return None;
            }
            found = Some((v.index(), vb.y, c));
        }
    }
    let (xv, y, scale) = found?;
    let (mut s_in, mut out) = (None, None);
    for (v, &c) in vars.iter().zip(coefs) {
        let j = v.index();
        if j == xv {
            continue;
        }
        let slot = if (c - scale).abs() <= MIR_SAFETY * scale {
            &mut s_in
        } else if (c + scale).abs() <= MIR_SAFETY * scale {
            &mut out
        } else {
            return None;
        };
        if slot.replace(j).is_some() {
            return None;
        }
    }
    let demand = hi / scale;
    (demand >= 0.0).then_some((
        Period {
            x: xv,
            y,
            out,
            demand,
        },
        s_in,
    ))
}

#[cfg(test)]
mod tests {
    use super::{PathSeparator, Period};

    #[test]
    fn violated_l_s_inequality_is_found() {
        // 2 期、需要 (10, 10)、x0 = 20・y0 = 0.5(M = 40)、x1 = 0・y1 = 0、s0 = 10:
        // l = 1、S = {0} で x0 ≤ 20 y0 + s1 → 20 > 10 + 0 で破られる(s1 は無い)。l = 0 でも x0 ≤ 10 y0 + s0 → 20 > 5 + 10
        let sep = PathSeparator {
            paths: vec![vec![
                Period {
                    x: 0,
                    y: 1,
                    out: Some(2),
                    demand: 10.0,
                },
                Period {
                    x: 3,
                    y: 4,
                    out: None,
                    demand: 10.0,
                },
            ]],
        };
        let x = [20.0, 0.5, 10.0, 0.0, 0.0];
        let cuts = sep.separate(&x);
        assert_eq!(cuts.len(), 2);
        assert_eq!(cuts[0].terms, vec![(0, 1.0), (1, -10.0), (2, -1.0)]);
        assert_eq!(cuts[1].terms, vec![(0, 1.0), (1, -20.0)]);
        // 実行可能な整数の点(x0 = 20、y0 = 1、s0 = 10、x1 = 0)を切らない
        let feasible = [20.0, 1.0, 10.0, 0.0, 0.0];
        for cut in &cuts {
            let lhs: f64 = cut.terms.iter().map(|&(j, a)| a * feasible[j]).sum();
            assert!(lhs <= cut.rhs + 1e-9, "{cut:?}");
        }
    }
}
