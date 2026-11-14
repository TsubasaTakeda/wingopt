//! 「ちょうど 1 つが 1」の組([`ExactlyOne`]、`mip.exactly_one`):0-1 変数の等式 `Σ x = 1` を互いに素に選んで組にし、
//! 行ごとに、組のほぼ全ての変数を含む組の位置を前もって数える(行に無い変数は係数 0 とみなす。係数 0 の項は行に
//! 現れないので、開始時刻 0 の変数が抜けることがある。抜けてよいのは `GROUP_MISSING` 個まで)。上下限の伝播(`propagate.rs`)は、そのような組の寄与を
//! 1 つずつ足さず、「1 になる 1 つの変数の係数」として扱う(時刻添字型の開始時刻の和 `Σ t x_t` から時間窓が出る)。
//! 説明は `docs/book/src/techniques/mip/propagation.md`。関連:`propagate.rs`(使う側)。

use wingopt_solver_lp::LpData;

use crate::tolerance::{GROUP_MISSING, INTEGRALITY};

/// 組と、行ごとの組の位置。
pub(crate) struct ExactlyOne {
    /// 行 `i` の項 `t` が、行が全ての変数を含む組の何番目(行の中の通し番号)に入るか。
    slots: Vec<Vec<Option<usize>>>,
    /// 行 `i` の組ごとの、行に無い組の変数(係数 0 とみなす)。
    missing: Vec<Vec<Vec<usize>>>,
}

/// 行の中の組:項ごとの組の位置(組として扱わない項は `None`)と、組ごとの行に無い変数。
pub(crate) type RowGroups<'a> = (&'a [Option<usize>], &'a [Vec<usize>]);

/// 1 つの組の、今の上下限での寄与の範囲(1 に決まった変数があればその係数)。
#[derive(Clone, Copy)]
pub(crate) struct Part {
    pub(crate) min: f64,
    pub(crate) max: f64,
    /// 1 になりうる変数があるか(無ければ行は満たせない)。
    pub(crate) open: bool,
}

impl ExactlyOne {
    /// `data` の行から組を作る(根で 1 回)。組は、係数が全て 1 で上下限が 1 の 0-1 変数の等式を、変数を共有しない
    /// ものから前の順に選ぶ。
    pub(crate) fn new(data: &LpData, integer: &[bool]) -> Self {
        let (n, m) = (data.vars(), data.rows_len());
        let binary = |j: usize| integer[j] && data.lower[j] >= 0.0 && data.upper[j] <= 1.0;
        let mut group_of: Vec<Option<usize>> = vec![None; n];
        // 組を定める行(その行では組として扱っても何も詰まらないので扱わない)
        let mut defines: Vec<Option<usize>> = vec![None; m];
        let mut members: Vec<Vec<usize>> = Vec::new();
        for (i, define) in defines.iter_mut().enumerate() {
            let (vars, coefs) = data.rows.row(i);
            let exact = (data.row_lower[i] - 1.0).abs() <= INTEGRALITY
                && (data.row_upper[i] - 1.0).abs() <= INTEGRALITY
                && vars.len() >= 2
                && coefs.iter().all(|&a| (a - 1.0).abs() <= INTEGRALITY)
                && vars
                    .iter()
                    .all(|v| binary(v.index()) && group_of[v.index()].is_none());
            if exact {
                for v in vars {
                    group_of[v.index()] = Some(members.len());
                }
                *define = Some(members.len());
                members.push(vars.iter().map(|v| v.index()).collect());
            }
        }
        let mut slots = Vec::with_capacity(m);
        let mut missing = Vec::with_capacity(m);
        for (i, &define) in defines.iter().enumerate() {
            let (vars, _) = data.rows.row(i);
            // 行に入る組の変数の数を数え、抜けが GROUP_MISSING 個までなら組として扱う
            let mut seen: Vec<(usize, usize)> = Vec::new();
            for v in vars {
                if let Some(g) = group_of[v.index()] {
                    match seen.iter_mut().find(|(h, _)| *h == g) {
                        Some((_, c)) => *c += 1,
                        None => seen.push((g, 1)),
                    }
                }
            }
            let whole: Vec<usize> = seen
                .iter()
                .filter(|&&(g, c)| members[g].len() - c <= GROUP_MISSING && define != Some(g))
                .map(|&(g, _)| g)
                .collect();
            let row_slots = vars
                .iter()
                .map(|v| group_of[v.index()].and_then(|g| whole.iter().position(|&h| h == g)))
                .collect();
            let in_row: Vec<usize> = vars.iter().map(|v| v.index()).collect();
            let row_missing = whole
                .iter()
                .map(|&g| {
                    members[g]
                        .iter()
                        .copied()
                        .filter(|j| !in_row.contains(j))
                        .collect()
                })
                .collect();
            slots.push(row_slots);
            missing.push(row_missing);
        }
        Self { slots, missing }
    }

    /// 組を 2 つ以上丸ごと含む行があるか(時刻添字型の先行の行。`mip.clique_cuts = auto`)。
    pub(crate) fn links_groups(&self) -> bool {
        self.missing.iter().any(|groups| groups.len() >= 2)
    }

    /// 行 `i` の項ごとの組の位置(組として扱わない項は `None`)と、組ごとの行に無い変数。
    pub(crate) fn row(&self, i: usize) -> RowGroups<'_> {
        (&self.slots[i], &self.missing[i])
    }
}

/// 行の項 `row` のうち組に入るものの寄与の範囲を、組ごとに求める(`slots[t]` は項 `t` の組の位置、`missing[s]` は
/// 組 `s` の行に無い変数で、1 になれば寄与は 0)。
pub(crate) fn parts(
    row: &[(usize, f64)],
    slots: &[Option<usize>],
    missing: &[Vec<usize>],
    lower: &[f64],
    upper: &[f64],
) -> Vec<Part> {
    let count = missing.len();
    let mut parts = vec![
        Part {
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
            open: false,
        };
        count
    ];
    let mut fixed: Vec<Option<f64>> = vec![None; count];
    for (&(j, a), slot) in row.iter().zip(slots) {
        let Some(s) = *slot else {
            continue;
        };
        if lower[j] > 0.5 {
            fixed[s] = Some(a);
        }
        if upper[j] > 0.5 {
            let p = &mut parts[s];
            p.min = p.min.min(a);
            p.max = p.max.max(a);
            p.open = true;
        }
    }
    for ((p, f), absent) in parts.iter_mut().zip(fixed.iter_mut()).zip(missing) {
        for &j in absent {
            if lower[j] > 0.5 {
                *f = Some(0.0);
            }
            if upper[j] > 0.5 {
                p.min = p.min.min(0.0);
                p.max = p.max.max(0.0);
                p.open = true;
            }
        }
    }
    for (p, f) in parts.iter_mut().zip(fixed) {
        if let Some(a) = f {
            (p.min, p.max) = (a, a);
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use wingopt_ir::{SparseRows, VarId};
    use wingopt_solver_lp::LpData;

    use super::ExactlyOne;

    /// 組 {0..6}・{6..12}(開始時刻 0〜5 の 2 つの仕事)と、もう 1 本の行 `row ≤ −1` からなる LP。
    fn lp(row: &[(u32, f64)]) -> LpData {
        let mut rows = SparseRows::default();
        rows.push_row((0..6).map(|j| (VarId(j), 1.0)));
        rows.push_row((6..12).map(|j| (VarId(j), 1.0)));
        rows.push_row(row.iter().map(|&(j, a)| (VarId(j), a)));
        LpData {
            lower: vec![0.0; 12],
            upper: vec![1.0; 12],
            cost: vec![0.0; 12],
            constant: 0.0,
            sense_sign: 1.0,
            rows,
            row_lower: vec![1.0, 1.0, f64::NEG_INFINITY],
            row_upper: vec![1.0, 1.0, -1.0],
        }
    }

    /// 開始時刻の和の先行の行(時刻 0 の変数は係数 0 で行に無い)は 2 つの組を丸ごと含むが、組から 1 変数ずつの行は
    /// 含まない。
    #[test]
    fn precedence_rows_link_groups_but_pair_rows_do_not() {
        let integer = [true; 12];
        let times = |first: u32, sign: f64| (1..6).map(move |t| (first + t, sign * f64::from(t)));
        let precedence: Vec<(u32, f64)> = times(0, 1.0).chain(times(6, -1.0)).collect();
        assert!(ExactlyOne::new(&lp(&precedence), &integer).links_groups());
        let pair = lp(&[(0, 1.0), (6, 1.0)]);
        assert!(!ExactlyOne::new(&pair, &integer).links_groups());
    }
}
