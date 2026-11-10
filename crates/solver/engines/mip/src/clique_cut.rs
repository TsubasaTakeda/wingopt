//! クリークの切除平面([`ConflictGraph`]、`mip.clique_cuts`):0-1 変数のリテラル(`x_j` か `1 − x_j`)どうしで、
//! 両方を 1 にできない組を結んだ衝突グラフを根で 1 回作り、LP 緩和の解で値の和が 1 を超えるクリーク K を探して
//! `Σ_{l∈K} l ≤ 1` を切除平面にする。グラフ彩色の割り当て型では、`x_{uc} + x_{vc} ≤ 1`(隣は違う色)と
//! `x_{vc} ≤ y_c`(`x_{vc}` と `1 − y_c` の衝突)から `Σ_{v∈K} x_{vc} ≤ y_c` が出る。
//! 説明は `docs/book/src/techniques/mip/cuts.md`。関連:`cuts.rs`(呼ぶ側)、`cover_cut.rs`(同じ形の切除平面)。

use wingopt_solver_lp::LpData;

use crate::cover_cut::Cut;
use crate::tolerance::{CLIQUE_ROW_LIMIT, CUT_VIOLATION, INTEGRALITY};

/// 衝突グラフ。リテラル `2j` は `x_j = 1`、`2j + 1` は `x_j = 0`(`1 − x_j = 1`)。
pub(crate) struct ConflictGraph {
    /// リテラル → 両方を 1 にできないリテラル(昇順)。
    adj: Vec<Vec<usize>>,
}

impl ConflictGraph {
    /// `data` の行から作る(根で 1 回)。`binary(j)` は j が 0-1 変数か。2 変数の行は 0-1 の 4 通りを調べ、それより
    /// 長い行は、係数が全て同じ正の値で高々 1 つしか 1 にできないもの(`CLIQUE_ROW_LIMIT` 変数まで)の全ての組を結ぶ。
    pub(crate) fn new(data: &LpData, binary: impl Fn(usize) -> bool) -> Self {
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); 2 * data.vars()];
        let mut link = |p: usize, q: usize| {
            adj[p].push(q);
            adj[q].push(p);
        };
        for i in 0..data.rows_len() {
            let (vars, coefs) = data.rows.row(i);
            if vars.len() < 2 || !vars.iter().all(|v| binary(v.index())) {
                continue;
            }
            let (lo, hi) = (data.row_lower[i], data.row_upper[i]);
            let outside = |act: f64| {
                act > hi + INTEGRALITY * (1.0 + hi.abs())
                    || act < lo - INTEGRALITY * (1.0 + lo.abs())
            };
            if vars.len() == 2 {
                // 0-1 の 4 通りのうち、行を破る組を結ぶ
                let (j, k) = (vars[0].index(), vars[1].index());
                for (vj, vk) in [(1.0, 1.0), (1.0, 0.0), (0.0, 1.0), (0.0, 0.0)] {
                    if outside(coefs[0] * vj + coefs[1] * vk) {
                        link(literal(j, vj), literal(k, vk));
                    }
                }
                continue;
            }
            let a = coefs[0];
            let packing = vars.len() <= CLIQUE_ROW_LIMIT
                && a > 0.0
                && coefs.iter().all(|&c| (c - a).abs() <= INTEGRALITY)
                && outside(2.0 * a);
            if packing {
                for (t, u) in vars.iter().enumerate() {
                    for w in &vars[t + 1..] {
                        link(2 * u.index(), 2 * w.index());
                    }
                }
            }
        }
        for list in &mut adj {
            list.sort_unstable();
            list.dedup();
        }
        Self { adj }
    }

    /// `x` で値の和が 1 を超えるクリークを探し、切除平面にする。値が正のリテラルを値の大きい順に種にし、全ての
    /// 要素と衝突する隣を値の大きい順に足していく。破られるなら、値が 0 の隣も足せるだけ足して強める。
    pub(crate) fn separate(&self, x: &[f64]) -> Vec<Cut> {
        let value = |l: usize| {
            let v = x[l / 2];
            if l.is_multiple_of(2) { v } else { 1.0 - v }
        };
        let mut seeds: Vec<usize> = (0..self.adj.len())
            .filter(|&l| value(l) > INTEGRALITY && !self.adj[l].is_empty())
            .collect();
        seeds.sort_by(|&p, &q| value(q).total_cmp(&value(p)).then(p.cmp(&q)));
        let mut cuts = Vec::new();
        for &seed in &seeds {
            let mut clique = vec![seed];
            let mut candidates: Vec<usize> = self.adj[seed]
                .iter()
                .copied()
                .filter(|&l| value(l) > INTEGRALITY)
                .collect();
            candidates.sort_by(|&p, &q| value(q).total_cmp(&value(p)).then(p.cmp(&q)));
            for l in candidates {
                if clique.iter().all(|&m| self.adjacent(l, m)) {
                    clique.push(l);
                }
            }
            let sum: f64 = clique.iter().map(|&l| value(l)).sum();
            if clique.len() < 2 || sum <= 1.0 + CUT_VIOLATION {
                continue;
            }
            // 値が 0 の隣も足せるだけ足す(切除平面が強くなる)
            for &l in &self.adj[seed] {
                if !clique.contains(&l) && clique.iter().all(|&m| self.adjacent(l, m)) {
                    clique.push(l);
                }
            }
            if let Some(cut) = to_cut(&clique) {
                cuts.push(cut);
            }
        }
        cuts
    }

    fn adjacent(&self, p: usize, q: usize) -> bool {
        self.adj[p].binary_search(&q).is_ok()
    }
}

/// 変数 `j` が値 `v`(0 か 1)を取るリテラル。
fn literal(j: usize, v: f64) -> usize {
    if v > 0.5 { 2 * j } else { 2 * j + 1 }
}

/// クリーク `Σ_{l∈K} l ≤ 1` を変数の形に戻す:`1 − x_j` のリテラルは `−x_j` にして右辺から 1 引く。同じ変数の
/// 両方のリテラルを含むクリーク(他の全てが 0 に決まる)は切除平面にしない。
fn to_cut(clique: &[usize]) -> Option<Cut> {
    let mut terms: Vec<(usize, f64)> = clique
        .iter()
        .map(|&l| (l / 2, if l.is_multiple_of(2) { 1.0 } else { -1.0 }))
        .collect();
    terms.sort_by_key(|&(j, _)| j);
    if terms.windows(2).any(|w| w[0].0 == w[1].0) {
        return None;
    }
    let negative = terms.iter().filter(|&&(_, a)| a < 0.0).count();
    Some(Cut {
        terms,
        rhs: 1.0 - f64::from(u32::try_from(negative).unwrap_or(u32::MAX)),
    })
}

#[cfg(test)]
mod tests {
    use super::ConflictGraph;
    use wingopt_ir::{Model, ObjectiveLevel, TermId, VarId, VarKind};
    use wingopt_solver_lp::LpData;

    /// 三角形を 1 色で塗る:`x_u + x_v ≤ 1`(3 本の辺)と `x_v ≤ y`。`x = y = 0.5` で `Σ x = 1.5 > y`。
    #[test]
    fn triangle_with_a_color_variable_gives_sum_below_y() {
        let mut m = Model::default();
        let v: Vec<VarId> = (0..4)
            .map(|_| m.vars.push(VarKind::Binary, 0.0, 1.0).unwrap())
            .collect();
        let g = m.groups.push("rows").unwrap();
        for (p, q) in [(0, 1), (1, 2), (0, 2)] {
            m.linear
                .push(g, [(v[p], 1.0), (v[q], 1.0)], 0.0, f64::NEG_INFINITY, 1.0)
                .unwrap();
        }
        for p in 0..3 {
            m.linear
                .push(g, [(v[p], 1.0), (v[3], -1.0)], 0.0, f64::NEG_INFINITY, 0.0)
                .unwrap();
        }
        m.objective.terms.push("obj", [(v[3], 1.0)], 0.0).unwrap();
        m.objective.levels.push(ObjectiveLevel {
            weights: vec![(TermId(0), 1.0)],
        });
        let data = LpData::from_model(&m).unwrap();
        let graph = ConflictGraph::new(&data, |_| true);
        let cuts = graph.separate(&[0.5, 0.5, 0.5, 0.5]);
        // x0 + x1 + x2 + (1 − y) ≤ 1 → x0 + x1 + x2 − y ≤ 0
        let expected = vec![(0, 1.0), (1, 1.0), (2, 1.0), (3, -1.0)];
        assert!(
            cuts.iter()
                .any(|c| c.terms == expected && c.rhs.abs() < 1e-12),
            "{cuts:?}"
        );
    }
}
