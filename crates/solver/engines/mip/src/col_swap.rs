//! 列の入れ替えが問題の対称性かの確かめ([`SwapCheck`]):割り当て型の列 c と c' の変数を全ての行で入れ替え、
//! それ以外の変数の行き先を「割り当て型の変数とほかの 1 変数だけの行」から読み取って(色 c を使う `y_c` など)、
//! 全ての行・目的・上下限・整数性が置換で写り合うかを確かめる。関連:`orbitope.rs`(呼ぶ側)。

use std::collections::{HashMap, HashSet};

use wingopt_solver_lp::LpData;

/// 行の項 `(変数, 係数のビット列)` の並び。
type Terms = Vec<(usize, u64)>;
/// 行の形:項を変数の昇順に並べたものと、下限・上限のビット列。
type RowKey = (Terms, u64, u64);
/// 行を、割り当て型の変数の項、ほかの変数の項、下限・上限のビット列に分けたもの。
type SplitRow = (Terms, Terms, u64, u64);

/// 確かめに使う前処理:全ての行の形の集合と、割り当て型の変数以外がちょうど 1 つの行の索引。
pub(crate) struct SwapCheck {
    rows: HashSet<RowKey>,
    /// 割り当て型の変数の部分の形 → (その行の、ほかの 1 変数, 係数のビット列)。
    single: HashMap<RowKey, Vec<(usize, u64)>>,
    /// 行ごとの (割り当て型の変数の部分, ほかの変数) 。
    split: Vec<SplitRow>,
}

impl SwapCheck {
    /// `in_table(j)` は j が割り当て型の変数か。`skip[i]` の行(もとからある、両立する対称性の崩し。
    /// `sym_compat.rs`)は確かめに使わない。
    pub(crate) fn new(data: &LpData, in_table: &[bool], skip: &[bool]) -> Self {
        let mut rows = HashSet::new();
        let mut single: HashMap<RowKey, Vec<(usize, u64)>> = HashMap::new();
        let mut split = Vec::with_capacity(data.rows_len());
        for i in (0..data.rows_len()).filter(|&i| !skip[i]) {
            let (vars, coefs) = data.rows.row(i);
            let terms: Vec<(usize, u64)> = vars
                .iter()
                .zip(coefs)
                .map(|(v, &a)| (v.index(), a.to_bits()))
                .collect();
            let (lo, hi) = (data.row_lower[i].to_bits(), data.row_upper[i].to_bits());
            rows.insert((sorted(terms.clone()), lo, hi));
            let (table, other): (Vec<_>, Vec<_>) = terms.into_iter().partition(|t| in_table[t.0]);
            if other.len() == 1 && !table.is_empty() {
                single
                    .entry((sorted(table.clone()), lo, hi))
                    .or_default()
                    .push(other[0]);
            }
            split.push((table, other, lo, hi));
        }
        Self {
            rows,
            single,
            split,
        }
    }

    /// 割り当て型の変数の置換 `perm`(ほかの変数は自分自身)を、ほかの変数の行き先も読み取って広げ、問題の対称性なら
    /// `true`。
    pub(crate) fn holds(&self, data: &LpData, integer: &[bool], mut perm: Vec<usize>) -> bool {
        let moved = |perm: &[usize], terms: &[(usize, u64)]| terms.iter().any(|t| perm[t.0] != t.0);
        // ほかの変数の行き先:割り当て型の変数の部分が動く行で、写した部分と同じ形の行のほかの 1 変数
        let mut fixed: Vec<Option<usize>> = vec![None; perm.len()];
        for (table, other, lo, hi) in &self.split {
            if other.len() != 1 || !moved(&perm, table) {
                continue;
            }
            let key = (map(&perm, table), *lo, *hi);
            let Some(candidates) = self.single.get(&key) else {
                return false;
            };
            let (z, coef) = other[0];
            // 同じ形の行が複数あるときは係数の合うものを選ぶ(行き先が 1 つに決まらなければ諦める)
            let mut targets = candidates.iter().filter(|c| c.1 == coef).map(|c| c.0);
            let (Some(target), None) = (targets.next(), targets.next()) else {
                return false;
            };
            match fixed[z] {
                Some(t) if t != target => return false,
                _ => fixed[z] = Some(target),
            }
        }
        for (z, target) in fixed.iter().enumerate() {
            if let Some(t) = target {
                perm[z] = *t;
            }
        }
        bijective(&perm) && same_columns(data, integer, &perm) && self.rows_map(&perm)
    }

    /// 全ての行が、置換で写した形の行として問題にあるか。
    fn rows_map(&self, perm: &[usize]) -> bool {
        self.split.iter().all(|(table, other, lo, hi)| {
            let all: Vec<(usize, u64)> = table.iter().chain(other).copied().collect();
            all.iter().all(|t| perm[t.0] == t.0) || self.rows.contains(&(map(perm, &all), *lo, *hi))
        })
    }
}

/// 置換が全単射か。
fn bijective(perm: &[usize]) -> bool {
    let mut seen = vec![false; perm.len()];
    perm.iter()
        .all(|&p| p < seen.len() && !std::mem::replace(&mut seen[p], true))
}

/// 置換で写り合う変数どうしの費用・上下限・整数性が同じか。
fn same_columns(data: &LpData, integer: &[bool], perm: &[usize]) -> bool {
    perm.iter().enumerate().all(|(j, &p)| {
        data.cost[j].to_bits() == data.cost[p].to_bits()
            && data.lower[j].to_bits() == data.lower[p].to_bits()
            && data.upper[j].to_bits() == data.upper[p].to_bits()
            && integer[j] == integer[p]
    })
}

/// 項を置換で写し、変数の昇順に並べる。
fn map(perm: &[usize], terms: &[(usize, u64)]) -> Vec<(usize, u64)> {
    sorted(terms.iter().map(|&(j, a)| (perm[j], a)).collect())
}

fn sorted(mut terms: Vec<(usize, u64)>) -> Vec<(usize, u64)> {
    terms.sort_unstable();
    terms
}
