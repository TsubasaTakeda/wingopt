//! 割り当て型の対称性と両立する、問題にもとからある対称性を崩す行([`compatible_rows`]):列 c を使うときに 1 になる
//! 列の変数 `z_c`(全ての行 v に `x_{vc} ≤ z_c` がある 0-1 変数。彩色の「色 c を使う」)の順の行 `z_c ≥ z_{c+1}` と、
//! 表の先頭の変数を 1 に固める行 `x_{00} = 1`。列を「使う列を初めて使う行の順 → 使わないが z = 1 の列 → z = 0 の
//! 列」に並べ直すと、どちらの行も保ったまま「行 v は列 v 以下」にできるので、対称性の確かめから外してよい。
//! 関連:`orbitope.rs`(呼ぶ側)、`col_swap.rs`。

use std::collections::{HashMap, HashSet};

use wingopt_solver_lp::LpData;

use crate::tolerance::INTEGRALITY;

/// 対称性の確かめから外す行の印。`table[v][c]` は割り当て型の表の変数。
pub(crate) fn compatible_rows(data: &LpData, integer: &[bool], table: &[Vec<usize>]) -> Vec<bool> {
    let near = |a: f64, b: f64| (a - b).abs() <= INTEGRALITY;
    let mut skip = vec![false; data.rows_len()];
    // x ≤ z の行:x → z の候補
    let mut uses: HashMap<usize, HashSet<usize>> = HashMap::new();
    for i in 0..data.rows_len() {
        let (vars, coefs) = data.rows.row(i);
        if vars.len() == 2 && near(data.row_upper[i], 0.0) && data.row_lower[i].is_infinite() {
            for (p, q) in [(0, 1), (1, 0)] {
                if near(coefs[p], 1.0) && near(coefs[q], -1.0) {
                    uses.entry(vars[p].index())
                        .or_default()
                        .insert(vars[q].index());
                }
            }
        }
    }
    let binary = |j: usize| integer[j] && near(data.lower[j], 0.0) && near(data.upper[j], 1.0);
    let column_var = |c: usize| -> Option<usize> {
        let mut common: Option<HashSet<usize>> = None;
        for row in table {
            let zs = uses.get(&row[c])?;
            common = Some(match common {
                None => zs.clone(),
                Some(prev) => prev.intersection(zs).copied().collect(),
            });
        }
        let common = common?;
        let mut it = common.into_iter().filter(|&z| binary(z));
        match (it.next(), it.next()) {
            (Some(z), None) => Some(z),
            _ => None,
        }
    };
    let width = table[0].len();
    let columns: Vec<Option<usize>> = (0..width).map(column_var).collect();
    // z_c ≥ z_{c+1}(z_c − z_{c+1} ≥ 0 か、−z_c + z_{c+1} ≤ 0)
    let mut order: HashSet<(usize, usize)> = HashSet::new();
    for pair in columns.windows(2) {
        if let [Some(a), Some(b)] = pair {
            order.insert((*a, *b));
        }
    }
    let anchor = table[0][0];
    for (i, flag) in skip.iter_mut().enumerate() {
        let (vars, coefs) = data.rows.row(i);
        let (lo, hi) = (data.row_lower[i], data.row_upper[i]);
        if vars.len() == 1 {
            // x_{00} ≥ 1(= 1)
            *flag = vars[0].index() == anchor && coefs[0] > 0.0 && near(lo / coefs[0], 1.0);
            continue;
        }
        if vars.len() != 2 {
            continue;
        }
        let (j, k) = (vars[0].index(), vars[1].index());
        let geq = near(lo, 0.0) && hi.is_infinite();
        let leq = near(hi, 0.0) && lo.is_infinite();
        let positive_first = near(coefs[0], 1.0) && near(coefs[1], -1.0);
        let negative_first = near(coefs[0], -1.0) && near(coefs[1], 1.0);
        // (先に大きい変数, 後の変数)
        let pair = match (geq, leq, positive_first, negative_first) {
            (true, _, true, _) | (_, true, _, true) => Some((j, k)),
            (true, _, _, true) | (_, true, true, _) => Some((k, j)),
            _ => None,
        };
        *flag = pair.is_some_and(|p| order.contains(&p));
    }
    skip
}
